using System;
using System.Globalization;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net.Http;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using Newtonsoft.Json.Linq;

internal sealed partial class ClientReleaseUpdate
{
    internal const string AssetName="MTGB-Windows-x64.zip";
    const string Repository="plmoknzxc/MTGB";
    const string ReleasesApi="https://api.github.com/repos/"+Repository+"/releases";
    static readonly HttpClient Client=new HttpClient {Timeout=TimeSpan.FromSeconds(30)};
    const string MirrorRoot="https://39.96.209.123/updates/";
    const string MirrorCertificate="E55BC83CD2896FEC987EA5CBF21956E3A747A8222016C30A21337AC66A9F3ECA";
    static readonly Lazy<HttpClient> Mirror=new Lazy<HttpClient>(() => {
        var handler=new HttpClientHandler {AllowAutoRedirect=false};
        // Mono can pass a relative request URI during the handshake. This handler is used
        // only for the fixed mirror origin, with redirects disabled and an exact leaf pin.
        handler.ServerCertificateCustomValidationCallback=(request,certificate,chain,errors)=>{
            if(certificate==null || DateTime.UtcNow<certificate.NotBefore.ToUniversalTime() ||
               DateTime.UtcNow>certificate.NotAfter.ToUniversalTime())return false;
            using var hash=SHA256.Create();
            return BitConverter.ToString(hash.ComputeHash(certificate.RawData)).Replace("-","")==MirrorCertificate;
        };
        return new HttpClient(handler){Timeout=TimeSpan.FromSeconds(15)};
    });
    static readonly Regex StableTag=new Regex(@"^v?(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$");
    internal static Task<HttpResponseMessage> FetchArtwork(string shard, CancellationToken token)
    {
        if (shard != null && shard != CardArtPackages.BaseIndex && !Regex.IsMatch(shard, @"\A[a-f0-9]{64}\z"))
            throw new ArgumentException(nameof(shard));
        string name = shard == null ? "index.json.gz" : shard == CardArtPackages.BaseIndex ? "base-index.json.gz" : shard + ".zip";
        return Mirror.Value.GetAsync(MirrorRoot + "art/" + name, HttpCompletionOption.ResponseHeadersRead, token);
    }
    internal static async Task<HttpResponseMessage> FetchArtworkIndex(string tier,string etag,CancellationToken token)
    {
        string name=tier==CardArtPackages.BaseIndex?"base-index.json.gz":"index.json.gz";
        using var request=new HttpRequestMessage(HttpMethod.Get,MirrorRoot+"art/"+name);
        if(System.Net.Http.Headers.EntityTagHeaderValue.TryParse(etag,out var tag)) request.Headers.IfNoneMatch.Add(tag);
        return await Mirror.Value.SendAsync(request,HttpCompletionOption.ResponseHeadersRead,token).ConfigureAwait(false);
    }
    internal const string FileList="ClientProgramFiles.txt";
    internal readonly Version Version;
    internal readonly string Url,Digest;
    internal readonly long Size;
    readonly string packageName;
    readonly Version patchBase;
    internal bool IsPatch => patchBase != null;
    bool mirrorFirst;
    ClientReleaseUpdate previousStep;
    internal long DownloadBytes => Size + (previousStep?.DownloadBytes ?? 0);
    internal int StepCount => 1 + (previousStep?.StepCount ?? 0);

    ClientReleaseUpdate(Version version,string tag,JObject asset,Version from=null)
    {
        Version=version;
        patchBase=from;
        packageName=from==null?AssetName:"MTGB-Windows-x64-from-"+from+".zip";
        Url="https://github.com/"+Repository+"/releases/download/"+tag+"/"+packageName;
        Size=(long?)asset?["size"]??0;
        Digest=(string)asset?["digest"];
    }

    internal bool HasPackage => Size>0 && Regex.IsMatch(Digest??"", @"^sha256:[a-fA-F0-9]{64}$");

