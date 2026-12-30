import unittest

from migration import features, missing_mechanic_cases
from replay_limited import Driver


class RochesterRegression(unittest.TestCase):
    def test_return_and_gain_does_not_replace_removal_evidence(self):
        for origin, destination, tag, expected in [
            ("Graveyard", "Battlefield", "effect:ReanimateLife", "catalog_modular::event_and_effects"),
            ("Battlefield", "Exile", "effect:RemovalLife", "catalog_removal::removal_checks_each_legal_and_illegal_target"),
        ]:
            with self.subTest(origin=origin):
                script = (f"Name:Trial\nManaCost:4 W\nTypes:Sorcery\nA:SP$ ChangeZone | ValidTgts$ Creature | "
                          f"Origin$ {origin} | Destination$ {destination} | SubAbility$ DBGain | SpellDescription$ Test\n"
                          "SVar:DBGain:DB$ GainLife | LifeAmount$ 3")
                row = dict(name="Trial", status="active", features=features(script), cases=[])
                gap, = missing_mechanic_cases([row])
                self.assertEqual((gap["features"], gap["case"]), ([tag], expected))
                row["cases"].append(expected)
                self.assertEqual(list(missing_mechanic_cases([row])), [])

    def test_lone_blocker_can_be_withdrawn(self):
        driver = Driver()
        req = {"kind": "InputBlock"}
        for keys, expected in [
            (["block:160:150", "ok"], "block:160:150"),
            (["block:160:150", "block-remove:160"], "block-remove:160"),
            (["block:160:150", "ok"], "ok"),
        ]:
            req["options"] = [{"id": k} for k in keys]
            self.assertEqual(driver.select(req, {"turn": 8}), expected)

    def test_submit_trigger_order_instead_of_clicking_a_tile(self):
        req = {"kind": "OrderAbilities", "options": [{"id": k} for k in ("order:1", "order:2", "submit-order")]}
        self.assertEqual(Driver().select(req, {"turn": 19}), "submit-order")
