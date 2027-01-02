using System.Diagnostics;
using System.IO.Compression;
using Newtonsoft.Json.Linq;

static class ClientPatchTests
{
    internal static async Task Run(string work,string[] roots)
    {
        var installed = Path.Combine(work,"installed");
        var build = Path.Combine(work,"build");
        const string versionFile = "MTGB_Data/mtgb-version.txt";
        const string assembly = "MTGB_Data/Managed/Assembly-CSharp.dll";
        void Write(string directory,string name,string value){
            string path=Path.Combine(directory,name);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(path,value);
        }
        foreach(string dir in new[]{installed,build}){
            foreach(string file in new[]{"MTGB.exe","UnityPlayer.dll","MTGB_Data/globalgamemanagers",assembly,
                "MTGB_Data/StreamingAssets/InstallClientUpdate.ps1","MonoBleedingEdge/EmbedRuntime/mono-2.0-bdwgc.dll",
                "MTGB_Data/retired.txt"}.Concat(ClientReleaseUpdate.BattleFiles))
                Write(dir,file,file);
            Write(dir,versionFile,"2.0.3");
            Write(dir,"MTGB_Data/StreamingAssets/"+ClientReleaseUpdate.FileList,string.Join("\n",roots));
        }
        Write(installed,"Decks/player.txt","user");
        void Pack(string destination,params string[] flags){
            var start=new ProcessStartInfo("python"){UseShellExecute=false};
            foreach(string arg in new[]{"Tools/Release/Pack-ClientUpdate.py",build,destination,"--mirror-manifest"}.Concat(flags))
                start.ArgumentList.Add(arg);
            using var process=Process.Start(start)!;
            process.WaitForExit();
            if(process.ExitCode!=0)throw new Exception("Patch packer failed");
        }
        var full=Path.Combine(work,"full");
        Pack(full);
        File.Delete(Path.Combine(build,"MTGB_Data/retired.txt"));
        Write(build,assembly,"new-assembly");
        Write(build,versionFile,"2.0.4");
        Write(build,"MTGB_Data/new.txt","added");
        var v4=Path.Combine(work,"v4");
        Pack(v4,"--base",Path.Combine(full,ClientReleaseUpdate.AssetName),"--history",Path.Combine(full,"releases.json"));
        var patch=Directory.GetFiles(v4,"*.zip").Single();
        using(var archive=ZipFile.OpenRead(patch)){
            if(archive.Entries.Count!=4 || archive.GetEntry("MTGB.exe")!=null)throw new Exception("Patch includes unchanged files");
        }
        Write(build,versionFile,"2.0.5");
        var v5=Path.Combine(work,"v5");
        Pack(v5,"--base",patch,"--history",Path.Combine(v4,"releases.json"));
        var releases=JArray.Parse(File.ReadAllText(Path.Combine(v5,"releases.json")));
        var update=ClientReleaseUpdate.Newest(releases,new Version("2.0.3"),null);
        if(!update.IsPatch || update.Version!=new Version("2.0.4") ||
            ClientReleaseUpdate.Newest(releases,new Version("2.0.4"),null).Version!=new Version("2.0.5") ||
            ClientReleaseUpdate.Newest(releases,new Version("2.0.2"),null).IsPatch)
            throw new Exception("Patch chain selection failed");
        var bytes=File.ReadAllBytes(patch);
        var hosts=new List<string>();
        using var http=new HttpClient(new Reply(request=>{
            hosts.Add(request.RequestUri!.Host);
            if(!request.RequestUri.AbsolutePath.EndsWith(Path.GetFileName(patch)))throw new Exception("Wrong patch URL");
            if(request.RequestUri.Host=="github.com")throw new HttpRequestException("Unavailable");
            return new ByteArrayContent(bytes);
        }));
        var stage=Directory.CreateDirectory(Path.Combine(installed,"stage")).FullName;
        await update.PrepareAsync(stage,roots,new Progress<string>(),CancellationToken.None,http);
        string payload=Path.Combine(stage,"payload");
        if(!hosts.SequenceEqual(new[]{"github.com","r2.example.test"}) ||
            File.Exists(Path.Combine(payload,"MTGB_Data/retired.txt")) || Directory.Exists(Path.Combine(payload,"Decks")) ||
            File.ReadAllText(Path.Combine(payload,assembly))!="new-assembly" ||
            File.ReadAllText(Path.Combine(payload,"MTGB_Data/new.txt"))!="added" ||
            File.ReadAllText(Path.Combine(payload,"MTGB.exe"))!="MTGB.exe")
            throw new Exception("Patch payload mismatch");
        var chain=ClientReleaseUpdate.Plan(releases,new Version("2.0.3"));
        var second=Directory.GetFiles(v5,"*.zip").Single();
        if(chain.Version!=new Version("2.0.5") || chain.StepCount!=2 ||
            chain.DownloadBytes!=bytes.Length+new FileInfo(second).Length)throw new Exception("Incomplete plan");
        var requested=new List<string>();
        using var chainedHttp=new HttpClient(new Reply(request=>{
            var file=Path.GetFileName(request.RequestUri!.AbsolutePath);
            requested.Add(file);
            return new ByteArrayContent(File.ReadAllBytes(file==Path.GetFileName(patch)?patch:second));
        }));
        var chainStage=Directory.CreateDirectory(Path.Combine(installed,"chain")).FullName;
        await chain.PrepareAsync(chainStage,roots,new Progress<string>(),CancellationToken.None,chainedHttp);
        if(!requested.SequenceEqual(new[]{Path.GetFileName(patch),Path.GetFileName(second)}) ||
            Path.Exists(Path.Combine(chainStage,"step-1")) ||
            File.ReadAllText(Path.Combine(chainStage,"payload",versionFile))!="2.0.5" ||
            File.ReadAllText(Path.Combine(chainStage,"payload",assembly))!="new-assembly" ||
            File.ReadAllText(Path.Combine(installed,versionFile))!="2.0.3")
            throw new Exception("Multi-step preparation did not stage a single final installation");

        // Upgrade a pre-SA base, then feed the resulting patch to the next pack operation.
        // No engine bytes are ever stored in either archive.
        var oldPackage=Path.Combine(work,"old.zip");
        using(var fixture=ZipFile.Open(oldPackage,ZipArchiveMode.Create)){
            void Add(string name,string text){
                using var writer=new StreamWriter(fixture.CreateEntry(name).Open());
                writer.Write(text);
            }
            Add(versionFile,"2.0.3");
            Add(LegacyClientRetirement.Metadata,"old");
            Add(LegacyClientRetirement.Launcher,"binary");
            Add("ForgeRuntime/unused.txt","remove");
        }
        var cross=Path.Combine(work,"cross");
        Pack(cross,"--base",oldPackage,"--history",Path.Combine(full,"releases.json"));
        var crossZip=Directory.GetFiles(cross,"*.zip").Single();
        var migrated=Path.Combine(work,"migrated");
        ClientReleaseUpdate.ExtractPatch(crossZip,migrated,installed,new Version("2.0.3"),new Version("2.0.5"),
            roots,CancellationToken.None);
        Write(build,versionFile,"2.0.6");
        var after=Path.Combine(work,"after");
        Pack(after,"--base",crossZip,"--history",Path.Combine(cross,"releases.json"));
        var afterZip=Directory.GetFiles(after,"*.zip").Single();
        var current=Path.Combine(work,"current");
        ClientReleaseUpdate.ExtractPatch(afterZip,current,migrated,new Version("2.0.5"),new Version("2.0.6"),
            roots,CancellationToken.None);
        foreach(string file in new[]{crossZip,afterZip}){
            using var z=ZipFile.OpenRead(file);
            if(z.Entries.Any(e=>e.FullName.StartsWith("ForgeRuntime/")) ||
               z.GetEntry(LegacyClientRetirement.Record)==null)throw new Exception("Unexpected transition content");
            using var stream=new StreamReader(z.GetEntry("mtgb-patch.json")!.Open());
            var index=JObject.Parse(stream.ReadToEnd());
            if((int?)index["legacyBase"]!=1 || ((JArray)index["files"]!).Count(
                row=>((string)row[0]!).StartsWith("ForgeRuntime/"))!=2)
                throw new Exception("Incomplete transition metadata");
        }
        if(Directory.Exists(Path.Combine(current,"ForgeRuntime")) || Directory.Exists(Path.Combine(migrated,"ForgeRuntime")))
            throw new Exception("New client reintroduced an old file");

        // A pre-SA updater copies only the two local files listed in the patch.
        Write(current,LegacyClientRetirement.Metadata,"old");
        Write(current,LegacyClientRetirement.Launcher,"changed");
        if(LegacyClientRetirement.Finish(current))throw new Exception("Modified file retired");
        Write(current,LegacyClientRetirement.Launcher,"binary");
        Write(current,"ForgeRuntime/user.txt","personal");
        if(LegacyClientRetirement.Finish(current))throw new Exception("Unexpected directory retired");
        File.Delete(Path.Combine(current,"ForgeRuntime/user.txt"));
        Write(current,"Replays/old.rep","original");
        Write(current,"CardImages/local.png","local");
        Write(current,"Decks/saved.mdk","user");
        if(!LegacyClientRetirement.Finish(current) || LegacyClientRetirement.Finish(current) ||
           Directory.Exists(Path.Combine(current,"ForgeRuntime")) ||
           File.ReadAllText(Path.Combine(current,"Replays/old.rep"))!="original" ||
           File.ReadAllText(Path.Combine(current,"CardImages/local.png"))!="local" ||
           File.ReadAllText(Path.Combine(current,"Decks/saved.mdk"))!="user")
            throw new Exception("Retirement was not isolated");
        Console.WriteLine("PASS pre-SA transition, local reuse, protected user files, next update and repeat startup");
        using var brokenSecond=new HttpClient(new Reply(request=>new ByteArrayContent(bytes)));
        var failStage=Directory.CreateDirectory(Path.Combine(installed,"failed-chain")).FullName;
        try{
            await chain.PrepareAsync(failStage,roots,new Progress<string>(),CancellationToken.None,brokenSecond);
            throw new Exception("Damaged second step accepted");
        }catch(InvalidDataException){}
        if(Directory.Exists(Path.Combine(failStage,"payload")) ||
            File.ReadAllText(Path.Combine(installed,versionFile))!="2.0.3")
            throw new Exception("Failed second download modified installation");
        Console.WriteLine("PASS two incremental hops in one action and failure before installation");
        Write(installed,"MTGB.exe","damaged");
        try{
            ClientReleaseUpdate.ExtractPatch(patch,Path.Combine(work,"rejected"),installed,new Version("2.0.3"),
                new Version("2.0.4"),roots,CancellationToken.None);
            throw new Exception("Damaged baseline accepted");
        }catch(InvalidDataException){}
        if(File.ReadAllText(Path.Combine(installed,"Decks/player.txt"))!="user" ||
            File.ReadAllText(Path.Combine(installed,versionFile))!="2.0.3")throw new Exception("Install mutated before commit");
        Console.WriteLine("PASS full bootstrap, two patch-only releases, mirror download, file reuse, additions, retirement and damaged baseline");
    }
}
