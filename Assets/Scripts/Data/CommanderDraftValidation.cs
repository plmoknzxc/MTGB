#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using Random = System.Random;

public static class CommanderDraftValidation
{
    private static void Check(bool pass, string message)
    {
        if (!pass) throw new InvalidOperationException("Commander draft: " + message);
    }

    public static string Run()
    {
        int decks = 0, boosters = 0;
        foreach (string set in CommanderDraft.Sets) {
            string[] products = { set };
            Check(!LimitedDraft.ValidProduct("draft", products) && !LimitedDraft.ValidProduct(LimitedDraft.Omniscience, products)
                && !LimitedDraft.ValidProduct(LimitedDraft.Commander, new[] {set, set, set}), "product isolation " + set);
            var random = new Random(1260);
            for (int n = 0; n < 120; n++) {
                var pack = CommanderDraft.DrawPack(set, random);
                Check(pack.Count == 20 && pack.Take(19).Distinct().Count() == 19 &&
                    pack.All(k => k.StartsWith(set + "/", StringComparison.Ordinal)), "booster membership " + set);
                bool Legendary(int slot) => CommanderDraft.CanLead(set, pack[slot]);
                char Rank(int slot) => CommanderDraft.RarityOf(set, pack[slot]);
                int rare = set == "CMM" ? 14 : 16;
                Check(Rank(rare) is 'R' or 'M' && !Legendary(rare), "nonleader rare " + set);
                if (set == "CLB") {
                    var background = DeckRepository.ResolveCard(SealedPool.Entry(pack[18]), CardDatabaseRepository.LoadAll());
                    Check(Legendary(17) && !Legendary(18) && background.subtypes.Contains("Background"), "CLB background");
                } else if (set == "CMM") {
                    Check(Legendary(15) && Legendary(16) && Rank(15) == 'U' && Rank(16) == 'U' &&
                        Legendary(17) && Rank(17) is 'R' or 'M' && !Legendary(18), "CMM legendary slots");
                } else Check(Legendary(17) && Legendary(18), "CMR legendary slots");
                boosters++;
            }
            foreach (int seats in new[] { 4, 8 }) {
                var draft = new LimitedDraft(LimitedDraft.Commander, products, true, true, random, seats);
                var first = draft.View(0);
                int other = seats == 4 ? 8 : 4;
                Check(!draft.TryResize(5) && !draft.TryResize(6) && !draft.TryResize(7) &&
                    draft.TryResize(other) && draft.TryResize(seats) && first.pack.SequenceEqual(draft.View(0).pack),
                    "resizing and preserving the opener");
                var humans = seats == 4 ? new[] { 0 } : Enumerable.Range(0, seats).ToArray();
                draft.SetParticipants(humans);
                Check(!draft.TryResize(other), "resize after start");
                var opened = new List<string>();
                for (int hand = 0; hand < 30; hand++) {
                    var preferred = new string[seats];
                    foreach (int seat in humans) {
                        var view = draft.View(seat);
                        Check(!view.finished && !view.waiting && view.doublePick && view.required == 2 &&
                            view.pack.Length == 20 - 2 * (hand % 10) && view.picked.Length == hand * 2,
                            "hand " + hand);
                        if (hand % 10 == 0) opened.AddRange(view.pack);
                        preferred[seat] = view.pack[0];
                        var pending = new DraftChoice { id = view.id, revision = view.revision, slots = new[] { 0 } };
                        Check(!draft.Pick(seat, pending) && draft.AutoPick(seat, pending) && !draft.CanPreview(seat, pending),
                            "partial timeout choice and stale revision");
                    }
                    foreach (int seat in humans)
                        Check(draft.View(seat).picked.Skip(hand * 2).Contains(preferred[seat]), "preserve marked card");
                }
                Check(draft.Finished, "third booster");
                var picked = new List<string>();
                for (int seat = 0; seat < seats; seat++) {
                    var pool = JsonUtility.FromJson<SealedPool>(JsonUtility.ToJson(draft.Pool(seat)));
                    Check(pool.HasValidPackList() && pool.opened.Length == 60, "pool after reconnect");
                    picked.AddRange(pool.opened);
                    var deck = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(pool.Suggest()));
                    bool accepted = pool.Accepts(deck, out var error);
                    Check(accepted && deck.commanders.Count + deck.cards.Sum(e => e.count) == 60, $"AI {set} seat {seat}: {error}");
                    var battle = CommanderDraft.BattleDeck(deck);
                    Check(battle.format == "commander" && battle.sideboard.Count == 0 &&
                        battle.commanderColors == deck.commanderColors && battle.commanders.Count == deck.commanders.Count, "battle projection");
                    battle.cards[0].count++;
                    Check(pool.Accepts(deck, out _), "battle changed registration");
                    deck.cards.Add(SealedPool.Entry("M12/1"));
                    Check(!pool.Accepts(deck, out _), "foreign printing");
                    decks++;
                }
                if (humans.Length == seats) Check(opened.OrderBy(k => k).SequenceEqual(picked.OrderBy(k => k)), "card conservation");
                var own = draft.Pool(0);
                Check(!own.Accepts(draft.Pool(1).Suggest(), out _), "another seat's pool");
                ValidateFreeLeaders(own);
            }
        }
        Check(CommanderDraft.CanPair("CMR", "CMR/2", "CMR/2") &&
            !CommanderDraft.CanPair("CMR", "CMR/265", "CMR/2"), "CMR repeated partner");
        Check(CommanderDraft.CanPair("CLB", "CLB/2", "CLB/17") && !CommanderDraft.CanLead("CLB", "CLB/17") &&
            !CommanderDraft.CanPair("CLB", "CLB/264", "CLB/17"), "choose a background");
        Check(CommanderDraft.CanPair("CMM", "CMM/2", "CMM/45") && !CommanderDraft.CanPair("CMM", "CMM/3", "CMM/45"),
            "CMM colorless versus five-color identity");
        ValidateManaAndCopies();
        return $"Commander Draft OK: {boosters} boosters, 6 pods, {decks} registered decks and invalid submissions checked.";
    }

    private static void ValidateManaAndCopies()
    {
        // The Council of Four is the only source of blue demand. All 35
        // playable spells are white, and the 24 black cards must stay out.
        var pool = new SealedPool {
            format = LimitedDraft.Commander, boosterSets = new[] { "CLB" }, draftSeats = 8,
            draftDoublePick = true, draftRoundSizes = new[] { 20, 20, 20 },
            opened = new[] { "CLB/271" }
                .Concat(new[] { 6, 7, 15, 19, 21, 22, 24 }.SelectMany(n => Enumerable.Repeat("CLB/" + n, 5)))
                .Concat(new[] { 112, 113, 115, 120, 124, 127 }.SelectMany(n => Enumerable.Repeat("CLB/" + n, 4)))
                .ToArray()
        };
        var deck = pool.Suggest();
        Check(pool.Accepts(deck, out _) && deck.commanders.Single().PrintingKey == "CLB/271" &&
            deck.cards.Any(e => e.PrintingKey == pool.BasicLands()[1]) && deck.sideboard.Sum(e => e.count) == 24,
            "supply a commander-only color and keep off-color cards in reserve");
        deck.cards.Add(SealedPool.Entry("CLB/271"));
        Check(!pool.Accepts(deck, out _), "commander reused in main");
        deck.cards.RemoveAt(deck.cards.Count - 1);
        deck.cards.Add(SealedPool.Entry("CLB/6"));
        Check(!pool.Accepts(deck, out _), "split entries overdraw a drafted printing");

        // Dream Fracture needs two blue mana even when drafted lands could
        // occupy all 24 land slots.
        pool.opened[1] = "CLB/66";
        for (int i = 36; i < pool.opened.Length; i++) pool.opened[i] = "CLB/352";
        deck = pool.Suggest();
        Check(pool.Accepts(deck, out _) && deck.cards.Sum(e => e.count) == 59 &&
            deck.cards.Any(e => e.PrintingKey == "CLB/66") &&
            deck.cards.Any(e => e.PrintingKey == pool.BasicLands()[1] && e.count >= 2) &&
            deck.cards.Any(e => e.PrintingKey == pool.BasicLands()[0]), "reserve basics for repeated mana symbols");
    }

    private static void ValidateFreeLeaders(SealedPool pool)
    {
        string free = CommanderDraft.Fallback(pool.SetAt(0));
        var leaders = new[] { free, free };
        var lands = pool.BasicLands();
        var deck = CommanderDraft.Build(pool, Enumerable.Repeat(lands[0], 58), leaders, "WU");
        Check(pool.Accepts(deck, out _) && CommanderDraft.Identity(deck) == 3, "two free leaders");
        deck.commanderColors = "W";
        Check(!pool.Accepts(deck, out _), "missing color");
        deck.commanderColors = "WU";
        deck.cards[0].count--;
        Check(!pool.Accepts(deck, out _), "59 cards");
        deck.cards.Add(SealedPool.Entry(lands[2]));
        Check(!pool.Accepts(deck, out _), "off-color basic");
        deck.cards[1] = SealedPool.Entry(lands[1]);
        Check(pool.Accepts(deck, out _), "on-color basic");
        deck.cards.Add(SealedPool.Entry(free));
        Check(!pool.Accepts(deck, out _), "free card as extra maindeck copy");
        deck.cards.RemoveAt(deck.cards.Count - 1);
        deck.sideboard.RemoveAt(0);
        Check(!pool.Accepts(deck, out _), "missing reserve");
    }
}
#endif
