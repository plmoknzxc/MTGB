from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog import counter_token_family, token_family
from migration import features, missing_mechanic_cases


SCRIPT = """Name:Trial
ManaCost:W
Types:Creature Human
PT:1/1
T:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ Make | TriggerDescription$ When this creature dies, create a 1/1 white Spirit creature token with flying.
SVar:Make:DB$ Token | TokenAmount$ 1 | TokenScript$ w_1_1_spirit_flying | TokenOwner$ You
Oracle:When this creature dies, create a 1/1 white Spirit creature token with flying."""
TOKENS = {"w_1_1_spirit_flying": """Name:Spirit Token
ManaCost:no cost
Colors:white
Types:Creature Spirit
PT:1/1
K:Flying
Oracle:Flying"""}


class TokenSourceTests(unittest.TestCase):
    def test_optional_tap_requires_matching_text_and_trigger(self):
        script = SCRIPT.replace("ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self",
                                "Taps | ValidCard$ Card.Self | TriggerZones$ Battlefield").replace(
                                    "When this creature dies", "Whenever this creature becomes tapped")
        may = script.replace("TriggerZones$", "OptionalDecider$ You | TriggerZones$").replace(
            "tapped, create", "tapped, you may create")
        self.assertTrue(token_family(script, TOKENS)[-1].startswith("派出"))
        self.assertTrue(token_family(may, TOKENS)[-1].startswith("你可以派出"))
        for old, new in [("you may ", ""), ("OptionalDecider$ You | ", ""), ("Decider$ You", "Decider$ Opponent"),
                         ("Taps |", "Attacks |"), ("Card.Self", "Creature.YouCtrl"), ("Battlefield", "Hand")]:
            self.assertIsNone(token_family(may.replace(old, new), TOKENS))
        row = dict(name="Trial", status="active", features=features(script),
                   cases=["catalog_tokens::every_token_source",
                          "catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_tokens::tap_is_not_an_attack_trigger")

    def test_counter_checks_recipient_cast_target_and_shape(self):
        rule = ("Counter target enchantment, instant, or sorcery spell. "
                "Its controller creates a 1/1 white Spirit creature token with flying.")
        script = f"""Name:Trial
ManaCost:U
Types:Instant
A:SP$ Counter | TargetType$ Spell | ValidTgts$ Enchantment,Instant,Sorcery | SubAbility$ Make | SpellDescription$ {rule}
SVar:Make:DB$ Token | TokenAmount$ 1 | TokenScript$ w_1_1_spirit_flying | TokenOwner$ TargetedController
Oracle:{rule}"""
        self.assertTrue(counter_token_family(script, TOKENS))
        for old, new in [("TargetedController", "You"), ("Its controller creates", "Create"),
                         ("Enchantment,Instant,Sorcery", "Creature"), ("TargetType$ Spell", "TargetType$ Ability"),
                         ("SubAbility$ Make", "SubAbility$ Missing"), ("TokenAmount$ 1", "TokenAmount$ 2"),
                         ("w_1_1_spirit_flying", "missing"), ("flying.", "flying. Draw a card.")]:
            with self.subTest(change=new):
                self.assertIsNone(counter_token_family(script.replace(old, new), TOKENS))
        row = dict(name="Trial", status="active", features=features(script), cases=[])
        self.assertEqual({entry["case"] for entry in missing_mechanic_cases([row])}, {
            "catalog_counters::match_targets_pay_decline_and_resist_countering",
            "catalog_counters::token_recipient_and_lost_target",
        })

    def test_prowess_token_and_source_must_match(self):
        rule = "Whenever you cast a noncreature spell, create a 1/1 white Monk creature token with prowess."
        script = SCRIPT.split("T:Mode$")[0] + f"""K:Prowess
T:Mode$ SpellCast | ValidCard$ Card.nonCreature | ValidActivatingPlayer$ You | TriggerZones$ Battlefield | Execute$ Make | TriggerDescription$ {rule}
SVar:Make:DB$ Token | TokenAmount$ 1 | TokenScript$ w_1_1_monk_prowess | TokenOwner$ You
Oracle:Prowess\\n{rule}"""
        key = "w_1_1_monk_prowess"
        body = TOKENS["w_1_1_spirit_flying"].replace("Spirit", "Monk").replace("Flying", "Prowess")
        self.assertEqual(token_family(script, {key: body})[-1], "派出1个1/1白色修行僧衍生生物，且具有灵技。")
        self.assertIsNone(token_family(script, {key: body.replace("Prowess", "Flying")}))
        for old, new in [("Oracle:Prowess", "Oracle:Flying"), ("Card.nonCreature", "Instant,Sorcery"),
                         ("TriggerZones$ Battlefield", "TriggerZones$ Hand"), ("TokenOwner$ You", "TokenOwner$ Opponent"),
                         ("K:Prowess", "K:Prowess\nK:Haste")]:
            with self.subTest(change=new):
                self.assertIsNone(token_family(script.replace(old, new), {key: body}))

    def test_verify_timing_recipient_and_entire_effect(self):
        self.assertTrue(token_family(SCRIPT, TOKENS))
        for before, after in [
            ("Graveyard", "Hand"), ("Origin$ Battlefield", "Origin$ Any"),
            ("dies", "enters"), ("Card.Self", "Creature.YouCtrl"),
            ("Execute$ Make", "OptionalDecider$ You | Execute$ Make"),
            ("SVar:Make", "SVar:Other"), ("TokenOwner$ You", "TokenOwner$ Opponent"),
            ("TokenOwner$ You", "TokenOwner$ You | TokenTapped$ True"),
            ("TokenOwner$ You", "TokenOwner$ You | AtEOT$ Exile"),
            ("TokenAmount$ 1", "TokenAmount$ 2"), ("Oracle:When", "Oracle:May. When"),
        ]:
            with self.subTest(change=after):
                self.assertIsNone(token_family(SCRIPT.replace(before, after), TOKENS))

    def test_tapped_requires_both_printed_text_and_flag(self):
        tapped = SCRIPT.replace("create a ", "create a tapped ")
        self.assertIsNone(token_family(tapped, TOKENS))
        tapped = tapped.replace("TokenOwner$ You", "TokenOwner$ You | TokenTapped$ True")
        self.assertIn("横置进战场", token_family(tapped, TOKENS)[-1])

    def test_combat_alone_does_not_cover_tokens(self):
        for action, required in [
            ("Token | TokenScript$ w_1_1_spirit_flying", "catalog_tokens::every_token_source"),
            ("Token | TokenScript$ c_a_treasure_sac", "catalog_artifact_tokens::artifact_token_costs_and_effects"),
            ("Investigate", "catalog_artifact_tokens::artifact_token_costs_and_effects"),
        ]:
            row = dict(name="Trial", status="active", features=features("SVar:Make:DB$ " + action),
                       cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
            missing, = missing_mechanic_cases([row])
            self.assertEqual(missing["case"], required)
