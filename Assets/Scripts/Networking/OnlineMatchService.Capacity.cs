using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;

// Linux cgroup v2 accounts for Unity, the catalog host and all matches together.
// Keep a separate machine-wide reserve for services outside our cgroup.
internal sealed class MatchCapacity
{
    const long MiB = 1024 * 1024;
    private readonly string group;
    private readonly string proc;
    private double sampleTime = -1;
    private long cpuMicros;
    private double busySeconds;

    public MatchCapacity(string proc = "/proc", string root = "/sys/fs/cgroup")
    {
        this.proc = proc;
        var path = Read(Path.Combine(proc,"self/cgroup")).FirstOrDefault(line => line.StartsWith("0::"));
        if (path != null && !path.Contains(".."))
            group = Path.Combine(root, path.Substring(3).TrimStart('/'));
    }

    private static string[] Read(string file)
    {
        try { return File.ReadAllLines(file); }
        catch (IOException) { return Array.Empty<string>(); }
        catch (UnauthorizedAccessException) { return Array.Empty<string>(); }
    }

    private static long Number(string value, long fallback = -1) =>
        long.TryParse(value, out long n) && n >= 0 ? n : fallback;

    private long Value(string file, long fallback = -1) =>
        group == null ? fallback : Number(Read(Path.Combine(group,file)).FirstOrDefault(),fallback);

    private static long Field(string file, string name)
    {
        foreach (string line in Read(file))
            if (line.StartsWith(name + " ", StringComparison.Ordinal))
                return Number(line.Substring(name.Length).Trim().Split(' ')[0]);
        return -1;
    }

    public bool Allows(double now, int live, bool cold)
    {
        // Reserve transient allocations for the new table and some growth in every live one.
        long need = 48 + (cold ? 96 : 0) + 8L * live;
        long available = Field(Path.Combine(proc,"meminfo"),"MemAvailable:");
        if (available <= 0 || available / 1024 < 192 + need) return false;
        if (group == null) return false;
        long used = Value("memory.current");
        long high = Math.Min(Value("memory.high",long.MaxValue),Value("memory.max",long.MaxValue));
        if (used < 0 || (high - used) / MiB < need) return false;
        if (Value("pids.max",long.MaxValue) - Value("pids.current",0) < 12) return false;

        SampleCpu(now);
        return busySeconds < 1;
    }

    // Retain the recent load even when there is no queue. Otherwise the
    // first request after a busy period always sees an empty CPU sample.
    internal void SampleCpu(double now)
    {
        if (group == null || (sampleTime >= 0 && now - sampleTime < .3)) return;
        var limit = Read(Path.Combine(group,"cpu.max")).FirstOrDefault()?.Split(' ');
        long usage = Field(Path.Combine(group,"cpu.stat"), "usage_usec");
        if (usage >= 0 && cpuMicros >= 0 && sampleTime >= 0 && now > sampleTime && now - sampleTime < 2 &&
            usage >= cpuMicros && limit?.Length == 2 && Number(limit[0]) > 0 && Number(limit[1]) > 0)
        {
            double fraction = (usage-cpuMicros) / ((now-sampleTime)*1000000.0) * Number(limit[1])/Number(limit[0]);
            busySeconds = fraction >= .9 ? busySeconds + now-sampleTime : 0;
        }
        else busySeconds = 0;
        cpuMicros = usage;
        sampleTime = now;
    }
}

public sealed partial class OnlineMatchService
{
    private sealed class PendingStart
    {
        internal OnlineRoomState room;
        internal int first;
        internal double since;
        internal OnlineRoomMember[] players;
        internal DeckDefinition[] decks;
        internal bool notified;
    }

    private readonly List<PendingStart> starts = new();
    private MatchCapacity capacity;
    private double nextAdmission;
#if UNITY_EDITOR
    // Reproduce the dedicated host's admission timeout in a loopback test.
    internal bool validationExpireNextStart;
#endif

    private void BeginRoomGame(OnlineRoomState room, int firstPlayerSeat)
    {
        bool queue=HasArgument("-mtgb-server") && OnlineClientProfileStore.ReadArgument("-max-matches")=="auto";
        double since=Time.realtimeSinceStartupAsDouble;
#if UNITY_EDITOR
        if(validationLoopback && validationExpireNextStart) {
            validationExpireNextStart=false;
            queue=true;
            since-=61;
        }
#endif
        if (!queue)
        {
            LaunchRoomGame(room,firstPlayerSeat);
            return;
        }
        if (starts.Any(p => p.room == room)) return;
        var players = room.members.Values.Where(m=>!m.IsSpectator).ToArray();
        if (starts.Count == 0) nextAdmission = 0;
        starts.Add(new PendingStart {
            room=room, first=firstPlayerSeat, since=since,
            players=players, decks=players.Select(m=>m.deck).ToArray()
        });
    }

    private void CancelStart(OnlineRoomState room) => starts.RemoveAll(p => p.room == room);

    private void AdmissionNotice(OnlineRoomState room,string message)
    {
        foreach (var member in room.members.Values.Where(m=>m.connected && !m.isAi && !m.IsSpectator))
            Send(member.clientId, OnlineProtocol.Error, new OnlineErrorMessage { code="match-capacity", message=message });
    }

    private void AdmitMatches(double now)
    {
        if (now < nextAdmission) return;
        if (starts.Count == 0)
        {
            if (capacity != null)
            {
                nextAdmission = now + .35;
                capacity.SampleCpu(now);
            }
            return;
        }
        nextAdmission = now + .35;
        var rooms = SessionRooms().ToArray();
        int live = rooms.Count(r=>r.match!=null);
        capacity ??= new MatchCapacity();
        bool free = capacity.Allows(now,live,live==0) &&
                    !rooms.Any(r=>r.match!=null && !r.match.Ready);
        foreach (var ticket in starts.ToArray())
        {
            var room=ticket.room;
            if (!rooms.Contains(room) || room.match!=null) { starts.Remove(ticket); continue; }
            bool valid = ticket.players.Select((p,i)=>room.members.TryGetValue(p.seat,out var current)
                && current==p && p.connected && p.ready && p.deck==ticket.decks[i]).All(ok=>ok);
            if (!valid || now-ticket.since>=60)
            {
                starts.Remove(ticket);
                AdmissionNotice(room,valid ? "服务器繁忙，已退出等待，请稍后再试。" : "准备状态改变，已取消等待。");
                // Closing a draft table disposes its members. Notify them first.
                if (room.draftParent!=null && !room.series.betweenGames) CloseDraftTable(room,false);
                continue;
            }
            if (!free)
            {
                if (!ticket.notified && now-ticket.since>=2)
                {
                    AdmissionNotice(room,"正在等待服务器资源，空闲后将自动开始对局。");
                    ticket.notified=true;
                }
                continue;
            }
            starts.Remove(ticket);
            if (CanStartRoomMatch(room,room.hostSeat,out string error))
            {
                LaunchRoomGame(room,ticket.first);
                free=false;
            }
            else
            {
                AdmissionNotice(room,error);
                if (room.draftParent!=null && !room.series.betweenGames) CloseDraftTable(room,false);
            }
        }
    }
}
