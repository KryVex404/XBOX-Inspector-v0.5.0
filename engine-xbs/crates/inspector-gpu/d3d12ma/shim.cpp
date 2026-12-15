// The layer's use of D3D12 Memory Allocator (D3D12MemAlloc.h, D3D12MemAlloc.cpp: AMD's, v3.3.0, as
// released but for one change, marked `larp:`, in `BlockMetadata_TLSF::CreateAllocationRequest`;
// LICENSE.txt, NOTICES.txt), as C functions for `inspector_gpu::texheap`.
//
// A texture is placed in a piece of a heap of one of three pools of the allocator's: by what the heap
// may hold (textures that are targets, and those that are not: as the lowest heap tier wants them),
// and the textures placed on 4 KiB apart from the others (below).
// The pools have a fixed heap size. That is what keeps the allocator's own budget rule out: in its
// default pools, and in a pool that sizes its heaps itself, an allocation made while the process is
// over the system's budget gets a heap of its own before the heaps there are looked at
// (`CalcAllocationParams`, `AllocateMemory`), so their free space is never taken again and every
// texture is a heap. A pool with a fixed heap size has no such path. Whether a pool may make a heap
// is the caller's word (`grow`).
//
// A small texture is placed on 4 KiB where the host allows it (`on_4k`): at the default alignment
// every texture takes a multiple of 64 KiB, and most streamed textures are smaller than that. The
// allocator asks for it only on its own `CreateResource` path, which would own the texture; here
// the caller's `AllocateMemory` is given the sizes the device answers. These textures have heaps of
// their own: tens of thousands of pieces of a few KiB, taken and given back among pieces of
// megabytes, leave free space in which no large texture fits, and a heap is then made for one with
// hundreds of megabytes free (a drive as a Series S: 12 heaps made so with 600 to 870 MB free).
//
// The piece is the texture's private data, so it goes back to the allocator when the host destroys
// the texture, whoever held it last.
#include "D3D12MemAlloc.h"

#include <algorithm>
#include <mutex>
#include <new>
#include <unordered_map>
#include <utility>
#include <vector>

// {5C2E8E1B-93F4-4B0C-A6D1-3E7F0B2A9C44}
static const GUID PIECE = { 0x5c2e8e1b, 0x93f4, 0x4b0c, { 0xa6, 0xd1, 0x3e, 0x7f, 0x0b, 0x2a, 0x9c, 0x44 } };

struct Heaps {
    D3D12MA::Allocator* allocator;
    // [0] textures that are no targets, [1] targets, [2] textures placed on 4 KiB (no targets).
    D3D12MA::Pool* pools[3];
    UINT64 block;
    // XBOX-Inspector heap compaction (LarpCity PR #5691 by way of VODKA 3fa131b1): the bytes of
    // pieces taken in each heap of the pools, and its pool. A heap goes back to the system only
    // when empty; the layer moves the textures out of the heaps that hold little
    // (`larp_d3d12ma_sparse`, `larp_d3d12ma_relocate`, `crate::mips` `compact`) so they empty.
    std::mutex lock;
    struct Held {
        UINT64 taken;
        int pool;
    };
    std::unordered_map<ID3D12Heap*, Held> taken;
};

// What `body` answers, or what it threw, as an HRESULT: no exception crosses into Rust.
template <class Body>
static HRESULT guarded(Body&& body) noexcept {
    try {
        return body();
    } catch (const std::bad_alloc&) {
        return E_OUTOFMEMORY;
    } catch (...) {
        return E_FAIL;
    }
}

// A texture's piece, as its private data: the allocator's allocation and, for a piece of a pool's
// heap, its count in `Heaps::taken`, given back with the piece (when the host destroys the
// texture, whoever held it last, or `larp_d3d12ma_let_go`).
struct Piece final : IUnknown {
    ULONG refs = 1;
    Heaps* heaps;
    D3D12MA::Allocation* allocation;
    ID3D12Heap* heap;
    UINT64 size;
    // Its pool; -1: a heap of its own.
    int pool;

