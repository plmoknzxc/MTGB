"""Stage complete, fingerprinted SA families separately from the live catalog."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from auto_family import APPROVED, fingerprint, profile
from catalog import load_sources
from probe_batch import inventory
import modular
import target_chain
import batch78
import review165
import reprints
import atlas_profiles
import terra_profiles
import mosaic_profiles
import eclipse_profiles
import alchemy_profiles
import merge_profiles
import aligned_profiles
import table_profiles
import spell_land
import creature_aura
import static_scope
import mechanism_reuse
import composition

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def preview_mechanic_cases(cards, additions, scripts=None):
    """Plan dedicated suites from the last verified inventory, without granting any credit."""
    from migration import features, missing_mechanic_cases
    # Only the temporary projection is eligible for the same checks as an active
    # card. Start without evidence so any alternative proof remains to be checked.
    # The previous inventory predates newly recognized features (e.g. cadet).
    # Reclassify only the verified source of each addition, never its baseline.
    projected = (dict(c, status="active", cases=[],
                      features=features(scripts[c["name"]][0]) if scripts is not None else c["features"])
                 for c in cards if c["name"] in additions)
    return list(missing_mechanic_cases(projected))


def prepare(root, baseline, out, recheck=False):
    rev, scripts, _, _, _, zh = load_sources(root)
    cards = inventory(baseline, rev)
    active = {c["name"] for c in cards if c["status"] == "active"}
    previous = json.loads(APPROVED.read_text(encoding="utf8")) if APPROVED.exists() else {"engine":rev,"cards":{}}
    if previous["engine"] != rev or (not recheck and not previous["cards"].keys() <= active):
        raise ValueError("Baseline does not cover previous approvals")
    import entry_profiles
    frozen = entry_profiles.cases()
    if baseline.name=="batch184" and not recheck:
        frozen = entry_profiles.triggers()
    if baseline.name=="batch185" and not recheck:
        import wave_profiles
        frozen = wave_profiles.cases()
    if baseline.name=="batch186":
        import burst_profiles
        frozen = burst_profiles.cases()
    if baseline.name=="batch187" and not recheck:
        import burst_profiles
        frozen = burst_profiles.recovered()
    if baseline.name=="batch188" and not recheck:
        import surge_profiles
        frozen = surge_profiles.cases()
    if baseline.name=="batch189" and not recheck:
        import stride_profiles
        frozen = stride_profiles.cases()
    if baseline.name=="batch190" and not recheck:
        import leap_profiles
        frozen = leap_profiles.cases()
    if baseline.name=="batch191" and not recheck:
        import cost_profiles
        frozen = cost_profiles.cases()
    if baseline.name=="batch192" and not recheck:
        import crest_profiles
        frozen = crest_profiles.cases()
    if baseline.name=="batch212" and not recheck:
        import mesa_profiles
        frozen = mesa_profiles.cases()
    if baseline.name=="batch226" and not recheck:
        frozen = table_profiles.cases().keys() - table_profiles.hosts().keys()
    if baseline.name=="batch227" and not recheck:
        frozen = table_profiles.hosts()
    if baseline.name=="batch225" and not recheck:
        frozen = aligned_profiles.cases()
    if baseline.name=="batch224" and not recheck:
        frozen = merge_profiles.cases()
    if baseline.name=="batch223" and not recheck:
        frozen = alchemy_profiles.cases()
        # The rebalance and alternate-layout deltas can share one release,
        # but preserve the historical standalone rebalance plan.
        if out.name == "batch225":
            frozen = {**frozen, **merge_profiles.cases()}
    if baseline.name=="batch222" and not recheck:
        frozen = eclipse_profiles.cases()
    if baseline.name=="batch221" and not recheck:
        frozen = mosaic_profiles.cases()
    if baseline.name=="batch220" and not recheck:
        frozen = terra_profiles.cases()
    if baseline.name=="batch219" and not recheck:
        frozen = atlas_profiles.cases()
    if baseline.name=="batch216" and not recheck:
        import spire_profiles
        frozen = spire_profiles.cases()
    if baseline.name=="batch214" and not recheck:
        import peak_profiles
        frozen = peak_profiles.cases()
    if baseline.name=="batch211" and not recheck:
        import field_profiles
        frozen = field_profiles.cases()
    if baseline.name=="batch210" and not recheck:
        import vale_profiles
        frozen = vale_profiles.cases()
    if baseline.name=="batch209" and not recheck:
        import ridge_profiles
        frozen = ridge_profiles.cases()
    if baseline.name=="batch208" and not recheck:
        import alpine_profiles
        frozen = alpine_profiles.cases()
    if baseline.name=="batch207" and not recheck:
        import summit_profiles
        frozen = summit_profiles.cases()
    if baseline.name=="batch206" and not recheck:
        import horizon_profiles
        frozen = horizon_profiles.cases()
    if baseline.name=="batch205" and not recheck:
        import zenith_profiles
        frozen = zenith_profiles.cases()
    if baseline.name=="batch204" and not recheck:
        import aurora_profiles
        frozen = aurora_profiles.cases()
    if baseline.name=="batch203" and not recheck:
        import dawn_profiles
        frozen = dawn_profiles.cases()
    if baseline.name=="batch202" and not recheck:
        import supplement_profiles
        frozen = supplement_profiles.cases()
    if baseline.name=="batch201" and not recheck:
        import lunar_profiles
        frozen = lunar_profiles.cases()
    if baseline.name=="batch200" and not recheck:
        import solar_profiles
        frozen = solar_profiles.cases()
    if baseline.name=="batch199" and not recheck:
        import orbit_profiles
        frozen = orbit_profiles.cases()
    if baseline.name=="batch198" and not recheck:
        import pulse_profiles
        frozen = pulse_profiles.cases()
    if baseline.name=="batch197" and not recheck:
        import nova_profiles
        frozen = nova_profiles.cases()
    if baseline.name=="batch196" and not recheck:
        import delta_profiles
        frozen = delta_profiles.cases()
    if baseline.name=="batch195" and not recheck:
        import river_profiles
        frozen = river_profiles.cases()
    if baseline.name=="batch194" and not recheck:
        import brook_profiles
        frozen = brook_profiles.cases()
    if baseline.name=="batch193" and not recheck:
        import tide_profiles
        frozen = tide_profiles.cases()
    pending_entry = set(frozen) - active if baseline.name in ("batch183","batch184","batch185","batch186","batch187","batch188","batch189","batch190","batch191","batch192","batch193","batch194","batch195","batch196","batch197","batch198","batch199","batch200","batch201","batch202","batch203","batch204","batch205","batch206","batch207","batch208","batch209","batch210","batch211","batch212","batch214","batch216","batch219","batch220","batch221","batch222","batch223","batch224","batch225","batch226","batch227") else set()
    checks = {}
    additions = {}
    outcomes = {}
    for c in cards:
        name = c["name"]
        if name not in previous["cards"] and c["status"] != "candidate" and not review165.reviewed(c) and not batch78.reviewed(c) and not spell_land.reviewed(c) and not atlas_profiles.reviewed(c) and not terra_profiles.reviewed(c) and not mosaic_profiles.reviewed(c) and not eclipse_profiles.reviewed(c) and not alchemy_profiles.reviewed(c) and not merge_profiles.reviewed(c) and not aligned_profiles.reviewed(c) and not table_profiles.reviewed(c):
            continue
        if len(scripts[name]) != 1 or not zh.get(name):
            continue
        script, = scripts[name]
        if pending_entry and name not in previous["cards"] and name not in frozen:
            continue
        spec = None if name in atlas_profiles.cases() or name in terra_profiles.cases() or name in mosaic_profiles.cases() or name in eclipse_profiles.cases() or name in alchemy_profiles.cases() or name in merge_profiles.cases() or name in aligned_profiles.cases() or name in table_profiles.cases() else profile(script)
        module = None if spec else (entry_profiles.profile(script) or modular.profile(script) or target_chain.profile(script) or creature_aura.profile(script) or static_scope.profile(script))
        if not spec and not module:
            if c["status"]=="candidate" and "\nK:" in script and "\nPT:" in script:
                outcomes[name] = {"deferred":mechanism_reuse.analyse(script)[1]}
            continue
        sha = fingerprint(script)
        expected_sha = c["script_sha256"]
        # Older inventories indexed a split spell under its first face only.
        # Bind the reviewed pair without editing the baseline inventory.
        if (expected_sha is None and name in pending_entry
                and name not in previous["cards"] and mosaic_profiles.reviewed(c)):
            expected_sha = mosaic_profiles.cases()[name]["script_sha256"]
        if expected_sha is None and name in pending_entry and alchemy_profiles.reviewed(c):
            expected_sha = alchemy_profiles.cases()[name]["script_sha256"]
        if expected_sha is None and name in pending_entry and aligned_profiles.reviewed(c):
            expected_sha = aligned_profiles.cases()[name]["script_sha256"]
        if name in pending_entry and table_profiles.reviewed(c):
            expected_sha = table_profiles.cases()[name]["script_sha256"]
        if sha != expected_sha or previous["cards"].get(name, sha) != sha:
            raise ValueError(f"Changed source {name}")
        if name not in active:
            additions[name] = sha
        if module:
            checks[name] = module
            if module.get("requires"):
                outcomes[name] = composition.evidence(module)
        else:
            kind, trigger, keys = spec
            checks[name] = dict(kind=kind, trigger=trigger, keys=keys,
                                lines=script.splitlines()[1:-1])
    # A front-face trigger alone cannot authorize a card with five other faces.
    # Only the Specialize catalog path assembles and fingerprints those scripts.
    for name in additions:
        if any(line.startswith("K:Specialize:") for line in scripts[name][0].splitlines()):
            if checks[name].get("target") != "Specialize":
                raise ValueError(f"Missing specialize face assembly for {name}")
    if pending_entry and set(additions) != set(frozen):
        raise ValueError("Entry cohort must be verified together")
    if not previous["cards"].keys() <= checks.keys() or not additions:
        raise ValueError("Missing previous coverage or no new complete profiles")
    if recheck and previous["cards"].keys() != checks.keys():
        raise ValueError("Recheck cannot add profiles")
    out.mkdir(exist_ok=True, parents=True)
    (out/"reuse.json").write_text(json.dumps(outcomes,ensure_ascii=False,sort_keys=True,indent=2),encoding="utf8")
    import mechanic_plan
    mechanic_plan.build(cards, scripts, checks, additions, out)
    suggested = preview_mechanic_cases(cards, additions, scripts)
    (out / "planned-checks.json").write_text(json.dumps(
        dict(engine=rev, candidates=additions, suggested=suggested),
        ensure_ascii=False, sort_keys=True, indent=2), encoding="utf8")
    if suggested:
        suites = Counter(entry.get("case") or "one of several" for entry in suggested)
        print("Plan dedicated checks:", dict(suites), flush=True)
    trial = dict(engine=rev, cards={**previous["cards"], **additions}, checks=checks)
    (out / "trial.json").write_text(json.dumps(trial, ensure_ascii=False, sort_keys=True, indent=2),encoding="utf8")
    print(len(additions), Counter(checks[n]["kind"] for n in additions), flush=True)
    return trial


def verify_delta(old, new, trial, *, reprint_batch=None):
    before = {c["name"]:c for c in old}
    after = {c["name"]:c for c in new}
    if before.keys() != after.keys() or len(after) != len(new) or len(before) != len(old):
        raise ValueError("Inventory mismatch")
    enabled = {}
    expected = {n for n in trial["cards"] if before[n]["status"] != "active"}
    # Terra includes a fixed set of additional prints of existing Atlas cards.
    aliases = atlas_profiles.OMEN_REVERSES if terra_profiles.cases().keys() <= expected else {}
    for name,c in after.items():
        b = before[name]
        # Only previously unmatched split cards may acquire a new fingerprint.
        # Require an exact reviewed face pair, the full printing set and a live probe.
        changed = b["script_sha256"] != c["script_sha256"]
        if changed and name in expected and name in mosaic_profiles.cases():
            row = mosaic_profiles.cases()[name]
            changed = not (row["group"] == "split" and b["script_sha256"] is None
                           and mosaic_profiles.reviewed(b) and c["probe"] == "loaded"
                           and c["script_sha256"] == row["script_sha256"]
                           and c["zh"] == row["zh"]
                           and c["prints"] == dict.fromkeys(row["printings"], "active"))
        if changed and name in expected and alchemy_profiles.reviewed(b):
            row = alchemy_profiles.cases()[name]
            changed = not ("local" in row and b["script_sha256"] is None
                           and c["probe"] == "loaded" and c["script_sha256"] == row["script_sha256"]
                           and c["zh"] == row["zh"]
                           and c["prints"] == dict.fromkeys(row["printings"], "active"))
        if changed and name in expected and aligned_profiles.reviewed(b):
            row = aligned_profiles.cases()[name]
            changed = not (b["script_sha256"] is None and ("local" in row or name == "Bind")
                           and c["probe"] == "loaded" and c["script_sha256"] == row["script_sha256"]
                           and c["zh"] == row["zh"]
                           and c["prints"] == dict.fromkeys(row["printings"], "active"))
        if changed and name in expected and table_profiles.reviewed(b):
            row = table_profiles.cases()[name]
            changed = not ((b["script_sha256"] is None or name in table_profiles.hosts())
                           and c["probe"] == "loaded" and c["script_sha256"] == row["script_sha256"]
                           and c["zh"] == row["zh"]
                           and c["prints"] == dict.fromkeys(row["printings"], "active"))
        if changed or b["prints"].keys() != c["prints"].keys():
            raise ValueError(f"Script or printing changed: {name}")
        if b["status"] == "active" and not set(b["cases"]) <= set(c["cases"]):
            raise ValueError(f"Lost coverage: {name}")
        if name in trial["cards"]:
            spec = trial.get("checks",{}).get(name,{})
            case = "catalog_modular::event_and_effects" if spec.get("kind")=="Modular" else "catalog_auto::paired_keyword_effects"
            if spec.get("kind") == "Entry":
                import entry_profiles
                import wave_profiles
                import burst_profiles, surge_profiles, stride_profiles, leap_profiles
                import cost_profiles, crest_profiles, tide_profiles, brook_profiles, river_profiles, delta_profiles, nova_profiles, pulse_profiles, orbit_profiles, solar_profiles, lunar_profiles, supplement_profiles, dawn_profiles, aurora_profiles, zenith_profiles, horizon_profiles, summit_profiles, alpine_profiles, ridge_profiles, vale_profiles, field_profiles, mesa_profiles, peak_profiles, spire_profiles
                case = (table_profiles.required(name)[0] if name in table_profiles.cases() else aligned_profiles.CASE if name in aligned_profiles.cases() else merge_profiles.CASE if name in merge_profiles.cases() else alchemy_profiles.CASE if name in alchemy_profiles.cases() else eclipse_profiles.CASE if name in eclipse_profiles.cases() else mosaic_profiles.CASE if name in mosaic_profiles.cases() else terra_profiles.CASE if name in terra_profiles.cases() else atlas_profiles.CASE if name in atlas_profiles.cases() else spire_profiles.CASE if name in spire_profiles.cases() else peak_profiles.CASE if name in peak_profiles.cases() else mesa_profiles.CASE if name in mesa_profiles.cases() else field_profiles.CASE if name in field_profiles.cases() else vale_profiles.CASE if name in vale_profiles.cases() else ridge_profiles.CASE if name in ridge_profiles.cases() else alpine_profiles.CASE if name in alpine_profiles.cases() else summit_profiles.CASE if name in summit_profiles.cases() else horizon_profiles.CASE if name in horizon_profiles.cases() else zenith_profiles.CASE if name in zenith_profiles.cases() else aurora_profiles.CASE if name in aurora_profiles.cases() else dawn_profiles.CASE if name in dawn_profiles.cases() else supplement_profiles.CASE if name in supplement_profiles.cases() else lunar_profiles.CASE if name in lunar_profiles.cases() else solar_profiles.CASE if name in solar_profiles.cases() else orbit_profiles.CASE if name in orbit_profiles.cases() else pulse_profiles.CASE if name in pulse_profiles.cases() else nova_profiles.CASE if name in nova_profiles.cases() else delta_profiles.CASE if name in delta_profiles.cases() else river_profiles.CASE if name in river_profiles.cases() else brook_profiles.CASE if name in brook_profiles.cases() else tide_profiles.CASE if name in tide_profiles.cases() else
                    crest_profiles.CASE if name in crest_profiles.cases() else
                    cost_profiles.CASE if name in cost_profiles.cases() else
                    leap_profiles.CASE if name in leap_profiles.cases() else
                    stride_profiles.CASE if name in stride_profiles.cases() else
                    surge_profiles.CASE if name in surge_profiles.cases() else
                        burst_profiles.RECOVERY_CASE if name in burst_profiles.recovered() else
                        burst_profiles.CASE if name in burst_profiles.cases() else
                        wave_profiles.CASE if name in wave_profiles.cases() else
                        entry_profiles.TRIGGER if name in entry_profiles.triggers() else entry_profiles.CASE)
            if spec.get("kind") == "StaticScope":
                case = ("catalog_conditional_boost::printed_conditions" if spec["scope"] == "self"
                        else "catalog_anthem::continuous_scope_and_source_removal")
            if spec.get("kind") == "CreatureAura":
                case = "catalog_aura::enchant_and_lose_host"
            if spec.get("landFace") and spell_land.LAND_CASE not in c["cases"]:
                raise ValueError(f"Missing land-side evidence: {name}")
            if (c["status"] != "active" or c["script_sha256"] != trial["cards"][name]
                    or case not in c["cases"] or not set(spec.get("requires",())) <= set(c["cases"])
                    or (spec.get("creature",True) and "catalog_combat::every_admitted_creature_attacks_and_checks_evasion" not in c["cases"])):
                raise ValueError(f"Incomplete evidence: {name}")
        for key,status in c["prints"].items():
            if status == b["prints"][key]:
                continue
            if key in aliases:
                if (name != aliases[key] or status != "active" or b["prints"][key] != "outside_search"
                        or b["status"] != "active" or b["prints"].get(key[:-1]) != "active"
                        or atlas_profiles.CASE not in b["cases"]
                        or trial["cards"].get(name) != atlas_profiles.cases()[name]["script_sha256"]):
                    raise ValueError(f"Unexpected Omen reprint change: {name} {key}")
                enabled[key] = name
                continue
            if reprint_batch is not None:
                prior = "other_layout" if key in reprint_batch.reversible else "outside_search"
                # Early catalog families predate approved_keywords.json. Only
                # exact pinned scripts with retained effect evidence can alias.
                legacy = getattr(reprint_batch, "legacy_scripts", {}).get(name)
                retained = bool(legacy and legacy == b["script_sha256"] and b["cases"])
                if (reprint_batch.extra.get(key) != name or b["status"] != "active"
                        or b["prints"][key] != prior or status != "active"
                        or not (name in trial["cards"] or retained)):
                    raise ValueError(f"Unexpected reprint change: {name} {key}")
                enabled[key] = name
                continue
            if (name not in trial["cards"] or status != "active"
                    or b["status"] != "candidate" and not review165.reviewed(b) and not batch78.reviewed(b) and not atlas_profiles.reviewed(b) and not terra_profiles.reviewed(b) and not mosaic_profiles.reviewed(b) and not eclipse_profiles.reviewed(b) and not alchemy_profiles.reviewed(b) and not merge_profiles.reviewed(b) and not aligned_profiles.reviewed(b) and not table_profiles.reviewed(b) and not (spec.get('landFace') and spell_land.reviewed(b))):
                raise ValueError(f"Unexpected change: {name} {key}")
            enabled[key] = name
    if reprint_batch is not None:
        if expected or enabled != reprint_batch.extra:
            raise ValueError("Incomplete reprint batch")
        return enabled
    if (not expected or not aliases.items() <= enabled.items()
            or {name for key, name in enabled.items() if key not in aliases} != expected):
        raise ValueError("Trial cards do not match newly enabled printings")
    return enabled


def check_worker(folder, executable, report, table_hash):
    suites = {"smoke.py"} | {p.name for p in HERE.glob("*_smoke.py")}
    actual = {n:hashlib.sha256((folder/n).read_bytes()).hexdigest() for n in (executable,"printings.tsv")}
    if (not report["passed"] or not report["unchanged"] or actual != report["sha256"]
            or report["exit_codes"] != dict.fromkeys(suites,0)):
        raise ValueError(f"Missing, failed or stale protocol evidence for {folder}")
    header, body = (folder/"printings.tsv").read_bytes().split(b"\n",1)
    if (header.decode().upper().split("\t") != ["SA27",actual[executable].upper(),table_hash.upper()]
            or hashlib.sha256(body).hexdigest() != table_hash):
        raise ValueError("Wrong printing catalog for worker")


def check_new_printings(platform, worker, out, enabled, report, jobs=1):
    delta = out/"new-printings.json"
    delta.write_text(json.dumps(enabled, sort_keys=True), encoding="utf8")
    receipt = out/f"per-print-{platform}.json"
    prefix = ([sys.executable] if platform == "win" else ["wsl.exe","-d","Ubuntu","--exec","python3"])
    subprocess.run(prefix+["-B","-X","utf8","Tools/SaBridge/replay_printings.py",
                           "--worker",worker.as_posix(),"--trial",(out/"trial.json").as_posix(),
                           "--jobs",str(jobs),"--delta",delta.as_posix(),"--output",receipt.as_posix()],check=True)
    if json.loads(receipt.read_bytes()) != dict(worker=report["sha256"][worker.name], passed=enabled):
        raise ValueError(f"Stale or incomplete printing replay for {platform}")


def replace_staged(src,dst):
    # Windows file scanners may momentarily hold the newly copied worker,
    # including while a failed installation is rolling back.
    for attempt in range(6):
        try:
            os.replace(src,dst)
            return
        except PermissionError:
            if os.name!="nt" or attempt==5:
                raise
            time.sleep(0.05 * 2**attempt)


def install(pairs):
    # Keep originals until all replacements have succeeded. Publish the approval last.
    with tempfile.TemporaryDirectory(dir=ROOT/".tools") as td:
        copied = []
        try:
            for i,(src,dst) in enumerate(pairs):
                dst.parent.mkdir(exist_ok=True,parents=True)
                backup = Path(td)/f"before-{i}" if dst.exists() else None
                if backup:
                    shutil.copyfile(dst,backup)
                tmp = Path(td)/f"after-{i}"
                shutil.copyfile(src,tmp)
                if tmp.read_bytes() != src.read_bytes():
                    raise ValueError(f"Failed staging {dst}")
                replace_staged(tmp,dst)
                copied.append((dst,backup))
        except BaseException:
            for dst,backup in reversed(copied):
                if backup:
                    replace_staged(backup,dst)
                else:
                    dst.unlink()
            raise


def run_batch(number, promote, recheck=False, serial=False, preview=False):
    if os.environ.get("MTGB_SA_PROGRAM_PREVIEW") and not preview:
        raise ValueError("A diagnostic composition run is preview-only")
    if preview and (promote or recheck):
        raise ValueError("A diagnostic preview cannot promote or replace a previous verification")
    started=time.monotonic()
    timings={}
    baseline = Path(".tools/sa-plan")/f"batch{number-1}"
    out = baseline.parent/f"batch{number}"
    folders = {"win":Path(f".tools/sa-check-current/worker{number}"),
               "linux":Path(f".tools/sa-check-current/linux{number}")}
    executables = {"win":"mtgb-sa.exe","linux":"mtgb-sa"}
    if recheck:
        if not (out/"promoted.json").exists():
            raise ValueError("Only recheck a completed batch")
        out = out/"recheck"
    if (out/"promoted.json").exists():
        raise ValueError("This batch is already published locally")
    os.environ.setdefault("CARGO_TARGET_DIR",str(Path(tempfile.gettempdir())/"mtgb-sa-build"))
    os.environ["CARGO_NET_OFFLINE"]="true"
    os.environ.setdefault("CARGO_BUILD_JOBS","2")
    meta=json.loads(subprocess.check_output(["cargo","metadata","--manifest-path",HERE/"Cargo.toml",
                                              "--offline","--locked","--format-version","1"]))
    engine, = [Path(p["manifest_path"]).parent for p in meta["packages"] if p["name"]=="mtg-meter"]
    root = subprocess.check_output(["git","-C",engine,"rev-parse","--show-toplevel"],text=True).strip()
    reprint_batch = reprints.BATCHES.get(number)
    if reprint_batch is not None:
        # Physical variants only. Reuse the exact previously promoted rules,
        # including all effect profiles, and verify the inventory delta below.
        if not (baseline/"promoted.json").is_file():
            raise ValueError("Missing promoted script baseline")
        approved = (baseline/"trial.json").read_bytes()
        trial = json.loads(approved)
        if not recheck and APPROVED.read_bytes() != approved:
            raise ValueError(f"Reprints require the unchanged batch {number-1} script catalog")
        out.mkdir(exist_ok=True, parents=True)
        (out/"trial.json").write_bytes(approved)
    else:
        trial = prepare(root,baseline,out,recheck)
    timings["prepare"]=round(time.monotonic()-started,2)
    trial_path = out/"trial.json"
    os.environ["MTGB_SA_TRIAL"]=trial_path.as_posix()
    os.environ["MTGB_SA_BATCH"]=str(number)
    # First admission requires real Unity callbacks as input to the release
    # test. Rechecks of an already installed catalog can use the fixed choices.
    unity = None
    triggers = None
    tag = {185:"TRIGGER", 186:"WAVE", 187:"BURST", 188:"RECOVERY", 189:"SURGE", 190:"STRIDE", 191:"LEAP", 192:"COST", 193:"CREST", 194:"TIDE", 195:"BROOK", 196:"RIVER", 197:"DELTA", 198:"NOVA", 199:"PULSE", 200:"ORBIT", 201:"SOLAR", 202:"LUNAR", 203:"SUPPLEMENT", 204:"DAWN", 205:"AURORA", 206:"ZENITH", 207:"HORIZON", 208:"SUMMIT", 209:"ALPINE", 210:"RIDGE", 211:"VALE", 212:"FIELD", 213:"MESA", 215:"PEAK", 217:"SPIRE", 220:"ATLAS", 221:"TERRA", 222:"MOSAIC", 223:"ECLIPSE", 224:"ALCHEMY", 225:"MERGE", 226:"ALIGNED", 227:"TABLE", 228:"HOST"}.get(number)
    if tag and promote and (not recheck or (number >= 186 and os.environ.get(f"MTGB_SA_{tag}_RECEIPTS"))):
        triggers = Path(os.environ[f"MTGB_SA_{tag}_RECEIPTS"]).resolve(strict=True)
        trigger_frames = triggers.with_name("frames.jsonl").read_bytes()
        trigger_replies = triggers.read_bytes()
        if not trigger_frames or not trigger_replies:
            raise ValueError("Missing Unity trigger evidence")
        os.environ[f"MTGB_SA_{tag}_FRAMES"] = str((out/"trigger-replayed.jsonl").resolve())
    if number == 184 and promote and not recheck:
        unity = Path(os.environ["MTGB_SA_ENTRY_RECEIPTS"]).resolve(strict=True)
        frames = unity.with_name("frames.jsonl").read_bytes()
        callbacks = unity.read_bytes()
        if not frames or not callbacks:
            raise ValueError("Missing Unity entry evidence")
        os.environ["MTGB_SA_ENTRY_FRAMES"] = str((out/"entry-replayed.jsonl").resolve())
        alt = unity.parent / "alternatives"
        alt_frames = (alt/"frames.jsonl").read_bytes()
        alt_callbacks = (alt/"unity.jsonl").read_bytes()
        if not alt_frames or not alt_callbacks:
            raise ValueError("Missing supplemental Unity evidence")
        os.environ["MTGB_SA_ALT_FRAMES"] = str((out/"alternatives-replayed.jsonl").resolve())
        os.environ["MTGB_SA_ALT_RECEIPTS"] = str(alt/"unity.jsonl")
    python = [sys.executable,"-B","-X","utf8"]
    def run(label,cmd):
        print(label,flush=True)
        begin=time.monotonic()
        with (out/(label+".log")).open("wb") as stream:
            subprocess.run(cmd,stdout=stream,stderr=subprocess.STDOUT,check=True)
        timings[label]=round(time.monotonic()-begin,2)
    run("unit",python+["-m","unittest","discover","-s",HERE/"tests","-p","test_*.py"])
    run("build",["pwsh","-NoProfile","-File",HERE/"build.ps1","-OutputDirectory",folders["win"],
                 "-StageLinuxDirectory",folders["linux"]])
    if preview:
        # A fast turn for adapting prompts. Never call verify_delta, emit receipts
        # or install workers in this mode. Final admission always runs both lanes.
        run("preview",python+[HERE/"preview_profiles.py","--batch",str(number)])
        print((out/"preview.log").read_text(encoding="utf8"),flush=True)
        return
    # migration --verify runs the full release tests with per-card attribution.
    # Both protocol lanes read only staged files, independent of the Cargo build.
    def verify_engine():
        run("migration",python+[HERE/"migration.py","--runtime",folders["win"],"--out",out,
                                "--verify","--baseline",baseline])
        return verify_delta(inventory(baseline,trial["engine"]),inventory(out,trial["engine"]),trial,
                            reprint_batch=reprint_batch)
    def protocol(platform):
        label=platform+"-protocol"
        report=out/(label+".json")
        folder=folders[platform]
        exe=executables[platform]
        prefix=python if platform=="win" else ["wsl.exe","-d","Ubuntu","--exec","env",
            "MTGB_SA_TRIAL="+trial_path.as_posix(),"python3","-B","-X","utf8"]
        if platform == "linux" and os.environ.get("MTGB_SA_PROFILE_JOBS"):
            prefix.insert(prefix.index("python3"), "MTGB_SA_PROFILE_JOBS="+os.environ["MTGB_SA_PROFILE_JOBS"])
        run(label,prefix+["Tools/SaBridge/validate_runtime.py","--jobs","3","--worker",
                         (folder/exe).as_posix(),"--report",report.as_posix()])
    if serial:
        # Keep rustc's incremental cache writes separate from the WSL swap peak.
        enabled=verify_engine()
        for platform in folders:
            protocol(platform)
    else:
        with ThreadPoolExecutor(3) as pool:
            evidence=pool.submit(verify_engine)
            list(pool.map(protocol,folders))
            enabled=evidence.result()
    plan=json.loads((out/"plan.json").read_text(encoding="utf8"))
    pairs=[]
    for platform,folder in folders.items():
        exe=executables[platform]
        report=json.loads((out/(platform+"-protocol.json")).read_text(encoding="utf8"))
        check_worker(folder,exe,report,plan["printing_sha256"])
        check_new_printings(platform, folder/exe, out, enabled, report, 1 if serial else 4)
        if number == 228:
            # These physical cards belong to dedicated zones. A normal
            # hand/cast smoke test would reject them or bypass their rules.
            prefix = python if platform == "win" else ["wsl.exe", "-d", "Ubuntu", "--exec", "python3", "-B", "-X", "utf8"]
            mode_log = out / ("auxiliary-" + platform + ".jsonl")
            cmd = prefix + ["Tools/SaBridge/variants/protocol/run.py", "--worker", (folder/exe).as_posix()]
            run(platform + "-modes", cmd + ["--out", mode_log.as_posix()])
            run(platform + "-check-modes", cmd + ["--verify", mode_log.as_posix()])
        check_worker(folder,exe,report,plan["printing_sha256"])
        dest=ROOT/("Assets/StreamingAssets/SaRuntime" if platform=="win" else ".tools/sa-server-linux")
        pairs.extend((folder/n,dest/n) for n in [exe,"printings.tsv","Rust-Licenses.txt","SA-LICENSE.txt","SA-NOTICE.txt"]
                     if (folder/n).resolve() != (dest/n).resolve())
    if trial != json.loads(trial_path.read_text(encoding="utf8")):
        raise ValueError("Trial changed during verification")
    summary = dict(names=len(set(enabled.values())),printings=len(enabled),cases=plan["case_links"])
    if number == 228:
        from variants.protocol.coverage import audit
        summary.update(audit(out))
    if reprint_batch is not None:
        summary.update(names=0, reprinted_names=len(set(enabled.values())))
    elif atlas_profiles.OMEN_REVERSES.items() <= enabled.items():
        reprinted = set(atlas_profiles.OMEN_REVERSES.values())
        summary.update(names=summary["names"] - len(reprinted), reprinted_names=len(reprinted))
    timings["total_before_install"]=round(time.monotonic()-started,2)
    if triggers:
        if triggers.read_bytes()!=trigger_replies or (out/"trigger-replayed.jsonl").read_bytes()!=trigger_frames:
            raise ValueError("Unity callbacks or the replayed trigger frames changed")
        (out/"trigger-unity.jsonl").write_bytes(trigger_replies)
        summary.update(unity_actions=len(trigger_replies.splitlines()),
                       frames_sha256=hashlib.sha256(trigger_frames).hexdigest())
    (out/"timings.json").write_text(json.dumps(timings,indent=2,sort_keys=True),encoding="utf8")
    if unity:
        if unity.read_bytes() != callbacks or (out/"entry-replayed.jsonl").read_bytes() != frames:
            raise ValueError("Unity callbacks or the replayed entry frames changed")
        if (alt/"unity.jsonl").read_bytes() != alt_callbacks or (out/"alternatives-replayed.jsonl").read_bytes() != alt_frames:
            raise ValueError("Supplemental Unity callbacks or frames changed")
        (out/"entry-unity.jsonl").write_bytes(callbacks)
        (out/"alternatives-unity.jsonl").write_bytes(alt_callbacks)
        summary.update(unity_actions=len(callbacks.splitlines())+len(alt_callbacks.splitlines()),
                       frames_sha256=hashlib.sha256(frames).hexdigest(),
                       alternatives_sha256=hashlib.sha256(alt_frames).hexdigest())
    if promote:
        receipt=out/"verified.json"
        receipt.write_text(json.dumps(summary),encoding="utf8")
        install(pairs+[(trial_path,APPROVED),(receipt,out/"promoted.json")])
    print("Promoted locally" if promote else "Verified only",summary)


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch",required=True,type=int)
    parser.add_argument("--serial",action="store_true",help="Run engine, Windows and Linux checks sequentially to limit peak resource usage")
    parser.add_argument("--recheck",action="store_true",help="Rebuild a promoted batch with identical card identities")
    parser.add_argument("--promote",action="store_true",help="Install both local workers only on success")
    parser.add_argument("--preview", action="store_true", help="Stage a new batch and replay related Windows profiles only, without admission")
    args=parser.parse_args()
    os.chdir(ROOT)
    run_batch(args.batch,args.promote,args.recheck,args.serial,args.preview)
