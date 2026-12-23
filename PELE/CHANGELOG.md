# Changelog

## 1.1.4

- Fixed an error that repeated on every frame, and filled the log file, when KingModUtilities (the base mod for Goku, Vegeta and Trunks) was not installed.

## 1.1.3

- **Text revision of the twelve extra languages: about 7,500 texts corrected**, most of them in Latin, Ukrainian and Esperanto.
- Fixed wrong meanings, numbers and effects that did not match the English game, text left in English, and machine-sounding sentences.
- Survivor and character names are kept as in the original, and the official difficulty names (Monsoon, Typhoon, Eclipse) stay untranslated.
- Swearing and rough language now match the tone of the original instead of being softened.
- Fixed Dragon Ball tutorial and menu phrases in the KingModUtilities integration.
- Latin and Ukrainian: lore entries that were garbled, machine translated or partly in English were rewritten.
- Arabic, Hindi and Thai: small text in mod panels is no longer shrunk.
- Dragon Ball: the Transformations panel is now drawn correctly in Arabic, and the first tab keeps its name after changing the language.
- Arabic, Hindi and Thai: text that changes all the time (such as stats panels) no longer flashes question marks, and new text appears on screen sooner.
- Arabic, Hindi and Thai: if the text renderer stops, it can now be restarted more than once per session.
- Lighter during play: the text conflict report is now off by default (`ConflictReport` in the config file), and the Dragon Ball integration no longer searches unchanged text every second.
- Latin: fixed the aim settings and one broken transcript frame, and translated the credits job titles, most of which were still wholly or partly in English. Ukrainian: fixed one broken frame.

## 1.1.2

- Fixed the first tab of the character select screen. It said "Transformations" for every survivor; now only Goku, Vegeta and Trunks show it, and everyone else shows "Overview" in the chosen language.
- Added the word "Transformations" to Arabic, Czech, Greek, Hindi, Indonesian, Polish, Portuguese (Portugal), Thai and Vietnamese.

## 1.1.1

### 🦀 Rewritten from scratch in Rust, with a huge memory improvement

The program that draws Arabic, Hindi and Thai text was rewritten from the ground up in **Rust**. Not a single line of the old renderer was kept.

- **Memory: about 10 MB, flat, for the whole session.** The old renderer kept growing with every new text and could pass **1.3 GB** after a long session in the Logbook. That is **about 130× less memory**, and it no longer grows the longer you play.
- **Speed: opens about 17× faster** (5 ms instead of 85 ms), and heavy texts are drawn up to 9× faster.
- **Self-contained:** a single program, with no need for Windows WPF (.NET Framework).
- **Same result on screen:** every text is accepted or rejected exactly like before, and Arabic and Hindi images keep the same size, so nothing moves in the interface.

### Other changes

- Long Thai texts now shrink to fit their panel. Before, they could turn into a thin unreadable strip.
- Arabic and Hindi lines that mix in English names (survivors, items) are shaped correctly.
- Added credits and license information, including the licenses of the renderer libraries.
- Latin: the Commando's Tactical Dive description no longer shows "ROLL" in English.
- Ukrainian: the pause menu's Resume button and three Commando skill names (Double Tap, Phase Round, Suppressive Fire) were translated word for word; they now read naturally.
- Ukrainian: the pause menu's Logbook button is shorter, so the NEW tag no longer overlaps it.
- Polish, Czech and Vietnamese letters that the game's font lacks (such as ą ę ś ź ż ń, ř ě and Vietnamese tone marks) are now drawn as thick as the rest of the text, instead of looking thin.

### 🤓 Under the hood: before and after

Measured on the same PC, outside the game, with every Arabic, Hindi and Thai text of P.E.L.E. "Before" is the renderer shipped in 1.1.0.

