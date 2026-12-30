"""Offline expedition battles. Use the regular match protocol and real seats."""
from contextlib import contextmanager
from pathlib import Path
import json
import subprocess
import tempfile

from commander_smoke import Match, registered, DOG, PLAINS, key
from smoke import WORKER


@contextmanager
def game(decks,first=1,ai=(),seed=819,*,expedition):
    with tempfile.TemporaryDirectory() as d:
        path=Path(d)/"start.json"
        path.write_text(json.dumps(dict(session="command",firstPlayerSeat=first,seed=seed,
            startingLife=20,formatId="expedition",aiSeats=ai,decks=decks,expedition=expedition)),encoding="utf8")
        with subprocess.Popen([WORKER,path],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                              text=True,encoding="utf8",cwd=d) as proc:
            try:
                yield Match(proc,2)
            finally:
                if proc.poll() is None:
                    proc.communicate('{"type":"shutdown","session":"command"}\n', timeout=8)


def campaign(plane=None, insight=False):
    return dict(ownLife=17, enemyLife=49, plane=plane, enemyExtraCards=int(insight),
                traits=["rogue_cursed_insight.txt"] if insight else [])


def opening(first):
    decks=[registered({PLAINS:n},DOG) for n in (26,42)]
    with game(decks, first=first, expedition=campaign(insight=True)) as t:
        assert not t.view.get("planechase")
        for p,life,cards in [(1,17,7),(2,49,8)]:
            seat=t.player(p)
            assert seat["life"]==life and seat["handCount"]==cards
            assert seat["commanders"][0]["printingKey"]==DOG
        t.advance(lambda:t.seat==2 and "keep" in t.options)
        t.choose("again")
        assert t.player(2)["handCount"]==8
        t.advance(lambda:t.request["kind"]=="InputLondonMulligan")
        assert t.seat==2 and t.request["remainingCount"]==1
        t.choose(next(o for o in t.options if o.startswith("card:")))
        t.choose("ok")
        assert t.player(2)["handCount"]==7
        t.main(1,first)
        assert t.player(first)["life"]==(17 if first==1 else 49)
        t.play(PLAINS)
        t.main(1,first)
        t.choose(key(t.player(first)["commanders"][0]))
        t.main(1,first)
        assert any(c.get("commander") for c in t.player(first)["battlefield"])
        t.send(dict(type="concede",seat=3-first))
        assert t.frame["winnerSeat"]==first


