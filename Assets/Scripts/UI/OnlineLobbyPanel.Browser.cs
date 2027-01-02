using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class OnlineLobbyPanel
{
    private CanvasGroup browserPageGroup;
    private RectTransform roomList;
    private Text browserStatus, browserCount, browserEmpty;
    private Button refreshRoomsButton, createRoomButton;
    private Text roomSetupHeading;
    private string freeStartingLife = "20";
    private Dropdown roomBracketDropdown;
    private Text roomBracketLabel;
    private Dropdown roomVariantDropdown;
    private Text roomVariantLabel;
    private Dropdown roomBanlistDropdown;
    private Text roomBanlistLabel;
    private bool variantFormLayout;
    private Dropdown roomEventDropdown, teamDropdown, roomSeatCount;
    private Text roomSeatCountLabel;
    private Toggle planarToggle;
    private Text planarState;
    private Text teamLabel, planarLabel;
    private Button setupGiantRules, setupEventRules;
    private Button publicDeckButton, browsePlanes;
    private SaTableSetup publicDecks;
    private static string GiantMode => DeckCompanion.Text("双头巨人","Two-Headed Giant","双頭巨人戦");
    private static string PlanarMode => DeckCompanion.Text("时空竞逐","Planechase","プレインチェイス");
    private static string TableSuffix(bool teams, bool planes, int boss, bool vanguard) =>
        (teams?" · "+GiantMode:"")+(planes?" · "+PlanarMode:"")+
        (boss > 0 ? " · "+DeckCompanion.Text("魔王","Archenemy","魔王")+" #"+boss : "")+
        (vanguard ? " · "+DeckCompanion.Text("先锋","Vanguard","ヴァンガード") : "");
    private Text roomEventLabel;
    private bool? fourSeatFormLayout;
    private bool sealedFormLayout;
    private SealedPackPicker sealedPacks;
    private string[] RoomFamilies => CommanderFormatMenu.RoomFamilies;
    private string SetupFamily => RoomFamilies[Mathf.Clamp(cardFormatDropdown.value,0,RoomFamilies.Length-1)];
    private DraftSetup draftSetup;
    private Dropdown limitedMode;
    private Text limitedModeLabel;
    private string SetupVariant => CommanderFormatMenu.Variants[roomVariantDropdown.value];
    private bool SetupNoBanlist => SetupFamily == "commander" && roomBanlistDropdown.value == 1;
    private string SetupCardFormat => SetupFamily == "commander" ? CommanderFormatMenu.Format(SetupFamily, SetupVariant) :
        SetupFamily == "limited" ? (limitedMode.value > 0 ? draftSetup.Format : SealedPool.FormatId) : SetupFamily;
    internal static readonly string[] EventKeys = { "", OnlineRoomConfig.Arkenstone, OnlineRoomConfig.Loki, OnlineRoomConfig.Nauctis, OnlineRoomConfig.Dragonstorm, OnlineRoomConfig.Pizza, OnlineRoomConfig.MiddleEarth, OnlineRoomConfig.Frontier, OnlineRoomConfig.Heroes, OnlineRoomConfig.Ixalan };
    internal static string EventName(string key) => key switch {
        OnlineRoomConfig.Arkenstone => DeckCompanion.Text("霍比特人 · 山中之心","The Hobbit · Heart of the Mountain","ホビット · 山の心"),
        OnlineRoomConfig.Dragonstorm => DeckCompanion.Text("鞑契龙暴 · 五氏族","Tarkir · Dragonstorm","タルキール · 龍嵐"),
        OnlineRoomConfig.Pizza => DeckCompanion.Text("忍者神龟 · 神秘披萨","TMNT · Mystery Pizza","忍者タートルズ · 謎のピザ"),
        OnlineRoomConfig.MiddleEarth => DeckCompanion.Text("魔戒 · 力量之戒","Middle-earth · Rings of Power","中つ国 · 力の指輪"),
        OnlineRoomConfig.Frontier => DeckCompanion.Text("光雷驿镖客 · 地点悬赏","Thunder Junction · Bounties","サンダー・ジャンクション · 賞金"),
        OnlineRoomConfig.Heroes => DeckCompanion.Text("最终幻想 · 英雄任务","FINAL FANTASY · Hero Quests","FINAL FANTASY · 英雄クエスト"),
        OnlineRoomConfig.Ixalan => DeckCompanion.Text("依夏兰迷窟 · 内阳奇密理","The Lost Caverns of Ixalan · Inner Sun","イクサラン · 内なる太陽"),
        OnlineRoomConfig.Nauctis => DeckCompanion.Text("纳克提斯 · 雄伟大洋（节选）","Nauctis · Grand Marine (excerpt)","ノークティス · 雄大なる海（抜粋）"),
        OnlineRoomConfig.Loki => DeckCompanion.Text("漫威 · 诡计之神","Marvel · God of Mischief","マーベル · いたずらの神"),
        _ => DeckCompanion.Text("普通对局","Regular game","通常対戦")
    };
    private GameObject createChoices;
    private bool creatingRoom, serverRoom, browsing;
    private int browserGeneration;
    private readonly List<OnlineRoomListing> browserRooms=new List<OnlineRoomListing>();
    private Font browserFont;

    private void BuildRoomBrowser(Font font)
    {
        browserFont=GamePreferences.Font??font;
        var content=contentGroup.transform;
        var page=new GameObject("RoomBrowserPage",typeof(RectTransform),typeof(CanvasGroup));page.transform.SetParent(content,false);Stretch(page.GetComponent<RectTransform>());browserPageGroup=page.GetComponent<CanvasGroup>();
        var list=AddPanel(page.transform,"RoomBrowserCard",new Vector2(-200,-28),new Vector2(1160,760),PanelColor);
        AddText(list.transform,"Heading","可加入的房间",new Vector2(-270,326),new Vector2(520,44),28,browserFont,TextAnchor.MiddleLeft,TextColor);
        browserCount=AddText(list.transform,"Count","局域网与服务器",new Vector2(-270,283),new Vector2(520,28),16,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        refreshRoomsButton=AddButton(list.transform,"RefreshRooms","刷新",new Vector2(463,321),new Vector2(150,46),browserFont,AccentColor);refreshRoomsButton.onClick.AddListener(RefreshBrowser);
        var viewport=AddPanel(list.transform,"RoomListViewport",new Vector2(0,-20),new Vector2(1080,540),FieldColor);viewport.gameObject.AddComponent<RectMask2D>();
        var scroll=viewport.gameObject.AddComponent<ScrollRect>();scroll.horizontal=false;scroll.vertical=true;scroll.scrollSensitivity=38;scroll.viewport=viewport.rectTransform;
        roomList=new GameObject("Rooms",typeof(RectTransform)).GetComponent<RectTransform>();roomList.SetParent(viewport.transform,false);roomList.anchorMin=roomList.anchorMax=roomList.pivot=new Vector2(.5f,1);roomList.sizeDelta=new Vector2(1080,540);scroll.content=roomList;
        browserEmpty=AddText(viewport.transform,"Empty","暂无房间",Vector2.zero,new Vector2(700,60),24,browserFont,TextAnchor.MiddleCenter,MutedTextColor);
        browserEmpty.raycastTarget=false;
        browserStatus=AddText(list.transform,"BrowserStatus","点击刷新，查找可用房间。",new Vector2(0,-331),new Vector2(1080,52),16,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        var identity=AddPanel(page.transform,"BrowserIdentity",new Vector2(600,-28),new Vector2(360,760),PanelColor);
        AddText(identity.transform,"Heading","你的联机身份",new Vector2(0,326),new Vector2(304,40),24,browserFont,TextAnchor.MiddleLeft,TextColor);
        AddText(identity.transform,"NameLabel","游戏内名称",new Vector2(0,265),new Vector2(304,28),16,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        MoveBrowserField(nameInput,identity.transform,new Vector2(0,221),new Vector2(304,48));nameInput.characterLimit=OnlineMessageGuard.MaxDisplayNameCharacters;nameInput.onEndEdit.AddListener(_=>SaveBrowserIdentity());
        AddText(identity.transform,"ServerLabel","服务器 IP / 地址（可选）",new Vector2(0,141),new Vector2(304,28),16,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        MoveBrowserField(addressInput,identity.transform,new Vector2(0,98),new Vector2(304,48));
        AddText(identity.transform,"PortLabel","端口",new Vector2(-82,36),new Vector2(140,28),16,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        MoveBrowserField(portInput,identity.transform,new Vector2(70,36),new Vector2(164,46));
        AddText(identity.transform,"Help","刷新会查找局域网房间。\n填写服务器地址后，也会查询该服务器。",new Vector2(0,-43),new Vector2(304,86),17,browserFont,TextAnchor.UpperLeft,MutedTextColor);
        createRoomButton=AddButton(identity.transform,"CreateRoom","建立房间 ▾",new Vector2(0,-143),new Vector2(304,52),browserFont,AccentColor);
        createChoices=AddPanel(identity.transform,"CreateChoices",new Vector2(0,-207),new Vector2(304,62),FieldColor).gameObject;
        AddButton(createChoices.transform,"Lan","局域网",new Vector2(-74,0),new Vector2(140,46),browserFont,PanelColor).onClick.AddListener(()=>BeginRoomCreation(false));
        AddButton(createChoices.transform,"Server","服务器",new Vector2(74,0),new Vector2(140,46),browserFont,PanelColor).onClick.AddListener(()=>BeginRoomCreation(true));
        createChoices.SetActive(false);createRoomButton.onClick.AddListener(()=>createChoices.SetActive(!createChoices.activeSelf));

        connectionPageGroup.transform.Find("ConnectionCard").gameObject.SetActive(false);
        BuildCreationForm((RectTransform)connectionPageGroup.transform.Find("MatchSetupCard"));
        BindBrowserText(page.transform);
        DrawBrowserRooms();
    }

    private void BuildCreationForm(RectTransform setup)
    {
        setup.Find("Kicker").gameObject.SetActive(false);
        roomSetupHeading=setup.Find("Heading").GetComponent<Text>();
        AddText(setup,"RoomNameLabel","房间名称",Vector2.zero,new Vector2(580,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        MoveBrowserField(roomInput,setup,Vector2.zero,new Vector2(580,50));
        roomBracketLabel=AddText(setup,"CommanderBracketLabel",string.Empty,Vector2.zero,new Vector2(278,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        roomBracketLabel.GetComponent<PreferenceText>().Literal=true;
        roomBracketDropdown=AddDropdown(setup,"CommanderBracketDropdown",Vector2.zero,new Vector2(278,50),browserFont,DeckCommander.BracketOptions());
        limitedModeLabel=AddText(setup,"LimitedModeLabel","限制玩法",Vector2.zero,new Vector2(278,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        limitedMode=AddDropdown(setup,"LimitedMode",Vector2.zero,new Vector2(278,50),browserFont,CommanderFormatMenu.LimitedModes.ToList());
        limitedMode.onValueChanged.AddListener(_=>OnSetupFormatChanged());
        limitedModeLabel.gameObject.SetActive(false);
        limitedMode.gameObject.SetActive(false);
        roomVariantLabel=AddText(setup,"CommanderVariantLabel","指挥官规则",Vector2.zero,new Vector2(182,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        roomVariantDropdown=AddDropdown(setup,"CommanderVariantDropdown",Vector2.zero,new Vector2(182,50),browserFont,
            CommanderFormatMenu.Variants.Select(CommanderFormatMenu.VariantLabel).ToList());
        roomVariantDropdown.SetValueWithoutNotify(Array.IndexOf(CommanderFormatMenu.Variants,"commander"));
        roomVariantDropdown.onValueChanged.AddListener(_=>OnSetupFormatChanged());
        roomBanlistLabel=AddText(setup,"CommanderBanlistLabel","禁限牌表",Vector2.zero,new Vector2(150,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        roomBanlistDropdown=AddDropdown(setup,"CommanderBanlistDropdown",Vector2.zero,new Vector2(150,50),browserFont,
            CommanderFormatMenu.BanlistOptions.ToList());
        roomSeatCountLabel=AddText(setup,"CommanderSeatsLabel",DeckCompanion.Text("对战人数","Players","人数"),Vector2.zero,new Vector2(154,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        roomSeatCount=AddDropdown(setup,"CommanderSeats",Vector2.zero,new Vector2(154,50),browserFont,new List<string>{"3","4","5"});
        roomSeatCount.SetValueWithoutNotify(1);
        roomSeatCount.onValueChanged.AddListener(_=>RefreshFormatRules());
        roomEventLabel=AddText(setup,"CommanderEventLabel","特殊模式",Vector2.zero,new Vector2(580,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        roomEventDropdown=AddDropdown(setup,"CommanderEventDropdown",Vector2.zero,new Vector2(580,50),browserFont,EventKeys.Select(EventName).ToList());
        setupEventRules=AddButton(setup,"EventRules",CommanderPartyRulesDialog.EntryLabel,Vector2.zero,new Vector2(134,50),browserFont,FieldColor);
        setupEventRules.onClick.AddListener(() => CommanderPartyRulesDialog.Show(roomEventDropdown.transform,EventKeys[roomEventDropdown.value]));
        MenuVisualTheme.StyleDeckTool(setupEventRules);
        teamLabel=AddText(setup,"TeamsLabel","对战编组",Vector2.zero,new Vector2(278,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        setupGiantRules = AddButton(teamLabel.transform,"GiantRules",GiantRulesDialog.EntryLabel,
            new Vector2(435,0),new Vector2(134,44),browserFont,FieldColor);
        setupGiantRules.onClick.AddListener(() => GiantRulesDialog.Show(teamLabel.transform, SetupCardFormat, !serverRoom && skipDeckCheckToggle.isOn));
        MenuVisualTheme.StyleDeckTool(setupGiantRules);
        PreferenceText.SetSize(setupGiantRules.GetComponentInChildren<Text>(),16);
        planarLabel=AddText(setup,"PlanechaseLabel","时空竞逐",Vector2.zero,new Vector2(278,26),18,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
        browsePlanes = AddButton(planarLabel.transform,"PlanarDeck",PlanarDeckBrowser.EntryLabel,
            new Vector2(435,0),new Vector2(134,44),browserFont,FieldColor);
        browsePlanes.onClick.AddListener(() => {
            if (publicDecks?.HasPlanes == true) EditPublicDecks();
            else PlanarDeckBrowser.Show(planarLabel.transform);
        });
        MenuVisualTheme.StyleDeckTool(browsePlanes);
        PreferenceText.SetSize(browsePlanes.GetComponentInChildren<Text>(),16);
        teamDropdown=AddDropdown(setup,"Teams",Vector2.zero,new Vector2(278,50),browserFont,new List<string>{"自由对战",GiantMode});
        var switchRow = AddPanel(setup,"PlanarRules",Vector2.zero,new Vector2(278,50),FieldColor);
        planarToggle = switchRow.gameObject.AddComponent<Toggle>();
        MenuVisualTheme.StyleArchiveControl(planarToggle);
        var track = MenuVisualTheme.Detail(switchRow.transform,"Track",FieldColor);
        Place(track.rectTransform,new Vector2(74,0),new Vector2(66,30));
        track.sprite = IntegratedUiUtility.SlicedRoundedRect(15); track.type = Image.Type.Sliced;
        var thumb = MenuVisualTheme.Detail(track.transform,"Thumb",MenuVisualTheme.ArchivePaper);
        Place(thumb.rectTransform,Vector2.zero,new Vector2(22,22));
        thumb.sprite = IntegratedUiUtility.SlicedRoundedRect(11); thumb.type = Image.Type.Sliced;
        planarState = AddText(switchRow.transform,"State","",new Vector2(-38,0),new Vector2(140,42),20,browserFont,TextAnchor.MiddleLeft,MenuVisualTheme.ArchivePaper);
        planarState.raycastTarget = false;
        planarToggle.onValueChanged.AddListener(_=>RefreshFormatRules());
        SetPlanarSwitch(false);
        teamDropdown.onValueChanged.AddListener(_=>OnSetupFormatChanged());
        roomEventDropdown.onValueChanged.AddListener(_=>RefreshFormatRules());
        Place(connectionStatusText.rectTransform,Vector2.zero,new Vector2(532,56));
        setup.Find("RulesHelp").gameObject.SetActive(false);
        setup.Find("Divider").gameObject.SetActive(false);

        var rules=AddPanel(setup.parent,"RulesCard",new Vector2(348,-28),new Vector2(864,760),PanelColor).transform;
        AddText(rules,"Heading","对局规则",new Vector2(0,323),new Vector2(780,56),30,browserFont,TextAnchor.MiddleLeft,TextColor);
        publicDeckButton=AddButton(rules,"PublicTableDecks",LocalTablePicker.Title,Vector2.zero,new Vector2(260,48),browserFont,FieldColor);
        PlaceFromTop((RectTransform)publicDeckButton.transform,260,22,260,48);
        MenuVisualTheme.StyleDeckTool(publicDeckButton);
        publicDeckButton.onClick.AddListener(EditPublicDecks);
        var toggles=new[]{customContentToggle,noShuffleToggle,anteToggle,skipDeckCheckToggle};
        for(int i=0;i<toggles.Length;i++)
        {
            var row=toggles[i].transform;
            row.SetParent(rules,false);
            PlaceFromTop((RectTransform)row,0,92+i*98,780,90);
            Place((RectTransform)row.Find("Label"),new Vector2(-39,20),new Vector2(550,32));
            Place((RectTransform)row.Find("Description"),new Vector2(22,-17),new Vector2(672,44));
            Place((RectTransform)row.Find("State"),new Vector2(285,20),new Vector2(154,32));
        }
        draftSetup = new DraftSetup(rules,rules.Find("Heading"),true);
        draftSetup.Changed+=OnSetupFormatChanged;
        draftSetup.SetVisible(false);
        sealedPacks = new SealedPackPicker(rules, Refresh);
        sealedPacks.Root.gameObject.SetActive(false);
        hostButton.transform.SetParent(rules,false);
        Place((RectTransform)hostButton.transform,new Vector2(203,-315),new Vector2(372,58));
        AddButton(rules,"BackToBrowser","返回房间列表",new Vector2(-203,-315),new Vector2(372,58),browserFont,PanelColor).onClick.AddListener(BrowserBack);
        LayoutCreationForm(false);
    }

    private void EditPublicDecks()
    {
        int seats = SetupCardFormat == "commander" ? 4 : 2;
        LocalTablePicker.Room((RectTransform)connectionPageGroup.transform,seats,publicDecks,selection => {
            publicDecks = selection;
            RefreshFormatRules();
        });
    }

    private void RefreshPublicDecks(string format, bool teamed, bool eventSelected)
    {
        bool visible = SaRoomTable.Supports(format) && !teamed && !eventSelected;
        publicDeckButton.gameObject.SetActive(visible);
        if (!visible || publicDecks != null && publicDecks.seats.Length != (format == "commander" ? 4 : 2))
            publicDecks = null;
        publicDeckButton.interactable = cardFormatDropdown.interactable;
        SetButtonLabel(publicDeckButton,LocalTablePicker.Title + (publicDecks == null ? "" : $" · {publicDecks.Count}"));
        bool customPlanes = publicDecks?.HasPlanes == true;
        SetButtonLabel(browsePlanes, customPlanes ? DeckCompanion.Text("编辑牌组","Edit deck","編集") : PlanarDeckBrowser.EntryLabel);
        planarToggle.interactable = cardFormatDropdown.interactable && !customPlanes;
        RefreshPlanarSwitch();
    }

    private void SetPlanarSwitch(bool enabled)
    {
        planarToggle.SetIsOnWithoutNotify(enabled);
        RefreshPlanarSwitch();
    }

    private void RefreshPlanarSwitch()
    {
        bool enabled = planarToggle.isOn || publicDecks?.HasPlanes == true;
        planarState.text = enabled ? DeckCompanion.Text("开启","On","オン") : DeckCompanion.Text("关闭","Off","オフ");
        var track = planarToggle.transform.Find("Track").GetComponent<Image>();
        track.color = enabled
            ? Color.Lerp(MenuVisualTheme.Recess, MenuVisualTheme.MainAccent, .65f)
            : Color.Lerp(MenuVisualTheme.Recess, MenuVisualTheme.Stone, .45f);
        var thumb = track.transform.Find("Thumb").GetComponent<Image>();
        thumb.rectTransform.anchoredPosition = new Vector2(enabled ? 18 : -18,0);
    }

    private void LayoutCreationForm(bool fourSeats, bool isSealed = false, bool variant = false)
    {
        if(fourSeatFormLayout==fourSeats && sealedFormLayout==isSealed && variantFormLayout==variant)return;
        variantFormLayout=variant;
        sealedFormLayout=isSealed;
        fourSeatFormLayout=fourSeats;
        var setup=(RectTransform)roomSetupHeading.transform.parent;
        var rules=(RectTransform)hostButton.transform.parent;
        const float firstRow=94, rowHeight=96, labelHeight=26, fieldHeight=50, labelGap=4;
        float modesTop = firstRow + (fourSeats ? 4 : 3) * rowHeight;
        float noticeTop = modesTop + (isSealed ? 52 : 132);
        float height=noticeTop+70+24;
        Place(setup,new Vector2(-448,352-height/2),new Vector2(664,height));
        Place(rules,new Vector2(348,352-height/2),new Vector2(864,height));
        PlaceFromTop(roomSetupHeading.rectTransform,0,20,580,52);
        PlaceFromTop((RectTransform)rules.Find("Heading"),0,20,780,52);
        void Field(Transform label,Transform control,int index,float x,float width)
        {
            float top=firstRow+index*rowHeight;
            PlaceFromTop((RectTransform)label,x,top,width,labelHeight);
            PlaceFromTop((RectTransform)control,x,top+labelHeight+labelGap,width,fieldHeight);
        }
        Field(setup.Find("RoomNameLabel"),roomInput.transform,0,0,580);
        Field(setup.Find("SetsLabel"),cardFormatDropdown.transform,1,isSealed?-151:fourSeats?-224:variant?-200:0,isSealed?278:fourSeats?132:variant?180:580);
        Field(limitedModeLabel.transform,limitedMode.transform,1,151,278);
        Field(roomVariantLabel.transform,roomVariantDropdown.transform,1,fourSeats?-86:-3,fourSeats?126:182);
        Field(roomBanlistLabel.transform,roomBanlistDropdown.transform,1,fourSeats?55:198,fourSeats?138:184);
        Field(roomBracketLabel.transform,roomBracketDropdown.transform,1,212,156);
        Field(setup.Find("LifeLabel"),lifeInput.transform,2,-151,278);
        Field(setup.Find("FormatLabel"),formatDropdown.transform,2,151,278);
        Field(roomSeatCountLabel.transform,roomSeatCount.transform,3,213,154);
        Field(roomEventLabel.transform,roomEventDropdown.transform,3,-86,408);
        PlaceFromTop(setupEventRules.GetComponent<RectTransform>(),223,firstRow+3*rowHeight+labelHeight+labelGap,134,fieldHeight);
        void ModeRow(Text label, RectTransform control, float top)
        {
            PlaceFromTop(label.rectTransform,-209,top,162,50);
            PlaceFromTop(control,14,top,252,50);
        }
        ModeRow(teamLabel,teamDropdown.GetComponent<RectTransform>(),modesTop);
        ModeRow(planarLabel,planarToggle.GetComponent<RectTransform>(),modesTop+64);
        PlaceFromTop((RectTransform)connectionStatusText.transform.parent,0,noticeTop,580,70);
        PlaceFromTop(sealedPacks.Root,0,86,756,282);
        PlaceFromTop(draftSetup.Root,0,86,756,370);
        PlaceFromTop((RectTransform)hostButton.transform,203,height-76,372,52);
        PlaceFromTop((RectTransform)rules.Find("BackToBrowser"),-203,height-76,372,52);
    }
    private static void MoveBrowserField(InputField field,Transform parent,Vector2 position,Vector2 size)
    {
        field.transform.SetParent(parent,false);Place(field.GetComponent<RectTransform>(),position,size);
        foreach(var text in field.GetComponentsInChildren<Text>(true))Place(text.rectTransform,Vector2.zero,size-new Vector2(26,8));
    }
    private void SaveBrowserIdentity()
    {
        if(!ValidatePlayerName())return;
        var profile=OnlineClientProfileStore.Load(profileInput.text);
        OnlineClientProfileStore.SaveConnection(profileInput.text,addressInput.text,ushort.TryParse(portInput.text,out var port)&&port>0?port:profile.port,nameInput.text,profile.roomId);
    }
    private bool BrowserPort(out ushort port)
    {
        if(ushort.TryParse(portInput.text,out port)&&port>0)return true;
        browserStatus.text="请输入 1–65535 之间的端口。";return false;
    }
    private async void RefreshBrowser()
    {
        if(browsing||creatingRoom||OnlineMatchService.Instance?.IsOnline==true)return;
        int generation=++browserGeneration;browsing=true;refreshRoomsButton.interactable=false;createRoomButton.interactable=false;
        browserRooms.Clear();DrawBrowserRooms();browserStatus.text=string.Empty;
        string address=addressInput.text.Trim();int port=ushort.TryParse(portInput.text,out var parsed)?parsed:0;
        var errors=new List<string>();
        async Task Fetch(string host,int number,string source) {
            try {
                var directory=await OnlineRoomDiscovery.Query(host,number);
                if(this==null||generation!=browserGeneration||!gameObject.activeInHierarchy)return;
                foreach(var room in directory.rooms){
                    room.address=host;room.port=number;room.source=room.lanHosted?"局域网":"服务器";room.serverId=directory.instanceId;
                    var existing=browserRooms.FirstOrDefault(r=>r.roomId==room.roomId&&(!string.IsNullOrEmpty(room.serverId)?r.serverId==room.serverId:r.address==host&&r.port==number));
                    if(existing==null)browserRooms.Add(room);
                    
                }
            }catch(Exception){if(source=="服务器")errors.Add("服务器无法连接，请检查地址、端口及服务器状态。");}
        }
        async Task Lan() {
            try {var peers=await OnlineRoomDiscovery.ScanLan();await Task.WhenAll(peers.Select(p=>Fetch(p.Address.ToString(),p.Port,"局域网")));}
            catch(Exception){errors.Add("局域网搜索失败，请检查网络连接。");}
        }
        var tasks=new List<Task>{Lan()};
        if(address.Length>0){if(port>0)tasks.Add(Fetch(address,port,"服务器"));else errors.Add("服务器端口无效。");}
        await Task.WhenAll(tasks);
        if(this==null||generation!=browserGeneration)return;
        browsing=false;refreshRoomsButton.interactable=true;createRoomButton.interactable=true;DrawBrowserRooms();
        browserStatus.text=errors.Count>0?string.Join("\n",errors):browserRooms.Count==0?"没有找到房间。可以建立房间，或填写服务器地址后刷新。":"刷新完成，选择房间加入。";
    }
    private void DrawBrowserRooms()
    {
        foreach(Transform child in roomList){child.gameObject.SetActive(false);Destroy(child.gameObject);}
        browserCount.text=browsing?"搜索中 · 局域网与服务器":$"{browserRooms.Count} 个房间 · 局域网与服务器";
        roomList.anchoredPosition=Vector2.zero;
        browserEmpty.gameObject.SetActive(browserRooms.Count==0);
        browserEmpty.text=browsing?"正在搜索房间…":"暂无房间";
        browserEmpty.GetComponent<PreferenceText>().Apply();
        roomList.sizeDelta=new Vector2(1080,Mathf.Max(540,browserRooms.Count*166+20));
        if(browserRooms.Count==0)return;
        for(int i=0;i<browserRooms.Count;i++) {
            var room=browserRooms[i];var row=AddPanel(roomList,"Room_"+i,new Vector2(0,-87-i*166),new Vector2(1048,154),PanelColor);row.rectTransform.anchorMin=row.rectTransform.anchorMax=new Vector2(.5f,1);
            var accent=room.lanHosted?MenuVisualTheme.LibraryAccent:MenuVisualTheme.SideAccent;
            StyleRoomInset(row,MenuVisualTheme.ArchivePanel);
            var stripe=MenuVisualTheme.Detail(row.transform,"SourceRule",accent).rectTransform;
            stripe.anchorMin=Vector2.zero;stripe.anchorMax=Vector2.up;
            stripe.offsetMin=new Vector2(0,10);stripe.offsetMax=new Vector2(3,-10);
            AddText(row.transform,"SourceBadge",room.source,new Vector2(420,43),new Vector2(156,32),16,browserFont,TextAnchor.MiddleCenter,accent);
            var titleViewport=new GameObject("RoomTitleViewport",typeof(RectTransform),typeof(RectMask2D)).transform;titleViewport.SetParent(row.transform,false);Place((RectTransform)titleViewport,new Vector2(-100,52),new Vector2(792,40));
            var title=AddText(titleViewport.transform,"RoomName",room.roomId,Vector2.zero,new Vector2(792,40),20,browserFont,TextAnchor.MiddleLeft,TextColor);title.supportRichText=false;title.horizontalOverflow=HorizontalWrapMode.Overflow;
            var titleBinding=title.GetComponent<PreferenceText>();titleBinding.Literal=true;titleBinding.FitSingleLineHeight=true;
            MenuTypography.Use(title,MenuTypography.Face.Heading);
            string life=room.startingLife>0?StartingLifeLabel(room.commanderEvent,room.startingLife):DeckCompanion.Text("生命未提供","Life unavailable","ライフ情報なし");
            string format=RoomFormatWithBracket(room.format,room.commanderBracket,room.noCommanderBanlist,room.sealedBoosters,room.draftDoublePick);
            if(LimitedDraft.IsDraft(room.format) && room.draftSeats>0) format+=$" · {room.draftSeats} 人桌";
            format+=TableSuffix(room.twoHeadedGiant,room.planechase,room.archenemySeat,room.vanguard);
            if(!string.IsNullOrEmpty(room.commanderEvent))format+=" · "+EventName(room.commanderEvent);
            string shuffle=room.rulesVersion>=2?ShuffleRuleLabel(room.noShuffle):DeckCompanion.Text("洗切设置未提供","Shuffle setting unavailable","シャッフル設定不明");
            AddText(row.transform,"Rules",life+" · "+format+" · BO"+room.bestOf+" · "+shuffle,new Vector2(-100,13),new Vector2(792,30),16,browserFont,TextAnchor.MiddleLeft,TextColor);
            string diy=DeckCompanion.Text("DIY ","DIY ","DIY ")+PermissionLabel(room.allowCustomContent);
            string seats=room.draftPod ? $"真人 {room.players-room.aiPlayers}/{room.PlayerCapacity}" : DeckCompanion.Text("玩家 ","Players ","プレイヤー ")+room.players+"/"+room.PlayerCapacity+" · "+DeckCompanion.Text("观战 ","Spectators ","観戦 ")+room.spectators;
            if(room.aiPlayers>0)seats+=" · AI "+room.aiPlayers;
            bool limited=SealedPool.Supports(room.format);
            var permissions=AddText(row.transform,"Permissions",limited ? SealedPool.PackSummary(room.sealedBoosters,room.format,room.draftSeats)+"　"+seats : diy+AnteRuleSuffix(room.rulesVersion>0 && room.useAnte)+" · "+seats,new Vector2(-100,-20),new Vector2(792,limited ? 40 : 30),15,browserFont,TextAnchor.MiddleLeft,MutedTextColor);
            if(limited) {
                permissions.horizontalOverflow=HorizontalWrapMode.Wrap;
                permissions.resizeTextForBestFit=true;
                permissions.resizeTextMinSize=12;
                permissions.resizeTextMaxSize=15;
            }
            string roomState=room.draftLocked?"轮抓已开始":room.state=="sideboarding"?"局间换备":room.state=="review"?"已结束 · 查看战场":room.inMatch?"对局中":"等待开局";
            var detail=AddText(row.transform,"Detail",room.hostName+" · "+GamePreferences.T(roomState),new Vector2(-100,-53),new Vector2(792,28),14,browserFont,TextAnchor.MiddleLeft,MutedTextColor);detail.supportRichText=false;
            detail.GetComponent<PreferenceText>().Literal=true;
            bool resuming=HasRoomCredential(room);
            bool locked=room.draftPod && !resuming && (room.draftLocked || room.players>=room.PlayerCapacity);
            var join=AddButton(row.transform,"Join",locked?"已锁定":resuming?room.draftPod?"返回大厅":DeckCompanion.Text("返回对局","Rejoin","対戦に戻る"):room.inMatch||room.players>=room.PlayerCapacity?"观战":"加入",new Vector2(420,-16),new Vector2(156,48),browserFont,AccentColor);join.interactable=!locked;
            MenuVisualTheme.StyleDeckTool(join,resuming||(!room.inMatch&&room.players<room.PlayerCapacity));
            join.onClick.AddListener(()=>JoinListedRoom(room));
        }
        BindBrowserText(roomList);
    }
    private static string PermissionLabel(bool allowed)=>allowed?DeckCompanion.Text("允许","allowed","有効"):DeckCompanion.Text("禁用","disabled","無効");
    private static string ShuffleRuleLabel(bool enabled)=>DeckCompanion.Text("不洗切：","No shuffle: ","シャッフルなし：")+(enabled?DeckCompanion.Text("开","On","有効"):DeckCompanion.Text("关","Off","無効"));
    private void UpdateDeckCheckOption()
    {
        if (skipDeckCheckToggle == null) return;
        skipDeckCheckToggle.gameObject.SetActive(!serverRoom && !SealedPool.Supports(SetupCardFormat));
        skipDeckCheckToggle.interactable = cardFormatDropdown.interactable;
        skipDeckCheckState.text = skipDeckCheckToggle.isOn ? DeckCompanion.Text("已开启","On","有効") : DeckCompanion.Text("已关闭","Off","無効");
        skipDeckCheckState.color = skipDeckCheckToggle.isOn ? MenuVisualTheme.LibraryAccent : MenuVisualTheme.Stone;
        float top = anteToggle.gameObject.activeSelf ? 386 : 288;
        PlaceFromTop(skipDeckCheckToggle.GetComponent<RectTransform>(),0,top,780,90);
    }

    private void UpdateNoShuffleLabel()
    {
        if(noShuffleStateText==null||noShuffleToggle==null)return;
        void Set(string path,string value){
            var label=noShuffleToggle.transform.Find(path).GetComponent<Text>();
            (label.GetComponent<PreferenceText>()??label.gameObject.AddComponent<PreferenceText>()).Literal=true;
            label.text=value;
        }
        Set("Label",DeckCompanion.Text("不洗切卡组","Do not shuffle decks","デッキをシャッフルしない"));
        Set("Description",DeckCompanion.Text("按编辑器保存顺序抓牌；开局、调度和卡牌效果均不打乱牌库。","Draw in saved order. Never shuffle, including mulligans and card effects.","保存順で引きます。開始時・マリガン・カード効果でも混ぜません。"));
        (noShuffleStateText.GetComponent<PreferenceText>()??noShuffleStateText.gameObject.AddComponent<PreferenceText>()).Literal=true;
        noShuffleStateText.text=noShuffleToggle.isOn?DeckCompanion.Text("已开启","On","有効"):DeckCompanion.Text("已关闭","Off","無効");
        noShuffleStateText.color=noShuffleToggle.isOn?MenuVisualTheme.LibraryAccent:MenuVisualTheme.Stone;
    }
    private static void BindBrowserText(Transform root)
    {
        foreach(var label in root.GetComponentsInChildren<Text>(true))
            (label.GetComponent<PreferenceText>()??label.gameObject.AddComponent<PreferenceText>()).Apply();
    }

    private async void BeginRoomCreation(bool server)
    {
        if(browsing||OnlineMatchService.Instance?.IsOnline==true)return;
        if(!ValidatePlayerName())return;
        createChoices.SetActive(false);if(!BrowserPort(out var port))return;
        int generation=++browserGeneration;serverRoom=server;createRoomButton.interactable=false;
        if(server) {
            if(string.IsNullOrWhiteSpace(addressInput.text)){browserStatus.text="请先填写服务器地址。";createRoomButton.interactable=true;return;}
            browserStatus.text="正在检查服务器连接…";
            try {await OnlineRoomDiscovery.Query(addressInput.text.Trim(),port);}
            catch(Exception){if(this!=null&&generation==browserGeneration){browserStatus.text="无法连接服务器，请检查 IP、端口及服务器状态。";createRoomButton.interactable=true;}return;}
        }
        if(this==null||generation!=browserGeneration||!gameObject.activeInHierarchy)return;
        createRoomButton.interactable=true;creatingRoom=true;
        SetLocalizedOptions(limitedMode,CommanderFormatMenu.LimitedModes);
        SetLocalizedOptions(cardFormatDropdown,Array.ConvertAll(RoomFamilies,CommanderFormatMenu.FamilyLabel));
        customContentToggle.SetIsOnWithoutNotify(false);
        anteToggle.SetIsOnWithoutNotify(false);
        skipDeckCheckToggle.SetIsOnWithoutNotify(false);
        publicDecks=null;
        teamDropdown.SetValueWithoutNotify(0);SetPlanarSwitch(false);
        roomSeatCount.SetValueWithoutNotify(1);
        roomBracketDropdown.SetValueWithoutNotify(0);
        roomEventDropdown.SetValueWithoutNotify(0);
        cardFormatDropdown.RefreshShownValue();
        SaveBrowserIdentity();
        connectionStatusText.text=server?$"服务器 {addressInput.text.Trim()}:{port} 可访问，设置完成后建立房间。":"在本机建立房间，局域网内的玩家可刷新找到。";Refresh();
    }
    private void CreateSelectedRoom()
    {
        if(!ValidatePlayerName())return;
        if(SetupCardFormat == SealedPool.FormatId && !sealedPacks.Complete) { connectionStatusText.text="请选择六个补充包。"; return; }
        if(LimitedDraft.IsDraft(SetupCardFormat) && !draftSetup.Complete) { connectionStatusText.text="请先选好每包的系列。"; return; }
        if(publicDecks != null && !SaRoomTable.TryDecode(ReadRoomConfig(),out _)) {
            connectionStatusText.text=DeckCompanion.Text(
                "变体需 BO1、洗牌、检查牌组并关闭 DIY。魔王需默认生命。",
                "Use BO1, shuffle, deck checks and no DIY. Archenemy needs default life.",
                "BO1、シャッフル、デッキ検査、DIYなしが必要。魔王は初期ライフ固定。");
            return;
        }
        if(!BrowserPort(out var port))return;
        if(string.IsNullOrWhiteSpace(roomInput.text)){connectionStatusText.text="请输入房间名称。";return;}
        SaveBrowserIdentity();
        if(serverRoom)OnlineMatchService.EnsureInstance().Connect(addressInput.text,port,nameInput.text,profileInput.text,roomInput.text,ReadRoomConfig(),"create");
        else Host();
        Refresh();
    }
    private void JoinListedRoom(OnlineRoomListing room)
    {
        if(OnlineMatchService.Instance?.IsOnline==true)return;
        if(!ValidatePlayerName())return;
        createChoices.SetActive(false);SaveBrowserIdentity();
        OnlineMatchService.EnsureInstance().Connect(room.address,(ushort)room.port,nameInput.text,profileInput.text,room.roomId,null,room.draftPod||HasRoomCredential(room)?"join":room.inMatch||room.players>=room.PlayerCapacity?"spectate":"join");Refresh();
    }
    private bool HasRoomCredential(OnlineRoomListing room)
        => !string.IsNullOrEmpty(OnlineClientProfileStore.GetReconnectToken(profileInput.text,room.address,(ushort)room.port,room.roomId));
    private void BrowserBack()
    {
        if(battlefieldLobbyCanvas!=null){
            ViewSideboardBattlefield();return;
        }
        ++browserGeneration;browsing=false;
        if(creatingRoom){if(OnlineMatchService.Instance!=null&&!OnlineMatchService.Instance.TryLeaveRoom())return;creatingRoom=false;Refresh();return;}
        if(createChoices.activeSelf){createChoices.SetActive(false);return;}
        Close();
    }
}
