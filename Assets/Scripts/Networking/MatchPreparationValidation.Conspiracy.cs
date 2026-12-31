#if UNITY_EDITOR
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunConspiracyPod(bool seekExtraPack=false,bool seekTrade=false,bool expireTrade=false,string address=null,ushort port=2323,string series=null,bool playToEnd=false)
    {
        if (running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true) return;
        if (address!=null && expireTrade) throw new ArgumentException("Remote clock cannot be forced");
        seekTrade|=expireTrade || address!=null;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Conspiracy private draft test").AddComponent<MatchPreparationValidation>();
        runner.resultPath=address!=null ? $".tools/room-browser/conspiracy-live-{DateTime.UtcNow:yyyyMMdd-HHmmss}.txt" : expireTrade ? ".tools/room-browser/conspiracy-trade-timeout.txt" :
            seekTrade ? ".tools/room-browser/conspiracy-trade-result.txt" : seekExtraPack ? ".tools/room-browser/conspiracy-lore-result.txt" : ".tools/room-browser/conspiracy-pod-result.txt";
        File.WriteAllText(runner.resultPath,"START");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateConspiracyPod(seekExtraPack,seekTrade,expireTrade,address,port,series,playToEnd)));
    }

    private IEnumerator ValidateConspiracyPod(bool seekExtraPack,bool seekTrade,bool expireTrade,string address,ushort port,string series,bool playToEnd)
    {
        bool remote=address!=null;
        if (!remote) port=18871;
        string room=remote ? "qa-cns-"+Guid.NewGuid().ToString("N").Substring(0,8) : "qa-conspiracy";
        var config=new OnlineRoomConfig{draftPod=true,formatId="draft",draftSeats=8,
            requireFullDraft=remote, sealedBoosters=series==null ? new[]{"CNS","CN2","CNS"} : new[]{series,series,series}};
        if (!remote) {
            service=OnlineMatchService.EnsureInstance();
            IsolateMatches();
            Check(service.StartDedicatedServer(port),"test server");
        } else ReportPod($"Public {address}:{port} {room} {string.Join("/",config.sealedBoosters)}");
        var group=new Probe[8];
        for (int i=0;i<group.Length;i++) {
            var p=group[i]=Connect("draft-"+i,i==0 ? "create" : "join",config,port:port,address:address ?? "127.0.0.1",roomId:room,requestReplays:true);
            yield return Wait(()=>p.lobby!=null || p.error!=null,30);
            Check(p.welcome?.supportsDraftAbilities==true && p.lobby?.pod?.seat==i+1,"seat "+i+" "+p.error);
            if (remote || i!=0) continue;
            var legacy=Connect("legacy","join",config,port:port,roomId:room,draftAbilities:false);
            yield return Wait(()=>legacy.error!=null || !legacy.net.IsListening || legacy.welcome!=null,5);
            Check(legacy.welcome==null && legacy.draft==null && p.lobby.players.Count==1 &&
                (legacy.error!=null || !legacy.net.IsListening),"legacy entered");
            legacy.net.Shutdown();
            ReportPod("legacy rejected");
        }
        var registry=remote ? null : (OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",
            System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic).GetValue(service);
        var serverRoom=registry?.Rooms.Single();
        if (!remote && (seekExtraPack || seekTrade)) {
            // Select a reproducible first pack with the requested draft ability.
            for (int seed=1;seed<=128;seed++) {
                var trial=new LimitedDraft("draft",config.sealedBoosters,false,true,new System.Random(seed),8);
                if (!trial.ValidationOriginalPacks().Take(120).Contains(seekTrade ? "CNS/61" : "CNS/62")) continue;
                serverRoom.draft=trial;
                ReportPod((seekTrade ? "Deal Broker" : "Lore Seeker")+" seed "+seed);
                break;
            }
        }
        var source=serverRoom?.draft;
        var original=source?.ValidationOriginalPacks();
        Check(remote || original.Length==360,"unexpected initial pack sizes");
        Table(group[0],"begin");
        yield return Wait(()=>group.All(p=>p.draft?.hand!=null));
        Check(group.All(p=>p.draft?.hand?.draftSeats==8),"not started");
        int steps=0,decisions=0,exchanges=0;
        int[] expectedBids=null;
        int expectedPartner=0;
        while (group.Any(p=>!p.draft.hand.finished) && steps++<500) {
            // Do not burst past the per-client rate limit when all eight seats are bots.
            yield return new WaitForSecondsRealtime(.18f);
            int rev=group[0].draft.hand.revision;
            var phase=group[0].draft.hand;
            if (phase.tradeStage==TradeStage.Offer)
                Check(group.Count(x=>!x.draft.hand.waiting)==7 && group.All(x=>!(x.draft.hand.tradeOffers?.Length>0)
                    && (x.draft.hand.waiting || x.draft.hand.optionKeys.Skip(1).SequenceEqual(x.draft.hand.picked))),"private simultaneous bids");
            if (phase.tradeStage==TradeStage.Select && seekTrade) {
                Check(group.All(x=>expireTrade ? x.draft.hand.tradeOffers.Select(o=>o.seat).SequenceEqual(expectedBids)
                    : x.draft.hand.tradeOffers.Length==7),"published offers");
                expectedPartner=phase.tradeOffers[0].seat;
            }
            if (phase.tradeStage==TradeStage.Result && phase.tradePartner!=0) {
                exchanges++;
                Check(phase.tradePartner==expectedPartner && group.All(x=>x.draft.hand.tradePartner==phase.tradePartner),
                    "different trade results");
            }
            if (expireTrade && phase.tradeStage!=TradeStage.None) {
                var clock=serverRoom.draftClock;
                var active=group.Where(x=>!x.draft.hand.waiting).ToArray();
                int duration=phase.tradeStage==TradeStage.Result ? 30 : 60;
                Check(clock.seconds==duration && active.All(x=>x.draft.hand.pickSeconds==duration && x.draft.hand.remainingMs>0),
                    "trade timer missing");
                if (phase.tradeStage==TradeStage.Offer)
                    expectedBids=active.Skip(2).Select(x=>x.draft.hand.viewerSeat).ToArray();
                for (int i=0;i<active.Length && phase.tradeStage!=TradeStage.Result;i++) {
                    var p=active[i];
                    if (phase.tradeStage==TradeStage.Offer && i==0) continue;
                    var mark=new DraftChoice{id=phase.id,revision=rev,answer=2};
                    p.Send(OnlineProtocol.DraftPreview,mark);
                    if (phase.tradeStage==TradeStage.Offer && i==1)
                        p.Send(OnlineProtocol.DraftPreview,new DraftChoice{id=phase.id,revision=rev,answer=0});
                }
                bool Synced()=>phase.tradeStage==TradeStage.Result || (phase.tradeStage==TradeStage.Offer ?
                    clock.preferred[active[1].draft.hand.viewerSeat-1]?.answer==0 &&
                    expectedBids.All(s=>clock.preferred[s-1]?.answer==2) : clock.preferred[phase.tradeOwner-1]?.answer==2);
                yield return Wait(Synced,5);
                Check(Synced(),"trade previews missing");
                // Advance the authoritative deadline, leaving expiry to the normal server tick.
                clock.deadline=Time.realtimeSinceStartupAsDouble;
                yield return Wait(()=>group.All(p=>p.draft.hand.revision>rev),10);
                Check(group.All(p=>p.draft.hand.revision>rev),"stalled trade timeout");
                ReportPod($"Trade timeout {phase.tradeStage}, {active.Length} simultaneous, {duration}s");
                continue;
            }
            var blindMarks=new System.Collections.Generic.Dictionary<Probe,int[]>();
            foreach (var p in group) {
                var hand=p.draft.hand;
                Check(hand.viewerSeat==p.welcome.seat && hand.revision==rev,"seat/revision");
                if (hand.waiting) {
                    Check(string.IsNullOrEmpty(hand.question) && !(hand.options?.Length>0) &&
                        !(hand.optionKeys?.Length>0),"another seat received options");
                    continue;
                }
                var pick=TakeFirst(hand);
                if (hand.decidingSeat!=0) {
                    decisions++;
                    Check(hand.decidingSeat==hand.viewerSeat && hand.options.Length>0 &&
                        (hand.tradeStage is TradeStage.Offer or TradeStage.Result || group.Count(x=>!x.draft.hand.waiting)==1),
                        "not a private choice");
                    pick.answer=hand.tradeStage!=TradeStage.None ? (seekTrade && hand.options.Length>1 ? 2 : 1) : hand.options.Length;
                } else {
                    if (hand.extraPicks>0) pick.slots=new[]{0,1};
                    if (hand.step==1) pick.slots[0]=hand.pack.Length-1;
                    if (seekTrade && hand.pack.Contains("CNS/61")) {
                        pick.slots=new[]{Array.IndexOf(hand.pack,"CNS/61")};
                    }
                    if (hand.informants>0) pick.watchSeat=hand.viewerSeat%8+1;
                }
                if (remote) {
                    if (hand.decidingSeat!=0) {
                        int add=Array.FindIndex(hand.options,x=>x.StartsWith("M12 "));
                        if (add>0) pick.answer=add+1;
                        ReportPod($"rev {rev} seat {hand.viewerSeat} {hand.question} -> {pick.answer}/{hand.options.Length}");
                    } else {
                        if (hand.randomRemaining>0) {
                            Check(hand.pack.All(string.IsNullOrEmpty) && !hand.canRemoveFaceUp && !hand.canRemoveFaceDown,"blind leak");
                            ReportPod($"rev {rev} seat {hand.viewerSeat} blind {hand.randomRemaining}, {hand.pack.Length} backs");
                        }
                        int slot=new[]{"CN2/39","CNS/62","CNS/61","CNS/58","CN2/60","CNS/57","CNS/59","CNS/64"}
                            .Select(k=>Array.IndexOf(hand.pack,k)).FirstOrDefault(i=>i>=0);
                        pick.slots=Enumerable.Range(0,hand.pack.Length).OrderByDescending(i=>i==slot)
                            .Take(hand.required+(hand.extraPicks>0 ? 1 : 0)).ToArray();
                        if (hand.randomRemaining>0) blindMarks.Add(p,pick.slots);
                        if (hand.extraPicks>0) ReportPod($"seat {hand.viewerSeat} multi {pick.slots.Length}");
                        if ((hand.canRemoveFaceUp || hand.canRemoveFaceDown) && hand.step==6) {
                            pick.removals=new DraftRemoval[pick.slots.Length];
                            pick.removals[0]=hand.canRemoveFaceUp ? DraftRemoval.FaceUp : DraftRemoval.FaceDown;
                            ReportPod($"seat {hand.viewerSeat} {pick.removals[0]} {hand.pack[pick.slots[0]]}");
                        }
                    }
                }
                p.Send(OnlineProtocol.DraftPick,pick);
            }
            yield return Wait(()=>group.All(p=>p.draft.hand.revision>rev),10);
            Check(group.All(p=>p.draft.hand.revision>rev),"round "+rev+" "+string.Join("/",group.Select(p=>p.error)));
            foreach (var p in group) {
                var hand=p.draft.hand;
                if (blindMarks.TryGetValue(p,out var slots))
                    Check(hand.blindRevision==rev && hand.blindSlots.SequenceEqual(slots) && hand.blindCards.Length==slots.Length &&
                        hand.blindCards.All(k=>!string.IsNullOrEmpty(k)),"missing blind result");
                else if (remote) Check(hand.blindRevision!=rev || !(hand.blindCards?.Length>0),"another seat received blind result");
            }
        }
        if (seekTrade) {
            Check(remote || exchanges>0,"no simultaneous trade");
            ReportPod(exchanges==0 ? "Deal Broker: not drawn" : $"Deal Broker: {exchanges} exchanges with {(expireTrade ? 5 : 7)} bids each");
        }
        Check(group.All(p=>p.draft.hand.finished && p.draft.pool.HasValidPackList() &&
            p.draft.pool.draftSetup.seat==p.welcome.seat && p.draft.pool.opened.SequenceEqual(p.draft.hand.picked)),"private pools");
        // Lore Seeker can add a booster, and an all-Agent round can leave cards undrafted.
        // Compare the actual printing multiset on the wire, not just the initial pack count.
        var kept=group.SelectMany(p=>p.draft.pool.opened);
        var removed=group.SelectMany(p=>p.draft.pool.draftSetup.notes.SelectMany(n=>n.removed ?? Array.Empty<string>()));
        var added=source?.ValidationExtraCards() ?? Array.Empty<string>();
        var left=source?.ValidationUnclaimedCards() ?? Array.Empty<string>();
        Check(!seekExtraPack || added.Length>0,"Lore Seeker did not add a pack");
        var received=kept.Concat(removed).Concat(left).OrderBy(k=>k,StringComparer.Ordinal).ToArray();
        if (remote) ReportPod($"8 private pools, {steps} steps, {decisions} decisions, {kept.Count()} kept, {removed.Count()} removed");
        else ReportPod($"8 private pools, {steps} steps, {decisions} decisions, {received.Length} cards including {added.Length} extra, {left.Length} unclaimed");
        Check(remote || original.Concat(added).OrderBy(k=>k,StringComparer.Ordinal).SequenceEqual(received),"lost or duplicated printing");
        var builds=group.Select(p=>p.draft.pool.Suggest()).ToArray();
        int owner=Array.FindLastIndex(builds,d=>d.draftSetup.agendas?.Any(a=>a.names?.Length>0)==true);
        if (owner<0) owner=Array.FindIndex(builds,DraftConspiracies.Enabled);
        Check(owner>=0,"no conspiracy registered");
        for (int i=0;i<group.Length;i++)
            group[i].Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=builds[i]});
        yield return Wait(()=>group.All(p=>p.lobby.players.Count(x=>x.hasDeck)==8),20);
        Check(group.All(p=>p.lobby.players.Count(x=>x.hasDeck)==8),"registration "+string.Join(" ",group.Select(p=>p.error)));
        // Simultaneous offers must not move either player's pool. A late ready
        // sent against the original roster is invalid after accepting a swap.
        var before=group[0].lobby.pod.order;
        Check(before.Length==8 && before.Distinct().Count()==8,"missing draft table order");
        var from=group[before[0]-1];
        var to=group[before[4]-1];
        var third=group[before[1]-1];
        Table(from,"swap",to.welcome.seat);
        Table(third,"swap",to.welcome.seat);
        yield return Wait(()=>to.lobby.pod.swapFrom!=0);
        int proposer=to.lobby.pod.swapFrom;
        Check(proposer==from.welcome.seat || proposer==third.welcome.seat,"conflicting offers");
        int stale=to.lobby.pod.revision;
        Table(to,"accept",proposer);
        to.Send(OnlineProtocol.DraftTable,new DraftTableCommand{action="ready",revision=stale});
        yield return Wait(()=>group.All(p=>p.lobby.pod.order[4]==proposer));
        Check(group.All(p=>p.lobby.pod.order[4]==proposer && p.lobby.players.All(m=>!m.ready)) &&
            (remote || serverRoom.members.Values.All(m=>m.sealedPool.draftSetup.seat==m.seat)),"swap/ready race");
        var order=group[0].lobby.pod.order.ToArray();
        Check(group.All(p=>p.lobby.pod.order.SequenceEqual(order)) && order[Array.IndexOf(before,proposer)]==to.welcome.seat,"inconsistent swap");
        ReportPod("PASS concurrent swap and stale ready");
        foreach(var p in group) {p.error=null; Table(p,"ready");Table(p,"ready");}
        bool Joined(Probe p)=>p.view?.matchId!=null && p.confirmedMatch==p.view.matchId &&
            p.view.forge?.players?.Length==4 && p.lobby.tableSeat>0;
        yield return Wait(()=>group.All(Joined) || group.Any(p=>p.ended!=null || p.error!=null && !p.error.Contains("match-capacity")),80);
        Check(group.All(Joined) && group.Select(p=>p.view.matchId).Distinct().Count()==2,
            "opening "+string.Join("/",group.Select(p=>p.error??p.ended?.reason??p.lobby.tableSeat.ToString())));
        for(int i=0;i<8;i++) {
            var p=group[i];
            var ids=remote ? order.Skip(Array.IndexOf(order,i+1)/4*4).Take(4).ToArray() : serverRoom.pod.Group(i+1);
            Check(p.lobby.tableSeat==Array.IndexOf(ids,i+1)+1 && p.lobby.config.conspiracyTableSize==4 &&
                !p.lobby.config.commanderDraft && p.view.HasValidHash() &&
                ids.All(s=>group[s-1].view.matchId==p.view.matchId) &&
                p.view.forge.players.All(m=>m.life==20 && (m.seat==p.lobby.tableSeat || m.hand.Length==0)),"group "+i);
        }
        if (!remote) foreach(var match in group.Select(p=>p.view.matchId).Distinct()) CheckWorker(match);
        var a=group[owner];
        var b=group.First(p=>p!=a && p.view.matchId==a.view.matchId);
        int index=a.lobby.tableSeat-1;
        var mine=a.view.forge.players[index].commandCards.Where(c=>c.markerKind=="conspiracy").ToArray();
        var theirs=b.view.forge.players[index].commandCards.Where(c=>c.markerKind=="conspiracy").ToArray();
        var selected=builds[owner].draftSetup.agendas;
        Check(selected.Select(x=>x.key).OrderBy(k=>k).SequenceEqual(mine.Select(x=>x.printingKey).OrderBy(k=>k)),
            "registration lost or moved to a different seat");
        Check(mine.Length==theirs.Length && mine.Count(x=>x.faceDown)==selected.Count(x=>x.names.Length>0) &&
            theirs.Where(x=>x.faceDown).All(x=>string.IsNullOrEmpty(x.printingKey) && !(x.namedCards?.Length>0)) &&
            theirs.Count(x=>x.faceDown)==mine.Count(x=>x.faceDown),"private agenda disclosure");
        ReportPod($"SA two 4-player tables, draft seat {owner+1} to seat {index+1}, {mine.Length} conspiracies, {mine.Count(x=>x.faceDown)} hidden");
        var requests=new int[group.Length];
        foreach(var p in group) {
            // Admission notices may arrive before the opening snapshot. Only a
            // confirmed game supersedes a queued-start notification.
            if(p.error?.Contains("match-capacity")==true && Joined(p)) {
                ReportPod($"draft seat {p.welcome.seat} admitted after queue");
                p.error=null;
            }
        }
        if (remote) {
            // Play past the opening prompts in both matches and require all
            // four observers of each table to agree on the same public land.
            bool Played(Probe p)=>p.view.forge.players.Any(m=>m.battlefield.Any(c=>c.land));
            var seen=new long?[group.Length];
            double deadline=Time.realtimeSinceStartupAsDouble+65;
            while (!group.All(Played) && Time.realtimeSinceStartupAsDouble<deadline) {
                foreach (var p in group) {
                    int seat=p.lobby.tableSeat, player=p.welcome.seat-1;
                    var v=p.view.forge;
                    var r=v.request;
                    if (Played(p) || !v.awaitingInput || r==null || seen[player]==r.requestId) continue;
                    Check(r.seat==seat && v.players.All(m=>m.seat==seat || m.hand.Length==0),"private decision");
                    seen[player]=r.requestId;
                    int Find(string key)=>Array.FindIndex(r.options,o=>!o.disabled && o.id==key);
                    int option=Find(r.kind=="InputMulligan" ? "keep" : "ok");
                    if (r.kind=="InputPassPriority" && v.phase=="MAIN1" && v.turnSeat==seat) {
                        var land=v.players.Single(m=>m.seat==seat).hand.FirstOrDefault(c=>c.land && Find("card:"+c.id)>=0);
                        if (land!=null) option=Find("card:"+land.id);
                    }
                    if (Find("submit-order")>=0) option=Find("submit-order");
                    if (Find("confirm-cards")>=0) option=Find("confirm-cards");
                    if (option<0) option=Array.FindIndex(r.options,o=>!o.disabled && !o.selected &&
                        o.id is not ("cancel" or "back" or "undo"));
                    Check(option>=0,"no option "+r.kind);
                    if(r.kind!="InputPassPriority")ReportPod($"opening draft seat {player+1} {r.kind} {r.options[option].id}");
                    SubmitDraftDecision(p,r,option,requests);
                }
                yield return new WaitForSecondsRealtime(.16f);
            }
            Check(group.All(Played) && group.GroupBy(p=>p.view.matchId).All(g=>g.Select(p=>p.view.forge.players
                .First(m=>m.battlefield.Any(c=>c.land)).battlefield.First(c=>c.land).id).Distinct().Count()==1),
                "land sync "+string.Join("/",group.Select(p=>p.rejection ?? p.error)));
            ReportPod("PASS both tables land sync, actions "+string.Join(",",requests));
        }
        if (playToEnd) {
            var games=PlayConspiracyTables(group,requests);
            while(games.MoveNext()) yield return games.Current;
            yield break;
        }
        foreach(var p in group.Where(p=>p.lobby.tableSeat!=1))
            p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=++requests[p.welcome.seat-1],
                action=new GameAction{type=GameActionType.Concede,playerId=p.lobby.tableSeat}});
        yield return Wait(()=>group.All(p=>p.ended!=null),55);
        var downloads=CheckPodDownloads(group);
        while(downloads.MoveNext())yield return downloads.Current;
        Check(group.All(p=>p.ended?.winnerSeat==1 && !p.ended.aborted && p.ended.series.finished &&
            p.ended.finalView.forge.request==null && !p.ended.finalView.forge.awaitingInput &&
            p.ended.finalView.forge.winnerSeats.SequenceEqual(new[]{1}) &&
            p.ended.finalView.HasValidHash()),"result, replay or hash mismatch after concession");
        foreach(var p in group) p.Send<object>(OnlineProtocol.LeaveReview,null);
        yield return Wait(()=>group.All(p=>p.lobby.pod?.history.Length==1));
        Check(group.All(p=>p.lobby.pod?.seat==p.welcome.seat && p.lobby.pod.tables.Length==0 &&
            p.lobby.pod.history.Single().opponents.Length==3),"did not restore draft seats");
        ReportPod("PASS");
    }
    static void SubmitDraftDecision(Probe p,DuelRequest r,int option,int[] requests)
    {
        var action=new GameAction{type=GameActionType.ConfirmChoice,playerId=p.lobby.tableSeat,
            sourceObjectId=r.requestId,optionId=option};
        if(r.options[option].id=="submit-order") {
            action.optionIds=(r.orderedAbilities ?? Array.Empty<DuelStackItem>())
                .Concat(r.options.Where(o=>o.id.StartsWith("order:") && o.ability!=null).Select(o=>o.ability))
                .Select(a=>a.id).ToList();
            Check(action.optionIds.Count>=r.minCount && action.optionIds.Count<=r.maxCount,"incomplete trigger order");
        }
        p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,
            requestId=++requests[p.welcome.seat-1],action=action});
    }

    private IEnumerator CheckPodDownloads(Probe[] group)
    {
        Check(group.All(p=>p.ended?.replayOnDemand==true && !p.replay),"missing replay capability or unsolicited data");
        var tables=group.GroupBy(p=>p.ended.matchId).Select(t=>t.ToArray()).ToArray();
        string other=tables[1][0].ended.matchId;
        tables[0][3].Send(OnlineProtocol.RequestReplay,new OnlineReplayRequest{matchId=other});
        yield return Wait(()=>tables[0][3].deniedReplay==other);
        yield return new WaitForSecondsRealtime(2);
        Check(tables[0][3].deniedReplay==other && group.All(p=>!p.replay),"cross-table request or unsolicited replay");
        ReportPod("PASS cross-table rejection, no automatic download");
        var selected=new HashSet<Probe>();
        for(int i=0;i<tables.Length;i++) {
            var players=tables[i].Take(i+1).ToArray();
            string id=players[0].ended.matchId;
            double start=Time.realtimeSinceStartupAsDouble;
            var copies=new Dictionary<Probe,MemoryStream>();
            var next=new Dictionary<Probe,int>();
            var totals=new Dictionary<Probe,int>();
            var deadlines=new Dictionary<Probe,double>();
            foreach(var p in players) {
                selected.Add(p);
                copies[p]=new MemoryStream();
                next[p]=totals[p]=0;
                deadlines[p]=start+60;
                p.onReplayChunk=chunk=>{
                    Check(chunk.matchId==id && chunk.index==next[p] && chunk.count>chunk.index &&
                        (next[p]==0 || totals[p]==chunk.count) && chunk.bytes?.Length>0,"binary replay order");
                    totals[p]=chunk.count;
                    next[p]++;
                    copies[p].Write(chunk.bytes,0,chunk.bytes.Length);
                    deadlines[p]=Time.realtimeSinceStartupAsDouble+60;
                };
                var request=new OnlineReplayRequest{matchId=id};
                p.Send(OnlineProtocol.RequestReplay,request);
                p.Send(OnlineProtocol.RequestReplay,request);
            }
            while(players.Any(p=>next[p]==0 || next[p]!=totals[p])) {
                foreach(var p in players)if(next[p]==0 || next[p]!=totals[p])
                    Check(!p.dropped && Time.realtimeSinceStartupAsDouble<deadlines[p],"stalled replay "+id+" "+next[p]+"/"+totals[p]);
                yield return null;
            }
            double elapsed=Time.realtimeSinceStartupAsDouble-start;
            byte[] first=copies[players[0]].ToArray();
            foreach(var p in players) {
                Check(copies[p].ToArray().SequenceEqual(first),"different files at same table");
                copies[p].Dispose();
                p.onReplayChunk=_=>p.error="duplicate transfer";
            }
            string path=Path.ChangeExtension(resultPath,id+".mtgbr");
            File.WriteAllBytes(path,first);
            Check(ReplayRepository.Summary(path).matchId==id,"unreadable replay");
            ReportPod($"PASS download {id} clients {players.Length} bytes {first.Length} each chunks {next[players[0]]} seconds {elapsed:F2}");
        }
        yield return new WaitForSecondsRealtime(1);
        Check(group.All(p=>p.replay==selected.Contains(p) && p.error==null && !p.dropped),"unexpected replay recipient");
        ReportPod("PASS 3 requested, 5 skipped");
    }

    // Play only from the acting client's private view. Never inspect a different
    // connection to plan attacks, choose cards or answer a hidden prompt.
    sealed class DraftCombatProbe
    {
        public long? last;
        public int turn=-1, attacks, blocks, spells, maxOpponents, steps;
        readonly HashSet<int> attempted=new();
        readonly HashSet<int> attackers=new();
        public readonly HashSet<int> targets=new();
        int decisions;

        public int Choose(DuelSeatView v)
        {
            var r=v.request;
            var own=v.players.Single(m=>m.seat==r.seat);
            if(turn!=v.turn) {
                turn=v.turn; attempted.Clear(); attackers.Clear(); decisions=0;
            }
            Check(++decisions<140,"decision loop "+r.kind+" "+string.Join(",",r.options.Select(o=>o.id)));
            steps++;
            int Find(string key)=>Array.FindIndex(r.options,o=>!o.disabled && o.id==key);
            int ok=Find("ok");
            if(Find("keep")>=0)return Find("keep");
            if(Find("submit-order")>=0)return Find("submit-order");
            if(Find("confirm-cards")>=0)return Find("confirm-cards");
            if(r.kind=="InputPassPriority" && v.turnSeat==r.seat && v.phase is "MAIN1" or "MAIN2" && v.stackCount==0) {
                foreach(var c in own.hand.Where(c=>c.land || c.creature || c.planeswalker)
                    .OrderByDescending(c=>c.land).ThenByDescending(c=>c.power)) {
                    int play=Find("card:"+c.id);
                    if(play<0 || !attempted.Add(c.id))continue;
                    if(!c.land)spells++;
                    return play;
                }
            }
            if(r.kind=="InputAttack") {
                var offers=r.options.Where(o=>!o.disabled && o.id.StartsWith("attack:") && o.defenderKind=="player").ToArray();
                maxOpponents=Math.Max(maxOpponents,offers.Select(o=>o.defenderId).Distinct().Count());
                foreach(var enemy in v.players.Where(m=>m.seat!=r.seat && !m.eliminated)
                    .OrderBy(m=>m.life).ThenBy(m=>(m.seat-r.seat+4)%4)) {
                    var hit=offers.FirstOrDefault(o=>o.defenderId==enemy.targetId && !attackers.Contains(o.attackerId)
                        && Find("attack-remove:"+o.attackerId)<0);
                    if(hit==null)continue;
                    attackers.Add(hit.attackerId);targets.Add(enemy.seat);attacks++;
                    return Find(hit.id);
                }
                if(ok<0 && Find("attack-all")>=0)return Find("attack-all");
            }
            if(r.kind=="InputBlock" && blocks==0) {
                var block=Array.FindIndex(r.options,o=>!o.disabled && o.id.StartsWith("block:"));
                if(block>=0){blocks++;return block;}
            }
            if(ok>=0)return ok;
            if(r.kind.Contains("PayMana")) {
                foreach(var c in own.battlefield.Where(c=>c.land && !c.tapped))
                    if(Find("card:"+c.id)>=0)return Find("card:"+c.id);
            }
            if(Find("no")>=0)return Find("no");
            int choice=Array.FindIndex(r.options,o=>!o.disabled && !o.selected &&
                o.id is not ("cancel" or "back" or "undo" or "reset-attacks" or "reset-blocks"));
            return choice>=0 ? choice : Array.FindIndex(r.options,o=>!o.disabled);
        }
    }

    private IEnumerator PlayConspiracyTables(Probe[] group,int[] requests)
    {
        var tables=group.GroupBy(p=>p.view.matchId).Select(t=>t.OrderBy(p=>p.lobby.tableSeat).ToArray()).ToArray();
        var bots=group.ToDictionary(p=>p,p=>new DraftCombatProbe());
        var progress=new double[tables.Length];
        var lastTurn=new int[tables.Length];
        double started=Time.realtimeSinceStartupAsDouble;
        for(int i=0;i<tables.Length;i++) {
            progress[i]=started;
            ReportPod($"FFA {i+1}: {tables[i][0].view.matchId}, draft seats "+string.Join(",",tables[i].Select(p=>p.welcome.seat)));
        }
        while(group.Any(p=>p.ended==null)) {
            double now=Time.realtimeSinceStartupAsDouble;
            Check(now-started<1800,"full game deadline");
            for(int i=0;i<tables.Length;i++) {
                var table=tables[i];
                if(table.All(p=>p.ended!=null))continue;
                foreach(var p in table) {
                    Check(!p.dropped && p.error==null && p.rejection==null,$"table {i+1}: "+(p.error??p.rejection??p.reason));
                    if(p.ended!=null)continue;
                    int seat=Array.IndexOf(table,p)+1;
                    var v=p.view.forge;
                    var r=v.request;
                    var bot=bots[p];
                    if(!v.awaitingInput || r==null || bot.last==r.requestId)continue;
                    Check(r.seat==seat && !v.twoHeadedGiant && v.players.Length==4 &&
                        v.players.All(m=>m.seat==seat || m.hand.Length==0),"FFA seat or privacy");
                    bot.last=r.requestId;
                    if(lastTurn[i]!=v.turn) {
                        lastTurn[i]=v.turn;
                        ReportPod($"FFA {i+1} turn {v.turn} seat {v.turnSeat} life "+string.Join("/",v.players.Select(m=>m.eliminated?"out":m.life.ToString()))+
                            " creatures "+string.Join("/",v.players.Select(m=>m.battlefield.Count(c=>c.creature))));
                    }
                    int option=bot.Choose(v);
                    Check(option>=0,"missing choice "+r.kind);
                    if(r.kind!="InputPassPriority" || r.options[option].id!="ok")
                        ReportPod($"{i+1}.{seat} t{v.turn} {r.kind} {r.options[option].id}");
                    SubmitDraftDecision(p,r,option,requests);
                    progress[i]=now;
                }
                Check(now-progress[i]<75,"no response table "+(i+1)+" "+string.Join("/",table.Select(p=>p.view.forge.request?.kind)));
            }
            yield return null;
        }
        var downloads=CheckPodDownloads(group);
        while(downloads.MoveNext())yield return downloads.Current;
        foreach(var table in tables) {
            int win=table[0].ended.winnerSeat;
            var stats=table.Select(p=>bots[p]).ToArray();
            ReportPod($"FFA {table[0].ended.matchId} winner {win}, turns {table[0].ended.finalView?.forge.turn}, "+
                $"actions {stats.Sum(s=>s.steps)}, spells selected {stats.Sum(s=>s.spells)}, attacks {stats.Sum(s=>s.attacks)}, "+
                $"blocks {stats.Sum(s=>s.blocks)}, max defenders {stats.Max(s=>s.maxOpponents)}, targets "+string.Join("/",stats.Select(s=>string.Join(",",s.targets))));
            Check(win>=1 && win<=4 && table.All(p=>p.ended.matchId==p.view.matchId &&
                p.ended.winnerSeat==win && !p.ended.aborted && p.ended.series.finished &&
                p.ended.finalView.forge.request==null && !p.ended.finalView.forge.awaitingInput &&
                p.ended.finalView.forge.winnerSeats.SequenceEqual(new[]{win}) &&
                p.ended.finalView.HasValidHash()),"FFA final view or replay");
        }
        foreach(var p in group)p.Send<object>(OnlineProtocol.LeaveReview,null);
        yield return Wait(()=>group.All(p=>p.lobby.pod?.history.Length==1),30);
        foreach(var table in tables)foreach(var p in table) {
            var pod=p.lobby.pod;
            int outcome=table[p.ended.winnerSeat-1]==p?1:-1;
            Check(pod?.seat==p.welcome.seat && pod.tables.Length==0 && pod.history.Length==1 &&
                pod.history[0].outcome==outcome && pod.history[0].opponents.OrderBy(s=>s)
                .SequenceEqual(table.Where(x=>x!=p).Select(x=>x.welcome.seat).OrderBy(s=>s)),"FFA draft history");
        }
        ReportPod("PASS natural finish, all replay chunks, winners and draft seats");
    }
}
#endif
