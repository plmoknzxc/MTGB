#if UNITY_EDITOR
using System;
using System.Collections.Generic;

// One simulated 8-player draft. The four table numbers are permanent, but an
// opening gets a new identity each time, even if the same player reopens it.
internal sealed class DraftLobbySimulation
{
    internal readonly struct Table
    {
        public readonly int Id, Host, Guest;
        public bool Empty => Id == 0;
        public bool Open => !Empty && Guest < 0;
        public bool Full => !Empty && Guest >= 0;

        public Table(int id, int host, int guest = -1)
        {
            Id = id;
            Host = host;
            Guest = guest;
        }

        public bool Contains(int player) => !Empty && (Host == player || Guest == player);
    }

    public readonly string[] Names = { "青岚", "夜航船", "星尘", "南风", "拾光者", "一叶知秋", "冬青", "远山" };
    public readonly List<(int seat, bool won, string time)> History = new()
        { (4, true, "14:36"), (5, false, "14:20"), (1, true, "14:09") };
    public int Wins { get; private set; } = 2;
    public int Losses { get; private set; } = 1;

    // The UI reads these on the main thread. Both kinds of entry go through the
    // same critical section, modelling a single authoritative room service.
    readonly Table[] tables = new Table[4];
    readonly object gate = new();
    int nextId;
    public Table this[int slot] { get { lock (gate) return tables[slot]; } }
    public int Capacity => tables.Length;
    public int SeatOf(int player)
    {
        lock (gate) return Array.FindIndex(tables, table => table.Contains(player));
    }

    public DraftLobbySimulation() => ResetTables();

    public void ResetTables()
    {
        lock (gate)
        {
            tables[0] = new Table(++nextId, 1);
            tables[1] = new Table(++nextId, 2);
            tables[2] = new Table(++nextId, 4, 5);
            tables[3] = default;
        }
    }

    public bool Create(int player)
    {
        lock (gate)
        {
            if (!Available(player)) return false;
            int slot = Array.FindIndex(tables, table => table.Empty);
            if (slot < 0) return false;
            tables[slot] = new Table(++nextId, player);
            return true;
        }
    }

    bool Available(int player) => player >= 0 && player < Names.Length && SeatOf(player) < 0;

    public bool Join(int player, int id)
    {
        lock (gate)
        {
            if (!Available(player)) return false;
            int slot = Array.FindIndex(tables, table => table.Id == id && table.Open);
            if (slot < 0) return false;
            tables[slot] = new Table(id, tables[slot].Host, player);
            return true;
        }
    }

    public bool Match(int player)
    {
        lock (gate)
        {
            if (!Available(player)) return false;
            int best = -1, rank = -1;
            foreach (var table in tables)
            {
                if (!table.Open) continue;
                int last = player == 0 ? History.FindIndex(item => item.seat == table.Host) : -1;
                int priority = last < 0 ? int.MaxValue : last;
                if (priority <= rank) continue;
                best = table.Id;
                rank = priority;
            }
            return best < 0 ? Create(player) : Join(player, best);
        }
    }

    public bool Cancel(int player, int id)
    {
        lock (gate)
        {
            int slot = SeatOf(player);
            if (slot < 0 || tables[slot].Id != id || !tables[slot].Open) return false;
            tables[slot] = default;
            return true;
        }
    }

    public void Finish(int id, bool won)
    {
        lock (gate)
        {
            int slot = SeatOf(0);
            if (slot < 0 || tables[slot].Id != id || !tables[slot].Full) return;
            var battle = tables[slot];
            int opponent = battle.Host == 0 ? battle.Guest : battle.Host;
            if (won) Wins++; else Losses++;
            History.Insert(0, (opponent, won, DateTime.Now.ToString("HH:mm")));
            tables[slot] = default;
        }
    }
}
#endif
