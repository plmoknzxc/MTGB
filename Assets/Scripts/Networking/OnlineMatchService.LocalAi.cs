using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;
using UnityEngine.SceneManagement;

public sealed partial class OnlineMatchService
{
    private OnlineMatchSession localAiSession;
    private OnlineMatchSession preparedPuzzle;
    private string preparedOpening;
    private Coroutine preparingPuzzle;
    public bool IsLocalAiMatch { get; private set; }
    public LocalPuzzle CurrentPuzzle { get; private set; }
    internal bool? EditingCurrentPuzzle { get; private set; }
    private LocalPuzzle revisedPuzzle;
    internal LocalPuzzle PuzzleEditorSource => revisedPuzzle ?? CurrentPuzzle;
    internal static LocalPuzzle ReturnPuzzle { get; private set; }
    internal static bool RetryPuzzleOnReturn { get; private set; }

    public void StartLocalPuzzle(LocalPuzzle puzzle)
    {
        if (IsOnline || IsDisconnecting || IsInMatch || EndReview != null)
            throw new InvalidOperationException("请先退出当前对局或房间。");
        var setup = puzzle.Copy();
        string state = setup.EngineSetup();
        LaunchPuzzle(setup,state);
    }

    private static OnlineRoomConfig PuzzleConfig(LocalPuzzle puzzle) => new OnlineRoomConfig {
        formatId="none", bestOf=1, startingLife=20, firstPlayerSeat=puzzle.firstSide+1
    };

    internal void PreparePuzzleOpening(LocalPuzzle puzzle, GameObject page)
    {
        DiscardPreparedPuzzle();
        preparingPuzzle=StartCoroutine(PrepareWhileVisible());

        IEnumerator PrepareWhileVisible()
        {
            yield return new WaitForSecondsRealtime(.3f);
            if(page!=null && page.activeInHierarchy && !IsInMatch && !IsOnline){
                try{
                    preparedOpening=puzzle.EngineSetup();
                    preparedPuzzle=new OnlineMatchSession(null,new DeckDefinition(),new DeckDefinition(),puzzle.seed,
                        PuzzleConfig(puzzle),"local-puzzle",1,2,true,preparedOpening);
                }
                catch(Exception error){ Debug.LogWarning("残局预载未完成："+error.Message); }
                while(page!=null && page.activeInHierarchy && preparedPuzzle!=null)yield return null;
            }
            preparedPuzzle?.Dispose();preparedPuzzle=null;preparedOpening=null;preparingPuzzle=null;
        }
    }

    private void DiscardPreparedPuzzle()
    {
        if(preparingPuzzle!=null){StopCoroutine(preparingPuzzle);preparingPuzzle=null;}
        preparedPuzzle?.Dispose();preparedPuzzle=null;preparedOpening=null;
    }

    private void LaunchPuzzle(LocalPuzzle setup,string state,bool reuseField=false)
    {
        OnlineMatchSession opening=null;
        if(preparedPuzzle!=null && preparedOpening==state && preparedPuzzle.RandomSeed==setup.seed){
            opening=preparedPuzzle;preparedPuzzle=null;
            opening.BeginPreparedPuzzle();
        }
        DiscardPreparedPuzzle();
        LaunchLocalGame(new DeckDefinition(), new DeckDefinition(), PuzzleConfig(setup), setup.seed, setup, state,opening,reuseField);
    }

    public async Task StartLocalAiMatch(DeckDefinition own, DeckDefinition opponent, bool playFirst=true,
        OnlineRoomConfig settings=null, Func<bool> stillOnSetup=null)
    {
        string format = settings?.formatId ?? own?.format;
        if (DeckCommander.IsFormat(format) && settings?.skipDeckCheck != true) {
            foreach (var deck in new[] {own, opponent}) {
                if (deck == null) throw new ArgumentException("双方都需要选择牌组。");
                var inspecting = CloneDeck(deck);
                inspecting.format = format;
                var result = await DeckCommanderInspector.Inspect(inspecting);
                if (stillOnSetup != null && !stillOnSetup()) return;
                if (result.error != null || !string.IsNullOrEmpty(result.problem))
                    throw new ArgumentException((deck == own ? "你的卡组：" : "AI 卡组：") + DeckCommanderInspector.Status(result));
            }
        }
        StartLocalDuel(own, opponent, playFirst, settings, null, null);
    }

