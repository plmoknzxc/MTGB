#if UNITY_EDITOR
using System;
using System.IO;
using UnityEditor;
using UnityEditor.Build.Reporting;

// Keep the old batch-mode entry point, with the same packaging checks as a normal build.
public static class InteractionSnapshotBuildDelta
{
    public static void Run()
    {
        bool server = Array.IndexOf(Environment.GetCommandLineArgs(), "-snapshot-server") >= 0;
        string root = Path.GetFullPath(server ? "Builds/LinuxServerInteractionFixV19" : "Builds/ClientInteractionFixV19");
        ValidateBase(root, server);
        if (server)
        {
            if (EditorUserBuildSettings.activeBuildTarget != BuildTarget.StandaloneLinux64)
                throw new InvalidOperationException("请使用 Linux64 构建目标更新专用服务器。");
            DedicatedServerBuildMenu.Build(Path.Combine(root, "MTGBServer"), BuildTarget.StandaloneLinux64);
        }
        else
        {
            var report = ClientBuildMenu.BuildWindowsClient(Path.Combine(root, "MTGB.exe"), BuildOptions.None);
            if (report.summary.result != BuildResult.Succeeded)
                throw new InvalidOperationException("Snapshot delta build failed");
        }
        UnityEngine.Debug.Log("SNAPSHOT DELTA BUILT " + root);
    }

    internal static void ValidateBase(string root, bool server)
    {
        ClientBuildMenu.EnsureCleanOutput(root);
        if (!File.Exists(Path.Combine(root, server ? "MTGBServer" : "MTGB.exe")))
            throw new InvalidOperationException("找不到可更新的构建，请先完成一次完整构建。");
        string streaming = Path.Combine(root, server ? "MTGBServer_Data" : "MTGB_Data", "StreamingAssets");
        SaRuntimeFiles.VerifyDistribution(streaming, server);
        CardDataFiles.Verify(streaming, server);
    }
}
#endif
