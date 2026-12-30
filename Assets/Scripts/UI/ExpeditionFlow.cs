using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using UnityEngine;

[Serializable] internal sealed class ExpeditionPreset
{
    public string id, name, description, theme, unlock, lands;
    public bool experimental;
    public ExpeditionDeck deck;
    public ExpeditionCard[] rewards;
    public string[] basicLands;
}

[Serializable] internal sealed class ExpeditionEncounter
{
    public string id, name, plane;
    public int rank;
    public ExpeditionDeck deck;
}

[Serializable] internal sealed class ExpeditionTrait
{
    public string key, id, title, card, group, rules, rulesZh;
    public bool battle, singleUse;
    public int level;
    public int[] costs, values;
}

[Serializable] internal sealed class ExpeditionRuleCard
{
    public string name, file;
}

[Serializable] internal sealed class ExpeditionPrintAlias
{
    public string alias, name, edition, collector;
}

[Serializable] internal sealed class ExpeditionCatalog
{
    public ExpeditionPreset[] commanders;
    public ExpeditionEncounter[] planes;
    public ExpeditionTrait[] traits;
    public string[] creatureTypes;
    public ExpeditionRuleCard[] ruleCards;
    public ExpeditionPrintAlias[] aliases;
}

internal enum ExpeditionRosterTool { Workshop, Records, Codex }

internal sealed partial class ExpeditionFlow
{
    private static ExpeditionCatalog sharedCatalog;
    internal static ExpeditionCatalog LoadCatalog(string path)
        => sharedCatalog ??= JsonUtility.FromJson<ExpeditionCatalog>(File.ReadAllText(path));
    private static readonly string[] Basics = { "Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes" };
    internal static bool IsBasicLand(string name) => Array.IndexOf(Basics, name) >= 0;
    private readonly ExpeditionStore store;
    private readonly ExpeditionCatalog catalog;
    private readonly HashSet<string> creatureTypes;
    private ExpeditionProgress progress;
    private readonly Dictionary<string, ExpeditionTrait> traits = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<string, string> scripts = new(StringComparer.OrdinalIgnoreCase);
    private static ILookup<string, CardDefinition> definitions;
    private static int catalogRevision = -1;
    private ExpeditionRun Run => progress.active;
    private ExpeditionPreset preset;
    private readonly Stack<(ExpeditionDeck deck, int removals)> deckEdits = new();
    private readonly Stopwatch visitTimer = Stopwatch.StartNew();
    private int difficulty;
    private bool endless;
    private Action<int> choose;
    private Action<int[]> chooseMany;
    private Action redraw;
    private int sequence;
    public RoguePage Page { get; private set; }
    public ExpeditionBattle Battle { get; private set; }

    public ExpeditionFlow(ExpeditionStore store, string catalogFile)
    {
        this.store = store;
        catalog = LoadCatalog(catalogFile);
        creatureTypes = new HashSet<string>(catalog.creatureTypes ?? Array.Empty<string>(), StringComparer.OrdinalIgnoreCase);
        foreach (var entry in catalog.traits)
        {
            traits.TryAdd(entry.key, entry);
            traits.TryAdd(entry.id, entry);
        }
        foreach (var script in catalog.ruleCards) scripts.TryAdd(script.name, script.file);
        progress = store.Load();
        if (store.LegacyRestartRequired)
            Show("旧远征档案无法继续", "这里没有可续跑的远征。可以选择主将新开一局，旧档原件会保留。",
                new[] { Row("返回"), Row("新开远征") }, index => { if (index == 1) Roster(); }, "expeditionRestart");
        else if (Run == null) Roster();
        else Resume();
    }

    public void Answer(int page, int[] selected, bool reroll)
    {
        if (Page?.seq != page) return;
        if (reroll)
        {
            redraw?.Invoke();
            return;
        }
        if (selected.Length < Page.min || selected.Length > Page.max || selected.Distinct().Count() != selected.Length ||
            selected.Any(i => i < 0 || i >= Page.rows.Length || Page.rows[i].disabled)) return;
        if (chooseMany != null) chooseMany(selected);
        else choose?.Invoke(selected.Length == 0 ? -1 : selected[0]);
    }

    public void Resume()
    {
        Battle = null;
        if (Run == null) { Roster(); return; }
        if (Run.pending == "reward") Reward();
        else if (Run.pending == "market") Market();
        else if (Run.pending == "event") Event();
        else if (Run.pending == "chest") Chest();
        else if (Run.pending == "sanctum") Sanctum();
        else Route();
    }

    [Serializable]
    private sealed class Settlement
    {
        public string id, state;
        public int gold, echoes, life, picks;
        public int[] spent, removed, keep, offers;
    }

    // Local command only. Pass values, never paths, scripts or the profile itself.
    // The same worker selected by the match service must answer before we touch the save.
    private static Settlement RequestSettlement(object input)
    {
        using var worker = new Process { StartInfo = new ProcessStartInfo
        {
            FileName = OnlineMatchService.SaWorkerPath, Arguments = "--expedition-result",
            RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true,
            UseShellExecute = false, CreateNoWindow = true
        }};
        Utf8ProcessIO.Configure(worker.StartInfo);
        var bytes = worker.StartInfo.StandardInputEncoding.GetBytes(Newtonsoft.Json.JsonConvert.SerializeObject(input));
        if (!worker.Start()) throw new IOException("无法启动远征结算程序。");
        try
        {
            var output = worker.StandardOutput.ReadToEndAsync();
            var error = worker.StandardError.ReadToEndAsync();
            using (var stdin = worker.StandardInput.BaseStream)
            {
                if (!stdin.WriteAsync(bytes, 0, bytes.Length).Wait(5000))
                    throw new TimeoutException("提交远征结果超时。");
            }
            if (!worker.WaitForExit(10000)) throw new TimeoutException("远征结算超时。");
            if (worker.ExitCode != 0) throw new InvalidDataException("远征结算失败 " + error.GetAwaiter().GetResult());
            return JsonUtility.FromJson<Settlement>(output.GetAwaiter().GetResult());
        }
        finally
        {
            if (!worker.HasExited) worker.Kill();
        }
    }

