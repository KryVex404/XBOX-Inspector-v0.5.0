//! XBOX-Inspector Launcher: the window a double click in the game folder opens first.
//!
//! The left column holds the tool's mark and its sections:
//! - **Главная**: the game's banner and logo (from the game folder), one button that starts
//!   the game, and the start's progress (engine, shaders, the world) with the live frame
//!   rate once the game runs. The start goes on while another section is open or the window
//!   is minimised; closing the window while the game is still being prepared stops it.
//! - **Настройки**: the same options as the F1 menu over the game, read from and written to
//!   the same file (`settings.ini`, `menu_style.ini` of the core's data folder), so a choice
//!   made here is the one F1 shows and the other way round; plus the launcher's own start
//!   options (SLOP-Injector's `out-scale`).
//! - **Моды**: mods put in and taken out with + and − (the core loads their DLLs, `XBS_MODS`).
//! - **Документация**: the tool's documents, embedded, with a tab for each.
//!
//! The game is started as `Inspector.exe play` (the same path the double click took before),
//! its output read here line by line for the progress. Only this tool and its one version.

use std::collections::VecDeque;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions,
};

pub const VERSION: &str = "0.5.0";

// The launcher's colours: the F3 panel's instrument look (graphite, ivory, one sage accent).
const BG: Color32 = Color32::from_rgb(17, 18, 22);
const SIDE: Color32 = Color32::from_rgb(22, 23, 28);
const CARD: Color32 = Color32::from_rgb(28, 30, 36);
const CARD_HI: Color32 = Color32::from_rgb(35, 38, 45);
const EDGE: Color32 = Color32::from_rgb(46, 50, 59);
const IVORY: Color32 = Color32::from_rgb(236, 231, 218);
const TEXT: Color32 = Color32::from_rgb(204, 202, 196);
const MUTED: Color32 = Color32::from_rgb(132, 138, 148);
const SAGE: Color32 = Color32::from_rgb(126, 196, 152);
const SAGE_DEEP: Color32 = Color32::from_rgb(20, 38, 29);
const AMBER: Color32 = Color32::from_rgb(230, 184, 104);
const CORAL: Color32 = Color32::from_rgb(232, 128, 106);

/// Shown while no window of the console is ours to keep: a double click opens a console for
/// the program; it is hidden so that only the launcher shows (run from a terminal, it stays).
fn hide_own_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleWindow() -> isize;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(window: isize, show: i32) -> i32;
    }
    // SAFETY: plain queries of this process's console; a buffer of the length passed.
    unsafe {
        let mut ids = [0u32; 4];
        let window = GetConsoleWindow();
        if window != 0 && GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) <= 1 {
            ShowWindow(window, 0);
        }
    }
}

pub fn run(root: PathBuf) -> i32 {
    hide_own_console();
    let icon = load_png(&root.join("xbs_logo_150.png")).map(|(w, h, rgba)| egui::IconData { rgba, width: w, height: h });
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1220.0, 780.0])
        .with_min_inner_size([980.0, 620.0])
        .with_title("XBOX-Inspector v0.5.0");
    if let Some(icon) = icon {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    match eframe::run_native(
        "XBOX-Inspector Launcher",
        options,
        Box::new(move |cc| {
            crate::gui::install_fonts(&cc.egui_ctx);
            style(&cc.egui_ctx);
            Ok(Box::new(Launcher::new(&cc.egui_ctx, root.clone())))
        }),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("launcher: {e}");
            1
        }
    }
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = Color32::from_rgb(13, 14, 17);
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(52, 84, 66);
    v.selection.stroke = Stroke::new(1.0, SAGE);
    v.hyperlink_color = SAGE;
    let r = CornerRadius::same(7);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, EDGE);
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 48, 57);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(70, 76, 88));
    v.widgets.active.weak_bg_fill = Color32::from_rgb(52, 57, 67);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.5));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(24.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.5));
    });
}

/// A PNG file as RGBA8: width, height, pixels.
fn load_png(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let px = (w * h) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => buf[..px * 3].chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2].chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some((w, h, rgba))
}

fn texture(ctx: &egui::Context, name: &str, path: &Path) -> Option<TextureHandle> {
    let (w, h, rgba) = load_png(path)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Settings,
    Mods,
    Docs,
}

/// Where a start stands, read from `Inspector.exe play`'s and the core's lines.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Preparing,
    Engine,
    Starting,
    /// Pipelines still being made, and the most seen at once.
    Shaders { left: u64, most: u64 },
    InGame,
    Ended(Option<i32>),
    Stopped,
}

impl Phase {
    fn title(&self) -> String {
        match self {
            Phase::Preparing => crate::ui_lang::tr("Подготовка").into(),
            Phase::Engine => crate::ui_lang::tr("Движок на месте, проверка DLSS и драйвера").into(),
            Phase::Starting => crate::ui_lang::tr("Запуск игры").into(),
            Phase::Shaders { left, .. } => crate::ui_lang::trf("Сборка шейдеров: осталось {}", &[&left]),
            Phase::InGame => crate::ui_lang::tr("Игра запущена").into(),
            Phase::Ended(Some(0)) | Phase::Ended(None) => crate::ui_lang::tr("Игра закрыта").into(),
            Phase::Ended(Some(code)) => crate::ui_lang::trf("Игра завершилась с кодом {}", &[&code]),
            Phase::Stopped => crate::ui_lang::tr("Запуск остановлен").into(),
        }
    }

    /// The share of the start done, for the bar.
    fn done(&self) -> f32 {
        match self {
            Phase::Preparing => 0.04,
            Phase::Engine => 0.10,
            Phase::Starting => 0.16,
            Phase::Shaders { left, most } => 0.18 + 0.78 * (1.0 - *left as f32 / (*most).max(1) as f32),
            Phase::InGame | Phase::Ended(_) => 1.0,
            Phase::Stopped => 0.0,
        }
    }

    fn running(&self) -> bool {
        !matches!(self, Phase::Ended(_) | Phase::Stopped)
    }
}

struct Launch {
    child: Arc<Mutex<Child>>,
    pid: u32,
    rx: Receiver<String>,
    phase: Phase,
    fps: Option<f32>,
    /// Pictures a second on screen with frame generation (`fg shown:`), when it runs.
    fg_shown: Option<f32>,
    log: VecDeque<String>,
    started: Instant,
    in_game_at: Option<Instant>,
    /// The frame rate in the world, each counter line: seconds since the start, FPS.
    samples: Vec<(f32, f32)>,
    /// When each phase began: seconds since the start, its name.
    steps: Vec<(f32, String)>,
}

/// Kills `pid` and every process it started (the core under `Inspector.exe play`).
fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(0x0800_0000)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// The launcher's own choices, kept beside the tool's other settings (`%APPDATA%`).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Prefs {
    /// Show the F3 panel from the start.
    #[serde(default)]
    stats_at_start: bool,
    /// The mods put in from the Mods page (their ids in [`MODS`]).
    #[serde(default)]
    mods: Vec<String>,
    /// The launcher's language (`ui_lang::LANGUAGES` code); English by default.
    #[serde(default = "default_language")]
    language: String,
}

fn default_language() -> String {
    "en".to_owned()
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { stats_at_start: false, mods: Vec::new(), language: default_language() }
    }
}

impl Prefs {
    fn path() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join("XBOX-Inspector").join("launcher.json"))
    }
    fn load() -> Prefs {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    fn save(&self) {
        if let Some(p) = Self::path() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Ok(t) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, t);
            }
        }
    }
}

struct Launcher {
    root: PathBuf,
    page: Page,
    launch: Option<Launch>,
    banner: Option<TextureHandle>,
    logo: Option<TextureHandle>,
    settings: ini::File,
    menu: ini::Menu,
    prefs: Prefs,
    doc: usize,
    show_log: bool,
    /// The window was closed while the game runs: it is hidden and the process ends with
    /// the game.
    hidden: Arc<AtomicBool>,
    note: Option<(String, Instant)>,
    /// Programs that take the memory or the card the game needs (`heavy`), and which the player ticked.
    heavy: heavy::Watch,
    /// The card and screen, once "best for my PC" asked for them.
    hardware_label: Option<String>,
    /// Community mods being or done downloading.
    fetches: fetch::Fetches,
    /// Earlier starts, newest first (`work\play-*`), read when the logs are opened.
    past: Vec<Past>,
    show_raw: bool,
}

/// An earlier start, from its folder under `work\`: when, how long, the world's frame rate.
struct Past {
    when: String,
    minutes: f32,
    world: Option<(usize, f64, f64, f64)>,
    samples: Vec<f32>,
}

/// The last starts' folders (`%LOCALAPPDATA%\XBOX-Inspector\work\play-<ms>`), newest first.
fn past_sessions() -> Vec<Past> {
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("XBOX-Inspector").join("work")) else {
        return Vec::new();
    };
    let mut dirs: Vec<(u128, PathBuf)> = std::fs::read_dir(&base)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            Some((name.strip_prefix("play-")?.parse().ok()?, e.path()))
        })
        .collect();
    dirs.sort_by(|a, b| b.0.cmp(&a.0));
    dirs.into_iter()
        .take(12)
        .filter_map(|(ms, dir)| {
            let log = dir.join("runtime-output.log");
            let text = std::fs::read_to_string(&log).ok()?;
            let samples: Vec<f32> = text
                .lines()
                .filter_map(crate::engine::parse_fps_line)
                .filter(|s| s.draws_per_frame >= 1000.0)
                .map(|s| s.fps as f32)
                .collect();
            let modified = std::fs::metadata(&log).and_then(|m| m.modified()).ok()?;
            let end = modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
            let minutes = (end.saturating_sub(ms)) as f32 / 60_000.0;
            let world = (!samples.is_empty()).then(|| {
                let mut v: Vec<f64> = samples.iter().map(|&f| f64::from(f)).collect();
                v.sort_by(f64::total_cmp);
                (v.len(), v[0], v.iter().sum::<f64>() / v.len() as f64, v[v.len() - 1])
            });
            Some(Past { when: local_time(ms), minutes, world, samples })
        })
        .collect()
}

/// `dd.mm hh:mm` in the PC's local time, from Unix milliseconds.
fn local_time(ms: u128) -> String {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToSystemTime(ft: *const u64, st: *mut SystemTime) -> i32;
        fn SystemTimeToTzSpecificLocalTime(tz: *const u8, utc: *const SystemTime, local: *mut SystemTime) -> i32;
    }
    let ft: u64 = (ms as u64) * 10_000 + 116_444_736_000_000_000;
    let (mut utc, mut local) = (SystemTime::default(), SystemTime::default());
    // SAFETY: plain conversions into structures of the right layout.
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return String::new();
        }
    }
    format!("{:02}.{:02} {:02}:{:02}", local.day, local.month, local.hour, local.minute)
}

/// A frame-rate chart: the samples left to right, lines at 30 and 20 FPS.
fn fps_chart(ui: &mut egui::Ui, samples: &[f32], height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(17, 18, 22));
    if samples.len() < 2 {
        p.text(rect.center(), egui::Align2::CENTER_CENTER, crate::ui_lang::tr("нет данных из мира"), FontId::proportional(13.0), MUTED);
        return;
    }
    let top = samples.iter().copied().fold(40.0f32, f32::max) * 1.1;
    let y = |fps: f32| rect.bottom() - 6.0 - (fps / top).clamp(0.0, 1.0) * (rect.height() - 12.0);
    for (line, colour) in [(30.0, SAGE), (20.0, AMBER)] {
        let yy = y(line);
        p.hline(rect.x_range(), yy, Stroke::new(1.0, colour.gamma_multiply(0.35)));
        p.text(pos2(rect.left() + 6.0, yy - 2.0), egui::Align2::LEFT_BOTTOM, format!("{line:.0}"), FontId::proportional(11.0), colour.gamma_multiply(0.8));
    }
    let n = samples.len() as f32 - 1.0;
    let pts: Vec<egui::Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &f)| pos2(rect.left() + 8.0 + (rect.width() - 16.0) * i as f32 / n, y(f)))
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.8, IVORY)));
}

