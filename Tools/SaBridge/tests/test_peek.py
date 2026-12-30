"""Check private-look scripts independently of the runtime and language database."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from activated import activated_family
from catalog import activation_metadata

BAUBLE = """Name:Mishra's Bauble
ManaCost:0
Types:Artifact
A:AB$ PeekAndReveal | Cost$ T Sac<1/CARDNAME> | ValidTgts$ Player | TgtPrompt$ Select target player | Defined$ Targeted | PeekAmount$ 1 | NoReveal$ True | SubAbility$ DBDelay | SpellDescription$ Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep.
SVar:DBDelay:DB$ DelayedTrigger | Mode$ Phase | Phase$ Upkeep | NextTurn$ True | Execute$ TrigDraw | TriggerDescription$ Draw a card at the beginning of the next turn's upkeep.
SVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1
Oracle:{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep."""


class PeekTests(unittest.TestCase):
    def test_private_look_has_a_separate_delayed_draw(self):
        spec = activated_family(BAUBLE)
        self.assertEqual(spec, ("Peek", "T Sac<1/CARDNAME>", 1, "Player"))
        self.assertEqual(activation_metadata(spec, BAUBLE.splitlines()), (
            "Peek(1)", "{T}，牺牲此神器", "检视目标牌手的牌库顶牌。在下回合的维持开始时，抓一张牌。"))

    def test_different_visibility_cost_target_or_timing_is_not_accepted(self):
        for before, after in (("NoReveal$ True", "NoReveal$ False"), ("T Sac", "Sac"),
                              ("Defined$ Targeted", "Defined$ You"), ("PeekAmount$ 1", "PeekAmount$ 2"),
                              ("NextTurn$ True", "NextTurn$ False"), ("Phase$ Upkeep", "Phase$ Draw"),
                              ("Defined$ You", "Defined$ Targeted"), ("NumCards$ 1", "NumCards$ 2"),
                              ("Oracle:{T}", "Oracle:{2}"), (" | SubAbility$ DBDelay", "")):
            with self.subTest(before=before):
                self.assertIsNone(activated_family(BAUBLE.replace(before, after)))
