using System;
using System.Collections;
using System.IO;
using UnityEngine;
using UnityEngine.SceneManagement;
using UnityEngine.UI;

public sealed class ReplayPlayback : MonoBehaviour
{
    public static ReplayPlayback Current { get; private set; }
    public MatchReplay Replay { get; private set; }
    public double Position { get; private set; }
    public bool Playing { get; private set; } = true;
    public int Seat { get; private set; } = 1;
    public float Speed { get; private set; } = 1;
    private BattlefieldController board;
    private Canvas controls;
    private RectTransform controlBar;
    private Button controlsToggle;
    private Slider slider;
    private Text timeText, stateText, playText, speedText;
    private int lastFrame = -1, pendingFrame = -1;
    private bool waitingForTime;
    private bool reportedError;
    private int lastPresentationRevision = -1;
    private string source;
    internal static string BattlefieldScene(int playerCount) => playerCount > 2
        ? BattlefieldController.FourPlayerSceneName : BattlefieldController.SceneName;
    public static void Open(MatchReplay replay, string path, bool export)
    {
        if (Current != null) return;
        var go = new GameObject("ReplayPlayback"); DontDestroyOnLoad(go);
        Current = go.AddComponent<ReplayPlayback>(); Current.Replay = replay; Current.source = path;
        Current.StartCoroutine(Current.Load(export));
    }
    private IEnumerator Load(bool export)
    {
        yield return SceneManager.LoadSceneAsync(BattlefieldScene(Replay.players.Length));
        board = FindFirstObjectByType<BattlefieldController>();
        if (board == null) board = new GameObject("ReplayBattlefield").AddComponent<BattlefieldController>();
        BuildControls(); Render(0,true);
        if (export) ChooseExport();
    }
    private void BuildControls()
    {
        controls = ReplayWidgets.Canvas("ReplayControls", 700);
        var bar = controlBar = ReplayWidgets.Panel(controls.transform, "Controls", 0, 295, 1280, 170, new Color(.045f,.065f,.09f,.96f));
        var header=ReplayWidgets.Panel(bar,"DragHeader",0,65,1260,30,new Color(.08f,.12f,.17f));
        ReplayWidgets.Label(header,"录像控制 · 拖动此处移动",0,0,1190,30,18,TextAnchor.MiddleCenter);
        header.gameObject.AddComponent<DuelCardNoticeDrag>().Window=bar;
        controlsToggle=ReplayWidgets.Button(controls.transform,"录像控制",0,0,160,()=>SetControlsVisible(!controlBar.gameObject.activeSelf));
        var toggleRect=(RectTransform)controlsToggle.transform;
        toggleRect.anchorMin=toggleRect.anchorMax=new Vector2(1,1);toggleRect.pivot=new Vector2(1,1);toggleRect.anchoredPosition=new Vector2(-20,-18);
        ReplayWidgets.Button(bar, "返回列表", -540, 24, 160, Exit);
        playText = ReplayWidgets.Button(bar, "暂停", -395, 24, 110, () => {
            Playing = !Playing;
            if (Playing && !Replay.ReadingSnapshots && lastFrame == Replay.FrameCount - 1) { Position = 0; Render(0,true); }
        }).GetComponentInChildren<Text>();
        ReplayWidgets.Button(bar, "上一步", -275, 24, 110, () => Step(-1));
        ReplayWidgets.Button(bar, "下一步", -155, 24, 110, () => Step(1));
        speedText = ReplayWidgets.Button(bar, "1×", -55, 24, 70, () => { Speed = Speed >= 4 ? .5f : Speed * 2; }).GetComponentInChildren<Text>();
        ReplayWidgets.Button(bar, "切换视角", 70, 24, 160, () => { Seat = Seat % Replay.players.Length + 1; Render(lastFrame,true); });
        ReplayWidgets.Button(bar, "导出视频", 240, 24, 160, ChooseExport);
        timeText = ReplayWidgets.Label(bar, "", 475, 24, 270, 48, 20, TextAnchor.MiddleRight);
        var track = ReplayWidgets.Panel(bar, "Timeline", 0, -32, 1230, 12, MenuVisualTheme.Raised);
        slider = track.gameObject.AddComponent<Slider>(); slider.minValue = 0; slider.maxValue = (float)Math.Max(.01, Replay.Duration);
        var fillArea = ReplayWidgets.Rect(track, "FillArea", 0, 0, 1210, 12);
        var fill = ReplayWidgets.Panel(fillArea, "Fill", 0, 0, 0, 0, MenuVisualTheme.Accent);
        fill.anchorMin = Vector2.zero; fill.anchorMax = Vector2.one;
        slider.fillRect = fill;
        var handle = ReplayWidgets.Panel(track, "Handle", 0, 0, 22, 30, MenuVisualTheme.Paper);
        slider.handleRect = handle; slider.targetGraphic = handle.GetComponent<Image>();
        slider.onValueChanged.AddListener(value => { Playing = false; Seek(value); });
        stateText = ReplayWidgets.Label(bar, "", 0, -65, 1230, 32, 18, TextAnchor.MiddleCenter);
        if(Replay.actions!=null)BuildBranchControls();
        SetControlsVisible(false);
    }
    private void SetControlsVisible(bool visible)
    {
        controlBar.gameObject.SetActive(visible);
        controlsToggle.GetComponent<Image>().color=visible?MenuVisualTheme.Primary:MenuVisualTheme.Raised;
    }
    private void ChooseExport()
    {
        if(ReplayVideoExportJob.Busy){SetControlsVisible(true);stateText.text=GamePreferences.T("已有视频正在后台导出");return;}
        string name=Path.GetFileNameWithoutExtension(source);
        ReplayVideoExportDialog.Show(string.IsNullOrWhiteSpace(name)?ReplayRepository.DefaultName(Replay):name,
            (destination,overwrite,width,height,fps)=>ReplayVideoExportJob.Start(source,Seat,destination,overwrite,width,height,fps));
    }
    private void Update()
    {
        if (board == null) return;
        if(branch!=null){UpdateBranch();return;}
        if(Replay.feed?.failure is string failure && !reportedError)
        {
            Playing=false;reportedError=true;pendingFrame=-1;waitingForTime=false;
            SetControlsVisible(true);stateText.text=failure;
            playText.text=GamePreferences.T("播放");
            return;
        }
        if(waitingForTime)
        {
            if(WaitForSnapshot())return;
            Position=Math.Min(Position,Replay.Duration);
            Render(ReplayRepository.FrameAt(Replay,Position),true);
        }
        if(pendingFrame>=0)
        {
            if(!Replay.ReadingSnapshots && pendingFrame>=Replay.FrameCount)pendingFrame=Replay.FrameCount-1;
            if(pendingFrame>=Replay.Available)
            {
                if(Replay.ReadingSnapshots)ShowSnapshotProgress();
                else stateText.text=$"正在重演… {100L*Replay.Available/Replay.FrameCount}%";
                return;
            }
            Render(pendingFrame,true);
        }
        var duration=(float)Math.Max(.01,Replay.Duration);
        if(slider.maxValue!=duration)slider.maxValue=duration;
        // A paused frame still depends on loaded translations, fonts and text size.
        if (Playing)
        {
            Position = Math.Min(Replay.Duration, Position + Time.unscaledDeltaTime * Speed);
            if(WaitForSnapshot())return;
            Render(ReplayRepository.FrameAt(Replay,Position),false);
            if (Position >= Replay.Duration) Playing = false;
        }
        else if(GamePreferences.Ready && lastPresentationRevision!=GamePreferences.BattlefieldRevision)Render(lastFrame,false);
        slider.SetValueWithoutNotify((float)Position);
        timeText.text = ReplayWidgets.TimeText(Position) + " / " + ReplayWidgets.TimeText(Replay.Duration);
        playText.text = GamePreferences.T(Playing ? "暂停" : "播放"); speedText.text = Speed + "×";
    }
    public void Seek(double seconds)
    {
        if(branch!=null)return;
        Position = Math.Max(0, Math.Min(Replay.Duration, seconds));
        pendingFrame=-1;
        if(WaitForSnapshot())return;
        Render(ReplayRepository.FrameAt(Replay,Position),true);
    }
    private bool WaitForSnapshot()
    {
        waitingForTime=Replay.ReadingSnapshots && Replay.feed.failure==null &&
            Position>Replay.TimeAt(Replay.Available-1);
        if(waitingForTime)ShowSnapshotProgress();
        return waitingForTime;
    }
    private void ShowSnapshotProgress()
    {
        stateText.text=GamePreferences.T("正在加载录像…")+" "+ReplayWidgets.TimeText(Replay.TimeAt(Replay.Available-1))
            +" / "+ReplayWidgets.TimeText(Replay.Duration);
    }
    private void Step(int direction)
    {
        Playing = false;
        waitingForTime=false;
        if(Replay.ReadingSnapshots && lastFrame+direction>=Replay.Available)
        {
            pendingFrame=lastFrame+direction;
            return;
        }
        int frame = Mathf.Clamp(lastFrame + direction, 0, Replay.FrameCount - 1);
        Position = Replay.TimeAt(frame);
        Render(frame,true);
    }
    private void Render(int frame,bool seek)
    {
        if (board == null || frame < 0) return;
        if(frame>=Replay.Available)
        {
            if(Replay.feed?.failure!=null){Playing=false;stateText.text=Replay.feed.failure;return;}
            if(takeOver!=null)takeOver.interactable=false;
            pendingFrame=frame;
            return;
        }
        if(pendingFrame==frame && Replay.actions==null)Position=Replay.TimeAt(frame);
        pendingFrame=-1;
        if (!seek && frame == lastFrame && lastPresentationRevision==GamePreferences.BattlefieldRevision) return;
        lastFrame = frame;
        lastPresentationRevision=GamePreferences.BattlefieldRevision;
        board.PresentReplayFrame(Replay,frame,Seat,seek);
        if(takeOver!=null)RefreshTakeOver();
        if(Replay.feed?.failure is string error)stateText.text=error;
        else if(!Replay.ReadingSnapshots && frame==Replay.FrameCount-1){
            string winner=Replay.winnerSeat>0?Replay.players[Replay.winnerSeat-1]:null;
            winner=OnlineRoomConfig.WinnerLabel(Replay.Frame(frame).views[0],Replay.winnerSeat,winner);
            stateText.text=winner==null?GamePreferences.T(Replay.reason??"对局结束"):GamePreferences.Language switch {
                "zh-CN"=>winner+" 获胜", "ja-JP"=>winner+"の勝利", _=>winner+" wins"
            };
            SetControlsVisible(true);
        }else stateText.text = Replay.players[Seat - 1] + " · " + GamePreferences.T(Replay.actions==null?"画面录像 · 仅观看":"观看录像");
    }
    private SaReplayBranch branch;
    private RectTransform branchBar;
    private Button takeOver,undo,reset;
    private Text branchTitle,branchStatus,takeOverLabel;
    private DuelWireMessage decision;
    private bool rebuilding,wasExpanded;

