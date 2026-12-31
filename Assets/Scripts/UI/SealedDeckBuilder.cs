using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

public sealed partial class SealedDeckBuilder : MonoBehaviour, IDeckTileActions
{
    private SealedPool pool;
    private DeckDefinition deck;
    private RectTransform root, main, library, mainGrid, poolGrid, ghost;
    private ScrollRect poolScroll;
    private DeckCardDetailsView inspector;
    private LimitedCardPreview cardPreview;
    private Text mainCount, poolCount, feedback, emptyPool, reserveHint;
    private GameObject emptyDeck;
    private Button done, clearMain;
    private DeckDefinition beforeClear;
    private Button spires, conspiracy;
    private string[] conspiracyPool;
    private InputField search;
    private Dropdown pack;
    private int packLayoutRevision = -1;
    private RectTransform filterPanel;
    private Button advanced, resetFilters;
    private readonly List<Button> colorButtons = new();
    private readonly List<Button> basicLandButtons = new();
    private Dropdown typeFilter, valueFilter, rarityFilter;
    private int colorMask;
    private InputField ruleWords;
    private string[] ruleTerms = Array.Empty<string>();
    private static readonly CardType[] FilterTypes = { CardType.None, CardType.Creature, CardType.Instant,
        CardType.Sorcery, CardType.Enchantment, CardType.Artifact, CardType.Planeswalker, CardType.Land,
        CardType.Battle, CardType.Kindred };
    private static readonly char[] FilterRarities = { default, 'C', 'U', 'R', 'M' };
    private int FilterCount => (colorMask == 0 ? 0 : 1) + (typeFilter.value > 0 ? 1 : 0)
        + (valueFilter.value > 0 ? 1 : 0) + (rarityFilter.value > 0 ? 1 : 0) + (ruleTerms.Length > 0 ? 1 : 0);
    private readonly Dictionary<string, CardDefinition> cards = new();
    private readonly Dictionary<string, int> opened = new();
    private readonly Dictionary<string, MainMenuCardTile> mainTiles = new(), poolTiles = new();
    private MainMenuCardTile selected, hovered;
    private CardDefinition inspected;
    private Action<DeckDefinition> commit;
    private Func<bool> valid;

