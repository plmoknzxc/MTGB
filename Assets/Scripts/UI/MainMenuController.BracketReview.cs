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
        Kind.MultipleTurns => Text("连续额外回合","Consecutive turns","連続追加ターン"),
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
        var panel = PickerPanel("CommanderBracketCatalog",Text("指挥官 · 分级检查","Commander · Bracket review","統率者 · ブラケット確認"),new Vector2(1240,694));
        int limit = CommanderBracketReview.GameChangerLimit(bracket);
        string count = limit < 0 ? gameChangerCount.ToString() : $"{gameChangerCount} / {limit}";
        var heading = PickerText(panel,"ReviewBracket",DeckCommander.BracketLabel(bracket)+"     "+Text("变局牌","Game Changers","ゲームチェンジャー")+"  "+count,23,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        Place(heading.rectTransform,new Vector2(-165,228),new Vector2(826,48));
        PickerButton(panel,"OpenChangerList",Text("查看变局牌表","Game Changers","指定カード一覧"),new Vector2(460,228),new Vector2(234,44),ShowBracketCatalog);

        string guide = bracket <= 2
            ? Text("关注刻意构筑的两卡终局组合与大规模毁地或锁地。","Review intentional two-card finishes and mass land denial.","意図的な2枚の決着コンボと大規模土地妨害を確認。")
            : bracket == 3
            ? Text("关注能在前六回合稳定终结对局的两卡组合，以及大规模毁地或锁地。","Review two-card finishes routinely possible in the first six turns and mass land denial.","最初の6ターンで安定して決着する2枚コンボと大規模土地妨害を確認。")
            : Text("此分级允许下列策略。","These strategies are permitted at this bracket.","このブラケットでは以下の戦略を使用可能。");
        if (bracket == 1) guide += Text(" 通常不使用额外回合牌。"," Normally omit extra-turn cards."," 通常は追加ターンを使いません。");
        if (bracket == 2 || bracket == 3) guide += Text(" 留意是否会连续取得额外回合。"," Check for chained extra turns."," 追加ターンの連鎖に注意。");
        var note = PickerText(panel,"ReviewGuide",bracketError ?? guide,20,bracketError != null ? new Color(1f,.67f,.64f) : MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
        Place(note.rectTransform,new Vector2(0,167),new Vector2(1154,64));
        const int perPage = 5;
        int pages = Math.Max(1,(bracketFindings.Count+perPage-1)/perPage);
        page = Mathf.Clamp(page,0,pages-1);
        for (int i=0;i<perPage && page*perPage+i<bracketFindings.Count;i++) {
            var item = bracketFindings[page*perPage+i];
            float y = 101-61*i;
            var tag = PickerText(panel,"ReviewTag"+i,FindingLabel(item),19,MenuVisualTheme.MainAccent,TextAnchor.MiddleLeft);
            Place(tag.rectTransform,new Vector2(-475,y),new Vector2(204,58));
            bool expandable=item.cards.Length>2;
            string description=string.Join("  +  ",item.cards.Take(4)
                .Select(name=>GamePreferences.CardName(bracketCards[name])));
            if(item.cards.Length>4) description+="  …";
            var line=PickerText(panel,"ReviewCards"+i,description,21,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
            Place(line.rectTransform,new Vector2(expandable?32:110,y),new Vector2(expandable?778:934,58));
            if(expandable)
                PickerButton(panel,"ReviewExpand"+i,Text("查看组合","View combo","組み合わせ"),new Vector2(505,y),new Vector2(146,42),()=>ShowComboPieces(item,page,0));

        }
        if (bracketFindings.Count==0) {
            var empty = PickerText(panel,"ReviewEmpty",Text("当前牌表未命中已收录的组合或相关单卡。","No indexed combinations or cards found.","収録された組み合わせ・該当カードはありません。"),22,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
            Place(empty.rectTransform,Vector2.zero,new Vector2(1154,74));
        }
        string footer=Text("多卡组合单列供参考；启动条件与速度需自行确认。来源：Commander Spellbook、Scryfall。","Sources: Commander Spellbook and Scryfall. Review prerequisites, speed and intent.","出典：Commander Spellbook、Scryfall。成立条件・速度・意図は個別に確認してください。");
        if (bracket <= 3 && bracketFindings.Count(f=>f.kind==Kind.Turn)>1)
            footer=Text("含多张额外回合相关牌，请确认是否计划连用。","Multiple extra-turn cards: check whether they are intended to chain.","追加ターン関連カードが複数あります。連続使用の意図を確認。")+"\n"+footer;
        var source = PickerText(panel,"ReviewSource",footer,17,MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
        Place(source.rectTransform,new Vector2(0,-218),new Vector2(1154,77));
        var number=PickerText(panel,"ReviewPage",$"{page+1} / {pages}",19,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
        Place(number.rectTransform,new Vector2(0,-293),new Vector2(100,42));
        PickerButton(panel,"ReviewPrevious","‹",new Vector2(-90,-293),new Vector2(52,42),()=>ShowBracketReview(page-1),page>0);
        PickerButton(panel,"ReviewNext","›",new Vector2(90,-293),new Vector2(52,42),()=>ShowBracketReview(page+1),page+1<pages);
        PickerButton(panel,"Close",GamePreferences.T("完成"),new Vector2(512,-293),new Vector2(144,44),CloseDeckExchange);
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
