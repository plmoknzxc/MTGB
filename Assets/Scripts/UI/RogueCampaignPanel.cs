using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

[Serializable] internal sealed class RoguePage
{
    public int seq, min, max, gold;
    public string title, body, reroll, layout;
    public RogueRow[] rows;
    public RogueMapNode[] map;
}

[Serializable] internal sealed class RogueRow
{
    public string title, detail, cardName, manaCost, typeLine, recordDate, recordWins, recordProgress;
    public bool disabled, discovered;
    public string traitId;
    public RogueManagementControl control;
}

[Serializable] internal sealed class RogueManagementControl
{
    public string kind, key, actionLabel;
    public int count, limit, cost;
    public bool active;
}

[Serializable] internal sealed class RogueMapNode
{
    public string title, kind, planeArt;
    public RogueGuardian guardian;
    public int row, column, choice;
    public int[] neighbors;
    public bool completed, available;
}

[Serializable] internal sealed class RogueGuardian
{
    public string title, cardName, detail;
    public int life;
}

// The local worker owns the run. This view moves with it between the menu and the battlefield.
internal sealed partial class RogueCampaignPanel : MonoBehaviour
{
    internal static bool ReturnToCampaign;
    private static RogueCampaignPanel active;
    private OnlineMatchSession session;
    private ExpeditionFlow expedition;
    private ExpeditionStore expeditionStore;
    private string battleId;
    private OnlineRoomConfig config;
    private Canvas canvas;
    private RectTransform panel, list;
    private RectTransform inset, guide, routeTools, rosterTools;
    private Text detailTitle, detailType;
    private TextMeshProUGUI commanderNotes, description, detail;
    private RectTransform commanderDivider, decisionSheet;
    private ScrollRect commanderScroll, commanderRoster;
    private const float CardGridPadding = 8;
    private Text summaryCaption, rulesCaption;
    private Button guideButton;
    private ScrollRect storyScroll, detailScroll, route;
    private Image artwork;
    private Text heading, footer, pageNumber;
    private Button confirm, previous, next, reroll, back, skipLoot, rewardPoolButton;
    private InputField search;
    private readonly List<int> selected = new();
    private RoguePage page;
    private int offset;
    private bool awaitingRewardArt;
    private RogueRow previewRow;
    private (string commander, string preview, string search, float scroll)? rosterView;
    private bool CommanderGrid => page?.layout=="commanders";
    private bool Market => page?.layout=="market";
    private bool Chest => page?.layout=="chest";
    private bool RewardGrid => page?.layout=="cardRewards" || Market;
    private int PageSize => Market?10:Chest?2:RewardGrid?4:7;
    private readonly List<(RectTransform tile, Action load)> pendingGridArt=new();
    private readonly Dictionary<int,(RectTransform rim,Text state)> commanderHighlights=new();
    private bool inBattle, failed, waitingForPage;

    internal static void Open()
    {
        if(active!=null)return;
        active=new GameObject("RogueCommander").AddComponent<RogueCampaignPanel>();
        DontDestroyOnLoad(active.gameObject);
        active.Begin();
    }

    private void Begin()
    {
        Build();
        try {
            var service=OnlineMatchService.EnsureInstance();
            string profile=OnlineClientProfileStore.NormalizeId(service.CurrentProfileId);
            string root=Application.persistentDataPath;
            expeditionStore=new ExpeditionStore(Path.Combine(root,"Expedition",profile),Path.Combine(root,"RogueCommander",profile));
            expedition=new ExpeditionFlow(expeditionStore,Path.Combine(Application.streamingAssetsPath,"expedition-catalog.json"));
            config=new OnlineRoomConfig { formatId="none", startingLife=20, firstPlayerSeat=0, bestOf=1 };
            Show(expedition.Page);
        } catch(Exception e) {
            expeditionStore?.Dispose();expeditionStore=null;
            Error(e.Message);
        }
    }

