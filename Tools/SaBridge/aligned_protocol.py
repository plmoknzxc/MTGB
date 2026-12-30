"""Exercise real two-seat casts, stack identities and public zones for aligned printings."""
import re
from dawn_response import _setup
from delta_spell_protocol import LAND, KEYS, table, pay, mana_colors
from static_smoke import main
from wave_protocol import _advance, _resolve


def _public(t, name, row, stack=None):
    key = KEYS[name]
    hand = t.use("hand", name)
    assert hand["printingKey"] == key and re.search("[一-鿿]", hand["currentRules"]), name
    land = row["kind"] == "land"
    seen = False
    for _ in range(160):
        if any(i["kind"] == "spell" and i["source"]["printingKey"] == key
               for i in t.view["stackItems"]):
            assert not land
            for view in t.frame["views"]:
                spell, = [s for s in view["stackItems"]
                          if s["kind"] == "spell" and s["source"]["printingKey"] == key]
                assert spell["source"]["name"] == name and spell["castFrom"] == "Hand", spell
                if stack is not None:
                    assert any(x.get("stackId") == stack for x in spell["targets"])
            seen = True
        if (seen or land) and not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
            zone = "graveyardCards" if row["kind"] == "spell" else "battlefield"
            for view in t.frame["views"]:
                cards = [c for c in view["players"][0][zone] if c["printingKey"] == key]
                assert any(c["name"] == name for c in cards), (name, zone)
                if zone == "battlefield":
                    assert re.search("[一-鿿]", cards[0]["currentRules"]), name
            return
        if stack is not None and not seen and f"stack:{stack}" in t.options:
            t.choose(f"stack:{stack}")
        elif "choice:0" in t.options and "cancel" in t.options and not seen:
            if name == "Hela, Mistress of Darkness":
                assert "choice:1" not in t.options, t.options
            t.choose("choice:0")
        else:
            _advance(t)
    raise AssertionError((name, t.request.get("kind"), t.options))


def check(name, row, spec):
    assert (name, row["seq"], row["lane"]) == (row["name"], spec["fixture"], spec["lane"])
    assert KEYS[name] in row["printings"]
    _activations(row)
    if name == "Temur Elevator":
        with table({name: 60}, 1, life=55) as t:
            for count in range(1, 11):
                main(t, 2 * count - 1)
                _public(t, name, row)
                if count < 9:
                    continue
                before = t.own["life"]
                t.use("battlefield", name)
                modes = {k: v for k, v in t.options.items() if k.startswith("choice:")}
                assert len(modes) == 3, modes
                assert all("伤害" not in v and "支付" not in v for v in modes.values())
                assert all(("失去1点生命" in v) == (count == 9) for v in modes.values())
                t.choose(next(k for k, v in modes.items() if "{G}" in v))
                for view in t.frame["views"]:
                    owner = view["players"][0]
                    assert owner["life"] == before - int(count == 9)
                    assert owner["manaPool"][4] == 1
        return
    if name == "Bind":
        with table({name: 12, LAND: 48}, 1, life=55, opponent={"Island": 36, "Prodigal Sorcerer": 24}) as t:
            target = _setup(t, 14324, "GG", "Prodigal Sorcerer", "Island", 3)
            pay(t, "GG")
            life, library = t.own["life"], t.own["libraryCount"]
            _public(t, name, row, target)
            assert (t.own["life"], t.own["libraryCount"]) == (life, library - 1)
        return
    if name == "Hela, Mistress of Darkness":
        _vengeance(row)
    if name == "Value Town":
        _adventure(row)
    helper = name in {"Where We're Going . . .", "Common Black Removal"}
    pool = {name: 12, "Memnite": 12, LAND: 36} if helper else {name: 12, LAND: 48}
    with table(pool, 1, life=55) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        if row["kind"] != "land":
            colors = mana_colors(card, 0)
            for turn in range(max(len(colors), int(name == "Indicate"))):
                main(t, 2 * turn + 1)
                t.use("hand", LAND)
            if helper:
                _resolve(t, "Memnite", t.use("hand", "Memnite"))
            pay(t, colors)
        before = t.own["libraryCount"]
        _public(t, name, row)
        if name == "Where We're Going . . .":
            assert before == t.own["libraryCount"] + 1
            assert any(c["name"] == "Memnite" and "FLYING" in c["keywords"] for c in t.own["battlefield"])
        if name == "Common Black Removal":
            assert "Memnite" in t.own["graveyard"]


