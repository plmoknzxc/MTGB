from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from probe_effects import abilities, digest, plan, printed_keywords, reconcile, remaining


class ProbeEffectsTest(unittest.TestCase):
    def test_queue_removes_only_the_witnessed_ability(self):
        script = ("K:Flying\nK:Ward:2\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | "
                  "Execute$ Test\nSVar:Test:DB$ Draw | NumCards$ 1")
        self.assertEqual(list(remaining(script, {0})), ["K:Ward", "T:Mode:ChangesZone/Any/Battlefield/Draw"])

    def test_printed_list_ignores_other_grants(self):
        self.assertEqual(printed_keywords(r"Flying, first strike, trample\nOther creatures have haste."),
                         {"Flying", "First Strike", "Trample"})
        self.assertFalse(printed_keywords("At end of turn, flying, haste, or vigilance."))
        self.assertFalse(printed_keywords("Reach out and draw a card."))

    def test_expected_value_independent_of_script(self):
        item, = abilities(["Name:Test", "ManaCost:3 U", "A:AB$ Pump | Cost$ T | NumAtt$ 4",
                           "Oracle:{1}{G}, {T}: This creature gets +2/-1 until end of turn."])
        self.assertEqual(item, ("ActivatePump", [2], dict(lands=["Forest", "Forest"], delta=[0, 0, 2, -1],
                                                         tap=True, entry=False)))
        self.assertEqual(list(abilities(["Oracle:{T}: Draw a card. Activate only as a sorcery."])), [])

    def test_both_or_neither(self):
        body = "Name:Dummy\nManaCost:2 G\nTypes:Creature Bear\nPT:2/3\nK:Reach\nOracle:Flying"
        card = dict(name="Dummy", status="candidate", script_sha256=digest(body.encode()))
        jobs, held = plan([card], {"Dummy": [body]})
        self.assertFalse(jobs)
        self.assertEqual(set(held), {("Dummy", "Reach"), ("Dummy", "Flying")})
        with self.assertRaises(ValueError):
            plan([card], {"Dummy": [body + "\n"]})
        self.assertEqual(plan([dict(card, status="active")], {}), ({}, {}))

    def test_unique_result_per_effect(self):
        jobs = {("A", "Flying"): 1, ("A", "Haste"): 2}
        a = dict(name="A", effect="Flying", result="paired")
        b = dict(a, effect="Haste")
        self.assertEqual(len(reconcile(jobs, [a, b])), 2)
        for broken in ([a], [a, a], [a, dict(b, name="B")]):
            with self.assertRaises(ValueError):
                reconcile(jobs, broken)
