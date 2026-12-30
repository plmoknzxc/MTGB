#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using UnityEditor;
using UnityEngine;
using UnityEngine.SceneManagement;


// Imported view reports are optional UI fixtures, never proof of the running engine.
internal static class ArchivedViewReports
{
    internal const string Manifest = "Tools/Validation/Fixtures/ArchivedViewReports.sha256";

    internal static string Hash(byte[] bytes)
    {
        using var sha = SHA256.Create();
        return BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "").ToLowerInvariant();
    }

    internal static T Read<T>(string path)
    {
        string root = Directory.GetParent(Application.dataPath).FullName;
        string relative = Path.GetRelativePath(root, Path.GetFullPath(path)).Replace('\\', '/');
        byte[] bytes = File.ReadAllBytes(path);
        if (!File.ReadLines(Path.Combine(root, Manifest)).Contains(Hash(bytes) + "  " + relative, StringComparer.Ordinal))
            throw new InvalidDataException("存档画面来源与记录不一致，不能用于界面验证。" + relative);
        using var reader = new StreamReader(new MemoryStream(bytes), Encoding.UTF8, true);
        return JsonUtility.FromJson<T>(reader.ReadToEnd());
    }
}

[InitializeOnLoad]
public static class PresentationFamilyValidation
{
    [Serializable] private sealed class Job { public string id, type, method, result; public string[] inputs; }
    [Serializable] private sealed class Configuration { public Job[] uiJobs; }
    private const string JobsPath = "Tools/Validation/Fixtures/ArchivedPresentation.json";
    [Serializable] private sealed class Result { public string id, status, inputs, inputEvidence, message, evidence; }
    [Serializable] private sealed class RunResult
    {
        public string run, fingerprint, scope, language, unityVersion, scene;
        public int width, height;
        public List<Result> jobs = new List<Result>();
    }

    private static Configuration configuration;
    private static RunResult run;
    private static int index;
    private static double started;
    private static bool waitingForLocale;
    private static string originalLanguage;
    private static string Root => Directory.GetParent(Application.dataPath).FullName;
    private static string Latest => Path.Combine(Root, ".tools/sa-validation/archived-ui/unity-latest.json");
    private static T Read<T>(string relative) => JsonUtility.FromJson<T>(File.ReadAllText(Path.Combine(Root, relative)));

    static PresentationFamilyValidation()
    {
        AssemblyReloadEvents.beforeAssemblyReload += Interrupt;
        EditorApplication.quitting += Interrupt;
    }

    [MenuItem("MTGB/验证/机制/复测存档画面（仅界面）")]
    public static void Run()
    {
        if (run != null) { Debug.LogWarning("共用交互展示验证正在运行。"); return; }
        if (!Application.isPlaying || SceneManager.GetActiveScene().name != BattlefieldController.SceneName)
            throw new InvalidOperationException("先在 IntegratedBattlefield 场景进入运行模式；测试会替换展示的局面。");
        if (UnityEngine.Object.FindObjectsByType<OnlineMatchService>(FindObjectsSortMode.None).Any(s => s.IsInMatch))
            throw new InvalidOperationException("请先结束实际对局，再运行展示验证。");
        configuration = Read<Configuration>(JobsPath);
        if (configuration?.uiJobs == null || configuration.uiJobs.Length == 0)
            throw new InvalidDataException("未找到存档画面清单。");
        foreach (var job in configuration.uiJobs)
            foreach (var dir in job.inputs)
                if (!Directory.Exists(Path.Combine(Root, dir)))
                    throw new DirectoryNotFoundException("缺少可选的历史画面样本，无法批量复测。" + dir);
        originalLanguage = GamePreferences.Language;
        GamePreferences.SetLanguage("zh-CN");
        if (UnityEngine.Object.FindFirstObjectByType<BattlefieldController>() == null)
            new GameObject("FamilyValidationUi").AddComponent<BattlefieldController>();
        run = new RunResult {
            run = DateTime.UtcNow.ToString("yyyyMMddTHHmmssfffffffZ"),
            fingerprint = ArchivedViewReports.Hash(File.ReadAllBytes(Path.Combine(Root, JobsPath))), scope = "archived-ui-only",
            language = "zh-CN", unityVersion = Application.unityVersion,
            scene = SceneManager.GetActiveScene().name, width = Screen.width, height = Screen.height
        };
        index = -1;
        EditorApplication.update += Poll;
        Application.logMessageReceived += ObserveError;
        Debug.Log("开始存档画面复测，仅验证界面。");
        Next();
    }

    private static string InputHash(Job job)
    {
        using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        var buffer = new byte[65536];
        var paths = job.inputs
            .SelectMany(dir => Directory.GetFiles(Path.Combine(Root, dir), "*", SearchOption.AllDirectories))
            .Where(p => p.EndsWith(".json") || p.EndsWith(".jsonl"))
            .Distinct().OrderBy(p => Path.GetRelativePath(Root, p).Replace('\\', '/'), StringComparer.Ordinal);
        foreach (var path in paths)
        {
            var name = Encoding.UTF8.GetBytes(Path.GetRelativePath(Root, path).Replace('\\', '/'));
            hash.AppendData(name);
            hash.AppendData(new byte[] { 0 });
            using var source = File.OpenRead(path);
            int count;
            while ((count = source.Read(buffer, 0, buffer.Length)) > 0) hash.AppendData(buffer, 0, count);
        }
        return BitConverter.ToString(hash.GetHashAndReset()).Replace("-", "").ToLowerInvariant();
    }

