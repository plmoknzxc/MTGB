"""Observe each physical pair on both clients, meld it, and split it with Disperse."""
import re
from itertools import product

from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import permanent
from wave_protocol import _advance
from merge_profiles import cases

LAND, RETURN = 'Mana Confluence', 'Disperse'
# Each sequence lists (controller's turn number, component, payment).
# P and S identify physical fronts. A dash is a land drop.
STEPS = {
    3: ((4,'P','WWWW'),(7,'S','WWWWWWW')),
    4: ((2,'P','BB'),(5,'S','BBBBB')),
    5: ((3,'S','RRR'),(4,'P','-')),
    8: ((3,'S','RRR'),(4,'P','BBRR')),
    11: ((3,'P','GGG'),(4,'S','-')),
    12: ((3,'P','WWU'),(4,'S','UUUU')),
    13: ((3,'S','BBB'),(5,'P','GGGG')),
}


def _until(t, done):
    for _ in range(180):
        if done():
            return
        if 'submit-order' in t.options:
            _advance(t)
            continue
        usable = [o['id'] for o in t.request['options']
                  if not o.get('selected') and not o.get('disabled')
                  and o['id'] not in ('cancel', 'back', 'undo-mana')]
        assert usable, (t.request['kind'], t.options)
        if t.request.get('message') == '选择触发异能的模式' and any('魔力石' in v for v in t.options.values()):
            assert len(usable)==20 and all(t.options[k].count('；')==2 for k in usable)
            pick, = [k for k in usable if all(word in t.options[k] for word in ('威慑','-1/-1','魔力石'))]
            t.choose(pick)
            continue
        key = next((k for k in ('ok','confirm-cards','yes','player:2','choice:0') if k in usable), usable[0])
        t.choose(key)
    raise AssertionError((t.view['turn'], t.view['phase'], t.request['kind'], t.options))


def _ready(t):
    return t.seat == 1 and t.request['kind']=='InputPassPriority' and not t.view['stackCount']


def _main(t, turn):
    _until(t,lambda: _ready(t) and t.view['turn']==2*turn-1 and t.view['phase']=='MAIN1')


def _cast(t, n, cost, printing):
    if cost != '-':
        pay(t,cost)
    hand = t.use('hand',n)
    assert hand['printingKey'] == printing and not hand.get('backFace')
    if cost != '-':
        _until(t,lambda:any(s['kind']=='spell' for s in t.view['stackItems']))
        for view in t.frame['views']:
            spell, = [s for s in view['stackItems'] if s['kind']=='spell']
            c = spell['source']
            assert (c['name'],c['printingKey'],c['id']) == (n,printing,hand['id'])
            assert spell['castFrom']=='Hand' and spell['controllerSeat']==1 and not c.get('backFace')
    _until(t,lambda:_ready(t))
    for view in t.frame['views']:
        c = permanent(view['players'][0],n)
        assert c['printingKey']==printing and not c.get('backFace')


def _activate(t, name, cost, index):
    pay(t,cost)
    card = t.use('battlefield',name)
    if t.request['kind']=='dialog':
        t.choose('choice:'+str(index))
    _until(t,lambda: t.view['stackCount']>0)
    for view in t.frame['views']:
        assert any(s['source']['id']==card['id'] and s['kind']!='spell' for s in view['stackItems'])


def _meld(t, index, p, s, back):
    if index==5:
        _activate(t,p,'RRRRR',1)
    elif index==12:
        _activate(t,p,'WWWWWWW',0)
    elif index==8:
        _main(t,5)
        _until(t,lambda:t.request['kind']=='InputAttack')
        for name in (p,s):
            t.choose('attack:'+str(permanent(t.own,name)['id'])+':player:2')
        t.choose('ok')
    elif index==11:
        for turn in range(6,10):
            _main(t,turn)
            _activate(t,s,'GGGG',0)
            _until(t,lambda:_ready(t))
            if sum(c['land'] for c in t.own['graveyardCards'])>=4:
                break
        assert sum(c['land'] for c in t.own['graveyardCards'])>=4
    _until(t,lambda:_ready(t) and any(c['name']==back for c in t.own['battlefield']))


def check(name, row, spec):
    assert row['name']==name and row['group']=='Meld'
    assert (row['seq'],row['lane'])==(spec['fixture'],spec['lane'])
    p,s,back=row['primary'],row['secondary'],row['back']
    primary,secondary=cases()[p],cases()[s]
    assert primary['faces']==[p,back] and secondary['faces']==[s]
    # When several editions exist, also test a non-default physical printing.
    keys={p:primary['printings'][0],s:secondary['printings'][0]}
    if name==s:
        keys={p:primary['printings'][-1],s:secondary['printings'][-1]}
    _check_pair(primary, secondary, keys)


