using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

// Registration belongs to the draft pod. Only the active 60+ cards and their
// commander color choices are used by the battle at the assigned table.
internal static class CommanderDraft
{
    internal const int Minimum = 60, PackSize = 20;
    internal static readonly string[] Sets = { "CMR", "CLB", "CMM" };
    internal static bool ValidSeats(int seats) => seats is >= 4 and <= 8;
    internal static int FirstTable(int seats) => seats <= 5 ? seats : (seats + 1) / 2;
    internal static string Tables(int seats) => seats <= 5 ? $"{seats} 人一桌" : $"{FirstTable(seats)} 人桌 + {seats/2} 人桌";

    // The order describes battle positions only. Never renumber the draft seats or their pools.
    internal static int[] Arrange(int seats, Func<int,bool> human, Random rng)
    {
        if (!LimitedDraft.ValidSeats(seats)) throw new ArgumentOutOfRangeException(nameof(seats));
        if (seats <= 5) return Enumerable.Range(1,seats).ToArray();
        var shuffled = Enumerable.Range(1,seats).OrderBy(_ => rng.Next()).ToArray();
        int split = FirstTable(seats);
        var result = new int[seats];
        int index = 0;
        foreach (int seat in shuffled.OrderByDescending(human)) {
            result[index/2 + (index%2)*split] = seat;
            index++;
        }
        return result;
    }
    internal static string SetName(string set) => set switch {
        "CMR" => "指挥官传奇",
        "CLB" => "指挥官传奇：争战博德之门",
        "CMM" => "指挥官大师",
        _ => set
    };
    internal static string Fallback(string set) => Sets.Contains(set) ? set + "/1" : null;

    // The dedicated server strips almost all rules text. Resolve eligibility
    // and identity from the same registered construction facets as the editor.
    private static CardDefinition Card(string key)
    {
        if (string.IsNullOrEmpty(key)) return null;
        var db = CardDatabaseRepository.LoadAll();
        CardDatabaseRepository.TryResolveSharedPrinting(db, key, out var card);
        return card;
    }

    private static DeckEditorRules.Entry Rule(string key)
    {
        DeckEditorRules.EnsureLoaded();
        return DeckEditorRules.Get(Card(key));
    }

    private sealed class Product
    {
        internal readonly Dictionary<string, char> ranks = new();
        internal readonly List<string> commons = new(), uncommons = new(), rares = new();
        internal readonly List<string> legends = new(), legendaryUncommons = new(), legendaryRares = new();
        internal readonly List<string> backgrounds = new(), rareBackgrounds = new(), returningLegends = new();
        internal readonly List<string> foilCommons = new(), foilUncommons = new(), foilRares = new();
        internal readonly int revision;

        internal Product(string set)
        {
            string file = set switch {
                "CMR" => "Commander Legends",
                "CLB" => "Commander Legends Battle for Baldur's Gate",
                "CMM" => "Commander Masters",
                _ => throw new ArgumentException("不支持的指挥官轮抽系列。")
            };
            var names = new HashSet<string>(StringComparer.Ordinal);
            string section = "";
            foreach (string raw in CardDataFiles.ReadLines("editions/" + file + ".txt")) {
                string line = raw.Trim();
                if (line.StartsWith("[")) { section = line; continue; }
                bool etched = set == "CMR" && section == "[etched]";
                if ((!etched && section != "[cards]") || line.Length == 0 || line.StartsWith("#")) continue;
                var fields = line.Split(new[] { ' ' }, 3);
                string key = set + "/" + fields[0];
                char rank = fields[1][0];
                if (rank == 'L') continue; // CMM basic lands are not Draft Booster slots.
                var rule = Rule(key) ?? throw new InvalidDataException("缺少指挥官轮抽资料 " + key);
                var card = Card(key);
                // Only the returning legends provide new game pieces. Use normal
                // printings for alternative treatments of cards in the base set.
                if (!names.Add(card.cardName)) continue;
                ranks.Add(key, rank);
                if (etched) { returningLegends.Add(key); continue; }
                if (rank == 'S') continue;
                bool rare = rank is 'R' or 'M';
                int weight = rank == 'R' ? 2 : 1;
                Add(rare ? foilRares : rank == 'C' ? foilCommons : foilUncommons, key, weight);
                if (!rule.commander) {
                    Add(rare ? rares : rank == 'C' ? commons : uncommons, key, weight);
                } else if (set == "CLB" && IsBackground(card)) {
                    (rare ? rareBackgrounds : backgrounds).Add(key);
                } else {
                    Add(rare ? legendaryRares : legendaryUncommons, key, weight);
                    Add(legends, key, rare ? weight : 6);
                }
            }
            if (ranks.Count != (set == "CMR" ? 393 : set == "CMM" ? 436 : 361) ||
                !ranks.ContainsKey(Fallback(set)) || legendaryUncommons.Count < 2 || legendaryRares.Count == 0 ||
                set == "CLB" && (backgrounds.Count != 20 || rareBackgrounds.Count != 5))
                throw new InvalidDataException("指挥官轮抽牌表不完整 " + set);
            revision = CardDatabaseRepository.CatalogRevision;
        }

