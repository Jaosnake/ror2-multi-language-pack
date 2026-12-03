using System;
using System.Collections;
using System.IO;
using System.Linq;
using System.Reflection;
using BepInEx;
using RoR2;
using RoR2.ConVar;
using UnityEngine;

namespace R2API;

internal static class ConsoleCommands
{
    private static bool _registered;

    internal static void Init()
    {
        On.RoR2.Console.InitConVarsCoroutine += OnConsoleInit;
    }

    internal static void Cleanup()
    {
        On.RoR2.Console.InitConVarsCoroutine -= OnConsoleInit;
    }

    private static IEnumerator OnConsoleInit(On.RoR2.Console.orig_InitConVarsCoroutine orig, RoR2.Console self)
    {
        yield return orig(self);
        RegisterCommands();
    }

    private static void RegisterCommands()
    {
        if (_registered) return;
        _registered = true;

        var console = RoR2.Console.instance;
        if (console == null) return;

        var catalogField = typeof(RoR2.Console).GetField("concommandCatalog",
            BindingFlags.Instance | BindingFlags.NonPublic);
        if (catalogField == null)
        {
            LanguagePlugin.Logger?.LogWarning("concommandCatalog field not found via reflection");
            return;
        }

        var conCommandType = typeof(RoR2.Console).GetNestedType("ConCommand", BindingFlags.NonPublic);
        if (conCommandType == null)
        {
            LanguagePlugin.Logger?.LogWarning("ConCommand nested type not found");
            return;
        }

        var catalog = catalogField.GetValue(console) as System.Collections.IDictionary;
        if (catalog == null)
        {
            LanguagePlugin.Logger?.LogWarning("concommandCatalog is null");
            return;
        }

        var flagsField    = conCommandType.GetField("flags");
        var helpTextField = conCommandType.GetField("helpText");
        var actionField   = conCommandType.GetField("action",
            BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);

        if (actionField == null)
        {
            LanguagePlugin.Logger?.LogWarning("ConCommand.action field not found");
            return;
        }

        var delegateType = actionField.FieldType;
        int registered = 0;

        foreach (var type in Assembly.GetExecutingAssembly().GetTypes())
        {
            foreach (var method in type.GetMethods(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic))
            {
                var attr = method.GetCustomAttribute<ConCommandAttribute>();
                if (attr == null) continue;

                try
                {
                    var cmd = Activator.CreateInstance(conCommandType);
                    flagsField?.SetValue(cmd, attr.flags);
                    helpTextField?.SetValue(cmd, attr.helpText);
                    actionField.SetValue(cmd, Delegate.CreateDelegate(delegateType, method));
                    catalog[attr.commandName.ToLower()] = cmd;
                    registered++;
                }
                catch (Exception ex)
                {
                    LanguagePlugin.Logger?.LogWarning($"Falha ao registrar comando '{attr.commandName}': {ex.Message}");
                }
            }
        }

        if (registered > 0)
            LanguagePlugin.Logger?.LogInfo($"Console commands registered ({registered}): /reloadlang, /langdebug, /langstatus, /langsource, /langconflicts");
    }

    [ConCommand(commandName = "reloadlang", flags = ConVarFlags.None,
        helpText = "Recarrega os JSONs do P.E.L.E.")]
    private static void CC_ReloadLang(ConCommandArgs args)
    {
        LanguageAPI.InvalidateDiskCache();
        LanguageAPI.ReloadAllLanguageFiles(Paths.PluginPath);
        Debug.Log("[R2API.Language] " + LanguageAPI.RebuildJaosnakeIndex());
        Debug.Log("[R2API.Language] /reloadlang: traducoes do P.E.L.E. recarregadas.");
    }

    [ConCommand(commandName = "langdebug", flags = ConVarFlags.None,
        helpText = "Alterna a janela de debug do R2API.Language")]
    private static void CC_LangDebug(ConCommandArgs args)
    {
        if (!LanguagePlugin.EnableDebugMenu)
        {
            Debug.Log("[R2API.Language] /langdebug: EnableDebugMenu=false no config.");
            return;
        }

        LanguageDebugUI.Toggle();
        Debug.Log("[R2API.Language] /langdebug: janela de debug alternada.");
    }

    [ConCommand(commandName = "langstatus", flags = ConVarFlags.None,
        helpText = "Exibe o status atual do R2API.Language no console")]
    private static void CC_LangStatus(ConCommandArgs args)
    {
        var langs    = string.Join(", ", LanguagePlugin.GetRegisteredCustomLangs());
        var fallback = string.Join(", ", LanguagePlugin.GetFallbackLangs());
        var current  = Language.currentLanguageName;
        var apiTokens = LanguageAPI.GetTotalCustomTokens();
        var jsonTokens = PeleJsonLoader.CountTokens();
        var langFiles = LanguageAPI.GetLanguageFileCount();
        var peleFiles = LanguageAPI.GetPeleJsonFileCount();
        var peleLangs = string.Join(", ", LanguageAPI.GetPeleLanguageFolders());
        var reload    = LanguageAPI.IsHotReloadEnabled ? "ativo" : "inativo";

        Debug.Log("[R2API.Language] === Status ===");
        Debug.Log($"  Current language: {current}");
        Debug.Log($"  Custom langs: {langs}");
        Debug.Log($"  Fallback (en): {fallback}");
        Debug.Log($"  Hot-Reload: {reload}");
        Debug.Log($"  .language files: {langFiles}");
        Debug.Log($"  PELE JSON files: {peleFiles}");
        Debug.Log($"  PELE language folders: {peleLangs}");
        Debug.Log($"  PELE JSON tokens: {jsonTokens}");
        Debug.Log($"  Dialog tokens: {apiTokens}");
        Debug.Log($"  Pack priority: {(LanguagePlugin.PackPriority ? "on (Jaosnake packs win)" : "off")}, indexed texts: {LanguageAPI.JaosnakeTextCount}, served: {LanguageAPI.PackOverrideHits}");
        Debug.Log($"  English fallback: {(LanguagePlugin.EnglishFallbackEnabled ? "on" : "off")}, English copy: {EnglishFallback.SnapshotCount} texts, served: {EnglishFallback.Served}");
        Debug.Log("[R2API.Language] ===============");
    }

    [ConCommand(commandName = "langconflicts", flags = ConVarFlags.None,
        helpText = "Gera o relatorio de tokens que existem no P.E.L.E. e em outros mods e mostra quem vence.")]
    private static void CC_LangConflicts(ConCommandArgs args)
    {
        Debug.Log("[R2API.Language] " + LanguageAPI.WriteConflictReport("console"));
    }

    [ConCommand(commandName = "langsource", flags = ConVarFlags.None,
        helpText = "langsource TOKEN – mostra o texto atual e as suas possíveis origens.")]
    private static void CC_LangSource(ConCommandArgs args)
    {
        var token = args.TryGetArgString(0);
        if (string.IsNullOrWhiteSpace(token))
        {
            Debug.Log("Uso: langsource TOKEN");
            return;
        }

        Debug.Log(LanguageAPI.DescribeToken(token));
    }
}
