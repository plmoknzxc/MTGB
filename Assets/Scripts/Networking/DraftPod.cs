using System;
using System.Collections.Generic;
using System.Linq;

[Serializable]
internal sealed class DraftTableCommand
{
    public string action;
    public int id, revision;
}

[Serializable]
public sealed class DraftPodView
{
    public int seat, revision, wins, losses, draws, page, pages, bots;
    public bool started, finished;
    public DraftTableRow[] tables;
    public DraftResult[] history;
    public int[] order;
    public int swapFrom, swapTo;
}

[Serializable]
public sealed class DraftTableRow
{
    public int id, host, guest;
    public int[] seats;
    public bool playing;
}

[Serializable]
public sealed class DraftResult
{
    public int opponent, outcome;
    public int[] opponents;
    public long utc;
}

// Only the server mutates this roster. NGO dispatches commands serially on the Unity thread.
// Reserving both seats in one operation also protects against simultaneous auto/manual joins.
internal sealed class DraftPod : IDisposable
{
    internal const int Limit = 100, PageSize = 3;
    internal sealed class Table
    {
        internal int id;
        internal OnlineRoomMember host, guest;
        internal OnlineRoomMember[] group;
        internal OnlineRoomState duel;
        internal bool Contains(OnlineRoomMember p) => group?.Contains(p) ?? (host==p || guest==p);
    }
    sealed class Stats
    {
        internal int wins, losses, draws;
        internal readonly HashSet<int> opponents = new();
        internal readonly List<DraftResult> results = new();
        internal void Record(int opponent,int outcome,int[] others=null)
        {
            if(outcome>0) wins++; else if(outcome<0) losses++; else draws++;
            opponents.Add(opponent);
            results.Insert(0,new DraftResult {opponent=opponent,opponents=others,outcome=outcome,utc=DateTime.UtcNow.Ticks});
            if(results.Count>Limit) results.RemoveAt(Limit);
        }
    }
    readonly Stats[] stats = Enumerable.Range(0,9).Select(_=>new Stats()).ToArray();
    readonly List<Table> tables = new();
    int sequence;
    internal IEnumerable<OnlineRoomState> Duels => tables.Where(t=>t.duel!=null).Select(t=>t.duel);
    internal bool Busy(OnlineRoomMember p) => p.table!=null || tables.Any(t=>t.Contains(p));
    internal Table Find(int id) => tables.Find(t=>t.id==id);
    internal bool FreeBot(OnlineRoomMember p) => p.isAi && !Busy(p);
    internal bool Cancel(OnlineRoomMember p,int id=0)
    {
        lock(tables) {
            var t=tables.Find(x=>x.group==null && x.host==p && x.guest==null && (id==0 || x.id==id));
            if(t==null) return false;
            tables.Remove(t);
            p.podRevision++;
            return true;
        }
    }

    internal Table Reserve(OnlineRoomMember p,DraftTableCommand cmd,OnlineRoomMember bot=null)
    {
        lock(tables) {
            if(cmd.revision!=p.podRevision || !p.connected || !p.HasAcceptedDeck || p.reviewing || Busy(p)) return null;
            Table t=null;
            switch(cmd.action) {
                case "auto":
                    t=tables.Where(x=>x.guest==null && x.host.connected && x.host.HasAcceptedDeck)
                        .OrderBy(x=>stats[p.seat].opponents.Contains(x.host.seat)).FirstOrDefault();
                    break;
                case "join":
                    t=Find(cmd.id);
                    if(t==null || t.guest!=null || !t.host.connected || !t.host.HasAcceptedDeck) return null;
                    break;
                case "ai":
                    if(bot==null || !FreeBot(bot) || !bot.HasAcceptedDeck) return null;
                    break;
                case "create": break;
                default: return null;
            }
            if(t==null) {
                t=new Table{id=++sequence,host=p,guest=cmd.action=="ai"?bot:null};
                tables.Add(t);
            } else {
                t.guest=p;
                t.host.podRevision++;
            }
            p.podRevision++;
            return t;
        }
    }
    // Position changes never move a player's seat, credentials, picks, or results.
    private int[] order;
    private readonly Dictionary<int,int> offers = new();
    internal void AssignTables(OnlineRoomState room)
    {
        if (order != null || !room.config.GroupedDraft) return;
        order = CommanderDraft.Arrange(room.draft.Seats, s => !room.members[s].isAi, new Random());
    }
    // A swap changes both groups. Never let a message composed for the previous roster cross over.
    internal string ChatGroup(int seat) =>
        order != null && Array.IndexOf(order, seat) >= 0 ? string.Join("-", Group(seat)) : null;

