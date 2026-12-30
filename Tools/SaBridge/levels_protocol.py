"""Exercise Class, Level Up, Prototype and Case via two live SA seat views."""
from land_smoke import KEYS, table


def _main(t, turn, land=None):
    t.forward(lambda: t.seat == t.first and t.view["phase"] == "MAIN1"
              and t.view["turn"] == 2 * turn - 1 and not t.view["stackCount"]
              and t.request["kind"] == "InputPassPriority")
    if land:
        t.use("hand", land)


def _field(t, name):
    return next(c for c in t.own["battlefield"] if c["name"] == name)


def _key(c):
    return f'card:{c["id"]}'


def _taps(t):
    return sum(c["tapped"] and c["land"] for c in t.own["battlefield"])


def _choose(t, text):
    key, = [key for key, label in t.options.items() if text in label]
    t.choose(key)


def _stack(t, name, kind, text=""):
    top = t.view["stackItems"][0]
    assert all(v["stackItems"][0] == top for v in t.frame["views"])
    assert top["source"]["printingKey"] == KEYS[name]
    assert top["kind"] == kind and text in top["description"], top
    return top


def _resolve(t):
    assert t.view["stackCount"]
    seen = []
    for _ in range(16):
        items = t.view["stackItems"]
        assert all(v["stackItems"] == items for v in t.frame["views"])
        assert t.request["kind"] == "InputPassPriority", t.request
        if not items:
            return seen
        seen.append(items[0])
        t.choose("ok")
    raise AssertionError("the stack did not clear")


def _cast(t, name):
    t.use("hand", name)
    _stack(t, name, "spell")
    return _resolve(t)


def _menu(t, name, *, cancel=False):
    obj = _field(t, name)
    key = _key(obj)
    before = t.own
    old = t.request["requestId"]
    t.choose(key)
    assert t.request["kind"] == "dialog" and t.request["sourceCardId"] == obj["id"]
    assert t.request["sourceCard"] == obj
    if cancel:
        t.choose("choice:0", reject=True, stale=old)
        t.choose("cancel")
        assert t.own == before and key in t.options
        t.choose(key)
    return [text for k, text in t.options.items() if k.startswith("choice:")]


def wizard():
    name = "Wizard Class"
    with table({"Island": 33, name: 20, "Memnite": 7}, 1) as t:
        _main(t, 1, "Island")
        _cast(t, name)
        assert _field(t, name)["classLevel"] == 1
        _main(t, 2, "Island")
        _cast(t, "Memnite")
        _cast(t, "Memnite")
        assert _key(_field(t, name)) not in t.options
        for level, turn, price in ((2, 3, "{2}{U}"), (3, 5, "{4}{U}")):
            _main(t, turn, "Island")
            prompt, = _menu(t, name, cancel=True)
            assert price in prompt and f"升至 {level} 级" in prompt
            before = t.own["handCount"]
            t.choose("choice:0")
            _stack(t, name, "ability", f"升至 {level} 级")
            assert _taps(t) == turn and _field(t, name)["classLevel"] == level - 1
            history = _resolve(t)
            c = _field(t, name)
            assert c["classLevel"] == level and not c.get("counters")
            if level == 2:
                assert any(i["kind"] == "trigger" and "抓两张牌" in i["description"] for i in history)
                assert t.own["handCount"] == before + 2
                _main(t, 4, "Island")
                assert _key(c) not in t.options
        t.forward(lambda: t.request["kind"] == "InputSelectTargets")
        assert t.view["phase"] == "DRAW"
        assert "目标由你操控的生物" in t.request["abilityText"]
        twins = [c for c in t.own["battlefield"] if c["name"] == "Memnite"]
        assert len(twins) == 2 and set(t.options) == set(map(_key, twins))
        t.choose(_key(_field(t, name)), reject=True)
        t.choose(_key(twins[1]))
        _stack(t, name, "trigger", "+1/+1")
        _resolve(t)
        assert [c["power"] for c in t.own["battlefield"] if c["name"] == "Memnite"] == [1, 2]
        _main(t, 6)
        assert _key(_field(t, name)) not in t.options


