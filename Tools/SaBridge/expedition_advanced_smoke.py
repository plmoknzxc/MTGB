"""Expedition rule tests on the real two-seat worker. Setup uses synthetic decks."""
from expedition_choices_smoke import MEMNITE,carried
from expedition_smoke import registered, game, campaign
from expedition_traits_smoke import setup,deploy,key,DOG,PLAINS,RING

def scenario(*traits,left=None,right=None,carry=(),seed=819,plane=None,life=17,first=1,ai=()):
    start=campaign(plane)
    start.update(traits=["rogue_"+n+".txt" for n in traits],carry=carry,ownLife=life)
    decks=[registered(cards or {PLAINS:26},DOG) for cards in (left,right)]
    return game(decks,seed=seed,first=first,expedition=start,ai=ai)

def give(t,k):
    t.choose(carried(t,k))
    t.main(t.view["turn"],1)
def mana(t,s=1):
    t.main(s,s)
    t.play(PLAINS)
    t.main(s,s)
def swing(t,s=1):
    t.advance(lambda:t.request["kind"]=="InputAttack" and t.seat==s)
    t.choose("attack-all")
    t.choose("ok")
    t.advance(lambda:t.view["phase"]=="MAIN2")

def token_board():
    for name in ("chest_banner_of_chrysalis","chest_charm_of_fae"):
        effects=[name] if name.endswith("fae") else [name,"chest_sigil_of_the_goblin"]
        with scenario(*effects,carry=[MEMNITE,RING]) as t:
            mana(t)
            give(t,MEMNITE)
            give(t,RING)
            if name.endswith("fae"):
                t.main(2,2)
                assert {c["name"] for c in t.player(1)["battlefield"] if c["name"].endswith(" Token")}=={
                    "Clue Token","Treasure Token","Food Token"}
            else:
                goblin=next(c for c in t.player(1)["battlefield"] if c["name"]=="Goblin Token")
                assert set(goblin["keywords"])=={"HASTE","FLYING"} and goblin["power"]==1
                swing(t)
                assert t.view["turn"]==1 and t.player(2)["life"]==48
    with scenario("chest_sigil_of_the_molten",carry=[MEMNITE]) as t:
        t.main(1,1)
        t.choose(carried(t,MEMNITE))
        t.advance(lambda:t.request["kind"]=="InputSelectTargets")
        t.choose("player:2")
        t.main(1,1)
        assert t.player(2)["life"]==48

def combat_mods():
    for n in ("chest_sigil_of_the_military","chest_sigil_of_abzan","chest_sigil_of_the_veil",
              "chest_charm_of_the_god_pharaoh"):
        with scenario(n,carry=[MEMNITE]) as t:
            if n.endswith("military"): deploy(t,1)
            else: t.main(1,1)
            give(t,MEMNITE)
            swing(t)
            assert t.view["turn"]==3
            if n.endswith("abzan"):
                assert t.player(2)["life"]==47
                assert any("MENACE" in c["keywords"] for c in t.player(1)["battlefield"])
            elif n.endswith("military"):
                assert t.player(1)["handCount"]==8 and t.player(2)["life"]==46
            elif n.endswith("veil"):
                assert not t.player(1)["battlefield"]
                t.main(5,1)
                assert any(c["printingKey"]==MEMNITE for c in t.player(1)["battlefield"])
            else:
                t.main(4,2)
                assert t.player(2)["life"]==47

def targeted():
    for name,s in [("chest_sigil_of_the_kingdom",1),("chest_shield_of_machination",1),
                   ("wrathful_machination",2),("wrathful_kingdom",2)]:
        with scenario(name) as t:
            deploy(t,s)
            t.main(s+2,s)
            t.play(PLAINS)
            t.advance(lambda:t.request["kind"]=="InputAttack")
            dog=next(c for c in t.player(s)["battlefield"] if c["creature"])
            assert dog["power"]==(3 if name.endswith("kingdom") else 2)
            assert ("INDESTRUCTIBLE" in dog["keywords"])==name.endswith("machination")


