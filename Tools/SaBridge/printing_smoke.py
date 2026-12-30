"""Check printing identity, admissible scripts and complete duels using only the SA worker."""
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from catalog import ORIGINAL, safe_family
from smoke import WORKER, duel


def deck(counts):
    return {"cards": [dict(setCode=k.split("/")[0], collectorNumber=k.split("/")[1], count=n)
                      for k, n in counts.items()]}


def run():
    subprocess.run([WORKER, "--check-catalog"], check=True, timeout=30)
    header, *rows = WORKER.with_name("printings.tsv").read_text(encoding="utf-8").splitlines()
    protocol, digest, index_digest = header.split("\t")
    assert protocol == "SA27"
    assert index_digest.lower() == hashlib.sha256(("\n".join(rows)+"\n").encode()).hexdigest()
    assert digest.lower() == hashlib.sha256(WORKER.read_bytes()).hexdigest()
    names = dict(row.split("\t") for row in rows)
    assert len(rows) == len(names) and ORIGINAL.items() <= names.items()
    bear = "Name:Bear\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2"
    assert safe_family(bear)
    for line in ("K:Menace", "Oracle:Draw a card.", "A:AB$ Draw", "AlternateMode:Split", "Name:Other"):
        assert not safe_family(bear + "\n" + line)
    # Distinguish art variants of the same card, both within and across decks.
    pools = [{"10E/380": 9, "10E/381": 8, "10E/268": 12, "2ED/200": 11},
             {"M10/246": 17, "3ED/201": 23}]
    seen = defaultdict(set)

    def check(frame):
        for view in frame["views"]:
            counts = [Counter(), Counter()]

            def physical(card):
                seat = card["ownerSeat"] - 1
                key = card["printingKey"]
                assert key in pools[seat] and card["name"] == names[key], (seat, card)
                counts[seat][key] += 1
                assert counts[seat][key] <= pools[seat][key]
                seen[card["zone"]].add(key)

            for player in view["players"]:
                for zone in ("hand", "battlefield", "graveyardCards", "exileCards"):
                    for card in player[zone]:
                        physical(card)
            for item in view["stackItems"]:
                physical(item["source"])

    for seed in (812, 712, 900):
        duel(seed, 1, decks=list(map(deck, pools)), inspect=check)
    for zone in ("Hand", "Stack", "Battlefield", "Graveyard"):
        assert {"2ED/200", "10E/268", "3ED/201"} <= seen[zone], (zone, seen[zone])
    print("PASS mixed printings", dict(sorted((k, sorted(v)) for k, v in seen.items())))
    # Five colors, static combat keywords, both starting players.
    for land, creature in (("10E/364", "10E/39"), ("10E/368", "10E/110"),
                           ("10E/372", "10E/138"), ("10E/376", "10E/209"),
                           ("10E/380", "10E/267")):
        assert land in names and creature in names, (land, creature)
        for first in (1, 2):
            events, _ = duel(819, first, decks=[deck({land: 18, creature: 22}), deck(pools[1])])
            assert {"land", "cast", "damage"} <= events
        print("PASS", names[land], names[creature])
    # Use the exact existing Unity keyword identities. Check both seat views.
    for land, creature, expected in (
            ("10E/364", "10E/39", {"FLYING", "VIGILANCE"}),
            ("10E/380", "10E/267", {"REACH"}),
            ("10E/376", "10E/217", {"HASTE"}),
            ("10E/380", "10E/309", {"DEFENDER"}),
            ("10E/364", "10E/62", {"FIRST_STRIKE"}),
            ("10E/364", "A25/13", {"DOUBLE_STRIKE"}),
            ("10E/372", "C13/97", {"FLYING", "DEATHTOUCH", "LIFELINK"}),
            ("10E/380", "A25/163", {"TRAMPLE"})):
        found = set()

        def badges(frame):
            for view in frame["views"]:
                for c in view["players"][0]["battlefield"]:
                    if c["printingKey"] == creature:
                        assert set(c["keywords"]) == expected, (creature, c)
                        if "HASTE" in expected:
                            assert not c["summoningSick"]
                        if "DEFENDER" in expected:
                            assert not c["attacking"]
                        found.add(view["seat"])

        duel(819, 1, decks=[deck({land: 25, creature: 15}), deck(pools[1])], inspect=badges)
        assert found == {1, 2}, (creature, found)
        print("PASS badges", names[creature])
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "start.json"
        path.write_text(json.dumps(dict(session="reject", seed=1, startingLife=20, firstPlayerSeat=1,
                                        decks=[deck(pools[0]), deck({"10E/999999": 40})])))
        failure = subprocess.run([WORKER, path], cwd=temp, capture_output=True, timeout=10)
        assert failure.returncode == 1 and not failure.stdout and "尚未接入" in failure.stderr.decode("utf-8")
    print("PASS unknown printing rejected before opening")
    main = deck({"10E/380": 25, "10E/268": 15})
    boards = [{"10E/364": 13, "10E/368": 2}, {"10E/376": 3}]
    arranged = [dict(main, sideboard=deck(side)["cards"]) for side in boards]
    expected = [[k for k, n in side.items() for _ in range(n)] for side in boards]
    def inspect_sideboards(frame):
        for i, view in enumerate(frame["views"]):
            own = view["players"][i]
            assert not view["players"][1-i]["sideboardCards"]
            side = own["sideboardCards"]
            assert [c["printingKey"] for c in side] == expected[i]
            assert all(c["zone"] == "Sideboard" and c["ownerSeat"] == i+1 for c in side)
            assert len({c["id"] for c in side}) == len(side)
            assert all(c["printingKey"] not in boards[i] for c in own["hand"])
            if frame.get("request", {}).get("seat") == i+1:
                ids = {f"card:{c['id']}" for c in side}
                assert not any(c["id"] in ids for c in frame["request"]["options"])
    for first in (1, 2):
        assert duel(819, first, decks=arranged, inspect=inspect_sideboards) == duel(819, first, decks=[main, main])
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "start.json"
        for key, count in [("ZZZ/0", 1), ("10E/364", 16), ("10E/364", 0)]:
            wrong = dict(main, sideboard=deck({key: count})["cards"])
            path.write_text(json.dumps(dict(session="reject", seed=1, startingLife=20,
                firstPlayerSeat=1, decks=[main, wrong])))
            failure = subprocess.run([WORKER, path], cwd=temp, capture_output=True, timeout=10)
            assert failure.returncode == 1 and not failure.stdout
    print("PASS private sideboards and invalid sideboard rejection")


if __name__ == "__main__":
    run()
