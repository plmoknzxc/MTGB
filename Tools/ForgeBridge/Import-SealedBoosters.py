"""Import physical Draft/Play booster odds from MTGJSON. Refuse incomplete printing maps.

Source: https://mtgjson.com/api/v5/{set}.json.xz (MTGJSON, MIT).
Run from the project root. Download cache lives under Temp, outside the player.
"""
import concurrent.futures
import json
import lzma
import math
from datetime import date
from pathlib import Path
import sys
import requests

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "Assets/StreamingAssets"
CACHE = ROOT / "Temp/MTGJSON-Sealed"
SETS = """MSH SOS TMT ECL TLA SPM EOE FIN TDM DFT FDN DSK BLB OTJ MKM LCI WOE LTR MOM ONE BRO DMU SNC NEO VOW MID AFR
STX KHM ZNR M21 IKO THB ELD M20 WAR RNA GRN M19 DOM RIX XLN HOU AKH AER KLD
EMN SOI OGW BFZ ORI DTK FRF KTK M15 JOU BNG DGM GTC DKA ISD WWK ARB ALA
SHM LRW RAV CHK MRD ONS ODY INV USG TMP""".split()
NAMES = dict(line.split(" ",1) for line in """NAU 纳克提斯：沉没之境
MSH 漫威超级英雄
SOS 斯翠海文的秘密
TMT 忍者神龟
ECL 洛温黯影
TLA 降世神通：最后的气宗
SPM 漫威蜘蛛侠
EOE 永恒边缘
FIN 最终幻想
TDM 鞑契龙暴
DFT 乙太漂移
FDN 万智基础
DSK 暮悲邸：鬼屋惊魂
BLB 斑隆洛
OTJ 光雷驿镖客
MKM 卡洛夫庄园谋杀案
LCI 依夏兰迷窟
WOE 艾卓仙野
LTR 魔戒：中洲传说
MOM 邪军压境
ONE 非瑞克西亚：万界归一
BRO 兄弟之战
DMU 多明纳里亚：众志成城
SNC 新卡佩纳：喧嚣黑街
NEO 神河：霓朝纪
VOW 依尼翠：腥红婚誓
MID 依尼翠：黯夜猎踪
AFR 龙与地下城：被遗忘国度战记
STX 斯翠海文：魔法学校
KHM 凯德海姆
ZNR 赞迪卡再起
M21 核心系列 2021
IKO 依克黎：巨兽时空
THB 塞洛斯：冥途求生
ELD 艾卓王权
M20 核心系列 2020
WAR 火花之战
RNA 效忠拉尼卡
GRN 烽会拉尼卡
M19 核心系列 2019
DOM 多明纳里亚
RIX 决胜依夏兰
XLN 依夏兰
HOU 幻灭时刻
AKH 阿芒凯
AER 乙太之乱
KLD 卡拉德许
EMN 异月传奇
SOI 依尼翠暗影
OGW 守护者誓约
BFZ 再战赞迪卡
ORI 万智起源
DTK 鞑契龙王
FRF 龙命殊途
KTK 鞑契可汗
M15 核心系列 2015
JOU 尼兹之旅
BNG 天神创生
DGM 巨龙迷城
GTC 兵临古城
DKA 黑影笼罩
ISD 依尼翠
WWK 天地醒转
ARB 阿拉若新生
ALA 阿拉若断片
SHM 暗影荒原
LRW 洛温
RAV 拉尼卡：公会城
CHK 神河群英录
MRD 秘罗地
ONS 石破天惊
ODY 奥德赛
INV 大战役
USG 克撒传
TMP 暴风雨""".splitlines())
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]


def load_set(code):
    path = CACHE / (code + ".json.xz")
    if not path.exists():
        response = requests.get("https://mtgjson.com/api/v5/" + code + ".json.xz", timeout=45)
        response.raise_for_status()
        payload = response.content
        data = json.loads(lzma.decompress(payload))
        path.write_bytes(payload)
    else:
        data = json.loads(lzma.decompress(path.read_bytes()))
    return data["data"]


def released_expansions():
    entries = json.loads((ROOT / "Assets/Resources/SetBrowser/Catalog.json").read_text(encoding="utf-8-sig"))["entries"]
    by_code = {entry["code"]: entry for entry in entries}
    # The historical list covers releases through Marvel Super Heroes.
    cutoff = by_code["MSH"]["date"]
    today = date.today().isoformat()
    newer = {}
    for path in (ROOT / "ForgeRuntime/assets/res/editions").glob("*.txt"):
        metadata = {}
        with path.open(encoding="utf-8-sig") as stream:
            for raw in stream:
                line = raw.strip()
                if line.startswith("[") and line != "[metadata]":
                    break
                key, sep, value = line.partition("=")
                if sep:
                    metadata[key] = value
        code = metadata.get("Code")
        entry = by_code.get(code)
        if (entry and cutoff < entry["date"] <= today
                and metadata.get("Type") in ("Expansion", "Core") and metadata.get("Booster")):
            newer[code] = entry
    return sorted(newer.values(), key=lambda e: (e["date"], e["code"]), reverse=True)


