#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using UnityEngine;

// Replays native descriptions at the display boundary; no game-rule result claim.
public static class BattleTextLocalizationValidation
{
    [Serializable] sealed class Fixture { public string runtimeHash; public Sample[] samples; }
    [Serializable] sealed class Sample { public string name, inputPath, inputSha256; public DuelStackItem item; }
    const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;

    public static string RunCurrentLocale()
    {
        if (!Application.isPlaying || !GamePreferences.Ready) throw new InvalidOperationException("Ready locale in Play Mode required");
        var fixture = JsonUtility.FromJson<Fixture>(File.ReadAllText("Tools/Validation/Fixtures/BattleTextLocalization1016.json"));
        var go = new GameObject("BattleTextLocalizationValidation");
        var ui = go.AddComponent<BattlefieldController>();
        ui.enabled = false;
        var catalog = (Dictionary<string, CardDefinition>)typeof(BattlefieldController).GetField("catalog", Private).GetValue(ui);
        foreach (var card in CardDatabaseRepository.LoadAll())
            if (!card.printingAmbiguous) catalog.TryAdd(card.PrintingKey, card);
        var ability = typeof(BattlefieldController).GetMethod("AbilityEffectText", Private);
        var printed = typeof(BattlefieldController).GetMethod("PrintedRuleText", Private);
        var lines = new List<string>();
        int failures = 0;
        void Check(bool ok, string name) { lines.Add((ok ? "PASS " : "FAIL ") + name); if (!ok) failures++; }
        try
        {
            foreach (var sample in fixture.samples)
            {
                var item = sample.item;
                var view = new DuelSeatView { stackItems = new[] { item } };
                typeof(BattlefieldController).GetField("view", Private).SetValue(ui, view);
                var definition = catalog[item.source.printingKey];
                string expected = GamePreferences.CardRules(definition).Split('\n')[0];
                string nativeInput = JsonUtility.ToJson(item);
                string actual = (string)ability.Invoke(ui, new object[] { item.source, item.description });
                lines.Add(sample.name + " => " + actual);
                if (GamePreferences.Language != "en-US")
                    Check(actual == expected, sample.name + " exact localized printed paragraph");
                else
                    Check(sample.name == "Brainstorm" ? actual.Contains("three cards") && actual.Contains("two cards") : actual.Contains(sample.name == "White Plume Adventurer" ? "take the initiative" : "deals 2 damage"), sample.name + " English meaning retained");
                Check(JsonUtility.ToJson(item) == nativeInput, sample.name + " native input retained");
                if (sample.name != "White Plume Adventurer") continue;
                foreach (string native in new[] { "When White Plume Adventurer enters, you take the initiative.", "When White Plume Adventurer enters the battlefield, you take the initiative." })
                {
                    string localized = (string)printed.Invoke(ui, new object[] { item.source, native });
                    Check(localized == expected, "Equivalent enters wording: " + native);
                }
                foreach (string unknown in new[] { "When White Plume Adventurer enters tapped, you take the initiative.", "When White Plume Adventurer enters, draw 123 cards.", "When White Plume Adventurer leaves the battlefield, you take the initiative." })
                {
                    string unchanged = (string)printed.Invoke(ui, new object[] { item.source, unknown });
                    Check(unchanged == unknown, "Different rule is not substituted: " + unknown);
                }
            }
            if (GamePreferences.Language == "zh-CN")
            {
                Check(GamePreferences.NativeText("Pay Mana Cost: {X}{2}{R}").Contains("支付法术力费用：{X}{2}{R}"),"Payment preserves variable, generic and colored mana");
                string freeCast=GamePreferences.NativeText("Destroy target creature. by 全知全能徽记 (87) (without paying its mana cost) (Additional cost: Sacrifice an artifact or creature)");
                Check(freeCast.Contains("消灭目标生物") && freeCast.Contains("全知全能徽记") && freeCast.Contains("无需支付法术力费用") && freeCast.Contains("牺牲一个神器或生物"),"Free casting retains the effect, grant and additional cost");
                Check(GamePreferences.NativeText("III — Empower Jace 3.")=="III — 聚能杰斯3。","Saga chapter retains its fixed empower amount");
                string progress=GamePreferences.NativeText("Select another creature or artifact to sacrifice (2 left)");
                Check(progress.Contains("其他")&&progress.Contains("生物或神器")&&progress.Contains("牺牲")&&progress.Contains("还剩2"),"Sacrifice retains restrictions and the number left");
                Check(GamePreferences.NativeText("Recall Grizzly Bears")=="撤回灰棕熊","Recall retains the attacker identity");
                Check(GamePreferences.NativeText("Choose cards:Player 3")=="选择牌（玩家 3）。","Choice instruction retains the designated player");
                string triggered=GamePreferences.NativeText("Use triggered ability of Pygmy Hippo (121)?\nAttacker: Pygmy Hippo (121)");
                Check(triggered.Contains("触发式异能")&&triggered.Contains("攻击者：矮黑河马"),"Optional attack trigger retains both the source and the attacker");
                Check(GamePreferences.NativeText("Player 2 exiles  from their hand.")=="玩家 2 从手牌中放逐牌。","Exile result keeps the hidden hand card private");
                Check(GamePreferences.NativeText("Pay for Casualty? Sacrifice a creature with power 3 or greater").Contains("牺牲一个力量不小于3的生物"),"Casualty retains the minimum power");
                Check(GamePreferences.NativeText("Pay for Conspire? Tap two untapped creature that shares a color with Burn Trails you control").Contains("横置两个由你操控、未横置且与此咒语有共同颜色的生物"),"Conspire retains count, controller and shared color");
                Check(GamePreferences.NativeText("Choose Amount for Replicate: {2}{U}").Contains("每次 {2}{U}"),"Repeated additional cost retains every mana symbol");
                string qualified=GamePreferences.NativeText("Select up to 7 target artifact cards in your graveyard with mana value 12 or less");
                Check(qualified.Contains("至多7张")&&qualified.Contains("神器牌")&&qualified.Contains("你的坟墓场")&&qualified.Contains("不大于12"),"Target grammar preserves count, zone and mana limit");
                string reach=GamePreferences.NativeText("Do you want Grizzly Bears (101) to gain reach?");
                Check(reach.Contains(GamePreferences.CardFaceName("Grizzly Bears"))&&reach.Contains("延势")&&!reach.Contains("TARGETS"),"Generated optional ability keeps the target identity");
                string targets=GamePreferences.NativeText("Do you want Grizzly Bears (101), Llanowar Elves (39), and Birds of Paradise (7) to gain reach?");
                Check(targets.Contains(GamePreferences.CardFaceName("Grizzly Bears"))&&targets.Contains(GamePreferences.CardFaceName("Llanowar Elves"))&&targets.Contains(GamePreferences.CardFaceName("Birds of Paradise"))&&targets.Contains("延势"),"Generated optional ability keeps all three target identities");
                const string wolf = "When this token dies, put a loyalty counter on each Garruk you control.";
                const string wolfZh = "当此衍生物死去时，在每个由你操控的贾路上各放置一个忠诚指示物。";
                const string food = "Whenever this creature attacks, create two Food tokens.";
                const string foodZh = "每当此生物攻击时，派出2个食品衍生物。";
                var optionLabel = typeof(BattlefieldController).GetMethod("RequestOptionLabel", Private);
                void CheckSurfaces(string raw, string expected, DuelCardView token)
                {
                    var option = new DuelOption { id = "select:12", label = raw };
                    var request = new DuelRequest { kind = "ChooseOptions", sourceCard = token, options = new[]{option} };
                    typeof(BattlefieldController).GetField("view", Private).SetValue(ui, new DuelSeatView { request = request });
                    Check(GamePreferences.FeatureRules(new CardFeatureDefinition { description = raw }) == expected, "Generated face: " + raw);
                    Check((string)printed.Invoke(ui,new object[]{token,raw}) == expected, "Generated details: " + raw);
                    Check((string)ability.Invoke(ui,new object[]{token,raw}) == expected, "Generated stack: " + raw);
                    Check((string)optionLabel.Invoke(ui,new object[]{option}) == expected, "Generated choice: " + raw);
                    Check(option.id == "select:12" && option.label == raw, "Wire option retained: " + raw);
                }
                CheckSurfaces(wolf,wolfZh,new DuelCardView { name="Wolf Token", token=true, tokenSourcePrintingKey="BLC/99" });
                CheckSurfaces(food,foodZh,new DuelCardView { name="Goblin Shaman Token", token=true });
                // These temporary objects have no matching printing, creator, or
                // per-card translation entry. Both rules must come from the catalog.
                var temporary = new DuelCardView { name="Temporary test object", effectMarker=true };
                CheckSurfaces("If an opponent would begin an extra turn, that player skips that turn instead.",
                    "如果某对手将开始额外的一个回合，则改为该牌手略过该回合。",temporary);
                CheckSurfaces("Activated abilities of artifacts can't be activated.",
                    "神器的起动式异能都不能起动。",temporary);
                Check(GamePreferences.CardFaceName("Mishra's Warform") == "米斯拉的战形械" &&
                    GamePreferences.NativeText("Mishra's Warform") == "米斯拉的战形械","Generated name shared by face and native message");
                const string different = "When this token dies, remove a loyalty counter from each Garruk you control.";
                Check(GamePreferences.NativeText(different) != wolfZh,"Different generated effect retained");
                var command = catalog.Values.First(c=>c.cardName=="Kolaghan's Command");
                var source = new DuelCardView { name=command.cardName, printingKey=command.PrintingKey, id=140 };
                string modes = (string)ability.Invoke(ui,new object[]{source,
                    "Destroy target artifact. (Targeting: Surgehacker Mech (61)) Kolaghan's Command deals 2 damage to any target. (Targeting: Player 1)"});
                Check(modes.Contains("消灭目标神器") && modes.Contains("造成2点伤害") && modes.Contains("(61)") &&
                    modes.Split(new[]{"目标："},StringSplitOptions.None).Length==3 && !BattleTextDiagnostics.HasEnglishProse(modes),
                    "Each chosen mode retains its own effect and target");
                var copy = new DuelCardView { name="Mishra's Warform", originalName="Mishra's Warform", token=true, copy=true,
                    currentArtPrintingKey="EOE/143", tokenSourcePrintingKey="BRC/1" };
                string inherited = (string)printed.Invoke(ui,new object[]{copy,"When this artifact enters, you may discard a card. If you do, draw two cards."});
                Check(inherited.Contains("弃") && inherited.Contains("抓") && !BattleTextDiagnostics.HasEnglishProse(inherited),
                    "Renamed token copy reads the copied printing");
            }
        }
        finally { UnityEngine.Object.Destroy(go); }
        string output = ".tools/battle-text-audit-1016/regression";
        Directory.CreateDirectory(output);
        lines.Add("Failures=" + failures + "; locale=" + GamePreferences.Language + "; native=" + fixture.runtimeHash);
        File.WriteAllLines(output + "/" + GamePreferences.Language + ".txt", lines);
        if (failures != 0) throw new InvalidOperationException(string.Join("\n", lines.Where(l => l.StartsWith("FAIL", StringComparison.Ordinal))));
        return string.Join("\n", lines);
    }
}
#endif
