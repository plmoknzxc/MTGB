using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Xml;
using System.Xml.Linq;
using UnityEngine;

[Serializable] internal sealed class ExpeditionCard
{
    public string name, edition, collector, script, rarity;
    public int count, art;
    public bool foil;
}

[Serializable] internal sealed class ExpeditionSection
{
    public string name;
    public List<ExpeditionCard> cards;
}

[Serializable] internal sealed class ExpeditionDeck
{
    public List<ExpeditionSection> sections;

    public List<ExpeditionCard> Cards(string section)
    {
        var existing = sections.Find(x => x.name == section);
        if (existing != null) return existing.cards;
        var cards = new List<ExpeditionCard>();
        sections.Add(new ExpeditionSection { name = section, cards = cards });
        return cards;
    }
}

[Serializable] internal sealed class ExpeditionBattle
{
    public string id, commander, opponent, plane;
    public ExpeditionDeck ownDeck, enemyDeck;
    public ExpeditionCard[] carry;
    public string[] traits, usedTraits;
    public int ownLife, enemyLife, seed, enemyExtraCards;
}

[Serializable] internal sealed class ExpeditionNode
{
    public int row, column, heal, lifeAdjustment, wrathful, cursed, rerolls, paidCardRerolls;
    public string kind, planeId, plane, guardian, eventId;
    public string[] treasure;
    public bool completed, revealed;
}

[Serializable] internal sealed class ExpeditionRun
{
    public string id, commander, preset, status, pending;
    public int node, life, maxLife, gold, wins, losses, removals, rerolls, difficulty, endless, seed;
    public int lastReachedNode, rewardPicks;
    public long elapsedMs;
    public ExpeditionDeck deck;
    public ExpeditionCard[] rewardPool;
    public string[] basicLands;
    public List<ExpeditionNode> route;
    public List<string> traits = new();
    public List<ExpeditionStatistic> traitRanks = new(), traitCharges = new();
    public List<ExpeditionCard> carry = new(), offered = new();
    public List<ExpeditionCard> market = new();
}

[Serializable] internal sealed class ExpeditionStatistic
{
    public string key;
    public int count;
}

[Serializable] internal sealed class ExpeditionRewardDiscovery
{
    public string commander;
    public List<string> seen = new(), acquired = new();

    public bool MarkSeen(IEnumerable<ExpeditionCard> cards)
    {
        var known = new HashSet<string>(seen, StringComparer.OrdinalIgnoreCase);
        int previous = seen.Count;
        foreach (var card in cards)
        {
            string key = ExpeditionFlow.CodexKey(card.name);
            if (known.Add(key)) seen.Add(key);
        }
        return seen.Count != previous;
    }

    public void MarkAcquired(ExpeditionCard card)
    {
        string key = ExpeditionFlow.CodexKey(card.name);
        if (!seen.Contains(key)) seen.Add(key);
        if (!acquired.Contains(key)) acquired.Add(key);
    }
}

[Serializable] internal sealed class ExpeditionProgress
{
    public int version = 2, echoes, sparks, aetherLevel;
    public bool endlessUnlocked;
    public ExpeditionRun active;
    public List<ExpeditionRun> otherRuns = new();
    public List<ExpeditionStatistic> stats = new(), commanderWins = new(), ranks = new(), difficulty = new(), endless = new();
    public List<string> unlocked = new(), history = new(), discovered = new(), equipped = new();
    public List<ExpeditionRewardDiscovery> rewardDiscovery = new();

    public ExpeditionRewardDiscovery RewardDiscovery(string commander, bool create = false)
    {
        var record = rewardDiscovery.FirstOrDefault(x =>
            string.Equals(x.commander, commander, StringComparison.OrdinalIgnoreCase));
        if (record == null && create)
        {
            record = new ExpeditionRewardDiscovery { commander = commander };
            rewardDiscovery.Add(record);
        }
        return record;
    }

    public int Statistic(string key) => stats.FirstOrDefault(x => x.key == key)?.count ?? 0;
    public int Rank(string key) => ranks.FirstOrDefault(x => x.key == key)?.count ?? 0;

    public static void Track(List<ExpeditionStatistic> values, string key, int count, bool maximum = false)
    {
        var item = values.FirstOrDefault(x => x.key == key);
        if (item == null) values.Add(new ExpeditionStatistic { key = key, count = count });
        else item.count = maximum ? Math.Max(item.count, count) : item.count + count;
    }
}

