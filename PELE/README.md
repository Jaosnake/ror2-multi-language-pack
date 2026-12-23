# 🌍 P.E.L.E — Plugin for Enhanced Language Extension

![Version](https://img.shields.io/badge/Version-1.1.4-blue) ![R2API_Language](https://img.shields.io/badge/R2API__Language-required-ff69b4) ![Languages](https://img.shields.io/badge/Languages-24-brightgreen)

**Risk of Rain 2 speaks 12 languages. P.E.L.E adds 12 more.** It expands the game's language menu with Ukrainian, Esperanto, Latin, Greek, Vietnamese, Arabic, Hindi, Thai, Portuguese (Portugal), Polish, Czech and Indonesian, translating the base game and its DLCs. It depends on the official `RiskofThunder-R2API_Language` package and leaves its DLL intact on disk.

It was created because custom community languages need more than translated text files: they need menu entries, font support, reliable token loading, and a way to keep many mod translations working as one coherent language pack.

## 🆕 New in 1.1.3

- **Text revision of the twelve extra languages: about 7,500 texts corrected**, most of them in Latin, Ukrainian and Esperanto.
- Fixed wrong meanings, numbers and effects that did not match the English game, text left in English, and machine-sounding sentences.
- Survivor and character names are kept as in the original, and the official difficulty names (Monsoon, Typhoon, Eclipse) stay untranslated.
- Swearing and rough language now match the tone of the original instead of being softened.
- Fixed Dragon Ball tutorial and menu phrases in the KingModUtilities integration.

## 🆕 New in 1.1.2

- Fixed the first tab of the character select screen: it said "Transformations" for every survivor. Now only Goku, Vegeta and Trunks show it; everyone else shows "Overview" in the chosen language.
- Added the word "Transformations" to Arabic, Czech, Greek, Hindi, Indonesian, Polish, Portuguese (Portugal), Thai and Vietnamese.

## 🆕 New in 1.1.1

- 🦀 **Arabic, Hindi and Thai renderer rewritten from scratch in Rust.**
- 🧠 **Huge memory improvement:** it stays at about 10 MB for the whole session, instead of growing past 1.3 GB in long sessions. That is about 130× less, and it no longer grows the longer you play.
- ⚡ Opens about 17× faster, and heavy texts are drawn up to 9× faster.
- Long Thai texts shrink to fit their panel instead of becoming unreadable.
- Arabic and Hindi lines that mix in English names are shaped correctly.
- No longer needs Windows WPF (.NET Framework) to draw these languages. The full before/after numbers are in the changelog.

## 🆕 New in 1.1.0

- Four new languages: Portuguese (Portugal) (`pt-PT`), Polish (`pl`), Czech (`cs`) and Indonesian (`id`).
- Greek (`el`) and Vietnamese (`vi`) now have the full base game, no longer a preview.
- The language menu lists all 24 languages in one grid (3 × 8), in alphabetical order, each with its flag, and the menu texts are translated in every language.
- Translation LanguagePacks now take priority: when one of the Jaosnake LanguagePacks and P.E.L.E. have the same token, the LanguagePack text is shown.
- Missing texts fall back to English instead of showing raw token names such as `ITEM_ADAPTIVEARMOR_NAME`.
- Faster translation loading.
- Polish and Czech accented letters use the game's fallback font, so they may look slightly different.
- If the installed R2API.Language is not the expected version, the log now explains it clearly instead of failing silently.

## 🗣️ Languages

| | | |
|:--|:--|:--|
| ![](https://flagcdn.com/20x15/sa.png) العربية | ![](https://flagcdn.com/20x15/cz.png) Čeština | ![](https://flagcdn.com/20x15/gr.png) Ελληνικά |
| ![](https://upload.wikimedia.org/wikipedia/commons/thumb/f/f5/Flag_of_Esperanto.svg/20px-Flag_of_Esperanto.svg.png) Esperanto | ![](https://flagcdn.com/20x15/in.png) हिन्दी | ![](https://flagcdn.com/20x15/id.png) Bahasa Indonesia |
| ![](https://flagcdn.com/20x15/va.png) Latina | ![](https://flagcdn.com/20x15/pl.png) Polski | ![](https://flagcdn.com/20x15/pt.png) Português (Portugal) |
| ![](https://flagcdn.com/20x15/th.png) ไทย | ![](https://flagcdn.com/20x15/ua.png) Українська | ![](https://flagcdn.com/20x15/vn.png) Tiếng Việt |

The game's own 12 languages stay in the same menu.

## ⏳ Thai, Hindi and Arabic

P.E.L.E includes base-game translations, fonts and language selection for these three languages. For mod content, install the separate [Sandswept LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Sandswept_LanguagePack/) and [Starstorm 2 LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Starstorm2_LanguagePack/) as needed. **A short delay is normal:** Thai, Hindi and Arabic need extra text preparation because the game does not natively support these writing systems. When you change languages or open a new screen, you may briefly see question marks before the translated text appears. Some content may remain in English, and a few interface elements may still show question marks.

## ✨ What P.E.L.E Adds

- Language support for Ukrainian (`uk`), Esperanto (`eo`), Latin (`la`), Thai (`th`), Hindi (`hi`), Modern Standard Arabic (`ar`), Greek (`el`), Vietnamese (`vi`), Portuguese (Portugal) (`pt-PT`), Polish (`pl`), Czech (`cs`) and Indonesian (`id`).
- P.E.L.E. JSON translations for the base game and DLCs.
- Jaosnake LanguagePacks win over P.E.L.E. JSON for the same token and language (can be turned off with `PackPriority = false` in the config).
- English fallback for tokens no language provides, so mod text that exists only in English is no longer shown as a raw token (`EnglishFallback`, on by default).
- Main-menu and pause-menu language selection, with a flag for every language.
- Keyboard, mouse, and controller hints in the language menu.
- F5 reloads P.E.L.E. JSON translations and keeps the last valid copy of a file that cannot be reloaded. Restart the game after changing external `.language` files.
- The `langsource TOKEN` console command shows the resolved text and where each candidate translation comes from.
- Built-in Ukrainian/Cyrillic font support.
- Startup checks for missing folders, missing font data, and duplicate language DLLs.
- ShapeText restarts once if it stops responding. If it stays unavailable, the game reuses cached text where possible and uses a fallback font, so complex scripts may show with reduced shaping.

## 🐉 Optional KingModUtilities integration

P.E.L.E includes a separate `PELE.KingDBZFix.dll` compatibility plugin for the [Goku](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Goku_LanguagePack/), [Vegeta](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Vegeta_LanguagePack/) and [Trunks](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Trunks_LanguagePack/) translation packs. It localizes their KingModUtilities transformation menus and tutorials, including Kaioken and Light Charge, in 15 languages; in the languages added later these menus stay in English. The plugin activates when KingModUtilities is installed; the P.E.L.E language system works without these characters or the utility.

The character translation packs require P.E.L.E 1.0.3. Install P.E.L.E first, then the relevant character mod and its translation pack. P.E.L.E itself does not install the character mods or KingModUtilities; the original character mods provide their own dependencies. Text and compatibility may vary with mod updates.

## 📊 Translation status

The included translations are a work in progress. Coverage and linguistic review vary between languages, game content, and mods; untranslated strings may fall back to the original text.

## 📸 Screenshots

Language list in the main menu, from the first to the last of the 24 languages:

![P.E.L.E main menu language list](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/main-menu-language-scroll.gif)

Main menu in Ukrainian:

![P.E.L.E main menu in Ukrainian](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/main-menu-ukrainian.jpg)

Pause-menu language dialog:

![P.E.L.E pause language dialog](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/pause-language-menu.png)

Character select in Ukrainian:

![P.E.L.E character select in Ukrainian](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/character-select-ukrainian.jpg)

Character select in Thai:

![P.E.L.E character select in Thai](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/character-select-thai.jpg)

Character select in Hindi:

![P.E.L.E character select in Hindi](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/character-select-hindi.jpg)

Character select in Esperanto:

![P.E.L.E character select in Esperanto](https://raw.githubusercontent.com/Jaosnake/ror2-multi-language-pack/main/R2API.Language-Source/docs/screenshots/character-select-esperanto.png)

## 🤔 Why These Languages?

Ukrainian is the main practical target because it needs clean custom-language registration and Cyrillic font support. Esperanto and Latin are the first experimental custom languages shipped with P.E.L.E, useful for testing the loader, menus, and mod translation support outside the official language list. Thai, Hindi and Arabic test complex writing systems. Greek, Vietnamese, Portuguese (Portugal), Polish, Czech and Indonesian were added for players whose language the game does not offer.

P.E.L.E includes translations for the base game and its DLCs. Install the corresponding LanguagePacks separately for mod translations.

## 🔧 Compatibility and updates

P.E.L.E requires the original RiskofThunder R2API.Language. Its own components add language selection, fonts, and text rendering while working with the official library. The official R2API.Language DLL is not bundled, modified, moved, or deleted.

If you used P.E.L.E 1.0.8 and R2API Language is missing, reinstall RiskofThunder-R2API_Language using your mod manager before starting the game. The earlier version could have moved its DLL to a backup folder.

## 📦 Dependencies

Your mod manager installs BepInEx, HookGenPatcher, R2API Core and the official R2API Language as dependencies.

## 🥇 Translation Priority

P.E.L.E provides base-game translations. The Jaosnake LanguagePacks provide the translations for their own mods, and they come first: if one of them and a P.E.L.E. JSON define the same token in the same language, the LanguagePack text is shown. English texts and the generic `strings` fallback of a pack never replace a translation. Packs from other authors keep the normal order.

The order is: LanguagePack text, then the P.E.L.E. and other mod overlays, then the game's own text. If no language has the token, P.E.L.E. shows the English text instead of the raw token name. For mod translations, install the relevant standalone LanguagePack. The game and its DLCs are included.

You can switch these behaviours off in `BepInEx/config` (`PackPriority`, `EnglishFallback`). The `/langconflicts` console command writes a report of tokens that exist both in P.E.L.E. and in other mods, and `/langstatus` shows how many texts were served.

## 🧩 Separate LanguagePacks

Install each mod's LanguagePack separately. Language availability varies by pack.

| Mod | Translation pack |
| --- | --- |
| Aetherium | [Aetherium LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Aetherium_LanguagePack/) |
| Caeli Imperium | [Caeli Imperium LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Caeli_Imperium_LanguagePack/) |
| Celestial War Tank | [Celestial War Tank LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Celestial_War_Tank_LanguagePack/) |
| Drow Ranger | [Drow Ranger LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/DrowRanger_LanguagePack/) |
| Ganondorf | [Ganondorf LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Ganondorf_LanguagePack/) |
| HedgehogUtils | [HedgehogUtils LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/HedgehogUtils_LanguagePack/) |
| RealerMysticsItems | [RealerMysticsItems LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/RealerMysticsItems_LanguagePack/) |
| Sandswept | [Sandswept LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Sandswept_LanguagePack/) |
| Sonic the Hedgehog | [Sonic the Hedgehog LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/SonicTheHedgehog_LanguagePack/) |
| Swan Song Extended | [Swan Song Extended LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/SwanSongExtended_LanguagePack/) |
| The House | [The House LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/TheHouse_LanguagePack/) |
| Ultron Survivor | [Ultron Survivor LanguagePack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/UltronSurvivor_LanguagePack/) |

More packs are on Thunderstore: [browse all my LanguagePacks](https://thunderstore.io/c/riskofrain2/?section=01a18fb6-adbb-bfd0-ec3e-c83e3a3e9137&search=Jaosnake_LanguagePack).

## 📚 Documentation

More technical details are available here:

- [Installation and compatibility](https://github.com/Jaosnake/ror2-multi-language-pack)
- [Manual installation](https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/R2API.Language-Source/docs/WIKI.md#manual-installation)
- [Configuration](https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/R2API.Language-Source/docs/WIKI.md#configuration)
- [Translation file layout](https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/R2API.Language-Source/docs/WIKI.md#translation-file-layout)
- [Technical hook notes](https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/R2API.Language-Source/docs/HOOKS.md)
- [Manual test checklist](https://github.com/Jaosnake/ror2-multi-language-pack/blob/main/R2API.Language-Source/docs/MANUAL_TESTS.md)

## 📜 Credits and license

- Translations and code: Jaosnake. Translations are under CC BY 4.0 and the code under MIT.
- Fonts: Noto Sans, Noto Sans Arabic, Noto Sans Devanagari and Noto Sans Thai Looped, under the SIL Open Font License (license files included next to the fonts).
- The Arabic, Hindi and Thai renderer uses open-source Rust libraries; their licenses are in `plugins/PELE/LanguageSupport/renderer/THIRD_PARTY_LICENSES.txt`.
- Using this work? Credit **Jaosnake** and link to the source: https://github.com/Jaosnake/ror2-multi-language-pack

**⏳ IDEAS HAVE NO COPYRIGHT. / IDEIAS NÃO TÊM COPYRIGHT. ⏳**

## 🐞 Found a mistake?

For questions, suggestions, bug reports, or translation feedback, [open an issue on GitHub](https://github.com/Jaosnake/ror2-multi-language-pack/issues) with the language and a screenshot.

## 🐍 More mods by Jaosnake
Enjoyed this mod? [See my other mods on Thunderstore](https://thunderstore.io/c/riskofrain2/?section=01a18fb6-adbb-bfd0-ec3e-c83e3a3e9137&search=Jaosnake).

🚀 **Tired of installing by hand? We built an installer.** [Click here](https://github.com/Jaosnake/ror2-multi-language-pack/tree/main/PELE/Source/Installer#readme)

It works on **Windows, Linux and Steam Deck**. The Linux version is new and has not been tested in the game on a real Linux PC or Steam Deck yet.

🚀 **Cansou de instalar na mão? Fizemos um instalador.** [Clique aqui](https://github.com/Jaosnake/ror2-multi-language-pack/tree/main/PELE/Source/Installer#readme)

Funciona no **Windows, no Linux e no Steam Deck**. A versão de Linux é nova e ainda não foi testada no jogo em um Linux ou Steam Deck de verdade.

## ☕ Support

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/jaosnake)
