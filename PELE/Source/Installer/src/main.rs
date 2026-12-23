#![cfg_attr(not(test), windows_subsystem = "windows")]
//! P.E.L.E Installer: installs, updates, removes or restores P.E.L.E in a
//! Thunderstore Mod Manager / r2modman profile or in a game folder with BepInEx,
//! and installs the translation packs mirrored on GitHub for the mods found there.

mod core;
mod i18n;
mod music;

use crate::core::*;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO_URL: &str = "https://github.com/Jaosnake/ror2-multi-language-pack";
const OTHER_TRANSLATIONS_URL: &str = "https://thunderstore.io/c/riskofrain2/?section=01a18fb6-adbb-bfd0-ec3e-c83e3a3e9137&search=Jaosnake";
const CENI_URL: &str = "https://thunderstore.io/c/riskofrain2/p/Jaosnake/CENI_RELOAD/";
const HELP_MODS_URL: &str = "https://github.com/Jaosnake/ror2-multi-language-pack#readme";
const HELP_INSTALLER_URL: &str = "https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/PELE/Source/Installer/README.md";
const HELP_PELE_URL: &str =
    "https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/PELE/README.md";
const KOFI_URL: &str = "https://ko-fi.com/jaosnake";
const ISSUES_NEW_URL: &str = "https://github.com/Jaosnake/ror2-multi-language-pack/issues/new";
/// Launch option of the game in Steam, for BepInEx in the game folder under Proton.
const PROTON_OPTION: &str = "WINEDLLOVERRIDES=\"winhttp=n,b\" %command%";
const ICON_PNG: &[u8] = include_bytes!("../assets/icon_128.png");

type Slot<T> = Arc<Mutex<Option<Result<T, String>>>>;

struct Status {
    linked: bool,
    version: Option<String>,
    has_bepinex: bool,
    missing: Vec<&'static Dep>,
    /// Mods in this place: lower-case "Author-Name" -> version.
    mods: HashMap<String, Option<String>>,
}

fn status_of(t: &Target) -> Status {
    let linked = !t.is_profile() && bepinex_is_linked(t);
    Status {
        linked,
        version: installed_version(t),
        has_bepinex: t.root.join("BepInEx").is_dir(),
        missing: if linked { Vec::new() } else { missing_deps(t) },
        mods: if linked {
            HashMap::new()
        } else {
            installed_mods(t)
        },
    }
}

/// What the installer remembers between runs, in %LOCALAPPDATA%/PELE-Installer/settings.json.
#[derive(Serialize, Deserialize, Default)]
struct Settings {
    /// Language picked by hand (not the one detected from Windows).
    lang: Option<String>,
    /// Last place used.
    target: Option<String>,
    /// Background music turned off by the player.
    #[serde(default)]
    muted: bool,
}

fn settings_path() -> PathBuf {
    backups_root()
        .parent()
        .map(|p| p.join("settings.json"))
        .unwrap_or_else(|| PathBuf::from("settings.json"))
}

fn load_settings() -> Settings {
    std::fs::read(settings_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

#[derive(PartialEq)]
enum ZipSource {
    Download,
    Local,
}

enum Action {
    Install(Vec<Package>),
    Deps(Vec<DepPackage>),
    Uninstall,
    Restore,
}

struct Pending {
    action: Action,
    target: Target,
    lines: Vec<String>,
}

struct App {
    lang: usize,
    text: HashMap<&'static str, String>,
    fonts_for: Option<usize>,
    icon: Option<egui::TextureHandle>,
    /// One flag per language, loaded the first time the language window opens.
    flags: Vec<Option<egui::TextureHandle>>,
    show_langs: bool,
    /// Status of the selected target, computed once per selection (scanning plugins is slow).
    status: Option<(usize, Status)>,
    targets: Vec<Target>,
    selected: Option<usize>,
    zip_source: ZipSource,
    local_zip: Option<PathBuf>,
    busy: bool,
    worker: Slot<Vec<Package>>,
    pending: Option<Pending>,
    log: Vec<String>,
    /// Off in tests: no settings file and no network.
    live: bool,
    settings: Settings,
    checks_started: bool,
    latest_slot: Slot<Latest>,
    latest: Option<Result<Latest, String>>,
    index_slot: Slot<Index>,
    index: Option<Result<Vec<IndexEntry>, String>>,
    /// Pinned dependencies from the signed index.
    deps: Vec<DepEntry>,
    /// To bring new content into view: whether the confirmation was already shown, and how
    /// many log lines were seen.
    log_seen: usize,
    /// Debug builds only (env PELE_INSTALLER_SIMULATE): the actions are written to the log but change nothing.
    simulate: bool,
    /// Result of the last action: true when all went well.
    summary: Option<bool>,
    /// Newer version of this installer, when the signed index says so.
    installer_new: Option<InstallerInfo>,
    /// Result of downloading and putting in place a new version of the installer.
    update_slot: Slot<()>,
    /// Everything done in this and earlier runs, shown by "View installation log".
    history: Vec<String>,
    show_history: bool,
    /// The "What's new" box of a new installer version.
    show_notes: bool,
    /// This run's log file (created at the first action) and the one being read in the window.
    session_file: Option<PathBuf>,
    logs_view: Option<PathBuf>,
    logs_text: Vec<String>,
    deps_slot: Slot<Vec<DepPackage>>,
    /// Packs ticked in section 3, and the target the default ticks were made for.
    packs_sel: HashSet<String>,
    /// icon.png of each installed mod, loaded once (None when it has none).
    mod_icons: HashMap<PathBuf, Option<egui::TextureHandle>>,
    packs_sel_for: Option<usize>,
    /// Messages of the install/uninstall/restore thread, when it finishes.
    done_log: Arc<Mutex<Option<Vec<String>>>>,
    ctx: Option<egui::Context>,
    /// The window was fitted to the screen and centered.
    placed: bool,
    /// Step of the assistant shown (0 to STEPS - 1).
    step: usize,
    /// Installed version and linked flag of each place, for the cards of step 1.
    cards: Vec<(Option<String>, bool)>,
    /// Shared with the music thread.
    muted: Arc<std::sync::atomic::AtomicBool>,
}

/// Linux: the fonts of the system, found by fontconfig (every desktop has it). The program
/// brings only egui's own fonts, enough for the Latin, Greek and Cyrillic letters.
#[cfg(not(windows))]
mod linux_fonts {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    /// Scripts egui's own fonts do not have. Vietnamese stands for all the Latin accents.
    pub const SCRIPTS: &[&str] = &["vi", "th", "hi", "ar", "ko", "ja", "zh-cn"];

    /// Name of the entry with the check mark and the cross (✔ ✖).
    pub const MARKS: &str = "marks";

    /// How good a font is for the window: a plain sans serif, not a bold, serif or mono one.
    fn score(family: &str, style: &str) -> i32 {
        let (f, s) = (family.to_lowercase(), style.to_lowercase());
        let mut n = 0;
        if s.contains("regular") || s.contains("book") {
            n += 20;
        }
        for bad in ["bold", "italic", "oblique", "light", "thin", "black", "condensed"] {
            if s.contains(bad) {
                n -= 10;
            }
        }
        if f.contains("noto sans") {
            n += 8;
        } else if f.contains("sans") {
            n += 4;
        }
        for bad in ["mono", "serif", "emoji", "symbol", "math"] {
            if f.contains(bad) && !(bad == "serif" && f.contains("sans serif")) {
                n -= 15;
            }
        }
        n
    }

    /// The best line of `fc-list -f "%{file}\t%{index}\t%{family}\t%{style}\n"`.
    pub fn best(list: &str) -> Option<(PathBuf, u32)> {
        let mut found: Vec<(i32, PathBuf, u32)> = list
            .lines()
            .filter_map(|l| {
                let mut p = l.split('\t');
                let (file, index) = (p.next()?, p.next()?.parse::<u32>().ok()?);
                let (family, style) = (p.next()?, p.next().unwrap_or(""));
                let lower = file.to_lowercase();
                let known = [".ttf", ".otf", ".ttc", ".otc"].iter().any(|e| lower.ends_with(e));
                // Above 0xFFFF: a named variation of a variable font, not a file of its own.
                (known && index <= 0xFFFF).then(|| (score(family, style), PathBuf::from(file), index))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        found.into_iter().next().map(|(_, p, i)| (p, i))
    }

    /// (script, font file, number of the font in the file), once per run.
    pub fn found() -> &'static [(&'static str, PathBuf, u32)] {
        static FOUND: OnceLock<Vec<(&'static str, PathBuf, u32)>> = OnceLock::new();
        FOUND.get_or_init(|| {
            SCRIPTS
                .iter()
                .chain(&[MARKS])
                .filter_map(|s| {
                    let wanted = if *s == MARKS {
                        ":charset=2714 2716".to_string()
                    } else {
                        format!(":lang={s}")
                    };
                    let out = std::process::Command::new("fc-list")
                        .args(["-f", "%{file}\t%{index}\t%{family}\t%{style}\n"])
                        .arg(wanted)
                        .output()
                        .ok()?;
                    let (p, i) = best(&String::from_utf8_lossy(&out.stdout))?;
                    Some((*s, p, i))
                })
                .collect()
        })
    }

    /// False when the installer language needs letters that no font here has.
    pub fn can_show(lang: &str) -> bool {
        let l = lang.to_lowercase();
        !["th", "hi", "ar", "ko", "ja", "zh-cn"].contains(&l.as_str())
            || found().iter().any(|f| f.0 == l)
    }
}

#[cfg(not(windows))]
fn install_fonts(ctx: &egui::Context, lang: &str) {
    let mut defs = egui::FontDefinitions::default();
    let lang = lang.to_lowercase();
    // The language in use right after the Latin letters, as on Windows.
    let mut list: Vec<_> = linux_fonts::found().iter().collect();
    list.sort_by_key(|f| (f.0 != "vi", f.0 != lang));
    let mut added = Vec::new();
    for (script, file, index) in list {
        if let Some(bytes) = map_font(file) {
            let mut data = egui::FontData::from_static(bytes);
            data.index = *index;
            defs.font_data.insert(script.to_string(), Arc::new(data));
            added.push(script.to_string());
        }
    }
    let v = defs
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    for (pos, n) in added.iter().enumerate() {
        v.insert(pos, n.clone());
    }
    defs.families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .extend(added);
    ctx.set_fonts(defs);
}

/// Check mark or cross; plain letters on a Linux without a font that has them.
fn mark(ok: bool) -> &'static str {
    #[cfg(not(windows))]
    if !linux_fonts::found().iter().any(|f| f.0 == linux_fonts::MARKS) {
        return if ok { "OK" } else { "X" };
    }
    if ok { "✔" } else { "✖" }
}

/// False when no font here has the letters of this installer language. Windows has them all.
fn can_show(lang: &str) -> bool {
    #[cfg(windows)]
    let ok = !lang.is_empty();
    #[cfg(not(windows))]
    let ok = linux_fonts::can_show(lang);
    ok
}

/// Fonts that Windows already has, so the installer does not ship any.
/// The language in use comes first, so Chinese and Japanese get their own glyph forms.
#[cfg(windows)]
fn install_fonts(ctx: &egui::Context, lang: &str) {
    let dir = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("Fonts");
    let mut list: Vec<(&str, &str)> = vec![
        ("segoe", "segoeui.ttf"),
        ("thai", "LeelawUI.ttf"),
        ("deva", "Nirmala.ttc"),
        ("deva2", "Nirmala.ttf"),
        ("ko", "malgun.ttf"),
        ("ja", "YuGothR.ttc"),
        ("ja2", "msgothic.ttc"),
        ("zh", "msyh.ttc"),
        ("zh2", "simsun.ttc"),
        // Arrows, check marks and other symbols; the program ships no font of its own.
        ("sym", "seguisym.ttf"),
        ("mono", "consola.ttf"),
    ];
    let first = match lang {
        "ja" => Some("ja"),
        "zh-CN" => Some("zh"),
        "ko" => Some("ko"),
        "th" => Some("thai"),
        "hi" => Some("deva"),
        _ => None,
    };
    if let Some(f) = first
        && let Some(i) = list.iter().position(|x| x.0 == f)
    {
        let item = list.remove(i);
        list.insert(1, item);
    }
    let mut defs = egui::FontDefinitions::default();
    let mut added: Vec<String> = Vec::new();
    for (name, file) in list {
        // The second file of a script (older Windows) only when the first is missing.
        if let Some(main) = name.strip_suffix('2')
            && added.iter().any(|a| a == main)
        {
            continue;
        }
        if let Some(bytes) = map_font(&dir.join(file)) {
            defs.font_data.insert(
                name.to_owned(),
                Arc::new(egui::FontData::from_static(bytes)),
            );
            added.push(name.to_owned());
        }
    }
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let v = defs.families.entry(fam).or_default();
        for (pos, n) in added.iter().enumerate() {
            v.insert(pos.min(v.len()), n.clone());
        }
    }
    if let Some(v) = defs.families.get_mut(&egui::FontFamily::Monospace)
        && let Some(i) = v.iter().position(|n| n == "mono")
    {
        let m = v.remove(i);
        v.insert(0, m);
    }
    ctx.set_fonts(defs);
}

/// A font file of Windows, mapped read-only into memory once per run. Its pages are read from
/// the file only when a glyph needs them and are shared with the system, so the large Chinese,
/// Japanese and Korean fonts do not count as the installer's own memory.
fn map_font(path: &std::path::Path) -> Option<&'static [u8]> {
    static CACHE: std::sync::OnceLock<Mutex<HashMap<PathBuf, &'static [u8]>>> =
        std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(b) = cache.lock().ok()?.get(path) {
        return Some(b);
    }
    let bytes = map_file(path)?;
    cache.lock().ok()?.insert(path.to_path_buf(), bytes);
    Some(bytes)
}

