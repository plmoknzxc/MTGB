"""Real two-seat tests for unusual timing, payment, target and destination cases."""
from delta_static_protocol import colors
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _advance, _resolve

LAND = "Mana Confluence"
SAC_LANDS = {
    "Balduvian Trading Post": "Mountain",
    "Heart of Yavimaya": "Forest",
    "Soldevi Excavations": "Island",
}
EXILED = {
    "Arc Blade", "Benediction of Moons", "Charnel Serenade", "Cyclical Evolution",
    "Draconic Intervention", "Ecological Appreciation", "Festering March", "Inspiring Refrain",
    "Invoke Calamity", "Reality Strobe", "Rise of the Eldrazi", "Survival Cache",
    "Suspended Sentence", "Turtles in Time", "Venture Forth", "World at War",
    "Yawgmoth's Will",
}
DIED = {
    "Academy Elite", "Dread Slag", "Endangered Armodon", "Monstrous War-Leech", "Nyxathid",
    "Phantasmagorian", "Sewer Nemesis", "Tidewalker", "Tresserhorn's Lord, Returned",
    "Unbreathing Horde", "Uro, Titan of Nature's Wrath",
}
RECYCLED = {"Seasons Past", "Ultimate Nullification"}
OPPOSING = {
    "Captured by the Consulate", "Chocobo Kick", "Fight for the Throne",
    "Flames of the Raze-Boar", "Legion's End", "Malleable Impostor", "Ravenous Pursuit",
    "Serpentine Spike", "Sewer Plague", "Shrewd Negotiation", "Suspended Sentence",
    "Time to Feed", "Trial of Agony", "Twinstrike", "Ugin's Binding", "Unnatural Aggression",
}
COMBAT = {
    "Aleatory", "Chaotic Strike", "Curtain of Light", "Dazzling Beauty", "Flash Foliage",
    "Fog Patch", "Jabari's Influence", "Mirror Match", "Slingbow Trap",
}
RESPOND = {
    "Burnout", "Dash Hopes", "Defabricate", "Hallow", "Machinist's Dismissal",
    "Not of This World", "Quash", "Spider-Sense", "Test of Talents", "Wash Away",
}
CREATURE_GRAVE = {
    "Can't Stay Away", "Extirpate", "Feed the Bog", "It Doesn't Add Up", "Revive the Fallen",
    "Rise to Glory", "Soul Exchange", "Tune Up", "Zuko's Conviction",
}
SPELL_GRAVE = {"Draconic Intervention", "Surge to Victory"}
LEGEND = {"Leyline Immersion", "Ultimate Nullification"}
XSPELL = {
    "Apocalypse Hydra", "Banquet Guests", "Broodguard Elite", "Guiding Hydra",
    "Hydroid Krasis", "Primo, the Unbounded", "Ravener",
}
COLORLESS = {
    "Kozilek's Command", "Rise of the Eldrazi", "Slivdrazi Monstrosity",
    "Wastescape Battlemage",
}
COPY = {"Copycrook", "Malleable Impostor", "Pirated Copy"}

# Additional targets that must be in play before the tested spell.
PREPARE = {
    "Backslide": ("Willbender", "GU"),
    "Cleansing Ray": ("Vampire Lacerator", "B"),
    "Enthralling Hold": ("Llanowar Elves", "G"),
    "Govern the Guildless": ("Runeclaw Bear", "GG"),
    "Liliana's Defeat": ("Walking Corpse", "GB"),
    "Magnetic Theft": ("Bone Saw", ""),
    "Murdock's Crusade": ("Rumbling Baloth", "GGGG"),
    "Parasitic Grasp": ("Elite Vanguard", "W"),
    "Radiant Smite": ("Rumbling Baloth", "GGGG"),
    "Resistance Is Futile": ("Runeclaw Bear", "GG"),
}
CARDS = ({"Myr Superion"} | 
    set(SAC_LANDS) | EXILED | DIED | RECYCLED | OPPOSING | COMBAT | RESPOND
    | CREATURE_GRAVE | SPELL_GRAVE | LEGEND | XSPELL | COLORLESS | COPY | set(PREPARE)
    | {
        "Awaken the Ancient", "Biorhythm", "Bioshift", "Break Open", "Chain of Acid",
        "Chain of Smog", "Dance of the Tumbleweeds", "Explosive Derailment",
        "Genju of the Fens", "Haakon, Stromgald Scourge", "Imperiosaur", "Insatiable Avarice",
        "Kindle the Carnage", "Protege's Awakening", "Rakdos, Lord of Riots",
        "Soulbright Seeker", "U.S.S. Defiant, Mirror Migrant", "Unexpected Results",
        "Vislor Turlough",
    }
)


