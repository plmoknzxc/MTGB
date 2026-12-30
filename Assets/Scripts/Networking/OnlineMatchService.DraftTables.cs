using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

public sealed partial class OnlineMatchService
{
    internal void DraftTable(string action,int id=0)
    {
        if(LobbyState?.pod==null)return;
        if(action=="ready" && StatusCode is ("match-capacity" or "draft-table")) SetStatus(string.Empty);
        SendToServer(OnlineProtocol.DraftTable,new DraftTableCommand{action=action,id=id,revision=LobbyState.pod.revision});
    }

    private IEnumerable<OnlineRoomState> SessionRooms()
    {
        foreach(var room in roomRegistry.Rooms) {
            yield return room;
            if(room.pod!=null) foreach(var child in room.pod.Duels) yield return child;
        }
    }

    private static OnlineRoomMember Proxy(OnlineRoomMember p) =>
        p.table?.members.Values.FirstOrDefault(m=>m.origin==p);

    private bool TryGetMember(ulong clientId,out OnlineRoomState room,out OnlineRoomMember member)
    {
        if(!TryGetParentMember(clientId,out room,out member))return false;
        if(member.table==null)return true;
        room=member.table;
        member=Proxy(member);
        return member!=null && member.connected;
    }

    private bool leavingDraftWatch;
    internal bool LeaveDraftWatch()
    {
        if(LobbyState?.tableSeat is not >0 || !IsSpectator)return false;
        if(EndReview!=null)LeaveEndReview(false);
        else {
            leavingDraftWatch=true;
            SendToServer<object>(OnlineProtocol.LeaveReview,null);
        }
        return true;
    }

    private void HandleReviewExit(ulong clientId)
    {
        if(!TryGetMember(clientId,out var room,out var member))return;
        member.reviewing=false;
        if(room.draftParent!=null && member.IsSpectator) {
            room.members.Remove(member.seat);
            member.origin.table=null;
            member.origin.podRevision++;
            BroadcastLobby(room.draftParent);
        }
        BroadcastLobby(room);
    }

    private void HandleDraftTable(ulong clientId,DraftTableCommand cmd)
    {
        if(cmd==null || !TryGetParentMember(clientId,out var room,out var p) || room.pod==null ||
            p.table!=null || p.reviewing || p.isAi)return;
        var pod=room.pod;
        void Reject(string reason) {
            Send(clientId,OnlineProtocol.Error,new OnlineErrorMessage{code="draft-table",message=reason});
            BroadcastLobby(room);
        }
        if(cmd.action=="begin" && p.seat==room.hostSeat && !room.draft.Started) {
            for(int seat=1;seat<=room.draft.Seats;seat++)
                if(!room.members.ContainsKey(seat))
                    room.members.Add(seat,new OnlineRoomMember {seat=seat,playerCapacity=room.draft.Seats,
                        isAi=true,connected=true,displayName="AI "+seat,clientId=AiClientId});
            UpdateParticipants(room);
            return;
        }
        if(!room.draft.Finished)return;
        if(cmd.action=="page"){
            p.historyPage=cmd.id;
            BroadcastLobby(room);
            return;
        }
        if(cmd.revision!=p.podRevision)return;
        if(room.config.formatId==LimitedDraft.Commander) {
            if(pod.Busy(p) || cmd.action is not ("ready" or "unready"))return;
            if(!p.HasAcceptedDeck){Reject("请先提交牌组。");return;}
            p.ready=cmd.action=="ready";
            p.podRevision++;
            if(p.ready) TryStartCommanderTable(room,p.seat);
            BroadcastLobby(room);
            return;
        }
        if(cmd.action=="cancel"){
            pod.Cancel(p,cmd.id);
            BroadcastLobby(room);
            return;
        }
        if(pod.Busy(p))return;
        if(cmd.action=="watch") {
            var target=pod.Find(cmd.id)?.duel;
            if(target?.match==null){Reject("该桌已结束。");return;}
            int seat=Enumerable.Range(3,room.draft.Seats).First(i=>!target.members.ContainsKey(i));
            var viewer=SeatAtTable(target,p,seat);
            BroadcastLobby(target);
            SendStartMatch(target,viewer);
            BroadcastLobby(room);
            return;
        }
        if(!p.HasAcceptedDeck){Reject("请先提交牌组。");return;}
        var bot=cmd.action=="ai"?room.members.Values.FirstOrDefault(pod.FreeBot):null;
        if(bot!=null && bot.deck==null) {
            try { bot.deck=bot.sealedPool.Suggest(); }
            catch(Exception){Reject("AI 组牌失败，请重试。");return;}
        }
        var table=pod.Reserve(p,cmd,bot);
        if(table==null){Reject("该桌已被加入或已关闭，请重新选择。");return;}
        if(table.guest!=null) {
            var child=table.duel=new OnlineRoomState{draftParent=room,roomId=room.roomId,hostSeat=1,config=CloneRoomConfig(room.config)};
            child.config.draftPod=false;
            child.series.Reset(child.config.bestOf);
            SeatAtTable(child,table.host,1);
            SeatAtTable(child,table.guest,2);
            if(!CanStartRoomMatch(child,1,out string error)) {
                CloseDraftTable(child,false);
                // Both seats return to the lobby when the dedicated server is at capacity.
                if(table.host!=p && table.host.connected && !table.host.isAi)
                    Send(table.host.clientId,OnlineProtocol.Error,new OnlineErrorMessage{code="draft-table",message=error});
                Reject(error);
                return;
            }
            BroadcastLobby(child);
            StartRoomMatch(child);
        }
        BroadcastLobby(room);
    }

