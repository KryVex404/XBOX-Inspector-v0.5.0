//! The engine path: the default way `Inspector.exe` starts the title.
//!
//! `Inspector.exe` carries the VIctory-NVIDIA runtime (GPL-3.0-or-later, built from
//! `ggg/VIctory-NVIDIA-main` with this workspace's toolchain) inside itself. The
//! runtime is a loader: it maps `game_scarlett_master.exe` into its own process,
//! serves the console modules (memory, DirectStorage, XApu, GameInput…) in
//! process and translates the title's command lists and shaders to Direct3D 12.
//! It is the piece that gets past the render barrier our shim path stops at.
//!
//! What this module adds on top of the runtime:
//! - one file: the runtime is written, hash-verified, to
//!   `%LOCALAPPDATA%\XBOX-Inspector\runtime\<sha>\victory.exe`; nothing is written
//!   into the game folder;
//! - a supervised shader precompile before the first play (`victory shaders`): a
//!   child that prints nothing for `STALL` is killed and restarted, and the
//!   runtime resumes from its cache. A broken shader costs one stall, not hours;
//! - a policy that never turns on frame generation (`--framegen` is never passed,
//!   and every frame-generation switch is removed from the child's environment),
//!   at native resolution with no upscaler unless asked (`--dlss off`);
//! - FPS measured from the runtime's own once-every-5-s presentation counters
//!   (`victory_gpu::host: N fps`), reported per phase in
//!   `%LOCALAPPDATA%\XBOX-Inspector\work\play-<ms>\fps-report.json`.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// XBOX-Inspector's engine: one runtime, the XBS core (`engine-xbs/`), made of the
/// modules of every project it merges (see `docs/XBS-CORE-MERGE.md`) and our own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// The XBS core (`engine-xbs/`).
    Core,
}

impl Engine {
    pub const ALL: [Engine; 1] = [Engine::Core];

    pub fn name(self) -> &'static str {
        "xbs-core"
    }

    pub fn from_name(n: &str) -> Option<Engine> {
        match n.to_ascii_lowercase().as_str() {
            "xbs-core" | "core" | "auto" => Some(Engine::Core),
            _ => None,
        }
    }

    fn bytes(self) -> &'static [u8] {
        include_bytes!("../assets/xbs-core.exe")
    }

    /// Files the engine needs beside it (the core's replacement shaders), packed
    /// ([`unpack_files`]).
    fn files(self) -> Option<&'static [u8]> {
        Some(include_bytes!("../assets/xbs-core-files.pack.gz"))
    }

    /// The folder under `runtime\` the engine is written to.
    fn folder(self) -> &'static str {
        "core"
    }

    /// The engine takes settings by `--set` with its `play` command (the core does not).
    fn has_play(self) -> bool {
        false
    }

    /// The precompile command: every shader translated, then the pipelines made.
    fn precompile_verb(self) -> &'static str {
        // The preload in the engine's own window (our design); it prints its
        // progress lines as well, for the stall watchdog.
        "preload-window"
    }
}

/// The default engine: the XBS core, unless `XBS_ENGINE` names another.
pub fn auto_engine() -> Engine {
    std::env::var("XBS_ENGINE").ok().and_then(|n| Engine::from_name(&n)).unwrap_or(Engine::Core)
}

/// Unpacks `packed` (gzip of `[u32 name length][name][u64 length][bytes]`, repeated)
/// into `dir`, once per pack: a mark file holds the pack's hash.
fn unpack_files(packed: &[u8], dir: &Path) -> Result<(), String> {
    use std::io::Read;
    let hash = sha256_hex(packed);
    let mark = dir.join("files.sha256");
    if std::fs::read_to_string(&mark).is_ok_and(|m| m.trim() == hash) {
        return Ok(());
    }
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(packed).read_to_end(&mut raw).map_err(|e| format!("files: {e}"))?;
    fn take<'a>(raw: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8], String> {
        let end = at.checked_add(n).filter(|&e| e <= raw.len()).ok_or("files: cut short")?;
        let part = &raw[*at..end];
        *at = end;
        Ok(part)
    }
    let mut at = 0usize;
    let mut count = 0;
    while at < raw.len() {
        let len = take(&raw, &mut at, 4)?;
        let name_len = u32::from_le_bytes(len.try_into().unwrap_or_default()) as usize;
        let name = String::from_utf8(take(&raw, &mut at, name_len)?.to_vec()).map_err(|e| e.to_string())?;
        if name.contains("..") || name.starts_with(['/', '\\']) || name.contains(':') {
            return Err(format!("files: bad name {name}"));
        }
        let size = u64::from_le_bytes(take(&raw, &mut at, 8)?.try_into().unwrap_or_default()) as usize;
        let bytes = take(&raw, &mut at, size)?;
        let path = dir.join(name.replace('/', "\\"));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        count += 1;
    }
    std::fs::write(&mark, &hash).map_err(|e| e.to_string())?;
    println!("runtime files:    {count} unpacked");
    Ok(())
}

/// No output for this long during the shader precompile: the child is restarted.
/// The last shaders of the archive are the hardest: a run measured gaps of
/// 92 and 128 s between progress lines while still working, so the line is
/// well above them. A hang costs at most this, then the runtime resumes from
/// its cache.
const STALL: Duration = Duration::from_secs(900);
const PRECOMPILE_ATTEMPTS: usize = 6;

/// Switches that would turn frame generation on in the runtime.
const FRAME_GENERATION_SWITCHES: &[&str] = &[
    "DARNER_FRAMEGEN",
    "DARNER_FG",
    "DARNER_FG_TYPE",
    "DARNER_FRAME_GENERATION",
    "DARNER_MFG",
    "DARNER_DLSSG",
    "DLSSG",
    "FSR3_FG",
];

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn local_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("XBOX-Inspector")
}