    private Settlement Calculate(string id, int winner, int life, string[] survivors, int rerolls,
        bool offersOnly, out List<ExpeditionCard> offers)
    {
        var eligible = winner == 1 ? RewardCandidates() : Array.Empty<ExpeditionCard>();
        var random = Random(5 + rerolls);
        var used = Battle?.usedTraits ?? Array.Empty<string>();
        var result = RequestSettlement(new
        {
            id, winner, life, maxLife = Run.maxLife, node = Run.route[Run.node].kind ?? "",
            traits = Run.traits.Select(key => new
            {
                key = GetTrait(key)?.key ?? key,
                value = AetherValue(key),
                charges = Run.traitCharges.FirstOrDefault(c => c.key == key)?.count,
                used = used.Contains(key)
            }).ToArray(),
            carry = Run.carry.Select(c => c.name).ToArray(), survivors,
            draws = eligible.Select(_ => random.Next()).ToArray(),
            mythic = EquippedValue("tolarian_archive") > 0 ? eligible.Select(IsMythic).ToArray() : new bool[eligible.Length], offersOnly
        });
        static bool Valid(int[] indices, int length) =>
            indices != null && indices.All(i => i >= 0 && i < length) && indices.Distinct().Count() == indices.Length;
        if (result == null || result.id != id || (winner == 1 ? result.state != "reward" :
                result.state != "lost" && result.state != "revived") ||
            !Valid(result.removed, Run.traits.Count) || !Valid(result.spent, Run.traits.Count) ||
            !Valid(result.keep, Run.carry.Count) || !Valid(result.offers, eligible.Length) ||
            result.gold < 0 || result.echoes < 0 ||
            (!offersOnly && result.state != "lost" && (result.life < 1 || result.life > Run.maxLife)) ||
            (winner == 1 && (result.picks < 1 || result.picks > Math.Max(1, result.offers.Length))))
            throw new InvalidDataException("远征结算结果无效，已保留原存档。");
        offers = result.offers.Select(i => eligible[i]).ToList();
        return result;
    }

    public void FinishBattle(string id, int winner, int life, bool aborted, string[] survivors)
    {
        if (Battle == null || Battle.id != id) return;
        if (aborted) { Battle = null; return; }
        var result = Calculate(id, winner, life, survivors, Run.route[Run.node].rerolls, false, out var offers);
        // A failed write leaves the original run available for the same battle ID.
        var original = JsonUtility.ToJson(progress);
        try
        {
            UpdateUnlocks();
            Run.gold = checked(Run.gold + result.gold);
            progress.echoes = checked(progress.echoes + result.echoes);
            Run.carry = result.keep.Select(i => Run.carry[i]).ToList();
            foreach (int i in result.spent) Run.traitCharges.First(c => c.key == Run.traits[i]).count--;
            foreach (int i in result.removed.OrderByDescending(i => i)) Run.traits.RemoveAt(i);
            if (result.state == "reward")
            {
                Run.wins++;
                Run.life = result.life;
                Run.pending = "reward";
                Run.offered = offers;
                Run.rewardPicks = result.picks;
                RecordRewardOffers(offers);
                Save();
            }
            else
            {
                Run.losses++;
                if (result.state == "revived") { Run.life = result.life; Save(); }
                else End("败北");
            }
            Battle = null;
        }
        catch { progress = JsonUtility.FromJson<ExpeditionProgress>(original); throw; }
    }
    private void Show(string title, string body, IEnumerable<RogueRow> rows, Action<int> select,
        string layout = null, int min = 1, RogueMapNode[] map = null, string reroll = null, Action onReroll = null,
        int max = 1, Action<int[]> multiSelect = null)
    {
        Page = new RoguePage
        {
            seq = ++sequence, title = title, body = body, rows = rows.ToArray(), min = min, max = max,
            layout = layout, gold = Run?.gold ?? 0, map = map, reroll = reroll
        };
        choose = select;
        chooseMany = multiSelect;
        redraw = onReroll;
    }

    private void Roster()
    {
        var entries = catalog.commanders.OrderBy(p => !Unlocked(p)).ThenBy(p => p.experimental).ThenBy(p => p.name).ToArray();
        var rows = entries.Select(p =>
        {
            var row = CardRow(new ExpeditionCard { name = p.name });
            row.disabled = !Unlocked(p);
            row.detail = (row.disabled ? UnlockText(p) : PresetDescription(p)) + "\n\n" + row.detail;
            return row;
        });
        Show("指挥官远征", "选择本次远征的指挥官", rows, index =>
        {
            preset = entries[index];
            difficulty = 0;
            endless = false;
            Setup();
        }, "commanders");
    }

    private void Setup()
    {
        int top = progress.difficulty.FirstOrDefault(x => x.key == preset.name)?.count + 1 ?? 0;
        var rows = new List<RogueRow>
        {
            new RogueRow { title = endless ? "开始无尽远征" : "开始远征", cardName = preset.name, detail = preset.theme },
            Row("查看初始牌组"), new RogueRow {
                title = difficulty == 0 ? "基础难度" : $"难度 {difficulty}",
                detail = top == 0 ? "用这位主将通关后解锁难度 1。" : $"点击切换难度，已解锁至难度 {top}。",
                disabled = top == 0
            }
        };
        if (progress.endlessUnlocked) rows.Add(Row(endless ? "模式 · 无尽" : "模式 · 远征"));
        rows.Add(Row("取消"));
        Show(Name(preset.name), PresetDescription(preset), rows, index =>
        {
            switch (index)
            {
                case 0: Start(); break;
                case 1: DeckPage(true); break;
                case 2: difficulty = (difficulty + 1) % (top + 1); Setup(); break;
                case 3 when progress.endlessUnlocked: endless = !endless; Setup(); break;
                default: Roster(); break;
            }
        }, "expeditionSetup");
    }