def brimstone():
    name = "Brimstone Mage"
    with table({"Mountain": 48, name: 12}, 1) as t:
        for turn in range(1, 4):
            _main(t, turn, "Mountain")
        _cast(t, name)
        for lv in range(1, 4):
            _main(t, lv + 3, "Mountain")
            opts = _menu(t, name)
            assert any("{3}{R}" in line and "升级" in line for line in opts)
            assert len(opts) == (1 if lv == 1 else 2)
            _choose(t, "升级")
            assert _taps(t) == 4
            _stack(t, name, "ability", "等级指示物")
            _resolve(t)
            mage = _field(t, name)
            assert mage["counters"] == [dict(kind="LEVEL", label="等级", count=lv)]
            assert (mage["power"], mage["toughness"]) == (2, 4 if lv == 3 else 3)
            assert mage["effectiveBasePower"] == 2
            assert mage["effectiveBaseToughness"] == mage["toughness"]
            if lv == 2:
                continue
            damage = f"造成{lv}点伤害"
            assert t.view["canRespond"]
            opts = _menu(t, name, cancel=True)
            assert len(opts) == 1 and "{T}" in opts[0]
            _choose(t, damage)
            assert t.request["kind"] == "InputSelectTargets"
            assert t.request["abilityKind"] == "ability" and damage in t.request["abilityText"]
            assert set(t.options) == {"player:1", "player:2", _key(mage), "cancel"}
            t.choose(_key(_field(t, "Mountain")), reject=True)
            t.choose("cancel")
            assert not _field(t, name)["tapped"]
            _menu(t, name)
            _choose(t, damage)
            old = t.opp["life"]
            t.choose("player:2")
            top = _stack(t, name, "ability", damage)
            assert top["targets"][0]["playerSeat"] == 2
            _resolve(t)
            assert _field(t, name)["tapped"] and t.opp["life"] == old - lv


def treespeaker():
    name = "Joraga Treespeaker"
    with table({"Forest": 48, name: 12}, 1) as t:
        _main(t, 1, "Forest")
        _cast(t, name)
        _main(t, 2, "Forest")
        _menu(t, name)
        _choose(t, "升级")
        _resolve(t)
        before = t.own
        opts = _menu(t, name)
        assert len(opts) == 2
        _choose(t, "{G}{G}")
        assert _field(t, name)["tapped"] and not t.view["stackCount"]
        assert t.own["manaPool"] == [0, 0, 0, 0, 2, 0]
        t.choose("undo-mana")
        assert t.own == before
        _menu(t, name)
        _choose(t, "升级")
        _resolve(t)
        assert _field(t, name)["counters"][0]["count"] == 2
        assert _field(t, name)["tapped"] and not any(t.own["manaPool"])


def echo():
    mage, spell = "Echo Mage", "Reach Through Mists"
    with table({"Island": 45, mage: 10, spell: 5}, 1) as t:
        for turn in range(1, 4):
            _main(t, turn, "Island")
        _cast(t, mage)
        _main(t, 4, "Island")
        for _ in range(2):
            _menu(t, mage)
            _choose(t, "升级")
            _resolve(t)
        _main(t, 5, "Island")
        initial = t.own["handCount"]
        t.use("hand", spell)
        target = _stack(t, spell, "spell")
        prompt, = _menu(t, mage)
        assert "复制" in prompt and "{U}{U}" in prompt and "升级" not in prompt
        _choose(t, "复制")
        opt = f'stack:{target["id"]}'
        assert set(t.options) == {"cancel", opt}
        t.choose(opt)
        _stack(t, mage, "ability", "复制")
        assert _taps(t) == 3 and _field(t, mage)["tapped"]
        logged = _resolve(t)
        assert any(i.get("copied") for i in logged)
        assert t.own["handCount"] == initial + 1


def prototype():
    name = "Boulderbranch Golem"
    with table({"Forest": 48, name: 12}, 1) as t:
        for turn in range(1, 8):
            _main(t, turn, "Forest")
            hand = next(c for c in t.own["hand"] if c["name"] == name)
            assert hand["manaCost"] == "{7}"
            if turn < 4:
                assert _key(hand) not in t.options
            if turn not in (4, 7):
                continue
            before = t.own
            t.use("hand", name)
            assert t.request["sourceCardId"] == hand["id"]
            t.choose("cancel")
            assert t.own == before
            t.use("hand", name)
            reduced = "试作 {3}{G} · 3/3"
            normal = "正常施放 {7} · 6/5"
            assert set(t.options.values()) == ({reduced, "取消"} if turn == 4
                                                else {normal, reduced, "取消"})
            labels = {c["label"]: c for c in t.request["options"]}
            assert labels[reduced]["faceKind"] == "alternative"
            if turn == 4:
                t.choose("choice:1", reject=True)
            else:
                assert labels[normal]["castingFace"]["manaCost"] == "{7}"
            _choose(t, reduced if turn == 4 else normal)
            top = _stack(t, name, "spell")
            cost, p, d = ("{3}{G}", 3, 3) if turn == 4 else ("{7}", 6, 5)
            assert _taps(t) == turn
            history = _resolve(t)
            assert any(i["kind"] == "trigger" and "生命" in i["description"] for i in history)
            assert t.own["life"] == before["life"] + p
            permanent = [c for c in t.own["battlefield"] if c["name"] == name][-1]
            for card in (top["source"], permanent):
                assert (card["manaCost"], card["power"], card["toughness"]) == (cost, p, d)
                if turn == 4:
                    assert card["originalManaCost"] == "{7}" and card["hasColorBaseline"]
                    assert card["currentColors"] == 16 and card["originalColors"] == 0