#[cfg(windows)]
fn map_file(path: &std::path::Path) -> Option<&'static [u8]> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let file = CreateFileW(wide.as_ptr(), 0x8000_0000, 1, std::ptr::null(), 3, 0, 0);
        if file == -1 {
            return None;
        }
        let mut size = 0i64;
        let ok = GetFileSizeEx(file, &mut size) != 0 && size > 0;
        let map = if ok {
            CreateFileMappingW(file, std::ptr::null(), 2, 0, 0, std::ptr::null())
        } else {
            0
        };
        CloseHandle(file);
        if map == 0 {
            return None;
        }
        let view = MapViewOfFile(map, 4, 0, 0, 0);
        CloseHandle(map);
        if view.is_null() {
            return None;
        }
        // The view stays mapped until the installer closes.
        Some(std::slice::from_raw_parts(view, size as usize))
    }
}

#[cfg(not(windows))]
fn map_file(path: &std::path::Path) -> Option<&'static [u8]> {
    std::fs::read(path)
        .ok()
        .map(|b| &*Box::leak(b.into_boxed_slice()))
}

/// A row of widgets that runs right to left in Arabic. Like `ui.horizontal`, it starts
/// one widget tall: `with_layout` would take the whole height left in the page.
fn row<R>(ui: &mut egui::Ui, rtl: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    row_with(ui, rtl, false, add)
}

fn wrapped_row<R>(ui: &mut egui::Ui, rtl: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    row_with(ui, rtl, true, add)
}

fn row_with<R>(
    ui: &mut egui::Ui,
    rtl: bool,
    wrap: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let layout = if rtl {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    }
    .with_main_wrap(wrap);
    let size = egui::vec2(
        ui.available_size_before_wrap().x,
        ui.spacing().interact_size.y,
    );
    ui.allocate_ui_with_layout(size, layout, add).inner
}

/// A large button for the main actions; `primary` paints it in the accent colour.
fn big_button(ui: &mut egui::Ui, text: String, primary: bool) -> egui::Response {
    big_button_w(ui, text, primary, 120.0)
}

/// Width that fits this text in a big button.
fn big_button_width(ui: &egui::Ui, text: &str) -> f32 {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(15.0),
        egui::Color32::WHITE,
    );
    (g.size().x + 2.0 * ui.spacing().button_padding.x).ceil()
}

fn big_button_w(ui: &mut egui::Ui, text: String, primary: bool, min_w: f32) -> egui::Response {
    let label = egui::RichText::new(text).size(15.0);
    let mut b = if primary {
        egui::Button::new(label.strong().color(egui::Color32::WHITE))
            .fill(egui::Color32::from_rgb(52, 120, 190))
    } else {
        egui::Button::new(label)
    };
    b = b.min_size(egui::vec2(min_w, 38.0));
    ui.add(b)
}

/// Percent-encodes text for a URL query value.
fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// New GitHub issue with a short form already filled in. Only the installer version
/// goes in it: no paths, profile names or Windows language.
fn bug_report_url() -> String {
    let title = "[Installer] ";
    let body = format!(
        "**Installer version:** {VERSION}

**What happened:**


**What did you expect:**


**Mod and game language (if it is about a translation):**


**Screenshot or log (optional):**
"
    );
    format!(
        "{ISSUES_NEW_URL}?title={}&body={}",
        url_encode(title),
        url_encode(&body)
    )
}

/// "Author-Name" from a dependency string "Author-Name-1.2.3".
fn dep_name(d: &str) -> &str {
    d.rsplit_once('-').map(|x| x.0).unwrap_or(d)
}

impl App {
    fn new() -> Self {
        Self::build(true)
    }

    fn build(live: bool) -> Self {
        let settings = if live {
            load_settings()
        } else {
            Settings::default()
        };
        let chosen = settings
            .lang
            .as_deref()
            .and_then(|c| i18n::LANGS.iter().position(|l| l.code == c));
        let lang = chosen
            .unwrap_or_else(|| i18n::from_locale(&sys_locale::get_locale().unwrap_or_default()));
        // Without a font for it, English: the window would only show empty squares.
        let lang = if can_show(i18n::LANGS[lang].code) {
            lang
        } else {
            0
        };
        let mut a = App {
            lang,
            text: i18n::table(lang),
            fonts_for: None,
            icon: None,
            flags: Vec::new(),
            show_langs: false,
            status: None,
            targets: Vec::new(),
            selected: None,
            zip_source: ZipSource::Download,
            local_zip: None,
            busy: false,
            worker: Arc::new(Mutex::new(None)),
            pending: None,
            log: Vec::new(),
            live,
            settings,
            checks_started: false,
            latest_slot: Arc::new(Mutex::new(None)),
            latest: None,
            index_slot: Arc::new(Mutex::new(None)),
            index: None,
            deps: Vec::new(),
            log_seen: 0,
            simulate: cfg!(debug_assertions)
                && std::env::var_os("PELE_INSTALLER_SIMULATE").is_some(),
            summary: None,
            installer_new: None,
            update_slot: Arc::new(Mutex::new(None)),
            history: Vec::new(),
            show_history: false,
            show_notes: false,
            session_file: None,
            logs_view: None,
            logs_text: Vec::new(),
            deps_slot: Arc::new(Mutex::new(None)),
            packs_sel: HashSet::new(),
            mod_icons: HashMap::new(),
            packs_sel_for: None,
            done_log: Arc::new(Mutex::new(None)),
            ctx: None,
            placed: false,
            step: 0,
            cards: Vec::new(),
            muted: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        };
        if live {
            a.refresh();
            a.select_saved_target();
            a.muted
                .store(a.settings.muted, std::sync::atomic::Ordering::Relaxed);
            music::start(a.muted.clone());
            if let Ok(exe) = own_exe() {
                remove_old_exe(&exe);
            }
        } else {
            // Tests: no scan of this PC's profiles and no network.
            a.latest = Some(Err("offline".into()));
            a.index = Some(Err("offline".into()));
        }
        a
    }

    fn t(&self, key: &'static str) -> String {
        self.text
            .get(key)
            .cloned()
            .unwrap_or_else(|| i18n::english(key).to_string())
    }

    fn set_lang(&mut self, i: usize) {
        self.lang = i;
        self.text = i18n::table(i);
    }

    fn save_settings(&self) {
        if !self.live {
            return;
        }
        let p = settings_path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(data) = serde_json::to_vec_pretty(&self.settings) {
            let _ = std::fs::write(p, data);
        }
    }

    fn select_saved_target(&mut self) {
        let Some(saved) = self.settings.target.clone() else {
            return;
        };
        let key = saved.to_lowercase();
        if let Some(i) = self
            .targets
            .iter()
            .position(|t| t.root.to_string_lossy().to_lowercase() == key)
        {
            self.selected = Some(i);
            return;
        }
        let p = PathBuf::from(&saved);
        let source = if is_game_folder(&p) {
            Source::Chosen
        } else if is_profile_folder(&p) {
            Source::ChosenProfile
        } else {
            return;
        };
        self.targets.push(Target {
            source,
            profile: String::new(),
            root: p,
        });
        self.selected = Some(self.targets.len() - 1);
    }

    /// Reads latest.json and the pack index from GitHub once, in the background.
    fn start_checks(&mut self, ctx: &egui::Context) {
        if self.checks_started || !self.live {
            return;
        }
        self.checks_started = true;
        let (latest, index, ctx) = (
            self.latest_slot.clone(),
            self.index_slot.clone(),
            ctx.clone(),
        );
        std::thread::spawn(move || {
            *latest.lock().unwrap() = Some(fetch_latest());
            ctx.request_repaint();
            *index.lock().unwrap() = Some(fetch_index());
            ctx.request_repaint();
        });
    }

    fn poll_checks(&mut self) {
        if self.latest.is_none() {
            self.latest = self.latest_slot.lock().unwrap().take();
        }
        if self.index.is_none()
            && let Some(r) = self.index_slot.lock().unwrap().take()
        {
            match r {
                Ok(i) => {
                    self.deps = i.deps;
                    self.installer_new = i
                        .installer
                        .filter(|x| is_newer(&x.version, env!("CARGO_PKG_VERSION")));
                    self.index = Some(Ok(i.packs));
                }
                Err(e) => self.index = Some(Err(e)),
            }
        }
        let got = self.deps_slot.lock().unwrap().take();
        if let Some(r) = got {
            self.busy = false;
            if self.log.last().is_some_and(|l| *l == self.t("downloading")) {
                self.log.pop();
            }
            let t = self.selected.map(|i| self.targets[i].clone());
            match (r, t) {
                (Err(e), _) => self.log.push(format!("{} {e}", self.t("error"))),
                (Ok(pkgs), Some(t)) => {
                    let mut lines = vec![self.t("deps_plan")];
                    for p in &pkgs {
                        lines.push(format!(
                            "{} {} ({} KB) {}",
                            p.entry.full_name(),
                            p.manifest.version_number,
                            p.entry.size / 1024,
                            p.entry.sha256
                        ));
                    }
                    self.summary_common(&t, &mut lines);
                    self.queue(Pending {
                        action: Action::Deps(pkgs),
                        target: t,
                        lines,
                    });
                }
                _ => {}
            }
        }
    }

    fn refresh(&mut self) {
        let chosen: Vec<Target> = self
            .targets
            .iter()
            .filter(|t| matches!(t.source, Source::Chosen | Source::ChosenProfile))
            .cloned()
            .collect();
        self.targets = find_targets();
        self.targets.extend(chosen);
        self.status = None;
        self.cards.clear();
        self.packs_sel_for = None;
        self.selected = if self.targets.is_empty() {
            None
        } else {
            self.selected
                .filter(|&i| i < self.targets.len())
                .or(Some(0))
        };
    }

    fn label(&self, t: &Target) -> String {
        let rtl = i18n::LANGS[self.lang].rtl;
        // Right to left: the line starts with the translated word, so it is laid out right to left.
        let s = match t.source {
            Source::ThunderstoreModManager if rtl => format!(
                "{} {} — Thunderstore Mod Manager",
                self.t("profile"),
                t.profile
            ),
            Source::R2modman if rtl => format!("{} {} — r2modman", self.t("profile"), t.profile),
            Source::ThunderstoreModManager => format!(
                "Thunderstore Mod Manager — {} {}",
                self.t("profile"),
                t.profile
            ),
            Source::R2modman => format!("r2modman — {} {}", self.t("profile"), t.profile),
            Source::Steam => format!("Steam — {}", t.root.display()),
            Source::Epic => format!("Epic Games — {}", t.root.display()),
            Source::Chosen | Source::ChosenProfile => {
                format!("{} — {}", self.t("chosen_folder"), t.root.display())
            }
        };
        if rtl { i18n::rtl_fix(&s) } else { s }
    }

    fn choose_folder(&mut self) {
        let Some(p) = rfd::FileDialog::new()
            .set_title(self.t("choose_game_title"))
            .pick_folder()
        else {
            return;
        };
        let source = if is_game_folder(&p) {
            Source::Chosen
        } else if is_profile_folder(&p) {
            Source::ChosenProfile
        } else {
            self.log
                .push(format!("{} \"{}\".", self.t("not_game_folder"), GAME_EXE));
            return;
        };
        self.targets.push(Target {
            source,
            profile: String::new(),
            root: p,
        });
        self.selected = Some(self.targets.len() - 1);
    }