    private void Start()
    {
        int seed = UnityEngine.Random.Range(1, int.MaxValue);
        var run = new ExpeditionRun
        {
            id = Guid.NewGuid().ToString("N"), preset = preset.id, commander = preset.name, status = "STARTED",
            seed = seed, deck = Copy(preset.deck), life = 20, maxLife = 20, gold = 20, difficulty = difficulty,
            removals = 1, rerolls = 1, endless = endless ? 1 : 0, traits = new List<string>(progress.equipped),
            basicLands = preset.basicLands
        };
        if (progress.equipped.Contains("行军补给")) run.maxLife = run.life += 3;
        if (progress.equipped.Contains("旅行基金")) run.gold += 12;
        if (progress.equipped.Contains("护符工匠")) run.removals += 2;
        run.route = GenerateRoute(seed);
        progress.active = run;
        foreach (string key in Run.traits)
        {
            var effect = GetTrait(key);
            if (effect?.group != "AetherEffect") continue;
            int rank = Math.Max(progress.Rank(key), progress.Rank(effect.id));
            if (rank > 0) ExpeditionProgress.Track(Run.traitRanks, key, rank);
        }
        int lifeBonus = endless ? 0 : EquippedValue("zhalfirin_sanctuary");
        Run.maxLife += lifeBonus;
        Run.life += lifeBonus;
        Run.gold += EquippedValue("aether_exchange");
        Run.rerolls += EquippedValue("planebender");
        foreach (string key in new[] { "spectral_expander", "fatebender" })
        {
            int charges = EquippedValue(key);
            if (charges > 0) ExpeditionProgress.Track(Run.traitCharges, key, charges);
        }
        visitTimer.Restart();
        Save();
        Route();
    }

    private List<ExpeditionNode> GenerateRoute(int seed)
    {
        var random = new System.Random(seed);
        var route = new List<ExpeditionNode>();
        string[][] layers =
        {
            new[] { "NORMAL" }, new[] { "EVENT", "CHEST" }, new[] { "NORMAL", "ELITE", "NORMAL" },
            new[] { "BAZAAR", "SANCTUM" }, new[] { "NORMAL", "ELITE", "NORMAL" },
            new[] { "EVENT", "CHEST" }, new[] { "ELITE", "NORMAL" },
            new[] { "SANCTUM", "BAZAAR" }, new[] { "BOSS" }
        };
        var used = new HashSet<string>();
        for (int row = 0; row < layers.Length; row++)
            for (int column = 0; column < layers[row].Length; column++)
            {
                var node = new ExpeditionNode { row = row, column = column, kind = layers[row][column], revealed = row == 0 };
                if (IsFight(node))
                {
                    var candidate = PickEncounter(node.kind, used, random);
                    SetEncounter(node, candidate);
                    used.Add(candidate.id);
                }
                route.Add(node);
            }
        return route;
    }

    private ExpeditionEncounter PickEncounter(string kind, HashSet<string> used, System.Random random)
    {
        int rank = kind == "BOSS" ? 2 : kind == "ELITE" ? 1 : 0;
        var options = catalog.planes.Where(x => x.rank == rank && !used.Contains(x.id)).ToArray();
        if (options.Length == 0) options = catalog.planes.Where(x => x.rank == rank).ToArray();
        return options[random.Next(options.Length)];
    }

    private static void SetEncounter(ExpeditionNode node, ExpeditionEncounter encounter)
    {
        node.planeId = encounter.id;
        node.guardian = encounter.name;
        node.plane = encounter.plane;
    }

    private void Route()
    {
        var path = Run.route;
        var current = path[Run.node];
        var previous = path.FindLastIndex(n => n.completed && n.row == current.row - 1);
        var reachable = previous < 0
            ? Enumerable.Range(0, path.Count).Where(i => path[i].row == current.row && !path[i].completed).ToArray()
            : Neighbors(previous).Where(i => !path[i].completed).ToArray();
        if (reachable.Length == 0) { End("完成"); Roster(); return; }
        var rows = reachable.Select(i => Row(NodeTitle(path[i]), IsFight(path[i]) ? Name(path[i].guardian) : "")).ToList();
        var action = rows.Count;
        rows.Add(Row("整理牌组"));
        rows.Add(new RogueRow { title = $"重选时空 · {Run.rerolls}", disabled = Run.rerolls == 0 || !reachable.Any(i => IsFight(path[i])) });
        rows.Add(Row("远征状态"));
        rows.Add(Row("放弃本次远征"));
        string status = $"{Name(Run.commander)}　·　生命 {Run.life} / {Run.maxLife}　·　金币 {Run.gold}";
        var map = path.Select((n, i) =>
        {
            int choice = Array.IndexOf(reachable, i);
            bool visible = choice >= 0 || n.completed || n.revealed;
            return new RogueMapNode
            {
                row = n.row, column = n.column, title = visible ? NodeTitle(n) : "未知地点", kind = visible ? n.kind : "hidden",
                planeArt = visible ? n.plane : "", completed = n.completed, available = choice >= 0, choice = choice, neighbors = Neighbors(i),
                guardian = visible && IsFight(n) ? new RogueGuardian
                {
                    title = Name(n.guardian), cardName = n.guardian, detail = CardRow(new ExpeditionCard { name = n.guardian }).detail,
                    life = EnemyLife(n)
                } : null
            };
        }).ToArray();
        Show($"远征路线 · 第 {current.row + 1} 层", status, rows, i =>
        {
            if (i < action) Enter(reachable[i]);
            else if (i == action) { deckEdits.Clear(); DeckPage(false); }
            else if (i == action + 1)
            {
                foreach (int index in reachable.Where(j => IsFight(path[j])))
                    SetEncounter(path[index], PickEncounter(path[index].kind, new HashSet<string>(path.Select(n => n.planeId)), Random(index)));
                Run.rerolls--;
                Save(); Route();
            }
            else if (i == action + 2)
                Notice("远征状态", string.Join("\n", Run.traits.Select(TraitName).Concat(Run.carry.Select(c => Name(c.name)))), Route);
            else
                Show("放弃本次远征？", "本次路线和牌组将结束，跨局成长会保留。", new[]{ Row("继续远征"), Row("放弃远征") },
                    result => { if (result == 1) { End("放弃"); Roster(); } else Route(); }, "abandon");
        }, "route", map: map);
    }

