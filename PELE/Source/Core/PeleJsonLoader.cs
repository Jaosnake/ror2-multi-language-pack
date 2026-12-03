using System;
using System.IO;
using System.Collections.Generic;
using System.Linq;
using BepInEx;
using Newtonsoft.Json.Linq;

namespace R2API;

internal static class PeleJsonLoader
{
    private static Dictionary<string, Dictionary<string, string>> _lastValidFiles =
        new(StringComparer.OrdinalIgnoreCase);
    private static Dictionary<string, string[]> _languageFiles = new(StringComparer.OrdinalIgnoreCase);
    private static int _loadedTokenCount;
    private static Dictionary<string, int> _loadedTokenCounts = new(StringComparer.OrdinalIgnoreCase);

    internal static IEnumerable<string> FindSources(string language, string token)
    {
        if (!_languageFiles.TryGetValue(language, out var files)) yield break;
        foreach (var file in files.Reverse())
            if (_lastValidFiles.TryGetValue(file, out var tokens) && tokens.ContainsKey(token))
                yield return Path.GetRelativePath(Paths.PluginPath, file);
    }

    internal static void Reload()
    {
        LanguageAPI.InvalidateDiskCache();
        try
        {
            var peleDir = PelePaths.LanguageRoot(Paths.PluginPath);
            if (!Directory.Exists(peleDir)) return;

            var languages = new Dictionary<string, Dictionary<string, string>>(StringComparer.OrdinalIgnoreCase);
            var validFiles = new Dictionary<string, Dictionary<string, string>>(StringComparer.OrdinalIgnoreCase);
            var languageFiles = new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase);
            var reloadedFiles = new List<string>();
            foreach (var langDir in Directory.GetDirectories(peleDir))
            {
                var langCode = Path.GetFileName(langDir);
                if (string.IsNullOrEmpty(langCode)) continue;

                var tokens = new Dictionary<string, string>();
                languages[langCode] = tokens;
                var files = Directory.GetFiles(langDir, "*.json").OrderBy(path => path, StringComparer.OrdinalIgnoreCase).ToArray();
                languageFiles[langCode] = files;
                foreach (var jsonFile in files)
                {
                    Dictionary<string, string> fileTokens;
                    try
                    {
                        var content = File.ReadAllText(jsonFile);
                        var document = JObject.Parse(content, new JsonLoadSettings
                        {
                            DuplicatePropertyNameHandling = DuplicatePropertyNameHandling.Error
                        });
                        if (document.TryGetValue("strings", out var strings) && strings is not JObject)
                            throw new InvalidDataException("A propriedade 'strings' deve ser um objeto.");
                        fileTokens = new Dictionary<string, string>();
                        AddJsonTokens(document, fileTokens);
                        reloadedFiles.Add(jsonFile);
                    }
                    catch (Exception ex)
                    {
                        bool recovered = _lastValidFiles.TryGetValue(jsonFile, out fileTokens);
                        LanguagePlugin.Logger?.LogWarning($"JSON inválido ou indisponível: {jsonFile}. " +
                            (recovered ? "Última versão válida mantida. " : "Arquivo ignorado. ") + ex.Message);
                        if (!recovered) continue;
                    }
                    validFiles[jsonFile] = fileTokens;
                    foreach (var pair in fileTokens) tokens[pair.Key] = pair.Value;
                }
            }
            LanguageAPI.RegisterPeleJsonTokens(languages);
            _lastValidFiles = validFiles;
            var counts = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            foreach (var pair in languageFiles)
            {
                int count = pair.Value.Sum(file => validFiles.TryGetValue(file, out var fileTokens) ? fileTokens.Count : 0);
                if (count > 0) counts[pair.Key] = count;
            }
            _loadedTokenCounts = counts;
            _loadedTokenCount = counts.Values.Sum();
            _languageFiles = languageFiles;
            foreach (var file in reloadedFiles)
                LanguageHotReload.Instance.NotifyFileReloaded(file);
            if (LanguageHotReload.Instance.HasTokenListeners)
                foreach (var language in languages)
                    foreach (var token in language.Value.Keys)
                        LanguageHotReload.Instance.NotifyTokenReloaded(language.Key, token);
        }
        catch (Exception ex)
        {
            LanguagePlugin.Logger?.LogError("Erro em PeleJsonLoader.Reload: " + ex.Message);
        }
    }

    // Tokens loaded by the last successful Reload (sum over files, as logged at startup).
    internal static int CountTokens() => _loadedTokenCount;

    internal static int CountTokens(string language) =>
        _loadedTokenCounts.TryGetValue(language, out var count) ? count : 0;

    internal static Dictionary<string, int> GetLoadedTokenCounts() =>
        new Dictionary<string, int>(_loadedTokenCounts, StringComparer.OrdinalIgnoreCase);

    private static int AddJsonTokens(JObject json, Dictionary<string, string> tokens)
    {
        if (json == null) return 0;

        if (json.TryGetValue("strings", out var strings) && strings is JObject stringsObject && stringsObject.Count > 0)
            return AddTokenObject(stringsObject, tokens);

        return AddTokenObject(json, tokens, skipManifestKeys: true);
    }

    private static int AddTokenObject(JObject node, Dictionary<string, string> tokens, bool skipManifestKeys = false)
    {
        int count = 0;
        foreach (var property in node.Properties())
        {
            var key = property.Name;
            if (skipManifestKeys && (string.Equals(key, "language", StringComparison.OrdinalIgnoreCase)
                || string.Equals(key, "strings", StringComparison.OrdinalIgnoreCase)))
                continue;
            if (key.StartsWith("_", StringComparison.Ordinal))
                continue;
            if (property.Value is not JValue value || value.Type == JTokenType.Null)
                continue;

            tokens[key] = value.Type == JTokenType.String ? (string)value : value.ToString(System.Globalization.CultureInfo.InvariantCulture);
            count++;
        }
        return count;
    }
}
