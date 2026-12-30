"""Two-seat casting and stack ownership for the batch 190 trigger fixtures."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana, _resolve


def check(name, spec):
    from pipeline_smoke import pay
    land = "Mana Confluence"
    pool = {name: 12, land: 48}
    if name in {"Goremand", "Quickling", "Sigrid, God-Favored", "Restoration Angel",
                "Wispweaver Angel", "Roalesk, Apex Hybrid", "Titan of Industry",
                "Shredder, Unrelenting", "Pileated Provisioner"}:
        pool = {name: 12, "Memnite": 12, land: 36}
    support = name in {"Academy Journeymage", "Angel of Sanctions", "Archfiend of Sorrows",
                      "Bone Shredder", "Glarewielder", "Lyev Skyknight", "Nova Hellkite",
                      "Overseer of the Damned", "Patron of the Vein", "Roaming Ghostlight",
                      "Riftwing Cloudskate", "Goblin Chainwhirler"}
    with table(pool, 1, life=40, opponent={"Memnite": 60} if support else None) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if "Memnite" in pool:
            _resolve(t, "Memnite", t.use("hand","Memnite"))
        colors = _mana(card)
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", land)
        if support:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 * len(colors)
                      and t.view["phase"] == "MAIN1")
            play_other(t, "Memnite")
            main(t, 1 + 2 * len(colors))
            assert any(c["name"] == "Memnite" for c in t.opp["battlefield"])
        pay(t, colors)
        before = t.own["handCount"]
        played = t.use("hand", name)
        assert played["printingKey"] == KEYS[name]
        if name in {"Doomsday Specter", "Emancipation Angel", "Kor Skyfisher"}:
            seen = False
            for _ in range(32):
                if t.view["stackCount"]:
                    if all(any(s["source"]["printingKey"] == played["printingKey"]
                               for s in v["stackItems"]) for v in t.frame["views"]):
                        seen = True
                elif t.request["kind"] == "InputPassPriority":
                    assert t.own["handCount"] == before
                    assert seen and any(c["printingKey"] == played["printingKey"]
                                        and c["id"] != played["id"] for c in t.own["hand"])
                    return
                _advance(t)
            raise AssertionError(name)
        _resolve(t, name, played)
