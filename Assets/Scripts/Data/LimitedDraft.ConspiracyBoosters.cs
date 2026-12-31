using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

internal sealed partial class LimitedDraft
{
    // A spy follows a particular physical booster. The passer can differ from
    // its opener, and extra boosters can leave more than one pack at a seat.
    private sealed class DraftBooster
    {
        internal readonly string set;
        internal readonly List<string> keys;
        internal int passer, spy, unclaimedPasses;
        internal int guesser;
        internal string prediction;
        internal DraftBooster(string set,List<string> keys)
        {
            this.set=set;
            this.keys=keys;
        }
    }

    private List<DraftBooster>[] lanes;
    private readonly DraftBooster emptyBooster=new(null,new List<string>());
    private List<(int seat,DraftBooster pack)> additions;
    private List<string> extraSets, unclaimed;
#if UNITY_EDITOR
    private readonly List<string> addedKeys=new();
#endif

    private DraftBooster CurrentBooster(int seat)
    {
        if (lanes==null) {
            lanes=new List<DraftBooster>[Seats];
            for (int s=0;s<Seats;s++)
                lanes[s]=new List<DraftBooster>{new(editions[round,s],packs[round,s])};
        }
        return lanes[seat].Count==0 ? emptyBooster : lanes[seat][0];
    }

    private bool MustPass(int seat) => QueuedDraft && (effects[seat].sitOut || effects[seat].passes>0);

    // Only a nonempty booster that was actually received discharges a skip.
    private Decision PassUnpicked(int seat,DraftBooster pack)
    {
        var state=effects[seat];
        string reason=state.sitOut ? "征收密探 · 本轮不能再抓牌" : "列沃德的特务 · 跳过本包";
        if (state.passes>0) state.passes--;
        if (Blind(seat)) return new Decision(seat,reason,new[]{"传递此包"});
        return new Decision(seat,$"{reason}，可先查看这 {pack.keys.Count} 张牌",
            new[]{"传递此包"},keys:pack.keys.ToArray());
    }

    private Decision PickFromBooster(int seat,string question,List<string> hand,bool optional)
    {
        var keys=hand.ToArray();
        int best=Enumerable.Range(0,keys.Length).OrderByDescending(i=>BotScore(seat,cards[keys[i]])).First();
        if (optional) {
            best=BotScore(seat,cards[keys[best]])>1 ? best+1 : 0;
            keys=new[]{""}.Concat(keys).ToArray();
        }
        return new Decision(seat,question,keys.Select(k=>k=="" ? "不再多抓" : $"「{k}」").ToArray(),best,keys);
    }

    private IEnumerable<Decision> ResolveBooster(int seat)
    {
        var pack=CurrentBooster(seat);
        var hand=pack.keys;
        if (hand.Count==0) yield break;
        var state=effects[seat];
        if (MustPass(seat)) {
            yield return PassUnpicked(seat,pack);
            yield break;
        }
        if (state.acquire) {
            state.acquire=false;
            state.agents--;
            Announce(seat,"将征收密探翻回背面，依次抓取整包，本轮余下时间不能再抓牌。");
            while (hand.Count>0) {
                int slot=0;
                if (Blind(seat)) slot=random.Next(hand.Count);
                else if (hand.Count>1) {
                    var choose=PickFromBooster(seat,$"征收密探 · 选择下一张抓取的牌（剩余 {hand.Count} 张）",hand,false);
                    yield return choose;
                    slot=choose.index;
                }
                string key=hand[slot];
                hand.RemoveAt(slot);
                foreach (var request in DraftCard(seat,pack,key)) yield return request;
            }
            state.sitOut=true;
            yield break;
        }

        int librarians=choices[seat].Length-Required(seat);
        var selected=choices[seat].Select(slot=>hand[slot]).ToList();
        foreach (int slot in choices[seat].OrderByDescending(i=>i)) hand.RemoveAt(slot);
        // Additional picks come from the same pack, before any Librarian is
        // returned. A newly drafted Operative cannot pay for its own pick.
        while (state.operatives>0 && hand.Count>0) {
            bool blind=Blind(seat) || selected.Any(k=>cards[k].cardName==Archdemon);
            var more=blind
                ? new Decision(seat,"列沃德的特务 · 随机多抓一张，并跳过接下来一个补充包？",new[]{"不再多抓","随机多抓一张"})
                : PickFromBooster(seat,"列沃德的特务 · 多抓一张，并跳过接下来一个补充包？",hand,true);
            yield return more;
            if (more.index==0) break;
            state.operatives--;
            state.passes++;
            int slot=blind ? random.Next(hand.Count) : more.index-1;
            selected.Add(hand[slot]);
            hand.RemoveAt(slot);
            Announce(seat,"将列沃德的特务翻回背面，多抓一张并跳过一个后续补充包。");
        }
        ReturnLibrarians(seat,librarians);
        // Consume only this hand's submitted slots. Extra draws, redirects and
        // newly acquired removal abilities still need their own decisions.
        var plan=state.removals;
        state.removals=null;
        bool hadAnimus=state.animus, hadGrinder=state.grinder;
        for (int i=0;i<selected.Count;i++)
            foreach (var request in DraftCard(seat,pack,selected[i],i+1<selected.Count ? selected.Skip(i+1) : null,
                i<plan?.Length && (plan[i]!=DraftRemoval.Keep || hadAnimus==state.animus && hadGrinder==state.grinder) ? plan[i] : null))
                yield return request;
    }

