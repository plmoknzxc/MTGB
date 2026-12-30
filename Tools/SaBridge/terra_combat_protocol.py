"""Terra combat spells played over the two-seat worker from an ordinary opening hand."""
from delta_spell_protocol import KEYS, LAND, pay, table
from evasion_smoke import play_other
from static_smoke import main
from wave_protocol import _advance, _resolve
import terra_profiles


ROCK = "Memnite"
WALL = "Wall of Wood"
SNOW = "Snow-Covered Island"
BEAR = "Runeclaw Bear"
PET = "Blood Pet"
SNEAK = "The Last Ronin's Technique"
GAMBIT = "Illusionist's Gambit"
CHILL = "Winter's Chill"
DELUSION = "Glyph of Delusion"
REBIRTH = "Glyph of Reincarnation"
FORTH = "Forth Eorlingas!"
TRAP = "Cobra Trap"
SAVAGE = "Savage Beating"
COST = {
    "Blaze of Glory": "W", "Camouflage": "G", "Festival": "W",
    DELUSION: "U", REBIRTH: "G", GAMBIT: "GGUU",
    "Melee": "GGGGR", "Mirror Strike": "GGGW", "Outmaneuver": "GR",
    SAVAGE: "GGGRR", SNEAK: "GW", CHILL: "UU", FORTH: "GGRW", TRAP: "G",
}
CARDS = frozenset(COST)
TWO_ATTACKERS = {"Blaze of Glory", "Camouflage", "Melee"}


def _priority(t, turn, phase, seat=1):
    t.forward(lambda: t.view["turn"] == turn and t.view["phase"] == phase
              and t.seat == seat and t.request["kind"] == "InputPassPriority"
              and not t.view["stackCount"])


def _no_attack(t, turn):
    # Don't let Table.forward silently submit an empty attack for a creature
    # that should have no legal defender during this combat.
    t.forward(lambda: t.request["kind"] == "InputAttack" or t.view["phase"] == "MAIN2")
    assert (t.view["turn"], t.view["phase"]) == (turn, "MAIN2")


def _bodies(player):
    return [c for c in player["battlefield"] if c["creature"]]


def _body(player):
    card, = _bodies(player)
    return card


def _setup(t, name, cost):
    """Develop the battlefields from hand, with a second reanimation candidate when needed."""
    ours = 2 if name in TWO_ATTACKERS else 1
    theirs = 2 if name == "Camouflage" else 1
    support = WALL if name in {DELUSION, REBIRTH} else ROCK
    lands = max(2, len(cost))
    for i in range(lands):
        main(t, 2*i+1)
        t.use("hand", SNOW if name == CHILL else LAND)
        if not i:
            if support == WALL:
                pay(t, "G")
            for _ in range(ours):
                _resolve(t, support, t.use("hand", support))
            _priority(t, 2, "MAIN1", seat=2)
            if name in {DELUSION, CHILL}:
                play_other(t, "Forest")
            if name == REBIRTH:
                play_other(t, "Swamp")
                play_other(t, PET)
                _priority(t, 2, "MAIN1", seat=2)
                t.choose(f"card:{_body(t.opp)['id']}")
                t.choose("choice:0")
                assert t.opp["graveyard"] == [PET]
            if name != DELUSION:
                for _ in range(theirs):
                    _priority(t, 2, "MAIN1", seat=2)
                    play_other(t, ROCK)
    if name in {DELUSION, CHILL}:
        _priority(t, 4, "MAIN1", seat=2)
        play_other(t, "Forest")
        if name == DELUSION:
            play_other(t, BEAR)
            main(t, 5)
            lands = 3
    assert len(_bodies(t.own)) == ours and len(_bodies(t.opp)) == theirs
    return 2*lands-1


