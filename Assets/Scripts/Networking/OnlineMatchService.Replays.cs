using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;
using Unity.Collections;
using Unity.Netcode;

[Serializable] public sealed class OnlineReplayRequest { public string matchId,ticket; public bool cancel; }

[Serializable] public sealed class OnlineReplayChunk
{
    public string matchId, data;
    [NonSerialized] internal byte[] bytes;
    public int index, count;
}

// An operation replay can reveal hidden decks. Lock the entire series until it ends.
public sealed partial class OnlineMatchService
{
    private readonly HashSet<string> expectedReplays = new HashSet<string>();
    private readonly Dictionary<string, ReplayPayload> receivingReplays = new Dictionary<string, ReplayPayload>();
    private readonly HashSet<string> decodingReplays=new HashSet<string>();
    private readonly Dictionary<string,double> replayReceiveDeadlines = new Dictionary<string,double>();
    private readonly Dictionary<string,int> replayChunkCounts=new();
    private int replayReceiveEpoch;
    private const int ReplayChunkBytes = 12000;
    private void ExpectReplay(string id)
    {
        expectedReplays.Add(id);
        replayReceiveDeadlines[id]=Time.realtimeSinceStartupAsDouble+60;
    }
    private void ClearReplayReceivers()
    {
        replayReceiveEpoch++;
        if(detachedOffer)SeriesReplayPrompt.CloseRecovered();
        missingSeries.Clear();
        replayQueue.Clear();queuedOffers.Clear();activeOffer=null;detachedOffer=false;seriesOutstanding.Clear();
        foreach(var stream in receivingReplays.Values)stream.Dispose();
        replayChunkCounts.Clear();receivingReplays.Clear();expectedReplays.Clear();decodingReplays.Clear();
        replayReceiveDeadlines.Clear();replaySaveChoices.Clear();
        foreach(string id in pendingReceiptKeys.Keys.Where(id=>!savingReplays.Contains(id)).ToArray())
            pendingReceiptKeys.Remove(id);
    }
    private void FailReplay(string id,string reason)
    {
        if(receivingReplays.TryGetValue(id,out var stream))stream.Dispose();
        replayChunkCounts.Remove(id);receivingReplays.Remove(id);expectedReplays.Remove(id);replayReceiveDeadlines.Remove(id);
        replaySaveChoices.Remove(id);
        if(FinishSeriesItem(id,false))return;
        if(EndReview?.matchId==id)MarkEndReplayUnavailable(reason+"，可以继续查看或离开");
    }
    // One shared recording per game. Only the connections that actually played
    // receive a grant. A request never specifies a path or another user's seat.
    private sealed class ReplayTransfer
    {
        public ulong client;
        public string match;
        public Task<ReplayPayload> payload;
        public ReplayGrant grant;
        public bool requested, binary;
        public int sent, acknowledged;
        public double lastProgress;
    }
    private readonly HashSet<ulong> replayClients=new();
    private readonly List<ReplayTransfer> replayTransfers=new();
    private readonly byte[] replayBuffer=new byte[ReplayChunkBytes];
    private const int ReplayWindow=5;

    private void ClearReplayTransfers()
    {
        replayTransfers.Clear();
        replayClients.Clear();seriesClients.Clear();recordingSeries.Clear();
    }
    private void DropReplayClient(ulong client)
    {
        replayClients.Remove(client);seriesClients.Remove(client);
        replayTransfers.RemoveAll(t=>t.client==client);
    }
    private void RemoveUnclaimedReplay(ulong client)
        => replayTransfers.RemoveAll(t=>t.client==client && !t.requested);

    // A receipt is a random per-game download capability delivered privately to
    // participants. It is independent of the room lifetime and reconnect token.
    private sealed class ReplayGrant
    {
        internal string match, ticket;
        internal OnlineSeriesState pending;
        internal Task<ReplayPayload> payload;
    }
    private readonly List<ReplayGrant> issuingReplays=new();
    private readonly Dictionary<string,string> pendingReceiptKeys=new();
    private string ReplayReceiptPath(string ticket)=>Path.Combine(serverReplayDirectory,"Receipts",ticket+".txt");

