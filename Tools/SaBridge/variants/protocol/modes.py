"""Real protocol actions for planes, schemes, avatars and conspiracies.

Calibrate shuffled slot numbers using public play only. Calibration uses a
fixed deck size, seed, seat count, and main decks. The selected printing
then replaces the occupant of the observed slot in a fresh real game.
"""
from functools import lru_cache
from wire import (INDEX, ROWS, KEYS, NAMES, cards, config, entries, key, launch, main,
                  printed, public_stack, quiet, same)

ROCK = "Memnite"
SEED = 819
BOSS = 2


def physicals(kind, count, exclude=()):
    return [r["printings"][0] for r in ROWS if r["kind"]==kind and r["name"] not in exclude][:count]


def replace(pool, slot, k):
    if not k:
        return pool
    result = list(pool)
    for i, p in enumerate(pool):
        if INDEX[p]["name"] == INDEX[k]["name"]:
            result[i] = result[slot]
            break
    result[slot] = k
    return result


def die(t):
    views = t.views
    value = t.view["planarDieId"]
    assert value > 0 and all(v["planechase"] and v["planarDieId"] == value for v in views)
    assert all(c["id"] != value for c in t.view["planarCards"])
    return "card:" + str(value)


def roll(t, proof):
    serial = (t.view.get("planarLastRoll") or [0])[0]
    t.choose(die(t))
    t.reach(lambda: (t.view.get("planarLastRoll") or [0])[0] > serial,limit=80)
    latest = t.view["planarLastRoll"]
    assert latest[0] == serial+1 and latest[1] in {"blank","chaos","planeswalk"}, latest
    assert all(v["planarLastRoll"] == latest for v in t.views)
    proof.setdefault("die", []).append(latest)


def planes(t):
    cards = t.view["planarCards"]
    assert all(v["planarCards"] == cards for v in t.views)
    for c in cards:
        k = c["printingKey"]
        assert INDEX[k]["kind"] in ("Plane", "Phenomenon")
        printed(c,k)
    return [c["printingKey"] for c in cards]


def planar(keys, seats=2, personal=False):
    ds = [cards({"Island":60}) for _ in range(seats)]
    for d in ds[:seats if personal else 1]:
        d["planes"] = entries(keys)
    return config(ds,seed=SEED)


def walk(t, first, target=None):
    rolls = 0
    for _ in range(1400):
        now = planes(t)
        for p in now:
            if p != first:
                return p, rolls
        if target and public_stack(t,target):
            return target, rolls
        if main(t,t.seat) and die(t) in t.options:
            if not rolls:
                assert t.view["planarDieCost"] == 0
            rolls += 1
            roll(t,t.proof)
        else:
            t.step()
    raise AssertionError(("never planeswalked", first, rolls))


def suite_planes():
    # A shared deck avoids seat-dependent next-card rotation in calibration.
    return physicals("Plane",40)


@lru_cache(None)
def plane_slots():
    base = suite_planes()
    with launch(planar(base), {}) as t:
        t.reach(lambda: bool(t.view.get("planarCards")))
        first, = planes(t)
        next_plane, rolls = walk(t, first)
        assert rolls and first != next_plane
        return base.index(first), base.index(next_plane)


