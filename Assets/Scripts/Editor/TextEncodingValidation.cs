#if UNITY_EDITOR
using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using Unity.Collections;
using Unity.Netcode;
using UnityEngine;

public static class TextEncodingValidation
{
    [Serializable] sealed class Payload { public string text; }
    [Serializable] sealed class Reply { public string type, session; }
    public static string Run()
    {
        string sample="不可选、繁茂丘陵／カードを選択／English café e\u0301／𠮷🌲\"\\\n第二行\t終わり";
        string json=JsonUtility.ToJson(new Payload{text=string.Concat(Enumerable.Repeat(sample,512))});
        string identifier = JsonUtility.FromJson<Payload>(json).text;
        string config = Path.Combine(Application.temporaryCachePath, "中文-日本語-" + Guid.NewGuid().ToString("N") + ".json");
        string worker = Path.Combine(Application.streamingAssetsPath, SaRuntimeFiles.Folder,
            Application.platform == RuntimePlatform.LinuxEditor ? "mtgb-sa" : "mtgb-sa.exe");
        SaRuntimeFiles.ReadVerified(worker, out _);
        var library = new { cards = new[] { new { setCode="10E", collectorNumber="364", count=60 } } };
        try
        {
            File.WriteAllText(config, Newtonsoft.Json.JsonConvert.SerializeObject(new {
                session=identifier, seed=51, firstPlayerSeat=1, startingLife=20, decks=new[] {library,library}
            }));
            var info = new ProcessStartInfo {
                FileName=worker, Arguments="\"" + config + "\"", WorkingDirectory=Application.temporaryCachePath,
                UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true
            };
            Utf8ProcessIO.Configure(info);
            using var process = new Process{StartInfo=info};
            process.Start();
            try
            {
                var stderr=process.StandardError.ReadToEndAsync();
                var first=process.StandardOutput.ReadLineAsync();
                if(!first.Wait(20000) || first.Result==null) throw new Exception("SA UTF-8 pipe did not start.");
                var reply=JsonUtility.FromJson<Reply>(first.Result);
                if (reply.type!="request" || reply.session!=identifier) throw new Exception("SA session identifier changed on output.");
                var remaining=process.StandardOutput.ReadToEndAsync();
                process.StandardInput.WriteLine(Newtonsoft.Json.JsonConvert.SerializeObject(new {type="shutdown",session=identifier}));
                process.StandardInput.Close();
                if(!process.WaitForExit(10000))throw new Exception("SA UTF-8 pipe timed out");
                if(process.ExitCode!=0 || remaining.Result.Length!=0)throw new Exception("SA input failure "+stderr.Result);
            }
            finally {if(!process.HasExited)process.Kill();}
        }
        finally {File.Delete(config);}
        using(var writer=new FastBufferWriter(json.Length*2+16,Allocator.Temp))
        {
            writer.WriteValueSafe(json);
            using var reader=new FastBufferReader(writer,Allocator.Temp);
            reader.ReadValueSafe(out string decoded);if(decoded!=json)throw new Exception("Network Unicode round trip failed");
        }
        var replay=new MatchReplay{matchId="unicode",startedUtc=DateTime.UtcNow.ToString("O"),players=new[]{sample,"日本語"},reason=sample};
        replay.frames.Add(new ReplayFrame{time=0,views=new[]{new DuelSeatView{seat=1,players=Array.Empty<DuelPlayerView>()},new DuelSeatView{seat=2,players=Array.Empty<DuelPlayerView>()}}});
        var restored=ReplayRepository.Decode(ReplayRepository.Encode(replay));
        if(restored.players[0]!=sample || restored.reason!=sample)throw new Exception("Replay UTF-8 round trip failed");
        string folder=".tools/validation/encoding";Directory.CreateDirectory(folder);
        string path=Path.Combine(folder,"中文-日本語.txt");File.WriteAllText(path,json);
        if(File.ReadAllText(path)!=json)throw new Exception("File Unicode round trip failed");
        string result="PASS Chinese, Japanese, Latin, emoji, quotes, newlines, SA session pipe, Netcode, replay, Unicode filename and contents.";
        File.WriteAllText(Path.Combine(folder,"result.txt"),result);return result;
    }
}
#endif