    // Only the private series handle is sent at game start. Its manifest and the
    // per-game capabilities do not exist on disk until the match is decided.
    private readonly HashSet<ulong> seriesClients=new();
    private readonly Dictionary<OnlineSeriesState,OnlineReplaySeries> recordingSeries=new();
    private OnlineReplaySeries ReplaySeriesFor(OnlineSeriesState series)
    {
        if(!recordingSeries.TryGetValue(series,out var batch))
            recordingSeries[series]=batch=new OnlineReplaySeries{ticket=Guid.NewGuid().ToString("N"),games=Array.Empty<OnlineSeriesReplay>()};
        return batch;
    }

    private string SeriesPath(string ticket)=>Path.Combine(serverReplayDirectory,"Receipts",ticket+".series");
    private OnlineReplaySeries ReleaseSeriesReplays(OnlineSeriesState series)
    {
        foreach(var grant in issuingReplays)
            if(ReferenceEquals(grant.pending,series))grant.pending=null;
        if(!recordingSeries.TryGetValue(series,out var batch))return null;
        recordingSeries.Remove(series);
        try
        {
            string path=SeriesPath(batch.ticket);
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            File.WriteAllText(path,ServerSnapshotJson.Serialize(batch));
        }
        catch(Exception e){Debug.LogWarning("系列赛录像清单保存失败："+e.Message);}
        return batch;
    }

    private void RequestReplaySeries(ulong client,string ticket)
    {
        if(!seriesClients.Contains(client)||!clientLocations.ContainsKey(client)||
            !Guid.TryParseExact(ticket,"N",out _)||string.IsNullOrEmpty(serverReplayDirectory))return;
        string path=SeriesPath(ticket);
        if(!File.Exists(path))return;
        try
        {
            var offer=ServerSnapshotJson.Deserialize<OnlineReplaySeries>(File.ReadAllText(path));
            if(offer?.ticket==ticket)Send(client,OnlineProtocol.ReplaySeries,offer);
        }
        catch(Exception){Debug.LogWarning("无法读取系列赛录像清单。");}
    }

    private string[] PendingSeries()=>PlayerPrefs.GetString(ReceiptKey()+".Series","")
        .Split(new[]{','},StringSplitOptions.RemoveEmptyEntries);
    private void RememberSeries(string ticket)
    {
        if(!Guid.TryParseExact(ticket,"N",out _))return;
        var pending=PendingSeries();
        if(pending.Contains(ticket))return;
        PlayerPrefs.SetString(ReceiptKey()+".Series",string.Join(",",pending.Append(ticket)));
        PlayerPrefs.Save();
    }
    private void ForgetSeries(string ticket)
    {
        PlayerPrefs.SetString(ReceiptKey()+".Series",string.Join(",",PendingSeries().Where(t=>t!=ticket)));
        PlayerPrefs.Save();
    }
    private readonly Queue<string> missingSeries=new();
    private double nextSeriesRequest;
    private void RecoverPendingSeries()
    {
        missingSeries.Clear();
        foreach(string ticket in PendingSeries().Where(t=>Guid.TryParseExact(t,"N",out _)).Distinct())
            missingSeries.Enqueue(ticket);
    }

