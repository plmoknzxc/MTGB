using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using Unity.Collections;
using Unity.Netcode;
using Unity.Netcode.Transports.UTP;
using UnityEngine;
using UnityEngine.SceneManagement;

[DisallowMultipleComponent]
public sealed partial class OnlineMatchService : MonoBehaviour
{
#if UNITY_EDITOR || DEVELOPMENT_BUILD
    // Null in normal sessions; a validation driver can discard a received acknowledgement.
    internal static Func<OnlineMatchService,OnlineEnvelope,bool> ValidationDropClientEnvelope;
#endif
    private const string MainSceneName = "Main";
    private const int DefaultPort = 7777;
    // Two seat snapshots can each approach the envelope limit and fragment into
    // hundreds of UTF-16 packets in one update. UTP's default 128 packet slots
    // exhaust during ordinary action/resync bursts; leave room for both views.
    internal const int TransportPacketQueueCapacity = 2048;
    private const double ActionTimeoutSeconds = 10d;
    private readonly Dictionary<ulong, OnlineStateStream> outgoingViews = new();
    private readonly OnlineStateStream incomingView = new();
    private const double ReconnectGraceSeconds = 30d;
    private const double ReconnectRetrySeconds = 2d;
    private const double LobbyLeaseSeconds = 15d; // 客户端心跳 10s/次，15s 无消息视为已消失
    private const double HeartbeatIntervalSeconds = 10d;
    private const string DevelopmentServerFlag = "MTGB.Online.DevelopmentServerPending";

    private sealed class ClientLocation
    {
        public string roomId;
        public int seat;
    }

    public static OnlineMatchService Instance { get; private set; }

    public event Action<string> StatusChanged;
    public string StatusCode { get; private set; }
    public event Action<OnlineLobbyState> LobbyChanged;
    public event Action<bool> ConnectionChanged;
    public event Action<OnlineMatchEndedMessage> MatchEnded;
    public event Action<OnlineClientInteractionState> InteractionStateChanged;

    public bool IsOnline => networkManager != null && networkManager.IsListening;
    public bool IsServer => networkManager != null && networkManager.IsServer;
    public bool IsClient => networkManager != null && networkManager.IsClient;
    public bool IsHost => networkManager != null && networkManager.IsHost;
    public bool IsConnected => localAiSession != null || networkManager != null && networkManager.IsConnectedClient;
    public bool IsDisconnecting => IsManagerShutdownInProgress(shuttingDownManager);
    public bool HasJoinedLobby => HasLobbyIdentity(IsConnected, LocalSeat, LobbyState);
    private int localPlayerCapacity = 2;
    public bool IsSpectator => LocalSeat > localPlayerCapacity;
    public bool IsInMatch { get; private set; }
    public bool IsPreparingMatch { get; private set; }
    public bool HasPendingAction => actionGate.State == OnlineClientInteractionState.Submitting;
    public bool CanSubmitRuleAction => EndReview == null && !IsSpectator && ((IsServer && !IsHost) || !IsInMatch || (IsConnected && actionGate.CanSubmit));
    public OnlineClientInteractionState InteractionState => actionGate.State;
    public string CurrentProfileId => currentProfileId;
    public string CurrentRoomId => currentRoomId;
    public string MatchId => matchId;
    public bool IsReconnecting => reconnectingMatch;
    public double ReconnectGraceRemainingSeconds => clientReconnectWindow.RemainingSeconds(Time.realtimeSinceStartupAsDouble);
    public int LocalSeat { get; private set; }
    public OnlineLobbyState LobbyState { get; private set; }
    private DeckDefinition clientRegisteredDeck;
    public SealedPool LocalSealedPool { get; private set; }
    public DeckDefinition LocalRegisteredDeck => CloneDeck(clientRegisteredDeck);

    private static bool HasLobbyIdentity(bool transportConnected, int localSeat, OnlineLobbyState lobby)
    {
        return transportConnected
            && localSeat > 0
            && lobby?.players != null
            && lobby.players.Exists(player =>
                player != null && player.connected && player.seat == localSeat);
    }

    private readonly OnlineRoomRegistry roomRegistry = new OnlineRoomRegistry();
#if UNITY_EDITOR
    internal string validationHistoryDirectory;
    internal bool? ValidationSaEngine(string id)
    {
        if (string.IsNullOrEmpty(id)) return null;
        if (localAiSession?.MatchId == id) return localAiSession.IsSa;
        return SessionRooms().FirstOrDefault(r => r.match?.MatchId == id)?.match?.IsSa;
    }
#endif
    private readonly Dictionary<ulong, ClientLocation> clientLocations = new Dictionary<ulong, ClientLocation>();
    private readonly OnlineMessageGuard messageGuard = new OnlineMessageGuard();
    private readonly OnlineClientActionGate actionGate = new OnlineClientActionGate();
    private readonly OnlineReconnectWindow clientReconnectWindow = new OnlineReconnectWindow(ReconnectGraceSeconds);
    private NetworkManager networkManager;
    private UnityTransport transport;
    private OnlineContentManifest localManifest;
    private OnlineRoomConfig requestedRoomConfig = new OnlineRoomConfig();
    private bool serverDraftAbilities, serverDraftAgendas;

    private static bool NeedsDraftAgendas(OnlineRoomConfig config) =>
        config?.formatId == "draft" && config.sealedBoosters?.Any(SealedPool.IsConspiracy) == true;
    public OnlinePlayerViewState DuelView { get; private set; }
    private bool handlersRegistered;
    private long nextRequestId = 1;
    private string currentProfileId = "default";
    private string currentRoomId = "main";
    private string matchId = string.Empty;
    private bool reconnectingMatch;
    private bool automaticReconnectEnabled;
    private bool connectedToLanHost;
    private double nextReconnectAttemptAt;
    private double nextHeartbeatAt;

    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
    private static void StartNetworkingFromCommandLine()
    {
        if(ReplayExportWorker.IsWorker)return;
        string playerName = OnlineClientProfileStore.ReadArgument("-name");
        string normalizedPlayerName = (playerName ?? string.Empty).Replace(" ", string.Empty);
        bool preparedMainEditorServer = string.IsNullOrWhiteSpace(playerName)
            && PlayerPrefs.GetInt(DevelopmentServerFlag, 0) == 1;
        bool developmentServer = string.Equals(normalizedPlayerName, "Player1", StringComparison.OrdinalIgnoreCase)
            || preparedMainEditorServer;
        bool developmentClient = ShouldAutoStartNetworkClient(playerName, HasArgument("-mtgb-client"));
        if (HasArgument("-mtgb-server") || developmentServer)
        {
            if (HasArgument("-mtgb-server"))
            {
                Application.targetFrameRate = 30;
                // Use the same platform path, executable access and index check as a live match.
                // A broken dedicated install must not advertise an unplayable lobby.
                if (!VerifySaWorker())
                {
                    Debug.LogError("[SA-STARTUP] 对局程序不可用。请检查执行权限、印刷表和程序版本。" + SaWorkerPath);
                    Application.Quit(1);
                    return;
                }
            }
            if (preparedMainEditorServer)
            {
                PlayerPrefs.DeleteKey(DevelopmentServerFlag);
                PlayerPrefs.Save();
            }
            EnsureInstance().StartDedicatedServer(ReadPortArgument());
            return;
        }
        if (!developmentClient) return;

        OnlineClientProfile profile = OnlineClientProfileStore.Load(OnlineClientProfileStore.ResolveCurrentProfileId());
        string address = OnlineClientProfileStore.ReadArgument("-address");
        if (string.IsNullOrWhiteSpace(address)) address = profile.address;
        string displayName = OnlineClientProfileStore.ReadArgument("-displayName");
        if (string.IsNullOrWhiteSpace(displayName)) displayName = profile.displayName;
        string room = OnlineClientProfileStore.ReadArgument("-room");
        if (string.IsNullOrWhiteSpace(room)) room = profile.roomId;

        OnlineMatchService service = EnsureInstance();
        service.Connect(address, ReadPortArgument(profile.port), displayName, profile.id, room);
    }

    private static bool ShouldAutoStartNetworkClient(string playerName, bool explicitClientRequested)
    {
        // Additional Editor 的名称只用于选择隔离配置，不能等同于玩家已经点击“加入”。
        // 自动客户端只允许由明确的启动参数开启，避免 Player 2 在房主刚建房时抢先入座。
        return explicitClientRequested;
    }

    public static OnlineMatchService EnsureInstance()
    {
        if (Instance != null) return Instance;
        OnlineMatchService existing = FindFirstObjectByType<OnlineMatchService>();
        if (existing != null) return existing;
        return new GameObject("OnlineMatchService").AddComponent<OnlineMatchService>();
    }

    private void Awake()
    {
        if (Instance != null && Instance != this)
        {
            Destroy(gameObject);
            return;
        }
        Instance = this;
        GamePreferences.AvatarChanged+=SendAvatar;
        DontDestroyOnLoad(gameObject);
        // Archive open recordings before OnlineMatchSession's quit handler
        // disposes its workers and temporary frame streams.
        Application.quitting+=Shutdown;
#if UNITY_EDITOR
        UnityEditor.EditorApplication.quitting+=Shutdown;
#endif
    }

    private void OnDestroy()
    {
        DiscardPreparedPuzzle();
        GamePreferences.AvatarChanged-=SendAvatar;
        Application.quitting-=Shutdown;
#if UNITY_EDITOR
        UnityEditor.EditorApplication.quitting-=Shutdown;
#endif
        ClearReplayReceivers();
        Shutdown();
        if (shuttingDownManager != null)
        {
            if (shuttingDownManager.gameObject != null) Destroy(shuttingDownManager.gameObject);
            shuttingDownManager = null;
        }
        roomRegistry.Dispose();
        if (Instance == this) Instance = null;
    }

    private OnlineRoomDirectoryServer roomDirectory;
    private string requestedRoomAction;
    private string directorySnapshot;
    private double nextDirectorySnapshot;
    private bool pendingLobbyDisconnect;
    private string pendingLobbyDisconnectReason;
    private NetworkManager shuttingDownManager;
    private double lobbyConnectDeadline;

    private void Update()
    {
        double now = Time.realtimeSinceStartupAsDouble;
        TickEndReplay(now);
        if(IsLocalAiMatch){UpdateLocalAiMatch();return;}
        TickReplayTransfers(now);
        TickServerReplayArchives();
        if (lobbyConnectDeadline > 0 && !IsInMatch)
        {
            if (HasJoinedLobby) lobbyConnectDeadline = 0;
            else if (now >= lobbyConnectDeadline)
            {
                lobbyConnectDeadline = 0;
                pendingLobbyDisconnect = true;
                pendingLobbyDisconnectReason = "连接超时，房间可能已关闭或服务器不可达。请刷新房间列表后重试。";
            }
        }
        if (shuttingDownManager != null)
        {
            bool shutdownFinished;
            try { shutdownFinished = !shuttingDownManager.ShutdownInProgress; }
            catch { shutdownFinished = true; }
            if (shutdownFinished)
            {
                if (shuttingDownManager.gameObject != null) Destroy(shuttingDownManager.gameObject);
                shuttingDownManager = null;
                ConnectionChanged?.Invoke(false);
            }
        }
        if (pendingLobbyDisconnect && !IsInMatch)
        {
            // 延迟到 Update 执行断开，避免在网络消息回调内直接销毁网络对象
            string rejectionReason = pendingLobbyDisconnectReason;
            pendingLobbyDisconnect = false;
            pendingLobbyDisconnectReason = null;
            Disconnect();
            if (!string.IsNullOrWhiteSpace(rejectionReason)) SetStatus(rejectionReason);
            return;
        }
        if (IsServer)
        {
            if(roomDirectory!=null) {
                if(now>=nextDirectorySnapshot) {
                    directorySnapshot=JsonUtility.ToJson(new OnlineRoomDirectory { instanceId=roomDirectory.InstanceId,rooms=roomRegistry.Rooms.Where(r=>!r.IsEmpty).Select(r=>OnlineRoomListing.FromRoom(r,IsHost)).ToArray() });nextDirectorySnapshot=now+.2;
                }
                roomDirectory.Pump(directorySnapshot);
            }
            UpdateServerConnections(now);
            UpdateMatchSessions();
            AdmitMatches(now);
            OnlineMatchSession.ReleaseIdleCatalog(now);
        }
        if (IsConnected && networkManager is { IsListening: true } && now >= nextHeartbeatAt)
        {
            nextHeartbeatAt = now + HeartbeatIntervalSeconds;
            SendToServer(OnlineProtocol.Heartbeat, new OnlineHeartbeatMessage { nonce = DateTime.UtcNow.Ticks });
        }
        // Series sideboarding has no live game, but still owns its reconnect window.
        UpdateAutomaticReconnect(now);
        if (!IsInMatch) return;
        if (IsClient && actionGate.Tick(now))
        {
            NotifyInteractionStateChanged();
            SetStatus("服务器确认超时，正在请求权威状态。");
            SendToServer(OnlineProtocol.RequestResync, new OnlineHashReportMessage
            {
                appliedSequence = DuelView?.appliedSequence ?? 0,
                stateHash = DuelView?.viewHash ?? string.Empty
            });
        }
    }

    // Keep private integration runs off LAN discovery as well as the public game and query ports.
#if UNITY_EDITOR
    internal bool validationLoopback;
#endif
    private bool LoopbackServer =>
#if UNITY_EDITOR
        validationLoopback ||
#endif
        HasArgument("-mtgb-loopback") &&
        (HasArgument("-mtgb-server") || HasArgument("-forge-smoke") || HasArgument("-forge-boundaries"));

    public bool StartDedicatedServer(ushort port = DefaultPort)
    {
        connectedToLanHost = false;
        localManifest = OnlineContentManifest.Build();
        if (!CreateNetworkManager(LoopbackServer ? "127.0.0.1" : "0.0.0.0", port, true)) return false;
        RegisterNetworkCallbacks();
        bool started = networkManager.StartServer();
        if (!started) Shutdown();
        if(started&&!StartRoomDirectory(port)){Shutdown();return false;}
        if(started)InitializeServerReplayArchive();
        SetStatus(started ? $"独立服务器正在监听 UDP {port}。" : "无法启动独立服务器。");
        return started;
    }

    public bool StartLanHost(
        ushort port,
        string displayName,
        string profileId = null,
        string roomId = null,
        OnlineRoomConfig roomConfig = null)
    {
        if (!OnlineMessageGuard.ValidateDisplayName(displayName, out string nameError)) { SetStatus(nameError); return false; }
        pendingLobbyDisconnect = false;
        pendingLobbyDisconnectReason = null;
        connectedToLanHost = true;
        requestedRoomAction="create";
        reconnectingMatch = false;
        automaticReconnectEnabled = false;
        ClearLobbyState();
        currentProfileId = OnlineClientProfileStore.NormalizeId(
            string.IsNullOrWhiteSpace(profileId) ? OnlineClientProfileStore.ResolveCurrentProfileId() : profileId);
        OnlineClientProfile stored = OnlineClientProfileStore.Load(currentProfileId);
        currentRoomId = OnlineRoomRegistry.NormalizeRoomId(string.IsNullOrWhiteSpace(roomId) ? stored.roomId : roomId);
        requestedRoomConfig = CloneRoomConfig(roomConfig);
        localManifest = OnlineContentManifest.Build();
        ushort listenPort = port == 0 ? (ushort)DefaultPort : port;
        if (!CreateNetworkManager("127.0.0.1", listenPort, true))
        {
            connectedToLanHost = false;
            return false;
        }
        RegisterNetworkCallbacks();
        OnlineClientProfileStore.SaveConnection(
            currentProfileId, "127.0.0.1", listenPort, displayName, currentRoomId);
        bool started = networkManager.StartHost();
        if(started&&!StartRoomDirectory(listenPort)){Shutdown();return false;}
        if(started)InitializeServerReplayArchive();
        if (!started)
        {
            connectedToLanHost = false;
            Shutdown();
        }
        SetStatus(started
            ? $"局域网主机正在监听 UDP {listenPort}，房间 {currentRoomId}。"
            : "无法启动局域网主机。", started ? "host-listening" : null);
        return started;
    }