    private int[] Neighbors(int index)
    {
        var path = Run.route;
        var node = path[index];
        var current = path.Where(x => x.row == node.row).OrderBy(x => x.column).ToArray();
        var next = Enumerable.Range(0, path.Count).Where(i => path[i].row == node.row + 1).OrderBy(i => path[i].column).ToArray();
        if (current.Length == 1 || next.Length <= 1) return next;
        int column = Array.IndexOf(current, node);
        if (column == 0) return next.Take(next.Length > current.Length ? 2 : 1).ToArray();
        if (column == current.Length - 1) return next.Skip(next.Length - (next.Length > current.Length ? 2 : 1)).ToArray();
        if (current.Length == next.Length) return new[] { next[column] };
        int shift = Math.Max(0, (current.Length - next.Length + 1) / 2);
        bool differentParity = (current.Length & 1) != (next.Length & 1);
        var reachable = next.Where((_, i) => i + shift == column || (differentParity && i + shift == column + 1)).ToArray();
        return reachable.Length > 0 ? reachable : new[] { next[Math.Min(next.Length - 1, Math.Max(0, column - shift))] };
    }

    private void Enter(int index)
    {
        Run.node = index;
        var node = Run.route[index];
        node.revealed = true;
        if (IsFight(node))
        {
            var encounter = catalog.planes.FirstOrDefault(x => x.id == node.planeId)
                ?? catalog.planes.FirstOrDefault(x => x.name == node.guardian && x.plane == node.plane);
            if (encounter == null) throw new InvalidDataException("找不到旧路线的时空守卫牌组：" + node.guardian);
            var effects = BattleTraits(node).ToArray();
            var opening = new ExpeditionBattle
            {
                id = Guid.NewGuid().ToString("N"), commander = Name(Run.commander), opponent = Name(node.guardian),
                plane = Run.traits.Any(t => t == "custom:void" || GetTrait(t)?.key == "VOID") ? null : node.plane, ownDeck = Run.deck, enemyDeck = encounter.deck, ownLife = Run.life,
                enemyLife = EnemyLife(node), seed = Random(index).Next(1, int.MaxValue),
                carry = Run.carry.Select(c => new ExpeditionCard { name = c.name, edition = c.edition, art = c.art, collector = c.collector,
                    count = c.count, script = scripts.TryGetValue(c.name, out var script) ? script : null }).ToArray(),
                traits = effects.Select(effect => effect.file).Distinct().ToArray(),
                usedTraits = effects.Where(effect => effect.used != null).Select(effect => effect.used).Distinct().ToArray(),
                enemyExtraCards = effects.Any(effect => effect.id == "cursed_insight") ? 1 : 0
            };
            Discover("guardian/" + encounter.id);
            if (!string.IsNullOrEmpty(opening.plane)) Discover("plane/" + opening.plane);
            Run.lastReachedNode = index + 1;
            Save();
            Battle = opening;
            return;
        }
        Run.lastReachedNode = index + 1;
        Run.pending = node.kind switch
        {
            "BAZAAR" => "market", "CHEST" => "chest", "SANCTUM" => "sanctum", _ => "event"
        };
        if (Run.pending == "market" && Run.market.Count == 0) Run.market = Offers(13, 9);
        Save();
        Resume();
    }

    private void Advance()
    {
        UpdateUnlocks();
        var node = Run.route[Run.node];
        node.completed = true;
        Run.pending = null;
        Run.offered.Clear();
        Run.market.Clear();
        var next = Neighbors(Run.node);
        if (next.Length == 0)
        {
            if (Run.endless <= 0) { End("完成"); Roster(); return; }
            ExpeditionProgress.Track(progress.endless, Run.commander, Run.endless, true);
            progress.sparks++;
            Run.endless++;
            Run.route = GenerateRoute(Random(101 + Run.endless).Next(1, int.MaxValue));
            Run.node = 0;
            Run.lastReachedNode = 0;
        }
        else Run.node = next[0];
        Save();
        Route();
    }

    private void Reward()
    {
        if (RecordRewardOffers(Run.offered)) Save();
        var rows = Run.offered.Select(card => CardRow(card, Control("reward", Key(card)))).ToArray();
        var node = Run.route[Run.node];
        // Saves made before native settlement did not record the pick limit.
        int picks = Run.rewardPicks > 0 ? Math.Min(Math.Max(1, rows.Length), Run.rewardPicks)
            : Math.Min(Math.Max(1, rows.Length), 1 + EquippedValue("memory_cache"));
        Show("远征奖励", $"最多选择 {picks} 张牌加入主牌组", rows, null, "cardRewards", 0,
            reroll: rows.Length > 0 ? CardRerollLabel(node) : null,
            onReroll: () =>
            {
                if (rows.Length == 0 || CardRerollLabel(node) == null) return;
                var next = Calculate(Run.id, 1, Run.life, null, node.rerolls + 1, true, out var offers);
                if (!PayCardReroll(node)) return;
                node.rerolls++;
                Run.offered = offers;
                Run.rewardPicks = next.picks;
                RecordRewardOffers(offers);
                Save(); Reward();
            }, max: picks, multiSelect: picksSelected =>
            {
                foreach (int i in picksSelected) AcquireReward(Run.offered[i]);
                Advance();
            });
    }

    private void Market()
    {
        const int price = 12;
        if (RecordRewardOffers(Run.market)) Save();
        var node = Run.route[Run.node];
        var rows = Run.market.Select(card => CardRow(card, Control("offer", Key(card), cost: price), Run.gold < price)).ToArray();
        Show("集市", $"金币 {Run.gold}", rows, index =>
        {
            if (index < 0) { Advance(); return; }
            AcquireReward(Run.market[index]); Run.market.RemoveAt(index); Run.gold -= price;
            Save(); Market();
        }, "market", min: 0, reroll: CardRerollLabel(node), onReroll: () =>
        {
            if (!PayCardReroll(node)) return;
            Run.market = Offers(13 + ++node.rerolls, 9);
            Save(); Market();
        });
    }

