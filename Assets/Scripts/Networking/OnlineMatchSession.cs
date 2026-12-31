using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Diagnostics;
using System.IO;
using System.Threading.Tasks;
using UnityEngine;

/// <summary>Owns one persistent match engine process and separately projected seat snapshots.</summary>
public sealed class OnlineMatchSession : IDisposable
{
#if UNITY_EDITOR || DEVELOPMENT_BUILD
    // Opt-in validation may configure initial positions before the native worker starts.
    internal static Action<ProcessStartInfo,string> ValidationBeforeStart;
#endif
    private static readonly HashSet<OnlineMatchSession> activeSessions = new HashSet<OnlineMatchSession>();
    private static readonly HashSet<Task> stoppingWorkers = new HashSet<Task>();
    static OnlineMatchSession()
    {
        Application.quitting += DisposeAll;
#if UNITY_EDITOR
        UnityEditor.AssemblyReloadEvents.beforeAssemblyReload += DisposeAll;
        UnityEditor.EditorApplication.quitting += DisposeAll;
#endif
    }
    // Only Linux dedicated servers opt in. Each relay has its own stdin/stdout
    // and a separate SA child. The parent never sees a match configuration.
    private static Process catalogHost;
    private static string catalogAddress;
    private static bool UseCatalogHost(ProcessStartInfo start)
    {
        if (Application.platform is not (RuntimePlatform.LinuxPlayer or RuntimePlatform.LinuxServer) ||
            !OnlineMatchService.HasArgument("-mtgb-server") || !OnlineMatchService.HasArgument("-sa-shared")) return false;
        idleSince = -1;
        string relay = start.FileName + "-relay";
        if (!File.Exists(relay)) throw new FileNotFoundException("缺少共享卡库启动程序。", relay);
        if (catalogHost == null || catalogHost.HasExited)
        {
            catalogHost?.Dispose();
            catalogHost = null;
            catalogAddress = "mtgb." + Guid.NewGuid().ToString("N");
            var launch = new ProcessStartInfo(start.FileName, "--match-host")
            {
                WorkingDirectory = Path.GetDirectoryName(start.FileName),
                UseShellExecute = false, CreateNoWindow = true
            };
            launch.EnvironmentVariables["MTGB_SA_HOST"] = catalogAddress;
            catalogHost = Process.Start(launch) ?? throw new IOException("共享卡库启动失败。");
        }
        start.EnvironmentVariables["MTGB_SA_HOST"] = catalogAddress;
        start.FileName = relay;
        return true;
    }

    private static double idleSince = -1;
    internal static void ReleaseIdleCatalog(double now)
    {
        if (catalogHost == null || activeSessions.Count != 0) return;
        if (idleSince < 0) idleSince = now;
        if (now - idleSince >= 15) StopCatalog();
    }

    private static void StopCatalog()
    {
        if (catalogHost == null) return;
        try { if (!catalogHost.HasExited) catalogHost.Kill(); }
        catch (Exception error) { UnityEngine.Debug.LogWarning("共享卡库退出：" + error.Message); }
        finally { catalogHost.Dispose(); catalogHost = null; }
    }

