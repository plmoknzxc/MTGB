"""Run commander games at the SA protocol boundary, without changing room settings."""
import json
import subprocess
import tempfile
from collections import Counter
from contextlib import contextmanager
from itertools import product
from pathlib import Path

from printing_smoke import deck
from smoke import WORKER

DOG = "CHK/19"
BLUE = "CHR/87"
BOUNCE = "10E/122"
MOUNTAIN = "10E/376"
ISLAND = "10E/368"
PLAINS = "10E/364"


def registered(cards, *generals):
    return dict(deck(cards), commanders=deck(dict.fromkeys(generals,1))["cards"])


def key(card):
    return "card:" + str(card["id"])


class Match:
    def __init__(self, proc, seats):
        self.proc = proc
        self.seats = seats
        self.read()

    def read(self):
        raw = self.proc.stdout.readline()
        assert raw, self.proc.poll()
        self.frame = json.loads(raw)
        self.views = self.frame["views"]
        assert len(self.views) == self.seats
        for i,view in enumerate(self.views):
            assert len(view["players"]) == self.seats
            for j,p in enumerate(view["players"]):
                if i != j:
                    assert not p["sideboardCards"]
                    leader=view.get("lokiSeat") if view.get("commanderEvent")=="god-of-mischief" else None
                    # Opposing hands are private even during a Telepathy mulligan.
                    # The public marker authorizes only the relic controller, in play.
                    relic=(self.seats==2 and i==0 and j==1 and self.frame.get("request",{}).get("kind") not in
                           ("InputMulligan","InputLondonMulligan") and any(
                               c.get("currentType")=="特质" and c.get("originalName")=="Chest Trait - Relic Of Telepathy"
                               for c in view["players"][i].get("commandCards", [])))
                    if relic or (leader and leader not in (i+1,j+1) and not p["eliminated"] and not view["players"][i]["eliminated"]):
                        assert p["hand"]==self.views[j]["players"][j]["hand"]
                    else:
                        assert not p["hand"]
        self.view = self.views[0]
        self.request = self.frame.get("request",{})
        self.seat = self.request.get("seat")
        self.options = {o["id"]:o["label"] for o in self.request.get("options",[])}

    def player(self, seat):
        return self.views[seat-1]["players"][seat-1]

    def send(self, action):
        self.proc.stdin.write(json.dumps(dict(action,session="command"))+"\n")
        self.proc.stdin.flush()
        self.read()

    def choose(self, option):
        assert option in self.options, (self.request["kind"],option,list(self.options)[:20])
        self.send(dict(type="respond",seat=self.seat,requestId=self.request["requestId"],option=option))

    def advance(self, until):
        for _ in range(950):
            if until():
                return
            if self.request["kind"] == "InputSelectCardsFromList" and "ok" not in self.options:
                self.choose(next(o["id"] for o in self.request["options"] if not o.get("selected")))
            else:
                self.choose("keep" if "keep" in self.options else "ok")
        raise AssertionError("phase not reached")

    def main(self, turn, seat):
        self.advance(lambda:self.seat == seat and self.view["turn"] == turn and self.view["phase"] == "MAIN1"
                     and self.request["kind"] == "InputPassPriority" and not self.view["stackCount"])

    def play(self, printing):
        self.choose(key(next(c for c in self.player(self.seat)["hand"] if c["printingKey"] == printing)))


@contextmanager
def game(decks, first=1, ai=(), seed=819, *, saved=False, brawl=False, event="", commander_draft=False):
    with tempfile.TemporaryDirectory() as d:
        path = Path(d)/"start.json"
        multiplayer = len(decks) >= 3
        path.write_text(json.dumps(dict(session="command",firstPlayerSeat=first,seed=seed,
                        startingLife=60 if event=="god-of-mischief" else 40 if multiplayer else 25 if brawl else 20,
                        formatId="commander" if multiplayer else "brawl" if brawl else "duelcommander",
                        aiSeats=ai,decks=decks,noShuffle=saved,commanderEvent=event,
                        sessionOptions=dict(commanderDraft=commander_draft))),encoding="utf8")
        with subprocess.Popen([WORKER,path],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                              creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                              text=True,encoding="utf8",cwd=d) as proc:
            try:
                yield Match(proc,len(decks))
            finally:
                if proc.poll() is None:
                    proc.stdin.write('{"type":"shutdown","session":"command"}\n')
                    proc.stdin.flush()
                    proc.wait(timeout=8)