fn mmss(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Launcher {
    fn new(ctx: &egui::Context, root: PathBuf) -> Self {
        let data = crate::engine::engine_home().join("data").join("7952987A");
        let prefs = Prefs::load();
        crate::ui_lang::set(&prefs.language);
        Launcher {
            banner: texture(ctx, "banner", &root.join("xbs_splash.png")),
            logo: texture(ctx, "logo", &root.join("xbs_logo_480.png")),
            settings: ini::File::load(&data.join("settings.ini")),
            menu: ini::Menu::load(&data.join("menu_style.ini")),
            prefs,
            root,
            // For screenshots of a section: XBS_LAUNCHER_PAGE=settings|mods|docs[N].
            page: match std::env::var("XBS_LAUNCHER_PAGE").unwrap_or_default().as_str() {
                "settings" => Page::Settings,
                "mods" => Page::Mods,
                p if p.starts_with("docs") => Page::Docs,
                _ => Page::Home,
            },
            launch: None,
            doc: std::env::var("XBS_LAUNCHER_PAGE").ok().and_then(|p| p.strip_prefix("docs")?.parse().ok()).unwrap_or(0).min(DOCS.len() - 1),
            show_log: false,
            hidden: Arc::new(AtomicBool::new(false)),
            note: None,
            heavy: heavy::Watch::start(),
            hardware_label: None,
            fetches: fetch::Fetches::default(),
            past: Vec::new(),
            show_raw: false,
        }
    }

    fn start(&mut self) {
        if self.launch.as_ref().is_some_and(|l| l.phase.running()) {
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        // A local model the player keeps (Ollama) leaves the card's memory before the game starts.
        free_local_models();
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(exe);
        cmd.arg("play")
            .arg(&self.root)
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(0x0800_0000);
        // PortWatch Lab's one testing standard (lab-engine.js SETTINGS_RULE, since 2026-11-29):
        // a 3840x2160 output rendered at 2560x1440, no frame generation; reports at any other
        // setting are refused. The title's own upscaler renders 2/3 of the output (the rule's "game's
        // own upscaler at a 67% render scale"): 19.7 FPS on an RTX 5060 8 GB (gate route, render
        // 2560x1440 from the core's census), less card memory than DLSS Quality. The variables
        // The size and the upscaler are the player's (Settings page, F1 menu), first set for
        // this PC's hardware by the core start (`engine::hardware_defaults`); the PortWatch Lab
        // standard is the "Максимум" profile on the Home page.
        if self.prefs.stats_at_start {
            cmd.env("LARP_PERF_OVERLAY", "medium");
        }
        // The mods put in: the core loads their DLLs into the game's process (`XBS_MODS`).
        let dlls: Vec<String> = MODS
            .iter()
            .filter(|m| self.prefs.mods.iter().any(|id| id == m.id))
            .filter_map(|m| m.dll.map(|d| mod_dir(m.id).join(d).display().to_string()))
            .collect();
        if !dlls.is_empty() {
            cmd.env("XBS_MODS", dlls.join(";"));
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.note = Some((crate::ui_lang::trf("Не удалось запустить: {}", &[&e]), Instant::now()));
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        for pipe in [
            child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
            child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let tx = tx.clone();
            // Read to the end whatever happens to the window: the game writes to these
            // pipes for as long as it runs.
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                    let _ = tx.send(line);
                }
            });
        }
        drop(tx);
        let pid = child.id();
        let child = Arc::new(Mutex::new(child));
        // With the window hidden (closed while in game), the launcher ends with the game.
        {
            let child = child.clone();
            let hidden = self.hidden.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(700));
                let done = child.lock().map(|mut c| c.try_wait().ok().flatten().is_some()).unwrap_or(true);
                if done {
                    if hidden.load(Ordering::Acquire) {
                        std::process::exit(0);
                    }
                    break;
                }
            });
        }
        self.launch = Some(Launch {
            child,
            pid,
            rx,
            phase: Phase::Preparing,
            fps: None,
            fg_shown: None,
            log: VecDeque::new(),
            started: Instant::now(),
            in_game_at: None,
            samples: Vec::new(),
            steps: vec![(0.0, Phase::Preparing.title())],
        });
    }

    fn stop(&mut self) {
        if let Some(l) = self.launch.as_mut() {
            kill_tree(l.pid);
            l.phase = Phase::Stopped;
        }
    }

    /// New lines of the start: its phase, the frame rate and the log.
    fn drain(&mut self) {
        let Some(l) = self.launch.as_mut() else { return };
        loop {
            match l.rx.try_recv() {
                Ok(line) => {
                    let clean = crate::engine::strip_ansi(&line);
                    let before = std::mem::discriminant(&l.phase);
                    read_line(l, &clean);
                    if std::mem::discriminant(&l.phase) != before {
                        let at = l.started.elapsed().as_secs_f32();
                        let name = match &l.phase {
                            Phase::Shaders { .. } => crate::ui_lang::tr("Сборка шейдеров").to_owned(),
                            p => p.title(),
                        };
                        l.steps.push((at, name));
                    }
                    if l.log.len() >= 600 {
                        l.log.pop_front();
                    }
                    l.log.push_back(clean);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if l.phase.running() {
                        let code = l.child.lock().ok().and_then(|mut c| c.try_wait().ok().flatten()).and_then(|s| s.code());
                        l.phase = Phase::Ended(code);
                    }
                    break;
                }
            }
        }
        if l.phase.running() {
            if let Ok(Some(status)) = l.child.lock().map(|mut c| c.try_wait().ok().flatten()) {
                if l.rx.try_recv().is_err() {
                    l.phase = Phase::Ended(status.code());
                }
            }
        }
    }
}

/// One line of `Inspector.exe play` or of the core.
fn read_line(l: &mut Launch, line: &str) {
    if line.starts_with("runtime:") || line.starts_with("runtime files:") {
        if l.phase == Phase::Preparing {
            l.phase = Phase::Engine;
        }
    } else if line.starts_with("process:") {
        l.phase = Phase::Starting;
    }
    if let Some(i) = line.find(" being made)") {
        let head = &line[..i];
        if let Some(n) = head.rsplit('(').next().and_then(|n| n.trim().parse::<u64>().ok()) {
            if !matches!(l.phase, Phase::InGame) {
                let most = match l.phase {
                    Phase::Shaders { most, .. } => most.max(n),
                    _ => n,
                };
                if n > 0 {
                    l.phase = Phase::Shaders { left: n, most };
                }
            }
        }
    }
    if let Some(n) = line.split("fg shown:").nth(1).and_then(|n| n.trim().parse::<f32>().ok()) {
        l.fg_shown = Some(n);
    }
    if let Some(s) = crate::engine::parse_fps_line(line) {
        if s.draws_per_frame >= 1000.0 {
            if l.phase != Phase::InGame {
                l.in_game_at = Some(Instant::now());
            }
            l.phase = Phase::InGame;
            l.fps = Some(s.fps as f32);
            l.samples.push((l.started.elapsed().as_secs_f32(), s.fps as f32));
        }
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // For an unattended test of the whole path: XBS_LAUNCHER_AUTOSTART=1 presses Играть.
        if self.launch.is_none() && std::env::var_os("XBS_LAUNCHER_AUTOSTART").is_some() {
            self.start();
        }
        self.drain();
        let running = self.launch.as_ref().is_some_and(|l| l.phase.running());
        if ctx.input(|i| i.viewport().close_requested()) {
            match self.launch.as_ref().map(|l| l.phase.clone()) {
                // In game: the window goes, the game stays (its output is still read here).
                Some(Phase::InGame) => {
                    self.hidden.store(true, Ordering::Release);
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                // Still being prepared: closing the window stops the start.
                Some(p) if p.running() => self.stop(),
                _ => {}
            }
        }
        ctx.request_repaint_after(Duration::from_millis(if running { 250 } else { 1000 }));

        egui::SidePanel::left("nav")
            .exact_width(244.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(SIDE).inner_margin(Margin::symmetric(16, 18)))
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(28, 22)))
            .show(ctx, |ui| match self.page {
                Page::Home => self.home(ui),
                Page::Settings => self.settings_page(ui),
                Page::Mods => self.mods_page(ui),
                Page::Docs => self.docs_page(ui),
            });
    }
}

#[allow(dead_code)]
/// XBOX-Inspector's mark: an ivory ring broken at the top right, a sage dot in the gap
/// (a gauge's needle at rest), drawn, so the tool's own sign needs no picture.
fn mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same((size * 0.24) as u8), CARD_HI);
    let c = rect.center();
    let r = size * 0.30;
    let steps = 40;
    let (a0, a1) = (-0.15f32 * std::f32::consts::PI, 1.55f32 * std::f32::consts::PI);
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            pos2(c.x + r * a.cos(), c.y - r * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(size * 0.075, IVORY)));
    let a = -0.32f32 * std::f32::consts::PI;
    p.circle_filled(pos2(c.x + r * a.cos(), c.y - r * a.sin()), size * 0.07, SAGE);
    p.line_segment([c, pos2(c.x + r * 0.62 * 0.8f32.cos(), c.y - r * 0.62 * 0.8f32.sin())], Stroke::new(size * 0.05, SAGE));
    p.circle_filled(c, size * 0.05, IVORY);
}

