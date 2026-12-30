using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;

// Prepared display database. SA resolves game actions separately.
// Strings are shared across printings, so repeated names/rules are decoded just once.
public static class CardCatalogStore
{
    public const string FileName = "catalog.mtgbcache";
    const int Magic = 0x4247544d;
    const int Version = 1;
    const int EndMarker = 0x454e4421;
    const int MaxCount = 2000000;

    public static List<CardDefinition> Load(string root, List<string> warnings, CancellationToken cancellation)
    {
        var config = CardDataFiles.ReadManifest(root);
        bool authorityOnly = false;
#if UNITY_SERVER && !UNITY_EDITOR
        authorityOnly = true;
#endif
        var cards = Read(Path.Combine(root, FileName), config.catalogHash, root, warnings, cancellation, authorityOnly);
        if (cards.Count != config.printings) throw new InvalidDataException("卡牌数据库记录数与清单不符。");
        return cards;
    }

    public static List<CardDefinition> Read(string path, string catalogHash, string sourceRoot,
        List<string> warnings, CancellationToken cancellation, bool authorityOnly = false)
    {
        cancellation.ThrowIfCancellationRequested();
        if (!File.Exists(path)) throw new FileNotFoundException("缺少预生成卡牌数据库，请重新生成或安装完整游戏资源。", path);
        var file = new FileInfo(path);
        if (file.Length > 512L * 1024 * 1024) throw new InvalidDataException("卡牌数据库过大。");
        using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read, 65536, FileOptions.SequentialScan);
        using var reader = new BinaryReader(stream, Encoding.UTF8);
        ReadHeader(reader, catalogHash);
        ReadString(reader); // Flavor source digest, used by the build pipeline only.
        int stringCount = Count(reader);
        if (stringCount < 2) throw new InvalidDataException("卡牌字符串表无效。");
        var strings = new string[stringCount];
        strings[1] = string.Empty;
        byte[] buffer = new byte[4096];
        StringUse[] uses = null;
        if (authorityOnly)
        {
            // Discover the required strings without retaining the file or any display faces.
            // Run the same record reader twice so the two passes cannot drift apart.
            long tableStart = stream.Position;
            for (int i = 2; i < stringCount; i++)
            {
                cancellation.ThrowIfCancellationRequested();
                ReadStringBytes(reader, ref buffer);
            }
            uses = new StringUse[stringCount];
            ReadRecords(uses);
            stream.Position = tableStart;
        }
        for (int i = 2; i < stringCount; i++)
        {
            cancellation.ThrowIfCancellationRequested();
            int length = ReadStringBytes(reader, ref buffer);
            if (uses != null && (uses[i] == StringUse.Display ||
                (uses[i] == StringUse.Rules && !CouldBeCompanion(buffer, length)))) continue;
            strings[i] = Encoding.UTF8.GetString(buffer, 0, length);
        }
        return ReadRecords(null);

