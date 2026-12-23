using TMPro;
using UnityEngine;
using UnityEngine.UI;

// The same description for the two kinds of text a screen can have: TextMeshPro, used by the game,
// and the old Unity UI.Text, used by some mods. UI.Text neither joins Arabic letters nor writes
// them right to left, so it needs the renderer even more.
internal struct ScreenText
{
    internal string Text;
    internal bool Rich, Wrap, Bold, Italic;
    internal float FontSize;
    internal Vector2 Area;
    internal Color Color;
    internal int Alignment;   // 0 left, 1 center, 2 right
    internal float Vertical;  // 1 top, 0.5 middle, 0 bottom
    internal TextMeshProUGUI Tmp;

    internal static string ContentOf(Graphic graphic)
    {
        var tmp = graphic as TextMeshProUGUI;
        return tmp != null ? tmp.text : ((Text)graphic).text;
    }

    internal static ScreenText From(Graphic graphic)
    {
        var tmp = graphic as TextMeshProUGUI;
        return tmp != null ? From(tmp) : From((Text)graphic);
    }

    private static ScreenText From(TextMeshProUGUI label)
    {
        var horizontal = label.horizontalAlignment;
        var vertical = label.verticalAlignment;
        return new ScreenText {
            Tmp = label,
            Text = label.text,
            Rich = label.richText,
            Wrap = label.enableWordWrapping,
            Bold = (label.fontStyle & FontStyles.Bold) != 0,
            Italic = (label.fontStyle & FontStyles.Italic) != 0,
            FontSize = label.fontSize,
            Area = LanguagePreview.RenderArea(label),
            Color = label.color,
            // Preserve each control's own alignment: forcing Arabic to the right
            // makes labels collide with badges and checkboxes in the original layout.
            // The renderer still shapes Arabic with right-to-left flow.
            Alignment = horizontal == HorizontalAlignmentOptions.Center ? 1 :
                horizontal == HorizontalAlignmentOptions.Right ? 2 : 0,
            Vertical = vertical == VerticalAlignmentOptions.Top ? 1f :
                vertical == VerticalAlignmentOptions.Bottom ? 0f : 0.5f
        };
    }

    private static ScreenText From(Text label)
    {
        float fontSize = label.fontSize;
        if (label.resizeTextForBestFit)
        {
            var used = label.cachedTextGenerator.fontSizeUsedForBestFit / Mathf.Max(label.pixelsPerUnit, 0.01f);
            if (used >= 1f) fontSize = used;
        }
        var rect = label.rectTransform.rect;
        var width = rect.width;
        var height = rect.height;
        if (width <= 0 || label.horizontalOverflow == HorizontalWrapMode.Overflow) width = Mathf.Max(width, label.preferredWidth);
        if (height <= 0 || label.verticalOverflow == VerticalWrapMode.Overflow) height = Mathf.Max(height, label.preferredHeight * 1.4f);
        // Arabic, Devanagari and Thai lines are taller than the mod's font. A box cut
        // for Latin text would shrink them to an unreadable size: take the size the
        // box was made for and let the drawing spill a little above and below.
        int lines = (label.text ?? "").Split('\n').Length;
        if (label.resizeTextForBestFit)
            fontSize = Mathf.Max(fontSize, Mathf.Min(label.resizeTextMaxSize, rect.height / (lines * 1.15f)));
        var needed = fontSize * lines * 1.7f;
        if (height < needed) height = Mathf.Min(needed, height * (lines == 1 ? 1.9f : 1.2f));
        int anchor = (int)label.alignment;
        return new ScreenText {
            Text = label.text,
            Rich = label.supportRichText,
            Wrap = label.horizontalOverflow == HorizontalWrapMode.Wrap,
            Bold = label.fontStyle == FontStyle.Bold || label.fontStyle == FontStyle.BoldAndItalic,
            Italic = label.fontStyle == FontStyle.Italic || label.fontStyle == FontStyle.BoldAndItalic,
            FontSize = fontSize,
            Area = new Vector2(width, height),
            Color = label.color,
            Alignment = anchor % 3,
            Vertical = 1f - anchor / 3 * 0.5f
        };
    }
}
