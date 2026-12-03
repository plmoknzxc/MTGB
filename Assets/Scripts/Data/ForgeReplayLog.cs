using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;

// The archive contains opening registrations and the actual bridge commands. Seat projections
// only exist in the disposable seek cache built by the local engine during playback.
internal sealed class ReplayPayload : IDisposable
{
    internal readonly FileStream Stream;
    internal string Path=>Stream.Name;
    internal ReplayPayload(string directory=null){
        directory??=System.IO.Path.Combine(System.IO.Path.GetTempPath(),"MTGB","ReplayWork");
        Directory.CreateDirectory(directory);
        Stream=new FileStream(System.IO.Path.Combine(directory,Guid.NewGuid().ToString("N")+".tmp"),
            FileMode.CreateNew,FileAccess.ReadWrite,FileShare.ReadWrite|FileShare.Delete,32768,FileOptions.DeleteOnClose);
    }
    internal static FileStream OpenRead(string path)=>new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete);
    internal byte[] Bytes(){
        Stream.Flush();using var input=OpenRead(Path);using var reader=new BinaryReader(input);
        return reader.ReadBytes(checked((int)input.Length));
    }
    public void Dispose()=>Stream.Dispose();
}

internal sealed class ForgeReplayHeader{
    public MatchReplay game;
    public OnlineMatchSession.StartConfig start;
    public string catalogHash;
    public int events,frames;
}
// Per-seat presentation counters can still be updated by the departing mulligan dialog
// while Forge emits the final projections. The underlying cards and outcome remain engine-verified.
internal sealed class ReplayMulliganDisplay{
    public int[] counts,handSizes;
    public bool[] kept;
}
internal sealed class ForgeReplayEvent{
    public ReplayMulliganDisplay[] finalMulligans;
    public string kind, digest,combat;
    public ForgeResponse input;
    public int window,voters,votes,combatSeat,awaiting,pending,winner;
    public double time;
}
internal sealed class ForgeReplayLog : IDisposable
{
    internal static readonly byte[] Magic=Encoding.ASCII.GetBytes("MTGBC1\n");
    readonly ForgeReplayHeader header;
    ReplayPayload journal;
    BinaryWriter writer;
    double first=-1;
    string error;
    bool finished;
    internal ForgeReplayLog(OnlineMatchSession.StartConfig start,string catalogHash){
        start.shuffleAuditFile=null;start.roomId=null;
        header=new ForgeReplayHeader{start=start,catalogHash=catalogHash,game=new MatchReplay{matchId=start.session,startedUtc=DateTime.UtcNow.ToString("O")}};
    }
    internal static bool IsCommand(Stream input){
        input.Position=0;bool ok=true;
        foreach(var b in Magic)if(input.ReadByte()!=b){ok=false;break;}
        input.Position=0;return ok;
    }
    internal static void WriteRecord(BinaryWriter output,object value,int max){
        byte[] bytes=Encoding.UTF8.GetBytes(ServerSnapshotJson.Serialize(value));
        if(bytes.Length>max)throw new InvalidDataException("录像中的单条记录过大。");
        output.Write(bytes.Length);output.Write(bytes);
    }
    internal static T ReadRecord<T>(BinaryReader reader,int max){
        int len=reader.ReadInt32();
        if(len<=0||len>max)throw new InvalidDataException("录像记录长度无效。");
        var bytes=reader.ReadBytes(len);
        if(bytes.Length!=len)throw new EndOfStreamException("录像记录不完整。");
        return ServerSnapshotJson.Deserialize<T>(Encoding.UTF8.GetString(bytes));
    }
    internal static void ValidateBody(Stream input,ForgeReplayHeader h){
        using var zip=new GZipStream(input,CompressionMode.Decompress,true);
        using var events=new BinaryReader(zip,Encoding.UTF8,true);
        int frames=0;double previous=-1;
        for(int i=0;i<h.events;i++){
            var e=ReadRecord<ForgeReplayEvent>(events,4*1024*1024);
            if(e.kind=="input"){
                if(e.input==null||e.input.type is not ("respond" or "concede")||e.input.seat<1||e.input.seat>h.game.players.Length)
                    throw new InvalidDataException("录像操作无效。");
            }else{
                if(e.kind is not ("request" or "ended" or "repeat")||!ReplayRepository.ValidTime(e.time)||e.time<previous)
                    throw new InvalidDataException("录像时间轴无效。");
                frames++;previous=e.time;
            }
        }
        if(frames!=h.frames||previous!=h.game.previewDuration||zip.ReadByte()!=-1)
            throw new InvalidDataException("录像不完整。");
    }
    internal static ForgeReplayHeader ReadHeader(BinaryReader reader){
        if(!reader.ReadBytes(Magic.Length).SequenceEqual(Magic))throw new InvalidDataException("录像文件无效。");
        var h=ReadRecord<ForgeReplayHeader>(reader,16*1024*1024);
        ReplayRepository.ValidateHeader(h?.game);
        if(h.game.frames==null||h.game.frames.Count!=0||h.start==null||h.game.matchId!=h.start.session||h.frames<1||h.events<h.frames||
            h.start.decks?.Length!=h.game.players.Length||!ReplayRepository.ValidTime(h.game.previewDuration))
            throw new InvalidDataException("录像开局或时间轴无效。");
        return h;
    }
    // boardKey is a native JSON hash and can differ with JVM map iteration order.
    internal static string Digest(ForgeWireMessage message){
        var views=message.views??Array.Empty<ForgeSeatView>();
        var keys=views.Select(v=>v.boardKey).ToArray();
        try{foreach(var v in views)v.boardKey=null;return ServerSnapshotJson.HashFields(message);}
        finally{for(int i=0;i<views.Length;i++)views[i].boardKey=keys[i];}
    }
    void Append(ForgeReplayEvent item){
        if(finished||error!=null)return;
        try{
            if(writer==null){journal=new ReplayPayload();writer=new BinaryWriter(new GZipStream(journal.Stream,CompressionLevel.Fastest,true));}
            WriteRecord(writer,item,4*1024*1024);header.events++;
        }catch(Exception e)when(e is IOException||e is UnauthorizedAccessException||e is InvalidDataException){error=e.Message;}
    }
    internal void Input(ForgeResponse input)=>Append(new ForgeReplayEvent{kind="input",input=input});
    internal void Frame(double seconds,string kind,string digest,OnlinePlayerViewState[] views,int winner=0){
        if(finished||error!=null||views.Any(v=>v.forge?.players==null))return;
        if(first<0)first=seconds;
        var v=views[0].forge;
        var e=new ForgeReplayEvent{kind=kind,digest=digest,time=Math.Max(0,seconds-first),winner=winner,
            window=v.heroVoteWindow,voters=v.heroVoters,votes=v.heroVotes,combat=v.heroCombatChoice,combatSeat=v.heroCombatSeat};
        for(int i=0;i<views.Length;i++){
            if(views[i].forge.awaitingInput)e.awaiting|=1<<i;
            if(views[i].forge.inputPending)e.pending|=1<<i;
        }
        if(kind=="ended")e.finalMulligans=views.Select(p=>new ReplayMulliganDisplay{
            counts=p.forge.mulliganCounts,handSizes=p.forge.mulliganHandSizes,kept=p.forge.mulliganKept}).ToArray();
        Append(e);header.frames++;header.game.previewDuration=e.time;
    }
    internal RecordedMatchReplay Complete(string[] players,int game,int bestOf,int winner,string reason){
        if(finished)throw new InvalidOperationException("录像已经结束。");
        finished=true;
        if(error!=null)throw new IOException("录像记录失败："+error);
        writer?.Dispose();writer=null;
        header.game.players=players;header.game.gameNumber=game;header.game.bestOf=bestOf;
        header.game.winnerSeat=winner;header.game.reason=reason;
        var result=new RecordedMatchReplay(header,journal);journal=null;return result;
    }
    public void Dispose(){try{writer?.Dispose();}finally{journal?.Dispose();}}
}

