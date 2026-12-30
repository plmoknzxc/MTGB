using System;
using System.Collections.Generic;
using System.Linq;

// The iterator and all the pending offers stay on the authority. Only the active seat
// receives a choice, and every pause advances the revision, including consecutive
// decisions for the same seat. A reconnect simply receives the current View again.
internal sealed partial class LimitedDraft
{
    private const string Archdemon="Archdemon of Paliano";
    private const string Grinder="Cogwork Grinder", Banneret="Noble Banneret", Captain="Smuggler Captain",
        Phantasm="Spire Phantasm", Regicide="Regicide";
    private const string Librarian="Cogwork Librarian", Dredger="Canal Dredger",
        Spy="Cogwork Spy", Informant="Illusionary Informant", Vanguard="Paliano Vanguard",
        Animus="Animus of Predation", Broker="Deal Broker", City="Paliano, the High City",
        Tracker="Cogwork Tracker", Searcher="Aether Searcher", Agent="Agent of Acquisitions",
        Operative="Leovold's Operative", Seeker="Lore Seeker", Sneak="Whispergear Sneak";

    private static bool NotesCount(string name) => name is "Custodi Peacekeeper" or "Garbage Fire" or "Pyretic Hunter" or "Lurking Automaton";
    private static bool HasDraftAbility(string name) => NotesCount(name) || name is Librarian or Dredger or Spy or Informant
        or Vanguard or Animus or Broker or City or Tracker or Searcher or "Volatile Chimera"
        or Agent or Operative or Seeker or Sneak or Archdemon or Grinder or Banneret or Captain or Phantasm or Regicide;

    // Negotiate on the room recipe, never on the random contents of its packs.
    internal static bool NeedsDraftAbilities(string format,string[] products) =>
        IsCube(format) ? products?.FirstOrDefault()==PeasantCube :
        format=="draft" && products?.Any(SealedPool.IsConspiracy)==true;

    private sealed class SeatEffects
    {
        internal int drafted, vanguards, informants, brokers, watch;
        internal int agents, operatives, sneaks, passes;
        internal int bannerets, captains;
        internal bool grinder;
        // Each new copy starts a separate three-card countdown. One random
        // selection advances every copy already face up before that selection.
        internal readonly List<int> demons=new();
        internal bool animus, dredger, search, acquire, sitOut;
        internal readonly List<int> observers=new();
        internal readonly List<string> log=new();
        internal readonly Dictionary<string,DraftNote> notes=new();
        internal DraftNote Note(string name)
        {
            if (!notes.TryGetValue(name,out var note))
                notes.Add(name,note=new DraftNote { name=name });
            return note;
        }
    }

    private sealed class Decision
    {
        internal int seat, botIndex, index;
        internal string question;
        internal string[] options, keys;
        internal Decision(int seat,string question,string[] options,int botIndex=0,string[] keys=null)
        {
            this.seat=seat; this.question=question; this.options=options;
            this.botIndex=botIndex; this.keys=keys;
        }
    }

    private SeatEffects[] effects;
    private Decision decision;
    private IEnumerator<Decision> resolving;
    private void BeginDraftAbilities()
    {
        effects=pools.Select(_=>new SeatEffects()).ToArray();
    }

    private DraftRegistration Registration(int seat) => effects==null ? null :
        new DraftRegistration { seat=seat+1, notes=effects[seat].notes.Values.ToArray() };

    private static void Append<T>(ref T[] values, T value)
    {
        Array.Resize(ref values,(values?.Length ?? 0)+1);
        values[values.Length-1]=value;
    }

    private bool Blind(int seat) => QueuedDraft && effects[seat].demons.Count!=0;

    private int[] BlindSlots(int seat,int count)
    {
        var slots=Enumerable.Range(0,Hand(seat).Count).ToArray();
        for (int i=0;i<count;i++) {
            int j=random.Next(i,slots.Length);
            (slots[i],slots[j])=(slots[j],slots[i]);
        }
        return slots.Take(count).ToArray();
    }

