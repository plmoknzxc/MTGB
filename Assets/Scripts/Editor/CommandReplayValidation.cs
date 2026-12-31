#if UNITY_EDITOR
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Threading.Tasks;
using UnityEditor;
using UnityEngine;

// A real four-seat session with a planar stack and enough actions to cross the old raw limit.
public static class CommandReplayValidation
{
    const long OldLimit=256L*1024*1024;
    static readonly string Folder=Path.GetFullPath(".tools/replay-actions");
    static readonly MethodInfo Compact=typeof(MatchReplay).Assembly.GetType("ServerSnapshotJson").GetMethod("SerializeReplayFrame",BindingFlags.Static|BindingFlags.NonPublic);
    static OnlineMatchSession session;
    static Task verify;
    static long raw,lastSequence;
    static int actions,lastRoll,turns;
    static bool stack,draw;
    static DateTime deadline;
    public static string Result {get;private set;}
    [MenuItem("MTGB/验证/回放/四人长局 SA 操作重演")]
    public static void Run(){
        if(session!=null||verify!=null)throw new InvalidOperationException("Already running");
        Directory.CreateDirectory(Folder);
        var deck=new DeckDefinition();deck.cards.Add(new DeckEntry{setCode="10E",collectorNumber="364",count=120});
        var cfg=new OnlineRoomConfig{formatId="none",twoHeadedGiant=true,planechase=true,startingLife=30,firstPlayerSeat=1};
        session=new OnlineMatchSession("long-four-plane",Enumerable.Repeat(deck,4).ToArray(),72,cfg,null,1);
        raw=lastSequence=0;actions=lastRoll=turns=0;stack=draw=false;
        deadline=DateTime.UtcNow.AddMinutes(8);Result="RUNNING";
        EditorApplication.update+=Tick;
    }
    static void Tick(){
        try{
            if(verify!=null){
                if(!verify.IsCompleted)return;
                verify.GetAwaiter().GetResult();Finish("PASS "+Result);return;
            }
            if(DateTime.UtcNow>deadline)throw new TimeoutException("Long replay fixture timed out");
            session.Poll();if(session.Failure!=null)throw new Exception(session.Failure);
            if(!session.Ready||session.AppliedSequence==lastSequence)return;
            var players=Enumerable.Range(1,4).Select(i=>session.GetView(i)).ToArray();
            var boards=players.Select(p=>p.forge).ToArray();
            if(lastSequence!=session.AppliedSequence){
                lastSequence=session.AppliedSequence;
                raw+=Encoding.UTF8.GetByteCount((string)Compact.Invoke(null,new object[]{new ReplayFrame{time=actions,views=boards}}))+1;
                stack|=boards.Any(b=>b.stackCount>0);turns=Math.Max(turns,boards[0].turn);
                draw|=boards.Any(b=>b.turn>1&&b.players.Any(p=>p.handCount>7));
            }
            if(players[0].outcome.isFinished||raw>OldLimit+1024*1024&&stack&&draw){
                if(raw<=OldLimit||!stack||!draw)throw new Exception("Insufficient fixture coverage: "+raw+" "+stack+" "+draw);
                var recording=session.CompleteReplay(new[]{"A","B","C","D"},1,1,players[0].outcome.winnerPlayerId,"长局测试");
                int count=recording.FrameCount;string path=Path.Combine(Folder,"four-long.mtgbr");
                session.Dispose();session=null;
                verify=Task.Run(()=>{
                    using(recording) File.WriteAllBytes(path,recording.Encode());
                    var replay=ReplayRepository.Load(path);
                    try{
                        if(replay.FrameCount!=count||replay.players.Length!=4||replay.Frame(count-1).views[0].turn!=turns||
                            replay.Frame(count/2).views.Length!=4||ReplayRepository.FrameAt(replay,replay.Duration)!=count-1)
                            throw new Exception("Long replay did not reconstruct the final or sought frames");
                        Result=$"{count} frames; {actions} actions; {turns} turns; raw {raw} bytes; archive {new FileInfo(path).Length} bytes; stack and draw verified";
                    }finally{replay.ReleaseCache();}
                });
                if (!verify.IsCompleted) Result="VERIFYING "+count+" frames";return;
            }
            var view=boards.FirstOrDefault(v=>v.awaitingInput&&v.request!=null);
            if(view==null)return;
            var r=view.request;var choices=r.options.Where(o=>!o.disabled).ToArray();
            var die=choices.FirstOrDefault(o=>o.id=="card:"+view.planarDieId&&view.phase=="MAIN1"&&view.planarDieCost==0&&lastRoll!=view.turn);
            var choice=die??choices.FirstOrDefault(o=>o.id.StartsWith("confirm")&&r.kind=="OrderCards")
                ??choices.FirstOrDefault(o=>r.kind=="OrderCards"&&o.id.StartsWith("select:")&&!o.selected)
                ??choices.FirstOrDefault(o=>o.id=="keep"||o.id=="ok"||o.id=="confirm"||o.id=="confirm-cards"||o.id=="yes")??choices.FirstOrDefault(o=>!o.selected)??choices.First();
            if(die!=null)lastRoll=view.turn;
            var result=session.ApplyAction(new GameAction{type=GameActionType.ConfirmChoice,playerId=r.seat,sourceObjectId=r.requestId,optionId=Array.IndexOf(r.options,choice)});
            if(!result.accepted)throw new Exception("Rejected "+r.kind+" "+choice.id);
            deadline=DateTime.UtcNow.AddMinutes(2);
            actions++;if(actions%100==0)Result="RUNNING "+actions+" / "+raw;
        }catch(Exception e){Finish("FAIL "+e);}
    }
    static void Finish(string result){
        EditorApplication.update-=Tick;session?.Dispose();session=null;verify=null;Result=result;
        File.WriteAllText(Path.Combine(Folder,"long-result.txt"),result);Debug.Log(result);
    }
}
#endif
