"""Four-seat Commander Party: printed board state, priority, transfers and victory."""
from commander_smoke import DOG, PLAINS, game, key, registered

STONE = "heart-of-the-mountain"
DECK = registered({PLAINS: 99}, DOG)


def creature(t, seat):
    return next(c for c in t.player(seat)["battlefield"] if c.get("commander"))


def cast(t, seat):
    t.main(seat, seat)
    t.play(PLAINS)
    t.choose(key(t.player(seat)["commanders"][0]))


def strike(t, seat, target):
    t.advance(lambda: t.request["kind"] == "InputAttack" and t.seat == seat)
    t.choose(f"attack:{creature(t, seat)['id']}:player:{target}")
    t.choose("ok")
    t.advance(lambda: t.view["stackCount"] or t.view["phase"] == "MAIN2")
    src = "山中之心" if seat == 1 else "阿肯宝石"
    for v in t.views:
        item = v["stackItems"][0]
        assert item["source"]["name"] == src and "阿肯宝石" in item["description"], item
        assert bool(v["players"][target-1]["emblems"]) == (seat == 2)
        assert not v["players"][seat-1]["emblems"]
    t.advance(lambda: t.view["phase"] == "MAIN2")
    for v in t.views:
        assert [p["seat"] for p in v["players"] if p["emblems"]] == [seat]
        stone = v["players"][seat-1]["emblems"][0]
        assert stone["name"] == "阿肯宝石" and stone["emblem"]
    assert int(creature(t, seat)["power"]) == 3
    assert int(creature(t, target)["power"]) == 2
    assert t.player(target)["life"] == 38


def arkenstone():
    with game([DECK]*4, event=STONE) as t:
        cast(t, 1)
        cast(t, 2)
        t.main(5, 1)
        for v in t.views:
            assert v["commanderEvent"] == STONE
            for p in v["players"]:
                assert not p["emblems"]
                assert p["effectMarkers"][0]["name"] == "山中之心"
        strike(t, 1, 2)
        t.main(6, 2)
        strike(t, 2, 1)
        before = t.player(2)["handCount"]
        t.advance(lambda: t.view["stackCount"] > 0)
        assert "抓一张牌" in t.view["stack"][0]
        t.advance(lambda: t.view["stackCount"] == 0)
        assert t.player(2)["handCount"] == before + 1
        for turn, n in [(10, 1), (14, 2)]:
            t.main(turn, 2)
            for v in t.views:
                p = v["players"][1]
                assert p["effectMarkers"][0]["markerStatus"] == f"胜利点 {n}/3"
                assert f"胜利点 {n}/3" in p["emblems"][0]["currentRules"]
        t.advance(lambda: bool(t.frame.get("winnerSeat")))
        assert t.frame["winnerSeat"] == 2 and t.view["turn"] == 18


def leave():
    with game([DECK]*4, event=STONE, ai=[3, 4]) as t:
        cast(t, 1)
        cast(t, 2)
        t.main(5, 1)
        strike(t, 1, 2)
        t.send(dict(type="concede", seat=1))
        t.main(6, 2)
        assert not any(p["emblems"] for p in t.view["players"])


HEROES = "final-fantasy-quests"


def guide(t, seat=1):
    return t.player(seat)["effectMarkers"][0]


