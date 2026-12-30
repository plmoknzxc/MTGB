using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;

public sealed partial class OnlineMatchService
{
    private readonly List<Task> serverReplayWrites = new List<Task>();
    private string serverReplayDirectory;

    private void InitializeServerReplayArchive()
    {
        // A LAN host also has a personal replay browser. Keep its server copy
        // out of that list when the player leaves without saving.
        serverReplayDirectory=IsClient ? Path.Combine(ReplayRepository.Root,"Server") : ReplayRepository.Root;
#if UNITY_EDITOR
        if (validationHistoryDirectory != null) serverReplayDirectory = validationHistoryDirectory;
#endif
        try { Directory.CreateDirectory(serverReplayDirectory); }
        catch(Exception error) { Debug.LogError("无法创建服务器录像目录："+error.Message); }
    }

    private Task<ReplayPayload> PrepareServerReplay(RecordedMatchReplay recording,bool send)
    {
        var replay=recording.Metadata;
        string directory=serverReplayDirectory??ReplayRepository.Root;
        string id=new string((replay.matchId??"").Where(c=>char.IsLetterOrDigit(c)||c=='-'||c=='_').Take(40).ToArray());
        string name=ReplayRepository.DefaultName(replay)+" G"+replay.gameNumber+" "+id;
        var task=Task.Run(()=>{
            using(recording){
                var payload=recording.Prepare();
                try{ReplayRepository.SaveFile(payload.Path,name,directory);}
                catch(Exception e)when(send){Debug.LogError("服务器录像保存失败："+e.Message);}
                finally{if(!send)payload.Dispose();}
                return send?payload:null;
            }
        });
        serverReplayWrites.Add(task);return task;
    }

    private void TickServerReplayArchives()
    {
        for(int i=serverReplayWrites.Count-1;i>=0;i--){
            var task=serverReplayWrites[i];if(!task.IsCompleted)continue;
            if(task.IsFaulted)Debug.LogError("服务器录像保存失败："+task.Exception.GetBaseException().Message);
            serverReplayWrites.RemoveAt(i);
        }
    }

    private void ArchiveOpenServerMatches()
    {
        if(!IsServer)return;
        foreach(var room in roomRegistry.Rooms.Where(r=>r.match!=null)){
            try {
                string[] players=Enumerable.Range(1,room.config.PlayerCapacity).Select(seat=>room.members.TryGetValue(seat,out var member)?member.displayName:"Player "+seat).ToArray();
                var replay=room.match.CompleteReplay(players,room.series?.gameNumber??1,room.series?.bestOf??1,0,"服务器停止，保存未完成对局。");
                if(replay.FrameCount>0)PrepareServerReplay(replay,false);
                else replay.Dispose();
            } catch(Exception error) { Debug.LogError("服务器停止时无法生成录像："+error.Message); }
        }
    }

    private void FlushServerReplayArchives()
    {
        // Archives use only worker threads. Finish writes before a normal stop
        // disposes the rooms or exits the process, independently of network sends.
        foreach(var task in serverReplayWrites){
            try { task.GetAwaiter().GetResult(); }
            catch(Exception error) { Debug.LogError("服务器录像保存失败："+error.Message); }
        }
        serverReplayWrites.Clear();
    }
}
