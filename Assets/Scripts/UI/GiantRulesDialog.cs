using UnityEngine;
using UnityEngine.UI;

public sealed class GiantRulesDialog : MonoBehaviour
{
    internal static string EntryLabel => DeckCompanion.Text("玩法说明", "Rules", "ルール");
    internal static string Title => DeckCompanion.Text("双头巨人规则", "Two-Headed Giant rules", "双頭巨人戦のルール");
    private Transform owner;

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
        var area = ((RectTransform)canvas.transform).rect;
        sheet.localScale = Vector3.one * Mathf.Min(1f, (area.width - 32) / 1040, (area.height - 32) / 604);
        var heading = ReplayWidgets.Label(sheet, title, 0, 0, 800, 66, 32);
        MenuVisualTheme.StyleDeckDialogSurface(sheet, heading);
        var close = ReplayWidgets.Button(sheet, DeckCompanion.Text("关闭","Close","閉じる"), 418, 265, 144, dialog.Close);
        MenuVisualTheme.StyleDeckTool(close);
        return sheet;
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
        var sheet=CreateSheet(source,title+"规则");
        AddRow(sheet,151,"同桌玩家",table,21);
        AddRow(sheet,38,"开包",packs,21);
        AddRow(sheet,-75,"取牌与传包",picks+"三包依次向左、向右、向左传。",21);
        AddRow(sheet,-188,"组牌","用抓到的牌组成至少 40 张的主牌，可自由加入基本地。其余牌作为备牌。",21);
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
    }

    internal static void Show(Transform source, string format, bool skipDeckCheck)
    {
        if (!Application.isPlaying) return;
        bool omni = format == LimitedDraft.Omniscience;
        bool commander = format == "commander";
        var sheet=CreateSheet(source,omni ? "全知全能轮抓规则" : Title);
        void Row(float y,string label,string body) => AddRow(sheet,y,label,body,omni ? 21 : 23);
        if (omni) {
            Row(151,"轮抓与组牌","八人同桌，每人三包，每手取一张。\n三包依次向左、向右、向左传。主牌至少40张，基本地不限。");
            Row(38,"起手与调度","起手抓三张，每次调度也抓三张。\n保留手牌后，每调度过一次，就将一张手牌置于牌库底。");
            Row(-75,"免费施放","从手上施放咒语时，你可以不支付其法术力费用。\n仍须遵守施放时机并支付额外费用。以此法施放时，X 为 0。");
            Row(-188,"徽记产费","点击战场上的「徽记产费」，加白、蓝、黑、红、绿法术力各一点。\n每回合限一次，对手回合也可以启动。");
            MenuVisualTheme.StyleRulesDialogFrame(sheet);
            return;
        }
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
        if (owner == null || !owner.gameObject.activeInHierarchy || Input.GetKeyDown(KeyCode.Escape)) Close();
    }

    private void Close()
    {
        gameObject.SetActive(false);
        Destroy(gameObject);
    }
}
