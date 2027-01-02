using System.Net;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using Newtonsoft.Json.Linq;

internal static class DownloadRouteTests
{
    const string Origin = "39.96.209.123";
    const string Prefix = "/updates/routes/v1/";

    sealed class Handler(Func<HttpRequestMessage,HttpResponseMessage> reply) : HttpMessageHandler
    {
        protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request,CancellationToken token)
        {
            token.ThrowIfCancellationRequested();
            return Task.FromResult(reply(request));
        }
    }

    static void Check(bool ok,string what)
    {
        if (!ok) throw new Exception(what);
    }

    static HttpResponseMessage Json(JToken data) => new(HttpStatusCode.OK) { Content=new StringContent(data.ToString()) };

    internal static JObject Policy(string path,params string[] ids) => new() {
        ["v"]=1,["path"]=path,["race"]=false,["checkSeconds"]=2,["switchPercent"]=20,["slowKiBps"]=0,
        ["sources"]=new JArray(ids.Select(id=>new JObject{
            ["id"]=id,["url"]=(id=="github"?"https://github.com/":"https://"+id+".example.test/")+path+"?expires=900&sig=test%2B1"
        }))
    };

    internal static async Task Run(string work,string[] roots,byte[] bytes,JArray releases)
    {
        var token=CancellationToken.None;
        var calls=new List<string>();
        var version=new Version("2.0.0");
        string path="v2.10.0/"+ClientReleaseUpdate.AssetName;
        using var http=new HttpClient(new Handler(req=>{
            var u=req.RequestUri!;
            calls.Add(u.Host);
            if (u.AbsolutePath=="/updates/releases.json") return Json(releases);
            if (u.AbsolutePath==Prefix+path) return Json(Policy(path,"r2","github","cdn"));
            if (u.Host=="r2.example.test" || u.Host=="github.com") return new HttpResponseMessage(HttpStatusCode.Forbidden);
            Check(u.Host=="cdn.example.test" && u.AbsolutePath=="/"+path,"unexpected fallback URL");
            return new HttpResponseMessage(HttpStatusCode.OK){Content=new ByteArrayContent(bytes)};
        }));
        var update=await ClientReleaseUpdate.CheckAsync(version,token,http);
        await update.PrepareAsync(Directory.CreateDirectory(Path.Combine(work,"routing")).FullName,roots,new Progress<string>(),token,http);
        Check(calls.SequenceEqual(new[]{Origin,Origin,"r2.example.test","github.com","cdn.example.test"}),"server first, two broken sources then third");
        Console.WriteLine("PASS server-directed update, expired R2 link and third source fallback");

        foreach (var failure in new[]{"absent","retired","outage","bad-policy"}){
            int attempts=0;
            using var blocked=new HttpClient(new Handler(req=>{
                attempts++;
                Check(req.RequestUri!.Host==Origin && req.RequestUri.AbsolutePath==Prefix+path,"undeclared ZIP request");
                if(failure=="outage")throw new HttpRequestException("routes offline");
                if(failure=="retired")return Json(Policy(path,"server"));
                if(failure=="bad-policy")return Json(Policy(path));
                return new HttpResponseMessage(HttpStatusCode.NotFound);
            }));
            try{
                await update.PrepareAsync(Directory.CreateDirectory(Path.Combine(work,"blocked-"+failure)).FullName,
                    roots,new Progress<string>(),token,blocked);
                throw new Exception("download without policy");
            }catch(HttpRequestException){Check(attempts==1,"implicit legacy fallback");}
            Console.WriteLine("PASS no legacy ZIP on "+failure);
        }
        byte[] part=new byte[512*1024];
        new Random(7).NextBytes(part);
        var id=Convert.ToHexString(SHA256.HashData(part)).ToLowerInvariant();
        string shard="art/"+id+".zip";
        foreach(string mode in new[]{"direct","reorder","resume","http","loopback","wrong-path","duplicate","wrong-type","bad-range","malformed","oversize","old","retired","github"})
        {
            int attempt=0;
            calls.Clear();
            using var artClient=new HttpClient(new Handler(req=>{
                var u=req.RequestUri!;
                if(u.AbsolutePath==Prefix+shard){
                    Check(u.Host==Origin,"policy fetched from untrusted host");
                    attempt++;
                    var p=Policy(shard,"r2","cdn");
                    switch(mode){
                        case "reorder": p=Policy(shard,"cdn");break;
                        case "retired": p=Policy(shard,"server");break;
                        case "github": p=Policy(shard,"github");break;
                        case "http": p["sources"][0]["url"]="http://bad.example.test"; break;
                        case "loopback": p["sources"][0]["url"]="https://127.0.0.1";break;
                        case "wrong-path": p["path"]="other.zip";break;
                        case "duplicate": p["sources"][0]["id"]="cdn";break;
                        case "wrong-type": p["sources"][0]["url"]=new JArray();break;
                        case "bad-range": p["checkSeconds"]=0;break;
                        case "malformed":return new HttpResponseMessage(HttpStatusCode.OK){Content=new StringContent("???")};
                        case "oversize":p["name"]=new string('x',40000);break;
                        case "old":return new HttpResponseMessage(HttpStatusCode.NotFound);
                    }
                    return Json(p);
                }
                calls.Add(u.Host);
                if(u.Host!=Origin) Check(u.Query=="?expires=900&sig=test%2B1","signed URL changed");
                if(mode=="resume" && calls.Count==1){
                    var truncated=new ByteArrayContent(part,0,32000);
                    truncated.Headers.ContentLength=part.Length;
                    return new HttpResponseMessage(HttpStatusCode.OK){Content=truncated};
                }
                if(mode=="resume"){
                    Check(req.Headers.Range?.Ranges.Single().From==32000,"partial file reset");
                    var data=new ByteArrayContent(part,32000,part.Length-32000);
                    data.Headers.ContentRange=new ContentRangeHeaderValue(32000,part.Length-1,part.Length);
                    return new HttpResponseMessage(HttpStatusCode.PartialContent){Content=data};
                }
                return new HttpResponseMessage(HttpStatusCode.OK){Content=new ByteArrayContent(part)};
            }));
            using var output=new MemoryStream();
            try{
                await ClientReleaseUpdate.DownloadArtwork(id,output,part.Length,null,token,artClient);
            }catch(HttpRequestException) when(mode is not ("direct" or "reorder" or "resume")){
                Check(attempt==1 && calls.Count==0 && output.Length==0,"unexpected legacy request "+mode);
                Console.WriteLine("PASS rejected artwork route "+mode);
                continue;
            }
            var expected=mode switch {
                "direct"=>new[]{"r2.example.test"},"reorder"=>new[]{"cdn.example.test"},
                "resume"=>new[]{"r2.example.test","cdn.example.test"},_=>throw new Exception("unexpected success "+mode)
            };
            Check(attempt==1 && calls.SequenceEqual(expected) && part.SequenceEqual(output.ToArray()),mode);
            Console.WriteLine("PASS artwork route "+mode);
        }
    }
}