    internal SealedPool LocalPracticePool { get; private set; }
    private SealedPool practiceOpponentPool;
    private DeckDefinition practiceOpponentDeck;
    internal DeckDefinition PracticeDeck { get; private set; }

    internal void PrepareDraftRoom(SealedPool pool, SealedPool opponent)
    {
        var ownDeck=pool.Suggest();
        var otherDeck=opponent.Suggest();
        LocalPracticePool=pool;
        practiceOpponentPool=opponent;
        PracticeDeck=ownDeck;
        practiceOpponentDeck=otherDeck;
    }

    internal void LeavePracticeRoom()
    {
        LocalPracticePool = practiceOpponentPool = null;
        PracticeDeck = practiceOpponentDeck = null;
    }

    internal void SetPracticeDeck(DeckDefinition deck)
    {
        if (!LocalPracticePool.Accepts(deck, out var error)) throw new ArgumentException(error);
        PracticeDeck = CloneDeck(deck);
    }

    public void StartLocalSealed(SealedPool pool, DeckDefinition deck)
    {
        var opponentPool = pool == LocalPracticePool ? practiceOpponentPool : SealedPool.Open(pool.format, pool.boosterSets);
        var opponentDeck = pool == LocalPracticePool ? practiceOpponentDeck : opponentPool.Suggest();
        StartLocalDuel(deck, opponentDeck, true,
            new OnlineRoomConfig { formatId = pool.format, sealedBoosters = pool.boosterSets, draftDoublePick = pool.draftDoublePick, firstPlayerSeat = 0 }, pool, opponentPool);
        LocalPracticePool = pool;
        practiceOpponentPool = opponentPool;
        practiceOpponentDeck = opponentDeck;
        PracticeDeck = CloneDeck(deck);
    }

    private void StartLocalDuel(DeckDefinition own, DeckDefinition opponent, bool playFirst, OnlineRoomConfig settings,
        SealedPool ownPool, SealedPool opponentPool)
    {
        if(IsOnline||IsDisconnecting||IsInMatch||EndReview!=null)
            throw new InvalidOperationException("请先结束当前对局或退出联机房间。");
        if(settings?.twoHeadedGiant==true)
            throw new ArgumentException("双头巨人需要为四个席位选择牌组。");
        if(own==null||opponent==null||own.cards==null||opponent.cards==null||settings?.skipDeckCheck != true && (own.cards.Count==0||opponent.cards.Count==0))
            throw new ArgumentException("双方都需要选择已保存的非空卡组。");
        ClearEndReview();
        string format=settings?.formatId??own.format;
        int life=settings?.startingLife??(format=="brawl"?25:20);
        if(!SealedPool.Supports(format) && Array.IndexOf(DeckFormatLegality.OnlineKeys,format)<0)throw new ArgumentException("请选择支持的本地赛制。");
        if(life<1||life>200)throw new ArgumentException("初始生命必须在1至200之间。");
        int first=settings?.firstPlayerSeat??(playFirst?1:2);
        if(first<0||first>2)throw new ArgumentException("无效的先手设置。");
        var config=new OnlineRoomConfig{formatId=format,startingLife=life,firstPlayerSeat=first==0?UnityEngine.Random.Range(1,3):first,
            bestOf=1,noCommanderBanlist=DeckCommander.IsFormat(format) && settings?.noCommanderBanlist==true,
            skipDeckCheck=settings?.skipDeckCheck==true,noShuffle=settings?.noShuffle==true,planechase=settings?.planechase==true};
        if (ownPool != null) {
            config.draftDoublePick = ownPool.draftDoublePick;
            config.sealedBoosters = SealedPool.Recipe(ownPool.format, ownPool.boosterSets);
            config.minimumMainDeckSize = SealedPool.Minimum;
            config.maximumSideboardSize = OnlineMessageGuard.MaxDeckCards;
        }
        if(!ValidateDeck(own,config,out string ownError,ownPool))throw new ArgumentException("你的卡组："+ownError);
        if(!ValidateDeck(opponent,config,out string aiError,opponentPool))throw new ArgumentException("AI 卡组："+aiError);
        int seed = UnityEngine.Random.Range(1,int.MaxValue);
#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN
        if (ownPool == null && config.formatId == "none" && config.startingLife == 20 &&
            !config.planechase && !config.noShuffle && CanUseSaPracticeDeck(own) && CanUseSaPracticeDeck(opponent))
        {
            LaunchSaDuel(own, opponent, config, seed);
            return;
        }
#endif
        if(!File.Exists(Path.Combine(ForgeCardCatalog.Root,"classes/mtgb/bridge/ForgeBridge$BridgeAiPlayer.class")))
            throw new InvalidOperationException("本地 AI 运行资源尚未更新。");
        LaunchLocalGame(own, opponent, config, seed, null, null);
    }

