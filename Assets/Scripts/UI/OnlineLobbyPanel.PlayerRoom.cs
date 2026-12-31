using UnityEngine;
using UnityEngine.UI;

public sealed partial class OnlineLobbyPanel
{
    // Distances in the shared sheet are measured from its top. The two existing
    // control groups stay in place so dropdowns, scroll state and focus survive seat changes.
    private const float RoomInset = 48f;
    private const float RoomSheetWidth = 1608f;
    private const float RoomSeatsWidth = 732f;
    private const float RoomDeckWidth = RoomSheetWidth - 3 * RoomInset - RoomSeatsWidth;
    private const float RoomDeckCenter = (RoomSheetWidth - RoomDeckWidth) * .5f - RoomInset;
    private const float RoomSeatsCenter = (RoomSeatsWidth - RoomSheetWidth) * .5f + RoomInset;
    private RectTransform playerRoomSurface, playerFooter, playerDivider;
    private Button roomPlanarDeck, roomGiantRules, roomEventRules;
    private Button roomVariants;
    private string decodedPublicKeys;
    private SaTableSetup decodedPublicTable;

    private SaTableSetup PublicRoomSetup(OnlineRoomConfig config)
    {
        if (string.IsNullOrEmpty(config?.publicTable)) return null;
        if (decodedPublicKeys != config.publicTable)
        {
            decodedPublicKeys = config.publicTable;
            SaRoomTable.TryDecode(config, out decodedPublicTable);
        }
        return decodedPublicTable;
    }
    private DraftSeatPicker roomDraftSeats;
    private bool? showingPlayerRoom;
    private int showingSeatCapacity;

    private void BuildPlayerRoomSurface(RectTransform preparation)
    {
        var sheet = AddPanel(roomPageGroup.transform, "PlayerRoomSheet", Vector2.zero,
            new Vector2(RoomSheetWidth, 540), MenuVisualTheme.ArchivePanel);
        sheet.raycastTarget = false;
        sheet.sprite = null;
        sheet.color = MenuVisualTheme.ArchivePanel;
        ObsidianArenaTheme.EnsureOutline(sheet, MenuVisualTheme.Etching, new Vector2(1, -1));
        playerRoomSurface = sheet.rectTransform;
        playerRoomSurface.pivot = new Vector2(.5f, 1);
        playerRoomSurface.anchoredPosition = new Vector2(0, preparation.anchoredPosition.y - RoomInset);
        playerRoomSurface.SetAsFirstSibling();
        MenuVisualTheme.StyleArchiveLintel(playerRoomSurface, 132, .28f);
        playerDivider = MenuVisualTheme.Detail(playerRoomSurface, "ColumnRule", MenuVisualTheme.Etching).rectTransform;
        playerFooter = MenuVisualTheme.Detail(playerRoomSurface, "ActionBand", MenuVisualTheme.Recess).rectTransform;
        var rule = MenuVisualTheme.Detail(playerFooter, "Rule", MenuVisualTheme.Etching).rectTransform;
        PlaceFromTop(rule, 0, 0, RoomSheetWidth, 1);
        playerRoomSurface.gameObject.SetActive(false);
    }

    private void SetRoomRoleLayout(bool playerView, RectTransform summary, RectTransform preparation)
    {
        int capacity=OnlineMatchService.Instance?.LobbyState?.config?.PlayerCapacity ?? 2;
        if (showingPlayerRoom == playerView && showingSeatCapacity == capacity) return;
        showingSeatCapacity = capacity;
        showingPlayerRoom = playerView;
        playerRoomSurface.gameObject.SetActive(playerView);
        transform.Find("SanctumArtwork").GetComponent<RawImage>().canvasRenderer.SetAlpha(playerView ? .45f : 1f);
        foreach (var column in new[] { summary, preparation })
        {
            column.GetComponent<Image>().enabled = !playerView;
            column.Find("SectionTop").gameObject.SetActive(!playerView);
        }

        summary.anchoredPosition = new Vector2(playerView ? RoomSeatsCenter : -400, summary.anchoredPosition.y);
        preparation.anchoredPosition = new Vector2(playerView ? RoomDeckCenter : 400, preparation.anchoredPosition.y);
        preparation.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal, playerView ? RoomDeckWidth + 2 * RoomInset : 760);

