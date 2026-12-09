using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

[Serializable]
internal sealed class DraftHand
{
    public string id, format, packSet;
    public string[] products;
    public bool doublePick;
    public int round, step, revision, required;
    public bool waiting, finished;
    public string[] pack, picked;
}

[Serializable]
internal sealed class DraftChoice
{
    public string id;
    public int revision;
    public int[] slots;
}

// Only the host owns the table. Slots refer to copies in this specific hand.
internal sealed class LimitedDraft
{
    internal const int Seats = 8, Rounds = 3;
    internal const string Omniscience = "omniscience-draft";
    internal const string CubeName = "The Modern Cube";
    // Pin the edition in the room recipe so previews, hosts and reconnects agree.
    internal static readonly (string file, string label, int size)[] CubePools = {
        (CubeName, "摩登 Cube", 540),
        ("Pioneer Cube", "先驱 Cube", 540),
        ("MTGO Legacy Cube 2021-08", "薪传 Cube", 600),
        ("MTGO Vintage Cube 2026-10", "特选 Cube", 540),
        ("The Pauper Cube 2026-02", "纯铁 Cube", 450),
        ("The Peasant Cube 2023 (June)", "银铁 Cube", 540),
        ("Arena Powered Cube v7.0 2026-10", "Arena Powered Cube", 540),
        ("Frontier Cube", "边疆 Cube", 360),
        ("Old School 93-94 (540 Cards, Cube Cobra)", "老派 93–94 Cube", 534)
    };
    internal static (string file, string label, int size) CubeInfo(string file) => Array.Find(CubePools, pool => pool.file == file);
    internal static bool IsDraft(string format) => format == "draft" || format == "cube" || format == Omniscience;
    internal static bool ValidProduct(string format, string[] products)
    {
        if (format == "cube") return products?.Length == 1 && CubeInfo(products[0]).file != null;
        return IsDraft(format) && products != null && (products.Length == 1 || format == "draft" && products.Length == Rounds)
            && products.All(code => AllowsSet(code) && SealedPool.Editions.Any(e => e.code == code));
    }
    internal static bool AllowsSet(string code) => !(code is "CMR" or "CLB" or "CMM" or "CNS" or "CN2" or "UST" or "UNF");
    private readonly string id = Guid.NewGuid().ToString("N");
    private readonly string format;
    private readonly string[] products;
    private readonly string[,] editions = new string[Rounds,Seats];
    private readonly bool doublePick, twoHumans;
    private readonly Random random;
    private readonly List<string>[,] packs = new List<string>[Rounds,Seats];
    private readonly List<string>[] pools = Enumerable.Range(0, Seats).Select(_ => new List<string>()).ToArray();
    private readonly int[][] choices = new int[Seats][];
    private readonly int[,] roundSizes = new int[Seats,Rounds];
    private readonly int[,] affinities = new int[Seats,5];
    private readonly Dictionary<string,CardDefinition> cards;
    private int round, step, revision;
    internal bool Finished => round == Rounds;
    internal bool Started => revision != 0 || choices[0] != null || choices[GuestSeat] != null;
    internal const int GuestSeat = 4;

    internal LimitedDraft(string format, string[] products, bool doublePick, bool twoHumans, Random random = null)
    {
        if (doublePick && format==Omniscience) throw new ArgumentException("全知全能轮抓不支持 Pick 2。");
        if (doublePick && format=="cube") throw new ArgumentException("Cube 轮抓每手取一张。");
        if (!ValidProduct(format, products)) throw new ArgumentException("不支持的轮抓牌池。");
        this.format = format;
        this.products = (string[])products.Clone();
        this.doublePick = doublePick;
        this.twoHumans = twoHumans;
        this.random = random ?? new Random(Guid.NewGuid().GetHashCode());
        var db = CardDatabaseRepository.LoadAll();
        if (format == "cube") {
            var cube = LoadCube(products[0],db);
            for (int i = cube.Count - 1; i > 0; i--) {
                int j = this.random.Next(i + 1);
                (cube[i], cube[j]) = (cube[j], cube[i]);
            }
            for (int r = 0; r < Rounds; r++)
                for (int s = 0; s < Seats; s++) packs[r,s] = cube.GetRange((r*Seats+s)*15,15);
        } else {
            for (int r = 0; r < Rounds; r++) {
                string set = products.Length == 1 ? products[0] : products[r];
                for (int s = 0; s < Seats; s++) {
                    editions[r,s] = set;
                    packs[r,s] = SealedPool.DrawPack(set,this.random);
                }
            }
        }
        var keys = new HashSet<string>();
        for (int r = 0; r < Rounds; r++) {
            for (int s = 0; s < Seats; s++) keys.UnionWith(packs[r,s]);
        }
        cards = keys.ToDictionary(k => k, k => DeckRepository.ResolveCard(SealedPool.Entry(k), db)
            ?? throw new InvalidDataException("本地缺少轮抓牌张 " + k));
    }

