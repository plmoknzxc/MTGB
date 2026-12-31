using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using Newtonsoft.Json;
using System.Text;

internal sealed class ReplayPayload : IDisposable
{
    internal readonly FileStream Stream;
    internal string archive;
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

// Keep the full boards on disk. Seeks only need a compact, seat-specific history
// for skipped frames. Repeated notices in the rolling log share the first entry.
internal sealed class ReplaySeekCache : JsonConverter, IDisposable
{
    readonly ReplayPayload data=new();
    readonly List<(double time,long offset,int bytes,int[] restart,DuelSeatView[] history)> index=new();
    readonly Dictionary<long,DuelNotice>[] notices=new Dictionary<long,DuelNotice>[ReplayRepository.MaxPlayers];
    internal Action<int> Published;
    readonly bool keepHistory;
    ReplayFrame cached;
    int last=-1;
    internal int Count {get{lock(index)return index.Count;}}
    internal double Time(int i){lock(index)return index[i].time;}
    readonly System.Threading.CancellationToken cancel;
    internal int Seats { get; private set; }
    internal ReplaySeekCache(System.Threading.CancellationToken cancellation,bool keepHistory=false)
    {cancel=cancellation;this.keepHistory=keepHistory;}
    internal int RestartAt(int i,int seat){lock(index)return index[i].restart[seat-1];}
    internal DuelSeatView HistoryAt(int i,int seat){lock(index)return index[i].history?[seat-1];}

    DuelSeatView[] History(ReplayFrame frame)
    {
        // Bound retained object graphs even for pathological imported timelines.
        if(!keepHistory || Count>=4096)return null;
        var result=new DuelSeatView[frame.views.Length];
        for(int n=0;n<result.Length;n++)
        {
            var v=frame.views[n];
            var known=notices[n]??=new Dictionary<long,DuelNotice>();
            if(Count>0 && RestartAt(Count-1,n+1)!=v.restartRevision)known.Clear();
            if(v.players.Length>ReplayRepository.MaxPlayers || v.notices?.Length>256 || v.stackItems?.Length>256)return null;
            var events=v.notices==null?null:Array.ConvertAll(v.notices,notice=>{
                if(notice==null || known.Count>=8192)return notice;
                if(known.TryGetValue(notice.id,out var saved))return saved;
                return known[notice.id]=notice;
            });
            result[n]=new DuelSeatView {
                seat=v.seat,turn=v.turn,turnSeat=v.turnSeat,phase=v.phase,notices=events,
                stackItems=v.stackItems==null?null:Array.ConvertAll(v.stackItems,s=>s==null?null:
                    new DuelStackItem{id=s.id,controllerSeat=s.controllerSeat,kind=s.kind,source=s.source}),
                players=Array.ConvertAll(v.players,p=>p==null?null:
                    new DuelPlayerView{seat=p.seat,life=p.life,usableSourceIds=p.usableSourceIds})
            };
        }
        return result;
    }
    public override bool CanConvert(Type type) => type == typeof(List<ReplayFrame>);
    public override object ReadJson(JsonReader reader,Type type,object existing,JsonSerializer serializer)
    {
        if(reader.TokenType != JsonToken.StartArray || Count!=0)
            throw new InvalidDataException("录像时间轴无效。");
        while(reader.Read() && reader.TokenType!=JsonToken.EndArray)
        {
            cancel.ThrowIfCancellationRequested();
            if (Count>=100000 || reader.TokenType!=JsonToken.StartObject)
                throw new InvalidDataException("录像时间轴无效。");
            var frame=serializer.Deserialize<ReplayFrame>(reader);
            if(Count==0) Seats=frame?.views?.Length??0;
            ReplayRepository.ValidateFrame(frame,Count==0 ? -1 : Time(Count-1),Seats);
            Add(frame);
            Published?.Invoke(Count);
        }
        if(reader.TokenType!=JsonToken.EndArray) throw new InvalidDataException("录像内容不完整。");
        return new List<ReplayFrame>();
    }
    public override void WriteJson(JsonWriter writer,object value,JsonSerializer serializer)
    {
        writer.WriteStartArray();
        for (int i=0;i<Count;i++) writer.WriteRawValue(ServerSnapshotJson.SerializeReplayFrame(Get(i)));
        writer.WriteEndArray();
    }

    internal void Add(ReplayFrame frame)
    {
        if(Count==0)Seats=frame.views.Length;
        using var buffer=new MemoryStream();
        using(var zip=new GZipStream(buffer,CompressionLevel.Fastest,true))
        using(var text=new StreamWriter(zip,new UTF8Encoding(false),32768))
            text.Write(ServerSnapshotJson.SerializeReplayFrame(frame));
        var history=History(frame);
        lock(index)
        {
            long offset=data.Stream.Seek(0,SeekOrigin.End);
            buffer.WriteTo(data.Stream);
            index.Add((frame.time,offset,checked((int)buffer.Length),Array.ConvertAll(frame.views,v=>v.restartRevision),history));
        }
    }
    internal ReplayFrame Get(int i)
    {
        if(last==i)return cached;
        byte[] compressed;
        lock(index)
        {
            var entry=index[i];data.Stream.Position=entry.offset;
            using var reader=new BinaryReader(data.Stream,Encoding.UTF8,true);
            compressed=reader.ReadBytes(entry.bytes);
        }
        using var src=new MemoryStream(compressed);
        using var zip=new GZipStream(src,CompressionMode.Decompress);
        using var text=new StreamReader(zip);
        cached=ServerSnapshotJson.ReadFrom<ReplayFrame>(text);last=i;return cached;
    }
    public void Dispose()=>data.Dispose();
}
