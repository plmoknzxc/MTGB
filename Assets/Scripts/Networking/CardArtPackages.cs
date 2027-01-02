using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using Newtonsoft.Json;

// Only official scans are writable. Existing player and legacy install directories are read-only inputs.
internal sealed class CardArtPackages
{
    const int MiB = 1024 * 1024;
    internal const string BaseIndex = "base";
    static readonly Regex Digest = new Regex(@"\A[a-f0-9]{64}\z");
    static readonly Regex Device = new Regex(@"\A(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|$)", RegexOptions.IgnoreCase);
    readonly string root;
    readonly string bundledIndexes;
    readonly string[] installed;
    readonly Func<string, CancellationToken, Task<HttpResponseMessage>> fetch;

    readonly Func<string, string, CancellationToken, Task<HttpResponseMessage>> fetchIndex;
    internal delegate Task FetchPackage(string id, Stream output, long size, Action<long> report, CancellationToken token);
    readonly FetchPackage downloadPackage;
    internal CardArtPackages(string destination, IEnumerable<string> existing,
        Func<string, CancellationToken, Task<HttpResponseMessage>> fetch,
        Func<string,string,CancellationToken,Task<HttpResponseMessage>> fetchIndex = null, string bundledIndexes = null,
        FetchPackage downloadPackage = null)
    {
        root = Path.GetFullPath(destination);
        installed = new[]{root}.Concat(existing).Distinct(StringComparer.OrdinalIgnoreCase).ToArray();
        if (fetch == null && (fetchIndex == null || downloadPackage == null))
            throw new ArgumentException("需要卡图清单和分包下载服务。");
        this.fetch = fetch;
        this.downloadPackage = downloadPackage ?? Download;
        this.fetchIndex = fetchIndex;
        this.bundledIndexes = bundledIndexes;
    }

    [JsonObject(MemberSerialization.OptIn)]
    internal sealed class Shard
    {
        [JsonProperty] public string id { get; set; }
        [JsonProperty] public long size { get; set; }
        [JsonProperty] public string[][] files { get; set; }
    }

    [JsonObject(MemberSerialization.OptIn)]
    sealed class Catalog
    {
        [JsonProperty] public int format { get; set; }
        [JsonProperty] public Shard[] @base { get; set; }
        [JsonProperty] public Shard[] extra { get; set; }
    }

    internal sealed class Plan
    {
        internal readonly List<Shard> Shards = new List<Shard>();
        internal readonly HashSet<string> Missing = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        internal readonly List<(string source,string[] row)> LocalCopies = new List<(string,string[])>();
        internal long DownloadBytes, InstallBytes;
        internal int Hashed, Reused;
    }

    internal static string Size(long n) => n >= 1024L * MiB ? $"{n / (1024d * MiB):0.00} GiB" : $"{n / (double)MiB:0.0} MiB";

    static InvalidDataException Invalid() => new InvalidDataException("卡图包校验失败，请重试。");

    static void CheckName(string path)
    {
        if (string.IsNullOrEmpty(path) || path.Length > 240) throw Invalid();
        var parts = path.Split('/');
        int first = parts.Length > 2 && parts[0] == "HD" ? 1 : 0;
        if (parts.Length - first > 2 && parts[first] == "zh-CN") first++;
        if (parts.Length - first != 2) throw Invalid();
        foreach (var part in parts)
            if (part.Length == 0 || part.StartsWith(".", StringComparison.Ordinal) || part.EndsWith(".",StringComparison.Ordinal)
                || part.EndsWith(" ",StringComparison.Ordinal) || part.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0
                || part.IndexOfAny(new[]{'\\', ':', '*', '?', '"', '<', '>', '|'}) >= 0 || Device.IsMatch(part)) throw Invalid();
        if (!new[]{".jpg",".jpeg",".png"}.Contains(Path.GetExtension(path),StringComparer.OrdinalIgnoreCase)) throw Invalid();
    }

