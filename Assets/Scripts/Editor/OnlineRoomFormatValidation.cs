#if UNITY_EDITOR
using System;
using System.Linq;
using System.Reflection;
using UnityEngine;
using UnityEditor;

public static class OnlineRoomFormatValidation
{
    [MenuItem("MTGB/验证/联机/指挥官分级及禁表")]
    public static string CheckCommanderBrackets()
    {
        var catalog = CardDatabaseRepository.LoadAll();
        var printings = catalog.Where(c => !c.printingAmbiguous && !c.customContent && !string.IsNullOrEmpty(c.cardName))
            .GroupBy(c => c.cardName.Split(new[] { " // " }, StringSplitOptions.None)[0])
            .ToDictionary(g => g.Key, g => g.First());
        DeckEntry Entry(string name, int count = 1)
        {
            var card = printings[name];
            return new DeckEntry { cardId = card.cardID, setCode = card.setCode, collectorNumber = card.CollectorNumber, count = count };
        }
        var legality = new DeckFormatLegality();
        foreach (var date in new[] { "2026-02-09", DeckFormatLegality.Current })
        {
            var refresh = legality.Refresh("commander", date, catalog);
            while (refresh.MoveNext()) { }
            Require(legality.Error == null, legality.Error);
            foreach (var name in new[] { "Griselbrand", "Sylvan Primordial" })
                Require(legality.Get(printings[name], "commander", date) == (date == DeckFormatLegality.Current ? "legal" : "banned"), date + " " + name);
        }
        var lutri = printings["Lutri, the Spellchaser"];
        Require(legality.Get(lutri, "commander", DeckFormatLegality.Current) == "legal"
            && legality.Get(lutri, "commander", DeckFormatLegality.Current, true) == "legal"
            && legality.Get(lutri, "commander", DeckFormatLegality.Current, false, true) == "banned", "Lutri role check");

        var owner = new GameObject("CommanderBracketValidation");
        owner.SetActive(false);
        try
        {
            var service = owner.AddComponent<OnlineMatchService>();
            var validate = typeof(OnlineMatchService).GetMethod("ValidateDeck", BindingFlags.Instance | BindingFlags.NonPublic);
            void Check(int room, bool expected, string[] names, int declared = 0, string commander = "Kenrith, the Returned King")
            {
                var deck = new DeckDefinition { format = "commander", commanderBracket = declared,
                    cards = names.Select(n => Entry(n)).ToList(), commanders = new() { Entry(commander) }, sideboard = new() };
                deck.cards.Add(Entry(commander == "Griselbrand" ? "Swamp" : "Plains", 99 - names.Length));
                var config = new OnlineRoomConfig { formatId = "commander", commanderBracket = room };
                var args = new object[] { deck, config, null, null };
                bool accepted = (bool)validate.Invoke(service, args);
                Require(accepted == expected, $"Bracket {room}/{declared} [{string.Join(", ",names)}] expected {expected}, reason {args[2]}");
            }
            Check(1, true, new[] { "Time Warp" });
            Check(2, false, new[] { "Sylvan Primordial" });
            Check(2, false, Array.Empty<string>(), commander: "Griselbrand");
            Check(2, true, new[] { "Biorhythm", "Coalition Victory", "Consecrated Sphinx", "Panoptic Mirror" });
            Check(3, true, new[] { "Griselbrand", "Sylvan Primordial", "Mana Drain" });
            Check(3, false, new[] { "Griselbrand", "Sylvan Primordial", "Mana Drain", "Entomb" });
            Check(3, true, new[] { "Sol Ring" });
            foreach (var fast in new[] { "Ancient Tomb", "Chrome Mox", "Gaea's Cradle", "Gemstone Caverns", "Grim Monolith",
                "Lion's Eye Diamond", "Mana Vault", "Mishra's Workshop", "Mox Amber", "Mox Diamond", "Mox Opal", "Serra's Sanctum" })
            {
                Check(3, false, new[] { fast });
                Check(4, true, new[] { fast });
            }
            string[] combo = { "Thassa's Oracle", "Demonic Consultation" };
            Check(3, false, combo);
            Check(4, true, combo);
            Check(4, false, combo, 3);
            string[] six = { "Ancient Tomb", "Chrome Mox", "Mox Opal", "Griselbrand", "Sylvan Primordial", "Mana Drain" };
            Check(4, true, six);
            Check(4, false, six.Append("Entomb").ToArray(), 5);
            Check(4, false, new[] { "Ancient Tomb", "Chrome Mox", "Mox Opal", "Mox Amber" });
            Check(4, false, new[] { "Armageddon" });
            Check(5, true, six.Concat(new[] { "Armageddon", "Mox Amber" }).ToArray());
            Check(5, false, new[] { "Black Lotus" });
            Check(0, true, new[] { "Armageddon" });
            Check(0, false, new[] { "Armageddon" }, 4);
            return "PASS: Commander snapshots, companion role, Game Changers, fast mana, combos and room brackets 0–5";
        }
        finally { UnityEngine.Object.DestroyImmediate(owner); }
    }

