using System;
using System.Linq;
using UnityEngine;

public sealed partial class BattlefieldController
{
    private static DuelCardView[] AnonymousHand(DuelPlayerView player)=>Enumerable.Range(0,Math.Max(0,player.handCount))
        .Select(i=>new DuelCardView{id=-100000-player.seat*1000-i,ownerSeat=player.seat,faceDown=true,zone="Hand",name="Face-down card"}).ToArray();
    private DuelCardView[] OtherHandCards(DuelPlayerView player)
    {
        var known=VisibleHand(player).Where(c=>c!=null&&!c.faceDown&&!string.IsNullOrEmpty(c.name))
            .GroupBy(c=>c.id).Select(g=>g.First()).Take(Math.Max(0,player.handCount)).ToArray();
        // Anonymous backs contain no opponent hand identities or submit listeners.
        var hidden=Enumerable.Range(known.Length,Math.Max(0,player.handCount-known.Length))
            .Select(i=>new DuelCardView{id=-1-i,faceDown=true,zone="Hand",name="Face-down card"});
        return known.Concat(hidden).ToArray();
    }

    private void PresentOtherHand(DuelPlayerView player)
    {
        var cards=OtherHandCards(player);
        // The redesign adds sources in PresentRedesignSources for either fan.
        if(!IsRedesignLayout)cards=cards.Concat((player.publicPlayableExile??Array.Empty<DuelCardView>())
            .Where(c=>c!=null&&!c.faceDown&&!string.IsNullOrEmpty(c.name)).GroupBy(c=>c.id).Select(g=>g.First())).ToArray();
        LayoutPlayableHand(otherHand,cards,opponentFan);
    }
}