    // Serialize the downloads so BO5, repeated draws and reconnects never
    // exhaust the per-client receive window. All choices persist before I/O.
    private readonly Queue<OnlineReplayRequest> replayQueue=new();
    private void PumpReplayQueue()
    {
        if(missingSeries.Count>0 && Time.realtimeSinceStartupAsDouble>=nextSeriesRequest)
        {
            nextSeriesRequest=Time.realtimeSinceStartupAsDouble+.25;
            SendToServer(OnlineProtocol.RequestReplaySeries,new OnlineReplayRequest{ticket=missingSeries.Dequeue()});
        }
        if(replayQueue.Count==0 || expectedReplays.Count>0 || decodingReplays.Count>0 || savingReplays.Count>0)return;
        var request=replayQueue.Dequeue();
        replaySaveChoices[request.matchId]=true;
        ExpectReplay(request.matchId);
        SendToServer(OnlineProtocol.RequestReplay,request);
    }
    private void PublishReplayReceipts()
    {
        for(int i=issuingReplays.Count-1;i>=0;i--)
        {
            var grant=issuingReplays[i];
            if(grant.pending!=null||!grant.payload.IsCompleted)continue;
            issuingReplays.RemoveAt(i);
            if(grant.payload.Status!=TaskStatus.RanToCompletion||grant.payload.Result?.archive==null)continue;
            try
            {
                string path=ReplayReceiptPath(grant.ticket);
                Directory.CreateDirectory(Path.GetDirectoryName(path));
                File.WriteAllLines(path,new[]{grant.match,Path.GetFileName(grant.payload.Result.archive)});
            }
            catch(Exception e){Debug.LogWarning("录像补领凭据保存失败："+e.Message);}
        }
    }
    private ReplayTransfer RecoverReplay(ulong client,string id,string ticket)
    {
        if(!replayClients.Contains(client)||!Guid.TryParseExact(ticket,"N",out _)||
            !Guid.TryParseExact(id,"N",out _)||string.IsNullOrEmpty(serverReplayDirectory))return null;
        var grant=issuingReplays.Find(g=>g.ticket==ticket && g.match==id);
        if(grant==null)
        {
            string path=ReplayReceiptPath(ticket);
            if(!File.Exists(path))return null;
            try
            {
                var rows=File.ReadAllLines(path);
                if(rows.Length!=2||rows[0]!=id||Path.GetFileName(rows[1])!=rows[1]||
                    Path.GetExtension(rows[1])!=ReplayRepository.Extension)return null;
                string archive=Path.Combine(serverReplayDirectory,rows[1]);
                var payload=Task.Run(()=>{
                    var data=new ReplayPayload();
                    try
                    {
                        using var input=ReplayPayload.OpenRead(archive);
                        if(input.Length>ReplayRepository.MaxFileBytes)throw new InvalidDataException();
                        input.CopyTo(data.Stream);
                        return data;
                    }
                    catch{data.Dispose();throw;}
                });
                serverReplayWrites.Add(payload);
                grant=new ReplayGrant{match=id,ticket=ticket,payload=payload};
            }
            catch(IOException){return null;}
            catch(UnauthorizedAccessException){return null;}
        }
        var transfer=new ReplayTransfer{client=client,match=id,binary=true,payload=grant.payload,grant=grant};
        replayTransfers.Add(transfer);
        return transfer;
    }

    private string ReceiptKey()
    {
        var profile=OnlineClientProfileStore.Load(currentProfileId);
        return "MTGB.Replay.Pending."+currentProfileId+"."+profile.address.Trim().ToLowerInvariant()+":"+profile.port;
    }
    private void RememberReplay(string id,string ticket)
    {
        if(!Guid.TryParseExact(id,"N",out _)||!Guid.TryParseExact(ticket,"N",out _))return;
        string key=ReceiptKey();
        pendingReceiptKeys[id]=key;
        var entries=PlayerPrefs.GetString(key,"").Split(new[]{','},StringSplitOptions.RemoveEmptyEntries)
            .Where(item=>!item.StartsWith(id+".",StringComparison.Ordinal)).ToList();
        entries.Add(id+"."+ticket);
        PlayerPrefs.SetString(key,string.Join(",",entries));
        PlayerPrefs.Save();
    }
    private void ForgetReplay(string id)
    {
        if(!pendingReceiptKeys.TryGetValue(id,out var key))return;
        pendingReceiptKeys.Remove(id);
        var entries=PlayerPrefs.GetString(key,"").Split(',').Where(item=>item.Length>0&&!item.StartsWith(id+".",StringComparison.Ordinal));
        string value=string.Join(",",entries);
        if(value.Length==0)PlayerPrefs.DeleteKey(key);else PlayerPrefs.SetString(key,value);
        PlayerPrefs.Save();
    }
    private void RecoverPendingReplays()
    {
        string key=ReceiptKey();
        foreach(var item in PlayerPrefs.GetString(key,"").Split(','))
        {
            var parts=item.Split('.');
            if(parts.Length!=2||!Guid.TryParseExact(parts[0],"N",out _)||!Guid.TryParseExact(parts[1],"N",out _))continue;
            string id=parts[0];
            if(expectedReplays.Contains(id)||decodingReplays.Contains(id)||savingReplays.Contains(id))continue;
            pendingReceiptKeys[id]=key;
            if(!replayQueue.Any(r=>r.matchId==id))
                replayQueue.Enqueue(new OnlineReplayRequest{matchId=id,ticket=parts[1]});
        }
    }