    fn blockers(&self) -> Option<String> {
        let procs = blocking_processes();
        if procs.is_empty() {
            None
        } else {
            Some(format!("{} {}", self.t("close_first"), procs.join(", ")))
        }
    }

    /// Checks shared by every action; returns the target when it can be changed.
    fn usable_target(&mut self) -> Option<Target> {
        let t = self.selected.map(|i| self.targets[i].clone())?;
        if !t.is_profile() && bepinex_is_linked(&t) {
            self.log.push(self.t("linked_folder"));
            return None;
        }
        Some(t)
    }

    /// Checks before downloading anything to install.
    fn ready_to_install(&mut self, need_deps: bool) -> Option<Target> {
        let t = self.usable_target()?;
        if !t.is_profile() && !t.root.join("BepInEx").is_dir() {
            self.log.push(self.t("no_bepinex"));
            return None;
        }
        if need_deps {
            let missing = missing_deps(&t);
            if !missing.is_empty() {
                let names: Vec<&str> = missing.iter().map(|d| d.name).collect();
                self.log
                    .push(format!("{} {}", self.t("missing_deps"), names.join(", ")));
                return None;
            }
        }
        if let Some(b) = self.blockers() {
            self.log.push(b);
            return None;
        }
        Some(t)
    }

    fn start_install(&mut self) {
        if self.ready_to_install(true).is_none() {
            return;
        }
        let local = match self.zip_source {
            ZipSource::Local => match &self.local_zip {
                Some(p) => Some(p.clone()),
                None => {
                    self.log.push(self.t("choose_zip_first"));
                    return;
                }
            },
            ZipSource::Download => None,
        };
        self.busy = true;
        begin_progress(0);
        self.log.push(if local.is_some() {
            self.t("reading_zip")
        } else {
            self.t("downloading")
        });
        let slot = self.worker.clone();
        std::thread::spawn(move || {
            let r = (|| {
                let bytes = match local {
                    Some(p) => read_local_zip(&p)?,
                    None => download(&fetch_latest()?)?,
                };
                let mut pkg = read_package(&bytes)?;
                pkg.sha256 = Some(sha256_hex(&bytes));
                Ok(vec![pkg])
            })();
            *slot.lock().unwrap() = Some(r);
        });
    }

