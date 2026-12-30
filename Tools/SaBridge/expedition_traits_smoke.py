"""End-to-end checks for local expedition battle modifiers."""
import re
from pathlib import Path

from expedition_smoke import game, campaign, registered, DOG, PLAINS, key

LANDS={"npc_henzie_city":"2X2/321","npc_henzie_field":"M20/247","npc_henzie_tomb":"TMP/315","npc_narset_passage":"C19/270","npc_narset_tower":"40K/291","npc_narset_vault":"DKA/158","npc_narset_wolf_run":"ISD/243","npc_tyvar_beacon":"CMR/349","npc_tyvar_palace":"C13/310","npc_tyvar_sanctum":"C19/59","npc_tyvar_war_room":"CMR/361"}
RING="C19/221"

def setup(*names,carry=(),first=1,other=DOG,life=17):
    start=campaign(insight="cursed_insight" in names)
    start.update(ownLife=life,traits=["rogue_"+n+".txt" for n in names],carry=carry)
    return game([registered({PLAINS:26},p) for p in (DOG,other)],first=first,expedition=start)

def catalog_openings():
    """Load each definition alone via its real entry point. This only tests setup."""
    catalog = Path(__file__).with_name("variants") / "expedition_traits.rs"
    entries = re.findall(r'=>\s*\(\s*"rogue_(\w+)\.txt"\s*,\s*"([^"]*)"', catalog.read_text("utf8"))
    assert len(entries) == len({name for name, _ in entries}) == 142
    for name, land in entries:
        carried = name.startswith("npc_gonti_")
        with (setup(carry=[f"rogue_{name}.txt"]) if carried else setup(name)) as t:
            player = t.player(1)
            cards = player["commandCards"]
            assert len(cards) == 1 and cards[0]["name"] and cards[0]["currentRules"], name
            if land:
                assert [c["printingKey"] for c in player["battlefield"]] == [land], name
            # The telepathy relic starts revealing hands only after both players keep.
            t.choose("keep")
            t.choose("keep")
            t.send(dict(type="concede", seat=2))
            assert t.frame["winnerSeat"] == 1, name


def pregame():
    for effects,count in [(("wound_head",),6),(("chest_relic_of_wisdom",),8),
                          (("wound_head","chest_relic_of_wisdom","cursed_insight"),7)]:
        with setup(*effects) as t:
            assert t.player(1)["handCount"]==count
            assert t.player(2)["handCount"]==(8 if "cursed_insight" in effects else 7)
            assert len(t.player(1)["commandCards"])==len(effects)
    with setup(*LANDS) as t:
        assert sorted(c["printingKey"] for c in t.player(1)["battlefield"])==sorted(LANDS.values())
        assert not t.player(2)["battlefield"]
        t.main(1,1)

def carry():
    with setup("wound_left_leg",carry=[RING,"rogue_npc_gonti_curio.txt"]) as t:
        own=t.player(1)
        commander=key(own["commanders"][0])
        ring=key(next(c for c in own["commandCards"] if c["printingKey"]==RING))
        assert len(own["commandCards"])==3
        t.main(1,1)
        t.play(PLAINS)
        t.main(1,1)
        assert ring not in t.options and commander not in t.options
        t.main(3,1)
        t.play(PLAINS)
        t.main(3,1)
        assert commander in t.options and ring in t.options, t.options
        assert any(key(c)==ring for c in t.view["playableCommand"])
        t.choose(ring)
        t.main(3,1)
        assert any(c["printingKey"]==RING and not c.get("commander") for c in t.player(1)["battlefield"])
        assert not any(c["printingKey"]==RING for c in t.player(1)["commandCards"])

def boosts():
    with setup("chest_banner_of_champions","wrathful_watching","cursed_assault") as t:
        for seat,size,words in [(1,3,{"VIGILANCE"}),(2,5,{"VIGILANCE","DEATHTOUCH"})]:
            t.main(seat,seat)
            t.play(PLAINS)
            t.main(seat,seat)
            t.choose(key(t.player(seat)["commanders"][0]))
            t.main(seat,seat)
            creature=next(c for c in t.player(seat)["battlefield"] if c.get("commander"))
            assert (creature["power"],creature["toughness"])==(size,size),creature
            assert set(creature["keywords"])==words,creature

def upkeep():
    with setup("wrathful_resilience","cursed_graceful") as t:
        t.main(1,1)
        assert not t.player(1)["battlefield"]
        t.advance(lambda:t.request["kind"]=="OrderAbilities")
        orders=[int(k.split(":")[1]) for k in t.options if k.startswith("order:")]
        assert len(orders)==2
        t.send(dict(type="respond",seat=t.seat,requestId=t.request["requestId"],option="submit-order",order=orders))
        assert len(t.view["stackItems"])==2
        t.main(2,2)
        assert t.player(2)["life"]==50
        assert any(c["power"]==1 and "FLYING" in c["keywords"] for c in t.player(2)["battlefield"])

def discounts():
    for effect in ["wrathful_efficiency","cursed_bargain"]:
        with setup(effect,first=2,other="A25/36") as t:
            t.main(1,2)
            leader=key(t.player(2)["commanders"][0])
            assert leader not in t.options
            t.play(PLAINS)
            t.main(1,2)
            t.choose(leader)
            t.main(1,2)
            assert any(c.get("commander") for c in t.player(2)["battlefield"])