def falcon():
    name = "Case of the Filched Falcon"
    with table({"Island": 30, name: 10, "Bone Saw": 20}, 1) as t:
        _main(t, 1, "Island")
        _cast(t, name)
        _cast(t, "Bone Saw")
        clue = _field(t, "Clue Token")
        key = _key(_field(t, name))
        _main(t, 2, "Island")
        assert key not in t.options and not _field(t, name).get("solved")
        _cast(t, "Bone Saw")
        t.forward(lambda: t.view["stackCount"])
        assert t.view["phase"] == "END_OF_TURN"
        _stack(t, name, "trigger", "侦结")
        assert not _field(t, name).get("solved")
        _resolve(t)
        assert _field(t, name)["solved"]
        _main(t, 3)
        assert key not in t.options
        t.use("hand", "Island")
        prompt, = _menu(t, name, cancel=True)
        assert "牺牲此案件" in prompt and "{2}{U}" in prompt
        _choose(t, "牺牲")
        assert t.request["kind"] == "InputSelectTargets"
        assert t.request["abilityKind"] == "ability"
        expected = {_key(c) for c in t.own["battlefield"] if c["name"] in {"Clue Token", "Bone Saw"}}
        assert len(expected) == 3 and set(t.options) == expected | {"cancel"}
        t.choose(key, reject=True)
        assert _taps(t) == 0 and _field(t, name)["solved"]
        t.choose(_key(clue))
        _stack(t, name, "ability", "目标非生物神器")
        assert name in t.own["graveyard"] and _taps(t) == 3
        assert not any(c["name"] == name for c in t.own["battlefield"])
        _resolve(t)
        bird = _field(t, "Clue Token")
        assert bird["id"] == clue["id"] and "FLYING" in bird["keywords"]
        assert bird["power"] == bird["toughness"] == 4
        assert "Bird" in bird["currentType"] and "Artifact" in bird["currentType"]
        assert bird["counters"] == [dict(kind="P1P1", label="+1/+1", count=4)]


def steel_seraph():
    name = "Steel Seraph"
    with table({"Plains": 35, name: 20, "Memnite": 5}, 1) as t:
        _main(t, 1, "Plains")
        _cast(t, "Memnite")
        _main(t, 2, "Plains")
        _main(t, 3, "Plains")
        t.use("hand", name)
        _choose(t, "试作")
        _resolve(t)
        for label, keyword in (("飞行", "FLYING"), ("警戒", "VIGILANCE"), ("系命", "LIFELINK")):
            t.forward(lambda: t.request["kind"] == "InputSelectTargets")
            assert t.view["phase"] == "COMBAT_BEGIN"
            target = _field(t, "Memnite")
            assert set(t.options) == {_key(target), _key(_field(t, name))}
            t.choose(_key(target))
            _stack(t, name, "trigger", "目标")
            t.forward(lambda: t.request["kind"] == "dialog")
            assert set(t.options.values()) == {"飞行", "警戒", "系命"}
            assert "直到回合结束" in t.request["message"]
            _choose(t, label)
            assert keyword in _field(t, "Memnite")["keywords"]
            t.forward(lambda: t.view["turnSeat"] != t.first)
            assert keyword not in _field(t, "Memnite")["keywords"]