    private int ExtraPicks(int seat)
    {
        if (effects==null) return 0;
        return Math.Min(Hand(seat).Count-Required(seat),pools[seat].Count(k=>cards[k].cardName==Librarian));
    }

    private DraftHand WithDraftAbilities(int seat,DraftHand hand)
    {
        if (effects==null) return hand;
        hand.notices=effects[seat].log.ToArray();
        if (decision!=null) {
            hand.decidingSeat=decision.seat+1;
            hand.waiting=decision.seat!=seat;
            hand.pack=Array.Empty<string>();
            hand.required=0;
            if (!hand.waiting) {
                hand.question=decision.question;
                hand.options=(string[])decision.options.Clone();
                hand.optionKeys=(string[])decision.keys?.Clone();
            }
        } else if (!Finished && Blind(seat)) {
            hand.waiting=true;
            hand.pack=Array.Empty<string>();
            hand.required=0;
        } else if (!Finished && MustPass(seat)) {
            // Let the player look and pass through a private, read-only decision.
            hand.waiting=true;
            hand.pack=Array.Empty<string>();
            hand.required=0;
        } else if (!Finished && !hand.waiting) {
            hand.extraPicks=ExtraPicks(seat);
            hand.informants=effects[seat].informants;
            if (QueuedDraft) hand.agents=effects[seat].agents;
        }
        return hand;
    }

    private bool ValidAnswer(DraftChoice choice,bool allowClear) =>
        choice.answer>=(allowClear ? 0 : 1) && choice.answer<=decision.options.Length &&
        !(choice.slots?.Length>0) && choice.watchSeat==0 && !choice.acquire;

    private bool Answer(int seat,DraftChoice choice,int botSeat)
    {
        if (decision.seat!=seat || !ValidAnswer(choice,false)) return false;
        decision.index=choice.answer-1;
        decision=null;
        AdvanceReady(botSeat);
        return true;
    }

    private bool ContinueDraft(int botSeat)
    {
        if (decision!=null) {
            if (decision.seat!=botSeat && Human(decision.seat)) return false;
            decision.index=decision.botIndex;
            decision=null;
        }
        while (resolving.MoveNext()) {
            var request=resolving.Current;
            if (request.seat!=botSeat && Human(request.seat)) {
                decision=request;
                revision++;
                return false;
            }
            request.index=request.botIndex;
        }
        resolving.Dispose();
        resolving=null;
        return true;
    }

    private void Announce(int seat,string message)
    {
        foreach (var state in effects) state.log.Add($"{seat+1} 号位　{message}");
    }

    // Keep pools ordered by acquisition round. Returning a Librarian from a previous
    // booster changes the deck-builder's round slices, but never the noted pick count.
    private void ReturnLibrarians(int seat,int count)
    {
        while (count-->0) {
            int slot=pools[seat].FindIndex(k=>cards[k].cardName==Librarian);
            int r=0, offset=slot;
            while (offset>=roundSizes[seat,r]) offset-=roundSizes[seat,r++];
            roundSizes[seat,r]--;
            Hand(seat).Add(pools[seat][slot]);
            pools[seat].RemoveAt(slot);
            Announce(seat,"将齿轮图书管理员放回补充包，额外取一张。");
        }
    }