    internal int[] Group(int seat)
    {
        int split = CommanderDraft.FirstTable(order.Length);
        return Array.IndexOf(order,seat)<split ? order.Take(split).ToArray() : order.Skip(split).ToArray();
    }
    internal void Withdraw(OnlineRoomState room, OnlineRoomMember p)
    {
        foreach (var offer in offers.Where(o=>o.Key==p.seat || o.Value==p.seat).ToArray()) {
            offers.Remove(offer.Key);
            room.members[offer.Key].podRevision++;
            room.members[offer.Value].podRevision++;
        }
    }
    internal bool Exchange(OnlineRoomState room, OnlineRoomMember p, DraftTableCommand cmd)
    {
        // Command dispatch, ready and admission all run on the server Unity thread.
        if (order==null || cmd.revision!=p.podRevision || !room.members.TryGetValue(cmd.id,out var other)
            || !p.connected || p.isAi || p.reviewing || Busy(p) || Group(p.seat).Contains(other.seat)) return false;
        if (cmd.action=="decline" && (offers.GetValueOrDefault(p.seat)==other.seat ||
            offers.GetValueOrDefault(other.seat)==p.seat)) { Withdraw(room,p); return true; }
        if (!other.connected || other.reviewing || Busy(other) || p.ready || other.ready && !other.isAi) return false;
        if (cmd.action=="swap") {
            if (offers.Any(o=>o.Key==p.seat || o.Value==p.seat || o.Key==other.seat || o.Value==other.seat)) return false;
            if (!other.isAi) {
                offers.Add(p.seat,other.seat);
                p.podRevision++; other.podRevision++;
                return true;
            }
        } else if (cmd.action!="accept" || offers.GetValueOrDefault(other.seat)!=p.seat) return false;
        int a=Array.IndexOf(order,p.seat), b=Array.IndexOf(order,other.seat);
        if(a<0 || b<0)return false;
        (order[a],order[b])=(order[b],order[a]);
        offers.Clear();
        // A changed roster invalidates every previous ready vote and in-flight command.
        foreach(var m in room.members.Values) { m.ready=false; m.podRevision++; }
        return true;
    }
    internal Table ReserveGroup(OnlineRoomMember[] seats,OnlineRoomState child)
    {
        lock(tables) {
            if(seats.Length is <2 or >5 || seats.Length!=child.config.PlayerCapacity || seats.Distinct().Count()!=seats.Length || seats.Any(Busy))return null;
            var t=new Table{id=++sequence,group=seats,duel=child,host=seats[0],guest=seats[1]};
            tables.Add(t);
            foreach(var p in seats) { p.ready=false; p.podRevision++; }
            return t;
        }
    }

    internal void Close(Table t,int winner,bool record)
    {
        lock(tables) {
            if(!tables.Remove(t)) return;
            if(t.group!=null) {
                for(int i=0;i<t.group.Length;i++) {
                    var p=t.group[i];
                    p.podRevision++;
                    if(!record || t.duel.members[i+1].isAi)continue;
                    int[] others=t.group.Where(x=>x!=p).Select(x=>x.seat).ToArray();
                    stats[p.seat].Record(others[0],winner<=0?0:winner==i+1?1:-1,others);
                }
                t.duel.Dispose();
                return;
            }
            if(record && t.guest!=null) {
                int outcome=winner==1?1:winner==2?-1:0;
                stats[t.host.seat].Record(t.guest.seat,outcome);
                stats[t.guest.seat].Record(t.host.seat,-outcome);
            }
            t.host.podRevision++;
            if(t.guest!=null)t.guest.podRevision++;
            t.duel?.Dispose();
        }
    }
    internal Table ForDuel(OnlineRoomState duel) => tables.Find(t=>t.duel==duel);
    internal DraftPodView View(OnlineRoomState room,OnlineRoomMember p)
    {
        var s=stats[p.seat];
        int pages=Math.Max(1,(s.results.Count+PageSize-1)/PageSize);
        int page=p.historyPage=Math.Max(0,Math.Min(p.historyPage,pages-1));
        return new DraftPodView {
            seat=p.seat, revision=p.podRevision, started=room.draft.Started, finished=room.draft.Finished,
            order=order?.ToArray(),swapFrom=offers.FirstOrDefault(x=>x.Value==p.seat).Key,
            swapTo=offers.GetValueOrDefault(p.seat),
            bots=room.members.Values.Count(FreeBot), wins=s.wins, losses=s.losses, draws=s.draws,
            page=page,pages=pages,history=s.results.Skip(page*PageSize).Take(PageSize).ToArray(),
            tables=tables.Select(x=>new DraftTableRow{id=x.id,host=x.host.seat,guest=x.guest?.seat??0,
                seats=x.group?.Select(m=>m.seat).ToArray(),playing=x.duel?.match!=null}).ToArray()
        };
    }
    public void Dispose()
    {
        foreach(var duel in Duels) duel.Dispose();
        tables.Clear();
    }
}
