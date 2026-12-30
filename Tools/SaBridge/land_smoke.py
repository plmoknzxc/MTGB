"""Exercise real two-seat SA mana choices, payment and rollback with MTGB's wire format."""
from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import tempfile

from printing_smoke import deck
from smoke import WORKER

KEYS = {}
for row in WORKER.with_name("printings.tsv").read_text(encoding="utf-8").splitlines()[1:]:
    key, name = row.split("\t")
    KEYS.setdefault(name, key)


class Table:
    def __init__(self, proc, first):
        self.proc, self.first = proc, first
        self.read()

    def read(self):
        raw = self.proc.stdout.readline()
        assert raw, self.proc.poll()
        self.frame = json.loads(raw)
        self.request = self.frame.get("request", {})
        self.seat = self.request.get("seat")
        self.options = {o["id"]: o["label"] for o in self.request.get("options", [])}
        self.view = self.frame["views"][self.first-1]
        self.own, self.opp = self.view["players"][::1 if self.first == 1 else -1]
        remote = self.frame["views"][2-self.first]["players"][self.first-1]
        other = self.frame["views"][2-self.first]["players"][2-self.first]
        for owner, viewer, shown in ((self.own, other, remote), (other, self.own, self.opp)):
            reveal = any(c["name"] == "Enduring Renewal" for c in owner["battlefield"])
            reveal |= any(c["name"] in ("Revelation", "Wandering Eye", "Zur's Weirding")
                         for p in (owner, viewer) for c in p["battlefield"])
            reveal |= any(c["name"] in ("Seer's Vision", "Telepathy", "Wisedrafter's Will") for c in viewer["battlefield"])
            if reveal:
                def identities(player):
                    return sorted((c["id"], c["name"], c["printingKey"]) for c in player["hand"])
                assert identities(shown) == identities(owner)
            else:
                assert not shown["hand"]
        for key in ("manaPool", "snowManaPool", "manaPoolEntries", "life", "battlefield"):
            value = self.own[key]
            if key == "battlefield" and self.seat == self.first and self.request["kind"] == "InputAttack":
                # Only the acting seat sees tentative declarations. Every other
                # field must agree, and the remote seat sees no preview at all.
                assert not any(c["attacking"] for c in remote[key])
                value = [dict(c, attacking=False, defenderKind="player", defenderId=0) for c in value]
            if key == "battlefield" and self.seat == self.first and self.request["kind"] == "InputBlock":
                assert not any(c["blocking"] for c in remote[key])
                value = [dict(c, blocking=False, blockedAttackerIds=[]) for c in value]
            if key == "battlefield" and any(c.get("faceDown") for c in value):
                private = {"knownFaceName", "knownFacePrintingKey", "knownFaceRules"}
                assert all(not private.intersection(c) for c in remote[key])
                value = [{k:v for k,v in c.items() if k not in private} if c.get("faceDown") else c for c in value]
            assert value == remote[key], key

    def choose(self, option, reject=False, stale=None):
        if not reject:
            assert option in self.options, (option, self.options)
        msg = dict(type="respond", session="mana", seat=self.seat, option=option,
                   requestId=stale if stale is not None else self.request["requestId"])
        self.proc.stdin.write(json.dumps(msg)+"\n")
        self.proc.stdin.flush()
        prev = self.frame
        if reject:
            assert json.loads(self.proc.stdout.readline())["type"] == "rejected"
        self.read()
        if reject:
            assert self.frame == prev

    def forward(self, until):
        for _ in range(160):
            if until():
                return
            if self.request["kind"] == "InputSelectCardsFromList" and "ok" not in self.options:
                self.choose(next(o["id"] for o in self.request["options"] if not o.get("selected")))
            else:
                self.choose("keep" if "keep" in self.options else "ok")
        raise AssertionError("did not reach requested phase")

    def use(self, zone, name):
        assert self.first == self.seat
        card = next(c for c in self.own[zone] if c["name"] == name and not c["tapped"])
        self.choose("card:"+str(card["id"]))
        return card

    def color(self, symbol):
        assert self.request["kind"] == "dialog" and self.request["message"] == "ManaColor"
        self.choose(next(k for k, v in self.options.items() if v == "{"+symbol+"}"))


