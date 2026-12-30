#if UNITY_EDITOR
using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.AddressableAssets;
using UnityEditor.AddressableAssets.Settings;
using UnityEditor.Build.Reporting;
using UnityEngine;

public static class ClientBuildMenu
{
    private static bool building;
    internal static string[] ClientScenes() => EditorBuildSettings.scenes
        .Where(scene => scene.enabled).Select(scene => scene.path).ToArray();
    internal static BuildReport BuildWindowsClient(string executable, BuildOptions options)
    {
        SaRuntimeFiles.VerifyDistribution(Application.streamingAssetsPath, false);
        EnsureCleanOutput(Path.GetDirectoryName(Path.GetFullPath(executable)));
        const BuildTarget target = BuildTarget.StandaloneWindows64;
        if (EditorUserBuildSettings.activeBuildTarget != target &&
            !EditorUserBuildSettings.SwitchActiveBuildTarget(BuildTargetGroup.Standalone,target))
            throw new InvalidOperationException("Could not activate the Windows client build target.");
        UnityEngine.AddressableAssets.Initialization.AddressablesRuntimeProperties.ClearCachedPropertyValues();
        var settings = AddressableAssetSettingsDefaultObject.Settings;
        var previous = settings.BuildAddressablesWithPlayerBuild;
        try
        {
            settings.BuildAddressablesWithPlayerBuild = AddressableAssetSettings.PlayerBuildOption.BuildWithPlayer;
            var report = BuildPipeline.BuildPlayer(new BuildPlayerOptions {
                scenes = ClientScenes(), locationPathName = executable, target = target,
                subtarget = (int)StandaloneBuildSubtarget.Player, options = options
            });
            if (report.summary.result == BuildResult.Succeeded) {
                string root = Path.GetDirectoryName(Path.GetFullPath(executable));
                CopyClientNotices(root);
                string examples=Path.Combine(root,"Puzzles","Examples");
                Directory.CreateDirectory(examples);
                foreach(string file in Directory.GetFiles(Path.Combine("Puzzles","Examples")))
                    File.Copy(file,Path.Combine(examples,Path.GetFileName(file)),true);
                string data=Path.Combine(Path.GetDirectoryName(Path.GetFullPath(executable)),Path.GetFileNameWithoutExtension(executable)+"_Data");
                string streaming = Path.Combine(data,"StreamingAssets");
                CardDataFiles.Verify(streaming);
                SaRuntimeFiles.VerifyDistribution(streaming, false);
                File.WriteAllText(Path.Combine(data,"mtgb-version.txt"),PlayerSettings.bundleVersion);
            }
            return report;
        }
        finally { settings.BuildAddressablesWithPlayerBuild = previous; }
    }
    // Release output is separate from the development/validation player.
    public static void BuildReleaseFromCommandLine()
    {
        string[] args = Environment.GetCommandLineArgs();
        int index = Array.IndexOf(args, "-clientOutput");
        if (index < 0 || index + 1 >= args.Length)
            throw new ArgumentException("Expected -clientOutput <new output directory>.");
        BuildReleasePlayer(args[index + 1]);
    }
    public static void BuildReleasePlayer(string outputDirectory)
    {
        string root = Path.GetFullPath(outputDirectory);
        if (Directory.Exists(root) && Directory.EnumerateFileSystemEntries(root).Any())
            throw new InvalidOperationException("Release output must be empty.");
        Directory.CreateDirectory(root);
        BuildReport report = BuildWindowsClient(Path.Combine(root,"MTGB.exe"),BuildOptions.None);
        if (report.summary.result != BuildResult.Succeeded)
            throw new InvalidOperationException("MTGB release player build failed.");
        CopySampleDecks(root);
        CopyVideoToolsTo(root);
        ReplayVideoExportJob.EditorWorkerExecutable=Path.Combine(root,"MTGB.exe");
        Debug.Log("MTGB release player built: " + root);
    }
    private static void CopyClientNotices(string root)
    {
        CopyNotices(root);
        string target=Path.Combine(root,"Licenses","Fonts");
        Directory.CreateDirectory(target);
        const string fonts="Assets/Resources/UI/CardTemplates/Fonts";
        foreach(string file in Directory.GetFiles(fonts)) {
            string name=Path.GetFileName(file);
            if(name.EndsWith("-OFL.txt",StringComparison.Ordinal)||name is "ARPHICPL.TXT" or "README.md" or "open-fonts.json")
                File.Copy(file,Path.Combine(target,name),true);
        }
        File.Copy("Assets/Fonts/Noto-OFL.txt",Path.Combine(target,"Noto-OFL.txt"),true);
    }

