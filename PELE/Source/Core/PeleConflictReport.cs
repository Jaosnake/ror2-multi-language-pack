using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using BepInEx;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace R2API;

// Diagnostic: which tokens exist both in the P.E.L.E. JSONs and in other mods' texts, who wins, and
// where the competing text comes from. Written to BepInEx/verificacao/pele_conflitos.json.
public static partial class LanguageAPI
{
    internal static string WriteConflictReport(string reason)
    {
        var rows = new List<(string lang, string token, string pele, string pack, string via)>();
        foreach (var pair in _peleOwnTokens)
        {
            var alias = PelePaths.LanguageAlias(pair.Key);
            foreach (var entry in pair.Value)
            {
                string found = null, via = null;
                if (_officialTokens.TryGetValue(pair.Key, out var exact) && exact.TryGetValue(entry.Key, out found)) via = pair.Key;
                else if (alias != null && _officialTokens.TryGetValue(alias, out var viaAlias) && viaAlias.TryGetValue(entry.Key, out found)) via = alias;
                else if (_officialTokens.TryGetValue(GenericLanguage, out var generic) && generic.TryGetValue(entry.Key, out found)) via = GenericLanguage;
                if (via != null) rows.Add((pair.Key, entry.Key, entry.Value, found, via));
            }
        }

        var differentAll = rows.Where(r => !string.Equals(r.pele, r.pack, StringComparison.Ordinal)).ToList();
        // Generic ("strings") texts never replace P.E.L.E. translations; they are listed apart.
        var genericIgnored = differentAll.Count(r => r.via == GenericLanguage);
        var different = differentAll.Where(r => r.via != GenericLanguage).ToList();
        var wanted = new HashSet<string>(different.Select(r => r.via + "\u0001" + r.token), StringComparer.OrdinalIgnoreCase);
        var sources = FindPackSources(wanted, different);

        var winner = LanguagePlugin.PackPriority ? "pack" : "pele";
        var byLang = new JObject();
        foreach (var group in different.GroupBy(r => r.lang, StringComparer.OrdinalIgnoreCase))
            byLang[group.Key] = group.Count();
        var bySource = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        foreach (var row in different)
            foreach (var folder in sources.TryGetValue(row.via + "\u0001" + row.token + "\u0001" + row.pack, out var list) ? list : new List<string> { "(origem nao localizada em disco)" })
                bySource[folder] = bySource.TryGetValue(folder, out var n) ? n + 1 : 1;

        var order = new JArray(BepInEx.Bootstrap.Chainloader.PluginInfos.Keys);
        var report = new JObject
        {
            ["generated"] = DateTime.Now.ToString("s"),
            ["reason"] = reason,
            ["packPriority"] = LanguagePlugin.PackPriority,
            ["winnerForDifferingTokens"] = winner,
            ["peleTokensByLanguage"] = JObject.FromObject(_peleOwnTokens.ToDictionary(p => p.Key, p => p.Value.Count)),
            ["tokensAlsoInOtherMods"] = rows.Count,
            ["identicalText"] = rows.Count - differentAll.Count,
            ["differentGenericEnglishIgnored"] = genericIgnored,
            ["differentText"] = different.Count,
            ["differentByLanguage"] = byLang,
            ["differentBySource"] = JObject.FromObject(bySource.OrderByDescending(p => p.Value).ToDictionary(p => p.Key, p => p.Value)),
            ["packOverrideLookupsSoFar"] = PackOverrideHits,
            ["pluginLoadOrder"] = order,
            ["pluginIndexR2APILanguage"] = IndexOf(order, "com.bepis.r2api.language"),
            ["pluginIndexPele"] = IndexOf(order, PluginGUID),
            ["conflicts"] = new JArray(different.Take(5000).Select(r => new JObject
            {
                ["language"] = r.lang,
                ["token"] = r.token,
                ["via"] = r.via,
                ["winner"] = winner,
                ["pele"] = Trim(r.pele),
                ["pack"] = Trim(r.pack),
                ["packSources"] = new JArray(sources.TryGetValue(r.via + "\u0001" + r.token + "\u0001" + r.pack, out var s) ? s : new List<string>())
            }))
        };

        report["languageFileConflicts"] = FindLanguageFileConflicts();

        var directory = Path.Combine(Paths.BepInExRootPath, "pele_relatorios");
        Directory.CreateDirectory(directory);
        var path = Path.Combine(directory, "pele_conflitos_" + reason + ".json");
        File.WriteAllText(path, report.ToString(Formatting.Indented));
        return $"Conflitos P.E.L.E. x outros mods ({reason}): {rows.Count} tokens em comum, {different.Count} com texto diferente no mesmo idioma, " +
               $"{genericIgnored} so com o texto generico (ingles) do mod, que nao substitui a traducao " +
               $"(vence: {(winner == "pack" ? "o texto do pack/mod" : "o texto do P.E.L.E.")}). Relatorio: pele_relatorios/pele_conflitos_{reason}.json";
    }