@contextmanager
def table(pool, first, life=20, opponent=None, ai=False, opening=False, reserve=None, companion=None, spires=None, *, seed=819, format_id="none", prints=None, main_order=None):
    with tempfile.TemporaryDirectory() as d:
        start = Path(d)/"start.json"
        other = opponent or {"Island": 60}
        decks = [deck({KEYS[n]: k for n, k in other.items()})]*2
        decks[first-1] = deck({KEYS[n]: k for n, k in pool.items()})
        if prints is not None:
            decks[first-1] = deck(prints)
        if main_order is not None:
            decks[first-1]["mainOrder"] = [KEYS[name] for name in main_order]
        if spires is not None:
            decks[first-1]["crypticSpiresColors"] = spires
        if reserve:
            decks[first-1]["sideboard"]=deck({KEYS[n]:k for n,k in reserve.items()})["cards"]
        if companion:
            decks[first-1]["companion"]=deck({KEYS[companion]:1})["cards"][0]
        bot = 3-first if ai else 0
        start.write_text(json.dumps(dict(session="mana", seed=seed, formatId=format_id, startingLife=life, firstPlayerSeat=first,
                                         aiSeat=bot, aiSeats=[bot] if bot else [], decks=decks,
                                         noShuffle=main_order is not None)), encoding="utf-8")
        with subprocess.Popen([WORKER, start], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              encoding="utf-8", cwd=d) as proc:
            try:
                t = Table(proc, first)
                if not opening:
                    t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1")
                yield t
            finally:
                proc.stdin.close()
                assert proc.wait(timeout=5) == 0


def spires(first):
    # Exercise the actual startup
    # payload rather than setting Game::set_deck_note in the fixture.
    name = "Cryptic Spires"
    for pair in ("UR", "BG", "WB", "RG", "WU", "BR", "UG", "WR", "UB", "WG"):
        with table({name: 12}, first, spires=pair*12) as t:
            t.use("hand", name)
            assert t.own["battlefield"][0]["tapped"]
            t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1"
                      and not t.own["battlefield"][0]["tapped"])
            t.use("battlefield", name)
            options = {v.split(" · ")[0]: k for k, v in t.options.items() if k != "cancel"}
            assert set(options) == {"{"+c+"}" for c in pair}, t.options
            t.choose(options["{"+pair[first-1]+"}"])
            assert t.own["manaPool"]["WUBRG".index(pair[first-1])] == 1, t.own["manaPool"]


    if first == 1:
        # A real 40-card registration, two different pairs under one owner.
        # Seed 23 puts both printings in hand. Neither may inherit the other pair.
        pairs = {"2X2/332": "UR", "PLST/2X2-332": "BG"}
        with table({}, first, seed=23, format_id="cube", spires="URBG",
                   prints={"2X2/332": 1, "PLST/2X2-332": 1, KEYS["Island"]: 38}) as t:
            seen = set()
            for _ in range(2):
                land = t.use("hand", name)
                printing = land["printingKey"]
                seen.add(printing)
                t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1" and
                          any(c["printingKey"] == printing and not c["tapped"] for c in t.own["battlefield"]))
                card, = [c for c in t.own["battlefield"] if c["printingKey"] == printing]
                t.choose("card:"+str(card["id"]))
                assert {v.split(" · ")[0] for k,v in t.options.items() if k != "cancel"} == {
                    "{"+c+"}" for c in pairs[printing]}, t.options
                t.choose("cancel")
            assert seen == set(pairs)


def manual(first):
    with table({"Tundra": 60}, first) as t:
        t.use("hand", "Tundra")
        before = t.own
        card = t.use("battlefield", "Tundra")
        assert t.request["sourceCard"] == card and t.request["sourceCardId"] == card["id"]
        assert set(t.options.values()) == {"{W}", "{U}", "取消"}
        old = t.request["requestId"]
        t.choose("choice:99", reject=True)
        t.choose("cancel")
        assert t.own == before and "undo-mana" not in t.options
        t.use("battlefield", "Tundra")
        t.choose("choice:0", reject=True, stale=old)
        t.color("U")
        assert t.own["manaPool"] == [0,1,0,0,0,0] and t.own["battlefield"][0]["tapped"]
        t.choose("undo-mana")
        assert t.own == before and "undo-mana" not in t.options
        t.forward(lambda: t.view["turn"] == 3 and t.view["phase"] == "MAIN1" and t.seat == first)
        t.use("hand", "Tundra")
        both = t.own
        t.use("battlefield", "Tundra")
        t.color("W")
        one = t.own
        t.use("battlefield", "Tundra")
        t.color("U")
        assert t.own["manaPool"] == [1,1,0,0,0,0]
        t.choose("undo-mana")
        assert t.own == one
        t.choose("undo-mana")
        assert t.own == both
        t.use("battlefield", "Tundra")
        t.color("W")
        t.choose("ok")
        assert "undo-mana" not in t.options
        t.choose("undo-mana", reject=True)


