using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using static DeckCompanion;

// Edit a copy, never the live registration or the authority's draft record.
internal sealed class DraftConspiracyPicker
{
    private readonly DeckDefinition deck;
    private readonly IReadOnlyDictionary<string, CardDefinition> cards;
    private readonly string[] keys, basics;
    private readonly DraftConspiracy[] picks;
    private readonly CardDefinition[] candidates;
    private readonly RectTransform shade, panel;
    private readonly Action refresh;
    private RectTransform body;
    private int current;
    private string first;
    private bool addBasics;

    internal DraftConspiracyPicker(Transform root, DeckDefinition deck, IReadOnlyDictionary<string, CardDefinition> cards,
        string[] keys, string[] basics, Action refresh)
    {
        this.deck = deck;
        this.cards = cards;
        this.keys = keys;
        this.basics = basics;
        this.refresh = refresh;
        picks = new DraftConspiracy[keys.Length];
        foreach (var pick in deck.draftSetup.agendas ?? Array.Empty<DraftConspiracy>())
        {
            for (int i = 0; i < keys.Length; i++)
                if (keys[i] == pick.key && picks[i] == null) { picks[i] = pick; break; }
        }
        candidates = deck.cards.Concat(deck.sideboard).Select(e => cards[e.PrintingKey])
            .GroupBy(c => c.cardName).Select(g => g.First()).ToArray();
        shade = ReplayWidgets.Panel(root, "DraftConspiracyPicker", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        panel = ReplayWidgets.Panel(shade, "Sheet", 0, 0, 1280, 752, MenuVisualTheme.Recess);
        var title = ReplayWidgets.Label(panel, Text("诡局牌", "Conspiracies", "策略"), 0, 0, 1200, 60, 30);
        MenuVisualTheme.StyleDeckDialogSurface(panel, title);
        ActionButton(panel, "Cancel", Text("取消","Cancel","キャンセル"), 309, -319, 168, Close);
        ActionButton(panel, "Apply", Text("应用","Apply","適用"), 506, -319, 184, Apply, true);
        Draw();
    }

    private static Button ActionButton(Transform parent, string id, string label, float x, float y, float width,
        Action onClick, bool primary = false)
    {
        var button = ReplayWidgets.Button(parent, label, x, y, width, onClick, primary);
        button.name = id;
        MenuVisualTheme.StyleDeckTool(button, primary);
        button.GetComponentInChildren<Text>().horizontalOverflow = HorizontalWrapMode.Wrap;
        return button;
    }

    private void Close()
    {
        shade.gameObject.SetActive(false);
        UnityEngine.Object.Destroy(shade.gameObject);
    }

    private void Apply()
    {
        deck.draftSetup.agendas = picks.Where(p => p != null).ToArray();
        if (addBasics && picks.Any(p => p?.key == "CN2/10"))
        {
            foreach (var key in basics)
            {
                int n = deck.sideboard.Find(e => e.PrintingKey == key)?.count ?? 0;
                if (n < 4) SealedPool.Change(deck.sideboard, key, 4 - n);
            }
            DeckCopyOrder.Synchronize(deck);
        }
        Close();
        refresh();
    }

    private void List(string id, float x, float width, int count, Func<int, string> label,
        Action<int> select, Func<int, bool> active, int selected = 0)
    {
        const int height = 440, row = 60;
        var scroll = ReplayWidgets.VerticalScroll(body, id, x, -27, width, height, out var content);
        content.sizeDelta = new Vector2(0, Math.Max(count * row, height));
        for (int i = 0; i < count; i++)
        {
            int index = i;
            var button = ActionButton(content, id + i, label(i), 0, -row * i - row / 2, width - 26,
                () => select(index), active(i));
            var r = (RectTransform)button.transform;
            r.anchorMin = r.anchorMax = new Vector2(.5f, 1);
        }
        if (count * row > height)
            scroll.verticalNormalizedPosition = 1 - Mathf.Clamp01((selected * row - 3f * row) / (count * row - height));
    }

    private void Draw()
    {
        if (body != null) { body.gameObject.SetActive(false); UnityEngine.Object.Destroy(body.gameObject); }
        body = ReplayWidgets.Rect(panel, "Content", 0, 0, 1240, 730);
        string key = keys[current];
        var card = cards[key];
        int count = DraftConspiracies.Required(key);
        panel.Find("Apply").GetComponent<Button>().interactable = first == null;
        var selected = picks[current];
        ReplayWidgets.Label(body, Text("已选用", "Selected", "選択中") + $"  {picks.Count(p => p != null)} / {keys.Length}",
            -430, 243, 340, 54, 25).color = MenuVisualTheme.MainAccent;
        List("Copies", -430, 354, keys.Length,
            i => (picks[i] == null ? "" : "✓ ") + GamePreferences.CardName(cards[keys[i]]),
            i => { current = i; first = null; Draw(); }, i => i == current, current);
        var art = ReplayWidgets.Panel(body, "Card", -59, 7, 326, 457, MenuVisualTheme.Ink).GetComponent<Image>();
        art.preserveAspect = true;
        MainMenuController.BindTileArt(art, card);
        string label = GamePreferences.CardName(card);
        ReplayWidgets.Label(body, label, -59, 259, 340, 42, 22, TextAnchor.MiddleCenter);
        ReplayWidgets.Label(body, Text("诡局牌从统帅区开始游戏，不计入主牌或备牌。",
            "Conspiracies start in the command zone, outside your main deck and sideboard.",
            "策略はメインデッキにもサイドボードにも含めず、統率領域に置きます。"), -206, -319, 794, 76, 20);
        if (count == 0 || selected != null)
        {
            string caption = selected == null ? Text("选用","Use","使用") : Text("取消选用","Remove","外す");
            ActionButton(body, "Toggle", caption, 370, 241, 450, () =>
            {
                picks[current] = selected == null ? new DraftConspiracy { key = key } : null;
                Draw();
            }, selected == null);
            string detail = selected?.names?.Length > 0
                ? string.Join("  /  ", selected.names.Select(n => GamePreferences.CardFaceName(n))) + "\n\n"
                : "";
            detail += GamePreferences.CardRules(card);
            ReplayWidgets.VerticalScroll(body, "Rules", 370, 7, 454, 372, out var content);
            var rules = ReplayWidgets.Label(content, detail, 0, -10, 418, 0, 21, TextAnchor.UpperLeft);
            rules.rectTransform.anchorMin = rules.rectTransform.anchorMax = rules.rectTransform.pivot = new Vector2(.5f, 1);
            float h = Mathf.Max(352, rules.preferredHeight);
            rules.rectTransform.sizeDelta = new Vector2(418, h);
            content.sizeDelta = new Vector2(0, h + 20);
            if (key == "CN2/10" && selected != null)
                ActionButton(body, "Basics", (addBasics ? "✓ " : "") + Text("备牌补至每种基本地 4 张",
                    "Fill sideboard to 4 of each basic","各基本土地をサイドに4枚まで追加"),
                    370, -222, 452, () => { addBasics = !addBasics; Draw(); }, addBasics);
            return;
        }
        string title = count == 1 ? Text("隐藏议程 · 指定一个牌名", "Hidden agenda · Choose a name", "秘策 · カード名を指定")
            : first == null ? Text("双重议程 · 指定两个不同牌名", "Double agenda · Choose two names", "両策 · 異なる名前を二つ指定")
            : Text("再选一个 · ", "One more · ", "もう一つ · ") + GamePreferences.CardFaceName(first);
        ReplayWidgets.Label(body, title, 370, 245, 452, 82, 20).color = MenuVisualTheme.MainAccent;
        List("Names", 370, 454, candidates.Length, i => GamePreferences.CardName(candidates[i]), i =>
        {
            var name = candidates[i].cardName;
            if (count == 2 && first == null) first = name;
            else if (first == name) first = null;
            else
            {
                picks[current] = new DraftConspiracy { key = key, names = first == null ? new[] { name } : new[] { first, name } };
                first = null;
            }
            Draw();
        }, i => candidates[i].cardName == first);
    }
}