    private string CardRerollLabel(ExpeditionNode node)
    {
        if (Charges("spectral_expander") is { count: > 0 } charge) return $"免费刷新 · {charge.count}";
        int cost = 2 + 2 * node.paidCardRerolls;
        return Run.gold >= cost ? $"刷新 · {cost} 金币" : null;
    }

    private bool PayCardReroll(ExpeditionNode node)
    {
        if (Charges("spectral_expander") is { count: > 0 } charge) { charge.count--; return true; }
        int cost = 2 + 2 * node.paidCardRerolls;
        if (Run.gold < cost) return false;
        Run.gold -= cost;
        node.paidCardRerolls++;
        return true;
    }

    private void Event()
    {
        var node = Run.route[Run.node];
        int option = Random(19 + node.rerolls).Next(3);
        string title = string.IsNullOrWhiteSpace(node.eventId) ? "远征事件" : Name(node.eventId);
        string[] bodies = { "路边的商队愿意分享物资。", "一处避风地可以稍作休整。", "旅人留下了修整牌组的工具。" };
        string[] actions = { "领取 14 金币", "恢复 5 点生命", "获得 2 点移除点数" };
        Show(title, bodies[option], new[] { Row(actions[option]), Row("继续前进") }, i =>
        {
            if (i == 0)
            {
                if (option == 0) Run.gold += 14;
                if (option == 1) Heal(5);
                if (option == 2) Run.removals += 2;
            }
            Advance();
        }, reroll: FateButton(), onReroll: () => RerollFate(node, Event));
    }

    private void Chest()
    {
        var node = Run.route[Run.node];
        var rewards = node.treasure?.Where(x => !string.IsNullOrWhiteSpace(x)).ToArray() ?? Array.Empty<string>();
        if (rewards.Length == 0 || node.rerolls > 0)
        {
            var random = Random(23 + node.rerolls);
            rewards = catalog.traits.Where(t => t.group == "ChestEffect" && t.battle && !Run.traits.Contains(t.id))
                .OrderBy(_ => random.Next()).Take(2).Select(t => t.id).ToArray();
        }
        var rows = rewards.Length > 0 ? rewards.Select(t => {
            var trait = GetTrait(t);
            return new RogueRow { title = TraitName(t), detail = TraitRules(trait), traitId = trait?.id };
        }).ToArray()
            : new[] { Row("钱袋", "获得 24 金币。"), Row("行军补给", "生命上限增加 2 并恢复 5 点生命。") };
        Show("宝箱", "选择一项战利品", rows, i =>
        {
            if (i >= 0)
            {
                if (rewards.Length > 0)
                {
                    string reward = rewards[i];
                    var effect = GetTrait(reward);
                    if (effect != null && effect.key.StartsWith("CARD_CACHE", StringComparison.Ordinal))
                    {
                        Run.pending = "reward";
                        Run.offered = Offers(27, 3);
                        Save(); Reward();
                        return;
                    }
                    switch (effect?.key)
                    {
                        case "POTION_OF_VITALITY": Run.maxLife += 10; break;
                        case "POTION_OF_MERCY": Heal(Run.maxLife); break;
                        case "TREASURE": Run.gold += 10; progress.echoes += 10; break;
                        default: if (!Run.traits.Contains(reward)) Run.traits.Add(reward); break;
                    }
                    Discover(GetTrait(reward)?.id ?? reward);
                }
                else if (i == 0) Run.gold += 24;
                else { Run.maxLife += 2; Heal(5); }
            }
            Advance();
        }, "chest", 0, reroll: FateButton(), onReroll: () => RerollFate(node, Chest));
    }

    private string FateButton() => Charges("fatebender") is { count: > 0 } charge ? $"重选 · {charge.count}" : null;

    private void RerollFate(ExpeditionNode node, Action show)
    {
        if (Charges("fatebender") is not { count: > 0 } charge) return;
        charge.count--;
        node.rerolls++;
        Save();
        show();
    }

    private void Sanctum()
    {
        int heal = Run.route[Run.node].heal;
        if (heal < 1) heal = 8;
        Show("圣所", "你可以休整，或请守护者整理补给。", new[] { Row($"恢复 {heal} 点生命"), Row("获得 2 点移除点数") }, i =>
        {
            if (i == 0) Heal(heal); else Run.removals += 2;
            Advance();
        });
    }

    private void DeckPage(bool starting)
    {
        var deck = starting ? preset.deck : Run.deck;
        var cards = deck.Cards("Main");
        int total = cards.Sum(c => c.count);
        var rows = cards.Select((card, i) => CardRow(card,
            Control("main", Key(card), card.count, cost: Basics.Contains(card.name) ? 0 : 1),
            !starting && (total <= 1 || (!Basics.Contains(card.name) && Run.removals == 0)))).ToList();
        if (!starting)
        {
            rows.AddRange(LandOptions(deck, Run.preset).Select(c => CardRow(c, Control("land", Key(c), cards.Where(x => x.name == c.name).Sum(x => x.count)))));
            var undoRow = Row("撤销调整"); undoRow.control = Control("undo", "undo"); undoRow.disabled = deckEdits.Count == 0;
            rows.Add(undoRow);
        }
        var leave = Row(starting ? "返回" : "返回路线"); leave.control = Control("leave", "leave"); rows.Add(leave);
        Show(starting ? "初始牌组" : "整理牌组", starting ? $"{total} 张主牌" : $"{total} 张主牌　·　移除点数 {Run.removals}", rows, index =>
        {
            var control = rows[index].control;
            if (control.kind == "leave") { if (starting) Setup(); else Route(); return; }
            if (starting) return;
            if (control.kind == "undo")
            {
                (Run.deck, Run.removals) = deckEdits.Pop();
            }
            else
            {
                deckEdits.Push((Copy(deck), Run.removals));
                if (control.kind == "main")
                {
                    if (!Basics.Contains(cards[index].name)) Run.removals--;
                    if (--cards[index].count == 0) cards.RemoveAt(index);
                }
                else AddToDeck(LandOptions(deck, Run.preset).First(c => Key(c) == control.key));
            }
            Save(); DeckPage(false);
        }, starting ? "startingDeck" : "deckEdit");
    }

