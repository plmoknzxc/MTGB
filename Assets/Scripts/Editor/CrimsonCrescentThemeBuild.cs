using System;
using System.IO;
using UnityEditor;
using UnityEngine;

internal static class CrimsonCrescentThemeBuild
{
    const string Source = "Assets/ThemeSources/CrimsonCrescent";
    const string Package = "Themes/CrimsonCrescent";

    [MenuItem("MTGB/Themes/Rebuild Crimson Crescent motion")]
    internal static void Build()
    {
        const string materialPath = Source + "/CrescentIdle.mat";
        var shader = AssetDatabase.LoadAssetAtPath<Shader>(Source + "/CrimsonIdle.shader");
        if (shader == null || ShaderUtil.ShaderHasError(shader))
            throw new InvalidOperationException("猫魔女（绯红残庭）动态着色器未就绪。");
        if (AssetDatabase.LoadAssetAtPath<Material>(materialPath) == null)
            AssetDatabase.CreateAsset(new Material(shader), materialPath);
        const string output = "Library/ThemeBundles/CrimsonCrescent";
        Directory.CreateDirectory(output);
        var bundle = new AssetBundleBuild {
            assetBundleName = "mtgb-crimson-crescent",
            assetNames = new[] { materialPath },
            addressableNames = new[] { "art/CrescentIdle" }
        };
        if (BuildPipeline.BuildAssetBundles(output, new[] { bundle },
            BuildAssetBundleOptions.ChunkBasedCompression | BuildAssetBundleOptions.StrictMode,
            BuildTarget.StandaloneWindows64) == null)
            throw new InvalidOperationException("猫魔女（绯红残庭）动态资源包构建失败。");
        File.Copy(Path.Combine(output, bundle.assetBundleName), Path.Combine(Package, "art.bundle"), true);
    }

    internal static void CopyToPlayer(string themesRoot, bool firstInstall)
    {
        string destination = Path.Combine(themesRoot, "CrimsonCrescent");
        if ((!firstInstall && !Directory.Exists(destination)) ||
            string.Equals(Path.GetFullPath(Package), Path.GetFullPath(destination), StringComparison.OrdinalIgnoreCase))
            return;
        Directory.CreateDirectory(Path.Combine(destination, "audio"));
        foreach (var file in new[] { "theme.json", "art.bundle", "Arcade.jpg", "Court.jpg",
            "Crescent.jpg", "Hall.jpg", "Spire.jpg", "audio/CourtMenu.ogg",
            "audio/CourtBattle.ogg", "audio/Credits.txt" })
            File.Copy(Path.Combine(Package, file), Path.Combine(destination, file), true);
    }
}