def _check_pair(primary, secondary, keys):
    p,s,back=primary['name'],secondary['name'],primary['back']
    index=primary['meld']
    assert primary['primary']==p and primary['secondary']==s
    assert secondary['back']==back
    prints={keys[p]:8,keys[s]:8,KEYS[RETURN]:8,KEYS[LAND]:36}
    with table({},1,life=80,prints=prints) as t:
        for turn in range(1,{5:6,11:5,12:7}.get(index,STEPS[index][-1][0])+1):
            _main(t,turn)
            step=next(((part,cost) for num,part,cost in STEPS[index] if num==turn),None)
            if not step or step[1]!='-':
                t.use('hand',LAND)
            if step:
                n=p if step[0]=='P' else s
                _cast(t,n,step[1],keys[n])
        fronts=[permanent(t.own,n) for n in (p,s)]
        assert all(not c.get('componentCards') and not c.get('componentPreview') for c in fronts)
        old={c['id'] for c in fronts}
        _meld(t,index,p,s,back)
        public_pair=None
        assert len(t.frame['views'])==2
        for view in t.frame['views']:
            field=view['players'][0]['battlefield']
            merged,=[c for c in field if c['name']==back]
            assert not old.intersection(c['id'] for c in field)
            assert merged['printingKey']==keys[p] and merged['id'] not in old
            assert merged['backFace'] and merged['stateName']=='Meld'
            parts=merged['componentCards']
            assert len(parts)==2 and [part['name'] for part in parts]==[p,s]
            assert len({part['id'] for part in parts})==2
            if public_pair is None:
                public_pair=(merged['id'], parts)
            assert (merged['id'], parts)==public_pair
            for part in parts:
                assert part['id']>0 and part['id']!=merged['id']
                assert part['printingKey']==keys[part['name']] and part['ownerSeat']==1
                assert part['zone']=='MeldComponent' and part['componentPreview']
                assert part['stateName']=='Original' and not part.get('backFace') and not part.get('faceDown')
                assert not part.get('componentCards')
            assert re.search('[一-鿿]',merged['currentRules'])
            assert merged['manaCost']=='no cost' and not merged['land']
            if index==8:
                assert merged['attacking'] and merged['tapped']
        merged_id=merged['id']
        if index==12:
            for expected in (2,4):
                t.use('battlefield',back)
                assert '士兵' in t.options['choice:2'] and '放逐' in t.options['choice:3']
                t.choose('choice:2')
                _until(t,lambda:_ready(t))
                for view in t.frame['views']:
                    assert len([c for c in view['players'][0]['battlefield'] if c.get('token')])==expected
            assert 'card:'+str(merged_id) not in t.options
        if index==11:
            pay(t,'GGGG')
            t.use('battlefield',back)
            assert '指示物' in t.options['choice:0']
            t.choose('choice:0')
            y=permanent(t.own,LAND)['id']
            t.choose('card:'+str(y))
            _until(t,lambda:_ready(t))
            for view in t.frame['views']:
                animated,=[c for c in view['players'][0]['battlefield'] if c['id']==y]
                assert animated['creature'] and (animated['power'],animated['toughness'])==(4,4)

        _main(t,(t.view['turn']+1)//2+1)
        pay(t,'UU')
        t.use('hand',RETURN)
        t.choose('card:'+str(merged_id))
        _until(t,lambda: t.view['stackCount']>0)
        for view in t.frame['views']:
            item,=view['stackItems']
            assert item['source']['name']==RETURN and item['targets'][0]['id']==merged_id
        previous={c['id'] for c in t.own['hand']}
        _until(t,lambda:_ready(t))
        returned=[c for c in t.own['hand'] if c['id'] not in previous]
        assert len(returned)==2
        assert {c['name']:c['printingKey'] for c in returned}==keys
        assert all(not c.get('backFace') and not c.get('componentPreview')
                   and not c.get('componentCards') for c in returned)
        for view in t.frame['views']:
            assert not any(c['name']==back or c['id'] in old for c in view['players'][0]['battlefield'])


def check_all_editions():
    rows = cases()
    tested = set()
    for primary in rows.values():
        if primary['family'] != 'meld' or primary['name'] != primary['primary']:
            continue
        p, s = primary['name'], primary['secondary']
        secondary = rows[s]
        for left, right in product(primary['printings'], secondary['printings']):
            assert (left, right) not in tested
            try:
                _check_pair(primary, secondary, {p: left, s: right})
            except Exception as error:
                raise AssertionError((primary['back'], left, right)) from error
            tested.add((left, right))
        print('PASS', primary['back'], len(primary['printings']) * len(secondary['printings']), flush=True)
    expected = {key for row in rows.values() if row['family'] == 'meld' for key in row['printings']}
    assert tested and {key for pair in tested for key in pair} == expected
    print(f'PASS {len(tested)} printing pairs, {len(expected)} distinct fronts, both views and split')


if __name__ == '__main__':
    check_all_editions()
