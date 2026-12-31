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
        if (settings?.skipDeckCheck != true)
        {
            foreach (var deck in new[] { own, opponent })
            {
                if (!DeckCompanion.Has(deck)) continue;
                var check = await DeckCompanionInspector.Inspect(deck, format);
                if (stillOnSetup != null && !stillOnSetup()) return;
                if (!check.Allows(deck))
                    throw new ArgumentException((deck == own ? "你的卡组：" : "AI 卡组：") + DeckCompanionInspector.Status(check, false));
            }
        }
        StartLocalDuel(own, opponent, playFirst, settings, null, null);
    }

    // Preserve each seat's original pool and registration, including unused cards, across games.
    private (SealedPool[] pools, DeckDefinition[] decks, int[] order, List<DraftResult> history) practiceRoom, parkedRoom;
    internal int[] PracticeOrder => practiceRoom.order;
    internal List<DraftResult> PracticeHistory => practiceRoom.history;
    private int[] PracticeGroup() {
        int split=CommanderDraft.FirstTable(PracticeOrder.Length);
        var group=Array.IndexOf(PracticeOrder,1)<split ? PracticeOrder.Take(split) : PracticeOrder.Skip(split);
        return group.OrderBy(s=>s!=1).ToArray();
    }
    internal void ChangePracticeTable(int target) {
        if(IsInMatch || PracticeOrder==null || target<2 || target>PracticeOrder.Length || PracticeGroup().Contains(target))return;
        int a=Array.IndexOf(PracticeOrder,1), b=Array.IndexOf(PracticeOrder,target);
        (PracticeOrder[a],PracticeOrder[b])=(PracticeOrder[b],PracticeOrder[a]);
    }
    internal SealedPool LocalPracticePool => practiceRoom.pools?[0];
    internal DeckDefinition PracticeDeck => practiceRoom.decks?[0];
    internal void ParkPracticeRoom()
    {
        if(LocalPracticePool==null)return;
        parkedRoom=practiceRoom;
        LeavePracticeRoom();
    }
    internal bool ResumePracticeRoom()
    {
        if(parkedRoom.pools==null)return false;
        practiceRoom=parkedRoom;
        parkedRoom=default;
        return true;
    }

    internal void PrepareLocalDraft(LimitedDraft draft)
    {
        var own=draft.Pool(0);
        if (own.GroupedDraft)
            PrepareDraftRoom(Enumerable.Range(0,draft.Seats).Select(i=>i==0?own:draft.Pool(i)).ToArray());
        else PrepareDraftRoom(own,draft.Pool(draft.GuestSeat));
    }

    internal void PrepareDraftRoom(params SealedPool[] pools)
    {
        if (pools.Length==0 || pools.Length!=(pools[0].GroupedDraft ? pools[0].draftSeats : 2))
            throw new ArgumentException("轮抽对战席位不完整。");
        var order=pools[0].GroupedDraft ? CommanderDraft.Arrange(pools.Length,s=>s==1,new System.Random()) : null;
        practiceRoom=(pools,pools.Select(pool=>pool.Suggest()).ToArray(),order,new List<DraftResult>());
    }

    internal void LeavePracticeRoom() => practiceRoom=default;

    internal void SetPracticeDeck(DeckDefinition deck)
    {
        if (!LocalPracticePool.Accepts(deck, out var error)) throw new ArgumentException(error);
        practiceRoom.decks[0] = CloneDeck(deck);
    }

    public void StartLocalSealed(SealedPool pool, DeckDefinition deck)
    {
        if (pool.GroupedDraft) {
            if (IsOnline || IsDisconnecting || IsInMatch || EndReview != null)
                throw new InvalidOperationException("请先退出当前对局或房间。");
            if (pool != LocalPracticePool || practiceRoom.pools?.Length != pool.draftSeats || PracticeOrder==null)
                throw new InvalidOperationException("缺少本次轮抓的牌池。");
            var group=PracticeGroup();
            var decks=new DeckDefinition[group.Length];
            for (int i=0;i<decks.Length;i++) {
                int index=group[i]-1;
                var registration=i==0 ? deck : practiceRoom.decks[index];
                var source=practiceRoom.pools[index];
                if (source.format!=pool.format || source.draftSeats!=pool.draftSeats ||
                    !source.boosterSets.SequenceEqual(pool.boosterSets) || !source.HasValidPackList())
                    throw new ArgumentException($"席位 {i+1} 的轮抽牌池不匹配。");
                if (!OnlineMessageGuard.ValidateDeckShape(registration,out var error) || !source.Accepts(registration,out error))
                    throw new ArgumentException($"席位 {i+1}：{error}");
                decks[i]=pool.format==LimitedDraft.Commander ? CommanderDraft.BattleDeck(registration) : registration;
            }
            LaunchLocalFour(decks,DraftBattleConfig(pool,decks.Length),1);
            practiceRoom.decks[0]=CloneDeck(deck);
            return;
        }
        var opponentPool = pool == LocalPracticePool ? practiceRoom.pools[1] : SealedPool.Open(pool.format, pool.boosterSets);
        var opponentDeck = pool == LocalPracticePool ? practiceRoom.decks[1] : opponentPool.Suggest();
        StartLocalDuel(deck, opponentDeck, true,
            new OnlineRoomConfig { formatId = pool.format, sealedBoosters = pool.boosterSets, draftDoublePick = pool.draftDoublePick, draftSeats = pool.draftSeats, firstPlayerSeat = 0 }, pool, opponentPool);
        practiceRoom=(new[]{pool,opponentPool},new[]{CloneDeck(deck),opponentDeck},null,null);
    }

    // Derive the battle from validated registrations. Lobby and battle counts differ.
    private static OnlineRoomConfig DraftBattleConfig(SealedPool pool,int count)
    {
        int first=UnityEngine.Random.Range(1,count+1);
        if (pool.format==LimitedDraft.Commander) return CommanderDraftBattleConfig(first,count);
        return new OnlineRoomConfig {
            formatId=pool.format,sealedBoosters=pool.boosterSets,draftSeats=pool.draftSeats,
            conspiracyTableSize=count,firstPlayerSeat=first,startingLife=20,bestOf=1,
            minimumMainDeckSize=SealedPool.Minimum,maximumSideboardSize=OnlineMessageGuard.MaxDeckCards
        };
    }

    internal static bool CanUseSaConspiracy(OnlineRoomConfig config,DeckDefinition[] decks)
    {
        if (!config.ConspiracyDraft || config.draftPod || config.draftDoublePick || config.commanderDraft ||
            config.conspiracyTableSize is <2 or >5 || decks.Length!=config.conspiracyTableSize ||
            !LimitedDraft.ValidSeats(config.draftSeats) || !LimitedDraft.ValidProduct(config.formatId,config.sealedBoosters) ||
            config.startingLife!=20 || config.bestOf!=1 || config.firstPlayerSeat<1 || config.firstPlayerSeat>decks.Length ||
            config.twoHeadedGiant || config.planechase || config.skipDeckCheck || config.noShuffle || config.useAnte ||
            config.localTable!=null || !string.IsNullOrEmpty(config.publicTable) ||
            config.minimumMainDeckSize!=SealedPool.Minimum || config.maximumSideboardSize!=OnlineMessageGuard.MaxDeckCards) return false;
        var seen=new HashSet<int>();
        foreach (var deck in decks) {
            int seat=deck?.draftSetup?.seat ?? 0;
            if (seat<1 || seat>config.draftSeats || !seen.Add(seat)) return false;
        }
        return CanUseSaDecks(config,true,false,decks);
    }

    internal static OnlineRoomConfig CommanderDraftBattleConfig(int firstSeat, int count=4) => new OnlineRoomConfig {
        formatId="commander", commanderDraft=true, commanderTableSize=count, firstPlayerSeat=firstSeat, startingLife=40, bestOf=1,
        minimumMainDeckSize=CommanderDraft.Minimum, maximumSideboardSize=0
    };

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
            skipDeckCheck=settings?.skipDeckCheck==true,noShuffle=settings?.noShuffle==true,planechase=settings?.planechase==true,
            localTable=settings?.localTable};
        if (ownPool != null) {
            config.draftDoublePick = ownPool.draftDoublePick;
            config.draftSeats = ownPool.draftSeats;
            config.sealedBoosters = SealedPool.Recipe(ownPool.format, ownPool.boosterSets);
            config.minimumMainDeckSize = SealedPool.Minimum;
            config.maximumSideboardSize = OnlineMessageGuard.MaxDeckCards;
        }
        if(!ValidateDeck(own,config,out string ownError,ownPool))throw new ArgumentException("你的卡组："+ownError);
        if(!ValidateDeck(opponent,config,out string aiError,opponentPool))throw new ArgumentException("AI 卡组："+aiError);
        int seed = UnityEngine.Random.Range(1,int.MaxValue);
        if (!CanStartSaDuel(config, own, opponent, ownPool, opponentPool))
            throw new ArgumentException(SaOpeningError());
        LaunchSaDuel(own, opponent, config, seed);
    }

    public Task StartLocalCommanderMatch(DeckDefinition[] selected, OnlineRoomConfig config, Func<bool> stillOnSetup)
    {
        if (config?.formatId != "commander") throw new ArgumentException("请选择指挥官赛制。");
        return StartLocalFourSeatMatch(selected, config, stillOnSetup);
    }

    public async Task StartLocalFourSeatMatch(DeckDefinition[] selected, OnlineRoomConfig config, Func<bool> stillOnSetup, int humanSeat = 1)
    {
        int seats = config?.PlayerCapacity ?? 0;
        if (seats is < 3 or > 5 || selected?.Length != seats || config.firstPlayerSeat < 1 || config.firstPlayerSeat > seats ||
            config.commanderDraft || config.draftPod || (seats != 4 && !config.AllowsCommanderSize))
            throw new ArgumentException("请为所选人数配置牌组和先手，附加玩法仅支持四人桌。");
        if (humanSeat < 1 || humanSeat > seats) throw new ArgumentOutOfRangeException(nameof(humanSeat));
        if (config.twoHeadedGiant && !OnlineRoomConfig.AllowsGiant(config.formatId))
            throw new ArgumentException("此赛制不支持双头巨人。");
        int firstSeat = config.firstPlayerSeat;
        bool skipDeckCheck = config.skipDeckCheck;
        var table = config.localTable;
        config = SanitizeRoomConfig(config);
        config.localTable = table;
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
                var companion = await DeckCompanionInspector.Inspect(deck, config.formatId);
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
        LaunchLocalFour(decks,config,humanSeat);
    }

    private void LaunchLocalFour(DeckDefinition[] decks, OnlineRoomConfig config, int humanSeat)
    {
        int seed = UnityEngine.Random.Range(1,int.MaxValue);
        var bots = Enumerable.Range(1,decks.Length).Where(seat => seat != humanSeat).ToArray();
        var session = new OnlineMatchSession(null, decks, seed, config, "local-ai", 1, localPractice:true, aiSeats:bots);
        LaunchLocalGame(decks[humanSeat - 1],decks[bots[0] - 1],config,seed,null,null,session,humanSeat:humanSeat);
    }

    internal bool IsRogueMatch { get; private set; }