def commander_draft_opening():
    # Two physical copies must retain distinct ids and colour selections.
    for code in ("CMR", "CLB", "CMM"):
        key_name = code + "/1"
        cards = registered({PLAINS: 29, ISLAND: 29}, key_name)
        cards["commanders"] *= 2
        cards["commanderColors"] = "WU"
        with game([cards] * 4, commander_draft=True) as t:
            for seat in range(1, 5):
                p = t.player(seat)
                assert p["life"] == 40
                assert len(p["hand"]) == 7
                assert [c["printingKey"] for c in p["commanders"]] == [key_name] * 2
                assert len({c["id"] for c in p["commanders"]}) == 2
            t.main(1, 1)
            t.play(t.player(1)["hand"][0]["printingKey"])
            t.main(2, 2)


def bounce(back):
    a = registered({PLAINS:99}, DOG)
    b = registered({BOUNCE:32,ISLAND:67}, BLUE)
    with game([a,b,a,a]) as t:
        assert [p["life"] for p in t.view["players"]] == [40]*4
        assert [p["commanders"][0]["printingKey"] for p in t.view["players"]] == [DOG, BLUE, DOG, DOG]
        t.main(1,1)
        t.play(PLAINS)
        t.choose(key(t.player(1)["commanders"][0]))
        assert t.player(1)["commanderCastCounts"] == [1]
        order = []
        while t.view["stackCount"]:
            order.append(t.seat)
            t.choose("ok")
        assert order == [1,2,3,4], order
        t.main(2,2)
        t.play(ISLAND)
        t.play(BOUNCE)
        t.choose(key(next(c for c in t.player(1)["battlefield"] if c.get("commander"))))
        t.advance(lambda:t.request["kind"]=="dialog")
        assert t.seat == 1 and t.options == {"choice:0":"移回统帅区","choice:1":"移回手上"}
        t.choose("choice:0" if back else "choice:1")
        t.main(5,1)
        if back:
            cmd, = t.player(1)["commanders"]
            assert cmd["commanderCastCount"] == 1 and key(cmd) not in t.options
            t.play(PLAINS)
            assert key(cmd) not in t.options
            t.main(9,1)
            t.play(PLAINS)
            t.choose(key(cmd))
            assert t.player(1)["commanderCastCounts"] == [2]
        else:
            assert not t.player(1)["commanders"]
            t.play(DOG)
            assert t.player(1)["commanderCastCounts"] == [1]


def damage():
    a = registered({PLAINS:99},DOG)
    with game([a]*4, first=4) as t:
        t.main(1,4)
        t.play(PLAINS)
        t.choose(key(t.player(4)["commanders"][0]))
        for hit in range(1,12):
            t.advance(lambda:t.request["kind"]=="InputAttack" and t.seat == 4)
            attacker = next(c for c in t.player(4)["battlefield"] if c.get("commander"))
            t.choose(f"attack:{attacker['id']}:player:3")
            t.choose("ok")
            t.advance(lambda:t.view["phase"]=="MAIN2")
            assert t.player(3)["eliminated"] == (hit == 11)
            assert t.player(3)["life"] == 40-2*hit
        for seat in (2,1):
            t.send(dict(type="concede",seat=seat))
        assert t.frame["winnerSeat"] == 4


