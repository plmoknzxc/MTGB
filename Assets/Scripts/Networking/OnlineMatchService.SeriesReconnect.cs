using System.Linq;

public sealed partial class OnlineMatchService
{
    public bool IsCompeting => (LocalSeat > 0 && !IsSpectator)
        && (IsInMatch || LobbyState?.series?.betweenGames == true && !LobbyState.series.finished);
    public bool CanLeaveRoom => !IsCompeting;
    private const string LanRoomDissolved = "lan-room-dissolved";

    public bool TryLeaveRoom()
    {
        if(!CanLeaveRoom) {
            SetStatus("本场比赛尚未结束，请完成比赛；连接中断时会保留身份并尝试重连。");
            return false;
        }
        if (IsHost && SealedPool.Supports(LobbyState?.config?.formatId))
            foreach (var id in networkManager.ConnectedClientsIds.Where(id => id != Unity.Netcode.NetworkManager.ServerClientId).ToArray())
                networkManager.DisconnectClient(id, LanRoomDissolved);
        Disconnect();return true;
    }

    private void EndDisconnectedSeries(OnlineRoomState room,int winner,string reason)
    {
        room.series.Forfeit(winner,reason);
        var offer=ReleaseSeriesReplays(room.series);
        if(offer!=null)
            foreach(var participant in room.members.Values.Where(m=>m.connected && !m.isAi && !m.IsSpectator && seriesClients.Contains(m.clientId)))
                Send(participant.clientId,OnlineProtocol.ReplaySeries,offer);
        room.playDrawChooserSeat=0;
        foreach(var member in room.members.Values)member.ready=member.isAi;
        if(room.draftParent!=null){ CloseDraftTable(room,true); return; }
        foreach(var member in room.members.Values.Where(m=>!m.connected && !room.KeepsSealedSeat(m)).ToArray())room.members.Remove(member.seat);
        EnsureRoomHost(room);
        RemoveOrphanedAi(room);
        SetRoomStatus(room,reason);
        BroadcastLobby(room);
        roomRegistry.RemoveIfEmpty(room.roomId);
    }
}
