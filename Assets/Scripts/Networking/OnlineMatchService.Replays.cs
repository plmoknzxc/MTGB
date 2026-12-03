using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using UnityEngine;

[Serializable] public sealed class OnlineReplayChunk
{
    public string matchId, data;
    public int index, count;
}

// Full two-seat views are sent only after that game has ended, never during play.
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
        foreach(var stream in receivingReplays.Values)stream.Dispose();
        replayChunkCounts.Clear();receivingReplays.Clear();expectedReplays.Clear();decodingReplays.Clear();
        replayReceiveDeadlines.Clear();replaySaveChoices.Clear();
    }
    private void FailReplay(string id,string reason)
    {
        if(receivingReplays.TryGetValue(id,out var stream))stream.Dispose();
        replayChunkCounts.Remove(id);receivingReplays.Remove(id);expectedReplays.Remove(id);replayReceiveDeadlines.Remove(id);
        replaySaveChoices.Remove(id);
        if(EndReview?.matchId==id)MarkEndReplayUnavailable(reason+"，可以继续查看或离开");
    }
    private IEnumerator SendCompletedReplay(RecordedMatchReplay recording, ulong[] recipients)
    {
        var replay=recording.Metadata;
        var encode=PrepareServerReplay(recording,recipients.Length>0);
        while(!encode.IsCompleted)yield return null;
        if(encode.IsFaulted){Debug.LogWarning("录像生成失败："+encode.Exception.GetBaseException().Message);yield break;}
        using var payload=encode.Result;
        if(payload==null)yield break;
        using var source=ReplayPayload.OpenRead(payload.Path);
        int count=checked((int)((source.Length+ReplayChunkBytes-1)/ReplayChunkBytes));
        using var reader=new BinaryReader(source);
        for(int index=0;index<count&&IsOnline;index++){
            var chunk=new OnlineReplayChunk{matchId=replay.matchId,index=index,count=count,
                data=Convert.ToBase64String(reader.ReadBytes(ReplayChunkBytes))};
            foreach (ulong clientId in recipients)
                if (networkManager.ConnectedClients.ContainsKey(clientId)) Send(clientId, OnlineProtocol.ReplayChunk, chunk);
            yield return null;
        }
    }
    private void ReceiveReplay(OnlineReplayChunk chunk)
    {
        if (chunk == null || string.IsNullOrEmpty(chunk.matchId) || !expectedReplays.Contains(chunk.matchId)||decodingReplays.Contains(chunk.matchId)) return;
        try
        {
            if (chunk.count < 1 || (replayChunkCounts.TryGetValue(chunk.matchId,out int expectedCount)&&expectedCount!=chunk.count)
                || chunk.index < 0 || chunk.index >= chunk.count || chunk.data == null || chunk.data.Length > ReplayChunkBytes * 2)
                throw new InvalidDataException("录像分段无效。");
            if (!receivingReplays.TryGetValue(chunk.matchId, out var stream))
            {
                if (chunk.index != 0 || receivingReplays.Count >= 4) throw new InvalidDataException("录像分段缺失。");
                receivingReplays[chunk.matchId] = stream = new ReplayPayload();
                replayChunkCounts[chunk.matchId]=chunk.count;
            }
            if (stream.Stream.Length != (long)chunk.index * ReplayChunkBytes) throw new InvalidDataException("录像分段顺序无效。");
            byte[] part = Convert.FromBase64String(chunk.data);
            if (part.Length==0 || part.Length>ReplayChunkBytes || (chunk.index+1<chunk.count && part.Length!=ReplayChunkBytes))
                throw new InvalidDataException("录像分段长度无效。");
            stream.Stream.Write(part, 0, part.Length);
            replayReceiveDeadlines[chunk.matchId]=Time.realtimeSinceStartupAsDouble+60;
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
