using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    Canvas deckLibraryCanvas;
    Coroutine libraryArtLoad, libraryPoolLoad;
    readonly List<PreparedCollection> preparedCollections = new();
    DeckDefinition[] warmingDecks = Array.Empty<DeckDefinition>();
    string lastEditedPath;
    Action redrawLibrary;
    string libraryFormat="",librarySearch="";
    int libraryPage;
    string librarySelectedPath;
    bool revealSavedDeck;
    InputField librarySearchField;
    const int LibraryPageSize=6;
    static Texture2D libraryShade;

    void ShowDeckLibrary()
    {
        if(AwaitCardData(ShowDeckLibrary))return;
        RefreshDeckFiles();
        if(deckLibraryCanvas!=null){redrawLibrary();return;}
        EnsureCollectionIndex();
        CloseAdvancedSearch();
        ClearCollectionPage();
        pendingDeckArt.Clear();
        SetDeckLoading(false);
        SetScreenVisible(startScreenGroup,false);
        SetScreenVisible(deckBuilderGroup,false);
        deckLibraryCanvas=ReplayWidgets.Canvas("DeckLibraryCanvas",550);
        deckLibraryCanvas.GetComponent<CanvasScaler>().screenMatchMode=CanvasScaler.ScreenMatchMode.Expand;
        var surface=ReplayWidgets.Panel(deckLibraryCanvas.transform,"Background",0,0,0,0,MenuVisualTheme.Ink);
        Stretch(surface,0,0,0,0);
        MenuVisualTheme.Background(surface,MenuThemeArtwork.Role.Replay,.22f);
        if(libraryShade==null)
        {
            var edge=new Color(.02f,.021f,.043f,.74f);
            var dim=new Color(.02f,.021f,.043f,.69f);
            var center=new Color(.02f,.021f,.043f,.23f);
            libraryShade=IntegratedUiUtility.VerticalGradientTexture(1,96,new (float,Color)[]{
                (0,edge),(.20f,dim),(.32f,center),(.49f,dim),(.55f,dim),(.64f,center),(.82f,dim),(1,edge)});
            libraryShade.hideFlags=HideFlags.HideAndDontSave;
        }
        var shade=CoverImage(surface,"Shade");
        shade.texture=libraryShade;
        Stretch(shade.rectTransform,0,0,0,0);
        var root=ReplayWidgets.Rect(deckLibraryCanvas.transform,"DeckLibraryPage",0,0,1640,1080);
        MenuTypography.Scope(root);

        var back=LibraryAction(root,"LeaveDeckLibrary",AiText("返回","Back","戻る"),-754,457,132,()=>{
            HideDeckLibrary();
            libraryFormat=librarySearch="";
            libraryPage=0;
            librarySelectedPath=null;
            ShowStartScreenNow();
        });
        LibraryArrow(back.transform,-44,-90);
        Stretch(back.GetComponentInChildren<Text>().rectTransform,32,10,2,2);
        LibraryRule(root,-672,457,1,38);
        LibraryText(root,AiText("我的卡组","My decks","マイデッキ"),-365,459,530,76,38,MenuVisualTheme.ArchivePaper,true);
        var search=ExchangeInput(root,"DeckLibrarySearch",new Vector2(220,457),new Vector2(380,50));
        librarySearchField=search;
        var hint=AddText(search.transform,"Placeholder",AiText("搜索卡组名","Search decks","デッキ名で検索"),
            18,MenuVisualTheme.Stone,TextAnchor.MiddleLeft);
        Stretch(hint.rectTransform,16,12,0,0);
        Stretch(search.textComponent.rectTransform,16,12,0,0);
        search.placeholder=hint;
        search.SetTextWithoutNotify(librarySearch);
        MenuVisualTheme.StyleSearchInput(search);
        LibraryAction(root,"ImportLibraryDeck",AiText("导入卡组","Import","インポート"),513,457,174,()=>OpenLibraryDeck(null,true));
        LibraryAction(root,"NewLibraryDeck",AiText("新建卡组","New deck","新規デッキ"),718,457,204,()=>OpenLibraryDeck(null));

        var tabs=ReplayWidgets.Rect(root,"Formats",0,371,1640,62);
        LibraryRule(root,0,340,1640,1);
        var extra=ReplayWidgets.Panel(root,"FormatPicker",0,0,3840,2160,new Color(0,0,0,.38f));
        var close=extra.gameObject.AddComponent<Button>();
        close.transition=Selectable.Transition.None;
        close.onClick.AddListener(()=>extra.gameObject.SetActive(false));
        var options=ReplayWidgets.Panel(extra,"MoreFormats",0,0,492,0,MenuVisualTheme.ArchivePanel);
        MenuVisualTheme.SectionTop(options,MenuVisualTheme.MainAccent);
        extra.gameObject.SetActive(false);
        var more=LibraryAction(tabs,"OtherFormats",AiText("更多赛制","More formats","その他の形式"),0,0,188,()=>{
            extra.SetAsLastSibling();
            extra.gameObject.SetActive(true);
        });
        ((RectTransform)more.transform).sizeDelta=new Vector2(188,44);
        LibraryArrow(more.transform,71,0);
        Stretch(more.GetComponentInChildren<Text>().rectTransform,10,38,2,2);
        var formats=new[]{""}.Concat(DeckFormatLegality.Keys).ToArray();
        var rows=new (Button button,Image marker,Text name)[formats.Length];
        for(int i=0;i<formats.Length;i++)
        {
            string format=formats[i];
            var button=LibraryTab(tabs,"Filter_"+(format==""?"all":format),LibraryFormatName(format),0,0,180,()=>{
                extra.gameObject.SetActive(false);
                libraryFormat=format;
                libraryPage=0;
                redrawLibrary();
            });
            var line=LibraryRule(button.transform,0,-30,120,3);
            line.color=MenuVisualTheme.MainAccent;
            rows[i]=(button,line,button.GetComponentInChildren<Text>());
        }

        var inspector=ReplayWidgets.Rect(root,"SelectedDeck",0,-454,1640,120);
        LibraryRule(inspector,0,62,1640,1);
        var name=LibraryText(inspector,"",-568,15,504,48,24,MenuVisualTheme.MainAccent,true);
        name.name="SelectedDeckName";
        var caption=LibraryText(inspector,"",-568,-24,504,34,17,MenuVisualTheme.Stone);
        DeckDefinition selectedDeck=null;
        var cover=LibraryAction(inspector,"CoverLibraryDeck",AiText("更换封面","Cover","表紙変更"),-166,0,168,
            ()=>OpenCoverPicker(selectedDeck,true));
        LibraryAction(inspector,"RenameLibraryDeck",AiText("重命名","Rename","名前の変更"),8,0,148,
            ()=>ShowLibraryName(selectedDeck,false));
        LibraryAction(inspector,"CopyLibraryDeck",AiText("复制","Duplicate","複製"),164,0,132,
            ()=>ShowLibraryName(selectedDeck,true));
        LibraryAction(inspector,"ExportLibraryDeck",AiText("导出","Export","エクスポート"),312,0,132,
            ()=>OpenDeckExport(CloneDeck(selectedDeck)));
        var delete=LibraryAction(inspector,"DeleteLibraryDeck",AiText("删除","Delete","削除"),460,0,132,
            ()=>ShowLibraryDelete(selectedDeck));
        delete.GetComponentInChildren<Text>().color=MenuVisualTheme.Warning;
        LibraryRule(inspector,567,0,1,32);
        LibraryAction(inspector,"EditLibraryDeck",AiText("编辑卡组","Edit deck","デッキ編集"),718,0,204,
            ()=>OpenLibraryDeck(selectedDeck),primary:true);

        var slots=new LibrarySlot[LibraryPageSize];
        DeckDefinition[] pageDecks=Array.Empty<DeckDefinition>();
        for(int i=0;i<slots.Length;i++)slots[i]=new LibrarySlot(this,root,i,Select);
        var empty=LibraryText(root,"",0,0,790,96,25,MenuVisualTheme.Silver);
        empty.alignment=TextAnchor.MiddleCenter;
        var pageText=LibraryText(root,"",765,371,110,50,19,MenuVisualTheme.ArchivePaper);
        pageText.alignment=TextAnchor.MiddleCenter;
        var previous=LibraryAction(root,"LibraryPrevious","",-852,-14,60,()=>{libraryPage--;redrawLibrary();});
        var next=LibraryAction(root,"LibraryNext","",852,-14,60,()=>{libraryPage++;redrawLibrary();});
        var previousArrow=LibraryArrow(previous.transform,0,-90);
        var nextArrow=LibraryArrow(next.transform,0,90);
        ((RectTransform)previous.transform).sizeDelta=((RectTransform)next.transform).sizeDelta=new Vector2(60,90);
        previousArrow.rectTransform.localScale=nextArrow.rectTransform.localScale=Vector3.one*2.2f;
        previousArrow.color=nextArrow.color=MenuVisualTheme.ArchivePaper;
        var clearSelection=surface.gameObject.AddComponent<Button>();
        clearSelection.transition=Selectable.Transition.None;
        clearSelection.navigation=new Navigation{mode=Navigation.Mode.None};
        clearSelection.onClick.AddListener(()=>Select(null));
        search.onValueChanged.AddListener(value=>{librarySearch=value;libraryPage=0;redrawLibrary();});
        redrawLibrary=Draw;
        Draw();

        void Select(DeckDefinition value)
        {
            foreach(var slot in slots)slot.Highlight(value);
            inspector.gameObject.SetActive(value!=null);
            librarySelectedPath=value?.sourcePath;
            PrepareLibraryPage(value,pageDecks);
            if(ReferenceEquals(selectedDeck,value))return;
            selectedDeck=value;
            if(value==null)return;
            name.text=value.name;
            int main=DeckRepository.GetTotalCount(value),side=DeckRepository.GetTotalCount(value,true);
            int commanders=value.commanders.Where(e=>e!=null).Sum(e=>e.count);
            caption.text=commanders>0
                ?AiText($"主将 {commanders}  ·  主牌 {main}",$"CMD {commanders}  ·  Main {main}",$"統率者 {commanders}  ·  メイン {main}")
                :AiText($"主牌 {main}  ·  备牌 {side}",$"Main {main}  ·  Side {side}",$"メイン {main}  ·  サイド {side}");
            cover.interactable=DeckCoverCard(value)!=null;
        }

        void Draw()
        {
            string query=librarySearch.Trim();
            var results=decks.Where(d=>d.name.IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0)
                .ToLookup(FormatOf);
            var matches=(libraryFormat==""?DeckFormatLegality.Keys.SelectMany(key=>results[key]):results[libraryFormat]).ToList();
            // Keep tabs fixed while typing. The picker also offers empty formats for a new deck.
            var populated=decks.Select(FormatOf).Distinct().ToList();
            var pinned=DeckFormatLegality.Keys.Where(populated.Contains).Take(5).ToList();
            if(libraryFormat!="" && !pinned.Contains(libraryFormat))
            {
                if(pinned.Count==5)pinned.RemoveAt(4);
                pinned.Add(libraryFormat);
            }
            int overflow=0;
            float left=-820;
            for(int i=0;i<formats.Length;i++)
            {
                string key=formats[i];
                int count=key==""?results.Sum(group=>group.Count()):results[key].Count();
                bool selected=key==libraryFormat;
                bool tab=key=="" || pinned.Contains(key);
                var row=rows[i];
                var rect=(RectTransform)row.button.transform;
                var host=tab?tabs:options;
                if(rect.parent!=host)rect.SetParent(host,false);
                row.name.text=LibraryFormatName(key)+(count>0?"   "+count:"");
                row.name.color=selected?MenuVisualTheme.MainAccent:tab?MenuVisualTheme.ArchivePaper:MenuVisualTheme.Silver;
                row.marker.enabled=selected;
                if(tab)
                {
                    float width=Mathf.Clamp(row.name.preferredWidth+38,124,192);
                    Place(rect,new Vector2(left+width*.5f,0),new Vector2(width,56));
                    row.marker.rectTransform.sizeDelta=new Vector2(width-18,3);
                    left+=width+4;
                }
                else
                {
                    Place(rect,new Vector2(overflow%2==0?-120:120,-38-(overflow/2)*58),new Vector2(232,54));
                    rect.anchorMin=rect.anchorMax=new Vector2(.5f,1);
                    overflow++;
                }
            }
            float menuHeight=20+((overflow+1)/2)*58;
            ((RectTransform)more.transform).anchoredPosition=new Vector2(left+110,0);
            Place(options,new Vector2(Mathf.Min(left+220,565),333-menuHeight*.5f),new Vector2(492,menuHeight));
            int pages=Math.Max(1,(matches.Count+LibraryPageSize-1)/LibraryPageSize);
            int picked=string.IsNullOrEmpty(librarySelectedPath)?-1:matches.FindIndex(d=>string.Equals(d.sourcePath,librarySelectedPath,StringComparison.OrdinalIgnoreCase));
            if(revealSavedDeck && picked>=0)libraryPage=picked/LibraryPageSize;
            revealSavedDeck=false;
            libraryPage=Mathf.Clamp(libraryPage,0,pages-1);
            int start=libraryPage*LibraryPageSize;
            int visible=Math.Min(LibraryPageSize,matches.Count-start);
            pageDecks=matches.GetRange(start,visible).ToArray();
            for(int i=0;i<slots.Length;i++)slots[i].Bind(i<visible?matches[start+i]:null,i,visible);
            Select(picked>=start && picked<start+visible?matches[picked]:null);
            previous.gameObject.SetActive(libraryPage>0);
            next.gameObject.SetActive(libraryPage+1<pages);
            pageText.text=pages>1?(libraryPage+1)+" / "+pages:"";
            empty.text=matches.Count>0?"":query.Length>0?AiText("没有匹配的卡组","No matching decks","該当するデッキがありません"):
                libraryFormat==""?AiText("还没有卡组","No decks yet","デッキはまだありません"):
                AiText("此赛制下还没有卡组","No decks in this format yet","このフォーマットのデッキはまだありません");
        }
    }

    bool LibraryDeckCurrent(DeckDefinition deck)=>deckLibraryCanvas!=null && deck!=null &&
        decks.Contains(deck) && DeckRepository.DirectoryRevision()==deckDirectoryRevision;

    void LibraryDeckChanged(string path)
    {
        CloseDeckExchange();
        RefreshDeckFiles(true);
        librarySelectedPath=path;
        revealSavedDeck=path!=null;
        var saved=path==null?null:decks.Find(d=>string.Equals(d.sourcePath,path,StringComparison.OrdinalIgnoreCase));
        if(saved!=null && saved.name.IndexOf(librarySearch.Trim(),StringComparison.OrdinalIgnoreCase)<0)
        {
            librarySearch="";
            librarySearchField.SetTextWithoutNotify("");
        }
        redrawLibrary?.Invoke();
    }

    void RefreshDeckLibraryFiles()
    {
        string previous=deckDirectoryRevision;
        RefreshDeckFiles();
        if(previous!=deckDirectoryRevision)redrawLibrary?.Invoke();
    }

    void OpenLibraryDeck(DeckDefinition deck,bool import=false)
    {
        if(deckLibraryCanvas==null)return;
        int index=-1;
        if(deck!=null)
        {
            // External edits can reorder files between the last scan and the click.
            RefreshDeckLibraryFiles();
            index=decks.FindIndex(d=>string.Equals(d.sourcePath,deck.sourcePath,StringComparison.OrdinalIgnoreCase));
            if(index<0)return;
            lastEditedPath=deck.sourcePath;
        }
        CloseLibrary(true);
        try { EnterLibraryDeck(index,libraryFormat,import); }
        finally { preparedCollections.Clear(); }
    }

    sealed class PreparedCollection
    {
        public string Key;
        public int Catalog;
        public string Language;
        public object Locale;
        public Func<CardDefinition,bool> Predicate;
        public readonly List<CardDefinition> Results = new();
    }

    PreparedCollection FindPreparedCollection(AdvancedCardSearch search, DeckFit fit)
    {
        if (collectionQuery.Length != 0 || preparedCollections.Count == 0) return null;
        string key = fit.Key + ":" + JsonUtility.ToJson(search);
        return preparedCollections.Find(p => p.Key == key && p.Catalog == CardDatabaseRepository.CatalogRevision
            && p.Language == GamePreferences.Language && ReferenceEquals(p.Locale, GamePreferences.PublishedCardText));
    }

    void StopLibraryPreparation()
    {
        if (libraryArtLoad != null) StopCoroutine(libraryArtLoad);
        if (libraryPoolLoad != null) StopCoroutine(libraryPoolLoad);
        libraryArtLoad = libraryPoolLoad = null;
        warmingDecks = Array.Empty<DeckDefinition>();
    }

    void PrepareLibraryPage(DeckDefinition selected, DeckDefinition[] visible)
    {
        var recent = lastEditedPath == null ? null : visible.FirstOrDefault(d => d.sourcePath == lastEditedPath);
        var choices = new[] { selected, recent }.Concat(visible).Where(d => d != null).Distinct().Take(3).ToArray();
        if (choices.SequenceEqual(warmingDecks)) return;
        StopLibraryPreparation();
        if (choices.Length == 0) return;
        warmingDecks = choices;
        libraryArtLoad = StartCoroutine(WarmLibraryArt(choices));
        if (collectionQuery.Length == 0)
            libraryPoolLoad = StartCoroutine(WarmLibraryPools(choices));
    }

    IEnumerator WarmLibraryArt(DeckDefinition[] choices)
    {
        yield return null;
        var timer = System.Diagnostics.Stopwatch.StartNew();
        int main = DeckViewRange(mainDeckContent, true).end;
        int side = DeckViewRange(sideboardContent, true).end;
        foreach (var deck in choices)
        {
            var first = SortedDeckEntries(deck.cards, deck.mainOrder, false).Take(main);
            var extra = SortedDeckEntries(deck.sideboard, deck.sideboardOrder, false).Take(side);
            foreach (var entry in first.Concat(deck.commanders).Concat(extra).Distinct())
            {
                if (entry == null) continue;
                var card = DeckRepository.ResolveCard(entry, cards);
                if (card != null) CardImageLibrary.TryLoadThumbnail(card, out _);
                if (timer.ElapsedMilliseconds < 4) continue;
                yield return null;
                timer.Restart();
            }
        }
        libraryArtLoad = null;
    }

    IEnumerator WarmLibraryPools(DeckDefinition[] choices)
    {
        yield return null;
        while (!GamePreferences.Ready) yield return null;
        foreach (var source in choices)
        {
            var deck = CloneDeck(source);
            DeckCompanion.ClearMissing(deck);
            var fit = new DeckFit(deck, cards);
            var search = advancedSearch.Copy();
            search.UseDeckFormat(deck.format, deck.banlist);
            search.CommanderFit = fit.HasCommander;
            search.CompanionFit = fit.HasCompanion;
            if (FindPreparedCollection(search, fit) != null) continue;
            var pool = new PreparedCollection {
                Key = fit.Key + ":" + JsonUtility.ToJson(search),
                Catalog = CardDatabaseRepository.CatalogRevision,
                Language = GamePreferences.Language, Locale = GamePreferences.PublishedCardText
            };
            if (search.Format != 0 && !search.CommanderNoBanlist)
            {
                // Share the editor's index with the legality badges. Let an in-flight index build
                // finish even when a selection change cancels this preview coroutine.
                while (deckLegality.Loading) yield return null;
                StartCoroutine(deckLegality.Refresh(DeckFormatLegality.Keys[search.Format-1], search.Banlist, cards));
                while (deckLegality.Loading) yield return null;
                if (!string.IsNullOrEmpty(deckLegality.Error)) continue;
            }
            pool.Predicate = CompileCollectionCriteria(search, deckLegality);
            yield return CollectPrintings(pool.Results, search, fit, pool.Predicate, "", search.Source, 6);
            // No partially prepared result may reach the editor, even when the user switches decks.
            if (preparedCollections.Count == 3) preparedCollections.RemoveAt(0);
            preparedCollections.Add(pool);
            foreach (var card in pool.Results.Take(CollectionPageSize))
            {
                CardImageLibrary.TryLoadThumbnail(card, out _);
                yield return null;
            }
        }
        libraryPoolLoad = null;
    }

    void HideDeckLibrary() => CloseLibrary(false);

    void CloseLibrary(bool opening)
    {
        StopLibraryPreparation();
        if (!opening) preparedCollections.Clear();
        if(deckLibraryCanvas==null)return;
        deckLibraryCanvas.gameObject.SetActive(false);
        Destroy(deckLibraryCanvas.gameObject);
        deckLibraryCanvas=null;
        redrawLibrary=null;
        librarySearchField=null;
    }

    static string FormatOf(DeckDefinition deck)=>Array.IndexOf(DeckFormatLegality.Keys,deck.format)>=0?deck.format:"none";

    static string LibraryFormatName(string key)=>key switch
    {
        ""=>AiText("全部卡组","All decks","すべて"),
        "none"=>AiText("其他","Other","その他"),
        _=>GamePreferences.T(DeckFormatLegality.FormatName(key))
    };

    static Image LibraryRule(Transform host,float x,float y,float width,float height)
    {
        var image=ReplayWidgets.Panel(host,"Line",x,y,width,height,MenuVisualTheme.Etching).GetComponent<Image>();
        image.raycastTarget=false;
        return image;
    }

    static DropdownChevron LibraryArrow(Transform host,float x,float angle)
    {
        var arrow=ReplayWidgets.Rect(host,"Chevron",x,0,18,18).gameObject.AddComponent<DropdownChevron>();
        arrow.raycastTarget=false;
        arrow.color=MenuVisualTheme.Silver;
        arrow.rectTransform.localScale=Vector3.one*1.4f;
        arrow.rectTransform.localRotation=Quaternion.Euler(0,0,angle);
        return arrow;
    }

    static Button LibraryAction(Transform host,string id,string text,float x,float y,float width,Action action,bool primary=false)
    {
        var button=ReplayWidgets.Button(host,text,x,y,width,action,primary);
        button.name=id;
        MenuVisualTheme.StyleDeckTool(button,primary);
        var label=button.GetComponentInChildren<Text>(true);
        label.horizontalOverflow=HorizontalWrapMode.Wrap;
        label.resizeTextMaxSize=primary?26:24;
        return button;
    }

    static Button LibraryTab(Transform host,string id,string caption,float x,float y,float width,Action action)
    {
        var rect=ReplayWidgets.Panel(host,id,x,y,width,54,Color.clear);
        var button=rect.gameObject.AddComponent<Button>();
        var label=LibraryText(rect,caption,0,0,width,48,20,MenuVisualTheme.ArchivePaper);
        Stretch(label.rectTransform,6,6,2,2);
        label.alignment=TextAnchor.MiddleCenter;
        var tint=button.colors;
        var hit=rect.GetComponent<Image>();
        hit.color=Color.white;
        button.targetGraphic=hit;
        tint.normalColor=tint.selectedColor=Color.clear;
        var accent=MenuVisualTheme.MainAccent;
        tint.highlightedColor=new Color(accent.r,accent.g,accent.b,.13f);
        tint.pressedColor=new Color(accent.r,accent.g,accent.b,.24f);
        tint.disabledColor=new Color(1,1,1,.32f);
        tint.fadeDuration=.09f;
        button.colors=tint;
        ButtonPressSound.Bind(button);
        button.onClick.AddListener(()=>action());
        return button;
    }

    static Text LibraryText(Transform parent,string value,float x,float y,float w,float h,int size,Color color,bool heading=false)
    {
        var label=ReplayWidgets.Label(parent,value,x,y,w,h,size);
        label.color=color;
        if(heading)MenuTypography.Use(label,MenuTypography.Face.Heading);
        FitCoverLabel(label);
        MenuTypography.OutlineOnArt(label);
        return label;
    }

    // Only visible decks request artwork. A slot reuses its case across pages.
    sealed class LibrarySlot
    {
        readonly MainMenuController menu;
        readonly RectTransform root,display,tabletopShadow;
        readonly DeckLibraryBox box;
        static Texture2D shadowTexture;

        static Texture2D ContactShadow()
        {
            if(shadowTexture!=null)return shadowTexture;
            // Fade to zero before every texture edge, even when stretched over the table.
            const int size=64;
            var pixels=new Color32[size*size];
            for(int y=0;y<size;y++)
                for(int x=0;x<size;x++)
                {
                    float u=x*2f/(size-1)-1, v=y*2f/(size-1)-1;
                    float a=Mathf.Clamp01(1-u*u*u*u-v*v);
                    pixels[y*size+x]=new Color32(0,0,0,(byte)(230*a*a));
                }
            shadowTexture=new Texture2D(size,size,TextureFormat.RGBA32,false)
            {
                name="Deck shadow",wrapMode=TextureWrapMode.Clamp,hideFlags=HideFlags.HideAndDontSave
            };
            shadowTexture.SetPixels32(pixels);
            shadowTexture.Apply(false,true);
            return shadowTexture;
        }
        readonly Text title,format;
        readonly TMPro.TextMeshProUGUI colors;
        DeckDefinition deck;

        internal LibrarySlot(MainMenuController menu,RectTransform page,int index,Action<DeckDefinition> select)
        {
            this.menu=menu;
            root=ReplayWidgets.Panel(page,"DeckLibrarySlot_"+index,0,0,454,342,Color.clear);
            var shadow=CoverImage(root,"Shadow");
            shadow.texture=ContactShadow();
            display=ReplayWidgets.Rect(root,"DeckBox",0,30,316,244);
            box=DeckLibraryBox.Create(display);
            tabletopShadow=shadow.rectTransform;
            var button=root.gameObject.AddComponent<Button>();
            button.transition=Selectable.Transition.None;
            button.onClick.AddListener(()=>select(deck));
            ButtonPressSound.Bind(button);
            var click=new UnityEngine.EventSystems.EventTrigger.Entry{eventID=UnityEngine.EventSystems.EventTriggerType.PointerClick};
            click.callback.AddListener(data=>{
                if(data is UnityEngine.EventSystems.PointerEventData p && p.clickCount==2 &&
                    p.button==UnityEngine.EventSystems.PointerEventData.InputButton.Left)menu.OpenLibraryDeck(deck);
            });
            var events=root.gameObject.AddComponent<UnityEngine.EventSystems.EventTrigger>().triggers;
            events.Add(click);
            void Hover(UnityEngine.EventSystems.EventTriggerType type,bool over)
            {
                var entry=new UnityEngine.EventSystems.EventTrigger.Entry{eventID=type};
                entry.callback.AddListener(_=>{hovered=over;if(!active)UpdatePose();});
                events.Add(entry);
            }
            Hover(UnityEngine.EventSystems.EventTriggerType.PointerEnter,true);
            Hover(UnityEngine.EventSystems.EventTriggerType.PointerExit,false);
            title=LibraryText(root,"",0,-114,440,45,25,MenuVisualTheme.ArchivePaper,true);
            title.alignment=TextAnchor.MiddleCenter;
            format=LibraryText(root,"",0,-151,236,32,16,MenuVisualTheme.Silver);
            format.alignment=TextAnchor.MiddleCenter;
            colors=CardSymbolText.Create(root,"DeckColors",19,Color.white);
            colors.alignment=TMPro.TextAlignmentOptions.Center;
            colors.textWrappingMode=TMPro.TextWrappingModes.NoWrap;
            colors.raycastTarget=false;
        }

        bool hovered,active,snap;
        float opening,emphasis,scale=1;
        Coroutine moving;
        RectTransform fan;
        RectTransform[] samples;

        internal void Highlight(DeckDefinition selected)
        {
            active=deck!=null && deck==selected;
            title.color=active?MenuVisualTheme.MainAccent:MenuVisualTheme.ArchivePaper;
            UpdatePose();
        }

        void UpdatePose()
        {
            float open=active || hovered?1:0;
            float accent=active?1:0;
            if(moving!=null)menu.StopCoroutine(moving);
            moving=null;
            if(snap || !root.gameObject.activeInHierarchy ||
                (Mathf.Approximately(opening,open) && Mathf.Approximately(emphasis,accent)))
            {
                Pose(open,accent);
                snap=false;
                return;
            }
            moving=menu.StartCoroutine(Slide(open,accent));
        }

        // Hover moves only the box. Its accent and the toolbar follow the clicked deck.
        System.Collections.IEnumerator Slide(float open,float accent)
        {
            float start=opening,from=emphasis,elapsed=0;
            float duration=open>start?.32f:.22f;
            while(elapsed<duration)
            {
                yield return null;
                if(root==null || !root.gameObject.activeInHierarchy)yield break;
                elapsed+=Time.unscaledDeltaTime;
                Pose(Mathf.SmoothStep(start,open,elapsed/duration),Mathf.SmoothStep(from,accent,elapsed/duration));
            }
            moving=null;
        }

        void Pose(float value,float accent)
        {
            opening=value;
            emphasis=accent;
            display.anchoredPosition=new Vector2(0,29-7*value);
            display.localScale=Vector3.one*scale;
            box.SetPose(value,accent);
            Place(tabletopShadow,new Vector2(0,29-96*scale),new Vector2(399,62)*scale);

            float rise=Mathf.SmoothStep(0,1,Mathf.InverseLerp(.36f,1f,value));
            if(rise<=0)
            {
                if(fan!=null)fan.gameObject.SetActive(false);
                return;
            }
            if(fan==null)CreatePreview();
            fan.gameObject.SetActive(samples.Length>0);
            for(int i=0;i<samples.Length;i++)
            {
                float wing=samples.Length==2?i-.5f:i==0?0:i==1?-1:1;
                samples[i].anchoredPosition=new Vector2(wing*63*rise,Mathf.Lerp(-156,-14-18*Mathf.Abs(wing),rise));
                samples[i].localRotation=Quaternion.Euler(0,0,-wing*14*rise);
            }
        }

        // Clip the rising cards at the mouth, behind the cover and in front of the lid.
        void CreatePreview()
        {
            var cards=menu.LibraryPreviewCards(deck);
            fan=ReplayWidgets.Rect(display,"PreviewCards",0,-6,440,182);
            fan.pivot=new Vector2(.5f,0);
            fan.SetSiblingIndex(1);
            fan.gameObject.AddComponent<RectMask2D>();
            samples=new RectTransform[cards.Length];
            for(int i=0;i<cards.Length;i++)
            {
                var rect=samples[i]=ReplayWidgets.Rect(fan,"PreviewCard_"+i,0,0,112,156);
                rect.anchorMin=rect.anchorMax=rect.pivot=new Vector2(.5f,0);
                var image=rect.gameObject.AddComponent<Image>();
                image.raycastTarget=false;
                image.preserveAspect=true;
                if(CardImageLibrary.TryLoadThumbnail(cards[i],out var sprite))
                    image.sprite=sprite;
                else
                {
                    image.color=MenuVisualTheme.Ink;
                    var label=LibraryText(rect,GamePreferences.CardName(cards[i]),0,25,100,64,14,MenuVisualTheme.ArchivePaper);
                    label.alignment=TextAnchor.MiddleCenter;
                    label.raycastTarget=false;
                }
                var shadow=rect.gameObject.AddComponent<Shadow>();
                shadow.effectColor=new Color(0,0,0,.75f);
                shadow.effectDistance=new Vector2(0,-3);
            }
            if(samples.Length>0)samples[0].SetAsLastSibling();
        }

        internal void Bind(DeckDefinition value,int index,int visible)
        {
            int columns=Math.Min(3,visible-index/3*3);
            scale=visible==1?1.55f:visible<=3?1.20f:1;
            root.anchoredPosition=new Vector2((index%3-(columns-1)*.5f)*534,visible<=3?-14:162-index/3*354);
            root.sizeDelta=new Vector2(444*scale,342*scale);
            title.rectTransform.anchoredPosition=new Vector2(0,-114-(scale-1)*134);
            float baseline=-151-(scale-1)*134;
            format.rectTransform.anchoredPosition=new Vector2(format.rectTransform.anchoredPosition.x,baseline);
            colors.rectTransform.anchoredPosition=new Vector2(colors.rectTransform.anchoredPosition.x,baseline);
            if(ReferenceEquals(deck,value) && (value!=null || !root.gameObject.activeSelf))return;
            if(fan!=null)
            {
                fan.gameObject.SetActive(false);
                UnityEngine.Object.Destroy(fan.gameObject);
                fan=null;
                samples=null;
            }
            snap=true;
            hovered=false;
            deck=value;
            root.gameObject.SetActive(deck!=null);
            if(deck==null){box.texture=null;return;}
            var cover=menu.DeckCoverCard(deck);
            ShowCoverArt(box,cover,true);
            box.SetBinding(cover?.GetColors()??ManaColorFlags.None);
            title.text=deck.name;
            format.text=LibraryFormatName(FormatOf(deck));
            int commanders=deck.commanders.Where(e=>e!=null).Sum(e=>e.count);
            int mask=commanders>0?DeckCommanderColors.Mask(deck):0;
            foreach(var entry in commanders>0?deck.commanders:deck.cards)
            {
                if(entry==null || entry.count<=0)continue;
                var card=DeckRepository.ResolveCard(entry,menu.cards);
                if(card==null)continue;
                var data=CardSearchMetadata.Get(card);
                mask|=data==null?(int)card.GetColors():commanders>0?data.identity:data.colors;
            }
            string symbols="";
            for(int bit=0;bit<5;bit++)if((mask&(1<<bit))!=0)symbols+="{"+SpiresChoices.Colors[bit]+"}";
            colors.text=CardSymbolText.Format(symbols);
            float icons=symbols.Length/3*24;
            float label=Mathf.Min(230,Mathf.Ceil(format.preferredWidth)+3);
            float gap=icons>0?14:0;
            Place(format.rectTransform,new Vector2(-(icons+gap)/2,baseline),new Vector2(label,32));
            Place(colors.rectTransform,new Vector2((label+gap)/2,baseline),new Vector2(icons+2,34));
        }

    }
}
