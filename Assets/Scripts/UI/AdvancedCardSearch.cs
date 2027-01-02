using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text.RegularExpressions;

// A draft is independent of the active collection query; compile once when Apply is pressed.
[Serializable]
public sealed class AdvancedCardSearch
{
    public string Query = "", Name = "", Rules = "", Type = "", Mana = "", Value = "", Power = "", Toughness = "", Loyalty = "", Sets = "", Artist = "", From = "", To = "";
    public int Colors, Identity, ColorMode, IdentityMode = 3, Rarity, Layout, Format, Status, Source, Sort;
    public bool Unique = true;
    public bool AnyType;
    public bool CommanderFit, CompanionFit, CommanderNoBanlist;
    public int Games = 1;
    public string Banlist = DeckFormatLegality.Current;
    public void UseDeckFormat(string format,string banlist)
    {
        Format = format=="none" ? 0 : Array.IndexOf(DeckFormatLegality.Keys,format)+1;
        CommanderNoBanlist = DeckCommander.IsFormat(format) && banlist==DeckFormatLegality.NoBanlist;
        Banlist = Format>0 && !CommanderNoBanlist && !string.IsNullOrEmpty(banlist)
            && banlist!=DeckFormatLegality.Current && DeckFormatLegality.Dates(format).Contains(banlist)
            ? banlist : DeckFormatLegality.Current;
        Status = 0;
        Games = format is "historic" or "timeless" ? 2 : CommanderNoBanlist ? 7 : 1;
    }
    static readonly char[] SetSeparators = { ',', '，', ';', '；' };
    public static readonly string[] Rarities = { "", "common", "uncommon", "rare", "mythic", "special", "bonus" };
    public static readonly string[] Layouts = { "", "normal", "transform", "modal_dfc", "adventure", "split", "flip", "meld", "saga", "class" };
    public AdvancedCardSearch Copy() => (AdvancedCardSearch)MemberwiseClone();

    // Source and deck fit are handled by the collection. Ordering does not filter printings.
    public bool HasSearchOptions => HasPrintingFilters || Source != 0 || Sort != 0 || !Unique;
    public bool HasPrintingFilters => Colors != 0 || Identity != 0 || Rarity != 0 || Layout != 0
        || Format != 0 || Status != 0 || Games != 1
        || new[] { Name, Rules, Type, Mana, Value, Power, Toughness, Loyalty, Artist, From, To }
            .Any(value => !string.IsNullOrWhiteSpace(value))
        || SetTerms(Sets).Any();

    internal static IEnumerable<string> SetTerms(string input) => (input ?? "").Split(SetSeparators, StringSplitOptions.RemoveEmptyEntries)
        .Select(term => term.Trim()).Where(term => term.Length > 0);

    Func<CardDefinition, CardSearchMetadata.Entry, bool> CompileSetFilter(IReadOnlyList<CardDefinition> cards)
    {
        var comparer = StringComparer.OrdinalIgnoreCase;
        var terms = SetTerms(Sets).Distinct(comparer).ToArray();
        if (terms.Length == 0) return null;
        var codes = new HashSet<string>(comparer);
        var aliases = new HashSet<string>(comparer);
        var fragments = new List<string>();
        var catalog = SetBrowserPanel.Entries;
        foreach (var term in terms)
        {
            // The picker writes printing set codes. Never reinterpret ONE as part of "Throne".
            if (catalog.Any(e => comparer.Equals(e.code, term)) || cards.Any(c => comparer.Equals(c.setCode, term)))
            {
                codes.Add(term);
                continue;
            }
            if (cards.Any(c => comparer.Equals(c.printingSet, term)))
            {
                aliases.Add(term);
                continue;
            }
            var exactNames = catalog.Where(e => comparer.Equals(e.name, term)
                || comparer.Equals(e.zh, term) || comparer.Equals(e.ja, term)).ToArray();
            if (exactNames.Length > 0)
            {
                codes.UnionWith(exactNames.Select(e => e.code));
                continue;
            }
            codes.UnionWith(SetBrowserPanel.MatchingCodes(term));
            fragments.Add(term);
        }
        return (card, meta) =>
        {
            if (codes.Contains(card.setCode) || aliases.Contains(card.printingSet)) return true;
            foreach (var term in fragments)
                if (Contains(meta?.setName, term)) return true;
            return false;
        };
    }

