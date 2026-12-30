#if UNITY_EDITOR
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunSealed()
    {
        if (running) return;
        running = true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner = new GameObject("Sealed rematch checks").AddComponent<MatchPreparationValidation>();
        runner.resultPath = ".tools/room-browser/sealed-rematch-result.txt";
        File.WriteAllText(runner.resultPath, "Sealed rematches");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateSealed()));
    }

    IEnumerator ValidateSealed()
    {
        service = OnlineMatchService.EnsureInstance();
        IsolateMatches();
        var sets = Enumerable.Repeat("M12", 6).ToArray();
        var config = new OnlineRoomConfig { formatId = SealedPool.FormatId, sealedBoosters = sets };
        Check(service.StartDedicatedServer(18791), "Start dedicated authority");
        var a = Connect("Sealed A", "create", config);
        yield return Wait(() => a.welcome != null);
        var b = Connect("Sealed B", "join", config);
        yield return Wait(() => b.welcome != null);
        Check(a.welcome?.seat == 1 && b.welcome?.seat == 2, "Sealed admission " + a.error + b.error);
        var firstPool = a.welcome.sealedPool;
        var secondPool = b.welcome.sealedPool;
        string oldMatch = null;
        for (int game = 0; game < 2; game++) {
            var firstDeck = firstPool.Build(Enumerable.Repeat(firstPool.BasicLands()[game], 40));
            a.Send(OnlineProtocol.SubmitDeck, new OnlineDeckMessage {deck=firstDeck});
            b.Send(OnlineProtocol.SubmitDeck, new OnlineDeckMessage {deck=secondPool.Suggest()});
            a.Send(OnlineProtocol.SetReady, new OnlineReadyMessage {ready=true});
            b.Send(OnlineProtocol.SetReady, new OnlineReadyMessage {ready=true});
            yield return Wait(() => a.lobby.players.Count(p => p.ready) == 2);
            (a.lobby.hostSeat == 1 ? a : b).Send<object>(OnlineProtocol.RequestStartMatch, null);
            yield return Wait(() => a.view?.forge?.players?.Length == 2 && a.view.matchId != oldMatch &&
                b.view?.forge?.players?.Length == 2 && b.view.matchId == a.view.matchId, 65);
            Check(a.view?.forge?.players?.Length == 2 && a.view.matchId != oldMatch && a.view.matchId == b.view?.matchId,
                "Sealed match failed to start " + game + " " + a.error + b.error);
            var land = DeckRepository.ResolveCard(firstDeck.cards.Single(),CardDatabaseRepository.LoadAll());
            yield return Wait(() => HoldsOpeningHand(a,land.cardName));
            Check(HoldsOpeningHand(a,land.cardName), "Sealed rematch did not use the edited deck");
            oldMatch = a.view.matchId;
            CheckWorker(oldMatch);
            b.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage {matchId=oldMatch,requestId=game+1,
                action=new GameAction {type=GameActionType.Concede,playerId=2}});
            yield return Wait(() => a.ended?.matchId == oldMatch && b.ended?.matchId == oldMatch, 30);
            Check(a.ended?.matchId == oldMatch && a.ended.series.finished && b.ended?.winnerSeat == 1, "Sealed BO1 result " + b.rejection);
            a.Send<object>(OnlineProtocol.LeaveReview,null);
            b.Send<object>(OnlineProtocol.LeaveReview,null);
            if (game != 0) continue;
            var token = a.welcome.reconnectToken;
            a.net.Shutdown();
            yield return Wait(() => b.lobby.hostSeat == 2 && b.lobby.players.Any(p => p.seat == 1 && !p.connected));
            Check(b.lobby.hostSeat == 2 && b.lobby.players.Any(p => p.seat == 1 && !p.connected), "Remaining player did not inherit the sealed room");
            var stranger = Connect("Another player", "join", config);
            yield return Wait(() => stranger.welcome != null);
            Check(stranger.welcome?.seat > 2 && (stranger.welcome.sealedPool?.opened?.Length ?? 0) == 0, "Reserved pool exposed");
            stranger.net.Shutdown();
            a = Connect("Sealed A", "join", config, token);
            yield return Wait(() => a.welcome != null);
            yield return Wait(() => a.lobby?.hostSeat == 2);
            Check(a.welcome?.seat == 1 && a.lobby?.hostSeat == 2 && firstPool.opened.SequenceEqual(a.welcome.sealedPool.opened) &&
                a.welcome.ownDeck.cards.Single().PrintingKey == firstDeck.cards.Single().PrintingKey, "Seat/pool/deck lost on rejoin");
        }
        a.net.Shutdown();
        yield return Wait(() => b.lobby.players.Any(p => p.seat == 1 && !p.connected));
        Check(b.net.IsConnectedClient && b.lobby.hostSeat == 2, "Leaving guest closed the dedicated room");
        b.net.Shutdown();
        var registry = (OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",
            System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic).GetValue(service);
        yield return Wait(() => !registry.Rooms.Any());
        Check(!registry.Rooms.Any(), "Empty sealed room retained");
        service.Disconnect();
        yield return Wait(() => !service.IsDisconnecting);
        File.AppendAllText(resultPath, "\nPASS dedicated host transfer, private pool on rejoin, edited rematch and last-player teardown");

        config.bestOf = 3;
        Check(service.StartLanHost(18795, "Sealed host", "sealed-test", "spectator-test", config), "LAN startup");
        yield return Wait(() => service.HasJoinedLobby);
        var guest = Connect("Sealed guest", "join", config, port:18795);
        yield return Wait(() => guest.welcome != null && service.LobbyState.players.Count == 2);
        var hostPool = service.LocalSealedPool;
        service.SubmitDeck(hostPool.Suggest());
        yield return Wait(() => guest.lobby.players.Any(p => p.seat == 1 && p.hasDeck));
        service.SetOpeningSeat(1);
        yield return Wait(() => guest.lobby.config.firstPlayerSeat == 1);
        service.SetReady(true);
        guest.Send(OnlineProtocol.SubmitDeck, new OnlineDeckMessage { deck=guest.welcome.sealedPool.Suggest() });
        guest.Send(OnlineProtocol.SetReady, new OnlineReadyMessage {ready=true});
        yield return Wait(() => guest.lobby.players.Count(p => p.ready) == 2);
        service.RequestStartMatch();
        yield return Wait(() => guest.view?.forge?.awaitingInput == true || service.DuelView?.forge?.awaitingInput == true,65);
        yield return Wait(() => guest.view?.forge?.players?.Length == 2);
        Check(service.IsInMatch && guest.view?.forge?.players?.Length == 2, "LAN rematch did not start");
        CheckWorker(guest.view.matchId);
        guest.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage {matchId=guest.view.matchId,requestId=1,
            action=new GameAction {type=GameActionType.Concede,playerId=2}});
        yield return Wait(() => guest.ended != null && service.EndReview == null && service.HasJoinedLobby &&
            UnityEngine.SceneManagement.SceneManager.GetActiveScene().name == "Main",65);
        Check(guest.ended?.winnerSeat == 1 && service.EndReview == null && service.HasJoinedLobby, "LAN result did not return to room");
        guest.Send<object>(OnlineProtocol.LeaveReview,null);
        Check(service.LobbyState.series.betweenGames && service.LobbyState.series.player1Wins == 1, "Lost BO3 sideboarding score");
        yield return Wait(() => GameObject.Find("SealedSideboard") != null,30);
        Check(GameObject.Find("SealedSideboard") != null, "Sealed sideboard editor not available in the room");
        string gameOne = guest.ended.matchId;
        service.SubmitDeck(hostPool.Build(Enumerable.Repeat(hostPool.BasicLands()[1],40)));
        service.SetReady(true);
        guest.Send(OnlineProtocol.SetReady, new OnlineReadyMessage {ready=true});
        yield return Wait(() => guest.lobby.playDrawChooserSeat == 2);
        guest.Send(OnlineProtocol.ChoosePlayDraw, new OnlinePlayDrawMessage {firstPlayerSeat=2});
        yield return Wait(() => guest.view?.matchId != gameOne && guest.view?.forge?.awaitingInput == true,65);
        Check(guest.view?.matchId != gameOne && service.IsInMatch, "LAN BO3 did not start game two");
        CheckWorker(guest.view.matchId);
        guest.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage {matchId=guest.view.matchId,requestId=2,
            action=new GameAction {type=GameActionType.Concede,playerId=2}});
        yield return Wait(() => guest.ended?.series?.finished == true && service.EndReview == null && !service.IsInMatch &&
            UnityEngine.SceneManagement.SceneManager.GetActiveScene().name == "Main",65);
        Check(service.HasJoinedLobby && guest.ended?.series?.player1Wins == 2 && service.EndReview == null, "BO3 finish lost LAN room");
        guest.Send<object>(OnlineProtocol.LeaveReview,null);
        Check(service.TryLeaveRoom(), "LAN host departure");
        yield return Wait(() => !guest.net.IsConnectedClient && !service.IsDisconnecting);
        Check(!service.IsOnline && !registry.Rooms.Any() && !guest.net.IsConnectedClient, "LAN host left but room or guest connection survived");
        Check(service.StartLanHost(18795, "Sealed host", "sealed-test", "spectator-test", config), "Could not recreate LAN room");
        yield return Wait(() => service.HasJoinedLobby);
        Check(service.LobbyState.series.gameNumber == 1 && !service.LobbyState.series.finished &&
            !hostPool.opened.SequenceEqual(service.LocalSealedPool.opened), "Recreated LAN room retained old score or pool");
        service.TryLeaveRoom();
        yield return Wait(() => !service.IsDisconnecting);
        File.AppendAllText(resultPath, "\nPASS LAN BO3 sideboarding, host disband disconnects guest, same-name room starts with a fresh pool");

        var pool = SealedPool.Open(config.formatId, sets);
        var localDeck = pool.Suggest();
        string lastId = null;
        for (int game = 0; game < 2; game++) {
            service.StartLocalSealed(pool, localDeck);
            yield return Wait(() => service.DuelView?.forge?.awaitingInput == true, 65);
            Check(service.IsInMatch && service.MatchId != lastId && service.DuelView?.forge?.awaitingInput == true, "Local duel did not start");
            CheckWorker(service.MatchId);
            lastId = service.MatchId;
            service.Concede();
            yield return Wait(() => GameObject.Find("LocalSealedRoom") != null && service.EndReview == null, 65);
            Check(GameObject.Find("LocalSealedRoom") != null && service.LocalPracticePool == pool && service.PracticeDeck != null, "Local room was not restored automatically");
            localDeck = pool.Build(Enumerable.Repeat(pool.BasicLands()[0],40));
            service.SetPracticeDeck(localDeck);
        }
        service.LeavePracticeRoom();
        File.AppendAllText(resultPath, "\nPASS local two SA games and automatic return to room after each");
    }
}
#endif