        private static void Add(List<string> sheet, string key, int weight)
        {
            for (int i = 0; i < weight; i++) sheet.Add(key);
        }
    }

    private static readonly Dictionary<string, Product> Products = new();
    private static Product Sheets(string set)
    {
        if (!Products.TryGetValue(set, out var product) || product.revision != CardDatabaseRepository.CatalogRevision)
            Products[set] = product = new Product(set);
        return product;
    }

    // Draft Booster slots follow the three Wizards product guides. The
    // independent foil may duplicate a nonfoil; undisclosed finish odds are
    // approximated. Only physical cards, never ads or tokens, enter the pod.
    internal static List<string> DrawPack(string set, Random random)
    {
        var sheets = Sheets(set);
        var pack = new List<string>(PackSize);
        void Draw(List<string> sheet, int count = 1)
        {
            while (count-- > 0) {
                string key;
                do key = sheet[random.Next(sheet.Count)]; while (pack.Contains(key));
                pack.Add(key);
            }
        }
        bool piper = random.Next(6) == 0;
        Draw(sheets.commons, (set == "CMM" ? 11 : 13) - (piper ? 1 : 0));
        if (piper) pack.Add(Fallback(set));
        Draw(sheets.uncommons, 3);
        Draw(sheets.rares);
        switch (set) {
            case "CMR":
                Draw(sheets.legends, 2);
                break;
            case "CLB":
                Draw(random.Next(100) < 31 ? sheets.legendaryRares : sheets.legendaryUncommons);
                Draw(random.Next(12) == 0 ? sheets.rareBackgrounds : sheets.backgrounds);
                break;
            case "CMM":
                Draw(sheets.legendaryUncommons, 2);
                Draw(sheets.legendaryRares);
                Draw(random.Next(3) == 0 ? sheets.rares : sheets.uncommons);
                break;
        }
        int foil = random.Next(12);
        var finish = set == "CMR" && random.Next(24) == 0 ? sheets.returningLegends :
            foil < 7 ? sheets.foilCommons : foil < 10 ? sheets.foilUncommons : sheets.foilRares;
        pack.Add(finish[random.Next(finish.Count)]);
        return pack;
    }

    internal static char RarityOf(string set, string key) =>
        Sheets(set).ranks.TryGetValue(key, out char rank) ? rank : 'C';

    internal static bool ValidPool(SealedPool pool)
    {
        if (pool?.format != LimitedDraft.Commander || !LimitedDraft.ValidProduct(pool.format, pool.boosterSets) ||
            !pool.draftDoublePick || !ValidSeats(pool.draftSeats) || DraftRegistration.HasData(pool.draftSetup) ||
            pool.draftExtraSets?.Length > 0 || pool.draftRoundSizes?.Length != LimitedDraft.Rounds ||
            pool.draftRoundSizes.Any(n => n != PackSize) || pool.opened?.Length != LimitedDraft.Rounds * PackSize) return false;
        var ranks = Sheets(pool.SetAt(0)).ranks;
        return pool.opened.All(k => k != null && ranks.ContainsKey(k));
    }

    private static bool IsBackground(CardDefinition card) =>
        !card.HasType(CardType.Creature) && card.subtypes?.Split(' ').Contains("Background") == true;

    internal static string[] Candidates(SealedPool pool)
    {
        string fallback = Fallback(pool.SetAt(0));
        return pool.opened.Where(k => k != fallback && Rule(k)?.commander == true)
            .Concat(new[] { fallback, fallback }).ToArray();
    }

    private static bool Eligible(string set, string key) =>
        key != null && Sets.Contains(set) && Sheets(set).ranks.ContainsKey(key) && Rule(key)?.commander == true;

    internal static bool CanLead(string set, string key) => Eligible(set, key) && !IsBackground(Card(key));

