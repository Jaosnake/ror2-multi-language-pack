//! Installer languages: the same languages P.E.L.E gives the game.
//! English is built in; every other language is a `lang/<code>.txt` file
//! (`key=text`), embedded at compile time. Missing keys fall back to English.

use std::collections::HashMap;

pub struct Lang {
    pub code: &'static str,
    /// Name in the language itself.
    pub name: &'static str,
    pub rtl: bool,
    src: &'static str,
}

macro_rules! lang {
    ($code:literal, $name:literal, $rtl:literal) => {
        Lang {
            code: $code,
            name: $name,
            rtl: $rtl,
            src: include_str!(concat!("../lang/", $code, ".txt")),
        }
    };
}

pub const LANGS: &[Lang] = &[
    Lang {
        code: "en",
        name: "English",
        rtl: false,
        src: "",
    },
    lang!("pt-BR", "Português (Brasil)", false),
    lang!("pt-PT", "Português (Portugal)", false),
    lang!("es-ES", "Español (España)", false),
    lang!("es-419", "Español (Latinoamérica)", false),
    lang!("fr", "Français", false),
    lang!("it", "Italiano", false),
    lang!("de", "Deutsch", false),
    lang!("pl", "Polski", false),
    lang!("cs", "Čeština", false),
    lang!("tr", "Türkçe", false),
    lang!("id", "Bahasa Indonesia", false),
    lang!("vi", "Tiếng Việt", false),
    lang!("eo", "Esperanto", false),
    lang!("la", "Latina", false),
    lang!("el", "Ελληνικά", false),
    lang!("ru", "Русский", false),
    lang!("uk", "Українська", false),
    lang!("ar", "العربية", true),
    lang!("hi", "हिन्दी", false),
    lang!("th", "ไทย", false),
    lang!("zh-CN", "简体中文", false),
    lang!("ja", "日本語", false),
    lang!("ko", "한국어", false),
];

/// Picks the installer language from a Windows locale such as "pt-BR" or "es-MX".
/// Not listed: English.
pub fn from_locale(locale: &str) -> usize {
    let l = locale.replace('_', "-").to_lowercase();
    let primary = l.split('-').next().unwrap_or("");
    let region = l.split('-').nth(1).unwrap_or("");
    let code = match primary {
        "pt" => {
            if region == "br" {
                "pt-BR"
            } else {
                "pt-PT"
            }
        }
        "es" => {
            if region == "es" || region.is_empty() {
                "es-ES"
            } else {
                "es-419"
            }
        }
        "zh" => "zh-CN",
        other => other,
    };
    LANGS
        .iter()
        .position(|x| x.code.eq_ignore_ascii_case(code))
        .unwrap_or(0)
}

pub fn table(i: usize) -> HashMap<&'static str, String> {
    let mut m = HashMap::new();
    let lang = &LANGS[i];
    for line in lang.src.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.replace("\\n", "\n");
            let v = if lang.rtl { rtl_fix(&v) } else { v };
            if let Some(key) = KEYS.iter().find(|x| **x == k.trim()) {
                m.insert(*key, v);
            }
        }
    }
    m
}

fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// egui 0.38 shapes and orders Arabic by itself, but in a line that starts with Arabic it also
/// turns every Latin word around ("GitHub" shows as "buHtiG"). Writing each Latin run backwards
/// beforehand makes it come out right. Lines that start with Latin letters are left alone: they
/// are laid out left to right and egui handles those correctly.
pub fn rtl_fix(s: &str) -> String {
    let first_strong = s.chars().find(|c| c.is_alphabetic());
    if !first_strong.is_some_and(is_arabic) {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let is_word = |c: char| c.is_ascii_alphanumeric();
    // Characters that may sit inside a Latin run, between two letters or digits.
    let is_link = |c: char| {
        matches!(
            c,
            ' ' | '.' | '-' | '_' | '/' | '\\' | ':' | '+' | '(' | ')' | '~'
        )
    };
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if !is_word(chars[i]) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        let mut end = i; // last alphanumeric of the run
        while j < chars.len() && (is_word(chars[j]) || is_link(chars[j])) {
            if is_word(chars[j]) {
                end = j;
            }
            j += 1;
        }
        let run = &chars[i..=end];
        if run.iter().any(|c| c.is_ascii_alphabetic()) {
            out.extend(run.iter().rev());
        } else {
            out.extend(run.iter());
        }
        i = end + 1;
    }
    out
}

