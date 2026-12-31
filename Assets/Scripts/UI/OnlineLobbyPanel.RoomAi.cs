using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class OnlineLobbyPanel
{
    private readonly Image[] seatSelectionMarks = new Image[5];
    private RectTransform seatInspector;
    private Dropdown aiDeckPicker;
    private Button applyAiButton, removeAiButton;
    private Text publicSeatState;
    private int selectedRoomSeat, lastLocalSeat, draftSeat;
    private string inspectedRoomId, draftDeckName, draftFingerprint;
    private RectTransform roomOptions;
    private Text openingLabel, aiHelp;
    private Dropdown openingPicker;
    private int requestedAiSeat;
    private DeckDefinition requestedAiDeck;
    private readonly DeckDefinition[] aiDrafts = new DeckDefinition[6];
    private bool cancelInspectedAi;
    private DeckDefinition previewCheckDeck;
    private string previewCheckFormat;
    private Coroutine previewCheck;
    private System.Threading.Tasks.Task<DeckCommanderInspector.Result> previewInspection;

    // A LAN host performs the authoritative check on this machine. Give the selected
    // deck a head start; submission still awaits the inspector's exact keyed result.
    private void PreviewCommanderCheck(OnlineMatchService service, DeckDefinition deck)
    {
        var config = service?.LobbyState?.config;
        string format = config?.formatId;
        if (service?.IsHost != true || config == null || config.skipDeckCheck || !DeckCommander.IsFormat(format)
            || deck?.commanders == null || deck.commanders.Count == 0) deck = null;
        if (previewCheckDeck == deck && previewCheckFormat == format) return;
        previewCheckDeck = deck;
        previewCheckFormat = format;
        if (previewCheck != null) StopCoroutine(previewCheck);
        previewCheck = deck == null ? null : StartCoroutine(CheckAfterSelectionSettles(deck, format));
    }

    private System.Collections.IEnumerator CheckAfterSelectionSettles(DeckDefinition deck, string format)
    {
        yield return new WaitForSecondsRealtime(.4f);
        while (previewInspection != null && !previewInspection.IsCompleted) yield return null;
        previewCheck = null;
        var snapshot = CloneDeck(deck);
        snapshot.format = format;
        // This is an optional preview. The submit path reports any unavailable runtime.
        try { previewInspection = DeckCommanderInspector.Inspect(snapshot); }
        catch (System.IO.IOException) { }
        catch (System.IO.InvalidDataException) { }
        catch (System.UnauthorizedAccessException) { }
    }

    private void CreateRoomAiControls(Transform parent, Font font)
    {
        seatInspector = ReplayWidgets.Rect(parent, "SeatInspector", 0, 0, RoomDeckWidth, 178);
        PlaceFromTop(seatInspector, 0, RoomInset + 228, RoomDeckWidth, 178);
        aiDeckPicker = AddDropdown(seatInspector, "AiDeck", Vector2.zero, new Vector2(RoomDeckWidth, 62), font, new List<string>());
        PlaceFromTop((RectTransform)aiDeckPicker.transform, 0, 0, RoomDeckWidth, 62);
        aiDeckPicker.onValueChanged.AddListener(index => {
            if (suppressDeckSelection || selectedRoomSeat < 1 || selectedRoomSeat >= aiDrafts.Length) return;
            aiDrafts[selectedRoomSeat] = index > 0 && index <= availableDecks.Count ? availableDecks[index - 1] : null;
            if (requestedAiSeat == selectedRoomSeat) aiRejection = null;
            Refresh();
        });
        applyAiButton = AddButton(seatInspector, "ApplyAi", "添加 AI", Vector2.zero, new Vector2(190, 50), font, AccentColor);
        removeAiButton = AddButton(seatInspector, "RemoveAi", "移除 AI", Vector2.zero, new Vector2(160, 50), font, FieldColor);
        PlaceFromTop((RectTransform)applyAiButton.transform, (190 - RoomDeckWidth) * .5f, 82, 190, 50);
        PlaceFromTop((RectTransform)removeAiButton.transform, (160 - RoomDeckWidth) * .5f + 206, 82, 160, 50);
        applyAiButton.onClick.AddListener(() => ConfigureInspectedAi(false));
        removeAiButton.onClick.AddListener(() => ConfigureInspectedAi(true));
        publicSeatState = AddText(seatInspector, "PublicSeatState", "", Vector2.zero, new Vector2(RoomDeckWidth, 62), 22, font, TextAnchor.MiddleLeft, TextColor);
        PlaceFromTop(publicSeatState.rectTransform, 0, 0, RoomDeckWidth, 62);
        aiHelp = AddText(seatInspector, "AiStatus", "", Vector2.zero, new Vector2(RoomDeckWidth, 28),
            18, font, TextAnchor.UpperLeft, MenuVisualTheme.Stone);
        aiHelp.supportRichText = false;
        aiHelp.raycastTarget = false;
        var binding = aiHelp.GetComponent<PreferenceText>();
        binding.Literal = true;
        binding.KeepVerticalBounds = true;
        aiHelp.gameObject.SetActive(false);
        seatInspector.gameObject.SetActive(false);

        roomOptions = ReplayWidgets.Rect(parent,"RoomOpeningOptions",0,0,1400,60);
        openingLabel = AddText(roomOptions,"OpeningLabel","",Vector2.zero,new Vector2(160,40),19,font,TextAnchor.MiddleLeft,TextColor);
        openingPicker = AddDropdown(roomOptions,"OpeningSeat",Vector2.zero,new Vector2(360,46),font,new List<string>());
        openingPicker.onValueChanged.AddListener(index =>
        {
            var service = OnlineMatchService.Instance;
            bool giant = service?.LobbyState?.config?.twoHeadedGiant == true;
            service?.SetOpeningSeat(giant && index == 2 ? 3 : index);
        });
    }

    private void ReloadAiDeckChoices()
    {
        for (int seat = 1; seat < aiDrafts.Length; ++seat)
            if (aiDrafts[seat] != null && !availableDecks.Contains(aiDrafts[seat]))
                aiDrafts[seat] = availableDecks.Find(deck => SameDeckName(deck, aiDrafts[seat]));
        var names = new List<string>{"选择牌组"};
        names.AddRange(availableDecks.Select(deck => deck.name));
        aiDeckPicker.ClearOptions();
        aiDeckPicker.AddOptions(names);
        draftSeat = 0;
    }

    private void BindRoomSeatSelection()
    {
        for (int index = 0; index < seatNames.Length; index++)
        {
            int seat = index + 1;
            var tile = seatNames[index].transform.parent.GetComponent<Image>();
            var button = tile.gameObject.AddComponent<Button>();
            tile.raycastTarget = true;
            button.targetGraphic = tile;
            button.onClick.AddListener(() =>
            {
                selectedRoomSeat = seat;
                Refresh();
            });
            var mark = MenuVisualTheme.Detail(tile.transform, "SelectedSeat", MenuVisualTheme.MainAccent);
            mark.raycastTarget = false;
            var rect = mark.rectTransform;
            rect.anchorMin = Vector2.zero;
            rect.anchorMax = Vector2.up;
            rect.pivot = new Vector2(0, .5f);
            rect.sizeDelta = new Vector2(5, -4);
            rect.anchoredPosition = new Vector2(2, 0);
            seatSelectionMarks[index] = mark;
        }
    }

    private void ConfigureInspectedAi(bool remove)
    {
        var service = OnlineMatchService.Instance;
        var action = remove ? removeAiButton : applyAiButton;
        if (service == null || !action.isActiveAndEnabled || !action.interactable) return;
        int index = aiDeckPicker.value - 1;
        if (SealedPool.Supports(service.LobbyState.config.formatId)) {
            service.ConfigureRoomAi(null, remove, selectedRoomSeat); return;
        }
        if (!remove && (index < 0 || index >= availableDecks.Count)) return;
        requestedAiSeat = selectedRoomSeat;
        requestedAiDeck = remove ? null : availableDecks[index];
        if (remove) { aiDrafts[selectedRoomSeat] = null; draftSeat = 0; }
        aiRejection = null;
        bool cancelCheck = remove && cancelInspectedAi;
        service.ConfigureRoomAi(remove ? null : availableDecks[index], remove && !cancelCheck, selectedRoomSeat, cancelCheck);
        Refresh();
    }

    private void RefreshSeatInspector(OnlineMatchService service, bool playerView, Text heading)
    {
        var lobby = service?.LobbyState;
        int localSeat = playerView ? service.LocalSeat : 0;
        if (localSeat != lastLocalSeat || inspectedRoomId != lobby?.roomId || !playerView ||
            selectedRoomSeat < 1 || selectedRoomSeat > lobby.config.PlayerCapacity)
        {
            System.Array.Clear(aiDrafts, 0, aiDrafts.Length);
            requestedAiDeck = null;
            requestedAiSeat = 0;
            aiRejection = null;
            selectedRoomSeat = localSeat;
            inspectedRoomId = lobby?.roomId;
            lastLocalSeat = localSeat;
            draftSeat = 0;
        }
        bool own = playerView && localSeat == selectedRoomSeat;
        seatInspector.gameObject.SetActive(playerView && !own);
        bool sealedRoom = SealedPool.Supports(lobby?.config?.formatId);
        deckDropdown.gameObject.SetActive(own && !sealedRoom);
        SetSealedEditorVisible(own && sealedRoom);
        deckNotice.gameObject.SetActive(own && (submittingRoomDeck || ready || selectedDeck == null || !string.IsNullOrEmpty(deckRejection)));
        readyButton.gameObject.SetActive(own);
        if (!playerView) { PreviewCommanderCheck(service,null); return; }

        var player = lobby.players.Find(p => p.seat == selectedRoomSeat);
        bool host = lobby.hostSeat == localSeat;
        bool editable = (!LimitedDraft.IsDraft(lobby.config.formatId) || lobby.canAddDraftAi) && host && !own && !service.IsInMatch && service.EndReview == null &&
            lobby.series?.betweenGames != true && lobby.playDrawChooserSeat == 0 && (player == null || player.isAi);
        string title = own ? DeckCompanion.Text("我的出战牌组","My deck","自分のデッキ") :
            editable ? DeckCompanion.Text("AI 出战牌组","AI deck","AI のデッキ") :
            player == null ? GamePreferences.T("空位") : player.displayName;
        heading.supportRichText = false;
        heading.text = selectedRoomSeat.ToString("00") + "  ·  " + title;
        if (own) { PreviewCommanderCheck(service, selectedDeck); return; }

        bool pendingHere = requestedAiSeat == selectedRoomSeat && service.RoomAiChangePending;
        bool rejectedHere = requestedAiSeat == selectedRoomSeat && !string.IsNullOrEmpty(aiRejection)
            && (requestedAiDeck == null || availableDecks.Contains(requestedAiDeck));
        aiHelp.gameObject.SetActive(editable && (pendingHere || rejectedHere));
        if (aiHelp.gameObject.activeSelf)
        {
            aiHelp.text = rejectedHere ? LocalizeDeckRejection(aiRejection)
                : DeckCompanion.Text("正在检查 AI 卡组…","Checking AI deck…","AIデッキ確認中…");
            aiHelp.color = rejectedHere ? MenuVisualTheme.Warning : MenuVisualTheme.Stone;
            PlaceFromTop(aiHelp.rectTransform, 0, 144, RoomDeckWidth, Mathf.Ceil(aiHelp.preferredHeight) + 5);
        }
        aiDeckPicker.gameObject.SetActive(editable);
        applyAiButton.gameObject.SetActive(editable);
        removeAiButton.gameObject.SetActive(editable && (player != null || pendingHere));
        publicSeatState.gameObject.SetActive(!editable);
        if (!editable)
        {
            PreviewCommanderCheck(service,null);
            publicSeatState.text = player == null ? GamePreferences.T("等待玩家加入") :
                !player.connected && LimitedDraft.IsDraft(lobby.config.formatId) ? "等待玩家返回，已保留抓牌席位" :
                !player.connected ? DeckCompanion.Text("等待玩家返回，已保留现开牌池","Waiting for player · sealed pool retained","復帰待ち · カードプール保持中") :
                player.ready && player.hasDeck ? GamePreferences.T("已准备") : GamePreferences.T("未准备");
            return;
        }
        if (sealedRoom) {
            aiDeckPicker.gameObject.SetActive(false);
            publicSeatState.gameObject.SetActive(true);
            publicSeatState.text = LimitedDraft.IsDraft(lobby.config.formatId) ? "AI 会参与轮抓，用它抓到的牌与你对战。" :
                player == null ? "AI 将用自己的六包组牌" : "AI 已完成现开组牌";
            applyAiButton.gameObject.SetActive(player == null);
            applyAiButton.interactable = !lobby.aiPending;
            SetButtonLabel(applyAiButton, "添加 AI");
            cancelInspectedAi = false;
            removeAiButton.interactable = !lobby.aiPending;
            SetButtonLabel(removeAiButton, "移除 AI");
            return;
        }
        string acceptedName = player?.aiDeckName;
        if (player != null && lobby.config.PlayerCapacity == 2 && string.IsNullOrEmpty(acceptedName))
            acceptedName = service.AcceptedRoomAiDeckName;
        if (aiDeckPicker.options.Count == 0) ReloadAiDeckChoices();
        if (draftSeat != selectedRoomSeat || draftDeckName != acceptedName || draftFingerprint != player?.aiDeckFingerprint)
        {
            draftSeat = selectedRoomSeat;
            draftDeckName = acceptedName;
            draftFingerprint = player?.aiDeckFingerprint;
            int acceptedIndex = string.IsNullOrEmpty(acceptedName) ? -1 :
                availableDecks.FindIndex(deck => deck.name == acceptedName && service.MatchesAcceptedRoomAiDeck(deck, selectedRoomSeat));
            aiDeckPicker.options[0].text = acceptedIndex < 0 && !string.IsNullOrEmpty(acceptedName)
                ? DeckCompanion.Text("当前 · ","Current · ","使用中 · ") + acceptedName
                : DeckCompanion.Text("选择出战牌组","Choose a deck","デッキを選択");
            int draftIndex = aiDrafts[selectedRoomSeat] == null ? -1 : availableDecks.IndexOf(aiDrafts[selectedRoomSeat]);
            aiDeckPicker.SetValueWithoutNotify((draftIndex >= 0 ? draftIndex : acceptedIndex) + 1);
            aiDeckPicker.RefreshShownValue();
        }
        aiDeckPicker.interactable = !service.RoomAiChangePending && availableDecks.Count > 0;
        int choice = aiDeckPicker.value - 1;
        PreviewCommanderCheck(service, choice >= 0 && choice < availableDecks.Count ? availableDecks[choice] : null);
        bool hasChoice = choice >= 0 && choice < availableDecks.Count;
        bool accepted = hasChoice && service.MatchesAcceptedRoomAiDeck(availableDecks[choice], selectedRoomSeat);
        if (accepted && !pendingHere) aiDrafts[selectedRoomSeat] = null;
        applyAiButton.interactable = aiDeckPicker.interactable && hasChoice && !accepted;
        SetButtonLabel(applyAiButton, player == null ? DeckCompanion.Text("添加 AI","Add AI","AI を追加")
            : DeckCompanion.Text("更换牌组","Change deck","デッキを変更"));
        cancelInspectedAi = pendingHere && lobby.supportsAiCheckCancellation;
        removeAiButton.interactable = !service.RoomAiChangePending || cancelInspectedAi || (pendingHere && player == null);
        SetButtonLabel(removeAiButton, cancelInspectedAi || (pendingHere && player == null) ? GamePreferences.T("取消") : DeckCompanion.Text("移除 AI","Remove AI","AI を削除"));
    }

    private void RefreshRoomAiControls(OnlineMatchService service)
    {
        var lobby=service?.LobbyState;
        bool player=service?.HasJoinedLobby==true && !service.IsSpectator;
        bool showOpening=player && lobby.supportsOpeningSeat;
        bool host=player && lobby.hostSeat==service.LocalSeat;
        if (!host) aiRejection=null;
        openingLabel.gameObject.SetActive(showOpening);
        openingPicker.gameObject.SetActive(showOpening);
        roomOptions.gameObject.SetActive(showOpening);
        if (!showOpening) return;

        var config=lobby.config;
        bool boss = PublicRoomSetup(config)?.Archenemy > 0;
        openingLabel.text=boss ? DeckCompanion.Text("魔王（先手）","Archenemy first","魔王（先攻）")
            : config.commanderEvent==OnlineRoomConfig.Loki ? DeckCompanion.Text("洛基（先手）","Loki (first)","ロキ（先攻）")
            : DeckCompanion.Text("首局先手","First to play","初戦の先攻");
        var choices=new List<string>{DeckCompanion.Text("随机","Random","ランダム")};
        if (config.twoHeadedGiant)
        {
            choices.Add(OnlineRoomConfig.GiantLabel(1));
            choices.Add(OnlineRoomConfig.GiantLabel(3));
        }
        else for (int seat=1;seat<=config.PlayerCapacity;seat++)
        {
            var occupant=lobby.players.Find(p=>p.seat==seat);
            choices.Add(DeckCompanion.Text("席位 ","Seat ","席 ")+seat+(occupant==null?"":" · "+occupant.displayName));
        }
        if (!openingPicker.options.Select(option=>option.text).SequenceEqual(choices))
        {
            openingPicker.ClearOptions();
            openingPicker.AddOptions(choices);
        }
        openingPicker.SetValueWithoutNotify(config.twoHeadedGiant ? OnlineRoomConfig.GiantTeam(config.firstPlayerSeat) : config.firstPlayerSeat);
        openingPicker.interactable=!boss && host && !service.IsInMatch && service.EndReview==null && lobby.series?.betweenGames!=true && lobby.playDrawChooserSeat==0;
    }

    private float LayoutRoomOptions(float top)
    {
        float width=RoomSheetWidth-2*RoomInset;
        PlaceFromTop(roomOptions,-RoomDeckCenter,RoomInset+top,width,60);
        float left=-width*.5f;
        PlaceFromTop(openingLabel.rectTransform,left+85,2,170,46);
        PlaceFromTop((RectTransform)openingPicker.transform,left+350,2,360,46);
        return top+60;
    }
}