def _play_land(name):
    land = SAC_LANDS[name]
    with table({name: 12, land: 48}, 1) as t:
        t.use("hand", land)
        main(t, 3)
        t.use("hand", name)
        for _ in range(12):
            if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                for v in t.frame["views"]:
                    p = v["players"][0]
                    assert any(c["printingKey"] == KEYS[name] for c in p["battlefield"])
                    assert any(c["printingKey"] == KEYS[land] for c in p["graveyardCards"])
                return
            _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))


def _attack(t, name):
    from dawn_response import _setup
    flying = name == "Slingbow Trap"
    foe, land, num = ("Wind Drake", "Island", 3) if flying else ("Runeclaw Bear", "Forest", 2)
    _setup(t, 14237, "GGGGGG", foe, land, num)
    if name == "Slingbow Trap":
        return
    if name == "Jabari's Influence":
        t.forward(lambda: t.seat == 1 and t.view["phase"] == "MAIN2")
        return
    t.forward(lambda: t.seat == 1 and t.view["phase"] == "COMBAT_DECLARE_BLOCKERS"
              and t.request["kind"] == "InputPassPriority")


def _respond(t, name, cost):
    from dawn_response import _setup
    turns = max(1, len(cost))
    if name in {"Defabricate", "Machinist's Dismissal"}:
        _setup(t, 14218, cost, "Bone Saw", "Forest", 1)
    elif name == "Not of This World":
        _resolve(t, "Memnite", t.use("hand", "Memnite"))
        for j in range(turns):
            main(t, 2*j + 1)
            t.use("hand", LAND)
        t.forward(lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and t.view["turn"] % 2 == 0)
        play_other(t, "Mountain")
        play_other(t, "Shock")
        t.choose("card:" + str(next(c["id"] for c in t.own["battlefield"] if c["name"] == "Memnite")))
        t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
    else:
        _setup(t, 14283, cost, "Shock", "Mountain", 1)


def _setup(t, name, cost, land, helper):
    if name in COMBAT:
        return _attack(t, name)
    if name in RESPOND:
        return _respond(t, name, cost)
    start = 1
    if name == "Break Open":
        for turn in (2, 4, 6):
            main(t, turn-1)
            t.use("hand", LAND)
            t.forward(lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and t.view["turn"] == turn)
            play_other(t, "Forest")
        play_other(t, "Willbender")
        assert "面朝下" in t.options["choice:0"]
        t.choose("choice:0")
        main(t, 7)
        return
    if name in OPPOSING:
        t.forward(lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and t.view["turn"] % 2 == 0)
        for _ in range(2 if name in {"Trial of Agony", "Serpentine Spike"} else 1):
            play_other(t, "Memnite")
            t.forward(lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and t.view["turn"] % 2 == 0 and not t.view["stackCount"])
        start = 3
    count = len(cost)
    if name in PREPARE:
        count += len(PREPARE[name][1])
    if name in LEGEND or name in SPELL_GRAVE or name in {"Rakdos, Lord of Riots", "Haakon, Stromgald Scourge"}:
        count += 1
    for j in range(count):
        main(t, start + 2*j)
        if name in COLORLESS:
            while not any(c["name"] in {"Wastes", LAND} for c in t.own["hand"]):
                start += 2
                main(t, start + 2*j)
            wastes = sum(c["name"] == "Wastes" for c in t.own["battlefield"])
            available = {c["name"] for c in t.own["hand"]}
            t.use("hand", "Wastes" if "Wastes" in available and (wastes < cost.count("C") or LAND not in available) else LAND)
        else:
            t.use("hand", land)
        if j == 0 and name == "Enthralling Hold":
            pay(t, "G")
            _resolve(t, helper, t.use("hand", helper))
    if name == "Haakon, Stromgald Scourge":
        pay(t,"U")
        t.use("hand","Careful Study")
        for _ in range(24):
            if not t.view["stackCount"] and any(c["name"] == name for c in t.own["graveyardCards"]):
                break
            key = next(("card:"+str(c["id"]) for c in t.own["hand"] if c["name"] == name and "card:"+str(c["id"]) in t.options), None)
            if key and "ok" not in t.options and not any(o.get("selected") and o["id"]==key for o in t.request["options"]):
                t.choose(key)
            else:
                _advance(t)
    elif name in CREATURE_GRAVE:
        t.use("hand", helper)
        for _ in range(25):
            if any(c["name"] == helper for c in t.own["graveyardCards"]):
                break
            _advance(t)
        assert t.own["graveyardCards"]
        if name == "Soul Exchange":
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
    elif name in SPELL_GRAVE or name == "Rakdos, Lord of Riots":
        pay(t, "R")
        card = t.use("hand", "Shock")
        t.choose("player:2")
        _resolve(t, "Shock", card)
    elif name == "Enthralling Hold":
        t.use("battlefield", helper)
    elif name == "Magnetic Theft":
        for n in (helper, "Memnite"):
            _resolve(t, n, t.use("hand", n))
    elif name in PREPARE or name in LEGEND:
        pay(t, "W" if name in LEGEND else PREPARE[name][1])
        _resolve(t, helper, t.use("hand", helper))
    elif name in {"Bioshift", "Twinstrike"}:
        for _ in range(2):
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
    elif helper == "Memnite" and name not in COLORLESS:
        _resolve(t, "Memnite", t.use("hand", "Memnite"))
    while "C" in cost:
        t.use("battlefield", "Wastes")
        cost.remove("C")


