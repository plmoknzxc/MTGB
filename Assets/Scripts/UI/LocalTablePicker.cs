using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using Card = SaTableSetup.Card;
using Section = SaTableSetup.Section;
using static DeckCompanion;

// A disposable editor for this one match. Cancel never changes the active setup.
internal sealed class LocalTablePicker
{
    private const int PageSize = 8;
    private readonly SaTableSetup draft;
    private readonly DeckDefinition[] decks;
    private readonly RectTransform backdrop, sheet;
    private readonly Action<SaTableSetup> accept;
    private readonly bool publicRoom;
    private readonly Text status;
    private RectTransform body;
    private Section section;
    private int seat, page, selectedPage;
    private Card pending;
    private string firstName;
    private string[] choices;
    private readonly string[] tabs = {
        Text("时空竞逐","Planechase","プレインチェイス"),Text("魔王","Archenemy","魔王"),
        Text("先锋","Vanguard","ヴァンガード"),Text("诡局","Conspiracy","策略")
    };

    internal static string Title => Text("变体牌组","Variant decks","追加デッキ");
    internal static void Room(RectTransform root, int seats, SaTableSetup source, Action<SaTableSetup> accept = null)
    {
        var slots = new DeckDefinition[seats];
        new LocalTablePicker(root, slots, source, accept, true);
    }

    internal LocalTablePicker(RectTransform root, DeckDefinition[] decks, SaTableSetup source, Action<SaTableSetup> accept)
        : this(root, decks, source, accept, false) { }

    private LocalTablePicker(RectTransform root, DeckDefinition[] decks, SaTableSetup source, Action<SaTableSetup> accept, bool publicRoom)
    {
        this.publicRoom = publicRoom;
        this.decks = decks;
        this.accept = accept;
        draft = new SaTableSetup(decks.Length);
        if (source != null)
            for (int i = 0; i < decks.Length; i++) draft.seats[i].AddRange(source.seats[i]);
        backdrop = ReplayWidgets.Panel(root, "LocalTablePicker", 0, 0, 0, 0, new Color(.025f,.024f,.04f,.9f));
        backdrop.anchorMin = Vector2.zero;
        backdrop.anchorMax = Vector2.one;
        sheet = ReplayWidgets.Panel(backdrop, "Sheet", 0, 0, 1260, 844, MenuVisualTheme.Recess);
        Canvas.ForceUpdateCanvases();
        sheet.localScale = Vector3.one * Mathf.Clamp(Mathf.Min((root.rect.width-24)/1260, (root.rect.height-24)/844), .1f, 1);
        MenuVisualTheme.StyleArchiveLintel(sheet, 78, .48f);
        var title = ReplayWidgets.Label(sheet, Title, -385, 381, 430, 50, 30);
        MenuTypography.Use(title, MenuTypography.Face.Heading);
        if (accept == null)
            Button(sheet, "Close", Text("关闭","Close","閉じる"), 510, 381, 180, Close);
        else BuildEditorButtons();
        status = ReplayWidgets.Label(sheet, "", 0, -380, 1200, 62, 19);
        status.color = MenuVisualTheme.Warning;
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
        Draw();
    }

    private void BuildEditorButtons()
    {
        Button(sheet, "Reset", Text("全部清空","Clear all","全解除"), 100, 381, 180, () => {
            foreach (var row in draft.seats) row.Clear();
            ResetPages();
        });
        Button(sheet, "Cancel", Text("取消","Cancel","キャンセル"), 305, 381, 180, Close);
        Button(sheet, "Apply", Text("应用","Apply","適用"), 510, 381, 180, () => {
            if (pending != null) {
                status.text = Text("请先指定议程牌名或返回。","Finish naming cards or go back.","カード名を指定するか戻ってください。");
                return;
            }
            string problem = draft.Problem();
            if (problem != null) { status.text = problem; return; }
            accept(draft.Count == 0 ? null : draft);
            Close();
        }, true);
    }

    private static Button Button(Transform parent, string id, string label, float x, float y, float width, Action action, bool primary=false)
    {
        var result = ReplayWidgets.Button(parent, label, x, y, width, action);
        result.name = id;
        MenuVisualTheme.StyleDeckTool(result, primary);
        var caption = result.GetComponentInChildren<Text>();
        caption.horizontalOverflow = HorizontalWrapMode.Wrap;
        caption.verticalOverflow = VerticalWrapMode.Truncate;
        return result;
    }
    private void Close()
    {
        backdrop.gameObject.SetActive(false);
        UnityEngine.Object.Destroy(backdrop.gameObject);
    }
    private void ResetPages()
    {
        selectedPage = 0;
        StopNaming();
    }
    private void StopNaming()
    {
        page = 0;
        pending = null;
        firstName = null;
        Draw();
    }

