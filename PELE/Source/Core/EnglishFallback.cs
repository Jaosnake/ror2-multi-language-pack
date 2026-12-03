using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using RoR2;

namespace R2API;

// When the game leaves English it drops the English strings from memory, so a token that exists only in a
// mod's English file shows up as the raw token (for example ITEM_ADAPTIVEARMOR_NAME) in every other
// language. This keeps a copy of the English text and uses it only as the very last resort, after every
// translation (packs, P.E.L.E., the game, the mods) had its chance.
internal static class EnglishFallback
{
    private static readonly FieldInfo StringsField = AccessTools.Field(typeof(Language), "stringsByToken");
    private static Dictionary<string, string> _snapshot;
    private static bool _loading;
    private static long _served;

    internal static long Served => System.Threading.Interlocked.Read(ref _served);
    internal static int SnapshotCount => _snapshot?.Count ?? 0;

    private static Dictionary<string, string> StringsOf(Language language) =>
        StringsField?.GetValue(language) as Dictionary<string, string>;

    // Copy the English text just before the game unloads it.
    [HarmonyPrefix]
    [HarmonyPatch(typeof(Language), "UnloadStrings")]
    private static void BeforeUnload(Language __instance)
    {
        if (_loading || !ReferenceEquals(__instance, Language.english)) return;
        var strings = StringsOf(__instance);
        if (strings != null && strings.Count > 100) _snapshot = new Dictionary<string, string>(strings);
    }

    [HarmonyPostfix]
    [HarmonyPatch(typeof(Language), "GetLocalizedStringByToken")]
    private static void AfterLookup(Language __instance, string token, ref string __result)
    {
        if (!LanguagePlugin.EnglishFallbackEnabled || _loading || string.IsNullOrEmpty(token)) return;
        if (!string.Equals(__result, token, StringComparison.Ordinal)) return;
        var english = Language.english;
        if (english == null || ReferenceEquals(__instance, english)) return;

        // English still in memory (the player started in English): use it directly.
        var live = StringsOf(english);
        if (live != null && live.Count > 100)
        {
            if (live.TryGetValue(token, out var liveText)) Use(liveText, ref __result);
            return;
        }

        _snapshot ??= LoadEnglishOnce(english);
        if (_snapshot != null && _snapshot.TryGetValue(token, out var text)) Use(text, ref __result);
    }

    private static void Use(string text, ref string result)
    {
        System.Threading.Interlocked.Increment(ref _served);
        result = text;
    }

    // The player started in another language: load English once, copy it and unload it again.
    private static Dictionary<string, string> LoadEnglishOnce(Language english)
    {
        _loading = true;
        try
        {
            english.LoadStrings();
            var strings = StringsOf(english);
            var copy = strings != null ? new Dictionary<string, string>(strings) : null;
            english.UnloadStrings();
            return copy;
        }
        catch (Exception ex)
        {
            LanguagePlugin.Logger?.LogWarning("Ingles de reserva nao pode ser carregado: " + ex.Message);
            return null;
        }
        finally
        {
            _loading = false;
        }
    }
}
