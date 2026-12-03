using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using BepInEx;

namespace R2API;

internal static class PeleStartupDiagnostics
{
    private static readonly string[] RequiredCustomLanguages = { "la", "eo", "uk" };
    private static bool _logged;

    internal static void LogOnce()
    {
        if (_logged) return;
        _logged = true;

        try
        {
            LogPeleFolders();
            LogCyrillicFontBundle();
            LogDuplicateLanguageDlls();
        }
        catch (Exception ex)
        {
            LanguagePlugin.Logger?.LogWarning("PELE startup diagnostics falhou: " + ex.Message);
        }
    }

    private static void LogPeleFolders()
    {
        var languageRoot = PelePaths.LanguageRoot(Paths.PluginPath);
        if (!Directory.Exists(languageRoot))
        {
            LanguagePlugin.Logger?.LogWarning("PELE/Language nao encontrado: " + languageRoot);
            return;
        }

        LanguagePlugin.Logger?.LogInfo("PELE/Language encontrado: " + languageRoot);

        var tokenCounts = new List<string>();
        foreach (var lang in RequiredCustomLanguages)
        {
            var langDir = Path.Combine(languageRoot, lang);
            if (!Directory.Exists(langDir))
            {
                LanguagePlugin.Logger?.LogWarning("Idioma PELE ausente: " + langDir);
                continue;
            }

            var languageJson = Path.Combine(langDir, "language.json");
            if (!File.Exists(languageJson))
                LanguagePlugin.Logger?.LogWarning("language.json ausente para '" + lang + "': " + languageJson);

            var iconPath = Path.Combine(langDir, "icon.png");
            if (!File.Exists(iconPath))
                LanguagePlugin.Logger?.LogWarning("icon.png ausente para '" + lang + "': " + iconPath);

            tokenCounts.Add(lang + "=" + PeleJsonLoader.CountTokens(lang));
        }

        if (tokenCounts.Count > 0)
            LanguagePlugin.Logger?.LogInfo("Tokens PELE por idioma: " + string.Join(", ", tokenCounts));
    }

    private static void LogCyrillicFontBundle()
    {
        var fontPath = PelePaths.CyrillicFont(Paths.PluginPath);
        if (File.Exists(fontPath))
            LanguagePlugin.Logger?.LogInfo("PELE/Fonts/cyrillicfont encontrado.");
        else
            LanguagePlugin.Logger?.LogWarning("PELE/Fonts/cyrillicfont ausente; ucraniano pode depender de fallback.");
    }

    private static void LogDuplicateLanguageDlls()
    {
        var dlls = Directory.GetFiles(Paths.PluginPath, "R2API.Language.dll", SearchOption.AllDirectories);
        if (dlls.Length == 1)
        {
            LanguagePlugin.Logger?.LogInfo("DLL R2API.Language unica detectada.");
            return;
        }

        LanguagePlugin.Logger?.LogWarning("Detectadas " + dlls.Length + " copias de R2API.Language.dll no perfil.");
        foreach (var dll in dlls.OrderBy(path => path, StringComparer.OrdinalIgnoreCase))
            LanguagePlugin.Logger?.LogWarning("  R2API.Language.dll: " + dll);
    }
}
