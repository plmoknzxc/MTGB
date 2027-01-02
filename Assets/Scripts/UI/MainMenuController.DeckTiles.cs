using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController : IDeckTileActions
{
    bool deferDeckArt;
    readonly List<(Image face, CardDefinition card)> pendingDeckArt = new();
    bool waitingForDeckView;
    Text deckLoadingText, collectionLoadingText;

    // Keep layout active while the grid is being populated, but publish all tiles together.
    static void SetGridReady(RectTransform content, bool ready)
    {
        if (content == null) return;
        var group = content.GetComponent<CanvasGroup>();
        if (group == null)
        {
            if (ready) return;
            group = content.gameObject.AddComponent<CanvasGroup>();
        }
        group.alpha = ready ? 1 : 0;
        group.interactable = group.blocksRaycasts = ready;
    }

    static void SetGridLoading(RectTransform content, ref Text label, bool loading)
    {
        SetGridReady(content, !loading);
        if (loading && label == null && content != null)
        {
            label = AddText(content.parent, "LoadingCards", DeckCompanion.Text("正在加载…", "Loading…", "読み込み中…"),
                18, MenuVisualTheme.Silver, TextAnchor.MiddleCenter);
            Stretch(label.rectTransform, 0, 0, 0, 0);
        }
        if (label != null) label.gameObject.SetActive(loading);
    }

    void SetDeckLoading(bool loading)
    {
        waitingForDeckView = loading;
        SetGridLoading(mainDeckContent, ref deckLoadingText, loading);
        SetGridReady(sideboardContent, !loading);
    }

    // Include partial rows. The library uses the same calculation at scroll position zero.
    static (int first, int end) DeckViewRange(RectTransform content, bool fromTop = false)
    {
        if (content == null || !content.TryGetComponent<GridLayoutGroup>(out var grid)) return (0, 16);
        var viewport = (RectTransform)content.parent;
        int columns = grid.constraint == GridLayoutGroup.Constraint.FixedColumnCount ? grid.constraintCount :
            Mathf.Max(1, Mathf.FloorToInt((content.rect.width - grid.padding.horizontal + grid.spacing.x + .001f)
                / Mathf.Max(1, grid.cellSize.x + grid.spacing.x)));
        float step = Mathf.Max(1, grid.cellSize.y + grid.spacing.y);
        float top = (fromTop ? 0 : content.anchoredPosition.y) - grid.padding.top;
        int first = Mathf.Max(0, Mathf.FloorToInt(top / step));
        int end = Mathf.Max(first + 1, Mathf.CeilToInt((top + viewport.rect.height) / step));
        return (first * columns, end * columns);
    }

    void SetDeckScrollListeners(bool listen)
    {
        foreach (var content in new[] { mainDeckContent, sideboardContent })
        {
            if (content == null) continue;
            var scroll = content.GetComponentInParent<ScrollRect>(true);
            if (scroll == null) continue;
            if (listen) scroll.onValueChanged.AddListener(DeckScrollChanged);
            else scroll.onValueChanged.RemoveListener(DeckScrollChanged);
        }
    }

    static void ResetDeckScroll(RectTransform content)
    {
        if (content == null) return;
        var scroll = content.GetComponentInParent<ScrollRect>(true);
        if (scroll != null) scroll.StopMovement();
        content.anchoredPosition = new Vector2(content.anchoredPosition.x, 0);
    }

    void LoadDeckFace(int i)
    {
        var (face, card) = pendingDeckArt[i];
        pendingDeckArt.RemoveAt(i);
        if (face != null && face.sprite == null) BindTileArt(face, card);
    }

    bool LoadVisibleDeckArt(System.Diagnostics.Stopwatch budget)
    {
        var main = DeckViewRange(mainDeckContent);
        var side = DeckViewRange(sideboardContent);
        for (int i = 0; i < pendingDeckArt.Count; )
        {
            var face = pendingDeckArt[i].face;
            if (face == null) { pendingDeckArt.RemoveAt(i); continue; }
            var tile = face.transform.parent;
            var range = tile.parent == mainDeckContent ? main : side;
            int position = tile.GetSiblingIndex();
            if (position < range.first || position >= range.end) { i++; continue; }
            if (budget != null && budget.ElapsedMilliseconds >= 15) return false;
            LoadDeckFace(i);
        }
        return true;
    }

    void DeckScrollChanged(Vector2 _)
    {
        // ScrollRect moves in LateUpdate. Fill skipped rows before the canvas renders.
        if (!waitingForDeckView && pendingDeckArt.Count > 0 && IsDeckBuilderVisible())
            LoadVisibleDeckArt(null);
    }

    void LoadPendingDeckArt()
    {
        if (pendingDeckArt.Count == 0 || !IsDeckBuilderVisible()) return;
        var timer = System.Diagnostics.Stopwatch.StartNew();
        if (waitingForDeckView)
        {
            if (LoadVisibleDeckArt(timer)) SetDeckLoading(false);
            return;
        }
        if (collectionLoadingText != null && collectionLoadingText.gameObject.activeSelf) return;
        while (pendingDeckArt.Count > 0 && timer.ElapsedMilliseconds < 4) LoadDeckFace(0);
    }

    internal static void BindTileArt(Image face,CardDefinition card)
    {
        Sprite art;
        bool hasArt=CardImageLibrary.TryLoadThumbnail(card,out art);
        face.sprite=hasArt ? art : CardVisualStyle.LoadFrame(card);
        face.color=face.sprite==null ? GetFallbackColor(card) : Color.white;
        var fallback=face.transform.Find("FallbackText") as RectTransform;
        if (fallback!=null) fallback.gameObject.SetActive(!hasArt);
        if (hasArt) return;

        // Keep every label under the same root so a reused tile can hide the
        // whole text face when a scan arrives or a draft hides the card.
        if (fallback==null)
        {
            fallback=new GameObject("FallbackText",typeof(RectTransform)).GetComponent<RectTransform>();
            fallback.SetParent(face.transform,false);
            Stretch(fallback,0,0,0,0);
        }
        Color ink=face.sprite!=null ? new Color(.12f,.10f,.10f) : Color.white;
        void Line(string id, string value, float bottom, float top, int size, Color color, bool rules=false, float left=.09f)
        {
            var label=fallback.Find(id)?.GetComponent<Text>();
            if (label==null)
            {
                label=AddText(fallback,id,"",size,color,rules?TextAnchor.UpperLeft:TextAnchor.MiddleCenter);
                var rect=label.rectTransform;
                rect.anchorMin=new Vector2(left,bottom);
                rect.anchorMax=new Vector2(.91f,top);
                rect.offsetMin=rect.offsetMax=Vector2.zero;
                label.verticalOverflow=VerticalWrapMode.Truncate;
                label.resizeTextForBestFit=true;
                label.resizeTextMinSize=rules?9:6;
                label.resizeTextMaxSize=size;
            }
            label.color=color;
            label.text=value;
        }
        // Reserve the left side of the title bar for the legality badge.
        Line("Printing",card.PrintingKey,.885f,.95f,12,ink,left:.46f);
        Line("Name",GamePreferences.CardName(card)+"\n"+card.manaCost,.56f,.85f,16,Color.white);
        Line("Missing",DeckCompanion.Text("暂无卡图","No image","画像なし"),.45f,.54f,11,new Color(.76f,.81f,.87f));
        Line("Type",GamePreferences.CardType(card),.36f,.43f,12,ink);
        Line("Rules",GamePreferences.CardRules(card),.08f,.345f,11,ink,true);
    }

    readonly Dictionary<(MainMenuCardTileZone,string),Queue<MainMenuCardTile>> reusableDeckTiles=new();
    void BeginDeckTileReuse()
    {
        reusableDeckTiles.Clear();
        foreach(var parent in new[]{mainDeckContent,sideboardContent}){
            if(parent==null)continue;
            foreach(var tile in parent.GetComponentsInChildren<MainMenuCardTile>()){
                var key=(tile.Zone,tile.Card.PrintingKey);
                if(!reusableDeckTiles.TryGetValue(key,out var queue))reusableDeckTiles[key]=queue=new();
                queue.Enqueue(tile);
            }
        }
        if(commandZoneDrop!=null){commandZoneDrop.gameObject.SetActive(false);commandZoneDrop.SetParent(null,false);Destroy(commandZoneDrop.gameObject);commandZoneDrop=null;}
    }
    bool TryReuseDeckTile(CardDefinition card,int count,MainMenuCardTileZone zone)
    {
        if(zone==MainMenuCardTileZone.Collection||!reusableDeckTiles.TryGetValue((zone,card.PrintingKey),out var queue)||queue.Count==0)return false;
        var tile=queue.Dequeue();tile.transform.SetAsLastSibling();
        tile.SetSingleCopyDisplay(singleDeckCards&&zone is MainMenuCardTileZone.MainDeck or MainMenuCardTileZone.Sideboard);tile.SetCount(count);
        var face=tile.transform.Find("CardFace")?.GetComponent<UnityEngine.UI.Image>();
        bool rebind=!ReferenceEquals(tile.Card,card);
        if(face!=null)
        {
            // Editing the visible rows must not synchronously decode all remaining rows.
            if(face.sprite==null && (deferDeckArt || face.color == Color.clear)) pendingDeckArt.Add((face,card));
            else BindTileArt(face,card);
        }
        if(rebind)tile.Configure(this,card,zone);
        bool selected=ReferenceEquals(quantityCard,card)&&quantityZone==zone&&(!singleDeckCards||ReferenceEquals(quantityTile,tile));
        if(selected)tile.SetQuantityControls(true,CountTileCopies(card,zone),zone!=MainMenuCardTileZone.Commander&&DeckRepository.GetAllowedCopiesToAdd(currentDeck,card)>0);
        else if(tile.QuantityControlsVisible)tile.SetQuantityControls(false,0,false);
        if(selected){quantityTile=tile;SetHighlightedTile(tile);}
        AddDeckRole(tile);ApplyLegality(tile);return true;
    }
    void FinishDeckTileReuse()
    {
        foreach(var queue in reusableDeckTiles.Values)while(queue.Count>0){var tile=queue.Dequeue();if(tile==quantityTile)quantityTile=null;tile.gameObject.SetActive(false);tile.transform.SetParent(null,false);Destroy(tile.gameObject);}
        reusableDeckTiles.Clear();
    }
}