def druid():
    name = "Druid Class"
    with table({"Forest": 48, name: 12}, 1) as t:
        _main(t, 1, "Forest")
        _main(t, 2, "Forest")
        _cast(t, name)
        _main(t, 3, "Forest")
        _resolve(t)
        _menu(t, name)
        _choose(t, "升至 2 级")
        _resolve(t)
        _main(t, 4, "Forest")
        _resolve(t)
        t.use("hand", "Forest")
        _resolve(t)
        assert t.own["life"] == 23
        _menu(t, name)
        _choose(t, "升至 3 级")
        t.forward(lambda: t.request["kind"] == "InputSelectTargets")
        assert "目标由你操控的地" in t.request["abilityText"]
        lands = [c for c in t.own["battlefield"] if c["name"] == "Forest"]
        assert len(lands) == _taps(t) == 5
        assert set(t.options) == set(map(_key, lands))
        t.choose(_key(lands[-1]))
        _resolve(t)
        creature, = [c for c in t.own["battlefield"] if c["creature"]]
        assert creature["id"] == lands[-1]["id"] and "HASTE" in creature["keywords"]
        assert creature["power"] == creature["toughness"] == 5
        assert {"Land", "Creature", "Forest"} <= set(creature["currentType"].split())


def skeleton():
    name = "Case of the Stashed Skeleton"
    with table({"Swamp": 48, name: 12}, 1) as t:
        _main(t, 1, "Swamp")
        _main(t, 2, "Swamp")
        _cast(t, name)
        token = _field(t, "Skeleton Token")
        assert token["suspected"] and "MENACE" in token["keywords"]
        _main(t, 3)
        case = _field(t, name)
        assert _taps(t) == 0 and not case.get("solved") and _key(case) not in t.options


def hunter():
    name = "Hunter's Talent"
    with table({"Forest": 35, name: 20, "Memnite": 5}, 1, opponent={"Memnite": 60}) as t:
        _main(t, 1, "Forest")
        _cast(t, "Memnite")
        t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
        for _ in range(2):
            t.choose(_key(t.frame["views"][1]["players"][1]["hand"][0]))
            _resolve(t)
        _main(t, 2, "Forest")
        t.use("hand", name)
        t.forward(lambda: t.request["kind"] == "InputSelectTargets")
        assert "造成伤害" in t.request["abilityText"]
        ours = _field(t, "Memnite")
        enemies = t.opp["battlefield"]
        assert set(t.options) == set(map(_key, enemies))
        t.choose(_key(ours), reject=True)
        t.choose(_key(enemies[1]))
        top = _stack(t, name, "trigger", "造成伤害")
        assert [o["id"] for o in top["targets"]] == [ours["id"], enemies[1]["id"]]
        _resolve(t)
        assert t.opp["graveyard"] == ["Memnite"]
        assert t.opp["battlefield"][0]["id"] == enemies[0]["id"]



_MANA = "Mana Confluence"


def _wait(t, condition, *, target=None):
    from wave_protocol import _advance
    for _ in range(140):
        if condition():
            return
        if target and t.request["kind"] == "InputSelectTargets" and target in t.options:
            t.choose(target)
            target = None
        else:
            _advance(t)
    raise AssertionError((t.view["turn"], t.request["kind"], t.options))


def _settle(t, *, target=None):
    _wait(t, lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority",
          target=target)


def _next(t, turn):
    _wait(t, lambda: t.view["turn"] == 2*turn-1 and t.view["phase"] == "MAIN1"
          and t.seat == t.first and t.request["kind"] == "InputPassPriority"
          and not t.view["stackCount"])


def _mv(cost):
    import re
    return sum(int(c) if c.isdigit() else 1 for c in re.findall(r"\{([^{}]+)\}", cost))


def _hand(t, name):
    card = next(c for c in t.own["hand"] if c["name"] == name)
    assert card["printingKey"] == KEYS[name]
    return card


def _played(t, name):
    key = KEYS[name]
    c = _field(t, name)
    assert c["printingKey"] == key
    for v in t.frame["views"]:
        permanent = next(x for x in v["players"][0]["battlefield"] if x["id"] == c["id"])
        assert permanent == c
    return c


def _begin(t, name, cost, land=_MANA):
    for turn in range(1, cost+1):
        _main(t, turn, land)
    card = _hand(t, name)
    assert _key(card) in t.options
    t.choose(_key(card))
    return card


