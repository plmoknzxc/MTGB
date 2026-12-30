using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Threading;
using Newtonsoft.Json.Linq;

internal sealed partial class ClientReleaseUpdate
{
    const string PatchManifest = "mtgb-patch.json";
    const long MaxPayload = 12L * 1024 * 1024 * 1024;
    static readonly Regex DeviceName = new Regex(@"^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\.|$)",RegexOptions.IgnoreCase);

    internal static void ExtractPatch(string zip,string payload,string root,Version from,Version to,string[] roots,CancellationToken token,IProgress<string> progress=null)
    {
        using var archive=ZipFile.OpenRead(zip);
        var entries=new Dictionary<string,ZipArchiveEntry>(StringComparer.Ordinal);
        foreach(var entry in archive.Entries){
            if(entries.ContainsKey(entry.FullName))throw new InvalidDataException("增量包中有重复文件。");
            entries.Add(entry.FullName,entry);
        }
        if(!entries.TryGetValue(PatchManifest,out var description) || description.Length>32*1024*1024)
            throw new InvalidDataException("增量包缺少有效清单。");
        entries.Remove(PatchManifest);
        using var reader=new StreamReader(description.Open());
        var manifest=JObject.Parse(reader.ReadToEnd());
        if((int?)manifest["schema"]!=1 || (string)manifest["from"]!=from.ToString() ||
           (string)manifest["to"]!=to.ToString() || !(manifest["files"] is JArray files) ||
           File.ReadAllText(Path.Combine(root,"MTGB_Data","mtgb-version.txt")).Trim()!=from.ToString())
            throw new InvalidDataException("此增量包与当前安装版本不匹配。");
        // In an upgrade chain starting on a Java client, that older installer
        // requires two *unchanged local files* even in intermediate payloads.
        // The new installer never reads, stages or installs these retired paths.
        bool legacy=(int?)manifest["legacyBase"]==1;
        int retired=0;
        var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var checkedDirectories=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var buffer=new byte[128*1024];
        long total=0;
        int completed=0;
        var timer=Stopwatch.StartNew();
        var createdDirectories=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        void Report(bool force=false){
            if(progress!=null && (force || timer.ElapsedMilliseconds>=250)){
                progress.Report($"正在校验并准备文件  {100L*completed/Math.Max(1,files.Count)}%\n{completed:N0} / {files.Count:N0} 个文件");
                timer.Restart();
            }
        }
        Report(true);
        // Reconstruct only the published managed files. Retired files never enter the payload.
        foreach(var item in files){
            token.ThrowIfCancellationRequested();
            if(!(item is JArray row) || row.Count!=3)throw new InvalidDataException("增量文件清单有误。");
            string name=(string)row[0]??"", digest=(string)row[2];
            long length=(long)row[1];
            string[] parts=name.Split('/');
            if(legacy && (name==LegacyClientRetirement.Metadata || name==LegacyClientRetirement.Launcher)){
                if (!seen.Add(name) || length<=0 || digest==null || !Regex.IsMatch(digest,@"\A[0-9a-fA-F]{64}\z") ||
                    entries.ContainsKey(name)) throw new InvalidDataException("旧版迁移记录无效。");
                retired++;
                completed++;
                continue;
            }
            if(!roots.Contains(parts[0],StringComparer.Ordinal) || !seen.Add(name) ||
                parts.Any(p=>p.Length==0 || p.EndsWith(".") || p.EndsWith(" ") || DeviceName.IsMatch(p) ||
                p.IndexOfAny(Path.GetInvalidFileNameChars())>=0 || p.Contains("\\") || p.Contains(":")) ||
                length<0 || length>MaxPayload-total || digest==null || digest.Length!=64)
                throw new InvalidDataException("增量文件清单包含无效条目。");
            total+=length;
            string target=Path.Combine(payload,name);
            string targetDirectory=Path.GetDirectoryName(target);
            if(createdDirectories.Add(targetDirectory))Directory.CreateDirectory(targetDirectory);
            string source=null;
            Stream input;
            if(entries.TryGetValue(name,out var changed)){
                if(changed.Length!=length)throw new InvalidDataException("增量文件长度不符："+name);
                entries.Remove(name);
                input=changed.Open();
            }else{
                source=Path.Combine(root,name);
                if(!File.Exists(source))throw new InvalidDataException("本地程序文件缺失："+name+"。请修复客户端后重试。");
                for(string dir=Path.GetDirectoryName(source);dir!=root && checkedDirectories.Add(dir);dir=Path.GetDirectoryName(dir))
                    RejectLinkedFile(dir);
                RejectLinkedFile(source);
                input=File.OpenRead(source);
            }
            using(input)
            using(var hash=SHA256.Create()){
                // Keep the source open read-only through hashing and linking. Both trees are
                // on the installation volume. The swap only renames these files.
                bool tryLink=source!=null && Environment.OSVersion.Platform==PlatformID.Win32NT;
                using(var output=tryLink?null:new FileStream(target,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                    long processed=0;
                    int read;
                    while((read=input.Read(buffer,0,buffer.Length))>0){
                        token.ThrowIfCancellationRequested();
                        if(processed>length-read)throw new InvalidDataException("程序文件长度不符："+name);
                        hash.TransformBlock(buffer,0,read,buffer,0);
                        output?.Write(buffer,0,read);
                        processed+=read;
                        Report();
                    }
                    hash.TransformFinalBlock(Array.Empty<byte>(),0,0);
                    if(processed!=length || !string.Equals(BitConverter.ToString(hash.Hash).Replace("-",""),digest,StringComparison.OrdinalIgnoreCase))
                        throw new InvalidDataException("程序文件校验失败："+name+"。请修复客户端后重试。");
                }
                if(tryLink && !CreateHardLink(target,source,IntPtr.Zero)){
                    input.Position=0;
                    using var copy=new FileStream(target,FileMode.CreateNew,FileAccess.Write,FileShare.None);
                    int read;
                    while((read=input.Read(buffer,0,buffer.Length))>0){
                        token.ThrowIfCancellationRequested();
                        copy.Write(buffer,0,read);
                    }
                }
            }
            completed++;
            Report();
        }
        if(legacy && (retired!=2 || !seen.Contains(LegacyClientRetirement.Record)))
            throw new InvalidDataException("旧版迁移记录不完整。");
        Report(true);
        if(entries.Count!=0)throw new InvalidDataException("增量包包含清单以外的文件。");
        ValidatePayload(payload,to);
    }

    [DllImport("kernel32.dll",EntryPoint="CreateHardLinkW",CharSet=CharSet.Unicode,ExactSpelling=true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    static extern bool CreateHardLink(string newPath,string existingPath,IntPtr reserved);

    static void RejectLinkedFile(string path)
    {
        if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
            throw new InvalidDataException("无法使用链接的程序文件："+Path.GetFileName(path));
    }
}
