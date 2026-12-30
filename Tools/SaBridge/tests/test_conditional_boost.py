from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from conditional_boost import conditional_boost
from migration import features, missing_mechanic_cases


def creature(fields, sentence):
    return ["Name:Trial", "ManaCost:1 W", "Types:Creature Knight", "PT:1/2",
            f"S:Mode$ Continuous | Affected$ Card.Self | {fields} | Description$ {sentence}",
            "Oracle:" + sentence]


class BoostTests(unittest.TestCase):
    def test_condition_must_match_the_subject_and_timing(self):
        for condition, sentence in [
            ("Condition$ PlayerTurn", "During your turn, this creature has flying."),
            ("Condition$ NotPlayerTurn", "During turns other than yours, this creature has flying."),
            ("IsPresent$ Card.Self+equipped", "As long as this creature is equipped, it has flying."),
            ("IsPresent$ Card.Self+enchanted", "This creature has flying as long as it's enchanted."),
            ("IsPresent$ Card.Self+counters_GE1_P1P1",
             "This creature has flying as long as it has a +1/+1 counter on it."),
        ]:
            with self.subTest(condition=condition):
                fields = "AddKeyword$ Flying | " + condition
                self.assertTrue(conditional_boost(creature(fields, sentence)))
                self.assertFalse(conditional_boost(creature(fields + " | CheckSVar$ X", sentence)))
                self.assertFalse(conditional_boost(creature(fields, sentence.replace("flying", "haste"))))
                self.assertFalse(conditional_boost(creature(fields.replace("Card.Self", "Creature.Other")
                    .replace("PlayerTurn", "PlayerTurn2"), sentence)))
                if condition.startswith("IsPresent"):
                    target = condition.split("$ ")[1]
                    for both in (True, False):
                        test = creature(fields if both else "AddKeyword$ Flying", sentence)
                        test[4] = test[4].replace("Affected$ Card.Self", "Affected$ " + target)
                        self.assertEqual(conditional_boost(test), not both)
                        self.assertIn("effect:ConditionalSelf", features(test[4]))

    def test_other_and_controller_are_not_interchangeable(self):
        for subject, noun in [
            ("Artifact.Other+YouCtrl", "another artifact"),
            ("Creature.White+Other+YouCtrl", "another white creature"),
            ("Creature.White+YouCtrl+Other", "another white creature"),
            ("Wolf.Other+YouCtrl,Werewolf.Other+YouCtrl", "another Wolf or Werewolf"),
        ]:
            rule = f"This creature gets +2/+0 as long as you control {noun}."
            with self.subTest(subject=subject):
                def matches(key):
                    return conditional_boost(creature("AddPower$ 2 | IsPresent$ " + key, rule))
                self.assertTrue(matches(subject))
                self.assertFalse(matches(subject.replace("YouCtrl", "OppCtrl")))
                self.assertFalse(matches(subject.replace("Other", "YouCtrl")))
                self.assertFalse(matches(subject.replace("Other+", "").replace("+Other", "")))

    def test_require_complete_condition_effect_and_oracle(self):
        fields = "AddPower$ 1 | AddKeyword$ Flying | IsPresent$ Artifact.YouCtrl | PresentCompare$ GE3"
        rule = "Metalcraft — As long as you control three or more artifacts, this creature gets +1/+0 and has flying."
        script = creature(fields, rule)
        self.assertTrue(conditional_boost(script))
        for before, after in [
            ("GE3", "GE2"), ("GE3", "GE3 | Condition$ Metalcraft"), ("GE3", "GE3 | Hidden$ True"),
            ("Flying", "Flying & Reach"), ("Flying", "Flying | AddKeyword$ Flying"),
            ("Card.Self", "Creature.YouCtrl"), ("Power$ 1", "Power$ X"), ("YouCtrl", "OppCtrl"),
            ("ManaCost:1", "ManaCost:X"), ("PT:1/2", "PT:*/2"), ("Oracle:", "Oracle:Flash\\n"),
        ]:
            with self.subTest(change=after):
                self.assertFalse(conditional_boost([line.replace(before, after) for line in script]))

    def test_count_reference_and_threshold(self):
        rule = "This creature gets +10/+10 as long as you control ten or more lands."
        script = creature("AddPower$ 10 | AddToughness$ 10 | CheckSVar$ X | SVarCompare$ GE10", rule)
        script.insert(-1, "SVar:X:Count$Valid Land.YouCtrl")
        self.assertTrue(conditional_boost(script))
        for old,new in [("SVar:X:", "SVar:Y:"),("GE10","GE8"),("YouCtrl","OppCtrl"),
                        ("GE10","GE10 | IsPresent$ Land.YouCtrl"), ("Valid Land","Valid Artifact")]:
            self.assertFalse(conditional_boost([line.replace(old,new) for line in script]))

    def test_paired_presence_requires_both_clauses(self):
        first = creature("AddPower$ 1 | IsPresent$ Mountain.YouCtrl",
                         "This creature gets +1/+0 as long as you control a Mountain.")
        second = creature("AddKeyword$ Flying | IsPresent$ Plains.YouCtrl",
                          "This creature has flying as long as you control a Plains.")
        script = first[:-1] + [second[4], first[-1] + "\\n" + second[-1][7:]]
        self.assertTrue(conditional_boost(script))
        self.assertFalse(conditional_boost(script[:-1] + [first[-1]]))
        self.assertFalse(conditional_boost(script[:4] + [second[4],first[4],script[-1]]))
        for i in (4,5):
            changed = list(script)
            changed[i] = changed[i].replace("YouCtrl","OppCtrl")
            self.assertFalse(conditional_boost(changed))

    def test_combat_does_not_imply_active_condition_test(self):
        row = dict(name="Trial", status="active",
                   features=features("S:Mode$ Continuous | Affected$ Card.Self | Condition$ Threshold"),
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        gap, = missing_mechanic_cases([row])
        self.assertEqual(gap["case"], "catalog_conditional_boost::printed_conditions")
