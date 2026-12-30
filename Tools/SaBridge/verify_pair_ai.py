"""Run with MTGB_SA_WORKER set to the candidate executable after build."""
from land_smoke import table

def check_pair_ai():
    for seat in (1,2):
        for name in ("Bridgeworks Battle","Khalni Ambush","Stump Stomp"):
            with table({"Memnite":60},seat,opponent={name:18,"Memnite":15,"Forest":27},ai=True,life=40) as t:
                t.use("hand","Memnite")
                t.forward(lambda:any(it['source']['name']==name for it in t.view["stackItems"]))
                for view in t.frame['views']:
                    item,=view["stackItems"]
                    assert item["source"]["name"]==name
                    assert len(item["targets"])==2
                    assert [x["ownerSeat"] for x in item["targets"]]==[3-seat,seat]
                    assert item["targets"][1]["id"]==t.own["battlefield"][0]["id"]
                t.forward(lambda:not t.view["stackItems"])
                assert not t.own['battlefield'] and name in t.opp['graveyard']
                print(seat,name,"PASS")


if __name__ == "__main__":
    check_pair_ai()