    // This repository also publishes Forge source archives. Only stable client
    // version tags participate, regardless of publication order or GitHub's "latest" flag.
    internal static ClientReleaseUpdate Newest(JArray page,Version installed,ClientReleaseUpdate newest)
    {
        foreach(var release in page.OfType<JObject>()){
            if(!TryReleaseVersion(release,out var version))continue;
            string tag=(string)release["tag_name"];
            bool patchTag=tag.StartsWith("patch-v",StringComparison.Ordinal);
            if(version<=installed)continue;
            var assets=release["assets"] as JArray;
            var uploaded=assets?.OfType<JObject>().Where(a=>(string)a["state"]=="uploaded");
            var delta=uploaded?.FirstOrDefault(a=>(string)a["name"]=="MTGB-Windows-x64-from-"+installed+".zip");
            var candidate=new ClientReleaseUpdate(version,tag,delta,installed);
            if(!candidate.HasPackage){
                if(patchTag)continue; // Other bases are reached by installing their preceding patch first.
                candidate=new ClientReleaseUpdate(version,tag,uploaded?.FirstOrDefault(a=>(string)a["name"]==AssetName));
            }
            if(newest==null || version>newest.Version || version==newest.Version && candidate.IsPatch)
                newest=candidate;
        }
        return newest;
    }

    static bool TryReleaseVersion(JObject release,out Version version)
    {
        version=null;
        string tag=(string)release["tag_name"]??"";
        string stable=tag.StartsWith("patch-v",StringComparison.Ordinal)?tag.Substring(6):tag;
        return (bool?)release["draft"]==false && (bool?)release["prerelease"]==false &&
            StableTag.IsMatch(stable) && System.Version.TryParse(stable.TrimStart('v'),out version);
    }

    // Releases can arrive newest first or on different API pages. Keep the cheapest
    // verified route to every reachable version before considering its successors.
    internal static ClientReleaseUpdate Plan(JArray releases,Version installed,bool mirrorFirst=false)
    {
        var routes=new SortedDictionary<Version,ClientReleaseUpdate> { [installed]=null };
        var ordered=releases.OfType<JObject>().Where(r=>TryReleaseVersion(r,out _))
            .OrderBy(r=>{TryReleaseVersion(r,out var version);return version;});
        foreach(var release in ordered){
            TryReleaseVersion(release,out var target);
            if(target<=installed)continue;
            var single=new JArray(release);
            foreach(var origin in routes.Where(pair=>pair.Key<target).ToArray()){
                var step=Newest(single,origin.Key,null);
                if(step==null || !step.HasPackage)continue;
                step.previousStep=step.IsPatch?origin.Value:null;
                step.mirrorFirst=mirrorFirst;
                if(!routes.TryGetValue(target,out var existing) || step.DownloadBytes<existing.DownloadBytes ||
                    (step.DownloadBytes==existing.DownloadBytes && step.StepCount<existing.StepCount))
                    routes[target]=step;
            }
        }
        return routes.Last().Value ?? Newest(releases,installed,null);
    }

    internal static async Task<ClientReleaseUpdate> CheckAsync(Version installed,CancellationToken token,HttpClient transport=null)
    {
        ClientReleaseUpdate release;
        try{
            release=await CheckGithub(installed,token,transport??Client).ConfigureAwait(false);
        }catch(Exception ex) when(IsRemoteFailure(ex) && !token.IsCancellationRequested){
            return await CheckMirror(installed,token,transport).ConfigureAwait(false);
        }
        if(release==null || release.HasPackage)return release;
        try{
            var alternate=await CheckMirror(installed,token,transport).ConfigureAwait(false);
            return alternate!=null && alternate.Version>=release.Version && alternate.HasPackage ? alternate : release;
        }catch(Exception ex) when(IsRemoteFailure(ex) && !token.IsCancellationRequested){
            return release;
        }
    }

    static bool IsRemoteFailure(Exception ex)=>ex is HttpRequestException || ex is TaskCanceledException ||
        ex is TimeoutException || ex is Newtonsoft.Json.JsonException || ex is InvalidDataException;

    static async Task<ClientReleaseUpdate> CheckMirror(Version installed,CancellationToken token,HttpClient transport)
    {
        using var response=await (transport??Mirror.Value).GetAsync(MirrorRoot+"releases.json",token).ConfigureAwait(false);
        response.EnsureSuccessStatusCode();
        var page=JArray.Parse(await response.Content.ReadAsStringAsync().ConfigureAwait(false));
        if(page.Count==0)throw new InvalidDataException("服务器版本清单为空。");
        return Plan(page,installed,true);
    }

    static async Task<ClientReleaseUpdate> CheckGithub(Version installed,CancellationToken token,HttpClient transport)
    {
        var catalog=new JArray();
        for(int page=1;;page++){
            using var req=new HttpRequestMessage(HttpMethod.Get,ReleasesApi+"?per_page=100&page="+page.ToString(CultureInfo.InvariantCulture));
            req.Headers.UserAgent.ParseAdd("MTGB/"+installed);
            req.Headers.Accept.ParseAdd("application/vnd.github+json");
            using var timeout=CancellationTokenSource.CreateLinkedTokenSource(token);
            timeout.CancelAfter(TimeSpan.FromSeconds(8));
            using var response=await transport.SendAsync(req,timeout.Token).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();
            var releases=JArray.Parse(await response.Content.ReadAsStringAsync().ConfigureAwait(false));
            foreach(var release in releases)catalog.Add(release);
            if(releases.Count<100)return Plan(catalog,installed);
        }
    }

