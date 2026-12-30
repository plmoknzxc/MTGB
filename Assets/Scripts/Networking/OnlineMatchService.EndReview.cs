using System;
using UnityEngine.SceneManagement;

public sealed partial class OnlineMatchService
{
    public OnlineMatchEndedMessage EndReview { get; private set; }
    public string EndReplayStatus { get; private set; }
    public bool EndReplayDecided => endReplayChoice.HasValue || IsSpectator || EndReview?.aborted == true;
    public enum ReplayChoiceState { Undecided, Waiting, Saving, Saved, Skipped, Unavailable, Failed }
    public ReplayChoiceState ReplayChoice { get; private set; }
    internal bool OffersEndReplay => EndReview!=null && !IsSpectator && !EndReview.aborted &&
        (CurrentPuzzle==null || EndReview.winnerSeat==1);
    internal bool CanRequestEndReplay => EndReview!=null && (endReplay!=null || expectedReplays.Contains(EndReview.matchId) || decodingReplays.Contains(EndReview.matchId));
    private bool? endReplayChoice;
    private MatchReplay endReplay;
    private ReplayPayload endReplayFile;
    private readonly System.Collections.Generic.Dictionary<string,bool> replaySaveChoices=new();
    private readonly System.Collections.Generic.HashSet<string> savingReplays=new();
    private Action leaveAfterReplaySave;
    internal bool IsSealedPlayer => !IsSpectator && (SealedPool.Supports(LobbyState?.config?.formatId)
        || LobbyState?.config?.commanderDraft == true);

    private void BeginEndReview(OnlineMatchEndedMessage ended)
    {
        ClearEndReview();
        EndReview = ended;
        endReplayChoice = OffersEndReplay && GamePreferences.AutoSaveReplays ? true : (bool?)null;
        ReplayChoice = endReplayChoice==true ? ReplayChoiceState.Waiting : ReplayChoiceState.Undecided;
        EndReplayStatus = !OffersEndReplay ? "" : endReplayChoice==true ? "录像接收后自动保存" : "是否保存本局录像？";
        if (IsSealedPlayer && ended != null) StartCoroutine(ReturnSealedPlayer(ended));
    }

    private System.Collections.IEnumerator ReturnSealedPlayer(OnlineMatchEndedMessage ended)
    {
        yield return new UnityEngine.WaitForSecondsRealtime(4);
        if (EndReview == ended && IsSealedPlayer) LeaveEndReview(false);
    }

    private void ClearEndReview()
    {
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
        if (!OffersEndReplay || ReplayChoice==ReplayChoiceState.Saving || ReplayChoice==ReplayChoiceState.Saved) return;
        if (save && !CanRequestEndReplay)
        { MarkEndReplayUnavailable("录像不可用，可以继续查看或离开"); return; }
        endReplayChoice = save;
        EndReplayStatus = save ? "正在接收录像，完成后保存…" : "本局录像不保存";
        ReplayChoice=save ? ReplayChoiceState.Waiting : ReplayChoiceState.Skipped;
        if (!save) { FinishReplayDeparture();return; }
        if (endReplay == null) return;
        var ready=endReplay;var file=endReplayFile;endReplay=null;endReplayFile=null;
        replaySaveChoices.Remove(ready.matchId);StartCoroutine(SaveReceivedReplay(ready,file));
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
        if(!sealedPlayer && WaitForChosenSave(()=>LeaveEndReview(leaveRoom)))return;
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
        if(EndReview?.matchId==replay.matchId)ReplayChoice=ReplayChoiceState.Saving;
        string directory=ReplayRepository.Root;
        var task=System.Threading.Tasks.Task.Run(()=>file==null?ReplayRepository.Save(replay,directory:directory):ReplayRepository.SaveFile(file.Path,ReplayRepository.DefaultName(replay),directory));
        while(!task.IsCompleted)yield return null;
        savingReplays.Remove(replay.matchId);
        replaySaveChoices.Remove(replay.matchId);
        if(task.IsFaulted){string reason="录像保存失败："+task.Exception.GetBaseException().Message;UnityEngine.Debug.LogWarning(reason);if(EndReview?.matchId==replay.matchId){leaveAfterReplaySave=null;endReplay=replay;endReplayFile=file;ReplayChoice=ReplayChoiceState.Failed;endReplayChoice=null;EndReplayStatus=reason;}else file?.Dispose();yield break;}
        file?.Dispose();ReplayRepository.NotifyChanged();
        if(EndReview?.matchId==replay.matchId){EndReplayStatus="录像已保存";ReplayChoice=ReplayChoiceState.Saved;FinishReplayDeparture();}
    }
}
