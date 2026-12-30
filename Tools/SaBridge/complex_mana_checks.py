"""Real two-seat manual activations, including costs that open a second decision."""
from land_smoke import table, KEYS
from equipment_smoke import key
from static_smoke import main, permanent

LAND="Mana Confluence"
ALLY="Universal Automaton"
TARGETS={"tap","permanent","pair","elves","goblin","scrap","sacrifice","druid","cleric","legend","ferocious","dragon"}
HAND={"discard","exilehand","apprentice"}
STAYS={"empty","self","commander","haste","apprentice","exile","return","guide"}
REVEAL=HAND|{"mill","empty","guide"}

def run(name,spec,colors,idx):
    from pipeline_smoke import pay
    output,price,op,label=spec["modes"][idx]
    helper={"legend":"Isamaru, Hound of Konda","ferocious":"Leatherback Baloth"}.get(op,ALLY)
    count=2 if op=="elves" else int(op in TARGETS)
    zone="hand" if op=="guide" else "battlefield"
    qty=19 if count==2 else 14 if count else 0
    deck={name:12,**({helper:qty} if qty else {}),LAND:48-qty}
    with table(deck,1,life=70) as t:
        turn=1
        def lands(n):
            nonlocal turn
            while sum(c["name"]==LAND for c in t.own["battlefield"])<n:
                if any(c["name"]==LAND for c in t.own["hand"]):
                    t.use("hand",LAND)
                else: raise AssertionError(("land",name,n))
                if sum(c["name"]==LAND for c in t.own["battlefield"])<n:
                    turn+=2
                    main(t,turn)
        if count:
            payment={"legend":"W","ferocious":"GGG"}.get(op,"G"*count)
            lands(len(payment))
            for _ in range(count):
                pay(t,payment if count==1 else "G")
                t.use("hand",helper)
                main(t,turn)
            turn+=2
            main(t,turn)
        if op!="guide":
            lands(len(colors))
            pay(t,colors)
            card=t.use("hand",name)
            assert card["printingKey"]==KEYS[name]
            main(t,turn)
            permanent(t.own,name)
            turn+=2
            main(t,turn)
            if price.isdigit() and int(price)>len(colors):
                lands(int(price)+(op=="double"))
        else:
            lands(3)
        if price!="-":
            pay(t, "G"*int(price) if price.isdigit() else price)
        if op=="double":
            pay(t,"G")
        before=t.own
        card=t.use(zone,name)
        assert card["printingKey"]==KEYS[name]
        assert t.request["kind"]=="dialog",(name,t.options)
        choices={k:v for k,v in t.options.items() if v==label or v.startswith(label+'：')}
        assert choices,(name,t.options,label)
        t.choose("choice:999",reject=True)
        t.choose("cancel")
        assert before==t.own
        if output.startswith("*"):
            symbols="W"*int(output[1:] or "1")
            assert len(choices)==(15 if op=="lesson" else 5)
        else:
            symbols=output.split("/")[0]
        expected="".join("{"+s+"}" for s in symbols)
        option=next(k for k,v in choices.items() if expected in v or op in ("double","vivid") or name=="Charmed Pendant")
        def select():
            t.use(zone,name)
            t.choose(option)
        select()
        if t.request["kind"]=="InputSelectCardsFromList":
            assert "cancel" in t.options
            t.choose("cancel")
            assert before==t.own
            select()
            if op in HAND:
                options=before["hand"]
            else:
                options=[c for n in (helper,name) for c in before["battlefield"] if c["name"]==n]
            for c in options:
                if "ok" in t.options: break
                if key(c) in t.options: t.choose(key(c))
            t.choose("ok")
        assert t.request["kind"]=="InputPassPriority",t.options
        if name=="Charmed Pendant":
            top=t.own["graveyardCards"][-1]["name"]
            assert top in {name,LAND}
            symbols=""
        if op=="double":symbols="GG"
        assert t.own["manaPool"]==[symbols.count(k) for k in "WUBRGC"],(name,t.own["manaPool"],symbols)
        assert t.own["life"]==before["life"]-int(op in ("life","foreign"))
        if op=="mill":
            assert t.own["libraryCount"]==before["libraryCount"]-1
        if op=="empty":
            assert t.own["handCount"]==0
        if op in STAYS:
            dest="hand" if op=="return" else "exileCards" if op in ("exile","guide") else "graveyardCards"
            assert any(c["printingKey"]==KEYS[name] for c in t.own[dest])
        if op in ("sacrifice","scrap","cleric","goblin"):
            assert helper in t.own["graveyard"]
        if op in ("pair","elves","tap","permanent","legend","druid"):
            assert sum(c["name"]==helper and c["tapped"] for c in t.own["battlefield"])==count
        if op in ("wall","life"):
            assert key(card) not in t.options
        if op in REVEAL:
            assert "undo-mana" not in t.options
        else:
            t.choose("undo-mana")
            assert t.own==before,name

def check(name,spec,colors):
    for idx in range(len(spec["modes"])):
        run(name,spec,colors,idx)
