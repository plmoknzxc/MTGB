"""Additional fixtures for the fixed play cohort. Do not rewrite the first run or its failures."""
import argparse
import copy
import json
from pathlib import Path
import run_play_batch as play
from run_play_batch import BASE, encode, require, sha, bulk

EQUIPMENT = {293,363,463}
SPELL = {109,131,185,333,350}
ATTACK = {6,255,456}
DEATH = {213,288}
FROZEN = "d2c23055bf5a132404a577501ca51fe078376c4ca4b1dd27a79f3e1760f1da86"
DIG = {168:"Runeclaw Bear",203:"Cylian Elf",348:"Atmospheric Greenhouse"}


def fixture(original):
    case=copy.deepcopy(original)
    seq=case["seq"]
    me,them=case["fixture"]["players"]
    if seq in SPELL:
        case["setup"]="spell"
        them.update(hand=["Holy Day"],battlefield=["Plains"])
        case["fixture"]["start"]["active"]=1
    elif seq in ATTACK:
        case["setup"]="attack"
        side=0 if seq==255 else 1
        case["fixture"]["start"]["active"]=side
        case["fixture"]["players"][side]["battlefield"].append("Swab Goblin")
    elif seq in DEATH:
        case["setup"]="death"
        them.update(hand=["Shock"],battlefield=["Mountain","Runeclaw Bear"])
        case["fixture"]["start"]["active"]=1
    elif seq in DIG:
        me["library"][0]=DIG[seq]
        case["dig"]=DIG[seq]
    elif seq in (274,372,475):
        case["setup"]="tapped"
    elif seq in (44,269,330):
        them["battlefield"].append("Command Tower")
    elif seq in EQUIPMENT:
        me["battlefield"].remove("Storm Crow")
        me["battlefield"].append("Bone Saw")
    elif seq in (45,66,138):
        me["battlefield"].append("Benalish Knight" if seq==45 else "Affa Protector")
    elif seq==291:
        them["battlefield"].append("Gigantosaurus")
    elif seq==205:
        them["battlefield"].append("Memnite")
    elif seq==9:
        them["graveyard"].append("Holy Day")
    elif seq==28:
        them["exile"]=["Storm Crow"]
    elif seq==339:
        me["graveyard"].remove("Holy Day")
        me["graveyard"].append("Shock")
    elif seq in (324,382):
        me["graveyard"].append("Bone Saw")
    return case


def prepare(folder,root,number):
    rows=play.read_rows(root,"cases.jsonl")[:play.SIZE]
    initial=bulk.load(root/"summary.json")
    require(initial["sample"]==sha((root/"cases.jsonl").read_bytes()),"wrong first run")
    require(initial["sample"]==FROZEN,"wrong fixture identities")
    cases=[fixture(c) for c in rows]
    require({c["name"] for c,old in zip(cases,rows) if c!=old}==
            set(initial["groups"]["candidates"]["failed"]), "missing retest or changed control")
    scripts,_=bulk.matrix.verified_sources((BASE/f"batch{number}"/"cards.jsonl").read_bytes(),
                                          bulk.load(BASE/"wave180/raw.json"))
    extra={"Cylian Elf","Atmospheric Greenhouse","Command Tower","Memnite","Affa Protector",
           "Gigantosaurus","Shock","Benalish Knight","Swab Goblin"}
    refs=bulk.load(root/"reference.json")+[scripts[n] for n in sorted(extra)]
    # PumpZone locates the effect, while SA compiles the slot separately from TgtZone.
    # Supply the explicit slot only inside the staged SA catalog, never edit Forge.
    before="ValidTgts$ Instant.YouOwn,Sorcery.YouOwn | TgtPrompt$ Select target instant or sorcery card in your graveyard | PumpZone$ Graveyard"
    after="TgtZone$ Graveyard | "+before
    require(scripts["Stingcaster Mage"].count(before)==1, "changed graveyard grant")
    refs=[s.replace(before,after) if s.startswith("Name:Stingcaster Mage\n") else s for s in refs]
    (folder/"reference.json").write_bytes(encode(refs))
    (folder/"cases.jsonl").write_bytes(b"".join(encode(c)+b"\n" for c in cases))
    for file in ("tokens.json","cards.rs","cards.rs.faces","printings.tsv"):
        raw=(root/file).read_bytes()
        if file=="cards.rs":
            require(raw.count(before.encode())==1,"ambiguous zone patch")
            raw=raw.replace(before.encode(),after.encode())
        (folder/file).write_bytes(raw)


    miss=folder/"miss"
    miss.mkdir(exist_ok=True)
    for f in ("reference.json","tokens.json"):
        (miss/f).write_bytes((folder/f).read_bytes())
    (miss/"cases.jsonl").write_bytes(b"".join(encode(dict(c,miss=True))+b"\n" for c in rows if c["seq"] in DIG))


