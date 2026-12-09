using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

// Ordered printing keys retain the six individual packs. Only the owning client
// receives this payload; the host keeps the original for every deck submission.
[Serializable]
public sealed class SealedPool
{
    public string format;
    public string[] opened;
    public int[] draftRoundSizes;
    public bool draftDoublePick;
    public string[] boosterSets;
    public const string FormatId = "sealed";
    public const int Packs = 6, PackSize = 15, Minimum = 40;
    public static readonly string[] Formats = { "sealed-m12", "sealed-m13", "sealed-m14" };
    // These products use the same fifteen-slot template in the shipped edition data.
    private static readonly (string code, string name, string file)[] OriginalEditions = {
        ("M12", "核心系列 2012", "Magic 2012"), ("M13", "核心系列 2013", "Magic 2013"),
        ("M14", "核心系列 2014", "Magic 2014"), ("M10", "核心系列 2010", "Magic 2010"),
        ("M11", "核心系列 2011", "Magic 2011"), ("AVR", "艾维欣重临", "Avacyn Restored"),
        ("MBS", "围攻秘罗地", "Mirrodin Besieged"), ("NPH", "新非瑞克西亚", "New Phyrexia"),
        ("ROE", "奥札奇再起", "Rise of the Eldrazi"), ("RTR", "再访拉尼卡", "Return to Ravnica"),
        ("SOM", "秘罗地创痕", "Scars of Mirrodin"), ("THS", "塞洛斯", "Theros"), ("ZEN", "赞迪卡", "Zendikar")
    };
    private static (string code, string name, string file)[] editions;
    internal static (string code, string name, string file)[] Editions => editions ??= OriginalEditions
        .Concat(SealedBoosterCatalog.All.Select(p => (p.code, p.name, p.english))).ToArray();
    private static readonly string[] LandNames = { "Plains", "Island", "Swamp", "Mountain", "Forest" };
    private static readonly Dictionary<string, Product> Products = new();

    public static bool Supports(string id) => LimitedDraft.IsDraft(id) || id == FormatId || Array.IndexOf(Formats, id) >= 0;
    internal static bool UsesNewProducts(string[] sets) => sets != null && sets.Any(s => !OriginalEditions.Any(e => e.code == s));
    public static string Title(string id, string[] sets = null, bool doublePick = false)
    {
        if (id == LimitedDraft.Omniscience) return "全知全能轮抓";
        var selected = sets?.Where(s => !string.IsNullOrEmpty(s)).Distinct().Take(2).ToArray();
        if (LimitedDraft.IsDraft(id)) {
            string mode = doublePick ? "Pick 2 轮抓" : "轮抓";
            if (id == "cube") return "Cube " + mode;
            return selected?.Length > 1 ? (doublePick ? "混沌 Pick 2 轮抓" : "混沌轮抓") : mode;
        }
        string title = DeckCompanion.Text("现开", "Sealed", "シールド");
        if (selected?.Length > 1) return DeckCompanion.Text("混沌现开", "Chaos Sealed", "カオス・シールド");
        string code = selected?.FirstOrDefault();
        if (code == null && Array.IndexOf(Formats, id) >= 0) code = id.Substring(7).ToUpperInvariant();
        var edition = Array.Find(Editions, e => e.code == code);
        return edition.code == null ? title : title + " · " + DeckCompanion.Text(edition.name, edition.file, edition.code);
    }
    internal static string RoomName(string format, string[] sets, bool doublePick)
    {
        string mode = LimitedDraft.IsDraft(format) ? Title(format, sets, doublePick)
            : sets?.Distinct().Count() > 1 ? "混沌现开" : "现开";
        return mode + "房间";
    }

