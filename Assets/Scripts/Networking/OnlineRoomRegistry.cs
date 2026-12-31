using System;
using System.Collections.Generic;

[Serializable]
public sealed class OnlineRoomConfig
{
    public static bool AllowsAnte(string formatId, bool allowCustomContent)
        => allowCustomContent && string.Equals(formatId, "none", StringComparison.Ordinal);
    public static bool AllowsGiant(string format) => format != "duelcommander" && format != "brawl" && !SealedPool.Supports(format);
    public static int GiantStartingLife(string format) => format == "commander" ? 60 : 30;
    public bool twoHeadedGiant, planechase;
    // Public printing keys only. The host reconstructs the setup from the allowlist.
    public string publicTable;
    [NonSerialized] internal SaTableSetup localTable;
    public bool skipDeckCheck;
    public bool UnrestrictedGiant => twoHeadedGiant && formatId == "none";
    public bool draftPod;
    public bool requireFullDraft;
    // Only the server derives commanderDraft from a completed draft. Constructed rooms share the size, never the deck exception.
    public bool commanderDraft;
    // Derived by the host only. Never copied from an incoming room request.
    public int conspiracyTableSize;
    internal bool ConspiracyDraft => LimitedDraft.Conspiracy(formatId,sealedBoosters);
    internal bool GroupedDraft => formatId==LimitedDraft.Commander || ConspiracyDraft;
    internal bool GroupedBattle => commanderDraft || ConspiracyDraft && conspiracyTableSize is >=2 and <=5;
    public int commanderTableSize = 4;
    public bool AllowsCommanderSize => formatId == "commander" && !twoHeadedGiant && !planechase &&
        string.IsNullOrEmpty(commanderEvent) && string.IsNullOrEmpty(publicTable) && localTable == null;
    public int PlayerCapacity => draftPod ? draftSeats : twoHeadedGiant ? 4 :
        formatId == "commander" ? commanderTableSize : GroupedBattle ? conspiracyTableSize : 2;
    public static int GiantTeam(int seat) => seat is 1 or 2 ? 1 : seat is 3 or 4 ? 2 : 0;
    public static string GiantLabel(int seat) => GiantTeam(seat)==1
        ? DeckCompanion.Text("甲队","Team A","チームA") : DeckCompanion.Text("乙队","Team B","チームB");
    public int startingLife = 20;
    public int firstPlayerSeat;
    public int bestOf = 1;
    public string formatId = "none";
    public string[] sealedBoosters;
    public bool draftDoublePick;
    public int draftSeats = LimitedDraft.MinSeats;
    public int commanderBracket;
    public bool noCommanderBanlist;
    public string commanderEvent;
    public bool UsesCommanderEventSettings => formatId=="commander" && (noCommanderBanlist || !string.IsNullOrEmpty(commanderEvent));
    public const string Arkenstone = "heart-of-the-mountain";
    public const string Dragonstorm = "tarkir-dragonstorm", Pizza = "mystery-pizza", MiddleEarth = "rings-of-power";
    public const string Frontier = "thunder-junction-bounties", Heroes = "final-fantasy-quests", Ixalan = "ixalan-inner-sun";
    public static bool IsQuestParty(string id) => id is Frontier or Heroes or Ixalan;
    public static bool IsSeriesParty(string id) => id is Dragonstorm or Pizza or MiddleEarth;
    public const string Nauctis = "nauctis-grand-marine-preview";
    public const string Loki = "god-of-mischief";
    public static string EventFor(string format, string id) =>
        format == "commander" && (id == Arkenstone || id == Loki || id == Nauctis || IsSeriesParty(id) || IsQuestParty(id)) ? id : "";
    public static string WinnerLabel(DuelSeatView view, int seat, string playerName) =>
        view?.archenemySeat > 0 && seat > 0 ? ArchenemyRole(view,seat) :
        view?.twoHeadedGiant == true && seat > 0 ? GiantLabel(seat) :
        seat <= 0 || view?.commanderEvent != Loki || view.lokiSeat < 1 ? playerName :
        seat == view.lokiSeat ? DeckCompanion.Text("洛基","Loki","ロキ") : DeckCompanion.Text("英雄阵营","The Heroes","ヒーローチーム");
    public static string ArchenemyRole(DuelSeatView view, int seat) =>
        seat == view.archenemySeat ? DeckCompanion.Text("魔王","Archenemy","魔王") : DeckCompanion.Text("英雄","Heroes","勇者");
    public static bool SeatWon(DuelSeatView view, int winner, int seat) =>
        winner > 0 && seat > 0 && (winner == seat || Array.IndexOf(view?.winnerSeats ?? Array.Empty<int>(),seat)>=0 || (view?.twoHeadedGiant == true && GiantTeam(winner) != 0 && GiantTeam(winner)==GiantTeam(seat)) || (view?.commanderEvent == Loki &&
            view.lokiSeat > 0 && seat <= 4 && winner <= 4 && winner != view.lokiSeat && seat != view.lokiSeat));
    public int minimumMainDeckSize = 60;
    public int maximumSideboardSize = 15;
    public bool allowCustomContent;
    public bool useAnte;
    public bool noShuffle;
    public bool useLegacyBattlefield;
    // Host-only authorization; never accepted from a client's serialized configuration.
    [NonSerialized] internal DeckDefinition authorizedSeriesPool;
    [NonSerialized] internal DeckDefinition[] authorizedAuxiliarySeriesPools;
    public List<string> allowedSetCodes = new List<string>();
}