    /// Downloads the missing dependencies from the pinned list and asks for confirmation.
    fn start_deps(&mut self) {
        let Some(t) = self.usable_target() else {
            return;
        };
        if !t.is_profile() && !t.root.join("BepInEx").is_dir() {
            self.log.push(self.t("no_bepinex"));
            return;
        }
        if let Some(b) = self.blockers() {
            self.log.push(b);
            return;
        }
        let plan = plan_deps(&t, &self.deps);
        if plan.is_empty() {
            return;
        }
        self.busy = true;
        begin_progress(plan.iter().map(|e| e.size).sum());
        self.log.push(self.t("downloading"));
        let slot = self.deps_slot.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let r = parallel_map(&plan, |e| read_dep(&download_dep(e)?, e));
            *slot.lock().unwrap() = Some(r);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    /// One click: missing dependencies, P.E.L.E (when absent or older) and the translation
    /// packs of the installed mods, in that order. With "only simulate" nothing is downloaded
    /// or written: the plan goes to the log.
    fn start_all(&mut self) {
        let Some(t) = self.usable_target() else {
            return;
        };
        if !t.is_profile() && !t.root.join("BepInEx").is_dir() {
            self.log.push(self.t("no_bepinex"));
            return;
        }
        let plan = plan_deps(&t, &self.deps);
        // Missing dependencies the signed list cannot bring: P.E.L.E would not load without them.
        let uncovered: Vec<&str> = missing_deps(&t)
            .iter()
            .map(|d| d.name)
            .filter(|n| {
                !plan
                    .iter()
                    .any(|e| e.parts().map(|(_, pn, _)| pn == *n).unwrap_or(false))
            })
            .collect();
        if !uncovered.is_empty() {
            self.log.push(format!(
                "{} {}",
                self.t("missing_deps"),
                uncovered.join(", ")
            ));
            self.summary = Some(false);
            return;
        }
        if let Some(b) = self.blockers() {
            self.log.push(b);
            return;
        }
        let installed = installed_version(&t);
        let pele = match &self.latest {
            Some(Ok(l))
                if installed
                    .as_deref()
                    .map(|v| is_newer(&l.version, v))
                    .unwrap_or(true) =>
            {
                Some(l.clone())
            }
            _ => None,
        };
        let mods = installed_mods(&t);
        let packs: Vec<IndexEntry> = match &self.index {
            Some(Ok(list)) => list
                .iter()
                .filter(|e| e.matching_mod(&mods).is_some())
                .filter(|e| match mods.get(&e.package.to_lowercase()) {
                    None => true,
                    Some(v) => v
                        .as_deref()
                        .map(|v| is_newer(&e.version, v))
                        .unwrap_or(false),
                })
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        let mut details = Vec::new();
        for e in &plan {
            details.push(format!("{}: {}", self.t("install_deps"), e.id));
        }
        if let Some(l) = &pele {
            details.push(format!("{} {}", PACKAGE_FOLDER, l.version));
        }
        for e in &packs {
            details.push(format!("{} {}", e.package, e.version));
        }
        details.push(format!(
            "{} {}",
            self.t("backup_line"),
            backups_root().display()
        ));
        self.summary = None;
        self.record(&details, Some(self.t("install_all")), false);
        if self.simulate || (plan.is_empty() && pele.is_none() && packs.is_empty()) {
            let msg = if self.simulate {
                "Simulation: nothing was changed.".to_string()
            } else {
                self.t("summary_ok")
            };
            self.record(std::slice::from_ref(&msg), None, false);
            self.log.push(msg);
            self.summary = Some(true);
            return;
        }
        self.busy = true;
        begin_progress(
            plan.iter().map(|e| e.size).sum::<u64>() + packs.iter().map(|e| e.size).sum::<u64>(),
        );
        self.log.push(self.t("downloading"));
        let (err, m_deps, m_pele, m_pack) = (
            self.t("error"),
            self.t("deps_installed"),
            self.t("installed_ok"),
            self.t("pack_installed"),
        );
        let out = self.done_log.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let mut lines: Vec<String> = Vec::new();
            let r = (|| -> Result<(), String> {
                if !plan.is_empty() {
                    let pk = parallel_map(&plan, |e| read_dep(&download_dep(e)?, e))?;
                    install_deps(&t, &pk)?;
                    lines.push(format!(
                        "{m_deps} {}",
                        pk.iter()
                            .map(|d| format!(
                                "{} {}",
                                d.entry.full_name(),
                                d.manifest.version_number
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                if let Some(l) = &pele {
                    let bytes = download(l)?;
                    let mut pkg = read_package(&bytes)?;
                    pkg.sha256 = Some(sha256_hex(&bytes));
                    install(&t, &pkg)?;
                    lines.push(format!("{m_pele} {}", pkg.manifest.version_number));
                }
                for pkg in parallel_map(&packs, |e| read_pack(&download_pack(e)?, e))? {
                    install(&t, &pkg)?;
                    lines.push(format!(
                        "{m_pack} {} {}",
                        pkg.folder, pkg.manifest.version_number
                    ));
                }
                Ok(())
            })();
            if let Err(e) = r {
                lines.push(format!("{err} {e}"));
            }
            *out.lock().unwrap() = Some(lines);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    /// Compares the installed P.E.L.E files with the ZIP of the same version.
    fn start_verify(&mut self) {
        let Some(t) = self.usable_target() else {
            return;
        };
        let Some(installed) = installed_version(&t) else {
            let m = self.t("verify_not_installed");
            self.log.push(m.clone());
            self.record(&[m], Some(self.t("verify")), true);
            return;
        };
        let latest = match &self.latest {
            Some(Ok(l)) => l.clone(),
            _ => {
                self.log.push(self.t("latest_unavailable"));
                return;
            }
        };
        if installed != latest.version {
            let m = format!(
                "{} {installed} → {}",
                self.t("update_available"),
                latest.version
            );
            self.log.push(m.clone());
            self.record(&[m], Some(self.t("verify")), true);
            return;
        }
        self.summary = None;
        self.busy = true;
        begin_progress(0);
        self.log.push(self.t("downloading"));
        self.record(
            &[format!("{PACKAGE_FOLDER} {installed}")],
            Some(self.t("verify")),
            false,
        );
        let (err, ok, miss, chg) = (
            self.t("error"),
            self.t("verify_ok"),
            self.t("verify_missing"),
            self.t("verify_changed"),
        );
        let out = self.done_log.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let mut lines = Vec::new();
            let r = (|| -> Result<(), String> {
                let pkg = read_package(&download(&latest)?)?;
                let rep = verify_package(&t, &pkg);
                let few = |v: &Vec<String>| {
                    v.iter().take(15).cloned().collect::<Vec<_>>().join(", ")
                        + if v.len() > 15 { ", ..." } else { "" }
                };
                if rep.missing.is_empty() && rep.changed.is_empty() {
                    lines.push(format!("{ok} {}", rep.checked));
                }
                if !rep.missing.is_empty() {
                    lines.push(format!("{err} {miss} {}", few(&rep.missing)));
                }
                if !rep.changed.is_empty() {
                    lines.push(format!("{err} {chg} {}", few(&rep.changed)));
                }
                Ok(())
            })();
            if let Err(e) = r {
                lines.push(format!("{err} {e}"));
            }
            *out.lock().unwrap() = Some(lines);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    fn start_packs(&mut self, entries: Vec<IndexEntry>) {
        if entries.is_empty() || self.ready_to_install(false).is_none() {
            return;
        }
        self.busy = true;
        begin_progress(entries.iter().map(|e| e.size).sum());
        self.log.push(self.t("downloading"));
        let slot = self.worker.clone();
        std::thread::spawn(move || {
            let r = parallel_map(&entries, |e| read_pack(&download_pack(e)?, e));
            *slot.lock().unwrap() = Some(r);
        });
    }

    fn summary_common(&self, t: &Target, lines: &mut Vec<String>) {
        lines.push(format!(
            "{} {}",
            self.t("backup_line"),
            backups_root().display()
        ));
        if t.is_profile() {
            lines.push(format!(
                "{} {}",
                self.t("profile_list_line"),
                t.mods_yml().display()
            ));
        }
        lines.push(self.t("nothing_else"));
    }

    /// What installing `pkg` in `t` changes, for the confirmation list.
    fn package_lines(
        &self,
        t: &Target,
        pkg: &Package,
        mods: &HashMap<String, Option<String>>,
        lines: &mut Vec<String>,
    ) {
        let dir = t.dir_of(&pkg.folder);
        lines.push(format!(
            "{} {}: {}",
            pkg.folder,
            pkg.manifest.version_number,
            dir.display()
        ));
        lines.push(
            match mods.get(&pkg.folder.to_lowercase()).cloned().flatten() {
                Some(v) => format!("    {} {v}", self.t("replaces")),
                None => format!("    {}", self.t("new_install")),
            },
        );
        if let Some(sha) = &pkg.sha256 {
            // A local ZIP has no published hash to check against: its SHA-256 is only shown.
            let local = pkg.folder == PACKAGE_FOLDER && self.zip_source == ZipSource::Local;
            lines.push(format!(
                "    {} {sha}",
                self.t(if local { "local_sha" } else { "sha_checked" })
            ));
        }
        if t.is_profile()
            && let Ok(y) = std::fs::read_to_string(t.mods_yml())
            && yml_online(&y, &pkg.folder)
        {
            lines.push(format!("    {}", self.t("online_warn")));
        }
        if pkg.folder != PACKAGE_FOLDER && pkg.has_code() {
            lines.push(format!("    {}", self.t("pack_has_plugin")));
        }
        let missing_files: Vec<&str> = missing_deps(t).iter().map(|d| d.id).collect();
        let needs: Vec<&str> = pkg
            .manifest
            .dependencies
            .iter()
            .map(|d| dep_name(d))
            .filter(|n| {
                let lower = n.to_lowercase();
                let known = DEPS.iter().find(|d| {
                    d.id.to_lowercase()
                        .replace('/', "-")
                        .starts_with(&format!("{lower}-"))
                });
                match known {
                    Some(d) => missing_files.contains(&d.id),
                    None => !mods.contains_key(&lower),
                }
            })
            .collect();
        if !needs.is_empty() {
            lines.push(format!("    {} {}", self.t("needs_also"), needs.join(", ")));
        }
    }

    fn poll_worker(&mut self) {
        let r = self.worker.lock().unwrap().take();
        let Some(r) = r else { return };
        self.busy = false;
        let Some(t) = self.selected.map(|i| self.targets[i].clone()) else {
            return;
        };
        match r {
            Err(e) => {
                // The "downloading..." line is replaced by the error.
                let busy_lines = [self.t("downloading"), self.t("reading_zip")];
                if self.log.last().is_some_and(|l| busy_lines.contains(l)) {
                    self.log.pop();
                }
                self.log.push(format!("{} {e}", self.t("error")));
            }
            Ok(pkgs) => {
                let mods = installed_mods(&t);
                let mut lines = Vec::new();
                for p in &pkgs {
                    self.package_lines(&t, p, &mods, &mut lines);
                }
                self.summary_common(&t, &mut lines);
                self.queue(Pending {
                    action: Action::Install(pkgs),
                    target: t,
                    lines,
                });
            }
        }
    }

    fn ask_uninstall(&mut self) {
        let Some(t) = self.usable_target() else {
            return;
        };
        if installed_version(&t).is_none() && !t.package_dir().exists() {
            self.log.push(self.t("not_installed"));
            return;
        }
        let mut lines = vec![format!(
            "{} {}",
            self.t("removes"),
            t.package_dir().display()
        )];
        self.summary_common(&t, &mut lines);
        self.queue(Pending {
            action: Action::Uninstall,
            target: t,
            lines,
        });
    }

    fn ask_restore(&mut self) {
        let Some(t) = self.usable_target() else {
            return;
        };
        let Some((dir, v)) = latest_backup(&t) else {
            self.log.push(self.t("no_backup"));
            return;
        };
        let lines = vec![
            format!("{} {}", self.t("puts_back"), dir.display()),
            match v {
                Some(v) => format!("P.E.L.E {v}"),
                None => self.t("before_pele"),
            },
        ];
        self.queue(Pending {
            action: Action::Restore,
            target: t,
            lines,
        });
    }

    /// The button that was clicked is the request: the work starts at once, and the details
    /// (what is written where, backups, hashes) go to the installation log.
    fn queue(&mut self, p: Pending) {
        self.pending = Some(p);
        self.run_pending();
    }

    /// Adds lines to this run's log (kept in memory and in its own file, one per run).
    /// Every line gets the time; `intro` opens an entry, `failed` marks an error.
    fn record(&mut self, lines: &[String], intro: Option<String>, failed: bool) {
        let t = local_time_stamp();
        let hms = t.get(11..).unwrap_or("").to_string();
        let mut add = Vec::new();
        if let Some(i) = intro {
            add.push(format!("[{hms}] {i}"));
            add.extend(lines.iter().map(|l| format!("           {l}")));
        } else {
            for l in lines {
                add.push(format!("[{hms}] {}{l}", if failed { "!! " } else { "OK " }));
            }
        }
        if self.live {
            if self.session_file.is_none() {
                self.session_file = new_log_file(&format!("# {t}"), &self.t("logs_title"));
            }
            if let Some(path) = &self.session_file {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
                    for l in &add {
                        let _ = writeln!(f, "{l}");
                    }
                }
            }
        }
        self.history.extend(add);
        self.logs_view = None;
    }

    /// Logs of earlier runs, newest first: (file, first line with the date).
    fn old_logs(&self) -> Vec<(PathBuf, String)> {
        let Some(dir) = logs_dir() else {
            return Vec::new();
        };
        let mut v: Vec<(std::time::SystemTime, PathBuf, String)> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                e.path().extension().is_some_and(|x| x == "log")
                    && Some(e.path()) != self.session_file
            })
            .filter_map(|e| {
                let m = e.metadata().ok()?.modified().ok()?;
                let first = std::fs::read_to_string(e.path())
                    .ok()?
                    .lines()
                    .next()?
                    .trim_start_matches("# ")
                    .to_string();
                Some((m, e.path(), first))
            })
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v.into_iter().map(|(_, p, f)| (p, f)).collect()
    }

    fn history_window(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let (title, empty, copy, close, now, folder) = (
            self.t("logs_title"),
            self.t("logs_empty"),
            self.t("logs_copy"),
            self.t("logs_close"),
            self.t("logs_current"),
            self.t("open_logs_folder"),
        );
        let olds = self.old_logs();
        let mut pick: Option<Option<PathBuf>> = None;
        let mut done = false;
        let shown: Vec<String> = if self.logs_view.is_some() {
            self.logs_text.clone()
        } else {
            self.history.clone()
        };
        let selected_label = match &self.logs_view {
            None => now.clone(),
            Some(p) => olds
                .iter()
                .find(|(q, _)| q == p)
                .map(|(_, f)| f.clone())
                .unwrap_or_default(),
        };
        let modal = egui::Modal::new(egui::Id::unique("history-window")).show(ctx, |ui| {
            ui.set_width(660.0);
            ui.heading(&title);
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt("logs-pick")
                .selected_text(selected_label)
                .width(300.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.logs_view.is_none(), &now)
                        .clicked()
                    {
                        pick = Some(None);
                    }
                    for (p, label) in &olds {
                        if ui
                            .selectable_label(self.logs_view.as_ref() == Some(p), label)
                            .clicked()
                        {
                            pick = Some(Some(p.clone()));
                        }
                    }
                });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(400.0)
                .stick_to_bottom(self.logs_view.is_none())
                .show(ui, |ui| {
                    ui.set_width(640.0);
                    if shown.is_empty() {
                        ui.weak(&empty);
                    }
                    for l in &shown {
                        if l.starts_with('[') && !l.contains("] OK ") && !l.contains("] !! ") {
                            ui.add_space(4.0);
                            ui.strong(l);
                        } else {
                            ui.label(l);
                        }
                    }
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(&copy).clicked() {
                    ui.ctx().copy_text(shown.join("\n"));
                }
                if ui.button(&folder).clicked()
                    && let Some(d) = logs_dir()
                {
                    open_folder(&d);
                }
                if ui.button(&close).clicked() {
                    done = true;
                }
            });
        });
        if let Some(p) = pick {
            self.logs_text = p
                .as_ref()
                .and_then(|f| std::fs::read_to_string(f).ok())
                .map(|t| t.lines().map(str::to_string).collect())
                .unwrap_or_default();
            self.logs_view = p;
        }
        if done || modal.should_close() {
            self.show_history = false;
            self.logs_view = None;
        }
    }

    fn run_pending(&mut self) {
        let Some(p) = self.pending.take() else { return };
        let blocked = self.blockers();
        let mut details = p.lines.clone();
        details.extend(blocked.clone());
        self.record(&details, Some(self.t("will_do")), false);
        self.summary = None;
        if let Some(b) = blocked {
            self.log.push(b);
            return;
        }
        if self.simulate {
            let m = "Simulation: nothing was changed.".to_string();
            self.record(std::slice::from_ref(&m), None, false);
            self.log.push(m);
            self.summary = Some(true);
            return;
        }
        // The work runs in a thread so the window keeps answering; the messages are made here.
        let err = self.t("error");
        let msgs = (
            self.t("installed_ok"),
            self.t("pack_installed"),
            self.t("removed_ok"),
            self.t("restored_ok"),
            self.t("deps_installed"),
        );
        self.busy = true;
        self.log.push(self.t("working"));
        let out = self.done_log.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let mut lines = Vec::new();
            match &p.action {
                Action::Install(pkgs) => {
                    for pkg in pkgs {
                        match install(&p.target, pkg) {
                            Ok(_) if pkg.folder == PACKAGE_FOLDER => {
                                lines.push(format!("{} {}", msgs.0, pkg.manifest.version_number))
                            }
                            Ok(_) => lines.push(format!(
                                "{} {} {}",
                                msgs.1, pkg.folder, pkg.manifest.version_number
                            )),
                            Err(e) => {
                                lines.push(format!("{err} {}: {e}", pkg.folder));
                                break;
                            }
                        }
                    }
                }
                Action::Deps(pkgs) => match install_deps(&p.target, pkgs) {
                    Ok(_) => lines.push(format!(
                        "{} {}",
                        msgs.4,
                        pkgs.iter()
                            .map(|d| format!(
                                "{} {}",
                                d.entry.full_name(),
                                d.manifest.version_number
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                    Err(e) => lines.push(format!("{err} {e}")),
                },
                Action::Uninstall => match uninstall(&p.target) {
                    Ok(_) => lines.push(msgs.2.clone()),
                    Err(e) => lines.push(format!("{err} {e}")),
                },
                Action::Restore => match restore(&p.target) {
                    Ok(_) => lines.push(msgs.3.clone()),
                    Err(e) => lines.push(format!("{err} {e}")),
                },
            }
            *out.lock().unwrap() = Some(lines);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    /// Fits the window to the screen it is on (any resolution or scale) and puts it in the
    /// middle. Runs once, as soon as the size of the monitor is known.
    fn place_window(&mut self, ctx: &egui::Context) {
        if self.placed {
            return;
        }
        let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) else {
            return;
        };
        self.placed = true;
        let size = egui::vec2((monitor.x * 0.9).min(820.0), (monitor.y * 0.85).min(760.0));
        let size = size.max(egui::vec2(560.0, 480.0).min(monitor * 0.95));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        // The frame around the window is small next to the margin left on every side.
        let pos = ((monitor - size) * 0.5).max(egui::Vec2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos.to_pos2()));
    }

    fn poll_done(&mut self) {
        let Some(lines) = self.done_log.lock().unwrap().take() else {
            return;
        };
        self.busy = false;
        if self.log.last().is_some_and(|l| *l == self.t("working")) {
            self.log.pop();
        }
        let err = self.t("error");
        let (bad, good): (Vec<String>, Vec<String>) =
            lines.iter().cloned().partition(|l| l.starts_with(&err));
        self.record(&good, None, false);
        self.record(&bad, None, true);
        self.summary = Some(bad.is_empty());
        self.log.extend(lines);
        self.status = None;
        self.cards.clear();
        self.packs_sel_for = None;
    }

    fn header(&mut self, ui: &mut egui::Ui, rtl: bool) {
        if self.icon.is_none()
            && let Ok(img) = image_from_png(ICON_PNG)
        {
            self.icon = Some(ui.ctx().load_texture("pele-icon", img, Default::default()));
        }
        row(ui, rtl, |ui| {
            if let Some(tex) = &self.icon {
                ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(48.0, 48.0)));
            }
            let align = if rtl {
                egui::Align::Max
            } else {
                egui::Align::Min
            };
            ui.with_layout(egui::Layout::top_down(align), |ui| {
                ui.heading(self.t("title"));
                ui.label(self.t("subtitle"));
            });
        });
        wrapped_row(ui, rtl, |ui| {
            if ui
                .button(format!("{}  ▼", i18n::LANGS[self.lang].name))
                .clicked()
            {
                self.show_langs = true;
            }
            ui.menu_button(format!("{}  ▼", self.t("help")), |ui| {
                ui.hyperlink_to(self.t("help_installer"), HELP_INSTALLER_URL);
                ui.hyperlink_to(self.t("help_pele"), HELP_PELE_URL);
                ui.hyperlink_to(self.t("help_mods"), HELP_MODS_URL);
                ui.separator();
                ui.hyperlink_to(self.t("other_translations"), OTHER_TRANSLATIONS_URL);
                ui.hyperlink_to(self.t("ceni"), CENI_URL);
            });
            if ui.button(self.t("view_logs")).clicked() {
                self.show_history = true;
            }
            let label = if self.settings.muted {
                self.t("music_play")
            } else {
                self.t("music_mute")
            };
            // The music uses the synthesizer of Windows; Linux has none by default.
            if cfg!(windows) && ui.button(label).clicked() {
                self.settings.muted = !self.settings.muted;
                self.muted
                    .store(self.settings.muted, std::sync::atomic::Ordering::Relaxed);
                self.save_settings();
            }
        });
        self.update_banner(ui, rtl);
    }

    /// A new version of the installer: shown on every step, with a button that downloads it,
    /// checks it against the signed index, puts it in place of this one and opens it.
    fn update_banner(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let Some(info) = self.installer_new.clone() else {
            return;
        };
        let green = egui::Color32::from_rgb(80, 170, 90);
        wrapped_row(ui, rtl, |ui| {
            ui.colored_label(
                green,
                format!("{} {}", self.t("installer_new"), info.version),
            );
            if info.can_self_update() && self.live {
                let b = ui.add_enabled(
                    !self.busy,
                    egui::Button::new(self.t("installer_update"))
                        .fill(egui::Color32::from_rgb(40, 110, 60)),
                );
                if b.clicked() {
                    self.start_self_update(info.clone());
                }
            }
            if !info.missed(env!("CARGO_PKG_VERSION")).is_empty()
                && ui
                    .add(
                        egui::Button::new(self.t("whats_new"))
                            .fill(egui::Color32::from_rgb(40, 90, 150)),
                    )
                    .clicked()
            {
                self.show_notes = true;
            }
            ui.hyperlink_to("GitHub", INSTALLER_RELEASES_URL);
        });
    }

    /// Release notes of the new installer, inside the window: plain text from the signed index.
    fn notes_window(&mut self, ctx: &egui::Context) {
        if !self.show_notes {
            return;
        }
        let Some(info) = self.installer_new.clone() else {
            self.show_notes = false;
            return;
        };
        let (title, close) = (self.t("whats_new"), self.t("logs_close"));
        let mut done = false;
        let modal = egui::Modal::new(egui::Id::unique("notes-window")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.heading(&title);
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(380.0)
                .show(ui, |ui| {
                    ui.set_width(540.0);
                    for (n, c) in info
                        .missed(env!("CARGO_PKG_VERSION"))
                        .into_iter()
                        .enumerate()
                    {
                        if n > 0 {
                            ui.add_space(6.0);
                            ui.separator();
                        }
                        ui.heading(&c.version);
                        notes_lines(ui, &c.notes);
                    }
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(&close).clicked() {
                    done = true;
                }
                ui.hyperlink_to("GitHub", INSTALLER_RELEASES_URL);
            });
        });
        if done || modal.should_close() {
            self.show_notes = false;
        }
    }
}

/// Plain-text release notes: "## "/"### " headings in bold, "- " items with a bullet.
fn notes_lines(ui: &mut egui::Ui, notes: &str) {
    for line in notes.lines() {
        let l = line.trim_end();
        if let Some(h) = l.strip_prefix("### ").or_else(|| l.strip_prefix("## ")) {
            ui.add_space(4.0);
            ui.strong(h);
        } else if let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            ui.label(format!("•  {item}"));
        } else if l.is_empty() {
            ui.add_space(4.0);
        } else {
            ui.label(l);
        }
    }
}

impl App {
    fn start_self_update(&mut self, info: InstallerInfo) {
        let exe = match own_exe() {
            Ok(p) => p,
            Err(e) => {
                self.log.push(format!("{} {e}", self.t("error")));
                return;
            }
        };
        self.busy = true;
        self.summary = None;
        let msg = format!("{} {}", self.t("installer_updating"), info.version);
        self.record(
            &[
                format!("{} -> {}", env!("CARGO_PKG_VERSION"), info.version),
                exe.display().to_string(),
            ],
            Some(msg.clone()),
            false,
        );
        self.log.push(msg);
        begin_progress(info.file().map_or(0, |f| f.0));
        let slot = self.update_slot.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let r = download_installer(&info).and_then(|data| replace_exe(&exe, &data));
            *slot.lock().unwrap() = Some(r);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    /// The new installer is in place: open it and close this one. On failure nothing changed.
    fn poll_self_update(&mut self) {
        let Some(r) = self.update_slot.lock().unwrap().take() else {
            return;
        };
        self.busy = false;
        match r {
            Ok(()) => {
                let opened = own_exe().and_then(|exe| std::process::Command::new(exe).spawn());
                match opened {
                    Ok(_) => {
                        self.record(&[self.t("summary_ok")], None, false);
                        std::process::exit(0);
                    }
                    Err(e) => {
                        let m = format!("{} {e}", self.t("error"));
                        self.record(std::slice::from_ref(&m), None, true);
                        self.log.push(m);
                        self.summary = Some(false);
                    }
                }
            }
            Err(e) => {
                let m = format!("{} {e}", self.t("error"));
                self.record(std::slice::from_ref(&m), None, true);
                self.log.push(m);
                self.summary = Some(false);
            }
        }
    }

    /// The language window, in the middle of the screen with one flag per language,
    /// like the language screen of the game.
    fn language_window(&mut self, ctx: &egui::Context) {
        if !self.show_langs {
            return;
        }
        if self.flags.is_empty() {
            self.flags = i18n::LANGS
                .iter()
                .map(|l| {
                    let bytes = flag_bytes(l.code)?;
                    let img = image_from_png(bytes).ok()?;
                    Some(ctx.load_texture(
                        format!("flag-{}", l.code),
                        img,
                        egui::TextureOptions::LINEAR,
                    ))
                })
                .collect();
        }
        let mut chosen = self.lang;
        let title = self.t("language");
        let modal = egui::Modal::new(egui::Id::unique("language-window")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.vertical_centered(|ui| ui.heading(&title));
            ui.add_space(8.0);
            egui::Grid::new("langs")
                .num_columns(3)
                .spacing([14.0, 10.0])
                .show(ui, |ui| {
                    let shown = i18n::LANGS
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| can_show(l.code));
                    for (n, (i, l)) in shown.enumerate() {
                        let mut label = egui::RichText::new(l.name);
                        if i == chosen {
                            label = label.strong();
                        }
                        let button = match self.flags.get(i).and_then(|f| f.as_ref()) {
                            Some(tex) => egui::Button::image_and_text(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(egui::vec2(30.0, 20.0))
                                    .corner_radius(2.0),
                                label,
                            ),
                            None => egui::Button::new(label),
                        }
                        .selected(i == chosen)
                        .min_size(egui::vec2(176.0, 30.0));
                        if ui.add(button).clicked() {
                            chosen = i;
                        }
                        if n % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
        });
        let picked = chosen != self.lang;
        if picked {
            self.set_lang(chosen);
            self.settings.lang = Some(i18n::LANGS[chosen].code.to_string());
            self.save_settings();
        }
        if picked || modal.should_close() {
            self.show_langs = false;
        }
    }

    /// One mod of section 3: its icon and name, the state of its translation, the link.
    fn pack_card(
        &mut self,
        ui: &mut egui::Ui,
        rtl: bool,
        plugins: &std::path::Path,
        e: &IndexEntry,
        mod_full: &str,
        have: &Option<Option<String>>,
    ) {
        let green = egui::Color32::from_rgb(80, 170, 90);
        let amber = egui::Color32::from_rgb(220, 165, 50);
        let (name, author, variant) = pack_title(mod_full, &e.package);
        let icon = self
            .mod_icons
            .entry(plugins.join(mod_full).join("icon.png"))
            .or_insert_with_key(|path| {
                let img = image_from_png(&std::fs::read(path).ok()?).ok()?;
                let tex = egui::TextureOptions::LINEAR;
                Some(ui.ctx().load_texture(path.to_string_lossy(), img, tex))
            })
            .clone();
        let mut title = name;
        if let Some(v) = variant {
            title = format!("{title} ({v})");
        }
        let mut sub = format!("{} {}", self.t("pack_translation"), e.version);
        if !author.is_empty() {
            sub = format!("{author} · {sub}");
        }
        let (state, color) = match have {
            None => (self.t("pack_not_installed"), Some(amber)),
            Some(Some(v)) if is_newer(&e.version, v) => (
                format!("{} {v} → {}", self.t("pack_update"), e.version),
                Some(amber),
            ),
            Some(_) => (format!("{} {}", mark(true), self.t("pack_installed_same")), Some(green)),
        };
        let mut on = self.packs_sel.contains(&e.package);
        egui::Frame::group(ui.style())
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(680.0));
                row(ui, rtl, |ui| {
                    let size = egui::vec2(36.0, 36.0);
                    match &icon {
                        Some(t) => {
                            ui.add(egui::Image::new(t).fit_to_exact_size(size).corner_radius(5.0));
                        }
                        None => {
                            let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            ui.painter()
                                .rect_filled(r, 5.0, ui.visuals().widgets.inactive.bg_fill);
                        }
                    }
                    ui.add_space(4.0);
                    let align = if rtl { egui::Align::Max } else { egui::Align::Min };
                    ui.allocate_ui_with_layout(
                        egui::vec2(330.0, 36.0),
                        egui::Layout::top_down(align),
                        |ui| {
                            ui.set_min_width(330.0);
                            let text = egui::RichText::new(title).strong().size(15.0);
                            if ui.checkbox(&mut on, text).changed() {
                                if on {
                                    self.packs_sel.insert(e.package.clone());
                                } else {
                                    self.packs_sel.remove(&e.package);
                                }
                            }
                            ui.label(egui::RichText::new(sub).size(12.0).weak())
                                .on_hover_text(&e.package);
                        },
                    );
                    row(ui, !rtl, |ui| {
                        ui.hyperlink_to("GitHub", format!("{MIRROR_TREE_URL}{}", e.mod_name));
                        ui.add_space(8.0);
                        match color {
                            Some(c) => ui.colored_label(c, state),
                            None => ui.label(state),
                        };
                    });
                });
            });
    }

    /// Section 3: translation packs on GitHub for the mods in the selected place.
    fn packs_section(
        &mut self,
        ui: &mut egui::Ui,
        rtl: bool,
        sel: usize,
        mods: &HashMap<String, Option<String>>,
    ) {
        let list = match &self.index {
            None => {
                row(ui, rtl, |ui| {
                    ui.spinner();
                    ui.label(self.t("checking"));
                });
                return;
            }
            Some(Err(_)) => {
                ui.label(self.t("packs_unavailable"));
                return;
            }
            Some(Ok(list)) => list.clone(),
        };
        let rows: Vec<(IndexEntry, String, Option<Option<String>>)> = list
            .into_iter()
            .filter_map(|e| {
                let m = e.matching_mod(mods)?.to_string();
                let have = mods.get(&e.package.to_lowercase()).cloned();
                Some((e, m, have))
            })
            .collect();
        if rows.is_empty() {
            ui.label(self.t("packs_none"));
            return;
        }
        if self.packs_sel_for != Some(sel) {
            self.packs_sel = rows
                .iter()
                .filter(|(e, _, have)| match have {
                    None => true,
                    Some(v) => v
                        .as_deref()
                        .map(|v| is_newer(&e.version, v))
                        .unwrap_or(false),
                })
                .map(|(e, _, _)| e.package.clone())
                .collect();
            self.packs_sel_for = Some(sel);
        }
        ui.label(self.t("packs_intro"));
        ui.add_space(6.0);
        let mut rows = rows;
        rows.sort_by_cached_key(|(e, m, _)| {
            let (name, _, variant) = pack_title(m, &e.package);
            (name.to_lowercase(), variant)
        });
        let plugins = self.targets[sel].plugins();
        let (done, pending): (Vec<_>, Vec<_>) = rows.iter().partition(|(e, _, have)| match have {
            None => false,
            Some(v) => !v.as_deref().is_some_and(|v| is_newer(&e.version, v)),
        });
        if !pending.is_empty() {
            ui.strong(format!("{} ({})", self.t("packs_pending"), pending.len()));
            for (e, m, have) in &pending {
                self.pack_card(ui, rtl, &plugins, e, m, have);
            }
            ui.add_space(8.0);
        }
        if !done.is_empty() {
            // Folded while there is something to install, so that comes first.
            egui::CollapsingHeader::new(format!("{} ({})", self.t("packs_done"), done.len()))
                .id_salt(("packs_done", sel))
                .default_open(pending.is_empty())
                .show(ui, |ui| {
                    for (e, m, have) in &done {
                        self.pack_card(ui, rtl, &plugins, e, m, have);
                    }
                });
            ui.add_space(8.0);
        }
        let chosen: Vec<IndexEntry> = rows
            .iter()
            .filter(|(e, _, _)| self.packs_sel.contains(&e.package))
            .map(|(e, _, _)| e.clone())
            .collect();
        if ui
            .add_enabled(
                !chosen.is_empty(),
                egui::Button::new(egui::RichText::new(self.t("packs_install")).size(15.0))
                    .min_size(egui::vec2(120.0, 38.0)),
            )
            .clicked()
        {
            self.start_packs(chosen);
        }
    }
}

/// How a pack is shown: mod name, its author, and what sets this pack apart from the
/// main one of the same mod ("pt-BR", "SandGlass"), if anything.
fn pack_title(mod_full: &str, package: &str) -> (String, String, Option<String>) {
    let (author, name) = mod_full.rsplit_once('-').unwrap_or(("", mod_full));
    let norm = |v: &str| {
        v.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_lowercase()
    };
    let core = package.strip_prefix("Jaosnake-").unwrap_or(package);
    let core = core.strip_suffix("_LanguagePack").unwrap_or(core);
    let variant = if core.ends_with("_ptBR") {
        Some("pt-BR".to_string())
    } else if norm(name).contains(&norm(core)) {
        None
    } else {
        Some(core.replace('_', " "))
    };
    // "AssassinMod" and "Arsonist_Mod" read as the character's name.
    let shown = name.strip_suffix("Mod").unwrap_or(name).trim_end_matches('_');
    let shown = if shown.is_empty() { name } else { shown };
    (shown.replace('_', " "), author.to_string(), variant)
}

fn flag_bytes(code: &str) -> Option<&'static [u8]> {
    Some(match code {
        "en" => include_bytes!("../assets/flags/en.png"),
        "pt-BR" => include_bytes!("../assets/flags/pt-BR.png"),
        "pt-PT" => include_bytes!("../assets/flags/pt-PT.png"),
        "es-ES" => include_bytes!("../assets/flags/es-ES.png"),
        "es-419" => include_bytes!("../assets/flags/es-419.png"),
        "fr" => include_bytes!("../assets/flags/fr.png"),
        "it" => include_bytes!("../assets/flags/it.png"),
        "de" => include_bytes!("../assets/flags/de.png"),
        "pl" => include_bytes!("../assets/flags/pl.png"),
        "cs" => include_bytes!("../assets/flags/cs.png"),
        "tr" => include_bytes!("../assets/flags/tr.png"),
        "id" => include_bytes!("../assets/flags/id.png"),
        "vi" => include_bytes!("../assets/flags/vi.png"),
        "eo" => include_bytes!("../assets/flags/eo.png"),
        "la" => include_bytes!("../assets/flags/la.png"),
        "el" => include_bytes!("../assets/flags/el.png"),
        "ru" => include_bytes!("../assets/flags/ru.png"),
        "uk" => include_bytes!("../assets/flags/uk.png"),
        "ar" => include_bytes!("../assets/flags/ar.png"),
        "hi" => include_bytes!("../assets/flags/hi.png"),
        "th" => include_bytes!("../assets/flags/th.png"),
        "zh-CN" => include_bytes!("../assets/flags/zh-CN.png"),
        "ja" => include_bytes!("../assets/flags/ja.png"),
        "ko" => include_bytes!("../assets/flags/ko.png"),
        _ => return None,
    })
}

fn image_from_png(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let icon = eframe::icon_data::from_png_bytes(bytes).map_err(|e| e.to_string())?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

/// Number of steps of the assistant.
const STEPS: usize = 5;

/// Takes "1. " or "2) " off the front of a section title.
fn strip_num(s: &str) -> String {
    let t = s.trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &t[digits..];
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            return r.trim_start().to_string();
        }
    }
    t.to_string()
}

