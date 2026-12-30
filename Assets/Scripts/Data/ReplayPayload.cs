using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using Newtonsoft.Json;
using System.Text;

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

// On-disk cache for large snapshot recordings. Only the current frame stays decoded.
internal sealed class ReplaySeekCache : JsonConverter, IDisposable
{
    readonly ReplayPayload data=new();
    readonly List<(double time,long offset,int bytes,int[] restart)> index=new();
    ReplayFrame cached;
    int last=-1;
    internal int Count=>index.Count;
    internal double Time(int i)=>index[i].time;
    readonly System.Threading.CancellationToken cancel;
    internal int Seats { get; private set; }
    internal ReplaySeekCache(System.Threading.CancellationToken cancellation) => cancel=cancellation;
    internal int RestartAt(int i,int seat)=>index[i].restart[seat-1];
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

    internal void Add(ReplayFrame frame){
        long offset=data.Stream.Position;
        using(var zip=new GZipStream(data.Stream,CompressionLevel.Fastest,true))
        using(var text=new StreamWriter(zip,new UTF8Encoding(false),32768))text.Write(ServerSnapshotJson.SerializeReplayFrame(frame));
        index.Add((frame.time,offset,checked((int)(data.Stream.Position-offset)),Array.ConvertAll(frame.views,v=>v.restartRevision)));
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