    private IEnumerable<Decision> AddBooster(int seat,string set)
    {
        Announce(seat,"展示觅识械。");
        var products=SealedPool.DraftEditions.Where(p=>AllowsSet(p.code)).OrderBy(p=>p.code,StringComparer.Ordinal).ToArray();
        string[] options=new[]{"不加包"}.Concat(products.Select(p=>$"{p.code} · {p.name}")).ToArray();
        int preferred=Array.FindIndex(products,p=>p.code==set);
        var choose=new Decision(seat,"觅识械 · 选择加入本轮的补充包系列",options,preferred<0 ? 1 : preferred+1);
        yield return choose;
        if (choose.index==0) yield break;
        string code=products[choose.index-1].code;
        var keys=SealedPool.DrawPack(code,random);
        var db=CardDatabaseRepository.LoadAll();
        foreach (string key in keys)
            if (!cards.ContainsKey(key))
                cards.Add(key,DeckRepository.ResolveCard(SealedPool.Entry(key),db) ??
                    throw new InvalidDataException("本地缺少轮抓牌张 "+key));
        (extraSets ??= new List<string>()).Add(code);
        (additions ??= new List<(int,DraftBooster)>()).Add((seat,new DraftBooster(code,keys)));
#if UNITY_EDITOR
        addedKeys.AddRange(keys);
#endif
        Announce(seat,$"以觅识械加入一包 {code}。");
    }

    private void PassBoosters()
    {
        // Remove every head before dealing. A seat with an empty queue must not
        // pass a newly received pack straight through in the same step.
        var outgoing=new List<DraftBooster>();
        foreach (var queue in lanes) {
            if (queue.Count==0) continue;
            var pack=queue[0];
            queue.RemoveAt(0);
            if (pack.keys.Count!=0) outgoing.Add(pack);
        }
        bool allOut=effects.Take(Seats).All(s=>s.sitOut);
        foreach (var pack in outgoing) {
            // If everyone acquired a pack, a late Lore Seeker can leave cards
            // nobody may draft. Pass them once around the table and set aside.
            if (allOut && ++pack.unclaimedPasses>=Seats) {
                (unclaimed ??= new List<string>()).AddRange(pack.keys);
                continue;
            }
            int receiver=(pack.passer-1+(round==1 ? -1 : 1)+Seats)%Seats;
            lanes[receiver].Add(pack);
        }
        if (additions==null) return;
        for (int i=additions.Count-1;i>=0;i--) {
            var (seat,pack)=additions[i];
            lanes[seat].Insert(0,pack);
        }
        additions.Clear();
    }

    // Between hands no player is inspecting a booster. Only the actor receives
    // target descriptions and the subsequent snapshot, never the public log.
    private IEnumerable<Decision> PrivateLooks()
    {
        if (!effects.Any(e=>e.sneaks>0)) yield break;
        var targets=new List<(string label,List<string> keys)>();
        for (int s=0;s<Seats;s++) {
            for (int i=0;i<lanes[s].Count;i++) {
                var pack=lanes[s][i];
                string source=pack.passer==0 ? "新包" : $"{pack.passer} 号位传出";
                targets.Add(($"{s+1} 号位 · 第 {i+1} 包 · {source} · {pack.keys.Count} 张",pack.keys));
            }
        }
        for (int r=round+1;r<Rounds;r++)
            for (int s=0;s<Seats;s++)
                if (packs[r,s].Count>0) targets.Add(($"第 {r+1} 轮 · {s+1} 号位 · {editions[r,s]} 未开包",packs[r,s]));
        if (targets.Count==0) yield break;
        var options=new[]{"暂不查看"}.Concat(targets.Select(t=>t.label)).ToArray();
        for (int s=0;s<Seats;s++) {
            while (effects[s].sneaks>0 && !Blind(s)) {
                var pick=new Decision(s,"嗫语窥械 · 选择一个未开包或传递中的补充包私下查看",options,1);
                yield return pick;
                if (pick.index==0) break;
                effects[s].sneaks--;
                Announce(s,"将嗫语窥械翻回背面，私下查看一个补充包。");
                var target=targets[pick.index-1];
                yield return new Decision(s,"嗫语窥械 · "+target.label,new[]{"看完了"},keys:target.keys.ToArray());
            }
        }
    }
}