    private static void Next()
    {
        index++;
        if (index >= configuration.uiJobs.Length) { Finish(); return; }
        var job = configuration.uiJobs[index];
        var result = new Result { id = job.id, status = "RUNNING" };
        run.jobs.Add(result);
        started = EditorApplication.timeSinceStartup;
        try
        {
            result.inputs = InputHash(job);
            string path = Path.Combine(Root, job.result);
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            File.WriteAllText(path, "RUNNING"); // Never inherit a previous suite's PASS.
            waitingForLocale=true;
        }
        catch (Exception error) { result.status = "FAIL"; result.message = error.GetBaseException().ToString(); }
        Save();
    }

    private static void StartCurrentJob()
    {
        waitingForLocale=false;
        try {
            var job=configuration.uiJobs[index];
            var type=AppDomain.CurrentDomain.GetAssemblies().Select(a=>a.GetType(job.type)).FirstOrDefault(t=>t!=null);
            var method = type?.GetMethods(BindingFlags.Public | BindingFlags.Static)
                .SingleOrDefault(m => m.Name == job.method && m.GetParameters().All(p => p.IsOptional));
            if (method == null) throw new MissingMethodException(job.type, job.method);
            started = EditorApplication.timeSinceStartup;
            method.Invoke(null, method.GetParameters().Select(p => p.DefaultValue).ToArray());
        } catch(Exception error) {run.jobs.Last().status="FAIL";run.jobs.Last().message=error.GetBaseException().ToString();}
    }

    private static void ObserveError(string message, string stack, LogType type)
    {
        if (run == null || run.jobs.Count == 0 || type != LogType.Exception && type != LogType.Error) return;
        var result = run.jobs.Last();
        result.status = "FAIL"; result.message = message + "\n" + stack;
    }

    private static void Poll()
    {
        if (!Application.isPlaying) { Interrupt(); return; }
        var result = run.jobs.Last();
        var job = configuration.uiJobs[index];
        if(waitingForLocale&&result.status=="RUNNING") {
            if(GamePreferences.Ready) {StartCurrentJob();Save();return;}
            if(EditorApplication.timeSinceStartup-started<8)return;
            waitingForLocale=false;result.status="FAIL";result.message="当前语言资源没有加载完成。";
        }
        string path = Path.Combine(Root, job.result);
        if (result.status == "RUNNING")
        {
            string text = File.Exists(path) ? File.ReadAllText(path) : "";
            if (text.StartsWith("PASS", StringComparison.Ordinal)) { result.status = "PASS"; result.message = text; }
            else if (text.StartsWith("FAIL", StringComparison.Ordinal)) { result.status = "FAIL"; result.message = text; }
            else if (EditorApplication.timeSinceStartup - started > 60) { result.status = "TIMEOUT"; result.message = "展示测试未产生本轮完成证据。"; }
            else return;
        }
        string folder = Path.Combine(Root, ".tools/sa-validation/archived-ui/unity", run.run, job.id);
        Directory.CreateDirectory(folder);
        File.WriteAllText(Path.Combine(folder, "result.txt"), result.message ?? result.status);
        // Screenshots are useful for review, but their presence never makes a test pass.
        foreach (var png in Directory.GetFiles(Path.GetDirectoryName(path), "*.png"))
            if (File.GetLastWriteTimeUtc(png) >= DateTime.UtcNow.AddSeconds(-(EditorApplication.timeSinceStartup - started) - 1))
                File.Copy(png, Path.Combine(folder, Path.GetFileName(png)), true);
        result.evidence = Path.GetRelativePath(Root, folder).Replace('\\', '/');
        if (result.status == "PASS" && result.inputs != InputHash(job)) { result.status = "FAIL"; result.message = "测试期间输入快照发生变化。"; }
        if (result.status == "PASS")
        {
            string inputs = Path.Combine(folder, "inputs");
            foreach (var dir in job.inputs)
                foreach (var source in Directory.GetFiles(Path.Combine(Root, dir), "*", SearchOption.AllDirectories)
                    .Where(p => p.EndsWith(".json") || p.EndsWith(".jsonl")))
                {
                    string target = Path.Combine(inputs, Path.GetRelativePath(Root, source));
                    Directory.CreateDirectory(Path.GetDirectoryName(target)); File.Copy(source, target, true);
                }
            Directory.CreateDirectory(inputs);
            result.inputEvidence = Path.GetRelativePath(Root, inputs).Replace('\\', '/');
        }
        foreach (var ui in UnityEngine.Object.FindObjectsByType<BattlefieldController>(FindObjectsSortMode.None))
        { ui.StopAllCoroutines(); ui.Present(null, 1, false, null, null, ""); }
        Save();
        Next();
    }

    private static void Save()
    {
        Directory.CreateDirectory(Path.GetDirectoryName(Latest));
        string text = JsonUtility.ToJson(run, true);
        File.WriteAllText(Latest, text);
        var archive = Path.Combine(Root, ".tools/sa-validation/archived-ui/unity", run.run);
        Directory.CreateDirectory(archive); File.WriteAllText(Path.Combine(archive, "results.json"), text);
    }

    private static void Interrupt()
    {
        if (run == null) return;
        run.jobs.Last().status = "INTERRUPTED";
        run.jobs.Last().message = "运行模式停止、编译重载或编辑器退出，不能保留 PASS。";
        Save(); Finish();
    }

    private static void Finish()
    {
        EditorApplication.update -= Poll;
        Application.logMessageReceived -= ObserveError;
        bool failed = run.jobs.Any(j => j.status != "PASS");
        run = null;
        if (!string.IsNullOrEmpty(originalLanguage)) GamePreferences.SetLanguage(originalLanguage);
        originalLanguage = null;
        Debug.Log(failed ? "存档画面验证含失败项，记录已保存。" : "存档画面验证完成，仅供界面回归使用。");
    }
}
#endif