def exile_and_timing():
    for trait,count in [("chest_idol_of_luck",1),("chest_charm_of_the_wasteland",2)]:
        with scenario(trait) as t:
            t.main(1,1)
            exile=[key(c) for c in t.player(1)["exileCards"]]
            assert len(exile)==count and all(k in t.options for k in exile)
            if count==2:
                t.choose(exile[1])
                t.main(1,1)
                assert len(t.player(1)["battlefield"])==1
            t.main(3,1)
            p=t.player(1)
            assert p["handCount"]==(8 if count==1 else 7)
            assert key(p["exileCards"][0])==exile[0] and exile[0] not in t.options
            assert len([c for c in p["exileCards"] if key(c) in t.options])==count
    with scenario("chest_relic_of_endless_water") as t:
        t.main(5,1)
        assert t.player(1)["handCount"]==9
    with scenario("chest_relic_of_insight",first=2) as t:
        assert t.player(1)["handCount"]==7
        t.advance(lambda:t.seat==1 and "again" in t.options)
        t.choose("again")
        assert t.player(1)["handCount"]==7
        t.advance(lambda:t.request["kind"]=="InputLondonMulligan")
        t.choose(key(t.player(1)["hand"][0]))
        t.choose("ok")
        t.main(2,1)
        assert t.player(1)["handCount"]==7
    with scenario("chest_relic_of_insight","chest_charm_of_high_score") as t:
        deploy(t,1)
        t.advance(lambda:t.request["kind"]=="InputSelectCardsFromList")
        assert t.view["phase"]=="CLEANUP" and t.player(1)["handCount"]==8
        t.choose(key(t.player(1)["hand"][0]))
        if t.request["kind"]=="InputSelectCardsFromList":t.choose("ok")
        t.main(2,2)
        assert t.player(1)["handCount"]==7
    with scenario("chest_relic_of_telepathy") as t:
        t.choose("keep")
        t.choose("again")
        t.advance(lambda:t.request["kind"]=="InputLondonMulligan")
        assert not t.view["players"][1]["hand"]
        t.choose(key(t.player(2)["hand"][0]))
        t.choose("ok")
        t.main(1,1)
        assert len(t.view["players"][1]["hand"])==6 and not t.views[1]["players"][0]["hand"]
        t.main(2,2)
        assert len(t.view["players"][1]["hand"])==7 and not t.views[1]["players"][0]["hand"]

