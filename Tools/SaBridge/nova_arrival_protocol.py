from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _resolve
from pipeline_smoke import pay
from delta_static_protocol import colors
import nova_profiles

def check(name,spec):
    i=spec['fixture']
    cfg=nova_profiles.cases()[name]
    land={10364:'Plains',10339:'Wastes'}.get(i,'Mana Confluence')
    helper='Memnite' if i==10268 else cfg.get("protocol_helper",False)
    other=helper or "Memnite"
    pool={name:10,land:32,other:18} if helper else {name:12,land:48}
    with table(pool,1,life=52) as t:
        if helper:
            _resolve(t,other,t.use("hand",other))
        card=next(c for c in t.own['hand'] if c['name']==name)
        assert card["printingKey"]==KEYS[name]
        amount=colors(card)+(['G','G'] if i==10403 else [])
        for j in range(len(amount)):
            main(t,1+2*j)
            t.use("hand",land)
        if land=="Mana Confluence":pay(t,amount)
        played=t.use("hand",name)
        if i in (10314,10383):t.choose(next(k for k,v in t.options.items() if v=="2"))
        consume={10233,10282,10292,10300,10337,10362,10392,10416,10445,10450,10451,10471,10541,10567,10661}
        if i in consume:
            seen=False
            for _ in range(130):
                if t.view["stackCount"]:
                    if any(c["source"]["name"]==name for c in t.view["stackItems"]):
                        for view in t.frame["views"]:
                            assert any(c["source"]["printingKey"]==KEYS[name] for c in view["stackItems"])
                        seen=True
                elif t.request["kind"]=="InputPassPriority":
                    assert seen or card["land"]
                    if i==10471:
                        assert any(c["name"]==name for c in t.own["exileCards"])
                    elif i in (10392,10416):
                        assert any(c["name"]==name and c["id"]!=card["id"] for c in t.own["hand"])
                    else:
                        assert name in t.own["graveyard"],(name,t.own["graveyard"])
                    return
                _advance(t)
            raise AssertionError((name,t.options))
        _resolve(t,name,played)
        for view in t.frame["views"]:
            for c in view["players"][0]["battlefield"]:
                if c["name"]==name and not c.get("token",False):
                    assert c["printingKey"]==KEYS[name]
