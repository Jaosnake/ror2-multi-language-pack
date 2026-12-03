using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using BepInEx;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace R2API;

// Index of the texts in the Jaosnake-*_LanguagePack packages. For every language except English and the
// generic ("strings") fallback, these texts are served before anything else, so they win over the mod's own
// .language files (the official library keeps whichever file loads first), over other overlays and over the
// P.E.L.E. JSONs.
public static partial class LanguageAPI
{
    private static Dictionary<string, Dictionary<string, string>> _jaosnakeTexts = new(StringComparer.OrdinalIgnoreCase);
    private static Dictionary<string, string> _jaosnakeTextSource = new(StringComparer.OrdinalIgnoreCase);
    private static long _jaosnakeHits;

    internal static long JaosnakeTextsServed => System.Threading.Interlocked.Read(ref _jaosnakeHits);
    internal static int JaosnakeTextCount => _jaosnakeTexts.Sum(p => p.Value.Count);

    internal static bool IsJaosnakePackFolder(string folder) =>
        folder.StartsWith("Jaosnake-", StringComparison.OrdinalIgnoreCase)
        && folder.IndexOf("_LanguagePack", StringComparison.OrdinalIgnoreCase) > 0;

    internal static string RebuildJaosnakeIndex()
    {
        var timer = Stopwatch.StartNew();
        var texts = new Dictionary<string, Dictionary<string, string>>(StringComparer.OrdinalIgnoreCase);
        var source = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        var settings = new JsonLoadSettings
        {
            CommentHandling = CommentHandling.Ignore,
            DuplicatePropertyNameHandling = DuplicatePropertyNameHandling.Ignore
        };
        int folders = 0, files = 0;
        try
        {
            var plugins = Paths.PluginPath;
            foreach (var packFolder in Directory.GetDirectories(plugins).Where(d => IsJaosnakePackFolder(Path.GetFileName(d)))
                         .OrderBy(d => d, StringComparer.OrdinalIgnoreCase))
            {
                folders++;
                foreach (var file in Directory.GetFiles(packFolder, "*.language", SearchOption.AllDirectories))
                {
                    JObject document;
                    try { document = JObject.Parse(File.ReadAllText(file), settings); }
                    catch (Exception) { continue; }
                    files++;
                    foreach (var language in document.Properties())
                    {
                        if (language.Value is not JObject tokens) continue;
                        var code = language.Name;
                        if (code.Equals("strings", StringComparison.OrdinalIgnoreCase)
                            || code.Equals("generic", StringComparison.OrdinalIgnoreCase)
                            || code.Equals("en", StringComparison.OrdinalIgnoreCase)) continue;
                        // Store Ukrainian under one name; lookups try both spellings.
                        if (code.Equals("UA", StringComparison.OrdinalIgnoreCase)) code = "uk";
                        if (!texts.TryGetValue(code, out var map)) texts[code] = map = new Dictionary<string, string>(StringComparer.Ordinal);
                        foreach (var token in tokens.Properties())
                        {
                            if (token.Value.Type == JTokenType.Null || map.ContainsKey(token.Name)) continue;
                            map[token.Name] = token.Value.Type == JTokenType.String ? (string)token.Value : token.Value.ToString();
                            source[code + "\u0001" + token.Name] = Path.GetFileName(packFolder);
                        }
                    }
                }
            }
        }
        catch (Exception ex)
        {
            Log?.LogWarning("Indice dos packs do Jaosnake incompleto: " + ex.Message);
        }
        _jaosnakeTexts = texts;
        _jaosnakeTextSource = source;
        return $"Packs do Jaosnake indexados: {folders} pastas, {files} arquivos, {JaosnakeTextCount} textos em {texts.Count} idiomas ({timer.ElapsedMilliseconds} ms).";
    }

    // The language name is the game's own ("pt-BR", "FR", "UA"...); Ukrainian also matches the "uk" key.
    private static bool TryGetJaosnakeText(string language, string token, out string text)
    {
        text = null;
        if (_jaosnakeTexts.Count == 0) return false;
        if (_jaosnakeTexts.TryGetValue(language, out var map) && map.TryGetValue(token, out text)) return true;
        var alias = PelePaths.LanguageAlias(language);
        return alias != null && _jaosnakeTexts.TryGetValue(alias, out var viaAlias) && viaAlias.TryGetValue(token, out text);
    }

    internal static string JaosnakeTextSource(string language, string token)
    {
        var code = language.Equals("UA", StringComparison.OrdinalIgnoreCase) ? "uk" : language;
        return _jaosnakeTextSource.TryGetValue(code + "\u0001" + token, out var folder) ? folder : null;
    }
}