[Serializable]
public sealed class OnlineSeriesState
{
    public int bestOf = 1;
    public int gameNumber = 1;
    public int player1Wins;
    public int player2Wins;
    public int draws;
    public int winnerSeat;
    public int nextChooserSeat;
    public bool betweenGames;
    public bool finished;
    public string completionReason;

    public static int NormalizeBestOf(int requested) => requested is 3 or 5 ? requested : 1;
    public int WinsRequired => NormalizeBestOf(bestOf) / 2 + 1;

    public void Reset(int requestedBestOf)
    {
        bestOf = NormalizeBestOf(requestedBestOf);
        gameNumber = 1;
        player1Wins = 0;
        player2Wins = 0;
        draws = 0;
        winnerSeat = 0;
        nextChooserSeat = 0;
        betweenGames = false;
        finished = false;
        completionReason = string.Empty;
    }

    public void BeginGame()
    {
        betweenGames = false;
    }

    public void Forfeit(int winner,string reason = "")
    {
        winnerSeat = winner == 1 || winner == 2 ? winner : 0;
        finished = true;
        betweenGames = false;
        nextChooserSeat = 0;
        completionReason = reason;
    }

    public void RecordGameResult(int gameWinnerSeat)
    {
        if (finished) return;
        if (gameWinnerSeat == 1 || gameWinnerSeat == 2) nextChooserSeat = 3 - gameWinnerSeat;
        if (gameWinnerSeat == 1) player1Wins++;
        else if (gameWinnerSeat == 2) player2Wins++;
        else draws++;

        if (player1Wins >= WinsRequired || player2Wins >= WinsRequired)
        {
            winnerSeat = player1Wins >= WinsRequired ? 1 : 2;
            finished = true;
            betweenGames = false;
            return;
        }

        gameNumber++;
        betweenGames = true;
    }
}

public sealed class OnlineRoomMember
{
    internal OnlineRoomMember origin;
    internal bool supportsChat;
    internal double nextChatAt;
    internal OnlineRoomState table;
    internal int podRevision, historyPage;
    public SealedPool sealedPool;
    public string aiDeckFingerprint;
    public bool isAi;
    public int playerCapacity = 2;
    public bool concededOnTimeout;
    public bool IsSpectator => seat > playerCapacity;
    public int seat;
    public ulong clientId;
    public string displayName;
    public string avatarId;
    public string reconnectToken;
    public DeckDefinition deck;
    public bool deckAwaitingAcceptance;
    public bool HasAcceptedDeck => deck != null && !deckAwaitingAcceptance;
    public DeckDefinition registeredDeck;
    public DeckDefinition seriesOriginalDeck;
    public bool seriesDeckChanged;
    public bool connected;
    public bool ready;
    public bool sceneReady;
    internal bool syncConfirmationPending;
    public bool reviewing;
    public bool restoring;
    public double disconnectedAt;
    public OnlineReconnectWindow reconnectWindow = new OnlineReconnectWindow(30d);
    public OnlineServerRequestGate requestGate = new OnlineServerRequestGate();
}

public sealed class OnlineRoomState : IDisposable
{
    internal readonly string chatId = Guid.NewGuid().ToString("N");
    public int pendingAiSeat;
    public bool aiPending => pendingAiSeat != 0;
    public long aiRevision;

