using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using Newtonsoft.Json.Linq;

// Older updaters validate two files from their previous installation on every step.
// The patch contains only their digests. Only the old updater stages these two files.
internal static class LegacyClientRetirement
{
    internal const string Record = "MTGB_Data/mtgb-retire.json";
    internal const string Metadata = "ForgeRuntime/runtime.json";
    internal const string Launcher = "ForgeRuntime/jre/bin/java.exe";

#if UNITY_STANDALONE_WIN && !UNITY_EDITOR && !UNITY_SERVER
    [UnityEngine.RuntimeInitializeOnLoadMethod(UnityEngine.RuntimeInitializeLoadType.BeforeSceneLoad)]
    static void OnInstalled()
    {
        try { Finish(Directory.GetParent(UnityEngine.Application.dataPath).FullName); }
        catch (Exception error) { UnityEngine.Debug.LogWarning("已保留旧版程序文件。" + error.Message); }
    }
#endif

    internal static bool Finish(string installation)
    {
        var root = Path.GetFullPath(installation);
        string receipt = Path.Combine(root, Record);
        string legacy = Path.Combine(root, "ForgeRuntime");
        if (!Directory.Exists(legacy) || !File.Exists(receipt)) return false;

        bool Local(string path) => (File.GetAttributes(path) & FileAttributes.ReparsePoint) == 0;
        bool ContainsOnly(string path, params string[] expected) =>
            Local(path) && Directory.EnumerateFileSystemEntries(path).Select(p => Path.GetFileName(p))
                .OrderBy(x => x, StringComparer.Ordinal).SequenceEqual(expected);
        string jre = Path.Combine(legacy, "jre");
        string bin = Path.Combine(jre, "bin");
        string metadata = Path.Combine(root, Metadata);
        string launcher = Path.Combine(root, Launcher);
        if (!Local(root) || !Local(Path.GetDirectoryName(receipt)) || !Local(receipt) ||
            new FileInfo(receipt).Length > 1024 || !ContainsOnly(legacy, "jre", "runtime.json") ||
            !ContainsOnly(jre, "bin") || !ContainsOnly(bin, "java.exe") || !Local(metadata) || !Local(launcher))
            return false;
        var descriptor = JObject.Parse(File.ReadAllText(receipt));
        bool Matches(string path, string name)
        {
            using var hash = SHA256.Create();
            using var input = File.OpenRead(path);
            return string.Equals((string)descriptor[name], BitConverter.ToString(hash.ComputeHash(input)).Replace("-", ""),
                StringComparison.OrdinalIgnoreCase);
        }
        if ((int?)descriptor["schema"] != 1 || !Matches(metadata, "metadata") || !Matches(launcher, "launcher"))
            return false;
        File.Delete(launcher);
        File.Delete(metadata);
        Directory.Delete(bin);
        Directory.Delete(jre);
        Directory.Delete(legacy);
        return true;
    }
}
