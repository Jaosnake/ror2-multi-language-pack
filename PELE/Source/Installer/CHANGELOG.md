# Changelog

## 1.1.0

### Added
- Linux and Steam Deck: the installer now has its own program for them. It finds the r2modman profiles (also from Flatpak) and the game in Steam (also from Flatpak, Snap or an SD card), for the Windows game running through Proton.
- On Linux, for the game folder, it shows the launch option BepInEx needs in Steam.

### Changed
- Nothing changes in how it works on Windows.

## 1.0.2

### Security
- The check for open programs (game, r2modman, Thunderstore Mod Manager) reads the process list and window titles straight from Windows. It no longer runs PowerShell or tasklist in the background, which some antivirus heuristics flagged.
- The window icon is stored as plain bitmaps and the file carries its full version information (original file name, product version) and a manifest that runs it as the current user.
- With the music muted, the theme is no longer written to disk.

### Fixed
- Translation packs with dubbed voices (The Helldiver) were refused; installing them works now.

### Improved
- Translations step: one card per mod, with its icon, readable name, author and translation version.
- The status now says it is about the translation ("translation installed", "translation not installed", "update").
- What needs installing or updating comes first; mods that are already translated are folded away.

## 1.0.1

### Fixed
- Translations step: long names no longer push the status and the GitHub link out of the window.

## 1.0.0

- First version: installs, updates, checks, uninstalls and restores P.E.L.E in Thunderstore Mod Manager and r2modman profiles, or in the game folder.
- Installs the missing dependencies, pinned by SHA-256 in the signed index.
- Finds the installed mods and installs their translation packs.
- Signed index (Ed25519) and SHA-256 check of every download; a backup before every change.
- Step-by-step window in 24 languages, with background music that can be muted.
- Updates itself: downloads the new version, checks it and opens it.
