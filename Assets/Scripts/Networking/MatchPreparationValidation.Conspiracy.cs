#if UNITY_EDITOR
using System;
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunConspiracyPod(bool seekExtraPack=false,bool seekTrade=false,bool expireTrade=false,string address=null,ushort port=2323,string series=null)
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
        runner.StartCoroutine(runner.Guard(runner.ValidateConspiracyPod(seekExtraPack,seekTrade,expireTrade,address,port,series)));
    }

    private IEnumerator ValidateConspiracyPod(bool seekExtraPack,bool seekTrade,bool expireTrade,string address,ushort port,string series)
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
            var p=group[i]=Connect("draft-"+i,i==0 ? "create" : "join",config,port:port,address:address ?? "127.0.0.1",roomId:room);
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
                    if (option<0) option=Array.FindIndex(r.options,o=>!o.disabled && !o.selected &&
                        o.id is not ("cancel" or "back" or "undo"));
                    Check(option>=0,"no option "+r.kind);
                    p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,
                        requestId=++requests[player],action=new GameAction{type=GameActionType.ConfirmChoice,
                        playerId=seat,sourceObjectId=r.requestId,optionId=option}});
                }
                yield return new WaitForSecondsRealtime(.16f);
            }
            Check(group.All(Played) && group.GroupBy(p=>p.view.matchId).All(g=>g.Select(p=>p.view.forge.players
                .First(m=>m.battlefield.Any(c=>c.land)).battlefield.First(c=>c.land).id).Distinct().Count()==1),
                "land sync "+string.Join("/",group.Select(p=>p.rejection ?? p.error)));
            ReportPod("PASS both tables land sync, actions "+string.Join(",",requests));
        }
        foreach(var p in group.Where(p=>p.lobby.tableSeat!=1))
            p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=++requests[p.welcome.seat-1],
                action=new GameAction{type=GameActionType.Concede,playerId=p.lobby.tableSeat}});
        yield return Wait(()=>group.All(p=>p.ended!=null && p.replay),55);
        Check(group.All(p=>p.replay && p.ended?.winnerSeat==1 && !p.ended.aborted && p.ended.series.finished &&
            p.ended.finalView.forge.request==null && !p.ended.finalView.forge.awaitingInput &&
            p.ended.finalView.forge.winnerSeats.SequenceEqual(new[]{1}) &&
            p.ended.finalView.HasValidHash()),"result, replay or hash mismatch after concession");
        foreach(var p in group) p.Send<object>(OnlineProtocol.LeaveReview,null);
        yield return Wait(()=>group.All(p=>p.lobby.pod?.history.Length==1));
        Check(group.All(p=>p.lobby.pod?.seat==p.welcome.seat && p.lobby.pod.tables.Length==0 &&
            p.lobby.pod.history.Single().opponents.Length==3),"did not restore draft seats");
        ReportPod("PASS");
    }
}
#endif