def _side_stack(t, row, zone, cost):
    for view in t.frame["views"]:
        spell, = view["stackItems"]
        source = spell["source"]
        assert spell["kind"] == "spell" and spell["castFrom"] == zone, spell
        assert source["name"] == row["faces"][1] and source["printingKey"] == KEYS[row["name"]], source
        assert spell["description"] == row["names"][1], spell
        assert source["manaCost"] == cost and "Sorcery" in source["currentType"], source
        assert re.search("[一-鿿]", source["currentRules"]), source
        assert not source["creature"] and not source["land"]


def _vengeance(row):
    name = row["name"]
    for mode in (0, 1):
        with table({name: 12, LAND: 48}, 1, life=55) as t:
            # Skip a land drop so cleanup requires a discard.
            main(t, 3)
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
            t.use("hand", name)
            if "ok" in t.options:
                t.choose("ok")
            for turn in (5, 7, 9):
                main(t, turn)
                t.use("hand", LAND)
            assert t.own["graveyard"] == [name]
            pay(t, "GBB")
            before = t.own
            t.use("graveyardCards", name)
            assert "手上" in t.options["choice:0"] and "坟墓场" in t.options["choice:1"], t.options
            face = t.request["sourceCard"]
            assert face["zone"] == "Graveyard" and face["name"] == row["faces"][1], face
            assert face["printingKey"] == KEYS[name] and "复仇" in face["currentRules"]
            t.choose("choice:" + str(mode))
            t.choose("ok")
            _side_stack(t, row, "Graveyard", "{1}{B}{B}")
            t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
            assert "从你的牌库中搜寻" in t.request["message"], t.request["message"]
            t.choose(next(k for k, v in t.options.items() if v == "魔力聚流"))
            t.forward(lambda: t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])
            assert len(t.own["hand"]) == len(before["hand"]) + 1 - mode
            for view in t.frame["views"]:
                me = view["players"][0]
                assert me["libraryCount"] == before["libraryCount"] - 1
                assert me["life"] == before["life"] - 3
                assert me["graveyard"] == [LAND] * mode
                exiled, = me["exileCards"]
                assert exiled["name"] == name and exiled["printingKey"] == KEYS[name]
                assert "card:" + str(exiled["id"]) not in t.options


def _adventure(row):
    name = row["name"]
    with table({name: 12, LAND: 48}, 1, life=55) as t:
        for turn in range(1, 12, 2):
            main(t, turn)
            t.use("hand", LAND)
        pay(t, "GGGGUR")
        before = t.own["libraryCount"], t.opp["life"]
        t.use("hand", name)
        assert "choice:0" not in t.options and t.options["choice:1"] == row["names"][1], t.options
        t.choose("choice:1")
        _side_stack(t, row, "Hand", "{4}{U}{R}")
        t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
        assert before == (t.own["libraryCount"] + 2, t.opp["life"] + 2)
        main(t, 13)
        t.use("exileCards", name)
        for view in t.frame["views"]:
            owner = view["players"][0]
            assert not owner["exileCards"]
            land, = [c for c in owner["battlefield"] if c["printingKey"] == KEYS[name]]
            assert land["tapped"] and land["name"] == name