        List<CardDefinition> ReadRecords(StringUse[] mark)
        {
            string S(StringUse use = StringUse.Root)
            {
                int id = reader.ReadInt32();
                if ((uint)id >= (uint)strings.Length) throw new InvalidDataException("卡牌字符串索引无效。");
                if (mark != null && use > mark[id]) mark[id] = use;
                return authorityOnly && use == StringUse.Display ? null : strings[id];
            }
            int count = Count(reader);
            if (count == 0) throw new InvalidDataException("卡牌数据库为空。");
            var cards = mark == null ? new List<CardDefinition>(count) : null;
            var scratch = mark == null ? null : new CardDefinition(false);
            var ambiguous = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            for (int i = 0; i < count; i++)
            {
                cancellation.ThrowIfCancellationRequested();
                var c = scratch ?? new CardDefinition(!authorityOnly);
                c.cardID = reader.ReadInt32();
                c.cardName = S();
                c.printingSet = S();
                c.printingArtIndex = reader.ReadInt32();
                c.printingAmbiguous = reader.ReadBoolean();
                c.printingDeckLimit = reader.ReadInt32();
                c.printingSplitType = S();
                c.oracleID = S();
                c.setCode = S();
                c.collectorNumberText = S();
                c.cardTypes = (CardType)reader.ReadInt32();
                c.supertypes = (CardSupertype)reader.ReadInt32();
                c.subtypes = S();
                c.description = S(StringUse.Rules);
                c.manaCost = S();
                c.attack = reader.ReadInt32();
                c.defence = reader.ReadInt32();
                c.loyalty = reader.ReadInt32();
                c.battleDefense = reader.ReadInt32();
                c.flavorText = S(StringUse.Display);
                c.sourceDatabasePath = path;
                int faces = Count(reader, 64);
                if (faces == 0) throw new InvalidDataException("卡牌缺少牌面。");
                if (!authorityOnly) c.features.Capacity = faces;
                for (int f = 0; f < faces; f++)
                {
                    int faceIndex = reader.ReadInt32(), featureIndex = reader.ReadInt32();
                    var role = (CardFeatureRole)reader.ReadInt32();
                    string name = S(StringUse.Display);
                    var types = (CardType)reader.ReadInt32();
                    var supertypes = (CardSupertype)reader.ReadInt32();
                    string subtypes = S(StringUse.Display), description = S(StringUse.Display), manaCost = S(StringUse.Display);
                    int attack = reader.ReadInt32(), defence = reader.ReadInt32(), loyalty = reader.ReadInt32(), battleDefense = reader.ReadInt32();
                    string power = S(StringUse.Display), toughness = S(StringUse.Display);
                    // Consume and validate every index even for omitted faces.
                    if (authorityOnly) continue;
                    var face = new CardFeatureDefinition
                    {
                        faceIndex = faceIndex, featureIndex = featureIndex, role = role,
                        cardName = name, cardTypes = types, supertypes = supertypes,
                        subtypes = subtypes, description = description, manaCost = manaCost,
                        attack = attack, defence = defence, loyalty = loyalty, battleDefense = battleDefense,
                        powerExpression = power, toughnessExpression = toughness
                    };
                    if (!string.IsNullOrEmpty(face.description))
                        face.ruleEntries.Add(new CardRuleEntryDefinition { text = face.description });
                    c.features.Add(face);
                }
                if (mark != null) continue;
                if (authorityOnly && c.description != null && !DeckCompanion.IsCompanion(c)) c.description = null;
                if (c.printingAmbiguous) ambiguous.Add(c.PrintingKey);
                cards.Add(c);
            }
            if (reader.ReadInt32() != EndMarker || stream.Position != stream.Length)
                throw new InvalidDataException("卡牌数据库内容不完整。");
            if (ambiguous.Count > 0) warnings.Add($"印刷目录含 {ambiguous.Count} 个歧义印刷键；这些条目不能提交对局。");
            return cards;
        }
    }

    // Higher-priority uses win when several fields reference the same string.
    enum StringUse : byte { Display, Rules, Root }

    // Cheap negative filter only. DeckCompanion still decides which rules to retain.
    static bool CouldBeCompanion(byte[] bytes, int length)
    {
        for (int i = 0; i < length; i++)
            if ((i == 0 || bytes[i - 1] == '\n') && (bytes[i] == 'C' || bytes[i] == 'c')) return true;
        return false;
    }

    static void ReadHeader(BinaryReader reader, string catalogHash)
    {
        if (reader.ReadInt32() != Magic || reader.ReadInt32() != Version)
            throw new InvalidDataException("卡牌数据库版本不匹配，请重新生成或更新游戏资源。");
        if (ReadString(reader) != catalogHash)
            throw new InvalidDataException("卡牌数据库格式与当前版本不匹配，请重新生成或更新游戏资源。");
    }

    static int Count(BinaryReader reader, int maximum = MaxCount)
    {
        int value = reader.ReadInt32();
        if (value < 0 || value > maximum) throw new InvalidDataException("卡牌数据库记录数无效。");
        return value;
    }

    static string ReadString(BinaryReader reader)
    {
        int length = Count(reader, 1024 * 1024);
        byte[] bytes = reader.ReadBytes(length);
        if (bytes.Length != length) throw new EndOfStreamException("卡牌数据库被截断。");
        return Encoding.UTF8.GetString(bytes);
    }

    static int ReadStringBytes(BinaryReader reader, ref byte[] buffer)
    {
        int length = Count(reader, 1024 * 1024);
        if (length > buffer.Length) Array.Resize(ref buffer, length);
        int read = 0;
        while (read < length)
        {
            int part = reader.Read(buffer, read, length - read);
            if (part == 0) throw new EndOfStreamException("卡牌数据库被截断。");
            read += part;
        }
        return length;
    }