    public Func<CardDefinition, bool> Compile(IReadOnlyList<CardDefinition> cards)
        => Compile(cards, null);

    internal Func<CardDefinition, bool> Compile(IReadOnlyList<CardDefinition> cards, DeckFormatLegality prepared)
    {
        var value = Number(Value); var power = Number(Power); var toughness = Number(Toughness); var loyalty = Number(Loyalty);
        int from = Date(From), to = Date(To);
        if (from > 0 && to > 0 && from > to) throw new FormatException("日期范围无效");
        var matchesSet = CompileSetFilter(cards);
        var mana = Symbols(Mana);
        var nameTerms = TextTerms(Name);
        var matchesType = CompileTypeFilter(Type, AnyType);
        var rulesTerms = TextTerms(Rules);
        bool hasText = nameTerms.Length != 0 || rulesTerms.Length != 0 || !string.IsNullOrWhiteSpace(Type);
        var costCache = new Dictionary<string, Dictionary<string, int>>(StringComparer.Ordinal);
        var textCache = new Dictionary<string, bool>(StringComparer.Ordinal);
        int textRevision = GamePreferences.Revision;
        string format = Format == 0 ? null : DeckFormatLegality.Keys[Format - 1];
        bool noBanlist = CommanderNoBanlist && DeckCommander.IsFormat(format);
        var legality = format == null ? null : prepared ?? DeckFormatLegality.ForSearch(noBanlist ? "none" : format, cards, Banlist);
        return card =>
        {
            if (textRevision != GamePreferences.Revision)
            {
                textCache.Clear();
                textRevision = GamePreferences.Revision;
            }
            if (!MainMenuController.MatchesCollectionFilter(card, Query, Source)) return false;
            if (hasText)
            {
                if (card.customContent || !textCache.TryGetValue(card.cardName, out bool textMatch))
                {
                    textMatch = TextMatches(card, nameTerms, 1) && matchesType(card) && TextMatches(card, rulesTerms, 3);
                    if (!card.customContent) textCache[card.cardName] = textMatch;
                }
                if (!textMatch) return false;
            }
            var meta = CardSearchMetadata.Get(card);
            if(card.customContent ? (Games&1)==0 : meta==null || (meta.games&Games)==0) return false;
            if (format == null)
            {
                // Local custom cards have no official banned/restricted classification.
                int allowed = Status == 0 ? 3 : 1 << Status;
                if (card.customContent ? Status != 0 : (meta.legalityMask & allowed) == 0) return false;
            }
            if ((Colors != 0 && (meta == null || !ColorMatches(meta.colors, Colors, ColorMode)))
                || (Identity != 0 && (meta == null || !ColorMatches(meta.identity, Identity, IdentityMode)))) return false;
            if (Value.Length > 0 && (meta == null || !value(meta.manaValue))) return false;
            if (Rarity > 0 && (meta == null || meta.rarity != Rarities[Rarity])) return false;
            if (Layout > 0 && (meta == null || meta.layout != Layouts[Layout])) return false;
            if (Artist.Length > 0 && (meta == null || !Contains(meta.artist, Artist))) return false;
            if ((from > 0 || to > 0) && (meta == null || meta.released == 0 || meta.released < from || (to > 0 && meta.released > to))) return false;
            if (matchesSet != null && !matchesSet(card, meta)) return false;
            if (format != null)
            {
                // These have their own variant decks. A format defined by a
                // ban list alone otherwise admits every scheme, plane and avatar.
                if(format!="none" && !noBanlist && meta?.layout is "scheme" or "planar" or "vanguard")return false;
                // Local rules can distinguish digital and paper printings of the same name.
                string state = legality.Get(card, format, noBanlist ? DeckFormatLegality.NoBanlist : Banlist);
                if (Status == 0 ? state != "legal" && state != "restricted"
                    : state != (Status == 1 ? "restricted" : "banned")) return false;
            }
            bool stats = Power.Length > 0 || Toughness.Length > 0 || Loyalty.Length > 0 || mana.Count > 0;
            if (!stats) return true;
            // P/T and mana constraints must be satisfied by the same face/part.
            if (card.features != null && card.features.Count > 0)
                return card.features.Any(f => f != null && Face(f.cardName, f.cardTypes, f.manaCost, f.powerExpression, f.toughnessExpression, f.attack, f.defence, f.loyalty));
            return Face(card.cardName, card.cardTypes, card.manaCost, null, null, card.attack, card.defence, card.loyalty);

            bool Face(string faceName, CardType type, string cost, string p, string t, int attack, int defence, int loy)
            {
                if ((Power.Length > 0 || Toughness.Length > 0) && (type & CardType.Creature) == 0) return false;
                if (Loyalty.Length > 0)
                {
                    if ((type & CardType.Planeswalker) == 0) return false;
                    var printed = meta?.loyaltyOverrides?.FirstOrDefault(entry => entry.face == faceName);
                    if (printed != null && !int.TryParse(printed.value, out loy)) return false;
                    if (!loyalty(loy)) return false;
                }
                if (Power.Length > 0 && !Stat(p, attack, power) || Toughness.Length > 0 && !Stat(t, defence, toughness)) return false;
                if (mana.Count == 0) return true;
                cost = cost ?? "";
                if (!costCache.TryGetValue(cost, out var actual)) costCache[cost] = actual = Symbols(cost, false);
                return mana.All(pair => actual.TryGetValue(pair.Key, out int count) && count >= pair.Value);
            }
        };
    }
    static bool Stat(string expression, int fallback, Func<float, bool> test)
        => string.IsNullOrWhiteSpace(expression) ? test(fallback) : float.TryParse(expression, NumberStyles.Float, CultureInfo.InvariantCulture, out float n) && test(n);
    public static bool ColorMatches(int actual, int selected, int mode)
    {
        if (selected == 32) return actual == 0;
        return mode == 0 ? (actual & selected) != 0 : mode == 1 ? (actual & selected) == selected : mode == 2 ? actual == selected : (actual & ~selected) == 0;
    }
    static bool Contains(string text, string term) => (text ?? "").IndexOf(term.Trim(), StringComparison.OrdinalIgnoreCase) >= 0;
    static string[] TextTerms(string query) => string.IsNullOrWhiteSpace(query) ? Array.Empty<string>()
        : query.Split(new[] { ' ', '　' }, StringSplitOptions.RemoveEmptyEntries);
    internal static IEnumerable<string> TypeTerms(string input) =>
        CardTypeText.Parts(input.Replace('　', ' ').Replace('，', ' ').Replace(',', ' ').Replace('、', ' '))
            .Select(CardTypeText.Term).Distinct(StringComparer.OrdinalIgnoreCase);

