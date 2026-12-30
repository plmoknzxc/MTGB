"""Exercise live two-seat priority, cost, stack and zone identity for batch 202."""
from evasion_smoke import play_other
from delta_static_protocol import colors
from land_smoke import KEYS, table
from static_smoke import main
from pipeline_smoke import pay
from wave_protocol import _resolve, _advance


def check(name, spec):
    land = "Mana Confluence"
    copying = name in {"Gigantoplasm", "Surgical Metamorph", "Phyrexian Metamorph", "Undercover Operative", "Mirror Image", "Stunt Double", "Jwari Shapeshifter", "Omni-Changeling",
                       "Dack's Duplicate", "Sakashima's Student"}
    helper = "Universal Automaton" if name == "Jwari Shapeshifter" else "Memnite"
    opponent = None
    if name in {"Feed the Swarm", "Roadside Blowout", "Wolf Strike", "Horrific Assault", "Hunter's Mark", "Outmuscle", "Perilous Voyage"}:
        opponent = {"Memnite": 60}
    if name in {"Divide by Zero", "Infectious Rage", "Coral Net"}:
        helper = "Runeclaw Bear"
    if name in {"Flourishing Bloom-Kin", "Genju of the Cedars"}:
        land = "Forest"
    grave = name in {"Corpse Lunge", "Morbid Bloom", "Reanimate", "Bygone Marvels", "Corpse Explosion", "Ritual of the Returned"}
    pool = {name: 12, helper: 12, land: 36}
    if grave:
        pool = {name: 12, "Endless One": 12, helper: 12, land: 24}
    if name in {"Endbringer", "Reality Smasher", "Warping Wail", "Breaker of Creation","Eldritch Immunity","Eldrazi Linebreaker","Glaring Fleshraker","It That Heralds the End","Eldrazi Confluence","Devourer of Destiny"}:
        pool = {name: 12, helper: 12, "Wastes": 12, land: 24}
    # Supply real legal targets, including a second player and a creature
    # that has actually died. These are protocol checks, not effect fixtures.
    enemy = "Memnite"
    if name in {
        "Animist's Might", "Chandra's Triumph", "Closing Statement", "Dead Man's Chest",
        "Duel for Dominance", "Fragment Reality", "Legions to Ashes", "Malamet Battle Glyph",
        "Mimeofacture", "Nurgle's Rot", "Polliwallop", "Press the Enemy", "Ritual of the Machine",
        "Rona's Vortex", "Runic Shot", "Street Spasm", "Tail Swipe", "Trickster's Stratagem",
        "Your Fate Ends Here", "Rushing River", "Trade the Helm", "Grafted Identity", "Observed Stasis",
    }:
        opponent = {enemy: 60}
    if name in {"Cling to Dust", "Cosmic Rebirth", "Graveyard Shift", "Heroic Return",
                "Invoke Justice", "Rise from the Grave", "Sheoldred's Restoration",
                "Return Upon the Tide", "Too Greedily, Too Deep", "Scrounge for Eternity"}:
        grave = True
        pool = {name: 12, "Endless One": 12, helper: 12, land: 24}
    if name == "Cannibalize":
        pool = {name: 12, helper: 24, land: 24}
    if name in {"Active Volcano", "Red Elemental Blast", "Nissa's Defeat", "Hunt the Hunter"}:
        helper = "Runeclaw Bear" if name in {"Nissa's Defeat", "Hunt the Hunter"} else "Cloudfin Raptor"
        pool = {name: 12, helper: 12, land: 36}
    if name == "Calamity of the Titans":
        pool = {name:8, helper:10, "Wastes":14, land:28}
    if name == "Your Fate Ends Here":
        pool = {name: 18, land:42}
    if name == "Draco":
        pool = {name: 6, helper: 6, land: 48}
    if name in {"Zhulodok, Void Gorger", "Null Elemental Blast"}:
        pool = {name: 12, helper: 12, "Wastes": 6, land: 30}
    if name in {"Giant's Grasp", "Fire Giant's Fury", "Champions of the Perfect"}:
        helper = "Universal Automaton"
        pool = {name: 12, helper: 12, land: 36}
        if name == "Giant's Grasp":
            opponent = {enemy: 60}
    if name in {"Ashaya's Enduring Bond", "Kamahl's Druidic Vow", "Karn's Temporal Sundering", "Savage Order"}:
        helper = "Rumbling Baloth" if name == "Savage Order" else "Isamaru, Hound of Konda"
        pool = {name: 10, helper: 10, land: 40}
        opponent = {enemy: 60}
    if name == "Feast of Blood":
        helper = "Vampire Lacerator"
        pool = {name: 12, helper: 20, land: 28}
        opponent = {enemy: 60}
    if name in {"Decomposition","Chandra's Defeat","Break the Ice"}:
        enemy, enemy_land, enemy_lands = {
            "Decomposition": ("Walking Corpse","Swamp",2),
            "Chandra's Defeat": ("Raging Goblin","Mountain",1),
            "Break the Ice": ("Wastes","Wastes",0),
        }[name]
        opponent = {enemy_land:36, enemy:24} if enemy_lands else {enemy:60}
    if name in {"Daybreak Coronet","Lion Umbra","Aura Finesse"}:
        pool = {name:12, helper:12, "Holy Strength":12, land:24}
        opponent = {enemy:60}
    if name in {"Mark for Death","Grave Studies"}:
        opponent = {enemy:60}
    if name == "Moritte of the Frost":
        copying = True
    if name == "Proft, Sinister Mastermind":
        pool = {name:8, land:23, "Endless One":29}
        helper = "Endless One"
    if name in {"Abuelo's Awakening", "Sins of the Past", "Mnemonic Deluge"}:
        pool = {name:8, helper:12, "Shock":10, land:30}
        if name != "Abuelo's Awakening":
            helper = "Shock"
            pool = {name:8, helper:10, land:42}
    if name in {"Glyph of Doom", "Null Elemental Blast"}:
        helper = "Wall of Hope" if name == "Glyph of Doom" else "Watchwolf"
        pool = {name:12, helper:12, land:36}
        if helper == "Watchwolf":
            pool = {name:12, helper:12, "Wastes":12, land:24}
    if name in {"Runic Shot","Swift Reckoning","Swallow Whole","Piercing Rays"}:
        pool = {name:12, helper:12, "Llanowar Elves":12, land:24}
    if name == "Hex":
        pool = {name:8, helper:24, land:28}
        opponent = {enemy:60}
    if name in {"Hunt the Hunter", "Ritual of the Machine", "Your Fate Ends Here"}:
        enemy = "Wind Drake" if name == "Your Fate Ends Here" else "Runeclaw Bear"
        enemy_land = "Island" if enemy == "Wind Drake" else "Forest"
        enemy_lands = 3 if enemy == "Wind Drake" else 2
        opponent = {enemy_land: 36, enemy: 24}
    if name in {"Refute Destiny", "Coils of the Medusa"}:
        helper = "Runeclaw Bear"
        pool = {name: 12, helper: 12, land: 36}
    if name == "Nissa's Defeat":
        enemy = "Forest"
        opponent = {enemy: 60}
    if name in {"Gruesome Encore","Visions of Dread","Spoils of Evil"}:
        enemy = "Endless One"
        opponent = {enemy: 60}
    if name in {"Too Greedily, Too Deep", "Too Evil to Stay Dead"}:
        grave = True
        helper = "Endless One"
        pool = {name: 12, helper: 12, land: 36}
    with table(pool, 1, life=60, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        key = card["printingKey"]
        assert key == KEYS[name]
        if "Land" in card["currentType"].split():
            main(t, 1)
            t.use("hand", name)
            for _ in range(32):
                if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                    # No land is available to return on the first turn.
                    sacrificed = name in {"Dormant Volcano", "Dromar's Cavern", "Everglades", "Jungle Basin", "Karoo"}
                    zone = "graveyardCards" if sacrificed else "battlefield"
                    for v in t.frame["views"]:
                        assert any(c["printingKey"] == key for c in v["players"][0][zone]), (name, zone)
                    return
                _advance(t)
            raise AssertionError((name, t.request["kind"]))
        cost = colors(card)
        if name == "Fierce Retribution":
            cost = list("GGGGGW")  # Cleave removes the attacking restriction.
        if name == "Mudbutton Cursetosser":
            cost.extend(["G", "G"])
        start = 1
        if name == "Squealing Devil":
            cost = ["B","R"]
        if enemy in {"Runeclaw Bear", "Wind Drake", "Walking Corpse", "Raging Goblin"}:
            for j in range(enemy_lands):
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2*j+2 and t.view["phase"] == "MAIN1")
                play_other(t, enemy_land)
            play_other(t, enemy)
            start += enemy_lands * 2
        elif opponent:
            start += 2
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
            play_other(t, enemy)
            if enemy == "Endless One":
                assert t.options["choice:0"] == "0"
                t.choose("choice:0")
                for _ in range(24):
                    if any(c["name"] == enemy for c in t.opp["graveyardCards"]):
                        break
                    _advance(t)
                assert any(c["name"] == enemy for c in t.opp["graveyardCards"])
        extras = {"Wall of Hope":"W", "Watchwolf":"GW", "Runeclaw Bear": "GG", "Universal Automaton":"G", "Cloudfin Raptor":"U",
                  "Vampire Lacerator":"BB", "Isamaru, Hound of Konda":"W", "Rumbling Baloth":"GGGG"}
        extra = len(extras.get(helper,"")) + int("Holy Strength" in pool) + int("Shock" in pool)
        for j in range(max(len(cost), 1) + extra):
            main(t, 2*j+start)
            if name == "Calamity of the Titans":
                wastes = sum(c["name"] == "Wastes" for c in t.own["battlefield"])
                ready = any(c["name"] == "Wastes" for c in t.own["hand"])
                t.use("hand", "Wastes" if ready and (wastes < 2 or not any(c["name"] == land for c in t.own["hand"])) else land)
            else:
                t.use("hand", "Wastes" if "C" in cost and j < cost.count("C") else land)
            if "Llanowar Elves" in pool and j == 0:
                pay(t,"G")
                _resolve(t,"Llanowar Elves",t.use("hand","Llanowar Elves"))
        if "Llanowar Elves" in pool:
            if len(cost) == 1:
                main(t, start+2)
            t.use("battlefield","Llanowar Elves")
        if grave:
            t.use("hand", "Endless One")
            for _ in range(30):
                if any(c["name"] == "Endless One" for c in t.own["graveyardCards"]):
                    break
                _advance(t)
            assert any(c["name"] == "Endless One" for c in t.own["graveyardCards"])
        while "C" in cost:
            cost.remove("C")
            t.use("battlefield", "Wastes")
        if helper == "Universal Automaton":
            pay(t, "G")
        if helper == "Isamaru, Hound of Konda":
            # There is enough mana, but no legendary creature or planeswalker yet.
            assert t.seat == 1 and t.request["kind"] == "InputPassPriority", name
            spells = {"card:" + str(c["id"]) for c in t.own["hand"] if c["name"] == name}
            assert spells and spells.isdisjoint(t.options), (name, spells, t.options)
        if helper in {"Wall of Hope", "Watchwolf", "Vampire Lacerator", "Isamaru, Hound of Konda", "Rumbling Baloth"}:
            pay(t, extras[helper])
        if helper == "Cloudfin Raptor":
            pay(t, "U")
        if helper == "Runeclaw Bear":
            pay(t, "GG")
        if helper not in {"Endless One", "Shock"} and helper in pool and name != "Calamity of the Titans":
            _resolve(t, helper, t.use("hand", helper))
        if name == "Hex":
            for _ in range(4):
                _resolve(t, helper, t.use("hand",helper))
        if name == "Proft, Sinister Mastermind":
            for i in range(7):
                for _ in range(12):
                    if any(c["name"] == "Endless One" for c in t.own["hand"]):
                        break
                    main(t, t.view["turn"] + 2)
                t.use("hand","Endless One")
                for _ in range(24):
                    if len(t.own["graveyardCards"]) == i+1:
                        break
                    _advance(t)
                assert len(t.own["graveyardCards"]) == i+1
        if "Shock" in pool:
            pay(t,"R")
            shot = t.use("hand","Shock")
            if name == "Abuelo's Awakening":
                t.choose("card:"+str(next(c["id"] for c in t.own["battlefield"] if c["name"]==helper)))
            _resolve(t,"Shock",shot)
        if "Holy Strength" in pool:
            pay(t,"W")
            aura = t.use("hand","Holy Strength")
            if name == "Lion Umbra":
                t.choose("card:"+str(next(c["id"] for c in t.own["battlefield"] if c["name"]==helper)))
            _resolve(t,"Holy Strength", aura)
        if name in {"Cannibalize","Feast of Blood"}:
            _resolve(t, helper, t.use("hand", helper))
        if land == "Mana Confluence":
            pay(t, cost)
        t.use("hand", name)
        old_ids = {c["id"] for c in t.own["hand"] if c["name"] == name and c["id"] != card["id"]}
        before = t.own["libraryCount"]
        copied = False
        seen = False
        for _ in range(80):
            if any(c["source"]["name"] == name and c["kind"] == "spell" for c in t.view["stackItems"]):
                for v in t.frame["views"]:
                    assert any(c["kind"] == "spell" and c["source"]["printingKey"] == key
                               for c in v["stackItems"])
                seen = True
            elif seen and name == "One with Death" and t.frame["type"] == "ended":
                assert t.frame["winnerSeat"] == 2 and len(t.frame["views"]) == 2
                assert all(not view["stackCount"] for view in t.frame["views"])
                return
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                zone = "graveyardCards" if spec["lane"] == "spell" else "battlefield"
                if name in {"A-Alrund's Epiphany", "Karn's Temporal Sundering", "Sins of the Past", "Mnemonic Deluge", "Heartless Conscription", "Consuming Vapors", "Distortion Strike", "Fevered Suspicion", "Taigam's Strike"}:
                    zone = "exileCards"
                if name in {"A-Acererak the Archlich", "Pulse of the Dross", "Pulse of the Grid"}:
                    assert any(c["name"] == name and c["id"] not in old_ids for c in t.own["hand"])
                    return
                if name in {"Pyretic Hunter", "Phyrexian Marauder", "Cryptborn Horror", "Body Double", "Nighthowler", "Gaea's Liege",
                            "Mox Diamond", "Spinal Parasite", "A-Ochre Jelly", "A-Precipitous Drop"}:
                    # X=0 leaves the Jelly at 0/0. The Aura's -2/-2 kills its Memnite.
                    if name == "A-Precipitous Drop":
                        assert any(c["name"] == helper for c in t.own["graveyardCards"])
                    # Empty graveyards, no Forest, no discard or only one color paid.
                    # These fixtures have no surviving permanent on resolution.
                    zone = "graveyardCards"
                if name in {"Skyfisher Spider","Their Number Is Legion","Bygone Marvels"}:
                    zone = "exileCards"
                if name == "Ruthless Lawbringer":
                    zone = "graveyardCards"
                # With no prior creatures in graveyards, X=0, no Swamps or
                # no champion fodder these permanents do not survive. Auras
                # that kill the 1/1 helper also fall off as a state-based action.
                if name in {"Boggart Mob", "Boneyard Mycodrax", "Clutch of Undeath",
                            "Drakestown Forgotten", "Embodiment of Agonies", "Gift of Fangs",
                            "Golgari Grave-Troll", "Hecatomb", "Hooded Hydra", "Inferno Project",
                            "Korlash, Heir to Blackblade", "Maga, Traitor to Mortals", "Marketback Walker",
                            "Molten Man, Inferno Incarnate", "Nyx Infusion", "Phyrexian Boon", "Serra's Boon",
                            "Skyshroud War Beast", "Tahngarth's Rage", "Vastwood Hydra", "War Elemental",
                            "Wren's Run Packmaster", "Phlage, Titan of Fire's Fury", "Patagia Viper",
                            "Crypt Champion"}:
                    zone = "graveyardCards"
                if name in {"Improvisation Capstone", "Sheoldred's Restoration", "The Needs of the Many",
                            "Blossoming Calm", "Discontinuity", "Eldritch Evolution", "Emergency Powers",
                            "Ill-Gotten Gains", "Pair o' Dice Lost", "Worst Fears", "Burn Away"}:
                    zone = "exileCards"
                for v in t.frame["views"]:
                    owner = v["players"][0]
                    if copying:
                        assert copied
                        clone, = [c for c in owner[zone] if c["printingKey"] == key]
                        stats = (3,3) if name == "Moritte of the Frost" else (1,1)
                        assert clone["name"] == helper and (clone["power"], clone["toughness"]) == stats
                        assert len([c for c in owner[zone] if c["name"] == helper]) == 2
                    elif name in {"Beacon of Immortality", "Nexus of Fate", "Approach of the Second Sun"}:
                        assert owner["libraryCount"] == before + 1
                    else:
                        assert any(c["printingKey"] == key for c in owner[zone]), (name, zone)
                return
            if copying and not copied and t.request["kind"] == "InputSelectCardsFromList" and "confirm-cards" in t.options:
                model = "card:" + str(next(c["id"] for c in t.own["battlefield"] if c["name"] == helper))
                assert model in t.options
                t.choose(model)
                copied = True
                continue
            _advance(t)
        raise AssertionError((name, t.request["kind"], list(t.options)))