    Piece(Heaps* h, D3D12MA::Allocation* a, int p) : heaps(h), allocation(a), heap(a->GetHeap()), size(a->GetSize()), pool(p) {
        if (pool >= 0) {
            std::lock_guard<std::mutex> g(heaps->lock);
            Heaps::Held& held = heaps->taken[heap];
            held.taken += size;
            held.pool = pool;
        }
    }
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** out) override {
        if (IsEqualIID(riid, IID_IUnknown)) {
            *out = static_cast<IUnknown*>(this);
            AddRef();
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs); }
    ULONG STDMETHODCALLTYPE Release() override {
        const ULONG left = InterlockedDecrement(&refs);
        if (left == 0) {
            if (pool >= 0) {
                std::lock_guard<std::mutex> g(heaps->lock);
                auto it = heaps->taken.find(heap);
                if (it != heaps->taken.end()) {
                    it->second.taken -= (std::min)(it->second.taken, size);
                    if (it->second.taken == 0) heaps->taken.erase(it);
                }
            }
            allocation->Release();
            delete this;
        }
        return left;
    }
};

// The piece holding `allocation`, of `pool`; none where memory for its count was not there (the
// allocation is then given back, as nothing holds it). Throws nothing.
static Piece* piece_for(Heaps* heaps, D3D12MA::Allocation* allocation, int pool) noexcept {
    try {
        return new Piece(heaps, allocation, pool);
    } catch (...) {
        allocation->Release();
        return nullptr;
    }
}

// The piece `texture` holds, with a reference; none for a texture not placed here.
static Piece* piece_of(ID3D12Resource* texture) {
    IUnknown* held = nullptr;
    UINT size = sizeof(held);
    if (FAILED(texture->GetPrivateData(PIECE, &size, &held)) || size != sizeof(held) || !held) return nullptr;
    return static_cast<Piece*>(held);
}

static D3D12_HEAP_FLAGS holds(int target) {
    return target ? D3D12_HEAP_FLAG_ALLOW_ONLY_RT_DS_TEXTURES : D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES;
}

// The allocator and its pools of heaps of `block` bytes.
extern "C" HRESULT larp_d3d12ma_create(ID3D12Device* device, IDXGIAdapter* adapter, UINT64 block, Heaps** heaps) {
    *heaps = nullptr;
    D3D12MA::ALLOCATOR_DESC desc = {};
    desc.pDevice = device;
    desc.pAdapter = adapter;
    // A heap is not zeroed at its making: a piece holds what the texture before it held anyway.
    desc.Flags = D3D12MA::ALLOCATOR_FLAG_DEFAULT_POOLS_NOT_ZEROED;
    Heaps* made = new (std::nothrow) Heaps();
    if (!made) return E_OUTOFMEMORY;
    made->allocator = nullptr;
    for (D3D12MA::Pool*& pool : made->pools) pool = nullptr;
    made->block = block;
    HRESULT hr = D3D12MA::CreateAllocator(&desc, &made->allocator);
    for (int i = 0; SUCCEEDED(hr) && i < 3; ++i) {
        D3D12MA::POOL_DESC pool = {};
        pool.HeapProperties.Type = D3D12_HEAP_TYPE_DEFAULT;
        pool.HeapFlags = holds(i == 1) | D3D12MA_RECOMMENDED_HEAP_FLAGS;
        pool.BlockSize = block;
        hr = made->allocator->CreatePool(&pool, &made->pools[i]);
    }
    if (FAILED(hr)) {
        for (D3D12MA::Pool* pool : made->pools)
            if (pool) pool->Release();
        if (made->allocator) made->allocator->Release();
        delete made;
        return hr;
    }
    *heaps = made;
    return S_OK;
}

// The most a texture takes at the default alignment for the small alignment to be asked for it.
// The host allows 4 KiB for a texture whose most detailed level is 64 KiB at most, and such a
// texture with all its levels takes under 128 KiB; the device says whether one asked is allowed.
static const UINT64 SMALL_MOST = 128 << 10;

// DirectX-Headers exposes the COM return buffer explicitly on Windows GNU.
static D3D12_RESOURCE_ALLOCATION_INFO allocation_info(ID3D12Device* device, const D3D12_RESOURCE_DESC* desc) {
#if defined(_MSC_VER) || !defined(_WIN32)
    return device->GetResourceAllocationInfo(0, 1, desc);
#else
    D3D12_RESOURCE_ALLOCATION_INFO info;
    return *device->GetResourceAllocationInfo(&info, 0, 1, desc);
#endif
}