def _upgrades(name, row):
    job = row["group"] == "class"
    with table({name: 12, _MANA: 48}, 1, life=60) as t:
        cast = _mv(_hand(t, name)["manaCost"])
        # Have enough untapped lands next turn even for the expensive Class abilities.
        first = max(cast, *row["prices"]) if job else max(cast, row["price"])
        _begin(t, name, first)
        _stack(t, name, "spell")
        assert _taps(t) == cast
        _settle(t)
        c = _played(t, name)
        if job:
            assert c["classLevel"] == 1
        else:
            assert [c["power"], c["toughness"]] == row["base"]
            assert not c.get("counters")
        # Exercise both Class tiers, or enough Level Up activations to cross
        # the first printed stat/ability boundary. SA checks the other bands.
        tiers = (2, 3) if job else range(1, row["bands"][0][0]+1)
        turn = first
        for level in tiers:
            turn += 1
            _next(t, turn)
            text = f"升至 {level} 级" if job else "升级"
            price = row["prices"][level-2] if job else row["price"]
            opts = _menu(t, name)
            cost, = [v for v in opts if text in v]
            assert _mv(cost) == price, (name, cost, price)
            _choose(t, text)
            if name == "Intermediate Chirography" and level == 3:
                top = _stack(t, name, "trigger", "失去生命")
                assert [c["id"] for c in top["targets"]] == [_field(t, "Inkling Token")["id"]]
                _wait(t, lambda: t.view["stackCount"] == 1)
                inkling = _field(t, "Inkling Token")
                assert (inkling["power"], inkling["toughness"]) == (3, 2)
            _stack(t, name, "ability", text)
            assert _taps(t) == price, (name, level, price, _taps(t))
            _settle(t)
            c = _played(t, name)
            if job:
                assert c["classLevel"] == level and not c.get("counters")
            else:
                assert c["counters"] == [dict(kind="LEVEL", label="等级", count=level)]
        if not job:
            assert [c["power"], c["toughness"]] == row["bands"][0][1:]
        elif name == "Wizard Class":
            assert c["classLevel"] == 3


def _prototypes(name, row):
    # Play both versions under the same printing key and collect the amount
    # actually paid before the entry trigger can untap a land or grant mana.
    with table({_MANA: 48, name: 12}, 1, life=60) as t:
        for turn in range(1, row["mv"]+1):
            _main(t, turn, _MANA)
        for reduced in (False, True):
            if reduced:
                _next(t, row["mv"]+1)
            cost, p, d = row["proto"][:3] if reduced else (row["mv"], *row["base"])
            card = _hand(t, name)
            t.choose(_key(card))
            assert t.request["sourceCardId"] == card["id"]
            opts = {k: v for k, v in t.options.items() if k.startswith("choice:")}
            assert len(opts) == 2
            label = "试作" if reduced else "正常施放"
            key, = [k for k, line in opts.items() if label in line]
            assert _mv(opts[key]) == cost and f"{p}/{d}" in opts[key]
            t.choose(key)
            spell = _stack(t, name, "spell")["source"]
            assert (spell["power"], spell["toughness"]) == (p, d)
            assert _mv(spell["manaCost"]) == _taps(t) == cost
            if reduced:
                assert spell["originalManaCost"] == card["manaCost"]
                assert spell["currentColors"] == 1 << "WUBRG".index(row["proto"][3])
            if name == "Hulking Metamorph":
                _wait(t, lambda: t.request["kind"] == "dialog" or not t.view["stackCount"])
                if t.request["kind"] == "dialog":
                    _choose(t, "否")
            _settle(t)
            for view in t.frame["views"]:
                entered = [c for c in view["players"][0]["battlefield"]
                           if c.get("printingKey") == KEYS[name] and not c.get("token")
                           and c["manaCost"] == spell["manaCost"]]
                assert len(entered) == 1, (name, label, entered)
                c, = entered
                assert (c["power"], c["toughness"]) == (p, d)



