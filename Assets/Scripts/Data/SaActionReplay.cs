using System;
using System.Collections.Generic;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

// The worker owns random draws and AI decisions. Keep the same seeded opening and
// the exact wire inputs, including grouped orders, concessions and hero passes.
internal sealed class SaReplayActions
{
    public string engine;
    public bool solo;
    internal bool AiSeat(int seat)
    {
        if(opening["aiSeats"] is JArray seats)return seats.Any(n=>(int)n==seat);
        return ((int?)opening["aiSeat"]??2)==seat;
    }
    public JObject opening;
    public List<Step> steps = new();
    internal sealed class Step
    {
        public DuelResponse input;
        public double time;
        public string check;
        public int window, voters, votes;
        public bool vote, ended;
    }

    // Mirror wire::Start and practice::Deck. Never copy server paths, room
    // identifiers, editor notes or local deck names into a shared recording.
    internal static JObject Opening(JObject source)
    {
        JObject Select(JObject obj,string keys)
        {
            var result=new JObject();
            foreach(string key in keys.Split(' '))
                if(obj.TryGetValue(key,out var value))result[key]=value;
            return result;
        }
        var start=Select(source,"session seed formatId twoHeadedGiant noShuffle useAnte commanderEvent aiSeats aiSeat firstPlayerSeat startingLife expedition puzzle");
        if(source["sessionOptions"] is JObject settings)
            start["sessionOptions"]=Select(settings,"physicalShuffle skipDeckCheck commanderDraft minimumMainDeckSize maximumSideboardSize");
        var decks=new JArray();
        if(source["decks"] is not JArray entries || !ReplayRepository.ValidPlayerCount(entries.Count))
            throw new InvalidDataException("录像开局席位无效。");
        foreach(var player in entries)
        {
            if(player is not JObject obj)throw new InvalidDataException("录像牌组无效。");
            var deck=Select(obj,"planes schemes vanguards conspiracies conspiracyNames attractions attractionDeck contraptions contraptionDeck commanderColors draftSetup crypticSpiresColors mainOrder cards sideboard companion commanders");
            foreach(var key in new[]{"cards","sideboard","commanders","companion"})
            {
                const string fields="setCode collectorNumber count";
                if(deck[key] is JObject card)deck[key]=Select(card,fields);
                if(deck[key] is not JArray list)continue;
                long total=0;
                for(int i=0;i<list.Count;i++)
                {
                    if(list[i] is not JObject entry || entry["count"]?.Type!=JTokenType.Integer ||
                        (long)entry["count"]<0 || (total+= (long)entry["count"])>100000)
                        throw new InvalidDataException("录像牌组数量无效。");
                    list[i]=Select(entry,fields);
                }
            }
            decks.Add(deck);
        }
        start["decks"]=decks;
        return start;
    }
}