// What `desc` takes placed on 4 KiB, where that is allowed and is less than `whole` (what it takes
// at the default alignment): `desc` then names that alignment, as the placed texture's description
// must. Not for a target (the host allows those only the default) nor a texture of several samples.
// A host that cannot place on 4 KiB answers with the default alignment, with a size made larger so
// that it can align the texture itself (vkd3d-proton, where the driver wants more), or with no
// size: each leaves `desc` as it was.
static bool on_4k(ID3D12Device* device, D3D12_RESOURCE_DESC* desc, D3D12_RESOURCE_ALLOCATION_INFO* whole) {
    if (whole->SizeInBytes > SMALL_MOST || desc->Alignment != 0 || desc->SampleDesc.Count != 1 ||
        desc->Layout != D3D12_TEXTURE_LAYOUT_UNKNOWN || desc->Dimension == D3D12_RESOURCE_DIMENSION_BUFFER ||
        (desc->Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)))
        return false;
    desc->Alignment = D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT;
    const D3D12_RESOURCE_ALLOCATION_INFO on = allocation_info(device, desc);
    if (on.SizeInBytes != UINT64_MAX && on.Alignment == D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT &&
        on.SizeInBytes < whole->SizeInBytes) {
        *whole = on;
        return true;
    }
    desc->Alignment = 0;
    return false;
}

// A piece of `info`'s size and alignment of a heap of the pool of targets (`target`), of the textures
// on 4 KiB (`on_small`) or of the other textures; `how` as `larp_d3d12ma_texture`'s, without the 4.
static HRESULT allocate(Heaps* heaps, const D3D12_RESOURCE_ALLOCATION_INFO* info, bool on_small, int target, BOOL grow,
                        D3D12MA::Allocation** out, UINT32* how, int* pool_of = nullptr) {
    *out = nullptr;
    *how = 0;
    if (pool_of) *pool_of = info->SizeInBytes > heaps->block ? -1 : (on_small ? 2 : target);
    D3D12MA::Allocation* piece = nullptr;
    HRESULT hr;
    if (info->SizeInBytes > heaps->block) {
        D3D12MA::ALLOCATION_DESC own = {};
        own.HeapType = D3D12_HEAP_TYPE_DEFAULT;
        own.ExtraHeapFlags = holds(target);
        own.Flags = D3D12MA::ALLOCATION_FLAG_COMMITTED;
        hr = heaps->allocator->AllocateMemory(&own, info, &piece);
        *how = 2;
    } else {
        D3D12MA::ALLOCATION_DESC in = {};
        in.CustomPool = heaps->pools[on_small ? 2 : target];
        in.Flags = grow ? D3D12MA::ALLOCATION_FLAG_NONE : D3D12MA::ALLOCATION_FLAG_NEVER_ALLOCATE;
        hr = heaps->allocator->AllocateMemory(&in, info, &piece);
        if (FAILED(hr) && !grow) {
            in.Flags = D3D12MA::ALLOCATION_FLAG_NONE;
            hr = heaps->allocator->AllocateMemory(&in, info, &piece);
            *how = 1;
        }
    }
    if (SUCCEEDED(hr)) *out = piece;
    return hr;
}

// A texture of `desc` in `state`, placed in a piece of `info`'s size and alignment (what the device
// answered for `desc`) of a heap, of the pool of the textures on 4 KiB with `on_small`; `how` as
// `larp_d3d12ma_texture`'s, without the 4.
static HRESULT place(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* desc,
                     const D3D12_RESOURCE_ALLOCATION_INFO* info, bool on_small, D3D12_RESOURCE_STATES state, BOOL grow,
                     ID3D12Resource** texture, UINT32* how) {
    *texture = nullptr;
    const int target = (desc->Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)) != 0;
    D3D12MA::Allocation* allocation = nullptr;
    int pool = -1;
    HRESULT hr = allocate(heaps, info, on_small, target, grow, &allocation, how, &pool);
    if (FAILED(hr)) return hr;
    Piece* piece = piece_for(heaps, allocation, pool);
    if (!piece) return E_OUTOFMEMORY;
    hr = device->CreatePlacedResource(piece->heap, allocation->GetOffset(), desc, state, nullptr, IID_PPV_ARGS(texture));
    if (SUCCEEDED(hr)) hr = (*texture)->SetPrivateDataInterface(PIECE, piece);
    // The texture holds the piece now; where it does not, this gives the piece back.
    piece->Release();
    if (FAILED(hr) && *texture) {
        (*texture)->Release();
        *texture = nullptr;
    }
    return hr;
}