        // Header: room and round, enforced rules, spectator count.
        float headerLeft = (488 - RoomSeatsWidth) * .5f;
        PlaceFromTop(roomTitleText.rectTransform, playerView ? headerLeft : 0, playerView ? RoomInset + 22 : 31, playerView ? 488 : 648, 54);
        roomTitleText.color = playerView ? MenuVisualTheme.ArchivePaper : MenuVisualTheme.MainAccent;
        PlaceFromTop(seriesText.rectTransform, playerView ? headerLeft : 0, playerView ? RoomInset + 81 : 222, playerView ? 488 : 648, 36);
        PlaceFromTop(roomRulesText.rectTransform, playerView ? headerLeft + 690 : 0, playerView ? RoomInset + 10 : 97, playerView ? 652 : 648, 112);
        roomRulesText.color = playerView ? MenuVisualTheme.Silver : MenuVisualTheme.Muted;
        if(playerView){
            MenuTypography.OutlineOnArt(roomTitleText);
            MenuTypography.OutlineOnArt(seriesText);
            MenuTypography.OutlineOnArt(roomRulesText);
        }
        roomRulesText.resizeTextForBestFit = playerView;
        roomRulesText.resizeTextMinSize = 14;
        roomRulesText.resizeTextMaxSize = roomRulesText.fontSize;
        var counter = (RectTransform)spectatorCount.transform.parent;
        float playerCounterX = RoomSheetWidth * .5f - RoomInset - counter.rect.width * .5f - RoomSeatsCenter;
        PlaceFromTop(counter, playerView ? playerCounterX : -210, playerView ? RoomInset + 43 : 534, counter.rect.width, 46);

