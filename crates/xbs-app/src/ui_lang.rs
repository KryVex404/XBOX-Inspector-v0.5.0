//! The launcher's languages: English (default), Russian, Kazakh, Chinese, German, French.
//! The launcher's text is written in Russian; [`tr`] looks each string up in [`ENTRIES`]
//! (English, Kazakh, Chinese, German, French) and [`trf`] fills `{}` in a translated template.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// The languages, in the order of the picker.
pub const LANGUAGES: [(&str, &str); 6] = [
    ("en", "English"),
    ("ru", "Русский"),
    ("kk", "Қазақша"),
    ("zh", "中文"),
    ("de", "Deutsch"),
    ("fr", "Français"),
];

static LANG: AtomicU8 = AtomicU8::new(0);

/// The language now (an index into [`LANGUAGES`]).
pub fn current() -> usize {
    LANG.load(Ordering::Relaxed) as usize
}

/// Picks a language by its code; an unknown code is English.
pub fn set(code: &str) {
    let i = LANGUAGES.iter().position(|(c, _)| *c == code).unwrap_or(0);
    LANG.store(i as u8, Ordering::Relaxed);
}

pub fn code() -> &'static str {
    LANGUAGES[current()].0
}

fn table() -> &'static HashMap<&'static str, &'static [&'static str; 5]> {
    static T: OnceLock<HashMap<&'static str, &'static [&'static str; 5]>> = OnceLock::new();
    T.get_or_init(|| ENTRIES.iter().map(|(k, v)| (*k, v)).collect())
}

/// The launcher's Russian text `s` in the language now; `s` itself where there is no entry.
pub fn tr(s: &str) -> &str {
    let lang = current();
    if lang == 1 {
        return s;
    }
    let slot = match lang {
        0 => 0,
        2 => 1,
        3 => 2,
        4 => 3,
        _ => 4,
    };
    match table().get(s) {
        Some(v) if !v[slot].is_empty() => v[slot],
        Some(v) => v[0],
        None => s,
    }
}

/// A template with `{}` places, translated, then filled in order.
pub fn trf(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let t = tr(template);
    let mut out = String::with_capacity(t.len() + 16);
    let mut rest = t;
    let mut next = args.iter();
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        if let Some(a) = next.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// Russian -> [English, Kazakh, Chinese, German, French].
const ENTRIES: &[(&str, [&str; 5])] = &[
    ("Подготовка", ["Preparing", "Дайындық", "准备中", "Vorbereitung", "Préparation"]),
    ("Движок на месте, проверка DLSS и драйвера", ["Core in place, checking DLSS and the driver", "Ядро орнында, DLSS пен драйвер тексерілуде", "核心就绪，正在检查 DLSS 和驱动", "Kern bereit, DLSS und Treiber werden geprüft", "Cœur en place, vérification de DLSS et du pilote"]),
    ("Запуск игры", ["Starting the game", "Ойын іске қосылуда", "正在启动游戏", "Spiel wird gestartet", "Lancement du jeu"]),
    ("Сборка шейдеров: осталось {}", ["Building shaders: {} left", "Шейдерлер жиналуда: {} қалды", "正在构建着色器：剩余 {}", "Shader werden erstellt: noch {}", "Compilation des shaders : {} restants"]),
    ("Игра запущена", ["Game running", "Ойын жүріп жатыр", "游戏运行中", "Spiel läuft", "Jeu en cours"]),
    ("Игра закрыта", ["Game closed", "Ойын жабылды", "游戏已关闭", "Spiel beendet", "Jeu fermé"]),
    ("Игра завершилась с кодом {}", ["The game ended with code {}", "Ойын {} кодымен аяқталды", "游戏以代码 {} 结束", "Das Spiel endete mit Code {}", "Le jeu s'est terminé avec le code {}"]),
    ("Запуск остановлен", ["Start stopped", "Іске қосу тоқтатылды", "启动已停止", "Start abgebrochen", "Lancement arrêté"]),
    ("нет данных из мира", ["no data from the world", "әлемнен дерек жоқ", "无游戏世界数据", "keine Daten aus der Welt", "aucune donnée du monde"]),
    ("Не удалось запустить: {}", ["Could not start: {}", "Іске қосу мүмкін болмады: {}", "无法启动：{}", "Start fehlgeschlagen: {}", "Impossible de lancer : {}"]),
    ("Сборка шейдеров", ["Building shaders", "Шейдерлер жиналуда", "正在构建着色器", "Shader werden erstellt", "Compilation des shaders"]),
    ("Главная", ["Home", "Басты бет", "主页", "Start", "Accueil"]),
    ("Настройки", ["Settings", "Баптаулар", "设置", "Einstellungen", "Paramètres"]),
    ("Моды", ["Mods", "Модтар", "模组", "Mods", "Mods"]),
    ("Документация", ["Documentation", "Құжаттама", "文档", "Dokumentation", "Documentation"]),
    ("GPL-3.0 · производная LarpCity, larp-amd, ReVictory, VIctory", ["GPL-3.0 · based on LarpCity, larp-amd, ReVictory, VIctory", "GPL-3.0 · LarpCity, larp-amd, ReVictory, VIctory негізінде", "GPL-3.0 · 基于 LarpCity、larp-amd、ReVictory、VIctory", "GPL-3.0 · basiert auf LarpCity, larp-amd, ReVictory, VIctory", "GPL-3.0 · basé sur LarpCity, larp-amd, ReVictory, VIctory"]),
    ("Настройки в один клик", ["One-click settings", "Бір басумен баптау", "一键设置", "Einstellungen mit einem Klick", "Réglages en un clic"]),
    ("По умолчанию стоит стандарт PortWatch Lab для тестеров: вывод 4K, рендер 2560x1440, без генерации кадров. «Лучшие для моего ПК» подбирают разрешение под ваш монитор, апскейлер и его режим под видеокарту.", ["By default the PortWatch Lab tester standard is set: 4K output, 2560x1440 render, no frame generation. \"Best for my PC\" picks the size for your monitor, and the upscaler and its mode for your graphics card.", "Әдепкі бойынша тестерлерге арналған PortWatch Lab стандарты: 4K шығыс, 2560x1440 рендер, кадр генерациясыз. «Менің ПК үшін ең жақсы» мониторға ажыратымдылықты, бейнекартаға апскейлер мен оның режимін таңдайды.", "默认使用 PortWatch Lab 测试标准：4K 输出、2560x1440 渲染、无帧生成。“为我的电脑优化”会按显示器选择分辨率，按显卡选择超分辨率方案及其模式。", "Standardmäßig gilt der PortWatch-Lab-Standard für Tester: 4K-Ausgabe, 2560x1440 Rendering, keine Frame-Generierung. „Optimal für meinen PC“ wählt die Auflösung für deinen Monitor sowie Upscaler und Modus für deine Grafikkarte.", "Par défaut, le standard PortWatch Lab des testeurs : sortie 4K, rendu 2560x1440, sans génération d'images. « Optimal pour mon PC » choisit la définition selon votre écran, l'upscaler et son mode selon votre carte graphique."]),
    ("Лучшие для моего ПК", ["Best for my PC", "Менің ПК үшін ең жақсы", "为我的电脑优化", "Optimal für meinen PC", "Optimal pour mon PC"]),
    ("Лучшие настройки для {}: {}", ["Best settings for {}: {}", "{} үшін ең жақсы баптаулар: {}", "{} 的最佳设置：{}", "Beste Einstellungen für {}: {}", "Meilleurs réglages pour {} : {}"]),
    ("Стандарт для тестеров PortWatch", ["PortWatch tester standard", "PortWatch тестерлер стандарты", "PortWatch 测试标准", "PortWatch-Tester-Standard", "Standard testeurs PortWatch"]),
    ("Стандарт PortWatch Lab: вывод 3840x2160, рендер 2560x1440 (апскейлер игры 67 %), без генерации кадров", ["PortWatch Lab standard: 3840x2160 output, 2560x1440 render (the game's upscaler at 67 %), no frame generation", "PortWatch Lab стандарты: 3840x2160 шығыс, 2560x1440 рендер (ойын апскейлері 67 %), кадр генерациясыз", "PortWatch Lab 标准：3840x2160 输出，2560x1440 渲染（游戏自带超分 67%），无帧生成", "PortWatch-Lab-Standard: 3840x2160 Ausgabe, 2560x1440 Rendering (Upscaler des Spiels 67 %), keine Frame-Generierung", "Standard PortWatch Lab : sortie 3840x2160, rendu 2560x1440 (upscaler du jeu à 67 %), sans génération d'images"]),
    ("Xbox Series-сборка на ПК через ядро XBOX-Inspector", ["The Xbox Series build on PC through the XBOX-Inspector core", "Xbox Series нұсқасы ДК-да XBOX-Inspector ядросы арқылы", "通过 XBOX-Inspector 核心在 PC 上运行 Xbox Series 版", "Die Xbox-Series-Version auf dem PC mit dem XBOX-Inspector-Kern", "La version Xbox Series sur PC via le cœur XBOX-Inspector"]),
    ("Остановить", ["Stop", "Тоқтату", "停止", "Stoppen", "Arrêter"]),
    ("Играть", ["Play", "Ойнау", "开始游戏", "Spielen", "Jouer"]),
    ("Скрыть логи", ["Hide logs", "Журналды жасыру", "隐藏日志", "Logs ausblenden", "Masquer les journaux"]),
    ("Логи", ["Logs", "Журнал", "日志", "Logs", "Journaux"]),
    ("кадров/с отрисовано игрой", ["frames/s rendered by the game", "кадр/с ойын салған", "帧/秒（游戏渲染）", "Bilder/s vom Spiel gerendert", "images/s rendues par le jeu"]),
    ("на экране с генерацией кадров", ["on screen with frame generation", "кадр генерациясымен экранда", "帧/秒（含帧生成，屏幕显示）", "auf dem Bildschirm mit Frame-Generierung", "à l'écran avec génération d'images"]),
    ("Первый запуск новой сборки собирает шейдеры один раз; окно можно свернуть или открыть другой раздел.", ["The first start of a new version builds the shaders once; you can minimise this window or open another page.", "Жаңа нұсқаның алғашқы іске қосылуы шейдерлерді бір рет жинайды; терезені жиыруға немесе басқа бөлімді ашуға болады.", "新版本首次启动会构建一次着色器；可以最小化窗口或打开其他页面。", "Der erste Start einer neuen Version erstellt die Shader einmalig; du kannst das Fenster minimieren oder eine andere Seite öffnen.", "Le premier lancement d'une nouvelle version compile les shaders une fois ; vous pouvez réduire la fenêtre ou ouvrir une autre page."]),
    ("Ядро", ["Core", "Ядро", "核心", "Kern", "Cœur"]),
    ("собрано из модулей LarpCity, larp-amd, ReVictory и VIctory и наших плагинов SLOP-Injector", ["built from LarpCity, larp-amd, ReVictory and VIctory modules and our SLOP-Injector plugins", "LarpCity, larp-amd, ReVictory және VIctory модульдерінен және біздің SLOP-Injector плагиндерінен жиналған", "由 LarpCity、larp-amd、ReVictory、VIctory 模块及我们的 SLOP-Injector 插件构成", "aus LarpCity-, larp-amd-, ReVictory- und VIctory-Modulen und unseren SLOP-Injector-Plugins", "construit à partir de LarpCity, larp-amd, ReVictory, VIctory et de nos extensions SLOP-Injector"]),
    ("вывод {}, встроенный апскейлер игры (рендер 2/3)", ["{} output, the game's own upscaler (2/3 render)", "{} шығыс, ойынның өз апскейлері (рендер 2/3)", "{} 输出，游戏自带超分（2/3 渲染）", "{} Ausgabe, Upscaler des Spiels (2/3 Rendering)", "sortie {}, upscaler du jeu (rendu 2/3)"]),
    ("вывод {}, {} {}", ["{} output, {} {}", "{} шығыс, {} {}", "{} 输出，{} {}", "{} Ausgabe, {} {}", "sortie {}, {} {}"]),
    ("Картинка", ["Picture", "Сурет", "画面", "Bild", "Image"]),
    ("Кадры", ["Frames", "Кадрлар", "帧", "Bilder", "Images"]),
    ("без генерации кадров", ["no frame generation", "кадр генерациясыз", "无帧生成", "ohne Frame-Generierung", "sans génération d'images"]),
    ("каждый показанный кадр отрисован игрой; ограничения 60 к/с нет", ["every frame shown is rendered by the game; no 60 FPS cap", "әр көрсетілген кадрды ойын салған; 60 к/с шегі жоқ", "每一帧均由游戏渲染；无 60 帧上限", "jedes gezeigte Bild rendert das Spiel; keine 60-FPS-Grenze", "chaque image affichée est rendue par le jeu ; pas de limite à 60 i/s"]),
    ("генерация кадров {}", ["frame generation {}", "кадр генерациясы {}", "帧生成 {}", "Frame-Generierung {}", "génération d'images {}"]),
    ("счётчик FPS выше, отклик как у настоящих кадров; нужен апскейлер", ["the FPS counter is higher, response as with the real frames; needs an upscaler", "FPS санағышы жоғары, жауап нақты кадрлардағыдай; апскейлер керек", "帧数更高，响应与真实帧相同；需要超分辨率", "höherer FPS-Zähler, Reaktion wie bei echten Bildern; braucht einen Upscaler", "compteur d'images plus élevé, réactivité des images réelles ; nécessite un upscaler"]),
    ("Во время игры: F1 — настройки, F2 — малая панель FPS, F3 — панель замеров, F4 — вид от первого лица.", ["In the game: F1 settings, F2 small FPS panel, F3 measurement panel, F4 first-person view.", "Ойын кезінде: F1 — баптаулар, F2 — шағын FPS панелі, F3 — өлшеу панелі, F4 — бірінші жақтан көрініс.", "游戏中：F1 设置，F2 小型帧数面板，F3 测量面板，F4 第一人称视角。", "Im Spiel: F1 Einstellungen, F2 kleine FPS-Anzeige, F3 Messpanel, F4 Ego-Perspektive.", "En jeu : F1 réglages, F2 petit panneau FPS, F3 panneau de mesures, F4 vue à la première personne."]),
    ("ЭТОТ ЗАПУСК", ["THIS RUN", "ОСЫ ІСКЕ ҚОСУ", "本次运行", "DIESER START", "CE LANCEMENT"]),
    ("В игре", ["In the game", "Ойында", "游戏中", "Im Spiel", "En jeu"]),
    ("Средний FPS", ["Average FPS", "Орташа FPS", "平均帧数", "Durchschnittliche FPS", "FPS moyens"]),
    ("Мин / макс", ["Min / max", "Мин / макс", "最低 / 最高", "Min / Max", "Min / max"]),
    ("Сейчас", ["Now", "Қазір", "当前", "Jetzt", "Maintenant"]),
    ("Вывод ядра", ["Core output", "Ядро шығысы", "核心输出", "Kernausgabe", "Sortie du cœur"]),
    ("ПРОШЛЫЕ ЗАПУСКИ", ["PAST RUNS", "ӨТКЕН ІСКЕ ҚОСУЛАР", "历史运行", "FRÜHERE STARTS", "LANCEMENTS PRÉCÉDENTS"]),
    ("Обновить", ["Refresh", "Жаңарту", "刷新", "Aktualisieren", "Actualiser"]),
    ("Запусков пока нет.", ["No runs yet.", "Әзірге іске қосулар жоқ.", "暂无运行记录。", "Noch keine Starts.", "Aucun lancement pour l'instant."]),
    ("Когда", ["When", "Қашан", "时间", "Wann", "Quand"]),
    ("Длилось", ["Lasted", "Ұзақтығы", "时长", "Dauer", "Durée"]),
    ("Мин", ["Min", "Мин", "最低", "Min", "Min"]),
    ("Макс", ["Max", "Макс", "最高", "Max", "Max"]),
    ("Замеров", ["Samples", "Өлшемдер", "采样数", "Messungen", "Mesures"]),
    ("FPS в мире", ["FPS in the world", "Әлемдегі FPS", "世界中帧数", "FPS in der Welt", "FPS dans le monde"]),
    ("{} мин", ["{} min", "{} мин", "{} 分钟", "{} Min", "{} min"]),
    ("мир не достигнут", ["world not reached", "әлемге жетпеді", "未进入游戏世界", "Welt nicht erreicht", "monde non atteint"]),
    ("Игра идёт. Окно лаунчера можно закрыть: игра останется.", ["The game is running. You can close the launcher window: the game stays.", "Ойын жүріп жатыр. Лаунчер терезесін жабуға болады: ойын қалады.", "游戏运行中。可以关闭启动器窗口，游戏不会关闭。", "Das Spiel läuft. Du kannst das Launcher-Fenster schließen: das Spiel bleibt.", "Le jeu tourne. Vous pouvez fermer le lanceur : le jeu continue."]),
    ("Запуск идёт. Если закрыть окно, запуск остановится.", ["Starting. Closing the window stops the start.", "Іске қосылуда. Терезені жапсаңыз, іске қосу тоқтайды.", "正在启动。关闭窗口将停止启动。", "Start läuft. Schließen des Fensters bricht ihn ab.", "Lancement en cours. Fermer la fenêtre l'arrête."]),
    ("Первый запуск: движок распакуется, шейдеры соберутся один раз.", ["First start: the core unpacks and the shaders are built once.", "Алғашқы іске қосу: ядро ашылады, шейдерлер бір рет жиналады.", "首次启动：将解包核心并构建一次着色器。", "Erster Start: der Kern wird entpackt und die Shader einmalig erstellt.", "Premier lancement : le cœur se décompresse et les shaders sont compilés une fois."]),
    ("Всё готово к запуску.", ["Ready to play.", "Барлығы іске қосуға дайын.", "一切就绪。", "Bereit zum Spielen.", "Prêt à jouer."]),
    ("Те же настройки, что в F1 во время игры: один и тот же файл. Сохраняются сразу; часть действует со следующего запуска.", ["The same settings as F1 in the game, in the same file. Saved at once; some take effect from the next start.", "Ойындағы F1 баптауларымен бірдей, бір файл. Бірден сақталады; кейбірі келесі іске қосудан бастап әрекет етеді.", "与游戏内 F1 设置相同，同一文件。立即保存；部分设置下次启动生效。", "Dieselben Einstellungen wie F1 im Spiel, dieselbe Datei. Sofort gespeichert; manche wirken ab dem nächsten Start.", "Les mêmes réglages que F1 en jeu, dans le même fichier. Enregistrés aussitôt ; certains s'appliquent au prochain lancement."]),
    ("Панель замеров при старте", ["Measurement panel at start", "Іске қосқанда өлшеу панелі", "启动时显示测量面板", "Messpanel beim Start", "Panneau de mesures au lancement"]),
    ("Панель F3 открыта сразу после запуска.", ["The F3 panel opens right after the start.", "F3 панелі іске қосылғаннан кейін бірден ашылады.", "启动后立即打开 F3 面板。", "Das F3-Panel ist direkt nach dem Start offen.", "Le panneau F3 s'ouvre dès le lancement."]),
    ("Консоль", ["Console", "Консоль", "主机", "Konsole", "Console"]),
    ("Какой консолью видит себя игра (её профиль настроек и памяти). Со следующего запуска.", ["Which console the game sees itself as (its settings and memory profile). From the next start.", "Ойын өзін қай консоль деп санайды (баптау және жад профилі). Келесі іске қосудан.", "游戏认为自己运行在哪种主机上（设置和内存配置）。下次启动生效。", "Als welche Konsole sich das Spiel sieht (Einstellungs- und Speicherprofil). Ab dem nächsten Start.", "La console que le jeu croit être (profil de réglages et de mémoire). Au prochain lancement."]),
    ("Полный экран", ["Full screen", "Толық экран", "全屏", "Vollbild", "Plein écran"]),
    ("В окне", ["Windowed", "Терезеде", "窗口", "Fenster", "Fenêtré"]),
    ("Окно игры", ["Game window", "Ойын терезесі", "游戏窗口", "Spielfenster", "Fenêtre du jeu"]),
    ("Полный экран без рамки или обычное окно.", ["Borderless full screen or a normal window.", "Жиексіз толық экран немесе қалыпты терезе.", "无边框全屏或普通窗口。", "Randloses Vollbild oder normales Fenster.", "Plein écran sans bordure ou fenêtre normale."]),
    ("Файл настроек игры появится после первого запуска.", ["The game's settings file appears after the first start.", "Ойын баптаулар файлы алғашқы іске қосудан кейін пайда болады.", "游戏设置文件将在首次启动后出现。", "Die Einstellungsdatei erscheint nach dem ersten Start.", "Le fichier de réglages apparaît après le premier lancement."]),
    ("Картинка и кадры", ["Picture and frames", "Сурет және кадрлар", "画面与帧", "Bild und Bilder", "Image et images"]),
    ("Непроверенные настройки игры", ["The game's untested settings", "Ойынның тексерілмеген баптаулары", "游戏未测试的设置", "Ungetestete Spieleinstellungen", "Réglages du jeu non testés"]),
    ("Управление", ["Controls", "Басқару", "操作", "Steuerung", "Commandes"]),
    ("по умолчанию", ["default", "әдепкі", "默认", "Standard", "par défaut"]),
    ("выкл.", ["off", "өшірулі", "关", "aus", "désactivé"]),
    ("вкл.", ["on", "қосулы", "开", "an", "activé"]),
    ("родное (1:1)", ["native (1:1)", "өз (1:1)", "原生 (1:1)", "nativ (1:1)", "natif (1:1)"]),
    ("ультра-качество", ["ultra quality", "ультра сапа", "超高画质", "Ultra-Qualität", "ultra qualité"]),
    ("качество", ["quality", "сапа", "画质", "Qualität", "qualité"]),
    ("баланс", ["balanced", "теңгерім", "平衡", "ausgewogen", "équilibré"]),
    ("производительность", ["performance", "өнімділік", "性能", "Leistung", "performance"]),
    ("ультра-производительность", ["ultra performance", "ультра өнімділік", "超高性能", "Ultra-Leistung", "ultra performance"]),
    ("полное", ["full", "толық", "完整", "voll", "complet"]),
    ("на уровень ниже", ["1 level down", "бір деңгей төмен", "降低 1 级", "1 Stufe niedriger", "1 niveau en dessous"]),
    ("на два уровня ниже", ["2 levels down", "екі деңгей төмен", "降低 2 级", "2 Stufen niedriger", "2 niveaux en dessous"]),
    ("низкое", ["low", "төмен", "低", "niedrig", "bas"]),
    ("среднее", ["medium", "орташа", "中", "mittel", "moyen"]),
    ("высокое", ["high", "жоғары", "高", "hoch", "élevé"]),
    ("ультра", ["ultra", "ультра", "极高", "ultra", "ultra"]),
    ("Язык", ["Language", "Тіл", "语言", "Sprache", "Langue"]),
    ("Язык меню F1, панели замеров и подсказок.", ["Language of the F1 menu, the measurement panel and hints.", "F1 мәзірінің, өлшеу панелінің және кеңестердің тілі.", "F1 菜单、测量面板和提示的语言。", "Sprache des F1-Menüs, des Messpanels und der Hinweise.", "Langue du menu F1, du panneau de mesures et des astuces."]),
    ("Разрешение вывода", ["Output resolution", "Шығыс ажыратымдылығы", "输出分辨率", "Ausgabeauflösung", "Définition de sortie"]),
    ("Размер окна и кадра игры. Со следующего запуска.", ["Size of the game's window and frame. From the next start.", "Ойын терезесі мен кадрының өлшемі. Келесі іске қосудан.", "游戏窗口和画面尺寸。下次启动生效。", "Größe von Fenster und Bild. Ab dem nächsten Start.", "Taille de la fenêtre et de l'image. Au prochain lancement."]),
    ("Ограничение кадров", ["Frame cap", "Кадр шегі", "帧数上限", "Bildratenbegrenzung", "Limite d'images"]),
    ("XBOX-Inspector снимает ограничение при запуске (до 1000 к/с).", ["XBOX-Inspector lifts the cap at start (up to 1000 FPS).", "XBOX-Inspector іске қосқанда шекті алып тастайды (1000 к/с дейін).", "XBOX-Inspector 启动时解除上限（最高 1000 帧）。", "XBOX-Inspector hebt die Begrenzung beim Start auf (bis 1000 FPS).", "XBOX-Inspector lève la limite au lancement (jusqu'à 1000 i/s)."]),
    ("Апскейлер", ["Upscaler", "Апскейлер", "超分辨率", "Upscaler", "Upscaler"]),
    ("DLSS, FSR, DittoSR или собственный апскейлер игры (off: рендер 2/3 вывода).", ["DLSS, FSR, DittoSR or the game's own upscaler (off: 2/3 render of the output).", "DLSS, FSR, DittoSR немесе ойынның өз апскейлері (off: шығыстың 2/3 рендері).", "DLSS、FSR、DittoSR 或游戏自带超分（off：输出的 2/3 渲染）。", "DLSS, FSR, DittoSR oder der Upscaler des Spiels (off: 2/3 der Ausgabe).", "DLSS, FSR, DittoSR ou l'upscaler du jeu (off : rendu aux 2/3 de la sortie)."]),
    ("Режим апскейлера", ["Upscaler mode", "Апскейлер режимі", "超分辨率模式", "Upscaler-Modus", "Mode de l'upscaler"]),
    ("Размер рендера как часть вывода: качество 0.667, баланс 0.58, производительность 0.5.", ["Render size as a part of the output: quality 0.667, balanced 0.58, performance 0.5.", "Рендер өлшемі шығыстың бөлігі ретінде: сапа 0.667, теңгерім 0.58, өнімділік 0.5.", "渲染尺寸占输出的比例：画质 0.667，平衡 0.58，性能 0.5。", "Renderauflösung als Anteil der Ausgabe: Qualität 0.667, ausgewogen 0.58, Leistung 0.5.", "Taille du rendu par rapport à la sortie : qualité 0.667, équilibré 0.58, performance 0.5."]),
    ("Резкость апскейлера", ["Upscaler sharpening", "Апскейлер айқындығы", "超分锐化", "Upscaler-Schärfe", "Netteté de l'upscaler"]),
    ("Резкость после апскейлера.", ["Sharpening after the upscaler.", "Апскейлерден кейінгі айқындық.", "超分后的锐化。", "Schärfe nach dem Upscaler.", "Netteté après l'upscaler."]),
    ("Экспозиция (EV)", ["Exposure (EV)", "Экспозиция (EV)", "曝光 (EV)", "Belichtung (EV)", "Exposition (EV)"]),
    ("Яркость готовой картинки, сразу.", ["Brightness of the finished picture, at once.", "Дайын суреттің жарықтығы, бірден.", "最终画面亮度，立即生效。", "Helligkeit des fertigen Bildes, sofort.", "Luminosité de l'image finale, immédiatement."]),
    ("Генерация кадров", ["Frame generation", "Кадр генерациясы", "帧生成", "Frame-Generierung", "Génération d'images"]),
    ("Дорисованные кадры между кадрами игры. XBOX-Inspector не включает её сам.", ["Frames made between the game's frames. XBOX-Inspector never turns it on by itself.", "Ойын кадрлары арасында салынған кадрлар. XBOX-Inspector оны өзі қоспайды.", "在游戏帧之间生成的帧。XBOX-Inspector 不会自动开启。", "Zwischen den Spielbildern erzeugte Bilder. XBOX-Inspector schaltet sie nie selbst ein.", "Images créées entre celles du jeu. XBOX-Inspector ne l'active jamais lui-même."]),
    ("Генератор кадров", ["Frame generator", "Кадр генераторы", "帧生成器", "Frame-Generator", "Générateur d'images"]),
    ("Чем дорисовываются кадры, если генерация включена.", ["What makes the frames when frame generation is on.", "Генерация қосулы болса, кадрларды не салады.", "开启帧生成时使用的生成方式。", "Womit die Bilder erzeugt werden, wenn die Generierung an ist.", "Ce qui crée les images quand la génération est activée."]),
    ("Меньше задержка ввода на картах NVIDIA.", ["Lower input latency on NVIDIA cards.", "NVIDIA карталарында енгізу кідірісі аз.", "降低 NVIDIA 显卡的输入延迟。", "Geringere Eingabeverzögerung auf NVIDIA-Karten.", "Moins de latence sur les cartes NVIDIA."]),
    ("Детализация текстур", ["Texture detail", "Текстура детальдығы", "纹理细节", "Texturdetails", "Détail des textures"]),
    ("Подгружаемые текстуры на уровень-два грубее: меньше видеопамяти.", ["Streamed textures one or two levels coarser: less video memory.", "Жүктелетін текстуралар бір-екі деңгей дөрекі: бейнежад аз.", "流式纹理降低一到两级：占用更少显存。", "Gestreamte Texturen ein bis zwei Stufen gröber: weniger Videospeicher.", "Textures chargées un ou deux niveaux plus grossières : moins de mémoire vidéo."]),
    ("Вид от первого лица", ["First-person view", "Бірінші жақтан көрініс", "第一人称视角", "Ego-Perspektive", "Vue à la première personne"]),
    ("Камера из глаз персонажа (F4).", ["The camera from the character's eyes (F4).", "Кейіпкер көзінен камера (F4).", "角色眼睛视角的镜头 (F4)。", "Kamera aus den Augen der Figur (F4).", "Caméra depuis les yeux du personnage (F4)."]),
    ("Масштаб рендера игры", ["The game's render scale", "Ойын рендерінің масштабы", "游戏渲染比例", "Renderskalierung des Spiels", "Échelle de rendu du jeu"]),
    ("Собственный размер рендера игры как часть вывода.", ["The game's own render size as a part of the output.", "Ойынның өз рендер өлшемі шығыстың бөлігі ретінде.", "游戏自身渲染尺寸占输出的比例。", "Eigene Renderauflösung des Spiels als Anteil der Ausgabe.", "Taille de rendu propre au jeu par rapport à la sortie."]),
    ("Временное сглаживание", ["Temporal anti-aliasing", "Уақытша тегістеу", "时间抗锯齿", "Temporales Anti-Aliasing", "Anticrénelage temporel"]),
    ("TAA игры: 0 выключает.", ["The game's TAA: 0 turns it off.", "Ойынның TAA: 0 өшіреді.", "游戏的 TAA：0 为关闭。", "TAA des Spiels: 0 schaltet es ab.", "TAA du jeu : 0 le désactive."]),
    ("Размытие в движении", ["Motion blur", "Қозғалыстағы бұлыңғырлық", "动态模糊", "Bewegungsunschärfe", "Flou de mouvement"]),
    ("Предел размытия", ["Blur limit", "Бұлыңғырлық шегі", "模糊上限", "Unschärfegrenze", "Limite du flou"]),
    ("Сила размытия", ["Blur strength", "Бұлыңғырлық күші", "模糊强度", "Unschärfestärke", "Intensité du flou"]),
    ("Гамма", ["Gamma", "Гамма", "伽马", "Gamma", "Gamma"]),
    ("Гамма картинки (15 = 2.4 у игры по умолчанию).", ["The picture's gamma (15 = 2.4, the game's default).", "Сурет гаммасы (15 = 2.4, ойынның әдепкісі).", "画面伽马（15 = 2.4，游戏默认）。", "Gamma des Bildes (15 = 2.4, Standard des Spiels).", "Gamma de l'image (15 = 2.4, valeur par défaut du jeu)."]),
    ("Интервал синхронизации", ["Sync interval", "Синхрондау аралығы", "同步间隔", "Synchronisationsintervall", "Intervalle de synchronisation"]),
    ("Обновлений экрана на кадр, только без ограничения кадров.", ["Screen refreshes per frame, only without a frame cap.", "Бір кадрға экран жаңартулары, тек кадр шегісіз.", "每帧的屏幕刷新次数，仅在无帧数上限时有效。", "Bildschirmaktualisierungen pro Bild, nur ohne Bildratenbegrenzung.", "Rafraîchissements d'écran par image, seulement sans limite d'images."]),
    ("Положение HUD", ["HUD placement", "HUD орны", "HUD 位置", "HUD-Position", "Position du HUD"]),
    ("Радар на сверхшироких мониторах.", ["The radar on ultrawide monitors.", "Ультракең мониторлардағы радар.", "超宽屏上的雷达。", "Das Radar auf Ultrawide-Monitoren.", "Le radar sur les écrans ultra-larges."]),
    ("Размер HUD", ["HUD size", "HUD өлшемі", "HUD 大小", "HUD-Größe", "Taille du HUD"]),
    ("Размер радара.", ["Radar size.", "Радар өлшемі.", "雷达大小。", "Radargröße.", "Taille du radar."]),
    ("Видеопамять, видимая процессору (Resizable BAR). Со следующего запуска.", ["Video memory visible to the processor (Resizable BAR). From the next start.", "Процессорға көрінетін бейнежад (Resizable BAR). Келесі іске қосудан.", "处理器可见的显存（Resizable BAR）。下次启动生效。", "Für den Prozessor sichtbarer Videospeicher (Resizable BAR). Ab dem nächsten Start.", "Mémoire vidéo visible par le processeur (Resizable BAR). Au prochain lancement."]),
    ("Реализм (XBOX-Inspector)", ["Realism (XBOX-Inspector)", "Реализм (XBOX-Inspector)", "真实感 (XBOX-Inspector)", "Realismus (XBOX-Inspector)", "Réalisme (XBOX-Inspector)"]),
    ("Наш проход реализма поверх кадра.", ["Our realism pass over the frame.", "Кадр үстіндегі біздің реализм өтуіміз.", "我们叠加在画面上的真实感处理。", "Unser Realismus-Durchgang über dem Bild.", "Notre passe de réalisme sur l'image."]),
    ("Качество структур трассировки", ["Ray-tracing structure quality", "Сәуле трассировкасы құрылымдарының сапасы", "光追结构质量", "Qualität der Raytracing-Strukturen", "Qualité des structures de lancer de rayons"]),
    ("Лёгкие структуры трассировки лучей экономят видеопамять.", ["Lighter ray-tracing structures save video memory.", "Жеңіл сәуле трассировкасы құрылымдары бейнежадты үнемдейді.", "更轻的光追结构可节省显存。", "Leichtere Raytracing-Strukturen sparen Videospeicher.", "Des structures plus légères économisent la mémoire vidéo."]),
    ("Трейнер GTAVI Master", ["GTAVI Master trainer", "GTAVI Master трейнері", "GTAVI Master 修改器", "GTAVI-Master-Trainer", "Trainer GTAVI Master"]),
    ("Внутриигровые моды в одном меню: Insert или Home в игре. Полёт сквозь стены, чит-коды, бессмертие, деньги, патроны, телепорт, машины, погода и время, фоторежим, хаос, гонки, клоны и другие вкладки. Основа: github.com/dliedke/gta6master-vodka (MIT), собран без автообновления.", ["In-game mods in one menu: Insert or Home in the game. Flying through walls, cheats, god mode, money, ammo, teleport, cars, weather and time, photo mode, chaos, races, clones and more tabs. Based on github.com/dliedke/gta6master-vodka (MIT), built without the auto-updater.", "Бір мәзірдегі ойын модтары: ойында Insert немесе Home. Қабырғадан ұшу, чит-кодтар, өлмеушілік, ақша, оқ-дәрі, телепорт, көліктер, ауа райы мен уақыт, фоторежим, хаос, жарыстар, клондар және басқа қойындылар. Негізі: github.com/dliedke/gta6master-vodka (MIT), автожаңартусыз жиналған.", "游戏内模组集于一个菜单：游戏中按 Insert 或 Home。穿墙飞行、作弊码、无敌、金钱、弹药、传送、载具、天气和时间、拍照模式、混乱、竞速、克隆等。基于 github.com/dliedke/gta6master-vodka（MIT），已去除自动更新。", "Spielinterne Mods in einem Menü: Insert oder Home im Spiel. Fliegen durch Wände, Cheats, Unsterblichkeit, Geld, Munition, Teleport, Autos, Wetter und Zeit, Fotomodus, Chaos, Rennen, Klone und mehr. Basiert auf github.com/dliedke/gta6master-vodka (MIT), ohne Auto-Update gebaut.", "Mods en jeu dans un seul menu : Insert ou Home en jeu. Vol à travers les murs, codes de triche, invincibilité, argent, munitions, téléportation, voitures, météo et heure, mode photo, chaos, courses, clones et autres onglets. Basé sur github.com/dliedke/gta6master-vodka (MIT), sans mise à jour automatique."]),
    ("Мультиплеер", ["Multiplayer", "Көп ойыншы", "多人游戏", "Mehrspieler", "Multijoueur"]),
    ("Мультиплеер-платформа: свой выделенный сервер, Lua-ресурсы и клиент, игровые режимы пишутся скриптами.", ["A multiplayer platform: your own dedicated server, Lua resources and a client; game modes are written as scripts.", "Көп ойыншы платформасы: жеке арнайы сервер, Lua ресурстары және клиент; ойын режимдері скриптпен жазылады.", "多人平台：自建专用服务器、Lua 资源和客户端，游戏模式用脚本编写。", "Eine Mehrspieler-Plattform: eigener Server, Lua-Ressourcen und Client; Spielmodi als Skripte.", "Une plateforme multijoueur : votre serveur dédié, des ressources Lua et un client ; les modes de jeu s'écrivent en scripts."]),
    ("Мультиплеер в духе FiveM и alt:V: выделенный сервер с игроками и Lua-скрипты.", ["Multiplayer in the spirit of FiveM and alt:V: a dedicated server with players and Lua scripts.", "FiveM және alt:V рухындағы көп ойыншы: ойыншылары бар арнайы сервер және Lua скрипттері.", "类似 FiveM 和 alt:V 的多人模式：专用服务器和 Lua 脚本。", "Mehrspieler im Stil von FiveM und alt:V: dedizierter Server mit Spielern und Lua-Skripten.", "Multijoueur dans l'esprit de FiveM et alt:V : serveur dédié et scripts Lua."]),
    ("Мультиплеер со своим лаунчером и списком серверов.", ["Multiplayer with its own launcher and server list.", "Өз лаунчері мен серверлер тізімі бар көп ойыншы.", "带独立启动器和服务器列表的多人模式。", "Mehrspieler mit eigenem Launcher und Serverliste.", "Multijoueur avec son lanceur et sa liste de serveurs."]),
    ("Меню-трейнер и экспериментальный кооператив в свободной игре.", ["A trainer menu and experimental free-roam co-op.", "Трейнер мәзірі және еркін ойындағы тәжірибелік кооператив.", "修改器菜单和实验性自由漫游合作模式。", "Trainer-Menü und experimenteller Koop im freien Spiel.", "Menu trainer et coopération expérimentale en jeu libre."]),
    ("Сюжет вдвоём, втроём или вчетвером: на одном ПК или по сети через Parsec.", ["The story for two, three or four players: on one PC or online through Parsec.", "Сюжетті екеу, үшеу немесе төртеу: бір ДК-да немесе Parsec арқылы желіде.", "二至四人共玩剧情：同一台电脑或通过 Parsec 联网。", "Die Story zu zweit, dritt oder viert: an einem PC oder online über Parsec.", "L'histoire à deux, trois ou quatre : sur un PC ou en ligne via Parsec."]),
    ("Телефон", ["Phone", "Телефон", "手机", "Telefon", "Téléphone"]),
    ("без лицензии", ["no licence", "лицензиясыз", "无许可证", "keine Lizenz", "sans licence"]),
    ("Приложение YouTube в игровом телефоне, с управлением с геймпада.", ["A YouTube app on the in-game phone, with gamepad control.", "Ойын телефонындағы YouTube қолданбасы, геймпадпен басқару.", "游戏内手机上的 YouTube 应用，支持手柄操作。", "Eine YouTube-App im Spieltelefon, mit Gamepad-Steuerung.", "Une application YouTube sur le téléphone du jeu, à la manette."]),
    ("нет отчётов", ["no reports", "есептер жоқ", "暂无报告", "keine Berichte", "aucun rapport"]),
    ("Свой рингтон в игровом телефоне: выберите WAV или MP3.", ["Your own ringtone on the in-game phone: pick a WAV or MP3.", "Ойын телефонындағы өз рингтоныңыз: WAV немесе MP3 таңдаңыз.", "游戏内手机自定义铃声：选择 WAV 或 MP3。", "Eigener Klingelton im Spieltelefon: WAV oder MP3 wählen.", "Votre sonnerie sur le téléphone du jeu : choisissez un WAV ou MP3."]),
    ("Развлечения", ["Fun", "Ойын-сауық", "娱乐", "Spaß", "Divertissement"]),
    ("Играйте любым сюжетным персонажем вместо Лусии или Джейсона: своё лицо, тело, причёски и одежда.", ["Play as any story character in place of Lucia or Jason: their own face, body, hair and outfits.", "Лусия немесе Джейсонның орнына кез келген сюжет кейіпкерімен ойнаңыз: өз беті, денесі, шашы мен киімі.", "用任意剧情角色替代 Lucia 或 Jason：拥有各自的脸、身体、发型和服装。", "Spiele jede Story-Figur statt Lucia oder Jason: eigenes Gesicht, Körper, Frisur und Kleidung.", "Jouez n'importe quel personnage à la place de Lucia ou Jason : visage, corps, coiffure et tenues."]),
    ("Редактор персонажа в игре (F5): ползунки тела, размеры и прочее.", ["An in-game character editor (F5): body sliders, size and more.", "Ойындағы кейіпкер редакторы (F5): дене жүгірткілері, өлшемдер және т.б.", "游戏内角色编辑器 (F5)：身体滑块、大小等。", "Ein Figureneditor im Spiel (F5): Körperregler, Größe und mehr.", "Un éditeur de personnage en jeu (F5) : curseurs du corps, taille, etc."]),
    ("ViceNET (ИИ-прохожие)", ["ViceNET (AI pedestrians)", "ViceNET (ЖИ жаяу жүргіншілер)", "ViceNET（AI 路人）", "ViceNET (KI-Passanten)", "ViceNET (passants IA)"]),
    ("С прохожими можно говорить текстом или голосом: они отвечают вслух, помнят вас и пишут сообщения.", ["Talk to pedestrians by text or voice: they answer aloud, remember you and send messages.", "Жаяу жүргіншілермен мәтінмен немесе дауыспен сөйлесуге болады: олар дауыстап жауап береді, сізді есте сақтайды және хабар жазады.", "可用文字或语音与路人对话：他们会开口回答、记住你并发送消息。", "Sprich mit Passanten per Text oder Stimme: sie antworten laut, erinnern sich an dich und schreiben Nachrichten.", "Parlez aux passants par texte ou à la voix : ils répondent, se souviennent de vous et envoient des messages."]),
    ("см. страницу", ["see the page", "бетті қараңыз", "见页面", "siehe Seite", "voir la page"]),
    ("Летающие машины, как чит из San Andreas.", ["Flying cars, like the San Andreas cheat.", "San Andreas читіндегідей ұшатын көліктер.", "飞行汽车，如同《圣安地列斯》作弊码。", "Fliegende Autos wie der San-Andreas-Cheat.", "Voitures volantes, comme le code de San Andreas."]),
    ("FPV-дрон над городом: управление с пульта или геймпада.", ["An FPV drone over the city: fly it with a radio or a gamepad.", "Қала үстіндегі FPV-дрон: пультпен немесе геймпадпен басқару.", "城市上空的 FPV 无人机：可用遥控器或手柄操作。", "Eine FPV-Drohne über der Stadt: Steuerung per Fernbedienung oder Gamepad.", "Un drone FPV au-dessus de la ville : radiocommande ou manette."]),
    ("Режим зомби-волн: раунды, магазин, ящик с оружием, бонусы.", ["A zombie wave mode: rounds, a shop, a weapon box, power-ups.", "Зомби толқындары режимі: раундтар, дүкен, қару жәшігі, бонустар.", "僵尸波次模式：回合、商店、武器箱、增益。", "Zombie-Wellen-Modus: Runden, Shop, Waffenkiste, Boni.", "Mode vagues de zombies : manches, boutique, caisse d'armes, bonus."]),
    ("Основа для модов", ["Mod frameworks", "Модтарға арналған негіз", "模组框架", "Mod-Grundlagen", "Bases pour mods"]),
    ("Загрузчик модов и скрипты (Luau, .asi). Нужен модам Leonida Patrol, Open All Interiors, Simple Camera и другим.", ["A mod loader and scripts (Luau, .asi). Needed by Leonida Patrol, Open All Interiors, Simple Camera and others.", "Мод жүктегіші және скрипттер (Luau, .asi). Leonida Patrol, Open All Interiors, Simple Camera және басқаларға керек.", "模组加载器和脚本（Luau、.asi）。Leonida Patrol、Open All Interiors、Simple Camera 等需要它。", "Mod-Loader und Skripte (Luau, .asi). Nötig für Leonida Patrol, Open All Interiors, Simple Camera und andere.", "Chargeur de mods et scripts (Luau, .asi). Requis par Leonida Patrol, Open All Interiors, Simple Camera et d'autres."]),
    ("Leonida Patrol (нужен VISE)", ["Leonida Patrol (needs VISE)", "Leonida Patrol (VISE керек)", "Leonida Patrol（需要 VISE）", "Leonida Patrol (braucht VISE)", "Leonida Patrol (nécessite VISE)"]),
    ("Работа полицейским: смены, рация, остановки, погони и аресты.", ["Police work: shifts, radio, traffic stops, chases and arrests.", "Полиция жұмысы: ауысымдар, рация, тоқтатулар, қуғын мен тұтқындау.", "警察工作：值班、无线电、拦停、追逐和逮捕。", "Polizeiarbeit: Schichten, Funk, Kontrollen, Verfolgungen und Festnahmen.", "Travail de policier : services, radio, contrôles, poursuites et arrestations."]),
    ("Open All Interiors (нужен VISE)", ["Open All Interiors (needs VISE)", "Open All Interiors (VISE керек)", "Open All Interiors（需要 VISE）", "Open All Interiors (braucht VISE)", "Open All Interiors (nécessite VISE)"]),
    ("Открывает закрытые помещения по всему миру.", ["Opens closed interiors across the world.", "Әлем бойынша жабық бөлмелерді ашады.", "开放全世界的封闭室内场景。", "Öffnet geschlossene Innenräume in der ganzen Welt.", "Ouvre les intérieurs fermés dans tout le monde."]),
    ("Графика и камера", ["Graphics and camera", "Графика және камера", "画面与镜头", "Grafik und Kamera", "Graphismes et caméra"]),
    ("Аддон ReShade: исправленный HDR10 и scRGB для ядер семейства larp.", ["A ReShade add-on: fixed HDR10 and scRGB for larp-family cores.", "ReShade аддоны: larp тобындағы ядроларға түзетілген HDR10 және scRGB.", "ReShade 插件：为 larp 系核心修复 HDR10 和 scRGB。", "Ein ReShade-Add-on: korrigiertes HDR10 und scRGB für larp-Kerne.", "Un module ReShade : HDR10 et scRGB corrigés pour les cœurs larp."]),
    ("Значки кнопок Xbox, PlayStation или Nintendo в подсказках.", ["Xbox, PlayStation or Nintendo button icons in prompts.", "Кеңестердегі Xbox, PlayStation немесе Nintendo түймелерінің белгілері.", "提示中显示 Xbox、PlayStation 或 Nintendo 按键图标。", "Xbox-, PlayStation- oder Nintendo-Tastensymbole in Hinweisen.", "Icônes de boutons Xbox, PlayStation ou Nintendo dans les indications."]),
    ("Свободная камера, телепорт и замер FPS в отдельном окне поверх игры.", ["A free camera, teleport and FPS measurement in a window over the game.", "Еркін камера, телепорт және ойын үстіндегі терезеде FPS өлшеу.", "自由镜头、传送和帧数测量，以叠加窗口显示。", "Freie Kamera, Teleport und FPS-Messung in einem Fenster über dem Spiel.", "Caméra libre, téléportation et mesure des FPS dans une fenêtre au-dessus du jeu."]),
    ("Прочее", ["Other", "Басқа", "其他", "Sonstiges", "Autres"]),
    ("своя лицензия", ["own licence", "өз лицензиясы", "自有许可证", "eigene Lizenz", "licence propre"]),
    ("Достижения как на консоли, с отслеживанием в реальном времени.", ["Achievements as on the console, tracked in real time.", "Консольдегідей жетістіктер, нақты уақытта бақылау.", "与主机相同的成就，实时追踪。", "Erfolge wie auf der Konsole, in Echtzeit verfolgt.", "Des succès comme sur console, suivis en temps réel."]),
    ("Своя радиостанция с вашей музыкой в колесе радио (нужен VISE).", ["Your own radio station with your music on the radio wheel (needs VISE).", "Радио дөңгелегіндегі өз музыкаңыз бар радиостанция (VISE керек).", "电台轮盘中的自定义电台，播放你的音乐（需要 VISE）。", "Eigener Radiosender mit deiner Musik im Radiorad (braucht VISE).", "Votre station de radio avec votre musique dans la roue radio (nécessite VISE)."]),
    ("«+» ставит мод, «−» убирает. Действует со следующего запуска игры.", ["\"+\" installs a mod, \"−\" removes it. Takes effect from the next start of the game.", "«+» модты орнатады, «−» алып тастайды. Ойынның келесі іске қосылуынан әрекет етеді.", "“+”安装模组，“−”移除。下次启动游戏生效。", "„+“ installiert eine Mod, „−“ entfernt sie. Wirkt ab dem nächsten Spielstart.", "« + » installe un mod, « − » le retire. Effectif au prochain lancement du jeu."]),
    ("Нужен мод: {}", ["Needs the mod: {}", "Мод керек: {}", "需要模组：{}", "Braucht die Mod: {}", "Nécessite le mod : {}"]),
    ("Моды сообщества", ["Community mods", "Қауымдастық модтары", "社区模组", "Community-Mods", "Mods de la communauté"]),
    ("Из каталога PortWatch. Это чужие проекты: XBOX-Inspector их не поставляет и не проверял. Каждый ставится по инструкции автора; файлы обычно кладут в папку модов. Моды могут запускать свой код вместе с игрой: ставьте только то, чему доверяете.", ["From the PortWatch catalogue. These are other people's projects: XBOX-Inspector does not ship or check them. \"Download\" fetches the author's latest release into the mods folder; some need the author's own install steps. Mods can run code with the game: install only what you trust.", "PortWatch каталогынан. Бұлар басқа адамдардың жобалары: XBOX-Inspector оларды жеткізбейді және тексермеген. «Жүктеу» автордың соңғы релизін модтар қалтасына салады; кейбіріне автордың нұсқауы керек. Модтар ойынмен бірге өз кодын іске қосуы мүмкін: тек сенетініңізді орнатыңыз.", "来自 PortWatch 目录。这些是他人的项目：XBOX-Inspector 不提供也未检查。“下载”会把作者的最新版本放入模组文件夹；部分模组需按作者说明安装。模组可能随游戏运行代码：只安装你信任的。", "Aus dem PortWatch-Katalog. Das sind Projekte anderer: XBOX-Inspector liefert und prüft sie nicht. „Herunterladen“ holt die neueste Version des Autors in den Mod-Ordner; manche brauchen die Installationsschritte des Autors. Mods können mit dem Spiel Code ausführen: installiere nur, dem du vertraust.", "Du catalogue PortWatch. Ce sont des projets d'autres personnes : XBOX-Inspector ne les fournit ni ne les vérifie. « Télécharger » récupère la dernière version de l'auteur dans le dossier des mods ; certains demandent les étapes de l'auteur. Les mods peuvent exécuter du code avec le jeu : n'installez que ce en quoi vous avez confiance."]),
    ("Открыть папку модов", ["Open the mods folder", "Модтар қалтасын ашу", "打开模组文件夹", "Mod-Ordner öffnen", "Ouvrir le dossier des mods"]),
    ("Весь каталог PortWatch", ["The whole PortWatch catalogue", "Бүкіл PortWatch каталогы", "完整 PortWatch 目录", "Gesamter PortWatch-Katalog", "Tout le catalogue PortWatch"]),
    ("Лицензия: {} · работает у игроков: {}", ["Licence: {} · works for players: {}", "Лицензия: {} · ойыншыларда жұмыс істейді: {}", "许可证：{} · 玩家反馈可用：{}", "Lizenz: {} · funktioniert bei Spielern: {}", "Licence : {} · fonctionne chez les joueurs : {}"]),
    ("Страница автора", ["Author's page", "Автор беті", "作者页面", "Seite des Autors", "Page de l'auteur"]),
    ("Мод «{}» поставлен", ["Mod \"{}\" installed", "«{}» моды орнатылды", "已安装模组“{}”", "Mod „{}“ installiert", "Mod « {} » installé"]),
    ("Не удалось поставить мод «{}»", ["Could not install mod \"{}\"", "«{}» модын орнату мүмкін болмады", "无法安装模组“{}”", "Mod „{}“ konnte nicht installiert werden", "Impossible d'installer le mod « {} »"]),
    ("Мод убран", ["Mod removed", "Мод алынды", "模组已移除", "Mod entfernt", "Mod retiré"]),
    ("Открыто программ, которые мешают игре: {} ({} ГБ памяти)", ["Programs open that slow the game: {} ({} GB of memory)", "Ойынға кедергі келтіретін ашық бағдарламалар: {} ({} ГБ жад)", "正在运行影响游戏的程序：{}（占用 {} GB 内存）", "Geöffnete Programme, die das Spiel bremsen: {} ({} GB Speicher)", "Programmes ouverts qui ralentissent le jeu : {} ({} Go de mémoire)"]),
    ("Скрыть", ["Hide", "Жасыру", "隐藏", "Ausblenden", "Masquer"]),
    ("Показать", ["Show", "Көрсету", "显示", "Anzeigen", "Afficher"]),
    ("Они забирают видеопамять и процессор: FPS ниже, текстуры прогружаются дольше.", ["They take video memory and the processor: lower FPS, slower texture loading.", "Олар бейнежад пен процессорды алады: FPS төмен, текстуралар баяу жүктеледі.", "它们占用显存和处理器：帧数更低，纹理加载更慢。", "Sie belegen Videospeicher und Prozessor: weniger FPS, Texturen laden langsamer.", "Ils prennent la mémoire vidéo et le processeur : FPS plus bas, textures plus lentes."]),
    ("{} МБ", ["{} MB", "{} МБ", "{} MB", "{} MB", "{} Mo"]),
    ("не закрылась", ["did not close", "жабылмады", "未关闭", "nicht geschlossen", "non fermé"]),
    ("Закрыть выбранные ({})", ["Close selected ({})", "Таңдалғандарды жабу ({})", "关闭所选 ({})", "Ausgewählte schließen ({})", "Fermer la sélection ({})"]),
    ("Закрыть все", ["Close all", "Барлығын жабу", "全部关闭", "Alle schließen", "Tout fermer"]),
    ("Закрыть принудительно ({})", ["Force close ({})", "Мәжбүрлеп жабу ({})", "强制关闭 ({})", "Erzwungen schließen ({})", "Forcer la fermeture ({})"]),
    ("Сначала программа закрывается как по крестику окна и может сохранить работу. Принудительно — только по отдельной кнопке.", ["A program is first closed as with its window's X, so it can save. Force close only with its own button.", "Бағдарлама алдымен терезе крестигіндегідей жабылады және жұмысты сақтай алады. Мәжбүрлеп — тек бөлек түймемен.", "程序先像点击窗口关闭按钮一样关闭，可保存工作。强制关闭需单独按钮。", "Ein Programm wird zuerst wie über das X des Fensters geschlossen und kann speichern. Erzwungen nur über einen eigenen Knopf.", "Un programme est d'abord fermé comme avec la croix de sa fenêtre et peut enregistrer. Forcer seulement avec un bouton à part."]),
    ("Закрываю принудительно: {}", ["Force closing: {}", "Мәжбүрлеп жабылуда: {}", "正在强制关闭：{}", "Erzwungenes Schließen: {}", "Fermeture forcée : {}"]),
    ("Закрываю программ: {}", ["Closing programs: {}", "Бағдарламалар жабылуда: {}", "正在关闭程序：{}", "Programme werden geschlossen: {}", "Fermeture des programmes : {}"]),
    ("Скачать и поставить", ["Download and install", "Жүктеп, орнату", "下载并安装", "Herunterladen und installieren", "Télécharger et installer"]),
    ("Скачиваю…", ["Downloading…", "Жүктелуде…", "正在下载…", "Wird heruntergeladen…", "Téléchargement…"]),
    ("Поставлен в папку модов: {}", ["Installed in the mods folder: {}", "Модтар қалтасына орнатылды: {}", "已安装到模组文件夹：{}", "Im Mod-Ordner installiert: {}", "Installé dans le dossier des mods : {}"]),
    ("Не удалось скачать: {}", ["Could not download: {}", "Жүктеу мүмкін болмады: {}", "下载失败：{}", "Download fehlgeschlagen: {}", "Échec du téléchargement : {}"]),
    ("Скачано", ["Downloaded", "Жүктелді", "已下载", "Heruntergeladen", "Téléchargé"]),
    ("у автора нет готового файла для скачивания: откройте страницу автора", ["the author has no ready file to download: open the author's page", "авторда жүктеуге дайын файл жоқ: автор бетін ашыңыз", "作者没有可直接下载的文件：请打开作者页面", "der Autor bietet keine fertige Datei an: öffne die Seite des Autors", "l'auteur ne propose pas de fichier prêt : ouvrez sa page"]),
    ("Язык лаунчера", ["Launcher language", "Лаунчер тілі", "启动器语言", "Sprache des Launchers", "Langue du lanceur"]),
];
