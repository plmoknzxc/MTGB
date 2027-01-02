using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    Button coverButton;
    RawImage currentCoverArt;
    Text coverAction,coverCardName;
    bool hasDeckCover;
    const float CoverFooterHeight=100;
    static Texture2D coverShade;
    static readonly Rect CoverRegion=new Rect(.09f,.445f,.82f,.432f);

    static string CoverActionLabel()=>AiText("更换卡组封面","Change deck cover","デッキの表紙を変更");

    CardDefinition DeckCoverCard(DeckDefinition deck,bool automatic=false)
    {
        if(deck==null)return null;
        var chosen=automatic?null:DeckRepository.ResolveCard(deck.FindCoverEntry(),cards);
        if(chosen!=null)return chosen;
        var commander=DeckRepository.ResolveCard(deck.commanders?.FirstOrDefault(),cards);
        if(commander!=null)return commander;
        return RankedCoverCards(deck.cards).FirstOrDefault()??RankedCoverCards(deck.sideboard).FirstOrDefault();
    }

    // Sorting or shuffling the editor must not change the default cover or preview.
    IEnumerable<CardDefinition> RankedCoverCards(List<DeckEntry> entries)=>entries?
            .Where(e=>e!=null && e.count>0)
            .Select(e=>(entry:e,card:DeckRepository.ResolveCard(e,cards)))
            .Where(p=>p.card!=null)
            .OrderBy(p=>p.card.HasType(CardType.Land))
            .ThenByDescending(p=>p.card.HasType(CardType.Creature))
            .ThenByDescending(p=>p.entry.count)
            .ThenByDescending(p=>p.card.GetManaCost().Total)
            .ThenBy(p=>p.card.PrintingKey,StringComparer.Ordinal)
            .Select(p=>p.card)??Enumerable.Empty<CardDefinition>();

    CardDefinition[] LibraryPreviewCards(DeckDefinition deck)
    {
        if(deck==null)return Array.Empty<CardDefinition>();
        const int limit=3;
        IEnumerable<CardDefinition> Candidates()
        {
            yield return DeckRepository.ResolveCard(deck.FindCoverEntry(),cards);
            if(deck.commanders!=null)
                foreach(var entry in deck.commanders)
                    if(entry!=null && entry.count>0)yield return DeckRepository.ResolveCard(entry,cards);
            foreach(var card in RankedCoverCards(deck.cards))yield return card;
            foreach(var card in RankedCoverCards(deck.sideboard))yield return card;
        }

        var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var preview=new List<CardDefinition>(limit);
        var missing=new List<CardDefinition>(limit);
        foreach(var card in Candidates())
        {
            if(string.IsNullOrWhiteSpace(card?.cardName) || !seen.Add(card.cardName.Trim()))continue;
            // The local thumbnail loader also checks preferred and alternate printings.
            if(CardImageLibrary.TryLoadThumbnail(card,out _))
            {
                preview.Add(card);
                if(preview.Count==limit)break;
            }
            else if(missing.Count<limit)missing.Add(card);
        }
        foreach(var card in missing)
        {
            if(preview.Count==limit)break;
            preview.Add(card);
        }
        return preview.ToArray();
    }

    static RawImage CoverImage(Transform parent,string name)
    {
        var art=new GameObject(name,typeof(RectTransform),typeof(RawImage)).GetComponent<RawImage>();
        art.transform.SetParent(parent,false);
        art.raycastTarget=false;
        return art;
    }

    static RawImage CreateCoverBanner(RectTransform band)
    {
        band.gameObject.AddComponent<Image>().color=new Color32(14,21,33,255);
        var art=new GameObject("CoverArt",typeof(RectTransform),typeof(DeckCoverBanner)).GetComponent<DeckCoverBanner>();
        art.transform.SetParent(band,false);
        art.raycastTarget=false;
        Stretch(art.rectTransform,0,0,0,0);
        if(coverShade==null)
            coverShade=IntegratedUiUtility.HorizontalGradientTexture(128,1,new (float,Color)[]{
                (0,new Color(1,1,1,.87f)),(.26f,new Color(1,1,1,.72f)),
                (.54f,new Color(1,1,1,.10f)),(.7f,new Color(1,1,1,.03f)),(1,new Color(1,1,1,.36f))});
        var shade=CoverImage(band,"CoverShade");
        Stretch(shade.rectTransform,0,0,0,0);
        shade.texture=coverShade;
        shade.color=new Color32(9,15,26,255);
        return art;
    }

    static bool ShowCoverArt(RawImage art,CardDefinition card,bool banner=false)
    {
        Sprite face=null;
        if(card!=null)
        {
            if(banner)CardImageLibrary.TryLoadFullCard(card,0,out face);
            else CardImageLibrary.TryLoadThumbnail(card,out face);
        }
        bool available=face!=null;
        if(!available)
        {
            var theme=MenuThemeCatalog.Current;
            face=theme.Load<Sprite>(theme.HeaderArt)??Resources.Load<Sprite>(MenuThemeCatalog.Default.HeaderArt);
        }
        art.enabled=face!=null;
        if(art is DeckCoverBanner bannerArt)bannerArt.SetArt(face,available?CoverRegion:new Rect(0,0,1,1));
        else
        {
            float anchor=art is DeckLibraryBox ? .88f : .68f;
            CardArtCrop.Fill(art,face,available?CoverRegion:new Rect(0,0,1,1),available?anchor:.5f);
        }
        return available;
    }

    void SetupDeckCover(RectTransform panel)
    {
        // Keep the cover outside the scrolling rules and show the whole illustration.
        var row=AddImage(panel,"DeckCoverButton",Color.white);
        var rect=row.rectTransform;
        rect.anchorMin=Vector2.zero;
        rect.anchorMax=Vector2.right;
        rect.offsetMin=new Vector2(1,1);
        rect.offsetMax=new Vector2(-1,CoverFooterHeight);
        row.raycastTarget=true;
        coverButton=row.gameObject.AddComponent<Button>();
        coverButton.targetGraphic=row;
        var tint=coverButton.colors;
        tint.normalColor=MenuVisualTheme.Recess;
        tint.highlightedColor=tint.selectedColor=MenuVisualTheme.Slate;
        tint.pressedColor=MenuVisualTheme.ArchivePanel;
        coverButton.colors=tint;
        ButtonPressSound.Bind(coverButton);
        coverButton.onClick.AddListener(ShowDeckCover);
        var rule=AddImage(rect,"Rule",MenuVisualTheme.Etching);
        Stretch(rule.rectTransform,0,0,0,CoverFooterHeight-2);
        currentCoverArt=CoverImage(rect,"Illustration");
        var art=currentCoverArt.rectTransform;
        art.anchorMin=art.anchorMax=art.pivot=new Vector2(0,.5f);
        art.anchoredPosition=new Vector2(12,0);
        art.sizeDelta=new Vector2(106,78);
        coverAction=AddText(rect,"ChangeCover",CoverActionLabel(),19,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        FitCoverLabel(coverAction);
        Stretch(coverAction.rectTransform,132,32,16,49);
        coverCardName=AddText(rect,"CoverCardName","",16,MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
        FitCoverLabel(coverCardName);
        Stretch(coverCardName.rectTransform,132,32,49,13);
        var arrow=new GameObject("Arrow",typeof(RectTransform),typeof(DropdownChevron)).GetComponent<DropdownChevron>();
        arrow.transform.SetParent(rect,false);
        arrow.raycastTarget=false;
        arrow.color=MenuVisualTheme.Silver;
        arrow.rectTransform.anchorMin=arrow.rectTransform.anchorMax=new Vector2(1,.5f);
        arrow.rectTransform.anchoredPosition=new Vector2(-19,0);
        arrow.rectTransform.sizeDelta=new Vector2(20,20);
        arrow.rectTransform.localRotation=Quaternion.Euler(0,0,90);
        row.gameObject.SetActive(false);
    }

    void RefreshDeckCover()
    {
        if(coverButton==null)return;
        currentDeck?.NormalizeCover();
        var card=DeckCoverCard(currentDeck);
        hasDeckCover=card!=null;
        if(hasDeckCover)
        {
            coverAction.text=CoverActionLabel();
            coverCardName.text=GamePreferences.CardName(card);
            ShowCoverArt(currentCoverArt,card);
        }
        else currentCoverArt.texture=null;
        RefreshPreviewLayout();
    }

    static void FitCoverLabel(Text label)
    {
        label.supportRichText=false;
        label.GetComponent<PreferenceText>().Literal=true;
        label.resizeTextForBestFit=true;
        label.resizeTextMinSize=10;
        label.resizeTextMaxSize=label.fontSize;
        label.verticalOverflow=VerticalWrapMode.Truncate;
    }

    void ShowDeckCover()=>OpenCoverPicker(currentDeck,false);

    void OpenCoverPicker(DeckDefinition deck,bool fromLibrary)
    {
        if(deck==null)return;
        var choices=deck.commanders.Concat(deck.cards).Concat(deck.sideboard)
            .Where(e=>e!=null && e.count>0)
            .GroupBy(DeckCopyOrder.Key,StringComparer.OrdinalIgnoreCase)
            .Select(g=>(key:g.Key,card:DeckRepository.ResolveCard(g.First(),cards)))
            .Where(p=>p.card!=null).ToList();
        if(choices.Count==0)return;
        var panel=ExchangePanel(AiText("卡组封面","Deck cover","デッキの表紙"),new Vector2(1212,782));
        StyleDeckDialog(panel);
        panel.Find("DialogLintel/Panorama").GetComponent<Image>().color=new Color(1,1,1,.52f);
        var search=ExchangeInput(panel,"CoverSearch",new Vector2(400,355),new Vector2(352,44));
        MenuVisualTheme.StyleArchiveControl(search,recessed:true);
        var prompt=AddText(search.transform,"Placeholder",AiText("搜索卡名或编号","Card name or number","カード名・番号で検索"),18,MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
        Stretch(prompt.rectTransform,12,12,0,0);
        search.placeholder=prompt;
        Stretch(search.textComponent.rectTransform,12,12,0,0);
        var banner=PosterRect(panel,"CoverPreview",30,90,1152,144);
        var preview=CreateCoverBanner(banner);
        var title=AddText(banner,"DeckName",deck.name,35,Color.white,TextAnchor.MiddleLeft);
        MenuTypography.Use(title,MenuTypography.Face.Heading);
        FitCoverLabel(title);
        Place(title.rectTransform,new Vector2(-173,21),new Vector2(746,68));
        var detail=AddText(banner,"CoverName","",20,PosterGold,TextAnchor.MiddleLeft);
        FitCoverLabel(detail);
        Place(detail.rectTransform,new Vector2(-173,-27),new Vector2(746,42));
        var rule=AddImage(banner,"Rule",PosterGold);
        Stretch(rule.rectTransform,0,0,142,0);
        var empty=AddText(panel,"Empty",AiText("没有符合条件的牌","No matching cards","該当するカードがありません"),22,MenuVisualTheme.Silver,TextAnchor.MiddleCenter);
        Place(empty.rectTransform,new Vector2(0,-70),new Vector2(820,60));

        const int perPage=15;
        var slots=new (Button button,RawImage art,Text label)[perPage];
        var filtered=choices;
        string selected=choices.Find(p=>string.Equals(p.key,deck.coverKey,StringComparison.OrdinalIgnoreCase)).key??"";
        int page=Math.Max(0,choices.FindIndex(p=>p.key==selected))/perPage;
        var automatic=DeckCoverCard(deck,true);
        Button reset=null,previous=null,next=null;
        Text pageLabel=null;
        for(int i=0;i<perPage;i++)
        {
            var frame=AddImage(panel,"Cover_"+i,MenuVisualTheme.Etching);
            Place(frame.rectTransform,new Vector2((i%5-2)*234,73-i/5*144),new Vector2(216,130));
            frame.raycastTarget=true;
            var button=frame.gameObject.AddComponent<Button>();
            ButtonPressSound.Bind(button);
            var art=CoverImage(frame.transform,"Illustration");
            Stretch(art.rectTransform,3,3,3,37);
            button.targetGraphic=art;
            var tint=button.colors;
            tint.normalColor=new Color(.88f,.88f,.88f);
            tint.highlightedColor=tint.selectedColor=Color.white;
            tint.pressedColor=Color.gray;
            button.colors=tint;
            var strip=AddImage(frame.transform,"Nameplate",MenuVisualTheme.Recess);
            Stretch(strip.rectTransform,3,3,93,3);
            var label=AddText(strip.transform,"Name","",17,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
            FitCoverLabel(label);
            Stretch(label.rectTransform,6,6,0,0);
            slots[i]=(button,art,label);
            int slot=i;
            button.onClick.AddListener(()=>Select(filtered[page*perPage+slot].key));
        }
        Button ActionButton(string id,string caption,int x,int width,Action pressed,bool primary=false)
        {
            var button=ExchangeButton(panel,id,caption,new Vector2(x,-333),pressed,primary);
            ((RectTransform)button.transform).sizeDelta=new Vector2(width,48);
            return button;
        }
        reset=ActionButton("AutoCover",AiText("自动选择","Auto","自動選択"),-476,200,()=>Select(""));
        previous=ActionButton("Previous",AiText("上一页","Previous","前へ"),-163,132,()=>{page--;Draw();});
        pageLabel=AddText(panel,"Page","",20,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleCenter);
        Place(pageLabel.rectTransform,new Vector2(-27,-333),new Vector2(136,46));
        next=ActionButton("Next",AiText("下一页","Next","次へ"),109,132,()=>{page++;Draw();});
        ActionButton("Cancel",AiText("取消","Cancel","キャンセル"),328,144,CloseDeckExchange);
        ActionButton("ApplyCover",AiText("应用封面","Apply","適用"),496,160,()=>{
            if(fromLibrary && deck.coverKey!=selected)
            {
                try
                {
                    if(!LibraryDeckCurrent(deck))
                    {
                        detail.text=AiText("卡组已更改，请重新选择","Deck changed. Select it again.","デッキが変更されました。選択し直してください。");
                        return;
                    }
                    var copy=CloneDeck(deck);
                    copy.coverKey=selected;
                    LibraryDeckChanged(DeckRepository.SaveReplacing(deck.name,copy));
                }
                catch(Exception error){detail.text=error.Message;}
                return;
            }
            if(currentDeck==deck && deck.coverKey!=selected)
            {
                deck.coverKey=selected;
                MarkDeckDirty();
                RefreshDeckCover();
            }
            CloseDeckExchange();
        },true);
        search.onValueChanged.AddListener(value=>{
            string query=value.Trim();
            bool Match(string s)=>s!=null && s.IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0;
            filtered=query.Length==0?choices:choices.Where(p=>Match(p.key)||Match(p.card.cardName)||Match(GamePreferences.CardName(p.card))).ToList();
            page=0;
            Draw();
        });
        Draw();
        Select(selected);

        void Select(string key)
        {
            selected=key;
            var card=key.Length==0?automatic:choices.Find(p=>p.key==key).card;
            ShowCoverArt(preview,card,true);
            detail.text=(key.Length==0?AiText("自动选择","Auto","自動選択")+"  ·  ":"")+GamePreferences.CardName(card)+"  ·  "+card.PrintingKey;
            reset.interactable=key.Length!=0;
            Highlight();
        }

        void Highlight()
        {
            for(int i=0;i<perPage && page*perPage+i<filtered.Count;i++)
            {
                bool active=filtered[page*perPage+i].key==selected;
                var slot=slots[i];
                slot.button.GetComponent<Image>().color=active?PosterGold:MenuVisualTheme.Recess;
                slot.label.color=active?PosterGold:MenuVisualTheme.ArchivePaper;
            }
        }

        void Draw()
        {
            int pages=Mathf.Max(1,(filtered.Count+perPage-1)/perPage);
            page=Mathf.Clamp(page,0,pages-1);
            previous.interactable=page>0;
            next.interactable=page+1<pages;
            pageLabel.text=filtered.Count==0?"":(page+1)+" / "+pages;
            empty.gameObject.SetActive(filtered.Count==0);
            for(int i=0;i<perPage;i++)
            {
                int index=page*perPage+i;
                var slot=slots[i];
                slot.button.gameObject.SetActive(index<filtered.Count);
                if(index>=filtered.Count)continue;
                var card=filtered[index].card;
                slot.button.interactable=ShowCoverArt(slot.art,card);
                slot.label.text=GamePreferences.CardName(card);
            }
            Highlight();
        }
    }
}
