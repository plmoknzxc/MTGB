"""Check two-seat games after Limited deck construction, not opening/drafting."""
import json
from pathlib import Path
import subprocess
import tempfile

from printing_smoke import deck
from smoke import WORKER, duel


def run():
    main = deck({"10E/380": 25, "10E/268": 15})
    formats = ("sealed", "sealed-m12", "sealed-m13", "sealed-m14", "draft",
               "cube", "rochester", "rochester-cube", "omniscience-draft")
    for index, mode in enumerate(formats):
        sizes = (460 if index == 0 else 65, 23)
        keys = ("10E/364", "10E/368")
        decks = [dict(main, sideboard=deck({key: count})["cards"])
                 for key, count in zip(keys, sizes)]

        opening = True

        def inspect(frame):
            nonlocal opening
            for i, view in enumerate(frame["views"]):
                assert view["formatId"] == mode
                own = view["players"][i]
                if opening and mode == "omniscience-draft":
                    assert len(own["hand"]) == own["handCount"] == 3
                    assert not own["commandCards"]
                    emblem, = own["emblems"]
                    assert emblem["emblem"] and emblem["ownerSeat"] == i + 1
                assert not view["players"][1-i]["sideboardCards"]
                reserve = own["sideboardCards"]
                assert len(reserve) == sizes[i]
                assert all(c["printingKey"] == keys[i] and c["ownerSeat"] == i+1 for c in reserve)
                assert not any(c["printingKey"] in keys for c in own["hand"])
            opening = False

        facts, result = duel(819, index % 2 + 1, decks=decks, inspect=inspect, format_id=mode)
        assert {"cast", "damage", "stack"} <= facts
        if mode == "omniscience-draft":
            assert "emblem-cast" in facts
        print("PASS", mode, sizes, result)

    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "start.json"
        for mode, invalid in (
            ("omniscience-draft", deck({"10E/380": 39})),
            ("draft", deck({"10E/380": 39})),
            *(("cube", dict(deck({"2X2/332": 1, "10E/380": 39}), crypticSpiresColors=marks))
              for marks in ("", "R", "RR", "UX", "WUBG")),
            ("cube", dict(main, crypticSpiresColors="UR")),
            ("sealed", dict(main, sideboard=deck({"10E/364": 461})["cards"])),
            ("cube", dict(main, sideboard=deck({"ZZZ/0": 1})["cards"])),
            ("modern", dict(main, sideboard=deck({"10E/364": 16})["cards"])),
        ):
            path.write_text(json.dumps(dict(session="invalid", formatId=mode, seed=1,
                startingLife=20, firstPlayerSeat=1, decks=[main, invalid])), encoding="utf-8")
            failure = subprocess.run([WORKER, path], cwd=temp, capture_output=True, input=b"", timeout=10)
            assert failure.returncode == 1 and not failure.stdout, (mode, failure.returncode, failure.stderr[:240])
    print("PASS Limited and constructed eligibility boundaries")


if __name__ == "__main__":
    run()
