#if UNITY_EDITOR
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    // Four independent transports. Only connect to an explicitly supplied test endpoint.
    public static string RunArchenemy(string address, ushort port, int boss)
    {
        Check(Application.isPlaying && !running && boss >= 1 && boss <= 4, "Invalid Archenemy test state");
        string room = "qa-" + Guid.NewGuid().ToString("N").Substring(0,12);
        Directory.CreateDirectory(".tools/room-browser");
        var runner = new GameObject("ArchenemyNetworkValidation").AddComponent<MatchPreparationValidation>();
        DontDestroyOnLoad(runner);
        runner.resultPath = ".tools/room-browser/" + room + ".txt";
        File.WriteAllText(runner.resultPath, $"RUNNING room={room} boss={boss}");
        running = true;
        runner.StartCoroutine(runner.Guard(runner.ValidateArchenemy(address,port,boss,room)));
        return runner.resultPath;
    }

    IEnumerator ValidateArchenemy(string address, ushort port, int boss, string room)
    {
        var table = new SaTableSetup(4);
        string[] names = { "Dark Wings Bring Your Downfall", "Evil Comes to Fruition", "I Delight in Your Convulsions",
            "I Know All, I See All", "My Wealth Will Bury You", "Nothing Can Stop Me Now",
            "Plots That Span Centuries", "Roots of All Evil", "The Iron Guardian Stirs", "The Very Soil Shall Shake" };
        foreach (var name in names.Concat(names))
            table.seats[boss-1].Add((SaTableSetup.ByName[name],Array.Empty<string>()));
        var config = new OnlineRoomConfig { formatId="commander", startingLife=40, bestOf=1, publicTable=SaRoomTable.Encode(table) };
        var deck = new DeckDefinition { name="QA", format="commander",
            commanders={new DeckEntry{setCode="CHK",collectorNumber="19",count=1}},
            cards={new DeckEntry{setCode="10E",collectorNumber="364",count=99}} };
        bool Failed() => probes.Any(p => p.error!=null || p.rejection!=null || p.ended?.aborted==true);
        string Errors() => string.Join(" / ", probes.Select(p=>p.error ?? p.rejection ?? p.ended?.reason ?? "-"));
        void Log(string text) => File.AppendAllText(resultPath,"\n"+text);
        for (int seat=1; seat<=4; seat++)
        {
            var client = Connect("QA Hero "+seat,seat==1?"create":"join",config,port:port,address:address,roomId:room);
            yield return Wait(()=>client.welcome!=null || Failed(),30);
            Check(!Failed() && client.welcome?.seat==seat,"Join "+seat+" "+Errors());
        }
        var host = probes[0];
        foreach (var p in probes) p.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
        yield return Wait(()=>Failed() || host.lobby?.players.Count(p=>p.hasDeck)==4,90);
        Check(!Failed() && host.lobby?.players.Count(p=>p.hasDeck)==4,"Decks "+Errors());
        foreach (var p in probes) p.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
        yield return Wait(()=>Failed() || host.lobby?.players.Count(p=>p.ready)==4);
        Check(!Failed() && host.lobby?.players.Count(p=>p.ready)==4,"Ready "+Errors());
        host.Send(OnlineProtocol.RequestStartMatch,new OnlineReadyMessage());
        bool Synced() => probes.All(p=>p.view?.forge?.players?.Length==4 && p.confirmedMatch==p.view.matchId
            && p.view.appliedSequence==host.view.appliedSequence) && probes.Count(p=>p.view.forge.awaitingInput)==1;
        yield return Wait(()=>Failed() || Synced(),90);
        Check(!Failed() && Synced(),"Start "+Errors());
        Log("match="+host.view.matchId);
        var ids = new long[4];
        foreach (var action in ArchenemySteps(boss))
        {
            var v = HeroActor();
            var req = v.request;
            long seq = host.view.appliedSequence;
            bool teamVote = action.type==GameActionType.SetHeroStepVote && action.playerId!=v.seat;
            bool finish = action.type==GameActionType.Concede && action.playerId==boss;
            string key = action.type==GameActionType.ConfirmChoice ? req.options[action.optionId].id : action.type+" "+action.value;
            Log($"{seq} turn={v.turn} {v.phase} actor={v.seat} priority={v.prioritySeat} stack={v.stackCount} ballots={v.heroVotes}/{v.heroVoters} w={v.heroVoteWindow} #{action.playerId} {key}");
            probes[action.playerId-1].Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{
                matchId=host.view.matchId,requestId=++ids[action.playerId-1],action=action});
            bool Done()
            {
                if (finish) return probes.All(p=>p.ended!=null);
                if (!Synced() || host.view.appliedSequence<=seq) return false;
                var current = HeroActor();
                return teamVote || current.request.requestId!=req.requestId || current.seat!=v.seat;
            }
            yield return Wait(()=>Failed() || Done(),20);
            Check(!Failed() && Done(),"Action "+key+" "+Errors()+" states "+string.Join("/",probes.Select(p=>
                p.view.appliedSequence+"-"+p.view.forge.request?.requestId+"-"+p.view.forge.heroVotes)));
        }
        Check(probes.All(p=>p.ended!=null && !p.ended.aborted && p.ended.matchId==host.view.matchId
            && p.ended.winnerSeat!=boss && p.ended.winnerSeat==host.ended.winnerSeat),"Results "+Errors());
        Log($"PASS actions={ids.Sum()} deltas={probes.Sum(p=>p.patches)} winner={host.ended.winnerSeat}");
    }

    DuelSeatView HeroActor()
    {
        var v = probes.Single(p=>p.view.forge.awaitingInput).view.forge;
        Check(v.request!=null && v.seat==v.request.seat && probes.All(p=>{
            var f = p.view.forge;
            return f.turn==v.turn && f.phase==v.phase && f.prioritySeat==v.prioritySeat && f.stackCount==v.stackCount
                && f.heroVoteWindow==v.heroVoteWindow && f.heroVoters==v.heroVoters && f.heroVotes==v.heroVotes;
        }),"Divergent hero projections");
        return v;
    }

    IEnumerable<GameAction> ArchenemySteps(int boss)
    {
        int Bit(int s) => 1 << (s-1);
        int Next(int s) => s%4+1;
        int live = 15 ^ Bit(boss);
        GameAction Vote(int s,int value=1) => new GameAction { type=GameActionType.SetHeroStepVote,
            sourceObjectId=HeroActor().heroVoteWindow,playerId=s,value=value };
        GameAction Leave(int s) => new GameAction { type=GameActionType.Concede,playerId=s };
        GameAction Choose(string key)
        {
            var v = HeroActor();
            var options = v.request.options;
            int index = Array.FindIndex(options,o=>!o.disabled && o.id==key);
            Check(index>=0,v.phase+" "+v.request.kind+" missing "+key+" "+string.Join(",",options.Select(o=>o.id)));
            return new GameAction {type=GameActionType.ConfirmChoice, playerId=v.seat,
                sourceObjectId=v.request.requestId, optionId=index};
        }
        IEnumerable<GameAction> EndStep()
        {
            var v = HeroActor();
            Check(v.heroVoters==live && v.heroVotes==0 && v.heroVoteWindow>0,"Fresh window "+v.phase);
            foreach (int seat in Enumerable.Range(1,4).Where(i=>i!=boss && i!=v.seat))
            {
                yield return Vote(seat);
                Check(HeroActor().seat==v.seat && (HeroActor().heroVotes & Bit(seat))!=0,"Off-turn vote");
            }
            yield return Vote(v.seat);
            Check(HeroActor().seat==boss && HeroActor().heroVotes==live,"Boss response");
            yield return Choose("ok");
        }
        for (int step=0; step<100; step++)
        {
            var v = HeroActor();
            if (v.heroVoteWindow>0 && v.phase=="MAIN1") break;
            if (v.heroVoteWindow>0)
            {
                foreach (var a in EndStep()) yield return a;
                continue;
            }
            var options = v.request.options;
            string key = options.FirstOrDefault(o=>!o.disabled && o.id is "keep" or "ok")?.id;
            if (key==null && v.request.kind=="InputSelectCardsFromList")
                key=options.First(o=>!o.disabled && !o.selected && o.id.StartsWith("card:")).id;
            yield return Choose(key);
        }
        int first=HeroActor().seat, second=Next(first), third=Next(second);
        if (second==boss) second=Next(second);
        third=Next(second);
        if (third==boss) third=Next(third);
        int window=HeroActor().heroVoteWindow;
        Check(window>0 && first!=boss && HeroActor().archenemySeat==boss && HeroActor().turn==2,"Heroes main");
        foreach (int seat in new[]{second,third,first,second,third,first})
        {
            yield return Choose("ok");
            var v=HeroActor();
            Check(v.phase=="MAIN1" && v.heroVoteWindow==window && v.seat==seat && v.heroVotes==0,"Pass loop "+seat);
        }
        yield return Vote(first);
        Check(HeroActor().seat==second && HeroActor().heroVotes==Bit(first),"Skip finished hero");
        yield return Choose("card:"+HeroActor().players[second-1].hand[0].id);
        Check(HeroActor().heroVotes==Bit(first) && HeroActor().players[second-1].battlefield.Any(c=>c.land),"Land and vote");
        yield return Choose("card:"+HeroActor().players[second-1].commanders[0].id);
        int response=second;
        for(int i=0;i<4;i++)
        {
            var v=HeroActor();
            Check(v.stackCount==1 && v.seat==response && v.heroVoteWindow==0,"Stack response "+response);
            yield return Choose("ok");
            response=Next(response);
        }
        Check(HeroActor().seat==second && HeroActor().heroVotes==Bit(first) && HeroActor().stackCount==0,"Resume after stack");
        yield return Choose("ok");
        Check(HeroActor().seat==third,"Third hero");
        yield return Vote(first,0);
        Check(HeroActor().seat==third && HeroActor().heroVotes==0,"Cancel without stealing priority");
        yield return Choose("ok");
        Check(HeroActor().seat==first,"Priority restored");
        yield return Choose("card:"+HeroActor().players[first-1].hand[0].id);
        Check(HeroActor().players[first-1].battlefield.Any(c=>c.land),"Restored land play");
        yield return Choose("ok");
        yield return Choose("ok");
        Check(HeroActor().seat==third,"Last hero");
        foreach (var a in EndStep()) yield return a;
        Check(HeroActor().phase=="COMBAT_BEGIN" && HeroActor().heroVotes==0 && HeroActor().heroVoteWindow>window,"Reset at combat");
        yield return Vote(second);
        yield return Leave(third);
        live ^= Bit(third);
        Check(HeroActor().heroVoters==live && HeroActor().heroVotes==Bit(second) && HeroActor().seat==first,"Survivors");
        yield return Choose("ok");
        Check(HeroActor().seat==first && HeroActor().phase=="COMBAT_BEGIN","Lone pending hero");
        yield return Vote(first);
        Check(HeroActor().seat==boss && HeroActor().heroVotes==live,"Surviving heroes confirmed");
        yield return Leave(boss);
    }
}
#endif