| | 1.1.0 (C# + WPF) | 1.1.1 (Rust) | |
|---|---|---|---|
| Process start to first text | ~85 ms | ~5 ms | **~17× faster** |
| Memory after 6,000 different texts | 1,337 MB, still climbing | ~10 MB, flat | **~130× less** |
| Largest text allowed (256 KB) | 10.7 s (the game gives up at 12 s) | 2.5 s | **~4× faster** |
| Long description in a small panel | 31–121 ms | 8–27 ms | **up to 9× faster** |
| All 33,654 test requests (ar/hi/th) | 61.0 s | 44.4 s | **~1.4× faster** |
| Typical short text | 1–2 ms | 1–2 ms | same |
| Executable size | 21 KB (uses Windows WPF) | 1.8 MB (brings everything) | bigger, but self-contained |

- **Why it was leaking:** the WPF renderer had no running dispatcher, so WPF never released the resources it queued after each drawing. Every new text added about 200 KB.
- **Text shaping:** `rustybuzz`, a Rust port of HarfBuzz. Arabic joining and Devanagari reordering run per script. A mixed line such as "False Son: الإتقان" is split by script before shaping.
- **Thai line breaking:** `icu_segmenter` (ICU4X, dictionary based). It no longer depends on Windows' `icu.dll`. Glossary terms such as เพิ่มขึ้น and ความเสียหาย 200% are never split.
- **Bidirectional text:** `unicode-bidi` (UAX #9), so `VOL-T` and `120%` keep their order inside Arabic.
- **Drawing:** `tiny-skia`, with antialiased outlines and PNG output. Italic is a 0.2 shear, and underline and strikethrough use the font's own metrics.
- **Same protocol:** one request line in, one base64 PNG line out. `LanguageSupport.dll` did not change at all.
- **Robustness:** 6,007 random and malformed requests (broken base64, invalid UTF-8, unknown tags, 3,000 nested tags, 5,000 lone combining marks) sent to one process. The process never crashed and never mixed up a reply. A failed request still answers `-`, and the game falls back to the normal font.
- **Same output:** every Arabic, Hindi and Thai text is accepted or rejected exactly like before. Arabic and Hindi images have the same size, so nothing moves in the interface.
- **Checks:** 10 unit tests, `cargo clippy` with zero warnings, and `cargo audit` with no vulnerabilities.
- **Note:** only the Arabic, Hindi and Thai renderer was rewritten. The P.E.L.E core stays in C#, because the game itself is C#. A C# → Rust → C# call for every text lookup was measured at 2.4× slower than staying in C#.

## 1.1.0

- Four new languages: Portuguese (Portugal), Polish, Czech and Indonesian. Greek and Vietnamese now have the full base game instead of a preview. The language menu shows all 24 languages in alphabetical order, each with its flag, and is translated in every language.
- The Jaosnake LanguagePacks now win over P.E.L.E texts for the same line, and a text that no language provides shows the English version instead of an internal code. Both can be turned off in the config.
- Faster loading, and a clear message in the log if the installed R2API Language is not the expected version. Feedback on the translations is welcome on GitHub.

## 1.0.10

- Added flags for every language in the pause-menu selector.
- Fixed the SevenUI pause title not updating after a language change.
- Added Greek and Vietnamese as previews, with flags, fonts, and sample base-game translations.
- Moved the pause language selector's control hints into the panel footer.
- Kept the last valid translation on a failed reload and added automatic ShapeText recovery.
- Added `langsource TOKEN` diagnostics and pre-package validation for the preview translations.
- Continues to use the official R2API.Language. The package contains no copy of its DLL.

## 1.0.9

- Adds Thai, Hindi, and Modern Standard Arabic, with base-game translations, fonts, and language selection.
- Uses the official R2API.Language alongside P.E.L.E. Restores configurable item values and improves language switching during a run.
- Keeps Ukrainian, Esperanto, and Latin available. Install standalone LanguagePacks for translated mod content.

## 1.0.8

- Added Thai, Hindi and Modern Standard Arabic for the base game.
- Added language options, flags and fonts; install the Sandswept and Starstorm 2 translation packs separately for those mods.
- Text may briefly show question marks while a new screen loads.

## 1.0.7

- Sandswept now uses its separate translation pack. Install Sandswept Language Pack 1.0.3 or later for Ukrainian, Esperanto and Latin.

## 1.0.6

- Fixed a conflict that could leave translated mod text in English. The affected language library is backed up.

## 1.0.5

- Added more game translations in Ukrainian, Esperanto and Latin.

## 1.0.4

- Refreshed translations for several mods, including SniperClassic, Paladin and Sandswept.

## 1.0.3

- Improved language loading in mod manager installs and translated more Dragon Ball menus and tutorials.

## 1.0.2

- Moved the longer setup guide to the wiki.

## 1.0.1

- Clarified the supported languages on Thunderstore.

## 1.0.0

- Added Ukrainian, Esperanto and Latin to the language menu.
