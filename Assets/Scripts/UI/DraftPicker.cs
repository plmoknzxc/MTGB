using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

internal sealed partial class DraftPicker : MonoBehaviour
{
    private Func<DraftHand> read;
    internal DraftHand CurrentHand => read?.Invoke();
    private Action<DraftChoice> submit, previewPick;
    private Action finish;
    private Func<bool> current;
    private Func<bool> partnerConnected;
    private bool pausedForPartner;
    private RectTransform panel, tiles, pager;
    private Text title, progress, status, footerHint, detailHint, pageNumber;
    private RectTransform clockTrack;
    private Image clockFill;
    private Text clockLabel;
    private double pickEndsAt;
    private int clockSeconds=-1, clockWidth=-1;
    private const int TrackWidth=318;
    private Button confirm, removeUp, removeDown, poolToggle, historyToggle, previous, next;
    private DraftHand shown;
    private RectTransform detail;
    private DraftDetailPointer detailPointer;
    private DeckCardDetailsView inspector;
    private LimitedCardPreview preview;
    private ScrollRect detailScroll;
    private DraftCardButton hovered, inspected;
    private float showAt, hideAt;
    private bool showPool, showHistory, submitted;
    private bool IsOpenDraft => LimitedDraft.IsRochester(shown?.format);
    private enum PackMotion { Still, Incoming, Turning, Outgoing }
    private DraftHand receipt;
    private int turnedRevision=-1;
    private PackMotion motion;
    private CanvasGroup packGroup;
    private float motionTime;
    private int page;
    private string[] catalogKeys;
    private readonly List<int> selected = new();
    private readonly Dictionary<int,DraftRemoval> markedRemovals = new();
    private readonly Dictionary<int,DraftCardButton> cardButtons = new();
    // A timed Commander pick must expose the entire 20-card pack without paging.
    private int Columns => !showPool && shown?.format==LimitedDraft.Commander && shown.pack.Length>16 ? 10 : 8;
    private int PageSize => Columns*2;
    private const float DetailHoverDelay = .5f;

    internal static void ShowLan(OnlineMatchService service, Action finish, Func<bool> current)
    {
        int partnerSeat=service.LocalSeat==1 ? 2 : 1;
        Predicate<OnlineLobbyPlayer> partner=p=>p.seat==partnerSeat && (p.connected || service.LocalDraftHand?.timed==true);
        Show(() => service.LocalDraftHand,service.SubmitDraftPick,finish,current,
            () => service.LobbyState?.pod?.started==true || service.LobbyState?.players?.Exists(partner)==true,
            service.PreviewDraftPick, seat => DraftPlayerName(service,seat));
    }

