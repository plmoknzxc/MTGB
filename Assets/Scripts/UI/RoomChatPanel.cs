using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

public sealed class RoomChatPanel : MonoBehaviour
{
    private const int HistoryLimit = 50;
    // Keep the portrait that belonged to the sender when the message arrived.
    private readonly Queue<(OnlineChatMessage message, string avatar)> history = new();
    private OnlineMatchService service;
    private Button toggle, send;
    private Text caption, heading, empty;
    private RectTransform roomButton;
    private Text roomCaption;
    private bool HasRoomButton => roomButton != null && roomButton.gameObject.activeInHierarchy;
    private RectTransform panel, content, body;
    private RectTransform journalRoot;
    private GameObject hide, dock;
    private System.Action onDock;
    private Vector2 windowSize = new(490, 460);
    private Vector2 roomSize = new(568, 520);
    private Vector2? roomPosition;
    internal bool Floating => onDock != null;
    internal bool WindowVisible => panel != null && panel.gameObject.activeInHierarchy;
    private bool embedded;
    private string draft;
    internal int Unread => unread;
    internal ScrollRect Log => log;
    private ScrollRect log;
    private InputField entry;
    private int unread;
    private double sendAfter;
    private bool table;

    internal static RoomChatPanel Create(OnlineMatchService service)
    {
        var canvas = ReplayWidgets.Canvas("RoomChat", 24000);
        canvas.transform.SetParent(service.transform, false);
        var chat = canvas.gameObject.AddComponent<RoomChatPanel>();
        chat.service = service;
        chat.Build();
        return chat;
    }

    private static void PlaceLeft(RectTransform rect, float x, float y)
    {
        rect.anchorMin = rect.anchorMax = rect.pivot = new Vector2(0, .5f);
        rect.anchoredPosition = new Vector2(x, y);
    }

    private void Build()
    {
        toggle = ReplayWidgets.Button(transform, DeckCompanion.Text("聊天", "Chat", "チャット"), 0, 0, 106, Open);
        PlaceLeft((RectTransform)toggle.transform, 10, -218);
        MenuVisualTheme.StyleDeckTool(toggle);
        caption = toggle.GetComponentInChildren<Text>();

        panel = ReplayWidgets.Panel(transform, "Conversation", 0, 0, roomSize.x, roomSize.y, MenuVisualTheme.Panel);
        panel.anchorMin = panel.anchorMax = panel.pivot = Vector2.up;
        heading = ReplayWidgets.Label(panel, "", 0, 0, 310, 54, 29);
        MenuVisualTheme.StyleDeckDialogSurface(panel, heading, 72);
        BuildWindowHandles();
        var collapse = ReplayWidgets.Button(panel, DeckCompanion.Text("收起", "Hide", "閉じる"), -76, -36, 106, Close);
        var collapseRect = (RectTransform)collapse.transform;
        collapseRect.anchorMin = collapseRect.anchorMax = Vector2.one;
        MenuVisualTheme.StyleDeckTool(collapse);
        hide = collapse.gameObject;
    }

    private void BuildWindowHandles()
    {
        var title = ReplayWidgets.Panel(panel, "MoveChat", 0, -36, 0, 72, Color.clear);
        title.anchorMin = Vector2.up;
        title.anchorMax = Vector2.one;
        title.gameObject.AddComponent<ChatWindowDrag>().Bind(ChatWindowDrag.Handle.Title, () => this);
        var close = ReplayWidgets.Button(panel, "×", -42, -36, 50, Dock);
        var rect = (RectTransform)close.transform;
        rect.anchorMin = rect.anchorMax = Vector2.one;
        MenuVisualTheme.StyleDeckTool(close);
        dock = close.gameObject;
        dock.SetActive(false);

        // Corners are above the straight edges so the diagonal hit takes priority.
        AddResizeHandle("ResizeLeft", -1, 0);
        AddResizeHandle("ResizeRight", 1, 0);
        AddResizeHandle("ResizeTop", 0, 1);
        AddResizeHandle("ResizeBottom", 0, -1);
        AddResizeHandle("ResizeTopLeft", -1, 1);
        AddResizeHandle("ResizeTopRight", 1, 1);
        AddResizeHandle("ResizeBottomLeft", -1, -1);
        var corner = AddResizeHandle("ResizeChat", 1, -1);
        for (int i = 0; i < 2; i++) {
            var line = MenuVisualTheme.Detail(corner, "Grip" + i, MenuVisualTheme.Silver).rectTransform;
            line.sizeDelta = new Vector2(20 - i * 9, 2);
            line.anchoredPosition = new Vector2(-1 + i * 4, 1 - i * 4);
            line.localRotation = Quaternion.Euler(0, 0, 45);
        }
    }

