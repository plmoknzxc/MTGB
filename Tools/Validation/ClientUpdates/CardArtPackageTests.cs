using System.IO.Compression;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using Newtonsoft.Json.Linq;

internal static class CardArtPackageTests
{
    static string Hash(byte[] value) => Convert.ToHexString(SHA256.HashData(value)).ToLowerInvariant();
    static (JObject entry,byte[] data) Chunk(string name,byte[] image)
    {
        using var data=new MemoryStream();
        using(var archive=new ZipArchive(data,ZipArchiveMode.Create,true))
        using(var file=archive.CreateEntry(name).Open())file.Write(image);
        var compressed=data.ToArray();
        return (new JObject{["id"]=Hash(compressed),["size"]=compressed.Length,
            ["files"]=new JArray(new JArray[]{new JArray(name,image.Length,Hash(image))})},compressed);
    }
    static byte[] Gzip(JObject catalog)
    {
        using var data=new MemoryStream();
        using(var archive=new GZipStream(data,CompressionLevel.Optimal,true))archive.Write(Encoding.UTF8.GetBytes(catalog.ToString()));
        return data.ToArray();
    }
    static void Expect(bool ok,string name)
    {
        if(!ok)throw new Exception(name);
        Console.WriteLine("PASS "+name);
    }
    internal static async Task Run(string parent)
    {
        var root=Path.Combine(parent,"OfficialCardImages");
        var legacy=Path.Combine(parent,"CardImages");
        var gallery=Path.Combine(parent,"CustomCardImages","SET","1.image.gallery");
        Directory.CreateDirectory(gallery);
        var imported=Path.Combine(gallery,"personal.image");
        File.WriteAllText(imported,"my own artwork");
        byte[] a=File.ReadAllBytes("Assets/StreamingAssets/PlanarArt/Agyrem.jpg");
        byte[] b=File.ReadAllBytes("Assets/StreamingAssets/ExpeditionPortraits/Aragorn, the Uniter.jpg");
        var first=Chunk("zh-CN/SET/1.jpg",a);
        var second=Chunk("_CON/3_2.jpg",b);
        var catalog=new JObject{["format"]=1,["base"]=new JArray(first.entry),["extra"]=new JArray(second.entry)};
        string presence=Path.Combine(parent,"presence.gz");
        using(var list=File.Create(presence))
        using(var gz=new GZipStream(list,CompressionLevel.Optimal))
        using(var writer=new StreamWriter(gz)) {
            writer.WriteLine($"0\tzh-CN/SET/1.jpg\t{a.Length}");
            writer.WriteLine($"1\t_CON/3_2.jpg\t{b.Length}");
        }
        bool corrupt=true,cancel=false;
        int fetchedBase=0,fetchedExtra=0;
        using var interrupted=new CancellationTokenSource();
        Task<HttpResponseMessage> Fetch(string id,CancellationToken token){
            byte[] data;
            if(id==null || id==CardArtPackages.BaseIndex)data=Gzip(catalog);
            else if(id==(string)first.entry["id"]){
                fetchedBase++;data=first.data;
            }else{
                fetchedExtra++;
                if(cancel){interrupted.Cancel();token.ThrowIfCancellationRequested();}
                data=corrupt?second.data[..^1]:second.data;
                corrupt=false;
            }
            return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK){Content=new ByteArrayContent(data)});
        }
        var service=new CardArtPackages(root,new[]{legacy},Fetch);
        Expect(service.InstalledTiers(presence,default)==(false,false),"empty library offers both downloads");
        var initial=await service.Prepare(true,null,default);
        Expect(initial.Shards.Count==2 && initial.InstallBytes==a.Length+b.Length,"fresh full pack includes both tiers");
        cancel=true;
        try{await service.Install(initial,null,interrupted.Token);throw new Exception("Expected cancellation");}
        catch(OperationCanceledException){}
        cancel=false;
        var completeBase=await service.Prepare(false,null,default);
        Expect(completeBase.Shards.Count==0 && fetchedBase==1,"cancel after first pack preserves completed base");
        Expect(service.InstalledTiers(presence,default)==(true,false),"base present offers basic verification and full download");
        var supplement=await service.Prepare(true,null,default);
        Expect(supplement.Shards.Count==1 && supplement.DownloadBytes==second.data.Length,"full pack resumes with missing supplement only");
        await service.Install(supplement,null,default);
        Expect(fetchedExtra==3 && fetchedBase==1,"damaged shard retried independently");
        Expect(File.ReadAllBytes(Path.Combine(root,"_CON/3_2.jpg")).SequenceEqual(b) && (await service.Prepare(true,null,default)).Missing.Count==0,"portable reserved set and reverse face verified");
        Expect(File.ReadAllText(imported)=="my own artwork" && !Directory.EnumerateFiles(root,"*.part",SearchOption.AllDirectories).Any(),"personal gallery isolated and temporary files removed");
        Expect(service.InstalledTiers(presence,default)==(true,true),"complete library offers both verifications");
        var repeat=await service.Prepare(true,null,default);
        Expect(repeat.Hashed==0 && repeat.Reused==2,"warm check skips previously verified content");
        int bodies=0,notModified=0;
        Task<HttpResponseMessage> Conditional(string tier,string tag,CancellationToken token) {
            if(tag=="\"test\"") {
                notModified++;
                return Task.FromResult(new HttpResponseMessage(HttpStatusCode.NotModified));
            }
            bodies++;
            var response=new HttpResponseMessage(HttpStatusCode.OK){Content=new ByteArrayContent(Gzip(catalog))};
            response.Headers.ETag=new System.Net.Http.Headers.EntityTagHeaderValue("\"test\"");
            return Task.FromResult(response);
        }
        var cached=new CardArtPackages(root,new[]{legacy},Fetch,Conditional);
        await cached.Prepare(false,null,default);
        var fromCache=await cached.Prepare(false,null,default);
        Expect(bodies==1 && notModified==1 && fromCache.Missing.Count==0,"unchanged server index reuses local body");
        string cacheIndex=Path.Combine(root,".verify","base.index");
        string seeds=Directory.CreateDirectory(Path.Combine(parent,"bundled-indexes")).FullName;
        File.Copy(cacheIndex,Path.Combine(seeds,"base.index"));
        string cleanRoot=Path.Combine(parent,"first-launch");
        var seeded=new CardArtPackages(cleanRoot,Array.Empty<string>(),Fetch,Conditional,seeds);
        var clean=await seeded.Prepare(false,null,default);
        Expect(notModified==2 && bodies==1 && clean.Missing.Count==1,"first launch verifies bundled index without downloading its body");
        string preexisting=Path.Combine(parent,"preexisting");
        Directory.CreateDirectory(Path.Combine(preexisting,"zh-CN","SET"));
        File.WriteAllBytes(Path.Combine(preexisting,"zh-CN","SET","1.jpg"),a);
        var oldInstall=new CardArtPackages(Path.Combine(parent,"new-cache"),new[]{preexisting},Fetch,Conditional,seeds);
        await oldInstall.Prepare(false,null,default);
        var warmed=await oldInstall.Prepare(false,null,default);
        Expect(warmed.Hashed==0 && warmed.Reused==1,"first seed check of existing artwork creates reusable stamps");
        var changed=File.ReadAllBytes(Path.Combine(seeds,"base.index"));
        changed[1]=(byte)'X';
        File.WriteAllBytes(Path.Combine(seeds,"base.index"),changed);
        await seeded.Prepare(false,null,default);
        Expect(bodies==2 && File.Exists(Path.Combine(cleanRoot,".verify","base.index")),"new server ETag replaces stale bundled index");
        var oversized=new CardArtPackages.Plan();
        oversized.InstallBytes=new DriveInfo(Path.GetPathRoot(cleanRoot)).AvailableFreeSpace+1024L*1024*1024;
        oversized.Shards.Add(initial.Shards[0]);
        int hits=fetchedBase+fetchedExtra;
        try {await seeded.Install(oversized,null,default);throw new Exception("Expected insufficient space");}
        catch(IOException ex) when(ex.Message.StartsWith("磁盘空间不足")) {}
        Expect(hits==fetchedBase+fetchedExtra,"insufficient disk space stops before fetching artwork");
        var damaged=File.ReadAllBytes(cacheIndex);damaged[^5]^=0xff;File.WriteAllBytes(cacheIndex,damaged);
        await cached.Prepare(false,null,default);
        Expect(bodies==3,"corrupt cached manifest is downloaded again");
        string official=Path.Combine(root,"zh-CN/SET/1.jpg");
        var oldTime=File.GetLastWriteTimeUtc(official);
        File.WriteAllBytes(official,new byte[a.Length]);
        File.SetLastWriteTimeUtc(official,oldTime);
        Expect((await service.Prepare(false,null,default,true)).Missing.Count==1,"deep verification detects changed bytes even with the original timestamp");
        Expect((await service.Prepare(false,null,default)).Missing.Count==1,"deep failure invalidates a previously verified stamp");
        File.SetLastWriteTimeUtc(official,oldTime.AddMinutes(1));
        Directory.CreateDirectory(Path.Combine(legacy,"zh-CN/SET"));
        File.WriteAllBytes(Path.Combine(legacy,"zh-CN/SET/1.jpg"),a);
        Expect((await service.Prepare(false,null,default)).Missing.Count==1,"corrupt higher-priority official image is detected even with healthy legacy copy");
        File.Delete(official);
        Expect((await service.Prepare(false,null,default)).Missing.Count==0,"existing official scans reused");
        Directory.CreateDirectory(Path.Combine(legacy,"SET"));
        File.Move(Path.Combine(legacy,"zh-CN/SET/1.jpg"),Path.Combine(legacy,"SET/1.jpg"));
        var oldBase=await service.Prepare(false,null,default);
        Expect(oldBase.DownloadBytes==0 && oldBase.LocalCopies.Count==0,"historical neutral-slot Chinese base remains usable in place");
        var migrate=await service.Prepare(true,null,default);
        Expect(migrate.DownloadBytes==0 && migrate.LocalCopies.Count==1,"upgrade preserves neutral-slot Chinese locally before adding printings");
        await service.Install(migrate,null,default);
        Expect(File.ReadAllBytes(official).SequenceEqual(a) && File.Exists(Path.Combine(legacy,"SET/1.jpg")),"legacy original and localized official image both preserved");
        first.entry["files"][0][0]="../CustomCardImages/1.png";
        try{await service.Prepare(false,null,default);throw new Exception("Unsafe manifest accepted");}catch(InvalidDataException){}
        Console.WriteLine("PASS reject non-art destination in manifest");
    }
}
