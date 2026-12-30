"""Deterministic Limited matches for SA's public wire protocol.

Use real product sheets and Cube lists, with simulated picks and deckbuilding.
This exercises the resulting decks, not the Unity draft room or its AI.
"""

import json
import random
from collections import Counter, defaultdict
from functools import lru_cache
from itertools import combinations
from pathlib import Path
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[2]
STREAMING = ROOT / "Assets/StreamingAssets"
MODES = ("sealed", "draft", "cube", "omniscience-draft", "rochester")
COLORS = (1, 2, 4, 8, 16)
LANDS = ("Plains", "Island", "Swamp", "Mountain", "Forest")


@lru_cache(maxsize=1)
def _catalog():
    products = json.loads((STREAMING / "SealedBoosters.json").read_bytes())["products"]
    with (STREAMING / "SaRuntime/printings.tsv").open(encoding="utf8") as f:
        next(f)
        approved = dict(line.rstrip().split("\t", 1) for line in f)
    prints = defaultdict(list)
    for key, name in approved.items():
        prints[name].append(key)
    cubes = {}
    with ZipFile(STREAMING / "CardData/Construction.zip") as archive:
        for path in sorted(archive.namelist()):
            if not path.startswith("cube/") or not path.endswith(".dck"):
                continue
            pool = []
            main = False
            for raw in archive.read(path).decode("utf-8-sig").splitlines():
                line = raw.strip()
                if line.startswith("["):
                    main = line.lower() == "[main]"
                elif main and line and not line.startswith("#"):
                    count, card = line.split(" ", 1)
                    name, edition, *version = card.split("|")
                    edition = {"PLIST": "PLST", "MPS_GRN": "MED"}.get(edition, edition)
                    candidates = [k for k in prints[name] if k.startswith(edition + "/")]
                    if not candidates:
                        raise ValueError(f"No registered printing in {path}: {card}")
                    key = edition + "/" + (version[0].strip("[]") if version else "")
                    pool.extend([key if key in candidates else candidates[0]] * int(count))
            if len(pool) < 360:
                raise ValueError(f"Incomplete cube {path}")
            cubes[Path(path).stem] = pool
    needed = {k for p in products for k in p["keys"]}
    needed.update(k for pool in cubes.values() for k in pool)
    if not needed <= approved.keys():
        raise ValueError(f"Unregistered Limited cards: {sorted(needed - approved.keys())[:5]}")
    with ZipFile(ROOT / "Tools/SaBridge/data/printing-faces.zip") as archive:
        with archive.open("catalog.jsonl") as src:
            types = {row["key"]: row["faces"][0]["types"] for line in src
                     if (row := json.loads(line))["key"] in needed}
    meta = {}
    with (STREAMING / "CardSearch.jsonl").open(encoding="utf-8-sig") as src:
        for line in src:
            row = json.loads(line)
            key = row["key"]
            if key not in needed:
                continue
            rarity = {"uncommon": .4, "rare": .8, "mythic": 1}.get(row["rarity"], 0)
            mv = row["manaValue"]
            creature = "Creature" in types[key]
            land = "Land" in types[key]
            meta[key] = (row["colors"], mv, creature, land, rarity)
    # This promo is absent from CardSearch. Its face in printing-faces.zip
    # has a single black pip. Keep the promo identity and no rarity bonus.
    if "PAL04/F11" in needed and approved["PAL04/F11"] == "Booster Tutor":
        meta.setdefault("PAL04/F11", (4, 1, False, False, 0))
    if meta.keys() != needed:
        raise ValueError("Missing Limited metadata")
    basics = {bit: next(k for k in prints[name] if k.startswith("10E/"))
              for bit, name in zip(COLORS, LANDS)}
    return products, cubes, meta, basics


def _pack(product, rng):
    # Match SealedBoosterCatalog's layout weights, common color balance and
    # without-replacement sampling within each sheet.
    layouts = product["layouts"]
    layout = rng.choices(layouts, [row["weight"] for row in layouts])[0]
    pack = []
    for index, count in Counter(layout["draws"]).items():
        sheet = product["sheets"][index]
        pool = dict(zip(sheet["ids"], sheet["weights"]))
        for i in range(count):
            color = COLORS[i] if sheet["balance"] and count >= 5 and i < 5 else None
            ids = [k for k in pool if product["colors"][k] == color and pool[k]] or list(pool)
            key = rng.choices(ids, [pool[k] for k in ids])[0]
            del pool[key]
            pack.append(product["keys"][key])
    return pack


