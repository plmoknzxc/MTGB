"""Script structure tests only. No structural match authorizes a card."""
from pathlib import Path
import hashlib
import json
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from mechanic_plan import build, parse, ScriptError, split


class StructureTests(unittest.TestCase):
    def test_forward_links_and_granted_abilities(self):
        script = """S:Mode$ Continuous | AddTrigger$ Trig | AddAbility$ Tap & Gain
SVar:Tap:AB$ Mana | Cost$ T | Produced$ U
SVar:Gain:AB$ GainLife | Cost$ 2 | LifeAmount$ 1
SVar:Trig:Mode$ Attacks | Execute$ Make
SVar:Make:DB$ Effect | ReplacementEffects$ Prevent
SVar:Prevent:Event$ DamageDone | ReplaceWith$ Reduce
SVar:Reduce:DB$ ReplaceEffect | VarValue$ ReplaceCount$DamageAmount/Minus.1"""
        parts = parse(script)
        self.assertIn(("link", "AddAbility", "Tap & Gain"), parts)
        self.assertIn(("definition", "Prevent", "Event", "DamageDone"), parts)
        self.assertIn(("cost", "Mana", "Cost", "T"), parts)
        self.assertIn(("parameter", "ReplaceEffect", "VarValue",
                       "ReplaceCount$DamageAmount/Minus.1"), parts)
        self.assertNotEqual(parts, split(script.replace("Cost$ T", "Cost$ 1 T")))
        for bad in ("Tap & Other", "Tap & ", "Typo"):
            self.assertIsNone(split(script.replace("Tap & Gain", bad)))
        self.assertIsNone(split(script.replace("DB$ Effect", "Count$Valid Land")))

    def test_preserves_variable_binding_and_source(self):
        script = """A:SP$ Draw | NumCards$ X | CheckSVar$ Y
SVar:X:TriggeredCardLKICopy$CardPower/Times.2
SVar:Y:SVar$X/Plus.Z
SVar:Z:PlayerCountOpponents$LifeLostThisTurn"""
        parts = parse(script)
        self.assertIn(("expression", "Y", "SVar", "X/Plus.Z"), parts)
        for change in ("TriggeredCard$CardPower/Times.2", "TriggeredCardLKICopy$CardPower/Times.3",
                       "Remembered$Amount", "Targeted$CardPower", "Number$0"):
            other = parse(script.replace("TriggeredCardLKICopy$CardPower/Times.2", change))
            self.assertNotEqual(parts, other)
        self.assertIsNone(split(script.replace("CheckSVar$ Y", "CheckSVar$ Q")))
        self.assertIsNone(split(script + "\nSVar:X:Count$xPaid"))

    def test_named_binding_order_and_swapped_callbacks(self):
        s = "T:Mode$ Attacks | Execute$ A\nSVar:A:DB$ Draw\nSVar:B:DB$ GainLife"
        self.assertNotEqual(parse(s), parse(s.replace("A:DB", "B:DB").replace(
            "B:DB$ GainLife", "A:DB$ GainLife")))

    def test_display_pipe_preserves_following_fields(self):
        script = """A:SP$ RollDice | ResultSubAbilities$ 1-9:Low,Else:High | SpellDescription$ Roll a d20. 1—9 | Draw. 10+ | Gain life. | Sides$ 20
SVar:Low:DB$ Draw| NumCards$1
SVar:High:DB$ GainLife | LifeAmount$ 1"""
        parts = parse(script)
        self.assertIn(("parameter", "RollDice", "Sides", "20"), parts)
        self.assertEqual(parts, parse(script.replace("Draw. 10+", "Other. 10+")))
        self.assertNotEqual(parts, parse(script.replace("1-9:Low", "1-8:Low")))
        self.assertIsNone(split(script.replace("Else:High", "Else:Missing")))
        self.assertIsNone(split(script.replace("Sides$ 20", "Sides$")))
        self.assertIsNone(split(script + " | LifeAmount$2"))

    def test_metadata_stickers_and_deck_rules(self):
        s = """# ignored
Loyalty:0
Colors:colorless
Variant:UniversesWithin:FlavorName:Example
DeckRule:ColorIdentity:Exempt$ Land | ActiveSection$ Commander
SVar:STK1:Kind$ Ability | Tickets$ 2 | Keywords$ Flying
SVar:PlayMain1:TRUE"""
        parts = parse(s)
        self.assertIn(("attribute", "Loyalty", "0"), parts)
        self.assertIn(("literal", "PlayMain1", "TRUE"), parts)
        self.assertIn(("parameter", "Ability", "Tickets", "2"), parts)
        self.assertNotEqual(parts, parse(s.replace("Land", "Artifact")))
        self.assertNotEqual(parts, parse(s.replace("colorless", "blue")))

    def test_face_local_references(self):
        s = """AlternateMode:Modal
T:Mode$ Attacks | Execute$ Gain
SVar:Gain:DB$ GainLife | LifeAmount$ 2
ALTERNATE
T:Mode$ Blocks | Execute$ Gain
SVar:Gain:DB$ GainLife | LifeAmount$ 3"""
        self.assertEqual(2, parse(s).count(("definition", "Gain", "DB", "GainLife")))
        self.assertIsNone(split(s.replace("SVar:Gain:DB$ GainLife | LifeAmount$ 2", "")))
        self.assertIsNone(split(s.replace("ALTERNATE", "")))

    def test_invalid_scripts_fail_closed(self):
        for script in ("Name:Example\nOracle:Draft this face up.", "Colors:blue\nLoyalty:4",
                       "A:SP$ Draw\nSVar:X:Count$", "A:SP$ Draw\nSVar:X:RememberedS:Mode$ A",
                       "A:SP$ Draw | Missing", "K:Reach\nUnsupported:foo",
                       "K:Reach\nSVar:X:Unknown$Amount", "K:Reach\nSVar:X:TriggerCount$"):
            with self.subTest(script=script):
                self.assertIsNone(split(script))
                with self.assertRaises(ScriptError):
                    parse(script)

    def test_diagnostic_does_not_supply_coverage(self):
        source = "T:Mode$ Attacks | Execute$ Lost\nSVar:X:Count$xPaid"
        card = dict(name="A", status="candidate",
                    script_sha256=hashlib.sha256(source.encode()).hexdigest())
        with tempfile.TemporaryDirectory() as folder:
            plan = build([card], {"A": [source]}, {}, {}, Path(folder))
            row = json.loads((Path(folder) / "candidate-review.jsonl").read_text("utf8"))
        self.assertEqual("unparsed", row["status"])
        self.assertEqual("1:unresolved_link:Lost", row["reason"])
        self.assertFalse(row["missing"])
        self.assertIsNone(row["peer"])
        self.assertFalse(plan["preview"])
        self.assertTrue(plan["protocol_only"])