impl App {
    /// Status of the selected place, computed once per selection.
    fn current_status(&mut self) -> Option<&Status> {
        let sel = self.selected?;
        if self.status.as_ref().map(|s| s.0) != Some(sel) {
            self.status = Some((sel, status_of(&self.targets[sel])));
        }
        self.status.as_ref().map(|s| &s.1)
    }

    /// Installed version and "BepInEx is a link" of every place, for the cards of step 1.
    fn card_info(&mut self) -> Vec<(Option<String>, bool)> {
        if self.cards.len() != self.targets.len() {
            self.cards = self
                .targets
                .iter()
                .map(|t| {
                    (
                        installed_version(t),
                        !t.is_profile() && bepinex_is_linked(t),
                    )
                })
                .collect();
        }
        self.cards.clone()
    }

    fn short_name(&self, t: &Target) -> String {
        match t.source {
            Source::ThunderstoreModManager | Source::R2modman => t.profile.clone(),
            Source::Steam => "Steam".into(),
            Source::Epic => "Epic Games".into(),
            Source::Chosen | Source::ChosenProfile => self.t("chosen_folder"),
        }
    }

    fn source_name(&self, t: &Target) -> String {
        match t.source {
            Source::ThunderstoreModManager => "Thunderstore Mod Manager".into(),
            Source::R2modman => "r2modman".into(),
            _ => t.root.display().to_string(),
        }
    }

