# Switches

Each part of XBOX-Inspector's own work in the core can be switched on its own, for testing or
when something misbehaves on a PC. Set the variable before starting `Inspector.exe`, for
example in a command prompt: `set XBS_REALISM=0 && Inspector.exe`.

## Rules the parts follow

1. **A part is one small piece of the core.** It has its own switch.
2. **A part serves a goal:** video memory, frame time, stability or measurement.
3. **A part measures itself** and writes a line to the log.
4. **A part is on by default only when both hold:**
   - the stability gate passes: a 6-minute drive at the PortWatch Lab standard, with no crash
     or video memory overflow;
   - its gain is larger than the spread between runs, about ±1 FPS.
5. **A part that changes the picture** must make it better or leave it unchanged.

## Variables

| Variable | Default | Effect |
|---|---|---|
| `XBS_REALISM` | `2` | realism pass strength, `0` to `5` |
| `XBS_SLOP_BUDGET_FEED` | on | streaming budget follows the card's free memory |
| `XBS_FEED_HOLD` | on | the fed budget is kept between hand-outs |
| `XBS_FEED_SPARE_MB` | `320` | video memory left spare under the core's target |
| `XBS_VRAM_OVER_MB` | `0` | raises the core's video memory target past the system's budget (experimental) |
| `LARP_COMPACT_TEXTURES` | on | texture heap compaction; `always` runs it even far from the limit |
| `XBS_NEAR_KEEP` | on | the nearest textures keep their detail under pressure |
| `XBS_FAST_UNTHIN` | on | coarsened textures come back faster |
| `XBS_ASSERT_CONTINUE` | on | the game's debug traps are stepped over |
| `XBS_SLOP_CENSUS` | on | the once-a-minute memory and render size lines |
| `XBS_SLOP_LEAN_READ` | on | compressed render targets read as they are |
| `XBS_CARD_HEAP_MB` | `128` | size of the core's buffer heaps (64-256) |
| `XBS_REFUSAL_WAIT_US` | `0` | wait after a refused streaming load (diagnostics) |
| `XBS_MODS` | set by the launcher | DLLs to load into the game, `;`-separated |
| `LARP_SAFE_MODE` | auto | `0` skips the automatic safe mode after a crash |

The core's own variables (`LARP_*`) are listed in `engine-xbs/docs/environment-variables.md`.
