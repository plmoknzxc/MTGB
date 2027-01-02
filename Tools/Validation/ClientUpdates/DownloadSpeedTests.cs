using System.IO.Compression;
using System.Net;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using Newtonsoft.Json.Linq;

internal static class DownloadSpeedTests
{
    // Exercise the actual updater and extraction with continuous traffic, never a live release.
    enum Scenario { Fast, Slow, SlowLater, Recover, MirrorFirst, SlowerBackup, Missing, WrongRange, NoRange, Corrupt, Cancel, Broken, BrokenNoRange }

    sealed class Log : IProgress<string>
    {
        public readonly List<string> Lines = new();
        public void Report(string text) => Lines.Add(text);
        public bool Has(string text) => Lines.Any(line => line.Contains(text));
    }

    sealed class Throttled(byte[] data, int start, int chunk, int delay) :
        MemoryStream(data, start, data.Length - start, false)
    {
        public int Sent;
        public int FailAt = int.MaxValue;
        public bool Closed;
        public Func<bool> SpeedUp;
        public override async Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken token)
        {
            if (Sent >= FailAt) throw new IOException("disconnected");
            await Task.Delay(SpeedUp?.Invoke() == true ? 20 : delay, token);
            int n = Read(buffer, offset, Math.Min(count, chunk));
            Sent += n;
            return n;
        }
        protected override void Dispose(bool disposing) { Closed = true; base.Dispose(disposing); }
    }

    sealed class Origins(byte[] data, Scenario scenario, CancellationTokenSource cancel) : HttpMessageHandler
    {
        public readonly List<string> Hosts = new();
        public Throttled Original, Backup, Resume;
        public long? Offset;

        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage req, CancellationToken token)
        {
            token.ThrowIfCancellationRequested();
            const string prefix="/updates/routes/v1/";
            if (req.RequestUri!.AbsolutePath.StartsWith(prefix)){
                var order=scenario==Scenario.MirrorFirst ? new[]{"r2","github"} : new[]{"github","r2"};
                var p=DownloadRouteTests.Policy(req.RequestUri.AbsolutePath.Substring(prefix.Length),order);
                p["race"]=true;p["slowKiBps"]=512;p["checkSeconds"]=3;p["switchPercent"]=40;
                return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK){Content=new StringContent(p.ToString())});
            }
            Hosts.Add(req.RequestUri!.Host);
            long? range = req.Headers.Range?.Ranges.Single().From;
            if (range.HasValue) Offset = range;
            bool backup = Hosts.Count == 2;
            if (scenario == Scenario.Missing && req.RequestUri.Host != "github.com")
                throw new HttpRequestException("Mirror unavailable");
            bool ignoreRange = scenario is Scenario.NoRange or Scenario.BrokenNoRange;
            int start = range.HasValue && !ignoreRange ? checked((int)range.Value) : 0;
            var bytes = data;
            if (range.HasValue && scenario == Scenario.Corrupt)
            {
                bytes = data.ToArray();
                bytes[^1] ^= 1;
            }
            var status = start > 0 ? HttpStatusCode.PartialContent : HttpStatusCode.OK;
            Throttled stream;
            if (Hosts.Count == 1)
            {
                int delay = scenario switch {
                    Scenario.Fast or Scenario.Broken or Scenario.BrokenNoRange => 2,
                    Scenario.SlowLater => 200,
                    Scenario.Cancel => 10000,
                    _ => 100
                };
                Original = stream = new Throttled(bytes, 0, 16384, delay);
                if (scenario == Scenario.SlowLater) Original.SpeedUp = () => Original.Sent < 320 * 1024;
                if (scenario == Scenario.Recover) Original.SpeedUp = () => Resume != null;
                if (scenario is Scenario.Broken or Scenario.BrokenNoRange) Original.FailAt = 288 * 1024;
            }
            else if (backup)
            {
                int delay = scenario is Scenario.Slow or Scenario.MirrorFirst ? 12 : 10000;
                Backup = stream = new Throttled(bytes, 0, 16384, delay);
                if (scenario == Scenario.Cancel) cancel.CancelAfter(60);
            }
            else
            {
                int delay = scenario == Scenario.SlowerBackup ? 240 : 16;
                Resume = stream = new Throttled(bytes, start, 16384, delay);
            }
            var response = new HttpResponseMessage(status) { Content = new StreamContent(stream) };
            if (start > 0)
                response.Content.Headers.ContentRange = new ContentRangeHeaderValue(
                    start + (scenario == Scenario.WrongRange ? 1 : 0), bytes.Length - 1, bytes.Length);
            return Task.FromResult(response);
        }
    }

    internal static async Task Run(string work, string[] roots, byte[] fixture)
    {
        using var stream = new MemoryStream();
        stream.Write(fixture);
        var random = new byte[1440 * 1024];
        new Random(111).NextBytes(random);
        using (var archive = new ZipArchive(stream, ZipArchiveMode.Update, true))
        using (var entry = archive.CreateEntry("MTGB_Data/sample.bin", CompressionLevel.NoCompression).Open())
            entry.Write(random);
        var data = stream.ToArray();
        var releases = new JArray(new JObject {
            ["tag_name"]="v2.10.0", ["draft"]=false, ["prerelease"]=false,
            ["assets"]=new JArray(new JObject {
                ["name"]=ClientReleaseUpdate.AssetName, ["state"]="uploaded", ["size"]=data.Length,
                ["digest"]="sha256:"+Convert.ToHexString(SHA256.HashData(data))
            })
        });
        await Task.WhenAll(Enum.GetValues<Scenario>().Select(Test));

        async Task Test(Scenario scenario)
        {
            void Require(bool ok, string detail)
            {
                if (!ok) throw new Exception(scenario + ": " + detail);
            }
            string stage = Directory.CreateDirectory(Path.Combine(work, "speed-" + scenario)).FullName;
            var log = new Log();
            using var cancel = new CancellationTokenSource();
            var origins = new Origins(data, scenario, cancel);
            using var http = new HttpClient(origins);
            bool mirrorFirst = scenario == Scenario.MirrorFirst;
            var update = ClientReleaseUpdate.Plan(releases, new Version("2.0.0"));
            try
            {
                await update.PrepareAsync(stage, roots, log, cancel.Token, http);
                Require(scenario is not (Scenario.Cancel or Scenario.Corrupt or Scenario.BrokenNoRange), "unexpected success");
                Require(File.ReadAllBytes(Path.Combine(stage, "payload", "MTGB_Data", "sample.bin")).SequenceEqual(random),
                    "payload differs");
            }
            catch (OperationCanceledException) when (scenario == Scenario.Cancel && cancel.IsCancellationRequested)
            {
                Require(!Directory.Exists(Path.Combine(stage,"payload")), "extracted on cancellation");
            }
            catch (InvalidDataException ex) when (scenario is Scenario.Corrupt or Scenario.BrokenNoRange)
            {
                Require(ex.Message.Contains(scenario == Scenario.Corrupt ? "校验失败" : "不支持续传"), "wrong error");
                Require(!Directory.Exists(Path.Combine(stage,"payload")), "extracted unverified bytes");
                if (scenario == Scenario.BrokenNoRange)
                    Require(new FileInfo(Path.Combine(stage,"client.zip")).Length == origins.Original.Sent, "discarded partial file");
            }
            Require(log.Has("正在测速"), "did not probe at startup");
            Require(origins.Hosts[0] == (mirrorFirst ? "r2.example.test" : "github.com"), "wrong initial origin");
            Require(origins.Hosts[1] != origins.Hosts[0], "did not compare both origins");
            Require(origins.Original.Closed && (origins.Backup == null || origins.Backup.Closed)
                && (origins.Resume == null || origins.Resume.Closed), "leaked stream");
            if (scenario != Scenario.Cancel) Require(log.Has("iB/s"), "missing transfer speed");
            bool alternateWins = scenario is Scenario.Slow or Scenario.MirrorFirst;
            bool resume = scenario is Scenario.SlowLater or Scenario.Recover or Scenario.SlowerBackup or Scenario.WrongRange or Scenario.Missing
                or Scenario.NoRange or Scenario.Corrupt or Scenario.Broken or Scenario.BrokenNoRange;
            Require(origins.Hosts.Count == (resume ? 3 : 2), "wrong request count or unsolicited restart");
            if (alternateWins)
            {
                Require(origins.Original.Sent <= 128 * 1024 && origins.Backup.Sent == data.Length,
                    "startup winner did not reuse the sampled stream");
                Require(log.Has("已选择" + (mirrorFirst ? "GitHub" : "R2")), "preferred slow connection won");
            }
            else if (scenario != Scenario.Cancel)
            {
                Require(log.Has("已选择" + (mirrorFirst ? "R2" : "GitHub")), "wrong startup choice");
                Require(origins.Backup == null || origins.Backup.Sent <= 128 * 1024, "excess startup traffic");
            }
            if (resume)
            {
                Require(origins.Offset > 0 && origins.Hosts[2] == origins.Hosts[1], "missing range request");
                if (scenario is Scenario.SlowLater or Scenario.Corrupt)
                    Require(log.Has("已保留下载进度") && origins.Original.Sent > origins.Offset &&
                        origins.Original.Sent < data.Length && origins.Resume.Sent == data.Length - origins.Offset,
                        "probe interrupted the current download or lost progress");
                if (scenario is Scenario.Broken or Scenario.BrokenNoRange)
                    Require(origins.Offset == origins.Original.Sent && log.Has("正在续传"), "wrong failover offset");
                if (scenario == Scenario.Broken)
                    Require(origins.Resume.Sent + origins.Original.Sent == data.Length, "restarted after interruption");
                if (scenario is Scenario.WrongRange or Scenario.NoRange or Scenario.BrokenNoRange)
                    Require(origins.Resume.Sent == 0, "read an unusable response");
                if (scenario is Scenario.SlowerBackup or Scenario.NoRange or Scenario.WrongRange or Scenario.Recover or Scenario.Missing)
                    Require(!log.Has("已切换至") && origins.Original.Sent == data.Length, "abandoned usable connection");
            }
            Console.WriteLine("PASS update transfer " + scenario);
        }
    }
}