    /// Packs on GitHub for the mods of the selected place: entry, mod, installed version.
    fn pack_rows(
        &self,
        mods: &HashMap<String, Option<String>>,
    ) -> Option<Vec<(IndexEntry, String, Option<Option<String>>)>> {
        let list = match &self.index {
            Some(Ok(list)) => list.clone(),
            _ => return None,
        };
        Some(
            list.into_iter()
                .filter_map(|e| {
                    let m = e.matching_mod(mods)?.to_string();
                    let have = mods.get(&e.package.to_lowercase()).cloned();
                    Some((e, m, have))
                })
                .collect(),
        )
    }

    /// One line under each step in the list on the side: what was chosen there.
    fn step_summary(&mut self, i: usize) -> (String, Option<egui::Color32>) {
        let red = egui::Color32::from_rgb(220, 90, 60);
        let green = egui::Color32::from_rgb(80, 170, 90);
        match i {
            0 => match self.selected {
                Some(s) => {
                    let t = self.targets[s].clone();
                    (self.short_name(&t), None)
                }
                None => ("—".into(), None),
            },
            1 => match self.current_status() {
                Some(st) if st.linked => ("—".into(), None),
                Some(st) => {
                    let ok = DEPS.len() - st.missing.len();
                    (
                        format!("{ok} / {}", DEPS.len()),
                        Some(if ok == DEPS.len() { green } else { red }),
                    )
                }
                None => ("—".into(), None),
            },
            2 => match self.zip_source {
                ZipSource::Download => match &self.latest {
                    Some(Ok(l)) => (format!("GitHub {}", l.version), None),
                    _ => ("GitHub".into(), None),
                },
                ZipSource::Local => (
                    self.local_zip
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "ZIP".into()),
                    None,
                ),
            },
            3 => {
                let mods = self
                    .current_status()
                    .map(|s| s.mods.clone())
                    .unwrap_or_default();
                match self.pack_rows(&mods) {
                    Some(rows) if !rows.is_empty() => {
                        let n = rows
                            .iter()
                            .filter(|(e, _, _)| self.packs_sel.contains(&e.package))
                            .count();
                        (format!("{n} / {}", rows.len()), None)
                    }
                    Some(_) => ("0".into(), None),
                    None => ("…".into(), None),
                }
            }
            _ => match self.summary {
                Some(true) => (mark(true).into(), Some(green)),
                Some(false) => (mark(false).into(), Some(red)),
                None => (String::new(), None),
            },
        }
    }

    fn step_title(&self, i: usize) -> String {
        match i {
            0 => strip_num(&self.t("where")),
            1 => self.t("step_deps"),
            2 => strip_num(&self.t("file")),
            3 => self.t("step_packs"),
            _ => self.t("step_review"),
        }
    }

    /// The list of steps on the side.
    fn steps_list(&mut self, ui: &mut egui::Ui, rtl: bool) {
        ui.add_space(10.0);
        let enabled = !self.busy && self.pending.is_none();
        let accent = ui.visuals().selection.bg_fill;
        let fix = |s: String| s;
        for i in 0..STEPS {
            let title = fix(self.step_title(i));
            let (sum, color) = self.step_summary(i);
            let sum = fix(sum);
            let current = i == self.step;
            let w = ui.available_width();
            let frame = egui::Frame::new()
                .fill(if current {
                    accent.gamma_multiply(0.35)
                } else {
                    egui::Color32::TRANSPARENT
                })
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 6));
            let r = frame
                .show(ui, |ui| {
                    ui.set_width(w - 16.0);
                    row(ui, rtl, |ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                        let p = ui.painter();
                        if current {
                            p.circle_filled(rect.center(), 12.0, accent);
                        } else {
                            p.circle_stroke(
                                rect.center(),
                                11.5,
                                ui.visuals().widgets.inactive.fg_stroke,
                            );
                        }
                        let num_color = if current {
                            egui::Color32::WHITE
                        } else {
                            ui.visuals().text_color()
                        };
                        p.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            (i + 1).to_string(),
                            egui::FontId::proportional(13.0),
                            num_color,
                        );
                        let align = if rtl {
                            egui::Align::Max
                        } else {
                            egui::Align::Min
                        };
                        ui.with_layout(egui::Layout::top_down(align), |ui| {
                            let t = egui::RichText::new(title).size(14.0);
                            ui.add(egui::Label::new(if current { t.strong() } else { t }).wrap());
                            if !sum.is_empty() {
                                let s = egui::RichText::new(sum).size(12.0);
                                ui.add(
                                    egui::Label::new(match color {
                                        Some(c) => s.color(c),
                                        None => s.weak(),
                                    })
                                    .truncate(),
                                );
                            }
                        });
                    });
                })
                .response
                .interact(egui::Sense::click());
            if enabled && r.clicked() {
                self.step = i;
            }
            ui.add_space(2.0);
        }
    }

    fn step_heading(&self, ui: &mut egui::Ui, rtl: bool) {
        let t = self.step_title(self.step);
        let _ = rtl;
        ui.heading(t);
        ui.add_space(6.0);
    }

    /// Step 1: one card per profile or game folder.
    fn step_where(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let red = egui::Color32::from_rgb(220, 90, 60);
        let green = egui::Color32::from_rgb(80, 170, 90);
        if self.targets.is_empty() {
            ui.label(self.t("none_found"));
        }
        let info = self.card_info();
        let before = self.selected;
        let gap = ui.spacing().item_spacing.x;
        let w = ((ui.available_width() - gap) / 2.0).floor();
        let fix = |s: String| s;
        let accent = ui.visuals().selection.bg_fill;
        let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
        let mut i = 0;
        while i < self.targets.len() {
            row(ui, rtl, |ui| {
                for j in i..(i + 2).min(self.targets.len()) {
                    let t = self.targets[j].clone();
                    let chosen = self.selected == Some(j);
                    let (version, linked) = info.get(j).cloned().unwrap_or((None, false));
                    let name = fix(self.short_name(&t));
                    let source = fix(self.source_name(&t));
                    let (state, color) = if linked {
                        (self.t("linked_folder"), red)
                    } else {
                        match version {
                            Some(v) => (format!("P.E.L.E {v}"), green),
                            None => (self.t("not_installed"), ui.visuals().weak_text_color()),
                        }
                    };
                    let state = fix(state);
                    let frame = egui::Frame::new()
                        .stroke(if chosen {
                            egui::Stroke::new(2.0, accent)
                        } else {
                            egui::Stroke::new(1.0, border)
                        })
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(10, 8));
                    let r = frame
                        .show(ui, |ui| {
                            ui.set_width(w - 24.0);
                            let align = if rtl {
                                egui::Align::Max
                            } else {
                                egui::Align::Min
                            };
                            ui.with_layout(egui::Layout::top_down(align), |ui| {
                                ui.add(
                                    egui::Label::new(egui::RichText::new(name).strong().size(15.0))
                                        .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(egui::RichText::new(source).weak().size(12.0))
                                        .truncate(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(state).color(color).size(12.0),
                                    )
                                    .wrap(),
                                );
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if r.clicked() {
                        self.selected = Some(j);
                    }
                }
            });
            i += 2;
        }
        ui.add_space(6.0);
        row(ui, rtl, |ui| {
            if ui.button(self.t("choose_folder")).clicked() {
                self.choose_folder();
            }
            if let Some(i) = self.selected
                && ui.button(self.t("open_profile")).clicked()
            {
                open_folder(&self.targets[i].root);
            }
            if ui.button(self.t("refresh")).clicked() {
                self.refresh();
            }
        });
        if self.selected != before {
            self.settings.target = self
                .selected
                .map(|i| self.targets[i].root.to_string_lossy().into_owned());
            self.save_settings();
        }
        let is_profile = self
            .selected
            .map(|i| self.targets[i].is_profile())
            .unwrap_or(false);
        let lines: Vec<(String, Option<egui::Color32>)> = match self.current_status() {
            Some(st) if st.linked => vec![(String::new(), None)],
            Some(st) => {
                let mut v = Vec::new();
                if !st.has_bepinex && !is_profile {
                    v.push((String::from("no_bepinex"), Some(red)));
                }
                v
            }
            None => Vec::new(),
        };
        for (k, c) in lines {
            if k == "no_bepinex" {
                ui.colored_label(c.unwrap(), self.t("no_bepinex"));
            }
        }
        // Proton only loads BepInEx from the game folder with this option; r2modman sets it
        // by itself for its profiles.
        if cfg!(not(windows)) && self.selected.is_some() && !is_profile {
            ui.add_space(6.0);
            ui.label(self.t("proton_hint"));
            row(ui, rtl, |ui| {
                ui.monospace(PROTON_OPTION);
                if ui.small_button(self.t("logs_copy")).clicked() {
                    ui.ctx().copy_text(PROTON_OPTION.to_string());
                }
            });
        }
    }

    /// Step 2: the five dependencies, installed or not.
    fn step_deps(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let red = egui::Color32::from_rgb(220, 90, 60);
        let green = egui::Color32::from_rgb(80, 170, 90);
        let is_profile = self
            .selected
            .map(|i| self.targets[i].is_profile())
            .unwrap_or(false);
        let Some(st) = self.current_status() else {
            ui.label(self.t("none_found"));
            return;
        };
        if st.linked {
            ui.colored_label(red, self.t("linked_folder"));
            return;
        }
        let missing: Vec<&'static str> = st.missing.iter().map(|d| d.name).collect();
        for d in DEPS {
            let ok = !missing.contains(&d.name);
            row(ui, rtl, |ui| {
                ui.label(
                    egui::RichText::new(mark(ok))
                        .color(if ok { green } else { red })
                        .size(15.0),
                );
                ui.hyperlink_to(egui::RichText::new(d.name).size(14.0), d.url);
                if !ok && is_profile && ui.small_button(self.t("install_with_manager")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(d.manager_url()));
                }
            });
        }
        ui.add_space(8.0);
        if missing.is_empty() {
            ui.colored_label(green, self.t("deps_ok"));
        } else {
            ui.colored_label(red, self.t("deps_missing"));
            if !self.deps.is_empty()
                && !self.busy
                && big_button(ui, self.t("install_deps"), true).clicked()
            {
                self.start_deps();
            }
        }
    }

    /// Step 3: where the P.E.L.E ZIP comes from.
    fn step_file(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let green = egui::Color32::from_rgb(80, 170, 90);
        let installed = self.current_status().and_then(|s| s.version.clone());
        let t_dl = self.t("download_latest");
        let t_local = self.t("use_local");
        let t_choose = self.t("choose_zip");
        ui.radio_value(&mut self.zip_source, ZipSource::Download, t_dl);
        if self.zip_source == ZipSource::Download {
            match &self.latest {
                None => {
                    ui.weak(self.t("checking"));
                }
                Some(Err(_)) => {
                    ui.weak(self.t("latest_unavailable"));
                }
                Some(Ok(l)) => {
                    ui.label(format!("{} {}", self.t("latest_on_github"), l.version));
                    match &installed {
                        Some(v) if is_newer(&l.version, v) => {
                            ui.colored_label(
                                green,
                                format!("{} {v} → {}", self.t("update_available"), l.version),
                            );
                        }
                        Some(v) if v == &l.version => {
                            ui.weak(self.t("up_to_date"));
                        }
                        _ => {}
                    }
                }
            }
        }
        ui.add_space(4.0);
        row(ui, rtl, |ui| {
            ui.radio_value(&mut self.zip_source, ZipSource::Local, t_local);
            if self.zip_source == ZipSource::Local && ui.button(t_choose).clicked() {
                self.local_zip = rfd::FileDialog::new()
                    .add_filter("ZIP", &["zip"])
                    .pick_file();
            }
        });
        if let (ZipSource::Local, Some(p)) = (&self.zip_source, &self.local_zip) {
            ui.label(p.display().to_string());
        }
    }

    /// Step 5: what will be done, and the buttons.
    fn step_review(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let red = egui::Color32::from_rgb(220, 90, 60);
        let green = egui::Color32::from_rgb(80, 170, 90);
        let fix = |s: String| s;
        for i in 0..STEPS - 1 {
            let (mut sum, color) = self.step_summary(i);
            if i == 0
                && let Some(sel) = self.selected
            {
                sum = self.label(&self.targets[sel]);
            }
            let title = self.step_title(i);
            row(ui, rtl, |ui| {
                ui.label(fix(format!("{title}:")));
                let s = egui::RichText::new(fix(sum)).strong();
                ui.label(match color {
                    Some(c) => s.color(c),
                    None => s,
                });
            });
        }
        ui.add_space(10.0);
        // The four buttons share one width, the widest label's, so the rows line up.
        let names = [
            self.t("install"),
            self.t("uninstall"),
            self.t("restore"),
            self.t("verify"),
        ];
        let bw = names
            .iter()
            .map(|n| big_button_width(ui, n))
            .fold(120.0_f32, f32::max);
        ui.weak(self.t("other_actions"));
        let four = 4.0 * bw + 3.0 * ui.spacing().item_spacing.x <= ui.available_width();
        // One row of four, or two rows of two when the labels are long.
        let actions: [fn(&mut Self); 4] = [
            Self::start_install,
            Self::ask_uninstall,
            Self::ask_restore,
            Self::start_verify,
        ];
        let per_row = if four { 4 } else { 2 };
        for start in (0..4).step_by(per_row) {
            row(ui, rtl, |ui| {
                for i in start..start + per_row {
                    if big_button_w(ui, names[i].clone(), false, bw).clicked() {
                        actions[i](self);
                    }
                }
            });
        }
        match self.summary {
            Some(true) => {
                ui.colored_label(green, egui::RichText::new(self.t("summary_ok")).strong());
            }
            Some(false) => {
                ui.colored_label(red, egui::RichText::new(self.t("summary_fail")).strong());
            }
            None => {}
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.fonts_for != Some(self.lang) {
            install_fonts(&ctx, i18n::LANGS[self.lang].code);
            self.fonts_for = Some(self.lang);
        }
        self.start_checks(&ctx);
        self.poll_checks();
        self.poll_self_update();
        self.ctx = Some(ctx.clone());
        self.place_window(&ctx);
        self.poll_worker();
        self.poll_done();
        if self.busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let rtl = i18n::LANGS[self.lang].rtl;
        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(6.0);
            self.header(ui, rtl);
            ui.add_space(4.0);
        });
        egui::Panel::bottom("support").show(ui, |ui| {
            ui.add_space(6.0);
            wrapped_row(ui, rtl, |ui| {
                ui.label(self.t("kofi_text"));
                let button = egui::Button::new(
                    egui::RichText::new(self.t("kofi_button"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(egui::Color32::from_rgb(0x29, 0xab, 0xe0))
                .corner_radius(6.0);
                if ui.add(button).on_hover_text(KOFI_URL).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(KOFI_URL));
                }
                ui.separator();
                ui.label(self.t("bug_text"));
                let bug = egui::Button::new(
                    egui::RichText::new(self.t("bug_button"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(egui::Color32::from_rgb(0xd0, 0x5a, 0x3c))
                .corner_radius(6.0);
                if ui.add(bug).on_hover_text(ISSUES_NEW_URL).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(bug_report_url()));
                }
                ui.separator();
                ui.small(format!("v{VERSION} · MIT ·"));
                ui.hyperlink_to(egui::RichText::new("GitHub").small(), REPO_URL);
            });
            ui.add_space(6.0);
        });
        let enabled = !self.busy && self.pending.is_none();
        egui::Panel::bottom("nav").show(ui, |ui| {
            ui.add_space(6.0);
            // Next sits at the far end (right, or left in right-to-left languages), Back before it.
            let layout = if rtl {
                egui::Layout::left_to_right(egui::Align::Center)
            } else {
                egui::Layout::right_to_left(egui::Align::Center)
            };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 38.0), layout, |ui| {
                // On the last step the main button installs everything.
                let last = self.step + 1 == STEPS;
                let main = if last {
                    self.t("install_all")
                } else {
                    self.t("next")
                };
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(
                            egui::RichText::new(main)
                                .size(15.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(egui::Color32::from_rgb(52, 120, 190))
                        .min_size(egui::vec2(120.0, 36.0)),
                    )
                    .clicked()
                {
                    if last {
                        self.start_all();
                    } else {
                        self.step += 1;
                    }
                }
                if self.step > 0
                    && ui
                        .add_enabled(
                            enabled,
                            egui::Button::new(egui::RichText::new(self.t("back")).size(15.0))
                                .min_size(egui::vec2(120.0, 36.0)),
                        )
                        .clicked()
                {
                    self.step -= 1;
                }
            });
            ui.add_space(6.0);
        });
        self.language_window(&ctx);
        self.history_window(&ctx);
        self.notes_window(&ctx);
        let side = if rtl {
            egui::Panel::right("steps")
        } else {
            egui::Panel::left("steps")
        };
        side.resizable(false).exact_size(210.0).show(ui, |ui| {
            self.steps_list(ui, rtl);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("page")
                .auto_shrink([false, false])
                // Only the wheel and the bar scroll: drag-to-scroll can swallow clicks on buttons.
                .scroll_source(
                    egui::scroll_area::ScrollSource::MOUSE_WHEEL
                        | egui::scroll_area::ScrollSource::SCROLL_BAR,
                )
                .show(ui, |ui| {
                    let align = if rtl {
                        egui::Align::Max
                    } else {
                        egui::Align::Min
                    };
                    ui.with_layout(egui::Layout::top_down(align), |ui| {
                        ui.add_space(6.0);
                        self.step_heading(ui, rtl);
                        ui.add_enabled_ui(enabled, |ui| match self.step {
                            0 => self.step_where(ui, rtl),
                            1 => self.step_deps(ui, rtl),
                            2 => self.step_file(ui, rtl),
                            3 => {
                                let linked =
                                    self.current_status().map(|s| s.linked).unwrap_or(true);
                                let mods = self
                                    .current_status()
                                    .map(|s| s.mods.clone())
                                    .unwrap_or_default();
                                match (self.selected, linked) {
                                    (Some(sel), false) => self.packs_section(ui, rtl, sel, &mods),
                                    _ => {
                                        ui.label(self.t("none_found"));
                                    }
                                }
                            }
                            _ => self.step_review(ui, rtl),
                        });

                        if self.busy {
                            ui.add_space(8.0);
                            row(ui, rtl, |ui| {
                                ui.spinner();
                                ui.label(self.t("working"));
                            });
                            let (done, total) = progress();
                            if total > 0 {
                                let mb = |b: u64| b as f64 / 1_048_576.0;
                                ui.add(
                                    egui::ProgressBar::new((done as f32 / total as f32).min(1.0))
                                        .text(format!("{:.1} / {:.1} MB", mb(done), mb(total))),
                                );
                            }
                        }

                        if !self.log.is_empty() {
                            ui.add_space(8.0);
                            ui.separator();
                        }
                        let grew = self.log.len() != self.log_seen;
                        self.log_seen = self.log.len();
                        for (i, l) in self.log.iter().enumerate() {
                            let r = ui.label(if rtl { i18n::rtl_fix(l) } else { l.clone() });
                            if grew && i + 1 == self.log.len() {
                                r.scroll_to_me(Some(egui::Align::BOTTOM));
                            }
                        }
                    });
                });
        });
    }
}

#[cfg(windows)]
unsafe extern "system" {
    fn SetDefaultDllDirectories(flags: u32) -> i32;
    fn GetLocalTime(t: *mut [u16; 8]);
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sec: *const u8,
        disposition: u32,
        flags: u32,
        template: isize,
    ) -> isize;
    fn GetFileSizeEx(file: isize, size: *mut i64) -> i32;
    fn CreateFileMappingW(
        file: isize,
        sec: *const u8,
        protect: u32,
        high: u32,
        low: u32,
        name: *const u16,
    ) -> isize;
    fn MapViewOfFile(map: isize, access: u32, high: u32, low: u32, bytes: usize) -> *const u8;
    fn CloseHandle(h: isize) -> i32;
}

