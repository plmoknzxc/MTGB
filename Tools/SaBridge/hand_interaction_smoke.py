"""Exercise hand-only candidates with real casts, ETB, sacrifice and death triggers.

Use scripted opening hands with repeated Black Lotus for mana. This tests
SA gameplay protocol, not constructed legality, AI policy or Unity rendering.
"""
import argparse
import csv
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import threading
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import commander_smoke
from commander_smoke import PLAINS, game, key, registered

SUITES = ("base", "death", "spell", "response", "aura", "detach", "sweep", "mode")
CASES = Path(__file__).with_name("data") / "hand-interactions.json"
FEEDER = "Carrion Feeder"
START = ["Plains", "Soul Warden", "Black Lotus", FEEDER, "Zulaport Cutthroat", "Black Lotus"]


def candidates(args, auras):
    # Keep earlier regressions when the next matrix reclassifies a script.
    saved = json.loads(CASES.read_bytes())
    if args.suite == "aura":
        auras.update(saved["aura"])
    yield from saved[args.suite]
    if not args.matrix:
        return
    with args.matrix.open(encoding="utf-8-sig") as f:
        scope = {r["script"] for r in csv.DictReader(f) if r["scope"] == "hand-only"}
    with args.scripts.open(encoding="utf8") as cards:
        for line in cards:
            match = re.search(r', script: ("Name:(?:[^"\\]|\\.)*")', line)
            if not match:
                continue
            raw = json.loads(match[1])
            name = raw.split("\n")[0][5:]
            if name not in scope:
                continue
            attrs = dict(s.split(":", 1) for s in raw.splitlines() if ":" in s)
            if args.suite == "aura":
                outcome = aura_outcome(name, attrs)
                if outcome:
                    auras.setdefault(name, outcome)
                    yield name
            elif allowed(attrs, raw):
                yield name


def allowed(d, r):
    return ('Creature' in d.get('Types','').split()
            and re.fullmatch(r'[123]|(?:[12] )?[WUBRG]|(?:1 )?([WUBRG]) \1', d.get('ManaCost',''))
            and re.fullmatch(r'\d+\/[1-9]', d.get('PT',''))
            and not any(k in r for k in ['\nR:', '\nS:', '\nA:SP$', '\nAlternateMode:', '\nK:CARDNAME', '\nK:ETB', '\nT:']))


EXTRA = {"Bayou Groff", "Flamekin Bladewhirl", "Goldmeadow Stalwart", "Lys Alana Dignitary",
         "Sadistic Skymarcher", "Soaring Stoneglider", "Squeaking Pie Sneak", "Wren's Run Vanquisher"}


def settle(t, turn, name, *, casting=False):
    saw_spell = False
    for _ in range(64):
        kind = t.request["kind"]
        if kind == "InputPassPriority":
            assert t.view["turn"] == turn and t.view["phase"] == "MAIN1"
            if not t.view["stackCount"] and t.seat == 1:
                assert not casting or saw_spell, "no cast priority"
                return
            if casting and t.view["stackCount"]:
                saw_spell = True
            t.choose("ok")
        elif kind == "OrderAbilities":
            order = [int(k.split(":")[1]) for k in t.options if k.startswith("order:")]
            t.send(dict(type="respond", seat=t.seat, requestId=t.request["requestId"],
                        option="submit-order", order=order))
        elif kind == "InputConfirm":
            t.choose("no")
        elif kind == "dialog":
            if (name in EXTRA or "choice:0" not in t.options) and "choice:1" in t.options:
                t.choose("choice:1")
            else:
                t.choose("choice:0")
        elif kind in ("InputSelectTargets", "InputSelectCardsFromList"):
            target = next((key(c) for c in t.player(1)["battlefield"]
                           if c["name"] == name and key(c) in t.options), None)
            if "confirm-cards" in t.options and t.request.get("selectedCount", 0):
                t.choose("confirm-cards")
            elif "player:2" in t.options:
                t.choose("player:2")
            elif "player:1" in t.options:
                t.choose("player:1")
            elif "ok" in t.options:
                t.choose("ok")
            else:
                t.choose(target or next(k for k in t.options if k.startswith("card:")))
        else:
            raise AssertionError(kind)
    raise AssertionError("did not reach MAIN1")


