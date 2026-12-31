#if UNITY_EDITOR
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using UnityEngine;
using UnityEngine.UI;
using UnityEngine.EventSystems;

public sealed partial class EndReviewValidation
{
    public static bool ReconnectCase;
    public static bool PauseAtFirstResult;
    static readonly List<string> lifecycleChecks=new();
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    static object Field(object value,string name)=>value.GetType().GetField(name,Private).GetValue(value);
    static object Invoke(object value,string name,params object[] args)=>value.GetType().GetMethod(name,Private).Invoke(value,args);
    static DeckDefinition Copy(DeckDefinition deck)=>JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
    static void Click(Button button)
    {
        Canvas.ForceUpdateCanvases();var rect=(RectTransform)button.transform;
        var point=RectTransformUtility.WorldToScreenPoint(null,rect.TransformPoint(rect.rect.center));
        var input=new PointerEventData(EventSystem.current){position=point,button=PointerEventData.InputButton.Left};var hits=new List<RaycastResult>();
        EventSystem.current.RaycastAll(input,hits);
        Check(hits.Count>0&&hits[0].gameObject.GetComponentInParent<Button>()==button,"Actual pointer reaches "+button.name);
        ExecuteEvents.Execute(button.gameObject,input,ExecuteEvents.pointerClickHandler);
    }
    IEnumerator ValidateFiveGames(Probe second,Probe observer,DeckDefinition own,DeckDefinition other)
    {
        var games=new List<string>();
        for(int game=1;game<=5;game++)
        {
            yield return Wait(()=>service.EndReview!=null && second.ended!=null && observer.ended!=null,25);
            var end=service.EndReview;
            Check(end?.series.bestOf==5 && end.series.finished==(game==5) &&
                second.ended?.matchId==end.matchId && observer.ended?.matchId==end.matchId,"BO5 result "+game);
            games.Add(end.matchId);
            Check(!second.replay && !observer.replay && observer.ended.replaySeries==null &&
                ReplayRepository.ListFiles().Length==0,"No unsolicited download "+game);
            if(game==5)break;
            Check(!service.OffersEndReplay && second.ended.replaySeries==null &&
                end.series.betweenGames && end.replaySeries==null,"Early BO5 prompt "+game);
            service.LeaveEndReview(false);
            second.Send<object>(OnlineProtocol.LeaveReview,null);
            yield return Wait(()=>OnlineLobbyPanel.HasBattlefieldLobby && service.EndReview==null);
            second.ended=observer.ended=null;
            second.syncConfirmed=false;
            second.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=other});
            second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
            service.SubmitDeck(own);
            service.SetReady(true);
            yield return Wait(()=>service.LobbyState.playDrawChooserSeat>0||service.IsInMatch,20);
            if(!service.IsInMatch)
            {
                if(service.LobbyState.playDrawChooserSeat==1)service.ChoosePlayDraw(true);
                else second.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=1});
            }
            yield return Wait(()=>service.IsInMatch && second.syncConfirmed &&
                service.InteractionState==OnlineClientInteractionState.Idle,40);
            Check(service.IsInMatch && second.syncConfirmed,"BO5 next game after "+game+" "+second.error);
            if(game%2==0)service.Concede();
            else second.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=second.view.matchId,
                requestId=game,action=new GameAction{type=GameActionType.Concede,playerId=2}});
        }
        yield return Wait(()=>GameObject.Find("MatchResult/Result/Game5")!=null);
        Check(service.SeriesReplays.Select(g=>g.matchId).SequenceEqual(games) &&
            service.EndReview.series.player1Wins==2 && service.EndReview.series.player2Wins==3,"Five results in order");
        var prompt=GameObject.Find("MatchResult/Result").transform;
        foreach(int n in new[]{2,4})prompt.Find("Game"+n).GetComponent<Toggle>().isOn=false;
        yield return new WaitForSecondsRealtime(.5f);
        ScreenCapture.CaptureScreenshot(System.IO.Path.GetFullPath(".tools/room-browser/end-review-five.png"));
        yield return new WaitForEndOfFrame();
        Click(prompt.Find("SaveSelected").GetComponent<Button>());
        yield return Wait(()=>service.ReplayChoice==OnlineMatchService.ReplayChoiceState.Saved,28);
        Check(ReplayRepository.ListFiles().Select(f=>ReplayRepository.Summary(f).matchId).OrderBy(id=>id)
            .SequenceEqual(games.Where((_,i)=>i%2==0).OrderBy(id=>id)),"Selected BO5 files only: "+service.EndReplayStatus);
        System.IO.File.WriteAllText(Output,"PASS BO5 five LAN games, one prompt, 3-2, games 1/3/5 saved, spectator and opponent received no files.");
    }

    IEnumerator ValidateSeriesReconnect(Probe second,Probe observer,DeckDefinition own,DeckDefinition other)
    {
        var registry=(OnlineRoomRegistry)Field(service,"roomRegistry");registry.TryGet("spectator-test",out var room);
        Check(room.series.betweenGames&&!room.series.finished&&room.series.gameNumber==2,"Actual first SA game enters unfinished BO3 sideboarding");
        Check(!string.IsNullOrEmpty(OnlineClientProfileStore.Load(service.CurrentProfileId).reconnectToken),"Client retains room credential after real game result");
        while(PauseAtFirstResult)yield return null;
        string firstReplay=service.EndReview.matchId;
        Check(!service.OffersEndReplay && second.startTicket?.Length==32 && string.IsNullOrEmpty(observer.startTicket)
            && string.IsNullOrEmpty(second.ended.replayTicket),"Only participants have a series handle and no game can be saved during sideboarding");
        service.LeaveEndReview(true);
        Check(service.IsOnline&&service.EndReview!=null,"Result-screen room exit is rejected while BO3 is unfinished");
        service.LeaveEndReview(false);yield return Wait(()=>OnlineLobbyPanel.HasBattlefieldLobby);yield return null;yield return null;
        var panel=UnityEngine.Object.FindFirstObjectByType<OnlineLobbyPanel>();
        Check(panel!=null&&service.IsCompeting&&!service.CanLeaveRoom,"Sideboard page keeps participant competition identity");
        Check(!((Button)Field(panel,"leaveRoomButton")).interactable,"Leave-room button is disabled between games");
        Click(panel.GetComponentsInChildren<Button>(true).First(b=>b.name=="BackButton"));yield return null;
        var returnCanvas=(Canvas)Field(panel,"sideboardReturnCanvas");
        Check(!panel.gameObject.activeInHierarchy && returnCanvas!=null && returnCanvas.isActiveAndEnabled &&
              service.IsOnline && service.IsCompeting && !service.CanLeaveRoom,
              "View battlefield keeps the active BO3 and provides a way back");
        Click(returnCanvas.GetComponentInChildren<Button>());yield return null;
        Check(panel.gameObject.activeInHierarchy && !returnCanvas.isActiveAndEnabled && service.IsOnline &&
              service.LobbyState.series.betweenGames && !service.CanLeaveRoom,
              "Return to sideboarding keeps the same unfinished BO3");
        Invoke(panel,"LeaveRoom");
        Check(service.IsOnline&&service.LobbyState.series.betweenGames,"Direct/stale leave callback is also guarded");

        var changed=Copy(other);changed.cards[0].count=59;
        changed.cards.Add(new DeckEntry{setCode=other.sideboard[0].setCode,collectorNumber=other.sideboard[0].collectorNumber,count=1});
        changed.sideboard[0].count=3;changed.sideboard.Add(new DeckEntry{setCode=other.cards[0].setCode,collectorNumber=other.cards[0].collectorNumber,count=1});
        second.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=changed});
        yield return Wait(()=>room.members[2].deck.cards.Count==2);
        second.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});yield return Wait(()=>room.members[2].ready);
        var reserved=room.members[2];string token=second.welcome.reconnectToken;
        reserved.requestGate.TryPrepare(41,2,new GameAction{type=GameActionType.Concede,playerId=2},out _); // nonzero sequence fixture; no native action is executed
        second.net.Shutdown();yield return Wait(()=>!reserved.connected);
        Check(room.members[2]==reserved&&reserved.reconnectWindow.IsActive,"Actual transport disconnect reserves the same player object with a reconnect deadline");
        Check(reserved.deck.cards.Count==2&&reserved.registeredDeck.sideboard.Sum(e=>e.count)==4,"Submitted sideboard changes and original pool survive disconnect");
        var stranger=Connect("新观众","join");yield return Wait(()=>stranger.welcome!=null);
        Check(stranger.welcome.seat>2&&room.members[2]==reserved,"Fresh join cannot steal the reserved player slot");
        var wrong=Connect("错误身份","join",Guid.NewGuid().ToString("N"));yield return Wait(()=>wrong.error!=null);
        Check(wrong.welcome==null,"Invalid recovery credential is rejected");
        var resumed=Connect("原选手","join",token);yield return Wait(()=>resumed.welcome!=null);
        Check(resumed.welcome.seat==2&&room.members[2]==reserved&&reserved.connected,"Authenticated rejoin restores original player 2 identity");
        Check(resumed.welcome.lastRequestId==41,"Rejoin welcome carries the member's existing nonzero action sequence");
        Check(!resumed.welcome.resumingMatch&&resumed.welcome.ownDeck?.cards.Count==2,"Lobby rejoin restores its private submitted deck without pretending a native game is running");
        Check((observer.welcome.ownDeck?.cards?.Count??0)==0&&(stranger.welcome.ownDeck?.cards?.Count??0)==0
            &&(observer.welcome.ownDeck?.sideboard?.Count??0)==0&&(stranger.welcome.ownDeck?.sideboard?.Count??0)==0,"Spectator welcomes contain no private deck entries (Unity may instantiate empty null objects)");
        Check(room.series.gameNumber==2&&room.series.player2Wins==1&&room.series.player1Wins==0,"Reconnect does not reset BO3 game index or score");
        resumed.Send(OnlineProtocol.RequestReplaySeries,new OnlineReplayRequest{ticket=second.startTicket});
        resumed.Send(OnlineProtocol.RequestReplay,new OnlineReplayRequest{matchId=firstReplay,ticket=second.startTicket});
        stranger.Send(OnlineProtocol.RequestReplay,new OnlineReplayRequest{matchId=firstReplay,ticket=Guid.NewGuid().ToString("N")});
        yield return Wait(()=>resumed.denied && stranger.denied && resumed.series==null);
        Check(resumed.denied && stranger.denied && resumed.series==null && !stranger.replay,"Reconnected player waits for series end, incorrect ticket denied");
        resumed.holdInitialSync=true;
        service.SubmitDeck(own);service.SetReady(true);
        yield return Wait(()=>service.LobbyState.playDrawChooserSeat>0||service.IsInMatch,20);
        if(!service.IsInMatch){if(service.LobbyState.playDrawChooserSeat==1)service.ChoosePlayDraw(true);else resumed.Send(OnlineProtocol.ChoosePlayDraw,new OnlinePlayDrawMessage{firstPlayerSeat=1});}
        yield return Wait(()=>service.IsInMatch&&service.DuelView?.forge?.players?.Length==2&&resumed.view!=null,65);
        Check(service.EndReview==null&&service.DuelView.matchId==resumed.view.matchId&&room.series.gameNumber==2,"Both players enter the actual next SA game after reconnect");
        yield return Wait(()=>room.members[1].sceneReady);
        yield return new WaitForSecondsRealtime(0.2f);
        Check(room.members[1].sceneReady&&!reserved.sceneReady&&!service.CanSubmitRuleAction&&
              service.InteractionState==OnlineClientInteractionState.Resyncing,
              "Host waits for the reconnecting opponent before accepting input");
        resumed.Send(OnlineProtocol.HashReport,new OnlineHashReportMessage{
            appliedSequence=resumed.view.appliedSequence,stateHash=resumed.view.viewHash});
        yield return Wait(()=>resumed.syncConfirmed&&service.InteractionState==OnlineClientInteractionState.Idle,15);
        Check(resumed.syncConfirmed&&service.CanSubmitRuleAction&&reserved.sceneReady,"Second game input unlocked only after both clients synchronized");
        resumed.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=resumed.view.matchId,requestId=resumed.welcome.lastRequestId+1,action=new GameAction{type=GameActionType.Concede,playerId=2}});
        yield return Wait(()=>service.EndReview!=null||resumed.rejection!=null,20);
        Check(resumed.rejection==null&&service.EndReview!=null,"Second game first action accepted. "+resumed.rejection);
        Check(room.series.betweenGames&&room.series.gameNumber==3&&room.series.player1Wins==1&&room.series.player2Wins==1,"Real second concession advances to deciding game with correct 1-1 score");
        Check(!resumed.replay && ReplayRepository.ListFiles().Length==0,"No replay before end of deciding game");
        resumed.net.Shutdown();yield return Wait(()=>!reserved.connected);
        reserved.reconnectWindow.Begin(Time.realtimeSinceStartupAsDouble-31); // deterministic deadline boundary, not a 30-second wall-clock claim
        yield return Wait(()=>room.series.finished);
        Check(!room.series.betweenGames&&room.series.winnerSeat==1&&!room.members.ContainsKey(2),"Expired between-game recovery finishes the series and releases the absent player");
        yield return Wait(()=>service.SeriesReplays.Length==2);
        Check(service.SeriesReplays.Length==2 && service.SeriesReplays[0].matchId==firstReplay &&
            service.SeriesReplays[1].matchId==service.EndReview.matchId &&
            service.SeriesReplays.Select(g=>g.gameNumber).SequenceEqual(new[]{1,2}) &&
            ReplayRepository.ListFiles().Length==0,"A single offer lists both games, no download before choosing");
        yield return Wait(()=>GameObject.Find("SeriesReplay/Shade/Result/Game2")!=null);
        var prompt=GameObject.Find("SeriesReplay/Shade/Result").transform;
        prompt.Find("Game2").GetComponent<Toggle>().isOn=false;
        yield return new WaitForEndOfFrame();
        Click(prompt.Find("SaveSelected").GetComponent<Button>());
        Check(GameObject.Find("SeriesReplay")==null,"Only one saved-game picker, closed after selection");
        yield return Wait(()=>ReplayRepository.ListFiles().Length==1);
        Check(ReplayRepository.ListFiles().Length==1 && ReplayRepository.Summary(ReplayRepository.ListFiles().Single()).matchId==firstReplay,
            "Only the selected first game arrives after series forfeiture");
        Check(service.CanLeaveRoom&&service.EndReview.series.finished,"Remaining player's result and exit policy follow authoritative series completion");
        var restarted=Connect("补领","spectate");
        yield return Wait(()=>restarted.welcome!=null);
        restarted.Send(OnlineProtocol.RequestReplaySeries,new OnlineReplayRequest{ticket=second.startTicket});
        yield return Wait(()=>restarted.series?.games?.Length==2);
        Check(restarted.series?.games?.Length==2 && observer.series==null && stranger.series==null,"Disconnected player recovers the same private offer");
        restarted.Send(OnlineProtocol.RequestReplay,new OnlineReplayRequest{matchId=firstReplay,ticket=restarted.series.games[0].ticket});
        yield return Wait(()=>restarted.replay);
        Check(restarted.replay && !observer.replay && !stranger.replay,"A new connection can recover after expiry with the original ticket");
        service.LeaveEndReview(true);yield return null;
        Check(!service.IsOnline,"Completed BO3 permits normal room exit");
        File.WriteAllText(Output,"PASS: actual SA games, sideboard submission, real transport disconnect/rejoin, next game, deterministic expiry and battlefield/sideboard round trip; "+lifecycleChecks.Count+" checks");
    }
}
#endif
