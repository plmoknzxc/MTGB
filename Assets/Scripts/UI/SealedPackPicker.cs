using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed class SealedPackPicker
{
    internal readonly RectTransform Root;
    private readonly string[] sets;
    private readonly Text[] captions, headings;
    private bool rounds;
    private readonly Func<string[],string> title;
    private readonly Text count;
    private readonly Button fill;
    private string lastEdition;
    private readonly Action changed;
    internal bool Complete => sets.All(code => code != null);
    internal string[] Selected => (string[])sets.Clone();

    internal SealedPackPicker(Transform parent, Action onChange, int packCount = SealedPool.Packs,
        Func<string[],string> title = null, Func<string,bool> allowed = null)
    {
        changed = onChange;
        this.title = title ?? (codes => SealedPool.Title(SealedPool.FormatId, codes));
        sets = new string[packCount];
        captions = new Text[packCount];
        headings = new Text[packCount];
        Root = ReplayWidgets.Rect(parent, "SealedPackPicker", 0, 0, 756, 282);
        bool draftRow = packCount == LimitedDraft.Rounds;
        int headingY = draftRow ? 48 : 113;
        count = ReplayWidgets.Label(Root, "", -145, headingY, 450, 42, 23);
        count.color = MenuVisualTheme.LibraryAccent;
        fill = ReplayWidgets.Button(Root, "用所选系列补满", 253, headingY, 230, Fill);
        fill.GetComponent<RectTransform>().sizeDelta = new Vector2(230, 42);
        MenuVisualTheme.StyleDeckTool(fill);
        for (int i = 0; i < sets.Length; i++) {
            int x = draftRow ? (i - 1) * 252 : i % 2 == 0 ? -191 : 191;
            int y = 50 - i / 2 * 72;
            int width = draftRow ? 234 : 268;
            headings[i] = ReplayWidgets.Label(Root, "", draftRow ? x : x - 140, draftRow ? -6 : y,
                draftRow ? width : 82, draftRow ? 30 : 46, 18);
            headings[i].color = MenuVisualTheme.Stone;
            int index = i;
            var slot = ReplayWidgets.Button(Root, "选择系列", draftRow ? x : x + 42, draftRow ? -48 : y, width, () =>
                SealedEditionPicker.Show(Root, rounds ? 0 : index + 1, sets[index], code => Select(index, code), allowed));
            slot.name = $"Pack{i + 1}";
            slot.GetComponent<RectTransform>().sizeDelta = new Vector2(width, 46);
            MenuVisualTheme.StyleDeckTool(slot);
            captions[i] = slot.GetComponentInChildren<Text>();
            captions[i].horizontalOverflow = HorizontalWrapMode.Wrap;
            captions[i].verticalOverflow = VerticalWrapMode.Truncate;
        }
        Refresh();
    }

    private void Select(int index, string code)
    {
        sets[index] = code;
        if (code != null) lastEdition = code;
        Refresh();
        changed?.Invoke();
    }

    private void Fill()
    {
        if (lastEdition == null) return;
        for (int i = 0; i < sets.Length; i++)
            sets[i] ??= lastEdition;
        Refresh();
        changed?.Invoke();
    }

    internal void Refresh(bool? useRounds = null)
    {
        rounds = useRounds ?? rounds;
        string unit = rounds ? "轮" : "包";
        if (lastEdition == null || !sets.Contains(lastEdition))
            lastEdition = sets.FirstOrDefault(code => code != null);
        for (int i = 0; i < sets.Length; i++) {
            headings[i].text = $"第 {i + 1} {unit}";
            captions[i].text = sets[i] == null ? GamePreferences.T("选择系列") : SealedEditionPicker.Caption(sets[i]);
        }
        int used = sets.Count(code => code != null);
        count.text = used == 0 ? $"已选 0 / {sets.Length} {unit}" : $"{title(sets)}　{used} / {sets.Length} {unit}";
        fill.interactable = used > 0 && used < sets.Length;
    }
}