    private static void DisposeAll()
    {
        var sessions = activeSessions.ToArray();
        foreach (OnlineMatchSession session in sessions) session.Dispose();
        // Exit/reload may unload managed tasks. Normal match disposal never waits.
        Task[] stopping; lock (stoppingWorkers) stopping = stoppingWorkers.ToArray();
        try { Task.WaitAll(stopping, 4000); }
        catch (AggregateException error) { UnityEngine.Debug.LogWarning("SA 退出清理：" + error.Message); }
        finally { StopCatalog(); }
    }
    [Serializable] internal sealed class SessionOptions
    {
        public bool auditLibrary = true, physicalShuffle = true, skipDeckCheck, commanderDraft;
        public int minimumMainDeckSize, maximumSideboardSize;
    }
    [Serializable] internal sealed class StartConfig
    {
        public string session;
        public string formatId;
        public SessionOptions sessionOptions;
        public bool twoHeadedGiant, planechase;
        public string commanderEvent;
        public int seed, startingLife, firstPlayerSeat, aiSeat;
        public int[] aiSeats;
        public bool useAnte, localPractice;
        public bool noShuffle;
        public string shuffleAuditFile, runtimeHash, roomId;
        public int gameNumber;
        public DeckDefinition[] decks;
    }
    private readonly ConcurrentQueue<string> incoming = new ConcurrentQueue<string>();
    private readonly ConcurrentQueue<string> diagnostics = new ConcurrentQueue<string>();
    private bool diagnosticsWritten;
    private readonly OnlinePlayerViewState[] views;
    private Process process;
    private SessionShuffleAudit libraryAudit;
    private readonly TaskCompletionSource<bool> stdoutClosed = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
    private Task workerShutdown = Task.CompletedTask;
    [Serializable] private sealed class ShutdownMessage { public string type = "shutdown", session; }
    private string configPath;
    private bool disposed, inputPending, workerStopping;
    private int saDuelConcededSeat;
    private int voteEpoch, voteWindow, heroVoters, heroVotes, voteTurn, voteRestart;
    private string votePhase;
    private readonly int[] aiSeats;
    private readonly Stopwatch startup = Stopwatch.StartNew();
    // A prepared puzzle has not been polled or recorded yet. Start its replay
    // clock and startup timeout when the player actually enters the challenge.
    internal void BeginPreparedPuzzle() => startup.Restart();
    internal void SetPuzzleEditorPaused(bool paused)
    {
        if (paused) startup.Stop();
        else startup.Start();
    }
    // Record immutable seat views, including authority-only changes between worker requests.
    private readonly MatchReplayRecorder snapshotReplay;
    public bool IsSa { get; }
    private const string EngineName = "SA";
    public RecordedMatchReplay CompleteReplay(string[] players, int game, int bestOf, int winner, string reason)
    {
        return snapshotReplay.Complete(players,game,bestOf,winner,reason);
    }
    public string MatchId { get; }
    public int RandomSeed { get; }
    // Authority-local path, deliberately absent from lobby/view/replay payloads.
    public string ShuffleAuditFile { get; }
    public long AppliedSequence { get; private set; }
    internal (ulong client, long request, double deadline) PendingReceipt;
    public string Failure { get; private set; }
    public bool Ready { get; private set; }
    internal bool IsRogue { get; }
    internal string RogueOpponent { get; }

    public OnlineMatchSession(string matchId, DeckDefinition first, DeckDefinition second, int seed, OnlineRoomConfig config = null, string roomId = null, int gameNumber = 1, int aiSeat = 0, bool localPractice = false, string localPuzzle = null)
        : this(matchId, new[] { first, second }, seed, config, roomId, gameNumber, aiSeat, localPractice, localPuzzle) { }

    public OnlineMatchSession(string matchId, DeckDefinition[] decks, int seed, OnlineRoomConfig config, string roomId, int gameNumber, int aiSeat = 0, bool localPractice = false, string localPuzzle = null, int[] aiSeats = null)
        : this(null, matchId, decks, seed, config, roomId, gameNumber, aiSeat, localPractice, localPuzzle, aiSeats)
    {
    }

