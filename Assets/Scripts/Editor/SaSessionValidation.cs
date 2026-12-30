#if UNITY_EDITOR
using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

public static class SaSessionValidation
{
    private static OnlineMatchSession session;
    private static double deadline;
    private static int responses;
    public static bool IsRunning => session != null;
    public static Exception LastError { get; private set; }

    [MenuItem("MTGB/验证/对局/持续会话")]
    public static void ValidateSession()
    {
        if (session != null) throw new InvalidOperationException("Session validation is already running.");
        LastError = null;
        var reloaded = RoundTrip(DeckRepository.CreateDefaultDeck(CardDatabaseRepository.LoadAll()));
        session = new OnlineMatchSession(Guid.NewGuid().ToString("N"), reloaded, reloaded, 42,
            new OnlineRoomConfig { formatId = "none", firstPlayerSeat = 1 });
        responses = 0; deadline = EditorApplication.timeSinceStartup + 60;
        EditorApplication.update += TickSession;
    }

    private static void TickSession()
    {
        try
        {
            Require(EditorApplication.timeSinceStartup < deadline, "SA session validation timed out.");
            session.Poll();
            Require(session.Failure == null, session.Failure);
            if (session.GetView(1).outcome.isFinished)
            {
                Require(session.GetView(1).outcome.winnerPlayerId == 2, "Concession produced wrong winner.");
                session.Dispose(); session = null; EditorApplication.update -= TickSession;
                Debug.Log("MTGB SA persistent session validation passed: isolated deck round trip, seat isolation, duplicate rejection, concession, process cleanup.");
                return;
            }
            for (int seat = 1; seat <= 2; seat++)
            {
                var view = session.GetView(seat);
                var request = view.forge.request;
                if (!view.forge.awaitingInput) continue;
                var other = session.GetView(3 - seat).forge;
                Require(session.IsSa && request != null, "Expected an SA decision.");
                Require(!other.awaitingInput && other.request == null, "Opponent received private request.");
                foreach (var player in view.forge.players)
                    if (player.seat != seat) Require(player.hand.Length == 0, "Opponent hand leaked.");
                if (responses >= 5)
                {
                    Require(session.ApplyAction(new GameAction { type = GameActionType.Concede, playerId = 1 }).accepted, "Concession rejected.");
                    return;
                }
                string choice = request.kind == "InputMulligan" ? "keep" : "ok";
                int index = Array.FindIndex(request.options, option => option.id == choice && !option.disabled);
                Require(index >= 0, "Missing option " + choice + " in " + request.kind);
                var action = new GameAction { type = GameActionType.ConfirmChoice, playerId = seat, sourceObjectId = request.requestId, optionId = index };
                Require(!session.ApplyAction(new GameAction { type = action.type, playerId = 3 - seat,
                    sourceObjectId = request.requestId, optionId = index }).accepted, "Other seat answered private input.");
                Require(!session.ApplyAction(new GameAction { type = action.type, playerId = seat,
                    sourceObjectId = request.requestId, optionId = request.options.Length }).accepted, "Out-of-range option accepted.");
                Require(!session.ApplyAction(new GameAction { type = action.type, playerId = seat,
                    sourceObjectId = request.requestId - 1, optionId = index }).accepted, "Stale choice accepted.");
                Require(session.ApplyAction(action).accepted, "Valid option rejected.");
                Require(!session.ApplyAction(action).accepted, "Duplicate option executed twice.");
                responses++;
                return;
            }
        }
        catch (Exception exception)
        {
            LastError = exception;
            session?.Dispose(); session = null; EditorApplication.update -= TickSession;
            Debug.LogException(exception);
        }
    }

    [MenuItem("MTGB/验证/卡牌/印刷目录")]
    public static void ValidateCatalog()
    {
        var cards = CardDatabaseRepository.LoadAll(true);
        Require(cards.Count > 90000, "Official printing catalog is unexpectedly incomplete.");
        var sample = cards.First(card => card.PrintingKey == "MH1/254");
        Require(sample.cardName == "Snow-Covered Forest", "MH1 printing mapped to the wrong card.");
        Require(CardDatabaseRepository.FindByPrintingKey("MTGB", "1") == null, "Legacy test printing must not be substituted.");
        var legacyId = new DeckEntry { cardId = cards[0].cardID, count = 1 };
        Require(DeckRepository.ResolveCard(legacyId, cards) == null && !DeckRepository.EntryMatchesCard(legacyId, cards[0]),
            "Legacy local ID silently mapped to a printing.");
        Require(cards.Any(card => card.features.Count > 1), "Multi-part cards are missing.");
        Require(DeckRepository.GetTotalCount(DeckRepository.CreateDefaultDeck(cards)) == 60, "Starter deck is invalid.");
        var exceptions = new DeckDefinition();
        Require(DeckRepository.AddCard(exceptions, cards.First(card => card.cardName == "Seven Dwarves" && !card.printingAmbiguous), 8) == 7,
            "The seven-copy exception was lost.");
        Require(DeckRepository.AddCard(exceptions, cards.First(card => card.cardName == "Relentless Rats" && !card.printingAmbiguous), 20) == 20,
            "The unlimited-copy exception was lost.");
        foreach (var card in cards.Where(card => card.printingAmbiguous))
            Require(DeckRepository.ResolveCard(new DeckEntry { setCode = card.setCode, collectorNumber = card.CollectorNumber }, cards) == null,
                "Ambiguous printing resolved silently: " + card.PrintingKey);
        foreach (bool withSideboard in new[] { false, true })
        {
            var fixture = DeckRepository.CreateDefaultDeck(cards);
            if (withSideboard)
                fixture.sideboard.Add(new DeckEntry { setCode = "10E", collectorNumber = "376", count = 15 });
            var deck = RoundTrip(fixture);
            Require(deck.sideboard.Sum(entry => entry.count) == (withSideboard ? 15 : 0), "Test sideboard changed.");
            foreach (var entry in deck.cards.Concat(deck.sideboard))
                Require(DeckRepository.ResolveCard(entry, cards) != null, "Test printing did not resolve: " + entry.PrintingKey);
            Require(!DeckRepository.EnforceCopyLimits(deck, cards), "Test deck exceeds copy limits.");
        }
        Debug.Log($"MTGB SA catalog validation passed: {cards.Count} printings.");
    }

    // DeckRoot belongs to the player. Starter.mdk may be missing or customized.
    private static DeckDefinition RoundTrip(DeckDefinition fixture)
    {
        string directory = Path.GetFullPath(".tools/sa-validation/decks");
        Directory.CreateDirectory(directory);
        string path = Path.Combine(directory, Guid.NewGuid().ToString("N") + ".mdk");
        string content = DeckRepository.SerializeLineDeck(fixture);
        try
        {
            File.WriteAllText(path, content);
            var deck = DeckRepository.Load(path);
            Require(deck != null && DeckRepository.GetTotalCount(deck) == 60, "Deck round trip lost cards.");
            Require(content == File.ReadAllText(path), "Loading rewrote the saved deck.");
            deck.sourcePath = null;
            return deck;
        }
        finally
        {
            File.Delete(path);
        }
    }

    private static void Require(bool condition, string message)
    {
        if (!condition) throw new InvalidOperationException(message);
    }
}
#endif
