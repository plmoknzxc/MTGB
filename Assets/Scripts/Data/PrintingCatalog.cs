#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using UnityEngine;

// Editor-only input for regenerating the display cache. The source is the same
// pinned, data-only face archive consumed by Tools/SaBridge/card_data.py.
public static class PrintingCatalog
{
    public static string ArchivePath => Path.Combine(PrintingKeyUtility.ApplicationRoot,
        "Tools", "SaBridge", "data", "printing-faces.zip");

    [Serializable]
    private sealed class Printing
    {
        // Field spelling is part of the pinned, data-only archive format.
        public string key, forgeSet, name, splitType;
        public int artIndex;
        public int deckLimit;
        public bool ambiguous;
        public Face[] faces;
    }

    [Serializable]
    private sealed class Face
    {
        public string name, manaCost, text, power, toughness, loyalty, defense;
        public string[] types, supertypes, subtypes;
    }

    public static List<CardDefinition> Load(string archivePath, string dataRoot, List<string> warnings,
        CancellationToken cancellation)
    {
        cancellation.ThrowIfCancellationRequested();
        var info = CardDataFiles.ReadManifest(dataRoot);
        using var file = File.OpenRead(archivePath);
        using var archive = new ZipArchive(file, ZipArchiveMode.Read);
        var sourceEntry = archive.GetEntry("catalog.jsonl");
        if (archive.Entries.Count != 1 || sourceEntry == null || sourceEntry.Length > 512L * 1024 * 1024)
            throw new InvalidDataException("印刷资料包格式错误。");
        using (var sha = SHA256.Create())
        using (var input = sourceEntry.Open())
        {
            var actual = BitConverter.ToString(sha.ComputeHash(input)).Replace("-", "");
            if (!string.Equals(actual, info.catalogHash, StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("印刷资料包和当前卡牌数据版本不一致。");
        }
        string path = Path.Combine(dataRoot, CardCatalogStore.FileName);
        using var reader = new StreamReader(sourceEntry.Open(), new UTF8Encoding(false, true));
        var cards = new List<CardDefinition>();
        int id = 0;
        var ambiguous = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        while (reader.ReadLine() is string line)
        {
            cancellation.ThrowIfCancellationRequested();
            Printing source = JsonUtility.FromJson<Printing>(line);
            if (source?.faces == null || source.faces.Length == 0)
                throw new InvalidDataException("印刷目录条目缺少牌面。");
            int slash = source.key.IndexOf('/');
            if (slash <= 0 || slash == source.key.Length - 1) throw new InvalidDataException("无效印刷键：" + source.key);
            Face front = source.faces[0];
            var card = new CardDefinition
            {
                cardID = ++id, cardName = source.name,
                setCode = source.key.Substring(0, slash), collectorNumberText = source.key.Substring(slash + 1),
                sourceDatabasePath = path, printingSet = source.forgeSet, printingArtIndex = source.artIndex,
                printingAmbiguous = source.ambiguous, printingSplitType = source.splitType, printingDeckLimit = source.deckLimit,
                // Stable historical keys keep saved decks and printing groups compatible.
                oracleID = "forge:" + source.name,
                cardTypes = Types(front.types), supertypes = Supertypes(front.supertypes),
                subtypes = string.Join(" ", front.subtypes ?? Array.Empty<string>()),
                manaCost = Cost(front.manaCost), description = Text(front.text),
                attack = Number(front.power), defence = Number(front.toughness),
                loyalty = Number(front.loyalty), battleDefense = Number(front.defense),
                features = new List<CardFeatureDefinition>()
            };
            for (int f = 0; f < source.faces.Length; f++)
            {
                Face face = source.faces[f];
                bool separateFace = source.splitType == "Transform" || source.splitType == "Modal" || source.splitType == "Meld";
                var feature = new CardFeatureDefinition
                {
                    faceIndex = separateFace ? f : 0, featureIndex = separateFace ? 0 : f,
                    role = f == 0 || separateFace ? CardFeatureRole.Primary : CardFeatureRole.Generic,
                    cardName = face.name, cardTypes = Types(face.types), supertypes = Supertypes(face.supertypes),
                    subtypes = string.Join(" ", face.subtypes ?? Array.Empty<string>()),
                    manaCost = Cost(face.manaCost), description = Text(face.text),
                    attack = Number(face.power), defence = Number(face.toughness),
                    powerExpression = face.power ?? "0", toughnessExpression = face.toughness ?? "0",
                    loyalty = Number(face.loyalty), battleDefense = Number(face.defense)
                };
                if (!string.IsNullOrEmpty(feature.description))
                    feature.ruleEntries.Add(new CardRuleEntryDefinition { text = feature.description });
                card.features.Add(feature);
            }
            cards.Add(card);
            if (source.ambiguous) ambiguous.Add(source.key);
        }
        if (cards.Count != info.printings) throw new InvalidDataException("印刷数量与资料清单不符。");
        if (ambiguous.Count > 0) warnings.Add($"印刷目录含 {ambiguous.Count} 个歧义印刷键；这些条目不能提交对局。");
        return cards;
    }

    private static string Text(string value) => (value ?? string.Empty).Replace("\\n", "\n");
    private static string Cost(string value) => value == "no cost" ? string.Empty : value ?? string.Empty;
    private static int Number(string value) => int.TryParse(value, out int n) ? n : 0;
    private static CardType Types(string[] values)
    {
        CardType result = 0;
        foreach (string value in values ?? Array.Empty<string>())
            if (Enum.TryParse(value == "Tribal" ? "Kindred" : value, true, out CardType type)) result |= type;
        return result;
    }
    private static CardSupertype Supertypes(string[] values)
    {
        CardSupertype result = 0;
        foreach (string value in values ?? Array.Empty<string>())
            if (Enum.TryParse(value, true, out CardSupertype type)) result |= type;
        return result;
    }
}
#endif
