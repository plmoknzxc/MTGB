"""Extra blockers must survive selection, undo and submission on both public views."""
from land_smoke import table
from single166_checks import held, play, LAND
from static_smoke import permanent
from pairs167_checks import drive
from pipeline_smoke import pay


def check(name, capacity):
    with table({name: 14, LAND: 46}, 1, life=100, opponent={"Memnite": 60}) as t:
        def quiet():
            return t.request["kind"]=="InputPassPriority" and not t.view["stackCount"]

        for turn in range(1, 32):
            drive(t, lambda: quiet() and t.view["phase"]=="MAIN1" and t.view["turn"]==turn)
            if turn % 2 == 0:
                if turn == 2:
                    for _ in range(3):
                        play(t, 2, "Memnite")
                        drive(t, quiet)
                continue
            if held(t,1,LAND):
                play(t,1,LAND)
            if len(t.own["battlefield"])>=5 and held(t,1,name):
                pay(t, "GGGGW")
                play(t,1,name)
                if t.request["kind"]=="dialog":
                    t.choose(next(o["id"] for o in t.request["options"]
                                  if o.get("castingFace",{}).get("name")==name))
                drive(t,quiet)
                break
        else:
            raise AssertionError("blocker not drawn")

        blocker = permanent(t.own,name)["id"]
        drive(t,lambda: t.seat==2 and t.request["kind"]=="InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        drive(t,lambda: t.request["kind"]=="InputBlock")
        ids=[c["id"] for c in t.opp["battlefield"] if c["attacking"]]
        assert len(ids)==3
        def assign(a):
            t.choose(f"block:{blocker}:{a}")
            options=[o["id"] for o in t.request["options"]]
            assert len(options)==len(set(options))
            return permanent(t.own,name)["blockedAttackerIds"]

        a,b,c=ids
        assert assign(a)==[a]
        assert assign(b)==[a,b]
        assert assign(c)==([a,c] if capacity==2 else ids)
        t.choose(f"block-remove:{blocker}")
        assert permanent(t.own,name)["blockedAttackerIds"]==ids[:capacity-1]
        assert assign(ids[capacity-1])==ids[:capacity]
        assert assign(a)==ids[1:capacity]
        assert assign(a)==ids[1:capacity]+[a]
        t.choose("ok")
        for view in t.frame["views"]:
            assert set(permanent(view["players"][0],name)["blockedAttackerIds"])==set(ids[:capacity])
        print(name,capacity,"OK")


if __name__=="__main__":
    check("Knight of Sorrows",2)
    check("Ironfist Crusher",3)
