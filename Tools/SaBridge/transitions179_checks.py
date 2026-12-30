"""Verify choices from both seats, including replaying a spell from exile and retargeting copies."""
from single166_checks import LAND, advance, held, permanent, play, seen, table, target


def replay_transition(name, spec, colors, ev, who, effect, *, decline=False):
    from pipeline_smoke import pay
    ally = "Phyrexian Walker"
    helpers = set()
    if ev == "storm" or who == "h" or ev in ("prevent", "sacrifice") or effect == "bounce" and ev == "opt":
        helpers.add(ally)
    if ev == "opt" and effect != "bounce" or ev == "leaveyard":
        helpers.add("Holy Day")
    if ev == "leaveyard":
        helpers.add("Purify the Grave")
    if ev == "lands" and who == "leave":
        helpers.add("Vindicate")
    if effect == "fetch":
        helpers.add("Forest")
    pool = {name: 10, LAND: 50-10*len(helpers), **dict.fromkeys(sorted(helpers), 10)}
    enemy = "Forest" if who == "l" else "Memnite"
    with table(pool, 1, life=150, opponent={enemy: 60}) as t:
        def quiet():
            return t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]

        def at(turn):
            return (quiet() and t.view["phase"] == "MAIN1" and t.seat == (1 if turn % 2 else 2)
                    and t.view["turn"] == turn)

        def on_stack(kind):
            return any(x["kind"] == kind and x["source"]["name"] == name for x in t.view["stackItems"])

        prepared = False
        for turn in range(1, 61):
            advance(t, name, lambda: at(turn))
            if not turn % 2:
                if turn in (2, 4):
                    play(t, 2, enemy)
                    advance(t, name, quiet)
                continue
            if held(t, 1, LAND):
                play(t, 1, LAND)
            if "Holy Day" in helpers and not prepared and held(t, 1, "Holy Day") and t.own["battlefield"]:
                pay(t, "W")
                play(t, 1, "Holy Day")
                advance(t, name, quiet)
                prepared = True
                continue
            if (turn >= 5 and len(t.own["battlefield"]) >= (max(4, len(colors)) if who == "leave" else len(colors))
                    and ("Holy Day" not in helpers or prepared)
                    and all(held(t, 1, n) for n in (helpers - {"Holy Day", "Forest"}) | {name})):
                break
        else:
            raise AssertionError("missing fixture")
        if ally in helpers:
            play(t, 1, ally)
            advance(t, name, quiet)
        foe, other = [target(c) for c in t.opp["battlefield"]]
        goal = {"b": "player:2", "x": foe, "l": foe}.get(who)
        if who == "h":
            goal = target(permanent(t.own, ally))
        pay(t, colors)
        before, opponent = t.own, t.opp
        play(t, 1, name)
        if effect == "cycle" and "choice:0" in t.options:
            t.choose("choice:0")
        if goal and t.request["kind"] == "InputSelectTargets":
            t.choose(goal)
        if ev == "sacrifice":
            assert t.request["kind"] == "InputSelectCardsFromList"
            t.choose(target(permanent(t.own, ally)))
            t.choose("ok")
            assert ally in t.own["graveyard"]
        seen(t, name, "spell")
        if ev == "storm":
            seen(t, name, "trigger")
            if goal:
                advance(t, name, lambda: t.request["kind"] == "InputSelectTargets")
                assert goal in t.options
                t.choose(other if who in ("x", "l") else goal)
            if effect == "fetch":
                for _ in range(2):
                    advance(t, name, lambda: t.request["kind"] == "InputSelectCardsFromList")
                    t.choose(next(k for k in t.options if k.startswith("card:")))
                    t.choose("ok")
            advance(t, name, quiet)
            if effect.startswith("tk"):
                assert sum(c["name"] == spec["tokenName"] for c in t.own["battlefield"]) == 2*int(effect[2])
            if effect == "gain":
                assert t.own["life"] == before["life"]+6
            if effect in ("burn", "drain"):
                assert opponent["life"]-t.opp["life"] == (2 if effect == "burn" else 4)
            if effect == "mill":
                assert opponent["libraryCount"]-t.opp["libraryCount"] == 6
            if effect in ("destroy", "bounce"):
                assert not t.opp["battlefield"]
            return
        if ev == "rebound":
            advance(t, name, lambda: t.request["kind"] == "InputConfirm" and "反弹" in t.request["message"])
            assert t.view["turn"] == turn+2 and t.seat == 1 and "no" in t.options
            if decline:
                t.choose("no")
                advance(t, name, lambda: at(turn+4))
                assert name not in t.own["graveyard"]
                assert not on_stack("spell")
                return
            t.choose("yes")
            if goal and t.request["kind"] == "InputSelectTargets":
                t.choose(other if who == "x" else target(permanent(t.own, ally)) if who == "h" else goal)
            seen(t, name, "spell")
            advance(t, name, quiet)
            assert name in t.own["graveyard"]
            if effect == "burn":
                assert opponent["life"]-t.opp["life"] == 4
            if effect == "bounce":
                assert not t.opp["battlefield"]
            return
        if ev == "opt":
            advance(t, name, lambda: t.request["kind"] == "InputSelectTargets")
            assert "ok" in t.options and foe not in t.options
            if decline:
                t.choose("ok")
                advance(t, name, quiet)
                if effect == "bounce":
                    assert permanent(t.own, ally)
                else:
                    assert "Holy Day" in t.own["graveyard"]
                return
            t.choose(target(permanent(t.own, ally)) if effect == "bounce" else
                     target(next(c for c in t.own["graveyardCards"] if c["name"] == "Holy Day")))
            seen(t, name, "trigger")
            advance(t, name, quiet)
            assert held(t, 1, ally) if effect == "bounce" else "Holy Day" not in t.own["graveyard"]
            return
        if ev == "hand":
            advance(t, name, lambda: t.request["kind"] == "InputSelectCardsFromList")
            assert t.seat == 2 and "ok" not in t.options
            t.choose(next(k for k in t.options if k.startswith("card:")))
            t.choose("ok")
            advance(t, name, quiet)
            assert t.opp["libraryCount"] == opponent["libraryCount"] + int(effect != "exile")
            return
        if ev == "lands":
            advance(t, name, lambda: t.request["kind"] == "InputSelectCardsFromList")
            ids = [target(c) for c in before["battlefield"]]
            assert all(k in t.options for k in ids)
            for k in ids[:2 if effect == "upto" else 1]:
                t.choose(k)
            t.choose("ok")
            advance(t, name, quiet)
            if who == "leave":
                advance(t, name, lambda: at(turn+2))
                pay(t, "WBG")
                play(t, 1, "Vindicate")
                t.choose(target(permanent(t.own, name)))
                advance(t, name, quiet)
                assert len(t.own["battlefield"]) == len(ids)
            return
        advance(t, name, quiet)
        if ev == "leaveyard":
            advance(t, name, lambda: at(turn+2))
            pay(t, "W")
            play(t, 1, "Purify the Grave")
            if t.request["kind"] == "InputSelectTargets":
                t.choose(target(next(c for c in t.own["graveyardCards"] if c["name"] == "Holy Day")))
            advance(t, name, lambda: on_stack("trigger"))
            seen(t, name, "trigger")
            if effect == "scry1":
                advance(t, name, lambda: t.request["kind"] == "Scry")
                t.choose(next(k for k in t.options if k.startswith("scry-top:")))
            advance(t, name, quiet)
        elif ev == "prevent":
            assert permanent(t.own, name)
        elif ev in ("sacrifice", "drain"):
            assert opponent["life"]-t.opp["life"] == (2 if ev == "sacrifice" else 3)
        elif ev == "sweep":
            assert len(t.opp["battlefield"]) == int(who == "l")
        else:
            raise AssertionError(ev)
