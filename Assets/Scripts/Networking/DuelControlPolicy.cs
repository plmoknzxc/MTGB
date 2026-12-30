using System;

public enum DuelControlMode { On, Auto, Off }

/// <summary>Only proposes options already offered by the authoritative engine.</summary>
public static class DuelControlPolicy
{
    public static int AutomaticOption(DuelSeatView view, int seat, DuelControlMode mode, bool paymentAttempted)
    {
        if(mode==DuelControlMode.On || view?.awaitingInput!=true || view.request==null || view.request.seat!=seat)return -1;
        var request=view.request;
        // Casting automation never commits a payment. The explicit action
        // button starts native payment, in every priority-control mode.
        if(request.kind!="InputPassPriority")return -1;
        if(view.heroVoteWindow > 0 && (view.heroVoters & (1 << (seat - 1))) != 0)return -1;
        int ok=Array.FindIndex(request.options??Array.Empty<DuelOption>(),o=>o!=null&&o.id=="ok"&&!o.disabled);
        if(ok<0)return -1;
        int playerSeat=request.playerSeat>0?request.playerSeat:seat;
        // The first main phase remains an explicit stop. End the second only
        // when the engine offers no non-mana action, including in skip mode.
        if(view.stackCount==0 && view.turnSeat==playerSeat){
            if(view.phase=="MAIN1")return -1;
            if(view.phase=="MAIN2")return view.canRespond||Array.Exists(request.options??Array.Empty<DuelOption>(),
                o=>o!=null&&!o.disabled&&o.requiresPaymentCheck)?-1:ok;
        }
        if(mode==DuelControlMode.Off)return ok;
        // Native canRespond excludes mana-only actions. A playable spell or
        // non-mana ability always keeps priority, even during draw/upkeep or
        // combat with no legal attackers. Phase shortcuts must not override it.
        return view.canRespond?-1:ok;
    }
}