def _activations(row):
    name = row["name"]
    index = row["aligned"]
    if index == 223:
        with table({name: 12, LAND: 48}, 1, life=55) as t:
            for turn in range(1, 16, 2):
                main(t, turn)
                t.use("hand", LAND)
            main(t, 17)
            _public(t, name, row)
            pay(t, "G" * 8)
            for level in range(8):
                t.use("battlefield", name)
                assert "在此地" in t.options["choice:0"], t.options
                assert all("占卜" not in text for text in t.options.values())
                mana = [text for text in t.options.values() if "{C}" in text]
                assert len(set(mana)) == (1 if not level else 2), mana
                t.choose("choice:0")
                t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
            t.use("battlefield", name)
            assert sum("占卜1" in text for text in t.options.values()) == 4, t.options
            chosen, = [k for k, text in t.options.items() if "占卜1" in text and "{G}" in text]
            t.choose(chosen)
            assert t.request["kind"] != "InputPassPriority"
            for _ in range(8):
                if t.request["kind"] == "InputPassPriority":
                    break
                _advance(t)
            assert t.request["kind"] == "InputPassPriority" and t.own["manaPool"][4] == 1
        return
    if index not in {98, 107, 116, 211, 225, 234, 237}:
        return
    helper = index in (116, 234)
    pool = {name: 12, "Memnite": 12, LAND: 36} if helper else {name: 12, LAND: 48}
    fee = {98: "GGGG", 107: "U", 116: "GGGGB", 211: "G", 225: "GG", 234: "UUU", 237: ""}[index]
    with table(pool, 1, life=10 if index == 116 else 55) as t:
        for turn in range(len(fee)):
            main(t, 1 + 2 * turn)
            t.use("hand", LAND)
        if index in (116, 234):
            if index == 116:
                _resolve(t, "Memnite", t.use("hand", "Memnite"))
            pay(t, fee)
            _public(t, name, row)
        else:
            main(t, 1 + 2 * len(fee))
            _public(t, name, row)
        if index == 116:
            assert t.own["life"] == 2
            main(t, 11)
            pay(t, "GG")
            assert t.own["life"] == 0
            target = next(c for c in t.own["battlefield"] if c["name"] == "Memnite")
            t.use("battlefield", row["faces"][1])
            assert "+1" in t.options["choice:0"] and "-4" in t.options["choice:1"], t.options
            t.choose("choice:1")
            t.choose("card:" + str(target["id"]))
            t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
            assert "Memnite" in t.own["graveyard"]
            return
        if index == 234:
            t.use("hand", "Memnite")
            t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
            spell, = t.view["stackItems"]
            t.use("battlefield", name)
            assert "抓一张牌" in t.options["choice:0"] and "反击" in t.options["choice:1"], t.options
            t.choose("choice:1")
            t.choose("stack:" + str(spell["id"]))
            t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
            assert {"Memnite", name}.issubset(t.own["graveyard"]), t.own["graveyard"]
            return
        if index == 237:
            t.use("battlefield", name)
            assert "+1" in t.options["choice:0"] and "-1" in t.options["choice:1"], t.options
            assert "choice:2" not in t.options
            t.choose("choice:0")
            t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
            t.use("battlefield", name)
            assert t.own["manaPool"][4] == 1 and not t.view["stackCount"]
            return
        if index in (107, 225):
            main(t, 3 + 2 * len(fee))
        pay(t, fee)
        before = len(t.own["battlefield"]), t.opp["libraryCount"]
        t.use("battlefield", name)
        verb = {98: "探查", 107: "咒法", 211: "放逐", 225: "组构体"}[index]
        assert verb in t.options["choice:0"] and "choice:1" in t.options, t.options
        t.choose("cancel")
        t.use("battlefield", name)
        t.choose("choice:0")
        if index == 211:
            assert "player:1" not in t.options
            t.choose("player:2")
        t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
        for view in t.frame["views"]:
            owner, foe = view["players"]
            assert len(owner["battlefield"]) == before[0] + int(index != 211)
            assert foe["libraryCount"] == before[1] - int(index == 211)
            if index == 107:
                assert any(c["name"] == "Jace's Sentinel" for c in owner["battlefield"])
            if index == 211:
                assert len(foe["exileCards"]) == 1
