using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using static DeckCompanion;
using Kind = CommanderBracketIndex.Kind;
using Finding = CommanderBracketIndex.Finding;

public sealed partial class MainMenuController
{
    private List<Finding> bracketFindings => review.findings;
    private Dictionary<string,CardDefinition> bracketCards => review.cards;
    private readonly Dictionary<string,Finding> bracketCardKinds = new(StringComparer.OrdinalIgnoreCase);
    private string bracketError;
    private void RefreshBracketCounts()
    {
        int bracket=DeckCommander.EffectiveBracket(currentDeck?.format,currentDeck?.commanderBracket ?? 0);
        review=currentDeck?.format=="commander" ? CommanderBracketReview.Evaluate(currentDeck,cards,bracket) : new CommanderBracketReview();
        bracketError=review.Violation(bracket);
        bracketCardKinds.Clear();
        foreach (var finding in bracketFindings)
            foreach (var name in finding.cards) bracketCardKinds.TryAdd(name,finding);
        RefreshBracketButton();
    }

    private static string FindingLabel(Finding finding)
    {
        int count=finding.cards.Length;
        string prefix=count==2 ? Text("两卡","Two-card ","2枚") : Text(count+"卡",count+"-card ",count+"枚");
        return finding.kind switch {
        Kind.Infinite => prefix+Text("无限","infinite","無限コンボ"),
        Kind.Win => prefix+Text("获胜","win","勝利コンボ"),
        Kind.TurnLoop => prefix+Text("回合循环","turn loop","無限ターン"),
        Kind.Land => Text(CommanderBracketReview.LandDenialLabel,"Mass land denial","大規模土地妨害"),
        Kind.MultipleTurns => Text("多个额外回合","Multiple extra turns","複数の追加ターン"),
        _ => Text("额外回合相关","Extra-turn card","追加ターン関連")
        };
    }

    private void OpenBracketTools()
    {
        if (currentDeck?.commanderBracket > 0) ShowBracketReview(0);
        else ShowBracketCatalog();
    }