    private RectTransform AddResizeHandle(string name, int x, int y)
    {
        var hit = ReplayWidgets.Panel(panel, name, 0, 0, 0, 0, Color.clear);
        hit.anchorMin = new Vector2(x > 0 ? 1 : 0, y > 0 ? 1 : 0);
        hit.anchorMax = new Vector2(x < 0 ? 0 : 1, y < 0 ? 0 : 1);
        // Include a little space outside the frame. Keep the inside clear of
        // the scrollbar, title buttons and input field.
        float inside = x == 0 || y == 0 ? 9 : y < 0 ? 28 : 16;
        hit.offsetMin = new Vector2(x < 0 ? -4 : x > 0 ? -inside : 0, y < 0 ? -4 : y > 0 ? -inside : 0);
        hit.offsetMax = new Vector2(x > 0 ? 4 : x < 0 ? inside : 0, y > 0 ? 4 : y < 0 ? inside : 0);
        hit.gameObject.AddComponent<ChatWindowDrag>().Bind(ChatWindowDrag.Handle.Resize, () => this, new Vector2Int(x,y));
        return hit;
    }

    internal void Detach(System.Action restoreTab)
    {
        onDock = restoreTab;
        SetWindowMode(true);
        panel.gameObject.SetActive(true);
        if (!body.gameObject.activeSelf) Open();
        else ScrollToLatest();
    }

    private void Dock()
    {
        var restore = onDock;
        if (restore == null) return;
        Close();
        SetWindowMode(false);
        restore();
    }

    private void SetWindowMode(bool floating)
    {
        hide.SetActive(!floating);
        dock.SetActive(floating);
        if (floating) {
            FitWindow(new Vector2(20, -20), windowSize);
        } else {
            onDock = null;
            LayoutRoomWindow();
        }
        if (body == null) return;
        body.SetParent(floating ? panel : journalRoot, false);
        SetBodyInsets();
    }

    internal Vector2 LocalPoint(Vector2 screen)
    {
        var root = (RectTransform)transform;
        RectTransformUtility.ScreenPointToLocalPointInRectangle(root, screen, null, out var point);
        return point - new Vector2(root.rect.xMin, root.rect.yMax);
    }

    internal Vector2 WindowPoint(Vector2Int direction) => panel.anchoredPosition +
        new Vector2(direction.x > 0 ? panel.rect.width : 0, direction.y < 0 ? -panel.rect.height : 0);

    private static readonly Vector2 MinimumWindow = new(400, 300);

    internal void DragWindow(Vector2 point, Vector2Int direction)
    {
        if (direction == Vector2Int.zero) {
            FitWindow(point, panel.sizeDelta);
            if (!embedded) roomPosition = panel.anchoredPosition;
            return;
        }
        bool latest = content.rect.height <= log.viewport.rect.height || log.verticalNormalizedPosition <= .02f;
        // Clamp only the dragged edges. The opposite edges must remain fixed
        // even when the pointer crosses the minimum size or the screen boundary.
        var available = ((RectTransform)transform).rect.size;
        var min = Vector2.Min(MinimumWindow, available);
        var upperLeft = panel.anchoredPosition;
        var lowerRight = upperLeft + new Vector2(panel.rect.width, -panel.rect.height);
        if (direction.x < 0) upperLeft.x = Mathf.Clamp(point.x, 0, lowerRight.x - min.x);
        if (direction.x > 0) lowerRight.x = Mathf.Clamp(point.x, upperLeft.x + min.x, available.x);
        if (direction.y > 0) upperLeft.y = Mathf.Clamp(point.y, lowerRight.y + min.y, 0);
        if (direction.y < 0) lowerRight.y = Mathf.Clamp(point.y, -available.y, upperLeft.y - min.y);
        var next = new Vector2(lowerRight.x - upperLeft.x, upperLeft.y - lowerRight.y);
        if (next == panel.sizeDelta) return;
        FitWindow(upperLeft, next);
        if (embedded) windowSize = panel.sizeDelta;
        else {
            roomSize = panel.sizeDelta;
            roomPosition = panel.anchoredPosition;
        }
        if (latest) ScrollToLatest();
    }

