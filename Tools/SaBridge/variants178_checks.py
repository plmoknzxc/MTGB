"""Exercise normal and alternate casts through the same requests clients receive."""
from single166_checks import LAND, advance, held, permanent, play, seen, table, target


def timing(name, colors, ev, who):
    from pipeline_smoke import pay
    ally = "Phyrexian Walker"
    with table({name: 14, LAND: 32, ally: 14}, 1, life=150, opponent={"Memnite": 60}) as t:
        def quiet():
            return t.request["kind"] == "InputPassPriority" and not t.view["stackCount"] and t.seat == 1
        for turn in range(1, 34, 2):
            advance(t, name, lambda: quiet() and t.view["turn"] == turn and t.view["phase"] == "MAIN1")
            if held(t, 1, LAND):
                play(t, 1, LAND)
            if held(t, 1, name) and held(t, 1, ally) and len(t.own["battlefield"]) >= len(colors):
                play(t, 1, ally)
                advance(t, name, quiet)
                break
        else:
            raise AssertionError("fixture")
        card = permanent(t.own, ally)
        advance(t, name, lambda: t.view["turn"] == turn+1 and t.seat == 2 and t.request["kind"]=="InputPassPriority" and t.view["phase"]=="MAIN1")
        play(t, 2, "Memnite")
        advance(t, name, quiet)
        if ev == "combatspell":
            advance(t, name, lambda: t.seat == 1 and t.request["kind"] == "InputAttack")
            t.choose(f"attack:{card['id']}:player:2")
            t.choose("ok")
            advance(t, name, lambda: t.request["kind"] == "InputBlock")
            t.choose(f"block:{permanent(t.opp,'Memnite')['id']}:{card['id']}")
            t.choose("ok")
            advance(t, name, quiet)
        pay(t, colors)
        play(t, 1, name)
        if who == "h":
            t.choose(target(card))
        seen(t, name, "spell")
        advance(t, name, quiet)
        if ev == "flash":
            assert permanent(t.own, name)
            advance(t, name, lambda: quiet() and t.view["turn"] == turn+2)
            assert name in t.own["graveyard"]


def check_cancel(t, reopen):
    """Reject bogus input, then back out before paying or putting a spell on the stack."""
    def snapshot():
        return (t.own["hand"], t.own["graveyardCards"], t.own["manaPool"], t.own["life"],
                t.opp["battlefield"], t.view["stackCount"])
    before = snapshot()
    t.choose("choice:999", reject=True)
    t.choose("cancel")
    assert snapshot() == before
    reopen()


def variant(name, spec, colors, ev, who, effects):
    from pipeline_smoke import pay
    enemy = {"fly": "Ornithopter", "artifact": "Bone Saw", "ench": "Glorious Anthem"}.get(who, "Memnite")
    # For an enchantment target use our own permanent, paid for one turn earlier.
    pool = {name: 10, LAND: 50}
    if who == "ench":
        pool.update({enemy: 10, LAND: 40})
    with table(pool, 1, life=150, opponent={"Memnite" if who == "ench" else enemy: 60}) as t:
        def quiet():
            return t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]

        def main(turn):
            return quiet() and t.view["phase"] == "MAIN1" and t.seat == (1 if turn % 2 else 2) and t.view["turn"] == turn

        recast = ev in ("retrace", "jump")
        prep = who == "ench"
        for turn in range(1, 65):
            advance(t, name, lambda: main(turn))
            if turn == 2 and who != "ench":
                play(t, 2, enemy)
                advance(t, name, quiet)
            if not turn % 2:
                continue
            if held(t, 1, LAND):
                play(t, 1, LAND)
            lands = sum(c["name"] == LAND for c in t.own["battlefield"])
            if prep:
                if lands >= 3 and held(t, 1, enemy):
                    pay(t, "WWG")
                    play(t, 1, enemy)
                    advance(t, name, quiet)
                    prep = False
                continue
            if turn >= 3 and held(t, 1, name) and lands >= len(colors) + 3 * (ev == "buy") and (not recast or held(t, 1, LAND)):
                break
        else:
            raise AssertionError("fixture")
        for grave in range(1 + int(recast)):
            if grave:
                turn += 2
                advance(t, name, lambda: main(turn))
            pay(t, list(colors) + ["G"] * (3 if ev == "buy" else 0))
            board = t.own if who == "ench" else t.opp
            goal = None if who == "s" else "player:2" if who == "b" else target(permanent(board, enemy))
            before = [t.own, t.opp]
            def begin():
                if grave:
                    t.choose(target(next(c for c in t.own["graveyardCards"] if c["name"] == name)))
                else:
                    play(t, 1, name)
            begin()
            if ev.startswith("mode") or ev == "buy":
                assert t.request["kind"] == "dialog", t.request["kind"]
                check_cancel(t, begin)
                t.choose("choice:0" if ev == "mode0" else "choice:1")
            if goal:
                assert t.request["kind"] == "InputSelectTargets", t.request["kind"]
                t.choose(goal)
            if grave:
                assert t.request["kind"] == "InputSelectCardsFromList", t.request["kind"]
                def reopen():
                    begin()
                    if goal:
                        t.choose(goal)
                check_cancel(t, reopen)
                opts = [o for o in t.request["options"] if o.get("card")]
                if ev == "retrace":
                    assert opts and all(o["card"]["name"] == LAND for o in opts)
                t.choose(next(o["id"] for o in opts if o["card"]["name"] == LAND))
                if t.request["kind"] == "InputSelectCardsFromList":
                    t.choose("ok")
                assert t.own["graveyard"].count(LAND) == before[0]["graveyard"].count(LAND) + 1
            seen(t, name, "spell")
            advance(t, name, quiet)
            assert t.own["graveyard"].count(name) == int(ev != "buy" and not (grave and ev == "jump"))
            assert sum(c["name"] == name for c in t.own["exileCards"]) == int(grave and ev == "jump")
            if ev == "buy":
                assert held(t, 1, name)
            for effect in effects:
                if effect.startswith("tk"):
                    assert sum(c["name"] == spec["tokenName"] for c in t.own["battlefield"]) == (grave + 1) * int(effect[2])
                elif effect in ("destroy", "bounce") or effect.startswith("dmg"):
                    assert all(target(c) != goal for c in (t.own if who == "ench" else t.opp)["battlefield"])
                elif effect == "tap":
                    assert permanent(t.opp, enemy)["tapped"]
                elif effect.startswith("loseB"):
                    assert t.opp["life"] == before[1]["life"] - int(effect[5:])
                elif effect.startswith("drawB") or effect.startswith("dropB"):
                    assert t.opp["handCount"] == before[1]["handCount"] + (1 if effect.startswith("draw") else -1)