    public bool Connect(
        string address,
        ushort port,
        string displayName,
        string profileId = null,
        string roomId = null,
        OnlineRoomConfig roomConfig = null,
        string roomAction = null)
    {
        if (!OnlineMessageGuard.ValidateDisplayName(displayName, out string nameError)) { SetStatus(nameError); return false; }
        requestedRoomAction=roomAction;
        pendingLobbyDisconnect = false;
        pendingLobbyDisconnectReason = null;
        connectedToLanHost = false;
        if (!reconnectingMatch) ClearLobbyState();
        if (string.IsNullOrWhiteSpace(address)) address = "127.0.0.1";
        currentProfileId = OnlineClientProfileStore.NormalizeId(
            string.IsNullOrWhiteSpace(profileId) ? OnlineClientProfileStore.ResolveCurrentProfileId() : profileId);
        OnlineClientProfile stored = OnlineClientProfileStore.Load(currentProfileId);
        currentRoomId = OnlineRoomRegistry.NormalizeRoomId(string.IsNullOrWhiteSpace(roomId) ? stored.roomId : roomId);
        requestedRoomConfig = CloneRoomConfig(roomConfig);
        localManifest = OnlineContentManifest.Build();
        if (!CreateNetworkManager(address.Trim(), port == 0 ? (ushort)DefaultPort : port, false)) return false;
        RegisterNetworkCallbacks();
        OnlineClientProfileStore.SaveConnection(currentProfileId, address, port, displayName, currentRoomId);
        bool started = networkManager.StartClient();
        if (started)
        {
            nextReconnectAttemptAt = Time.realtimeSinceStartupAsDouble + ReconnectRetrySeconds;
            if (!reconnectingMatch) lobbyConnectDeadline = Time.realtimeSinceStartupAsDouble + 6d;
        }
        else Shutdown();
        SetStatus(started ? $"正在连接 {address}:{port}，房间 {currentRoomId}…" : "无法启动网络客户端。");
        return started;
    }

    public void Disconnect()
    {
        if(LocalSeat>0 && (!HasLimitedSeat || IsHost ||
            LobbyState?.tableSeat <= 0 && LobbyState?.players?.Any(p => p.seat != LocalSeat && p.connected && !p.isAi) != true))
            OnlineClientProfileStore.SaveReconnectToken(currentProfileId,string.Empty,currentRoomId);
        lobbyConnectDeadline = 0;
        pendingLobbyDisconnect = false;
        pendingLobbyDisconnectReason = null;
        Shutdown();
        OnlinePlayerContext.Reset();
        LocalSeat = 0;
        localPlayerCapacity = 2;
        IsInMatch = false;
        reconnectingMatch = false;
        automaticReconnectEnabled = false;
        connectedToLanHost = false;
        clientReconnectWindow.Reset();
        ClearLobbyState();
        SetInteractionConnected(false);
        ConnectionChanged?.Invoke(false);
        SetStatus("已断开连接。");
    }

    public void SubmitDeck(DeckDefinition deck)
    {
        if (HasJoinedLobby && deck != null) {
            clientRegisteredDeck=CloneDeck(deck);
            SendToServer(OnlineProtocol.SubmitDeck, new OnlineDeckMessage { deck = CloneDeck(deck) });
        }
    }

    private void SendAvatar()
    {
        if(HasJoinedLobby&&!IsLocalAiMatch)SendToServer(OnlineProtocol.SetAvatar,new OnlineAvatarMessage{avatarId=GamePreferences.AvatarId});
    }

    public void SetReady(bool ready)
    {
        if (HasJoinedLobby) SendToServer(OnlineProtocol.SetReady, new OnlineReadyMessage { ready = ready });
    }

    public void RequestStartMatch()
    {
        if (HasJoinedLobby && !IsInMatch)
            SendToServer(OnlineProtocol.RequestStartMatch, new OnlineReadyMessage { ready = true });
    }

    public void Concede()
    {
        if(localAiSession!=null){SubmitLocalAiChoice(-1,null,true);return;}
        if (IsSpectator || !IsConnected || !IsInMatch || !actionGate.CanSubmit) return;
        long requestId = nextRequestId++;
        if (!actionGate.TryBeginSubmit(requestId, Time.realtimeSinceStartupAsDouble, ActionTimeoutSeconds)) return;
        SendToServer(OnlineProtocol.SubmitAction, new OnlineActionMessage {
            matchId = matchId,
            requestId = requestId,
            action = new GameAction { type = GameActionType.Concede, playerId = LocalSeat }
        });
        NotifyInteractionStateChanged();
    }

    public void ChoosePlayDraw(bool playFirst)
    {
        if (HasJoinedLobby && LobbyState.playDrawChooserSeat == LocalSeat)
            SendToServer(OnlineProtocol.ChoosePlayDraw, new OnlinePlayDrawMessage { firstPlayerSeat = playFirst ? LocalSeat : 3 - LocalSeat });
    }

    public void SetOpeningSeat(int seat)
    {
        if (HasJoinedLobby && LobbyState.supportsOpeningSeat && !IsSpectator && LobbyState.hostSeat == LocalSeat)
            SendToServer(OnlineProtocol.SetOpeningSeat, new OnlinePlayDrawMessage { firstPlayerSeat = seat });
    }

    private bool CreateNetworkManager(string address, ushort port, bool server)
    {
        bool currentManagerListening = networkManager != null && networkManager.IsListening;
        bool shutdownInProgress = IsManagerShutdownInProgress(shuttingDownManager);
        if (!CanCreateNetworkManager(currentManagerListening, shutdownInProgress))
        {
            SetStatus(shutdownInProgress ? "正在退出上一个房间，请稍候。" : "网络已经在运行。");
            return false;
        }
        if (networkManager != null)
        {
            // 上一次会话的 NetworkManager 已 Shutdown（甚至关闭中）：复用会对已释放的
            // transport 调 StartClient 并抛 ObjectDisposedException，必须销毁重建
            networkManager.OnClientConnectedCallback -= OnClientConnected;
            networkManager.OnClientDisconnectCallback -= OnClientDisconnected;
            Destroy(networkManager.gameObject);
            networkManager = null;
            transport = null;
        }
        if (shuttingDownManager != null)
        {
            if (shuttingDownManager.gameObject != null) Destroy(shuttingDownManager.gameObject);
            shuttingDownManager = null;
        }
        // Registration belongs to the manager instance, including automatic reconnects.
        handlersRegistered = false;
        GameObject managerObject = new GameObject("MTGBNetworkManager");
        transport = managerObject.AddComponent<UnityTransport>();
        transport.MaxPacketQueueSize = TransportPacketQueueCapacity;
        networkManager = managerObject.AddComponent<NetworkManager>();
        if (Application.isPlaying) DontDestroyOnLoad(managerObject);
        networkManager.NetworkConfig = new NetworkConfig
        {
            NetworkTransport = transport,
            EnableSceneManagement = false,
            ConnectionApproval = false
        };
        var listenAddress = LoopbackServer ? "127.0.0.1" : "0.0.0.0";
        transport.SetConnectionData(address, port, server ? listenAddress : null);
        return true;
    }

    private static bool CanCreateNetworkManager(bool currentManagerListening, bool shutdownInProgress)
    {
        return !currentManagerListening && !shutdownInProgress;
    }

    private static bool IsManagerShutdownInProgress(NetworkManager manager)
    {
        if (manager == null) return false;
        try { return manager.ShutdownInProgress; }
        catch { return false; }
    }

    private void RegisterNetworkCallbacks()
    {
        if (handlersRegistered || networkManager == null) return;
        handlersRegistered = true;
        networkManager.OnClientConnectedCallback += OnClientConnected;
        networkManager.OnClientDisconnectCallback += OnClientDisconnected;
    }