    internal async Task PrepareAsync(string stage,string[] programEntries,IProgress<string> progress,CancellationToken token,HttpClient transport=null)
    {
        var steps=new Stack<ClientReleaseUpdate>();
        for(var step=this;step!=null;step=step.previousStep)steps.Push(step);
        int count=steps.Count;
        string source=Directory.GetParent(stage).FullName;
        for(int i=1;i<=count;i++){
            token.ThrowIfCancellationRequested();
            var step=steps.Pop();
            string target=Path.Combine(stage,i==count?"payload":"step-"+i);
            IProgress<string> status=count==1?progress:new StepProgress(progress,"第 "+i+" / "+count+" 步 · "+step.Version+"\n");
            await step.PrepareStep(stage,source,target,programEntries,status,token,transport).ConfigureAwait(false);
            if(i>1)await Task.Run(()=>Directory.Delete(source,true)).ConfigureAwait(false);
            source=target;
        }
    }

    sealed class StepProgress : IProgress<string>
    {
        readonly IProgress<string> progress;
        readonly string prefix;
        internal StepProgress(IProgress<string> progress,string prefix){this.progress=progress;this.prefix=prefix;}
        public void Report(string value)=>progress.Report(prefix+value);
    }

    async Task PrepareStep(string stage,string source,string payload,string[] programEntries,IProgress<string> progress,CancellationToken token,HttpClient transport)
    {
        string zip=Path.Combine(stage,"client.zip");
        try{
            await Download(zip,mirrorFirst,progress,token,transport).ConfigureAwait(false);
        }catch(Exception ex) when(IsRemoteFailure(ex) && !token.IsCancellationRequested){
            File.Delete(zip);
            progress.Report(mirrorFirst?"服务器下载中断，正在切换至 GitHub…":"GitHub 下载中断，正在切换至游戏服务器…");
            await Download(zip,!mirrorFirst,progress,token,transport).ConfigureAwait(false);
        }
        token.ThrowIfCancellationRequested();
        progress.Report("正在准备安装文件…");
        if(IsPatch){
            progress.Report("正在校验本地文件并准备增量更新…");
            await Task.Run(()=>ExtractPatch(zip,payload,source,patchBase,Version,programEntries,token,progress),token).ConfigureAwait(false);
        }else await Task.Run(()=>Extract(zip,payload,Version,programEntries,token),token).ConfigureAwait(false);
        File.Delete(zip);
    }

