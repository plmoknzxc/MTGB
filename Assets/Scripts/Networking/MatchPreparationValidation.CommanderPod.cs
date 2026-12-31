#if UNITY_EDITOR
using System;
using System.Collections;
using System.IO;
using System.Linq;
using System.Reflection;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunCommanderPod() => RunCommanderNetwork("result");
    public static void RunCommanderLan() => RunCommanderNetwork("lan");
    public static void CaptureCommanderVariable() => RunCommanderNetwork("capture");
    public static void RunCommanderVariable() => RunCommanderNetwork("variable");
    public static void RunCommanderMixedSeats() => RunCommanderNetwork("mixed");
    public static void RunCommanderEndurance() => RunCommanderNetwork("endurance");
    public static void RunCommanderQueue() => RunCommanderNetwork("queue");

    // No host access or clock override. Create a fresh pod and exercise
    // the same messages as a client connected to a dedicated server.
    public static void RunRemoteCommanderDraft(string address, ushort port)
    {
        if (running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true) return;
        Directory.CreateDirectory(".tools/room-browser");
        var test=new GameObject("Commander draft remote validation").AddComponent<MatchPreparationValidation>();
        DontDestroyOnLoad(test);
        test.resultPath=".tools/room-browser/commander-draft-public.txt";
        File.WriteAllText(test.resultPath,"START remote CMR");
        running=true;
        test.StartCoroutine(test.Guard(test.RemoteCommanderDraft(address,port)));
    }

    IEnumerator RemoteCommanderDraft(string address,ushort port)
    {
        var config=new OnlineRoomConfig{formatId=LimitedDraft.Commander,draftSeats=4,sealedBoosters=new[]{"CMR"}};
        var p=Connect("MTGB QA","create",config,port:port,address:address,
            roomId:"qa-"+Guid.NewGuid().ToString("N").Substring(0,12));
        yield return Wait(()=>p.lobby?.pod!=null || p.error!=null,30);
        Check(p.lobby?.pod?.seat==1 && p.welcome.supportsCommanderDraft &&
            p.lobby.players.Count(a=>!a.isAi)==1,"remote create "+p.error);
        Table(p,"begin");
        yield return Wait(()=>p.draft?.hand!=null || p.error!=null,30);
        Check(p.draft?.hand!=null && p.lobby.players.Count(a=>a.isAi)==3,"remote start "+p.error);
        for(int i=0;i<30;i++) {
            var h=p.draft.hand;
            Check(h.viewerSeat==1 && h.required==2 && h.timed && h.remainingMs>0 &&
                h.pack.Length==20-i%10*2 && h.picked.Length==i*2 && !h.waiting,"remote hand "+i);
            if(i==0) {
                ReportPod($"Waiting for authority timer {h.pickSeconds}s");
                p.Send(OnlineProtocol.DraftPreview,new DraftChoice{id=h.id,revision=h.revision,
                    slots=new[]{h.pack.Length-1}});
            } else p.Send(OnlineProtocol.DraftPick,TakeFirst(h));
            bool Advanced()=>p.draft.hand.finished || p.draft.hand.revision>h.revision;
            yield return Wait(()=>Advanced() || p.error!=null,i==0?h.pickSeconds+12:12);
            Check(Advanced() && p.error==null,"remote pick "+i+" "+p.error);
            if(i==0) {
                Check(p.draft.hand.picked.Length==2 && p.draft.hand.picked.Contains(h.pack.Last()),
                    "timed pick lost submitted preference");
                ReportPod("Timed pick with one preferred card PASS");
            }
        }
        Check(p.draft.pool?.opened.Length==60,"pool size");
        p.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=p.draft.pool.Suggest()});
        yield return Wait(()=>p.lobby.players.Any(m=>!m.isAi && m.hasDeck) || p.error!=null);
        Check(p.lobby.players.Any(m=>!m.isAi && m.hasDeck),"register "+p.error);
        ReportPod("30 picks and registration PASS");
        Table(p,"ready");
        bool Synced()=>p.view?.matchId!=null && p.confirmedMatch==p.view.matchId && p.view.forge?.players?.Length==4;
        yield return Wait(()=>Synced() || p.error!=null,60);
        Check(Synced() && p.view.HasValidHash() && p.lobby.tableSeat==1 &&
            p.view.forge.players.All(m=>m.life==40 && (m.seat==1?m.hand.Length==7:m.hand.Length==0)),
            "remote battle or private hand "+p.error);
        ReportPod("4 players, 40 life, private hand and snapshot hash PASS");
        p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=1,
            action=new GameAction{type=GameActionType.Concede,playerId=1}});
        yield return Wait(()=>p.ended!=null || p.rejection!=null,45);
        Check(p.ended?.ownDeck?.format==LimitedDraft.Commander && !p.ended.aborted,"remote end "+p.rejection);
        p.Send<object>(OnlineProtocol.LeaveReview,null);
        yield return Wait(()=>p.lobby.pod?.finished==true && p.lobby.pod.history.Length==1);
        Check(p.lobby.pod?.history?.SingleOrDefault()?.opponents?.Length==3,"remote history");
        ReportPod("PASS remote CMR draft and return");
    }

    private static void RunCommanderNetwork(string mode)
    {
        if (running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true) return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var test=new GameObject("Commander draft network validation").AddComponent<MatchPreparationValidation>();
        DontDestroyOnLoad(test);
        test.resultPath=".tools/room-browser/commander-draft-"+mode+".txt";
        File.WriteAllText(test.resultPath,"START");
        test.StartCoroutine(test.Guard(mode=="lan" ? test.CheckCommanderLan() : test.CheckCommanderPod(mode)));
    }

    IEnumerator CheckCommanderLan()
    {
        const ushort port=18876;
        service=OnlineMatchService.EnsureInstance();
        IsolateMatches();
        var config=new OnlineRoomConfig{formatId=LimitedDraft.Commander,draftSeats=4,
            sealedBoosters=new[]{"CLB"}};
        const string id="draft-lan";
        service.validationLoopback=true;
        try { Check(service.StartLanHost(port,"房主","commander-draft-test",id,config),"LAN host"); }
        finally { service.validationLoopback=false; }
        yield return Wait(()=>service.LobbyState?.pod?.seat==1,30);
        Check(service.LobbyState?.pod?.seat==1,"host join");
        var guest=Connect("访客","join",config,port:port,roomId:id);
        yield return Wait(()=>guest.lobby?.pod?.seat==2 || guest.error!=null);
        Check(guest.lobby?.pod?.seat==2,"guest join "+guest.error);
        service.DraftTable("begin");
        yield return Wait(()=>service.LocalDraftHand!=null && guest.draft?.hand!=null);
        for(int i=0;i<30;i++) {
            var h=service.LocalDraftHand;
            var g=guest.draft?.hand;
            Check(h!=null && g!=null && !h.timed && !g.timed && h.picked.Length==i*2 &&
                h.revision==g.revision && h.required==2 && g.required==2,"LAN hand "+i);
            service.SubmitDraftPick(TakeFirst(h));
            guest.Send(OnlineProtocol.DraftPick,TakeFirst(g));
            yield return Wait(()=>(service.LocalSealedPool!=null || service.LocalDraftHand?.revision>h.revision)
                && (guest.draft.hand.finished || guest.draft.hand.revision>g.revision));
        }
        var pool=service.LocalSealedPool;
        Check(pool?.opened.Length==60 && guest.draft.pool?.opened.Length==60,"LAN pool");
        service.SubmitDeck(pool.Suggest());
        guest.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=guest.draft.pool.Suggest()});
        yield return Wait(()=>guest.lobby.players.Count(p=>p.hasDeck && !p.isAi)==2 &&
            service.LobbyState.players.Count(p=>p.hasDeck && !p.isAi)==2);
        ReportPod("CLB 30 untimed picks + two AI PASS");
        service.DraftTable("ready");
        Table(guest,"ready");
        bool Synced()=>service.IsInMatch && service.CanSubmitRuleAction &&
            service.DuelView?.forge?.players?.Length==4 && guest.view?.forge?.players?.Length==4 &&
            guest.view.matchId==service.MatchId && guest.confirmedMatch==service.MatchId;
        yield return Wait(Synced,60);
        Check(Synced() && service.LobbyState.players.Count(p=>p.isAi)==2,"LAN battle "+guest.error);
        CheckWorker(service.MatchId);
        guest.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=guest.view.matchId,requestId=1,
            action=new GameAction{type=GameActionType.Concede,playerId=2}});
        yield return Wait(()=>guest.rejection!=null || guest.receipt==1 && service.CanSubmitRuleAction);
        Check(guest.receipt==1 && guest.rejection==null,"LAN guest concession "+guest.rejection);
        service.Concede();
        yield return Wait(()=>guest.ended!=null && service.EndReview==null && !service.IsInMatch &&
            service.LobbyState?.pod?.finished==true && UnityEngine.SceneManagement.SceneManager.GetActiveScene().name=="Main",65);
        Check(guest.ended!=null && !guest.ended.aborted && service.LobbyState?.pod?.finished==true &&
            service.EndReview==null && !service.IsInMatch && service.LocalSealedPool?.opened.SequenceEqual(pool.opened)==true,
            $"LAN return, guest={guest.ended?.reason}, match={service.IsInMatch}, review={service.EndReview!=null}, pod={service.LobbyState?.pod?.finished}, pool={service.LocalSealedPool?.opened?.Length}");
        ReportPod("PASS commander draft LAN battle + return");
    }

    IEnumerator CheckCommanderPod(string mode)
    {
        bool capture=mode=="capture";
        bool variable=mode=="variable" || capture;
        bool mixed=mode=="mixed" || variable;
        bool endurance=mode=="endurance";
        const ushort port=18875;
        service=OnlineMatchService.EnsureInstance();
        IsolateMatches();
        service.validationLoopback=true;
        try { Check(service.StartDedicatedServer(port),"commander draft server"); }
        finally { service.validationLoopback=false; }
        var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",
            BindingFlags.Instance|BindingFlags.NonPublic).GetValue(service);
        foreach (var set in CommanderDraft.Sets) {
            int humans=endurance ? 1 : mixed ? 5+Array.IndexOf(CommanderDraft.Sets,set) : set=="CMR"?1:set=="CLB"?4:8;
            int seats=variable?humans:humans>4?8:4;
            string id="draft-"+set;
            var config=new OnlineRoomConfig{formatId=LimitedDraft.Commander,draftSeats=4,
                requireFullDraft=variable,startingLife=20,bestOf=3,sealedBoosters=new[]{set}};
            var clients=new Probe[humans];
            ReportPod($"Testing {set} seats={seats} clients={humans}");
            string Errors()=>string.Join(" ",clients.Where(c=>c!=null).Select(c=>c.error??c.rejection));
            for(int i=0;i<humans;i++) {
                var p=clients[i]=Connect("Draft "+(i+1),i==0?"create":"join",config,port:port,roomId:id);
                yield return Wait(()=>p.lobby!=null || p.error!=null,30);
                Check(p.lobby?.pod?.seat==i+1 && p.welcome.supportsCommanderDraft &&
                    p.lobby.config.startingLife==40 && p.lobby.config.bestOf==1 && p.lobby.config.draftDoublePick,
                    "create/join "+(i+1)+" "+p.error);
                if(i==0 && variable) {
                    Table(p,"begin");
                    yield return Wait(()=>p.error!=null || p.draft?.hand!=null);
                    Check(p.error?.Contains("draft-table")==true && p.draft?.hand==null,"no-fill start");
                    p.error=null;
                    for(int n=5;n<=seats;n++) {
                        p.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=1});
                        yield return Wait(()=>p.lobby.config.PlayerCapacity==n);
                        Check(p.lobby.config.PlayerCapacity==n,"resize "+n);
                    }
                }
                if(i==0 && seats==8) {
                    p.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=4});
                    yield return Wait(()=>p.lobby.config.PlayerCapacity==8);
                    Check(p.lobby.config.PlayerCapacity==8,"host failed to resize");
                }
            }
            var host=clients[0];
            Check(registry.TryGet(id,out var room),"registry");
            if(variable && seats==5) {
                Table(host,"fill",1);
                yield return Wait(()=>!host.lobby.config.requireFullDraft);
                Table(host,"fill",0);
                yield return Wait(()=>host.lobby.config.requireFullDraft);
                Check(host.lobby.config.requireFullDraft,"fill toggle");
                var guest=clients[4];
                guest.net.Shutdown();
                yield return Wait(()=>host.lobby.players.Any(m=>m.seat==5 && !m.connected));
                Check(room.members.TryGetValue(5,out var absent) && !absent.connected,"lost reservation");
                var release=new DraftSeatChange{delta=-1,releaseSeat=5,revision=host.lobby.pod.revision};
                host.Send(OnlineProtocol.AdjustDraftSeats,release);
                yield return Wait(()=>host.lobby.config.draftSeats==4);
                Check(!room.members.ContainsKey(5) && room.draft.Seats==4,"explicit release and resize");
                host.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=1});
                yield return Wait(()=>host.lobby.config.draftSeats==5);
                var replacement=clients[4]=Connect("Replacement","join",config,port:port,roomId:id);
                yield return Wait(()=>replacement.lobby?.pod?.seat==5);
                host.Send(OnlineProtocol.AdjustDraftSeats,release);
                ReportPod("PASS AI toggle, offline reservation release, replacement joined");
            }
            if(seats==8)host.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=-4});
            Table(host,"begin");
            yield return Wait(()=>clients.All(p=>p.draft?.hand!=null));
            Check(clients.All(p=>p.draft?.hand?.pack?.Length==20 && p.draft.hand.timed && p.draft.hand.required==2 &&
                p.lobby.players.Count==seats && p.lobby.players.Count(m=>m.isAi)==seats-humans),"begin "+Errors());
            for(int step=0;step<30;step++) {
                int revision=host.draft.hand.revision;
                foreach(var p in clients) {
                    var hand=p.draft.hand;
                    Check(hand.viewerSeat==p.welcome.seat && hand.required==2 && hand.pack.Length==20-step%10*2 &&
                        hand.picked.Length==step*2 && hand.revision==revision && !hand.waiting,"private pick "+step);
                    if(step>0)p.Send(OnlineProtocol.DraftPick,TakeFirst(hand));
                }
                if(step==0)room.draftClock.deadline=Time.realtimeSinceStartupAsDouble;
                yield return Wait(()=>clients.All(p=>p.draft.hand.finished || p.draft.hand.revision>revision));
            }
            Check(clients.All(p=>p.draft.hand.finished && p.draft.pool.opened.Length==60 &&
                p.draft.pool.opened.SequenceEqual(room.members[p.welcome.seat].sealedPool.opened)),"private pools");
            var decks=clients.Select(p=>p.draft.pool.Suggest()).ToArray();
            var fallback=CommanderDraft.Fallback(set);
            if(set!="CMM")decks[0]=CommanderDraft.Suggest(host.draft.pool,new[]{fallback,fallback},"WU");
            var bad=JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(decks[0]));
            bad.cards.Clear();
            host.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=bad});
            yield return Wait(()=>host.error!=null);
            Check(host.error!=null && !room.members[1].HasAcceptedDeck,"invalid deck accepted");
            host.error=null;
            for(int i=0;i<clients.Length;i++)clients[i].Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=decks[i]});
            yield return Wait(()=>clients.All(p=>p.lobby.players.Count(m=>m.hasDeck)==humans) || clients.Any(p=>p.error!=null));
            Check(clients.All(p=>p.lobby.players.Count(m=>m.hasDeck)==humans),"register "+Errors());
            ReportPod(set+" timer, 30 picks, private pools, server registration PASS");
            for(int seat=humans+1;seat<=seats;seat++) {
                var ai=room.members[seat];
                Check(ai.isAi && ai.sealedPool.opened.Length==60 &&
                    ai.sealedPool.Accepts(ai.sealedPool.Suggest(),out _),"AI pool "+seat);
            }
            if(variable && seats>=6) {
                var peer=clients[room.pod.Group(1).First(s=>s!=1)-1];
                int target=Enumerable.Range(1,seats).First(s=>!room.pod.Group(1).Contains(s));
                var other=clients[target-1];
                Table(host,"swap",target);
                Table(peer,"swap",target);
                yield return Wait(()=>other.lobby.pod.swapFrom>0 && (host.error!=null || peer.error!=null));
                int from=other.lobby.pod.swapFrom;
                Check(from>0 && (host.error!=null ^ peer.error!=null),"concurrent offers");
                host.error=peer.error=null;
                var applicant=clients[from-1];
                yield return Wait(()=>applicant.lobby.pod.swapTo==target);
                var before=other.lobby.pod.order;
                Table(other,"accept",from);
                Table(applicant,"ready");
                yield return Wait(()=>other.lobby.pod.swapFrom==0 && applicant.lobby.pod.swapTo==0);
                bool moved=!before.SequenceEqual(other.lobby.pod.order);
                Check(moved!=room.members[from].ready && !room.pod.Duels.Any(),"accept vs ready was not atomic");
                if(!moved) {
                    Table(applicant,"unready");
                    yield return Wait(()=>!applicant.lobby.players[from-1].ready);
                }
                var witness=clients.First(p=>p!=applicant && p!=other);
                Table(witness,"ready");
                yield return Wait(()=>witness.lobby.players[witness.welcome.seat-1].ready);
                before=other.lobby.pod.order;
                string staleChannel = applicant.lobby.chatChannel;
                Table(applicant,"swap",target);
                yield return Wait(()=>other.lobby.pod.swapFrom==from);
                Table(other,"accept",from);
                Table(other,"accept",from);
                int[] expected=before.Select(s=>s==from?target:s==target?from:s).ToArray();
                bool Settled()=>clients.All(p=>p.lobby.pod.order.SequenceEqual(expected) &&
                    p.lobby.players.All(m=>!m.ready && m.hasDeck));
                yield return Wait(Settled);
                Check(Settled() && !room.pod.Duels.Any(),"duplicate exchange or stale readiness "+Errors());
                Check(!string.IsNullOrEmpty(staleChannel) && staleChannel != applicant.lobby.chatChannel, "chat did not switch");
                applicant.Send(OnlineProtocol.SendChat, new OnlineChatMessage { channel=staleChannel, body="旧桌" });
                applicant.Send(OnlineProtocol.SendChat, new OnlineChatMessage { channel=applicant.lobby.chatChannel, body="新桌" });
                var recipients = room.pod.Group(from);
                yield return Wait(() => recipients.All(s => clients[s-1].chat.Count > 0));
                Check(clients.All(p => recipients.Contains(p.welcome.seat)
                    ? p.chat.Count==1 && p.chat[0].body=="新桌" : p.chat.Count==0), "cross-table chat during swap");
                ReportPod("PASS concurrent offers, accept vs ready, duplicate accept, readiness reset, stale chat rejected");
            }
            if(mixed && !variable) {
                int bot=seats;
                int other=Enumerable.Range(1,humans).First(s=>!room.pod.Group(bot).Contains(s));
                var player=clients[other-1];
                var before=player.lobby.pod.order;
                Table(player,"swap",bot);
                Table(player,"swap",bot);
                var after=before.Select(s=>s==other?bot:s==bot?other:s).ToArray();
                yield return Wait(()=>clients.All(p=>p.lobby.pod.order.SequenceEqual(after)) || player.error!=null);
                Check(clients.All(p=>p.lobby.pod.order.SequenceEqual(after)) && player.error==null,"AI swap "+Errors());
                ReportPod("PASS direct AI swap including duplicate command");
            }
            if (capture && humans==7) {
                Table(clients[5],"ready");
                yield return Wait(()=>clients[4].lobby.players.Any(p=>p.seat==6 && p.ready));
                Directory.CreateDirectory(".tools/sa-validation");
                var canvas=ReplayWidgets.Canvas("PodVerification",999);
                var panel=DraftPodPanel.Create(canvas.transform,()=>{},()=>{});
                var a=typeof(OnlineMatchService).GetProperty("LobbyState");
                var b=typeof(OnlineMatchService).GetProperty("LocalSealedPool");
                var oldA=a.GetValue(service);
                var oldB=b.GetValue(service);
                try {
                    a.SetValue(service,clients[4].lobby);
                    b.SetValue(service,clients[4].draft.pool);
                    panel.Bind(service,decks[4],"");
                } finally {a.SetValue(service,oldA); b.SetValue(service,oldB);}
                yield return new WaitForSecondsRealtime(.8f);
                ScreenCapture.CaptureScreenshot(Path.GetFullPath(".tools/sa-validation/commander-7-network.png"));
                yield return new WaitForSecondsRealtime(.5f);
                Destroy(canvas.gameObject);
                Table(clients[5],"unready");
                yield return Wait(()=>clients[4].lobby.players.Any(p=>p.seat==6 && !p.ready));
            }
            Table(host,"auto");
            if(mode=="queue" && humans==1) {
                service.validationLoopback=service.validationExpireNextStart=true;
                int revision=host.lobby.pod.revision;
                try {
                    Table(host,"ready");
                    yield return Wait(()=>host.error!=null && host.lobby.pod?.revision>revision,5);
                    Check(host.error?.Contains("match-capacity")==true && host.tableSnapshots==0 &&
                        host.sawWaitingCommanderTable && host.lobby.pod?.seat==1 &&
                        !host.lobby.players[0].ready && host.lobby.players[0].hasDeck && !room.pod.Duels.Any(),
                        "admission timeout missing or registration lost, error="+host.error);
                } finally { service.validationLoopback=service.validationExpireNextStart=false; }
                ReportPod("Capacity timeout delivered, retrying with same draft registration");
                host.error=null;
            }
            if(room.pod.Group(1).Count(s=>s<=humans)>1) {
                Table(host,"ready");
                yield return Wait(()=>host.lobby.players[0].ready);
                Check(host.lobby.players[0].ready && !room.pod.Duels.Any(),"premature game");
                Table(host,"unready");
                yield return Wait(()=>!host.lobby.players[0].ready);
                Check(!host.lobby.players[0].ready,"cancel ready");
            }
            bool SyncedTable(Probe p)=>p.view?.matchId!=null && p.confirmedMatch==p.view.matchId &&
                p.view.forge?.players?.Length==room.pod.Group(p.welcome.seat).Length && p.lobby.tableSeat>0;
            if(humans==4) {
                var away=clients[3];
                var trio=clients.Take(3).ToArray();
                foreach(var p in trio)Table(p,"ready");
                yield return Wait(()=>host.lobby.players.Count(m=>m.ready)==3);
                Check(!room.pod.Duels.Any() && host.lobby.players.Count(m=>m.ready)==3,"waiting for last seat");
                away.net.Shutdown();
                yield return Wait(()=>trio.All(SyncedTable) || trio.Any(p=>p.error!=null),60);
                Check(trio.All(SyncedTable) && room.pod.Duels.Single().members[4].isAi,"fourth seat not covered "+Errors());
                var back=clients[3]=Connect("Draft 4","join",config,away.welcome.reconnectToken,port,roomId:id);
                yield return Wait(()=>back.lobby!=null || back.error!=null);
                Check(back.lobby?.pod?.seat==4 && back.lobby.pod.tables.Single().playing && back.view==null &&
                    !back.welcome.resumingMatch && back.welcome.sealedPool.opened.SequenceEqual(away.draft.pool.opened)
                    && back.welcome.ownDeck?.format==LimitedDraft.Commander,"rejoined into AI seat "+back.error);
                Table(back,"ready");
                foreach(var p in trio)p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,
                    requestId=1,action=new GameAction{type=GameActionType.Concede,playerId=p.lobby.tableSeat}});
                yield return Wait(()=>trio.All(p=>p.ended!=null) && back.lobby.pod?.tables.Length==0,45);
                Check(trio.All(p=>p.ended!=null && !p.ended.aborted) && back.view==null && back.ended==null &&
                    back.lobby.pod?.history.Length==0 && !room.members[4].ready,"AI result sent to returning player");
                foreach(var p in trio)p.Send<object>(OnlineProtocol.LeaveReview,null);
                yield return Wait(()=>trio.All(p=>p.lobby.pod?.history.Length==1));
                Check(trio.All(p=>p.lobby.pod?.history.Length==1),"return after AI substitution");
                foreach(var p in trio){p.view=null;p.ended=null;p.confirmedMatch=null;}
                ReportPod("AI substitution, private rejoin and result isolation PASS");
            }
            foreach(var p in clients){ Table(p,"ready");Table(p,"ready"); }
            yield return Wait(()=>clients.All(SyncedTable) || clients.Any(p=>p.error!=null || p.ended!=null),80);
            Check(clients.All(SyncedTable) && room.pod.Duels.Count()==(seats>5?2:1),
                "table sync "+Errors()+" "+string.Join(",",clients.Select(p=>p.ended?.reason??p.lobby.tableSeat.ToString())));
            for(int i=0;i<humans;i++) {
                var p=clients[i];
                var group=room.pod.Group(i+1);
                Check(p.lobby.tableSeat==Array.IndexOf(group,i+1)+1 && p.lobby.config.commanderDraft &&
                    p.view.HasValidHash() && p.view.forge.players.All(m=>m.seat==p.lobby.tableSeat ? m.hand.Length==7 : m.hand.Length==0) &&
                    p.view.matchId==clients[group.First(s=>s<=humans)-1].view.matchId && p.view.forge.players.All(m=>m.life==40),"group "+i);
            }
            foreach(var match in clients.Select(p=>p.view.matchId).Distinct())CheckWorker(match);
            if(variable) {
                // Send concurrently. Each endpoint must receive exactly its own match's message.
                foreach (var group in clients.GroupBy(p => p.view.matchId)) {
                    var speaker = group.First(p => p.chat.Count == 0 || p.chat[0].seat != p.welcome.seat);
                    speaker.Send(OnlineProtocol.SendChat, new OnlineChatMessage {channel=speaker.lobby.chatChannel, body=group.Key});
                }
                yield return Wait(() => clients.All(p => p.chat.Any(m => m.body==p.view.matchId)));
                Check(clients.All(p => p.chat.Count(m => m.body!="新桌")==1 && p.chat.Last().body==p.view.matchId),
                    "match chat recipients");
                ReportPod("PASS table chat isolation for "+seats+" seats");
                var submitted=new bool[humans];
                var until=Time.realtimeSinceStartupAsDouble+25;
                while(Time.realtimeSinceStartupAsDouble<until && clients.Any(p=>p.receipt!=1)) {
                    for(int i=0;i<clients.Length;i++) {
                        var client=clients[i];
                        var board=client.view.forge;
                        if(submitted[i] || !board.awaitingInput || board.request?.kind!="InputMulligan")continue;
                        var request=board.request;
                        int choice=Array.FindIndex(request.options,o=>o.id=="keep" && !o.disabled);
                        Check(choice>=0 && request.seat==client.lobby.tableSeat,"mulligan authority");
                        submitted[i]=true;
                        client.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=client.view.matchId,requestId=1,
                            action=new GameAction{type=GameActionType.ConfirmChoice,playerId=request.seat,sourceObjectId=request.requestId,optionId=choice}});
                    }
                    yield return null;
                }
                Check(clients.All(p=>p.receipt==1 && p.rejection==null),"keep requests "+Errors());
                ReportPod("PASS every seat kept its own hand");
            }
            if(endurance) {
                var play=PlayCommanderToOutcome(host,set);
                while(play.MoveNext())yield return play.Current;
            }
            if(humans==8) {
                var old=clients[7];
                Check(clients.Select(c=>c.view.matchId).Distinct().Count()==2,"shared match");
                old.net.Shutdown();
                yield return Wait(()=>!room.members[8].connected);
                var back=clients[7]=Connect("Draft 8","join",config,old.welcome.reconnectToken,port,roomId:id);
                yield return Wait(()=>SyncedTable(back)||back.error!=null,30);
                Check(SyncedTable(back) && back.lobby.tableSeat==old.lobby.tableSeat && back.view.matchId==old.view.matchId &&
                    back.welcome.ownDeck?.format==LimitedDraft.Commander &&
                    back.welcome.sealedPool.opened.SequenceEqual(old.draft.pool.opened),"battle rejoin "+back.error);
                ReportPod("8 -> 4+4 concurrent games, reconnect 8 PASS");
            }
            for(int i=0;!endurance && i<humans;i++) {
                var p=clients[i];
                if(p.lobby.tableSeat==p.view.forge.players.Length && room.pod.Group(i+1).All(s=>s<=humans))continue;
                p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=humans==4 || variable ? 2 : 1,
                    action=new GameAction{type=GameActionType.Concede,playerId=p.lobby.tableSeat}});
            }
            yield return Wait(()=>clients.All(p=>p.ended!=null),45);
            // A table with no human remaining can end before a single AI has won.
            Check(clients.All(p=>p.ended?.ownDeck?.format==LimitedDraft.Commander && !p.ended.aborted) &&
                clients.Where(p=>room.pod.Group(p.welcome.seat).All(s=>s<=humans)).All(p=>p.ended.winnerSeat==p.view.forge.players.Length), "end game "+Errors());
            if(variable) {
                foreach(var match in clients.GroupBy(p=>p.view.matchId)) {
                    string[] Files()=>Directory.GetFiles(service.validationHistoryDirectory,"*"+match.Key+"*.mtgbr");
                    yield return Wait(()=>Files().Length>0);
                    Check(Files().Length==1,"missing or duplicate replay");
                    var replay=ReplayRepository.Load(Files()[0]);
                    try {
                        ReplayRepository.Validate(replay);
                        Check(replay.players.Length==match.Count() && replay.FrameCount>0 &&
                            replay.Frame(replay.FrameCount-1).views.Length==match.Count(),"seat count in replay");
                        ReportPod($"PASS {replay.players.Length} seats replay, {replay.FrameCount} frames");
                    } finally { replay.ReleaseCache(); }
                }
            }
            foreach(var p in clients)p.Send<object>(OnlineProtocol.LeaveReview,null);
            yield return Wait(()=>clients.All(p=>p.lobby.pod?.finished==true));
            for(int i=0;i<humans;i++) {
                var p=clients[i];
                Check(p.lobby.pod.seat==i+1 && p.lobby.pod.history.Length==(humans==4 && i<3 ? 2 : 1) &&
                    p.lobby.pod.history[0].opponents.OrderBy(s=>s).SequenceEqual(room.pod.Group(i+1).Where(s=>s!=i+1).OrderBy(s=>s)) && !p.lobby.players[i].ready &&
                    room.members[i+1].sealedPool.Accepts(p.ended.ownDeck,out _),"postgame registration "+i);
                p.net.Shutdown();
            }
            yield return Wait(()=>!registry.TryGet(id,out _));
            Check(!registry.TryGet(id,out _),"empty room");
            ReportPod(set+" separate results and postgame registrations PASS");
            if(mode=="queue")break;
        }
        ReportPod(endurance ? "PASS commander draft natural outcomes" : variable ? "PASS 5/6/7 without AI" : mixed ? "PASS 5/6/7 humans in eight draft seats" : "PASS commander draft network");
    }

    // Send real decisions as the sole connected player. Let all three bots
    // play out their drafted decks instead of ending the game by concession.
    IEnumerator PlayCommanderToOutcome(Probe player,string set)
    {
        int decisions=0,lands=0,turn=0;
        long previous=-1;
        // The 30 picks and registration also count against the client's message window.
        yield return new WaitForSecondsRealtime(5);
        var end=Time.realtimeSinceStartupAsDouble+180;
        while(player.ended==null && Time.realtimeSinceStartupAsDouble<end) {
            Check(player.error==null && player.rejection==null,"action refused "+player.error+player.rejection);
            var board=player.view.forge;
            var r=board.request;
            if(!board.awaitingInput || r==null || r.requestId==previous) { yield return null; continue; }
            previous=r.requestId;
            Check(r.seat==1 && player.view.HasValidHash() && board.players.All(p=>p.seat==1 ||
                p.hand.Length==0),"private choice or hand");
            var me=board.players.Single(p=>p.seat==1);
            int Find(string key)=>Array.FindIndex(r.options,o=>!o.disabled && o.id==key);
            int choice=Find(r.kind=="InputMulligan"?"keep":"ok");
            if(board.turnSeat==1 && board.phase=="MAIN1" && r.kind=="InputPassPriority" && turn!=board.turn) {
                var land=me.hand.FirstOrDefault(c=>c.land && Find("card:"+c.id)>=0);
                if(land!=null) { turn=board.turn;lands++;choice=Find("card:"+land.id); }
            }
            if(choice<0)choice=Array.FindIndex(r.options,o=>!o.disabled && !o.selected &&
                o.id is not ("cancel" or "back" or "undo"));
            Check(choice>=0,"no decision "+r.kind+" "+string.Join(",",r.options.Select(o=>o.id)));
            if(decisions%40==0)ReportPod($"{set} turn={board.turn} life={me.life} {r.kind} decisions={decisions}");
            player.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=player.view.matchId,requestId=++decisions,
                action=new GameAction{type=GameActionType.ConfirmChoice,playerId=1,sourceObjectId=r.requestId,optionId=choice}});
            yield return new WaitForSecondsRealtime(.16f);
        }
        Check(player.ended!=null && !player.ended.aborted && lands>0,
            $"{set} unexpected end after {decisions}, {player.ended?.reason} turn {player.view.forge.turn}");
        ReportPod($"{set} natural end, turn {player.ended.finalView.forge.turn}, winner {player.ended.winnerSeat}, {decisions} actions, {lands} lands");
    }
}
#endif
