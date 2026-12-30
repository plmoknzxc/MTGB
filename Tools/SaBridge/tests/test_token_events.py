"""Identity and localization guards for event-based generators."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import token_events


RALLY = """Name:Goblin Rally
ManaCost:3 R R
Types:Sorcery
A:SP$ Token | TokenAmount$ 4 | TokenScript$ r_1_1_goblin | SpellDescription$ Create four 1/1 red Goblin creature tokens.
Oracle:Create four 1/1 red Goblin creature tokens.
"""
GOBLIN = """Name:Goblin Token
ManaCost:no cost
Colors:red
Types:Creature Goblin
PT:1/1
Oracle:"""


class TokenEventTests(unittest.TestCase):
    def test_nested_tokens_reject_changed_children_and_wrong_links(self):
        import hashlib
        import json
        parent = ("parent", "TokenScript$ child", "上代", 0, "", "")
        child = "Name:Child Token"
        link = ("child", hashlib.sha256(child.encode()).hexdigest(), "下代", 0)
        with patch.dict(token_events.CHILDREN, {"parent": link}, clear=True):
            rendered = token_events.token_literal(parent, {"child":child}, json.dumps)
            self.assertIn("child: Some(&TokenSpec", rendered)
            with self.assertRaisesRegex(ValueError, "Revalidate child"):
                token_events.token_literal(parent, {"child":child+"!"}, json.dumps)
            with self.assertRaisesRegex(ValueError, "Unexpected child"):
                token_events.token_literal(("parent", "TokenScript$ other", *parent[2:]),
                                           {"child":child}, json.dumps)
            with self.assertRaisesRegex(ValueError, "Unexpected child"):
                token_events.token_literal(parent, {"child":child}, json.dumps, ("child",))

    def test_lowest_enemy_creature_count_requires_exact_selector(self):
        line = "SVar:Y:PlayerCountOpponents$LowestValid Creature\n"
        fixed = token_events.opponent_creature_minimum(line)
        self.assertEqual(fixed, line.rstrip() + ".YouCtrl\n")
        for invalid in (fixed, line * 2, line.replace("Creature", "Artifact")):
            with self.assertRaises(ValueError):
                token_events.opponent_creature_minimum(invalid)

    def test_token_audit_is_scoped_to_known_protocol_values_and_scans_both_seats(self):
        from audit_token_events import leaks
        request = dict(kind="InputMulligan", options=[
            dict(id="keep", label="Keep"), dict(id="again", label="Mulligan")])
        frames = [dict(players=[], stackItems=[]), dict(players=[], stackItems=[])]
        frame = dict(request=request, views=frames)
        self.assertEqual(leaks(frame, "Goblin Rally"), set())
        request["options"].append(dict(id="other", label="Keep"))
        request["message"] = "Please confirm"
        frames[1]["players"].append(dict(battlefield=[dict(token=True, currentRules="Haste")]))
        frames[1]["stackItems"].append(dict(source=dict(name="Goblin Rally"), description="Create four"))
        self.assertEqual(leaks(frame, "Goblin Rally"), {
            ("InputMulligan", "label:other", "Keep"), ("InputMulligan", "message", "Please confirm"),
            ("token", "currentRules", "Haste"), ("stack", "description", "Create four")})

    def test_embedded_ability_and_generated_source_are_scanned(self):
        from audit_token_events import leaks
        request = dict(kind="OrderAbilities", options=[
            dict(id="order:1", label="鬼怪", ability=dict(description="Until end of turn")),
            dict(id="order:2", label="鬼怪", ability=dict(description="直到回合结束。"))])
        stack = [dict(source=dict(name="Goblin Wizard Token", token=True), description="Prowess")]
        frame = dict(request=request, views=[dict(players=[], stackItems=stack)])
        self.assertEqual(leaks(frame, "Goblin Wizardry"), {
            ("OrderAbilities", "ability:order:1", "Until end of turn"),
            ("stack", "description", "Prowess")})

    def test_reserve_only_the_tap_symbol_source(self):
        for cost in ("1 T tapXType<1/Creature>", "T tapXType<1/Ally>", "T tapXType<2/Creature>"):
            script = "A:AB$ Token | Cost$ " + cost
            self.assertEqual(token_events.reserve_tap_source(script), script[:-1] + ".Other>")
        for cost in ("tapXType<5/Elf>", "T Sac<1/Creature>", "T tapXType<1/Creature.Other>"):
            with self.assertRaises(ValueError):
                token_events.reserve_tap_source("A:AB$ Token | Cost$ " + cost)

    def test_grouped_expiry_does_not_rewrite_unrecognized_actions(self):
        for action in ("Sacrifice", "Exile"):
            target = "quantity_wall" if action == "Sacrifice" else "quantity_exile"
            text = RALLY.replace("TokenAmount$ 4", "TokenAmount$ 4 | AtEOT$ " + action)
            changed = token_events.grouped_expiry(text, target)
            self.assertEqual(changed.count("DB$ DelayedTrigger"), 1)
            self.assertIn("Defined$ DelayTriggerRemembered", changed)
            self.assertNotIn("AtEOT$", changed)
            with self.assertRaises(ValueError):
                token_events.grouped_expiry(RALLY, target)

    def test_quantity_owner_and_delayed_effect_change_identity(self):
        self.assertEqual(token_events.profile(RALLY)["ops"], [["Token", 4, 0]])
        for replacement in ("TokenAmount$ 3", "TokenAmount$ 4 | TokenTapped$ True",
                            "TokenAmount$ 4 | TokenOwner$ Opponent",
                            "TokenAmount$ 4 | AtEOT$ Sacrifice"):
            self.assertIsNone(token_events.profile(RALLY.replace("TokenAmount$ 4", replacement)))

    def test_flashback_price_matches_localized_rule_and_source(self):
        import hashlib
        script = RALLY.replace("Oracle:", "K:Flashback:1 B\nOracle:").replace(
            " | SpellDescription", " | TokenOwner$ You | SpellDescription")
        case = dict(token_events.CASES["Goblin Rally"], scenario="flashback",
                    card_sha256=hashlib.sha256(script.encode()).hexdigest())
        text = "派出四个1/1红色鬼怪衍生生物。"
        with patch.dict(token_events.CASES, {"Goblin Rally": case}):
            with patch("modular.localized", return_value={"Goblin Rally": text + "\\n返照{1}{B}"}):
                spec = token_events.profile(script)
                self.assertEqual(spec["cost"], "1 B")
                self.assertEqual(spec["trigger"], text)
                self.assertIsNone(token_events.profile(script.replace("1 B", "1 R")))
            for bad in ("", "\\n返照{1}{R}", "\\n返照{1}{B}{B}", "\\nFlashback {1}{B}"):
                with patch("modular.localized", return_value={"Goblin Rally": text + bad}):
                    with self.assertRaises(ValueError):
                        token_events.profile(script)

    def test_flashback_omitted_amount_is_not_a_variable(self):
        import hashlib
        script = RALLY.replace("Oracle:", "K:Flashback:5 G\nOracle:").replace(
            " | TokenAmount$ 4", "").replace(" | SpellDescription", " | TokenOwner$ You | SpellDescription")
        for amount in ("", "1", "X", "2"):
            variant = script.replace(" | TokenOwner", " | TokenAmount$ " + amount + " | TokenOwner") if amount else script
            case = dict(token_events.CASES["Goblin Rally"], scenario="flashback", amount="1",
                        card_sha256=hashlib.sha256(variant.encode()).hexdigest())
            with patch.dict(token_events.CASES, {"Goblin Rally": case}), patch(
                "modular.localized", return_value={"Goblin Rally": "派出一个鬼怪。\\n返照{5}{G}（提示）"}
            ):
                if amount in ("", "1"):
                    self.assertEqual(token_events.profile(variant)["ops"], [["Token", 1, 0]])
                else:
                    with self.assertRaises(ValueError):
                        token_events.profile(variant)

    def test_template_identity_is_independent_of_source(self):
        key = "r_1_1_goblin"
        spec = token_events.profile(RALLY)
        generate = lambda t: token_events.generator("Goblin Rally", {key: t}, spec)
        self.assertEqual(generate(GOBLIN)[2:5], ("鬼怪", 8, ""))
        for template in (GOBLIN.replace("1/1", "1/2"), GOBLIN.replace("red", "blue"),
                         GOBLIN.replace("Oracle:", "K:Haste\nOracle:Haste")):
            with self.assertRaisesRegex(ValueError, "Revalidate token"):
                generate(template)

    @patch("modular.localized", return_value={"Goblin Rally": "Create four tokens."})
    def test_missing_localized_effect(self, _):
        with self.assertRaises(AssertionError):
            token_events.profile(RALLY)