internal sealed class SaReplayRecorder : IDisposable
{
    readonly MatchReplay metadata;
    readonly SaReplayActions log=new();
    double start=-1;
    int count;
    bool closed;
    public SaReplayRecorder(string id,string opening)
    {
        metadata=new MatchReplay{matchId=id,startedUtc=DateTime.UtcNow.ToString("O"),actions=log};
        log.engine=SaRuntimeFiles.Protocol;
        var startData=JObject.Parse(opening);
        log.opening=SaReplayActions.Opening(startData);
        log.solo=(bool?)startData["localPractice"]==true && startData["aiSeats"] is JArray bots
            && bots.Count+1==((JArray)log.opening["decks"]).Count;
    }
    internal static void ProjectRequest(DuelSeatView seatView,DuelRequest request)
    {
        if (seatView.commanderEvent == OnlineRoomConfig.Loki)
        {
            // Only the public combat step and actor are shared.
            seatView.heroCombatChoice = request.selectionPurpose == "combatDamage" ? "damage" :
                request.kind == "InputAttack" ? "attack" : request.kind == "InputBlock" ? "block" : null;
            seatView.heroCombatSeat = seatView.heroCombatChoice == null ? 0 : request.seat;
        }
        seatView.awaitingInput = request.seat == seatView.seat;
        seatView.request = seatView.awaitingInput ? request : null;
    }
    public void Input(DuelResponse response)
    {
        if(!closed)log.steps.Add(new SaReplayActions.Step { input=response });
    }
    public void Record(double seconds,DuelWireMessage message)
        => Mark(seconds,message.views[0],Signature(message),message.type=="ended");
    public void Vote(double seconds,DuelSeatView board)=>Mark(seconds,board,null,false);
    void Mark(double seconds,DuelSeatView board,string check,bool ended)
    {
        if(closed)return;
        if(start<0)start=seconds;
        metadata.previewDuration=seconds-start;
        log.steps.Add(new SaReplayActions.Step{time=seconds-start,window=board.heroVoteWindow,
            voters=board.heroVoters,votes=board.heroVotes,check=check,vote=check==null,ended=ended});
        count++;
    }
    public RecordedMatchReplay Complete(string[] players,int game,int bestOf,int winner,string reason)
    {
        if(closed)throw new InvalidOperationException("录像已经结束。");
        closed=true;
        metadata.players=players;metadata.gameNumber=game;metadata.bestOf=bestOf;
        metadata.winnerSeat=winner;metadata.reason=reason;
        return new RecordedMatchReplay(metadata,null,count,metadata.previewDuration);
    }
    public void Dispose()=>closed=true;

    // Stable across Windows/Linux. Detect rule or AI drift before presenting a
    // different game. No serialized views, localized text or process hash codes.
    internal static string Signature(DuelWireMessage message)
    {
        ulong hash=14695981039346656037UL;
        void Add(long value)=>hash=unchecked((hash^(ulong)value)*1099511628211UL);
        void Text(string s){Add(s?.Length??-1);if(s!=null)foreach(char c in s)Add(c);}
        void Cards(DuelCardView[] cards)
        {
            Add(cards?.Length??0);
            if(cards==null)return;
            foreach(var c in cards)
            {
                if(c==null){Add(-1);continue;}
                Add(c.id);Text(c.name);Text(c.printingKey);Add(c.power);Add(c.toughness);Add(c.damage);
                Add(c.tapped?1:0);Add(c.attacking?1:0);Add(c.blocking?1:0);
            }
        }
        Text(message.type);Add(message.winnerSeat);
        if(message.winnerSeats!=null)foreach(var seat in message.winnerSeats)Add(seat);
        if(message.request is DuelRequest r)
        {
            Add(r.requestId);Add(r.seat);Text(r.kind);
            if(r.options!=null)foreach(var option in r.options){Text(option.id);Add(option.disabled?1:0);}
        }
        var view=message.views[0];
        Add(view.turn);Add(view.turnSeat);Add(view.prioritySeat);Text(view.phase);Add(view.stackCount);
        foreach(var v in message.views)
        {
            var p=v.players[v.seat-1];
            Add(p.life);Add(p.handCount);Add(p.libraryCount);Add(p.exileCount);
            Cards(p.hand);Cards(p.battlefield);Cards(p.graveyardCards);Cards(p.exileCards);Cards(p.reviewLibrary);
        }
        return hash.ToString("x16");
    }
}

// Playback can start on the first verified decision. The immutable schedule
// allows seeking ahead without exposing unverified data to the battlefield.
internal sealed class ReplayFeed
{
    internal double[] times;
    // Snapshot archives have a duration in the header but no frame schedule.
    // Publish only the validated prefix while the rest is still being read.
    internal volatile bool readingSnapshots;
    internal volatile int available;
    internal volatile string failure;
    internal readonly CancellationTokenSource stop=new();
    internal readonly TaskCompletionSource<MatchReplay> ready=new(TaskCreationOptions.RunContinuationsAsynchronously);
    internal Task producer;
    int closed;
    internal void Close(ReplaySeekCache cache)
    {
        if(Interlocked.Exchange(ref closed,1)!=0)return;
        stop.Cancel();
        producer.ContinueWith(_=>{cache?.Dispose();stop.Dispose();},CancellationToken.None,
            TaskContinuationOptions.ExecuteSynchronously,TaskScheduler.Default);
    }
}