    private void FitWindow(Vector2 position, Vector2 size)
    {
        var available = ((RectTransform)transform).rect.size;
        if (available.x <= 0 || available.y <= 0) return;
        size = Vector2.Min(available, Vector2.Max(size, MinimumWindow));
        var clamped = new Vector2(Mathf.Clamp(position.x, 0, available.x - size.x),
            Mathf.Clamp(position.y, size.y - available.y, 0));
        if (panel.anchoredPosition != clamped) panel.anchoredPosition = clamped;
        if (panel.sizeDelta != size) panel.sizeDelta = size;
    }

    private void OnRectTransformDimensionsChange()
    {
        if (Floating) FitWindow(panel.anchoredPosition, windowSize);
        else if (!embedded && WindowVisible) LayoutRoomWindow();
    }

    private void SetBodyInsets()
    {
        bool inJournal = embedded && !Floating;
        body.offsetMin = inJournal ? new Vector2(14, 16) : new Vector2(21, 32);
        body.offsetMax = inJournal ? new Vector2(-14, -102) : new Vector2(-21, -86);
    }

    internal void BindRoomButton(Button button)
    {
        if (roomButton == button.transform) return;
        roomButton = (RectTransform)button.transform;
        roomCaption = button.GetComponentInChildren<Text>(true);
        UpdateCaption();
    }

    internal void ToggleRoomChat()
    {
        if (embedded) return;
        if (panel.gameObject.activeSelf) Close(); else Open();
    }

    // The room owns its footer. Draft and sideboarding pages have no such
    // footer and still need the standalone launcher on the persistent canvas.
    private void LateUpdate()
    {
        if (embedded) return;
        bool inRoom = HasRoomButton;
        bool open = panel.gameObject.activeSelf;
        bool showToggle = !inRoom && !open;
        if (toggle.gameObject.activeSelf != showToggle) toggle.gameObject.SetActive(showToggle);
        if (open && !roomPosition.HasValue) LayoutRoomWindow();
    }

    private void LayoutRoomWindow()
    {
        if (roomPosition.HasValue) {
            FitWindow(roomPosition.Value, roomSize);
            return;
        }

        // Follow the footer until the player moves or resizes the window.
        var root = (RectTransform)transform;
        var pos = new Vector2(14, (roomSize.y - root.rect.height) * .5f - 20);
        if (HasRoomButton) {
            var local = root.InverseTransformPoint(roomButton.TransformPoint(roomButton.rect.max));
            pos = new Vector2(local.x - root.rect.xMin - roomSize.x, local.y - root.rect.yMax + roomSize.y + 16);
        }
        FitWindow(pos, roomSize);
    }

    // The service and its message history persist across scene loads. Only the
    // controls belong to the current page, never a second overlay in battle.
    private void BuildBody(RectTransform parent)
    {
        body = ReplayWidgets.Rect(parent, "ChatPage", 0, 0, 0, 0);
        body.anchorMin = Vector2.zero;
        body.anchorMax = Vector2.one;
        SetBodyInsets();
        log = ReplayWidgets.VerticalScroll(body, "Messages", 0, 0, 0, 0, out content);
        var viewport = (RectTransform)log.transform;
        viewport.anchorMin = Vector2.zero;
        viewport.anchorMax = Vector2.one;
        viewport.offsetMin = new Vector2(0, embedded ? 64 : 76);
        viewport.offsetMax = Vector2.zero;
        if (embedded) log.viewport.GetComponent<Image>().color = Color.clear;
        content.sizeDelta = Vector2.zero;
        var layout = content.gameObject.AddComponent<VerticalLayoutGroup>();
        layout.padding = embedded ? new RectOffset(3, 6, 10, 10) : new RectOffset(10, 20, 18, 18);
        layout.spacing = 32;
        layout.childControlWidth = layout.childControlHeight = true;
        layout.childForceExpandWidth = true;
        layout.childForceExpandHeight = false;
        content.gameObject.AddComponent<ContentSizeFitter>().verticalFit = ContentSizeFitter.FitMode.PreferredSize;
        empty = ReplayWidgets.Label(log.viewport, DeckCompanion.Text("还没有消息", "No messages yet", "メッセージはありません"),
            0, 0, 360, 52, 22, TextAnchor.MiddleCenter);
        empty.color = MenuVisualTheme.Muted;
        float sendWidth = embedded ? 90 : 106;
        float inputWidth = body.rect.width - sendWidth - 14;
        entry = ReplayWidgets.Input(body, draft ?? "", -(sendWidth + 14) / 2, 26, inputWidth);
        var field = (RectTransform)entry.transform;
        field.anchorMin = Vector2.zero;
        field.anchorMax = Vector2.right;
        field.sizeDelta = new Vector2(-sendWidth - 14, 52);
        MenuVisualTheme.StyleArchiveControl(entry, recessed: true);
        entry.characterLimit = OnlineChatMessage.MaxLength;
        entry.lineType = InputField.LineType.SingleLine;
        var hint = ReplayWidgets.Label(entry.transform, DeckCompanion.Text("输入消息，回车发送", "Message · Enter to send", "入力して Enter で送信"),
            0, 0, inputWidth - 28, 46, 20);
        hint.color = MenuVisualTheme.Muted;
        foreach (var text in new[] { entry.textComponent, hint }) {
            text.rectTransform.anchorMin = Vector2.zero;
            text.rectTransform.anchorMax = Vector2.one;
            text.rectTransform.sizeDelta = new Vector2(text == hint ? -28 : -24, -6);
        }
        entry.placeholder = hint;
        send = ReplayWidgets.Button(body, DeckCompanion.Text("发送", "Send", "送信"), -sendWidth / 2, 26, sendWidth, Submit, true);
        ((RectTransform)send.transform).anchorMin = ((RectTransform)send.transform).anchorMax = Vector2.right;
        MenuVisualTheme.StyleDeckTool(send, true);
        entry.onValueChanged.AddListener(_ => UpdateSend());
        entry.onSubmit.AddListener(_ => { if (!entry.wasCanceled) Submit(); });
    }

