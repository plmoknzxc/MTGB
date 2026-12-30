#if UNITY_EDITOR
using System;
using System.IO;
using Unity.Pipeline.Commands;
using UnityEditor;
using UnityEngine;

public static class MTGBValidationRunner
{
    private static bool running, exitWhenDone;
    private static int stage;
    private static double deadline;
    public static void ScheduleForAutomation() => Begin(false);
    [MenuItem("MTGB/验证/基础运行检查")]
    public static void ValidateFromMenu() => Begin(false);
    [CliCommand("mtgb_validate_project", "Validate SA catalog, persistent session and process isolation")]
    public static void ValidateFromCli() => Begin(false);
    public static void ValidateFromCommandLine() => Begin(true);
    private static void Begin(bool exit)
    {
        if (running) throw new InvalidOperationException("Project validation is running.");
        running = true; exitWhenDone = exit;
        Directory.CreateDirectory("Temp"); File.WriteAllText("Temp/project-validation-result.txt", "RUNNING");
        try
        {
            SaSessionValidation.ValidateCatalog();
            SaSessionValidation.ValidateSession();
            stage = 1; deadline = EditorApplication.timeSinceStartup + 180;
            EditorApplication.update += Tick;
        }
        catch (Exception error) { Finish(error); }
    }
    private static void Tick()
    {
        try
        {
            if (EditorApplication.timeSinceStartup > deadline) throw new TimeoutException("SA validation timed out.");
            if (stage == 1 && !SaSessionValidation.IsRunning)
            {
                if (SaSessionValidation.LastError != null) throw SaSessionValidation.LastError;
                DuelIsolationValidation.Run(); stage = 2;
            }
            else if (stage == 2 && !DuelIsolationValidation.IsRunning)
            {
                if (DuelIsolationValidation.LastError != null) throw DuelIsolationValidation.LastError;
                Finish(null);
            }
        }
        catch (Exception error) { Finish(error); }
    }
    private static void Finish(Exception error)
    {
        EditorApplication.update -= Tick; running = false;
        File.WriteAllText("Temp/project-validation-result.txt", error?.ToString() ?? "PASS");
        if (error != null) Debug.LogException(error);
        else Debug.Log("MTGB SA project validation passed. Run Windows network smoke separately.");
        if (exitWhenDone) EditorApplication.Exit(error == null ? 0 : 1);
    }
}
#endif