    private IEnumerable<ExpeditionCard> LandOptions(ExpeditionDeck deck, string id)
    {
        var starter = catalog.commanders.FirstOrDefault(x => x.id == id || x.name == Run.commander);
        var lands = starter?.basicLands ?? Run.basicLands;
        if (lands == null || lands.Length == 0)
        {
            var identities = deck.Cards("Commander").Select(card => CardSearchMetadata.Get(Definition(card.name))).ToArray();
            if (identities.Length > 0 && identities.All(card => card != null))
            {
                int mask = identities.Aggregate(0, (colors, card) => colors | card.identity);
                lands = Basics.Take(5).Where((_, i) => (mask & (1 << i)) != 0).ToArray();
                if (lands.Length == 0) lands = new[] { "Wastes" };
            }
            else lands = deck.Cards("Main").Select(card => card.name).Where(IsBasicLand).Distinct().ToArray();
        }
        if (lands.Length > 0) Run.basicLands = lands;
        return lands.Select(name => new ExpeditionCard { name = name, edition = starter?.lands, count = 1 });
    }

    private void Workshop()
    {
        var devices = new[]
        {
            new ExpeditionTrait { id = "行军补给", title = "行军补给", costs = new[] { 3 } },
            new ExpeditionTrait { id = "旅行基金", title = "旅行基金", costs = new[] { 3 } },
            new ExpeditionTrait { id = "护符工匠", title = "护符工匠", costs = new[] { 3 } }
        }.Concat(catalog.traits.Where(effect => effect.group == "AetherEffect" && effect.costs?.Length > 0)).ToArray();
        var rows = new List<RogueRow>();
        var actions = new List<Action>();
        void Add(RogueRow row, Action action) { rows.Add(row); actions.Add(action); }
        foreach (var device in devices)
        {
            int rank = Math.Max(progress.Rank(device.id), progress.Rank(device.key));
            var equippedKey = progress.equipped.Find(t => t == device.id || (device.key != null && t == device.key));
            bool equipped = equippedKey != null;
            string detail = DeviceDescription(device.id);
            int cost = rank < device.costs.Length ? device.costs[rank] : -1;
            var control = Control("device", device.id, rank, cost);
            control.limit = device.costs.Length;
            control.active = equipped;
            control.actionLabel = detail == null ? "原有等级" : progress.aetherLevel < device.level ? $"需要工坊等级 {device.level}" : null;
            Add(new RogueRow { title = TraitName(device.id), detail = detail ?? "原有等级已保留，可卸下或退回投入的回响。", control = control,
                disabled = detail == null || cost < 0 || progress.echoes < cost || progress.aetherLevel < device.level }, () =>
            {
                progress.echoes -= cost;
                var ranked = progress.ranks.Find(t => t.key == device.id || (device.key != null && t.key == device.key));
                if (ranked == null) ExpeditionProgress.Track(progress.ranks, device.id, rank + 1);
                else ranked.count = rank + 1;
                if (!equipped) progress.equipped.Add(device.id);
                Save(); Workshop();
            });
            Add(new RogueRow { title = equipped ? "卸下" : "装备", disabled = !equipped && (rank <= 0 || detail == null),
                control = Control("equip", device.id) }, () =>
            {
                if (equipped) progress.equipped.Remove(equippedKey);
                else progress.equipped.Add(device.id);
                Save(); Workshop();
            });
        }
        int levelCost = progress.aetherLevel + 1;
        Add(new RogueRow { title = "扩建工坊", detail = $"当前等级 {progress.aetherLevel}　·　消耗 {levelCost} 火花",
            disabled = progress.sparks < levelCost || progress.aetherLevel >= devices.Max(d => d.level), control = Control("expand", "expand") }, () =>
        {
            progress.sparks -= levelCost; progress.aetherLevel++; Save(); Workshop();
        });
        Add(new RogueRow { title = "重置装置", disabled = !devices.Any(d => progress.Rank(d.id) > 0 || progress.Rank(d.key) > 0),
            control = Control("reset", "reset") }, () =>
        {
            Show("重置以太装置？", "退回装置升级消耗的回响，并卸下所有装置。", new[] { Row("返回工坊"), Row("退回回响") }, i =>
            {
                if (i == 1)
                {
                    foreach (var device in devices)
                    {
                        progress.echoes += device.costs.Take(Math.Max(progress.Rank(device.id), progress.Rank(device.key))).Sum();
                        progress.ranks.RemoveAll(x => x.key == device.id || x.key == device.key);
                        progress.equipped.RemoveAll(x => x == device.id || x == device.key);
                    }
                    Save();
                }
                Workshop();
            }, "abandon");
        });
        Add(new RogueRow { title = "返回选将", control = Control("leave", "leave") }, Roster);
        Show("以太工坊", $"回响 {progress.echoes}　·　火花 {progress.sparks}", rows, i => actions[i](), "workshop");
    }

    private static string DeviceDescription(string id) => id switch
    {
        "行军补给" => "开始远征时生命上限增加 3。",
        "旅行基金" => "开始远征时获得 12 金币。",
        "护符工匠" => "开始远征时获得 2 点移除点数。",
        "zhalfirin_sanctuary" => "普通远征开始时，按等级增加生命上限和生命。",
        "aether_exchange" => "远征开始时获得额外金币。",
        "restoration_chamber" => "每场战斗胜利后按等级恢复生命。",
        "continuum_engine" => "每次远征可在败北后复活一次。",
        "planebender" => "增加重选时空次数。",
        "spectral_expander" => "获得免费刷新奖励及集市的次数。",
        "fatebender" => "获得重选事件或宝箱的次数。",
        "memory_cache" => "标准战斗奖励多展示一张牌，可额外选牌。",
        "tolarian_archive" => "奖励与集市展示额外的秘稀牌。",
        "zhalfirin_ward" => "战斗中保护随行的伙伴和道具。",
        "spellwrights_press" => "战斗中保护施放的卷轴免遭反击。",
        _ => null
    };