/// Writes the embedded runtime once per build and verifies it on every start.
pub fn materialize(engine: Engine) -> Result<PathBuf, String> {
    let bytes = engine.bytes();
    let hash = sha256_hex(bytes);
    // One fixed place for every build: the engine marks the pipelines it made by
    // its own path, and the driver keeps its cache by program path too, so a
    // folder per build (`xbs-engine-<hash>`) made every update build all of
    // them again (76,595 pipelines, about an hour). A copy still running from
    // an earlier build cannot be replaced: that start uses the per-build folder.
    let fixed = local_root().join("runtime").join(engine.folder());
    let busy = fixed.join("Inspector.exe").is_file()
        && !std::fs::read(fixed.join("Inspector.exe")).is_ok_and(|b| sha256_hex(&b) == hash)
        && std::fs::OpenOptions::new().write(true).open(fixed.join("Inspector.exe")).is_err();
    let dir = if busy {
        local_root().join("runtime").join(format!("{}-{}", engine.name(), &hash[..16]))
    } else {
        fixed
    };
    // Named after the tool: the taskbar and Task Manager show the file name.
    let exe = dir.join("Inspector.exe");
    let good = std::fs::read(&exe).is_ok_and(|b| sha256_hex(&b) == hash);
    if !good {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let tmp = dir.join("Inspector.exe.tmp");
        std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        let back = std::fs::read(&tmp).map_err(|e| e.to_string())?;
        if sha256_hex(&back) != hash {
            let _ = std::fs::remove_file(&tmp);
            return Err("runtime copy does not match the embedded bytes".into());
        }
        let _ = std::fs::remove_file(&exe);
        std::fs::rename(&tmp, &exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    }
    if let Some(files) = engine.files() {
        unpack_files(files, &dir)?;
    }
    Ok(exe)
}

pub fn runtime_hash(engine: Engine) -> String {
    sha256_hex(engine.bytes())
}

#[derive(Debug, Clone)]
pub struct PlayOptions {
    pub res: String,
    pub dlss: String,
    pub fps_cap: u32,
    /// Stop the title after this long (measurement runs); `None`: until it exits.
    pub seconds: Option<u64>,
    /// The title's own `-skipToIIS`: opening scenes run through quickly.
    pub skip_intro: bool,
    /// `DARNER_KEYS` script (`<seconds>:<key>,…`) for unattended measurement.
    pub keys: Option<String>,
    pub precompile: bool,
    pub extra: Vec<(String, String)>,
    /// `None`: [`auto_engine`].
    pub engine: Option<Engine>,
}

impl Default for PlayOptions {
    fn default() -> Self {
        PlayOptions {
            // The console's own scheme: the scene at 1920x1080, brought to
            // 2560x1440 by the title's own upscaler (no frame generation).
            // Run 5 against run 4: median 11.7 against 10.6 FPS in the world.
            res: "1080to1440".into(),
            // DLSS Super Resolution, quality mode (an upscaler: every frame is
            // rendered, none generated). Same scene and route, 2026-12-03:
            // 19.2-20.2 FPS against 15.3-16.9 with the title's own upscaler.
            dlss: "quality".into(),
            fps_cap: 1000,
            seconds: None,
            skip_intro: false,
            keys: None,
            // One preload, not two: the engine's own start preload (every known
            // pipeline, in our window, skipping what is already made) runs on a
            // new build anyway, so the launcher's pass before it only doubled the
            // wait (run 21: 457 s here, then 38 min there).
            precompile: false,
            extra: Vec::new(),
            engine: None,
        }
    }
}

fn strip_frame_generation(cmd: &mut Command) {
    for name in FRAME_GENERATION_SWITCHES {
        cmd.env_remove(name);
    }
    for (k, _) in std::env::vars() {
        let up = k.to_ascii_uppercase();
        if up.starts_with("DARNER_") && (up.contains("FRAMEGEN") || up.contains("_FG")) {
            cmd.env_remove(&k);
        }
    }
}

/// Supervised `victory preload <package>`: every shader translated, then the
/// pipelines made ahead into the driver cache and the pipeline library, so the
/// intro does not stall on pipeline creation. Done once per runtime build; a
/// stopped preload resumes where it was.
fn precompile(engine: Engine, exe: &Path, root: &Path) {
    // In the engine's home, by runtime build: a new home is precompiled again.
    let build = format!("{}-{}", engine.name(), &runtime_hash(engine)[..16]);
    let marker = engine_home().join(format!("precompiled-{build}.txt"));
    if marker.is_file() {
        println!("shaders:          already precompiled for this runtime build");
        return;
    }
    println!("shaders:          precompiling every shader of the package (first start only)…");
    let started = Instant::now();
    for attempt in 1..=PRECOMPILE_ATTEMPTS {
        let mut cmd = Command::new(exe);
        cmd.env("DARNER_HOME", engine_home());
        cmd.arg(engine.precompile_verb()).arg(root);
        // On an 8 GB card the driver runs out of memory making many pipelines at once.
        let v = vram_mib();
        if v > 0 && v <= 8 * 1024 + 512 && engine.has_play() {
            cmd.env("DARNER_PRELOAD_JOBS", "4");
        }
        cmd.current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        strip_frame_generation(&mut cmd);
        let Ok(mut child) = cmd.spawn() else {
            println!(
                "shaders:          the runtime did not start; shaders will be made while playing"
            );
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        for pipe in [
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let mut shown = Instant::now();
        let stalled = loop {
            match rx.recv_timeout(STALL) {
                Ok(line) => {
                    if shown.elapsed() > Duration::from_secs(10) {
                        shown = Instant::now();
                        let clean = strip_ansi(&line);
                        println!(
                            "                  {}",
                            clean.chars().take(150).collect::<String>()
                        );
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break true,
            }
        };
        if stalled {
            let _ = child.kill();
            let _ = child.wait();
            println!(
                "shaders:          no progress for {} s: restarting where it stopped (attempt {attempt}/{PRECOMPILE_ATTEMPTS})",
                STALL.as_secs()
            );
            continue;
        }
        let code = child.wait().ok().and_then(|s| s.code());
        if code == Some(10) {
            println!("shaders:          \"play now\": what is built is kept, the rest is made while playing");
            return;
        }
        if code == Some(11) {
            println!("shaders:          closed from the preload window: the game is not started");
            std::process::exit(0);
        }
        let ok = code == Some(0);
        if ok {
            let _ = std::fs::write(
                &marker,
                format!("precompiled in {:.0} s\n", started.elapsed().as_secs_f64()),
            );
            println!(
                "shaders:          done in {:.0} s",
                started.elapsed().as_secs_f64()
            );
            return;
        }
        println!("shaders:          the precompile ended with an error (attempt {attempt}/{PRECOMPILE_ATTEMPTS})");
    }
    println!("shaders:          left to be made while playing");
}

/// Before a start: what else holds the memory the title needs. Measured in run
/// 20261202-162023 on this PC: two Python processes held ~27 GB of commit and one
/// of them, with another game and the browsers, most of the 8 GB card; the world
/// then waited 10 s a frame on a texture queue with no room. Nothing is closed
/// here; the user is told what to close.
pub fn preflight() {
    let ps = "Get-Process | Where-Object { $_.PrivateMemorySize64 -gt 1.5GB -and $_.Name -notmatch '^(victory|Inspector|XBOX-Inspector|MsMpEng|Memory Compression)$' } | Sort-Object PrivateMemorySize64 -Descending | ForEach-Object { '{0} (pid {1}): {2:N1} GB' -f $_.Name, $_.Id, ($_.PrivateMemorySize64/1GB) }";
    let heavy = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let vram_used = Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|t| {
            let mut it = t
                .lines()
                .next()?
                .split(',')
                .map(|v| v.trim().parse::<u64>().ok());
            Some((it.next()??, it.next()??))
        });
    // Programs drawing on the graphics card right now (games in the background,
    // browsers and launchers with hardware acceleration). Measured on this PC,
    // 2026-12-03: with Roblox, Steam, Epic, Chrome and Edge open the open world
    // ran at 8.4-9.1 FPS; with them closed, 12.6-16.2 FPS on the same scene.
    let gpu_ps = r"$s = (Get-Counter '\GPU Engine(*engtype_3D)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples | Where-Object CookedValue -gt 0.5; $by = @{}; foreach ($x in $s) { if ($x.InstanceName -match 'pid_(\d+)_') { $by[[int]$Matches[1]] += $x.CookedValue } }; $by.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { $p = Get-Process -Id $_.Key -ErrorAction SilentlyContinue; if ($p -and $p.Name -notmatch '^(dwm|Inspector|XBOX-Inspector|explorer|claude)$') { '{0} (pid {1}): {2:N0} % of the card' -f $p.Name, $p.Id, $_.Value } }";
    let gpu_users = Command::new("powershell")
        .args(["-NoProfile", "-Command", gpu_ps])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let busy: Vec<&str> = gpu_users.lines().filter(|l| !l.trim().is_empty()).collect();
    if !busy.is_empty() {
        println!("preflight:        these programs are using the graphics card now; close them for full FPS (up to +50 % measured):");
        for l in &busy {
            println!("                  - {l}");
        }
    }
    let lines: Vec<&str> = heavy.lines().filter(|l| !l.trim().is_empty()).collect();
    if !lines.is_empty() {
        println!("preflight:        other programs hold memory the title needs (close them for the 3D scene):");
        for l in &lines {
            println!("                  - {l}");
        }
    }
    if let Some((used, total)) = vram_used {
        if total > 0 && used * 100 / total > 25 {
            println!(
                "preflight:        the graphics card already has {used} of {total} MiB in use before the title starts; close other games, GPU compute (Python/AI) and browsers"
            );
        }
    }
}

/// Local VRAM in MiB of the first NVIDIA card (`nvidia-smi`), 0 when unknown.
fn vram_mib() -> u64 {
    Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|t| t.lines().next().and_then(|l| l.trim().parse().ok()))
        .unwrap_or(0)
}


/// System commit free now, in GiB (`GlobalMemoryStatusEx`'s available page file).
fn free_commit_gb() -> Option<u64> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "[math]::Floor((Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory / 1MB)",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Free local VRAM in MiB as the driver reports it now (`nvidia-smi`), 0 when unknown.
#[allow(dead_code, reason = "used by the old engine's memory lines")]
fn vram_free_mib() -> u64 {
    Command::new("nvidia-smi")
        .args(["--query-gpu=memory.free", "--format=csv,noheader,nounits"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|t| t.lines().next().and_then(|l| l.trim().parse().ok()))
        .unwrap_or(0)
}

/// XBOX-Inspector's memory governor for cards of 12 GB and less: the world's
/// textures do not all fit, so the engine's three levers are set from what the
/// card has free at the start, none of which lowers the picture:
/// - textures that find no room are made in the PC's memory and read over the
///   bus (foxhound's module), not left black;
/// - idle textures shown by slots are let go under pressure and made again at
///   their next use (`DARNER_SLOT_EVICT`, the engine's own);
/// - copies of textures idle for seconds are let go past a soft line sized to
///   the card's free memory less the render-target reserve
///   (`DARNER_TEXTURE_SOFT_MB`: it never refuses a new copy, unlike a hard
///   budget, which turned scenes black).
#[allow(dead_code, reason = "the old engine's lines, kept for a measured comparison")]
pub fn memory_governor(vram: u64, free: u64) -> Vec<(&'static str, String)> {
    // From the card's whole size, not from what happens to be free at the
    // start: another program's passing use set a 1,024 MB line in run
    // 20261202-171821, and the engine let go of textures the scene drew with.
    let usable = if free > 0 {
        free.max(vram * 3 / 4).min(vram)
    } else {
        vram * 7 / 8
    };
    let soft = usable.saturating_sub(1536 + 512).max(vram * 5 / 8);
    vec![
        ("DARNER_TEXTURES_IN_PC", "1".to_string()),
        ("DARNER_TEXTURES_BACK", "1".to_string()),
        ("DARNER_FIRST_HOLD", "1".to_string()),
        ("DARNER_SLOT_EVICT", "1".to_string()),
        ("DARNER_SLOT_EVICT_PERCENT", "85".to_string()),
        ("DARNER_TEXTURE_SOFT_MB", soft.to_string()),
    ]
}

/// DLSS needs NVIDIA's Streamline files (NVIDIA's own GitHub, signed, ~70 MB):
/// fetched once by the engine's `get-dlss` into the home, as the engine would ask
/// to at a console prompt nobody sees here. The F1 menu's saved DLSS mode takes
/// precedence over the start's, so an `off` an earlier version of this tool
/// saved there is brought to the start's mode.
fn ensure_dlss(mode: &str) {
    let home = engine_home();
    if mode == "off" {
        return;
    }
    let bin = home.join("nvidia-sdk").join("Streamline").join("bin").join("x64");
    if !bin.join("sl.interposer.dll").is_file() || !bin.join("nvngx_dlss.dll").is_file() {
        println!("dlss:             fetching NVIDIA's DLSS files once (github.com/NVIDIA-RTX/Streamline)…");
        let ok = fetch_nvidia_sdks(&home.join("nvidia-sdk"));
        if !ok {
            println!("dlss:             not fetched: the title's own upscaler is used");
        }
    }
    // Once: a player who turns DLSS off in F1 afterwards keeps it off.
    let once = home.join("dlss-defaulted.txt");
    if once.is_file() {
        return;
    }
    let _ = std::fs::write(&once, "DLSS quality set as the default once
");
    let settings = home.join("darner-settings.txt");
    if let Ok(text) = std::fs::read_to_string(&settings) {
        if text.lines().any(|l| l.trim() == "DARNER_MENU_DLSS=off") {
            let _ = std::fs::write(&settings, text.replace("DARNER_MENU_DLSS=off", &format!("DARNER_MENU_DLSS={mode}")));
        }
    }
}

/// NVIDIA's Streamline files (DLSS, DLSS frame generation, Reflex) from NVIDIA's own
/// GitHub releases into `to`: `assets/get-nvidia-sdks.ps1` (every DLL must carry NVIDIA's
/// Authenticode signature, else it is removed). Whether every file arrived.
fn fetch_nvidia_sdks(to: &Path) -> bool {
    const SCRIPT: &str = include_str!("../assets/get-nvidia-sdks.ps1");
    const FILES: [&str; 8] = [
        "sl.interposer.dll", "sl.common.dll", "sl.dlss.dll", "sl.dlss_g.dll",
        "sl.reflex.dll", "sl.pcl.dll", "nvngx_dlss.dll", "nvngx_dlssg.dll",
    ];
    if std::fs::create_dir_all(to).is_err() {
        return false;
    }
    let script = to.join("get-nvidia-sdks.ps1");
    if std::fs::write(&script, SCRIPT).is_err() {
        return false;
    }
    let ran = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-To")
        .arg(to)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&script);
    let bin = to.join("Streamline").join("bin").join("x64");
    ran && FILES.iter().all(|f| bin.join(f).is_file())
}

/// Once: a desktop shortcut to this Inspector.exe, named after the game and
/// with the game's logo as its icon, so it starts like an installed program
/// (a `.lnk`: no ".exe" shows, and the player may rename it; a shortcut renamed
/// or removed is not made again).
fn ensure_desktop_shortcut(root: &Path) {
    // At every start: the shortcut is put back if it is gone and points at this folder's
    // Inspector.exe, so a new Inspector.exe dropped in place of the old one starts from it
    // as before (the saves and settings live in %LOCALAPPDATA%, not beside the exe).
    let once = local_root().join("desktop-shortcut.txt");
    const SCRIPT: &str = include_str!("../../../scripts/desktop-shortcut.ps1");
    let dir = local_root().join("icon");
    let _ = std::fs::create_dir_all(&dir);
    let script = dir.join("desktop-shortcut.ps1");
    if std::fs::write(&script, SCRIPT).is_err() {
        return;
    }
    let made = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Game")
        .arg(root)
        .arg("-IconDir")
        .arg(&dir)
        .stdin(Stdio::null())
        .output();
    match made {
        Ok(o) if o.status.success() => {
            println!("desktop:          {}", String::from_utf8_lossy(&o.stdout).trim());
            let _ = std::fs::write(&once, "made once
");
        }
        _ => println!("desktop:          no shortcut made"),
    }
}

/// The title's own graphics settings (its `settings.xml`, `advancedGraphics`),
/// set once: detailed models and grass to 0.75 of their distance (762 m instead
/// of 1,000 m: "high" instead of "ultra"). Same route, 2026-12-04: 17.5-19.2 FPS
/// against 11.6-15.6, and the texture backlog shorter (median 2,740 against
/// 4,235), so fewer low-detail models in cutscenes. Values a player changes
/// afterwards are kept.
fn ensure_game_settings() {
    // At every start, not once: only the title's shipped value (1.0) is
    // changed, so a distance a player picks is kept, and a settings file put
    // back to the shipped one (by the title, a reset, a restored copy) is
    // corrected again.
    let home = engine_home();
    let file = home.join("data").join("7952987A").join("storage").join("settings").join("settings.xml");
    let Ok(text) = std::fs::read_to_string(&file) else {
        // Not written yet (first start): set at the next one.
        return;
    };
    let mut out = text.clone();
    // Step 4 (FPS): models at 0.6 of the title's distance, grass at 0.5 (0.75 alone gave
    // +19-60 % in the open world; draws are what the card and the CPU thread spend on).
    for (key, want) in [("lodScale", "0.600000"), ("grassLod", "0.500000")] {
        for from in ["1.000000", "0.750000"] {
            out = out.replace(&format!("<{key} value=\"{from}\" />"), &format!("<{key} value=\"{want}\" />"));
        }
    }
    // The title raises at most 5 textures a frame to full detail (its own
    // setting): at 15 FPS a change of shot needing thousands left people grey
    // for seconds. 200 (2026-12-04, same cutscene): the pool's people and the lead's face in full
    // colour where they were grey.
    // Step 5 (cutscenes): 1000 a frame, so a cut's thousands of textures go to full detail at once.
    for shipped in ["5", "60", "200"] {
        out = out.replace(&format!("<maxTexUpgradesPerFrame value=\"{shipped}\" />"), "<maxTexUpgradesPerFrame value=\"1000\" />");
    }
    if out != text {
        let backup = file.with_extension("xml.before-inspector");
        if !backup.is_file() {
            let _ = std::fs::copy(&file, &backup);
        }
        if std::fs::write(&file, &out).is_ok() {
            println!("game settings:    models 0.6 and grass 0.5 distance, 1000 texture upgrades a frame (the title's own settings)");
        }
    }
}

/// The engine's own home (settings, caches, logs), apart from any other copy of
/// VIctory on this PC: `%LOCALAPPDATA%\victory` held F1 settings another run
/// saved (DLSS ultra performance, frame generation 3x), which took precedence
/// over ours, loaded NVIDIA Streamline and, without its per-present bookkeeping,
/// let video memory pile up until the GPU was reset (device removed 0x887A0006).
/// What the core starts with, from the player's choices in the Darner engine's F1 menu
/// (`darner-settings.txt`), so a player keeps them: the console, the DLSS mode and the
/// menu language. Without them: Series S on cards of 10 GB or less (the core's own advice
/// for 8-12 GB), DLSS quality, English.
struct CoreChoice {
    console: &'static str,
    mode: &'static str,
    language: &'static str,
    /// The frame-rate cap: the title's own is 30 (the console's); 60 unless the player
    /// chose 30 or 40.
    fps: &'static str,
    /// Borderless full screen (unless the player turned it off in F1), and HDR when the
    /// player turned it on: the core takes these by the environment only (Alt+Enter
    /// still switches the window in the game).
    borderless: bool,
    hdr: bool,
}

impl CoreChoice {
    fn read() -> CoreChoice {
        let text = std::fs::read_to_string(engine_home().join("darner-settings.txt")).unwrap_or_default();
        let get = |key: &str| {
            text.lines()
                .filter_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
                .last()
                .map(|v| v.trim().to_ascii_lowercase())
                .unwrap_or_default()
        };
        let console = match get("DARNER_MENU_CONSOLE").as_str() {
            "series-x" => "series-x",
            "series-s" => "series-s",
            // Series X by default (the player's choice in F1 wins once made).
            _ => "series-x",
        };
        let mode = match get("DARNER_MENU_DLSS").as_str() {
            "performance" => "performance",
            "balanced" => "balanced",
            "ultraperformance" => "ultra performance",
            "dlaa" => "native",
            _ => "quality",
        };
        // Our five languages, all in the core's menu (Kazakh and Arabic merged in).
        let language = match get("DARNER_MENU_LANG").as_str() {
            "ru" => "ru",
            "kk" => "kk",
            "ar" => "ar",
            "zh" => "zh-CN",
            _ => "en",
        };
        let fps = match get("DARNER_MENU_FPS").as_str() {
            "30" => "30",
            "40" => "40",
            _ => "60",
        };
        let borderless = get("DARNER_FULLSCREEN") != "0";
        let hdr = get("DARNER_HDR") == "1";
        CoreChoice { console, mode, language, fps, borderless, hdr }
    }
}

/// The card's dedicated memory in MiB (the first adapter Windows lists), if known.
fn vram_total_mib() -> Option<u64> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -like '*NVIDIA*' -or $_.Name -like '*Radeon*' } | Select-Object -First 1).AdapterRAM"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let bytes: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    // AdapterRAM is a 32-bit field: 4 GB or more reads as 4095 MiB; treat that as "8 GB class".
    Some((bytes >> 20).max(if bytes >= 0xFFF0_0000 { 8192 } else { 0 }))
}

/// The core's settings file (`<data>\7952987A\settings.ini`): once, our defaults put in
/// over its `default` values (DLSS, the player's mode, the language); after that the
/// player's F10 choices stay. Whether the file is not there yet (a first start).
fn core_settings(choice: &CoreChoice) -> bool {
    let file = engine_home().join("data").join("7952987A").join("settings.ini");
    let Ok(text) = std::fs::read_to_string(&file) else { return true };
    let mark = engine_home().join("core-settings-defaulted.txt");
    if mark.is_file() {
        return false;
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let key = line.split('=').next().unwrap_or("").trim();
        let is_default = line.split('=').nth(1).is_some_and(|v| v.split(';').next().unwrap_or("").trim() == "default");
        let want = match key {
            // The upscaler and its mode are this PC's (`hardware_defaults`, run after this).
            "language" if is_default => Some(choice.language),
            _ => None,
        };
        match want {
            Some(v) => out.push_str(&format!("{key} = {v}")),
            None => out.push_str(line),
        }
        out.push_str("\r\n");
    }
    if std::fs::write(&file, out).is_ok() {
        let _ = std::fs::write(&mark, "language set once in the core's settings.ini\n");
        println!("core settings:    language {} set once (F10 keeps your changes)", choice.language);
    }
    false
}

/// What this PC has, for [`hardware_defaults`]: the graphics card's name and memory, and the
/// main display's size.
pub(crate) struct Hardware {
    pub(crate) gpu_label: String,
    pub(crate) gpu: String,
    pub(crate) vram_mib: u64,
    pub(crate) screen: (u32, u32),
}

pub(crate) fn hardware() -> Hardware {
    // The card's memory from the display class's registry (`HardwareInformation.qwMemorySize`,
    // 64-bit; WMI's AdapterRAM stops at 4 GB) and its name and the screen from WMI.
    let script = r#"$v = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notlike '*Basic*' -and $_.Name -notlike '*Virtual*' -and $_.Name -notlike '*Parsec*' } | Select-Object -First 1
$mem = 0
Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | ForEach-Object {
  $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
  if ($p.DriverDesc -eq $v.Name -and $p.'HardwareInformation.qwMemorySize') { $mem = [uint64]$p.'HardwareInformation.qwMemorySize' }
}
if ($mem -eq 0) { $mem = [uint64]$v.AdapterRAM }
"{0}|{1}|{2}|{3}" -f $v.Name, $mem, $v.CurrentHorizontalResolution, $v.CurrentVerticalResolution"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    let mut parts = out.split('|');
    let gpu = parts.next().unwrap_or("").trim().to_owned();
    let vram_mib = parts.next().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0) >> 20;
    let w = parts.next().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(1920);
    let h = parts.next().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(1080);
    let gpu_label = format!("{gpu}, {} GB, экран {w}x{h}", (vram_mib + 512) / 1024);
    Hardware { gpu_label, gpu, vram_mib, screen: (w, h) }
}

/// The settings for this PC, from its card and screen (XBOX-Inspector's own table, measured on
/// an RTX 5060 8 GB): the output at the screen's own size (one of the core's sizes, never
/// larger), NVIDIA's DLSS on RTX cards and FSR elsewhere, the upscaler's mode by the card's class
/// and the output's size, full textures where the memory holds them. Frame generation stays off.
pub(crate) fn settings_for(hw: &Hardware) -> Vec<(&'static str, &'static str)> {
    let name = hw.gpu.to_ascii_uppercase();
    let nvidia_rtx = name.contains("NVIDIA") && name.contains("RTX");
    // The model number's last two digits (RTX 4070 -> 70, RX 7800 -> 80, Arc A770 -> 70).
    let model: u32 = name
        .split(|c: char| !c.is_ascii_digit())
        .filter(|d| d.len() >= 3)
        .last()
        .and_then(|d| d[d.len() - 2..].parse().ok())
        .unwrap_or(60);
    let vram = if hw.vram_mib == 0 { 8192 } else { hw.vram_mib };
    let (w, h) = hw.screen;
    let output = if w >= 5120 && h >= 1440 && h < 2160 {
        "5120x1440"
    } else if w >= 3840 && h >= 2160 {
        "3840x2160"
    } else if w >= 3440 && h >= 1440 {
        "3440x1440"
    } else if w >= 2560 && h >= 1440 {
        "2560x1440"
    } else if w >= 1920 && h >= 1080 {
        "1920x1080"
    } else if w >= 1664 {
        "1664x936"
    } else {
        "1280x720"
    };
    let big = matches!(output, "3840x2160" | "5120x1440");
    let mid = matches!(output, "2560x1440" | "3440x1440");
    // Class: 3 top (xx80/xx90 or 16 GB+), 2 upper (xx70, 12 GB+), 1 entry (xx60, 8 GB), 0 low.
    let class = if model >= 80 || vram >= 16_000 {
        3
    } else if model >= 70 || vram >= 11_500 {
        2
    } else if vram >= 7_500 {
        1
    } else {
        0
    };
    let mode = match (class, big, mid) {
        (3, _, _) => "quality",
        (2, true, _) => "balanced",
        (2, _, _) => "quality",
        (1, true, _) => "performance",
        (1, _, true) => "balanced",
        (1, _, _) => "quality",
        (_, true, _) => "ultra performance",
        _ => "performance",
    };
    let textures = if vram >= 7_500 { "full" } else { "1 level down" };
    vec![
        ("resolution", output),
        // FSR's runtime is not shipped (AMD's SDK 2.4.0 upscaler DLL is a bad image off AMD's driver): the game's own upscaler elsewhere.
        ("upscaler", if nvidia_rtx { "dlss" } else { "off" }),
        ("upscaler_mode", mode),
        ("texture_detail", textures),
        ("frame_generation", "off"),
        ("realism", "2x"),
    ]
}

/// PortWatch Lab's testing standard (lab-engine.js SETTINGS_RULE): a 3840x2160 output rendered
/// at 2560x1440, no frame generation. Of the upscalers the rule allows (DLSS or FSR Quality, XeSS
/// Ultra Quality, the game's own at 67 %), the game's own is the fastest here: 19.7 FPS on an RTX
/// 5060 8 GB against less with DLSS Quality, and 0.6 GB less of the card's memory.
pub(crate) const LAB_STANDARD: &[(&str, &str)] = &[
    ("resolution", "3840x2160"),
    ("upscaler", "off"),
    ("upscaler_mode", "quality"),
    ("texture_detail", "full"),
    ("frame_generation", "off"),
    // PortWatch rates the picture against the Series X: our realism pass (glow, grain) is not on it.
    ("realism", "off"),
];

/// Once: the Lab standard ([`LAB_STANDARD`]) put into the core's settings.ini where the player
/// has not chosen yet (the option still `default`), so a tester's first start is a valid report.
/// After that every choice in the launcher (its "best for my PC" button, the Settings page) or
/// the F1 menu is the player's.
fn hardware_defaults() {
    let mark = engine_home().join("lab-defaults-v1.txt");
    if mark.is_file() {
        return;
    }
    let file = engine_home().join("data").join("7952987A").join("settings.ini");
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let mut out = String::with_capacity(text.len());
    let mut put = Vec::new();
    for line in text.lines() {
        let key = line.split('=').next().unwrap_or("").trim();
        let is_default = line.split('=').nth(1).is_some_and(|v| v.trim() == "default");
        match LAB_STANDARD.iter().find(|(k, _)| *k == key) {
            Some((k, v)) if is_default && !line.trim_start().starts_with(';') => {
                out.push_str(&format!("{k} = {v}"));
                put.push(format!("{k}={v}"));
            }
            _ => out.push_str(line),
        }
        out.push_str("\r\n");
    }
    if std::fs::write(&file, out).is_ok() {
        let note = if put.is_empty() { "nothing at default".to_owned() } else { put.join(", ") };
        let _ = std::fs::write(&mark, format!("PortWatch Lab standard: {note}\n"));
        println!("settings:         PortWatch Lab standard put in: {note}");
    }
}

/// The NVIDIA driver's shader heap for the core: at its default of 512 MB the card stops with
/// "device removed" (0x887A0005; three of twelve runs on an RTX 5060, 2026-12-07). Once, on an
/// NVIDIA card, the core's own `nv-profile` is run with Windows' administrator prompt (the
/// player approves it or not) for 1024 MB on cards of 10 GB or less, 2048 above.
fn core_shader_heap(exe: &Path) {
    let mark = local_root().join("shader-heap-asked.txt");
    if mark.is_file() {
        return;
    }
    let nvidia = Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name -join ';'"])
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("nvidia"));
    let _ = std::fs::write(&mark, "asked once\n");
    if !nvidia {
        return;
    }
    let mb = if vram_total_mib().is_some_and(|m| m > 10_240) { "2048" } else { "1024" };
    println!("shader heap:      asking Windows once to set NVIDIA's shader heap to {mb} MB (stops 'device removed' crashes)");
    let script = format!(
        "Start-Process -FilePath '{}' -ArgumentList 'nv-profile','--mb','{mb}' -Verb RunAs -Wait -WindowStyle Hidden",
        exe.display().to_string().replace('\'', "''")
    );
    let _ = Command::new("powershell").args(["-NoProfile", "-Command", &script]).stdin(Stdio::null()).status();
}

