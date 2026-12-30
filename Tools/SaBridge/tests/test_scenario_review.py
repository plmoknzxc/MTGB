import hashlib
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from scenario_review import attempts, classify, native_slots
from replay_printings import replay_parallel


class ReviewTests(unittest.TestCase):
    def test_missing_repeated_or_foreign_ids_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/"duels"
            row = '[5, {"stage":"resolved"}]\n'
            for data in ("", row*2, row.replace("5","6")):
                path.write_text(data)
                with self.assertRaises(ValueError):
                    attempts(path, {5})
            path.write_text(row)
            self.assertIn("待核对", classify(attempts(path, {5})[5]))

    def test_missing_activation_cannot_hide_behind_successful_cast(self):
        script = "Name:N\nA:AB$ Pump\nT:Mode$ ChangesZone"
        sha = hashlib.sha256(script.encode()).hexdigest()
        row = {"英文名":"N", "脚本指纹":sha}
        def evidence(*slots):
            return dict(scripts={"N":sha},runtime={"N":sha},actions={"N":dict.fromkeys(slots,"resolved")})
        with self.assertRaises(ValueError):
            native_slots(row, script, evidence("cast"), evidence("zone0"))
        self.assertEqual(native_slots(row, script, evidence("cast","0"), evidence("zone0")),
                         (3, True, False))
        with self.assertRaises(ValueError):
            native_slots(row, script+" ", evidence("cast","0"), evidence("zone0"))

    def test_partition_must_match_exact_worker_and_keys(self):
        with tempfile.TemporaryDirectory() as tmp, patch("concurrent.futures.ProcessPoolExecutor") as pool:
            path = Path(tmp)/"fake"
            path.write_bytes(b"abc")
            sha = hashlib.sha256(path.read_bytes()).hexdigest()
            run = pool.return_value.__enter__.return_value.map
            enabled = {"A":"One","B":"One","C":"Two"}
            checks = {"One":{}, "Two":{}}
            def part(worker, **keys):
                return dict(worker=worker,passed=keys)
            good = [part(sha,A="One",C="Two"),part(sha,B="One")]
            run.return_value = good
            self.assertEqual(replay_parallel(enabled,checks,path,2)["passed"],enabled)
            for result in (good[:1],good[::-1],[good[0],part("wrong",B="One")]):
                run.return_value = result
                with self.assertRaises(ValueError):
                    replay_parallel(enabled, checks, path, 2)

    def test_token_identity_and_wrong_board_rejected(self):
        from token_preflight import verify_board
        from token_events import preview_template
        token = "Name:T"
        row = {"key":"x","name":"Known","label":"测试",
               "token_sha256":hashlib.sha256(token.encode()).hexdigest()}
        text = "A:SP$ Token | TokenScript$ x | TokenOwner$ You"
        with patch("token_events.CASES",{"Known":row}):
            self.assertEqual(preview_template(text,{"x":token}),"Known")
            self.assertIsNone(preview_template(text,{"x":token+"!"}))
            self.assertIsNone(preview_template(text+"\nTokenScript$ y",{"x":token}))
        unit = dict(token=True, name="T", power=1, toughness=2, tapped=True)
        expected = dict(unit, amount=1, seat=1)
        verify_board(expected,[[],[unit]])
        for board in ([[unit],[]],[[],[unit,unit]],[[],[dict(unit,tapped=False)]],
                      [[],[dict(unit,name="Q")]],[[],[dict(unit,token=False)]],
                      [[],[dict(unit,power=2)]],[[],[dict(unit,toughness=1)]]):
            with self.assertRaises(ValueError):
                verify_board(expected,board)
