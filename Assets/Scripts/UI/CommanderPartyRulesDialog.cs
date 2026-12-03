using UnityEngine;
using UnityEngine.UI;

public sealed class CommanderPartyRulesDialog : MonoBehaviour
{
    internal static string EntryLabel => DeckCompanion.Text("模式规则", "Mode rules", "モードのルール");
    private Transform owner;

    internal static void Show(Transform source, string key)
    {
        string overview = OnlineLobbyPanel.EventDescription(key);
        if (string.IsNullOrEmpty(overview)) return;
        var canvas = ReplayWidgets.Canvas("CommanderPartyRules", 20000);
        var dialog = canvas.gameObject.AddComponent<CommanderPartyRulesDialog>();
        dialog.owner = source;
        var shade = ReplayWidgets.Panel(canvas.transform, "Backdrop", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        const float width = 920;
        const float column = width - 88;
        var sheet = ReplayWidgets.Panel(shade, "Sheet", 0, 0, width, 430, MenuVisualTheme.Recess);
        var heading = ReplayWidgets.Label(sheet, OnlineLobbyPanel.EventName(key), 0, 0, column, 66, 30);
        MenuVisualTheme.StyleDeckDialogSurface(sheet, heading);
        var surface = sheet.GetComponent<Image>();
        surface.sprite = null;
        surface.color = MenuVisualTheme.ArchivePanel;
        var body = ReplayWidgets.Label(sheet, overview + "\n\n" + Details(key), 0, 0, column, 290, 23, TextAnchor.UpperLeft);
        body.GetComponent<PreferenceText>().KeepVerticalBounds = true;
        body.supportRichText = false;
        body.horizontalOverflow = HorizontalWrapMode.Wrap;
        Canvas.ForceUpdateCanvases();
        float height = Mathf.Max(340, 72 + 28 + Mathf.Ceil(body.preferredHeight) + 100);
        sheet.sizeDelta = new Vector2(width,height);
        body.rectTransform.anchorMin = new Vector2(0,0);
        body.rectTransform.anchorMax = Vector2.one;
        body.rectTransform.offsetMin = new Vector2(44,84);
        body.rectTransform.offsetMax = new Vector2(-44,-100);
        var close = ReplayWidgets.Button(sheet, DeckCompanion.Text("关闭","Close","閉じる"), width/2-112, 40-height/2, 144, dialog.Close);
        MenuVisualTheme.StyleDeckTool(close);
        MenuVisualTheme.StyleRulesDialogFrame(sheet);
        var area = ((RectTransform)canvas.transform).rect;
        sheet.localScale = Vector3.one * Mathf.Min(1f,(area.width-32)/width,(area.height-32)/height);
    }

    private static string Details(string key) => key switch
    {
        OnlineRoomConfig.Arkenstone => DeckCompanion.Text("宝石无主时，首先以生物对玩家造成战斗伤害的人得到它。宝石有主后，对持有者造成生物战斗伤害即可夺取。每位玩家分别累计自己的胜利点。","When the stone is unclaimed, deal combat damage to a player with a creature to claim it. Once claimed, deal creature combat damage to its holder to take it. Each player keeps their own points.","宝石が無主なら、クリーチャーでプレイヤーに戦闘ダメージを与えて獲得します。その後は所持者に戦闘ダメージを与えて奪います。勝利点は各自が保持します。"),
        OnlineRoomConfig.Loki => DeckCompanion.Text("英雄按座次轮流取得法术时机。英雄施放咒语后，先询问洛基，再询问其余英雄，施放者最后响应。每结算一个堆叠物件，剩下的物件仍可响应。","Heroes take turns acting at sorcery speed. After a hero casts, Loki responds first, then the other heroes, and the caster last. Players can respond again after each stack object resolves.","英雄は席順にソーサリーを唱える機会を得ます。英雄が唱えたらロキ、他の英雄、唱えた英雄の順に対応します。スタックの各項目の解決後にも対応できます。"),
        OnlineRoomConfig.Nauctis => DeckCompanion.Text("雄伟大洋的祝福会在你的第一个行动阶段开始时派出一个3/3红色鲨鱼。本回合你的下一个生物咒语获得吞噬3；若该生物进场时吞噬过生物，它便深潜，直到它作为攻击者造成战斗伤害为止。","In the Grand Marine, create a 3/3 red Shark at the start of your first main phase. Your next creature spell this turn gains devour 3. If it devoured a creature, it cannot be blocked until it deals combat damage while attacking.","雄大なる海では最初のメイン・フェイズの開始時に赤の3/3のサメを生成します。このターンの次のクリーチャー呪文は貪食3を得ます。貪食したなら、攻撃して戦闘ダメージを与えるまでブロックされません。"),
        OnlineRoomConfig.Dragonstorm => DeckCompanion.Text("施放主将、龙咒语、从手上施放法术力值至少为4的非生物咒语，或以生物对对手造成战斗伤害，均可积累指示物。每个自己的回合可于法术时机花费一次。结束步骤检查全桌总数。","Gain counters by casting your commander, a Dragon spell, or a noncreature spell of mana value 4 or greater from hand, or by dealing creature combat damage to an opponent. Spend counters once on your turn at sorcery speed. Count the table’s counters at the end step.","統率者やドラゴン、または手札からマナ総量4以上の非クリーチャー呪文を唱えるか、対戦相手にクリーチャーで戦闘ダメージを与えるとカウンターを得ます。自分のターンに1回、ソーサリーのタイミングで使えます。終了ステップに全員の合計を確認します。"),
        OnlineRoomConfig.Pizza => DeckCompanion.Text("只有未操控神秘披萨时才领取新披萨。它同时是食品和武具，佩带费用为一点通用法术力。送达是可选的，奖励结算后将披萨放回共用披萨牌库底。","Receive a pizza only if you do not control one. It is both Food and Equipment with equip {1}. Delivery is optional. After resolving the reward, put the pizza on the bottom of the shared pizza deck.","ピザを操っていない場合のみ次のピザを受け取ります。食物かつ装備品で装備コストは{1}。配達は任意で、報酬の解決後に共通デッキの一番下に置きます。"),
        OnlineRoomConfig.MiddleEarth => DeckCompanion.Text("每当主将进场，获得阵营奖励；若是你的主将，再抓一张牌。各类戒指的格数全桌共用。陷入诱惑后阵营异能失效；抓牌步骤后失去4点生命，可以支付两点通用法术力翻回。若如此作，每位对手抓一张牌，本回合你不能再选戒。","Gain your faction benefit when a commander enters and draw a card if it was yours. Ring tracks are shared. While tempted, your faction ability is inactive. After your draw step lose 4 life, then you may pay {2} to flip back. If you do, each opponent draws and you cannot choose a ring this turn.","統率者が出ると陣営の恩恵を得て、自分の統率者ならさらに1枚引きます。指輪の枠は共通です。誘惑面では陣営能力を失います。ドロー後に4点を失い、{2}で表に戻せます。戻したら各対戦相手が1枚引き、このターンは指輪を選べません。"),
        OnlineRoomConfig.Frontier => DeckCompanion.Text("结束步骤分配两枚赏金。守法市民每回合限一次，可于法术时机抢劫地点。市民以生物对逃犯造成战斗伤害时抓一张牌，逃犯每枚赏金失去1点生命，然后清空赏金。","Place two bounty counters each end step. A citizen can rob a locale once a turn at sorcery speed. When a citizen deals creature combat damage to an outlaw, the citizen draws and the outlaw loses 1 life per bounty, then removes their bounties.","終了ステップに賞金を2個置きます。市民は各ターン1回ソーサリーのタイミングで場所を襲撃できます。市民が逃亡者にクリーチャーで戦闘ダメージを与えたら1枚引き、逃亡者は賞金1個につき1点を失って賞金を取り除きます。"),
        OnlineRoomConfig.Heroes => DeckCompanion.Text("未操控英雄衍生物时，可于法术时机支付两点通用法术力招募一个1/1英雄，每回合限一次。操控英雄时，在自己的结束步骤依次检查任务：造成战斗伤害、施放至少两个咒语、操控四个生物、操控六个地、让英雄打中玩家。","If you control no Hero token, pay {2} at sorcery speed once per turn to recruit a 1/1 Hero. With a Hero, check the next quest at your end step: combat damage to an opponent, two spells, four creatures, six lands, then a Hero dealing combat damage to a player.","英雄トークンがいないなら各ターン1回、ソーサリーのタイミングで{2}を払い1/1の英雄を生成できます。英雄がいる自分の終了ステップに、対戦相手への戦闘ダメージ、呪文2つ、クリーチャー4体、土地6枚、英雄の攻撃命中を順に達成します。"),
        OnlineRoomConfig.Ixalan => DeckCompanion.Text("从欧拉兹卡出发。每层要求的咒语法术力值依次为至少3、4、5。自己的结束步骤检查推进条件，进入空地点时立即获得奖励。抵达内阳后，选一位尚未被选择的神，永久获得其祝福。","Start in Orazca. The spell thresholds on successive levels are mana values 3, 4 and 5. Check at your end step and claim a vacant site’s reward immediately. At the Inner Sun, choose an unclaimed god for a permanent blessing.","オラーズカから出発。呪文のマナ総量の条件は階層順に3、4、5以上。自分の終了ステップに判定し、空いている場所の報酬をすぐ得ます。内なる太陽では未選択の神から永続的な祝福を得ます。"),
        _ => ""
    };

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