    // Groups never change when another table finishes. Keep the submitted
    // limited registration in the parent, including unused picks and colours.
    private void TryStartCommanderTable(OnlineRoomState room,int seat)
    {
        int first=(seat-1)/4*4+1;
        var group=Enumerable.Range(first,4).Select(s=>room.members[s]).ToArray();
        var humans=group.Where(m=>!m.isAi && m.connected).ToArray();
        if(humans.Length==0 || group.Any(room.pod.Busy) ||
           humans.Any(m=>m.reviewing || !m.ready || !m.HasAcceptedDeck))return;
        var child=new OnlineRoomState {
            roomId=room.roomId,draftParent=room,hostSeat=humans[0].seat-first+1,
            config=CommanderDraftBattleConfig(UnityEngine.Random.Range(1,5))
        };
        child.series.Reset(1);
        void Fail(string message) {
            foreach(var m in humans) {
                m.ready=false;
                m.podRevision++;
                Send(m.clientId,OnlineProtocol.Error,new OnlineErrorMessage{code="draft-table",message=message});
            }
        }
        // No side effects on the roster until all four registrations validate.
        var decks=new DeckDefinition[4];
        try {
            for(int i=0;i<4;i++) {
                var m=group[i];
                bool auto=m.isAi || !m.connected;
                var registered=auto ? m.sealedPool.Suggest() : m.deck;
                if(!m.sealedPool.Accepts(registered,out string problem)) {
                    Fail($"{m.seat} 号位的牌组需要重新登记。");
                    Debug.LogWarning($"指挥官轮抓组牌失败 {m.seat}: {problem}");
                    return;
                }
                decks[i]=CommanderDraft.BattleDeck(registered);
            }
        } catch(Exception ex) {
            Debug.LogWarning("指挥官轮抓组牌失败: "+ex.Message);
            Fail("无法组建四人牌桌，请重新准备。");
            return;
        }
        if(room.pod.ReserveGroup(group,child)==null)return;
        for(int i=0;i<4;i++) {
            var m=group[i];
            var player=SeatAtTable(child,m,i+1,decks[i]);
            // An absent player's seat is reserved for the next game. A returning
            // client must never be attached to an active AI's private session.
            if(!m.connected) {
                m.table=null;
                player.isAi=player.sceneReady=true;
                player.clientId=AiClientId;
                player.displayName="AI "+m.seat;
            }
        }
        if(!CanStartRoomMatch(child,child.hostSeat,out string error)) {
            CloseDraftTable(child,false);
            Fail(error);
            return;
        }
        // Keep the draft roster visible until admission actually starts the worker.
        StartRoomMatch(child);
    }

