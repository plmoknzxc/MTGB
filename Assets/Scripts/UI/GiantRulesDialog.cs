using UnityEngine;
using UnityEngine.UI;

public sealed class GiantRulesDialog : MonoBehaviour
{
    internal static string EntryLabel => DeckCompanion.Text("玩法说明", "Rules", "ルール");
    internal static string Title => DeckCompanion.Text("双头巨人规则", "Two-Headed Giant rules", "双頭巨人戦のルール");
    private Transform owner;
    private int openDraftSeats;
    private System.Func<DraftHand> readHand;
    private DraftHand handAtOpen;

    private static RectTransform CreateSheet(Transform source, string title)
    {
        var canvas = ReplayWidgets.Canvas("GiantRulesDialog", 20000);
        var dialog = canvas.gameObject.AddComponent<GiantRulesDialog>();
        dialog.owner = source;
        var shade = ReplayWidgets.Panel(canvas.transform, "Backdrop", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        var sheet = ReplayWidgets.Panel(shade, "Sheet", 0, 0, 1040, 604, MenuVisualTheme.Recess);
        Canvas.ForceUpdateCanvases();
        FitSheet(sheet);
        var heading = ReplayWidgets.Label(sheet, title, 0, 0, 800, 66, 32);
        MenuVisualTheme.StyleDeckDialogSurface(sheet, heading);
        var close = ReplayWidgets.Button(sheet, DeckCompanion.Text("关闭","Close","閉じる"), 0, 0, 144, dialog.Close);
        var closeRect = (RectTransform)close.transform;
        closeRect.anchorMin = closeRect.anchorMax = Vector2.one;
        closeRect.anchoredPosition = new Vector2(-102, -37);
        MenuVisualTheme.StyleDeckTool(close);
        return sheet;
    }

    private static void FitSheet(RectTransform sheet)
    {
        var area = ((RectTransform)sheet.GetComponentInParent<Canvas>().transform).rect;
        sheet.localScale = Vector3.one * Mathf.Min(1f, (area.width - 32) / sheet.rect.width,
            (area.height - 32) / sheet.rect.height);
    }

    private static void AddRow(RectTransform sheet, float y, string label, string body, int fontSize)
    {
        var caption = ReplayWidgets.Label(sheet, label, -400, y-12, 174, 124, 23, TextAnchor.UpperLeft);
        caption.color = MenuVisualTheme.MainAccent;
        var text = ReplayWidgets.Label(sheet, body, 88, y-12, 792, 124, fontSize, TextAnchor.UpperLeft);
        text.GetComponent<PreferenceText>().KeepVerticalBounds = true;
        text.resizeTextForBestFit = false;
        text.horizontalOverflow = HorizontalWrapMode.Wrap;
    }

    internal static void ShowDraft(Transform source,string title,string table,string packs,string picks)
    {
        ShowDraftRows(source, title+"规则",
            ("同桌玩家", table), ("开包", packs),
            ("取牌与传包", picks+"三包依次向左、向右、向左传。"),
            ("组牌", "主牌至少40张，可自由加入基本地。其余抓到的牌作为备牌。"));
    }

    private static GiantRulesDialog ShowDraftRows(Transform source, string title, params (string label, string body)[] rows)
    {
        var sheet = CreateSheet(source, title);
        float top = 98;
        foreach (var row in rows) {
            var caption = Place(row.label, 32, 163, 23);
            caption.color = MenuVisualTheme.MainAccent;
            var body = Place(row.body, 208, 800, 21);
            top += Mathf.Max(caption.rectTransform.rect.height, body.rectTransform.rect.height) + 22;
        }
        sheet.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, top + 8);
        FitSheet(sheet);
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
        var dialog = sheet.GetComponentInParent<GiantRulesDialog>();
        if (source.GetComponentInParent<DraftPicker>() is DraftPicker picker)
            dialog.readHand = () => picker.CurrentHand;
        else if (source.TryGetComponent<DraftPodPanel>(out _))
            dialog.readHand = () => OnlineMatchService.Instance?.LocalDraftHand;
        dialog.handAtOpen = dialog.readHand?.Invoke();
        return dialog;

        Text Place(string value, float left, float width, int fontSize)
        {
            var text = ReplayWidgets.Label(sheet, value, 0, 0, width, 40, fontSize, TextAnchor.UpperLeft);
            var rect = text.rectTransform;
            rect.anchorMin = rect.anchorMax = rect.pivot = Vector2.up;
            rect.anchoredPosition = new Vector2(left, -top);
            rect.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, Mathf.Ceil(text.preferredHeight) + 2);
            return text;
        }
    }

    internal static void ShowConspiracy(Transform source,int seats,bool requireFull)
    {
        string grouping=seats>5 ? $"分成{CommanderDraft.Tables(seats)}。准备前可与另一桌换位。" : $"抓完后，{seats} 人同桌对战。";
        ShowDraftRows(source,"诡局轮抓规则",
            ("轮抓席位",$"{seats} 人轮抓，每人三包。"+(requireFull ? "真人坐满后开始。" : "空位由 AI 补齐。")),
            ("轮抓异能","按提示展示、选色或记下牌名。移出的牌不进牌池。"),
            ("组牌","主牌至少 40 张，可补充基本地。诡局牌从统帅区开始。"),
            ("对战分桌",grouping),
            ("自由混战","每人 20 点生命，其他牌手都是对手。\n不同生物可以攻击不同对手，最后留下的牌手获胜。"));
    }

    private static void ShowCommanderDraft(Transform source, int draftSeats, string setCode)
    {
        int seats=Mathf.Clamp(draftSeats,4,8);
        string grouping=seats>5 ? $"抓完分为{CommanderDraft.Tables(seats)}，准备前可申请换桌。" : $"抓完后，{seats} 人同桌对战。";
        string partners=setCode switch {
            "CMR" => "两位具有「拍档」的主将可以搭档。",
            "CLB" => "具有「选择身世」的主将可与一张传奇身世结界搭档。",
            "CMM" => "本系列中，标识色为单色或无色的主将均视为具有「拍档」。",
            _ => "双主将须符合所选系列的搭档规则。"
        };
        string extra=setCode=="CLB" ? "无面者" : "虹彩魔笛手";
        string fallback=System.Array.IndexOf(CommanderDraft.Sets,setCode)>=0
            ? $"可额外选用至多两张《{extra}》作主将，分别选色。"
            : "组牌时可额外补入至多两张本系列的可选色主将。";
        var dialog=ShowDraftRows(source, "指挥官轮抽规则",
            ("轮抽与分桌", $"{seats} 人轮抽，共 {seats*LimitedDraft.Rounds} 包。联机可选 AI 补位。\n{grouping}"),
            ("取牌与传包", "每人三包，每包 20 张。每手取两张，传出余牌。\n第一、三包向左传，第二包向右传。"),
            ("选择主将", partners+"\n"+fallback),
            ("组牌", "主牌与主将合计至少 60 张，同名牌可重复使用。\n所有牌须符合主将的标识色，可自由补充符合条件的基本地。"),
            ("多人对战", "每人以 40 点生命开始，同桌自由混战。\n受到同一位主将累计 21 点战斗伤害即落败。"));
        if (OnlineMatchService.Instance?.HasJoinedLobby==true) dialog.openDraftSeats=seats;
    }

    internal static void Show(Transform source, string format, bool skipDeckCheck, int draftSeats = LimitedDraft.MinSeats, string setCode = null)
    {
        if (!Application.isPlaying) return;
        if (format==LimitedDraft.Commander) {
            ShowCommanderDraft(source,draftSeats,setCode);
            return;
        }
        if (LimitedDraft.IsRochester(format)) {
            int seats=Mathf.Clamp(draftSeats,LimitedDraft.MinSeats,LimitedDraft.StandardSeats);
            var picks=new int[15];
            for (int i=0;i<picks.Length;i++) picks[i]=LimitedDraft.SnakeOffset(i,seats)+1;
            var dialog=ShowDraftRows(source, $"{LimitedDraft.RochesterTitle} · {seats} 人桌",
                ("公开选牌", $"共三轮，每轮 {seats} 包，全桌共 {3*seats} 包。" +
                    (LimitedDraft.IsCube(format) ? "从 Cube 随机分包，每包 15 张。" : "按所选系列的顺序开包。") +
                    "\n一次摊开一包，全桌都能看到每个人取走的牌。"),
                ("谁先选", seats==2 ? "首包由 1 号位先选，之后每包换人先选。" :
                    $"开包的人先选。第一、三轮从 1 号位到 {seats} 号位依次开包。\n第二轮从 {seats} 号位到 1 号位倒序开包。"),
                ("折返取牌", seats==2 ? "先选的人拿一张，对方拿两张。\n之后双方轮流拿两张，只剩一张就拿一张。" :
                    "沿开包方向每人取一张，最后一人连取两张后反向。\n回到开包人时若还有牌，就再次折返，直到本包取完。"),
                ("首包示例", "以 15 张为例，按以下座号依次取牌。\n"+string.Join("→",picks)),
                ("组牌与对战", "主牌至少40张，可自由加入基本地，其余牌作为备牌。\n空席由 AI 补齐，组好牌后进行一对一对战。"));
            if (OnlineMatchService.Instance?.HasJoinedLobby==true) dialog.openDraftSeats=seats;
            return;
        }
        if (format == LimitedDraft.Omniscience) {
            ShowDraftRows(source, "全知全能轮抓规则",
                ("轮抓与组牌", $"{LimitedDraft.TableSeats(format,false,draftSeats)} 人同桌，每人三包，每手一张，依次向左、向右、向左传。\n主牌至少40张，可自由加入基本地。"),
                ("起手与调度", "起手抓三张，每次调度也抓三张。\n保留手牌后，每调度一次，就将一张手牌置于牌库底。"),
                ("免费施放", "从手上施放咒语时，可不支付其法术力费用，此时 X 为 0。\n仍须遵守施放时机，并支付额外费用。"),
                ("徽记产费", "点击「徽记产费」，获得五种颜色的法术力各一点。\n每回合限一次，对手的回合也可启动。"));
            return;
        }
        bool commander = format == "commander";
        var sheet = CreateSheet(source, Title);
        void Row(float y,string label,string body) => AddRow(sheet,y,label,body,23);
        Row(161, DeckCompanion.Text("队伍与生命","Teams and life","チームとライフ"), commander
            ? DeckCompanion.Text("1、2 号席对阵 3、4 号席。\n指挥官双头巨人每队共享60点初始生命。","Seats 1–2 face seats 3–4. Each Commander team starts with 60 shared life.","1・2番席対3・4番席。統率者戦では各チームが60点のライフを共有します。")
            : DeckCompanion.Text("1、2 号席对阵 3、4 号席。\n构筑双头巨人每队共享30点初始生命。","Seats 1–2 face seats 3–4. Each Constructed team starts with 30 shared life.","1・2番席対3・4番席。構築戦では各チームが30点のライフを共有します。"));
        Row(55, DeckCompanion.Text("组牌","Deckbuilding","デッキ構築"), skipDeckCheck
            ? DeckCompanion.Text("已开启「不检查卡组」，本局跳过构筑合法性检查。","Deck checks are off for this match.","この対戦ではデッキの構築条件を検査しません。")
            : commander
            ? DeckCompanion.Text("每人各带一副合法的百张指挥官牌组。\n同名牌的数量限制按各自的牌组计算。","Each player brings a legal 100-card Commander deck. Teammates may include the same card in their respective decks.","各自が適正な100枚の統率者デッキを使用します。チームメイト同士で同じカードを採用できます。")
            : format == "none"
                ? DeckCompanion.Text("每人主牌至少60张，备牌最多15张。\n可使用禁牌，也可与队友使用同名牌。\n单副牌仍适用通常的同名牌上限。","60+ main and up to 15 sideboard cards. Normal per-deck copy limits apply. Teammates may share names and use banned cards.","メイン60枚以上、サイド15枚まで。各デッキの枚数制限は通常通り。禁止カードや味方と同名のカードも使用可能です。")
                : DeckCompanion.Text("每人主牌至少60张，不能带备牌。\n除基本地外，同名牌只能由一位队友使用。\n《入圣空民伟代》禁用。","At least 60 main-deck cards each. No sideboards. Only basic lands may appear in both decks. Erayo, Soratami Ascendant is banned.","各自メイン60枚以上。サイドボード不可。基本土地以外の同名カードはチーム内の1人のみ使用可能。《上位の空民、エラヨウ》は禁止です。"));
        Row(-88, DeckCompanion.Text("团队回合","Team turns","共有ターン"),
            DeckCompanion.Text("队友共用回合，先手队跳过第一次抓牌步骤。\n双方队员各自使用自己的手牌、永久物和法术力。","Teammates take their turns together. The starting team skips its first draw step. Hands, permanents and mana belong to individual players.","チームでターンを共有し、先攻チームは最初のドロー・ステップを飛ばします。手札・パーマネント・マナは各自が管理します。"));
        Row(-194, DeckCompanion.Text("战斗与胜负","Combat and victory","戦闘と勝敗"),
            DeckCompanion.Text("全队一起宣告攻击和阻挡，你可以替队友阻挡。\n一名队员落败，整队便落败。","The team declares attackers and blockers together. You may block for your teammate. If one teammate loses, the team loses.","チームで攻撃・ブロックを宣言し、味方を守ることができます。どちらかが敗北すると、チーム全体が敗北します。"));
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
    }

    private void Update()
    {
        if (owner == null || !owner.gameObject.activeInHierarchy || Input.GetKeyDown(KeyCode.Escape)) { Close();return; }
        // The rules overlay covers the clock. Dismiss it when timed drafting
        // starts or a new decision reaches this seat, never on a same-pick sync.
        if (readHand?.Invoke() is { timed: true, finished: false } hand &&
            (handAtOpen == null || handAtOpen.id != hand.id || !hand.waiting && handAtOpen.revision != hand.revision)) {
            Close();
            return;
        }
        if (openDraftSeats==0) return;
        var config=OnlineMatchService.Instance?.LobbyState?.config;
        if (config!=null && config.draftSeats!=openDraftSeats && (config.formatId==LimitedDraft.Commander
            ? CommanderDraft.ValidSeats(config.draftSeats) : LimitedDraft.IsRochester(config.formatId) && LimitedDraft.ValidSeats(config.draftSeats))) {
            Close();
            Show(owner,config.formatId,false,config.draftSeats,config.sealedBoosters?.Length>0 ? config.sealedBoosters[0] : null);
        }
    }

    private void Close()
    {
        gameObject.SetActive(false);
        Destroy(gameObject);
    }
}