internal sealed class ReplaySeekCache : IDisposable
{
    readonly ReplayPayload data=new();
    readonly List<(double time,long offset,int bytes,int restart)> index=new();
    ReplayFrame cached;
    int last=-1;
    internal int Count=>index.Count;
    internal double Time(int i)=>index[i].time;
    internal int RestartAt(int i)=>index[i].restart;
    internal void Add(ReplayFrame frame){
        long offset=data.Stream.Position;
        using(var zip=new GZipStream(data.Stream,CompressionLevel.Fastest,true))
        using(var text=new StreamWriter(zip,new UTF8Encoding(false),32768))text.Write(ServerSnapshotJson.SerializeReplayFrame(frame));
        index.Add((frame.time,offset,checked((int)(data.Stream.Position-offset)),frame.views[0].restartRevision));
    }
    internal ReplayFrame Get(int i){
        if(last==i)return cached;
        var entry=index[i];data.Stream.Position=entry.offset;
        using var reader=new BinaryReader(data.Stream,Encoding.UTF8,true);
        using var src=new MemoryStream(reader.ReadBytes(entry.bytes));
        using var zip=new GZipStream(src,CompressionMode.Decompress);
        using var text=new StreamReader(zip);
        cached=ServerSnapshotJson.ReadFrom<ReplayFrame>(text);last=i;return cached;
    }
    public void Dispose()=>data.Dispose();
}