internal sealed class ExpeditionStore : IDisposable
{
    private const string Planebender = "planebender";
    private static readonly string[] LegacyBattleEffectFields =
    {
        "activeWounds", "activeWrathful", "activeCursed",
        "activeWoundEffects", "activeWrathfulEffects", "activeCursedEffects"
    };
    private readonly string path, legacy;
    private FileStream profileLock;
    private bool disposed, restoredLegacyHistory, restoredLegacyRewards;
    public bool LegacyRestartRequired { get; private set; }

    public ExpeditionStore(string folder, string legacyFolder)
    {
        path = Path.Combine(folder, "progress.json");
        legacy = legacyFolder;
    }

    public ExpeditionProgress Load()
    {
        AcquireLock();
        LegacyRestartRequired = false;
        if (File.Exists(path))
        {
            var json = File.ReadAllText(path);
            var progress = JsonUtility.FromJson<ExpeditionProgress>(json);
            if (progress == null || progress.version < 1 || progress.version > 2 || progress.history == null || progress.stats == null)
                throw new InvalidDataException("无法读取此版本的远征存档。");
            progress.rewardDiscovery ??= new List<ExpeditionRewardDiscovery>();
            // JsonUtility writes a default inline object for a null serializable class.
            if (string.IsNullOrEmpty(progress.active?.id)) progress.active = null;
            else ValidateActiveRun(progress.active);
            foreach (var run in progress.otherRuns) ValidateActiveRun(run);
            if (progress.version == 1)
            {
                RepairPreviouslyImportedRuns(progress);
                progress.version = 2;
                Save(progress);
            }
            return progress;
        }
        var imported = ReadLegacy();
        if (imported != null && !LegacyRestartRequired) Save(imported);
        return imported ?? new ExpeditionProgress();
    }

    private static void ValidateActiveRun(ExpeditionRun run)
    {
        if (run == null || string.IsNullOrEmpty(run.id) || run.route == null ||
            run.node < 0 || run.node >= run.route.Count || run.deck?.sections == null)
            throw new InvalidDataException("远征存档缺少有效的路线或牌组。");
    }

    public void Save(ExpeditionProgress value)
    {
        AcquireLock();
        string temporary = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try
        {
            File.WriteAllText(temporary, JsonUtility.ToJson(value));
            if (!File.Exists(path)) File.Move(temporary, path);
            else
            {
                // Windows may briefly deny deletion of the old file after a
                // read. Keep the profile lock and retry only an intact pair.
                for (int retry = 0; ; retry++)
                {
                    try { File.Replace(temporary, path, null); break; }
                    catch (IOException) when (retry < 4 && File.Exists(temporary) && File.Exists(path))
                    {
                        System.Threading.Thread.Sleep(8 << retry);
                    }
                }
            }
        }
        finally
        {
            if (File.Exists(temporary)) File.Delete(temporary);
        }
    }

