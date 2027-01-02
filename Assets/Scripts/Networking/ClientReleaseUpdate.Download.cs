using System;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Threading;
using System.Threading.Tasks;

internal sealed partial class ClientReleaseUpdate
{
    const int InitialSampleBytes = 128 * 1024;
    const int ProbeBytes = 256 * 1024;

    static string Speed(double bytesPerSecond) => bytesPerSecond >= 1048576
        ? $"{bytesPerSecond / 1048576:F1} MiB/s" : $"{bytesPerSecond / 1024:F1} KiB/s";

    // A successful probe becomes the download itself. Only the active reader writes to the ZIP.
    sealed class PackageStream : IDisposable
    {
        readonly HttpResponseMessage response;
        readonly Stream input;
        readonly CancellationTokenSource timeout;
        readonly CancellationTokenRegistration abort;
        internal readonly long Start;
        internal byte[] Sample;
        internal int Count;
        internal double Rate;

        internal PackageStream(HttpResponseMessage response, Stream input, long start, CancellationToken token)
        {
            this.response = response;
            this.input = input;
            Start = start;
            timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
            abort = timeout.Token.Register(input.Dispose);
        }

        internal async Task<int> Read(byte[] buffer, int at, int milliseconds)
        {
            timeout.CancelAfter(milliseconds);
            try
            {
                return await input.ReadAsync(buffer, at, buffer.Length - at, timeout.Token).ConfigureAwait(false);
            }
            catch (Exception ex) when (timeout.IsCancellationRequested || ex is OperationCanceledException)
            {
                throw new TimeoutException("下载连接超时。", ex);
            }
            catch (IOException ex) { throw new HttpRequestException("下载连接中断。", ex); }
            finally { timeout.CancelAfter(Timeout.Infinite); }
        }

        public void Dispose()
        {
            abort.Dispose();
            timeout.Dispose();
            response.Dispose();
        }
    }

    sealed partial class Transfer
    {
        async Task<PackageStream> OpenPackage(int index, long offset, HttpClient transport, CancellationToken token)
        {
            var source = sources[index];
            using var request = new HttpRequestMessage(HttpMethod.Get, source.Url);
            request.Headers.UserAgent.ParseAdd("MTGB-Updater/2");
            if (offset > 0) request.Headers.Range = new RangeHeaderValue(offset, null);
            using var headers = CancellationTokenSource.CreateLinkedTokenSource(token);
            headers.CancelAfter(offset == 0 ? 10000 : 3500);
            var client = transport ?? source.ClientForSource();
            var response = await client.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, headers.Token).ConfigureAwait(false);
            try
            {
                response.EnsureSuccessStatusCode();
                var content = response.Content.Headers;
                if (response.StatusCode == HttpStatusCode.PartialContent)
                {
                    var range = content.ContentRange;
                    if (range == null || !string.Equals(range.Unit, "bytes", StringComparison.OrdinalIgnoreCase) ||
                        range.From != offset || range.To != Size - 1 || range.Length != Size)
                        throw new InvalidDataException("更新包续传范围不匹配。");
                }
                else if (offset > 0) throw new InvalidDataException("备用源不支持续传，不能接着下载。");
                else if (response.StatusCode != HttpStatusCode.OK) throw new InvalidDataException("更新包响应异常。");
                if (content.ContentLength.HasValue && content.ContentLength.Value != Size - offset)
                    throw new InvalidDataException("更新包大小不匹配。");
                var input = await response.Content.ReadAsStreamAsync().ConfigureAwait(false);
                return new PackageStream(response, input, offset, token);
            }
            catch { response.Dispose(); throw; }
        }