    private string OfferCompletedReplay(RecordedMatchReplay recording,ulong[] players,OnlineSeriesState series)
    {
        string id=recording.Metadata.matchId;
        bool multiple=series.bestOf>1;
        var payload=PrepareServerReplay(recording,players.Length>0 || multiple);
        if(!multiple && players.Length==0)return null;
        var grant=new ReplayGrant{match=id,ticket=Guid.NewGuid().ToString("N"),payload=payload,
            pending=series.finished ? null : series};
        issuingReplays.Add(grant);
        if(multiple)
        {
            var meta=recording.Metadata;
            var seriesReplay=ReplaySeriesFor(series);
            int winner=meta.winnerSeat;
            var game=new OnlineSeriesReplay{matchId=id,gameNumber=meta.gameNumber,ticket=grant.ticket,
                winnerSeat=winner,winnerName=winner>0 && winner<=meta.players.Length ? meta.players[winner-1] : null,
                duration=recording.Duration};
            seriesReplay.games=seriesReplay.games.Append(game).ToArray();
            // Each selected game is claimed with its own ticket after the final
            // result. No connection-specific grants or legacy automatic pushes.
            return null;
        }
        foreach(ulong client in players) {
            RemoveUnclaimedReplay(client);
            // Older protocol 24 builds can only consume pushed JSON chunks.
            bool binary=replayClients.Contains(client);
            replayTransfers.Add(new ReplayTransfer{client=client,match=id,payload=payload,
                binary=binary,grant=grant,requested=!binary,lastProgress=Time.realtimeSinceStartupAsDouble});
        }
        return grant.ticket;
    }

    private void RequestReplay(ulong client,OnlineReplayRequest request)
    {
        string id=request?.matchId;
        if(string.IsNullOrEmpty(id) || id.Length>64)return;
        var grant=replayTransfers.Find(t=>t.binary && t.client==client && t.match==id);
        if(request.cancel)
        {
            if(grant?.grant.pending!=null)grant.requested=false;
            return;
        }
        if(grant==null && !string.IsNullOrEmpty(request.ticket) && clientLocations.ContainsKey(client))
            grant=RecoverReplay(client,id,request.ticket);
        if(grant==null) {
            Send(client,OnlineProtocol.ReplayUnavailable,new OnlineReplayRequest{matchId=id});
            return;
        }
        if(grant.requested)return;
        grant.requested=true;
        if(grant.grant.pending!=null)Send(client,OnlineProtocol.ReplayDeferred,new OnlineReplayRequest{matchId=id});
        grant.lastProgress=Time.realtimeSinceStartupAsDouble;
    }

