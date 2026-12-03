"""Rebuild the offline Commander index: python -m pip install requests ijson, then run this file.
The Spellbook bulk file supplies recipes; matched_by supplies the publisher's interchangeable
card lists (including hand-curated templates with no Scryfall query).
"""
import argparse
from collections import Counter
import gzip
import hashlib
import json
from pathlib import Path
import re
import time

import ijson
import requests
from requests.adapters import HTTPAdapter
from urllib3.util.retry import Retry

BULK = "https://json.commanderspellbook.com/variants.json.gz"
SEARCH = "https://api.scryfall.com/cards/search"
OUT = Path(__file__).resolve().parents[2] / "Assets/Resources/Menu/CommanderBracketIndex.txt"


def pages(session, url, params):
    while url:
        response = session.get(url, params=params, timeout=90)
        response.raise_for_status()
        page = response.json()
        yield from page.get("data", page.get("results", []))
        url, params = page.get("next_page") or page.get("next"), None
        time.sleep(.15)


def combination(v):
    if v["status"] != "OK" or not v["legalities"]["commander"]:
        return None
    effects = {item["feature"]["name"].lower() for item in v["produces"]}
    kinds = []
    if "mass land denial" in effects:
        kinds.append("land")
    if "infinite turns" in effects:
        kinds.append("turnLoop")
    elif "near-infinite turns" in effects:
        kinds.append("multiTurn")
    if effects.intersection({"win the game", "each opponent loses the game"}):
        kinds.append("win")
    if not kinds and any(x.startswith(("infinite ", "infinitely ")) for x in effects):
        kinds.append("infinite")
    if not kinds:
        return
    pieces = [(item["card"]["name"], item["mustBeCommander"], item["quantity"]) for item in v["uses"]]
    pieces += [(item["template"]["id"], item["mustBeCommander"], item["quantity"]) for item in v["requires"]]
    slots = tuple(sorted(pieces,key=lambda p:(isinstance(p[0],int),p)))
    for kind in kinds:
        yield kind, slots


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--bulk-file", type=Path, help="Use a previously downloaded variants.json.gz")
    args.add_argument("--template-cache", type=Path, help="Resume template requests for this bulk snapshot")
    options = args.parse_args()
    session = requests.Session()
    session.headers.update({"User-Agent": "MTGB-CommanderBracketIndex/2.0", "Accept": "application/json"})
    session.mount("https://", HTTPAdapter(max_retries=Retry(total=5, backoff_factor=1,
        status_forcelist=[429,500,502,503,504])))
    recipes = set()
    for kind, query in [("land", "otag:mass-land-denial"), ("turn", "otag:extra-turn")]:
        for card in pages(session, SEARCH, {"q":query,"unique":"cards"}):
            rules = " ".join([card.get("oracle_text", "")] + [f.get("oracle_text", "") for f in card.get("card_faces", [])])
            tag = "multiTurn" if kind == "turn" and re.search(r"take(?:s)? two extra turns",rules,re.I) else kind
            recipes.add((tag, ((card["name"],False,1),)))
    queries = {}
    def read_bulk(stream):
        for variant in ijson.items(stream, "variants.item"):
            for row in combination(variant):
                recipes.add(row)
                for slot in variant["requires"]:
                    template = slot["template"]
                    queries[template["id"]] = template["scryfallApi"]
    if options.bulk_file:
        with gzip.open(options.bulk_file,"rb") as stream:
            read_bulk(stream)
    else:
        with session.get(BULK,stream=True,timeout=120) as response:
            response.raise_for_status()
            with gzip.GzipFile(fileobj=response.raw) as stream:
                read_bulk(stream)

    names, templates, frequency = set(), {}, Counter()
    for _, pieces in recipes:
        for piece, _, _ in pieces:
            if isinstance(piece,int):
                templates[piece] = set()
            else:
                names.add(piece)
                frequency[piece] += 1
    cache = None
    if options.template_cache and options.bulk_file:
        digest = hashlib.sha256(options.bulk_file.read_bytes()).hexdigest()[:20]
        cache = options.template_cache / digest
        cache.mkdir(parents=True,exist_ok=True)
    for i, key in enumerate(sorted(templates,key=lambda k:(not queries[k],k)),1):
        members = templates[key]
        file = cache / f"{key}.json" if cache else None
        if file and file.exists():
            members.update(json.loads(file.read_text(encoding="utf-8")))
        else:
            if queries[key]:
                try:
                    members.update(card["name"] for card in pages(session,queries[key],None))
                except requests.HTTPError as error:
                    if error.response.status_code not in (400,404,422):
                        raise
                    members.clear()
            if not members:
                members.update(card["name"] for card in pages(session,"https://backend.commanderspellbook.com/cards/",
                    {"matched_by":key,"limit":500}))
            if file:
                file.write_text(json.dumps(sorted(members)),encoding="utf-8")
        names.update(members)
        if i%20==0: print(f"Templates {i}/{len(templates)}",flush=True)

    ids = {name:i+1 for i,name in enumerate(sorted(names))}
    lines = ["# Spellbook variants and template matches; Scryfall Tagger single cards"]
    lines += ["C\t"+name for name in ids]
    for key,members in sorted(templates.items()):
        lines.append("\t".join(["T",str(key),*(str(ids[name]) for name in sorted(members))]))
    rows = []
    for kind,pieces in recipes:
        # Index by the rarest named component so deck edits visit few candidate recipes.
        slots = []
        for piece,commander,qty in sorted(pieces,key=lambda p:(isinstance(p[0],int),frequency[p[0]],str(p[0]))):
            slot = "@"+str(piece) if isinstance(piece,int) else str(ids[piece])
            slots.extend([("*" if commander else "")+slot]*qty)
        rows.append("\t".join([kind,*slots]))
    if len(rows)<3000 or not templates or not any(templates.values()):
        raise ValueError("Incomplete source data")
    lines.extend(sorted(rows))
    temp = OUT.with_suffix(".tmp")
    temp.write_bytes(("\n".join(lines)+"\n").encode("utf-8"))
    temp.replace(OUT)
    print(f"{len(rows)} recipes including single cards; {len(templates)} templates; {sum(not m for m in templates.values())} empty")


if __name__ == "__main__":
    main()
