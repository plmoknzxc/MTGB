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
        public OnlinePlayerViewState view; public OnlineMatchEndedMessage ended;
        public string rejection,error;
        public PrivateDraftUpdate draft;
        public bool replay;
        public void Send<T>(string type,T payload)
        {
            string json=JsonUtility.ToJson(new OnlineEnvelope{type=type,payload=JsonUtility.ToJson(payload)});
            using var writer=new FastBufferWriter(json.Length*2+32,Allocator.Temp);writer.WriteValueSafe(json);
            net.CustomMessagingManager.SendNamedMessage(OnlineProtocol.MessageName,0,writer,NetworkDelivery.ReliableFragmentedSequenced);
        }
    }
    static bool running;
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
            catch(Exception e){File.WriteAllText(resultPath,"FAIL "+e);Cleanup();throw;}
            yield return step;
        }
    }
    void Cleanup(){StartCoroutine(FinishCleanup());}
    IEnumerator FinishCleanup()
    {
        foreach(var p in probes) if(p.net!=null) p.net.Shutdown();
        while(probes.Any(p=>p.net!=null&&p.net.ShutdownInProgress)) yield return null;
        foreach(var p in probes) if(p.net!=null) Destroy(p.net.gameObject);
        service?.Disconnect();
        while(service!=null&&service.IsDisconnecting) yield return null;
        running=false;Destroy(gameObject);
    }
    Probe Connect(string name,string action,OnlineRoomConfig config=null,string token=null,ushort port=18791,string address="127.0.0.1",string roomId="spectator-test")
    {
        var p=new Probe();probes.Add(p);
        var go=new GameObject(name);DontDestroyOnLoad(go);
        var transport=go.AddComponent<UnityTransport>();p.net=go.AddComponent<NetworkManager>();
        p.net.NetworkConfig=new NetworkConfig{NetworkTransport=transport,EnableSceneManagement=false,ConnectionApproval=false};
        transport.SetConnectionData(address,port);
        var manifest=OnlineContentManifest.Build();
        p.net.OnClientConnectedCallback+=id=> {
            p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.MessageName,(sender,reader)=> {
                reader.ReadValueSafe(out string json);var e=JsonUtility.FromJson<OnlineEnvelope>(json);OnlineEnvelopeCodec.Decode(e);
                if(e.type==OnlineProtocol.DraftHand)p.draft=JsonUtility.FromJson<PrivateDraftUpdate>(e.payload);
                if(e.type==OnlineProtocol.Welcome)p.welcome=JsonUtility.FromJson<OnlineWelcomeMessage>(e.payload);
                if(e.type==OnlineProtocol.Lobby)p.lobby=JsonUtility.FromJson<OnlineLobbyState>(e.payload);
                if(e.type==OnlineProtocol.MatchEnded)p.ended=ServerSnapshotJson.Deserialize<OnlineMatchEndedMessage>(e.payload);
                if(e.type==OnlineProtocol.Error)p.error=e.payload;
                if(e.type==OnlineProtocol.ActionRejected)p.rejection=e.payload;
                if(e.type==OnlineProtocol.ReplayChunk)p.replay=true;
                if(e.type==OnlineProtocol.StartMatch)p.view=ServerSnapshotJson.Deserialize<OnlineStartMatchMessage>(e.payload).view;
                if(e.type==OnlineProtocol.StateUpdate)p.view=ServerSnapshotJson.Deserialize<OnlineStateUpdateMessage>(e.payload).view;
                if(e.type==OnlineProtocol.ResyncState)p.view=ServerSnapshotJson.Deserialize<OnlineResyncMessage>(e.payload).view;
                if(p.view!=null&&(e.type==OnlineProtocol.StartMatch||e.type==OnlineProtocol.ResyncState))
                    p.Send(OnlineProtocol.HashReport,new OnlineHashReportMessage{appliedSequence=p.view.appliedSequence,stateHash=p.view.viewHash});
            });
            p.Send(OnlineProtocol.Hello,new OnlineHelloMessage{displayName=name,roomId=roomId,roomAction=action,manifest=manifest,
                supportsOmniscienceDraft=true,supportsCubePools=true,supportsMixedDraft=true,supportsDraft=true,supportsExpandedSealed=true,supportsSealed=true,supportsSealedRecipes=true,reconnectToken=token,requestedRoomConfig=config??new OnlineRoomConfig{bestOf=3}});
        };
        Check(p.net.StartClient(),"Probe could not connect");return p;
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

    static bool HoldsOpeningHand(Probe player, string name)
    {
        var hand = player.view?.forge?.players?.FirstOrDefault(p => p.seat == player.welcome.seat)?.hand;
        return hand?.Length == 7 && hand.All(card => card.name == name);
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
