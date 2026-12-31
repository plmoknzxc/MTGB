#if UNITY_EDITOR
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Unity.Collections;
using Unity.Netcode;
using Unity.Netcode.Transports.UTP;
using UnityEngine;

public sealed partial class MatchPreparationValidation : MonoBehaviour
{
    const string Output=".tools/room-browser/preparation-result.txt";
    string resultPath = Output;
    readonly List<Probe> probes=new List<Probe>();
    OnlineMatchService service;
    sealed class Probe
    {
        public NetworkManager net;
        public OnlineWelcomeMessage welcome;
        public OnlineLobbyState lobby;
        public readonly List<OnlineChatMessage> chat = new();
        public OnlinePlayerViewState view; public OnlineMatchEndedMessage ended;
        public string rejection,error,confirmedMatch;
        public int wire, errorVersion;
        public bool dropped;
        public string reason;
        public bool Synced => view?.matchId != null && confirmedMatch == view.matchId && view.forge?.players?.Length == 2;
        public PrivateDraftUpdate draft;
        public bool replay;
        public Action<OnlineReplayChunk> onReplayChunk;
        public string deniedReplay;
        public readonly OnlineStateStream stream = new();
        public int patches, fullViews, tableSnapshots;
        public bool sawWaitingCommanderTable;
        public long traffic, receipt;
        public void Send<T>(string type,T payload)
        {
            string json=JsonUtility.ToJson(new OnlineEnvelope{version=wire,type=type,payload=JsonUtility.ToJson(payload)});
            using var writer=new FastBufferWriter(json.Length*2+32,Allocator.Temp);writer.WriteValueSafe(json);
            net.CustomMessagingManager.SendNamedMessage(OnlineProtocol.MessageName,0,writer,NetworkDelivery.ReliableFragmentedSequenced);
        }
    }
    static bool running;
    private void IsolateMatches()
    {
        string path = Path.GetFullPath(".tools/room-browser/sa-validation/" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(path);
        service.validationHistoryDirectory = path;
    }
    private void CheckWorker(string id)
    {
        Check(service.ValidationSaEngine(id) == true, "Unexpected engine for " + id);
        File.AppendAllText(resultPath, "\nWorker SA " + id);
    }
    public static void Run()
    {
        if(running)return;running=true;
        Directory.CreateDirectory(".tools/room-browser");File.WriteAllText(Output,"RUNNING");
        var runner=new GameObject("MatchPreparationValidation").AddComponent<MatchPreparationValidation>();
        DontDestroyOnLoad(runner);runner.StartCoroutine(runner.Guard(runner.Validate()));
    }
    static void Check(bool yes,string message){if(!yes)throw new Exception(message);}
    IEnumerator Guard(IEnumerator routine)
    {
        while(true) {
            object step;
            try {if(!routine.MoveNext()){Cleanup();yield break;}step=routine.Current;}
            catch(Exception e){File.AppendAllText(resultPath,"\nFAIL "+e);Cleanup();throw;}
            yield return step;
        }
    }
    void Cleanup(){StartCoroutine(FinishCleanup());}
    IEnumerator FinishCleanup()
    {
        foreach(var p in probes) if(p.net!=null) p.net.Shutdown();
        while(probes.Any(p=>p.net!=null&&p.net.ShutdownInProgress)) yield return null;
        foreach(var p in probes) if(p.net!=null) Destroy(p.net.gameObject);
        if (service != null) service.validationHistoryDirectory = null;
        service?.Disconnect();
        while(service!=null&&service.IsDisconnecting) yield return null;
        running=false;Destroy(gameObject);
    }
    Probe Connect(string name,string action,OnlineRoomConfig config=null,string token=null,ushort port=18791,string address="127.0.0.1",string roomId="spectator-test",bool draftAbilities=true,
        int wire=OnlineProtocol.Version,int protocol=OnlineProtocol.Version,bool requestReplays=false)
    {
        var p=new Probe{wire=wire};probes.Add(p);
        var go=new GameObject(name);DontDestroyOnLoad(go);
        var transport=go.AddComponent<UnityTransport>();p.net=go.AddComponent<NetworkManager>();
        // All probes pause together during scene loads and Editor captures.
        transport.MaxPacketQueueSize = OnlineMatchService.TransportPacketQueueCapacity;
        p.net.NetworkConfig=new NetworkConfig{NetworkTransport=transport,EnableSceneManagement=false,ConnectionApproval=false};
        transport.SetConnectionData(address,port);
        var manifest=OnlineContentManifest.Build();
        manifest.protocolVersion=protocol;
        if(protocol==23)manifest.gameVersion="2.0.5";
        p.net.OnClientDisconnectCallback+=id=>{p.dropped=true;p.reason=p.net.DisconnectReason;};
        p.net.OnClientConnectedCallback+=id=> {
            if(requestReplays)p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.ReplayBlock,(sender,reader)=>{
                var chunk=OnlineMatchService.ReadReplayBlock(reader);
                p.replay=true;
                p.onReplayChunk?.Invoke(chunk);
                if(chunk.index+1<chunk.count)OnlineMatchService.AckReplayBlock(p.net,chunk.matchId,chunk.index+1);
            });
            p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.MessageName,(sender,reader)=> {
                reader.ReadValueSafe(out string json);var e=JsonUtility.FromJson<OnlineEnvelope>(json);OnlineEnvelopeCodec.Decode(e);
                if(e.type==OnlineProtocol.DraftHand)p.draft=JsonUtility.FromJson<PrivateDraftUpdate>(e.payload);
                if(e.type==OnlineProtocol.Welcome)p.welcome=JsonUtility.FromJson<OnlineWelcomeMessage>(e.payload);
                if(e.type==OnlineProtocol.RoomChat) p.chat.Add(JsonUtility.FromJson<OnlineChatMessage>(e.payload));
                if(e.type==OnlineProtocol.Lobby) {
                    p.lobby=JsonUtility.FromJson<OnlineLobbyState>(e.payload);
                    if(p.lobby.tableSeat>0)p.tableSnapshots++;
                    if(p.lobby.pod?.tables?.Any(t=>!t.playing && t.seats?.Length==4)==true)
                        p.sawWaitingCommanderTable=true;
                }
                if(e.type==OnlineProtocol.MatchEnded)p.ended=ServerSnapshotJson.Deserialize<OnlineMatchEndedMessage>(e.payload);
                if(e.type==OnlineProtocol.Error){p.error=e.payload;p.errorVersion=e.version;}
                if(e.type==OnlineProtocol.ActionRejected)p.rejection=e.payload;
                if(e.type==OnlineProtocol.ReplayUnavailable)p.deniedReplay=JsonUtility.FromJson<OnlineReplayRequest>(e.payload).matchId;
                if(e.type==OnlineProtocol.ReplayChunk) {
                    p.replay=true;
                    p.onReplayChunk?.Invoke(JsonUtility.FromJson<OnlineReplayChunk>(e.payload));
                }
                if(e.type==OnlineProtocol.StartMatch || e.type==OnlineProtocol.ResyncState)p.confirmedMatch=null;
                if(e.type==OnlineProtocol.SyncConfirmed && p.view!=null)p.confirmedMatch=p.view.matchId;
                if(e.type==OnlineProtocol.StartMatch)p.view=ServerSnapshotJson.Deserialize<OnlineStartMatchMessage>(e.payload).view;
                if (OnlineMatchService.OnlineStateStreamBoundary(e.type)) p.stream.Reset();
                if (e.type==OnlineProtocol.StateUpdate || e.type==OnlineProtocol.StateDelta)
                {
                    p.traffic += reader.Length;
                    if (e.type==OnlineProtocol.StateDelta) { e.payload=p.stream.Expand(e.payload); p.patches++; }
                    else p.fullViews++;
                    var update=ServerSnapshotJson.Deserialize<OnlineStateUpdateMessage>(e.payload);
                    p.view=update.view;
                    Check(p.view.receivedWireHash==p.view.viewHash,"snapshot hash mismatch");
                    if (update.requestId!=0) p.receipt=update.requestId;
                    p.stream.Remember(e.payload,p.view);
                }
                if(e.type==OnlineProtocol.ResyncState)p.view=ServerSnapshotJson.Deserialize<OnlineResyncMessage>(e.payload).view;
                if(p.view!=null&&(e.type==OnlineProtocol.StartMatch||e.type==OnlineProtocol.ResyncState))
                    p.Send(OnlineProtocol.HashReport,new OnlineHashReportMessage{appliedSequence=p.view.appliedSequence,stateHash=p.view.viewHash});
            });
            if(wire==23) {
                p.Send(OnlineProtocol.Hello,new OnlineHelloMessage{displayName=name,roomId=roomId,roomAction=action,
                    manifest=manifest,reconnectToken=token,requestedRoomConfig=config??new OnlineRoomConfig(),
                    supportsFourSeats=true,supportsDraft=true,supportsSealed=true});
                return;
            }
            p.Send(OnlineProtocol.Hello,new OnlineHelloMessage{displayName=name,roomId=roomId,roomAction=action,manifest=manifest,
                supportsReplayDownload=requestReplays, supportsStateDelta=!legacySnapshots, supportsDraftAbilities=draftAbilities, supportsDraftAgendas=draftAbilities, supportsConspiracyTables=draftAbilities, supportsPublicTable=true,
                supportsCommanderDraft=true,supportsDraftTables=true,supportsCommanderSeats=true,supportsChat=true,supportsDraftPod=true,supportsFourSeats=true,supportsRochesterDraft=true,supportsOmniscienceDraft=true,supportsCubePools=true,supportsMixedDraft=true,supportsDraft=true,supportsExpandedSealed=true,supportsSealed=true,supportsSealedRecipes=true,reconnectToken=token,requestedRoomConfig=config??new OnlineRoomConfig{bestOf=3}});
        };
        Check(p.net.StartClient(),"Probe could not connect");return p;
    }
    public static void RunVersionGate(string address,ushort port,bool before=false)
    {
        if(running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true)return;
        Directory.CreateDirectory(".tools/room-browser");
        var test=new GameObject("Protocol validation").AddComponent<MatchPreparationValidation>();
        DontDestroyOnLoad(test);
        test.resultPath=".tools/room-browser/version-gate-"+(before?"before":address=="127.0.0.1"?"loopback":"after")+".txt";
        File.WriteAllText(test.resultPath,"START");
        running=true;
        test.StartCoroutine(test.Guard(test.VersionGate(address,port,before)));
    }
    IEnumerator VersionGate(string address,ushort port,bool before)
    {
        if(address=="127.0.0.1" && !before) {
            service=OnlineMatchService.EnsureInstance();
            IsolateMatches();
            bool previous=service.validationLoopback;
            service.validationLoopback=true;
            try { Check(service.StartDedicatedServer(port),"local server start failed"); }
            finally { service.validationLoopback=previous; }
        }
        string room="qa-"+Guid.NewGuid().ToString("N").Substring(0,12);
        int current=before?23:OnlineProtocol.Version;
        Probe Client(string action,int wire,int manifest,string id,string token=null) =>
            Connect("QA "+probes.Count,action,new OnlineRoomConfig{noShuffle=!before},token,port,address,id,wire:wire,protocol:manifest);
        var host=Client("create",current,current,room);
        yield return Wait(()=>host.lobby!=null || host.dropped || host.error!=null,20);
        Check(host.welcome?.seat==1 && host.lobby!=null,"host "+host.error+" "+host.reason);
        File.AppendAllText(resultPath,$"\nv{current} create OK");
        if(!before) {
            foreach(var item in new[]{"create","join","spectate","reconnect","manifest"}) {
                int wire=item=="manifest"?current:23;
                string action=item=="reconnect" || item=="manifest"?"join":item;
                var probe=Client(action,wire,23,item=="create"?room+"b":room,
                    item=="reconnect"?Guid.NewGuid().ToString("N"):null);
                yield return Wait(()=>probe.dropped || probe.welcome!=null);
                var error=string.IsNullOrEmpty(probe.error)?null:JsonUtility.FromJson<OnlineErrorMessage>(probe.error);
                Check(probe.dropped && probe.welcome==null && probe.lobby==null && probe.view==null &&
                    (error==null ? probe.reason==OnlineProtocol.UpdateRequired :
                        probe.errorVersion==wire && error.code=="protocol-mismatch" && error.message==OnlineProtocol.UpdateRequired),
                    item+" "+probe.error+" "+probe.reason);
                File.AppendAllText(resultPath,$"\nv{wire}/23 {item} rejected + disconnected, update notice via "+
                    (error==null?"disconnect":"v"+probe.errorVersion+" error"));
            }
        }
        var guest=Client("join",current,current,room);
        yield return Wait(()=>guest.lobby!=null || guest.dropped || guest.error!=null,20);
        Check(guest.welcome?.seat==2 && guest.lobby!=null && !host.dropped,"guest "+guest.error+" "+guest.reason);
        File.AppendAllText(resultPath,$"\nv{current} join seat 2 OK");
        if(!before) {
            var test=AuraTargets(host,guest);
            while(test.MoveNext()) yield return test.Current;
        }
        File.AppendAllText(resultPath,"\nPASS");
    }
    // Exercise the actual two-seat server after a rejected join. Plot and
    // normal casting share the same hand card but only casting needs a target.
    IEnumerator AuraTargets(Probe host,Probe guest)
    {
        var pair=new[]{host,guest};
        bool Failed()=>pair.Any(p=>p.dropped || p.rejection!=null || p.error!=null);
        string Errors()=>string.Join(",",pair.Select(p=>p.rejection ?? p.error ?? p.reason));
        var deck=new DeckDefinition{name="QA aura",cards=new List<DeckEntry>{
            Lands("Ornithopter",1),Lands("Memnite",1),Lands("Demonic Ruckus",1),Lands("Mountain",57)}};
        host.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        guest.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=LandDeck("Forest")});
        yield return Wait(()=>host.lobby.players.Count(p=>p.hasDeck)==2 || Failed());
        Check(host.lobby.players.Count(p=>p.hasDeck)==2,"register decks "+Errors());
        foreach(var p in pair)p.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>host.lobby.players.Count(p=>p.ready)==2 || Failed());
        Check(host.lobby.players.Count(p=>p.ready)==2,"ready "+Errors());
        host.Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
        // BO1 chooses the starting seat on the server. Only BO3 prompts
        // for play/draw. The host can play its second land on turn 3 or 4.
        yield return Wait(()=>pair.All(p=>p.Synced) || Failed(),60);
        Check(pair.All(p=>p.Synced && p.view.HasValidHash()),"match start "+Errors());
        long[] ids={0,0};
        int target=0;
        for(int step=0;step<120;step++) {
            Check(pair.All(p=>p.view.forge.players.All(x=>x.seat==p.welcome.seat || x.hand.Length==0)),
                "exposed hand");
            var state=host.view.forge;
            var board=state.players.Single(x=>x.seat==1).battlefield;
            if(target!=0 && state.stackCount==0 && board.Any(c=>c.name=="Demonic Ruckus")) {
                foreach(var p in pair) {
                    var field=p.view.forge.players.Single(x=>x.seat==1).battlefield;
                    Check(p.view.HasValidHash() && field.Single(c=>c.name=="Demonic Ruckus").attachedToId==target &&
                        field.Single(c=>c.id==target).power==(field.Single(c=>c.id==target).name=="Memnite"?2:1),
                        "wrong attachment or power");
                }
                File.AppendAllText(resultPath,"\nAura on second target, power +1, private hands and both hashes OK");
                host.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=host.view.matchId,requestId=++ids[0],
                    action=new GameAction{type=GameActionType.Concede,playerId=1}});
                yield return Wait(()=>pair.All(p=>p.ended!=null) || Failed(),40);
                Check(pair.All(p=>p.ended?.winnerSeat==2 && !p.ended.aborted),"match ending "+Errors());
                yield break;
            }
            var actor=pair.Single(p=>p.view.forge.awaitingInput);
            var req=actor.view.forge.request;
            string id=req.options.Any(o=>o.id=="keep")?"keep":"ok";
            if(req.kind=="dialog") {
                Check(req.seat==1 && req.options.Any(o=>o.id=="choice:1"),"missing plot choice");
                id="choice:0";
            } else if(req.kind=="InputSelectTargets") {
                var targets=req.options.Where(o=>!o.disabled && board.Any(c=>"card:"+c.id==o.id &&
                    (c.name=="Ornithopter" || c.name=="Memnite"))).ToArray();
                Check(req.seat==1 && target==0 && targets.Length==2,"missing or repeated target selection");
                id=targets[1].id;
                target=board.Single(c=>"card:"+c.id==id).id;
            } else if(req.seat==2 && state.turnSeat==2 && state.phase=="MAIN1" && state.stackCount==0) {
                // The Forest-only opponent must also play a land. Otherwise
                // the player on the draw reaches cleanup with eight cards.
                var forest=actor.view.forge.players.Single(x=>x.seat==2).hand
                    .FirstOrDefault(c=>c.name=="Forest" && req.options.Any(o=>o.id=="card:"+c.id && !o.disabled));
                if(forest!=null)id="card:"+forest.id;
            } else if(req.seat==1 && state.turnSeat==1 && state.phase=="MAIN1" && state.stackCount==0) {
                Check(state.turn<=4,"aura not resolved by the host's second turn");
                var hand=state.players.Single(x=>x.seat==1).hand;
                foreach(var name in new[]{"Mountain","Ornithopter","Memnite","Demonic Ruckus"}) {
                    var card=hand.FirstOrDefault(c=>c.name==name && req.options.Any(o=>o.id=="card:"+c.id && !o.disabled));
                    if(card==null || name=="Demonic Ruckus" && state.turn<3)continue;
                    id="card:"+card.id;
                    break;
                }
            }
            int option=Array.FindIndex(req.options,o=>!o.disabled && o.id==id);
            Check(option>=0,"unexpected "+req.kind+" "+state.phase+" "+id);
            long seq=host.view.appliedSequence;
            actor.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=host.view.matchId,
                requestId=++ids[req.seat-1],action=new GameAction{type=GameActionType.ConfirmChoice,
                    playerId=req.seat,sourceObjectId=req.requestId,optionId=option}});
            yield return Wait(()=>pair.All(p=>p.view.appliedSequence>seq) || Failed());
            Check(!Failed() && pair.All(p=>p.view.appliedSequence>seq),"choice "+step+" "+id+" "+Errors());
        }
        throw new Exception("Aura regression did not finish");
    }
    IEnumerator Wait(Func<bool> condition,float seconds=12)
    {
        float end=Time.realtimeSinceStartup+seconds;
        while(!condition()&&Time.realtimeSinceStartup<end)yield return null;
    }
    double nextProbeHeartbeat;
    void Update()
    {
        double now = Time.realtimeSinceStartupAsDouble;
        if (now < nextProbeHeartbeat) return;
        nextProbeHeartbeat = now + 5;
        foreach (var p in probes)
            if (p.net.IsConnectedClient)
                p.Send(OnlineProtocol.Heartbeat,new OnlineHeartbeatMessage { nonce=DateTime.UtcNow.Ticks });
    }
    static DeckEntry Lands(string name, int count)
    {
        var land = CardDatabaseRepository.LoadAll().First(card => card.cardName == name);
        return new DeckEntry { setCode = land.setCode, collectorNumber = land.CollectorNumber, count = count };
    }

    static DeckDefinition LandDeck(string name) =>
        new DeckDefinition { name = name, cards = new List<DeckEntry> { Lands(name, 60) } };

    static bool HoldsOpeningHand(Probe player, string name, int count = 7)
    {
        var hand = player.view?.forge?.players?.FirstOrDefault(p => p.seat == player.welcome.seat)?.hand;
        return hand?.Length == count && hand.All(card => card.name == name);
    }

    IEnumerator Validate()
    {
        service=OnlineMatchService.EnsureInstance();
        string lastStatus=""; service.StatusChanged += value => lastStatus=value;
        Check(service.Connect("127.0.0.1",18792,"Timeout test","preparation-validation","closed-room",null,"join"),"Connect start failed");
        float started=Time.realtimeSinceStartup;
        yield return Wait(()=>!service.IsOnline&&!service.IsDisconnecting,10);
        Check(!service.IsOnline&&!service.IsDisconnecting,"Closed host left client connecting");
        Check(Time.realtimeSinceStartup-started<9,"Admission timeout exceeded bound");
        Check(lastStatus.Contains("超时")||lastStatus.Contains("中断"),"Missing failure explanation: "+lastStatus);
        Check(service.StartDedicatedServer(18791),"Server start failed");
        var missing=Connect("Missing room","join");
        yield return Wait(()=>missing.error!=null||!missing.net.IsClient,8);
        Check(missing.welcome==null,"Missing room was silently created");
        var first=Connect("Player A","create");yield return Wait(()=>first.welcome!=null);
        var second=Connect("Player B","join");yield return Wait(()=>second.welcome!=null);
        Check(first.welcome?.seat==1&&second.welcome?.seat==2,"Player admission failed");
        var deck=LandDeck("Forest");
        deck.sideboard.Add(Lands("Island",1));
        first.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        second.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=LandDeck("Swamp")});
        yield return Wait(()=>first.lobby.players.Count(p=>p.hasDeck)==2);
        first.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>first.lobby.players.Count(p=>p.ready)==2);
        first.Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
        yield return Wait(()=>first.lobby.playDrawChooserSeat!=0);
        int chooser=first.lobby.playDrawChooserSeat;Check(chooser==1||chooser==2,"No play/draw choice");
        Check(first.view==null&&second.view==null,"Opening hand exposed before play/draw choice");
        var choosing=chooser==1?first:second;var other=chooser==1?second:first;
        other.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=other.welcome.seat});
        yield return new WaitForSecondsRealtime(.3f);Check(first.view==null,"Non-chooser selected play/draw");
        choosing.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=other.welcome.seat});
        yield return Wait(()=>first.view?.forge?.players?.Length==2,65);
        Check(first.view?.forge?.players?.Length==2,"Game did not start after choice");
        yield return Wait(()=>other.view?.forge?.awaitingInput==true,10);
        Check(other.view.forge.awaitingInput,"Chosen first player did not receive first mulligan decision");
        yield return Wait(()=>HoldsOpeningHand(first,"Forest") && HoldsOpeningHand(second,"Swamp"));
        Check(HoldsOpeningHand(first,"Forest") && HoldsOpeningHand(second,"Swamp"),"Original competitors saw the wrong opening hands");
        var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
        var room=registry.Rooms.Single();
        Check(room.series.nextChooserSeat==chooser,"Draw chooser state lost");
        yield return Wait(()=>room.members.Values.All(player=>player.sceneReady));
        second.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=second.view.matchId,requestId=1,
            action=new GameAction{type=GameActionType.Concede,playerId=2}});
        yield return Wait(()=>first.ended!=null && second.ended!=null && first.lobby.series.betweenGames,30);
        Check(first.ended?.winnerSeat==1 && second.ended?.winnerSeat==1 && first.lobby.series.betweenGames,
            "Concession did not advance both clients to sideboarding: "+second.rejection);
        first.Send<object>(OnlineProtocol.LeaveReview,null);
        second.Send<object>(OnlineProtocol.LeaveReview,null);
        first.view=null;second.view=null;
        first.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=LandDeck("Mountain")});
        first.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>first.error!=null && !room.members[1].HasAcceptedDeck);
        Check(first.error!=null && !room.members[1].HasAcceptedDeck && !room.members[1].ready,"Unregistered sideboard cards accepted");
        deck.cards[0].count=59;
        deck.cards.Add(Lands("Island",1));
        deck.sideboard[0]=Lands("Forest",1);
        first.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        first.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return new WaitForSecondsRealtime(.3f);Check(room.playDrawChooserSeat==0,"Started before both ready");
        second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>first.lobby.playDrawChooserSeat==2);
        Check(room.playDrawChooserSeat==2&&room.match==null,"Both ready did not automatically advance to loser's choice");
        Check(first.view==null&&second.view==null,"Next opening hand exposed before choice");
        second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=false});
        yield return Wait(()=>first.lobby.playDrawChooserSeat==0);Check(room.playDrawChooserSeat==0,"Cancel readiness left stale choice");
        second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>first.lobby.playDrawChooserSeat==2);
        second.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=2});
        yield return Wait(()=>second.view?.forge?.players?.Length==2,65);
        Check(room.match!=null&&room.series.gameNumber==2&&!room.series.betweenGames,"Next game did not start automatically");
        Check(room.members[1].deck.cards.Any(c=>c.PrintingKey==deck.cards[1].PrintingKey && c.count==1)
            && room.members[1].deck.sideboard.Single().PrintingKey==deck.cards[0].PrintingKey,"Game two did not use the legal sideboard swap");
        yield return Wait(()=>room.members.Values.All(player=>player.sceneReady));
        first.ended=null;second.ended=null;
        second.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=second.view.matchId,requestId=2,
            action=new GameAction{type=GameActionType.Concede,playerId=2}});
        yield return Wait(()=>first.ended?.series?.finished==true && second.ended?.series?.finished==true,30);
        Check(first.ended?.series?.player1Wins==2 && second.ended?.series?.player2Wins==0 && room.series.finished,"BO3 did not finish 2-0");
        string oldMatch=second.view.matchId;
        first.Send<object>(OnlineProtocol.LeaveReview,null);
        second.Send<object>(OnlineProtocol.LeaveReview,null);
        first.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=LandDeck("Mountain")});
        second.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=LandDeck("Plains")});
        first.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>first.lobby.players.Count(p=>p.ready)==2);
        first.Send<object>(OnlineProtocol.RequestStartMatch,null);
        yield return Wait(()=>first.lobby.playDrawChooserSeat>0 && second.lobby.playDrawChooserSeat==first.lobby.playDrawChooserSeat);
        chooser=first.lobby.playDrawChooserSeat;
        Check((chooser==1 || chooser==2) && !first.lobby.series.finished && first.lobby.series.gameNumber==1
            && second.lobby.series.player1Wins==0 && first.lobby.series.player2Wins==0,"Rematch retained the old score or skipped the new opening choice");
        choosing=chooser==1?first:second;
        choosing.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=1});
        yield return Wait(()=>HoldsOpeningHand(first,"Mountain") && HoldsOpeningHand(second,"Plains"),65);
        Check(HoldsOpeningHand(first,"Mountain") && HoldsOpeningHand(second,"Plains") &&
            first.view.matchId!=oldMatch && first.view.matchId==second.view.matchId &&
            first.view.forge.firstPlayerSeat==1 && second.view.forge.firstPlayerSeat==1,
            "Rematch did not use both new decks and the chosen first player");
        var drawSeries=new OnlineSeriesState{bestOf=3,nextChooserSeat=2};drawSeries.RecordGameResult(0);Check(drawSeries.nextChooserSeat==2,"Draw changed chooser");
        File.WriteAllText(Output,"PASS: two UDP clients; opening choice and private hands; illegal replacement rejected; legal sideboarding; cancel/re-ready; 2-0 series; same-room rematch starts 0-0; seven Mountains and seven Plains; both views agree on first player.");
    }
}
#endif