    private void Draw()
    {
        if (body != null)
        {
            body.gameObject.SetActive(false);
            UnityEngine.Object.Destroy(body.gameObject);
        }
        body = ReplayWidgets.Rect(sheet, "Body", 0, 0, 1260, 844);
        for (int i = 0; i < decks.Length; i++)
        {
            int index = i;
            float width = 1210f / decks.Length;
            string name = publicRoom ? (draft.Archenemy == i+1 ? tabs[1] : Text("席位","Seat","席")) : decks[i].name;
            Button(body, "Seat"+(i+1), $"#{i+1}  {name}  ({draft.seats[i].Count})",
                -605+width*(i+.5f), 300, width-10, () => { seat = index; ResetPages(); }, seat==index);
        }
        int tabCount = publicRoom ? 3 : tabs.Length;
        float tabWidth = 1208f / tabCount;
        for (int i = 0; i < tabCount; i++)
        {
            var tab = (Section)i;
            Button(body, tab.ToString(), tabs[i]+"  "+draft.Cards(seat,tab).Count(), -604+tabWidth*(i+.5f), 235, tabWidth-10,
                () => { section = tab; ResetPages(); }, tab==section);
        }
        string info = section switch {
            Section.Planes => Text("共享一副至少 40 张，或每席至少 10 张。现象每席最多 2 张。","Shared deck 40+, or 10+ per seat. Up to two phenomena per player.","共用40枚以上または各席10枚以上。現象は1人につき2枚まで。"),
            Section.Schemes => Text("一席担任魔王并先手，额外获得 20 点生命。至少 20 张阴谋，同名至多 2 张。","One archenemy goes first with +20 life. Use 20+ schemes, up to two of each.","魔王は先攻でライフ+20。計略は20枚以上、同名は2枚まで。"),
            Section.Vanguards => Text("每席可选一张先锋。再次选择可替换。","Choose up to one Vanguard per seat. Pick another to replace it.","各席1枚まで。選び直すと入れ替わります。"),
            _ => Text("本局练习用。隐藏议程可从所选主牌中指定牌名。","For this practice game. Name main-deck cards for hidden agendas.","この対戦専用。秘策ではメインデッキのカード名を選びます。")
        };
        if (pending != null) info = Label(pending)+"  ·  "+Text("指定牌名","Name a card","カード名を指定")+
            (firstName == null ? "" : "  1. "+GamePreferences.CardFaceName(firstName));
        ReplayWidgets.Label(body, info, 0, 170, 1200, 58, 19);
        Color ink = MenuVisualTheme.ArchivePanel;
        ReplayWidgets.Panel(body, "Choices", -305, -104, 600, 478, ink);
        ReplayWidgets.Panel(body, "Selected", 305, -104, 600, 478, ink);
        if (accept == null)
        {
            var list = draft.Cards(seat, section).ToArray();
            for (int i = 0; i < 2*PageSize; i++)
            {
                int at = page*2*PageSize+i;
                if (at >= list.Length) break;
                ReplayWidgets.Label(body,Label(list[at]),i%2 == 0 ? -305 : 305,100-(i/2)*52,568,48,20,TextAnchor.MiddleLeft);
            }
            if (list.Length == 0)
                status.text = Text("本席未设置此类牌。","No cards of this type at this seat.","この席では未設定です。");
            else
            {
                status.text = Text("房间公开配置","Public room settings","公開ルーム設定");
                Pager(0,page,(list.Length+1)/2,p=>{page=p;Draw();});
            }
            return;
        }
        if (pending != null)
        {
            for (int i = 0; i < PageSize && page*PageSize+i < choices.Length; i++)
            {
                string name = choices[page*PageSize+i];
                Button(body, "Name"+i, GamePreferences.CardFaceName(name), -305, 100-i*52, 580, () => ChooseName(name));
            }
            Pager(-305, page, choices.Length, p => { page = p; Draw(); });
            Button(body, "StopNaming", Text("返回","Back","戻る"), -305, -310, 250, StopNaming);
        }
        else
        {
            var available = SaTableSetup.ByName.Values.Where(c => c.section == section)
                .OrderBy(c => c.name,StringComparer.Ordinal).ToArray();
            for (int i = 0; i < PageSize && page*PageSize+i < available.Length; i++)
            {
                var card = available[page*PageSize+i];
                int count = draft.Cards(seat,section).Count(c => c == card);
                Button(body, "Add"+i, "+  "+Label(card), -305, 100-i*52, 580, () => Add(card))
                    .interactable = section == Section.Conspiracies ? draft.Cards(seat,section).Count() < 500 :
                        section == Section.Schemes ? count < 2 : count == 0;
            }
            Pager(-305, page, available.Length, p => { page = p; Draw(); });
            if (section == Section.Planes || section == Section.Schemes)
                Button(body,"Fill",Text("自动补齐","Auto-fill","自動補充"), -305,-310,250,()=>Fill(available));
            else ReplayWidgets.Label(body, tabs[(int)section], -305,-310,250,48,18,TextAnchor.MiddleCenter);
        }
        var selected = draft.seats[seat].Where(p => p.card.section == section).ToArray();
        selectedPage = Mathf.Min(selectedPage, Mathf.Max(0,(selected.Length-1)/PageSize));
        for (int i = 0; i < PageSize && selectedPage*PageSize+i < selected.Length; i++)
        {
            var pick = selected[selectedPage*PageSize+i];
            string named = string.Join(" / ",pick.names.Select(n => GamePreferences.CardFaceName(n)));
            Button(body,"Remove"+i, "−  "+Label(pick.card)+(named.Length == 0 ? "" : " · "+named),
                305,100-i*52,580,()=>{ draft.seats[seat].Remove(pick); Draw(); });
        }
        Pager(305, selectedPage, selected.Length, p=>{ selectedPage = p; Draw(); });
        Button(body,"ClearSection",Text("清空本栏","Clear section","この欄を解除"),305,-310,250,()=>{
            draft.seats[seat].RemoveAll(p => p.card.section == section);
            ResetPages();
        });
        status.text = draft.Problem() ?? (publicRoom
            ? Text("左侧添加，右侧移除。房间内所有人均可查看配置。","Add on the left, remove on the right. These settings are public.","左で追加、右で削除。ルーム内の全員が閲覧できます。")
            : Text("左侧添加，右侧移除。仅用于本次本地对战。","Add on the left, remove on the right. Local match only.","左で追加、右で削除。この対戦のみに適用。"));
    }