    public static bool ValidRecipe(string[] sets) => sets?.Length == Packs && sets.All(s => Editions.Any(e => e.code == s));
    public static string[] Recipe(string id, string[] sets)
    {
        if (LimitedDraft.ValidProduct(id,sets)) return (string[])sets.Clone();
        if (id == FormatId && ValidRecipe(sets)) return (string[])sets.Clone();
        if (Array.IndexOf(Formats, id) >= 0) return Enumerable.Repeat(id.Substring(7).ToUpperInvariant(), Packs).ToArray();
        throw new ArgumentException("请选择六个受支持的补充包。");
    }
    public static string PackSummary(string[] sets, string format = null)
    {
        if (format == "cube") {
            var pool = LimitedDraft.CubeInfo(sets?.FirstOrDefault());
            return pool.file == null ? "Cube" : $"{pool.label} · {pool.size} 张";
        }
        if (sets == null || sets.Length == 0) return "";
        if (LimitedDraft.IsDraft(format))
            return sets.Length == 1 ? SealedEditionPicker.Caption(sets[0]) + " ×3"
                : string.Join(" → ", sets.Select(SealedEditionPicker.Caption));
        return string.Join("　/　", sets.GroupBy(s => s).Select(g => SealedEditionPicker.Caption(g.Key) + " ×" + g.Count()));
    }
    public string SetAt(int pack) => boosterSets == null || boosterSets.Length == 0
        ? format.Substring(7).ToUpperInvariant() : boosterSets[boosterSets.Length == 1 ? 0 : pack];

    internal bool HasValidPackList()
    {
        if (!Supports(format) || opened == null) return false;
        if (LimitedDraft.IsDraft(format)) return LimitedDraft.ValidProduct(format,boosterSets) && draftRoundSizes?.Length == LimitedDraft.Rounds && draftRoundSizes.All(n => n > 0 && n <= 30) && opened.Length == draftRoundSizes.Sum() && opened.All(k => !string.IsNullOrEmpty(k) && k.IndexOf('/') > 0);
        if (format == FormatId || boosterSets?.Length > 0) {
            if (!ValidRecipe(boosterSets)) return false;
            if (format != FormatId && boosterSets.Any(set => set != format.Substring(7).ToUpperInvariant())) return false;
        }
        int offset = 0;
        for (int pack = 0; pack < Packs; pack++) {
            string code = SetAt(pack);
            bool extended = SealedBoosterCatalog.TryGet(code, out var product);
            int size = extended ? product.size : PackSize;
            if (size > opened.Length - offset) return false;
            for (int i = 0; i < size; i++) {
                string key = opened[offset++];
                if (string.IsNullOrEmpty(key) || (extended ? !product.HasPrinting(key, out _)
                    : !key.StartsWith(code + "/", StringComparison.Ordinal) || key.Length <= code.Length + 1)) return false;
            }
        }
        return offset == opened.Length;
    }

    private int SizeAt(int pack) => LimitedDraft.IsDraft(format) ? draftRoundSizes[pack] : SealedBoosterCatalog.TryGet(SetAt(pack), out var p) ? p.size : PackSize;
    internal IEnumerable<string> PackAt(int pack) => opened.Skip(Enumerable.Range(0, pack).Sum(SizeAt)).Take(SizeAt(pack));

    private sealed class Product
    {
        public readonly Dictionary<char, List<string>> sheets = new();
        public readonly Dictionary<string, string> basic = new();
        public readonly Dictionary<string, char> rarity = new();
    }

    private static Product GetProduct(string set)
    {
        if (Products.TryGetValue(set, out var result)) return result;
        var edition = Array.Find(OriginalEditions, e => e.code == set);
        if (edition.file == null) throw new ArgumentException("不支持的现开系列。");
        result = new Product();
        var path = Path.Combine(ForgeCardCatalog.Root, "assets", "res", "editions", edition.file + ".txt");
        bool inCards = false, template = false;
        foreach (var raw in File.ReadLines(path))
        {
            var line = raw.Trim();
            if (line.StartsWith("Booster=")) template = line == "Booster=10 Common, 3 Uncommon, 1 RareMythic, 1 BasicLand";
            if (line.StartsWith("[")) { inCards = line == "[cards]"; continue; }
            if (!inCards || line.Length == 0 || line.StartsWith("#")) continue;
            var fields = line.Split(new[] { ' ' }, 3);
            if (fields.Length != 3 || fields[1].Length != 1) throw new InvalidDataException("现开系列牌表有误。");
            char rarity = fields[1][0];
            string key = set + "/" + fields[0];
            if (!result.sheets.TryGetValue(rarity, out var sheet)) result.sheets[rarity] = sheet = new List<string>();
            sheet.Add(key);
            result.rarity[key] = rarity == 'L' ? 'C' : rarity;
            if (rarity == 'L') result.basic.Add(key, fields[2].Split('@')[0].Trim());
        }
        if (!template || !LandNames.All(n => result.basic.ContainsValue(n)) ||
            "CURML".Any(r => !result.sheets.ContainsKey(r)) || result.sheets['C'].Count < 10 || result.sheets['U'].Count < 3)
            throw new InvalidDataException("缺少现开补充包所需的牌表。");
        Products[set] = result;
        return result;
    }