    private void TickReplayTransfers(double now)
    {
        for(int i=replayTransfers.Count-1;i>=0;i--) {
            var t=replayTransfers[i];
            if(!t.requested)continue;
            if(t.grant.pending!=null){t.lastProgress=now;continue;}
            if(networkManager==null || !networkManager.ConnectedClients.ContainsKey(t.client) ||
                (t.binary && now-t.lastProgress>60)) {replayTransfers.RemoveAt(i);continue;}
            if(!t.payload.IsCompleted)continue;
            try {
                if(t.payload.Status!=TaskStatus.RanToCompletion || t.payload.Result==null)
                    throw new IOException("录像不可用");
                // Do not fill the reliable queue with an entire replay on a slow link.
                if(t.binary && t.sent-t.acknowledged>=ReplayWindow)continue;
                var input=t.payload.Result.Stream;
                int count=checked((int)((input.Length+ReplayChunkBytes-1)/ReplayChunkBytes));
                input.Position=(long)t.sent*ReplayChunkBytes;
                int size=(int)Math.Min(ReplayChunkBytes,input.Length-input.Position);
                for(int pos=0;pos<size;) {
                    int read=input.Read(replayBuffer,pos,size-pos);
                    if(read==0)throw new EndOfStreamException();
                    pos+=read;
                }
                int index=t.sent++;
                if(t.binary) {
                    using var writer=new FastBufferWriter(size+160,Allocator.Temp);
                    writer.WriteValueSafe(t.match);
                    writer.WriteValueSafe(index);
                    writer.WriteValueSafe(count);
                    writer.WriteBytesSafe(replayBuffer,size);
                    networkManager.CustomMessagingManager.SendNamedMessage(OnlineProtocol.ReplayBlock,
                        t.client,writer,NetworkDelivery.ReliableFragmentedSequenced);
                } else {
                    Send(t.client,OnlineProtocol.ReplayChunk,new OnlineReplayChunk{matchId=t.match,
                        index=index,count=count,data=Convert.ToBase64String(replayBuffer,0,size)});
                }
                if(t.sent==count)replayTransfers.RemoveAt(i);
            } catch(Exception e) {
                replayTransfers.RemoveAt(i);
                Debug.LogWarning("录像传输失败："+e.Message);
                if(t.binary)Send(t.client,OnlineProtocol.ReplayUnavailable,new OnlineReplayRequest{matchId=t.match});
            }
        }
    }