/// The NVIDIA driver check (`driver_update.ps1`): on an NVIDIA card with a driver older than
/// DLSS 5 needs, the player is asked; on yes NVIDIA's official driver for their card is
/// downloaded from nvidia.com, its signature checked and its installer started with Windows'
/// administrator prompt. Before the core starts (a driver install under a running game ends it).
fn core_driver() {
    if std::env::var("XBS_DRIVER_CHECK").is_ok_and(|v| v.trim() == "0") {
        return;
    }
    let script = local_root().join("driver_update.ps1");
    if std::fs::write(&script, include_str!("driver_update.ps1")).is_err() {
        return;
    }
    let dir = local_root().join("drivers");
    let out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Dir")
        .arg(&dir)
        .stdin(Stdio::null())
        .output();
    if let Ok(out) = out {
        for line in String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty()) {
            println!("{line}");
        }
    }
}

/// Whether `file` carries a valid Authenticode signature of NVIDIA Corporation.
fn signed_by_nvidia(file: &Path) -> bool {
    let script = format!(
        "$s = Get-AuthenticodeSignature -LiteralPath '{}'; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match 'O=NVIDIA Corporation') {{ 'yes' }}",
        file.display().to_string().replace('\'', "''")
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "yes")
}

/// The core finds NVIDIA's DLSS files in `dlss` beside it: copied there from where the
/// fetch put them (NVIDIA's own files, fetched from NVIDIA's GitHub; never shipped by us).
/// DLSS 5 (`nvngx_dlssnr.dll`) is not fetched: a player who has NVIDIA's file puts it beside
/// Inspector.exe (or in the fetch folder) and it is taken, only if NVIDIA signed it.
fn core_dlss_folder(exe: &Path) {
    let Some(dir) = exe.parent().map(|d| d.join("dlss")) else { return };
    let from = engine_home().join("nvidia-sdk").join("Streamline").join("bin").join("x64");
    let _ = std::fs::create_dir_all(&dir);
    for name in ["nvngx_dlss.dll", "nvngx_dlssg.dll"] {
        let (src, dst) = (from.join(name), dir.join(name));
        let same = std::fs::metadata(&src).ok().zip(std::fs::metadata(&dst).ok()).is_some_and(|(a, b)| a.len() == b.len());
        if src.is_file() && !same {
            let _ = std::fs::copy(&src, &dst);
        }
    }
    let dst = dir.join("nvngx_dlssnr.dll");
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("nvngx_dlssnr.dll")));
    for src in beside.into_iter().chain([from.join("nvngx_dlssnr.dll")]) {
        let same = std::fs::metadata(&src).ok().zip(std::fs::metadata(&dst).ok()).is_some_and(|(a, b)| a.len() == b.len());
        if src.is_file() && !same && signed_by_nvidia(&src) {
            if std::fs::copy(&src, &dst).is_ok() {
                println!("dlss 5:           NVIDIA's nvngx_dlssnr.dll taken from {}", src.display());
            }
            break;
        }
    }
    if dst.is_file() {
        println!("dlss 5:           nvngx_dlssnr.dll present (DLSS-NR)");
    }
}