def _assert_result(t, name, lane, before, hand):
    zone = "graveyardCards" if lane == "spell" or name in DIED else "battlefield"
    if name in EXILED:
        zone = "exileCards"
    for v in t.frame["views"]:
        p = v["players"][0]
        if name == "Unexpected Results":
            assert p["libraryCount"] == before - 1
            assert any(c["name"] == name and c["id"] not in hand for c in t.own["hand"])
        elif name in COPY:
            copy, = [c for c in p["battlefield"] if c["printingKey"] == KEYS[name]]
            assert copy["name"] == "Memnite" and (copy["power"], copy["toughness"]) == (1, 1)
        elif name in RECYCLED:
            assert p["libraryCount"] == before + 1
        elif name == "Vislor Turlough":
            assert any(c["printingKey"] == KEYS[name] for c in v["players"][1]["battlefield"])
        else:
            assert any(c["printingKey"] == KEYS[name] for c in p[zone]), (name, zone,
                {k: [c["name"] for c in p[k] if c["name"] != LAND] for k in ("battlefield", "exileCards", "graveyardCards")})


def _cast(t, name, spec, origin="hand"):
    before = t.own["libraryCount"]
    hand = {c["id"] for c in t.own["hand"]}
    card = t.use(origin, name)
    assert card["printingKey"] == KEYS[name]
    seen = copied = phased = False
    for _ in range(80):
        if name == "U.S.S. Defiant, Mirror Migrant" and any(i["source"]["printingKey"] == KEYS[name] and i["kind"] != "spell" for i in t.view["stackItems"]):
            phased = True
        if any(c["source"]["printingKey"] == KEYS[name] and c["kind"] == "spell" for c in t.view["stackItems"]):
            for v in t.frame["views"]:
                assert any(c["kind"] == "spell" and c["source"]["printingKey"] == KEYS[name] for c in v["stackItems"])
            seen = True
        elif seen and name == "Biorhythm" and t.frame["type"] == "ended":
            assert t.frame["winnerSeat"] == 1 and len(t.frame["views"]) == 2
            return
        elif seen and not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
            if name == "U.S.S. Defiant, Mirror Migrant":
                assert phased
                for v in t.frame["views"]:
                    assert not any(c["printingKey"] == KEYS[name] for c in v["players"][0]["battlefield"])
                main(t, t.view["turn"]+2)
            return _assert_result(t, name, spec["lane"], before, hand)
        if name in COPY and not copied and t.request["kind"] == "InputSelectCardsFromList" and "confirm-cards" in t.options:
            model = next(c["id"] for c in t.own["battlefield"] + t.opp["battlefield"] if c["name"] == "Memnite" and f'card:{c["id"]}' in t.options)
            t.choose(f"card:{model}")
            copied = True
        elif name in XSPELL and t.options.get("choice:1") == "X = 1":
            t.choose("choice:1")
        elif name in {"Chain of Acid", "Chain of Smog", "Kindle the Carnage"} and "choice:1" in t.options:
            t.choose("choice:1")
        else:
            _advance(t)
    raise AssertionError((name, t.request.get("kind"), t.options))