def plane(k, proof):
    a,b = plane_slots()
    is_phenom = INDEX[k]["kind"] == "Phenomenon"
    slot = b if is_phenom else a
    deck = replace(suite_planes(),slot,k)
    proof["slot"] = slot
    with launch(planar(deck), proof) as t:
        t.reach(lambda: bool(t.view.get("planarCards")))
        first, = planes(t)
        assert first == deck[a]
        assert all(v["planarShared"] and sum(v["planarDeckCounts"]) == len(deck)-1 for v in t.views)
        proof["startPlane"] = first
        if is_phenom:
            encountered, rolls = walk(t, first, k)
            assert rolls and encountered == k
            proof["rolls"] = rolls
            observed = public_stack(t,k) or k in planes(t)
            assert observed
            t.reach(lambda: bool(planes(t)) and all(INDEX[p]["kind"]=="Plane" for p in planes(t))
                    and k not in planes(t) and quiet(t), limit=400)
            proof["after"] = planes(t)
        else:
            t.reach(lambda: main(t))
            assert first == k
            if INDEX[k]["name"] == "Lair of the Ashen Idol":
                # Upkeep requires a sacrifice. With only Islands the active
                # player must planeswalk before they ever get to roll.
                assert k not in planes(t) and len(planes(t)) == 1 and t.view["turn"] == 1
                proof["forcedDeparture"] = planes(t)
            else:
                assert k in planes(t)
            if INDEX[k]["name"] == "Talon Gates":
                assert "card:" + str(t.view["planarCards"][0]["id"]) in t.options
            assert t.view["planarDieCost"] == 0 and die(t) in t.options
            roll(t,proof)
            t.reach(lambda: quiet(t),limit=180)
            assert t.view["planarDieCost"] == 1
            proof["after"] = planes(t)
            proof["rolls"] = 1


def scheme_config(keys, seats=4):
    ds = [cards({ROCK:20,"Forest":40}) for _ in range(seats)]
    ds[BOSS-1]["schemes"] = entries(keys)
    return config(ds,first=1,seed=SEED)


def command(t, seat, kind):
    return [c for c in t.player(seat)["commandCards"] if c.get("markerKind")==kind]


def find_scheme(t):
    shown = command(t,BOSS,"scheme")
    if shown:
        return shown[0]["printingKey"]
    return next((s["source"]["printingKey"] for s in t.view["stackItems"]
                 if INDEX.get(s["source"].get("printingKey"),{}).get("kind")=="Scheme"), None)


@lru_cache(None)
def scheme_slot():
    pool = physicals("Scheme",20)
    with launch(scheme_config(pool),{}) as t:
        t.reach(lambda: bool(find_scheme(t)))
        return pool.index(find_scheme(t))


def populated_scheme(t, opening):
    # With no permanents a compulsory targeted scheme is abandoned before
    # the next priority window. Use real first turns to supply legal targets.
    t.reach(lambda: bool(find_scheme(t)))
    assert find_scheme(t) == opening
    t.reach(lambda: main(t, BOSS))
    seen = set()
    for _ in range(400):
        if t.view["turnSeat"] == BOSS and t.view["turn"] > 1 and find_scheme(t):
            assert BOSS in seen and len(seen) >= 2
            return find_scheme(t)
        if main(t, t.seat) and t.seat not in seen:
            player = t.player(t.seat)
            card = next((c for c in player["hand"] if c["name"] == ROCK and key(c) in t.options), None)
            if card:
                seen.add(t.seat)
                t.choose(key(card))
                continue
        t.step()
    raise AssertionError(("no second scheme", seen, t.steps))


@lru_cache(None)
def populated_slot():
    pool = replace(physicals("Scheme", 20), scheme_slot(), NAMES["A Display of My Dark Power"]["printings"][0])
    with launch(scheme_config(pool), {}) as t:
        second = populated_scheme(t, pool[scheme_slot()])
        assert second != pool[scheme_slot()]
        return tuple(pool), pool.index(second)


