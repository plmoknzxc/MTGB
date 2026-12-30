"""Kamigawa flip cards use one physical printing and retain their mana costs."""
import re
from land_smoke import KEYS, table

_LAND='Mana Confluence'
_KI=(2,4,5,7,8)
_COST=('3R','1G','1GG','W','1UU','1RR','1U','1WW','1BB','4RR','3R','1U','3W','BBB','1B','1B','2G','2W','1GG','1U')
_HELP={1:{},3:{'Fall of the Hammer':10,'Memnite':10},6:{'Memnite':25},9:{'Murder':10},
       10:{'Centaur Courser':10,'Shock':10},11:{'Tidings':10},12:{'Flight':10},
       13:{'Pyroclasm':10,'Memnite':15},16:{'Hordeling Outburst':25},
       18:{'Tidings':10},19:{'Flight':10,'Boomerang':10}}

def _face(c,row,lower=False):
    assert c['printingKey']==KEYS[row['name']] and c['name']==row['faces'][int(lower)], c
    assert c['stateName']==('Flipped' if lower else 'Original') and not c['backFace'], c
    assert c['manaCost']==c['originalManaCost']==''.join('{'+x+'}' for x in _COST[row['flip']]),c
    assert re.search('[一-鿿]',c['currentRules']),c
    if lower:
        assert 'Legendary' in c['currentType'],c
        if c['creature']:
            for k in ('power','toughness'):
                assert c.get('base'+k.title(),c[k])==c[k],c
        if row['flip'] in _KI:
            assert c['counters']==[dict(kind='KI',label='聚气',count=2)],c
    return c['currentRules']


def check(name,row,spec):
    i=row['flip']
    helpers={'Wandering Ones':10} if i in _KI else _HELP.get(i,{})
    pool={name:10,**helpers,_LAND:50-sum(helpers.values())}
    if i==18:
        pool={name:4,'Tidings':12,_LAND:44}
    opp={'Swamp':30,'One with Nothing':30} if i==15 else None
    need=sum(int(c) if c.isdigit() else 1 for c in _COST[i])
    with table(pool,1,life=40,opponent=opp) as t:
        def advance(ready):
            for _ in range(140):
                if ready():
                    return
                options=[o['id'] for o in t.request['options'] if not o.get('disabled') and not o.get('selected')]
                key=next((k for k in ('yes','ok','confirm-cards','choice:0') if k in options),None)
                if not key and t.request['kind']=='InputSelectCardsFromList':
                    key=next(k for k in options if k!='cancel')
                assert key,(t.request.get('kind'),t.request.get('message'),t.options)
                t.choose(key)
            raise AssertionError((t.view['turn'],t.options))
        def settle():
            advance(lambda:not t.view['stackCount'] and t.request['kind']=='InputPassPriority' and t.seat==1)
        def next_turn():
            turn=t.view['turn']
            advance(lambda:t.view['turn']>turn and t.view['phase']=='MAIN1' and t.seat==1 and t.view['turn']%2==1)
        def field(label):
            return next(c for c in t.own['battlefield'] if c['name']==label)
        def use(label,*targets,zone='hand'):
            t.use(zone,label)
            for target in targets:
                if set(t.options)=={'ok','cancel'}:
                    t.choose('ok')
                t.choose('card:'+str(target['id']) if isinstance(target,dict) else target)
            settle()
        def activate(*targets):
            use(name,*targets,zone='battlefield')
        for j in range(need):
            if j:
                next_turn()
            t.use('hand',_LAND)
        card=t.use('hand',name)
        front=_face(card,row)
        for v in t.frame['views']:
            spell,=v['stackItems']
            assert spell['source']['id']==card['id'] and spell['castFrom']=='Hand',spell
            assert _face(spell['source'],row)==front
        if i==17:
            advance(lambda:any(c['name']==name for c in t.own['battlefield']))
            orig=field(name)
            assert _face(orig,row)==front
        settle()
        if i!=17:
            orig=field(name)
            assert _face(orig,row)==front
        if i==0:
            advance(lambda:t.request['kind']=='InputAttack')
            t.choose('attack:'+str(orig['id'])+':player:2')
            t.choose('ok')
            advance(lambda:t.view['phase']=='MAIN2')
        if i==1:
            for _ in range(8):
                next_turn()
                t.use('hand',_LAND)
            activate()
        if i in _KI or i==12:
            next_turn()
            for _ in range(2):
                if i==12:
                    use('Flight',orig)
                else:
                    use('Wandering Ones')
            next_turn()
        if i==3:
            use('Memnite')
            next_turn()
            t.use('hand',_LAND)
            use('Fall of the Hammer',orig,field('Memnite'))
        if i==6:
            for _ in range(3):
                use('Memnite')
        if i==9:
            next_turn()
            use('Murder',orig)
        if i==10:
            next_turn()
            use('Centaur Courser')
            victim=field('Centaur Courser')
            use('Shock',victim)
            activate(victim)
        if i in (11,18):
            for j in range(need,5):
                next_turn()
                t.use('hand',_LAND)
            if i==11:
                for j in range(3):
                    next_turn()
                    t.use('hand',_LAND)
            use('Tidings')
            activate()
        if i==13:
            for _ in range(3):
                use('Memnite')
            next_turn()
            use('Pyroclasm')
            next_turn()
        if i==14:
            next_turn()
            t.use('hand',_LAND)
            assert len(t.opp['graveyardCards'])==2
            activate(t.opp['graveyardCards'][0])
            next_turn()
            t.use('hand',_LAND)
            for _ in range(2):
                activate(t.opp['graveyardCards'][0])
        if i==15:
            advance(lambda:t.seat==2 and t.view['turn']==4 and t.view['phase']=='MAIN1')
            for label in ['Swamp','One with Nothing']:
                c=next(x for x in t.frame['views'][1]['players'][1]['hand'] if x['name']==label)
                t.choose('card:'+str(c['id']))
            next_turn()
            activate('player:2')
        if i==16:
            for _ in range(3):
                next_turn()
                use('Hordeling Outburst')
            next_turn()
            activate()
        if i==19:
            next_turn()
            use('Flight',orig)
        for v in t.frame['views']:
            lower,=[c for c in v['players'][0]['battlefield'] if c['printingKey']==KEYS[name]]
            assert _face(lower,row,True)!=front
            assert (lower['id']!=orig['id'])==(i==9)
        if i==18:
            next_turn()
            t.use('battlefield',_LAND)
            t.choose(next(k for k,v in t.options.items() if '{G}' in v))
            assert t.own['manaPool'][4]==5,t.own['manaPool']
        if i==19:
            next_turn()
            use('Boomerang',lower)
            assert any(_face(c,row)==front for c in t.own['hand'] if c['name']==name and c['id']!=card['id'])


