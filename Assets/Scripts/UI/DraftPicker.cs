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
    private RectTransform panel, tiles;
    private Text title, progress, status, selectionNames, detailHint;
    private Button confirm, poolToggle, previous, next;
    private DraftHand shown;
    private RectTransform detail;
    private DeckCardDetailsView inspector;
    private bool showPool, submitted;
    private int page;
    private string[] catalogKeys;
    private readonly HashSet<int> selected = new();
    private readonly Dictionary<int,DraftCardButton> cardButtons = new();
    private const int PageSize=16;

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
        ui.selectionNames.text="点击卡牌查看详情";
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
        ui.selectionNames=ReplayWidgets.Label(ui.panel,"",-199,-428,666,58,21);
        ui.selectionNames.color=MenuVisualTheme.ArchivePaper;
        ui.detailHint=ReplayWidgets.Label(ui.panel,"",379,-427,374,48,20,TextAnchor.MiddleRight);
        ui.detailHint.color=MenuVisualTheme.Silver;
        ui.previous=ReplayWidgets.Button(ui.panel,"上一页",314,-427,128,()=>{ui.page--;ui.Draw();});
        ui.next=ReplayWidgets.Button(ui.panel,"下一页",463,-427,128,()=>{ui.page++;ui.Draw();});
        ui.confirm=ReplayWidgets.Button(ui.panel,"确认取牌",750,-427,260,ui.Confirm,true);
        foreach (var button in ui.panel.GetComponentsInChildren<Button>()) MenuVisualTheme.StyleDeckTool(button,button==ui.confirm);
        MenuTypography.Use(ui.title,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(ui.title);
        return ui;
    }
    private void OnDestroy() => inspector?.Dispose();
    private void Close(){ gameObject.SetActive(false); Destroy(gameObject); }
    private void Update() => Sync();
    private void Sync()
    {
        if (!current()) {Close();return;}
        if(catalogKeys!=null)return;
        var hand=read();
        if(hand==null){Close();return;}
        if(hand.finished){ Close();finish();return; }
        bool paused=partnerConnected?.Invoke()==false;
        if(hand==shown) {
            if(pausedForPartner!=paused) { pausedForPartner=paused; Controls(); }
            return;
        }
        pausedForPartner=paused;
        if(shown==null || shown.revision!=hand.revision) { selected.Clear(); page=0; }
        shown=hand; submitted=false; Draw();
    }
    private void Confirm()
    {
        if(submitted || shown.waiting || partnerConnected?.Invoke()==false || selected.Count!=shown.required) return;
        submitted=true;
        Controls();
        submit(new DraftChoice{id=shown.id,revision=shown.revision,slots=selected.ToArray()});
    }
    private void Draw()
    {
        if(tiles!=null){tiles.gameObject.SetActive(false);Destroy(tiles.gameObject);}
        cardButtons.Clear();
        tiles=ReplayWidgets.Rect(panel,"Cards",0,0,1760,755);
        var keys=catalogKeys ?? (showPool ? shown.picked : shown.pack);
        page=Mathf.Clamp(page,0,Math.Max(0,(keys.Length-1)/PageSize));
        if(catalogKeys!=null) {
            status.text=$"{keys.Length} 张";
            progress.text=keys.Length==0 ? "无匹配卡牌" : $"第 {page+1} / {(keys.Length+PageSize-1)/PageSize} 页";
        } else {
            title.text=showPool ? "已抓牌池" : SealedPool.Title(shown.format,shown.products,shown.doublePick);
            progress.text=$"第 {shown.round} 包　·　第 {shown.step} 手　　 "+(shown.round==2?"向右传":"向左传") + (string.IsNullOrEmpty(shown.packSet) ? "" : "\n" + SealedEditionPicker.Caption(shown.packSet));
            poolToggle.GetComponentInChildren<Text>().text=showPool ? "回到当前包" : "已抓牌池 · "+shown.picked.Length;
        }
        previous.gameObject.SetActive(keys.Length>PageSize); next.gameObject.SetActive(keys.Length>PageSize);
        previous.interactable=page>0; next.interactable=(page+1)*PageSize<keys.Length;
        detailHint.text=showPool ? "点击卡牌查看详情" : "右键查看卡牌详情";
        detailHint.gameObject.SetActive(catalogKeys==null && keys.Length<=PageSize);
        var db=CardDatabaseRepository.LoadAll();
        int count=Math.Min(PageSize,keys.Length-page*PageSize);
        for(int index=0;index<count;index++){
            int slot=page*PageSize+index;
            int row=index/8, columns=showPool ? 8 : Math.Min(8,count-row*8);
            float x=(index%8-(columns-1)*.5f)*221;
            float y=!showPool && count<=8 ? 0 : 177-row*360;
            var card=DeckRepository.ResolveCard(SealedPool.Entry(keys[slot]),db);
            var tile=ReplayWidgets.Panel(tiles,"Card",x,y,208,326,Color.clear);
            var frame=ReplayWidgets.Panel(tile,"Edge",0,18,214,294,Color.clear).GetComponent<Image>();
            var inset=ReplayWidgets.Panel(frame.transform,"Inset",0,0,200,280,MenuVisualTheme.Ink);
            var face=ReplayWidgets.Panel(inset,"Art",0,0,196,276,MenuVisualTheme.Ink).GetComponent<Image>();
            face.preserveAspect=true;
            if(CardImageLibrary.TryLoadFullCard(card,out var sprite)){face.sprite=sprite;face.color=Color.white;}
            else MainMenuController.BindTileArt(face,card);
            var caption=ReplayWidgets.Label(tile,GamePreferences.CardName(card),0,-147,216,44,20,TextAnchor.MiddleCenter);
            caption.resizeTextForBestFit=true; caption.resizeTextMinSize=14; caption.resizeTextMaxSize=20;
            MenuTypography.OutlineOnArt(caption);
            var glow=ReplayWidgets.Rect(tile,"SelectionGlow",0,18,200,280);
            glow.SetAsFirstSibling();
            var halo=ReplayWidgets.Rect(glow,"Halo",0,0,232,312).gameObject.AddComponent<SealedRevealGlow>();
            halo.spread=16;
            halo.color=MenuVisualTheme.MainAccent;
            halo.raycastTarget=false;
            var glint=ReplayWidgets.Rect(glow,"Highlight",0,0,203,283).gameObject.AddComponent<ForgeStackGlow>();
            glint.CornerRadius=5;
            glint.WarmMetal=true;
            glint.Configure(false,true);
            var button=tile.gameObject.AddComponent<DraftCardButton>();
            button.Bind(frame,glow.gameObject,caption,()=>Inspect(card));
            cardButtons[slot]=button;
            button.transition=Selectable.Transition.None;
            button.onClick.AddListener(()=>{
                if(showPool){Inspect(card);return;}
                if(shown.waiting||submitted) return;
                if(!selected.Remove(slot)){
                    if(shown.required==1)selected.Clear();
                    if(selected.Count<shown.required)selected.Add(slot);
                }
                Controls();
            });
        }
        if (detail!=null) detail.SetAsLastSibling();
        if(catalogKeys==null) Controls();
    }
    private void Inspect(CardDefinition card)
    {
        if(detail!=null) return;
        detail=ReplayWidgets.Panel(transform,"CardDetails",0,0,0,0,MenuVisualTheme.DialogShade);
        detail.anchorMin=Vector2.zero; detail.anchorMax=Vector2.one;
        var box=ReplayWidgets.Panel(detail,"Details",0,0,1080,694,MenuVisualTheme.Recess);
        var heading=ReplayWidgets.Label(box,"卡牌详情",0,0,800,70,32);
        MenuVisualTheme.StyleDeckDialogSurface(box,heading,78);
        var image=ReplayWidgets.Panel(box,"Card",-302,-37,394,550,MenuVisualTheme.Ink).GetComponent<Image>();
        image.preserveAspect=true;
        ReplayWidgets.Panel(box,"ColumnRule",-73,-37,2,550,MenuVisualTheme.Etching).GetComponent<Image>().raycastTarget=false;
        var rules=ReplayWidgets.VerticalScroll(box,"Rules",218,-37,552,550,out var content);
        rules.viewport.GetComponent<Image>().color=Color.clear;
        content.sizeDelta=Vector2.zero;
        inspector=new DeckCardDetailsView(ReplayWidgets.Label(content,"",0,0,0,0));
        var preview=new LimitedCardPreview(image,inspector,box,280,308);
        preview.Show(card);
        var close=ReplayWidgets.Button(box,"关闭",429,308,144,()=>{
            inspector.Dispose(); inspector=null;
            detail.gameObject.SetActive(false); Destroy(detail.gameObject); detail=null;
        });
        MenuVisualTheme.StyleDeckTool(close);
        MenuVisualTheme.StyleRulesDialogFrame(box);
    }

    private void Controls()
    {
        foreach(var pair in cardButtons) pair.Value.SetChosen(!showPool && selected.Contains(pair.Key));
        confirm.interactable=!showPool && !pausedForPartner && !shown.waiting && !submitted && selected.Count==shown.required;
        confirm.gameObject.SetActive(!showPool);
        status.text=showPool ? $"已抓 {shown.picked.Length} 张" : $"已选  {selected.Count} / {shown.required}";
        selectionNames.text=showPool ? (shown.picked.Length==0 ? "取牌后会显示在这里" : $"第 {page+1} / {(shown.picked.Length+PageSize-1)/PageSize} 页") :
            pausedForPartner ? "等待另一位玩家重新连接…" :
            shown.waiting || submitted ? "已确认，等待另一位玩家取牌…" : selected.Count==0 ? $"点选 {shown.required} 张牌" :
            string.Join("　·　",selected.OrderBy(i=>i).Select(i=>GamePreferences.CardName(DeckRepository.ResolveCard(SealedPool.Entry(shown.pack[i]),CardDatabaseRepository.LoadAll()))));
    }
}

internal sealed class DraftCardButton : Button
{
    private Image edge;
    private GameObject glow;
    private Text caption;
    private Action inspect;
    private bool hovered,chosen;
    internal void Bind(Image frame,GameObject light,Text label,Action open){edge=frame;glow=light;caption=label;inspect=open;Paint();}
    internal void SetChosen(bool value){chosen=value;Paint();}
    public override void OnPointerEnter(PointerEventData e){base.OnPointerEnter(e);hovered=true;Paint();}
    public override void OnPointerExit(PointerEventData e){base.OnPointerExit(e);hovered=false;Paint();}
    public override void OnPointerClick(PointerEventData e)
    {
        if(e.button==PointerEventData.InputButton.Right){inspect?.Invoke();return;}
        base.OnPointerClick(e);
    }
    private void Paint()
    {
        if(!edge)return;
        edge.rectTransform.sizeDelta=new Vector2(202,282);
        edge.color=hovered && !chosen ? MenuVisualTheme.Silver : Color.clear;
        caption.color=chosen ? MenuVisualTheme.MainAccent : MenuVisualTheme.Paper;
        glow.SetActive(chosen);
    }
}