        // The seat rows and deck selector start on the same baseline.
        var seatsHeading = summary.Find("PlayersLabel").GetComponent<Text>();
        if(roomPlanarDeck == null) {
            roomPlanarDeck = AddButton(seatsHeading.transform,"PlanarDeck",PlanarDeckBrowser.EntryLabel,
                Vector2.zero,new Vector2(166,36),browserFont,FieldColor);
            roomPlanarDeck.onClick.AddListener(() => PlanarDeckBrowser.Show(seatsHeading.transform));
            MenuVisualTheme.StyleDeckTool(roomPlanarDeck);
            roomVariants = AddButton(seatsHeading.transform,"RoomVariants",LocalTablePicker.Title,
                Vector2.zero,new Vector2(166,36),browserFont,FieldColor);
            roomVariants.onClick.AddListener(() => {
                var table = PublicRoomSetup(OnlineMatchService.Instance?.LobbyState?.config);
                if (table != null) LocalTablePicker.Room((RectTransform)roomPageGroup.transform,table.seats.Length,table);
            });
            MenuVisualTheme.StyleDeckTool(roomVariants);
        }
        if (roomGiantRules == null) {
            roomGiantRules = AddButton(seatsHeading.transform,"GiantRules",GiantRulesDialog.Title,
                Vector2.zero,new Vector2(180,36),browserFont,FieldColor);
            roomGiantRules.onClick.AddListener(() => {
                var config=OnlineMatchService.Instance?.LobbyState?.config;
                if(config!=null) GiantRulesDialog.Show(seatsHeading.transform,config.formatId,config.skipDeckCheck,config.draftSeats);
            });
            MenuVisualTheme.StyleDeckTool(roomGiantRules);
        }
        if (roomEventRules == null) {
            roomEventRules = AddButton(seatsHeading.transform, "EventRules", CommanderPartyRulesDialog.EntryLabel,
                Vector2.zero, new Vector2(164,36), browserFont, FieldColor);
            roomEventRules.onClick.AddListener(() => CommanderPartyRulesDialog.Show(seatsHeading.transform,
                OnlineMatchService.Instance?.LobbyState?.config?.commanderEvent));
            MenuVisualTheme.StyleDeckTool(roomEventRules);
        }
        var deckHeading = preparation.Find("Heading").GetComponent<Text>();
        float seatsWidth = playerView ? RoomSeatsWidth : 648;
        PlaceFromTop(seatsHeading.rectTransform, 0, playerView ? RoomInset + 164 : 284, seatsWidth, playerView ? 48 : 36);
        MenuTypography.Use(seatsHeading, playerView ? MenuTypography.Face.Heading : MenuTypography.Face.Reading);
        LayoutRoomRuleLinks(OnlineMatchService.Instance?.LobbyState?.config);
        PreferenceText.SetSize(seatsHeading, playerView ? 26 : 20);
        seatsHeading.color = playerView ? MenuVisualTheme.MainAccent : MenuVisualTheme.ArchivePaper;
        PlaceFromTop((RectTransform)summary.Find("PlayersPanel"), 0, playerView ? RoomInset + 228 : 332, seatsWidth, playerView ? 184 : 168);
        for (int i = 0; i < seatNames.Length; i++)
        {
            var seat = (RectTransform)seatNames[i].transform.parent;
            bool four=capacity>2;
            float y=capacity==5 ? (1-i/2)*(playerView?64:58) : ((four?i/2:i)==0?1:-1)*(playerView?50:46);
            const float gap = 12;
            float cellWidth = four ? (seatsWidth - gap) * .5f : seatsWidth;
            float cellX = four && !(capacity%2==1 && i==capacity-1) ? (i % 2 == 0 ? -1 : 1) * (cellWidth + gap) * .5f : 0;
            float badgeWidth = four ? 128 : 164;
            float nameLeft = -cellWidth * .5f + 62;
            float nameRight = cellWidth * .5f - badgeWidth - 20;
            float nameX = (nameLeft + nameRight) * .5f;
            Place(seat,new Vector2(cellX,y),new Vector2(cellWidth,capacity==5 ? (playerView?56:52) : playerView?84:72));
            Place((RectTransform)seat.Find("SeatNumber"),new Vector2(-cellWidth*.5f+31,1),new Vector2(44,42));
            Place(seatRoles[i].rectTransform,new Vector2(nameX,capacity==5?-12:-18),new Vector2(nameRight-nameLeft,26));
            Place(seatBadges[i].rectTransform,new Vector2((cellWidth-badgeWidth)*.5f-16,capacity==5?-12:-18),new Vector2(badgeWidth,26));
            Place(seatStates[i].rectTransform,Vector2.zero,new Vector2(badgeWidth,26));
        }
        float deckWidth = playerView ? RoomDeckWidth : 648;
        PlaceFromTop(deckHeading.rectTransform, 0, playerView ? RoomInset + 164 : 31, deckWidth, playerView ? 48 : 54);
        PreferenceText.SetSize(deckHeading, playerView ? 26 : 30);
        PlaceFromTop((RectTransform)deckDropdown.transform, 0, playerView ? RoomInset + 228 : 123, deckWidth, playerView ? 66 : 56);

