using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using UnityEditor;
using UnityEngine;
using UnityEngine.UI;

// Opt-in Play Mode check of the labels actually rendered, including labels
// whose creator bypasses NativeText. The normal player has no polling cost.
public static class BattlefieldLanguageSweep
{
    const string Menu = "MTGB/验证/扫描本次对局的英文";
    const string Report = "Temp/BattlefieldLanguageSweep.txt";
    static readonly HashSet<string> findings = new(StringComparer.Ordinal);
    static bool running;
    static double next;
    static int samples;

    [MenuItem("MTGB/验证/检查全卡池的中文卡文")]
    public static void CheckCatalogRules()
    {
        if(!Application.isPlaying || !GamePreferences.Ready || GamePreferences.Language!="zh-CN")
            throw new InvalidOperationException("请进入运行模式，等中文界面加载完成后再检查。");
        var catalog=CardDatabaseRepository.LoadAll();
        var results=new List<string>();
        var shortWords=new Regex(@"[A-Za-z]{2,}");
        // Chapter numerals and mana symbols are valid in otherwise Chinese rules.
        var notation=new Regex(@"<[^>]*>|\{[^{}]*\}|(?<![A-Za-z])(?:I{1,3}|IV|VI{0,3}|IX|XIII)(?![A-Za-z])");
        void InspectRules(string key,string name,string text) {
            if(!string.IsNullOrWhiteSpace(text) && shortWords.IsMatch(notation.Replace(text," ")))
                results.Add(key+"\t"+name+"\t"+text.Replace("\r","").Replace("\n","\\n"));
        }
        using(BattleTextDiagnostics.DeferIntermediate()) {
            foreach(var group in catalog.GroupBy(c=>(c.cardName,c.description,c.cardTypes))) {
                var card=group.First();
                InspectRules(card.PrintingKey,card.cardName,GamePreferences.CardRules(card));
            }
            foreach(var group in catalog.SelectMany(c=>c.features??Enumerable.Empty<CardFeatureDefinition>())
                        .Where(f=>f!=null).GroupBy(f=>(f.cardName,f.description,f.cardTypes))) {
                var face=group.First();
                InspectRules("牌面",face.cardName,GamePreferences.FeatureRules(face));
            }
        }
        string summary=$"检查 {catalog.Count()} 个印刷版本，{results.Count} 条文字含待核对的拉丁字母。";
        File.WriteAllLines("Temp/ChineseCatalogRules.tsv",new[]{summary}.Concat(results));
        Debug.Log(summary);
    }

    static string LocateGeneratedScripts()
    {
        string configured=Environment.GetEnvironmentVariable("MTGB_SA_CARDS");
        string cargo=Environment.GetEnvironmentVariable("CARGO_TARGET_DIR");
        string[] sources=!string.IsNullOrEmpty(configured) ? new[]{configured} : new[]{
            string.IsNullOrEmpty(cargo)?null:Path.Combine(cargo,"mtgb-cards.rs"),
            "Tools/SaBridge/target/mtgb-cards.rs", ".tools/sa-check-current/build-cache/mtgb-cards.rs"
        };
        string registry=Path.Combine(Application.streamingAssetsPath,"SaRuntime","printings.tsv");
        foreach(string source in sources)
        {
            if(string.IsNullOrEmpty(source) || !File.Exists(source))continue;
            string keys=Path.Combine(Path.GetDirectoryName(Path.GetFullPath(source)), "mtgb-printings.tsv");
            if(File.Exists(keys) && File.ReadLines(keys).SequenceEqual(File.ReadLines(registry).Skip(1)))
                return source;
        }
        throw new InvalidDataException("未找到与当前印刷表一致的 SA 脚本，请先生成 SA 卡牌数据。");
    }

    [MenuItem("MTGB/验证/检查全卡池的中文选择提示")]
    public static void CheckScriptTargets()
    {
        if(!Application.isPlaying || !GamePreferences.Ready || GamePreferences.Language!="zh-CN")
            throw new InvalidOperationException("请进入运行模式，等中文界面加载完成后再检查。");
        var scripts=LocateGeneratedScripts();
        var prompts=new SortedDictionary<string,string>(StringComparer.Ordinal);
        var pattern=new Regex(@"(?:^|\|)\s*(TgtPrompt|SelectPrompt|ChoicePrompt|OptionalAbilityPrompt|OptionalPrompt|PrimaryPrompt|OptionQuestion|OptionPrompt)\$\s*([^|\r\n]+)");
        // The SA generator uses JSON string literals for the script fields of
        // ordinary cards, specialized faces and mode-only materials.
        foreach(string suffix in new[]{"", ".faces", ".variants", ".materials", ".stickers"})
        {
            string file=scripts+suffix;
            int number=0;
            foreach(string line in File.ReadLines(file))
            {
                number++;
                if(!line.Contains("Prompt$") && !line.Contains("Question$")) continue;
                foreach(Match entry in pattern.Matches(Regex.Unescape(line)))
                    prompts.TryAdd(entry.Groups[1].Value+"\t"+entry.Groups[2].Value.Trim(),Path.GetFileName(file)+":"+number);
            }
        }
        if(prompts.Count==0)throw new InvalidDataException("未找到卡牌脚本中的目标提示。");

        var host=new GameObject("TargetPromptValidation");
        host.SetActive(false);
        try {
            var board=host.AddComponent<BattlefieldController>();
            const System.Reflection.BindingFlags binding=System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Instance;
            var request=new DuelRequest{kind="InputSelectTargets",options=Array.Empty<DuelOption>()};
            typeof(BattlefieldController).GetField("view",binding).SetValue(board,new DuelSeatView{request=request});
            var render=typeof(BattlefieldController).GetMethod("NativeDisplayText",binding);
            var failures=new List<string>();
            foreach(var pair in prompts) {
                string[] fields=pair.Key.Split('\t');
                request.kind=fields[0] switch {"TgtPrompt"=>"InputSelectTargets","OptionQuestion" or "OptionPrompt" or "OptionalAbilityPrompt"=>"InputConfirm",_=>"InputSelectEntitiesFromList"};
                request.message=fields[1];
                string text=(string)render.Invoke(board,new object[]{request.message});
                if(string.IsNullOrWhiteSpace(text)||Regex.IsMatch(text,@"[A-Za-z]{2,}"))
                    failures.Add(pair.Value+"\t"+pair.Key+"\t"+text);
            }
            string summary=$"选择提示 {prompts.Count} 种，待核对 {failures.Count} 种";
            File.WriteAllLines("Temp/ChineseTargetPrompts.tsv",new[]{summary}.Concat(failures));
            if(failures.Count>0)throw new InvalidDataException(summary+"。见 Temp/ChineseTargetPrompts.tsv");
            Debug.Log(summary);
        } finally {UnityEngine.Object.Destroy(host);}
    }