    internal OnlineMatchSession(ExpeditionBattle expeditionBattle, string matchId, DeckDefinition[] decks, int seed,
        OnlineRoomConfig config, string roomId, int gameNumber, int aiSeat = 0, bool localPractice = false,
        string localPuzzle = null, int[] aiSeats = null)
    {
        config ??= new OnlineRoomConfig { firstPlayerSeat = 1 };
        if (decks == null || decks.Length != config.PlayerCapacity || decks.Any(deck => deck == null))
            throw new ArgumentException("每个席位都需要一副牌组。", nameof(decks));
        views = new OnlinePlayerViewState[decks.Length];
        this.aiSeats = aiSeats?.Distinct().ToArray() ?? (aiSeat == 0 ? Array.Empty<int>() : new[] { aiSeat });
        if (this.aiSeats.Any(s => s < 1 || s > decks.Length) || this.aiSeats.Length == decks.Length)
            throw new ArgumentException("Invalid AI seats.", nameof(aiSeats));
        MatchId = string.IsNullOrWhiteSpace(matchId) ? Guid.NewGuid().ToString("N") : matchId;

        RandomSeed = seed;
        IsRogue = expeditionBattle != null;
        RogueOpponent = expeditionBattle?.opponent;
        if (expeditionBattle != null && config.firstPlayerSeat == 0)
            throw new ArgumentException("远征开局需要指定先手。", nameof(config));
        var campaignDecks = expeditionBattle != null && localPractice && localPuzzle == null &&
            this.aiSeats.SequenceEqual(new[]{2}) && config.formatId == "none" && config.firstPlayerSeat is 1 or 2
            ? OnlineMatchService.SaExpeditionDecks(expeditionBattle) : null;
        if (campaignDecks != null) decks = campaignDecks;
        var puzzle = localPractice && !IsRogue && localPuzzle != null && decks.Length == 2 &&
            config.formatId == "none" && config.firstPlayerSeat is 1 or 2 && this.aiSeats.SequenceEqual(new[] { 2 }) &&
            config.localTable == null && string.IsNullOrEmpty(config.publicTable) && !config.twoHeadedGiant &&
            !config.useAnte && !config.planechase && string.IsNullOrEmpty(config.commanderEvent)
            ? OnlineMatchService.SaPuzzleOpening(localPuzzle) : null;
        if ((config.localTable != null || !string.IsNullOrEmpty(config.publicTable)) &&
            !localPractice && !SaRoomTable.IsAuthorized(config))
            throw new ArgumentException(SaTableSetup.Unavailable);
        if (campaignDecks == null && puzzle == null && (IsRogue || localPuzzle != null ||
            !(config.ConspiracyDraft && config.conspiracyTableSize!=0 ? OnlineMatchService.CanUseSaConspiracy(config,decks) :
              (config.commanderDraft || config.formatId == "commander" && !config.twoHeadedGiant) ? OnlineMatchService.CanUseSaCommander(config,decks) :
              decks.Length == 4 ? OnlineMatchService.CanUseSaFour(config, decks) :
              decks.Length == 2 && OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))))
            throw new ArgumentException(OnlineMatchService.SaOpeningError());
        ShuffleAuditFile = Path.Combine(Application.persistentDataPath, "ShuffleAudits", "SA", Guid.NewGuid().ToString("N") + ".jsonl.gz");
        for (int i = 0; i < views.Length; i++)
        {
            views[i] = new OnlinePlayerViewState { matchId = MatchId, viewerSeat = i + 1,
                forge = new DuelSeatView { seat = i + 1, formatId = config.formatId, phase = "Starting " + EngineName } };
            views[i].SealHash();
        }
        string directory = Path.Combine(Application.persistentDataPath, "SaSessions", Guid.NewGuid().ToString("N"));
        configPath = Path.Combine(directory, "start.json");
        var opening = JsonUtility.ToJson(new StartConfig {
            session = MatchId, formatId = campaignDecks != null ? "expedition" : config.formatId, seed = seed, startingLife = config.startingLife,
            twoHeadedGiant = config.twoHeadedGiant, planechase = config.planechase,
            commanderEvent = OnlineRoomConfig.EventFor(config.formatId, config.commanderEvent),
            firstPlayerSeat = config.firstPlayerSeat, useAnte = config.useAnte, decks = DraftRegistration.ForMatch(config.formatId, decks),
            noShuffle = config.noShuffle, aiSeat = aiSeat, aiSeats = this.aiSeats, localPractice = localPractice,
            shuffleAuditFile = ShuffleAuditFile, runtimeHash = OnlineMatchService.SaDigest,
            sessionOptions = new SessionOptions {
                skipDeckCheck = config.skipDeckCheck, commanderDraft = config.commanderDraft,
                minimumMainDeckSize = config.minimumMainDeckSize,
                maximumSideboardSize = config.maximumSideboardSize
            },
            roomId = roomId, gameNumber = gameNumber
        });
        if (config.planechase || config.localTable != null)
            opening = SaTableSetup.Opening(opening, config);
        if (decks.Any(DraftConspiracies.Enabled))
            opening = DraftConspiracies.Opening(opening, decks);
        // JsonUtility expands a null nested object into a zero-life expedition.
        // The worker selects expedition rules by the presence of this field.
        if (expeditionBattle != null)
        {
            var document = Newtonsoft.Json.Linq.JObject.Parse(opening);
            // JsonUtility materializes a null companion as a non-null, empty
            // card. Campaign decks have no registered companion slot.
            foreach (Newtonsoft.Json.Linq.JObject deck in document["decks"])
                deck.Remove("companion");
            document["expedition"] = Newtonsoft.Json.Linq.JObject.FromObject(new {
                expeditionBattle.ownLife, expeditionBattle.enemyLife, expeditionBattle.enemyExtraCards,
                carry = OnlineMatchService.SaCarry(expeditionBattle),
                expeditionBattle.plane, traits = expeditionBattle.traits ?? Array.Empty<string>()
            });
            opening = document.ToString(Newtonsoft.Json.Formatting.None);
        }
        if (puzzle != null)
        {
            var document = Newtonsoft.Json.Linq.JObject.Parse(opening);
            document["puzzle"] = puzzle;
            opening = document.ToString(Newtonsoft.Json.Formatting.None);
        }
        try
        {
            Directory.CreateDirectory(directory);
            File.WriteAllText(configPath, opening);
            string worker = OnlineMatchService.SaWorkerPath;
            if (!File.Exists(worker)) throw new FileNotFoundException("缺少 SA 对局程序。", worker);
            process = new Process { StartInfo = new ProcessStartInfo {
                FileName = worker, Arguments = Quote(configPath), WorkingDirectory = directory,
                UseShellExecute = false, CreateNoWindow = true,
                RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true
            }};
            Utf8ProcessIO.Configure(process.StartInfo);
            process.StartInfo.EnvironmentVariables["APPDATA"] = directory;
            process.StartInfo.EnvironmentVariables["LOCALAPPDATA"] = directory;
            libraryAudit = new SessionShuffleAudit(ShuffleAuditFile, opening);
            void Output(string line) {
                if (line == null) { stdoutClosed.TrySetResult(true); return; }
                if (line.StartsWith("@audit ", StringComparison.Ordinal)) {
                    libraryAudit?.Accept(line.Substring(7));
                    return;
                }
                incoming.Enqueue(line);
            }
            // Engine diagnostics may contain hidden cards. Never broadcast stderr to clients.
            void Diagnostic(string line) {
                if (line == null) return;
                diagnostics.Enqueue(line);
                if (line.StartsWith("[shuffle-audit]", StringComparison.Ordinal))
                    UnityEngine.Debug.LogWarning("洗牌审计（" + MatchId + "）：" + line);
                while (diagnostics.Count > 128) diagnostics.TryDequeue(out string discarded);
            }
#if UNITY_EDITOR || DEVELOPMENT_BUILD
            ValidationBeforeStart?.Invoke(process.StartInfo,configPath);
#endif
            snapshotReplay=new MatchReplayRecorder(MatchId);
            bool shared = process.StartInfo.FileName == worker && UseCatalogHost(process.StartInfo);
            if (!process.Start()) throw new InvalidOperationException("无法启动对局程序。");
            IsSa = shared || process.StartInfo.FileName == worker;
            if (shared)
            {
                // On Mono, redirected process ReadLineAsync can hold worker-pool
                // threads for the lifetime of a pipe. Keep the pool available for
                // room discovery, deck checks and terminating completed games.
                ReadDedicatedPipe(process.StandardOutput, Output, true);
                ReadDedicatedPipe(process.StandardError, Diagnostic, false);
            }
            else
            {
                process.OutputDataReceived += (_, args) => Output(args.Data);
                process.ErrorDataReceived += (_, args) => Diagnostic(args.Data);
                process.BeginOutputReadLine();
                process.BeginErrorReadLine();
            }
            activeSessions.Add(this);
        }
        catch { Dispose(); throw; }
    }
    private void ReadDedicatedPipe(StreamReader stream, Action<string> receive, bool output)
    {
        var thread = new System.Threading.Thread(() =>
        {
            try
            {
                string line;
                while ((line = stream.ReadLine()) != null) receive(line);
            }
            catch (Exception error)
            {
                // A broken pipe must fail only this session, never the server.
                diagnostics.Enqueue("SA pipe: " + error.GetType().Name);
                if (output) incoming.Enqueue(string.Empty);
            }
            finally
            {
                if (output) stdoutClosed.TrySetResult(true);
            }
        }, 512 * 1024) { IsBackground = true, Name = output ? "SA snapshots" : "SA diagnostics" };
        thread.Start();
    }

    // SA shows tentative attackers and blockers only to the acting seat.
    // Start the public projection from the other seat until confirmation.
    private OnlinePlayerViewState SpectatorSource =>
        views[0].forge?.request?.kind is ("InputAttack" or "InputBlock") ? views[1] : views[0];

    public OnlinePlayerViewState GetView(int seat)
    {
        if (seat > views.Length) return OnlineSpectatorView.Create(SpectatorSource, seat);
        if (seat < 1) return null;
        return ServerSnapshotJson.Copy(views[seat - 1]);
    }
    // Only synchronous serialization may borrow an authority-owned view.
    // Public GetView keeps its independent-copy contract for all other callers.
    internal OnlinePlayerViewState GetViewForTransport(int seat)
        => seat>views.Length?OnlineSpectatorView.Create(SpectatorSource,seat):seat>=1?views[seat-1]:null;
    internal MatchOutcome Outcome=>views[0].outcome;

    public DuelMatchRemoval[] MatchRemovals { get; private set; } = Array.Empty<DuelMatchRemoval>();
    public DuelMatchOwnership[] MatchOwnership { get; private set; } = Array.Empty<DuelMatchOwnership>();

    public bool Poll()
    {
        if (disposed || (saDuelConcededSeat != 0 && views[0].outcome.isFinished)) return false;
        bool changed = false;
        while (incoming.TryDequeue(out string line))
        {
            try
            {
                DuelWireMessage message = ServerSnapshotJson.Deserialize<DuelWireMessage>(line);
                if (message == null || message.session != MatchId) throw new InvalidDataException("Invalid SA session envelope.");
                if (message.type == "fatal") { Failure = EngineName + " 遇到未适配交互或引擎异常，本局异常终止。"; changed = true; break; }
                if (message.type == "invalidPuzzleAttachment")
                {
                    // This is a rejected editor position, not a crashed game. Surface the
                    // existing validation message without writing a crash diagnostic.
                    StopWorker();
                    diagnosticsWritten = true;
                    Failure = "「" + GamePreferences.CardFaceName(message.error) + "」未能结附于指定对象。请在编辑器中检查对象和起始状态。";
                    changed = true; break;
                }
                if (message.type == "accepted") continue;
                if (message.type == "rejected")
                {
                    // GUI callbacks may replace an input after the server queued its response.
                    // An invalid response does not advance the authoritative state.
                    if (message.error == "stale-request") continue;
                    diagnostics.Enqueue("Rejected envelope: " + line);
                    Failure = EngineName + " 拒绝已通过服务器校验的输入，本局异常终止。"; changed = true; break;
                }
                // An earlier response may already have queued another request. The
                // terminal SA projection is authoritative for the winner, ownership
                // changes and the private remaining library, even mid-choice.
                if (saDuelConcededSeat != 0 && message.type == "request") continue;
                if (message.type == "ended")
                {
                    MatchRemovals = message.matchRemovals ?? Array.Empty<DuelMatchRemoval>();
                    MatchOwnership = message.matchOwnership ?? Array.Empty<DuelMatchOwnership>();
                    AppliedSequence++;
                    if (message.views?.Length != views.Length)
                        throw new InvalidDataException("Incomplete SA final projection.");
                    for (int i = 0; i < views.Length; i++) {
                        var final = message.views[i];
                        if (final?.seat != i + 1 || final.players?.Length != views.Length ||
                            final.players.Any(p => p == null || (p.seat == final.seat
                                ? p.reviewLibrary == null || p.reviewLibrary.Length != p.libraryCount
                                : (p.reviewLibrary?.Length ?? 0) != 0)))
                            throw new InvalidDataException("Invalid SA review projection.");
                        views[i].forge = final;
                    }
                    foreach (var view in views)
                    {
                        view.appliedSequence = AppliedSequence; view.forge.request = null; view.forge.awaitingInput = false; view.forge.inputPending = false;
                        if (message.winnerSeats?.Length > 0) view.forge.winnerSeats = message.winnerSeats;
                        view.outcome = new MatchOutcome { isFinished = true, winnerPlayerId = message.winnerSeat, message = EngineName + " 对局结束。" };
                        view.SealHash();
                    }
                    snapshotReplay.Record(startup.Elapsed.TotalSeconds,message.views);
                    changed = true;
                    continue;
                }
                if (message.type != "request") continue;
                if (message.views == null || message.views.Length != views.Length || message.request == null)
                    throw new InvalidDataException("Incomplete SA projection.");
                AppliedSequence++; Ready = true; inputPending = false;
                for (int i = 0; i < views.Length; i++)
                {
                    DuelSeatView seatView = message.views[i];
                    if (seatView.commanderEvent == OnlineRoomConfig.Loki)
                    {
                        // Only the public combat step and actor are shared.
                        seatView.heroCombatChoice = message.request.selectionPurpose == "combatDamage" ? "damage" :
                            message.request.kind == "InputAttack" ? "attack" : message.request.kind == "InputBlock" ? "block" : null;
                        seatView.heroCombatSeat = seatView.heroCombatChoice == null ? 0 : message.request.seat;
                    }
                    if (seatView.seat != i + 1) throw new InvalidDataException("Wrong projection seat.");
                    if (seatView.players.Any(p => (p.reviewLibrary?.Length ?? 0) != 0))
                        throw new InvalidDataException("Premature SA review library.");
                    seatView.awaitingInput = message.request.seat == i + 1;
                    seatView.request = seatView.awaitingInput ? message.request : null;
                    views[i].forge = seatView; views[i].appliedSequence = AppliedSequence; views[i].SealHash();
                }
                UpdateHeroStepWindow(message.request);
                snapshotReplay.Record(startup.Elapsed.TotalSeconds,message.views);
                PassForReadyHero();
                changed = true;
            }
            catch (Exception error)
            {
                // Keep the failed envelope and parser/projection error on the host only.
                // stderr alone cannot explain failures in Unity's message processing.
                diagnostics.Enqueue("Bridge message failure: " + error);
                diagnostics.Enqueue("Envelope: " + line);
                Failure = EngineName + " 桥接消息无效，本局异常终止。"; changed = true; break;
            }
        }
        if (Failure == null && !views[0].outcome.isFinished && process.HasExited)
        { Failure = EngineName + " 进程意外退出，本局异常终止。"; changed = true; }
        if (!Ready && startup.Elapsed.TotalSeconds > (IsRogue ? 180 : 60))
        { Failure = EngineName + " 启动超时，本局异常终止。"; changed = true; }
        if (Failure != null && !diagnosticsWritten)
        {
            // Release the worker before diagnostics and final snapshots allocate more memory.
            StopWorker();
            diagnosticsWritten = true;
            string directory = Path.Combine(Application.persistentDataPath, "SaDiagnostics");
            Directory.CreateDirectory(directory);
            string path = Path.Combine(directory, Guid.NewGuid().ToString("N") + ".log");
            File.WriteAllLines(path, new[] { "Session: " + MatchId, "Failure: " + Failure }.Concat(diagnostics.ToArray()));
            UnityEngine.Debug.LogError(EngineName + " 会话异常，仅服务器可见的引擎诊断 " + path);
        }
        return changed;
    }
    private void UpdateHeroStepWindow(DuelRequest request)
    {
        var board = views[0].forge;
        int leader = board.commanderEvent == OnlineRoomConfig.Loki ? board.lokiSeat : board.archenemySeat;
        if (leader <= 0 || views.Length != 4) return;
        bool heroStep = board.turn > 0 && board.turnSeat != leader && board.players != null;
        bool eligible = heroStep && board.stackCount == 0 && request.kind == "InputPassPriority";
        if (!heroStep || board.turn != voteTurn || board.phase != votePhase || board.restartRevision != voteRestart
            || (!eligible && board.archenemySeat == 0))
            ResetHeroStepWindow();
        // Suspend an Archenemy ballot during casting, payment and stack responses.
        // A hero who ended the step still gets to respond, then stays opted out.
        if (!eligible) voteWindow = 0;
        if (eligible && (request.seat != leader || voteWindow != 0))
        {
            if (voteWindow == 0) voteWindow = ++voteEpoch;
            voteRestart = board.restartRevision;
            voteTurn = board.turn;
            votePhase = board.phase;
            heroVoters = 0;
            foreach (var player in board.players)
                if (!player.eliminated && player.seat != leader) heroVoters |= 1 << (player.seat - 1);
            heroVotes &= heroVoters;
            foreach (int bot in aiSeats) heroVotes |= heroVoters & (1 << (bot - 1));
        }
        ProjectHeroVotes();
    }

    private void ResetHeroStepWindow()
    {
        voteWindow = heroVoters = heroVotes = 0;
    }

    private void ProjectHeroVotes()
    {
        foreach (var view in views)
        {
            view.forge.heroVoteWindow = voteWindow;
            view.forge.heroVoters = voteWindow == 0 ? 0 : heroVoters;
            view.forge.heroVotes = voteWindow == 0 ? 0 : heroVotes;
            view.appliedSequence = AppliedSequence;
            view.SealHash();
        }
    }

    private GameActionResult SetHeroStepVote(GameAction action)
    {
        int bit = 1 << (action.playerId - 1);
        if (views[0].outcome.isFinished || voteWindow == 0 || action.sourceObjectId != voteWindow ||
            (heroVoters & bit) == 0 || heroVotes == heroVoters || (action.value != 0 && action.value != 1))
            return GameActionResult.Rejected("本轮结束确认已关闭。", AppliedSequence);
        int votes = action.value == 1 ? heroVotes | bit : heroVotes & ~bit;
        if (votes != heroVotes)
        {
            heroVotes = votes;
            AppliedSequence++;
            ProjectHeroVotes();
            snapshotReplay.Record(startup.Elapsed.TotalSeconds,views.Select(v => v.forge).ToArray());
            PassForReadyHero();
        }
        return GameActionResult.Accepted(AppliedSequence, views[action.playerId - 1].viewHash);
    }

    private void PassForReadyHero()
    {
        if (voteWindow == 0 || inputPending || heroVotes == 0) return;
        int actor = views[0].forge.prioritySeat;
        if (actor < 1 || actor > views.Length || (heroVotes & (1 << (actor - 1))) == 0) return;
        var request = views[actor - 1].forge.request;
        if (request?.kind != "InputPassPriority") return;
        int pass = Array.FindIndex(request.options, o => o.id == "ok" && !o.disabled);
        if (pass >= 0) ApplyAction(new GameAction { type=GameActionType.ConfirmChoice, playerId=actor,
            sourceObjectId=request.requestId, optionId=pass });
    }

    public GameActionResult ApplyAction(GameAction action)
    {
        if (disposed || Failure != null || action == null) return GameActionResult.Rejected("会话不可用。", AppliedSequence);
        if (action.playerId < 1 || action.playerId > views.Length) return GameActionResult.Rejected("无效席位。", AppliedSequence);
        if(aiSeats.Contains(action.playerId))return GameActionResult.Rejected("AI 席位由本地引擎控制。",AppliedSequence);
        if (action.type == GameActionType.SetHeroStepVote) return SetHeroStepVote(action);
        DuelRequest request = views[action.playerId - 1].forge.request;
        bool concede = action.type == GameActionType.Concede;
        if (concede && (!Ready || views[0].outcome.isFinished || saDuelConcededSeat != 0))
            return GameActionResult.Rejected("对局尚未就绪或已经结束。", AppliedSequence);
        if (!concede && (action.type != GameActionType.ConfirmChoice || inputPending || request == null
            || !views[action.playerId - 1].forge.awaitingInput || action.sourceObjectId != request.requestId || action.optionId < 0 || action.optionId >= request.options.Length))
            return GameActionResult.Rejected("过期请求、无效候选或正在等待引擎。", AppliedSequence);
        bool bulkOrder = !concede && request.options[action.optionId].id == "submit-order";
        bool combatGroup = !concede && !bulkOrder && action.optionIds!=null && action.optionIds.Count>0;
        if (bulkOrder) {
            var available = request.options.Where(o => o.id.StartsWith("order:") && o.ability != null).Select(o => o.ability.id)
                .Concat((request.orderedAbilities ?? Array.Empty<DuelStackItem>()).Select(a => a.id)).ToHashSet();
            if (request.kind != "OrderAbilities" || action.optionIds == null || action.optionIds.Count < request.minCount
                || action.optionIds.Count > request.maxCount || action.optionIds.Distinct().Count() != action.optionIds.Count
                || action.optionIds.Any(id => !available.Contains(id)))
                return GameActionResult.Rejected("无效异能顺序。", AppliedSequence);
        }
        else if(combatGroup && !LegalCombatGroup(request,action.optionId,action.optionIds))
            return GameActionResult.Rejected("此分组包含无效的生物或攻防指派。",AppliedSequence);
        try
        {
            bool emptyPass = !concede && voteWindow > 0 && request.kind == "InputPassPriority"
                && request.options[action.optionId].id == "ok";
            var response=new DuelResponse {
                type = concede ? "concede" : "respond", session = MatchId, seat = action.playerId,
                requestId = request?.requestId ?? 0, option = concede ? null : request.options[action.optionId].id,
                heroHandoff = emptyPass && (heroVoters & (1 << (action.playerId - 1))) != 0 && heroVotes != heroVoters,
                order = bulkOrder || combatGroup ? action.optionIds.ToArray() : null
            };
            process.StandardInput.WriteLine(JsonUtility.ToJson(response));
            process.StandardInput.Flush();
            if (concede && views.Length == 2) saDuelConcededSeat = action.playerId;
            if (voteWindow != 0 && (!emptyPass || action.playerId == views[0].forge.archenemySeat))
            {
                // The archenemy's final pass commits the step. Until then keep
                // other heroes' choices, even when a teammate leaves the game.
                if (emptyPass || views[0].forge.archenemySeat == 0) ResetHeroStepWindow();
                else voteWindow = 0;
                ProjectHeroVotes();
            }
            // An out-of-turn concession can leave another player's request outstanding.
            if (concede && views.Length > 2 && request == null)
                return GameActionResult.Accepted(AppliedSequence, views[action.playerId - 1].viewHash);
            inputPending = true;
            foreach (var view in views) { view.forge.request = null; view.forge.awaitingInput = false; view.forge.inputPending = true; view.SealHash(); }
            return GameActionResult.Accepted(AppliedSequence, views[action.playerId - 1].viewHash);
        }
        catch (Exception) { Failure = "无法向 " + EngineName + " 提交输入。"; return GameActionResult.Rejected(Failure, AppliedSequence); }
    }
    internal static bool LegalCombatGroup(DuelRequest request,int optionIndex,IReadOnlyList<int> members)
    {
        if(request?.options==null || optionIndex<0 || optionIndex>=request.options.Length || members==null || members.Count==0)return false;
        var first=request.options[optionIndex];
        var parts=first.id.Split(':');
        bool attack=request.kind=="InputAttack" && parts[0] is ("attack" or "attack-remove");
        bool block=request.kind=="InputBlock" && parts[0] is ("block" or "block-remove");
        if(first.disabled || !(attack || block) || parts.Length<2 || !int.TryParse(parts[1],out var firstId)
            || !members.Contains(firstId) || members.Distinct().Count()!=members.Count)return false;
        string suffix=parts.Length==2?"":":"+string.Join(":",parts,2,parts.Length-2);
        var offered=request.options.Where(o=>!o.disabled && (parts[0]!="block" || o.selected==first.selected)).Select(o=>o.id).ToHashSet();
        if(parts[0]=="block" && !first.selected && (first.blockTargetSlots>0 && members.Count>first.blockTargetSlots ||
            first.blockSeatSlots>0 && members.Count(id=>!offered.Contains("block-remove:"+id))>first.blockSeatSlots))return false;
        return members.All(id=>offered.Contains(parts[0]+":"+id+suffix));
    }
    public void Dispose()
    {
        if (disposed) return;
        disposed = true;
        activeSessions.Remove(this);
        try{snapshotReplay?.Dispose();}
        catch(IOException error){UnityEngine.Debug.LogWarning("无法清理录像临时文件："+error.Message);}
        catch(UnauthorizedAccessException error){UnityEngine.Debug.LogWarning("无法清理录像临时文件："+error.Message);}
        StopWorker();
    }
    private void StopWorker()
    {
        var worker = process;
        if (worker == null && (configPath == null || workerStopping)) return;
        workerStopping = true;
        process = null;
        string shutdown = JsonUtility.ToJson(new ShutdownMessage { session = MatchId });
        string sessionDirectory = configPath == null ? null : Path.GetFullPath(Path.GetDirectoryName(configPath));
        string sessionsRoot = Path.GetFullPath(Path.Combine(Application.persistentDataPath, "SaSessions")) + Path.DirectorySeparatorChar;
        workerShutdown = Task.Run(() => {
            bool exited = false;
            try {
                if (worker != null && !worker.HasExited) {
                    // A wedged stdin must not stall the authority or the timeout.
                    _ = Task.Run(() => { try { worker.StandardInput.WriteLine(shutdown); worker.StandardInput.Flush(); }
                        catch (IOException) { } catch (InvalidOperationException) { } });
                    if (!worker.WaitForExit(3000)) { worker.Kill(); worker.WaitForExit(500); }
                }
                exited = worker != null && worker.HasExited && worker.ExitCode == 0 && stdoutClosed.Task.Wait(500);
            }
            catch (InvalidOperationException) { } // Worker never started.
            catch (System.ComponentModel.Win32Exception error) { UnityEngine.Debug.LogError("无法结束 SA 会话进程：" + error.Message); }
            finally {
                libraryAudit?.Complete(exited);
                worker?.Dispose();
                if (sessionDirectory != null && sessionDirectory.StartsWith(sessionsRoot, StringComparison.OrdinalIgnoreCase)
                    && Directory.Exists(sessionDirectory)) {
                    try { Directory.Delete(sessionDirectory, true); }
                    catch (IOException error) { UnityEngine.Debug.LogWarning("SA 临时目录清理：" + error.Message); }
                    catch (UnauthorizedAccessException error) { UnityEngine.Debug.LogWarning("SA 临时目录清理：" + error.Message); }
                }
            }
        });
        lock (stoppingWorkers) stoppingWorkers.Add(workerShutdown);
        _ = workerShutdown.ContinueWith(task => { lock (stoppingWorkers) stoppingWorkers.Remove(task); });
    }
    private static string Quote(string value)
    {
        if (value.Contains("\"")) throw new ArgumentException("Invalid runtime path.");
        return "\"" + value + "\"";
    }
}
