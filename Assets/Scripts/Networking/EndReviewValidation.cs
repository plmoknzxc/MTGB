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

public sealed partial class EndReviewValidation : MonoBehaviour
{
    public static bool AutomaticCase;
    public static bool FiveCase;
    static bool defaultDeparture;
    static string Output=>FiveCase?".tools/room-browser/end-review-five-result.txt":ReconnectCase?".tools/bo3-room-1021/native-network-result.txt":".tools/room-browser/end-review-"+(defaultDeparture?"skip":AutomaticCase?"auto":"manual")+"-result.txt";
    readonly List<Probe> probes=new List<Probe>();
    OnlineMatchService service;
    sealed class Probe
    {
        public NetworkManager net;
        public OnlineWelcomeMessage welcome;
        public OnlineLobbyState lobby;
        public OnlinePlayerViewState view; public OnlineMatchEndedMessage ended;
        public string rejection,error,startTicket;
        public OnlineReplaySeries series;
        public bool replay, deferred, denied, syncConfirmed, holdInitialSync;
        public void Send<T>(string type,T payload)
        {
            string json=JsonUtility.ToJson(new OnlineEnvelope{type=type,payload=JsonUtility.ToJson(payload)});
            using var writer=new FastBufferWriter(json.Length*2+32,Allocator.Temp);writer.WriteValueSafe(json);
            net.CustomMessagingManager.SendNamedMessage(OnlineProtocol.MessageName,0,writer,NetworkDelivery.ReliableFragmentedSequenced);
        }
    }
    bool previousAutoSave;
    static bool running;
    public static void RunDefaultDeparture()
    {
        if(running)return;
        defaultDeparture=true;AutomaticCase=false;Run();
    }
    public static void Run()
    {
        if(running)return;
        if(!Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true || ReplayRepository.ValidationDirectory!=null)
            throw new InvalidOperationException("End review validation requires idle play mode");
        running=true;
        Directory.CreateDirectory(Path.GetDirectoryName(Output));File.WriteAllText(Output,"RUNNING");lifecycleChecks.Clear();
        var runner=new GameObject("EndReviewValidation").AddComponent<EndReviewValidation>();
        DontDestroyOnLoad(runner);runner.StartCoroutine(runner.Guard(runner.Validate()));
    }
    static void Check(bool yes,string message){if(ReconnectCase){lifecycleChecks.Add((yes?"PASS ":"FAIL ")+message);File.WriteAllLines(".tools/bo3-room-1021/native-network-checks.txt",lifecycleChecks);}if(!yes)throw new Exception(message);}
    IEnumerator Guard(IEnumerator routine)
    {
        while(true) {
            object step;
            try {if(!routine.MoveNext()){Cleanup();yield break;}step=routine.Current;}
            catch(Exception e){File.WriteAllText(Output,"FAIL "+e);Cleanup();throw;}
            yield return step;
        }
    }
    void Cleanup(){GamePreferences.SetAutoSaveReplays(previousAutoSave);StartCoroutine(FinishCleanup());}
    IEnumerator FinishCleanup()
    {
        foreach(var p in probes) if(p.net!=null) p.net.Shutdown();
        while(probes.Any(p=>p.net!=null&&p.net.ShutdownInProgress)) yield return null;
        foreach(var p in probes) if(p.net!=null) Destroy(p.net.gameObject);
        service?.Disconnect();
        while(service!=null&&service.IsDisconnecting) yield return null;
        if(ReconnectCase || FiveCase || !AutomaticCase)UnityEngine.SceneManagement.SceneManager.LoadScene("Main");
        FiveCase=false;
        if (service!=null) service.validationHistoryDirectory=null;
        ReplayRepository.ValidationDirectory=null;
        defaultDeparture=false;running=false;Destroy(gameObject);
    }
    Probe Connect(string name,string action,string token="")
    {
        var p=new Probe();probes.Add(p);
        var go=new GameObject(name);DontDestroyOnLoad(go);
        var transport=go.AddComponent<UnityTransport>();p.net=go.AddComponent<NetworkManager>();
        p.net.NetworkConfig=new NetworkConfig{NetworkTransport=transport,EnableSceneManagement=false,ConnectionApproval=false};
        transport.SetConnectionData("127.0.0.1",18791);
        var manifest=(OnlineContentManifest)typeof(OnlineMatchService).GetField("localManifest",BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
        p.net.OnClientConnectedCallback+=id=> {
            p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.ReplayBlock,(sender,reader)=>{
                var block=OnlineMatchService.ReadReplayBlock(reader);
                OnlineMatchService.AckReplayBlock(p.net,block.matchId,block.index+1);
                if(block.index==block.count-1)p.replay=true;
            });
            p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.MessageName,(sender,reader)=> {
                reader.ReadValueSafe(out string json);var e=JsonUtility.FromJson<OnlineEnvelope>(json);OnlineEnvelopeCodec.Decode(e);
                if(e.type==OnlineProtocol.Welcome)p.welcome=JsonUtility.FromJson<OnlineWelcomeMessage>(e.payload);
                if(e.type==OnlineProtocol.Lobby)p.lobby=JsonUtility.FromJson<OnlineLobbyState>(e.payload);
                if(e.type==OnlineProtocol.MatchEnded)p.ended=ServerSnapshotJson.Deserialize<OnlineMatchEndedMessage>(e.payload);
                if(e.type==OnlineProtocol.Error)p.error=e.payload;
                if(e.type==OnlineProtocol.ActionRejected)p.rejection=e.payload;
                if(e.type==OnlineProtocol.ReplayChunk)p.replay=true;
                if(e.type==OnlineProtocol.ReplayDeferred)p.deferred=true;
                if(e.type==OnlineProtocol.ReplayUnavailable)p.denied=true;
                if(e.type==OnlineProtocol.SyncConfirmed)p.syncConfirmed=true;
                if(e.type==OnlineProtocol.StartMatch)
                {
                    var start=ServerSnapshotJson.Deserialize<OnlineStartMatchMessage>(e.payload);
                    p.view=start.view;p.startTicket=start.replaySeriesTicket;
                }
                if(e.type==OnlineProtocol.ReplaySeries)p.series=ServerSnapshotJson.Deserialize<OnlineReplaySeries>(e.payload);
                if(e.type==OnlineProtocol.StateUpdate)p.view=ServerSnapshotJson.Deserialize<OnlineStateUpdateMessage>(e.payload).view;
                if(e.type==OnlineProtocol.ResyncState)p.view=ServerSnapshotJson.Deserialize<OnlineResyncMessage>(e.payload).view;
                if(p.view!=null&&((e.type==OnlineProtocol.StartMatch&&!p.holdInitialSync)||e.type==OnlineProtocol.ResyncState))
                    p.Send(OnlineProtocol.HashReport,new OnlineHashReportMessage{appliedSequence=p.view.appliedSequence,stateHash=p.view.viewHash});
            });
            p.Send(OnlineProtocol.Hello,new OnlineHelloMessage{supportsReplayDownload=true,supportsSeriesReplay=true,displayName=name,roomId="spectator-test",roomAction=action,reconnectToken=token,manifest=manifest,requestedRoomConfig=new OnlineRoomConfig{bestOf=3}});
        };
        Check(p.net.StartClient(),"Probe could not connect");return p;
    }
    IEnumerator Wait(Func<bool> condition,float seconds=12)
    {
        float end=Time.realtimeSinceStartup+seconds;
        while(!condition()&&Time.realtimeSinceStartup<end)yield return null;
    }
    void Update(){if(Time.frameCount%150==0)foreach(var p in probes)if(p.net.IsConnectedClient)p.Send(OnlineProtocol.Heartbeat,new OnlineHeartbeatMessage());}
    IEnumerator Validate()
    {
        previousAutoSave=GamePreferences.AutoSaveReplays;GamePreferences.SetAutoSaveReplays(AutomaticCase);
        ReplayRepository.ValidationDirectory=Path.GetFullPath(".tools/room-browser/replay-validation/"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(ReplayRepository.Root);
        var existingFiles=defaultDeparture ? ReplayRepository.ListFiles().ToHashSet() : null;
        service=OnlineMatchService.EnsureInstance();
        service.validationHistoryDirectory=Path.Combine(ReplayRepository.Root,"Server");
        Check(service.StartLanHost(18791,"你","end-review-validation","spectator-test",new OnlineRoomConfig{bestOf=FiveCase?5:AutomaticCase?1:3}),"Host failed");
        yield return Wait(()=>service.HasJoinedLobby);
        var second=Connect("对手","join");yield return Wait(()=>second.welcome!=null);
        var observer=Connect("旁观者","spectate");yield return Wait(()=>observer.welcome!=null);
        var forest=CardDatabaseRepository.LoadAll().First(c=>c.cardName=="Forest");
        var mountain=CardDatabaseRepository.LoadAll().First(c=>c.cardName=="Mountain");
        var own=new DeckDefinition{name="Review test",cards=new List<DeckEntry>{new DeckEntry{setCode=forest.setCode,collectorNumber=forest.CollectorNumber,count=60}}};
        var other=new DeckDefinition{name="Private opponent deck",cards=new List<DeckEntry>{new DeckEntry{setCode=mountain.setCode,collectorNumber=mountain.CollectorNumber,count=60}}};
        if(ReconnectCase)other.sideboard.Add(new DeckEntry{setCode=forest.setCode,collectorNumber=forest.CollectorNumber,count=4});
        service.SubmitDeck(own);second.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=other});
        yield return Wait(()=>service.LobbyState.players.Count(p=>p.hasDeck)==2);
        service.SetReady(true);second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>service.LobbyState.players.Count(p=>p.ready)==2);service.RequestStartMatch();
        if(!AutomaticCase) {
            yield return Wait(()=>service.LobbyState.playDrawChooserSeat!=0);
            if(service.LobbyState.playDrawChooserSeat==1)service.ChoosePlayDraw(true);
            else second.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=1});
        }
        yield return Wait(()=>service.DuelView?.forge?.players?.Length==2&&UnityEngine.Object.FindFirstObjectByType<BattlefieldController>()!=null,65);
        yield return Wait(()=>second.syncConfirmed && service.InteractionState==OnlineClientInteractionState.Idle);
        Check(service.DuelView?.forge?.players?.Length==2,"No live view");
        Check(second.syncConfirmed && service.InteractionState==OnlineClientInteractionState.Idle,"Players did not finish initial scene synchronization");
        Check(service.DuelView.forge.players.All(p=>(p.reviewLibrary?.Length??0)==0),"Library exposed before game ended");
        Check(service.ValidationSaEngine(service.DuelView.matchId)==true,"LAN match uses SA");
        service.Concede();
        yield return Wait(()=>service.EndReview!=null,20);
        Check(service.EndReview!=null,"No end review");
        if(FiveCase){var tail=ValidateFiveGames(second,observer,own,other);while(tail.MoveNext())yield return tail.Current;yield break;}
        if(defaultDeparture){
            string id=service.EndReview.matchId;
            yield return Wait(()=>GameObject.Find("MatchResult/Result/前往换备")!=null);
            var panel=GameObject.Find("MatchResult/Result").transform;
            Check(!panel.Find("ReplayChoice").gameObject.activeSelf && !service.OffersEndReplay,"Premature replay prompt");
            panel.Find("前往换备").GetComponent<UnityEngine.UI.Button>().onClick.Invoke();
            yield return Wait(()=>OnlineLobbyPanel.HasBattlefieldLobby && service.EndReview==null);
            Check(OnlineLobbyPanel.HasBattlefieldLobby && service.EndReview==null,"Default departure did not enter sideboarding");
            string archive=Path.Combine(ReplayRepository.Root,"Server");
            yield return Wait(()=>Directory.GetFiles(archive,"*"+id+".mtgbr").Length==1);
            Check(Directory.GetFiles(archive,"*"+id+".mtgbr").Length==1,"Missing separate LAN server copy");
            var waiting=(HashSet<string>)typeof(OnlineMatchService).GetField("expectedReplays",BindingFlags.NonPublic|BindingFlags.Instance).GetValue(service);
            var decoding=(HashSet<string>)typeof(OnlineMatchService).GetField("decodingReplays",BindingFlags.NonPublic|BindingFlags.Instance).GetValue(service);
            yield return Wait(()=>!waiting.Contains(id)&&!decoding.Contains(id));
            Check(!waiting.Contains(id)&&!decoding.Contains(id),"Host replay still in flight");
            Check(existingFiles.SetEquals(ReplayRepository.ListFiles()) && GameObject.Find("SaveReplay")==null,"Default departure added a personal recording or opened a save prompt");
            File.WriteAllText(Output,"PASS: no choice during sideboarding, direct sideboard transition, no personal recording; server archive "+id);
            yield break;
        }
        yield return new WaitForSecondsRealtime(1);
        Check(BattlefieldController.IsBattlefieldSceneActive,"Auto-left battlefield");
        Check(!service.IsInMatch&&service.EndReview.winnerSeat==2,"Wrong result");
        Check(!service.CanSubmitRuleAction,"Result screen permits rule actions");
        if(ReconnectCase){var tail=ValidateSeriesReconnect(second,observer,own,other);while(tail.MoveNext())yield return tail.Current;yield break;}
        var players=service.DuelView.forge.players;
        Check(players.Length==2,"Final view lost a player");
        var mine=players.First(p=>p.seat==1);var theirs=players.First(p=>p.seat==2);
        Check(mine.reviewLibrary?.Length==mine.libraryCount&&mine.reviewLibrary.Length>0,"Own remaining library unavailable");
        Check(mine.hand.Length==mine.handCount,"Own hand unavailable");
        Check((theirs.reviewLibrary?.Length??0)==0&&theirs.hand.Length==0,"Opponent private zones leaked");
        Check(service.EndReview.ownDeck.cards.Single().PrintingKey==own.cards.Single().PrintingKey,"Wrong own deck");
        yield return Wait(()=>second.ended!=null&&observer.ended!=null);
        Check(second.ended.finalView.forge.players.First(p=>p.seat==1).reviewLibrary.Length==0,"Other seat sees our library");
        Check(observer.ended.ownDeck==null||observer.ended.ownDeck.cards==null||observer.ended.ownDeck.cards.Count==0,"Observer deck leak");
        Check(observer.ended.finalView.forge.players.All(p=>(p.reviewLibrary?.Length??0)==0&&p.hand.Length==0),"Observer private zones leaked");
        Check(service.EndReplayDecided==(AutomaticCase || !service.OffersEndReplay),"Replay decision mode wrong");
        ScreenCapture.CaptureScreenshot("D:/project/MTGB/.tools/room-browser/end-result"+(AutomaticCase?"-auto":"")+".png");yield return new WaitForEndOfFrame();
        var controller=UnityEngine.Object.FindFirstObjectByType<BattlefieldController>();
        var result=GameObject.Find("MatchResult").transform.Find("Result");
        var leave=GameObject.Find("Canvas").GetComponentsInChildren<UnityEngine.UI.Button>(true).First(b=>b.name=="LeaveReview");
        Check(GameObject.Find("ReviewBar")==null&&!leave.gameObject.activeSelf,"Unexpected top bar/early leave button");
        result.Find("查看战场").GetComponent<UnityEngine.UI.Button>().onClick.Invoke();
        Check(!result.gameObject.activeSelf&&leave.gameObject.activeSelf,"Continue did not enter inspection");
        yield return new WaitForSecondsRealtime(.3f);
        ScreenCapture.CaptureScreenshot("D:/project/MTGB/.tools/room-browser/end-review-battlefield.png");yield return new WaitForEndOfFrame();
        var library=GameObject.Find("Canvas").transform.Find("ZonePiles_PlayerBottomLeft/Pile_牌库").GetComponent<UnityEngine.UI.Button>();
        library.onClick.Invoke();
        var picker=GameObject.Find("CardSelectionOverlay");
        Check(picker!=null&&picker.transform.Find("CardSelection/Title").GetComponent<UnityEngine.UI.Text>().text=="你的剩余牌库","Library did not open shared picker");
        Check(picker.GetComponentsInChildren<UnityEngine.UI.Button>().All(b=>!b.name.StartsWith("Select_")),"Review exposes rule choices");
        picker.transform.Find("CardSelection/NextPage").GetComponent<UnityEngine.UI.Button>().onClick.Invoke();
        yield return null;
        Check(picker.transform.Find("CardSelection/Page").GetComponent<UnityEngine.UI.Text>().text.StartsWith("2 /"),"Review pagination failed");
        yield return new WaitForSecondsRealtime(.3f);ScreenCapture.CaptureScreenshot("D:/project/MTGB/.tools/room-browser/end-own-deck.png");yield return new WaitForEndOfFrame();
        leave.onClick.Invoke();yield return null;
        Check(!picker.activeSelf&&result.gameObject.activeSelf&&!leave.gameObject.activeSelf&&service.EndReview!=null,"Leave shortcut failed to reopen result");
        result.Find("查看战场").GetComponent<UnityEngine.UI.Button>().onClick.Invoke();
        Check(leave.gameObject.activeSelf&&!result.gameObject.activeSelf,"Repeated inspection failed");
        leave.onClick.Invoke();
        if(!AutomaticCase)
        {
            var end=service.EndReview;
            Check(end.series.betweenGames && !service.OffersEndReplay && string.IsNullOrEmpty(end.replayTicket)
                && !(end.replaySeries?.games?.Length>0) && second.startTicket?.Length==32
                && string.IsNullOrEmpty(observer.startTicket),"Invalid private BO3 reservation");
            service.DecideEndReplay(true);
            Check(service.ReplayChoice==OnlineMatchService.ReplayChoiceState.Undecided,"Premature replay choice");
            yield return new WaitForSecondsRealtime(1);
            Check(ReplayRepository.ListFiles().Length==0,"Replay leaked during sideboarding");
            service.LeaveEndReview(false);
            yield return Wait(()=>OnlineLobbyPanel.HasBattlefieldLobby && service.EndReview==null);
            Check(service.LobbyState.series.betweenGames,"Deferred replay blocked sideboarding");
            var flags=BindingFlags.Instance|BindingFlags.NonPublic;
            var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",flags).GetValue(service);
            Check(registry.TryGet(service.CurrentRoomId,out var room),"Missing test room");
            // Drop volatile state exactly like a restart. Only the durable ticket survives.
            typeof(OnlineMatchService).GetMethod("ClearReplayReceivers",flags).Invoke(service,null);
            var transfers=(System.Collections.IList)typeof(OnlineMatchService).GetField("replayTransfers",flags).GetValue(service);
            transfers.Clear();
            typeof(OnlineMatchService).GetMethod("EndDisconnectedSeries",flags).Invoke(service,new object[]{room,1,"验证系列赛结束"});
            yield return new WaitForSecondsRealtime(0.5f);
            Invoke(service,"RecoverPendingSeries");
            yield return Wait(()=>service.SeriesReplays.Length==1);
            Check(service.SeriesReplays.Length==1 && service.SeriesReplays.Single().matchId==end.matchId
                && ReplayRepository.ListFiles().Length==0,"Expected a single decision after the series ended");
            service.DecideSeriesReplays(new[]{end.matchId});
            Invoke(service,"ClearReplayReceivers");
            typeof(OnlineMatchService).GetMethod("RecoverPendingReplays",flags).Invoke(service,null);
            yield return Wait(()=>ReplayRepository.ListFiles().Length==1,20);
            Check(ReplayRepository.ListFiles().Length==1,"Missing replay after reconnect");
            var recovered=ReplayRepository.Load(ReplayRepository.ListFiles().Single());
            try{Check(recovered.matchId==end.matchId && recovered.winnerSeat==2,"Wrong recovered replay");}
            finally{recovered.ReleaseCache();}
            typeof(OnlineMatchService).GetMethod("RecoverPendingReplays",flags).Invoke(service,null);
            yield return new WaitForSecondsRealtime(0.5f);
            Check(ReplayRepository.ListFiles().Length==1,"Duplicate replay after recovery");
            File.WriteAllText(Output,"PASS: BO3 withheld, sideboard transition, forfeit, lost transfer state, persistent receipt recovery and SA playback");
            yield break;
        }
        yield return Wait(()=>service.EndReplayStatus=="录像已保存",20);
        Check(service.EndReplayStatus=="录像已保存","Replay save failed: "+service.EndReplayStatus);
        Check(BattlefieldController.IsBattlefieldSceneActive,"Saving replay left review");
        var stored = ReplayRepository.Load(ReplayRepository.ListFiles().Single());
        try
        {
            Check(stored.matchId == service.EndReview.matchId && stored.FrameCount > 0 &&
                stored.Frame(0).views.Length == 2 && stored.Frame(stored.FrameCount-1).views.Length == 2,
                "Saved SA recording must reopen with both seat views");
            Check(stored.Frame(stored.FrameCount-1).views.All(v=>v.players.All(p=>(p.reviewLibrary?.Length??0)==0)),
                "A shared recording must not contain private library order");
        }
        finally { stored.ReleaseCache(); }
        service.LeaveEndReview(AutomaticCase);yield return new WaitForSecondsRealtime(1);
        Check(AutomaticCase?UnityEngine.SceneManagement.SceneManager.GetActiveScene().name=="Main"&&!service.IsOnline:OnlineLobbyPanel.HasBattlefieldLobby&&service.LobbyState.series.betweenGames,"Manual exit/sideboard transition failed");
        File.WriteAllText(Output,"PASS: real host + opponent + observer; real SA concession; centered result retained in battlefield; own hand/library/deck; opponent/observer privacy; read-only result; "+(AutomaticCase?"automatic replay save and explicit room exit":"manual replay save and explicit sideboard transition"));
    }
}
#endif
