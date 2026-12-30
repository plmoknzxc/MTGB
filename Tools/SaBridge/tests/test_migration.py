"""Regression boundaries for the SA inventory and its evidence."""
from pathlib import Path
import json
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from migration import (changes, check_plan, collect_cases, digest, encode, features, inventory,
                       missing_mechanic_cases, read_snapshot, snapshot, tables)
from catalog import land_entry_script, safe_mana


class MigrationTests(unittest.TestCase):
    def test_self_pump_tracks_actual_trigger_paths(self):
        script = ("T:Mode$ ChangesZone | Execute$ Enter\n"
                  "SVar:Enter:DB$ Draw | NumCards$ 1\n"
                  "A:AB$ Charm | Choices$ Start,Other\n"
                  "SVar:Start:DB$ PutCounter | SubAbility$ Bonus\n"
                  "SVar:Bonus:DB$ Pump | Defined$ Self | KW$ Flying")
        label = "effect:TemporarySelfTrigger"
        self.assertNotIn(label, features(script))
        self.assertIn(label, features(script.replace("Execute$ Enter", "Execute$ Start")))
        self.assertIn(label, features(script.replace("Execute$ Enter", "Execute$ Bonus")))
        self.assertIn(label, features(script + " | SubAbility$ Start"))

    def test_named_creature_token_without_pt_in_key(self):
        from flashback_spells import MAKERS
        for maker in MAKERS.values():
            script = "A:SP$ Token | TokenAmount$ 2 | TokenScript$ " + maker["key"]
            self.assertIn("effect:CreatureToken", features(script))
        self.assertNotIn("effect:CreatureToken", features("A:SP$ Token | TokenScript$ unknown"))
        from pipeline import preview_mechanic_cases
        name = "Recursive Recruitment"
        old = dict(name=name, status="candidate", features=[], cases=[])
        scripts = {name:["A:SP$ Token | TokenAmount$ 2 | TokenScript$ cadet"]}
        result, = preview_mechanic_cases([old], {name}, scripts)
        self.assertEqual(result["case"], "catalog_tokens::every_token_source")
        self.assertEqual(old["features"], [])


    def test_preflight_lists_dedicated_tests_without_changing_eligibility(self):
        from pipeline import preview_mechanic_cases
        cards = [dict(name=n, status="candidate", features=[tag], cases=[]) for n, tag in (
            ("Howling Gale", "effect:FixedMassDamage"), ("Sacred Fire", "effect:RemovalLife"),
            ("Auron's Inspiration", "A:SP:PumpAll"), ("Excluded", "A:SP:PumpAll"))]
        original = encode(cards)
        proposed = preview_mechanic_cases(cards, {c["name"] for c in cards[:3]})
        self.assertEqual({r["name"]:r["case"] for r in proposed}, {
            "Howling Gale": "catalog_spells::cast_and_resolve_every_fixed_spell",
            "Sacred Fire": "catalog_removal::removal_checks_each_legal_and_illegal_target",
            "Auron's Inspiration": "catalog_pump::groups_lock_on_resolution_and_expire",
        })
        self.assertEqual(encode(cards), original)
        self.assertEqual(list(missing_mechanic_cases(cards)), [])
        self.assertFalse(preview_mechanic_cases(cards, set()))

    def test_creature_tokens_with_variable_stats_require_effect_evidence(self):
        for token in ("g_x_x_ooze", "g_1_1_saproling", "b_x_x_zombie_horror"):
            script = f"A:AB$ Token | TokenScript$ {token} | TokenPower$ X | TokenToughness$ X"
            tags = features(script)
            self.assertIn("effect:CreatureToken", tags)
            card = dict(status="active", name="Ooze Garden", features=tags,
                        cases=["catalog_modular::event_and_effects"])
            self.assertTrue(list(missing_mechanic_cases([card])))
            card["cases"].append("catalog_tokens::every_token_source")
            self.assertFalse(list(missing_mechanic_cases([card])))
        self.assertNotIn("effect:CreatureToken", features("A:AB$ Token | TokenScript$ c_land_forest"))

    def test_land_entry_compares_the_full_rule_and_requires_specific_evidence(self):
        for trigger, rule, case, adapted in [
            ("ConditionPresent$ Player.lifeLE13 | ConditionCompare$ EQ0",
             "This land enters tapped unless a player has 13 or less life.",
             "state_at_land_entry", "PlayerCountPlayers$LowestLifeTotal"),
            ("ConditionPresent$ Planeswalker.YouCtrl | ConditionCompare$ EQ0",
             "This land enters tapped unless you control a planeswalker.",
             "state_at_land_entry", "Planeswalker.YouCtrl"),
            ("UnlessCost$ Reveal<1/Plains;Island/Plains or Island card> | UnlessPayer$ You",
             "As this land enters, you may reveal a Plains or Island card from your hand. If you don't, this land enters tapped.",
             "reveal_hand_on_entry", "Reveal<1/Plains,Island/"),
        ]:
            script = f"""Name:Example
ManaCost:no cost
Types:Land
R:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ LandTapped | ReplacementResult$ Updated | Description$ {rule}
SVar:LandTapped:DB$ Tap | Defined$ Self | ETB$ True | {trigger}
A:AB$ Mana | Cost$ T | Produced$ Combo W U | SpellDescription$ Add {{W}} or {{U}}.
Oracle:{rule}\\n{{T}}: Add {{W}} or {{U}}."""
            with self.subTest(trigger=trigger):
                self.assertTrue(safe_mana(script.splitlines()))
                self.assertIn(adapted, land_entry_script(script))
                row = dict(name="Example", status="active", features=features(script),
                           cases=["catalog_lands::every_source_enters_and_produces_exact_printed_mana"])
                missing, = missing_mechanic_cases([row])
                self.assertEqual(missing["case"], "catalog_lands::" + case)
                for old, new in [("LE13", "LE12"), ("YouCtrl", "OppCtrl"), ("EQ0","GE1"),
                                 ("Plains;Island","Plains;Mountain"), ("Payer$ You","Payer$ Opponent"),
                                 ("Reveal<1", "Reveal<2"), (rule, rule + " Draw a card.")]:
                    if old in script:
                        changed = script.replace(old, new)
                        self.assertFalse(safe_mana(changed.splitlines()))
                        self.assertEqual(land_entry_script(changed), changed)

    def test_choosing_a_permanent_requires_specific_payment_evidence(self):
        script = "A:AB$ GainLife | Cost$ 1 Sac<1/Permanent> | LifeAmount$ 1"
        row = dict(name="Example", status="active", features=features(script),
                   cases=["catalog_simple_activations::every_fixed_activation_has_the_printed_cost_targets_and_effect"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_sacrifice::choose_one_permanent_and_pay_before_resolution")
        for other in (script.replace("Permanent", "CARDNAME"), script.replace("A:AB", "A:SP")):
            self.assertNotIn("cost:ChooseSacrifice", features(other))

    def test_block_restrictions_need_directional_checks(self):
        row = dict(name="Example", status="active", features=["type:Creature", "S:Mode:CantBlockBy"],
                   cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing, = missing_mechanic_cases([row])
        self.assertEqual(missing["case"], "catalog_evasion::printed_block_limits_apply_in_the_right_direction")

    def test_mana_or_combat_does_not_prove_a_draw_ability(self):
        card = dict(name="Example", status="active", features=["A:AB:Mana", "A:AB:Draw"],
                    cases=["catalog_lands::every_source_enters_and_produces_exact_printed_mana"])
        self.assertEqual([row["features"] for row in missing_mechanic_cases([card])], [["A:AB:Draw"]])
        card["cases"].append("catalog_utility::mana_source_cannot_fund_its_own_tap_and_sacrifice")
        self.assertEqual(list(missing_mechanic_cases([card])), [])
        card["features"].append("A:AB:NewAbility")
        self.assertEqual(next(missing_mechanic_cases([card]))["require_one_of"], ())

    def test_a_combat_case_cannot_cover_cycling_or_hexproof(self):
        card = dict(name="Striped Riverwinder", status="active",
                    features=["type:Creature", "K:Cycling", "K:Hexproof"],
                    cases=["catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])
        missing = list(missing_mechanic_cases([card, {**card, "status": "candidate"}]))
        self.assertEqual(sorted(row["features"] for row in missing), [["K:Cycling"], ["K:Hexproof"]])
        with self.assertRaisesRegex(SystemExit, "mechanic"):
            check_plan(dict(missing_mechanic_cases=missing))
        card["cases"].extend(row["case"] for row in missing)
        self.assertEqual(list(missing_mechanic_cases([card])), [])

    def test_distinct_prints_and_unmatched_do_not_disappear(self):
        good = {"A/1": "One"}
        bad = {"A/2": ("other_layout", "One"), "A/3": ("outside_batch", "Two"),
               "B/1": ("outside_search", "Three"), "B/2": ("multiple_scripts", "Four"),
               "B/3": ("outside_batch", "Five"), "B/4": ("outside_batch", "Six")}
        scripts = {n: "Types:Instant\nA:SP$ Draw" for n in ("One", "Two", "Five", "Six")}
        chinese = {"One": "壹", "Two": "贰", "Five": "伍"}
        errors = {"One": None, "Two": None, "Five": "bad", "Six": None}
        decks = {"A/2": {"Other": 5}, "A/3": {"Other": 2, "Third": 3}}
        rows = list(inventory(good, bad, scripts, chinese, errors, {}, decks))
        self.assertEqual(set(snapshot(rows)), good.keys() | bad.keys())
        self.assertEqual({r["name"]: r["status"] for r in rows}, {
            "One": "active", "Two": "candidate", "Three": "mapping_review",
            "Four": "mapping_review", "Five": "load_error", "Six": "translation_review"})
        self.assertEqual(snapshot(rows)["A/2"][:2], ("One", "other_layout"))
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(tables(rows, Path(tmp)), 1)
            line = (Path(tmp) / "groups.tsv").read_text(encoding="utf-8-sig").splitlines()[1]
            self.assertEqual(line.split("\t")[:5], ["1", "1", "2", "5", "1"])
            checklist = (Path(tmp) / "checklist.tsv").read_text(encoding="utf-8-sig")
            self.assertIn("部分印刷已接入\t壹\tOne\t1\t1\tOther", checklist)
        with self.assertRaises(ValueError):
            snapshot(rows + rows)
        with self.assertRaises(ValueError):
            list(inventory(good, {"A/1": ("other_layout", "One")}, scripts, chinese, errors, {}, decks))

    def test_multiple_mechanics_and_unrecognized_lines(self):
        tags = features("Types:Artifact Creature\nK:Flying\nK:Vigilance\nT:Mode$ ChangesZone\n"
                        "A:AB$ Draw | Cost$ T Sac<1/CARDNAME> | ValidTgts$ Player\n"
                        "SVar:Also:DB$ Mill\nOther:Rule\nOracle:Not parsed")
        self.assertTrue({"K:Flying", "K:Vigilance", "T:Mode:ChangesZone", "A:AB:Draw",
                         "SVar:DB:Mill", "cost:tap", "cost:Sac", "target:Player",
                         "type:Artifact", "type:Creature", "review:Other"} <= set(tags))

    def test_case_links_require_explicit_card_and_keep_multiple_assertions(self):
        log = "MTGB_CASE\tcombat::attack\tA\nMTGB_CASE\tcombat::attack\tA\nMTGB_CASE\tmana::tap\tA\n"
        self.assertEqual(collect_cases(log, {"A", "B"}), {"A": {"combat::attack", "mana::tap"}})
        for invalid in ("PASS all cards", "MTGB_CASE\tcombat::attack\tNo such card"):
            with self.assertRaises(ValueError):
                collect_cases(invalid, {"A"})

    def test_lost_changed_and_renamed_prints(self):
        before = {str(i): ("A", "active", "v1") for i in range(5)}
        after = dict(before)
        del after["0"]
        after.update({"1": ("B", "active", "v1"), "2": ("A", "other_layout", "v1"),
                      "3": ("A", "active", "v2"), "5": ("C", "outside_batch", "v1")})
        self.assertEqual([d["change"] for d in changes(before, after)],
                         ["removed", "renamed", "lost", "script_changed", "added"])

    def test_corrupt_baseline_fails_closed(self):
        data = encode(dict(name="A", prints={"A/1": "active"}, script_sha256="a")).encode()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            (path / "plan.json").write_text(json.dumps(dict(inventory_sha256=digest(data))))
            (path / "cards.jsonl").write_bytes(data)
            self.assertIn("A/1", read_snapshot(path))
            (path / "cards.jsonl").write_bytes(b"")
            with self.assertRaises(ValueError):
                read_snapshot(path)

    def test_gate_catches_unlinked_cards_and_dropped_printings(self):
        valid = dict(unknown_deck_keys=[], lost_cases=[], missing_cases=0, changes={"enabled": 4})
        check_plan(valid)
        for change in (dict(missing_cases=1), dict(unknown_deck_keys=["A/4"]),
                       dict(lost_cases=[("Example", "attack")]), dict(changes={"renamed": 1}),
                       dict(changes={"removed": 1}), dict(changes={"lost": 1})):
            with self.assertRaises(SystemExit):
                check_plan({**valid, **change})