def _cases(name, row):
    case = name.removeprefix("Case of the ")
    if case == "Filched Falcon":
        return falcon()
    if case == "Stashed Skeleton":
        return skeleton()
    if case == "Market Melee":
        victim = "Phyrexian Walker"
    elif case in ("Burning Masks", "Gateway Express"):
        victim = "Memnite"
    else:
        victim = "Phyrexian Walker" if case == "Gorgon's Kiss" else None
    helper = {
        "Gateway Express": "Memnite", "Gorgon's Kiss": "Shock",
        "Pilfered Proof": "Novice Inspector", "Ransacked Lab": "Divination",
        "Trampled Garden": "Memnite", "Uneaten Feast": "Memnite",
    }.get(case)
    land = "Island" if case == "Shattered Pact" else _MANA
    pool = {land: 35, name: 20, helper: 5} if helper else {land: 48, name: 12}
    with table(pool, 1, life=60, opponent={victim: 60} if victim else None) as t:
        price = _mv(_hand(t, name)["manaCost"])
        turn = max(price, 2 if victim else 1)
        for n in range(1, turn+1):
            _main(t, n, land)
            if n == 1 and case in ("Gateway Express", "Trampled Garden"):
                _cast(t, helper)
            if n == 1 and victim:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                t.choose(_key(t.frame["views"][1]["players"][1]["hand"][0]))
                _settle(t)
        if case == "Gorgon's Kiss":
            t.use("hand", helper)
            t.choose(_key(t.opp["battlefield"][0]))
            _settle(t)
            assert t.opp["battlefield"][0]["damage"] == 2
        enemy = _key(t.opp["battlefield"][0]) if victim else None
        dead = list(t.opp["graveyard"])
        taps, library, cards = _taps(t), t.own["libraryCount"], t.own["handCount"]
        t.use("hand", name)
        _stack(t, name, "spell")
        assert _taps(t) == taps + price
        if case == "Shattered Pact":
            _wait(t, lambda: t.request["kind"] == "InputSelectCardsFromList")
            selected = next(k for k in t.options if k.startswith("card:"))
            assert t.options[selected] == "海岛"
            t.choose(selected)
        _settle(t, target=enemy)
        obj = _played(t, name)
        assert not obj.get("solved")
        if case in ("Gateway Express", "Gorgon's Kiss", "Burning Masks"):
            assert t.opp["graveyard"] == dead + [victim] and not t.opp["battlefield"]
        elif case == "Crimson Pulse":
            assert t.own["handCount"] == cards and t.own["libraryCount"] == library - 2
            assert len(t.own["graveyardCards"]) == 1
        elif case == "Locked Hothouse":
            t.use("hand", land)
            assert sum(c["land"] for c in t.own["battlefield"]) == 5
            assert all(_key(c) not in t.options for c in t.own["hand"] if c["land"])
        elif case == "Lost Witness":
            assert t.own["libraryCount"] == library + 3 and t.own["handCount"] == cards
        elif case == "Market Melee":
            assert t.opp["battlefield"][0]["damage"] == 1
            _next(t, turn+1)
            assert t.opp["battlefield"][0]["damage"] == 1
        elif case == "Pilfered Proof":
            _next(t, turn+1)
            t.use("hand", helper)
            _stack(t, helper, "spell")
            _wait(t, lambda: t.request["kind"] == "OrderAbilities")
            assert {v["ability"]["source"]["name"] for v in t.request["options"]
                    if v["id"].startswith("order:")} == {name, helper}
            _settle(t)
            assert _field(t, helper)["counters"] == [dict(kind="P1P1", label="+1/+1", count=1)]
        elif case == "Ransacked Lab":
            _next(t, turn+1)
            initial = t.own["handCount"]
            _cast(t, helper)
            assert _taps(t) == 2 and t.own["handCount"] == initial+1
        elif case == "Shattered Pact":
            assert t.own["libraryCount"] == library-1 and t.own["handCount"] == cards
        elif case == "Shifting Visage":
            _wait(t, lambda: t.view["turn"] == 2*turn+1 and t.view["stackCount"])
            _stack(t, name, "trigger", "刺探")
            _wait(t, lambda: t.request["kind"] == "Surveil")
            assert t.request["seat"] == 1
            library = t.own["libraryCount"]
            grave = len(t.own["graveyard"])
            t.choose(next(k for k in t.options if k.startswith("scry-bottom:")))
            _settle(t)
            assert len(t.own["graveyard"]) == grave + 1
            assert t.own["libraryCount"] == library - 1
        elif case == "Trampled Garden":
            assert _field(t, helper)["power"] == 3 and _field(t, helper)["toughness"] == 3
        elif case == "Uneaten Feast":
            initial = t.own["life"]
            _cast(t, helper)
            assert t.own["life"] == initial + 1
        else:
            raise AssertionError(name)


def check(name, row, spec):
    assert name == row["name"] and (row["seq"], row["lane"]) == (spec["fixture"], spec["lane"])
    assert KEYS[name] in row["printings"]
    if row["group"] == "case":
        return _cases(name, row)
    if row["group"] == "prototype":
        return _prototypes(name, row)
    if row["group"] in ("class", "leveler"):
        return _upgrades(name, row)
    raise AssertionError(row["group"])



def main():
    for check in (wizard, brimstone, treespeaker, echo, prototype, falcon, steel_seraph, druid, skeleton, hunter):
        check()
        print("PASS", check.__name__, flush=True)


if __name__ == "__main__":
    main()