#if UNITY_EDITOR
    public static bool MatchesSources(string path, string catalogHash, string flavorHash)
    {
        try
        {
            using (var stream = File.OpenRead(path))
            using (var reader = new BinaryReader(stream, Encoding.UTF8))
            {
                ReadHeader(reader, catalogHash);
                return ReadString(reader) == flavorHash;
            }
        }
        catch (IOException) { return false; }
        catch (InvalidDataException) { return false; }
    }

    public static void Write(string path, string catalogHash, string flavorHash, IReadOnlyList<CardDefinition> cards)
    {
        var strings = new List<string> { null, string.Empty };
        var ids = new Dictionary<string, int>(StringComparer.Ordinal) { [string.Empty] = 1 };
        int Id(string value)
        {
            if (value == null) return 0;
            if (!ids.TryGetValue(value, out int id)) { id = strings.Count; ids.Add(value, id); strings.Add(value); }
            return id;
        }
        // Collect using the same record writer; the second pass emits stable string indices.
        void Records(BinaryWriter w)
        {
            void S(string s) { w.Write(Id(s)); }
            w.Write(cards.Count);
            foreach (var c in cards)
            {
                w.Write(c.cardID); S(c.cardName); S(c.printingSet); w.Write(c.printingArtIndex); w.Write(c.printingAmbiguous);
                w.Write(c.printingDeckLimit); S(c.printingSplitType); S(c.oracleID); S(c.setCode); S(c.collectorNumberText);
                w.Write((int)c.cardTypes); w.Write((int)c.supertypes); S(c.subtypes); S(c.description); S(c.manaCost);
                w.Write(c.attack); w.Write(c.defence); w.Write(c.loyalty); w.Write(c.battleDefense); S(c.flavorText);
                w.Write(c.features.Count);
                foreach (var f in c.features)
                {
                    w.Write(f.faceIndex); w.Write(f.featureIndex); w.Write((int)f.role); S(f.cardName);
                    w.Write((int)f.cardTypes); w.Write((int)f.supertypes); S(f.subtypes); S(f.description); S(f.manaCost);
                    w.Write(f.attack); w.Write(f.defence); w.Write(f.loyalty); w.Write(f.battleDefense);
                    S(f.powerExpression); S(f.toughnessExpression);
                }
            }
        }
        using (var sink = new BinaryWriter(Stream.Null)) Records(sink);
        string temp = path + ".tmp";
        try
        {
            using (var file = File.Create(temp))
            using (var writer = new BinaryWriter(file, Encoding.UTF8))
            {
                void S(string value) { var bytes = Encoding.UTF8.GetBytes(value); writer.Write(bytes.Length); writer.Write(bytes); }
                writer.Write(Magic); writer.Write(Version); S(catalogHash); S(flavorHash);
                writer.Write(strings.Count);
                for (int i = 2; i < strings.Count; i++) S(strings[i]);
                Records(writer); writer.Write(EndMarker);
            }
            if (File.Exists(path)) File.Replace(temp, path, null); else File.Move(temp, path);
        }
        finally { if (File.Exists(temp)) File.Delete(temp); }
    }
#endif
}
