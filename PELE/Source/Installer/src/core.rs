//! Installer logic: finding install targets, checking dependencies, installing,
//! uninstalling and restoring P.E.L.E. No network access here except `fetch_latest`
//! and `download`, which only read from GitHub.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const PACKAGE_FOLDER: &str = "Jaosnake-PELE";
pub const PACKAGE_NAME: &str = "Jaosnake-PELE";
pub const LATEST_URL: &str = "https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/mods/PELE/latest.json";
pub const FILES_BASE_URL: &str =
    "https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/mods/PELE/";
pub const GAME_EXE: &str = "Risk of Rain 2.exe";
/// List of the translation packs mirrored on GitHub, with SHA-256 and size of each ZIP.
pub const INDEX_URL: &str =
    "https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/mods/index.json";
pub const MIRROR_TREE_URL: &str =
    "https://github.com/Jaosnake/ror2-multi-language-pack/tree/main/mods/";
/// Backups kept per place and package; older ones are deleted.
pub const KEEP_BACKUPS: usize = 5;

/// Public half of the key that signs `index.json` and `latest.json`. The private half stays
/// with the maintainer and is never in a repository, so changing a file on GitHub is not enough
/// to make the installer accept it.
pub const PUBLIC_KEY_HEX: &str = "8d2bd6f6070e356325a69f1d72cf273d970d2560509cce448526391434f1fb82";

// ---------------------------------------------------------------- targets

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    // Only for Windows.
    #[cfg_attr(not(windows), allow(dead_code))]
    ThunderstoreModManager,
    R2modman,
    Steam,
    Epic,
    Chosen,
    /// A profile folder picked by hand (a mod manager with another data folder).
    ChosenProfile,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub source: Source,
    /// Profile name, or empty for a game folder.
    pub profile: String,
    /// Folder that contains `BepInEx` (profile folder or game folder).
    pub root: PathBuf,
}

impl Target {
    pub fn is_profile(&self) -> bool {
        matches!(
            self.source,
            Source::ThunderstoreModManager | Source::R2modman | Source::ChosenProfile
        )
    }
    pub fn plugins(&self) -> PathBuf {
        self.root.join("BepInEx").join("plugins")
    }
    pub fn package_dir(&self) -> PathBuf {
        self.dir_of(PACKAGE_FOLDER)
    }
    pub fn dir_of(&self, folder: &str) -> PathBuf {
        self.plugins().join(folder)
    }
    pub fn mods_yml(&self) -> PathBuf {
        self.root.join("mods.yml")
    }
}

fn profiles_in(dir: &Path, source: Source, out: &mut Vec<Target>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut v: Vec<Target> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| Target {
            source: source.clone(),
            profile: e.file_name().to_string_lossy().into_owned(),
            root: e.path(),
        })
        .collect();
    v.sort_by_key(|t| t.profile.to_lowercase());
    out.extend(v);
}

/// A mod manager profile: has BepInEx and the manager's mods.yml.
pub fn is_profile_folder(p: &Path) -> bool {
    p.join("BepInEx").is_dir() && p.join("mods.yml").is_file()
}

/// Folders that hold a game copy (the exe must be there).
pub fn is_game_folder(p: &Path) -> bool {
    p.join(GAME_EXE).is_file()
}

/// The player's home folder.
#[cfg(not(windows))]
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| ".".into())
}

/// A folder given by an XDG variable, or its usual place in the home folder.
#[cfg(not(windows))]
fn xdg_dir(var: &str, usual: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(usual))
}

/// Where Steam may be on Linux: the usual places, Flatpak and Snap.
#[cfg(not(windows))]
fn steam_roots(home: &Path) -> Vec<PathBuf> {
    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/root",
        ".steam/debian-installation",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ".var/app/com.valvesoftware.Steam/data/Steam",
        "snap/steam/common/.local/share/Steam",
    ]
    .iter()
    .map(|p| home.join(p))
    .filter(|p| p.is_dir())
    .collect()
}

/// r2modman's profiles on Linux: the settings folder of the player and, for a Flatpak
/// install, the settings folder of each Flatpak program.
#[cfg(not(windows))]
fn r2modman_profile_dirs(config: &Path, home: &Path) -> Vec<PathBuf> {
    let mut configs = vec![config.to_path_buf()];
    if let Ok(rd) = fs::read_dir(home.join(".var").join("app")) {
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("config")).collect();
        v.sort();
        configs.extend(v);
    }
    configs
        .iter()
        .map(|c| {
            c.join("r2modmanPlus-local")
                .join("RiskOfRain2")
                .join("profiles")
        })
        .filter(|p| p.is_dir())
        .collect()
}

fn steam_libraries() -> Vec<PathBuf> {
    let mut libs = Vec::new();
    #[cfg(not(windows))]
    for r in steam_roots(&home()) {
        libs.push(r.clone());
        if let Ok(txt) = fs::read_to_string(r.join("steamapps").join("libraryfolders.vdf")) {
            libs.extend(parse_library_folders(&txt));
        }
    }
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::*;
        let mut roots: Vec<String> = Vec::new();
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam")
            && let Ok(p) = k.get_value::<String, _>("SteamPath")
        {
            roots.push(p);
        }
        for key in [
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            "SOFTWARE\\Valve\\Steam",
        ] {
            if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key)
                && let Ok(p) = k.get_value::<String, _>("InstallPath")
            {
                roots.push(p);
            }
        }
        for r in roots {
            let r = PathBuf::from(r);
            libs.push(r.clone());
            if let Ok(txt) = fs::read_to_string(r.join("steamapps").join("libraryfolders.vdf")) {
                libs.extend(parse_library_folders(&txt));
            }
        }
    }
    libs
}

/// Reads the `"path"  "X:\\..."` lines of Steam's libraryfolders.vdf.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|l| {
            let parts: Vec<&str> = l.split('"').collect();
            // ["\t\t", "path", "\t\t", "D:\\\\Games", ""]
            if parts.len() >= 4 && parts[1] == "path" {
                Some(PathBuf::from(parts[3].replace("\\\\", "\\")))
            } else {
                None
            }
        })
        .collect()
}

fn epic_games() -> Vec<PathBuf> {
    let dir =
        PathBuf::from(std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into()))
            .join("Epic")
            .join("EpicGamesLauncher")
            .join("Data")
            .join("Manifests");
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) != Some("item") {
            continue;
        }
        let Ok(txt) = fs::read_to_string(e.path()) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else {
            continue;
        };
        if let Some(loc) = v.get("InstallLocation").and_then(|x| x.as_str()) {
            let p = PathBuf::from(loc);
            if is_game_folder(&p) {
                out.push(p);
            }
        }
    }
    out
}

pub fn find_targets() -> Vec<Target> {
    let mut out = Vec::new();
    #[cfg(not(windows))]
    for dir in r2modman_profile_dirs(&xdg_dir("XDG_CONFIG_HOME", ".config"), &home()) {
        profiles_in(&dir, Source::R2modman, &mut out);
    }
    #[cfg(windows)]
    if let Ok(appdata) = std::env::var("APPDATA") {
        let a = PathBuf::from(appdata);
        profiles_in(
            &a.join("Thunderstore Mod Manager")
                .join("DataFolder")
                .join("RiskOfRain2")
                .join("profiles"),
            Source::ThunderstoreModManager,
            &mut out,
        );
        profiles_in(
            &a.join("r2modmanPlus-local")
                .join("RiskOfRain2")
                .join("profiles"),
            Source::R2modman,
            &mut out,
        );
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    for lib in steam_libraries() {
        let g = lib.join("steamapps").join("common").join("Risk of Rain 2");
        if is_game_folder(&g) && !seen.iter().any(|s| same_path(s, &g)) {
            seen.push(g.clone());
            out.push(Target {
                source: Source::Steam,
                profile: String::new(),
                root: g,
            });
        }
    }
    for g in epic_games() {
        if !seen.iter().any(|s| same_path(s, &g)) {
            seen.push(g.clone());
            out.push(Target {
                source: Source::Epic,
                profile: String::new(),
                root: g,
            });
        }
    }
    out
}

/// Linux tells upper and lower case apart, and Steam's folder is often a link to another one.
#[cfg(not(windows))]
fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.components().collect());
    n(a) == n(b)
}

#[cfg(windows)]
fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    n(a) == n(b)
}

// ---------------------------------------------------------------- dependencies

pub struct Dep {
    pub name: &'static str,
    pub url: &'static str,
    /// Folder under BepInEx and the file name to look for anywhere below it.
    pub under: &'static str,
    pub file: &'static str,
    /// owner/name/version, as P.E.L.E's manifest asks for it.
    pub id: &'static str,
}

impl Dep {
    /// Link that the Thunderstore Mod Manager and r2modman open to install the package.
    pub fn manager_url(&self) -> String {
        format!("ror2mm://v1/install/thunderstore.io/{}/", self.id)
    }
}

pub const DEPS: &[Dep] = &[
    Dep {
        name: "BepInExPack",
        url: "https://thunderstore.io/c/riskofrain2/p/bbepis/BepInExPack/",
        under: "core",
        file: "BepInEx.dll",
        id: "bbepis/BepInExPack/5.4.2122",
    },
    Dep {
        name: "HookGenPatcher",
        url: "https://thunderstore.io/c/riskofrain2/p/RiskofThunder/HookGenPatcher/",
        under: "patchers",
        file: "BepInEx.MonoMod.HookGenPatcher.dll",
        id: "RiskofThunder/HookGenPatcher/1.2.9",
    },
    Dep {
        name: "R2API_Core",
        url: "https://thunderstore.io/c/riskofrain2/p/RiskofThunder/R2API_Core/",
        under: "plugins",
        file: "R2API.Core.dll",
        id: "RiskofThunder/R2API_Core/5.3.0",
    },
    Dep {
        name: "R2API_Language",
        url: "https://thunderstore.io/c/riskofrain2/p/RiskofThunder/R2API_Language/",
        under: "plugins",
        file: "R2API.Language.dll",
        id: "RiskofThunder/R2API_Language/1.1.0",
    },
    Dep {
        name: "RoR2BepInExPack",
        url: "https://thunderstore.io/c/riskofrain2/p/RiskofThunder/RoR2BepInExPack/",
        under: "plugins",
        file: "RoR2BepInExPack.dll",
        id: "RiskofThunder/RoR2BepInExPack/1.50.1",
    },
];

fn find_file(dir: &Path, name: &str, skip: &Path, depth: u32) -> bool {
    if depth > 6 {
        return false;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if same_path(&p, skip) {
                continue;
            }
            if find_file(&p, name, skip, depth + 1) {
                return true;
            }
        } else if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return true;
        }
    }
    false
}

/// True when `<root>/BepInEx` is a junction or link (for example, a game folder
/// whose BepInEx points to a mod manager profile).
pub fn bepinex_is_linked(t: &Target) -> bool {
    let p = t.root.join("BepInEx");
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if let Ok(m) = fs::symlink_metadata(&p) {
            return m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        }
    }
    fs::symlink_metadata(&p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Names of missing dependencies. Our own package folder is never counted.
pub fn missing_deps(t: &Target) -> Vec<&'static Dep> {
    let bep = t.root.join("BepInEx");
    let skip = t.package_dir();
    DEPS.iter()
        .filter(|d| !find_file(&bep.join(d.under), d.file, &skip, 0))
        .collect()
}

/// Version of the installed P.E.L.E, from its manifest.json.
pub fn installed_version(t: &Target) -> Option<String> {
    version_in(&t.package_dir())
}

fn version_in(dir: &Path) -> Option<String> {
    let txt = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let m: Manifest = serde_json::from_str(txt.trim_start_matches('\u{feff}')).ok()?;
    Some(m.version_number)
}

/// True when version `a` is newer than `b` ("1.10.0" > "1.9.3").
pub fn is_newer(a: &str, b: &str) -> bool {
    let n = |v: &str| {
        v.split('.')
            .map(|x| x.trim().parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    n(a) > n(b)
}

/// Mods in a place, as lower-case "Author-Name" -> version (when known):
/// the profile's mods.yml plus the folders in BepInEx/plugins.
pub fn installed_mods(t: &Target) -> std::collections::HashMap<String, Option<String>> {
    let mut m = std::collections::HashMap::new();
    if let Ok(rd) = fs::read_dir(t.plugins()) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() && name.contains('-') {
                m.insert(name.to_lowercase(), version_in(&e.path()));
            }
        }
    }
    if t.is_profile()
        && let Ok(txt) = fs::read_to_string(t.mods_yml())
    {
        for (name, v) in yml_mods(&txt) {
            m.insert(name.to_lowercase(), v);
        }
    }
    m
}