    async Task Download(string zip,bool mirror,IProgress<string> progress,CancellationToken token,HttpClient transport)
    {
        string source=mirror?"游戏服务器":"GitHub";
        string url=mirror?MirrorRoot+"v"+Version+"/"+packageName:Url;
        progress.Report("正在连接"+source+"…");
        using(var request=new HttpRequestMessage(HttpMethod.Get,url)){
            request.Headers.UserAgent.ParseAdd("MTGB-Updater/2");
            using var headers=CancellationTokenSource.CreateLinkedTokenSource(token);
            headers.CancelAfter(TimeSpan.FromSeconds(10));
            using var response=await (transport??(mirror?Mirror.Value:Client)).SendAsync(request,HttpCompletionOption.ResponseHeadersRead,headers.Token).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();
            using var input=await response.Content.ReadAsStreamAsync().ConfigureAwait(false);
            using var file=new FileStream(zip,FileMode.CreateNew,FileAccess.Write,FileShare.None,65536,true);
            using var sha=SHA256.Create();
            using var timeout=CancellationTokenSource.CreateLinkedTokenSource(token);
            using var abort=timeout.Token.Register(input.Dispose);
            byte[] buffer=new byte[131072];
            long received=0;
            var timer=Stopwatch.StartNew();
            long lastReport=-1000,windowStart=0,windowBytes=0;
            while(true){
                timeout.CancelAfter(TimeSpan.FromSeconds(15));
                int n;
                try { n=await input.ReadAsync(buffer,0,buffer.Length,timeout.Token).ConfigureAwait(false); }
                catch(ObjectDisposedException) when(timeout.IsCancellationRequested){token.ThrowIfCancellationRequested();throw new TimeoutException("下载连接超时。");}
                catch(IOException ex) when(!token.IsCancellationRequested){throw new HttpRequestException("下载连接中断。",ex);}
                catch(OperationCanceledException) when(!token.IsCancellationRequested){throw new TimeoutException("下载连接超时。");}
                if(n==0)break;
                received+=n;
                if(received>Size)throw new InvalidDataException("更新包超过发布大小。");
                sha.TransformBlock(buffer,0,n,buffer,0);
                await file.WriteAsync(buffer,0,n,token).ConfigureAwait(false);
                long elapsed=timer.ElapsedMilliseconds;
                if(elapsed-lastReport>=250 || received==Size){
                    progress.Report(string.Format("{0}  {1:F1}%\n已下载 {2:F1} / {3:F1} MiB",source,100d*received/Size,received/1048576d,Size/1048576d));
                    lastReport=elapsed;
                }
                if(!mirror && elapsed-windowStart>=20000 && received<Size){
                    if(received-windowBytes<128*1024)throw new TimeoutException("GitHub 下载速度过慢。");
                    windowStart=elapsed;windowBytes=received;
                }
            }
            sha.TransformFinalBlock(Array.Empty<byte>(),0,0);
            string actual="sha256:"+BitConverter.ToString(sha.Hash).Replace("-","");
            if(received!=Size || !string.Equals(actual,Digest,StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("更新包校验失败，请重新下载。");
        }
    }

    internal static void Extract(string zip,string payload,Version expected,string[] programEntries,CancellationToken token)
    {
        Directory.CreateDirectory(payload);
        using var archive=ZipFile.OpenRead(zip);
        long total=0;
        foreach(var entry in archive.Entries){
            token.ThrowIfCancellationRequested();
            string name=entry.FullName;
            string[] parts=name.Split('/');
            if(parts.Any(p=>string.IsNullOrEmpty(p)||p=="."||p==".."||p.EndsWith(".")||p.EndsWith(" ")||
                p.IndexOfAny(Path.GetInvalidFileNameChars())>=0||p.IndexOfAny(new[]{'\\',':'})>=0) ||
                !programEntries.Contains(parts[0],StringComparer.Ordinal))
                throw new InvalidDataException("更新包包含无法安装的路径。");
            total=checked(total+entry.Length);
            if(total>12L*1024*1024*1024)throw new InvalidDataException("更新包解压大小异常。");
            string path=Path.Combine(payload,Path.Combine(parts));
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            using var output=new FileStream(path,FileMode.CreateNew,FileAccess.Write);
            using var input=entry.Open();
            input.CopyTo(output);
        }
        ValidatePayload(payload,expected);
    }

    internal static readonly string[] BattleFiles = {
        "MTGB_Data/StreamingAssets/SaRuntime/mtgb-sa.exe",
        "MTGB_Data/StreamingAssets/SaRuntime/printings.tsv",
        "MTGB_Data/StreamingAssets/SaRuntime/SA-LICENSE.txt",
        "MTGB_Data/StreamingAssets/SaRuntime/SA-NOTICE.txt",
        "MTGB_Data/StreamingAssets/SaRuntime/Rust-Licenses.txt",
        "MTGB_Data/StreamingAssets/CardData/catalog.mtgbcache",
        "MTGB_Data/StreamingAssets/CardData/Construction.zip",
        "MTGB_Data/StreamingAssets/CardData/data.json",
        "MTGB_Data/StreamingAssets/DeckEditorRules.json",
        "MTGB_Data/StreamingAssets/CardFlavor.jsonl",
        "MTGB_Data/StreamingAssets/SealedBoosters.json",
    };

    static void ValidatePayload(string payload,Version expected)
    {
        foreach(string required in new[]{"MTGB.exe","UnityPlayer.dll","MTGB_Data/globalgamemanagers","MTGB_Data/Managed/Assembly-CSharp.dll",
                "MTGB_Data/StreamingAssets/InstallClientUpdate.ps1","MTGB_Data/StreamingAssets/"+FileList,
                "MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll"}.Concat(BattleFiles)){
            if(!File.Exists(Path.Combine(payload,required)))throw new InvalidDataException("更新包缺少程序文件："+required);
        }
        if(File.ReadAllText(Path.Combine(payload,"MTGB_Data","mtgb-version.txt")).Trim()!=expected.ToString())
            throw new InvalidDataException("更新包中的版本与发布版本不一致。");
    }
}