def scheme(k,proof):
    slot = scheme_slot()
    proof["slot"] = slot
    populated = INDEX[k]["name"] in {"Your Will Is Not Your Own", "Make Yourself Useful", "Ignite the Cloneforge!", "What's Yours Is Now Mine"}
    if populated:
        pool, slot = populated_slot()
        proof["slot"] = slot
        proof["populated"] = True
    else:
        pool = physicals("Scheme",20)
    cfg = scheme_config(replace(pool,slot,k))
    with launch(cfg,proof) as t:
        for v in t.views:
            assert v["firstPlayerSeat"] == v["archenemySeat"] == BOSS
            assert [p["life"] for p in v["players"]] == [20,40,20,20]
            heroes = {p["team"] for p in v["players"] if p["seat"] != BOSS}
            assert len(heroes)==1 and v["players"][BOSS-1]["team"] not in heroes
            assert [p["schemeDeckCount"] for p in v["players"]] == [0,20,0,0]
        if populated:
            assert populated_scheme(t, pool[scheme_slot()]) == k
        else:
            t.reach(lambda: bool(find_scheme(t)))
        assert find_scheme(t) == k and t.view["turnSeat"] == BOSS
        assert all(v["players"][BOSS-1]["schemeDeckCount"] == 19 for v in t.views)
        if command(t,BOSS,"scheme"):
            face = same(t,"commandCards",BOSS,k)
            assert face["markerKind"] == "scheme"
            proof["publicCard"] = True
        else:
            assert public_stack(t,k)
            proof["publicStack"] = True
        t.reach(lambda: quiet(t),limit=240)
        proof["after"] = [p["life"] for p in t.view["players"]]


def vanguard(k,proof,seats=2):
    row=INDEX[k]
    decks=[cards({"Forest":40,ROCK:20}) for _ in range(seats)]
    decks[0]["vanguards"]=entries([k])
    with launch(config(decks),proof) as t:
        t.reach(lambda: t.request["kind"] in ("InputMulligan","InputLondonMulligan"))
        face = same(t,"commandCards",1,k)
        assert face["markerKind"]=="vanguard"
        for v in t.views:
            p, foe = v["players"][:2]
            assert (p["life"],p["handCount"]) == (20+row["life"],7+row["hand"]), p["handCount"]
            assert (foe["life"],foe["handCount"]) == (20,7)
        proof["opening"]=[t.player(1)["life"],t.player(1)["handCount"]]
        t.reach(lambda: main(t),limit=240)
        assert same(t,"commandCards",1,k)["id"]==face["id"]
        if any(c["name"]=="Forest" and key(c) in t.options for c in t.player(1)["hand"]):
            t.play(KEYS["Forest"])
            t.reach(lambda: main(t),limit=140)
            proof["playedLand"]=True


def agenda_names(r):
    if "SVar:ConspiracySetup:DoubleAgenda" in r["script"]:
        return [ROCK, "Ornithopter"]
    if "SVar:ConspiracySetup:HiddenAgenda" in r["script"]:
        return [ROCK]
    return []


def conspiracy(k,proof,seats=2):
    row=INDEX[k]
    names=agenda_names(row)
    own=cards({ROCK:20,"Ornithopter":20})
    own.update(conspiracies=entries([k]),conspiracyNames=[{"names":names}])
    ds=[own]+[cards({"Island":40}) for _ in range(seats-1)]
    with launch(config(ds,fmt="draft",first=2 if row["name"]=="Power Play" else 1),proof) as t:
        if row["name"]=="Backup Plan":
            t.reach(lambda: "choice:1" in t.options)
            assert t.seat==1 and "起手" in t.request["message"]
            t.choose("choice:1")
            proof["openingGroup"]=2
        if row["name"]=="Sovereign's Realm":
            t.reach(lambda: t.request["kind"]=="InputMulligan")
            assert t.player(1)["handCount"]==5
        t.reach(lambda: main(t))
        if row["name"]=="Power Play":
            assert t.view["firstPlayerSeat"]==1 and t.view["turn"]==1
        if names:
            face,=command(t,1,"conspiracy")
            assert face["faceDown"] and face["printingKey"]==k and face["name"]==row["name"]
            assert face["namedCards"]==names
            for v in t.views[1:]:
                hidden,=[c for c in v["players"][0]["commandCards"] if c.get("markerKind")=="conspiracy"]
                assert hidden["faceDown"] and hidden["name"]=="隐藏议程"
                assert not hidden.get("printingKey") and not hidden.get("namedCards")
                assert not hidden.get("knownFaceName") and not hidden.get("knownFacePrintingKey")
                assert k not in json_text(v) and row["name"] not in json_text(v)
            action=key(face)
            turn=t.view["turn"]
            assert action in t.options
            assert face in t.view["playableCommand"]
            assert not any(v.get("playableCommand") for v in t.views[1:])
            t.reject(action,seat=2)
            t.choose(action)
            assert main(t) and t.view["turn"]==turn
            proof["hiddenUntilReveal"]=True
        public = same(t,"commandCards",1,k)
        assert public["markerKind"]=="conspiracy" and not public.get("faceDown")
        if names:
            assert public["namedCards"]==names
            assert key(public) not in t.options
            t.play(KEYS[ROCK])
            t.reach(lambda: main(t))
            body,=[c for c in t.player(1)["battlefield"] if c["name"]==ROCK]
            if row["name"]=="Immediate Action":
                assert "HASTE" in body["keywords"]
            if row["name"]=="Muzzio's Preparations":
                assert body["power"]==body["toughness"]==2
            proof["playedNamedCard"]=ROCK
        if row["name"] in {"Hold the Perimeter","Sentinel Dispatch"}:
            assert any(c["creature"] for c in t.player(1)["battlefield"])
            proof["result"]="first upkeep token"


