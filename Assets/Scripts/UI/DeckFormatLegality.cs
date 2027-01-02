using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text.RegularExpressions;
using System.Threading.Tasks;

// Reads complete dated format snapshots (card pool plus banned/restricted cards).
// Base lists are in Construction.zip; community/Commander snapshots live in StreamingAssets.
public sealed class DeckFormatLegality
{
    public static readonly string[] Keys = { "standard", "pioneer", "modern", "premodern", "legacy", "vintage", "pauper", "commander", "duelcommander", "brawl", "historic", "timeless", "none" };
    public static readonly string[] Names = { "标准", "先驱", "摩登", "前摩登", "薪传", "特选", "纯铁", "指挥官·官禁", "指挥官·法禁", "争锋", "史迹", "永恒", "N/A" };
    public const string Current = "current";
    public const string NoBanlist = "none";
    public static readonly string[] OnlineKeys = { "standard", "pioneer", "modern", "premodern", "legacy", "vintage", "pauper", "duelcommander", "brawl", "historic", "timeless", "none" };
    public static string FormatName(string key)
    {
        if (SealedPool.Supports(key)) return SealedPool.Title(key);
        int index = Array.IndexOf(Keys, key);
        return index == 0 ? "标准赛" : index >= 0 ? Names[index] : "N/A";
    }

    // One search evaluates thousands of printings against the same snapshot dates.
    public static DeckFormatLegality ForSearch(string format, IReadOnlyList<CardDefinition> catalog,string banlist=Current)
    {
        var legality = new DeckFormatLegality();
        if (format == "none") return legality;
        legality.PrepareForValidation(format, catalog, banlist);
        return legality;
    }

    // Authority-side preparation is cached; reads format rules, never hashes runtime resources.
    public void PrepareForValidation(string format, IReadOnlyList<CardDefinition> catalog)
        => PrepareForValidation(format,catalog,Current);

    void PrepareForValidation(string format, IReadOnlyList<CardDefinition> catalog,string banlist)
    {
        if (format == "none") return;
        string key = Key(format, banlist, refresh: true);
        if (!snapshots.TryGetValue(key, out var rule)) snapshots[key] = rule = Parse(ResolvePath(format, banlist));
        bool needsEditions = rule.Sets.Count > 0;
        if (format == "duelcommander")
        {
            string paperKey = Key("vintage", Current, refresh: true);
            if (!snapshots.TryGetValue(paperKey, out var paper)) snapshots[paperKey] = paper = Parse(ResolvePath("vintage", Current));
            needsEditions |= paper.HasSets;
        }
        if (needsEditions && (editions == null || !editions.Matches(catalog)))
        {
            var index = new EditionIndex(catalog);
            for (int i = 0; i < catalog.Count; i++) index.Add(i);
            editions = index;
        }
        if (rule.CommonOnly && commonDates == null) commonDates = ReadCommonDates("editions");
    }

    sealed class Snapshot
    {
        public bool HasSets, CommonOnly, RestrictedLegendary;
        public DateTime Effective = DateTime.MaxValue;
        public readonly HashSet<string> Sets = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public readonly HashSet<string> Banned = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public readonly HashSet<string> BannedCommanders = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public readonly HashSet<string> BannedCompanions = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public readonly HashSet<string> Restricted = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public readonly HashSet<string> Additional = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
    }

    readonly Dictionary<string, Snapshot> snapshots = new Dictionary<string, Snapshot>(StringComparer.OrdinalIgnoreCase);
    readonly Dictionary<string, string> currentKeys = new Dictionary<string, string>(StringComparer.Ordinal);
    Dictionary<string, DateTime> commonDates;
    EditionIndex editions;

    // One link per printing instead of a separate hash set for every card name.
    // Heads are one-based so a missing name and the end of a chain are both zero.
    sealed class EditionIndex
    {
        readonly Dictionary<string, int> heads = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        readonly IReadOnlyList<CardDefinition> catalog;
        readonly (string set, int previous)[] links;

