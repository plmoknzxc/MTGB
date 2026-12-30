"""Offline SA candidate rehearsal. Never writes release profiles or credits a mechanic."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess

import catalog
import mechanic_plan
from modular import localized
from run_interaction_preview import CACHE

HERE = Path(__file__).resolve().parent


def dump(o):
    return json.dumps(o, ensure_ascii=False, separators=(",", ":"))


def rows(path):
    return [json.loads(s) for s in path.read_text("utf-8-sig").splitlines()]


def fixture(name, script):
    colors = dict(W="Plains", U="Island", B="Swamp", R="Mountain", G="Forest", C="Wastes")
    mana = re.search("^ManaCost:(.*)", script, re.M)[1].split()
    lands = []
    for cost in mana:
        if cost.isdecimal():
            lands.extend(["Forest"] * int(cost))
        elif cost[0] in colors:
            lands.append(colors[cost[0]])
        elif cost == "X":
            lands.extend(["Forest"] * 2)
    extra = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
    deck = ["Forest", "Wind Drake", "Shock", "Memnite", "Plains"] * 5
    own = dict(hand=[name], battlefield=lands + extra + ["Runeclaw Bear", "Memnite"],
               graveyard=["Walking Corpse", "Shock"], life=40, library=deck)
    other = dict(battlefield=["Rumbling Baloth", "Wind Drake", "Memnite", "Island"],
                 graveyard=["Runeclaw Bear"], hand=["Swamp", "Island"], life=40, library=deck)
    return dict(name="candidate", players=[own, other], start=dict(turn=5, active=0, phase="main1"))




def prepare_interaction(row, script):
    """Set up a legal priority window for non-main-phase preflight. No effect credit."""
    fixture_data = row["fixture"]
    _, other = fixture_data["players"]
    actions = [line for line in script.splitlines() if line.startswith("A:SP$ ")]
    if len(actions) != 1:
        return
    action = actions[0]
    rules = script.split("\nOracle:", 1)[0]
    if not re.search(r"^Types:Instant\b", rules, re.M):
        return
    if (re.search(r"ValidTgts\$ Creature\.attacking\b", rules)
            or re.search(r"ActivationPhases\$ (BeginCombat->EndCombat|Declare Attackers)\b", action)):
        row["setup"] = "combat"
    elif action.startswith("A:SP$ ChangeTargets ") and "TargetType$ Activated " in action:
        row["setup"] = "ability"
        other["battlefield"].append("Prodigal Sorcerer")
    elif action.startswith("A:SP$ ChangeTargets ") and "TargetType$ Spell" in action:
        row["setup"] = "shock"
    elif re.search(r"(?:SP|DB)\$ Counter \| TargetType\$ Spell \| ValidTgts\$ (?:Card|Creature(?:\.cmcLE4)?) \|", rules):
        row["setup"] = "response"
    else:
        return
    fixture_data["start"]["active"] = 1
    if row["setup"] in ("response", "shock"):
        other["hand"] = ["Shock" if row["setup"] == "shock" else "Runeclaw Bear"]
        other["battlefield"] += ["Forest", "Forest", "Mountain"]


def token_key(script):
    """Only single-source templates can be bound to Printing.token."""
    keys = set(re.findall(r"(?:\||^)\s*TokenScript\$\s*([\w_]+)\s*(?=\||$)", script, re.M))
    if re.search(r"\$(?:\s*)Investigate\s*(?:\||$)", script, re.M):
        keys.add("c_a_clue_draw")
    if re.search(r"\$\s*Amass\s*\|\s*Type\$\s*Orc\s*(?:\||$)", script, re.M):
        keys.add("b_0_0_orc_army")
    if re.search(r"\$\s*Amass\s*\|\s*Type\$\s*Zombie\s*(?:\||$)", script, re.M):
        keys.add("b_0_0_zombie_army")
    return next(iter(keys)) if len(keys) == 1 else None


def template_ids(tokens):
    import entry_profiles
    support = (HERE / "entry_support.rs").read_text("utf8")
    keys = re.findall(r'(?m)^TokenSpec \{ child:None, key:"([^"]+)"', support)
    templates = entry_profiles.templates()["templates"]
    if keys != list(templates):
        raise ValueError("Refresh token catalog before testing")
    for key, row in templates.items():
        if sha256(tokens[key].strip().encode()).hexdigest() != row["sha"]:
            raise ValueError("Changed token script " + key)
    return {key: pos for pos, key in enumerate(keys)}


def project(card, script, rules, seq, templates):
    name = card["name"]
    if sha256(script.encode()).hexdigest() != card["script_sha256"] or card["status"] != "candidate":
        raise ValueError("Candidate identity changed " + name)
    key = next(k for k, state in sorted(card["prints"].items()) if state == "outside_batch")
    if not re.search("[一-龥]", rules) or not card["zh"]:
        raise ValueError("No localized rules " + name)
    from wave_corrections import normalize
    text = normalize(script)
    row = dict(name=name, key=key, zh=card["zh"], seq=seq, lane="spell",
               fixture=fixture(name, text), script_sha256=card["script_sha256"],
               trial_sha256=sha256(text.encode()).hexdigest())
    prepare_interaction(row, text)
    ops = ", ".join(f'("{op}",0,0)' for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", text, re.M))
    token = token_key(text)
    binding = "None"
    if token in templates:
        row["token"] = token
        binding = f"Some(ENTRY_TOKENS[{templates[token]}])"
    record = ('Printing { chain: Some(Chain { trigger_texts: &[], event: "play_entry", cost: "", '
              'target: "diagnostic", ops: &[' + ops + '] }), '
              'aura: None, damage: "", activation: None, modal: None, removal: "", pump: None, '
              f'token: {binding}, target_text: "", payment: "", alternate: false, draw_activation: None, '
              'mana_risk: None, ' +
              f'name: {dump(name)}, zh: {dump(card["zh"])}, script: {dump(text)}, '
              f'copy_rules: {dump(rules)}, self_trigger: {dump(rules)}' + ' },')
    return row, record


def mechanism(script):
    rules = script.partition("Oracle:")[0]
    if re.search(r"^Types:.*\b(Instant|Sorcery)\b", rules, re.M):
        return "spell"
    if re.search(r"^A:AB\$", rules, re.M):
        return "active"
    if re.search(r"^T:", rules, re.M):
        return "trigger"
    return "static"


def eligible(row, include_charms=False, max_missing=1):
    if row["status"] == "known_parts":
        return True
    missing = row["missing"]
    return row["status"] == "missing_parts" and (
        0 < len(missing) <= max_missing or
        (include_charms and len(missing) == 2 and
         any(m[:2] == ["parameter", "Charm"] for m in missing)))


def prepare(root, baseline, folder, retry=None, include_charms=False, max_missing=1):
    if os.environ.get("MTGB_SA_TRIAL"):
        raise ValueError("Use a clean baseline")
    if folder == baseline.resolve() or any((folder / f).exists() for f in
            ("cohort.jsonl", "unity.jsonl", "trial.json", "promoted.json", "cards.jsonl")):
        raise ValueError("Stage the candidate diagnostics in a new folder")
    folder.mkdir(exist_ok=True, parents=True)
    cards = rows(baseline / "cards.jsonl")
    live = json.loads((HERE / "approved_keywords.json").read_bytes())
    if live != json.loads((baseline / "trial.json").read_bytes()):
        raise ValueError("Stale candidate baseline")
    rev, scripts, tokens, *_ = catalog.load_sources(root)
    if live["engine"] != rev:
        raise ValueError("Changed engine")
    mechanic_plan.build(cards, scripts, live["checks"], {}, folder)
    catalog.build(root, folder / "mtgb-name-faces.txt")
    base = (folder / "mtgb-cards.rs").read_text("utf8").splitlines()
    records = {json.loads(re.search(r', name: ("(?:\\.|[^"\\])*"), zh:', line)[1]): line
               for line in base[1:-1]}
    if len(records) != len(base)-2:
        raise ValueError("Duplicate printing")
    keys = dict(line.split("\t") for line in (folder / "mtgb-printings.tsv").read_text("utf8").splitlines())
    by_name = {c["name"]: c for c in cards}
    templates = template_ids(tokens)
    cohort = []
    for r in rows(folder / "candidate-review.jsonl"):
        if not eligible(r, include_charms, max_missing):
            continue
        n = r["name"]
        row, record = project(by_name[n], scripts[n][0], localized()[n].replace("\\n", "\n"), 50000 + len(cohort), templates)
        if row["key"] in keys or n in records:
            raise ValueError("Already present " + n)
        keys[row["key"]] = n
        records[n] = record
        cohort.append(dict(row, mechanism=mechanism(scripts[n][0]), group=r["status"], missing=r["missing"]))
    if retry:
        previous = rows(retry / "cohort.jsonl")
        before = rows(retry / "results.jsonl")
        for new, old, r in zip(cohort, previous, before, strict=True):
            if (new["name"] != r["name"] or new["key"] != r["key"]
                    or any(new[k] != val for k, val in old.items())):
                raise ValueError("Retry baseline changed")
        cohort = [row for row, r in zip(cohort, before) if r["menu"] == "unregistered token"]
        if not cohort:
            raise ValueError("No token failures to retry")
    (folder / "cards.rs").write_text("\n".join(["&["] + [records[n] for n in sorted(records)] + ["]"]), "utf8")
    for suffix in ("faces","stickers"):
        (folder / f"cards.rs.{suffix}").write_bytes((folder / f"mtgb-cards.rs.{suffix}").read_bytes())
    (folder / "printings.tsv").write_text("".join(k+"\t"+v+"\n" for k,v in sorted(keys.items())), "utf8")
    (folder / "cohort.jsonl").write_text("".join(dump(r)+"\n" for r in cohort), "utf8")
    (folder / "tokens.json").write_text(dump(tokens), "utf8")
    print(len(cohort), "diagnostic cases")


def compile_probe(folder):
    env = dict(os.environ, MTGB_SA_CARDS=str(folder / "cards.rs"),
               MTGB_SA_PRINTINGS=str(folder / "printings.tsv"),
               MTGB_SA_NAME_INDEX=str(folder / "mtgb-name-faces.txt"))
    modules = "".join(f'#[path="{HERE.as_posix()}/src/{name}.rs"] mod {name};\n'
                      for name in ("practice","wire","arrange","payment","cycling","four_seats"))
    (folder / "cards.rs.tests").write_text(modules + f'#[path="{HERE.as_posix()}/examples/support/candidate_play.rs"] mod candidates;\n', "utf8")
    deps = CACHE / "release/deps"
    flags = ["rustc", "--test", "--edition=2021", "--crate-name=mtgb_sa", "-C", "debuginfo=0",
             "-L", "dependency=" + str(deps)]
    for pkg in ("mtgb_sa_rules", "serde", "serde_json"):
        lib, = deps.glob(f"lib{pkg}-*.rlib")
        flags += ["--extern", ("mtg_engine" if pkg == "mtgb_sa_rules" else pkg) + "=" + str(lib)]
    subprocess.run(flags + [HERE/"src/printing.rs", "-o", folder/"probe.exe"], env=env, check=True)



def issue(message):
    if not message:
        return ""
    for part, label in [
        ("multi-target cast", "需要多目标选择"),
        ("unregistered token", "未登记衍生物"),
        ("AI: Pass", "AI 让过"),
        ("missing action", "未找到可选动作"),
        ("施放方式与选目标请求不符", "施放方式与目标不匹配"),
        ("order ", "触发排序缺少标签"),
    ]:
        if part in message:
            return label
    return "需单独排查"


def grade(cases, results, frames, clicks):
    if not cases or len(cases) != len(results) or len(frames) != len(clicks):
        raise ValueError("Incomplete diagnostics")
    by_name = set()
    start = 0
    for c, r in zip(cases, results):
        n = c["name"]
        if n in by_name or r["name"] != n or r["key"] != c["key"]:
            raise ValueError("Wrong candidate " + n)
        by_name.add(n)
        count = r["actions"]
        if count < 0 or (count == 0) != bool(r["menu"]):
            raise ValueError("Missing or partial menu evidence " + n)
        errors = []
        for i in range(start, start + count):
            if i >= len(frames):
                raise ValueError("Missing frame " + n)
            f, click = frames[i], clicks[i]
            choice = f["result"]
            req = choice["view"]["request"]
            if (not (f["name"] == click["name"] == n and c["key"] == choice["key"] == click["key"]
                     and req["requestId"] == f["seq"] == click["seq"] == i+1)
                    or not 0 <= choice["index"] < len(req["options"])
                    or req["options"][choice["index"]]["id"] != choice["option"]):
                raise ValueError("Misaligned frame " + n)
            if click["error"] or click["calls"] != 1 or click["index"] != choice["index"]:
                errors.append(f'{i+1} {click["error"] or "选择结果不符"}')
        start += count
        yield dict(中文牌名=c["zh"], 英文牌名=n, 印刷标识=c["key"], 机制=c.get("mechanism", ""),
                   组件参照="全部已有" if c["group"] == "known_parts" else ("缺一项" if len(c["missing"]) == 1 else "缺两项"),
                   菜单=issue(r["menu"]) or "通过", AI=issue(r["ai"]) or "通过",
                   Unity="未运行" if not count else "失败" if errors else "通过",
                   操作数=count, 菜单详情=r["menu"], AI详情=r["ai"], 操作问题="、".join(errors),
                   脚本指纹=c["script_sha256"])
    if start != len(frames):
        raise ValueError("Extra frames")



def reindex_frame(line, seq):
    line, changes = re.subn(rb'("(?:seq|requestId)":)\d+', lambda m:
                            m[1] + str(seq).encode(), line)
    if changes != 2:
        raise ValueError("Unexpected frame layout")
    return line


def replay_groups(folder, cmd, env, jobs):
    """Split only between whole cases. Compare the reassembled bytes to the original capture."""
    from concurrent.futures import ThreadPoolExecutor
    import shutil
    cases = rows(folder / "cohort.jsonl")
    results = rows(folder / "results.jsonl")
    frames = (folder / "frames.jsonl").read_bytes().splitlines(True)
    replies = rows(folder / "unity.jsonl")
    groups = {}
    cursor = 0
    for case, result in zip(cases, results, strict=True):
        lane = case["mechanism"]
        if lane not in {"active", "spell", "static", "trigger"}:
            raise ValueError("Unknown replay mechanism")
        end = cursor + result["actions"]
        groups.setdefault(lane, []).append((case, result, cursor, end))
        cursor = end
    if cursor != len(frames) or cursor != len(replies):
        raise ValueError("Incomplete replay group")

    def replay(group):
        lane, tasks = group
        sub = folder / lane
        sub.mkdir()
        shutil.copyfile(folder / "tokens.json", sub / "tokens.json")
        inputs = []
        expected = []
        local_frames = []
        clicks = []
        for case, result, start, end in tasks:
            inputs.append(case)
            expected.append(result)
            for i in range(start, end):
                seq = len(clicks) + 1
                clicks.append(dict(replies[i], seq=seq))
                local_frames.append(reindex_frame(frames[i], seq))
        for key, data in (("cohort", inputs), ("results", expected), ("unity", clicks)):
            (sub / (key + ".jsonl")).write_bytes(b"".join((dump(x)+"\n").encode() for x in data))
        (sub / "frames.jsonl").write_bytes(b"".join(local_frames))
        subprocess.run(cmd, env=dict(env, SA_REHEARSE=str(sub), SA_REPLAY="1"), check=True)
        return inputs, rows(sub / "replay-results.jsonl"), (sub / "replay-frames.jsonl").read_bytes().splitlines(True)

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        output, recorded = merge_groups(cases, pool.map(replay, groups.items()))
    (folder / "replay-results.jsonl").write_bytes(b"".join((dump(r)+"\n").encode() for r in output))
    (folder / "replay-frames.jsonl").write_bytes(b"".join(recorded))


def merge_groups(cohort, shards):
    """Keep the original order. Rebase request IDs without reserializing view payloads."""
    index = {}
    for cases, results, frames in shards:
        cursor = 0
        for case, result in zip(cases, results, strict=True):
            name = case["name"]
            if name in index or name != result["name"] or case["key"] != result["key"]:
                raise ValueError("Wrong trial identity " + name)
            count = result["actions"]
            if count < 0 or cursor + count > len(frames) or (count == 0) != bool(result["menu"]):
                raise ValueError("Partial trial " + name)
            for i in range(cursor, cursor + count):
                frame = json.loads(frames[i])
                if (frame["name"] != name or frame["result"]["key"] != case["key"]
                        or frame["seq"] != i+1 or frame["result"]["view"]["request"]["requestId"] != i+1):
                    raise ValueError("Misaligned trial " + name)
            index[name] = case, result, frames[cursor:cursor + count]
            cursor += count
        if cursor != len(frames):
            raise ValueError("Unexpected trial frames")
    merged = []
    ordered = []
    for case in cohort:
        if case["name"] not in index:
            raise ValueError("Missing or duplicate trial " + case["name"])
        original, result, frames = index.pop(case["name"])
        if original != case:
            raise ValueError("Changed trial inputs")
        ordered.append(result)
        for line in frames:
            merged.append(reindex_frame(line, len(merged) + 1))
    return ordered, merged


def parallel_rehearsal(folder, cmd, env, jobs):
    from concurrent.futures import ThreadPoolExecutor
    import shutil
    import tempfile
    cohort = rows(folder/"cohort.jsonl")
    groups = {}
    for case in cohort:
        groups.setdefault(case["mechanism"], []).append(case)
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        def run(group):
            mechanism, cases = group
            if mechanism not in {"active", "spell", "static", "trigger"}:
                raise ValueError("Unknown mechanism")
            sub = Path(tmp)/mechanism
            sub.mkdir()
            shutil.copyfile(folder/"tokens.json", sub/"tokens.json")
            (sub/"cohort.jsonl").write_text("".join(dump(c)+"\n" for c in cases), "utf8")
            subprocess.run(cmd, env=dict(env, SA_REHEARSE=str(sub)), check=True)
            return cases, rows(sub/"results.jsonl"), (sub/"frames.jsonl").read_bytes().splitlines(True)
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            results, frames = merge_groups(cohort, pool.map(run, groups.items()))
        (folder/"frames.jsonl").write_bytes(b"".join(frames))
        (folder/"results.jsonl").write_bytes(b"".join((dump(r)+"\n").encode() for r in results))


def exercise(folder, replay=False, jobs=1):
    """Replay only whole paths. Failed cases had their frames rolled back."""
    import tempfile
    import shutil
    env = dict(os.environ)
    env.pop("SA_REPLAY", None)
    exe = folder / "probe.exe"
    cmd = [exe, "--exact", "candidates::rehearse"]
    if not replay:
        if (folder / "unity.jsonl").exists():
            raise ValueError("Use a fresh folder to preserve Unity evidence")
        if jobs > 1:
            parallel_rehearsal(folder, cmd, env, jobs)
        else:
            subprocess.run(cmd, env=dict(env, SA_REHEARSE=str(folder)), check=True)
        return
    cases, results, frames, clicks = [rows(folder / (k+".jsonl")) for k in ("cohort", "results", "frames", "unity")]
    table = list(grade(cases, results, frames, clicks))
    if not frames or any(r["Unity"] == "失败" for r in table):
        raise ValueError("Unity evidence incomplete")
    with tempfile.TemporaryDirectory(dir=folder) as td:
        tmp = Path(td)
        for f in ("frames.jsonl", "tokens.json", "unity.jsonl"):
            shutil.copyfile(folder / f, tmp / f)
        for file in ("cohort.jsonl", "results.jsonl"):
            lines = (folder/file).read_bytes().splitlines(keepends=True)
            (tmp/file).write_bytes(b"".join(line for line,r in zip(lines,results,strict=True) if r["actions"]))
        if jobs > 1:
            replay_groups(tmp, cmd, env, jobs)
        else:
            subprocess.run(cmd, env=dict(env, SA_REHEARSE=td, SA_REPLAY="1"), check=True)
        for f in ("frames.jsonl", "results.jsonl"):
            if (tmp/f).read_bytes() != (tmp/("replay-"+f)).read_bytes():
                raise ValueError("Replay differs " + f)
        inputs = ["cohort.jsonl","results.jsonl","frames.jsonl","unity.jsonl","tokens.json","probe.exe"]
        evidence = dict(scope="diagnostic_only", names=sum(bool(r["actions"]) for r in results),
                        actions=len(clicks), sha256={f:sha256((folder/f).read_bytes()).hexdigest() for f in inputs})
        (folder/"replayed.json").write_text(dump(evidence), "utf8")


def report(folder):
    import csv
    from collections import Counter
    table = list(grade(*(rows(folder / (k+".jsonl")) for k in ("cohort", "results", "frames", "unity"))))
    with (folder / "施放预检.csv").open("w", encoding="utf-8-sig", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(table[0]))
        writer.writeheader()
        writer.writerows(table)
    for group in dict.fromkeys(r["组件参照"] for r in table):
        subset = [r for r in table if r["组件参照"] == group]
        print(group, len(subset), "三项通过", sum(r["菜单"] == r["AI"] == r["Unity"] == "通过" for r in subset))
        for k in ("菜单", "AI", "Unity"):
            print(k, Counter(r[k] for r in subset))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder", type=Path)
    p.add_argument("--baseline", type=Path)
    p.add_argument("--root", type=Path)
    p.add_argument("--include-charms", action="store_true", help="Also rehearse scripts missing two parts including Charm parameters")
    p.add_argument("--max-missing", type=int, choices=(1, 2), default=1)
    p.add_argument("--jobs", type=int, choices=range(1, 9), default=1)
    p.add_argument("--build", action="store_true")
    p.add_argument("--retry-tokens", type=Path)
    p.add_argument("--report", action="store_true")
    p.add_argument("--run", action="store_true")
    p.add_argument("--replay", action="store_true")
    args = p.parse_args()
    if bool(args.root) != bool(args.baseline):
        p.error("Pass both --root and --baseline")
    if args.run and args.replay:
        p.error("Collect Unity callbacks between run and replay")
    if args.retry_tokens and not args.baseline:
        p.error("Token retry requires the same baseline and root")
    if args.baseline and args.root:
        prepare(args.root, args.baseline, args.folder.resolve(), args.retry_tokens, args.include_charms, args.max_missing)
    if args.build:
        compile_probe(args.folder.resolve())
    if args.run or args.replay:
        exercise(args.folder.resolve(), args.replay, args.jobs)
    if args.report:
        report(args.folder)
