"""Two-seat protocol checks for batch 215 priority windows and resolution destinations."""
from dawn_response import _setup as respond
from delta_static_protocol import colors
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _advance, _resolve

LAND = "Mana Confluence"
VOTE = {"Expropriate", "Sail into the West", "Travel Through Caradhras"}
EXILE = VOTE | {
    "Alchemist's Gambit",
    "All Hallow's Eve",
    "All Suns' Dawn",
    "Avatar's Wrath",
    "Deliver Unto Evil",
    "Haunting Imitation",
    "Revival Experiment",
    "Rory Williams",
    "Secret of Bloodbending",
    "Spirit Water Revival",
    "Stunning Reversal",
    "Teferi's Protection",
    "Teferi's Reproach",
    "Yawgmoth's Testament",
    "Alrund's Epiphany",
    "Calamity's Wake",
    "Chronomantic Escape",
    "Day's Undoing",
    "Emergent Ultimatum",
    "Finale of Revelation",
    "Harness Infinity",
    "Hurkyl's Final Meditation",
    "Long Rest",
    "Necromantic Selection",
    "Once and Future",
    "Reconstruct History",
    "Rescue from the Underworld",
    "Seize the Soul",
    "Step Between Worlds",
    "Ultima",
    "Woodland Guidance",
    "Worlds Within Worlds",
}
DIED = {
    "Call to Arms",
    "Capricopian",
    "Colossal Clone Master",
    "Darksteel Hydra",
    "Detritivore",
    "Eluge, the Shoreless Sea",
    "Fungal Behemoth",
    "Gilded Drake",
    "Hydradoodle",
    "Jeska, Thrice Reborn",
    "Kinetic Ooze",
    "Mimeoplasm, Revered One",
    "Nameless Race",
    "Naya Soulbeast",
    "Nissa, Steward of Elements",
    "Ochre Jelly",
    "Protean Hydra",
    "Rock Hydra",
    "Roiling Horror",
    "The Mimeoplasm",
    "Ulasht, the Hate Seed",
    "Vesuvan Shapeshifter",
    "Wanderwine Prophets",
    "Barbarian Outcast",
    "Bog Serpent",
    "Dandân",
    "Dracoplasm",
    "Giant Shark",
    "Gorilla Pack",
    "Island Fish Jasconius",
    "Jihad",
    "Kukemssa Serpent",
    "Last Voyage of the _____",
    "Lurebound Scarecrow",
    "Manta Ray",
    "Marjhan",
    "Merchant Ship",
    "Mistbind Clique",
    "Pirate Ship",
    "Precipitous Drop",
    "Ronom Serpent",
    "Scourge of the Skyclaves",
    "Sea Serpent",
    "Seasinger",
    "Skeleton Ship",
    "Slipstream Serpent",
    "Tethered Griffin",
    "Vodalian Knights",
    "Wood Elemental",
}
GIFT = {
    "Pendant of Prosperity",
    "Abby, Merciless Soldier",
    "Captive Audience",
    "Xantcha, Sleeper Agent",
}
COPY = {
    "Evil Twin",
    "Mocking Doppelganger",
    "Vizier of Many Faces",
}
OPPOSING = {
    "Barroom Brawl",
    "Bite Down on Crime",
    "Chemister's Trick",
    "Delirium",
    "Divergent Transformations",
    "Fated Clash",
    "Flourishing Grapple",
    "Infectious Bite",
    "Intruder's Inquisition",
    "Legerdemain",
    "Mocking Doppelganger",
    "Moonlight Hunt",
    "Penregon Besieged",
    "Power of Persuasion",
    "Rhino's Rampage",
    "Switcheroo",
    "Terrific Team-Up",
    "Transforming Flourish",
    "Visions of Duplicity",
    "Whiplash Trap",
}
GRAVE = {
    "Immortal Coil",
    "Long Rest",
    "Makeshift Mannequin",
    "Once and Future",
    "One Last Job",
    "Rescue from the Underworld",
    "Sevinne's Reclamation",
    "Stitch Together",
    "Victimize",
    "Woodland Guidance",
}
WASTES = {
    "Emrakul, the Aeons Torn",
    "Flayer of Loyalties",
    "Ulalek, Fused Atrocity",
    "Deceiver of Form",
    "Kozilek, the Great Distortion",
    "Selective Obliteration",
    "Thief of Existence",
}
EXTRA = {
    "Getaway Glamer",
    "Jailbreak Scheme",
    "Lively Dirge",
    "One Last Job",
    "Phantom Interference",
    "Requisition Raid",
    "Rustler Rampage",
    "Smuggler's Surprise",
    "Three Steps Ahead",
    "Unfortunate Accident",
}
X_COST = {
    "Choking Vines",
    "Confront the Past",
    "Expansive Reapplication",
    "Finale of Revelation",
    "Long Rest",
    "Magma Pummeler",
    "Omarthis, Ghostfire Initiate",
    "Verazol, the Split Current",
    "Vrestin, Menoptra Leader",
}
DECLINE = {
    "Barroom Brawl",
    "Chain of Plasma",
    "Chain of Silence",
    "Chain of Vapor",
}
RESPONSE = {
    "Aethersnatch": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Expansive Reapplication": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Gale's Redirection": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Hurl into History": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Phantom Interference": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Swallowed by Leviathan": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Thranduil's Decree": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Three Steps Ahead": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Undersimplify": (14218, 'Runeclaw Bear', 'Forest', 2),
    "Permission Denied": (14283, 'Shock', 'Mountain', 1),
    "Psychic Rebuttal": (14283, 'Shock', 'Mountain', 1),
    "Radiate": (14283, 'Shock', 'Mountain', 1),
    "Spellshift": (14283, 'Shock', 'Mountain', 1),
    "Stubborn Denial": (14283, 'Shock', 'Mountain', 1),
    "Trickbind": (14324, 'Prodigal Sorcerer', 'Island', 3),
    "Choking Vines": (14237, 'Runeclaw Bear', 'Forest', 2),
}
PREPARE = {
    "Brace for Impact": ('Watchwolf', 'GW'),
    "Carry Away": ('Bone Saw', ''),
    "Deicide": ('Glorious Anthem', 'WWW'),
    "Moonlight Hunt": ('Watchwolf', 'GW'),
    "Pistus Strike": ('Wind Drake', 'GGU'),
    "Spring Cleaning": ('Glorious Anthem', 'WWW'),
    "Zoyowa's Justice": ('Runeclaw Bear', 'GG'),
}
SACRIFICE = {
    "Kjeldoran Outpost": ('Plains', 1),
    "Lake of the Dead": ('Swamp', 1),
    "Scorched Ruins": ("Forest", 2),
    "Lotus Vale": ('Forest', 2),
}
CARDS = (EXILE | DIED | GIFT | COPY | OPPOSING | GRAVE | WASTES | EXTRA | X_COST | DECLINE | set(RESPONSE) | set(PREPARE) | set(SACRIFICE) | {
    "Asmoranomardicadaistinaculdacar",
    "Decoy Ploy",
    "False Orders",
    "Genju of the Fields",
    "Greenbelt Rampager",
    "Hogaak, Arisen Necropolis",
    "Lightform",
    "Living Lore",
    "Minion of the Wastes",
    "Rock Jockey",
    "Siren's Call",
    "Skyline Savior",
})