def _attack(t, turn, seat):
    _priority(t, turn, "COMBAT_BEGIN", seat)
    t.forward(lambda: t.request["kind"] == "InputAttack")
    assert (t.view["turn"], t.seat) == (turn, seat)
    t.choose("attack-all")
    t.choose("ok")
    _priority(t, turn, "COMBAT_DECLARE_ATTACKERS")
    attackers = _bodies(t.view["players"][seat-1])
    assert attackers and all(c["attacking"] and c["tapped"] for c in attackers)
    return [c["id"] for c in attackers]


def _blocks(t, turn, seat, pairs=(), mandatory=False):
    t.forward(lambda: t.request["kind"] == "InputBlock")
    assert (t.view["turn"], t.seat) == (turn, seat)
    for blocker, attacker in pairs:
        if mandatory:
            assert "ok" not in t.options
            t.choose("ok", reject=True)
        t.choose(f"block:{blocker}:{attacker}")
    t.choose("ok")


def _cast(t, name, targets=(), *, payment=0, mode=0):
    if name == CHILL:
        for _ in range(2):
            t.use("battlefield", SNOW)
    else:
        pay(t, COST[name] + ("GR" if mode == 2 else ""))
    life = (t.own["life"], t.opp["life"])
    card = t.use("hand", name)
    assert card["printingKey"] == KEYS[name]
    if name in {"Outmaneuver", CHILL, FORTH}:
        x = 2 if name == FORTH else 1
        assert t.options[f"choice:{x}"] == f"X = {x}"
        t.choose(f"choice:{x}")
    if name == DELUSION:
        for j, target in enumerate(targets):
            assert t.request["kind"] == "InputSelectTargets"
            assert {k for k in t.options if k.startswith("card:")} == {f"card:{target}"}
            t.choose(f"card:{targets[1-j]}", reject=True)
            t.choose(f"card:{target}")
            t.choose("ok")
    if name == SAVAGE:
        assert t.request["kind"] == "dialog"
        assert "连击" in t.options["choice:0"] and "战斗阶段" in t.options["choice:1"]
        assert ("choice:2" in t.options) == (mode == 2)
        t.choose(f"choice:{mode}")
        t.choose("ok")
    if name == SNEAK:
        assert "奇袭" in t.options["choice:0"] and "{1}{W}" in t.options["choice:0"]
        t.choose("choice:0")
    seen = False
    asked = 0
    for _ in range(64):
        if not seen and any(i["source"]["name"] == name for i in t.view["stackItems"]):
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert (item["kind"], item["source"]["printingKey"]) == ("spell", KEYS[name])
                assert [a["id"] for a in item["targets"]] == list(targets), item["targets"]
                if name == SNEAK:
                    assert not _bodies(view["players"][0])
            seen = True
        elif seen and name == CHILL and t.request["kind"] == "dialog":
            assert t.seat == 2 and asked < 2
            # Declining the first payment of {2} offers a second payment of {1}.
            t.choose("choice:0" if payment == 2-asked else "choice:1")
            asked += 1
            continue
        elif seen and name == REBIRTH and t.request["kind"] == "InputSelectCardsFromList":
            assert t.seat == 1 and not asked
            candidates = {c["name"]: f"card:{c['id']}" for c in t.opp["graveyardCards"]}
            assert set(candidates) == {PET, ROCK}
            assert set(candidates.values()) == set(t.options)
            t.choose(candidates[PET])
            t.choose("confirm-cards")
            asked += 1
            continue
        elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            for view in t.frame["views"]:
                assert any(c["printingKey"] == KEYS[name] for c in view["players"][0]["graveyardCards"])
            if name == CHILL:
                assert asked == (1 if payment == 2 else 2)
                assert sum(c["tapped"] for c in t.opp["battlefield"] if c["land"]) == payment
            if name == REBIRTH:
                assert asked == 1
            return life
        _advance(t)
    raise AssertionError((name, t.options))


