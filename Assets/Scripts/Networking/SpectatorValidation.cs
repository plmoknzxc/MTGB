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

public sealed class SpectatorValidation : MonoBehaviour
{
    static bool four, combat, teamPlanes, unrestrictedTable;
    static int commanderSeats;
    static string commanderEvent,saOutput;
    int declaredAttacker, defendingSeat, declaredBlocker;
    bool checkedDamage;
    static string Output=>saOutput ?? (unrestrictedTable?".tools/room-browser/unrestricted-giant-result.txt":teamPlanes?".tools/room-browser/table-variants-result.txt":!string.IsNullOrEmpty(commanderEvent)?$".tools/room-browser/{commanderEvent}-result.txt":combat?".tools/room-browser/four-combat-result.txt":four?".tools/room-browser/four-room-result.txt":".tools/room-browser/spectator-result.txt");
    readonly List<Probe> probes=new List<Probe>();
    OnlineMatchService service;
    sealed class Probe
    {
        public NetworkManager net;
        public OnlineWelcomeMessage welcome;
        public OnlineLobbyState lobby;
        public readonly List<OnlineChatMessage> chat = new();
        public OnlinePlayerViewState view;
        public string rejection,error;
        public bool replay;
        public bool synced;
        public string badFrame;
        public long sequence;
        // The loopback driver can answer interactive plane effects every frame.
        // Count setup messages, resync and heartbeats in the same rolling budget.
        readonly Queue<double> sent = new Queue<double>();
        public bool CanSubmit()
        {
            while (sent.Count > 0 && Time.realtimeSinceStartupAsDouble - sent.Peek() >= OnlineMessageGuard.RateWindowSeconds)
                sent.Dequeue();
            return sent.Count < OnlineMessageGuard.MaxMessagesPerWindow - 12;
        }
        public OnlineMatchEndedMessage ended;
        public void Send<T>(string type,T payload)
        {
            if (teamPlanes) sent.Enqueue(Time.realtimeSinceStartupAsDouble);
            string json=JsonUtility.ToJson(new OnlineEnvelope{type=type,payload=JsonUtility.ToJson(payload)});
            using var writer=new FastBufferWriter(json.Length*2+32,Allocator.Temp);writer.WriteValueSafe(json);
            net.CustomMessagingManager.SendNamedMessage(OnlineProtocol.MessageName,0,writer,NetworkDelivery.ReliableFragmentedSequenced);
        }
    }
    static bool running;
    public static void Run()
    {
        StartValidation(false);
    }
    public static void RunFour() => StartValidation(true);
    public static void RunFourCombat() => StartValidation(true,true);
    public static void RunCommanderCombat(int seats)
    {
        if(seats is <3 or >5)throw new ArgumentOutOfRangeException(nameof(seats));
        StartValidation(true,true,seats:seats);
    }
    public static void RunLoki() => StartValidation(true,false,OnlineRoomConfig.Loki);
    public static void RunHeroes() => StartValidation(true,false,OnlineRoomConfig.Heroes);
    public static void RunArkenstone() => StartValidation(true,false,OnlineRoomConfig.Arkenstone);
    public static void RunIxalan() => StartValidation(true,false,OnlineRoomConfig.Ixalan);
    public static void RunPizza() => StartValidation(true,false,OnlineRoomConfig.Pizza);
    public static void RunClans() => StartValidation(true,false,OnlineRoomConfig.Dragonstorm);
    public static void RunFrontier() => StartValidation(true,false,OnlineRoomConfig.Frontier);
    public static void RunRings() => StartValidation(true,false,OnlineRoomConfig.MiddleEarth);
    public static void RunNauctis() => StartValidation(true,false,OnlineRoomConfig.Nauctis);
    public static void RunTableVariants() => StartValidation(true,table:true);
    public static void RunUnrestrictedGiant() => StartValidation(true,table:true,unrestricted:true);
    public static void RunSaPlanarAnte() => StartValidation(false,sa:true,savedOrder:true,diyPermission:true,ante:true,planarAnte:true);
    public static void RunSaAnte() => StartValidation(false,sa:true,savedOrder:true,diyPermission:true,ante:true);
    public static void RunSaBrawl(bool clear) => StartValidation(false,sa:true,brawlClear:clear);
    public static void RunSaDiyPermission() => StartValidation(false,sa:true,diyPermission:true);
    public static void RunSaDuel() => StartValidation(false,sa:true);
    public static void RunSaSavedOrder() => StartValidation(false,sa:true,savedOrder:true);
    public static void RunSaPlanes() => StartValidation(true,sa:true);
    public static void RunSaSchemes() => StartValidation(false,sa:true,withSchemes:true);
    public static void RunSaPublic() => StartValidation(false,sa:true,withVanguard:true);
    public static bool Running => running;
    static void StartValidation(bool commander,bool checkCombat=false,string mode=null,bool table=false,bool unrestricted=false,bool sa=false,bool withVanguard=false,bool withSchemes=false,bool savedOrder=false,bool diyPermission=false,bool? brawlClear=null,bool ante=false,bool planarAnte=false,int seats=4)
    {
        if(running || OnlineMatchService.Instance?.IsOnline==true)return;
        commanderSeats=seats;four=commander;teamPlanes=table;unrestrictedTable=unrestricted;combat=checkCombat;commanderEvent=mode;running=true;
        saOutput=sa ? ".tools/room-browser/"+(commander?"sa-planes":planarAnte?"sa-ante-planar":ante?"sa-ante":brawlClear.HasValue?"sa-brawl":withVanguard?"sa-public":withSchemes?"sa-schemes":savedOrder?"sa-order":diyPermission?"sa-diy-permission":"sa-duel")+"-result.txt" : null;
        if(seats!=4)saOutput=$".tools/room-browser/commander-{seats}-combat-result.txt";
        Directory.CreateDirectory(".tools/room-browser");File.WriteAllText(Output,"RUNNING");
        var runner=new GameObject("SpectatorValidation").AddComponent<SpectatorValidation>();
        DontDestroyOnLoad(runner);runner.StartCoroutine(runner.Guard(sa?runner.ValidateSaRoom(withVanguard,withSchemes,savedOrder,diyPermission,brawlClear,ante,planarAnte):four?runner.ValidateFour():runner.Validate()));
    }
    static void Check(bool yes,string message){if(!yes)throw new Exception(message);}
    IEnumerator Guard(IEnumerator routine)
    {
        while(true) {
            object step;
            try {if(!routine.MoveNext()){Cleanup();yield break;}step=routine.Current;}
            catch(Exception e){File.WriteAllText(Output,"FAIL "+e);Cleanup();throw;}
            yield return step;
        }
    }
    void Cleanup(){StartCoroutine(ReleasePeers());}
    IEnumerator ReleasePeers()
    {
        foreach(var p in probes)if(p.net!=null)p.net.Shutdown();
        while(probes.Any(p=>p.net!=null&&p.net.ShutdownInProgress))yield return null;
        foreach(var p in probes)if(p.net!=null)Destroy(p.net.gameObject);
        service?.Disconnect();
        while(service!=null&&service.IsDisconnecting)yield return null;
        if(service!=null)service.validationHistoryDirectory=null;
        running=false;Destroy(gameObject);
    }
    Probe Connect(string name,string action,OnlineRoomConfig requested=null,string token=null)
    {
        var p=new Probe();probes.Add(p);
        var go=new GameObject(name);DontDestroyOnLoad(go);
        var transport=go.AddComponent<UnityTransport>();
        transport.MaxPacketQueueSize=OnlineMatchService.TransportPacketQueueCapacity;
        p.net=go.AddComponent<NetworkManager>();
        p.net.NetworkConfig=new NetworkConfig{NetworkTransport=transport,EnableSceneManagement=false,ConnectionApproval=false};
        transport.SetConnectionData("127.0.0.1",18790);
        var manifest=(OnlineContentManifest)typeof(OnlineMatchService).GetField("localManifest",BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
        p.net.OnClientConnectedCallback+=id=> {
            p.net.CustomMessagingManager.RegisterNamedMessageHandler(OnlineProtocol.MessageName,(sender,reader)=> {
                reader.ReadValueSafe(out string json);var e=JsonUtility.FromJson<OnlineEnvelope>(json);OnlineEnvelopeCodec.Decode(e);
                if(e.type==OnlineProtocol.Welcome)p.welcome=JsonUtility.FromJson<OnlineWelcomeMessage>(e.payload);
                if(e.type==OnlineProtocol.RoomChat) p.chat.Add(JsonUtility.FromJson<OnlineChatMessage>(e.payload));
                if(e.type==OnlineProtocol.Lobby)p.lobby=JsonUtility.FromJson<OnlineLobbyState>(e.payload);
                if(e.type==OnlineProtocol.Error)p.error=e.payload;
                if(e.type==OnlineProtocol.ActionRejected)p.rejection=e.payload;
                if(e.type==OnlineProtocol.ReplayChunk)p.replay=true;
                if(e.type==OnlineProtocol.MatchEnded)p.ended=ServerSnapshotJson.Deserialize<OnlineMatchEndedMessage>(e.payload);
                if(e.type==OnlineProtocol.StartMatch)p.view=ServerSnapshotJson.Deserialize<OnlineStartMatchMessage>(e.payload).view;
                if(e.type==OnlineProtocol.StateUpdate)p.view=ServerSnapshotJson.Deserialize<OnlineStateUpdateMessage>(e.payload).view;
                if(e.type==OnlineProtocol.ResyncState)p.view=ServerSnapshotJson.Deserialize<OnlineResyncMessage>(e.payload).view;
                if(e.type==OnlineProtocol.SyncConfirmed)p.synced=true;
                if(saOutput!=null && (e.type==OnlineProtocol.StartMatch || e.type==OnlineProtocol.StateUpdate ||
                    e.type==OnlineProtocol.ResyncState || e.type==OnlineProtocol.MatchEnded)){
                    var frame=p.ended?.finalView ?? p.view;
                    if(frame?.forge==null || frame.viewerSeat!=p.welcome?.seat || !frame.HasValidHash())
                        p.badFrame="Invalid seat/hash on "+name+" "+e.type;
                    else if(p.welcome.seat>p.welcome.playerCapacity && (frame.forge.request!=null ||
                        frame.forge.awaitingInput || frame.forge.players?.Any(a=>a.hand?.Length>0)==true ||
                        p.ended?.ownDeck!=null))
                        p.badFrame="Private data on spectator "+e.type;
                }
                if(saOutput!=null && e.type==OnlineProtocol.StartMatch && p.view!=null){
                    p.Send(OnlineProtocol.SceneReady,new OnlineSceneReadyMessage{initialStateHash=p.view.viewHash});
                    return;
                }
                if(p.view!=null&&(e.type==OnlineProtocol.StartMatch||e.type==OnlineProtocol.ResyncState))
                    p.Send(OnlineProtocol.HashReport,new OnlineHashReportMessage{appliedSequence=p.view.appliedSequence,stateHash=p.view.viewHash});
            });
            p.Send(OnlineProtocol.Hello,new OnlineHelloMessage{displayName=name,roomId="spectator-test",roomAction=action,manifest=manifest,supportsFourSeats=four,supportsCommanderSeats=true,supportsChat=true,supportsCommanderEvents=true,supportsNauctis=true,supportsSeriesParties=true, supportsQuestParties=true,supportsTableVariants=true,supportsPublicTable=true,supportsDraftAgendas=true,reconnectToken=token,requestedRoomConfig=requested??new OnlineRoomConfig{commanderTableSize=commanderSeats,formatId=teamPlanes && !unrestrictedTable ? "modern" : four&&!teamPlanes?"commander":"none",commanderEvent=commanderEvent,twoHeadedGiant=teamPlanes,planechase=teamPlanes,skipDeckCheck=unrestrictedTable}});
        };
        Check(p.net.StartClient(),"Probe could not connect");return p;
    }
    IEnumerator Wait(Func<bool> condition,float seconds=12)
    {
        float end=Time.realtimeSinceStartup+seconds;
        while(!condition()&&Time.realtimeSinceStartup<end)yield return null;
    }
    void Update(){if(Time.frameCount%150==0)foreach(var p in probes)if(p.net.IsConnectedClient)p.Send(OnlineProtocol.Heartbeat,new OnlineHeartbeatMessage());}
    // One server and independent Unity Transport endpoints. No injected game state or forced engine.
    // Both peers have the same legal opening. The first player's Sram dies to
    // the second player's Humiliation, returns and triggers after recasting only if reset.
    sealed class BrawlCheck
    {
        internal const string Leader="KLR/32", Saw="BRR/7", Flyer="BRR/37", Removal="HBG/25";
        internal bool clear, returned, answered, complete;
        int beforeSaw=-1;

        internal DeckDefinition Deck()
        {
            var deck=new DeckDefinition {name="SA Brawl",format="brawl"};
            deck.commanders.Add(new DeckEntry {setCode="KLR",collectorNumber="32",count=1});
            deck.mainOrder.AddRange(new[]{Flyer,Removal,Saw});
            deck.mainOrder.AddRange(Enumerable.Repeat("10E/364",96));
            foreach(var group in deck.mainOrder.GroupBy(k=>k)) {
                var id=group.Key.Split('/');
                deck.cards.Add(new DeckEntry {setCode=id[0],collectorNumber=id[1],count=group.Count()});
            }
            return deck;
        }

        internal string Choose(DuelSeatView view, int first)
        {
            var r=view.request;
            var mine=view.players.Single(p=>p.seat==r.seat);
            bool victim=r.seat==first;
            bool Can(DuelCardView c)=>r.options.Any(o=>!o.disabled && o.id=="card:"+c.id);
            if(r.kind=="dialog" && !returned) {
                Check(victim && r.options.Single(o=>o.id=="choice:0").label=="移回统帅区" &&
                    r.options.Single(o=>o.id=="choice:1").label=="留在坟墓场","Wrong command destination");
                returned=true;
                return "choice:0";
            }
            if(r.kind=="InputConfirm") {
                Check(victim && returned && !answered && r.sourceCard?.commander==true && !r.sourceCard.faceDown &&
                    r.sourceCard.printingKey==Leader && r.sourceCard.id==mine.commanders.Single().id &&
                    r.message=="Remove all perpetual modifications from your commander?" &&
                    r.options.Single(o=>o.id=="ok").label=="清除永久改动" &&
                    r.options.Single(o=>o.id=="cancel").label=="保留永久改动","Wrong Brawl confirmation");
                answered=true;
                return clear?"ok":"cancel";
            }
            if(r.kind=="InputSelectTargets" && !victim && !returned && !r.options.Any(o=>o.id=="ok" && !o.disabled))
                return "card:"+view.players.Single(p=>p.seat==first).battlefield.Single(c=>c.printingKey==Leader).id;
            if(r.kind!="InputPassPriority" || view.phase!="MAIN1" || view.turnSeat!=r.seat || view.stackCount!=0) return null;
            var land=mine.hand.FirstOrDefault(c=>c.land && Can(c));
            if(land!=null)return "card:"+land.id;
            var general=mine.commanders.FirstOrDefault();
            if(general!=null && Can(general)) {
                Check(!returned || (answered && mine.battlefield.Count(c=>c.land)==4),"Commander tax missing");
                return "card:"+general.id;
            }
            if(!victim && !returned) {
                var flyer=mine.hand.FirstOrDefault(c=>c.printingKey==Flyer);
                if(flyer!=null)return "card:"+flyer.id;
                var removal=mine.hand.Single(c=>c.printingKey==Removal);
                if(general==null && Can(removal))return "card:"+removal.id;
            }
            if(victim && answered && general==null) {
                Check(mine.commanderCastCounts.Single()==2,"Missing commander cast after return");
                if(beforeSaw<0) {
                    beforeSaw=mine.handCount;
                    return "card:"+mine.hand.Single(c=>c.printingKey==Saw).id;
                }
                Check(mine.battlefield.Any(c=>c.printingKey==Saw) && mine.handCount==beforeSaw-(clear?0:1),
                    "Unexpected Sram draw");
                complete=true;
            }
            return null;
        }
    }

    IEnumerator CheckAnteRematch(OnlineRoomState room,Probe[] players,Probe observer,DeckDefinition original)
    {
        var active=players.Append(observer).ToArray();
        bool Errors()=>active.Any(p=>p.error!=null || p.badFrame!=null || p.rejection!=null);
        string Problems()=>string.Join(" ",active.Select(p=>p.error??p.badFrame??p.rejection));
        for(int game=2;game<=3;game++) {
            bool newSeries=game==3;
            Check(room.series.finished==newSeries && room.series.betweenGames!=newSeries &&
                observer.ended.winnerSeat==1 && observer.ended.ownDeck==null,"Wrong ante result");
            int changes=game-1;
            foreach(var p in players) {
                int seat=p.welcome.seat;
                var interim=p.ended.ownDeck;
                var registered=room.members[seat].seriesOriginalDeck;
                Check(registered.mainOrder.SequenceEqual(original.mainOrder) &&
                    registered.cards.Sum(e=>e.count)==10 && room.members[seat].seriesDeckChanged &&
                    interim.cards.Sum(e=>e.count)==10+(seat==1?changes:-changes) &&
                    interim.mainOrder.Count==interim.cards.Sum(e=>e.count),"Ante transfer or original deck changed "+seat+" G"+game);
            }
            foreach(var p in active) {
                p.ended=null;p.synced=false;p.replay=false;
                p.Send(OnlineProtocol.LeaveReview,new OnlineReadyMessage());
            }
            yield return Wait(()=>room.members.Values.All(m=>!m.reviewing) || Errors());
            foreach(var p in players)p.Send(OnlineProtocol.SetReady,new OnlineReadyMessage {ready=true});
            if(newSeries) {
                yield return Wait(()=>room.members[1].ready && room.members[2].ready || Errors());
                players[room.hostSeat-1].Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
            }
            yield return Wait(()=>room.playDrawChooserSeat!=0 || Errors());
            Check(room.playDrawChooserSeat>0 && (newSeries || room.playDrawChooserSeat==2),
                "Wrong play/draw chooser "+Problems());
            players[room.playDrawChooserSeat-1].Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=1});
            // SyncConfirmed can acknowledge the empty loading frame. Wait for the
            // new game's first seat-specific position on every connection.
            yield return Wait(()=>active.All(p=>p.synced && p.view?.matchId==room.match?.MatchId &&
                p.view?.forge?.players?.Length==2) || Errors(),30);
            Check(!Errors() && room.match?.IsSa==true && active.All(p=>p.synced && p.view.forge.anteEnabled),
                "SA rematch not ready G"+game+" SA="+room.match?.IsSa+" "+
                string.Join(",",active.Select(p=>$"{p.synced}/{p.view?.forge?.phase}/{p.view?.forge?.anteEnabled}"))+" "+Problems());
            foreach(var p in players) {
                int seat=p.welcome.seat;
                var member=room.members[seat];
                Check(member.deck.mainOrder.SequenceEqual(newSeries?original.mainOrder:member.registeredDeck.mainOrder),"Main order not restored");
                var own=p.view.forge.players.Single(owner=>owner.seat==seat);
                if(room.config.planechase)Check(p.view.forge.planechase && own.attractionDeckCount==10 &&
                    own.contraptionDeckCount==15 && member.deck.attractions.Select(c=>c.PrintingKey).SequenceEqual(original.attractions.Select(c=>c.PrintingKey)) &&
                    member.deck.contraptions.Select(c=>c.PrintingKey).SequenceEqual(original.contraptions.Select(c=>c.PrintingKey)),
                    "Lost planechase or auxiliary decks after ante G"+game);
                Check(own.libraryCount==(newSeries?2:seat==1?3:1) &&
                    own.anteCards.Single().printingKey==member.deck.mainOrder[0] &&
                    own.hand.Select(c=>c.printingKey).SequenceEqual(member.deck.mainOrder.Skip(1).Take(7)),
                    "Wrong ante or library G"+game+" seat "+seat);
            }
            var loser=players[1];
            loser.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage {matchId=room.match.MatchId,
                requestId=++loser.sequence,action=new GameAction {type=GameActionType.Concede,playerId=2}});
            yield return Wait(()=>active.All(p=>p.ended!=null) || Errors(),20);
            Check(!Errors() && active.All(p=>p.ended!=null && !p.ended.aborted && p.ended.winnerSeat==1),
                "Ante concession failed "+Problems());
        }
    }

    IEnumerator ValidateSaRoom(bool withVanguard,bool withSchemes,bool savedOrder,bool diyPermission,bool? brawlClear,bool ante,bool planarAnte)
    {
        int seats=four?4:2;
        var brawl=brawlClear.HasValue ? new BrawlCheck {clear=brawlClear.Value} : null;
        bool variant=withVanguard || withSchemes;
        var config=new OnlineRoomConfig { formatId=four?"commander":"none",planechase=four || planarAnte,
            allowCustomContent=diyPermission, noShuffle=savedOrder, minimumMainDeckSize=four?99:variant?60:10, startingLife=four?40:variant?20:1 };
        if(ante){config.useAnte=true;config.bestOf=3;}
        if(brawl!=null)config=new OnlineRoomConfig {formatId="brawl",startingLife=25,noShuffle=true};
        if(variant) {
            var table=new SaTableSetup(2);
            if(withSchemes) {
                foreach(var card in SaTableSetup.ByName.Values.Where(c=>c.section==SaTableSetup.Section.Schemes).Take(20))
                    table.seats[1].Add((card,Array.Empty<string>()));
            } else table.seats[0].Add((SaTableSetup.ByName["Serra"],Array.Empty<string>()));
            config.publicTable=SaRoomTable.Encode(table);
        }
        service=OnlineMatchService.EnsureInstance();
        string folder=Path.GetFullPath(".tools/room-browser");
        service.validationHistoryDirectory=folder;
        Check(!service.IsOnline && service.StartDedicatedServer(18790),"Could not start isolated SA room");
        var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
        for(int i=0;i<=seats;i++) {
            var peer=Connect("SA "+(i+1),i==0?"create":i==seats?"spectate":"join",config);
            yield return Wait(()=>peer.welcome!=null || peer.error!=null);
            Check(peer.welcome?.seat==i+1 && peer.welcome.playerCapacity==seats,"Wrong seat "+(i+1)+" "+peer.error);
        }
        var players=probes.Take(seats).ToArray();
        var observer=probes[seats];
        var room=registry.Rooms.Single();
        bool Errors()=>probes.Any(p=>p.badFrame!=null || p.rejection!=null || p.error!=null);
        string Problems()=>string.Join(" ",probes.Select(p=>p.badFrame??p.rejection??p.error??p.ended?.reason));
        var deck=new DeckDefinition{name="SA UDP",format=config.formatId};
        deck.cards.Add(new DeckEntry{setCode="10E",collectorNumber="364",count=four?99:variant?60:6});
        if(four)deck.commanders.Add(new DeckEntry{setCode="CHK",collectorNumber="19",count=1});
        // Any seven out of ten contain both a zero-cost 1/1 and a basic land.
        else if(!variant)deck.cards.Add(new DeckEntry{setCode="SOM",collectorNumber="174",count=4});
        if(planarAnte) {
            var catalog=SaTableSetup.ByName.Values;
            deck.attractions.AddRange(catalog.Where(c=>c.section==SaTableSetup.Section.Attractions).Take(10).Select(c=>c.Entry()));
            deck.contraptions.AddRange(catalog.Where(c=>c.section==SaTableSetup.Section.Contraptions).Take(15).Select(c=>c.Entry()));
        }
        if(ante)Check(room.config.useAnte && room.config.bestOf==3,"Ante or BO3 lost");
        if(brawl!=null)deck=brawl.Deck();
        if(savedOrder)deck.mainOrder.AddRange(new[]{"SOM/174","10E/364","SOM/174","10E/364","SOM/174",
            "10E/364","SOM/174","10E/364","10E/364","10E/364"});
        foreach(var p in players)p.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        yield return Wait(()=>players[0].lobby?.players.Count(m=>m.hasDeck)==seats || Errors(),90);
        Check(players[0].lobby?.players.Count(m=>m.hasDeck)==seats && !Errors(),"Deck check "+Problems());
        foreach(var p in players)p.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>players[0].lobby.players.Count(m=>m.ready)==seats || Errors());
        Check(players[0].lobby.players.Count(m=>m.ready)==seats && !Errors(),"Ready "+Problems());
        players[0].Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
        if(ante) {
            yield return Wait(()=>room.playDrawChooserSeat!=0 || Errors());
            Check(room.playDrawChooserSeat>0,"Opening choice not received "+Problems());
            players[room.playDrawChooserSeat-1].Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=1});
        }
        bool Open()=>probes.All(p=>p.synced && p.view?.forge?.players?.Length==seats);
        yield return Wait(()=>Open() || Errors() || observer.ended!=null,90);
        Check(Open() && !Errors(),"Opening "+Problems());
        var session=room.match;
        Check(session?.IsSa==true,"Room did not start on SA");
        if(diyPermission) Check(room.config.allowCustomContent,"Room lost the DIY permission");
        foreach(var peer in probes) {
            var v=peer.view.forge;
            Check(v.planechase==config.planechase && !v.twoHeadedGiant,"Wrong table mode");
            foreach(var owner in v.players) {
                int extra=withVanguard && owner.seat==1 ? 1 : 0;
                if(withSchemes)Check(v.archenemySeat==2 && v.firstPlayerSeat==2 &&
                    owner.schemeDeckCount==(owner.seat==2?20:0),"Archenemy seat, first turn or scheme count");
                Check(owner.life==config.startingLife+extra+(withSchemes && owner.seat==2?20:0) && owner.handCount==7+extra &&
                    (owner.hand?.Length??0)==(peer.welcome.seat==owner.seat?7+extra:0),"Opening visibility/life seat "+owner.seat);
                if(planarAnte)Check(owner.attractionDeckCount==10 && owner.contraptionDeckCount==15,
                    "Missing auxiliary decks on planar ante opening");
                if(ante)Check(v.anteEnabled && owner.anteCards.Single().printingKey=="SOM/174" &&
                    owner.anteCards[0].zone=="Ante" && owner.libraryCount==2,$"Ante public zone {peer.welcome.seat} {owner.seat} {v.anteEnabled} {owner.anteCards?.FirstOrDefault()?.printingKey} {owner.libraryCount}");
                if((savedOrder || brawl!=null) && owner.seat==peer.welcome.seat)
                    Check(room.config.noShuffle && owner.hand.Select(c=>c.printingKey).SequenceEqual(deck.mainOrder.Skip(ante?1:0).Take(7)),
                        "Saved copy order lost in transit");
                if(four || brawl!=null)Check(owner.commanders?.Length==1,"Missing commander");
                if(extra>0)Check(owner.commandCards?.Any(c=>c.markerKind=="vanguard" && c.printingKey=="PVAN/404")==true,"Missing public Vanguard");
            }
        }
        observer.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=session.MatchId,requestId=1,
            action=new GameAction{type=GameActionType.Concede,playerId=1}});
        yield return Wait(()=>observer.rejection!=null);
        Check(observer.rejection!=null && room.match==session,"Spectator action not rejected");
        observer.rejection=null;
        var seen=new HashSet<long>();
        var kept=new HashSet<int>();
        var priority=new HashSet<int>();
        int first=players[0].view.forge.firstPlayerSeat;
        int quits=0;
        bool resumed=false,rolled=false,paidRoll=false,cast=false,attacked=false,confirmedAttack=false;
        bool duel=!four && !variant && brawl==null && !planarAnte;
        while(seen.Count<220 && observer.ended==null) {
            Probe actor=null;
            yield return Wait(()=>observer.ended!=null || Errors() ||
                (actor=players.FirstOrDefault(p=>p.view.forge.request!=null && !seen.Contains(p.view.forge.request.requestId)))!=null,18);
            Check(!Errors(),"Transport "+Problems());
            if(observer.ended!=null)break;
            Check(actor!=null,"Decision timeout "+seen.Count+" "+Problems());
            var v=actor.view.forge;
            var r=v.request;
            seen.Add(r.requestId);
            int seat=actor.welcome.seat;
            Check(r.seat==seat && v.awaitingInput,"Wrong actor");
            if(r.kind=="InputMulligan")kept.Add(seat);
            if(r.kind=="InputPassPriority")priority.Add(seat);
            if(!resumed && kept.Count==seats && r.kind=="InputPassPriority" && actor.sequence>0) {
                var old=actor;
                var prior=old.view;
                Check(!string.IsNullOrEmpty(old.welcome.reconnectToken),"No reconnect token");
                old.net.Shutdown();
                yield return Wait(()=>!old.net.ShutdownInProgress && !room.members[seat].connected);
                Check(!room.members[seat].connected && room.match==session,"Disconnected seat not retained");
                actor=Connect("SA "+seat,"join",config,old.welcome.reconnectToken);
                players[seat-1]=actor;
                yield return Wait(()=>actor.synced || Errors());
                Check(actor.synced && actor.welcome?.resumingMatch==true && actor.welcome.seat==seat &&
                    actor.welcome.lastRequestId==old.sequence && actor.view.matchId==prior.matchId &&
                    actor.view.appliedSequence==prior.appliedSequence && actor.view.viewHash==prior.viewHash &&
                    actor.view.forge.request?.requestId==r.requestId && room.match==session && !Errors(),"Reconnect "+Problems());
                actor.sequence=actor.welcome.lastRequestId;
                v=actor.view.forge;
                r=v.request;
                resumed=true;
                File.WriteAllText(Output,"RUNNING: SA resumed on seat "+seat+" at "+seen.Count);
            }
            int Find(string key)=>Array.FindIndex(r.options,o=>!o.disabled && o.id==key);
            int option=Find(r.kind=="InputMulligan"?"keep":"ok");
            if(option<0)option=NextChoice(r);
            bool quit=false;
            if(four && rolled && v.planarDieCost==1)paidRoll=true;
            if(four && !rolled && v.phase=="MAIN1" && v.turnSeat==seat && r.kind=="InputPassPriority" &&
                v.stackCount==0 && v.planarDieId>0 && Find("card:"+v.planarDieId)>=0) {
                string plane=v.planarCards?.FirstOrDefault()?.printingKey;
                bool Shared()=>players.Append(observer).All(p=>p.view.forge.planarShared &&
                    p.view.forge.planarCards?.FirstOrDefault()?.printingKey==plane);
                yield return Wait(Shared);
                Check(!string.IsNullOrEmpty(plane) && Shared() && v.planarDieCost==0,"Public plane / free roll");
                option=Find("card:"+v.planarDieId);
                rolled=true;
            }
            else if(brawl!=null && !brawl.complete) {
                var pick=brawl.Choose(v,first);
                if(pick!=null) {
                    option=Find(pick);
                    Check(option>=0,"Brawl choice "+pick+" unavailable in "+r.kind);
                }
            }
            else if(!duel && resumed && (!planarAnte || seat==2) && (!four || paidRoll && priority.Count==seats) && r.kind=="InputPassPriority") {
                quit=true;
                quits++;
            }
            else if(duel && r.kind=="InputPassPriority" && v.phase=="MAIN1" && v.turnSeat==seat && v.stackCount==0) {
                var hand=v.players.Single(m=>m.seat==seat).hand;
                var land=hand.FirstOrDefault(c=>c.land && Find("card:"+c.id)>=0);
                if(land!=null)option=Find("card:"+land.id);
                else if(!cast && first==seat) {
                    var creature=hand.First(c=>c.printingKey=="SOM/174" && Find("card:"+c.id)>=0);
                    option=Find("card:"+creature.id);
                    cast=true;
                }
            }
            else if(duel && r.kind=="InputAttack" && seat==first && Find("attack-all")>=0) {
                if(Find("reset-attacks")<0) {
                    Check(cast && v.players.Single(m=>m.seat==seat).battlefield.Any(c=>c.printingKey=="SOM/174"),"Attacker did not resolve");
                    option=Find("attack-all");
                    attacked=true;
                } else {
                    Check(attacked && Find("ok")>=0,"Attack not confirmable");
                    option=Find("ok");
                    confirmedAttack=true;
                }
            }
            Check(quit || option>=0,"No answer "+r.kind);
            actor.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=session.MatchId,requestId=++actor.sequence,
                action=new GameAction{type=quit?GameActionType.Concede:GameActionType.ConfirmChoice,
                    playerId=seat,sourceObjectId=r.requestId,optionId=option,optionIds=AbilityOrder(r,option)}});
        }
        bool Complete()=>players.Append(observer).All(p=>p.ended!=null) && players.All(p=>p.replay);
        yield return Wait(()=>Complete() || Errors(),25);
        Check(Complete() && resumed && !Errors() && !observer.replay && kept.Count==seats &&
            room.match==null && players.Append(observer).All(p=>!p.ended.aborted && p.ended.matchId==session.MatchId &&
            p.ended.winnerSeat==observer.ended.winnerSeat && p.ended.winnerSeat>0 && p.ended.series.finished!=ante),
            "Result, replay or privacy "+Problems());
        if(brawl!=null)Check(brawl.complete,"Brawl return was not exercised");
        if(duel)Check(cast && confirmedAttack && quits==0 && first==observer.ended.winnerSeat &&
            observer.ended.finalView.forge.players.Single(m=>m.seat!=first).life<=0,"Combat did not cause lethal damage");
        else Check(quits==seats-1 && (!four || paidRoll && priority.Count==4),"Incomplete plane or concession coverage");
        if(ante) {
            var rematch=CheckAnteRematch(room,players,observer,deck);
            while(rematch.MoveNext())yield return rematch.Current;
        }
        File.WriteAllText(Output,$"PASS SA UDP players={seats} spectator=1 reconnect=1 decisions={seen.Count} priority={priority.Count} " +
            $"ante={ante} planechase={config.planechase} brawl={brawlClear} roll={rolled} vanguard={withVanguard} schemes={withSchemes} attack={confirmedAttack} concessions={quits} winner={observer.ended.winnerSeat}");
    }
    IEnumerator ValidateFour()
    {
        service=OnlineMatchService.EnsureInstance();
        service.validationHistoryDirectory=Path.GetFullPath(".tools/room-browser");
        Check(!service.IsOnline && service.StartDedicatedServer(18790),"Could not start isolated loopback room");
        typeof(OnlineMatchService).GetField("serverReplayDirectory",BindingFlags.Instance|BindingFlags.NonPublic)
            .SetValue(service,Path.GetFullPath(".tools/room-browser"));
        int count=commanderSeats;
        bool resumed=false;
        for(int i=0;i<=count;i++){
            var p=Connect("QA "+(i+1),i==0?"create":i==count?"spectate":"join");
            yield return Wait(()=>p.welcome!=null||p.error!=null);
            Check(p.welcome?.seat==i+1 && p.welcome.playerCapacity==count,"Seat "+(i+1)+": "+p.error);
        }
        File.WriteAllText(Output,$"RUNNING: {count} player seats and spectator connected");
        var players=probes.Take(count).ToArray();
        var spectator=probes[count];
        var host=players[0];
        if (count == 3) {
            yield return Wait(() => probes.All(p => !string.IsNullOrEmpty(p.lobby?.chatChannel)));
            string channel = host.lobby.chatChannel;
            void Say(string text) => host.Send(OnlineProtocol.SendChat, new OnlineChatMessage {
                channel=channel, body=text, sender="Fake", spectator=true, seat=99 });
            Say("   ");
            Say(new string('a', OnlineChatMessage.MaxLength + 1));
            Say("bad\nline");
            Say("  准备好了  ");
            Say("spam");
            yield return Wait(() => probes.All(p => p.chat.Count > 0));
            Check(probes.All(p => p.chat.Count == 1 && p.chat[0].body == "准备好了" &&
                p.chat[0].seat == 1 && !p.chat[0].spectator && p.chat[0].sender == "QA 1"), "lobby chat");
        }
        var deck=new DeckDefinition{name="Commander validation",format="commander",
            cards=new List<DeckEntry>{new DeckEntry{setCode="10E",collectorNumber="364",count=99}},
            commanders=new List<DeckEntry>{new DeckEntry{setCode="CHK",collectorNumber="19",count=1}}};
        bool ixalan=commanderEvent==OnlineRoomConfig.Ixalan, traveled=false;
        if(ixalan)deck.commanders[0]=new DeckEntry{setCode="BNG",collectorNumber="5",count=1};
        if(teamPlanes){deck.format=unrestrictedTable?"none":"modern";deck.cards[0].count=60;deck.commanders.Clear();}
        if(teamPlanes){
            var source=CardDatabaseRepository.LoadAll().First(c=>c.cardName=="Grizzly Bears");
            if(unrestrictedTable){
                deck.cards[0].count=23;
                players[0].Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
                yield return Wait(()=>host.error!=null);
                Check(host.error?.Contains("invalid-deck")==true,"Dedicated server allowed a 23-card deck with client-requested bypass");
                host.error=null;
                var erayo=CardDatabaseRepository.LoadAll().First(c=>c.cardName=="Erayo, Soratami Ascendant");
                deck.cards[0].count=59;
                deck.cards.Add(new DeckEntry{setCode=erayo.setCode,collectorNumber=erayo.CollectorNumber,count=1});
                deck.sideboard.Add(new DeckEntry{setCode=source.setCode,collectorNumber=source.CollectorNumber,count=1});
            }
            else {
                var shared=new DeckDefinition{name="Team construction",format="modern",cards=new List<DeckEntry>{
                    new DeckEntry{setCode="10E",collectorNumber="364",count=59},
                    new DeckEntry{setCode=source.setCode,collectorNumber=source.CollectorNumber,count=1}}};
                players[0].Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=shared});
                yield return Wait(()=>host.lobby.players.Any(p=>p.seat==1&&p.hasDeck)||host.error!=null,90);
                Check(host.lobby.players.Any(p=>p.seat==1&&p.hasDeck),"legal team submission failed");
                players[1].Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=shared});
                yield return Wait(()=>players[1].error!=null);
                Check(players[1].error?.Contains("invalid-deck")==true,"team copy limit missed");
                players[1].error=null;
            }
        }
        foreach(var p in players)p.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        yield return Wait(()=>host.lobby.players.Count(p=>p.hasDeck)==count||players.Any(p=>p.error!=null),90);
        Check(host.lobby.players.Count(p=>p.hasDeck)==count,"Deck submission: "+string.Join(", ",players.Select(p=>p.error)));
        foreach(var p in players)p.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>host.lobby.players.Count(p=>p.ready)==count);
        Check(host.lobby.players.Count(p=>p.ready)==count,"All players should be ready");
        host.Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
        File.WriteAllText(Output,"RUNNING: decks accepted, all ready, starting game");
        bool Open()=>probes.All(p=>p.synced && p.view?.forge?.players?.Length==count);
        yield return Wait(()=>Open() || host.ended!=null || probes.Any(p=>p.error!=null),90);
        Check(Open(),"Missing opening sync: "+host.error+" "+host.ended?.reason);
        if (count == 3) {
            spectator.Send(OnlineProtocol.SendChat, new OnlineChatMessage {
                channel=spectator.lobby.chatChannel, body="观战中", sender="QA 1", seat=1 });
            yield return Wait(() => probes.All(p => p.chat.Count >= 2));
            Check(probes.All(p => p.chat.Count == 2 && p.chat[1].spectator && p.chat[1].sender=="QA 4" &&
                p.chat[1].body=="观战中" && p.chat[1].seat==4), "spectator chat or duplicate delivery");
        }
        bool quests=commanderEvent==OnlineRoomConfig.Heroes, stone=commanderEvent==OnlineRoomConfig.Arkenstone;
        bool rings=commanderEvent==OnlineRoomConfig.MiddleEarth;
        bool frontier=commanderEvent==OnlineRoomConfig.Frontier;
        bool clans=commanderEvent==OnlineRoomConfig.Dragonstorm;
        bool pizza=commanderEvent==OnlineRoomConfig.Pizza, equipped=false, declined=false;
        int usedClan=0;
        int placed=0, robber=0;
        bool expectSa=string.IsNullOrEmpty(commanderEvent) || stone || quests || commanderEvent==OnlineRoomConfig.Nauctis || rings || frontier || clans || pizza || ixalan || commanderEvent==OnlineRoomConfig.Loki;
        Check(service.ValidationSaEngine(host.view.matchId)==expectSa,"Unexpected four-player engine");
        if(teamPlanes){
            var run=ValidateTeamPlanes(players,spectator);
            while(run.MoveNext())yield return run.Current;
            yield break;
        }
        bool loki=commanderEvent==OnlineRoomConfig.Loki;
        int lokiSeat=host.view.forge.lokiSeat;
        bool checkedTeamInput=false;
        if(commanderEvent!=null) Check(probes.All(p=>p.view.forge.commanderEvent==commanderEvent && p.view.forge.lokiSeat==lokiSeat),"Activity or role missing from participant or observer view");
        foreach(var p in players){
            var v=p.view.forge;
            Check(v.seat==p.welcome.seat && v.players.All(a=>a.life==(loki?60:40) && a.commanders.Length==1),"Wrong opening seat, life or commander");
            foreach(var owner in v.players){
                bool visible=owner.seat==v.seat || loki && owner.seat!=lokiSeat && v.seat!=lokiSeat;
                Check(owner.hand.Length==(visible&&!rings&&!clans?7:0),"Opening hand visibility for seat "+v.seat+" looking at "+owner.seat);
            }
        }
        Check(spectator.view.forge.players.All(p=>p.hand.Length==0)&&spectator.view.forge.request==null,"Spectator saw hidden information");
        var keeps=new HashSet<int>();var conceded=new HashSet<int>();var handled=new HashSet<long>();
        var factions=new HashSet<int>();
        bool testedActivity=false, choseRing=false;
        int firstSeat=0, attackTurn=0, attackSeat=0;
        for(int step=0;step<(combat || stone || quests || pizza || ixalan ? 900:100) && host.ended==null;step++){
            if(combat && step>60)Check(keeps.Count==count,"Missed opening hand confirmation");
            Probe actor=null;
            yield return Wait(()=>host.ended!=null || (actor=players.FirstOrDefault(p=>p.view.forge.request!=null&&!handled.Contains(p.view.forge.request.requestId)))!=null
                || players.Any(p=>p.error!=null||p.rejection!=null),15);
            if(host.ended!=null)break;
            Check(actor!=null,"No new choice: "+string.Join(", ",players.Select(p=>p.error??p.rejection)));
            var r=actor.view.forge.request;
            handled.Add(r.requestId);
            int s=actor.welcome.seat;
            if(count!=4 && !resumed && s==count && r.kind=="InputPassPriority"){
                var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
                var room=registry.Rooms.Single();
                var old=actor;
                var prior=old.view;
                old.net.Shutdown();
                yield return Wait(()=>!old.net.ShutdownInProgress && !room.members[s].connected);
                Check(!room.members[s].connected,"Last seat was not disconnected");
                probes.Remove(old);
                Destroy(old.net.gameObject);
                actor=Connect("QA "+s,"join",token:old.welcome.reconnectToken);
                players[s-1]=actor;
                yield return Wait(()=>actor.synced || actor.error!=null);
                Check(actor.synced && actor.welcome?.resumingMatch==true && actor.welcome.seat==s &&
                    actor.welcome.lastRequestId==old.sequence && actor.view.matchId==prior.matchId &&
                    actor.view.appliedSequence==prior.appliedSequence && actor.view.viewHash==prior.viewHash &&
                    actor.view.forge.request?.requestId==r.requestId,"Last seat failed to resume: "+actor.error);
                actor.sequence=actor.welcome.lastRequestId;
                r=actor.view.forge.request;
                resumed=true;
            }
            if(combat && !checkedDamage && declaredBlocker!=0 && actor.view.forge.phase=="MAIN2") {
                var board=actor.view.forge.players.SelectMany(p=>p.battlefield).ToArray();
                Check(board.All(c=>c.id!=declaredAttacker && c.id!=declaredBlocker),"Both 2/2 combatants must leave the battlefield");
                Check(actor.view.forge.players.All(p=>p.life==40),"Blocked combat should preserve player life");
                checkedDamage=true;
            }
            if((quests || stone) && firstSeat==0 && keeps.Count==4 && r.kind=="InputPassPriority") {
                firstSeat=actor.view.forge.turnSeat;
                bool HasGuide(Probe p)=>p.view.forge.players.All(a=>a.effectMarkers?.Any(m=>m.effectMarker && (quests ?
                    m.name=="英雄任务" && m.markerStatus.StartsWith("任务 0/5") && m.currentRules.Contains("掷一颗六面骰") :
                    m.name=="山中之心" && m.currentRules.Contains("阿肯宝石")))==true && a.emblems?.Length==0);
                yield return Wait(()=>probes.All(HasGuide),10);
                Check(probes.All(HasGuide),"Missing public guide or premature Arkenstone");
            }
            if(commanderEvent==OnlineRoomConfig.Nauctis && keeps.Count==4 && conceded.Count==0 && r.kind=="InputPassPriority") {
                bool HasRegions(Probe p)=>p.view.forge.players.All(a=>a.effectMarkers?.Any(m=>m.name=="广袤海域")==true);
                yield return Wait(()=>probes.All(HasRegions),10);
                Check(probes.All(HasRegions),"Each participant and the spectator must see all four starting regions");
            }
            if((quests || stone) && !testedActivity && r.kind=="InputPassPriority" && actor.view.forge.stackCount==0) {
                var v=actor.view.forge;
                if(quests && v.turn>=5 && v.players.Single(p=>p.seat==firstSeat).battlefield.Any(c=>c.creature && c.token)) {
                    bool HasHero(Probe p)=>p.view.forge.players.Single(a=>a.seat==firstSeat).battlefield.Count(c=>c.token && c.creature)==1;
                    yield return Wait(()=>probes.All(HasHero),10);
                    Check(probes.All(HasHero),"Recruitment must produce one hero on every client");
                    testedActivity=true;
                }
                if(stone && v.phase=="MAIN2" && v.turn==attackTurn && attackSeat!=0) {
                    bool Holder(Probe p)=>p.view.forge.players.All(a=>
                        (a.emblems?.Any(m=>m.name=="阿肯宝石")==true)==(a.seat==attackSeat) &&
                        a.battlefield.Any(c=>c.creature && c.power==(a.seat==attackSeat?3:2)));
                    yield return Wait(()=>probes.All(Holder),10);
                    Check(probes.All(Holder),"Stone or resulting power differs across seats");
                    if(attackSeat!=firstSeat)testedActivity=true;
                }
            }
            if(ixalan && traveled && !testedActivity && r.kind=="InputPassPriority" && actor.view.forge.stackCount==0){
                bool Aligned(Probe p)=>p.view.forge.players.All(a=>a.effectMarkers.Any(m=>m.name=="寻找内阳奇密理" &&
                    (a.seat==firstSeat ? m.markerStatus.StartsWith("川流使") : m.markerStatus=="欧拉兹卡")) &&
                    (a.seat!=firstSeat || a.battlefield.Count(c=>c.token && c.creature)==2));
                yield return Wait(()=>probes.All(Aligned),10);
                Check(probes.All(Aligned),"Ixalan location or Merfolk reward not synchronized");
                testedActivity=true;
            }
            if(pizza && declined && !testedActivity && r.kind=="InputPassPriority" && actor.view.forge.stackCount==0){
                bool Delivered(Probe p)=>p.view.forge.players.All(a=>a.battlefield.Count(c=>c.name=="神秘披萨")==1 &&
                    a.effectMarkers.Any(m=>m.name=="披萨派送" && m.markerStatus=="披萨牌库 6 张"));
                yield return Wait(()=>probes.All(Delivered),10);
                Check(probes.All(Delivered),"Declining a delivery must keep the four pizzas and hide the flavors");
                testedActivity=true;
            }
            if(clans && usedClan!=0 && !testedActivity && r.kind=="InputPassPriority" && actor.view.forge.stackCount==0){
                bool Aligned(Probe p)=>p.view.forge.players.All(a=>a.effectMarkers.Any(m=>m.name.StartsWith("龙暴 · ") && m.markerStatus=="阵营指示物 0 · 龙暴 0/15"))
                    && p.view.forge.players.Single(a=>a.seat==usedClan).battlefield.Any(c=>c.creature);
                yield return Wait(()=>probes.All(Aligned),10);
                Check(probes.All(Aligned) && factions.Count==4,"Clan totals differ after mana ability");
                testedActivity=true;
            }
            if(frontier && robber!=0 && !testedActivity && r.kind=="InputPassPriority" && actor.view.forge.stackCount==0){
                bool Hired(Probe p)=>p.view.forge.players.All(a=>a.effectMarkers.Any(m=>m.name=="光雷驿悬赏" &&
                    m.markerStatus.Contains("驻军营地 0") && m.markerStatus.Contains(a.seat==robber ? "逃犯 · 赏金 2":"守法市民"))) &&
                    p.view.forge.players.Single(a=>a.seat==robber).battlefield.Count(c=>c.token && c.creature)==2;
                yield return Wait(()=>probes.All(Hired),10);
                Check(probes.All(Hired),"Frontier bounty or Mercenary count differs across five clients");
                testedActivity=true;
            }
            if(rings && choseRing && !testedActivity && r.kind=="InputPassPriority"){
                bool Synced(Probe p)=>p.view.forge.players.All(a=>a.effectMarkers.Any(m=>m.name.StartsWith("力量之戒 · ") && m.markerStatus.Contains("人类 1/9"))) &&
                    p.view.forge.players.Single(a=>a.seat==firstSeat).battlefield.Any(c=>c.token && c.creature);
                yield return Wait(()=>probes.All(Synced),10);
                Check(probes.All(Synced) && factions.Count==4,"Missing factions, shared tracks or Human Knight");
                testedActivity=true;
            }
            bool quit=(!(quests || stone || rings || frontier || clans || pizza || ixalan) || testedActivity) && (!combat || checkedDamage) && keeps.Count==count && r.kind=="InputPassPriority" &&
                (loki ? checkedTeamInput && s==lokiSeat && actor.view.forge.players[s-1].battlefield.Any(c=>c.name.StartsWith("Illusion")) : s!=count) && conceded.Add(s);
            if(loki&&quit){
                bool HasTricks(Probe p){
                    var tricks=p.view.forge.players[lokiSeat-1].effectMarkers?.FirstOrDefault(m=>m.lokiTricks!=null)?.lokiTricks;
                    return tricks?.Length==10&&tricks.All(t=>!string.IsNullOrEmpty(t.rules))
                        &&tricks.Count(t=>t.marked)==1&&tricks.Any(t=>t.name=="壮丽幻象"&&t.marked);
                }
                yield return Wait(()=>probes.All(HasTricks),10);
                Check(probes.All(HasTricks),"Loki's public trick board differs between participants and the spectator");
            }
            int option=Array.FindIndex(r.options,o=>!o.disabled&&o.id=="keep");
            if(r.kind is "InputMulligan" or "InputConfirmMulligan")keeps.Add(s);
            if(option<0)option=Array.FindIndex(r.options,o=>!o.disabled&&o.id=="ok");
            if(option<0)option=NextChoice(r);
            if(ixalan && !testedActivity && keeps.Count==4){
                var v=actor.view.forge;
                if(firstSeat==0)firstSeat=v.turnSeat;
                if(firstSeat==s){
                    if(r.kind=="InputPassPriority" || r.kind.Contains("PayMana"))option=PickFourCombat(actor,option);
                    else if(r.sourceCard?.name=="寻找内阳奇密理" && r.options.Any(o=>o.id=="choice:0")){
                        Check(v.turn==9 && r.options.Length==4,"Early or invalid route");
                        option=Array.FindIndex(r.options,o=>o.label.StartsWith("川流使"));
                        Check(option>=0,"Missing river location");
                        traveled=true;
                    }
                }
                if(step%48==0)File.WriteAllText(Output,$"RUNNING route {v.turn} {s} {r.kind} {r.options[option].id}");
            }
            if(pizza && !testedActivity && keeps.Count==4){
                var v=actor.view.forge;
                if(firstSeat==0)firstSeat=v.turnSeat;
                var own=v.players.Single(p=>p.seat==s);
                int Find(string id)=>Array.FindIndex(r.options,o=>!o.disabled&&o.id==id);
                if(s==firstSeat){
                    if(Find("pizza:equip")>=0){
                        equipped=true;
                        option=Find("pizza:equip");
                    }else if(r.kind=="InputSelectTargets"){
                        Check(r.sourceCard?.name=="神秘披萨" && r.minCount==1 && r.maxCount==1,"Pizza equip interaction");
                        option=r.selectedCount==0?Find("card:"+own.battlefield.Single(c=>c.creature).id):Find("ok");
                    }else if(r.kind=="InputPassPriority" || r.kind.Contains("PayMana")){
                        var meal=own.battlefield.FirstOrDefault(c=>c.name=="神秘披萨");
                        option=v.turn>=5 && !equipped && meal!=null && v.phase=="MAIN1" && Find("card:"+meal.id)>=0
                            ? Find("card:"+meal.id) : PickFourCombat(actor,option);
                    }else if(r.kind=="InputAttack" && attackTurn!=v.turn){
                        attackTurn=v.turn;
                        option=Array.FindIndex(r.options,o=>!o.disabled && o.id.StartsWith("attack:") && o.defenderKind=="player");
                    }else if(attackTurn!=0 && Find("no")>=0){
                        Check(equipped && r.sourceCard?.name=="神秘披萨","Missing private pizza delivery prompt");
                        declined=true;
                        option=Find("no");
                    }
                }
                Check(option>=0,"Missing pizza option in "+r.kind);
                if(step%40==0)File.WriteAllText(Output,$"RUNNING pizza {v.turn} {s} {r.kind} {r.options[option].id}");
            }
            if(clans && !testedActivity){
                var v=actor.view.forge;
                if(r.kind=="InputMulligan" || r.kind=="InputConfirmMulligan"){
                    Check(v.players.All(a=>a.hand.Length==(a.seat==s?7:0)),"Clan hand privacy");
                }else if(r.options.Any(o=>o.id=="choice:4")){
                    Check(r.sourceCard?.name=="鞑契龙暴" && keeps.Count==0 && factions.Add(s),"Clan choice order");
                    option=Array.FindIndex(r.options,o=>o.id=="choice:"+(s-1));
                }else if(r.options.Any(o=>o.id=="clan:0")){
                    usedClan=s;
                    Check(!r.options.Any(o=>o.id=="clan:3"),"Spending more points than available");
                    option=Array.FindIndex(r.options,o=>o.id=="clan:0");
                }else if(r.kind=="InputPassPriority" && v.phase=="MAIN1" && v.turnSeat==s && v.stackCount==0 && v.players.Single(a=>a.seat==s).battlefield.Any(c=>c.creature)){
                    var marker=v.playableCommand.Single(c=>c.name.StartsWith("龙暴 · "));
                    option=Array.FindIndex(r.options,o=>o.id=="card:"+marker.id);
                    Check(option>=0 && marker.markerStatus=="阵营指示物 1 · 龙暴 1/15","Missing commander cast point");
                }else if(r.kind=="InputPassPriority" || r.kind.Contains("PayMana"))option=PickFourCombat(actor,option);
            }
            if(frontier && !testedActivity){
                var v=actor.view.forge;
                if(r.options.Any(o=>o.id=="location:2")){
                    Check(placed<2 && r.sourceCard?.name=="光雷驿悬赏","Unexpected place prompt");
                    option=Array.FindIndex(r.options,o=>o.id=="location:2");
                    placed++;
                }else if(r.options.Any(o=>o.id=="rob:2")){
                    Check(placed==2 && robber==0 && r.sourceCard?.name=="光雷驿悬赏","Wrong robbery");
                    robber=s;
                    option=Array.FindIndex(r.options,o=>o.id=="rob:2");
                }else if(placed==2 && robber==0 && v.phase=="MAIN1" && v.turnSeat==s && v.stackCount==0 && r.kind=="InputPassPriority"){
                    var marker=v.playableCommand.Single(c=>c.name=="光雷驿悬赏");
                    option=Array.FindIndex(r.options,o=>o.id=="card:"+marker.id);
                    Check(option>=0 && marker.markerStatus.Contains("驻军营地 2"),"Frontier command unavailable");
                }
            }
            if(rings && !testedActivity){
                if(r.kind=="InputMulligan" || r.kind=="InputConfirmMulligan"){
                    Check(actor.view.forge.players.All(a=>a.hand.Length==(a.seat==s?7:0)),"Faction opening privacy");
                } else if(r.options.Any(o=>o.id=="choice:3") && r.sourceCard?.name.StartsWith("力量之戒")==true){
                    if(keeps.Count==0){
                        Check(factions.Add(s),"Repeated faction prompt");
                        option=Array.FindIndex(r.options,o=>o.id=="choice:"+(s-1));
                    } else {
                        Check(keeps.Count==4 && !choseRing && factions.Count==4,"Unexpected ring choice");
                        choseRing=true;firstSeat=s;
                        option=Array.FindIndex(r.options,o=>o.id=="choice:2");
                    }
                }
            }
            if(loki && r.kind=="ChooseOptions" && r.sourceCard?.name=="洛基的诡计")
                option=r.selectedCount==0?Array.FindIndex(r.options,o=>o.label.Contains("壮丽幻象")):Array.FindIndex(r.options,o=>!o.disabled&&o.id=="confirm-cards");
            if((quests || stone) && !testedActivity && keeps.Count==4) {
                var v=actor.view.forge;
                var own=v.players.Single(p=>p.seat==s);
                int Find(string id)=>Array.FindIndex(r.options,o=>!o.disabled && o.id==id);
                if(r.kind=="InputPassPriority" && v.turnSeat==s && v.phase=="MAIN1" && v.stackCount==0) {
                    var land=own.hand.FirstOrDefault(c=>c.land && Find("card:"+c.id)>=0);
                    if(land!=null)option=Find("card:"+land.id);
                    else if(quests && s==firstSeat && v.turn>=5) {
                        option=Find("card:"+own.effectMarkers.Single(c=>c.name=="英雄任务").id);
                        Check(option>=0 && v.playableCommand?.Any(c=>c.name=="英雄任务" && !string.IsNullOrEmpty(c.originalRules))==true,
                            "Hero activity cannot be activated with two untapped lands");
                    } else if(stone) option=PickFourCombat(actor,option);
                } else if(r.kind.Contains("PayMana")) option=PickFourCombat(actor,option);
                else if(stone && r.kind=="InputAttack" && v.turn>=5 && attackTurn!=v.turn) {
                    var target=v.players.First(p=>attackSeat==0 ? p.seat!=s : p.seat==firstSeat);
                    var offer=r.options.First(o=>!o.disabled && o.id.StartsWith("attack:") && o.defenderKind=="player" && o.defenderId==target.targetId);
                    attackTurn=v.turn;
                    attackSeat=s;
                    option=Find(offer.id);
                }
                if(step%45==0) File.WriteAllText(Output,$"RUNNING {commanderEvent} turn={v.turn} seat={s} {r.kind} steps={step}");
            }
            bool SawBlock(Probe p)=>p.view.forge.players.SelectMany(a=>a.battlefield)
                .Any(c=>c.id==declaredBlocker && c.blockedAttackerIds?.Contains(declaredAttacker)==true);
            bool confirmingBlock=false;
            if(combat && !checkedDamage && keeps.Count==count) {
                option=PickFourCombat(actor,option);
                confirmingBlock=r.kind=="InputBlock" && declaredBlocker!=0 && r.options[option].id=="ok";
                if(confirmingBlock) {
                    long seq=actor.view.appliedSequence;
                    yield return Wait(()=>probes.All(p=>p.view.appliedSequence==seq),10);
                    Check(probes.All(p=>p.view.appliedSequence==seq && SawBlock(p)==(p==actor)),
                        "Tentative block must be visible only to the defending player");
                }
            }
            if(combat && (step%25==0 || r.kind is "InputAttack" or "InputBlock"))
                File.WriteAllText(Output,$"RUNNING turn={actor.view.forge.turn} seat={s} {r.kind} {r.options[option].id} A={declaredAttacker} B={declaredBlocker} steps={step}");
            Probe competing=null;
            if(loki && !checkedTeamInput && s!=lokiSeat && r.kind=="InputPassPriority"){
                competing=players.First(p=>p!=actor && p.welcome.seat!=lokiSeat);
                Check(competing.view.forge.request==null,"Both heroes received the same decision");
                competing.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=actor.view.matchId,requestId=++competing.sequence,
                    action=new GameAction{type=GameActionType.ConfirmChoice,playerId=competing.welcome.seat,sourceObjectId=r.requestId,optionId=option,optionIds=AbilityOrder(r,option)}});
            }
            actor.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=actor.view.matchId,requestId=++actor.sequence,
                action=new GameAction{type=quit?GameActionType.Concede:GameActionType.ConfirmChoice,playerId=s,sourceObjectId=r.requestId,optionId=option,optionIds=AbilityOrder(r,option)}});
            if(confirmingBlock) {
                yield return Wait(()=>probes.All(SawBlock),10);
                Check(probes.All(SawBlock),"Confirmed block missing on seat(s) "+
                    string.Join(",",probes.Where(p=>!SawBlock(p)).Select(p=>p.welcome.seat)));
            }
            if(competing!=null){
                yield return Wait(()=>competing.rejection!=null && players.Any(p=>p.view.forge.request!=null && p.view.forge.request.requestId!=r.requestId));
                Check(competing.rejection!=null && actor.rejection==null && players.Any(p=>p.view.forge.request!=null && p.view.forge.request.requestId!=r.requestId),
                    "Same-frame team inputs did not reject the out-of-turn hero and advance the authorized decision");
                competing.rejection=null;
                checkedTeamInput=true;
            }
        }
        yield return Wait(()=>probes.All(p=>p.ended!=null)&&players.All(p=>p.replay),20);
        int winner=host.ended?.winnerSeat??0;
        Check(keeps.Count==count && (loki?winner>0 && winner!=lokiSeat:winner==count) && probes.All(p=>p.ended?.winnerSeat==winner&&!p.ended.aborted),"Unexpected result: keeps="+string.Join(",",keeps)+", conceded="+string.Join(",",conceded)+", end="+host.ended?.reason+", winner="+winner);
        Check(players.All(p=>p.replay)&&!spectator.replay,"Wrong replay recipients");
        Check(probes.All(p=>p.ended.finalView.forge.players.All(seat=>seat.eliminated==(loki?seat.seat==lokiSeat:seat.seat!=count))),
            "Players and observer disagree about the eliminated seats");
        if(commanderEvent!=null){
            Check(!(quests || stone || rings || frontier || clans || pizza || ixalan) || testedActivity,"Event did not resolve");
            Check(probes.All(p=>p.ended.finalView.forge.commanderEvent==commanderEvent && p.ended.finalView.forge.lokiSeat==lokiSeat),"Final activity missing");
            File.WriteAllText(Output,$"PASS {commanderEvent}: four UDP players and one observer, opening hands, life, roles, results and replay recipients. Loki seat={lokiSeat}, winning seat={winner}, requests={handled.Count}."+ (checkedTeamInput?" Verified only one hero can answer the current request.":""));
            yield break;
        }
        Check(!combat || checkedDamage,"Combat did not resolve");
        if(count!=4){
            Check(resumed && defendingSeat==count && probes.All(p=>p.badFrame==null),"Reconnect, combat or view privacy failed: "+string.Join(",",probes.Select(p=>p.badFrame)));
            File.WriteAllText(Output,$"PASS: {count} UDP players + observer, {(count==3?"lobby and spectator chat, ":"")}{count} decks, ready, private hands/40 life, seat {count} reconnected at priority, blocked {declaredAttacker} with {declaredBlocker}, both died, won by concession. Hashes, observer privacy and replay recipients OK. Requests={handled.Count}");
            yield break;
        }
        File.WriteAllText(Output,(combat?$"PASS: attack {declaredAttacker} against seat {defendingSeat}, block {declaredBlocker} visible on all five clients, both creatures died, four players still at 40. ":"")+"PASS: four UDP players + observer, 4 accepted decks, 4 ready, 4 private 7-card hands, 40 life, all four keep, remaining seat 4 wins, replay sent only to players. Requests: "+handled.Count);
    }
    // Selection is a toggle. Repeating the first card deselects it, which
    // can leave the driver alternating forever on planes such as The Maelstrom.
    static List<int> AbilityOrder(DuelRequest request,int option) =>
        option>=0 && request.options[option].id=="submit-order"
            ? request.options.Where(o=>o.ability!=null && o.id.StartsWith("order:")).Select(o=>o.ability.id).ToList()
            : new List<int>();

    static int NextChoice(DuelRequest request)
    {
        int confirm=Array.FindIndex(request.options,o=>!o.disabled && (o.id=="confirm-cards" || o.id=="submit-order"));
        if(confirm>=0)return confirm;
        int next=Array.FindIndex(request.options,o=>!o.disabled && !o.selected);
        return next>=0 ? next : Array.FindIndex(request.options,o=>!o.disabled);
    }
    IEnumerator ValidateTeamPlanes(Probe[] players,Probe observer)
    {
        var host=players[0];
        var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
        bool Ready()=>registry.Rooms.Single().members.Values.Where(m=>!m.IsSpectator).All(m=>m.sceneReady);
        yield return Wait(Ready);
        Check(Ready(),"server did not acknowledge the four opening snapshots");
        foreach(var p in probes){
            var v=p.view.forge;
            Check(v.twoHeadedGiant && v.planechase && v.players.All(a=>a.life==30),"opening variant/life");
            foreach(var player in v.players){
                bool teammate=p!=observer && OnlineRoomConfig.GiantTeam(player.seat)==OnlineRoomConfig.GiantTeam(p.welcome.seat);
                Check(player.hand.Length==(teammate?7:0),"opening hand visibility for seat "+p.welcome.seat+" looking at "+player.seat);
            }
        }
        var rolled=new HashSet<int>();
        var passed=new HashSet<int>();
        var seen=new HashSet<long>();
        int quitter=0;
        string previous = "opening";
        bool Rejected() => players.Any(p=>p.rejection!=null || p.error!=null);
        while(seen.Count<180 && host.ended==null){
            Probe actor=null;
            yield return Wait(()=>host.ended!=null || Rejected() || (actor=players.FirstOrDefault(p=>p.view.forge.request!=null&&!seen.Contains(p.view.forge.request.requestId)))!=null);
            if(host.ended!=null)break;
            Check(actor!=null && !Rejected(),"waiting for decision after "+previous+": "+string.Join(", ",players.Select(p=>p.rejection??p.error)));
            if (!actor.CanSubmit()) yield return Wait(actor.CanSubmit, 12);
            Check(actor.CanSubmit(),"test driver send budget exhausted after "+previous);
            var v=actor.view.forge;var r=v.request;seen.Add(r.requestId);
            int seat=actor.welcome.seat;
            int Find(string key)=>Array.FindIndex(r.options,o=>!o.disabled&&o.id==key);
            int option=Find("keep");
            if(option<0)option=Find("ok");
            if(option<0)option=NextChoice(r);
            if(r.kind=="InputPassPriority"){
                passed.Add(seat);
                if(v.phase=="MAIN1" && v.planarDieId>0 && v.planarDieCost==0 && Find("card:"+v.planarDieId)>=0 && rolled.Add(v.turn)){
                    var names=v.planarCards.Select(c=>c.name).ToArray();
                    bool SamePlane(Probe p)=>p.view.forge.planarCards?.Select(c=>c.name).SequenceEqual(names)==true;
                    yield return Wait(()=>probes.All(SamePlane));
                    Check(names.Length>0 && probes.All(SamePlane) && observer.view.forge.request==null,"public plane and private priority");
                    if(rolled.Count==1)
                        File.WriteAllText(".tools/room-browser/team-planes-battlefield.json",ServerSnapshotJson.Serialize(v));
                    option=Find("card:"+v.planarDieId);
                }else if(rolled.Count>=2 && passed.Count==4)quitter=seat;
            }
            Check(option>=0,"no legal choice for "+r.kind);
            previous = $"{seen.Count} seat {seat} turn {v.turn} {v.phase} {r.kind} {r.options[option].id}";
            actor.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=actor.view.matchId,requestId=++actor.sequence,
                action=new GameAction{type=quitter!=0?GameActionType.Concede:GameActionType.ConfirmChoice,playerId=seat,sourceObjectId=r.requestId,optionId=option,optionIds=AbilityOrder(r,option)}});
            if(quitter!=0)break;
        }
        Check(quitter!=0,$"No second roll or missing priority after {previous}, seed {registry.Rooms.Single().match?.RandomSeed}");
        yield return Wait(()=>probes.All(p=>p.ended!=null)&&players.All(p=>p.replay),25);
        Check(quitter!=0 && probes.All(p=>p.ended!=null&&!p.ended.aborted && p.ended.winnerSeat>0 && !OnlineRoomConfig.SeatWon(p.ended.finalView.forge,p.ended.winnerSeat,quitter)),"team result");
        Check(probes.Select(p=>p.ended.winnerSeat).Distinct().Count()==1 && players.All(p=>p.replay)&&!observer.replay,"result/replay recipients");
        File.WriteAllText(Output,$"PASS: 4 UDP participants and spectator, allied-only hands, 30 shared starting life, public plane, free rolls in {rolled.Count} turns, priority on all four seats, team result and replay. Decisions={seen.Count}.");
    }
    int PickFourCombat(Probe actor,int fallback)
    {
        var v=actor.view.forge;
        var r=v.request;
        var own=v.players.Single(p=>p.seat==r.seat);
        int Find(string id)=>Array.FindIndex(r.options,o=>!o.disabled && o.id==id);
        if(r.kind=="InputPassPriority" && r.seat==v.turnSeat && v.phase=="MAIN1" && v.stackCount==0) {
            var land=(own.hand??Array.Empty<DuelCardView>()).FirstOrDefault(c=>c.land && Find("card:"+c.id)>=0);
            if(land!=null)return Find("card:"+land.id);
            if(own.battlefield.Any(c=>c.land && !c.tapped)) {
                var commander=(own.commanders??Array.Empty<DuelCardView>()).FirstOrDefault(c=>Find("card:"+c.id)>=0);
                if(commander!=null)return Find("card:"+commander.id);
            }
        } else if(r.kind.Contains("PayMana")) {
            var land=own.battlefield.FirstOrDefault(c=>c.land && !c.tapped && Find("card:"+c.id)>=0);
            if(land!=null)return Find("card:"+land.id);
        } else if(r.kind=="InputAttack" && declaredAttacker==0) {
            var offers=r.options.Where(o=>!o.disabled && o.id.StartsWith("attack:") && o.defenderKind=="player").ToArray();
            var target=v.players.FirstOrDefault(p=>(commanderSeats==4 || p.seat==commanderSeats) && p.seat!=r.seat && p.battlefield.Any(c=>c.creature && !c.tapped) && offers.Any(o=>o.defenderId==p.targetId));
            if(target!=null) {
                Check(offers.Select(o=>o.defenderId).Distinct().Count()==commanderSeats-1,"Missing opposing player targets");
                var offer=offers.First(o=>o.defenderId==target.targetId);declaredAttacker=offer.attackerId;defendingSeat=target.seat;
                return Find(offer.id);
            }
        } else if(r.kind=="InputBlock" && r.seat==defendingSeat && declaredBlocker==0) {
            var block=r.options.FirstOrDefault(o=>!o.disabled && o.id.StartsWith("block:") && o.attackerId==declaredAttacker);
            if(block!=null) {
                declaredBlocker=block.defenderId;
                return Find(block.id);
            }
        }
        return fallback;
    }

    IEnumerator Validate()
    {
        // Inject unique markers into every private channel, and check the serialized payload.
        var secret=new DuelCardView{id=77,name="SECRET",printingKey="SECRET",knownFaceName="SECRET",knownFaceRules="SECRET",knownFacePrintingKey="SECRET",currentRules="Ward {2}",faceDown=true,preparedSpell=new DuelPreparedSpellView{name="SECRET"}};
        var source=new OnlinePlayerViewState{matchId="privacy",forge=new DuelSeatView {
            awaitingInput=true,canRespond=true,request=new DuelRequest{message="SECRET"},playableExile=new[]{secret},playableGraveyard=new[]{secret},
            players=new[]{new DuelPlayerView{hand=new[]{secret},battlefield=new[]{secret},handCount=1}},
            stack=new[]{"SECRET"},stackItems=new[]{new DuelStackItem{source=secret,description="SECRET",castFrom="SECRET",hasXValue=true,xValue=77,targets=new[]{
                new DuelStackTarget{kind="player",playerSeat=4},new DuelStackTarget{kind="card",zone="Hand",card=new DuelCardView{id=42,name="SECRET"}}}}}
        }};
        var publicView=OnlineSpectatorView.Create(source,3);
        Check(!ServerSnapshotJson.Serialize(publicView).Contains("SECRET"),"Spectator payload leaked private data");
        var targets=publicView.forge.stackItems[0].targets;
        Check(targets.Length==2&&targets[0].playerSeat==4&&targets[1].card.faceDown,"Spectator lost target links or exposed a hidden card");
        Check(publicView.forge.players[0].battlefield[0].currentRules=="Ward {2}","Public face-down ability missing");
        Check(source.forge.request.message=="SECRET"&&source.forge.players[0].hand.Length==1,"Projection mutated player view");
        service=OnlineMatchService.EnsureInstance();service.StatusChanged+=s=>File.AppendAllText(".tools/room-browser/spectator-trace.txt",s+"\n");Check(service.StartDedicatedServer(18790),"Server start failed");
        typeof(OnlineMatchService).GetField("serverReplayDirectory",BindingFlags.Instance|BindingFlags.NonPublic)
            .SetValue(service,Path.GetFullPath(".tools/room-browser"));
        var first=Connect("Player A","create");yield return Wait(()=>first.welcome!=null);Check(first.welcome?.seat==1,"First seat: "+first.error+" connected="+first.net.IsConnectedClient);
        var second=Connect("Player B","join");yield return Wait(()=>second.welcome!=null);Check(second.welcome?.seat==2,"Second seat: "+second.error);
        second.Send(OnlineProtocol.SetSpectator,new OnlineReadyMessage{ready=true});yield return Wait(()=>second.welcome.seat>2);Check(second.welcome.seat>2,"Could not move to spectator seat");
        second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});yield return new WaitForSecondsRealtime(.3f);Check(!second.lobby.players.First(p=>p.seat==second.welcome.seat).ready,"Spectator became ready");
        second.Send(OnlineProtocol.SetSpectator,new OnlineReadyMessage{ready=false});yield return Wait(()=>second.welcome.seat==2);Check(second.welcome.seat==2,"Could not return to player seat");
        var observer=Connect("Observer","spectate");yield return Wait(()=>observer.welcome!=null);Check(observer.welcome?.seat>2,"Observer rejected: "+observer.error);
        var forest=CardDatabaseRepository.LoadAll().First(c=>c.cardName=="Forest");
        var deck=new DeckDefinition{name="Validation",cards=new List<DeckEntry>{new DeckEntry{setCode=forest.setCode,collectorNumber=forest.CollectorNumber,count=60}}};
        first.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});second.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        yield return Wait(()=>first.lobby.players.Count(p=>p.seat<=2&&p.hasDeck)==2);
        Check(first.lobby.players.Count(p=>p.seat<=2&&p.hasDeck)==2,"Deck rejected: "+first.error+second.error);
        first.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>first.lobby.players.Count(p=>p.ready)==2);first.Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
        yield return Wait(()=>observer.view?.forge?.players?.Length==2,65);
        Check(observer.view?.forge?.players?.Length==2,"Observer did not enter running match: "+first.error);
        Check(observer.view.forge.players.All(p=>p.hand.Length==0)&&!observer.view.forge.awaitingInput,"Live observer hand/request leak");
        var late=Connect("Late observer","join");yield return Wait(()=>late.view?.forge?.players?.Length==2);
        Check(late.welcome?.seat>2&&late.view?.forge?.players?.Length==2,"Running room rejected late join: "+late.error);
        late.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=late.view.matchId,requestId=1,action=new GameAction{type=GameActionType.Concede,playerId=1}});
        yield return Wait(()=>late.rejection!=null);Check(late.rejection!=null,"Forged spectator action was not rejected");
        var requestPlayer=first.view.forge.awaitingInput?first:second;var request=requestPlayer.view.forge.request;
        Check(request!=null&&request.options.Length>0,"No playable request");
        long sequence=late.view.appliedSequence;
        requestPlayer.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=requestPlayer.view.matchId,requestId=1,action=new GameAction{type=GameActionType.ConfirmChoice,playerId=requestPlayer.welcome.seat,sourceObjectId=request.requestId,optionId=0}});
        yield return Wait(()=>late.view.appliedSequence>sequence);
        Check(late.view.appliedSequence>sequence,"Late spectator did not receive live updates");
        Check(late.view.forge.players.All(p=>p.hand.Length==0),"Update exposed hands");
        yield return new WaitForSecondsRealtime(.4f);
        var query=OnlineRoomDiscovery.Query("127.0.0.1",18790);while(!query.IsCompleted)yield return null;
        Check(query.Result.rooms.Single().players==2&&query.Result.rooms.Single().spectators==2,"Directory counts: "+query.Result.rooms.Single().players+" players / "+query.Result.rooms.Single().spectators+" spectators");
        Check(!query.Result.rooms.Single().lanHosted,"Dedicated server classified as LAN");
        first.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=first.view.matchId,requestId=2,action=new GameAction{type=GameActionType.Concede,playerId=1}});
        yield return new WaitForSecondsRealtime(2);
        Check(!observer.replay&&!late.replay,"Full replay sent to spectator");
        File.WriteAllText(Output,"PASS: private-payload projection; real UDP clients; player/observer switching; observer cannot ready; game starts with observers; late join; spoofed action rejected; live updates; 2 players + 2 observers directory; no full replay sent to observers.");
    }
}
#endif