def _land(name):
    basic, count = SACRIFICE[name]
    with table({name: 12, basic: 48}, 1) as t:
        for j in range(count):
            main(t, 2*j+1)
            t.use("hand", basic)
        main(t, 2*count+1)
        t.use("hand", name)
        for _ in range(12):
            if t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]:
                for v in t.frame["views"]:
                    p = v["players"][0]
                    assert any(c["printingKey"] == KEYS[name] for c in p["battlefield"]), (name, p["graveyard"], [c["name"] for c in p["battlefield"]])
                    assert p["graveyard"].count(basic) == count
                return
            _advance(t)
        raise AssertionError((name, t.options))


def _finish(t, name, lane, hand):
    zone = "graveyardCards" if lane == "spell" or name in DIED else "battlefield"
    if name in EXILE:
        zone = "exileCards"
    if name in {"Greenbelt Rampager", "Skyline Savior", "Haunting Imitation"}:
        assert any(c["printingKey"] == KEYS[name] and c["id"] not in hand for c in t.own["hand"])
        return
    for view in t.frame["views"]:
        p = view["players"][int(name in GIFT)]
        found = [c for c in p[zone] if c["printingKey"] == KEYS[name]]
        assert found, (name, zone, {k: [c["name"] for c in p[k] if c["name"] != LAND] for k in ("battlefield", "graveyardCards", "exileCards")})
        if name in COPY:
            clone, = found
            assert (clone["name"], clone["power"], clone["toughness"]) == ("Memnite", 1, 1)