    private ExpeditionCard[] RewardCandidates()
    {
        var pool = Run.rewardPool;
        if (pool == null || pool.Length == 0)
            pool = catalog.commanders.FirstOrDefault(x => x.id == Run.preset || x.name == Run.commander)?.rewards;
        if (pool == null || pool.Length == 0) return Array.Empty<ExpeditionCard>();
        var registered = new HashSet<string>(Run.deck.sections.SelectMany(section => section.cards).Select(c => c.name),
            StringComparer.OrdinalIgnoreCase);
        return pool.Where(card => !registered.Contains(card.name)).GroupBy(c => c.name, StringComparer.OrdinalIgnoreCase)
            .Select(x => x.First()).ToArray();
    }

    private static bool IsMythic(ExpeditionCard card) => string.Equals(card.rarity ??
        CardSearchMetadata.Get(Definition(card.name))?.rarity, "mythic", StringComparison.OrdinalIgnoreCase);

    private List<ExpeditionCard> Offers(int salt, int size)
    {
        var random = Random(salt);
        var available = RewardCandidates().OrderBy(_ => random.Next()).ToArray();
        var outCards = available.Take(size).ToList();
        int bonus = EquippedValue("tolarian_archive");
        if (bonus > 0)
            outCards.AddRange(available.Skip(size).Where(IsMythic).Take(bonus));
        RecordRewardOffers(outCards);
        return outCards;
    }

    private bool RecordRewardOffers(List<ExpeditionCard> cards) => cards.Count > 0 &&
        progress.RewardDiscovery(Run.commander, create: true).MarkSeen(cards);

    private void AcquireReward(ExpeditionCard card)
    {
        AddToDeck(card);
        Run.removals++;
        progress.RewardDiscovery(Run.commander, create: true).MarkAcquired(card);
    }

    private void AddToDeck(ExpeditionCard card)
    {
        var cards = Run.deck.Cards("Main");
        var entry = cards.Find(c => Key(c) == Key(card));
        if (entry == null)
            cards.Add(new ExpeditionCard { name = card.name, edition = card.edition, collector = card.collector, art = card.art, foil = card.foil, count = 1 });
        else entry.count++;
        Discover("card/" + card.name);
        UpdateUnlocks();
    }