    // The official R2API.Language loads every *.language file in Directory.GetFiles order and keeps the
    // FIRST text it sees for a token (later files are ignored). This reproduces that order and lists the
    // tokens that two or more files define with different text, naming the file that wins.
    private static JObject FindLanguageFileConflicts()
    {
        var plugins = Paths.PluginPath;
        string[] files;
        try { files = Directory.GetFiles(plugins, "*.language", SearchOption.AllDirectories); }
        catch (Exception) { return new JObject { ["error"] = "nao foi possivel listar os .language" }; }

        var settings = new JsonLoadSettings
        {
            CommentHandling = CommentHandling.Ignore,
            DuplicatePropertyNameHandling = DuplicatePropertyNameHandling.Error
        };
        var owners = new Dictionary<string, List<(string folder, string file, string text)>>(StringComparer.OrdinalIgnoreCase);
        var brokenFiles = new JArray();
        for (int index = 0; index < files.Length; index++)
        {
            JObject document;
            try { document = JObject.Parse(File.ReadAllText(files[index]), settings); }
            catch (Exception) { brokenFiles.Add(Path.GetRelativePath(plugins, files[index])); continue; }
            var relative = Path.GetRelativePath(plugins, files[index]);
            var folder = relative.Split(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)[0];
            foreach (var language in document.Properties())
            {
                if (language.Value is not JObject tokens) continue;
                var code = language.Name.Equals("strings", StringComparison.OrdinalIgnoreCase) ? GenericLanguage : language.Name;
                foreach (var token in tokens.Properties())
                {
                    var key = code + "\u0001" + token.Name;
                    if (!owners.TryGetValue(key, out var list)) owners[key] = list = new();
                    list.Add((folder, relative, token.Value.Type == JTokenType.String ? (string)token.Value : token.Value.ToString()));
                }
            }
        }

        var pairs = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        var samples = new JArray();
        int conflicting = 0;
        foreach (var entry in owners)
        {
            var list = entry.Value;
            if (list.Count < 2) continue;
            var winner = list[0];
            var losers = list.Skip(1).Where(o => o.folder != winner.folder && !string.Equals(o.text, winner.text, StringComparison.Ordinal)).ToList();
            if (losers.Count == 0) continue;
            conflicting++;
            foreach (var loser in losers.Select(o => o.folder).Distinct())
            {
                var pair = winner.folder + "  >  " + loser;
                pairs[pair] = pairs.TryGetValue(pair, out var n) ? n + 1 : 1;
            }
            if (samples.Count < 300)
            {
                var parts = entry.Key.Split('\u0001');
                samples.Add(new JObject
                {
                    ["language"] = parts[0],
                    ["token"] = parts[1],
                    ["winner"] = winner.folder,
                    ["winnerText"] = Trim(winner.text),
                    ["ignored"] = new JArray(losers.Select(o => new JObject { ["folder"] = o.folder, ["text"] = Trim(o.text) }))
                });
            }
        }
        return new JObject
        {
            ["rule"] = "R2API.Language oficial: o primeiro .language carregado (ordem de Directory.GetFiles) vence; os seguintes sao ignorados",
            ["languageFiles"] = files.Length,
            ["unreadableOrDuplicateKeyFiles"] = brokenFiles,
            ["tokensWithDifferentTextInTwoMods"] = conflicting,
            ["winnerOverLoserCounts"] = JObject.FromObject(pairs.OrderByDescending(p => p.Value).ToDictionary(p => p.Key, p => p.Value)),
            ["samples"] = samples
        };
    }

    private static int IndexOf(JArray array, string value)
    {
        for (int i = 0; i < array.Count; i++)
            if (string.Equals((string)array[i], value, StringComparison.OrdinalIgnoreCase)) return i;
        return -1;
    }

    private static string Trim(string text) => text != null && text.Length > 160 ? text.Substring(0, 160) + "…" : text;

    // Reads the .language files on disk to name the folder (mod or pack) that carries each competing text.
    private static Dictionary<string, List<string>> FindPackSources(HashSet<string> wanted,
        List<(string lang, string token, string pele, string pack, string via)> different)
    {
        var result = new Dictionary<string, List<string>>();
        if (wanted.Count == 0) return result;
        var plugins = Paths.PluginPath;
        var settings = new JsonLoadSettings
        {
            CommentHandling = CommentHandling.Ignore,
            DuplicatePropertyNameHandling = DuplicatePropertyNameHandling.Ignore
        };
        string[] files;
        try { files = Directory.GetFiles(plugins, "*.language", SearchOption.AllDirectories); }
        catch (Exception) { return result; }
        foreach (var file in files)
        {
            JObject document;
            try { document = JObject.Parse(File.ReadAllText(file), settings); }
            catch (Exception) { continue; }
            var relative = Path.GetRelativePath(plugins, file);
            var folder = relative.Split(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)[0];
            foreach (var language in document.Properties())
            {
                if (language.Value is not JObject tokens) continue;
                var code = language.Name.Equals("strings", StringComparison.OrdinalIgnoreCase) ? GenericLanguage : language.Name;
                foreach (var token in tokens.Properties())
                {
                    if (!wanted.Contains(code + "\u0001" + token.Name)) continue;
                    var text = token.Value.Type == JTokenType.String ? (string)token.Value : token.Value.ToString();
                    var key = code + "\u0001" + token.Name + "\u0001" + text;
                    if (!result.TryGetValue(key, out var list)) result[key] = list = new List<string>();
                    if (!list.Contains(folder)) list.Add(folder);
                }
            }
        }
        return result;
    }
}