pub fn engine_home() -> PathBuf {
    let home = local_root().join("darner-home");
    let _ = std::fs::create_dir_all(&home);
    seed_caches(&home);
    home
}

/// Once, into a new home: the shader and pipeline caches earlier runs left in
/// `%LOCALAPPDATA%\victory\cache` (translations, the pipeline library and the
/// list of pipelines the title used), never its settings. Without them the
/// first world frames were black at under 1 FPS while thousands of pipelines
/// were made in play.
fn seed_caches(home: &Path) {
    let done = home.join("seeded.txt");
    if done.is_file() {
        return;
    }
    if let Some(old) =
        std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("darner").join("cache"))
    {
        for part in ["shaders", "pipelines"] {
            let (from, to) = (old.join(part), home.join("cache").join(part));
            if from.is_dir() {
                let _ = copy_tree(&from, &to);
            }
        }
    }
    let _ = std::fs::write(
        &done,
        "caches seeded
",
    );
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &target)?;
        } else if !target.exists() {
            std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(())
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// One presentation counter of the runtime: `… victory_gpu::host: 580.6 fps, 1.7 ms/frame (…), 14 draws/frame …`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FpsSample {
    pub time: String,
    pub fps: f64,
    pub ms_per_frame: f64,
    pub draws_per_frame: f64,
}