pub const KEYS: &[&str] = &[
    "subtitle",
    "language",
    "where",
    "none_found",
    "choose_folder",
    "refresh",
    "installed_here",
    "not_installed",
    "no_bepinex",
    "deps_ok",
    "deps_missing",
    "linked_folder",
    "file",
    "download_latest",
    "use_local",
    "choose_zip",
    "install",
    "uninstall",
    "restore",
    "working",
    "will_do",
    "confirm",
    "cancel",
    "close_first",
    "choose_zip_first",
    "reading_zip",
    "downloading",
    "error",
    "missing_deps",
    "no_backup",
    "installed_ok",
    "removed_ok",
    "restored_ok",
    "backup_line",
    "profile_list_line",
    "nothing_else",
    "replaces",
    "new_install",
    "removes",
    "puts_back",
    "before_pele",
    "not_game_folder",
    "chosen_folder",
    "profile",
    "choose_game_title",
    "other_translations",
    "ceni",
    "help",
    "help_mods",
    "help_installer",
    "help_pele",
    "title",
    "kofi_text",
    "kofi_button",
    "bug_text",
    "bug_button",
    "install_with_manager",
    "checking",
    "latest_on_github",
    "latest_unavailable",
    "update_available",
    "up_to_date",
    "packs_title",
    "packs_intro",
    "packs_none",
    "packs_unavailable",
    "pack_not_installed",
    "pack_installed_same",
    "packs_pending",
    "packs_done",
    "pack_translation",
    "pack_update",
    "packs_install",
    "pack_installed",
    "sha_checked",
    "local_sha",
    "pack_has_plugin",
    "needs_also",
    "online_warn",
    "install_deps",
    "deps_plan",
    "deps_installed",
    "view_logs",
    "logs_title",
    "logs_empty",
    "logs_copy",
    "logs_close",
    "logs_current",
    "install_all",
    "summary_ok",
    "summary_fail",
    "open_profile",
    "open_logs_folder",
    "verify",
    "verify_ok",
    "verify_missing",
    "verify_changed",
    "verify_not_installed",
    "installer_new",
    "step_deps",
    "step_packs",
    "step_review",
    "back",
    "next",
    "other_actions",
    "music_mute",
    "music_play",
    "installer_update",
    "installer_updating",
    "whats_new",
    "proton_hint",
];

