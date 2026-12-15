# The core

The core is `engine-xbs/`, a member of the larp family of compatibility layers (GPL-3.0),
merged from LarpCity's main line (2026-12-14). Crates are renamed `inspector-*`; `larp-shader`,
`larp-pipeline` and `larp-tracy` keep their names, so the shader cache key stays the same.

It loads the console executable and runs its code natively. It answers the console's system
calls and translates its graphics (DirectX 12 for Xbox, AMD shader code) to PC DirectX 12, with
the console shaders translated to DXIL.

## XBOX-Inspector's own work in the core

| Part | Where | What it does | Switch |
|---|---|---|---|
| budget-feed | `inspector-gpu/src/pager.rs` | Once a second, the game's streaming budget becomes what it already streamed plus the card's free memory under the core's target, less a spare. It is never under the start's budget and never over the game's own. | `XBS_SLOP_BUDGET_FEED=0` |
| feed-hold | `pager.rs` `write_budgets` | The fed budget is the one the streaming pause logic returns to. Before, every hand-out put it back to the start's 2000 MB. The game was refused 35-45 million loads a minute after a world load, and far textures stayed coarse for minutes. Now about 5x fewer. | `XBS_FEED_HOLD=0` |
| deadlock relief | `inspector-loader/src/crash.rs`, `pager.rs` | The game's streaming deadlock check (a debug trap) gets 512 MB more stream room each time instead of closing the game. It fixed the "Buck Me" and "Building a Life" missions. | — |
| assert-continue | `inspector-loader/src/crash.rs` | The game's other single debug traps are logged once and stepped over. More than 200 hits in 10 s at one place still stops the game, as before. | `XBS_ASSERT_CONTINUE=0` |
| heap compaction | `inspector-gpu/d3d12ma/shim.cpp`, `texheap.rs`, `mips.rs` | Streamed textures move out of half-empty heaps into fuller ones, so the empty heaps go back to the card. It runs only near the card's limit. Ported from LarpCity PR #5691 by way of VODKA. | `LARP_COMPACT_TEXTURES=0` |
| near-keep | `inspector-gpu/src/cardmem.rs` | Under memory pressure, far textures are made coarser first. The nearest band keeps full detail up to level 3 and loses one step at most at level 4. | `XBS_NEAR_KEEP=0` |
| fast-unthin | `cardmem.rs` | Coarsened textures come back faster when the pool has a third free. | `XBS_FAST_UNTHIN=0` |
| realism | `inspector-gpu/src/sharpen.rs` | Our picture pass on the upscaled image: lens glow, highlight roll-off, eye-weighted contrast and fine grain. Off to 5x, 2x by default; about 1 ms at 4K. | `XBS_REALISM` |
| census | `inspector-gpu/src/slop.rs` | Once a minute, a line on texture memory by format and use, and the real scene render size. | `XBS_SLOP_CENSUS=0` |
| lean-read | `slop.rs`, barriers | Compressed render targets are read without being decompressed. | `XBS_SLOP_LEAN_READ=0` |
| mod loader | `apps/larp/src/main.rs` | Loads the DLLs named in `XBS_MODS` into the game once its window is up. The launcher sets it for the installed mods. | — |
| settings menu | `inspector-hle/src/settings*` | The F1 menu and `settings.ini`, with every option the game's code reads. | — |

## Measured and not kept

These were measured and gave nothing, or a worse result, at 2560x1440. They are left out.

- Fast-math float flags in the translator. The card is not limited by arithmetic.
- NVIDIA float fast paths (`LARP_HOST_FLOAT`).
- Variable-rate shading.
- Merging barriers.
- Memoising binds. The processor is not the bottleneck.
- Turning ray tracing off: about +1 %, with broken lighting.
- A larger DirectStorage staging buffer.
- A smaller kept-mips cache.
- 64 MB buffer heaps.
- Parking or spin-waiting threads after a refused load. This caused hitches.
- Zeroing the indirect budget at a list's end.

## Where the frame goes (RTX 5060, 2560x1440 render)

A frame takes about 46-52 ms on the card. Shader work is roughly 21 ms. The rest is the card
waiting at about 950 barrier points a frame: these are real dependencies between about 1000
small passes of the game. NVIDIA cards already run the translated compute shaders as native
32-lane waves. The remaining levers are hand-written replacements of the heaviest shaders
(`engine-xbs/shaders/replace`, partly from VODKA), each worth 1-2 %.