/// Folder of the log files: one file per run of the installer.
fn logs_dir() -> Option<PathBuf> {
    backups_root().parent().map(|d| d.join("logs"))
}

/// Creates this run's log file, named day-month-year + "_" + 8 random letters and digits
/// (06122026_k3x9m2qa.log), so no file is ever reused. The first line holds the date and
/// time; the second the program and its version.
fn new_log_file(first_line: &str, title: &str) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let dir = logs_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    // first_line is "# YYYY-MM-DD HH:MM:SS"
    let day = {
        let d = first_line
            .trim_start_matches("# ")
            .get(..10)
            .unwrap_or("0000-00-00");
        let mut p = d.split('-');
        let (y, m, dd) = (
            p.next().unwrap_or("0000"),
            p.next().unwrap_or("00"),
            p.next().unwrap_or("00"),
        );
        format!("{dd}{m}{y}")
    };
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for round in 0u32..20 {
        let h = Sha256::digest(format!("{seed}-{}-{round}", std::process::id()).as_bytes());
        let name: String = h
            .iter()
            .take(8)
            .map(|b| b"abcdefghijklmnopqrstuvwxyz0123456789"[*b as usize % 36] as char)
            .collect();
        let path = dir.join(format!("{day}_{name}.log"));
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            use std::io::Write;
            let _ = writeln!(f, "{first_line}");
            let _ = writeln!(
                f,
                "P.E.L.E Installer {} - {title}",
                env!("CARGO_PKG_VERSION")
            );
            return Some(path);
        }
    }
    None
}