pub fn parse_fps_line(line: &str) -> Option<FpsSample> {
    let clean = strip_ansi(line);
    // The engine's counter line: `darner_gpu::host:` (or the older `victory_gpu::host:`).
    let (at, tag) = ["inspector_gpu::host: ", "larp_gpu::host: ", "darner_gpu::host: ", "victory_gpu::host: "]
        .iter()
        .find_map(|tag| clean.find(tag).map(|at| (at, *tag)))?;
    let rest = &clean[at + tag.len()..];
    let (fps, rest) = rest.split_once(" fps, ")?;
    let fps: f64 = fps.trim().parse().ok()?;
    let (ms, rest) = rest.split_once(" ms/frame")?;
    let ms: f64 = ms.trim().parse().ok()?;
    let draws = rest
        .split_once(" draws/frame")
        .and_then(|(head, _)| head.rsplit([' ', ',']).next())
        .and_then(|d| d.trim().parse().ok())
        .unwrap_or(0.0);
    Some(FpsSample {
        time: clean.split_whitespace().next().unwrap_or("").to_string(),
        fps,
        ms_per_frame: ms,
        draws_per_frame: draws,
    })
}

/// A run's samples split into the phase before the 3D world and the world.
/// The world is recognised by its draw load: the intro, legal screens and menus
/// draw a few dozen calls a frame, the 3D scene hundreds to thousands.
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct PhaseFps {
    pub samples: usize,
    pub min: f64,
    pub median: f64,
    pub max: f64,
}

