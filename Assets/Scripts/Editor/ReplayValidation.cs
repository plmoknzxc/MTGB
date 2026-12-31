#if UNITY_EDITOR
using System;
using System.IO;
using UnityEditor;
using UnityEngine;

public static class ReplayValidation
{
    private static OnlineMatchSession session;
    private static double deadline, nextAction;
    private static int actions;
    public static string Result { get; private set; }
    public static string SamplePath { get; private set; }
    [MenuItem("MTGB/验证/回放/录制与文件")]
    public static void Run()
    {
        if (session != null) throw new InvalidOperationException("Already running");
        Result = "RUNNING"; actions = 0;
        var deck = DeckRepository.CreateDefaultDeck(CardDatabaseRepository.LoadAll());
        var config = new OnlineRoomConfig { formatId="none", bestOf=1, firstPlayerSeat=1, startingLife=20 };
        session = new OnlineMatchSession(Guid.NewGuid().ToString("N"), new[] {deck,deck}, 42,config,null,1);
        Check(session.IsSa,"Replay test did not use SA");
        deadline = EditorApplication.timeSinceStartup + 60;
        nextAction = 0;
        EditorApplication.update += Tick;
    }
    private static void Tick()
    {
        try
        {
            Check(EditorApplication.timeSinceStartup < deadline, "Session timed out");
            session.Poll(); Check(session.Failure == null, session.Failure);
            if (session.GetView(1).outcome.isFinished)
            {
                using var replay = session.CompleteReplay(new[] { "录像测试 · 玩家一", "录像测试 · 玩家二" }, 2, 3, 2, "Concession");
                Check(replay.FrameCount > 3 && replay.Duration > 0, "Missing recorded states");
                var bytes = replay.Encode();
                Check(System.Text.Encoding.ASCII.GetString(bytes,0,7)=="MTGBS1\n","Expected SA command file");
                string json;
                using(var src=new MemoryStream(bytes,7,bytes.Length-7))
                using(var gzip=new System.IO.Compression.GZipStream(src,System.IO.Compression.CompressionMode.Decompress))
                using(var reader=new StreamReader(gzip))json=reader.ReadToEnd();
                var document=Newtonsoft.Json.Linq.JObject.Parse(json);
                Check(document["frames"]==null && document["actions"]?["steps"]?.HasValues==true &&
                    !json.Contains("reviewLibrary") && !json.Contains("shuffleAuditFile") && !json.Contains("\"views\""),"Private or snapshot data in replay");
                var copy = ReplayRepository.Decode(bytes);
                var legacyArchive=ReplayRepository.Encode(new MatchReplay{matchId=copy.matchId,startedUtc=copy.startedUtc,
                    players=copy.players,winnerSeat=copy.winnerSeat,frames=copy.frames});
                Check(ReplayRepository.Decode(legacyArchive).FrameCount==copy.FrameCount,"Legacy snapshot support");
                document["actions"]["steps"][0]["check"]="0000000000000000";
                using(var corrupt=new MemoryStream()){
                    corrupt.Write(bytes,0,7);
                    using(var zip=new System.IO.Compression.GZipStream(corrupt,System.IO.Compression.CompressionMode.Compress,true))
                    using(var writer=new StreamWriter(zip))writer.Write(document.ToString(Newtonsoft.Json.Formatting.None));
                    Reject(()=>ReplayRepository.Decode(corrupt.ToArray()));
                }
                Check(copy.frames.Count == replay.FrameCount && copy.gameNumber == 2 && copy.bestOf == 3, "Roundtrip metadata");
                Check(copy.frames[0].views[0].awaitingInput || copy.frames[0].views[1].awaitingInput, "Recorded request was mutated");
                Check(ReplayRepository.FrameAt(copy, -1) == 0 && ReplayRepository.FrameAt(copy, double.MaxValue) == copy.frames.Count - 1, "Timeline boundaries");
                string root = Path.GetFullPath(Path.Combine(".tools", "replay-validation", Guid.NewGuid().ToString("N")));
                SamplePath = ReplayRepository.Save(copy, directory: root);
                string snapshotFile=Path.Combine(root,"snapshots.mtgbr");
                File.WriteAllBytes(snapshotFile,legacyArchive);
                var preview=ReplayRepository.ReadPreview(snapshotFile);
                Check(!preview.supportsTakeover && ReplayRepository.ReadPreview(SamplePath).supportsTakeover,
                    "Only SA action replays support trial play");
                var snapshots=ReplayRepository.Load(snapshotFile);
                try{Check(preview.duration==snapshots.Duration && snapshots.FrameCount==replay.FrameCount && snapshots.winnerSeat==copy.winnerSeat,"Snapshot file preview, timeline and winner");}
                finally{snapshots.ReleaseCache();}
                string duplicate = ReplayRepository.Save(copy, directory: root);
                Check(duplicate != SamplePath && duplicate.EndsWith(" (1).mtgbr"), "Duplicate overwrote replay");
                Check(ReplayRepository.Load(SamplePath).winnerSeat == 2, "Saved winner");
                Check(File.ReadAllBytes(SamplePath)[4]==(byte)'S',"Saving a loaded replay persisted snapshots");
                Check(ReferenceEquals(preview, ReplayRepository.ReadPreview(snapshotFile, true)), "Snapshot preview was read twice");
                var replaced = Path.Combine(root, "replacement.mtgbr");
                File.WriteAllBytes(replaced, bytes);
                var originalTime = File.GetLastWriteTimeUtc(replaced);
                ReplayRepository.ReadPreview(replaced);
                var legacy = System.Text.Encoding.ASCII.GetBytes("MTGBC1\n");
                string unsupported = Path.Combine(root,"unsupported.mtgbr");
                File.WriteAllBytes(unsupported,legacy);
                Reject(()=>ReplayRepository.ReadPreview(unsupported));
                Reject(()=>ReplayRepository.Load(unsupported));
                Reject(()=>ReplayRepository.Decode(legacy));
                Check(File.ReadAllBytes(unsupported).Length==legacy.Length,"Old file changed");
                bytes[0] = 0; Reject(() => ReplayRepository.Decode(bytes));
                File.WriteAllBytes(replaced, bytes);
                File.SetLastWriteTimeUtc(replaced, originalTime.AddSeconds(2));
                Reject(() => ReplayRepository.ReadPreview(replaced));
                File.Delete(replaced);
                copy.version = 99; Reject(() => ReplayRepository.Encode(copy)); copy.version = 1;
                copy.frames[1].time = -1; Reject(() => ReplayRepository.Encode(copy));
                Finish("PASS: real SA recording, immutable states, two viewpoints, per-game metadata, compressed roundtrip, filenames, duplicate suffix, seeking and invalid file rejection. " + SamplePath);
                return;
            }
            if (EditorApplication.timeSinceStartup < nextAction) return;
            for (int seat = 1; seat <= 2; seat++)
            {
                var view = session.GetView(seat).forge;
                if (!view.awaitingInput) continue;
                var action = actions >= 8
                    ? new GameAction { type = GameActionType.Concede, playerId = 1 }
                    : new GameAction { type = GameActionType.ConfirmChoice, playerId = seat, sourceObjectId = view.request.requestId, optionId = 0 };
                Check(session.ApplyAction(action).accepted, "Replay fixture action rejected");
                actions++; nextAction = EditorApplication.timeSinceStartup + .15; break;
            }
        }
        catch (Exception e) { Finish(e.ToString()); Debug.LogException(e); }
    }
    private static void Finish(string result)
    {
        EditorApplication.update -= Tick; session?.Dispose(); session = null;
        Result = result; Debug.Log(result);
    }
    private static void Check(bool condition, string message) { if (!condition) throw new InvalidOperationException(message); }
    private static void Reject(Action action)
    {
        try { action(); } catch (InvalidDataException) { return; }
        throw new InvalidOperationException("Invalid replay accepted");
    }
}
#endif
