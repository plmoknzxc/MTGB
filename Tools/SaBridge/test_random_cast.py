"""Self-check the paired random cast runner without launching the client."""
from pathlib import Path
import tempfile
import json
import unittest
from unittest.mock import patch

import random_cast as cast


def plan(name="Runeclaw Bear", watch=None):
    value = dict(name=name, want="cast", branch=2, watch=watch or [["Managorger Hydra", 1]])
    return dict(value, key=cast.make_key(value))


def receipt(spec):
    state = dict(terminal=False, stack=0,
                 **{k: [40] * spec["seats"] for k in ["library", "life", "graveyard", "hand"]})
    return dict(key=spec["key"], name=spec["name"], seats=spec["seats"], stage="checked",
                action=spec["want"], source="card:2", variants=4, choice=2, before=state,
                after=dict(state), steps=3, counts=[1] * len(spec["watch"]))


class CastCoverage(unittest.TestCase):
    def test_identical_plan_for_both_tables(self):
        spec = plan()
        a, b = cast.paired([spec])
        self.assertEqual(a, dict(spec, seats=2))
        self.assertEqual(b, dict(spec, seats=4))
        for invalid in ([], [spec, spec], [dict(spec, branch=99)], [a]):
            with self.assertRaises(ValueError):
                cast.paired(invalid)
        with self.assertRaises(ValueError):
            cast.check(a, receipt(b))

    def test_validate_actions_and_witnesses(self):
        spec = cast.paired([plan()])[0]
        good = receipt(spec)
        self.assertTrue(cast.check(spec, good))
        for bad in (dict(choice=3), dict(counts=[]), dict(action="land"),
                    dict(source="pass"), dict(after=dict(good["after"], stack=1))):
            with self.assertRaises(ValueError):
                cast.check(spec, dict(good, **bad))
        for counts in ([0], [2], [3]):
            self.assertFalse(cast.check(spec, dict(good, counts=counts)))
        copy = cast.paired([plan("Consign to Memory")])[0]
        self.assertTrue(cast.check(copy, dict(receipt(copy), counts=[2])))

    def test_lethal_cost_is_not_a_general_skip(self):
        for name in ("Necrologia", "Hatred", "Runeclaw Bear"):
            duel, multi = cast.paired([plan(name)])
            for spec in (duel, multi):
                row = receipt(spec)
                row.update(paidLastLife=True, counts=[0])
                with self.assertRaises(ValueError):
                    cast.check(spec, row)
                life = row["after"]["life"].copy()
                life[spec["seats"]-2] = 0
                row["after"].update(life=life, terminal=spec is duel)
                if name == "Runeclaw Bear":
                    with self.assertRaises(ValueError):
                        cast.check(spec, row)
                    continue
                self.assertEqual(cast.check(spec, row), spec is duel)
                row.update(counts=[1])
                self.assertEqual(cast.check(spec, row), spec is multi)

    def test_shrink_never_substitutes_passing_receipt(self):
        def run_group(_args, _folder, requests):
            return [dict(receipt(s), counts=[int(n != "Runeclaw Bear") for n, _ in s["watch"]])
                    for s in requests]
        specs = cast.paired([plan(watch=[["Managorger Hydra", 0], ["Runeclaw Bear", 1]])])
        with tempfile.TemporaryDirectory() as folder, patch.object(cast, "run_group", run_group):
            out = Path(folder)
            initial = list(zip(specs, run_group(None, out, specs)))
            self.assertEqual(cast.reproduce(None, out, initial), (2, 2))
            reduced = list(map(json.loads, (out/"minimized.jsonl").read_bytes().splitlines()))
            self.assertEqual([r["spec"]["seats"] for r in reduced], [2, 4])
            for r in reduced:
                self.assertTrue(r["confirmed"])
                self.assertEqual(r["spec"]["watch"], [["Runeclaw Bear", 1]])


if __name__ == "__main__":
    unittest.main()