    public Task StartLocalCommanderMatch(DeckDefinition[] selected, OnlineRoomConfig config, Func<bool> stillOnSetup)
    {
        if (config?.formatId != "commander") throw new ArgumentException("请选择指挥官赛制。");
        return StartLocalFourSeatMatch(selected, config, stillOnSetup);
    }

    public async Task StartLocalFourSeatMatch(DeckDefinition[] selected, OnlineRoomConfig config, Func<bool> stillOnSetup, int humanSeat = 1)
    {
        if (selected?.Length != 4 || config?.PlayerCapacity != 4 || config.firstPlayerSeat < 1 || config.firstPlayerSeat > 4)
            throw new ArgumentException("请为四个席位选择牌组。");
        if (humanSeat < 1 || humanSeat > 4) throw new ArgumentOutOfRangeException(nameof(humanSeat));
        if (config.twoHeadedGiant && !OnlineRoomConfig.AllowsGiant(config.formatId))
            throw new ArgumentException("此赛制不支持双头巨人。");
        int firstSeat = config.firstPlayerSeat;
        bool skipDeckCheck = config.skipDeckCheck;
        config = SanitizeRoomConfig(config);
        config.skipDeckCheck = skipDeckCheck;
        config.firstPlayerSeat = firstSeat;
        bool Busy() => IsOnline || IsDisconnecting || IsInMatch || EndReview != null;
        if (Busy()) throw new InvalidOperationException("请先退出当前对局或房间。");
        var decks = selected.Select(CloneDeck).ToArray();
        for (int i = 0; i < decks.Length; i++) {
            var deck = decks[i];
            if (deck != null) deck.format = config.formatId;
            string prefix = $"席位 {i + 1}：";
            if (!ValidateDeck(deck, config, out string error))
                throw new ArgumentException(prefix + error);
            if (!config.skipDeckCheck && config.formatId == "commander") {
                if (!ValidateCommanderBracket(deck, config, out error)) throw new ArgumentException(prefix + error);
                var commander = await DeckCommanderInspector.Inspect(deck);
                if (!stillOnSetup()) return;
                if (commander.error != null || !string.IsNullOrEmpty(commander.problem))
                    throw new ArgumentException(prefix + DeckCommanderInspector.Status(commander));
            }
            if (!config.skipDeckCheck && DeckCompanion.Has(deck)) {
                var companion = await DeckCompanionInspector.Inspect(deck);
                if (!stillOnSetup()) return;
                if (!companion.Allows(deck)) throw new ArgumentException(prefix + DeckCompanionInspector.Status(companion,false));
            }
        }
        if (!config.skipDeckCheck && config.twoHeadedGiant && config.formatId != "commander") {
            for (int i = 0; i < 4; i += 2)
                if (!ValidateTeamCopies(decks[i], decks[i + 1], config.formatId, out var error))
                    throw new ArgumentException(OnlineRoomConfig.GiantLabel(i + 1) + "：" + error);
        }
        if (Busy() || !stillOnSetup()) return;
        int seed = UnityEngine.Random.Range(1,int.MaxValue);
        var bots = Enumerable.Range(1,4).Where(seat => seat != humanSeat).ToArray();
        var session = new OnlineMatchSession(null,decks,seed,config,"local-ai",1,localPractice:true,aiSeats:bots);
        LaunchLocalGame(decks[humanSeat - 1],decks[bots[0] - 1],config,seed,null,null,session,humanSeat:humanSeat);
    }

