using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

internal sealed partial class ExpeditionFlow
{
    private ExpeditionPreset rewardPoolCommander;

    public bool OpenRosterTool(int page, ExpeditionRosterTool tool)
    {
        if (Page?.seq != page || Page.layout != "commanders") return false;
        switch (tool)
        {
            case ExpeditionRosterTool.Workshop: Workshop(); break;
            case ExpeditionRosterTool.Records: Records(); break;
            case ExpeditionRosterTool.Codex: Codex(); break;
            default: return false;
        }
        return true;
    }

    public bool OpenRewardPool(int page, string commander)
    {
        if (Page?.seq != page || Page.layout != "commanders") return false;
        var entry = catalog.commanders.FirstOrDefault(p => p.name == commander);
        if (entry == null) return false;
        store.RestoreLegacyRewardDiscovery(progress);
        rewardPoolCommander = entry;
        RewardPool(entry);
        return true;
    }

    public void RefreshCardArchive()
    {
        if (Page?.layout == "codex") Codex();
        else if (Page?.layout == "commanderRewards") RewardPool(rewardPoolCommander);
    }

    private void RewardPool(ExpeditionPreset commander)
    {
        var record = progress.RewardDiscovery(commander.name);
        var seen = new HashSet<string>(record?.seen ?? Enumerable.Empty<string>(), StringComparer.OrdinalIgnoreCase);
        var acquired = new HashSet<string>(record?.acquired ?? Enumerable.Empty<string>(), StringComparer.OrdinalIgnoreCase);
        int seenCount = 0, acquiredCount = 0;
        var rows = (commander.rewards ?? Array.Empty<ExpeditionCard>())
            .GroupBy(card => card.name, StringComparer.OrdinalIgnoreCase)
            .Select(group =>
            {
                var card = group.First();
                string key = CodexKey(card.name);
                bool obtained = acquired.Contains(key);
                bool discovered = obtained || seen.Contains(key);
                if (obtained) acquiredCount++;
                if (discovered) seenCount++;
                return CardRow(card, Control(discovered ? "已发现" : "未发现", Key(card)));
            })
            .OrderBy(row => row.title, StringComparer.CurrentCulture).ToList();
        string summary = $"已发现 {seenCount} / {rows.Count}　·　已获得 {acquiredCount}";
        rows.Add(new RogueRow { title = "返回选将", control = Control("leave", "leave") });
        Show($"{Name(commander.name)} · 奖励牌", summary, rows,
            index => { if (index == rows.Count - 1) Roster(); }, "commanderRewards");
    }

    private static string PresetDescription(ExpeditionPreset entry) =>
        entry.id == "tayam" && GamePreferences.Language == "zh-CN"
            ? "将小型永久物送进坟墓场，再消耗指示物让它们回场。部分组合可以反复启动。"
            : entry.description;

    private static string LocalTraitTitle(ExpeditionTrait effect)
    {
        if (GamePreferences.Language != "zh-CN") return effect.title;
        return effect.id switch
        {
            "zhalfirin_sanctuary" => "赛费尔庇护所",
            "aether_exchange" => "以太兑换器",
            "spectral_expander" => "光谱扩展器",
            "tolarian_archive" => "陶拉里亚档案库",
            "memory_cache" => "记忆缓存",
            "bracket_breaker" => "破格装置",
            "zhalfirin_ward" => "赛费尔护卫",
            "spellwrights_press" => "咒匠印机",
            "fatebender" => "命运调谐器",
            "planebender" => "时空调谐器",
            _ => effect.title
        };
    }

    private static string TraitRules(ExpeditionTrait effect) =>
        GamePreferences.Language == "zh-CN" ? effect?.rulesZh : effect?.rules;

    private void Records()
    {
        store.RestoreLegacyHistoryPaths(progress.history);
        var resumable = progress.otherRuns;
        var rows = resumable.Select(run => new RogueRow
        {
            title = Name(run.commander), detail = "进行中", recordWins = run.wins.ToString(CultureInfo.InvariantCulture),
            recordProgress = RouteProgress(run),
            control = Control("resume", run.id)
        }).ToList();
        rows.AddRange(progress.history.Select(HistoryRow));
        rows.Add(new RogueRow { title = "返回选将", control = Control("leave", "leave") });
        Show("远征记录", $"{progress.history.Count} 场已结束　·　{resumable.Count} 场可继续", rows, index =>
        {
            if (index == rows.Count - 1) { Roster(); return; }
            if (index >= resumable.Count) return;
            progress.active = resumable[index];
            resumable.RemoveAt(index);
            Save();
            Resume();
        }, "records");
    }

