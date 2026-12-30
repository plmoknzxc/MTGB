using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using UnityEngine;

/// <summary>Local per-printing artwork overrides. All methods run on Unity's main thread.</summary>
public static class CardArtImportService
{
    public static string Root => Path.GetFullPath(Path.Combine(Application.persistentDataPath, "CustomCardImages"));
    public static event Action<string, int> Changed;

    public static string GetPath(CardDefinition card, int faceIndex = 0)
    {
        if (card == null || card.printingAmbiguous || !PrintingKeyUtility.TryGetPrinting(card, out var set, out var number)
            || set.IndexOfAny(new[] { '/', '\\', ':' }) >= 0 || number.IndexOfAny(new[] { '/', '\\', ':' }) >= 0)
            throw new ArgumentException("需要有效且无歧义的卡牌版本。");
        bool validFace = faceIndex == 0 || faceIndex == 1 && card.printingSplitType is ("Modal" or "Transform");
        if (card.features != null)
            foreach (var feature in card.features)
                if (feature != null && feature.faceIndex == faceIndex && faceIndex >= 0) validFace = true;
        if (!validFace) throw new ArgumentOutOfRangeException(nameof(faceIndex));
        // Existing installations may have a single override at this path.
        return PrintingKeyUtility.BuildImagePath(Root, set.ToUpperInvariant(), number, faceIndex, ".image");
    }

    public static bool TryGetPath(CardDefinition card, int faceIndex, out string path)
    {
        path = null;
        try { path = GetPath(card, faceIndex); }
        catch (ArgumentException) { return false; }
        string active = PlayerPrefs.GetString(Preference(card, faceIndex), "");
        if (active == "default") return false;
        if (active.Length != 0)
        {
            if (!PrintingKeyUtility.IsSafePathSegment(active)) return false;
            path = Path.Combine(path + ".gallery", active);
        }
        return File.Exists(path);
    }

    private static string Preference(CardDefinition card, int faceIndex) => $"CardArt.Local.{card.PrintingKey}/{faceIndex}";

    public static string[] List(CardDefinition card, int faceIndex)
    {
        string legacy = GetPath(card, faceIndex);
        string directory = legacy + ".gallery";
        var paths = Directory.Exists(directory) ? Directory.GetFiles(directory, "*.image") : Array.Empty<string>();
        Array.Sort(paths, StringComparer.Ordinal);
        return File.Exists(legacy) ? new[] { legacy }.Concat(paths).ToArray() : paths;
    }

    public static void Select(CardDefinition card, int faceIndex, string path)
    {
        string legacy = GetPath(card, faceIndex);
        if (path != null && !List(card, faceIndex).Contains(path))
            throw new InvalidDataException("找不到这张牌的本地异画。");
        string key = Preference(card, faceIndex);
        if (path == legacy || path == null && !File.Exists(legacy)) PlayerPrefs.DeleteKey(key);
        else PlayerPrefs.SetString(key, path == null ? "default" : Path.GetFileName(path));
        PlayerPrefs.Save();
        CardImageLibrary.InvalidateDisplayedArtwork();
        Changed?.Invoke(card.PrintingKey, faceIndex);
    }

    public static string Import(CardDefinition card, string sourceFile, int faceIndex = 0)
    {
        string target = GetPath(card, faceIndex);
        var info = new FileInfo(sourceFile);
        if (!info.Exists || info.Length < 8 || info.Length > 16 * 1024 * 1024)
            throw new InvalidDataException("请选择不超过 16 MiB 的 PNG 或 JPEG 卡面。");
        byte[] bytes = File.ReadAllBytes(info.FullName);
        bool jpeg = bytes[0] == 0xff && bytes[1] == 0xd8;
        bool png = bytes[0] == 137 && bytes[1] == 80 && bytes[2] == 78 && bytes[3] == 71
            && bytes[4] == 13 && bytes[5] == 10 && bytes[6] == 26 && bytes[7] == 10;
        if (!jpeg && !png) throw new InvalidDataException("图片内容不是 PNG 或 JPEG。");
        var texture = new Texture2D(2, 2);
        try
        {
            if (!texture.LoadImage(bytes, true) || texture.width < 100 || texture.height < 100
                || texture.width > 4096 || texture.height > 4096)
                throw new InvalidDataException("卡图无法解码，或尺寸不在 100～4096 像素范围内。");
        }
        finally
        {
            if (Application.isPlaying) UnityEngine.Object.Destroy(texture);
            else UnityEngine.Object.DestroyImmediate(texture);
        }
        string directory = target + ".gallery";
        Directory.CreateDirectory(directory);
        using (var hash = SHA256.Create())
            target = Path.Combine(directory, BitConverter.ToString(hash.ComputeHash(bytes)).Replace("-", "") + ".image");
        string temporary = target + "." + Guid.NewGuid().ToString("N") + ".import";
        try
        {
            if (!File.Exists(target))
            {
                File.WriteAllBytes(temporary, bytes);
                File.Move(temporary, target);
            }
        }
        finally { if (File.Exists(temporary)) File.Delete(temporary); }
        Select(card, faceIndex, target);
        return target;
    }

    public static bool Remove(CardDefinition card, int faceIndex = 0)
    {
        return TryGetPath(card, faceIndex, out string path) && Remove(card, faceIndex, path);
    }

    public static bool Remove(CardDefinition card, int faceIndex, string path)
    {
        if (!List(card, faceIndex).Contains(path)) return false;
        bool selected = TryGetPath(card, faceIndex, out string current) && current == path;
        File.Delete(path);
        if (selected) Select(card, faceIndex, null);
        return true;
    }
}
