using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using TMPro;
using UnityEngine;

internal sealed class LanguageRenderWorker : IDisposable
{
    private const int MaxPending = 64;
    private const float ResponseTimeoutSeconds = 12f;
    // A session that ran this long was healthy, so a later failure starts a new count.
    private const float HealthySeconds = 60f;
    private const int MaxRestarts = 3;
    // Time per frame spent turning finished drawings into textures (at least one is always done).
    private const long MaxDecodeMilliseconds = 4;
    private const int MaxTextureBytes = 48 * 1024 * 1024;
    private static readonly Regex StyleTags = new Regex(@"<style=([^>]+)>|</style>", RegexOptions.IgnoreCase);
    private static readonly Regex SpriteTags = new Regex(@"<sprite(?:\s|=)[^>]*>", RegexOptions.IgnoreCase);
    private readonly Dictionary<string, string> spriteImages = new Dictionary<string, string>();

    private sealed class Cached
    {
        internal Texture2D Texture;
        internal int Bytes;
        internal float LastUsed;
    }

    private readonly Dictionary<string, Cached> cache = new Dictionary<string, Cached>();
    private readonly Dictionary<string, string> pending = new Dictionary<string, string>();
    private readonly HashSet<string> queued = new HashSet<string>();
    private readonly Action<string> log;
    private readonly Action<string> warn;
    private readonly string path;
    private Session session;
    private float? waitingSince;
    private int restarts;
    private float sessionStarted;
    private float nextCleanup;
    private string suspect;
    private int nextId;
    private int textureBytes;
    private bool closed;
    internal bool Unavailable => session == null;

    private sealed class Session
    {
        internal readonly BlockingCollection<string> Requests = new BlockingCollection<string>(MaxPending);
        internal readonly ConcurrentQueue<string> Results = new ConcurrentQueue<string>();
        internal Process Process;
        internal volatile bool Failed;
        internal volatile bool Stopping;
    }

    internal LanguageRenderWorker(string path, Action<string> log, Action<string> warn)
    {
        this.log = log;
        this.warn = warn;
        this.path = path;
        session = StartSession();
    }

    private Session StartSession()
    {
        var current = new Session();
        var process = new Process { StartInfo = new ProcessStartInfo(path, "--worker") {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardInput = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true
        }};
        current.Process = process;
        process.OutputDataReceived += (_, e) => {
            if (e.Data == null) current.Failed = true;
            else if (!current.Stopping) current.Results.Enqueue(e.Data);
        };
        process.ErrorDataReceived += (_, e) => {
            if (e.Data != null && !current.Stopping) warn(e.Data);
        };
        try
        {
            process.Start();
            process.BeginOutputReadLine();
            process.BeginErrorReadLine();
            new Thread(() => WriteRequests(current)) { IsBackground = true, Name = "PELE text rendering" }.Start();
            return current;
        }
        catch
        {
            StopSession(current);
            throw;
        }
    }

    private static void WriteRequests(Session current)
    {
        try
        {
            using (var input = current.Process.StandardInput)
            {
                input.AutoFlush = true;
                foreach (var request in current.Requests.GetConsumingEnumerable())
                {
                    if (current.Stopping) break;
                    input.WriteLine(request);
                }
            }
        }
        catch (IOException) { current.Failed = true; }
        catch (InvalidOperationException) { current.Failed = true; }
    }

    // Called every frame. Returns true when at least one drawing became ready.
    internal bool Update(float now)
    {
        string response;
        bool ready = false;
        var clock = Stopwatch.StartNew();
        while (session != null && (!ready || clock.ElapsedMilliseconds < MaxDecodeMilliseconds) && session.Results.TryDequeue(out response))
        {
            var tab = response.IndexOf('\t');
            if (tab < 0) continue;
            var id = response.Substring(0, tab);
            string key;
            if (!pending.TryGetValue(id, out key)) continue;
            pending.Remove(id);
            queued.Remove(key);
            waitingSince = pending.Count > 0 ? now : (float?)null;
            Texture2D texture = null;
            if (response.Substring(tab + 1) != "-")
            {
                try
                {
                    texture = new Texture2D(2, 2, TextureFormat.RGBA32, false);
                    if (!ImageConversion.LoadImage(texture, Convert.FromBase64String(response.Substring(tab + 1)), true))
                    {
                        UnityEngine.Object.Destroy(texture);
                        texture = null;
                    }
                    if (texture != null) texture.wrapMode = TextureWrapMode.Clamp;
                }
                catch (FormatException)
                {
                    if (texture != null) UnityEngine.Object.Destroy(texture);
                    texture = null;
                }
            }
            var item = new Cached { Texture = texture, LastUsed = now,
                Bytes = texture == null ? 0 : texture.width * texture.height * 4 };
            cache.Add(key, item);
            textureBytes += item.Bytes;
            ready = true;
        }
        if (now >= nextCleanup && (cache.Count > 512 || textureBytes > MaxTextureBytes))
        {
            nextCleanup = now + 0.25f;
            foreach (var entry in cache.Where(p => now - p.Value.LastUsed > 2f).OrderBy(p => p.Value.LastUsed).ToArray())
            {
                if (cache.Count <= 384 && textureBytes <= MaxTextureBytes) break;
                if (entry.Value.Texture != null) UnityEngine.Object.Destroy(entry.Value.Texture);
                textureBytes -= entry.Value.Bytes;
                cache.Remove(entry.Key);
            }
        }
        if (session == null || closed) return ready;
        if (session.Failed || (waitingSince.HasValue && now - waitingSince.Value >= ResponseTimeoutSeconds))
        {
            warn(session.Failed ? "O processo ShapeText foi interrompido." : "O processo ShapeText deixou de responder.");
            StopSession(session);
            session = null;
            SkipRepeatedFailure(now);
            pending.Clear();
            queued.Clear();
            waitingSince = null;
            if (now - sessionStarted >= HealthySeconds) restarts = 0;
            if (restarts >= MaxRestarts)
            {
                warn("ShapeText indisponível. Textos já renderizados continuam no cache.");
                return ready;
            }
            restarts++;
            sessionStarted = now;
            try
            {
                session = StartSession();
                log("ShapeText reiniciado.");
            }
            catch (Exception error)
            {
                warn("Falha ao reiniciar ShapeText: " + error.Message);
            }
        }
        return ready;
    }

