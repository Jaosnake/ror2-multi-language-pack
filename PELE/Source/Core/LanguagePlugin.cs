using System;
using System.Collections.Generic;
using System.IO;
using BepInEx;
using BepInEx.Configuration;
using BepInEx.Logging;
using HarmonyLib;
using RoR2;
using UnityEngine;

namespace R2API;

[BepInPlugin(LanguageAPI.PluginGUID, LanguageAPI.PluginName, LanguageAPI.PluginVersion)]
[BepInDependency("com.bepis.r2api.language", "1.1.0")]
public sealed class LanguagePlugin : BaseUnityPlugin
{
    internal static new ManualLogSource Logger { get; set; }
    internal static bool EnableDebugMenu => _enableDebugMenu?.Value ?? false;
    internal static bool EnableVerboseLogging => _enableVerboseLogging?.Value ?? false;
    internal static bool EnableHotReload => _enableHotReload?.Value ?? true;

    private Harmony _harmony;
    private bool _applicationQuitting;
    private Action<List<string>> _collectLanguageRootFoldersHandler;
    private static ConfigEntry<bool> _enableDebugMenu;
    private static ConfigEntry<bool> _enableVerboseLogging;
    private static ConfigEntry<bool> _enableHotReload;
    private static ConfigEntry<bool> _packPriority;
    private static ConfigEntry<bool> _englishFallback;
    private static ConfigEntry<bool> _conflictReport;
    private bool _conflictReportDone;

    // Beta: translation packs (and mods' own .language files) win over P.E.L.E. JSONs for the same token.
    internal static bool EnglishFallbackEnabled => _englishFallback?.Value ?? true;
    internal static bool PackPriority => _packPriority?.Value ?? true;

    private void Awake()
    {
        Logger = base.Logger;
        LanguageAPI.Log = Logger;
        BindConfig();
        Application.quitting += MarkApplicationQuitting;
        Logger.LogInfo("P.E.L.E. Language Core inicializado.");

        if (EnableDebugMenu)
            LanguageDebugUI.Create();
        LanguagePauseMenu.Init();
        ConsoleCommands.Init();

        _collectLanguageRootFoldersHandler = folders =>
        {
            var pelePath = PelePaths.LanguageRoot(BepInEx.Paths.PluginPath);
            if (Directory.Exists(pelePath))
            {
                folders.Add(pelePath);
                LogVerbose("Pasta PELE/Language registrada: " + pelePath);
            }
        };
        Language.collectLanguageRootFolders += _collectLanguageRootFoldersHandler;

        try
        {
            _harmony = new Harmony("jaosnake.r2api.language");
            _harmony.PatchAll(typeof(CustomLanguageRegistration));
            _harmony.PatchAll(typeof(CyrillicFontSupport));
            _harmony.PatchAll(typeof(EnglishFallback));
            LogVerbose("Harmony patches aplicados");
        }
        catch (Exception ex)
        {
            Logger.LogError("Falha ao aplicar Harmony patches: " + ex.Message);
        }
    }

    private void OnEnable()
    {
        try
        {
            LanguageAPI.SetHooks();
        }
        catch (Exception ex)
        {
            Logger.LogError("P.E.L.E. nao conseguiu se integrar ao R2API.Language instalado (versao esperada: 1.1.0). " +
                "Os idiomas do P.E.L.E. ficam indisponiveis ate uma atualizacao. Detalhe: " + (ex.InnerException?.Message ?? ex.Message));
            return;
        }

        try { Logger.LogInfo(LanguageAPI.RebuildJaosnakeIndex()); }
        catch (Exception ex) { Logger.LogWarning("Indice dos packs do Jaosnake falhou: " + ex.Message); }
        ReloadPeleJsonFiles();
        Logger.LogInfo("PELE JSONs carregados no startup (" + PeleJsonLoader.CountTokens() + " tokens)");
        PeleStartupDiagnostics.LogOnce();

        if (EnableHotReload)
        {
            var pluginPath = BepInEx.Paths.PluginPath;
            LanguageAPI.EnableHotReload(pluginPath);


            Logger.LogInfo("Hot-Reload habilitado! Pressione F5 para recarregar manualmente.");
        }
        else
        {
            Logger.LogInfo("Hot-Reload desabilitado por config.");
        }
    }