DEATH = ["A-Heartfire Hero", "Dream Strix", "Eldrazi Repurposer", "Enduring Bondwarden",
         "Flesh Carver", "Golgari Thug", "Heartfire Hero", "Hunted Bonebrute",
         "Impulsive Pilferer", "Mister Gutsy", "Parish-Blade Trainee",
         "Phantasmal Shieldback", "Quirion Beastcaller", "Riveteers Requisitioner",
         "Sanguine Evangelist", "Steampath Charger", "Thrill-Kill Disciple",
         "Tomakul Phoenix", "Trove Tracker"]


def check_death(name, players, hand, library):
    p = players[0]
    tokens = {"Eldrazi Repurposer": ("Spawn", 2, 0, 1), "Flesh Carver": ("Horror", 1, 2, 2),
              "Sanguine Evangelist": ("Bat", 2, 1, 1), "Hunted Bonebrute": ("Dog", 2, 1, 1),
              "Impulsive Pilferer": ("Treasure", 1, None, None), "Mister Gutsy": ("Junk", 0, None, None),
              "Riveteers Requisitioner": ("Treasure", 1, None, None),
              "Thrill-Kill Disciple": ("Junk", 1, None, None)}
    if name in tokens:
        kind, count, power, toughness = tokens[name]
        owner = players[1] if name == "Hunted Bonebrute" else p
        bodies = [c for c in owner["battlefield"] if kind in c["currentType"].split()]
        assert len(bodies) == count, [c["currentType"] for c in owner["battlefield"]]
        if power is not None:
            assert all((c["power"], c["toughness"]) == (power, toughness) for c in bodies), "token P/T"
    if name in ("Trove Tracker", "Phantasmal Shieldback"):
        assert (p["handCount"], p["libraryCount"]) == (hand + 1, library - 1), "death draw"
    if name == "Golgari Thug":
        assert p["libraryCount"] == library + 1, "return to library"
    if name == "Enduring Bondwarden":
        assert any(c["name"] == "Soul Warden" and c["power"] == 2 for c in p["battlefield"]), "backup move"
    if name == "Tomakul Phoenix":
        phoenix = next(c for c in p["graveyardCards"] if c["name"] == name)
        assert (phoenix["power"], phoenix["toughness"]) == (4, 4), "perpetual stats"


# Independent expected outcomes for a targeted Giant Growth. Opponent-only and
# expensive-spell triggers serve as negative controls.
SAC = {"Frost Walker", "Gossamer Phantasm", "Illusionary Servant", "Labyrinth Guardian",
       "Phantasmal Abomination", "Phantasmal Bear", "Skulking Fugitive", "Skulking Ghost",
       "Skulking Knight", "Tar Pit Warrior"}
NO_TRIGGER = {"Mossdog", "Danitha, Spear of Agony", "Sahagin", "Blazing Bomb", "Simon, Wild Magic Sorcerer"}
ALL_COUNTER = {"Phalanx Leader", "Stirring Hopesinger"}
COUNTER = ALL_COUNTER | {"Akroan Skyguard", "Boar-q-pine", "Brigone, Soldier of Meletis",
                        "Chandra's Emberling", "Deeproot Champion", "Electrostatic Infantry", "Fabled Hero",
                        "Favored Hoplite", "Lagonna-Band Trailblazer", "Lecturing Scornmage",
                        "Molten-Core Maestro", "Satyr Hoplite", "Setessan Oathsworn",
                        "Spellgorger Weird", "War-Wing Siren", "Wingsteed Rider"}
PUMP = {
    "Akroan Line Breaker": (2, 0), "Aven Wind Mage": (1, 1), "Crackling Cyclops": (3, 0),
    "Elusive Spellfist": (1, 0), "Expressive Firedancer": (1, 1), "Festival Crasher": (2, 0),
    "Fire Urchin": (1, 0), "Kiln Fiend": (3, 0), "Nettle Guard": (0, 2), "Rehearsed Debater": (1, 1),
    "Sky Theater Strix": (1, 0), "Slickshot Show-Off": (2, 0), "TVA Bureaucrat": (1, 0), "Task Force": (0, 3),
}
DRAW = {"Triton Fortune Hunter", "Stormchaser Drake"}
DAMAGE = {"Firespitter Whelp", "Thunderdrum Soloist", "Melancholic Poet"}
TARGETED = SAC | NO_TRIGGER | COUNTER | set(PUMP) | DRAW | DAMAGE