def _attack_spell(t, name, turn, mode):
    attackers = _attack(t, turn, 1)
    blockers = [c["id"] for c in _bodies(t.opp)]
    targets = []
    if name in {"Outmaneuver", SNEAK}:
        _blocks(t, turn, 2, [(blockers[0], attackers[0])] if name == "Outmaneuver" else [])
        _priority(t, turn, "COMBAT_DECLARE_BLOCKERS")
        if name == "Outmaneuver":
            targets = attackers
    elif name == "Blaze of Glory":
        targets = blockers
    prior = sum(c["name"] == ROCK for c in t.own["hand"])
    us, them = _cast(t, name, targets, mode=mode)
    if name == "Blaze of Glory":
        _blocks(t, turn, 2, [(blockers[0], i) for i in attackers], mandatory=True)
        _priority(t, turn, "COMBAT_DECLARE_BLOCKERS")
        assert set(_body(t.opp)["blockedAttackerIds"]) == set(attackers)
        t.forward(lambda: "confirm-amount" in t.options)
        assert t.seat == 2
        t.choose("confirm-amount")
    elif name == "Camouflage":
        for j, i in enumerate(blockers):
            t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
            assert t.seat == 2 and "confirm-cards" in t.options
            assert {k for k in t.options if k.startswith("card:")} == {f"card:{x}" for x in blockers[j:]}
            if j:
                t.choose(f"card:{blockers[0]}", reject=True)
            t.choose(f"card:{i}")
            t.choose("confirm-cards")
        _priority(t, turn, "COMBAT_DECLARE_BLOCKERS")
        assert sorted(i for c in _bodies(t.opp) for i in c["blockedAttackerIds"]) == sorted(attackers)
    elif name == "Melee":
        # The attacking seat assigns the opposing creature to one attacker.
        # The second attacker is unblocked and must be removed from combat.
        _blocks(t, turn, 1, [(blockers[0], attackers[0])])
        t.forward(lambda: t.view["stackCount"])
        for view in t.frame["views"]:
            trigger, = view["stackItems"]
            assert trigger["kind"] == "trigger" and trigger["source"]["name"] == name
        _priority(t, turn, "COMBAT_DECLARE_BLOCKERS")
        assert _body(t.opp)["blockedAttackerIds"] == [attackers[0]]
        blocked, free = _bodies(t.own)
        assert blocked["attacking"] and not free["attacking"] and not free["tapped"]
    elif name == "Outmaneuver":
        # The spell directs damage to the defending player. It does not
        # grant the blocked creature an optional damage assignment.
        t.forward(lambda: t.request["kind"] != "InputPassPriority" or t.view["phase"] == "COMBAT_DAMAGE")
        assert t.request["kind"] == "InputPassPriority" and t.view["turn"] == turn, t.options
        assert t.opp["life"] == them-1 and not _body(t.opp)["damage"]
    elif name == SAVAGE:
        assert ("DOUBLE_STRIKE" in _body(t.own)["keywords"]) == (mode != 1)
        assert _body(t.own)["tapped"] == (mode == 0)
        _blocks(t, turn, 2)
        if mode:
            assert _attack(t, turn, 1) == attackers
            _blocks(t, turn, 2)
    elif name == SNEAK:
        assert sum(c["name"] == ROCK for c in t.own["hand"]) == prior+1
        tokens = _bodies(t.own)
        assert len(tokens) == 3
        assert all(c["token"] and c["tokenSourcePrintingKey"] == KEYS[name]
                   and c["attacking"] and c["tapped"] and c["power"] == c["toughness"] == 1
                   and all(kind in c["currentType"] for kind in ("Ninja", "Turtle", "Spirit"))
                   for c in tokens)
    _priority(t, turn, "MAIN2")
    delta = {SAVAGE: 4 if mode == 2 else 2, "Outmaneuver": 1, SNEAK: 3}.get(name, 0)
    assert (t.own["life"], t.opp["life"]) == (us, them-delta)
    if name == "Blaze of Glory":
        assert not _bodies(t.opp) and t.opp["graveyard"].count(ROCK) == 1
        assert len(_bodies(t.own)) == 1 and t.own["graveyard"].count(ROCK) == 1
    elif name == "Camouflage":
        assert all(not _bodies(p) and p["graveyard"].count(ROCK) == 2 for p in (t.own, t.opp))
    elif name == "Outmaneuver":
        assert not _bodies(t.own) and ROCK in t.own["graveyard"]
        assert _body(t.opp)["id"] == blockers[0] and not _body(t.opp)["damage"]
    elif name == "Melee":
        assert not _bodies(t.opp) and _body(t.own)["id"] == attackers[1] and not _body(t.own)["tapped"]


