using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

public enum MainMenuCardTileZone
{
    Collection,
    MainDeck,
    Sideboard,
    Commander
}

public interface IDeckTileActions
{
    void BeginCardHover(MainMenuCardTile tile);
    void EndCardHover(MainMenuCardTile tile);
    void OnCardTileSelected(MainMenuCardTile tile);
    void ChangeCardQuantity(MainMenuCardTile tile, int delta);
    void BeginCardDrag(MainMenuCardTile tile, PointerEventData eventData);
    void UpdateCardDrag(PointerEventData eventData);
    void EndCardDrag(MainMenuCardTile tile, PointerEventData eventData);
}

public sealed class MainMenuCardTile : MonoBehaviour, IPointerEnterHandler, IPointerExitHandler, IPointerDownHandler, IPointerClickHandler, IBeginDragHandler, IDragHandler, IEndDragHandler
{
    private IDeckTileActions controller;
    private CardDefinition card;
    private MainMenuCardTileZone zone;
    private Outline outline;
    private bool suppressNextClick;
    private GameObject quantityControls;
    private Text quantityText;
    private Button decreaseButton;
    private Button increaseButton;
    private GameObject countBadge;
    private Text countBadgeText;
    private bool singleCopyDisplay;
    private int tileCount;
    public void SetSingleCopyDisplay(bool single){singleCopyDisplay=single;}

    public CardDefinition Card => card;
    public int CopyOrderIndex { get; set; } = -1;
    public MainMenuCardTileZone Zone => zone;
    public bool QuantityControlsVisible => quantityControls != null && quantityControls.activeSelf;

    internal void ConfigureCountBadge(GameObject badge)
    {
        countBadge = badge;
        countBadgeText = badge == null ? null : badge.GetComponentInChildren<Text>(true);
    }

    public void ConfigureQuantityControls(GameObject controls, Text count, Button decrease, Button increase, GameObject badge)
    {
        quantityControls = controls;
        quantityText = count;
        decreaseButton = decrease;
        increaseButton = increase;
        ConfigureCountBadge(badge);
        SetQuantityControls(false, 0, false);
    }

    public void SetCount(int count)
    {
        tileCount = count;
        if (countBadgeText != null) countBadgeText.text = "×" + (singleCopyDisplay ? 1 : count);
        RefreshCountBadge();
    }

    private void RefreshCountBadge()
    {
        if (countBadge != null)
            countBadge.SetActive(tileCount > 1 && !singleCopyDisplay && !QuantityControlsVisible);
    }

    public void SetQuantityControls(bool visible, int count, bool canIncrease)
    {
        if (visible && quantityControls == null && controller is MainMenuController)
            MainMenuController.CreateQuantityControls(this, countBadge, controller);
        if (quantityControls == null) return;
        quantityText.text = singleCopyDisplay ? "1" : "×" + count;
        decreaseButton.interactable = count > 0;
        increaseButton.interactable = canIncrease;
        quantityControls.SetActive(visible);
        RefreshCountBadge();
    }

    public void Configure(IDeckTileActions owner, CardDefinition cardDefinition, MainMenuCardTileZone tileZone)
    {
        controller = owner;
        card = cardDefinition;
        zone = tileZone;
        outline = GetComponent<Outline>();
        SetHighlighted(false);
    }

    public void SetHighlighted(bool highlighted)
    {
        if (outline == null) outline = GetComponent<Outline>();
        if (outline == null) return;

        outline.enabled = highlighted;
        Color accent=zone==MainMenuCardTileZone.MainDeck ? MenuVisualTheme.MainAccent
            : zone==MainMenuCardTileZone.Collection ? MenuVisualTheme.LibraryAccent : MenuVisualTheme.SideAccent;
        outline.effectColor = accent;
        outline.effectDistance = Vector2.one;
    }

    public void OnPointerEnter(PointerEventData eventData)
    {
        controller?.BeginCardHover(this);
    }

    public void OnPointerExit(PointerEventData eventData)
    {
        controller?.EndCardHover(this);
    }

    public void OnPointerDown(PointerEventData eventData)
    {
        // Suppress only a click emitted by the drag gesture itself. A completed
        // drag usually emits no click, so the next press starts a fresh gesture.
        if (eventData.button == PointerEventData.InputButton.Left) suppressNextClick = false;
    }

    public void OnPointerClick(PointerEventData eventData)
    {
        if (suppressNextClick)
        {
            suppressNextClick = false;
            return;
        }

        if (eventData.button == PointerEventData.InputButton.Left)
        {
            controller?.OnCardTileSelected(this);
            return;
        }

        // Right-click no longer changes deck quantities.
    }

    public void OnBeginDrag(PointerEventData eventData)
    {
        if (eventData.button != PointerEventData.InputButton.Left) return;
        suppressNextClick = true;
        controller?.BeginCardDrag(this, eventData);
    }

    public void OnDrag(PointerEventData eventData)
    {
        controller?.UpdateCardDrag(eventData);
    }

    public void OnEndDrag(PointerEventData eventData)
    {
        controller?.EndCardDrag(this, eventData);
    }

    private void OnDisable()
    {
        suppressNextClick = false;
        controller?.EndCardHover(this);
    }
}