def check_growth(t, name, ps, base, respond):
    def card(player, n):
        return next(c for c in player["battlefield"] if c["name"] == n)

    me = t.player(1)
    target = card(me, name)
    for cancel in (True, False):
        t.play(ps["Giant Growth"])
        assert key(card(me, "Forest")) not in t.options
        assert key(target) in t.options
        if cancel:
            t.choose("cancel")
            t.main(1, 1)
            assert target == card(t.player(1), name), "cancel triggered ability"
    t.choose(key(target))
    assert t.view["stackCount"] == 1 + int(name not in NO_TRIGGER), ("initial stack", t.view["stackCount"])
    if respond:
        before = t.view["stackCount"]
        assert t.seat == 1
        t.choose(key(card(me, FEEDER)))
        t.choose("choice:0")
        t.choose(key(target))
        assert t.view["stackCount"] == before + 2, "missing intervening death trigger"
    settle(t, 1, name)
    for view in t.views:
        players = view["players"]
        p = players[0]
        assert any(c["printingKey"] == ps["Giant Growth"] for c in p["graveyardCards"])
        life = [o["life"] for o in players]
        dies = int(respond or name in SAC)
        expected = [base + dies + int(name == "Melancholic Poet")] + [
            base - dies - int(name in DAMAGE)]*(len(players)-1)
        assert life == expected, (life, expected)
        assert p["handCount"] == me["handCount"] - 1 + int(name in DRAW), "draw"
        if dies:
            for n in (FEEDER, "Zulaport Cutthroat"):
                extra = int(name in ALL_COUNTER) + int(respond and n == FEEDER)
                for stat in ("power", "toughness"):
                    assert card(p, n)[stat] == card(me, n)[stat] + extra, (n, card(p, n)[stat], extra)
            assert all(c["name"] != name for c in p["battlefield"])
            assert any(c["printingKey"] == ps[name] for c in p["graveyardCards"])
            continue
        creature = card(p, name)
        count = (2 if name == "Setessan Oathsworn" else 1) if name in COUNTER else 0
        assert sum(c["count"] for c in creature.get("counters", []) if c["kind"] == "P1P1") == count, "P1P1"
        pump = PUMP.get(name, (0, 0))
        for stat, bonus in zip(("power", "toughness"), pump):
            want = target[stat] + 3 + count + bonus
            assert creature[stat] == want, (stat, creature[stat], want)
            for n in (FEEDER, "Zulaport Cutthroat"):
                assert card(p, n)[stat] == card(me, n)[stat] + int(name in ALL_COUNTER), n
    return life


def aura_outcome(name, attrs):
    if "Aura" not in attrs.get("Types", "").split() or not re.fullmatch(
            r"[123]|(?:[12] )?[WUBRG]|(?:1 )?([WUBRG]) \1", attrs.get("ManaCost", "")):
        return
    text = attrs["Oracle"].replace("\\n", "\n")
    match = re.search(r"Enchant creature(?: you control)?\nEnchanted creature gets ([+-][0-5])/([+-][0-5])", text)
    if not match:
        return
    bonus = tuple(map(int, match.groups()))
    if name == "Heroic Defiance":
        bonus = (0, 0)  # Two white and two black permanents tie for most common.
    if "for each" in text[match.end():match.end()+12] or text[match.end():].startswith(" as long as"):
        return
    bounce = "from the battlefield, return it to its owner's hand" in text or name == "Draconic Destiny"
    return (*bonus, bounce)