    internal bool IsRogueMatch { get; private set; }
    private static bool CanUseSaPracticeDeck(DeckDefinition deck)
    {
        if (deck.companion != null || deck.commanders?.Count > 0 || deck.sideboard?.Count > 0 ||
            deck.attractions?.Count > 0 || deck.contraptions?.Count > 0 || deck.cards == null) return false;
        long total = 0;
        foreach (var entry in deck.cards)
        {
            if (entry == null || entry.count <= 0 || entry.setCode?.Trim() != "M10" ||
                entry.collectorNumber?.Trim() is not ("246" or "203" or "172" or "173" or "217" or "61" or "234"))
                return false;
            total += entry.count;
        }
        return total >= 7 && total <= 250;
    }

    private void LaunchSaDuel(DeckDefinition own, DeckDefinition opponent, OnlineRoomConfig config, int seed)
    {
        var session = new OnlineMatchSession(null, new[] { own, opponent }, seed, config,
            "local-sa", 1, aiSeat: 2, localPractice: true, saPractice: true);
        LeavePracticeRoom();
        LaunchLocalGame(own, opponent, config, seed, null, null, session);
    }

    internal void EnterRogueBattle(OnlineMatchSession session, OnlineRoomConfig config)
    {
        if (session == null || !session.Ready || !session.IsRogue) throw new InvalidOperationException("远征对局尚未就绪。");
        IsRogueMatch=true;
        LaunchLocalGame(new DeckDefinition(),new DeckDefinition(),config,session.RandomSeed,null,null,session);
    }
    private void LaunchLocalGame(DeckDefinition own, DeckDefinition opponent, OnlineRoomConfig config, int seed, LocalPuzzle puzzle, string puzzleState,
        OnlineMatchSession opening=null,bool reuseField=false,int humanSeat=1)
    {
        string playerName=OnlineClientProfileStore.Load(currentProfileId).displayName;
        if(string.IsNullOrWhiteSpace(playerName))playerName=OnlineClientProfileStore.DefaultDisplayName(currentProfileId);
        var session=opening??new OnlineMatchSession(null,CloneDeck(own),CloneDeck(opponent),seed,config,puzzle == null ? "local-ai" : "local-puzzle",1,2,true,puzzleState);
        string id=session.MatchId;
        CurrentPuzzle=puzzle;
        puzzleOpening=puzzleState;
        localAiSession=session;IsLocalAiMatch=true;IsInMatch=true;IsPreparingMatch=false;
        localPlayerCapacity=config.PlayerCapacity;LocalSeat=humanSeat;matchId=id;currentRoomId="本地 AI";clientRegisteredDeck=CloneDeck(own);
        LobbyState=new OnlineLobbyState{roomId="local-ai",config=config,players=new List<OnlineLobbyPlayer>()};
        for (int seat=1; seat<=config.PlayerCapacity; seat++) {
            bool bot=seat!=humanSeat;
            string name=bot ? "AI" : playerName;
            if(bot && session.IsRogue && !string.IsNullOrWhiteSpace(session.RogueOpponent)) name=session.RogueOpponent;
            LobbyState.players.Add(new OnlineLobbyPlayer {seat=seat,isAi=bot,displayName=name,connected=true,hasDeck=true,ready=true});
        }
        OnlinePlayerContext.SetLocalPlayer(LocalSeat);actionGate.SetConnected(true);ForgeView=session.GetView(LocalSeat);NotifyInteractionStateChanged();
        if(puzzle!=null)PuzzleSceneTransition.Show(PuzzleSceneTransition.Destination.Battlefield,"正在载入残局…");
        if(reuseField)PuzzleTimelineRevision++;
        ForgeBattlefieldController.Open(this,reload:puzzle!=null && !reuseField && ForgeBattlefieldController.IsBattlefieldSceneActive);
    }