    public static SealedDeckBuilder Show(SealedPool pool, DeckDefinition initial, string action,
        Action<DeckDefinition> commit, Func<bool> valid = null)
    {
        var db = CardDatabaseRepository.LoadAll();
        var keys = pool.opened.Concat(pool.BasicLands());
        if (pool.format == LimitedDraft.Commander)
            keys = keys.Append(CommanderDraft.Fallback(pool.SetAt(0)));
        if (initial != null) keys = keys.Concat(initial.cards.Concat(initial.sideboard).Select(e => e.PrintingKey));
        var definitions = keys.Distinct().ToDictionary(k => k,
            k => DeckRepository.ResolveCard(SealedPool.Entry(k), db) ?? throw new InvalidOperationException("本地缺少现开牌张 " + k));
        var canvas = ReplayWidgets.Canvas("SealedDeckBuilder", 740);
        var ui = canvas.gameObject.AddComponent<SealedDeckBuilder>();
        ui.pool = pool;
        ui.commit = commit;
        ui.valid = valid;
        foreach (var pair in definitions) ui.cards.Add(pair.Key, pair.Value);
        foreach (string key in pool.opened) ui.opened[key] = ui.opened.TryGetValue(key, out int n) ? n + 1 : 1;
        ui.deck = initial == null ? pool.Build(Array.Empty<string>()) : JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(initial));
        ui.conspiracyPool = pool.opened.Where(DraftConspiracies.IsCard).ToArray();
        ui.DrawLayout(canvas, action);
        ui.Refresh();
        ui.Inspect(ui.cards[(ui.deck.cards.FirstOrDefault()?.PrintingKey) ?? pool.opened.FirstOrDefault() ?? pool.BasicLands()[0]]);
        if (!GamePreferences.Ready) GamePreferences.Changed += ui.RefreshLoadedCardText;
        return ui;
    }

    private void Close() { gameObject.SetActive(false); Destroy(gameObject); }
    private void Update() { if (valid != null && !valid()) Close(); }
    private void LateUpdate()
    {
        if (pack != null && packLayoutRevision != GamePreferences.Revision) LayoutPoolControls();
    }
    private void OnDestroy()
    {
        GamePreferences.Changed -= RefreshLoadedCardText;
        inspector?.Dispose();
    }

    private void RefreshLoadedCardText()
    {
        if (!GamePreferences.Ready) return;
        GamePreferences.Changed -= RefreshLoadedCardText;
        var lands = pool.BasicLands();
        for (int i = 0; i < lands.Length; i++)
            basicLandButtons[i].GetComponentInChildren<Text>().text = "＋ " + GamePreferences.CardName(cards[lands[i]]);
        cardPreview.RefreshText();
        if (IsCommanderDraft) RefreshCommanders();
        RefreshPool();
    }

    private static Button Tool(Transform parent, string label, float x, float y, float width, Action click, bool primary = false)
    {
        var button = ReplayWidgets.Button(parent, label, x, y, width, click, primary);
        MenuVisualTheme.StyleDeckTool(button, primary);
        button.GetComponent<RectTransform>().sizeDelta = new Vector2(width, 44);
        return button;
    }

    private static RectTransform Section(Transform parent, string name, float x, float width, Color accent)
    {
        var panel = ReplayWidgets.Panel(parent, name, x, -26, width, 940, MenuVisualTheme.ArchivePanel);
        MenuVisualTheme.StyleArchiveSection(panel.GetComponent<Image>(), accent);
        return panel;
    }

    private static Text Heading(Transform parent, string title, float x, float width, Color accent)
    {
        var label = ReplayWidgets.Label(parent, title, x, 435, width, 46, 29);
        label.color = accent;
        MenuTypography.Use(label, MenuTypography.Face.Heading);
        return label;
    }

    private void DrawLayout(Canvas canvas, string action)
    {
        canvas.GetComponent<CanvasScaler>().screenMatchMode = CanvasScaler.ScreenMatchMode.Expand;
        var background = ReplayWidgets.Panel(canvas.transform, "Background", 0, 0, 0, 0, MenuVisualTheme.Ink);
        background.anchorMin = Vector2.zero; background.anchorMax = Vector2.one;
        MenuVisualTheme.Background(background, MenuThemeArtwork.Role.Deck, .55f);
        root = ReplayWidgets.Rect(canvas.transform, "SealedPage", 0, 0, 1872, 1032);
        MenuTypography.Scope(root);
        Tool(root, "返回", -881, 482, 110, Close);
        string heading = SealedPool.Title(pool.format, pool.boosterSets, pool.draftDoublePick);
        var title = ReplayWidgets.Label(root, heading, -490, 482, 640, 58, 34);
        title.resizeTextForBestFit = true;
        title.resizeTextMinSize = 22;
        title.resizeTextMaxSize = 34;
        MenuTypography.Use(title, MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(title);
        if (conspiracyPool.Length > 0)
        {
            conspiracy = Tool(root, "诡局牌", 0, 482, 256,
                () => new DraftConspiracyPicker(transform, deck, cards, conspiracyPool, pool.BasicLands(), Refresh));
            conspiracy.name = "DraftConspiracies";
        }
        spires = Tool(root, "隐密尖峰选色", 272, 482, 252, () => SpiresDialog.Show(transform, deck, Refresh, true));
        clearMain = Tool(root, "清空主牌", 494, 482, 152, ToggleClearMain);
        Tool(root, "自动组牌", 664, 482, 152, () => {
            deck = IsCommanderDraft && DeckCommander.Has(deck)
                ? CommanderDraft.Suggest(pool, deck.commanders.Select(e => e.PrintingKey).ToArray(), deck.commanderColors)
                : pool.Suggest();
            Refresh();
        });
        done = Tool(root, action, 847, 482, 178, Submit, true);

        var left = Section(root, "Inspector", -761, 350, MenuVisualTheme.Stone);
        Heading(left, "卡牌详情", 0, 316, MenuVisualTheme.ArchivePaper);
        var preview = ReplayWidgets.Panel(left, "Preview", 0, 212, 273, 382, Color.white).GetComponent<Image>();
        preview.preserveAspect = true;
        preview.raycastTarget = false;
        ReplayWidgets.VerticalScroll(left, "Details", 0, -226, 326, 464, out var detailContent);
        detailContent.sizeDelta = Vector2.zero;
        inspector = new DeckCardDetailsView(ReplayWidgets.Label(detailContent, "", 0, 0, 0, 0));
        cardPreview = new LimitedCardPreview(preview,inspector,left,99,435);

        main = Section(root, "SealedMain", -99, 946, MenuVisualTheme.MainAccent);
        mainCount = Heading(main, "", -226, 450, MenuVisualTheme.MainAccent);
        feedback = ReplayWidgets.Label(main, "至少 40 张", 198, 435, 500, 40, 20, TextAnchor.MiddleRight);
        feedback.color = MenuVisualTheme.Stone;
        float commandHeight = IsCommanderDraft ? 62 : 0;
        if (IsCommanderDraft) DrawCommanderBar();
        AddGrid(main, "MainCards", 17 - commandHeight / 2, 920, 786 - commandHeight, 5, out mainGrid);
        emptyDeck = ReplayWidgets.Rect(main, "EmptyDeck", 0, 42, 740, 140).gameObject;
        var prompt = ReplayWidgets.Label(emptyDeck.transform, "从右侧备牌拖入第一张牌", 0, 20, 720, 48, 25, TextAnchor.MiddleCenter);
        prompt.color = MenuVisualTheme.ArchivePaper;
        ReplayWidgets.Label(emptyDeck.transform, "也可以点选卡牌，用 ＋ 加入主牌", 0, -20, 720, 38, 18, TextAnchor.MiddleCenter).color = MenuVisualTheme.Stone;
        ReplayWidgets.Label(main, "补充基本地", -350, -422, 190, 44, 21).color = MenuVisualTheme.Stone;
        string[] basics = pool.BasicLands();
        for (int i = 0; i < basics.Length; i++) {
            string key = basics[i];
            basicLandButtons.Add(Tool(main, "＋ " + GamePreferences.CardName(cards[key]), -185 + i * 138, -422, 126,
                () => { Move(key, 1); if (mainTiles.TryGetValue(key, out var tile)) Select(tile); }));
        }

        library = Section(root, "SealedPool", 662, 548, MenuVisualTheme.SideAccent);
        poolCount = Heading(library, "", -184, 146, MenuVisualTheme.SideAccent);
        bool drafted = LimitedDraft.IsDraft(pool.format);
        string unit = LimitedDraft.IsRochester(pool.format) ? "轮" : "包";
        var filters = new List<string> { drafted ? "全部抓牌" : "全部六包" };
        filters.AddRange(Enumerable.Range(1, drafted ? LimitedDraft.Rounds : SealedPool.Packs).Select(i =>
            LimitedDraft.IsCube(pool.format) ? $"第 {i} {unit}" : $"第 {i} {unit} · {SealedEditionPicker.Caption(pool.SetAt(i - 1))}"));
        if (IsCommanderDraft) filters.Add("符合主将标识色");
        pack = OnlineLobbyPanel.AddDropdown(library, "PackFilter", new Vector2(0, 383), new Vector2(510, 46),
            GamePreferences.Font ?? Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"), filters);
        MenuVisualTheme.StyleArchiveDropdown(pack);
        pack.template.gameObject.AddComponent<SealedPackListLayout>();
        foreach (var label in new[] { pack.captionText, pack.itemText }) {
            label.GetComponent<PreferenceText>().wrapDropdownText = true;
            PreferenceText.SetSize(label, 22);
        }
        search = ReplayWidgets.Input(library, "", 6, 435, 222);
        var placeholder = ReplayWidgets.Label(search.transform, "牌名或规则文字", 0, 0, 204, 44, 19);
        placeholder.color = MenuVisualTheme.Stone;
        search.placeholder = placeholder;
        MenuVisualTheme.StyleSearchInput(search);
        advanced = Tool(library, "高级搜索", 190, 435, 130, ToggleFilters);
        poolScroll = AddGrid(library, "PoolCards", -51, 526, 722, 3, out poolGrid);
        reserveHint = ReplayWidgets.Label(library, "", 0, -438, 510, 40, 17);
        reserveHint.color = MenuVisualTheme.Stone;
        emptyPool = ReplayWidgets.Label(library, "没有符合条件的牌", 0, 40, 480, 54, 22, TextAnchor.MiddleCenter);
        BuildFilters();
        LayoutPoolControls();
        pack.onValueChanged.AddListener(_ => { LayoutPoolControls(); FilterChanged(); });
        search.onValueChanged.AddListener(_ => FilterChanged());
    }

    private void BuildFilters()
    {
        filterPanel = ReplayWidgets.Panel(library, "AdvancedFilters", 0, 184, 512, 246, MenuVisualTheme.Recess);
        ReplayWidgets.Label(filterPanel, "颜色", -208, 89, 72, 38, 18).color = MenuVisualTheme.Stone;
        string[] colors = { "白", "蓝", "黑", "红", "绿", "无色" };
        for (int i = 0; i < colors.Length; i++) {
            int bit = 1 << i;
            var button = Tool(filterPanel, colors[i], -135 + i * 68, 89, 60, () => {
                colorMask ^= bit;
                FilterChanged();
            });
            button.GetComponent<RectTransform>().sizeDelta = new Vector2(60, 38);
            colorButtons.Add(button);
        }
        Dropdown Field(string id, string caption, int x, params string[] options)
        {
            ReplayWidgets.Label(filterPanel, caption, x, 39, 150, 28, 16).color = MenuVisualTheme.Stone;
            var dropdown = OnlineLobbyPanel.AddDropdown(filterPanel, id, new Vector2(x, 4), new Vector2(150, 40),
                search.textComponent.font, options.ToList());
            MenuVisualTheme.StyleArchiveDropdown(dropdown);
            dropdown.onValueChanged.AddListener(_ => FilterChanged());
            return dropdown;
        }
        typeFilter = Field("TypeFilter", "牌张类别", -165, FilterTypes.Select(type =>
            type == CardType.None ? "不限" : CardTypeText.Term(type.ToString())).ToArray());
        valueFilter = Field("ManaValueFilter", "法术力值", 0, "不限", "0", "1", "2", "3", "4", "5", "6", "7 及以上");
        rarityFilter = Field("RarityFilter", "稀有度", 165, "不限", "普通", "非普通", "稀有", "秘稀");

        ReplayWidgets.Label(filterPanel, "规则文字 / 关键词", -78, -42, 324, 28, 16).color = MenuVisualTheme.Stone;
        ruleWords = ReplayWidgets.Input(filterPanel, "", -59, -85, 362);
        ruleWords.name = "RuleWords";
        var hint = ReplayWidgets.Label(ruleWords.transform, "例如：飞行、抓一张牌", 0, 0, 336, 38, 17);
        hint.color = MenuVisualTheme.Stone;
        ruleWords.placeholder = hint;
        MenuVisualTheme.StyleSearchInput(ruleWords);
        ruleWords.onValueChanged.AddListener(value => {
            ruleTerms = value.Split(new[] { ' ', '，', '、', ',' }, StringSplitOptions.RemoveEmptyEntries);
            FilterChanged();
        });
        resetFilters = Tool(filterPanel, "重置", 189, -85, 102, () => {
            colorMask = 0;
            ruleWords.SetTextWithoutNotify("");
            ruleTerms = Array.Empty<string>();
            foreach (var field in new[] { typeFilter, valueFilter, rarityFilter }) field.SetValueWithoutNotify(0);
            FilterChanged();
        });
        filterPanel.gameObject.SetActive(false);
    }

    private void ToggleFilters()
    {
        filterPanel.gameObject.SetActive(!filterPanel.gameObject.activeSelf);
        LayoutPoolControls();
    }

    private void LayoutPoolControls()
    {
        packLayoutRevision = GamePreferences.Revision;
        var field = (RectTransform)pack.transform;
        var option = pack.options[pack.value];
        float height = SealedPackListLayout.LayoutTitle(pack.captionText, option.text);
        option.text = pack.captionText.text;
        field.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, height);
        field.anchoredPosition = new Vector2(0, 406 - height / 2);
        float top = 406 - height - 8;
        filterPanel.anchoredPosition = new Vector2(0, top - filterPanel.rect.height / 2);
        if (filterPanel.gameObject.activeSelf) top -= filterPanel.rect.height + 10;
        var rect = (RectTransform)poolScroll.transform;
        rect.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, top + 412);
        rect.anchoredPosition = new Vector2(0, (top - 412) / 2);
    }

    private bool MatchesFilters(CardDefinition card)
    {
        var metadata = CardSearchMetadata.Get(card);
        int colors = metadata?.colors ?? (int)card.GetColors();
        if (colorMask != 0 && (colorMask & (colors == 0 ? 32 : colors)) == 0) return false;
        if (typeFilter.value > 0 && !card.HasType(FilterTypes[typeFilter.value])) return false;
        if (valueFilter.value > 0 && Mathf.Min(7, metadata?.manaValue ?? card.GetManaCost().Total) != valueFilter.value - 1) return false;
        if (ruleTerms.Length > 0) {
            var rules = GamePreferences.CardRules(card) ?? "";
            if (ruleTerms.Any(t => rules.IndexOf(t, StringComparison.OrdinalIgnoreCase) < 0 &&
                (card.description ?? "").IndexOf(t, StringComparison.OrdinalIgnoreCase) < 0)) return false;
        }
        return rarityFilter.value == 0 || pool.RarityOf(card.PrintingKey) == FilterRarities[rarityFilter.value];
    }

    private static ScrollRect AddGrid(RectTransform parent, string name, float y, float width, float height,
        int columns, out RectTransform content)
    {
        var scroll = ReplayWidgets.VerticalScroll(parent, name, 0, y, width, height, out content);
        content.sizeDelta = Vector2.zero;
        var grid = content.gameObject.AddComponent<GridLayoutGroup>();
        grid.constraint = GridLayoutGroup.Constraint.FixedColumnCount;
        grid.constraintCount = columns;
        grid.spacing = new Vector2(8, 10);
        grid.padding = new RectOffset(8, 8, 10, 10);
        float cardWidth = Mathf.Floor((width - 20 - grid.padding.horizontal - grid.spacing.x * (columns - 1)) / columns);
        grid.cellSize = new Vector2(cardWidth, Mathf.Round(cardWidth * 1.4f));
        content.gameObject.AddComponent<ContentSizeFitter>().verticalFit = ContentSizeFitter.FitMode.PreferredSize;
        return scroll;
    }

    private void FilterChanged()
    {
        for (int i = 0; i < colorButtons.Count; i++)
            MenuVisualTheme.StyleDeckTool(colorButtons[i], (colorMask & (1 << i)) != 0);
        MenuVisualTheme.StyleSearchButton(advanced, FilterCount != 0);
        advanced.GetComponentInChildren<Text>().text = FilterCount == 0 ? "高级搜索" :
            DeckCompanion.Text("已筛选","Filtered","絞込中")+" · "+FilterCount;
        RefreshPool();
        poolScroll.StopMovement();
        poolScroll.verticalNormalizedPosition = 1;
    }

    private void Submit()
    {
        if (valid != null && !valid()) { Close(); return; }
        if (!SpiresChoices.Valid(deck, out _)) { SpiresDialog.Show(transform, deck, Refresh, true); return; }
        if (!pool.Accepts(deck, out string error)) { feedback.text = error; return; }
        var eligible = DraftRegistration.Creatures(deck);
        if (eligible.Length >= 3) { ChooseExiles(eligible); return; }
        CommitDeck();
    }

    private void CommitDeck()
    {
        if (valid != null && !valid()) { Close(); return; }
        if (!pool.Accepts(deck, out string error)) { feedback.text = error; return; }
        try { commit(deck); Close(); }
        catch (Exception ex) { feedback.text = ex.Message; }
    }

    // Work on individual copies. Cancel leaves the previous registration intact.
    private void ChooseExiles(string[] eligible)
    {
        var shade = ReplayWidgets.Panel(transform, "ChimeraChoice", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        var panel = ReplayWidgets.Panel(shade, "Sheet", 0, 0, 990, 610, MenuVisualTheme.Recess);
        var title = ReplayWidgets.Label(panel, "无常盖美拉", 0, 0, 920, 60, 30);
        MenuVisualTheme.StyleDeckDialogSurface(panel, title);
        ReplayWidgets.Label(panel, "从备牌中放逐至少三张生物牌，供无常盖美拉随机复制。", 0, 186, 918, 48, 22);
        var status = ReplayWidgets.Label(panel, "", 0, -147, 900, 44, 22, TextAnchor.MiddleCenter);
        var saved = (deck.draftSetup.chimera ?? Array.Empty<string>()).ToList();
        var selected = eligible.Select(saved.Remove).ToArray();
        int page = 0;
        const int size = 10;
        var rows = new Button[size];
        void SubmitChoice(bool reveal)
        {
            deck.draftSetup.chimera = reveal ? eligible.Where((_,i) => selected[i]).ToArray() : Array.Empty<string>();
            Destroy(shade.gameObject);
            CommitDeck();
        }
        Tool(panel, "返回组牌", -364, -245, 178, () => Destroy(shade.gameObject));
        Tool(panel, "不展示", 122, -245, 158, () => SubmitChoice(false));
        var ok = Tool(panel, "展示并放逐", 337, -245, 236, () => SubmitChoice(true), true);
        Button prev = null, next = null;
        prev = Tool(panel, "上一页", -353, -147, 160, () => { page--; Draw(); });
        next = Tool(panel, "下一页", 353, -147, 160, () => { page++; Draw(); });
        for (int i = 0; i < size; i++) {
            int slot = i;
            rows[i] = Tool(panel, "", i%2 == 0 ? -233 : 233, 122 - 54*(i/2), 446, () => {
                int index = page*size + slot;
                selected[index] = !selected[index];
                Draw();
            });
        }
        void Draw()
        {
            int count = selected.Count(p => p);
            ok.interactable = count >= 3;
            prev.gameObject.SetActive(eligible.Length > size);
            next.gameObject.SetActive(eligible.Length > size);
            prev.interactable = page > 0;
            next.interactable = (page+1)*size < eligible.Length;
            status.text = "已选 " + count + " 张" + (eligible.Length <= size ? "" : $"　·　第 {page+1} / {(eligible.Length+size-1)/size} 页");
            for (int i=0; i<size; i++) {
                int index = page*size + i;
                rows[i].gameObject.SetActive(index < eligible.Length);
                if (index >= eligible.Length) continue;
                MenuVisualTheme.StyleDeckTool(rows[i], selected[index]);
                var text = rows[i].GetComponentInChildren<Text>();
                text.text = (selected[index] ? "√ " : "") + GamePreferences.CardName(cards[eligible[index]]);
                text.resizeTextForBestFit = true;
                text.resizeTextMinSize = 16;
                text.resizeTextMaxSize = 23;
            }
        }
        Draw();
    }

    private int MainCopies(string key) => deck.cards.Find(e => e.PrintingKey == key)?.count ?? 0;
    private bool CanAdd(string key, int current)
    {
        if (!IsCommanderDraft) return pool.IsBasic(key) || current < opened[key];
        return MatchesCommander(key) && (pool.IsBasic(key) ||
            deck.sideboard.Any(e => e.PrintingKey == key && e.count > 0));
    }

    private void ToggleClearMain()
    {
        if (beforeClear != null) {
            deck = beforeClear;
            Refresh();
            return;
        }
        if (deck.cards.Count == 0) return;
        // Start from the actual pool so added basic lands don't become extra picks.
        var previous = deck;
        deck = IsCommanderDraft
            ? CommanderDraft.Build(pool, Array.Empty<string>(), previous.commanders.Select(e => e.PrintingKey), previous.commanderColors)
            : pool.Build(Array.Empty<string>());
        if (previous.draftSetup != null) {
            deck.draftSetup = previous.draftSetup.Copy();
            deck.draftSetup.chimera = Array.Empty<string>();
        }
        Refresh(previous);
    }

    private void Refresh() => Refresh(null);

    private void Refresh(DeckDefinition undoClear)
    {
        int count = deck.cards.Sum(e => e.count);
        beforeClear = undoClear;
        clearMain.interactable = count > 0 || beforeClear != null;
        clearMain.GetComponentInChildren<Text>().text = beforeClear == null ? "清空主牌" : "撤销清空";
        mainCount.text = $"主牌  {count}";
        int copies = SpiresChoices.Count(deck.cards);
        spires.gameObject.SetActive(copies > 0);
        if (copies > 0)
            spires.GetComponentInChildren<Text>().text = SpiresChoices.Valid(deck, out _)
                ? "隐密尖峰 · " + (copies == 1 ? SpiresDialog.Names(deck.crypticSpiresColors.Substring(0, 2)) : "修改选色")
                : "隐密尖峰 · 待选色";
        if (conspiracy != null)
            conspiracy.GetComponentInChildren<Text>().text = $"诡局牌 · {deck.draftSetup?.agendas?.Length ?? 0} / {conspiracyPool.Length}";
        int minimum = DraftConspiracies.Minimum(deck);
        done.interactable = count >= minimum;
        feedback.text = count < minimum ? $"至少 {minimum} 张 · 还差 {minimum - count} 张" : $"至少 {minimum} 张";
        if (IsCommanderDraft) RefreshCommanders();
        emptyDeck.SetActive(count == 0);
        SyncTiles(mainGrid, mainTiles, deck.cards, MainMenuCardTileZone.MainDeck);
        RefreshPool();
        if (selected != null) ShowControls(selected);
    }

    private void RefreshPool()
    {
        int remaining = deck.sideboard.Sum(e => e.count);
        poolCount.text = $"备牌  {remaining}";
        var contents = deck.sideboard.AsEnumerable();
        if (IsCommanderDraft && pack.value > LimitedDraft.Rounds)
            contents = contents.Where(e => MatchesCommander(e.PrintingKey));
        else if (pack.value > 0) {
            var packCounts = pool.PackAt(pack.value - 1)
                .GroupBy(k => k).ToDictionary(g => g.Key, g => g.Count());
            contents = contents.Where(e => packCounts.ContainsKey(e.PrintingKey))
                .Select(e => SealedPool.Entry(e.PrintingKey, Math.Min(e.count, packCounts[e.PrintingKey])));
        }
        string query = search.text.Trim();
        var aliases = CardSearchAliases.Resolve(query);
        bool Matches(string value) => value?.IndexOf(query, StringComparison.OrdinalIgnoreCase) >= 0;
        var entries = new List<DeckEntry>();
        foreach (var entry in contents) {
            var card = cards[entry.PrintingKey];
            if (!MatchesFilters(card)) continue;
            if (aliases != null ? card.customContent || !aliases.Contains(card.cardName) :
                query.Length > 0 && !Matches(GamePreferences.CardName(card)) && !Matches(card.cardName) &&
                !Matches(GamePreferences.CardRules(card))) continue;
            entries.Add(entry);
        }
        SyncTiles(poolGrid, poolTiles, entries, MainMenuCardTileZone.Sideboard);
        resetFilters.interactable = FilterCount > 0;
        string hint = pack.value > 0 || query.Length > 0 || FilterCount > 0
            ? $"显示 {entries.Sum(e => e.count)} / {remaining} 张" : "未进主牌的牌即为备牌";
        reserveHint.text = hint + "　·　＋ 加入主牌，− 移回备牌";
        if (IsCommanderDraft && DeckCommander.Has(deck))
            reserveHint.text = $"显示 {entries.Sum(e => e.count)} / {remaining} 张　·　超出标识色的牌不能加入主牌";
        emptyPool.text = remaining == 0 ? "备牌区为空" : "没有符合条件的牌";
        emptyPool.gameObject.SetActive(entries.Count == 0);
    }

    private void SyncTiles(RectTransform grid, Dictionary<string, MainMenuCardTile> tiles,
        List<DeckEntry> entries, MainMenuCardTileZone zone)
    {
        var live = new HashSet<string>(entries.Select(e => e.PrintingKey));
        foreach (string key in tiles.Keys.Where(k => !live.Contains(k)).ToArray()) {
            var tile = tiles[key];
            if (selected == tile) selected = null;
            tile.gameObject.SetActive(false);
            Destroy(tile.gameObject);
            tiles.Remove(key);
        }
        for (int i = 0; i < entries.Count; i++) {
            var entry = entries[i];
            if (!tiles.TryGetValue(entry.PrintingKey, out var tile)) {
                tile = MainMenuController.CreateDeckTileFace(grid, cards[entry.PrintingKey], entry.count, zone, this, true);
                tiles.Add(entry.PrintingKey, tile);
            }
            if (tile.transform.GetSiblingIndex() != i) tile.transform.SetSiblingIndex(i);
            tile.SetCount(entry.count);
        }
    }

    private void Move(string key, int delta)
    {
        int before = MainCopies(key);
        if (delta > 0 && IsCommanderDraft && !MatchesCommander(key)) {
            feedback.text = "这张牌超出了主将的标识色";
            return;
        }
        if (delta > 0 ? !CanAdd(key, before) : before == 0) return;
        bool circling = SpiresChoices.IsSpires(key);
        if (circling && before > 0)
            SpiresChoices.Resize(deck, deck.cards.Find(e => e.PrintingKey == key), false, delta);
        SealedPool.Change(deck.cards, key, delta);
        opened.TryGetValue(key, out int available);
        int side = deck.sideboard.Find(e => e.PrintingKey == key)?.count ?? 0;
        if (delta > 0 && side > 0) SealedPool.Change(deck.sideboard, key, -1);
        if (delta < 0 && before + side <= available) SealedPool.Change(deck.sideboard, key, 1);
        if (deck.draftSetup?.chimera?.Length > 0 && !DraftRegistration.Accepts(pool.draftSetup, deck))
            deck.draftSetup.chimera = Array.Empty<string>();
        DeckCopyOrder.Synchronize(deck);
        Refresh();
        if (circling && delta > 0) SpiresDialog.Show(transform, deck, Refresh, true);
    }

    private void Inspect(CardDefinition card)
    {
        if (inspected == card) return;
        inspected = card;
        cardPreview.Show(card);
    }

    public void BeginCardHover(MainMenuCardTile tile)
    {
        if (ghost != null || selected != null) return;
        hovered = tile;
        tile.SetHighlighted(true);
        Inspect(tile.Card);
    }

    public void EndCardHover(MainMenuCardTile tile)
    {
        if (hovered != tile) return;
        hovered = null;
        if (tile != selected) tile.SetHighlighted(false);
    }

    public void OnCardTileSelected(MainMenuCardTile tile)
    {
        if (selected == tile && tile.QuantityControlsVisible) {
            selected = null;
            tile.SetQuantityControls(false, 0, false);
            tile.SetHighlighted(hovered == tile);
            return;
        }
        Select(tile);
    }

    private void Select(MainMenuCardTile tile)
    {
        if (selected != null && selected != tile) {
            selected.SetQuantityControls(false, 0, false);
            selected.SetHighlighted(false);
        }
        selected = tile;
        Inspect(tile.Card);
        ShowControls(tile);
    }

    private void ShowControls(MainMenuCardTile tile)
    {
        int current = MainCopies(tile.Card.PrintingKey);
        tile.SetQuantityControls(true, current, CanAdd(tile.Card.PrintingKey, current));
        tile.SetHighlighted(true);
    }

    public void ChangeCardQuantity(MainMenuCardTile tile, int delta) => Move(tile.Card.PrintingKey, delta);

    public void BeginCardDrag(MainMenuCardTile tile, PointerEventData eventData)
    {
        if (ghost != null) return;
        Inspect(tile.Card);
        ghost = ReplayWidgets.Panel(root, "DraggedCard", 0, 0, 126, 176, Color.white);
        var face = ghost.GetComponent<Image>();
        MainMenuController.BindTileArt(face, tile.Card);
        face.preserveAspect = true;
        ghost.gameObject.AddComponent<CanvasGroup>().blocksRaycasts = false;
        UpdateCardDrag(eventData);
    }

    public void UpdateCardDrag(PointerEventData eventData)
    {
        if (ghost != null && RectTransformUtility.ScreenPointToLocalPointInRectangle(root, eventData.position,
            eventData.pressEventCamera, out var point)) ghost.anchoredPosition = point;
    }

    public void EndCardDrag(MainMenuCardTile tile, PointerEventData eventData)
    {
        if (ghost == null) return;
        Destroy(ghost.gameObject);
        ghost = null;
        bool adding = tile.Zone == MainMenuCardTileZone.Sideboard;
        if (RectTransformUtility.RectangleContainsScreenPoint(adding ? main : library, eventData.position, eventData.pressEventCamera))
            Move(tile.Card.PrintingKey, adding ? 1 : -1);
    }
}

