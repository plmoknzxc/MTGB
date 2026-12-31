using System;
using System.Linq;
using System.Collections.Generic;
using UnityEngine.SceneManagement;

public sealed partial class OnlineMatchService
{
    public OnlineMatchEndedMessage EndReview { get; private set; }
    public string EndReplayStatus { get; private set; }
    public bool EndReplayDecided => endReplayChoice.HasValue || !OffersEndReplay;
    public enum ReplayChoiceState { Undecided, Waiting, Saving, Saved, Skipped, Unavailable, Failed }
    public ReplayChoiceState ReplayChoice { get; private set; }
    internal bool OffersEndReplay => EndReview!=null && !IsSpectator &&
        (!EndReview.aborted || EndReview.replaySeries?.games?.Length>0) &&
        (CurrentPuzzle==null || EndReview.winnerSeat==1) &&
        ((EndReview.series?.bestOf??1)<=1 || (EndReview.series.finished && EndReview.replaySeries?.games?.Length>0));
    internal bool CanRequestEndReplay => EndReview!=null && (SeriesReplays.Length>0 || EndReview.replayOnDemand || endReplay!=null || expectedReplays.Contains(EndReview.matchId) || decodingReplays.Contains(EndReview.matchId));
    private bool? endReplayChoice;
    private MatchReplay endReplay;
    private ReplayPayload endReplayFile;
    private readonly System.Collections.Generic.Dictionary<string,bool> replaySaveChoices=new();
    private readonly System.Collections.Generic.HashSet<string> savingReplays=new();
    private Action leaveAfterReplaySave;
    internal bool IsSealedPlayer => !IsSpectator && (SealedPool.Supports(LobbyState?.config?.formatId)
        || LobbyState?.config?.commanderDraft == true);

    private readonly Queue<OnlineReplaySeries> queuedOffers=new();
    private OnlineReplaySeries activeOffer;
    private bool detachedOffer;
    public OnlineSeriesReplay[] SeriesReplays=>activeOffer?.games??Array.Empty<OnlineSeriesReplay>();
    private readonly HashSet<string> seriesOutstanding=new();
    private int seriesRequested,seriesFailed;

    private void QueueSeriesPrompt(OnlineReplaySeries offer)
    {
        if(offer==null || !PendingSeries().Contains(offer.ticket) ||
            activeOffer?.ticket==offer.ticket || queuedOffers.Any(o=>o.ticket==offer.ticket))return;
        if(!(offer.games?.Length>0)){ForgetSeries(offer.ticket);return;}
        queuedOffers.Enqueue(offer);
    }

    private void OpenSeriesChoice(OnlineReplaySeries offer,bool detached)
    {
        activeOffer=offer;
        detachedOffer=detached;
        RememberSeries(offer.ticket);
        if(!detached)
        {
            ReplayChoice=ReplayChoiceState.Undecided;
            EndReplayStatus="";
        }
        if(GamePreferences.AutoSaveReplays)DecideSeriesReplays(offer.games.Select(g=>g.matchId).ToArray());
        else if(detached)SeriesReplayPrompt.Show(this);
    }

    public void DecideSeriesReplays(string[] matchIds)
    {
        if(activeOffer==null || (!detachedOffer && endReplayChoice.HasValue))return;
        var games=SeriesReplays.Where(g=>matchIds?.Contains(g.matchId)==true).ToArray();
        // Write each selected receipt before removing the pending question. A
        // disconnect or a force quit during the download must keep that choice.
        foreach(var game in games)
        {
            RememberReplay(game.matchId,game.ticket);
            if(!detachedOffer)seriesOutstanding.Add(game.matchId);
            if(!expectedReplays.Contains(game.matchId) && !decodingReplays.Contains(game.matchId) &&
                !savingReplays.Contains(game.matchId) && !replayQueue.Any(r=>r.matchId==game.matchId))
                replayQueue.Enqueue(new OnlineReplayRequest{matchId=game.matchId,ticket=game.ticket});
        }
        ForgetSeries(activeOffer.ticket);
        if(detachedOffer){SeriesReplayPrompt.CloseRecovered();activeOffer=null;detachedOffer=false;return;}
        seriesRequested=seriesOutstanding.Count;
        seriesFailed=0;
        endReplayChoice=seriesRequested>0;
        ReplayChoice=seriesRequested>0 ? ReplayChoiceState.Waiting : ReplayChoiceState.Skipped;
        EndReplayStatus=seriesRequested>0 ? $"正在保存 0 / {seriesRequested} 局…" : "未保存录像";
    }

