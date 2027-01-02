using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text.RegularExpressions;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    private enum DeckViewSort { Original, Cost, Type, Shuffle }
    private DeckViewSort deckViewSort;
    private readonly System.Random deckSortRandom=new System.Random();
    private readonly Dictionary<(DeckEntry entry,int copy),int> deckShuffleOrder=new();
    private DeckDefinition shuffledDeck;
    private Button deckCurve,deckShuffle,deckBracketList;
    private Text deckCurveLabel,deckShuffleLabel,deckBracketListLabel;
    private Dropdown deckArrangement,deckSortDropdown;
    private bool commanderHeader;
    private bool preferSingleDeckCards;
    // Commander always groups copies, without changing the view preference for other formats.
    private bool singleDeckCards => preferSingleDeckCards && !IsCommandZoneEditor;
    private (float,float,int,string,string,string,string,string,string,string,string,int,int,int,string,string) deckHeaderLayoutKey;
    private float deckHeaderLayoutHeight,deckHeaderRowHeight;

    private void CreateDeckSortControls()
    {
        if(mainDeckCountText==null)return;
        Button Add(string name,Action action){
            var button=CreateDialogButton(mainDeckCountText.transform,name,"",Vector2.zero,MenuVisualTheme.Raised,action);
            var rect=(RectTransform)button.transform;rect.anchorMin=rect.anchorMax=new Vector2(1,.5f);rect.pivot=new Vector2(1,.5f);rect.sizeDelta=new Vector2(80,38);
            PreferenceText.SetSize(button.GetComponentInChildren<Text>(),16);return button;
        }
        deckCurve=Add("DeckCurve",ShowDeckCurve);
        deckBracketList=Add("CommanderBracketList",OpenBracketTools);
        deckCurveLabel=deckCurve.GetComponentInChildren<Text>(true);
        deckBracketListLabel=deckBracketList.GetComponentInChildren<Text>(true);
        deckArrangement=Instantiate(deckFormatDropdown,mainDeckCountText.transform,false);
        deckArrangement.name="DeckArrangementDropdown";
        deckArrangement.onValueChanged=new Dropdown.DropdownEvent();
        deckArrangement.captionText.GetComponent<PreferenceText>().Literal=true;
        deckArrangement.itemText.GetComponent<PreferenceText>().Literal=true;
        deckArrangement.onValueChanged.AddListener(index=>{
            bool single=index==1;if(IsCommandZoneEditor||preferSingleDeckCards==single)return;
            CloseQuantityControls();preferSingleDeckCards=single;RefreshDeckGrids();
        });
        deckSortDropdown=Instantiate(deckArrangement,mainDeckCountText.transform,false);
        deckSortDropdown.name="DeckSortDropdown";
        deckSortDropdown.onValueChanged=new Dropdown.DropdownEvent();
        deckSortDropdown.onValueChanged.AddListener(index=>SetDeckViewSort((DeckViewSort)index));
        deckShuffle=Add("DeckShuffle",()=>SetDeckViewSort(DeckViewSort.Shuffle));
        deckShuffleLabel=deckShuffle.GetComponentInChildren<Text>(true);
        RefreshDeckSortControls();
    }
    private void RefreshBracketButton()
    {
        if(deckBracketList==null)return;
        bool show=currentDeck?.format=="commander";
        deckBracketList.gameObject.SetActive(show);
        if(!show)return;
        var label=deckBracketList.GetComponentInChildren<Text>();
        label.GetComponent<PreferenceText>().Literal=true;
        bool violation=bracketError!=null;
        bool highlight=violation || review.NeedsReview(currentDeck.commanderBracket);
        label.text=violation ? DeckCompanion.Text("! 分级违规","! Bracket violation","! 制限違反")
            : highlight ? DeckCompanion.Text("! 分级待查","! Review bracket","! 要確認") : BracketListCaption();
        MenuVisualTheme.StyleDeckTool(deckBracketList);
        DeckHighlightPulse.Set(deckBracketList,highlight,violation ? new Color32(255,68,65,255) : new Color32(244,150,25,255));
        if(!highlight)return;
        deckBracketList.GetComponent<Image>().color=violation ? new Color32(255,148,141,255) : new Color32(255,207,107,255);
        label.color=Color.white;
        var colors=deckBracketList.colors;
        colors.normalColor=violation ? new Color32(144,23,40,255) : new Color32(138,74,10,255);
        colors.highlightedColor=colors.selectedColor=violation ? new Color32(207,44,53,255) : new Color32(190,107,12,255);
        deckBracketList.colors=colors;
        deckBracketList.targetGraphic.CrossFadeColor(colors.normalColor,0,true,true);
    }
    private void RefreshDeckSortControls()
    {
        if(deckSortDropdown==null)return;
        if(commanderHeader!=IsCommandZoneEditor){
            commanderHeader=IsCommandZoneEditor;
            int size=commanderHeader?18:16;
            foreach(var label in new[]{deckFormatDropdown.captionText,deckVariantDropdown.captionText,
                deckBanlistDropdown.captionText,deckBracketDropdown.captionText,deckBracketListLabel,
                deckSortDropdown.captionText,deckShuffleLabel,deckCurveLabel})
                PreferenceText.SetSize(label,size);
        }
        void Label(Button button,string value,bool active){
            var label=button.GetComponentInChildren<Text>();var binding=label.GetComponent<PreferenceText>();binding.Literal=true;label.text=value;
            MenuVisualTheme.StyleDeckTool(button,active);
        }
        Label(deckCurve,DeckCompanion.Text(IsCommandZoneEditor?"曲线":"查看曲线","Mana curve","マナカーブ"),false);
        RefreshBracketButton();
        deckArrangement.gameObject.SetActive(!IsCommandZoneEditor);
        if(!IsCommandZoneEditor){
            deckArrangement.ClearOptions();
            deckArrangement.AddOptions(new List<string>{DeckCompanion.Text("合并排列","Merged copies","まとめて表示"),DeckCompanion.Text("单张排列","Individual cards","1枚ずつ表示")});
            deckArrangement.SetValueWithoutNotify(singleDeckCards?1:0);
            deckArrangement.RefreshShownValue();
            deckArrangement.interactable=currentDeck!=null;
        }
        if(deckViewSort==DeckViewSort.Shuffle && !ReferenceEquals(shuffledDeck,currentDeck))deckViewSort=DeckViewSort.Original;
        var sortOptions=new List<string>{
            DeckCompanion.Text("原顺序","Original order","元の順序"),
            DeckCompanion.Text("按费用","Mana value","マナ総量"),
            DeckCompanion.Text("按类型","Card type","タイプ")
        };
        if(deckViewSort==DeckViewSort.Shuffle)sortOptions.Add(DeckCompanion.Text("已打乱","Shuffled","シャッフル済み"));
        deckSortDropdown.ClearOptions();
        deckSortDropdown.AddOptions(sortOptions);
        deckSortDropdown.SetValueWithoutNotify((int)deckViewSort);
        deckSortDropdown.RefreshShownValue();
        deckSortDropdown.interactable=currentDeck!=null;
        Label(deckShuffle,DeckCompanion.Text("打乱","Shuffle","混ぜる"),deckViewSort==DeckViewSort.Shuffle&&ReferenceEquals(shuffledDeck,currentDeck));
    }
    // Keep the menu options descriptive, even when the closed toolbar uses short captions.
    private float LayoutDeckHeader(float width,float minimumRowHeight)
    {
        if(mainDeckCountText==null||deckFormatDropdown==null||deckSortDropdown==null)return minimumRowHeight;
        const float gap=6, rowGap=3, captionPadding=35;
        var curve=deckCurveLabel;var sort=deckSortDropdown.captionText;var shuffle=deckShuffleLabel;
        bool bracketVisible=deckBracketDropdown.gameObject.activeSelf;
        var listLabel=deckBracketListLabel;
        bool variantVisible=deckVariantDropdown.gameObject.activeSelf;
        bool arrangementVisible=deckArrangement.gameObject.activeSelf;
        var key=(width,minimumRowHeight,GamePreferences.Revision,mainDeckCountText.text,deckFormatDropdown.captionText.text,
            variantVisible?deckVariantDropdown.captionText.text:null,variantVisible?deckBanlistDropdown.captionText.text:null,
            curve.text,arrangementVisible?deckArrangement.captionText.text:null,sort.text,shuffle.text,mainDeckCountText.fontSize,deckFormatDropdown.captionText.fontSize,sort.fontSize,
            bracket:bracketVisible?deckBracketDropdown.captionText.text:null,bracketVisible?listLabel.text:null);
        if(key==deckHeaderLayoutKey)return deckHeaderLayoutHeight;
        float rowHeight=deckHeaderRowHeight=Mathf.Ceil(Mathf.Max(minimumRowHeight,38,mainDeckCountText.fontSize*1.25f+6,sort.fontSize*1.25f+6,deckFormatDropdown.captionText.fontSize*1.25f+6));
        float Measure(Text label,string text) => Mathf.Ceil(label.cachedTextGeneratorForLayout.GetPreferredWidth(
            text,label.GetGenerationSettings(Vector2.zero))/label.pixelsPerUnit);
        float DropdownWidth(Dropdown dropdown) =>
            dropdown.options.Max(option=>Measure(dropdown.captionText,option.text))+captionPadding;
        float shuffleWidth=Mathf.Ceil(Mathf.Max(56,shuffle.preferredWidth+20));
        float curveWidth=Mathf.Ceil(Mathf.Max(60,curve.preferredWidth+20));
        float countWidth=Mathf.Ceil(mainDeckCountText.preferredWidth);
        float formatWidth=Mathf.Ceil(deckFormatDropdown.captionText.preferredWidth)+captionPadding;
        float variantWidth=variantVisible?DropdownWidth(deckVariantDropdown):0;
        float banlistWidth=variantVisible?Mathf.Ceil(deckBanlistDropdown.captionText.preferredWidth)+captionPadding:0;
        float statusWidth=bracketVisible?Mathf.Max(Mathf.Ceil(listLabel.preferredWidth),
            Measure(listLabel,DeckCompanion.Text("! 分级违规","! Bracket violation","! 制限違反")))+20:0;
        bool compact=variantVisible && GamePreferences.Language=="zh-CN";
        float arrangementWidth=arrangementVisible?DropdownWidth(deckArrangement):0;
        float sortWidth=DropdownWidth(deckSortDropdown);
        float toolsWidth=sortWidth+shuffleWidth+curveWidth+gap*2+(arrangementVisible?arrangementWidth+gap:0);
        float formatGroup=formatWidth+(variantVisible?variantWidth+banlistWidth+gap*2:0);
        float bracketWidth=0;
        if(bracketVisible){
            var caption=deckBracketDropdown.captionText;
            key.bracket=deckBracketDropdown.options[deckBracketDropdown.value].text;
            if(compact)key.bracket=key.bracket.Replace(" · ","·");
            bracketWidth=Measure(caption,key.bracket)+captionPadding;
            float available=width-countWidth-formatGroup-toolsWidth-statusWidth-gap*4;
            if(compact && bracketWidth>available && deckBracketDropdown.value>0){
                key.bracket=deckBracketDropdown.value+"级";
                bracketWidth=Measure(caption,key.bracket)+captionPadding;
            }
            caption.text=key.bracket;
        }
        float bracketGroup=bracketVisible?bracketWidth+gap+statusWidth:0;
        float slack=width-countWidth-formatGroup-bracketGroup-toolsWidth;
        bool singleRow=slack>=gap*(bracketVisible?3:2);
        float titleGap=singleRow?Mathf.Clamp(slack/3,gap,16):gap;
        // Share available room across the visible controls without forcing a second row.
        float extra=0;
        if(commanderHeader && singleRow){
            int controls=4+(variantVisible?2:0)+(bracketVisible?2:0);
            extra=Mathf.Clamp(Mathf.Floor((slack-titleGap-(bracketVisible?gap:0)-18)/controls),0,14);
            toolsWidth+=extra*3;
        }
        int row=0;
        float x=countWidth+titleGap;
        void AddControl(RectTransform rect,float desiredWidth) {
            float w=Mathf.Min(width,desiredWidth);
            if(x>0 && x+w>width+.01f){row++;x=0;}
            rect.anchorMin=rect.anchorMax=new Vector2(0,1);
            rect.pivot=new Vector2(0,.5f);
            var position=new Vector2(x,-rowHeight*.5f-row*(rowHeight+rowGap));
            var size=new Vector2(w,rowHeight-(commanderHeader?4:8));
            if(rect.anchoredPosition!=position)rect.anchoredPosition=position;
            if(rect.sizeDelta!=size)rect.sizeDelta=size;
            x+=w+gap;
        }
        void AddDropdown(Dropdown dropdown,float w){
            w+=extra;
            AddControl((RectTransform)dropdown.transform,w);
            dropdown.transform.Find("DropdownChevron").GetComponent<DropdownChevron>().SetCompactCaption(dropdown);
            FitDeckFormatPopup(dropdown,width,w);
        }
        AddDropdown(deckFormatDropdown,formatWidth);
        if(variantVisible){
            AddDropdown(deckVariantDropdown,variantWidth);
            AddDropdown(deckBanlistDropdown,banlistWidth);
        }
        if(bracketVisible){
            if(x+bracketGroup+extra*2>width){row++;x=0;}
            AddDropdown(deckBracketDropdown,bracketWidth);
            AddControl((RectTransform)deckBracketList.transform,statusWidth+extra);
        }
        if(singleRow)x=width-toolsWidth;
        else {row++;x=0;}
        if(arrangementVisible)AddDropdown(deckArrangement,arrangementWidth);
        AddDropdown(deckSortDropdown,sortWidth);
        if(!singleRow && x+shuffleWidth+gap+curveWidth<=width)x=width-shuffleWidth-gap-curveWidth;
        AddControl((RectTransform)deckShuffle.transform,shuffleWidth+extra);
        AddControl((RectTransform)deckCurve.transform,curveWidth+extra);
        mainDeckCountText.alignment=TextAnchor.MiddleLeft;
        deckHeaderLayoutKey=key;
        return deckHeaderLayoutHeight=rowHeight*(row+1)+rowGap*row;
    }
    private void SetDeckViewSort(DeckViewSort mode)
    {
        if(currentDeck==null)return;
        if(mode==DeckViewSort.Shuffle){
            var main=DeckDisplayEntries(currentDeck.cards).ToList();var side=DeckDisplayEntries(SecondaryDeckEntries).ToList();
            deckShuffleOrder.Clear();shuffledDeck=currentDeck;ShuffleDeckEntries(main);ShuffleDeckEntries(side);
        }
        deckViewSort=mode;
        CloseQuantityControls();RefreshDeckGrids();
        RefreshDeckSortControls();
    }
    private void ShuffleDeckEntries(List<DeckEntry> entries)
    {
        entries.RemoveAll(e=>e==null);
        var previous=entries.ToArray();
        for(int i=entries.Count-1;i>0;i--){int j=deckSortRandom.Next(i+1);var item=entries[i];entries[i]=entries[j];entries[j]=item;}
        if(entries.Count>1&&entries.SequenceEqual(previous)){var first=entries[0];entries.RemoveAt(0);entries.Add(first);}
        var copies=new Dictionary<DeckEntry,int>();
        for(int i=0;i<entries.Count;i++){
            var entry=entries[i];copies.TryGetValue(entry,out int copy);copies[entry]=copy+1;
            deckShuffleOrder[(entry,copy)]=i;
        }
    }
    private IEnumerable<DeckEntry> DeckDisplayEntries(List<DeckEntry> entries)
        => SortedDeckEntries(entries, CopyOrderFor(entries), ReferenceEquals(shuffledDeck,currentDeck));

    private IEnumerable<DeckEntry> SortedDeckEntries(List<DeckEntry> entries,List<string> order,bool shuffled)
    {
        if(entries==null)return Enumerable.Empty<DeckEntry>();
        IEnumerable<DeckEntry> display=!singleDeckCards&&(order==null||order.Count==0)?entries:DeckCopyOrder.Expand(entries,order);
        if(!singleDeckCards)display=display.Distinct();
        if(deckViewSort==DeckViewSort.Original)return display;
        if(deckViewSort==DeckViewSort.Shuffle){
            if(!shuffled)return display;
            var copies=new Dictionary<DeckEntry,int>();
            // Rank each displayed copy separately; repeated entries share an
            // object, so an entry-only key would regroup them after shuffling.
            return display.Select(entry=>{
                int copy=0;if(entry!=null){copies.TryGetValue(entry,out copy);copies[entry]=copy+1;}
                int rank=int.MaxValue;
                if(entry!=null&&!deckShuffleOrder.TryGetValue((entry,copy),out rank))
                    rank=deckShuffleOrder.TryGetValue((entry,0),out int first)?first:int.MaxValue;
                return (entry,rank);
            }).OrderBy(p=>p.rank).Select(p=>p.entry).ToArray();
        }
        var resolved=display.Select(e=>(entry:e,card:DeckRepository.ResolveCard(e,cards)));
        if(deckViewSort==DeckViewSort.Cost)return resolved.OrderBy(p=>p.card==null?2:p.card.HasType(CardType.Land)?1:0).ThenByDescending(p=>DeckSortManaValue(p.card)).ThenBy(p=>DeckSortType(p.card)).ThenBy(p=>p.card?.cardName,StringComparer.OrdinalIgnoreCase).ThenBy(p=>p.card?.PrintingKey,StringComparer.OrdinalIgnoreCase).Select(p=>p.entry);
        return resolved.OrderBy(p=>DeckSortType(p.card)).ThenBy(p=>p.card?.cardName,StringComparer.OrdinalIgnoreCase).ThenBy(p=>p.card?.PrintingKey,StringComparer.OrdinalIgnoreCase).Select(p=>p.entry);
    }
    // Freeze the current view for both the PNG and its embedded list. Shuffle
    // ranks and per-copy order are keyed by the editor's original entries.
    private DeckDefinition CreateDeckExportSnapshot()
    {
        var deck=CloneDeck(currentDeck);
        if(deckNameInput!=null && deckNameInput.gameObject.activeInHierarchy && !string.IsNullOrWhiteSpace(deckNameInput.text))
            deck.name=deckNameInput.text.Trim();
        if(string.IsNullOrWhiteSpace(deck.name))deck.name=AiText("未命名卡组","Untitled deck","無題のデッキ");
        var main=DeckDisplayEntries(currentDeck.cards).ToList();
        var side=DeckDisplayEntries(currentDeck.sideboard).ToList();
        var groupedMain=main.Distinct().ToList();
        var groupedSide=side.Distinct().ToList();
        deck.cards=CloneEntries(groupedMain);
        deck.sideboard=CloneEntries(groupedSide);
        if(deckViewSort!=DeckViewSort.Original)
        {
            deck.mainOrder=singleDeckCards?main.Select(DeckCopyOrder.Key).ToList():new List<string>();
            deck.sideboardOrder=singleDeckCards?side.Select(DeckCopyOrder.Key).ToList():new List<string>();
        }
        // Cryptic Spires stores its colors by registration order, per printing.
        if(!string.IsNullOrEmpty(deck.crypticSpiresColors) && SpiresChoices.Valid(currentDeck,out _))
        {
            var colors=new Dictionary<DeckEntry,string>();
            int offset=0;
            foreach(var entry in currentDeck.cards.Concat(currentDeck.sideboard))
            {
                if(!SpiresChoices.IsSpires(entry.PrintingKey) || offset==deck.crypticSpiresColors.Length)continue;
                colors[entry]=deck.crypticSpiresColors.Substring(offset,2*entry.count);
                offset+=2*entry.count;
            }
            deck.crypticSpiresColors=string.Concat(groupedMain.Concat(groupedSide).Where(colors.ContainsKey).Select(e=>colors[e]));
        }
        return deck;
    }
    private List<string> CopyOrderFor(List<DeckEntry> entries) => currentDeck==null?null:ReferenceEquals(entries,currentDeck.cards)?currentDeck.mainOrder:ReferenceEquals(entries,currentDeck.sideboard)?currentDeck.sideboardOrder:null;
    private void SetCopyOrderFor(List<DeckEntry> entries,List<string> order)
    {
        if(ReferenceEquals(entries,currentDeck.cards))currentDeck.mainOrder=order;
        else if(ReferenceEquals(entries,currentDeck.sideboard))currentDeck.sideboardOrder=order;
    }
    private void RemoveDraggedCopyOrder(List<DeckEntry> entries,int index)
    {
        var order=CopyOrderFor(entries);
        if(order!=null&&index>=0&&index<order.Count)order.RemoveAt(index);
    }
    private static readonly CardType[] DeckTypeOrder = { CardType.Creature, CardType.Planeswalker, CardType.Battle,
        CardType.Instant, CardType.Sorcery, CardType.Enchantment, CardType.Artifact };
    internal static int DeckSortType(CardDefinition card)
    {
        if(card==null)return 9;
        if(card.HasType(CardType.Land))return 7;
        for(int i=0;i<DeckTypeOrder.Length;i++)if(card.HasType(DeckTypeOrder[i]))return i;
        return 8;
    }
    internal static float DeckSortManaValue(CardDefinition card)
    {
        if(card==null)return float.MaxValue;
        var metadata=CardSearchMetadata.Get(card);if(metadata!=null)return metadata.manaValue;
        // DIY/fallback: X is zero, hybrid/Phyrexian is one, {2/W} is two.
        float value=0;
        foreach(Match match in Regex.Matches(card.manaCost??"",@"\{([^{}]+)\}")){
            string token=match.Groups[1].Value.ToUpperInvariant();
            if(token=="X"||token=="Y"||token=="Z")continue;
            if(float.TryParse(token,NumberStyles.Float,CultureInfo.InvariantCulture,out float number)){value+=Math.Max(0,number);continue;}
            value+=token.StartsWith("2/")?2f:token.Length==2&&token[0]=='H'?0.5f:1f;
        }
        return value;
    }
    private void ReorderDeckTiles(RectTransform parent,List<DeckEntry> entries)
    {
        if(parent==null)return;
        var tiles=parent.GetComponentsInChildren<MainMenuCardTile>().Where(t=>t.transform.parent==parent&&(parent!=sideboardContent||t.Zone==MainMenuCardTileZone.Sideboard)).GroupBy(t=>t.Card.PrintingKey).ToDictionary(g=>g.Key,g=>new Queue<Transform>(g.Select(t=>t.transform)));
        int index=parent==sideboardContent?CommandPrefixCount():0;
        foreach(var entry in DeckDisplayEntries(entries)){
            var card=DeckRepository.ResolveCard(entry,cards);
            if(card!=null&&tiles.TryGetValue(card.PrintingKey,out var queue))
                if(queue.Count>0)queue.Dequeue().SetSiblingIndex(index++);
        }
    }
}
