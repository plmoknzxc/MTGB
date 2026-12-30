"""Multiplayer opening concessions must never return priority to a departed seat."""
from itertools import permutations

from review_smoke import deck, table


SEATS = (1, 2, 3, 4)


def opening(first, bots=()):
    return table([deck({"10E/380": 60})] * 4, formatId="commander", startingLife=40,
                 firstPlayerSeat=first, aiSeats=list(bots), options=dict(skipDeckCheck=True))


def leave(t, seat):
    t.send(dict(type="concede", seat=seat))


def live_prompt(t, lost):
    assert t.seat in SEATS and t.seat not in lost, (t.seat, t.request.get("kind"), lost)
    for view in t.views:
        assert view["turnSeat"] not in lost and view["firstPlayerSeat"] not in lost, (view["turnSeat"], lost)
        for p in view["players"]:
            assert bool(p.get("eliminated")) == (p["seat"] in lost)
            if p["seat"] in lost:
                assert p["handCount"] == 0 and not p["hand"]


def pair(first, exits):
    order = SEATS[first - 1:] + SEATS[:first - 1]
    with opening(first) as t:
        lost = set()
        for seat in exits:
            assert t.request["kind"] == "InputMulligan"
            leave(t, seat)
            lost.add(seat)
            live_prompt(t, lost)
            assert t.seat == next(i for i in order if i not in lost), (first, exits, t.seat)
        a, b = (i for i in order if i not in lost)
        assert t.seat == a
        t.choose("keep")
        assert t.seat == b and t.request["kind"] == "InputMulligan"
        t.choose("keep")
        live_prompt(t, lost)
        assert t.view["turnSeat"] == t.view["firstPlayerSeat"] == a
        t.main(1, a)
        live_prompt(t, lost)
        t.main(2, b)
        assert t.view["turnSeat"] == b
        leave(t, b)
        assert t.frame["type"] == "ended" and t.frame["winnerSeat"] == a


def declared():
    with opening(1) as t:
        t.choose("again")
        t.choose("again")
        leave(t, 1)  # The pending redraw of the eliminated player must be removed.
        live_prompt(t, {1})
        assert t.seat == 3
        t.choose("keep")
        leave(t, 4)  # Last outstanding choice. Start the next round immediately.
        live_prompt(t, {1, 4})
        assert t.request["kind"] == "InputMulligan" and t.seat == 2
        assert t.player(2)["handCount"] == t.player(3)["handCount"] == 7
        t.choose("keep")
        t.main(1, 2)
        live_prompt(t, {1, 4})


def london():
    with opening(2) as t:
        for _ in range(8):
            t.choose("again")
        assert t.seat == 2
        t.choose("keep")
        assert t.request["kind"] == "InputLondonMulligan"
        card = next(k for k in t.options if k.startswith("card:"))
        t.choose(card)
        leave(t, 4)  # Someone else leaves while seat 2 is choosing the bottom card.
        live_prompt(t, {4})
        assert t.seat == 2 and t.request["kind"] == "InputLondonMulligan"
        assert any(o["id"] == card and o.get("selected") for o in t.request["options"])
        t.choose("ok")
        t.choose("keep")
        assert t.seat == 3 and t.request["kind"] == "InputLondonMulligan"
        leave(t, 3)
        live_prompt(t, {3, 4})
        assert t.seat == 1 and t.request["kind"] == "InputMulligan"
        t.choose("keep")
        own_card = next(k for k in t.options if k.startswith("card:"))
        t.choose(own_card)
        t.choose("ok")
        t.main(1, 2)
        live_prompt(t, {3, 4})
        assert t.player(1)["handCount"] == 6
        assert t.player(2)["handCount"] == 7  # Multiplayer draw step.


def ai_finish():
    # Reproduces the real authority failure: seat two starts, seat one quits
    # out of order, then seat two quits. The remaining seats are bots.
    with opening(2, (3, 4)) as t:
        leave(t, 1)
        assert t.seat == 2
        leave(t, 2)
        assert t.frame["type"] == "ended" and t.frame["winnerSeat"] in (3, 4), t.request.get("kind")


def leylines():
    # Optional start-of-game permanents are chosen after simultaneous keeps.
    with table([deck({"M11/21": 60})] * 4, formatId="commander", startingLife=40,
               firstPlayerSeat=1, options=dict(skipDeckCheck=True)) as t:
        for seat in SEATS:
            assert t.seat == seat
            t.choose("keep")
        assert t.request["kind"] == "InputSelectCardsFromList" and t.seat == 1
        card = next(k for k in t.options if k.startswith("card:"))
        t.choose(card)
        assert any(o["id"] == card and o.get("selected") for o in t.request["options"])
        leave(t, 3)
        live_prompt(t, {3})
        assert t.seat == 1
        assert any(o["id"] == card and o.get("selected") for o in t.request["options"])
        t.choose("ok")
        assert t.seat == 2
        leave(t, 2)
        live_prompt(t, {2, 3})
        assert t.seat == 4 and t.request["kind"] == "InputSelectCardsFromList"
        t.choose("ok")
        t.main(1, 1)
        assert t.player(1)["handCount"] == 7
        assert [c["printingKey"] for c in t.player(1)["battlefield"]] == ["M11/21"]
        t.main(2, 4)


def powder():
    with table([deck({"DST/138": 60})] * 4, formatId="commander", startingLife=40,
               firstPlayerSeat=1, options=dict(skipDeckCheck=True)) as t:
        assert t.request["kind"] == "InputConfirm"
        t.choose("no")
        leave(t, 4)
        live_prompt(t, {4})
        assert t.request["kind"] == "InputMulligan" and t.seat == 1
        t.choose("keep")
        assert t.seat == 2
        leave(t, 2)
        live_prompt(t, {2, 4})
        assert t.seat == 3 and t.request["kind"] == "InputConfirm"
        t.choose("yes")
        assert t.player(3)["handCount"] == 7 and t.player(3)["libraryCount"] == 46
        t.choose("no")
        t.choose("keep")
        t.main(1, 1)
        t.main(2, 3)


def removal_after_bottom():
    with opening(1) as t:
        for _ in range(8):
            t.choose("again")
        for seat in SEATS:
            if seat == 2:
                leave(t, 1)
                live_prompt(t, {1})
            assert t.seat == seat and t.request["kind"] == "InputMulligan"
            t.choose("keep")
            t.choose(next(k for k in t.options if k.startswith("card:")))
            t.choose("ok")
        t.main(1, 2)
        live_prompt(t, {1})
        assert [t.player(i)["handCount"] for i in SEATS] == [0, 7, 6, 6]
        t.main(2, 3)


if __name__ == "__main__":
    for first in SEATS:
        for exits in permutations(SEATS, 2):
            pair(first, exits)
        print("PASS all 12 ordered departures with first seat", first, flush=True)
    declared()
    print("PASS simultaneous declarations", flush=True)
    london()
    print("PASS personal London selection and departure", flush=True)
    removal_after_bottom()
    print("PASS departure after committed bottom selection", flush=True)
    powder()
    print("PASS Serum Powder selection and redraw", flush=True)
    leylines()
    print("PASS optional opening permanents and departure", flush=True)
    ai_finish()
    print("PASS two remaining AI seats", flush=True)
