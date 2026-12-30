using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

// Read-only reference for the communal deck registered by BridgeMatchFormat.communalPlanes.
public sealed class PlanarDeckBrowser : MonoBehaviour
{
    internal static readonly string[] Names = {
        "Tazeem", "Celestine Reef", "Horizon Boughs", "Mirrored Depths", "Tember City",
        "Academy at Tolaria West", "Fields of Summer", "The Fourth Sphere", "Glimmervoid Basin",
        "Goldmeadow", "The Great Forest", "Grixis", "The Hippodrome", "Immersturm",
        "Isle of Vesuva", "Izzet Steam Maze", "The Aether Flues", "Krosa", "Lethe Lake",
        "Llanowar", "The Maelstrom", "Minamo", "Murasa", "Naar Isle", "Naya", "Otaria",
        "Panopticon", "Agyrem", "Pools of Becoming", "Raven's Run", "Sanctum of Serra",
        "Sea of Sand", "Shiv", "Skybreen", "Sokenzan", "Stronghold Furnace", "Chaotic Aether",
        "Mutual Epiphany", "Planewide Disaster", "Spatial Merging"
    };

    internal static string EntryLabel => DeckCompanion.Text("时空牌表", "Planar deck", "次元デッキ");
    static PlanarDeckBrowser active;
    Transform owner;
    Text title, type;
    TMPro.TextMeshProUGUI rules;
    Image art;
    ScrollRect ruleScroll;
    RectTransform ruleContent;
    readonly Dictionary<string, Button> rows = new();
    Dictionary<string, CardDefinition> cards;
    string selected;
    RectTransform cardPage, modePage;
    Button modeButton;
    Text heading;

    static string ModeLabel => DeckCompanion.Text("玩法规则","How to play","遊び方");

    public static void Show(Transform source, string initial = null)
    {
        if (!Application.isPlaying) return;
        if (active != null) active.Close();
        var canvas = ReplayWidgets.Canvas("PlanarDeckBrowser", 20000);
        active = canvas.gameObject.AddComponent<PlanarDeckBrowser>();
        active.owner = source;
        active.Build(initial);
    }

