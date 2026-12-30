"""Deliberately put duplicates in both graveyards by discarding to hand size."""
import re
from land_smoke import KEYS, table
from static_smoke import main, permanent
from equipment_smoke import key

EXAMPLES={
    "Zombie.YouOwn":"Walking Corpse", "Knight.YouOwn":"Youthful Knight",
    "Card.Goblin+YouOwn":"Raging Goblin", "Elf.YouOwn+Other":"Llanowar Elves",
    "Creature.Vampire+YouOwn,Creature.Wizard+YouOwn":"Fugitive Wizard",
    "Card.Arcane+YouOwn":"Lava Spike", "Aura.YouOwn,Equipment.YouOwn":"Holy Strength",
    "Card.Green+YouOwn":"Giant Growth", "Card.nonCreature+nonLand+YouOwn":"Shock",
    "Land.Basic+YouOwn":"Forest","Land":"Forest","Enchantment.YouOwn":"Glorious Anthem",
    "Instant.YouOwn,Sorcery.YouOwn":"Shock",
}


def check(name,spec,colors):
    from pipeline_smoke import pay, finish_targets
    selector=spec["target"][5:]
    op=spec["ops"][0][0]
    sample=EXAMPLES.get(selector,"Memnite")
    owner=0 if "YouOwn" in selector else 1
    event=spec["event"]
    death=event=="target_death"
    trigger=death or event=="target_enter"
    activation=event=="target_activate"
    deck={name:12,"Murder":4,sample:15,"Mana Confluence":29}
    with table(deck,1,life=40,opponent={sample:60}) as t:
        for turn in (3,5):
            main(t,turn)
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
            t.choose(key(next(c for c in t.own["hand"] if c["name"]==sample)))
            t.choose("ok")
        lands=max(len(colors),3 if death else 1)
        for i in range(lands):
            turn=7+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        expected=spec["trigger"]
        if activation:
            main(t,turn)
            src=permanent(t.own,name)
            if spec["creature"] and "{T}" in spec["cost"] and "Haste" not in spec["keys"]:
                assert key(src) not in t.options
            symbols=re.findall(r"\{([WUBRG1-9])\}",spec["cost"])
            mana="".join("G"*int(x) if x.isdigit() else x for x in symbols)
            for i in range(max(1,len(mana)-lands)):
                turn+=2
                main(t,turn)
                if lands+i<len(mana):
                    t.use("hand","Mana Confluence")
            pay(t,mana)
            t.use("battlefield",name)
            expected=spec["cost"]+"："+expected
        if death:
            main(t,turn+2)
            pay(t,"GBB")
            t.use("hand","Murder")
            t.choose(key(permanent(t.own,name)))
        if trigger:
            t.forward(lambda:t.request["kind"]=="InputSelectTargets")
            t.choose("cancel",reject=True)
            if death:
                dead=next(c for c in t.own["graveyardCards"] if c["name"]==name)
                assert t.request["sourceCardId"]==dead["id"]
        else:
            prior=t.own
            t.choose("cancel")
            assert t.own==prior and not t.view["stackCount"]
            t.use("battlefield" if activation else "hand",name)
        kind="trigger" if trigger else "ability" if activation else "spell"
        assert t.request["kind"]=="InputSelectTargets" and t.request["abilityKind"]==kind
        assert t.request["abilityText"]==expected,(t.request["abilityText"],expected)
        eligible=[c for i,player in enumerate([t.own,t.opp])
                  if not (i and "YouOwn" in selector or not i and "OppOwn" in selector)
                  for c in player["graveyardCards"] if c["name"]==sample or
                  (name=="Living Lightning" and c["name"]=="Murder") or
                  (selector=="Zombie.YouOwn" and c["name"]==name and "Zombie" in spec["lines"][1].split())]
        actual={o["id"]:o["card"]["id"] for o in t.request["options"] if o["id"]!="cancel"}
        assert actual=={key(c):c["id"] for c in eligible},(actual,[(key(c),c["name"]) for c in eligible])
        t.choose(key(permanent(t.own,"Mana Confluence")),reject=True)
        copies=[c for c in t.view["players"][owner]["graveyardCards"] if c["name"]==sample]
        dest=copies[1]
        assert copies[0]["id"]!=dest["id"]
        t.choose(key(dest))
        before=t.view["players"]
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["kind"]==kind and item["source"]["printingKey"]==KEYS[name]
            assert item["description"]==spec["trigger"]
            card,=item["targets"]
            assert card["id"]==dest["id"] and card["ownerSeat"]==owner+1 and card["zone"]=="Graveyard"
            assert card["card"]["printingKey"]==KEYS[sample]
            if spec.get("sacrifice"):
                assert any(c["name"]==name for c in view["players"][0]["graveyardCards"])
        finish_targets(t,spec)
        for view in t.frame["views"]:
            for i,seat in enumerate(view["players"]):
                old=before[i]
                assert [c["id"] for c in seat["graveyardCards"] if c["name"]==sample]==[
                    c["id"] for c in old["graveyardCards"] if c["name"]==sample and c["id"]!=dest["id"]]
                assert seat["handCount"]==old["handCount"]+int(i==owner and op=="YardHand")
                assert seat["libraryCount"]==old["libraryCount"]+int(i==owner and op in ("YardTop","YardBottom"))
                assert seat["exileCount"]==old["exileCount"]+int(i==owner and op=="YardExile")
                if i==0 and op in ("YardPlay","YardTapped"):
                    placed=permanent(seat,sample)
                    assert placed["printingKey"]==KEYS[sample] and placed["tapped"]==(op=="YardTapped")
        if op=="YardHand":
            added,=[c for c in t.own["hand"] if c["id"] not in {a["id"] for a in before[0]["hand"]}]
            assert added["printingKey"]==KEYS[sample]
