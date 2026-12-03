using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

public sealed class SealedDeckBuilder : MonoBehaviour, IDeckTileActions
{
    private SealedPool pool;
    private DeckDefinition deck;
    private RectTransform root, main, library, mainGrid, poolGrid, ghost;
    private ScrollRect poolScroll;
    private DeckCardDetailsView inspector;
    private Image preview;
    private Text mainCount, poolCount, feedback, emptyPool, reserveHint;
    private GameObject emptyDeck;
    private Button done;
    private InputField search;
    private Dropdown pack;
    private RectTransform filterPanel;
    private Button advanced, resetFilters;
    private readonly List<Button> colorButtons = new();
    private Dropdown typeFilter, valueFilter, rarityFilter;
    private int colorMask;
    private InputField ruleWords;
    private string[] ruleTerms = Array.Empty<string>();
    private static readonly CardType[] FilterTypes = { CardType.None, CardType.Creature, CardType.Instant,
        CardType.Sorcery, CardType.Enchantment, CardType.Artifact, CardType.Planeswalker, CardType.Land };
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
        ui.DrawLayout(canvas, action);
        ui.Refresh();
        ui.Inspect(ui.cards[(ui.deck.cards.FirstOrDefault()?.PrintingKey) ?? pool.opened[0]]);
        return ui;
    }

    private void Close() { gameObject.SetActive(false); Destroy(gameObject); }
    private void Update() { if (valid != null && !valid()) Close(); }
    private void OnDestroy() => inspector?.Dispose();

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
        string heading = SealedPool.Title(pool.format, pool.boosterSets);
        var title = ReplayWidgets.Label(root, heading, -405, 482, 810, 58, 34);
        MenuTypography.Use(title, MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(title);
        Tool(root, "自动组牌", 664, 482, 152, () => { deck = pool.Suggest(); Refresh(); });
        done = Tool(root, action, 847, 482, 178, Submit, true);

        var left = Section(root, "Inspector", -761, 350, MenuVisualTheme.Stone);
        Heading(left, "卡牌详情", 0, 316, MenuVisualTheme.ArchivePaper);
        preview = ReplayWidgets.Panel(left, "Preview", 0, 212, 273, 382, Color.white).GetComponent<Image>();
        preview.preserveAspect = true;
        preview.raycastTarget = false;
        ReplayWidgets.VerticalScroll(left, "Details", 0, -226, 326, 464, out var detailContent);
        detailContent.sizeDelta = Vector2.zero;
        inspector = new DeckCardDetailsView(ReplayWidgets.Label(detailContent, "", 0, 0, 0, 0));

        main = Section(root, "SealedMain", -99, 946, MenuVisualTheme.MainAccent);
        mainCount = Heading(main, "", -226, 450, MenuVisualTheme.MainAccent);
        feedback = ReplayWidgets.Label(main, "至少 40 张", 198, 435, 500, 40, 20, TextAnchor.MiddleRight);
        feedback.color = MenuVisualTheme.Stone;
        AddGrid(main, "MainCards", 17, 920, 786, 5, out mainGrid);
        emptyDeck = ReplayWidgets.Rect(main, "EmptyDeck", 0, 42, 740, 140).gameObject;
        var prompt = ReplayWidgets.Label(emptyDeck.transform, "从右侧备牌拖入第一张牌", 0, 20, 720, 48, 25, TextAnchor.MiddleCenter);
        prompt.color = MenuVisualTheme.ArchivePaper;
        ReplayWidgets.Label(emptyDeck.transform, "也可以点选卡牌，用 ＋ 加入主牌", 0, -20, 720, 38, 18, TextAnchor.MiddleCenter).color = MenuVisualTheme.Stone;
        ReplayWidgets.Label(main, "补充基本地", -350, -422, 190, 44, 21).color = MenuVisualTheme.Stone;
        string[] basics = pool.BasicLands();
        for (int i = 0; i < basics.Length; i++) {
            string key = basics[i];
            Tool(main, "＋ " + GamePreferences.CardName(cards[key]), -185 + i * 138, -422, 126,
                () => { Move(key, 1); Select(mainTiles[key]); });
        }

        library = Section(root, "SealedPool", 662, 548, MenuVisualTheme.SideAccent);
        poolCount = Heading(library, "", -102, 310, MenuVisualTheme.SideAccent);
        var filters = new List<string> { "全部六包" };
        filters.AddRange(Enumerable.Range(1, SealedPool.Packs).Select(i => $"第 {i} 包 · {pool.SetAt(i - 1)}"));
        pack = OnlineLobbyPanel.AddDropdown(library, "PackFilter", new Vector2(162, 435), new Vector2(184, 42),
            GamePreferences.Font ?? Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf"), filters);
        MenuVisualTheme.StyleArchiveDropdown(pack);
        search = ReplayWidgets.Input(library, "", -80, 377, 352);
        var placeholder = ReplayWidgets.Label(search.transform, "搜索牌名或规则文字", 0, 0, 328, 44, 19);
        placeholder.color = MenuVisualTheme.Stone;
        search.placeholder = placeholder;
        MenuVisualTheme.StyleSearchInput(search);
        advanced = Tool(library, "高级搜索", 182, 377, 148, ToggleFilters);
        poolScroll = AddGrid(library, "PoolCards", -34, 526, 756, 3, out poolGrid);
        reserveHint = ReplayWidgets.Label(library, "", 0, -438, 510, 40, 17);
        reserveHint.color = MenuVisualTheme.Stone;
        emptyPool = ReplayWidgets.Label(library, "没有符合条件的牌", 0, 40, 480, 54, 22, TextAnchor.MiddleCenter);
        BuildFilters();
        pack.onValueChanged.AddListener(_ => FilterChanged());
        search.onValueChanged.AddListener(_ => FilterChanged());
    }

    private void BuildFilters()
    {
        filterPanel = ReplayWidgets.Panel(library, "AdvancedFilters", 0, 218, 512, 246, MenuVisualTheme.Recess);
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
        typeFilter = Field("TypeFilter", "牌张类别", -165, "不限", "生物", "瞬间", "法术", "结界", "神器", "鹏洛客", "地");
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
        bool show = !filterPanel.gameObject.activeSelf;
        filterPanel.gameObject.SetActive(show);
        var rect = (RectTransform)poolScroll.transform;
        float inset = show ? 256 : 0;
        rect.sizeDelta = new Vector2(rect.sizeDelta.x, 756 - inset);
        rect.anchoredPosition = new Vector2(0, -34 - inset / 2);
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
        advanced.GetComponentInChildren<Text>().text = FilterCount == 0 ? "高级搜索" : $"高级搜索 · {FilterCount}";
        RefreshPool();
        poolScroll.StopMovement();
        poolScroll.verticalNormalizedPosition = 1;
    }

    private void Submit()
    {
        if (valid != null && !valid()) { Close(); return; }
        if (!pool.Accepts(deck, out string error)) { feedback.text = error; return; }
        try { commit(deck); Close(); }
        catch (Exception ex) { feedback.text = ex.Message; }
    }

    private int MainCopies(string key) => deck.cards.Find(e => e.PrintingKey == key)?.count ?? 0;
    private bool CanAdd(string key, int current) => pool.IsBasic(key) || current < opened[key];

    private void Refresh()
    {
        int count = deck.cards.Sum(e => e.count);
        mainCount.text = $"主牌  {count}";
        done.interactable = count >= SealedPool.Minimum;
        feedback.text = count < SealedPool.Minimum ? $"至少 40 张 · 还差 {SealedPool.Minimum - count} 张" : "至少 40 张";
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
        if (pack.value > 0) {
            var packCounts = pool.PackAt(pack.value - 1)
                .GroupBy(k => k).ToDictionary(g => g.Key, g => g.Count());
            contents = contents.Where(e => packCounts.ContainsKey(e.PrintingKey))
                .Select(e => SealedPool.Entry(e.PrintingKey, Math.Min(e.count, packCounts[e.PrintingKey])));
        }
        string query = search.text.Trim();
        bool Matches(string value) => value?.IndexOf(query, StringComparison.OrdinalIgnoreCase) >= 0;
        var entries = new List<DeckEntry>();
        foreach (var entry in contents) {
            var card = cards[entry.PrintingKey];
            if (!MatchesFilters(card)) continue;
            if (query.Length > 0 && !Matches(GamePreferences.CardName(card)) && !Matches(card.cardName) &&
                !Matches(GamePreferences.CardRules(card))) continue;
            entries.Add(entry);
        }
        SyncTiles(poolGrid, poolTiles, entries, MainMenuCardTileZone.Sideboard);
        resetFilters.interactable = FilterCount > 0;
        string hint = pack.value > 0 || query.Length > 0 || FilterCount > 0
            ? $"显示 {entries.Sum(e => e.count)} / {remaining} 张" : "未进主牌的牌即为备牌";
        reserveHint.text = hint + "　·　＋ 加入主牌，− 移回备牌";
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
        if (delta > 0 ? !CanAdd(key, before) : before == 0) return;
        SealedPool.Change(deck.cards, key, delta);
        opened.TryGetValue(key, out int available);
        int side = deck.sideboard.Find(e => e.PrintingKey == key)?.count ?? 0;
        if (delta > 0 && side > 0) SealedPool.Change(deck.sideboard, key, -1);
        if (delta < 0 && before + side <= available) SealedPool.Change(deck.sideboard, key, 1);
        DeckCopyOrder.Synchronize(deck);
        Refresh();
    }

    private void Inspect(CardDefinition card)
    {
        if (inspected == card) return;
        inspected = card;
        if (CardImageLibrary.TryLoadFullCard(card, out var sprite)) {
            preview.sprite = sprite;
            preview.color = Color.white;
            var fallback = preview.transform.Find("FallbackText");
            if (fallback != null) fallback.gameObject.SetActive(false);
        } else MainMenuController.BindTileArt(preview, card);
        inspector.Show(card);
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
