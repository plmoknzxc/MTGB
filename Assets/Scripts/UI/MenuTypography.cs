using System.Collections.Generic;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

// Only menu surfaces carry this component. The global preference binder still owns text size and language.
public sealed class MenuTypography : MonoBehaviour
{
    public enum Face { Default, Reading, Heading, Wordmark, Control }

    const string FontPath = "UI/CardTemplates/Fonts/";
    static readonly Dictionary<string,Font> native = new();
    static readonly Dictionary<string,TMP_FontAsset> sdf = new();

    internal static void Scope(Transform root)
    {
        if (root.TryGetComponent<MenuTypography>(out _)) return;
        root.gameObject.AddComponent<MenuTypography>();
        foreach (var binding in root.GetComponentsInChildren<PreferenceText>(true))
            binding.InheritMenuFace();
    }

    internal static void Use(Text text, Face face)
    {
        var binding = text.GetComponent<PreferenceText>() ?? text.gameObject.AddComponent<PreferenceText>();
        binding.SetMenuFace(face);
    }

    // A small dark rim keeps the original ink legible across bright and dark artwork.
    internal static void OutlineOnArt(Text text)
    {
        float width = Mathf.Clamp(text.fontSize * .065f, 1.2f, 2.4f);
        var distance = new Vector2(width, -width);
        Color ink = new Color32(15, 16, 24, 248);
        if (!text.TryGetComponent<Outline>(out var outline)) outline = text.gameObject.AddComponent<Outline>();
        if (outline.effectDistance != distance) outline.effectDistance = distance;
        if (outline.effectColor != ink) outline.effectColor = ink;
        outline.enabled = true;
    }

    // Share SDF presets across labels using the same atlas. Inline mana sprites keep their sprite material.
    static readonly Dictionary<(Material, bool, bool), Material> inkPresets = new();
    internal static void OutlineOnArt(TMP_Text text) => ApplyInk(text, true, false);

    internal static void ApplyInk(TMP_Text text, bool outline, bool medium)
    {
        var source = text.font?.material;
        if (source == null || !source.HasProperty(ShaderUtilities.ID_OutlineWidth)) return;
        var key = (source, outline, medium);
        if (!inkPresets.TryGetValue(key, out var preset) || preset == null)
        {
            preset = new Material(source) { name = source.name + (medium ? " (Medium)" : " (Artwork)"), hideFlags = HideFlags.DontSave };
            if (medium && source.HasProperty(ShaderUtilities.ID_FaceDilate))
                preset.SetFloat(ShaderUtilities.ID_FaceDilate, source.GetFloat(ShaderUtilities.ID_FaceDilate) + .09f);
            if (outline)
            {
                preset.SetColor(ShaderUtilities.ID_OutlineColor, new Color32(15, 16, 24, 255));
                preset.SetFloat(ShaderUtilities.ID_OutlineWidth, .18f);
                preset.EnableKeyword("OUTLINE_ON");
            }
            inkPresets[key] = preset;
        }
        if (text.fontSharedMaterial != preset) text.fontSharedMaterial = preset;
    }

    static string Key(Face face)
    {
        if (face == Face.Control) return MenuThemeCatalog.Current.ControlFont;
        if (face == Face.Wordmark) return FontPath + "NameEN";
        bool heading = face == Face.Heading;
        return FontPath + (GamePreferences.Language switch
        {
            "en-US" => heading ? "NameEN" : "RulesEN",
            "ja-JP" => heading ? "NameJP" : "RulesJP",
            _ => heading ? "NameCN" : "NameWenKaiCN"
        });
    }

    internal static Font Native(Face face)
    {
        string key = Key(face);
        string cacheKey = face == Face.Control ? MenuThemeCatalog.Current.Id + ":" + key : key;
        if (!native.TryGetValue(cacheKey,out var font))
            native[cacheKey] = font = MenuThemeCatalog.Current.Load<Font>(key);
        return font != null ? font : GamePreferences.Font;
    }

    internal static TMP_FontAsset Sdf(Face face)
    {
        string key = Key(face);
        var source = Native(face);
        if (source == null || source == GamePreferences.Font) return GamePreferences.TmpFont;
        if (face == Face.Control) key = MenuThemeCatalog.Current.Id + ":" + key;
        if (!sdf.TryGetValue(key,out var font))
        {
            font = TMP_FontAsset.CreateFontAsset(source,48,6,UnityEngine.TextCore.LowLevel.GlyphRenderMode.SDFAA,
                1024,1024,AtlasPopulationMode.Dynamic,true);
            if (font == null) return GamePreferences.TmpFont;
            font.fallbackFontAssetTable = new List<TMP_FontAsset>();
            sdf.Add(key,font);
        }
        var fallback = GamePreferences.TmpFont;
        if (fallback != null && !font.fallbackFontAssetTable.Contains(fallback)) font.fallbackFontAssetTable.Add(fallback);
        return font;
    }
}
