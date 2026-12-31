using System;
using System.Linq;
using UnityEngine;

[Serializable]
internal sealed class DraftSeatChange
{
    public int delta, releaseSeat, revision;
}

[Serializable]
internal sealed class PrivateDraftUpdate
{
    public DraftHand hand;
    public SealedPool pool;
}

// One monotonic deadline for all human decisions in this revision. A resync,
// a reconnect or another seat's pick never restarts it.
internal sealed class DraftPickClock
{
    internal readonly int revision, seconds;
    internal readonly DraftChoice[] preferred;
    internal double deadline;

    internal DraftPickClock(LimitedDraft draft, int botSeat, double now)
    {
        revision=draft.Revision;
        preferred=new DraftChoice[draft.Seats];
        for (int seat=0; seat<draft.Seats; seat++)
            if (draft.CanChoose(seat,botSeat))
                seconds=Math.Max(seconds,Duration(draft.View(seat)));
        deadline=now+seconds;
    }

    // MTR Appendix B for ordinary packs. Allow a short confirmation window
    // for the final card, a separate choice for draft abilities, and combine
    // Rochester's opening review / consecutive picks into the displayed turn.
    internal static int Duration(DraftHand hand)
    {
        if (hand.tradeStage is TradeStage.Reveal or TradeStage.Offer or TradeStage.Select) return 60;
        if (hand.decidingSeat!=0) return 30;
        if (LimitedDraft.IsRochester(hand.format))
            return (hand.step==1 ? 20 : 0)+5*hand.required;
        return hand.pack.Length switch {
            >=14 => 40, 13 => 35, 12 => 30, >=10 => 25, >=8 => 20,
            7 => 15, >=5 => 10, _ => 5
        };
    }
}

