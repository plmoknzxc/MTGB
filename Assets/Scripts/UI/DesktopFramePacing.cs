using UnityEngine;
#if UNITY_STANDALONE_WIN && !UNITY_EDITOR
using System;
using System.Runtime.InteropServices;
using UnityEngine.Rendering;
#endif

public sealed class DesktopFramePacing : MonoBehaviour
{
    internal static bool IsMinimized { get; private set; }

#if UNITY_STANDALONE_WIN && !UNITY_EDITOR
    const int ForegroundRate = 60;
    const int BackgroundRate = 30;
    const int MinimizedRenderRate = 5;
    IntPtr window;
    double nextWindowCheck;

    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();

    void OnEnable() => Apply(Application.isFocused);
    void OnApplicationFocus(bool focused) => Apply(focused);

    void Update()
    {
        // Windows can minimize or restore the player without a Unity focus event.
        if (Time.realtimeSinceStartupAsDouble >= nextWindowCheck)
            Apply(Application.isFocused);
    }

    void Apply(bool focused)
    {
        nextWindowCheck = Time.realtimeSinceStartupAsDouble + 0.5;
        if (!WindowsPlayerWindow.IsCurrent(window))
            window = WindowsPlayerWindow.Find(out _);
        IsMinimized = window != IntPtr.Zero && IsIconic(window);
        if (window != IntPtr.Zero) focused = window == GetForegroundWindow();
        int rate = focused && !IsMinimized ? ForegroundRate : BackgroundRate;
        int interval = IsMinimized ? BackgroundRate / MinimizedRenderRate : 1;
        if (Application.targetFrameRate != rate) Application.targetFrameRate = rate;
        if (OnDemandRendering.renderFrameInterval != interval) OnDemandRendering.renderFrameInterval = interval;
    }
#endif
}

#if UNITY_STANDALONE_WIN && !UNITY_EDITOR
internal static class WindowsPlayerWindow
{
    [DllImport("kernel32.dll")] static extern uint GetCurrentProcessId();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string windowClass, string title);

    internal static bool IsCurrent(IntPtr window) => window != IntPtr.Zero &&
        GetWindowThreadProcessId(window, out uint owner) != 0 && owner == GetCurrentProcessId();

    internal static IntPtr Find(out uint thread)
    {
        uint process = GetCurrentProcessId();
        IntPtr candidate = IntPtr.Zero;
        while ((candidate = FindWindowExW(IntPtr.Zero, candidate, "UnityWndClass", null)) != IntPtr.Zero)
        {
            thread = GetWindowThreadProcessId(candidate, out uint owner);
            if (owner == process) return candidate;
        }
        thread = 0;
        return IntPtr.Zero;
    }
}
#endif