        async Task<PackageStream> Probe(int index, long offset, HttpClient transport, CancellationToken token)
        {
            PackageStream trial = null;
            try
            {
                trial = await OpenPackage(index, offset, transport, token).ConfigureAwait(false);
                trial.Sample = new byte[(int)Math.Min(offset == 0 ? InitialSampleBytes : ProbeBytes, Size - trial.Start)];
                // The handshake is already paid for while the original transfer keeps running.
                var clock = Stopwatch.StartNew();
                do
                {
                    int read = await trial.Read(trial.Sample, trial.Count, 3000).ConfigureAwait(false);
                    if (read == 0) return null;
                    trial.Count += read;
                } while (trial.Count < trial.Sample.Length && clock.ElapsedMilliseconds < 1500);
                trial.Rate = trial.Count * 1000d / Math.Max(1, clock.ElapsedMilliseconds);
                var ready = trial;
                trial = null;
                return ready;
            }
            catch (Exception ex) when (IsRemoteFailure(ex) || ex is IOException || ex is OperationCanceledException)
            {
                return null; // The current download remains usable when the other origin is offline.
            }
            finally { trial?.Dispose(); }
        }

        // Race the real GETs. Once a sample is ready the other origin gets only a short grace
        // period, so a blocked GitHub connection cannot hold up a working mirror.
        async Task<(PackageStream stream, int index)> SelectInitialSource(int preferred, int backup, HttpClient transport,
            CancellationTokenSource first, CancellationTokenSource second)
        {
            var a = Probe(preferred, 0, transport, first.Token);
            var b = Probe(backup, 0, transport, second.Token);
            var ready = await Task.WhenAny(a, b).ConfigureAwait(false);
            if (await ready.ConfigureAwait(false) != null)
            {
                var pending = ready == a ? b : a;
                if (!pending.IsCompleted && await Task.WhenAny(pending, Task.Delay(350)).ConfigureAwait(false) != pending)
                    (ready == a ? second : first).Cancel();
            }
            var left = await a.ConfigureAwait(false);
            var right = await b.ConfigureAwait(false);
            if (first.IsCancellationRequested) { left?.Dispose(); left = null; }
            if (second.IsCancellationRequested) { right?.Dispose(); right = null; }
            if (right != null && (left == null || right.Rate > left.Rate))
            {
                left?.Dispose();
                return (right, backup);
            }
            right?.Dispose();
            return (left, preferred);
        }

