using System;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using Newtonsoft.Json.Linq;

internal sealed partial class ClientReleaseUpdate
{
    // The pinned server chooses locations only. Hashes and lengths come from the
    // original release / art catalogs; a mirror never gets to supply its own hash.
    const string RoutePath = "routes/v1/";
    static readonly Lazy<HttpClient> Direct = new Lazy<HttpClient>(() =>
        new HttpClient(new HttpClientHandler { AllowAutoRedirect = false, UseCookies = false }));

    static readonly Lazy<HttpClient> Redirecting = new Lazy<HttpClient>(() =>
        new HttpClient(new HttpClientHandler { UseCookies = false }));

    sealed class Source
    {
        internal readonly string Id, Name, Url;
        internal Source(string id, string url)
        {
            Id = id;
            Name = id == "github" ? "GitHub" : id == "r2" ? "R2" : id;
            Url = url;
        }
        internal HttpClient ClientForSource() => Id == "github" ? Redirecting.Value : Direct.Value;
    }

    sealed partial class Transfer
    {
        readonly long Size;
        readonly string Digest;
        readonly Source[] sources;
        readonly bool race;
        readonly int slowRate, checkMillis;
        readonly double switchRatio;

        Transfer(long size, string digest, Source[] items, bool race, int slowKiBps,
            int checkSeconds, int switchPercent)
        {
            Size = size;
            Digest = digest;
            sources = items;
            this.race = race;
            slowRate = slowKiBps * 1024;
            checkMillis = checkSeconds * 1000;
            switchRatio = 1 + switchPercent / 100d;
        }

        static int Number(JObject policy, string field, int min, int max)
        {
            var value = policy[field];
            if (value?.Type != JTokenType.Integer || !int.TryParse(value.ToString(), out int i) || i < min || i > max)
                throw new InvalidDataException("下载策略参数无效。");
            return i;
        }

        static Source ParseSource(JToken row, bool artwork)
        {
            var obj = row as JObject;
            if (obj?["id"]?.Type != JTokenType.String) throw new InvalidDataException();
            string id = (string)obj["id"];
            if (!Regex.IsMatch(id, @"\A[a-z][a-z0-9-]{0,23}\z")) throw new InvalidDataException();
            if (id == "server" || (artwork && id == "github")) throw new InvalidDataException();
            if (obj["url"]?.Type != JTokenType.String) throw new InvalidDataException();
            string url = (string)obj["url"];
            if (string.IsNullOrEmpty(url) || url.Length > 4096 || url.Any(char.IsControl) ||
                !Uri.TryCreate(url, UriKind.Absolute, out var uri) || uri.Scheme != Uri.UriSchemeHttps ||
                !uri.IsDefaultPort || uri.HostNameType != UriHostNameType.Dns || uri.IsLoopback ||
                (id == "github" && uri.Host != "github.com") ||
                !uri.Host.Contains(".") || uri.UserInfo.Length != 0 || uri.Fragment.Length != 0)
                throw new InvalidDataException("下载地址无效。");
            return new Source(id, url);
        }

        static async Task<JObject> ReadPolicy(string path, HttpClient transport, CancellationToken token)
        {
            using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
            timeout.CancelAfter(3500);
            using var response = await (transport ?? Mirror.Value).GetAsync(MirrorRoot + RoutePath + path,
                HttpCompletionOption.ResponseHeadersRead, timeout.Token).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();
            const int max = 32768;
            if (response.Content.Headers.ContentLength > max) throw new InvalidDataException();
            using var stream = await response.Content.ReadAsStreamAsync().ConfigureAwait(false);
            using var cancel = timeout.Token.Register(stream.Dispose);
            var buffer = new byte[max + 1];
            int total = 0;
            while (total <= max)
            {
                int n = await stream.ReadAsync(buffer, total, buffer.Length - total, timeout.Token).ConfigureAwait(false);
                if (n == 0) return JObject.Parse(Encoding.UTF8.GetString(buffer, 0, total));
                total += n;
            }
            throw new InvalidDataException();
        }

        internal static async Task<Transfer> Resolve(string path, long size, string digest,
            HttpClient transport, CancellationToken token)
        {
            token.ThrowIfCancellationRequested();
            try
            {
                var p = await ReadPolicy(path, transport, token).ConfigureAwait(false);
                if (Number(p, "v", 1, 1) != 1 || p["path"]?.Type != JTokenType.String || (string)p["path"] != path || p["race"]?.Type != JTokenType.Boolean ||
                    !(p["sources"] is JArray rows) || rows.Count < 1 || rows.Count > 6)
                    throw new InvalidDataException();
                bool artwork = path.StartsWith("art/", StringComparison.Ordinal);
                var items = rows.Select(row => ParseSource(row, artwork)).ToArray();
                if (items.Select(s => s.Id).Distinct().Count() != items.Length) throw new InvalidDataException();
                return new Transfer(size, digest, items, (bool)p["race"], Number(p,"slowKiBps",0,65536),
                    Number(p,"checkSeconds",1,60), Number(p,"switchPercent",0,300));
            }
            catch (Exception e) when (IsRemoteFailure(e) || e is IOException || e is OperationCanceledException ||
                e is ObjectDisposedException || e is ArgumentException || e is InvalidCastException || e is FormatException)
            {
                token.ThrowIfCancellationRequested();
                throw new HttpRequestException("无法获取可用的下载线路，请稍后重试。");
            }
        }
    }

    internal static async Task DownloadArtwork(string id, Stream output, long size, Action<long> report,
        CancellationToken token, HttpClient transport = null)
    {
        if (!Regex.IsMatch(id ?? "", @"\A[a-f0-9]{64}\z")) throw new ArgumentException(nameof(id));
        var plan = await Transfer.Resolve("art/" + id + ".zip", size, "sha256:" + id, transport, token)
            .ConfigureAwait(false);
        await plan.Download(output, null, null, token, transport, size > InitialSampleBytes, report).ConfigureAwait(false);
    }
}