// ---------------------------------------------------------------- processes

/// Names of running programs that must be closed first. Read straight from Windows
/// (process list and window titles): no other program is started and no other process
/// is opened or read.
pub fn blocking_processes() -> Vec<String> {
    #[cfg(windows)]
    let wanted = [GAME_EXE, "r2modman.exe"];
    // The game is the Windows one, run by Proton.
    #[cfg(not(windows))]
    let wanted = [GAME_EXE, "r2modman"];
    let procs = running_processes();
    let mut found: Vec<String> = wanted
        .iter()
        .filter(|w| procs.iter().any(|(_, n)| n.eq_ignore_ascii_case(w)))
        .map(|w| w.to_string())
        .collect();
    // Thunderstore Mod Manager runs inside Overwolf: its window, "Thunderstore Mod Manager (1.128.0)",
    // belongs to Overwolf.exe (or OverwolfBrowser.exe in some versions). Checking the owner
    // keeps a browser tab with that title out.
    let overwolf: Vec<u32> = procs
        .iter()
        .filter(|(_, n)| {
            n.eq_ignore_ascii_case("Overwolf.exe") || n.eq_ignore_ascii_case("OverwolfBrowser.exe")
        })
        .map(|(p, _)| *p)
        .collect();
    if window_titles()
        .iter()
        .any(|(pid, t)| overwolf.contains(pid) && is_tmm_title(t))
    {
        found.push("Thunderstore Mod Manager".to_string());
    }
    found
}

fn is_tmm_title(t: &str) -> bool {
    t.trim_start().starts_with("Thunderstore Mod Manager")
}

/// (process id, exe name) of every running process.
#[cfg(windows)]
pub fn running_processes() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    // SAFETY: plain Windows calls on a snapshot handle that is closed at the end.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len])));
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}

/// The same on Linux, read from /proc: the name of each process and the program it was started
/// with (Proton keeps the Windows path there).
#[cfg(not(windows))]
pub fn running_processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir("/proc") else {
        return out;
    };
    for e in rd.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let comm = fs::read(e.path().join("comm")).unwrap_or_default();
        let cmd = fs::read(e.path().join("cmdline")).unwrap_or_default();
        for n in linux_process_names(&comm, &cmd) {
            out.push((pid, n));
        }
    }
    out
}

/// Names of one process from /proc/<pid>/comm (cut at 15 letters by Linux) and the first item
/// of /proc/<pid>/cmdline, without its folders.
#[cfg(not(windows))]
fn linux_process_names(comm: &[u8], cmdline: &[u8]) -> Vec<String> {
    let mut v = Vec::new();
    let comm = String::from_utf8_lossy(comm).trim_end().to_string();
    if comm.len() == 15 && GAME_EXE.starts_with(&comm) {
        v.push(GAME_EXE.to_string());
    } else if !comm.is_empty() {
        v.push(comm);
    }
    let first = cmdline.split(|b| *b == 0).next().unwrap_or_default();
    let first = String::from_utf8_lossy(first);
    let name = first.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    if !name.is_empty() && !v.contains(&name) {
        v.push(name);
    }
    v
}

/// (process id, title) of every top-level window that has a title.
#[cfg(windows)]
fn window_titles() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: l is the &mut Vec passed below, alive for the whole EnumWindows call.
        let out = unsafe { &mut *(l as *mut Vec<(u32, String)>) };
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
        if n > 0 {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, &mut pid) };
            out.push((pid, String::from_utf16_lossy(&buf[..n as usize])));
        }
        1
    }
    let mut out: Vec<(u32, String)> = Vec::new();
    // SAFETY: the callback only writes into `out`, which outlives the call.
    unsafe { EnumWindows(Some(each), &mut out as *mut _ as LPARAM) };
    out
}

#[cfg(not(windows))]
fn window_titles() -> Vec<(u32, String)> {
    Vec::new()
}

// ---------------------------------------------------------------- package

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Manifest {
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub website_url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Latest {
    #[serde(default)]
    pub serial: u64,
    pub version: String,
    pub file: String,
    pub sha256: String,
}

/// One translation pack in mods/index.json.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct IndexEntry {
    /// The original mod, as "Author-Name" (also the folder name under mods/).
    #[serde(rename = "mod")]
    pub mod_name: String,
    /// "Jaosnake-<name>".
    pub package: String,
    pub version: String,
    /// Path of the ZIP, relative to the folder of index.json.
    pub file: String,
    pub sha256: String,
    pub size: u64,
    /// The pack carries its own plugin (.dll).
    #[serde(default)]
    pub code: bool,
    /// The mods it translates ("Author-Name"), from the pack's own dependencies.
    #[serde(default, rename = "for")]
    pub for_mods: Vec<String>,
}

impl IndexEntry {
    /// The installed mod this pack is for, when every mod it translates is installed
    /// (SandGlass needs both Sandswept and LookingGlass). Without `for`, the folder name.
    pub fn matching_mod<'a>(
        &'a self,
        mods: &std::collections::HashMap<String, Option<String>>,
    ) -> Option<&'a str> {
        let has = |m: &String| mods.contains_key(&m.to_lowercase());
        if self.for_mods.is_empty() {
            return has(&self.mod_name).then_some(self.mod_name.as_str());
        }
        self.for_mods
            .iter()
            .all(has)
            .then(|| self.for_mods[0].as_str())
    }
}