def _defense(t, name, turn, payment):
    if name == "Festival":
        _priority(t, turn, "UPKEEP")
        life = _cast(t, name)
        _no_attack(t, turn)
        assert (t.own["life"], t.opp["life"]) == life
        _priority(t, turn+2, "MAIN1", seat=2)
        _attack(t, turn+2, 2)
        return
    attacker, = _attack(t, turn, 2)
    guard = _body(t.own)["id"]
    if name != CHILL:
        pairs = [(guard, attacker)] if name in {DELUSION, REBIRTH} else []
        _blocks(t, turn, 1, pairs)
        _priority(t, turn, "COMBAT_DECLARE_BLOCKERS")
        assert _body(t.own)["blockedAttackerIds"] == [i for _, i in pairs]
        if name == REBIRTH:
            _priority(t, turn, "MAIN2")
    targets = {DELUSION: [guard, attacker], REBIRTH: [guard],
               GAMBIT: [], "Mirror Strike": [attacker], CHILL: [attacker]}[name]
    us, them = _cast(t, name, targets, payment=payment)
    if name == GAMBIT:
        assert not _body(t.opp)["attacking"] and not _body(t.opp)["tapped"]
        _priority(t, turn, "COMBAT_BEGIN")
        _no_attack(t, turn)
    elif name == CHILL:
        _blocks(t, turn, 1, [(guard, attacker)] if payment == 1 else [])
        if not payment:
            t.forward(lambda: t.view["stackCount"])
            for view in t.frame["views"]:
                trigger, = view["stackItems"]
                assert view["phase"] == "COMBAT_END" and trigger["kind"] == "trigger"
                assert trigger["source"]["name"] == name and _body(view["players"][1])["id"] == attacker
    elif name == DELUSION:
        for view in t.frame["views"]:
            glyph, = _body(view["players"][1])["counters"]
            assert glyph == {"kind": "GLYPH", "label": "图符", "count": 2}
    _priority(t, turn, "MAIN2")
    assert (t.own["life"], t.opp["life"]) == (us-int(name == CHILL and payment != 1), them-int(name == "Mirror Strike"))
    if name == CHILL:
        if payment:
            assert _body(t.opp)["id"] == attacker
            if payment == 1:
                assert all(not _body(p)["damage"] for p in (t.own, t.opp))
        else:
            assert not _bodies(t.opp) and ROCK in t.opp["graveyard"]
    elif name == REBIRTH:
        assert _body(t.own)["id"] == guard and _body(t.opp)["id"] != attacker
        assert _body(t.opp)["name"] == PET and t.opp["graveyard"] == [ROCK]
    elif name == DELUSION:
        for offset, remaining in ((2, 1), (4, 0)):
            _priority(t, turn+offset, "MAIN1", seat=2)
            bear = _body(t.opp)
            assert bear["id"] == attacker and bear["tapped"]
            assert sum(c["count"] for c in bear.get("counters", ()) if c["kind"] == "GLYPH") == remaining
        _priority(t, turn+6, "MAIN1", seat=2)
        assert not _body(t.opp)["tapped"]


