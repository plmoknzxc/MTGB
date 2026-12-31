using System;
using System.Collections.Generic;

public static class OnlineProtocol
{
    // v19 hashes the complete field snapshot without Unity's recursive DTO scan.
    // v20 adds a room-wide shuffle rule that every player must be able to see.
    // v21 enables Duel Commander/Arena Brawl and public command-zone snapshots.
    // v22 adds authority-controlled AI room seats and their lobby identity.
    // v24 requires the current SA client, including timed and Commander drafts.
    // Keep the transport name so that v23 can receive an update notice.
    public const int Version = 24;
    public const string UpdateRequired = "联机协议版本不兼容，请更新客户端后再连接。";
    public const string MessageName = "mtgb.protocol.v15";

    public const string Hello = "hello";
    public const string Welcome = "welcome";
    public const string Lobby = "lobby";
    public const string DraftPick = "draft-pick", DraftHand = "draft-hand";
    public const string DraftPreview = "draft-preview";
    public const string AdjustDraftSeats = "adjust-draft-seats";
    public const string DraftTable = "draft-table";
    public const string SubmitDeck = "submit-deck";
    public const string ConfigureAi = "configure-ai";
    public const string SetOpeningSeat = "set-opening-seat";
    public const string SetSpectator = "set-spectator";
    public const string SetReady = "set-ready";
    public const string SetAvatar = "set-avatar";
    public const string RequestStartMatch = "request-start-match";
    public const string ChoosePlayDraw = "choose-play-draw";
    public const string StartMatch = "start-match";
    public const string SceneReady = "scene-ready";
    public const string SubmitAction = "submit-action";
    public const string StateUpdate = "state-update";
    public const string StateDelta = "state-delta-1";
    public const string ActionRejected = "action-rejected";
    public const string HashReport = "hash-report";
    public const string RequestResync = "request-resync";
    public const string ResyncState = "resync-state";
    public const string SyncConfirmed = "sync-confirmed";
    public const string Concede = "concede";
    public const string MatchEnded = "match-ended";
    public const string LeaveReview = "leave-review";
    public const string RequestReplaySeries="request-replay-series", ReplaySeries="replay-series";
    public const string ReplayDeferred = "replay-deferred";
    public const string RequestReplay = "request-replay", ReplayUnavailable = "replay-unavailable";
    public const string ReplayBlock = "mtgb.replay.v1", ReplayAck = "mtgb.replay.ack.v1";
    public const string ReplayChunk = "replay-chunk";
    public const string Error = "error";
    public const string ReconnectRejected = "reconnect-rejected";
    public const string Heartbeat = "heartbeat";
    public const string SendChat = "send-chat";
    public const string RoomChat = "room-chat";
    public const string HeartbeatAck = "heartbeat-ack";
}

[Serializable]
public sealed class OnlineEnvelope
{
    public int version = OnlineProtocol.Version;
    public string type;
    public string payload;
    public bool compressed;
}

[Serializable]
public sealed class OnlineHelloMessage
{
    public bool supportsChat;
    public bool supportsStateDelta, supportsReplayDownload, supportsSeriesReplay;
    public bool supportsDraftAbilities;
    public bool supportsVariantNoBanlist, supportsExpandedSealed;
    public string avatarId;
    public bool supportsFourSeats;
    public bool supportsCommanderEvents;
    public bool supportsDraft;
    public bool supportsDraftPod;
    public bool supportsMixedDraft;
    public bool supportsCubePools;
    public bool supportsOmniscienceDraft;
    public bool supportsRochesterDraft;
    public bool supportsCommanderDraft, supportsDraftTables, supportsCommanderSeats;
    public bool supportsSealed;
    public bool supportsSealedRecipes;
    public bool supportsTableVariants;
    public bool supportsPublicTable, supportsDraftAgendas, supportsConspiracyTables;
    public bool supportsNauctis;
    public bool supportsSeriesParties;
    public bool supportsQuestParties;
    public string roomAction;
    public string displayName;
    public string reconnectToken;
    public string roomId;
    public OnlineContentManifest manifest;
    public OnlineRoomConfig requestedRoomConfig;
}