def check_tower(tower):
    # Tower itself is the only mana source. Seat four is deliberately not seat one.
    decks = [registered({PLAINS:99}, DOG)]*3 + [registered({tower:99}, BLUE)]
    with game(decks, first=4) as t:
        t.main(1,4)
        t.play(tower)
        own = t.player(4)
        land, = own["battlefield"]
        assert land["printingKey"] == tower
        t.choose(key(land))
        assert set(t.options.values()) >= {"{U}","{W}"} and len(t.options) == 3
        t.choose("cancel")
        t.choose(key(land))
        t.choose(next(k for k,v in t.options.items() if v=="{U}"))
        assert t.player(4)["manaPool"] == [0,1,0,0,0,0]
        t.choose("undo-mana")
        assert t.player(4) == own


def check_signet():
    signet = "40K/227"
    deck = registered({PLAINS:66, signet:33}, BLUE)
    with game([deck]*4, first=4) as t:
        t.main(1,4)
        t.play(PLAINS)
        t.main(5,4)
        t.play(PLAINS)
        t.play(signet)
        t.advance(lambda: t.seat == 4 and not t.view["stackCount"])
        own = t.player(4)
        source = next(c for c in own["battlefield"] if c["printingKey"] == signet)
        t.choose(key(source))
        assert set(t.options.values()) >= {"{U}", "{W}"} and len(t.options) == 3
        t.choose("cancel")
        t.choose(key(source))
        t.choose(next(k for k,v in t.options.items() if v == "{U}"))
        assert t.player(4)["manaPool"] == [0,1,0,0,0,0]
        t.choose("undo-mana")
        assert t.player(4) == own


def four_way_targets():
    # The normal cast in a foretell menu must not pick a default rival.
    # Fixed seed and duplicates isolate the command protocol from deck building.
    opponents = (1, 2, 4)
    white = registered({PLAINS: 99}, DOG)
    for card, victims in [("KHM/111", opponents), ("C14/165", (None,))]:
        black = registered({"10E/372": 67, card: 32}, "ELD/350")
        for victim in victims:
            with game([white, white, black, white], first=3) as t:
                for turn in (1, 5, 9, 13):
                    t.main(turn, 3)
                    t.play("10E/372")
                t.main(13, 3)
                before = [len(t.player(i)["hand"]) for i in range(1, 5)]
                t.play(card)
                if victim is not None:
                    assert t.options["choice:0"] == "施放"
                    t.choose("choice:0")
                    assert t.request["kind"] == "InputSelectTargets" and t.seat == 3
                    targets = {k for k in t.options if k.startswith("player:")}
                    assert targets == {f"player:{i}" for i in opponents}
                    t.choose(f"player:{victim}")
                assert t.view["stackCount"] == 1
                t.advance(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
                after = [len(t.player(i)["hand"]) for i in range(1, 5)]
                expected = before.copy()
                if victim is not None:
                    expected[2] -= 1
                    expected[victim - 1] -= 2
                else:
                    # Syphon Mind: each opponent discards, caster spends one and draws three.
                    expected = [n + (2 if i == 3 else -1) for i, n in enumerate(before, 1)]
                assert after == expected, (card, victim, before, after, expected)


def constructed_boundaries():
    with tempfile.TemporaryDirectory() as d:
        path = Path(d)/"invalid.json"
        for seats, size, event, giant in (
            (2, 100, "", False), (6, 100, "", False),
            (3, 60, "", False), (5, 60, "", False),
            (5, 100, "god-of-mischief", False), (3, 100, "", True),
        ):
            deck_list = registered({PLAINS:size-1}, DOG)
            start = dict(session="command", firstPlayerSeat=1, seed=123, formatId="commander",
                         startingLife=60 if event else 40, aiSeats=[], decks=[deck_list]*seats,
                         commanderEvent=event, twoHeadedGiant=giant)
            path.write_text(json.dumps(start), encoding="utf8")
            result = subprocess.run([WORKER,path], input="", capture_output=True, encoding="utf8",
                                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0), cwd=d, timeout=20)
            expected = "100" if size == 60 else "双头巨人" if giant else "四名" if event else "席位"
            assert result.returncode == 1 and expected in result.stderr and "panic" not in result.stderr, (
                seats, size, event, giant, result.stderr[:200])