def _jace(t, name):
    """A dynamically named token must keep its identity and both loyalty actions."""
    def token(view):
        jace, = [c for c in view["players"][0]["battlefield"] if c["name"] == "Jace Token"]
        assert jace["token"] and jace["tokenSourcePrintingKey"] == KEYS[name]
        assert jace["planeswalker"] and not jace["printingKey"]
        return jace

    for view in t.frame["views"]:
        assert token(view)["loyalty"] == 6
    for i, (text, loyalty) in enumerate((("刺探1。", 5), ("抓一张牌。", 2))):
        if i:
            main(t, t.view["turn"] + 2)
        hand = len(t.own["hand"])
        t.use("battlefield", "Jace Token")
        assert t.request["message"] == "getAbilityToPlay"
        assert t.options[f"choice:{i}"].endswith(text)
        t.choose(f"choice:{i}")
        for view in t.frame["views"]:
            assert token(view)["loyalty"] == loyalty
            ability, = view["stackItems"]
            assert ability["description"] == text and ability["source"]["id"] == token(view)["id"]
        for _ in range(16):
            if not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
                break
            _advance(t)
        assert not t.view["stackCount"] and len(t.own["hand"]) == hand + i


def _superion(name, spec):
    elf = "Llanowar Elves"
    with table({name: 12, elf: 24, "Forest": 24}, 1) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", "Forest")
            card = t.use("hand", elf)
            _resolve(t, elf, card)
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert "card:"+str(card["id"]) not in t.options  # one Elf is still summoning sick
        main(t, 5)
        _cast(t, name, spec)
        assert sum(c["name"] == elf and c["tapped"] for c in t.own["battlefield"]) == 2
        assert all(not c["tapped"] for c in t.own["battlefield"] if c["name"] == "Forest")


def check(name, spec):
    if name == "Myr Superion":
        return _superion(name, spec)
    if name in SAC_LANDS:
        return _play_land(name)
    land = {"Genju of the Fens": "Swamp", "Awaken the Ancient": "Mountain", "Imperiosaur": "Forest"}.get(name, LAND)
    helper = "Memnite"
    if name == "Haakon, Stromgald Scourge":
        helper = "Careful Study"
    if name in CREATURE_GRAVE:
        helper = "Walking Ballista" if name == "Tune Up" else "Endless One"
    if name in SPELL_GRAVE or name == "Rakdos, Lord of Riots":
        helper = "Shock"
    if name in LEGEND:
        helper = "Isamaru, Hound of Konda"
    if name in PREPARE:
        helper = PREPARE[name][0]
    pool = {name: 12, helper: 12, land: 36}
    if name == "Bioshift":
        pool = {name: 12, helper: 24, land: 24}
    if name in COLORLESS:
        pool = {name: 12, "Wastes": 12, LAND: 36}
    if name in {"Soul Exchange", "Magnetic Theft"}:
        pool = {name: 12, "Memnite": 12, helper: 12, LAND: 24}
    opponent = {"Memnite": 60} if name in OPPOSING else None
    if name == "Break Open":
        opponent = {"Forest":36, "Willbender":24}
    if name in RESPOND:
        opponent = {"Mountain": 36, "Shock": 24}
        if name in {"Defabricate", "Machinist's Dismissal"}:
            opponent = {"Forest": 36, "Bone Saw": 24}
    if name in COMBAT:
        opponent = {"Island": 36, "Wind Drake": 24} if name == "Slingbow Trap" else {"Forest": 36, "Runeclaw Bear": 24}
    with table(pool, 1, life=60, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        cost = colors(card)
        if name in {"Dance of the Tumbleweeds", "Insatiable Avarice"}:
            cost += ["G", "G"]
        if name in {"Explosive Derailment", "Soulbright Seeker", "Wash Away"}:
            cost += ["G", "U"]
        _setup(t, name, cost, land, helper)
        if land == LAND:
            pay(t, cost)
        _cast(t, name, spec, "graveyardCards" if name == "Haakon, Stromgald Scourge" else "hand")
        if name == "Protege's Awakening":
            _jace(t, name)