    public void CancelPendingAiCheck()
    {
        if (!aiPending) return;
        ++aiRevision;
        pendingAiSeat = 0;
    }
    public int playDrawChooserSeat;
    public string roomId;
    public int hostSeat;
    public OnlineRoomConfig config = new OnlineRoomConfig();
    public OnlineSeriesState series = new OnlineSeriesState();
    public readonly Dictionary<int, OnlineRoomMember> members = new Dictionary<int, OnlineRoomMember>();
    internal LimitedDraft draft;
    internal DraftPickClock draftClock;
    internal DraftPod pod;
    internal OnlineRoomState draftParent;
    public OnlineMatchSession match;
    public bool RetainsPlayers => match != null || series?.betweenGames == true && !series.finished;
    public bool KeepsSealedSeat(OnlineRoomMember player) =>
        player != null && (player.sealedPool != null || draft != null) && !player.isAi && !player.IsSpectator &&
        System.Linq.Enumerable.Any(members.Values, other => other != player && other.connected && !other.isAi);
    // Only a public projection survives engine disposal for late spectators.
    public OnlineMatchEndedMessage publicReview;
    public bool HasReviewers => publicReview?.finalView?.forge!=null && System.Linq.Enumerable.Any(members.Values,m=>m.connected&&m.reviewing);
    public bool SpectatorOnly => match!=null || series.betweenGames || HasReviewers;
    public string DirectoryState => match!=null ? "playing" : series.betweenGames&&members.ContainsKey(1)&&members.ContainsKey(2) ? "sideboarding" : HasReviewers||series.betweenGames&&publicReview!=null ? "review" : "waiting";
    public OnlineMatchEndedMessage SpectatorReview(int seat)
    {
        if(publicReview?.finalView?.forge==null||seat<=config.PlayerCapacity)return null;
        var copy=ServerSnapshotJson.Copy(publicReview);
        copy.ownDeck=null;copy.finalView=OnlineSpectatorView.Create(publicReview.finalView,seat);
        return copy;
    }

    public int FreePlayerSeat() => System.Linq.Enumerable.FirstOrDefault(System.Linq.Enumerable.Range(1, config.PlayerCapacity), s => !members.ContainsKey(s));

    public bool IsEmpty => members.Count == 0;

    public void Dispose()
    {
        pod?.Dispose();
        match?.Dispose();
        match = null;
        publicReview=null;
        members.Clear();
    }
}

public sealed class OnlineRoomRegistry : IDisposable
{
    public const int MaxRooms = 128;

    private readonly Dictionary<string, OnlineRoomState> rooms =
        new Dictionary<string, OnlineRoomState>(StringComparer.OrdinalIgnoreCase);

    public int Count => rooms.Count;
    public IEnumerable<OnlineRoomState> Rooms => rooms.Values;

    public bool TryGetOrCreate(string requestedRoomId, out OnlineRoomState room, out string error)
    {
        room = null;
        string roomId = NormalizeRoomId(requestedRoomId);
        if (!OnlineMessageGuard.ValidateRoomId(roomId))
        {
            error = "房间号格式非法。";
            return false;
        }
        if (rooms.TryGetValue(roomId, out room))
        {
            error = string.Empty;
            return true;
        }
        if (rooms.Count >= MaxRooms)
        {
            error = "服务器房间数量已达上限。";
            return false;
        }

        room = new OnlineRoomState { roomId = roomId };
        rooms.Add(roomId, room);
        error = string.Empty;
        return true;
    }

    public bool TryGet(string roomId, out OnlineRoomState room)
    {
        return rooms.TryGetValue(NormalizeRoomId(roomId), out room);
    }

    public bool RemoveIfEmpty(string roomId)
    {
        string normalized = NormalizeRoomId(roomId);
        if (!rooms.TryGetValue(normalized, out OnlineRoomState room) || !room.IsEmpty) return false;
        rooms.Remove(normalized);
        room.Dispose();
        return true;
    }

    public static string NormalizeRoomId(string value)
    {
        string source = string.IsNullOrWhiteSpace(value) ? "main" : value.Trim().ToLowerInvariant();
        char[] result = new char[Math.Min(OnlineMessageGuard.MaxRoomIdCharacters, source.Length)];
        int length = 0;
        for (int i = 0; i < source.Length && length < result.Length; i++)
        {
            char character = source[i];
            if (char.IsLetterOrDigit(character) || character == '-' || character == '_')
            {
                result[length++] = character;
            }
        }
        return length == 0 ? "main" : new string(result, 0, length);
    }

    public void Dispose()
    {
        foreach (OnlineRoomState room in rooms.Values) room.Dispose();
        rooms.Clear();
    }
}
