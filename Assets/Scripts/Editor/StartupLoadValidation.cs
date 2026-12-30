using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using UnityEditor;
using UnityEngine;

// Run in Play Mode, once the menu is ready, to measure full reads rather than warm static caches.
public static class StartupLoadValidation
{
    [MenuItem("MTGB/验证/启动加载")]
    public static async void Run()
    {
        if (!Application.isPlaying) { UnityEngine.Debug.LogError("Run startup validation in Play Mode."); return; }
        string streaming=Application.streamingAssetsPath;
        string root=CardDataFiles.Root;
        using var temporary=new CatalogScratch();
        string scratch=temporary.DirectoryPath;
        SessionState.SetString("Startup.Validation","running");
        try
        {
            string result=await Task.Run(()=>
            {
                var report=new List<string>();
                var expected=CardDataFiles.ReadManifest(root);
                for(int i=0;i<3;i++)
                {
                    var sw=Stopwatch.StartNew();
                    CardDataFiles.Verify(streaming);
                    var cards=CardCatalogStore.Load(root,new List<string>(),CancellationToken.None);
                    if(cards.Count!=expected.printings) throw new Exception("Unexpected catalog count: "+cards.Count);
                    report.Add("Full load "+(i+1)+": "+sw.ElapsedMilliseconds+" ms, "+cards.Count+" printings");
                }
                string directory=Path.Combine(scratch,CardDataFiles.Folder);
                Directory.CreateDirectory(directory);
                foreach(string file in new[]{"Construction.zip",CardCatalogStore.FileName,"data.json"})
                    File.Copy(Path.Combine(root,file),Path.Combine(directory,file));
                foreach(string file in new[]{"CardFlavor.jsonl","DeckEditorRules.json"})
                    File.Copy(Path.Combine(streaming,file),Path.Combine(scratch,file));
                Action load=()=>CardDataFiles.Verify(scratch);
                load();report.Add("Valid fixture: PASS");
                foreach(string file in new[]{Path.Combine(directory,"Construction.zip"),
                    Path.Combine(directory,CardCatalogStore.FileName),Path.Combine(scratch,"DeckEditorRules.json"),
                    Path.Combine(scratch,"CardFlavor.jsonl")})
                {
                    string name=Path.GetFileName(file);
                    File.Move(file,file+".saved");
                    Reject(load,"Missing "+name,report);
                    File.WriteAllText(file,"modified");
                    Reject(load,"Changed "+name,report);
                    File.Delete(file); File.Move(file+".saved",file);
                }
                string manifest=Path.Combine(directory,"data.json");
                File.WriteAllText(manifest,"{}");
                Reject(load,"Invalid manifest",report);
                File.Copy(Path.Combine(root,"data.json"),manifest,true);
                File.Delete(Path.Combine(scratch,"CardFlavor.jsonl"));
                CardDataFiles.Verify(scratch,server:true);
                Reject(load,"Missing flavor allowed only on a server",report);
                File.Copy(Path.Combine(streaming,"CardFlavor.jsonl"),Path.Combine(scratch,"CardFlavor.jsonl"));
                using(var cancel=new CancellationTokenSource())
                {
                    cancel.Cancel();
                    try {CardCatalogStore.Load(directory,new List<string>(),cancel.Token);throw new Exception("Cancellation ignored");}
                    catch(OperationCanceledException) {report.Add("Cancellation: PASS");}
                }
                load();report.Add("Retry after failures: PASS");
                return string.Join("\n",report);
            });
            SessionState.SetString("Startup.Validation",result);UnityEngine.Debug.Log(result);
        }
        catch(Exception error) {SessionState.SetString("Startup.Validation",error.ToString());UnityEngine.Debug.LogException(error);}
    }
    static void Reject(Action load,string name,List<string> report)
    {
        try {load();} catch(Exception error) when(error is IOException || error is InvalidDataException) {report.Add(name+": PASS");return;}
        throw new Exception(name+" was incorrectly accepted");
    }
}
