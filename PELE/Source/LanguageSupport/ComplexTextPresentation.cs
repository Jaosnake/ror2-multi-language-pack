using System;
using System.Collections.Generic;
using System.IO;
using Path = System.IO.Path;
using System.Linq;
using System.Reflection;
using System.Text;
using BepInEx;
using HarmonyLib;
using RoR2;
using RoR2.UI;
using R2API;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class LanguagePreview
{
    private void RenderComplexText(string lang)
    {
        foreach (var label in rendered.Keys.ToArray())
            if (label == null || !label.isActiveAndEnabled) RemoveOverlay(label);
        foreach (var label in FindObjectsOfType<TextMeshProUGUI>()) RenderLabel(label, lang);
        foreach (var label in FindObjectsOfType<Text>()) RenderLabel(label, lang);
    }

    private void RenderLabel(Graphic label, string lang)
    {
        var content = ScreenText.ContentOf(label);
        bool requiresRenderer = label.isActiveAndEnabled && !string.IsNullOrWhiteSpace(content) && HasNewScript(content, lang);
        if (!requiresRenderer)
        {
            RemoveOverlay(label);
            return;
        }
        var source = ScreenText.From(label);
        var area = source.Area;
        if (area.x <= 0 || area.y <= 0)
        {
            RemoveOverlay(label);
            return;
        }
        Texture2D texture;
        bool waiting = false;
        if (settingsLoaded) StartRenderer();
        if (worker == null || !worker.TryGet(source, lang, Time.unscaledTime, out texture, out waiting))
        {
            // Text that changes all the time (a stats panel) needs a new drawing every time.
            // While the new one is being prepared, keep the previous drawing instead of
            // dropping back to the game font, which would flash question marks.
            if (waiting && rendered.ContainsKey(label))
                return;
            if (renderAttempted && (worker == null || worker.Unavailable))
                EnableNativeFallback(lang);
            RemoveOverlay(label);
            return;
        }
        RawImage image;
        if (!rendered.TryGetValue(label, out image))
        {
            var child = new GameObject("PELE language glyphs", typeof(RectTransform), typeof(RawImage));
            image = child.GetComponent<RawImage>();
            image.raycastTarget = false;
            var rect = image.rectTransform;
            rect.SetParent(label.rectTransform, false);
            rect.anchorMin = rect.anchorMax = new Vector2(0.5f,0.5f);
            rect.anchoredPosition = Vector2.zero;
            rendered.Add(label, image);
            originalAlpha.Add(label, label.canvasRenderer.GetAlpha());
        }
        image.texture = texture;
        var anchor = source.Alignment * 0.5f;
        var vertical = source.Vertical;
        image.rectTransform.anchorMin = image.rectTransform.anchorMax = new Vector2(anchor, vertical);
        image.rectTransform.pivot = new Vector2(anchor, vertical);
        image.color = Color.white;
        var fontHeight = texture.height * 0.5f;
        var height = Mathf.Min(area.y, Mathf.Min(fontHeight, area.x * texture.height / texture.width));
        image.rectTransform.sizeDelta = new Vector2(height * texture.width / texture.height, height);
        label.canvasRenderer.SetAlpha(0);
        // Bold or fallback-font runs are drawn by separate sub-meshes; hide
        // them too, or the original text shows through the rendered glyphs.
        foreach (var part in label.GetComponentsInChildren<TMP_SubMeshUI>())
            part.canvasRenderer.SetAlpha(0);
    }

    // Space available to the rendered glyphs. A label with no size of its own, or a
    // short wrapping label that lets TextMeshPro spill over, gets the room the game
    // already gives it: Thai, Devanagari and Arabic lines are taller than the
    // game's font, so a strict box would shrink them to an unreadable size.
    internal static Vector2 RenderArea(TextMeshProUGUI label)
    {
        var rect = label.rectTransform.rect;
        var width = rect.width > 0 ? rect.width : label.preferredWidth;
        var height = rect.height > 0 ? rect.height : label.preferredHeight;
        // Large titles already have room; only body-sized text needs the extra space.
        if (!label.enableAutoSizing && label.fontSize <= 24 &&
            label.overflowMode == TextOverflowModes.Overflow && height < label.fontSize * 2.5f)
            height *= 1.4f;
        return new Vector2(width, height);
    }

    private static bool UsesShapeText(string language) => language == "ar" || language == "hi" || language == "th";

    private static bool HasNewScript(string value, string language)
    {
        if (language == "ar") return value.Any(c => c >= '\u0600' && c <= '\u06ff');
        if (language == "hi") return value.Any(c => c >= '\u0900' && c <= '\u097f');
        return value.Any(c => c >= '\u0e00' && c <= '\u0e7f');
    }
}
