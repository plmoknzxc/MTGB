"""Guard the admission boundary separately from the engine and wire tests."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import combat_window
import repeat_token
from migration import features, missing_mechanic_cases


class CombatWindowTests(unittest.TestCase):
    @patch("modular.localized", return_value={"Trial": "进行攻击的生物得+2/+0直到回合结束。"})
    def test_group_qualifiers_and_duration(self, _):
        script = """Name:Trial
ManaCost:2 R
Types:Instant
A:SP$ PumpAll | ValidCards$ Creature.attacking | NumAtt$ +2 | SpellDescription$ Attacking creatures get +2/+0 until end of turn.
Oracle:Attacking creatures get +2/+0 until end of turn."""
        self.assertEqual(combat_window.profile(script)["ops"], [["attacking", 2, 0]])
        for old, new in (("attacking", "blocking"), ("attacking", "attacking+YouCtrl"),
                         ("NumAtt$ +2", "NumAtt$ -2"), ("ValidCards", "ValidTgts"),
                         ("end of turn", "your next turn"),
                         ("SpellDescription$", "SubAbility$ More | SpellDescription$")):
            with self.subTest(change=new):
                self.assertIsNone(combat_window.profile(script.replace(old, new)))

    @patch("modular.localized", return_value={"Trial": "当此生物成为咒语或异能的目标时，将它牺牲。"})
    def test_qualified_target_triggers_do_not_share_the_fixture(self, _):
        script = f"""Name:Trial
ManaCost:U
Types:Creature Bear Illusion
PT:2/2
T:Mode$ BecomesTarget | ValidTarget$ Card.Self | TriggerZones$ Battlefield | Execute$ TrigSac | TriggerDescription$ {combat_window.SACRIFICE}
SVar:TrigSac:DB$ Sacrifice | Defined$ Self
Oracle:{combat_window.SACRIFICE}"""
        self.assertEqual(combat_window.profile(script)["target"], "fragile")
        for old, new in (("Card.Self", "Card.Other"), ("Battlefield", "Graveyard"),
                         ("Execute$", "ValidSource$ Spell.OppCtrl | Execute$"),
                         ("Defined$ Self", "Defined$ TriggeredSource")):
            with self.subTest(change=new):
                self.assertIsNone(combat_window.profile(script.replace(old, new)))

    def test_activated_generators_require_both_pieces_of_evidence(self):
        tags = features("A:AB$ Token | Cost$ 2 G | TokenAmount$ 1 | TokenScript$ g_1_1_saproling | TokenOwner$ You")
        cases = ["catalog_tokens::every_token_source", "catalog_modular::event_and_effects"]
        def gaps(evidence):
            return list(missing_mechanic_cases([dict(name="Trial", status="active", features=tags, cases=evidence)]))
        self.assertEqual(gaps(cases), [])
        for case in cases:
            self.assertEqual(len(gaps([case])), 1)
        key = repeat_token.CASES["Jade Mage"]["key"]
        with self.assertRaisesRegex(ValueError, "Revalidate token"):
            repeat_token.generator("Jade Mage", {key: "PT:2/2"}, {})
