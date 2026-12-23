using System;
using System.Collections.Generic;
using System.IO;
using Path = System.IO.Path;
using System.Linq;
using BepInEx;
using RoR2;
using R2API;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

[BepInPlugin("jaosnake.pele.language.support", "PELE Language Support", "1.0.2")]
[BepInDependency("jaosnake.pele.language.core", "2.0.0")]
public sealed partial class LanguagePreview : BaseUnityPlugin
{
    private bool ready;
    private ExtendedScriptFont FallbackFont;
    private bool settingsLoaded;
    private float next;
    private float lastScan;
    private string lastLanguage;
    private string renderer;
    private bool renderAttempted;
    private LanguageRenderWorker worker;
    private readonly Dictionary<Graphic, RawImage> rendered =
        new Dictionary<Graphic, RawImage>();
    private readonly Dictionary<Graphic, float> originalAlpha =
        new Dictionary<Graphic, float>();

    private void Awake()
    {
        try
        {
            var assets = Path.Combine(Path.GetDirectoryName(Info.Location), "assets");
            renderer = Path.Combine(Path.GetDirectoryName(Info.Location), "renderer", "ShapeText.exe");
            LoadSelectorFlags(assets);
            RoR2Application.onLoadFinished += OnGameLoaded;
            ready = true;
            FallbackFont = new ExtendedScriptFont(Path.Combine(assets, "NotoSans.ttf"), Logger);
        }
        catch (Exception error) { Logger.LogError(error); }
    }

    private void LateUpdate()
    {
        if (!ready || Language.currentLanguage == null) return;
        var now = Time.unscaledTime;
        // Collect finished drawings every frame and show them right away; looking for new text on
        // the whole screen is the expensive part, so that stays on a timer.
        if (worker != null && worker.Update(now)) next = Mathf.Min(next, lastScan + 0.05f);
        if (now < next) return;
        lastScan = now;
        next = now + 0.25f;
        var lang = Language.currentLanguage.name;
        if (lastLanguage != lang)
        {
            Logger.LogInfo("Idioma ativo: " + lang);
            bool refreshHud = lastLanguage != null;
            lastLanguage = lang;
            FallbackFont?.EnsureRegistered();
            CustomLanguageRegistration.EnsureAdditionalLanguages();
            foreach (var label in rendered.Keys.ToArray()) RemoveOverlay(label);
            if (refreshHud) RefreshHudLanguage();
        }
        if (UsesShapeText(lang)) RenderComplexText(lang);
    }


}
