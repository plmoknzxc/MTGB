from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from auto_family import profile
from pipeline import verify_delta, check_worker, install

SCRIPT = """Name:Trial
ManaCost:2 G
Types:Creature Elf
PT:2/3
K:Reach
K:Toxic:2
Oracle:Reach, toxic 2"""


class PipelineTest(unittest.TestCase):
    def test_rule_boundaries(self):
        self.assertEqual(profile(SCRIPT), ("Toxic", "", ["Reach", "Toxic"]))
        for other in (SCRIPT+" and another effect", SCRIPT.replace("toxic 2","toxic 3"),
                      SCRIPT.replace("K:Reach","K:Reach\nK:Persist").replace("Reach,","Reach, persist,"),
                      SCRIPT.replace("K:Reach","T:Mode$ Attack\nK:Reach"),
                      SCRIPT.replace("K:Reach","K:Reach\nK:Reach"), SCRIPT.replace("Toxic:2","Toxic:0")):
            self.assertIsNone(profile(other), other)

    def test_missing_case_or_changed_print(self):
        old = [dict(name="Trial", status="candidate", script_sha256="sha", prints={"X/1":"outside_batch"}, cases=[])]
        new = [dict(old[0], status="active", prints={"X/1":"active"},
                    cases=["catalog_auto::paired_keyword_effects",
                           "catalog_combat::every_admitted_creature_attacks_and_checks_evasion"])]
        trial = dict(cards={"Trial":"sha"})
        self.assertEqual(verify_delta(old,new,trial),{"X/1":"Trial"})
        for change in (dict(cases=new[0]["cases"][1:]),dict(script_sha256="wrong"),
                       dict(prints={"X/2":"active"}),dict(status="candidate")):
            with self.assertRaises(ValueError):
                verify_delta(old,[dict(new[0],**change)],trial)

    def test_continuous_effect_needs_matching_scope_and_combat(self):
        baseline = dict(name="Trial", status="candidate", script_sha256="sha",
                        prints={"X/1":"outside_batch"}, cases=[])
        active = dict(baseline, status="active", prints={"X/1":"active"})
        personal = "catalog_conditional_boost::printed_conditions"
        group = "catalog_anthem::continuous_scope_and_source_removal"
        combat = "catalog_combat::every_admitted_creature_attacks_and_checks_evasion"
        for scope, creature, needed, unrelated in [
                ("self", True, personal, group), ("own", True, group, personal),
                ("all", False, group, personal), ("enemy", False, group, personal)]:
            spec = dict(kind="StaticScope", scope=scope, creature=creature)
            trial = dict(cards={"Trial":"sha"}, checks={"Trial":spec})
            def check(cases):
                return verify_delta([baseline], [dict(active, cases=cases)], trial)
            with self.assertRaises(ValueError):
                check([unrelated, combat])
            if creature:
                with self.assertRaises(ValueError):
                    check([needed])
            self.assertEqual(check([needed, combat] if creature else [needed]), {"X/1":"Trial"})

    def test_aura_requires_attachment_evidence(self):
        old = [dict(name="Trial", status="candidate", script_sha256="sha", prints={"X/1":"outside_batch"}, cases=[])]
        new = [dict(old[0], status="active", prints={"X/1":"active"},
                    cases=["catalog_modular::event_and_effects"])]
        trial = dict(cards={"Trial":"sha"}, checks={"Trial":{"kind":"CreatureAura","creature":False}})
        with self.assertRaises(ValueError):
            verify_delta(old,new,trial)
        new[0]["cases"] = ["catalog_aura::enchant_and_lose_host"]
        self.assertEqual(verify_delta(old,new,trial),{"X/1":"Trial"})

    def test_incomplete_protocol(self):
        with tempfile.TemporaryDirectory() as td:
            from hashlib import sha256
            root = Path(td)
            files = ["app","printings.tsv"]
            for f in files:
                (root/f).write_bytes(b"")
            report = dict(passed=True,unchanged=True,sha256=dict.fromkeys(files,sha256(b"").hexdigest()),exit_codes={})
            with self.assertRaisesRegex(ValueError,"protocol evidence"):
                check_worker(root,"app",report,"")

    def test_install_rolls_back_missing_file(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parents[3]/".tools") as td:
            root = Path(td)
            live, stage = root/"live",root/"stage"
            live.write_bytes(b"old")
            stage.write_bytes(b"new")
            with self.assertRaises(FileNotFoundError):
                install([(stage,live),(root/"missing",root/"other")])
            self.assertEqual(live.read_bytes(),b"old")