def check_aura(t, name, ps, base, outcome):
    dp, dt, bounce = outcome
    def card(player, n):
        return next(c for c in player["battlefield"] if c["name"] == n)

    me = t.player(1)
    target = card(me, "Savannah Lions")
    if name == "Taste for Mayhem" and me["handCount"] == 1:
        dp += 2
    t.play(ps[name])
    if t.request["kind"] == "dialog":
        t.choose("choice:0")
    assert key(card(me, "Plains")) not in t.options
    if key(target) not in t.options and t.view["stackCount"]:
        settle(t, 1, name, casting=True)
        raise AssertionError(("no target prompt", target["id"], card(t.player(1), name).get("attachedToId")))
    targets = [k for k in t.options if k.startswith("card:")]
    assert t.request["kind"] == "InputSelectTargets" and key(target) in targets, "Aura target missing"
    if name == "Demonic Ruckus":
        assert targets.index(key(target)) > 0, "must exercise a non-default target"
    t.choose(key(target))
    settle(t, 1, name, casting=True)
    if dt >= 0:
        for view in t.views:
            p = view["players"][0]
            creature = card(p, target["name"])
            aura = card(p, name)
            assert aura["attachedToId"] == creature["id"], "wrong attachment"
            effects = creature["power"], creature["toughness"]
            assert effects == (2 + dp, 1 + dt), ("stats", effects, dp, dt)
        t.choose(key(card(me, FEEDER)))
        t.choose("choice:0")
        assert key(card(t.player(1), name)) not in t.options, "Aura offered as sacrifice"
        t.choose(key(target))
        settle(t, 1, name)
    for view in t.views:
        p = view["players"][0]
        if name == "Fungal Fortitude":
            revived = card(p, target["name"])
            assert revived["tapped"] and revived["id"] != target["id"]
        else:
            assert all(c["name"] != target["name"] for c in p["battlefield"])
            destination = t.player(1)["hand"] if name == "Demonic Vigor" else p["graveyardCards"]
            assert any(c["name"] == target["name"] for c in destination), "missing enchanted creature"
        assert all(c["name"] != name for c in p["battlefield"]), "stale aura"
        if name in ("Infernal Scarring", "Demonic Ruckus"):
            assert p["handCount"] == me["handCount"], "missing death draw"
        assert any(c["name"] == name for c in p["graveyardCards"]) != bounce, "lost aura"
        if bounce:
            assert any(c["name"] == name for c in t.player(1)["hand"]), "not returned"
        life = [o["life"] for o in view["players"]]
        drain = 1
        if name in ("Screams from Within", "Infectious Rage"):
            assert not p["battlefield"] or all(c["name"] == "Plains" for c in p["battlefield"])
            # The order in which the attaching Aura takes out the two remaining
            # creatures determines whether the Cutthroat sees the third death.
            drain = life[0] - base
            assert drain in (2, 3), life
        else:
            assert card(p, FEEDER)["power"] == 1 + int(dt >= 0), "feeder"
        damage = 3 if name == "Impending Doom" else 0
        assert life == [base + drain - damage] + [base - drain]*(len(life)-1), life
    return life


EXIT_AURAS = {
    "Infernal Scarring": (0, 1), "Demonic Ruckus": (1, 1), "Audacity": (1, 1),
    "Angelic Gift": (0, 0), "Brilliant Halo": (1, 1), "Unholy Strength": (0, 0),
    "Draconic Destiny": (0, 1), "Demonic Vigor": (0, 1), "Fungal Fortitude": (0, 0),
    "Griffin Guide": (0, 0), "A-Most Wanted": (0, 0), "Impending Doom": (0, 0),
    "Necrosynthesis": (0, 0), "Rancor": (1, 1),
}


def check_exit(t, name, ps, base, sweep):
    def card(n):
        return next(c for c in t.player(1)["battlefield"] if c["name"] == n)

    turn = 1
    t.play(ps[name])
    if t.request["kind"] == "dialog":
        t.choose("choice:0")
    assert t.request["kind"] == "InputSelectTargets" and key(card(FEEDER)) in t.options, "missing Aura target"
    t.choose(key(card(FEEDER)))
    settle(t, turn, name, casting=True)
    assert card(name)["attachedToId"] == card(FEEDER)["id"]
    if sweep and len(t.views) == 2:
        turn += 2
        t.main(turn, 1)
    for _ in range(2 if sweep else 1):
        t.play(ps["Black Lotus"])
        settle(t, turn, "Black Lotus", casting=True)
    hand = t.player(1)["handCount"]
    if sweep:
        t.play(ps["Planar Cleansing"])
        settle(t, turn, name, casting=True)
    else:
        t.play(ps["Disenchant"])
        if key(card(name)) in t.options:
            t.choose(key(card(name)))
        settle(t, turn, name, casting=True)
        assert all(c["name"] != name for c in t.player(1)["battlefield"]), "disenchant"
        assert card(FEEDER)["power"] == 1 and card(FEEDER)["toughness"] == 1
        t.choose(key(card(FEEDER)))
        t.choose("choice:0")
        t.choose(key(card(FEEDER)))
        settle(t, turn, name)
    for view in t.views:
        p = view["players"][0]
        life = [o["life"] for o in view["players"]]
        drain = 2 if sweep else 1
        damage = 3 if sweep and name == "Impending Doom" else 0
        assert life == [base + drain - damage] + [base - drain]*(len(life)-1), life
        if name != "Necrosynthesis":
            expected = hand - 1 + EXIT_AURAS[name][int(sweep)]
            assert p["handCount"] == expected, ("hand", p["handCount"], expected)
        if sweep and name == "Fungal Fortitude":
            assert card(FEEDER)["tapped"], "revive"
        if sweep and name == "Griffin Guide":
            assert any("Griffin" in c["currentType"] for c in p["battlefield"])
        if sweep and name == "A-Most Wanted":
            assert sum("Treasure" in c["currentType"] for c in p["battlefield"]) == 2
    return life