// A texture of `asked` in `state`, placed in a piece of a heap; `bytes` is the piece's size. With
// `grow` its pool may make a heap for it; without, it is placed in the heaps there are, and only
// where none has room is a heap made all the same (`how` 1: the texture is needed). A texture
// larger than a heap gets a heap of its own (`how` 2). `how` has 4 added for a texture placed on
// 4 KiB, and `saved` is what that took less than the default alignment would have. A texture the
// device said it places on 4 KiB and then does not is placed at the default alignment.
extern "C" HRESULT larp_d3d12ma_texture(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* asked,
                                           D3D12_RESOURCE_STATES state, BOOL grow, ID3D12Resource** texture,
                                           UINT64* bytes, UINT32* how, UINT64* saved) {
    *texture = nullptr;
    *how = 0;
    *saved = 0;
    D3D12_RESOURCE_DESC desc = *asked;
    const D3D12_RESOURCE_ALLOCATION_INFO whole = allocation_info(device, &desc);
    if (whole.SizeInBytes == UINT64_MAX) return E_INVALIDARG;
    D3D12_RESOURCE_ALLOCATION_INFO info = whole;
    if (on_4k(device, &desc, &info)) {
        *bytes = info.SizeInBytes;
        if (SUCCEEDED(place(heaps, device, &desc, &info, true, state, grow, texture, how))) {
            *how += 4;
            *saved = whole.SizeInBytes - info.SizeInBytes;
            return S_OK;
        }
        desc.Alignment = 0;
    }
    *bytes = whole.SizeInBytes;
    return place(heaps, device, &desc, &whole, false, state, grow, texture, how);
}

// The bytes of the allocator's heaps of the card's own memory, and those of them in pieces taken (the
// allocator's own counts; no pass over its heaps).
// Whether `heaps`' pools keep the heaps that empty, for the layer to give back by its ceiling
// (`larp_d3d12ma_keep_empty`); off, the allocator's default, they give them back as upstream does.
extern "C" void larp_d3d12ma_set_keep_empty(Heaps* heaps, int keep) {
    heaps->allocator->LarpSetKeepEmptyBlocks(keep != 0);
}

extern "C" void larp_d3d12ma_bytes(Heaps* heaps, UINT64* all, UINT64* taken) {
    D3D12MA::Budget own = {};
    heaps->allocator->GetBudget(&own, nullptr);
    *all = own.Stats.BlockBytes;
    *taken = own.Stats.AllocationBytes;
}

// The pools' heaps: their count and bytes (a pass over them, for a line said now and then), and how
// many of them are empty and kept. What `larp_d3d12ma_bytes` counts beyond these bytes is in heaps
// of one texture.
extern "C" void larp_d3d12ma_blocks(Heaps* heaps, UINT64* count, UINT64* bytes, UINT64* spare) {
    *count = 0;
    *bytes = 0;
    *spare = 0;
    for (D3D12MA::Pool* pool : heaps->pools) {
        D3D12MA::Statistics s = {};
        pool->GetStatistics(&s);
        *count += s.BlockCount;
        *bytes += s.BlockBytes;
        *spare += pool->GetEmptyBlockCount();
    }
}

// The bytes of the pools' empty heaps together: how many there are, which the pools keep as heaps
// empty and fill (no pass over the heaps), by the heaps' one size.
extern "C" UINT64 larp_d3d12ma_empty_bytes(Heaps* heaps) {
    UINT64 empty = 0;
    for (D3D12MA::Pool* pool : heaps->pools) empty += pool->GetEmptyBlockCount();
    return empty * heaps->block;
}

// The pool holding the heap that has been empty the longest, and when it emptied (`GetTickCount64`,
// ms); null with no empty heap. A pass over the heaps.
static D3D12MA::Pool* oldest_empty(Heaps* heaps, UINT64* since) {
    D3D12MA::Pool* oldest = nullptr;
    *since = UINT64_MAX;
    for (D3D12MA::Pool* pool : heaps->pools) {
        UINT64 at = 0;
        if (pool->GetOldestEmptySince(&at) && at < *since) {
            oldest = pool;
            *since = at;
        }
    }
    return oldest;
}

