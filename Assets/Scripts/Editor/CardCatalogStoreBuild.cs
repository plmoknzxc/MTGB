using System;
using System.Collections.Generic;
using System.IO;
using System.Security.Cryptography;
using System.Threading;
using UnityEditor;
using UnityEditor.Build;
using UnityEditor.Build.Reporting;
using UnityEngine;

[InitializeOnLoad]
public sealed class CardCatalogStoreBuild : IPreprocessBuildWithReport
{
    public int callbackOrder => -100;
    static CardCatalogStoreBuild() { EditorApplication.playModeStateChanged += OnPlay; }
    static void OnPlay(PlayModeStateChange state)
    {
        if (state != PlayModeStateChange.ExitingEditMode) return;
        try { EnsureBuilt(); }
        catch (Exception error) { Debug.LogException(error); EditorApplication.isPlaying = false; }
    }
    public void OnPreprocessBuild(BuildReport report) { EnsureBuilt(); }

    [MenuItem("MTGB/数据/重新生成卡牌数据库")]
    public static void Rebuild() { Prepare(); }

    public static void EnsureBuilt() => CardDataFiles.Verify(Application.streamingAssetsPath);

    static void Prepare()
    {
        var timer = System.Diagnostics.Stopwatch.StartNew();
        using var scratch = new CatalogScratch();
        string stage = scratch.DirectoryPath;
        string root = CardDataFiles.Root;
        var info = CardDataFiles.ReadManifest(root);
        var cards = PrintingCatalog.Load(PrintingCatalog.ArchivePath, root,
            new List<string>(), CancellationToken.None);
        string flavor = Path.Combine(Application.streamingAssetsPath, "CardFlavor.jsonl");
        string flavorHash = Hash(flavor);
        CardFlavorCatalog.Apply(cards, flavor, CancellationToken.None);

        string generated = Path.Combine(stage, CardCatalogStore.FileName);
        string installed = Path.Combine(root, CardCatalogStore.FileName);
        string manifest = Path.Combine(root, "data.json");
        string stagedManifest = Path.Combine(stage, "data.json");
        string rulesHash = Hash(Path.Combine(Application.streamingAssetsPath, "DeckEditorRules.json"));
        CardCatalogStore.Write(generated, info.catalogHash, flavorHash, cards);
        string databaseHash = Hash(generated);
        bool writeManifest = databaseHash != info.databaseHash || rulesHash != info.deckRulesHash ||
                             flavorHash != info.flavorHash;
        info.databaseHash = databaseHash;
        info.flavorHash = flavorHash;
        info.deckRulesHash = rulesHash;
        File.WriteAllText(stagedManifest, JsonUtility.ToJson(info, true) + "\n");
        File.Copy(Path.Combine(root, "Construction.zip"), Path.Combine(stage, "Construction.zip"));
        VerifyGenerated(stage);

        // Only publish validated files. Restore both on failure so a retry never
        // starts from a partly updated player bundle.
        bool create = !File.Exists(installed);
        bool replace = !create && Hash(installed) != databaseHash;
        if (create || replace || writeManifest)
        {
            string oldDatabase = Path.Combine(stage, "old.cache");
            string oldManifest = Path.Combine(stage, "old.json");
            bool created = false;
            try
            {
                if (replace) File.Replace(generated, installed, oldDatabase);
                if (create) { File.Move(generated, installed); created = true; }
                if (writeManifest) File.Replace(stagedManifest, manifest, oldManifest);
                EnsureBuilt();
            }
            catch
            {
                if (File.Exists(oldManifest)) File.Replace(oldManifest, manifest, null);
                if (File.Exists(oldDatabase)) File.Replace(oldDatabase, installed, null);
                if (created) File.Delete(installed);
                throw;
            }
            CardDataFiles.ResetCache();
            AssetDatabase.Refresh();
        }
        EnsureBuilt();
        Debug.Log($"[Catalog build] Prepared {cards.Count} printings in {timer.ElapsedMilliseconds} ms, {new FileInfo(installed).Length:N0} bytes.");
    }

    static void VerifyGenerated(string stage)
    {
        var verify = new System.Diagnostics.ProcessStartInfo
        {
            FileName = Application.platform == RuntimePlatform.WindowsEditor ? "python" : "python3",
            WorkingDirectory = PrintingKeyUtility.ApplicationRoot,
            Arguments = $"-B -X utf8 Tools/SaBridge/card_data.py --output \"{stage}\"",
            UseShellExecute = false, CreateNoWindow = true, RedirectStandardError = true
        };
        Utf8ProcessIO.Configure(verify);
        using var child = System.Diagnostics.Process.Start(verify);
        string error = child.StandardError.ReadToEnd();
        child.WaitForExit();
        if (child.ExitCode != 0) throw new BuildFailedException("校验卡牌资源失败。" + error);
    }

    static string Hash(string path)
    {
        using (var sha = SHA256.Create()) using (var stream = File.OpenRead(path))
            return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
    }
}

// Keep publication on the project volume. Only dispose files created by this run.
internal sealed class CatalogScratch : IDisposable
{
    public string DirectoryPath { get; } = Path.GetFullPath(Path.Combine("Library", "MTGB-Catalog", Guid.NewGuid().ToString("N")));

    public CatalogScratch() => Directory.CreateDirectory(DirectoryPath);
    public void Dispose() => Directory.Delete(DirectoryPath, true);
}
