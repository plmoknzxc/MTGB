using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Text;
using UnityEngine;
using Newtonsoft.Json;

[Serializable] public sealed class ReplayFrame
{
    public double time;
    public DuelSeatView[] views;
}

[Serializable] public sealed class MatchReplay
{
    public int version = 1, gameNumber = 1, bestOf = 1, winnerSeat;
    public string matchId, startedUtc, reason;
    public string[] players;
    // Optional header field; older recordings omit it. Full playback still validates the timeline.
    public double previewDuration = -1;
    public List<ReplayFrame> frames = new List<ReplayFrame>();
    internal ReplaySeekCache cache;
    internal SaReplayActions actions;
    internal ReplayFeed feed;
    public int FrameCount=>feed?.times?.Length??feed?.available??cache?.Count??frames?.Count??0;
    internal int Available=>feed?.available??FrameCount;
    internal bool ReadingSnapshots=>feed?.readingSnapshots==true;
    public double TimeAt(int i)=>feed?.times?[i]??cache?.Time(i)??frames[i].time;
    internal int RestartAt(int i,int seat)=>cache?.RestartAt(i,seat)??frames[i].views[seat-1].restartRevision;
    internal DuelSeatView HistoryAt(int i,int seat)=>cache?.HistoryAt(i,seat)??Frame(i).views[seat-1];
    public ReplayFrame Frame(int i)=>cache?.Get(i)??frames[i];
    public double Duration=>ReadingSnapshots||FrameCount==0?Math.Max(0,previewDuration):TimeAt(FrameCount-1);
    public void ReleaseCache()
    {
        if(feed!=null){feed.Close(cache);return;}
        cache?.Dispose();cache=null;
    }
}

public static partial class ReplayRepository
{
    public const string Extension = ".mtgbr";
    internal const int MaxPlayers = 5;
    internal static bool ValidPlayerCount(int count) => count is >= 2 and <= MaxPlayers;
    public const int MaxFileBytes = 64 * 1024 * 1024;
    private const int MaxJsonBytes = 256 * 1024 * 1024;
    // Larger games are consumed one frame at a time. Keep the wire/file cap unchanged.
    internal const int MaxStreamedBytes = 1024 * 1024 * 1024;
    private static readonly byte[] Magic = Encoding.ASCII.GetBytes("MTGBR1\n");
#if UNITY_EDITOR
    internal static string ValidationDirectory;
    public static string Root => ValidationDirectory ?? Path.Combine(PrintingKeyUtility.ApplicationRoot, "Replays");
#else
    public static string Root => Path.Combine(PrintingKeyUtility.ApplicationRoot, "Replays");
#endif
    public static string VideoRoot => Path.Combine(Root, "Videos");
    public static event Action Changed;

