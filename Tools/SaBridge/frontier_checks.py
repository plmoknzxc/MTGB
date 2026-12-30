"""Play each physical key, including its public zone change and both seat views."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
from evasion_smoke import play_other
from pipeline_smoke import pay
import re


def key(card):
    return "card:"+str(card["id"])


def decide(t):
    for k in ("keep","ok","yes","choice:0"):
        if k in t.options:
            t.choose(k)
            return
    item=next(o for o in t.request["options"] if not o.get("selected") and o["id"]!="cancel")
    t.choose(item["id"])


def until(t,done):
    for _ in range(240):
        if done():
            return
        decide(t)
    raise AssertionError((t.request["kind"],t.options))


def play_ability(t,name,i,spec,turn,lands):
    attack=spec["event"]=="combat_batch"
    if not attack and i not in {6,10,14,35,36,37,54,56,57,58,61,63,67,68,70,71,72,78,81,87,92,
                                96,97,111,112,118,125,142,146,147,149,150,156,158,174,175,180,181,186,
                                188,189,191,195,198}:
        return
    main(t,turn+2)
    if attack:
        source=permanent(t.own,name)
        until(t,lambda:t.request["kind"]=="InputAttack")
        t.choose(f"attack:{source['id']}:player:2")
        t.choose("ok")
        until(t,lambda:t.view["phase"]=="MAIN2")
        return
    need=sum(int(k) if k.isnumeric() else 1 for k in re.findall(r"\{([^}]+)\}",spec["cost"]) if k!="T")
    if i==150:
        pay(t,"R")
        t.use("hand","Shock")
        t.choose("player:2")
        until(t,lambda:t.view["stackCount"] and t.seat==1)
    for j in range(max(0,need-lands)):
        if j:
            main(t,turn+2+2*j)
        t.use("hand","Mana Confluence")
    if i==92:
        pay(t,"R")
    source=permanent(t.own,name)
    t.choose(key(source))
    on_stack=lambda:any(item["source"]["name"]==name and item["kind"]=="ability" for item in t.view["stackItems"])
    for _ in range(12):
        if on_stack():
            break
        assert t.request["kind"]!="InputPassPriority",(name,t.options)
        if "cancel" in t.options:
            t.choose("card:999999",reject=True)
        if i==37 and t.request["kind"]=="InputSelectCardsFromList" and not t.request.get("selectedCount"):
            t.choose(key(permanent(t.own,"Memnite")))
        else:
            decide(t)
    assert on_stack()
    for view in t.frame["views"]:
        action=next(item for item in view["stackItems"] if item["source"]["name"]==name)
        assert action["source"]["printingKey"]==KEYS[name]
        assert spec["trigger"] in action["description"],action["description"]
    until(t,lambda:not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")


def check(name,spec,colors):
    i=int(spec["target"][8:])
    colors=[sym.strip("P2")[0] for sym in colors]
    helper,price={44:("Fear of Lost Teeth","B"),139:("Typhoid Rats","B"),
                  173:("Raging Goblin",""),64:("Shock","R"),51:("Holy Strength","W"),
                  52:("Isamaru and Yoshimaru","W"),177:("Ornithopter",""),54:("Eager Cadet","W"),63:("Typhoid Rats","B"),
                  35:("Universal Automaton","G"),36:("Universal Automaton","G"),
                  112:("Universal Automaton","G"),189:("Raging Goblin","R"),150:("Shock","")}.get(i,("Memnite",""))
    if i==82:
        land="Wastes"
    else:
        land="Mana Confluence"
    opp={94:{"Mountain":30,"Shock":30},51:{"Memnite":60},177:{"Mountain":23,"Shock":22,"Memnite":15}}.get(i,{"Memnite":60})
    with table({name:12,helper:4,land:44},1,life=100,opponent=opp) as t:
        t.use("hand",land)
        if i not in (41,47,51,173,150,175):
            pay(t,price)
            t.use("hand",helper)
            until(t,lambda:t.seat==1 and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")
        main2=lambda:t.view['turn']%2==0 and t.seat==2 and t.view["phase"]=="MAIN1" and not t.view["stackCount"]
        t.forward(main2)
        if i in (94,177):
            play_other(t,"Mountain")
            if i==177:
                play_other(t,"Shock")
                t.choose(key(permanent(t.own,helper)))
                t.forward(main2)
                play_other(t,"Memnite")
        else:
            play_other(t,"Memnite")
        turn=3
        for j in range(1,max(2,len(colors))):
            turn=2*j+1
            main(t,turn)
            t.use("hand",land)
        if i in (41,47,51):
            if i==51:
                pay(t,price)
            t.use("hand",helper)
            until(t,lambda:t.seat==1 and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")
            if i==51:
                turn+=2
                main(t,turn)
        if i==94:
            t.forward(main2)
            play_other(t,"Shock")
            until(t,lambda:t.seat==1 and t.view["stackCount"])
        if i in (52,113):
            until(t,lambda:t.seat==2 and t.request["kind"]=="InputAttack")
            attacker=permanent(t.opp,"Memnite")
            t.choose(f"attack:{attacker['id']}:player:1")
            t.choose("ok")
            if i==52:
                until(t,lambda:t.request["kind"]=="InputBlock")
                t.choose(next(k for k in t.options if k.startswith("block:")))
                t.choose("ok")
            until(t,lambda:t.seat==1 and t.request["kind"]=="InputPassPriority")
        if i!=82:
            pay(t,colors)
        source=next(c for c in t.own["hand"] if c["name"]==name)
        assert source["printingKey"]==KEYS[name]
        t.choose(key(source))
        stacked=lambda:any(item["source"]["name"]==name and item["kind"]=="spell" for item in t.view["stackItems"])
        for _ in range(16):
            if stacked():
                break
            assert t.request["kind"]!="InputPassPriority",t.options
            if "cancel" in t.options:
                t.choose("card:9999999",reject=True)
            decide(t)
        assert stacked()
        for view in t.frame["views"]:
            item=next(it for it in view["stackItems"] if it["source"]["name"]==name)
            assert item["source"]["printingKey"]==KEYS[name]
            if spec["event"]=="target_spell":
                assert item["description"]==spec["trigger"],item
        until(t,lambda:not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")
        zone="graveyardCards" if spec["event"]=="target_spell" else "battlefield"
        for view in t.frame["views"]:
            assert any(c["printingKey"]==KEYS[name] for c in view["players"][0][zone]),name
        play_ability(t,name,i,spec,turn,max(2,len(colors)))

