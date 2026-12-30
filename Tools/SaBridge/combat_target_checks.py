"""Verify single-target actions in a real combat window, including cancellation."""
import re
from land_smoke import table
from static_smoke import main, permanent
from evasion_smoke import play_other
from equipment_smoke import key


# Attacking and blocking are distinct even when both creatures remain in combat.
EXTRA_WINDOWS = {
    "Creature.dealtDamageThisTurn": "both",
    "Creature.blockedThisTurn": "blocker",
    "Creature.blocked": "attacker",
    "Creature.YouCtrl+blocking,Creature.YouCtrl+blocked": "attacker",
    "Creature.attacking+powerLE3": "attacker",
    "Creature.attacking+powerLE2,Creature.blocking+powerLE2": "both",
    "Creature.attacking+powerLE3,Creature.blocking+powerLE3": "both",
    "Creature.attacking+withoutFlying": "attacker",
    "Creature.attacking+withFlying": "attacker",
    "Creature.blockingSource": "blocker",
    "Creature.Green+blockingSource": "blocker",
}


def check(name, spec, colors):
    from pipeline_smoke import pay, check_payment, check_result
    mode = spec["target"]
    entry = spec["event"] == "target_enter"
    ability = spec["event"] == "target_activate"
    bloodrush = spec["event"] == "bloodrush"
    symbols = re.findall(r"\{([WUBRG1-9])\}", spec.get("cost",""))
    mana = "".join("G"*int(s) if s.isdigit() else s for s in symbols)
    post = "wasDealtDamage" in mode or ".tapped" in mode or mode in (
        "Creature.dealtDamageThisTurn","Creature.blockedThisTurn")
    source_attacks = "blockingSource" in mode
    flying = mode=="Creature.attacking+withFlying"
    guard = "Ornithopter" if flying else "Maritime Guard"
    enemy = "Grizzly Bears" if "Green+" in mode else guard
    land = "Forest" if enemy=="Grizzly Bears" else "Island"
    with table({name:12, guard:4, "Mana Confluence":44}, 1, life=40,
               opponent={land:30,enemy:30}) as t:
        for turn in range(1,5):
            t.forward(lambda: t.view["turn"]==turn and t.view["phase"]=="MAIN1" and t.seat==1+(turn+1)%2)
            if turn%2:
                t.use("hand","Mana Confluence")
                if turn==3:
                    if not flying: pay(t,"UG")
                    t.use("hand",guard)
            else:
                play_other(t,land)
                if turn==4:
                    play_other(t,enemy)
        total=max(3,len(colors),len(mana))
        for i in range(3,total+1):
            turn=2*i-1
            main(t,turn)
            t.use("hand","Mana Confluence")
        source=None
        if ability:
            pay(t,colors)
            t.use("hand",name)
            turn+=2
            main(t,turn)
            source=permanent(t.own,name)
        attacker=name if source_attacks else guard
        mine,theirs=permanent(t.own,attacker),permanent(t.opp,enemy)
        t.forward(lambda:t.request["kind"]=="InputAttack")
        t.choose(f"attack:{mine['id']}:player:2")
        t.choose("ok")
        t.forward(lambda:t.request["kind"]=="InputBlock")
        t.choose(f"block:{theirs['id']}:{mine['id']}")
        t.choose("ok")
        t.forward(lambda:t.seat==1 and t.request["kind"]=="InputPassPriority" and
                  (not post or t.view["phase"]=="MAIN2"))
        mine,theirs=permanent(t.own,attacker),permanent(t.opp,enemy)
        assert mine["tapped"] and not theirs["tapped"]
        assert mine["damage"]==theirs["damage"]==int(post)
        allowed = {
            "Creature.attacking":[mine], "Creature.blocking":[theirs],
            "Creature.attacking,Creature.blocking":[mine,theirs],
            "Creature.tapped":[mine],
            "Creature.wasDealtDamageThisTurn":[mine,theirs],
            "Creature.OppCtrl+wasDealtDamageThisTurn":[theirs],
        }.get(mode)
        if allowed is None:
            allowed={"both":[mine,theirs],"attacker":[mine],"blocker":[theirs]}[EXTRA_WINDOWS[mode]]
        if source_attacks:
            source=mine
        dest=allowed[-1]
        index=int(dest is theirs)
        pay(t,mana if ability or bloodrush else colors)
        prior=t.own
        zone="battlefield" if ability else "hand"
        def start():
            if source_attacks:
                t.choose(key(mine))
                return mine
            card=t.use(zone,name)
            if bloodrush:
                assert t.request["kind"]=="dialog" and set(t.options)=={"choice:1","cancel"}
                assert t.options["choice:1"]==spec["cost"]+"："+spec["trigger"]
                t.choose("choice:1")
                assert t.request["sourceCardId"]==card["id"] and t.request["abilityKind"]=="ability"
            return card
        card=start()
        if entry:
            t.forward(lambda:t.request["kind"]=="InputSelectTargets" or
                      t.view["stackCount"] and t.view["stackItems"][0]["kind"]=="trigger")
        else:
            assert t.request["kind"]=="InputSelectTargets"
            t.choose("card:999999",reject=True)
            t.choose("cancel")
            assert not t.view["stackCount"] and prior["battlefield"]==t.own["battlefield"]
            if bloodrush:
                assert t.own==prior
            start()
        if t.request["kind"]=="InputSelectTargets":
            assert {k for k in t.options if k.startswith(("card:","player:"))}==set(map(key,allowed))
            assert t.request["abilityText"].endswith(spec["trigger"])
            t.choose(key(dest))
        else:
            assert entry and len(allowed)==1
        if ability:
            check_payment(t,name,spec,prior,key(dest))
        if bloodrush:
            for view in t.frame["views"]:
                own=view["players"][0]
                assert own["handCount"]==prior["handCount"]-1
                assert own["graveyardCards"][-1]["printingKey"]==card["printingKey"]
        check_result(t,name,spec,index,dest,source)
