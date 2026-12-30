#if UNITY_EDITOR
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading.Tasks;
using Unity.Collections;
using Unity.Netcode;
using Unity.Netcode.Transports.UTP;
using UnityEngine;

// Explicit Editor validation: real loopback clients, authority service and SA AI.
public sealed class OnlineAiValidation : MonoBehaviour
{
    static string Root;
    const ushort Port=18794;
    const BindingFlags Private=BindingFlags.NonPublic|BindingFlags.Instance;
    OnlineMatchService service; OnlineRoomState room;
    readonly List<Probe> probes=new(); readonly List<string> checks=new();
    float heartbeat; bool cleaned;
    sealed class Probe
    {
        public NetworkManager net; public OnlineWelcomeMessage welcome;
        public OnlineLobbyState lobby; public OnlinePlayerViewState view;
        public OnlineMatchEndedMessage ended; public string error,rejection; public bool replay,synced;
        public long sequence=1,lastNative;
        public void Send<T>(string type,T payload)
        {
            var envelope=OnlineEnvelopeCodec.Encode(type,JsonUtility.ToJson(payload));
            string json=JsonUtility.ToJson(envelope);
            using var writer=new FastBufferWriter(json.Length*2+32,Allocator.Temp);writer.WriteValueSafe(json);
            net.CustomMessagingManager.SendNamedMessage(OnlineProtocol.MessageName,0,writer,NetworkDelivery.ReliableFragmentedSequenced);
        }
        public void Choose(int option)
        {
            var r=view.forge.request;lastNative=r.requestId;
            Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=view.matchId,requestId=sequence++,action=new GameAction{type=GameActionType.ConfirmChoice,playerId=welcome.seat,sourceObjectId=r.requestId,optionId=option}});
        }
        public void Concede()=>Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=view.matchId,requestId=sequence++,action=new GameAction{type=GameActionType.Concede,playerId=welcome.seat}});
    }
    static object Field(object value,string name)=>value.GetType().GetField(name,Private).GetValue(value);
    // Keep the real inspector's result but control when its awaiting room operations resume.
    sealed class DelayedCommanderCheck : IDisposable
    {
        readonly Dictionary<string,Task<DeckCommanderInspector.Result>> cache;
        readonly Task<DeckCommanderInspector.Result> original;
        readonly TaskCompletionSource<DeckCommanderInspector.Result> delayed = new();
        readonly string key;
        public DelayedCommanderCheck(Task<DeckCommanderInspector.Result> original)
        {
            this.original = original;
            cache = (Dictionary<string,Task<DeckCommanderInspector.Result>>)typeof(DeckCommanderInspector)
                .GetField("cache", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
            key = cache.Single(entry => entry.Value == original).Key;
            cache[key] = delayed.Task;
        }
        public void Dispose()
        {
            cache[key] = original;
            delayed.TrySetResult(original.Result);
        }
    }
    private OnlineRoomConfig fourSeatConfig;
    private bool testCompanions;
    public static void RunCommanderCompanions() =>
        StartValidation(new OnlineRoomConfig{formatId="commander",startingLife=40}, true);
    public static void RunCommander() => StartValidation(new OnlineRoomConfig{formatId="commander",startingLife=40});
    public static void RunGiantPlanechase() => StartValidation(new OnlineRoomConfig{
        formatId="standard",startingLife=30,twoHeadedGiant=true,planechase=true});
    public static void Run() => StartValidation(null);
    // Only loopback is allowed here. This test shares neither the host's registry
    // nor the injected delays used by the in-process race tests.
    private ushort externalPort;
    private string probeRoomId = "ai-1027";
    public static void RunDedicatedTable(ushort port, bool giant)
    {
        if (port == 0) throw new ArgumentOutOfRangeException(nameof(port));
        StartValidation(giant
            ? new OnlineRoomConfig{formatId="standard",startingLife=30,twoHeadedGiant=true,planechase=true}
            : new OnlineRoomConfig{formatId="commander",startingLife=40}, !giant, port);
    }
    private static void StartValidation(OnlineRoomConfig config, bool companions=false, ushort port=0)
    {
        if (!Application.isPlaying || OnlineMatchService.Instance?.IsOnline == true ||
            UnityEngine.Object.FindAnyObjectByType<OnlineAiValidation>() != null)
            throw new InvalidOperationException("An idle Play Mode session is required");
        Root=".tools/online-ai-1027/run-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmss"); Directory.CreateDirectory(Root); File.WriteAllText(".tools/online-ai-1027/latest.txt",Root);File.WriteAllText(Root+"/network-result.txt","RUNNING");
        var runner=new GameObject("OnlineAiValidation").AddComponent<OnlineAiValidation>();DontDestroyOnLoad(runner.gameObject);
        runner.fourSeatConfig=config;
        runner.testCompanions=companions;
        runner.externalPort=port;
        if (port != 0) runner.probeRoomId = "qa-ai-" + Guid.NewGuid().ToString("N").Substring(0,8);
        runner.StartCoroutine(runner.Guard(config!=null ? runner.ValidateFourSeats() : runner.Validate()));
    }
    void Check(bool ok,string message)
    {
        checks.Add((ok?"PASS ":"FAIL ")+message);File.WriteAllLines(Root+"/network-checks.txt",checks);
        if(!ok)throw new Exception(message);
    }
    IEnumerator Guard(IEnumerator routine)
    {
        while(true){object step;try{if(!routine.MoveNext()){StartCoroutine(Cleanup());yield break;}step=routine.Current;}
            catch(Exception error){File.WriteAllText(Root+"/network-result.txt","FAIL "+error);StartCoroutine(Cleanup());yield break;}
            yield return step;}
    }
    IEnumerator Cleanup()
    {
        if(cleaned)yield break;cleaned=true;
        foreach(var p in probes)if(p.net!=null)p.net.Shutdown();
        while(probes.Any(p=>p.net!=null&&p.net.ShutdownInProgress))yield return null;
        foreach(var p in probes)if(p.net!=null)Destroy(p.net.gameObject);
        if(service!=null) service.validationHistoryDirectory=null;
        service?.Disconnect();while(service!=null&&service.IsDisconnecting)yield return null;
        Destroy(gameObject);
    }
    IEnumerator Wait(Func<bool> predicate,float seconds=12)
    {
        float end=Time.realtimeSinceStartup+seconds;while(!predicate()&&Time.realtimeSinceStartup<end)yield return null;
    }
    void Update(){if(Time.unscaledTime<heartbeat)return;heartbeat=Time.unscaledTime+1;
        foreach(var p in probes)if(p.net!=null&&p.net.IsConnectedClient)p.Send(OnlineProtocol.Heartbeat,new OnlineHeartbeatMessage());}
    Probe Connect(string name,string action,string token="")
    {
        var p=new Probe();probes.Add(p);var go=new GameObject(name);DontDestroyOnLoad(go);
        var transport=go.AddComponent<UnityTransport>();p.net=go.AddComponent<NetworkManager>();
        p.net.NetworkConfig=new NetworkConfig{NetworkTransport=transport,EnableSceneManagement=false,ConnectionApproval=false};
        transport.SetConnectionData("127.0.0.1",externalPort == 0 ? Port : externalPort);
        var manifest=externalPort == 0 ? (OnlineContentManifest)Field(service,"localManifest") : OnlineContentManifest.Build();
        p.net.OnClientConnectedCallback+=id=>{
            p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.MessageName,(sender,reader)=>{
                reader.ReadValueSafe(out string json);var e=JsonUtility.FromJson<OnlineEnvelope>(json);OnlineEnvelopeCodec.Decode(e);
                File.AppendAllText(Root+"/"+name+"-wire.jsonl",JsonUtility.ToJson(e)+"\n");
                if(e.type==OnlineProtocol.Welcome)p.welcome=JsonUtility.FromJson<OnlineWelcomeMessage>(e.payload);
                if(e.type==OnlineProtocol.Lobby)p.lobby=JsonUtility.FromJson<OnlineLobbyState>(e.payload);
                if(e.type==OnlineProtocol.Error)p.error=e.payload;
                if(e.type==OnlineProtocol.ActionRejected)p.rejection=e.payload;
                if(e.type==OnlineProtocol.ReplayChunk)p.replay=true;
                if(e.type==OnlineProtocol.SyncConfirmed)p.synced=true;
                if(e.type==OnlineProtocol.MatchEnded)p.ended=ServerSnapshotJson.Deserialize<OnlineMatchEndedMessage>(e.payload);
                if(e.type==OnlineProtocol.StartMatch)p.view=ServerSnapshotJson.Deserialize<OnlineStartMatchMessage>(e.payload).view;
                if(e.type==OnlineProtocol.StateUpdate)p.view=ServerSnapshotJson.Deserialize<OnlineStateUpdateMessage>(e.payload).view;
                if(e.type==OnlineProtocol.ResyncState)p.view=ServerSnapshotJson.Deserialize<OnlineResyncMessage>(e.payload).view;
                if(p.view!=null&&(e.type==OnlineProtocol.StartMatch||e.type==OnlineProtocol.ResyncState))p.Send(OnlineProtocol.HashReport,new OnlineHashReportMessage{appliedSequence=p.view.appliedSequence,stateHash=p.view.viewHash});
            });
            p.Send(OnlineProtocol.Hello,new OnlineHelloMessage{displayName=name,roomId=probeRoomId,roomAction=action,reconnectToken=token,manifest=manifest,supportsFourSeats=true,supportsTableVariants=true,
                requestedRoomConfig=fourSeatConfig ?? new OnlineRoomConfig{bestOf=3,startingLife=8}});
        };
        Check(p.net.StartClient(),name+" real UDP client started");return p;
    }
    DeckDefinition Deck(bool ai)
    {
        var cards=CardDatabaseRepository.LoadAll();var result=new DeckDefinition{name=ai?"AI validation red":"Human validation lands",format="none"};
        void Add(string name,int count){var c=cards.First(c=>c.cardName==name&&!c.printingAmbiguous&&!c.customContent);result.cards.Add(new DeckEntry{setCode=c.setCode,collectorNumber=c.CollectorNumber,count=count});}
        if(!ai)Add("Forest",60);
        else {
            // This scenario specifically asserts a creature entered the battlefield.
            // With burn spells an AI can win correctly without ever casting one.
            Add("Mountain",24);
            foreach (string creature in new[] { "Goblin Guide", "Monastery Swiftspear", "Raging Goblin",
                "Goblin Bushwhacker", "Fanatical Firebrand", "Foundry Street Denizen",
                "Jackal Pup", "Goblin Arsonist", "Legion Loyalist" })
                Add(creature,4);
        }
        return result;
    }
    IEnumerator ValidateFourSeats()
    {
        if (externalPort == 0) {
            service=OnlineMatchService.EnsureInstance();
            service.validationHistoryDirectory=Path.GetFullPath(Root);
            Check(!service.IsOnline && service.StartDedicatedServer(Port),"Four-seat authority started");
        }
        var host=Connect("Host","create");
        yield return Wait(()=>host.welcome!=null);
        Check(host.welcome?.playerCapacity==4,"Room negotiated four seats "+host.error);
        var guest=Connect("Guest","join");
        yield return Wait(()=>guest.welcome!=null);
        Check(guest.welcome?.seat==2,"Second human joined");
        var deck = new DeckDefinition{name="Four-seat lands",format=fourSeatConfig.formatId};
        bool commander = deck.format == "commander";
        deck.cards.Add(new DeckEntry{setCode="10E",collectorNumber="364",count=commander ? 99 : 60});
        if (commander) {
            deck.name = testCompanions ? "Child of Alara" : "Isamaru";
            deck.commanders.Add(testCompanions ? new DeckEntry{setCode="V14",collectorNumber="4",count=1}
                : new DeckEntry{setCode="CHK",collectorNumber="19",count=1});
            if (testCompanions) {
                deck.sideboard.Add(new DeckEntry{setCode="IKO",collectorNumber="222",count=1});
                deck.companion=DeckCompanion.Copy(deck.sideboard[0]);
            }
        }
        Probe observer = null;
        if (commander) {
            observer = Connect("Observer","spectate");
            yield return Wait(()=>observer.welcome!=null);
            Check(observer.welcome?.seat>4,"Observer joined the four-seat room");
        }
        host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=2,deck=deck});
        yield return Wait(()=>host.error!=null);
        Check(host.error!=null,"Human seat protected");host.error=null;
        Task<DeckCommanderInspector.Result> inspection = null;
        bool localCommander = commander && externalPort == 0;
        if (localCommander) {
            if (testCompanions) {
                // The 99 Plains qualify for Gyruda. The five-mana commander does not.
                var invalid = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
                invalid.format = "none";
                invalid.sideboard[0].collectorNumber = "221";
                invalid.companion = DeckCompanion.Copy(invalid.sideboard[0]);
                guest.Send(OnlineProtocol.SubmitDeck, new OnlineDeckMessage{deck=invalid});
                yield return Wait(()=>guest.error!=null, 25);
                Check(guest.error?.Contains("invalid-companion")==true, "Room validates the leader despite client format " + guest.error);
                guest.error = null;
                var eligibility = DeckCompanionInspector.Inspect(deck);
                yield return Wait(()=>eligibility.IsCompleted, 25);
                Check(eligibility.IsCompletedSuccessfully && eligibility.Result.native && eligibility.Result.Allows(deck),
                    "Companion inspection completed without Java");
            }
            inspection=DeckCommanderInspector.Inspect(deck);
            yield return Wait(()=>inspection.IsCompleted,45);
            Check(inspection.IsCompletedSuccessfully && inspection.Result.error==null && inspection.Result.native,"Commander inspection completed without Java");
            using (new DelayedCommanderCheck(inspection)) {
                host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=3,deck=deck});
                yield return Wait(()=>host.lobby.aiPending);
                Check(host.lobby.aiPending,"AI inspection reported pending");
                observer.net.Shutdown();
                yield return Wait(()=>!host.lobby.players.Any(p=>p.seat==observer.welcome.seat));
                Check(!host.lobby.players.Any(p=>p.seat==observer.welcome.seat) && host.lobby.aiPending,
                    "Unrelated observer leaving preserves the pending AI check");
                guest.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
                guest.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
                guest.Send(OnlineProtocol.SetSpectator,new OnlineReadyMessage{ready=true});
                yield return Wait(()=>guest.welcome.seat>4);
                Check(guest.welcome.seat>4,"Player moved to spectators during deck submission");
                guest.Send(OnlineProtocol.SetSpectator,new OnlineReadyMessage{ready=false});
                yield return Wait(()=>guest.welcome.seat==2);
                Check(guest.welcome.seat==2,"Player reclaimed a seat before earlier inspection completed");
            }
        }
        foreach(int s in new[]{3,4}) {
            if (!localCommander || s!=3) host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=s,deck=deck});
            yield return Wait(()=>host.lobby?.players.Any(p=>p.seat==s && p.isAi && p.ready)==true || host.error!=null,45);
            Check(host.lobby?.players.Any(p=>p.seat==s && p.isAi && p.ready && p.aiDeckName==deck.name)==true,"Ready AI in seat "+s+" "+host.error);
        }
        host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=3,remove=true});
        if (localCommander) Check(host.lobby.players.Any(p=>p.seat==2 && !p.hasDeck && !p.ready),
            "Returning player must submit and ready again despite the earlier queued request");
        yield return Wait(()=>!host.lobby.players.Any(p=>p.seat==3));
        Check(!host.lobby.players.Any(p=>p.seat==3) && host.lobby.players.Any(p=>p.seat==4 && p.isAi),"Remove targets only chosen AI");
        host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=3,deck=deck});
        yield return Wait(()=>host.lobby.players.Any(p=>p.seat==3 && p.isAi));
        if (localCommander) {
            var replacement = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
            replacement.name = "Replacement " + deck.name;
            using (new DelayedCommanderCheck(inspection)) {
                host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=4,deck=replacement});
                yield return Wait(()=>host.lobby.aiPending);
                Check(host.lobby.aiPending && host.lobby.supportsAiCheckCancellation,"Replacement check is cancellable");
                host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=4,cancelCheck=true});
                yield return Wait(()=>!host.lobby.aiPending);
                Check(!host.lobby.aiPending && host.lobby.players.Any(p=>p.seat==4 && p.ready && p.aiDeckName==deck.name),
                    "Cancelling a replacement retains the previous ready AI");
                host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=4,deck=replacement});
                yield return Wait(()=>host.lobby.aiPending);
                Check(host.lobby.aiPending,"Former host has a pending replacement before leaving");
                host.net.Shutdown();
                yield return Wait(()=>guest.lobby.hostSeat==guest.welcome.seat);
                Check(guest.lobby.hostSeat==2 && !guest.lobby.aiPending && guest.lobby.players.Any(p=>p.seat==4 && p.aiDeckName==deck.name),
                    "Successor inherits the original AI immediately on host departure");
            }
            host=guest;
            guest=Connect("NewPlayer","join");
            yield return Wait(()=>guest.welcome!=null);
            Check(guest.welcome?.seat==1,"New human fills former host's seat");
            host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=4,deck=replacement});
            yield return Wait(()=>host.lobby.players.Any(p=>p.seat==4 && p.aiDeckName==replacement.name));
            Check(host.lobby.players.Any(p=>p.seat==4 && p.ready && p.aiDeckName==replacement.name),"Successor replaces the inherited AI");
            host.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=4,cancelCheck=true});
        }
        foreach(var p in new[]{host,guest}) {
            p.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
            p.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        }
        yield return Wait(()=>host.lobby.players.Count(p=>p.ready)==4,40);
        Check(host.lobby.players.Count(p=>p.ready)==4,"Both humans and both bots ready "+host.error+" "+guest.error);
        if (localCommander) Check(host.lobby.players.Any(p=>p.seat==4 && p.ready && p.aiDeckName=="Replacement " + deck.name),
            "Late cancellation leaves the accepted replacement intact");
        Check(guest.lobby.players.All(p=>string.IsNullOrEmpty(p.aiDeckName)),"AI deck selection private to host");
        host.Send<object>(OnlineProtocol.RequestStartMatch,null);
        bool Started() => host.synced && guest.synced &&
            host.view?.forge?.players?.Length==4 && guest.view?.forge?.players?.Length==4;
        yield return Wait(()=>Started() || host.error!=null || guest.error!=null,50);
        Check(Started(),"Both network clients received four-player game "+host.error+" "+guest.error);
        if (externalPort == 0)
        {
            var registry = (OnlineRoomRegistry)Field(service,"roomRegistry");
            Check(registry.TryGet(probeRoomId,out var activeRoom) && activeRoom.match?.IsSa == true,
                "Four-seat room is using SA");
        }
        else
        {
            string match = host.view.matchId;
            Check(!string.IsNullOrEmpty(match) && guest.view.matchId == match,"Both clients joined one external match");
            if (observer != null) {
                yield return Wait(()=>observer.view?.forge?.players?.Length==4);
                Check(observer.view?.matchId==match && observer.view.forge.players.All(p=>(p.hand?.Length??0)==0),
                    "External observer has no private hand");
            }
            void CheckHands()
            {
                foreach (var peer in new[]{host,guest})
                foreach (var player in peer.view.forge.players)
                {
                    int seat=peer.welcome.seat;
                    bool visible=player.seat==seat || (fourSeatConfig.twoHeadedGiant &&
                        OnlineRoomConfig.GiantTeam(player.seat)==OnlineRoomConfig.GiantTeam(seat));
                    Check(player.handCount==7 && (player.hand?.Length ?? 0)==(visible ? 7 : 0),
                        $"Opening hand visible only to its seat or team: seat {seat} looking at {player.seat}");
                }
            }
            CheckHands();
            var token=guest.welcome.reconnectToken;
            guest.net.Shutdown();
            yield return Wait(()=>!guest.net.ShutdownInProgress);
            yield return new WaitForSecondsRealtime(.5f);
            guest=Connect("Resumed","join",token);
            yield return Wait(()=>guest.synced && guest.view?.forge?.players?.Length==4 || guest.error!=null,25);
            Check(guest.synced && guest.welcome?.seat==2 && guest.welcome.resumingMatch &&
                  guest.view?.matchId==match && guest.view.forge?.players?.Length==4,
                  "External reconnect restores seat two and the same game "+guest.error);
            guest.sequence=guest.welcome.lastRequestId+1;
            CheckHands();
        }
        if (commander)
        {
            if (testCompanions)
                Check(new[]{host,guest}.All(p=>p.view.forge.players.All(player=>
                    player.commandCards.Single().printingKey=="IKO/222" && player.commanders.Single().printingKey=="V14/4")),
                    "Both clients see all four leaders and designated companions");
        }
        if (fourSeatConfig.twoHeadedGiant)
        {
            Check(new[]{host,guest}.All(p=>p.view.forge.twoHeadedGiant && p.view.forge.planechase &&
                p.view.forge.players.All(player=>player.life==30)), "Both clients see Giant teams, Planechase and 30 life");
        }
        if (externalPort != 0) {
            // Finish this game on the wire. Disconnecting everyone instead leaves
            // a live match occupying the dedicated server's reconnect window.
            host.Concede();
            if (!fourSeatConfig.twoHeadedGiant) guest.Concede();
            yield return Wait(()=>host.ended!=null && guest.ended!=null || host.rejection!=null || guest.rejection!=null,50);
            Check(host.ended?.winnerSeat is 3 or 4 && guest.ended?.winnerSeat==host.ended.winnerSeat,
                "Dedicated result returned to both seats "+host.rejection+" "+guest.rejection);
            if (observer!=null) {
                yield return Wait(()=>observer.ended!=null);
                Check(observer.ended?.winnerSeat==host.ended.winnerSeat && observer.ended.ownDeck==null,
                    "Observer receives result without a private deck");
            }
        }
        File.WriteAllText(Root+"/network-result.txt","PASS "+fourSeatConfig.formatId+" four-seat AI room");
    }

    IEnumerator Validate()
    {
        service=OnlineMatchService.EnsureInstance();Check(!service.IsOnline,"Isolated service before validation");
        service.validationHistoryDirectory=Path.GetFullPath(Root);
        Check(service.StartDedicatedServer(Port),"Authority server started");
        var human=Connect("Human","create");yield return Wait(()=>human.welcome!=null);Check(human.welcome?.seat==1,"Human obtains host seat1");
        var registry=(OnlineRoomRegistry)Field(service,"roomRegistry");Check(registry.TryGet("ai-1027",out room),"Authority room exists");
        var observer=Connect("Observer","spectate");yield return Wait(()=>observer.welcome!=null);Check(observer.welcome?.seat>2,"Observer obtains spectator identity");
        var own=Deck(false);var ai=Deck(true);string aiOriginal=JsonUtility.ToJson(ai);
        observer.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{deck=ai});yield return Wait(()=>observer.error!=null);
        Check(observer.error!=null&&!room.members.Values.Any(m=>m.isAi),"Spectator cannot add AI");
        human.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=own});
        human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{deck=ai});
        yield return Wait(()=>human.lobby?.players.Any(p=>p.isAi)==true,25);
        Check(room.members.TryGetValue(2,out var bot)&&bot.isAi&&bot.ready&&bot.sceneReady,"Validated bot ready without client synchronization");
        Check(human.lobby.players.Single(p=>p.isAi).seat==2&&OnlineRoomListing.FromRoom(room,false).aiPlayers==1,"Lobby and directory expose AI identity");
        human.error=null;human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{deck=new DeckDefinition()});yield return Wait(()=>human.error!=null);
        Check(human.error!=null&&room.members[2]==bot,"Invalid AI deck rejected without losing previous deck");
        human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{remove=true});yield return Wait(()=>!room.members.ContainsKey(2));Check(!room.members.ContainsKey(2),"Host removes AI");
        human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{deck=ai});yield return Wait(()=>room.members.ContainsKey(2));bot=room.members[2];
        var stranger=Connect("LateJoin","join");yield return Wait(()=>stranger.welcome!=null);Check(stranger.welcome?.seat>2&&room.members[2]==bot,"Joining cannot claim AI seat");
        room.series.nextChooserSeat=2; // chooser fixture, not an engine result
        human.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});yield return Wait(()=>room.members[1].ready);
        human.Send<object>(OnlineProtocol.RequestStartMatch,null);
        yield return Wait(()=>human.view?.forge?.awaitingInput==true,60);
        Check(room.match!=null&&room.playDrawChooserSeat==0&&human.view?.forge?.players?.Length==2,"AI chooses play and real game reaches human input");
        Check(human.view.forge.players.Single(p=>p.seat==2).hand.Length==0,"Human cannot see AI private hand");
        Check(observer.view!=null&&observer.view.forge.players.All(p=>(p.hand?.Length??0)==0),"Observer receives neither private hand");
        human.error=null;human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{remove=true});yield return Wait(()=>human.error!=null);
        Check(human.error!=null&&room.members[2]==bot,"Cannot remove AI during game");
        string token=human.welcome.reconnectToken;human.net.Shutdown();yield return Wait(()=>!room.members[1].connected);
        Check(room.members[1].reconnectWindow.IsActive&&room.members[2]==bot,"Human disconnection retains bot and match");
        human=Connect("Resumed","join",token);yield return Wait(()=>human.welcome!=null&&human.view!=null,20);
        Check(human.welcome?.seat==1&&human.welcome.resumingMatch,"Reconnect restores human participant");
        human.sequence=human.welcome.lastRequestId+1;yield return Wait(()=>room.members[1].sceneReady);
        float openingEnd=Time.realtimeSinceStartup+40;
        while((human.view?.forge?.turn??0)<1&&Time.realtimeSinceStartup<openingEnd){
            var r=human.view?.forge?.request;
            if(human.view?.forge?.awaitingInput==true&&r!=null&&r.requestId!=human.lastNative){
                int keep=Array.FindIndex(r.options,o=>!o.disabled&&(o.id=="ok"||o.id=="keep"));
                if(keep<0)keep=Array.FindIndex(r.options,o=>!o.disabled&&!o.selected);
                if(keep>=0)human.Choose(keep);
            }
            yield return new WaitForSecondsRealtime(.25f);
        }
        Check(human.view.forge.turn>=1,"Real opening completed before concession");
        human.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=human.view.matchId,requestId=human.sequence++,action=new GameAction{type=GameActionType.Concede,playerId=2}});
        yield return Wait(()=>human.ended!=null,25);
        Check(human.ended?.winnerSeat==2,"Spoofed seat is rebound to human: AI cannot be forced to concede");
        Check(human.ended?.winnerSeat==2&&room.series.betweenGames&&room.series.gameNumber==2,"Native concession advances BO3");
        Check(bot.ready&&!bot.reviewing&&room.hostSeat==1,"AI automatically ready and cannot become host");
        Check(JsonUtility.ToJson(bot.deck)==aiOriginal,"AI retains original deck between games");
        yield return Wait(()=>human.replay&&observer.ended!=null,20);
        Check(human.replay&&observer.ended.ownDeck==null,"Human gets replay; observer gets no deck");
        human.ended=null;human.view=null;human.lastNative=0;human.Send<object>(OnlineProtocol.LeaveReview,null);
        human.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});yield return Wait(()=>room.playDrawChooserSeat==1,15);
        Check(room.playDrawChooserSeat==1,"Human loser receives next play/draw choice");
        human.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=2});
        yield return Wait(()=>human.view?.forge?.awaitingInput==true,60);
        bool sawCreature=false,sawAiTurn=false;float end=Time.realtimeSinceStartup+180;int steps=0;float nextAction=0;
        while(human.ended==null&&Time.realtimeSinceStartup<end&&steps<450)
        {
            var v=human.view?.forge;var r=v?.request;
            if(v!=null){sawAiTurn|=v.turnSeat==2;sawCreature|=v.players.Any(p=>p.seat==2&&p.battlefield.Any(c=>c.creature));}
            if(v?.awaitingInput==true&&r!=null&&r.seat==1&&r.requestId!=human.lastNative&&Time.unscaledTime>=nextAction)
            {
                int choice=Array.FindIndex(r.options,o=>!o.disabled&&(o.id=="ok"||o.id=="pass"||o.id=="keep"));
                if(choice<0)choice=Array.FindIndex(r.options,o=>!o.disabled&&!o.selected);
                if(choice>=0){human.Choose(choice);steps++;nextAction=Time.unscaledTime+.25f;}
            }
            yield return null;
        }
        Check(human.ended!=null&&!human.ended.aborted&&human.ended.winnerSeat==2,"AI naturally wins second game without human proxy choices");
        Check(sawAiTurn&&sawCreature,"Real AI turn and creature casting observed");
        Check(room.series.finished&&room.series.player2Wins==2,"BO3 finishes at AI two wins");
        File.WriteAllText(Root+"/final-view.json",ServerSnapshotJson.Serialize(human.ended));
        human.Send<object>(OnlineProtocol.LeaveReview,null);yield return Wait(()=>!room.members[1].reviewing);
        human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{remove=true});yield return Wait(()=>!room.members.ContainsKey(2));
        Check(!room.members.ContainsKey(2),"AI can be removed after completed series");
        human.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{deck=ai});yield return Wait(()=>room.members.ContainsKey(2));
        foreach(var p in probes)if(p.net!=null)p.net.Shutdown();yield return Wait(()=>registry.Count==0,20);
        Check(registry.Count==0,"Last human leaves: orphan AI room removed");
        File.WriteAllText(Root+"/network-result.txt","PASS "+checks.Count+" checks; real dedicated authority + loopback human/spectators; native BO3, reconnect, natural AI win.");
    }
}
#endif
