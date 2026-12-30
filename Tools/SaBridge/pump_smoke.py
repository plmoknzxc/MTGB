"""Run temporary creature effects through both real MTGB seat views."""
from catalog import pump_family, safe_family
from counter_smoke import main, cast_from_hand
from cycling_smoke import menu
from delve_smoke import submit
from land_smoke import table
from search_smoke import candidates
from target_entry_smoke import check_choice, trigger


def guard():
    # Either admission path can include a spell in the generated catalog.
    growth = ("Name:Giant Growth\nManaCost:G\nTypes:Instant\n"
              "A:SP$ Pump | ValidTgts$ Creature | NumAtt$ +3 | NumDef$ +3 | "
              "SpellDescription$ Target creature gets +3/+3 until end of turn.\n"
              "Oracle:Target creature gets +3/+3 until end of turn.")
    assert safe_family(growth) and pump_family(growth)
    for old, new in [("NumAtt$ +3", "NumAtt$ +4"), ("NumDef$ +3", "NumDef$ +2"),
                     ("Creature |", "Creature.YouCtrl |"), ("until end of turn", "until your next turn")]:
        changed = growth.replace(old, new)
        assert not safe_family(changed) and not pump_family(changed), new

    script = ("Name:Ghost Warden\nManaCost:1 W\nTypes:Creature Spirit\nPT:1/1\n"
              "A:AB$ Pump | Cost$ T | ValidTgts$ Creature | NumAtt$ +1 | NumDef$ +1 | "
              "SpellDescription$ Target creature gets +1/+1 until end of turn.\n"
              "Oracle:{T}: Target creature gets +1/+1 until end of turn.")
    assert pump_family(script)
    for old,new in [("Cost$ T","Cost$ 1 T"), ("NumAtt$ +1","NumAtt$ +2"), ("NumDef","ValidTgts"),
                    (" | SpellDescription"," | SubAbility$ More | SpellDescription"),
                    (" | SpellDescription"," | TargetMin$ 0 | SpellDescription"),
                    ("T}: Target","T}: Another target"), ("Creature |","Creature.YouCtrl |"),
                    ("until end of turn","until your next turn")]:
        assert not pump_family(script.replace(old,new)), new


def resolve(t):
    t.forward(lambda: not t.view["stackCount"])


def at(t, card):
    return next(c for c in t.own["battlefield"] if c["id"] == card)


def deploy(t, land, name, n):
    for i in range(n):
        main(t, 2*i+1)
        t.use("hand", land)
    t.use("hand", name)
    resolve(t)
    return next(c["id"] for c in t.own["battlefield"] if c["name"] == name)


def targeted(first):
    with table({"Ghost Warden":18,"Plains":24,"Mighty Leap":18},first) as t:
        card = deploy(t,"Plains","Ghost Warden",2)
        key = f"card:{card}"
        assert key not in t.options
        main(t,5)
        before = t.own
        t.choose(key)
        assert t.request["kind"] == "InputSelectTargets" and t.request["abilityKind"] == "ability"
        assert t.request["abilityText"] == "{T}：直到回合结束，目标生物得+1/+1。"
        assert t.request["sourceCardId"] == card
        t.choose("player:1",reject=True)
        t.choose("cancel")
        assert t.own == before
        t.choose(key)
        t.choose(key)
        assert at(t,card)["tapped"] and at(t,card)["power"] == 1
        for v in t.frame["views"]:
            item, = v["stackItems"]
            assert item["kind"] == "ability" and item["targets"][0]["id"] == card
            assert "+1/+1" in item["description"]
        resolve(t)
        assert at(t,card)["power"] == 2 and key not in t.options
        t.use("hand","Mighty Leap")
        assert t.request["abilityKind"] == "spell" and "飞行" in t.request["abilityText"]
        t.choose(key)
        resolve(t)
        c = at(t,card)
        assert c["power"] == c["toughness"] == 4 and c["basePower"] == c["baseToughness"] == 1
        assert c["grantedKeywords"] == ["FLYING"] and c["keywords"] == ["FLYING"]
        main(t,7)
        c = at(t,card)
        assert c["power"] == 1 and not c.get("grantedKeywords") and not c["keywords"]


def repeated(first):
    with table({"Mountain":36,"Shivan Dragon":24},first) as t:
        card = deploy(t,"Mountain","Shivan Dragon",6)
        main(t,13)
        for _ in range(2):
            t.choose(f"card:{card}")
        assert t.view["stackCount"] == 2 and at(t,card)["power"] == 5
        resolve(t)
        assert at(t,card)["power"] == 7 and not at(t,card).get("grantedKeywords")
        main(t,15)
        assert at(t,card)["power"] == 5
    with table({"Forest":36,"Rootwalla":24},first) as t:
        card = deploy(t,"Forest","Rootwalla",3)
        main(t,7)
        t.use("hand","Forest")
        key = f"card:{card}"
        t.choose(key)
        resolve(t)
        assert key not in t.options and at(t,card)["power"] == 4
        t.choose(key,reject=True)
        main(t,9)
        assert key in t.options and at(t,card)["power"] == 2