    // The renderer answers in order, so the oldest request is the one it stopped on. If the same
    // text stops it twice, leave that text to the game font instead of losing every other text.
    private void SkipRepeatedFailure(float now)
    {
        if (pending.Count == 0) return;
        var oldest = pending.OrderBy(p => int.Parse(p.Key, CultureInfo.InvariantCulture)).First().Value;
        if (oldest == suspect && !cache.ContainsKey(oldest))
            cache.Add(oldest, new Cached { LastUsed = now });
        suspect = oldest;
    }

    // waiting: the drawing was not refused, it is just not ready yet.
    internal bool TryGet(ScreenText label, string lang, float now, out Texture2D texture, out bool waiting)
    {
        texture = null;
        waiting = false;
        if (closed) return false;
        var area = label.Area;
        var width = Mathf.Clamp(Mathf.RoundToInt(area.x / 2) * 4, 16, 2048);
        var height = Mathf.Clamp(Mathf.RoundToInt(area.y / 2) * 4, 8, Mathf.Min(8192, SystemInfo.maxTextureSize));
        var size = Mathf.Clamp(Mathf.RoundToInt(label.FontSize * 2), 8, 220);
        var markup = label.Rich && label.Tmp != null ? ExpandStyles(label.Tmp) : label.Text;
        // Some game and mod texts close a style they never opened. TextMeshPro
        // ignores it; the renderer would reject the whole label.
        if (label.Rich) markup = Regex.Replace(markup, "</style>", "", RegexOptions.IgnoreCase);
        if (markup.Length > 32768) return false;
        if (label.Tmp != null && SpriteTags.IsMatch(markup))
        {
            string withSprites;
            if (!TryEmbedSprites(label.Tmp, markup, out withSprites)) return false;
            markup = withSprites;
        }
        if (label.Bold) markup = "<b>" + markup + "</b>";
        if (label.Italic) markup = "<i>" + markup + "</i>";
        var key = string.Join("\t", lang, width.ToString(CultureInfo.InvariantCulture),
            height.ToString(CultureInfo.InvariantCulture), size.ToString(CultureInfo.InvariantCulture),
            label.Wrap ? "1" : "0", label.Alignment.ToString(CultureInfo.InvariantCulture),
            "#" + ColorUtility.ToHtmlStringRGBA(label.Color), markup);
        Cached existing;
        if (cache.TryGetValue(key, out existing))
        {
            existing.LastUsed = now;
            texture = existing.Texture;
            return texture != null;
        }
        if (session == null || markup.Length > 262144) return false;
        waiting = true;
        if (pending.Count >= MaxPending || queued.Contains(key)) return false;
        var id = (++nextId).ToString(CultureInfo.InvariantCulture);
        var payload = id + "\t" + key.Substring(0, key.Length - markup.Length) +
            Convert.ToBase64String(Encoding.UTF8.GetBytes(markup));
        if (!session.Requests.TryAdd(payload)) return false;
        if (nextId == 1) log("Renderização das traduções ativada.");
        queued.Add(key);
        pending.Add(id, key);
        waitingSince ??= now;
        return false;
    }