def quests(seed=281):
    from collections import Counter
    bird = "10E/336"
    free = ["VIS/152", "SOM/174"]
    order = [PLAINS]*4 + free + [bird] + [PLAINS]*92
    team = dict(registered(Counter(order),DOG),mainOrder=order)
    with game([team, DECK, DECK, DECK], event=HEROES, seed=seed, saved=True) as t:
        t.main(1, 1)
        assert all(v["commanderEvent"] == HEROES for v in t.views)
        marker = key(guide(t))
        assert guide(t)["name"] == "英雄任务" and marker not in t.options
        t.play(PLAINS)
        t.choose(key(t.player(1)["commanders"][0]))
        t.main(1, 1)
        t.play(bird)
        cast(t, 2)
        t.main(5, 1)
        assert marker not in t.options
        t.play(PLAINS)
        assert any(key(c) == marker and "掷一颗六面骰" in c["originalRules"]
                   for c in t.view.get("playableCommand", [])), "Recruitment missing from command actions"
        assert all(not v.get("playableCommand") for v in t.views[1:])
        t.choose(marker)
        item = t.view["stackItems"][0]
        assert item["kind"] == "ability" and "招募" in item["description"]
        t.main(5, 1)
        assert marker not in t.options
        def hero():
            tokens = [c for c in t.player(1)["battlefield"] if c.get("token") and c.get("creature")]
            assert len(tokens) == 1, tokens
            return tokens[0]
        assert int(hero()["power"]) == 1
        rewards = []
        for i, turn in enumerate(range(9, 30, 4)):
            if turn == 13:
                # Leave a real card in the graveyard for the sixth reward.
                t.advance(lambda: t.view["turn"] == 10 and t.request["kind"] == "InputAttack")
                attacker = creature(t, 2)["id"]
                blocker = next(c for c in t.player(1)["battlefield"] if c.get("printingKey") == bird)["id"]
                t.choose(f"attack:{attacker}:player:1")
                t.choose("ok")
                t.advance(lambda: t.request["kind"] == "InputBlock" and t.seat == 1)
                t.choose(f"block:{blocker}:{attacker}")
                t.choose("ok")
            t.main(turn, 1)
            if turn == 13:
                assert any(c["printingKey"] == bird for c in t.player(1)["graveyardCards"])
            t.play(PLAINS)
            if turn == 17:
                for card in free:
                    t.play(card)
                    t.main(turn, 1)
            if turn in (9, 13, 29):
                t.advance(lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
                t.choose(f"attack:{hero()['id']}:player:2")
                t.choose("ok")
            t.advance(lambda: t.request.get("kind") == "InputConfirm" or t.view["turn"] > turn)
            assert "完成任务" in t.request["message"], (turn,guide(t),t.request["kind"])
            assert t.request["sourceCard"]["name"] == "英雄任务"
            before = t.player(1)
            def count(p, name):
                return sum(c["name"] == name for c in p["battlefield"])
            def power(p):
                return sum(int(c["power"]) for c in p["battlefield"] if c.get("creature"))
            scry = False
            t.choose("no" if i == 0 else "yes")
            for _ in range(15):
                if t.frame.get("winnerSeat") or t.request["kind"] == "InputPassPriority":
                    break
                elif "ok" in t.options:
                    t.choose("ok")
                elif t.request["kind"] == "Scry":
                    scry = True
                    t.choose(next((o for o in t.options if o.startswith("scry-top:")), "confirm-scry"))
                elif t.request["kind"] == "InputSelectCardsFromList":
                    t.choose(next(iter(t.options)))
                else:
                    raise AssertionError((t.request["kind"],t.options))
            assert all(v["players"][0]["effectMarkers"][0]["markerStatus"].startswith(f"任务 {i}/5") for v in t.views)
            if i:
                rewards.append(guide(t)["markerStatus"].split("上次奖励 · ")[1])
                after = t.player(1)
                die = int(rewards[-1].split()[0])
                if die in (1, 2):
                    name = "Treasure Token" if die == 1 else "Food Token"
                    assert count(after, name) == count(before, name) + 1
                elif die == 3:
                    assert power(after) == power(before) + 1
                elif die == 4:
                    assert scry
                elif die == 5:
                    assert after["libraryCount"] == before["libraryCount"] - 1
                elif die == 6 and before["graveyardCards"]:
                    assert not after["graveyardCards"] and any(c["printingKey"] == bird for c in after["hand"])
                else:
                    assert die == 6 and not after["graveyardCards"]
        assert t.frame["winnerSeat"] == 1
        return rewards


def quest_bots():
    with game([DECK]*4, event=HEROES, ai=[2, 3, 4]) as t:
        t.main(9, 1)
        for p in t.view["players"][1:]:
            assert sum(c["name"] == "Hero Token" for c in p["battlefield"]) == 1
        t.main(13, 1)
        assert any(p["effectMarkers"][0]["markerStatus"].startswith("任务 1/5") for p in t.view["players"][1:])


def ocean(devour=True, depth=43):
    from commander_smoke import ISLAND, BLUE
    from collections import Counter

    def ordered(order, general):
        return dict(registered(Counter(order), general), mainOrder=order)

    mill, flyer, memnite, angel = "10E/119", "10E/336", "SOM/174", "10E/39"
    # Five turns in, 12 cards have been dealt. Traumatize mills the next
    # 43. The sorcery itself goes into the graveyard but is not a permanent.
    order = [ISLAND]*4+[mill, flyer, memnite]+[ISLAND]*5
    order += [ISLAND]*depth + ["10E/100"]*(43-depth) + [ISLAND]*44
    if depth == 20:
        order[11] = "CHR/109"
    sea = ordered(order, BLUE)
    white = ordered([PLAINS]*5+[angel]+[PLAINS]*93, DOG)
    with game([sea, white, DECK, DECK], saved=True, event="nauctis-grand-marine-preview") as t:
        assert guide(t)["name"] == "广袤海域"
        for turn in (1, 5, 9, 13, 17):
            t.main(turn, 1)
            t.play(ISLAND)
            if turn == 17:
                t.play(mill)
                t.choose("player:1")
                if t.request["kind"] == "InputSelectTargets":
                    t.choose("ok")
                t.main(17, 1)
                assert len(t.player(1)["graveyardCards"]) == 44
                assert guide(t)["name"] == ("雄伟大洋" if depth >= 20 else "广袤海域")
                assert not any(c.get("token") for c in t.player(1)["battlefield"])
                if depth == 20:
                    t.play("CHR/109")
                    t.main(17, 1)
                    t.choose(key(next(c for c in t.player(1)["battlefield"] if c["printingKey"] == "CHR/109")))
                    t.choose("player:1")
                    if t.request["kind"] == "InputSelectTargets":
                        t.choose("ok")
                    t.main(17, 1)
                    assert not t.player(1)["graveyardCards"] and guide(t)["name"] == "雄伟大洋"
            t.main(turn+1, 2)
            t.play(PLAINS)
        t.play(angel)
        t.main(21, 1)
        def creatures():
            return [c for c in t.player(1)["battlefield"] if c["creature"]]
        def dives():
            return [c for c in t.player(1)["effectMarkers"] if c["name"] == "深潜"]
        if depth < 20:
            assert not creatures()
            return
        shark, = creatures()
        assert shark["name"] == "Shark Token" and shark["currentColors"] == 8
        assert int(shark["power"]) == int(shark["toughness"]) == 3
        t.play(flyer)
        t.advance(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert "吞噬" in t.request["message"] and key(shark) in t.options
        if devour:
            t.choose(key(shark))
        if t.request["kind"] == "InputSelectCardsFromList":
            t.choose("ok")
        t.main(21, 1)
        plane = next(c for c in creatures() if c["printingKey"] == flyer)
        assert (int(plane["power"]),int(plane["toughness"])) == ((3, 5) if devour else (0, 2))
        assert bool(dives()) == devour
        t.play(memnite)
        t.main(21, 1)
        ground = next(c for c in creatures() if c["printingKey"] == memnite)
        assert int(ground["power"]) == 1 and "吞噬" not in ground["currentRules"]
        t.advance(lambda: t.view["turn"] == 25 and t.request["kind"] == "InputAttack")
        for c in (plane, ground):
            t.choose(f"attack:{c['id']}:player:2")
        t.choose("ok")
        t.advance(lambda: t.request["kind"] == "InputBlock" and t.seat == 2)
        sentinel = next(c for c in t.player(2)["battlefield"] if c["printingKey"] == angel)
        assert (f"block:{sentinel['id']}:{plane['id']}" in t.options) != devour
        assert f"block:{sentinel['id']}:{ground['id']}" in t.options
        t.choose("ok")
        t.advance(lambda: t.view["phase"] == "MAIN2")
        assert t.player(2)["life"] == (36 if devour else 39) and not dives()


RINGS = "rings-of-power"


def factions(t, choices=(0, 1, 2, 3)):
    seen = set()
    for _ in range(len(choices)):
        assert t.request["message"] == "选择中洲阵营" and len(t.options) == 4
        assert t.seat not in seen
        seen.add(t.seat)
        assert all(not a["hand"] for v in t.views for a in v["players"])
        t.choose(f"choice:{choices[t.seat - 1]}")
    assert seen == set(range(1, len(choices)+1))
    for v in t.views:
        assert v["commanderEvent"] == RINGS
        if len(choices) == 4:
            assert all(a["effectMarkers"][0]["name"].endswith(("霍比特人", "精灵", "矮人", "刚铎与洛汗")[f])
                       for a, f in zip(v["players"], choices))


def ring(t, seat, n):
    t.advance(lambda: t.request.get("message") == "选择力量之戒")
    assert t.seat == seat and t.view["phase"] == "DRAW", (t.seat,t.view["phase"])
    assert all(t.options["choice:"+str(i)].startswith(k) for i,k in enumerate(("精灵三戒","矮人七戒","人类九戒","至尊魔戒")))
    t.choose(f"choice:{n}")


def tracks():
    with game([DECK]*4, event=RINGS) as t:
        factions(t)
        for seat in (1, 2, 3, 4):
            ring(t, seat, 0 if seat!=4 else 1)
            t.main(seat, seat)
            for v in t.views:
                for a in v["players"]:
                    status = a["effectMarkers"][0]["markerStatus"]
                    assert f"精灵 {seat % 3 if seat<4 else 0}/3" in status
                    assert ("已受诱惑" in status) == (seat>=3 and a["seat"]==3)
            if seat<4:
                assert len(t.player(seat)["hand"]) == 9
            else:
                treasure, = t.player(4)["battlefield"]
                assert treasure["token"] and treasure["tapped"] and "Treasure" in treasure["name"]
            t.play(PLAINS)
        ring(t,1,2)
        t.main(5,1)
        knight = next(c for c in t.player(1)["battlefield"] if c["creature"])
        assert knight["currentColors"] == 8 and int(knight["power"]) == 2
        ring(t,2,3)
        t.main(6,2)
        for p in (1,2,3,4):
            w = [c for c in t.player(p)["battlefield"] if "Wraith" in c["name"]]
            assert len(w) == int(p!=2)
            if w:
                assert w[0]["currentColors"] == 4 and "威慑" in w[0]["currentRules"]
        t.main(7,3)
        assert t.player(3)["life"] == 36 and "已受诱惑" in t.player(3)["effectMarkers"][0]["markerStatus"]


def boons():
    with game([DECK]*4, event=RINGS) as t:
        factions(t)
        ring(t,1,2)
        cast(t,1)
        targets, scry, full = [], False, False
        for _ in range(100):
            req = t.request
            if req["kind"] == "InputSelectTargets":
                targets.append(t.seat)
                assert req["sourceCard"]["name"].startswith("力量之戒") and "ok" in t.options
                t.choose(key(creature(t,1)))
            elif req["kind"] == "Scry":
                assert t.seat==2
                scry = True
                t.choose(next((o for o in t.options if o.startswith("scry-top:")), "confirm-scry"))
            elif t.view["stackCount"] == 0:
                break
            else:
                if t.view["stackCount"] == 4:
                    full = True
                    assert sum(bool(it.get("targets")) for it in t.view["stackItems"]) == 2
                t.choose("ok")
        assert scry and full and sorted(targets)==[3,4]
        dog = creature(t,1)
        assert int(dog["power"]) == 3 and {c["kind"] for c in dog["counters"]}=={"SHIELD","P1P1"}
        assert len(t.player(1)["hand"])==8 and all(len(t.player(i)["hand"])==7 for i in [2,3,4])
        assert sum("Food" in c["name"] for c in t.player(1)["battlefield"]) == 1


def recover(pay):
    with game([DECK]*4,event=RINGS) as t:
        factions(t, (0,0,0,0))
        for turn in range(1,9):
            seat = (turn-1)%4+1
            ring(t,seat,3 if turn==5 else 2)
            t.main(turn,seat)
            if turn==5:
                t.play(PLAINS)
                knight=next(c for c in t.player(1)["battlefield"] if c["creature"])
                t.advance(lambda: t.request["kind"]=="InputAttack")
                t.choose(f"attack:{knight['id']}:player:2")
                t.choose("ok")
                t.advance(lambda:t.view["phase"]=="MAIN2")
                assert t.player(2)["life"]==38
                # The Wraith and Knight controlled by seat 2 could not block.
            else:
                t.play(PLAINS)
            if turn==6:
                t.choose(key(t.player(2)["commanders"][0]))
                t.main(turn,seat)
                assert all(any("Food" in c["name"] for c in t.player(i)["battlefield"]) == (i!=1)
                           for i in (1,2,3,4))
        t.advance(lambda:t.request["kind"]=="InputConfirm" and "解除诱惑" in t.request["message"])
        assert t.seat==1 and t.player(1)["life"]==36
        before = [len(t.player(i)["hand"]) for i in (2,3,4)]
        t.choose("yes" if pay else "no")
        t.main(9,1)
        assert ("已受诱惑" in guide(t)["markerStatus"]) != pay
        assert all(len(t.player(i)["hand"])==before[i-2]+int(pay) for i in (2,3,4))
        assert sum(bool(c["tapped"]) for c in t.player(1)["battlefield"]) == 2*int(pay)


def rings_bots():
    with game([DECK]*4,event=RINGS,ai=[2,3,4]) as t:
        factions(t,(0,))
        ring(t,1,2)
        cast(t,1)
        ring(t,1,0)
        t.main(5,1)
        assert all("人类 4/9" in p["effectMarkers"][0]["markerStatus"] for p in t.view["players"])


def skip_target():
    with game([DECK]*4,event=RINGS) as t:
        factions(t,(2,0,0,0))
        ring(t,1,0)
        cast(t,1)
        t.advance(lambda:t.request["kind"]=="InputSelectTargets")
        assert t.seat==1 and key(creature(t,1)) in t.options
        t.choose("ok")
        t.main(1,1)
        assert len(t.player(1)["hand"])==9 and not creature(t,1).get("counters")
        assert all(t.player(i)["battlefield"][0]["name"]=="Food Token" for i in (2,3,4))


def fill_ring(index, cap):
    with game([DECK]*4,event=RINGS) as t:
        factions(t)
        for turn in range(1,cap+1):
            seat=(turn-1)%4+1
            ring(t,seat,index)
            t.main(turn,seat)
            for p in (1,2,3,4):
                status = guide(t,p)["markerStatus"]
                assert f"{turn%cap}/{cap}" in status and ("已受诱惑" in status)==(p==seat and turn==cap)
            t.play(PLAINS)
        assert sum(bool(c.get("token")) for p in t.view["players"] for c in p["battlefield"])==cap


FRONTIER = "thunder-junction-bounties"


def post(t, seat, a, b):
    for i, index in enumerate([a,b],1):
        t.advance(lambda:t.request.get("message")==f"放置第{i}枚赏金")
        assert t.seat==seat and len(t.options)==5
        assert t.request["sourceCard"]["name"]=="光雷驿悬赏"
        t.choose(f"location:{index}")


def rob(t, seat, index):
    token=key(guide(t,seat))
    assert token in t.options
    assert any(key(c)==token for c in t.views[seat-1]["playableCommand"])
    t.choose(token)
    assert len([k for k in t.options if k.startswith('rob:')])==5
    t.choose(f"rob:{index}")


def location(index):
    with game([DECK]*4,event=FRONTIER) as t:
        cast(t,1)
        t.main(1,1)
        # Even an empty location consumes this turn's one robbery.
        rob(t,1,0)
        t.main(1,1)
        assert "守法市民" in guide(t)["markerStatus"] and key(guide(t)) not in t.options
        post(t,1,index,index)
        cast(t,2)
        t.main(2,2)
        before=len(t.player(2)["hand"])
        rob(t,2,index)
        if index==4:
            assert t.request["kind"]=="InputSelectTargets" and t.request["maxCount"]==2
            targets=[next(c for c in t.player(i)["battlefield"] if c["land"]) for i in (1,2)]
            for c in targets:
                assert c["tapped"]
                t.choose(key(c))
            assert t.request["selectedCount"]==2 and key(creature(t,2)) not in t.options
            t.choose("ok")
            assert len(t.view["stackItems"][0]["targets"])==2
        for v in t.views:
            assert "逃犯 · 赏金 2" in v["players"][1]["effectMarkers"][0]["markerStatus"]
            assert v["stackItems"][0]["description"].startswith("抢劫")
        if index==3:
            t.advance(lambda:t.request["kind"]=="InputSelectCardsFromList")
            t.choose(key(creature(t,1)))
            if t.request["kind"]=="InputSelectCardsFromList": t.choose("ok")
        t.main(2,2)
        tokens=[c for c in t.player(2)["battlefield"] if c.get("token")]
        if index==0:
            assert len(tokens)==2 and all(c["tapped"] and "Treasure" in c["name"] for c in tokens)
        if index==1:
            assert len(t.player(2)["hand"])==before+1
        if index==2:
            assert len(tokens)==2 and all("Mercenary" in c["name"] and int(c["power"])==1 for c in tokens)
        if index==3:
            assert int(creature(t,1)["power"])==4
        if index==4:
            assert all(not next(c for c in t.player(i)["battlefield"] if c["land"])["tapped"] for i in (1,2))
            # Pay only one of the two bounties with the untapped Plains.
            t.choose(key(guide(t,2)))
            assert "pay:1" in t.options and not any(k.startswith("rob:") for k in t.options)
            t.choose("pay:1")
            t.main(2,2)
            assert "逃犯 · 赏金 1" in guide(t,2)["markerStatus"]


def capture():
    deck=registered({PLAINS:70,"SOM/174":29},DOG)
    with game([deck,DECK,DECK,DECK],event=FRONTIER) as t:
        cast(t,1)
        t.main(1,1)
        t.play("SOM/174")
        t.main(1,1)
        post(t,1,1,1)
        t.main(2,2)
        rob(t,2,1)
        t.main(2,2)
        for seat in (2,3,4):
            post(t,seat,3,4)
        t.main(5,1)
        hand=len(t.player(1)["hand"])
        t.advance(lambda:t.request["kind"]=="InputAttack")
        ids=[c["id"] for c in t.player(1)["battlefield"] if c["creature"]]
        assert len(ids)==2
        for id_ in ids: t.choose(f"attack:{id_}:player:2")
        t.choose("ok")
        t.advance(lambda:t.view["stackCount"] or t.view["phase"]=="MAIN2")
        assert t.view["stackCount"]==1 and t.view["stackItems"][0]["description"]=="领取逃犯赏金"
        assert t.player(2)["life"]==37
        t.advance(lambda:t.view["phase"]=="MAIN2")
        assert t.player(2)["life"]==35 and "守法市民" in guide(t,2)["markerStatus"]
        assert len(t.player(1)["hand"])==hand+1


def bounty_ai():
    with game([DECK]*4,event=FRONTIER,ai=[2,3,4]) as t:
        t.main(1,1)
        post(t,1,2,2)
        t.main(5,1)
        assert sum("Mercenary" in c["name"] for c in t.player(2)["battlefield"])==2


CLANS = "tarkir-dragonstorm"
ARMY = "SOM/174"
HEAL = "7ED/37"


def clan_deck(extra=()):
    from collections import Counter
    seq=[PLAINS, ARMY, ARMY, ARMY, PLAINS, *extra]
    seq+=[PLAINS]*(99-len(seq))
    return dict(registered(Counter(seq),DOG),mainOrder=seq)


def clan_start(t, side, others=(1,2,3)):
    choices=(side, *others)
    while t.request.get('message')=='选择氏族':
        assert len(t.options)==5 and all(not a['hand'] for v in t.views for a in v['players'])
        t.choose(f"choice:{choices[t.seat-1]}")
    assert t.view["commanderEvent"] == CLANS
    for v in t.views:
        assert all(a["effectMarkers"][0]["name"].endswith(("铁木尔","玛尔都","苏勒台","洁斯凯","阿布赞")[i])
                   for a,i in zip(v["players"],choices))


def army(t,seat=1):
    cast(t,seat)
    for _ in range(3):
        t.main(seat,seat)
        t.play(ARMY)
    t.main(seat,seat)
    assert guide(t,seat)["markerStatus"].startswith("阵营指示物 1 ")


def battle(t,seat,targets):
    t.advance(lambda:t.request["kind"]=="InputAttack" and t.seat==seat)
    ids=[c['id'] for c in t.player(seat)['battlefield'] if c['creature']]
    for id_,q in zip(ids,targets):
        t.choose(f"attack:{id_}:player:{q}")
    t.choose("ok")
    t.advance(lambda:t.view['phase']=="MAIN2" and t.seat==seat and not t.view['stackCount'])


def clan_ability(t,level,seat=1):
    board=key(guide(t,seat))
    assert board in t.options and any(key(c)==board for c in t.views[seat-1]["playableCommand"])
    t.choose(board)
    t.choose(f"clan:{level}")


def points(t,n):
    assert guide(t)["markerStatus"]==f"阵营指示物 {n} · 龙暴 {n}/15",guide(t)["markerStatus"]


def gain(t,side):
    clan_start(t,side)
    army(t)
    points(t,1)
    t.main(5,1)
    t.play(PLAINS)
    battle(t,1,[2,2,3,4])
    points(t,4)

def second(side):
    with game([clan_deck([HEAL]), DECK, DECK, DECK],event=CLANS,saved=True) as t:
        gain(t,side)
        clan_ability(t,3)
        mine=[c for c in t.player(1)["battlefield"] if c["creature"]]
        if side in (0,4):
            assert t.request["kind"]=="InputSelectTargets"
            t.choose(key(mine[0]))
            if side==4:t.choose(key(mine[1]))
            t.choose("ok")
        points(t,1)
        assert key(guide(t)) not in t.options
        t.advance(lambda:t.view["stackCount"]==0 or t.request["kind"]=="InputSelectCardsFromList")
        if side==2:
            assert t.request["kind"]=="InputSelectCardsFromList"
            grave=t.player(1)["graveyardCards"]
            assert len(grave)==3
            t.choose(key(grave[0]))
            if t.request["kind"]=="InputSelectCardsFromList":
                t.choose("ok")
            assert len(t.player(1)["graveyardCards"])==2
        if side==3:
            t.advance(lambda:t.view["phase"]=="MAIN2" and t.seat==1 and not t.view["stackCount"])
            t.play(HEAL)
            t.advance(lambda:t.request["kind"]=="InputConfirm")
            assert t.player(1)["life"]==44
            t.choose("yes")
            t.main(9,1)
            assert t.player(1)["life"]==48
        if side in (0,1,4):
            sizes=[int(c["power"]) for c in t.player(1)["battlefield"] if c["creature"]]
            assert sizes=={0:[4,1,1,1],1:[3,2,2,2],4:[4,2,1,1]}[side],sizes
            t.main(9,1)
            assert int(creature(t,1)["power"])==(4 if side==4 else 2)


def storm():
    # Four commanders and twelve combat hits against distinct opponents.
    with game([clan_deck()]*4,event=CLANS,saved=True) as t:
        clan_start(t,1,(1,1,1))
        for seat in range(1,5):
            army(t,seat)
        for seat in range(1,5):
            t.main(4+seat,seat)
            battle(t,seat,[q for q in range(1,5) if q!=seat])
        assert "16/15" in guide(t)["markerStatus"]
        t.advance(lambda:t.view["phase"]=="END_OF_TURN" or t.view["stackCount"]>0)
        assert t.view["stackCount"]==4
        for v in t.views:
            assert all("0/15" in a["effectMarkers"][0]["markerStatus"] for a in v["players"])
        t.main(9,1)
        assert all(any(c.get("token") and c["power"]==4 for c in p["battlefield"]) for p in t.view["players"])

def dragons(t):
    return [c for c in t.player(1)["battlefield"] if c.get("token") and int(c["power"])>=4]


def ultimate(side, alternate=False):
    # The first nonland left for discover is always a Memnite.
    deck=clan_deck([HEAL]+[PLAINS]*6+[ARMY])
    with game([deck,DECK,DECK,DECK],event=CLANS,saved=True) as t:
        gain(t,side)
        if side==0:
            t.play(HEAL)
            t.advance(lambda:t.view["phase"]=="MAIN2" and t.seat==1 and not t.view["stackCount"])
            assert t.player(1)["life"]==44
        t.main(9,1)
        battle(t,1,[2,2,3])
        points(t,6)
        t.main(13,1)
        clan_ability(t,4)
        if side==2:t.choose("ok")
        points(t,0)
        t.advance(lambda:t.request["kind"]!="InputPassPriority" or not t.view["stackCount"])
        if side==0:
            c=next(c for c in t.player(1)["graveyardCards"] if c["printingKey"]==HEAL)
            t.choose(key(c))
            if key(c) in t.options:t.choose("ok")
            dragon=dragons(t)[0]
            t.choose(key(dragon))
            if key(dragon) in t.options:t.choose("ok")
            t.choose("no" if alternate else "yes")
            t.main(13,1)
            assert dragons(t)[0]["tapped"]!=alternate
            assert t.player(1)["life"]==(44 if alternate else 48)
            assert any(c["printingKey"]==HEAL for c in t.player(1)["exileCards"])!=alternate
        if side==1:
            t.advance(lambda:t.request["kind"]=="InputAttack")
            c=dragons(t)[0]
            assert '动员3' in c["currentRules"]
            t.choose(f"attack:{c['id']}:player:2")
            t.choose("ok")
            t.advance(lambda:t.view["stackCount"]>0)
            assert "动员3" in t.view["stackItems"][0]["description"]
            t.advance(lambda:t.view['phase']=='MAIN2')
            assert sum(c.get('token',False) for c in t.player(1)['battlefield'])==4
            t.advance(lambda:t.request["kind"]=="OrderAbilities")
            orders=[int(k.split(":")[1]) for k in t.options if k.startswith("order:")]
            assert len(orders)==3
            assert all("牺牲" in o["ability"]["description"] for o in t.request["options"] if o["id"].startswith("order:"))
            t.send(dict(type="respond",seat=t.seat,requestId=t.request["requestId"],option="submit-order",order=orders))
            t.main(14,2)
            assert sum(c.get('token',False) for c in t.player(1)['battlefield'])==1
            assert "动员3" not in dragons(t)[0]["currentRules"]
        if side==3:
            assert "倾探" in t.request["message"]
            t.choose("no" if alternate else "yes")
            t.main(13,1)
            assert sum(c.get("printingKey")==ARMY for c in t.player(1)["battlefield"])==4-int(alternate)
            if alternate: assert any(c["printingKey"]==ARMY for c in t.player(1)["hand"])
        if side==4:
            t.choose("choice:1" if alternate else "choice:0")
            t.main(13,1)
            assert int(dragons(t)[0]['power'])==(4 if alternate else 7)
            assert any(c.get("token") and int(c["power"])==3 for c in t.player(1)["battlefield"])==alternate
        assert len(dragons(t))==1

def sultai_copy():
    with game([clan_deck(['BOK/10']),DECK,DECK,DECK],event=CLANS,saved=True) as t:
        gain(t,2)
        t.play('BOK/10')
        t.advance(lambda:t.view["phase"]=="MAIN2" and t.seat==1 and not t.view['stackCount'])
        kami=next(c for c in t.player(1)['battlefield'] if c.get('printingKey')=='BOK/10')
        t.choose(key(kami))
        t.choose('choice:0')
        t.main(9,1)
        battle(t,1,[2,2,3])
        t.main(13,1)
        clan_ability(t,4)
        assert t.request['kind']=='InputSelectTargets'
        dead=next(c for c in t.player(1)['graveyardCards'] if c.get('printingKey')=='BOK/10')
        t.choose(key(dead))
        t.choose('ok')
        t.main(13,1)
        token=dragons(t)[0]
        assert token["printingKey"]=="BOK/10" and token["currentColors"]==8
        assert "Dragon" in token["currentType"] and "FLYING" in token["keywords"]
        assert any(c["printingKey"]=="BOK/10" for c in t.player(1)["exileCards"])


def changeling():
    with game([clan_deck(["MH1/235"]),DECK,DECK,DECK],event=CLANS,saved=True) as t:
        gain(t,0)
        t.play("MH1/235")
        t.advance(lambda:t.view["phase"]=="MAIN2" and t.seat==1 and not t.view['stackCount'])
        points(t,5)


def clan_mana():
    with game([DECK]*4,event=CLANS) as t:
        clan_start(t,0)
        cast(t,1)
        t.main(1,1)
        points(t,1)
        clan_ability(t,0)
        assert not t.view['stackCount']
        points(t,0)
        assert key(guide(t)) not in t.options

def clan_bots():
    with game([DECK]*4,event=CLANS,ai=[2,3,4]) as t:
        t.choose('choice:1')
        t.main(5,1)
        assert all(guide(t,i)["markerStatus"]=="阵营指示物 1 · 龙暴 3/15" for i in (2,3,4))
    with game([DECK]*4,event=CLANS) as t:
        clan_start(t,0)
        cast(t,1)
        t.main(1,1)
        points(t,1)
        t.send(dict(type="concede",seat=1))
        t.main(2,2)
        assert all("0/15" in guide(t,i)["markerStatus"] for i in (2,3,4))

def exact_threshold():
    # Seat four has no points and therefore receives no free activation.
    with game([clan_deck()]*4,event=CLANS,saved=True) as t:
        clan_start(t,1,(1,1,1))
        for seat in range(1,4):
            army(t,seat)
        for seat in range(1,4):
            t.main(4+seat,seat)
            battle(t,seat,[q for q in range(1,5) if q!=seat])
        for seat in range(1,4):
            t.main(8+seat,seat)
            battle(t,seat,[4])
        assert "15/15" in guide(t)["markerStatus"]
        t.advance(lambda:t.view["stackCount"]>0)
        assert [i["controllerSeat"] for i in t.view["stackItems"]]==[2,1,3]
        t.main(12,4)
        assert not any(c.get("token") for c in t.player(4)["battlefield"])
        assert all(guide(t,i)["markerStatus"]=="阵营指示物 0 · 龙暴 0/15" for i in range(1,5))


PIZZA = "mystery-pizza"


def meals(t, seat):
    return [c for c in t.player(seat)["battlefield"] if c["name"] == "神秘披萨"]


def pizza_start(t, goad=False):
    cast(t, 1)
    if goad:
        for seat in (2, 3, 4):
            cast(t, seat)
    t.main(5, 1)
    assert all(v["commanderEvent"] == PIZZA for v in t.views)
    for seat in range(1, 5):
        c, = meals(t, seat)
        assert not c.get("printingKey") and "佩带" in c["currentRules"]
        assert guide(t, seat)["markerStatus"] == "披萨牌库 6 张"
    t.play(PLAINS)
    t.choose(key(meals(t, 1)[0]))
    assert "pizza:equip" in t.options and "pizza:eat" in t.options, t.options


def eat():
    with game([DECK]*4, event=PIZZA) as t:
        pizza_start(t)
        src = meals(t, 1)[0]["id"]
        t.choose("pizza:eat")
        assert not meals(t, 1) and t.player(1)["life"] == 40 and t.view["stackCount"]
        assert guide(t)["markerStatus"] == "披萨牌库 7 张"
        t.main(5, 1)
        assert t.player(1)["life"] == 43 and not meals(t, 1)
        t.main(6, 2)
        assert meals(t, 1)[0]["id"] != src
        assert guide(t)["markerStatus"] == "披萨牌库 6 张"


def offer(t):
    t.choose("pizza:equip")
    assert t.request["minCount"] == t.request["maxCount"] == 1
    t.choose(key(creature(t, 1)))
    if "ok" in t.options and t.request["kind"] == "InputSelectTargets":
        t.choose("ok")
    t.main(5, 1)
    assert meals(t, 1)[0]["attachedToId"] == creature(t, 1)["id"]
    t.advance(lambda: t.request["kind"] == "InputAttack")
    t.choose(f"attack:{creature(t,1)['id']}:player:2")
    t.choose("ok")
    t.advance(lambda: "yes" in t.options or t.view["phase"] == "MAIN2")
    assert t.seat == 1 and t.request["sourceCard"]["name"] == "神秘披萨"
    assert "送达" in t.request["message"] and "no" in t.options
    assert "上次送达" not in guide(t)["currentRules"]


def pizza_delivery(i, decline=False, verbose=False):
    # Fixed inputs exercise the actual seeded shuffle without exposing hidden
    # information over the wire or injecting test-only rewards into the game.
    seed = (24, 11, 3, 5, 1, 8, 18, 19, 7, 2)[i]
    with game([DECK]*4, seed=seed, event=PIZZA) as t:
        pizza_start(t, i==6)
        offer(t)
        hands = [t.player(s)["handCount"] for s in range(1,5)]
        graves = [len(t.player(s)["graveyardCards"]) for s in range(1,5)]
        t.choose("no" if decline else "yes")
        reveals = set()
        count = 0
        for _ in range(80):
            r = t.request
            if t.view["phase"] == "MAIN2":
                break
            if verbose and r["kind"] != "InputPassPriority":
                print(t.seat, r["kind"],r.get("message"),list(t.options)[:4])
            if "confirm-cards" in t.options:
                reveals.add(t.seat)
                assert i == 5 and any(x.get("printingKey")==DOG for x in r["previewCards"])
                t.choose("confirm-cards")
            elif "choice:0" in t.options:
                t.choose(next(k for k,v in t.options.items() if "牌库" in v))
            elif "yes" in t.options:
                t.choose("yes")
            elif r["kind"] == "InputSelectCardsFromList" and not r.get("selectedCount"):
                opts = [o for o in r["options"] if o["id"]!="ok" and not o.get("selected")]
                assert all(o.get("card") for o in opts), (r["message"], opts[0])
                count += 1
                t.choose(opts[0]["id"])
            else:
                t.choose("ok")
        else:
            raise AssertionError((i, t.options))
        if decline:
            assert guide(t)["markerStatus"] == "披萨牌库 6 张" and meals(t,1)
            return
        if verbose:
            print(i,guide(t)["markerStatus"],[t.player(s)["life"] for s in range(1,5)])
            print([(c["name"],c.get("currentType"),c.get("tapped")) for c in t.player(1)["battlefield"]])
        assert not meals(t,1) and all(v["players"][0]["effectMarkers"][0]["markerStatus"] ==
            f"披萨牌库 7 张 · 1号位送达{i+1}" for v in t.views), guide(t)
        p=t.player(1)
        if i==0:
            assert p["life"]==43 and p["handCount"]==hands[0]+1
            assert all(t.player(s)["handCount"]==hands[s-1]-1 for s in (2,3,4))
            assert [t.player(s)["life"] for s in (2,3,4)]==[35,37,37]
        elif i==1:
            assert "Turtle" in creature(t,1)["currentType"]
            assert any(x["kind"]=="SHIELD" for x in creature(t,1)["counters"])
        elif i==2:
            assert sum(c.get("token",False) and c["creature"] and int(c["power"])==1 for c in p["battlefield"])==3
        elif i==3:
            for seat,v in enumerate(t.views,1):
                hidden, = [c for c in v["players"][0]["battlefield"] if c.get("faceDown")]
                assert hidden["creature"] and not hidden["printingKey"]
                assert bool(hidden.get("knownFacePrintingKey")) == (seat == 1)
            assert len(p["graveyardCards"])==1
        elif i==4:
            assert sum(c.get("land",False) for c in p["battlefield"])==3
            assert any(c["land"] and c["tapped"] for c in t.player(2)["battlefield"])
        elif i==5:
            assert reveals == {2,3,4}, reveals
            assert creature(t,1)["printingKey"] == DOG
        elif i==6:
            assert count==3
            t.advance(lambda: t.seat==2 and t.request["kind"]=="InputAttack")
            assert "ok" not in t.options
            t.choose(f"attack:{creature(t,2)['id']}:player:3")
            assert "ok" in t.options
        elif i==7:
            for s in (1,2):
                assert len(t.player(s)["graveyardCards"])==graves[s-1]+2 and t.player(s)["handCount"]==hands[s-1]+1
        elif i==8:
            assert p["handCount"]==t.player(2)["handCount"]==4 and t.player(2)["life"]==34
        elif i==9:
            assert not creature(t,1)["tapped"]


def pizza_ai():
    with game([DECK]*4, event=PIZZA, ai=[2,3,4]) as t:
        t.main(9,1)
        assert "送达" in guide(t)["markerStatus"]


IXALAN = "ixalan-inner-sun"
ALARM = "CMR/41"
GODS = ["塔克尊神","阿洛佐兹","巴帕提尊神","安雄理尊神","卡司勒尊神","远古祖神"]


def expedition(t, seat=1):
    cast(t,seat)
    for _ in range(3):
        t.main(seat,seat)
        t.play(ARMY)
    t.main(seat,seat)
    assert guide(t,seat)["markerStatus"] == "欧拉兹卡"


def travel(t,seat,index,number):
    t.advance(lambda:"choice:0" in t.options)
    assert t.seat==seat and len(t.options)==number, t.options
    assert t.request["sourceCard"]["name"]=="寻找内阳奇密理"
    result=t.options[f"choice:{index}"].split(" · ")[0]
    t.choose(f"choice:{index}")
    return result


def ix_test(god, decline=False):
    extra=[ALARM if god==0 else "SOM/27"] + [PLAINS]*10 + [ARMY]
    with game([clan_deck(extra)]+[DECK]*3,event=IXALAN,saved=True) as t:
        expedition(t)
        t.main(5,1)
        t.play(PLAINS)
        battle(t,1,[2,3])
        first=travel(t,1,god%4,4)
        t.main(9,1)
        assert guide(t)["markerStatus"].startswith(first)
        board=t.player(1)["battlefield"]
        if god%4==0: assert any("Treasure" in c["name"] for c in board)
        if god%4==1: assert t.player(1)["life"]==38
        if god%4==2: assert sum("Merfolk" in c["name"] for c in board)==2
        if god%4==3: assert any("Dinosaur" in c["name"] for c in board)
        size=len(board)
        t.play(PLAINS)
        battle(t,1,[2,3])
        second=travel(t,1,2 if god!=3 else 1,3)
        t.main(13,1)
        assert guide(t)["markerStatus"].startswith(second)
        if god==3: assert int(creature(t,1)["power"])==6
        else: assert len(t.player(1)["battlefield"])==size+2
        t.play(PLAINS)
        battle(t,1,[2,3])
        assert travel(t,1,god,6)==GODS[god]
        if god==5:
            t.advance(lambda: "yes" in t.options or t.view["turn"]==17 and t.request["kind"] not in ("InputPassPriority","InputSelectCardsFromList"))
            h=t.player(1)["handCount"]
            assert len(t.player(1)["graveyardCards"])==8
            copies=sum(c["name"]=="Memnite" for c in t.player(1)["battlefield"])
            t.choose("no" if decline else "yes")
            if not decline:
                assert t.request["kind"]=="InputSelectCardsFromList"
                t.choose(next(i for i,s in t.options.items() if s=="平原"))
        t.main(17,1)
        if god==5:
            assert t.player(1)["handCount"]==h+int(decline)
            assert sum(c["name"]=="Memnite" for c in t.player(1)["battlefield"])==copies+int(not decline)
            assert any(c["name"]=="Memnite" for c in t.player(1)["graveyardCards"])==decline
        for view in t.views:
            guide1=view["players"][0]["effectMarkers"][0]
            assert guide1["markerStatus"]=="内阳奇密理 · "+GODS[god]
        if god==0:
            before=len(t.player(1)["battlefield"])
            t.play(ALARM)
            t.main(17,1)
            assert len(t.player(1)["battlefield"])==before+6
        if god==1:
            t.play(PLAINS)
            count=len(t.player(1)["battlefield"])
            battle(t,1,[2])
            assert len(t.player(1)["battlefield"])==count+2
        if god==2:
            t.play("SOM/27")
            t.main(17,1)
            assert t.player(1)["life"]==45 and any(c.get("printingKey")=="SOM/27" for c in t.player(1)["exileCards"])
            t.advance(lambda:"yes" in t.options)
            t.choose("yes")
            t.main(21,1)
            assert t.player(1)["life"]==55, t.player(1)["life"]
        if god==3:
            before=t.player(2)["life"]
            battle(t,1,[2,2])
            assert before-t.player(2)["life"]==10
        if god==4:
            t.advance(lambda:t.request["kind"]=="InputAttack")
            t.choose(f"attack:{creature(t,1)['id']}:player:2")
            t.choose("ok")
            before=len(t.player(1)["battlefield"])
            t.advance(lambda:"yes" in t.options)
            t.choose("yes")
            for seat in (2,3,4):
                assert seat==t.seat
                t.choose("confirm-cards")
            t.main(21,1)
            assert len(t.player(1)["battlefield"])==before+2


def ixalan_occupied():
    with game([clan_deck()]*2+[DECK]*2,event=IXALAN,saved=True) as t:
        expedition(t)
        expedition(t,2)
        for seat in (1,2):
            t.main(4+seat,seat)
            battle(t,seat,[3,4])
            assert travel(t,seat,0,5-seat)==("莽霸联盟" if seat==1 else "暮影军团")
        for seat in (1,2):
            t.main(8+seat,seat)
            battle(t,seat,[3,4])
            assert travel(t,seat,1 if seat==1 else 0,4-seat)==("豹族" if seat==1 else "智蕈")
        for seat in (1,2):
            t.main(12+seat,seat)
            battle(t,seat,[3,4])
            assert travel(t,seat,0,7-seat)==GODS[seat-1]
        t.main(17,1)
        assert all(guide(t,i)["markerStatus"].endswith(GODS[i-1]) for i in (1,2))


def ixalan_spells(bots=False):
    from collections import Counter
    knight, ox, elephant = "10E/11","CNS/76","M10/30"
    seq=[PLAINS]*4+[knight,ox,elephant,knight]+[PLAINS]*91
    deck=dict(registered(Counter(seq),DOG),mainOrder=seq)
    with game([deck]+[DECK]*3,event=IXALAN,saved=True,ai=[2,3,4] if bots else []) as t:
        for turn in (1,5,9):
            t.main(turn,1)
            t.play(PLAINS)
        t.main(9,1)
        assert guide(t)["markerStatus"]=="欧拉兹卡"
        t.play(knight)
        assert travel(t,1,2,4)=="川流使"
        t.main(13,1)
        t.play(PLAINS)
        t.main(13,1)
        t.play(knight)
        t.main(17,1)
        assert guide(t)["markerStatus"].startswith("川流使")
        t.play(PLAINS)
        t.main(17,1)
        t.play(ox)
        assert travel(t,1,1,3)=="豹族"
        t.main(21,1)
        t.play(elephant)
        assert travel(t,1,0,6)==GODS[0]
        t.main(25,1)
        assert GODS[0] in guide(t)["markerStatus"]

def ixalan_sixty():
    # Multiple copies in a saved-order engine fixture, not a legal singleton list.
    with game([clan_deck([PLAINS]*5+[ALARM]*14)]+[DECK]*3,event=IXALAN,saved=True) as t:
        expedition(t)
        for turn,pick,n in [(5,2,4),(9,1,3),(13,0,6)]:
            t.main(turn,1)
            t.play(PLAINS)
            battle(t,1,[2,3])
            travel(t,1,pick,n)
        for turn in range(17,61,4):
            t.main(turn,1)
            t.play(ALARM)
            t.main(turn,1)
            n=sum(bool(c["creature"]) for c in t.player(1)["battlefield"])
            if n>=60:
                t.advance(lambda:bool(t.frame.get("winnerSeat")))
                assert t.frame["winnerSeat"]==1 and t.view["turn"]==turn+4
                return
        raise AssertionError("did not reach sixty creatures")


if __name__ == "__main__":
    arkenstone()
    leave()
    print("PASS Commander Party: Arkenstone trigger, transfer, anthem, draw, points, win and concession")
    payouts = [quests(seed) for seed in (1, 2)]
    assert {int(result.split()[0]) for row in payouts for result in row} == set(range(1, 7))
    assert payouts[0][0].startswith("6") and payouts[0][3].startswith("6")
    quest_bots()
    print("PASS Commander Party: hero, decline, five quests, six rewards, win and three bots")
    ocean(depth=19)
    ocean(depth=20)
    ocean(False)
    print("PASS Commander Party: Grand Marine threshold, graveyard reset, devour, decline and dive")
    tracks()
    boons()
    recover(True)
    recover(False)
    rings_bots()
    skip_target()
    fill_ring(1, 7)
    fill_ring(2, 9)
    print("PASS Commander Party: four rings, boons, targets, combat, temptation, recovery and bots")
    for i in range(5):
        location(i)
    capture()
    bounty_ai()
    print("PASS Commander Party: Thunder Junction, all five rewards, capture, payment and bots")
    clan_mana()
    clan_bots()
    changeling()
    for i in range(5):
        second(i)
        ultimate(i)
    for i in (0, 3, 4):
        ultimate(i, True)
    sultai_copy()
    storm()
    exact_threshold()
    print("PASS Commander Party: five clans, alternate choices, AI, storm, elimination and APNAP")
    eat()
    pizza_delivery(9, decline=True)
    for i in range(10):
        pizza_delivery(i)
    pizza_ai()
    print("PASS Commander Party: pizza deck, equip, food cost, decline, ten rewards and bots")
    for god in range(6):
        ix_test(god)
    ix_test(5, decline=True)
    ixalan_spells()
    ixalan_spells(bots=True)
    ixalan_occupied()
    ixalan_sixty()
    print("PASS Commander Party: Ixalan, occupancy, spell thresholds, six blessings, victory and bots")