fn phase(v: &[f64]) -> PhaseFps {
    if v.is_empty() {
        return PhaseFps::default();
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    PhaseFps {
        samples: s.len(),
        min: s[0],
        median: s[s.len() / 2],
        max: s[s.len() - 1],
    }
}

pub const WORLD_DRAWS: f64 = 200.0;

/// Under this rate with a menu's draw load, the title is loading, not showing a menu.
/// (A menu stalling on pipeline creation was measured at 31 FPS in the first run.)
pub const LOAD_FPS: f64 = 10.0;

#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct FpsReport {
    pub frame_generation: &'static str,
    pub measured_from: &'static str,
    pub before_3d: PhaseFps,
    pub world_3d: PhaseFps,
    pub reached_3d: bool,
    /// Counters during the world load (after the menus, before the 3D scene).
    pub loading_samples: usize,
    pub targets: serde_json::Value,
    pub samples: Vec<FpsSample>,
}

pub fn report(samples: Vec<FpsSample>) -> FpsReport {
    // Samples while loading (a handful of draws after the world was seen) count to the world.
    // A counter with no draws is a loading pause with nothing presented, not a frame rate.
    let samples: Vec<FpsSample> = samples
        .into_iter()
        .filter(|s| s.draws_per_frame > 0.0)
        .collect();
    // The intro and menus end where the world load begins: the first counter under
    // LOAD_FPS (a load stalls presenting). After it, counters with a
    // world's draw load are the 3D scene; the rest is the load itself.
    let load_start = samples
        .iter()
        .position(|s| s.fps < LOAD_FPS)
        .unwrap_or(samples.len());
    // The world comes after the intro and menus: a heavy counter before them
    // (the start, while the engine sets up) is not the 3D scene.
    let menu_seen = samples
        .iter()
        .position(|s| s.draws_per_frame < WORLD_DRAWS && s.fps >= LOAD_FPS)
        .unwrap_or(0);
    let first_world = samples
        .iter()
        .enumerate()
        .skip(menu_seen.max(load_start.min(samples.len())))
        .find(|(_, s)| s.draws_per_frame >= WORLD_DRAWS)
        .map(|(i, _)| i);
    let load_start = samples[menu_seen..]
        .iter()
        .position(|s| s.fps < LOAD_FPS)
        .map_or(samples.len(), |i| i + menu_seen);
    let before: Vec<f64> = samples[menu_seen
        ..load_start
            .min(first_world.unwrap_or(usize::MAX))
            .max(menu_seen)]
        .iter()
        .map(|s| s.fps)
        .collect();
    let world: Vec<f64> = match first_world {
        Some(i) => samples[i..]
            .iter()
            .filter(|s| s.draws_per_frame >= WORLD_DRAWS)
            .map(|s| s.fps)
            .collect(),
        None => Vec::new(),
    };
    let loading = samples.len().saturating_sub(before.len() + world.len());
    let before_3d = phase(&before);
    let world_3d = phase(&world);
    let ladder: Vec<serde_json::Value> = [1.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 45.0, 60.0]
        .iter()
        .map(|t| serde_json::json!({"target": t, "met_by_median": world_3d.samples > 0 && world_3d.median >= *t}))
        .collect();
    FpsReport {
        frame_generation: "disabled",
        measured_from: "runtime presentation counters (darner_gpu::host, every 5 s)",
        reached_3d: first_world.is_some(),
        loading_samples: loading,
        targets: serde_json::json!({
            "before_3d_min_60": before_3d.samples > 0 && before_3d.min >= 60.0,
            "world_ladder": ladder,
        }),
        before_3d,
        world_3d,
        samples,
    }
}

/// `Inspector.exe play [package] [--res 1440|1080to1440|4k] [--dlss off|dlaa|quality|…]
/// [--fps N] [--seconds N] [--skip-intro] [--keys SCRIPT] [--no-precompile] [--set NAME=VALUE]`
pub fn play_command(args: &[String]) -> i32 {
    let mut opts = PlayOptions::default();
    let mut root: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--res" => opts.res = it.next().cloned().unwrap_or(opts.res),
            "--dlss" => opts.dlss = it.next().cloned().unwrap_or(opts.dlss),
            "--fps" => {
                opts.fps_cap = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(opts.fps_cap)
            }
            "--seconds" => opts.seconds = it.next().and_then(|v| v.parse().ok()),
            "--skip-intro" => opts.skip_intro = true,
            "--keys" => opts.keys = it.next().cloned(),
            "--no-precompile" => opts.precompile = false,
            "--precompile" => opts.precompile = true,
            "--engine" => {
                let name = it.next().cloned().unwrap_or_default();
                if name != "auto" {
                    match Engine::from_name(&name) {
                        Some(e) => opts.engine = Some(e),
                        None => {
                            eprintln!("unknown engine {name}: xbs-engine");
                            return 2;
                        }
                    }
                }
            }
            "--set" => {
                if let Some((k, v)) = it.next().and_then(|kv| kv.split_once('=')) {
                    opts.extra.push((k.to_string(), v.to_string()));
                }
            }
            "--framegen" | "--framegen-ready" => {
                eprintln!("frame generation is not offered: frames shown must be frames rendered");
                return 2;
            }
            other => root = Some(PathBuf::from(other)),
        }
    }
    let root = root.or_else(package_folder).unwrap_or_default();
    play(&root, &opts)
}

/// The package folder: the folder `Inspector.exe` sits in, else the current folder.
pub fn package_folder() -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    [beside, std::env::current_dir().ok()]
        .into_iter()
        .flatten()
        .find(|d| d.join("game_scarlett_master.exe").is_file())
}

pub fn play(root: &Path, opts: &PlayOptions) -> i32 {
    play_measured(root, opts).0
}

