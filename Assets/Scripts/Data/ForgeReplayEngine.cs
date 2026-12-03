using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Newtonsoft.Json.Linq;

internal static class ForgeReplayEngine
{
    internal static string RuntimeRoot;
#if UNITY_EDITOR
    [UnityEditor.InitializeOnLoadMethod]
#endif
    [UnityEngine.RuntimeInitializeOnLoadMethod(UnityEngine.RuntimeInitializeLoadType.BeforeSceneLoad)]
    static void Init()=>RuntimeRoot=ForgeCardCatalog.Root;

    internal static MatchReplay Play(Stream input,string runtimeRoot,CancellationToken cancel,Action<int> progress=null)
    {
        using var reader=new BinaryReader(input,Encoding.UTF8,true);
        var h=ForgeReplayLog.ReadHeader(reader);
        var runtime=ForgeCardCatalog.ReadConfigForMatch(runtimeRoot);
        // Adding unrelated cards may change the catalog fingerprint without changing this game.
        bool versionChanged=runtime.revision!=h.start.forgeRevision||runtime.catalogHash!=h.catalogHash;
        string dir=Path.Combine(Path.GetTempPath(),"MTGB","ReplayEngine",Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(dir);
        var cache=new ReplaySeekCache();
        try{
            // Only serialize the allowlisted start DTO; never honor archive-supplied filesystem paths.
            var start=JObject.Parse(ServerSnapshotJson.Serialize(h.start));
            start.Remove("shuffleAuditFile");start.Remove("roomId");
            foreach(var property in start.Properties().Where(p=>p.Value.Type==JTokenType.Null).ToArray())property.Remove();
            string config=Path.Combine(dir,"start.json");
            File.WriteAllText(config,start.ToString(Newtonsoft.Json.Formatting.None),new UTF8Encoding(false));
            string assets=Path.Combine(runtimeRoot,"assets");
            var info=new ProcessStartInfo{FileName=Path.Combine(runtimeRoot,ForgeCardCatalog.BundledJavaRelativePath),
                Arguments="-XX:CICompilerCount=2 -Djava.awt.headless=true -Dfile.encoding=UTF-8 -Dmtgb.bridge.lazyCatalog=true -Duser.home=\""+dir+"\" -cp \""+
                    Path.Combine(runtimeRoot,"classes")+Path.PathSeparator+Path.Combine(runtimeRoot,"lib/*")+"\" mtgb.bridge.ForgeBridge \""+assets+"\" \""+config+"\"",
                WorkingDirectory=assets,UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true};
            Utf8ProcessIO.Configure(info);
            info.EnvironmentVariables["APPDATA"]=dir;info.EnvironmentVariables["LOCALAPPDATA"]=dir;
            using var worker=new Process{StartInfo=info};
            worker.Start();worker.BeginErrorReadLine();
            try{
                using var abort=cancel.Register(()=>{try{if(!worker.HasExited)worker.Kill();}catch(InvalidOperationException){}});
                using var zip=new GZipStream(input,CompressionMode.Decompress,true);
                using var events=new BinaryReader(zip,Encoding.UTF8,true);
                ForgeSeatView[] views=null;ForgeRequest request=null;
                double previous=-1;int lastPercent=-1;
                for(int i=0;i<h.events;i++){
                    cancel.ThrowIfCancellationRequested();
                    int percent=(int)(100L*i/h.events);
                    if(percent!=lastPercent){progress?.Invoke(percent);lastPercent=percent;}
                    var e=ForgeReplayLog.ReadRecord<ForgeReplayEvent>(events,4*1024*1024);
                    if(e.kind=="input"){
                        if(e.input==null||e.input.type is not ("respond" or "concede")||e.input.seat<1||e.input.seat>h.game.players.Length)
                            throw new InvalidDataException("录像操作无效。");
                        e.input.session=h.start.session;
                        worker.StandardInput.WriteLine(ServerSnapshotJson.Serialize(e.input));worker.StandardInput.Flush();
                        continue;
                    }
                    if(e.kind is "request" or "ended"){
                        ForgeWireMessage msg;
                        do{
                            var line=worker.StandardOutput.ReadLineAsync();
                            if(!line.Wait(60000,cancel)||line.Result==null)throw new InvalidDataException("本地规则引擎没有返回预期局面。");
                            msg=ServerSnapshotJson.Deserialize<ForgeWireMessage>(line.Result);
                        }while(msg.type=="accepted"||msg.type=="rejected"&&msg.error=="stale-request");
                        if(msg.type=="ended"&&e.kind=="ended"&&e.finalMulligans!=null&&msg.views!=null){
                            if(e.finalMulligans.Length!=msg.views.Length)throw new InvalidDataException("录像的调度记录无效。");
                            for(int seat=0;seat<msg.views.Length;seat++){
                                var display=e.finalMulligans[seat];
                                if(display==null)throw new InvalidDataException("录像缺少调度记录。");
                                msg.views[seat].mulliganCounts=display.counts;
                                msg.views[seat].mulliganHandSizes=display.handSizes;
                                msg.views[seat].mulliganKept=display.kept;
                            }
                        }
                        if(msg.type!=e.kind||msg.session!=h.start.session||msg.winnerSeat!=e.winner||ForgeReplayLog.Digest(msg)!=e.digest)
                            throw new InvalidDataException((versionChanged?"本地卡库或规则版本已变化。":"")+"第 "+(cache.Count+1)+" 个局面与原对局不一致，已停止重演。");
                        if(msg.views!=null)views=msg.views;
                        request=msg.request;
                    }else if(e.kind!="repeat")throw new InvalidDataException("录像包含未知操作。");
                    if(views?.Length!=h.game.players.Length||!ReplayRepository.ValidTime(e.time)||e.time<previous)throw new InvalidDataException("录像时间轴无效。");
                    for(int j=0;j<views.Length;j++){
                        var v=views[j];v.heroVoteWindow=e.window;v.heroVoters=e.voters;v.heroVotes=e.votes;
                        v.heroCombatChoice=e.combat;v.heroCombatSeat=e.combatSeat;
                        v.awaitingInput=(e.awaiting&(1<<j))!=0;v.inputPending=(e.pending&(1<<j))!=0;
                        v.request=v.awaitingInput?request:null;
                    }
                    cache.Add(new ReplayFrame{time=e.time,views=views});previous=e.time;
                }
                if(cache.Count!=h.frames||previous!=h.game.previewDuration||zip.ReadByte()!=-1)throw new InvalidDataException("录像时间轴不完整。");
            }finally{
                if(!worker.HasExited)worker.Kill();
                worker.WaitForExit();
            }
            progress?.Invoke(100);h.game.cache=cache;return h.game;
        }catch(EndOfStreamException e){cache.Dispose();throw new InvalidDataException("录像内容不完整。",e);}
        catch{cache.Dispose();throw;}
        finally{if(Directory.Exists(dir))Directory.Delete(dir,true);}
    }
}