    internal static void CopyNotices(string root)
    {
        foreach(string name in new[]{"LICENSE","THIRD_PARTY_NOTICES.md"})
            File.Copy(name,Path.Combine(root,name),true);
        string dataLicense=Path.Combine(root,"Licenses","Forge");Directory.CreateDirectory(dataLicense);
        File.Copy("ThirdParty/CardData/LICENSE",Path.Combine(dataLicense,"LICENSE"),true);
        File.Copy("Docs/OpenSourceAndDistribution.zh-CN.md",Path.Combine(root,"SOURCE_CODE.md"),true);
    }
    [MenuItem("MTGB/构建/Windows 客户端（开发版）")]
    public static void BuildValidationPlayer()
    {
        if (building) return;
        building = true;
        EditorApplication.delayCall += () => {
            try { BuildPlayer(); }
            finally { building = false; }
        };
    }
    private static void BuildPlayer()
    {
        string root = Path.GetFullPath("Builds/ClientValidation");
        Directory.CreateDirectory(root);
        BuildReport report = BuildWindowsClient(Path.Combine(root,"MTGB.exe"),BuildOptions.Development);
        if (report.summary.result != BuildResult.Succeeded) throw new InvalidOperationException("MTGB validation player build failed.");
        CopySampleDecks(root);
        CopyVideoToolsTo(root);
        ReplayVideoExportJob.EditorWorkerExecutable=Path.Combine(root,"MTGB.exe");
        Debug.Log("MTGB validation player built: " + root);
    }

    // Ship the encoder with the player. A successful developer PATH lookup is
    // not evidence that the installed client has its required dependency.
    public static void CopyVideoToolsTo(string root)
    {
        string source=Path.GetFullPath("VideoTools");
        if(!File.Exists(Path.Combine(source,"ffmpeg.exe")))
            throw new FileNotFoundException("Client export requires VideoTools/ffmpeg.exe and its distribution notices.");
        string target=Path.Combine(Path.GetFullPath(root),"VideoTools");
        if(string.Equals(source,target,StringComparison.OrdinalIgnoreCase))return;
        CopyTree(source,target);
    }

    internal static void EnsureCleanOutput(string root)
    {
        // Old development builds may share an output directory with personal data.
        if (Directory.Exists(Path.Combine(root, "ForgeRuntime")))
            throw new InvalidOperationException("输出目录含旧版运行文件，请使用新的构建目录。");
    }

    private static void CopySampleDecks(string root)
    {
        Directory.CreateDirectory(Path.Combine(root, "Decks"));
        foreach (string name in new[] { "Starter.mdk", "README.md" })
        {
            string source = Path.Combine(DeckRepository.DeckRoot, name);
            if (File.Exists(source)) File.Copy(source, Path.Combine(root, "Decks", name), true);
        }
    }

    private static void CopyTree(string source, string target)
    {
        Directory.CreateDirectory(target);
        foreach (string file in Directory.GetFiles(source))
        {
            var from = new FileInfo(file);
            var to = new FileInfo(Path.Combine(target, from.Name));
            if (!to.Exists || from.Length != to.Length || from.LastWriteTimeUtc != to.LastWriteTimeUtc)
                File.Copy(file, to.FullName, true);
        }
        foreach (string directory in Directory.GetDirectories(source)) CopyTree(directory, Path.Combine(target, Path.GetFileName(directory)));
    }
}
#endif