    private void Build()
    {
        canvas=ReplayWidgets.Canvas("RogueCommanderCanvas",1200);
        canvas.transform.SetParent(transform,false);
        var shade=ReplayWidgets.Panel(canvas.transform,"Shade",0,0,0,0,MenuVisualTheme.DialogShade);
        shade.anchorMin=Vector2.zero;shade.anchorMax=Vector2.one;
        panel=ReplayWidgets.Panel(shade,"Campaign",0,0,1240,820,MenuVisualTheme.ArchivePanel);
        MenuVisualTheme.StyleArchiveLintel(panel,76,.55f);
        heading=ReplayWidgets.Label(panel,"指挥官远征",-36,353,1060,60,32);
        MenuTypography.Use(heading,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(heading);
        back=Button("返回",520,350,130,Close);
        guideButton=Button("玩法规则",374,350,140,OpenGuide);
        storyScroll=ReplayWidgets.VerticalScroll(panel,"Story",0,250,1130,118,out var story);
        storyScroll.viewport.GetComponent<Image>().color=Color.clear;
        description=RulesLabel(story,"正在载入远征…",0,0,1070,118,21);
        description.rectTransform.pivot=new Vector2(.5f,1);
        description.rectTransform.anchorMin=description.rectTransform.anchorMax=new Vector2(.5f,1);
        storyScroll.scrollSensitivity=60;
        list=ReplayWidgets.Rect(panel,"Choices",-220,-45,626,440);
        commanderRoster=ReplayWidgets.VerticalScroll(panel,"CommanderRoster",-277,-36,836,544,out _);
        commanderRoster.viewport.GetComponent<Image>().color=Color.clear;
        commanderRoster.scrollSensitivity=72;
        commanderRoster.gameObject.SetActive(false);
        inset=ReplayWidgets.Panel(panel,"Details",329,-12,426,530,MenuVisualTheme.Recess);
        artwork=ReplayWidgets.Rect(inset,"CardArt",0,94,228,318).gameObject.AddComponent<Image>();
        artwork.preserveAspect=true;artwork.raycastTarget=false;
        detailTitle=ReplayWidgets.Label(inset,"",0,-94,384,46,24);
        MenuTypography.Use(detailTitle,MenuTypography.Face.Heading);
        detailType=ReplayWidgets.Label(inset,"",0,0,384,30,18,TextAnchor.UpperLeft);
        detailType.name="CardType";
        detailType.color=MenuVisualTheme.MainAccent;
        detailType.gameObject.SetActive(false);
        summaryCaption=ReplayWidgets.Label(inset,"",119,156,246,32,18);
        summaryCaption.color=MenuVisualTheme.MainAccent;
        commanderScroll=ReplayWidgets.VerticalScroll(inset,"CommanderSummary",119,62,246,170,out var summary);
        commanderScroll.viewport.GetComponent<Image>().color=Color.clear;
        commanderNotes=RulesLabel(summary,"",0,0,220,170,20);
        commanderNotes.rectTransform.anchorMin=commanderNotes.rectTransform.anchorMax=new Vector2(.5f,1);
        commanderNotes.rectTransform.pivot=new Vector2(.5f,1);
        commanderDivider=ReplayWidgets.Panel(inset,"RuleDivider",0,-35,492,2,MenuVisualTheme.Etching);
        commanderDivider.GetComponent<Image>().raycastTarget=false;
        rulesCaption=ReplayWidgets.Label(inset,"卡牌异能",0,-62,492,32,18);
        rulesCaption.color=MenuVisualTheme.MainAccent;
        detailScroll=ReplayWidgets.VerticalScroll(inset,"CardRules",0,0,354,436,out var notes);
        detail=RulesLabel(notes,"",0,0,378,410,20);
        detail.rectTransform.anchorMin=detail.rectTransform.anchorMax=new Vector2(.5f,1);
        detail.rectTransform.pivot=new Vector2(.5f,1);
        detailScroll.scrollSensitivity=55;
        search=ReplayWidgets.Input(panel,"",-338,204,390);
        var placeholder=ReplayWidgets.Label(search.transform,"搜索名称",0,0,366,46,20);
        placeholder.color=MenuVisualTheme.Silver;search.placeholder=placeholder;
        search.onValueChanged.AddListener(_=>{
            offset=0;
            ResetCardListScroll();
            if(CardArchivePage && toolListScroll!=null)toolListScroll.content.anchoredPosition=Vector2.zero;
            DrawRows();
        });
        BuildRosterTools();
        previous=Button("‹",-102,204,48,()=>{offset-=PageSize;DrawRows();});
        pageNumber=ReplayWidgets.Label(panel,"",-22,204,100,48,20,TextAnchor.MiddleCenter);
        next=Button("›",63,204,48,()=>{offset+=PageSize;DrawRows();});
        footer=ReplayWidgets.Label(panel,"",-318,-314,430,52,20);
        reroll=Button("重新抽取",230,-314,165,()=>Submit(true));
        skipLoot=Button("跳过战利品",143,-236,190,()=>Submit(false,skip:true));
        confirm=Button("确认",461,-351,211,()=>Submit(false),true);
        rewardPoolButton=Button("查看奖励牌",351,-355,198,
            ()=>OpenRosterPage(()=>expedition.OpenRewardPool(page.seq,previewRow?.cardName)));
        rewardPoolButton.gameObject.SetActive(false);
        MenuVisualTheme.StyleRulesDialogFrame(panel);
        MenuVisualTheme.DialogRim(inset,"DetailFrame",0,2.5f,MenuVisualTheme.Silver);
        MenuVisualTheme.DialogRim(search.transform,"SearchFrame",0,2f,MenuVisualTheme.Silver);
        Show(null);
    }

    private void OpenGuide()
    {
        if(guide!=null)return;
        guide=ReplayWidgets.Panel(canvas.transform,"CampaignGuide",0,0,0,0,MenuVisualTheme.DialogShade);
        guide.anchorMin=Vector2.zero;guide.anchorMax=Vector2.one;
        var sheet=ReplayWidgets.Panel(guide,"Rules",0,0,876,466,MenuVisualTheme.ArchivePanel);
        var viewport=((RectTransform)canvas.transform).rect;
        sheet.localScale=Vector3.one*Mathf.Min(1,(viewport.width-30)/876,(viewport.height-30)/466);
        MenuVisualTheme.StyleArchiveLintel(sheet,70,.55f);
        var title=ReplayWidgets.Label(sheet,"远征规则",-70,198,670,54,30);
        MenuTypography.Use(title,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(title);
        AddRule(126,"选择路线","选好指挥官，沿路线前往相连的地点，挑战守卫或处理事件。");
        AddRule(16,"时空战斗","掷出混沌面会引发混沌。掷出换境面会触发换境异能，战斗仍在当前时空继续。");
        AddRule(-110,"奖励与宝箱","战后可选牌、重抽或跳过。每收下一张奖励牌，获得 1 点移除点数。宝箱中的特质能为本次远征提供增益。");
        var dismiss=ReplayWidgets.Button(sheet,"关闭",344,198,124,()=>{guide.gameObject.SetActive(false);Destroy(guide.gameObject);guide=null;});
        MenuVisualTheme.StyleDeckTool(dismiss,false);
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
        void AddRule(float y,string label,string body){
            ReplayWidgets.Label(sheet,label,0,y,808,34,22).color=MenuVisualTheme.MainAccent;
            RulesLabel(sheet,body,0,y-52,808,64,21);
            if(y>0) ReplayWidgets.Panel(sheet,"RuleDivider",0,y-(y>100?78:94),808,1,MenuVisualTheme.Etching).GetComponent<Image>().raycastTarget=false;
        }
    }

    private Button Button(string label,float x,float y,float width,Action action,bool primary=false)
    {
        var b=ReplayWidgets.Button(panel,label,x,y,width,action,primary);
        MenuVisualTheme.StyleDeckTool(b,primary);
        return b;
    }

    private static void SetActionAvailable(Button button,bool available)
    {
        button.interactable=available;
        // The themed button tints its face separately from its text and frame.
        // Fade the complete control so its idle and disabled states stay distinct.
        if(!button.TryGetComponent<CanvasGroup>(out var group)){
            if(available)return;
            group=button.gameObject.AddComponent<CanvasGroup>();
        }
        group.alpha=available?1f:.52f;
    }

    private void Update()
    {
        if(panel!=null){
            var rect=((RectTransform)canvas.transform).rect;
            var sheet=decisionSheet!=null?decisionSheet:panel;
            float preferredScale=CardArchivePage || DeckManagement || RewardGrid || page?.map?.Length>0 || page?.layout=="expeditionSetup"?1.18f:1f;
            sheet.localScale=Vector3.one*Mathf.Min(preferredScale,Mathf.Min((rect.width-30)/sheet.sizeDelta.x,(rect.height-30)/sheet.sizeDelta.y));
        }
        if(awaitingRewardArt && CardDatabaseRepository.LoadedCatalog!=null && (!CardArchivePage || GamePreferences.Ready)){
            awaitingRewardArt=false;
            if(CardArchivePage){
                expedition.RefreshCardArchive();
                Show(expedition.Page);
            }else{
                DrawRows();
                ShowDetail(previewRow);
            }
        }
        LoadVisibleGridArt();
        if(failed || session==null || inBattle)return;
        try{
            session.Poll();
            if(session.Failure!=null){
                string reason=session.Failure;
                session.Dispose();session=null;
                expedition.Resume();
                Error(reason);
                return;
            }
            if(session.Ready){
                var service=OnlineMatchService.EnsureInstance();
                service.MatchEnded+=OnBattleEnded;
                service.EnterRogueBattle(session,config);
                inBattle=true;
                canvas.gameObject.SetActive(false);
            }
        }catch(Exception error){Error(error.Message);}
    }

    private void OnBattleEnded(OnlineMatchEndedMessage result)
    {
        if(result.matchId!=session?.MatchId)return;
        var player=result.finalView?.forge?.players?.FirstOrDefault(p=>p.seat==1);
        var surviving=player==null?null:(player.commandCards??Array.Empty<DuelCardView>())
            .Concat(player.battlefield??Array.Empty<DuelCardView>())
            .Concat((result.finalView.forge.stackItems??Array.Empty<DuelStackItem>())
                .Where(item=>item.controllerSeat==1 && item.source!=null).Select(item=>item.source))
            .Select(c=>c.originalName??c.name).ToArray();
        try{
            expedition.FinishBattle(battleId,result.winnerSeat,player?.life??1,result.aborted,surviving);
            Close();
        }catch(Exception error){
            Error("远征结算未能保存："+error.Message);
        }
    }

    private void Show(RoguePage value)
    {
        bool continuing=ManagementPage && value?.layout==page.layout;
        page=value;selected.Clear();waitingForPage=false;
        pendingGridArt.Clear();commanderHighlights.Clear();
        ClearManagement();
        if(!continuing){
            offset=0;
            toolScrollOffset=0;
            landTab=false;
            codexTab=CodexTabs[0];
            managementKey=null;
            search.SetTextWithoutNotify("");
            ResetCardListScroll();
        }
        awaitingRewardArt=(CommanderGrid || RewardGrid || DeckManagement || CardArchivePage) && CardDatabaseRepository.LoadedCatalog==null
            || (CardArchivePage && !GamePreferences.Ready);
        rosterTools.gameObject.SetActive(CommanderGrid);
        rewardPoolButton.gameObject.SetActive(CommanderGrid);
        canvas.gameObject.SetActive(page!=null || !inBattle);
        if(decisionSheet!=null){decisionSheet.gameObject.SetActive(false);Destroy(decisionSheet.gameObject);decisionSheet=null;}
        bool direct=page?.layout is "abandon" or "expeditionSetup" or "expeditionRestart";
        panel.gameObject.SetActive(!direct);
        if(direct){DrawDecisionSheet();return;}
        back.gameObject.SetActive(!inBattle);
        guideButton.gameObject.SetActive(!ToolsPage);
        heading.text=CommanderGrid?"选择远征主将":page?.title??"指挥官远征";
        bool reading=(page?.rows?.Length??0)==0 && (page?.map?.Length??0)==0;
        bool hasMap=page?.map?.Length>0;
        if(hasMap)rosterView=null;
        float width=RecordsPage?RecordsWidth():CardArchivePage?ArchiveWidth:ManagementPage?(DeckManagement?1410:ToolWidth):CommanderGrid?1432:RewardGrid?1512:hasMap?1370:Chest?1040:reading?800:1140;
        bool split=(page?.rows?.Length??0)>0 && (page?.map?.Length??0)==0;
        float inner=split?626:width-56;
        description.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,inner-60);
        description.text=CardSymbolText.Format(page?.body??"正在载入远征…");
        int storyHeight=reading?Mathf.Clamp(Mathf.CeilToInt(description.preferredHeight)+20,48,490):60;
        float height=ManagementPage?(DeckManagement?810:ToolPageHeight):Market?884:RewardGrid?740:CommanderGrid||hasMap?800:Chest?562:reading?storyHeight+(page==null?110:175):718;
        panel.sizeDelta=new Vector2(width,height);
        heading.rectTransform.sizeDelta=new Vector2(width-370,60);
        heading.rectTransform.anchoredPosition=new Vector2(-152,height/2-38);
        ((RectTransform)back.transform).anchoredPosition=new Vector2(width/2-89,height/2-38);
        ((RectTransform)guideButton.transform).anchoredPosition=new Vector2(width/2-(inBattle?96:240),height/2-38);
        confirm.gameObject.SetActive(page!=null);
        ((RectTransform)confirm.transform).anchoredPosition=new Vector2(width/2-133,-height/2+45);
        ((RectTransform)rewardPoolButton.transform).anchoredPosition=new Vector2(width/2-365,-height/2+45);
        var storyRect=(RectTransform)storyScroll.transform;
        storyRect.anchoredPosition=new Vector2(split?-220:0,height/2-(split?74:88)-storyHeight/2);
        storyRect.sizeDelta=new Vector2(inner,storyHeight);
        Fit(description,description.text,storyHeight);
        storyScroll.verticalNormalizedPosition=1;
        storyScroll.gameObject.SetActive(!CommanderGrid && !hasMap);
        list.anchoredPosition=CommanderGrid?new Vector2(-287,-41):RewardGrid?new Vector2(-218,-27):Chest?new Vector2(0,-17):new Vector2(-220,-45);
        inset.anchoredPosition=CommanderGrid?new Vector2(412,0):RewardGrid?new Vector2(517,-27):new Vector2(329,-12);
        inset.sizeDelta=CommanderGrid?new Vector2(544,605):RewardGrid?new Vector2(410,Market?600:464):new Vector2(426,530);
        ((RectTransform)search.transform).anchoredPosition=CommanderGrid?new Vector2(-533,267):new Vector2(-338,204);
        ((RectTransform)search.transform).sizeDelta=new Vector2(CommanderGrid?300:390,52);
        search.textComponent.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,CommanderGrid?276:366);
        search.placeholder.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,CommanderGrid?276:366);
        if(RewardGrid){
            storyRect.anchoredPosition=new Vector2(-345,284);
            description.color=MenuVisualTheme.MainAccent;
        }else description.color=MenuVisualTheme.Paper;
        if(Chest)storyRect.anchoredPosition=new Vector2(-163,169);
        if(Chest || RewardGrid)storyScroll.gameObject.SetActive(false);
        ((RectTransform)reroll.transform).anchoredPosition=RewardGrid?new Vector2(width/2-343,-height/2+45):new Vector2(230,-314);
        footer.rectTransform.anchoredPosition=CommanderGrid?new Vector2(-465,-height/2+45):RewardGrid?new Vector2(-506,-height/2+45):hasMap?new Vector2(-425,-height/2+45):new Vector2(-318,-314);
        footer.gameObject.SetActive(true);
        skipLoot.gameObject.SetActive(Chest && page.min==0);
        SetActionAvailable(skipLoot,true);
        if(Chest){
            ((RectTransform)skipLoot.transform).anchoredPosition=new Vector2(143,-height/2+45);
            ((RectTransform)reroll.transform).anchoredPosition=new Vector2(-390,-height/2+45);
        }
        pageNumber.gameObject.SetActive(true);
        RogueRow restoredPreview=null;
        if(CommanderGrid && rosterView is { } saved){
            rosterView=null;
            search.SetTextWithoutNotify(saved.search);
            commanderRoster.content.anchoredPosition=new Vector2(0,saved.scroll);
            int index=Array.FindIndex(page.rows,r=>!r.disabled && r.cardName==saved.commander);
            if(index>=0)selected.Add(index);
            restoredPreview=page.rows.FirstOrDefault(row=>row.cardName==saved.preview);
        }
        if(!ToolsPage)
            ShowDetail(restoredPreview??(selected.Count>0?page.rows[selected[0]]:page?.rows?.FirstOrDefault(row=>!row.disabled)??page?.rows?.FirstOrDefault()));
        if(route!=null){route.gameObject.SetActive(false);Destroy(route.gameObject);route=null;}
        if(routeTools!=null){routeTools.gameObject.SetActive(false);Destroy(routeTools.gameObject);routeTools=null;}
        list.gameObject.SetActive(!hasMap && !CommanderGrid);
        inset.gameObject.SetActive(!Chest && !hasMap && page?.rows?.Length>0);
        if(hasMap)DrawMap(page.map);
        search.gameObject.SetActive(!hasMap && !RewardGrid && !Chest && (page?.rows?.Length??0)>(CommanderGrid?6:PageSize));
        reroll.gameObject.SetActive(!string.IsNullOrWhiteSpace(page?.reroll));
        SetActionAvailable(reroll,true);
        if(reroll.gameObject.activeSelf)reroll.GetComponentInChildren<Text>().text=page.reroll;
        DrawRows();
    }

    private static TextMeshProUGUI RulesLabel(Transform parent,string value,float x,float y,float width,float height,int size)
    {
        var label=CardSymbolText.Create(parent,"RuleText",size,MenuVisualTheme.Paper);
        label.GetComponent<PreferenceText>().SetMenuFace(MenuTypography.Face.Reading);
        label.rectTransform.anchoredPosition=new Vector2(x,y);
        label.rectTransform.sizeDelta=new Vector2(width,height);
        label.alignment=TextAlignmentOptions.TopLeft;
        label.text=CardSymbolText.Format(value);
        return label;
    }

    private static void Fit(TextMeshProUGUI label,string value,int minimum)
    {
        label.text=CardSymbolText.Format(value);
        int height=Mathf.Max(minimum,Mathf.CeilToInt(label.preferredHeight)+22);
        label.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical,height);
        var parent=(RectTransform)label.transform.parent;
        parent.sizeDelta=new Vector2(0,height);
        parent.anchoredPosition=Vector2.zero;
    }

    private void DrawRows()
    {
        foreach(Transform child in list){child.gameObject.SetActive(false);Destroy(child.gameObject);}
        commanderRoster.gameObject.SetActive(CommanderGrid);
        if(ManagementPage){DrawManagement();return;}
        var rows=page?.rows??Array.Empty<RogueRow>();
        var query=search.text?.Trim()??"";
        var visible=Enumerable.Range(0,rows.Length).Where(i=>query.Length==0 ||
            (rows[i].title??"").IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0).ToArray();
        offset=Mathf.Clamp(offset,0,Mathf.Max(0,(visible.Length-1)/PageSize*PageSize));
        bool map=page?.map?.Length>0;
        bool paged=!map && !CommanderGrid && rows.Length>PageSize;
        previous.gameObject.SetActive(paged);next.gameObject.SetActive(paged);
        pageNumber.gameObject.SetActive(paged);
        ((RectTransform)previous.transform).anchoredPosition=RewardGrid?new Vector2(-89,284):new Vector2(-102,204);
        pageNumber.rectTransform.anchoredPosition=RewardGrid?new Vector2(-9,284):new Vector2(-22,204);
        ((RectTransform)next.transform).anchoredPosition=RewardGrid?new Vector2(76,284):new Vector2(63,204);
        SetActionAvailable(previous,offset>0);
        SetActionAvailable(next,offset+PageSize<visible.Length);
        pageNumber.text=paged?(offset/PageSize+1)+" / "+Mathf.Max(1,(visible.Length+PageSize-1)/PageSize):"";
        if(Chest || RewardGrid){
            float x=Chest?-150:-175, y=Chest?181:panel.rect.height/2-78;
            ReplayWidgets.Label(list,page.body,x,y,Chest?648:660,42,Chest?22:24).color=MenuVisualTheme.MainAccent;
            if(RewardGrid){
                float bottom=-panel.rect.height/2+112;
                ReplayWidgets.Panel(list,"OfferFooterRule",218,bottom,1444,1,MenuVisualTheme.Etching);
                if(paged){
                    ((RectTransform)previous.transform).anchoredPosition=new Vector2(100,y-27);
                    pageNumber.rectTransform.anchoredPosition=new Vector2(177,y-27);
                    ((RectTransform)next.transform).anchoredPosition=new Vector2(254,y-27);
                }
            }
            if(Chest && paged){
                ((RectTransform)previous.transform).anchoredPosition=new Vector2(269,164);
                pageNumber.rectTransform.anchoredPosition=new Vector2(346,164);
                ((RectTransform)next.transform).anchoredPosition=new Vector2(424,164);
            }
        }
        if(CommanderGrid)DrawCommanderRoster(rows,visible);
        for(int j=0;!map && !CommanderGrid && j<PageSize && offset+j<visible.Length;j++){
            int i=visible[offset+j];var item=rows[i];bool picked=selected.Contains(i);
            if(Chest){DrawChestLoot(item,i,j,Math.Min(PageSize,visible.Length-offset),picked);continue;}
            if(RewardGrid){DrawRewardTile(item,i,j,Math.Min(PageSize,visible.Length-offset),picked);continue;}
            var b=ReplayWidgets.Button(list,(picked?"✓　":"")+item.title,0,185-61*j,626,()=>Pick(i));
            MenuVisualTheme.StyleDeckOption(b,picked);
            var label=b.GetComponentInChildren<Text>();label.alignment=TextAnchor.MiddleLeft;
            label.rectTransform.sizeDelta=new Vector2(item.disabled?465:582,46);
            if(item.disabled){
                label.rectTransform.anchoredPosition=new Vector2(-58,0);
                label.color=MenuVisualTheme.Silver;
                var state=ReplayWidgets.Label(b.transform,"暂不可选",246,0,98,42,16,TextAnchor.MiddleRight);
                state.color=MenuVisualTheme.Silver;
            }
        }
        UpdateSelectionControls();
    }

    private void UpdateSelectionControls()
    {
        var rows=page?.rows??Array.Empty<RogueRow>();
        bool map=page?.map?.Length>0;
        footer.text=map?(selected.Count==0?"沿亮起的路线选择地点":page.rows[selected[0]].title):page!=null && page.max>0?"已选 "+selected.Count+" / "+page.max:"";
        confirm.GetComponentInChildren<Text>().text=RewardGrid?(selected.Count==0?"跳过奖励":"领取所选卡牌"):map?"进入地点":"确认";
        if(CommanderGrid){
            footer.text=selected.Count>0?"已选　"+rows[selected[0]].title:"请选择一位主将";
            confirm.GetComponentInChildren<Text>().text="确认选择";
        }
        bool canConfirm=!waitingForPage && page!=null && selected.Count>=page.min && selected.Count<=page.max;
        if(Chest){
            footer.gameObject.SetActive(false);
            confirm.GetComponentInChildren<Text>().text="领取战利品";
            canConfirm &= selected.Count>0;
        }
        if(Market){
            int total=selected.Sum(i=>rows[i].control.cost);
            footer.text=selected.Count==0?"":$"已选 {selected.Count} 件　·　合计 {total} 金币";
            confirm.GetComponentInChildren<Text>().text=selected.Count==0?"离开集市":total>page.gold?"金币不足":"确认购买";
            canConfirm &= total<=page.gold;
        }
        SetActionAvailable(confirm,canConfirm);
    }

    private void DrawChestLoot(RogueRow row,int index,int slot,int count,bool picked)
    {
        float y=count==1?0:slot==0?65:-79;
        var tile=ReplayWidgets.Panel(list,"Treasure",0,y,950,131,
            picked?Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.MainAccent,.12f):MenuVisualTheme.Recess);
        var accent=picked?MenuVisualTheme.MainAccent:MenuVisualTheme.Etching;
        var mark=ReplayWidgets.Panel(tile,"Selection",-433,0,21,21,accent);
        mark.localRotation=Quaternion.Euler(0,0,45);
        var center=ReplayWidgets.Panel(mark,"Interior",0,0,16,16,MenuVisualTheme.Recess);
        if(picked)ReplayWidgets.Panel(center,"Selected",0,0,9,9,accent);
        bool hasArt=CardImageLibrary.TryLoadExpeditionTrait(row.traitId,out var icon);
        if(hasArt){
            var image=ReplayWidgets.Rect(tile,"TraitArt",-351,0,99,99).gameObject.AddComponent<Image>();
            image.sprite=icon;image.preserveAspect=true;image.raycastTarget=false;
        }
        var name=ReplayWidgets.Label(tile,row.title,hasArt?-224:-289,0,hasArt?134:228,91,26);
        MenuTypography.Use(name,MenuTypography.Face.Heading);
        name.resizeTextForBestFit=true;name.resizeTextMinSize=19;name.resizeTextMaxSize=26;
        ReplayWidgets.Panel(tile,"ColumnRule",-157,0,1,79,MenuVisualTheme.Etching);
        DrawReadingArea(tile,"LootRules",155,0,566,101,row.detail,true);
        var button=tile.gameObject.AddComponent<Button>();
        button.targetGraphic=tile.GetComponent<Image>();
        button.onClick.AddListener(()=>Pick(index));
        MenuVisualTheme.DialogRim(tile,"LootFrame",0,picked?3:1.5f,accent);
    }

    private static void DrawReadingArea(RectTransform parent,string id,float x,float y,float width,float height,string value,bool centerShortText)
    {
        var scroll=ReplayWidgets.VerticalScroll(parent,id,x,y,width,height,out var body);
        scroll.viewport.GetComponent<Image>().color=Color.clear;
        body.sizeDelta=Vector2.zero;
        // Keep the reading margin constant when a longer rule needs the scrollbar.
        var layout=body.gameObject.AddComponent<VerticalLayoutGroup>();
        layout.childAlignment=TextAnchor.UpperLeft;
        layout.childControlWidth=layout.childControlHeight=true;
        layout.childForceExpandWidth=true;layout.childForceExpandHeight=false;
        layout.padding=new RectOffset(0,5,0,0);
        layout.spacing=12;
        foreach(string paragraph in (value??"").Split(new[]{'\r','\n'},StringSplitOptions.RemoveEmptyEntries)){
            var label=RulesLabel(body,paragraph,0,0,width-25,0,20);
            label.lineSpacing=3;
        }
        var fitter=body.gameObject.AddComponent<ContentSizeFitter>();
        fitter.verticalFit=ContentSizeFitter.FitMode.PreferredSize;
        LayoutRebuilder.ForceRebuildLayoutImmediate(body);
        if(centerShortText){
            body.pivot=new Vector2(.5f,.5f);
            body.anchorMin=new Vector2(0,.5f);body.anchorMax=new Vector2(1,.5f);
        }
        scroll.verticalNormalizedPosition=1;
    }

    private static CardDefinition FindPreview(RogueRow row)
    {
        if(string.IsNullOrEmpty(row?.cardName))return null;
        var parts=row.control?.key?.Split('|');
        if(parts?.Length>=3){
            int.TryParse(parts[2],out int art);
            return ExpeditionFlow.Definition(row.cardName,parts[1],art,parts.Length>=4?parts[3]:null);
        }
        return ExpeditionFlow.Definition(row.cardName);
    }

    private void DrawRewardTile(RogueRow row,int index,int slot,int count,bool picked)
    {
        int columns=Market?5:Math.Max(3,count);
        float gap=Market?12:16, width=(1008-gap*(columns-1))/columns;
        float height=Market?292:464;
        float x=-504+width/2+(slot%columns)*(width+gap);
        float y=Market?154-(slot/columns)*308:0;
        var border=ReplayWidgets.Panel(list,"RewardCard",x,y,width,height,MenuVisualTheme.Recess);
        var face=ReplayWidgets.Rect(border,"Face",0,0,width,height);
        var button=border.gameObject.AddComponent<Button>();
        button.targetGraphic=border.GetComponent<Image>();
        button.onClick.AddListener(()=>Pick(index));
        var hover=border.gameObject.AddComponent<EventTrigger>();
        var enter=new EventTrigger.Entry {eventID=EventTriggerType.PointerEnter};
        enter.callback.AddListener(_=>ShowDetail(row));
        hover.triggers.Add(enter);
        var card=FindPreview(row);
        Sprite sprite=null;
        bool hasArt=card!=null && (Market?CardImageLibrary.TryLoadThumbnail(card,out sprite):CardImageLibrary.TryLoadFullCard(card,out sprite));
        float captionHeight=Market?70:64;
        float artHeight=height-captionHeight-14;
        float artY=(captionHeight-2)/2;
        if(hasArt){
            var image=ReplayWidgets.Rect(face,"CardArt",0,artY,width-16,artHeight).gameObject.AddComponent<Image>();
            image.sprite=sprite;image.preserveAspect=true;image.raycastTarget=false;
        }else{
            var summary=ReplayWidgets.Rect(face,"CardSummary",0,artY,width-20,artHeight);
            if(string.IsNullOrEmpty(row.typeLine) && string.IsNullOrEmpty(row.manaCost) && string.IsNullOrEmpty(row.detail))
                ReplayWidgets.Label(summary,"暂无卡图",0,0,width-30,40,20,TextAnchor.MiddleCenter).color=MenuVisualTheme.Silver;
            else DrawCardSummary(summary,row,width-30,false);
        }
        float bottom=-height/2;
        ReplayWidgets.Panel(face,"CaptionDivider",0,bottom+captionHeight,width-22,1,MenuVisualTheme.Etching);
        var caption=ReplayWidgets.Label(face,row.title,0,bottom+(Market?48:31),width-20,Market?36:52,Market?21:25,TextAnchor.MiddleCenter);
        caption.resizeTextForBestFit=true;caption.resizeTextMinSize=Market?16:19;caption.resizeTextMaxSize=Market?21:25;
        if(Market){
            var price=ReplayWidgets.Label(face,$"{row.control.cost} 金币",0,bottom+18,width-20,31,20,TextAnchor.MiddleCenter);
            price.color=row.disabled?MenuVisualTheme.Silver:MenuVisualTheme.MainAccent;
        }
        MenuVisualTheme.DialogRim(border,"OfferFrame",0,picked?3:1,picked?MenuVisualTheme.MainAccent:MenuVisualTheme.Etching);
        if(!picked)return;
        var badge=ReplayWidgets.Panel(face,"Picked",width/2-35,height/2-17,64,28,MenuVisualTheme.Primary);
        ReplayWidgets.Label(badge,"已选",0,0,62,28,17,TextAnchor.MiddleCenter);
    }

    private static void DrawCardSummary(Transform face,RogueRow row,float width,bool showName=true)
    {
        if(showName){
            var name=ReplayWidgets.Label(face,row.title,0,62,width,47,20);
            name.resizeTextForBestFit=true;name.resizeTextMinSize=13;name.resizeTextMaxSize=20;
        }
        var type=ReplayWidgets.Label(face,CardTypeText.Line(row.typeLine),0,19,width,38,17);
        type.resizeTextForBestFit=true;type.resizeTextMinSize=12;type.resizeTextMaxSize=17;
        type.color=MenuVisualTheme.MainAccent;
        bool costShown=!string.IsNullOrEmpty(row.manaCost);
        if(costShown){
            var cost=RulesLabel(face,row.manaCost,0,-17,width,32,19);
            cost.alignment=TextAlignmentOptions.MidlineLeft;
            cost.enableAutoSizing=true;cost.fontSizeMin=12;cost.fontSizeMax=19;
        }
        var summary=RulesLabel(face,row.detail,0,costShown?-62:-45,width,costShown?54:88,16);
        summary.overflowMode=TextOverflowModes.Ellipsis;
    }

    private void ResetCardListScroll()
    {
        commanderRoster.StopMovement();
        commanderRoster.content.anchoredPosition=Vector2.zero;
        deckListOffset=0;
        if(deckListScroll!=null){
            deckListScroll.StopMovement();
            deckListScroll.content.anchoredPosition=Vector2.zero;
        }
    }

    private static void SizeCardGrid(ScrollRect scroll,int rows,float tileHeight,float rowHeight,float offset)
    {
        float height=rows==0?0:(rows-1)*rowHeight+tileHeight+2*CardGridPadding;
        float viewportHeight=((RectTransform)scroll.transform).rect.height;
        scroll.content.sizeDelta=new Vector2(0,Mathf.Max(viewportHeight,height));
        scroll.StopMovement();
        scroll.content.anchoredPosition=new Vector2(0,Mathf.Clamp(offset,0,Mathf.Max(0,height-viewportHeight)));
    }

    private void BuildRosterTools()
    {
        rosterTools=ReplayWidgets.Rect(panel,"ExpeditionTools",-116,267,468,52);
        Add("以太工坊",ExpeditionRosterTool.Workshop,StackControlIcon.Kind.Cog,-156);
        Add("远征记录",ExpeditionRosterTool.Records,StackControlIcon.Kind.Ledger,0);
        Add("远征图鉴",ExpeditionRosterTool.Codex,StackControlIcon.Kind.Book,156);
        rosterTools.gameObject.SetActive(false);
        void Add(string title,ExpeditionRosterTool tool,StackControlIcon.Kind icon,float x)
        {
            var button=ReplayWidgets.Button(rosterTools,title,x,0,144,()=>OpenRosterPage(()=>expedition.OpenRosterTool(page.seq,tool)));
            MenuVisualTheme.StyleDeckTool(button,false);
            var label=button.GetComponentInChildren<Text>();
            label.rectTransform.anchoredPosition=new Vector2(14,0);
            label.rectTransform.sizeDelta=new Vector2(104,48);
            AddToolIcon(button.transform,icon,-51,0,22);
        }
    }

    private static void AddToolIcon(Transform parent,StackControlIcon.Kind kind,float x,float y,float size)
    {
        var icon=ReplayWidgets.Rect(parent,"Icon",x,y,size,size).gameObject.AddComponent<StackControlIcon>();
        icon.SetKind(kind);
        icon.color=MenuVisualTheme.MainAccent;
        icon.raycastTarget=false;
    }

    private void OpenRosterPage(Func<bool> open)
    {
        if(!CommanderGrid || waitingForPage)return;
        var previous=(selected.Count>0?page.rows[selected[0]].cardName:null,previewRow?.cardName,
            search.text,commanderRoster.content.anchoredPosition.y);
        try{
            if(!open())return;
            rosterView=previous;
            Show(expedition.Page);
        }catch(Exception error){Error(error.Message);}
    }

    private void LoadVisibleGridArt()
    {
        var scroll=CommanderGrid?commanderRoster:DeckManagement?deckListScroll:null;
        if(scroll==null || !scroll.isActiveAndEnabled || pendingGridArt.Count==0)return;
        float first=scroll.content.anchoredPosition.y;
        float last=first+scroll.viewport.rect.height;
        int budget=2;
        for(int i=0;i<pendingGridArt.Count && budget>0;i++){
            var pending=pendingGridArt[i];
            float half=pending.tile.rect.height/2;
            float center=scroll.content.rect.height/2-pending.tile.anchoredPosition.y;
            if(center+half<first || center-half>last)continue;
            pendingGridArt.RemoveAt(i--);
            pending.load();
            budget--;
        }
    }

    private void DrawCommanderRoster(RogueRow[] rows,int[] visible)
    {
        var content=commanderRoster.content;
        pendingGridArt.Clear();commanderHighlights.Clear();
        foreach(Transform child in content){child.gameObject.SetActive(false);Destroy(child.gameObject);}
        const int columns=3;
        const float tileHeight=252, rowHeight=270;
        SizeCardGrid(commanderRoster,(visible.Length+columns-1)/columns,tileHeight,rowHeight,content.anchoredPosition.y);
        float firstRow=content.rect.height/2-CardGridPadding-tileHeight/2;
        for(int j=0;j<visible.Length;j++){
            int i=visible[j];
            DrawCommanderTile(rows[i],i,(j%columns-1)*269,firstRow-j/columns*rowHeight);
        }
        if(visible.Length==0)
            ReplayWidgets.Label(content,"没有符合条件的主将",0,0,560,60,23,TextAnchor.MiddleCenter);
        UpdateCommanderHighlights();
    }

    private void DrawCommanderTile(RogueRow row,int index,float x,float y)
    {
        var tile=ReplayWidgets.Panel(commanderRoster.content,"CommanderTile",x,y,253,252,MenuVisualTheme.Recess);
        var button=tile.gameObject.AddComponent<Button>();
        button.targetGraphic=tile.GetComponent<Image>();
        button.onClick.AddListener(()=>Pick(index));
        Text state=null;
        bool hasCard=!string.IsNullOrEmpty(row.cardName);
        var edge=row.disabled?Color.Lerp(MenuVisualTheme.Etching,MenuVisualTheme.Silver,.55f):MenuVisualTheme.Silver;
        var caption=ReplayWidgets.Label(tile,row.title,0,hasCard?-78:0,225,36,21,TextAnchor.MiddleLeft);
        MenuTypography.Use(caption,MenuTypography.Face.Heading);
        caption.resizeTextForBestFit=true;caption.resizeTextMinSize=16;caption.resizeTextMaxSize=21;
        if(hasCard){
            state=ReplayWidgets.Label(tile,"",0,-104,225,25,16);
            pendingGridArt.Add((tile,()=>{
                if(!CardImageLibrary.TryLoadExpeditionPortrait(row.cardName,true,out var face) &&
                    !CardImageLibrary.TryLoadThumbnail(FindPreview(row),out face))return;
                var image=ReplayWidgets.Rect(tile,"Portrait",0,33,243,176).gameObject.AddComponent<RawImage>();
                CardArtCrop.Illustration(image,face);
                if(row.disabled)image.color=new Color(.78f,.78f,.8f,1);
                image.raycastTarget=false;
                ReplayWidgets.Panel(tile,"NameRule",0,-56,242,2,edge).GetComponent<Image>().raycastTarget=false;
            }));
        }
        MenuVisualTheme.DialogRim(tile,"TileFrame",0,2.5f,edge);
        var rim=MenuVisualTheme.DialogRim(tile,"Selection",0,5,MenuVisualTheme.MainAccent);
        commanderHighlights[index]=(rim,state);
    }

    private void UpdateCommanderHighlights()
    {
        foreach(var pair in commanderHighlights){
            bool picked=selected.Contains(pair.Key);
            var (rim,state)=pair.Value;
            rim.gameObject.SetActive(picked);
            if(state==null)continue;
            state.text=picked?"已选择":page.rows[pair.Key].disabled?"未解锁 · 查看条件":"可选择";
            state.color=picked?MenuVisualTheme.MainAccent:MenuVisualTheme.Silver;
        }
    }

    private void Pick(int i)
    {
        if(waitingForPage)return;
        var item=page.rows[i];ShowDetail(item);
        if(item.disabled){
            if(CommanderGrid){selected.Clear();UpdateCommanderHighlights();UpdateSelectionControls();}
            return;
        }
        if(!selected.Remove(i)){
            if(page.max==1)selected.Clear();
            if(selected.Count<page.max)selected.Add(i);
        }
        if(CommanderGrid){UpdateCommanderHighlights();UpdateSelectionControls();}
        else DrawRows();
    }

    private void ShowDetail(RogueRow row)
    {
        previewRow=row;
        if(CommanderGrid)SetActionAvailable(rewardPoolButton,!string.IsNullOrEmpty(row?.cardName));
        Sprite sprite=null;
        if(!string.IsNullOrEmpty(row?.traitId))CardImageLibrary.TryLoadExpeditionTrait(row.traitId,out sprite);
        if(sprite==null && (!CommanderGrid || !CardImageLibrary.TryLoadExpeditionPortrait(row?.cardName,false,out sprite))){
            var card=FindPreview(row);
            if(card!=null)CardImageLibrary.TryLoadFullCard(card,out sprite);
        }
        if(sprite==null && row?.control?.kind=="时空")CardImageLibrary.TryLoadPlanarArt(row.cardName,out sprite);
        artwork.rectTransform.localRotation=Quaternion.identity;
        artwork.sprite=sprite;artwork.enabled=sprite!=null;
        bool frameTrait=page?.layout=="codex" && sprite!=null && !string.IsNullOrEmpty(row?.traitId);
        if(frameTrait && traitArtRim==null){
            traitArtRim=MenuVisualTheme.DialogRim(artwork.transform,"TraitArtFrame",-5,2,MenuVisualTheme.MainAccent);
            MenuVisualTheme.DialogRim(traitArtRim,"InnerEdge",2,3,MenuVisualTheme.Recess);
        }
        if(traitArtRim!=null)traitArtRim.gameObject.SetActive(frameTrait);
        detailTitle.text=row?.title??"";
        string type=CardTypeText.Line(row?.typeLine);
        if(string.IsNullOrEmpty(type) && !string.IsNullOrEmpty(row?.cardName) && FindPreview(row) is CardDefinition printed)
            type=GamePreferences.CardType(printed);
        detailType.text=type;
        detailType.gameObject.SetActive(!string.IsNullOrEmpty(type));
        commanderScroll.gameObject.SetActive(CommanderGrid);
        summaryCaption.gameObject.SetActive(CommanderGrid);
        rulesCaption.gameObject.SetActive(CommanderGrid);
        commanderDivider.gameObject.SetActive(CommanderGrid);
        var detailRect=(RectTransform)detailScroll.transform;
        if(CommanderGrid){
            rulesCaption.text="卡牌异能";
            rulesCaption.rectTransform.anchoredPosition=new Vector2(0,-62);
            rulesCaption.rectTransform.sizeDelta=new Vector2(492,32);
            commanderDivider.anchoredPosition=new Vector2(0,-35);
            commanderDivider.sizeDelta=new Vector2(492,2);
            artwork.rectTransform.sizeDelta=new Vector2(224,310);
            float top=inset.rect.yMax-14;
            artwork.rectTransform.anchoredPosition=new Vector2(-128,top-155);
            float columnLeft=sprite!=null?artwork.rectTransform.anchoredPosition.x+artwork.rectTransform.rect.width/2+12:inset.rect.xMin+22;
            float columnWidth=inset.rect.xMax-16-columnLeft, columnX=columnLeft+columnWidth/2;
            detailTitle.alignment=TextAnchor.UpperLeft;
            detailTitle.verticalOverflow=VerticalWrapMode.Truncate;
            detailTitle.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,columnWidth);
            float titleHeight=Mathf.Ceil(detailTitle.preferredHeight);
            detailTitle.rectTransform.sizeDelta=new Vector2(columnWidth,titleHeight);
            detailTitle.rectTransform.anchoredPosition=new Vector2(columnX,top-titleHeight/2);
            float typeTop=top-titleHeight-6;
            float typeHeight=PlaceDetailType(columnX,typeTop,columnWidth);
            string[] sections=(row?.detail??"").Split(new[]{"\n\n"},2,StringSplitOptions.None);
            summaryCaption.text=row?.disabled==true?"解锁条件":"卡组主题";
            float captionTop=typeTop-typeHeight-10;
            summaryCaption.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,columnWidth);
            float captionHeight=Mathf.Ceil(summaryCaption.preferredHeight);
            summaryCaption.rectTransform.sizeDelta=new Vector2(columnWidth,captionHeight);
            summaryCaption.rectTransform.anchoredPosition=new Vector2(columnX,captionTop-captionHeight/2);
            var summaryRect=(RectTransform)commanderScroll.transform;
            float summaryTop=captionTop-captionHeight-4;
            float summaryHeight=Mathf.Max(1,summaryTop-(commanderDivider.anchoredPosition.y+10));
            summaryRect.anchoredPosition=new Vector2(columnX,summaryTop-summaryHeight/2);
            summaryRect.sizeDelta=new Vector2(columnWidth,summaryHeight);
            commanderNotes.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,columnWidth-22);
            Fit(commanderNotes,sections[0],Mathf.CeilToInt(summaryHeight));
            commanderScroll.StopMovement();
            commanderScroll.verticalNormalizedPosition=1;
            string rules=sections.Length==2?sections[1]:"";
            if(string.IsNullOrEmpty(rules))rules=GamePreferences.CardRules(FindPreview(row));
            rulesCaption.gameObject.SetActive(rules.Length>0);
            detailRect.anchoredPosition=new Vector2(0,-185);
            detailRect.sizeDelta=new Vector2(498,200);
            detail.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,458);
            Fit(detail,rules,200);
            detailScroll.verticalNormalizedPosition=1;
            return;
        }
        artwork.rectTransform.sizeDelta=new Vector2(228,318);
        artwork.rectTransform.anchoredPosition=new Vector2(0,94);
        detailTitle.rectTransform.sizeDelta=new Vector2(384,46);
        detailTitle.alignment=TextAnchor.MiddleLeft;
        detailTitle.rectTransform.anchoredPosition=new Vector2(0,sprite!=null?-91:228);
        detailRect.anchoredPosition=new Vector2(0,sprite!=null?-187:-26);
        detailRect.sizeDelta=new Vector2(410,sprite!=null?142:442);
        string body=row?.detail??"";
        if(string.IsNullOrEmpty(body))body=GamePreferences.CardRules(FindPreview(row));
        if(sprite==null && !string.IsNullOrEmpty(row?.manaCost))
            body=row.manaCost+(string.IsNullOrEmpty(body)?"":"\n\n"+body);
        if(CardArchivePage && row!=null && row.control?.kind!="leave"){
            LayoutCodexDetail(row,sprite,body);
            return;
        }
        if(RewardGrid){
            float top=inset.rect.height/2-20;
            float artHeight=Market?226:178;
            float artWidth=artHeight*.715f;
            artwork.rectTransform.sizeDelta=new Vector2(artWidth,artHeight);
            artwork.rectTransform.anchoredPosition=new Vector2(-183+artWidth/2,top-artHeight/2);
            float textLeft=sprite!=null?-183+artWidth+16:-183;
            float textWidth=183-textLeft, textX=textLeft+textWidth/2;
            detailTitle.rectTransform.sizeDelta=new Vector2(textWidth,100);
            float nameHeight=Mathf.Clamp(Mathf.Ceil(detailTitle.preferredHeight),42,100);
            detailTitle.rectTransform.sizeDelta=new Vector2(textWidth,nameHeight);
            detailTitle.rectTransform.anchoredPosition=new Vector2(textX,top-nameHeight/2);
            float typeHeight=PlaceDetailType(textX,top-nameHeight-6,textWidth);
            float dividerY=top-Mathf.Max(sprite!=null?artHeight:0,nameHeight+6+typeHeight)-16;
            commanderDivider.gameObject.SetActive(true);
            commanderDivider.anchoredPosition=new Vector2(0,dividerY);
            commanderDivider.sizeDelta=new Vector2(366,1.5f);
            float rulesTop=dividerY-16, bottom=-inset.rect.height/2+18;
            detailRect.sizeDelta=new Vector2(374,rulesTop-bottom);
            detailRect.anchoredPosition=new Vector2(0,(rulesTop+bottom)/2);
            detail.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,348);
            Fit(detail,body,Mathf.CeilToInt(rulesTop-bottom));
            detailScroll.StopMovement();
            detailScroll.verticalNormalizedPosition=1;
            return;
        }
        if(DeckManagement && sprite!=null){
            artwork.rectTransform.sizeDelta=new Vector2(166,226);
            artwork.rectTransform.anchoredPosition=new Vector2(-117,133);
            detailTitle.rectTransform.sizeDelta=new Vector2(188,116);
            float nameHeight=Mathf.Min(116,Mathf.Ceil(detailTitle.preferredHeight));
            float typeHeight=PlaceDetailType(94,0,188);
            float typeTop=136+(typeHeight-nameHeight)/2;
            detailTitle.rectTransform.sizeDelta=new Vector2(188,nameHeight);
            detailTitle.rectTransform.anchoredPosition=new Vector2(94,typeTop+nameHeight/2+3);
            detailType.rectTransform.anchoredPosition=new Vector2(94,typeTop-typeHeight/2-3);
            detailRect.anchoredPosition=new Vector2(0,-122);
            detailRect.sizeDelta=new Vector2(410,250);
        }else{
            float typeHeight=PlaceDetailType(0,sprite!=null?-114:202,384);
            detailRect.anchoredPosition-=new Vector2(0,typeHeight/2);
            detailRect.sizeDelta-=new Vector2(0,typeHeight);
        }
        detail.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,378);
        Fit(detail,body,Mathf.CeilToInt(detailRect.sizeDelta.y));
        detailScroll.verticalNormalizedPosition=1;
    }

    private float PlaceDetailType(float x,float edge,float width)
    {
        if(!detailType.gameObject.activeSelf)return 0;
        var rect=detailType.rectTransform;
        rect.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,width);
        float height=Mathf.Clamp(Mathf.Ceil(detailType.preferredHeight),24,72);
        rect.sizeDelta=new Vector2(width,height);
        rect.anchoredPosition=new Vector2(x,edge-height/2);
        return height;
    }

    private void DrawMap(RogueMapNode[] nodes)
    {
        const float mapWidth=895, mapHeight=548, step=116;
        route=ReplayWidgets.VerticalScroll(panel,"BranchMap",-199,-32,mapWidth,mapHeight,out var content);
        MenuVisualTheme.DialogRim(route.transform,"MapFrame",0,2,MenuVisualTheme.Etching);
        var layers=nodes.Select((node,id)=>(node,id)).GroupBy(v=>v.node.row).OrderBy(g=>g.Key).ToArray();
        int bottom=layers.First().Key, summit=layers.Last().Key;
        int current=nodes.Where(n=>n.available).Select(n=>n.row).DefaultIfEmpty(bottom).Min();
        float height=Mathf.Max(mapHeight,(summit-bottom+1)*step+32);
        content.sizeDelta=new Vector2(0,height);
        var positions=new Vector2[nodes.Length];
        var widths=new float[nodes.Length];
        foreach(var layer in layers){
            var row=layer.OrderBy(v=>v.node.column).ToArray();
            float span=Mathf.Min(mapWidth-270,Mathf.Max(0,(row.Length-1)*205));
            float y=-height+63+(layer.Key-bottom)*step;
            if(layer.Key==current){
                var band=ReplayWidgets.Panel(content,"ReachableFloor",0,0,mapWidth-10,79,Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.MainAccent,.10f));
                band.anchorMin=band.anchorMax=new Vector2(.5f,1);band.anchoredPosition=new Vector2(0,y);
                band.GetComponent<Image>().raycastTarget=false;
            }
            var floor=ReplayWidgets.Label(content,(layer.Key+1).ToString("00"),0,0,45,36,16);
            floor.rectTransform.anchorMin=floor.rectTransform.anchorMax=new Vector2(.5f,1);
            floor.rectTransform.anchoredPosition=new Vector2(-mapWidth/2+37,y);
            floor.color=layer.Key==current?MenuVisualTheme.MainAccent:MenuVisualTheme.Silver;
            for(int col=0;col<row.Length;col++){
                float x=row.Length==1?0:span*((float)col/(row.Length-1)-.5f);
                positions[row[col].id]=new Vector2(x+16,y);
                widths[row[col].id]=Mathf.Min(165,(mapWidth-110)/row.Length);
            }
        }
        for(int i=0;i<nodes.Length;i++)foreach(int target in nodes[i].neighbors??Array.Empty<int>()){
            if(target<0 || target>=nodes.Length)continue;
            var a=nodes[i];var b=nodes[target];
            bool activePath=a.completed && (b.available||b.completed);
            Vector2 delta=positions[target]-positions[i];
            var edge=ReplayWidgets.Panel(content,"Path",0,0,delta.magnitude,activePath?4:2,
                activePath?MenuVisualTheme.MainAccent:a.available?Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.MainAccent,.73f):Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.Silver,.57f));
            edge.GetComponent<Image>().raycastTarget=false;
            edge.anchorMin=edge.anchorMax=new Vector2(.5f,1);
            edge.anchoredPosition=(positions[target]+positions[i])*.5f;
            edge.localRotation=Quaternion.Euler(0,0,Mathf.Atan2(delta.y,delta.x)*Mathf.Rad2Deg);
        }
        routeTools=ReplayWidgets.Panel(panel,"RouteActions",458,-32,380,mapHeight,MenuVisualTheme.Recess);
        MenuVisualTheme.DialogRim(routeTools,"DestinationFrame",0,2,MenuVisualTheme.Etching);
        ReplayWidgets.Label(routeTools,page.body,-499,313,1210,46,22).color=MenuVisualTheme.ArchivePaper;
        var destinationType=ReplayWidgets.Label(routeTools,"",0,233,328,30,18);
        destinationType.color=MenuVisualTheme.MainAccent;
        var destination=ReplayWidgets.Label(routeTools,"",0,187,328,54,29);
        MenuTypography.Use(destination,MenuTypography.Face.Heading);
        destination.resizeTextForBestFit=true;destination.resizeTextMinSize=18;destination.resizeTextMaxSize=29;
        var illustration=ReplayWidgets.Rect(routeTools,"Plane",0,55,282,168).gameObject.AddComponent<Image>();
        illustration.preserveAspect=true;illustration.raycastTarget=false;
        var notes=ReplayWidgets.Label(routeTools,"",0,-65,328,75,20);
        var landmark=ReplayWidgets.Panel(routeTools,"Landmark",0,76,340,348,MenuVisualTheme.Raised);
        var column=ReplayWidgets.Rect(landmark,"Content",0,0,340,348).gameObject.AddComponent<VerticalLayoutGroup>();
        column.childControlWidth=column.childControlHeight=true;
        column.childForceExpandHeight=false;
        var vista=ReplayWidgets.Rect(column.transform,"Vista",0,0,340,180);
        vista.gameObject.AddComponent<LayoutElement>().flexibleHeight=1;
        vista.gameObject.AddComponent<RectMask2D>();
        MenuVisualTheme.StyleArchiveLintel(vista,348,.9f);
        var landscape=ReplayWidgets.Rect(vista,"Landscape",0,0,340,180).gameObject.AddComponent<RawImage>();
        landscape.raycastTarget=false;
        var fit=landscape.gameObject.AddComponent<AspectRatioFitter>();
        fit.aspectMode=AspectRatioFitter.AspectMode.EnvelopeParent;
        ReplayWidgets.Panel(column.transform,"Rule",0,0,340,2,MenuVisualTheme.MainAccent)
            .gameObject.AddComponent<LayoutElement>().preferredHeight=2;
        var caption=ReplayWidgets.Panel(column.transform,"Caption",0,0,340,150,MenuVisualTheme.Recess);
        var copy=caption.gameObject.AddComponent<VerticalLayoutGroup>();
        copy.padding=new RectOffset(20,20,12,16);
        copy.spacing=5;
        copy.childControlWidth=copy.childControlHeight=true;
        copy.childForceExpandHeight=false;
        var headingRow=ReplayWidgets.Rect(caption,"Heading",0,0,300,42).gameObject.AddComponent<HorizontalLayoutGroup>();
        headingRow.childControlWidth=headingRow.childControlHeight=true;
        headingRow.childForceExpandWidth=headingRow.childForceExpandHeight=false;
        headingRow.childAlignment=TextAnchor.MiddleLeft;
        var locationTitle=ReplayWidgets.Label(headingRow.transform,"",0,0,180,42,30);
        locationTitle.gameObject.AddComponent<LayoutElement>().flexibleWidth=1;
        MenuTypography.Use(locationTitle,MenuTypography.Face.Heading);
        var floorLabel=ReplayWidgets.Label(headingRow.transform,"",0,0,88,38,20,TextAnchor.MiddleRight);
        floorLabel.color=MenuVisualTheme.MainAccent;
        var locationNote=ReplayWidgets.Label(caption,"",0,0,300,80,24,TextAnchor.UpperLeft);
        locationNote.GetComponent<PreferenceText>().KeepVerticalBounds=true;
        MenuVisualTheme.DialogRim(landmark,"LandmarkRim",0,2,MenuVisualTheme.Etching);
        landmark.gameObject.SetActive(false);
        RogueMapNode inspected=null;
        var inspect=ReplayWidgets.Button(routeTools,"查看守卫",0,-90,318,()=>OpenGuardian(inspected));
        MenuVisualTheme.StyleDeckTool(inspect,false);
        inspect.gameObject.SetActive(false);
        ReplayWidgets.Panel(routeTools,"Divider",0,-123,328,2,MenuVisualTheme.Etching);
        void Preview(RogueMapNode node){
            inspected=node;
            bool known=!string.IsNullOrEmpty(node.guardian?.cardName);
            var (scene, description)=node.kind switch {
                "EVENT"=>("Crossroads Village","进入后揭晓事件，可接受或离开。"),
                "CHEST"=>("Treasure Vault","打开宝箱，查看可选的战利品。"),
                "BAZAAR"=>("Bazaar of Baghdad","查看摊位上的牌，花费金币加入牌组。"),
                "SANCTUM"=>("Secluded Steppe","选择恢复生命或获得移除点数。"),
                _=>((string)null,null)
            };
            landmark.gameObject.SetActive(scene!=null);
            destinationType.gameObject.SetActive(scene==null);
            destination.gameObject.SetActive(scene==null);
            notes.gameObject.SetActive(scene==null);
            inspect.gameObject.SetActive(known);
            if(scene!=null){
                locationTitle.text=node.title;
                floorLabel.text=$"第 {node.row+1} 层";
                locationNote.text=description;
                bool hasLandscape=CardImageLibrary.TryLoadFullCard(ExpeditionFlow.Definition(scene),out var art);
                landscape.gameObject.SetActive(hasLandscape);
                if(hasLandscape){
                    var r=art.rect;
                    fit.aspectRatio=r.width*.86f/(r.height*.45f);
                    landscape.texture=art.texture;
                    landscape.uvRect=new Rect((r.x+r.width*.07f)/art.texture.width,(r.y+r.height*.43f)/art.texture.height,
                        r.width*.86f/art.texture.width,r.height*.45f/art.texture.height);
                }
                illustration.gameObject.SetActive(false);
                return;
            }
            inspect.GetComponentInChildren<Text>().text=node.kind=="BOSS"?"查看首领":"查看守卫";
            string type=node.kind switch{"NORMAL"=>"时空战斗","ELITE"=>"精英战斗","BOSS"=>"首领战斗",_=>"目的地"};
            destinationType.text=$"第 {node.row+1} 层　·　{type}";
            destination.text=node.title;
            Sprite sprite=null;
            if(!string.IsNullOrEmpty(node.planeArt))CardImageLibrary.TryLoadPlanarArt(node.planeArt,out sprite);
            illustration.gameObject.SetActive(sprite!=null);
            bool rotate=sprite!=null && sprite.rect.height>sprite.rect.width;
            illustration.sprite=sprite;
            illustration.rectTransform.sizeDelta=rotate?new Vector2(168,282):new Vector2(282,168);
            illustration.rectTransform.localRotation=Quaternion.Euler(0,0,rotate?-90:0);
            string guardian=page.rows[node.choice].detail;
            notes.text=!string.IsNullOrWhiteSpace(guardian)?"时空守卫　"+guardian:"进入后揭晓此地点。";
            notes.rectTransform.anchoredPosition=new Vector2(0,sprite!=null?(known?-46:-65):111);
            notes.rectTransform.sizeDelta=new Vector2(328,known?32:75);
            notes.resizeTextForBestFit=known;notes.resizeTextMinSize=14;notes.resizeTextMaxSize=20;
        }
        var initial=nodes.FirstOrDefault(n=>n.available);
        if(initial!=null)Preview(initial);
        int firstTool=nodes.Where(n=>n.available).Select(n=>n.choice+1).DefaultIfEmpty(0).Max();
        for(int i=firstTool;i<page.rows.Length;i++){
            var command=page.rows[i];int index=i;
            int slot=i-firstTool;
            var button=ReplayWidgets.Button(routeTools,command.title,slot%2==0?-88:88,-165-(slot/2)*64,164,()=>{
                if(waitingForPage)return;
                selected.Clear();selected.Add(index);Submit(false);
            });
            MenuVisualTheme.StyleDeckTool(button,false);
            var actionLabel=button.GetComponentInChildren<Text>();
            actionLabel.horizontalOverflow=HorizontalWrapMode.Wrap;
            actionLabel.resizeTextMaxSize=20;
            if(command.disabled){
                button.GetComponent<Image>().color=MenuVisualTheme.Etching;
                var tint=button.colors;
                tint.disabledColor=MenuVisualTheme.Recess;
                button.colors=tint;
            }
            SetActionAvailable(button,!command.disabled);
        }
        var markers=new Dictionary<int,Image>();
        for(int i=0;i<nodes.Length;i++){
            var n=nodes[i];float w=widths[i];
            var tile=ReplayWidgets.Panel(content,"Location",0,0,w,65,Color.clear);
            tile.anchorMin=tile.anchorMax=new Vector2(.5f,1);tile.anchoredPosition=positions[i];
            var accent=n.available?MenuVisualTheme.MainAccent:n.completed?MenuVisualTheme.SideAccent:MenuVisualTheme.Etching;
            bool hidden=n.kind=="hidden" || n.title=="未知地点";
            float plaqueWidth=hidden?40:w-4;
            var plate=ReplayWidgets.Panel(tile,"NodeFace",0,0,plaqueWidth,hidden?40:56,n.available?MenuVisualTheme.Raised:MenuVisualTheme.Recess);
            MenuVisualTheme.DialogRim(plate,"NodeFrame",0,n.available?3:1.5f,accent);
            var label=ReplayWidgets.Label(plate,hidden?"？":n.title,0,0,plaqueWidth-12,45,19,TextAnchor.MiddleCenter);
            label.resizeTextForBestFit=true;label.resizeTextMinSize=13;label.resizeTextMaxSize=19;
            label.color=n.available||n.completed?MenuVisualTheme.ArchivePaper:MenuVisualTheme.Silver;
            if(n.completed){
                var seal=ReplayWidgets.Panel(tile,"Visited",-plaqueWidth/2+12,24,28,21,MenuVisualTheme.Recess);
                ReplayWidgets.Label(seal,"✓",0,0,24,20,15,TextAnchor.MiddleCenter).color=accent;
            }
            if(!n.available){
                if(!string.IsNullOrEmpty(n.guardian?.cardName)){
                    var view=tile.gameObject.AddComponent<Button>();view.targetGraphic=tile.GetComponent<Image>();
                    view.onClick.AddListener(()=>OpenGuardian(n));
                }
                continue;
            }
            var mark=plate.GetComponent<Image>();markers[n.choice]=mark;
            var button=tile.gameObject.AddComponent<Button>();button.targetGraphic=tile.GetComponent<Image>();
            button.onClick.AddListener(()=>{
                if(waitingForPage)return;
                selected.Clear();selected.Add(n.choice);
                foreach(var entry in markers)entry.Value.color=entry.Key==n.choice?MenuVisualTheme.Primary:MenuVisualTheme.Raised;
                Preview(n);
                DrawRows();
            });
        }
        Canvas.ForceUpdateCanvases();
        route.verticalNormalizedPosition=Mathf.Clamp01(((current-bottom)*step-126)/Mathf.Max(1,height-mapHeight));
    }

    private void OpenGuardian(RogueMapNode node)
    {
        var guardian=node?.guardian;
        if(guide!=null || string.IsNullOrEmpty(guardian?.cardName))return;
        guide=ReplayWidgets.Panel(canvas.transform,"GuardianDetails",0,0,0,0,MenuVisualTheme.DialogShade);
        guide.anchorMin=Vector2.zero;guide.anchorMax=Vector2.one;
        const float sheetWidth=1032,sheetHeight=572;
        var sheet=ReplayWidgets.Panel(guide,"Guardian",0,0,sheetWidth,sheetHeight,MenuVisualTheme.ArchivePanel);
        var viewport=((RectTransform)canvas.transform).rect;
        sheet.localScale=Vector3.one*Mathf.Min(1,(viewport.width-30)/sheetWidth,(viewport.height-30)/sheetHeight);
        MenuVisualTheme.StyleArchiveLintel(sheet,76,.65f);
        var title=ReplayWidgets.Label(sheet,guardian.title,-62,248,838,60,32);
        title.resizeTextForBestFit=true;title.resizeTextMinSize=21;title.resizeTextMaxSize=32;
        MenuTypography.Use(title,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(title);
        var close=ReplayWidgets.Button(sheet,"关闭",428,248,116,()=>{guide.gameObject.SetActive(false);Destroy(guide.gameObject);guide=null;});
        MenuVisualTheme.StyleDeckTool(close,false);
        var card=FindPreview(new RogueRow{cardName=guardian.cardName});
        bool hasArt=CardImageLibrary.TryLoadFullCard(card,out var sprite) || CardImageLibrary.TryLoadExpeditionPortrait(guardian.cardName,false,out sprite);
        if(hasArt){
            var art=ReplayWidgets.Rect(sheet,"CommanderCard",-331,-39,287,400).gameObject.AddComponent<Image>();
            art.sprite=sprite;art.preserveAspect=true;art.raycastTarget=false;
        }
        float x=hasArt?160:0,width=hasArt?628:940;
        var location=ReplayWidgets.Label(sheet,node.title,x-77,145,width-154,62,23);
        MenuTypography.Use(location,MenuTypography.Face.Heading);
        location.resizeTextForBestFit=true;location.resizeTextMinSize=17;location.resizeTextMaxSize=23;
        var life=ReplayWidgets.Label(sheet,"基础生命  "+guardian.life,x+width/2-76,145,152,54,20,TextAnchor.MiddleRight);
        life.color=MenuVisualTheme.MainAccent;
        ReplayWidgets.Panel(sheet,"MetadataRule",x,103,width,2,MenuVisualTheme.Etching);
        DrawReadingArea(sheet,"GuardianRules",x,-83,width,328,
            string.IsNullOrWhiteSpace(guardian.detail)?"暂无规则文字。":guardian.detail,false);
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
    }

    private void DrawDecisionSheet()
    {
        bool setup=page.layout=="expeditionSetup";
        bool restart=page.layout=="expeditionRestart";
        var rows=page.rows;
        float width=setup?1080:596, height=setup?580:244;
        decisionSheet=ReplayWidgets.Panel(panel.parent,"CampaignDecision",0,0,width,height,MenuVisualTheme.ArchivePanel);
        var sheet=decisionSheet;
        var group=sheet.gameObject.AddComponent<CanvasGroup>();
        MenuVisualTheme.StyleArchiveLintel(sheet,68,.55f);
        var title=ReplayWidgets.Label(sheet,page.title,0,height/2-34,width-64,54,30);
        MenuTypography.Use(title,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(title);
        if(setup){
            var start=rows[0];
            bool hasArt=CardImageLibrary.TryLoadExpeditionPortrait(start.cardName,false,out var face)
                || CardImageLibrary.TryLoadFullCard(FindPreview(start),out face);
            if(hasArt){
                var card=ReplayWidgets.Rect(sheet,"CommanderArt",-385,50,242,324).gameObject.AddComponent<Image>();
                card.sprite=face;card.preserveAspect=true;card.raycastTarget=false;
            }
            float x=hasArt?138:0, column=hasArt?730:width-68;
            ReplayWidgets.Label(sheet,"卡组主题",x,186,column,36,23).color=MenuVisualTheme.MainAccent;
            DrawReadingArea(sheet,"Strategy",x,110,column,110,page.body,false);
            ReplayWidgets.Panel(sheet,"ThemeDivider",x,39,column,1,MenuVisualTheme.Etching);
            ReplayWidgets.Label(sheet,"构筑方向",x,8,column,36,23).color=MenuVisualTheme.MainAccent;
            DrawReadingArea(sheet,"Themes",x,-62,column,92,start.detail,false);
        }else{
            var body=ReplayWidgets.Label(sheet,page.body,0,1,width-72,76,21);
            body.alignment=TextAnchor.MiddleLeft;
        }
        float y=-height/2+43;
        ReplayWidgets.Panel(sheet,"FooterDivider",0,y+39,width-54,1,MenuVisualTheme.Etching);
        void AddAction(int index,float x,float buttonWidth,bool primary,float? atY=null){
            var row=rows[index];
            var button=ReplayWidgets.Button(sheet,row.title,x,atY??y,buttonWidth,()=>{
                if(waitingForPage || !group.interactable)return;
                if(restart && index==0){Close();return;}
                selected.Clear();selected.Add(index);
                Submit(false);
                group.interactable=!waitingForPage;
            },primary);
            MenuVisualTheme.StyleDeckTool(button,primary);
            SetActionAvailable(button,!row.disabled);
        }
        if(setup){
            float left=-width/2+34, settingsY=y+86;
            var difficulty=rows[2];
            if(difficulty.disabled){
                ReplayWidgets.Label(sheet,difficulty.title,left+85,settingsY,170,46,24).color=MenuVisualTheme.MainAccent;
            }else{
                AddAction(2,left+85,170,false,settingsY);
            }
            ReplayWidgets.Label(sheet,difficulty.detail,left+448,settingsY,520,48,20).color=MenuVisualTheme.Silver;
            if(rows.Length==5)AddAction(3,width/2-120,176,false,settingsY);
            AddAction(1,left+107,214,false);
            AddAction(0,width/2-299,218,true);
            AddAction(rows.Length-1,width/2-104,140,false);
        }else{
            AddAction(0,-100,180,false);
            AddAction(1,100,180,true);
        }
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
    }

    private void Submit(bool redraw,bool skip=false)
    {
        if(waitingForPage || page==null || expedition==null)return;
        try{
            expedition.Answer(page.seq,skip || (Market && redraw)?Array.Empty<int>():selected.ToArray(),redraw);
            if(expedition.Battle is { } battle){
                battleId=battle.id;
                config.firstPlayerSeat=1+(battle.seed&1);
                session=new OnlineMatchSession(battle,null,new[]{new DeckDefinition(),new DeckDefinition()},battle.seed,
                    config,"expedition",1,2,true);
                waitingForPage=true;
                Show(null);
                waitingForPage=true;
                description.text="正在准备远征对局…";
            }else if(expedition.Page!=page)Show(expedition.Page);
        }catch(Exception error){Error(error.Message);}
    }

    private void Error(string message)
    {
        failed=true;Show(null);
        canvas.gameObject.SetActive(true);
        Fit(description,message,135);
        back.gameObject.SetActive(true);
    }

    private void Close()
    {
        if(!inBattle)session?.Dispose();
        session=null;
        expeditionStore?.Dispose();expeditionStore=null;
        Destroy(gameObject);
    }

    private void OnDestroy()
    {
        if(OnlineMatchService.Instance is { } service)service.MatchEnded-=OnBattleEnded;
        if(!inBattle)session?.Dispose();
        expeditionStore?.Dispose();
        if(active==this)active=null;
    }
}
