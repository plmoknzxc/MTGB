using System;
using UnityEngine;
using UnityEngine.EventSystems;

// Keep the original pointer target alive while the tab moves out of the journal.
public sealed class ChatWindowDrag : MonoBehaviour, IPointerDownHandler, IBeginDragHandler, IDragHandler, IEndDragHandler,
    IPointerEnterHandler, IPointerExitHandler, IInitializePotentialDragHandler
{
    internal enum Handle { Tab, Title, Resize }
    private Handle handle;
    private Vector2Int direction;
    private bool over;
    private Func<RoomChatPanel> resolve;
    private RoomChatPanel window;
    private double pressedAt;
    private int pointer;
    private Vector2 offset;

    internal void Bind(Handle kind, Func<RoomChatPanel> getWindow, Vector2Int resizeDirection = default)
    {
        handle = kind;
        resolve = getWindow;
        direction = resizeDirection;
    }

    private void RefreshCursor()
    {
        if (handle != Handle.Resize) return;
        int axis = direction.y == 0 ? 0 : direction.x == 0 ? 1 : direction.x == direction.y ? 3 : 2;
        ResizeCursor.Update(this, axis, over, window != null);
    }

    public void OnPointerEnter(PointerEventData e) { over = true; RefreshCursor(); }
    public void OnPointerExit(PointerEventData e) { over = false; RefreshCursor(); }
    public void OnInitializePotentialDrag(PointerEventData e)
    {
        if (handle == Handle.Resize) e.useDragThreshold = false;
    }

    public void OnPointerDown(PointerEventData e)
    {
        if (window != null || e.button != PointerEventData.InputButton.Left) return;
        pointer = e.pointerId;
        pressedAt = Time.unscaledTimeAsDouble;
    }

    public void OnBeginDrag(PointerEventData e)
    {
        if (pointer != e.pointerId || e.button != PointerEventData.InputButton.Left) return;
        e.eligibleForClick = false;
        if (handle == Handle.Tab && Time.unscaledTimeAsDouble - pressedAt < .32) return;
        var chat = resolve();
        if (chat == null || !chat.WindowVisible) return;
        window = chat;
        offset = handle == Handle.Tab ? new Vector2(-112, 36) :
            window.WindowPoint(direction) - window.LocalPoint(e.pressPosition);
        RefreshCursor();
    }

    public void OnDrag(PointerEventData e)
    {
        if (pointer != e.pointerId || window == null || !window.WindowVisible) return;
        window.DragWindow(window.LocalPoint(e.position) + offset, direction);
    }

    public void OnEndDrag(PointerEventData e)
    {
        if (pointer != e.pointerId) return;
        window = null;
        RefreshCursor();
    }

    private void OnDisable()
    {
        window = null;
        over = false;
        RefreshCursor();
    }
}