public sealed partial class OnlineMatchService
{
    internal DraftHand LocalDraftHand { get; private set; }
    private bool HasLimitedSeat => LobbyState?.tableSeat>0 || LocalSealedPool != null || LimitedDraft.IsDraft(LobbyState?.config?.formatId) && !IsSpectator;
    internal void SubmitDraftPick(DraftChoice pick) => SendToServer(OnlineProtocol.DraftPick,pick);
    internal void PreviewDraftPick(DraftChoice choice)
    {
        var hand=LocalDraftHand;
        if (hand==null || hand.pickSeconds<=0 || hand.waiting || choice?.id!=hand.id || choice.revision!=hand.revision) return;
        hand.preferred=choice; // Reopening the picker need not wait for a round trip.
        SendToServer(OnlineProtocol.DraftPreview,choice);
    }
    internal void AdjustDraftSeats(int delta) => SendToServer(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=delta});
    internal void ReleaseDraftSeat(int seat, bool shrink, int revision) =>
        SendToServer(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=shrink?-1:0,releaseSeat=seat,revision=revision});

    private void HandleDraftSeats(ulong clientId, DraftSeatChange change)
    {
        if (change == null || !TryGetMember(clientId,out var room,out var member) ||
            room.draft == null || !CanConfigureAi(room,member)) return;
        // Only an explicit pre-draft release invalidates a reservation. A reconnect
        // processed first wins, and an old click cannot release the next occupant.
        if (change.releaseSeat!=0) {
            if (room.pod==null || change.revision!=member.podRevision ||
                !room.members.TryGetValue(change.releaseSeat,out var absent) ||
                absent.connected || absent.isAi || absent.IsSpectator) return;
            if (change.delta!=0 && (change.delta!=-1 || change.releaseSeat!=room.draft.Seats ||
                !room.draft.TryResize(room.draft.Seats-1))) return;
            room.members.Remove(change.releaseSeat);
            member.podRevision++;
        } else if ((room.config.formatId==LimitedDraft.Commander ? change.delta is not (1 or -1 or 4 or -4) : change.delta is not (1 or -1)) ||
            room.pod!=null && room.members.Keys.Any(s=>s>room.draft.Seats+change.delta) ||
            !room.draft.TryResize(room.draft.Seats+change.delta)) return;
        room.config.draftSeats=room.draft.Seats;
        if(room.pod!=null)foreach(var player in room.members.Values)player.playerCapacity=room.draft.Seats;
        BroadcastLobby(room);
        SendDraftHands(room);
    }

    private void ReceiveDraft(PrivateDraftUpdate update)
    {
        if (update?.hand == null || IsSpectator || !LimitedDraft.IsDraft(update.hand.format)) return;
        if (update.hand.finished) {
            if (update.pool?.format != update.hand.format || !update.pool.HasValidPackList()) {
                SetStatus("轮抓牌池不完整，请重新连接房间。");return;
            }
            LocalSealedPool=update.pool;
        }
        update.hand.receivedAt=Time.realtimeSinceStartupAsDouble;
        LocalDraftHand=update.hand;
        LobbyChanged?.Invoke(LobbyState);
    }

    // Once a dedicated server starts a timed hand, a reserved disconnected seat
    // keeps its deadline and preview. Untimed LAN pairs wait for both players.
    private static bool CanAdvancePairDraft(OnlineRoomState room) =>
        room.members.Values.Count(m=>!m.IsSpectator && (m.connected || room.draftClock!=null))==2;

    private static int DraftSeat(OnlineRoomState room, OnlineRoomMember member) =>
        room.pod!=null ? member.seat-1 : member.seat==1 ? 0 : room.draft.GuestSeat;

    private static int DraftBotSeat(OnlineRoomState room)
    {
        if (room.pod!=null) return -1;
        var bot=room.members.Values.FirstOrDefault(m=>m.isAi);
        return bot==null ? -1 : DraftSeat(room,bot);
    }

    private void HandleDraftPreview(ulong clientId,DraftChoice choice)
    {
        if (!TryGetMember(clientId,out var room,out var member) || member.IsSpectator || member.isAi ||
            room.draftClock==null || Time.realtimeSinceStartupAsDouble>=room.draftClock.deadline) return;
        int seat=DraftSeat(room,member);
        if (room.draft.CanPreview(seat,choice,DraftBotSeat(room)))
            room.draftClock.preferred[seat]=choice;
    }

    private void ExpireDraftPick(OnlineRoomState room,double now)
    {
        var clock=room.draftClock;
        var draft=room.draft;
        if (clock==null || now<clock.deadline || draft.Finished || draft.Revision!=clock.revision ||
            (room.pod==null && !CanAdvancePairDraft(room))) return;
        int botSeat=DraftBotSeat(room);
        bool changed=false;
        // Stop at the first new question, pack or turn (including the snake turnaround).
        for(int seat=0;seat<draft.Seats && draft.Revision==clock.revision;seat++)
            changed |= draft.AutoPick(seat,clock.preferred[seat],botSeat);
        if (!changed) return;
        if (room.pod!=null) PublishDraft(room);
        else PublishPairDraft(room,true);
    }

    private void HandleDraftPick(ulong clientId, DraftChoice choice)
    {
        if (!TryGetMember(clientId,out var room,out var member) || member.IsSpectator ||
            room.draft == null || room.draft.Finished || room.match!=null) return;
        // Incoming transport callbacks can run before the frame's timeout tick.
        if (room.draftClock!=null && Time.realtimeSinceStartupAsDouble>=room.draftClock.deadline) {
            ExpireDraftPick(room,Time.realtimeSinceStartupAsDouble);
            return;
        }
        if(room.pod!=null) {
            if(!room.draft.Started)return;
            if(!room.draft.Pick(member.seat-1,choice) || room.draft.Revision==choice.revision)
                SendDraftHand(room,member);
            else if(room.draft.Finished)PublishDraft(room);
            else SendDraftHands(room);
            return;
        }
        bool started=room.draft.Started;
        if (!CanAdvancePairDraft(room) || !room.draft.Pick(DraftSeat(room,member),choice,DraftBotSeat(room))) {
            SendDraftHand(room,member);
            return;
        }
        PublishPairDraft(room,!started);
    }

    private void PublishPairDraft(OnlineRoomState room,bool refreshLobby)
    {
        if (room.draft.Finished)
            foreach(var player in room.members.Values.Where(m=>!m.IsSpectator)) {
                player.sealedPool=room.draft.Pool(player.seat==1?0:room.draft.GuestSeat);
                if(player.isAi){
                    player.deck=player.sealedPool.Suggest();
                    player.aiDeckFingerprint=AiFingerprint(player.deck);
                    player.ready=true;
                }
            }
        SendDraftHands(room);
        if(room.draft.Finished || refreshLobby) BroadcastLobby(room);
    }

    private void SendDraftHands(OnlineRoomState room)
    {
        if(room.pod!=null ? !room.draft.Started : !CanAdvancePairDraft(room))return;
        // A new host may be in seat two, with the AI opening the first pack.
        if (room.pod==null && !room.draft.Started && room.members.Values.Any(m=>m.isAi && m.seat==1)) {
            room.draft.AdvanceOpenBots(0);
            if (room.draft.Started) BroadcastLobby(room);
        }
        // LAN games use a player-hosted NetworkManager and stay untimed.
        if (!IsServer || IsHost || room.draft.Finished) room.draftClock=null;
        else if (room.draftClock?.revision!=room.draft.Revision || room.draftClock.preferred.Length!=room.draft.Seats)
            room.draftClock=new DraftPickClock(room.draft,DraftBotSeat(room),Time.realtimeSinceStartupAsDouble);
        foreach(var player in room.members.Values.Where(m=>!m.IsSpectator && !m.isAi && m.connected)) SendDraftHand(room,player);
    }
    private void SendDraftHand(OnlineRoomState room, OnlineRoomMember member)
    {
        if (!member.connected || member.IsSpectator || member.isAi) return;
        int seat=DraftSeat(room,member);
        var hand=room.draft.View(seat);
        var clock=room.draftClock;
        hand.timed=clock?.revision==hand.revision;
        if (hand.timed && !hand.waiting) {
            hand.pickSeconds=clock.seconds;
            hand.remainingMs=(int)Math.Ceiling(Math.Max(0,clock.deadline-Time.realtimeSinceStartupAsDouble)*1000);
            hand.preferred=clock.preferred[seat];
        }
        Send(member.clientId,OnlineProtocol.DraftHand,new PrivateDraftUpdate {hand=hand,pool=member.sealedPool});
    }
}