    internal static List<string> LoadCube(string file,IReadOnlyList<CardDefinition> db)
    {
        if (CubeInfo(file).file == null) throw new ArgumentException("不支持的 Cube 牌池。");
        var byName = db.Where(c => !c.customContent && !c.forgeAmbiguous && !string.IsNullOrEmpty(c.PrintingKey))
            .ToLookup(c => c.cardName,StringComparer.OrdinalIgnoreCase);
        var result = new List<string>();
        bool main = false;
        foreach (var raw in File.ReadLines(Path.Combine(ForgeCardCatalog.Root,"assets","res","cube",file+".dck"))) {
            var line = raw.Trim();
            if (line.StartsWith("[")) { main = line.Equals("[Main]",StringComparison.OrdinalIgnoreCase); continue; }
            if (!main || line.Length == 0 || line.StartsWith("#")) continue;
            int space = line.IndexOf(' ');
            var parts = line.Substring(space+1).Split('|');
            var prints = byName[parts[0]];
            var edition = prints.Where(c => parts.Length > 1 && c.setCode == parts[1]);
            string number = parts.Length > 2 && parts[2].StartsWith("[") ? parts[2].Trim('[',']') : null;
            var card = edition.FirstOrDefault(c => number != null && c.CollectorNumber == number)
                ?? edition.FirstOrDefault() ?? prints.FirstOrDefault();
            if (card == null) throw new InvalidDataException("Cube 缺少牌张 " + parts[0]);
            result.AddRange(Enumerable.Repeat(card.PrintingKey,int.Parse(line.Substring(0,space))));
        }
        if (result.Count < Rounds*Seats*15) throw new InvalidDataException("Cube 牌数不足。");
        return result;
    }

    private int PackOwner(int seat) => (seat + (round == 1 ? step : -step) % Seats + Seats) % Seats;
    private List<string> Hand(int seat) => packs[round,PackOwner(seat)];
    private int Required(int seat) => Math.Min(Hand(seat).Count,
        doublePick || format != Omniscience && step == 0 && editions[round,PackOwner(seat)] is ("2XM" or "2X2") ? 2 : 1);
    internal DraftHand View(int seat) => new DraftHand { id=id, format=format, products=products, doublePick=doublePick, packSet=Finished ? null : editions[round,PackOwner(seat)], round=round+1, step=step+1,
        revision=revision, finished=Finished, waiting=!Finished && choices[seat]!=null,
        required=Finished ? 0 : Required(seat), pack=Finished ? Array.Empty<string>() : Hand(seat).ToArray(),
        picked=pools[seat].ToArray() };

    internal bool Pick(int seat, DraftChoice choice, int botSeat = -1)
    {
        if (Finished || (seat != 0 && !(twoHumans && seat == GuestSeat)) || choices[seat] != null ||
            choice?.id != id || choice.revision != revision || choice.slots?.Length != Required(seat) ||
            choice.slots.Any(i => i < 0 || i >= Hand(seat).Count) || choice.slots.Distinct().Count() != choice.slots.Length) return false;
        choices[seat] = (int[])choice.slots.Clone();
        while (!Finished) {
            if (Hand(0).Count == 0) choices[0] = Array.Empty<int>();
            if (twoHumans && Hand(GuestSeat).Count == 0) choices[GuestSeat] = Array.Empty<int>();
            if (botSeat != 0 && choices[0] == null ||
                twoHumans && botSeat != GuestSeat && choices[GuestSeat] == null) break;
            Advance();
        }
        return true;
    }

    private void Advance()
    {
        for (int s = 0; s < Seats; s++) {
            var hand = Hand(s);
            var slots = choices[s] ?? Enumerable.Range(0,hand.Count)
                .OrderByDescending(i => BotScore(s,cards[hand[i]])).Take(Required(s)).ToArray();
            roundSizes[s,round] += slots.Length;
            foreach (int i in slots.OrderByDescending(i => i)) {
                string key = hand[i];
                pools[s].Add(key);
                int colors = (int)cards[key].GetColors();
                for (int c=0;c<5;c++) if ((colors & (1<<c)) != 0) affinities[s,c]++;
                hand.RemoveAt(i);
            }
        }
        Array.Clear(choices,0,Seats);
        if (Enumerable.Range(0,Seats).All(s => packs[round,s].Count == 0)) { round++; step=0; } else step++;
        revision++;
    }

    private double BotScore(int seat, CardDefinition card)
    {
        if (card.HasSupertype(CardSupertype.Basic)) return -10;
        if (format == Omniscience) return card.HasType(CardType.Land) ? -5 : card.GetManaCost().Total + random.NextDouble()*3;
        int colors = (int)card.GetColors();
        var demand = Enumerable.Range(0,5).Where(c => (colors & (1<<c)) != 0).ToArray();
        double affinity = demand.Length == 0 ? 1 : demand.Average(c => Math.Min(8,affinities[seat,c])) - demand.Length;
        return affinity + (card.HasType(CardType.Creature) ? 2 : 0)
            - 0.35 * Math.Abs(card.GetManaCost().Total-3) + random.NextDouble()*3;
    }

    internal SealedPool Pool(int seat)
    {
        if (!Finished) throw new InvalidOperationException("轮抓尚未结束。");
        return new SealedPool {format=format,boosterSets=(string[])products.Clone(),draftDoublePick=doublePick,opened=pools[seat].ToArray(),
            draftRoundSizes=Enumerable.Range(0,Rounds).Select(r => roundSizes[seat,r]).ToArray()};
    }
}
