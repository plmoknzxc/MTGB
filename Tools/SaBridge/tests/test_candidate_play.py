import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from candidate_play import grade, token_key, project, fixture, prepare_interaction


class CandidatePlayTests(unittest.TestCase):
    def setUp(self):
        self.cards = [dict(name=n, key=n, group="known_parts", zh="某牌", script_sha256="sha")
                      for n in ("blocked", "tested")]
        self.data = [dict(name="blocked", key="blocked", actions=0, menu="missing action", ai=""),
                     dict(name="tested", key="tested", actions=1, menu="", ai="AI: Pass")]
        request = dict(requestId=1, options=[dict(id="cast")])
        self.frames = [dict(name="tested", seq=1, result=dict(
            key="tested", index=0, option="cast", view=dict(request=request)))]
        self.clicks = [dict(name="tested", seq=1, key="tested", error="", calls=1, index=0)]

    def review(self):
        return list(grade(self.cards, self.data, self.frames, self.clicks))

    def test_failed_menu_has_no_unity_credit_and_next_card_uses_first_click(self):
        first, second = self.review()
        self.assertEqual((first["Unity"], second["Unity"]), ("未运行", "通过"))
        self.assertEqual(second["AI"], "AI 让过")

    def test_reject_partial_path(self):
        self.data[1]["menu"] = "failed"
        with self.assertRaises(ValueError):
            self.review()

    def test_reject_shifted_or_missing_receipts(self):
        self.clicks[0]["name"] = "blocked"
        with self.assertRaises(ValueError):
            self.review()
        self.clicks.clear()
        with self.assertRaises(ValueError):
            self.review()

    def test_duplicate_callback_fails_whole_card(self):
        self.clicks[0]["calls"] = 2
        self.assertEqual(self.review()[1]["Unity"], "失败")

    def test_key_not_just_index(self):
        self.frames[0]["result"]["option"] = "cancel"
        with self.assertRaises(ValueError):
            self.review()

    def test_setup_response_or_combat_without_mutating_other_fixtures(self):
        for action, setup, hand in [
            ("A:SP$ Counter | TargetType$ Spell | ValidTgts$ Creature | UnlessCost$ 1", "response", "Runeclaw Bear"),
            ("A:SP$ ChangeTargets | TargetType$ Spell.singleTarget | ValidTgts$ Card", "shock", "Shock"),
            ("A:SP$ Destroy | ValidTgts$ Creature.attacking", "combat", "Swamp"),
            ("A:SP$ ChangeTargets | TargetType$ Activated | ValidTgts$ Card", "ability", "Swamp"),
            ("A:SP$ Draw | NumCards$ 2\nOracle:Counter target spell.", None, "Swamp"),
        ]:
            script = "ManaCost:1 U\nTypes:Instant\n" + action
            row = {"fixture": fixture("sample", script)}
            prepare_interaction(row, script)
            self.assertEqual(row.get("setup"), setup)
            self.assertEqual(row["fixture"]["start"]["active"], int(bool(setup)))
            self.assertEqual(row["fixture"]["players"][1]["hand"][0], hand)

    def test_single_token_only(self):
        self.assertEqual(token_key("SVar:Army:DB$ Amass | Type$ Zombie | Num$ 4"), "b_0_0_zombie_army")
        self.assertEqual(token_key("A:SP$ Amass | Type$ Orc | Num$ 2"), "b_0_0_orc_army")
        self.assertEqual(token_key("SVar:TrigInv:DB$ Investigate | Num$ 1"), "c_a_clue_draw")
        explicit = "A:SP$ Token | TokenScript$ x | TokenAmount$ 2"
        self.assertEqual(token_key(explicit), "x")
        self.assertIsNone(token_key(explicit+"\nA:SP$ Investigate | Num$ 1"))
        self.assertIsNone(token_key("Oracle:Investigate."))

    def test_source_drift_blocks_staging(self):
        with self.assertRaises(ValueError):
            project(dict(self.cards[0], status="candidate"), "new", "规则", 1, {})

    def test_mechanism_and_candidate_bounds(self):
        from candidate_play import mechanism, eligible
        for script, lane in (
                ("Types:Instant\nA:AB$ Draw", "spell"),
                ("Types:Land\nA:AB$ Mana\nT:Mode$ ChangesZone", "active"),
                ("Types:Creature\nT:Mode$ ChangesZone", "trigger"),
                ("Types:Artifact\nOracle:Example\nA:AB$ Draw", "static")):
            self.assertEqual(mechanism(script), lane)
        for count in range(4):
            entry = dict(status="missing_parts", missing=[["parameter", "Draw"]] * count)
            self.assertEqual(eligible(entry), count == 1)
            self.assertEqual(eligible(entry, max_missing=2), count in (1, 2))
            entry["status"] = "unparsed"
            self.assertFalse(eligible(entry, max_missing=2))

    def test_merge_whole_paths_in_frozen_order(self):
        from candidate_play import merge_groups, dump
        import json
        def shard(name, actions):
            card = dict(name=name, key="P/" + name)
            result = dict(card, actions=actions, menu="" if actions else "blocked")
            data = [dict(card, seq=i, result=dict(key=card["key"], view=dict(
                request=dict(requestId=i), turn=32))) for i in range(1, actions + 1)]
            return [card], [result], [(dump(f) + "\n").encode() for f in data]
        a, b, c = shard("A", 2), shard("B", 0), shard("C", 1)
        cohort = a[0] + b[0] + c[0]
        results, frames = merge_groups(cohort, [c, b, a])
        self.assertEqual(results, a[1] + b[1] + c[1])
        self.assertEqual(frames[:2], a[2])
        self.assertEqual(frames[-1], c[2][0].replace(b'":1', b'":3'))
        self.assertEqual(json.loads(frames[-1])["result"]["view"]["turn"], 32)
        for shards in ([a, a, b, c], [b, c], [a, b, (c[0], c[1], [])],
                       [a, b, (c[0], c[1], a[2])]):
            with self.assertRaises(ValueError):
                merge_groups(cohort, shards)
        with self.assertRaises(ValueError):
            merge_groups(cohort[:2]+[dict(c[0][0], key="changed")], [a, b, c])

    def test_parallel_replay_restores_interleaved_mechanisms(self):
        from candidate_play import dump, rows, replay_groups
        from tempfile import TemporaryDirectory
        from unittest.mock import patch

        def encode(records):
            return b"".join((dump(record) + "\n").encode() for record in records)

        cards = [dict(name=n, key=n, mechanism=m) for n, m in
                 (("一", "active"), ("二", "trigger"), ("三", "active"))]
        results = [dict(name=c["name"], key=c["key"], actions=count, ai="", menu="")
                   for c, count in zip(cards, [1, 2, 1])]
        names = ["一", "二", "二", "三"]
        frames = [dict(name=n, seq=i, result=dict(key=n, view=dict(request=dict(requestId=i))))
                  for i, n in enumerate(names, 1)]
        replies = [dict(seq=i, name=n, key=n, index=11*i) for i, n in enumerate(names, 1)]

        def play(cmd, env, check):
            self.assertTrue(check)
            self.assertEqual(env["SA_REPLAY"], "1")
            folder = Path(env["SA_REHEARSE"])
            local = rows(folder/"unity.jsonl")
            self.assertEqual([x["seq"] for x in local], [1, 2])
            self.assertEqual([x["index"] for x in local],
                             [11, 44] if folder.name == "active" else [22, 33])
            for file in ("results.jsonl", "frames.jsonl"):
                (folder/("replay-" + file)).write_bytes((folder/file).read_bytes())

        with TemporaryDirectory() as tmp, patch("candidate_play.subprocess.run", side_effect=play):
            path = Path(tmp)
            (path/"tokens.json").write_bytes(b"{}")
            for key, data in (("cohort", cards), ("results", results), ("unity", replies), ("frames", frames)):
                (path/(key + ".jsonl")).write_bytes(encode(data))
            replay_groups(path, ["test"], {}, 2)
            self.assertEqual((path/"replay-frames.jsonl").read_bytes(), encode(frames))
            self.assertEqual((path/"replay-results.jsonl").read_bytes(), encode(results))
            self.assertEqual((path/"unity.jsonl").read_bytes(), encode(replies))