        public EditionIndex(IReadOnlyList<CardDefinition> cards)
        {
            catalog = cards;
            links = new (string, int)[cards.Count];
        }

        public bool Matches(IReadOnlyList<CardDefinition> cards) =>
            ReferenceEquals(catalog, cards) && links.Length == cards.Count;

        public void Add(int i)
        {
            var card = catalog[i];
            if (card == null || string.IsNullOrWhiteSpace(card.cardName)) return;
            string set = string.IsNullOrWhiteSpace(card.printingSet) ? card.setCode : card.printingSet;
            if (string.IsNullOrWhiteSpace(set)) return;
            heads.TryGetValue(card.cardName, out int previous);
            links[i] = (set, previous);
            heads[card.cardName] = i + 1;
        }

        public bool Overlaps(string name, HashSet<string> allowed)
        {
            heads.TryGetValue(name, out int head);
            while (head != 0)
            {
                var link = links[head - 1];
                if (allowed.Contains(link.set)) return true;
                head = link.previous;
            }
            return false;
        }
    }

    public bool Loading { get; private set; }
    public string Error { get; private set; }
    public event Action Changed;

    const string Root = "formats";
    // CardDataFiles caches the streaming root on the main thread before imports run.
    static string LocalRoot => Path.Combine(Path.GetDirectoryName(CardDataFiles.Root), "DeckFormats");

    public static List<string> Dates(string format)
    {
        var dates = new HashSet<string>(StringComparer.Ordinal);
        void ReadDates(string folder)
        {
            foreach (string file in CardDataFiles.Files(folder))
            {
                string date = Path.GetFileNameWithoutExtension(file);
                if (DateTime.TryParseExact(date, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out _))
                    dates.Add(date);
            }
        }
        ReadDates(Path.Combine(LocalRoot, Folder(format)));
        if (!HasLocalSnapshots(format)) ReadDates(Path.Combine(Root, "Archived", Folder(format)));
        var result = new List<string>(dates);
        result.Sort((a, b) => string.CompareOrdinal(b, a));
        return result;
    }

    public static string Latest(string format)
    {
        var dates = Dates(format);
        return dates.Count > 0 ? dates[0] : Current;
    }

    public static string Label(string banlist) => banlist == Current ? "现行规则（无历史日期）" : banlist == NoBanlist ? "N/A（无禁限）" : banlist;

    public string Get(CardDefinition card, string format, string banlist, bool commander = false, bool companion = false)
    {
        if (card == null || string.IsNullOrWhiteSpace(card.cardName)) return "unknown";
        if (AllowsFullPool(format, banlist)) return "legal";
        if (ExcludesFromPool(card, format, banlist)) return "not_legal";
        if (!snapshots.TryGetValue(Key(format, banlist), out var rule)) return "unknown";
        string name = card.cardName;
        if (banlist != NoBanlist)
        {
            if (rule.Banned.Contains(name)) return "banned";
            if (companion && rule.BannedCompanions.Contains(name)) return "banned";
            if (commander && (rule.BannedCommanders.Contains(name) || rule.BannedCommanders.Contains(name.Split(new[] { " // " }, StringSplitOptions.None)[0]))) return "banned";
            if (rule.Restricted.Contains(name) || rule.RestrictedLegendary && card.HasSupertype(CardSupertype.Legendary))
                return "restricted";
        }
        if (format == "duelcommander")
        {
            string paper = Get(card, "vintage", Current);
            if (paper == "not_legal" || paper == "banned" || paper == "unknown") return "not_legal";
        }
        if (rule.Additional.Contains(name)) return "legal";
        if (rule.HasSets && (editions == null || !editions.Overlaps(name, rule.Sets)))
            return "not_legal";
        if (rule.CommonOnly)
        {
            if (commonDates == null) return "unknown";
            if (!card.HasSupertype(CardSupertype.Basic)
                && (!commonDates.TryGetValue(name, out var firstCommon) || firstCommon > rule.Effective))
                return "not_legal";
        }
        return "legal";
    }

