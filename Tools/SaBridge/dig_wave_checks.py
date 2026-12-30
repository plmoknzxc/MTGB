"""Replay top-of-library decisions on both seats using the real worker."""
from collections import Counter
from arrange_smoke import private
from land_smoke import KEYS, table
from static_smoke import main

HELPERS = {
    "Artifact":"Memnite", "Artifact,Pirate":"Memnite", "Artifact,Enchantment":"Memnite",
    "Creature":"Runeclaw Bear","Creature.powerLE2":"Runeclaw Bear","Creature,Enchantment":"Runeclaw Bear",
    "Card.Green":"Runeclaw Bear","Card.Human":"Elite Vanguard","Creature.Mount,Land.Plains":"Plains",
    "Permanent.Snow":"Snow-Covered Island","Instant,Sorcery":"Shock","Card.nonCreature+nonLand":"Shock",
    "Elf,Swamp,Forest":"Forest","Kithkin,Forest,Plains":"Plains","Elemental,Island,Mountain":"Island",
    "Merfolk,Plains,Island":"Island","Goblin,Swamp,Mountain":"Mountain",
}
LAND_OK = {"Card.Colorless","Land","Creature,Land","Artifact,Creature,Land","Dinosaur,Land",
           "Enchantment,Land","Card.Mutant,Card.Ninja,Card.Turtle,Card.Land","any"}


def check(name, spec, colors):
    from pipeline_smoke import pay
    event, n, cap = spec["ops"][0]
    dest, may, show = spec["ops"][1]
    if n==cap and may:
        empty_window(name, spec, colors)
    selector = spec["target"][4:]
    land = "Mana Confluence"
    helper = HELPERS.get(selector,"Forest")
    if selector not in LAND_OK:
        assert selector in HELPERS
    for seat in (1,2):
        decline = seat==2 and may
        for copies in (24,31,18,12):
            with table({name:12,land:48-copies,helper:copies},seat,life=120) as t:
                for turn in range(1,41,2):
                    main(t,turn)
                    if any(c["name"]==land for c in t.own["hand"]):
                        t.use("hand",land)
                    if len(t.own["battlefield"])>=len(colors) and any(c["name"]==name for c in t.own["hand"]):
                        break
                else:
                    raise AssertionError(name)
                pay(t,[x[0 if seat==1 else -1] for x in colors])
                t.use("hand",name)
                if event=="entry":
                    t.forward(lambda:any(i["kind"]=="trigger" for i in t.view["stackItems"]))
                for view in t.frame["views"]:
                    item,=view["stackItems"]
                    assert item["source"]["printingKey"]==KEYS[name]
                    if event=="entry":
                        assert item["description"]==spec["trigger"]
                t.forward(lambda:t.request["kind"]!="InputPassPriority" or not t.view["stackCount"])
                public=[]
                if show==2:
                    assert t.seat!=seat and t.request["kind"]=="RevealCards"
                    public=[c["printingKey"] for c in t.request["previewCards"]]
                    t.choose("confirm-cards")
                req=t.request
                assert t.seat==seat and req["kind"]=="InputSelectCardsFromList", (name,req["kind"])
                assert req["message"]==spec["trigger"]
                private(t)
                top=req["previewCards"]
                assert len(top)==n and all(c["zone"]=="Library" and c["ownerSeat"]==seat for c in top)
                if show==2:
                    assert public==[c["printingKey"] for c in top]
                opts={o["id"]:o["card"] for o in req["options"] if o.get("card")}
                assert all(("card:"+str(c["id"])) in opts for c in top
                           if c["name"]==helper or selector=="any" or c["name"]==land and selector in LAND_OK)
                assert not any(c["name"]==land for c in opts.values()) or selector in LAND_OK
                high=min(cap,len(opts))
                assert (req["minCount"],req["maxCount"])==(0 if may else high,high)
                if not decline and not high:
                    continue
                before=t.own
                t.choose("card:9999999",reject=True)
                if not may:
                    t.choose("ok",reject=True)
                selected=[] if decline else list(opts)[-high:]
                if selected:
                    t.choose(selected[0])
                    t.choose(selected[0])
                    assert t.request["options"]==req["options"]
                    for option in selected:
                        t.choose(option)
                    t.choose("ok",reject=True,stale=req["requestId"])
                t.choose("ok")
                chosen=Counter(opts[i]["printingKey"] for i in selected)
                if show==1 and selected:
                    assert t.seat!=seat and t.request["kind"]=="RevealCards"
                    shown=t.request["previewCards"]
                    assert all(c["zone"]=="Hand" for c in shown)
                    assert Counter(c["printingKey"] for c in shown)==chosen
                    t.choose("confirm-cards")
                rest={"card:"+str(c["id"]):c["printingKey"] for c in top if "card:"+str(c["id"]) not in selected}
                if dest=="Bottom" and len(rest)>1:
                    assert t.seat==seat and t.request["kind"]=="OrderCards"
                    assert set(t.options)==rest.keys()
                    t.choose("confirm-cards",reject=True)
                    for option in reversed(rest):
                        t.choose(option)
                    t.choose("confirm-cards")
                assert t.request["kind"]=="InputPassPriority"
                private(t)
                assert Counter(c["printingKey"] for c in t.own["hand"] if c not in before["hand"])==chosen
                assert t.own["libraryCount"]==before["libraryCount"]-(n if dest=="Mill" else len(selected))
                yard=Counter(c["printingKey"] for c in t.own["graveyardCards"])
                assert yard==Counter(rest.values() if dest=="Mill" else [])+Counter([KEYS[name]] if event=="spell" else [])
                if dest=="Bottom":
                    size=t.own["libraryCount"]
                    assert {o["position"]:o["card"]["printingKey"] for o in t.own["libraryCards"]}=={
                        size-j:k for j,k in enumerate(reversed(rest.values()))}
                else:
                    assert not t.own["libraryCards"]
                break
        else:
            raise AssertionError((name,"no successful selection"))


def empty_window(name, spec, colors):
    """Optional any-number effects should still show a completely missed window."""
    from pipeline_smoke import pay
    _, n, _ = spec["ops"][0]
    dest, _, show = spec["ops"][1]
    # Each unbounded card here is a sorcery; neither it nor a non-snow land
    # can be a creature, artifact or snow permanent.
    assert not spec["creature"] and spec["target"] in ("Dig:Creature","Dig:Artifact","Dig:Permanent.Snow")
    with table({name:24,"Mana Confluence":36},1,life=120) as t:
        for i in range(len(colors)):
            main(t,2*i+1)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        before=t.own
        t.forward(lambda:t.request["kind"]!="InputPassPriority" or not t.view["stackCount"])
        if show==2:
            assert t.seat==2 and t.request["kind"]=="RevealCards"
            assert len(t.request["previewCards"])==n
            t.choose("confirm-cards")
        req=t.request
        assert t.seat==1 and req["kind"]=="InputSelectCardsFromList"
        assert req["minCount"]==req["maxCount"]==0 and set(t.options)=={"ok"}
        top=req["previewCards"]
        assert len(top)==n
        private(t)
        t.choose("card:"+str(top[0]["id"]),reject=True)
        t.choose("ok")
        if dest=="Bottom":
            assert t.request["kind"]=="OrderCards"
            for c in top:
                t.choose("card:"+str(c["id"]))
            t.choose("confirm-cards")
        assert t.request["kind"]=="InputPassPriority"
        assert t.own["handCount"]==before["handCount"]
        assert t.own["libraryCount"]==before["libraryCount"]-(n if dest=="Mill" else 0)
        private(t)