def constructed_table(seats):
    # Yargle deals 27 commander damage to each opponent. No concessions.
    swamp = "10E/372"
    a = registered({swamp: 99}, "DOM/113")
    with game([a]*seats, first=seats) as t:
        assert all(p["life"] == 40 for p in t.view["players"])
        for i in range(5):
            t.main(1+i*seats, seats)
            t.play(swamp)
        t.choose(key(t.player(seats)["commanders"][0]))
        for victim in range(seats-1, 0, -1):
            for hit in range(1, 4):
                t.advance(lambda: t.request["kind"]=="InputAttack" and t.seat==seats)
                attacker = next(c for c in t.player(seats)["battlefield"] if c.get("commander"))
                legal = {int(k.split(":")[-1]) for k in t.options if k.startswith(f"attack:{attacker['id']}:player:")}
                assert legal == set(range(1, victim+1)), legal
                t.choose(f"attack:{attacker['id']}:player:{victim}")
                t.choose("ok")
                t.advance(lambda: t.frame.get("winnerSeat") or t.view["phase"]=="MAIN2")
                assert t.player(victim)["life"] == 40-9*hit
                assert t.player(victim)["eliminated"] == (hit==3)
        assert t.frame["winnerSeat"] == seats
    dog = registered({PLAINS:99}, DOG)
    with game([dog]*seats, first=seats, ai=list(range(1,seats))) as t:
        t.main(1,seats)
        t.play(PLAINS)
        t.choose(key(t.player(seats)["commanders"][0]))
        t.main(1+seats,seats)
        assert all(p["commanderCastCounts"] == [1] for p in t.view["players"])


def mixed():
    a = registered({PLAINS:99}, DOG)
    with game([a]*4, first=3, ai=[1,2,4]) as t:
        t.main(1,3)
        t.play(PLAINS)
        t.choose(key(t.player(3)["commanders"][0]))
        t.main(5,3)
        assert all(p["commanderCastCounts"] == [1] for p in t.view["players"])
    with game([a,a],first=2) as t:
        t.main(1,2)
        assert t.player(2)["life"] == 20
        t.play(PLAINS)
        t.choose(key(t.player(2)["commanders"][0]))
        assert t.player(2)["commanderCastCounts"] == [1]