impl Launcher {
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("XBOX-Inspector").size(21.0).color(IVORY).strong());
        ui.label(RichText::new(format!("Launcher · v{VERSION}")).size(12.5).color(MUTED));
        ui.add_space(22.0);
        // The game this copy of the tool sits beside.
        egui::Frame::new().fill(CARD).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(logo) = &self.logo {
                    let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                    ui.painter().image(logo.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new("GTA VI").color(IVORY).strong());
                    ui.label(RichText::new("Xbox Series · 1.0.2.1").size(12.5).color(MUTED));
                });
            });
        });
        ui.add_space(18.0);
        let running = self.launch.as_ref().is_some_and(|l| l.phase.running());
        for (page, name, glyph) in [
            (Page::Home, crate::ui_lang::tr("Главная"), "◆"),
            (Page::Settings, crate::ui_lang::tr("Настройки"), "☰"),
            (Page::Mods, crate::ui_lang::tr("Моды"), "✚"),
            (Page::Docs, crate::ui_lang::tr("Документация"), "▤"),
        ] {
            let selected = self.page == page;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            let fill = if selected {
                CARD_HI
            } else if resp.hovered() {
                Color32::from_rgb(29, 31, 37)
            } else {
                SIDE
            };
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
            if selected {
                let bar = Rect::from_min_size(rect.min + vec2(0.0, 9.0), vec2(3.0, rect.height() - 18.0));
                ui.painter().rect_filled(bar, CornerRadius::same(2), SAGE);
            }
            ui.painter().text(rect.min + vec2(18.0, 20.0), egui::Align2::LEFT_CENTER, glyph, FontId::proportional(14.0), if selected { SAGE } else { MUTED });
            ui.painter().text(rect.min + vec2(44.0, 20.0), egui::Align2::LEFT_CENTER, name, FontId::proportional(15.5), if selected { IVORY } else { TEXT });
            if page == Page::Home && running {
                ui.painter().circle_filled(pos2(rect.max.x - 16.0, rect.center().y), 4.0, AMBER);
            }
            if resp.clicked() {
                if page == Page::Settings && self.page != Page::Settings {
                    // F1 in the game writes the same files: read them again.
                    let data = crate::engine::engine_home().join("data").join("7952987A");
                    self.settings = ini::File::load(&data.join("settings.ini"));
                    self.menu = ini::Menu::load(&data.join("menu_style.ini"));
                }
                self.page = page;
            }
            ui.add_space(2.0);
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.label(RichText::new(crate::ui_lang::tr("GPL-3.0 · производная LarpCity, larp-amd, ReVictory, VIctory")).size(11.5).color(MUTED));
            ui.add_space(4.0);
            let current = crate::ui_lang::current();
            let mut picked = current;
            egui::ComboBox::from_id_salt("launcher-language")
                .selected_text(crate::ui_lang::LANGUAGES[current].1)
                .width(ui.available_width().min(200.0))
                .show_ui(ui, |ui| {
                    for (i, (_, name)) in crate::ui_lang::LANGUAGES.iter().enumerate() {
                        ui.selectable_value(&mut picked, i, *name);
                    }
                });
            if picked != current {
                let code = crate::ui_lang::LANGUAGES[picked].0;
                crate::ui_lang::set(code);
                self.prefs.language = code.to_owned();
                self.prefs.save();
            }
            ui.label(RichText::new(crate::ui_lang::tr("Язык лаунчера")).size(11.5).color(MUTED));
            ui.add_space(6.0);
            ui.label(RichText::new(format!("XBOX-Inspector v{VERSION} · SLOP-Injector 0.1.0")).size(12.0).color(MUTED));
        });
    }

    /// Two buttons: the best settings for this PC's card and screen
    /// (`engine::settings_for`), and back to the PortWatch Lab standard every start has by
    /// default (`engine::LAB_STANDARD`). Both write the settings.ini the Settings page and the F1
    /// menu use, so each option stays editable one by one afterwards.
    fn presets(&mut self, ui: &mut egui::Ui, running: bool) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::ui_lang::tr("Настройки в один клик")).size(16.0).color(IVORY).strong());
                if let Some(label) = &self.hardware_label {
                    ui.label(RichText::new(label).size(13.0).color(MUTED));
                }
            });
            ui.label(
                RichText::new(crate::ui_lang::tr("По умолчанию стоит стандарт PortWatch Lab для тестеров: вывод 4K, рендер 2560x1440, без генерации кадров. «Лучшие для моего ПК» подбирают разрешение под ваш монитор, апскейлер и его режим под видеокарту."))
                    .size(13.0)
                    .color(MUTED),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let best = egui::Button::new(RichText::new(crate::ui_lang::tr("Лучшие для моего ПК")).size(15.5).strong().color(SAGE_DEEP))
                    .fill(SAGE)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(vec2(220.0, 38.0));
                if ui.add_enabled(!running, best).clicked() {
                    let hw = crate::engine::hardware();
                    let keys = crate::engine::settings_for(&hw);
                    for (k, v) in &keys {
                        self.set_setting(k, v);
                    }
                    let list: Vec<String> = keys.iter().map(|(k, v)| format!("{k} = {v}")).collect();
                    self.hardware_label = Some(hw.gpu_label.clone());
                    self.note = Some((crate::ui_lang::trf("Лучшие настройки для {}: {}", &[&hw.gpu_label, &list.join(", ")]), Instant::now()));
                }
                let lab = egui::Button::new(RichText::new(crate::ui_lang::tr("Стандарт для тестеров PortWatch")).size(15.0).color(IVORY))
                    .fill(CARD_HI)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(vec2(220.0, 38.0));
                if ui.add_enabled(!running, lab).clicked() {
                    for (k, v) in crate::engine::LAB_STANDARD {
                        self.set_setting(k, v);
                    }
                    self.note = Some((crate::ui_lang::tr("Стандарт PortWatch Lab: вывод 3840x2160, рендер 2560x1440 (апскейлер игры 67 %), без генерации кадров").to_owned(), Instant::now()));
                }
            });
        });
    }

    /// Writes one option of settings.ini (the file the Settings page shows).
    fn set_setting(&mut self, key: &str, value: &str) {
        let at = self.settings.sections.iter().enumerate().find_map(|(si, s)| {
            s.items.iter().position(|i| i.key == key).map(|ii| (si, ii))
        });
        if let Some((si, ii)) = at {
            self.settings.set(si, ii, value);
        }
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // The banner, cut to the column's shape, darker toward its bottom left where the
            // name stands.
            let width = ui.available_width();
            let height = (width * 0.36).clamp(220.0, 340.0);
            let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, CornerRadius::same(14), CARD);
            if let Some(banner) = &self.banner {
                let (a, r) = (1920.0 / 1080.0, width / height);
                let uv = if r > a {
                    let h = a / r;
                    Rect::from_min_max(pos2(0.0, (1.0 - h) * 0.5), pos2(1.0, (1.0 + h) * 0.5))
                } else {
                    let w = r / a;
                    Rect::from_min_max(pos2((1.0 - w) * 0.5, 0.0), pos2((1.0 + w) * 0.5, 1.0))
                };
                p.image(banner.id(), rect, uv, Color32::WHITE);
                let mut mesh = egui::Mesh::default();
                let clear = Color32::from_rgba_unmultiplied(12, 12, 16, 0);
                let dark = Color32::from_rgba_unmultiplied(12, 12, 16, 225);
                mesh.colored_vertex(rect.left_top(), clear);
                mesh.colored_vertex(rect.right_top(), clear);
                mesh.colored_vertex(rect.right_bottom(), Color32::from_rgba_unmultiplied(12, 12, 16, 120));
                mesh.colored_vertex(rect.left_bottom(), dark);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(egui::Shape::mesh(mesh));
            }
            p.text(rect.left_bottom() + vec2(26.0, -58.0), egui::Align2::LEFT_BOTTOM, "GTA VI", FontId::proportional(34.0), IVORY);
            p.text(
                rect.left_bottom() + vec2(28.0, -30.0),
                egui::Align2::LEFT_BOTTOM,
                crate::ui_lang::tr("Xbox Series-сборка на ПК через ядро XBOX-Inspector"),
                FontId::proportional(15.0),
                Color32::from_rgb(222, 218, 208),
            );
            ui.add_space(18.0);

            // The start.
            let phase = self.launch.as_ref().map(|l| l.phase.clone());
            let running = phase.as_ref().is_some_and(Phase::running);
            ui.horizontal(|ui| {
                let (label, fill, text) = if running {
                    (crate::ui_lang::tr("Остановить"), Color32::from_rgb(64, 40, 36), CORAL)
                } else {
                    (crate::ui_lang::tr("Играть"), SAGE, SAGE_DEEP)
                };
                let button = egui::Button::new(RichText::new(label).size(19.0).strong().color(text))
                    .fill(fill)
                    .corner_radius(CornerRadius::same(10))
                    .min_size(vec2(210.0, 52.0));
                if ui.add(button).clicked() {
                    if running {
                        self.stop();
                    } else {
                        self.start();
                    }
                }
                ui.add_space(8.0);
                let logs = egui::Button::new(RichText::new(if self.show_log { crate::ui_lang::tr("Скрыть логи") } else { crate::ui_lang::tr("Логи") }).size(16.0).color(IVORY))
                    .fill(CARD_HI)
                    .stroke(Stroke::new(1.0, if self.show_log { SAGE } else { EDGE }))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(vec2(120.0, 52.0));
                if ui.add(logs).clicked() {
                    self.show_log = !self.show_log;
                    if self.show_log {
                        self.past = past_sessions();
                    }
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    let summary = self.summary();
                    ui.label(RichText::new(summary.0).color(IVORY));
                    ui.label(RichText::new(summary.1).size(13.0).color(MUTED));
                });
            });
            ui.add_space(14.0);
            if !running {
                if let Some(text) = self.heavy.panel(ui) {
                    self.note = Some((text, Instant::now()));
                }
            }
            if let Some(l) = self.launch.as_ref() {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        let colour = match l.phase {
                            Phase::InGame => SAGE,
                            Phase::Ended(Some(c)) if c != 0 => CORAL,
                            Phase::Stopped => CORAL,
                            _ => AMBER,
                        };
                        ui.label(RichText::new("●").color(colour));
                        ui.label(RichText::new(l.phase.title()).color(IVORY).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let secs = l.started.elapsed().as_secs();
                            ui.label(RichText::new(format!("{}:{:02}", secs / 60, secs % 60)).color(MUTED));
                        });
                    });
                    progress(ui, l.phase.done(), matches!(l.phase, Phase::InGame));
                    if let (Phase::InGame, Some(fps)) = (&l.phase, l.fps) {
                        ui.horizontal(|ui| {
                            let c = if fps >= 29.5 {
                                SAGE
                            } else if fps >= 19.5 {
                                AMBER
                            } else {
                                CORAL
                            };
                            ui.label(RichText::new(format!("{fps:.1}")).size(30.0).color(c).strong());
                            ui.label(RichText::new(crate::ui_lang::tr("кадров/с отрисовано игрой")).color(MUTED));
                            if let Some(shown) = l.fg_shown {
                                ui.add_space(14.0);
                                ui.label(RichText::new(format!("≈ {shown:.0}")).size(30.0).color(SAGE).strong());
                                ui.label(RichText::new(crate::ui_lang::tr("на экране с генерацией кадров")).color(MUTED));
                            }
                        });
                    }
                    if matches!(l.phase, Phase::Shaders { .. }) {
                        ui.label(
                            RichText::new(crate::ui_lang::tr("Первый запуск новой сборки собирает шейдеры один раз; окно можно свернуть или открыть другой раздел."))
                                .size(13.0)
                                .color(MUTED),
                        );
                    }
                });
                ui.add_space(14.0);
            }
            if self.show_log {
                self.logs(ui);
                ui.add_space(14.0);
            }
            if let Some((note, at)) = &self.note {
                if at.elapsed() < Duration::from_secs(8) {
                    ui.label(RichText::new(note).color(CORAL));
                }
            }

            // What this start will be.
            ui.columns(3, |cols| {
                info(&mut cols[0], crate::ui_lang::tr("Ядро"), "XBS core", crate::ui_lang::tr("собрано из модулей LarpCity, larp-amd, ReVictory и VIctory и наших плагинов SLOP-Injector"));
                let get = |k: &str| self.settings.get(k).filter(|v| *v != "default");
                let res = get("resolution").unwrap_or("3840x2160");
                let up = get("upscaler").unwrap_or("off");
                let out = if up == "off" {
                    crate::ui_lang::trf("вывод {}, встроенный апскейлер игры (рендер 2/3)", &[&res])
                } else {
                    crate::ui_lang::trf("вывод {}, {} {}", &[&res, &up.to_uppercase(), &get("upscaler_mode").unwrap_or("quality")])
                };
                info(&mut cols[1], crate::ui_lang::tr("Картинка"), &self.menu.console_name(), &out);
                let fg = get("frame_generation").unwrap_or("off");
                if fg == "off" {
                    info(&mut cols[2], crate::ui_lang::tr("Кадры"), crate::ui_lang::tr("без генерации кадров"), crate::ui_lang::tr("каждый показанный кадр отрисован игрой; ограничения 60 к/с нет"));
                } else {
                    info(&mut cols[2], crate::ui_lang::tr("Кадры"), &crate::ui_lang::trf("генерация кадров {}", &[&fg]), crate::ui_lang::tr("счётчик FPS выше, отклик как у настоящих кадров; нужен апскейлер"));
                }
            });
            ui.add_space(12.0);
            self.presets(ui, running);
            ui.add_space(10.0);
            ui.label(
                RichText::new(crate::ui_lang::tr("Во время игры: F1 — настройки, F2 — малая панель FPS, F3 — панель замеров, F4 — вид от первого лица."))
                    .size(13.0)
                    .color(MUTED),
            );
        });
    }

    /// The logs: this start's steps and frame rate, its output, and the earlier starts.
    fn logs(&mut self, ui: &mut egui::Ui) {
        if let Some(l) = self.launch.as_ref() {
            card(ui, |ui| {
                ui.label(RichText::new(crate::ui_lang::tr("ЭТОТ ЗАПУСК")).size(11.5).color(SAGE).strong());
                let world: Vec<f32> = l.samples.iter().map(|s| s.1).collect();
                ui.columns(4, |c| {
                    let in_game = l.in_game_at.map_or(0.0, |t| t.elapsed().as_secs_f32());
                    stat(&mut c[0], crate::ui_lang::tr("В игре"), &mmss(in_game));
                    let avg = (!world.is_empty()).then(|| world.iter().sum::<f32>() / world.len() as f32);
                    stat(&mut c[1], crate::ui_lang::tr("Средний FPS"), &avg.map_or("—".into(), |a| format!("{a:.1}")));
                    let lo = world.iter().copied().fold(f32::MAX, f32::min);
                    let hi = world.iter().copied().fold(0.0f32, f32::max);
                    stat(&mut c[2], crate::ui_lang::tr("Мин / макс"), &if world.is_empty() { "—".into() } else { format!("{lo:.1} / {hi:.1}") });
                    stat(&mut c[3], crate::ui_lang::tr("Сейчас"), &l.fps.map_or("—".into(), |f| format!("{f:.1}")));
                });
                ui.add_space(6.0);
                fps_chart(ui, &world, 120.0);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (at, name) in &l.steps {
                        ui.label(RichText::new(mmss(*at)).monospace().color(MUTED));
                        ui.label(RichText::new(format!("{name}   ")).color(TEXT));
                    }
                });
                ui.add_space(4.0);
                if ui.selectable_label(self.show_raw, crate::ui_lang::tr("Вывод ядра")).clicked() {
                    self.show_raw = !self.show_raw;
                }
                if self.show_raw {
                    egui::Frame::new().fill(Color32::from_rgb(13, 14, 17)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10)).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(240.0).stick_to_bottom(true).show(ui, |ui| {
                            for line in &l.log {
                                ui.label(RichText::new(line).monospace().size(12.0).color(MUTED));
                            }
                        });
                    });
                }
            });
            ui.add_space(10.0);
        }
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::ui_lang::tr("ПРОШЛЫЕ ЗАПУСКИ")).size(11.5).color(SAGE).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button(crate::ui_lang::tr("Обновить")).clicked() {
                        self.past = past_sessions();
                    }
                });
            });
            if self.past.is_empty() {
                ui.label(RichText::new(crate::ui_lang::tr("Запусков пока нет.")).color(MUTED));
            }
            egui::Grid::new("past").striped(true).spacing(vec2(22.0, 6.0)).show(ui, |ui| {
                for h in [crate::ui_lang::tr("Когда"), crate::ui_lang::tr("Длилось"), crate::ui_lang::tr("Средний FPS"), crate::ui_lang::tr("Мин"), crate::ui_lang::tr("Макс"), crate::ui_lang::tr("Замеров"), crate::ui_lang::tr("FPS в мире")] {
                    ui.label(RichText::new(h).size(12.5).color(MUTED));
                }
                ui.end_row();
                for p in &self.past {
                    ui.label(RichText::new(&p.when).color(IVORY));
                    ui.label(crate::ui_lang::trf("{} мин", &[&format!("{:.0}", p.minutes)]));
                    match p.world {
                        Some((n, lo, avg, hi)) => {
                            let c = if avg >= 29.5 { SAGE } else if avg >= 19.5 { AMBER } else { CORAL };
                            ui.label(RichText::new(format!("{avg:.1}")).color(c).strong());
                            ui.label(format!("{lo:.1}"));
                            ui.label(format!("{hi:.1}"));
                            ui.label(format!("{n}"));
                        }
                        None => {
                            ui.label(RichText::new(crate::ui_lang::tr("мир не достигнут")).color(MUTED));
                            ui.label("");
                            ui.label("");
                            ui.label("");
                        }
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(180.0, 26.0), Sense::hover());
                    spark(ui, r, &p.samples);
                    ui.end_row();
                }
            });
        });
    }

    /// The button's neighbours: the folder and what the next start does.
    fn summary(&self) -> (String, String) {
        let first = !crate::engine::engine_home().join("data").join("7952987A").join("settings.ini").is_file();
        let line = match self.launch.as_ref().map(|l| &l.phase) {
            Some(Phase::InGame) => crate::ui_lang::tr("Игра идёт. Окно лаунчера можно закрыть: игра останется.").to_owned(),
            Some(p) if p.running() => crate::ui_lang::tr("Запуск идёт. Если закрыть окно, запуск остановится.").to_owned(),
            _ if first => crate::ui_lang::tr("Первый запуск: движок распакуется, шейдеры соберутся один раз.").to_owned(),
            _ => crate::ui_lang::tr("Всё готово к запуску.").to_owned(),
        };
        (line, self.root.display().to_string())
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(crate::ui_lang::tr("Настройки")).size(26.0).color(IVORY).strong());
        ui.label(
            RichText::new(crate::ui_lang::tr("Те же настройки, что в F1 во время игры: один и тот же файл. Сохраняются сразу; часть действует со следующего запуска."))
                .color(MUTED),
        );
        ui.add_space(10.0);
        let running = self.launch.as_ref().is_some_and(|l| l.phase.running());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.presets(ui, running);
            ui.add_space(10.0);
            section(ui, "XBOX-Inspector");
            card(ui, |ui| {
                let mut changed = false;
                row(ui, crate::ui_lang::tr("Панель замеров при старте"), crate::ui_lang::tr("Панель F3 открыта сразу после запуска."), |ui| {
                    changed |= toggle(ui, &mut self.prefs.stats_at_start).changed();
                });
                if changed {
                    self.prefs.save();
                }
                let consoles = [("series-x", "Xbox Series X"), ("series-s", "Xbox Series S")];
                let mut console = self.menu.get("console").unwrap_or("series-x").to_owned();
                row(ui, crate::ui_lang::tr("Консоль"), crate::ui_lang::tr("Какой консолью видит себя игра (её профиль настроек и памяти). Со следующего запуска."), |ui| {
                    egui::ComboBox::from_id_salt("console")
                        .width(220.0)
                        .selected_text(consoles.iter().find(|c| c.0 == console).map_or(console.as_str(), |c| c.1))
                        .show_ui(ui, |ui| {
                            for (v, n) in consoles {
                                ui.selectable_value(&mut console, v.to_owned(), n);
                            }
                        });
                });
                if Some(console.as_str()) != self.menu.get("console") {
                    self.menu.set("console", &console);
                }
                let modes = [("borderless", crate::ui_lang::tr("Полный экран")), ("windowed", crate::ui_lang::tr("В окне"))];
                let mut mode = self.menu.get("display_mode").unwrap_or("borderless").to_owned();
                row(ui, crate::ui_lang::tr("Окно игры"), crate::ui_lang::tr("Полный экран без рамки или обычное окно."), |ui| {
                    egui::ComboBox::from_id_salt("display_mode")
                        .width(220.0)
                        .selected_text(modes.iter().find(|c| c.0 == mode).map_or(mode.as_str(), |c| c.1))
                        .show_ui(ui, |ui| {
                            for (v, n) in modes {
                                ui.selectable_value(&mut mode, v.to_owned(), n);
                            }
                        });
                });
                if Some(mode.as_str()) != self.menu.get("display_mode") {
                    self.menu.set("display_mode", &mode);
                }
            });
            if self.settings.sections.is_empty() {
                ui.add_space(12.0);
                ui.label(RichText::new(crate::ui_lang::tr("Файл настроек игры появится после первого запуска.")).color(MUTED));
                return;
            }
            let mut write = None;
            for (si, s) in self.settings.sections.iter().enumerate() {
                section(ui, ini::section_name(&s.name));
                card(ui, |ui| {
                    for (ii, item) in s.items.iter().enumerate() {
                        let (title, about) = ini::russian(&item.key).unwrap_or((item.title.as_str(), item.about.as_str()));
                        let mut value = item.value.clone();
                        row(ui, title, about, |ui| {
                            egui::ComboBox::from_id_salt(&item.key)
                                .width(220.0)
                                .selected_text(ini::value_name(&value))
                                .height(360.0)
                                .show_ui(ui, |ui| {
                                    for v in &item.values {
                                        ui.selectable_value(&mut value, v.clone(), ini::value_name(v));
                                    }
                                });
                        });
                        if value != item.value {
                            write = Some((si, ii, value));
                        }
                    }
                });
            }
            if let Some((si, ii, value)) = write {
                self.settings.set(si, ii, &value);
            }
        });
    }

    fn docs_page(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(crate::ui_lang::tr("Документация")).size(26.0).color(IVORY).strong());
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (i, (name, _)) in DOCS.iter().enumerate() {
                let selected = self.doc == i;
                let text = RichText::new(*name).color(if selected { IVORY } else { MUTED });
                let b = egui::Button::new(text)
                    .fill(if selected { CARD_HI } else { BG })
                    .stroke(if selected { Stroke::new(1.0, SAGE) } else { Stroke::new(1.0, EDGE) })
                    .corner_radius(CornerRadius::same(8));
                if ui.add(b).clicked() {
                    self.doc = i;
                }
            }
        });
        ui.add_space(10.0);
        egui::Frame::new().fill(CARD).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(26, 20)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(self.doc).show(ui, |ui| {
                markdown(ui, DOCS[self.doc].1);
            });
        });
    }
}

