# XBOX-Inspector guide

XBOX-Inspector runs the Xbox Series build 1.0.2.1 of the game on a Windows PC. It is one file,
`Inspector.exe`. Put it in the game's folder, next to `game_scarlett_master.exe`, and
double-click it.

## The launcher

The pages are on the left.

**Home**

- The **Play** button, the start-up progress and the live FPS.
- If heavy programs are open, a card names them with the memory each one takes. These are
  browsers, recorders, chat overlays and other games. Tick the ones to close, or press
  **Close all**. Programs are asked to close as their own window button does, so they can save
  first. A second button closes them outright. The system, the launcher and code editors are
  never listed.
- The **Logs** button shows:
  - time in the game;
  - average, minimum, maximum and current FPS;
  - the FPS graph;
  - the start-up stages with their times;
  - the core's output;
  - past runs.

**Settings:** the same options as the F1 menu in the game, in the same file. A change is saved at
once, and both places show it.

**Mods**

- The built-in trainer: **+** installs it, **−** removes it. Changes take effect from the next
  start of the game.
- Community mods: a catalogue from PortWatch. Each entry has buttons for the author's page and
  the mods folder.

**Documentation:** these guides.

### What happens at start

1. **Preparing.** The built-in core is written to `%LOCALAPPDATA%\XBOX-Inspector\runtime\core\`
   and its hash is checked. Nothing is written to the game folder.
2. **DLSS and driver.** DLSS files are downloaded only with NVIDIA's signature.
3. **Shaders.** The first start of a new core version builds every shader once. A banner and a
   progress bar show in the game window. Later starts read them from the cache, and old caches
   are removed by themselves.
4. **Game.** The Home page shows the core's FPS counter.

While the game starts you can minimise the launcher or open another page. Closing the launcher
before the game is in the world stops the start. Closing it while the game runs closes the game
with it.

## Keys in the game

| Key | Does |
|---|---|
| F1 | settings menu |
| F2 | small panel: FPS, frame time, 1 % lows |
| F3 | large panel: FPS, frame graph, video memory by pool, shaders |
| F4 | first-person view |
| Insert or Home | trainer menu (with the trainer installed) |

## The F3 panel

The big number is the FPS over the last second:

- green: 30 and above;
- amber: 20 to 30;
- coral: under 20.

Below it are:

- the frame-time graph, with hitches in coral;
- 1 % and 0.1 % lows over the last minute;
- the card's load;
- process and video memory, with a bar by the core's pools;
- the count of pipelines built.

## The trainer

Open it with **Insert**. The left side lists its pages:

- Quick switches;
- Player;
- Vehicle;
- Weapons;
- Map;
- World;
- Mods (Lua tabs);
- Settings.

Search finds any mode by name. **Quick switches** has one-click buttons for the most used modes
and **Turn every mode off**. Close the menu (Insert or Esc) to play with the modes on. For
flying, use:

- W, A, S, D to move;
- Space to go up and Ctrl to go down;
- Shift for three times the speed.

## Safe mode

If the game ended without a clean exit (a crash, or the process was ended), the next start runs
once in safe mode:

- windowed;
- no mods;
- no frame generation;
- a separate shader cache.

The start after that is normal. To skip safe mode, set the environment variable
`LARP_SAFE_MODE=0`.

## Files

- Saves and settings: `%LOCALAPPDATA%\XBOX-Inspector\darner-home\data\7952987A\`
- Logs: `%LOCALAPPDATA%\XBOX-Inspector\work\`
- Mods: `%LOCALAPPDATA%\XBOX-Inspector\mods\`; trainer scripts in `%LOCALAPPDATA%\gta6master\scripts\`

The game's files (exe, RPF) are never changed. Every fix is made in memory.