def jeska_loyalty(*, players=(2, 4), mixed_targets=False):
    # Jeska counts casts by her controller, including her own cast from command.
    # A Jeska cast from hand with no prior commander cast must die with zero loyalty.
    rograkh, jeska = "CMR/197", "CMR/186"
    for seats, prior in product(players, (False, True)):
        draft = seats == 4
        if mixed_targets and not (draft and prior):
            continue
        if draft:
            ours = registered({MOUNTAIN: 58}, rograkh, jeska)
            rival = registered({MOUNTAIN: 59}, rograkh)
        else:
            ours = registered({MOUNTAIN: 98, jeska: 1}, rograkh)
            ours["mainOrder"] = [jeska] + [MOUNTAIN] * 98
            rival = registered({MOUNTAIN: 99}, rograkh)
        with game([ours] + [rival] * (seats - 1), saved=True, commander_draft=draft) as t:
            t.main(1, 1)
            t.play(MOUNTAIN)
            if prior:
                t.choose(key(t.player(1)["commanders"][0]))
            # Another seat's cast must not contribute to our loyalty.
            t.main(2, 2)
            t.choose(key(t.player(2)["commanders"][0]))
            for turn in (1 + seats, 1 + 2 * seats):
                t.main(turn, 1)
                t.play(MOUNTAIN)
            if draft:
                t.choose(key(next(c for c in t.player(1)["commanders"] if c["printingKey"] == jeska)))
            else:
                t.play(jeska)
            assert t.view["stackCount"] == 1
            t.main(turn, 1)
            owner = t.player(1)
            assert owner["commanderCastCounts"] == ([int(prior), 1] if draft else [int(prior)])
            assert t.player(2)["commanderCastCounts"] == [1]
            expected = int(prior) + int(draft)
            if not expected:
                assert [c["printingKey"] for c in owner["graveyardCards"]] == [jeska]
                continue
            walkers = [c for c in owner["battlefield"] if c["printingKey"] == jeska]
            assert len(walkers) == 1, (seats, prior, expected, [c["printingKey"] for c in owner["graveyardCards"]])
            walker = walkers[0]
            assert walker["loyalty"] == expected, (seats, prior, walker["loyalty"], expected)
            assert [(c["kind"], c["count"]) for c in walker["counters"]] == [("LOYALTY", expected)]
            t.choose(key(walker))
            t.choose("choice:1")
            assert t.request["kind"] == "dialog" and f"choice:{expected + 1}" not in t.options
            if mixed_targets:
                # Two different objects with the same name and one player.
                # Both deaths offer their owners an independent zone choice.
                t.choose("choice:1")
                assert key(next(c for c in owner["battlefield"] if c["land"])) not in t.options
                for seat in (1, 2):
                    t.choose(key(next(c for c in t.player(seat)["battlefield"] if c["printingKey"] == rograkh)))
                t.choose("player:4")
                assert t.request["selectedCount"] == 3
                t.choose("ok")
                for seat in (1, 2):
                    t.advance(lambda: t.request["kind"] == "dialog")
                    assert t.seat == seat and t.options["choice:0"] == "移回统帅区"
                    t.choose("choice:0")
                t.main(turn, 1)
                assert t.player(4)["life"] == 39
                assert next(c for c in t.player(1)["battlefield"] if c["printingKey"] == jeska)["loyalty"] == 1
                assert all(t.player(i)["commanders"][0]["printingKey"] == rograkh for i in (1, 2))
                continue
            t.choose(f"choice:{expected}")
            for victim in range(2, seats + 1):
                t.choose(f"player:{victim}")
            t.choose("ok")
            if draft:
                assert t.seat == 1 and t.options["choice:0"] == "移回统帅区"
                t.choose("choice:0")
            assert t.view["stackCount"] == 1
            t.main(turn, 1)
            destination = "commanders" if draft else "graveyardCards"
            assert any(c["printingKey"] == jeska for c in t.player(1)[destination])
            life = 40 if draft else 20
            assert [p["life"] for p in t.view["players"]] == [life] + [life - expected] * (seats - 1)


def chandra_loyalty():
    # Chandra shares Jeska's -X picker but allows only two targets.
    rograkh, chandra = "CMR/197", "MOM/134"
    for seats in (2, 4):
        draft = seats == 4
        size = 59 if draft else 99
        ours = registered({MOUNTAIN: size - 1, chandra: 1}, rograkh)
        ours["mainOrder"] = [chandra] + [MOUNTAIN] * (size - 1)
        rival = registered({MOUNTAIN: size}, rograkh)
        with game([ours] + [rival] * (seats - 1), saved=True, commander_draft=draft) as t:
            for turn in range(1, 1 + seats * 6, seats):
                t.main(turn, 1)
                t.play(MOUNTAIN)
                if turn == 1:
                    t.choose(key(t.player(1)["commanders"][0]))
            t.play(chandra)
            t.main(turn, 1)
            def walker():
                return next(c for c in t.player(1)["battlefield"] if c["printingKey"] == chandra)
            loyalty = walker()["loyalty"]
            x = 2 if draft else 1
            for amount in (0, x):
                t.choose(key(walker()))
                t.choose("choice:2")
                assert set(t.options) == {"cancel"} | {f"choice:{i}" for i in range(loyalty + 1)}
                t.choose(f"choice:{amount}")
                assert t.request["kind"] == "InputSelectTargets" and t.request["maxCount"] == 2
                assert t.request["minCount"] == 0 and t.request["sourceCardId"] == walker()["id"]
                t.choose("player:2")
                if amount == 0:
                    t.choose("player:2")
                    assert t.request["selectedCount"] == 0
                    t.choose("cancel")
                    assert not t.view["stackCount"] and walker()["loyalty"] == loyalty
            if draft:
                t.choose("player:3")
                assert set(t.options) == {"player:2", "player:3", "ok", "cancel"}
            t.choose("ok")
            t.main(turn, 1)
            assert walker()["loyalty"] == loyalty - x
            assert [p["life"] for p in t.view["players"]] == ([40, 38, 38, 40] if draft else [20, 19])


