using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using UnityEngine;

// The client and the headless host share the same immutable display and construction data.
// Do not resolve relative resource names against the process working directory.
public static class CardDataFiles
{
    public const string Folder = "CardData";
    const string Bundle = "Construction.zip";
    static string root;
    public static string Root => root ??= Path.Combine(Application.streamingAssetsPath, Folder);

#if UNITY_EDITOR
    [UnityEditor.InitializeOnLoadMethod]
#endif
    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
    static void Initialize() => root = Path.Combine(Application.streamingAssetsPath, Folder);

    [Serializable]
    public sealed class Manifest
    {
        public int version, printings, resources;
        public string catalogHash, databaseHash, deckRulesHash, flavorHash, constructionHash;
    }

    public static Manifest ReadManifest(string directory)
    {
        var info = JsonUtility.FromJson<Manifest>(File.ReadAllText(Path.Combine(directory, "data.json")));
        if (info == null || info.version != 1 || info.printings <= 0 || info.resources <= 0 ||
            info.catalogHash?.Length != 64 || info.databaseHash?.Length != 64 || info.constructionHash?.Length != 64 ||
            info.deckRulesHash?.Length != 64 || info.flavorHash?.Length != 64)
            throw new InvalidDataException("卡牌数据清单无效，请检查游戏资源。");
        return info;
    }

    static void VerifyFile(string path, string expected)
    {
        using var hash = SHA256.Create();
        using var stream = File.OpenRead(path);
        string actual = BitConverter.ToString(hash.ComputeHash(stream)).Replace("-", "");
        if (!string.Equals(actual, expected, StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException("卡牌资料版本不一致，请重新生成或修复游戏资源。" + Path.GetFileName(path));
    }

    public static void Verify(string streamingAssets, bool server = false)
    {
        string directory = Path.Combine(streamingAssets, Folder);
        var info = ReadManifest(directory);
        VerifyFile(Path.Combine(directory, CardCatalogStore.FileName), info.databaseHash);
        VerifyFile(Path.Combine(directory, Bundle), info.constructionHash);
        VerifyFile(Path.Combine(streamingAssets, "DeckEditorRules.json"), info.deckRulesHash);
        if (!server) VerifyFile(Path.Combine(streamingAssets, "CardFlavor.jsonl"), info.flavorHash);
    }

    // ZipArchive is not thread safe. Fully read each small text file before releasing the lock.
    static readonly object ArchiveLock = new object();
    static ZipArchive bundle;
    static Dictionary<string, ZipArchiveEntry> entries;
    static void OpenArchive()
    {
        if (entries != null) return;
        string path = Path.Combine(Root, Bundle);
        var info = ReadManifest(Root);
        VerifyFile(path, info.constructionHash);
        var zip = new ZipArchive(new MemoryStream(File.ReadAllBytes(path), false), ZipArchiveMode.Read);
        try
        {
            var index = new Dictionary<string, ZipArchiveEntry>(StringComparer.OrdinalIgnoreCase);
            foreach (var entry in zip.Entries) index.Add(entry.FullName, entry);
            if (index.Count != info.resources) throw new InvalidDataException("组牌资源数量有误。");
            bundle = zip;
            entries = index;
        }
        catch { zip.Dispose(); throw; }
    }

    public static void ResetCache()
    {
        lock (ArchiveLock)
        {
            bundle?.Dispose();
            bundle = null;
            entries = null;
        }
    }

    public static bool Exists(string path)
    {
        if (Path.IsPathRooted(path)) return File.Exists(path);
        lock (ArchiveLock)
        {
            OpenArchive();
            return entries.ContainsKey(path.Replace('\\', '/'));
        }
    }

    public static IEnumerable<string> Files(string folder)
    {
        if (Path.IsPathRooted(folder)) return Directory.Exists(folder) ? Directory.GetFiles(folder, "*.txt") : Array.Empty<string>();
        string prefix = folder.Replace('\\', '/').TrimEnd('/') + "/";
        var names = new List<string>();
        lock (ArchiveLock)
        {
            OpenArchive();
            foreach (string name in entries.Keys)
                if (name.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) &&
                    name.IndexOf('/', prefix.Length) < 0 && name.EndsWith(".txt", StringComparison.OrdinalIgnoreCase))
                    names.Add(name);
        }
        return names;
    }

    public static IEnumerable<string> ReadLines(string path)
    {
        if (Path.IsPathRooted(path)) return File.ReadLines(path);
        lock (ArchiveLock)
        {
            OpenArchive();
            if (!entries.TryGetValue(path.Replace('\\', '/'), out var entry))
                throw new FileNotFoundException("没有找到组牌资料。", path);
            var lines = new List<string>();
            using var reader = new StreamReader(entry.Open(), Encoding.UTF8, true);
            while (reader.ReadLine() is string line) lines.Add(line);
            return lines;
        }
    }
}
