using System;
using System.IO;
using System.Linq;
using UnityEngine;

/// <summary>Opt-in player-build acceptance driver. Never enabled in normal player sessions.</summary>
public sealed class DuelNetworkSmoke : MonoBehaviour
{
    private OnlineMatchService service;
    private string role, report;
    private double deadline, nextAction;
    private int games, actions;
    private int bestOf = 3;
    private bool submitted, starting;
    private bool reconnectStarted, reconnectObserved, reconnectVerified, sideboardChanged;
    private long reconnectChoice;
    private string reconnectViewHash;
    private DeckDefinition deck;
    private int mulligans;
    private bool openingVerified;
    private int packetQueueCapacity;
    private int memoryActionLimit;
    private long pendingSequence=-1;
    private double submittedAt;
    private long initialWorkingSet;
    private readonly System.Collections.Generic.List<double> responseMs=new();

    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
    private static void Boot()
    {
        if (!string.IsNullOrEmpty(OnlineClientProfileStore.ReadArgument("-forge-smoke")))
            new GameObject("DuelNetworkSmoke").AddComponent<DuelNetworkSmoke>();
    }
    private void Start()
    {
        DontDestroyOnLoad(gameObject);
        role = OnlineClientProfileStore.ReadArgument("-forge-smoke");
        report = OnlineClientProfileStore.ReadArgument("-forge-report");
        deadline = Time.realtimeSinceStartupAsDouble + 180;
        service = OnlineMatchService.EnsureInstance();
        service.StatusChanged += text => {
            Debug.Log("SA smoke: " + text);
            if (role == "incompatible" && text.Contains("通信协议版本不兼容"))
                Complete(true, "Server rejected an incompatible wire protocol during handshake.");
        };
        service.MatchEnded += Ended;
        service.ConnectionChanged += connected => { if (reconnectStarted && !connected) reconnectObserved = true; };
        string room = OnlineClientProfileStore.ReadArgument("-forge-room") ?? "forge-smoke";
        string profile = "forge-smoke-" + role;
        OnlineClientProfileStore.SaveReconnectToken(profile, string.Empty, room);
        ushort port = ushort.Parse(OnlineClientProfileStore.ReadArgument("-forge-port") ?? "17877");
        bestOf = int.Parse(OnlineClientProfileStore.ReadArgument("-forge-bestof") ?? "3");
        memoryActionLimit=Mathf.Clamp(int.Parse(OnlineClientProfileStore.ReadArgument("-forge-memory-actions")??"0"),0,10000);
        // Each client must see the opening priority window, including an empty stack.
        service.ControlMode = DuelControlMode.On;
        if(memoryActionLimit>0){bestOf=1;deadline=Time.realtimeSinceStartupAsDouble+600;}
        var config = new OnlineRoomConfig { bestOf = bestOf };
        if (role == "server") service.StartDedicatedServer(port);
        else if (role == "host") service.StartLanHost(port, role, profile, room, config);
        else service.Connect("127.0.0.1", port, role, profile, room, config);
        if (role == "incompatible")
        {
            var manifest = (OnlineContentManifest)typeof(OnlineMatchService)
                .GetField("localManifest", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(service);
            manifest.protocolVersion = OnlineProtocol.Version + 1;
        }
        if (role != "server" && role != "incompatible")
        {
            if(memoryActionLimit>0) {
                deck=new DeckDefinition{name="Network memory regression"};
                foreach(var card in CardDatabaseRepository.LoadAll().Where(c=>c.cardName=="Forest"&&!c.printingAmbiguous).Take(2))
                    deck.cards.Add(new DeckEntry{setCode=card.setCode,collectorNumber=card.CollectorNumber,count=250});
                return;
            }
            // A clean install does not ship the developer's validation deck.
            deck = DeckRepository.CreateDefaultDeck(CardDatabaseRepository.LoadAll());
            var land = deck.cards.Find(entry => entry.count == 36);
            if (land == null) throw new InvalidDataException("Validation deck needs its 36-land entry.");
            deck.sideboard.Add(new DeckEntry { setCode = land.setCode, collectorNumber = land.collectorNumber, count = 1 });
        }
    }
    private void Ended(OnlineMatchEndedMessage message)
    {
        if (message.winnerSeat != 2 || message.series == null) { Complete(false, message.reason); return; }
        if (!openingVerified) { Complete(false, "Game ended before mulligan verification."); return; }
        games++; actions = 0; submitted = false; starting = false; mulligans = 0; openingVerified = false;
        if (games == 1 && bestOf > 1)
        {
            var land = deck.cards.Find(entry => entry.count == 36);
            var spell = deck.cards.Find(entry => entry.count == 4);
            land.count++; spell.count--;
            deck.sideboard.Clear();
            deck.sideboard.Add(new DeckEntry { setCode = spell.setCode, collectorNumber = spell.collectorNumber, count = 1 });
            sideboardChanged = true;
        }
        if (message.series.finished)
        {
            int requiredWins = bestOf / 2 + 1;
            Complete(games == requiredWins && message.series.player2Wins == requiredWins && (bestOf == 1 || sideboardChanged)
                && (memoryActionLimit>0 || role == "host" || reconnectVerified), memoryActionLimit>0?"Native network long-match memory regression.":"BO" + bestOf + ", registered-pool sideboarding when applicable and pending-choice reconnect.");
        }
    }
    private void Update()
    {
        if (service == null) return;
        var activeTransport = Unity.Netcode.NetworkManager.Singleton?.NetworkConfig?.NetworkTransport
            as Unity.Netcode.Transports.UTP.UnityTransport;
        if (activeTransport != null) packetQueueCapacity = activeTransport.MaxPacketQueueSize;
        double now = Time.realtimeSinceStartupAsDouble;
        if (now > deadline) { Complete(false, "Network smoke timed out."); return; }
        if (role == "server" || now < nextAction) return;
        nextAction = now + (memoryActionLimit>0?.03:.15);
        if (!service.HasJoinedLobby) return;
        if (!service.IsInMatch)
        {
            if (service.EndReview != null)
            {
                service.DecideEndReplay(false);
                service.LeaveEndReview(false);
                return;
            }
            if (service.LobbyState.playDrawChooserSeat == service.LocalSeat)
            { service.ChoosePlayDraw(true); return; }
            if (!submitted) { service.SubmitDeck(deck); submitted = true; return; }
            var own = service.LobbyState.players.Find(p => p.seat == service.LocalSeat);
            if (own?.hasDeck == true && !own.ready) { service.SetReady(true); return; }
            if (!starting && service.LobbyState.hostSeat == service.LocalSeat && service.LobbyState.players.Count == 2
                && service.LobbyState.players.All(p => p.ready)) { service.RequestStartMatch(); starting = true; }
            return;
        }
        var view = service.DuelView?.forge;
        if(memoryActionLimit>0 && pendingSequence>=0 && service.DuelView.appliedSequence>pendingSequence && view?.inputPending!=true) {
            responseMs.Add((now-submittedAt)*1000);pendingSequence=-1;
        }
        if (view?.players != null)
            foreach (var player in view.players)
                if (player.seat != service.LocalSeat && player.hand?.Length > 0) { Complete(false, "Hidden hand leaked."); return; }
        if (!openingVerified && view?.request?.kind == "InputPassPriority")
        {
            if (mulligans != 1 || view.players.Any(p => p.handCount != 6))
            { Complete(false, "Expected both players to start with six cards after mulligan."); return; }
            openingVerified = true;
            initialWorkingSet=System.Diagnostics.Process.GetCurrentProcess().WorkingSet64;
            Debug.Log("SA smoke: both seats completed London mulligan and started with six cards.");
        }
        if (service.LocalSeat == 1 && openingVerified && actions >= (memoryActionLimit>0?memoryActionLimit:7) && service.InteractionState == OnlineClientInteractionState.Idle)
        { service.Concede(); actions = -100; return; }
        if (view?.awaitingInput != true || service.InteractionState != OnlineClientInteractionState.Idle) return;
        var request = view.request;
        // Drop with an unconfirmed, private bottom selection, then require the exact same prompt.
        if (memoryActionLimit==0 && role != "host" && !reconnectStarted &&
            request.kind == "InputLondonMulligan" && request.selectedCount == 1)
        {
            reconnectStarted = true; reconnectChoice = request.requestId;
            reconnectViewHash = service.DuelView.viewHash;
            Unity.Netcode.NetworkManager.Singleton.Shutdown();
            return;
        }
        if (reconnectStarted && !reconnectVerified)
        {
            if (!reconnectObserved) return;
            if (request.requestId != reconnectChoice || service.DuelView.viewHash != reconnectViewHash ||
                request.kind != "InputLondonMulligan" || request.selectedCount != 1)
            { Complete(false, "Pending choice or seat snapshot changed across reconnect."); return; }
            reconnectVerified = true;
            Debug.Log("SA smoke: pending-choice reconnect verified.");
        }
        bool takeMulligan = request.kind == "InputMulligan" && mulligans == 0;
        string choice = request.kind == "InputMulligan" ? (takeMulligan ? "again" : "keep") : "ok";
        int index = Array.FindIndex(request.options, o => !o.disabled && o.id == choice);
        if (request.kind == "InputLondonMulligan" && request.remainingCount > 0)
            index = Array.FindIndex(request.options, o => !o.disabled && !o.selected && o.id.StartsWith("card:"));
        if (index < 0 && request.kind != "InputMulligan" && request.kind != "InputLondonMulligan")
            index = Array.FindIndex(request.options, o => !o.disabled && !o.selected);
        if (index < 0) { Complete(false, "No enabled smoke choice for " + request.kind); return; }
        var battlefield = FindFirstObjectByType<BattlefieldController>();
        if (battlefield == null || !battlefield.TrySubmitPresentedOption(index, request.requestId)) return;
        if(memoryActionLimit>0){pendingSequence=service.DuelView.appliedSequence;submittedAt=now;}
        if (takeMulligan) mulligans++;
        actions++;
    }
    private void Complete(bool success, string detail)
    {
        double P95(System.Collections.Generic.IEnumerable<double> samples){var sorted=samples.OrderBy(x=>x).ToArray();return sorted.Length==0?0:sorted[(int)((sorted.Length-1)*.95)];}
        double early=P95(responseMs.Take(100)),late=P95(responseMs.Skip(Math.Max(0,responseMs.Count-100)));
        if(memoryActionLimit>0 && (responseMs.Count<memoryActionLimit-5 || late>Math.Max(1000,early*3))) {success=false;detail+=" Insufficient samples or rising late-game latency.";}
        if (!string.IsNullOrWhiteSpace(report))
            File.WriteAllText(report, JsonUtility.ToJson(new Result { success = success, games = games,
                detail = detail, packetQueueCapacity = packetQueueCapacity, responseSamples=responseMs.Count,
                earlyP95Ms=early,lateP95Ms=late,initialWorkingSet=initialWorkingSet,
                finalWorkingSet=System.Diagnostics.Process.GetCurrentProcess().WorkingSet64 }, true));
        enabled = false;
        StartCoroutine(QuitAfterDelivery(success));
    }
    private System.Collections.IEnumerator QuitAfterDelivery(bool success)
    {
        // A LAN host must flush the match-ended message before shutting down transport.
        yield return new WaitForSecondsRealtime(2);
        service?.Disconnect(); Application.Quit(success ? 0 : 1);
    }
    [Serializable] private sealed class Result {
        public bool success; public int games; public string detail; public int packetQueueCapacity,responseSamples;
        public double earlyP95Ms,lateP95Ms;public long initialWorkingSet,finalWorkingSet;
    }
}
