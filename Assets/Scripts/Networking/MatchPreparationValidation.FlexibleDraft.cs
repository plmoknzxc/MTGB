#if UNITY_EDITOR
using System.Collections.Generic;
using System.Linq;

public sealed partial class MatchPreparationValidation
{
    // Exercise the local and server draft paths without opening a scene or starting a worker.
    public static string VerifyFlexibleDraft()
    {
        int pods=0, packs=0, cards=0;
        foreach (string format in new[]{"draft","cube",LimitedDraft.Omniscience})
        foreach (int seats in Enumerable.Range(4,5))
        foreach (bool server in new[]{false,true}) {
            string label=$"{format} seats={seats} server={server}: ";
            string[] recipe={format=="cube" ? "MTGO Vintage Cube 2026-10" : "M12"};
            var table=new LimitedDraft(format,recipe,false,server,new System.Random(731+seats),seats);
            Check(table.Seats==seats && table.GuestSeat==seats/2,label+"initial seats");
            int other=seats==4 ? 8 : 4;
            if(server) {
                var original=table.View(0);
                Check(!table.TryResize(3) && !table.TryResize(9) && table.TryResize(other) &&
                    table.Seats==other && table.TryResize(seats) && table.Seats==seats &&
                    table.View(0).pack.SequenceEqual(original.pack),label+"resize or opener");
                table.SetParticipants(new[]{0,seats-1});
                Check(!table.Pick(0,TakeFirst(original)),label+"stale pick accepted");
            }
            Check(!table.TryResize(other),label+"resized locked table");
            var opened=new List<string>();
            int steps=0;
            while(!table.Finished) {
                var hand=table.View(0);
                Check(++steps<=45 && hand.draftSeats==seats && hand.required==1,label+"pick count");
                if(hand.step==1) {
                    for(int seat=0;seat<seats;seat++) {
                        var pack=table.View(seat).pack;
                        Check(pack.Length==15,label+"pack size");
                        opened.AddRange(pack);
                        packs++;
                    }
                }
                var incoming=table.View(hand.round==2 ? 1 : seats-1).pack.ToList();
                Check(table.Pick(0,TakeFirst(hand)),label+"host pick");
                if(server) {
                    Check(table.View(0).waiting && table.Pick(seats-1,TakeFirst(table.View(seats-1))),
                        label+"wait for last human");
                }
                if(hand.pack.Length>1) {
                    var next=table.View(0).pack;
                    Check(next.Length==incoming.Count-1 && next.All(k=>incoming.Remove(k)),label+"pass direction");
                }
            }
            var pools=Enumerable.Range(0,seats).Select(table.Pool).ToArray();
            Check(steps==45 && opened.Count==45*seats &&
                opened.OrderBy(k=>k).SequenceEqual(pools.SelectMany(p=>p.opened).OrderBy(k=>k)),
                label+"lost or duplicated printings");
            var decks=pools.Select(p=>p.Suggest()).ToArray();
            for(int i=0;i<seats;i++) {
                var pool=pools[i];
                Check(pool.draftSeats==seats && pool.draftRoundSizes.SequenceEqual(new[]{15,15,15}) &&
                    pool.HasValidPackList() && pool.Accepts(decks[i],out _),label+"registration "+i);
            }
            var config=new OnlineRoomConfig {
                formatId=format, draftSeats=seats, sealedBoosters=recipe, firstPlayerSeat=1,
                minimumMainDeckSize=SealedPool.Minimum, maximumSideboardSize=OnlineMessageGuard.MaxDeckCards
            };
            int guest=server ? seats-1 : table.GuestSeat;
            bool CanStart()=>OnlineMatchService.CanStartSaDuel(config,decks[0],decks[guest],pools[0],pools[guest]);
            Check(CanStart(),label+"SA admission");
            config.draftSeats=other;
            Check(!CanStart(),label+"accepted wrong table size");
            cards+=opened.Count;
            pods++;
        }
        var fixedTable=new LimitedDraft("draft",new[]{"M12"},true,true,new System.Random(731),8);
        Check(fixedTable.Seats==4 && !fixedTable.TryResize(5),"Pick 2 must stay at four seats");
        VerifyPickTwoTable(false);
        VerifyPickTwoTable(true);
        return $"PASS flexible draft: {pods} pods, {packs} packs, {cards} cards, SA admission + fixed Pick 2";
    }
}
#endif
