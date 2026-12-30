using System;
using System.Collections.Generic;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using UnityEngine;

/// <summary>The host, local practice and release builders require the same worker/index pair.</summary>
public static class SaRuntimeFiles
{
    public const string Protocol = "SA27";
    public const string Folder = "SaRuntime";
    public const string Table = "printings.tsv";

    // A Linux dedicated build reports LinuxServer. Both Linux targets ship the same binary.
    public static string WorkerName(RuntimePlatform platform) => WorkerName(
        platform is RuntimePlatform.LinuxServer or RuntimePlatform.LinuxPlayer or RuntimePlatform.LinuxEditor);

    public static string WorkerName(bool linux) => linux ? "mtgb-sa" : "mtgb-sa.exe";

    public static HashSet<string> ReadVerified(string executable, out string digest)
    {
        string table = Path.Combine(Path.GetDirectoryName(executable), Table);
        // Hash the UTF-8 rows in place. Only printing keys survive verification.
        byte[] bytes = ReadTableBytes(table);
        int start = bytes.Length >= 3 && bytes[0] == 0xef && bytes[1] == 0xbb && bytes[2] == 0xbf ? 3 : 0;
        int length = start;
        int lineCount = 0;
        for (int i = start; i < bytes.Length; i++)
        {
            byte ch = bytes[i];
            if (ch == '\r' && i + 1 < bytes.Length && bytes[i + 1] == '\n') continue;
            if (ch == '\n') lineCount++;
            bytes[length++] = ch;
        }
        int end = Array.IndexOf(bytes, (byte)'\n', start, length - start);
        if (end <= start) throw new InvalidDataException("对局程序的印刷表缺少版本。");
        string[] header = Encoding.UTF8.GetString(bytes, start, end - start).Split('\t');
        if (header.Length != 3 || header[0] != Protocol || header[1].Length != 64 || header[2].Length != 64)
            throw new InvalidDataException("对局程序与当前版本不匹配。");

        using var hash = SHA256.Create();
        static string Hex(byte[] value) => BitConverter.ToString(value).Replace("-", "");
        int rows = end + 1;
        if (Hex(hash.ComputeHash(bytes, rows, length - rows)) != header[2])
            throw new InvalidDataException("对局程序的印刷表校验失败。");
        using var stream = File.OpenRead(executable);
        if (Hex(hash.ComputeHash(stream)) != header[1])
            throw new InvalidDataException("对局程序校验失败。");
        var printings = new HashSet<string>(lineCount, StringComparer.Ordinal);
        for (int pos = rows; pos < length; pos = end + 1)
        {
            int split = -1;
            for (end = pos; end < length && bytes[end] != '\n' && bytes[end] != '\r'; end++)
                if (bytes[end] == '\t' && split < 0) split = end;
            if (split <= pos || split == end - 1 || !printings.Add(Encoding.UTF8.GetString(bytes, pos, split - pos)))
                throw new InvalidDataException("对局程序的印刷表包含错误或重复的记录。");
        }
        if (printings.Count == 0) throw new InvalidDataException("对局程序的印刷表为空。");
        digest = header[1];
        return printings;
    }

    static byte[] ReadTableBytes(string path)
    {
        byte[] bytes = File.ReadAllBytes(path);
        try
        {
            // Normal distributions are UTF-8. Validate the names as well as the keys
            // before hashing the original bytes, without allocating a UTF-16 table.
            new UTF8Encoding(false, true).GetCharCount(bytes);
            return bytes;
        }
        catch (DecoderFallbackException)
        {
            // Keep File.ReadAllText's BOM detection and replacement behavior for
            // legacy files, using the same snapshot that was just read.
            using var reader = new StreamReader(new MemoryStream(bytes, false));
            return Encoding.UTF8.GetBytes(reader.ReadToEnd());
        }
    }

    public static void VerifyDistribution(string streaming, bool linux)
    {
        string folder = Path.Combine(streaming, Folder);
        ReadVerified(Path.Combine(folder, WorkerName(linux)), out _);
        foreach (string notice in new[] { "SA-NOTICE.txt", "SA-LICENSE.txt", "Rust-Licenses.txt" })
            if (new FileInfo(Path.Combine(folder, notice)).Length == 0)
                throw new InvalidDataException("对局程序发行说明为空 " + notice);
    }
}