/// An on/off switch: a pill with a knob, sage when on.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(46.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let track = if *on { Color32::from_rgb(70, 128, 94) } else { Color32::from_rgb(52, 56, 66) };
    p.rect_filled(rect, CornerRadius::same(12), track);
    p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, if *on { SAGE } else { EDGE }), StrokeKind::Inside);
    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    p.circle_filled(pos2(x, rect.center().y), 8.5, if *on { IVORY } else { Color32::from_rgb(160, 166, 176) });
    resp
}

fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, Color32::from_rgb(36, 39, 46)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

fn section(ui: &mut egui::Ui, name: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(name.to_uppercase()).size(12.5).color(SAGE).strong());
    ui.add_space(4.0);
}

/// A setting's row: its name and what it does at the left, its control at the right.
fn row(ui: &mut egui::Ui, title: &str, about: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let right = 240.0;
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - right).max(200.0));
            ui.label(RichText::new(title).color(IVORY));
            if !about.is_empty() {
                ui.label(RichText::new(about).size(12.5).color(MUTED));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
    ui.add_space(4.0);
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, Color32::from_rgb(36, 39, 46)));
    ui.add_space(6.0);
}

fn stat(ui: &mut egui::Ui, head: &str, value: &str) {
    ui.label(RichText::new(head).size(12.0).color(MUTED));
    ui.label(RichText::new(value).size(22.0).color(IVORY).strong());
}

/// A small line of a start's frame rate, in a row of the earlier starts.
fn spark(ui: &egui::Ui, rect: Rect, samples: &[f32]) {
    let p = ui.painter_at(rect);
    if samples.len() < 2 {
        return;
    }
    let top = samples.iter().copied().fold(40.0f32, f32::max);
    let n = samples.len() as f32 - 1.0;
    let pts: Vec<egui::Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &f)| pos2(rect.left() + rect.width() * i as f32 / n, rect.bottom() - 2.0 - (f / top) * (rect.height() - 4.0)))
        .collect();
    p.hline(rect.x_range(), rect.bottom() - 2.0 - (30.0 / top) * (rect.height() - 4.0), Stroke::new(1.0, SAGE.gamma_multiply(0.3)));
    p.add(egui::Shape::line(pts, Stroke::new(1.3, SAGE)));
}

