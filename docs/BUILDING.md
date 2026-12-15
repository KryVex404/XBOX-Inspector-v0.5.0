# Building XBOX-Inspector from source

`Inspector.exe` is the launcher (`crates/xbs-app`). The other pieces are built first, and the
launcher embeds them:

| Piece | Source | Where it goes |
|---|---|---|
| Core (`larp.exe`) | `engine-xbs/` | `crates/xbs-app/assets/xbs-core.exe` |
| Core files (shader replacements and others) | `engine-xbs/shaders/replace`, built by the core's build | `crates/xbs-app/assets/xbs-core-files.pack.gz` |
| Shim | `crates/xbs-shim` | `crates/xbs-app/assets/xbs_shim.dll` |
| Trainer | `trainer/` | `crates/xbs-app/assets/mods/trainer/gta6master.dll` |
| DirectStorage runtime | Microsoft's NuGet package `Microsoft.Direct3D.DirectStorage` | `crates/xbs-app/assets/dstorage/dstorage.dll`, `dstoragecore.dll` |

## Tools

- **Windows 11, x64.**
- **Visual Studio 2022 with "Desktop development with C++".** It provides the MSVC compiler and
  the Windows SDK.
- **Rust.** The toolchain is pinned in `rust-toolchain.toml` (launcher) and
  `engine-xbs/rust-toolchain.toml` (core). Run `rustup show` in each folder to install it.
  The release build uses the static CRT: set `RUSTFLAGS=-C target-feature=+crt-static`.
- **CMake 3.20 or newer**, for the trainer.
- **Python 3**, for the packing script.

## Steps

Run these from a "x64 Native Tools Command Prompt for VS 2022", or from PowerShell after
`vcvars64.bat`.

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"

# 1. Core
cd engine-xbs
cargo build --release -p larp
cd ..
copy engine-xbs\target\release\larp.exe crates\xbs-app\assets\xbs-core.exe

# 2. Core files (shader replacements compiled by the core's build into target\shader-replace)
python scripts\pack-core-files.py

# 3. Shim
cargo build --release -p xbs-shim
copy target\release\xbs_shim.dll crates\xbs-app\assets\xbs_shim.dll

# 4. Trainer
cmake -S trainer -B trainer\build -G "Visual Studio 17 2022" -A x64 -DBUILD_TESTING=OFF
cmake --build trainer\build --config Release --target gta6master_module
copy trainer\build\bin\Release\gta6master.dll crates\xbs-app\assets\mods\trainer\

# 5. DirectStorage runtime: unpack the NuGet package (it is a zip) and copy
#    native\bin\x64\dstorage.dll and dstoragecore.dll to crates\xbs-app\assets\dstorage\

# 6. Launcher
cargo build --release -p xbs-app
# target\release\XBOX-Inspector.exe is the program; rename it to Inspector.exe
```

## The shader cache

Changing anything in `engine-xbs/crates/larp-shader` changes the translator's key. The next start
of the game then translates every shader again (10 to 40 minutes). Changes elsewhere keep the
cache.

## Tests

- Core: `cd engine-xbs; cargo test -p larp-shader`
- Launcher: `cargo test -p xbs-app`