pub fn english(key: &str) -> &'static str {
    match key {
        "title" => "P.E.L.E Installer",
        "subtitle" => {
            "Installs P.E.L.E without the Thunderstore site. It downloads from GitHub and, from the Thunderstore, only the dependencies you ask for. It sends nothing."
        }
        "install_deps" => "Install the missing dependencies",
        "deps_plan" => {
            "Will be downloaded from the Thunderstore and checked against the SHA-256 in the signed list:"
        }
        "deps_installed" => "Dependencies installed:",
        "view_logs" => "View installation log",
        "logs_title" => "Installation log",
        "logs_empty" => "Nothing has been done yet.",
        "logs_copy" => "Copy",
        "logs_close" => "Close",
        "logs_current" => "This run",
        "install_all" => "Install everything",
        "summary_ok" => "All done.",
        "summary_fail" => "Something went wrong. See the installation log.",
        "open_profile" => "Open folder",
        "open_logs_folder" => "Open the logs folder",
        "verify" => "Check installation",
        "verify_ok" => "All files match the original. Files checked:",
        "verify_missing" => "Missing files:",
        "verify_changed" => "Files different from the original:",
        "verify_not_installed" => "P.E.L.E is not installed here.",
        "step_deps" => "Dependencies",
        "step_packs" => "Translations",
        "step_review" => "Review and install",
        "back" => "Back",
        "next" => "Next",
        "other_actions" => "Other actions:",
        "music_mute" => "Mute music",
        "music_play" => "Play music",
        "installer_new" => "A new version of this installer is available:",
        "installer_update" => "Update the installer",
        "installer_updating" => "Downloading the new version of the installer:",
        "whats_new" => "What's new",
        "proton_hint" => {
            "In Steam, open the game's Properties and put this in Launch Options, or BepInEx will not load:"
        }
        "language" => "Language",
        "where" => "1. Where to install",
        "none_found" => "No profile or game folder was found. Choose the game folder.",
        "choose_folder" => "Choose the game folder...",
        "refresh" => "Refresh list",
        "installed_here" => "Installed here: P.E.L.E",
        "not_installed" => "P.E.L.E is not installed here.",
        "no_bepinex" => "BepInEx is not installed in this folder. Install BepInExPack first.",
        "deps_ok" => "All dependencies are installed.",
        "deps_missing" => "Missing dependencies (install them first):",
        "linked_folder" => {
            "This folder uses the BepInEx of a mod manager profile. Install in the profile instead."
        }
        "file" => "2. P.E.L.E file",
        "download_latest" => "Download the latest version from GitHub",
        "use_local" => "Use a ZIP I already downloaded",
        "choose_zip" => "Choose ZIP...",
        "install" => "Install / update",
        "uninstall" => "Uninstall",
        "restore" => "Restore last backup",
        "working" => "Working...",
        "will_do" => "This will be done:",
        "confirm" => "Confirm",
        "cancel" => "Cancel",
        "close_first" => "Close these programs first:",
        "choose_zip_first" => "Choose the ZIP file first.",
        "reading_zip" => "Reading the ZIP...",
        "downloading" => "Downloading from GitHub...",
        "error" => "Error:",
        "missing_deps" => "Missing dependencies:",
        "no_backup" => "There is no backup for this place.",
        "installed_ok" => "Installed: P.E.L.E",
        "removed_ok" => "P.E.L.E removed.",
        "restored_ok" => "Backup restored.",
        "backup_line" => "Backup of the current files in",
        "profile_list_line" => "Profile mod list updated:",
        "nothing_else" => "Nothing else is changed.",
        "replaces" => "Replaces the installed version",
        "new_install" => "New installation.",
        "removes" => "Removes",
        "puts_back" => "Puts back the backup",
        "before_pele" => "(from before P.E.L.E was installed)",
        "not_game_folder" => "This folder does not have",
        "chosen_folder" => "Chosen folder",
        "profile" => "profile",
        "choose_game_title" => "Choose the Risk of Rain 2 folder",
        "other_translations" => "Other translations",
        "ceni" => "C.E.N.I",
        "help" => "Help",
        "help_mods" => "Translation packs",
        "help_installer" => "This installer",
        "help_pele" => "P.E.L.E",
        "kofi_text" => "Did P.E.L.E help you? You can support the translations:",
        "kofi_button" => "Support on Ko-fi",
        "bug_text" => "Bugs? Errors? Help us by reporting them!",
        "bug_button" => "Report on GitHub",
        "install_with_manager" => "Install with the mod manager",
        "checking" => "Checking GitHub...",
        "latest_on_github" => "Latest version on GitHub:",
        "latest_unavailable" => "Could not check GitHub for the latest version.",
        "update_available" => "Update available:",
        "up_to_date" => "You already have the latest version.",
        "packs_title" => "3. Translations ready for your mods",
        "packs_intro" => "These mods have a translation pack on GitHub. Choose what to install:",
        "packs_none" => "None of the mods here has a translation pack on GitHub yet.",
        "packs_unavailable" => "Could not read the list of translation packs from GitHub.",
        "pack_not_installed" => "translation not installed",
        "pack_installed_same" => "translation installed",
        "packs_pending" => "To install or update",
        "packs_done" => "Already translated",
        "pack_translation" => "translation",
        "pack_update" => "update:",
        "packs_install" => "Install the selected translations",
        "pack_installed" => "Installed:",
        "sha_checked" => "SHA-256 checked:",
        "local_sha" => "SHA-256 of the ZIP:",
        "pack_has_plugin" => "Includes a plugin (.dll) made by Jaosnake.",
        "needs_also" => "Also needs:",
        "online_warn" => {
            "Note: this package came from the Thunderstore site. After this, the manager treats it as local and stops offering updates from the site."
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_mapping() {
        let code = |l: &str| LANGS[from_locale(l)].code;
        assert_eq!(code("pt-BR"), "pt-BR");
        assert_eq!(code("pt-PT"), "pt-PT");
        assert_eq!(code("es-MX"), "es-419");
        assert_eq!(code("es-ES"), "es-ES");
        assert_eq!(code("zh-Hans-CN"), "zh-CN");
        assert_eq!(code("uk-UA"), "uk");
        assert_eq!(code("sv-SE"), "en");
        assert_eq!(code("ja-JP"), "ja");
    }

    #[test]
    fn rtl_fix_turns_latin_runs_only_in_arabic_lines() {
        assert_eq!(rtl_fix("يثبّت GitHub فقط"), "يثبّت buHtiG فقط");
        assert_eq!(rtl_fix("هذا P.E.L.E 1.1.1"), "هذا 1.1.1 E.L.E.P");
        assert_eq!(
            rtl_fix("BepInEx غير مثبّت"),
            "BepInEx غير مثبّت",
            "Latin first: left to right"
        );
        assert_eq!(rtl_fix("English only"), "English only");
        assert_eq!(rtl_fix("1. مكان"), "1. مكان");
    }

    #[test]
    fn every_file_is_complete_and_known() {
        for (i, l) in LANGS.iter().enumerate().skip(1) {
            let mut seen = std::collections::HashSet::new();
            for line in l
                .src
                .lines()
                .filter(|x| !x.trim().is_empty() && !x.starts_with('#'))
            {
                let (k, v) = line
                    .split_once('=')
                    .unwrap_or_else(|| panic!("{}: bad line {line}", l.code));
                assert!(KEYS.contains(&k), "{}: unknown key {k}", l.code);
                assert!(seen.insert(k.to_string()), "{}: duplicate key {k}", l.code);
                assert!(!v.trim().is_empty(), "{}: empty {k}", l.code);
            }
            let t = table(i);
            for k in KEYS {
                assert!(t.contains_key(k), "{}: missing {k}", l.code);
            }
        }
        for k in KEYS {
            assert!(!english(k).is_empty(), "english missing {k}");
        }
    }
}
