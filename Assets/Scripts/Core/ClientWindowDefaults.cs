using UnityEngine;

public static class ClientWindowDefaults
{
    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
    private static void Initialize()
    {
#if UNITY_STANDALONE_WIN && !UNITY_EDITOR
        if (Application.isBatchMode || ReplayExportWorker.IsWorker) return;
        foreach (string argument in System.Environment.GetCommandLineArgs())
            if (argument.StartsWith("-screen-", System.StringComparison.OrdinalIgnoreCase)) return;
        const string initialized = "Display.AdaptiveWindowInitialized";
        if (PlayerPrefs.HasKey(initialized)) return;
        RectInt work = Screen.mainWindowDisplayInfo.workArea;
        if (work.width <= 0 || work.height <= 0) return;
        Vector2Int size = InitialWindowSize(work);
        bool oldDefault = Screen.width == 1280 && Screen.height == 720;
        if (oldDefault || Screen.fullScreenMode != FullScreenMode.Windowed ||
            Screen.width > work.width || Screen.height > work.height)
            Screen.SetResolution(size.x, size.y, FullScreenMode.Windowed);
        PlayerPrefs.SetInt(initialized, 1);
        PlayerPrefs.Save();
#endif
    }

    internal static Vector2Int InitialWindowSize(RectInt work)
    {
        // Leave space for the window frame and keep the entire board on screen.
        int units = Mathf.Max(1, Mathf.Min(160, Mathf.Min((work.width - 32) / 16, (work.height - 48) / 9)));
        return new Vector2Int(units * 16, units * 9);
    }
}