    public static SealedPool Open(string id) => Open(id, null);
    public static SealedPool Open(string id, string[] sets)
    {
        if (LimitedDraft.IsDraft(id)) throw new ArgumentException("轮抓牌池必须来自同桌选牌。");
        var recipe = Recipe(id, sets);
        var random = new Random(BitConverter.ToInt32(Guid.NewGuid().ToByteArray(), 0));
        return new SealedPool { format = id, boosterSets = recipe, opened = recipe.SelectMany(set => DrawPack(set,random)).ToArray() };
    }

    internal static List<string> DrawPack(string set, Random random)
    {
        var keys = new List<string>();
        void Draw(Product product, char rarity, int count)
        {
            var sheet = new List<string>(product.sheets[rarity]);
            for (int i = 0; i < count; i++)
            {
                int slot = random.Next(sheet.Count);
                keys.Add(sheet[slot]);
                sheet.RemoveAt(slot);
            }
        }
        if (SealedBoosterCatalog.TryGet(set, out var booster)) {
            booster.Draw(random, keys);
            return keys;
        }
        var product = GetProduct(set);
        Draw(product, 'C', 10);
        Draw(product, 'U', 3);
        Draw(product, random.Next(8) == 0 ? 'M' : 'R', 1);
        Draw(product, 'L', 1);
        return keys;
    }

    [NonSerialized] private string[] suppliedLands;
    public string[] BasicLands()
    {
        if (suppliedLands != null) return suppliedLands;
        string set = format == "cube" ? "M12" : SetAt(0);
        SealedBoosterCatalog.TryGet(set, out var booster);
        return suppliedLands = LandNames.Select((name, i) => booster != null && !string.IsNullOrEmpty(booster.lands[i])
            ? booster.lands[i] : GetProduct(booster == null ? set : "M12").basic.First(p => p.Value == name).Key).ToArray();
    }
    public bool IsBasic(string key)
    {
        int slash = key?.IndexOf('/') ?? -1;
        if (slash <= 0) return false;
        string set = key.Substring(0, slash);
        if (Array.IndexOf(BasicLands(), key) >= 0) return true;
        if (format == "cube") return false;
        for (int i = 0; i < (LimitedDraft.IsDraft(format) ? boosterSets.Length : Packs); i++) {
            var code = SetAt(i);
            if (SealedBoosterCatalog.TryGet(code, out var p)) {
                if (Array.IndexOf(p.basics, key) >= 0) return true;
            } else if (code == set && GetProduct(set).basic.ContainsKey(key)) return true;
        }
        return false;
    }
    internal char RarityOf(string key)
    {
        if (format == "cube") return CubeRarity(key);
        for (int i = 0; i < (LimitedDraft.IsDraft(format) ? boosterSets.Length : Packs); i++)
            if (SealedBoosterCatalog.TryGet(SetAt(i), out var p) && p.HasPrinting(key, out int index)) return p.ranks[index];
        return GetProduct(key.Substring(0, key.IndexOf('/'))).rarity[key];
    }

    private static char CubeRarity(string key)
    {
        var parts = key.Split('/');
        if (SealedBoosterCatalog.TryGet(parts[0],out var product) && product.HasPrinting(key,out int i)) return product.ranks[i];
        if (OriginalEditions.Any(e => e.code == parts[0]) && GetProduct(parts[0]).rarity.TryGetValue(key,out char rarity)) return rarity;
        var card = DeckRepository.ResolveCard(Entry(key), CardDatabaseRepository.LoadAll());
        var rarityName = CardSearchMetadata.Get(card)?.rarity;
        return string.IsNullOrEmpty(rarityName) ? '?' : char.ToUpperInvariant(rarityName[0]);
    }