    [MenuItem("MTGB/验证/联机/房间赛制选择")]
    public static string Run()
    {
        var owner = new GameObject("RoomFormatValidation"); owner.SetActive(false);
        var service = owner.AddComponent<OnlineMatchService>();
        try
        {
            var catalog = CardDatabaseRepository.LoadAll();
            CheckEditionIndex();
            var deck = DeckRepository.CreateDefaultDeck(catalog);
            var method = typeof(OnlineMatchService).GetMethod("ValidateDeck", BindingFlags.Instance | BindingFlags.NonPublic);
            bool Accept(DeckDefinition value, string format, bool noBanlist=false)
                => (bool)method.Invoke(service, new object[] { value, new OnlineRoomConfig { formatId = format, noCommanderBanlist=noBanlist }, null, null });
            Require(Accept(deck, "none") && Accept(deck, "legacy"), "Legal deck rejected");
            Require(!Accept(deck, "standard"), "Off-format deck accepted");
            Require(!Accept(deck, "commander") && !Accept(deck, "invalid"), "Unsupported format accepted");
            DeckEntry Entry(string name, int count = 1)
            {
                var card = catalog.First(c => c.cardName == name && !c.printingAmbiguous && !c.customContent);
                return new DeckEntry { cardId = card.cardID, setCode = card.setCode, collectorNumber = card.CollectorNumber, count = count };
            }
            foreach (var format in new[] { "duelcommander", "brawl" })
            {
                var commanderDeck = new DeckDefinition { format = format, cards = new() { Entry("Plains", 99) }, commanders = new() { Entry("Isamaru, Hound of Konda") }, sideboard = new() };
                Require(Accept(commanderDeck, format), format + ": legal 99+1 rejected");
                commanderDeck.cards[0].count = 59;
                Require(!Accept(commanderDeck, format), format + ": 60-card deck accepted");
                commanderDeck.cards[0].count = 99;
                commanderDeck.commanders.Clear();
                Require(!Accept(commanderDeck, format), format + ": missing commander accepted");
                var commandConfig = (OnlineRoomConfig)typeof(OnlineMatchService).GetMethod("SanitizeRoomConfig", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, new object[] { new OnlineRoomConfig { formatId = format, startingLife = 40, bestOf = 3, allowCustomContent = true, useAnte = true } });
                Require(commandConfig.startingLife == (format == "brawl" ? 25 : 20) && commandConfig.bestOf == (format == "brawl" ? 1 : 3) && !commandConfig.allowCustomContent && !commandConfig.useAnte, format + ": authoritative room rules lost");
            }
            var lutri = Entry("Lutri, the Spellchaser");
            var companionDeck = new DeckDefinition { format = "duelcommander", cards = new() { Entry("Plains", 99) }, commanders = new() { Entry("Kenrith, the Returned King") }, sideboard = new() { lutri }, companion = DeckCompanion.Copy(lutri) };
            Require(!Accept(companionDeck, "duelcommander"), "Duel banned companion accepted");
            companionDeck.companion = null; companionDeck.sideboard.Clear(); companionDeck.cards[0].count = 98; companionDeck.cards.Add(lutri);
            Require(Accept(companionDeck, "duelcommander"), "Companion-only ban incorrectly bans main-deck Lutri");
            var legality = new DeckFormatLegality(); legality.PrepareForValidation("duelcommander", catalog);
            var lutriCard = DeckRepository.ResolveCard(lutri, catalog);
            Require(legality.Get(lutriCard, "duelcommander", DeckFormatLegality.Current, true) == "legal" && legality.Get(lutriCard, "duelcommander", DeckFormatLegality.Current, false, true) == "banned", "Commander/companion ban roles conflated");
            var alchemy = catalog.First(c => c.cardName == "Key to the Archive" && c.setCode == "YMID" && !c.printingAmbiguous);
            var paper = catalog.First(c => c.cardName == "Clifftop Retreat" && c.setCode != "YEOE" && !c.printingAmbiguous);
            var alchemyReprint = catalog.First(c => c.cardName == "Clifftop Retreat" && c.setCode == "YEOE" && !c.printingAmbiguous);
            Require(legality.Get(alchemy, "duelcommander", DeckFormatLegality.Current) == "not_legal"
                && legality.Get(alchemy, "duelcommander", DeckFormatLegality.NoBanlist) == "legal",
                "Duel current and full-pool ban-list choices were conflated");
            var editorLegality = new DeckFormatLegality();
            var editorRefresh = editorLegality.Refresh("duelcommander", DeckFormatLegality.Current, catalog);
            while (editorRefresh.MoveNext()) { }
            Require(editorLegality.Error == null
                && editorLegality.Get(alchemy, "duelcommander", DeckFormatLegality.Current) == "not_legal",
                "Deck editor refresh did not apply the paper-card pool");
            Require(legality.Get(paper, "duelcommander", DeckFormatLegality.Current) == "legal"
                && legality.Get(alchemyReprint, "duelcommander", DeckFormatLegality.Current) == "not_legal",
                "Paper and Alchemy printings were conflated");
            legality.PrepareForValidation("commander", catalog);
            var editorDeck = new DeckDefinition { format = "commander" };
            foreach (var key in new[] { "YDMU/27", "HBG/1", "J21/1", "ANB/3", "MTGBU/14", alchemyReprint.PrintingKey })
            {
                var digital = catalog.First(c => c.PrintingKey == key);
                Require(legality.Get(digital, "commander", DeckFormatLegality.Current) == "not_legal"
                    && legality.Get(digital, "commander", DeckFormatLegality.NoBanlist) == "legal"
                    && DeckRepository.GetAllowedCopiesToAdd(editorDeck, digital) == 0
                    && DeckRepository.AddCard(editorDeck, digital, 1, true) == 0
                    && !DeckCommander.Select(editorDeck, digital, new[] { key }, false, null),
                    "Commander accepted an Arena card or ignored N/A: " + key);
            }
            var casualKeys = new[] { "DS0/3", "DS0/4", "DS0/5", "MTGBU/15", "MTGBU/16", "MTGBU/17", "MTGBU/18", "MTGBU/19" };
            var casualCards = catalog.Where(c => !c.customContent && (c.setCode == "DS0" || c.setCode == "MTGBU")
                && casualKeys.Contains(c.PrintingKey)).ToArray();
            Require(casualCards.Select(c => c.PrintingKey).Distinct().Count() == casualKeys.Length, "Missing movie or Arena tutorial printing");
            var exchange = new DeckTextExchange(casualCards);
            legality.PrepareForValidation("standard", catalog);
            foreach (var card in casualCards)
            {
                var key = card.PrintingKey;
                var casual = new DeckDefinition { format = "commander", cards = new() { Entry("Plains", 98), Entry(card.cardName) },
                    commanders = new() { Entry("Kenrith, the Returned King") } };
                Require(legality.Get(card, "commander", DeckFormatLegality.Current) == "not_legal"
                    && legality.Get(card, "standard", DeckFormatLegality.NoBanlist) == "not_legal"
                    && legality.Get(card, "none", DeckFormatLegality.Current) == "legal"
                    && DeckRepository.GetAllowedCopiesToAdd(editorDeck, card) == 0
                    && !Accept(casual, "commander") && Accept(casual, "commander", true),
                    "Non-pool printing escaped Commander checks or was blocked in N/A: " + key);
                string list = "#main\n1 " + key + "\n#format commander";
                Require(!exchange.Import(list).Success && exchange.Import(list + "\n#banlist none").Success,
                    "Movie/tutorial import ignored the final banlist: " + key);
            }
            foreach (var key in new[] { "DS0/2", "ANB/117", "KLR/84", paper.PrintingKey })
            {
                var reprint = catalog.First(c => c.PrintingKey == key);
                Require(legality.Get(reprint, "commander", DeckFormatLegality.Current) == "legal"
                    && DeckRepository.GetAllowedCopiesToAdd(editorDeck, reprint) > 0,
                    "Commander rejected an ordinary reprint: " + key);
            }
            legality.PrepareForValidation("brawl", catalog);
            Require(legality.Get(alchemy, "brawl", DeckFormatLegality.Current) == "legal",
                "Alchemy was excluded from Brawl");
            var alchemyDeck = new DeckDefinition { format = "duelcommander", cards = new() { Entry("Plains", 98), Entry("Key to the Archive") }, commanders = new() { Entry("Isamaru, Hound of Konda") }, sideboard = new() };
            Require(!Accept(alchemyDeck, "duelcommander") && !Accept(alchemyDeck, "commander")
                && Accept(alchemyDeck, "commander", true) && Accept(alchemyDeck, "brawl"),
                "Commander/Duel/Brawl authority did not distinguish Alchemy legality");
            foreach (string rule in new[] { "duelcommander", "commander", "brawl" })
            {
                var unbanned = new DeckDefinition { format=rule, cards=new() { Entry("Forest",98), Entry("Black Lotus") }, commanders=new() { Entry("Azusa, Lost but Seeking") } };
                Require(!Accept(unbanned,rule) && Accept(unbanned,rule,true), rule + ": N/A did not independently lift the card list");
                unbanned.cards[0].count--;
                Require(!Accept(unbanned,rule,true), rule + ": N/A accepted 99 cards");
            }
            var restricted = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
            var recall = catalog.First(card => card.cardName == "Ancestral Recall" && !card.printingAmbiguous);
            restricted.cards.Add(new DeckEntry { cardId = recall.cardID, setCode = recall.setCode, collectorNumber = recall.CollectorNumber, count = 2 });
            Require(!Accept(restricted, "vintage"), "Two restricted copies accepted");
            restricted.cards[restricted.cards.Count - 1].count = 1;
            Require(Accept(restricted, "vintage"), "Single restricted copy rejected");
            CheckSeriesFormats();
            const string result = "PASS: room formats, Vintage restricted counts, Duel/Brawl 100-card rules, and card pool checks for Alchemy, movie and tutorial cards. Native commander eligibility is validated separately.";
            Debug.Log(result); return result;
        }
        finally { UnityEngine.Object.DestroyImmediate(owner); }
    }
    public static void CheckSeriesFormats()
    {
        var sanitize = typeof(OnlineMatchService).GetMethod("SanitizeRoomConfig", BindingFlags.Static | BindingFlags.NonPublic);
        void Check(string format, int requested, int expected, bool teams = false)
        {
            var config = new OnlineRoomConfig { formatId = format, bestOf = requested, twoHeadedGiant = teams };
            if (format == "draft") config.sealedBoosters = new[] { "M12" };
            var sanitized = (OnlineRoomConfig)sanitize.Invoke(null, new object[] { config });
            var copy = JsonUtility.FromJson<OnlineRoomConfig>(JsonUtility.ToJson(sanitized));
            Require(copy.formatId == format && copy.bestOf == expected, $"{format} BO{requested} became BO{copy.bestOf}");
        }
        foreach (string format in new[] { "modern", "duelcommander", "draft" })
            foreach (int length in new[] { 1, 3, 5 }) Check(format, length, length);
        Check("modern", 4, 1);
        Check("modern", 5, 1, teams: true);
        Check("commander", 5, 1);
        Check("brawl", 5, 1);
    }