fn info(ui: &mut egui::Ui, head: &str, title: &str, text: &str) {
    card(ui, |ui| {
        ui.label(RichText::new(head.to_uppercase()).size(11.5).color(SAGE).strong());
        ui.label(RichText::new(title).color(IVORY).strong());
        ui.label(RichText::new(text).size(13.0).color(MUTED));
    });
}

/// A slim bar: the share done, sage when the game runs, amber while it starts.
fn progress(ui: &mut egui::Ui, done: f32, finished: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(40, 43, 51));
    let mut fill = rect;
    fill.set_width(rect.width() * done.clamp(0.0, 1.0));
    p.rect_filled(fill, CornerRadius::same(4), if finished { SAGE } else { AMBER });
    p.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgb(46, 50, 59)), StrokeKind::Inside);
}

/// The documents, embedded: a tab for each.
const DOCS: &[(&str, &str)] = &[
    ("Guide", include_str!("../../../docs/GUIDE.md")),
    ("Engine", include_str!("../../../docs/ENGINE.md")),
    ("Switches", include_str!("../../../docs/SLOP-INJECTOR.md")),
    ("Licences", include_str!("../../../docs/LICENSES.md")),
];

/// The documents' Markdown, as much of it as they use: headings, lists, tables, code blocks,
/// `**strong**` and `` `code` `` within a line.
fn markdown(ui: &mut egui::Ui, text: &str) {
    let mut lines = text.lines().peekable();
    let mut code = false;
    let mut code_lines: Vec<&str> = Vec::new();
    while let Some(line) = lines.next() {
        if line.trim_start().starts_with("```") {
            if code {
                egui::Frame::new().fill(Color32::from_rgb(17, 18, 22)).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(code_lines.join("\n")).monospace().color(TEXT));
                });
                code_lines.clear();
            }
            code = !code;
            continue;
        }
        if code {
            code_lines.push(line);
            continue;
        }
        let t = line.trim_end();
        if t.starts_with('|') {
            let mut rows = vec![t];
            while let Some(next) = lines.peek() {
                if next.trim_start().starts_with('|') {
                    rows.push(lines.next().unwrap_or_default().trim_end());
                } else {
                    break;
                }
            }
            table(ui, &rows);
            continue;
        }
        if let Some(h) = t.strip_prefix("# ") {
            ui.add_space(6.0);
            ui.label(RichText::new(h).size(26.0).color(IVORY).strong());
            ui.add_space(4.0);
        } else if let Some(h) = t.strip_prefix("## ") {
            ui.add_space(12.0);
            ui.label(RichText::new(h).size(20.0).color(IVORY).strong());
            ui.add_space(2.0);
        } else if let Some(h) = t.strip_prefix("### ") {
            ui.add_space(8.0);
            ui.label(RichText::new(h).size(16.5).color(SAGE).strong());
        } else if t.trim().is_empty() {
            ui.add_space(6.0);
        } else {
            let indent = t.len() - t.trim_start().len();
            let body = t.trim_start();
            let (bullet, body) = if let Some(b) = body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")) {
                (Some("•".to_owned()), b)
            } else if let Some((n, b)) = body.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
                (Some(format!("{n}.")), b)
            } else {
                (None, body)
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if let Some(b) = bullet {
                    ui.add_space(indent as f32 * 6.0 + 4.0);
                    ui.label(RichText::new(format!("{b}  ")).color(SAGE));
                }
                inline(ui, body);
            });
        }
    }
}

/// A line's text with its `**strong**` and `` `code` `` parts.
fn inline(ui: &mut egui::Ui, text: &str) {
    let mut strong = false;
    let mut mono = false;
    let mut part = String::new();
    let flush = |ui: &mut egui::Ui, part: &mut String, strong: bool, mono: bool| {
        if part.is_empty() {
            return;
        }
        let mut t = RichText::new(part.as_str());
        if mono {
            t = t.monospace().color(Color32::from_rgb(214, 196, 160));
        } else if strong {
            t = t.strong().color(IVORY);
        } else {
            t = t.color(TEXT);
        }
        ui.label(t);
        part.clear();
    };
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '`' {
            flush(ui, &mut part, strong, mono);
            mono = !mono;
        } else if c == '*' && chars.peek() == Some(&'*') && !mono {
            chars.next();
            flush(ui, &mut part, strong, mono);
            strong = !strong;
        } else {
            part.push(c);
        }
    }
    flush(ui, &mut part, strong, mono);
}

fn table(ui: &mut egui::Ui, rows: &[&str]) {
    let cells = |r: &str| -> Vec<String> { r.trim().trim_matches('|').split('|').map(|c| c.trim().to_owned()).collect() };
    let mut body: Vec<Vec<String>> = Vec::new();
    for r in rows {
        let c = cells(r);
        if c.iter().all(|x| x.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ') && !x.is_empty()) {
            continue;
        }
        body.push(c);
    }
    ui.add_space(4.0);
    egui::Frame::new().fill(Color32::from_rgb(24, 26, 31)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10)).show(ui, |ui| {
        egui::Grid::new(rows.first().copied().unwrap_or("t")).striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
            for (i, r) in body.iter().enumerate() {
                for c in r {
                    let t = c.replace("**", "").replace('`', "");
                    ui.label(if i == 0 { RichText::new(t).color(SAGE).strong() } else { RichText::new(t).color(TEXT) });
                }
                ui.end_row();
            }
        });
    });
    ui.add_space(4.0);
}

/// The core's settings files, as F1 keeps them.
mod ini {
    use std::path::{Path, PathBuf};

    pub struct Item {
        pub key: String,
        pub title: String,
        pub about: String,
        pub values: Vec<String>,
        pub value: String,
        /// The line of the file it stands on.
        line: usize,
    }

    pub struct Section {
        pub name: String,
        pub items: Vec<Item>,
    }

    /// `settings.ini`: each option's comment above it names it, says what it does and lists
    /// its values (`; Values: a, b, c. Takes effect ...`).
    pub struct File {
        path: PathBuf,
        lines: Vec<String>,
        pub sections: Vec<Section>,
    }

    impl File {
        pub fn load(path: &Path) -> File {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let lines: Vec<String> = text.split('\n').map(|l| l.trim_end_matches('\r').to_owned()).collect();
            let mut sections: Vec<Section> = Vec::new();
            let mut notes: Vec<String> = Vec::new();
            for (n, raw) in lines.iter().enumerate() {
                let l = raw.trim();
                if l.is_empty() {
                    notes.clear();
                } else if let Some(c) = l.strip_prefix(';') {
                    notes.push(c.trim().to_owned());
                } else if l.starts_with('[') && l.ends_with(']') {
                    sections.push(Section { name: l[1..l.len() - 1].to_owned(), items: Vec::new() });
                    notes.clear();
                } else if let Some((k, v)) = l.split_once('=') {
                    let (title, about) = notes
                        .first()
                        .map(|f| match f.split_once(". ") {
                            Some((t, a)) => (t.to_owned(), a.to_owned()),
                            None => (f.trim_end_matches('.').to_owned(), String::new()),
                        })
                        .unwrap_or_else(|| (k.trim().to_owned(), String::new()));
                    let values = notes.iter().find_map(|c| c.strip_prefix("Values: ")).map(values).unwrap_or_default();
                    if values.is_empty() {
                        notes.clear();
                        continue;
                    }
                    if sections.is_empty() {
                        sections.push(Section { name: "picture".into(), items: Vec::new() });
                    }
                    let value = v.trim().to_owned();
                    let mut values = values;
                    if !values.contains(&value) {
                        values.push(value.clone());
                    }
                    if let Some(s) = sections.last_mut() {
                        s.items.push(Item { key: k.trim().to_owned(), title, about, values, value, line: n });
                    }
                    notes.clear();
                }
            }
            sections.retain(|s| !s.items.is_empty());
            File { path: path.to_path_buf(), lines, sections }
        }

        pub fn get(&self, key: &str) -> Option<&str> {
            self.sections.iter().flat_map(|s| &s.items).find(|i| i.key == key).map(|i| i.value.as_str())
        }

        /// Changes one option and writes the file back with every other line as it was.
        pub fn set(&mut self, section: usize, item: usize, value: &str) {
            let Some(it) = self.sections.get_mut(section).and_then(|s| s.items.get_mut(item)) else { return };
            it.value = value.to_owned();
            self.lines[it.line] = format!("{} = {}", it.key, value);
            let _ = std::fs::write(&self.path, self.lines.join("\r\n"));
        }
    }

    /// `a, b, 0 to 30. Takes effect ...`: the values, a range as its whole numbers.
    fn values(text: &str) -> Vec<String> {
        let list = text.split(". ").next().unwrap_or("").trim_end_matches('.');
        let mut out = Vec::new();
        for v in list.split(", ") {
            let v = v.trim();
            if let Some((a, b)) = v.split_once(" to ") {
                if let (Ok(a), Ok(b)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
                    if b >= a && b - a <= 200 {
                        out.extend((a..=b).map(|n| n.to_string()));
                        continue;
                    }
                }
            }
            if !v.is_empty() {
                out.push(v.to_owned());
            }
        }
        out
    }

    /// `menu_style.ini`: `key = value` lines.
    pub struct Menu {
        path: PathBuf,
        lines: Vec<String>,
    }