    [MenuItem(Menu)]
    public static void Toggle()
    {
        if (running) { Stop(); return; }
        if (!EditorApplication.isPlaying) { Debug.Log("请在运行游戏后开始扫描。"); return; }
        findings.Clear();
        samples = 0;
        next = 0;
        running = true;
        EditorApplication.update += Tick;
        EditorApplication.playModeStateChanged += OnMode;
    }

    static void OnMode(PlayModeStateChange mode)
    {
        if (mode == PlayModeStateChange.ExitingPlayMode) Stop();
    }

    static void Tick()
    {
        if (EditorApplication.timeSinceStartup < next) return;
        next = EditorApplication.timeSinceStartup + .25;
        if (!GamePreferences.Ready || GamePreferences.Language == "en-US" || !BattlefieldController.IsBattlefieldSceneActive) return;
        samples++;
        Scan(findings, "");
    }

    static void Scan(HashSet<string> results, string context)
    {
        foreach (var label in UnityEngine.Object.FindObjectsByType<Text>(FindObjectsSortMode.None)) Inspect(label, label.text, results, context);
        foreach (var label in UnityEngine.Object.FindObjectsByType<TMPro.TextMeshProUGUI>(FindObjectsSortMode.None)) Inspect(label, label.text, results, context);
    }

    static void Inspect(Graphic label, string value, HashSet<string> results, string context)
    {
        if (!label.isActiveAndEnabled || label.canvas == null || label.canvasRenderer.cull ||
            label.canvasRenderer.GetInheritedAlpha() < .01f || string.IsNullOrEmpty(value)) return;
        string plain = Regex.Replace(value, @"</?(?:color|size|b|i|sprite|material|quad)\b[^>]*>|\{[^{}]+\}", " ").Trim();
        // A localized label can still contain an untranslated one-word action.
        // Strip markup attributes first (status links include internal link IDs).
        string visible=Regex.Replace(plain,@"</?(?:link|u)\b[^>]*>","");
        bool shortAction=Regex.IsMatch(visible,@"(?<![A-Za-z])(?:Discard|Sacrifice|Exile|Choose|Reveal|Untap|Targeting|Attacker|Scry|Surveil|Proliferate|Cranked|Plotted)(?![A-Za-z])",RegexOptions.IgnoreCase);
        if (!BattleTextDiagnostics.IsUntranslatedDisplay(visible) && !visible.Contains("Forge AI") && !shortAction) return;
        string path = AnimationUtility.CalculateTransformPath(label.transform, label.canvas.rootCanvas.transform);
        results.Add(context + path + "\t" + plain.Replace("\r", "").Replace("\n", " / "));
    }

    // Takes the receiving player's DuelSeatView snapshots with their own requests.
    // Run in an isolated Play Mode battlefield with no room or replay attached.
    public static IEnumerator ReplaySnapshots(BattlefieldController board, string[] paths, string reportPath)
    {
        if (!Application.isPlaying || !GamePreferences.Ready || GamePreferences.Language == "en-US" ||
            board == null || OnlineMatchService.Instance?.IsInMatch == true || paths == null || paths.Length == 0)
            throw new InvalidOperationException("A localized preview battlefield and at least one seat snapshot are required.");
        var results = new HashSet<string>(StringComparer.Ordinal);
        int scanned = 0;
        File.WriteAllText(reportPath, "Running");
        foreach (string path in paths)
        {
            var view = JsonUtility.FromJson<DuelSeatView>(File.ReadAllText(path));
            if (view?.players == null || view.players.Length == 0 || view.seat < 1 || view.awaitingInput && view.request?.options == null)
                throw new InvalidDataException("Invalid seat snapshot: " + path);
            board.Present(view, view.seat, view.awaitingInput, null, null, "");
            yield return null;
            Canvas.ForceUpdateCanvases();
            Scan(results, path + "\t");
            scanned++;
        }
        File.WriteAllLines(reportPath, new[] { $"snapshots={scanned} candidates={results.Count}" }.Concat(results.OrderBy(s => s, StringComparer.Ordinal)));
    }

    public static void Stop()
    {
        if (!running) return;
        running = false;
        EditorApplication.update -= Tick;
        EditorApplication.playModeStateChanged -= OnMode;
        File.WriteAllLines(Report, new[] { $"samples={samples} candidates={findings.Count}" }.Concat(findings.OrderBy(s => s, StringComparer.Ordinal)));
        Debug.Log($"战场英文扫描完成，采样 {samples} 次，发现 {findings.Count} 条待核对文本。{Report}");
    }
}
