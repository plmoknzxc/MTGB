using System;
using System.Collections.Generic;
using System.Linq;

internal sealed class CommanderBracketIndex
{
    internal enum Kind { TurnLoop, Infinite, Win, Land, MultipleTurns, Turn }
    internal sealed class Finding
    {
        internal readonly Kind kind;
        internal readonly string[] cards;
        internal Finding(Kind kind, string[] cards) { this.kind = kind; this.cards = cards; }
    }

    // Positive IDs are card names, negative IDs are sets of interchangeable cards.
    readonly struct Slot
    {
        public readonly int id;
        public readonly bool commander;
        public Slot(string token) {
            commander = token.StartsWith("*",StringComparison.Ordinal);
            int start = commander ? 1 : 0;
            bool template = token[start] == '@';
            id = int.Parse(token.Substring(start+(template?1:0))) * (template?-1:1);
        }
    }

    readonly Dictionary<string,int> ids = new(StringComparer.OrdinalIgnoreCase);
    readonly List<string> names = new() { "" };
    readonly Dictionary<int,HashSet<int>> templates = new();
    readonly Dictionary<int,List<(Kind kind,Slot[] slots)>> byAnchor = new();
    int maxSlots;

    internal static string Front(string name)
    {
        int split = name.IndexOf(" // ", StringComparison.Ordinal);
        return split < 0 ? name : name.Substring(0, split);
    }

    internal CommanderBracketIndex(string data)
    {
        using var reader = new System.IO.StringReader(data);
        string line;
        while ((line=reader.ReadLine())!=null) {
            if (line.Length==0 || line[0]=='#') continue;
            var fields=line.Split('\t');
            if (fields[0]=="C") {
                var name=Front(fields[1]);
                ids.Add(name,names.Count);
                names.Add(name);
                continue;
            }
            if (fields[0]=="T") {
                templates[-int.Parse(fields[1])]=new HashSet<int>(fields.Skip(2).Select(int.Parse));
                continue;
            }
            var kind = fields[0] switch {
                "turnLoop" => Kind.TurnLoop, "infinite" => Kind.Infinite, "win" => Kind.Win,
                "land" => Kind.Land, "multiTurn" => Kind.MultipleTurns, "turn" => Kind.Turn,
                _ => throw new FormatException("Unknown commander bracket category: " + fields[0])
            };
            var slots = new Slot[fields.Length-1];
            for(int i=0;i<slots.Length;i++) slots[i]=new Slot(fields[i+1]);
            maxSlots=Math.Max(maxSlots,slots.Length);
            int anchor=Math.Max(0,slots[0].id);
            if (!byAnchor.TryGetValue(anchor,out var rows)) byAnchor[anchor]=rows=new();
            rows.Add((kind,slots));
        }
    }

    internal IEnumerable<Finding> Find(Dictionary<string,int> deck, Dictionary<string,int> commanders)
    {
        var copies=new List<(int id,bool commander)>();
        var inDeck=new HashSet<int>();
        foreach(var entry in deck) {
            if(!ids.TryGetValue(entry.Key,out int id) || entry.Value<=0) continue;
            inDeck.Add(id);
            commanders.TryGetValue(entry.Key,out int designated);
            for(int i=0;i<Math.Min(entry.Value,maxSlots);i++) copies.Add((id,i<designated));
        }
        copies.Sort((a,b)=>a.id.CompareTo(b.id));
        var seen=new HashSet<string>(StringComparer.Ordinal);
        var assigned=new int[copies.Count];
        var visited=new int[copies.Count];
        int stamp=0, fixedSlot=-1, fixedCard=0;
        // Matching uses physical copies. If two templates overlap, a later slot may
        // displace an earlier assignment to another eligible card.
        bool Assign(Slot[] slots,int index) {
            var slot=slots[index];
            for(int i=0;i<copies.Count;i++) {
                var copy=copies[i];
                if(visited[i]==stamp || slot.commander && !copy.commander) continue;
                if(index==fixedSlot && copy.id!=fixedCard) continue;
                if(slot.id>0 ? slot.id!=copy.id : !templates[slot.id].Contains(copy.id)) continue;
                visited[i]=stamp;
                if(assigned[i]>=0 && !Assign(slots,assigned[i])) continue;
                assigned[i]=index;
                return true;
            }
            return false;
        }
        bool Match(Slot[] slots,int slot=-1,int card=0) {
            fixedSlot=slot;
            fixedCard=card;
            Array.Fill(assigned,-1);
            for(int i=0;i<slots.Length;i++) {
                stamp++;
                if(!Assign(slots,i)) return false;
            }
            return true;
        }
        Finding Result(Kind kind) {
            var used=new List<int>();
            for(int i=0;i<copies.Count;i++) if(assigned[i]>=0) used.Add(copies[i].id);
            return seen.Add(kind+":"+string.Join(",",used))
                ? new Finding(kind,used.Select(id=>names[id]).ToArray()) : null;
        }
        foreach(int anchor in inDeck.Append(0)) {
            if(!byAnchor.TryGetValue(anchor,out var rows)) continue;
            foreach(var row in rows) {
                var slots=row.slots;
                if(slots.Length>copies.Count) continue;
                int index=0;
                while(index<slots.Length && (slots[index].id<0 || inDeck.Contains(slots[index].id))) index++;
                if(index<slots.Length) continue;
                if(!Match(slots)) continue;
                var result=Result(row.kind);
                if(result!=null) yield return result;
                // Show a valid recipe for each alternative in the deck without expanding
                // products of unrelated template choices into thousands of near-identical rows.
                for(int i=0;i<slots.Length;i++) {
                    if(slots[i].id>=0) continue;
                    var members=templates[slots[i].id];
                    foreach(int id in inDeck) {
                        if(!members.Contains(id) || !Match(slots,i,id)) continue;
                        result=Result(row.kind);
                        if(result!=null) yield return result;
                    }
                }
            }
        }
    }
}

