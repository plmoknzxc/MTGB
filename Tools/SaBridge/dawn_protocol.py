"""Check card identity, legal costs and resolution on the two live seat views."""
from dawn_response import COMBAT, SHOCK, ABILITY, RESPONSE
from delta_spell_protocol import LAND, KEYS, table, play_other, pay, mana_colors
from static_smoke import main
from wave_protocol import _resolve, _advance
import lunar_protocol

FIGHTS = {'Ambuscade',
 'Beastie Beatdown',
 'Betrayal at the Vault',
 'Bite Down',
 'Breaking of the Fellowship',
 'Clear Shot',
 'Colossal Collision',
 'Cosmic Hunger',
 'Diplomatic Relations',
 "Domri's Ambush",
 'Felling Blow',
 'Finishing Move',
 'Hard-Hitting Question',
 "Huatli's Final Strike",
 "Hunter's Edge",
 "It's Clobberin' Time!",
 'Kapow!',
 'Knockout Maneuver',
 "Master's Rebuke",
 'Mutiny',
 "Nature's Way",
 'Punishing Punch',
 'Quarrel',
 'Rabid Gnaw',
 'Ram Through',
 'Rocky Rebuke',
 'Run Over',
 'Severed Strands',
 'Spoils of the Hunt',
 'Stew the Coneys',
 'Super Combo',
 'Sylvan Smite',
 'Tail Slash',
 'Tenderize',
 'Troll Negotiations',
 'Windswift Slice',
 'Wing Puncture'}
GRAVE = {"Dead Reckoning", "Edgar's Awakening", "Foul Renewal", "Healing Technique",
         "Lie in Wait", "Morgue Burst", "Pyretic Rebirth", "Scour the Desert", "Vengeful Rebirth"}
EXILE = {"It's Clobberin' Time!", "Wisdom of Ages", "Recurring Insight", "Praetor's Counsel", "Mnemonic Betrayal",
         "Vengeful Rebirth", "Volcanic Vision", "Spelltwine"}
SPECIAL = {"Abhorrent Oculus","Aura Mutation","Charge of the Forever-Beast","Floating Shield",
           "Karn's Touch","Processor Assault","Spelltwine","Volcanic Vision","Word of Blasting",
           "Utopia Sprawl","Sanguine Sacrament","Old Stickfingers","Goldvein Hydra","Hangarback Walker",
           "Hungering Hydra","Lifeblood Hydra","Termagant Swarm","Tervigon","Mutagen Man, Living Ooze",
           "Springleaf Parade","Ingenious Prodigy","Extraordinary Journey","Hugs, Grisly Guardian"}


def check(name, spec):
    i = spec["fixture"]
    if name in {"Abhorrent Oculus", "Spelltwine", "Processor Assault"}:
        from dawn_response import check_additional
        return check_additional(name, spec)
    if i in COMBAT | SHOCK | ABILITY | RESPONSE:
        from dawn_response import check as response
        return response(name, spec)
    if i in (14222,14260,14371):
        from dawn_no_cost import check as free
        return free(name, spec)
    if spec["lane"] != "spell" and name not in SPECIAL:
        return lunar_protocol.check(name, spec)
    if spec["lane"] == "spell" and name not in SPECIAL | GRAVE | EXILE | FIGHTS:
        return lunar_protocol.check(name, spec)
    helper, extra = {
        "Aura Mutation": ("Rancor", "G"),
        "Karn's Touch": ("Sol Ring","G"),
        "Word of Blasting": ("Wall of Wood","G"),
        "Volcanic Vision": ("Revitalize", "GW"),
        "Spelltwine": ("Revitalize","GW"),
    }.get(name, ("Memnite",""))
    if name in GRAVE:
        helper = "Endless One"
    land = "Forest" if name == "Utopia Sprawl" else LAND
    foe = "Ornithopter" if name == "Wing Puncture" else "Memnite"
    pool = {name:12, helper:12, land:36}
    with table(pool,1,life=80,opponent={foe:60}) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        key = KEYS[name]
        assert card["printingKey"] == key
        cost = mana_colors(card, 2)
        t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
        for _ in range(2):
            play_other(t,foe)
            t.forward(lambda: t.seat == 2 and not t.view["stackCount"])
        for j in range(max(len(cost)+len(extra),1)):
            main(t, 2*j+3)
            t.use("hand",land)
        if extra:
            pay(t,extra)
        if name not in {"Charge of the Forever-Beast","Utopia Sprawl"}:
            t.use("hand",helper)
            for _ in range(30):
                if not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
                    break
                _advance(t)
        if land == LAND:
            pay(t,cost)
        seen = False
        before = t.own["libraryCount"]
        t.use("hand",name)
        for _ in range(80):
            if any(s["source"]["name"] == name and s["kind"] == "spell" for s in t.view["stackItems"]):
                for v in t.frame["views"]:
                    assert any(s["source"]["printingKey"] == key and s["kind"] == "spell" for s in v["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                zone = "exileCards" if name in EXILE else "graveyardCards" if spec["lane"]=="spell" else "battlefield"
                for v in t.frame["views"]:
                    owner=v["players"][0]
                    if name=="Sanguine Sacrament":
                        assert owner["libraryCount"]==before+1
                    else:
                        assert any(c["printingKey"] == key for c in owner[zone]), (name,zone)
                return
            if name == "Floating Shield" and "choice:3" in t.options:
                t.choose("choice:3")
            elif name == "It's Clobberin' Time!" and "choice:1" in t.options:
                t.choose("choice:1")
            elif "X =" in t.options.get("choice:2",""):
                t.choose("choice:2")
            else:
                _advance(t)
        raise AssertionError((name,t.options))