        internal async Task<string> Download(Stream file, string preferred, IProgress<string> progress,
            CancellationToken token, HttpClient transport, bool measure, Action<long> report)
        {
            // Race at most two origins. The remaining sources are ordered failovers.
            int currentIndex = race ? Math.Max(0, Array.FindIndex(sources, s => s.Id == preferred)) : 0;
            var failed = new bool[sources.Length];
            int Backup()
            {
                for (int i = 0; i < sources.Length; i++)
                    if (i != currentIndex && !failed[i]) return i;
                return -1;
            }
            using var sha = SHA256.Create();
            var buffer = new byte[131072];
            long received = 0;
            async Task Append(byte[] data, int from, int count)
            {
                if (count > Size - received) throw new InvalidDataException("更新包超过发布大小。");
                sha.TransformBlock(data, from, count, data, from);
                await file.WriteAsync(data, from, count, token).ConfigureAwait(false);
                received += count;
                report?.Invoke(received);
            }

            for (int attempt = 0; ; attempt++)
            {
                token.ThrowIfCancellationRequested();
                PackageStream active = null;
                Task<PackageStream> probe = null;
                using var stop = CancellationTokenSource.CreateLinkedTokenSource(token);
                int backup = Backup();
                using var first = measure && race && backup >= 0 && attempt == 0 ? CancellationTokenSource.CreateLinkedTokenSource(token) : null;
                using var second = first != null ? CancellationTokenSource.CreateLinkedTokenSource(token) : null;
                try
                {
                    if (first != null)
                    {
                        progress?.Report($"正在测速…\n{sources[currentIndex].Name}  /  {sources[backup].Name}");
                        (active, currentIndex) = await SelectInitialSource(currentIndex, backup, transport, first, second).ConfigureAwait(false);
                        backup = Backup();
                        token.ThrowIfCancellationRequested();
                    }
                    if (active == null)
                    {
                        progress?.Report((received > 0 ? "正在续传 · " : "正在连接") + sources[currentIndex].Name + "…");
                        active = await OpenPackage(currentIndex, received, transport, token).ConfigureAwait(false);
                    }
                    else
                    {
                        await Append(active.Sample, 0, active.Count).ConfigureAwait(false);
                        active.Sample = null;
                        progress?.Report($"已选择{sources[currentIndex].Name}  {Speed(active.Rate)}");
                    }
                    var clock = Stopwatch.StartNew();
                    long windowBytes = received, windowStart = 0, lastReport = -1000;
                    long nextProbe = 0, probeStart = 0, probeOffset = 0;
                    double rate = active.Rate;
                    bool switched = false;
                    while (true)
                    {
                        token.ThrowIfCancellationRequested();
                        int n = await active.Read(buffer, 0, 15000).ConfigureAwait(false);
                        if (n == 0) break;
                        await Append(buffer, 0, n).ConfigureAwait(false);
                        long now = clock.ElapsedMilliseconds;
                        long span = now - windowStart;
                        if (span >= checkMillis)
                        {
                            rate = (received - windowBytes) * 1000d / span;
                            windowStart = now;
                            windowBytes = received;
                            // Avoid mirror traffic for fast transfers and packages that are nearly done.
                            if (attempt == 0 && !switched && probe == null && now >= nextProbe &&
                                backup >= 0 && rate < slowRate && Size - received > 4 * rate)
                            {
                                probeStart = now;
                                probeOffset = received;
                                probe = Probe(backup, received, transport, stop.Token);
                                nextProbe = now + 45000;
                            }
                        }
                        if (probe != null && probe.IsCompleted)
                        {
                            var trial = await probe.ConfigureAwait(false);
                            token.ThrowIfCancellationRequested();
                            probe = null;
                            // Don't abandon a connection that recovered while the probe was in flight.
                            double current = now - probeStart < 150 ? rate :
                                Math.Max(rate, (received - probeOffset) * 1000d / (now - probeStart));
                            if (trial != null && trial.Rate > current * switchRatio &&
                                trial.Start + trial.Count > received && received < Size)
                            {
                                active.Dispose();
                                active = trial;
                                currentIndex = backup;
                                switched = true;
                                int overlap = (int)(received - active.Start);
                                await Append(active.Sample, overlap, active.Count - overlap).ConfigureAwait(false);
                                active.Sample = null;
                                progress?.Report($"已切换至{sources[currentIndex].Name}，{Speed(active.Rate)}\n已保留下载进度。");
                                rate = active.Rate;
                                windowBytes = received;
                                windowStart = lastReport = now;
                            }
                            else trial?.Dispose();
                        }
                        if (now - lastReport >= 300 || received == Size)
                        {
                            double display = rate > 0 ? rate : (received - windowBytes) * 1000d / Math.Max(1, now);
                            string testing = probe == null ? "" : "  ·  测速中";
                            progress?.Report($"{sources[currentIndex].Name}  {100d * received / Size:F1}%  {Speed(display)}{testing}\n" +
                                $"已下载 {received / 1048576d:F1} / {Size / 1048576d:F1} MiB");
                            lastReport = now;
                        }
                    }
                    token.ThrowIfCancellationRequested();
                    if (received != Size) throw new HttpRequestException("更新包下载中断。");
                    sha.TransformFinalBlock(Array.Empty<byte>(), 0, 0);
                    string actual = "sha256:" + BitConverter.ToString(sha.Hash).Replace("-", "");
                    if (!string.Equals(actual, Digest, StringComparison.OrdinalIgnoreCase))
                        throw new InvalidDataException("更新包校验失败，请重新下载。");
                    return sources[currentIndex].Id;
                }
                catch (Exception) when (token.IsCancellationRequested) { throw new OperationCanceledException(token); }
                catch (Exception ex) when (received < Size && IsRemoteFailure(ex) && Backup() >= 0)
                {
                    failed[currentIndex] = true;
                    currentIndex = Backup();
                    progress?.Report("下载中断，正在切换至" + sources[currentIndex].Name + "…");
                }
                finally
                {
                    active?.Dispose();
                    stop.Cancel();
                    if (probe != null) (await probe.ConfigureAwait(false))?.Dispose();
                }
            }
        }
    }
}
