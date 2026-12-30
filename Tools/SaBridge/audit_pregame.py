"""Review registered SA scripts whose setup may be absent from MTGB's live entry paths.

Run after catalog generation. This is a candidate audit, not evidence of playability.
A new candidate must be checked through the actual draft/editor/worker, not by
injecting a deck note, an exile link, or a color into an already running game.
"""
import argparse
import collections
import csv
import json
import os
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STRING = r'"(?:[^"\\]|\\.)*"'
FIELDS = re.compile(rf' name: ({STRING}), zh: ({STRING}), script: ({STRING}),')
SETUP = re.compile(
    r"as you draft|draft (?:this card|[^\n.]+?) face up|during the draft|from the draft\b|"
    r"you.ve drafted|you drafted|who drafted|draft round|draftnotes|noted(?:defender|name|types|colors|guess)|"
    r"before you shuffle your deck|before the game begins|as you (?:create|build) your deck|"
    r"start the game (?:with|by)|mode\$ newgame|produced\$ combo colorid\b", re.I)
DRAFT = {
    "Aether Searcher": "下一张抓到的牌名",
    "Animus of Predation": "轮抓时移出牌的关键词",
    "Cogwork Tracker": "传包的牌手",
    "Custodi Peacekeeper": "本轮抓牌序号决定目标范围",
    "Garbage Fire": "本轮抓牌序号决定伤害",
    "Lurking Automaton": "本轮抓牌序号决定进场指示物",
    "Paliano Vanguard": "轮抓时记下的生物类别",
    "Paliano, the High City": "三位牌手选色，随对应轮抓模式处理",
    "Pyretic Hunter": "本轮抓牌序号决定进场指示物",
}
PICK = {
    "Canal Dredger": "每包最后一张的传递",
    "Cogwork Spy": "查看下一张被抓走的牌",
    "Deal Broker": "轮抓后交换牌",
    "Illusionary Informant": "查看指定牌手下一次抓牌",
}


def classify(name):
    if name in DRAFT:
        return "待轮抓记录", DRAFT[name]
    if name in PICK:
        return "待轮抓交互", PICK[name]
    if name == "Volatile Chimera":
        return "待开局交互", "检查洗牌前展示及从备牌放逐至少三张抓到的生物牌"
    if name == "Cryptic Spires":
        return "组牌圈色", "组牌界面及 land_smoke.spires，不接受只测预填颜色"
    if name in {"The Prismatic Piper", "Clara Oswald", "Faceless One"}:
        return "主将选色", "以主将身份启动四人局，检查五色选项"
    return "新候选", "需核对实际入口"


def run():
    args = argparse.ArgumentParser(description=__doc__)
    cache = ROOT / ".tools/sa-check-current/build-cache"
    args.add_argument("--catalog", type=Path, default=os.getenv("MTGB_SA_CARDS", cache / "mtgb-cards.rs"))
    args.add_argument("--index", type=Path, default=ROOT / "Assets/StreamingAssets/SaRuntime/printings.tsv")
    args.add_argument("--csv", type=Path, required=True)
    cfg = args.parse_args()
    prints = collections.defaultdict(list)
    for row in cfg.index.read_text(encoding="utf8").splitlines()[1:]:
        key, name = row.split("\t")
        prints[name].append(key)
    seen, result = set(), []
    with cfg.catalog.open(encoding="utf8") as source:
        for line in source:
            if not line.startswith("Printing {"):
                continue
            match = FIELDS.search(line)
            if not match:
                raise ValueError("Unsupported generated catalog layout: " + line[:80])
            name, zh, script = map(json.loads, match.groups())
            if name not in prints:
                continue
            seen.add(name)
            if SETUP.search(script):
                status, reason = classify(name)
                result.append([status, zh, name, " ".join(prints[name]), reason])
    if not seen or seen != prints.keys():
        raise ValueError(f"Missing generated scripts: {len(prints.keys() - seen)}")
    with cfg.csv.open("w", newline="", encoding="utf-8-sig") as f:
        writer = csv.writer(f)
        writer.writerow(["入口", "中文名", "英文名", "印刷", "核对项"])
        writer.writerows(sorted(result))
    counts = collections.Counter(row[0] for row in result)
    print(len(seen), sum(map(len, prints.values())), dict(counts))
    if counts["新候选"]:
        raise SystemExit("Review new pregame candidates in " + str(cfg.csv))


if __name__ == "__main__":
    run()