    private void BuildBranchControls()
    {
        var theme=MenuThemeCatalog.Current;
        takeOver=ReplayWidgets.Button(controls.transform,"接管回合",0,0,160,TakeOver,true);
        MenuVisualTheme.StyleDeckTool(controlsToggle);
        MenuVisualTheme.StyleDeckTool(takeOver,true);
        DisabledButtonVisual.Bind(takeOver);
        takeOverLabel=takeOver.GetComponentInChildren<Text>();
        var button=(RectTransform)takeOver.transform;
        button.anchorMin=button.anchorMax=button.pivot=Vector2.one;
        button.anchoredPosition=new Vector2(-192,-18);
        branchBar=ReplayWidgets.Panel(controls.transform,"Trial",0,0,544,84,theme.ArchivePanel);
        branchBar.gameObject.AddComponent<DuelCardNoticeDrag>().Window=branchBar;
        ReplayWidgets.Panel(branchBar,"Rule",0,41,544,2,theme.MainAccent).GetComponent<Image>().raycastTarget=false;
        branchTitle=ReplayWidgets.Label(branchBar,"",-169,14,176,34,22);
        branchTitle.color=theme.MainAccent;
        branchTitle.resizeTextForBestFit=true;branchTitle.resizeTextMinSize=14;branchTitle.resizeTextMaxSize=22;
        branchStatus=ReplayWidgets.Label(branchBar,"",-169,-16,176,28,18);
        branchStatus.color=theme.ArchivePaper;
        branchStatus.resizeTextForBestFit=true;
        branchStatus.resizeTextMinSize=14;branchStatus.resizeTextMaxSize=18;
        undo=ReplayWidgets.Button(branchBar,"撤销",-24,0,84,()=>Rewind("undo"));
        reset=ReplayWidgets.Button(branchBar,"重置",70,0,84,()=>Rewind("reset"));
        MenuVisualTheme.StyleDeckTool(undo);MenuVisualTheme.StyleDeckTool(reset);
        DisabledButtonVisual.Bind(undo);DisabledButtonVisual.Bind(reset);
        MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(branchBar,"返回录像",190,0,136,ReturnToReplay,true),true);
        branchBar.gameObject.SetActive(false);
    }

    private void RefreshTakeOver()
    {
        var view=Replay.Frame(lastFrame).views[Seat-1];
        bool ai=Replay.actions.AiSeat(Seat);
        bool opening=view.turn<=0 || view.request?.kind=="InputMulligan" || view.request?.kind=="InputLondonMulligan";
        bool ready=!ai && !opening && view.awaitingInput && view.request?.seat==Seat && view.heroVoteWindow==0;
        takeOver.interactable=ready;
        takeOverLabel.text=GamePreferences.T(ready?(Replay.actions.solo?"接管对局":"接管回合"):
            ai?"AI 视角":opening?"等待开局":"等待操作权");
    }

    private void TakeOver()
    {
        if(branch!=null || !takeOver.interactable || pendingFrame>=0)return;
        Playing=false;
        wasExpanded=controlBar.gameObject.activeSelf;
        SetControlsVisible(false);
        controlsToggle.gameObject.SetActive(false);
        takeOver.gameObject.SetActive(false);
        // Dragging uses centre anchors. Start in the empty top-right corner,
        // clear of the opponent's hand, even on a scaled replay canvas.
        var bounds=((RectTransform)controls.transform).rect;
        branchBar.anchoredPosition=bounds.max-branchBar.sizeDelta*.5f-new Vector2(20,18);
        branchBar.gameObject.SetActive(true);
        branchTitle.text=GamePreferences.T(Replay.actions.solo?"对局试打":"回合试打");
        branchStatus.text=GamePreferences.T("正在还原局面…");
        undo.interactable=reset.interactable=false;
        rebuilding=true;
        branch=new SaReplayBranch(Replay,lastFrame,Seat);
    }

    private void Rewind(string type)
    {
        if(decision==null)return;
        rebuilding=true;
        Send(new DuelResponse{type=type,session=Replay.matchId,seat=Seat,
            requestId=decision.request?.requestId??decision.requestId});
    }

    private void Send(DuelResponse command)
    {
        if(branch==null || decision==null || !branch.Submit(command))return;
        decision=null;
        undo.interactable=reset.interactable=false;
    }

    private void UpdateBranch()
    {
        if(!branch.Poll(out var message))return;
        if(message.type=="branchError")
        {
            ReturnToReplay();SetControlsVisible(true);stateText.text=message.error;return;
        }
        decision=message;
        bool ended=message.type=="branchEnd";
        undo.interactable=reset.interactable=ended||message.branchDepth>0;
        if(ended)
        {
            branchStatus.text=GamePreferences.T(message.error=="turn"?"本回合结束":"本局结束");
            return;
        }
        var view=message.views[Seat-1];
        if(rebuilding){board.ResetReplayBranch();rebuilding=false;}
        branchTitle.text=GamePreferences.T(Replay.actions.solo?"对局试打":"回合试打")+"  ·  "+Replay.players[Seat-1];
        branchStatus.text=GamePreferences.T(Replay.actions.solo?"可试打至本局结束":"本回合由 AI 应对");
        void Submit(int index,int[] order)
        {
            if(decision!=message)return;
            Send(new DuelResponse{session=Replay.matchId,seat=Seat,requestId=message.request.requestId,
                option=message.request.options[index].id,order=order});
        }
        board.PresentReplayBranch(view,index=>Submit(index,null),Submit);
    }

    private void ReturnToReplay()
    {
        branch?.Dispose();branch=null;decision=null;
        branchBar.gameObject.SetActive(false);
        controlsToggle.gameObject.SetActive(true);
        takeOver.gameObject.SetActive(true);
        SetControlsVisible(wasExpanded);
        board.ResetReplayBranch();
        Render(lastFrame,true);
    }
    private void Exit()
    {
        ReplayBrowser.ReopenOnReturn = true;
        if (controls != null) Destroy(controls.gameObject);
        Destroy(gameObject); SceneManager.LoadScene("Main");
    }
    private void OnDestroy() { branch?.Dispose(); Replay?.ReleaseCache(); if (Current == this) Current = null; }
}
