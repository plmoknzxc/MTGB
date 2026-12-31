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
    public int pickSeconds, remainingMs;
    public DraftChoice preferred;
    [NonSerialized] public double receivedAt;
    public bool waiting, finished, timed;
    public string[] pack, picked;
    // Private receipt for a submitted face-down selection, even if the next
    // server update is already an ability question or the next pack.
    public int blindRevision;
    public int[] blindSlots;
    public string[] blindCards;
    public int viewerSeat, activeSeat, packNumber, draftSeats;
    public DraftRecord[] records;
    public int extraPicks, informants, agents, decidingSeat, randomRemaining;
    public bool canRemoveFaceUp, canRemoveFaceDown;
    public TradeStage tradeStage;
    public int tradeOwner, tradePartner;
    public string tradeKey;
    public DraftRecord[] tradeOffers;
    public string question;
    public string[] options, optionKeys, notices;
}

internal enum TradeStage { None, Reveal, Offer, Select, Result }
internal enum DraftRemoval { Keep, FaceUp, FaceDown }

[Serializable]
internal sealed class DraftRecord
{
    public int seat, pack;
    public string key;
}

[Serializable]
internal sealed class DraftChoice
{
    public string id;
    public int revision;
    public int[] slots;
    // Same order as slots. An absent plan leaves choices to the legacy/automatic flow.
    public DraftRemoval[] removals;
    public int answer, watchSeat;
    public bool acquire;
}

// Only the host owns the table. Slots refer to copies in this specific hand.
internal sealed partial class LimitedDraft
{
    internal const int Rounds = 3;
    internal const int MinSeats = 2, StandardSeats = 8;
    internal int Seats { get; private set; }
    internal int GuestSeat => Seats / 2;
    internal const string Omniscience = "omniscience-draft";
    internal const string Commander = "commander-draft";
    internal const string Rochester = "rochester", RochesterCube = "rochester-cube";
    internal const string RochesterTitle = "罗彻斯特轮抽";
    internal static bool IsRochester(string id) => id is Rochester or RochesterCube;
    internal static bool IsCube(string id) => id is "cube" or RochesterCube;
    // Legacy regular draft rooms sent the Rochester default (2) for an eight-seat draft.
    internal static bool Conspiracy(string format,string[] sets) =>
        format=="draft" && sets?.Any(SealedPool.IsConspiracy)==true;
    internal static int TableSeats(string format, bool doublePick, int requested, string[] sets=null) =>
        Conspiracy(format,sets) && ValidSeats(requested) ? requested :
        IsRochester(format) || format == Commander ? requested : doublePick ? 4 :
        requested is >= 4 and <= StandardSeats ? requested : StandardSeats;
    internal static bool ValidSeats(int count) => count >= MinSeats && count <= StandardSeats;
    internal const string CubeName = "The Modern Cube";
    internal const string PeasantCube = "The Peasant Cube 2023 (June)";
    // Pin the edition in the room recipe so previews, hosts and reconnects agree.
    internal static readonly (string file, string label, int size)[] CubePools = {
        (CubeName, "摩登 Cube", 540),
        ("Pioneer Cube", "先驱 Cube", 540),
        ("MTGO Legacy Cube 2021-08", "薪传 Cube", 600),
        ("MTGO Vintage Cube 2026-10", "特选 Cube", 540),
        ("The Pauper Cube 2026-02", "纯铁 Cube", 450),
        (PeasantCube, "银铁 Cube", 540),
        ("Arena Powered Cube v7.0 2026-10", "Arena Powered Cube", 540),
        ("Frontier Cube", "边疆 Cube", 360),
        ("Old School 93-94 (540 Cards, Cube Cobra)", "老派 93–94 Cube", 534)
    };
    internal static (string file, string label, int size) CubeInfo(string file) => Array.Find(CubePools, pool => pool.file == file);
    internal static bool IsDraft(string format) => format == "draft" || format == "cube" || format == Omniscience || format == Commander || IsRochester(format);
    internal static bool ValidProduct(string format, string[] products)
    {
        if (format == Commander) return products?.Length == 1 && CommanderDraft.Sets.Contains(products[0]);
        if (IsCube(format)) return products?.Length == 1 && CubeInfo(products[0]).file != null;
        return IsDraft(format) && products != null && (products.Length == 1 || format != Omniscience && products.Length == Rounds)
            && products.All(code => AllowsSet(code) && (format == "draft" || !SealedPool.IsConspiracy(code)) && SealedPool.DraftEditions.Any(e => e.code == code));
    }
    internal static bool AllowsSet(string code) => !(code is "CMR" or "CLB" or "CMM" or "UST" or "UNF");
    private string id = Guid.NewGuid().ToString("N");
    private readonly string format;
    private readonly string[] products;
    private readonly string[,] editions;
    private readonly bool doublePick, twoHumans;
    private readonly Random random;
    private readonly List<string>[,] packs;
    private readonly List<string>[] pools;
    private readonly int[][] choices;
    private readonly int[,] roundSizes;
    private readonly int[,] affinities;
    private readonly Dictionary<string,CardDefinition> cards;
    private int round, step, revision;
    private int packIndex;
    private readonly List<DraftRecord> records;
    internal bool Finished => round == Rounds;
    internal int Revision => revision;
    private HashSet<int> humanSeats;
    internal bool Started => humanSeats != null || revision != 0 || choices.Any(c=>c!=null);
    private bool Human(int seat) => humanSeats?.Contains(seat) ?? (seat == 0 || twoHumans && seat == GuestSeat);