    private void MarkApplicationQuitting() => _applicationQuitting = true;

    private void OnDisable()
    {
        // The language integration is process-wide. Keep the official overlay alive through teardown.
        LanguageAPI.DisableHotReload();
        Language.collectLanguageRootFolders -= _collectLanguageRootFoldersHandler;

    }

    private void OnDestroy()
    {
        LanguageAPI.DisableHotReload();
        Application.quitting -= MarkApplicationQuitting;
        Language.collectLanguageRootFolders -= _collectLanguageRootFoldersHandler;

        LanguageDebugUI.DestroyInstance();
        LanguagePauseMenu.Cleanup();
        ConsoleCommands.Cleanup();
        if (!_applicationQuitting)
            _harmony?.UnpatchSelf();
    }

    private void Update()
    {
        // Diagnostic, off by default: it reads every .language file again and can freeze the game for a moment.
        // One conflict report per session, after the other mods had time to register their texts.
        if (!_conflictReportDone && _conflictReport.Value && Time.realtimeSinceStartup > 25f)
        {
            _conflictReportDone = true;
            try { Logger.LogInfo(LanguageAPI.WriteConflictReport("startup")); }
            catch (Exception ex) { Logger.LogWarning("Relatorio de conflitos falhou: " + ex.Message); }
        }

        if (EnableHotReload && Input.GetKeyDown(KeyCode.F5))
        {
            Logger.LogInfo("F5 pressionado! Recarregando traducoes do P.E.L.E...");
            LanguageAPI.ReloadAllLanguageFiles(BepInEx.Paths.PluginPath);
            Logger.LogInfo(LanguageAPI.RebuildJaosnakeIndex());
            Logger.LogInfo("Recarregamento concluido!");
        }
    }

    public static void ReloadPeleJsonFiles()
    {
        PeleJsonLoader.Reload();
    }

    internal static string[] GetRegisteredCustomLangs() => CustomLanguageRegistration.GetRegisteredCustomLangs();
    internal static string[] GetFallbackLangs() => CustomLanguageRegistration.GetFallbackLangs();
    public static string FixCultureName(string name) => CustomLanguageRegistration.FixCultureName(name);

    internal static void LogVerbose(string message)
    {
        if (EnableVerboseLogging)
            Logger?.LogInfo(message);
    }

    private void BindConfig()
    {
        _packPriority = Config.Bind(
            "PELE",
            "PackPriority",
            true,
            "When a translation pack or a mod's own .language file has the same token as a P.E.L.E. JSON, use the pack text. Set to false for the old behavior (P.E.L.E. text first).");

        _englishFallback = Config.Bind(
            "PELE",
            "EnglishFallback",
            true,
            "Show the English text for a token no language has (instead of the raw token). Used only after every translation had its chance.");

        _conflictReport = Config.Bind(
            "PELE",
            "ConflictReport",
            false,
            "Write a report of texts that P.E.L.E. and other mods both define, 25 seconds after the game starts. For translators; can freeze the game for a moment.");

        _enableHotReload = Config.Bind(
            "PELE",
            "EnableHotReload",
            true,
            "Enable F5/manual and file watcher language reload.");

        _enableDebugMenu = Config.Bind(
            "PELE",
            "EnableDebugMenu",
            false,
            "Enable the F6 PELE debug window.");

        _enableVerboseLogging = Config.Bind(
            "PELE",
            "EnableVerboseLogging",
            false,
            "Enable extra diagnostic logs for PELE hooks and UI layout.");
    }
}

