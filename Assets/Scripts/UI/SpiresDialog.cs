using System;
using UnityEngine;
using UnityEngine.UI;

// Store changes only on final confirmation, so returning to edit a pair is safe.
internal sealed class SpiresDialog : MonoBehaviour
{
    private const string Labels = "白蓝黑红绿";
    private Transform owner;
    private readonly Button[] choices = new Button[5];
    private readonly Text[] tags = new Text[5];
    private string[] pairs;
    private string commander;
    private int Required => commander == null ? 2 : 1;
    private int index, main;
    private Button confirm, previous;
    private Text status;

    internal static string Names(string pair) => string.Concat(
        Labels[SpiresChoices.Colors.IndexOf(pair[0])], Labels[SpiresChoices.Colors.IndexOf(pair[1])]);

    internal static string ColorLabel(char color)
    {
        int i = SpiresChoices.Colors.IndexOf(color);
        return i >= 0 ? Labels[i].ToString() : "选色";
    }

    internal static Button ColorButton(Transform parent, int slot, float x, float y, Action select)
    {
        var button = ReplayWidgets.Button(parent, "", x, y, 124, select);
        button.name = "Circle" + SpiresChoices.Colors[slot];
        ((RectTransform)button.transform).sizeDelta = new Vector2(124, 112);
        var symbol = CardSymbolText.Create(button.transform, "Mana", 48, Color.white);
        symbol.alignment = TMPro.TextAlignmentOptions.Center;
        symbol.rectTransform.sizeDelta = new Vector2(105, 62);
        symbol.rectTransform.anchoredPosition = new Vector2(0, 17);
        symbol.text = CardSymbolText.Format("{" + SpiresChoices.Colors[slot] + "}");
        var tag = button.GetComponentInChildren<Text>();
        tag.rectTransform.anchoredPosition = new Vector2(0, -29);
        tag.text = Labels[slot].ToString();
        return button;
    }

    internal static void ShowCommander(Transform owner, string name, char selected, Action<char> accept)
    {
        var dialog = Create(owner, "CommanderColor");
        dialog.commander = name;
        dialog.pairs = new[] { SpiresChoices.Colors.IndexOf(selected) >= 0 ? selected.ToString() : "" };
        dialog.Draw(() => accept(dialog.pairs[0][0]));
    }

    private static SpiresDialog Create(Transform owner, string name)
    {
        var canvas = ReplayWidgets.Canvas(name, 20000);
        canvas.GetComponent<CanvasScaler>().screenMatchMode = CanvasScaler.ScreenMatchMode.Expand;
        var dialog = canvas.gameObject.AddComponent<SpiresDialog>();
        dialog.owner = owner;
        return dialog;
    }

    internal static void Show(Transform owner, DeckDefinition deck, Action accept, bool mainOnly = false)
    {
        int count = mainOnly ? SpiresChoices.Count(deck.cards) : SpiresChoices.Total(deck);
        if (count <= 0) return;
        var dialog = Create(owner, "SpiresColors");
        dialog.main = SpiresChoices.Count(deck.cards);
        dialog.pairs = new string[count];
        string marks = deck.crypticSpiresColors ?? "";
        int firstMissing = -1;
        for (int i = 0; i < count; ++i)
        {
            string pair = marks.Length >= 2*i+2 ? marks.Substring(2*i, 2) : "";
            if (pair.Length != 2 || pair[0] == pair[1] || SpiresChoices.Colors.IndexOf(pair[0]) < 0 ||
                SpiresChoices.Colors.IndexOf(pair[1]) < 0)
            {
                pair = "";
                if (firstMissing < 0) firstMissing = i;
            }
            dialog.pairs[i] = pair;
        }
        dialog.index = Mathf.Max(0, firstMissing);
        dialog.Draw(() => { deck.crypticSpiresColors = string.Concat(dialog.pairs); accept(); });
    }

    private void Update()
    {
        if (owner == null || !owner.gameObject.activeInHierarchy || Input.GetKeyDown(KeyCode.Escape)) Close();
    }

    private void Close() { gameObject.SetActive(false); Destroy(gameObject); }

    private void Draw(Action accept)
    {
        var shade = ReplayWidgets.Panel(transform, "Backdrop", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        var panel = ReplayWidgets.Panel(shade, "Sheet", 0, 0, 754, 380, MenuVisualTheme.Recess);
        var title = ReplayWidgets.Label(panel, commander == null ? "隐密尖峰 · 选择两种颜色" : commander + " · 主将选色", 0, 0, 694, 60, 30);
        MenuVisualTheme.StyleDeckDialogSurface(panel, title);
        status = ReplayWidgets.Label(panel, "", 0, 79, 690, 44, 22, TextAnchor.MiddleCenter);
        for (int i = 0; i < 5; ++i)
        {
            int slot = i;
            choices[i] = ColorButton(panel, slot, (i-2)*138, -14, () => Toggle(slot));
            tags[i] = choices[i].GetComponentInChildren<Text>();
        }
        previous = ReplayWidgets.Button(panel, "上一张", -269, -128, 142, () => { --index; Refresh(); });
        var cancel = ReplayWidgets.Button(panel, "取消", 82, -128, 136, Close);
        confirm = ReplayWidgets.Button(panel, "确认选色", 251, -128, 178, () =>
        {
            if (pairs[index].Length != Required) return;
            if (index + 1 < pairs.Length) { ++index; Refresh(); return; }
            Close();
            accept();
        }, true);
        MenuVisualTheme.StyleDeckTool(cancel);
        MenuVisualTheme.StyleDeckTool(previous);
        MenuVisualTheme.StyleDeckTool(confirm, true);
        Refresh();
    }

    private void Toggle(int slot)
    {
        char color = SpiresChoices.Colors[slot];
        string pair = pairs[index];
        if (commander != null) pairs[index] = color.ToString();
        else if (pair.IndexOf(color) >= 0) pairs[index] = pair.Replace(color.ToString(), "");
        else if (pair.Length < 2) pairs[index] += color;
        Refresh();
    }

    private void Refresh()
    {
        string pair = pairs[index];
        bool full = pair.Length == Required;
        string prefix = pairs.Length > 1 ? $"{(index < main ? "主牌" : "备牌")} {index+1} / {pairs.Length}　" : "";
        status.text = commander != null ? "为主将选择一种颜色，计入牌组标识色。"
            : prefix + (full ? $"已选{Names(pair)}，再次点击可取消选择" : $"此地可产生所选的任一颜色　{pair.Length} / 2");
        previous.gameObject.SetActive(index > 0);
        confirm.interactable = full;
        confirm.GetComponentInChildren<Text>().text = index + 1 == pairs.Length ? "确认选色" : "下一张";
        for (int i = 0; i < choices.Length; ++i)
        {
            bool on = pair.IndexOf(SpiresChoices.Colors[i]) >= 0;
            MenuVisualTheme.StyleDeckTool(choices[i], on);
            choices[i].interactable = commander != null || on || !full;
            tags[i].text = (on ? "✓ " : "") + Labels[i];
        }
    }
}
