"""Verify the actual two-player cast, including the cost and the final zone."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _resolve
from pipeline_smoke import pay
import re

def colors(card, x=2):
    result=[]
    for c in re.findall(r"\{([^{}]+)\}",card["manaCost"]):
        if c.isdigit() or c=='X':
            result+=['G']*(x if c=='X' else int(c))
        else:
            result.append(next(k for k in c if k in "WUBRGCS"))
    return result

def check(name,spec):
    i=spec['fixture']
    land='Forest' if i==8745 else 'Mana Confluence'
    helper=i in (8679,8682,8683,8684,8686,8691,8713,8720,8722,8724,8725,8726,8730,8731,8738,8739,8744,8751,8753,8764,8765)
    other="Street Wraith" if i in (8726,8753) else "Llanowar Elves" if i in (8683,8684) else "Memnite"
    pool={name:10,land:32,other:18} if helper else {name:12,land:48}
    with table(pool,1,life=45) as t:
        start=1
        if helper:
            for _ in range(2 if i==8726 else 1):
                if other=="Street Wraith":
                    t.use("hand",other)
                    for _ in range(30):
                        if not t.view["stackCount"] and t.request["kind"]=="InputPassPriority" and other in t.own["graveyard"]:break
                        _advance(t)
                else:
                    if other=="Llanowar Elves":
                        t.use("hand",land)
                        pay(t,['G'])
                        start=3
                    _resolve(t,other,t.use("hand",other))
        card=next(c for c in t.own['hand'] if c['name']==name)
        assert card["printingKey"]==KEYS[name]
        amount=colors(card)
        for j in range(len(amount)+{8686:4,8764:2}.get(i,0)):
            main(t,start+2*j)
            t.use("hand",land)
        if i!=8745:pay(t,amount)
        if other=="Llanowar Elves":
            t.use("battlefield",other)
        played=t.use("hand",name)
        if i in (8679,8687,8767):t.choose(next(k for k,v in t.options.items() if v=="2"))
        _resolve(t,name,played)