    static Func<CardDefinition, bool> CompileTypeFilter(string input, bool any)
    {
        if (string.IsNullOrWhiteSpace(input)) return _ => true;
        var terms = TypeTerms(input).ToArray();
        if (terms.Length == 0) return _ => true;

        // Resolve picker labels to flags. Substring matching "法术" would also find "法术师".
        var tests = new List<Func<CardType, CardSupertype, string, bool>>();
        var subtypes = new Dictionary<string, HashSet<string>>(StringComparer.Ordinal);
        foreach (var term in terms)
        {
            bool Matches(string name) => term.Equals(name, StringComparison.OrdinalIgnoreCase)
                || term.Equals(CardTypeText.Term(name), StringComparison.OrdinalIgnoreCase);
            var type = Enum.GetNames(typeof(CardType)).FirstOrDefault(n => n != "None" && Matches(n));
            var super = Enum.GetNames(typeof(CardSupertype)).FirstOrDefault(n => n != "None" && Matches(n));
            if (type != null)
            {
                var flag = (CardType)Enum.Parse(typeof(CardType), type);
                tests.Add((types, _, _) => (types & flag) != 0);
            }
            else if (super != null)
            {
                var flag = (CardSupertype)Enum.Parse(typeof(CardSupertype), super);
                tests.Add((_, supers, _) => (supers & flag) != 0);
            }
            else tests.Add((_, _, line) => MatchesSubtype(line, term));
        }
        bool MatchesSubtype(string line, string term)
        {
            if (string.IsNullOrEmpty(line)) return false;
            if (!subtypes.TryGetValue(line, out var names))
            {
                names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                foreach (string part in CardTypeText.Parts(line.Replace(',', ' ')))
                {
                    names.Add(part);
                    names.Add(CardTypeText.Term(part));
                }
                subtypes.Add(line, names);
            }
            return names.Contains(term);
        }
        bool Face(CardType types, CardSupertype supers, string line)
        {
            foreach (var test in tests)
                if (test(types, supers, line) == any) return any;
            return !any;
        }
        return card =>
        {
            if (Face(card.cardTypes, card.supertypes, card.subtypes)) return true;
            if (card.features != null)
                foreach (var face in card.features)
                    if (face != null && Face(face.cardTypes, face.supertypes, face.subtypes)) return true;
            return false;
        };
    }
    static bool TextMatches(CardDefinition card, string[] terms, int field)
    {
        // A nickname must be the whole input, never a word in a name like "Forked Bolt".
        if (field == 1 && terms.Length == 1 && CardSearchAliases.Matches(card, terms[0]) is bool hit) return hit;
        foreach (string term in terms)
        {
            string original = field == 1 ? card.cardName : card.description;
            bool found = Contains(original, term) || GamePreferences.MatchesCurrentCardTranslation(card, term, field);
            if (!found && card.features != null) found = card.features.Any(f => f != null && Contains(field == 1 ? f.cardName : f.description, term));
            if (!found) return false;
        }
        return true;
    }
    public static Func<float, bool> Number(string input)
    {
        if (string.IsNullOrWhiteSpace(input)) return _ => true;
        if (input.IndexOfAny(new[] { '&', '|', '＆', '｜' }) < 0) return Comparison(input);
        // Compile once per search. Each alternative is a conjunction on the same value.
        var alternatives = input.Replace('＆', '&').Replace('｜', '|').Split('|')
            .Select(group => group.Split('&').Select(Comparison).ToArray()).ToArray();
        return value =>
        {
            foreach (var group in alternatives)
            {
                bool matches = true;
                foreach (var test in group)
                    if (!test(value)) { matches = false; break; }
                if (matches) return true;
            }
            return false;
        };
    }
    static Func<float, bool> Comparison(string input)
    {
        if (string.IsNullOrWhiteSpace(input)) throw new FormatException("请补全数值条件，例如 >=3&<5 或 <=2|>=5");
        var m = Regex.Match(input.Trim(), @"^(<=|>=|!=|=|<|>)?\s*(-?\d+(?:\.\d+)?)$");
        if (!m.Success || !float.TryParse(m.Groups[2].Value, NumberStyles.Float, CultureInfo.InvariantCulture, out float n)
            || float.IsInfinity(n)) throw new FormatException("数值格式无效，例如 >=3");
        switch (m.Groups[1].Value)
        {
            case "<": return x => x < n; case ">": return x => x > n;
            case "<=": return x => x <= n; case ">=": return x => x >= n;
            case "!=": return x => x != n; default: return x => x == n;
        }
    }
    static int Date(string input)
    {
        if (string.IsNullOrWhiteSpace(input)) return 0;
        if (!DateTime.TryParseExact(input.Trim(), "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var date)) throw new FormatException("日期格式应为 YYYY-MM-DD");
        return date.Year * 10000 + date.Month * 100 + date.Day;
    }
    static readonly HashSet<string> ManaSymbols = new HashSet<string>(
        SearchInsertionMenu.ManaGroups().SelectMany(group => group.Values), StringComparer.Ordinal);

    static Dictionary<string, int> Symbols(string input, bool validate = true)
    {
        var result = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        if (string.IsNullOrWhiteSpace(input)) return result;
        string normalized = input.Replace(" ", "").ToUpperInvariant();
        int end = 0;
        foreach (Match m in Regex.Matches(normalized, @"\{([^{}]+)\}"))
        {
            string key = m.Groups[1].Value;
            if (validate && (m.Index != end || (!ManaSymbols.Contains(m.Value) && !key.All(ch => ch >= '0' && ch <= '9'))))
                throw new FormatException("费用格式无效，例如 {2}{U}{U}");
            result[key] = result.TryGetValue(key, out int n) ? n + 1 : 1;
            end = m.Index + m.Length;
        }
        if (validate && end != normalized.Length) throw new FormatException("费用格式无效，例如 {2}{U}{U}");
        return result;
    }
    // Filter each printing first. Changing a display preference must never change
    // which set/number gets added to a deck or bring a filtered printing back.
    static string RuleName(CardDefinition c) => c.customContent ? null :
        !string.IsNullOrEmpty(c.oracleID) ? c.oracleID : c.cardName;

    public static int CountCards(IEnumerable<CardDefinition> cards)
    {
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        int total = 0;
        foreach (var card in cards)
        {
            if (card == null) continue;
            var name = RuleName(card);
            if (string.IsNullOrEmpty(name) || names.Add(name)) total++;
        }
        return total;
    }

    void CollapsePrintings(List<CardDefinition> results, string query)
    {
        var positions = new Dictionary<string,int>(StringComparer.OrdinalIgnoreCase);
        string printingQuery = query.Contains("/") ? query : null;
        int count = 0;
        for (int i = 0; i < results.Count; i++)
        {
            var card = results[i];
            string name = RuleName(card);
            if (!string.IsNullOrEmpty(name))
            {
                if (positions.TryGetValue(name, out int slot))
                {
                    if (Prefer(card, results[slot], printingQuery)) results[slot] = card;
                    continue;
                }
                positions.Add(name, count);
            }
            results[count++] = card;
        }
        results.RemoveRange(count, results.Count - count);
    }

    bool Prefer(CardDefinition next, CardDefinition current, string query)
    {
        if (query != null)
        {
            int KeyRank(string key) => key.Equals(query, StringComparison.OrdinalIgnoreCase) ? 0 :
                key.StartsWith(query, StringComparison.OrdinalIgnoreCase) ? 1 : 2;
            int a = KeyRank(next.PrintingKey), b = KeyRank(current.PrintingKey);
            if (a != b) return a < b;
        }
        if (next.printingAmbiguous != current.printingAmbiguous) return !next.printingAmbiguous;
        // OM1 is an alternate treatment of SPM. Keep the paper original if both passed.
        if (next.setCode == "SPM" && current.setCode == "OM1") return true;
        if (next.setCode == "OM1" && current.setCode == "SPM") return false;
        if (Sort == 3) return (CardSearchMetadata.Get(next)?.released ?? 0) > (CardSearchMetadata.Get(current)?.released ?? 0);
        if (Sort == 2) return (CardSearchMetadata.Get(next)?.manaValue ?? float.MaxValue) < (CardSearchMetadata.Get(current)?.manaValue ?? float.MaxValue);
        return false;
    }

    static int Relevance(CardDefinition card, string query)
    {
        const StringComparison ignoreCase = StringComparison.OrdinalIgnoreCase;
        // Exact, prefix and substring matches each have a primary and secondary
        // rank. A prepared spell called Lightning Bolt isn't the card itself.
        int Rank(string text, int secondary = 0)
        {
            if (string.IsNullOrEmpty(text)) return 6;
            if (text.Equals(query, ignoreCase)) return secondary;
            if (text.StartsWith(query, ignoreCase)) return 2 + secondary;
            return text.IndexOf(query, ignoreCase) >= 0 ? 4 + secondary : 6;
        }
        int best = Math.Min(Rank(card.cardName), Rank(GamePreferences.CardName(card)));
        if (best != 0 && card.features != null)
            foreach (var face in card.features)
                if (face != null && face.cardName != card.cardName)
                    best = Math.Min(best, Math.Min(Rank(face.cardName, 1), Rank(GamePreferences.PublishedName(face.cardName), 1)));
        if (query.Contains("/")) best = Math.Min(best, Rank(card.PrintingKey));
        return best;
    }

    static int CollectionColor(CardDefinition card)
    {
        // Use the card's colors, not its Commander color identity.
        if (card.HasType(CardType.Land)) return 7;
        var colors = CardSearchMetadata.Get(card)?.colors ?? (int)card.GetColors();
        return colors switch { 1 => 0, 2 => 1, 4 => 2, 8 => 3, 16 => 4, 0 => 6, _ => 5 };
    }

    readonly struct SortRow
    {
        public readonly CardDefinition Card;
        public readonly int Rank, Color, Type, Released;
        public readonly float Mana;
        public readonly string Name, Original, Key;

        public SortRow(CardDefinition card, int sort, string query)
        {
            Card = card;
            Key = card.PrintingKey;
            Original = card.cardName;
            Name = sort is 0 or 1 ? GamePreferences.CardName(card) : null;
            Mana = sort is 0 or 2 ? MainMenuController.DeckSortManaValue(card) : 0;
            Released = sort == 3 ? CardSearchMetadata.Get(card)?.released ?? 0 : 0;
            Rank = sort == 0 && query.Length > 0 ? Relevance(card, query) : 0;
            Color = sort == 0 ? CollectionColor(card) : 0;
            Type = sort == 0 ? MainMenuController.DeckSortType(card) : 0;
        }
    }

    // Sorting may run off-thread. Only compare captured keys, never read live UI or localization.
    static List<CardDefinition> Sorted(SortRow[] rows, int sort)
    {
        var ordered = sort switch
        {
            1 => rows.OrderBy(r => r.Name, StringComparer.CurrentCulture),
            2 => rows.OrderBy(r => r.Mana),
            3 => rows.OrderByDescending(r => r.Released),
            _ => rows.OrderBy(r => r.Rank).ThenBy(r => r.Color).ThenBy(r => r.Type).ThenBy(r => r.Mana)
                     .ThenBy(r => r.Name, StringComparer.CurrentCultureIgnoreCase)
                     .ThenBy(r => r.Original, StringComparer.OrdinalIgnoreCase)
        };
        return ordered.ThenBy(r => r.Key, StringComparer.Ordinal).Select(r => r.Card).ToList();
    }

    public void Order(List<CardDefinition> results, string quickQuery = null)
    {
        var ordering = OrderResults(results, quickQuery, false);
        while (ordering.MoveNext()) { }
    }

    internal System.Collections.IEnumerator OrderResults(List<CardDefinition> results, string quickQuery, bool incremental)
    {
        string query = (quickQuery ?? Query ?? "").Trim();
        if (Unique) CollapsePrintings(results, query);
        if (results.Count < 2) yield break;
        if (query.Length == 0) query = Name?.Trim() ?? "";
        int sort = Sort;
        var rows = new SortRow[results.Count];
        var timer = System.Diagnostics.Stopwatch.StartNew();
        for (int i = 0; i < rows.Length; i++)
        {
            rows[i] = new SortRow(results[i], sort, query);
            if (incremental && (i & 255) == 255 && timer.ElapsedMilliseconds >= 10)
            {
                yield return null;
                timer.Restart();
            }
        }
        List<CardDefinition> sorted;
        if (incremental)
        {
            var task = System.Threading.Tasks.Task.Run(() => Sorted(rows, sort));
            while (!task.IsCompleted) yield return null;
            sorted = task.GetAwaiter().GetResult();
        }
        else sorted = Sorted(rows, sort);
        results.Clear();
        results.AddRange(sorted);
    }
}