    void Build(string initial)
    {
        var names = new HashSet<string>(Names, StringComparer.Ordinal);
        cards = CardDatabaseRepository.LoadAll().Where(c => !c.printingAmbiguous && names.Contains(c.cardName))
            .GroupBy(c => c.cardName).ToDictionary(g => g.Key, g => g.First());
        var shade = ReplayWidgets.Panel(transform, "Backdrop", 0, 0, 0, 0, new Color(.025f,.024f,.04f,.82f));
        shade.anchorMin = Vector2.zero; shade.anchorMax = Vector2.one;
        var sheet = ReplayWidgets.Panel(shade, "PlanarSheet", 0, 0, 1120, 728, MenuVisualTheme.Recess);
        var area = (RectTransform)transform;
        Canvas.ForceUpdateCanvases();
        sheet.localScale = Vector3.one * Mathf.Min(1, (area.rect.width-32)/1120, (area.rect.height-32)/728);
        MenuVisualTheme.StyleArchiveLintel(sheet, 74, .48f);
        heading = ReplayWidgets.Label(sheet, EntryLabel, -220, 327, 610, 52, 32);
        MenuTypography.Use(heading, MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(heading);
        modeButton = ReplayWidgets.Button(sheet, ModeLabel, 284, 327, 176, ToggleModePage);
        MenuVisualTheme.StyleDeckTool(modeButton);
        var close = ReplayWidgets.Button(sheet, DeckCompanion.Text("关闭","Close","閉じる"), 465, 327, 136, Close);
        MenuVisualTheme.StyleDeckTool(close);
        cardPage = ReplayWidgets.Rect(sheet, "CardsPage", 0, 0, 1120, 728);
        var list = ReplayWidgets.VerticalScroll(cardPage, "CardList", -386, -36, 304, 620, out var listContent);
        listContent.sizeDelta = new Vector2(0, Names.Length * 48);
        int index = 0, selectedIndex = 0;
        foreach (string name in Names) {
            string display = GamePreferences.CardFaceName(name);
            var row = ReplayWidgets.Button(listContent, display, 0, 0, 276, () => Select(name));
            var rect = (RectTransform)row.transform;
            rect.anchorMin = rect.anchorMax = new Vector2(.5f,1);
            rect.sizeDelta = new Vector2(276,44);
            rect.anchoredPosition = new Vector2(0, -24-index*48);
            var caption = row.GetComponentInChildren<Text>();
            caption.alignment = TextAnchor.MiddleLeft;
            caption.rectTransform.sizeDelta = new Vector2(252,44);
            MenuVisualTheme.StyleDeckOption(row);
            rows.Add(name, row);
            if (name == initial) selectedIndex = index;
            index++;
        }
        title = ReplayWidgets.Label(cardPage, "", 155, 242, 736, 52, 31);
        MenuTypography.Use(title, MenuTypography.Face.Heading);
        type = ReplayWidgets.Label(cardPage, "", 155, 200, 736, 30, 18);
        type.color = MenuVisualTheme.MainAccent;
        art = ReplayWidgets.Panel(cardPage,"CardFace",155,64,338,232,Color.white).GetComponent<Image>();
        art.raycastTarget = false; art.preserveAspect = true;
        ReplayWidgets.Panel(cardPage, "Rule", 155, -70, 736, 1, MenuVisualTheme.Etching);
        ruleScroll = ReplayWidgets.VerticalScroll(cardPage,"Rules",155,-214,736,254,out ruleContent);
        rules = CardSymbolText.Create(ruleContent,"RulesText",23,MenuVisualTheme.ArchivePaper);
        rules.alignment=TMPro.TextAlignmentOptions.TopLeft;
        rules.rectTransform.sizeDelta = new Vector2(716,254);
        rules.rectTransform.anchorMin = rules.rectTransform.anchorMax = rules.rectTransform.pivot = new Vector2(.5f,1);
        Select(Names[selectedIndex]);
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
        Canvas.ForceUpdateCanvases();
        list.verticalNormalizedPosition = 1-Mathf.Clamp01((selectedIndex*48f-250)/(listContent.rect.height-list.viewport.rect.height));
    }

    void Select(string name)
    {
        if (selected != null) MenuVisualTheme.StyleDeckOption(rows[selected]);
        selected = name;
        MenuVisualTheme.StyleDeckOption(rows[name],true);
        cards.TryGetValue(name,out var card);
        title.text = GamePreferences.CardFaceName(name);
        type.text = GamePreferences.CardType(card);
        string text = GamePreferences.CardRules(card).Replace("{CHAOS}",DeckCompanion.Text("混沌","chaos","カオス"));
        rules.text = CardSymbolText.Format(text);
        float height = Mathf.Max(254,rules.GetPreferredValues(rules.text,716,Mathf.Infinity).y+12);
        rules.rectTransform.sizeDelta = new Vector2(716,height);
        ruleContent.sizeDelta = new Vector2(0,height);
        ruleScroll.StopMovement(); ruleScroll.verticalNormalizedPosition = 1;
        if(!CardImageLibrary.TryLoadFullCard(card,out var sprite))CardImageLibrary.TryLoadPlanarArt(name,out sprite);
        art.sprite = sprite; art.enabled = sprite != null;
        bool rotate = sprite != null && sprite.rect.height > sprite.rect.width;
        art.rectTransform.sizeDelta = rotate ? new Vector2(232,338) : new Vector2(338,232);
        art.rectTransform.localRotation = Quaternion.Euler(0,0,rotate ? -90 : 0);
    }

    void ToggleModePage()
    {
        bool showRules = cardPage.gameObject.activeSelf;
        if (modePage == null) BuildModePage();
        cardPage.gameObject.SetActive(!showRules);
        modePage.gameObject.SetActive(showRules);
        heading.text = showRules ? DeckCompanion.Text("时空竞逐","Planechase","プレインチェイス") : EntryLabel;
        modeButton.GetComponentInChildren<Text>().text = showRules ? DeckCompanion.Text("返回牌表","Card list","一覧に戻る") : ModeLabel;
    }

    void BuildModePage()
    {
        modePage = ReplayWidgets.Rect(cardPage.parent,"ModePage",0,0,1120,728);
        ReplayWidgets.VerticalScroll(modePage,"ModeRules",0,-36,1032,620,out var content);
        content.sizeDelta = Vector2.zero;
        var sections = content.gameObject.AddComponent<VerticalLayoutGroup>();
        sections.padding = new RectOffset(12,12,10,10);
        sections.spacing = 16;
        sections.childControlWidth = sections.childControlHeight = true;
        sections.childForceExpandHeight = false;
        content.gameObject.AddComponent<ContentSizeFitter>().verticalFit = ContentSizeFitter.FitMode.PreferredSize;
        void Section(string label, string body)
        {
            var row = ReplayWidgets.Rect(content,"Section",0,0,0,0).gameObject.AddComponent<HorizontalLayoutGroup>();
            row.spacing = 20;
            row.childControlHeight = row.childControlWidth = true;
            row.childForceExpandWidth = row.childForceExpandHeight = false;
            var section = ReplayWidgets.Label(row.transform,label,0,0,172,48,22,TextAnchor.UpperLeft);
            var column = section.gameObject.AddComponent<LayoutElement>();
            column.minWidth = column.preferredWidth = 172;
            section.color = MenuVisualTheme.MainAccent;
            var text = ReplayWidgets.Label(row.transform,body,0,0,802,48,22,TextAnchor.UpperLeft);
            text.gameObject.AddComponent<LayoutElement>().flexibleWidth = 1;
            var line = ReplayWidgets.Panel(content,"Divider",0,0,0,1,MenuVisualTheme.Etching);
            line.gameObject.AddComponent<LayoutElement>().preferredHeight = 1;
            line.GetComponent<Image>().raycastTarget = false;
        }
        Section(DeckCompanion.Text("共享套牌","Shared deck","共有デッキ"),
            DeckCompanion.Text("全桌共用四十张牌。开局翻出一张时空牌，所有玩家都处于该时空。",
                "Everyone shares these 40 cards. Reveal a plane to begin. All players are on that plane and follow its card text.",
                "この40枚を全員で共有します。ゲーム開始時に次元カードを1枚公開し、全員がその次元でカードの効果に従います。"));
        Section(DeckCompanion.Text("掷时空骰","Rolling the die","次元ダイス"),
            DeckCompanion.Text("在己方行动阶段，堆叠为空且你有优先权时可以掷骰。每回合首次主动掷骰免费，之后每多掷一次，费用增加一点任意法术力。",
                "During your main phase, you may roll when you have priority and the stack is empty. Your first roll this way each turn is free. Your second costs one mana, your third costs two, and so on.",
                "自分のメイン・フェイズに、スタックが空で優先権があるときに振れます。そのターンのこの方法での最初の1回は無料で、2回目は1マナ、3回目は2マナと増えます。"));
        Section(DeckCompanion.Text("骰面结果","Die results","ダイスの出目"),
            DeckCompanion.Text("掷出空白面通常无事发生。六个骰面中有四面是空白。\n掷出混沌面会引发混沌，触发当前时空的混沌异能。\n掷出时空换境面，待换境异能结算，将当前时空置底并翻开下一张牌。",
                "Blank (4 faces)   Usually nothing happens.\nChaos (1 face)   Chaos ensues, triggering the plane’s chaos ability.\nPlaneswalk (1 face)   When the planeswalking ability resolves, put the current plane on the bottom of the shared deck and reveal the next card.",
                "空白（4面）　通常は何も起きません。\nカオス（1面）　カオスが起こり、現在の次元のカオス能力が誘発します。\nプレインズウォーク（1面）　能力の解決時に現在の次元を共有デッキの一番下に置き、次のカードを公開します。"));
        Section(DeckCompanion.Text("遭遇异象","Phenomena","現象との遭遇"),
            DeckCompanion.Text("换境遇到异象，先结算遭遇异能，再依牌面指示继续换境。开局遇到异象则跳过。",
                "If you encounter a phenomenon, resolve its encounter ability and follow its instructions to planeswalk again. Skip phenomena when revealing the starting plane.",
                "現象を公開したら遭遇能力を解決し、カードの指示に従って再びプレインズウォークします。開始時は現象を飛ばし、次元から始めます。"));
    }

    void LateUpdate()
    {
        if (owner == null || !owner.gameObject.activeInHierarchy) Close();
        else if (Input.GetKeyDown(KeyCode.Escape)) {
            if (modePage != null && modePage.gameObject.activeSelf) ToggleModePage();
            else Close();
        }
    }
    void Close()
    {
        if (active == this) active = null;
        gameObject.SetActive(false);
        Destroy(gameObject);
    }
}