public static partial class ReplayRepository
{
    internal static async Task<MatchReplay> OpenForPlayback(string path,CancellationToken cancel)
    {
        var feed=new ReplayFeed();
        var interrupt=cancel.Register(feed.stop.Cancel);
        feed.producer=Task.Run(()=>{
            try
            {
                using var input=ReplayPayload.OpenRead(path);
                if(input.Length>MaxFileBytes)throw new InvalidDataException("录像文件过大。");
                feed.stop.Token.ThrowIfCancellationRequested();
                if(!ReadMagic(input))
                {
                    var archive=ReadArchive(input,feed.stop.Token,input.Length>128*1024,feed);
                    feed.readingSnapshots=false;
                    feed.ready.TrySetResult(archive);
                    return;
                }
                var replay=ReadActions(input);
                feed.times=replay.actions.steps.Where(s=>s.input==null).Select(s=>s.time).ToArray();
                replay.feed=feed;
                ReplayActions(replay,feed.stop.Token,null);
            }
            catch(Exception error)
            {
                if(!feed.ready.TrySetException(error))
                {
                    feed.failure=error.Message;
                    feed.readingSnapshots=false;
                }
            }
        });
        try{return await feed.ready.Task.ConfigureAwait(false);}
        finally
        {
            interrupt.Dispose();
            if(!feed.ready.Task.IsCompletedSuccessfully||feed.ready.Task.Result.feed==null)feed.stop.Dispose();
        }
    }

    static readonly byte[] ActionMagic=Encoding.ASCII.GetBytes("MTGBS1\n");
    const int MaxActionBytes=32*1024*1024;
    static string replayWorker;

    // Application.* must be accessed on the main thread, before opening
    // recordings from a background job (including the video exporter).
#if UNITY_EDITOR
    [UnityEditor.InitializeOnLoadMethod]
#endif
    [UnityEngine.RuntimeInitializeOnLoadMethod(UnityEngine.RuntimeInitializeLoadType.BeforeSceneLoad)]
    static void InitReplayWorker()=>replayWorker=OnlineMatchService.SaWorkerPath;

    internal static byte[] EncodeActions(MatchReplay replay)
    {
        using var output=new MemoryStream();
        WriteActions(output,replay);
        return output.ToArray();
    }
    internal static void WriteActions(Stream output,MatchReplay replay)
    {
        ValidateActions(replay);
        output.Write(ActionMagic,0,ActionMagic.Length);
        using var limit=new ReplayLimitStream(output,MaxFileBytes-ActionMagic.Length);
        using var zip=new GZipStream(limit,CompressionLevel.Optimal,true);
        using var bounded=new ReplayLimitStream(zip,MaxActionBytes);
        using var text=new StreamWriter(bounded,new UTF8Encoding(false));
        using var writer=new JsonTextWriter(text);
        var header=JObject.Parse(ServerSnapshotJson.Serialize(new MatchReplay {
            startedUtc=replay.startedUtc,matchId=replay.matchId,gameNumber=replay.gameNumber,
            bestOf=replay.bestOf,players=replay.players,reason=replay.reason,
            previewDuration=replay.previewDuration,winnerSeat=replay.winnerSeat
        }));
        header.Remove("frames");
        writer.WriteStartObject();
        foreach(var p in header.Properties())p.WriteTo(writer);
        writer.WritePropertyName("actions");
        JsonSerializer.Create(new JsonSerializerSettings{NullValueHandling=NullValueHandling.Ignore,
            DefaultValueHandling=DefaultValueHandling.Ignore}).Serialize(writer,replay.actions);
        writer.WriteEndObject();
    }

