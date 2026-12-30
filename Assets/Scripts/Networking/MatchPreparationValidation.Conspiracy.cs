#if UNITY_EDITOR
using System;
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunConspiracyPod(bool seekExtraPack=false)
    {
        if (running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true) return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Conspiracy private draft test").AddComponent<MatchPreparationValidation>();
        runner.resultPath=seekExtraPack ? ".tools/room-browser/conspiracy-lore-result.txt" : ".tools/room-browser/conspiracy-pod-result.txt";
        File.WriteAllText(runner.resultPath,"START");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateConspiracyPod(seekExtraPack)));
    }

    private IEnumerator ValidateConspiracyPod(bool seekExtraPack)
    {
        const ushort port=18871;
        const string room="qa-conspiracy";
        var config=new OnlineRoomConfig{draftPod=true,formatId="draft",draftSeats=8,
            sealedBoosters=new[]{"CNS","CN2","CNS"}};
        service=OnlineMatchService.EnsureInstance();
        IsolateMatches();
        Check(service.StartDedicatedServer(port),"test server");
        var group=new Probe[8];
        for (int i=0;i<group.Length;i++) {
            var p=group[i]=Connect("draft-"+i,i==0 ? "create" : "join",config,port:port,roomId:room);
            yield return Wait(()=>p.lobby!=null || p.error!=null,30);
            Check(p.welcome?.supportsDraftAbilities==true && p.lobby?.pod?.seat==i+1,"seat "+i+" "+p.error);
            if (i!=0) continue;
            var legacy=Connect("legacy","join",config,port:port,roomId:room,draftAbilities:false);
            yield return Wait(()=>legacy.error!=null || !legacy.net.IsListening || legacy.welcome!=null,5);
            Check(legacy.welcome==null && legacy.draft==null && p.lobby.players.Count==1 &&
                (legacy.error!=null || !legacy.net.IsListening),"legacy entered");
            legacy.net.Shutdown();
            ReportPod("legacy rejected");
        }
        var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",
            System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic).GetValue(service);
        var serverRoom=registry.Rooms.Single();
        if (seekExtraPack) {
            // Use the real product generator. Select a reproducible first pack with Lore Seeker.
            for (int seed=1;seed<=128;seed++) {
                var trial=new LimitedDraft("draft",config.sealedBoosters,false,true,new System.Random(seed),8);
                if (!trial.ValidationOriginalPacks().Take(120).Contains("CNS/62")) continue;
                serverRoom.draft=trial;
                ReportPod("Lore Seeker seed "+seed);
                break;
            }
        }
        var source=serverRoom.draft;
        var original=source.ValidationOriginalPacks();
        Check(original.Length==360,"unexpected initial pack sizes");
        Table(group[0],"begin");
        yield return Wait(()=>group.All(p=>p.draft?.hand!=null));
        Check(group.All(p=>p.draft?.hand?.draftSeats==8),"not started");
        int steps=0,decisions=0;
        while (group.Any(p=>!p.draft.hand.finished) && steps++<500) {
            // Do not burst past the per-client rate limit when all eight seats are bots.
            yield return new WaitForSecondsRealtime(.18f);
            int rev=group[0].draft.hand.revision;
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
                    Check(hand.decidingSeat==hand.viewerSeat && hand.options.Length>0 && group.Count(x=>!x.draft.hand.waiting)==1,
                        "not a private choice");
                    pick.answer=hand.question.StartsWith("交易掮客") ? 1 : hand.options.Length;
                } else {
                    if (hand.extraPicks>0) pick.slots=new[]{0,1};
                    if (hand.step==1) pick.slots[0]=hand.pack.Length-1;
                    if (hand.informants>0) pick.watchSeat=hand.viewerSeat%8+1;
                }
                p.Send(OnlineProtocol.DraftPick,pick);
            }
            yield return Wait(()=>group.All(p=>p.draft.hand.revision>rev),10);
            Check(group.All(p=>p.draft.hand.revision>rev),"round "+rev+" "+group[0].error);
        }
        Check(group.All(p=>p.draft.hand.finished && p.draft.pool.HasValidPackList() &&
            p.draft.pool.draftSetup.seat==p.welcome.seat && p.draft.pool.opened.SequenceEqual(p.draft.hand.picked)),"private pools");
        // Lore Seeker can add a booster, and an all-Agent round can leave cards undrafted.
        // Compare the actual printing multiset on the wire, not just the initial pack count.
        var kept=group.SelectMany(p=>p.draft.pool.opened);
        var removed=group.SelectMany(p=>p.draft.pool.draftSetup.notes.SelectMany(n=>n.removed ?? Array.Empty<string>()));
        var added=source.ValidationExtraCards();
        var left=source.ValidationUnclaimedCards();
        Check(!seekExtraPack || added.Length>0,"Lore Seeker did not add a pack");
        var received=kept.Concat(removed).Concat(left).OrderBy(k=>k,StringComparer.Ordinal).ToArray();
        ReportPod($"8 private pools, {steps} steps, {decisions} decisions, {received.Length} cards including {added.Length} extra, {left.Length} unclaimed");
        Check(original.Concat(added).OrderBy(k=>k,StringComparer.Ordinal).SequenceEqual(received),"lost or duplicated printing");
        var builds=group.Select(p=>p.draft.pool.Suggest()).ToArray();
        int owner=Array.FindLastIndex(builds,d=>d.draftSetup.agendas?.Any(a=>a.names?.Length>0)==true);
        if (owner<0) owner=Array.FindIndex(builds,DraftConspiracies.Enabled);
        Check(owner>=0,"no conspiracy registered");
        for (int i=0;i<group.Length;i++)
            group[i].Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=builds[i]});
        yield return Wait(()=>group.All(p=>p.lobby.players.Count(x=>x.hasDeck)==8),20);
        Check(group.All(p=>p.lobby.players.Count(x=>x.hasDeck)==8),"registration "+string.Join(" ",group.Select(p=>p.error)));
        var a=group[owner];
        var b=group[(owner+1)%8];
        Table(a,"create");
        yield return Wait(()=>b.lobby.pod.tables.Length==1);
        Table(b,"join",b.lobby.pod.tables.Single().id);
        yield return Wait(()=>a.view?.forge?.players?.Length==2 && b.view?.forge?.players?.Length==2,45);
        Check(a.view?.matchId!=null && a.view.matchId==b.view?.matchId,"no match "+a.error+" "+b.error);
        CheckWorker(a.view.matchId);
        var mine=a.view.forge.players[0].commandCards.Where(c=>c.markerKind=="conspiracy").ToArray();
        var theirs=b.view.forge.players[0].commandCards.Where(c=>c.markerKind=="conspiracy").ToArray();
        var selected=builds[owner].draftSetup.agendas;
        Check(selected.Select(x=>x.key).OrderBy(k=>k).SequenceEqual(mine.Select(x=>x.printingKey).OrderBy(k=>k)),
            "registration lost or moved to a different seat");
        Check(mine.Length==theirs.Length && mine.Count(x=>x.faceDown)==selected.Count(x=>x.names.Length>0) &&
            theirs.Where(x=>x.faceDown).All(x=>string.IsNullOrEmpty(x.printingKey) && !(x.namedCards?.Length>0)) &&
            theirs.Count(x=>x.faceDown)==mine.Count(x=>x.faceDown),"private agenda disclosure");
        ReportPod($"SA opening, draft seat {owner+1} to duel seat 1, {mine.Length} conspiracies, {mine.Count(x=>x.faceDown)} hidden");
        ReportPod($"Opening decision {a.view.forge.request?.kind ?? b.view.forge.request?.kind}");
        b.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=b.view.matchId,requestId=1,
            action=new GameAction{type=GameActionType.Concede,playerId=2}});
        yield return Wait(()=>a.ended!=null && b.ended!=null,40);
        Check(a.ended?.winnerSeat==1 && b.ended?.winnerSeat==1,$"duel result winners={a.ended?.winnerSeat}/{b.ended?.winnerSeat}, net={a.net.IsConnectedClient}/{b.net.IsConnectedClient}, table={a.lobby.tableSeat}/{b.lobby.tableSeat}, seq={a.view.appliedSequence}/{b.view.appliedSequence}, errors={a.error} {b.error} {b.rejection}");
        yield return Wait(()=>a.replay && b.replay,15);
        Check(new[]{a,b}.All(p=>p.replay && !p.ended.aborted && p.ended.series.finished &&
            p.ended.finalView.forge.request==null && !p.ended.finalView.forge.awaitingInput &&
            p.ended.finalView.forge.winnerSeats.SequenceEqual(new[]{1}) &&
            p.ended.finalView.HasValidHash()),"pending choice, result, replay or hash mismatch after concession");
        a.Send<object>(OnlineProtocol.LeaveReview,null);
        b.Send<object>(OnlineProtocol.LeaveReview,null);
        yield return Wait(()=>a.lobby.pod?.seat==owner+1 && a.lobby.pod.tables.Length==0);
        Check(a.lobby.pod?.wins==1 && a.lobby.pod.seat==owner+1,"did not restore draft seat");
        ReportPod("PASS");
    }
}
#endif