    impl Menu {
        pub fn load(path: &Path) -> Menu {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            Menu { path: path.to_path_buf(), lines: text.lines().map(str::to_owned).filter(|l| !l.trim().is_empty()).collect() }
        }
        pub fn get(&self, key: &str) -> Option<&str> {
            self.lines.iter().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim()))
        }
        pub fn set(&mut self, key: &str, value: &str) {
            let line = format!("{key} = {value}");
            match self.lines.iter_mut().find(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key)) {
                Some(l) => *l = line,
                None => self.lines.push(line),
            }
            if let Some(d) = self.path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(&self.path, self.lines.join("\n") + "\n");
        }
        pub fn console_name(&self) -> String {
            match self.get("console") {
                Some("series-s") => "Xbox Series S".into(),
                _ => "Xbox Series X".into(),
            }
        }
    }

    pub fn section_name(name: &str) -> &str {
        match name {
            "picture" => crate::ui_lang::tr("Картинка и кадры"),
            "untested" => crate::ui_lang::tr("Непроверенные настройки игры"),
            "controls" => crate::ui_lang::tr("Управление"),
            other => other,
        }
    }

    pub fn value_name(v: &str) -> String {
        match v {
            "default" => crate::ui_lang::tr("по умолчанию").into(),
            "off" => crate::ui_lang::tr("выкл.").into(),
            "on" => crate::ui_lang::tr("вкл.").into(),
            "native" => crate::ui_lang::tr("родное (1:1)").into(),
            "ultra quality" => crate::ui_lang::tr("ультра-качество").into(),
            "quality" => crate::ui_lang::tr("качество").into(),
            "balanced" => crate::ui_lang::tr("баланс").into(),
            "performance" => crate::ui_lang::tr("производительность").into(),
            "ultra performance" => crate::ui_lang::tr("ультра-производительность").into(),
            "full" => crate::ui_lang::tr("полное").into(),
            "1 level down" => crate::ui_lang::tr("на уровень ниже").into(),
            "2 levels down" => crate::ui_lang::tr("на два уровня ниже").into(),
            "low" => crate::ui_lang::tr("низкое").into(),
            "medium" => crate::ui_lang::tr("среднее").into(),
            "high" => crate::ui_lang::tr("высокое").into(),
            "ultra" => crate::ui_lang::tr("ультра").into(),
            "boost" => "boost".into(),
            other => other.to_owned(),
        }
    }

    /// Russian names for the options the F1 menu shows first; the file's own English for the rest.
    pub fn russian(key: &str) -> Option<(&'static str, &'static str)> {
        Some(match key {
            "language" => (crate::ui_lang::tr("Язык"), crate::ui_lang::tr("Язык меню F1, панели замеров и подсказок.")),
            "resolution" => (crate::ui_lang::tr("Разрешение вывода"), crate::ui_lang::tr("Размер окна и кадра игры. Со следующего запуска.")),
            "frame_rate" => (crate::ui_lang::tr("Ограничение кадров"), crate::ui_lang::tr("XBOX-Inspector снимает ограничение при запуске (до 1000 к/с).")),
            "upscaler" => (crate::ui_lang::tr("Апскейлер"), crate::ui_lang::tr("DLSS, FSR, DittoSR или собственный апскейлер игры (off: рендер 2/3 вывода).")),
            "upscaler_mode" => (crate::ui_lang::tr("Режим апскейлера"), crate::ui_lang::tr("Размер рендера как часть вывода: качество 0.667, баланс 0.58, производительность 0.5.")),
            "upscaler_sharpening" => (crate::ui_lang::tr("Резкость апскейлера"), crate::ui_lang::tr("Резкость после апскейлера.")),
            "exposure" => (crate::ui_lang::tr("Экспозиция (EV)"), crate::ui_lang::tr("Яркость готовой картинки, сразу.")),
            "frame_generation" => (crate::ui_lang::tr("Генерация кадров"), crate::ui_lang::tr("Дорисованные кадры между кадрами игры. XBOX-Inspector не включает её сам.")),
            "frame_generator" => (crate::ui_lang::tr("Генератор кадров"), crate::ui_lang::tr("Чем дорисовываются кадры, если генерация включена.")),
            "reflex" => ("NVIDIA Reflex", crate::ui_lang::tr("Меньше задержка ввода на картах NVIDIA.")),
            "texture_detail" => (crate::ui_lang::tr("Детализация текстур"), crate::ui_lang::tr("Подгружаемые текстуры на уровень-два грубее: меньше видеопамяти.")),
            "first_person" => (crate::ui_lang::tr("Вид от первого лица"), crate::ui_lang::tr("Камера из глаз персонажа (F4).")),
            "scaling_mode" => (crate::ui_lang::tr("Масштаб рендера игры"), crate::ui_lang::tr("Собственный размер рендера игры как часть вывода.")),
            "taa" => (crate::ui_lang::tr("Временное сглаживание"), crate::ui_lang::tr("TAA игры: 0 выключает.")),
            "motion_blur" => (crate::ui_lang::tr("Размытие в движении"), ""),
            "motion_blur_limit" => (crate::ui_lang::tr("Предел размытия"), ""),
            "motion_blur_scale" => (crate::ui_lang::tr("Сила размытия"), ""),
            "gamma" => (crate::ui_lang::tr("Гамма"), crate::ui_lang::tr("Гамма картинки (15 = 2.4 у игры по умолчанию).")),
            "sync_interval" => (crate::ui_lang::tr("Интервал синхронизации"), crate::ui_lang::tr("Обновлений экрана на кадр, только без ограничения кадров.")),
            "hud_placement" => (crate::ui_lang::tr("Положение HUD"), crate::ui_lang::tr("Радар на сверхшироких мониторах.")),
            "hud_scale" => (crate::ui_lang::tr("Размер HUD"), crate::ui_lang::tr("Размер радара.")),
            "nvapi_cvv" => ("NVAPI CVV", crate::ui_lang::tr("Видеопамять, видимая процессору (Resizable BAR). Со следующего запуска.")),
            "realism" => (crate::ui_lang::tr("Реализм (XBOX-Inspector)"), crate::ui_lang::tr("Наш проход реализма поверх кадра.")),
            "bvh_quality" => (crate::ui_lang::tr("Качество структур трассировки"), crate::ui_lang::tr("Лёгкие структуры трассировки лучей экономят видеопамять.")),
            _ => return None,
        })
    }
}

/// Whether the first graphics card Windows lists is NVIDIA's (DLSS); asked once.
fn gpu_is_nvidia() -> bool {
    static NVIDIA: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NVIDIA.get_or_init(|| {
        use std::os::windows::process::CommandExt;
        Command::new("powershell")
            .args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name) -join ';'"])
            .stdin(Stdio::null())
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_uppercase().contains("NVIDIA"))
            .unwrap_or(true)
    })
}

/// Models a local Ollama (127.0.0.1:11434) holds in the card's memory are told to leave it
/// (`keep_alive: 0`), so the game has the whole card. Nothing happens where none runs.
fn free_local_models() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;
    fn call(method: &str, path: &str, body: &str) -> Option<String> {
        let addr = "127.0.0.1:11434".parse().ok()?;
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(20))).ok()?;
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(req.as_bytes()).ok()?;
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        Some(out)
    }
    let Some(ps) = call("GET", "/api/ps", "") else { return };
    // Each loaded model's name: `"name":"..."` in the listing.
    for part in ps.split("\"name\":\"").skip(1) {
        if let Some(name) = part.split('"').next() {
            let _ = call("POST", "/api/generate", &format!("{{\"model\":\"{name}\",\"keep_alive\":0}}"));
        }
    }
}

/// A mod of the Mods page: its files (put in `%LOCALAPPDATA%\XBOX-Inspector\mods\<id>`), the DLL
/// the core loads, and the mod it needs.
struct ModDef {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    files: &'static [(&'static str, &'static [u8])],
    dll: Option<&'static str>,
    needs: Option<&'static str>,
    /// Lua scripts for the trainer, put in its scripts folder (`%LOCALAPPDATA%\gta6master\scripts`).
    scripts: &'static [(&'static str, &'static [u8])],
}

const MODS: &[ModDef] = &[ModDef {
    id: "trainer",
    name: "Трейнер GTAVI Master",
    about: "Внутриигровые моды в одном меню: Insert или Home в игре. Полёт сквозь стены, чит-коды, бессмертие, деньги, патроны, телепорт, машины, погода и время, фоторежим, хаос, гонки, клоны и другие вкладки. Основа: github.com/dliedke/gta6master-vodka (MIT), собран без автообновления.",
    files: &[
        ("gta6master.dll", include_bytes!("../assets/mods/trainer/gta6master.dll")),
        ("LICENSE-gta6master.txt", include_bytes!("../assets/mods/trainer/LICENSE-gta6master.txt")),
        ("LICENSE-Lua-5.4.txt", include_bytes!("../assets/mods/trainer/LICENSE-Lua-5.4.txt")),
        ("LICENSE-imgui.txt", include_bytes!("../assets/mods/trainer/LICENSE-imgui.txt")),
        ("LICENSE-minhook.txt", include_bytes!("../assets/mods/trainer/LICENSE-minhook.txt")),
    ],
    dll: Some("gta6master.dll"),
    needs: None,
    scripts: &[
        ("xbs_chaos_mode.lua", include_bytes!("../assets/mods/lua/xbs_chaos_mode.lua")),
        ("xbs_cheats.lua", include_bytes!("../assets/mods/lua/xbs_cheats.lua")),
        ("xbs_clone_squad.lua", include_bytes!("../assets/mods/lua/xbs_clone_squad.lua")),
        ("xbs_crowd_control.lua", include_bytes!("../assets/mods/lua/xbs_crowd_control.lua")),
        ("xbs_director.lua", include_bytes!("../assets/mods/lua/xbs_director.lua")),
        ("xbs_fitness.lua", include_bytes!("../assets/mods/lua/xbs_fitness.lua")),
        ("xbs_flight.lua", include_bytes!("../assets/mods/lua/xbs_flight.lua")),
        ("xbs_garage.lua", include_bytes!("../assets/mods/lua/xbs_garage.lua")),
        ("xbs_ghost_mode.lua", include_bytes!("../assets/mods/lua/xbs_ghost_mode.lua")),
        ("xbs_gunsmith.lua", include_bytes!("../assets/mods/lua/xbs_gunsmith.lua")),
        ("xbs_photo_mode.lua", include_bytes!("../assets/mods/lua/xbs_photo_mode.lua")),
        ("xbs_police_control.lua", include_bytes!("../assets/mods/lua/xbs_police_control.lua")),
        ("xbs_street_race.lua", include_bytes!("../assets/mods/lua/xbs_street_race.lua")),
        ("xbs_survival.lua", include_bytes!("../assets/mods/lua/xbs_survival.lua")),
        ("xbs_teleport_hub.lua", include_bytes!("../assets/mods/lua/xbs_teleport_hub.lua")),
    ],
}];


/// Community mods from PortWatch's catalogue (portwatch-vi.xyz/mods, data/mods.json of
/// 4lwayz/portwatch-vi, 2026-12-15): not shipped or run by XBOX-Inspector. The launcher shows
/// what each does, its licence and what players reported working, and opens the author's page
/// and the mods folder; each installs by its author's own steps.
struct CommunityMod {
    group: &'static str,
    name: &'static str,
    repo: &'static str,
    licence: &'static str,
    about: &'static str,
    works: &'static str,
}