/// [`play`], also returning the run's FPS report.
pub fn play_measured(root: &Path, opts: &PlayOptions) -> (i32, Option<FpsReport>) {
    let game = root.join("game_scarlett_master.exe");
    if !game.is_file() {
        eprintln!(
            "game_scarlett_master.exe not found in {}: put Inspector.exe into the game folder",
            root.display()
        );
        return (3, None);
    }
    println!("XBOX-Inspector · engine");
    println!("package:          {}", root.display());
    preflight();
    let engine = opts.engine.unwrap_or_else(auto_engine);
    println!("engine:           {}", engine.name());
    let exe = match materialize(engine) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("runtime: {e}");
            return (4, None);
        }
    };
    println!(
        "runtime:          {} ({})",
        exe.display(),
        &runtime_hash(engine)[..16]
    );
    println!(
        "picture:          --res {} · upscaler {} · frame cap {} · frame generation OFF",
        opts.res, opts.dlss, opts.fps_cap
    );
    if engine == Engine::Core {
        ensure_dlss(&opts.dlss);
        core_driver();
        core_dlss_folder(&exe);
        core_shader_heap(&exe);
    }
    ensure_desktop_shortcut(root);
    ensure_game_settings();
    if opts.precompile {
        precompile(engine, &exe, root);
    }

    let run = local_root().join("work").join(format!(
        "play-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis())
    ));
    let _ = std::fs::create_dir_all(&run);
    let mut cmd = Command::new(&exe);
    cmd.env("DARNER_HOME", engine_home());
    if engine == Engine::Core {
        let choice = CoreChoice::read();
        println!(
            "core:             console {} · DLSS {} · no frame cap · menu language {} (F1 changes these)",
            choice.console, choice.mode, choice.language
        );
        let fresh = core_settings(&choice);
        hardware_defaults();
        cmd.arg("run").arg(&game).arg("--execute");
        // The console: put once into the menu's own file (menu_style.ini), which the core
        // reads at start, so the choice in F1 stays the player's (a --console flag would fix
        // it and grey the row out).
        let menu_path = engine_home().join("data").join("7952987A").join("menu_style.ini");
        let menu = std::fs::read_to_string(&menu_path).unwrap_or_default();
        let chosen_in_menu = menu.lines().any(|l| l.split('=').next().is_some_and(|k| k.trim() == "console"));
        if !chosen_in_menu {
            if let Some(dir) = menu_path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let mut text = menu.clone();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format!("console = {}\n", choice.console));
            let _ = std::fs::write(&menu_path, text);
        }
        cmd.env("LARP_DATA_DIR", engine_home().join("data"));
        cmd.env("LARP_CACHE_DIR", local_root().join("core-cache"));
        if let Some(dir) = exe.parent() {
            cmd.env("LARP_DLSS_PATH", dir.join("dlss"));
        }
        // No frame-rate cap anywhere (intro, menus, game): the most the core takes.
        cmd.env("LARP_FRAME_RATE", "1000");
        // Full screen: put once into the menu's own file (menu_style.ini), which the core
        // reads at start, so F10's "Window mode" keeps working (an environment variable
        // would fix it).
        let menu_file = engine_home().join("data").join("7952987A").join("menu_style.ini");
        let menu_text = std::fs::read_to_string(&menu_file).unwrap_or_default();
        let has_display = menu_text.lines().any(|l| l.split('=').next().is_some_and(|k| k.trim() == "display_mode"));
        if !has_display && choice.borderless {
            if let Some(dir) = menu_file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let mut text = menu_text.clone();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str("display_mode = borderless\n");
            let _ = std::fs::write(&menu_file, text);
        }
        // Video memory on cards of 12 GB or less with the Series X profile: the core's own
        // streaming budget cut (larp's advice for 8-12 GB), and at a 4K output on 8 GB the
        // streamed textures a level coarser. Measured on an RTX 5060 8 GB, Series X, 4K
        // output, DLSS quality (2026-12-07): 2.2 FPS with the card's memory overfull (7.7 GB
        // of 7.0), 15.6 FPS with both. Only put in where the player has not chosen.
        let vram = vram_total_mib().unwrap_or(8192);
        let menu_now = std::fs::read_to_string(&menu_path).unwrap_or_default();
        let series_x = menu_now.lines().any(|l| l.replace(' ', "") == "console=series-x");
        if series_x && vram <= 12_288 && !menu_now.lines().any(|l| l.split('=').next().is_some_and(|k| k.trim() == "stream_budget")) {
            let mut text = menu_now.clone();
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(if vram <= 8192 { "stream_budget = 2000\n" } else { "stream_budget = 2500\n" });
            let _ = std::fs::write(&menu_path, text);
        }
        // (2026-12-15) No more forced "texture_detail = 2 levels down" / "bvh_quality = low" on
        // 8 GB cards at a 4K output: with the core's heap compaction, feed-hold and near-band
        // thinning the full textures held 6.5-6.6 GB of 7.0 at the same FPS (gate fulltex,
        // 20.9 against 20.8), and the forced drop blurred every texture. The player's own
        // choice in settings.ini (F1 menu) is left as it is.
        // DLSS's lighter model (preset K) on the Series X profile on cards of 8 GB or less:
        // 4K output, DLSS quality, RTX 5060 8 GB (2026-12-07): 19.1 / 18.5 FPS against
        // 16.4 / 15.6 with the core's default (M). The player's own LARP_DLSS_PRESET wins.
        // At a 4K output on 8 GB the transformer model (K) pushed the card's memory 70 to 160 MB
        // over its budget (DLSS quality, 2026-12-10); the convolutional F fits and costs less:
        // 18.1 FPS with SLOP lean-read against 16.5 with K, no overflow.
        if series_x && vram <= 8192 && std::env::var_os("LARP_DLSS_PRESET").is_none() {
            let settings = std::fs::read_to_string(engine_home().join("data").join("7952987A").join("settings.ini")).unwrap_or_default();
            let res_4k = settings.lines().any(|l| l.replace(' ', "") == "resolution=3840x2160");
            cmd.env("LARP_DLSS_PRESET", if res_4k { "F" } else { "K" });
        }
        // The game's own wide picture at the top of the F10 menu.
        let banner = root.join("xbs_splash.png");
        if banner.is_file() {
            cmd.env("XBS_MENU_BANNER", &banner);
        }
        if choice.hdr {
            cmd.env("LARP_HDR", "1");
        }
        if fresh {
            // The first start, before the core has written its settings file: the
            // choices go by the environment this once (the file wins afterwards), where the
            // launcher has not set them already.
            // The Lab standard for the first start, by the environment; from the next start it
            // stands in settings.ini (`hardware_defaults`).
            let pick = |k: &str| LAB_STANDARD.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
            for (var, key) in [
                ("LARP_RESOLUTION", "resolution"),
                ("LARP_UPSCALER", "upscaler"),
                ("LARP_UPSCALER_SCALE", "upscaler_mode"),
                ("LARP_TEXTURE_DETAIL", "texture_detail"),
            ] {
                if std::env::var_os(var).is_none() {
                    if let Some(v) = pick(key) {
                        cmd.env(var, v);
                    }
                }
            }
            cmd.env("LARP_LANGUAGE", choice.language);
        }
    } else if engine.has_play() {
        cmd.arg("play")
            .arg(&game)
            .args(["--res", &opts.res, "--dlss", &opts.dlss, "--fps"])
            .arg(opts.fps_cap.to_string());
    } else {
        cmd.arg("run")
            .arg(&game)
            .args(["--execute", "--console", "series-x"]);
    }
    // A switch: `--set` where the runtime has `play`, the environment otherwise.
    let set = |cmd: &mut Command, k: &str, v: &str| {
        if engine.has_play() {
            cmd.arg("--set").arg(format!("{k}={v}"));
        } else {
            cmd.env(k, v);
        }
    };
    cmd.current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    strip_frame_generation(&mut cmd);
    for (k, v) in Vec::<(&str, String)>::new() {
        if !opts.extra.iter().any(|(e, _)| e.eq_ignore_ascii_case(k)) {
            println!("rig:              {k}={v}");
            set(&mut cmd, k, &v);
        }
    }
    // The game's own wide picture, shown at the top of the F1 settings menu.
    let banner = root.join("xbs_splash.png");
    if banner.is_file() {
        cmd.env("DARNER_MENU_BANNER", &banner);
    }
    if opts.skip_intro {
        cmd.env("DARNER_SKIP_TO_IIS", "1");
    }
    if let Some(k) = &opts.keys {
        cmd.env("DARNER_KEYS", k);
    }
    for (k, v) in &opts.extra {
        let up = k.to_ascii_uppercase();
        if up.contains("FRAMEGEN") || up.contains("_FG") {
            println!("ignored:          {k} (frame generation stays off)");
            continue;
        }
        set(&mut cmd, k, v);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("runtime: {e}");
            return (5, None);
        }
    };
    println!("process:          pid {}", child.id());
    let started = Instant::now();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    for pipe in [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    let mut out_log = std::fs::File::create(run.join("runtime-output.log")).ok();
    let mut log_path: Option<PathBuf> = None;
    let mut samples = Vec::new();
    let exit;
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(line) => {
                if let Some(f) = out_log.as_mut() {
                    use std::io::Write;
                    let _ = writeln!(f, "{}", strip_ansi(&line));
                }
                let clean = strip_ansi(&line);
                if log_path.is_none() {
                    if let Some(p) = clean.split("Log: ").nth(1) {
                        log_path = Some(PathBuf::from(p.trim()));
                        println!("runtime log:      {}", p.trim());
                    }
                }
                // Frame generation's shown pictures a second (`dlssfg`): the launcher shows them
                // beside the title's own frames.
                if let Some(rest) = clean.split("frame generation shown: ").nth(1) {
                    if let Some(n) = rest.split(" pictures/s").next().and_then(|n| n.trim().parse::<f64>().ok()) {
                        println!("fg shown:         {n:7.1}");
                    }
                }
                if let Some(s) = parse_fps_line(&clean) {
                    println!(
                        "fps:              {:7.1}  ({:.2} ms, {:.0} draws/frame)",
                        s.fps, s.ms_per_frame, s.draws_per_frame
                    );
                    samples.push(s);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                exit = child.wait().ok();
                break;
            }
        }
        if let Ok(Some(status)) = child.try_wait() {
            exit = Some(status);
            // drain what is left
            while let Ok(line) = rx.recv_timeout(Duration::from_millis(200)) {
                if let Some(s) = parse_fps_line(&line) {
                    samples.push(s);
                }
            }
            break;
        }
        if opts
            .seconds
            .is_some_and(|s| started.elapsed() >= Duration::from_secs(s))
        {
            println!(
                "measurement:      {} s reached, stopping the title",
                opts.seconds.unwrap_or(0)
            );
            let _ = child.kill();
            exit = child.wait().ok();
            break;
        }
    }
    // The runtime's own play log has every counter even when stdout is quiet.
    if let Some(p) = log_path.as_ref() {
        if let Ok(text) = std::fs::read_to_string(p) {
            let from_log: Vec<FpsSample> = text.lines().filter_map(parse_fps_line).collect();
            if from_log.len() > samples.len() {
                samples = from_log;
            }
        }
    }
    let r = report(samples);
    println!(
        "before 3D:        {} samples · min {:.1} · median {:.1} · max {:.1} FPS",
        r.before_3d.samples, r.before_3d.min, r.before_3d.median, r.before_3d.max
    );
    if r.reached_3d {
        println!(
            "3D world:         {} samples · min {:.1} · median {:.1} · max {:.1} FPS",
            r.world_3d.samples, r.world_3d.min, r.world_3d.median, r.world_3d.max
        );
    } else {
        println!("3D world:         not reached in this run");
    }
    let path = run.join("fps-report.json");
    if let Ok(t) = serde_json::to_string_pretty(&r) {
        let _ = std::fs::write(&path, t);
    }
    println!("report:           {}", path.display());
    (exit.and_then(|s| s.code()).unwrap_or(0), Some(r))
}