    private static void CheckEditionIndex()
    {
        const string current = DeckFormatLegality.Current;
        var legal = new CardDefinition { cardName = "Test Edition", setCode = "m12" };
        var other = new CardDefinition { cardName = "test edition", setCode = "M12", printingSet = "NO_SUCH_SET" };
        var missing = new CardDefinition { cardName = "No edition", setCode = " " };
        var shortList = new[] { legal, null, missing, other, other };
        var rules = DeckFormatLegality.ForSearch("modern", shortList);
        Require(rules.Get(other, "modern", current) == "legal", "A later printing hid an eligible earlier edition.");
        Require(rules.Get(missing, "modern", current) == "not_legal", "Empty set matched.");
        rules.PrepareForValidation("modern", new[] { other, null, missing, other, other });
        Require(rules.Get(legal, "modern", current) == "not_legal", "Replaced catalog or preferred set ignored.");

        var longer = new CardDefinition[4001];
        longer[0] = other;
        longer[4000] = legal;
        var refresh = rules.Refresh("modern", current, longer);
        Require(refresh.MoveNext() && rules.Get(other, "modern", current) == "not_legal",
            "A partially indexed catalog was published.");
        while (refresh.MoveNext()) { }
        Require(rules.Error == null && rules.Get(other, "modern", current) == "legal", "Final printing was skipped.");
    }

    private static void Require(bool condition, string message) { if (!condition) throw new InvalidOperationException(message); }
}
#endif