    private IEnumerable<Decision> ResolveDraftStep()
    {
        for (int s=0;s<Seats;s++) {
            var state=effects[s];
            if (Hand(s).Count==0 || MustPass(s)) continue;
            if (Blind(s)) {
                // No client slot survives the restriction. Preserve independent
                // actions through private questions without exposing pack keys.
                int count=Required(s);
                int extra=ExtraPicks(s);
                var opts=Enumerable.Range(0,extra+1).Select(k=>$"随机抓取 {count+k} 张").ToList();
                if (state.agents>0) opts.Add("以征收密探抓取整包");
                var act=new Decision(s,"帕兰诺的大恶魔 · 随机抓取",opts.ToArray());
                if (opts.Count>1) yield return act;
                state.acquire=act.index>extra;
                choices[s]=state.acquire ? Array.Empty<int>() : BlindSlots(s,count+act.index);
                if (state.informants>0) {
                    var watch=new Decision(s,"虚幻信使 · 查看下一张被抓走的牌？",
                        new[]{"不查看"}.Concat(Enumerable.Range(1,Seats).Select(k=>$"{k} 号位")).ToArray());
                    yield return watch;
                    state.watch=watch.index;
                }
            } else if (choices[s]==null) {
                state.acquire=state.agents>0 && Hand(s).Count>=8;
                choices[s]=state.acquire ? Array.Empty<int>() : BotSlots(s);
                if (state.informants>0) state.watch=(s+Seats-1)%Seats+1;
            }
            if (state.watch==0) continue;
            state.informants--;
            effects[state.watch-1].observers.Add(s);
            Announce(s,$"将虚幻信使翻回背面，查看 {state.watch} 号位的下一张牌。");
            state.watch=0;
        }
        for (int s=0;s<Seats;s++)
            foreach (var request in ResolveBooster(s)) yield return request;

        // Redirect the last card before passing. Decide all destinations before
        // anyone sees a redirected card, even if many packs go to the same seat.
        for (int s=0;s<Seats;s++)
            if (Hand(s).Count>0) CurrentBooster(s).passer=s+1;
        var dredgers=Enumerable.Range(0,Seats).Where(s=>effects[s].dredger && !effects[s].sitOut).ToArray();
        if (dredgers.Length!=0) {
            var deliveries=new List<(int from,int to)>();
            for (int s=0;s<Seats;s++) {
                if (Hand(s).Count!=1) continue;
                var pick=new Decision(s,"运河疏浚械 · 将末张牌传给谁？",
                    dredgers.Select(d=>$"{d+1} 号位").ToArray(),random.Next(dredgers.Length));
                if (dredgers.Length>1) yield return pick;
                deliveries.Add((s,dredgers[pick.index]));
            }
            foreach (var (from,to) in deliveries) {
                var pack=CurrentBooster(from);
                Announce(from,$"将末张牌传给 {to+1} 号位。");
                if (MustPass(to)) {
                    yield return PassUnpicked(to,pack);
                    pack.passer=to+1;
                    continue;
                }
                string key=pack.keys[0];
                pack.keys.Clear();
                foreach (var request in DraftCard(to,pack,key)) yield return request;
            }
        }

        PassBoosters();
        foreach (var request in PrivateLooks()) yield return request;
        if (lanes.All(queue=>queue.Count==0)) {
            foreach (var state in effects) {
                state.drafted=0;
                state.sitOut=false;
            }
            if (round==Rounds-1) {
                for (int s=0;s<Seats;s++)
                    for (int copy=0;copy<effects[s].brokers;copy++)
                        foreach (var request in Trade(s)) yield return request;
            }
            round++; step=0;
            lanes=null;
        } else step++;
        Array.Clear(choices,0,choices.Length);
        revision++;
    }

    private IEnumerable<Decision> NoteRevealedName(int seat,string key,string source)
    {
        var state=effects[seat];
        bool creatureOnly=source==Banneret;
        string title=creatureOnly ? "贵族掌旗" : "走私船长";
        string name=cards[key].cardName;
        while ((creatureOnly ? state.bannerets : state.captains)>0) {
            bool known=state.notes.TryGetValue(source,out var note) && note.names.Contains(name);
            var reveal=new Decision(seat,$"{title} · 展示「{key}」并记下牌名？",
                new[]{"暂不展示","展示并记录"},known ? 0 : 1);
            yield return reveal;
            if (reveal.index==0) yield break;
            if (creatureOnly) state.bannerets--;
            else state.captains--;
            Append(ref state.Note(source).names,name);
            Announce(seat,$"为{title}展示「{key}」，并将{title}翻回背面。");
        }
    }