    private void Pager(float center, int current, int total, Action<int> set)
    {
        int pages = Mathf.Max(1, (total+PageSize-1)/PageSize);
        string id = center < 0 ? "Available" : "Selected";
        Button(body, id+"Prev", "‹", center-244,-310,86,()=>set(current-1)).interactable = current > 0;
        Button(body, id+"Next", "›", center+244,-310,86,()=>set(current+1)).interactable = current+1 < pages;
        ReplayWidgets.Label(body,$"{current+1}/{pages}",center-164,-310,74,44,16,TextAnchor.MiddleCenter);
    }

    private static string Label(Card card) =>
        (card.phenomenon ? Text("现象 · ","Phenomenon · ","現象 · ") : "") +
        Text(string.IsNullOrWhiteSpace(card.zh) ? card.name : card.zh, card.name, GamePreferences.CardFaceName(card.name));

    private void Fill(Card[] available)
    {
        int target = section == Section.Schemes ? 20 :
            Enumerable.Range(0,decks.Length).Any(i => i != seat && draft.Cards(i,section).Any()) ? 10 : 40;
        var current = draft.Cards(seat,section).ToHashSet();
        int needed = Mathf.Max(0, target-draft.Cards(seat,section).Count());
        foreach (var card in available.Where(c => !c.phenomenon && !current.Contains(c)).Take(needed))
            draft.seats[seat].Add((card,Array.Empty<string>()));
        Draw();
    }
    private void Add(Card card)
    {
        if (card.key == "CN2/10" && decks[seat].cards.Any(e =>
            DeckRepository.ResolveCard(e,CardDatabaseRepository.LoadAll())?.HasSupertype(CardSupertype.Basic) == true))
        {
            status.text = Text("君临全城的起始牌组不能含有基本地。","Sovereign's Realm requires a deck without basic lands.","君主の領域のデッキには基本土地を入れられません。");
            return;
        }
        if (card.agendas > 0)
        {
            var catalog = CardDatabaseRepository.LoadAll();
            choices = decks[seat].cards.Select(e => DeckRepository.ResolveCard(e,catalog)?.cardName)
                .Where(n => !string.IsNullOrWhiteSpace(n)).Distinct().OrderBy(n=>n,StringComparer.Ordinal).ToArray();
            if (choices.Length < card.agendas)
            {
                status.text = Text("主牌中没有足够的不同牌名。","Not enough distinct names in the main deck.","メインデッキに異なる名前が足りません。");
                return;
            }
            pending = card;
            page = 0;
        }
        else
        {
            if (section == Section.Vanguards) draft.seats[seat].RemoveAll(p => p.card.section == Section.Vanguards);
            draft.seats[seat].Add((card,Array.Empty<string>()));
            selectedPage = (draft.Cards(seat,section).Count()-1)/PageSize;
        }
        Draw();
    }

    private void ChooseName(string name)
    {
        if (pending.agendas == 2 && firstName == null)
        {
            firstName = name;
            choices = choices.Where(n => n != name).ToArray();
            page = 0;
            Draw();
            return;
        }
        draft.seats[seat].Add((pending, firstName == null ? new[]{name} : new[]{firstName,name}));
        selectedPage = (draft.Cards(seat,section).Count()-1)/PageSize;
        StopNaming();
    }
}