    internal static bool CanPair(string set, string firstKey, string secondKey)
    {
        if (!Eligible(set, firstKey) || !Eligible(set, secondKey)) return false;
        bool Single(string key) { int mask = Rule(key).identity; return (mask & (mask - 1)) == 0; }
        if (set == "CMM" && Single(firstKey) && Single(secondKey)) return true;
        if (firstKey == secondKey) {
            // Constructed partner lists exclude the card itself. Commander
            // Draft permits two copies of the same partner or two Faceless Ones.
            return firstKey == Fallback(set) ||
                   set == "CMR" && DeckEditorRules.CanPartner(Card(firstKey), Card(Fallback(set)));
        }
        return DeckEditorRules.CanPartner(Card(firstKey), Card(secondKey));
    }

    internal static int Identity(DeckDefinition deck)
    {
        int mask = DeckCommanderColors.Mask(deck);
        if (deck?.commanders != null)
            foreach (var e in deck.commanders) mask |= Rule(e?.PrintingKey)?.identity ?? 0;
        return mask;
    }

    internal static bool InIdentity(string key, int mask) => Rule(key) is { } rule && (rule.identity & ~mask) == 0;

    internal static DeckDefinition Build(SealedPool pool, IEnumerable<string> main, IEnumerable<string> leaders, string colors)
    {
        var deck = new DeckDefinition { format = LimitedDraft.Commander, name = SealedPool.Title(pool.format), commanderColors = colors ?? "" };
        foreach (string key in pool.opened) SealedPool.Change(deck.sideboard, key, 1);
        string free = Fallback(pool.SetAt(0));
        foreach (string key in leaders) {
            deck.commanders.Add(SealedPool.Entry(key));
            if (key != free) SealedPool.Change(deck.sideboard, key, -1);
        }
        foreach (string key in main) {
            SealedPool.Change(deck.cards, key, 1);
            SealedPool.Change(deck.sideboard, key, -1);
        }
        return deck;
    }

    internal static bool Accepts(SealedPool pool, DeckDefinition deck, out string error)
    {
        error = "请使用本次指挥官轮抽的牌池组牌，未用的牌留在备牌。";
        if (deck?.format != LimitedDraft.Commander || !ValidPool(pool) || deck.cards == null || deck.sideboard == null ||
            DeckCompanion.Has(deck) || deck.attractions?.Count > 0 || deck.contraptions?.Count > 0 ||
            DraftRegistration.HasData(deck.draftSetup) || !string.IsNullOrEmpty(deck.crypticSpiresColors)) return false;
        var leaders = deck.commanders;
        string set = pool.SetAt(0);
        if (leaders == null || leaders.Count is < 1 or > 2 || leaders.Any(e => e?.count != 1) ||
            !(leaders.Count == 1 ? CanLead(set, leaders[0].PrintingKey) : CanPair(set, leaders[0].PrintingKey, leaders[1].PrintingKey))) {
            error = "请选择一位合法主将，或两位可共同担任主将的牌。";
            return false;
        }
        if (!DeckCommanderColors.Valid(deck, out error)) return false;
        int identity = Identity(deck);
        var available = pool.opened.GroupBy(k => k).ToDictionary(g => g.Key, g => g.Count());
        string free = Fallback(set);
        foreach (var entry in leaders.Where(e => e.PrintingKey != free).Concat(deck.cards).Concat(deck.sideboard)) {
            if (entry == null || entry.count <= 0) { error = "牌张数量无效。"; return false; }
            string key = entry.PrintingKey;
            if (pool.IsBasic(key)) continue;
            if (!available.TryGetValue(key, out int n) || n < entry.count) { error = "使用了牌池以外的牌。"; return false; }
            available[key] -= entry.count;
        }
        if (available.Values.Any(n => n != 0)) { error = "未用的轮抽牌需保留在备牌。"; return false; }
        if (deck.cards.Any(e => !InIdentity(e.PrintingKey, identity))) { error = "主牌中有不符合主将标识色的牌。"; return false; }
        if (deck.cards.Sum(e => (long)e.count) + leaders.Count < Minimum) { error = "主牌与主将合计至少需要 60 张。"; return false; }
        error = null;
        return true;
    }

