# XBOX-Inspector

XBOX-Inspector runs the **Xbox Series build 1.0.2.1 of Grand Theft Auto VI** on a Windows PC.
It is a single program, `Inspector.exe`: a launcher with settings, logs and mods, and a built-in
compatibility core that translates the console's graphics and system calls for the PC at run time.

You need your own copy of the game build. XBOX-Inspector does not contain, download or change any
game files: every fix is applied in memory while the game runs.

> Unofficial fan project. Not affiliated with, endorsed by or connected to Rockstar Games,
> Take-Two Interactive or Microsoft.

---

## Contents

- [What you get](#what-you-get)
- [Requirements](#requirements)
- [Install and play](#install-and-play)
- [Settings for your PC](#settings-for-your-pc)
- [Frame generation](#frame-generation)
- [In-game keys](#in-game-keys)
- [Trainer and mods](#trainer-and-mods)
- [Performance](#performance)
- [Story coverage](#story-coverage)
- [Troubleshooting](#troubleshooting)
- [Building from source](#building-from-source)
- [Credits and licence](#credits-and-licence)

---

## What you get

**Launcher**

- **Home:** a Play button, the start-up progress and the live FPS.
- **Logs:** session time, average, minimum and maximum FPS, a frame-time graph and past runs.
- **Settings:** every option of the in-game F1 menu, saved to the same file.
- **Mods:** the built-in trainer, plus a catalogue of community mods.
- **Documentation:** the guides, readable offline.
- A warning about heavy programs running beside the game (browsers, recorders, other games).
  Close the ones you choose, or all of them, in one click.

**Core** (built on the GPL-3.0 larp family of compatibility layers)

- Console shaders translated for DirectX 12, with a cache, so later starts are fast.
- **Streaming that follows your card's memory.** The game's texture and model budget grows and
  shrinks with the free video memory, so textures load sharp instead of staying coarse.
- **Texture heap compaction.** Half-empty heaps are packed together and their memory goes back
  to the game.
- **Near-first texture detail.** When memory runs short, distant textures give way first. The
  road and the walls next to the camera keep their detail.
- **Crash guards.** The game's internal debug traps are stepped over instead of closing it.
  The streaming deadlock check that ended some missions is relieved by giving the stream more
  room.
- The realism pass: lens glow, highlight roll-off and fine grain, adjustable from off to 5x.
- DLSS, FSR, DittoSR or the game's own upscaler; NVIDIA Reflex; HDR10.

## Requirements

| | Minimum | Tested |
|---|---|---|
| Windows | 10 22H2 or 11 (64-bit) | 11 Pro 26200 |
| Graphics | DirectX 12, ray-tracing tier 1.1, 8 GB | RTX 5060 8 GB |
| Processor | 6 cores | Ryzen 5 5600X |
| Memory | 16 GB | 32 GB |
| Storage | SSD, about 15 GB free for the shader cache and logs | NVMe SSD |

NVIDIA (RTX 20 and newer), AMD (RX 6000 and newer) and Intel Arc cards are supported. Install
the newest graphics driver first.

## Install and play

1. Download `Inspector.exe` from the [Releases](../../releases) page (it is too large for the repository itself).
2. Put it in the game's folder, next to `game_scarlett_master.exe`.
3. Double-click it. The launcher opens.
4. Press **Play**.

The first start of a new version builds every shader once. A banner and a progress bar show in
the game window. This takes 10 to 40 minutes, depending on the processor. Later starts take
about a minute.

Nothing is written to the game folder. The core, caches, settings and saves live in
`%LOCALAPPDATA%\XBOX-Inspector\`. Saves are in `darner-home\data\7952987A\`.

## Settings for your PC

Every start uses the **PortWatch Lab testing standard** by default: a 3840x2160 output rendered
at 2560x1440 by the game's own upscaler, with no frame generation and without our realism pass,
so the picture matches the Series X version testers compare against. Of the upscalers the Lab
allows, this one is the fastest. So a tester's first run is a valid report.

To play at the best settings for your hardware, press **Best for my PC** («Лучшие для моего ПК») on the Home page or in
Settings. The launcher reads your graphics card, its real video memory and your monitor, and
sets:

- the output size to your monitor's;
- DLSS on NVIDIA RTX, FSR elsewhere;
- the upscaler mode for your card's class and the output size;
- full textures where the memory holds them;
- the realism pass at 2x.

Every option can then be changed one by one in Settings or in the F1 menu. **PortWatch tester
standard** brings the Lab settings back.

| Your PC | What "Best for my PC" picks |
|---|---|
| RTX xx80/xx90, or 16 GB+ | DLSS Quality at your monitor's size |
| RTX xx70, or 12 GB | DLSS Quality; Balanced at 4K |
| RTX xx60, 8 GB | DLSS Quality at 1080p, Balanced at 1440p, Performance at 4K |
| Under 8 GB | Performance (Ultra Performance at 4K), textures one level down |

- **FSR** needs AMD's FidelityFX runtime, which is not shipped (its SDK 2.4.0 upscaler DLL does
  not load on every PC). To use FSR, put AMD's files in
  `%LOCALAPPDATA%\XBOX-Inspector\runtime\core\fsr\`. The files are
  `amd_fidelityfx_loader_dx12.dll`, `amd_fidelityfx_upscaler_dx12.dll` and
  `amd_fidelityfx_framegeneration_dx12.dll`. Without them, "Best for my PC" picks the game's own
  upscaler on non-NVIDIA cards.
- **Texture detail:** "full" gives the sharpest picture. Use "1 level down" only when the F3
  panel shows the card's memory full.
- **Realism:** our post pass (lens glow, highlight roll-off, fine grain). It is off in the tester
  standard and 2x with "Best for my PC". It costs almost nothing.
- The **Untested** group holds the game's own quality options found in its code: shadows,
  ray-traced shadows, water, volumetrics and draw distances. The lowest values gave +12 % FPS
  with a plainer picture. The highest values need about 10 GB of video memory and run at about
  1 FPS on an 8 GB card, so raise them carefully.

## Frame generation

Frame generation shows extra frames made between the game's real ones. The FPS counter goes up
and motion looks smoother. Input still follows the game's real frame rate, so it is best above
about 40 real FPS.

1. Pick an upscaler: DLSS, FSR or DittoSR.
2. Set **Frame generation** to 2x, 3x, 4x, 5x or 6x.
3. Pick the **Frame generator**:
   - **DLSS** works on RTX 40 and 50 cards; 3x and above need RTX 50.
   - **FSR** works on any card, at 2x.
   - **The layer's own** works on any card, up to 6x.

Frame generation is off by default, so every frame you see is one the game rendered. With it
on, the launcher's Home page shows both numbers: the frames the game rendered, and about how
many reach the screen. For example, with DLSS 4x at 1080p on an RTX 5060, 29 rendered frames
became about 75 on the screen.

After a crash, the next start runs once in **safe mode**: frame generation and mods are off and
the window is windowed. The run after that is normal again.

## In-game keys

| Key | Does |
|---|---|
| F1 | settings menu |
| F2 | small panel: FPS, frame time, 1 % lows |
| F3 | large panel: FPS graph, video memory by pool, shaders |
| F4 | first-person view |
| Insert or Home | trainer menu (with the trainer mod installed) |

## Trainer and mods

**Trainer** (launcher → Mods → **+**): a menu in the game on Insert. It offers:

- God mode, flying (noclip), infinite ammo, never wanted, money and teleports;
- car spawning, weather and time;
- Lua script tabs: cheats, photo mode, races, survival, garage, police control and more.

Its **Quick switches** page turns the most-used modes on and off with one click. The search box
finds any mode by name, and **Turn every mode off** brings back the plain game.

**Community mods:** the Mods page also lists mods from the
[PortWatch catalogue](https://portwatch-vi.xyz/mods/) in these groups:

- multiplayer (SixM, VI:MP, ReVIvedMP, co-op mods);
- phone apps;
- character swaps and AI pedestrians;
- graphics add-ons.

Each entry shows its licence and what players reported working. **Download and install** fetches
the author's latest release into `%LOCALAPPDATA%\XBOX-Inspector\runtime\mods`, where the core
loads `.dll` and `.asi` mods at the next start. Mods with no ready release (source only) say so;
open the author's page for them. These are other people's projects, installed by their own
instructions. Mods can run code with the game, so install only what you trust.

## Performance

Measured on an RTX 5060 8 GB with a Ryzen 5 5600X. The route is a 6-minute drive through the
city. The render size is read from the core's own counter.

| Output | Render | Upscaler | Average FPS |
|---|---|---|---|
| 3840x2160 | 2560x1440 | the game's own | 21 |
| 3840x2160 | 1920x1088 | DLSS performance | 23 |
| 3840x2160 | 1280x720 | DLSS ultra performance | 30 |
| 2560x1440 | 1712x960 | DLSS quality | 29 |
| 1920x1080 | 1280x720 | DLSS quality | 33 |

At the PortWatch Lab standard (2560x1440 render, 4K output, no frame generation), 21 FPS on this
PC is about 31 FPS on the Lab's reference PC (RTX 4070 and Ryzen 7 7700X).

## Story coverage

The story was checked from the prologue to both endings at 33 checkpoints. At each one a save was
loaded, and the run went into the world and played for 2 to 6 minutes. The checks used public
saves and story-skip saves made with the MIT-licensed save editor by 0x000NULL. Every checkpoint
ran without a crash, and missions started by themselves.

## Troubleshooting

- **The game closed and the next start is windowed, with no mods:** that is safe mode, for one
  start after a crash. Start again for the normal mode.
- **Blurry textures:** set Texture detail to "full", and close heavy programs (the launcher lists
  them). Watch the VRAM row on the F3 panel.
- **Low FPS:** pick an upscaler mode one step lower, or a lower Resolution.
- **Logs:** the launcher's Logs button, or `%LOCALAPPDATA%\XBOX-Inspector\work\`.

## Building from source

You need:

- Windows 11;
- Visual Studio 2022 with C++;
- Rust (the version in `rust-toolchain.toml` and `engine-xbs/rust-toolchain.toml`);
- CMake 3.20 or newer;
- Python 3.

```powershell
# 1. The core
cd engine-xbs
cargo build --release -p larp
# 2. The trainer
cmake -S ..\trainer -B ..\trainer\build -A x64 -DBUILD_TESTING=OFF
cmake --build ..\trainer\build --config Release --target gta6master_module
# 3. Put the built pieces where the launcher embeds them
cd ..
copy engine-xbs\target\release\larp.exe crates\xbs-app\assets\xbs-core.exe
copy trainer\build\bin\Release\gta6master.dll crates\xbs-app\assets\mods\trainer\
python scripts\pack-core-files.py
# 4. The launcher
cargo build --release -p xbs-app
```

`docs/BUILDING.md` covers each step: the DirectStorage runtime files, the shim and the shader
replacements.

## Credits and licence

XBOX-Inspector is free software under the **GNU General Public License v3.0**. See `LICENSE`.
It builds on the work of many people:

- **larp / LarpCity** (larpcity/larp) and the larp family: CNF, larp-amd, VODKA. These are
  the compatibility core, GPL-3.0.
- **VODKA** (skuza-oss/vodka) for the texture heap compaction port and the compute shader
  replacements, GPL-3.0.
- **GTAVI Master trainer** (dliedke/gta6master-vodka), MIT.
- **gta6-save-editor** (0x000NULL), MIT. Used for the story checks.
- **Dear ImGui**, MIT. **MinHook**, BSD-2-Clause. **Lua 5.4**, MIT. **D3D12 Memory Allocator**,
  MIT. **Noto Sans** fonts, OFL-1.1.
- **PortWatch** (portwatch-vi.xyz) for the community mod catalogue and the Lab standard.

Full licence texts are in `licenses/` and beside each component. Forks and works based on
XBOX-Inspector must keep the attribution "Based on XBOX-Inspector" (see `NOTICE.md`).

---

Made by the community for players who want to see this game run on their PC.

Happy upcoming Independence Day of Kazakhstan! KryVex and the creators of other projects have given you the opportunity to play this legendary game on PC.

Sorry Rockstar Games))

Thank You CyberLeek | Thank You KryVex