    private IEnumerable<Decision> DraftCard(int seat,DraftBooster pack,string key,IEnumerable<string> pending=null)
    {
        var state=effects[seat];
        var card=cards[key];
        string name=card.cardName;
        bool blind=Blind(seat);
        if (pack.guesser!=0) {
            int viewer=pack.guesser-1;
            pack.guesser=0;
            // Reconstitute the booster before this selection without exposing
            // which slot was picked, even on an ordered extra pick or a redirect.
            var keys=pack.blindGuess || Blind(viewer) ? SealedPool.BlindGuessKeys() :
                pack.keys.Concat(pending ?? Array.Empty<string>()).Append(key).Distinct().OrderBy(k=>k,StringComparer.Ordinal).ToArray();
            var guess=new Decision(viewer,$"高塔幻象 · 猜测 {seat+1} 号位从此包抓走的牌",
                keys.Select(k=>$"「{k}」").ToArray(),random.Next(keys.Length),keys);
            yield return guess;
            string predicted=keys[guess.index];
            bool hit=predicted==key || cards.TryGetValue(predicted,out var guessed) && guessed.cardName==name;
            effects[viewer].Note(Phantasm).guessed |= hit;
            Announce(viewer,$"高塔幻象猜测「{predicted}」，{seat+1} 号位展示「{key}」，{(hit ? "猜中" : "未猜中")}。");
        }
        state.drafted++;
        for (int i=state.demons.Count-1;i>=0;i--) {
            if (--state.demons[i]>0) continue;
            state.demons.RemoveAt(i);
            Announce(seat,"随机抓满三张，将帕兰诺的大恶魔翻回背面。");
        }
        if (pack.spy!=0) {
            int viewer=pack.spy-1;
            pack.spy=0;
            string message=$"齿轮探子 · {seat+1} 号位从此包抓了「{key}」";
            effects[viewer].log.Add(message);
            yield return new Decision(viewer,message,new[]{"知道了"},keys:new[]{key});
        }
        foreach (int viewer in state.observers) {
            string message=$"虚幻信使 · {seat+1} 号位抓了「{key}」";
            effects[viewer].log.Add(message);
            yield return new Decision(viewer,message,new[]{"知道了"},keys:new[]{key});
        }
        state.observers.Clear();
        if (state.search) {
            Append(ref state.Note(Searcher).names,name);
            Announce(seat,$"乙太探寻客记下「{key}」。");
            state.search=false;
        }
        foreach (var request in NoteRevealedName(seat,key,Captain)) yield return request;
        if (card.HasType(CardType.Creature)) {
            foreach (var request in NoteRevealedName(seat,key,Banneret)) yield return request;
            while (state.vanguards>0) {
                var reveal=new Decision(seat,$"帕兰诺城先锋 · 展示「{key}」并记下生物类别？",
                    new[]{"暂不展示","展示并记录"},1);
                yield return reveal;
                if (reveal.index==0) break;
                state.vanguards--;
                var note=state.Note(Vanguard);
                foreach (string type in CreatureSubtypes(card))
                    if (note.types==null || !note.types.Contains(type)) Append(ref note.types,type);
                Announce(seat,$"为帕兰诺城先锋展示「{key}」，并将先锋翻回背面。");
            }
        }
        bool removed=false;
        if (state.animus || state.grinder) {
            var options=new List<string>{"保留在牌池"};
            if (state.animus) options.Add("掠食原心 · 正面朝上移出");
            if (state.grinder) options.Add("齿轮碾磨兽 · 背面朝上移出");
            int ai=state.animus && BotRemove(seat,card) ? 1 :
                state.grinder && !DraftConspiracies.IsCard(key) && BotScore(seat,card)<1 ? options.Count-1 : 0;
            string title=state.animus ? "掠食原心" : "齿轮碾磨兽";
            if (state.animus && state.grinder) title="移出轮抓";
            var exile=new Decision(seat,$"{title} · 如何处理「{key}」？",options.ToArray(),ai);
            yield return exile;
            removed=exile.index!=0;
            if (removed && state.animus && exile.index==1) {
                Append(ref state.Note(Animus).removed,key);
                Announce(seat,$"以掠食原心移出「{key}」。");
            } else if (removed) {
                var note=state.Note(Grinder);
                Append(ref note.removed,key);
                Append(ref note.names,name);
                Announce(seat,"以齿轮碾磨兽将一张牌背面朝上移出轮抓。");
            }
        }
        if (!removed) {
            pools[seat].Add(key);
            roundSizes[seat,round]++;
            int colors=(int)card.GetColors();
            for (int c=0;c<5;c++) if ((colors & (1<<c))!=0) affinities[seat,c]++;
        }

        // Removing the card suppresses face-up abilities only. Reveal-as-drafted
        // instructions, e.g. Garbage Fire's count, still apply.
        if (NotesCount(name)) {
            Append(ref state.Note(name).numbers,state.drafted);
            Announce(seat,$"展示「{key}」，记下本包第 {state.drafted} 张。");
        } else if (name==Tracker) {
            int passer=pack.passer;
            if (passer!=0) Append(ref state.Note(name).players,passer);
            Announce(seat,passer==0 ? "展示齿轮追猎犬，本包没有传牌者。" : $"齿轮追猎犬记下 {passer} 号位。");
        } else if (name==Searcher) {
            Announce(seat,"展示乙太探寻客，下一张牌须展示。");
            state.search=true;
        } else if (name==City || name==Regicide) {
            var available="WUBRG".ToList();
            string title=name==City ? "上城帕兰诺" : "弑君";
            Announce(seat,$"展示{title}。");
            foreach (int actor in new[]{(seat+Seats-1)%Seats,seat,(seat+1)%Seats}) {
                var choose=new Decision(actor,$"为 {seat+1} 号位的{title}选择颜色",
                    available.Select(c=>"白蓝黑红绿"["WUBRG".IndexOf(c)]+"色").ToArray(),
                    Enumerable.Range(0,available.Count).OrderByDescending(i=>affinities[actor,"WUBRG".IndexOf(available[i])]).First());
                yield return choose;
                Append(ref state.Note(name).colors,available[choose.index].ToString());
                Announce(actor,$"为{title}选择{choose.options[choose.index]}。");
                available.RemoveAt(choose.index);
            }
        } else if (name==Phantasm) {
            Announce(seat,"展示高塔幻象。");
            pack.guesser=seat+1;
            pack.blindGuess=blind;
        } else if (name==Spy) {
            Announce(seat,"展示齿轮探子。");
            if (pack.keys.Count!=0 || pending!=null) {
                var look=new Decision(seat,"齿轮探子 · 查看此包下一张被抓走的牌？",new[]{"不查看","查看"},1);
                yield return look;
                if (look.index==1) pack.spy=seat+1;
            }
        } else if (name==Seeker) {
            foreach (var request in AddBooster(seat,pack.set)) yield return request;
        } else if (!removed && name==Archdemon) {
            state.demons.Add(3);
            Announce(seat,$"正面朝上抓取「{key}」，接下来的三张牌随机抓取。");
        } else if (!removed && name is Librarian or Dredger or Informant or Vanguard or Animus or Broker
                   or Agent or Operative or Sneak or Grinder or Banneret or Captain) {
            Announce(seat,$"正面朝上抓取「{key}」。");
            if (name==Dredger) state.dredger=true;
            if (name==Informant) state.informants++;
            if (name==Vanguard) state.vanguards++;
            if (name==Banneret) state.bannerets++;
            if (name==Captain) state.captains++;
            if (name==Grinder) state.grinder=true;
            if (name==Animus) state.animus=true;
            if (name==Broker) state.brokers++;
            if (name==Agent) state.agents++;
            if (name==Operative) state.operatives++;
            if (name==Sneak) state.sneaks++;
        }
    }