    // The server owns the roster. Temporarily absent players keep their pools and any committed pick.
    internal void SetParticipants(IEnumerable<int> seats)
    {
        var next = new HashSet<int>(seats);
        if (next.Count == 0 || next.Any(s=>s < 0 || s >= Seats)) throw new ArgumentException(nameof(seats));
        humanSeats = next;
        if (records != null) AdvanceOpenBots(-1);
        else AdvanceReady(-1);
    }

    internal LimitedDraft(string format, string[] products, bool doublePick, bool twoHumans, Random random = null, int draftSeats = -1)
    {
        if (format == Commander) {
            if (!CommanderDraft.ValidSeats(draftSeats)) throw new ArgumentOutOfRangeException(nameof(draftSeats));
            doublePick = true;
        }
        if (doublePick && products?.Any(SealedPool.IsConspiracy) == true) throw new ArgumentException("诡局系列只支持普通轮抓。");
        if (doublePick && format==Omniscience) throw new ArgumentException("全知全能轮抓不支持 Pick 2。");
        if (IsRochester(format)) {
            if (draftSeats==-1) draftSeats=MinSeats;
            if (doublePick) throw new ArgumentException("罗彻斯特轮抽不能叠加 Pick 2。");
            if (!ValidSeats(draftSeats)) throw new ArgumentOutOfRangeException(nameof(draftSeats));
            records = new List<DraftRecord>();
        }
        if (doublePick && format=="cube") throw new ArgumentException("Cube 轮抓每手取一张。");
        if (!ValidProduct(format, products)) throw new ArgumentException("不支持的轮抓牌池。");
        this.format = format;
        this.products = (string[])products.Clone();
        this.doublePick = doublePick;
        Seats = TableSeats(format, doublePick, draftSeats, products);
        // Reserve the same packs when a room changes seats, so resizing cannot reroll the opener.
        int capacity = (!doublePick || format == Commander) && twoHumans ? StandardSeats : Seats;
        editions = new string[Rounds, capacity];
        packs = new List<string>[Rounds, capacity];
        pools = Enumerable.Range(0, capacity).Select(_ => new List<string>()).ToArray();
        choices = new int[capacity][];
        roundSizes = new int[capacity, Rounds];
        affinities = new int[capacity, 5];
        this.twoHumans = twoHumans;
        this.random = random ?? new Random(Guid.NewGuid().GetHashCode());
        var db = CardDatabaseRepository.LoadAll();
        if (IsCube(format)) {
            var cube = LoadCube(products[0],db);
            for (int i = cube.Count - 1; i > 0; i--) {
                int j = this.random.Next(i + 1);
                (cube[i], cube[j]) = (cube[j], cube[i]);
            }
            for (int r = 0; r < Rounds; r++)
                for (int s = 0; s < capacity; s++) packs[r,s] = cube.GetRange((r*capacity+s)*15,15);
        } else {
            for (int r = 0; r < Rounds; r++) {
                string set = products.Length == 1 ? products[0] : products[r];
                for (int s = 0; s < capacity; s++) {
                    editions[r,s] = set;
                    packs[r,s] = format == Commander ? CommanderDraft.DrawPack(set, this.random) : SealedPool.DrawPack(set,this.random);
                }
            }
        }
        var keys = new HashSet<string>();
        for (int r = 0; r < Rounds; r++) {
            for (int s = 0; s < capacity; s++) keys.UnionWith(packs[r,s]);
        }
        cards = keys.ToDictionary(k => k, k => DeckRepository.ResolveCard(SealedPool.Entry(k), db)
            ?? throw new InvalidDataException("本地缺少轮抓牌张 " + k));
        if (NeedsDraftAbilities(format,products) || cards.Values.Any(c => HasDraftAbility(c.cardName))) BeginDraftAbilities();
    }

