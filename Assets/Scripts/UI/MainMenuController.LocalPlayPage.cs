using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    private Canvas localPlayCanvas;

    private void OpenLocalPlayPage()
    {
        pendingDataEntry=null;
        loadingStatus.gameObject.SetActive(false);
        SetScreenVisible(startScreenGroup, false);
        SetScreenVisible(deckBuilderGroup, false);
        var root = ShowLocalPage("LocalModes", "LocalModesPage", AiText("本地模式","Local play","ローカルモード"),
            AiText("返回主菜单","Main menu","メインメニュー"), () => {
                if(dataLoading)loadingStatus.gameObject.SetActive(false);
                CloseLocalPage();
                ShowStartScreenNow();
            });
        var heading = ReplayWidgets.Label(root, AiText("选择玩法","Choose a mode","モード選択"),
            -400, 274, 840, 56, 30);
        MenuTypography.Use(heading, MenuTypography.Face.Heading);
        void WithCards(Action enter)
        {
            if(!AwaitCardData(enter)){enter();return;}
            if(dataLoading)heading.text=loadingStatus.text;
            else{
                CloseLocalPage();
                ShowStartScreenNow();
            }
        }
        void OpenExpedition()
        {
            pendingDataEntry=null;
            loadingStatus.gameObject.SetActive(false);
            heading.text=AiText("选择玩法","Choose a mode","モード選択");
            RogueCampaignPanel.Open();
        }
        var modes = ReplayWidgets.Rect(root, "Modes", 0, -80, 1640, 620);
        var grid = modes.gameObject.AddComponent<GridLayoutGroup>();
        grid.cellSize = new Vector2(520, 140);
        grid.spacing = new Vector2(34, 26);
        AddLocalMode(modes, "LocalDuelMode", LocalDuelTitle(),
            AiText("选择双方卡组与对局规则","Choose both decks and the match rules","双方のデッキと対戦ルールを選択"), () => WithCards(() => OpenLocalDuelSetup()));
        AddLocalMode(modes, "LocalFourPlayerMode", LocalFourTitle(),
            AiText("指挥官 3～5 人，双头巨人 4 人","Commander (3–5) or Two-Headed Giant (4)","統率者戦（3～5人）・双頭巨人戦（4人）"), () => WithCards(() => OpenLocalDuelSetup(true)));
        AddLocalMode(modes, "LocalLimited", AiText("限制赛","Limited","リミテッド"),
            "现开与多种轮抓玩法", () => WithCards(OpenLimitedModes));
        AddLocalMode(modes, "LocalPuzzleMode", AiText("残局挑战","Puzzles","詰めマジック"),
            AiText("挑战预设局面，或创作自己的残局","Play or create a starting position","局面に挑戦・オリジナル問題を作成"), () => WithCards(() => OpenPuzzleLibrary()));
        AddLocalMode(modes, "RogueCommanderMode", AiText("指挥官远征 (Forge)","Rogue Commander (Forge)","ローグ・コマンダー (Forge)"),
            AiText("选择指挥官，沿分支路线挑战时空守卫","Build a deck and battle through the planes","統率者と共に次元を巡る"), OpenExpedition);
        if (RogueCampaignPanel.ReturnToCampaign) {
            RogueCampaignPanel.ReturnToCampaign=false;
            RogueCampaignPanel.Open();
        }
    }

    private void OpenLimitedModes()
    {
        var service=OnlineMatchService.Instance;
        if(service!=null && service.ResumePracticeRoom()){OpenLocalSealedRoom(service);return;}
        var root = ShowLocalPage("LocalLimited","LimitedModes","限制赛","返回玩法选择",OpenLocalPlayPage);
        var nav = MenuVisualTheme.ArchiveSection(root,"Modes","限制玩法",-500,149,386,284,MenuVisualTheme.LibraryAccent);
        var sealedSection = MenuVisualTheme.ArchiveSection(root,"Products","现开补充包",212,-4,966,590,MenuVisualTheme.LibraryAccent);
        var draftSection = MenuVisualTheme.ArchiveSection(root,"Draft","轮抓设置",132,43,806,496,MenuVisualTheme.LibraryAccent);
        BuildLocalSealedSetup(root,sealedSection);
        var setup = new DraftSetup(draftSection,draftSection.GetComponentInChildren<Text>().transform,false);
        setup.Root.anchoredPosition=new Vector2(0,-40);
        var error = ReplayWidgets.Label(draftSection,"",-115,-202,508,56,19);
        int mode=0;
        var start=ReplayWidgets.Button(draftSection,"开始轮抓",254,-202,230,
            () => StartLocalDraft(root,setup,error),true);
        MenuVisualTheme.StyleDeckTool(start,true);
        setup.Changed+=() => start.interactable=setup.Complete;
        var buttons=new Button[CommanderFormatMenu.LimitedModes.Length];
        void Select(int selected)
        {
            mode=selected;
            sealedSection.gameObject.SetActive(mode==0);
            draftSection.gameObject.SetActive(mode!=0);
            start.interactable=setup.Complete;
            error.text="";
            for(int i=0;i<buttons.Length;i++) MenuVisualTheme.StyleDeckTool(buttons[i],i==mode);
        }
        for(int i=0;i<buttons.Length;i++) {
            int index=i;
            buttons[i]=ReplayWidgets.Button(nav,CommanderFormatMenu.LimitedModes[i],0,10-i*73,318,()=>Select(index));
        }
        Select(0);
    }

    private void BuildLocalSealedSetup(RectTransform root, RectTransform section)
    {
        Button start = null;
        SealedPackPicker picker = null;
        picker = new SealedPackPicker(section, () => start.interactable = picker.Complete);
        picker.Root.anchoredPosition = new Vector2(0, 30);
        var note = ReplayWidgets.Label(section, "双方按相同的组合独立开六包。主牌至少 40 张，其余为备牌。", 0, -153, 756, 66, 21);
        start = ReplayWidgets.Button(section, "开包组牌", 0, -232, 240, () => {
            try {
                var pool = SealedPool.Open(SealedPool.FormatId, picker.Selected);
                SealedPackOpening.Show(pool, () => {
                    try {
                        SealedDeckBuilder.Show(pool, null, "开始对局", deck => {
                            OnlineMatchService.EnsureInstance().StartLocalSealed(pool, deck);
                            CloseLocalPage();
                        });
                    } catch (Exception ex) { note.text = ex.Message; }
                }, () => root != null && root.gameObject.activeInHierarchy);
            } catch (Exception ex) { note.text = ex.Message; }
        });
        MenuVisualTheme.StyleDeckTool(start, true);
        start.interactable = false;
    }

    private void OpenLocalSealedRoom(OnlineMatchService service)
    {
        var pool = service.LocalPracticePool;
        void LeaveRoom() {
            service.ParkPracticeRoom();
            OpenLocalPlayPage();
        }
        if(pool.GroupedDraft) {
            CloseLocalPage();
            localPlayCanvas=ReplayWidgets.Canvas("LocalSealedRoom",550);
            var panel=DraftPodPanel.Create(localPlayCanvas.transform,()=>
                SealedDeckBuilder.Show(pool,service.PracticeDeck,"使用这副牌组",deck=>{
                    service.SetPracticeDeck(deck);
                    OpenLocalSealedRoom(service);
                },()=>service.LocalPracticePool==pool),LeaveRoom);
            panel.BindPractice(service,CloseLocalPage,()=>{service.LeavePracticeRoom();OpenLimitedModes();});
            return;
        }
        var root = ShowLocalPage("LocalSealedRoom", "SealedRoom", "本地" + SealedPool.RoomName(pool.format,pool.boosterSets,pool.draftDoublePick), "离开房间",LeaveRoom);
        var section = MenuVisualTheme.ArchiveSection(root, "Deck", "本次牌池", 0, 0, 850, 430, MenuVisualTheme.LibraryAccent);
        if (pool.format == LimitedDraft.Omniscience || LimitedDraft.IsRochester(pool.format))
            MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(section,"玩法规则",307,169,172,() =>
                GiantRulesDialog.Show(root,pool.format,false,pool.draftSeats,pool.boosterSets?.FirstOrDefault())));
        var packs = ReplayWidgets.Label(section, (LimitedDraft.IsDraft(pool.format) ? $"{pool.draftSeats} 人桌 · " : "") +
            SealedPool.PackSummary(pool.boosterSets,pool.format,pool.draftSeats), 0, 64, 780,
            106, 26, TextAnchor.MiddleCenter);
        packs.resizeTextForBestFit = true;
        packs.resizeTextMinSize = 17;
        packs.resizeTextMaxSize = 26;
        Text Count(float x) => ReplayWidgets.Label(section, "", x, -39, 240, 54, 26, TextAnchor.MiddleCenter);
        var main = Count(-130);
        var reserve = Count(130);
        void Divider(float x) => ReplayWidgets.Panel(section, "Divider", x, -39, 1, 34, MenuVisualTheme.Etching);
        Divider(0);
        var error = ReplayWidgets.Label(root, "", 0, -248, 1250, 58, 21, TextAnchor.MiddleCenter);
        error.color = MenuVisualTheme.Warning;
        void RefreshCounts()
        {
            var deck=service.PracticeDeck;
            main.text = $"主牌  {DeckRepository.GetTotalCount(deck,false)} 张";
            reserve.text = $"备牌  {DeckRepository.GetTotalCount(deck,true)} 张";
            error.text = "";
        }
        RefreshCounts();
        var edit = ReplayWidgets.Button(section, "调整牌组", -197, -141, 366, () =>
            SealedDeckBuilder.Show(pool, service.PracticeDeck, "使用这副牌组", deck => {
                service.SetPracticeDeck(deck);
                RefreshCounts();
            }, () => root != null && service.LocalPracticePool == pool));
        var start = ReplayWidgets.Button(section, "开始对局", 197, -141, 366, () => {
            try { service.StartLocalSealed(pool, service.PracticeDeck); CloseLocalPage(); }
            catch (Exception ex) { error.text = ex.Message; }
        });
        MenuVisualTheme.StyleDeckTool(edit);
        MenuVisualTheme.StyleDeckTool(start, true);
        var disband=ReplayWidgets.Button(root,"解散房间",0,-299,210,()=>{
            service.LeavePracticeRoom();
            OpenLimitedModes();
        });
        MenuVisualTheme.StyleDeckTool(disband);
    }

    private static string LocalGiantTitle() => AiText("双头巨人","Two-Headed Giant","双頭巨人戦");
    private static string LocalFourTitle() => AiText("多人对战","Multiplayer match","多人数戦");
    private static string LocalDuelTitle() => AiText("双人对战","Two-player match","2人対戦");

    private static void AddLocalMode(Transform modes, string name, string title, string description, Action choose)
    {
        var button = ReplayWidgets.Button(modes, title, 0, 0, 520, choose);
        button.name = name;
        MenuVisualTheme.StyleDeckTool(button);
        var label = button.GetComponentInChildren<Text>();
        label.alignment = TextAnchor.MiddleLeft;
        label.rectTransform.sizeDelta = new Vector2(456, 54);
        label.rectTransform.anchoredPosition = new Vector2(0, 24);
        label.resizeTextForBestFit = false;
        PreferenceText.SetSize(label, 29);
        var detail = ReplayWidgets.Label(button.transform, description, 0, -27, 456, 42, 20);
        detail.color = MenuVisualTheme.Silver;
    }

    private RectTransform ShowLocalPage(string canvasName, string pageName, string title, string back, Action onBack)
    {
        if (!Application.isPlaying) throw new InvalidOperationException("Local play pages require Play Mode.");
        CloseLocalPage();
        localPlayCanvas = ReplayWidgets.Canvas(canvasName, 550);
        return MenuVisualTheme.ArchivePage(localPlayCanvas, pageName, title, back, onBack);
    }

    private void CloseLocalPage()
    {
        if (localPlayCanvas == null) return;
        pendingDataEntry=null;
        localPlayCanvas.gameObject.SetActive(false);
        Destroy(localPlayCanvas.gameObject);
        localPlayCanvas = null;
    }

    private void OpenLocalDuelSetup(bool fourSeats = false)
    {
        bool giant = false;
        RefreshDeckFiles();
        var decks = dataReady ? this.decks.ToArray() : DeckRepository.LoadAll().ToArray();
        var root = ShowLocalPage("LocalAiSetup", "LocalPlayPage", fourSeats ? LocalFourTitle() : LocalDuelTitle(),
            AiText("返回玩法选择","Back to modes","モード選択に戻る"), OpenLocalPlayPage);
        root.GetComponentInChildren<Button>().name = "LocalPlayBack";
        var rules = MenuVisualTheme.ArchiveSection(root, "Rules", AiText("对局规则","Game rules","対戦ルール"),
            -484, -12, 672, 664, MenuVisualTheme.LibraryAccent);
        var players = MenuVisualTheme.ArchiveSection(root, "Decks", fourSeats ? AiText("席位与牌组","Seats and decks","席とデッキ") : AiText("双方卡组","Players and decks","対戦デッキ"),
            348, -12, 944, 664, MenuVisualTheme.MainAccent);

        Dropdown Pick(Transform parent, string name, float x, float y, float width, string[] options)
        {
            var d = Instantiate(deckDropdown, parent);
            d.name = name;
            d.onValueChanged = new Dropdown.DropdownEvent();
            var rect = (RectTransform)d.transform;
            rect.anchorMin = rect.anchorMax = rect.pivot = new Vector2(.5f, .5f);
            rect.anchoredPosition = new Vector2(x, y);
            rect.sizeDelta = new Vector2(width, parent.parent == rules ? 50 : 56);
            d.ClearOptions();
            d.AddOptions(options.ToList());
            d.RefreshShownValue();
            MenuVisualTheme.StyleArchiveDropdown(d);
            PreferenceText.SetSize(d.captionText, 22);
            return d;
        }
        RectTransform Row(string name) => ReplayWidgets.Rect(rules, name, 0, 0, 604, 52);
        Text RuleLabel(Transform row, string value)
        {
            var label = ReplayWidgets.Label(row, value, -206, 0, 190, 50, 23);
            label.color = MenuVisualTheme.Silver;
            return label;
        }

        var teamRow = fourSeats ? Row("MatchTypeRow") : null;
        var formatRow = Row("FormatRow");
        var commanderRow = Row("CommanderRulesRow");
        var lifeRow = Row("LifeRow");
        var firstRow = Row("FirstSeatRow");
        var shuffleRow = Row("ShuffleRow");
        var planesRow = Row("PlanechaseRow");
        var eventRow = fourSeats ? Row("EventRow") : null;
        var checkRow = Row("DeckCheckRow");
        var ruleRows = new[] { teamRow, formatRow, commanderRow, lifeRow, firstRow, shuffleRow, planesRow, eventRow, checkRow };
        Dropdown teams = null;
        if (fourSeats) {
            RuleLabel(teamRow, AiText("对战方式","Match type","対戦方式"));
            teams = Pick(teamRow, "LocalTeams", 104, 0, 396, new[] {
                AiText("自由对战","Free-for-all","無差別戦"), LocalGiantTitle() });
        }
        RuleLabel(formatRow, AiText("赛制","Format","フォーマット"));
        var formats = CommanderFormatMenu.Families(fourSeats ? new[] { "commander" }.Concat(DeckFormatLegality.OnlineKeys.Where(OnlineRoomConfig.AllowsGiant)).ToArray()
            : DeckFormatLegality.OnlineKeys);
        var format = Pick(formatRow, "LocalFormat", 104, 0, 396, Array.ConvertAll(formats,CommanderFormatMenu.FamilyLabel));
        int initialFormat=Array.IndexOf(DeckFormatLegality.OnlineKeys,currentDeck?.format);
        format.SetValueWithoutNotify(fourSeats || initialFormat<0 ? 0 : Array.IndexOf(formats,CommanderFormatMenu.Family(currentDeck.format)));
        format.RefreshShownValue();
        var variants = fourSeats ? new[] { "commander" } : new[] { "duelcommander", "brawl" };
        RuleLabel(commanderRow, AiText("规则 / 禁表","Rules / ban list","ルール / 禁止リスト"));
        var variant = Pick(commanderRow, "LocalCommanderVariant", -2, 0, 184, Array.ConvertAll(variants,CommanderFormatMenu.VariantLabel));
        variant.SetValueWithoutNotify(Mathf.Max(0,Array.IndexOf(variants,currentDeck?.format)));
        var banlist = Pick(commanderRow, "LocalCommanderBanlist", 202, 0, 200, CommanderFormatMenu.BanlistOptions);
        banlist.SetValueWithoutNotify(DeckCommander.IsFormat(currentDeck?.format) && currentDeck.banlist==DeckFormatLegality.NoBanlist ? 1 : 0);
        string ChosenFormat() => CommanderFormatMenu.Format(formats[format.value],variants[variant.value]);
        RuleLabel(lifeRow, AiText("初始生命","Starting life","初期ライフ"));
        string StartingLife(string key) => giant ? OnlineRoomConfig.GiantStartingLife(key).ToString()
            : key == "commander" ? "40" : key == "brawl" ? "25" : "20";
        var life = ReplayWidgets.Input(lifeRow, StartingLife(ChosenFormat()), 104, 0, 396);
        life.name = "LocalStartingLife";
        life.contentType = InputField.ContentType.IntegerNumber;
        life.characterLimit = 3;
        MenuVisualTheme.StyleSearchInput(life);
        string firstTitle = AiText("先手","Play first","先攻");
        var firstLabel = RuleLabel(firstRow, firstTitle);
        life.interactable = !fourSeats;
        string[] seatNames = Enumerable.Range(1,5).Select(n => AiText(n + " 号席","Seat " + n,n + "番席")).ToArray();
        string random = AiText("随机","Random","ランダム");
        var first = Pick(firstRow, "LocalFirstPlayer", 104, 0, 396, fourSeats ? new[]{random}.Concat(seatNames).ToArray() : new[] {
            random, AiText("你先手","You play first","自分が先攻"), AiText("AI 先手","AI plays first","AIが先攻") });
        RuleLabel(shuffleRow, AiText("洗牌","Shuffling","シャッフル"));
        var shuffle = Pick(shuffleRow, "LocalShuffle", 104, 0, 396, new[] {
            AiText("正常洗牌","Shuffle normally","通常のシャッフル"), AiText("整局不洗切卡组","Keep saved order all game","対戦中はシャッフルしない") });
        RuleLabel(planesRow, AiText("时空竞逐","Planechase","プレインチェイス"));
        var planes = Pick(planesRow, "LocalPlanechase", 104, 0, 396, new[] {
            AiText("关闭","Off","オフ"), AiText("开启","On","オン") });
        void AddRuleShortcut(Dropdown field, string id, string caption, Action open)
        {
            var rect = (RectTransform)field.transform;
            var button = ReplayWidgets.Button(field.transform.parent, caption, 217, 0, 170, open);
            button.name = id;
            MenuVisualTheme.StyleDeckTool(button);
            void Arrange(int value) {
                bool visible = value == 1;
                button.gameObject.SetActive(visible);
                rect.sizeDelta = new Vector2(visible ? 212 : 396, rect.sizeDelta.y);
                rect.anchoredPosition = new Vector2(visible ? 12 : 104, rect.anchoredPosition.y);
            }
            field.onValueChanged.AddListener(Arrange);
            Arrange(field.value);
        }
        RuleLabel(checkRow, AiText("不检查卡组","Skip deck checks","デッキ検査なし"));
        var skipCheck = Pick(checkRow, "LocalSkipDeckCheck",104,0,396,new[] { AiText("关闭","Off","無効"), AiText("开启","On","有効") });
        skipCheck.SetValueWithoutNotify(0);
        skipCheck.RefreshShownValue();
        AddRuleShortcut(planes, "LocalPlanarDeck", PlanarDeckBrowser.EntryLabel, () => PlanarDeckBrowser.Show(rules));
        if (fourSeats)
            AddRuleShortcut(teams, "LocalGiantRules", GiantRulesDialog.EntryLabel, () => GiantRulesDialog.Show(rules, ChosenFormat(), skipCheck.value == 1));
        var hint = ReplayWidgets.Label(rules, fourSeats ? "" : AiText("初始生命对双方生效。","Starting life applies to both players.","初期ライフは両者に適用されます。"), 0, fourSeats ? -301 : -238, 604, fourSeats ? 54 : 58, 18);
        hint.color = MenuVisualTheme.Stone;
        Dropdown eventPicker = null;
        Button eventRules = null;
        Dropdown mySeat = null, seatCount = null;
        if (fourSeats) {
            RuleLabel(eventRow, AiText("特殊模式","Special mode","特殊モード"));
            eventPicker = Pick(eventRow, "LocalCommanderEvent", 104, 0, 396,
                OnlineLobbyPanel.EventKeys.Select(OnlineLobbyPanel.EventName).ToArray());
            eventRules = ReplayWidgets.Button(eventRow, CommanderPartyRulesDialog.EntryLabel, 240, 0, 124,
                () => CommanderPartyRulesDialog.Show(rules, OnlineLobbyPanel.EventKeys[eventPicker.value]));
            MenuVisualTheme.StyleDeckTool(eventRules);
            ReplayWidgets.Label(players, AiText("我的座位","Your seat","自分の席"), -324, 198, 208, 54, 23);
            mySeat = Pick(players, "LocalHumanSeat", -106, 198, 222, seatNames);
            ReplayWidgets.Label(players, AiText("对战人数","Players","人数"), 132, 198, 194, 54, 23);
            seatCount = Pick(players, "LocalPlayerCount", 328, 198, 192, new[]{"3","4","5"});
            seatCount.SetValueWithoutNotify(1);
        }

        var options = decks.Length == 0 ? new[] { AiText("没有已保存卡组","No saved decks","保存済みデッキなし") } : decks.Select(d => d.name).ToArray();
        Dropdown Seat(string name, string title, float y, int index, Color accent)
        {
            var seat = ReplayWidgets.Panel(players, name + "Seat", 0, y, 880, fourSeats ? 106 : 210, MenuVisualTheme.ArchivePanel);
            var stripe = ReplayWidgets.Panel(seat, "SeatAccent", -438, 0, 3, fourSeats ? 106 : 210, accent);
            stripe.GetComponent<Image>().raycastTarget = false;
            var badge = ReplayWidgets.Label(seat, title, fourSeats ? -335 : -146, fourSeats ? 0 : 65, fourSeats ? 180 : 510, 48, 24);
            badge.name = "SeatLabel";
            MenuTypography.Use(badge, MenuTypography.Face.Heading);
            badge.color = accent;
            var deck = Pick(seat, name, fourSeats ? 76 : -146, 0, fourSeats ? 620 : 510, options);
            deck.SetValueWithoutNotify(Mathf.Max(0, index));
            deck.RefreshShownValue();
            deck.interactable = decks.Length > 0;
            if (fourSeats) return deck;
            var info = ReplayWidgets.Label(seat, "", -146, -66, 510, 50, 19);
            info.color = MenuVisualTheme.Stone;
            var previews = new Image[3];
            for (int i = 0; i < previews.Length; i++)
            {
                var preview = ReplayWidgets.Rect(seat, "Card" + i, 192 + i * 65, i == 1 ? 5 : -2, 108, 154);
                preview.localRotation = Quaternion.Euler(0, 0, (1 - i) * 6);
                previews[i] = preview.gameObject.AddComponent<Image>();
                previews[i].preserveAspect = true;
                previews[i].raycastTarget = false;
            }
            void ShowDeck(int selection)
            {
                var chosen = decks.Length > 0 ? decks[selection] : null;
                if (chosen != null)
                    info.text = AiText("主牌 ","Main ","メイン ") + chosen.cards.Sum(c => c.count) + "   ·   "
                        + AiText("备牌 ","Sideboard ","サイド ") + chosen.sideboard.Sum(c => c.count)
                        + "   ·   " + CommanderFormatMenu.SelectionLabel(chosen.format, chosen.banlist == DeckFormatLegality.NoBanlist);
                int filled = 0;
                if (chosen != null)
                    foreach (var entry in chosen.commanders.Concat(chosen.cards).Where(e => e != null && e.count > 0).Take(3))
                    {
                        var card = DeckRepository.ResolveCard(entry, cards);
                        if (!CardImageLibrary.TryLoadThumbnail(card, out var sprite)) continue;
                        previews[filled++].sprite = sprite;
                    }
                for (int i = 0; i < previews.Length; i++) previews[i].enabled = i < filled;
            }
            deck.onValueChanged.AddListener(ShowDeck);
            ShowDeck(deck.value);
            return deck;
        }
        int selected = Mathf.Max(0, Array.FindIndex(decks, d => d.name == currentDeck?.name));
        if (ChosenFormat()=="commander" && decks.Length>0 && decks[selected].format!="commander")
            selected = Mathf.Max(0,Array.FindIndex(decks,d=>d.format=="commander"));
        var own = Seat("LocalPlayerDeck", AiText("你的卡组","Your deck","自分のデッキ"), fourSeats ? 100 : 111, selected, MenuVisualTheme.MainAccent);
        int secondDeck = decks.Length > 1 && ChosenFormat() != "commander" ? (selected + 1) % decks.Length : selected;
        var other = Seat("LocalAiDeck", giant ? AiText("AI 队友","AI teammate","味方AI") : fourSeats ? "AI 2" : AiText("AI 卡组","AI deck","AIのデッキ"), fourSeats ? -18 : -119, secondDeck, giant ? MenuVisualTheme.MainAccent : MenuVisualTheme.SideAccent);
        var third = fourSeats ? Seat("LocalAiDeck3","AI 3",-136,selected,MenuVisualTheme.SideAccent) : null;
        var fourth = fourSeats ? Seat("LocalAiDeck4","AI 4",-254,secondDeck,MenuVisualTheme.SideAccent) : null;
        var fifth = fourSeats ? Seat("LocalAiDeck5","AI 5",-254,selected,MenuVisualTheme.SideAccent) : null;
        var rows = new[]{own,other,third,fourth,fifth};
        int Count() => fourSeats ? seatCount.value + 3 : 2;
        var check = ReplayWidgets.Label(players, AiText("双方卡组按所选赛制检查。","Both decks are checked against the selected format.","両デッキを選択したフォーマットで検証します。"), 0, -276, 876, 58, 18);
        check.color = MenuVisualTheme.Stone;
        check.gameObject.SetActive(!fourSeats);

        var status = ReplayWidgets.Label(root, "", -340, -402, 960, 80, 21);
        status.name = "LocalPlayStatus";
        status.color = MenuVisualTheme.Warning;
        bool checking = false;
        SaTableSetup table = null;
        Button begin = null;
        Button edit = null;
        edit = ReplayWidgets.Button(root, LocalTablePicker.Title, 328, -402, 308, () => {
            if (checking || decks.Length == 0) return;
            var chosen = fourSeats ? new[]{own,other,third,fourth} : new[]{own,other};
            new LocalTablePicker(root, chosen.Select(d => decks[d.value]).ToArray(), table, result => {
                table = result;
                edit.GetComponentInChildren<Text>().text = LocalTablePicker.Title + (table == null ? "" : $" · {table.Count}");
                if (table?.Archenemy > 0 && !giant) first.value = table.Archenemy;
                Refresh();
            });
        });
        edit.name = "LocalTableDecks";
        ((RectTransform)edit.transform).sizeDelta = new Vector2(308, 68);
        MenuVisualTheme.StyleDeckTool(edit);
        begin = ReplayWidgets.Button(root, AiText("开始对局","Start match","対戦開始"), 665, -402, 310, async () => {
            if (checking) return;
            try {
                var config = new OnlineRoomConfig { formatId = ChosenFormat(), noCommanderBanlist = formats[format.value]=="commander" && banlist.value==1, startingLife = int.Parse(life.text),
                    firstPlayerSeat = first.value, skipDeckCheck = skipCheck.value == 1, noShuffle = shuffle.value == 1,
                    planechase = planes.value == 1 || table?.HasPlanes == true, twoHeadedGiant = giant, localTable = table };
                if (table != null && (giant || fourSeats && eventPicker.value != 0))
                    throw new ArgumentException(SaTableSetup.Unavailable);
                if (table?.Archenemy > 0) {
                    config.firstPlayerSeat = table.Archenemy;
                    if (!fourSeats && config.startingLife != 20)
                        throw new ArgumentException(AiText("魔王对局请将初始生命设为 20。","Set starting life to 20 for Archenemy.","魔王戦の初期ライフは20にしてください。"));
                }
                if (fourSeats) {
                    checking = true;
                    Refresh();
                    config.commanderTableSize = Count();
                    if (!giant) config.commanderEvent = OnlineLobbyPanel.EventKeys[eventPicker.value];
                    if (table == null || table.Archenemy == 0)
                        config.firstPlayerSeat = first.value==0 ? UnityEngine.Random.Range(1,Count()+1) : giant && first.value == 2 ? 3 : first.value;
                    await OnlineMatchService.EnsureInstance().StartLocalFourSeatMatch(
                        rows.Take(Count()).Select(d=>decks[d.value]).ToArray(),config,
                        () => root!=null && root.gameObject.activeInHierarchy, mySeat.value + 1);
                    if(root==null || !root.gameObject.activeInHierarchy) return;
                } else {
                    checking = true;
                    Refresh();
                    await OnlineMatchService.EnsureInstance().StartLocalAiMatch(decks[own.value], decks[other.value], settings:config,
                        stillOnSetup: () => root != null && root.gameObject.activeInHierarchy);
                    if (root == null || !root.gameObject.activeInHierarchy) return;
                }
                CloseLocalPage();
            } catch (Exception error) { checking=false; if (root!=null && root.gameObject.activeInHierarchy) { Refresh(); status.text = error.Message; } }
        }, true);
        begin.name = "LocalPlayStart";
        ((RectTransform)begin.transform).sizeDelta = new Vector2(310, 68);
        MenuVisualTheme.StyleDeckTool(begin, true);
        void Refresh()
        {
            bool hasVariant=formats[format.value]=="commander";
            bool customPlanes = table?.HasPlanes == true;
            planesRow.gameObject.SetActive(!customPlanes);
            edit.interactable = !checking && decks.Length > 0 && Count() is 2 or 4 && (table != null || !giant && (!fourSeats || eventPicker.value == 0));
            commanderRow.gameObject.SetActive(hasVariant);
            variant.interactable=!checking && variants.Length>1;
            banlist.interactable=!checking;
            float y = fourSeats ? 208 : 182;
            float spacing = fourSeats || hasVariant ? 66 : 70;
            if (fourSeats && hasVariant) spacing = giant ? 62 : 56;
            foreach (var row in ruleRows) {
                if (row == null || !row.gameObject.activeSelf) continue;
                row.anchoredPosition = new Vector2(0, y);
                y -= spacing;
            }
            hint.rectTransform.anchoredPosition = new Vector2(0, y - 4);
            bool valid = int.TryParse(life.text, out int value) && value >= 1 && value <= 200;
            begin.interactable = !checking && decks.Length > 0 && valid;
            if (fourSeats) {
                foreach (var d in new[]{own,other,third,fourth,fifth,first,shuffle,planes,skipCheck,eventPicker,teams,mySeat})
                    if (d != null) d.interactable = !checking && decks.Length>0;
                seatCount.interactable = !checking && !giant && table == null && eventPicker.value == 0 && planes.value == 0;
                format.interactable = giant && !checking;
                FixedRoomRule.Refresh(life);
                FixedRoomRule.Refresh(format);
                FixedRoomRule.Refresh(variant);
            } else {
                foreach (var d in new[]{own,other,format,first,shuffle,planes,skipCheck}) d.interactable = !checking;
                life.interactable = !checking;
            }
            if (!giant && table?.Archenemy > 0) {
                first.SetValueWithoutNotify(table.Archenemy);
                first.RefreshShownValue();
                first.interactable = false;
            }
            status.text = checking ? AiText("正在检查牌组…","Checking decks…","デッキを確認中…") : decks.Length == 0 ? AiText("请先在卡组编辑中保存卡组。","Save a deck in the deck editor first.","先にデッキ編集で保存してください。")
                : !valid ? AiText("请输入1～200的初始生命。","Enter starting life from 1 to 200.","初期ライフを1～200で入力してください。") : "";
        }
        Action refreshFourRules = null;
        if (fourSeats) {

            int lastSeat = 0;
            void LabelSeats() {
                for (int i = 0; i < rows.Length; i++) {
                    string who = i == mySeat.value ? AiText("你","You","あなた") : "AI";
                    var panel = (RectTransform)rows[i].transform.parent;
                    panel.gameObject.SetActive(i < Count());
                    float step = Count() == 5 ? 94 : 118;
                    float height = step - 12;
                    panel.anchoredPosition = new Vector2(0, 159 - height / 2 - i * step);
                    panel.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical,height);
                    ((RectTransform)panel.Find("SeatAccent")).SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical,height);
                    var badge = panel.Find("SeatLabel").GetComponent<Text>();
                    badge.text = seatNames[i] + " · " + who;
                    bool friendly = giant ? OnlineRoomConfig.GiantTeam(i+1)==OnlineRoomConfig.GiantTeam(mySeat.value+1) : i==mySeat.value;
                    badge.color = friendly ? MenuVisualTheme.MainAccent : MenuVisualTheme.SideAccent;
                    panel.Find("SeatAccent").GetComponent<Image>().color = badge.color;
                }
            }
            mySeat.onValueChanged.AddListener(index => {
                int displaced = rows[index].value;
                rows[index].value = rows[lastSeat].value;
                rows[lastSeat].value = displaced;
                lastSeat = index;
                LabelSeats();
            });
            void ApplyRules() {
                string key = giant ? "" : OnlineLobbyPanel.EventKeys[eventPicker.value];
                if (giant || key.Length != 0 || planes.value != 0 || table != null) seatCount.SetValueWithoutNotify(1);
                int n = Count();
                if (mySeat.value >= n) mySeat.value = 0;
                int previousSeat = mySeat.value, previousFirst = first.value;
                mySeat.ClearOptions();
                mySeat.AddOptions(seatNames.Take(n).ToList());
                mySeat.SetValueWithoutNotify(previousSeat);
                first.ClearOptions();
                first.AddOptions(giant ? new System.Collections.Generic.List<string>{random, OnlineRoomConfig.GiantLabel(1), OnlineRoomConfig.GiantLabel(3)}
                    : new[]{random}.Concat(seatNames.Take(n)).ToList());
                first.SetValueWithoutNotify(previousFirst < first.options.Count ? previousFirst : 0);
                LabelSeats();
                bool loki = key == OnlineRoomConfig.Loki;
                firstLabel.text = loki ? AiText("洛基席位","Loki seat","ロキの席") : firstTitle;
                life.SetTextWithoutNotify(loki ? "60" : StartingLife(ChosenFormat()));
                eventRow.gameObject.SetActive(!giant);
                eventRules.gameObject.SetActive(key.Length > 0);
                var field = (RectTransform)eventPicker.transform;
                field.sizeDelta = new Vector2(key.Length > 0 ? 258 : 396,field.sizeDelta.y);
                field.anchoredPosition = new Vector2(key.Length > 0 ? 35 : 104,0);
                hint.text = giant ? AiText("甲队为1、2号席，乙队为3、4号席。\n队友共用回合与生命。","Seats 1–2 face seats 3–4. Teammates share turns and life.","1・2番席対3・4番席。チームでライフとターンを共有します。")
                    : key.Length > 0 ? OnlineLobbyPanel.EventDescription(key) : "";
                Refresh();
            }
            int teamFormat = 0;
            teams.onValueChanged.AddListener(value => {
                if (giant) teamFormat = format.value;
                giant = value == 1;
                format.SetValueWithoutNotify(giant ? teamFormat : 0);
                format.RefreshShownValue();
                first.SetValueWithoutNotify(0);
                ApplyRules();
                LabelSeats();
            });
            eventPicker.onValueChanged.AddListener(_ => ApplyRules());
            seatCount.onValueChanged.AddListener(_ => ApplyRules());
            planes.onValueChanged.AddListener(_ => ApplyRules());
            refreshFourRules = ApplyRules;
            ApplyRules();
            LabelSeats();
        }
        skipCheck.onValueChanged.AddListener(_ => {
            if (!fourSeats) check.gameObject.SetActive(skipCheck.value == 0);
        });
        life.onValueChanged.AddListener(_ => Refresh());
        void FormatChanged(int index) {
            if (refreshFourRules != null) refreshFourRules();
            else { life.text = StartingLife(ChosenFormat()); Refresh(); }
        }
        format.onValueChanged.AddListener(FormatChanged);
        variant.onValueChanged.AddListener(FormatChanged);
        Refresh();
    }
}