#[derive(Deserialize, Serialize, Debug)]
pub struct Index {
    #[serde(default)]
    pub serial: u64,
    pub packs: Vec<IndexEntry>,
    /// The dependencies P.E.L.E needs, pinned: exact version, size and SHA-256 of each ZIP.
    #[serde(default)]
    pub deps: Vec<DepEntry>,
    /// Newest version of this installer, so an old one can say there is a new one.
    #[serde(default)]
    pub installer: Option<InstallerInfo>,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct InstallerInfo {
    pub version: String,
    /// Size and SHA-256 of `PELE-Installer.exe` in the GitHub Release of that version.
    /// Without them the installer only points to the Releases page.
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub sha256: Option<String>,
    /// The same for the Linux program of that Release.
    #[serde(default)]
    pub linux: Option<InstallerFile>,
    /// Release notes of each version, newest first (English, plain text), from the installer's
    /// CHANGELOG.md. They come inside the signed index, so nothing unsigned is shown.
    #[serde(default)]
    pub changes: Vec<VersionNotes>,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct InstallerFile {
    pub size: u64,
    pub sha256: String,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct VersionNotes {
    pub version: String,
    pub notes: String,
}

impl InstallerInfo {
    /// The notes of every version newer than `current` (the ones this installer missed),
    /// newest first.
    pub fn missed(&self, current: &str) -> Vec<&VersionNotes> {
        let mut v: Vec<&VersionNotes> = self
            .changes
            .iter()
            .filter(|c| is_newer(&c.version, current) && !c.notes.trim().is_empty())
            .collect();
        v.sort_by(|a, b| {
            if is_newer(&a.version, &b.version) {
                std::cmp::Ordering::Less
            } else if is_newer(&b.version, &a.version) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        v
    }
}

impl InstallerInfo {
    /// Size and SHA-256 of the new installer for the system this one runs on.
    pub fn file(&self) -> Option<(u64, &str)> {
        if cfg!(windows) {
            Some((self.size?, self.sha256.as_deref()?))
        } else {
            self.linux.as_ref().map(|f| (f.size, f.sha256.as_str()))
        }
    }

    /// True when the new version can be downloaded and checked by the installer itself.
    pub fn can_self_update(&self) -> bool {
        self.file().is_some_and(|(s, h)| s > 0 && h.len() == 64) && plain_version(&self.version)
    }
}

/// Where a new version of the installer is published.
pub const INSTALLER_RELEASES_URL: &str =
    "https://github.com/Jaosnake/ror2-multi-language-pack/releases";
#[cfg(windows)]
const INSTALLER_FILE: &str = "PELE-Installer.exe";
#[cfg(not(windows))]
const INSTALLER_FILE: &str = "PELE-Installer-linux-x86_64";
/// The first bytes of a program of this system.
#[cfg(windows)]
const PROGRAM_START: &[u8] = b"MZ";
#[cfg(not(windows))]
const PROGRAM_START: &[u8] = b"\x7fELF";

/// Only digits and dots: the version goes into the download address.
fn plain_version(v: &str) -> bool {
    !v.is_empty() && v.len() <= 20 && v.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// The `.exe` of a version, in the GitHub Release tagged `installer-v<version>`.
fn installer_url(version: &str) -> String {
    test_override("PELE_INSTALLER_UPDATE_URL")
        .map(|base| format!("{}/{INSTALLER_FILE}", base.trim_end_matches('/')))
        .unwrap_or_else(|| {
            format!("{INSTALLER_RELEASES_URL}/download/installer-v{version}/{INSTALLER_FILE}")
        })
}

/// Downloads the new installer and checks its size and SHA-256 against the signed index.
pub fn download_installer(info: &InstallerInfo) -> Result<Vec<u8>, String> {
    download_installer_from(&installer_url(&info.version), info)
}

fn download_installer_from(url: &str, info: &InstallerInfo) -> Result<Vec<u8>, String> {
    let Some((size, sha)) = info.file() else {
        return Err("the index has no SHA-256 for the new installer".into());
    };
    if !info.can_self_update() {
        return Err("the index entry of the new installer is not valid".into());
    }
    let data = fetch_checked(url, INSTALLER_FILE, Some(size), sha)?;
    if !data.starts_with(PROGRAM_START) {
        return Err("the downloaded installer is not a program of this system".into());
    }
    Ok(data)
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Path of the running program, remembered from the first call: on Linux the system would
/// answer with the renamed file after an update.
pub fn own_exe() -> std::io::Result<PathBuf> {
    static EXE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(p) = EXE.get() {
        return Ok(p.clone());
    }
    let p = std::env::current_exe()?;
    Ok(EXE.get_or_init(|| p).clone())
}

/// Puts `data` in place of the running program. Windows lets a running `.exe` be renamed but
/// not deleted, so: write `<exe>.new`, rename the running one to `<exe>.old`, rename the new
/// one to the original name. Any failure puts the old one back.
pub fn replace_exe(exe: &Path, data: &[u8]) -> Result<(), String> {
    let new = with_suffix(exe, ".new");
    let old = with_suffix(exe, ".old");
    let _ = fs::remove_file(&old);
    fs::write(&new, data).map_err(|e| format!("{}: {e}", new.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = fs::set_permissions(&new, fs::Permissions::from_mode(0o755)) {
            let _ = fs::remove_file(&new);
            return Err(format!("{}: {e}", new.display()));
        }
    }
    if let Err(e) = fs::rename(exe, &old) {
        let _ = fs::remove_file(&new);
        return Err(format!("{}: {e}", exe.display()));
    }
    if let Err(e) = fs::rename(&new, exe) {
        let _ = fs::rename(&old, exe);
        let _ = fs::remove_file(&new);
        return Err(format!("{}: {e}", exe.display()));
    }
    Ok(())
}

/// After an update the new program deletes the old one, waiting for it to close.
pub fn remove_old_exe(exe: &Path) {
    let old = with_suffix(exe, ".old");
    let new = with_suffix(exe, ".new");
    let _ = fs::remove_file(&new);
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..40 {
            if fs::remove_file(&old).is_ok() || !old.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });
}

/// Test servers: only in debug and test builds. The release .exe ignores these variables.
fn test_override(var: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var(var).ok()
    } else {
        None
    }
}

fn index_url() -> String {
    test_override("PELE_INSTALLER_INDEX_URL").unwrap_or_else(|| INDEX_URL.to_string())
}

pub fn fetch_index() -> Result<Index, String> {
    let txt = fetch_signed(&index_url())?;
    let idx: Index = serde_json::from_str(&txt).map_err(|e| e.to_string())?;
    accept_serial("index", idx.serial)?;
    Ok(idx)
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// The built-in public key. Debug and test builds may swap it with `PELE_INSTALLER_PUBKEY`
/// to try the flow against a test server; the release .exe ignores that variable.
fn public_key() -> Result<VerifyingKey, String> {
    let hex = test_override("PELE_INSTALLER_PUBKEY").unwrap_or_else(|| PUBLIC_KEY_HEX.to_string());
    let bytes: [u8; 32] = unhex(&hex)
        .and_then(|b| b.try_into().ok())
        .ok_or("bad public key")?;
    VerifyingKey::from_bytes(&bytes).map_err(|e| e.to_string())
}

/// Checks the Ed25519 signature (hex, 64 bytes) of `data`.
pub fn verify_signature(data: &[u8], sig_hex: &str, key: &VerifyingKey) -> Result<(), String> {
    let sig: [u8; 64] = unhex(sig_hex)
        .and_then(|b| b.try_into().ok())
        .ok_or("the signature file is not valid")?;
    key.verify(data, &Signature::from_bytes(&sig)).map_err(|_| {
        "the signature does not match: the file was changed or was not signed by Jaosnake"
            .to_string()
    })
}

/// Downloads a text file and its `.sig` and returns the text only if the signature is good.
fn fetch_signed(url: &str) -> Result<String, String> {
    let data = fetch_limited(url, 8 * 1024 * 1024)?;
    let sig = fetch_limited(&format!("{url}.sig"), 4096)?;
    verify_signature(&data, &String::from_utf8_lossy(&sig), &public_key()?)?;
    String::from_utf8(data).map_err(|e| e.to_string())
}

fn fetch_limited(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    with_retries(|| {
        let mut r = agent().get(url).call().map_err(|e| e.to_string())?;
        r.body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| e.to_string())
    })
}

/// Tries a download up to three times, waiting 1 s and then 2 s: a dropped connection or a
/// busy server should not stop the installation.
fn with_retries<T>(mut f: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let mut last = String::new();
    for attempt in 0..3u64 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(attempt));
        }
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Downloads a file and checks its size (when known) and SHA-256, trying again when the
/// connection fails or the bytes do not match.
fn fetch_checked(
    url: &str,
    name: &str,
    size: Option<u64>,
    sha256: &str,
) -> Result<Vec<u8>, String> {
    with_retries(|| {
        let data = fetch_once(url, size)?;
        let bad = match size {
            Some(sz) if data.len() as u64 != sz => {
                Some(format!("{name}: size {} != {sz}", data.len()))
            }
            _ => {
                let got = sha256_hex(&data);
                (!got.eq_ignore_ascii_case(sha256.trim()))
                    .then(|| format!("{name}: SHA-256 {got} != {sha256}"))
            }
        };
        match bad {
            None => Ok(data),
            Some(e) => {
                // Bytes that will be downloaded again do not count twice.
                PROG_DONE.fetch_sub(data.len() as u64, std::sync::atomic::Ordering::Relaxed);
                Err(e)
            }
        }
    })
}

/// Runs `f` on every item with up to four downloads at a time and keeps the order.
/// Stops at the first error.
pub fn parallel_map<T: Sync, R: Send>(
    items: &[T],
    f: impl Fn(&T) -> Result<R, String> + Sync,
) -> Result<Vec<R>, String> {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let results: Vec<std::sync::Mutex<Option<Result<R, String>>>> =
        items.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..items.len().min(4) {
            s.spawn(|| {
                while !failed.load(Relaxed) {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(item) = items.get(i) else { break };
                    let r = f(item);
                    if r.is_err() {
                        failed.store(true, Relaxed);
                    }
                    *results[i].lock().unwrap() = Some(r);
                }
            });
        }
    });
    let mut out = Vec::with_capacity(items.len());
    for r in results {
        match r.into_inner().unwrap() {
            Some(Ok(v)) => out.push(v),
            Some(Err(e)) => return Err(e),
            None => {}
        }
    }
    if out.len() == items.len() {
        Ok(out)
    } else {
        Err("download stopped".into())
    }
}

/// Refuses an index or latest.json older than one already seen (a signed file served again
/// to bring back an old version). The highest serial seen is kept next to the backups.
fn accept_serial(name: &str, serial: u64) -> Result<(), String> {
    let path = backups_root()
        .parent()
        .map(|p| p.join("serials.json"))
        .ok_or("no data folder")?;
    let mut seen: std::collections::BTreeMap<String, u64> = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let last = seen.get(name).copied().unwrap_or(0);
    if serial < last {
        return Err("this file is older than one already seen".into());
    }
    if serial > last {
        seen.insert(name.to_string(), serial);
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(&path, serde_json::to_vec(&seen).unwrap_or_default());
    }
    Ok(())
}

/// A relative path made only of plain names: no "..", no drive, no backslash.
fn safe_rel_path(p: &str) -> bool {
    !p.is_empty()
        && !p.contains('\\')
        && !p.contains(':')
        && p.split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Downloads one pack and checks its size and SHA-256 against the index.
pub fn download_pack(e: &IndexEntry) -> Result<Vec<u8>, String> {
    if !safe_rel_path(&e.file) || !e.file.to_lowercase().ends_with(".zip") {
        return Err(format!("bad file name: {}", e.file));
    }
    let u = index_url();
    let base = &u[..=u.rfind('/').ok_or("bad index URL")?];
    fetch_checked(
        &format!("{base}{}", e.file),
        &e.package,
        Some(e.size),
        &e.sha256,
    )
}

static PROG_DONE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PROG_TOTAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Bytes read and total of the downloads in progress (total 0 when unknown).
pub fn progress() -> (u64, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (PROG_DONE.load(Relaxed), PROG_TOTAL.load(Relaxed))
}

/// Starts a new progress bar. `total` is the sum of the sizes known in advance; downloads of
/// unknown size add theirs when the server tells it.
pub fn begin_progress(total: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    PROG_DONE.store(0, Relaxed);
    PROG_TOTAL.store(total, Relaxed);
}

/// One download. `expected` is the size from the signed index: the bytes were already counted
/// in the total, room is reserved at once, and a bigger answer is cut off early.
fn fetch_once(url: &str, expected: Option<u64>) -> Result<Vec<u8>, String> {
    use std::sync::atomic::Ordering::Relaxed;
    let mut r = agent().get(url).call().map_err(|e| e.to_string())?;
    let announced = r.body().content_length();
    let added_total = if expected.is_none() {
        announced.unwrap_or(0)
    } else {
        0
    };
    PROG_TOTAL.fetch_add(added_total, Relaxed);
    let limit = expected.unwrap_or(200 * 1024 * 1024);
    let mut reader = r.body_mut().with_config().limit(limit).reader();
    let mut out = Vec::with_capacity(expected.or(announced).unwrap_or(0).min(limit) as usize);
    let mut buf = vec![0u8; 64 * 1024];
    let mut counted = 0u64;
    let res = loop {
        match reader.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                PROG_DONE.fetch_add(n as u64, Relaxed);
                counted += n as u64;
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    if let Err(e) = res {
        // A failed try does not count: the retry starts from zero.
        PROG_DONE.fetch_sub(counted, Relaxed);
        PROG_TOTAL.fetch_sub(added_total, Relaxed);
        return Err(e);
    }
    Ok(out)
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One agent for the whole run: connections to the same server are reused, so many small
/// packs do not each pay a new TLS handshake.
fn agent() -> ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(new_agent).clone()
}

fn new_agent() -> ureq::Agent {
    // Windows: its own TLS (SChannel) and certificate store. Linux: rustls, with the
    // certificates of the system.
    #[cfg(windows)]
    let provider = ureq::tls::TlsProvider::NativeTls;
    #[cfg(not(windows))]
    let provider = ureq::tls::TlsProvider::Rustls;
    let tls = ureq::tls::TlsConfig::builder()
        .provider(provider)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .build()
        .into()
}

/// Where latest.json is read from. `PELE_INSTALLER_LATEST_URL` replaces it, only for testing.
fn latest_url() -> String {
    test_override("PELE_INSTALLER_LATEST_URL").unwrap_or_else(|| LATEST_URL.to_string())
}

fn files_base_url() -> String {
    match test_override("PELE_INSTALLER_LATEST_URL") {
        Some(u) => match u.rfind('/') {
            Some(i) => u[..=i].to_string(),
            None => FILES_BASE_URL.to_string(),
        },
        None => FILES_BASE_URL.to_string(),
    }
}

pub fn fetch_latest() -> Result<Latest, String> {
    let l: Latest =
        serde_json::from_str(&fetch_signed(&latest_url())?).map_err(|e| e.to_string())?;
    accept_serial("latest", l.serial)?;
    Ok(l)
}

pub fn download(latest: &Latest) -> Result<Vec<u8>, String> {
    if latest.file.contains('/') || latest.file.contains('\\') || latest.file.contains("..") {
        return Err("bad file name".into());
    }
    fetch_checked(
        &format!("{}{}", files_base_url(), latest.file),
        &latest.file,
        None,
        &latest.sha256,
    )
}

/// A checked package: its manifest and the files to write, as
/// (path relative to the package folder, bytes).
pub struct Package {
    pub manifest: Manifest,
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// Folder under BepInEx/plugins: "Jaosnake-<name>".
    pub folder: String,
    /// SHA-256 of the ZIP, when it came with one.
    pub sha256: Option<String>,
}

impl Package {
    pub fn has_code(&self) -> bool {
        self.files.iter().any(|(p, _)| {
            p.extension()
                .map(|x| x.eq_ignore_ascii_case("dll"))
                .unwrap_or(false)
        })
    }
}

/// File types a translation pack may contain. Anything else is refused;
/// .dll only when the index says the pack has a plugin.
const PACK_TEXT_TYPES: &[&str] = &["language", "json", "md", "txt", "png"];

/// Largest total size of the files inside a ZIP.
const MAX_UNPACKED: u64 = 400 * 1024 * 1024;

const ROOT_FILES: &[&str] = &["manifest.json", "README.md", "CHANGELOG.md", "icon.png"];

/// Reads and checks a P.E.L.E ZIP.
pub fn read_local_zip(p: &Path) -> Result<Vec<u8>, String> {
    let len = fs::metadata(p).map_err(|e| e.to_string())?.len();
    if len > MAX_UNPACKED {
        return Err("the file is too large".into());
    }
    fs::read(p).map_err(|e| e.to_string())
}

pub fn read_package(zip_bytes: &[u8]) -> Result<Package, String> {
    let p = read_zip(zip_bytes)?;
    if p.manifest.name != "PELE" {
        return Err(format!("this ZIP is \"{}\", not P.E.L.E", p.manifest.name));
    }
    if !p.has_code() {
        return Err("no plugin files in the ZIP".into());
    }
    Ok(p)
}

/// Reads and checks a translation pack ZIP that the index describes.
pub fn read_pack(zip_bytes: &[u8], e: &IndexEntry) -> Result<Package, String> {
    let mut p = read_zip(zip_bytes)?;
    if p.folder != e.package || p.manifest.version_number != e.version {
        return Err(format!(
            "{}: the ZIP is {} {}",
            e.package, p.folder, p.manifest.version_number
        ));
    }
    for (path, _) in &p.files {
        let ext = path
            .extension()
            .map(|x| x.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        // Dubbed voices: audio data, and only in the pack's "voices" folder.
        let voice = ext == "wav" && path.starts_with("voices");
        let ok = PACK_TEXT_TYPES.contains(&ext.as_str()) || voice || (ext == "dll" && e.code);
        if !ok {
            return Err(format!(
                "{}: file type not allowed in a translation pack: {}",
                e.package,
                path.display()
            ));
        }
    }
    p.sha256 = Some(e.sha256.to_lowercase());
    Ok(p)
}

/// Thunderstore layout: manifest/README/CHANGELOG/icon at the root, and either a
/// `plugins/` folder or the plugin files themselves at the root (subfolders kept).
fn read_zip(zip_bytes: &[u8]) -> Result<Package, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let total: u64 = (0..z.len())
        .filter_map(|i| z.by_index_raw(i).ok().map(|f| f.size()))
        .sum();
    if total > MAX_UNPACKED || z.len() > 5000 {
        return Err("the ZIP is too large to be a translation or P.E.L.E package".into());
    }
    let mut manifest: Option<Manifest> = None;
    let mut files = Vec::new();
    let mut has_plugins = false;
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| e.to_string())?;
        if let Some(n) = f.enclosed_name() {
            let comps: Vec<_> = n.components().collect();
            if comps.len() > 1
                && comps[0]
                    .as_os_str()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("plugins")
            {
                has_plugins = true;
            }
        }
    }
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        let Some(name) = f.enclosed_name() else {
            return Err(format!(
                "unsafe path in ZIP: {}",
                f.name().unwrap_or_default()
            ));
        };
        let name = name.to_path_buf();
        let comps: Vec<String> = name
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        if comps.is_empty() {
            continue;
        }
        let rel =
            if comps.len() == 1 && ROOT_FILES.iter().any(|r| r.eq_ignore_ascii_case(&comps[0])) {
                PathBuf::from(&comps[0])
            } else if comps.len() > 1 && comps[0].eq_ignore_ascii_case("plugins") {
                comps[1..].iter().collect()
            } else if has_plugins {
                continue; // not part of the plugin layout
            } else if comps.len() > 1
                && ["patchers", "config", "core", "monomod", "bepinex"]
                    .iter()
                    .any(|x| comps[0].eq_ignore_ascii_case(x))
            {
                return Err(format!("unsupported folder in ZIP: {}", comps[0]));
            } else {
                name.clone()
            };
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        if comps.len() == 1 && comps[0].eq_ignore_ascii_case("manifest.json") {
            let txt = String::from_utf8_lossy(&buf);
            manifest = Some(
                serde_json::from_str(txt.trim_start_matches('\u{feff}'))
                    .map_err(|e| e.to_string())?,
            );
        }
        files.push((rel, buf));
    }
    let manifest = manifest.ok_or("manifest.json not found")?;
    if manifest.name.is_empty()
        || !manifest
            .name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!("bad package name: {}", manifest.name));
    }
    if let Some(bad) = manifest.dependencies.iter().find(|d| !valid_dependency(d)) {
        return Err(format!("bad dependency in manifest: {bad}"));
    }
    let folder = format!("Jaosnake-{}", manifest.name);
    Ok(Package {
        manifest,
        files,
        folder,
        sha256: None,
    })
}