// How long, in ms, the heap that has been empty the longest has been empty, whichever pool holds
// it; 0 with none. A pass over the heaps: for a line, not a frame.
extern "C" UINT64 larp_d3d12ma_oldest_empty_ms(Heaps* heaps) {
    UINT64 since = 0;
    return oldest_empty(heaps, &since) ? GetTickCount64() - since : 0;
}

// Gives empty heaps back to the driver until the pools together hold `max_bytes` of them or fewer,
// the heap that has been empty the longest first, whichever pool holds it (the ceiling is
// `crate::cardmem`'s word, by the card's room). A pool gives no heap back when it empties: a heap
// given back the moment it emptied had a late read of the title's land in its range, so the heaps
// emptied last are the ones kept. Cheap while the pools hold no more than `max_bytes`.
extern "C" void larp_d3d12ma_keep_empty(Heaps* heaps, UINT64 max_bytes) {
    UINT64 empty = larp_d3d12ma_empty_bytes(heaps);
    while (empty > max_bytes) {
        UINT64 since = 0;
        D3D12MA::Pool* oldest = oldest_empty(heaps, &since);
        if (oldest == nullptr || !oldest->ReleaseOldestEmptyBlock()) break;
        empty -= heaps->block;
    }
}

// A piece of `size` bytes on `alignment` for a texture the caller places itself (the title's texture
// objects, `inspector_gpu::texheap::title_piece`): of the pool of targets (`target`), of the textures on
// 4 KiB (`on_4k_pool`) or of the other textures; `how` as `larp_d3d12ma_texture`'s, without the 4. The
// heap is the piece's (no reference of the caller's). The caller gives the piece to the texture
// (`larp_d3d12ma_attach`) or lets it go (`larp_d3d12ma_let_go`).
extern "C" HRESULT larp_d3d12ma_piece(Heaps* heaps, UINT64 size, UINT64 alignment, int target, int on_4k_pool,
                                         BOOL grow, Piece** piece, ID3D12Heap** heap, UINT64* offset,
                                         UINT32* how) {
    *piece = nullptr;
    *heap = nullptr;
    *offset = 0;
    D3D12_RESOURCE_ALLOCATION_INFO info = {};
    info.SizeInBytes = size;
    info.Alignment = alignment;
    D3D12MA::Allocation* allocation = nullptr;
    int pool = -1;
    HRESULT hr = allocate(heaps, &info, on_4k_pool != 0, target, grow, &allocation, how, &pool);
    if (FAILED(hr)) return hr;
    *piece = piece_for(heaps, allocation, pool);
    if (!*piece) return E_OUTOFMEMORY;
    *heap = allocation->GetHeap();
    *offset = allocation->GetOffset();
    return hr;
}

// `piece` becomes `texture`'s private data, given back when the host destroys the texture; the
// caller's reference on the piece goes either way.
extern "C" HRESULT larp_d3d12ma_attach(Piece* piece, ID3D12Resource* texture) {
    const HRESULT hr = texture->SetPrivateDataInterface(PIECE, piece);
    piece->Release();
    return hr;
}

// A piece no texture took.
extern "C" void larp_d3d12ma_let_go(Piece* piece) {
    piece->Release();
}

// XBOX-Inspector heap compaction (LarpCity PR #5691 by way of VODKA 3fa131b1, for this file's
// three pools).
//
// The heap `texture` is placed in, as a number (0: not placed in a pool's heap), what its pieces
// take and the heap's size.
extern "C" void larp_d3d12ma_where(Heaps* heaps, ID3D12Resource* texture, UINT64* heap, UINT64* taken, UINT64* size) {
    *heap = 0;
    *taken = 0;
    *size = 0;
    Piece* piece = piece_of(texture);
    if (!piece) return;
    guarded([&]() -> HRESULT {
        if (piece->pool >= 0) {
            std::lock_guard<std::mutex> g(heaps->lock);
            auto it = heaps->taken.find(piece->heap);
            *heap = reinterpret_cast<UINT64>(piece->heap);
            *taken = it == heaps->taken.end() ? 0 : it->second.taken;
            *size = heaps->block;
        }
        return S_OK;
    });
    piece->Release();
}