    private void SubmitLocalAiChoice(int option,int[] order,bool concede)
    {
        if(localAiSession==null||!IsInMatch||EditingCurrentPuzzle.HasValue||PuzzleUndoPending)return;
        var board=ForgeView?.forge;
        var request=board?.awaitingInput==true?board.request:null;
        if (!ApplyLocalAction(new GameAction{type=concede?GameActionType.Concede:GameActionType.ConfirmChoice,
            playerId=LocalSeat,sourceObjectId=request?.requestId??0,optionId=option,
            optionIds=order==null?new List<int>():new List<int>(order)})) return;
        if(CurrentPuzzle!=null && !concede && request!=null)RecordPuzzleInput(board,option,order);
        // The last human leaving practice ends the recording at their concession.
        // If that concession decides the game, let Forge report the actual winner.
        if (concede && localPlayerCapacity == 4 && !board.twoHeadedGiant && board.players.Count(p => !p.eliminated && p.seat != LocalSeat) > 1
            && !(board.commanderEvent == OnlineRoomConfig.Loki && board.lokiSeat == LocalSeat))
            FinishLocalAiMatch(new OnlineMatchEndedMessage { localPlayerConceded=true, reason="你已认输" });
    }

    private bool ApplyLocalAction(GameAction action)
    {
        var result = localAiSession.ApplyAction(action);
        if (!result.accepted) SetStatus(result.error);
        ForgeView = localAiSession.GetView(LocalSeat);
        NotifyInteractionStateChanged();
        return result.accepted;
    }

    private void UpdateLocalAiMatch()
    {
        if(localAiSession==null||!IsInMatch||EditingCurrentPuzzle.HasValue)return;
        bool changed=localAiSession.Poll();
        if(changed){
            ForgeView=localAiSession.GetView(LocalSeat);
            if(CurrentPuzzle!=null)CompletePuzzleInput(ForgeView.forge);
        }
        bool failed=!string.IsNullOrEmpty(localAiSession.Failure);
        if(!failed&&!localAiSession.Outcome.isFinished){
            if(CurrentPuzzle!=null)UpdatePuzzleUndo();
            return;
        }
        FinishLocalAiMatch(new OnlineMatchEndedMessage{aborted=failed,
            winnerSeat=failed?0:localAiSession.Outcome.winnerPlayerId,
            reason=failed?localAiSession.Failure:localAiSession.Outcome.message});
    }

    private void FinishLocalAiMatch(OnlineMatchEndedMessage ended)
    {
        ReleasePuzzleCheckpoint();
        ended.matchId=localAiSession.MatchId;
        ended.finalView=ForgeView;
        ended.ownDeck=CloneDeck(clientRegisteredDeck);
        IsInMatch=false;BeginEndReview(ended);actionGate.SetConnected(false);NotifyInteractionStateChanged();
        if(OffersEndReplay){
            try{var recording=localAiSession.CompleteReplay(LobbyState.players.Select(p=>p.displayName).ToArray(),1,1,ended.winnerSeat,ended.reason);
                StartCoroutine(ReceiveLocalAiRecording(recording));}
            catch(Exception error){MarkEndReplayUnavailable("录像生成失败："+error.Message);}
        }
        localAiSession.Dispose();localAiSession=null;
        MatchEnded?.Invoke(ended);
    }

    private IEnumerator ReceiveLocalAiRecording(RecordedMatchReplay recording)
    {
        string id=recording.Metadata.matchId;expectedReplays.Add(id);
        var task=Task.Run(()=>{using(recording)return recording.Prepare();});
        while(!task.IsCompleted)yield return null;
        expectedReplays.Remove(id);
        if(task.IsFaulted){replaySaveChoices.Remove(id);if(EndReview?.matchId==id)MarkEndReplayUnavailable("录像生成失败："+task.Exception.GetBaseException().Message);yield break;}
        try{if(!ReceiveEndReviewReplay(recording.Metadata,task.Result))task.Result.Dispose();}
        catch(Exception error){task.Result.Dispose();if(EndReview?.matchId==id)MarkEndReplayUnavailable("录像读取失败："+error.Message);}
    }