/// "Author-Name-1.2.3": plain letters, digits and underscores, and a numeric version.
pub fn valid_dependency(d: &str) -> bool {
    let Some((rest, ver)) = d.rsplit_once('-') else {
        return false;
    };
    let Some((author, name)) = rest.split_once('-') else {
        return false;
    };
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    word(author)
        && word(name)
        && !ver.is_empty()
        && ver.split('.').count() == 3
        && ver
            .split('.')
            .all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
}

// ---------------------------------------------------------------- mods.yml

/// Splits mods.yml into its top-level list items, keeping the exact text.
fn yml_blocks(txt: &str) -> (String, Vec<String>) {
    let mut head = String::new();
    let mut blocks: Vec<String> = Vec::new();
    for line in txt.split_inclusive('\n') {
        if line.starts_with("- ") {
            blocks.push(line.to_string());
        } else if let Some(b) = blocks.last_mut() {
            b.push_str(line);
        } else {
            head.push_str(line);
        }
    }
    (head, blocks)
}

fn is_our_block(b: &str) -> bool {
    is_block_of(b, PACKAGE_NAME)
}

fn is_block_of(b: &str, name: &str) -> bool {
    // The block's own key sits at the first level: "- name: X" or "  name: X".
    let want = format!("name: {name}");
    b.lines().any(|l| {
        let t = l.trim_end();
        t.strip_prefix("- ")
            .or_else(|| t.strip_prefix("  ").filter(|r| !r.starts_with(' ')))
            == Some(want.as_str())
    })
}

/// True when the entry `name` in mods.yml came from the Thunderstore site (not a local import).
pub fn yml_online(txt: &str, name: &str) -> bool {
    yml_blocks(txt)
        .1
        .iter()
        .any(|b| is_block_of(b, name) && b.lines().any(|l| l.trim() == "onlineSource: true"))
}

/// Every mod in mods.yml: (name, version).
pub fn yml_mods(txt: &str) -> Vec<(String, Option<String>)> {
    yml_blocks(txt)
        .1
        .iter()
        .filter_map(|b| {
            let mut name = None;
            let (mut ma, mut mi, mut pa) = (None, None, None);
            for l in b.lines() {
                let t = l.trim_start_matches("- ").trim();
                if name.is_none()
                    && l.starts_with([' ', '-'])
                    && t.starts_with("name: ")
                    && !l.starts_with("    ")
                {
                    name = Some(
                        t["name: ".len()..]
                            .trim()
                            .trim_matches('\'')
                            .trim_matches('"')
                            .to_string(),
                    );
                } else if let Some(v) = t.strip_prefix("major: ") {
                    ma = v.trim().parse::<u64>().ok();
                } else if let Some(v) = t.strip_prefix("minor: ") {
                    mi = v.trim().parse::<u64>().ok();
                } else if let Some(v) = t.strip_prefix("patch: ") {
                    pa = v.trim().parse::<u64>().ok();
                }
            }
            let v = match (ma, mi, pa) {
                (Some(a), Some(b), Some(c)) => Some(format!("{a}.{b}.{c}")),
                _ => None,
            };
            name.map(|n| (n, v))
        })
        .collect()
}

pub fn yml_block(m: &Manifest, now_ms: u128, nl: &str) -> String {
    yml_block_of(m, "Jaosnake", false, now_ms, nl)
}

/// Entry of a package by `author`; `online` says it came from the Thunderstore site.
pub fn yml_block_of(m: &Manifest, author: &str, online: bool, now_ms: u128, nl: &str) -> String {
    let mut parts = m
        .version_number
        .split('.')
        .map(|x| x.parse::<u64>().unwrap_or(0));
    let (ma, mi, pa) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    let q = |s: &str| serde_json::to_string(s).unwrap();
    let mut s = String::new();
    let mut l = |x: String| {
        s.push_str(&x);
        s.push_str(nl);
    };
    l("- manifestVersion: 1".into());
    l(format!("  name: {author}-{}", m.name));
    l(format!("  authorName: {author}"));
    l(format!("  websiteUrl: {}", q(&m.website_url)));
    l(format!("  displayName: {}", m.name));
    l(format!("  description: {}", q(&m.description)));
    l("  gameVersion: '0'".into());
    l("  networkMode: both".into());
    l("  packageType: other".into());
    l("  installMode: managed".into());
    l(format!("  installedAtTime: {now_ms}"));
    l("  loaders: []".into());
    if m.dependencies.is_empty() {
        l("  dependencies: []".into());
    } else {
        l("  dependencies:".into());
        for d in &m.dependencies {
            l(format!("    - {d}"));
        }
    }
    l("  incompatibilities: []".into());
    l("  optionalDependencies: []".into());
    l("  versionNumber:".into());
    l(format!("    major: {ma}"));
    l(format!("    minor: {mi}"));
    l(format!("    patch: {pa}"));
    l("  enabled: true".into());
    l(format!("  onlineSource: {online}"));
    l("  trustedPackage: false".into());
    s
}

/// Returns mods.yml with our entry replaced (or appended, or removed when `m` is None).
pub fn yml_update(txt: &str, m: Option<&Manifest>, now_ms: u128) -> String {
    yml_update_for(txt, PACKAGE_NAME, m, now_ms)
}

/// Like `yml_update`, for the entry called `name` ("Jaosnake-...").
pub fn yml_update_for(txt: &str, name: &str, m: Option<&Manifest>, now_ms: u128) -> String {
    let nl = if txt.contains("\r\n") { "\r\n" } else { "\n" };
    let (head, blocks) = yml_blocks(txt);
    let mut out = head;
    if out.trim() == "[]" {
        out.clear();
    }
    let mut placed = false;
    for b in blocks {
        if is_block_of(&b, name) {
            if let (Some(m), false) = (m, placed) {
                out.push_str(&yml_block(m, now_ms, nl));
                placed = true;
            }
        } else {
            out.push_str(&b);
            if !b.ends_with('\n') {
                out.push_str(nl);
            }
        }
    }
    if let (Some(m), false) = (m, placed) {
        out.push_str(&yml_block(m, now_ms, nl));
    }
    if out.is_empty() {
        out = format!("[]{nl}");
    }
    out
}

/// Returns mods.yml with the entry called `name` replaced by `block` (kept as it was written),
/// appended when absent, or removed when `block` is None. Other entries are untouched.
pub fn yml_put_block(txt: &str, name: &str, block: Option<&str>) -> String {
    let nl = if txt.contains("\r\n") { "\r\n" } else { "\n" };
    let fix = |b: &str| {
        let mut b = b.replace("\r\n", "\n");
        if !b.ends_with('\n') {
            b.push('\n');
        }
        if nl == "\r\n" {
            b.replace('\n', "\r\n")
        } else {
            b
        }
    };
    let (head, blocks) = yml_blocks(txt);
    let mut out = head;
    if out.trim() == "[]" {
        out.clear();
    }
    let mut placed = false;
    for b in blocks {
        if is_block_of(&b, name) {
            if let (Some(n), false) = (block, placed) {
                out.push_str(&fix(n));
                placed = true;
            }
        } else {
            out.push_str(&b);
            if !b.ends_with('\n') {
                out.push_str(nl);
            }
        }
    }
    if let (Some(n), false) = (block, placed) {
        out.push_str(&fix(n));
    }
    if out.is_empty() {
        out = format!("[]{nl}");
    }
    out
}

pub fn yml_has_entry(txt: &str) -> bool {
    yml_blocks(txt).1.iter().any(|b| is_our_block(b))
}

// ---------------------------------------------------------------- backups

#[derive(Serialize, Deserialize)]
struct BackupInfo {
    #[serde(default)]
    folder: Option<String>,
    root: String,
    had_package: bool,
    had_mods_yml: bool,
    #[allow(dead_code)]
    version: Option<String>,
}

pub fn backups_root() -> PathBuf {
    data_dir().join("backups")
}

/// %LOCALAPPDATA%/PELE-Installer (Linux: ~/.local/share/PELE-Installer): backups, logs and settings. The tests use a temporary
/// folder so they never write into the player's real backups or settings.
pub fn data_dir() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("pele-installer-tests-{}", std::process::id()));
    }
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()));
    #[cfg(not(windows))]
    let base = xdg_dir("XDG_DATA_HOME", ".local/share");
    base.join("PELE-Installer")
}

fn target_key(t: &Target) -> String {
    let s = t.root.to_string_lossy();
    // Windows does not tell upper and lower case apart.
    let s = if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.into_owned()
    };
    let name: String = t
        .root
        .file_name()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{name}-{}", &sha256_hex(s.as_bytes())[..10])
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&p, &dest)?;
        } else {
            fs::copy(&p, &dest)?;
        }
    }
    Ok(())
}

/// Where the backups of one package in one place are kept. P.E.L.E keeps the
/// original location; translation packs go under `packs/<folder>`.
fn backup_base(t: &Target, folder: &str) -> PathBuf {
    let base = backups_root().join(target_key(t));
    if folder == PACKAGE_FOLDER {
        base
    } else {
        base.join("packs").join(folder)
    }
}

/// Deletes all but the newest `keep` backups (used or not) in `base`.
pub fn prune_backups(base: &Path, keep: usize) {
    let Ok(rd) = fs::read_dir(base) else { return };
    let mut v: Vec<(u128, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let stamp = n.strip_suffix(".used").unwrap_or(&n).parse::<u128>().ok()?;
            e.path()
                .join("backup.json")
                .is_file()
                .then(|| (stamp, e.path()))
        })
        .collect();
    v.sort();
    let extra = v.len().saturating_sub(keep);
    for (_, p) in v.into_iter().take(extra) {
        let _ = fs::remove_dir_all(p);
    }
}

/// Copies the current package folder and mods.yml away from the plugin folders.
pub fn make_backup(t: &Target) -> Result<PathBuf, String> {
    make_backup_of(t, PACKAGE_FOLDER)
}