/// `Inspector.exe bench [package] [--seconds N]`: every embedded engine plays the
/// same start of the title for the same time, frame generation off, after its own
/// precompile. The engine with the best 3D median (else the best pre-3D minimum)
/// becomes `--engine auto`, kept in `workench.json`.
pub fn bench_command(args: &[String]) -> i32 {
    let mut seconds = 900u64;
    let mut root: Option<PathBuf> = None;
    let mut only: Vec<Engine> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seconds" => seconds = it.next().and_then(|v| v.parse().ok()).unwrap_or(seconds),
            "--engine" => only.extend(it.next().and_then(|n| Engine::from_name(n))),
            other => root = Some(PathBuf::from(other)),
        }
    }
    let Some(root) = root.or_else(package_folder) else {
        eprintln!("bench: put Inspector.exe into the game folder");
        return 3;
    };
    let engines = if only.is_empty() {
        Engine::ALL.to_vec()
    } else {
        only
    };
    let mut rows = Vec::new();
    for engine in engines {
        println!(
            "
=== bench: {} ({} s) ===",
            engine.name(),
            seconds
        );
        let opts = PlayOptions {
            engine: Some(engine),
            seconds: Some(seconds),
            ..PlayOptions::default()
        };
        let (code, report) = play_measured(&root, &opts);
        let r = report.unwrap_or_default();
        rows.push(serde_json::json!({
            "engine": engine.name(),
            "exit": code,
            "reached_3d": r.reached_3d,
            "before_3d": r.before_3d,
            "world_3d": r.world_3d,
        }));
    }
    let score = |v: &serde_json::Value| {
        let world = v["world_3d"]["median"].as_f64().unwrap_or(0.0);
        let before = v["before_3d"]["min"].as_f64().unwrap_or(0.0);
        if v["reached_3d"].as_bool() == Some(true) {
            1.0e6 + world
        } else {
            before
        }
    };
    let best = rows
        .iter()
        .max_by(|a, b| score(a).total_cmp(&score(b)))
        .and_then(|v| v["engine"].as_str())
        .unwrap_or("nvidia")
        .to_string();
    let out = serde_json::json!({"best": best, "seconds": seconds, "frame_generation": "disabled", "engines": rows});
    let path = local_root().join("work").join("bench.json");
    let _ = std::fs::write(
        &path,
        serde_json::to_string_pretty(&out).unwrap_or_default(),
    );
    println!(
        "
best engine:      {best}  ({})",
        path.display()
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_runtime_counter() {
        let line = "\u{1b}[2m2026-12-02T16:05:23.769718Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m \u{1b}[2mvictory_gpu::host\u{1b}[0m\u{1b}[2m:\u{1b}[0m 580.6 fps, 1.7 ms/frame (0.2 preparing: copies 0.0 ms 0.0 MB), 11 draws/frame, dropped 0";
        let s = parse_fps_line(line).unwrap();
        assert_eq!(s.fps, 580.6);
        assert_eq!(s.ms_per_frame, 1.7);
        assert_eq!(s.draws_per_frame, 11.0);
    }

    #[test]
    fn splits_phases_by_draw_load() {
        let mk = |fps, draws| FpsSample {
            time: String::new(),
            fps,
            ms_per_frame: 0.0,
            draws_per_frame: draws,
        };
        let r = report(vec![
            mk(580.0, 14.0),
            mk(560.0, 20.0),
            mk(0.1, 60.0),
            mk(24.0, 2500.0),
            mk(30.0, 3000.0),
        ]);
        assert_eq!(r.loading_samples, 1);
        assert!(r.reached_3d);
        assert_eq!(r.before_3d.min, 560.0);
        assert_eq!(r.world_3d.samples, 2);
        assert_eq!(r.world_3d.max, 30.0);
    }

    #[test]
    fn a_stalled_world_load_is_not_counted_as_the_menu() {
        let mk = |fps, draws| FpsSample {
            time: String::new(),
            fps,
            ms_per_frame: 0.0,
            draws_per_frame: draws,
        };
        let r = report(vec![
            mk(743.0, 14.0),
            mk(74.0, 10.0),
            mk(4.7, 9.0),
            mk(0.1, 120.0),
        ]);
        assert!(!r.reached_3d);
        assert_eq!(r.before_3d.samples, 2);
        assert_eq!(r.before_3d.min, 74.0);
        assert_eq!(r.loading_samples, 2);
    }

    #[test]
    fn governor_sizes_the_soft_line_from_free_memory() {
        let g = memory_governor(8151, 6500);
        let soft: u64 = g
            .iter()
            .find(|(k, _)| *k == "DARNER_TEXTURE_SOFT_MB")
            .unwrap()
            .1
            .parse()
            .unwrap();
        assert_eq!(soft, (6500u64 - 2048).max(8151 * 5 / 8));
        let tight = memory_governor(8151, 900);
        let soft: u64 = tight
            .iter()
            .find(|(k, _)| *k == "DARNER_TEXTURE_SOFT_MB")
            .unwrap()
            .1
            .parse()
            .unwrap();
        assert!(
            soft >= 8151 * 5 / 8,
            "a busy card at the start must not shrink the line: {soft}"
        );
        assert!(g
            .iter()
            .any(|(k, v)| *k == "DARNER_TEXTURES_IN_PC" && v == "1"));
    }

    #[test]
    fn a_heavy_counter_at_the_start_is_not_the_world() {
        let mk = |fps, draws| FpsSample {
            time: String::new(),
            fps,
            ms_per_frame: 0.0,
            draws_per_frame: draws,
        };
        let r = report(vec![
            mk(3.5, 764.0),
            mk(712.0, 14.0),
            mk(409.0, 8.0),
            mk(1.0, 9.0),
            mk(2.4, 105.0),
            mk(0.2, 403.0),
        ]);
        assert_eq!(r.before_3d.samples, 2);
        assert_eq!(r.before_3d.min, 409.0);
        assert_eq!(r.world_3d.samples, 1);
        assert_eq!(r.world_3d.max, 0.2);
    }

    #[test]
    fn non_counter_lines_are_ignored() {
        assert!(parse_fps_line("victory_gpu::list::thin: list calls").is_none());
        let d = parse_fps_line("2026-12-03T12:39:50Z  INFO darner_gpu::host: 11.0 fps, 90.5 ms/frame (39.3 preparing), 7112 draws/frame, dropped 0").unwrap();
        assert_eq!((d.fps, d.ms_per_frame, d.draws_per_frame), (11.0, 90.5, 7112.0));
    }
}