def face_name(name):
    return name.split(" // ")[0].replace(". . .", "...").replace("…", "...").replace(" ...", "...").casefold()


def build(code, sets, catalog, names):
    data = sets[code]
    products = data["booster"]
    recipe = products["play"] if "play" in products else products["draft"]
    cards = {c["uuid"]: c for src in recipe["sourceSetCodes"] for c in sets[src]["cards"]}
    keys, ranks, colors = [], [], []
    indices = {}

    def resolve(uid):
        card = cards[uid]
        key = card["setCode"] + "/" + card["number"]
        local = catalog.get(key)
        if not local or face_name(local["name"]) != face_name(card["name"]):
            raise ValueError(f"{key} {card['name']} does not match local printing")
        if key not in indices:
            indices[key] = len(keys)
            keys.append(key)
            ranks.append({"common":"C", "uncommon":"U", "rare":"R", "mythic":"M", "special":"S", "bonus":"S"}[card["rarity"]])
            colors.append(local["colors"])
        return indices[key]

    sheets = []
    sheet_ids = {}
    for name, sheet in recipe["sheets"].items():
        weights = {}
        for uid, w in sheet["cards"].items():
            i = resolve(uid)
            weights[i] = weights.get(i, 0) + w
        assert sum(weights.values()) == sheet["totalWeight"] and min(weights.values()) > 0
        unit = math.gcd(*weights.values())
        sheet_ids[name] = len(sheets)
        sheets.append(dict(ids=list(weights), weights=[w // unit for w in weights.values()],
                           balance=sheet.get("balanceColors", False)))
    layouts = []
    sizes = set()
    for b in recipe["boosters"]:
        sizes.add(sum(b["contents"].values()))
        draws = [sheet_ids[n] for n, count in b["contents"].items() for _ in range(count)]
        for n, count in b["contents"].items():
            if count > len(sheets[sheet_ids[n]]["ids"]):
                raise ValueError("sheet smaller than draw")
        layouts.append(dict(weight=b["weight"], draws=draws))
    if len(sizes) != 1 or not 8 <= min(sizes) <= 20:
        raise ValueError(f"variable or unsupported pack sizes {sizes}")
    assert sum(b["weight"] for b in layouts) == recipe["boostersTotalWeight"]
    # Only the five ordinary basics may be supplied in unlimited quantities.
    basics = {k: catalog[k]["name"] for k in keys if catalog[k]["name"] in BASICS}
    lands = [next((k for k,v in basics.items() if v == n), "") for n in BASICS]
    zh = data["translations"].get("Chinese Simplified") or names[code]
    return dict(code=code, name=zh, english=data["name"], size=sizes.pop(), keys=keys, ranks="".join(ranks),
                colors=colors, lands=lands, basics=list(basics), sheets=sheets, layouts=layouts)


def main():
    CACHE.mkdir(parents=True, exist_ok=True)
    recent = released_expansions()
    names = {**NAMES, **{e["code"]: e.get("zh") or e["name"] for e in recent}}
    codes = list(dict.fromkeys([e["code"] for e in recent] + SETS))
    with (ASSETS / "CardSearch.jsonl").open(encoding="utf-8-sig") as stream:
        facets = {c["key"]: c for c in map(json.loads, stream)}
    catalog = {}
    with (ROOT / "ForgeRuntime/catalog.jsonl").open(encoding="utf-8-sig") as stream:
        for card in map(json.loads, stream):
            entry = facets.get(card["key"])
            if entry and not card.get("ambiguous") and entry["name"] == card["name"]:
                catalog[card["key"]] = entry
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        def load(codes):
            return dict(zip(codes, pool.map(load_set, codes)))
        sets = load(codes)
        extras = set()
        for code in codes:
            b = sets[code].get("booster", {})
            extras.update((b.get("play") or b.get("draft") or {}).get("sourceSetCodes", []))
        sets.update(load(sorted(extras.difference(sets))))
    products = []
    for code in codes:
        try:
            products.append(build(code, sets, catalog, names))
        except (ValueError, KeyError) as error:
            print(f"Excluded {code}: {error}", file=sys.stderr)
    if not products:
        raise ValueError("no complete booster products")
    dest = ASSETS / "SealedBoosters.json"
    stage = dest.with_suffix(".tmp")
    stage.write_text(json.dumps(dict(products=products), ensure_ascii=False, separators=(",",":"), allow_nan=False), encoding="utf-8")
    stage.replace(dest)
    print(f"{len(products)} products, {dest.stat().st_size:,} bytes: " + " ".join(p["code"] for p in products))


if __name__ == "__main__":
    main()
