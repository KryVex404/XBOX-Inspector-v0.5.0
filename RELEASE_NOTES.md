# XBOX-Inspector v0.5.0

Run the Xbox Series build 1.0.2.1 of GTA VI on your Windows PC. It is one file: put
`Inspector.exe` in the game's folder and double-click it.

## Download

- **Inspector.exe**: the launcher with the core, the trainer and every runtime file built in.
  You need nothing else besides your own copy of the game build and a current graphics driver.

## Highlights

- **Sharp textures.** The streaming fixes give the game's texture streaming the card's free
  memory. Before, it stayed at the launch budget and was refused tens of millions of loads a
  minute after every world load; now about 5 times fewer. The texture heaps are compacted. Under
  pressure, distant textures give way first and the road under you stays sharp. Full texture
  detail now fits an 8 GB card at a 4K output.
- **Stability.**
  - The story was checked at 33 checkpoints, from the prologue to both endings, with no crash.
  - The streaming deadlock that ended "Buck Me" and "Building a Life" is fixed.
  - The game's debug traps are stepped over instead of closing it.
- **Performance.** On an RTX 5060 8 GB and a Ryzen 5 5600X, at the PortWatch Lab standard
  (2560x1440 render, 4K output, no frame generation), the game runs at about 21 FPS. That is about
  31 FPS on the Lab's reference PC. With DLSS Performance it runs at about 23 FPS, and at 30+ FPS
  with DLSS Ultra Performance or a 1080p output.
- **Settings for any PC.**
  - Testers get the PortWatch Lab standard by default; "Best for my PC" sets everything for
    your card and monitor in one click.
  - Upscalers: DLSS, FSR (FSR 4 where supported), DittoSR or the game's own.
  - Frame generation: DLSS, FSR or the core's own, up to 6x. It is off by default.
  - NVIDIA Reflex and HDR10.
  - Every option is in the launcher and in the F1 menu.
- **Trainer** with a new interface:
  - quick switches;
  - a search across every mode;
  - "turn every mode off";
  - god mode, flying, ammo, money, cars, weather and teleports;
  - 15 Lua mod tabs.
- **Community mods:** a catalogue of PortWatch mods on the Mods page:
  - multiplayer (SixM, VI:MP, ReVIvedMP and co-op);
  - phone apps;
  - character swaps;
  - AI pedestrians;
  - graphics add-ons.
- **A heavy-program warning** before you play: close browsers, recorders or other games in
  one click.

## Install

1. Put `Inspector.exe` next to `game_scarlett_master.exe`.
2. Run it and press **Play**.
3. The first start builds the shaders once, in 10 to 40 minutes. Later starts take about a
   minute.

Nothing is written to the game folder. The game's files are never changed.

## Notes

- The launcher speaks English (default), Russian, Kazakh, Chinese, German and French: pick
  it at the bottom of the left panel.
- After a crash, the next start runs once in safe mode: windowed, with no mods and no frame
  generation.
- Frame generation raises the FPS counter. Input still follows the real frames.
- This is an unofficial fan project, not affiliated with Rockstar Games, Take-Two Interactive or
  Microsoft. Licensed under GPL-3.0; the source is in this repository.

Thank You CyberLeek | Thank You KryVex