    private void AcquireLock()
    {
        if (disposed) throw new ObjectDisposedException(nameof(ExpeditionStore));
        if (profileLock != null) return;
        var directory = Path.GetDirectoryName(path);
        Directory.CreateDirectory(directory);
        try
        {
            profileLock = new FileStream(Path.Combine(directory, "session.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None);
        }
        catch (IOException error)
        {
            throw new IOException("此远征档案正在另一个窗口使用，或暂时无法取得写入权限。", error);
        }
    }

    public void Dispose()
    {
        disposed = true;
        profileLock?.Dispose();
        profileLock = null;
    }

    private ExpeditionProgress ReadLegacy()
    {
        if (!Directory.Exists(legacy)) return null;
        var files = Directory.GetFiles(legacy, "*.dat");
        if (files.Length == 0) return null;
        var result = new ExpeditionProgress();
        var active = new List<(long timestamp, ExpeditionRun run)>();
        int recognized = 0, failed = 0;
        foreach (string file in files)
        {
            if (Path.GetFileName(file).StartsWith("LOCKED_", StringComparison.OrdinalIgnoreCase))
            {
                failed++;
                continue;
            }
            try
            {
                var root = ReadXml(file);
                if (Path.GetFileName(file) == "meta_progress.dat")
                {
                    ReadMeta(root, result);
                    recognized++;
                }
                else if (root.Name.LocalName.EndsWith(".RogueRun", StringComparison.Ordinal))
                {
                    var run = ReadRun(root, file);
                    if (run != null) active.Add((SaveTimestamp(file), run));
                    recognized++;
                }
            }
            catch (Exception error) when (IsLegacyReadError(error))
            {
                failed++;
                Debug.LogWarning($"跳过无法读取的旧远征存档 {Path.GetFileName(file)}：{error.Message}");
            }
        }
        LegacyRestartRequired = failed > 0 && active.Count == 0;
        if (recognized == 0 && !LegacyRestartRequired) return null;
        var sorted = active.OrderByDescending(x => x.timestamp).Select(x => x.run).ToList();
        result.active = sorted.FirstOrDefault();
        result.otherRuns.AddRange(sorted.Skip(1));
        return result;
    }

    private static bool IsLegacyReadError(Exception error) => error is IOException or InvalidDataException or XmlException or FormatException or OverflowException;

    private void RepairPreviouslyImportedRuns(ExpeditionProgress progress)
    {
        if (!Directory.Exists(legacy)) return;
        foreach (var run in progress.otherRuns.Prepend(progress.active))
        {
            if (run == null || string.IsNullOrEmpty(run.id) || Path.GetFileName(run.id) != run.id) continue;
            string file = Path.Combine(legacy, run.id + ".dat");
            if (!File.Exists(file)) continue;
            try
            {
                var root = ReadXml(file);
                var original = ReadRun(root, file);
                if (original == null) continue;
                run.basicLands ??= original.basicLands;
                // Timed effects and rerolls are only recovered at the original checkpoint.
                if (run.wins != original.wins || run.losses != original.losses ||
                    run.route.Count != original.route.Count || run.route.Where((node, index) => node.completed != original.route[index].completed).Any())
                    continue;
                var missing = LegacyBattleEffectFields.SelectMany(field => Children(root.Element(field)))
                    .Select(EffectId).ToHashSet(StringComparer.OrdinalIgnoreCase);
                foreach (string id in original.traits.Where(t => missing.Contains(t) && !run.traits.Contains(t)))
                {
                    run.traits.Add(id);
                    if (original.traitRanks.Find(rank => rank.key == id) is { } rank) run.traitRanks.Add(rank);
                    if (original.traitCharges.Find(charge => charge.key == id) is { } charge) run.traitCharges.Add(charge);
                }
                if (run.rerolls == 0) run.rerolls = original.rerolls;
            }
            catch (Exception error) when (IsLegacyReadError(error))
            {
                Debug.LogWarning($"无法补齐旧远征存档 {Path.GetFileName(file)}：{error.Message}");
            }
        }
    }

    private static long SaveTimestamp(string path)
    {
        string name = Path.GetFileNameWithoutExtension(path);
        int separator = name.LastIndexOf('_');
        return separator >= 0 && long.TryParse(name.Substring(separator + 1), out long timestamp)
            ? timestamp : new DateTimeOffset(File.GetLastWriteTimeUtc(path)).ToUnixTimeMilliseconds();
    }

    private static XElement ReadXml(string file)
    {
        using var input = File.OpenRead(file);
        using var gzip = new GZipStream(input, CompressionMode.Decompress);
        using var reader = XmlReader.Create(gzip, new XmlReaderSettings
        {
            DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null, MaxCharactersInDocument = 32_000_000
        });
        return XElement.Load(reader);
    }

    private static void ReadMeta(XElement data, ExpeditionProgress result)
    {
        result.echoes = Number(data, "totalEchoes");
        result.sparks = Number(data, "totalSparks");
        result.aetherLevel = Number(data, "aetherUpgradeLevel");
        result.endlessUnlocked = Flag(data, "endlessModeUnlocked");
        result.unlocked.AddRange(Values(data.Element("notifiedCommanderUnlocks")));
        result.equipped.AddRange(Values(data.Element("activeAetherEffects")));
        ReadStats(data.Element("statValues"), result.stats);
        ReadStats(data.Element("customStatValues"), result.stats);
        ReadStats(data.Element("runsWonPerCommander"), result.commanderWins);
        ReadStats(data.Element("aetherEffectRanks"), result.ranks);
        ReadStats(data.Element("maxDescensionWonPerCommander"), result.difficulty);
        ReadStats(data.Element("maxEndlessCompletedPerCommander"), result.endless);
        foreach (var item in Children(data.Element("runHistory")))
            if (LegacyHistoryKey(item) is { } key)
                result.history.Add(key + LegacyHistoryPath(item));
        var codex = data.Element("codexProgress");
        result.discovered.AddRange(Children(codex).SelectMany(x => x.Descendants())
            .Where(x => !x.HasElements && !string.IsNullOrWhiteSpace(x.Value)
                && x.Name.LocalName != "int" && x.Name.LocalName != "boolean")
            .Select(x => x.Value).Distinct());
        ReadRewardDiscovery(codex, result);
    }

    public void RestoreLegacyRewardDiscovery(ExpeditionProgress progress)
    {
        if (restoredLegacyRewards) return;
        restoredLegacyRewards = true;
        string file = Path.Combine(legacy, "meta_progress.dat");
        if (!File.Exists(file)) return;
        try
        {
            ReadRewardDiscovery(ReadXml(file).Element("codexProgress"), progress);
        }
        catch (Exception error) when (IsLegacyReadError(error))
        {
            Debug.LogWarning($"无法恢复旧远征的奖励牌记录：{error.Message}");
        }
    }

    private static void ReadRewardDiscovery(XElement codex, ExpeditionProgress progress)
    {
        foreach (var entry in Children(codex?.Element("commanderRewardCards")))
        {
            var fields = entry.Elements().ToArray();
            if (fields.Length != 2 || string.IsNullOrWhiteSpace(fields[0].Value)) continue;
            var record = progress.RewardDiscovery(fields[0].Value, create: true);
            var acquired = Values(fields[1].Element("acquired")).Select(ExpeditionFlow.CodexKey);
            record.acquired = record.acquired.Union(acquired, StringComparer.OrdinalIgnoreCase).ToList();
            var seen = Values(fields[1].Element("seen")).Select(ExpeditionFlow.CodexKey);
            record.seen = record.seen.Union(seen, StringComparer.OrdinalIgnoreCase)
                .Union(record.acquired, StringComparer.OrdinalIgnoreCase).ToList();
        }
    }

    public void RestoreLegacyHistoryPaths(List<string> history)
    {
        if (restoredLegacyHistory) return;
        restoredLegacyHistory = true;
        // The initial import retained the date and result, omitting the old path.
        if (!history.Any(record =>
        {
            var parts = record.Split('　');
            return parts.Length == 3 && DateTime.TryParseExact(parts[2], "yyyy-MM-dd",
                CultureInfo.InvariantCulture, DateTimeStyles.None, out _);
        })) return;

        string file = Path.Combine(legacy, "meta_progress.dat");
        if (!File.Exists(file)) return;
        try
        {
            var paths = new Dictionary<string, Queue<string>>(StringComparer.Ordinal);
            foreach (var item in Children(ReadXml(file).Element("runHistory")))
            {
                string path = LegacyHistoryPath(item);
                string key = LegacyHistoryKey(item);
                Add(key, path);
                string previous = LegacyHistoryKey(item, previousFormat: true);
                if (previous != key) Add(previous, path);
            }
            for (int i = 0; i < history.Count; i++)
            {
                var parts = history[i].Split('　', 4);
                if (parts.Length < 3 || !DateTime.TryParseExact(parts[2], "yyyy-MM-dd", CultureInfo.InvariantCulture,
                        DateTimeStyles.None, out _)) continue;
                string key = $"{parts[0]}　{parts[1]}　{parts[2]}";
                if (!paths.TryGetValue(key, out var matches) || matches.Count == 0) continue;
                string route = matches.Dequeue();
                if (parts.Length == 3) history[i] += route;
            }

            void Add(string key, string route)
            {
                if (key == null) return;
                if (!paths.TryGetValue(key, out var queue)) paths[key] = queue = new Queue<string>();
                queue.Enqueue(route);
            }
        }
        catch (Exception error) when (IsLegacyReadError(error))
        {
            Debug.LogWarning($"无法恢复旧远征记录的路线：{error.Message}");
        }
    }

    private static string LegacyHistoryKey(XElement item, bool previousFormat = false)
    {
        string title = Value(item, "commanderName");
        if (string.IsNullOrEmpty(title)) return null;
        string outcome = Value(item, "outcome") switch
        {
            "ABANDONED" => "放弃",
            "WON" => "完成",
            "LOST" => "败北",
            "VICTORY" when !previousFormat => "完成",
            "DEFEAT" when !previousFormat => "败北",
            _ => "旧版远征"
        };
        return $"{title}　{outcome}　{Value(item, "timestamp")}";
    }

    private static string LegacyHistoryPath(XElement item)
    {
        var nodes = Values(item.Element("path")).ToArray();
        if (nodes.Length == 0) return "";
        int endless = Number(item, "endlessLevel");
        string layer = endless > 0 ? $"无尽第 {endless} 轮 · 第 {nodes.Length} 层" : $"第 {nodes.Length} 层";
        return $"　{layer} · {nodes[nodes.Length - 1]}";
    }

    private static ExpeditionRun ReadRun(XElement data, string file)
    {
        var preset = data.Element("selectedRogueDeck");
        var nodes = Children(data.Element("path")?.Element("nodes")).ToArray();
        int index = Number(data, "currentNodeIndex");
        int life = Number(data, "currentLife");
        string state = Value(data, "runState");
        if (life <= 0 || (!string.IsNullOrEmpty(state) && state != "STARTED") ||
            (string.IsNullOrEmpty(state) && index >= nodes.Length - 1 && Flag(nodes.LastOrDefault(), "completed")))
            return null;
        var deck = ReadDeck(data.Element("currentDeck"));
        if (deck == null || deck.Cards("Main").Count == 0 || deck.Cards("Commander").Count == 0 || index < 0 || index >= nodes.Length)
            throw new InvalidDataException("旧远征存档缺少路线或牌组：" + Path.GetFileName(file));
        var run = new ExpeditionRun
        {
            id = Path.GetFileNameWithoutExtension(file),
            commander = Value(preset, "commanderCardName") ?? deck.Cards("Commander")[0].name,
            status = "STARTED", node = index, deck = deck, life = life,
            maxLife = Number(data, "maxLife"), gold = Number(data, "currentGold"),
            wins = Number(data, "matchesWon"), losses = Number(data, "matchesLost"),
            removals = Number(data, "removalCredits"), rerolls = Number(data, "planeRerolls"),
            difficulty = Number(data, "descensionLevel"), endless = Number(data, "endlessLevel"),
            elapsedMs = Long(data.Element("runTimer"), "elapsedMillis"),
            seed = (int)(SaveTimestamp(file) & int.MaxValue),
            route = nodes.Select(ReadNode).ToList(),
            rewardPool = ReadCards(preset?.Element("rewardPool")).Concat(ReadCards(preset?.Element("discardedRewardPool"))).ToArray(),
            basicLands = (ReadDeck(preset?.Element("startDeck")) ?? deck).Cards("Main")
                .Select(card => card.name).Where(ExpeditionFlow.IsBasicLand)
                .Concat(Flag(preset, "includeColorlessBasics") ? new[] { "Wastes" } : Array.Empty<string>()).Distinct().ToArray()
        };
        foreach (string key in new[] { "activeAetherEffects", "activeNPCEffects", "activeEventEffects", "activeChestEffects",
            "activeCustomRunModifications" }.Concat(LegacyBattleEffectFields))
            foreach (var effect in Children(data.Element(key)))
            {
                string id = EffectId(effect);
                if (string.IsNullOrWhiteSpace(id) || run.traits.Contains(id)) continue;
                run.traits.Add(id);
                if (effect.Element("rank") != null) ExpeditionProgress.Track(run.traitRanks, id, Number(effect, "rank"));
                if (effect.Element("charges") != null) ExpeditionProgress.Track(run.traitCharges, id, Number(effect, "charges"));
            }
        run.rerolls = run.traitCharges.Find(x => string.Equals(x.key, Planebender, StringComparison.OrdinalIgnoreCase)) is { } plane
            ? Math.Max(0, plane.count) : run.rerolls;
        foreach (var card in Children(data.Element("carryCards")))
        {
            var name = Value(card, "cardName");
            if (!string.IsNullOrEmpty(name))
                run.carry.Add(new ExpeditionCard { name = name, edition = Value(card, "setCode"), art = Number(card, "artIndex"), count = 1 });
        }
        return run;
    }

    private static ExpeditionNode ReadNode(XElement data)
    {
        string type = data.Name.LocalName.Split('.').Last();
        var plane = data.Element("roguePlanebound");
        return new ExpeditionNode
        {
            row = Number(data, "rowIndex"), column = Number(data, "columnIndex"), completed = Flag(data, "completed"),
            revealed = Flag(data, "revealed"),
            heal = Number(data, "healAmount"), lifeAdjustment = Number(data, "startingLifeModification"),
            wrathful = Number(data, "wrathfulCount"), cursed = Number(data, "cursedCount"),
            kind = type == "NodePlanebound" ? Value(plane, "type") ?? "NORMAL" : type.Substring(Math.Min(4, type.Length)).ToUpperInvariant(),
            plane = Value(plane, "planeName"), guardian = Value(plane, "planeboundName"),
            planeId = Path.GetFileNameWithoutExtension((Value(plane, "deckPath") ?? "").Replace('\\', '/')),
            eventId = Value(data, "event"), treasure = Values(data.Element("chestEffects")).ToArray()
        };
    }

    private static ExpeditionDeck ReadDeck(XElement data)
    {
        if (data == null) return null;
        var deck = new ExpeditionDeck { sections = new List<ExpeditionSection>() };
        foreach (var entry in Children(data.Element("parts")))
        {
            var section = entry.Elements().FirstOrDefault();
            if (section != null) deck.Cards(section.Value).AddRange(ReadCards(section.ElementsAfterSelf().FirstOrDefault()));
        }
        return deck;
    }

    private static IEnumerable<ExpeditionCard> ReadCards(XElement pool)
    {
        foreach (var entry in Children(pool))
        {
            if (entry.Name.LocalName == "string")
            {
                string[] parts = entry.Value.Split('|');
                if (!string.IsNullOrWhiteSpace(parts[0]))
                    yield return new ExpeditionCard { name = parts[0], edition = parts.ElementAtOrDefault(1),
                        art = int.TryParse(parts.ElementAtOrDefault(2), out int art) ? art : 0, count = 1 };
                continue;
            }
            if (entry.Name.LocalName != "card") continue;
            string name = (string)entry.Attribute("c");
            int count = (int?)entry.Attribute("n") ?? 1;
            if (string.IsNullOrWhiteSpace(name) || count < 1) continue;
            yield return new ExpeditionCard
            {
                name = name, edition = (string)entry.Attribute("s"), art = (int?)entry.Attribute("i") ?? 0,
                collector = (string)entry.Attribute("cn"), count = count,
                foil = (string)entry.Attribute("foil") == "1" || (string)entry.Attribute("foil") == "true"
            };
        }
    }

    private static void ReadStats(XElement data, List<ExpeditionStatistic> result)
    {
        foreach (var item in Children(data))
        {
            var key = item.Elements().FirstOrDefault();
            if (key != null && int.TryParse(key.ElementsAfterSelf().FirstOrDefault()?.Value, out int count))
                ExpeditionProgress.Track(result, key.Value, count);
        }
    }

    private static string EffectId(XElement effect) => Value(effect, "id") ?? effect.Value;
    private static IEnumerable<string> Values(XElement data) => Children(data)
        .Select(x => x.HasElements ? x.Elements().First().Value : x.Value).Where(x => !string.IsNullOrWhiteSpace(x));
    private static IEnumerable<XElement> Children(XElement parent) => parent?.Elements() ?? Enumerable.Empty<XElement>();
    private static string Value(XElement parent, string key) => parent?.Element(key)?.Value;
    private static int Number(XElement parent, string key) => int.TryParse(Value(parent, key), out int value) ? value : 0;
    private static long Long(XElement parent, string key) => long.TryParse(Value(parent, key), out long value) ? value : 0;
    private static bool Flag(XElement parent, string key) => bool.TryParse(Value(parent, key), out bool value) && value;
}