#if UNITY_EDITOR_WIN
    // Synchronous editor regression only. Never redirect a player build or
    // leave a trial catalog cached for the next regular game.
    private static string stagedTableWorker;
    public static void VerifyStagedTableModes(int batch)
    {
        if (batch <= 0 || stagedTableWorker != null || Application.isPlaying)
            throw new InvalidOperationException("仅可在编辑模式下检查暂存版本。");
        try
        {
            stagedTableWorker = Path.GetFullPath(Path.Combine(Application.dataPath, "..", ".tools",
                "sa-check-current", "worker" + batch, "mtgb-sa.exe"));
            saPrintings = null;
            SaDuelValidation.VerifyTableModes();
        }
        finally
        {
            stagedTableWorker = null;
            saPrintings = null;
        }
    }
#endif
    internal static string SaWorkerPath =>
#if UNITY_EDITOR_WIN
        stagedTableWorker ??
#endif
        Path.Combine(Application.streamingAssetsPath, SaRuntimeFiles.Folder, SaRuntimeFiles.WorkerName(Application.platform));

#if UNITY_STANDALONE_LINUX && UNITY_SERVER && !UNITY_EDITOR
    [System.Runtime.InteropServices.DllImport("libc", EntryPoint = "access")]
    private static extern int SaAccess(string path, int mode);