[Serializable]
public sealed class OnlineWelcomeMessage
{
    public bool supportsReplayRecovery, supportsSeriesReplay;
    public bool supportsDraftAbilities;
    public bool supportsOmniscienceDraft;
    public bool supportsRochesterDraft;
    public bool supportsCommanderDraft, supportsDraftTables, supportsCommanderSeats;
    public bool supportsVariantNoBanlist, supportsExpandedSealed;
    public string roomFormat;
    public SealedPool sealedPool;
    public bool supportsCommanderEvents;
    public bool supportsDraft;
    public bool supportsDraftPod;
    public bool supportsSealed;
    public bool supportsSealedRecipes;
    public bool supportsTableVariants;
    public bool supportsPublicTable, supportsDraftAgendas, supportsConspiracyTables;
    public bool supportsNauctis;
    public bool supportsSeriesParties;
    public bool supportsQuestParties;
    public int playerCapacity;
    public int seat;
    public string reconnectToken;
    public string serverName;
    public bool resumingMatch;
    public long lastRequestId;
    public DeckDefinition ownDeck;
    public bool lanHosted;
    public string roomId;
    public OnlineContentManifest manifest;
}

[Serializable]
public sealed class OnlineLobbyPlayer
{
    public string avatarId;
    public bool isAi;
    public string aiDeckName, aiDeckFingerprint;
    public int seat;
    public string displayName;
    public bool connected;
    public bool hasDeck;
    public bool ready;
}

[Serializable]
public sealed class OnlineLobbyState
{
    public DraftPodView pod;
    public int tableSeat;
    public string chatChannel;
    public bool supportsOpeningSeat;
    public bool supportsAiCheckCancellation;
    public bool canAddDraftAi;
    public bool aiPending;
    // Only the participating host receives the identity of the accepted AI deck.
    public string aiDeckName, aiDeckFingerprint;
    public int playDrawChooserSeat;
    public string roomId;
    public int hostSeat;
    public OnlineRoomConfig config;
    public OnlineSeriesState series;
    public List<OnlineLobbyPlayer> players = new List<OnlineLobbyPlayer>();
}

[Serializable]
public sealed class OnlineDeckMessage
{
    public DeckDefinition deck;
}

[Serializable]
public sealed class OnlineAiMessage
{
    public int seat;
    public bool remove;
    public bool cancelCheck;
    public DeckDefinition deck;
}

[Serializable]
public sealed class OnlineAvatarMessage
{
    public string avatarId;
}

[Serializable]
public sealed class OnlineReadyMessage
{
    public bool ready;
}

[Serializable]
public sealed class OnlinePlayDrawMessage
{
    public int firstPlayerSeat;
}

[Serializable]
public sealed class OnlineStartMatchMessage
{
    public string replaySeriesTicket;
    public string matchId;
    public int localSeat;
    public OnlineSeriesState series;
    public OnlinePlayerViewState view;
}

[Serializable]
public sealed class OnlineSceneReadyMessage
{
    public string initialStateHash;
}

[Serializable]
public sealed class OnlineActionMessage
{
    public string matchId;
    public long requestId;
    public GameAction action;
}

[Serializable]
public sealed class OnlineStateUpdateMessage
{
    public long requestId;
    public GameActionResult result;
    public OnlinePlayerViewState view;
}

[Serializable]
public sealed class OnlineHashReportMessage
{
    public long appliedSequence;
    public string stateHash;
}

[Serializable]
public sealed class OnlineResyncMessage
{
    public string matchId;
    public OnlinePlayerViewState view;
}

[Serializable]
public sealed class OnlineHeartbeatMessage
{
    public long nonce;
}

[Serializable]
public sealed class OnlineErrorMessage
{
    public long requestId;
    public string code;
    public string message;
}

[Serializable]
public sealed class OnlineSeriesReplay
{
    public string matchId,ticket,winnerName;
    public int gameNumber,winnerSeat;
    public double duration;
}

[Serializable]
public sealed class OnlineReplaySeries
{
    public string ticket;
    public OnlineSeriesReplay[] games;
}

[Serializable]
public sealed class OnlineMatchEndedMessage
{
    [NonSerialized] internal bool localPlayerConceded;
    public OnlinePlayerViewState finalView;
    public DeckDefinition ownDeck;
    public bool aborted, replayOnDemand;
    public string replayTicket;
    public OnlineReplaySeries replaySeries;
    public string matchId;
    public int winnerSeat;
    public string reason;
    public OnlineSeriesState series;
}