    private void RegisterMessageHandler()
    {
        networkManager.CustomMessagingManager.UnregisterNamedMessageHandler(OnlineProtocol.MessageName);
        networkManager.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.MessageName, HandleMessage);
        var messages=networkManager.CustomMessagingManager;
        messages.UnregisterNamedMessageHandler(OnlineProtocol.ReplayBlock);
        messages.UnregisterNamedMessageHandler(OnlineProtocol.ReplayAck);
        if(IsClient)messages.RegisterNamedMessageHandler(OnlineProtocol.ReplayBlock, ReceiveReplayBlock);
        if(IsServer)messages.RegisterNamedMessageHandler(OnlineProtocol.ReplayAck, ReceiveReplayAck);
    }

    private void OnClientConnected(ulong clientId)
    {
        RegisterMessageHandler();
        if (IsServer)
        {
            messageGuard.Touch(clientId, Time.realtimeSinceStartupAsDouble);
            SetStatus($"客户端 {clientId} 已连接，等待身份验证。", "client-authenticating");
        }
        if (!IsClient || clientId != networkManager.LocalClientId) return;
        automaticReconnectEnabled = false;
        SetInteractionConnected(true);
        ConnectionChanged?.Invoke(true);
        SendHello();
    }

    private void SendHello()
    {
        SendToServer(OnlineProtocol.Hello, BuildHelloMessage());
    }

    private OnlineHelloMessage BuildHelloMessage()
    {
        OnlineClientProfile profile = OnlineClientProfileStore.Load(currentProfileId);
        return new OnlineHelloMessage
        {
            supportsStateDelta = true, supportsReplayDownload = true, supportsSeriesReplay=true,
            supportsDraftAbilities=true, supportsPublicTable=true, supportsDraftAgendas=true, supportsConspiracyTables=true,
            displayName = NormalizeDisplayName(profile.displayName),
            avatarId = GamePreferences.AvatarId,
            roomAction=reconnectingMatch?"join":requestedRoomAction,
            reconnectToken = reconnectingMatch || requestedRoomAction!="create"&&requestedRoomAction!="spectate"
                ? OnlineClientProfileStore.GetReconnectToken(currentProfileId,profile.address,profile.port,currentRoomId) : string.Empty,
            roomId = currentRoomId,
            supportsFourSeats = true,
            supportsCommanderEvents = true,
            supportsVariantNoBanlist = true, supportsExpandedSealed = true,
            supportsDraftPod=true, supportsRochesterDraft=true, supportsOmniscienceDraft=true, supportsCubePools=true, supportsMixedDraft=true, supportsDraft=true, supportsSealedRecipes=true, supportsSealed=true, supportsTableVariants=true, supportsNauctis = true, supportsSeriesParties = true, supportsQuestParties=true,
            manifest = localManifest,
            supportsCommanderDraft = true, supportsDraftTables = true, supportsCommanderSeats = true,
            supportsChat = true,
            requestedRoomConfig = CloneRoomConfig(requestedRoomConfig)
        };
    }

    private void OnClientDisconnected(ulong clientId)
    {
        if (IsServer)
        {
            DropReplayClient(clientId);
            messageGuard.Remove(clientId);
            outgoingViews.Remove(clientId);
            if (!clientLocations.TryGetValue(clientId, out ClientLocation location)) return;
            clientLocations.Remove(clientId);
            if (!roomRegistry.TryGet(location.roomId, out OnlineRoomState room)
                || !room.members.TryGetValue(location.seat, out OnlineRoomMember member)) return;
            if (!member.IsSpectator) CancelStart(room);
            member.connected = false;
            member.sceneReady = member.syncConfirmationPending = false;
            FlushSceneConfirmations(room);
            member.disconnectedAt = Time.realtimeSinceStartupAsDouble;
            if (room.RetainsPlayers)
            {
                member.reconnectWindow.Begin(member.disconnectedAt);
            SetRoomStatus(room, $"玩家 {member.seat} 断线，保留席位 {ReconnectGraceSeconds:0} 秒。");
            }
            else
            {
                ReleaseLobbySeat(room, member);
                if (room.pod!=null) DisconnectPodSeat(room,member);
                roomRegistry.RemoveIfEmpty(room.roomId);
            }
            BroadcastLobby(room);
            RefreshServerMatchFlag();
            return;
        }
        if (networkManager == null || clientId != networkManager.LocalClientId) return;
        ChangeChatChannel(null);
        SetInteractionConnected(false);
        ConnectionChanged?.Invoke(false);
        if (IsInMatch || IsCompeting)
        {
            reconnectingMatch = true;
            automaticReconnectEnabled = true;
            if (!clientReconnectWindow.IsActive) clientReconnectWindow.Begin(Time.realtimeSinceStartupAsDouble);
            nextReconnectAttemptAt = Time.realtimeSinceStartupAsDouble + 0.5d;
            SetStatus($"连接中断，将在 {ReconnectGraceSeconds:0} 秒内自动重连。");
        }
        else
        {
            if (!HasLimitedSeat || connectedToLanHost && networkManager.DisconnectReason == LanRoomDissolved)
                OnlineClientProfileStore.SaveReconnectToken(currentProfileId, string.Empty, currentRoomId);
            HandleLobbyConnectionLost();
        }
    }

    private void HandleLobbyConnectionLost()
    {
        bool lanRoomClosed = connectedToLanHost;
        string rejectionReason = pendingLobbyDisconnectReason;
        string disconnectReason = !string.IsNullOrWhiteSpace(rejectionReason)
            ? rejectionReason
            : lanRoomClosed ? "局域网房主已退出，房间已解散。" : "连接已中断。";
        connectedToLanHost = false;
        LocalSeat = 0;
        localPlayerCapacity = 2;
        OnlinePlayerContext.Reset();
        ClearLobbyState();
        SetStatus(disconnectReason);
        if (ShouldFinalizeLobbyTransport(networkManager != null, IsInMatch))
        {
            // NGO 的远端断开回调不会替客户端销毁本地 NetworkManager。
            // 下一帧完成本地 Shutdown，否则 UI 会永久停在 IsOnline/“正在连接”状态。
            pendingLobbyDisconnect = true;
            pendingLobbyDisconnectReason = disconnectReason;
        }
    }

    private static bool ShouldFinalizeLobbyTransport(bool hasNetworkManager, bool isInMatch)
    {
        return hasNetworkManager && !isInMatch;
    }

    private void HandleMessage(ulong senderClientId, FastBufferReader reader)
    {
        if (IsServer && !IsHost && reader.Length > OnlineMessageGuard.MaxEnvelopeCharacters * 4)
        {
            RejectClient(senderClientId, "message-too-large", "消息大小超过限制。");
            return;
        }
        string json;
        try
        {
            reader.ReadValueSafe(out json);
        }
        catch (Exception)
        {
            if (IsServer) RejectClient(senderClientId, "malformed-message", "消息编码非法。");
            else SetStatus("收到无法解析的网络消息。");
            return;
        }
        OnlineEnvelope envelope;
        try { envelope = JsonUtility.FromJson<OnlineEnvelope>(json); }
        catch { envelope = null; }
        if (envelope == null || envelope.version != OnlineProtocol.Version)
        {
            if (IsServer)
            {
                // v23 discards an error sent in a v24 envelope. Only the
                // rejection may use its envelope, never a welcome or state.
                RejectClient(senderClientId, "protocol-mismatch", OnlineProtocol.UpdateRequired,
                    envelope?.version == 23 ? 23 : OnlineProtocol.Version);
            }
            else
            {
                const string reason = "服务器协议版本不兼容，请确认客户端与服务器均已更新。";
                SetStatus(reason, "protocol-mismatch");
                if (!IsInMatch && !HasJoinedLobby)
                {
                    pendingLobbyDisconnect = true;
                    pendingLobbyDisconnectReason = reason;
                }
            }
            return;
        }
        bool serverBound = IsServerBoundMessage(envelope.type);
        if (IsServer && serverBound)
        {
            if (!messageGuard.TryAccept(senderClientId, json?.Length ?? 0,
                    Time.realtimeSinceStartupAsDouble, out string guardError))
            {
                RejectClient(senderClientId, "message-rejected", guardError);
                return;
            }
            try { OnlineEnvelopeCodec.Decode(envelope); }
            catch (Exception) { RejectClient(senderClientId, "malformed-message", "消息编码非法。"); return; }
            HandleServerMessage(senderClientId, envelope);
            return;
        }
        if (IsClient && !serverBound && senderClientId == NetworkManager.ServerClientId)
        {
            try { OnlineEnvelopeCodec.Decode(envelope); }
            catch (Exception) { SetStatus("收到无法解析的网络消息。"); return; }
            HandleClientMessage(envelope);
            return;
        }
        if (IsServer) RejectClient(senderClientId, "unknown-message", "未知的协议消息。");
    }

    private static bool IsServerBoundMessage(string type)
    {
        switch (type)
        {
            case OnlineProtocol.RequestReplaySeries:
            case OnlineProtocol.RequestReplay:
            case OnlineProtocol.SendChat:
            case OnlineProtocol.Hello:
            case OnlineProtocol.DraftTable:
            case OnlineProtocol.DraftPick:
            case OnlineProtocol.DraftPreview:
            case OnlineProtocol.AdjustDraftSeats:
            case OnlineProtocol.SubmitDeck:
            case OnlineProtocol.ConfigureAi:
            case OnlineProtocol.SetOpeningSeat:
            case OnlineProtocol.SetSpectator:
            case OnlineProtocol.SetAvatar:
            case OnlineProtocol.SetReady:
            case OnlineProtocol.RequestStartMatch:
            case OnlineProtocol.ChoosePlayDraw:
            case OnlineProtocol.SceneReady:
            case OnlineProtocol.SubmitAction:
            case OnlineProtocol.HashReport:
            case OnlineProtocol.RequestResync:
            case OnlineProtocol.Concede:
            case OnlineProtocol.LeaveReview:
            case OnlineProtocol.Heartbeat:
                return true;
            default:
                return false;
        }
    }

    private void HandleServerMessage(ulong clientId, OnlineEnvelope envelope)
    {
        switch (envelope.type)
        {
            case OnlineProtocol.RequestReplaySeries: RequestReplaySeries(clientId, Deserialize<OnlineReplayRequest>(envelope)?.ticket); break;
            case OnlineProtocol.RequestReplay: RequestReplay(clientId, Deserialize<OnlineReplayRequest>(envelope)); break;
            case OnlineProtocol.SendChat: HandleRoomChat(clientId, Deserialize<OnlineChatMessage>(envelope)); break;
            case OnlineProtocol.Hello: HandleHello(clientId, Deserialize<OnlineHelloMessage>(envelope)); break;
            case OnlineProtocol.DraftTable: HandleDraftTable(clientId,Deserialize<DraftTableCommand>(envelope)); break;
            case OnlineProtocol.DraftPick: HandleDraftPick(clientId,Deserialize<DraftChoice>(envelope)); break;
            case OnlineProtocol.DraftPreview: HandleDraftPreview(clientId,Deserialize<DraftChoice>(envelope)); break;
            case OnlineProtocol.AdjustDraftSeats: HandleDraftSeats(clientId,Deserialize<DraftSeatChange>(envelope)); break;
            case OnlineProtocol.SubmitDeck: HandleDeck(clientId, Deserialize<OnlineDeckMessage>(envelope)); break;
            case OnlineProtocol.ConfigureAi: HandleConfigureAi(clientId, Deserialize<OnlineAiMessage>(envelope)); break;
            case OnlineProtocol.SetOpeningSeat: HandleOpeningSeat(clientId, Deserialize<OnlinePlayDrawMessage>(envelope)); break;
            case OnlineProtocol.SetSpectator: HandleSpectator(clientId, Deserialize<OnlineReadyMessage>(envelope)); break;
            case OnlineProtocol.SetReady: HandleReady(clientId, Deserialize<OnlineReadyMessage>(envelope)); break;
            case OnlineProtocol.SetAvatar:
                var avatar=Deserialize<OnlineAvatarMessage>(envelope)?.avatarId;
                if(PlayerAvatarGraphic.Valid(avatar)&&TryGetMember(clientId,out var avatarRoom,out var player)&&player.avatarId!=avatar){
                    player.avatarId=avatar;
                    BroadcastLobby(avatarRoom);
                }
                break;
            case OnlineProtocol.RequestStartMatch: HandleStartMatchRequest(clientId); break;
            case OnlineProtocol.ChoosePlayDraw: HandlePlayDraw(clientId, Deserialize<OnlinePlayDrawMessage>(envelope)); break;
            case OnlineProtocol.SceneReady: HandleSceneReady(clientId, Deserialize<OnlineSceneReadyMessage>(envelope)); break;
            case OnlineProtocol.SubmitAction: HandleSubmittedAction(clientId, Deserialize<OnlineActionMessage>(envelope)); break;
            case OnlineProtocol.HashReport: HandleHashReport(clientId, Deserialize<OnlineHashReportMessage>(envelope)); break;
            case OnlineProtocol.RequestResync: HandleResyncRequest(clientId); break;
            case OnlineProtocol.Concede: HandleConcede(clientId); break;
            case OnlineProtocol.LeaveReview:
                RemoveUnclaimedReplay(clientId);
                HandleReviewExit(clientId);
                break;
            case OnlineProtocol.Heartbeat:
                Send(clientId, OnlineProtocol.HeartbeatAck, Deserialize<OnlineHeartbeatMessage>(envelope));
                break;
            default: RejectClient(clientId, "unknown-message", "未知的协议消息。"); break;
        }
    }

    private void HandleClientMessage(OnlineEnvelope envelope)
    {
#if UNITY_EDITOR || DEVELOPMENT_BUILD
        if(ValidationDropClientEnvelope?.Invoke(this,envelope)==true)return;
#endif
        if (OnlineStateStreamBoundary(envelope.type)) incomingView.Reset();
        switch (envelope.type)
        {
            case OnlineProtocol.RoomChat: ReceiveRoomChat(Deserialize<OnlineChatMessage>(envelope)); break;
            case OnlineProtocol.DraftHand: ReceiveDraft(Deserialize<PrivateDraftUpdate>(envelope)); break;
            case OnlineProtocol.Welcome: HandleWelcome(Deserialize<OnlineWelcomeMessage>(envelope)); break;
            case OnlineProtocol.ReplaySeries: QueueSeriesPrompt(Deserialize<OnlineReplaySeries>(envelope));break;
            case OnlineProtocol.ReplayDeferred:
                var deferred=Deserialize<OnlineReplayRequest>(envelope)?.matchId;
                if(deferred!=null && expectedReplays.Contains(deferred))replayReceiveDeadlines.Remove(deferred);
                break;
            case OnlineProtocol.ReplayUnavailable:
                var unavailable=Deserialize<OnlineReplayRequest>(envelope)?.matchId;
                if(unavailable!=null && expectedReplays.Contains(unavailable))FailReplay(unavailable,"录像生成失败");
                break;
            case OnlineProtocol.ReplayChunk: ReceiveReplay(Deserialize<OnlineReplayChunk>(envelope)); break;
            case OnlineProtocol.Lobby:
                LobbyState = Deserialize<OnlineLobbyState>(envelope);
                ChangeChatChannel(LobbyState?.chatChannel);
                // A join/reconnect may not know the recipe until the first lobby update.
                if (!serverDraftAgendas && NeedsDraftAgendas(LobbyState?.config)) {
                    Disconnect(); SetStatus("服务器需要更新才能使用诡局牌。"); return;
                }
                if (!serverDraftAbilities && LimitedDraft.NeedsDraftAbilities(LobbyState?.config?.formatId,LobbyState?.config?.sealedBoosters)) {
                    Disconnect(); SetStatus("服务器需要更新才能使用轮抓异能。"); return;
                }
                if(LobbyState.pod?.seat>0 || LobbyState.tableSeat>0) {
                    LocalSeat=LobbyState.tableSeat>0 ? LobbyState.tableSeat : LobbyState.pod.seat;
                    localPlayerCapacity=LobbyState.config.PlayerCapacity;
                    OnlinePlayerContext.SetLocalPlayer(IsSpectator || LocalSeat>5 ? 1 : LocalSeat);
                }
                if(leavingDraftWatch && LobbyState.pod?.seat>0) {
                    leavingDraftWatch=false;
                    IsInMatch=false;
                    matchId=string.Empty;
                    ClearEndReview();
                    DuelView=null;
                    actionGate.SetConnected(false);
                    UnityEngine.SceneManagement.SceneManager.LoadScene(MainSceneName);
                }
                ObserveAiLobby(LobbyState);
                if(EndReview!=null&&LobbyState?.series!=null)EndReview.series=CloneSeriesState(LobbyState.series);
                if(!string.IsNullOrEmpty(LobbyState?.series?.completionReason))SetStatus(LobbyState.series.completionReason);
                LobbyChanged?.Invoke(LobbyState);
                if(HasJoinedLobby && LobbyState.playDrawChooserSeat>0){IsPreparingMatch=true;BattlefieldController.Open(this);}
                else if(IsPreparingMatch && (LobbyState?.players?.Count(p=>p.seat<=localPlayerCapacity&&p.connected&&p.ready)??0)<localPlayerCapacity)IsPreparingMatch=false;
                break;
            case OnlineProtocol.StartMatch: BeginClientMatch(Deserialize<OnlineStartMatchMessage>(envelope)); break;
            case OnlineProtocol.StateDelta:
            case OnlineProtocol.StateUpdate: ReceiveState(envelope); break;
            case OnlineProtocol.ActionRejected:
                OnlineErrorMessage rejected = Deserialize<OnlineErrorMessage>(envelope);
                actionGate.CompleteSubmit(rejected?.requestId ?? 0);
                NotifyInteractionStateChanged();
                SetStatus(rejected?.message ?? "服务器拒绝了操作。");
                break;
            case OnlineProtocol.ResyncState: ApplyResyncView(Deserialize<OnlineResyncMessage>(envelope)); break;
            case OnlineProtocol.SyncConfirmed:
                reconnectingMatch = false;
                clientReconnectWindow.Reset();
                actionGate.CompleteResync();
                NotifyInteractionStateChanged();
                SetStatus("权威状态同步完成。");
                break;
            case OnlineProtocol.MatchEnded:
                OnlineMatchEndedMessage ended = Deserialize<OnlineMatchEndedMessage>(envelope);
                if(ended?.ownDeck!=null)clientRegisteredDeck=CloneDeck(ended.ownDeck);
                if (!IsSpectator && ended != null && !ended.aborted && !ended.replayOnDemand && (ended.series?.bestOf??1)<=1) ExpectReplay(ended.matchId);
                IsInMatch = false;
                reconnectingMatch = false;
                automaticReconnectEnabled = false;
                clientReconnectWindow.Reset();
                matchId = string.Empty;
                DuelView = ended?.finalView ?? DuelView;
                BeginEndReview(ended);
                if (ended?.series != null)
                {
                    if (LobbyState == null) LobbyState = new OnlineLobbyState { roomId = currentRoomId };
                    LobbyState.series = CloneSeriesState(ended.series);
                }
                // This ends one game, not the authenticated room membership.
                // The same credential also covers sideboarding and a later series.
                actionGate.SetConnected(false);
                NotifyInteractionStateChanged();
                MatchEnded?.Invoke(ended);
                SetStatus(ended?.reason ?? "对局结束。");
                if(IsSpectator&&ended?.finalView!=null&&!BattlefieldController.IsBattlefieldSceneActive)BattlefieldController.Open(this);
                break;
            case OnlineProtocol.Error:
                OnlineErrorMessage protocolError = Deserialize<OnlineErrorMessage>(envelope);
                if (protocolError?.code == OnlineProtocol.ReconnectRejected
                    || protocolError?.code == "reconnect-rejected")
                {
                    OnlineClientProfileStore.SaveReconnectToken(currentProfileId, string.Empty, currentRoomId);
                    reconnectingMatch = false;
                    automaticReconnectEnabled = false;
                    IsInMatch = false;
                    ClearLobbyState();
                }
                SetStatus(protocolError?.message ?? "网络协议错误。", protocolError?.code);
                if (ShouldResetLobbyConnectionOnError(IsServer, IsInMatch, HasJoinedLobby, protocolError))
                {
                    // 加入被拒（房间已满等）时立即复位，否则 UI 卡在连接态且无法重试
                    pendingLobbyDisconnect = true;
                    pendingLobbyDisconnectReason = protocolError.message;
                }
                break;
            case OnlineProtocol.HeartbeatAck: break;
        }
    }

    private static bool ShouldResetLobbyConnectionOnError(
        bool isServer,
        bool isInMatch,
        bool hasJoinedLobby,
        OnlineErrorMessage error)
    {
        return !isInMatch && !isServer && !hasJoinedLobby && error != null;
    }

    private void HandleWelcome(OnlineWelcomeMessage welcome)
    {
        if (welcome == null) return;
        serverDraftAbilities=welcome.supportsDraftAbilities;
        serverDraftAgendas=welcome.supportsDraftAgendas && welcome.supportsConspiracyTables;
        if (requestedRoomAction == "create" &&
            (!welcome.supportsPublicTable && !string.IsNullOrEmpty(requestedRoomConfig?.publicTable) ||
             !serverDraftAgendas && NeedsDraftAgendas(requestedRoomConfig))) {
            Disconnect(); SetStatus("此玩法需要更新服务器。"); return;
        }
        if (!serverDraftAbilities && requestedRoomAction=="create" &&
            LimitedDraft.NeedsDraftAbilities(requestedRoomConfig?.formatId,requestedRoomConfig?.sealedBoosters)) {
            Disconnect(); SetStatus("服务器需要更新才能使用轮抓异能。"); return;
        }
        if (localManifest != null && !localManifest.IsCompatibleWith(welcome.manifest, out string error))
        {
            SetStatus(error);
            Disconnect();
            return;
        }
        if (requestedRoomConfig?.draftPod != true && requestedRoomConfig?.PlayerCapacity > 2 && requestedRoomAction == "create" && welcome.playerCapacity != requestedRoomConfig.PlayerCapacity)
        {
            Disconnect();
            SetStatus("服务器不支持所选的房间人数，请更新服务器。");
            return;
        }
        if (requestedRoomAction == "create" && requestedRoomConfig?.formatId is ("duelcommander" or "brawl")
            && requestedRoomConfig.noCommanderBanlist && !welcome.supportsVariantNoBanlist) {
            Disconnect(); SetStatus("服务器需要更新才能建立双人指挥官 N/A 房间。"); return;
        }
        if (!welcome.supportsDraftTables && requestedRoomAction=="create" && requestedRoomConfig?.draftPod==true &&
            !requestedRoomConfig.draftDoublePick && !LimitedDraft.IsRochester(requestedRoomConfig.formatId) &&
            requestedRoomConfig.draftSeats is >=4 and <8) {
            Disconnect(); SetStatus("自选人数轮抓需要新版服务器。"); return;
        }
        if ((!welcome.supportsCommanderDraft || !welcome.supportsDraftTables) && (welcome.roomFormat == LimitedDraft.Commander ||
            requestedRoomAction == "create" && requestedRoomConfig?.formatId == LimitedDraft.Commander)) {
            Disconnect(); SetStatus("指挥官轮抓需要新版服务器。"); return;
        }
        if (!welcome.supportsRochesterDraft && (LimitedDraft.IsRochester(welcome.roomFormat) ||
            requestedRoomAction == "create" && LimitedDraft.IsRochester(requestedRoomConfig?.formatId))) {
            Disconnect(); SetStatus("罗彻斯特轮抽房间需要更新服务器。"); return;
        }
        if (requestedRoomAction == "create" && requestedRoomConfig?.formatId == LimitedDraft.Omniscience && !welcome.supportsOmniscienceDraft) {
            Disconnect(); SetStatus("建立全知全能轮抓房间需要更新服务器。"); return;
        }
        if (requestedRoomAction == "create" && SealedPool.Supports(requestedRoomConfig?.formatId) && (!welcome.supportsSealed || requestedRoomConfig.formatId == SealedPool.FormatId && !welcome.supportsSealedRecipes
            || SealedPool.UsesNewProducts(requestedRoomConfig.sealedBoosters) && !welcome.supportsExpandedSealed)) {
            Disconnect(); SetStatus("服务器需要更新才能建立现开房间。"); return;
        }
        // JsonUtility can reconstruct an absent nested object as an empty SealedPool.
        var receivedPool = welcome.sealedPool;
        string roomFormat = !string.IsNullOrEmpty(welcome.roomFormat) ? welcome.roomFormat :
            requestedRoomAction == "create" ? requestedRoomConfig?.formatId : receivedPool?.format;
        // A reconnecting host rejoins the child battle as a player, but keeps
        // the original draft pool and registration for their return to the pod.
        string poolFormat = welcome.resumingMatch && roomFormat=="commander" && receivedPool?.format==LimitedDraft.Commander
            ? LimitedDraft.Commander : roomFormat;
        bool drafting = LimitedDraft.IsDraft(poolFormat);
        if (requestedRoomAction == "create" && LimitedDraft.IsDraft(requestedRoomConfig?.formatId)
            && poolFormat != requestedRoomConfig.formatId) {
            Disconnect(); SetStatus("服务器需要更新才能建立所选的轮抓房间。"); return;
        }
        if (drafting && (!welcome.supportsDraft || requestedRoomConfig?.draftPod==true && !welcome.supportsDraftPod)) { Disconnect(); SetStatus("此轮抓房间需要新版服务器。"); return; }
        bool expectsPool = (!drafting || receivedPool?.opened?.Length > 0) && welcome.seat <= welcome.playerCapacity && SealedPool.Supports(poolFormat);
        LocalSealedPool = expectsPool ? receivedPool : null;
        if (expectsPool && (receivedPool == null || receivedPool.format != poolFormat || !receivedPool.HasValidPackList())) {
            Disconnect();
            SetStatus("收到的现开牌池与补充包配置不符，请重新连接房间。");
            return;
        }
        if (drafting || LocalSealedPool != null || welcome.seat > welcome.playerCapacity) clientRegisteredDeck = null;
        localPlayerCapacity = drafting && LimitedDraft.ValidSeats(welcome.playerCapacity) ? welcome.playerCapacity : welcome.playerCapacity is >=3 and <=5 ? welcome.playerCapacity : 2;
        if(requestedRoomAction=="create" && (requestedRoomConfig?.twoHeadedGiant==true || requestedRoomConfig?.planechase==true) && !welcome.supportsTableVariants) { Disconnect(); SetStatus("服务器需要更新才能开启所选玩法。"); return; }
        if(requestedRoomAction=="create" && requestedRoomConfig?.UsesCommanderEventSettings==true && (!welcome.supportsCommanderEvents || (OnlineRoomConfig.IsSeriesParty(requestedRoomConfig.commanderEvent) && !welcome.supportsSeriesParties) || (OnlineRoomConfig.IsQuestParty(requestedRoomConfig.commanderEvent) && !welcome.supportsQuestParties) ||
            (requestedRoomConfig.commanderEvent==OnlineRoomConfig.Nauctis && !welcome.supportsNauctis))) {
            Disconnect();
            SetStatus("此服务器需更新才能建立所选的指挥官房间。");
            return;
        }
        LocalSeat = welcome.seat;
        // A restarted client must continue this authenticated member's sequence.
        // The server keeps its replay/duplicate guard across connections and games.
        if(welcome.lastRequestId<long.MaxValue)nextRequestId=Math.Max(nextRequestId,welcome.lastRequestId+1);
        if(welcome.ownDeck!=null&&!IsSpectator)clientRegisteredDeck=CloneDeck(welcome.ownDeck);
        connectedToLanHost = welcome.lanHosted;
        currentRoomId = OnlineRoomRegistry.NormalizeRoomId(welcome.roomId);
        OnlinePlayerContext.SetLocalPlayer(IsSpectator || LocalSeat>5 ? 1 : LocalSeat);
        if (!string.IsNullOrEmpty(welcome.reconnectToken))
            OnlineClientProfileStore.SaveReconnectToken(currentProfileId, welcome.reconnectToken, currentRoomId);
        if (welcome.supportsReplayRecovery)RecoverPendingReplays();
        if (welcome.supportsSeriesReplay)RecoverPendingSeries();
        if (welcome.resumingMatch)
        {
            reconnectingMatch = true;
            actionGate.BeginResync();
            NotifyInteractionStateChanged();
        }
        else {
            reconnectingMatch=false;automaticReconnectEnabled=false;clientReconnectWindow.Reset();
        }
        SetStatus(IsSpectator ? $"已加入房间 {currentRoomId} 的观战席。" : $"已作为玩家 {LocalSeat} 加入房间 {currentRoomId}。", "room-joined");
    }

    private void HandleHello(ulong clientId, OnlineHelloMessage hello)
    {
        if (clientLocations.ContainsKey(clientId))
        {
            RejectClient(clientId, "duplicate-hello", "连接已经完成身份验证。");
            return;
        }
        if (!OnlineMessageGuard.ValidateHello(hello, out string validationError))
        {
            RejectClient(clientId, "invalid-hello", validationError);
            return;
        }
        if (!localManifest.IsCompatibleWith(hello.manifest, out string manifestError))
        {
            RejectClient(clientId, "protocol-mismatch", manifestError);
            return;
        }
        if(hello.supportsReplayDownload) replayClients.Add(clientId);
        if(hello.supportsReplayDownload && hello.supportsSeriesReplay)seriesClients.Add(clientId);
        bool roomExisted = roomRegistry.TryGet(hello.roomId, out _);
        if(string.IsNullOrEmpty(hello.reconnectToken) && ((hello.roomAction=="create"&&roomExisted)||((hello.roomAction=="join"||hello.roomAction=="spectate")&&!roomExisted))) {
            RejectClient(clientId,"room-unavailable",roomExisted?"此房间名称已存在，请换一个名称。":"房间已关闭，请刷新列表。");return;
        }
        if (!roomExisted && !string.IsNullOrWhiteSpace(hello.reconnectToken))
        {
            RejectClient(clientId, "reconnect-rejected", "重连房间不存在或令牌已失效。");
            return;
        }
        if (!roomExisted && hello.requestedRoomConfig is {formatId:"commander"} setup &&
            setup.commanderTableSize is not (0 or 4) &&
            (setup.commanderTableSize is not (3 or 5) || !setup.AllowsCommanderSize)) {
            RejectClient(clientId,"room-settings","普通指挥官支持 3～5 人，附加玩法需使用四人桌。"); return;
        }
        if (!roomExisted && hello.requestedRoomConfig?.formatId==LimitedDraft.Commander &&
            !CommanderDraft.ValidSeats(hello.requestedRoomConfig.draftSeats)) {
            RejectClient(clientId,"draft-settings","指挥官轮抓请选择 4～8 个席位。"); return;
        }
        if (!roomExisted && LimitedDraft.IsDraft(hello.requestedRoomConfig?.formatId) &&
            (!hello.supportsDraft || !LimitedDraft.ValidProduct(hello.requestedRoomConfig.formatId,hello.requestedRoomConfig.sealedBoosters))) {
            RejectClient(clientId,"draft-settings","轮抓需要支持抓牌的客户端和有效的牌池。"); return;
        }
        if (!roomExisted && hello.requestedRoomConfig?.formatId == SealedPool.FormatId &&
            !SealedPool.ValidRecipe(hello.requestedRoomConfig.sealedBoosters)) {
            RejectClient(clientId, "sealed-pool", "现开房间需要恰好六个受支持的补充包。"); return;
        }
        if (!roomRegistry.TryGetOrCreate(hello.roomId, out OnlineRoomState room, out string roomError))
        {
            RejectClient(clientId, "room-error", roomError);
            return;
        }
        if (!roomExisted)
        {
            room.config = SanitizeRoomConfig(hello.requestedRoomConfig);
            room.config.skipDeckCheck = !SealedPool.Supports(room.config.formatId) && networkManager.IsHost && hello.requestedRoomConfig?.skipDeckCheck == true;
            if (!SaRoomTable.TryApply(hello.requestedRoomConfig, room.config, out string tableError)) {
                roomRegistry.RemoveIfEmpty(room.roomId);
                RejectClient(clientId, "table-settings", tableError);
                return;
            }
            room.series.Reset(room.config.bestOf);
            if (LimitedDraft.IsDraft(room.config.formatId)) {
                try { room.draft=new LimitedDraft(room.config.formatId,room.config.sealedBoosters,room.config.draftDoublePick,true,draftSeats:room.config.draftSeats);
                if(room.config.draftPod){room.config.draftSeats=room.draft.Seats;room.pod=new DraftPod();}
            }
                catch(Exception ex) { roomRegistry.RemoveIfEmpty(room.roomId); RejectClient(clientId,"draft-pool",ex.Message);return; }
            }
        }
        if ((!hello.supportsPublicTable && !string.IsNullOrEmpty(room.config.publicTable)) ||
            (NeedsDraftAgendas(room.config) && (!hello.supportsDraftAgendas || !hello.supportsConspiracyTables || !hello.supportsFourSeats || !hello.supportsDraftTables))) {
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId, "table-version", "请更新客户端后再进入此房间。");
            return;
        }
        if(room.draft != null && (!hello.supportsDraftAbilities && LimitedDraft.NeedsDraftAbilities(room.config.formatId,room.config.sealedBoosters)
            || room.config.formatId==LimitedDraft.Commander && (!hello.supportsCommanderDraft || !hello.supportsDraftTables || !hello.supportsFourSeats)
            || room.pod!=null && !hello.supportsDraftTables && !room.config.draftDoublePick && !LimitedDraft.IsRochester(room.config.formatId) && room.draft.Seats!=8
            || room.pod!=null && !hello.supportsDraftPod || !hello.supportsDraft || LimitedDraft.IsRochester(room.config.formatId) && !hello.supportsRochesterDraft
            || room.config.formatId == LimitedDraft.Omniscience && !hello.supportsOmniscienceDraft || room.config.sealedBoosters.Length > 1 && !hello.supportsMixedDraft
            || LimitedDraft.IsCube(room.config.formatId) && room.config.sealedBoosters[0]!=LimitedDraft.CubeName && !hello.supportsCubePools)){
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId,"draft-version","进入轮抓房间需要更新客户端。");return;
        }

        if (room.config.formatId is ("duelcommander" or "brawl") && room.config.noCommanderBanlist && !hello.supportsVariantNoBanlist) {
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId, "variant-banlist-version", "请更新客户端后进入双人指挥官 N/A 房间。"); return;
        }
        if (SealedPool.Supports(room.config.formatId) && (!hello.supportsSealed || room.config.formatId == SealedPool.FormatId && !hello.supportsSealedRecipes
            || SealedPool.UsesNewProducts(room.config.sealedBoosters) && !hello.supportsExpandedSealed)) {
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId, "sealed-version", "请更新客户端后进入现开房间。"); return;
        }
        if ((room.config.planechase || room.config.twoHeadedGiant) && !hello.supportsTableVariants) { roomRegistry.RemoveIfEmpty(room.roomId); RejectClient(clientId,"table-variant-version","进入此玩法需要更新客户端。"); return; }
        if (room.config.UsesCommanderEventSettings && (!hello.supportsCommanderEvents || (OnlineRoomConfig.IsSeriesParty(room.config.commanderEvent) && !hello.supportsSeriesParties) || (OnlineRoomConfig.IsQuestParty(room.config.commanderEvent) && !hello.supportsQuestParties) ||
            (room.config.commanderEvent==OnlineRoomConfig.Nauctis && !hello.supportsNauctis))) {
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId,"commander-event-version","进入此指挥官房间需要更新客户端。");
            return;
        }
        if (room.config.formatId == "commander" && room.config.PlayerCapacity != 4 &&
            (!hello.supportsCommanderSeats || !hello.supportsFourSeats)) {
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId, "commander-seats-version", "进入三人或五人指挥官房间需要更新客户端。");
            return;
        }
        if (room.config.PlayerCapacity == 4 && !hello.supportsFourSeats)
        {
            roomRegistry.RemoveIfEmpty(room.roomId);
            RejectClient(clientId, "four-seat-version", "进入四人房间需要更新客户端。");
            return;
        }
        double now = Time.realtimeSinceStartupAsDouble;
        OnlineRoomMember member = null;
        if (!string.IsNullOrWhiteSpace(hello.reconnectToken))
        {
            member = room.members.Values.FirstOrDefault(item =>
                string.Equals(item.reconnectToken, hello.reconnectToken, StringComparison.Ordinal));
            if (member == null)
            {
                RejectClient(clientId, "reconnect-rejected", "重连令牌无效。");
                return;
            }
            bool parked = !room.RetainsPlayers && room.KeepsSealedSeat(member);
            if (member.connected || !parked && !member.reconnectWindow.CanResume(now))
            {
                RejectClient(clientId, "reconnect-rejected", "重连席位已占用或已过期。");
                return;
            }
        }
        bool resuming = member != null && room.match != null;
        if (member == null)
        {
            if (room.members.Count >= room.config.PlayerCapacity + 32) { RejectClient(clientId,"room-full","观战席已满。"); return; }
            // 新加入时回收已消失的占座成员（连接不在列表或心跳租约过期），
            // 否则离开过的玩家会一直被“房间已满”拒绝
            var liveIds = new HashSet<ulong>(networkManager.ConnectedClientsIds);
            if (room.match == null && PruneGoneLobbyMembers(room, liveIds, now))
            {
                roomRegistry.RemoveIfEmpty(room.roomId);
                BroadcastLobby(room);
                if (!roomRegistry.TryGet(room.roomId, out room)) return;
            }
            int seat = !room.SpectatorOnly && hello.roomAction != "spectate" ? room.FreePlayerSeat() : 0;
            if(room.pod!=null && (seat==0 || room.draft.Started)) {
                roomRegistry.RemoveIfEmpty(room.roomId);
                RejectClient(clientId,"room-full",room.draft.Started?"轮抓已开始，只能返回自己的席位。":"轮抓席位已满。");return;
            }
            if (seat == 0) seat = Enumerable.Range(room.config.PlayerCapacity + 1, 32).FirstOrDefault(s => !room.members.ContainsKey(s));
            if (seat == 0) { RejectClient(clientId, "room-full", "观战席已满。"); return; }
            member = new OnlineRoomMember { seat = seat, playerCapacity = room.config.PlayerCapacity, reconnectToken = Guid.NewGuid().ToString("N") };
            if (room.pendingAiSeat == seat) room.CancelPendingAiCheck();
            room.members.Add(seat, member);
        }
        if (room.draft == null && !member.IsSpectator && SealedPool.Supports(room.config.formatId) && member.sealedPool == null) {
            try { member.sealedPool = SealedPool.Open(room.config.formatId, room.config.sealedBoosters); }
            catch (Exception ex) {
                room.members.Remove(member.seat); roomRegistry.RemoveIfEmpty(room.roomId);
                RejectClient(clientId, "sealed-pool", "无法开启现开补充包：" + ex.Message); return;
            }
        }
        member.clientId = clientId;
        member.supportsChat = hello.supportsChat;
        member.displayName = NormalizeDisplayName(hello.displayName);
        if(PlayerAvatarGraphic.Valid(hello.avatarId))member.avatarId=hello.avatarId;
        member.connected = true;
        if (room.match == null) member.reviewing = false;
        member.restoring = resuming;
        member.sceneReady = false;
        member.reconnectWindow.Reset();
        if (room.hostSeat == 0) room.hostSeat = member.seat;
        clientLocations[clientId] = new ClientLocation { roomId = room.roomId, seat = member.seat };
        if (hello.supportsStateDelta) outgoingViews[clientId] = new OnlineStateStream();
        else outgoingViews.Remove(clientId);
        string credential=member.reconnectToken;
        var parentRoom=room;
        if(member.table!=null) {
            room=member.table;
            member=Proxy(member);
            member.connected=true;
            member.reviewing=false;
            member.clientId=clientId;
            member.reconnectWindow.Reset();
            member.restoring=resuming=room.match!=null;
        }
        Send(clientId, OnlineProtocol.Welcome, new OnlineWelcomeMessage
        {
            supportsReplayRecovery=true,supportsSeriesReplay=true,
            supportsDraftAbilities=true, supportsPublicTable=true, supportsDraftAgendas=true, supportsConspiracyTables=true,
            seat = member.seat, playerCapacity = room.config.PlayerCapacity,
            roomFormat = room.config.formatId,
            supportsVariantNoBanlist = true, supportsExpandedSealed = true,
            supportsCommanderEvents = true,
            supportsDraftPod=true, supportsRochesterDraft=true, supportsOmniscienceDraft=true, supportsDraft=true, supportsSealedRecipes=true, supportsSealed=true, supportsTableVariants=true, supportsNauctis = true, supportsSeriesParties = true, supportsQuestParties=true,
            supportsCommanderDraft = true, supportsDraftTables = true, supportsCommanderSeats = true,
            reconnectToken = credential,
            serverName = Application.productName,
            resumingMatch = resuming,
            lastRequestId = member.requestGate.LastRequestId,
            sealedPool = member.IsSpectator ? null : member.sealedPool,
            ownDeck = member.IsSpectator ? null : CloneDeck(room.config.GroupedBattle ? member.origin?.deck : member.deck),
            lanHosted = IsHost,
            roomId = room.roomId,
            manifest = localManifest
        });
        BroadcastLobby(room);
        if(parentRoom!=room) BroadcastLobby(parentRoom);
        if(room.pod!=null) {
            if(room.draft.Started && !room.draft.Finished) UpdateParticipants(room);
        } else if (room.draft != null && !room.draft.Finished) SendDraftHands(room);
        if (resuming || (member.IsSpectator && room.match != null)) SendStartMatch(room, member);
        else if(member.IsSpectator&&room.publicReview!=null&&room.SpectatorOnly) {
            var review=room.SpectatorReview(member.seat);
            if(review!=null){member.reviewing=true;Send(member.clientId,OnlineProtocol.MatchEnded,review);}
        }
    }

    private readonly Dictionary<ulong,long> companionDeckChecks=new();
    private readonly Dictionary<ulong,OnlineReadyMessage> companionPendingReady=new();
    private long companionDeckCheckSequence;
    private async void HandleDeck(ulong clientId, OnlineDeckMessage message)
    {
        if (!TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member) || room.match != null || member.IsSpectator) return;
        if(room.pod!=null && (!room.draft.Finished || room.pod.Busy(member)) || room.draftParent!=null && !room.series.betweenGames)return;
        long check=++companionDeckCheckSequence;companionDeckChecks[clientId]=check;companionPendingReady.Remove(clientId);
        // A following SetReady must refer to this submission, even if an older deck was accepted.
        CancelStart(room);
        member.deckAwaitingAcceptance = true;
        member.ready = false;
        if(message?.deck!=null)message.deck.format=room.config.formatId;
        var validationConfig = SeriesValidationConfig(room,member);
        if (!ValidateDeck(message?.deck, validationConfig, out string error, member.sealedPool)
            || !ValidateTeamDeck(room, member.seat, message.deck, out error))
        {
            companionDeckChecks.Remove(clientId);
            Send(clientId, OnlineProtocol.Error, new OnlineErrorMessage { code = "invalid-deck", message = error });
            BroadcastLobby(room);
            return;
        }
        if ((room.series?.betweenGames == true || member.seriesDeckChanged && room.series?.finished != true)
            && member.registeredDeck != null
            && !SealedPool.Supports(room.config.formatId)
            && !ValidateSideboardPool(member.registeredDeck, message.deck, validationConfig, out error))
        {
            companionDeckChecks.Remove(clientId);
            Send(clientId, OnlineProtocol.Error, new OnlineErrorMessage { code = "invalid-sideboard", message = error });
            BroadcastLobby(room);
            return;
        }
        if(!room.config.skipDeckCheck && DeckCommander.IsFormat(room.config.formatId)){
            BroadcastLobby(room);
            var inspected=CloneDeck(message.deck);inspected.format=room.config.formatId;
            DeckCommanderInspector.Result result;
            try{result=await DeckCommanderInspector.Inspect(inspected);}catch(Exception){result=new DeckCommanderInspector.Result{error="engine"};}
            if(this==null||!companionDeckChecks.TryGetValue(clientId,out long latest)||latest!=check)return;
            if(!TryGetMember(clientId,out var currentRoom,out var currentMember)||currentRoom!=room||currentMember!=member||room.match!=null){companionDeckChecks.Remove(clientId);companionPendingReady.Remove(clientId);return;}
            if(result.error!=null||!string.IsNullOrEmpty(result.problem)){
                companionDeckChecks.Remove(clientId);companionPendingReady.Remove(clientId);
                Send(clientId,OnlineProtocol.Error,new OnlineErrorMessage{code="invalid-commander",message=DeckCommanderInspector.Status(result)});BroadcastLobby(room);return;
            }
            if(room.config.formatId=="duelcommander"&&room.series?.betweenGames==true&&member.registeredDeck!=null){
                DeckCommanderInspector.Result original;
                try{original=await DeckCommanderInspector.Inspect(member.registeredDeck);}catch(Exception){original=new DeckCommanderInspector.Result{error="engine"};}
                if(this==null||!companionDeckChecks.TryGetValue(clientId,out latest)||latest!=check)return;
                if(!TryGetMember(clientId,out currentRoom,out currentMember)||currentRoom!=room||currentMember!=member||room.match!=null){companionDeckChecks.Remove(clientId);companionPendingReady.Remove(clientId);return;}
                if(original.error!=null||original.identity!=result.identity){
                    companionDeckChecks.Remove(clientId);companionPendingReady.Remove(clientId);
                    Send(clientId,OnlineProtocol.Error,new OnlineErrorMessage{code="invalid-commander-swap",message="局间更换主将不能改变原注册牌组的标识色。"});BroadcastLobby(room);return;
                }
            }
        }
        if(!room.config.skipDeckCheck && DeckCompanion.Has(message.deck)){
            BroadcastLobby(room);
            DeckCompanionInspector.Result result;
            try{result=await DeckCompanionInspector.Inspect(message.deck, room.config.formatId);}catch(Exception){result=new DeckCompanionInspector.Result{error="engine"};}
            if(this==null||!companionDeckChecks.TryGetValue(clientId,out long latest)||latest!=check)return;
            if(!TryGetMember(clientId,out var currentRoom,out var currentMember)||currentRoom!=room||currentMember!=member||room.match!=null){companionDeckChecks.Remove(clientId);companionPendingReady.Remove(clientId);return;}
            if(result.error!=null||!result.Allows(message.deck)){
                companionDeckChecks.Remove(clientId);companionPendingReady.Remove(clientId);
                Send(clientId,OnlineProtocol.Error,new OnlineErrorMessage{code="invalid-companion",message=DeckCompanionInspector.Status(result,false)});BroadcastLobby(room);return;
            }
        }
        companionDeckChecks.Remove(clientId);
        member.deck = CloneDeck(message.deck);
        member.deckAwaitingAcceptance = false;
        member.deck.format=room.config.formatId;
        if(room.pod!=null) { room.pod.Withdraw(room,member); member.podRevision++; }
        if(member.origin!=null)member.origin.deck=CloneDeck(member.deck);
        if (room.series?.finished == true) { member.registeredDeck = null; member.seriesOriginalDeck = null; member.seriesDeckChanged = false; }
        member.ready = false;
        BroadcastLobby(room);
        if(companionPendingReady.TryGetValue(clientId,out var queued)){companionPendingReady.Remove(clientId);HandleReady(clientId,queued);}
    }

    public void SetSpectator(bool spectator)
    {
        if (HasJoinedLobby && !IsInMatch) SendToServer(OnlineProtocol.SetSpectator, new OnlineReadyMessage { ready = spectator });
    }

    private void HandleSpectator(ulong clientId, OnlineReadyMessage message)
    {
        if (!TryGetMember(clientId, out var room, out var member) || room.match != null || room.series.betweenGames) return;
        if (room.draft != null || room.draftParent!=null) { Send(clientId,OnlineProtocol.Error,new OnlineErrorMessage { message="轮抓席位在本桌期间固定。" }); return; }
        bool spectator = message?.ready == true;
        if (spectator == member.IsSpectator) return;
        int newSeat = spectator ? Enumerable.Range(room.config.PlayerCapacity+1,32).FirstOrDefault(s=>!room.members.ContainsKey(s))
            : room.FreePlayerSeat();
        if (newSeat == 0) { Send(clientId, OnlineProtocol.Error, new OnlineErrorMessage { message="席位已满。" }); return; }
        if (!spectator && SealedPool.Supports(room.config.formatId) && member.sealedPool == null) {
            try { member.sealedPool = SealedPool.Open(room.config.formatId, room.config.sealedBoosters); }
            catch (Exception ex) { Send(clientId, OnlineProtocol.Error, new OnlineErrorMessage { message = ex.Message }); return; }
        }
        bool host = room.hostSeat == member.seat;
        if (host || room.pendingAiSeat == newSeat) room.CancelPendingAiCheck();
        companionDeckChecks.Remove(clientId);
        companionPendingReady.Remove(clientId);
        member.deckAwaitingAcceptance = false;
        room.members.Remove(member.seat);
        member.seat=newSeat; member.ready=false; member.deck=null; member.registeredDeck=null;
        room.members.Add(newSeat,member); clientLocations[clientId].seat=newSeat;
        if(host)room.hostSeat=newSeat;
        Send(clientId,OnlineProtocol.Welcome,new OnlineWelcomeMessage { seat=newSeat, playerCapacity=room.config.PlayerCapacity, roomId=room.roomId,roomFormat=room.config.formatId,supportsCommanderEvents=true,supportsRochesterDraft=true, supportsOmniscienceDraft=true,supportsDraft=true, supportsSealedRecipes=true, supportsSealed=true, supportsTableVariants=true, supportsNauctis=true,supportsSeriesParties=true, supportsQuestParties=true,supportsVariantNoBanlist=true,supportsExpandedSealed=true,
            supportsDraftAbilities=true, supportsPublicTable=true, supportsDraftAgendas=true, supportsConspiracyTables=true, sealedPool=member.IsSpectator ? null : member.sealedPool, reconnectToken=member.reconnectToken,lanHosted=IsHost,manifest=localManifest });
        BroadcastLobby(room);
    }

    private void HandleReady(ulong clientId, OnlineReadyMessage message)
    {
        if (!TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member) || room.pod!=null || room.draftParent!=null && !room.series.betweenGames || room.match != null || member.IsSpectator) return;
        if(companionDeckChecks.ContainsKey(clientId)){companionPendingReady[clientId]=message;return;}
        member.ready = message?.ready == true && member.HasAcceptedDeck;
        if (!member.ready) { room.playDrawChooserSeat = 0; CancelStart(room); }
        BroadcastLobby(room);
        if (room.series.betweenGames && CanStartRoomMatch(room, room.hostSeat, out _)) StartRoomMatch(room);
    }

    private void HandleStartMatchRequest(ulong clientId)
    {
        if (!TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member)) return;
        if (!CanStartRoomMatch(room, member.seat, out string error))
        {
            Send(clientId, OnlineProtocol.Error, new OnlineErrorMessage
            {
                code = "start-not-allowed",
                message = error
            });
            return;
        }
        StartRoomMatch(room);
    }

    private static bool CanStartRoomMatch(OnlineRoomState room, int requesterSeat, out string error)
    {
        EnsureRoomHost(room);
        if (room == null || room.pod!=null || room.match != null || room.aiPending)
        {
            error = "房间当前不能开始新对局。";
            return false;
        }
        if (requesterSeat != room.hostSeat)
        {
            error = "只有房主可以开始比赛。";
            return false;
        }
        if (room.FreePlayerSeat() != 0
            || !room.members.Values.Where(item=>!item.IsSpectator).All(item => item.connected && item.ready && item.HasAcceptedDeck))
        {
            error = "需要本桌所有玩家都提交牌组并准备。";
            return false;
        }
        if (room.config.formatId=="commander") {
            foreach (var player in room.members.Values.Where(p=>!p.IsSpectator))
                if (!ValidateCommanderBracket(player.deck,room.config,out error)) return false;
        }
        if(room.config.twoHeadedGiant){
            foreach(int seat in new[]{1,3})
                if(!ValidateTeamDeck(room,seat,room.members[seat].deck,out error))return false;
        }
        // Dedicated hosts can cap concurrent games without limiting ordinary LAN hosts.
        if (HasArgument("-mtgb-server") && int.TryParse(OnlineClientProfileStore.ReadArgument("-max-matches"), out int maxMatches)
            && maxMatches > 0 && Instance != null
            && Instance.SessionRooms().Count(other => other != room && (other.match != null || other.playDrawChooserSeat != 0)) >= maxMatches)
        {
            error = "服务器当前对局数量已达上限，请稍后再试。";
            return false;
        }
        error = string.Empty;
        return true;
    }

    private void HandleOpeningSeat(ulong clientId, OnlinePlayDrawMessage message)
    {
        if (!IsHost || !TryGetMember(clientId, out var room, out var actor) || actor.IsSpectator ||
            room.pod!=null || room.draftParent!=null || actor.seat != room.hostSeat || actor.reviewing || room.RetainsPlayers || room.playDrawChooserSeat != 0 ||
            message == null || message.firstPlayerSeat < 0 || message.firstPlayerSeat > room.config.PlayerCapacity) return;
        if (room.config.localTable?.Archenemy > 0) return;
        int seat = message.firstPlayerSeat;
        room.config.firstPlayerSeat = seat > 0 && room.config.twoHeadedGiant
            ? (OnlineRoomConfig.GiantTeam(seat) == 1 ? 1 : 3) : seat;
        BroadcastLobby(room);
    }

    private void StartRoomMatch(OnlineRoomState room)
    {
        if (room.playDrawChooserSeat != 0 || starts.Any(p=>p.room==room)) return;
        if (room.series.finished)
        {
            room.series.Reset(room.config.bestOf);
            RestoreSeriesDecks(room);
        }
        if (room.series.gameNumber == 1 && room.config.firstPlayerSeat > 0)
        {
            BeginRoomGame(room, room.config.firstPlayerSeat);
            return;
        }
        if (room.series.WinsRequired > 1)
        {
            room.playDrawChooserSeat = room.series.nextChooserSeat == 0 ? UnityEngine.Random.Range(1, 3) : room.series.nextChooserSeat;
            room.series.nextChooserSeat = room.playDrawChooserSeat;
            if (room.members[room.playDrawChooserSeat].isAi)
            {
                int first = room.playDrawChooserSeat;
                room.playDrawChooserSeat = 0;
                BeginRoomGame(room, first);
                return;
            }
            BroadcastLobby(room);
            return;
        }
        BeginRoomGame(room, UnityEngine.Random.Range(1, room.config.PlayerCapacity + 1));
    }

    private void HandlePlayDraw(ulong clientId, OnlinePlayDrawMessage message)
    {
        if (!TryGetMember(clientId, out var room, out var member) || room.match != null
            || member.seat != room.playDrawChooserSeat || member.IsSpectator
            || message == null || (message.firstPlayerSeat != 1 && message.firstPlayerSeat != 2)) return;
        if (!CanStartRoomMatch(room, room.hostSeat, out _)) { room.playDrawChooserSeat = 0; BroadcastLobby(room); return; }
        room.playDrawChooserSeat = 0;
        BeginRoomGame(room, message.firstPlayerSeat);
    }

    private void LaunchRoomGame(OnlineRoomState room, int firstPlayerSeat)
    {
        try
        {
            if (room.series == null) room.series = new OnlineSeriesState();
            if (room.series.finished)
            {
                room.series.Reset(room.config.bestOf);
                RestoreSeriesDecks(room);
            }
            foreach (OnlineRoomMember member in room.members.Values)
            {
                if (member.registeredDeck == null) { member.registeredDeck = CloneDeck(member.deck); member.seriesOriginalDeck = CloneDeck(member.deck); }
            }
            room.series.BeginGame();
            int seed = UnityEngine.Random.Range(int.MinValue, int.MaxValue);
            OnlineRoomConfig matchConfig = CloneRoomConfig(room.config);
            matchConfig.localTable = room.config.localTable;
            matchConfig.firstPlayerSeat = matchConfig.localTable?.Archenemy > 0
                ? matchConfig.localTable.Archenemy : firstPlayerSeat;
            matchConfig.authorizedAuxiliarySeriesPools = Enumerable.Range(1,room.config.PlayerCapacity)
                .Select(s=>room.members[s].seriesDeckChanged ? room.members[s].registeredDeck : null).ToArray();
            var decks = Enumerable.Range(1, room.config.PlayerCapacity).Select(s => room.members[s].deck).ToArray();
            if (decks.Length == 2 && !CanStartSaDuel(matchConfig, decks[0], decks[1],
                    room.members[1].sealedPool, room.members[2].sealedPool))
                throw new InvalidOperationException(SaOpeningError());
            room.match = new OnlineMatchSession(Guid.NewGuid().ToString("N"),
                decks, seed, matchConfig, room.roomId, room.series.gameNumber,
                aiSeats: room.members.Values.Where(m => m.isAi).Select(m => m.seat).ToArray());
            room.publicReview=null;
            if (room.draftParent!=null && room.config.GroupedBattle) BroadcastLobby(room);
            foreach (OnlineRoomMember member in room.members.Values)
            {
                member.concededOnTimeout=false;
                member.reviewing=false;
                member.sceneReady = member.isAi;
                member.restoring = false;
                SendStartMatch(room, member);
            }
            RefreshServerMatchFlag();
            SetRoomStatus(room, "对局已开始。");
            if(room.draftParent!=null) BroadcastLobby(room.draftParent);
        }
        catch (Exception exception)
        {
            // Return both clients from the preparation board if native startup
            // fails; a cleared chooser alone is indistinguishable from loading.
            foreach(var member in room.members.Values)member.ready=member.isAi;
            if (room.draftParent!=null && room.config.GroupedBattle)
                AdmissionNotice(room,"未能开始对局，牌池与牌组已保留，请重新准备。");
            else BroadcastLobby(room);
            SetRoomStatus(room, $"无法开始对局：{exception.Message}");
            if(room.draftParent!=null)CloseDraftTable(room,false);
        }
    }

    private void SendStartMatch(OnlineRoomState room, OnlineRoomMember member)
    {
        if (member.isAi) return;
        member.sceneReady = member.syncConfirmationPending = false;
        Send(member.clientId, OnlineProtocol.StartMatch, new OnlineStartMatchMessage
        {
            matchId = room.match.MatchId,
            replaySeriesTicket=room.series.bestOf>1 && !member.IsSpectator && seriesClients.Contains(member.clientId)
                ? ReplaySeriesFor(room.series).ticket : null,
            localSeat = member.seat,
            series = CloneSeriesState(room.series),
            view = room.match.GetView(member.seat)
        });
    }

    private void BeginClientMatch(OnlineStartMatchMessage message)
    {
        IsPreparingMatch=false;
        leavingDraftWatch=false;
        if (message?.view == null) return;
        ClearEndReview();
        LocalSeat = message.localSeat;
        if(!IsSpectator)RememberSeries(message.replaySeriesTicket);
        matchId = message.matchId ?? string.Empty;
        OnlinePlayerContext.SetLocalPlayer(IsSpectator ? 1 : LocalSeat);
        IsInMatch = true;
        DuelView=null;
        actionGate.SetConnected(true);
        actionGate.BeginResync();
        if(!ApplyPlayerView(message.view,out string openingError)) {
            NotifyInteractionStateChanged();
            SetStatus("起手状态校验失败，正在重新同步："+openingError);
            BattlefieldController.Open(this);
            SendToServer<OnlineHashReportMessage>(OnlineProtocol.RequestResync,null);return;
        }
        NotifyInteractionStateChanged();
        SetStatus(reconnectingMatch ? "正在恢复对局视图。" : "正在载入权威对局视图。");
        BattlefieldController.Open(this);
        SendToServer(OnlineProtocol.SceneReady, new OnlineSceneReadyMessage { initialStateHash = DuelView.viewHash });
    }

    private void HandleSceneReady(ulong clientId, OnlineSceneReadyMessage message)
    {
        if (!TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member) || room.match == null) return;
        OnlinePlayerViewState view = room.match.GetView(member.seat);
        if (view == null || !string.Equals(view.viewHash, message?.initialStateHash, StringComparison.Ordinal))
        {
            SendResync(room, member);
            return;
        }
        AcceptSceneSync(room, member);
    }

    private static bool WaitingForPlayers(OnlineRoomState room) =>
        room.members.Values.Any(item => !item.IsSpectator && item.connected && !item.sceneReady);

    private void AcceptSceneSync(OnlineRoomState room, OnlineRoomMember member)
    {
        member.sceneReady = true;
        member.restoring = false;
        member.syncConfirmationPending = true;
        FlushSceneConfirmations(room);
    }

    // Do not unlock input while an action would still be rejected at the start
    // of a game. Spectators can sync independently and never hold up players.
    private void FlushSceneConfirmations(OnlineRoomState room)
    {
        if (room.match == null) return;
        bool waiting = WaitingForPlayers(room);
        foreach (var member in room.members.Values)
        {
            if (!member.syncConfirmationPending || !member.connected || !member.sceneReady ||
                (waiting && !member.IsSpectator)) continue;
            var view = room.match.GetView(member.seat);
            member.syncConfirmationPending = false;
            Send(member.clientId, OnlineProtocol.SyncConfirmed, new OnlineHashReportMessage
            {
                appliedSequence = view.appliedSequence,
                stateHash = view.viewHash
            });
        }
    }

    private void HandleSubmittedAction(ulong clientId, OnlineActionMessage message)
    {
        if (!TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member) || room.match == null) return;
        if (message?.matchId != room.match.MatchId)
        {
            RejectAction(clientId, message?.requestId ?? 0, "Action belongs to a different match.");
            return;
        }
        if (member.IsSpectator) { RejectAction(clientId, message?.requestId ?? 0, "观战者不能提交对局操作。"); return; }
        GameAction action = message?.action?.Clone();
        bool validShape = OnlineMessageGuard.ValidateActionShape(action, out string shapeError, room.config.PlayerCapacity);
        string requestError = string.Empty;
        bool validRequest = validShape
            && member.requestGate.TryPrepare(message?.requestId ?? 0, member.seat, action, out requestError, room.config.PlayerCapacity);
        if (!validShape || !validRequest)
        {
            SetRoomStatus(room, $"拒绝玩家 {member.seat} 请求 {message?.requestId ?? 0}：{(validShape ? requestError : shapeError)}");
            RejectAction(clientId, message?.requestId ?? 0, validShape ? requestError : shapeError);
            return;
        }
        if (!member.sceneReady || WaitingForPlayers(room))
        {
            SetRoomStatus(room, $"拒绝玩家 {member.seat} 请求 {message.requestId}：玩家视图尚未同步。");
            RejectAction(clientId, message.requestId, "正在等待房间内玩家完成同步。");
            return;
        }
        // An out-of-turn concession can overlap the other player's pending choice.
        if (action.type == GameActionType.Concede && room.match.PendingReceipt.request != 0)
            PublishMatchViews(room);
        GameActionResult result = room.match.ApplyAction(action);
        if (!result.accepted)
        {
            SetRoomStatus(room, $"拒绝玩家 {member.seat} 请求 {message.requestId}：{result.error}");
            RejectAction(clientId, message.requestId, result.error);
            return;
        }
        room.match.PendingReceipt = (clientId, message.requestId, Time.realtimeSinceStartupAsDouble + 0.2);
        // Poll normally gets the next private views this frame or the next. Combine
        // the receipt with that update, without holding up votes or slower workers.
        if (room.config.PlayerCapacity != 2 || action.type != GameActionType.ConfirmChoice ||
            room.match.GetViewForTransport(member.seat).forge?.inputPending != true)
            PublishMatchViews(room);
        string viewHash = room.match.GetViewForTransport(member.seat)?.viewHash ?? string.Empty;
        SetRoomStatus(room,
            $"玩家 {member.seat} 已应用动作 seq={room.match.AppliedSequence} type={action.type} hash={ShortHash(viewHash)}。");
        MatchOutcome outcome = room.match.Outcome;
        if (outcome.isFinished) EndRoomMatch(room, outcome.winnerPlayerId, outcome.message);
    }

    internal static bool OnlineStateStreamBoundary(string type) =>
        type == OnlineProtocol.StartMatch || type == OnlineProtocol.ResyncState || type == OnlineProtocol.MatchEnded;

    private void ReceiveState(OnlineEnvelope envelope)
    {
        string error = "缺少同步基准";
        OnlineStateUpdateMessage message = null;
        try
        {
            if (envelope.type == OnlineProtocol.StateDelta)
                envelope.payload = incomingView.Expand(envelope.payload);
            message = Deserialize<OnlineStateUpdateMessage>(envelope);
        }
        catch (Exception ex) when (ex is System.IO.InvalidDataException || ex is ArgumentException) { }
        if (message?.view == null || !ApplyPlayerView(message.view, out error))
        {
            incomingView.Reset();
            if (actionGate.BeginResync())
            {
                NotifyInteractionStateChanged();
                SetStatus($"状态更新校验失败：{error}");
                SendToServer<OnlineHashReportMessage>(OnlineProtocol.RequestResync, null);
            }
            return;
        }
        incomingView.Remember(envelope.payload, message.view);
        if (message.requestId > 0) actionGate.CompleteSubmit(message.requestId);
        NotifyInteractionStateChanged();
    }

    private void HandleHashReport(ulong clientId, OnlineHashReportMessage message)
    {
        if (!TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member) || room.match == null) return;
        OnlinePlayerViewState view = room.match.GetView(member.seat);
        if (message != null && message.appliedSequence == view.appliedSequence && message.stateHash == view.viewHash)
        {
            AcceptSceneSync(room, member);
            return;
        }
        SendResync(room, member);
    }

    private void HandleResyncRequest(ulong clientId)
    {
        if (TryGetMember(clientId, out OnlineRoomState room, out OnlineRoomMember member) && room.match != null)
            SendResync(room, member);
    }

    private void SendResync(OnlineRoomState room, OnlineRoomMember member)
    {
        member.sceneReady = member.syncConfirmationPending = false;
        Send(member.clientId, OnlineProtocol.ResyncState, new OnlineResyncMessage
        {
            matchId = room.match.MatchId,
            view = room.match.GetView(member.seat)
        });
    }

    private void ApplyResyncView(OnlineResyncMessage message)
    {
        if (message?.view == null) return;
        actionGate.BeginResync();
        NotifyInteractionStateChanged();
        if (!string.IsNullOrEmpty(message.matchId)) matchId = message.matchId;
        if (!ApplyPlayerView(message.view, out string error))
        {
            SetStatus($"权威状态恢复失败：{error}");
            return;
        }
        SendToServer(OnlineProtocol.HashReport, new OnlineHashReportMessage
        {
            appliedSequence = DuelView.appliedSequence,
            stateHash = DuelView.viewHash
        });
    }

    private bool ApplyPlayerView(OnlinePlayerViewState view, out string error)
    {
        error = string.Empty;
        if (view?.forge == null || view.viewerSeat != LocalSeat || view.matchId != matchId)
        { error = "Invalid match or seat projection."; return false; }
        if (!view.HasValidHash()) { error = "Seat view hash mismatch."; return false; }
        if (DuelView != null && view.appliedSequence < DuelView.appliedSequence) { error = "Stale seat view."; return false; }
        DuelView = view;
        return true;
    }

    private void HandleConcede(ulong clientId)
    {
        RejectAction(clientId, 0, "Concession requires a numbered action request.");
    }

    private void EndRoomMatch(OnlineRoomState room, int winnerSeat, string reason, bool aborted = false,bool finishSeries = false)
    {
        if (room?.match == null) return;
        room.series ??= new OnlineSeriesState();
        int replayGame = room.series.gameNumber;
        if (!aborted && room.config.PlayerCapacity == 2) {
            try { ApplySeriesRemovals(room); }
            catch (Exception error) { aborted = true; reason = "比赛内卡池变更无效：" + error.Message; }
        }
        if (!aborted && room.config.PlayerCapacity > 2) {
            room.series.finished = true;
            room.series.winnerSeat = winnerSeat;
            room.series.betweenGames = false;
        }
        else if (!aborted) room.series.RecordGameResult(winnerSeat);
        // An engine failure does not complete a game or open a sideboarding window.
        else
        {
            room.series.betweenGames=false;
            // Close the old participants' manifest before the seats can change.
            if(room.series.bestOf>1)room.series.finished=true;
        }
        if(finishSeries)room.series.Forfeit(winnerSeat,reason);
        string replayTicket=null;
        var ended = new OnlineMatchEndedMessage
        {
            aborted = aborted,
            matchId = room.match.MatchId,
            winnerSeat = winnerSeat,
            reason = string.IsNullOrWhiteSpace(reason) ? "对局结束。" : reason,
            series = CloneSeriesState(room.series)
        };
        try
        {
            var players = Enumerable.Range(1, room.config.PlayerCapacity).Select(seat => room.members.TryGetValue(seat, out var member)
                ? member.displayName : "Player " + seat).ToArray();
            var replay = room.match.CompleteReplay(players, replayGame, room.series.bestOf, winnerSeat, ended.reason);
            if(aborted && replay.FrameCount>0)PrepareServerReplay(replay,false);
            else if(replay.FrameCount>0)
                replayTicket=OfferCompletedReplay(replay,room.members.Values.Where(m => m.connected && !m.IsSpectator && !m.isAi).Select(m => m.clientId).ToArray(),room.series);
            else {replay.Dispose();Debug.LogWarning("对局尚无可回放画面，未生成录像："+replay.Metadata.matchId);}
        }
        catch (Exception error) { Debug.LogWarning("录像生成失败：" + error.Message); }
        var completed=room.series.finished ? ReleaseSeriesReplays(room.series) : null;
        foreach (var member in room.members.Values.Where(m => m.connected && !m.isAi))
        {
            var personal = ServerSnapshotJson.Copy(ended);
            member.reviewing=true;
            personal.replayOnDemand = !aborted && !member.IsSpectator && replayClients.Contains(member.clientId);
            if(room.series.bestOf>1)
            {
                if(!member.IsSpectator && seriesClients.Contains(member.clientId))personal.replaySeries=completed;
            }
            else if(personal.replayOnDemand)personal.replayTicket=replayTicket;
            personal.finalView = room.match.GetView(member.seat);
            personal.ownDeck = member.IsSpectator ? null : CloneDeck(room.config.GroupedBattle ? member.origin?.deck : member.deck);
            Send(member.clientId, OnlineProtocol.MatchEnded, personal);
        }
        try
        {
            var historyRoot = Application.persistentDataPath;
#if UNITY_EDITOR
            historyRoot = validationHistoryDirectory ?? historyRoot;
#endif
            System.IO.File.AppendAllText(System.IO.Path.Combine(historyRoot, "ForgeMatchHistory.jsonl"),
                ServerSnapshotJson.Serialize(ended) + Environment.NewLine);
        }
        catch (Exception exception) { Debug.LogError("无法保存对局结束记录：" + exception.Message); }
        if (!aborted && winnerSeat > 0 && (room.config.commanderEvent == OnlineRoomConfig.Loki || room.config.localTable?.Archenemy > 0)) {
            var finalView = room.match.GetView(winnerSeat)?.forge;
            SetRoomStatus(room, OnlineRoomConfig.WinnerLabel(finalView,winnerSeat,$"玩家 {winnerSeat}")+" 获胜。");
        } else SetRoomStatus(room, $"对局结束，胜者席位 {winnerSeat}：{ended.reason}");
        room.publicReview=ServerSnapshotJson.Copy(ended);
        room.publicReview.finalView=room.match.GetView(room.config.PlayerCapacity + 1);
        room.match.Dispose();
        room.match = null;
        foreach (OnlineRoomMember member in room.members.Values)
        {
            member.ready = member.isAi;
            member.sceneReady = member.isAi;
            member.restoring = false;
            if(member.connected || !room.series.betweenGames)member.reconnectWindow.Reset();
        }
        if(room.draftParent!=null) {
            if(aborted || !room.series.betweenGames) CloseDraftTable(room,!aborted);
            else { BroadcastLobby(room); BroadcastLobby(room.draftParent); RefreshServerMatchFlag(); }
            return;
        }
        foreach (int seat in room.members.Where(pair => !pair.Value.connected && !room.KeepsSealedSeat(pair.Value) && (!room.series.betweenGames || pair.Value.IsSpectator)).Select(pair => pair.Key).ToList())
            room.members.Remove(seat);
        RemoveOrphanedAi(room);
        EnsureRoomHost(room);
        BroadcastLobby(room);
        roomRegistry.RemoveIfEmpty(room.roomId);
        RefreshServerMatchFlag();
    }

    private void PublishMatchViews(OnlineRoomState room)
    {
        var receipt = room.match.PendingReceipt;
        room.match.PendingReceipt = default;
        foreach (var recipient in room.members.Values)
        {
            if (!recipient.connected || recipient.isAi) continue;
            var view = room.match.GetViewForTransport(recipient.seat);
            Send(recipient.clientId, OnlineProtocol.StateUpdate, new OnlineStateUpdateMessage
            {
                requestId = recipient.clientId == receipt.client ? receipt.request : 0,
                result = GameActionResult.Accepted(view.appliedSequence, view.viewHash),
                view = view
            });
        }
    }

    private void UpdateMatchSessions()
    {
        foreach (OnlineRoomState room in SessionRooms().ToList())
        {
            if (room.match == null) continue;
            var receipt = room.match.PendingReceipt;
            if (!room.match.Poll() && (receipt.request == 0 || Time.realtimeSinceStartupAsDouble < receipt.deadline))
                continue;
            if (room.match.Failure != null) { EndRoomMatch(room, 0, room.match.Failure, true); continue; }
            PublishMatchViews(room);
            MatchOutcome outcome = room.match.Outcome;
            if (outcome.isFinished) EndRoomMatch(room, outcome.winnerPlayerId, outcome.message);
        }
    }

    public DuelControlMode ControlMode { get; set; } = DuelControlMode.Auto;

    public void SubmitDuelOption(int optionIndex)
        => SubmitDuelChoice(optionIndex, null);

    public void SubmitDuelOrder(int optionIndex, int[] order)
        => SubmitDuelChoice(optionIndex, order);

    public void SetHeroStepReady(bool ready)
    {
        var board = DuelView?.forge;
        if (board == null || board.heroVoteWindow == 0 || LocalSeat < 1 || LocalSeat > 4 ||
            (board.heroVoters & (1 << (LocalSeat - 1))) == 0 || board.heroVotes == board.heroVoters ||
            !IsConnected || !CanSubmitRuleAction) return;
        var action = new GameAction { type = GameActionType.SetHeroStepVote, playerId = LocalSeat,
            sourceObjectId = board.heroVoteWindow, value = ready ? 1 : 0 };
        if (localAiSession != null) ApplyLocalAction(action);
        else SendMatchAction(action);
    }

    private void SubmitDuelChoice(int optionIndex, int[] order)
    {
        if(localAiSession!=null){SubmitLocalAiChoice(optionIndex,order,false);return;}
        DuelRequest request = DuelView?.forge?.awaitingInput == true ? DuelView.forge.request : null;
        if (request == null || !IsConnected || !actionGate.CanSubmit) return;
        SendMatchAction(new GameAction { type = GameActionType.ConfirmChoice, playerId = LocalSeat,
            sourceObjectId = request.requestId, optionId = optionIndex,
            optionIds = order == null ? new List<int>() : new List<int>(order) });
    }

    private void SendMatchAction(GameAction action)
    {
        long requestId = nextRequestId++;
        if (!actionGate.TryBeginSubmit(requestId, Time.realtimeSinceStartupAsDouble, ActionTimeoutSeconds)) return;
        SendToServer(OnlineProtocol.SubmitAction, new OnlineActionMessage {
            matchId = matchId,
            requestId = requestId,
            action = action
        });
        NotifyInteractionStateChanged();
    }

    private void UpdateServerConnections(double now)
    {
        var connectedIds = new HashSet<ulong>(networkManager.ConnectedClientsIds);
        var idleClients = networkManager.ConnectedClientsIds
            .Where(clientId => clientId != NetworkManager.ServerClientId && messageGuard.IsIdle(clientId, now))
            .ToList();
        for (int i = 0; i < idleClients.Count; i++) networkManager.DisconnectClient(idleClients[i], "Idle timeout");
        foreach (OnlineRoomState room in SessionRooms().ToList())
        {
            if (room.draftClock != null && now >= room.draftClock.deadline)
                ExpireDraftPick(room,now);
            if(room.pod!=null && room.draft.Started && !room.draft.Finished) {
                bool change=false;
                foreach(var absent in room.members.Values)
                    if(!absent.connected && absent.reconnectWindow.IsExpired(now)){
                        absent.reconnectWindow.Reset();change=true;
                    }
                if(change)UpdateParticipants(room);
            }
            if(room.draftParent!=null && !room.RetainsPlayers)continue;
            if (room.RetainsPlayers)
            {
                foreach(var gone in room.members.Values.Where(m=>!m.isAi && m.connected && m.clientId!=NetworkManager.ServerClientId && !connectedIds.Contains(m.clientId)).ToArray())OnClientDisconnected(gone.clientId);
                foreach(var observer in room.members.Values.Where(m=>m.IsSpectator&&!m.connected&&m.reconnectWindow.IsExpired(now)).ToArray())room.members.Remove(observer.seat);
                OnlineRoomMember expired = room.members.Values.FirstOrDefault(item =>
                    !item.IsSpectator && !item.connected && !item.concededOnTimeout && item.reconnectWindow.IsExpired(now));
                if (expired == null) continue;
                if (room.config.PlayerCapacity > 2 && room.match != null) {
                    if (room.match.Ready && !room.match.Outcome.isFinished)
                        expired.concededOnTimeout = room.match.ApplyAction(new GameAction { type = GameActionType.Concede, playerId = expired.seat }).accepted;
                    continue;
                }
                OnlineRoomMember opponent = room.members.Values.FirstOrDefault(item => !item.IsSpectator && item.connected);
                string reason=$"选手未在 {ReconnectGraceSeconds:0} 秒内重连，本场比赛按弃权结束。";
                if(room.match!=null)EndRoomMatch(room,opponent?.seat??0,reason,opponent==null,true);
                else EndDisconnectedSeries(room,opponent?.seat??0,reason);
                continue;
            }

            // 大厅（无对局）：按席位租约回收。消失的 UDP 连接在 NGO 在线列表里会残留很久，
            // 因此以“连接不在列表”或“15 秒无任何消息（含心跳）”为准，命中即回收并广播
            if (PruneGoneLobbyMembers(room, connectedIds, now))
            {
                roomRegistry.RemoveIfEmpty(room.roomId);
                BroadcastLobby(room);
            }
        }
    }

    /// <summary>大厅席位租约清理：连接已消失或心跳租约过期的成员视为已离开。
    /// 返回是否有变更。</summary>
    private bool PruneGoneLobbyMembers(OnlineRoomState room, HashSet<ulong> connectedIds, double now)
    {
        if(room.RetainsPlayers)return false;
        bool changed = false;
        foreach (OnlineRoomMember member in room.members.Values.ToList())
        {
            if (!member.connected || member.isAi || member.clientId == NetworkManager.ServerClientId) continue;
            bool connectionGone = !connectedIds.Contains(member.clientId);
            bool leaseExpired = !messageGuard.WasSeenWithin(member.clientId, now, LobbyLeaseSeconds);
            if (!connectionGone && !leaseExpired) continue;
            member.connected = false;
            member.disconnectedAt=now;
            ReleaseLobbySeat(room, member);
            if(room.pod!=null)DisconnectPodSeat(room,member);
            clientLocations.Remove(member.clientId);
            outgoingViews.Remove(member.clientId);
            messageGuard.Remove(member.clientId);
            if (!connectionGone) networkManager.DisconnectClient(member.clientId, "Lobby lease expired");
            changed = true;
        }
        if (changed) { RemoveOrphanedAi(room); EnsureRoomHost(room); }
        return changed;
    }

    private void UpdateAutomaticReconnect(double now)
    {
        if (!reconnectingMatch || !automaticReconnectEnabled || IsConnected) return;
        if (clientReconnectWindow.IsExpired(now))
        {
            automaticReconnectEnabled = false;
            reconnectingMatch = false;
            IsInMatch = false;
            if (!HasLimitedSeat) OnlineClientProfileStore.SaveReconnectToken(currentProfileId,string.Empty,currentRoomId);
            ClearLobbyState();
            SetInteractionConnected(false);
            MatchEnded?.Invoke(new OnlineMatchEndedMessage { matchId = matchId, reason = "重连等待时间已过。" });
            SetStatus("重连等待时间已过。");
            return;
        }
        if ((networkManager != null && networkManager.IsListening) || now < nextReconnectAttemptAt) return;
        nextReconnectAttemptAt = now + ReconnectRetrySeconds;
        OnlineClientProfile profile = OnlineClientProfileStore.Load(currentProfileId);
        Connect(profile.address, profile.port, profile.displayName, profile.id, currentRoomId);
    }

    private bool TryGetParentMember(ulong clientId, out OnlineRoomState room, out OnlineRoomMember member)
    {
        room = null;
        member = null;
        return clientLocations.TryGetValue(clientId, out ClientLocation location)
            && roomRegistry.TryGet(location.roomId, out room)
            && room.members.TryGetValue(location.seat, out member)
            && member.clientId == clientId
            && member.connected;
    }

    private void BroadcastLobby(OnlineRoomState room)
    {
        if (room == null) return;
        // Membership/review/series changes invalidate the directory before
        // its next TCP request; a cached listing must not lag a lobby event.
        nextDirectorySnapshot=0;
        if (room.playDrawChooserSeat != 0 && !CanStartRoomMatch(room, room.hostSeat, out _)) room.playDrawChooserSeat = 0;
        var state = BuildLobbyState(room);
        state.supportsOpeningSeat = IsHost;
        var ai = room.members.Values.FirstOrDefault(member => member.isAi);
        foreach (var member in room.members.Values)
        {
            if (!member.connected || member.isAi) continue;
            if(room.pod!=null && (member.reviewing ||
                member.table!=null && (!member.table.config.GroupedBattle || member.table.match!=null)))continue;
            state.pod=room.pod?.View(room,member);
            state.tableSeat=room.draftParent==null ? 0 : member.seat;
            state.chatChannel = (member.origin ?? member).supportsChat ? ChatChannel(room, member) : null;
            bool host = member.seat == room.hostSeat && !member.IsSpectator;
            foreach (var player in state.players.Where(p => p.isAi))
            {
                var bot = room.members[player.seat];
                player.aiDeckName = host ? bot.deck?.name : null;
                player.aiDeckFingerprint = host ? bot.aiDeckFingerprint : null;
            }
            state.aiDeckName = host ? ai?.deck?.name : null;
            state.aiDeckFingerprint = host ? ai?.aiDeckFingerprint : null;
            Send(member.clientId, OnlineProtocol.Lobby, state);
        }
    }

    private static OnlineLobbyState BuildLobbyState(OnlineRoomState room)
    {
        EnsureRoomHost(room);
        var state = new OnlineLobbyState
        {
            roomId = room.roomId,
            hostSeat = room.hostSeat,
            supportsAiCheckCancellation = true,
            canAddDraftAi = room.draft != null && !room.draft.Started,
            playDrawChooserSeat = room.playDrawChooserSeat,
            aiPending = room.aiPending,
            config = room.config,
            series = CloneSeriesState(room.series)
        };
        foreach (OnlineRoomMember member in room.members.Values
                     .Where(item => item != null && (item.connected || room.KeepsSealedSeat(item)))
                     .OrderBy(item => item.seat))
        {
            state.players.Add(new OnlineLobbyPlayer
            {
                seat = member.seat,
                isAi = member.isAi,
                displayName = member.displayName,
                avatarId = member.avatarId,
                connected = member.connected,
                hasDeck = member.HasAcceptedDeck,
                ready = member.ready
            });
        }
        return state;
    }

    private static void EnsureRoomHost(OnlineRoomState room)
    {
        if (room == null) return;
        if (room.hostSeat > 0
            && room.members.TryGetValue(room.hostSeat, out OnlineRoomMember current)
            && current != null
            && !current.isAi && current.connected && (!room.RetainsPlayers || !current.IsSpectator))
        {
            return;
        }
        OnlineRoomMember next = room.members.Values
            .Where(item => item != null && !item.isAi && item.connected && (!room.RetainsPlayers || !item.IsSpectator))
            .OrderBy(item => item.seat)
            .FirstOrDefault();
        room.CancelPendingAiCheck();
        room.hostSeat = next?.seat ?? 0;
    }

    private static void ReleaseLobbySeat(OnlineRoomState room, OnlineRoomMember member)
    {
        if (!room.KeepsSealedSeat(member)) room.members.Remove(member.seat);
        else {
            member.ready = member.reviewing = member.sceneReady = member.restoring = false;
            member.reconnectWindow.Reset();
            room.playDrawChooserSeat = 0;
        }
        foreach (var gone in room.members.Values.Where(m => !m.connected && !room.KeepsSealedSeat(m)).ToArray())
            room.members.Remove(gone.seat);
        RemoveOrphanedAi(room);
        EnsureRoomHost(room);
    }

    private void SendToServer<T>(string type, T payload)
    {
        if (networkManager != null && networkManager.IsListening && networkManager.IsClient)
            Send(NetworkManager.ServerClientId, type, payload);
    }

    private void Send<T>(ulong clientId, string type, T payload, int errorVersion = OnlineProtocol.Version)
    {
        if (clientId == AiClientId) return;
        if (networkManager?.CustomMessagingManager == null) return;
        string payloadJson = payload == null ? string.Empty : payload is OnlineStateUpdateMessage or OnlineStartMatchMessage or OnlineResyncMessage or OnlineMatchEndedMessage ? ServerSnapshotJson.Serialize(payload) : JsonUtility.ToJson(payload);
        outgoingViews.TryGetValue(clientId, out var stream);
        if (OnlineStateStreamBoundary(type)) stream?.Reset();
        var update = payload as OnlineStateUpdateMessage;
        var envelope = stream != null && update != null
            ? stream.Encode(payloadJson, update.view) : OnlineEnvelopeCodec.Encode(type, payloadJson);
        if (type == OnlineProtocol.Error) envelope.version = errorVersion;
        string json = JsonUtility.ToJson(envelope);
        if (json.Length > OnlineMessageGuard.MaxEnvelopeCharacters)
        {
            if (type == OnlineProtocol.SubmitDeck || type == OnlineProtocol.ConfigureAi)
            {
                SetStatus("牌组数据过大，无法提交。", type == OnlineProtocol.SubmitDeck ? "invalid-deck" : "invalid-ai");
                return;
            }
            if (IsServer && clientLocations.TryGetValue(clientId, out ClientLocation location)
                && roomRegistry.TryGet(location.roomId, out OnlineRoomState room))
                SetRoomStatus(room, $"拒绝向玩家 {location.seat} 发送过大的 {type} 消息。");
            else SetStatus($"拒绝发送过大的 {type} 消息。");
            return;
        }
        using var writer = new FastBufferWriter(Mathf.Max(256, json.Length * 2 + 16), Allocator.Temp);
        writer.WriteValueSafe(json);
        networkManager.CustomMessagingManager.SendNamedMessage(
            OnlineProtocol.MessageName, clientId, writer, NetworkDelivery.ReliableFragmentedSequenced);
        if (update != null) stream?.Remember(payloadJson, update.view);
    }

    private void RejectClient(ulong clientId, string code, string message, int errorVersion = OnlineProtocol.Version)
    {
        Send(clientId, OnlineProtocol.Error, new OnlineErrorMessage { code = code, message = message }, errorVersion);
        networkManager.DisconnectClient(clientId, message);
    }

    private void RejectAction(ulong clientId, long requestId, string message)
    {
        Send(clientId, OnlineProtocol.ActionRejected, new OnlineErrorMessage
        {
            requestId = requestId,
            code = "action-rejected",
            message = message
        });
    }

    private static T Deserialize<T>(OnlineEnvelope envelope) where T : class
    {
        if (envelope == null || string.IsNullOrEmpty(envelope.payload)) return null;
        try { return typeof(T)==typeof(OnlineStateUpdateMessage)||typeof(T)==typeof(OnlineStartMatchMessage)||typeof(T)==typeof(OnlineResyncMessage)||typeof(T)==typeof(OnlineMatchEndedMessage) ? ServerSnapshotJson.Deserialize<T>(envelope.payload) : JsonUtility.FromJson<T>(envelope.payload); }
        catch { return null; }
    }

    private static bool ValidateTeamDeck(OnlineRoomState room,int seat,DeckDefinition submitted,out string error)
    {
        error=string.Empty;
        if(room.config.skipDeckCheck || !room.config.twoHeadedGiant || room.config.formatId=="commander")return true;
        int mate=(seat%2==0)?seat-1:seat+1;
        room.members.TryGetValue(mate,out var teammate);
        return ValidateTeamCopies(submitted,teammate?.deck,room.config.formatId,out error);
    }

    private static bool ValidateTeamCopies(DeckDefinition submitted,DeckDefinition teammate,string format,out string error)
    {
        error=string.Empty;
        if (format == "none" || teammate == null) return true;
        var db = CardDatabaseRepository.LoadAll();
        var teamNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in EnumerateDeckEntries(teammate)) {
            var card = DeckRepository.ResolveCard(entry, db);
            if (card != null && !card.HasSupertype(CardSupertype.Basic))
                teamNames.Add(DeckRepository.GetCopyLimitKey(entry, card));
        }
        foreach (var entry in EnumerateDeckEntries(submitted)) {
            var card = DeckRepository.ResolveCard(entry, db);
            if (card == null || card.HasSupertype(CardSupertype.Basic)) continue;
            if (teamNames.Contains(DeckRepository.GetCopyLimitKey(entry, card))) {
                error = $"双头巨人同队的两位玩家不能同时使用《{GamePreferences.CardFaceName(card.cardName)}》。";
                return false;
            }
        }
        return true;
    }

    internal static bool ValidateCommanderBracket(DeckDefinition deck, OnlineRoomConfig config, out string error)
    {
        error=null;
        if (config?.skipDeckCheck == true || config?.formatId!="commander" || deck==null) return true;
        int declared=DeckCommander.EffectiveBracket("commander",deck.commanderBracket);
        int room=DeckCommander.EffectiveBracket("commander",config.commanderBracket);
        int bracket=room==0 ? declared : declared==0 ? room : Math.Min(room,declared);
        if (!CommanderBracketReview.IsRestricted(bracket)) return true;
        string reason=CommanderBracketReview.Evaluate(deck,CardDatabaseRepository.LoadAll(),bracket).Violation(bracket);
        if (reason==null) return true;
        error=$"指挥官 {bracket} 级分级检查未通过。{reason}";
        return false;
    }

    private readonly DeckFormatLegality roomLegality = new DeckFormatLegality();
    private bool ValidateDeck(DeckDefinition deck, OnlineRoomConfig config, out string error, SealedPool pool = null)
    {
        if (!OnlineMessageGuard.ValidateDeckShape(deck, out error)) return false;
        if (DraftRegistration.HasData(deck.draftSetup) && (pool == null || !LimitedDraft.IsDraft(config?.formatId))) {
            error = "只有本次轮抓的牌组可以携带轮抓记录。";
            return false;
        }
        IReadOnlyList<CardDefinition> cards = CardDatabaseRepository.LoadAll();
        string format = string.IsNullOrEmpty(config?.formatId) ? "none" : config.formatId;
        foreach (DeckEntry entry in EnumerateDeckEntries(deck))
        {
            CardDefinition card = DeckRepository.ResolveCard(entry, cards);
            if (card == null)
            {
                error = $"无法唯一映射牌组条目 {(string.IsNullOrWhiteSpace(entry.PrintingKey) ? "旧本地 ID " + entry.cardId : entry.PrintingKey)}；请修正缺失或歧义条目。";
                return false;
            }
            if (card.customContent && config?.allowCustomContent != true)
            {
                error = $"房间未允许自定义内容：{card.PrintingKey}。";
                return false;
            }
            if (config?.skipDeckCheck != true && config?.allowedSetCodes != null && config.allowedSetCodes.Count > 0
                && !config.allowedSetCodes.Exists(code =>
                    string.Equals(code, card.setCode, StringComparison.OrdinalIgnoreCase)))
            {
                error = $"房间未允许系列 {card.setCode}。";
                return false;
            }
        }
        if (SealedPool.Supports(format)) {
            if (pool == null || pool.format != format) { error = "缺少本场现开牌池。"; return false; }
            return pool.Accepts(deck, out error);
        }
        if (config?.skipDeckCheck == true) return true;
        if (config?.twoHeadedGiant == true && !config.UnrestrictedGiant && format != "commander") {
            if (DeckRepository.GetTotalCount(deck, true) != 0 || DeckCompanion.Has(deck)) {
                error = "构筑双头巨人赛事不允许备牌或从备牌指定行侣。";
                return false;
            }
            foreach (var entry in EnumerateDeckEntries(deck)) {
                var card = DeckRepository.ResolveCard(entry, cards);
                if (card.cardName == "Erayo, Soratami Ascendant") {
                    error = "《入圣空民伟代》在构筑双头巨人中禁用。";
                    return false;
                }
            }
        }
        bool commandFormat=DeckCommander.IsFormat(format);
        if(!commandFormat&&DeckCommander.Has(deck)){error="当前房间赛制不使用主将。";return false;}
        if(commandFormat){
            if(deck.commanders==null||deck.cards==null||deck.sideboard==null){error="主将牌组分区缺失。";return false;}
            int commanders=deck.commanders.Sum(e=>e.count);
            if(commanders<1||commanders>(format=="brawl"?1:2)||deck.commanders.Any(e=>e.count!=1)){
                error=format=="brawl"?"争锋必须指定一位主将。":"必须指定一位主将或合法的共同主将。";return false;
            }
            if(deck.cards.Sum(e=>e.count)+commanders!=100){error="主牌与主将合计必须为100张。";return false;}
            if(deck.sideboard.Sum(e=>e.count)!=(DeckCompanion.Has(deck)?1:0)){
                error="此赛制没有备牌；统帅区外只可保留指定的行侣。";return false;
            }
            if(format!="commander" && ((deck.attractions?.Count??0)>0||(deck.contraptions?.Count??0)>0)){error="此赛制不使用游乐设施或装置辅助牌组。";return false;}
        }
        if(!DeckCompanion.ValidateReference(deck,cards,out error))return false;
        bool authorizedPool=config?.authorizedSeriesPool!=null&&HaveSameCardPool(config.authorizedSeriesPool,deck)
            &&HaveSameEntries(config.authorizedSeriesPool.commanders,deck.commanders);
        if (!DeckAuxiliary.Validate(deck, cards, out error,authorizedPool ? config.authorizedSeriesPool : null)) return false;
        if (format != "commander" && Array.IndexOf(DeckFormatLegality.OnlineKeys, format) < 0) { error = "不支持的房间赛制。"; return false; }
        if (format != "none" && !(commandFormat && config.noCommanderBanlist))
        {
            try { roomLegality.PrepareForValidation(format, cards);if(format=="duelcommander")roomLegality.PrepareForValidation("vintage",cards); }
            catch (Exception e) { error = "无法读取赛制规则：" + e.Message; return false; }
            var counts = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            foreach (var entry in EnumerateDeckEntries(deck))
            {
                var card = DeckRepository.ResolveCard(entry, cards);
                if (card == null || card.customContent) continue; // Custom content has its separate room permission below.
                counts.TryGetValue(card.cardName, out int count); counts[card.cardName] = count + entry.count;
                string legality = roomLegality.Get(card, format, DeckFormatLegality.Current, deck.commanders.Contains(entry), DeckCompanion.IsSelected(deck,entry));
                if(format=="duelcommander"&&roomLegality.Get(card,"vintage",DeckFormatLegality.Current) is "not_legal" or "banned" or "unknown"){
                    error=$"卡牌 {card.cardName} 不属于法禁的纸牌卡池。";return false;
                }
                if (legality == "banned" || legality == "not_legal" || legality == "unknown" || legality == "restricted" && counts[card.cardName] > 1 && !authorizedPool)
                { error = $"卡牌 {card.cardName} 不符合房间赛制。"; return false; }
            }
        }
        if (!ValidateCommanderBracket(deck,config,out error)) return false;
        DeckDefinition copy = CloneDeck(deck);
        copy.format=format;
        if(!authorizedPool)DeckRepository.EnforceCopyLimits(copy, cards);
        copy.format=deck.format;
        List<CardDefinition> runtime = DeckRepository.BuildRuntimeDeck(copy, cards, out string warning);
        // Only the host's series-removal config can lower the minimum to zero.
        // An emptied registered pool must reach the normal empty-library loss.
        if (runtime.Count == 0 && config?.minimumMainDeckSize != 0)
        {
            error = string.IsNullOrEmpty(warning) ? "牌组没有有效卡牌。" : warning;
            return false;
        }
        int mainCount = DeckRepository.GetTotalCount(deck, false);
        int sideboardCount = DeckRepository.GetTotalCount(deck, true);
        int minimumMain = commandFormat?100-deck.commanders.Sum(e=>e.count):Math.Max(0, config?.minimumMainDeckSize ?? 60);
        int maximumSideboard = commandFormat?(DeckCompanion.Has(deck)?1:0):Math.Max(0, config?.maximumSideboardSize ?? 15);
        // Leave seven cards after the ante, even after losing every
        // previous game that could still leave this series in progress.
        if (config?.useAnte == true)
        {
            int priorLosses = authorizedPool ? 0 : OnlineSeriesState.NormalizeBestOf(config.bestOf) / 2;
            minimumMain = Math.Max(minimumMain, 8 + priorLosses);
        }
        if (mainCount < minimumMain)
        {
            error = $"主牌至少需要 {minimumMain} 张，当前为 {mainCount} 张。";
            return false;
        }
        if (sideboardCount > maximumSideboard)
        {
            error = $"备牌至多允许 {maximumSideboard} 张，当前为 {sideboardCount} 张。";
            return false;
        }
        if (JsonUtility.ToJson(deck) != JsonUtility.ToJson(copy))
        {
            error = "牌组包含无效项目或违反复制数量限制。";
            return false;
        }
        return true;
    }

    internal static bool ValidateSideboardPool(
        DeckDefinition registeredDeck,
        DeckDefinition submittedDeck,
        OnlineRoomConfig config,
        out string error)
    {
        error = null;
        if(config?.formatId=="duelcommander"){
            if(!CountsEqual(BuildEntryCounts(registeredDeck.cards,registeredDeck.commanders),BuildEntryCounts(submittedDeck.cards,submittedDeck.commanders))
                ||!HaveSameEntries(registeredDeck.sideboard,submittedDeck.sideboard)
                ||!HaveSameEntries(registeredDeck.attractions,submittedDeck.attractions)
                ||!HaveSameEntries(registeredDeck.contraptions,submittedDeck.contraptions)
                ||!HaveSameEntries(DeckCompanion.Has(registeredDeck)?new List<DeckEntry>{registeredDeck.companion}:null,DeckCompanion.Has(submittedDeck)?new List<DeckEntry>{submittedDeck.companion}:null)){
                error="法禁局间只可从原注册的100张牌中更换主将，其他卡池和行侣必须保持不变。";return false;
            }
            return true;
        }
        if (!HaveSameEntries(registeredDeck.commanders, submittedDeck.commanders)
            || !HaveSameCardPool(registeredDeck, submittedDeck))
        {
            error = "局间换备只能在本轮注册的主牌与备牌之间交换卡牌。";
            return false;
        }
        return true;
    }

    private static bool HaveSameCardPool(DeckDefinition first, DeckDefinition second)
    {
        Dictionary<string, int> firstPool = BuildEntryCounts(first?.cards, first?.sideboard);
        Dictionary<string, int> secondPool = BuildEntryCounts(second?.cards, second?.sideboard);
        return CountsEqual(firstPool, secondPool)
            && HaveSameEntries(first?.attractions, second?.attractions)
            && HaveSameEntries(first?.contraptions, second?.contraptions);
    }

    private static bool HaveSameEntries(List<DeckEntry> first, List<DeckEntry> second)
    {
        return CountsEqual(BuildEntryCounts(first), BuildEntryCounts(second));
    }

    private static Dictionary<string, int> BuildEntryCounts(params List<DeckEntry>[] groups)
    {
        var counts = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        if (groups == null) return counts;
        for (int groupIndex = 0; groupIndex < groups.Length; groupIndex++)
        {
            List<DeckEntry> entries = groups[groupIndex];
            if (entries == null) continue;
            for (int i = 0; i < entries.Count; i++)
            {
                DeckEntry entry = entries[i];
                if (entry == null || entry.count <= 0) continue;
                string key = !string.IsNullOrEmpty(entry.PrintingKey)
                    ? entry.PrintingKey.ToUpperInvariant()
                    : $"ID:{entry.cardId}";
                counts.TryGetValue(key, out int count);
                counts[key] = count + entry.count;
            }
        }
        return counts;
    }

    private static bool CountsEqual(Dictionary<string, int> first, Dictionary<string, int> second)
    {
        if (first.Count != second.Count) return false;
        foreach (KeyValuePair<string, int> pair in first)
            if (!second.TryGetValue(pair.Key, out int count) || count != pair.Value) return false;
        return true;
    }

    private static IEnumerable<DeckEntry> EnumerateDeckEntries(DeckDefinition deck)
    {
        if (deck?.commanders != null)
            for (int i = 0; i < deck.commanders.Count; i++) if (deck.commanders[i] != null) yield return deck.commanders[i];
        if (deck?.cards != null)
            for (int i = 0; i < deck.cards.Count; i++) if (deck.cards[i] != null) yield return deck.cards[i];
        if (deck?.sideboard != null)
            for (int i = 0; i < deck.sideboard.Count; i++) if (deck.sideboard[i] != null) yield return deck.sideboard[i];
        if (deck?.attractions != null)
            for (int i = 0; i < deck.attractions.Count; i++) if (deck.attractions[i] != null) yield return deck.attractions[i];
        if (deck?.contraptions != null)
            for (int i = 0; i < deck.contraptions.Count; i++) if (deck.contraptions[i] != null) yield return deck.contraptions[i];
    }

    private static OnlineRoomConfig SanitizeRoomConfig(OnlineRoomConfig source)
    {
        var result = new OnlineRoomConfig
        {
            startingLife = Math.Max(1, Math.Min(200, source?.startingLife ?? 20)),
            firstPlayerSeat = 0,
            bestOf = OnlineSeriesState.NormalizeBestOf(source?.bestOf ?? 1),
            formatId = string.IsNullOrEmpty(source?.formatId) ? "none" : source.formatId,
            planechase = source?.planechase == true,
            twoHeadedGiant = source?.twoHeadedGiant == true && OnlineRoomConfig.AllowsGiant(source.formatId),
            commanderTableSize = source?.AllowsCommanderSize == true && source.commanderTableSize is 3 or 5
                ? source.commanderTableSize : 4,
            commanderBracket = DeckCommander.EffectiveBracket(source?.formatId, source?.commanderBracket ?? 0),
            noCommanderBanlist = source?.noCommanderBanlist == true && DeckCommander.IsFormat(source.formatId),
            commanderEvent = OnlineRoomConfig.EventFor(source?.formatId, source?.commanderEvent),
            minimumMainDeckSize = Math.Max(1, Math.Min(250, source?.minimumMainDeckSize ?? 60)),
            maximumSideboardSize = Math.Max(0, Math.Min(30, source?.maximumSideboardSize ?? 15)),
            allowCustomContent = source?.allowCustomContent == true,
            useAnte = source?.useAnte == true,
            noShuffle = source?.noShuffle == true
        };
        if (SealedPool.Supports(result.formatId)) {
            result.draftDoublePick = LimitedDraft.IsDraft(result.formatId) && source.draftDoublePick;
            if (LimitedDraft.IsDraft(result.formatId))
                result.draftSeats = LimitedDraft.TableSeats(result.formatId,result.draftDoublePick,source.draftSeats,source.sealedBoosters);
            result.draftPod = LimitedDraft.IsDraft(result.formatId) && source.draftPod;
            result.sealedBoosters = SealedPool.Recipe(result.formatId, source.sealedBoosters);
            result.twoHeadedGiant = result.planechase = result.noShuffle = false;
            result.minimumMainDeckSize = SealedPool.Minimum;
            result.maximumSideboardSize = OnlineMessageGuard.MaxDeckCards;
            result.allowCustomContent = result.useAnte = false;
            if (result.ConspiracyDraft) {
                result.requireFullDraft=source.requireFullDraft;
                result.draftPod=true;
                result.startingLife=20;
                result.bestOf=1;
            }
            if (result.formatId == LimitedDraft.Commander) {
                result.requireFullDraft = source.requireFullDraft;
                result.draftPod = result.draftDoublePick = true;
                result.minimumMainDeckSize = 60;
                result.startingLife = 40;
                result.bestOf = 1;
            }
            return result;
        }
        result.useAnte &= OnlineRoomConfig.AllowsAnte(result.formatId, result.allowCustomContent);
        if(DeckCommander.IsFormat(result.formatId)){
            result.startingLife=result.formatId=="commander"?40:result.formatId=="brawl"?25:20;
            if(result.commanderEvent==OnlineRoomConfig.Loki)result.startingLife=60;
            result.minimumMainDeckSize=99;result.maximumSideboardSize=1;
            result.allowCustomContent=false;result.useAnte=false;
            if(result.formatId!="duelcommander")result.bestOf=1;
        }
        if (result.twoHeadedGiant) {
            result.startingLife=OnlineRoomConfig.GiantStartingLife(result.formatId);
            result.bestOf=1;
            result.commanderEvent="";
            if (result.formatId != "commander") {
                result.minimumMainDeckSize = Math.Max(60, result.minimumMainDeckSize);
                result.maximumSideboardSize = result.UnrestrictedGiant ? Math.Min(15, result.maximumSideboardSize) : 0;
            }
        }
        if (source?.allowedSetCodes == null) return result;
        for (int i = 0; i < source.allowedSetCodes.Count && result.allowedSetCodes.Count < 64; i++)
        {
            string code = (source.allowedSetCodes[i] ?? string.Empty).Trim().ToUpperInvariant();
            if (code.Length > 0 && code.Length <= 16 && !result.allowedSetCodes.Contains(code))
                result.allowedSetCodes.Add(code);
        }
        return result;
    }

    private static OnlineRoomConfig CloneRoomConfig(OnlineRoomConfig source)
    {
        return JsonUtility.FromJson<OnlineRoomConfig>(JsonUtility.ToJson(source ?? new OnlineRoomConfig()));
    }

    private static OnlineSeriesState CloneSeriesState(OnlineSeriesState source)
    {
        return source == null
            ? new OnlineSeriesState()
            : JsonUtility.FromJson<OnlineSeriesState>(JsonUtility.ToJson(source));
    }

    private void RefreshServerMatchFlag()
    {
        IsInMatch = SessionRooms().Any(room => room.match != null && (!IsHost || room.draftParent==null ||
            room.members.Values.Any(p=>p.connected && p.clientId==NetworkManager.ServerClientId)));
    }

    private bool StartRoomDirectory(ushort port)
    {
        roomDirectory?.Dispose();roomDirectory=null;
        try {roomDirectory=new OnlineRoomDirectoryServer(port, LoopbackServer);nextDirectorySnapshot=0;return true;}
        catch(System.Net.Sockets.SocketException){SetStatus("房间查询端口已被占用，请更换端口后建立房间。");return false;}
    }
    private void Shutdown()
    {
        starts.Clear();
        StopLocalAiMatch();
        ArchiveOpenServerMatches();
        ClearReplayTransfers();
        FlushServerReplayArchives();
        roomDirectory?.Dispose();roomDirectory=null;
        ClearReplayReceivers();
        if (networkManager != null)
        {
            if (handlersRegistered)
            {
                networkManager.OnClientConnectedCallback -= OnClientConnected;
                networkManager.OnClientDisconnectCallback -= OnClientDisconnected;
                handlersRegistered = false;
            }
            if (networkManager.IsListening)
            {
                // NGO 的 Shutdown 是异步的：立即销毁对象会在断开包发出前拆掉传输层，
                // 对端收不到断开通知（座位残留、再进被拒、ObjectDisposedException 的根源）。
                // 保留对象，由 Update 确认关闭完成后再销毁。
                networkManager.Shutdown();
                shuttingDownManager = networkManager;
            }
            else if (networkManager.gameObject != null)
            {
                Destroy(networkManager.gameObject);
            }
        }
        networkManager = null;
        transport = null;
        matchId = string.Empty;
        reconnectingMatch = false;
        automaticReconnectEnabled = false;
        connectedToLanHost = false;
        clientReconnectWindow.Reset();
        clientLocations.Clear();
        outgoingViews.Clear();
        incomingView.Reset();
        roomRegistry.Dispose();
    }

    private void SetStatus(string status, string code = null)
    {
        if (code == "invalid-ai") ClearAiSubmission();
        StatusCode = code;
        Debug.Log($"[Online][room={currentRoomId}][match={(string.IsNullOrEmpty(matchId) ? "lobby" : matchId)}] {status}");
        StatusChanged?.Invoke(status);
    }

    private void ClearLobbyState()
    {
        IsPreparingMatch=false;
        clientRegisteredDeck=null;
        LocalDraftHand=null;
        serverDraftAbilities=serverDraftAgendas=false;
        LocalSealedPool=null;
        ChangeChatChannel(null);
        LobbyState = null;
        ObserveAiLobby(null);
        LobbyChanged?.Invoke(null);
    }

    private void SetRoomStatus(OnlineRoomState room, string status)
    {
        StatusCode = null;
        string roomId = room?.roomId ?? "unknown";
        string roomMatchId = room?.match?.MatchId;
        Debug.Log($"[Online][room={roomId}][match={(string.IsNullOrEmpty(roomMatchId) ? "lobby" : roomMatchId)}] {status}");
        StatusChanged?.Invoke(status);
    }

    private static string ShortHash(string value)
    {
        if (string.IsNullOrEmpty(value)) return "none";
        return value.Length <= 12 ? value : value.Substring(0, 12);
    }

    private void SetInteractionConnected(bool connected)
    {
        OnlineClientInteractionState previous = actionGate.State;
        actionGate.SetConnected(connected);
        if (previous != actionGate.State) NotifyInteractionStateChanged();
    }

    private void NotifyInteractionStateChanged()
    {
        InteractionStateChanged?.Invoke(actionGate.State);
    }

    private static string NormalizeDisplayName(string value)
    {
        string result = string.IsNullOrWhiteSpace(value) ? "Player" : value.Trim();
        return result.Length <= OnlineMessageGuard.MaxDisplayNameCharacters
            ? result
            : result.Substring(0, OnlineMessageGuard.MaxDisplayNameCharacters);
    }

    internal static bool HasArgument(string value)
    {
        return Environment.GetCommandLineArgs().Any(arg => string.Equals(arg, value, StringComparison.OrdinalIgnoreCase));
    }

    private static ushort ReadPortArgument(ushort fallback = DefaultPort)
    {
        string[] args = Environment.GetCommandLineArgs();
        for (int i = 0; i < args.Length - 1; i++)
        {
            if (string.Equals(args[i], "-port", StringComparison.OrdinalIgnoreCase)
                && ushort.TryParse(args[i + 1], out ushort port)) return port;
        }
        return fallback == 0 ? (ushort)DefaultPort : fallback;
    }

    private static DeckDefinition CloneDeck(DeckDefinition source)
    {
        return source == null ? null : JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(source));
    }
}