def project(cases,traces,*,complete=False):
    require(play.identity(cases)==play.identity(traces), "trace/sample mismatch")
    frames=[]
    for c,t in zip(cases,traces):
        result=t["result"]
        require(result.get("human",{}).get("stage")=="entry" and result["human"]==result["ai"],c["name"])
        if complete:
            require(result.get("assisted")==[],"player action was delegated")
        steps=result["steps"]
        require(0<len(steps)<100,"empty or oversized trace")
        for j,v in enumerate(steps):
            seq=(c["seq"]+(500 if complete and c.get("miss") else 0))*100+j
            req=v["view"]["request"]
            i=v["index"]
            require(req["requestId"]==seq and v["key"]==c["key"] and req["seat"]==1 and
                    type(i) is int and 0<=i<len(req["options"]), "wrong seat, printing or index")
            chosen=req["options"][i]
            if not j:
                card,=v["view"]["players"][0]["hand"]
                require(v["operation"]=="cast" and req["kind"]=="InputPassPriority" and
                        card["printingKey"]==c["key"] and chosen["id"]=="card:"+str(card["id"]), "wrong hand")
            else:
                kinds={"target":{"InputSelectTargets"},"mode":{"dialog"}}
                if complete:
                    kinds.update(cards={"InputSelectCardsFromList","dialog"},option={"dialog"},
                                 number={"dialog"},arrange={"Scry","Surveil"},order={"OrderCards"})
                source=req["sourceCard"]
                same_source=source.get("printingKey")==c["key"]
                if complete and source.get("zone")=="Command":
                    # Older receipts used only a localized label. Live SA27
                    # exposes canonical names and the actual dungeon art key.
                    maps = {23: "Undercity", 71: "Undercity", 235: "Undercity", 24: "Lost Mine of Phandelver"}
                    marker = maps.get(c["seq"])
                    expected = {"Undercity": ("地底城域", "TCLB/20"),
                                "Lost Mine of Phandelver": ("凡戴尔的失落矿坑", "TAFR/21")}
                    same_source = False
                    if marker is not None:
                        legacy, art = expected[marker]
                        historical = source["name"] == legacy and not source.get("printingKey")
                        live = (source["name"] == marker and source.get("printingKey") == art and
                                source.get("markerKind") == "dungeon" and source.get("effectMarker") is True)
                        same_source = ((historical or live) and source["id"] == req["sourceCardId"]
                                       and source["ownerSeat"] == 1)
                require(req["kind"] in kinds.get(v["operation"],set()) and same_source and
                        chosen["id"]==v["option"] and not chosen.get("disabled") and
                        len({o["id"] for o in req["options"]})==len(req["options"]), "ambiguous or disabled option")
            frames.append(dict(seq=seq,name=c["name"],result=v))
    return frames


def receipts(frames,replies):
    require(play.identity(frames)==play.identity(replies),"missing or reordered Unity responses")
    clicks={}
    for f,r in zip(frames,replies):
        v=f["result"]
        require(not r["error"] and r["calls"]==1 and type(r["index"]) is int and
                r["index"]==v["index"] and r["key"]==v["key"],f"{r['seq']} {r['name']} {r['error']}")
        clicks.setdefault(f["name"],[]).append(r["index"])
    return clicks