    internal static List<string> LoadCube(string file,IReadOnlyList<CardDefinition> db)
    {
        if (CubeInfo(file).file == null) throw new ArgumentException("不支持的 Cube 牌池。");
        var byName = db.Where(c => !c.customContent && !c.printingAmbiguous && !string.IsNullOrEmpty(c.PrintingKey))
            .ToLookup(c => c.cardName,StringComparer.OrdinalIgnoreCase);
        var result = new List<string>();
        bool main = false;
        foreach (var raw in CardDataFiles.ReadLines(Path.Combine("cube",file+".dck"))) {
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
        if (result.Count < Rounds*StandardSeats*15) throw new InvalidDataException("Cube 牌数不足。");
        return result;
    }

    internal bool TryResize(int count)
    {
        if (!twoHumans || Started || count == Seats) return false;
        if (doublePick && format != Commander || !ValidSeats(count) || records == null && count < 4 && !Conspiracy(format,products)) return false;
        Seats=count;
        id=Guid.NewGuid().ToString("N");
        return true;
    }

    // One face-up pack. At each end of the snake the same seat takes two cards.
    private bool ReverseRound => round == 1 && Seats > 2;
    private int Opener => ReverseRound ? Seats - 1 - packIndex : packIndex;
    internal static int SnakeOffset(int pick, int count)
    {
        int position = pick % (2 * count);
        return Math.Min(position, 2 * count - 1 - position);
    }
    private int ActiveSeat => (Opener + (ReverseRound ? -1 : 1) * SnakeOffset(step, Seats) + Seats) % Seats;
    private int PackOwner(int seat) => records != null ? Opener : (seat + (round == 1 ? step : -step) % Seats + Seats) % Seats;
    private bool QueuedDraft => effects!=null && records==null;
    private List<string> Hand(int seat) => QueuedDraft ? CurrentBooster(seat).keys : packs[round,PackOwner(seat)];
    private string HandSet(int seat) => QueuedDraft ? CurrentBooster(seat).set : editions[round,PackOwner(seat)];
    private int Required(int seat) => records != null ? Math.Min(Hand(seat).Count, step % Seats == Seats - 1 ? 2 : 1) : Math.Min(Hand(seat).Count,
        doublePick || format != Omniscience && (QueuedDraft ? CurrentBooster(seat).passer==0 : step==0) && HandSet(seat) is ("2XM" or "2X2") ? 2 : 1);
    internal DraftHand View(int seat) => WithDraftAbilities(seat,new DraftHand { id=id, format=format, products=products, doublePick=doublePick, packSet=Finished ? null : HandSet(seat), round=round+1, step=step+1,
        revision=revision, finished=Finished, waiting=!Finished && (records != null ? seat != ActiveSeat : choices[seat]!=null || Hand(seat).Count==0),
        viewerSeat=seat+1, activeSeat=records==null || Finished ? 0 : ActiveSeat+1, draftSeats=Seats,
        packNumber=Finished ? Rounds*Seats : round*Seats+packIndex+1, records=records?.ToArray(),
        required=Finished ? 0 : Required(seat), pack=Finished ? Array.Empty<string>() : Hand(seat).ToArray(),
        picked=pools[seat].ToArray() });

    internal bool CanChoose(int seat, int botSeat = -1)
    {
        if (Finished || seat < 0 || seat >= Seats || seat == botSeat || !Human(seat)) return false;
        if (decision != null) return decision.Pending(seat)!=null;
        return (records == null || seat == ActiveSeat) && choices[seat] == null &&
            !MustPass(seat) && Hand(seat).Count != 0;
    }

    internal bool CanPreview(int seat, DraftChoice preferred, int botSeat = -1) =>
        preferred?.id == id && preferred.revision == revision && CanChoose(seat,botSeat) &&
        (decision != null ? ValidAnswer(seat,preferred,true) : ValidSelection(seat,preferred,true));

    // A timeout is a single ordinary submission, not a change of seat ownership.
    internal bool AutoPick(int seat, DraftChoice preferred = null, int botSeat = -1)
    {
        if (!CanChoose(seat,botSeat)) return false;
        if (!CanPreview(seat,preferred,botSeat)) preferred=null;
        var choice = new DraftChoice { id=id, revision=revision };
        if (decision != null) {
            // Only an explicit, still legal mark may commit a human trade.
            // Option one skips an unmarked trade or acknowledges its outcome.
            choice.answer=preferred is {answer: > 0} ? preferred.answer :
                decision.tradeStage==TradeStage.None ? decision.Pending(seat).botIndex+1 : 1;
            return Pick(seat,choice,botSeat);
        }

        // Never spend optional extra picks unless the player actually marked them.
        if (preferred != null) {
            if (preferred.acquire || preferred.slots.Length >= Required(seat)) return Pick(seat,preferred,botSeat);
            choice.watchSeat=preferred.watchSeat;
            choice.slots=preferred.slots;
        }
        choice.slots=(choice.slots ?? Array.Empty<int>()).Concat(BotSlots(seat)).Distinct().Take(Required(seat)).ToArray();
        if (effects!=null && !Blind(seat) && (effects[seat].animus || effects[seat].grinder)) {
            choice.removals=new DraftRemoval[choice.slots.Length];
            if (preferred?.removals?.Length>0) preferred.removals.CopyTo(choice.removals,0);
        }
        return Pick(seat,choice,botSeat);
    }

    private bool ValidSelection(int seat, DraftChoice choice, bool allowPartial)
    {
        if (choice.answer!=0 || choice.slots==null ||
            (choice.acquire ? !QueuedDraft || effects[seat].agents==0 || choice.slots.Length!=0 :
                (!allowPartial && choice.slots.Length < Required(seat)) || choice.slots.Length > Required(seat)+ExtraPicks(seat)) ||
            (choice.watchSeat!=0 && (choice.watchSeat<1 || choice.watchSeat>Seats || effects?[seat].informants is not > 0))) return false;
        if (choice.removals?.Length>0 && (!QueuedDraft || Blind(seat) || choice.acquire ||
            choice.removals.Length!=choice.slots.Length ||
            !choice.removals.All(mode=>mode switch {
                DraftRemoval.Keep => true,
                DraftRemoval.FaceUp => effects[seat].animus,
                DraftRemoval.FaceDown => effects[seat].grinder,
                _ => false
            }))) return false;
        return choice.slots.All(i=>i>=0 && i<Hand(seat).Count) && choice.slots.Distinct().Count()==choice.slots.Length;
    }

    internal bool Pick(int seat, DraftChoice choice, int botSeat = -1)
    {
        if (choice?.id != id || choice.revision != revision || !CanChoose(seat,botSeat)) return false;
        if (decision != null) return Answer(seat,choice,botSeat);
        if (!ValidSelection(seat,choice,false)) return false;
        if (records != null) {
            AdvanceOpenPack(seat,choice.slots);
            AdvanceOpenBots(botSeat);
            return true;
        }
        choices[seat] = (int[])choice.slots.Clone();
        if (effects!=null) {
            var state=effects[seat];
            state.blindCards=null;
            state.blindSlots=null;
            if (Blind(seat) && !choice.acquire) {
                // Nothing on the wire identifies a card until all positions
                // are committed. A retry cannot reroll an accepted selection.
                var order=BlindSlots(seat,Hand(seat).Count);
                state.blindRevision=revision;
                state.blindSlots=choices[seat];
                choices[seat]=state.blindSlots.Select(i=>order[i]).ToArray();
                state.blindCards=choices[seat].Select(i=>Hand(seat)[i]).ToArray();
            }
            effects[seat].watch=choice.watchSeat;
            effects[seat].acquire=choice.acquire;
            effects[seat].removals=choice.removals?.Length>0 ? (DraftRemoval[])choice.removals.Clone() : null;
        }
        AdvanceReady(botSeat);
        return true;
    }

    private void AdvanceReady(int botSeat)
    {
        while (!Finished) {
            if (resolving!=null) {
                if (!ContinueDraft(botSeat)) return;
                continue;
            }
            for (int s = 0; s < Seats; s++)
                if (CanChoose(s,botSeat)) return;
            if (effects!=null) resolving=ResolveDraftStep().GetEnumerator();
            else Advance();
        }
    }

    internal void AdvanceOpenBots(int botSeat)
    {
        while (records != null && !Finished) {
            int s = ActiveSeat;
            if (s != botSeat && Human(s)) return;
            AdvanceOpenPack(s,BotSlots(s));
        }
    }

    private void AdvanceOpenPack(int seat, int[] slots)
    {
        var hand = Hand(seat);
        int normal=Required(seat);
        foreach (int slot in slots)
            records.Add(new DraftRecord { seat=seat+1, pack=round*Seats+packIndex+1, key=hand[slot] });
        if (effects!=null) ReturnLibrarians(seat,slots.Length-normal);
        Take(seat,slots);
        revision++;
        step += normal;
        if (hand.Count != 0) return;
        step = 0;
        if (++packIndex == Seats) { round++; packIndex=0; }
    }

    private int[] BotSlots(int seat)
    {
        var hand = Hand(seat);
        if (Blind(seat)) return BlindSlots(seat,Required(seat));
        int extra=ExtraPicks(seat);
        return Enumerable.Range(0,hand.Count).OrderByDescending(i => BotScore(seat,cards[hand[i]])).Take(Required(seat)+extra).ToArray();
    }

    private void Take(int seat, int[] slots)
    {
        var hand = Hand(seat);
        roundSizes[seat,round] += slots.Length;
        foreach (int i in slots.OrderByDescending(i => i)) {
            string key = hand[i];
            pools[seat].Add(key);
            int colors = format == Commander ? DeckEditorRules.Get(cards[key]).identity : (int)cards[key].GetColors();
            for (int c=0;c<5;c++) if ((colors & (1<<c)) != 0) affinities[seat,c]++;
            hand.RemoveAt(i);
        }
    }

    private void Advance()
    {
        for (int s = 0; s < Seats; s++) {
            Take(s, choices[s] ?? BotSlots(s));
        }
        Array.Clear(choices,0,Seats);
        if (Enumerable.Range(0,Seats).All(s => packs[round,s].Count == 0)) { round++; step=0; } else step++;
        revision++;
    }

    private double BotScore(int seat, CardDefinition card)
    {
        if (card.HasSupertype(CardSupertype.Basic)) return -10;
        if (format == Omniscience) return card.HasType(CardType.Land) ? -5 : card.GetManaCost().Total + random.NextDouble()*3;
        int colors = format == Commander ? DeckEditorRules.Get(card).identity : (int)card.GetColors();
        var demand = Enumerable.Range(0,5).Where(c => (colors & (1<<c)) != 0).ToArray();
        double affinity = demand.Length == 0 ? 1 : demand.Average(c => Math.Min(8,affinities[seat,c])) - demand.Length;
        double lead = format == Commander && DeckEditorRules.Get(card).commander && demand.Length > 1 && round == 0 ? 2.5 : 0;
        return lead + affinity + (card.HasType(CardType.Creature) ? 2 : 0)
            - 0.35 * Math.Abs(card.GetManaCost().Total-3) + random.NextDouble()*3;
    }

    internal SealedPool Pool(int seat)
    {
        if (!Finished) throw new InvalidOperationException("轮抓尚未结束。");
        return new SealedPool {format=format,boosterSets=(string[])products.Clone(),draftDoublePick=doublePick,draftSeats=Seats,opened=pools[seat].ToArray(),draftSetup=Registration(seat),
            draftExtraSets=extraSets?.ToArray(),
            draftRoundSizes=Enumerable.Range(0,Rounds).Select(r => roundSizes[seat,r]).ToArray()};
    }
}