    private static readonly Lazy<string[]> CreatureTypes=new(()=>
        CardDataFiles.ReadLines(System.IO.Path.Combine("lists","TypeLists.txt"))
            .SkipWhile(line=>line!="[CreatureTypes]").Skip(1).TakeWhile(line=>!line.StartsWith("["))
            .Select(line=>line.Split(':')[0].Trim()).Where(t=>t.Length!=0 && !t.StartsWith("#")).ToArray());

    private static IEnumerable<string> CreatureSubtypes(CardDefinition card)
    {
        var text=card.description ?? "";
        if (text.StartsWith("Changeling",StringComparison.OrdinalIgnoreCase)
            || text.IndexOf("is every creature type",StringComparison.OrdinalIgnoreCase)>=0) return CreatureTypes.Value;
        string subtypes=" "+card.subtypes+" ";
        return CreatureTypes.Value.Where(t=>subtypes.Contains(" "+t+" "));
    }

    private bool BotRemove(int seat,CardDefinition card)
    {
        if (!card.HasType(CardType.Creature) || BotScore(seat,card)>3) return false;
        string text=card.description ?? "";
        return new[]{"flying","first strike","double strike","deathtouch","haste","hexproof","indestructible","lifelink","menace","reach","vigilance"}
            .Any(k=>text.IndexOf(k,StringComparison.OrdinalIgnoreCase)>=0);
    }

