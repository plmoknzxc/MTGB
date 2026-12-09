using System;
using System.Linq;

[Serializable]
internal sealed class PrivateDraftUpdate
{
    public DraftHand hand;
    public SealedPool pool;
}

public sealed partial class OnlineMatchService
{
    internal DraftHand LocalDraftHand { get; private set; }
    private bool HasLimitedSeat => LocalSealedPool != null || LimitedDraft.IsDraft(LobbyState?.config?.formatId) && !IsSpectator;
    internal void SubmitDraftPick(DraftChoice pick) => SendToServer(OnlineProtocol.DraftPick,pick);

    private void ReceiveDraft(PrivateDraftUpdate update)
    {
        if (update?.hand == null || IsSpectator || !LimitedDraft.IsDraft(update.hand.format)) return;
        if (update.hand.finished) {
            if (update.pool?.format != update.hand.format || !update.pool.HasValidPackList()) {
                SetStatus("轮抓牌池不完整，请重新连接房间。");return;
            }
            LocalSealedPool=update.pool;
        }
        LocalDraftHand=update.hand;
        LobbyChanged?.Invoke(LobbyState);
    }

    private static bool DraftPlayersPresent(OnlineRoomState room) =>
        room.members.Values.Count(m=>!m.IsSpectator && m.connected)==2;

    private void HandleDraftPick(ulong clientId, DraftChoice choice)
    {
        if (!TryGetMember(clientId,out var room,out var member) || member.IsSpectator ||
            room.draft == null || room.draft.Finished || room.match!=null) return;
        var bot=room.members.Values.FirstOrDefault(m=>m.isAi);
        int botSeat=bot==null?-1:bot.seat==1?0:LimitedDraft.GuestSeat;
        bool started=room.draft.Started;
        if (!DraftPlayersPresent(room) || !room.draft.Pick(member.seat==1?0:LimitedDraft.GuestSeat,choice,botSeat)) {
            SendDraftHand(room,member);
            return;
        }
        if (room.draft.Finished)
            foreach(var player in room.members.Values.Where(m=>!m.IsSpectator)) {
                player.sealedPool=room.draft.Pool(player.seat==1?0:LimitedDraft.GuestSeat);
                if(player.isAi){
                    player.deck=player.sealedPool.Suggest();
                    player.aiDeckFingerprint=AiFingerprint(player.deck);
                    player.ready=true;
                }
            }
        SendDraftHands(room);
        if(room.draft.Finished || !started) BroadcastLobby(room);
    }

    private void SendDraftHands(OnlineRoomState room)
    {
        if(!DraftPlayersPresent(room))return;
        foreach(var player in room.members.Values.Where(m=>!m.IsSpectator && !m.isAi && m.connected)) SendDraftHand(room,player);
    }
    private void SendDraftHand(OnlineRoomState room, OnlineRoomMember member)
    {
        Send(member.clientId,OnlineProtocol.DraftHand,new PrivateDraftUpdate {
            hand=room.draft.View(member.seat==1?0:LimitedDraft.GuestSeat), pool=member.sealedPool
        });
    }
}