    private bool FinishSeriesItem(string id,bool ok)
    {
        if(!seriesOutstanding.Remove(id))return false;
        if(!ok)seriesFailed++;
        if(seriesOutstanding.Count>0)
        {
            EndReplayStatus=$"正在保存 {seriesRequested-seriesOutstanding.Count} / {seriesRequested} 局…";
            return true;
        }
        ReplayChoice=seriesFailed==0 ? ReplayChoiceState.Saved : ReplayChoiceState.Failed;
        EndReplayStatus=seriesFailed==0 ? $"已保存 {seriesRequested} 局录像" : $"{seriesFailed} 局未保存，重连后自动重试";
        FinishReplayDeparture();
        return true;
    }

    private void BeginEndReview(OnlineMatchEndedMessage ended)
    {
        ClearEndReview();
        EndReview = ended;
        if(OffersEndReplay && ended.replaySeries?.games?.Length>0)
        {
            OpenSeriesChoice(ended.replaySeries,false);
            return;
        }
        if(!string.IsNullOrEmpty(ended?.replaySeries?.ticket))ForgetSeries(ended.replaySeries.ticket);
        endReplayChoice = OffersEndReplay && GamePreferences.AutoSaveReplays ? true : (bool?)null;
        ReplayChoice = endReplayChoice==true ? ReplayChoiceState.Waiting : ReplayChoiceState.Undecided;
        EndReplayStatus = !OffersEndReplay ? "" : endReplayChoice==true ? "录像接收后自动保存" : "是否保存本局录像？";
        if (endReplayChoice==true) StartReplayDownload();
        if (IsSealedPlayer && ended != null) StartCoroutine(ReturnSealedPlayer(ended));
    }

    private System.Collections.IEnumerator ReturnSealedPlayer(OnlineMatchEndedMessage ended)
    {
        yield return new UnityEngine.WaitForSecondsRealtime(4);
        if (EndReview == ended && IsSealedPlayer) LeaveEndReview(false);
    }

    private void ClearEndReview()
    {
        if(!detachedOffer)activeOffer=null;
        seriesOutstanding.Clear();
        // Chunks can arrive after returning to the lobby or starting the next game.
        // Keep only decisions that still have a transfer in flight.
        if(OffersEndReplay && (expectedReplays.Contains(EndReview.matchId)||decodingReplays.Contains(EndReview.matchId)))
            replaySaveChoices[EndReview.matchId]=endReplayChoice==true;
        leaveAfterReplaySave=null;
        endReplayFile?.Dispose();EndReview = null; endReplay = null;endReplayFile=null; endReplayChoice = null; EndReplayStatus = "";
        ReplayChoice = ReplayChoiceState.Undecided;
    }

    private bool ReceiveEndReviewReplay(MatchReplay replay,ReplayPayload file=null)
    {
        if(replaySaveChoices.TryGetValue(replay.matchId,out bool save)) {
            replaySaveChoices.Remove(replay.matchId);
            if(save)StartCoroutine(SaveReceivedReplay(replay,file));else file?.Dispose();
            return true;
        }
        if (EndReview == null || EndReview.matchId != replay.matchId) return false;
        endReplay = replay;endReplayFile=file;
        if (endReplayChoice==true) DecideEndReplay(true);
        return true;
    }

    private void MarkEndReplayUnavailable(string message)
    {
        ReplayChoice=ReplayChoiceState.Unavailable;
        leaveAfterReplaySave=null;endReplayChoice=false;EndReplayStatus=message;
    }

    public void DecideEndReplay(bool save)
    {
        if(activeOffer!=null)
        {
            DecideSeriesReplays(save?SeriesReplays.Select(g=>g.matchId).ToArray():Array.Empty<string>());
            return;
        }
        if (!OffersEndReplay || ReplayChoice==ReplayChoiceState.Saving || ReplayChoice==ReplayChoiceState.Saved) return;
        if (save && !CanRequestEndReplay)
        { MarkEndReplayUnavailable("录像不可用，可以继续查看或离开"); return; }
        endReplayChoice = save;
        EndReplayStatus = save ? "正在接收录像，完成后保存…" : "本局录像不保存";
        ReplayChoice=save ? ReplayChoiceState.Waiting : ReplayChoiceState.Skipped;
        if (!save)
        {
            string id=EndReview.matchId;
            ForgetReplay(id);
            FinishReplayDeparture();
            return;
        }
        if (endReplay == null) { StartReplayDownload();return; }
        var ready=endReplay;var file=endReplayFile;endReplay=null;endReplayFile=null;
        replaySaveChoices.Remove(ready.matchId);StartCoroutine(SaveReceivedReplay(ready,file));
    }

