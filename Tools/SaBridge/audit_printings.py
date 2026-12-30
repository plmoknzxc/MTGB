"""Reconcile this SA build with all MTGB printings, including those missing from search."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
import os
from pathlib import Path
import tempfile

from catalog import ASSETS, BASICS, write
from card_data import printing_catalog
from batch78 import prototype
from reprints import REVERSIBLE
import atlas_profiles
import terra_profiles
import mosaic_profiles
import eclipse_profiles
import alchemy_profiles
import merge_profiles
import aligned_profiles, table_profiles


def expected_layout(name, key, modal_backs):
    if name in aligned_profiles.cases():
        return aligned_profiles.layout(name, key)
    if name in table_profiles.cases():
        return table_profiles.layout(name, key)
    if name in merge_profiles.cases():
        return merge_profiles.layout(name, key)
    if name in eclipse_profiles.cases():
        return eclipse_profiles.layout(name, key)
    if name in mosaic_profiles.cases():
        return mosaic_profiles.layout(name, key)
    if name in atlas_profiles.cases():
        return atlas_profiles.layout(name, key)
    if key in terra_profiles.VARIANTS.reversible:
        if terra_profiles.VARIANTS.extra[key] != name:
            raise ValueError("Unexpected Terra variant " + key)
        return "reversible_card"
    if key in REVERSIBLE:
        return "reversible_card"
    if prototype(name, key):
        return "prototype"
    return "modal_dfc" if name in modal_backs else "normal"


def audit_decks(folder, accepted, pending, output):
    """Check exact printings of the sample MDKs. Do not infer game eligibility."""
    if not folder.is_dir():
        raise ValueError(f"Expected an MDK directory: {folder}")
    zh = {}
    for filename in ("zh-CN.txt", "zh-CN.supplement.txt"):
        for row in (ASSETS / "CardTranslations" / filename).read_text(encoding="utf-8-sig").splitlines():
            parts = row.split("|", 2)
            if len(parts) >= 2 and parts[1]:
                zh.setdefault(parts[0], parts[1])
    gaps = ["deck\tprinting\tcount\tname\tzh\treason"]
    totals = {}
    for deck in sorted(folder.glob("*.mdk")):
        cards = Counter()
        for i, row in enumerate(deck.read_text(encoding="utf-8-sig").splitlines(), 1):
            row = row.strip()
            if not row or row.startswith(("#", "!")):
                continue
            parts = row.split()
            if len(parts) != 2 or not parts[0].isdecimal() or int(parts[0]) < 1 or "/" not in parts[1]:
                raise ValueError(f"Unsupported MDK entry in {deck.name} line {i}")
            cards[parts[1]] += int(parts[0])
        missing = Counter({k: n for k, n in cards.items() if k not in accepted})
        total = sum(cards.values())
        totals[deck.name] = dict(total=total, covered=total - sum(missing.values()),
                                 missing_printings=len(missing))
        for key, count in missing.most_common():
            reason, name = pending.get(key, ("unknown_printing", ""))
            gaps.append(f"{deck.stem}\t{key}\t{count}\t{name}\t{zh.get(name, name)}\t{reason}")
    write(output / "deck-gaps.tsv", "\ufeff" + "\n".join(gaps) + "\n")
    return totals


def audit(build, runtime, output, decks=None):
    report = json.loads((build / "mtgb-catalog-report.json").read_text(encoding="utf-8"))
    header, body = (runtime / "printings.tsv").read_text(encoding="utf-8").split("\n", 1)
    protocol, worker_hash, table_hash = header.lower().split("\t")
    if protocol != "sa5":
        raise ValueError("Unexpected SA protocol version")
    workers = [runtime / name for name in ("mtgb-sa.exe", "mtgb-sa") if (runtime / name).is_file()]
    if len(workers) != 1:
        raise ValueError("Expected a single platform-specific SA worker")
    if (hashlib.sha256(workers[0].read_bytes()).hexdigest() != worker_hash
            or hashlib.sha256(body.encode()).hexdigest() != table_hash or table_hash != report["sha256"]):
        raise ValueError("Worker, index and build report do not match")
    rows = body.splitlines()
    accepted = dict(row.split("\t") for row in rows)
    if len(accepted) != len(rows):
        raise ValueError("Duplicate SA printing key")
    modal_backs = report.get("modal_backs", {})
    if not modal_backs.keys() <= set(accepted.values()):
        raise ValueError("Unexpected modal mapping")
    if len(accepted) != report["accepted"] or len(set(accepted.values())) != report["scripts"]:
        raise ValueError("Unexpected script or printing count")
    pending = {}
    with (build / "mtgb-deferred.tsv").open(encoding="utf-8") as stream:
        for line in stream:
            reason, key, name = line.rstrip("\n").split("\t")
            if key in pending or key in accepted:
                raise ValueError(f"Conflicting entry: {key}")
            pending[key] = (reason, name)
    if Counter(reason for reason, _ in pending.values()) != report["deferred"]:
        raise ValueError("Deferred list does not match build report")
    search = set()
    with (ASSETS / "CardSearch.jsonl").open(encoding="utf-8-sig") as stream:
        for line in stream:
            entry = json.loads(line)
            key = entry["key"]
            if key in search or accepted.get(key, pending.get(key, (None, None))[1]) != entry["name"]:
                raise ValueError(f"Search data changed: {key}")
            if key in accepted and entry["layout"] != expected_layout(accepted[key], key, modal_backs):
                raise ValueError(f"Review SA layout: {key}")
            search.add(key)
    if len(search) != report["search_printings"] or not pending.keys() <= search:
        raise ValueError("Search data does not match build report")
    omen = atlas_profiles.OMEN_REVERSES.keys() & accepted.keys()
    if search & omen:
        raise ValueError("Omen reverse art unexpectedly in search")
    paired = omen | {k[:-1] for k in omen}
    promos = {}
    seen = set()
    families = Counter()
    with printing_catalog() as reference, reference.open(encoding="utf-8-sig") as stream:
        for line in stream:
            entry = json.loads(line)
            key, name = entry["key"], entry["name"]
            if key in seen:
                raise ValueError(f"Duplicate catalog key: {key}")
            seen.add(key)
            if key in accepted:
                faces = entry["faces"]
                back = modal_backs.get(name)
                if key in paired:
                    promos[key] = entry
                if key in omen:
                    if name != accepted[key] or name != atlas_profiles.OMEN_REVERSES[key]:
                        raise ValueError(f"Review Omen mapping: {key}")
                elif name in aligned_profiles.cases():
                    aligned_profiles.verify_printing(accepted[key], entry)
                elif name in table_profiles.cases():
                    table_profiles.verify_printing(accepted[key], entry)
                elif name in merge_profiles.cases():
                    merge_profiles.verify_printing(accepted[key], entry)
                elif name in alchemy_profiles.cases():
                    alchemy_profiles.verify_printing(accepted[key], entry)
                elif name in eclipse_profiles.cases():
                    eclipse_profiles.verify_printing(accepted[key], entry)
                elif name in mosaic_profiles.cases():
                    mosaic_profiles.verify_printing(accepted[key], entry)
                elif name in atlas_profiles.cases():
                    atlas_profiles.verify_printing(accepted[key], entry)
                elif (name != accepted[key] or entry["ambiguous"] or len(faces) != (2 if back else 1)
                        or faces[0]["name"] != name or back and (entry["splitType"] != "Modal"
                            or faces[1]["name"] != back or faces[1]["types"] != ["Land"])):
                    raise ValueError(f"Review SA mapping: {key} {name}")
                families["basic" if name in BASICS else "+".join(entry["faces"][0]["types"])] += 1
            elif key in pending and pending[key][1] != name:
                raise ValueError(f"Deferred printing changed: {key}")
            elif key not in pending:
                pending[key] = ("outside_search", name)
    if missing := (search | accepted.keys()) - seen:
        raise ValueError(f"Missing from catalog: {sorted(missing)[:5]}")
    for key in omen:
        atlas_profiles.verify_omen_pair(key, accepted[key], accepted, promos.get(key[:-1]), promos[key])
    # Deferred reprints of a supported name are missing printings, not missing scripts.
    covered_names = set(accepted.values())
    # One review task per missing name. Prefer the most informative normal
    # printing, then a special layout, then a catalog-only printing.
    missing_names = defaultdict(Counter)
    for reason, name in pending.values():
        if name not in covered_names:
            missing_names[name][reason] += 1
    priorities = ("outside_batch", "multiple_scripts", "no_exact_name", "other_layout", "outside_search")
    name_counts = Counter()
    tasks = ["reason\tname\tprintings\tall_reasons"]
    for name, reasons in sorted(missing_names.items()):
        primary = next(reason for reason in priorities if reason in reasons)
        name_counts[primary] += 1
        tasks.append(f"{primary}\t{name}\t{sum(reasons.values())}\t{','.join(sorted(reasons))}")
    candidates = name_counts["outside_batch"]
    if len(covered_names) != report["scripts"]:
        raise ValueError("Script count does not match supported names")
    counts = Counter(reason for reason, _ in pending.values())
    summary = dict(engine=report["engine"], sha256=table_hash, total=len(seen), scripts=report["scripts"],
                   accepted=len(accepted), families=families, remaining=len(pending), reasons=counts,
                   total_names=len(covered_names) + len(missing_names), remaining_names=len(missing_names),
                   remaining_names_with_candidate=candidates,
                   remaining_names_without_candidate=len(missing_names) - candidates,
                   remaining_name_reasons=name_counts)
    output.mkdir(parents=True, exist_ok=True)
    if decks is not None:
        summary["deck_printings"] = audit_decks(decks, accepted, pending, output)
    write(output / "remaining.tsv", "reason\tprinting\tname\n" + "".join(
        f"{reason}\t{key}\t{name}\n" for key, (reason, name) in sorted(pending.items())))
    write(output / "remaining-names.tsv", "\n".join(tasks) + "\n")
    write(output / "results.json", json.dumps(summary, indent=2, sort_keys=True) + "\n")
    print(json.dumps(summary))
    return accepted, pending, summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", type=Path, default=Path(os.environ.get(
        "CARGO_TARGET_DIR", Path(tempfile.gettempdir()) / "mtgb-sa-build")))
    parser.add_argument("--runtime", type=Path, default=ASSETS / "SaRuntime")
    parser.add_argument("--out", type=Path, default=ASSETS.parents[1] / ".tools/sa-audit")
    parser.add_argument("--decks", type=Path, help="Optional folder of sample .mdk decks to audit")
    args = parser.parse_args()
    audit(args.build, args.runtime, args.out, args.decks)