def _score(data, mask, omni):
    colors, mv, creature, land, bonus = data
    if land:
        return -10
    if omni:
        return .55 * min(mv, 9) + .9 * creature + bonus
    return 2.0 * creature + bonus - abs(mv - 3) * .45 - 6 * bool(colors & ~mask)


def _draft(mode, source, rng, meta):
    omni = mode == "omniscience-draft"
    seats = 8
    pools = [[] for _ in range(seats)]
    colors = rng.sample([a | b for a, b in combinations(COLORS, 2)], seats)
    if mode == "cube":
        cards = rng.sample(source, seats * 3 * 15)

    def pick(seat, pack):
        best = max(pack, key=lambda key: _score(meta[key], colors[seat], omni) + rng.random())
        pack.remove(best)
        pools[seat].append(best)

    for wave, direction in enumerate((1, -1, 1)):
        if mode == "cube":
            start = 15 * seats * wave
            packs = [cards[i:i + 15] for i in range(start, start + seats * 15, 15)]
        else:
            packs = [_pack(source, rng) for _ in range(seats)]
        for seat, pack in enumerate(packs):
            if mode == "rochester":
                opener = seat if direction == 1 else seats - 1 - seat
                for i in range(len(pack)):
                    offset = min(i, 2 * seats - 1 - i)
                    pick((opener + direction * offset) % seats, pack)
            else:
                for i in range(len(pack)):
                    pick((seat + direction * i) % seats, pack)
    return pools[0], pools[seats // 2]


def _build(pool, meta, basics, omni):
    choices = [(a, b) for a, b in combinations(COLORS, 2)]
    a, b = max(choices, key=lambda pair: sum(
        2 + int(meta[k][2]) for k in pool
        if not meta[k][3] and not meta[k][0] & ~(pair[0] | pair[1])))
    picks = sorted(pool, key=lambda k: _score(meta[k], a | b, omni), reverse=True)
    spells = picks[:40 if omni else 23]
    reserve = picks[len(spells):]
    # Omniscience prefers a landless deck, but a 14-card booster can force
    # lands into the last slots. Preserve the original draft pool.
    if len(spells) < 40:
        demand = {bit: sum(bool(meta[k][0] & bit) for k in spells) for bit in COLORS}
        demand[a] += 1
        demand[b] += 1
        counts = Counter()
        for _ in range(40 - len(spells)):
            bit = max(COLORS, key=lambda c: demand[c] / (counts[c] + .5))
            counts[bit] += 1
            spells.append(basics[bit])

    def entries(keys):
        return [dict(setCode=k.split("/", 1)[0], collectorNumber=k.split("/", 1)[1], count=n)
                for k, n in Counter(keys).items()]

    deck = dict(cards=entries(spells), sideboard=entries(reserve))
    # Peasant Cube contains Cryptic Spires. Only copies in the main deck
    # need a choice when the other copies remain in the sideboard.
    spires = sum(k in ("2X2/332", "PLST/2X2-332") for k in spells)
    if spires:
        deck["crypticSpiresColors"] = "".join("WUBRG"[COLORS.index(bit)] for bit in (a,b)) * spires
    return deck


def cases(seed: int, rounds: int):
    """Yield mode/start pairs. Seeds stay stable as additional rounds are requested."""
    products, cubes, meta, basics = _catalog()
    for mode in MODES:
        rng = random.Random(f"limited:{seed}:{mode}")
        choices = list(cubes) if mode == "cube" else list(products)
        for i in range(rounds):
            if i % len(choices) == 0:
                rng.shuffle(choices)
            product = choices[i % len(choices)]
            label = product if mode == "cube" else product["code"]
            if mode == "sealed":
                pools = [[k for _ in range(6) for k in _pack(product, rng)] for _ in range(2)]
            else:
                source = cubes[product] if mode == "cube" else product
                pools = _draft(mode, source, rng, meta)
            decks = [_build(p, meta, basics, mode == "omniscience-draft") for p in pools]
            yield mode, dict(session=f"stress-{mode}-{label}-{seed}-{i}", formatId=mode,
                             seed=rng.randrange(1, 2**31), startingLife=20,
                             firstPlayerSeat=1 + i % 2, aiSeats=[2], decks=decks)