def json_text(value):
    import json
    return json.dumps(value,ensure_ascii=False)


def cases():
    p=physicals("Plane",40)
    ph=physicals("Phenomenon",5)
    sc=physicals("Scheme",20)
    v=physicals("Vanguard",2)
    hidden=NAMES["Immediate Action"]["printings"][0]
    def one(**kwargs):
        return config([dict(cards({"Island":60}),**kwargs),cards({"Island":60})])
    yield "short-plane",planar(p[:-1]),"时空牌库须有"
    yield "short-personal",planar(p[:9],personal=True),"时空牌库须有"
    yield "duplicate-plane",planar(p+[p[0]]),"时空牌库不能有同名牌"
    yield "excess-phenomena",planar(p+ph),"现象过多"
    yield "short-scheme",scheme_config(sc[:-1]),"邪计牌库须有"
    yield "three-schemes",scheme_config(sc+[sc[0]]*2),"同名邪计"
    both=scheme_config(sc)
    both["decks"][0]["schemes"]=entries(sc)
    yield "two-bosses",both,"只有一个席位"
    yield "two-vanguards",one(vanguards=entries(v)),"每席至多"
    yield "missing-agenda",one(conspiracies=entries([hidden])),"诡局登记失败"
    yield "extra-agenda",one(conspiracies=entries([hidden]),conspiracyNames=[dict(names=[ROCK])]*2),"议程名称组数"
    yield "vanguard-in-plane",planar(p[:-1]+v[:1]),"不属于所选区域"


def mixed(proof):
    cfg=planar(physicals("Plane",10),seats=4,personal=True)
    cfg["decks"][0]["vanguards"]=entries(physicals("Vanguard",1))
    cfg["decks"][1]["schemes"]=entries(physicals("Scheme",20))
    cfg["decks"][2]["conspiracies"]=entries([NAMES["Immediate Action"]["printings"][0]])
    cfg["decks"][2]["conspiracyNames"]=[dict(names=["Island"])]
    with launch(cfg,proof) as t:
        assert len(t.views)==4 and t.view["firstPlayerSeat"]==BOSS
        assert not t.view["planarShared"] and len(t.view["planarDeckCounts"]) == 4
        assert t.player(BOSS)["life"]==40
        assert t.player(1)["life"]==20+INDEX[physicals("Vanguard",1)[0]]["life"]
        t.reach(lambda: main(t,BOSS),limit=240)
        assert planes(t) and command(t,1,"vanguard") and command(t,3,"conspiracy")
        assert die(t) in t.options
        t.reject(die(t),seat=1)
        roll(t,proof)
        t.reach(lambda: quiet(t))
        assert t.view["planarDieCost"]==1
        proof["combined"]=True

