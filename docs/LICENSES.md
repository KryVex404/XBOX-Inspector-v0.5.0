# Licences

XBOX-Inspector is distributed under the **GNU General Public License v3.0** (`LICENSE`). The
core it embeds is GPL-3.0, so the whole program is too. The source of every part is in this
repository.

| Component | Author | Licence | Where |
|---|---|---|---|
| larp / LarpCity core | larpcity and the larp contributors | GPL-3.0 | `engine-xbs/` |
| VODKA (heap compaction, compute shader replacements) | skuza-oss | GPL-3.0 | `engine-xbs/` |
| GTAVI Master trainer | dliedke | MIT | `trainer/` |
| Lua 5.4 | Lua.org, PUC-Rio | MIT | `trainer/` |
| Dear ImGui | Omar Cornut | MIT | trainer and core menus |
| MinHook | Tsuda Kageyu | BSD-2-Clause | `trainer/` |
| D3D12 Memory Allocator | AMD | MIT | `engine-xbs/crates/inspector-gpu/d3d12ma` |
| DirectStorage runtime | Microsoft | Microsoft redistributable licence | embedded in the release only |
| Noto Sans fonts | Google | SIL Open Font License 1.1 | `assets/fonts` |
| Rust crates | their authors | see `licenses/RUST_DEPENDENCIES.md` | |

The story checks used save files made with gta6-save-editor by 0x000NULL (MIT). No save files
are part of this repository.

The community mods named on the launcher's Mods page are separate projects under their own
licences. XBOX-Inspector does not ship them.
