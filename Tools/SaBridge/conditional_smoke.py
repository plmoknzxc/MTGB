"""SA27 regressions for optional fight/block choices and graveyard ordering."""
from collections import Counter
import json

from land_smoke import table


def main_phase(t, i):
    t.forward(lambda: t.seat == t.first and t.view['phase'] == 'MAIN1'
              and t.view['turn'] == 2 * i + 1)


def biomancy(x, enemies, fight):
    spell = 'Aggressive Biomancy'
    cards = [spell, 'Memnite', 'Forest'] + ['Island'] * 57
    with table(Counter(cards), 1, main_order=cards, opponent={'Memnite': 2, 'Island': 58}) as t:
        for i in range(2 * x + 2):
            main_phase(t, i)
            t.use('hand', 'Forest' if not i else 'Island')
            if i == 0:
                t.use('hand', 'Memnite')
                t.forward(lambda: t.seat == 2 and t.view['turn'] == 2 and t.view['phase'] == 'MAIN1')
                for _ in range(enemies):
                    c = next(c for c in t.frame['views'][1]['players'][1]['hand'] if c['name'] == 'Memnite')
                    t.choose('card:' + str(c['id']))
                    t.forward(lambda: not t.view['stackItems'])
        assert len(t.opp['battlefield']) == enemies
        ally = next(c for c in t.own['battlefield'] if c['name'] == 'Memnite')
        key = 'card:' + str(ally['id'])
        prior = len(t.opp['graveyard'])
        t.use('hand', spell)
        offers = 0
        for _ in range(60):
            if t.request['kind'] == 'dialog':
                t.choose(f'choice:{x}')
            elif key in t.options:
                t.choose(key)
            elif 'submit-order' in t.options:
                order = [int(k.split(':')[1]) for k in t.options if k.startswith('order:')]
                assert len(order) == x
                msg = dict(type='respond', seat=t.seat, session='mana',
                           requestId=t.request['requestId'], option='submit-order', order=order)
                t.proc.stdin.write(json.dumps(msg) + '\n')
                t.proc.stdin.flush()
                t.read()
            elif t.request['kind'] == 'InputSelectTargets' and 'cancel' in t.options:
                t.choose('ok')
            elif t.request['kind'] == 'InputSelectTargets':
                assert t.seat == 1 and t.request['minCount'] == 0 and t.request['maxCount'] == 1
                opts = ['card:' + str(c['id']) for c in t.opp['battlefield']]
                assert set(t.options) == set(opts + ['ok']), t.options
                offers += 1
                t.choose(opts[offers - 1] if fight else 'ok')
            elif t.view['stackItems']:
                t.choose('ok')
            else:
                break
        assert t.request['kind'] == 'InputPassPriority' and not t.view['stackItems']
        assert offers == (x if enemies else 0)
        assert t.own['graveyard'] == [spell]
        assert len([c for c in t.own['battlefield'] if c['name'] == 'Memnite']) == (1 if fight else x + 1)
        assert len(t.opp['battlefield']) == enemies - (x if fight else 0)
        assert t.opp['graveyard'][prior:].count('Memnite') == (x if fight else 0), t.opp['graveyard']
        print('biomancy', x, enemies, fight, 'ok', flush=True)


def fossil(bolts):
    spell = 'Fossil Find'
    cards = [spell, *bolts] + ['Mountain'] * (59 - len(bolts))
    with table(Counter(cards), 1, main_order=cards) as t:
        for i in range(len(bolts) + 1):
            main_phase(t, i)
            t.use('hand', 'Mountain')
            if i < len(bolts):
                t.use('hand', bolts[i])
                t.choose('player:2')
                t.forward(lambda: not t.view['stackItems'])
        assert t.own['graveyard'] == bolts
        t.use('hand', spell)
        t.forward(lambda: t.request['kind'] == 'OrderCards' or not t.view['stackItems'])
        if len(bolts) > 2:
            assert t.request['kind'] == 'OrderCards' and '坟墓场' in t.request['message']
            opts = [o for o in t.request['options'] if 'card' in o]
            assert len(opts) == len(bolts) - 1 and all(o['card']['zone'] == 'Graveyard' for o in opts)
            assert len({o['card']['id'] for o in opts}) == len(opts)
            assert t.request['minCount'] == t.request['maxCount'] == len(opts)
            t.choose(opts[0]['id'])
            t.choose(opts[0]['id'])
            assert 'confirm-cards' not in t.options
            for o in reversed(opts):
                t.choose(o['id'])
            t.choose('confirm-cards')
            t.forward(lambda: not t.view['stackItems'])
            assert t.own['graveyard'] == [o['card']['name'] for o in opts] + [spell], t.own['graveyard']
        assert len(t.own['graveyard']) == len(bolts)
        returned = [c['name'] for c in t.own['hand'] if c['name'] in bolts]
        assert len(returned) == 1 and Counter(returned + t.own['graveyard']) == Counter([spell, *bolts])
        print('fossil', bolts, 'ok', flush=True)


def false_orders(first, redirect):
    from evasion_smoke import permanent, play_other, second
    spell = 'False Orders'
    cards = ['Memnite', 'Jackal Pup', spell] + ['Mountain'] * 57
    with table(Counter(cards), first, main_order=cards, opponent={'Ornithopter': 60}) as t:
        t.use('hand', 'Mountain')
        t.use('hand', 'Memnite')
        t.forward(lambda: not t.view['stackItems'])
        t.use('hand', 'Jackal Pup')
        second(t)
        play_other(t, 'Ornithopter')
        t.forward(lambda: t.request['kind'] == 'InputAttack')
        old = permanent(t.own, 'Memnite')['id']
        new = permanent(t.own, 'Jackal Pup')['id']
        wall = permanent(t.opp, 'Ornithopter')['id']
        t.choose('attack-all')
        t.choose('ok')
        t.forward(lambda: t.request['kind'] == 'InputBlock')
        t.choose(f'block:{wall}:{old}')
        t.choose('ok')
        t.forward(lambda: t.seat == first and t.request['kind'] == 'InputPassPriority')
        t.use('hand', spell)
        t.choose(f'card:{wall}')
        t.forward(lambda: t.request['kind'] == 'InputSelectCardsFromList' or not t.view['stackItems'])
        assert '阻挡' in t.request['message'], t.request
        assert set(t.options) == {f'card:{old}', f'card:{new}', 'confirm-cards'}, t.options
        if redirect:
            t.choose(f'card:{new}')
        t.choose('confirm-cards')
        t.forward(lambda: t.view['phase'] == 'MAIN2')
        assert t.opp['life'] == (19 if redirect else 17), t.opp['life']
        print('false orders', first, redirect, 'ok', flush=True)


if __name__ == '__main__':
    for seat in (1, 2):
        for redirect in (True, False):
            false_orders(seat, redirect)
    for count in (3, 2, 1):
        fossil(['Lightning Bolt'] * count)
    fossil(['Lightning Bolt', 'Shock', 'Burst Lightning'])
    for case in [(1, 1, True), (2, 2, True), (2, 1, False), (1, 0, False), (0, 1, False)]:
        biomancy(*case)

