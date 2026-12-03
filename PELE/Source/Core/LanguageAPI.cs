using System;
using System.Collections.Generic;
using System.Linq;
using System.IO;
using System.Threading;
using BepInEx;
using BepInEx.Logging;

namespace R2API;

// P.E.L.E. own token store. Only the language dialog texts live here (lowest precedence);
// the PELE/Language JSONs are registered as an official R2API.Language overlay.
public static partial class LanguageAPI
{
    public const string PluginGUID = "jaosnake.pele.language.core";
    public const string PluginName = "PELE Language Core";
    public const string PluginVersion = "2.0.0";

    public static bool Loaded => true;

    internal static ManualLogSource Log { get; set; }

    private static readonly Dictionary<string, Dictionary<string, string>> CustomLanguage = new(StringComparer.OrdinalIgnoreCase);
    private static readonly ReaderWriterLockSlim _rwLock = new(LockRecursionPolicy.NoRecursion);
    private static LanguageHotReload _hotReload;

    private static int _cachedLanguageFileCount;
    private static int _cachedPeleJsonFileCount;
    private static string[] _cachedPeleFolders;
    private static Dictionary<string, List<string>> _cachedModFiles;
    private static DateTime _diskCacheTime = DateTime.MinValue;

    private const string GenericLanguage = "generic";

    public static void AddOrUpdateToken(string key, string value)
    {
        AddOrUpdateToken(key, value, GenericLanguage);
    }

    public static void AddOrUpdateToken(string key, string value, string language)
    {
        SetHooks();

        if (string.IsNullOrEmpty(key)) throw new ArgumentNullException(nameof(key));
        if (value == null) throw new ArgumentNullException(nameof(value));
        if (string.IsNullOrEmpty(language)) language = GenericLanguage;

        _rwLock.EnterWriteLock();
        try
        {
            if (!CustomLanguage.TryGetValue(language, out var langDict))
            {
                langDict = new Dictionary<string, string>();
                CustomLanguage[language] = langDict;
            }
            langDict[key] = value;
        }
        finally
        {
            _rwLock.ExitWriteLock();
        }
    }

    public static void EnableHotReload(string directory)
    {
        SetHooks();
        _hotReload ??= LanguageHotReload.Instance;
        _hotReload.Enable(directory);
    }

    public static void DisableHotReload()
    {
        _hotReload?.Disable();
    }

    public static void ReloadAllLanguageFiles(string directory)
    {
        LanguageHotReload.Instance.ReloadNow();
    }

    #region Debug API

    internal static Dictionary<string, int> GetCustomTokenCounts()
    {
        _rwLock.EnterReadLock();
        try
        {
            var result = new Dictionary<string, int>();
            foreach (var kvp in CustomLanguage)
                result[kvp.Key] = kvp.Value.Count;
            return result;
        }
        finally { _rwLock.ExitReadLock(); }
    }

    internal static int GetTotalCustomTokens()
    {
        _rwLock.EnterReadLock();
        try
        {
            return CustomLanguage.Sum(kvp => kvp.Value.Count);
        }
        finally { _rwLock.ExitReadLock(); }
    }

    internal static void InvalidateDiskCache()
    {
        _diskCacheTime = DateTime.MinValue;
    }

    internal static void RefreshDiskCache()
    {
        _diskCacheTime = DateTime.UtcNow;

        string[] languageFiles;
        try { languageFiles = Directory.GetFiles(Paths.PluginPath, "*.language", SearchOption.AllDirectories); }
        catch (Exception ex) { Log?.LogWarning("GetLanguageFileCount: " + ex.Message); languageFiles = Array.Empty<string>(); }
        _cachedLanguageFileCount = languageFiles.Length;

        var peleDir = PelePaths.LanguageRoot(Paths.PluginPath);
        try
        {
            _cachedPeleJsonFileCount = Directory.Exists(peleDir) ? Directory.GetFiles(peleDir, "*.json", SearchOption.AllDirectories).Length : 0;
        }
        catch (Exception ex) { Log?.LogWarning("GetPeleJsonFileCount: " + ex.Message); _cachedPeleJsonFileCount = 0; }

        try
        {
            _cachedPeleFolders = Directory.Exists(peleDir) ? Directory.GetDirectories(peleDir).Select(System.IO.Path.GetFileName).ToArray() : Array.Empty<string>();
        }
        catch (Exception ex) { Log?.LogWarning("GetPeleLanguageFolders: " + ex.Message); _cachedPeleFolders = Array.Empty<string>(); }

        try
        {
            _cachedModFiles = new Dictionary<string, List<string>>(StringComparer.OrdinalIgnoreCase);
            foreach (var file in languageFiles)
            {
                var dir = new DirectoryInfo(System.IO.Path.GetDirectoryName(file));
                var modName = dir.Parent?.Name ?? dir.Name;
                if (!_cachedModFiles.TryGetValue(modName, out var list))
                {
                    list = new List<string>();
                    _cachedModFiles[modName] = list;
                }
                list.Add(file);
            }
        }
        catch (Exception ex) { Log?.LogWarning("GetModFiles: " + ex.Message); _cachedModFiles ??= new Dictionary<string, List<string>>(); }
    }

    private static void RefreshDiskCacheIfStale()
    {
        if (_diskCacheTime < DateTime.UtcNow.AddSeconds(-5)) RefreshDiskCache();
    }

    internal static int GetLanguageFileCount()
    {
        RefreshDiskCacheIfStale();
        return _cachedLanguageFileCount;
    }

    internal static int GetPeleJsonFileCount()
    {
        RefreshDiskCacheIfStale();
        return _cachedPeleJsonFileCount;
    }

    internal static string[] GetPeleLanguageFolders()
    {
        RefreshDiskCacheIfStale();
        return _cachedPeleFolders ?? Array.Empty<string>();
    }

    internal static Dictionary<string, List<string>> GetModFileGroups()
    {
        RefreshDiskCacheIfStale();
        return _cachedModFiles ?? new Dictionary<string, List<string>>();
    }

    // Token counts per language, as loaded by PeleJsonLoader (no extra disk read).
    internal static Dictionary<string, int> GetPeleTokenCounts() => PeleJsonLoader.GetLoadedTokenCounts();

    internal static bool IsHotReloadEnabled => _hotReload?.IsEnabled ?? false;

    #endregion
}
