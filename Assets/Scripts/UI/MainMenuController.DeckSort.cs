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
    private Dropdown deckArrangement,deckSortDropdown;
    private bool singleDeckCards;
    private (float,float,int,string,string,string,string,string,string,int,int,int,string,string) deckHeaderLayoutKey;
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
        deckArrangement=Instantiate(deckFormatDropdown,mainDeckCountText.transform,false);
        deckArrangement.name="DeckArrangementDropdown";
        deckArrangement.onValueChanged=new Dropdown.DropdownEvent();
        deckArrangement.captionText.GetComponent<PreferenceText>().Literal=true;
        deckArrangement.itemText.GetComponent<PreferenceText>().Literal=true;
        deckArrangement.onValueChanged.AddListener(index=>{
            bool single=index==1;if(singleDeckCards==single)return;
            CloseQuantityControls();singleDeckCards=single;RefreshDeckGrids();
        });
        deckSortDropdown=Instantiate(deckArrangement,mainDeckCountText.transform,false);
        deckSortDropdown.name="DeckSortDropdown";
        deckSortDropdown.onValueChanged=new Dropdown.DropdownEvent();
        deckSortDropdown.onValueChanged.AddListener(index=>SetDeckViewSort((DeckViewSort)index));
        deckShuffle=Add("DeckShuffle",()=>SetDeckViewSort(DeckViewSort.Shuffle));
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
        label.text=BracketListCaption();
        MenuVisualTheme.StyleDeckTool(deckBracketList);
        bool violation=bracketError!=null;
        if(!violation && !review.NeedsReview(currentDeck.commanderBracket))return;
        var colors=deckBracketList.colors;
        colors.normalColor=violation ? new Color(.60f,.16f,.18f) : new Color(.45f,.30f,.12f);
        colors.highlightedColor=colors.selectedColor=violation ? new Color(.76f,.23f,.25f) : new Color(.56f,.38f,.17f);
        deckBracketList.colors=colors;
    }
    private void RefreshDeckSortControls()
    {
        if(deckSortDropdown==null)return;
        void Label(Button button,string value,bool active){
            var label=button.GetComponentInChildren<Text>();var binding=label.GetComponent<PreferenceText>();binding.Literal=true;label.text=value;
            MenuVisualTheme.StyleDeckTool(button,active);
        }
        Label(deckCurve,DeckCompanion.Text("查看曲线","Mana curve","マナカーブ"),false);
        RefreshBracketButton();
        deckArrangement.ClearOptions();
        deckArrangement.AddOptions(new List<string>{DeckCompanion.Text("合并排列","Merged copies","まとめて表示"),DeckCompanion.Text("单张排列","Individual cards","1枚ずつ表示")});
        deckArrangement.SetValueWithoutNotify(singleDeckCards?1:0);
        deckArrangement.RefreshShownValue();
        deckArrangement.interactable=currentDeck!=null;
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
    // Keep deck information above the view controls, wrapping the latter as needed.
    private float LayoutDeckHeader(float width,float minimumRowHeight)
    {
        if(mainDeckCountText==null||deckFormatDropdown==null||deckSortDropdown==null)return minimumRowHeight;
        const float gap=8, rowGap=3;
        var curve=deckCurve.GetComponentInChildren<Text>();var sort=deckSortDropdown.captionText;var shuffle=deckShuffle.GetComponentInChildren<Text>();
        bool bracketVisible=deckBracketDropdown.gameObject.activeSelf;
        var listLabel=deckBracketList.GetComponentInChildren<Text>(true);
        bool variantVisible=deckVariantDropdown.gameObject.activeSelf;
        string formatCaption=deckFormatDropdown.captionText.text+(variantVisible?deckVariantDropdown.captionText.text+deckBanlistDropdown.captionText.text:"");
        var key=(width,minimumRowHeight,GamePreferences.Revision,mainDeckCountText.text,formatCaption,curve.text,deckArrangement.captionText.text,sort.text,shuffle.text,mainDeckCountText.fontSize,deckFormatDropdown.captionText.fontSize,sort.fontSize,bracketVisible?deckBracketDropdown.captionText.text:null,bracketVisible?listLabel.text:null);
        if(key==deckHeaderLayoutKey)return deckHeaderLayoutHeight;
        float rowHeight=deckHeaderRowHeight=Mathf.Ceil(Mathf.Max(minimumRowHeight,38,mainDeckCountText.fontSize*1.25f+6,sort.fontSize*1.25f+6,deckFormatDropdown.captionText.fontSize*1.25f+6));
        float shuffleWidth=Mathf.Ceil(Mathf.Max(56,shuffle.preferredWidth+20));
        float curveWidth=Mathf.Ceil(Mathf.Max(72,curve.preferredWidth+20));
        float DropdownWidth(Dropdown dropdown){
            var label=dropdown.captionText;
            var settings=label.GetGenerationSettings(Vector2.zero);
            return Mathf.Ceil(dropdown.options.Max(option=>label.cachedTextGeneratorForLayout.GetPreferredWidth(option.text,settings)/label.pixelsPerUnit)+46);
        }
        float arrangementWidth=DropdownWidth(deckArrangement),sortWidth=DropdownWidth(deckSortDropdown);
        float countWidth=Mathf.Ceil(mainDeckCountText.preferredWidth);
        float formatWidth=Mathf.Ceil(Mathf.Max(96,deckFormatDropdown.captionText.preferredWidth+46));
        float bracketWidth=Mathf.Ceil(deckBracketDropdown.captionText.preferredWidth+48);
        var tools=new (RectTransform rect,float width)[] {
            ((RectTransform)deckArrangement.transform,arrangementWidth), ((RectTransform)deckSortDropdown.transform,sortWidth), ((RectTransform)deckShuffle.transform,shuffleWidth)
        };
        int row=0;
        float x=countWidth+gap;
        void AddControl(RectTransform rect,float desiredWidth) {
            float w=Mathf.Min(width,desiredWidth);
            if(x>0 && x+w>width){row++;x=0;}
            rect.anchorMin=rect.anchorMax=new Vector2(0,1);
            rect.pivot=new Vector2(0,.5f);
            var position=new Vector2(x,-rowHeight*.5f-row*(rowHeight+rowGap));
            var size=new Vector2(w,rowHeight-8);
            if(rect.anchoredPosition!=position)rect.anchoredPosition=position;
            if(rect.sizeDelta!=size)rect.sizeDelta=size;
            x+=w+gap;
        }
        AddControl((RectTransform)deckFormatDropdown.transform,formatWidth);
        if(variantVisible){
            float variantWidth=DropdownWidth(deckVariantDropdown);
            AddControl((RectTransform)deckVariantDropdown.transform,variantWidth);
            FitDeckFormatPopup(deckVariantDropdown,width,variantWidth);
            float banlistWidth=Mathf.Ceil(deckBanlistDropdown.captionText.preferredWidth+46);
            AddControl((RectTransform)deckBanlistDropdown.transform,banlistWidth);
            FitDeckFormatPopup(deckBanlistDropdown,width,banlistWidth);
        }
        if(bracketVisible){
            AddControl((RectTransform)deckBracketDropdown.transform,bracketWidth);
            AddControl((RectTransform)deckBracketList.transform,Mathf.Ceil(listLabel.preferredWidth+24));
            FitDeckFormatPopup(deckBracketDropdown,width,bracketWidth);
        }
        float toolsWidth=tools.Sum(item=>item.width)+gap*(tools.Length-1);
        // Keep the curve at the trailing edge. Move sorting as a group when the row is full.
        var curveRect=(RectTransform)deckCurve.transform;
        float curveX=width-curveWidth;
        if(x+toolsWidth+gap<=curveX){
            x=curveX-gap-toolsWidth;
            foreach(var tool in tools)AddControl(tool.rect,tool.width);
            x=curveX;
            AddControl(curveRect,curveWidth);
        }else{
            bool curveFits=x<=curveX;
            if(curveFits){x=curveX;AddControl(curveRect,curveWidth);}
            row++;x=0;
            foreach(var tool in tools)AddControl(tool.rect,tool.width);
            if(!curveFits){if(x>curveX)row++;x=Mathf.Max(0,curveX);AddControl(curveRect,curveWidth);}
        }
        mainDeckCountText.alignment=TextAnchor.MiddleLeft;
        FitDeckFormatPopup(deckFormatDropdown,width,formatWidth);
        FitDeckFormatPopup(deckSortDropdown,width,sortWidth);
        var popup=deckArrangement.template;
        popup.anchorMin=popup.anchorMax=Vector2.zero;popup.pivot=new Vector2(0,1);popup.anchoredPosition=new Vector2(0,-6);
        popup.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,Mathf.Min(width,arrangementWidth));
        deckHeaderLayoutKey=key;
        int rows=1+row;
        return deckHeaderLayoutHeight=rowHeight*rows+rowGap*(rows-1);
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
    {
        if(entries==null)return Enumerable.Empty<DeckEntry>();
        var order=CopyOrderFor(entries);
        IEnumerable<DeckEntry> display=!singleDeckCards&&(order==null||order.Count==0)?entries:DeckCopyOrder.Expand(entries,order);
        if(!singleDeckCards)display=display.Distinct();
        if(deckViewSort==DeckViewSort.Original)return display;
        if(deckViewSort==DeckViewSort.Shuffle){
            if(!ReferenceEquals(shuffledDeck,currentDeck))return display;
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
    private static int DeckSortType(CardDefinition card)
    {
        if(card==null)return 9;
        if(card.HasType(CardType.Land))return 7;
        CardType[] order={CardType.Creature,CardType.Planeswalker,CardType.Battle,CardType.Instant,CardType.Sorcery,CardType.Enchantment,CardType.Artifact};
        for(int i=0;i<order.Length;i++)if(card.HasType(order[i]))return i;
        return 8;
    }
    private static float DeckSortManaValue(CardDefinition card)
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