// uGUI initially positions dropdown options using the template's fixed height.
// Measure the populated popup so only wrapped names take a second line.
internal sealed class SealedPackListLayout : MonoBehaviour
{
    private int revision = -1;

    internal static float LayoutTitle(Text label, string title)
    {
        title = title.Replace("\n", "");
        var settings = label.GetGenerationSettings(Vector2.zero);
        float available = label.rectTransform.rect.width * label.pixelsPerUnit;
        float Width(string line) => label.cachedTextGeneratorForLayout.GetPreferredWidth(line, settings);
        if (available > 0 && Width(title) > available) {
            // Legacy Text treats unspaced Chinese as a word. Fit one glyph at a time,
            // keeping Latin set codes and numbers together.
            var lines = new List<string>();
            int start = 0;
            for (int i = 0; i < title.Length;) {
                int end = i + 1;
                if (title[i] < 128 && char.IsLetterOrDigit(title[i]))
                    while (end < title.Length && title[end] < 128 && char.IsLetterOrDigit(title[end])) end++;
                if (i > start && title[i] != ' ' && Width(title.Substring(start, end - start)) > available) {
                    lines.Add(title.Substring(start, i - start));
                    start = i;
                }
                i = end;
            }
            lines.Add(title.Substring(start));
            title = string.Join("\n", lines);
        }
        label.text = title;
        return Mathf.Max(42, Mathf.Ceil(label.preferredHeight) + 8);
    }