MODES = {
    "Demonic Ruckus": (1, 1),
    "Gift of Doom": (0, 0),
    "Dragon Wings": (0, 0),
    "Sicken": (-1, -1),
    "Savage Hunger": (1, 0),
}


def check_mode(t, name, ps):
    """Distinguish a normal cast after a mode dialog from plotting then casting for free."""
    target = next(c for c in t.player(1)["battlefield"] if c["name"] == "Isamaru, Hound of Konda")
    t.play(ps[name])
    assert {"choice:0", "choice:1"} <= t.options.keys()
    turn = 1
    if name == "Demonic Ruckus":
        t.choose("choice:1")
        t.main(1, 1)
        exiled = next(c for c in t.player(1)["exileCards"] if c["name"] == name)
        assert key(exiled) not in t.options, "cast plotted card on same turn"
        turn += len(t.views)
        t.main(turn, 1)
        t.choose(key(exiled))
    else:
        t.choose("choice:0")
    targets = [k for k in t.options if k.startswith("card:")]
    assert t.request["kind"] == "InputSelectTargets" and key(target) in targets[1:], "missing target choice"
    t.choose(key(target))
    settle(t, turn, name, casting=True)
    for view in t.views:
        field = view["players"][0]["battlefield"]
        assert next(c for c in field if c["name"] == name)["attachedToId"] == target["id"]
        body = next(c for c in field if c["id"] == target["id"])
        assert (body["power"], body["toughness"]) == tuple(2 + n for n in MODES[name])
    return [p["life"] for p in t.view["players"]]