    private void UpdateUnlocks()
    {
        var deck = Run.deck.Cards("Main");
        var types = deck.Select(c => (card: Definition(c.name), c.count)).Where(x => x.card != null).ToArray();
        void Track(string key, int value) => ExpeditionProgress.Track(progress.stats, key, value, true);
        Track("MaxLife", Run.maxLife);
        const CardType permanent = CardType.Creature | CardType.Artifact | CardType.Enchantment | CardType.Land | CardType.Planeswalker | CardType.Battle;
        Track("NonbasicLands", types.Where(x => x.card.HasType(CardType.Land) && !x.card.HasSupertype(CardSupertype.Basic)).Sum(x => x.count));
        Track("LegendaryPermanents", types.Where(x => x.card.HasSupertype(CardSupertype.Legendary) && x.card.HasType(permanent)).Sum(x => x.count));
        Track("MaxArtifacts", types.Where(x => x.card.HasType(CardType.Artifact)).Sum(x => x.count));
        Track("MaxSharedCreatureType", types.Where(x => x.card.HasType(CardType.Creature))
            .SelectMany(x => (x.card.subtypes ?? "").Replace("Time Lord", "Time_Lord")
                .Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries)
                .Select(t => t.Replace("Time_Lord", "Time Lord")).Where(creatureTypes.Contains)
                .Distinct(StringComparer.OrdinalIgnoreCase).Select(t => (type: t, x.count)))
            .GroupBy(x => x.type, StringComparer.OrdinalIgnoreCase).Select(g => g.Sum(x => x.count)).DefaultIfEmpty().Max());
        foreach (var entry in catalog.commanders.Where(Unlocked))
            if (!progress.unlocked.Contains(entry.name)) progress.unlocked.Add(entry.name);
    }

    private ExpeditionTrait GetTrait(string key) => traits.TryGetValue(key, out var effect) ? effect : null;
    private string TraitName(string key)
    {
        var effect = GetTrait(key);
        return effect == null ? Name(key) : LocalTraitTitle(effect);
    }
    private int AetherValue(string key)
    {
        var values = GetTrait(key)?.values;
        int rank = TraitRank(key);
        return values?.Length > 0 && rank > 0 ? values[Math.Min(rank, values.Length) - 1] : 0;
    }

    private int EquippedValue(string id) => Run.traits.FirstOrDefault(t => GetTrait(t)?.id == id) is { } key
        ? AetherValue(key) : 0;
    private ExpeditionStatistic Charges(string id) => Run.traitCharges.FirstOrDefault(c =>
        c.key == id || GetTrait(c.key)?.id == id);

    private int TraitRank(string key) => Run.traitRanks.FirstOrDefault(x => x.key == key)?.count
        ?? Math.Max(progress.Rank(key), progress.Rank(GetTrait(key)?.id ?? key));

    private IEnumerable<(string id, string file, string used)> BattleTraits(ExpeditionNode node)
    {
        var random = Random(59);
        var groups = new[] { (key: "WrathfulEffect", count: node.wrathful), (key: "CursedEffect", count: node.cursed) };
        var selected = Run.traits.Select(key => (effect: GetTrait(key), rank: TraitRank(key), active: key)).ToList();
        foreach (var group in groups.Where(g => g.count > 0))
            selected.AddRange(catalog.traits.Where(t => t.group == group.key).OrderBy(_ => random.Next()).Take(group.count)
                .Select(t => (t, 0, (string)null)));
        foreach (var trait in selected.Where(t => t.effect?.battle == true).GroupBy(t => t.effect.id).Select(t => t.First()))
        {
            string name = trait.effect.card;
            if (string.IsNullOrEmpty(name)) continue;
            string ranked = name + " " + Math.Max(1, trait.rank);
            if (scripts.ContainsKey(ranked)) name = ranked;
            if (scripts.TryGetValue(name, out var filename))
                yield return (trait.effect.id, filename,
                    trait.effect.singleUse && trait.effect.id != "continuum_engine" ? trait.active : null);
        }
    }

    private void Heal(int n) => Run.life = Math.Min(Run.maxLife, Run.life + n);
    private void Discover(string name) { if (!progress.discovered.Contains(name)) progress.discovered.Add(name); }

    private void End(string outcome)
    {
        if (outcome == "完成")
        {
            progress.sparks++;
            progress.endlessUnlocked = true;
            ExpeditionProgress.Track(progress.commanderWins, Run.commander, 1);
            ExpeditionProgress.Track(progress.difficulty, Run.commander, Run.difficulty, true);
            UpdateUnlocks();
        }
        progress.history.Insert(0, HistoryRecord(Run, outcome));
        progress.active = null;
        Save();
    }

    private bool Unlocked(ExpeditionPreset entry)
    {
        if (progress.unlocked.Contains(entry.name) || string.IsNullOrEmpty(entry.unlock)) return true;
        var tokens = entry.unlock.Split('$');
        if (tokens.Length != 2 || !int.TryParse(tokens[1].Trim(), out int requirement)) return false;
        string key = tokens[0];
        int value = key == "RunsWon" ? progress.commanderWins.Sum(x => x.count)
            : key == "MaxLife" ? Math.Max(progress.Statistic(key), Run?.maxLife ?? 0) : progress.Statistic(key);
        return value >= requirement;
    }

    private static string UnlockText(ExpeditionPreset p) => p.unlock.Split('$')[0] switch
    {
        "RunsWon" => "完成一次远征。", "NonbasicLands" => "收集 15 张非基本地。",
        "MaxSharedCreatureType" => "收集 10 张同类别的生物牌。", "LegendaryPermanents" => "收集 15 张传奇永久物。",
        "MaxArtifacts" => "收集 10 张神器。", "MaxLife" => "生命上限达到 50。", _ => p.unlock
    };

    private void Notice(string title, string body, Action close)
        => Show(title, string.IsNullOrWhiteSpace(body) ? "暂无记录。" : body, Array.Empty<RogueRow>(), _ => close(), min: 0);

    internal static CardDefinition Definition(string name, string edition = null, int art = 0, string collector = null)
    {
        if (string.IsNullOrEmpty(name) || CardDatabaseRepository.LoadedCatalog is not { } cards) return null;
        int revision = CardDatabaseRepository.CatalogRevision;
        if (definitions == null || catalogRevision != revision)
        {
            definitions = cards.Where(card => card != null && !string.IsNullOrEmpty(card.cardName))
                .ToLookup(card => card.cardName, StringComparer.OrdinalIgnoreCase);
            catalogRevision = revision;
        }
        var matches = definitions[name];
        if (!matches.Any() && sharedCatalog?.aliases is { } aliases)
        {
            var prints = aliases.Where(p => string.Equals(p.alias, name, StringComparison.OrdinalIgnoreCase) &&
                (string.IsNullOrEmpty(edition) || p.edition == edition));
            var print = string.IsNullOrEmpty(collector)
                ? prints.Skip(Math.Max(0, art - 1)).FirstOrDefault() ?? prints.FirstOrDefault()
                : prints.FirstOrDefault(p => p.collector == collector);
            if (print != null)
                return definitions[print.name].FirstOrDefault(c => c.PrintingKey == print.edition + "/" + print.collector);
        }
        if (!string.IsNullOrEmpty(edition))
        {
            var exact = !string.IsNullOrEmpty(collector)
                ? matches.FirstOrDefault(card => card.PrintingKey == edition + "/" + collector)
                : null;
            return exact ?? matches.FirstOrDefault(card => card.printingSet == edition && (art <= 0 || card.printingArtIndex == art))
                ?? matches.FirstOrDefault();
        }
        return matches.FirstOrDefault();
    }

    private RogueRow CardRow(ExpeditionCard card, RogueManagementControl control = null, bool disabled = false)
    {
        var definition = Definition(card.name, card.edition, card.art, card.collector);
        return new RogueRow
        {
            title = Name(card.name), cardName = card.name, detail = GamePreferences.CardRules(definition), disabled = disabled,
            typeLine = GamePreferences.CardType(definition), manaCost = definition?.manaCost, control = control
        };
    }

    private int EnemyLife(ExpeditionNode n)
        => Math.Max(1, (n.kind == "BOSS" ? 30 : 5 * Run.route.Where(x => x.row <= n.row && IsFight(x)).Select(x => x.row).Distinct().Count() +
            (n.kind == "ELITE" ? 5 : 0)) + n.lifeAdjustment + Run.difficulty + Math.Max(0, Run.endless - 1) * 2);
    private static string NodeTitle(ExpeditionNode n) => n.kind switch
    {
        "NORMAL" => Name(n.plane), "ELITE" => "精英 · " + Name(n.plane), "BOSS" => "首领 · " + Name(n.plane),
        "CHEST" => "宝箱", "EVENT" => "事件", "BAZAAR" => "集市", "SANCTUM" => "圣所", _ => "事件"
    };
    private static bool IsFight(ExpeditionNode n) => n.kind is "NORMAL" or "ELITE" or "BOSS";
    private static string Name(string name) => GamePreferences.CardFaceName(name) ?? name ?? "";
    private static string Key(ExpeditionCard card) => $"{card.name}|{card.edition}|{card.art}|{card.collector}|{card.foil}";
    private static RogueRow Row(string title, string detail = "") => new() { title = title, detail = detail };
    private static RogueManagementControl Control(string kind, string key, int count = 0, int cost = 0)
        => new() { kind = kind, key = key, count = count, cost = cost };
    private static ExpeditionDeck Copy(ExpeditionDeck deck) => JsonUtility.FromJson<ExpeditionDeck>(JsonUtility.ToJson(deck));
    private System.Random Random(int salt) => new(unchecked(Run.seed * 31 + Run.node * 977 + salt));
    private void Save()
    {
        if (Run != null) Run.elapsedMs += visitTimer.ElapsedMilliseconds;
        visitTimer.Restart();
        store.Save(progress);
    }
}

