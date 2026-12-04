using System;
using System.Collections.Generic;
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

    internal static void ExtractPatch(string zip,string payload,string root,Version from,Version to,string[] roots,CancellationToken token)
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
        var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var checkedDirectories=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var buffer=new byte[128*1024];
        long total=0;
        // Reconstruct only the published managed files. Retired files never enter the payload.
        foreach(var item in files){
            token.ThrowIfCancellationRequested();
            if(!(item is JArray row) || row.Count!=3)throw new InvalidDataException("增量文件清单有误。");
            string name=(string)row[0]??"", digest=(string)row[2];
            long length=(long)row[1];
            string[] parts=name.Split('/');
            if(!roots.Contains(parts[0],StringComparer.Ordinal) || !seen.Add(name) ||
                parts.Any(p=>p.Length==0 || p.EndsWith(".") || p.EndsWith(" ") || DeviceName.IsMatch(p) ||
                p.IndexOfAny(Path.GetInvalidFileNameChars())>=0 || p.Contains("\\") || p.Contains(":")) ||
                length<0 || length>MaxPayload-total || digest==null || digest.Length!=64)
                throw new InvalidDataException("增量文件清单包含无效条目。");
            total+=length;
            string target=Path.Combine(payload,name);
            Directory.CreateDirectory(Path.GetDirectoryName(target));
            Stream input;
            if(entries.TryGetValue(name,out var changed)){
                if(changed.Length!=length)throw new InvalidDataException("增量文件长度不符："+name);
                entries.Remove(name);
                input=changed.Open();
            }else{
                string source=Path.Combine(root,name);
                if(!File.Exists(source))throw new InvalidDataException("本地程序文件缺失："+name+"。请修复客户端后重试。");
                for(string dir=Path.GetDirectoryName(source);dir!=root && checkedDirectories.Add(dir);dir=Path.GetDirectoryName(dir))
                    RejectLinkedFile(dir);
                RejectLinkedFile(source);
                input=File.OpenRead(source);
            }
            using(input)
            using(var output=new FileStream(target,FileMode.CreateNew,FileAccess.Write,FileShare.None))
            using(var hash=SHA256.Create()){
                int read;
                while((read=input.Read(buffer,0,buffer.Length))>0){
                    token.ThrowIfCancellationRequested();
                    if(output.Position>length-read)throw new InvalidDataException("程序文件长度不符："+name);
                    hash.TransformBlock(buffer,0,read,buffer,0);
                    output.Write(buffer,0,read);
                }
                hash.TransformFinalBlock(Array.Empty<byte>(),0,0);
                if(output.Position!=length || !string.Equals(BitConverter.ToString(hash.Hash).Replace("-",""),digest,StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("程序文件校验失败："+name+"。请修复客户端后重试。");
            }
        }
        if(entries.Count!=0)throw new InvalidDataException("增量包包含清单以外的文件。");
        ValidatePayload(payload,to);
    }

    static void RejectLinkedFile(string path)
    {
        if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
            throw new InvalidDataException("无法使用链接的程序文件："+Path.GetFileName(path));
    }
}
