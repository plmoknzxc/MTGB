#if UNITY_EDITOR
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunDraft()
    {
        if(running)return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Draft validation").AddComponent<MatchPreparationValidation>();
        runner.resultPath=".tools/room-browser/draft-result.txt";
        File.WriteAllText(runner.resultPath,"Draft validation");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateDraft()));
    }
    private static DraftChoice TakeFirst(DraftHand hand) => new DraftChoice {
        id=hand.id,revision=hand.revision,slots=Enumerable.Range(0,hand.required).ToArray()
    };

    public static void RunOnlineDraft(string address, ushort port, bool localAuthority, string scenario = null)
    {
        string[] scenarios = { "sealed", "draft-ai", "draft-human", "cube-human", "rochester-human", "rochester-ai", "omniscience-human", "omniscience-ai" };
        if (scenario != null && scenario != "omniscience-cleanup" && !scenarios.Contains(scenario))
            throw new System.ArgumentException("Unknown limited-room test", nameof(scenario));
        if(running)return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Online draft validation").AddComponent<MatchPreparationValidation>();
        runner.resultPath=".tools/room-browser/draft-"+(localAuthority?"dedicated":"remote")+
            (scenario == null ? "" : "-"+scenario)+"-result.txt";
        File.WriteAllText(runner.resultPath,"RUNNING "+address+" "+port);
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateOnlineDraft(address,port,localAuthority,scenario == null ? scenarios : new[] { scenario })));
    }

    private IEnumerator ValidateOnlineDraft(string address, ushort port, bool localAuthority, string[] scenarios)
    {
        service=OnlineMatchService.EnsureInstance();
        if (localAuthority) IsolateMatches();
        if(localAuthority)Check(service.StartDedicatedServer(port),"Dedicated server start");
        foreach(string mode in scenarios){
            bool ai=mode.EndsWith("-ai"), drafting=mode!="sealed", open=mode.StartsWith("rochester-");
            string room="qa-"+System.Guid.NewGuid().ToString("N").Substring(0,12);
            bool cube = mode == "cube-human", omni = mode.StartsWith("omniscience-");
            var config=new OnlineRoomConfig{draftSeats=ai || omni ? 8 : 4, formatId=omni ? LimitedDraft.Omniscience : open ? (ai ? LimitedDraft.RochesterCube : LimitedDraft.Rochester) :
                    cube?"cube":drafting?"draft":SealedPool.FormatId,
                draftDoublePick=ai && !open && !omni,sealedBoosters=cube || open && ai ? new[]{LimitedDraft.CubeName}:drafting?new[]{"M12"}:Enumerable.Repeat("M12",6).ToArray()};
            var a=Connect("test A","create",config,port:port,address:address,roomId:room);
            yield return Wait(()=>a.welcome!=null || a.error!=null,30);
            Check(a.welcome?.seat==1,"Create "+mode+" "+a.error);
            Probe b=null;
            if(ai)a.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=2});
            else{
                b=Connect("test B","join",config,port:port,address:address,roomId:room);
                yield return Wait(()=>b.welcome!=null || b.error!=null,30);
                Check(b.welcome?.seat==2,"Join "+b.error);
            }
            if(drafting){
                yield return Wait(()=>a.draft?.hand!=null && (ai || b.draft?.hand!=null),20);
                Check(a.draft?.hand!=null && (ai || b.draft?.hand!=null),"Missing private hands "+a.error);
                if(open && !ai) {
                    var before=a.draft.hand;
                    b.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=-1});
                    foreach(int count in new[]{5,4,5}) {
                        a.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=count==5 ? 1 : -1});
                        yield return Wait(()=>a.lobby.config.draftSeats==count && b.lobby.config.draftSeats==count
                            && a.draft.hand.draftSeats==count && b.draft.hand.draftSeats==count);
                        Check(a.draft.hand.draftSeats==count && b.draft.hand.viewerSeat==count/2+1 &&
                            before.id!=a.draft.hand.id && before.pack.SequenceEqual(b.draft.hand.pack),"Seat update changed pack or lost sync");
                    }
                    a.Send(OnlineProtocol.DraftPick,TakeFirst(before));
                }
                var picked=new List<string>();var guestPicked=new List<string>();
                int steps=0;
                while(!a.draft.hand.finished){
                    var h=a.draft.hand;var pick=TakeFirst(h);
                    if(open && !ai) {
                        var other=b.draft.hand;
                        Check(h.waiting!=other.waiting && h.pack.SequenceEqual(other.pack) && h.records.Length==other.records.Length,"Open draft desync");
                        if(steps==1) {
                            string token=b.welcome.reconnectToken;
                            b.net.Shutdown();
                            yield return Wait(()=>a.lobby.players.Any(p=>p.seat==2 && !p.connected));
                            b=Connect("test B","join",config,token,port,address,room);
                            yield return Wait(()=>b.draft!=null,10);
                            Check(b.draft?.hand?.revision==h.revision && b.draft.hand.records.First().key==picked.Single() && b.draft.hand.draftSeats==5
                                && b.draft.hand.pack.SequenceEqual(h.pack),"Open draft reconnect lost picks");
                            a.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=-1});
                        }
                    }
                    if(!h.waiting) {
                        picked.AddRange(pick.slots.Select(i=>h.pack[i]));
                        a.Send(OnlineProtocol.DraftPick,pick);
                    }
                    if(!ai && !b.draft.hand.waiting){var g=b.draft.hand;var gc=TakeFirst(g);guestPicked.AddRange(gc.slots.Select(i=>g.pack[i]));b.Send(OnlineProtocol.DraftPick,gc);}
                    yield return Wait(()=>a.draft.hand.revision>h.revision && (ai || b.draft.hand.revision>h.revision),10);
                    Check(a.draft.hand.revision>h.revision && (ai || b.draft.hand.revision>h.revision),"Pass "+steps);
                    steps++;
                }
                Check((open ? a.draft.hand.records.Length==(ai?360:225) : steps==(config.draftDoublePick?24:45)) && picked.OrderBy(x=>x).SequenceEqual(a.draft.pool.opened.OrderBy(x=>x)) &&
                    (ai || guestPicked.OrderBy(x=>x).SequenceEqual(b.draft.pool.opened.OrderBy(x=>x))),"Wrong pick or assigned pool");
            }
            var pool=drafting?a.draft.pool:a.welcome.sealedPool;
            bool cleanup = mode == "omniscience-cleanup";
            if (cleanup) ReportPod("cleanup room " + room);
            string old=null;
            for(int game=0;game<(cleanup?1:2);game++){
                var deck=pool.Build(Enumerable.Repeat(pool.BasicLands()[game],40));
                a.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
                if(!ai)b.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=cleanup ? b.draft.pool.Build(Enumerable.Repeat(b.draft.pool.BasicLands()[0],40)) :
                    (drafting?b.draft.pool:b.welcome.sealedPool).Suggest()});
                a.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
                if(!ai)b.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
                yield return Wait(()=>a.lobby.players.Count(p=>p.ready && p.hasDeck)==2);
                Check(a.lobby.players.Count(p=>p.ready && p.hasDeck)==2,"Deck registration "+a.error);
                a.Send<object>(OnlineProtocol.RequestStartMatch,null);
                var land=DeckRepository.ResolveCard(deck.cards.Single(),CardDatabaseRepository.LoadAll());
                yield return Wait(()=>a.view?.matchId!=old && HoldsOpeningHand(a,land.cardName,omni ? 3 : 7) ||
                    a.ended!=null && a.ended.matchId!=old,65);
                Check(a.view?.matchId!=old && HoldsOpeningHand(a,land.cardName,omni ? 3 : 7),"Edited starting deck "+a.error);
                if (omni) Check(a.view.forge.formatId == LimitedDraft.Omniscience &&
                    a.view.forge.players.All(p => p.handCount == 3 && p.emblems?.Count(c => c.emblem && c.name == "全知全能徽记") == 1),
                    "Missing Omniscience draft emblems or wrong hand size");
                old=a.view.matchId;
                if (localAuthority) CheckWorker(old);
                long nextRequest=game+1;
                if (cleanup)
                {
                    var ids=new long[2];
                    var check=CheckOmniscienceCleanup(a,b,ids);
                    while(check.MoveNext()) yield return check.Current;
                    nextRequest=ids[0]+1;
                }
                a.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=old,requestId=nextRequest,
                    action=new GameAction{type=GameActionType.Concede,playerId=1}});
                yield return Wait(()=>a.ended?.matchId==old && (ai || b.ended?.matchId==old),30);
                Check(a.ended?.matchId==old && a.ended.series.finished && a.ended.winnerSeat==2 &&
                    (ai || b.ended?.matchId==old && b.net.IsConnectedClient),"Result "+a.rejection+" "+b?.net.DisconnectReason);
                a.Send<object>(OnlineProtocol.LeaveReview,null);
                if(!ai)b.Send<object>(OnlineProtocol.LeaveReview,null);
                yield return Wait(()=>a.lobby.players.Any(p=>p.seat==1 && !p.ready));
                Check(a.lobby.players.Any(p=>p.seat==1 && !p.ready),"Player did not return to preparation");
            }
            ReportPod("PASS "+mode+(cleanup ? " result and return" : " two duels, changed opening hand, same room and pool"));
            a.net.Shutdown();b?.net.Shutdown();
            yield return new WaitForSecondsRealtime(1);
        }
        File.AppendAllText(resultPath,"\nPASS");
    }
    // Both seats register only basic lands and pass without playing any.
    // The second player reaches eight first. Verify the next upkeep as well.
    private IEnumerator CheckOmniscienceCleanup(Probe a, Probe b, long[] ids)
    {
        var pair=new[]{a,b};
        yield return Wait(()=>pair.All(p=>p.Synced));
        Check(pair.All(p=>p.Synced && p.view.forge.players.All(x=>x.handCount==3)), "opening");
        ReportPod("opening 3/3 "+a.view.matchId);
        bool selected=false;
        for(int i=0;i<400;i++)
        {
            var state=a.view.forge;
            var counts=state.players.Select(p=>p.handCount).ToArray();
            Check(pair.All(p=>p.view.forge.players.Select(x=>x.handCount).SequenceEqual(counts)),"seat disagreement");
            if(state.phase=="UPKEEP")
            {
                ReportPod("turn "+state.turn+" upkeep "+string.Join("/",counts));
                if(selected)
                {
                    Check(counts.All(x=>x==7) && pair.All(p=>p.view.HasValidHash()),"post-cleanup hands");
                    yield break;
                }
            }
            var actor=pair.Single(p=>p.view.forge.awaitingInput);
            var req=actor.view.forge.request;
            string id=req.kind=="InputMulligan" || req.options.Any(o=>o.id=="keep") ? "keep" : "ok";
            if(state.phase=="CLEANUP" && !selected)
            {
                ReportPod("turn "+state.turn+" cleanup seat "+req.seat+" hands "+string.Join("/",counts)+" discard "+req.remainingCount);
                Check(counts[req.seat-1]==8 && counts[2-req.seat]==7 && req.remainingCount==1,"hand size limit");
                var hand=actor.view.forge.players[req.seat-1].hand;
                id=req.options.First(o=>!o.disabled && hand.Any(c=>"card:"+c.id==o.id)).id;
                selected=true;
            }
            int option=System.Array.FindIndex(req.options,o=>!o.disabled && o.id==id);
            Check(option>=0,"unexpected "+req.kind+" "+state.phase);
            long seq=a.view.appliedSequence;
            actor.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{
                matchId=a.view.matchId,requestId=++ids[req.seat-1],
                action=new GameAction{type=GameActionType.ConfirmChoice,playerId=req.seat,sourceObjectId=req.requestId,optionId=option}});
            yield return Wait(()=>pair.All(p=>p.view.appliedSequence>seq) || actor.rejection!=null);
            Check(pair.All(p=>p.view.appliedSequence>seq) && actor.rejection==null,"choice "+i+" "+actor.rejection);
        }
        throw new System.Exception("No cleanup discard");
    }

    private IEnumerator VerifyDraftReturn(string roomName)
    {
        bool Shown() => UnityEngine.Object.FindObjectsByType<UnityEngine.UI.Button>(FindObjectsSortMode.None)
            .Any(b=>b.GetComponentInChildren<UnityEngine.UI.Text>()?.text=="返回"+roomName);
        yield return Wait(Shown, 3);
        if (!Shown()) throw new System.Exception("Missing result button: 返回"+roomName);
    }
    private IEnumerator ValidateDraft()
    {
        service=OnlineMatchService.EnsureInstance();
        var db=CardDatabaseRepository.LoadAll();
        IsolateMatches();
        VerifyRochester();
        foreach (bool twoHumans in new[] { false, true })
            VerifyPickTwoTable(twoHumans);
        File.AppendAllText(resultPath,"\nPASS four-seat Pick 2, solo and two humans, 12 packs, directions and exact private pools");
        foreach(var cube in LimitedDraft.CubePools) {
            var keys=LimitedDraft.LoadCube(cube.file,db);
            Check(keys.Count==cube.size,"Wrong preview size for "+cube.file);
            var remaining=keys.GroupBy(k=>k).ToDictionary(g=>g.Key,g=>g.Count());
            var pod=new LimitedDraft("cube",new[]{cube.file},false,false,new System.Random(731));
            while(!pod.Finished) {
                var hand=pod.View(0);
                if(hand.step==1) for(int seat=0;seat<pod.Seats;seat++) {
                    var pack=pod.View(seat).pack;
                    Check(pack.Length==15 && pack.All(k=>remaining.ContainsKey(k) && --remaining[k]>=0),"Wrong cards dealt for "+cube.file);
                }
                Check(pod.Pick(0,TakeFirst(hand)),"Cube pick failed");
            }
        }
        File.AppendAllText(resultPath,"\nPASS all "+LimitedDraft.CubePools.Length+" cubes: preview counts and all 24 dealt packs");
        foreach(string scenario in new[]{"draft","cube","chaos",LimitedDraft.Omniscience}) {
            bool mixed=scenario=="chaos";
            string format=mixed ? "draft" : scenario;
            var product=format!="cube"?"M12":"MTGO Vintage Cube 2026-10";
            var recipe=mixed ? new[]{"M12","DSK","M14"} : new[]{product};
            var cubeKeys=format=="cube" ? new HashSet<string>(LimitedDraft.LoadCube(product,db)) : null;
            var table=new LimitedDraft(format,recipe,false,false,new System.Random(731));
            Check(table.Seats==8 && table.GuestSeat==4,"Expected eight-seat table");
            Check(SealedPool.Title(format,recipe,true).Contains("Pick 2")==(format!=LimitedDraft.Omniscience) && SealedPool.Title(format,recipe).Contains("混沌")==mixed,"Draft label");
            var opened=new List<string>();
            int takes=0;
            while(!table.Finished){
                var hand=table.View(0);
                if(mixed)Check(Enumerable.Range(0,8).All(s=>table.View(s).packSet==recipe[hand.round-1]),"Wrong local pack edition");
                if(hand.step==1) for(int s=0;s<8;s++) opened.AddRange(table.View(s).pack);
                var adjacent=table.View(hand.round==2?1:7).pack;
                Check(hand.required==1 && table.Pick(0,TakeFirst(hand)),"Single pick");
                if(hand.pack.Length>1 && !mixed)Check(table.View(0).pack.All(adjacent.Contains),"Wrong pass direction");
                takes++;
            }
            var drafted=Enumerable.Range(0,8).Select(table.Pool).ToArray();
            Check((mixed || takes==45) && opened.OrderBy(k=>k).SequenceEqual(drafted.SelectMany(p=>p.opened).OrderBy(k=>k)), "Pod failed to conserve cards");
            Check(drafted.All(p=>p.HasValidPackList() && p.Accepts(p.Suggest(),out _)),"Invalid drafted deck");
            service.PrepareDraftRoom(drafted[0],drafted[4]);
            service.StartLocalSealed(drafted[0],service.PracticeDeck);
            yield return Wait(()=>service.DuelView?.forge?.awaitingInput==true,65);
            Check(service.IsInMatch && service.DuelView?.forge?.awaitingInput==true,"Local draft match did not start");
            CheckWorker(service.MatchId);
            if(format==LimitedDraft.Omniscience) Check(service.DuelView.forge.formatId==format && service.DuelView.forge.players.All(p=>p.handCount==3),"Local Omniscience opening hand");
            service.Concede();
            string expectedRoom=format==LimitedDraft.Omniscience ? "全知全能轮抓房间" : scenario=="cube" ? "Cube 轮抓房间" : mixed ? "混沌轮抓房间" : "轮抓房间";
            yield return VerifyDraftReturn(expectedRoom);
            yield return Wait(()=>GameObject.Find("LocalSealedRoom")!=null,65);
            Check(GameObject.Find("LocalSealedRoom").GetComponentsInChildren<UnityEngine.UI.Text>().Any(t => t.text=="本地"+expectedRoom),"Wrong local room title");
            Check(service.LocalPracticePool==drafted[0],"Lost drafted pool after match");
            service.LeavePracticeRoom();
            File.AppendAllText(resultPath,"\nPASS local "+scenario+" eight seats, three packs, left/right/left, exact card conservation, duel");
            bool pickTwo=format=="draft";
            var config=new OnlineRoomConfig{formatId=format,sealedBoosters=recipe,draftDoublePick=pickTwo};
            Check(service.StartLanHost(18795,"Draft host","draft-test","spectator-test",config),"LAN start");
            yield return Wait(()=>service.HasJoinedLobby);
            Check(service.LocalSealedPool==null && service.LocalDraftHand==null,"Unexpected early pool");
            var guest=Connect("Draft guest","join",config,port:18795);
            yield return Wait(()=>guest.draft!=null && service.LocalDraftHand!=null);
            Check(guest.draft!=null && service.LocalDraftHand!=null,"Guest draft handshake "+guest.error+" / "+service.StatusCode);
            var hostPicks=new List<string>();
            var guestPicks=new List<string>();
            int steps=0;
            while(!service.LocalDraftHand.finished) {
                var h=service.LocalDraftHand;
                var g=guest.draft.hand;
                if(cubeKeys!=null)Check(h.products.SequenceEqual(recipe) && g.products.SequenceEqual(recipe)
                    && h.pack.All(cubeKeys.Contains) && g.pack.All(cubeKeys.Contains),"Wrong LAN Cube pool");
                if(mixed)Check(h.packSet==recipe[h.round-1] && g.packSet==recipe[h.round-1],"Wrong LAN pack edition");
                Check(g.revision==h.revision && h.required==System.Math.Min(pickTwo ? 2 : 1,h.pack.Length) &&
                    g.required==System.Math.Min(pickTwo ? 2 : 1,g.pack.Length) && h.doublePick==pickTwo && g.doublePick==pickTwo,"Double pick turn");
                var hc=TakeFirst(h);var gc=TakeFirst(g);
                hostPicks.AddRange(hc.slots.Select(i=>h.pack[i]));
                guestPicks.AddRange(gc.slots.Select(i=>g.pack[i]));
                if(steps==0){
                    service.SubmitDraftPick(new DraftChoice{id=h.id,revision=h.revision,slots=new[]{0,0}});
                    yield return null;
                    Check(!service.LocalDraftHand.waiting,"Accepted duplicate slot");
                }
                if(steps==0 && scenario=="draft") {
                    DraftPicker.ShowLan(service,()=>{},()=>true);
                    var picker=Object.FindFirstObjectByType<DraftPicker>();
                    yield return Wait(()=>picker.GetComponentsInChildren<CanvasGroup>().Any(group=>group.name=="Cards" && group.blocksRaycasts));
                    foreach(var tile in picker.GetComponentsInChildren<DraftCardButton>().Take(h.required))
                        tile.onClick.Invoke();
                    var buttons=picker.GetComponentsInChildren<UnityEngine.UI.Button>();
                    var confirm=buttons.First(b=>b.GetComponentInChildren<UnityEngine.UI.Text>()?.text=="确认取牌");
                    Check(confirm.interactable,"Pick 2 selection unavailable");
                    string token=guest.welcome.reconnectToken;
                    guest.net.Shutdown();
                    yield return Wait(()=>!confirm.interactable);
                    Check(!confirm.interactable && picker.GetComponentsInChildren<UnityEngine.UI.Text>()
                        .Any(t=>t.text=="等待另一位玩家重新连接…"),"Missing paused draft controls");
                    guest=Connect("Draft guest","join",config,token,18795);
                    yield return Wait(()=>guest.draft!=null && confirm.interactable);
                    Check(confirm.interactable && guest.draft?.hand?.revision==h.revision,"Reconnect lost pending selection");
                    confirm.onClick.Invoke();
                    buttons.First(b=>b.GetComponentInChildren<UnityEngine.UI.Text>()?.text=="返回房间").onClick.Invoke();
                }
                else if(!h.waiting)service.SubmitDraftPick(hc);
                if(!g.waiting){
                    yield return Wait(()=>service.LocalDraftHand.waiting);
                    Check(service.LocalDraftHand.revision==g.revision,"Advanced before guest");
                }
                if(steps==0){
                    string token=guest.welcome.reconnectToken;
                    guest.net.Shutdown();
                    yield return Wait(()=>service.LobbyState.players.Any(p=>p.seat==2 && !p.connected));
                    guest=Connect("Draft guest","join",config,token,18795);
                    yield return Wait(()=>guest.draft!=null);
                    Check(guest.draft?.hand?.revision==g.revision && guest.draft.hand.pack.SequenceEqual(g.pack) && service.LocalDraftHand.waiting,"Reconnect changed hand");
                }
                if(!g.waiting)guest.Send(OnlineProtocol.DraftPick,gc);
                yield return Wait(()=>service.LocalDraftHand.revision>h.revision && guest.draft.hand.revision>g.revision);
                Check(service.LocalDraftHand.revision>h.revision,"Did not pass");
                steps++;
            }
            Check(mixed || steps==(pickTwo ? 24 : 45),"Expected 24 passes");
            Check(hostPicks.OrderBy(k=>k).SequenceEqual(service.LocalSealedPool.opened.OrderBy(k=>k)) &&
                guestPicks.OrderBy(k=>k).SequenceEqual(guest.draft.pool.opened.OrderBy(k=>k)),"Wrong private pool");
            service.SubmitDeck(service.LocalSealedPool.Suggest());
            guest.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=guest.draft.pool.Suggest()});
            service.SetReady(true);
            guest.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
            yield return Wait(()=>guest.lobby.players.Count(p=>p.ready)==2);
            service.RequestStartMatch();
            yield return Wait(()=>service.DuelView?.forge?.players?.Length==2 && guest.view?.forge?.players?.Length==2,65);
            Check(service.IsInMatch && guest.view?.forge?.players?.Length==2,"LAN draft duel failed "+guest.error);
            CheckWorker(guest.view.matchId);
            if(format==LimitedDraft.Omniscience) Check(guest.view.forge.formatId==format && guest.view.forge.players.All(p=>p.handCount==3),"LAN Omniscience opening hand");
            service.Concede();
            yield return VerifyDraftReturn(!pickTwo ? expectedRoom : expectedRoom.Replace("轮抓","Pick 2 轮抓").Replace("混沌Pick","混沌 Pick"));
            yield return Wait(()=>service.HasJoinedLobby && !service.IsInMatch && service.EndReview==null,65);
            service.TryLeaveRoom();
            yield return Wait(()=>!service.IsOnline && !service.IsDisconnecting);
            File.AppendAllText(resultPath,"\nPASS LAN "+scenario+(pickTwo ? " double pick" : " single pick")+", private pools, reconnect, human duel");
        }
        File.AppendAllText(resultPath,"\nPASS");
    }

    private static void VerifyRochester()
    {
        var mixed = new LimitedDraft(LimitedDraft.Rochester,new[]{"DSK","M12","M14"},false,true,new System.Random(212));
        mixed.AdvanceOpenBots(0);
        Check(mixed.View(1).records.Length==1 && !mixed.View(1).waiting,"AI opener did not yield to seat two");
        var sizes=new int[3];
        while(!mixed.Finished) {
            var h=mixed.View(1);
            Check(!h.waiting && h.required<=h.pack.Length && h.required>0,"Blocked by short pack");
            sizes[h.round-1]+=h.required;
            Check(mixed.Pick(1,TakeFirst(h),0),"AI vs guest stalled");
        }
        Check(sizes[0]!=15 && mixed.Pool(0).draftRoundSizes.SequenceEqual(sizes)
            && mixed.Pool(1).draftRoundSizes.SequenceEqual(sizes),"Unbalanced short packs");
        for(int seats=2;seats<=8;seats++)
        foreach (string format in new[]{LimitedDraft.Rochester,LimitedDraft.RochesterCube}) {
            bool duel=seats==2, cube=LimitedDraft.IsCube(format);
            var recipe=cube ? new[]{LimitedDraft.CubeName} : new[]{"M12","M13","M12"};
            var table=new LimitedDraft(format,recipe,false,!cube,new System.Random(731),seats);
            Check(!table.TryResize(1) && !table.TryResize(9),"Accepted invalid seat count");
            Check(table.Seats==seats,"Rochester seats");
            while(!table.Finished) {
                var a=table.View(0);
                var b=table.View(table.GuestSeat);
                Check(a.pack.SequenceEqual(b.pack) && a.waiting!=b.waiting,"Wrong shared pack");
                if(!cube) Check(a.packSet==recipe[a.round-1],"Wrong Rochester series");
                int actor=a.waiting ? table.GuestSeat : 0;
                var choice=TakeFirst(a);
                Check(!table.Pick(table.GuestSeat-actor,choice),"Accepted out-of-turn pick");
                if(a.required==2) Check(!table.Pick(actor,new DraftChoice{id=a.id,revision=a.revision,slots=new[]{0,0}}),"Repeated slot");
                Check(table.Pick(actor,choice) && !table.Pick(actor,choice),"Rochester pick or replay");
                Check(!table.TryResize(duel ? 3 : 2),"Resized after picking");
            }
            var log=table.View(0).records;
            var forward=Enumerable.Range(0,seats);
            var order=Enumerable.Range(0,8).SelectMany(i=>i%2==0 ? forward : forward.Reverse()).Take(15).ToArray();
            Check(log.Length==seats*45,"Wrong Rochester total");
            for(int i=0;i<seats*3;i++) {
                bool reverse=!duel && i/seats==1;
                int first=reverse ? seats-1-i%seats : i%seats;
                Check(log.Where(r=>r.pack==i+1).Select(r=>r.seat).SequenceEqual(
                    order.Select(x=>(first+(reverse ? -x : x)+seats)%seats+1)),"Wrong snake in pack "+(i+1));
            }
            for(int s=0;s<seats;s++) {
                var pool=table.Pool(s);
                Check(pool.draftSeats==seats && pool.HasValidPackList() && pool.draftRoundSizes.SequenceEqual(new[]{15,15,15}) &&
                    pool.opened.OrderBy(x=>x).SequenceEqual(log.Where(r=>r.seat==s+1).Select(r=>r.key).OrderBy(x=>x)),"Rochester pool");
                if(s==0 || s==table.GuestSeat) Check(pool.Accepts(pool.Suggest(),out _),"Rochester deck");
            }
        }
    }

    private static void VerifyPickTwoTable(bool twoHumans)
    {
        var table = new LimitedDraft("draft", new[]{"M12"}, true, twoHumans, new System.Random(731));
        Check(table.Seats == 4 && table.GuestSeat == 2, "Wrong Pick 2 seats");
        var dealt = new List<string>();
        var picked = new List<string>();
        var guestPicked = new List<string>();
        int hands = 0;
        while (!table.Finished) {
            var hand = table.View(0);
            if (hand.step == 1)
                for (int seat = 0; seat < table.Seats; seat++) dealt.AddRange(table.View(seat).pack);
            var incoming = table.View(hand.round == 2 ? 1 : 3).pack.ToList();
            var guest = table.View(table.GuestSeat);
            Check(hand.required == System.Math.Min(2, hand.pack.Length), "Wrong Pick 2 count");
            picked.AddRange(hand.pack.Take(hand.required));
            Check(table.Pick(0, TakeFirst(hand)), "Host pick failed");
            if (twoHumans) {
                Check(table.View(0).waiting && table.View(table.GuestSeat).revision == hand.revision, "Did not wait for guest");
                guestPicked.AddRange(guest.pack.Take(guest.required));
                Check(table.Pick(table.GuestSeat, TakeFirst(guest)), "Guest pick failed");
            }
            if (hand.pack.Length > 2) {
                var next = table.View(0).pack;
                Check(next.Length == incoming.Count - 2 && next.All(k => incoming.Remove(k)), "Wrong Pick 2 pass");
            }
            hands++;
        }
        var pools = Enumerable.Range(0, table.Seats).Select(table.Pool).ToArray();
        Check(hands == 24 && dealt.Count == 180 && pools.All(p => p.opened.Length == 45)
            && dealt.OrderBy(k=>k).SequenceEqual(pools.SelectMany(p=>p.opened).OrderBy(k=>k)), "Lost Pick 2 cards");
        Check(picked.OrderBy(k=>k).SequenceEqual(pools[0].opened.OrderBy(k=>k)) &&
            (!twoHumans || guestPicked.OrderBy(k=>k).SequenceEqual(pools[table.GuestSeat].opened.OrderBy(k=>k))), "Wrong Pick 2 private pool");
    }
}
#endif