def _cast(t, name, spec, original=None):
    before = t.own["libraryCount"]
    hand = {c["id"] for c in t.own["hand"]}
    voters = []
    selections = 0
    opponent_hand = t.opp["handCount"]
    used = t.use("hand", name)
    assert used["printingKey"] == KEYS[name]
    seen = copied = False
    for _ in range(128):
        on_stack = [s for s in t.view["stackItems"] if s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name]]
        if on_stack:
            for view in t.frame["views"]:
                item = next(s for s in view["stackItems"] if s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name])
                assert item["id"] == on_stack[0]["id"]
                if original is not None:
                    field = "id" if name in {"Choking Vines", "False Orders"} else "stackId"
                    assert any(x.get(field) == original for x in item["targets"]), item["targets"]
            seen = True
        elif seen and not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
            if name in VOTE:
                assert voters == [1, 2]
            if name == "Travel Through Caradhras":
                lands = [c for c in t.own["battlefield"] if c["name"] == "Forest"]
                assert len(lands) == 2 and all(c["tapped"] for c in lands)
            if name == "Sail into the West":
                assert selections == 2 and t.opp["handCount"] == opponent_hand + 2
            if name == "Yawgmoth's Testament":
                for view in t.frame["views"]:
                    assert view["players"][0]["libraryCount"] == before + 1
                return
            return _finish(t, name, spec["lane"], hand)
        if name in VOTE and "choice:0" in t.options and "choice:1" in t.options:
            voters.append(t.seat)
            assert "投票" in t.request["message"]
            t.choose("choice:0")
        elif name in VOTE and "confirm-cards" in t.options and selections < 2:
            assert t.seat == (2 if name == "Sail into the West" else 1)
            choice = next((o["id"] for o in t.request["options"]
                          if o["id"].startswith("card:") and not o.get("selected")), "confirm-cards")
            t.choose(choice)
            selections += choice.startswith("card:")
        elif not seen and name == "Phantom Interference" and t.request.get("message") == "选择施放模式":
            t.choose("choice:1")
        elif not seen and name == "Confront the Past" and t.options.get("choice:3") == "X = 3":
            t.choose("choice:3")
        elif not seen and name in X_COST and t.options.get("choice:1") in {"X = 1", "1"}:
            t.choose("choice:1")
        elif name in COPY and not copied and t.request["kind"] == "InputSelectCardsFromList" and "confirm-cards" in t.options:
            model = next(c for c in t.opp["battlefield"] + t.own["battlefield"] if c["name"] == "Memnite" and "card:"+str(c["id"]) in t.options)
            t.choose("card:"+str(model["id"]))
            copied = True
        elif seen and name == "Minion of the Wastes" and "choice:6" in t.options:
            assert t.options["choice:6"] == "支付 6 点生命"
            t.choose("choice:6")
        elif seen and name in DECLINE and "choice:1" in t.options:
            t.choose("choice:1")
        else:
            _advance(t)
    raise AssertionError((name, t.request.get("kind"), t.options))


def _prepare(t, name, cost, helper):
    if name in RESPONSE:
        original = respond(t, RESPONSE[name][0], cost, *RESPONSE[name][1:])
        if name == "Choking Vines":
            t.forward(lambda: t.seat == 1 and t.view["phase"] == "COMBAT_DECLARE_BLOCKERS" and t.request["kind"] == "InputPassPriority")
        return original
    start = 1
    if name in OPPOSING:
        def opposing():
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
        opposing()
        if name == "Flourishing Grapple":
            play_other(t, "Mountain")
            play_other(t, "Raging Goblin")
        else:
            for _ in range(2 if name in {"Visions of Duplicity", "Whiplash Trap"} else 1):
                play_other(t, "Memnite")
                opposing()
        start = 3
    extra = len(PREPARE.get(name, ("", ""))[1]) + int(helper in {"Shock", "Careful Study"})
    for j in range(max(len(cost) + extra, 1)):
        main(t, start + 2*j)
        if name in WASTES:
            pool = {"Wastes", LAND}
            while not any(c["name"] in pool for c in t.own["hand"]):
                start += 2
                main(t, start + 2*j)
            left = cost.count("C") - sum(c["name"] == "Wastes" for c in t.own["battlefield"])
            available = {c["name"] for c in t.own["hand"]}
            t.use("hand", "Wastes" if "Wastes" in available and (left > 0 or LAND not in available) else LAND)
        else:
            t.use("hand", "Plains" if name == "Genju of the Fields" else LAND)
    if name in {"Rock Jockey", "Victimize"}:
        main(t, t.view["turn"] + 2)
    if helper == "Careful Study":
        pay(t, "U")
        t.use("hand", helper)
        discard = DISCARD[name]
        for _ in range(18):
            if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert discard in t.own["graveyard"]
                break
            target = next(("card:"+str(c["id"]) for c in t.own["hand"] if c["name"] == discard), None)
            if target in t.options and t.request["kind"] != "InputPassPriority" and not any(o["id"] == target and o.get("selected") for o in t.request["options"]):
                t.choose(target)
            elif target in t.options and "ok" not in t.options and t.request["kind"] == "InputSelectCardsFromList":
                t.choose(next("card:"+str(c["id"]) for c in t.own["hand"] if c["name"] == LAND and "card:"+str(c["id"]) in t.options))
            else:
                _advance(t)
    elif helper == "Endless One":
        for j in range(2 if name == "Victimize" else 1):
            t.use("hand", helper)
            for _ in range(18):
                if t.own["graveyard"].count(helper) == j+1 and not t.view["stackCount"]:
                    break
                _advance(t)
            assert t.own["graveyard"].count(helper) == j+1
        if name in {"Rescue from the Underworld", "Victimize"}:
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
    elif helper == "Shock":
        pay(t, "R")
        used = t.use("hand", helper)
        t.choose("player:2")
        _resolve(t, helper, used)
    elif name in PREPARE:
        pay(t, PREPARE[name][1])
        _resolve(t, helper, t.use("hand", helper))
    elif helper == "Memnite" and name not in WASTES:
        _resolve(t, helper, t.use("hand", helper))
    if name in {"Siren's Call", "Delirium"}:
        t.forward(lambda: t.view["turn"] % 2 == 0 and t.seat == 1 and t.view["phase"] == "MAIN1")
    for _ in range(cost.count("C")):
        t.use("battlefield", "Wastes")
        cost.remove("C")