    // Score every legal commander combination, including both selectable-color
    // slots. A table of 32 masks avoids re-scanning the pool for every pairing.
    private static (string[] leaders, string colors) ChooseLeaders(SealedPool pool)
    {
        string set = pool.SetAt(0), free = Fallback(set);
        var score = new int[32];
        foreach (string key in pool.opened) {
            var rule = Rule(key);
            if (rule.land) continue;
            for (int mask = 1; mask < score.Length; mask++)
                if ((rule.identity & ~mask) == 0) score[mask]++;
        }
        int best = int.MinValue;
        string[] leaders = null;
        string colors = "";
        void Consider(string first, string second)
        {
            int shared = Rule(first).identity | (second == null ? 0 : Rule(second).identity);
            foreach (char a in first == free ? SpiresChoices.Colors : "-")
            foreach (char b in second == free ? SpiresChoices.Colors : "-") {
                int mask = shared;
                if (a != '-') mask |= 1 << SpiresChoices.Colors.IndexOf(a);
                if (b != '-') mask |= 1 << SpiresChoices.Colors.IndexOf(b);
                if (mask == 0) continue;
                int value = Math.Min(36, score[mask]) * 2 + (first == free ? 0 : 3) + (second == null || second == free ? 0 : 2);
                if (value <= best) continue;
                best = value;
                leaders = second == null ? new[] { first } : new[] { first, second };
                colors = a == '-' && b == '-' ? "" : second == null ? a.ToString() : new string(new[] { a, b });
            }
        }
        var candidates = Candidates(pool);
        for (int i = 0; i < candidates.Length; i++) {
            string first = candidates[i];
            if (!CanLead(set, first)) continue;
            Consider(first, null);
            for (int j = 0; j < candidates.Length; j++) {
                if (i == j || j < i && CanLead(set, candidates[j])) continue;
                if (CanPair(set, first, candidates[j])) Consider(first, candidates[j]);
            }
        }
        return (leaders, colors);
    }

    internal static DeckDefinition Suggest(SealedPool pool, string[] leaders = null, string colors = null)
    {
        if (leaders == null || leaders.Length == 0) (leaders, colors) = ChooseLeaders(pool);
        var draft = Build(pool, Array.Empty<string>(), leaders, colors);
        int mask = Identity(draft);
        var available = draft.sideboard.Where(e => InIdentity(e.PrintingKey, mask))
            .SelectMany(e => Enumerable.Repeat(Card(e.PrintingKey), e.count)).ToArray();
        var spells = available.Where(c => !c.HasType(CardType.Land))
            .OrderBy(c => Math.Abs(c.GetManaCost().Total - 3))
            .ThenByDescending(c => c.HasType(CardType.Creature)).ToList();
        int mainSize = Minimum - leaders.Length;
        var chosen = spells.Take(mainSize - 24).ToList();
        var main = chosen.Select(c => c.PrintingKey).ToList();
        var draftedLands = available.Where(c => c.HasType(CardType.Land)).Select(c => c.PrintingKey);
        string[] lands = pool.BasicLands();
        var colorsInDeck = Enumerable.Range(0, 5).Where(i => (mask & (1 << i)) != 0).ToArray();
        if (colorsInDeck.Length != 0) {
            // A proportional split alone can leave a commander without even
            // one source of its splash color. Reserve basics for the highest
            // single cost in each color before spending slots on utility lands.
            var demand = new int[5];
            var added = new int[5];
            foreach (int i in colorsInDeck) demand[i] = added[i] = 1;
            foreach (var card in chosen.Concat(leaders.Select(Card))) {
                var cost = card.GetManaCost();
                int[] pips = { cost.White, cost.Blue, cost.Black, cost.Red, cost.Green };
                int identity = DeckEditorRules.Get(card).identity;
                foreach (int i in colorsInDeck) {
                    added[i] = Math.Max(added[i], pips[i]);
                    if ((identity & (1 << i)) != 0) demand[i] += Math.Max(1, pips[i]);
                }
            }
            main.AddRange(draftedLands.Take(mainSize - main.Count - added.Sum()));
            foreach (int i in colorsInDeck) main.AddRange(Enumerable.Repeat(lands[i], added[i]));
            while (main.Count < mainSize) {
                int i = colorsInDeck.OrderByDescending(c => (double)demand[c] / (1 + added[c])).First();
                main.Add(lands[i]);
                added[i]++;
            }
        } else {
            // A deliberately chosen colorless commander can't add colored basics.
            main.AddRange(draftedLands.Take(mainSize - main.Count));
            main.AddRange(spells.Skip(mainSize - 24).Take(mainSize - main.Count).Select(c => c.PrintingKey));
        }
        return Build(pool, main, leaders, colors);
    }

    internal static DeckDefinition BattleDeck(DeckDefinition deck) => new() {
        name = deck.name, format = "commander", commanderColors = deck.commanderColors,
        commanders = deck.commanders.Select(e => SealedPool.Entry(e.PrintingKey)).ToList(),
        cards = deck.cards.Select(e => SealedPool.Entry(e.PrintingKey, e.count)).ToList(),
        mainOrder = deck.mainOrder == null ? new List<string>() : new List<string>(deck.mainOrder)
    };
}