// The heaps of the pools of textures that are no targets holding no more than `most` thousandths
// of their size, those that hold least first, at most `cap` of them into `sparse`; `count` is how
// many. `free` is the free bytes of the other heaps of those pools: what moving out of the sparse
// ones can take.
extern "C" void larp_d3d12ma_sparse(Heaps* heaps, UINT64 most, UINT64* sparse, UINT64 cap, UINT64* count, UINT64* free) {
    *count = 0;
    *free = 0;
    guarded([&]() -> HRESULT {
        std::vector<std::pair<UINT64, ID3D12Heap*>> found;
        UINT64 elsewhere = 0;
        {
            std::lock_guard<std::mutex> g(heaps->lock);
            for (const auto& [heap, held] : heaps->taken) {
                // A target's heap is counted too; its pieces are never moved.
                if (held.pool == 1) continue;
                const UINT64 size = heaps->block;
                if (held.taken * 1000 <= size * most) {
                    found.emplace_back(held.taken, heap);
                } else {
                    elsewhere += size - (std::min)(held.taken, size);
                }
            }
        }
        std::sort(found.begin(), found.end());
        for (const auto& [taken, heap] : found) {
            if (*count == cap) break;
            sparse[(*count)++] = reinterpret_cast<UINT64>(heap);
        }
        *free = elsewhere;
        return S_OK;
    });
}

// A texture like `old` (its description and pool) in `state`, placed in the free space of a heap
// that holds more than `old`'s heap: no heap is made for it. `old` is left as it is; the caller
// copies it into the new texture and lets it go. E_FAIL where there is no such place, or `old` is
// not a texture of a non-target pool's heap.
static HRESULT relocate(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old, D3D12_RESOURCE_STATES state,
                        ID3D12Resource** texture, UINT64* bytes) {
    Piece* from = piece_of(old);
    if (!from) return E_FAIL;
    const int pool = from->pool;
    ID3D12Heap* const old_heap = from->heap;
    from->Release();
    if (pool < 0 || pool == 1) return E_FAIL;
#if defined(_MSC_VER) || !defined(_WIN32)
    const D3D12_RESOURCE_DESC desc = old->GetDesc();
#else
    D3D12_RESOURCE_DESC desc;
    old->GetDesc(&desc);
#endif
    const D3D12_RESOURCE_ALLOCATION_INFO info = allocation_info(device, &desc);
    if (info.SizeInBytes == UINT64_MAX || info.SizeInBytes == 0) return E_FAIL;
    D3D12MA::ALLOCATION_DESC in = {};
    in.CustomPool = heaps->pools[pool];
    in.Flags = D3D12MA::ALLOCATION_FLAG_STRATEGY_MIN_MEMORY | D3D12MA::ALLOCATION_FLAG_NEVER_ALLOCATE;
    D3D12MA::Allocation* allocation = nullptr;
    HRESULT hr = heaps->allocator->AllocateMemory(&in, &info, &allocation);
    if (FAILED(hr)) return hr;
    // Only into a heap that holds more than the one it leaves, or the move frees nothing.
    bool denser = false;
    try {
        if (allocation->GetHeap() != old_heap) {
            std::lock_guard<std::mutex> g(heaps->lock);
            auto at = heaps->taken.find(allocation->GetHeap());
            auto was = heaps->taken.find(old_heap);
            const UINT64 there = at == heaps->taken.end() ? 0 : at->second.taken;
            const UINT64 here = was == heaps->taken.end() ? 0 : was->second.taken;
            denser = there >= here;
        }
    } catch (...) {
        allocation->Release();
        throw;
    }
    if (!denser) {
        allocation->Release();
        return E_FAIL;
    }
    *bytes = allocation->GetSize();
    Piece* piece = piece_for(heaps, allocation, pool);
    if (!piece) {
        *bytes = 0;
        return E_OUTOFMEMORY;
    }
    hr = device->CreatePlacedResource(piece->heap, allocation->GetOffset(), &desc, state, nullptr, IID_PPV_ARGS(texture));
    if (SUCCEEDED(hr)) hr = (*texture)->SetPrivateDataInterface(PIECE, piece);
    piece->Release();
    if (FAILED(hr) && *texture) {
        (*texture)->Release();
        *texture = nullptr;
    }
    return hr;
}

extern "C" HRESULT larp_d3d12ma_relocate(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old,
                                         D3D12_RESOURCE_STATES state, ID3D12Resource** texture, UINT64* bytes) {
    *texture = nullptr;
    *bytes = 0;
    HRESULT hr = guarded([&] { return relocate(heaps, device, old, state, texture, bytes); });
    if (FAILED(hr)) *bytes = 0;
    return hr;
}