    // Generated alongside CardSearch. The dedicated server ships DeckFormats only.
    static readonly Lazy<HashSet<string>> ArenaOnlyNames = new Lazy<HashSet<string>>(() =>
        new HashSet<string>(File.ReadLines(Path.Combine(LocalRoot, "ArenaOnly.txt")), StringComparer.OrdinalIgnoreCase));

    static bool AllowsFullPool(string format, string banlist) =>
        format == "none" || banlist == NoBanlist && DeckCommander.IsFormat(format);

    public static bool ExcludesFromPool(CardDefinition card, string format, string banlist)
    {
        if (card == null || card.customContent || AllowsFullPool(format, banlist)) return false;
        if (card.CasualOrigin != CasualCardOrigin.None) return true;
        if (format != "commander" && format != "duelcommander") return false;
        // Alchemy and rebalanced printings can differ from their paper namesakes.
        // Mixed Arena sets also contain ordinary paper reprints, e.g. ANB/117.
        return IsAlchemySet(card.setCode) || IsAlchemySet(card.printingSet)
            || card.cardName?.StartsWith("A-", StringComparison.Ordinal) == true
            || ArenaOnlyNames.Value.Contains(card.cardName);
    }

    static bool IsAlchemySet(string code)
    {
        return code != null && code.Length == 4 && char.ToUpperInvariant(code[0]) == 'Y'
            && char.IsLetter(code[1]) && char.IsLetter(code[2]) && char.IsLetter(code[3]);
    }

    public IEnumerator Refresh(string format, string banlist, IReadOnlyList<CardDefinition> catalog)
    {
        while (Loading) yield return null;
        Loading = true;
        Error = null;
        try
        {
            if (AllowsFullPool(format, banlist)) yield break;
            if (catalog == null) { Error = "卡牌目录尚未加载。"; yield break; }
            if (editions == null || !editions.Matches(catalog))
            {
                var index = new EditionIndex(catalog);
                for (int i = 0; i < catalog.Count; i++)
                {
                    index.Add(i);
                    if (i % 4000 != 3999) continue;
                    yield return null;
                    if (!index.Matches(catalog)) { Error = "卡牌目录已更新，请重新选择赛制。"; yield break; }
                }
                editions = index;
            }
            string key = Key(format, banlist, refresh: true);
            if (!snapshots.TryGetValue(key, out var rule))
            {
                string path = ResolvePath(format, banlist);
                if (!CardDataFiles.Exists(path)) { Error = "没有这个赛制日期的规则文件。"; yield break; }
                rule = Parse(path);
                snapshots[key] = rule;
            }
            if (format == "duelcommander")
            {
                string paperKey = Key("vintage", Current, refresh: true);
                if (!snapshots.ContainsKey(paperKey))
                {
                    string path = ResolvePath("vintage", Current);
                    if (!CardDataFiles.Exists(path)) { Error = "无法读取法禁的纸牌用牌范围。"; yield break; }
                    snapshots[paperKey] = Parse(path);
                }
            }
            if (rule.CommonOnly && commonDates == null)
            {
                var job = Task.Run(() => ReadCommonDates("editions"));
                while (!job.IsCompleted) yield return null;
                if (job.IsFaulted) { Error = "无法读取卡牌的稀有度资料。"; yield break; }
                commonDates = job.Result;
            }
        }
        finally
        {
            Loading = false;
            Changed?.Invoke();
        }
    }

    // Refresh the current date once per preparation, not for each printing in a deck.
    string Key(string format, string banlist, bool refresh = false)
    {
        if (banlist != NoBanlist && banlist != Current) return format + "/" + banlist;
        if (!refresh && currentKeys.TryGetValue(format, out string key)) return key;
        return currentKeys[format] = format + "/" + Latest(format);
    }

    static string Folder(string format)
    {
        if (string.IsNullOrEmpty(format)) return string.Empty;
        return char.ToUpperInvariant(format[0]) + format.Substring(1);
    }

    static bool HasLocalSnapshots(string format) => format == "commander" || format == "duelcommander"
        || format == "brawl" || format == "premodern";