    // ACKs only advance an already granted transfer. They cannot open a file,
    // start a download or extend the deadline by repeating an old index.
    private void ReceiveReplayAck(ulong client,FastBufferReader reader)
    {
        if(!replayClients.Contains(client) || reader.Length-reader.Position!=20)return;
        var bytes=new byte[16];
        reader.ReadBytesSafe(ref bytes,16);
        var match=new Guid(bytes);
        reader.ReadValueSafe(out int next);
        foreach(var t in replayTransfers) {
            if(t.client!=client || !t.requested || next<=t.acknowledged || next>t.sent ||
                !Guid.TryParseExact(t.match,"N",out var id) || match!=id)continue;
            t.acknowledged=next;
            t.lastProgress=Time.realtimeSinceStartupAsDouble;
            break;
        }
    }
    internal static void AckReplayBlock(NetworkManager manager,string match,int next)
    {
        using var writer=new FastBufferWriter(20,Allocator.Temp);
        writer.WriteBytesSafe(Guid.ParseExact(match,"N").ToByteArray());
        writer.WriteValueSafe(next);
        manager.CustomMessagingManager.SendNamedMessage(OnlineProtocol.ReplayAck,
            NetworkManager.ServerClientId,writer,NetworkDelivery.ReliableSequenced);
    }
    internal static OnlineReplayChunk ReadReplayBlock(FastBufferReader reader)
    {
        reader.ReadValueSafe(out string id);
        reader.ReadValueSafe(out int index);
        reader.ReadValueSafe(out int count);
        int size=reader.Length-reader.Position;
        if(size<1 || size>ReplayChunkBytes)throw new InvalidDataException("录像分段长度无效。");
        var bytes=new byte[size];
        reader.ReadBytesSafe(ref bytes,size);
        return new OnlineReplayChunk{matchId=id,index=index,count=count,bytes=bytes};
    }
    private void ReceiveReplayBlock(ulong sender,FastBufferReader reader)
    {
        if(sender!=NetworkManager.ServerClientId)return;
        var chunk=ReadReplayBlock(reader);
        ReceiveReplay(chunk);
        if(expectedReplays.Contains(chunk.matchId))
            AckReplayBlock(networkManager,chunk.matchId,chunk.index+1);
    }
    private void ReceiveReplay(OnlineReplayChunk chunk)
    {
        if (chunk == null || string.IsNullOrEmpty(chunk.matchId) || !expectedReplays.Contains(chunk.matchId)||decodingReplays.Contains(chunk.matchId)) return;
        try
        {
            if (chunk.count < 1 || (replayChunkCounts.TryGetValue(chunk.matchId,out int expectedCount)&&expectedCount!=chunk.count)
                || chunk.index < 0 || chunk.index >= chunk.count || chunk.count > (ReplayRepository.MaxFileBytes+ReplayChunkBytes-1)/ReplayChunkBytes
                || (chunk.bytes==null && (chunk.data == null || chunk.data.Length > ReplayChunkBytes * 2)))
                throw new InvalidDataException("录像分段无效。");
            if (!receivingReplays.TryGetValue(chunk.matchId, out var stream))
            {
                if (chunk.index != 0 || receivingReplays.Count >= 4) throw new InvalidDataException("录像分段缺失。");
                receivingReplays[chunk.matchId] = stream = new ReplayPayload();
                replayChunkCounts[chunk.matchId]=chunk.count;
            }
            if (stream.Stream.Length != (long)chunk.index * ReplayChunkBytes) throw new InvalidDataException("录像分段顺序无效。");
            byte[] part = chunk.bytes ?? Convert.FromBase64String(chunk.data);
            if (stream.Stream.Length+part.Length>ReplayRepository.MaxFileBytes || part.Length==0 || part.Length>ReplayChunkBytes || (chunk.index+1<chunk.count && part.Length!=ReplayChunkBytes))
                throw new InvalidDataException("录像分段长度无效。");
            stream.Stream.Write(part, 0, part.Length);
            replayReceiveDeadlines[chunk.matchId]=Time.realtimeSinceStartupAsDouble+60;
            if(activeOffer==null && EndReview?.matchId==chunk.matchId && ReplayChoice==ReplayChoiceState.Waiting)
                EndReplayStatus=$"正在下载录像 {100L*(chunk.index+1)/chunk.count}%";
            if (chunk.index != chunk.count - 1) return;
            stream.Stream.Flush();receivingReplays.Remove(chunk.matchId);replayChunkCounts.Remove(chunk.matchId);
            expectedReplays.Remove(chunk.matchId);replayReceiveDeadlines.Remove(chunk.matchId);
            if(replaySaveChoices.TryGetValue(chunk.matchId,out bool save)&&!save){replaySaveChoices.Remove(chunk.matchId);stream.Dispose();return;}
            decodingReplays.Add(chunk.matchId);StartCoroutine(DecodeReceivedReplay(chunk.matchId,stream));
        }
        catch (Exception error)
        {
            FailReplay(chunk.matchId,"录像接收失败");
            SetStatus("无法接收录像：" + error.Message);
        }
    }
    private IEnumerator DecodeReceivedReplay(string id,ReplayPayload payload)
    {
        int epoch=replayReceiveEpoch;
        var task=Task.Run(()=>{var replay=ReplayRepository.Summary(payload.Path);if(replay.matchId!=id)throw new InvalidDataException("录像对局编号不符。");return replay;});
        while(!task.IsCompleted)yield return null;
        if(epoch!=replayReceiveEpoch){payload.Dispose();yield break;}
        decodingReplays.Remove(id);
        if(task.IsFaulted){payload.Dispose();FailReplay(id,"录像解码失败");SetStatus("无法接收录像："+task.Exception.GetBaseException().Message);yield break;}
        if(!ReceiveEndReviewReplay(task.Result,payload))ReplaySavePrompt.Enqueue(task.Result,payload);
    }
}