    private void ShowBracketReview(int page)
    {
        int bracket = currentDeck.commanderBracket;
        const int perPage = 5;
        int total = deckGameChangers.Count+bracketFindings.Count;
        int pages = Math.Max(1,(total+perPage-1)/perPage);
        page = Mathf.Clamp(page,0,pages-1);
        // Reserve a stable number of rows across pages, including the shorter final page.
        const float rowHeight = 61;
        bool turnWarning=review.NeedsReview(bracket);
        bool comboHint=bracketFindings.Any(f=>f.cards.Length>2);
        float height = 310 + Mathf.Clamp(total,1,perPage)*rowHeight + (turnWarning || comboHint ? 53 : 0);
        float top = height*.5f;
        float controls = top - 116;
        float bottom = 54 - top;
        var panel = PickerPanel("CommanderBracketCatalog",Text("指挥官 · 分级检查","Commander · Bracket review","統率者 · ブラケット確認"),new Vector2(1240,height));
        DrawBracketCounts(panel,bracket,controls);
        PickerButton(panel,"OpenChangerList",Text("查看变局牌表","Game Changers","指定カード一覧"),new Vector2(467,controls),new Vector2(234,44),ShowBracketCatalog);

        string guide = bracket <= 3
            ? Text("不使用两卡终局组合、大规模毁地或锁地，不刻意获取多个额外回合。","No two-card finishes or mass land denial. Do not plan to take multiple extra turns.","2枚の決着コンボ、大規模土地妨害、意図的な複数の追加ターンは不可。")
            : bracket == 4
            ? Text("允许两卡组合和多个额外回合，不使用大规模毁地或锁地。","Two-card combos and multiple extra turns are allowed. No mass land denial.","2枚コンボと複数の追加ターンは可。大規模土地妨害は不可。")
            : Text("本级包含 cEDH，无额外分级限制。仍按所选禁表检查。","Includes cEDH. Only the selected format rules and ban list apply.","cEDHを含みます。選択中の禁止リストと通常の構築ルールが適用されます。");
        // The pace is a table expectation, never a minimum turn for a win.
        if (bracket is >= 1 and <= 4) {
            int turns = bracket == 4 ? 5 : 10 - bracket;
            guide = string.Format(Text("约{0}回合展开。","Expect about {0} turns to set up. ","展開の目安は約{0}ターン。"),turns) + guide;
        }
        int limit = CommanderBracketReview.GameChangerLimit(bracket);
        int fastLimit = CommanderBracketReview.FastManaLimit(bracket);
        bool excess = limit >= 0 && gameChangerCount > limit;
        bool fastExcess = fastLimit >= 0 && review.fastManaCount > fastLimit;
        string message = bracketError;
        if (excess && limit==0)
            message = Text("本级不能使用变局牌，请移除下列变局牌或调整分级。","Remove all Game Changers or change the bracket.","指定カードをすべて抜くか、ブラケットを変更してください。");
        else if (excess || fastExcess) {
            var reasons = new List<string>();
            if (excess) reasons.Add(string.Format(Text("变局牌超出 {0} 张","{0} Game Changers over the limit","指定カードが{0}枚超過"),gameChangerCount-limit));
            if (fastExcess) reasons.Add(fastLimit==0
                ? Text("本级不能使用永久物快费","This bracket bans permanent fast mana","このブラケットでは高速マナは禁止")
                : string.Format(Text("永久物快费超出 {0} 张","{0} fast mana over the limit","高速マナが{0}枚超過"),review.fastManaCount-fastLimit));
            message = string.Join("  ·  ",reasons);
        }
        else if (message!=null && bracketFindings.FirstOrDefault(f=>CommanderBracketReview.FindingViolation(f,bracket)!=null) is Finding blocked) {
            message=blocked.kind switch {
                Kind.Land => Text("本级不允许大规模毁地或锁地。","No mass land denial at this bracket.","このブラケットでは大規模土地妨害は禁止です。"),
                Kind.MultipleTurns or Kind.TurnLoop => Text("本级不允许刻意获取多个额外回合。","Do not plan to take multiple extra turns.","意図的な複数の追加ターンは禁止です。"),
                _ => Text("本级不允许两卡终局组合。","No two-card finishes at this bracket.","このブラケットでは2枚の決着コンボは禁止です。")
            };
        }
        var note = PickerText(panel,"ReviewGuide",message ?? guide,20,message != null ? BracketAlert : MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
        Place(note.rectTransform,new Vector2(0,top-180),new Vector2(1138,64));
        bool Fast(string n) => CommanderBracketReview.GameChangers[n]==CommanderBracketReview.Category.FastMana;
        var included = deckGameChangers.Keys.OrderByDescending(Fast).ThenBy(n=>CommanderBracketReview.GameChangers[n])
            .ThenBy(n=>n,StringComparer.OrdinalIgnoreCase).ToArray();
        for (int i=0;i<perPage && page*perPage+i<total;i++) {
            int index=page*perPage+i;
            float y = top-246-rowHeight*i;
            var bg=PickerImage(panel,"ReviewRow"+i,MenuVisualTheme.ArchivePanel);
            Place(bg.rectTransform,new Vector2(0,y),new Vector2(1178,57));
            bg.transform.SetAsFirstSibling();
            string category, name, status;
            bool alert;
            Finding combo = null;
            if (index < included.Length) {
                string key=included[index];
                alert=excess || Fast(key) && fastExcess;
                category=ChangerCategoryLabel(CommanderBracketReview.GameChangers[key]);
                name=GamePreferences.CardName(bracketCards[key]);
                if (deckGameChangers[key]>1) name+="  ×"+deckGameChangers[key];
                status = alert ? (limit==0 || Fast(key) && fastLimit==0
                    ? Text("分级禁用","Banned","禁止") : Text("数量超限","Over limit","上限超過"))
                    : Text("已加入","In deck","採用中");
            } else {
                var item=bracketFindings[index-included.Length];
                alert=CommanderBracketReview.FindingViolation(item,bracket)!=null;
                category=FindingLabel(item);
                name=string.Join("  +  ",item.cards.Take(3).Select(n=>GamePreferences.CardName(bracketCards[n])));
                if (item.cards.Length>3) name+="  …";
                if (item.cards.Length>2) combo=item;
                status=alert ? Text("分级禁用","Banned","禁止") : Text("仅供参考","For reference","参考");
            }
            var group=PickerText(panel,"ReviewGroup"+i,category,20,alert ? BracketAlert : MenuVisualTheme.MainAccent,TextAnchor.MiddleLeft);
            Place(group.rectTransform,new Vector2(-458,y),new Vector2(222,54));
            var entry=PickerText(panel,"ReviewName"+i,name,22,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
            Place(entry.rectTransform,new Vector2(14,y),new Vector2(706,54));
            entry.resizeTextForBestFit=true;
            entry.resizeTextMinSize=16;
            entry.resizeTextMaxSize=entry.fontSize;
            if (combo!=null) {
                PickerButton(panel,"ReviewExpand"+i,Text("查看组合","View combo","組み合わせ"),new Vector2(496,y),new Vector2(146,42),()=>ShowComboPieces(combo,page,0));
            } else {
                var state=PickerText(panel,"ReviewState"+i,status,19,alert ? BracketAlert : MenuVisualTheme.Stone,TextAnchor.MiddleRight);
                Place(state.rectTransform,new Vector2(472,y),new Vector2(190,54));
            }

        }
        if (total==0) {
            var empty = PickerText(panel,"ReviewEmpty",Text("未发现变局牌或需要检查的组合。","No Game Changers or indexed findings.","指定カードや確認対象は見つかりませんでした。"),22,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
            Place(empty.rectTransform,new Vector2(0,top-246),new Vector2(1154,58));
        }
        if (turnWarning || comboHint) {
            string hint=turnWarning
                ? Text("含多张额外回合相关牌，请确认是否计划在一局内获得多个额外回合。","Check whether you intend to take multiple extra turns in a game.","1ゲームに複数の追加ターンを意図しているか確認してください。")
                : Text("多卡组合仅供参考，请自行确认启动条件。","Check the prerequisites for multi-card combos.","複数枚のコンボの成立条件を確認してください。");
            var noteText=PickerText(panel,"ReviewHint",hint,18,MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
            Place(noteText.rectTransform,new Vector2(0,bottom+58),new Vector2(1138,48));
        }
        if (bracketFindings.Count>0) {
            var source=PickerText(panel,"ReviewSource",Text("来源","Sources","出典")+"  ·  Commander Spellbook / Scryfall",16,MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
            Place(source.rectTransform,new Vector2(-347,bottom),new Vector2(444,48));
        }
        if (pages>1) {
            var number=PickerText(panel,"ReviewPage",$"{page+1} / {pages}",19,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
            Place(number.rectTransform,new Vector2(0,bottom),new Vector2(100,42));
            PickerButton(panel,"ReviewPrevious","‹",new Vector2(-90,bottom),new Vector2(52,42),()=>ShowBracketReview(page-1),page>0);
            PickerButton(panel,"ReviewNext","›",new Vector2(90,bottom),new Vector2(52,42),()=>ShowBracketReview(page+1),page+1<pages);
        }
        PickerButton(panel,"Close",GamePreferences.T("完成"),new Vector2(512,bottom),new Vector2(144,44),CloseDeckExchange);
        FinishPicker(panel);
    }
    private void ShowComboPieces(Finding finding,int reviewPage,int page)
    {
        var panel=PickerPanel("CommanderBracketCatalog",FindingLabel(finding),new Vector2(1240,694));
        var groups=finding.cards.GroupBy(name=>name).ToArray();
        const int perPage=7;
        int pages=(groups.Length+perPage-1)/perPage;
        for(int i=0;i<perPage && page*perPage+i<groups.Length;i++) {
            var group=groups[page*perPage+i];
            string name=GamePreferences.CardName(bracketCards[group.Key]);
            if(group.Count()>1) name+="  ×"+group.Count();
            var label=PickerText(panel,"ComboPiece"+i,name,23,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
            Place(label.rectTransform,new Vector2(0,204-60*i),new Vector2(1144,56));
        }
        PickerButton(panel,"BackToReview",Text("返回分级检查","Back to review","確認に戻る"),new Vector2(-465,-293),new Vector2(226,44),()=>ShowBracketReview(reviewPage));
        if(pages>1) {
            var number=PickerText(panel,"PiecePage",$"{page+1} / {pages}",19,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
            Place(number.rectTransform,new Vector2(0,-293),new Vector2(100,42));
            PickerButton(panel,"PiecePrevious","‹",new Vector2(-90,-293),new Vector2(52,42),()=>ShowComboPieces(finding,reviewPage,page-1),page>0);
            PickerButton(panel,"PieceNext","›",new Vector2(90,-293),new Vector2(52,42),()=>ShowComboPieces(finding,reviewPage,page+1),page+1<pages);
        }
        FinishPicker(panel);
    }

}
