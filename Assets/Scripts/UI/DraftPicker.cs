using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

internal sealed class DraftPicker : MonoBehaviour
{
    private Func<DraftHand> read;
    private Action<DraftChoice> submit;
    private Action finish;
    private Func<bool> current;
    private Func<bool> partnerConnected;
    private bool pausedForPartner;
    private RectTransform panel, tiles, pager;
    private Text title, progress, status, footerHint, detailHint, pageNumber;
    private Button confirm, poolToggle, previous, next;
    private DraftHand shown;
    private RectTransform detail;
    private DraftDetailPointer detailPointer;
    private DeckCardDetailsView inspector;
    private LimitedCardPreview preview;
    private ScrollRect detailScroll;
    private DraftCardButton hovered, inspected;
    private float showAt, hideAt;
    private bool showPool, submitted;
    private enum PackMotion { Still, Incoming, Outgoing }
    private PackMotion motion;
    private CanvasGroup packGroup;
    private float motionTime;
    private int page;
    private string[] catalogKeys;
    private readonly HashSet<int> selected = new();
    private readonly Dictionary<int,DraftCardButton> cardButtons = new();
    private const int PageSize=16;
    private const float DetailHoverDelay = .5f;

    internal static void ShowLan(OnlineMatchService service, Action finish, Func<bool> current)
    {
        int partnerSeat=service.LocalSeat==1 ? 2 : 1;
        Predicate<OnlineLobbyPlayer> connectedPartner=p=>p.seat==partnerSeat && p.connected;
        Show(() => service.LocalDraftHand,service.SubmitDraftPick,finish,current,
            () => service.LobbyState?.players?.Exists(connectedPartner)==true);
    }

