"""103.8 regression. Check the phase and triggers, not only the resulting hand size."""
from commander_smoke import registered, game, PLAINS, DOG
from expedition_traits_smoke import setup, key


def first_main(t, seat):
    seen=[]
    def main():
        seen.append(t.view.get("phase"))
        return t.seat==seat and t.view["phase"]=="MAIN1"
    t.advance(main)
    return "DRAW" in seen


def tables():
    everyone=registered({PLAINS:99},DOG)
    for first in [1,2]:
        with game([everyone]*2,first=first) as t:
            assert not first_main(t,first)
            assert t.player(first)["handCount"]==7
            t.main(2,3-first)
            assert t.player(3-first)["handCount"]==8
    with game([everyone]*4,first=3) as t:
        assert first_main(t,3)
        assert t.player(3)["handCount"]==8
    schemes=["OARC/8\u2605","DSC/353","OE01/16\u2605","OARC/2\u2605","OARC/1\u2605",
             "OARC/3\u2605","OE01/1\u2605","OE01/2\u2605","DSC/328","OE01/3\u2605"]*2
    with game([everyone,dict(everyone,schemes=schemes),everyone,everyone],first=2) as t:
        assert t.view["archenemySeat"]==2
        t.advance(lambda:t.view["phase"]=="DRAW")
        assert t.view["turn"]==1 and t.player(2)["handCount"]==8


def street_smart():
    for draw in (True,False):
        with setup("npc_henzie_street_smart") as t:
            assert not first_main(t,1)
            t.advance(lambda:t.request["kind"]=="InputConfirm")
            assert t.view["turn"]==3 and t.view["phase"]=="DRAW"
            t.choose("yes" if draw else "no")
            t.main(3,1)
            assert t.player(1)["handCount"]==8+int(draw)
            t.play(PLAINS)
            t.main(3,1)
            assert (key(t.player(1)["commanders"][0]) in t.options)!=draw


if __name__=="__main__":
    tables()
    street_smart()
    print("PASS draw step: both duel seats, four players, archenemy, skip and optional draw cost")