    static MatchReplay ReadActions(Stream input)
    {
        using var zip=new GZipStream(input,CompressionMode.Decompress);
        using var bounded=new ReplayLimitStream(zip,MaxActionBytes);
        using var text=new StreamReader(bounded,Encoding.UTF8);
        using var reader=new JsonTextReader(text){MaxDepth=64,DateParseHandling=DateParseHandling.None};
        var obj=JObject.Load(reader,new JsonLoadSettings{DuplicatePropertyNameHandling=DuplicatePropertyNameHandling.Error});
        if(reader.Read()||obj["frames"]!=null||obj["actions"] is not JObject data)
            throw new InvalidDataException("操作录像格式无效。");
        obj.Remove("actions");
        var replay=ServerSnapshotJson.Deserialize<MatchReplay>(obj.ToString(Formatting.None));
        replay.actions=data.ToObject<SaReplayActions>(JsonSerializer.Create());
        ValidateActions(replay);
        return replay;
    }

    static void ValidateActions(MatchReplay replay)
    {
        ValidateHeader(replay);
        var log=replay.actions;
        if(log?.opening==null || (string)log.opening["session"]!=replay.matchId ||
            log.opening["decks"] is not JArray decks || decks.Count!=replay.players.Length ||
            log.steps==null || log.steps.Count is <1 or >200000)throw new InvalidDataException("录像缺少开局信息或操作。");
        int count=0;
        bool ended=false;
        double previous=-1;
        foreach(var step in log.steps)
        {
            if(ended||step==null)throw new InvalidDataException("录像含多余操作。");
            if(step.input is DuelResponse cmd)
            {
                if(cmd.session!=replay.matchId || cmd.type is not ("respond" or "concede") ||
                    cmd.seat<1||cmd.seat>decks.Count||cmd.type=="respond"&&string.IsNullOrEmpty(cmd.option))
                    throw new InvalidDataException("录像中的操作无效。");
                continue;
            }
            if(!ValidTime(step.time)||step.time<previous||step.time>86400||++count>100000||
                (step.vote ? count==1||step.ended : step.check?.Length!=16))
                throw new InvalidDataException("操作录像时间轴无效。");
            previous=step.time;
            ended=step.ended;
        }
        if(count==0||previous!=replay.previewDuration)throw new InvalidDataException("操作录像不完整。");
    }

