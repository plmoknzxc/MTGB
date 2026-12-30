using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class SealedDeckBuilder
{
    private bool IsCommanderDraft => pool.format == LimitedDraft.Commander;
    private Button chooseCommanders;
    private Text commanderNames, commanderIdentity;
    private int identity;

    private static string ColorNames(int mask) => mask == 0 ? "无色" :
        string.Concat(SpiresChoices.Colors.Where((_, i) => (mask & (1 << i)) != 0).Select(SpiresDialog.ColorLabel));

    private bool MatchesCommander(string key) => !DeckCommander.Has(deck) || CommanderDraft.InIdentity(key, identity);

    private static void FitCommanderLabel(Text text, int maximum)
    {
        text.horizontalOverflow = HorizontalWrapMode.Wrap;
        text.resizeTextForBestFit = true;
        text.resizeTextMinSize = 15;
        text.resizeTextMaxSize = maximum;
    }

    private void DrawCommanderBar()
    {
        chooseCommanders = Tool(main, "选择主将", -374, 380, 154, ChooseCommanders);
        chooseCommanders.name = "DraftChooseCommanders";
        commanderNames = ReplayWidgets.Label(main, "", -23, 380, 516, 58, 22);
        FitCommanderLabel(commanderNames, 22);
        commanderIdentity = ReplayWidgets.Label(main, "", 347, 380, 208, 44, 20, TextAnchor.MiddleRight);
        commanderIdentity.color = MenuVisualTheme.MainAccent;
        FitCommanderLabel(commanderIdentity, 20);
        FitCommanderLabel(feedback, 20);
    }

    private string CommanderName(string key, char color)
    {
        string name = GamePreferences.CardName(cards[key]);
        return color == '-' ? name : name + "（" + SpiresDialog.ColorLabel(color) + "）";
    }

    private void RefreshCommanders()
    {
        bool chosen = DeckCommander.Has(deck);
        identity = chosen ? CommanderDraft.Identity(deck) : 0;
        int count = deck.cards.Sum(e => e.count);
        int total = count + (deck.commanders?.Count ?? 0);
        mainCount.text = chosen ? $"主牌  {count}　·　主将  {deck.commanders.Count}" : $"主牌  {count}";
        int needed = CommanderDraft.Minimum - total;
        feedback.text = !chosen ? $"至少 {CommanderDraft.Minimum} 张，含主将" :
            needed > 0 ? $"共 {total} 张 · 还差 {needed} 张" : $"共 {total} 张";
        done.interactable = chosen && needed <= 0;
        MenuVisualTheme.StyleDeckTool(chooseCommanders, !chosen);
        chooseCommanders.GetComponentInChildren<Text>().text = chosen ? "更换主将" : "选择主将";
        commanderNames.text = chosen ? string.Join(" ＋ ", deck.commanders.Select((entry, i) =>
            CommanderName(entry.PrintingKey, DeckCommanderColors.Get(deck, i)))) : "可手动指定，也可由自动组牌选择";
        commanderIdentity.text = chosen ? "标识色 · " + ColorNames(identity) : "";
        var basics = pool.BasicLands();
        for (int i = 0; i < basics.Length; i++) basicLandButtons[i].interactable = MatchesCommander(basics[i]);
    }

    // Stage both slots and their color choices. Closing either picker must not
    // change a registered deck or consume a copy from the player's draft pool.
    private void ChooseCommanders()
    {
        var shade = ReplayWidgets.Panel(transform, "DraftLeaderPicker", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        var panel = ReplayWidgets.Panel(shade, "Sheet", 0, 0, 1420, 920, MenuVisualTheme.Recess);
        var title = ReplayWidgets.Label(panel, "选择主将", 0, 0, 0, 0, 31);
        MenuVisualTheme.StyleDeckDialogSurface(panel, title);
        string set = pool.SetAt(0);
        string fallback = CommanderDraft.Fallback(set);
        var candidates = CommanderDraft.Candidates(pool);
        var keys = deck.commanders.Select(e => e.PrintingKey).ToList();
        char[] colors = { DeckCommanderColors.Get(deck, 0), DeckCommanderColors.Get(deck, 1) };
        int active = 0;
        string secondRole = set == "CLB" ? "身世" : "拍档";
        var slots = new Button[2];
        var advice = ReplayWidgets.Label(panel, "", 0, 278, 1354, 46, 20);
        advice.color = MenuVisualTheme.Stone;
        FitCommanderLabel(advice, 20);
        var status = ReplayWidgets.Label(panel, "", -192, -401, 970, 54, 21);
        FitCommanderLabel(status, 21);
        var preview = ReplayWidgets.Panel(panel, "LeaderPreview", 490, -24, 370, 518, Color.white).GetComponent<Image>();
        preview.preserveAspect = true;
        var scroll = AddGrid(panel, "DraftLeaderCandidates", -43, 962, 592, 5, out var content);
        ((RectTransform)scroll.transform).anchoredPosition = new Vector2(-196, -43);
        var layout = content.GetComponent<GridLayoutGroup>();
        float width = layout.cellSize.x;
        layout.cellSize = new Vector2(width, 280);
        var buttons = new Dictionary<string, Button>();
        DeckDefinition proposal = null;
        Tool(panel, "取消", 386, -400, 164, ClosePicker).name = "DraftLeaderCancel";
        var apply = Tool(panel, "确认主将", 578, -400, 190, () => {
            if (proposal == null) return;
            deck = proposal;
            ClosePicker();
            Refresh();
            Inspect(cards[keys[0]]);
        }, true);
        apply.name = "DraftLeaderApply";
        var remove = Tool(panel, "移除" + secondRole, 516, 339, 316, null);
        remove.name = "DraftLeaderRemove";
        remove.onClick.AddListener(() => {
            keys.RemoveAt(1);
            colors[1] = '-';
            active = 0;
            Draw();
        });
        for (int i = 0; i < slots.Length; ++i) {
            int slot = i;
            slots[i] = Tool(panel, "", -428 + i * 513, 339, 500, () => { active = slot; Draw(); });
            slots[i].name = "DraftLeaderSlot" + i;
            slots[i].GetComponent<RectTransform>().sizeDelta = new Vector2(500, 58);
            FitCommanderLabel(slots[i].GetComponentInChildren<Text>(), 22);
        }
        foreach (string key in candidates.Distinct()) {
            var card = cards[key];
            var button = Tool(content, "", 0, 0, width, () => Pick(key));
            button.name = "DraftLeader_" + key.Replace('/', '_');
            var label = button.GetComponentInChildren<Text>();
            label.rectTransform.anchoredPosition = new Vector2(0, -113);
            label.rectTransform.sizeDelta = new Vector2(width - 8, 48);
            label.text = (key == fallback ? "可补 · " : "") + GamePreferences.CardName(card);
            FitCommanderLabel(label, 19);
            var image = ReplayWidgets.Panel(button.transform, "Art", 0, 23, width - 14, 220, Color.white).GetComponent<Image>();
            image.raycastTarget = false;
            image.preserveAspect = true;
            MainMenuController.BindTileArt(image, card);
            buttons.Add(key, button);
        }

        void ClosePicker()
        {
            shade.gameObject.SetActive(false);
            Destroy(shade.gameObject);
        }

        bool Partner(string key) => keys.Count > 0 && (key != keys[0] || candidates.Count(k => k == key) > 1)
            && CommanderDraft.CanPair(set, keys[0], key);

        void Pick(string key)
        {
            void Set(char color)
            {
                if (active == keys.Count) keys.Add(key);
                else keys[active] = key;
                colors[active] = color;
                if (keys.Count > 1 && !Partner(keys[1])) {
                    keys.RemoveAt(1);
                    colors[1] = '-';
                }
                if (keys.Count == 1 && buttons.Keys.Any(Partner)) active = 1;
                Draw();
            }
            string colorChoice = DeckCommanderColors.Name(key);
            if (colorChoice == null) Set('-');
            else SpiresDialog.ShowCommander(shade, colorChoice, colors[active], Set);
        }

        void Draw()
        {
            slots[1].interactable = buttons.Keys.Any(Partner);
            remove.gameObject.SetActive(keys.Count > 1);
            for (int i = 0; i < slots.Length; ++i) {
                MenuVisualTheme.StyleDeckTool(slots[i], active == i);
                slots[i].GetComponentInChildren<Text>().text = (i == 0 ? "主将" : secondRole) + " · " +
                    (i < keys.Count ? CommanderName(keys[i], colors[i]) : slots[i].interactable ? "请选择" : "不可选");
            }
            foreach (var item in buttons) {
                bool visible = active == 0 ? CommanderDraft.CanLead(set, item.Key) : Partner(item.Key);
                item.Value.gameObject.SetActive(visible);
                if (visible) MenuVisualTheme.StyleDeckTool(item.Value, active < keys.Count && keys[active] == item.Key);
            }
            scroll.StopMovement();
            scroll.verticalNormalizedPosition = 1;
            advice.text = (active == 0 ? "选择一张主将牌。" : $"可再选一张{secondRole}，也可直接确认。") +
                (buttons[fallback].gameObject.activeSelf ? $"可额外补入{GamePreferences.CardName(cards[fallback])}并选色。" : "") +
                (set == "CMM" ? "单色或无色的主将具有拍档异能。" : "");
            string face = keys.Count > 0 ? keys[Math.Min(active, keys.Count - 1)] : buttons.First(p => p.Value.gameObject.activeSelf).Key;
            if (CardImageLibrary.TryLoadFullCard(cards[face], 0, out var sprite)) {
                var fallbackText = preview.transform.Find("FallbackText");
                if (fallbackText != null) fallbackText.gameObject.SetActive(false);
                preview.sprite = sprite;
                preview.color = Color.white;
            } else MainMenuController.BindTileArt(preview, cards[face]);
            apply.interactable = keys.Count > 0;
            if (keys.Count == 0) {
                status.text = $"主将计入牌组，合计至少 {CommanderDraft.Minimum} 张。";
                return;
            }
            string marks = colors.All(c => c == '-') ? "" : new string(colors, 0, keys.Count);
            var occupied = CommanderDraft.Build(pool, Array.Empty<string>(), keys, marks);
            int mask = CommanderDraft.Identity(occupied);
            var kept = new List<string>();
            foreach (var entry in deck.cards) {
                string key = entry.PrintingKey;
                if (!CommanderDraft.InIdentity(key, mask)) continue;
                int available = pool.IsBasic(key) ? entry.count : occupied.sideboard.Find(e => e.PrintingKey == key)?.count ?? 0;
                kept.AddRange(Enumerable.Repeat(key, Math.Min(entry.count, available)));
            }
            proposal = CommanderDraft.Build(pool, kept, keys, marks);
            int changed = deck.cards.Sum(e => e.count) - kept.Count;
            status.text = "标识色 · " + ColorNames(mask) + (changed == 0 ? "" :
                $"　确认后有 {changed} 张牌移出主牌，未用的抓牌退回备牌。");
            if (mask == 0 && keys.Count + occupied.sideboard.Where(e => CommanderDraft.InIdentity(e.PrintingKey, 0))
                .Sum(e => e.count) < CommanderDraft.Minimum) {
                status.text = "无色牌不足以组牌，请更换主将或补入有色" + secondRole + "。";
                apply.interactable = false;
            }
        }
        Draw();
    }
}