    private bool TryEmbedSprites(TextMeshProUGUI label, string markup, out string result)
    {
        result = null;
        try
        {
            label.ForceMeshUpdate();
            var sprites = new List<TMP_CharacterInfo>();
            for (int i = 0; i < label.textInfo.characterCount; ++i)
                if (label.textInfo.characterInfo[i].elementType == TMP_TextElementType.Sprite)
                    sprites.Add(label.textInfo.characterInfo[i]);
            int index = 0;
            result = SpriteTags.Replace(markup, match => {
                if (index >= sprites.Count) return "◆";
                var info = sprites[index++];
                if (info.spriteAsset == null || info.spriteIndex < 0 || info.spriteIndex >= info.spriteAsset.spriteCharacterTable.Count)
                { return "◆"; }
                var glyph = info.spriteAsset.spriteCharacterTable[info.spriteIndex].glyph as TMP_SpriteGlyph;
                var sprite = glyph == null ? null : glyph.sprite;
                if (glyph == null) { return "◆"; }
                var source = sprite != null ? (Texture)sprite.texture : info.spriteAsset.spriteSheet;
                var glyphRect = glyph.glyphRect;
                var rect = sprite != null ? sprite.textureRect : new Rect(glyphRect.x, glyphRect.y, glyphRect.width, glyphRect.height);
                string encoded = EncodeSprite(source, rect, match.Value.IndexOf("tint=1", StringComparison.OrdinalIgnoreCase) >= 0 ? info.color : (Color32)Color.white);
                if (encoded == null) { return "◆"; }
                return "<pele-sprite=" + encoded + ">";
            });
            return index == sprites.Count;
        }
        catch (Exception error)
        {
            warn("Falha ao preparar ícone de texto: " + error.Message);
            return false;
        }
    }

    private string EncodeSprite(Texture source, Rect rect, Color32 tint)
    {
        if (source == null) return null;
        var cacheKey = source.GetInstanceID().ToString(CultureInfo.InvariantCulture) + ":" + rect.ToString() + ":" + ColorUtility.ToHtmlStringRGBA(tint);
        string cached;
        if (spriteImages.TryGetValue(cacheKey, out cached)) return cached;
        if (rect.width < 1 || rect.height < 1 || rect.width > 512 || rect.height > 512 || rect.x < 0 || rect.y < 0 || rect.xMax > source.width || rect.yMax > source.height) return null;
        var previous = RenderTexture.active;
        var target = RenderTexture.GetTemporary(source.width, source.height, 0, RenderTextureFormat.ARGB32);
        Texture2D image = null;
        try
        {
            Graphics.Blit(source, target);
            RenderTexture.active = target;
            image = new Texture2D((int)rect.width, (int)rect.height, TextureFormat.RGBA32, false);
            image.ReadPixels(rect, 0, 0);
            if (tint.r != 255 || tint.g != 255 || tint.b != 255 || tint.a != 255)
            {
                var pixels = image.GetPixels32();
                for (int i = 0; i < pixels.Length; i++)
                {
                    var c = pixels[i];
                    c.r = (byte)(c.r * tint.r / 255); c.g = (byte)(c.g * tint.g / 255);
                    c.b = (byte)(c.b * tint.b / 255); c.a = (byte)(c.a * tint.a / 255);
                    pixels[i] = c;
                }
                image.SetPixels32(pixels);
            }
            image.Apply();
            cached = Convert.ToBase64String(ImageConversion.EncodeToPNG(image));
            if (cached.Length > 65536) return null;
            spriteImages[cacheKey] = cached;
            log("Ícone de texto extraído para renderização: " + (int)rect.width + "x" + (int)rect.height + ".");
            return cached;
        }
        finally
        {
            RenderTexture.active = previous;
            RenderTexture.ReleaseTemporary(target);
            if (image != null) UnityEngine.Object.Destroy(image);
        }
    }

    private static string ExpandStyles(TextMeshProUGUI label)
    {
        var sheet = label.styleSheet;
        var defaultSheet = TMP_Settings.defaultStyleSheet;
        if (sheet == null && defaultSheet == null) return label.text;
        var definitions = new Stack<TMP_Style>();
        return StyleTags.Replace(label.text, tag => {
            if (!tag.Groups[1].Success)
            {
                var openedStyle = definitions.Count == 0 ? null : definitions.Pop();
                return openedStyle == null ? tag.Value : openedStyle.styleClosingDefinition;
            }
            var name = tag.Groups[1].Value.Trim('"', '\'');
            var style = sheet == null ? null : sheet.GetStyle(name);
            if (style == null && defaultSheet != null) style = defaultSheet.GetStyle(name);
            definitions.Push(style);
            return style == null ? tag.Value : style.styleOpeningDefinition;
        });
    }

    private static void StopSession(Session current)
    {
        current.Stopping = true;
        current.Requests.CompleteAdding();
        try
        {
            if (!current.Process.HasExited) current.Process.Kill();
        }
        catch (InvalidOperationException) { }
        catch (System.ComponentModel.Win32Exception) { }
        finally { current.Process.Dispose(); }
    }

    public void Dispose()
    {
        if (closed) return;
        closed = true;
        if (session != null) StopSession(session);
        session = null;
        foreach (var item in cache.Values)
            if (item.Texture != null) UnityEngine.Object.Destroy(item.Texture);
        cache.Clear();
    }
}
