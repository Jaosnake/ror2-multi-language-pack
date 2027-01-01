![Risk of Rain 2 Multi-Language Pack](docs/header.png)

**English** · [Português](README.pt-BR.md)

<!-- DOWNLOADS:START -->
![Total Downloads](https://img.shields.io/badge/Total%20Downloads-63%2C206-brightgreen?style=flat-square)
<!-- DOWNLOADS:END -->

Play **Risk of Rain 2** and its mods in your language. This project has two parts:

- **Translation packs** for 86 mods. [See the full list](docs/PACKS.md).
- **P.E.L.E.**, a plugin that adds 12 languages the game does not have, for a total of 24.

## P.E.L.E.

<a href="mods/PELE/Jaosnake-PELE-1.1.4-THUNDERSTORE.zip"><img src="docs/banner_pele.png" alt="P.E.L.E."></a>

**Plugin for Enhanced Language Extension** adds the extra languages to the main and pause menus, with the fonts they need and the translation of the base game and DLCs. The text of each mod still comes from its translation pack.

<p align="center">
  <a href="https://github.com/Jaosnake/ror2-multi-language-pack/tree/main/PELE/Source/Installer#readme"><img src="docs/installer_button.png" width="560" alt="Download installer"></a>
</p>

**Tired of installing by hand? We built an installer.** It is an app for **Windows, Linux and Steam Deck** that finds your game, installs P.E.L.E. and gets the translation packs for the mods you already have. It makes a backup before changing anything.

> [!NOTE]
> The Linux version is new and has not been tested in the game on a real Linux PC or Steam Deck yet. Windows may show a warning the first time, because the app is not code-signed. The [installer page](https://github.com/Jaosnake/ror2-multi-language-pack/tree/main/PELE/Source/Installer#readme) explains how to proceed and shows the antivirus results.

**Current version: 1.1.4** · [Thunderstore](https://thunderstore.io/c/riskofrain2/p/Jaosnake/PELE/) · [ZIP](mods/PELE/Jaosnake-PELE-1.1.4-THUNDERSTORE.zip) · [What's new](PELE/CHANGELOG.md) · [More details](PELE/README.md)

- The [Goku](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Goku_LanguagePack/), [Vegeta](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Vegeta_LanguagePack/) and [Trunks](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Trunks_LanguagePack/) packs need P.E.L.E. in any language.
- It requires the official `RiskofThunder-R2API_Language`, and does not include or change its DLL.
- Thai, Hindi and Arabic may show question marks for a moment when a new screen opens.
- With many translation packs installed, the game may take a little longer to load.
- If its Thunderstore page is ever unavailable, download the ZIP from [`mods/PELE`](mods/PELE/) and use **Import local mod** in your mod manager.

## C.E.N.I RELOAD

<a href="https://github.com/Jaosnake/CENI_Reload"><img src="docs/banner_ceni.png" alt="C.E.N.I RELOAD"></a>

A separate mod that saves checkpoints of your run, so you can go back to a stage later.

<p align="center">
  <a href="https://thunderstore.io/c/riskofrain2/p/Jaosnake/CENI_RELOAD/"><img src="docs/ceni_button.png" width="560" alt="Download C.E.N.I RELOAD"></a>
</p>

[Thunderstore](https://thunderstore.io/c/riskofrain2/p/Jaosnake/CENI_RELOAD/) · [Page and source code](https://github.com/Jaosnake/CENI_Reload)

## Install with a mod manager

1. In r2modman or Thunderstore Mod Manager, install the [Multi Language Pack](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Multi_LanguagePack/). It brings the translations together in one package and only translates the mods you have. Dependencies are installed automatically.
2. If your language is one of the [12 extra ones](#added-by-pele), also install [P.E.L.E.](https://thunderstore.io/c/riskofrain2/p/Jaosnake/PELE/)
3. Start the game and select your language.

Want the translation of just one mod? Download its ZIP from [`mods/`](mods/) and use **Import local mod**.

<details>
<summary>Installing by hand, without a mod manager</summary>

Download the ZIP of the pack from [`mods/`](mods/) and extract it into its own folder inside `BepInEx/plugins/`. You also have to install the dependencies yourself.

Use only the ZIP. The loose files in the folders of `mods/` are old and not ready to use in the game.

</details>

## Languages

Click a language to read the instructions in it. Most packs have all 24, but not every one: check the pack's page.

### Already in the game

<table>
<tr>
<td><img src="PELE/Source/Installer/assets/flags/en.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-english-en">English</a></td>
<td><img src="PELE/Source/Installer/assets/flags/pt-BR.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-português-brasil-pt-br">Português (Brasil)</a></td>
<td><img src="PELE/Source/Installer/assets/flags/es-419.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-español-es-419--es-es">Español (Latinoamérica)</a></td>
<td><img src="PELE/Source/Installer/assets/flags/es-ES.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-español-es-419--es-es">Español (España)</a></td>
</tr>
<tr>
<td><img src="PELE/Source/Installer/assets/flags/fr.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-français-fr">Français</a></td>
<td><img src="PELE/Source/Installer/assets/flags/de.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-deutsch-de">Deutsch</a></td>
<td><img src="PELE/Source/Installer/assets/flags/it.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-italiano-it">Italiano</a></td>
<td><img src="PELE/Source/Installer/assets/flags/ru.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-русский-ru">Русский</a></td>
</tr>
<tr>
<td><img src="PELE/Source/Installer/assets/flags/tr.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-türkçe-tr">Türkçe</a></td>
<td><img src="PELE/Source/Installer/assets/flags/ja.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-日本語-ja">日本語</a></td>
<td><img src="PELE/Source/Installer/assets/flags/ko.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-한국어-ko">한국어</a></td>
<td><img src="PELE/Source/Installer/assets/flags/zh-CN.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-简体中文-zh-cn">简体中文</a></td>
</tr>
</table>

### Added by P.E.L.E.

<table>
<tr>
<td><img src="PELE/Source/Installer/assets/flags/uk.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-українська-uk--ua">Українська</a></td>
<td><img src="PELE/Source/Installer/assets/flags/eo.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-esperanto-eo">Esperanto</a></td>
<td><img src="PELE/Source/Installer/assets/flags/la.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-latina-la">Latina</a></td>
<td><img src="PELE/Source/Installer/assets/flags/el.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-ελληνικά-el">Ελληνικά</a></td>
</tr>
<tr>
<td><img src="PELE/Source/Installer/assets/flags/vi.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-tiếng-việt-vi">Tiếng Việt</a></td>
<td><img src="PELE/Source/Installer/assets/flags/ar.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-العربية-ar">العربية</a></td>
<td><img src="PELE/Source/Installer/assets/flags/hi.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-हिन्दी-hi">हिन्दी</a></td>
<td><img src="PELE/Source/Installer/assets/flags/th.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-ไทย-th">ไทย</a></td>
</tr>
<tr>
<td><img src="PELE/Source/Installer/assets/flags/pt-PT.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-português-portugal-pt-pt">Português (Portugal)</a></td>
<td><img src="PELE/Source/Installer/assets/flags/pl.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-polski-pl">Polski</a></td>
<td><img src="PELE/Source/Installer/assets/flags/cs.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-čeština-cs">Čeština</a></td>
<td><img src="PELE/Source/Installer/assets/flags/id.png" width="26" alt="">&nbsp; <a href="docs/idiomas/README.md#-bahasa-indonesia-id">Bahasa Indonesia</a></td>
</tr>
</table>

## Mega Pack

![Multi Language Pack](docs/mega_header.png)

**All the translation packs in one package:** 80 packs, for 79 mods and the Naruto Collection modpack, in up to 24 languages. It only translates the mods you already have installed.

**[Get it on Thunderstore](https://thunderstore.io/c/riskofrain2/p/Jaosnake/Multi_LanguagePack/)**, or **[download it here](https://github.com/Jaosnake/ror2-multi-language-pack/raw/main/mega-pack/Jaosnake-Multi_LanguagePack-1.0.2.zip)** (version 1.0.2, ZIP, 18 MB) and add it in your mod manager with **Import local mod**. Its package name is **Multi Language Pack**. [Details](mega-pack/README.md)

The version here is 1.0.2, which adds Classic Items Returns, Deku and Passive Agression. Thunderstore has 1.0.1 for now.

## Translation packs

<a href="docs/PACKS.md"><img src="docs/banner_mods_en.png" alt="Translation Packs"></a>

Each pack translates one mod: characters, skills, items and descriptions. There are 86 so far, and the installer finds the ones for your mods by itself.

**[See the 86 packs](docs/PACKS.md)**

## Help and contributing

Found a mistake or a problem? [Open an issue](https://github.com/Jaosnake/ror2-multi-language-pack/issues). Pull requests are welcome too.

<details>
<summary>Rules for editing translations</summary>

- Keep token keys, tags such as `<style=...>`, placeholders (`{0}`, `{1}`) and `\n`.
- Achievement names stay in English.
- Do not rename the base game's item or equipment tokens.
- Use the language folder and key style the mod already uses, and keep the original authors and credits.

</details>

<details>
<summary>What is in each folder</summary>

| Folder | Content |
|---|---|
| `thundermods-traduzidos/` | Source folder of each translation pack |
| `mods/` | ZIP of the latest version of each pack, by original mod, plus older loose files |
| `PELE/` | P.E.L.E. package, languages and [source code](PELE/Source/README.md) |
| `PELE.KingDBZFix/` | Compatibility plugin for the Dragon Ball characters |
| `docs/` | Pack list, instructions by language and [technical manual](docs/PELE.md) (in Portuguese) |
| [`SandGlass`](thundermods-traduzidos/Jaosnake-SandGlass/) | Auxiliary plugin |
| `R2API.Language-Source/` | Old fork, kept only because published pages link to it |

</details>

## Credits

Translations and packaging: **Jaosnake**.

Some translations were created with AI assistance and then reviewed and edited by Jaosnake. In **Starstorm 2** and **Sandswept**, Jaosnake reviewed every line of the Brazilian Portuguese translation and edited it by hand.

<details>
<summary>Mod authors and community translators</summary>

**Original mod authors include** TeamMoonstorm, SandsweptTeam, Bog, EnforcerGang, Frosthex, HasteReapr, JavAngle, nayDPz, Paladin_Alliance, PopcornFactory, public_ParticleSystem, RandomlyAwesome, Risky_Lives, Risky_Sleeps, rob, SaucySquash, TatertotticusSquad, TeaL, TeamCloudburst, TeamSillyGuy, The_Bozos, TheTimesweeper, toastyTeam, tsuyoikenko, and VelVoxelRaptor.

**Community translators credited in the original files include** Kauzok, Donitodorito, StyleMyk, Meteorite1014, Lecarde/lecarde, punch, Bagre, WockyTheWolf/JunJun_w, FyreBW/Fyrebw, Damglador, CaffeinePain, Juhnter, Lonerdev, JunJun_W, Hexxedude, tymmey, Dice, Nikto0o, Rody/FallenTroop,锅巴, and PlNK.

</details>

## License

You are free to use, copy and adapt these translations. Just credit **Jaosnake** and link to the original source: https://github.com/Jaosnake/ror2-multi-language-pack

- Translations: [CC BY 4.0](LICENSE-TRANSLATIONS.md).
- Code (P.E.L.E. plugins and tools): MIT. See [LICENSE.txt](LICENSE.txt).
- Packs for mods whose license requires it (Starstorm 2 and Sandswept, GPL-3.0) follow that license.
- Texts by the original mod authors and community translators keep their own terms.

## 🐍 More mods by Jaosnake

Enjoyed these translations? [See my other mods on Thunderstore](https://thunderstore.io/c/riskofrain2/?section=01a18fb6-adbb-bfd0-ec3e-c83e3a3e9137&search=Jaosnake).

<p align="center"><strong>⏳ IDEAS HAVE NO COPYRIGHT ⏳</strong></p>
