"""Deterministic SA starts for the local match stress runner.

The Commander fixtures extend expedition lists and their reward pools to
99+1. They are generated decks, not claims about their competitive strength.
No stacked opening hands, preselected choices, or deck-check exemptions.
"""
from collections import Counter, defaultdict
from functools import lru_cache
import json
from pathlib import Path
from random import Random

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DATA = ROOT / "Assets/StreamingAssets"
EX = ROOT / "ThirdParty/CardData/Expedition"
BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")


def _cards(keys):
    return [dict(setCode=k.split("/", 1)[0], collectorNumber=k.split("/", 1)[1], count=n)
            for k, n in Counter(keys).items()]


def _read_dck(path):
    group = ""
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if line.startswith("["):
            group = line.strip("[]").lower()
        elif group in ("main", "commander") and line[:1].isdigit():
            _, label = line.split(" ", 1)
            yield group, label.split("|")[0].strip()


@lru_cache(maxsize=1)
def _data():
    keys = {}
    runtime = DATA / "SaRuntime/printings.tsv"
    for line in runtime.read_text(encoding="utf8").splitlines()[1:]:
        key, name = line.split("\t")
        keys[key] = name
    constructed = []
    for path in sorted((ROOT / "Decks").glob("*.mdk")):
        text = path.read_text(encoding="utf-8-sig")
        if "#commander" in text or "#main" not in text:
            continue
        main = text.split("#main", 1)[1].split("!side")[0].splitlines()
        cards = [key for line in main if line[:1].isdigit()
                 for count, key in [line.split()] for _ in range(int(count))]
        if len(cards) == 60 and all(k in keys for k in cards):
            constructed.append(cards)
    if len(constructed) < 4:
        raise ValueError("Need four 60-card project decks")
    pools = defaultdict(list)
    for line in (HERE / "variants/special.jsonl").read_text(encoding="utf8").splitlines():
        row = json.loads(line)
        pools[row["kind"]].append(row["printings"][0])
    lists = {}
    for path in sorted(EX.glob("*/*.dck")):
        if path.stem.endswith("_rewards"):
            continue
        deck = list(_read_dck(path))
        leaders = [n for group, n in deck if group == "commander"]
        if len(leaders) != 1:
            continue
        reward = path.with_name(path.stem + "_rewards.dck")
        lists[leaders[0]] = ([n for group, n in deck if group == "main"],
                             [n for _, n in _read_dck(reward)] if reward.exists() else [])
    names = set(BASICS) | set(lists) | {n for starter, rewards in lists.values() for n in starter + rewards}
    index = {}
    with (DATA / "CardSearch.jsonl").open(encoding="utf8") as f:
        for line in f:
            row = json.loads(line)
            name = row["name"]
            if (name in names and name not in index and keys.get(row["key"]) == name
                    and row["games"] & 1):
                index[name] = row
    return constructed, pools, lists, index


@lru_cache(maxsize=3)
def _rules(fmt):
    name = {"commander": "Commander", "duelcommander": "Duelcommander", "brawl": "Brawl"}[fmt]
    path = sorted((DATA / "DeckFormats" / name).glob("*.txt"))[-1]
    return {k: set(v.split("; ")) for line in path.read_text(encoding="utf-8-sig").splitlines()
            for k, _, v in [line.partition(":")] if k in {"Banned", "BannedCommander", "Additional"}}


def _commanders(fmt, count, rng):
    _, _, lists, index = _data()
    rules = _rules(fmt)
    legal = set(index) - rules.get("Banned", set())
    if fmt == "brawl":
        legal &= rules["Additional"]
    leaders = sorted((legal & lists.keys()) - rules.get("BannedCommander", set()))
    decks = []
    for leader in rng.sample(leaders, count):
        colors = index[leader]["identity"]
        lands = [n for i, n in enumerate(BASICS) if colors & (1 << i)]
        starter, rewards = lists[leader]
        # A mana value of zero includes lands. Use basic lands for the mana
        # base so that color balance does not depend on the artwork selected.
        available = sorted(n for n in legal if n != leader and index[n]["manaValue"] > 0
                           and not index[n]["identity"] & ~colors)
        deck = list(dict.fromkeys(n for n in starter if n in available))
        for options in (rewards, available):
            pool = sorted((set(options) & set(available)) - set(deck))
            rng.shuffle(pool)
            deck.extend(pool[:max(0, 61 - len(deck))])
        if not lands or len(deck) != 61:
            raise ValueError(f"Insufficient legal pool for {leader} ({fmt})")
        deck.extend(lands[i % len(lands)] for i in range(38))
        decks.append(dict(cards=_cards(index[n]["key"] for n in deck),
                          commanders=_cards([index[leader]["key"]])))
    return decks


def cases(seed: int, rounds: int):
    constructed, pools, _, _ = _data()
    rng = Random(seed)
    for _ in range(rounds):
        for mode, seats, life in (("commander", 4, 40), ("duelcommander", 2, 20),
                                  ("brawl", 2, 25), ("two_headed_giant", 4, 30),
                                  ("archenemy", 4, 20), ("planechase", 4, 20)):
            first = rng.randint(1, seats)
            fmt = mode if mode in ("commander", "duelcommander", "brawl") else "none"
            if fmt == "none":
                decks = [dict(cards=_cards(d)) for d in rng.sample(constructed, seats)]
            else:
                decks = _commanders(fmt, seats, rng)
            if mode == "archenemy":
                decks[first-1]["schemes"] = rng.sample(pools["Scheme"], 20)
            if mode == "planechase":
                planes = rng.sample(pools["Plane"], 36) + rng.sample(pools["Phenomenon"], 4)
                rng.shuffle(planes)
                decks[0]["planes"] = planes
            match_seed = rng.randrange(1, 2**31)
            yield mode, dict(session=f"random-{mode}-{match_seed}", seed=match_seed,
                             formatId=fmt, firstPlayerSeat=first, startingLife=life,
                             twoHeadedGiant=mode == "two_headed_giant", aiSeats=[], decks=decks)