def automatic(first):
    with table({"Volcanic Island": 30, "Lightning Bolt": 30}, first) as t:
        t.use("hand", "Volcanic Island")
        t.use("hand", "Lightning Bolt")
        t.choose("player:"+str(3-first))
        assert t.own["battlefield"][0]["tapped"] and not any(t.own["manaPool"])
        assert "undo-mana" not in t.options
        t.forward(lambda: t.opp["life"] == 17)
    with table({"Snow-Covered Island": 30, "Sol Ring": 30}, first) as t:
        t.use("hand", "Snow-Covered Island")
        t.use("battlefield", "Snow-Covered Island")
        assert t.own["manaPool"] == t.own["snowManaPool"] == [0,1,0,0,0,0]
        assert t.own["manaPoolEntries"] == [dict(id="mana:S:U", symbol="U", count=1, snow=True)]
        t.use("hand", "Sol Ring")
        assert not t.own["manaPoolEntries"] and "undo-mana" not in t.options
        t.forward(lambda: not t.view["stackCount"] and t.seat == first)
        t.use("battlefield", "Sol Ring")
        assert t.own["manaPool"] == [0,0,0,0,0,2]
        t.choose("undo-mana")
        assert not any(t.own["manaPool"]) and t.own["battlefield"][0]["tapped"]


def entry(first):
    with table({"Tranquil Cove": 60}, first) as t:
        t.use("hand", "Tranquil Cove")
        assert t.view["stackCount"] == 1 and t.own["life"] == 20
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == "trigger" and item["description"] == "你获得1点生命。"
        t.forward(lambda: not t.view["stackCount"])
        assert t.own["life"] == 21 and t.own["battlefield"][0]["tapped"]
    for life, pay in ((20,True), (20,False), (1,False), (2,True)):
        with table({"Breeding Pool": 60}, first, life) as t:
            t.use("hand", "Breeding Pool")
            if life >= 2:
                assert t.request["kind"] == "InputConfirm" and "2" in t.request["message"]
                t.choose("yes" if pay else "no")
            assert t.own["life"] == life - (2 if pay else 0)
            if life == 2:
                assert t.frame["type"] == "ended" and t.frame["winnerSeat"] == 3-first
            else:
                assert t.own["battlefield"][0]["tapped"] != pay
                assert t.request["kind"] == "InputPassPriority"


def reveal_land(first):
    for eligible, show in ((0,False), (1,True), (2,False), (2,True)):
        # Fixed deck order and seed place one qualifying card in either seat.
        n = (5 if first == 1 else 13) if eligible == 1 else 30 if eligible else 0
        pool = {"Fortified Village": 60-n}
        if n:
            pool["Forest"] = n
        with table(pool, first) as t:
            t.use("hand", "Fortified Village")
            hand = t.own["hand"]
            ids = [c["id"] for c in hand if c["name"] == "Forest"]
            assert min(2,len(ids)) == eligible and len(hand) == 6
            if eligible:
                assert t.request["kind"] == "InputConfirm" and "树林或平原" in t.request["message"]
                t.choose("yes" if show else "no")
            if show:
                if eligible > 1:
                    assert t.request["kind"] == "InputSelectCardsFromList"
                    assert set(t.options) == {f"card:{i}" for i in ids}
                    t.choose("card:" + str(next(c["id"] for c in hand if c["name"] != "Forest")), reject=True)
                    t.choose(f"card:{ids[-1]}")
                    t.choose("ok")
                assert t.seat == 3-first and t.request["kind"] == "RevealCards"
                shown, = t.request["previewCards"]
                assert shown["id"] == ids[-1] and shown["name"] == "Forest"
                t.choose("confirm-cards")
            assert t.request["kind"] == "InputPassPriority" and t.seat == first
            assert [c["id"] for c in t.own["hand"]] == [c["id"] for c in hand]
            land, = t.own["battlefield"]
            assert land["tapped"] != show and (f"card:{land['id']}" in t.options) == show
    with table({"Island":60}, first, opponent={"Fortified Village":45,"Forest":15}, ai=True) as t:
        t.forward(lambda: t.request["kind"] == "RevealCards" or t.view["turn"] > 5)
        assert t.request["kind"] == "RevealCards" and t.seat == first
        shown, = t.request["previewCards"]
        assert shown["name"] == "Forest" and not t.opp["hand"]
        assert any(c["name"] == "Fortified Village" and not c["tapped"] for c in t.opp["battlefield"])
        t.choose("confirm-cards")


