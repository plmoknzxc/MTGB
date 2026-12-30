using UnityEngine;
using UnityEngine.UI;

public sealed partial class OnlineLobbyPanel
{
    private SealedPool editingPool, revealedPool;
    private Button sealedEditorButton, sealedSideboardButton;

    private void SyncSealedDeck(OnlineMatchService service)
    {
        var pool = service?.LocalSealedPool;
        if (pool == editingPool) {
            if (pool == null && LimitedDraft.IsDraft(service?.LobbyState?.config?.formatId)) selectedDeck = null;
            return;
        }
        editingPool = pool;
        selectedDeck = pool == null ? null : service.LocalRegisteredDeck;
        if (pool != null && !pool.Accepts(selectedDeck, out _)) selectedDeck = null;
        deckRejection = null;
        if (pool == null) BindDeckChoices(true);
    }

    private void OpenSealedBuilder()
    {
        var pool = editingPool;
        if (pool == null) {
            var service=OnlineMatchService.Instance;
            if(service?.LocalDraftHand != null)
                DraftPicker.ShowLan(service,() => {SyncSealedDeck(service);OpenSealedBuilder();},
                    () => this != null && isActiveAndEnabled && service.HasJoinedLobby && !service.IsInMatch);
            return;
        }
        bool Current() => this != null && isActiveAndEnabled && !ready && editingPool == pool
            && OnlineMatchService.Instance?.LocalSealedPool == pool && OnlineMatchService.Instance?.IsInMatch != true;
        void Edit() {
            try {
                SealedDeckBuilder.Show(pool, selectedDeck, "使用这副牌组", deck => {
                    if (!Current()) return;
                    selectedDeck = deck;
                    OnlineMatchService.Instance.SubmitDeck(deck);
                    sideboardGridSignature = null;
                    deckRejection = null;
                    Refresh();
                }, Current);
                revealedPool = pool;
            } catch (System.Exception ex) { deckRejection = ex.Message; Refresh(); }
        }
        try {
            if (LimitedDraft.IsDraft(pool.format) || revealedPool == pool || selectedDeck != null || OnlineMatchService.Instance?.LobbyState?.series?.betweenGames == true) Edit();
            else SealedPackOpening.Show(pool, Edit, Current);
        } catch (System.Exception ex) { deckRejection = ex.Message; Refresh(); }
    }

    private void RefreshSealedSideboard(bool betweenGames)
    {
        bool visible = betweenGames && editingPool != null;
        if (visible && sealedSideboardButton == null) {
            sealedSideboardButton = AddButton(sideboardPageGroup.transform, "SealedSideboard", "调整牌组与基本地",
                new Vector2(-78, -363), new Vector2(240, 54), browserFont, FieldColor);
            MenuVisualTheme.StyleDeckTool(sealedSideboardButton);
            sealedSideboardButton.onClick.AddListener(OpenSealedBuilder);
        }
        if (sealedSideboardButton == null) return;
        sealedSideboardButton.gameObject.SetActive(visible);
        sealedSideboardButton.interactable = !SideboardEditingLocked;
        Place(sideboardDeckText.rectTransform, new Vector2(visible ? -505 : -396, -362), new Vector2(visible ? 475 : 694, 50));
    }

    private void SetSealedEditorVisible(bool visible)
    {
        if (visible && sealedEditorButton == null) {
            sealedEditorButton = AddButton(deckDropdown.transform.parent, "BuildSealedDeck", "打开现开牌池",
                Vector2.zero, new Vector2(RoomDeckWidth, 62), browserFont, FieldColor);
            MenuVisualTheme.StyleDeckTool(sealedEditorButton);
            sealedEditorButton.onClick.AddListener(OpenSealedBuilder);
        }
        if (sealedEditorButton == null) return;
        sealedEditorButton.gameObject.SetActive(visible);
        if (!visible) return;
        PlaceFromTop(sealedEditorButton.GetComponent<RectTransform>(), 0, RoomInset + 228, RoomDeckWidth, 62);
        var service=OnlineMatchService.Instance;
        bool drafting=LimitedDraft.IsDraft(service?.LobbyState?.config?.formatId);
        sealedEditorButton.interactable = (editingPool != null || service?.LocalDraftHand != null) && !ready && !submittingRoomDeck;
        SetButtonLabel(sealedEditorButton, selectedDeck == null ? drafting ? (editingPool!=null ? "用所抓牌张组牌" : service.LocalDraftHand!=null ? "进入轮抓" : "等待玩家或 AI 入座") : "打开六包 · 构组主牌" :
            editingPool?.format==LimitedDraft.Commander ? $"调整牌组　共 {DeckRepository.GetTotalCount(selectedDeck, false)+selectedDeck.commanders.Count} 张（含主将）" :
            $"调整牌组　主牌 {DeckRepository.GetTotalCount(selectedDeck, false)} / 备牌 {DeckRepository.GetTotalCount(selectedDeck, true)}");
    }
}