    private void LateUpdate()
    {
        if (revision == GamePreferences.Revision) return;
        revision = GamePreferences.Revision;
        var content = GetComponent<ScrollRect>().content;
        float top = 0;
        foreach (RectTransform row in content) {
            if (!row.gameObject.activeSelf) continue;
            var label = row.Find("Item Label").GetComponent<Text>();
            float height = LayoutTitle(label, label.text);
            row.anchorMin = Vector2.up;
            row.anchorMax = Vector2.one;
            row.pivot = new Vector2(.5f, 1);
            row.sizeDelta = new Vector2(0, height);
            row.anchoredPosition = new Vector2(0, -top);
            top += height;
        }
        content.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, top);
        ((RectTransform)transform).SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, Mathf.Min(top, 616));
        content.anchoredPosition = Vector2.zero;
    }
}

// The art and rules share the same face index in both Limited inspectors.
internal sealed class LimitedCardPreview
{
    private readonly Image image;
    private readonly DeckCardDetailsView rules;
    private readonly Button flip;
    private readonly Text missing;
    private readonly List<int> faces = new();
    private CardDefinition card;
    private int position;

    internal LimitedCardPreview(Image image, DeckCardDetailsView rules, Transform toolbar,float x,float y)
    {
        this.image=image;
        this.rules=rules;
        missing=ReplayWidgets.Label(image.transform,"此面暂无卡图",0,0,image.rectTransform.rect.width-16,68,22,TextAnchor.MiddleCenter);
        flip=ReplayWidgets.Button(toolbar,"查看背面",x,y,140,()=>{
            position=(position+1)%faces.Count;
            Render();
        });
        MenuVisualTheme.StyleDeckTool(flip);
        flip.gameObject.SetActive(false);
        missing.gameObject.SetActive(false);
    }

    internal void Show(CardDefinition value)
    {
        card=value;
        position=0;
        CardImageLibrary.CollectPreviewFaces(card,faces);
        flip.gameObject.SetActive(faces.Count>1);
        Render();
    }

    internal void RefreshText() => Render();

    private void Render()
    {
        int face=faces[position];
        var fallback=image.transform.Find("FallbackText");
        if(fallback!=null) fallback.gameObject.SetActive(false);
        bool loaded=CardImageLibrary.TryLoadFullCard(card,face,out var sprite);
        image.sprite=sprite;
        image.color=loaded ? Color.white : MenuVisualTheme.Ink;
        missing.gameObject.SetActive(!loaded && face!=0);
        if (!loaded && face==0) MainMenuController.BindTileArt(image,card);
        if(faces.Count>1) flip.GetComponentInChildren<Text>().text=faces.Count>2 ? "下一面" : position==0 ? "查看背面" : "查看正面";
        rules.Show(card,face,faces.Count>1);
    }
}