        if (!playerView)
        {
            PlaceFromTop((RectTransform)statusText.transform.parent, 0, 645, 648, 34);
        }
    }

    private void LayoutRoomRuleLinks(OnlineRoomConfig config)
    {
        if (roomPlanarDeck == null || roomGiantRules == null || roomEventRules == null) return;
        var table = PublicRoomSetup(config);
        bool planes = config?.planechase == true && table?.HasPlanes != true;
        float right = ((RectTransform)roomPlanarDeck.transform.parent).rect.width * .5f;
        roomPlanarDeck.gameObject.SetActive(planes);
        roomVariants.gameObject.SetActive(table != null);
        Place((RectTransform)roomVariants.transform,new Vector2(right-83-(planes ? 178 : 0),0),new Vector2(166,36));
        bool omni = config?.formatId == LimitedDraft.Omniscience;
        bool rochester = LimitedDraft.IsRochester(config?.formatId);
        roomGiantRules.gameObject.SetActive(rochester || omni || config?.twoHeadedGiant == true);
        roomGiantRules.GetComponentInChildren<Text>(true).text = rochester ? "玩法规则" : omni ? "全知全能规则" : GiantRulesDialog.Title;
        if (rochester) {
            var service=OnlineMatchService.Instance;
            var lobby=service?.LobbyState;
            roomDraftSeats ??= new DraftSeatPicker(roomGiantRules.transform.parent,delta=>OnlineMatchService.Instance?.AdjustDraftSeats(delta));
            roomDraftSeats.Root.anchoredPosition=new Vector2(right-368,0);
            roomDraftSeats.Refresh(config.draftSeats,lobby!=null && lobby.canAddDraftAi && lobby.hostSeat==service.LocalSeat);
        }
        roomDraftSeats?.Root.gameObject.SetActive(rochester && OnlineMatchService.Instance?.LobbyState?.canAddDraftAi==true);
        roomEventRules.gameObject.SetActive(!string.IsNullOrEmpty(config?.commanderEvent));
        Place((RectTransform)roomPlanarDeck.transform,new Vector2(right-83,0),new Vector2(166,36));
        Place((RectTransform)roomGiantRules.transform,new Vector2(right-90-(planes ? 178 : 0),0),new Vector2(180,36));
        Place((RectTransform)roomEventRules.transform,new Vector2(right-82-(planes ? 178 : 0),0),new Vector2(164,36));
    }

    private float LayoutPlayerRoomFooter()
    {
        var notice = deckNotice.rectTransform;
        float endOfRows = notice.gameObject.activeSelf
            ? Mathf.Max(412, -notice.anchoredPosition.y - RoomInset + notice.rect.height) : 412;
        if (seatInspector.gameObject.activeSelf && aiHelp.gameObject.activeSelf)
            endOfRows = Mathf.Max(endOfRows, -seatInspector.anchoredPosition.y - RoomInset
                - aiHelp.rectTransform.anchoredPosition.y + aiHelp.rectTransform.rect.height);
        float dividerBottom = endOfRows;
        if (roomOptions.gameObject.activeSelf)
            endOfRows = LayoutRoomOptions(endOfRows + 12);
        bool hasStatus = !string.IsNullOrWhiteSpace(statusText.text);
        float bandTop = endOfRows + (hasStatus ? 58 : 30);
        const float bandHeight = 98;
        playerRoomSurface.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, bandTop + bandHeight);
        float dividerX = RoomSeatsCenter + (RoomSeatsWidth + RoomInset) * .5f;
        PlaceFromTop(playerDivider, dividerX, 164, 1, dividerBottom - 164);
        PlaceFromTop(playerFooter, 0, bandTop, RoomSheetWidth, bandHeight);
        PlaceFromTop((RectTransform)statusText.transform.parent, 0, RoomInset + endOfRows + 4, 648, 34);
        return RoomInset + bandTop + 20;
    }

    private void LayoutRoomActions(bool playerView, float buttonTop)
    {
        float top = playerView ? buttonTop : 693;
        float height = playerView ? 58 : 50;
        float width = playerView ? RoomSeatsWidth : 648;
        float gap = playerView ? 20 : 16;
        float middle = playerView ? 236 : 208;
        float outer = (width - middle) * .5f - gap;
        float offset = (width - outer) * .5f;
        if (!roomChatButton.gameObject.activeSelf && !playerView) {
            PlaceFromTop((RectTransform)leaveRoomButton.transform, -170, top, 308, height);
            PlaceFromTop((RectTransform)spectatorButton.transform, 170, top, 308, height);
            return;
        }
        PlaceFromTop((RectTransform)leaveRoomButton.transform, -offset, top, outer, height);
        PlaceFromTop((RectTransform)spectatorButton.transform, 0, top, middle, height);
        PlaceFromTop((RectTransform)roomChatButton.transform, offset, top, outer, height);
    }
}