/// "2026-12-06 15:04:05", in the local time of the PC.
fn local_time_stamp() -> String {
    #[cfg(windows)]
    {
        let mut t = [0u16; 8]; // year, month, weekday, day, hour, minute, second, ms
        unsafe { GetLocalTime(&mut t) };
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            t[0], t[1], t[3], t[4], t[5], t[6]
        )
    }
    #[cfg(not(windows))]
    {
        // SAFETY: localtime_r only writes into `t`, which is ours.
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut t: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut t).is_null() {
                return String::new();
            }
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                t.tm_year + 1900,
                t.tm_mon + 1,
                t.tm_mday,
                t.tm_hour,
                t.tm_min,
                t.tm_sec
            )
        }
    }
}

fn main() -> eframe::Result {
    // DLLs loaded later (graphics drivers, system libraries) come only from System32,
    // never from the folder the installer was downloaded to.
    #[cfg(windows)]
    unsafe {
        SetDefaultDllDirectories(0x0000_0800);
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([820.0, 760.0])
        .with_min_inner_size([560.0, 480.0])
        .with_title("P.E.L.E Installer");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "P.E.L.E Installer",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    fn harness() -> Harness<'static, App> {
        let mut app = App::build(false);
        app.set_lang(0);
        Harness::builder()
            .with_size(egui::vec2(820.0, 760.0))
            .build_ui_state(|ui, app: &mut App| app.draw(ui), app)
    }

    #[test]
    fn language_button_opens_the_grid_and_changes_language() {
        let mut h = harness();
        h.run();
        h.get_by_label("English  ▼").click();
        h.run();
        assert!(h.state().show_langs);
        h.get_by_label("Português (Brasil)").click();
        h.run();
        assert_eq!(i18n::LANGS[h.state().lang].code, "pt-BR");
        assert!(!h.state().show_langs);
        if !can_show("ja") {
            return;
        }
        h.get_by_label("Português (Brasil)  ▼").click();
        h.run();
        h.get_by_label("日本語").click();
        h.run();
        assert_eq!(i18n::LANGS[h.state().lang].code, "ja");
    }

    #[test]
    fn support_bar_has_the_kofi_button() {
        let mut h = harness();
        h.run();
        h.get_by_label("Support on Ko-fi").click();
        h.step();
        let opened = h
            .output()
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, egui::OutputCommand::OpenUrl(u) if u.url == KOFI_URL));
        assert!(opened, "the Ko-fi button must open {KOFI_URL}");
        h.state_mut().set_lang(1);
        h.run();
        h.run();
        h.get_by_label("Apoiar no Ko-fi");
    }

    #[test]
    fn bug_button_opens_a_new_github_issue() {
        let mut h = harness();
        h.run();
        h.get_by_label("Report on GitHub").click();
        h.step();
        let url = h
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|c| match c {
                egui::OutputCommand::OpenUrl(u) => Some(u.url.clone()),
                _ => None,
            })
            .expect("the bug button must open a URL");
        assert!(
            url.starts_with(&format!("{ISSUES_NEW_URL}?title=")),
            "{url}"
        );
        assert!(url.contains(&url_encode(VERSION)), "{url}");
        // Nothing from this PC goes in the URL.
        for bad in ["%3A%5C", "Users", "AppData", "profiles"] {
            assert!(!url.contains(bad), "{bad} in {url}");
        }
    }

    #[test]
    fn every_language_can_be_picked() {
        let mut h = harness();
        h.state_mut().set_lang(1);
        for i in (0..i18n::LANGS.len()).filter(|&i| i != 1 && can_show(i18n::LANGS[i].code)) {
            h.run();
            let current = format!("{}  ▼", i18n::LANGS[h.state().lang].name);
            h.get_by_label(&current).click();
            h.run();
            h.get_all_by_label(i18n::LANGS[i].name)
                .last()
                .unwrap()
                .click();
            h.run();
            assert_eq!(h.state().lang, i, "{}", i18n::LANGS[i].code);
        }
    }

    /// A game folder in a temporary place with BepInEx and the given plugin folders.
    fn fake_game(name: &str, plugin_dirs: &[(&str, Option<&str>)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("pele-installer-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plugins = root.join("BepInEx").join("plugins");
        for (d, v) in plugin_dirs {
            std::fs::create_dir_all(plugins.join(d)).unwrap();
            if let Some(v) = v {
                std::fs::write(
                    plugins.join(d).join("manifest.json"),
                    format!("{{\"name\":\"x\",\"version_number\":\"{v}\"}}"),
                )
                .unwrap();
            }
        }
        root
    }

    fn entry(mod_name: &str, package: &str, version: &str) -> IndexEntry {
        IndexEntry {
            mod_name: mod_name.into(),
            package: package.into(),
            version: version.into(),
            file: format!("{mod_name}/{package}-{version}.zip"),
            sha256: "00".into(),
            size: 1,
            code: false,
            for_mods: vec![mod_name.into()],
        }
    }

    #[test]
    fn pack_titles_are_readable() {
        let t = pack_title("Gobo-The_Helldiver", "Jaosnake-The_Helldiver_LanguagePack");
        assert_eq!(t, ("The Helldiver".into(), "Gobo".into(), None));
        let variant = |m, p| pack_title(m, p).2;
        assert_eq!(variant("HasteReapr-AssassinMod", "Jaosnake-Assassin_LanguagePack"), None);
        assert_eq!(
            variant("SandsweptTeam-Sandswept", "Jaosnake-Sandswept_ptBR_LanguagePack"),
            Some("pt-BR".into())
        );
        assert_eq!(
            variant("SandsweptTeam-Sandswept", "Jaosnake-SandGlass"),
            Some("SandGlass".into())
        );
    }

    #[test]
    fn packs_section_shows_only_packs_for_installed_mods() {
        let root = fake_game(
            "packs",
            &[
                ("Foo-Bar", Some("2.0.0")),
                ("Jaosnake-Old_LanguagePack", Some("1.0.0")),
                ("Some-Old", None),
            ],
        );
        let mut h = harness();
        {
            let app = h.state_mut();
            app.targets = vec![Target {
                source: Source::Chosen,
                profile: String::new(),
                root: root.clone(),
            }];
            app.selected = Some(0);
            app.step = 3;
            app.index = Some(Ok(vec![
                entry("Foo-Bar", "Jaosnake-Bar_LanguagePack", "1.0.4"),
                entry("Some-Old", "Jaosnake-Old_LanguagePack", "1.0.1"),
                entry("Not-Here", "Jaosnake-Missing_LanguagePack", "1.0.0"),
            ]));
        }
        h.run();
        h.get_by_label("Bar");
        h.get_by_label("Old");
        h.get_by_label("update: 1.0.0 → 1.0.1");
        assert!(h.query_by_label_contains("Here").is_none());
        let sel = &h.state().packs_sel;
        assert!(
            sel.contains("Jaosnake-Bar_LanguagePack") && sel.contains("Jaosnake-Old_LanguagePack")
        );
        h.get_by_label("Bar").click();
        h.run();
        assert!(!h.state().packs_sel.contains("Jaosnake-Bar_LanguagePack"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn install_all_refuses_when_dependencies_are_missing_and_not_in_the_index() {
        let root = std::env::temp_dir().join(format!("pele-main-nodeps-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut h = harness();
        {
            let app = h.state_mut();
            app.targets = vec![Target {
                source: Source::ChosenProfile,
                profile: "x".into(),
                root: root.clone(),
            }];
            app.selected = Some(0);
            app.deps = Vec::new();
            app.start_all();
            assert!(!app.busy, "nothing starts");
            assert_eq!(app.summary, Some(false));
            assert!(
                app.log.iter().any(|l| l.contains("BepInExPack")),
                "the missing ones are named"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn whats_new_opens_the_release_notes_inside_the_window() {
        let mut h = harness();
        h.state_mut().installer_new = Some(InstallerInfo {
            version: "9.9.9".into(),
            size: None,
            sha256: None,
            linux: None,
            changes: vec![
                VersionNotes {
                    version: "9.9.9".into(),
                    notes: "### Added
- Something new"
                        .into(),
                },
                VersionNotes {
                    version: "9.9.8".into(),
                    notes: "- Skipped too".into(),
                },
                VersionNotes {
                    version: "0.0.1".into(),
                    notes: "- Already had it".into(),
                },
            ],
        });
        h.run();
        h.get_by_label("A new version of this installer is available: 9.9.9");
        assert!(
            h.query_by_label("Update the installer").is_none(),
            "no SHA-256 in the index: only the link"
        );
        h.get_by_label("What's new").click();
        h.run();
        assert!(h.state().show_notes);
        h.get_by_label("9.9.9");
        h.get_by_label("•  Something new");
        h.get_by_label("•  Skipped too");
        assert!(
            h.query_by_label("•  Already had it").is_none(),
            "older versions are not shown"
        );
        h.get_by_label("Close").click();
        h.run();
        assert!(!h.state().show_notes);
    }

    #[test]
    fn next_back_and_the_step_list_move_between_steps() {
        let mut h = harness();
        h.run();
        h.get_by_label("Next").click();
        h.run();
        assert_eq!(h.state().step, 1);
        h.get_by_label("Back").click();
        h.run();
        assert_eq!(h.state().step, 0);
        h.get_by_label("Review and install").click();
        h.run();
        assert_eq!(h.state().step, 4);
        assert!(
            h.query_by_label("Next").is_none(),
            "the last step has no Next"
        );
        assert_eq!(
            h.get_all_by_label("Install everything").count(),
            1,
            "only in the footer"
        );
    }

    #[test]
    fn arabic_runs_right_to_left_without_errors() {
        let mut h = harness();
        let ar = i18n::LANGS.iter().position(|l| l.code == "ar").unwrap();
        h.state_mut().set_lang(ar);
        h.run();
        h.run();
        let kofi = h.state().t("kofi_button");
        h.get_by_label(&kofi);
    }

    #[cfg(not(windows))]
    #[test]
    fn picks_a_plain_font_and_skips_variations() {
        let l = "/f/NotoSerifThai-Regular.ttf\t0\tNoto Serif Thai\tRegular\n\
                 /f/NotoSansThai-Bold.ttf\t0\tNoto Sans Thai\tBold\n\
                 /f/NotoSansThai-VF.ttf\t131072\tNoto Sans Thai\tRegular\n\
                 /f/NotoSansThai-Regular.ttf\t0\tNoto Sans Thai\tRegular\n\
                 /f/old.pcf.gz\t0\tNoto Sans Thai\tRegular\n";
        assert_eq!(
            linux_fonts::best(l),
            Some((PathBuf::from("/f/NotoSansThai-Regular.ttf"), 0))
        );
        assert_eq!(linux_fonts::best(""), None);
    }

    /// The system fonts loaded at run time cover every character of every language offered.
    #[test]
    fn windows_fonts_cover_every_language() {
        let mut h = harness();
        let mut missing = Vec::new();
        let offered = || (0..i18n::LANGS.len()).filter(|&i| can_show(i18n::LANGS[i].code));
        if cfg!(windows) {
            assert_eq!(offered().count(), i18n::LANGS.len());
        }
        for i in offered() {
            h.state_mut().set_lang(i);
            h.run();
            h.run();
            let mut texts: Vec<String> = i18n::KEYS.iter().map(|k| h.state().t(k)).collect();
            texts.extend(offered().map(|j| i18n::LANGS[j].name.to_string()));
            // Symbols written in the code itself.
            texts.push(format!("▼ {} {} → — … · •", mark(true), mark(false)));
            let font = egui::FontId::proportional(14.0);
            h.ctx.fonts_mut(|f| {
                for t in &texts {
                    for c in t.chars().filter(|c| !c.is_whitespace()) {
                        if !f.has_glyph(&font, c) {
                            missing.push(format!("{} U+{:04X}", i18n::LANGS[i].code, c as u32));
                        }
                    }
                }
            });
        }
        missing.dedup();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