const COMMUNITY: &[CommunityMod] = &[
    CommunityMod { group: "Мультиплеер", name: "SixM", repo: "DerpyLeader/SixM", licence: "MIT", about: "Мультиплеер-платформа: свой выделенный сервер, Lua-ресурсы и клиент, игровые режимы пишутся скриптами.", works: "LarpCity 1/1" },
    CommunityMod { group: "Мультиплеер", name: "VI:MP", repo: "bcortezf/VI-MP", licence: "GPL-3.0", about: "Мультиплеер в духе FiveM и alt:V: выделенный сервер с игроками и Lua-скрипты.", works: "larp-amd, larp-xmem, vodka, LarpCity" },
    CommunityMod { group: "Мультиплеер", name: "ReVIvedMP", repo: "ReVIvedMP/ReVIved-MP", licence: "GPL-3.0", about: "Мультиплеер со своим лаунчером и списком серверов.", works: "vodka 4/4, LarpCity 1/1" },
    CommunityMod { group: "Мультиплеер", name: "GotTwoApples", repo: "TideOPL/GotTwoApples", licence: "GPL-3.0", about: "Меню-трейнер и экспериментальный кооператив в свободной игре.", works: "LarpCity 1/1" },
    CommunityMod { group: "Мультиплеер", name: "4 Players Co-op", repo: "vyksav/4PlayersCoop", licence: "GPL-3.0", about: "Сюжет вдвоём, втроём или вчетвером: на одном ПК или по сети через Parsec.", works: "LarpCity 1/1" },
    CommunityMod { group: "Телефон", name: "Scorpion YouTube Phone", repo: "therealencryptedstudios/scorpion-youtube-phone", licence: "без лицензии", about: "Приложение YouTube в игровом телефоне, с управлением с геймпада.", works: "нет отчётов" },
    CommunityMod { group: "Телефон", name: "Ringtone6", repo: "itzdaimy/Ringtone6", licence: "MIT", about: "Свой рингтон в игровом телефоне: выберите WAV или MP3.", works: "LarpCity 1/1" },
    CommunityMod { group: "Развлечения", name: "Protagonist Swap", repo: "Sweet-Victory/protagonist-swap-mod", licence: "GPL-3.0", about: "Играйте любым сюжетным персонажем вместо Лусии или Джейсона: своё лицо, тело, причёски и одежда.", works: "LarpCity 3/4, larp-amd 1/1" },
    CommunityMod { group: "Развлечения", name: "Modmee Character Editor", repo: "Modmee/modmee-character-editor", licence: "GPL-3.0", about: "Редактор персонажа в игре (F5): ползунки тела, размеры и прочее.", works: "LarpCity 3/3, vodka 1/1" },
    CommunityMod { group: "Развлечения", name: "ViceNET (ИИ-прохожие)", repo: "trevaun23/ViceNET", licence: "MIT", about: "С прохожими можно говорить текстом или голосом: они отвечают вслух, помнят вас и пишут сообщения.", works: "нет отчётов" },
    CommunityMod { group: "Развлечения", name: "Flying Cars", repo: "iMex6K/FlyingCarsGTAVI", licence: "см. страницу", about: "Летающие машины, как чит из San Andreas.", works: "LarpCity 1/1" },
    CommunityMod { group: "Развлечения", name: "LarpFPV", repo: "Printathan/LarpFPV", licence: "GPL-3.0", about: "FPV-дрон над городом: управление с пульта или геймпада.", works: "нет отчётов" },
    CommunityMod { group: "Развлечения", name: "Leonida Undead", repo: "ssyst3mfr/leonida-undead", licence: "см. страницу", about: "Режим зомби-волн: раунды, магазин, ящик с оружием, бонусы.", works: "vodka 1/1" },
    CommunityMod { group: "Основа для модов", name: "VISE", repo: "letilav0/VISE", licence: "MIT", about: "Загрузчик модов и скрипты (Luau, .asi). Нужен модам Leonida Patrol, Open All Interiors, Simple Camera и другим.", works: "LarpCity 9/9, vodka 2/2" },
    CommunityMod { group: "Основа для модов", name: "Leonida Patrol (нужен VISE)", repo: "Zockernext/leonida-patrol", licence: "см. страницу", about: "Работа полицейским: смены, рация, остановки, погони и аресты.", works: "нет отчётов" },
    CommunityMod { group: "Основа для модов", name: "Open All Interiors (нужен VISE)", repo: "AvixWinner/open-all-interiors", licence: "GPL-3.0", about: "Открывает закрытые помещения по всему миру.", works: "нет отчётов" },
    CommunityMod { group: "Графика и камера", name: "hdr-larp", repo: "sov87/hdr-larp", licence: "GPL-3.0", about: "Аддон ReShade: исправленный HDR10 и scRGB для ядер семейства larp.", works: "LarpCity 2/2" },
    CommunityMod { group: "Графика и камера", name: "Controller Icons", repo: "thyaguster/gta-vi-controller-icons-mod", licence: "MIT", about: "Значки кнопок Xbox, PlayStation или Nintendo в подсказках.", works: "нет отчётов" },
    CommunityMod { group: "Графика и камера", name: "ViceCam", repo: "PEVsufferer/ViceCam", licence: "см. страницу", about: "Свободная камера, телепорт и замер FPS в отдельном окне поверх игры.", works: "LarpCity, MiniXS" },
    CommunityMod { group: "Прочее", name: "Meritline", repo: "iamdopamine/Meritline", licence: "своя лицензия", about: "Достижения как на консоли, с отслеживанием в реальном времени.", works: "LarpCity, vodka 2/2" },
    CommunityMod { group: "Прочее", name: "Custom Radio Station", repo: "kunaiss/GTA-6-Custom-Radio-Station", licence: "без лицензии", about: "Своя радиостанция с вашей музыкой в колесе радио (нужен VISE).", works: "нет отчётов" },
];

/// Opens a web page or a folder the way Windows' shell does.
fn shell_open(target: &str) {
    let _ = std::process::Command::new("explorer").arg(target).spawn();
}


/// Community mods fetched from their authors' latest GitHub release into the folder the core
/// loads mods from (`<runtime>\mods`, `larp::mods`): `.dll` and `.asi` files land there, the rest
/// of an archive in `mods\<name>\`. One download at a time per mod, on a thread.
mod fetch {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    pub(super) enum State {
        Busy,
        Done(String),
        Failed(String),
    }

    #[derive(Default, Clone)]
    pub(super) struct Fetches(Arc<Mutex<HashMap<&'static str, State>>>);

    pub(super) fn mods_dir() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XBOX-Inspector")
            .join("runtime")
            .join("mods")
    }

    impl Fetches {
        pub(super) fn state(&self, repo: &str) -> Option<State> {
            self.0.lock().ok()?.get(repo).cloned()
        }

        pub(super) fn start(&self, repo: &'static str, name: &'static str) {
            if let Ok(mut m) = self.0.lock() {
                if matches!(m.get(repo), Some(State::Busy)) {
                    return;
                }
                m.insert(repo, State::Busy);
            }
            let map = self.0.clone();
            std::thread::spawn(move || {
                let result = fetch(repo, name);
                if let Ok(mut m) = map.lock() {
                    m.insert(repo, match result {
                        Ok(what) => State::Done(what),
                        Err(why) => State::Failed(why),
                    });
                }
            });
        }
    }

    fn fetch(repo: &str, name: &str) -> Result<String, String> {
        use std::os::windows::process::CommandExt;
        let dir = mods_dir();
        let own = dir.join(name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>());
        std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
        let script = format!(
            r#"$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {{ $rs = @(Invoke-RestMethod -Uri 'https://api.github.com/repos/{repo}/releases?per_page=10' -Headers @{{ 'User-Agent' = 'XBOX-Inspector' }}) }} catch {{ Write-Output 'NOASSET'; exit 3 }}
$r = $null; $a = $null
foreach ($x in $rs) {{ $f = $x.assets | Where-Object {{ $_.name -match '\.(zip|dll|asi)$' -and $_.name -notmatch '(?i)sdk|source|src|symbol|pdb|linux|mac|debug' }} | Select-Object -First 1; if ($f) {{ $r = $x; $a = $f; break }} }}
if (-not $a) {{ Write-Output 'NOASSET'; exit 3 }}
$own = '{own}'
$mods = '{mods}'
$file = Join-Path $own $a.name
Invoke-WebRequest -Uri $a.browser_download_url -OutFile $file -UseBasicParsing -Headers @{{ 'User-Agent' = 'XBOX-Inspector' }}
if ($a.name -match '\.zip$') {{
  Expand-Archive -Path $file -DestinationPath $own -Force
  Remove-Item $file
  Get-ChildItem -Path $own -Recurse -Include *.dll,*.asi | Where-Object {{ $_.Directory.FullName -eq $own -or $_.Directory.Name -in @('mods','plugins','scripts') -or ($_.Directory.Parent.FullName -eq $own) }} | ForEach-Object {{ Copy-Item $_.FullName (Join-Path $mods $_.Name) -Force }}
}} else {{
  Copy-Item $file (Join-Path $mods $a.name) -Force
}}
Write-Output ('OK ' + $r.tag_name + ' ' + $a.name)"#,
            repo = repo,
            own = own.display(),
            mods = dir.display()
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if let Some(ok) = text.lines().find_map(|l| l.strip_prefix("OK ")) {
            return Ok(ok.to_owned());
        }
        if text.contains("NOASSET") {
            return Err(crate::ui_lang::tr("у автора нет готового файла для скачивания: откройте страницу автора").to_owned());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().find(|l| !l.trim().is_empty()).unwrap_or("PowerShell").chars().take(160).collect())
    }
}

fn trainer_scripts() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("gta6master").join("scripts")
}

fn mods_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("XBOX-Inspector").join("mods")
}

fn mod_dir(id: &str) -> PathBuf {
    mods_root().join(id)
}

impl Launcher {
    fn mods_page(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(crate::ui_lang::tr("Моды")).size(26.0).color(IVORY).strong());
        ui.label(RichText::new(crate::ui_lang::tr("«+» ставит мод, «−» убирает. Действует со следующего запуска игры.")).color(MUTED));
        ui.add_space(10.0);
        let running = self.launch.as_ref().is_some_and(|l| l.phase.running());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for m in MODS {
                let on = self.prefs.mods.iter().any(|id| id == m.id);
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 70.0).max(200.0));
                            ui.label(RichText::new(crate::ui_lang::tr(m.name)).size(17.0).color(IVORY).strong());
                            ui.label(RichText::new(crate::ui_lang::tr(m.about)).color(TEXT));
                            if let Some(n) = m.needs {
                                let name = MODS.iter().find(|x| x.id == n).map_or(n, |x| x.name);
                                ui.label(RichText::new(crate::ui_lang::trf("Нужен мод: {}", &[&crate::ui_lang::tr(name)])).color(MUTED));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (glyph, color) = if on { ("−", CORAL) } else { ("+", SAGE) };
                            let b = egui::Button::new(RichText::new(glyph).size(22.0).color(color)).min_size(vec2(44.0, 44.0));
                            if ui.add_enabled(!running, b).clicked() {
                                if on {
                                    self.remove_mod(m.id);
                                } else {
                                    self.install_mod(m);
                                }
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }
            ui.add_space(14.0);
            ui.label(RichText::new(crate::ui_lang::tr("Моды сообщества")).size(22.0).color(IVORY).strong());
            ui.label(RichText::new(crate::ui_lang::tr("Из каталога PortWatch. Это чужие проекты: XBOX-Inspector их не поставляет и не проверял. Каждый ставится по инструкции автора; файлы обычно кладут в папку модов. Моды могут запускать свой код вместе с игрой: ставьте только то, чему доверяете.")).color(MUTED));
            ui.horizontal(|ui| {
                if ui.button(crate::ui_lang::tr("Открыть папку модов")).clicked() {
                    let dir = fetch::mods_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    shell_open(&dir.to_string_lossy());
                }
                if ui.button(crate::ui_lang::tr("Весь каталог PortWatch")).clicked() {
                    shell_open("https://portwatch-vi.xyz/mods/");
                }
            });
            ui.add_space(8.0);
            let mut group = "";
            for c in COMMUNITY {
                if c.group != group {
                    group = c.group;
                    ui.add_space(6.0);
                    ui.label(RichText::new(crate::ui_lang::tr(group)).size(16.0).color(AMBER).strong());
                }
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 230.0).max(200.0));
                            ui.label(RichText::new(crate::ui_lang::tr(c.name)).size(16.0).color(IVORY).strong());
                            ui.label(RichText::new(crate::ui_lang::tr(c.about)).color(TEXT));
                            ui.label(RichText::new(crate::ui_lang::trf("Лицензия: {} · работает у игроков: {}", &[&crate::ui_lang::tr(c.licence), &crate::ui_lang::tr(c.works)])).color(MUTED).size(12.5));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.vertical(|ui| {
                                let state = self.fetches.state(c.repo);
                                let busy = matches!(state, Some(fetch::State::Busy));
                                let label = if busy { crate::ui_lang::tr("Скачиваю…") } else { crate::ui_lang::tr("Скачать и поставить") };
                                if ui.add_enabled(!busy && !running, egui::Button::new(RichText::new(label).color(SAGE))).clicked() {
                                    self.fetches.start(c.repo, c.name);
                                }
                                if ui.button(crate::ui_lang::tr("Страница автора")).clicked() {
                                    shell_open(&format!("https://github.com/{}", c.repo));
                                }
                                match state {
                                    Some(fetch::State::Done(what)) => {
                                        ui.label(RichText::new(crate::ui_lang::trf("Поставлен в папку модов: {}", &[&what])).size(12.0).color(SAGE));
                                    }
                                    Some(fetch::State::Failed(why)) => {
                                        ui.label(RichText::new(crate::ui_lang::trf("Не удалось скачать: {}", &[&why])).size(12.0).color(CORAL));
                                    }
                                    _ => {}
                                }
                            });
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    fn install_mod(&mut self, m: &ModDef) {
        if let Some(n) = m.needs {
            if !self.prefs.mods.iter().any(|id| id == n) {
                if let Some(dep) = MODS.iter().find(|x| x.id == n) {
                    self.install_mod(dep);
                }
            }
        }
        let dir = mod_dir(m.id);
        let scripts = trainer_scripts();
        let ok = std::fs::create_dir_all(&dir).is_ok()
            && m.files.iter().all(|(name, bytes)| std::fs::write(dir.join(name), bytes).is_ok())
            && (m.scripts.is_empty() || std::fs::create_dir_all(&scripts).is_ok())
            && m.scripts.iter().all(|(name, bytes)| std::fs::write(scripts.join(name), bytes).is_ok());
        if ok {
            self.prefs.mods.push(m.id.to_owned());
            self.prefs.save();
            self.note = Some((crate::ui_lang::trf("Мод «{}» поставлен", &[&crate::ui_lang::tr(m.name)]), Instant::now()));
        } else {
            self.note = Some((crate::ui_lang::trf("Не удалось поставить мод «{}»", &[&crate::ui_lang::tr(m.name)]), Instant::now()));
        }
    }

    fn remove_mod(&mut self, id: &str) {
        // The mods that need this one go with it.
        for m in MODS.iter().filter(|m| m.needs == Some(id)) {
            if self.prefs.mods.iter().any(|x| x == m.id) {
                self.remove_mod(m.id);
            }
        }
        if let Some(m) = MODS.iter().find(|m| m.id == id) {
            // Only the mod's own files, in its own folder.
            let dir = mod_dir(id);
            for (name, _) in m.files {
                let _ = std::fs::remove_file(dir.join(name));
            }
            for (name, _) in m.scripts {
                let _ = std::fs::remove_file(trainer_scripts().join(name));
            }
            let _ = std::fs::remove_dir(&dir);
        }
        self.prefs.mods.retain(|x| x != id);
        self.prefs.save();
        self.note = Some((crate::ui_lang::tr("Мод убран").to_owned(), Instant::now()));
    }
}