    private void StartReplayDownload()
    {
        string id=EndReview.matchId;
        if(!EndReview.replayOnDemand || expectedReplays.Contains(id) || decodingReplays.Contains(id))return;
        RememberReplay(id,EndReview.replayTicket);
        ExpectReplay(id);
        SendToServer(OnlineProtocol.RequestReplay,new OnlineReplayRequest{matchId=id,ticket=EndReview.replayTicket});
    }

    private bool WaitForChosenSave(Action leave)
    {
        if(ReplayChoice is not (ReplayChoiceState.Waiting or ReplayChoiceState.Saving))return false;
        leaveAfterReplaySave=leave;
        return true;
    }

    private void FinishReplayDeparture()
    {
        var leave=leaveAfterReplaySave;
        leaveAfterReplaySave=null;
        leave?.Invoke();
    }

    private void TickEndReplay(double now)
    {
        PumpReplayQueue();
        if(!IsInMatch && activeOffer==null && !OffersEndReplay && queuedOffers.Count>0)
        {
            var offer=queuedOffers.Dequeue();
            if(PendingSeries().Contains(offer.ticket))OpenSeriesChoice(offer,true);
        }
        // A player may already be in sideboarding when a stalled transfer expires.
        var expired=new System.Collections.Generic.List<string>();
        foreach(var pair in replayReceiveDeadlines)if(now>=pair.Value)expired.Add(pair.Key);
        foreach(string id in expired)FailReplay(id,"录像接收超时");
    }

    public void LeaveEndReview(bool leaveRoom)
    {
        if(EndReview==null)return;
        bool sealedPlayer = IsSealedPlayer;
        if (sealedPlayer || LobbyState?.tableSeat>0) leaveRoom = false;
        if(!IsLocalAiMatch&&leaveRoom&&!CanLeaveRoom){EndReplayStatus="本场比赛尚未结束，请前往换备继续比赛。";return;}
        if((!sealedPlayer || seriesOutstanding.Count>0) && WaitForChosenSave(()=>LeaveEndReview(leaveRoom)))return;
        if(activeOffer!=null && !detachedOffer && !endReplayChoice.HasValue)DecideSeriesReplays(Array.Empty<string>());
        if(IsLocalAiMatch){LeaveLocalAiReview();return;}
        if(!leaveRoom)SendToServer<object>(OnlineProtocol.LeaveReview,null);
        ClearEndReview();
        DuelView = null;
        if (leaveRoom) Disconnect();
        if(!sealedPlayer && !leaveRoom && !IsSpectator && LobbyState?.series?.betweenGames==true && BattlefieldController.IsBattlefieldSceneActive)
        { OnlineLobbyPanel.OpenSideboarding();return; }
        SceneManager.LoadScene(MainSceneName);
    }
    private System.Collections.IEnumerator SaveReceivedReplay(MatchReplay replay,ReplayPayload file)
    {
        if(!savingReplays.Add(replay.matchId))yield break;
        if(EndReview?.matchId==replay.matchId && !seriesOutstanding.Contains(replay.matchId))ReplayChoice=ReplayChoiceState.Saving;
        string directory=ReplayRepository.Root;
        var task=System.Threading.Tasks.Task.Run(()=>file==null?ReplayRepository.Save(replay,directory:directory):ReplayRepository.SaveFile(file.Path,ReplayRepository.DefaultName(replay),directory));
        while(!task.IsCompleted)yield return null;
        savingReplays.Remove(replay.matchId);
        replaySaveChoices.Remove(replay.matchId);
        if(task.IsFaulted){string reason="录像保存失败："+task.Exception.GetBaseException().Message;UnityEngine.Debug.LogWarning(reason);if(FinishSeriesItem(replay.matchId,false)){file?.Dispose();yield break;}if(EndReview?.matchId==replay.matchId){leaveAfterReplaySave=null;endReplay=replay;endReplayFile=file;ReplayChoice=ReplayChoiceState.Failed;endReplayChoice=null;EndReplayStatus=reason;}else file?.Dispose();yield break;}
        ForgetReplay(replay.matchId);
        file?.Dispose();ReplayRepository.NotifyChanged();
        if(FinishSeriesItem(replay.matchId,true))yield break;
        if(EndReview?.matchId==replay.matchId){EndReplayStatus="录像已保存";ReplayChoice=ReplayChoiceState.Saved;FinishReplayDeparture();}
    }
}
