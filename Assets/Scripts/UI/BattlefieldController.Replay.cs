using UnityEngine;
using System;
using System.Linq;

public sealed partial class BattlefieldController
{
    // A local branch uses the real battlefield input path but never attaches
    // the live network service or result/recording lifecycle.
    internal void ResetReplayBranch()
    {
        canAct=false;submit=null;submitOrder=null;
        ResetRestartPresentation();
        ResetSidebarHistory();
        historyReplay=null;historyReplayFrame=-1;view=null;
    }

    internal void PresentReplayBranch(DuelSeatView state,Action<int> choice,Action<int,int[]> order)
    {
        // Let the normal phase dock and choice presenters own visibility, as in a live game.
        Present(state,state.seat,true,choice,null,"录像试打",order);
    }

    private MatchReplay historyReplay;
    private bool replayNoticesPrepared;
    private int historyReplayFrame=-1,historyReplaySeat,historyReplayLanguage;

    public void PresentReplayFrame(MatchReplay replay,int frame,int perspective,bool seek)
    {
        var current=replay.Frame(frame);
        var state=current.views[perspective-1];
        bool rebuild=historyReplay!=replay||historyReplaySeat!=perspective||frame<historyReplayFrame
            ||historyReplayLanguage!=GamePreferences.LanguageRevision||view?.restartRevision!=state.restartRevision;
        if(view!=null&&view.restartRevision!=state.restartRevision){ResetRestartPresentation();view=null;}
        replayPlayerNames=replay.players;
        if(rebuild||seek){
            ResetCastingVisual();ResetZoneMotion();ResetTransientNotices();
            // The immediate predecessor distinguishes a new reveal at this
            // frame from a private reveal still retained in the rolling log.
            if(frame>0&&replay.RestartAt(frame-1,perspective)==state.restartRevision)
                lastNoticeId=(replay.HistoryAt(frame-1,perspective).notices??Array.Empty<DuelNotice>()).Select(n=>n.id).DefaultIfEmpty(0).Max();
        }
        int start=historyReplayFrame+1;
        if(rebuild){
            ResetSidebarHistory();
            start=frame;
            while(start>0&&replay.RestartAt(start-1,perspective)==state.restartRevision)start--;
        }
        // Collect skipped frames without creating UI or transient notifications.
        var shown=view;int shownSeat=seat;
        try {
            seat=perspective;
            for(int i=start;i<frame;i++){
                view=replay.HistoryAt(i,perspective);
                CollectSidebarHistory();
            }
        } finally {view=shown;seat=shownSeat;}
        replayNoticesPrepared=true;
        try {PresentReplay(state,perspective,replay.players,false,recordedViews:current.views);}
        finally {replayNoticesPrepared=false;}
        historyReplay=replay;historyReplaySeat=perspective;historyReplayFrame=frame;historyReplayLanguage=GamePreferences.LanguageRevision;
    }

    public void PresentReplay(DuelSeatView state, int perspective, string[] names, bool seek, DuelSeatView otherView=null, DuelSeatView[] recordedViews=null)
    {
        replayPlayerNames=names;
        if (seek) { ResetCastingVisual(); ResetZoneMotion(); ResetNotices(); lastNoticeId=(state.notices??Array.Empty<DuelNotice>()).Select(n=>n.id).DefaultIfEmpty(0).Max(); }
        // Keep the recorded views immutable; hide interactive choices while preserving the board.
        var display = ServerSnapshotJson.Copy(state);
        // Legacy replays carry the opponent's permission list in their own
        // recorded view. Intersect with faces already public to this viewer;
        // private foretell/morph previews must never cross the perspective.
        foreach(var player in display.players??Array.Empty<DuelPlayerView>()){
            var source=player.seat==perspective?state:otherView?.seat==player.seat?otherView:recordedViews?.FirstOrDefault(v=>v?.seat==player.seat);
            if(player.seat!=perspective && source!=null){
                if(player.publicPlayableExile==null)
                    player.publicPlayableExile=VisibleReplaySources(display.players.SelectMany(p=>p.exileCards??Array.Empty<DuelCardView>()),source.playableExile);
                if(player.publicPlayableGraveyard==null)
                    player.publicPlayableGraveyard=VisibleReplaySources(display.players.SelectMany(p=>p.graveyardCards??Array.Empty<DuelCardView>()),source.playableGraveyard);
            }
            if(player.usableSourceIds!=null)continue;
            var eligible=RedesignPayableSourceIds(source);
            if(player.seat==perspective){
                var ownSourceIds=(source?.playableGraveyard??Array.Empty<DuelCardView>()).Concat(source?.playableExile??Array.Empty<DuelCardView>()).Where(c=>c!=null).Select(c=>c.id).ToHashSet();
                eligible=eligible.Where(ownSourceIds.Contains).ToArray();
            }else{
                var publicIds=(display.players??Array.Empty<DuelPlayerView>()).SelectMany(p=>(p.graveyardCards??Array.Empty<DuelCardView>()).Concat(p.exileCards??Array.Empty<DuelCardView>()))
                    .Where(c=>c!=null&&!c.faceDown).Select(c=>c.id).ToHashSet();
                eligible=eligible.Where(publicIds.Contains).ToArray();
            }
            player.usableSourceIds=eligible;
        }
        display.awaitingInput = false; display.request = null;
        Present(display, perspective, false, null, null, GamePreferences.T("观看录像"));
        if (!integrated) return;
        Node("PriorityPill").gameObject.SetActive(false);
        advanceButton.gameObject.SetActive(false); endTurnButton.gameObject.SetActive(false); undoManaButton.gameObject.SetActive(false);
        if (mulliganChoices != null) mulliganChoices.gameObject.SetActive(false);
        actionRoot.parent.parent.gameObject.SetActive(false);
    }
    private static DuelCardView[] VisibleReplaySources(System.Collections.Generic.IEnumerable<DuelCardView> visible,DuelCardView[] permissions)
    {
        var allowed=(permissions??Array.Empty<DuelCardView>()).Where(c=>c!=null&&!c.faceDown).Select(c=>c.id).ToHashSet();
        return visible.Where(c=>c!=null&&!c.faceDown&&allowed.Contains(c.id)).GroupBy(c=>c.id).Select(group=>group.First()).ToArray();
    }

}
