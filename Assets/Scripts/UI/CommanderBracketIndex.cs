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
    // https://magic.wizards.com/en/news/announcements/commander-brackets-beta-update-december-14-2026
    internal enum Category { Disruption, Tutor, Resource, FastMana, Combo }
    internal static readonly Dictionary<string,Category> GameChangers = new(StringComparer.OrdinalIgnoreCase)
    {
        { "Aura Shards", Category.Disruption },
        { "Braids, Cabal Minion", Category.Disruption },
        { "Cyclonic Rift", Category.Disruption },
        { "Drannith Magistrate", Category.Disruption },
        { "Farewell", Category.Disruption },
        { "Fierce Guardianship", Category.Disruption },
        { "Force of Will", Category.Disruption },
        { "Glacial Chasm", Category.Disruption },
        { "Grand Arbiter Augustin IV", Category.Disruption },
        { "Humility", Category.Disruption },
        { "Narset, Parter of Veils", Category.Disruption },
        { "Notion Thief", Category.Disruption },
        { "Opposition Agent", Category.Disruption },
        { "Orcish Bowmasters", Category.Disruption },
        { "Teferi's Protection", Category.Disruption },
        { "Tergrid, God of Fright", Category.Disruption },
        { "The Tabernacle at Pendrell Vale", Category.Disruption },
        { "Crop Rotation", Category.Tutor },
        { "Demonic Consultation", Category.Tutor },
        { "Demonic Tutor", Category.Tutor },
        { "Enlightened Tutor", Category.Tutor },
        { "Entomb", Category.Tutor },
        { "Gamble", Category.Tutor },
        { "Gifts Ungiven", Category.Tutor },
        { "Imperial Seal", Category.Tutor },
        { "Intuition", Category.Tutor },
        { "Mystical Tutor", Category.Tutor },
        { "Natural Order", Category.Tutor },
        { "Survival of the Fittest", Category.Tutor },
        { "Tainted Pact", Category.Tutor },
        { "Vampiric Tutor", Category.Tutor },
        { "Worldly Tutor", Category.Tutor },
        { "Bolas's Citadel", Category.Resource },
        { "Field of the Dead", Category.Resource },
        { "Griselbrand", Category.Resource },
        { "Jeska's Will", Category.Resource },
        { "Mana Drain", Category.Resource },
        { "Necropotence", Category.Resource },
        { "Rhystic Study", Category.Resource },
        { "Seedborn Muse", Category.Resource },
        { "Smothering Tithe", Category.Resource },
        { "Sylvan Primordial", Category.Resource },
        { "The One Ring", Category.Resource },
        { "Ancient Tomb", Category.FastMana },
        { "Chrome Mox", Category.FastMana },
        { "Gaea's Cradle", Category.FastMana },
        { "Gemstone Caverns", Category.FastMana },
        { "Grim Monolith", Category.FastMana },
        { "Lion's Eye Diamond", Category.FastMana },
        { "Mana Vault", Category.FastMana },
        { "Mishra's Workshop", Category.FastMana },
        { "Mox Amber", Category.FastMana },
        { "Mox Diamond", Category.FastMana },
        { "Mox Opal", Category.FastMana },
        { "Serra's Sanctum", Category.FastMana },
        { "Ad Nauseam", Category.Combo },
        { "Displacer Kitten", Category.Combo },
        { "Thassa's Oracle", Category.Combo },
        { "Underworld Breach", Category.Combo },
    };
    internal static string GameChangerName(string name)
    {
        if (string.IsNullOrEmpty(name)) return null;
        string front = CommanderBracketIndex.Front(name);
        return GameChangers.ContainsKey(front) ? front : null;
    }
    internal static int GameChangerLimit(int bracket) => bracket switch { 1 or 2 => 0, 3 => 3, 4 => 6, _ => -1 };
    internal static int FastManaLimit(int bracket) => bracket switch { 1 or 2 or 3 => 0, 4 => 3, _ => -1 };
    internal static bool IsRestricted(int bracket) => GameChangerLimit(bracket) >= 0;
    private static CommanderBracketIndex index;
    internal readonly Dictionary<string,CardDefinition> cards = new(StringComparer.OrdinalIgnoreCase);
    internal readonly Dictionary<string,int> changers = new(StringComparer.OrdinalIgnoreCase);
    internal readonly List<CommanderBracketIndex.Finding> findings = new();
    internal int changerCount, fastManaCount;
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
            if (GameChangers.TryGetValue(key, out var category)) {
                result.changers.TryGetValue(key,out int existing);
                result.changers[key]=existing+entry.count;
                result.changerCount+=entry.count;
                if (category == Category.FastMana) result.fastManaCount+=entry.count;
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

    internal static string FindingViolation(CommanderBracketIndex.Finding f, int bracket)
    {
        if (!IsRestricted(bracket)) return null;
        return f.kind switch {
            CommanderBracketIndex.Kind.Land => LandDenialLabel,
            CommanderBracketIndex.Kind.MultipleTurns or CommanderBracketIndex.Kind.TurnLoop when bracket<=3 => "多个额外回合",
            CommanderBracketIndex.Kind.Infinite or CommanderBracketIndex.Kind.Win when bracket<=3 && f.cards.Length==2 => "两卡终局组合",
            _ => null
        };
    }

    internal string Violation(int bracket)
    {
        if (!IsRestricted(bracket)) return null;
        int limit=GameChangerLimit(bracket);
        if (changerCount>limit) return $"变局牌有 {changerCount} 张，此分级最多允许 {limit} 张。";
        int fastLimit=FastManaLimit(bracket);
        if (fastManaCount>fastLimit) {
            var names = changers.Keys.Where(n=>GameChangers[n]==Category.FastMana).Select(n=>GamePreferences.CardName(cards[n]));
            return $"永久物快费变局牌有 {fastManaCount} 张，最多允许 {fastLimit} 张。"+string.Join("、", names);
        }
        foreach (var f in findings) {
            string cause = FindingViolation(f,bracket);
            if (cause != null) return cause+"："+string.Join("、",f.cards.Select(n=>GamePreferences.CardName(cards[n])))+"。";
        }
        return null;
    }

    internal bool NeedsReview(int bracket) =>
        bracket is >= 1 and <= 3 && findings.Count(f => f.kind == CommanderBracketIndex.Kind.Turn) > 1;
}