def checked(folder,bind=False):
    require(sha((folder.parent/"cases.jsonl").read_bytes())==FROZEN,"frozen batch changed")
    original=play.read_rows(folder.parent,"cases.jsonl")[:play.SIZE]
    cases=play.read_rows(folder,"cases.jsonl")
    require(len(cases)==len({c["name"] for c in cases})==500 and
            cases==[fixture(c) for c in original],"sample changed")
    miss=folder/"miss"
    require(play.read_rows(miss,"cases.jsonl")==[dict(c,miss=True) for c in original if c["seq"] in DIG],"bad miss fixtures")
    traces=play.read_rows(folder,"trace.jsonl")
    frames=project(cases,traces)
    require(frames==play.read_rows(folder,"frames.jsonl"),"changed Unity inputs")
    require((folder/"unity.jsonl").stat().st_mtime_ns >= (folder/"frames.jsonl").stat().st_mtime_ns,"old Unity pass")
    clicks=receipts(frames,play.read_rows(folder,"unity.jsonl"))
    miss_frames=project(play.read_rows(miss,"cases.jsonl"),play.read_rows(miss,"trace.jsonl"))
    # A library-only change must leave every public decision byte-for-byte equivalent.
    require(miss_frames==[f for f in frames if f["seq"]//100 in DIG],"different UI for hidden library")
    for path,data in [(folder,clicks),(miss,{f["name"]:clicks[f["name"]] for f in miss_frames})]:
        if bind: (path/"clicks.json").write_bytes(encode(data))
        require(bulk.load(path/"clicks.json")==data,"changed clicks")
    return cases,traces,frames


def inputs(folder):
    ids=play.input_ids(folder)
    files=[folder/"trace.jsonl",play.BRIDGE/"examples/support/play_choices.rs",
           play.BRIDGE/"rules/prepare.py",play.BRIDGE/"rules/build.rs",
           folder.parent/"cases.jsonl",folder.parent/"summary.json"]
    files.extend(folder/"miss"/n for n in ["cases.jsonl","reference.json","tokens.json","trace.jsonl","clicks.json"])
    if folder.name=="decisions":
        files.extend([Path(__file__),play.BRIDGE/"play_decisions.py",play.BRIDGE/"run_play_batch.py",folder.parent/"choices"/"summary.json"])
    files.extend(Path("Assets/Scripts/UI").glob("*.cs"))
    return dict(ids,**{str(f):sha(f.read_bytes()) for f in files})


def replay(folder,system,verify=False):
    import subprocess
    before=inputs(folder)
    linux=system=="wsl"
    runner=folder/("play-linux" if linux else "play.exe")
    def run(path):
        target=path/(system+".jsonl")
        if not verify:
            args=[runner.as_posix(),path.as_posix(),"decision_check" if folder.name=="decisions" else "choice_check"]
            if linux: args=["wsl.exe","-d","Ubuntu","--exec",*args]
            target.write_bytes(subprocess.run(args,check=True,timeout=420,stdout=subprocess.PIPE).stdout)
        stamp=dict(inputs=before,worker=sha(runner.read_bytes()),result=sha(target.read_bytes()))
        if not verify: (path/(system+".json")).write_bytes(encode(stamp))
        require(bulk.load(path/(system+".json"))==stamp,"outdated replay")
    # Both runs are read-only against the same engine. Start WSL once for the pair.
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(run, (folder,folder/"miss")))
    require(before==inputs(folder),"changed inputs")

def review_retests(cases,traces):
    """Independent checks of externally observable outcomes, separate from stock parity."""
    # These are asserted in the Rust worker against the live game before serialisation.
    results={9:"对手的圣日进入放逐区",28:"被放逐的暴风乌鸦洗回对手牌库",
             44:"对手维持时指挥塔触发异能",109:"结算触发后原咒语被反击",131:"复制后堆叠有两个咒语",
             333:"反击瞬间咒语",339:"重置山脉后可从坟场返照电震",350:"反击符合费用限制的咒语",
             363:"骨锯获得可启动异能",456:"鬼怪留场并移出战斗",463:"不贴附与主动贴附两条分支"}
    by_id={c["seq"]:r["result"]["human"] for c,r in zip(cases,traces)}
    def card(i,seat,name):
        return [row[2:] for row in by_id[i]["field"] if row[:2]==[seat,name]]
    def check(i,condition,description):
        require(condition, f"{i}: {description}")
        results[i]=description
    for i in DIG:
        check(i,by_id[i]["hand"]==1 and by_id[i]["library"]==19,"命中牌进入手牌，牌库减少一张")
    for i in (185,213,324):
        check(i,by_id[i]["hand"]==1,"结算后手牌增加一张")
    for i,who,p,t in [(45,"Benalish Knight",4,4),(66,"Affa Protector",2,5),
                      (138,"Affa Protector",3,6),(255,"Swab Goblin",3,3),
                      (293,"Bone Saw",5,5),(205,"Memnite",1,1)]:
        value,=card(i,0,who)
        check(i,value[:2]==[p,t],f"我方 {who} 结算后为 {p}/{t}")
    for i,who in [(6,"Swab Goblin"),(291,"Gigantosaurus"),(274,"Runeclaw Bear"),
                  (372,"Runeclaw Bear"),(475,"Runeclaw Bear")]:
        check(i,not card(i,1,who),f"对手的 {who} 离场")
    check(269,not card(269,1,"Command Tower") and card(269,1,"Forest")[0][2],
          "指挥塔离场，对手横置放入树林")
    check(288,len(card(288,0,"Treasure Token"))==2,"我方获得两个珍宝")
    check(330,card(330,1,"Command Tower")[0][2],"指挥塔横置")
    check(382,len(card(382,0,"Bone Saw"))==1,"我方骨锯回到战场")
    return results


def report(folder):
    import csv,subprocess
    from collections import Counter
    cases,traces,frames=checked(folder)
    for system in ("win","wsl"):
        replay(folder,system,True)
    for path in (folder,folder/"miss"):
        projected=subprocess.run([folder/"play.exe",path,"choice_frames"],check=True,timeout=420,stdout=subprocess.PIPE).stdout
        expected=list(map(json.loads,projected.splitlines()))
        require(expected==play.read_rows(path,"trace.jsonl"),"projection has changed")
        answers=bulk.load(path/"clicks.json")
        for t in expected: t["result"]["steps"]=answers[t["name"]]
        for platform in ("win","wsl"):
            require(expected==play.read_rows(path,platform+".jsonl"),"replay differs from expected result: "+platform)
    failures=bulk.load(folder.parent/"summary.json")["groups"]["candidates"]["failed"]
    counts=Counter(f["result"]["operation"] for f in frames)
    picks=Counter(f["result"]["option"].split(":")[0] for f in frames if f["result"]["operation"]=="target")
    require(counts["cast"]==500 and counts["mode"] and picks["player"] and picks["card"],"missing UI coverage")
    assisted={t["name"]:t["result"]["assisted"] for t in traces if t["result"]["assisted"]}
    pending=Counter(step for steps in assisted.values() for step in steps)
    require(not any(k.startswith("PickTargets/") or k=="PickOptions/TriggerMode" for k in pending),
            "AI answered a target or triggered mode")
    checks=review_retests(cases,traces)
    require({c["name"] for c in cases if c["seq"] in checks}==set(failures),"missing focused checks")
    summary=dict(extra_checks=checks,assisted=assisted,other_requests=pending,scope="entry_play_choices",cases=len(cases),retested=len(failures),miss_branches=len(DIG),
                 unity=counts,targets=picks,installed=0,inputs=inputs(folder))
    with (folder/"核查明细.csv").open("w",encoding="utf-8-sig",newline="") as stream:
        w=csv.writer(stream)
        w.writerow(["序号","中文名","英文名","印刷编号","此前失败","拖牌","模式选择次数","目标操作","双端与AI对照","未命中分支","仍由 AI 操作的其他步骤","新增结果断言"])
        for c,t in zip(cases,traces):
            steps=t["result"]["steps"]
            w.writerow([c["seq"],c["zh"],c["name"],c["key"],"是" if c["name"] in failures else "",
                        "通过",sum(v["operation"]=="mode" for v in steps),
                        "、".join(v["option"] for v in steps if v["operation"]=="target"),"通过",
                        "通过" if c["seq"] in DIG else "","、".join(assisted.get(c["name"],[])),checks.get(c["seq"],"")])
    (folder/"summary.json").write_bytes(encode(summary))
    print(len(cases),counts,picks,"assisted",len(assisted),"installed=0")


def main():
    import subprocess
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage",choices="prepare build linux frames bind win wsl report verify".split())
    stage=parser.parse_args().stage
    folder=BASE/"automation/baseline183/play/choices"
    folder.mkdir(exist_ok=True)
    if stage=="prepare":
        prepare(folder,folder.parent,183)
    elif stage in ("build","linux"):
        play.build(folder,stage=="linux")
    elif stage=="frames":
        for path in (folder,folder/"miss"):
            data=subprocess.run([folder/"play.exe",path,"choice_frames"],stdout=subprocess.PIPE,check=True,timeout=420)
            (path/"trace.jsonl").write_bytes(data.stdout)
        frames=project(play.read_rows(folder,"cases.jsonl"),play.read_rows(folder,"trace.jsonl"))
        (folder/"frames.jsonl").write_bytes(b"".join(encode(f)+b"\n" for f in frames))
    else:
        checked(folder,stage in ("bind","verify"))
        for system in ("win","wsl"):
            if stage in (system,"verify"): replay(folder,system)
        if stage in ("report","verify"): report(folder)


if __name__=="__main__":
    main()
