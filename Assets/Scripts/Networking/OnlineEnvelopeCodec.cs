using System;
using System.IO;
using System.IO.Compression;
using System.Text;

/// <summary>Compresses large private projections without altering their JSON or hashes.</summary>
public static class OnlineEnvelopeCodec
{
    public const int CompressionThreshold = 32 * 1024;
    public const int MaxDecodedBytes = 16 * 1024 * 1024;
    private static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);

    public static OnlineEnvelope Encode(string type, string payload)
    {
        var envelope = new OnlineEnvelope { type = type, payload = payload ?? string.Empty };
        int threshold = type == OnlineProtocol.StateDelta ? 512 : CompressionThreshold;
        if (envelope.payload.Length < threshold) return envelope;
        byte[] bytes = Utf8.GetBytes(envelope.payload);
        if (bytes.Length > MaxDecodedBytes) throw new InvalidDataException("Network projection exceeds decoded size limit.");
        using (var output = new MemoryStream())
        {
            using (var zip = new GZipStream(output, CompressionLevel.Fastest, true)) zip.Write(bytes, 0, bytes.Length);
            string packed = Convert.ToBase64String(output.GetBuffer(),0,checked((int)output.Length));
            if (packed.Length < envelope.payload.Length)
            {
                envelope.payload = packed;
                envelope.compressed = true;
            }
        }
        return envelope;
    }

    public static void Decode(OnlineEnvelope envelope)
    {
        if (!envelope.compressed) return;
        byte[] packed = Convert.FromBase64String(envelope.payload ?? string.Empty);
        using (var input = new MemoryStream(packed))
        using (var zip = new GZipStream(input, CompressionMode.Decompress))
        using (var output = new MemoryStream())
        {
            byte[] buffer = new byte[8192];
            int count;
            while ((count = zip.Read(buffer, 0, buffer.Length)) > 0)
            {
                if (output.Length + count > MaxDecodedBytes) throw new InvalidDataException("Decoded network projection exceeds limit.");
                output.Write(buffer, 0, count);
            }
            envelope.payload = Utf8.GetString(output.GetBuffer(),0,checked((int)output.Length));
            envelope.compressed = false;
        }
    }
}

// One stream per reliable connection. Only the exact JSON already projected for
// this seat may be referenced. Full updates also work with older clients.
internal sealed class OnlineStateStream
{
    private const int Block = 64, MaxChars = 512 * 1024, MaxRuns = 2048;
    private string snapshot, hash, match;
    private int seat;

    [Serializable]
    private sealed class Patch
    {
        public string basis;
        public int length;
        public int[] runs; // offset/count pairs, -1 consumes literal text
        public string literals;
    }

    internal void Reset() { snapshot = hash = match = null; seat = 0; }

    internal void Remember(string json, OnlinePlayerViewState view)
    {
        Reset();
        if (view == null || string.IsNullOrEmpty(view.viewHash) || json.Length > MaxChars) return;
        snapshot = json;
        hash = view.viewHash;
        match = view.matchId;
        seat = view.viewerSeat;
    }

    // Sample a few characters to locate candidate blocks. Always compare the
    // actual text, including on collisions. Never split a UTF-16 pair.
    private static int Key(string s, int i) => unchecked(
        ((s[i] * 31 + s[i+5]) * 31 + s[i+19]) * 1009 + s[i+43] * 17 + s[i+63]);

    internal OnlineEnvelope Encode(string json, OnlinePlayerViewState view)
    {
        if (snapshot != null && view.matchId == match && view.viewerSeat == seat &&
            json.Length <= MaxChars && json.Length >= 2048)
        {
            string patch = MakePatch(json);
            if (patch != null)
            {
                var delta = OnlineEnvelopeCodec.Encode(OnlineProtocol.StateDelta, patch);
                if (delta.payload.Length < 2048) return delta;
                var full = OnlineEnvelopeCodec.Encode(OnlineProtocol.StateUpdate, json);
                return delta.payload.Length < full.payload.Length ? delta : full;
            }
        }
        return OnlineEnvelopeCodec.Encode(OnlineProtocol.StateUpdate, json);
    }

    private string MakePatch(string next)
    {
        var index = new System.Collections.Generic.Dictionary<int,int>(snapshot.Length / Block);
        for (int i=0; i+Block<=snapshot.Length; i+=Block)
            if (!char.IsLowSurrogate(snapshot[i])) index[Key(snapshot,i)] = i;
        var runs = new System.Collections.Generic.List<int>();
        var text = new StringBuilder();
        int cursor = 0;
        void Literal(int end)
        {
            if (end <= cursor) return;
            runs.Add(-1);
            runs.Add(end - cursor);
            text.Append(next, cursor, end - cursor);
        }
        for (int i=0; i+Block<=next.Length; )
        {
            if (!index.TryGetValue(Key(next,i),out int start) ||
                string.CompareOrdinal(next,i,snapshot,start,Block) != 0)
            {
                i++;
                continue;
            }
            int n = Block;
            while (i+n < next.Length && start+n < snapshot.Length && next[i+n] == snapshot[start+n]) n++;
            if (char.IsHighSurrogate(next[i+n-1])) n--;
            while (i>cursor && start>0 && next[i-1] == snapshot[start-1]) { i--; start--; n++; }
            if (char.IsLowSurrogate(next[i])) { i++; start++; n--; }
            Literal(i);
            runs.Add(start);
            runs.Add(n);
            i += n;
            cursor = i;
            if (runs.Count >= MaxRuns*2 || text.Length > next.Length/3) return null;
        }
        Literal(next.Length);
        if (text.Length > next.Length/3) return null;
        return UnityEngine.JsonUtility.ToJson(new Patch {
            basis = hash, length = next.Length, runs = runs.ToArray(), literals = text.ToString()
        });
    }

    internal string Expand(string payload)
    {
        if (snapshot == null || payload.Length > MaxChars) throw new InvalidDataException();
        var patch = UnityEngine.JsonUtility.FromJson<Patch>(payload);
        if (patch == null || patch.basis != hash || patch.length <= 0 || patch.length > MaxChars ||
            patch.literals == null || patch.runs == null || patch.runs.Length > MaxRuns*2 ||
            (patch.runs.Length & 1) != 0) throw new InvalidDataException();
        var result = new StringBuilder(patch.length);
        int used = 0;
        for (int i=0; i<patch.runs.Length; i+=2)
        {
            int offset = patch.runs[i], count = patch.runs[i+1];
            bool literal = offset == -1;
            string source = literal ? patch.literals : snapshot;
            if (literal) offset = used;
            if (offset < 0 || count <= 0 || count > patch.length-result.Length || offset > source.Length-count)
                throw new InvalidDataException();
            result.Append(source,offset,count);
            if (literal) used += count;
        }
        if (result.Length != patch.length || used != patch.literals.Length) throw new InvalidDataException();
        return result.ToString();
    }
}