def skull_storm(*, players=(2, 4)):
    # Each copy and the original must make an independent sacrifice check per opponent.
    # Seat two in multiplayer has one Hawk, so only that seat skips the first life loss.
    swamp, storm, hawk = "10E/372", "C18/18", "10E/50"
    rograkh, miara = "CMR/197", "CMR/133"
    for seats in players:
        casts = 2 if seats == 4 else 0
        generals = (rograkh, miara) if seats == 4 else (miara,)
        lands = 99 - len(generals)
        ours = registered({swamp: lands, storm: 1}, *generals)
        ours["mainOrder"] = [swamp] * 8 + [storm] + [swamp] * (lands - 8)
        rival = registered({PLAINS: 99}, DOG)
        decks = [ours] + [rival] * (seats - 1)
        if seats == 4:
            decks[1] = registered({PLAINS: 98, hawk: 1}, DOG)
            decks[1]["mainOrder"] = [hawk] + [PLAINS] * 98
        with game(decks, saved=True) as t:
            for i in range(9):
                turn = 1 + seats * i
                t.main(turn, 1)
                t.play(swamp)
                if i < casts:
                    t.choose(key(t.player(1)["commanders"][0]))
                if i == 0 and seats == 4:
                    t.main(2, 2)
                    t.play(PLAINS)
                    t.play(hawk)
                if i == 2 and seats == 4:
                    # Start one opponent on odd life to distinguish both rounding directions.
                    t.advance(lambda: t.seat == 1 and t.request["kind"] == "InputAttack")
                    elf = next(c for c in t.player(1)["battlefield"] if c["printingKey"] == miara)
                    t.choose(f"attack:{elf['id']}:player:3")
                    t.choose("ok")
            assert sum(t.player(1)["commanderCastCounts"]) == casts
            if seats == 4:
                assert any(c["printingKey"] == hawk for c in t.player(2)["battlefield"])
                assert [p["life"] for p in t.view["players"]] == [40, 40, 39, 40]
            t.play(storm)
            assert t.view["stackCount"] == 2
            for seat in range(1, seats + 1):
                assert t.seat == seat
                t.choose("ok")
            assert t.view["stackCount"] == casts + 1, (casts, t.view["stackCount"])
            rounds = ([40, 40, 19, 20], [40, 20, 9, 10], [40, 10, 4, 5]) if seats == 4 else ([20, 10],)
            for remaining, expected in zip(range(casts, -1, -1), rounds):
                t.advance(lambda: t.request["kind"] == "InputPassPriority" and t.view["stackCount"] == remaining)
                life = [p["life"] for p in t.view["players"]]
                assert life == expected, (casts, remaining, life, expected)
                if seats == 4:
                    assert any(c["printingKey"] == hawk for c in t.player(2)["graveyardCards"])
            t.main(turn, 1)
            assert [c["printingKey"] for c in t.player(1)["graveyardCards"]] == [storm]


