"""Old Fogey. Keep the three simultaneous upkeep triggers distinguishable."""
from delve_smoke import submit
from land_smoke import table
from static_smoke import main, permanent

def check(name, spec):
    for accept in [True, False]:
        with table({name:12,"Forest":48},1) as t:
            for turn in (1,3):
                main(t,turn)
                t.use("hand","Forest")
            main(t,5)
            t.use("hand","Forest")
            t.use("hand",name)
            main(t,7)
            assert not any(c["name"]==name for c in t.own["battlefield"])
            t.forward(lambda: t.request["kind"]=="OrderAbilities")
            abilities = [o["ability"] for o in t.request["options"] if "ability" in o]
            labels=spec["triggerTexts"]
            assert sorted(a["description"] for a in abilities)==sorted(labels[k] for k in ("ECHO","CUMULATIVE_UPKEEP","FADING"))
            submit(t,[a["id"] for a in reversed(abilities)])
            paid=[]
            for _ in range(2):
                t.forward(lambda:t.request["kind"]=="InputConfirm" or any(c["name"]==name for c in t.own["graveyardCards"]))
                if t.request["kind"]!="InputConfirm":
                    break
                msg=t.request["message"]
                assert "回响" in msg or "累积维持" in msg
                paid.append("回响" in msg)
                t.choose("yes" if accept else "no")
            main(t,9)
            if accept:
                assert sorted(paid)==[False,True]
                assert {c["kind"]:c["count"] for c in permanent(t.own,name)["counters"]}=={"FADE":2,"AGE":1}
            else:
                assert any(c["name"]==name for c in t.own["graveyardCards"])
