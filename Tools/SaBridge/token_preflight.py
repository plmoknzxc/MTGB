"""Non-admitting wire checks for token bodies. Never grants the parent effect case."""
import argparse
import hashlib
import json
import os
from pathlib import Path

from token_events import preview_template


def verify_board(expected, boards):
    if len(boards) != 2:
        raise ValueError("Expected two seats")
    own = boards[expected["seat"]]
    if boards[1-expected["seat"]] or len(own) != expected["amount"]:
        raise ValueError("Wrong controller or token count")
    for card in own:
        if not card["token"] or any(card[k] != expected[k] for k in ("name","power","toughness","tapped")):
            raise ValueError(f"Wrong token body: {card}")


def play_case(name, case):
    from single166_checks import table, LAND, play, held, seen, permanent, KEYS
    from pipeline_smoke import pay
    script, expected = case
    cost = script.splitlines()[1].split(":")[1].split()
    colors = [c for v in cost for c in ("G"*int(v) if v.isdigit() else v[-1])]
    if any(c not in "WUBRG" for c in colors):
        raise ValueError("Need a dedicated mana fixture")
    with table({LAND:40,name:10,"Memnite":10},1,life=150,opponent={"Memnite":60}) as t:
        def advance(turn):
            for _ in range(145):
                for item in t.view["stackItems"]:
                    if item["source"]["name"] == name:
                        seen(t,name,item["kind"])
                        observed.add(item["kind"])
                if (t.view["turn"] == turn and t.seat == (1 if turn%2 else 2)
                        and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]
                        and t.view["phase"] == "MAIN1"):
                    return
                key = next((k for k in ("yes","choice:0","ok","keep") if k in t.options), None)
                if key is None:
                    key = next(o["id"] for o in t.request["options"] if not o.get("selected") and o["id"]!="cancel")
                t.choose(key)
            raise ValueError("Turn limit")

        observed = set()
        for turn in range(1,55):
            advance(turn)
            if turn == 2:
                play(t,2,"Memnite")
            if not turn%2:
                continue
            if (turn>2 and held(t,1,name) and held(t,1,"Memnite") and
                    sum(c["name"]==LAND for c in t.own["battlefield"]) >= max(1,len(colors))):
                break
            if held(t,1,LAND):
                play(t,1,LAND)
        else:
            raise ValueError("Missing fixture")
        play(t,1,"Memnite")
        advance(turn)
        if any(c.get("token",False) for seat in (t.own,t.opp) for c in seat["battlefield"]):
            raise ValueError("Fixture already contains tokens")
        pay(t,colors)
        play(t,1,name)
        advance(turn)
        if "spell" not in observed:
            raise ValueError("Missing cast")
        if not {"Instant","Sorcery"}.intersection(script.splitlines()[2][6:].split()):
            assert permanent(t.own,name)["printingKey"] == KEYS[name]
        boards = [[c for c in seat["battlefield"] if c.get("token",False)] for seat in (t.own,t.opp)]
        verify_board(expected, boards)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("worker","source","output"):
        parser.add_argument("--"+field,type=Path,required=True)
    args = parser.parse_args()
    os.environ["MTGB_SA_WORKER"] = str(args.worker.resolve(strict=True))
    from validate_runtime import run_profiles
    cases = json.loads(Path(__file__).with_suffix(".json").read_bytes())
    items,tokens = json.loads(args.source.read_bytes())
    scripts = {n:s for n,s,_ in items}
    if len(scripts) != len(items):
        raise ValueError("Repeated source name")
    profiles = {}
    for n,(digest,expected) in cases.items():
        s = scripts[n]
        if hashlib.sha256(s.encode()).hexdigest()!=digest or preview_template(s,tokens) is None:
            raise ValueError("Missing or stale template: "+n)
        profiles[n] = (s,expected)
    before = hashlib.sha256(args.worker.read_bytes()).hexdigest()
    errors = dict(run_profiles(profiles,play_case,4))
    if hashlib.sha256(args.worker.read_bytes()).hexdigest()!=before:
        raise ValueError("Worker changed")
    report = dict(worker=before, passed=sorted(profiles.keys()-errors.keys()), errors=errors)
    args.output.write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding="utf8")
    print("Token body only:",len(report["passed"]),"passed,",len(errors),"failed")
    if errors:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