def legendary_commander():
    # The two Discover windows count the mana actually paid, including tax.
    forest = "10E/380"
    order = [MOUNTAIN, forest] * 3 + ["CMR/197"] + [MOUNTAIN] * 3
    order += ["DCI/61"] + [MOUNTAIN] * 2 + ["10E/298"] + [MOUNTAIN] * 85
    a = registered(dict(Counter(order)), "MBC/34")
    a["mainOrder"] = order
    b = registered({PLAINS: 99}, DOG)
    for seats in (2, 4):
        with game([a] + [b] * (seats - 1), saved=True) as t:
            for i, land in enumerate((MOUNTAIN, forest, MOUNTAIN, MOUNTAIN, MOUNTAIN)):
                turn = 1 + seats * i
                t.main(turn, 1)
                t.play(land)
                commander = key(t.player(1)["commanders"][0])
                if i == 2:
                    assert commander not in t.options
                    t.play("CMR/197")
                    t.main(turn, 1)
                if i not in (2, 4):
                    assert commander not in t.options
                    continue
                t.choose(commander)
                assert t.view["stackCount"] == 1
                assert sum(c["tapped"] for c in t.player(1)["battlefield"]) == i + 1
                t.advance(lambda: t.request["kind"] == "dialog")
                assert t.options == {"choice:0": "移回统帅区", "choice:1": "留在坟墓场"}, t.request
                assert t.player(1)["commanderCastCounts"] == [i // 2]
                found = "DCI/61" if i == 2 else "10E/298"
                assert [c["printingKey"] for c in t.player(1)["exileCards"]] == [found]
                t.choose("choice:0" if i == 2 else "choice:1")
                zone = "commanders" if i == 2 else "graveyardCards"
                assert [c["printingKey"] for c in t.player(1)[zone]] == ["MBC/34"]
                assert key(t.player(1)["exileCards"][0]) in t.options
                t.choose("ok")
                assert any(c["printingKey"] == found for c in t.player(1)["hand"])


def legendary_hand():
    # An opponent's Isamaru, a commander outside the battlefield, and
    # our nonlegendary Memnite cannot enable either legendary spell.
    swamp, walker, instant, sorcery = "10E/372", "MBC/26", "LTR/356", "CMR/415"
    order = [MOUNTAIN, swamp, swamp, "DCI/61", walker, instant, sorcery] + [MOUNTAIN] * 92
    a = registered(dict(Counter(order)), "V14/4")
    a["mainOrder"] = order
    b = registered({PLAINS: 99}, DOG)
    with game([a, b], saved=True) as t:
        for i, land in enumerate((MOUNTAIN, swamp, swamp, MOUNTAIN)):
            t.main(1 + 2 * i, 1)
            t.play(land)
            if i == 0:
                t.play("DCI/61")
                t.main(2, 2)
                t.play(PLAINS)
                t.choose(key(t.player(2)["commanders"][0]))
        spells = {key(c) for c in t.player(1)["hand"] if c["printingKey"] in (instant, sorcery)}
        assert len(spells) == 2 and spells.isdisjoint(t.options)
        assert t.player(2)["battlefield"][-1]["printingKey"] == DOG
        t.play(walker)
        t.main(9, 1)
        assert spells <= set(t.options)
        t.play(instant)
        assert t.request["kind"] == "InputSelectTargets"
        target = key(next(c for c in t.player(2)["battlefield"] if c["printingKey"] == DOG))
        assert target in t.options


if __name__ == "__main__":
    from land_smoke import KEYS
    from check_commander_pair import verify_pair
    commander_draft_opening()
    jeska_loyalty()
    jeska_loyalty(mixed_targets=True)
    chandra_loyalty()
    skull_storm()
    legendary_commander()
    legendary_hand()
    verify_pair(2)
    verify_pair(4)
    check_tower(KEYS["Command Tower"])
    check_signet()
    bounce(False)
    bounce(True)
    damage()
    constructed_boundaries()
    for seats in (3, 5):
        constructed_table(seats)
    mixed()
    four_way_targets()
    print("PASS commander, tax, redirects, 3-5 seats, size restrictions, damage, AI and duel")
