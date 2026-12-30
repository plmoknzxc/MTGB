using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed class SealedEditionPicker : MonoBehaviour
{
    private const int PageSize = 8;
    private static readonly Lazy<SetBrowserPanel.Entry[]> Editions = new(() => {
        var catalog = SetBrowserPanel.Entries.ToDictionary(e => e.code, StringComparer.OrdinalIgnoreCase);
        return SealedPool.DraftEditions.Select(e => {
            catalog.TryGetValue(e.code, out var info);
            return new SetBrowserPanel.Entry { code=e.code, name=e.file, zh=e.name, ja=info?.ja, date=info?.date };
        }).OrderByDescending(e => e.date, StringComparer.Ordinal).ThenBy(e => e.code, StringComparer.Ordinal).ToArray();
    });

    private readonly Button[] rows = new Button[PageSize];
    private readonly Text[] names = new Text[PageSize], dates = new Text[PageSize];
    private SetBrowserPanel.Entry[] matches;
    private Transform owner;
    private SetBrowserPanel.Entry[] available;
    private Action<string> choose;
    private string selected;
    private int page;
    private Button previous, next;
    private Text pageLabel, empty;

    internal static string Caption(string code)
    {
        var edition = Array.Find(Editions.Value, e => e.code == code);
        return edition == null ? code : SetBrowserPanel.DisplayName(edition) + " · " + code;
    }

    internal static void Show(Transform owner, int pack, string selected, Action<string> choose, Func<string,bool> allowed = null)
    {
        var canvas = ReplayWidgets.Canvas("SealedEditionPicker", 20000);
        canvas.GetComponent<CanvasScaler>().screenMatchMode = CanvasScaler.ScreenMatchMode.Expand;
        var picker = canvas.gameObject.AddComponent<SealedEditionPicker>();
        picker.available = Editions.Value.Where(e => allowed?.Invoke(e.code) ?? !SealedPool.IsConspiracy(e.code)).ToArray();
        picker.owner = owner;
        picker.selected = selected;
        picker.choose = choose;
        picker.Build(pack);
    }

    private void Build(int pack)
    {
        var shade = ReplayWidgets.Panel(transform, "Backdrop", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        var backdrop = shade.gameObject.AddComponent<Button>();
        backdrop.transition = Selectable.Transition.None;
        backdrop.onClick.AddListener(Close);
        var panel = ReplayWidgets.Panel(transform, "Series", 0, 0, 848, 698, MenuVisualTheme.Recess);
        string title = pack == 0 ? "轮抓系列" : DeckCompanion.Text($"第 {pack} 包 · 选择系列", $"Pack {pack} · Choose a set", $"第{pack}パック · セットを選択");
        var heading = ReplayWidgets.Label(panel, title, 0, 0, 600, 64, 31);
        MenuVisualTheme.StyleDeckDialogSurface(panel, heading);
        Button Tool(string caption, float x, float y, float width, Action action) {
            var button = ReplayWidgets.Button(panel, caption, x, y, width, action);
            MenuVisualTheme.StyleDeckTool(button);
            return button;
        }
        Tool(DeckCompanion.Text("关闭","Close","閉じる"), 338, 313, 126, Close);
        var search = ReplayWidgets.Input(panel, "", 0, 235, 794);
        search.name = "SearchSeries";
        MenuVisualTheme.StyleSearchInput(search);
        var placeholder = ReplayWidgets.Label(search.transform, DeckCompanion.Text("搜索系列名或代码","Search by set name or code","セット名・コードで検索"), 0,0,762,46,21);
        placeholder.color = MenuVisualTheme.Stone;
        search.placeholder = placeholder;
        search.ForceLabelUpdate();
        for (int i = 0; i < rows.Length; i++) {
            var row = ReplayWidgets.Panel(panel, "SeriesRow" + i, 0, 164 - i*55, 794, 51, MenuVisualTheme.ArchivePanel);
            var button = rows[i] = row.gameObject.AddComponent<Button>();
            button.targetGraphic = row.GetComponent<Image>();
            int index = i;
            button.onClick.AddListener(() => Select(matches[page*PageSize+index].code));
            var name = names[i] = ReplayWidgets.Label(row, "", -91, 0, 578, 46, 22);
            name.resizeTextForBestFit = true;
            name.resizeTextMinSize = 15;
            name.resizeTextMaxSize = name.fontSize;
            dates[i] = ReplayWidgets.Label(row, "", 292, 0, 172, 46, 18, TextAnchor.MiddleRight);
            dates[i].color = MenuVisualTheme.Stone;
        }
        empty = ReplayWidgets.Label(panel, DeckCompanion.Text("没有匹配的系列","No matching sets","該当するセットがありません"),0,0,760,52,22,TextAnchor.MiddleCenter);
        previous = Tool(DeckCompanion.Text("上一页","Previous","前へ"), -128,-298,132,()=>{ page--; Draw(); });
        pageLabel = ReplayWidgets.Label(panel, "",0,-298,110,52,21,TextAnchor.MiddleCenter);
        next = Tool(DeckCompanion.Text("下一页","Next","次へ"),128,-298,132,()=>{ page++; Draw(); });
        matches = available;
        page = Mathf.Max(0, Array.FindIndex(matches, e => e.code == selected)) / PageSize;
        Draw();
        search.onValueChanged.AddListener(Filter);
        search.Select();
        search.ActivateInputField();
    }

    private void Filter(string text)
    {
        string query = text.Trim();
        bool Contains(string value) => value?.IndexOf(query, StringComparison.OrdinalIgnoreCase) >= 0;
        matches = query.Length == 0 ? available : available.Where(e =>
            Contains(e.code) || Contains(e.name) || Contains(e.zh) || Contains(e.ja)).ToArray();
        page = 0;
        Draw();
    }

    private void Draw()
    {
        for (int i = 0; i < rows.Length; i++) {
            int index = page*PageSize+i;
            rows[i].gameObject.SetActive(index < matches.Length);
            if (index >= matches.Length) continue;
            var entry = matches[index];
            names[i].text = SetBrowserPanel.DisplayName(entry) + " · " + entry.code;
            dates[i].text = entry.date;
            rows[i].image.color = entry.code == selected ? MenuVisualTheme.Primary : MenuVisualTheme.ArchivePanel;
        }
        int pages = (matches.Length + PageSize - 1) / PageSize;
        previous.interactable = page > 0;
        next.interactable = page + 1 < pages;
        pageLabel.text = pages == 0 ? "" : $"{page + 1} / {pages}";
        empty.gameObject.SetActive(pages == 0);
    }

    private void Select(string code)
    {
        if (owner != null && owner.gameObject.activeInHierarchy) choose(code);
        Close();
    }

    private void Update()
    {
        if (owner == null || !owner.gameObject.activeInHierarchy || Input.GetKeyDown(KeyCode.Escape) && string.IsNullOrEmpty(Input.compositionString)) Close();
    }

    private void Close()
    {
        gameObject.SetActive(false);
        Destroy(gameObject);
    }
}