DISCARD = {
    "Asmoranomardicadaistinaculdacar": "Memnite",
    "Confront the Past": "Jace Beleren",
    "Decoy Ploy": "Spider-Man, Web-Slinger",
}


def _convoke(name, spec):
    with table({name: 10, "Tome Scour": 8, "Llanowar Elves": 15, LAND: 27}, 1) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", LAND)
        pay(t, "GG")
        for _ in range(2):
            _resolve(t, "Llanowar Elves", t.use("hand", "Llanowar Elves"))
        main(t, 5)
        pay(t, "U")
        used = t.use("hand", "Tome Scour")
        t.choose("player:1")
        _resolve(t, "Tome Scour", used)
        assert len(t.own["graveyardCards"]) == 6
        _cast(t, name, spec)
        assert len(t.own["exileCards"]) == 5
        assert sum(c["name"] == "Llanowar Elves" and c["tapped"] for c in t.own["battlefield"]) == 2


def check(name, spec):
    if name == "False Orders":
        with table({name: 12, "Memnite": 12, LAND: 36}, 1, life=50, opponent={"Memnite": 60}) as t:
            t.use("hand", LAND)
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
            play_other(t, "Memnite")
            main(t, 3)
            t.forward(lambda: t.request["kind"] == "InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            t.forward(lambda: t.request["kind"] == "InputBlock")
            t.choose(next(k for k in t.options if k.startswith("block:")))
            t.choose("ok")
            t.forward(lambda: t.seat == 1)
            blocker, = [c for c in t.opp["battlefield"] if c["blocking"]]
            pay(t, "R")
            return _cast(t, name, spec, blocker["id"])
    if name == "Hogaak, Arisen Necropolis":
        return _convoke(name, spec)
    if name in SACRIFICE:
        return _land(name)
    land = "Plains" if name == "Genju of the Fields" else LAND
    helper = PREPARE.get(name, ("Memnite", ""))[0]
    if name in GRAVE:
        helper = "Endless One"
    if name == "Living Lore":
        helper = "Shock"
    if name == "Travel Through Caradhras":
        helper = "Forest"
    pool = {name: 12, helper: 12, land: 36}
    if name in {"Rescue from the Underworld", "Victimize"}:
        pool = {name: 10, helper: 9, "Memnite": 11, land: 30}
    if name == "Victimize":
        pool = {name: 10, helper: 17, "Memnite": 5, land: 28}
    if name in DISCARD:
        helper = "Careful Study"
        pool = {name: 10, helper: 8, DISCARD[name]: 12, land: 30}
    if name in WASTES:
        pool = {name: 10, "Wastes": 14, land: 36}
    if name in {"Emrakul, the Aeons Torn", "Ulalek, Fused Atrocity"}:
        pool = {name: 10, land: 50}
    opponent = {"Memnite": 60} if name in OPPOSING else None
    if name == "Flourishing Grapple":
        opponent = {"Mountain": 36, "Raging Goblin": 24}
    if name in RESPONSE:
        _, foe, basic, _ = RESPONSE[name]
        opponent = {basic: 36, foe: 24}
    with table(pool, 1, life=60, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = colors(card) if name != "Asmoranomardicadaistinaculdacar" else ["B"]
        if name == "Ulalek, Fused Atrocity":
            cost = list("WUBRG")
        if name == "Confront the Past":
            cost.append("G")
        if name in EXTRA:
            cost += list("GGGUB")
        original = _prepare(t, name, cost, helper)
        if land == LAND:
            pay(t, cost)
        _cast(t, name, spec, original)
        if name == "Expropriate":
            turn = t.view["turn"]
            for offset, seat in enumerate((1, 1, 2), 1):
                t.forward(lambda: t.view["turn"] == turn + offset and t.view["phase"] == "MAIN1")
                assert t.view["turnSeat"] == seat