# Controller, final power/toughness and all displayed evergreen keywords.
CREATURES={
    "chest_banner_of_fervor":(1,2,"HASTE"),
    "chest_banner_of_stensia":(1,2,"FIRST_STRIKE"),
    "chest_banner_of_war":(1,2,"MENACE"),
    "chest_relic_of_strength":(1,4,"TRAMPLE"),
    "event_lost_connection_commander_weakened":(1,1,""),
    "event_planar_rift_commander_boost":(1,4,""),
    "wrathful_fervor":(2,2,"HASTE"),
    "wrathful_strength":(2,4,"TRAMPLE"),
    "cursed_asceticism":(2,2,"HEXPROOF"),
    "cursed_eternal":(2,4,"INDESTRUCTIBLE"),
    "cursed_crusader":(2,3,""),
    "npc_tyvar_augmented":(1,4,"HEXPROOF"),
    "npc_tyvar_bastion":(1,4,"INDESTRUCTIBLE"),
    "npc_tyvar_bloodsworn":(1,4,"HASTE"),
    "npc_tyvar_chef":(1,3,""),
    "chest_shield_of_faith":(1,2,"VIGILANCE LIFELINK HEXPROOF"),
}
def deploy(t,s):
    t.main(s,s)
    t.play(PLAINS)
    t.main(s,s)
    t.choose(key(t.player(s)["commanders"][0]))
    t.main(s,s)
    return next(c for c in t.player(s)["battlefield"] if c.get("commander"))

def creatures():
    for name,(seat,size,words) in CREATURES.items():
        with setup(name,life=5) as t:
            for s in [1,2]:
                c=deploy(t,s)
                pt=size if s==seat else 2
                assert (c["power"],c["toughness"])==(pt,pt),(name,c)
                assert set(c["keywords"])==(set(words.split()) if s==seat else set()),(name,c)
    with setup("event_lost_connection") as t:
        t.main(1,1)
        t.play(PLAINS)
        t.main(1,1)
        assert key(t.player(1)["commanders"][0]) not in t.options
        deploy(t,2)

def triggers():
    for name,seat,life,hand in [
        ("chest_idol_of_embers",2,48,8),
        ("chest_idol_of_ivory",1,20,7),
        ("chest_sigil_of_welcome",1,18,6),
        ("wrathful_feasting",2,50,7),
        ("chest_omen_of_nightmares",2,48,8),
        ("npc_tyvar_sage",1,17,7),
        ("chest_shield_of_convalescence",1,6,7),
        ("chest_shield_of_care",1,8,8)
    ]:
        with setup(name,life=5 if "shield" in name else 17) as t:
            if name in {"npc_tyvar_sage","chest_sigil_of_welcome","wrathful_feasting"}:
                deploy(t,seat)
            else:
                t.main(seat,seat)
            player=t.player(seat)
            assert (player["life"],player["handCount"])==(life,hand),(name,player["life"],player["handCount"])

    with setup("cursed_demonic") as t:
        deploy(t,2)
        t.main(3,1)
        assert any(c["power"]==5 and "FLYING" in c["keywords"] for c in t.player(2)["battlefield"])
    with setup("cursed_ramp") as t:
        for turn in (2,4):
            t.main(turn,2)
            assert [c["printingKey"] for c in t.player(2)["battlefield"]]==[PLAINS]
    with setup("chest_relic_of_obedience") as t:
        assert not deploy(t,1)["tapped"]
        assert deploy(t,2)["tapped"]
    for name,s in [("chest_charm_of_wilderness",1),("wrathful_wildness",2)]:
        with setup(name) as t:
            deploy(t,s)
            assert next(c for c in t.player(s)["battlefield"] if c["land"])["tapped"]
            t.main(s+1,3-s)
            assert not next(c for c in t.player(s)["battlefield"] if c["land"])["tapped"]
    for name,s in [("chest_relic_of_exploration",1),("wrathful_tyranny",2)]:
        with setup(name) as t:
            t.main(s,s)
            for _ in range(2):
                t.play(PLAINS)
                t.main(s,s)
            assert len(t.player(s)["battlefield"])==2
            assert key(t.player(s)["hand"][0]) not in t.options

def results():
    # The campaign consumes these after the match. Test the command projection
    # here, the amounts, charges and idempotence in VerifyExpeditionResult.
    for n in range(1,5):
        items=["chest_relic_of_wealth","chest_relic_of_regeneration",
               f"aether_continuum_engine_{min(3,n)}",f"aether_restoration_chamber_{n}"]
        with setup(*items) as t:
            assert len(t.player(1)["commandCards"])==4
            assert all(c["currentRules"] and c["name"] for c in t.player(1)["commandCards"])
            t.main(1,1)
            t.send(dict(type="concede",seat=2))
            assert t.frame["winnerSeat"]==1

if __name__=="__main__":
    for check in [catalog_openings,pregame,carry,boosts,upkeep,discounts,creatures,triggers,results]:
        check()
        print("PASS expedition",check.__name__)
