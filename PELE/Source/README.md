# P.E.L.E. 1.1.0 source

- [Core](Core/) registers the additional languages, loads P.E.L.E. JSON translations and integrates with the official R2API.Language at runtime.
- [LanguageSupport](LanguageSupport/) manages fonts, flags, selectors, HUD refresh and the ShapeText process.
- [ShapeText source and Windows build instructions](LanguageSupport/README.md).
- [KingModUtilities compatibility plugin](../../PELE.KingDBZFix/) for the separate Goku, Vegeta and Trunks translation packs.
- [Base game and DLC translations](../Language/), [complex-script translations and assets](../LanguageSupport/), and [Cyrillic font](../Fonts/).
- [Greek and Vietnamese Starstorm 2 samples](Examples/Starstorm2/) for Coffee Bag, Guarding Amulet and Relic of Mass. These belong to the separate pilot LanguagePack.

The historical [R2API.Language fork](../../R2API.Language-Source/) predates this architecture. A 1.1.0 installation uses the official dependency and the separate P.E.L.E. assemblies. The [Thunderstore upload ZIP](../../mods/PELE/Jaosnake-PELE-1.1.0-THUNDERSTORE.zip) preserves the audited runtime code and resources. Its SHA-256 is `762cf990ba1201a3c8d9f2a070f7f277692f2ab5d6e045061edbc7d2203616a2`.

## Build the game plugins on Windows

Use a .NET SDK with C# 12 support. Set `PELE_GAME_MANAGED` to the game's `Risk of Rain 2_Data/Managed` directory and `PELE_BUILD_BEPINEX` to the BepInEx directory of a build profile with the dependencies in [manifest.json](../manifest.json). The core references a generated `MMHOOK_RoR2.dll` under `plugins/MMHOOK/` and Newtonsoft.Json from the RoR2BepInExPack. The example MSBuild properties also let you point to a separate Steam library or profile.

From this directory in PowerShell:

```powershell
dotnet build Core/R2API.Language.csproj -c Release "-p:GameManagedPath=$env:PELE_GAME_MANAGED" "-p:PeleBuildBepInEx=$env:PELE_BUILD_BEPINEX"
dotnet build LanguageSupport/LanguageSupport.csproj -c Release "-p:GameManaged=$env:PELE_GAME_MANAGED" "-p:ProfileBepInEx=$env:PELE_BUILD_BEPINEX"
```

The core must be built first. Both projects build deterministically without debug information, so the DLLs carry no build-machine paths. The projects write to their own `bin/Release/netstandard2.1/` directories. Keep game DLLs and the official R2API.Language DLL in the profile as references/dependencies. The archive records the exact distributed files and install paths. See the [technical manual (PT-BR)](../../docs/PELE.md) for runtime diagnosis.

## Validate a translation file

```text
python validate_translation_pack.py reference.json translation.json
```

Use a verified reference in the supported JSON format. The validator checks duplicate keys, placeholder names and counts, and supported markup in the translated keys. Review the meaning in context and verify the result in-game.