    static string Hash(Stream stream)
    {
        using var hash = SHA256.Create();
        return BitConverter.ToString(hash.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
    }

    // Enumerating a directory obtains file attributes in one filesystem operation per batch.
    // Preserve root precedence even if the highest-priority file is damaged.
    sealed class FileLookup
    {
        readonly string[] roots;
        readonly Dictionary<string,Dictionary<string,FileInfo>> directories = new Dictionary<string,Dictionary<string,FileInfo>>(StringComparer.OrdinalIgnoreCase);
        internal FileLookup(string[] roots) { this.roots=roots; }

        internal FileInfo Find(string name,out int slot)
        {
            string directory=Path.GetDirectoryName(name), leaf=Path.GetFileName(name);
            string legacy=("/"+name).Replace("/_CON/","/CON/").Substring(1);
            for(slot=0;slot<roots.Length;slot++) {
                var file=InDirectory(Path.Combine(roots[slot],directory),leaf);
                if(file==null && legacy!=name) file=InDirectory(Path.Combine(roots[slot],Path.GetDirectoryName(legacy)),leaf);
                if(file!=null) return file;
            }
            return null;
        }

        FileInfo InDirectory(string folder,string leaf)
        {
            if(!directories.TryGetValue(folder,out var files)) {
                var dir=new DirectoryInfo(folder);
                if(dir.Exists) {
                    files=new Dictionary<string,FileInfo>(StringComparer.OrdinalIgnoreCase);
                    foreach(var file in dir.EnumerateFiles()) files[file.Name]=file;
                }
                // The catalog is grouped by set. Bound retained FileInfo objects on large libraries.
                if(directories.Count>=96) directories.Clear();
                directories[folder]=files;
            }
            return files!=null && files.TryGetValue(leaf,out var found) ? found : null;
        }
    }

    internal (bool basic,bool full) InstalledTiers(string list,CancellationToken token)
    {
        var roots=installed.Where(Directory.Exists).ToArray();
        if(roots.Length==0) return (false,false);
        var lookup=new FileLookup(roots);
        bool basic=false,extra=false;
        using var file=File.OpenRead(list);
        using var gzip=new GZipStream(file,CompressionMode.Decompress);
        using var lines=new StreamReader(gzip);
        string line;
        while(!(basic && extra) && (line=lines.ReadLine())!=null) {
            token.ThrowIfCancellationRequested();
            bool supplement=line[0]=='1';
            if(supplement ? extra : basic) continue;
            int separator=line.IndexOf('\t',2);
            string name=line.Substring(2,separator-2);
            long length=long.Parse(line.Substring(separator+1));
            var candidate=lookup.Find(name,out _);
            // Old basic archives kept Chinese printings at neutral paths.
            if(candidate?.Length!=length && name.StartsWith("zh-CN/",StringComparison.Ordinal))
                candidate=lookup.Find(name.Substring(6),out _);
            if(candidate?.Length==length) { if(supplement) extra=true; else basic=true; }
        }
        return (basic,extra);
    }

    string CacheDirectory => Path.Combine(root,".verify");
    void SaveCache(string path,byte[] data)
    {
        CheckDirectory(CacheDirectory);
        Directory.CreateDirectory(CacheDirectory);
        string temp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
        try {
            File.WriteAllBytes(temp,data);
            if(File.Exists(path)) File.Replace(temp,path,null); else File.Move(temp,path);
        } finally { if(File.Exists(temp)) File.Delete(temp); }
    }
    static byte[] ReadCache(string path,int limit)
    {
        var info=new FileInfo(path);
        return info.Exists && info.Length<=limit ? File.ReadAllBytes(path) : null;
    }

    static byte[] ReadIndex(string path,int limit,out string etag)
    {
        etag=null;
        var bytes=ReadCache(path,limit+512);
        if(bytes==null)return null;
        int end=Array.IndexOf(bytes,(byte)'\n',0,Math.Min(bytes.Length,250));
        if(end<=0 || end+66>=bytes.Length)return null;
        using var buffer=new MemoryStream(bytes,end+66,bytes.Length-end-66,false);
        if(Hash(buffer)!=Encoding.ASCII.GetString(bytes,end+1,64))return null;
        etag=Encoding.ASCII.GetString(bytes,0,end);
        return bytes;
    }

    async Task<MemoryStream> Index(bool full,IProgress<string> progress,CancellationToken token)
    {
        string id=full?null:BaseIndex, name=full?"full.index":"base.index";
        string path=Path.Combine(CacheDirectory,name);
        const int limit=24*MiB;
        byte[] cached=null;
        string etag=null;
        if(fetchIndex!=null) {
            cached=ReadIndex(path,limit,out etag);
            if(cached==null && bundledIndexes!=null)
                cached=ReadIndex(Path.Combine(bundledIndexes,name),limit,out etag);
        }
        using var response=fetchIndex!=null ? await fetchIndex(id,etag,token).ConfigureAwait(false) : await fetch(id,token).ConfigureAwait(false);
        if(response.StatusCode==System.Net.HttpStatusCode.NotModified && cached!=null)
            return new MemoryStream(cached,etag.Length+66,cached.Length-etag.Length-66,false);
        var body=new MemoryStream();
        var timer=Stopwatch.StartNew();
        await CopyResponse(response,body,limit,bytes=>{
            if(timer.ElapsedMilliseconds<300)return;
            timer.Restart();
            progress?.Report($"正在读取卡图清单　{Size(bytes)}");
        },token).ConfigureAwait(false);
        string tag=response.Headers.ETag?.ToString();
        if(fetchIndex!=null && tag!=null && tag.Length<240) {
            body.Position=0;
            byte[] header=Encoding.ASCII.GetBytes(tag+"\n"+Hash(body)+"\n");
            using var output=new MemoryStream();
            output.Write(header,0,header.Length);
            body.WriteTo(output);
            SaveCache(path,output.ToArray());
        }
        body.Position=0;
        return body;
    }

    internal Task<Plan> Prepare(bool full, IProgress<string> progress, CancellationToken token,bool deep=false) =>
        Task.Run(async () => {
            using var body=await Index(full,progress,token).ConfigureAwait(false);
            body.Position = 0;
            using var gz = new GZipStream(body, CompressionMode.Decompress);
            using var plain = new MemoryStream();
            var buffer = new byte[65536];
            int read;
            while ((read = gz.Read(buffer, 0, buffer.Length)) > 0) {
                token.ThrowIfCancellationRequested();
                if (plain.Length + read > 64L * MiB) throw Invalid();
                plain.Write(buffer,0,read);
            }
            plain.Position = 0;
            using var reader = new StreamReader(plain, Encoding.UTF8);
            using var json = new JsonTextReader(reader) { MaxDepth = 12 };
            var index = JsonSerializer.CreateDefault().Deserialize<Catalog>(json);
            if (index == null || index.format != 1 || index.@base == null || index.extra == null || index.@base.Length == 0) throw Invalid();
            var shards = full ? index.@base.Concat(index.extra).ToArray() : index.@base;
            var plan = new Plan();
            var paths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var ids = new HashSet<string>(StringComparer.Ordinal);
            // Creating the stamp cache must not change the root ordering on the next scan.
            string[] roots = installed.Where(dir => dir == root || Directory.Exists(dir)).ToArray();
            var lookup=new FileLookup(roots);
            using var rootNames=new MemoryStream(Encoding.UTF8.GetBytes(string.Join("\n",roots)));
            string rootKey=Hash(rootNames).Substring(0,16);
            for (int i = 0; i < shards.Length; i++) {
                var shard = shards[i];
                if (shard == null || !Digest.IsMatch(shard.id ?? "") || !ids.Add(shard.id) || shard.size <= 0
                    || shard.size > 40L * MiB || shard.files == null || shard.files.Length == 0) throw Invalid();
                progress?.Report($"正在核对本机卡图　第 {i + 1} / {shards.Length} 包");
                int before = plan.Missing.Count;
                string stampPath=Path.Combine(CacheDirectory,rootKey+"-"+shard.id+".stamps");
                const int stampSize=20;
                int count=checked(shard.files.Length*stampSize);
                var stamps=ReadCache(stampPath,count);
                if(stamps?.Length!=count) stamps=null;
                var previous=deep?null:stamps;
                var updated=new byte[count];
                for(int j=0;j<shard.files.Length;j++) {
                    var row=shard.files[j];
                    int offset=j*stampSize;
                    token.ThrowIfCancellationRequested();
                    if (row?.Length != 3 || !long.TryParse(row[1],out long length) || length < 1 ||
                        length > 32L * MiB || !Digest.IsMatch(row[2] ?? "")) throw Invalid();
                    CheckName(row[0]);
                    if (!paths.Add(row[0])) throw Invalid();
                    if (MatchingFile(lookup,row[0],row[2],length,offset,false,previous,updated,plan) != null) continue;
                    // Historical base ZIPs placed the chosen Chinese scan in the neutral slot.
                    // Before adding English printings, preserve that local copy at its localized key.
                    if (row[0].StartsWith("zh-CN/",StringComparison.Ordinal)) {
                        var existing = MatchingFile(lookup,row[0].Substring(6),row[2],length,offset,true,previous,updated,plan);
                        if (existing != null) {
                            if (full || lookup.Find(row[0],out _)!=null) {
                                plan.LocalCopies.Add((existing,row));
                                plan.InstallBytes += length;
                            }
                            continue;
                        }
                    }
                    plan.Missing.Add(row[0]);
                    plan.InstallBytes += length;
                }
                if((stamps==null && updated.Any(x=>x!=0)) || (stamps!=null && !updated.SequenceEqual(stamps)))
                    SaveCache(stampPath,updated);
                if (plan.Missing.Count != before) {
                    plan.Shards.Add(shard);
                    plan.DownloadBytes += shard.size;
                }
            }
            return plan;
        },token);

    static string MatchingFile(FileLookup lookup,string name,string digest,long length,int offset,
        bool neutral,byte[] stamps,byte[] updated,Plan plan)
    {
        var info=lookup.Find(name,out int slot);
        if(info==null || info.Length!=length)return null;
        int location=1+slot*2+(neutral?1:0);
        long written=info.LastWriteTimeUtc.Ticks, created=info.CreationTimeUtc.Ticks;
        if(stamps!=null && BitConverter.ToInt32(stamps,offset)==location &&
            BitConverter.ToInt64(stamps,offset+4)==written && BitConverter.ToInt64(stamps,offset+12)==created)
            plan.Reused++;
        else {
            plan.Hashed++;
            using var stream=info.OpenRead();
            if(Hash(stream)!=digest)return null;
        }
        Buffer.BlockCopy(BitConverter.GetBytes(location),0,updated,offset,4);
        Buffer.BlockCopy(BitConverter.GetBytes(written),0,updated,offset+4,8);
        Buffer.BlockCopy(BitConverter.GetBytes(created),0,updated,offset+12,8);
        return info.FullName;
    }

    async Task Download(string id, Stream output, long limit, Action<long> report, CancellationToken token)
    {
        using var response=await fetch(id,token).ConfigureAwait(false);
        long total=await CopyResponse(response,output,limit,report,token).ConfigureAwait(false);
        if(total!=limit) throw Invalid();
    }

    static async Task<long> CopyResponse(HttpResponseMessage response,Stream output,long limit,Action<long> report,CancellationToken token)
    {
        response.EnsureSuccessStatusCode();
        using var source = await response.Content.ReadAsStreamAsync().ConfigureAwait(false);
        using var idle = CancellationTokenSource.CreateLinkedTokenSource(token);
        using var abort = idle.Token.Register(source.Dispose);
        var buffer = new byte[81920];
        long total = 0;
        while (true) {
            idle.CancelAfter(TimeSpan.FromSeconds(45));
            int read = await source.ReadAsync(buffer,0,buffer.Length,idle.Token).ConfigureAwait(false);
            if (read == 0) break;
            total += read;
            if (total > limit) throw Invalid();
            await output.WriteAsync(buffer,0,read,idle.Token).ConfigureAwait(false);
            report?.Invoke(total);
        }
        token.ThrowIfCancellationRequested();
        return total;
    }

    void CheckDirectory(string directory)
    {
        for (var dir = new DirectoryInfo(directory); dir != null; dir = dir.Parent) {
            if (dir.Exists && (dir.Attributes & FileAttributes.ReparsePoint) != 0)
                throw new IOException("卡图目录包含重定向链接，无法安全写入。");
            if (string.Equals(dir.FullName,root,StringComparison.OrdinalIgnoreCase)) return;
        }
        throw Invalid();
    }

    internal Task Install(Plan plan, IProgress<string> progress, CancellationToken token) =>
        Task.Run(async () => {
            CheckDirectory(root);
            Directory.CreateDirectory(root);
            using var installLock = new FileStream(Path.Combine(root,".install.lock"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None);
            string temp = Path.Combine(root,".download.part");
            File.Delete(temp);
            File.Delete(Path.Combine(root,".image.part"));
            var disk = new DriveInfo(Path.GetPathRoot(root));
            long required=plan.InstallBytes+plan.Shards.Select(s=>s.size).DefaultIfEmpty().Max()+16L*MiB;
            if (disk.AvailableFreeSpace < required)
                throw new IOException("磁盘空间不足，至少需要 " + Size(required) + "。");
            if(plan.LocalCopies.Count>0)progress?.Report("正在整理已有的中文卡图…");
            foreach (var copy in plan.LocalCopies) {
                token.ThrowIfCancellationRequested();
                using var image=File.OpenRead(copy.source);
                WriteImage(copy.row[0],image,long.Parse(copy.row[1]),copy.row[2]);
            }
            long finished = 0;
            var timer = Stopwatch.StartNew();
            for (int i = 0; i < plan.Shards.Count; i++) {
                var shard = plan.Shards[i];
                try {
                    for (int attempt=1;;attempt++) {
                        token.ThrowIfCancellationRequested();
                        try {
                            File.Delete(temp);
                            using var file = new FileStream(temp,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None);
                            await downloadPackage(shard.id,file,shard.size,bytes => {
                                if (timer.ElapsedMilliseconds < 200 && bytes < shard.size) return;
                                timer.Restart();
                                progress?.Report($"正在下载第 {i + 1} / {plan.Shards.Count} 包\n{Size(finished + bytes)} / {Size(plan.DownloadBytes)}");
                            },token).ConfigureAwait(false);
                            file.Position = 0;
                            if (Hash(file) != shard.id) throw Invalid();
                            break;
                        } catch (Exception ex) when (!token.IsCancellationRequested && attempt < 3 &&
                                 (ex is IOException || ex is HttpRequestException || ex is OperationCanceledException || ex is ObjectDisposedException || ex is InvalidDataException)) {
                            progress?.Report($"第 {i + 1} 包未完成，正在重试…");
                            await Task.Delay(attempt * 700,token).ConfigureAwait(false);
                        }
                    }
                    token.ThrowIfCancellationRequested();
                    using var zip = ZipFile.OpenRead(temp);
                    if (zip.Entries.Count != shard.files.Length) throw Invalid();
                    for (int j = 0; j < shard.files.Length; j++) {
                        token.ThrowIfCancellationRequested();
                        var entry = zip.Entries[j];
                        var row = shard.files[j];
                        if (entry.FullName != row[0] || entry.Length != long.Parse(row[1])) throw Invalid();
                        if (plan.Missing.Contains(row[0])) {
                            using var image=entry.Open();
                            WriteImage(entry.FullName,image,entry.Length,row[2]);
                        }
                    }
                    finished += shard.size;
                } finally { File.Delete(temp); }
            }
        },token);

    void WriteImage(string relative,Stream image,long length,string expected)
    {
        string target = Path.Combine(root,relative);
        string folder = Path.GetDirectoryName(target);
        CheckDirectory(folder);
        Directory.CreateDirectory(folder);
        string pending = Path.Combine(root,".image.part");
        try {
            using (var output = new FileStream(pending,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None)) {
                image.CopyTo(output);
                output.Position = 0;
                if (output.Length != length || Hash(output) != expected) throw Invalid();
            }
            if (File.Exists(target)) File.Replace(pending,target,null);
            else File.Move(pending,target);
        } finally { File.Delete(pending); }
    }
}