    internal static void Show(Func<DraftHand> read, Action<DraftChoice> submit, Action finish, Func<bool> current,
        Func<bool> partnerConnected=null, Action<DraftChoice> previewPick=null, Func<int,string> seatName=null)
    {
        var ui=Create(partnerConnected != null ? "返回房间" : "放弃轮抓");
        ui.read=read; ui.submit=submit; ui.finish=finish; ui.current=current;
        ui.partnerConnected=partnerConnected;
        ui.previewPick=previewPick;
        ui.seatName=seatName;
        string format=read()?.format;
        if (format == LimitedDraft.Commander || format == LimitedDraft.Omniscience || LimitedDraft.IsRochester(format))
            MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(ui.panel,"玩法规则",344,441,168,() =>
                GiantRulesDialog.Show(ui.panel,format,false,ui.shown.draftSeats,ui.shown.packSet)));
        if (LimitedDraft.IsRochester(format)) {
            ui.title.resizeTextForBestFit=true;
            ui.title.resizeTextMinSize=22;
            ui.title.resizeTextMaxSize=42;
            ui.progress.rectTransform.sizeDelta=new Vector2(480,80);
            ui.progress.rectTransform.anchoredPosition=new Vector2(-182,438);
            ui.progress.resizeTextForBestFit=true;
            ui.progress.resizeTextMinSize=18;
            ui.progress.resizeTextMaxSize=23;
            ui.historyToggle=ReplayWidgets.Button(ui.panel,"全桌记录",158,441,160,()=>{
                ui.showHistory=!ui.showHistory;
                ui.showPool=ui.showHistory;
                ui.page=0;
                ui.Draw();
            });
            MenuVisualTheme.StyleDeckTool(ui.historyToggle);
        }
        ui.Sync();
    }

    internal static void ShowCube(RectTransform owner,string pool)
    {
        var db=CardDatabaseRepository.LoadAll();
        var entries=LimitedDraft.LoadCube(pool,db).Select(key => {
            var card=DeckRepository.ResolveCard(SealedPool.Entry(key),db);
            return (key, name:GamePreferences.CardName(card), card);
        }).OrderBy(entry=>entry.name).ToArray();
        var ui=Create("返回设置");
        ui.title.text=LimitedDraft.CubeInfo(pool).label+" 牌池";
        ui.title.resizeTextForBestFit=true;
        ui.title.resizeTextMinSize=21;
        ui.title.resizeTextMaxSize=42;
        ui.current=()=>owner!=null && owner.gameObject.activeInHierarchy;
        ui.showPool=true;
        ui.poolToggle.gameObject.SetActive(false);
        ui.confirm.gameObject.SetActive(false);
        ui.footerHint.text="悬停查看卡牌详情";
        var search=ReplayWidgets.Input(ui.panel,"",280,440,560);
        search.placeholder=ReplayWidgets.Label(search.transform,"搜索中英文卡名",0,0,532,46,21);
        search.placeholder.color=MenuVisualTheme.Silver;
        void Filter(string term)
        {
            term=term.Trim();
            var aliases=CardSearchAliases.Resolve(term);
            ui.catalogKeys=entries.Where(e=>aliases!=null ? !e.card.customContent && aliases.Contains(e.card.cardName) :
                e.name.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0 ||
                e.card.cardName.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0).Select(e=>e.key).ToArray();
            ui.page=0;
            ui.Draw();
        }
        search.onValueChanged.AddListener(Filter);
        Filter("");
    }

    private static DraftPicker Create(string closeLabel)
    {
        var canvas=ReplayWidgets.Canvas("DraftPicker",740);
        canvas.GetComponent<CanvasScaler>().screenMatchMode=CanvasScaler.ScreenMatchMode.Expand;
        var ui=canvas.gameObject.AddComponent<DraftPicker>();
        var shade=ReplayWidgets.Panel(canvas.transform,"Backdrop",0,0,0,0,MenuVisualTheme.Ink);
        shade.anchorMin=Vector2.zero; shade.anchorMax=Vector2.one;
        MenuVisualTheme.Background(shade,MenuThemeArtwork.Role.Deck,.31f);
        ui.panel=ReplayWidgets.Rect(shade,"Table",0,0,1792,1000);
        MenuTypography.Scope(ui.panel);
        ui.title=ReplayWidgets.Label(ui.panel,"",-660,442,444,74,42);
        ui.progress=ReplayWidgets.Label(ui.panel,"",-115,438,614,80,23);
        ui.progress.color=MenuVisualTheme.ArchivePaper;
        ui.poolToggle=ReplayWidgets.Button(ui.panel,"已抓牌池",566,441,212,()=>{
            ui.showPool=!ui.showPool || ui.showHistory;
            ui.showHistory=false; ui.page=0; ui.Draw();
        });
        ReplayWidgets.Button(ui.panel,closeLabel,791,441,178,ui.Close);
        foreach (float y in new[]{389f,-382f})
            ReplayWidgets.Panel(ui.panel,"Rule",0,y,1760,2,MenuVisualTheme.Etching).GetComponent<Image>().raycastTarget=false;
        ui.status=ReplayWidgets.Label(ui.panel,"",-714,-427,334,60,28);
        ui.footerHint=ReplayWidgets.Label(ui.panel,"",-199,-428,666,58,21);
        ui.footerHint.color=MenuVisualTheme.ArchivePaper;
        ui.detailHint=ReplayWidgets.Label(ui.panel,"",379,-427,374,48,20,TextAnchor.MiddleRight);
        ui.detailHint.color=MenuVisualTheme.Silver;
        ui.pager=ReplayWidgets.Rect(ui.panel,"Pagination",692,-427,376,52);
        ui.previous=ReplayWidgets.Button(ui.pager,"上一页",-124,0,128,()=>{ui.page--;ui.Draw();});
        ui.pageNumber=ReplayWidgets.Label(ui.pager,"",0,0,112,52,21,TextAnchor.MiddleCenter);
        ui.next=ReplayWidgets.Button(ui.pager,"下一页",124,0,128,()=>{ui.page++;ui.Draw();});
        ui.confirm=ReplayWidgets.Button(ui.panel,"确认取牌",750,-427,260,ui.Confirm,true);
        foreach (var button in ui.panel.GetComponentsInChildren<Button>()) MenuVisualTheme.StyleDeckTool(button,button==ui.confirm);
        MenuTypography.Use(ui.title,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(ui.title);
        MenuTypography.OutlineOnArt(ui.progress);
        MenuTypography.OutlineOnArt(ui.status);
        MenuTypography.OutlineOnArt(ui.footerHint);
        MenuTypography.OutlineOnArt(ui.detailHint);
        MenuTypography.OutlineOnArt(ui.pageNumber);
        return ui;
    }
    private void OnEnable() => GamePreferences.Changed += RefreshCardNames;
    private void OnDisable() => GamePreferences.Changed -= RefreshCardNames;
    private void RefreshCardNames()
    {
        foreach (var button in cardButtons.Values) button.RefreshName();
    }
    private void OnDestroy() => inspector?.Dispose();
    private void Close(){ gameObject.SetActive(false); Destroy(gameObject); }
    private void Update()
    {
        AdvancePackMotion();
        Sync();
        if (!isActiveAndEnabled) return;
        UpdatePickClock();
        if (hovered != null && hovered != inspected && Time.unscaledTime >= showAt)
            Inspect(hovered);
        if (inspected != null && inspected != hovered && Time.unscaledTime >= hideAt && !detailPointer.IsInside)
            HideDetail();
        if (revealQueue.Count>0 || logNames.Count>0)
            UpdateReveals(Time.unscaledDeltaTime, DraftPointerPosition());
    }
    private void Sync()
    {
        if (!current()) {Close();return;}
        if(catalogKeys!=null)return;
        var hand=read();
        if(hand==null){Close();return;}
        if(motion is PackMotion.Outgoing or PackMotion.Turning)return;
        if (shown!=null && shown.id==hand.id && shown.randomRemaining>0 && !shown.waiting &&
            shown.decidingSeat==0 && !showPool && hand.blindRevision==shown.revision &&
            turnedRevision!=shown.revision && hand.blindCards?.Length>0 && hand.blindSlots?.Length==hand.blindCards.Length) {
            receipt=hand;
            turnedRevision=shown.revision;
            selected.Clear();
            selected.AddRange(hand.blindSlots);
            submitted=true;
            BeginPackMotion(PackMotion.Turning);
            return;
        }
        // An automatic pick comes back from the host without a local Confirm.
        if (shown!=null && shown.pickSeconds>0 && shown.id==hand.id && !submitted && !shown.waiting &&
            !IsOpenDraft && !showPool && !actionsOpen && shown.decidingSeat==0 &&
            (hand.revision!=shown.revision || hand.waiting || hand.finished)) {
            submitted=true;
            BeginPackMotion(PackMotion.Outgoing);
            return;
        }
        if(hand.finished && !LimitedDraft.IsRochester(hand.format)){ Close();finish();return; }
        bool paused=partnerConnected?.Invoke()==false;
        if(hand==shown) {
            if(pausedForPartner!=paused) { pausedForPartner=paused; Controls(); }
            return;
        }
        pausedForPartner=paused;
        bool newHand=shown==null || shown.id!=hand.id || shown.revision!=hand.revision;
        if (hand.pickSeconds>0) {
            double deadline=hand.receivedAt+hand.remainingMs/1000d;
            pickEndsAt=newHand || shown.pickSeconds<=0 ? deadline : Math.Min(pickEndsAt,deadline);
        }
        if(newHand) {
            selected.Clear(); markedRemovals.Clear(); page=extra=watch=actionPage=0; pendingOption=-1;
            actionsOpen=false;
            RestorePreview(hand);
            if (hand.decidingSeat!=0) showPool=false;
            if (hand.finished) showPool=showHistory=true;
        }
        shown=hand; submitted=false; Draw();
        if(newHand && !IsOpenDraft && !showPool && !hand.waiting && hand.pack.Length>0)
            BeginPackMotion(PackMotion.Incoming);
    }
    private void RestorePreview(DraftHand hand)
    {
        var choice=hand.preferred;
        if (hand.waiting || hand.finished || choice==null || choice.id!=hand.id || choice.revision!=hand.revision) return;
        if (hand.decidingSeat!=0) {
            if (choice.answer>0 && choice.answer<=hand.optionKeys?.Length && choice.answer<=hand.options?.Length) {
                pendingOption=choice.answer-1;
                int first=string.IsNullOrEmpty(hand.optionKeys[0]) ? 1 : 0;
                actionPage=Math.Max(0,pendingOption-first)/OptionRows;
            }
            return;
        }
        if (hand.informants>0 && choice.watchSeat>0 && choice.watchSeat<=hand.draftSeats) watch=choice.watchSeat;
        if (choice.slots==null || choice.slots.Length>hand.required+hand.extraPicks) return;
        foreach (int index in choice.slots)
            if (index>=0 && index<hand.pack.Length && !selected.Contains(index)) selected.Add(index);
        if (choice.removals?.Length==selected.Count)
            for (int i=0;i<selected.Count;i++)
                if (choice.removals[i]!=DraftRemoval.Keep) markedRemovals[selected[i]]=choice.removals[i];
        extra=Math.Max(0,selected.Count-hand.required);
    }
    private DraftChoice Selection() => new DraftChoice {
        id=shown.id,revision=shown.revision,slots=selected.ToArray(),watchSeat=watch,
        removals=shown.canRemoveFaceUp || shown.canRemoveFaceDown
            ? selected.Select(slot=>markedRemovals.TryGetValue(slot,out var mode) ? mode : DraftRemoval.Keep).ToArray() : null
    };
    private void PreviewSelection()
    {
        if (shown.pickSeconds<=0 || shown.waiting || submitted || previewPick==null) return;
        previewPick(shown.decidingSeat==0 ? Selection() : new DraftChoice {
            id=shown.id, revision=shown.revision, answer=pendingOption+1, slots=Array.Empty<int>()
        });
    }
    private void Confirm()
    {
        if(shown.finished){ Close();finish();return; }
        if(showPool || actionsOpen || shown.decidingSeat!=0 || motion!=PackMotion.Still || submitted || shown.waiting || partnerConnected?.Invoke()==false || selected.Count!=RequiredCount) return;
        submitted=true;
        if (IsOpenDraft) Controls();
        else if (shown.randomRemaining>0) Controls();
        else BeginPackMotion(PackMotion.Outgoing);
        submit(Selection());
    }
    private void BeginPackMotion(PackMotion state)
    {
        hovered=null;
        HideDetail();
        motion=state;
        motionTime=0;
        packGroup.blocksRaycasts=false;
        ApplyPackMotion(0);
        Controls();
    }
    private void AdvancePackMotion()
    {
        if(motion==PackMotion.Still)return;
        float duration=motion==PackMotion.Turning ? 1.05f : motion==PackMotion.Incoming ? .32f : .24f;
        motionTime+=Mathf.Min(Time.unscaledDeltaTime,.05f);
        float progress=Mathf.Clamp01(motionTime/duration);
        ApplyPackMotion(progress);
        if(progress<1)return;
        if (motion==PackMotion.Turning) {
            receipt=null;
            BeginPackMotion(PackMotion.Outgoing);
            return;
        }
        bool arrived=motion==PackMotion.Incoming;
        motion=PackMotion.Still;
        packGroup.blocksRaycasts=arrived;
        tiles.gameObject.SetActive(arrived);
        Controls();
    }
    private void ApplyPackMotion(float progress)
    {
        if (motion==PackMotion.Turning) {
            tiles.anchoredPosition=Vector2.zero;
            packGroup.alpha=1;
            for (int i=0;i<receipt.blindSlots.Length;i++)
                if (cardButtons.TryGetValue(receipt.blindSlots[i],out var button))
                    button.Turn(progress,receipt.blindCards[i]);
            return;
        }
        float direction=shown.round==2 ? 1 : -1;
        bool incoming=motion==PackMotion.Incoming;
        float distance=incoming ? -Mathf.Pow(1-progress,3) : progress*progress;
        tiles.anchoredPosition=new Vector2(direction*distance*390,0);
        packGroup.alpha=incoming ? 1-Mathf.Pow(1-progress,2) : 1-progress*progress;
    }
    private void Draw()
    {
        motion=PackMotion.Still;
        hovered = null;
        HideDetail();
        if(tiles!=null){tiles.gameObject.SetActive(false);Destroy(tiles.gameObject);}
        cardButtons.Clear();
        tiles=ReplayWidgets.Rect(panel,"Cards",0,0,1872,766);
        packGroup=tiles.gameObject.AddComponent<CanvasGroup>();
        var keys=catalogKeys ?? (showHistory ? shown.records.Reverse().Select(r=>r.key).ToArray() : showPool ? shown.picked : shown.pack);
        page=Mathf.Clamp(page,0,Math.Max(0,(keys.Length-1)/PageSize));
        if(catalogKeys!=null) {
            status.text=$"{keys.Length} 张";
            progress.text=keys.Length==0 ? "无匹配卡牌" : "";
        } else {
            title.text=showHistory ? "全桌记录" : showPool ? "已抓牌池" : SealedPool.Title(shown.format,shown.products,shown.doublePick);
            string set=string.IsNullOrEmpty(shown.packSet) ? "" : shown.format==LimitedDraft.Commander
                ? $"\n{CommanderDraft.SetName(shown.packSet)} · {shown.packSet}" : "\n" + SealedEditionPicker.Caption(shown.packSet);
            if (IsOpenDraft) {
                string turn=shown.waiting ? $"等待 {shown.activeSeat} 号位" : "轮到你了";
                progress.text=shown.finished ? $"{shown.draftSeats} 人桌　·　轮抽结束　·　你是 {shown.viewerSeat} 号位" :
                    $"{shown.draftSeats} 人桌 · 第 {shown.round} 轮 · 第 {shown.packNumber} 包 · {turn}" + set;
                historyToggle.GetComponentInChildren<Text>().text=showHistory && !shown.finished ? "回到当前包" : "全桌记录";
                historyToggle.interactable=!shown.finished || !showHistory;
            } else if (shown.tradeStage!=TradeStage.None)
                progress.text=$"轮抓结束　·　交易掮客　·　{shown.tradeOwner} 号位发起";
            else progress.text=$"第 {shown.round} 包　·　第 {shown.step} 手　　 "+(shown.round==2?"向右传":"向左传") + set;
            poolToggle.GetComponentInChildren<Text>().text=showPool && !showHistory && !shown.finished ? "回到当前包" : "已抓牌池 · "+shown.picked.Length;
        }
        pager.anchoredPosition=new Vector2(showPool && shown?.finished!=true ? 692 : 395,-427);
        pager.gameObject.SetActive(keys.Length>PageSize);
        pageNumber.text=$"{page+1} / {Mathf.Max(1,(keys.Length+PageSize-1)/PageSize)}";
        previous.interactable=page>0; next.interactable=(page+1)*PageSize<keys.Length;
        detailHint.text="悬停查看卡牌详情";
        detailHint.gameObject.SetActive(catalogKeys==null && keys.Length<=PageSize);
        var db=CardDatabaseRepository.LoadAll();
        int count=Math.Min(PageSize,keys.Length-page*PageSize);
        int columns=Columns;
        float scale=8f/columns;
        for(int index=0;index<count;index++){
            int slot=page*PageSize+index;
            float x=(index%columns-(columns-1)*.5f)*234*scale;
            float y=(188-(index/columns)*380)*scale;
            bool blind=catalogKeys==null && !showPool && shown.randomRemaining>0;
            var card=blind ? null : DeckRepository.ResolveCard(SealedPool.Entry(keys[slot]),db);
            var tile=ReplayWidgets.Panel(tiles,"Card",x,y,228,361,Color.clear);
            tile.localScale=Vector3.one*scale;
            var frame=ReplayWidgets.Panel(tile,"Edge",0,15,228,318,Color.clear).GetComponent<Image>();
            var inset=ReplayWidgets.Panel(frame.transform,"Inset",0,0,220,310,MenuVisualTheme.Ink);
            var face=ReplayWidgets.Panel(inset,"Art",0,0,218,306,MenuVisualTheme.Ink).GetComponent<Image>();
            face.preserveAspect=true;
            if (blind) {
                if (CardImageLibrary.TryLoadCardBack(out var back)) {face.sprite=back;face.color=Color.white;}
            }
            else if(CardImageLibrary.TryLoadFullCard(card,out var sprite)){face.sprite=sprite;face.color=Color.white;}
            else MainMenuController.BindTileArt(face,card);
            if (showHistory) {
                var record=shown.records[shown.records.Length-1-slot];
                frame.rectTransform.anchoredPosition=new Vector2(0,-3);
                frame.rectTransform.localScale=Vector3.one*.89f;
                var badge=ReplayWidgets.Panel(tile,"Seat",0,158,196,34,MenuVisualTheme.Ink);
                bool mine=record.seat==shown.viewerSeat;
                var label=ReplayWidgets.Label(badge,$"第 {record.pack} 包 · {(mine ? "你" : record.seat+" 号位")}",0,0,196,34,19,TextAnchor.MiddleCenter);
                label.color=mine ? MenuVisualTheme.MainAccent : MenuVisualTheme.Paper;
            }
            var caption=ReplayWidgets.Label(tile,"",0,-168,228,34,26,TextAnchor.MiddleCenter);
            caption.resizeTextForBestFit=true; caption.resizeTextMinSize=14; caption.resizeTextMaxSize=26;
            MenuTypography.OutlineOnArt(caption);
            var glow=ReplayWidgets.Rect(tile,"SelectionGlow",0,15,228,318);
            glow.SetAsFirstSibling();
            // Keep the broad halo above and beside the art, clear of the name below.
            var halo=ReplayWidgets.Rect(glow,"Halo",0,9,272,344).gameObject.AddComponent<SealedRevealGlow>();
            halo.spread=22;
            halo.color=MenuVisualTheme.MainAccent;
            halo.raycastTarget=false;
            var button=tile.gameObject.AddComponent<DraftCardButton>();
            button.Bind(frame,glow.gameObject,caption,card,blind ? null : SetHover);
            if (blind) button.Back=face;
            cardButtons[slot]=button;
            button.transition=Selectable.Transition.None;
            button.onClick.AddListener(()=>{
                if(showPool){Inspect(button);return;}
                if(shown.waiting||submitted||motion!=PackMotion.Still) return;
                if(selected.Remove(slot)) markedRemovals.Remove(slot);
                else {
                    if(RequiredCount==1){selected.Clear();markedRemovals.Clear();}
                    if(selected.Count>=RequiredCount)return;
                    selected.Add(slot);
                }
                PreviewSelection();
                Controls();
            });
        }
        if(catalogKeys==null) {
            tiles.gameObject.SetActive(IsOpenDraft || showPool || !(shown.waiting || submitted));
            DrawActions();
            Controls();
        }
    }
    private void SetHover(DraftCardButton button, bool entered)
    {
        if (entered) {
            hovered = button;
            showAt = Time.unscaledTime + DetailHoverDelay;
        } else if (hovered == button) {
            hovered = null;
            hideAt = Time.unscaledTime + .12f;
        }
    }
    private void HideDetail()
    {
        inspected = null;
        if (detail != null) detail.gameObject.SetActive(false);
    }
    private void Inspect(DraftCardButton button)
    {
        if (inspected == button) return;
        if (detail == null) BuildDetail();
        inspected = button;
        var tile = (RectTransform)button.transform;
        Vector2 center = panel.InverseTransformPoint(tile.TransformPoint(tile.rect.center));
        float offset = (tile.rect.width * tile.localScale.x + detail.rect.width) / 2;
        float x = center.x > 0 ? center.x - offset : center.x + offset;
        float lowerBound=clockTrack!=null && clockTrack.gameObject.activeSelf ? -382 : panel.rect.yMin;
        float y = Mathf.Clamp(center.y, lowerBound + detail.rect.height / 2, panel.rect.yMax - detail.rect.height / 2);
        detail.anchoredPosition = new Vector2(x, y);
        detail.SetAsLastSibling();
        detail.gameObject.SetActive(true);
        preview.Show(button.Card);
        detailScroll.StopMovement();
        detailScroll.verticalNormalizedPosition = 1;
    }
    private void BuildDetail()
    {
        detail=ReplayWidgets.Panel(panel,"CardDetails",0,0,878,590,MenuVisualTheme.Recess);
        detailPointer = detail.gameObject.AddComponent<DraftDetailPointer>();
        var heading=ReplayWidgets.Label(detail,"卡牌详情",0,0,450,54,26);
        MenuVisualTheme.StyleDeckDialogSurface(detail,heading,56);
        var image=ReplayWidgets.Panel(detail,"Card",-246,-27,346,486,MenuVisualTheme.Ink).GetComponent<Image>();
        image.preserveAspect=true;
        ReplayWidgets.Panel(detail,"ColumnRule",-54,-27,2,486,MenuVisualTheme.Etching).GetComponent<Image>().raycastTarget=false;
        detailScroll=ReplayWidgets.VerticalScroll(detail,"Rules",190,-27,456,486,out var content);
        detailScroll.viewport.GetComponent<Image>().color=Color.clear;
        content.sizeDelta=Vector2.zero;
        inspector=new DeckCardDetailsView(ReplayWidgets.Label(content,"",0,0,0,0));
        preview=new LimitedCardPreview(image,inspector,detail,350,267);
        MenuVisualTheme.StyleRulesDialogFrame(detail);
    }

    private void UpdatePickClock()
    {
        bool active=shown!=null && shown.pickSeconds>0 && !shown.finished && !shown.waiting && !submitted && !pausedForPartner;
        if (clockTrack==null) {
            if (!active) return;
            clockTrack=ReplayWidgets.Panel(panel,"PickClock",-722,-451,TrackWidth,8,MenuVisualTheme.Etching);
            clockTrack.GetComponent<Image>().raycastTarget=false;
            clockFill=ReplayWidgets.Panel(clockTrack,"TimeLeft",0,0,TrackWidth,8,MenuVisualTheme.MainAccent).GetComponent<Image>();
            clockFill.raycastTarget=false;
            clockFill.rectTransform.pivot=clockFill.rectTransform.anchorMin=clockFill.rectTransform.anchorMax=new Vector2(0,.5f);
            clockLabel=ReplayWidgets.Label(clockTrack,"",114,31,90,44,25,TextAnchor.MiddleRight);
            MenuTypography.OutlineOnArt(clockLabel);
            clockLabel.resizeTextForBestFit=true; clockLabel.resizeTextMinSize=18; clockLabel.resizeTextMaxSize=25;
            clockTrack.gameObject.SetActive(false);
        }
        if (clockTrack.gameObject.activeSelf!=active) {
            clockTrack.gameObject.SetActive(active);
            status.rectTransform.anchoredPosition=active ? new Vector2(-770,-420) : new Vector2(-714,-427);
            status.rectTransform.sizeDelta=active ? new Vector2(222,44) : new Vector2(334,60);
            status.resizeTextForBestFit=active;
            status.resizeTextMinSize=17; status.resizeTextMaxSize=28;
        }
        if (!active) return;
        double left=Math.Max(0,Math.Min(shown.pickSeconds,pickEndsAt-Time.realtimeSinceStartupAsDouble));
        int seconds=(int)Math.Ceiling(left);
        if (seconds!=clockSeconds) {
            clockSeconds=seconds;
            clockLabel.text=seconds+" 秒";
            clockFill.color=clockLabel.color=seconds<=5 ? MenuVisualTheme.Warning : MenuVisualTheme.MainAccent;
        }
        int width=(int)Math.Ceiling(TrackWidth*left/shown.pickSeconds);
        if (width!=clockWidth) {
            clockWidth=width;
            clockFill.rectTransform.localScale=new Vector3(width/(float)TrackWidth,1,1);
        }
    }

    private void Controls()
    {
        UpdatePickClock();
        foreach(var pair in cardButtons) pair.Value.SetChosen(!showPool && selected.Contains(pair.Key),
            markedRemovals.TryGetValue(pair.Key,out var mode) ? mode : DraftRemoval.Keep);
        UpdateRemovalButtons();
        poolToggle.interactable=shown.tradeStage==TradeStage.None && motion==PackMotion.Still && (!shown.finished || showHistory);
        if(motion!=PackMotion.Still)previous.interactable=next.interactable=false;
        else {
            previous.interactable=page>0;
            next.interactable=(page+1)*PageSize<(showHistory ? shown.records.Length : (showPool?shown.picked:shown.pack).Length);
        }
        if (draftActions!=null) draftActions.interactable=motion==PackMotion.Still && !submitted;
        if (shown.decidingSeat!=0 && !showPool) {
            confirm.gameObject.SetActive(false);
            detailHint.gameObject.SetActive(false);
            status.text=$"你是 {shown.viewerSeat} 号位";
            footerHint.text=pausedForPartner ? "等待另一位玩家重新连接…" :
                shown.tradeStage!=TradeStage.None ? TradeHint() :
                shown.waiting ? $"等待 {shown.decidingSeat} 号位处理轮抓异能…" : submitted ? "正在确认…" : "请处理轮抓异能";
            return;
        }
        if (IsOpenDraft) {
            confirm.gameObject.SetActive(shown.finished || !showPool && !shown.waiting);
            confirm.GetComponentInChildren<Text>(true).text=shown.finished ? "开始组牌" : "确认取牌";
            confirm.interactable=shown.finished || !actionsOpen && !pausedForPartner && !submitted && !shown.waiting && selected.Count==RequiredCount;
            status.text=showHistory ? $"全桌已抓 {shown.records.Length} 张" : showPool ? $"已抓 {shown.picked.Length} 张" :
                shown.waiting ? $"你是 {shown.viewerSeat} 号位" : $"已选  {selected.Count} / {RequiredCount}";
            footerHint.text=showHistory ? (shown.records.Length==0 ? "还没有人取牌" : "按取牌时间倒序排列") :
                showPool ? (shown.picked.Length==0 ? "取牌后会显示在这里" : "") :
                pausedForPartner ? "等待另一位玩家重新连接…" : submitted ? "正在确认…" :
                shown.waiting ? $"正在选 {shown.required} 张牌" : $"你是 {shown.viewerSeat} 号位　·　本次选 {RequiredCount} 张牌";
            return;
        }
        confirm.interactable=motion==PackMotion.Still && !actionsOpen && !showPool && !pausedForPartner && !shown.waiting && !submitted && selected.Count==RequiredCount;
        if (shown.randomRemaining>0 && !showPool) {
            confirm.gameObject.SetActive(!shown.waiting);
            detailHint.gameObject.SetActive(false);
            status.text=$"已选  {selected.Count} / {RequiredCount}";
            footerHint.text=pausedForPartner ? "等待另一位玩家重新连接…" :
                motion==PackMotion.Turning ? "帕兰诺的大恶魔　·　已翻开所选牌" :
                shown.waiting || submitted ? "已确认，等待传包…" :
                $"帕兰诺的大恶魔 · 剩 {shown.randomRemaining} 张" +
                (shown.extraPicks>0 ? extra==0 ? $"　轮抓异能可选至 {shown.required+shown.extraPicks} 张" : $"　放回 {extra} 张管理员" : "　请选择牌背");
            return;
        }
        confirm.gameObject.SetActive(!showPool);
        status.text=showPool ? $"已抓 {shown.picked.Length} 张" : $"已选  {selected.Count} / {RequiredCount}";
        footerHint.text=showPool ? (shown.picked.Length==0 ? "取牌后会显示在这里" : "") :
            pausedForPartner ? "等待另一位玩家重新连接…" :
            shown.waiting || submitted ? "已确认，等待其他玩家取牌…" :
            RequiredCount>1 && selected.Count>0 && (shown.canRemoveFaceUp || shown.canRemoveFaceDown)
                ? $"本手最多抓 {shown.required+shown.extraPicks} 张　移出只作用于最后选中的牌" :
            shown.extraPicks>0 ? $"本手最多抓 {shown.required+shown.extraPicks} 张　"+
                (extra>0 ? $"将放回 {extra} 张管理员" : "在轮抓异能中加选")+
                (watch>0 ? $"，查看 {watch} 号位" : "") :
            watch>0 ? $"虚幻信使将查看 {watch} 号位的下一张牌" :
            shown.pickSeconds>0 ? selected.Count==RequiredCount ? "时间到后自动确认" :
                selected.Count>0 ? "时间到后保留已选牌，由 AI 补齐" : $"点选 {RequiredCount} 张牌，超时由 AI 代选" :
            selected.Count==0 ? $"点选 {RequiredCount} 张牌" : "";
    }
}

