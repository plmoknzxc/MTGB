using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed class SealedPackPicker
{
    internal readonly RectTransform Root;
    private readonly string[] sets = new string[SealedPool.Packs];
    private readonly Text[] captions = new Text[SealedPool.Packs];
    private readonly Text count;
    private readonly Button fill;
    private string lastEdition;
    private readonly Action changed;
    internal bool Complete => sets.All(code => code != null);
    internal string[] Selected => (string[])sets.Clone();

    internal SealedPackPicker(Transform parent, Action onChange)
    {
        changed = onChange;
        Root = ReplayWidgets.Rect(parent, "SealedPackPicker", 0, 0, 756, 282);
        count = ReplayWidgets.Label(Root, "", -145, 113, 450, 42, 23);
        count.color = MenuVisualTheme.LibraryAccent;
        fill = ReplayWidgets.Button(Root, "用所选系列补满", 253, 113, 230, Fill);
        fill.GetComponent<RectTransform>().sizeDelta = new Vector2(230, 42);
        MenuVisualTheme.StyleDeckTool(fill);
        for (int i = 0; i < sets.Length; i++) {
            int x = i % 2 == 0 ? -191 : 191;
            int y = 50 - i / 2 * 72;
            ReplayWidgets.Label(Root, $"第 {i + 1} 包", x - 140, y, 82, 46, 18).color = MenuVisualTheme.Stone;
            int index = i;
            var slot = ReplayWidgets.Button(Root, "选择系列", x + 42, y, 268, () =>
                SealedEditionPicker.Show(Root, index + 1, sets[index], code => Select(index, code)));
            slot.name = $"Pack{i + 1}";
            slot.GetComponent<RectTransform>().sizeDelta = new Vector2(268, 46);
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

    private void Refresh()
    {
        if (lastEdition == null || !sets.Contains(lastEdition))
            lastEdition = sets.FirstOrDefault(code => code != null);
        for (int i = 0; i < sets.Length; i++)
            captions[i].text = sets[i] == null ? GamePreferences.T("选择系列") : SealedEditionPicker.Caption(sets[i]);
        int used = sets.Count(code => code != null);
        count.text = used == 0 ? $"已选 0 / {sets.Length} 包" : $"{SealedPool.Title(SealedPool.FormatId, sets)}　{used} / {sets.Length} 包";
        fill.interactable = used > 0 && used < sets.Length;
    }
}
