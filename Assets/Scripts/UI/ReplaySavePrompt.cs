using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

public sealed class ReplaySavePrompt : MonoBehaviour
{
    private static ReplaySavePrompt instance;
    private readonly Queue<MatchReplay> pending = new Queue<MatchReplay>();
    private RectTransform box;
    private Text message;
    private InputField nameInput;
    readonly Queue<ReplayPayload> files=new();
    public static void Enqueue(MatchReplay replay)=>Enqueue(replay,null);
    internal static void Enqueue(MatchReplay replay,ReplayPayload file)
    {
        if (GamePreferences.AutoSaveReplays)
        {
            try { Save(replay,file,ReplayRepository.DefaultName(replay));file?.Dispose();return; }
            catch (Exception e) { Debug.LogWarning("录像自动保存失败：" + e.Message); }
        }
        if (instance == null)
        {
            var canvas = ReplayWidgets.Canvas("SaveReplay", 950);
            DontDestroyOnLoad(canvas.gameObject);
            instance = canvas.gameObject.AddComponent<ReplaySavePrompt>(); instance.Build();
        }
        instance.pending.Enqueue(replay);instance.files.Enqueue(file);
        if (instance.pending.Count == 1) instance.ShowNext();
    }
    private static void Save(MatchReplay replay,ReplayPayload file,string name){
        if(file==null)ReplayRepository.Save(replay,name);
        else ReplayRepository.SaveFile(file.Path,name,ReplayRepository.Root,true);
    }
    private void OnDestroy(){while(files.Count>0)files.Dequeue()?.Dispose();}
    private void Build()
    {
        var shade = ReplayWidgets.Panel(transform, "Modal", 0, 0, 1920, 1080, new Color(0, 0, 0, .75f));
        shade.anchorMin = Vector2.zero; shade.anchorMax = Vector2.one; shade.offsetMin = shade.offsetMax = Vector2.zero;
        box = ReplayWidgets.Panel(transform, "SaveReplayDialog", 0, 0, 760, 390, MenuVisualTheme.Panel);
        var title=ReplayWidgets.Label(box, "保存对局录像？", 0, 133, 680, 52, 30);
        MenuVisualTheme.StyleDeckDialogSurface(box,title);
        message = ReplayWidgets.Label(box, "", 0, 76, 680, 48, 19);
        nameInput = ReplayWidgets.Input(box, "", 0, 10, 680);
        MenuVisualTheme.StyleDeckInput(nameInput);
        var toggle = ReplayWidgets.AutoSaveToggle(box); ((RectTransform)toggle.transform).anchoredPosition = new Vector2(0, -58);
        MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(box, "不保存", 150, -137, 160, () => Complete(false)));
        MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(box, "保存录像", -60, -137, 200, () => Complete(true)),true);
    }
    private void ShowNext()
    {
        var replay = pending.Peek();
        nameInput.text = ReplayRepository.DefaultName(replay);
        message.text = string.Join("  ·  ", replay.players) + "   ·   " + ReplayWidgets.TimeText(replay.Duration);
    }
    private void Complete(bool save)
    {
        if (pending.Count == 0) return;
        if (save)
        {
            try { Save(pending.Peek(),files.Peek(),nameInput.text); }
            catch (Exception e) { message.text = e.Message; return; }
        }
        pending.Dequeue();files.Dequeue()?.Dispose();
        if (pending.Count == 0) { Destroy(gameObject); instance = null; }
        else ShowNext();
    }
}