    internal static void Show(Func<DraftHand> read, Action<DraftChoice> submit, Action finish, Func<bool> current, Func<bool> partnerConnected=null)
    {
        var ui=Create(partnerConnected != null ? "返回房间" : "放弃轮抓");
        ui.read=read; ui.submit=submit; ui.finish=finish; ui.current=current;
        ui.partnerConnected=partnerConnected;
        if (read()?.format == LimitedDraft.Omniscience) MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(ui.panel,"玩法规则",344,441,168,() => GiantRulesDialog.Show(ui.panel,LimitedDraft.Omniscience,false)));
        ui.Sync();
    }

    internal static void ShowCube(RectTransform owner,string pool)
    {
        var db=CardDatabaseRepository.LoadAll();
        var entries=LimitedDraft.LoadCube(pool,db).Select(key => {
            var card=DeckRepository.ResolveCard(SealedPool.Entry(key),db);
            return (key, name:GamePreferences.CardName(card), english:card.cardName);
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
            ui.catalogKeys=entries.Where(e=>e.name.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0 ||
                e.english.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0).Select(e=>e.key).ToArray();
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
            ui.showPool=!ui.showPool; ui.page=0; ui.Draw();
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
        if (hovered != null && hovered != inspected && Time.unscaledTime >= showAt)
            Inspect(hovered);
        if (inspected != null && inspected != hovered && Time.unscaledTime >= hideAt && !detailPointer.IsInside)
            HideDetail();
    }
    private void Sync()
    {
        if (!current()) {Close();return;}
        if(catalogKeys!=null)return;
        var hand=read();
        if(hand==null){Close();return;}
        if(motion==PackMotion.Outgoing)return;
        if(hand.finished){ Close();finish();return; }
        bool paused=partnerConnected?.Invoke()==false;
        if(hand==shown) {
            if(pausedForPartner!=paused) { pausedForPartner=paused; Controls(); }
            return;
        }
        pausedForPartner=paused;
        bool newHand=shown==null || shown.id!=hand.id || shown.revision!=hand.revision;
        if(newHand) { selected.Clear(); page=0; }
        shown=hand; submitted=false; Draw();
        if(newHand && !showPool && !hand.waiting && hand.pack.Length>0)
            BeginPackMotion(PackMotion.Incoming);
    }
    private void Confirm()
    {
        if(showPool || motion!=PackMotion.Still || submitted || shown.waiting || partnerConnected?.Invoke()==false || selected.Count!=shown.required) return;
        submitted=true;
        BeginPackMotion(PackMotion.Outgoing);
        submit(new DraftChoice{id=shown.id,revision=shown.revision,slots=selected.ToArray()});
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
        float duration=motion==PackMotion.Incoming ? .32f : .24f;
        motionTime+=Mathf.Min(Time.unscaledDeltaTime,.05f);
        float progress=Mathf.Clamp01(motionTime/duration);
        ApplyPackMotion(progress);
        if(progress<1)return;
        bool arrived=motion==PackMotion.Incoming;
        motion=PackMotion.Still;
        packGroup.blocksRaycasts=arrived;
        tiles.gameObject.SetActive(arrived);
        Controls();
    }
    private void ApplyPackMotion(float progress)
    {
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
        var keys=catalogKeys ?? (showPool ? shown.picked : shown.pack);
        page=Mathf.Clamp(page,0,Math.Max(0,(keys.Length-1)/PageSize));
        if(catalogKeys!=null) {
            status.text=$"{keys.Length} 张";
            progress.text=keys.Length==0 ? "无匹配卡牌" : "";
        } else {
            title.text=showPool ? "已抓牌池" : SealedPool.Title(shown.format,shown.products,shown.doublePick);
            progress.text=$"第 {shown.round} 包　·　第 {shown.step} 手　　 "+(shown.round==2?"向右传":"向左传") + (string.IsNullOrEmpty(shown.packSet) ? "" : "\n" + SealedEditionPicker.Caption(shown.packSet));
            poolToggle.GetComponentInChildren<Text>().text=showPool ? "回到当前包" : "已抓牌池 · "+shown.picked.Length;
        }
        pager.anchoredPosition=new Vector2(showPool ? 692 : 395,-427);
        pager.gameObject.SetActive(keys.Length>PageSize);
        pageNumber.text=$"{page+1} / {Mathf.Max(1,(keys.Length+PageSize-1)/PageSize)}";
        previous.interactable=page>0; next.interactable=(page+1)*PageSize<keys.Length;
        detailHint.text="悬停查看卡牌详情";
        detailHint.gameObject.SetActive(catalogKeys==null && keys.Length<=PageSize);
        var db=CardDatabaseRepository.LoadAll();
        int count=Math.Min(PageSize,keys.Length-page*PageSize);
        for(int index=0;index<count;index++){
            int slot=page*PageSize+index;
            const int columns=8;
            float x=(index%columns-(columns-1)*.5f)*234;
            float y=188-(index/columns)*380;
            var card=DeckRepository.ResolveCard(SealedPool.Entry(keys[slot]),db);
            var tile=ReplayWidgets.Panel(tiles,"Card",x,y,228,361,Color.clear);
            var frame=ReplayWidgets.Panel(tile,"Edge",0,15,228,318,Color.clear).GetComponent<Image>();
            var inset=ReplayWidgets.Panel(frame.transform,"Inset",0,0,220,310,MenuVisualTheme.Ink);
            var face=ReplayWidgets.Panel(inset,"Art",0,0,218,306,MenuVisualTheme.Ink).GetComponent<Image>();
            face.preserveAspect=true;
            if(CardImageLibrary.TryLoadFullCard(card,out var sprite)){face.sprite=sprite;face.color=Color.white;}
            else MainMenuController.BindTileArt(face,card);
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
            button.Bind(frame,glow.gameObject,caption,card,SetHover);
            cardButtons[slot]=button;
            button.transition=Selectable.Transition.None;
            button.onClick.AddListener(()=>{
                if(showPool){Inspect(button);return;}
                if(shown.waiting||submitted||motion!=PackMotion.Still) return;
                if(!selected.Remove(slot)){
                    if(shown.required==1)selected.Clear();
                    if(selected.Count<shown.required)selected.Add(slot);
                }
                Controls();
            });
        }
        if(catalogKeys==null) {
            tiles.gameObject.SetActive(showPool || !(shown.waiting || submitted));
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
        float offset = (tile.rect.width + detail.rect.width) / 2;
        float x = center.x > 0 ? center.x - offset : center.x + offset;
        float y = Mathf.Clamp(center.y, panel.rect.yMin + detail.rect.height / 2, panel.rect.yMax - detail.rect.height / 2);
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

    private void Controls()
    {
        foreach(var pair in cardButtons) pair.Value.SetChosen(!showPool && selected.Contains(pair.Key));
        poolToggle.interactable=motion==PackMotion.Still;
        if(motion!=PackMotion.Still)previous.interactable=next.interactable=false;
        else {
            previous.interactable=page>0;
            next.interactable=(page+1)*PageSize<(showPool?shown.picked:shown.pack).Length;
        }
        confirm.interactable=motion==PackMotion.Still && !showPool && !pausedForPartner && !shown.waiting && !submitted && selected.Count==shown.required;
        confirm.gameObject.SetActive(!showPool);
        status.text=showPool ? $"已抓 {shown.picked.Length} 张" : $"已选  {selected.Count} / {shown.required}";
        footerHint.text=showPool ? (shown.picked.Length==0 ? "取牌后会显示在这里" : "") :
            pausedForPartner ? "等待另一位玩家重新连接…" :
            shown.waiting || submitted ? "已确认，等待另一位玩家取牌…" : selected.Count==0 ? $"点选 {shown.required} 张牌" : "";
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
    private Action<DraftCardButton,bool> hover;
    private bool hovered,chosen;
    internal void Bind(Image frame,GameObject light,Text label,CardDefinition card,Action<DraftCardButton,bool> onHover)
    {edge=frame;glow=light;caption=label;Card=card;hover=onHover;RefreshName();}
    internal void RefreshName()
    {
        cardName=GamePreferences.Ready ? GamePreferences.CardName(Card) : "…";
        Paint();
    }
    internal void SetChosen(bool value){if(chosen==value)return;chosen=value;Paint();}
    public override void OnPointerEnter(PointerEventData e){base.OnPointerEnter(e);hovered=true;Paint();hover?.Invoke(this,true);}
    public override void OnPointerExit(PointerEventData e){base.OnPointerExit(e);hovered=false;Paint();hover?.Invoke(this,false);}
    private void Paint()
    {
        if(!edge)return;
        edge.color=chosen ? MenuVisualTheme.MainAccent : hovered ? MenuVisualTheme.Silver : Color.clear;
        caption.text=chosen ? "✓ "+cardName : cardName;
        caption.color=MenuVisualTheme.Paper;
        glow.SetActive(chosen);
    }
}
