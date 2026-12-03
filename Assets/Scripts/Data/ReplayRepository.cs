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
    public ForgeSeatView[] views;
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
    internal string commandFile;
    public int FrameCount=>cache?.Count??frames.Count;
    public double TimeAt(int i)=>cache?.Time(i)??frames[i].time;
    internal int RestartAt(int i,int seat)=>cache?.RestartAt(i)??frames[i].views[seat-1].restartRevision;
    public ReplayFrame Frame(int i)=>cache?.Get(i)??frames[i];
    public double Duration=>FrameCount==0?Math.Max(0,previewDuration):TimeAt(FrameCount-1);
    public void ReleaseCache(){cache?.Dispose();cache=null;}
}

public static partial class ReplayRepository
{
    public const string Extension = ".mtgbr";
    // Only v1 archives store an entire JSON snapshot timeline in one gzip stream.
    public const int MaxFileBytes = 64 * 1024 * 1024;
    private const int MaxJsonBytes = 256 * 1024 * 1024;
    private static readonly byte[] Magic = Encoding.ASCII.GetBytes("MTGBR1\n");
    public static string Root => Path.Combine(PrintingKeyUtility.ApplicationRoot, "Replays");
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
        if(replay.commandFile!=null)return SaveFile(replay.commandFile,name??DefaultName(replay),directory??Root,true);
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
        if(ForgeReplayLog.IsCommand(input)){
            var game=ForgeReplayEngine.Play(input,ForgeReplayEngine.RuntimeRoot,cancel,progress);
            game.commandFile=path;return game;
        }
        if (input.Length > MaxFileBytes) throw new InvalidDataException("录像文件过大。");
        using var reader=new BinaryReader(input);return Decode(reader.ReadBytes((int)input.Length));
    }
    public static byte[] Encode(MatchReplay replay)
    {
        if(replay?.commandFile!=null){
            using var original=ReplayPayload.OpenRead(replay.commandFile);
            using var reader=new BinaryReader(original);
            return reader.ReadBytes(checked((int)original.Length));
        }
        Validate(replay);
        replay.previewDuration=replay.Duration;
        using var output = new MemoryStream();
        output.Write(Magic, 0, Magic.Length);
        using(var compressedLimit=new ReplayLimitStream(output,MaxFileBytes-Magic.Length))
        using (var gzip = new GZipStream(compressedLimit, System.IO.Compression.CompressionLevel.Fastest, true))
        using(var jsonLimit=new ReplayLimitStream(gzip,MaxJsonBytes))
        using(var writer=new StreamWriter(jsonLimit,new UTF8Encoding(false),32768,true))ServerSnapshotJson.WriteTo(writer,replay);
        if (output.Length > MaxFileBytes) throw new InvalidDataException("录像文件过大。");
        return output.ToArray();
    }
    internal static byte[] EncodeRecording(MatchReplay metadata,string framesPath,int frameCount)
    {
        if(metadata==null||metadata.version!=1||string.IsNullOrWhiteSpace(metadata.matchId)
            ||!DateTime.TryParse(metadata.startedUtc,CultureInfo.InvariantCulture,DateTimeStyles.RoundtripKind,out _)
            ||metadata.players==null||metadata.players.Length is not (2 or 4)||metadata.winnerSeat<0||metadata.winnerSeat>metadata.players.Length
            ||frameCount<1||frameCount>100000)throw new InvalidDataException("录像缺失内容或版本不受支持。");
        using var output = new MemoryStream();
        output.Write(Magic,0,Magic.Length);
        using(var compressedLimit=new ReplayLimitStream(output,MaxFileBytes-Magic.Length))
        using(var gzip=new GZipStream(compressedLimit,System.IO.Compression.CompressionLevel.Fastest,true))
        using(var jsonLimit=new ReplayLimitStream(gzip,MaxJsonBytes))
        using(var text=new StreamWriter(jsonLimit,new UTF8Encoding(false),32768,true))
        using(var writer=new JsonTextWriter(text){CloseOutput=false})
        using(var input=File.OpenRead(framesPath))
        using(var framesZip=new GZipStream(input,CompressionMode.Decompress))
        using(var framesLimit=new ReplayLimitStream(framesZip,MaxJsonBytes))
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
        return output.ToArray();
    }
    public static MatchReplay Decode(byte[] bytes)
    {
        if(bytes!=null){using var command=new MemoryStream(bytes);if(ForgeReplayLog.IsCommand(command)){
            var game=ForgeReplayEngine.Play(command,ForgeReplayEngine.RuntimeRoot,System.Threading.CancellationToken.None);
            try{for(int i=0;i<game.cache.Count;i++)game.frames.Add(game.cache.Get(i));}finally{game.ReleaseCache();}
            return game;
        }}
        if (bytes == null || bytes.Length < Magic.Length || bytes.Length > MaxFileBytes)
            throw new InvalidDataException("无效的 MTGB 录像。");
        for (int i = 0; i < Magic.Length; i++)
            if (bytes[i] != Magic[i]) throw new InvalidDataException("这不是 MTGB 录像文件。");
        using var input = new MemoryStream(bytes, Magic.Length, bytes.Length - Magic.Length);
        using var gzip = new GZipStream(input, CompressionMode.Decompress);
        using var jsonLimit=new ReplayLimitStream(gzip,MaxJsonBytes);
        using var reader=new StreamReader(jsonLimit,Encoding.UTF8,true,32768,true);
        var replay = ServerSnapshotJson.ReadFrom<MatchReplay>(reader);
        Validate(replay);
        return replay;
    }
    // Network saving needs the header/timeline, not hundreds of full card views.
    // Preserve the original compressed bytes; playback still uses full Decode.
    internal static MatchReplay ReadReceivedSummary(byte[] bytes)
    {
        if(bytes!=null){
            using var command=new MemoryStream(bytes);
            if(ForgeReplayLog.IsCommand(command)){
                using var headerReader=new BinaryReader(command);var header=ForgeReplayLog.ReadHeader(headerReader);
                ForgeReplayLog.ValidateBody(command,header);return header.game;
            }
        }
        if(bytes==null||bytes.Length<Magic.Length||bytes.Length>MaxFileBytes)throw new InvalidDataException("无效的 MTGB 录像。");
        for(int i=0;i<Magic.Length;i++)if(bytes[i]!=Magic[i])throw new InvalidDataException("这不是 MTGB 录像文件。");
        using var input=new MemoryStream(bytes,Magic.Length,bytes.Length-Magic.Length);
        using var gzip=new GZipStream(input,CompressionMode.Decompress);
        using var bounded=new ReplayLimitStream(gzip,MaxJsonBytes);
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
                                var views=new List<ForgeSeatView>();
                                while(reader.Read()&&reader.TokenType!=JsonToken.EndArray){
                                    if(views.Count>=4||reader.TokenType!=JsonToken.StartObject)throw new InvalidDataException("录像玩家视图无效。");
                                    var view=new ForgeSeatView();
                                    ReadSummaryFields(reader,key=>{
                                        if(key=="seat")view.seat=Convert.ToInt32(reader.Value,CultureInfo.InvariantCulture);
                                        else if(key=="players"&&reader.TokenType==JsonToken.StartArray){view.players=Array.Empty<ForgePlayerView>();reader.Skip();}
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
        if(r==null||r.version!=1||string.IsNullOrWhiteSpace(r.matchId)||r.players?.Length is not (2 or 4)||
            r.winnerSeat<0||r.winnerSeat>r.players.Length||!DateTime.TryParse(r.startedUtc,CultureInfo.InvariantCulture,DateTimeStyles.RoundtripKind,out _))
            throw new InvalidDataException("录像头部无效。");
    }
    internal static MatchReplay Summary(string path){
        using var input=ReplayPayload.OpenRead(path);using var reader=new BinaryReader(input);
        if(ForgeReplayLog.IsCommand(input)){var header=ForgeReplayLog.ReadHeader(reader);ForgeReplayLog.ValidateBody(input,header);return header.game;}
        if(input.Length>MaxFileBytes)throw new InvalidDataException("旧格式录像过大。");
        return ReadReceivedSummary(reader.ReadBytes((int)input.Length));
    }
    public static void Validate(MatchReplay replay)
    {
        if(replay?.cache!=null){ValidateHeader(replay);if(replay.FrameCount<1)throw new InvalidDataException("录像没有画面。");return;}
        if (replay == null || replay.version != 1 || string.IsNullOrWhiteSpace(replay.matchId)
            || !DateTime.TryParse(replay.startedUtc, CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind, out _)
            || replay.players == null || replay.players.Length is not (2 or 4) || replay.frames == null
            || replay.frames.Count == 0 || replay.frames.Count > 100000 || replay.winnerSeat < 0 || replay.winnerSeat > replay.players.Length)
            throw new InvalidDataException("录像缺失内容或版本不受支持。");
        double previous = -1;
        foreach (var frame in replay.frames)
        {
            if (frame == null || double.IsNaN(frame.time) || double.IsInfinity(frame.time) || frame.time < previous
                || frame.time < 0 || frame.time > 86400 || frame.views == null || frame.views.Length != replay.players.Length)
                throw new InvalidDataException("录像时间轴无效。");
            for (int i = 0; i < frame.views.Length; i++)
                if (frame.views[i]?.seat != i + 1 || frame.views[i].players == null)
                    throw new InvalidDataException("录像玩家视图无效。");
            previous = frame.time;
        }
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