#endif

    // A draft or sealed duel always requires both authoritative pools, including for an AI seat.
    internal static bool CanStartSaDuel(OnlineRoomConfig config, DeckDefinition own, DeckDefinition opponent,
        SealedPool ownPool, SealedPool opponentPool)
    {
        if (!CanUseSaDuel(config, own, opponent)) return false;
        if (!SealedPool.Supports(config.formatId)) return ownPool == null && opponentPool == null;
        // Check the host's original pools again on rematches and after sideboarding.
        string format = config.formatId;
        bool draft = LimitedDraft.IsDraft(format);
        if (config.draftDoublePick && format != "draft") return false;
        if (LimitedDraft.IsRochester(format) && !LimitedDraft.ValidSeats(config.draftSeats)) return false;
        if (draft && !LimitedDraft.ValidProduct(format, config.sealedBoosters)) return false;
        if (format == SealedPool.FormatId && !SealedPool.ValidRecipe(config.sealedBoosters)) return false;
        var recipe = SealedPool.Recipe(format, config.sealedBoosters);
        int seats = LimitedDraft.TableSeats(format,config.draftDoublePick,config.draftSeats,config.sealedBoosters);
        bool Matches(SealedPool pool, DeckDefinition deck) => pool?.format == format &&
            pool.draftDoublePick == config.draftDoublePick && (!draft || pool.draftSeats == seats) &&
            pool.HasValidPackList() && recipe.SequenceEqual(SealedPool.Recipe(format, pool.boosterSets)) &&
            pool.Accepts(deck, out _);
        return Matches(ownPool, own) && Matches(opponentPool, opponent);
    }

    internal static bool CanUseSaFour(OnlineRoomConfig config, DeckDefinition[] decks)
    {
        if (config == null || decks?.Length != 4 || config.PlayerCapacity != 4) return false;
        if (!config.twoHeadedGiant) return CanUseSaCommander(config, decks);
        if (config.commanderDraft) return false;
#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN || (UNITY_STANDALONE_LINUX && UNITY_SERVER && !UNITY_EDITOR)
        bool commander = config.formatId == "commander";
        return (commander || config.formatId is "none" or "standard" or "pioneer" or "modern" or "premodern" or
                "legacy" or "vintage" or "pauper" or "historic" or "timeless") &&
            config.firstPlayerSeat is >= 1 and <= 4 && config.bestOf == 1 &&
            config.startingLife == OnlineRoomConfig.GiantStartingLife(config.formatId) &&
            string.IsNullOrEmpty(config.commanderEvent) &&
            config.authorizedSeriesPool == null && config.authorizedAuxiliarySeriesPools?.Any(pool => pool != null) != true &&
            !config.draftPod && !config.useAnte &&
            CanUseSaDecks(config, false, commander, decks);
#else
        return false;
#endif
    }

    internal static bool CanUseSaCommander(OnlineRoomConfig config, DeckDefinition[] decks)
    {
#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN || (UNITY_STANDALONE_LINUX && UNITY_SERVER && !UNITY_EDITOR)
        if (config == null || config.formatId is not ("commander" or "duelcommander" or "brawl")) return false;
        bool four = config.formatId == "commander";
        if (config.commanderDraft && (!four || config.skipDeckCheck || config.noShuffle || config.planechase ||
            config.localTable!=null || !string.IsNullOrEmpty(config.commanderEvent) || config.allowCustomContent)) return false;
        int seats = four ? config.commanderTableSize : 2;
        if (four && (seats is < 3 or > 5 || seats != 4 && !config.AllowsCommanderSize)) return false;
        return decks?.Length == seats && config.PlayerCapacity == seats &&
            config.firstPlayerSeat >= 1 && config.firstPlayerSeat <= seats &&
            (four ? config.startingLife == (config.commanderEvent == OnlineRoomConfig.Loki ? 60 : 40) : config.startingLife is >= 1 and <= 200) &&
            (config.bestOf == 1 || (config.formatId == "duelcommander" && config.bestOf is 3 or 5)) &&
            (string.IsNullOrEmpty(config.commanderEvent) ||
                four && config.commanderEvent is OnlineRoomConfig.Arkenstone or OnlineRoomConfig.Heroes or OnlineRoomConfig.Nauctis or OnlineRoomConfig.MiddleEarth or OnlineRoomConfig.Frontier or OnlineRoomConfig.Dragonstorm or OnlineRoomConfig.Pizza or OnlineRoomConfig.Ixalan or OnlineRoomConfig.Loki) &&
            config.authorizedSeriesPool == null && config.authorizedAuxiliarySeriesPools?.Any(pool => pool != null) != true &&
            !config.twoHeadedGiant && !config.draftPod && !config.useAnte &&
            CanUseSaDecks(config, false, true, decks);
#else
        return false;
#endif
    }

    internal static bool CanUseSaDuel(OnlineRoomConfig config, DeckDefinition own, DeckDefinition opponent)
    {
#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN || (UNITY_STANDALONE_LINUX && UNITY_SERVER && !UNITY_EDITOR)
        // ValidateDeck checks format legality before the session starts.
        if (config == null) return false;
        if (config.formatId is "duelcommander" or "brawl") return CanUseSaCommander(config, new[] { own, opponent });
        bool limited = config.formatId is SealedPool.FormatId or "sealed-m12" or "sealed-m13" or "sealed-m14" or
            "draft" or "cube" or LimitedDraft.Rochester or LimitedDraft.RochesterCube or LimitedDraft.Omniscience;
        if (limited && (config.skipDeckCheck || config.minimumMainDeckSize != SealedPool.Minimum ||
            config.maximumSideboardSize != OnlineMessageGuard.MaxDeckCards)) return false;
        return (limited || config.formatId is "none" or "standard" or "pioneer" or "modern" or "premodern" or
                "legacy" or "vintage" or "pauper" or "historic" or "timeless") &&
            config.startingLife is >= 1 and <= 200 && config.firstPlayerSeat is 1 or 2 && config.bestOf is 1 or 3 or 5 &&
            !config.twoHeadedGiant && !config.draftPod &&
            CanRouteSaSeries(config, own, opponent) &&
            CanUseSaDecks(config, limited, false, own, opponent);
#else
        return false;
#endif
    }

    private static bool CanRouteSaSeries(OnlineRoomConfig config, DeckDefinition own, DeckDefinition opponent)
    {
        if (config.authorizedSeriesPool != null) return false;
        var pools = config.authorizedAuxiliarySeriesPools;
        if (!config.useAnte) return pools?.Any(pool => pool != null) != true;
        if (!OnlineRoomConfig.AllowsAnte(config.formatId, config.allowCustomContent) ||
            config.skipDeckCheck || config.localTable != null ||
            own?.cards == null || opponent?.cards == null) return false;
        // Only accept the host's temporary two-seat holdings. The worker never
        // receives an inventory or a list of cards it can add to the registration.
        if (pools != null && pools.Length != 2) return false;
        for (int i = 0; i < 2; ++i)
        {
            var deck = i == 0 ? own : opponent;
            // Ordinary planechase and auxiliary decks are checked by SaTableSetup.
            // They never enter the wager. Keep both registered side decks intact.
            if (DeckRepository.GetTotalCount(deck, false) < 8) return false;
            if (pools?[i] is DeckDefinition pool &&
                (config.bestOf is not (3 or 5) || !HaveSameCardPool(pool, deck) ||
                 !HaveSameEntries(pool.commanders, deck.commanders))) return false;
        }
        return true;
    }

    // Match entry runs on Unity's main thread. Invalidate on an
    // editor rebuild or partial client update, even with domain reload off.
    private static (string path, long workerTime, long workerSize, long tableTime, long tableSize) saFileStamp;
    private static HashSet<string> saPrintings;
    private static string saExpectedDigest;
    internal static string SaDigest => saExpectedDigest;

    internal static string SaOpeningError() => VerifySaWorker()
        ? "请检查对局设置、牌组和特殊牌池是否匹配。"
        : "对局程序缺失或版本不匹配，请检查游戏更新。";

    private static bool CanUseSaDecks(OnlineRoomConfig config, bool limited, bool commander, params DeckDefinition[] decks)
    {
        // Room permission alone does not change the cards. A real DIY card,
        // including a reserve or auxiliary card, still needs its own rules.
        if (config.allowCustomContent)
        {
            var catalog = CardDatabaseRepository.LoadAll();
            if (decks.SelectMany(EnumerateDeckEntries).Any(entry =>
                DeckRepository.ResolveCard(entry, catalog)?.customContent != false)) return false;
        }
        if (!VerifySaWorker()) return false;
        if (decks.Any(DraftConspiracies.Enabled) && (!limited || !NeedsDraftAgendas(config))) return false;
        if (!SaTableSetup.CanRoute(config, decks, saPrintings)) return false;
        if (decks.Any(deck => !CanUseSaPracticeDeck(deck, saPrintings, limited, commander, config))) return false;
        return true;
    }

    internal static Newtonsoft.Json.Linq.JObject SaPuzzleOpening(string localPuzzle)
    {
        if (string.IsNullOrEmpty(localPuzzle) || !VerifySaWorker()) return null;
        var puzzle=Newtonsoft.Json.Linq.JObject.Parse(localPuzzle)["saPuzzle"] as Newtonsoft.Json.Linq.JObject;
        if (puzzle?["rows"] is not Newtonsoft.Json.Linq.JArray rows || rows.Count==0 ||
            rows.Any(row=>!saPrintings.Contains((string)row["printing"]))) return null;
        return puzzle;
    }

    private static bool VerifySaWorker()
    {
        string worker = SaWorkerPath;
        string table = Path.Combine(Path.GetDirectoryName(worker), SaRuntimeFiles.Table);
        if (!File.Exists(worker) || !File.Exists(table)) return false;
#if UNITY_STANDALONE_LINUX && UNITY_SERVER && !UNITY_EDITOR
        if (SaAccess(worker, 1) != 0) return false; // X_OK, including noexec mounts
#endif
        try
        {
            var executable = new FileInfo(worker);
            var catalog = new FileInfo(table);
            var stamp = (worker, executable.LastWriteTimeUtc.Ticks, executable.Length,
                catalog.LastWriteTimeUtc.Ticks, catalog.Length);
            if (saPrintings != null && saFileStamp == stamp) return true;
            saPrintings = SaRuntimeFiles.ReadVerified(worker, out saExpectedDigest);
            saFileStamp = stamp;
            return true;
        }
        catch (InvalidDataException) { return false; }
        catch (IOException) { return false; }
        catch (UnauthorizedAccessException) { return false; }
    }

    // Preserve the physical printing when a source deck uses an alternate
    // title or only the first half of a split card. The campaign save keeps
    // its own names, including those used for rewards and matching carry cards.
    internal static DeckEntry ExpeditionEntry(ExpeditionCard card)
    {
        if (card == null || card.count < 1 || string.IsNullOrEmpty(card.name)) return null;
        string edition = card.edition?.ToUpperInvariant();
        string key = (edition,card.name) switch
        {
            ("TDC","Baldin, Century Herdmaster") => "TDC/110",
            ("SLX","Greymond, Avacyn's Stalwart") => "SLX/18",
            ("SLX","Malik, Grim Manipulator") => "SLX/23",
            ("OM1","Detect Intrusion") => "OM1/28",
            ("M3C","Find") => "M3C/261",
            ("DSK","Unholy Annex") when card.art == 1 => "DSK/118",
            ("DSK","Walk-In Closet") => "DSK/205",
            ("DSK","Dazzling Theater") => "DSK/3",
            ("LTC","Dusk") => "LTC/166",
            _ => null
        };
        if (key != null && !string.IsNullOrEmpty(card.collector) && key != edition + "/" + card.collector)
            return null;
        if (key == null)
        {
            var definition = ExpeditionFlow.Definition(card.name, edition, card.art, card.collector);
            if (definition == null || definition.customContent) return null;
            key = definition.PrintingKey;
        }
        int split = key?.IndexOf('/') ?? -1;
        if (split <= 0 || split == key.Length - 1) return null;
        return new DeckEntry { setCode = key.Substring(0,split), collectorNumber = key.Substring(split+1), count = card.count };
    }

    private static DeckDefinition ExpeditionDeckForMatch(ExpeditionDeck source)
    {
        if (source?.sections == null) return null;
        var result = new DeckDefinition { format = "none" };
        foreach (var section in source.sections)
        {
            if (section?.name == "Planes") continue;
            if (section?.cards == null || section.name is not ("Main" or "Commander")) return null;
            foreach (var card in section.cards)
            {
                var entry = ExpeditionEntry(card);
                if (entry == null) return null;
                (section.name == "Main" ? result.cards : result.commanders).Add(entry);
            }
        }
        return result;
    }

    private static readonly HashSet<string> SaBattleTraits = new(StringComparer.Ordinal)
    {
        "rogue_aether_continuum_engine_1.txt",
        "rogue_aether_continuum_engine_2.txt",
        "rogue_aether_continuum_engine_3.txt",
        "rogue_aether_restoration_chamber_1.txt",
        "rogue_aether_restoration_chamber_2.txt",
        "rogue_aether_restoration_chamber_3.txt",
        "rogue_aether_restoration_chamber_4.txt",
        "rogue_chest_banner_of_champions.txt",
        "rogue_chest_banner_of_fervor.txt",
        "rogue_chest_banner_of_stensia.txt",
        "rogue_chest_banner_of_war.txt",
        "rogue_chest_charm_of_wilderness.txt",
        "rogue_chest_idol_of_embers.txt",
        "rogue_chest_idol_of_ivory.txt",
        "rogue_chest_omen_of_nightmares.txt",
        "rogue_chest_relic_of_exploration.txt",
        "rogue_chest_relic_of_obedience.txt",
        "rogue_chest_relic_of_regeneration.txt",
        "rogue_chest_relic_of_strength.txt",
        "rogue_chest_relic_of_wealth.txt",
        "rogue_chest_relic_of_wisdom.txt",
        "rogue_chest_shield_of_care.txt",
        "rogue_chest_shield_of_convalescence.txt",
        "rogue_chest_shield_of_faith.txt",
        "rogue_chest_sigil_of_welcome.txt",
        "rogue_cursed_asceticism.txt",
        "rogue_cursed_assault.txt",
        "rogue_cursed_bargain.txt",
        "rogue_cursed_crusader.txt",
        "rogue_cursed_demonic.txt",
        "rogue_cursed_eternal.txt",
        "rogue_cursed_graceful.txt",
        "rogue_cursed_insight.txt",
        "rogue_cursed_ramp.txt",
        "rogue_event_lost_connection.txt",
        "rogue_event_lost_connection_commander_weakened.txt",
        "rogue_event_planar_rift_commander_boost.txt",
        "rogue_npc_henzie_city.txt",
        "rogue_npc_henzie_field.txt",
        "rogue_npc_henzie_tomb.txt",
        "rogue_npc_narset_passage.txt",
        "rogue_npc_narset_tower.txt",
        "rogue_npc_narset_vault.txt",
        "rogue_npc_narset_wolf_run.txt",
        "rogue_npc_tyvar_augmented.txt",
        "rogue_npc_tyvar_bastion.txt",
        "rogue_npc_tyvar_beacon.txt",
        "rogue_npc_tyvar_bloodsworn.txt",
        "rogue_npc_tyvar_chef.txt",
        "rogue_npc_tyvar_palace.txt",
        "rogue_npc_tyvar_sage.txt",
        "rogue_npc_tyvar_sanctum.txt",
        "rogue_npc_tyvar_war_room.txt",
        "rogue_wound_head.txt",
        "rogue_wound_left_leg.txt",
        "rogue_wrathful_efficiency.txt",
        "rogue_wrathful_feasting.txt",
        "rogue_wrathful_fervor.txt",
        "rogue_wrathful_resilience.txt",
        "rogue_wrathful_strength.txt",
        "rogue_wrathful_tyranny.txt",
        "rogue_wrathful_watching.txt",
        "rogue_wrathful_wildness.txt",
    };

    private static readonly HashSet<string> SaChoiceTraits = new(StringComparer.Ordinal)
    {
        "rogue_aether_zhalfirin_ward.txt",
        "rogue_chest_charm_of_ascendancy.txt",
        "rogue_chest_charm_of_high_score.txt",
        "rogue_chest_charm_of_the_traveler.txt",
        "rogue_chest_idol_of_broodhearts.txt",
        "rogue_chest_idol_of_darkness.txt",
        "rogue_chest_idol_of_dread.txt",
        "rogue_chest_idol_of_many_eyes.txt",
        "rogue_chest_omen_of_burgeoning.txt",
        "rogue_chest_relic_of_agility.txt",
        "rogue_chest_relic_of_arts.txt",
        "rogue_chest_relic_of_monuments.txt",
        "rogue_chest_relic_of_prisms.txt",
        "rogue_chest_relic_of_vigor.txt",
        "rogue_chest_sigil_of_jeskai.txt",
        "rogue_cursed_berserker.txt",
        "rogue_npc_henzie_connections.txt",
        "rogue_npc_henzie_so_moderate.txt",
        "rogue_npc_henzie_street_smart.txt",
        "rogue_npc_tyvar_flame.txt",
        "rogue_wound_arm.txt",
        "rogue_wound_right_leg.txt",
        "rogue_wrathful_aggression.txt",
        "rogue_wrathful_foresight.txt",
    };

    private static readonly HashSet<string> SaAdvancedTraits = new(StringComparer.Ordinal)
    {
        "rogue_aether_spellwrights_press.txt",
        "rogue_chest_banner_of_chrysalis.txt",
        "rogue_chest_banner_of_rites.txt",
        "rogue_chest_charm_of_fae.txt",
        "rogue_chest_charm_of_the_dead.txt",
        "rogue_chest_charm_of_the_god_pharaoh.txt",
        "rogue_chest_charm_of_the_wasteland.txt",
        "rogue_chest_idol_of_luck.txt",
        "rogue_chest_idol_of_the_ringcaller.txt",
        "rogue_chest_omen_of_counterbalance.txt",
        "rogue_chest_omen_of_dissipation.txt",
        "rogue_chest_omen_of_powerbalance.txt",
        "rogue_chest_omen_of_splendor.txt",
        "rogue_chest_relic_of_endless_water.txt",
        "rogue_chest_relic_of_ichor.txt",
        "rogue_chest_relic_of_insight.txt",
        "rogue_chest_relic_of_telepathy.txt",
        "rogue_chest_shield_of_ghosts.txt",
        "rogue_chest_shield_of_machination.txt",
        "rogue_chest_shield_of_the_gods.txt",
        "rogue_chest_sigil_of_abzan.txt",
        "rogue_chest_sigil_of_brighthearth.txt",
        "rogue_chest_sigil_of_multicolor.txt",
        "rogue_chest_sigil_of_the_beanstalk.txt",
        "rogue_chest_sigil_of_the_flame.txt",
        "rogue_chest_sigil_of_the_goblin.txt",
        "rogue_chest_sigil_of_the_kingdom.txt",
        "rogue_chest_sigil_of_the_military.txt",
        "rogue_chest_sigil_of_the_molten.txt",
        "rogue_chest_sigil_of_the_veil.txt",
        "rogue_cursed_dictator.txt",
        "rogue_cursed_overlord.txt",
        "rogue_cursed_summon.txt",
        "rogue_event_among_murderers_confession.txt",
        "rogue_event_breaking_the_old_laws_partnership.txt",
        "rogue_event_eternal_crusade_codex_astartes.txt",
        "rogue_event_neon_lid_ninjutsu_mastery.txt",
        "rogue_event_trapped_in_the_lair_mutagen.txt",
        "rogue_npc_henzie_dramatic_entrance.txt",
        "rogue_npc_henzie_tormentor.txt",
        "rogue_npc_narset_chaoswalker.txt",
        "rogue_npc_narset_darkwalker.txt",
        "rogue_npc_narset_lightwalker.txt",
        "rogue_npc_narset_matterwalker.txt",
        "rogue_npc_narset_mindwalker.txt",
        "rogue_npc_tyvar_brawler.txt",
        "rogue_npc_tyvar_charlatan.txt",
        "rogue_npc_tyvar_criminal.txt",
        "rogue_npc_tyvar_cultist.txt",
        "rogue_wrathful_kingdom.txt",
        "rogue_wrathful_machination.txt",
        "rogue_wrathful_vigor.txt",
    };

    internal static string[] SaCarry(ExpeditionBattle battle)
    {
        var keys = new List<string>();
        foreach (var card in battle.carry ?? Array.Empty<ExpeditionCard>())
        {
            if (card == null || card.count <= 0 || card.count > OnlineMessageGuard.MaxDeckCards - keys.Count) return null;
            string key = card.script;
            if (string.IsNullOrEmpty(key))
            {
                key = ExpeditionEntry(card)?.PrintingKey;
                if (key == null || saPrintings?.Contains(key) != true) return null;
            }
            else if (key is not ("rogue_npc_gonti_curio.txt" or "rogue_npc_gonti_dusty_bauble.txt" or
                                 "rogue_npc_gonti_incomprehensible_contraption.txt")) return null;
            for (int i=0; i<card.count; i++) keys.Add(key);
        }
        return keys.ToArray();
    }

    internal static DeckDefinition[] SaExpeditionDecks(ExpeditionBattle battle)
    {
#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN
        if (battle == null || battle.ownLife < 1 || battle.enemyLife < 1) return null;
        var effects = battle.traits ?? Array.Empty<string>();
        if (effects.Distinct().Count() != effects.Length ||
            effects.Count(t => t == "rogue_cursed_insight.txt") != battle.enemyExtraCards) return null;
        CardDatabaseRepository.LoadAll();
        var decks = new[] { ExpeditionDeckForMatch(battle.ownDeck), ExpeditionDeckForMatch(battle.enemyDeck) };
        if (decks.Any(d => d == null)) return null;
        var config = new OnlineRoomConfig { formatId = "expedition" };
        if (CanUseSaDecks(config, false, true, decks) &&
            effects.All(t => SaBattleTraits.Contains(t) || SaChoiceTraits.Contains(t) || SaAdvancedTraits.Contains(t)) &&
            SaCarry(battle) != null) return decks;
#endif
        return null;
    }

    private static bool CanUseSaPracticeDeck(DeckDefinition deck, HashSet<string> printings, bool limited, bool commander, OnlineRoomConfig config)
    {
        bool expedition = config.formatId == "expedition";
        bool skip = config.skipDeckCheck && !limited && !expedition && !config.useAnte;
        if (deck == null || (!commander && deck.commanders?.Count > 0) || deck.cards == null) return false;
        bool companion = DeckCompanion.Has(deck);
        if (companion)
        {
            if (!DeckCompanion.ValidateReference(deck, CardDatabaseRepository.LoadAll(), out _)) return false;
        }
        int remaining = OnlineMessageGuard.MaxDeckCards;
        bool Valid(IEnumerable<DeckEntry> entries, int min, int max)
        {
            int total = 0;
            foreach (var entry in entries)
            {
                if (entry == null || entry.count <= 0 || entry.count > max - total ||
                    !printings.Contains(entry.PrintingKey)) return false;
                total += entry.count;
            }
            remaining -= total;
            return total >= min;
        }
        if (commander)
        {
            int count = deck.commanders?.Count ?? 0;
            if (config.commanderDraft)
                return !companion && count is 1 or 2 && deck.commanders.All(e=>e?.count==1) &&
                    Valid(deck.commanders,count,count) && Valid(deck.cards,CommanderDraft.Minimum-count,remaining) &&
                    !(deck.sideboard?.Count>0 || deck.attractions?.Count>0 || deck.contraptions?.Count>0);
            if (skip)
                return count <= 2 && (count == 0 || deck.commanders.All(e => e?.count == 1) &&
                    Valid(deck.commanders, count, count)) && Valid(deck.cards, 0, remaining) &&
                    (deck.sideboard == null || Valid(deck.sideboard, 0, remaining));
            return count is 1 or 2 && deck.commanders.All(e => e?.count == 1) &&
                Valid(deck.commanders, count, count) && Valid(deck.cards, expedition ? 1 : 100 - count, expedition ? remaining : 100 - count) &&
                (companion ? Valid(deck.sideboard, 1, 1) : deck.sideboard == null || deck.sideboard.Count == 0);
        }
        if (limited && deck.draftSetup?.notes != null && deck.draftSetup.notes.Any(n =>
            n?.removed?.Any(key => !printings.Contains(key) && !DraftConspiracies.IsCard(key)) == true)) return false;
        if (limited) return deck.sideboard != null && Valid(deck.cards, DraftConspiracies.Minimum(deck), remaining) &&
            Valid(deck.sideboard, 0, remaining);
        int floor = skip ? 0 : Math.Max(1, Math.Min(7, config.minimumMainDeckSize));
        return Valid(deck.cards, floor, remaining) && (deck.sideboard == null ||
            Valid(deck.sideboard, 0, skip ? remaining : Math.Min(remaining, Math.Min(config.maximumSideboardSize, 30))));
    }

    private void LaunchSaDuel(DeckDefinition own, DeckDefinition opponent, OnlineRoomConfig config, int seed)
    {
        var session = new OnlineMatchSession(null, new[] { own, opponent }, seed, config,
            "local-sa", 1, aiSeat: 2, localPractice: true);
        if (!SealedPool.Supports(config.formatId)) LeavePracticeRoom();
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
        OnlinePlayerContext.SetLocalPlayer(LocalSeat);actionGate.SetConnected(true);DuelView=session.GetView(LocalSeat);NotifyInteractionStateChanged();
        if(puzzle!=null)PuzzleSceneTransition.Show(PuzzleSceneTransition.Destination.Battlefield,"正在载入残局…");
        if(reuseField)PuzzleTimelineRevision++;
        BattlefieldController.Open(this,reload:puzzle!=null && !reuseField && BattlefieldController.IsBattlefieldSceneActive);
    }

    private void SubmitLocalAiChoice(int option,int[] order,bool concede)
    {
        if(localAiSession==null||!IsInMatch||EditingCurrentPuzzle.HasValue||PuzzleUndoPending)return;
        var board=DuelView?.forge;
        var request=board?.awaitingInput==true?board.request:null;
        if (!ApplyLocalAction(new GameAction{type=concede?GameActionType.Concede:GameActionType.ConfirmChoice,
            playerId=LocalSeat,sourceObjectId=request?.requestId??0,optionId=option,
            optionIds=order==null?new List<int>():new List<int>(order)})) return;
        if(CurrentPuzzle!=null && !concede && request!=null)RecordPuzzleInput(board,option,order);
        // The last human leaving practice ends the recording at their concession.
        // If that concession decides the game, let SA report the actual winner.
        if (concede && localPlayerCapacity > 2 && !board.twoHeadedGiant && board.players.Count(p => !p.eliminated && p.seat != LocalSeat) > 1
            && !(board.commanderEvent == OnlineRoomConfig.Loki && board.lokiSeat == LocalSeat))
            FinishLocalAiMatch(new OnlineMatchEndedMessage { localPlayerConceded=true, reason="你已认输" });
    }

    private bool ApplyLocalAction(GameAction action)
    {
        var result = localAiSession.ApplyAction(action);
        if (!result.accepted) SetStatus(result.error);
        DuelView = localAiSession.GetView(LocalSeat);
        NotifyInteractionStateChanged();
        return result.accepted;
    }

    private void UpdateLocalAiMatch()
    {
        if(localAiSession==null||!IsInMatch||EditingCurrentPuzzle.HasValue)return;
        bool changed=localAiSession.Poll();
        if(changed){
            DuelView=localAiSession.GetView(LocalSeat);
            if(CurrentPuzzle!=null)CompletePuzzleInput(DuelView.forge);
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
        if(!ended.aborted && PracticeOrder!=null && LocalPracticePool?.GroupedDraft==true) {
            PracticeHistory.Insert(0,new DraftResult {opponents=PracticeGroup().Skip(1).ToArray(),
                outcome=ended.localPlayerConceded ? -1 : ended.winnerSeat==1 ? 1 : ended.winnerSeat==0 ? 0 : -1, utc=DateTime.UtcNow.Ticks});
            if(PracticeHistory.Count>DraftPod.Limit)PracticeHistory.RemoveAt(DraftPod.Limit);
        }
        ended.matchId=localAiSession.MatchId;
        ended.finalView=DuelView;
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
        StopLocalAiMatch();ClearEndReview();DuelView=null;LobbyState=null;LocalSeat=0;matchId="";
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
            if (WaitForChosenSave(() => LeavePuzzle(true))) BattlefieldController.Open(this);
            else LeavePuzzle(true);
            return;
        }
        localAiSession?.SetPuzzleEditorPaused(false);
        BattlefieldController.Open(this);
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
                bool reuseField=revisedPuzzle==null && BattlefieldController.IsBattlefieldSceneActive;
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
        IsInMatch = false; IsPreparingMatch = false; DuelView = null; LobbyState = null; LocalSeat = 0; matchId = "";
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