def test(row, ps, suite, auras):
    respond = suite == "response"
    name, seats = row
    result = dict(name=name, printing=ps.get(name), seats=seats, passed=False)
    step = "prepare"
    t = None

    def deck(names):
        order = [ps[n] for n in names] + [PLAINS] * (99-len(names))
        return dict(registered(Counter(order), ps["Sliver Queen"]), mainOrder=order)

    try:
        turn = 1
        if suite in ("detach", "sweep"):
            cards = START[2:6]
            extra = [name, "Black Lotus"] + (["Black Lotus", "Planar Cleansing"] if suite == "sweep" else ["Disenchant"])
        elif suite in ("spell", "response"):
            cards = START[2:5] + ["Forest", "Black Lotus", name]
            extra = ["Giant Growth"]
        elif suite == "mode":
            cards = START[2:5] + ["Plains", "Isamaru, Hound of Konda", "Black Lotus"]
            if name == "Gift of Doom":
                # Preserve two targets and five mana so both the face-up
                # Aura and the untargeted face-down cast are available.
                cards = ["Memnite", "Plains", "Isamaru, Hound of Konda", "Black Lotus", "Black Lotus"]
            extra = [name]
        elif suite == "aura":
            cards = START[2:5] + ["Plains", "Savannah Lions", "Black Lotus"]
            extra = [name]
        else:
            cards = START + [name]
            extra = ["Black Lotus"] if name in EXTRA else []
        with game([deck(cards + extra)] + [deck([])]*(seats-1), saved=True) as t:
            timer = threading.Timer(30, t.proc.kill)
            timer.start()
            try:
                t.main(1, 1)
                base = 40 if seats == 4 else 20
                for n in cards:
                    step = "cast " + n
                    if n == name and name in EXTRA:
                        turn += seats
                        t.main(turn, 1)
                        t.play(ps["Black Lotus"])
                        t.main(turn, 1)
                    t.play(ps[n])
                    settle(t, turn, n, casting=n == name)
                if suite in ("detach", "sweep"):
                    step = suite
                    result.update(life=check_exit(t, name, ps, base, suite == "sweep"), passed=True)
                    return result
                if suite == "mode":
                    step = suite
                    result.update(life=check_mode(t, name, ps), passed=True)
                    return result
                if name in auras:
                    step = "aura"
                    result.update(life=check_aura(t, name, ps, base, auras[name]), passed=True)
                    return result
                if name in TARGETED:
                    step = "giant growth"
                    result.update(life=check_growth(t, name, ps, base, respond), responded=respond, passed=True)
                    return result
                step = "enter"
                body = {c["name"]: c for c in t.player(1)["battlefield"]}
                etb = {"Hunted Bonebrute": 2, "Eldrazi Repurposer": 1, "Sanguine Evangelist": 1}.get(name, 0)
                assert t.player(1)["life"] == base + 3 + etb, ("ETB", t.player(1)["life"])
                hand, library = t.player(1)["handCount"], t.player(1)["libraryCount"]
                assert body[name]["printingKey"] == ps[name]
                step = "cost selection"
                for cancel in (True, False):
                    t.choose(key(body[FEEDER]))
                    if "choice:0" in t.options:
                        t.choose("choice:0")
                    assert key(body["Plains"]) not in t.options
                    assert key(body[name]) in t.options, "missing sacrifice candidate"
                    if cancel:
                        t.choose("cancel")
                        t.main(turn, 1)
                        assert body[name] in t.player(1)["battlefield"], "cancel lost creature"
                t.choose(key(body[name]))
                step = "death trigger"
                assert t.view["stackCount"] == 2 or t.request["kind"] == "OrderAbilities", t.view["stackCount"]
                settle(t, turn, name)
                step = "resolve"
                for view in t.views:
                    p = view["players"][0]
                    undying = name == "Nardole, Resourceful Cyborg"
                    if undying:
                        returned = next(c for c in p["battlefield"] if c["name"] == name)
                        assert returned["id"] != body[name]["id"], "stale undying id"
                        assert any(c["kind"] == "P1P1" and c["count"] == 1 for c in returned["counters"])
                    else:
                        assert all(c["name"] != name for c in p["battlefield"]), "not sacrificed"
                        zone = "exileCards" if name == "Orzhov Euthanist" else "graveyardCards"
                        in_zone = any(c["printingKey"] == ps[name] for c in p[zone])
                        assert in_zone == (name != "Golgari Thug"), zone
                    if name == "Summon: Fenrir":
                        assert len([c for c in p["battlefield"] if c["name"] == "Plains" and c["tapped"]]) == 2
                    feeder = next(c for c in p["battlefield"] if c["name"] == FEEDER)
                    assert (feeder["power"], feeder["toughness"]) == (2 + (name == "Summon: Choco/Mog"), 2), feeder["power"]
                    assert any(c["kind"] == "P1P1" and c["count"] == 1 for c in feeder["counters"])
                    life = [o["life"] for o in view["players"]]
                    add = int(undying or name in ("Eldrazi Repurposer", "Flesh Carver", "Sanguine Evangelist"))
                    loss = {"Hunted Bonebrute": 3, "Heartfire Hero": 1}.get(name, 0)
                    expected = [base + 4 + etb + add] + [base - 1 - loss]*(seats - 1)
                    if name == "Steampath Charger":
                        expected[1] -= 1
                    assert life == expected, (life, expected)
                    check_death(name, view["players"], hand, library)
                result.update(life=life, passed=True)
            finally:
                timer.cancel()
    except Exception as err:
        result.update(passed=False, step=step, error=repr(err)[:240])
        if t:
            result.update(kind=t.request.get("kind"), options=list(t.options.items())[:10])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--matrix", type=Path, help="Extend saved cases using combination-coverage.csv")
    parser.add_argument("--scripts", type=Path, help="mtgb-cards.rs for the same build as --matrix")
    parser.add_argument("--worker", type=Path, default=commander_smoke.WORKER)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--name", action="append")
    parser.add_argument("--limit", type=int)
    parser.add_argument("--suite", choices=(*SUITES,"all"), default="base")
    parser.add_argument("--retry", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Assertions required")
    if bool(args.matrix) != bool(args.scripts):
        parser.error("Supply --matrix and --scripts together")
    if args.suite == "all" and (args.retry or args.name or args.limit is not None):
        parser.error("Select an individual suite to filter or retry")
    args.output.mkdir(parents=True, exist_ok=True)
    tempfile.tempdir = str(args.output.resolve())
    ps = {}
    commander_smoke.WORKER = args.worker.resolve(strict=True)
    table = commander_smoke.WORKER.with_name("printings.tsv")
    with commander_smoke.WORKER.open("rb") as f:
        binary_hash = hashlib.file_digest(f, "sha256").hexdigest()
    with table.open(encoding="utf-8-sig") as f:
        version = next(f).strip()
        if version.startswith("SA27\t"):
            _, worker_hash, rows_hash = version.lower().split("\t")
            if worker_hash != binary_hash or hashlib.sha256(table.read_bytes().split(b"\n",1)[1]).hexdigest() != rows_hash:
                parser.error("Worker or printing table checksum mismatch")
        else:
            version = "headerless printing table"
            f.seek(0)
        for row in f:
            k, n = row.rstrip("\n").split("\t")
            ps.setdefault(n, k)
    if args.suite != "all":
        return run_suite(parser, args, ps, version, table, binary_hash)
    summaries, distinct = [], set()
    for suite in SUITES:
        child = argparse.Namespace(**vars(args))
        child.suite, child.output = suite, args.output/suite
        child.output.mkdir(exist_ok=True)
        run_suite(parser, child, ps, version, table, binary_hash)
        summaries.append(json.loads((child.output/"summary.json").read_bytes()))
        with (child.output/"result.jsonl").open(encoding="utf8") as f:
            distinct.update(row["name"] for row in map(json.loads, f))
    with commander_smoke.WORKER.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != binary_hash:
            parser.error("Worker changed during suite")
    result = dict(workerSha256=binary_hash, distinctCards=len(distinct), suites=summaries,
                  tests=2*sum(s["candidates"] for s in summaries), passed=sum(s["passed"] for s in summaries))
    (args.output/"summary.json").write_text(json.dumps(result,indent=2),encoding="utf8")
    print(result["passed"], "/", result["tests"], "passed", len(distinct), "cards")
    return int(result["passed"] != result["tests"])


def run_suite(parser, args, ps, version, table, binary_hash):
    auras = {}
    available = sorted(set(candidates(args, auras))) if args.suite in ("base", "aura") else []
    if args.suite in ("detach", "sweep"):
        available = sorted(EXIT_AURAS)
    elif args.suite in ("spell", "response"):
        available = sorted(TARGETED)
    elif args.suite == "mode":
        available = sorted(MODES)
    elif args.suite == "death":
        available = DEATH
    if args.retry:
        with args.retry.open(encoding="utf8") as f:
            names = sorted({r["name"] for r in map(json.loads, f) if not r["passed"]})
    else:
        names = list(dict.fromkeys(args.name or available))[:args.limit]
    missing = set(names) - set(available)
    if missing:
        parser.error("Not in this suite: " + str(sorted(missing)))
    if not names:
        parser.error("No candidates")
    print(version, len(names), "candidates", flush=True)
    rows = [(n, seats) for n in names for seats in (2, 4)]
    errors = Counter()
    good = Counter()
    with (args.output/"result.jsonl").open("w", encoding="utf8") as f, ThreadPoolExecutor(2) as pool:
        for result in pool.map(lambda row: test(row, ps, args.suite, auras), rows):
            if result["passed"]:
                good[result["name"]] += 1
            else:
                errors[result["step"]] += 1
            print(json.dumps(result, ensure_ascii=False), file=f, flush=True)
    command = subprocess.list2cmdline([sys.executable, "-B", "-X", "utf8", str(Path(__file__).resolve()), *sys.argv[1:]])
    summary = dict(version=version, workerSha256=binary_hash, suite=args.suite,
                   command=command, cwd=str(Path.cwd()), table=str(table.resolve()), candidates=len(names), both=sum(n == 2 for n in good.values()),
                   passed=sum(good.values()), failures=errors)
    (args.output/"summary.json").write_text(json.dumps(summary, indent=2), encoding="utf8")
    print(summary)
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