fn make_backup_of(t: &Target, folder: &str) -> Result<PathBuf, String> {
    let base = backup_base(t, folder);
    let dir = base.join(now_ms().to_string());
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let had_package = t.dir_of(folder).is_dir();
    if had_package {
        copy_dir(&t.dir_of(folder), &dir.join(folder)).map_err(|e| e.to_string())?;
    }
    let had_mods_yml = t.is_profile() && t.mods_yml().is_file();
    if had_mods_yml {
        fs::copy(t.mods_yml(), dir.join("mods.yml")).map_err(|e| e.to_string())?;
    }
    let info = BackupInfo {
        folder: Some(folder.to_string()),
        root: t.root.to_string_lossy().into_owned(),
        had_package,
        had_mods_yml,
        version: version_in(&t.dir_of(folder)),
    };
    fs::write(
        dir.join("backup.json"),
        serde_json::to_vec_pretty(&info).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    prune_backups(&base, KEEP_BACKUPS);
    Ok(dir)
}

pub fn latest_backup(t: &Target) -> Option<(PathBuf, Option<String>)> {
    let base = backups_root().join(target_key(t));
    let mut v: Vec<(u128, PathBuf)> = fs::read_dir(&base)
        .ok()?
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_string_lossy()
                .parse::<u128>()
                .ok()
                .map(|n| (n, e.path()))
        })
        .filter(|(_, p)| p.join("backup.json").is_file())
        .collect();
    v.sort();
    let (_, p) = v.pop()?;
    let info: BackupInfo = serde_json::from_slice(&fs::read(p.join("backup.json")).ok()?).ok()?;
    Some((p, info.version))
}