/// Programs running beside the game that take the memory or the card it needs: browsers, other
/// games, streaming and recording, chat overlays, torrents, editors, anything past
/// [`heavy::MOST_MB`] of memory. The launcher names them before a start and closes the ones the
/// player picks: first as the window's own close button does (the program can save and ask), then,
/// only on a second, explicit choice, outright. The system, this tool and the player's terminals and
/// editors of code are never listed.
mod heavy {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    /// Memory past which any program is named (working set, MB).
    pub(super) const MOST_MB: u64 = 300;
    /// Programs named whatever their memory (they take the card or the processor in bursts).
    const KNOWN: [&str; 30] = [
        "chrome", "msedge", "firefox", "opera", "opera_gx", "brave", "browser", "vivaldi", "discord", "obs64", "obs32",
        "robloxplayerbeta", "steamwebhelper", "epicgameslauncher", "spotify", "telegram", "qbittorrent", "utorrent",
        "bittorrent", "wallpaper64", "wallpaper32", "photoshop", "adobe premiere pro", "afterfx", "blender",
        "lm studio", "streamlabs", "medal", "overwolf", "battle.net",
    ];
    /// Never named: the system, this tool, the player's own working tools.
    const NEVER: [&str; 44] = [
        "inspector", "xbox-inspector", "explorer", "dwm", "csrss", "winlogon", "system", "idle", "registry",
        "memory compression", "smss", "wininit", "services", "lsass", "svchost", "sihost", "fontdrvhost", "ctfmon",
        "runtimebroker", "audiodg", "searchhost", "startmenuexperiencehost", "shellexperiencehost", "textinputhost",
        "applicationframehost", "systemsettings", "lockapp", "msmpeng", "nissrv", "securityhealthsystray", "taskmgr",
        "claude", "code", "windowsterminal", "openconsole", "powershell", "pwsh", "cmd", "conhost", "bash", "mintty",
        "nvcontainer", "nvidia overlay", "nvidia share",
    ];

    #[derive(Clone)]
    pub(super) struct Program {
        pub(super) name: String,
        pub(super) title: String,
        pub(super) mb: u64,
        pub(super) pids: Vec<u32>,
        pub(super) windowed: bool,
    }

    #[derive(Default)]
    struct Shared {
        list: Vec<Program>,
        not_closed: BTreeSet<String>,
    }

    pub(super) struct Watch {
        shared: Arc<Mutex<Shared>>,
        picked: BTreeSet<String>,
        open: bool,
    }

    impl Watch {
        /// Looks now and every 15 seconds, on a thread of its own.
        pub(super) fn start() -> Watch {
            let shared = Arc::new(Mutex::new(Shared::default()));
            let s = shared.clone();
            let _ = std::thread::Builder::new().name("heavy programs".into()).spawn(move || loop {
                let list = scan();
                if let Ok(mut g) = s.lock() {
                    g.list = list;
                }
                std::thread::sleep(std::time::Duration::from_secs(15));
            });
            Watch { shared, picked: BTreeSet::new(), open: false }
        }

        /// The warning and its list on the Home page; a line for the note when something was done.
        pub(super) fn panel(&mut self, ui: &mut egui::Ui) -> Option<String> {
            let (list, not_closed) = {
                let g = self.shared.lock().ok()?;
                (g.list.clone(), g.not_closed.clone())
            };
            if list.is_empty() {
                return None;
            }
            let total: u64 = list.iter().map(|p| p.mb).sum();
            let mut said = None;
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(AMBER));
                    ui.label(
                        RichText::new(crate::ui_lang::trf("Открыто программ, которые мешают игре: {} ({} ГБ памяти)", &[&list.len(), &format!("{:.1}", total as f64 / 1024.0)]))
                            .color(IVORY)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(if self.open { crate::ui_lang::tr("Скрыть") } else { crate::ui_lang::tr("Показать") }).clicked() {
                            self.open = !self.open;
                        }
                    });
                });
                ui.label(RichText::new(crate::ui_lang::tr("Они забирают видеопамять и процессор: FPS ниже, текстуры прогружаются дольше.")).size(13.0).color(MUTED));
                if !self.open {
                    return;
                }
                ui.add_space(6.0);
                for p in &list {
                    ui.horizontal(|ui| {
                        let mut on = self.picked.contains(&p.name);
                        if ui.checkbox(&mut on, "").changed() {
                            if on {
                                self.picked.insert(p.name.clone());
                            } else {
                                self.picked.remove(&p.name);
                            }
                        }
                        let title = if p.title.is_empty() { p.name.clone() } else { format!("{} — {}", p.name, p.title.chars().take(48).collect::<String>()) };
                        ui.label(RichText::new(title).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(crate::ui_lang::trf("{} МБ", &[&p.mb])).color(MUTED));
                            if not_closed.contains(&p.name) {
                                ui.label(RichText::new(crate::ui_lang::tr("не закрылась")).color(CORAL));
                            }
                        });
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let picked: Vec<Program> = list.iter().filter(|p| self.picked.contains(&p.name)).cloned().collect();
                    if ui.add_enabled(!picked.is_empty(), egui::Button::new(crate::ui_lang::trf("Закрыть выбранные ({})", &[&picked.len()]))).clicked() {
                        said = Some(self.close(picked, false));
                    }
                    if ui.button(crate::ui_lang::tr("Закрыть все")).clicked() {
                        said = Some(self.close(list.clone(), false));
                    }
                    let stuck: Vec<Program> = list.iter().filter(|p| not_closed.contains(&p.name)).cloned().collect();
                    if !stuck.is_empty() && ui.button(RichText::new(crate::ui_lang::trf("Закрыть принудительно ({})", &[&stuck.len()])).color(CORAL)).clicked() {
                        said = Some(self.close(stuck, true));
                    }
                });
                ui.label(
                    RichText::new(crate::ui_lang::tr("Сначала программа закрывается как по крестику окна и может сохранить работу. Принудительно — только по отдельной кнопке."))
                        .size(12.0)
                        .color(MUTED),
                );
            });
            ui.add_space(10.0);
            said
        }

        /// Closes `programs` on a thread of its own: their windows' close (as the button in their
        /// title bar), or outright with `force`. A program still there 6 seconds later is marked.
        fn close(&mut self, programs: Vec<Program>, force: bool) -> String {
            let n = programs.len();
            let shared = self.shared.clone();
            self.picked.clear();
            let _ = std::thread::Builder::new().name("close programs".into()).spawn(move || {
                let pids: Vec<String> = programs.iter().flat_map(|p| p.pids.iter().map(|x| x.to_string())).collect();
                let ids = pids.join(",");
                let script = if force {
                    format!("Stop-Process -Id {ids} -Force -ErrorAction SilentlyContinue")
                } else {
                    format!("Get-Process -Id {ids} -ErrorAction SilentlyContinue | ForEach-Object {{ if ($_.MainWindowHandle -ne 0) {{ [void]$_.CloseMainWindow() }} }}")
                };
                let _ = powershell(&script);
                std::thread::sleep(std::time::Duration::from_secs(6));
                let left = scan();
                if let Ok(mut g) = shared.lock() {
                    g.not_closed = programs.iter().filter(|p| left.iter().any(|l| l.name == p.name)).map(|p| p.name.clone()).collect();
                    g.list = left;
                }
            });
            if force { crate::ui_lang::trf("Закрываю принудительно: {}", &[&n]) } else { crate::ui_lang::trf("Закрываю программ: {}", &[&n]) }
        }
    }

    fn powershell(script: &str) -> Option<String> {
        use std::os::windows::process::CommandExt;
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .stdin(Stdio::null())
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The programs now, one row per program name (a browser's many processes together).
    fn scan() -> Vec<Program> {
        let script = "Get-Process | Select-Object Id,ProcessName,MainWindowTitle,@{n='W';e={[int]($_.MainWindowHandle -ne 0)}},@{n='MB';e={[int]($_.WorkingSet64/1MB)}} | ConvertTo-Json -Compress";
        let Some(text) = powershell(script) else { return Vec::new() };
        let Ok(serde_json::Value::Array(rows)) = serde_json::from_str::<serde_json::Value>(text.trim()) else { return Vec::new() };
        let own = std::process::id();
        let mut by: std::collections::BTreeMap<String, Program> = std::collections::BTreeMap::new();
        for r in rows {
            let name = r["ProcessName"].as_str().unwrap_or("").to_owned();
            let pid = r["Id"].as_u64().unwrap_or(0) as u32;
            let lower = name.to_ascii_lowercase();
            if pid == own || pid == 0 || NEVER.iter().any(|n| lower == *n || lower.starts_with(&format!("{n}."))) {
                continue;
            }
            let e = by.entry(lower.clone()).or_insert(Program { name: name.clone(), title: String::new(), mb: 0, pids: Vec::new(), windowed: false });
            e.mb += r["MB"].as_u64().unwrap_or(0);
            e.pids.push(pid);
            if r["W"].as_u64().unwrap_or(0) == 1 {
                e.windowed = true;
                if e.title.is_empty() {
                    e.title = r["MainWindowTitle"].as_str().unwrap_or("").to_owned();
                }
            }
        }
        let mut list: Vec<Program> = by
            .into_iter()
            .filter(|(lower, p)| p.mb >= MOST_MB || KNOWN.iter().any(|k| lower == k))
            .filter(|(_, p)| p.mb >= 40)
            .map(|(_, p)| p)
            .collect();
        list.sort_by(|a, b| b.mb.cmp(&a.mb));
        list
    }
}