    private static OnlineRoomMember SeatAtTable(OnlineRoomState child,OnlineRoomMember p,int seat,DeckDefinition battleDeck=null)
    {
        int capacity=child.config.PlayerCapacity;
        var player=new OnlineRoomMember {seat=seat, origin=p, clientId=p.clientId, isAi=p.isAi, displayName=p.displayName,
            avatarId=p.avatarId, connected=true, requestGate=p.requestGate, ready=seat<=capacity, sceneReady=p.isAi,
            playerCapacity=capacity, sealedPool=seat<=capacity?p.sealedPool:null, deck=seat<=capacity?battleDeck??CloneDeck(p.deck):null};
        child.members.Add(seat,player);
        p.table=child;
        return player;
    }

    private void CloseDraftTable(OnlineRoomState child,bool record)
    {
        CancelStart(child);
        var parent=child.draftParent;
        var table=parent.pod.ForDuel(child);
        if(table==null)return;
        foreach(var player in child.members.Values) {
            var p=player.origin;
            p.table=null;
            p.reviewing=p.connected && player.reviewing && !p.isAi;
            p.historyPage=0;
        }
        parent.pod.Close(table,child.series.winnerSeat,record);
        BroadcastLobby(parent);
        RefreshServerMatchFlag();
    }

    private void DisconnectPodSeat(OnlineRoomState parent,OnlineRoomMember p)
    {
        parent.pod.Cancel(p);
        var child=p.table;
        var proxy=Proxy(p);
        if(proxy!=null) {
            proxy.connected=proxy.sceneReady=proxy.syncConfirmationPending=false;
            FlushSceneConfirmations(child);
            if(proxy.IsSpectator) {
                child.members.Remove(proxy.seat);
                p.table=null;
            } else if(child.RetainsPlayers) {
                proxy.reconnectWindow.Begin(p.disconnectedAt);
                BroadcastLobby(child);
            } else {
                if(child.config.commanderDraft && starts.Any(t=>t.room==child))
                    AdmissionNotice(child,"有牌手离线，已取消等待，请重新准备。");
                CloseDraftTable(child,false);
            }
        }
        if(parent.draft.Started && !parent.draft.Finished) p.reconnectWindow.Begin(p.disconnectedAt);
        if(child==null && parent.config.formatId==LimitedDraft.Commander && parent.draft.Finished &&
           parent.members.ContainsKey(p.seat)) TryStartCommanderTable(parent,p.seat);
    }

    private void UpdateParticipants(OnlineRoomState room)
    {
        int[] seats=room.members.Values.Where(p=>!p.isAi && (p.connected || p.reconnectWindow.CanResume(Time.realtimeSinceStartupAsDouble)))
            .Select(p=>p.seat-1).ToArray();
        if(seats.Length==0)return;
        // A 30 s reconnect window can end before a 40 s pick. Commit the
        // disconnected player's preview before handing later picks to the bot.
        var clock=room.draftClock;
        if (clock!=null)
            for (int seat=0;seat<room.draft.Seats && room.draft.Revision==clock.revision;seat++)
                if (clock.preferred[seat]!=null && !seats.Contains(seat))
                    room.draft.AutoPick(seat,clock.preferred[seat]);
        room.draft.SetParticipants(seats);
        PublishDraft(room);
    }

    private void PublishDraft(OnlineRoomState room)
    {
        if(room.draft.Finished)
            foreach(var m in room.members.Values) m.sealedPool=room.draft.Pool(m.seat-1);
        SendDraftHands(room);
        BroadcastLobby(room);
    }
}
