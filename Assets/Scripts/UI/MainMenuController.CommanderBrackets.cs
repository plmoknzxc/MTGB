using System;
using System.Collections.Generic;
using System.Linq;
using static CommanderBracketReview;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    private CommanderBracketReview review = new();
    private Dictionary<string,int> deckGameChangers => review.changers;
    private int gameChangerCount => review.changerCount;

    private string BracketListCaption()
    {
        string title = DeckCompanion.Text("变局牌表","Game Changers","ゲームチェンジャー");
        return currentDeck.commanderBracket > 0 ? DeckCompanion.Text("分级检查","Bracket review","ブラケット確認") : title;
    }

    private string BracketNotice(CardDefinition card, out bool warning)
    {
        int bracket = DeckCommander.EffectiveBracket(currentDeck?.format,currentDeck?.commanderBracket ?? 0);
        string key = bracket == 0 ? null : GameChangerName(card?.cardName);
        warning = false;
        if (key == null) {
            if (!IsRestricted(bracket) || string.IsNullOrEmpty(card?.cardName) || card.customContent ||
                !bracketCardKinds.TryGetValue(CommanderBracketIndex.Front(card.cardName),out var kind)) return null;
            if (bracket == 4 && kind.kind != CommanderBracketIndex.Kind.Land) return null;
            return FindingLabel(kind);
        }
        bool fast = GameChangers[key] == Category.FastMana;
        bool included = deckGameChangers.ContainsKey(key);
        bool Full(int count, int limit) => limit >= 0 && (count > limit || count == limit && !included);
        bool fastFull = fast && Full(review.fastManaCount, FastManaLimit(bracket));
        warning = Full(gameChangerCount, GameChangerLimit(bracket)) || fastFull;
        if (GameChangerLimit(bracket) == 0 || fast && FastManaLimit(bracket) == 0)
            return DeckCompanion.Text("分级禁用","Bracket ban","使用不可");
        if (fastFull) return included
            ? DeckCompanion.Text("快费超额","Fast mana over","高速マナ超過")
            : DeckCompanion.Text("快费已满","Fast mana full","高速マナ上限");
        if (warning) return included
            ? DeckCompanion.Text("变局超额","Over limit","上限超過")
            : DeckCompanion.Text("变局已满","At limit","上限到達");
        if (fast) return DeckCompanion.Text("快费变局牌","Fast mana","高速マナ");
        return DeckCompanion.Text("变局牌","Changer","指定カード");
    }

    private static string ChangerCategoryLabel(Category? category) => category switch {
        Category.FastMana => DeckCompanion.Text("永久物快费","Fast mana","高速マナ"),
        Category.Disruption => DeckCompanion.Text("干扰","Disruption","妨害"),
        Category.Tutor => DeckCompanion.Text("导师","Tutors","サーチ"),
        Category.Resource => DeckCompanion.Text("资源优势","Resources","リソース"),
        Category.Combo => DeckCompanion.Text("组合技组件","Combo pieces","コンボパーツ"),
        _ => DeckCompanion.Text("全部","All","すべて")
    };

    private static readonly Category?[] ChangerTabs = {
        null, Category.FastMana, Category.Disruption, Category.Tutor, Category.Resource, Category.Combo
    };

    private static readonly Color BracketAlert = new(1f,.67f,.64f);

    private void DrawBracketCounts(RectTransform panel, int bracket, float y = 231)
    {
        var grade = PickerText(panel,"ReviewBracket",DeckCommander.BracketLabel(bracket),23,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        Place(grade.rectTransform,new Vector2(-469,y),new Vector2(234,48));
        void Count(string id, string label, int value, int limit, float x, float width)
        {
            string amount = limit < 0 || limit == 0 && value > 0
                ? string.Format(DeckCompanion.Text("{0} 张","{0}","{0}枚"),value)
                : limit == 0 ? DeckCompanion.Text("禁用","Banned","禁止")
                : $"{value} / {limit}";
            var line = PickerText(panel,id,label+"  "+amount,21,limit>=0 && value>limit ? BracketAlert : MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
            Place(line.rectTransform,new Vector2(x,y),new Vector2(width,48));
        }
        Count("ChangerCount",DeckCompanion.Text("变局牌","Changers","指定カード"),gameChangerCount,GameChangerLimit(bracket),-186,220);
        Count("FastCount",DeckCompanion.Text("其中快费","Fast mana","うち高速マナ"),review.fastManaCount,FastManaLimit(bracket),53,246);
    }

    private void ShowBracketCatalog()
    {
        if (currentDeck?.format != "commander") return;
        var printings = new Dictionary<string,CardDefinition>(StringComparer.OrdinalIgnoreCase);
        foreach (var card in cards) {
            if (card == null || card.printingAmbiguous || card.customContent) continue;
            string key = GameChangerName(card.cardName);
            if (key != null) printings.TryAdd(key,card);
        }
        // Keep missing printings in the list. Freeze order until the picker closes.
        var all = GameChangers.Keys.OrderByDescending(deckGameChangers.ContainsKey)
            .ThenBy(name=>GameChangers[name]).ThenBy(name=>name,StringComparer.OrdinalIgnoreCase).ToArray();
        RenderBracketCatalog(all,printings,null,0);
    }

    private void RenderBracketCatalog(string[] all,Dictionary<string,CardDefinition> printings,Category? filter,int page,int detailIndex=-1)
    {
        var names = filter.HasValue ? all.Where(n=>GameChangers[n]==filter).ToArray() : all;
        void Render(int nextPage, int detail = -1) => RenderBracketCatalog(all,printings,filter,nextPage,detail);
        const int pageSize = 6;
        int pages = Math.Max(1,(names.Length+pageSize-1)/pageSize);
        page = Mathf.Clamp(page,0,pages-1);
        var panel = PickerPanel("CommanderBracketCatalog",DeckCompanion.Text("指挥官 · 变局牌表","Commander · Game Changers","統率者 · ゲームチェンジャー"),new Vector2(1240,694));
        int bracket = currentDeck.commanderBracket;
        DrawBracketCounts(panel,bracket);
        void AddButton(string id,CardDefinition card,Vector2 position,Vector2 size) {
            bool canAdd=DeckRepository.GetAllowedCopiesToAdd(currentDeck,card)>0;
            string caption=canAdd ? DeckCompanion.Text("加入主牌","Add to deck","メインに追加") :
                card==null ? DeckCompanion.Text("未收录","Unavailable","未収録") :
                deckGameChangers.ContainsKey(GameChangerName(card.cardName))
                    ? DeckCompanion.Text("已加入","In deck","追加済み")
                    : DeckCompanion.Text("已达上限","At limit","上限到達");
            PickerButton(panel,id,caption,position,size,()=>{
                if(DeckRepository.AddCard(currentDeck,card,1)<=0)return;
                MarkDeckDirty();
                RefreshDeckGrids();
                Render(page,detailIndex);
            },canAdd);
        }
        if(detailIndex>=0) {
            var card=printings[names[detailIndex]];
            DrawPickerCardDetails(panel,card);
            PickerButton(panel,"BackToList",DeckCompanion.Text("返回牌表","Back to list","一覧に戻る"),new Vector2(-489,-293),new Vector2(185,46),()=>Render(page));
            AddButton("InspectAdd",card,new Vector2(475,-293),new Vector2(206,46));
            FinishPicker(panel);
            return;
        }
        if (filter == Category.FastMana) {
            string explanation = FastManaLimit(bracket)==0
                ? DeckCompanion.Text("快费属于变局牌，本级禁用","Fast mana is banned here","高速マナは指定カードで使用不可")
                : DeckCompanion.Text("永久物快费计入变局牌总数","Included in Game Changers","高速マナも指定カードに含む");
            var hint = PickerText(panel,"FastHint",explanation,19,MenuVisualTheme.MainAccent,TextAnchor.MiddleRight);
            Place(hint.rectTransform,new Vector2(387,231),new Vector2(396,48));
        }
        for (int i=0;i<ChangerTabs.Length;i++) {
            var tab = ChangerTabs[i];
            int total = tab.HasValue ? all.Count(n=>GameChangers[n]==tab) : all.Length;
            string label = tab switch {
                Category.FastMana => DeckCompanion.Text("快费","Fast mana","高速マナ"),
                Category.Combo => DeckCompanion.Text("组合技","Combos","コンボ"),
                _ => ChangerCategoryLabel(tab)
            };
            var button = PickerButton(panel,"Category_"+(tab?.ToString() ?? "All"),label+"  "+total,
                new Vector2((i-2.5f)*198,174),new Vector2(186,44),()=>RenderBracketCatalog(all,printings,tab,0));
            MenuVisualTheme.StyleDeckTool(button,tab==filter);
        }
        for (int i=0;i<pageSize && page*pageSize+i<names.Length;i++) {
            string name = names[page*pageSize+i];
            printings.TryGetValue(name,out var card);
            Vector2 slot = PickerCardSlot(panel,i);
            var art = PickerImage(panel,"CardArt_"+i,Color.white);
            Place(art.rectTransform,slot+new Vector2(-121,0),new Vector2(118,165));
            art.preserveAspect=true;
            PickerArt(art,card);
            var title = PickerText(panel,"CardName_"+i,card != null ? GamePreferences.CardName(card) : name,20,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
            Place(title.rectTransform,slot+new Vector2(65,47),new Vector2(220,72));
            deckGameChangers.TryGetValue(name,out int copies);
            string category = ChangerCategoryLabel(GameChangers[name]);
            if (copies > 0) category += "  ·  "+string.Format(DeckCompanion.Text("已带 ×{0}","In deck ×{0}","採用 ×{0}"),copies);
            var status = PickerText(panel,"Copies_"+i,category,16,MenuVisualTheme.MainAccent,TextAnchor.MiddleLeft);
            Place(status.rectTransform,slot+new Vector2(65,-9),new Vector2(220,30));
            int index=page*pageSize+i;
            PickerButton(panel,"Inspect_"+i,DeckCompanion.Text("详情","Details","詳細"),slot+new Vector2(-6,-56),new Vector2(84,42),
                ()=>Render(page,index),card!=null);
            AddButton("Add_"+i,card,slot+new Vector2(111,-56),new Vector2(134,42));
        }
        if (bracket > 0)
            PickerButton(panel,"Review",DeckCompanion.Text("分级检查","Bracket review","ブラケット確認"),new Vector2(-480,-293),new Vector2(200,44),()=>ShowBracketReview(0));
        if (pages > 1) {
            var number = PickerText(panel,"Page",$"{page+1} / {pages}",19,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
            Place(number.rectTransform,new Vector2(0,-293),new Vector2(90,42));
            PickerButton(panel,"Previous","‹",new Vector2(-80,-293),new Vector2(52,42),()=>Render(page-1),page>0);
            PickerButton(panel,"Next","›",new Vector2(80,-293),new Vector2(52,42),()=>Render(page+1),page+1<pages);
        }
        PickerButton(panel,"Close","完成",new Vector2(512,-293),new Vector2(144,44),CloseDeckExchange);
        FinishPicker(panel);
    }

    private void DrawPickerCardDetails(RectTransform panel,CardDefinition card)
    {
        var art=PickerImage(panel,"InspectArt",Color.white);
        Place(art.rectTransform,new Vector2(-374,-30),new Vector2(298,416));
        art.preserveAspect=true;
        PickerArt(art,card);
        var title=PickerText(panel,"InspectName",GamePreferences.CardName(card),28,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        Place(title.rectTransform,new Vector2(188,147),new Vector2(740,54));
        var type=PickerRuleText(panel,"InspectType",GamePreferences.CardType(card)+"   "+card.manaCost,20,MenuVisualTheme.MainAccent);
        type.alignment=TMPro.TextAlignmentOptions.MidlineLeft;
        Place(type.rectTransform,new Vector2(188,97),new Vector2(740,40));
        ShowPickerCardRules(panel,card);
    }

    private void ShowPickerCardRules(RectTransform panel,CardDefinition card)
    {
        var well=PickerImage(panel,"InspectRules",MenuVisualTheme.Recess);
        Place(well.rectTransform,new Vector2(188,-87),new Vector2(740,310));
        var scroll=well.GetComponent<ScrollRect>();
        if(scroll==null) {
            well.raycastTarget=true;
            well.gameObject.AddComponent<RectMask2D>();
            scroll=well.gameObject.AddComponent<ScrollRect>();
            scroll.horizontal=false;
            scroll.scrollSensitivity=40;
            scroll.movementType=ScrollRect.MovementType.Clamped;
            scroll.viewport=well.rectTransform;
            var label=CardSymbolText.Create(well.transform,"Rules",22,MenuVisualTheme.ArchivePaper);
            PreferenceText.SetSize(label,22);
            label.GetComponent<PreferenceText>().Literal=true;
            label.alignment=TMPro.TextAlignmentOptions.TopLeft;
            label.margin=new Vector4(14,12,14,12);
            scroll.content=label.rectTransform;
            scroll.content.anchorMin=new Vector2(0,1);
            scroll.content.anchorMax=Vector2.one;
            scroll.content.pivot=new Vector2(.5f,1);
        }
        string rules=GamePreferences.CardRules(card);
        if(card.features!=null)foreach(var feature in card.features) {
            if(feature==null || feature.faceIndex==0 && feature.featureIndex==0)continue;
            rules+="\n\n"+GamePreferences.FeatureName(feature)+"\n"+GamePreferences.FeatureRules(feature);
        }
        var text=scroll.content.GetComponent<TMPro.TextMeshProUGUI>();
        text.text=CardSymbolText.Format(rules);
        float height=Mathf.Max(310,text.GetPreferredValues(text.text,712,Mathf.Infinity).y+28);
        scroll.content.sizeDelta=new Vector2(0,height);
        scroll.StopMovement();
        scroll.verticalNormalizedPosition=1;
    }
}