    static MatchReplay ReplayActions(MatchReplay replay,CancellationToken cancel,Action<int> progress)
    {
        cancel.ThrowIfCancellationRequested();
        var log=replay.actions;
        var opening=SaReplayActions.Opening(log.opening);
        progress?.Invoke(0);
        try
        {
            return WithWorker(opening,cancel,(process,timeout)=>
            {
                if(replay.feed!=null||log.steps.Count>128)replay.cache=new ReplaySeekCache(cancel,replay.feed!=null);
                DuelSeatView[] views=null;
                int index=0,last=0;
                timeout.CancelAfter(60000);
                foreach(var step in log.steps)
                {
                    cancel.ThrowIfCancellationRequested();
                    int percent=++index*100/log.steps.Count;
                    if(percent!=last){progress?.Invoke(percent);last=percent;}
                    if(step.input!=null)
                    {
                        process.StandardInput.WriteLine(ServerSnapshotJson.Serialize(step.input));
                        process.StandardInput.Flush();
                        continue;
                    }
                    if(step.vote)
                    {
                        // Keep previous frames immutable when the server alone
                        // changes a vote without requesting a new SA projection.
                        if(replay.cache==null)views=ServerSnapshotJson.Deserialize<DuelSeatView[]>(ServerSnapshotJson.Serialize(views));
                    }
                    else
                    {
                        DuelWireMessage message;
                        while(true)
                        {
                            string line=process.StandardOutput.ReadLine();
                            cancel.ThrowIfCancellationRequested();
                            if(timeout.IsCancellationRequested)throw new InvalidDataException("本地 SA 重演超时。");
                            if(line==null)throw new InvalidDataException($"SA 在第 {index} 步退出，请检查录像与本地引擎版本。");
                            if(line.StartsWith("@audit ",StringComparison.Ordinal))continue;
                            message=ServerSnapshotJson.Deserialize<DuelWireMessage>(line);
                            if(message?.session!=replay.matchId)throw new InvalidDataException("重演对局编号不符。");
                            if(message.type=="accepted"||message.type=="rejected"&&message.error=="stale-request")continue;
                            if(step.ended && replay.players.Length==2 && message.type=="request")continue;
                            break;
                        }
                        views=message.views;
                        if(message.type!=(step.ended?"ended":"request") || views?.Length!=replay.players.Length ||
                            !step.ended && message.request==null || SaReplayRecorder.Signature(message)!=step.check)
                            throw new InvalidDataException($"第 {index} 步与原对局不符，已停止重演。请检查引擎版本（原局 {log.engine??"SA"}，本地 {SaRuntimeFiles.Protocol}）和卡库。");
                        foreach(var v in views)
                        {
                            foreach(var player in v.players)player.reviewLibrary=null;
                            if(!step.ended)SaReplayRecorder.ProjectRequest(v,message.request);
                            else
                            {
                                v.request=null;v.awaitingInput=v.inputPending=false;
                                if(message.winnerSeats?.Length>0)v.winnerSeats=message.winnerSeats;
                            }
                        }
                    }
                    foreach(var v in views){v.heroVoteWindow=step.window;v.heroVoters=step.voters;v.heroVotes=step.votes;}
                    var frame=new ReplayFrame{time=step.time,views=views};
                    ValidateFrame(frame,-1,replay.players.Length);
                    if(replay.cache!=null)replay.cache.Add(frame);
                    else replay.frames.Add(frame);
                    if(replay.feed is ReplayFeed feed)
                    {
                        feed.available=replay.cache.Count;
                        if(feed.available==1)feed.ready.SetResult(replay);
                    }
                    timeout.CancelAfter(60000);
                }
                Validate(replay);
                return replay;
            });
        }
        catch
        {
            if(replay.feed==null || replay.feed.available==0)replay.cache?.Dispose();
            cancel.ThrowIfCancellationRequested();
            throw;
        }
    }

    internal static T WithWorker<T>(JObject opening,CancellationToken cancel,Func<Process,CancellationTokenSource,T> run)
    {
        var worker=replayWorker;
        if(!File.Exists(worker))throw new InvalidDataException("找不到本地 SA 对局程序，无法重演录像。");
        var directory=Path.Combine(Path.GetTempPath(),"MTGB","ReplayWork",Guid.NewGuid().ToString("N"));
        string path=Path.Combine(directory,"start.json");
        using var process=new Process{StartInfo=new ProcessStartInfo {
            FileName=worker,Arguments="\""+path+"\"",WorkingDirectory=directory,
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,
            RedirectStandardOutput=true,RedirectStandardError=true
        }};
        Utf8ProcessIO.Configure(process.StartInfo);
        process.StartInfo.EnvironmentVariables["APPDATA"]=directory;
        process.StartInfo.EnvironmentVariables["LOCALAPPDATA"]=directory;
        void Stop()
        {
            try{if(!process.HasExited)process.Kill();}
            catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
        }
        Directory.CreateDirectory(directory);
        try
        {
            File.WriteAllText(path,opening.ToString(Formatting.None),new UTF8Encoding(false));
            process.Start();
            process.BeginErrorReadLine();
            using var stop=cancel.Register(Stop);
            using var timeout=new CancellationTokenSource();
            using var watchdog=timeout.Token.Register(Stop);
            return run(process,timeout);
        }
        finally
        {
            Stop();
            try{process.WaitForExit(2000);}catch(InvalidOperationException){}
            try{File.Delete(path);Directory.Delete(directory);}
            catch(IOException){}catch(UnauthorizedAccessException){}
        }
    }
}

