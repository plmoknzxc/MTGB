import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import batch82


class FormationProfile(unittest.TestCase):
    def test_distinguish_directions_and_reject_unchecked_companions(self):
        for rule,tag in batch82.RULES.items():
            body = "\n".join("K:"+line for line in rule)
            oracle = r"\n".join(line.replace("CARDNAME","This creature") for line in rule)
            script = f"Name:Fixture\nManaCost:1 R\nTypes:Creature Orc\nPT:2/2\n{body}\nOracle:{oracle}"
            self.assertEqual(batch82.profile(script)["ops"][0][0],tag)
            self.assertIsNone(batch82.profile(script.replace("This creature","Another creature")))
            self.assertIsNone(batch82.profile(script.replace("Oracle:","K:Mentor\nOracle:")))