    private int LeastValuedSlot(int seat) => Enumerable.Range(0,pools[seat].Count)
        .OrderBy(i=>BotScore(seat,cards[pools[seat][i]])).First();

    private Decision Offer(int seat,string caption,int botIndex)
    {
        var keys=new[]{""}.Concat(pools[seat]).ToArray();
        return new Decision(seat,caption,keys.Select(k=>k=="" ? "不交换" : $"「{k}」").ToArray(),botIndex,keys);
    }

    private IEnumerable<Decision> Trade(int owner)
    {
        if (pools[owner].Count==0) yield break;
        var reveal=Offer(owner,"交易掮客 · 选择一张要交换的牌",LeastValuedSlot(owner)+1);
        yield return reveal;
        if (reveal.index==0) yield break;
        int mine=reveal.index-1;
        string key=pools[owner][mine];
        Announce(owner,$"交易掮客展示「{key}」。");
        var offers=new List<(int seat,int slot)>();
        var keys=new List<string>{""};
        var captions=new List<string>{"不交换"};
        double best=BotScore(owner,cards[key]);
        int botIndex=0;
        for (int s=0;s<Seats;s++) {
            if (s==owner || pools[s].Count==0) continue;
            int least=LeastValuedSlot(s);
            bool interested=BotScore(s,cards[key])>BotScore(s,cards[pools[s][least]]);
            var bid=Offer(s,$"交易掮客 · 用哪张牌交换 {owner+1} 号位的「{key}」？",interested ? least+1 : 0);
            yield return bid;
            if (bid.index==0) continue;
            int slot=bid.index-1;
            string theirKey=pools[s][slot];
            keys.Add(theirKey);
            captions.Add($"{s+1} 号位 · 「{theirKey}」");
            offers.Add((s,slot));
            double value=BotScore(owner,cards[theirKey]);
            if (value>best) { best=value; botIndex=offers.Count; }
        }
        if (offers.Count==0) {
            yield return new Decision(owner,"交易掮客 · 没有人提出交换",new[]{"知道了"});
            yield break;
        }
        var accept=new Decision(owner,$"交易掮客 · 用「{key}」换取一张牌",captions.ToArray(),botIndex,keys.ToArray());
        yield return accept;
        if (accept.index==0) yield break;
        var (other,theirs)=offers[accept.index-1];
        pools[owner][mine]=pools[other][theirs];
        pools[other][theirs]=key;
        string message=$"{owner+1} 号位以「{key}」与 {other+1} 号位的「{pools[owner][mine]}」交换。";
        Announce(owner,message);
        yield return new Decision(other,message,new[]{"知道了"});
    }
}
