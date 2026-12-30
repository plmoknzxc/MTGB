#if UNITY_EDITOR
using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEditor.AddressableAssets;
using UnityEditor.AddressableAssets.Settings;
using UnityEngine;

public static class DedicatedServerBuildMenu
{
    private const string DefaultOutput = "Builds/Server/MTGBServer.exe";
    private const string LinuxOutput = "Builds/LinuxServer/MTGBServer";
    private const string PendingKey = "MTGB.DedicatedBuild.Pending";
    private static bool building;
    [Serializable] private sealed class PendingBuild { public string output; public BuildTarget target; }

    [MenuItem("MTGB/构建/Windows 独立服务器")]
    public static void BuildFromMenu()
    {
        if (building) return;
        QueueBuild(DefaultOutput, BuildTarget.StandaloneWindows64);
    }

    [MenuItem("MTGB/构建/Linux 独立服务器")]
    public static void BuildLinuxFromMenu()
    {
        if (building) return;
        QueueBuild(LinuxOutput, BuildTarget.StandaloneLinux64);
    }

    private static void QueueBuild(string output, BuildTarget target)
    {
        SessionState.SetString(PendingKey, JsonUtility.ToJson(new PendingBuild { output = output, target = target }));
        EditorApplication.delayCall += ResumePendingBuild;
    }

    [InitializeOnLoadMethod]
    private static void AfterReload()
    {
        if (!string.IsNullOrEmpty(SessionState.GetString(PendingKey, ""))) EditorApplication.delayCall += ResumePendingBuild;
    }

    private static void ResumePendingBuild()
    {
        string json = SessionState.GetString(PendingKey, "");
        if (building || string.IsNullOrEmpty(json)) return;
        if (EditorApplication.isCompiling) { EditorApplication.delayCall += ResumePendingBuild; return; }
        var pending = JsonUtility.FromJson<PendingBuild>(json);
        if (EditorUserBuildSettings.activeBuildTarget != pending.target)
        {
            if (!EditorUserBuildSettings.SwitchActiveBuildTarget(BuildTargetGroup.Standalone, pending.target))
                throw new InvalidOperationException("无法切换服务器构建平台。");
            EditorApplication.delayCall += ResumePendingBuild;
            return;
        }
        SessionState.EraseString(PendingKey);
        building = true;
        try { Build(pending.output, pending.target); }
        finally { building = false; }
    }

    public static void BuildFromCommandLine()
    {
        bool linux = string.Equals(ReadArgument("-serverPlatform"), "linux", StringComparison.OrdinalIgnoreCase);
        string output = ReadArgument("-serverOutput") ?? (linux ? LinuxOutput : DefaultOutput);
        Build(output, linux ? BuildTarget.StandaloneLinux64 : BuildTarget.StandaloneWindows64);
    }

    public static void Build(string output, BuildTarget target)
    {
        bool linux = target == BuildTarget.StandaloneLinux64;
        if (!linux && target != BuildTarget.StandaloneWindows64) throw new ArgumentException("不支持的专用服务器平台。", nameof(target));
        VerifySource(linux);
        if (!BuildPipeline.IsBuildTargetSupported(BuildTargetGroup.Standalone, target))
            throw new InvalidOperationException("请先安装对应平台的 Dedicated Server 构建模块。");
        string fullOutput = Path.GetFullPath(output);
        string root = Path.GetDirectoryName(fullOutput);
        ClientBuildMenu.EnsureCleanOutput(root);
        Directory.CreateDirectory(root);
        string[] scenes = { "Assets/Scenes/DedicatedServer.unity" };

        var options = new BuildPlayerOptions
        {
            scenes = scenes,
            locationPathName = fullOutput,
            target = target,
            subtarget = (int)StandaloneBuildSubtarget.Server,
            // App UI supplies this constraint on all of its runtime assemblies.
            extraScriptingDefines = new[] { "APP_UI_EDITOR_ONLY" },
            options = BuildOptions.None
        };
        var appUiPlugins = PluginImporter.GetImporters(target)
            .Where(plugin => plugin.assetPath.StartsWith("Packages/com.unity.dt.app-ui/", StringComparison.Ordinal)).ToArray();
        var addressables = AddressableAssetSettingsDefaultObject.Settings;
        var previousAddressables = addressables.BuildAddressablesWithPlayerBuild;
        BuildReport report;
        try
        {
            // Native App UI plugins are preloaded independently of managed references.
            foreach (var plugin in appUiPlugins) plugin.SetIncludeInBuildDelegate(_ => false);
            addressables.BuildAddressablesWithPlayerBuild = AddressableAssetSettings.PlayerBuildOption.DoNotBuildWithPlayer;
            report = BuildPipeline.BuildPlayer(options);
        }
        finally
        {
            foreach (var plugin in appUiPlugins) plugin.SetIncludeInBuildDelegate(null);
            addressables.BuildAddressablesWithPlayerBuild = previousAddressables;
        }
        if (report.summary.result != BuildResult.Succeeded)
        {
            throw new InvalidOperationException($"Dedicated server build failed: {report.summary.result}");
        }
        // Display translations, art indexes and addressable UI bundles belong to clients.
        string streaming = Path.Combine(Path.GetDirectoryName(fullOutput), Path.GetFileNameWithoutExtension(fullOutput) + "_Data", "StreamingAssets");
        PrepareStreamingAssets(streaming, linux);
        ClientBuildMenu.CopyNotices(root);
        if (linux)
            File.Copy("Tools/Server/Run-DedicatedServer.sh", Path.Combine(root, "run-server.sh"), true);
        Debug.Log($"MTGB dedicated server built at {fullOutput}");
    }