internal sealed class DraftDetailPointer : MonoBehaviour, IPointerEnterHandler, IPointerExitHandler
{
    internal bool IsInside { get; private set; }
    public void OnPointerEnter(PointerEventData e) => IsInside = true;
    public void OnPointerExit(PointerEventData e) => IsInside = false;
    private void OnDisable() => IsInside = false;
}

internal sealed class DraftCardButton : Button
{
    private Image edge;
    private GameObject glow;
    private Text caption;
    private string cardName;
    internal CardDefinition Card {get; private set;}
    internal Image Back {private get; set;}
    internal void Turn(float progress,string key)
    {
        var t=Mathf.Clamp01(progress*3);
        // The halo is a sibling of the card, so it does not narrow with the face.
        if (turning!=(t<1f)) {
            turning=t<1f;
            Paint();
        }
        edge.rectTransform.localScale=new Vector3(Mathf.Abs(1-2*t),1,1);
        if (t<.5f || Back==null) return;
        Card=DeckRepository.ResolveCard(SealedPool.Entry(key),CardDatabaseRepository.LoadAll());
        Back.sprite=null;
        if (CardImageLibrary.TryLoadFullCard(Card,out var sprite)) {Back.sprite=sprite;Back.color=Color.white;}
        else MainMenuController.BindTileArt(Back,Card);
        Back=null;
        RefreshName();
    }
    private Action<DraftCardButton,bool> hover;
    private bool hovered,chosen,turning;
    private DraftRemoval removal;
    internal void Bind(Image frame,GameObject light,Text label,CardDefinition card,Action<DraftCardButton,bool> onHover)
    {edge=frame;glow=light;caption=label;Card=card;hover=onHover;RefreshName();}
    internal void RefreshName()
    {
        cardName=Card==null ? "" : GamePreferences.Ready ? GamePreferences.CardName(Card) : "…";
        Paint();
    }
    internal void SetChosen(bool value,DraftRemoval mode=DraftRemoval.Keep)
    {
        if(chosen==value && removal==mode)return;
        chosen=value;removal=mode;Paint();
    }
    public override void OnPointerEnter(PointerEventData e){base.OnPointerEnter(e);hovered=true;Paint();hover?.Invoke(this,true);}
    public override void OnPointerExit(PointerEventData e){base.OnPointerExit(e);hovered=false;Paint();hover?.Invoke(this,false);}
    private void Paint()
    {
        if(!edge)return;
        edge.color=chosen ? MenuVisualTheme.MainAccent : hovered ? MenuVisualTheme.Silver : Color.clear;
        caption.text=!chosen ? cardName : (removal==DraftRemoval.FaceUp ? "正面移出 · " :
            removal==DraftRemoval.FaceDown ? "背面移出 · " : "✓ ")+cardName;
        caption.color=MenuVisualTheme.Paper;
        glow.SetActive(chosen && !turning);
    }
}