    private static RogueRow HistoryRow(string record)
    {
        var parts = record.Split('　', StringSplitOptions.RemoveEmptyEntries);
        var row = new RogueRow
        {
            title = Name(parts.FirstOrDefault()),
            detail = parts.ElementAtOrDefault(1) ?? "已结束",
            control = Control("record", ""), disabled = true
        };
        foreach (string token in parts.Skip(2))
        {
            string value = token.Trim();
            if (DateTime.TryParseExact(value, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out _))
                row.recordDate = value;
            else if (value.EndsWith("胜", StringComparison.Ordinal)
                     && int.TryParse(value.Substring(0, value.Length - 1).Trim(), NumberStyles.None, CultureInfo.InvariantCulture, out int wins))
                row.recordWins = wins.ToString(CultureInfo.InvariantCulture);
            else if (value.StartsWith("第 ", StringComparison.Ordinal) || value.StartsWith("无尽第 ", StringComparison.Ordinal)
                     || value == "尚未进入地点")
                row.recordProgress = LocalizeRecordProgress(value);
        }
        return row;
    }

    private static string HistoryRecord(ExpeditionRun run, string outcome)
    {
        string date = DateTime.Today.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
        return $"{run.commander}　{outcome}　{run.wins} 胜　{date}　{RouteProgress(run)}";
    }

    private static string RouteProgress(ExpeditionRun run)
    {
        int index = run.lastReachedNode - 1;
        if (index < 0 || index >= run.route.Count)
            index = string.IsNullOrEmpty(run.pending) ? run.route.FindLastIndex(n => n.completed) : run.node;
        string round = run.endless > 0 ? $"无尽第 {run.endless} 轮 · " : "";
        if (index < 0) return round + "尚未进入地点";
        var node = run.route[index];
        return $"{round}第 {node.row + 1} 层 · {NodeTitle(node)}";
    }

    private static string LocalizeRecordProgress(string value)
    {
        const string separator = " · ";
        int split = value.LastIndexOf(separator, StringComparison.Ordinal);
        if (split < 0) return value;
        string place = value.Substring(split + separator.Length);
        int guardian = place.IndexOf(" (", StringComparison.Ordinal);
        if (guardian >= 0) place = place.Substring(0, guardian);
        string title = place switch
        {
            "Loot" => "宝箱", "Event" => "事件", "Bazaar" => "集市", "Sanctum" => "圣所",
            _ => Name(place)
        };
        return value.Substring(0, split + separator.Length) + title;
    }

    private void Codex()
    {
        var seen = new HashSet<string>(progress.discovered, StringComparer.OrdinalIgnoreCase);
        var legacyDecks = seen.Where(key => key?.EndsWith(".dck", StringComparison.OrdinalIgnoreCase) == true)
            .Select(key => Path.GetFileNameWithoutExtension(key.Replace('\\', '/')))
            .ToHashSet(StringComparer.OrdinalIgnoreCase);
        var rows = new List<RogueRow>();
        var planes = new Dictionary<string,RogueRow>(StringComparer.OrdinalIgnoreCase);
        foreach (var encounter in catalog.planes)
        {
            string guardKey = "guardian/" + encounter.id;
            string planeKey = "plane/" + encounter.plane;
            // Previous saves recorded the encounter under its guardian name or deck path.
            bool historic = seen.Contains(encounter.name) || legacyDecks.Contains(encounter.id);
            var guard = CardRow(new ExpeditionCard { name = encounter.name }, Control(encounter.rank == 2 ? "首领" : "守卫", guardKey));
            guard.discovered = seen.Contains(guardKey) || historic;
            rows.Add(guard);
            if (!planes.TryGetValue(planeKey, out var plane))
            {
                plane = CardRow(new ExpeditionCard { name = encounter.plane }, Control("时空", planeKey));
                plane.detail = plane.detail?.Replace("{CHAOS}", "混沌");
                planes.Add(planeKey, plane);
                rows.Add(plane);
            }
            plane.discovered |= historic || seen.Contains(planeKey) || seen.Contains(encounter.plane) || seen.Contains(CodexKey(encounter.plane));
        }
        foreach (var trait in catalog.traits.Where(t => t.group == "ChestEffect" && !string.IsNullOrEmpty(t.rules)))
        {
            rows.Add(new RogueRow
            {
                title = LocalTraitTitle(trait), cardName = trait.card, detail = TraitRules(trait),
                traitId = trait.id, discovered = seen.Contains(trait.id) || seen.Contains(trait.key) || seen.Contains(trait.title)
                    || (!string.IsNullOrEmpty(trait.card) && (seen.Contains(trait.card) || seen.Contains(CodexKey(trait.card)))),
                typeLine = "宝箱特质", control = Control("特质", "trait/" + trait.id)
            });
        }
        rows = rows.OrderByDescending(row => row.discovered)
            .ThenBy(row => row.title, StringComparer.CurrentCulture).ToList();
        rows.Add(new RogueRow { title = "返回选将", control = Control("leave", "leave") });
        Show("远征图鉴", "", rows, index => { if (index == rows.Count - 1) Roster(); }, "codex");
    }

    internal static string CodexKey(string name) =>
        Regex.Replace(name.Normalize(NormalizationForm.FormD).ToLowerInvariant().Replace(' ', '_'), @"[^a-z0-9_]", "");
}

