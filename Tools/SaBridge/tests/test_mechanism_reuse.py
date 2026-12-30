import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from mechanism_reuse import profile, CASES
from pipeline import verify_delta


def creature(*lines):
    return '\n'.join(("Name:Probe","ManaCost:1 B","Types:Creature Human","PT:2/2",*lines))


class MechanismReuse(unittest.TestCase):
    def test_soulshift_bounds_and_distinct_triggers(self):
        for n in range(3,9):
            text=creature("K:Flying",f"K:Soulshift:{n}",
                rf"Oracle:Flying\nSoulshift {n} (When this creature dies, you may return target Spirit card with mana value {n} or less from your graveyard to your hand.)")
            self.assertEqual(profile(text)["ops"],[["Soulshift",n,0]])
            self.assertIsNone(profile(text.replace("or less","or greater")))
            self.assertIsNone(profile(text.replace("value "+str(n),"value 1")))
            self.assertIsNone(profile(text.replace("K:Flying",f"K:Soulshift:{n}\nK:Flying")))

    def test_trigger_identity(self):
        extort=creature("K:Extort","Oracle:Extort (Whenever you cast a spell, you may pay {W/B}. If you do, each opponent loses 1 life and you gain that much life.)")
        afterlife=creature("K:Afterlife:2","Oracle:Afterlife 2 (When this creature dies, create two 1/1 white and black Spirit creature tokens with flying.)")
        self.assertEqual(profile(extort)["target"],"Extort")
        self.assertEqual(profile(afterlife)["ops"],[["Afterlife",2,0]])
        for changed in [extort.replace("W/B","W"),extort.replace("you cast","an opponent casts"),
                        afterlife.replace("Spirit","Bird"),afterlife.replace("two","three"),
                        afterlife.replace("Afterlife:2","Afterlife:1")]:
            self.assertIsNone(profile(changed))

    def test_different_numbers_and_orders(self):
        for n in (1,3,5):
            for k,other in (("Flying","Vigilance"),("Reach","First Strike"),("Haste","Trample")):
                text = creature("K:"+k, f"K:Bushido:{n}","K:Indestructible","K:"+other,
                                f"Oracle:{other}, {k}, indestructible, bushido {n}")
                check = profile(text)
                self.assertEqual(set(check["auto"]),{"Bushido","Indestructible"})
                self.assertIn(f"+{n}/+{n}",check["trigger"])
                self.assertIsNone(profile(text.replace(f"bushido {n}","bushido 7")))

    def test_incomplete_or_conflicting_effects(self):
        for text in (
            creature("K:Flying","K:NewKeyword","Oracle:Flying, NewKeyword"),
            creature("K:Flying","K:Flying","Oracle:Flying, flying"),
            creature("K:Bushido:1","K:Flanking","Oracle:Bushido 1, flanking"),
            creature("K:Wither","K:Infect","Oracle:Wither, infect"),
            creature("K:Flying","Oracle:Flying, trample"),
            creature("K:Flying","T:Mode$ Attack","Oracle:Flying"),
        ):
            self.assertIsNone(profile(text),text)

    def test_partial_oracle_match_is_not_evidence(self):
        card=creature("K:Infect","A:AB$ Mana | Cost$ T | Produced$ C | SpellDescription$ Add {C}.",
                      r"Oracle:Infect\n{T}: Add {C}.")
        self.assertEqual(profile(card)["target"],"Mana")
        self.assertIsNone(profile(card.replace("{T}:","{T}, Pay 2 life:")))
        self.assertIsNone(profile(creature("K:Bloodthirst:2","K:Flanking",
                                           r"Oracle:Bloodthirst 2 if you control a land\nFlanking")))

    def test_all_fixtures_are_required(self):
        check=profile(creature("K:Flash","K:Protection from red","K:Infect",
                               "Oracle:Flash, protection from red, infect"))
        self.assertEqual(set(check["requires"]),{CASES[k] for k in ("combat","effects","auto","flash","colour")})
        before=dict(name="Probe",status="candidate",script_sha256="x",prints={"X/1":"outside_batch"},cases=[])
        trial=dict(cards={"Probe":"x"},checks={"Probe":check})
        after=dict(before,status="active",prints={"X/1":"active"},cases=check["requires"])
        self.assertEqual(verify_delta([before],[after],trial),{"X/1":"Probe"})
        for missing in check["requires"]:
            with self.assertRaises(ValueError):
                verify_delta([before],[dict(after,cases=[v for v in check["requires"] if v!=missing])],trial)