def victory():
    setup=campaign()
    setup["enemyLife"]=4
    decks=[registered({PLAINS:30},DOG)]*2
    with game(decks,expedition=setup) as t:
        t.main(1,1)
        t.play(PLAINS)
        t.main(1,1)
        t.choose(key(t.player(1)["commanders"][0]))
        for turn in (3,5):
            t.advance(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
            assert t.view["turn"]==turn
            t.choose("attack-all")
            t.choose("ok")
            if turn==3:
                t.advance(lambda:t.view["phase"]=="MAIN2")
                assert t.player(2)["life"]==2
        t.advance(lambda:t.frame.get("winnerSeat")==1)
        assert t.player(1)["life"]==17


def enemy_turn():
    with game([registered({PLAINS:30},DOG)]*2,expedition=campaign(),first=2,ai=[2]) as t:
        t.main(2,1)
        assert any(c.get("commander") for c in t.player(2)["battlefield"])
        assert t.view["players"][1]["hand"]==[]
        t.send(dict(type="concede",seat=1))
        assert t.frame["winnerSeat"]==2


def planes():
    path=Path(__file__).resolve().parents[2]/"Assets/StreamingAssets/expedition-catalog.json"
    planes=[entry["plane"] for entry in json.loads(path.read_text(encoding="utf-8-sig"))["planes"]]
    assert len(planes)==len(set(planes))==29
    decks=[registered({PLAINS:30},DOG)]*2
    for plane in planes:
        with game(decks, expedition=campaign(plane)) as t:
            t.advance(lambda:t.view.get("planarCards"))
            for view in t.views:
                assert view["planechase"] and view["planarShared"] and len(view["planarCards"])==1
                assert view["planarCards"][0]["name"]==plane, (plane,view["planarCards"][0]["name"])
                assert view["planarCards"][0]["printingKey"]


def die(seed,outcome):
    with game([registered({PLAINS:30},DOG)]*2,expedition=campaign("Stronghold Furnace"),seed=seed) as t:
        t.main(1,1)
        die="card:"+str(t.view["planarDieId"])
        plane=t.view["planarCards"][0]
        t.choose(die)
        if outcome=='chaos':
            t.advance(lambda:t.request['kind']=='InputSelectTargets')
            t.choose('player:2')
        t.main(1,1)
        assert t.player(2)["life"]==(47 if outcome=="chaos" else 49)
        for v in t.views:
            assert v["planarLastRoll"]==[1,outcome] and v["planarDieCost"]==1
            new=v["planarCards"][0]
            assert (new["id"]!=plane["id"])==(outcome=="planeswalk")
            assert new["printingKey"]==plane["printingKey"]


def short_library():
    # The campaign editor allows removing down to a single card. The user
    # can keep it, then loses to the failed draw at the first state check.
    with game([registered({PLAINS:1},DOG),registered({PLAINS:30},DOG)],expedition=campaign()) as t:
        assert t.player(1)["handCount"]==1
        t.choose("keep")
        t.choose("keep")
        assert t.frame["winnerSeat"]==2


def settlement():
    """Unity's one-shot ABI, including UTF-8 carry names and deterministic tie handling."""
    import hashlib
    digest = hashlib.sha256()
    def resolve(**data):
        p = subprocess.run([WORKER, "--expedition-result"],
                           input=json.dumps(data, ensure_ascii=False).encode(),
                           capture_output=True, check=True, timeout=10)
        result = json.loads(p.stdout)
        digest.update(json.dumps(result, sort_keys=True).encode())
        assert result["id"] == data["id"] and result["keep"] == [1]
        return result

    def trait(key, value=0, used=False, charges=None):
        return dict(key=key, value=value, used=used, charges=charges)

    for kind, gold, echoes in (("NORMAL", 20, 1), ("ELITE", 30, 2), ("BOSS", 40, 3)):
        for rank in range(1, 5):
            for life in (-1, 1, 19, 44):
                args = dict(id="远征-1", node=kind, life=life, maxLife=20, offersOnly=False,
                            traits=[trait("RELIC_OF_WEALTH"), trait("RELIC_OF_REGENERATION"),
                                    trait("CONTINUUM_ENGINE", 5 * min(rank, 3)),
                                    trait("RESTORATION_CHAMBER", rank * 2),
                                    trait("MEMORY_CACHE", 1), trait("TOLARIAN_ARCHIVE", 1),
                                    trait("one", used=True, charges=1), trait("two", used=True, charges=2)],
                            carry=["石头", "指挥塔"], survivors=["指挥塔"],
                            draws=[20, 10, 10, 30, 40, 50], mythic=[False]*5 + [True])
                won = resolve(winner=1, **args)
                assert (won["state"], won["gold"], won["echoes"]) == ("reward", gold + 3, echoes)
                assert won["life"] == min(20, max(1, life) + 5 + 2 * rank)
                assert won["offers"] == [1, 2, 0, 3, 5] and won["picks"] == 2
                assert won["spent"] == [6, 7] and won["removed"] == [6]
                revived = resolve(winner=2, **args)
                assert (revived["state"], revived["gold"], revived["life"]) == ("revived", 3, min(rank, 3)*5)
                assert not revived["offers"] and sorted(revived["removed"]) == [2, 6]
                args["traits"].pop(2)
                lost = resolve(winner=2, **args)
                assert (lost["state"], lost["gold"], lost["echoes"]) == ("lost", 3, 0)
                assert not lost["offers"]
    print("PASS expedition settlement: 144 cases", digest.hexdigest())


if __name__=="__main__":
    settlement()
    opening(1)
    opening(2)
    short_library()
    victory()
    enemy_turn()
    planes()
    die(1,"blank")
    die(6,"planeswalk")
    die(17,"chaos")
    print("PASS expedition: life, curse, redraw, small decks, commander combat, AI, all 29 planes and three roll outcomes")