    internal void BindJournal(RectTransform journal)
    {
        if (entry != null) {
            entry.DeactivateInputField();
            draft = entry.text;
        }
        if (body != null) {
            body.gameObject.SetActive(false);
            Destroy(body.gameObject);
        }
        body = null;
        if (Floating) SetWindowMode(false);
        journalRoot = journal;
        embedded = journal != null;
        panel.gameObject.SetActive(false);
        toggle.gameObject.SetActive(!embedded && !HasRoomButton);
        if (embedded) {
            BuildBody(journal);
            body.gameObject.SetActive(false);
        }
        UpdateCaption();
    }

    internal void ShowJournal(bool visible)
    {
        if (!embedded || Floating || body == null || body.gameObject.activeSelf == visible) return;
        if (visible) Open(); else Close();
    }

    private void OnDisable()
    {
        if (embedded && body != null) Destroy(body.gameObject);
    }

    internal void ResetChannel(bool isTable)
    {
        if (Floating) Dock();
        table = isTable;
        heading.text = table ? DeckCompanion.Text("同桌聊天", "Table chat", "卓内チャット") : DeckCompanion.Text("房间聊天", "Room chat", "ルームチャット");
        history.Clear();
        unread = 0;
        draft = "";
        if (entry != null) {
            entry.DeactivateInputField();
            entry.text = "";
        }
        Close();
    }

    private void UpdateCaption()
    {
        string label = table ? DeckCompanion.Text("同桌", "Table", "卓内") : DeckCompanion.Text("聊天", "Chat", "チャット");
        string suffix = unread == 0 ? "" : " " + (unread > 99 ? "99+" : unread.ToString());
        caption.text = label + suffix;
        caption.color = unread > 0 ? MenuVisualTheme.MainAccent : MenuVisualTheme.Paper;
        if (roomCaption != null) {
            roomCaption.text = panel.gameObject.activeSelf && !embedded
                ? DeckCompanion.Text("收起聊天", "Hide chat", "チャットを閉じる") : heading.text + suffix;
            roomCaption.color = unread > 0 ? MenuVisualTheme.MainAccent : MenuVisualTheme.ArchivePaper;
        }
    }

    private void Close()
    {
        if (body != null) {
            body.gameObject.SetActive(false);
            while (content.childCount > 0) RemoveFirstRow();
        }
        panel.gameObject.SetActive(false);
        toggle.gameObject.SetActive(!embedded && !HasRoomButton);
        UpdateCaption();
    }

    private void Open()
    {
        unread = 0;
        toggle.gameObject.SetActive(false);
        if (!embedded) {
            LayoutRoomWindow();
            panel.gameObject.SetActive(true);
        }
        UpdateCaption();
        if (body == null) BuildBody(panel);
        body.gameObject.SetActive(true);
        empty.gameObject.SetActive(history.Count == 0);
        foreach (var item in history) Append(item.message, item.avatar);
        ScrollToLatest();
        UpdateSend();
    }

