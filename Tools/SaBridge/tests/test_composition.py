"""Validate the planner independently of the live inventory."""
import sys
import unittest
from tempfile import TemporaryDirectory
from itertools import combinations, permutations
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from mechanism_reuse import analyse, profile, CASES
from replay_printings import replay


def card(keys, text, cost="2 G G"):
    return "\n".join(["Name:Plan Probe","ManaCost:"+cost,"Types:Creature Spirit","PT:4/4",
                      *("K:"+k for k in keys),"Oracle:"+text])


class Composition(unittest.TestCase):
    def test_counter_families_reject_unverified_combinations(self):
        from entry import profile as entry
        beast=card(["Devour:2"],"Devour 2 (Reminder.)")
        self.assertTrue(entry(beast, CASES))
        self.assertFalse(entry(beast.replace("Devour:2","Devour:4"), CASES))
        self.assertFalse(entry(beast.replace("Devour:2","Devour:1"), CASES))
        self.assertFalse(entry(beast.replace("K:Devour","K:Ward:1\nK:Devour"), CASES))
        self.assertFalse(entry(card(["Modular:3"], "Modular 3 (Reminder.)"), CASES))
        self.assertFalse(entry(card(["Sunburst"], "Sunburst (Reminder.)"), CASES))

    def test_lifecycle_requires_matched_costs_and_tested_combinations(self):
        from lifecycle import profile as lifecycle
        self.assertTrue(lifecycle(card(["Ward:3"], "Ward {3}"), CASES))
        self.assertFalse(lifecycle(card(["Ward:3"], "Ward {2}"), CASES))
        self.assertFalse(lifecycle(card(["Ward:3","Shroud"], "Ward {3}, shroud"), CASES))
        self.assertFalse(lifecycle(card(["Ward:PayLife<2>"], "Ward—Pay 3 life."), CASES))

    def test_each_printing_remains_identifiable(self):
        with TemporaryDirectory() as folder:
            worker=Path(folder)/"worker"
            worker.write_bytes(b"test")
            worker.with_name("printings.tsv").write_text("header\nA/1\tBird\nB/2\tBird\n",encoding="utf8")
            keys={"Bird":"B/2"}
            delta={"A/1":"Bird","B/2":"Bird"}
            seen=[]
            result=replay(delta,{"Bird":{}},worker,keys,lambda n,s:seen.append(keys[n]))
            self.assertEqual(seen,["A/1","B/2"])
            self.assertEqual(result["passed"],delta)
            with self.assertRaises(ValueError):
                replay({"A/1":"Bear"},{"Bear":{}},worker,keys,lambda n,s:None)
            with self.assertRaises(AssertionError):
                replay(delta,{"Bird":{}},worker,keys,lambda n,s:self.fail("failed replay"))
            self.assertEqual(keys,{"Bird":"B/2"})

    def test_subset_closure(self):
        pool=["Flying","Haste","Hexproof","Flash","Vigilance","Lifelink","First Strike","Trample","Deathtouch","Reach"]
        for size in range(1,len(pool)+1):
            for keys in combinations(pool,size):
                spec=profile(card(keys,", ".join(reversed(keys))))
                expected={CASES["combat"],CASES["effects"]}
                if "Hexproof" in keys:expected.add(CASES["targeting"])
                if "Flash" in keys:expected.add(CASES["flash"])
                self.assertEqual(set(spec["requires"]),expected)
                self.assertEqual(spec["keys"],list(keys))

    def test_trigger_dispatch(self):
        for order in permutations(["Exalted","Bushido:2","Indestructible","Flying"]):
            spec=profile(card(order,"Flying, indestructible, bushido 2, exalted"))
            self.assertEqual(set(spec["triggerTexts"]),{"BUSHIDO","EXALTED"})
            self.assertIn("+2/+2",spec["triggerTexts"]["BUSHIDO"])
            self.assertEqual(set(spec["auto"]),{"Exalted","Bushido","Indestructible"})

    def test_cast_and_death(self):
        extort="Extort (Whenever you cast a spell, you may pay {W/B}. If you do, each opponent loses 1 life and you gain that much life.)"
        for n in range(3,9):
            soul=f"Soulshift {n} (When this creature dies, you may return target Spirit card with mana value {n} or less from your graveyard to your hand.)"
            for order in permutations(["Flying","Extort",f"Soulshift:{n}"]):
                script=card(order,r"\n".join([soul,"Flying",extort]))
                spec=profile(script)
                self.assertEqual(spec["ops"],[["Soulshift",n,0],["Extort",1,0]])
                self.assertEqual(spec["interactions"],["cast-and-die"])
                self.assertEqual(spec["extraChecks"][0]["target"],"Extort")
                self.assertIsNone(profile(script.replace("W/B","U/B")))
                self.assertIsNone(profile(script.replace("Flying\\n","Flying, vigilance\\n")))
        after="Afterlife 1 (When this creature dies, create a 1/1 white and black Spirit creature token with flying.)"
        self.assertEqual(profile(card(["Extort","Afterlife:1"],extort+r"\n"+after))["target"],"Afterlife")

    def test_conflicts_and_missing_consumers(self):
        for keys in [("Wither","Infect"),("Persist","Undying"),("Bloodthirst:2","Unleash"),
                     ("Bushido:1","Bushido:2"),("Defender","Toxic:2"),("Flying","Unknown")]:
            spec,reason=analyse(card(keys,", ".join(keys).replace(":"," ")))
            self.assertIsNone(spec)
            self.assertTrue(reason)

    def test_repeated_pump_keeps_multiplicity(self):
        for n in [2,3]:
            keys=["Flying"]+["Prowess"]*n
            spec=profile(card(keys,", ".join(keys)))
            self.assertEqual(spec["prowessCount"],n)
            self.assertEqual(spec["interactions"],["repeat-pump"])
            self.assertIsNone(profile(card(keys,", ".join(keys[:-1]))))

    def test_hybrid_and_damage(self):
        gate=profile(card(["Flying","Defender","Wither"],"Defender, flying, wither","UB"))
        self.assertEqual(gate["interactions"],["defending-damage"])
        self.assertIn(CASES["hybrid"],gate["requires"])
        self.assertEqual(profile(card(["Unleash"],"Unleash","BR"))["lines"][0],"ManaCost:BR")
        self.assertIsNone(profile(card(["Flying"],r"({W/U} can be paid with either {W} or {U}.)\nFlying","BR")))

    def test_phyrexian_cost_is_not_hybrid(self):
        for color in "WUBRG":
            for n in (1,2):
                script=card(["Flying"],f"({{{color}/P}} can be paid with either {{{color}}} or 2 life.)"+r"\nFlying","2"+(" "+color+"P")*n)
                spec=profile(script)
                self.assertEqual(spec["phyrexian"],n)
                self.assertIn(CASES["phyrexian"],spec["requires"])
                self.assertNotIn(CASES["hybrid"],spec["requires"])
                for bad in (script.replace("2 life","1 life"),script+" and draw a card",script.replace("Flying","Prowess")):
                    self.assertIsNone(profile(bad))

    def test_grave_costs_and_combinations(self):
        for key, text in (("Scavenge:0","Scavenge {0}"), ("Unearth:1 U B","Unearth {1}{U}{B}")):
            script=card(["Flying",key],r"Flying\n"+text)
            spec=profile(script)
            self.assertEqual(spec["graveAbility"],key)
            self.assertIn(CASES["grave"],spec["requires"])
            for bad in (script.replace(key,key+" U"),script.replace(key,key+":2"),
                        script.replace("Flying","Unearth:R"),script+r"\nDraw a card."):
                self.assertIsNone(profile(bad))

    def test_combat_trigger_parameters_and_guards(self):
        for key in ("Training","Dethrone","Melee","Battle cry","Afflict:3"):
            script=card(["Flying",key],r"Flying\n"+key.replace(":"," "))
            spec=profile(script)
            self.assertEqual(spec["combatTrigger"],key)
            self.assertIn(CASES["combat_trigger"],spec["requires"])
            self.assertIsNone(profile(script.replace("K:"+key,"K:"+key+":2")))
            self.assertIsNone(profile(script.replace("Flying","Defender")))
            self.assertIsNone(profile(script+r"\nDraw a card."))
        pair=profile(card(["Prowess","Afflict:2"],r"Prowess\nAfflict 2"))
        self.assertEqual(set(pair["triggerTexts"]),{"PROWESS","AFFLICT"})
        self.assertIn("2点",pair["triggerTexts"]["AFFLICT"])
        self.assertIsNone(profile(card(["Melee","Training"],"Melee, training")))

    def test_block_requirements_preserve_scope(self):
        for key,text,kind in [
            ("CARDNAME must be blocked if able.","This creature must be blocked if able.","one"),
            ("All creatures able to block CARDNAME do so.","All creatures able to block this creature do so.","all"),
            ("MustBeBlockedByAll:Creature.withFlying","All creatures with flying able to block this creature do so.","flyers")]:
            script=card(["Haste",key],r"Haste\n"+text)
            spec=profile(script)
            self.assertEqual(spec["blockRequirement"],kind)
            self.assertIn(CASES["blocking"],spec["requires"])
            self.assertIsNone(profile(script.replace(text,"This creature can't block.")))
            self.assertIsNone(profile(script.replace("Haste","Defender")))
            self.assertIsNone(profile(script.replace("Haste","Menace")))
            self.assertIsNone(profile(script.replace("Haste","Flying")))