internal sealed class CommanderBracketReview
{
    internal static readonly HashSet<string> GameChangers = new(StringComparer.OrdinalIgnoreCase)
    {
        "Ad Nauseam", "Ancient Tomb", "Aura Shards", "Biorhythm", "Bolas's Citadel",
        "Braids, Cabal Minion", "Chrome Mox", "Coalition Victory", "Consecrated Sphinx",
        "Crop Rotation", "Cyclonic Rift", "Demonic Tutor", "Drannith Magistrate",
        "Enlightened Tutor", "Farewell", "Field of the Dead", "Fierce Guardianship",
        "Force of Will", "Gaea's Cradle", "Gamble", "Gifts Ungiven", "Glacial Chasm",
        "Grand Arbiter Augustin IV", "Grim Monolith", "Humility", "Imperial Seal",
        "Intuition", "Jeska's Will", "Lion's Eye Diamond", "Mana Vault",
        "Mishra's Workshop", "Mox Diamond", "Mystical Tutor", "Narset, Parter of Veils",
        "Natural Order", "Necropotence", "Notion Thief", "Opposition Agent", "Orcish Bowmasters",
        "Panoptic Mirror", "Rhystic Study", "Seedborn Muse", "Serra's Sanctum",
        "Smothering Tithe", "Survival of the Fittest", "Teferi's Protection", "Tergrid, God of Fright",
        "Thassa's Oracle", "The One Ring", "The Tabernacle at Pendrell Vale",
        "Underworld Breach", "Vampiric Tutor", "Worldly Tutor"
    };
    internal static string GameChangerName(string name)
    {
        if (string.IsNullOrEmpty(name)) return null;
        string front = CommanderBracketIndex.Front(name);
        return GameChangers.Contains(front) ? front : null;
    }
    internal static int GameChangerLimit(int bracket) => bracket switch { 1 or 2 => 0, 3 => 3, _ => -1 };
    private static CommanderBracketIndex index;
    internal readonly Dictionary<string,CardDefinition> cards = new(StringComparer.OrdinalIgnoreCase);
    internal readonly Dictionary<string,int> changers = new(StringComparer.OrdinalIgnoreCase);
    internal readonly List<CommanderBracketIndex.Finding> findings = new();
    internal int changerCount;
    internal static CommanderBracketReview Evaluate(DeckDefinition deck,IReadOnlyList<CardDefinition> catalog,int bracket)
    {
        var result=new CommanderBracketReview();
        var quantities = new Dictionary<string,int>(StringComparer.OrdinalIgnoreCase);
        var commanders = new Dictionary<string,int>(StringComparer.OrdinalIgnoreCase);
        void Include(DeckEntry entry, bool commander)
        {
            if (entry == null || entry.count <= 0) return;
            var card = DeckRepository.ResolveCard(entry,catalog);
            if (card == null || card.customContent || string.IsNullOrEmpty(card.cardName)) return;
            string key = CommanderBracketIndex.Front(card.cardName);
            result.cards[key] = card;
            if (GameChangers.Contains(key)) {
                result.changers.TryGetValue(key,out int existing);
                result.changers[key]=existing+entry.count;
                result.changerCount+=entry.count;
            }
            quantities.TryGetValue(key,out int total);
            quantities[key]=total+entry.count;
            if (commander) {
                commanders.TryGetValue(key,out int previous);
                commanders[key]=previous+entry.count;
            }
        }
        if (deck.cards != null) foreach (var entry in deck.cards) Include(entry,false);
        if (deck.commanders != null) foreach (var entry in deck.commanders) Include(entry,true);
        if (DeckCompanion.Has(deck)) Include(deck.companion,false);
        if (bracket == 0) return result;
        index ??= new CommanderBracketIndex(UnityEngine.Resources.Load<UnityEngine.TextAsset>("Menu/CommanderBracketIndex").text);
        result.findings.AddRange(index.Find(quantities,commanders)
            .OrderBy(f=>f.cards.Length>2).ThenBy(f=>f.kind).ThenBy(f=>f.cards.Length)
            .ThenBy(f=>string.Join("\t",f.cards),StringComparer.Ordinal));
        return result;
    }

    internal const string LandDenialLabel = "大规模毁地或锁地";

    internal string Violation(int bracket)
    {
        if (bracket is < 1 or > 3) return null;
        int limit=GameChangerLimit(bracket);
        if (changerCount>limit) return $"变局牌有 {changerCount} 张，此分级最多允许 {limit} 张。";
        foreach (var f in findings) {
            string cause = f.kind switch {
                CommanderBracketIndex.Kind.Land => LandDenialLabel,
                CommanderBracketIndex.Kind.MultipleTurns or CommanderBracketIndex.Kind.TurnLoop => "连续额外回合",
                CommanderBracketIndex.Kind.Turn when bracket==1 => "额外回合",
                CommanderBracketIndex.Kind.Infinite or CommanderBracketIndex.Kind.Win when bracket<=2 && f.cards.Length==2 => "两卡终局组合",
                _ => null
            };
            if (cause != null) return cause+"："+string.Join("、",f.cards.Select(n=>GamePreferences.CardName(cards[n])))+"。";
        }
        return null;
    }

    internal bool NeedsReview(int bracket) =>
        (bracket == 3 && findings.Any(f => f.cards.Length == 2 &&
            (f.kind == CommanderBracketIndex.Kind.Infinite || f.kind == CommanderBracketIndex.Kind.Win))) ||
        (bracket is 2 or 3 && findings.Count(f => f.kind == CommanderBracketIndex.Kind.Turn) > 1);
}