    static string ResolvePath(string format, string banlist)
    {
        if (banlist == NoBanlist || banlist == Current) banlist = Latest(format);
        if (banlist != Current && banlist != NoBanlist)
        {
            string local = Path.Combine(LocalRoot, Folder(format), banlist + ".txt");
            return HasLocalSnapshots(format) || File.Exists(local)
                ? local
                : Path.Combine(Root, "Archived", Folder(format), banlist + ".txt");
        }
        if (format == "commander") return Path.Combine(Root, "Casual", "Commander.txt");
        if (format == "premodern") return Path.Combine(Root, "Casual", "Premodern.txt");
        if (format == "timeless")
        {
            var dates = Dates(format);
            return dates.Count == 0 ? string.Empty : Path.Combine(Root, "Archived", "Timeless", dates[0] + ".txt");
        }
        return Path.Combine(Root, "Sanctioned", Folder(format) + ".txt");
    }

    static Snapshot Parse(string path)
    {
        var rule = new Snapshot();
        if (DateTime.TryParseExact(Path.GetFileNameWithoutExtension(path), "yyyy-MM-dd",
            CultureInfo.InvariantCulture, DateTimeStyles.None, out var fileDate)) rule.Effective = fileDate;
        foreach (string original in CardDataFiles.ReadLines(path))
        {
            int separator = original.IndexOf(':');
            if (separator < 0) continue;
            string field = original.Substring(0, separator).Trim();
            string value = original.Substring(separator + 1).Trim();
            switch (field)
            {
                case "Effective":
                    if (DateTime.TryParseExact(value, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var date)) rule.Effective = date;
                    break;
                case "Sets": rule.HasSets = true; Add(rule.Sets, value, ','); break;
                case "Additional": Add(rule.Additional, value, ';'); break;
                case "Banned": Add(rule.Banned, value, ';'); break;
                case "BannedCompanion": Add(rule.BannedCompanions, value, ';'); break;
                case "BannedCommander":
                    Add(rule.BannedCommanders, value, ';');
                    foreach (var name in value.Split(';')) rule.BannedCommanders.Add(name.Trim().Split(new[] { " // " }, StringSplitOptions.None)[0]);
                    break;
                case "Restricted": Add(rule.Restricted, value, ';'); break;
                case "Rarities": rule.CommonOnly = value.Contains("C"); break;
                case "RestrictedLegendary": rule.RestrictedLegendary = value.Equals("true", StringComparison.OrdinalIgnoreCase); break;
            }
        }
        return rule;
    }

    static void Add(HashSet<string> target, string text, char separator)
    {
        foreach (string part in text.Split(separator))
        {
            string value = part.Trim();
            if (value.Length > 0) target.Add(value);
        }
    }

    static readonly Regex EditionCard = new Regex(@"^\S+\s+([CL])\s+(.+?)(?:\s+@.*)?$", RegexOptions.Compiled);
    static Dictionary<string, DateTime> ReadCommonDates(string folder)
    {
        var result = new Dictionary<string, DateTime>(StringComparer.OrdinalIgnoreCase);
        foreach (string path in CardDataFiles.Files(folder))
        {
            DateTime date = DateTime.MaxValue;
            bool cardSection = false;
            foreach (string line in CardDataFiles.ReadLines(path))
            {
                if (line.StartsWith("Date=", StringComparison.OrdinalIgnoreCase))
                {
                    if (DateTime.TryParseExact(line.Substring(5).Trim(), "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var parsed))
                        date = parsed;
                }
                else if (line.Trim() == "[cards]") cardSection = true;
                else if (line.StartsWith("[", StringComparison.Ordinal)) cardSection = false;
                else if (cardSection)
                {
                    Match match = EditionCard.Match(line);
                    if (!match.Success) continue;
                    string name = match.Groups[2].Value.Trim();
                    if (!result.TryGetValue(name, out var old) || date < old) result[name] = date;
                }
            }
        }
        return result;
    }
}
