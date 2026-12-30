"""Keep the signed-off entry fixtures separate from generated-only cards."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import entry_profiles
from migration import missing_mechanic_cases


class EntryProfiles(unittest.TestCase):
    def test_spell_costs_are_separate_from_wave_costs(self):
        import cost_profiles, wave_profiles
        rows = cost_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(4500, 4545)))
        self.assertTrue(rows.keys().isdisjoint(wave_profiles.cases()))
        self.assertTrue(all(r["lane"] == "spell_cost" for r in rows.values()))
        self.assertTrue(any(r["lane"] == "cost" for r in wave_profiles.cases().values()))
        with self.assertRaisesRegex(ValueError, "Changed entry script"):
            entry_profiles.profile("Name:Pearl Medallion\nManaCost:1")

    def test_blessing_dependent_mana_loss(self):
        from catalog import mana_metadata
        modes = ["A:AB$ Mana | Cost$ T | Produced$ C",
                 "A:AB$ Mana | Cost$ T | Produced$ Combo G U R | SubAbility$ DBLose",
                 "SVar:DBLose:DB$ LoseLife | Defined$ You | LifeAmount$ 1 | ConditionCheckSVar$ B | ConditionSVarCompare$ EQ0",
                 "SVar:B:Count$Blessing.1.0"]
        self.assertEqual(mana_metadata(modes), ("None", "Some(ManaRisk::LoseUnlessBlessed { ability: 1 })"))

    def test_mana_side_effects_are_not_damage(self):
        from catalog import mana_metadata
        action = "A:AB$ Mana | Cost$ T | Produced$ R | SubAbility$ Extra"
        for effect in ("PutCounter | Defined$ Self | CounterType$ CHARGE | CounterNum$ 1",
                       "DelayedTrigger | Mode$ Phase | Phase$ End of Turn | RememberObjects$ Self | Execute$ DBControl | TriggerDescription$ Transfer"):
            self.assertEqual(mana_metadata([action, "SVar:Extra:DB$ " + effect]), ("None", "None"))
        self.assertIn("amount: 1", mana_metadata([action, "SVar:Extra:DB$ DealDamage | NumDmg$ 1"])[1])

    def test_mesa_identity_and_scope(self):
        import mesa_profiles
        rows = mesa_profiles.cases()
        self.assertTrue(all(26442 <= r["seq"] < 28572 for r in rows.values()))
        self.check_bound_evidence(rows, mesa_profiles.CASE)

    def test_spire_identity_and_scope(self):
        import spire_profiles
        rows = spire_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(30567, 32685)))
        self.check_bound_evidence(rows, spire_profiles.CASE)

    def test_peak_identity_and_scope(self):
        import peak_profiles
        rows = peak_profiles.cases()
        self.assertTrue(all(28572 <= r["seq"] < 30567 for r in rows.values()))
        self.check_bound_evidence(rows, peak_profiles.CASE)

    def test_mana_counter_and_conditional_effects(self):
        from catalog import mana_metadata
        action = "A:AB$ Mana | Cost$ T | Produced$ Any | SubAbility$ Extra"
        for effect in ("PutCounter | Defined$ Self | CounterType$ DEPLETION | CounterNum$ 1",
                       "PutCounter | Defined$ Self | CounterType$ CHARGE | CounterNum$ 2",
                       "GainLife | Defined$ You | LifeAmount$ 1 | ConditionPresent$ God.YouCtrl",
                       "Sacrifice | Defined$ Self | ConditionCheckSVar$ X | ConditionSVarCompare$ EQ0"):
            self.assertEqual(mana_metadata([action, "SVar:Extra:DB$ " + effect]), ("None", "None"))

    def test_field_identity_and_scope(self):
        import field_profiles
        rows = field_profiles.cases()
        self.assertTrue(all(25101 <= r["seq"] < 26442 for r in rows.values()))
        self.check_bound_evidence(rows, field_profiles.CASE)

    def test_vale_identity_and_scope(self):
        import vale_profiles
        rows = vale_profiles.cases()
        self.assertTrue(all(24012 <= r["seq"] < 25101 for r in rows.values()))
        self.check_bound_evidence(rows, vale_profiles.CASE)

    def test_ridge_identity_and_scope(self):
        import ridge_profiles
        rows = ridge_profiles.cases()
        self.assertTrue(all(22923 <= r["seq"] < 24012 for r in rows.values()))
        self.check_bound_evidence(rows, ridge_profiles.CASE)

    def test_alpine_identity_and_scope(self):
        import alpine_profiles
        rows = alpine_profiles.cases()
        self.assertTrue(all(21834 <= r["seq"] < 22923 for r in rows.values()))
        self.check_bound_evidence(rows, alpine_profiles.CASE)

    def test_summit_identity_and_scope(self):
        import summit_profiles
        rows = summit_profiles.cases()
        self.assertTrue(all(20745 <= r["seq"] < 21834 for r in rows.values()))
        self.check_bound_evidence(rows, summit_profiles.CASE)

    def test_horizon_identity_and_scope(self):
        import horizon_profiles
        rows = horizon_profiles.cases()
        self.assertTrue(all(17820 <= r["seq"] < 20745 for r in rows.values()))
        self.check_bound_evidence(rows, horizon_profiles.CASE)

    def test_zenith_identity_and_scope(self):
        import zenith_profiles
        rows = zenith_profiles.cases()
        self.assertTrue(all(14895 <= r["seq"] < 17820 for r in rows.values()))
        self.check_bound_evidence(rows, zenith_profiles.CASE)

    def test_aurora_identity_and_scope(self):
        import aurora_profiles
        rows = aurora_profiles.cases()
        self.assertTrue(all(14376 <= r["seq"] < 14895 for r in rows.values()))
        self.check_bound_evidence(rows, aurora_profiles.CASE)

    def test_dawn_identity_and_scope(self):
        from collections import Counter
        import dawn_profiles
        rows = dawn_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(14153, 14376)))
        self.assertEqual(Counter(r["lane"] for r in rows.values()),
                         {"active": 20, "trigger": 50, "spell": 153})
        self.check_bound_evidence(rows, dawn_profiles.CASE)

    def test_lunar_identity_and_scope(self):
        import lunar_profiles
        rows = lunar_profiles.cases()
        self.assertTrue(all(12680 <= r["seq"] < 14153 for r in rows.values()))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, lunar_profiles.CASE)

    def test_solar_identity_and_scope(self):
        import solar_profiles
        rows = solar_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(12041, 12680)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, solar_profiles.CASE)

    def test_orbit_identity_and_scope(self):
        import orbit_profiles
        rows = orbit_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(11198, 12041)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, orbit_profiles.CASE)

    def test_pulse_identity_and_scope(self):
        import pulse_profiles
        rows = pulse_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(10698, 11198)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, pulse_profiles.CASE)

    def test_nova_identity_and_scope(self):
        import nova_profiles
        rows = nova_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(8950, 10698)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "arrival", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, nova_profiles.CASE)

    def test_delta_identity_and_scope(self):
        import delta_profiles
        rows = delta_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(7500, 8950)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "arrival", "trigger", "static", "spell", "response"})
        self.check_bound_evidence(rows, delta_profiles.CASE)

    def test_river_identity_and_scope(self):
        import river_profiles
        rows = river_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(7000, 7500)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "arrival", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, river_profiles.CASE)

    def test_brook_identity_and_scope(self):
        import brook_profiles
        rows = brook_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(6500, 7000)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "arrival", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, brook_profiles.CASE)

    def test_tide_identity_and_scope(self):
        import tide_profiles
        rows = tide_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(6000, 6500)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "arrival", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, tide_profiles.CASE)

    def test_crest_identity_and_scope(self):
        import crest_profiles
        rows = crest_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(5000, 5500)))
        self.assertEqual({r["lane"] for r in rows.values()}, {"active", "arrival", "trigger", "static", "spell"})
        self.check_bound_evidence(rows, crest_profiles.CASE)

    def test_leap_identity_and_scope(self):
        import leap_profiles
        rows = leap_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(4000, 4500)))
        self.check_bound_evidence(rows, leap_profiles.CASE)

    def test_stride_identity_and_scope(self):
        import stride_profiles
        rows = stride_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(3500, 4000)))
        self.check_bound_evidence(rows, stride_profiles.CASE)

    def test_surge_identity_and_scope(self):
        import surge_profiles
        rows = surge_profiles.cases()
        self.assertEqual([r["seq"] for r in rows.values()], list(range(3000, 3500)))
        for row in rows.values():
            if "K:Crew" in row.get("verified_features", ()):
                card = dict(name=row["name"], status="active", script_sha256=row["script_sha256"],
                            features=["K:Crew"], cases=[surge_profiles.CASE])
                self.assertFalse(list(missing_mechanic_cases([card])))
                for changes in (dict(cases=[]), dict(script_sha256="changed"), dict(features=["type:Creature"])):
                    self.assertTrue(list(missing_mechanic_cases([{**card, **changes}])))


    def test_wave_evidence_is_bound_to_individual_scenarios(self):
        import wave_profiles
        rows = wave_profiles.cases()
        self.assertEqual(len(rows), 462)
        self.check_bound_evidence(rows, wave_profiles.CASE)

    def test_burst_evidence_is_bound_to_individual_scenarios(self):
        import burst_profiles
        rows = burst_profiles.cases()
        self.assertEqual(len(rows), 498)
        self.assertEqual({r["seq"] for r in rows.values()}, set(range(2000, 2500)) - {2085, 2312})
        self.assertFalse({"First Family", "Selective Memory"}.intersection(rows))
        self.check_bound_evidence(rows, burst_profiles.CASE)

    def test_recovery_completes_the_original_cohort(self):
        import burst_profiles
        previous, recovered = burst_profiles.cases(), burst_profiles.recovered()
        self.assertEqual({n: r["seq"] for n, r in recovered.items()},
                         {"Selective Memory": 2085, "First Family": 2312})
        self.assertEqual({r["seq"] for r in (previous | recovered).values()}, set(range(2000, 2500)))
        self.assertNotEqual(burst_profiles.CASE, burst_profiles.RECOVERY_CASE)
        for name in recovered:
            with self.assertRaisesRegex(ValueError, "Changed entry script"):
                entry_profiles.profile("Name:" + name + "\nBogus")

    def check_bound_evidence(self, rows, case):
        self.assertEqual(len({r["seq"] for r in rows.values()}), len(rows))
        for name, row in rows.items():
            tags = row.get("verified_features", [])
            if not tags:
                continue
            card = dict(name=name, status="active", script_sha256=row["script_sha256"],
                        features=tags, cases=[case])
            def missing(**changes):
                return list(missing_mechanic_cases([{**card, **changes}]))
            with self.subTest(card=name):
                self.assertFalse(missing())
                self.assertTrue(missing(script_sha256="changed"))
                self.assertTrue(missing(cases=[]))
                self.assertTrue(missing(name="Unknown"))
                untested = next(t for t in ("type:Creature", "K:Crew", "S:Mode:CantBlockBy") if t not in tags)
                self.assertTrue(missing(features=[untested]))

    def test_exact_cohort(self):
        cases = entry_profiles.cases()
        self.assertEqual(len(cases), 500)
        self.assertEqual(len({row["key"] for row in cases.values()}), len(cases))
        self.assertEqual({row["seq"] for row in cases.values()}, set(range(1, 501)))
        sources = entry_profiles.templates()["sources"]
        import wave_profiles
        import burst_profiles, surge_profiles, stride_profiles, leap_profiles, crest_profiles, tide_profiles, brook_profiles, river_profiles, delta_profiles, nova_profiles, pulse_profiles, orbit_profiles, solar_profiles, lunar_profiles, dawn_profiles, aurora_profiles, zenith_profiles, horizon_profiles, summit_profiles, alpine_profiles, ridge_profiles, vale_profiles, field_profiles, mesa_profiles, peak_profiles, spire_profiles
        # Spellbook results may have token dependencies of their own. They
        # must be signed generated cards, never admitted by the parent test.
        derived = {json.loads(line)["name"] for line in
                   (entry_profiles.HERE / "entry_generated.jsonl").read_text(encoding="utf8").splitlines()}
        self.assertEqual({n: sources[n] for n in derived if n in sources}, {
            "Bladehold War-Whip": ["r_2_2_rebel"],
            "Quartzwood Crasher": ["g_x_x_dinosaur_beast_trample"],
            "Divine Visitation": ["w_4_4_angel_flying_vigilance"],
            "Citizen's Crowbar": ["gw_1_1_citizen"],
            "Fishing Pole": ["u_1_1_fish"],
            "Gilded Goose": ["c_a_food_sac"],
            "Heron-Blessed Geist": ["w_1_1_spirit_flying"],
            "Krovod Haunch": ["w_1_1_dog"],
            "Eiganjo Uprising": ["w_2_2_samurai_vigilance"],
        })
        # A specialized permanent is the token source, not the front face.
        self.assertIn("Klement, Novice Acolyte", field_profiles.cases())
        self.assertEqual({name: keys for name, keys in sources.items()
                          if name.startswith("Klement, ")}, {
            "Klement, Death Acolyte": ["b_2_2_zombie"],
            "Klement, Nature Acolyte": ["g_4_4_ox"],
        })
        derived.update(("Klement, Death Acolyte", "Klement, Nature Acolyte"))
        self.assertIn("Alora, Rogue Companion", mesa_profiles.cases())
        self.assertEqual(sources["Alora, Cheerful Mastermind"], ["w_1_1_soldier"])
        self.assertEqual(sources["Alora, Cheerful Swashbuckler"], ["c_a_treasure_sac"])
        derived.update(("Alora, Cheerful Mastermind", "Alora, Cheerful Swashbuckler"))
        import atlas_profiles
        atlas_sources = set(sources).intersection(atlas_profiles.cases())
        self.assertEqual(len(atlas_sources), 113)
        import terra_profiles
        terra_sources = set(sources).intersection(terra_profiles.cases())
        self.assertEqual(len(terra_sources), 159)
        for name in terra_sources:
            self.assertTrue(sources[name], name)
            self.assertEqual(len(set(sources[name])), len(sources[name]), name)
        import mosaic_profiles
        mosaic_sources = set(sources).intersection(mosaic_profiles.cases())
        self.assertEqual(len(mosaic_sources), 52)
        self.assertEqual(sources["Fisher's Talent"], ["u_1_1_fish", "u_3_3_shark", "u_8_8_octopus"])
        for name in mosaic_sources:
            self.assertTrue(sources[name], name)
            self.assertEqual(len(set(sources[name])), len(sources[name]), name)
        import eclipse_profiles
        eclipse_sources = set(sources).intersection(eclipse_profiles.cases())
        self.assertEqual(len(eclipse_sources), 76)
        for name in eclipse_sources:
            self.assertTrue(sources[name], name)
            self.assertEqual(len(set(sources[name])), len(sources[name]), name)
        import alchemy_profiles
        alchemy_sources = set(sources).intersection(alchemy_profiles.cases())
        for name in alchemy_sources:
            self.assertTrue(sources[name], name)
            self.assertEqual(len(set(sources[name])), len(sources[name]), name)
        import merge_profiles
        merge_sources = set(sources).intersection(merge_profiles.cases())
        self.assertEqual(len(merge_sources), 11)
        for name in merge_sources:
            self.assertTrue(sources[name], name)
            self.assertEqual(len(set(sources[name])), len(sources[name]), name)
        import aligned_profiles
        aligned_sources = set(sources).intersection(aligned_profiles.cases())
        for name in aligned_sources:
            self.assertTrue(sources[name], name)
            self.assertEqual(len(set(sources[name])), len(sources[name]), name)
        self.assertFalse(set(sources) - aligned_sources - merge_sources - alchemy_sources - eclipse_sources - mosaic_sources - terra_sources - atlas_sources - derived - set(cases) - set(entry_profiles.triggers()) - set(wave_profiles.cases()) - set(burst_profiles.cases()) - set(surge_profiles.cases()) - set(stride_profiles.cases()) - set(leap_profiles.cases()) - set(crest_profiles.cases()) - set(tide_profiles.cases()) - set(brook_profiles.cases()) - set(river_profiles.cases()) - set(delta_profiles.cases()) - set(nova_profiles.cases()) - set(pulse_profiles.cases()) - set(orbit_profiles.cases()) - set(solar_profiles.cases()) - set(lunar_profiles.cases()) - set(dawn_profiles.cases()) - set(aurora_profiles.cases()) - set(zenith_profiles.cases()) - set(horizon_profiles.cases()) - set(summit_profiles.cases()) - set(alpine_profiles.cases()) - set(ridge_profiles.cases()) - set(vale_profiles.cases()) - set(field_profiles.cases()) - set(mesa_profiles.cases()) - set(peak_profiles.cases()) - set(spire_profiles.cases()))
        for keys in sources.values():
            self.assertFalse(set(keys) - set(entry_profiles.templates()["templates"]))
        generated = (entry_profiles.HERE / "entry_generated.jsonl").read_text(encoding="utf8")
        self.assertFalse({json.loads(line)["name"] for line in generated.splitlines()} & cases.keys())

    def test_script_drift_rejected(self):
        with self.assertRaisesRegex(ValueError, "Changed entry script"):
            entry_profiles.profile("Name:Glowspore Shaman\nBogus")

    def test_trigger_evidence_requires_matching_script_event_and_suite(self):
        rows = entry_profiles.triggers()
        self.assertEqual(len({r["key"] for r in rows.values()}), len(rows))
        self.assertEqual(len({r["seq"] for r in rows.values()}), len(rows))
        for row in rows.values():
            with self.subTest(card=row["name"]):
                card = dict(name=row["name"], status="active", script_sha256=row["script_sha256"],
                            features=["T:Mode:Attacks"], cases=[entry_profiles.TRIGGER])
                def missing(**changes):
                    return list(missing_mechanic_cases([{**card, **changes}]))
                self.assertEqual(bool(missing()), row["event"] != "attack")
                self.assertTrue(missing(cases=[entry_profiles.CASE]))
                self.assertTrue(missing(script_sha256="changed"))
                self.assertTrue(missing(features=["T:Mode:Attacks", "type:Creature"]))

    def test_evidence_only_covers_frozen_script_and_entry(self):
        row = entry_profiles.cases()["Gavony Silversmith"]
        card = dict(name=row["name"], status="active", script_sha256=row["script_sha256"],
                    features=["effect:TargetedCounter"], cases=[entry_profiles.CASE])
        def missing(**changes):
            return list(missing_mechanic_cases([{**card, **changes}]))
        self.assertEqual(missing(), [])
        self.assertTrue(missing(cases=[]))
        self.assertTrue(missing(script_sha256="changed"))
        self.assertTrue(missing(name="Unknown"))
        self.assertTrue(missing(features=["type:Creature"]))