def protect(first):
    with table({"Runeclaw Bear":18,"Forest":24,"Blossoming Defense":18},first,
               opponent={"Swamp":30,"Disfigure":30}) as t:
        card = deploy(t,"Forest","Runeclaw Bear",2)
        main(t,4)
        cast_from_hand(t,"Swamp")
        main(t,5)
        t.choose("ok")
        cast_from_hand(t,"Disfigure")
        t.choose(f"card:{card}")
        t.forward(lambda:t.seat == first)
        t.use("hand","Blossoming Defense")
        t.choose(f"card:{card}")
        t.forward(lambda:t.view["stackCount"]==1)
        assert "HEXPROOF" in at(t,card)["grantedKeywords"]
        resolve(t)
        assert at(t,card)["power"] == 4
        main(t,6)
        assert at(t,card)["power"] == 2
        cast_from_hand(t,"Disfigure")
        t.choose(f"card:{card}")
        resolve(t)
        assert t.own["graveyard"].count("Runeclaw Bear") == 1


def lethal_damage(first):
    with table({"Ghost Warden":18, "Plains":24, "Adamant Will":18}, first,
               opponent={"Mountain":30, "Lightning Bolt":30}) as t:
        card = deploy(t, "Plains", "Ghost Warden", 2)
        main(t,4)
        cast_from_hand(t,"Mountain")
        main(t,6)
        cast_from_hand(t,"Lightning Bolt")
        t.choose(f"card:{card}")
        t.forward(lambda:t.seat == first)
        t.use("hand","Adamant Will")
        t.choose(f"card:{card}")
        resolve(t)
        c = at(t,card)
        assert c["grantedKeywords"] == ["INDESTRUCTIBLE"]
        assert c["power"] == c["toughness"] == c["damage"] == 3
        main(t,7)
        c = at(t,card)
        assert c["toughness"] == 1 and not c["damage"] and not c.get("grantedKeywords")


def elephant(first):
    with table({"Mountain":36,"Oliphaunt":24},first) as t:
        t.use("hand","Mountain")
        t.choose(menu(t,"Oliphaunt",False))
        assert "山脉" in t.view["stackItems"][0]["description"]
        t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
        picks = candidates(t)
        assert {o["card"]["name"] for o in picks} == {"Mountain"}
        t.choose(picks[0]["id"])
        t.choose("ok")
        assert t.request["kind"]=="RevealCards"
        t.choose("confirm-cards")
    with table({"Raging Goblin":16,"Mountain":28,"Oliphaunt":16},first) as t:
        for i in range(9):
            main(t,2*i+1)
            if any(c["name"]=="Mountain" for c in t.own["hand"]):
                t.use("hand","Mountain")
            if len([c for c in t.own["battlefield"] if c["land"]]) == 6:
                break
            if i < 2:
                t.use("hand","Raging Goblin")
                resolve(t)
        menu(t,"Oliphaunt",True)
        t.choose("choice:0")
        resolve(t)
        turn=t.view["turn"]
        main(t,turn+2)
        src=next(c["id"] for c in t.own["battlefield"] if c["name"]=="Oliphaunt")
        a,b=[c["id"] for c in t.own["battlefield"] if c["name"]=="Raging Goblin"]
        t.forward(lambda:t.request["kind"]=="InputAttack")
        for card in (src,b):
            t.choose(f"attack:{card}:player:{3-first}")
        t.choose("ok")
        check_choice(t,"直到回合结束，另一个目标由你操控的生物得+2/+0且获得践踏异能。")
        assert set(t.options)=={f"card:{a}",f"card:{b}"}
        t.choose(f"card:{src}",reject=True)
        t.choose(f"card:{b}")
        assert trigger(t,t.view["stackItems"][0]["description"])["id"]==b
        resolve(t)
        assert at(t,a)["power"]==1 and at(t,b)["power"]==3
        assert at(t,b)["grantedKeywords"]==["TRAMPLE"]
        main(t,turn+3)
        assert t.opp["life"]==11 and at(t,b)["power"]==1


def simultaneous(first):
    with table({"Plains":36, "Charging Griffin":24},first) as t:
        for i in range(5):
            main(t,2*i+1)
            if i < 4:
                t.use("hand","Plains")
            if i >= 3:
                t.use("hand","Charging Griffin")
                resolve(t)
        main(t,11)
        t.forward(lambda:t.request["kind"]=="InputAttack")
        for c in t.own["battlefield"]:
            if c["creature"]:
                t.choose(f"attack:{c['id']}:player:{3-first}")
        t.choose("ok")
        assert t.request["kind"]=="OrderAbilities"
        abilities=[o["ability"] for o in t.request["options"] if "ability" in o]
        assert len(abilities)==2 and all("得+1/+1" in a["description"] for a in abilities)
        submit(t,[1,1],reject=True)
        submit(t,[2,1])
        assert [item["source"]["id"] for item in t.view["stackItems"]]==[a["source"]["id"] for a in reversed(abilities)]
        main(t,12)
        assert t.opp["life"]==14
        assert all(c["power"]==2 for c in t.own["battlefield"] if c["creature"])


if __name__ == "__main__":
    guard()
    for seat in (1,2):
        for check in (targeted,repeated,protect,lethal_damage,elephant,simultaneous):
            check(seat)
            print("PASS temporary effects",check.__name__,seat)