def _trap():
    # With only one green mana the trap is unavailable until an opponent
    # destroys our equipment. Paying the full six is impossible in this game.
    with table({TRAP: 12, "Bone Saw": 12, LAND: 36}, 1, opponent={"Shatter": 24, "Mountain": 36}) as t:
        t.use("hand", LAND)
        _resolve(t, "Bone Saw", t.use("hand", "Bone Saw"))
        saw = next(c["id"] for c in t.own["battlefield"] if c["name"] == "Bone Saw")
        card = next(c["id"] for c in t.own["hand"] if c["name"] == TRAP)
        pay(t, "G")
        assert f"card:{card}" not in t.options
        t.choose(f"card:{card}", reject=True)
        for turn in (2, 4):
            _priority(t, turn, "MAIN1", seat=2)
            play_other(t, "Mountain")
        play_other(t, "Shatter")
        t.choose(f"card:{saw}")
        _priority(t, 4, "MAIN1")
        assert "Bone Saw" in t.own["graveyard"]
        _cast(t, TRAP)
        for view in t.frame["views"]:
            snakes = _bodies(view["players"][0])
            assert len(snakes) == 4
            assert all(c["token"] and c["tokenSourcePrintingKey"] == KEYS[TRAP]
                       and c["power"] == c["toughness"] == 1 and "Snake" in c["currentType"]
                       for c in snakes)


def _knights():
    with table({FORTH: 12, LAND: 48}, 1, opponent={ROCK: 60}) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", LAND)
        _, them = _cast(t, FORTH)
        knights = _bodies(t.own)
        assert len(knights) == 2
        assert all(c["token"] and c["tokenSourcePrintingKey"] == KEYS[FORTH]
                   and c["power"] == c["toughness"] == 2 and "Human Knight" in c["currentType"]
                   and {"TRAMPLE", "HASTE"}.issubset(c["keywords"]) for c in knights)
        assert _attack(t, 7, 1) == [c["id"] for c in knights]
        for phase in ("COMBAT_DAMAGE", "END_OF_TURN"):
            t.forward(lambda: t.view["stackCount"])
            for view in t.frame["views"]:
                trigger, = view["stackItems"]
                assert view["turn"] == 7 and view["phase"] == phase
                assert trigger["kind"] == "trigger" and trigger["source"]["name"] == FORTH
            if phase == "COMBAT_DAMAGE":
                _priority(t, 7, "MAIN2")
                assert t.opp["life"] == them-4
                before = t.own["libraryCount"], t.own["handCount"]
        _priority(t, 7, "END_OF_TURN")
        assert (t.own["libraryCount"], t.own["handCount"]) == (before[0]-1, before[1]+1)


def check(name, spec):
    row = terra_profiles.cases()[name]
    assert name in CARDS and (row["seq"], row["lane"]) == (spec["fixture"], spec["lane"])
    if name == TRAP:
        return _trap()
    if name == FORTH:
        return _knights()
    support = WALL if name in {DELUSION, REBIRTH} else ROCK
    land = SNOW if name == CHILL else LAND
    allies = 18 if name in TWO_ATTACKERS else 12
    enemy = {CHILL: {ROCK: 24, "Forest": 36}, DELUSION: {BEAR: 24, "Forest": 36},
             REBIRTH: {ROCK: 20, PET: 20, "Swamp": 20}}.get(name, {ROCK: 60})
    for variant in range(3 if name in {CHILL, SAVAGE} else 1):
        mode = variant if name == SAVAGE else 0
        with table({name: 12, support: allies, land: 48-allies}, 1, life=50, opponent=enemy) as t:
            turn = _setup(t, name, COST[name] + ("GR" if mode == 2 else ""))
            if name in {DELUSION, REBIRTH, GAMBIT, CHILL, "Mirror Strike", "Festival"}:
                _defense(t, name, turn+1, variant)
            else:
                _attack_spell(t, name, turn, mode)