    private void LeaveLocalAiReview()
    {
        if (CurrentPuzzle != null) { LeavePuzzle(false); return; }
        RogueCampaignPanel.ReturnToCampaign = IsRogueMatch;
        StopLocalAiMatch();ClearEndReview();ForgeView=null;LobbyState=null;LocalSeat=0;matchId="";
        actionGate.SetConnected(false);SceneManager.LoadScene(MainSceneName);
    }

    private void StopLocalAiMatch()
    {
        IsRogueMatch=false;
        ReleasePuzzleCheckpoint();puzzleHistory.Clear();lastPuzzleDecision=pendingPuzzleInput=targetDraftStart=-1;
        targetPaymentContext=-1;puzzleOpening=null;PuzzleUndoMessage=null;
        localAiSession?.Dispose();localAiSession=null;IsLocalAiMatch=false;CurrentPuzzle=null;
        revisedPuzzle=null;EditingCurrentPuzzle=null;
    }

    internal void OpenPuzzleEditorFromMatch(bool modify)
    {
        if (CurrentPuzzle == null || EditingCurrentPuzzle.HasValue || (!IsInMatch && EndReview == null)) return;
        // Editing replaces a pending navigation choice, but the replay save itself continues.
        leaveAfterReplaySave = null;
        EditingCurrentPuzzle = modify;
        ReleasePuzzleCheckpoint();
        localAiSession?.SetPuzzleEditorPaused(true);
        PuzzleSceneTransition.Show(PuzzleSceneTransition.Destination.Menu,"正在打开残局编辑器…");
        SceneManager.LoadScene(MainSceneName);
    }

    internal void ReturnFromPuzzleEditor(LocalPuzzle saved = null, bool replayPuzzle = false)
    {
        if (EditingCurrentPuzzle is not bool modify) return;
        if (saved != null && (modify || replayPuzzle)) revisedPuzzle = saved.Copy();
        EditingCurrentPuzzle = null;
        PuzzleSceneTransition.Show(PuzzleSceneTransition.Destination.Battlefield,"正在返回残局…");
        if (replayPuzzle)
        {
            // Keep the result visible if a previously requested replay is still saving.
            if (WaitForChosenSave(() => LeavePuzzle(true))) ForgeBattlefieldController.Open(this);
            else LeavePuzzle(true);
            return;
        }
        localAiSession?.SetPuzzleEditorPaused(false);
        ForgeBattlefieldController.Open(this);
    }

    public void LeavePuzzle(bool retry)
    {
        if (CurrentPuzzle == null) return;
        if(WaitForChosenSave(()=>LeavePuzzle(retry)))return;
        if(retry)
        {
            var setup=PuzzleEditorSource.Copy();
            try
            {
                bool reuseField=revisedPuzzle==null && ForgeBattlefieldController.IsBattlefieldSceneActive;
                string state=revisedPuzzle==null ? puzzleOpening : setup.EngineSetup();
                ClearEndReview();StopLocalAiMatch();
                LaunchPuzzle(setup,state,reuseField);
                return;
            }
            catch(Exception error)
            {
                // Reopen the library if the edited setup or the worker cannot start.
                ReturnPuzzle=setup;
                Debug.LogWarning("残局重开失败："+error.Message);
            }
        }
        else ReturnPuzzle = PuzzleEditorSource;
        RetryPuzzleOnReturn = retry;
        PuzzleSceneTransition.Show(PuzzleSceneTransition.Destination.Menu,retry?"正在重新开始…":"正在返回残局列表…");
        DiscardPreparedPuzzle();ClearEndReview(); StopLocalAiMatch();
        IsInMatch = false; IsPreparingMatch = false; ForgeView = null; LobbyState = null; LocalSeat = 0; matchId = "";
        actionGate.SetConnected(false);
        SceneManager.LoadScene(MainSceneName);
    }

    internal static LocalPuzzle TakeReturningPuzzle(out bool retry)
    {
        var puzzle = ReturnPuzzle; retry = RetryPuzzleOnReturn;
        ReturnPuzzle = null; RetryPuzzleOnReturn = false;
        return puzzle;
    }
}
