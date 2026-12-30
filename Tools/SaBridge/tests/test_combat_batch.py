import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import combat_batch as batch


class CombatBatchTests(unittest.TestCase):
    def test_exact_script_required(self):
        with self.assertRaisesRegex(ValueError, "Review combat script"):
            batch.profile("Name:Boros Elite\nManaCost:W\nTypes:Creature Human\nPT:1/1")
        self.assertIsNone(batch.profile("Name:Unknown attacker\nManaCost:W"))

    def test_large_modifiers_preserve_sign_and_duration_class(self):
        self.assertEqual(batch.operation("p0/-9999"), ["Pump", 0, -9999])
        self.assertEqual(batch.operation("p9999/0"), ["Pump", 9999, 0])
        self.assertEqual(batch.operation("counter"), ["PutCounter", 1, 1])

    def test_random_discard_never_prompts_for_chosen_cards(self):
        for cost, count in [("1/Random",1), ("1/Random/card at random",1),
                            ("2/Card/random",2), ("1/Card/card at random",1), ("1/Card",0)]:
            script = ("Name:Test\nManaCost:R\nTypes:Enchantment\n"
                      f"A:AB$ DealDamage | Cost$ 1 Discard<{cost}> | ValidTgts$ Any")
            spec = ("target_activate","Any","DealDamage2",batch.fingerprint(script))
            with patch.dict(batch.CASES,Test=spec), patch.object(batch,"localized",return_value={"Test":"费用：造成两点伤害。"}):
                result = batch.profile(script)
                self.assertEqual(result.get("randomDiscard",0),count)
                self.assertEqual(result.get("payment"),None if count else "Discard<1/Card>")

    def test_combined_keywords_require_correct_line_order(self):
        script = ("Name:Test\nManaCost:G U\nTypes:Creature Bird\nPT:1/1\n"
                  "K:Flash\nK:Flying\nK:Deathtouch\nA:AB$ PutCounter | Cost$ 3 | Monstrosity$ 3")
        spec = ("target_activate","Self","Monstrosity3",batch.fingerprint(script))
        for prefix,valid in [("闪现\n飞行，死触",True),("闪现\n死触，飞行",False),("飞行，死触",False)]:
            with patch.dict(batch.CASES,Test=spec), patch.object(batch,"localized",return_value={"Test":prefix+"\n{3}：蛮化3。"}):
                self.assertEqual(batch.profile(script) is not None,valid)

    def test_growth_and_draw_are_distinct_from_unconditional_counters(self):
        for rule, value in [("Adapt", 4), ("Monstrosity", 3), ("Draw", 1)]:
            self.assertEqual(batch.operation(f"{rule}{value}"), [rule, value, 0])

    def test_native_trample_is_not_an_ability_grant(self):
        script = ("Name:Test\nManaCost:4 R\nTypes:Creature Giant\nPT:5/3\nK:Trample\n"
                  "A:AB$ Pump | Cost$ 3 R | ValidTgts$ Creature")
        spec = ("target_activate", "Creature", "CantBlock", batch.fingerprint(script))
        with patch.dict(batch.CASES, Test=spec):
            for keyword in ["践踏", "践踏 (测试说明。)", "飞行"]:
                text = keyword + "\n{3}{R}：目标生物本回合不能进行阻挡。"
                with patch.object(batch, "localized", return_value={"Test": text}):
                    result = batch.profile(script)
                if keyword == "飞行":
                    self.assertIsNone(result)
                else:
                    self.assertEqual(result["keys"], ["Trample"])
                    self.assertEqual(result["trigger"], "目标生物本回合不能进行阻挡。")
                    self.assertEqual(result["ops"], [["CantBlock", 0, 0]])

    def test_missing_or_english_prompt_keeps_fallback(self):
        script = "Name:Example\nManaCost:W\nTypes:Creature Human\nPT:1/1"
        spec = ("combat_batch", "solo", "p1/0", batch.fingerprint(script))
        with patch.dict(batch.CASES, Example=spec):
            for text in ("", "Whenever Example attacks", "每当Example攻击时"):
                with patch.object(batch, "localized", return_value={"Example": text}):
                    self.assertIsNone(batch.profile(script))

    def test_native_flying_is_separate_from_activation(self):
        script = ("Name:Test\nManaCost:B\nTypes:Creature Vampire\nPT:1/1\nK:Flying\n"
                  "A:AB$ Pump | Cost$ Discard<1/Creature> | NumAtt$ 2 | NumDef$ 2")
        for key, text, ok in [
            ("Flying", "飞行\n弃一张生物牌：得+2/+2。", True),
            ("Flying", "弃一张生物牌：得+2/+2。", False),
            ("Flying\nK:Haste", "飞行\n敏捷\n弃一张生物牌：得+2/+2。", False),
        ]:
            sample = script.replace("Flying", key)
            case = ("target_activate", "Self", "p2/2", batch.fingerprint(sample))
            with self.subTest(key=key, text=text), patch.dict(batch.CASES, Test=case), \
                    patch.object(batch, "localized", return_value={"Test": text}):
                result = batch.profile(sample)
                if ok:
                    self.assertEqual(result["keys"], ["Flying"])
                    self.assertEqual(result["cost"], "弃一张生物牌")
                    self.assertEqual(result["trigger"], "得+2/+2。")
                else:
                    self.assertIsNone(result)

    def test_cost_selection_and_timing_stay_separate(self):
        for cost, payment, source in [
            ("1 Sac<1/Creature.Other/another creature>", "Sac<1/Creature.Other>", False),
            ("T Sac<1/CARDNAME/this artifact>", None, True),
            ("Discard<1/Land>", "Discard<1/Land>", False),
            ("tapXType<1/Creature/untapped creature you control>", "tapXType<1/Creature>", False),
            ("B PayLife<1>", "PayLife<1>", False),
        ]:
            script = ("Name:Test\nManaCost:1\nTypes:Artifact\nA:AB$ DealDamage | Cost$ "
                      + cost + " | ActivationPhases$ Upkeep->BeginCombat | NumDmg$ 2")
            spec = ("target_activate", "Any", "DealDamage2", batch.fingerprint(script))
            with self.subTest(cost=cost), patch.dict(batch.CASES, Test=spec), \
                    patch.object(batch, "localized", return_value={"Test": "费用：造成2点伤害。"}):
                profile = batch.profile(script)
                self.assertEqual(profile.get("payment"), payment)
                self.assertEqual(profile.get("sacrifice", False), source)
                self.assertTrue(profile["precombat"])
                self.assertEqual(profile["ops"], [["DealDamage", 2, 0]])

    def test_fixed_multiple_payment_preserves_quantity(self):
        for kind, count in [("Sac",2), ("tapXType",4)]:
            raw = f"{kind}<{count}/Creature/creatures you control>"
            script = f"Name:Test\nManaCost:1\nTypes:Artifact\nA:AB$ Destroy | Cost$ {raw} | ValidTgts$ Artifact"
            spec = ("target_activate","Artifact","Destroy",batch.fingerprint(script))
            with patch.dict(batch.CASES, Test=spec), \
                    patch.object(batch, "localized", return_value={"Test":"费用：消灭目标神器。"}):
                result = batch.profile(script)
                self.assertEqual(result["paymentCount"],count)
                self.assertEqual(result["payment"],f"{kind}<{count}/Creature>")

    def test_exile_replacement_is_separate_from_damage(self):
        for suffix, applies in [("",False), (" | ReplaceDyingDefined$ Targeted",True)]:
            script = ("Name:Test\nManaCost:R\nTypes:Instant\n"
                      "A:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 2"+suffix)
            spec = ("target_spell","Creature","DealDamage2",batch.fingerprint(script))
            with patch.dict(batch.CASES,Test=spec), patch.object(batch,"localized",return_value={"Test":"造成2点伤害。"}):
                profile=batch.profile(script)
                self.assertEqual(profile["ops"],[["DealDamage",2,0]])
                self.assertEqual(profile.get("exileDying",False),applies)

    def test_bloodrush_requires_discarding_the_source_from_hand(self):
        for zone, kind, allowed in [("Hand","CARDNAME",True), ("Hand","Card",False),
                                    ("Graveyard","CARDNAME",False)]:
            script = ("Name:Test\nManaCost:G\nTypes:Creature\nPT:1/1\n"
                      f"A:AB$ Pump | Cost$ G Discard<1/{kind}> | ActivationZone$ {zone}")
            spec = ("bloodrush","Creature.attacking","p2/2",batch.fingerprint(script))
            with patch.dict(batch.CASES, Test=spec), \
                    patch.object(batch, "localized", return_value={"Test":"血激～{G}，弃掉此牌：得+2/+2。"}):
                self.assertEqual(batch.profile(script) is not None, allowed)