def board_effects():
    for n,s,count in [("npc_henzie_dramatic_entrance",1,2),("cursed_summon",2,1)]:
        with scenario(n,left={MEMNITE:25} if s==1 else None,right={MEMNITE:25} if s==2 else None,
                      carry=[MEMNITE]) as t:
            t.main(s,s)
            assert [c["printingKey"] for c in t.player(s)["battlefield"]]==[MEMNITE]*count
            if s==1:
                assert carried(t,MEMNITE) not in t.options
                assert not any(key(c) in t.options for c in t.player(s)["hand"])
            t.main(s+2,s)
            assert len(t.player(s)["battlefield"])==count
    with scenario("chest_banner_of_rites") as t:
        deploy(t,1)
        t.main(3,1)
        t.choose(key(next(c for c in t.player(1)["battlefield"] if c.get("commander"))))
        assert [t.options[f"choice:{i}"] for i in range(5)]==["{W}","{U}","{B}","{R}","{G}"]
        t.choose("choice:4")
        t.main(3,1)
        assert t.player(1)["manaPool"]==[0,0,0,0,1,0]
        assert next(c["tapped"] for c in t.player(1)["battlefield"] if c.get("commander"))
    with scenario("npc_tyvar_cultist") as t:
        c=deploy(t,1)
        assert c["power"]==c["toughness"]==5 and {"FLYING","DEATHTOUCH","WARD"}<=set(c["keywords"])
        t.main(3,1)
        assert [c["printingKey"] for c in t.player(1)["battlefield"]]==[DOG]
    with scenario("chest_idol_of_the_ringcaller",carry=[MEMNITE]) as t:
        t.main(1,1)
        give(t,MEMNITE)
        t.main(3,1)
        t.advance(lambda:t.request["kind"]=="InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.advance(lambda:t.request["kind"]=="InputSelectCardsFromList")
        assert t.view["phase"]=="COMBAT_DECLARE_ATTACKERS" and t.player(1)["handCount"]==9
        t.choose(key(t.player(1)["hand"][0]))
        if t.request["kind"]=="InputSelectCardsFromList":t.choose("ok")
        t.advance(lambda:t.view["phase"]=="MAIN2")
        assert t.player(1)["handCount"]==8 and t.player(2)["life"]==48

def planes(name,seed,life=9):
    return scenario(name,plane="Stronghold Furnace",seed=seed,life=life,
                    left={MEMNITE:30},right={PLAINS:30})

def roll(t):
    t.main(1,1)
    original=t.view["planarCards"][0]["id"]
    t.choose("card:"+str(t.view["planarDieId"]))
    return original

def select_one(t):
    t.advance(lambda:t.request["kind"]=="InputSelectCardsFromList")
    t.choose(next(k for k in t.options if k.startswith("card:")))
    if "ok" in t.options and t.request["kind"]=="InputSelectCardsFromList":
        t.choose("ok")

def walkers():
    for seed in [1,6]:
        walk=seed==6
        for trait in ("mind","matter"):
            for take in [True,False]:
                with planes("npc_narset_"+trait+"walker",seed) as t:
                    roll(t)
                    t.advance(lambda:t.request["kind"]=="InputConfirm")
                    t.choose("yes" if take else "no")
                    if take and (trait=="matter" or not walk):
                        select_one(t)
                    t.main(1,1)
                    p=t.player(1)
                    if trait=="matter":
                        assert p["handCount"]==7-int(take)
                        assert [(c["printingKey"],c["tapped"]) for c in p["battlefield"]]==(
                            [(MEMNITE,not walk)] if take else [])
                    else:
                        assert p["handCount"]==7+int(take and walk)
                        assert len(p["graveyardCards"])==int(take and not walk)
        for life in [9,11]:
            with planes("npc_narset_lightwalker",seed,life) as t:
                roll(t)
                t.main(1,1)
                assert t.player(1)["life"]==life+(5 if walk else int(life<=10))
        for trait in ("dark","chaos"):
            with planes("npc_narset_"+trait+"walker",seed) as t:
                old=roll(t)
                if walk:
                    t.advance(lambda:t.request["kind"]=="InputSelectTargets")
                    t.choose("player:2")
                t.main(1,1)
                assert t.view["planarLastRoll"]==[1,"planeswalk" if walk else "blank"]
                # The furnace doubles both the trait's damage and chaos damage.
                assert t.player(2)["life"]==49-((6 if walk else 2) if trait=="dark" else (2 if walk else 0))
                assert (old!=t.view["planarCards"][0]["id"])==(walk and trait!="chaos")

def extra_die():
    for seed,faces in [(6,["planeswalk","blank"]),(7,["blank","chaos"]),(1,["blank"])]:
        for i,face in enumerate(faces):
            with planes("chest_relic_of_ichor",seed) as t:
                old=roll(t)
                if len(faces)>1:
                    labels={"blank":"空白","planeswalk":"时空行走","chaos":"混沌"}
                    assert t.request["kind"]=="dialog" and t.seat==1
                    assert list(t.options.values())==[labels[f] for f in faces]
                    assert not t.view.get("planarLastRoll")
                    t.choose(f"choice:{i}")
                if face=="chaos":
                    t.advance(lambda:t.request["kind"]=="InputSelectTargets")
                    t.choose("player:2")
                t.main(1,1)
                assert t.player(2)["life"]==(47 if face=="chaos" else 49)
                for view in t.views:
                    assert view["planarLastRoll"]==[1,face] and view["planarDieCost"]==1
                    assert (old!=view["planarCards"][0]["id"])==(face=="planeswalk")

BOLT="2ED/162"
MOUNTAIN="10E/376"
STONE="10E/335"

def cursed_opponent():
    with scenario("cursed_overlord",right={MEMNITE:26}) as t:
        t.advance(lambda:"no" in t.options)
        assert t.view["turn"]==2 and t.seat==2
        t.choose("no")
        t.main(2,2)
        t.play(MEMNITE)
        t.main(2,2)
        t.advance(lambda:t.view["turn"]==4 and t.request["kind"]=="InputSelectTargets")
        target=key(t.player(2)["battlefield"][0])
        assert t.seat==2 and set(t.options)=={"ok",target}
        t.choose(target)
        t.advance(lambda:"yes" in t.options)
        assert t.seat==2
        t.choose("yes")
        t.main(4,2)
        assert [c["name"] for c in t.player(2)["battlefield"]]==["Memnite"]*2
        assert sum(bool(c.get("token")) for c in t.player(2)["battlefield"])==1
    with scenario("wrathful_vigor",right={"C13/275":26}) as t:
        t.main(2,2)
        t.play("C13/275")
        t.main(2,2)
        assert not t.player(2)["battlefield"][0]["tapped"]

def counter_or_play():
    for power in [True,False]:
        for accept,same in [(True,True),(True,False),(False,True)]:
            trait="chest_omen_of_powerbalance" if power else "chest_omen_of_counterbalance"
            with scenario(trait,left={(MEMNITE if same else RING):26},right={MEMNITE:26}) as t:
                t.main(2,2)
                t.play(MEMNITE)
                t.advance(lambda:"yes" in t.options)
                assert t.seat==1
                t.choose("yes" if accept else "no")
                for _ in range(25):
                    if "confirm-cards" in t.options:
                        t.choose("confirm-cards")
                    elif t.request["kind"]=="InputSelectCardsFromList":
                        assert power and accept and same and t.seat==1
                        select_one(t)
                    elif not t.view["stackCount"]:
                        break
                    else:
                        t.choose("ok")
                t.main(2,2)
                assert len(t.player(1)["battlefield"])==int(power and accept and same)
                assert len(t.player(2)["graveyardCards"])==int(not power and accept and same)
                assert len(t.player(2)["battlefield"])==int(power or not (accept and same))

def attack_taxes():
    with scenario("chest_shield_of_ghosts") as t:
        deploy(t,2)
        swing(t,2)
        assert t.player(1)["life"]==15 and all(c["tapped"] for c in t.player(2)["battlefield"])
    for shield in [True,False]:
        with scenario("chest_shield_of_ghosts" if shield else "chest_omen_of_dissipation",
                      right={MEMNITE:26}) as t:
            t.main(2,2)
            t.play(MEMNITE)
            t.main(4,2)
            t.advance(lambda:t.request["kind"]=="InputAttack")
            if shield:
                assert "attack-all" not in t.options
                t.choose(next(k for k in t.options if k.startswith("attack:")))
                assert "ok" not in t.options
                t.choose("reset-attacks")
            else:
                t.choose("attack-all")
            t.choose("ok")
            t.advance(lambda:t.view["phase"]=="MAIN2")
            assert t.player(1)["life"]==(17 if shield else 16)
            assert len(t.player(2)["battlefield"])==int(shield)
            if not shield:
                assert t.player(2)["handCount"]==9
    with scenario("event_among_murderers_confession") as t:
        assert "MENACE" in deploy(t,1)["keywords"]
        deploy(t,2)
        t.advance(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
        t.choose("attack-all")
        t.choose("ok")
        t.advance(lambda:t.view["phase"]=="MAIN2" or t.request["kind"]=="InputBlock")
        assert t.view["phase"]=="MAIN2" and t.player(1)["life"]==15

def spells():
    with scenario("chest_shield_of_the_gods",right={MOUNTAIN:13,BOLT:13}) as t:
        t.main(2,2)
        t.play(MOUNTAIN)
        t.main(2,2)
        t.play(BOLT)
        assert "player:1" not in t.options and "player:2" in t.options
        t.choose("player:2")
        t.main(2,2)
        assert t.player(2)["life"]==46 and t.player(1)["life"]==17
    with scenario("chest_sigil_of_multicolor",left={MOUNTAIN:26},carry=["GPT/149"]) as t:
        t.main(1,1)
        t.play(MOUNTAIN)
        t.main(1,1)
        t.choose(carried(t,"GPT/149"))
        t.advance(lambda:t.request["kind"]=="InputSelectTargets")
        t.choose("player:2")
        t.main(1,1)
        assert t.player(2)["life"]==47
    with scenario("chest_charm_of_the_dead","cursed_dictator","chest_sigil_of_the_flame",
                  left={MOUNTAIN:26},right={MEMNITE:26},carry=[MEMNITE,BOLT]) as t:
        t.main(1,1)
        t.play(MOUNTAIN)
        t.main(1,1)
        give(t,MEMNITE)
        t.main(2,2)
        t.play(MEMNITE)
        t.main(3,1)
        bolt=carried(t,BOLT)
        t.choose(bolt)
        assert t.request["sourceCard"]["zone"]=="Command" and key(t.request["sourceCard"])==bolt
        t.choose(key(t.player(2)["battlefield"][0]))
        t.main(4,2)
        assert [c["printingKey"] for c in t.player(1)["battlefield"]]==[MOUNTAIN]
        assert not t.player(2)["battlefield"] and (t.player(1)["life"],t.player(2)["life"])==(19,47)
    with scenario("chest_sigil_of_the_beanstalk",carry=[RING,"10E/39"]) as t:
        mana(t)
        give(t,RING)
        for turn in (3,5):
            t.main(turn,1)
            t.play(PLAINS)
            t.main(turn,1)
        assert t.player(1)["handCount"]==6
        give(t,"10E/39")
        assert t.player(1)["handCount"]==7

def tyvar():
    for grave in (True,False):
        trait="npc_tyvar_criminal" if grave else "npc_tyvar_brawler"
        with scenario(trait,left=None if grave else {PLAINS:13,RING:13}) as t:
            dog=deploy(t,1)
            assert ("MENACE" in dog["keywords"])==grave
            for turn in (3,5,7,9):
                t.main(turn,1)
                p=t.player(1)
                dog=next(c for c in p["battlefield"] if c.get("commander"))
                if grave:
                    assert len(p["graveyardCards"])==max(0,(turn-5)//2)
                    assert dog["power"]==2+len(p["graveyardCards"])
                    continue
                exile=p["exileCards"]
                assert len(exile)==turn//2 and key(exile[-1]) in t.options
                assert all(key(c) not in t.options for c in exile[:-1])
                assert exile[-1]["printingKey"]==(RING if turn==9 else PLAINS)
                assert dog["power"]==(3 if turn==9 else 2)
            if not grave:
                t.choose(key(exile[-1]))
                t.main(9,1)
                assert any(c["printingKey"]==RING for c in t.player(1)["battlefield"])
    with scenario("npc_tyvar_charlatan",right={MEMNITE:26},carry=[RING]) as t:
        deploy(t,1)
        t.main(2,2)
        t.play(MEMNITE)
        t.main(3,1)
        give(t,RING)
        t.play(PLAINS)
        t.main(3,1)
        dog=next(c for c in t.player(1)["battlefield"] if c.get("commander"))
        t.choose(key(dog))
        assert t.request["kind"]=="InputSelectTargets" and key(dog) not in t.options
        t.choose(key(t.player(2)["battlefield"][0]))
        t.main(3,1)
        copied=next(c for c in t.player(1)["battlefield"] if c.get("commander"))
        assert copied["name"]=="Memnite" and copied["power"]==1
        assert all(c["tapped"] for c in t.player(1)["battlefield"] if not c["creature"])

def granted_keywords():
    for copies in range(3):
        with scenario("event_eternal_crusade_codex_astartes",left={MEMNITE:10,PLAINS:16},carry=[RING]) as t:
            mana(t)
            give(t,RING)
            if copies==2:
                t.main(3,1)
                t.play(PLAINS)
                t.main(3,1)
            t.play(MEMNITE)
            assert "小队" in t.request["message"] and "choice:3" not in t.options
            t.choose("choice:"+str(copies))
            t.main(3 if copies==2 else 1,1)
            troops=[c for c in t.player(1)["battlefield"] if c["name"]=="Memnite"]
            assert len(troops)==1+copies and sum(bool(c.get("token")) for c in troops)==copies
    with scenario("event_neon_lid_ninjutsu_mastery",left={MEMNITE:10,PLAINS:16},carry=[RING,"J22/256"]) as t:
        mana(t)
        give(t,"J22/256")
        t.main(3,1)
        t.play(PLAINS)
        t.main(3,1)
        give(t,RING)
        before=next(c for c in t.player(1)["battlefield"] if c["creature"])
        t.advance(lambda:t.request["kind"]=="InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.advance(lambda:t.view["phase"]=="COMBAT_DECLARE_BLOCKERS" and t.seat==1)
        t.play(MEMNITE)
        assert "忍术" in t.options["choice:0"]
        t.choose("choice:0")
        if t.request["kind"]=="InputSelectCardsFromList":
            select_one(t)
        t.advance(lambda:t.view["phase"]=="MAIN2")
        p=t.player(1)
        after=next(c for c in p["battlefield"] if c["creature"])
        assert key(before)!=key(after) and after["tapped"] and t.player(2)["life"]==48
        assert after['printingKey']==MEMNITE and any(c['printingKey']=='J22/256' for c in p['hand'])
    for top in (True,False):
        with scenario("event_trapped_in_the_lair_mutagen",carry=[RING],left={MEMNITE:10,PLAINS:16}) as t:
            deploy(t,1)
            t.main(3,1)
            t.play(PLAINS)
            t.main(3,1)
            give(t,RING)
            t.main(5,1)
            t.play(MEMNITE)
            assert "合变" in t.options["choice:1"]
            t.choose("choice:1")
            t.choose(key(next(c for c in t.player(1)["battlefield"] if c.get("commander"))))
            t.advance(lambda:"choice:1" in t.options)
            assert "上方" in t.options["choice:0"] and "下方" in t.options["choice:1"]
            t.choose("choice:0" if top else "choice:1")
            t.main(5,1)
            creature,=[c for c in t.player(1)["battlefield"] if c["creature"]]
            assert creature["commander"] and creature["printingKey"]==(MEMNITE if top else DOG)
            assert creature["power"]==(1 if top else 2)

ISLAND="10E/368"
COUNTER="2ED/55"
BRAIN="2XM/338"

def copies_and_draws():
    for pay in (True,False):
        with scenario("chest_sigil_of_brighthearth",carry=[RING,STONE]) as t:
            mana(t)
            give(t,RING)
            give(t,STONE)
            t.main(3,1)
            t.choose(key(next(c for c in t.player(1)["battlefield"] if c["printingKey"]==STONE)))
            t.choose("choice:1")
            t.advance(lambda:"yes" in t.options)
            assert "明炉印记" in t.request["message"] and t.player(1)["handCount"]==7
            t.choose("yes" if pay else "no")
            t.main(3,1)  # must not request a second confirmation
            assert t.player(1)["handCount"]==8+int(pay)
            assert sum(c["tapped"] for c in t.player(1)["battlefield"])==1+int(pay)
    with scenario("chest_omen_of_splendor",right={ISLAND:14,BRAIN:12}) as t:
        t.main(2,2)
        assert not t.player(1)["battlefield"]
        t.play(ISLAND)
        t.main(2,2)
        t.play(BRAIN)
        t.advance(lambda:t.request["kind"]=="OrderCards")
        for k in list(t.options):
            t.choose(k)
        t.choose("confirm-cards")
        t.main(2,2)
        assert [c["name"] for c in t.player(1)["battlefield"]]==["Treasure Token"]

def prevention():
    for active in (True,False):
        with scenario(*(["npc_henzie_tormentor"] if active else []),right={PLAINS:13,"J22/256":13}) as t:
            mana(t,2)
            t.play("J22/256")
            swing(t,2)
            assert t.player(1)["life"]==16 and t.player(2)["life"]==50-int(active)
    for active in (True,False):
        with scenario(*(["npc_henzie_tormentor"] if active else []),right={"10E/380":14,"2ED/194":12}) as t:
            deploy(t,1)
            t.main(2,2)
            t.play("10E/380")
            t.main(3,1)
            t.advance(lambda:t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            t.advance(lambda:t.seat==2 and t.request["kind"]=="InputPassPriority")
            t.play("2ED/194")
            t.advance(lambda:t.view["phase"]=="MAIN2")
            assert t.player(2)["life"]==49-2*int(active)

    for active in (True,False):
        with scenario(*(["aether_spellwrights_press"] if active else []),left={MOUNTAIN:26},
                      right={ISLAND:12,COUNTER:14},carry=[BOLT]) as t:
            t.main(1,1)
            t.play(MOUNTAIN)
            for turn in (2,4):
                t.main(turn,2)
                t.play(ISLAND)
            t.main(5,1)
            t.choose(carried(t,BOLT))
            assert t.request["sourceCard"]["zone"]=="Command"
            t.choose("player:2")
            t.advance(lambda:t.seat==2)
            t.play(COUNTER)
            t.choose(next(k for k in t.options if k.startswith("stack:")))
            t.main(5,1)
            assert t.player(2)["life"]==49-3*int(active)
    with scenario("chest_idol_of_luck",left={MOUNTAIN:13,BOLT:13},seed=817) as t:
        t.main(1,1)
        c=t.player(1)["exileCards"][0]
        assert c["printingKey"]==BOLT
        t.play(MOUNTAIN)
        t.main(1,1)
        t.choose(key(c))
        assert t.request["sourceCard"]["zone"]=="Exile"
        t.choose("player:2")
        t.main(1,1)
        assert t.player(2)["life"]==46

def partnership():
    # The existing expedition deck supplies the pair; the battle does not generate the second commander.
    data=dict(campaign(),traits=["rogue_event_breaking_the_old_laws_partnership.txt"])
    with game([registered({PLAINS:26},DOG,"CHR/87"),registered({PLAINS:26},DOG)],expedition=data) as t:
        assert [c["printingKey"] for c in t.player(1)["commanders"]]==[DOG,"CHR/87"]
        deploy(t,1)
        assert [c["printingKey"] for c in t.player(1)["commanders"]]==["CHR/87"]
        assert len(t.player(2)["commanders"])==1

def main():
    for check in (token_board,combat_mods,targeted,exile_and_timing,board_effects,walkers,extra_die,
                  counter_or_play,cursed_opponent,attack_taxes,spells,tyvar,granted_keywords,
                  copies_and_draws,prevention,partnership):
        check()
    print("PASS expedition advanced: triggers, taxes, copying, prevention, alternate casts, partner decks and planar rolls")

if __name__=="__main__":
    main()