    internal IEnumerable<string> FeaturedPrintings(int pack)
    {
        var contents = PackAt(pack).ToArray();
        var highlights = contents.Where(key => RarityOf(key) is 'R' or 'M' ||
            key.StartsWith("SPG/", StringComparison.Ordinal)).ToArray();
        return highlights.Length > 0 ? highlights : contents.OrderByDescending(key => "CUSRM".IndexOf(RarityOf(key))).Take(1);
    }
    public static DeckEntry Entry(string key, int count = 1)
    {
        int slash = key.IndexOf('/');
        return new DeckEntry { setCode = key.Substring(0, slash), collectorNumber = key.Substring(slash + 1), count = count };
    }
    public static void Change(List<DeckEntry> entries, string key, int amount)
    {
        var entry = entries.Find(e => e.PrintingKey == key);
        if (entry == null) { if (amount > 0) entries.Add(Entry(key, amount)); return; }
        entry.count += amount;
        if (entry.count <= 0) entries.Remove(entry);
    }

    public DeckDefinition Build(IEnumerable<string> main)
    {
        var deck = new DeckDefinition { format = format, name = Title(format, boosterSets, draftDoublePick) };
        foreach (string key in opened) Change(deck.sideboard, key, 1);
        foreach (string key in main) { Change(deck.cards, key, 1); Change(deck.sideboard, key, -1); }
        return deck;
    }

    public bool Accepts(DeckDefinition deck, out string error)
    {
        error = "请用本次开出的牌组牌，未用的牌放入备牌。";
        if (deck?.cards == null || deck.sideboard == null || DeckCompanion.Has(deck) ||
            (deck.commanders?.Count ?? 0) + (deck.attractions?.Count ?? 0) + (deck.contraptions?.Count ?? 0) != 0) return false;
        var available = opened.Where(k => !IsBasic(k)).GroupBy(k => k).ToDictionary(g => g.Key, g => g.Count());
        foreach (var entry in deck.cards.Concat(deck.sideboard))
        {
            if (entry == null || entry.count <= 0) return false;
            string key = entry.PrintingKey;
            if (IsBasic(key)) continue;
            if (!available.TryGetValue(key, out int count) || count < entry.count) return false;
            available[key] = count - entry.count;
        }
        if (available.Values.Any(n => n != 0)) return false;
        if (deck.cards.Sum(e => (long)e.count) < Minimum) { error = "限制赛主牌至少需要 40 张。"; return false; }
        error = null;
        return true;
    }

    public DeckDefinition Suggest()
    {
        var db = CardDatabaseRepository.LoadAll();
        var spells = opened.Select(k => DeckRepository.ResolveCard(Entry(k), db)).ToArray();
        if (spells.Any(c => c == null)) throw new InvalidDataException("现开牌池与本地卡库不一致。");
        if (format == LimitedDraft.Omniscience) {
            var picks = spells.OrderBy(c => c.HasType(CardType.Land))
                .ThenByDescending(c => c.GetManaCost().Total).Take(Minimum).Select(c => c.PrintingKey).ToList();
            var basicKeys = BasicLands();
            for (int i = 0; picks.Count < Minimum; i++) picks.Add(basicKeys[i % 5]);
            return Build(picks);
        }
        spells = spells.Where(c => !c.HasType(CardType.Land)).ToArray();
        var colors = Enumerable.Range(0, 5).Select(i => (ManaColorFlags)(1 << i)).ToArray();
        var pairs = from a in colors from b in colors where (int)b > (int)a select a | b;
        var pair = pairs.OrderByDescending(p => spells.Count(c => (c.GetColors() & ~p) == 0)).First();
        var playable = spells.Where(c => (c.GetColors() & ~pair) == 0)
            .OrderBy(c => Math.Abs(c.GetManaCost().Total - 3)).ToList();
        var creatures = playable.Where(c => c.HasType(CardType.Creature)).Take(15).ToList();
        foreach (var c in creatures) playable.Remove(c);
        var chosen = creatures.Concat(playable).Take(23).ToArray();
        var basics = BasicLands();
        var indices = Enumerable.Range(0, 5).Where(i => (pair & colors[i]) != 0).ToArray();
        int first = chosen.Count(c => (c.GetColors() & colors[indices[0]]) != 0);
        int second = chosen.Count(c => (c.GetColors() & colors[indices[1]]) != 0);
        int lands = Minimum - chosen.Length;
        int left = (int)Math.Round((double)lands * Math.Max(first, 1) / (Math.Max(first, 1) + Math.Max(second, 1)));
        return Build(chosen.Select(c => c.PrintingKey).Concat(Enumerable.Repeat(basics[indices[0]], left))
            .Concat(Enumerable.Repeat(basics[indices[1]], lands - left)));
    }
}

