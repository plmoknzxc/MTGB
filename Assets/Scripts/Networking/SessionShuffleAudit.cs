using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Threading.Tasks;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

// Authority only. Private worker records never enter the view, network or replay queues.
// Drain bursts on a background task; no extra thread or timer per idle room.
internal sealed class SessionShuffleAudit
{
    const int MaxQueued = 256, MaxCharacters = 2 * 1024 * 1024, MaxRecords = 100000;
    const long MaxBytes = 32 * 1024 * 1024, HistoryBudget = 512L * 1024 * 1024;
    static readonly object Rotation = new object();
    readonly object gate = new object();
    readonly Queue<string> pending = new Queue<string>();
    readonly string destination;
    readonly string opening;
    readonly HashSet<int> outstanding = new HashSet<int>();
    int queued, records;
    long bytes;
    bool draining, closed, ready, finished;
    volatile bool overflow;
    SHA256 digest;
    GZipStream output;
    Task writer = Task.CompletedTask;
    string problem;

    internal SessionShuffleAudit(string path, string start)
    {
        destination = path;
        opening = start;
    }

    internal void Accept(string line)
    {
        lock (gate)
        {
            if (closed || overflow) return;
            if (line == "overflow" || pending.Count >= MaxQueued || line.Length > MaxCharacters - queued)
            {
                overflow = true;
                return;
            }
            pending.Enqueue(line);
            queued += line.Length;
            if (draining) return;
            draining = true;
            writer = Task.Run(Drain);
        }
    }

    void Drain()
    {
        try
        {
            for (;;)
            {
                string next;
                lock (gate)
                {
                    if (pending.Count == 0) break;
                    next = pending.Dequeue();
                    queued -= next.Length;
                }
                if (problem != null) continue;
                if (next == "ready") Begin();
                else if (!ready || finished) problem = "unexpected-record";
                else if (next == "ended") finished = true;
                else
                {
                    var row = JObject.Parse(next);
                    int seq = (int)row["seq"];
                    if (seq != records + 1) throw new InvalidDataException("sequence");
                    if (row["beforeSeq"] == null) outstanding.Add(seq);
                    else if (!outstanding.Remove((int)row["beforeSeq"])) throw new InvalidDataException("pair");
                    Append(next);
                }
            }
            output?.Flush();
        }
        catch (Exception e) { problem = e.GetType().Name; }
        finally
        {
            lock (gate)
            {
                draining = pending.Count != 0;
                if (draining) writer = Task.Run(Drain);
            }
        }
    }

    void Begin()
    {
        if (ready) throw new InvalidDataException("duplicate-start");
        string directory = Path.GetDirectoryName(destination);
        Directory.CreateDirectory(directory);
        Rotate(directory);
        Status("writing", false);
        digest = SHA256.Create();
        output = new GZipStream(new FileStream(destination + ".partial", FileMode.CreateNew, FileAccess.Write, FileShare.Read),
            CompressionLevel.Fastest);
        var start = JObject.Parse(opening);
        start.Remove("shuffleAuditFile");
        start["type"] = "start";
        start["seq"] = 1;
        start["engine"] = "SA";
        bool physical = start["sessionOptions"]?.Value<bool>("physicalShuffle") == true;
        bool saved = start.Value<bool>("noShuffle");
        start["shuffleAlgorithm"] = saved ? "preserve-order" : physical ? "physical-pile10-mash3-cut-v2" : "sa-fisher-yates";
        start["shufflePasses"] = saved ? 0 : physical ? 3 : 1;
        start["shufflePiles"] = physical && !saved ? 10 : 0;
        start["shuffleMaxPacket"] = physical && !saved ? 3 : 0;
        start["shuffleCuts"] = physical && !saved ? 1 : 0;
        Append(start.ToString(Formatting.None));
        ready = true;
    }

    void Append(string line)
    {
        var data = Encoding.UTF8.GetBytes(line + "\n");
        if (records >= MaxRecords || bytes + data.Length > MaxBytes)
        {
            problem = "size-limit";
            overflow = true;
            return;
        }
        output.Write(data, 0, data.Length);
        digest.TransformBlock(data, 0, data.Length, data, 0);
        records++;
        bytes += data.Length;
    }

    // StopWorker calls this only on its shutdown task, once stdout has been drained.
    internal void Complete(bool exited)
    {
        lock (gate)
        {
            if (closed) return;
            closed = true;
        }
        try
        {
            for (;;)
            {
                Task wait;
                lock (gate) { if (!draining) break; wait = writer; }
                wait.GetAwaiter().GetResult();
            }
            if (!ready && problem == null) return;
            if (problem == null && (overflow || !exited || outstanding.Count != 0))
                problem = overflow ? "overflow" : !exited ? "terminated" : "unfinished-operation";
            if (output != null && ready)
            {
                digest.TransformFinalBlock(Array.Empty<byte>(), 0, 0);
                string sha = BitConverter.ToString(digest.Hash).Replace("-", "").ToLowerInvariant();
                string end = JsonConvert.SerializeObject(new {
                    type = "end", records, recordsSHA256 = sha, complete = problem == null, gameFinished = finished,
                    reason = problem ?? (finished ? "finished" : "shutdown")
                });
                byte[] tail = Encoding.UTF8.GetBytes(end + "\n");
                output.Write(tail, 0, tail.Length);
                output.Dispose();
                output = null;
                if (problem == null) File.Move(destination + ".partial", destination);
            }
            Status(problem ?? "closed", problem == null);
        }
        catch (Exception e)
        {
            problem = e.GetType().Name;
            try { Status(problem, false); } catch (Exception) { }
        }
        finally
        {
            try { output?.Dispose(); } catch (IOException) { }
            digest?.Dispose();
            if (problem != null) UnityEngine.Debug.LogWarning("洗牌记录未完整保存。" + problem);
        }
    }

    void Status(string state, bool complete)
        => File.WriteAllText(destination + ".status.json",
            JsonConvert.SerializeObject(new { engine = "SA", state, complete, records, gameFinished = finished }), new UTF8Encoding(false));

    // This isolated directory contains only SA audit streams. No player replays live here.
    static void Rotate(string directory)
    {
        lock (Rotation)
        {
            try
            {
                var root = new DirectoryInfo(directory);
                if ((root.Attributes & FileAttributes.ReparsePoint) != 0) return;
                long used = 0;
                var cutoff = DateTime.UtcNow.AddDays(-30);
                foreach (var item in root.GetFiles("*.jsonl.gz*").OrderByDescending(f => f.LastWriteTimeUtc))
                {
                    string name = item.Name;
                    if (name.Length < 32 || !Guid.TryParseExact(name.Substring(0, 32), "N", out _) ||
                        (item.Attributes & FileAttributes.ReparsePoint) != 0) continue;
                    string ext = name.Substring(32);
                    if (ext != ".jsonl.gz" && ext != ".jsonl.gz.partial") continue;
                    if (item.LastWriteTimeUtc >= cutoff && (ext.EndsWith(".partial", StringComparison.Ordinal) ||
                        (used += item.Length) <= HistoryBudget)) continue;
                    item.Delete();
                    File.Delete(Path.Combine(directory, name.Substring(0,32) + ".jsonl.gz.status.json"));
                }
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }
}