// ---------------------------------------------------------------- actions

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("pele-tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// Removes our package folder. Refuses any other path.
fn remove_package_dir(t: &Target) -> Result<(), String> {
    remove_dir_of(t, PACKAGE_FOLDER)
}

/// Removes plugins/<folder>, only for our own "Jaosnake-<name>" folders.
fn remove_dir_of(t: &Target, folder: &str) -> Result<(), String> {
    remove_dir_check(t, folder)?;
    let d = t.dir_of(folder);
    if d.exists() {
        fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Refuses any folder that is not one of our own "Jaosnake-<name>" in BepInEx/plugins.
fn remove_dir_check(t: &Target, folder: &str) -> Result<(), String> {
    let ok_name = folder
        .strip_prefix("Jaosnake-")
        .map(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(false);
    let d = t.dir_of(folder);
    if !ok_name || !same_path(d.parent().unwrap(), &t.plugins()) {
        return Err("refusing to remove an unexpected folder".into());
    }
    Ok(())
}

pub fn install(t: &Target, pkg: &Package) -> Result<PathBuf, String> {
    if !t.root.join("BepInEx").is_dir() {
        return Err("BepInEx folder not found".into());
    }
    let backup = make_backup_of(t, &pkg.folder)?;
    // Write the new files to a staging folder next to the final one, then swap.
    let staging = t.plugins().join(format!("{}.pele-new", pkg.folder));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
    }
    for (rel, data) in &pkg.files {
        let p = staging.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&p, data).map_err(|e| e.to_string())?;
    }
    // Swap without a moment where the package is missing: old -> .pele-old, new -> place,
    // and the old one goes back if the second step fails.
    let final_dir = t.dir_of(&pkg.folder);
    let old_dir = t.plugins().join(format!("{}.pele-old", pkg.folder));
    if old_dir.exists() {
        fs::remove_dir_all(&old_dir).map_err(|e| e.to_string())?;
    }
    let had_old = final_dir.exists();
    if had_old {
        remove_dir_check(t, &pkg.folder)?;
        fs::rename(&final_dir, &old_dir).map_err(|e| format!("{}: {e}", pkg.folder))?;
    }
    if let Err(e) = fs::rename(&staging, &final_dir) {
        if had_old {
            let _ = fs::rename(&old_dir, &final_dir);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(e.to_string());
    }
    if had_old {
        let _ = fs::remove_dir_all(&old_dir);
    }
    if t.is_profile() {
        let old = fs::read_to_string(t.mods_yml()).unwrap_or_else(|_| "[]\n".into());
        let new = yml_update_for(&old, &pkg.folder, Some(&pkg.manifest), now_ms());
        write_atomic(&t.mods_yml(), new.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(backup)
}

pub fn uninstall(t: &Target) -> Result<PathBuf, String> {
    let backup = make_backup(t)?;
    remove_package_dir(t)?;
    if t.is_profile() && t.mods_yml().is_file() {
        let old = fs::read_to_string(t.mods_yml()).map_err(|e| e.to_string())?;
        if yml_has_entry(&old) {
            write_atomic(&t.mods_yml(), yml_update(&old, None, 0).as_bytes())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(backup)
}

/// Puts back the package folder and mods.yml from the newest backup.
pub fn restore(t: &Target) -> Result<Option<String>, String> {
    let (dir, version) = latest_backup(t).ok_or("no backup")?;
    let info: BackupInfo =
        serde_json::from_slice(&fs::read(dir.join("backup.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    remove_package_dir(t)?;
    if info.had_package {
        copy_dir(&dir.join(PACKAGE_FOLDER), &t.package_dir()).map_err(|e| e.to_string())?;
    }
    if t.is_profile() {
        // Only our own entry goes back: mods installed since the backup stay listed.
        let old_block = if info.had_mods_yml {
            let backed = fs::read_to_string(dir.join("mods.yml")).map_err(|e| e.to_string())?;
            yml_blocks(&backed).1.into_iter().find(|b| is_our_block(b))
        } else {
            None
        };
        let now = fs::read_to_string(t.mods_yml()).unwrap_or_else(|_| "[]\n".into());
        let new = yml_put_block(&now, PACKAGE_NAME, old_block.as_deref());
        if new != now {
            write_atomic(&t.mods_yml(), new.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    // A restored backup is used up, so the next restore goes one step further back.
    let _ = fs::rename(&dir, dir.with_extension("used"));
    Ok(version)
}

// ---------------------------------------------------------------- tests

// ---------------------------------------------------------------- dependencies download

/// One pinned dependency in the signed index. The Thunderstore publishes no SHA-256 of its
/// ZIPs, so ours is the reference: the file is refused if size or hash differ.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct DepEntry {
    /// "Author/Name/1.2.3".
    pub id: String,
    pub size: u64,
    pub sha256: String,
}

impl DepEntry {
    /// (author, name, version), only when the id has the plain form.
    pub fn parts(&self) -> Option<(&str, &str, &str)> {
        let mut it = self.id.split('/');
        let (a, n, v) = (it.next()?, it.next()?, it.next()?);
        if it.next().is_some() || !valid_dependency(&format!("{a}-{n}-{v}")) {
            return None;
        }
        Some((a, n, v))
    }
    pub fn full_name(&self) -> String {
        self.parts()
            .map(|(a, n, _)| format!("{a}-{n}"))
            .unwrap_or_default()
    }
}

/// A downloaded and checked dependency: where each file goes, relative to the profile folder.
pub struct DepPackage {
    pub entry: DepEntry,
    pub manifest: Manifest,
    pub author: String,
    pub files: Vec<(PathBuf, Vec<u8>)>,
}

/// Where the mod manager puts a file of a dependency: `BepInExPack` goes to the profile root,
/// patchers/plugins/config folders go under `BepInEx/<folder>/<Author-Name>/` (config files
/// stay in `BepInEx/config`), and everything else under `BepInEx/plugins/<Author-Name>/`.
fn dep_destination(base_pack: bool, an: &str, comps: &[String]) -> Result<Option<PathBuf>, String> {
    let eq = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if base_pack {
        return Ok(if comps.len() > 1 && eq(&comps[0], "BepInExPack") {
            Some(comps[1..].iter().collect())
        } else {
            None
        });
    }
    let join = |parts: &[&str], rest: &[String]| -> PathBuf {
        let mut p: PathBuf = parts.iter().collect();
        p.extend(rest);
        p
    };
    if comps.len() == 1 && ROOT_FILES.iter().any(|r| eq(r, &comps[0])) {
        return Ok(Some(join(&["BepInEx", "plugins", an], comps)));
    }
    if eq(&comps[0], "BepInEx") && comps.len() > 2 {
        let sub = comps[1].to_lowercase();
        return match sub.as_str() {
            "config" => Ok(Some(join(&["BepInEx", "config"], &comps[2..]))),
            "plugins" | "patchers" | "monomod" | "core" => {
                Ok(Some(join(&["BepInEx", &sub, an], &comps[2..])))
            }
            _ => Err(format!("unsupported folder in {an}: BepInEx/{}", comps[1])),
        };
    }
    if comps.len() > 1
        && ["plugins", "patchers", "monomod", "core"]
            .iter()
            .any(|x| eq(&comps[0], x))
    {
        let sub = comps[0].to_lowercase();
        return Ok(Some(join(&["BepInEx", &sub, an], &comps[1..])));
    }
    if comps.len() > 1 && eq(&comps[0], "config") {
        return Ok(Some(join(&["BepInEx", "config"], &comps[1..])));
    }
    Ok(Some(join(&["BepInEx", "plugins", an], comps)))
}

/// Downloads one dependency from the Thunderstore and checks size and SHA-256 against the index.
pub fn download_dep(e: &DepEntry) -> Result<Vec<u8>, String> {
    let (a, n, v) = e
        .parts()
        .ok_or_else(|| format!("bad dependency: {}", e.id))?;
    let base = test_override("PELE_INSTALLER_DEPS_BASE")
        .unwrap_or_else(|| "https://thunderstore.io/package/download".to_string());
    fetch_checked(
        &format!("{base}/{a}/{n}/{v}/"),
        &e.id,
        Some(e.size),
        &e.sha256,
    )
}

/// Opens a dependency ZIP (already checked against the index) and maps its files.
pub fn read_dep(zip_bytes: &[u8], e: &DepEntry) -> Result<DepPackage, String> {
    let (author, name, version) = e
        .parts()
        .ok_or_else(|| format!("bad dependency: {}", e.id))?;
    let base_pack = name == "BepInExPack";
    let an = format!("{author}-{name}");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|x| x.to_string())?;
    let total: u64 = (0..z.len())
        .filter_map(|i| z.by_index_raw(i).ok().map(|f| f.size()))
        .sum();
    if total > MAX_UNPACKED || z.len() > 5000 {
        return Err(format!("{}: the ZIP is too large", e.id));
    }
    let mut manifest: Option<Manifest> = None;
    let mut files = Vec::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|x| x.to_string())?;
        if f.is_dir() {
            continue;
        }
        let Some(path) = f.enclosed_name() else {
            return Err(format!(
                "unsafe path in ZIP: {}",
                f.name().unwrap_or_default()
            ));
        };
        let comps: Vec<String> = path
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        if comps.is_empty() {
            continue;
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|x| x.to_string())?;
        if comps.len() == 1 && comps[0].eq_ignore_ascii_case("manifest.json") {
            let txt = String::from_utf8_lossy(&buf);
            manifest = Some(
                serde_json::from_str(txt.trim_start_matches('\u{feff}'))
                    .map_err(|x| x.to_string())?,
            );
        }
        if let Some(dest) = dep_destination(base_pack, &an, &comps)? {
            files.push((dest, buf));
        }
    }
    let manifest = manifest.ok_or_else(|| format!("{}: manifest.json not found", e.id))?;
    if manifest.name != name || manifest.version_number != version {
        return Err(format!(
            "{}: the ZIP is {} {}",
            e.id, manifest.name, manifest.version_number
        ));
    }
    if let Some(bad) = manifest.dependencies.iter().find(|d| !valid_dependency(d)) {
        return Err(format!("bad dependency in manifest: {bad}"));
    }
    Ok(DepPackage {
        entry: e.clone(),
        manifest,
        author: author.to_string(),
        files,
    })
}

/// The pinned dependencies to install: the missing ones among ours, and, when BepInExPack
/// itself is missing, the packages it depends on (as the mod manager would bring them).
pub fn plan_deps(t: &Target, pinned: &[DepEntry]) -> Vec<DepEntry> {
    let missing: Vec<&str> = missing_deps(t).iter().map(|d| d.name).collect();
    let base_missing = missing.contains(&"BepInExPack");
    let mut out: Vec<DepEntry> = pinned
        .iter()
        .filter(|e| {
            let Some((a, n, _)) = e.parts() else {
                return false;
            };
            if DEPS.iter().any(|d| d.name == n) {
                missing.contains(&n)
            } else {
                base_missing && !t.dir_of(&format!("{a}-{n}")).exists()
            }
        })
        .cloned()
        .collect();
    out.sort_by_key(|e| {
        e.parts()
            .map(|(_, n, _)| n != "BepInExPack")
            .unwrap_or(true)
    });
    out
}

/// Writes the dependencies into the place, after a backup. Files that already exist in
/// `BepInEx/config` are kept. In a profile, each package gets its entry in mods.yml.
pub fn install_deps(t: &Target, pkgs: &[DepPackage]) -> Result<PathBuf, String> {
    if !t.root.is_dir() {
        return Err("folder not found".into());
    }
    let backup = make_backup(t)?;
    for p in pkgs {
        for (rel, data) in &p.files {
            let dest = t.root.join(rel);
            if rel.starts_with(Path::new("BepInEx").join("config")) && dest.exists() {
                continue;
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(&dest, data).map_err(|e| format!("{}: {e}", rel.display()))?;
        }
    }
    if t.is_profile() {
        let mut yml = fs::read_to_string(t.mods_yml()).unwrap_or_else(|_| "[]\n".into());
        let nl = if yml.contains("\r\n") { "\r\n" } else { "\n" };
        for p in pkgs {
            let block = yml_block_of(&p.manifest, &p.author, true, now_ms(), nl);
            yml = yml_put_block(
                &yml,
                &format!("{}-{}", p.author, p.manifest.name),
                Some(&block),
            );
        }
        write_atomic(&t.mods_yml(), yml.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(backup)
}

// ---------------------------------------------------------------- verify, open folder

pub struct VerifyReport {
    pub checked: usize,
    pub missing: Vec<String>,
    pub changed: Vec<String>,
}

/// Compares the installed files of a package with the files of its ZIP.
pub fn verify_package(t: &Target, pkg: &Package) -> VerifyReport {
    let dir = t.dir_of(&pkg.folder);
    let mut r = VerifyReport {
        checked: 0,
        missing: Vec::new(),
        changed: Vec::new(),
    };
    for (rel, data) in &pkg.files {
        let name = rel.to_string_lossy().replace('\\', "/");
        match fs::read(dir.join(rel)) {
            Err(_) => r.missing.push(name),
            Ok(have) => {
                r.checked += 1;
                if have.len() != data.len() || sha256_hex(&have) != sha256_hex(data) {
                    r.changed.push(name);
                }
            }
        }
    }
    r
}

/// Opens a folder in the File Explorer.
pub fn open_folder(p: &Path) {
    let _ = std::fs::create_dir_all(p);
    #[cfg(windows)]
    let program =
        PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
            .join("explorer.exe");
    #[cfg(not(windows))]
    let program = "xdg-open";
    let _ = std::process::Command::new(program).arg(p).spawn();
}

#[cfg(all(test, not(windows)))]
mod linux_tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pele-linux-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_steam_and_r2modman_folders() {
        let home = temp("home");
        let steam = home.join(".local/share/Steam");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(&steam, home.join(".steam/steam")).unwrap();
        let roots = steam_roots(&home);
        assert_eq!(roots.len(), 2);
        assert!(same_path(&roots[0], &roots[1]), "a link to the same folder");
        for p in [
            ".config/r2modmanPlus-local/RiskOfRain2/profiles",
            ".var/app/org.example.manager/config/r2modmanPlus-local/RiskOfRain2/profiles",
        ] {
            fs::create_dir_all(home.join(p)).unwrap();
        }
        assert_eq!(
            r2modman_profile_dirs(&home.join(".config"), &home).len(),
            2
        );
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn reads_a_linux_library_list() {
        let v = parse_library_folders("\"0\"\n{\n\t\"path\"\t\t\"/run/media/deck/SD\"\n}\n");
        assert_eq!(v, vec![PathBuf::from("/run/media/deck/SD")]);
    }

    #[test]
    fn recognizes_the_game_under_proton_and_r2modman() {
        let game = linux_process_names(
            b"Risk of Rain 2.\n",
            b"Z:\\home\\deck\\Risk of Rain 2\\Risk of Rain 2.exe\0-x\0",
        );
        assert_eq!(game, vec![GAME_EXE.to_string()]);
        let by_path = linux_process_names(b"wine64\n", b"/games/Risk of Rain 2.exe\0");
        assert!(by_path.contains(&GAME_EXE.to_string()));
        let manager = linux_process_names(b"r2modman\n", b"/tmp/.mount_r2/r2modman\0--x\0");
        assert_eq!(manager, vec!["r2modman".to_string()]);
        // Proton's own launcher only has the game among its arguments.
        let launcher = linux_process_names(b"python3\n", b"python3\0proton\0run\0Risk of Rain 2.exe\0");
        assert!(!launcher.contains(&GAME_EXE.to_string()));
        assert!(!running_processes().is_empty());
    }

    /// The whole way with the real files: `cargo test -- --ignored full_install`.
    #[test]
    #[ignore]
    fn full_install_from_github_and_back() {
        let root = temp("full").join("My Profile");
        fs::create_dir_all(root.join("BepInEx/plugins/Gobo-The_Helldiver")).unwrap();
        fs::write(root.join("mods.yml"), "[]\n").unwrap();
        let t = Target {
            source: Source::R2modman,
            profile: "My Profile".into(),
            root: root.clone(),
        };
        let index = fetch_index().unwrap();
        let deps: Vec<DepPackage> = plan_deps(&t, &index.deps)
            .iter()
            .map(|e| read_dep(&download_dep(e).unwrap(), e).unwrap())
            .collect();
        install_deps(&t, &deps).unwrap();
        assert!(missing_deps(&t).is_empty());
        let latest = fetch_latest().unwrap();
        let pele = read_package(&download(&latest).unwrap()).unwrap();
        install(&t, &pele).unwrap();
        let mods = installed_mods(&t);
        let packs: Vec<&IndexEntry> = index
            .packs
            .iter()
            .filter(|e| e.matching_mod(&mods).is_some())
            .collect();
        assert!(!packs.is_empty());
        for e in &packs {
            let p = read_pack(&download_pack(e).unwrap(), e).unwrap();
            install(&t, &p).unwrap();
            let r = verify_package(&t, &p);
            assert!(r.checked > 0 && r.missing.is_empty() && r.changed.is_empty());
        }
        let r = verify_package(&t, &pele);
        assert!(r.missing.is_empty() && r.changed.is_empty());
        assert_eq!(installed_version(&t), Some(latest.version.clone()));
        eprintln!(
            "deps {}, P.E.L.E {} ({} files), packs {:?}",
            deps.len(),
            latest.version,
            r.checked,
            packs.iter().map(|e| &e.package).collect::<Vec<_>>()
        );
        uninstall(&t).unwrap();
        assert_eq!(installed_version(&t), None);
        restore(&t).unwrap();
        assert_eq!(installed_version(&t), Some(latest.version));
        assert!(yml_has_entry(&fs::read_to_string(t.mods_yml()).unwrap()));
        let _ = fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn upper_and_lower_case_folders_are_different() {
        let d = temp("case");
        fs::create_dir_all(d.join("Mods")).unwrap();
        fs::create_dir_all(d.join("mods")).unwrap();
        assert!(!same_path(&d.join("Mods"), &d.join("mods")));
        assert!(same_path(&d.join("Mods/"), &d.join("Mods")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_version_can_be_run() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp("exe");
        let exe = d.join("PELE-Installer");
        fs::write(&exe, b"old").unwrap();
        replace_exe(&exe, b"\x7fELFnew").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"\x7fELFnew");
        assert_eq!(fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o755);
        let _ = fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(v: &str) -> Manifest {
        Manifest {
            name: "PELE".into(),
            version_number: v.into(),
            website_url: "https://github.com/Jaosnake/ror2-multi-language-pack".into(),
            description: "Adds \"twelve\" languages: test".into(),
            dependencies: vec!["RiskofThunder-R2API_Language-1.1.0".into()],
        }
    }

    const SAMPLE: &str = "- manifestVersion: 1\n  name: RiskofThunder-HookGenPatcher\n  description: >-\n    long\n    text\n  enabled: true\n- manifestVersion: 1\n  name: Jaosnake-PELE\n  versionNumber:\n    major: 1\n    minor: 0\n    patch: 10\n  enabled: true\n- manifestVersion: 1\n  name: Other-Mod\n  enabled: false\n";

    #[test]
    fn replaces_only_our_block() {
        let out = yml_update(SAMPLE, Some(&manifest("1.1.1")), 5);
        assert!(out.starts_with("- manifestVersion: 1\n  name: RiskofThunder-HookGenPatcher\n  description: >-\n    long\n    text\n  enabled: true\n"));
        assert!(out.contains("    minor: 1\n    patch: 1\n"));
        assert!(!out.contains("patch: 10"));
        assert!(out.ends_with("- manifestVersion: 1\n  name: Other-Mod\n  enabled: false\n"));
        assert_eq!(out.matches("name: Jaosnake-PELE").count(), 1);
    }

    #[test]
    fn appends_and_removes() {
        let without = yml_update(SAMPLE, None, 0);
        assert!(!yml_has_entry(&without));
        assert_eq!(without.matches("- manifestVersion").count(), 2);
        let added = yml_update(&without, Some(&manifest("1.1.1")), 1);
        assert!(yml_has_entry(&added));
        assert!(added.starts_with(&without));
        assert_eq!(yml_update("[]\n", None, 0), "[]\n");
        assert!(
            yml_update("[]\n", Some(&manifest("2.0.0")), 1).starts_with("- manifestVersion: 1\n")
        );
    }

    #[test]
    fn keeps_crlf() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        let out = yml_update(&crlf, Some(&manifest("1.1.1")), 1);
        assert!(!out.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn quoted_description_is_valid_yaml_string() {
        let b = yml_block(&manifest("1.1.1"), 1, "\n");
        assert!(b.contains("description: \"Adds \\\"twelve\\\" languages: test\""));
    }

    #[test]
    fn real_profiles_round_trip() {
        // Uses copies of real mods.yml files when present (not shipped).
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let Ok(rd) = fs::read_dir(&dir) else { return };
        for e in rd.flatten() {
            let txt = fs::read_to_string(e.path()).unwrap();
            let n = yml_blocks(&txt).1.len();
            let had = yml_has_entry(&txt);
            let out = yml_update(&txt, Some(&manifest("1.1.1")), 1);
            assert_eq!(
                yml_blocks(&out).1.len(),
                if had { n } else { n + 1 },
                "{:?}",
                e.path()
            );
            let _ = fs::create_dir_all("target/ymlcheck");
            let _ = fs::write(Path::new("target/ymlcheck").join(e.file_name()), &out);
            let removed = yml_update(&out, None, 0);
            assert_eq!(yml_blocks(&removed).1.len(), if had { n - 1 } else { n });
            // every other block is byte-identical
            let keep = |s: &str| {
                yml_blocks(s)
                    .1
                    .into_iter()
                    .filter(|b| !is_our_block(b))
                    .collect::<Vec<_>>()
            };
            assert_eq!(keep(&txt), keep(&removed));
        }
    }

    #[test]
    fn library_folders() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        let v = parse_library_folders(vdf);
        assert_eq!(
            v,
            vec![
                PathBuf::from("C:\\Program Files (x86)\\Steam"),
                PathBuf::from("D:\\SteamLibrary")
            ]
        );
    }

    /// Downloads the published 1.1.1 ZIP from GitHub with the same client the
    /// installer uses. Run with: cargo test -- --ignored github
    #[test]
    #[ignore]
    fn github_download_matches_published_zip() {
        let l = Latest {
            serial: 0,
            version: "1.1.1".into(),
            file: "Jaosnake-PELE-1.1.1-THUNDERSTORE.zip".into(),
            sha256: "d629e0355815e6e7cb672e63f7b2be9000c4c6cc4b3cb0a64a5789ab1e331166".into(),
        };
        let data = download(&l).expect("download");
        let p = read_package(&data).expect("package");
        assert_eq!(p.manifest.version_number, "1.1.1");
        assert_eq!(p.files.len(), 392);
    }

    /// Full flow: latest.json, then the ZIP it names. Run with PELE_INSTALLER_LATEST_URL
    /// pointing at a test server: `cargo test -- --ignored latest_json`.
    #[test]
    #[ignore]
    fn latest_json_flow() {
        assert!(
            std::env::var("PELE_INSTALLER_LATEST_URL").is_ok(),
            "set PELE_INSTALLER_LATEST_URL"
        );
        let l = fetch_latest().expect("latest.json");
        let p = read_package(&download(&l).expect("download")).expect("package");
        assert_eq!(p.manifest.version_number, l.version);
        let bad = Latest {
            sha256: "00".into(),
            ..l
        };
        assert!(download(&bad).unwrap_err().contains("SHA-256"));
    }

    /// A ZIP in memory with the given (name, bytes).
    fn make_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, b) in files {
            w.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(b).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    const PACK_MANIFEST: &[u8] =
        br#"{"name":"Foo_LanguagePack","version_number":"1.0.4","website_url":"","description":"d","dependencies":["Author-Foo-2.0.0","RiskofThunder-R2API_Language-1.1.0"]}"#;

    fn pack_entry(code: bool) -> IndexEntry {
        IndexEntry {
            mod_name: "Author-Foo".into(),
            package: "Jaosnake-Foo_LanguagePack".into(),
            version: "1.0.4".into(),
            file: "Author-Foo/Jaosnake-Foo_LanguagePack-1.0.4.zip".into(),
            sha256: "ab".into(),
            size: 1,
            code,
            for_mods: vec!["Author-Foo".into()],
        }
    }

    #[test]
    fn pack_rules() {
        let ok = make_zip(&[
            ("manifest.json", PACK_MANIFEST),
            ("Foo_en.language", b"{}"),
            ("pt-BR/a.json", b"{}"),
        ]);
        let p = read_pack(&ok, &pack_entry(false)).unwrap();
        assert_eq!(p.folder, "Jaosnake-Foo_LanguagePack");
        assert!(
            p.files.iter().any(|(f, _)| f == Path::new("pt-BR/a.json")),
            "subfolders are kept"
        );
        let exe = make_zip(&[("manifest.json", PACK_MANIFEST), ("run.exe", b"MZ")]);
        assert!(
            read_pack(&exe, &pack_entry(true)).is_err(),
            ".exe is never accepted"
        );
        let dll = make_zip(&[("manifest.json", PACK_MANIFEST), ("x.dll", b"MZ")]);
        assert!(
            read_pack(&dll, &pack_entry(false)).is_err(),
            ".dll needs code: true"
        );
        assert!(read_pack(&dll, &pack_entry(true)).unwrap().has_code());
        let voice = make_zip(&[
            ("manifest.json", PACK_MANIFEST),
            ("voices/pt-BR/a.wav", b"RIFF"),
        ]);
        assert!(read_pack(&voice, &pack_entry(false)).is_ok(), "dubbed voices");
        let loose = make_zip(&[("manifest.json", PACK_MANIFEST), ("a.wav", b"RIFF")]);
        assert!(read_pack(&loose, &pack_entry(false)).is_err(), ".wav only in voices/");
        let patcher = make_zip(&[("manifest.json", PACK_MANIFEST), ("patchers/x.json", b"{}")]);
        assert!(read_pack(&patcher, &pack_entry(false)).is_err());
        let mut other = pack_entry(false);
        other.version = "1.0.5".into();
        assert!(read_pack(&ok, &other).is_err(), "ZIP must match the index");
        let evil = make_zip(&[(
            "manifest.json",
            br#"{"name":"../x","version_number":"1.0.4"}"#,
        )]);
        assert!(read_zip(&evil).is_err());
        let traversal = make_zip(&[
            ("manifest.json", PACK_MANIFEST),
            ("../../evil.language", b"{}"),
        ]);
        assert!(read_pack(&traversal, &pack_entry(false)).is_err());
    }

    #[test]
    fn safe_paths_and_versions() {
        assert!(safe_rel_path("Author-Foo/Jaosnake-Foo-1.0.0.zip"));
        for bad in [
            "",
            "../x.zip",
            "a/../x.zip",
            "C:/x.zip",
            "a\\x.zip",
            "a//x.zip",
            "/x.zip",
        ] {
            assert!(!safe_rel_path(bad), "{bad}");
        }
        assert!(is_newer("1.10.0", "1.9.3"));
        assert!(!is_newer("1.0.4", "1.0.4"));
        assert!(is_newer("2.0.0", "1.99.99"));
    }

    #[test]
    fn mods_from_yml_and_matching() {
        let m = yml_mods(SAMPLE);
        assert_eq!(
            m[1],
            ("Jaosnake-PELE".to_string(), Some("1.0.10".to_string()))
        );
        assert_eq!(m[0].0, "RiskofThunder-HookGenPatcher");
        let mut mods = std::collections::HashMap::new();
        mods.insert("sandsweptteam-sandswept".to_string(), None);
        let mut e = pack_entry(false);
        e.for_mods = vec![
            "SandsweptTeam-Sandswept".into(),
            "DropPod-LookingGlass".into(),
        ];
        assert!(
            e.matching_mod(&mods).is_none(),
            "every translated mod must be there"
        );
        mods.insert("droppod-lookingglass".to_string(), None);
        assert_eq!(e.matching_mod(&mods), Some("SandsweptTeam-Sandswept"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pele-core-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn prune_keeps_the_newest() {
        let base = temp_dir("prune");
        for n in 1..=8u32 {
            let name = if n == 3 {
                format!("{n}.used")
            } else {
                n.to_string()
            };
            fs::create_dir_all(base.join(&name)).unwrap();
            fs::write(base.join(&name).join("backup.json"), "{}").unwrap();
        }
        fs::create_dir_all(base.join("packs")).unwrap();
        prune_backups(&base, 5);
        let mut left: Vec<String> = fs::read_dir(&base)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["4", "5", "6", "7", "8", "packs"]);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn installs_a_pack_in_a_profile() {
        let root = temp_dir("profile");
        fs::create_dir_all(root.join("BepInEx").join("plugins").join("Author-Foo")).unwrap();
        fs::write(root.join("mods.yml"), SAMPLE).unwrap();
        let t = Target {
            source: Source::ThunderstoreModManager,
            profile: "test".into(),
            root: root.clone(),
        };
        let zip = make_zip(&[
            ("manifest.json", PACK_MANIFEST),
            ("Foo_en.language", b"{}"),
            ("pt-BR/a.json", b"{}"),
        ]);
        let pkg = read_pack(&zip, &pack_entry(false)).unwrap();
        install(&t, &pkg).unwrap();
        let dir = t.dir_of("Jaosnake-Foo_LanguagePack");
        assert!(dir.join("pt-BR").join("a.json").is_file());
        assert!(dir.join("manifest.json").is_file());
        let yml = fs::read_to_string(t.mods_yml()).unwrap();
        assert!(yml.contains("  name: Jaosnake-Foo_LanguagePack\n"));
        assert!(yml.contains("name: Jaosnake-PELE"), "other entries stay");
        assert_eq!(
            installed_mods(&t).get("jaosnake-foo_languagepack"),
            Some(&Some("1.0.4".to_string()))
        );
        install(&t, &pkg).unwrap();
        assert_eq!(
            fs::read_to_string(t.mods_yml())
                .unwrap()
                .matches("Jaosnake-Foo_LanguagePack")
                .count(),
            1
        );
        assert!(
            remove_dir_of(&t, "Author-Foo").is_err(),
            "only our own folders can be removed"
        );
        let _ = fs::remove_dir_all(root);
    }

    fn dep_entry(id: &str, zip: &[u8]) -> DepEntry {
        DepEntry {
            id: id.into(),
            size: zip.len() as u64,
            sha256: sha256_hex(zip),
        }
    }

    #[test]
    fn dependencies_go_where_the_manager_puts_them() {
        let manifest = |n: &str, v: &str| {
            format!(
                r#"{{"name":"{n}","version_number":"{v}","dependencies":["bbepis-BepInExPack-5.4.2122"]}}"#
            )
        };
        // A patcher with a plugin folder and a config file.
        let m = manifest("HookGenPatcher", "1.2.9");
        let zip = make_zip(&[
            ("manifest.json", m.as_bytes()),
            ("README.md", b"r"),
            (
                "BepInEx/patchers/Bepinex.MonoMod.HookGenPatcher/a.dll",
                b"1",
            ),
            ("BepInEx/plugins/MMHOOK/b.dll", b"2"),
            ("BepInEx/config/x.cfg", b"3"),
        ]);
        let e = dep_entry("RiskofThunder/HookGenPatcher/1.2.9", &zip);
        let d = read_dep(&zip, &e).unwrap();
        let has = |p: &str| {
            d.files
                .iter()
                .any(|(r, _)| r.to_string_lossy().replace('\\', "/") == p)
        };
        assert!(has(
            "BepInEx/patchers/RiskofThunder-HookGenPatcher/Bepinex.MonoMod.HookGenPatcher/a.dll"
        ));
        assert!(has(
            "BepInEx/plugins/RiskofThunder-HookGenPatcher/MMHOOK/b.dll"
        ));
        assert!(has("BepInEx/config/x.cfg"));
        assert!(has(
            "BepInEx/plugins/RiskofThunder-HookGenPatcher/manifest.json"
        ));
        // A `plugins/` folder and loose files.
        let m = manifest("R2API_Core", "5.3.0");
        let zip = make_zip(&[
            ("manifest.json", m.as_bytes()),
            ("plugins/R2API.Core/R2API.Core.dll", b"1"),
            ("Loose.dll", b"2"),
        ]);
        let d = read_dep(&zip, &dep_entry("RiskofThunder/R2API_Core/5.3.0", &zip)).unwrap();
        let has = |p: &str| {
            d.files
                .iter()
                .any(|(r, _)| r.to_string_lossy().replace('\\', "/") == p)
        };
        assert!(has(
            "BepInEx/plugins/RiskofThunder-R2API_Core/R2API.Core/R2API.Core.dll"
        ));
        assert!(has("BepInEx/plugins/RiskofThunder-R2API_Core/Loose.dll"));
        // BepInExPack goes to the root of the profile.
        let m = manifest("BepInExPack", "5.4.2122");
        let zip = make_zip(&[
            ("manifest.json", m.as_bytes()),
            ("BepInExPack/BepInEx/core/BepInEx.dll", b"1"),
            ("BepInExPack/winhttp.dll", b"2"),
            ("icon.png", b"3"),
        ]);
        let d = read_dep(&zip, &dep_entry("bbepis/BepInExPack/5.4.2122", &zip)).unwrap();
        let names: Vec<String> = d
            .files
            .iter()
            .map(|(r, _)| r.to_string_lossy().replace('\\', "/"))
            .collect();
        assert!(
            names.contains(&"BepInEx/core/BepInEx.dll".to_string())
                && names.contains(&"winhttp.dll".to_string())
        );
        assert!(
            !names
                .iter()
                .any(|n| n.contains("icon.png") || n.contains("manifest"))
        );
        // The manifest must be the one the index promises.
        assert!(read_dep(&zip, &dep_entry("bbepis/BepInExPack/9.9.9", &zip)).is_err());
        assert!(dep_entry("a/b/../c", &zip).parts().is_none());
    }

    #[test]
    fn missing_dependencies_are_installed_in_a_new_profile() {
        let root = temp_dir("newprofile");
        fs::write(root.join("mods.yml"), "[]\n").unwrap();
        let t = Target {
            source: Source::ThunderstoreModManager,
            profile: "new".into(),
            root: root.clone(),
        };
        let mk = |n: &str, v: &str, files: &[(&str, &[u8])]| {
            let m = format!(r#"{{"name":"{n}","version_number":"{v}","dependencies":[]}}"#);
            let mut all: Vec<(&str, &[u8])> = vec![(
                "manifest.json",
                Box::leak(m.into_bytes().into_boxed_slice()),
            )];
            all.extend_from_slice(files);
            make_zip(&all)
        };
        let base = mk(
            "BepInExPack",
            "5.4.2122",
            &[
                ("BepInExPack/BepInEx/core/BepInEx.dll", b"x"),
                ("BepInExPack/winhttp.dll", b"w"),
            ],
        );
        let hook = mk(
            "HookGenPatcher",
            "1.2.9",
            &[(
                "BepInEx/patchers/H/BepInEx.MonoMod.HookGenPatcher.dll",
                b"h",
            )],
        );
        let core = mk(
            "R2API_Core",
            "5.3.0",
            &[("plugins/R2API.Core/R2API.Core.dll", b"c")],
        );
        let lang = mk(
            "R2API_Language",
            "1.1.0",
            &[("plugins/R2API.Language/R2API.Language.dll", b"l")],
        );
        let ror2 = mk(
            "RoR2BepInExPack",
            "1.50.1",
            &[("plugins/RoR2BepInExPack/RoR2BepInExPack.dll", b"r")],
        );
        let gui = mk(
            "BepInEx_GUI",
            "3.0.1",
            &[("BepInEx/patchers/G/BepInEx.GUI.Loader.dll", b"g")],
        );
        let all = [
            ("bbepis/BepInExPack/5.4.2122", &base),
            ("RiskofThunder/HookGenPatcher/1.2.9", &hook),
            ("RiskofThunder/R2API_Core/5.3.0", &core),
            ("RiskofThunder/R2API_Language/1.1.0", &lang),
            ("RiskofThunder/RoR2BepInExPack/1.50.1", &ror2),
            ("RiskofThunder/BepInEx_GUI/3.0.1", &gui),
        ];
        let pinned: Vec<DepEntry> = all.iter().map(|(id, z)| dep_entry(id, z)).collect();
        let plan = plan_deps(&t, &pinned);
        assert_eq!(
            plan.len(),
            6,
            "nothing is there: all of them, BepInExPack first"
        );
        assert_eq!(plan[0].id, "bbepis/BepInExPack/5.4.2122");
        let pkgs: Vec<DepPackage> = plan
            .iter()
            .map(|e| read_dep(&all.iter().find(|(id, _)| *id == e.id).unwrap().1, e).unwrap())
            .collect();
        install_deps(&t, &pkgs).unwrap();
        assert!(root.join("winhttp.dll").is_file());
        assert!(
            missing_deps(&t).is_empty(),
            "the checks find all five dependencies"
        );
        let yml = fs::read_to_string(t.mods_yml()).unwrap();
        assert_eq!(yml.matches("onlineSource: true").count(), 6);
        assert!(yml.contains("  name: RiskofThunder-R2API_Language\n"));
        assert!(plan_deps(&t, &pinned).is_empty(), "nothing left to install");
        let _ = fs::remove_dir_all(root);
    }

    /// Full flow against a copy of the mirror: `cargo test -- --ignored index_flow`
    /// with PELE_INSTALLER_INDEX_URL pointing at mods/index.json on a test server.
    #[test]
    #[ignore]
    fn index_flow() {
        assert!(
            std::env::var("PELE_INSTALLER_INDEX_URL").is_ok(),
            "set PELE_INSTALLER_INDEX_URL"
        );
        let list = fetch_index().expect("index.json").packs;
        assert!(list.len() > 10);
        let total: u64 = list.iter().map(|e| e.size).sum();
        let t0 = std::time::Instant::now();
        for e in &list {
            let data = download_pack(e).unwrap_or_else(|x| panic!("{}: {x}", e.package));
            read_pack(&data, e).unwrap_or_else(|x| panic!("{}: {x}", e.package));
        }
        let one_by_one = t0.elapsed();
        begin_progress(total);
        let t1 = std::time::Instant::now();
        let all = parallel_map(&list, |e| read_pack(&download_pack(e)?, e)).expect("parallel");
        let parallel = t1.elapsed();
        assert_eq!(all.len(), list.len());
        assert_eq!(progress(), (total, total), "the bar ends full");
        eprintln!(
            "{} packs, {} KB: one by one {:?}, parallel {:?}",
            list.len(),
            total / 1024,
            one_by_one,
            parallel
        );
        let mut bad = list[0].clone();
        bad.sha256 = "0".repeat(64);
        assert!(download_pack(&bad).is_err());
        let mut evil = list[0].clone();
        evil.file = "../../x.zip".into();
        assert!(download_pack(&evil).is_err());
    }

    #[test]
    fn dependencies_are_validated() {
        assert!(valid_dependency("RiskofThunder-R2API_Language-1.1.0"));
        for bad in [
            "a-b",
            "a-b-1.0",
            "a-b-1.0.x",
            "a:b-c-1.0.0",
            "a-b-1.0.0\n- x",
            "a b-c-1.0.0",
            "-b-1.0.0",
        ] {
            assert!(!valid_dependency(bad), "{bad}");
        }
        let evil = make_zip(&[
            ("manifest.json", br#"{"name":"PELE","version_number":"1.0.0","dependencies":["a-b-1.0.0\n  enabled: false"]}"#),
            ("plugins/x.dll", b"MZ"),
        ]);
        assert!(read_package(&evil).is_err());
    }

    #[test]
    fn restore_puts_back_only_our_entry() {
        let root = temp_dir("restore");
        let plugins = root.join("BepInEx").join("plugins");
        fs::create_dir_all(plugins.join(PACKAGE_FOLDER)).unwrap();
        fs::write(
            plugins.join(PACKAGE_FOLDER).join("manifest.json"),
            br#"{"name":"PELE","version_number":"1.0.10"}"#,
        )
        .unwrap();
        fs::write(root.join("mods.yml"), SAMPLE).unwrap();
        let t = Target {
            source: Source::ThunderstoreModManager,
            profile: "t".into(),
            root: root.clone(),
        };
        let zip = make_zip(&[
            (
                "manifest.json",
                br#"{"name":"PELE","version_number":"1.1.1"}"#,
            ),
            ("LanguageSupport/a.dll", b"MZ"),
        ]);
        install(&t, &read_package(&zip).unwrap()).unwrap();
        assert!(
            !plugins.join("Jaosnake-PELE.pele-old").exists()
                && !plugins.join("Jaosnake-PELE.pele-new").exists()
        );
        // a mod installed afterwards by the mod manager
        let mut yml = fs::read_to_string(t.mods_yml()).unwrap();
        yml.push_str("- manifestVersion: 1\n  name: Later-Mod\n  enabled: true\n");
        fs::write(t.mods_yml(), &yml).unwrap();
        restore(&t).unwrap();
        let after = fs::read_to_string(t.mods_yml()).unwrap();
        assert!(
            after.contains("name: Later-Mod"),
            "mods added later stay listed"
        );
        assert!(
            after.contains("patch: 10"),
            "our entry is back to the old version"
        );
        assert_eq!(installed_version(&t).as_deref(), Some("1.0.10"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn put_block_keeps_the_rest() {
        let blocks = yml_blocks(SAMPLE).1;
        let ours = blocks.iter().find(|b| is_our_block(b)).unwrap();
        let removed = yml_put_block(SAMPLE, PACKAGE_NAME, None);
        assert!(!yml_has_entry(&removed));
        assert_eq!(
            yml_put_block(&removed, PACKAGE_NAME, Some(ours))
                .matches("name: Jaosnake-PELE")
                .count(),
            1
        );
    }

    #[test]
    fn signatures_are_checked() {
        use ed25519_dalek::{Signer, SigningKey};
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let other = SigningKey::from_bytes(&[8u8; 32]);
        let data = br#"{"serial":5,"packs":[]}"#;
        let hex = |b: [u8; 64]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let good = hex(key.sign(data).to_bytes());
        let vk = key.verifying_key();
        assert!(verify_signature(data, &good, &vk).is_ok());
        assert!(
            verify_signature(
                data,
                &format!(
                    "{good}
"
                ),
                &vk
            )
            .is_ok(),
            "trailing newline is fine"
        );
        assert!(
            verify_signature(b"{\"serial\":5,\"packs\":[1]}", &good, &vk).is_err(),
            "changed file"
        );
        assert!(
            verify_signature(data, &hex(other.sign(data).to_bytes()), &vk).is_err(),
            "other key"
        );
        for bad in ["", "zz", &good[..60], &good[..126]] {
            assert!(verify_signature(data, bad, &vk).is_err(), "{bad}");
        }
        assert!(public_key().is_ok(), "the built-in public key is valid");
    }

    #[test]
    fn process_list_and_windows_are_read_without_running_anything() {
        let procs = running_processes();
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_string_lossy().to_string();
        let pid = std::process::id();
        assert!(
            procs.iter().any(|(p, n)| *p == pid && n.eq_ignore_ascii_case(&me)),
            "this test process is in the list"
        );
        assert!(procs.len() > 1, "other processes are listed too");
        let _ = window_titles();
        assert!(is_tmm_title("Thunderstore Mod Manager (1.128.0)"));
        assert!(is_tmm_title("Thunderstore Mod Manager (2.0.0)"));
        assert!(is_tmm_title("Thunderstore Mod Manager"));
        assert!(!is_tmm_title("r2modman"));
    }

    /// With Thunderstore Mod Manager open: `cargo test -- --ignored open_tmm`.
    #[test]
    #[ignore]
    fn open_tmm_is_detected() {
        let found = blocking_processes();
        assert!(found.iter().any(|f| f == "Thunderstore Mod Manager"), "{found:?}");
    }

    #[test]
    fn sha() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// Serves `body` once per connection on 127.0.0.1, for the update tests.
    fn serve(body: Vec<u8>, times: usize) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..times {
                let Ok((mut c, _)) = l.accept() else { return };
                let mut buf = [0u8; 2048];
                let _ = c.read(&mut buf);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = c.write_all(head.as_bytes());
                let _ = c.write_all(&body);
            }
        });
        format!("http://{addr}/PELE-Installer.exe")
    }

    /// The index entry of a new installer made of `data`, for this system only.
    fn info_of(data: &[u8], sha: &str) -> InstallerInfo {
        let size = data.len() as u64;
        InstallerInfo {
            version: "9.9.9".into(),
            size: cfg!(windows).then_some(size),
            sha256: cfg!(windows).then(|| sha.to_string()),
            linux: (!cfg!(windows)).then(|| InstallerFile {
                size,
                sha256: sha.to_string(),
            }),
            changes: Vec::new(),
        }
    }

    #[test]
    fn self_update_downloads_checks_and_swaps_the_exe() {
        let new_exe = [PROGRAM_START, b" new installer"].concat();
        let info = info_of(&new_exe, &sha256_hex(&new_exe));
        assert!(info.can_self_update());
        let got = download_installer_from(&serve(new_exe.clone(), 1), &info).unwrap();
        assert_eq!(got, new_exe);

        // A wrong SHA-256 is refused (three tries, all rejected).
        let bad = info_of(&new_exe, &"0".repeat(64));
        assert!(
            download_installer_from(&serve(new_exe.clone(), 3), &bad)
                .unwrap_err()
                .contains("SHA-256")
        );
        // Not a program: refused even with matching size and SHA-256.
        let txt = b"<html>not found</html>".to_vec();
        let html = info_of(&txt, &sha256_hex(&txt));
        assert!(download_installer_from(&serve(txt, 1), &html).is_err());
        // A version that is not just digits and dots never goes into the address.
        assert!(
            !InstallerInfo {
                version: "1.0/../x".into(),
                ..info.clone()
            }
            .can_self_update()
        );
        assert!(
            !InstallerInfo {
                sha256: None,
                linux: None,
                ..info.clone()
            }
            .can_self_update()
        );
        let n = |v: &str| VersionNotes {
            version: v.into(),
            notes: format!("notes {v}"),
        };
        let many = InstallerInfo {
            changes: vec![n("1.0.1"), n("1.0.3"), n("1.0.0"), n("1.0.2")],
            ..info.clone()
        };
        let vs = |cur: &str| {
            many.missed(cur)
                .iter()
                .map(|c| c.version.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            vs("1.0.0"),
            ["1.0.3", "1.0.2", "1.0.1"],
            "every skipped version, newest first"
        );
        assert_eq!(vs("1.0.2"), ["1.0.3"]);
        assert!(vs("1.0.3").is_empty());

        let dir = std::env::temp_dir().join(format!("pele-core-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("PELE-Installer.exe");
        fs::write(&exe, b"MZ old").unwrap();
        replace_exe(&exe, &got).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), new_exe);
        assert_eq!(
            fs::read(dir.join("PELE-Installer.exe.old")).unwrap(),
            b"MZ old"
        );
        assert!(!dir.join("PELE-Installer.exe.new").exists());
        remove_old_exe(&exe);
        for _ in 0..40 {
            if !dir.join("PELE-Installer.exe.old").exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(
            !dir.join("PELE-Installer.exe.old").exists(),
            "the new one deletes the old one"
        );

        // Missing program: nothing is left behind and the error is reported.
        let gone = dir.join("missing.exe");
        assert!(replace_exe(&gone, &got).is_err());
        assert!(!dir.join("missing.exe.new").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