    // Unity first copies all client assets. Keep the host's construction data and
    // replace the entire worker directory so the opposite platform never ships.
    private static void PrepareStreamingAssets(string streaming, bool linux)
    {
        if (Directory.Exists(streaming))
        {
            if ((File.GetAttributes(streaming) & FileAttributes.ReparsePoint) != 0)
                throw new InvalidOperationException("拒绝清理链接指向的服务器资源目录。");
            string safeRoot = Path.GetFullPath(streaming).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
            foreach (string entry in Directory.GetFileSystemEntries(streaming))
            {
                if (Path.GetFileName(entry) is CardDataFiles.Folder or "DeckEditorRules.json" or
                    "DeckFormats" or "SealedBoosters.json" or "SealedBoosters.LICENSE.txt") continue;
                string fullEntry = Path.GetFullPath(entry);
                if (!fullEntry.StartsWith(safeRoot, StringComparison.OrdinalIgnoreCase) || (File.GetAttributes(entry) & FileAttributes.ReparsePoint) != 0)
                    throw new InvalidOperationException("拒绝清理输出目录之外的资源。");
                if (Directory.Exists(entry)) Directory.Delete(fullEntry, true); else File.Delete(fullEntry);
            }
        }
        string source = RuntimeSource(linux);
        string worker = SaRuntimeFiles.WorkerName(linux);
        string destination = Directory.CreateDirectory(Path.Combine(streaming, SaRuntimeFiles.Folder)).FullName;
        foreach (string file in new[] { worker, SaRuntimeFiles.Table, "Rust-Licenses.txt", "SA-LICENSE.txt", "SA-NOTICE.txt" })
            File.Copy(Path.Combine(source, file), Path.Combine(destination, file), true);
        if (linux) File.Copy(Path.Combine(source, worker + "-relay"), Path.Combine(destination, worker + "-relay"), true);
        CardDataFiles.Verify(streaming, true);
        SaRuntimeFiles.VerifyDistribution(streaming, linux);
    }

    private static string RuntimeSource(bool linux) => linux ? ".tools/sa-server-linux" : Path.Combine(Application.streamingAssetsPath, SaRuntimeFiles.Folder);

    private static void VerifySource(bool linux)
    {
        string source = RuntimeSource(linux);
        string worker = Path.Combine(source, SaRuntimeFiles.WorkerName(linux));
        if (!File.Exists(worker)) throw new FileNotFoundException("缺少对应平台的 SA 对局程序。", worker);
        if (linux && !File.Exists(worker + "-relay"))
            throw new FileNotFoundException("缺少 Linux 共享卡库启动程序，请重新构建 SA。", worker + "-relay");
        SaRuntimeFiles.ReadVerified(worker, out _);
        if (linux)
        {
            // Both manifests pin the same printing rows, with a platform-specific executable digest.
            SaRuntimeFiles.VerifyDistribution(Application.streamingAssetsPath, false);
            string Rows(string folder) => File.ReadLines(Path.Combine(folder, SaRuntimeFiles.Table)).First().Split('\t')[2];
            if (Rows(source) != Rows(RuntimeSource(false)))
                throw new InvalidDataException("Linux 对局程序与客户端的印刷表不一致。");
        }
    }

    private static string ReadArgument(string name)
    {
        string[] args = Environment.GetCommandLineArgs();
        for (int i = 0; i < args.Length - 1; i++)
        {
            if (string.Equals(args[i], name, StringComparison.OrdinalIgnoreCase)) return args[i + 1];
        }
        return null;
    }
}
#endif