    private void UpdateSend()
    {
        if (send == null || entry == null) return;
        send.interactable = Time.realtimeSinceStartupAsDouble >= sendAfter &&
            OnlineChatMessage.Clean(entry.text) != null && service.HasJoinedLobby;
    }

    private void Submit()
    {
        if (!send.interactable || !service.SendRoomChat(entry.text)) return;
        sendAfter = Time.realtimeSinceStartupAsDouble + 1;
        entry.text = "";
        StartCoroutine(EnableAfterCooldown());
    }

    private System.Collections.IEnumerator EnableAfterCooldown()
    {
        yield return new WaitForSecondsRealtime(1);
        UpdateSend();
    }

    internal void Receive(OnlineChatMessage message)
    {
        bool trim = history.Count == HistoryLimit;
        if (trim) history.Dequeue();
        var player = service.LobbyState?.players?.Find(p => p.seat == message.seat && p.displayName == message.sender);
        string avatar = player?.avatarId;
        history.Enqueue((message, avatar));
        if (body == null || !body.gameObject.activeInHierarchy)
        {
            unread++;
            UpdateCaption();
            return;
        }
        bool atEnd = content.rect.height <= log.viewport.rect.height || log.verticalNormalizedPosition <= .02f;
        empty.gameObject.SetActive(false);
        if (trim) RemoveFirstRow();
        Append(message, avatar);
        if (atEnd) ScrollToLatest();
    }

    private void RemoveFirstRow()
    {
        var row = content.GetChild(0);
        row.gameObject.SetActive(false);
        row.SetParent(null, false);
        Destroy(row.gameObject);
    }

    private void ScrollToLatest()
    {
        LayoutRebuilder.ForceRebuildLayoutImmediate(content);
        log.StopMovement();
        log.verticalNormalizedPosition = 0;
    }

    private void Append(OnlineChatMessage item, string avatar)
    {
        // Put the rule on the preceding row, halfway through the gap. Neither
        // trimming the oldest message nor wrapping a long line leaves a stray rule.
        if (content.childCount > 0)
        {
            var previous = content.GetChild(content.childCount - 1);
            var tint = MenuVisualTheme.Silver;
            tint.a = .24f;
            var rule = MenuVisualTheme.Detail(previous, "Divider", tint).rectTransform;
            rule.gameObject.AddComponent<LayoutElement>().ignoreLayout = true;
            rule.anchorMin = Vector2.zero;
            rule.anchorMax = Vector2.right;
            rule.offsetMin = new Vector2(4, -17);
            rule.offsetMax = new Vector2(0, -15);
        }

        var row = ReplayWidgets.Rect(content, "Message", 0, 0, 476, 66);
        var group = row.gameObject.AddComponent<VerticalLayoutGroup>();
        group.padding.left = 66;
        group.spacing = 3;
        group.childControlWidth = group.childControlHeight = true;
        group.childForceExpandHeight = false;
        var icon = ReplayWidgets.Rect(row, "Portrait", 29, -33, 60, 60);
        icon.anchorMin = icon.anchorMax = Vector2.up;
        icon.gameObject.AddComponent<LayoutElement>().ignoreLayout = true;
        var portrait = icon.gameObject.AddComponent<PlayerAvatarGraphic>();
        portrait.raycastTarget = false;
        portrait.SetAvatar(avatar);

        string name = item.spectator ? DeckCompanion.Text("观战", "Observer", "観戦") + "  " + item.sender : item.sender;
        var author = ReplayWidgets.Label(row, name, 0, 0, 410, 28, 20);
        author.GetComponent<PreferenceText>().Literal = true;
        int seats = service.LobbyState?.config?.PlayerCapacity ?? 2;
        author.color = item.spectator ? MenuVisualTheme.SideAccent :
            BattlefieldController.PlayerNameColor(item.seat, service.LocalSeat, seats, service.IsSpectator);
        var line = ReplayWidgets.Label(row, item.body, 0, 0, 410, 32, 23);
        line.GetComponent<PreferenceText>().Literal = true;
        line.horizontalOverflow = HorizontalWrapMode.Wrap;
        line.verticalOverflow = VerticalWrapMode.Overflow;
        line.supportRichText = false;
    }
}