def conditional(first):
    for life in (13,14):
        with table({"Neglected Manor":60}, first, life) as t:
            t.use("hand","Neglected Manor")
            land, = t.own["battlefield"]
            assert land["tapped"] == (life > 13)
            assert (f"card:{land['id']}" in t.options) == (life <= 13)
    for name, untapped in (("Spirebluff Canal", [True, True, True, False]),
                           ("Deserted Beach", [False, False, True, True])):
        with table({name:60}, first) as t:
            for i, active in enumerate(untapped):
                t.forward(lambda: t.view["turn"] == 2*i+1 and t.view["phase"] == "MAIN1" and t.seat == first)
                prev = {c["id"] for c in t.own["battlefield"]}
                t.use("hand", name)
                new, = [c for c in t.own["battlefield"] if c["id"] not in prev]
                key = "card:" + str(new["id"])
                assert new["tapped"] != active and (key in t.options) == active
                if active:
                    t.choose(key)
                    t.color("U")
                    assert t.own["manaPool"][1] == 1
                    t.choose("undo-mana")
                    assert not any(t.own["manaPool"]) and key in t.options


def filter_mana(side):
    from counter_smoke import main
    land = "Sunscorched Divide"
    spell = "Lightning Helix"
    for funded in (False, True):
        pool = {land:23, "Forest":19, spell:18} if funded else {land:30, spell:30}
        with table(pool, side) as t:
            main(t, 1)
            t.use("hand", land)
            key = "card:" + str(t.own["battlefield"][0]["id"])
            assert key not in t.options
            t.choose(key, reject=True)
            main(t, 3)
            t.use("hand", "Forest" if funded else land)
            if not funded:
                assert set(t.options) == {"ok"}
                continue
            before = t.own
            t.choose(key)
            assert t.own["manaPool"] == [1,0,0,1,0,0] and all(c["tapped"] for c in t.own["battlefield"])
            t.choose("undo-mana")
            assert t.own == before
            t.use("battlefield", "Forest")
            t.choose(key)
            t.choose("undo-mana")
            assert t.own["manaPool"] == [0,0,0,0,1,0] and key in t.options
            t.choose("undo-mana")
            assert t.own == before
            t.use("hand", spell)
            t.choose("player:"+str(3-side))
            assert all(c["tapped"] for c in t.own["battlefield"]) and not any(t.own["manaPool"])
            assert "undo-mana" not in t.options
            t.forward(lambda:not t.view["stackCount"])
            assert t.own["life"] == 23 and t.opp["life"] == 17


def hybrid(side):
    name = "Boros Recruit"
    for land in ("Plains", "Mountain", "Island"):
        with table({land: 30, name: 30}, side) as t:
            recruit = next(c for c in t.own["hand"] if c["name"] == name)
            assert recruit["manaCost"] == "{R/W}"
            key = "card:" + str(recruit["id"])
            assert key not in t.options
            t.use("hand", land)
            if land == "Island":
                assert key not in t.options
                t.choose(key, reject=True)
                continue
            t.choose(key)
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert item["source"]["manaCost"] == "{R/W}"
                source, = view["players"][side-1]["battlefield"]
                assert source["tapped"] and not any(view["players"][side-1]["manaPool"])
            t.forward(lambda: not t.view["stackCount"])
            for view in t.frame["views"]:
                field = view["players"][side-1]["battlefield"]
                card, = [c for c in field if c["name"] == name]
                assert card["manaCost"] == "{R/W}"


if __name__ == "__main__":
    for side in (1,2):
        for case in (manual, automatic, entry, conditional, reveal_land, filter_mana, hybrid, spires):
            case(side)
            print("PASS", case.__name__, side)