    public static string DefaultName(MatchReplay replay)
    {
        DateTime date = DateTime.Parse(replay.startedUtc, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind);
        return date.ToLocalTime().ToString("yyyy-MM-dd HH-mm-ss", CultureInfo.InvariantCulture);
    }
    public static string[] ListFiles()
    {
        Directory.CreateDirectory(Root);
        var files = Directory.GetFiles(Root, "*" + Extension);
        Array.Sort(files, (a, b) => File.GetLastWriteTimeUtc(b).CompareTo(File.GetLastWriteTimeUtc(a)));
        return files;
    }
    public static bool Delete(string path)
    {
        string full = Path.GetFullPath(path);
        if (!string.Equals(Path.GetDirectoryName(full), Path.GetFullPath(Root), StringComparison.OrdinalIgnoreCase)
            || !string.Equals(Path.GetExtension(full), Extension, StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException("只能删除录像目录中的对局录像。");
        bool existed = File.Exists(full);
        File.Delete(full);
        Changed?.Invoke();
        return existed;
    }
    public static string Save(MatchReplay replay, string name = null, string directory = null)
    {
        return SaveBytes(Encode(replay), name ?? DefaultName(replay), directory ?? Root);
    }
    internal static void NotifyChanged()=>Changed?.Invoke();
    private static string SaveBytes(byte[] bytes, string name, string root,bool notify=true)
        =>SaveAtomic(name,root,notify,temp=>File.WriteAllBytes(temp,bytes));
    internal static string SaveFile(string source,string name,string root,bool notify=false)
        =>SaveAtomic(name,root,notify,temp=>{using var input=ReplayPayload.OpenRead(source);using var output=File.Create(temp);input.CopyTo(output);});
    private static string SaveAtomic(string name,string root,bool notify,Action<string> write)
    {
        name = (name ?? "").Trim();
        if (name.Length == 0 || name.Length > 120 || name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0
            || name == "." || name == ".." || name.EndsWith("."))
            throw new InvalidDataException("录像名称无效。");
        Directory.CreateDirectory(root);
        for (int suffix = 0; ; suffix++)
        {
            string path = Path.Combine(root, name + (suffix == 0 ? "" : " (" + suffix + ")") + Extension);
            if (File.Exists(path)) continue;
            string temp = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                write(temp);
                try { File.Move(temp, path); }
                catch (IOException) when (File.Exists(path)) { continue; }
                if(notify)Changed?.Invoke();
                return path;
            }
            finally { if (File.Exists(temp)) File.Delete(temp); }
        }
    }
    public static MatchReplay Load(string path)=>Load(path,System.Threading.CancellationToken.None);
    internal static MatchReplay Load(string path,System.Threading.CancellationToken cancel,Action<int> progress=null)
    {
        using var input=ReplayPayload.OpenRead(path);
        cancel.ThrowIfCancellationRequested();
        bool actions=ReadMagic(input);
        if (input.Length > MaxFileBytes) throw new InvalidDataException("录像文件过大。");
        if(actions)return ReplayActions(ReadActions(input),cancel,progress);
        return ReadArchive(input,cancel,input.Length > 128 * 1024);
    }

    private static MatchReplay ReadArchive(Stream input, System.Threading.CancellationToken cancel, bool useCache,ReplayFeed feed=null)
    {
        using var gzip = new GZipStream(input, CompressionMode.Decompress);
        using var jsonLimit = new ReplayLimitStream(gzip, useCache ? MaxStreamedBytes : MaxJsonBytes);
        using var reader = new StreamReader(jsonLimit, Encoding.UTF8, true, 32768, true);
        // For long games, deserialize one frame at a time into the seek cache.
        var header=useCache && feed!=null ? new MatchReplay() : null;
        var cache = useCache ? new ReplaySeekCache(cancel,feed!=null) : null;
        MatchReplay published=null;
        if(header!=null)cache.Published=count=>{
            if(count==1 && header.previewDuration>0 && header.previewDuration<=86400 && header.players!=null && header.matchId!=null && header.startedUtc!=null)
            {
                ValidateHeader(header);
                if(header.players.Length!=cache.Seats)throw new InvalidDataException("录像席位不匹配。");
                // Do not expose the mutable object being populated by Json.NET.
                published=new MatchReplay{version=header.version,matchId=header.matchId,startedUtc=header.startedUtc,
                    players=header.players,reason=header.reason,gameNumber=header.gameNumber,bestOf=header.bestOf,
                    winnerSeat=header.winnerSeat,previewDuration=header.previewDuration,feed=feed,cache=cache};
                feed.readingSnapshots=true;
                feed.available=count;
                feed.ready.SetResult(published);
            }
            else if(published!=null)feed.available=count;
        };
        try
        {
            var replay = ServerSnapshotJson.ReadFrom<MatchReplay>(reader,cache,header);
            cancel.ThrowIfCancellationRequested();
            if (replay == null) throw new InvalidDataException("录像内容不完整。");
            replay.cache = cache;
            Validate(replay);
            if(published!=null && (published.players!=replay.players || published.matchId!=replay.matchId || published.winnerSeat!=replay.winnerSeat))
                throw new InvalidDataException("录像头部信息不一致。");
            return published??replay;
        }
        catch { if(published==null)cache?.Dispose(); throw; }
        finally { if(cache!=null)cache.Published=null; }
    }

    private static readonly byte[] Commands = Encoding.ASCII.GetBytes("MTGBC1\n");
    private static bool ReadMagic(Stream input)
    {
        bool snapshots=true,commands=true,actions=true;
        for(int i=0;i<Magic.Length;i++)
        {
            int value = input.ReadByte();
            snapshots &= value==Magic[i];
            commands &= value==Commands[i];
            actions &= value==ActionMagic[i];
        }
        if(commands) throw new InvalidDataException("此版本不支持旧版操作录像，请用旧版客户端播放。");
        if(!snapshots&&!actions) throw new InvalidDataException("这不是 MTGB 录像文件。");
        return actions;
    }

    private static MemoryStream OpenPayload(byte[] bytes,out bool actions)
    {
        if(bytes==null || bytes.Length<Magic.Length || bytes.Length>MaxFileBytes)
            throw new InvalidDataException("无效的 MTGB 录像。");
        var input = new MemoryStream(bytes,false);
        try { actions=ReadMagic(input); return input; }
        catch { input.Dispose(); throw; }
    }

    public static byte[] Encode(MatchReplay replay)
    {
        Validate(replay);
        if(replay.actions!=null)return EncodeActions(replay);
        replay.previewDuration=replay.Duration;
        using var output = new MemoryStream();
        output.Write(Magic, 0, Magic.Length);
        using(var compressedLimit=new ReplayLimitStream(output,MaxFileBytes-Magic.Length))
        using (var gzip = new GZipStream(compressedLimit, System.IO.Compression.CompressionLevel.Fastest, true))
        using(var jsonLimit=new ReplayLimitStream(gzip,replay.cache!=null ? MaxStreamedBytes : MaxJsonBytes))
        using(var writer=new StreamWriter(jsonLimit,new UTF8Encoding(false),32768,true))ServerSnapshotJson.WriteTo(writer,replay,replay.cache);
        if (output.Length > MaxFileBytes) throw new InvalidDataException("录像文件过大。");
        return output.ToArray();
    }
    internal static byte[] EncodeRecording(MatchReplay metadata,string framesPath,int frameCount)
    {
        using var output = new MemoryStream();
        WriteRecording(output, metadata, framesPath, frameCount);
        return output.ToArray();
    }

    internal static void WriteRecording(Stream output, MatchReplay metadata, string framesPath, int frameCount)
    {
        if(metadata==null||metadata.version!=1||string.IsNullOrWhiteSpace(metadata.matchId)
            ||!DateTime.TryParse(metadata.startedUtc,CultureInfo.InvariantCulture,DateTimeStyles.RoundtripKind,out _)
            ||metadata.players==null||!ValidPlayerCount(metadata.players.Length)||metadata.winnerSeat<0||metadata.winnerSeat>metadata.players.Length
            ||frameCount<1||frameCount>100000)throw new InvalidDataException("录像缺失内容或版本不受支持。");
        output.Write(Magic,0,Magic.Length);
        using(var compressedLimit=new ReplayLimitStream(output,MaxFileBytes-Magic.Length))
        using(var gzip=new GZipStream(compressedLimit,System.IO.Compression.CompressionLevel.Fastest,true))
        using(var jsonLimit=new ReplayLimitStream(gzip,MaxStreamedBytes))
        using(var text=new StreamWriter(jsonLimit,new UTF8Encoding(false),32768,true))
        using(var writer=new JsonTextWriter(text){CloseOutput=false})
        using(var input=File.OpenRead(framesPath))
        using(var framesZip=new GZipStream(input,CompressionMode.Decompress))
        using(var framesLimit=new ReplayLimitStream(framesZip,MaxStreamedBytes))
        using(var frames=new StreamReader(framesLimit,Encoding.UTF8,true,32768))
        {
            var header=Newtonsoft.Json.Linq.JObject.Parse(ServerSnapshotJson.Serialize(metadata));
            writer.WriteStartObject();
            foreach(var property in header.Properties())if(property.Name!="frames")property.WriteTo(writer);
            writer.WritePropertyName("frames");writer.WriteStartArray();
            int read=0;string line;
            while((line=frames.ReadLine())!=null){writer.WriteRawValue(line);read++;}
            if(read!=frameCount)throw new InvalidDataException("录像临时文件不完整。");
            writer.WriteEndArray();writer.WriteEndObject();
        }
    }
    public static MatchReplay Decode(byte[] bytes)
    {
        using var input=OpenPayload(bytes,out bool actions);
        if(actions)return ReplayActions(ReadActions(input),default,null);
        // The gzip trailer is only a hint. Both paths independently enforce their byte bounds.
        bool large = bytes.Length >= Magic.Length + 18 && BitConverter.ToUInt32(bytes,bytes.Length-4)>MaxJsonBytes;
        return ReadArchive(input,default,large);
    }
    // Network saving needs the header/timeline, not hundreds of full card views.
    // Preserve the original compressed bytes; playback still uses full Decode.
    internal static MatchReplay ReadReceivedSummary(byte[] bytes)
    {
        using var input=OpenPayload(bytes,out bool actions);
        return actions ? ReadActions(input) : ReadTimeline(input);
    }

    private static MatchReplay ReadTimeline(Stream input)
    {
        using var gzip=new GZipStream(input,CompressionMode.Decompress);
        using var bounded=new ReplayLimitStream(gzip,MaxStreamedBytes);
        using var text=new StreamReader(bounded,Encoding.UTF8,true,32768,true);
        using var reader=new JsonTextReader(text){MaxDepth=64,DateParseHandling=DateParseHandling.None};
        if(!reader.Read()||reader.TokenType!=JsonToken.StartObject)throw new InvalidDataException("录像结构无效。");
        var replay=new MatchReplay();
        ReadSummaryFields(reader,(name)=>{
            switch(name){
                case "version":replay.version=Convert.ToInt32(reader.Value,CultureInfo.InvariantCulture);break;
                case "matchId":replay.matchId=reader.Value as string;break;
                case "startedUtc":replay.startedUtc=reader.Value as string;break;
                case "reason":replay.reason=reader.Value as string;break;
                case "gameNumber":replay.gameNumber=Convert.ToInt32(reader.Value,CultureInfo.InvariantCulture);break;
                case "bestOf":replay.bestOf=Convert.ToInt32(reader.Value,CultureInfo.InvariantCulture);break;
                case "winnerSeat":replay.winnerSeat=Convert.ToInt32(reader.Value,CultureInfo.InvariantCulture);break;
                case "players":replay.players=JsonSerializer.CreateDefault().Deserialize<string[]>(reader);break;
                case "frames":
                    if(reader.TokenType!=JsonToken.StartArray)throw new InvalidDataException("录像时间轴无效。");
                    while(reader.Read()&&reader.TokenType!=JsonToken.EndArray){
                        if(replay.frames.Count>=100000||reader.TokenType!=JsonToken.StartObject)throw new InvalidDataException("录像时间轴无效。");
                        var frame=new ReplayFrame();
                        ReadSummaryFields(reader,field=>{
                            if(field=="time")frame.time=Convert.ToDouble(reader.Value,CultureInfo.InvariantCulture);
                            else if(field=="views"){
                                if(reader.TokenType!=JsonToken.StartArray)throw new InvalidDataException("录像玩家视图无效。");
                                var views=new List<DuelSeatView>();
                                while(reader.Read()&&reader.TokenType!=JsonToken.EndArray){
                                    if(views.Count>=5||reader.TokenType!=JsonToken.StartObject)throw new InvalidDataException("录像玩家视图无效。");
                                    var view=new DuelSeatView();
                                    ReadSummaryFields(reader,key=>{
                                        if(key=="seat")view.seat=Convert.ToInt32(reader.Value,CultureInfo.InvariantCulture);
                                        else if(key=="players"&&reader.TokenType==JsonToken.StartArray){view.players=Array.Empty<DuelPlayerView>();reader.Skip();}
                                        else reader.Skip();
                                    });
                                    views.Add(view);
                                }
                                frame.views=views.ToArray();
                            }else reader.Skip();
                        });
                        replay.frames.Add(frame);
                    }
                    break;
                default:reader.Skip();break;
            }
        });
        if(reader.Read())throw new InvalidDataException("录像含额外内容。");
        Validate(replay);return replay;
    }
    private static void ReadSummaryFields(JsonTextReader reader,Action<string> readField)
    {
        while(reader.Read()){
            if(reader.TokenType==JsonToken.EndObject)return;
            if(reader.TokenType!=JsonToken.PropertyName)throw new InvalidDataException("录像结构无效。");
            string name=(string)reader.Value;
            if(!reader.Read())throw new InvalidDataException("录像内容不完整。");
            readField(name);
        }
        throw new InvalidDataException("录像内容不完整。");
    }

    private sealed class ReplayLimitStream:Stream
    {
        private readonly Stream inner;private readonly long limit;private long used;
        public ReplayLimitStream(Stream inner,long limit){this.inner=inner;this.limit=limit;}
        private void Count(int size){used+=size;if(used>limit)throw new InvalidDataException("录像内容过大。");}
        public override int Read(byte[] buffer,int offset,int count){int n=inner.Read(buffer,offset,count);Count(n);return n;}
        public override void Write(byte[] buffer,int offset,int count){Count(count);inner.Write(buffer,offset,count);}
        public override void Flush()=>inner.Flush();
        public override bool CanRead=>inner.CanRead;public override bool CanWrite=>inner.CanWrite;public override bool CanSeek=>false;
        public override long Length=>throw new NotSupportedException();public override long Position{get=>used;set=>throw new NotSupportedException();}
        public override long Seek(long offset,SeekOrigin origin)=>throw new NotSupportedException();public override void SetLength(long value)=>throw new NotSupportedException();
        // The caller owns the underlying gzip/file stream and closes it in order.
    }
    internal static bool ValidTime(double t)=>t>=0&&!double.IsNaN(t)&&!double.IsInfinity(t)&&t<TimeSpan.MaxValue.TotalSeconds;
    internal static void ValidateHeader(MatchReplay r){
        if(r==null||r.version!=1||string.IsNullOrWhiteSpace(r.matchId)||!ValidPlayerCount(r.players?.Length ?? 0)||
            r.winnerSeat<0||r.winnerSeat>r.players.Length||!DateTime.TryParse(r.startedUtc,CultureInfo.InvariantCulture,DateTimeStyles.RoundtripKind,out _))
            throw new InvalidDataException("录像头部无效。");
    }
    internal static MatchReplay Summary(string path){
        using var input=ReplayPayload.OpenRead(path);
        bool actions=ReadMagic(input);
        if(input.Length>MaxFileBytes)throw new InvalidDataException("录像文件过大。");
        return actions ? ReadActions(input) : ReadTimeline(input);
    }
    public static void Validate(MatchReplay replay)
    {
        ValidateHeader(replay);
        if (replay.FrameCount is < 1 or > 100000)
            throw new InvalidDataException("录像没有画面或超过帧数上限。");
        if (replay.cache != null)
        {
            if (replay.players.Length!=replay.cache.Seats) throw new InvalidDataException("录像席位不匹配。");
            return;
        }
        double previous = -1;
        foreach (var frame in replay.frames)
        {
            ValidateFrame(frame,previous,replay.players.Length);
            previous=frame.time;
        }
    }

    internal static void ValidateFrame(ReplayFrame frame,double previous,int seats)
    {
        if (frame==null || !ValidTime(frame.time) || frame.time<previous || frame.time>86400 ||
            !ValidPlayerCount(seats) || frame.views?.Length!=seats)
            throw new InvalidDataException("录像时间轴无效。");
        for (int i=0;i<seats;i++)
            if(frame.views[i]?.seat!=i+1 || frame.views[i].players==null)
                throw new InvalidDataException("录像玩家视图无效。");
    }
    public static int FrameAt(MatchReplay replay, double seconds)
    {
        int low = 0, high = replay.FrameCount - 1;
        while (low < high)
        {
            int mid = low + (int)(((long)high - low + 1) / 2);
            if (replay.TimeAt(mid) <= seconds) low = mid; else high = mid - 1;
        }
        return low;
    }
}
