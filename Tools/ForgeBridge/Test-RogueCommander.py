"""Exercise the shipping campaign worker, its real match, rewards and a cold save reload."""
import argparse
import gzip
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
RUNTIME = ROOT / "ForgeRuntime"
ASSETS = RUNTIME / "assets"


def encounter(profile, lose_seat, prior, seed, play_to_defeat=False):
    config = dict(session="rogue-regression", formatId="none", seed=seed, startingLife=20,
                  firstPlayerSeat=0, aiSeats=[2], aiSeat=2, localPractice=True,
                  decks=[dict(name=n, main=[], sideboard=[]) for n in ("human", "opponent")])
    start = profile / "test-start.json"
    start.write_text(json.dumps(config), encoding="utf-8")
    modules = ("java.util", "java.lang", "java.time", "java.util.concurrent",
               "java.util.concurrent.atomic", "java.lang.reflect", "java.text")
    args = [RUNTIME / "jre/bin/java.exe", "-XX:ActiveProcessorCount=4", "-Djava.awt.headless=true",
            "-Dfile.encoding=UTF-8", "-Duser.home="+str(profile), "-Dmtgb.rogue.save="+str(profile),
            *["--add-opens=java.base/"+m+"=ALL-UNNAMED" for m in modules],
            "-cp", os.pathsep.join(map(str, (ASSETS/"res/rogue/campaign.jar", RUNTIME/"classes", RUNTIME/"lib/*"))),
            "mtgb.bridge.RogueCampaign", ASSETS, start]
    log = profile / "worker.log"
    messages = queue.Queue()
    pages = []
    map_rows = []
    conceded = False
    picked_reward = False
    inspected_map = False
    starting_cards = None
    revisit_roster = False
    first_roster = None
    route_tools_seen = set()
    before_removal = None
    checked_undo = False
    first_route = None
    lowest_life = 20
    last_turn = 0
    first_plane = None
    rolled_turns = set()
    die_cost_observed = False
    with log.open("w", encoding="utf-8") as stderr, subprocess.Popen(args, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=stderr, cwd=ASSETS, text=True, encoding="utf-8",
            env=dict(os.environ, APPDATA=str(profile), LOCALAPPDATA=str(profile))) as worker:
        def drain():
            for line in worker.stdout:
                messages.put(line)
            messages.put(None)
        threading.Thread(target=drain, daemon=True).start()

        def send(**args):
            worker.stdin.write(json.dumps(dict(session=config["session"], **args))+"\n")
            worker.stdin.flush()

        until = time.monotonic()+120
        try:
            while time.monotonic()<until:
                line = messages.get(timeout=45)
                if line is None:
                    raise AssertionError("Worker exited: "+log.read_text(encoding="utf8", errors="replace")[-2200:])
                m = json.loads(line)
                if m["type"] == "fatal":
                    raise AssertionError(log.read_text(encoding="utf8", errors="replace")[-2200:])
                if m["type"] == "rogue":
                    q = m["rogue"]
                    rows = q["rows"]
                    if q.get("layout") == "commanders":
                        roster = [r for r in rows if r.get("cardName")]
                        locked = [r["disabled"] for r in roster]
                        assert roster and locked == sorted(locked), "Locked commanders precede available ones"
                        assert all(r["detail"].strip() for r in roster if r["disabled"])
                        if first_roster is None:
                            first_roster = roster
                        else:
                            assert roster == first_roster, "Returning from a preview changed the commander roster"
                    if q["title"] == "埋伏！" and rows:
                        assert any(r["title"] == "迎战" and "随机时空" in r["detail"] for r in rows), rows
                    if q["title"] == "达成成就":
                        assert "Win a Rogue Commander run" not in q["body"], q["body"]
                    pages.append(q["title"])
                    assert len(pages)<130, pages[-9:]
                    available = [i for i, r in enumerate(rows) if not r["disabled"]]
                    ids = available[:q["min"]]
                    if q.get("layout")=="expeditionSetup" and starting_cards is None:
                        ids=[next(i for i,r in enumerate(rows) if r["title"]=="起始牌组")]
                    elif q.get("layout")=="expeditionSetup" and revisit_roster:
                        ids=[next(i for i,r in enumerate(rows) if r["title"]=="返回")]
                        revisit_roster=False
                    elif q.get("layout")=="startingDeck":
                        assert [rows[i]["control"]["kind"] for i in available]==["leave"]
                        assert all(r.get("typeLine") and "manaCost" in r for r in rows if r.get("cardName"))
                        assert any(r.get("manaCost")=="" for r in rows if r.get("cardName"))
                        assert any(r["control"]["kind"]=="commander" and r["cardName"] for r in rows)
                        starting_cards={r["control"]["key"]:r["control"]["count"] for r in rows if r["control"]["kind"]=="main"}
                        assert starting_cards
                        revisit_roster=True
                    elif q["title"].startswith("远征路线 · 第"):
                        row = int(q["title"].split("第 ")[1].split(" 层")[0])
                        map_rows.append(row)
                        assert q.get("layout")=="route" and q.get("map")
                        assert all(r["title"]!="查看路线" for r in rows)
                        assert any(n["available"] for n in q["map"])
                        assert any(n["neighbors"] for n in q["map"])
                        for n in q["map"]:
                            assert n["available"] == (n["choice"] >= 0)
                            assert all(0 <= neighbor < len(q["map"]) for neighbor in n["neighbors"])
                            if n["kind"]=="hidden":
                                assert not n["guardian"] and not n["planeArt"]
                            elif n["kind"] in ("NORMAL","ELITE","BOSS"):
                                assert n["guardian"]["cardName"] and n["guardian"]["title"] and n["planeArt"]
                        destination=next(n for n in q["map"] if n["available"])
                        assert rows[destination["choice"]]["title"]==destination["title"]
                        ids=[destination["choice"]]
                        if not inspected_map:
                            if first_route is None: first_route=q["map"]
                            assert q["map"]==first_route
                            tool=next((name for name in ("整理牌组","远征状态") if name not in route_tools_seen),None)
                            if tool:
                                ids=[next(i for i,r in enumerate(rows) if r["title"]==tool)]
                                route_tools_seen.add(tool)
                            else: inspected_map=True
                    elif q["title"]=="整理牌组" and not inspected_map:
                        assert q.get("layout")=="deckEdit"
                        main=[r for r in rows if r["control"]["kind"]=="main"]
                        assert main and any(r["control"]["kind"]=="land" for r in rows)
                        counts={r["control"]["key"]:r["control"]["count"] for r in main}
                        if starting_cards is not None:
                            assert counts==starting_cards, "Preset differs from the actual starting deck"
                        undo=next(i for i,r in enumerate(rows) if r["control"]["kind"]=="undo")
                        removable=next((r for r in main if r["control"]["cost"]==1 and not r["disabled"]),None)
                        if prior and not checked_undo and before_removal is None and removable:
                            before_removal=(counts,q["body"],removable["control"]["key"])
                            ids=[rows.index(removable)]
                        elif before_removal and not checked_undo:
                            old,_,key=before_removal
                            assert counts.get(key,0)==old[key]-1 and not rows[undo]["disabled"]
                            ids=[undo]
                            checked_undo=True
                        else:
                            if before_removal:
                                assert (counts,q["body"])==before_removal[:2]
                            ids=[next(i for i,r in enumerate(rows) if r["control"]["kind"]=="leave")]
                    elif q.get("layout")=="market":
                        assert q["gold"]>=0 and all(r["control"]["cost"]>=0 for r in rows)
                        affordable=next((i for i,r in enumerate(rows) if r["control"]["cost"]<=q["gold"]),None)
                        ids=[] if affordable is None else [affordable]
                    elif q.get("layout")=="chest":
                        assert q["min"]==0 and q["max"]<=1 and all(r["detail"] for r in rows)
                        ids=available[:1]
                    elif conceded and not picked_reward and q["max"]>0 and q["title"]=="选择卡牌奖励":
                        assert q.get("layout")=="cardRewards" and all(r["cardName"] for r in rows)
                        assert all(r.get("typeLine") and "manaCost" in r for r in rows)
                        ids = available[:1]
                        picked_reward = bool(ids)
                    send(type="rogue-choice", seq=q["seq"], selected=ids)
                elif m["type"] == "request" and not conceded:
                    req=m["request"]
                    board=m["views"][0]
                    last_turn=max(last_turn,board["turn"])
                    lowest_life=min(lowest_life,board["players"][0]["life"])
                    if play_to_defeat and board.get("planarCards"):
                        current_plane=board["planarCards"][0]["name"]
                        if first_plane is None:first_plane=current_plane
                        assert first_plane==current_plane, (first_plane,current_plane)
                        die_cost_observed |= board.get("planarDieCost",0)>0
                    if not play_to_defeat and board["turn"]>0 and board.get("phase") not in ("null",None):
                        assert len(board["players"])==2
                        assert any(p.get("life",0)>0 for p in board["players"])
                        send(type="concede",seat=lose_seat)
                        conceded=True
                    else:
                        options=[o for o in req["options"] if not o.get("disabled")]
                        assert options, (req["kind"],pages[-3:])
                        ok=next((o for o in options if o["id"]=="ok"),options[0])
                        if play_to_defeat and req["kind"]=="InputPassPriority" and last_turn not in rolled_turns:
                            die=next((o for o in options if o["id"]=="card:"+str(board.get("planarDieId",0))),None)
                            if die and board.get("planarDieCost")==0:
                                ok=die
                                rolled_turns.add(last_turn)
                        send(type="respond",seat=req["seat"],requestId=req["requestId"],option=ok["id"])
                elif m["type"]=="ended":
                    assert (conceded or play_to_defeat) and inspected_map and m["winnerSeat"]==3-lose_seat, (m["winnerSeat"],pages)
                    if play_to_defeat:
                        assert last_turn>1, last_turn
                        # A single lethal attack can finish before another input prompt.
                        # The native outcome also handles commander damage and decking.
                        if m.get("views"):
                            lowest_life=min(lowest_life,m["views"][0]["players"][0]["life"])
                        assert first_plane and rolled_turns and die_cost_observed, (first_plane,rolled_turns)
                        print(f"Natural defeat: turn {last_turn}, lowest observed life {lowest_life}, {len(rolled_turns)} free rolls on {first_plane}.")
                    if prior: assert map_rows[0]>prior, (prior,map_rows)
                    print(f"layer {map_rows[0]} → {map_rows[-1]}, winner {m['winnerSeat']}, {' / '.join(dict.fromkeys(pages))}",flush=True)
                    return map_rows[-1],pages,picked_reward
            raise TimeoutError(pages[-8:])
        finally:
            worker.kill()
            worker.wait()


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--full-run", action="store_true",help="Exercise each battle up to the first campaign victory.")
    parser.add_argument("--natural-loss", action="store_true",help="Yield to the native opponent through combat without either player conceding.")
    args=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mtgb-rogue-test-") as tmp:
        profile=Path(tmp)
        if args.natural_loss:
            _,pages,_=encounter(profile,1,0,491,play_to_defeat=True)
            assert "远征失败" in pages
            print("Campaign regression passed.")
            return
        last,pages,reward=encounter(profile,2,0,491)
        assert "指挥官远征" in pages and "战斗胜利" in pages and reward
        run=next(p for p in profile.glob("*.dat") if p.name!="meta_progress.dat")
        saved=ET.fromstring(gzip.decompress(run.read_bytes()))
        assert int(saved.findtext("matchesWon"))==1
        assert int(saved.findtext("currentGold"))>0
        if args.full_run:
            for i in range(30):
                last,pages,_=encounter(profile,2,last,492+i)
                if "远征完成" in pages or "远征胜利" in pages:break
            else: raise AssertionError("Did not reach the final encounter")
        else:
            _,pages,_=encounter(profile,1,last,492)
            assert "远征失败" in pages
        print("Campaign regression passed.")


if __name__=="__main__":
    main()