// Separate local worker. Only the recorded prefix is read. No commands go to
// the live room, saved replay, seek cache or campaign.
internal sealed class SaReplayBranch : IDisposable
{
    readonly CancellationTokenSource cancel=new();
    readonly BlockingCollection<DuelResponse> commands=new(1);
    readonly ConcurrentQueue<DuelWireMessage> frames=new();
    readonly Task runner;

    public SaReplayBranch(MatchReplay replay,int frame,int seat)
    {
        var log=replay.actions;
        var request=replay.Frame(frame).views[seat-1].request;
        runner=Task.Run(()=>
        {
            try
            {
                var opening=SaReplayActions.Opening(log.opening);
                var prefix=new List<DuelResponse>();
                string check=null;
                int index=0;
                foreach(var step in log.steps)
                {
                    if(step.input!=null)prefix.Add(step.input);
                    else if(index++==frame){check=step.check;break;}
                }
                if(request?.seat!=seat || check==null)throw new InvalidDataException("请选择本回合中可以操作的位置。");
                // SnapshotFields serializes public fields only. Anonymous type
                // properties would produce an empty object here.
                opening["replayBranch"]=new JObject {
                    ["seat"]=seat, ["requestId"]=request.requestId,
                    ["inputs"]=JArray.Parse(ServerSnapshotJson.Serialize(prefix)), ["solo"]=log.solo
                };
                ReplayRepository.WithWorker<bool>(opening,cancel.Token,(process,timer)=>
                {
                    bool first=true;
                    while(true)
                    {
                        timer.CancelAfter(60000);
                        string line=process.StandardOutput.ReadLine();
                        cancel.Token.ThrowIfCancellationRequested();
                        if(timer.IsCancellationRequested)throw new InvalidDataException("本地试打超时，请返回录像重试。");
                        if(line==null)throw new InvalidDataException("无法接管，请检查本地引擎版本。");
                        if(line.StartsWith("@audit ",StringComparison.Ordinal))continue;
                        var message=ServerSnapshotJson.Deserialize<DuelWireMessage>(line);
                        if(message?.session!=replay.matchId)throw new InvalidDataException("试打对局编号不符。");
                        if(message.type=="accepted")continue;
                        if(message.type=="request" && message.request?.seat==seat && message.views?.Length==replay.players.Length)
                        {
                            if(first && SaReplayRecorder.Signature(message)!=check)
                                throw new InvalidDataException("接管时局面与录像不符。");
                            var view=message.views[seat-1];
                            foreach(var player in view.players)player.reviewLibrary=null;
                            SaReplayRecorder.ProjectRequest(view,message.request);
                        }
                        else if(first||message.type!="branchEnd")throw new InvalidDataException("无法还原这一步，请换个位置重试。");
                        first=false;
                        timer.CancelAfter(Timeout.Infinite);
                        frames.Enqueue(message);
                        var input=commands.Take(cancel.Token);
                        timer.CancelAfter(60000);
                        process.StandardInput.WriteLine(ServerSnapshotJson.Serialize(input));
                        process.StandardInput.Flush();
                    }
                });
            }
            catch(Exception ex)
            {
                if(!cancel.IsCancellationRequested)
                    frames.Enqueue(new DuelWireMessage{type="branchError",error=ex is InvalidDataException?ex.Message:"无法启动本地试打。"});
            }
        });
    }
    public bool Poll(out DuelWireMessage message)=>frames.TryDequeue(out message);
    public bool Submit(DuelResponse command)=>commands.TryAdd(command);
    public void Dispose()
    {
        cancel.Cancel();
        runner.ContinueWith(_=>{commands.Dispose();cancel.Dispose();},TaskScheduler.Default);
    }
}
