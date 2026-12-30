"""Check the 48 SUNF sheets through the packaged worker, not as castable cards."""
from pathlib import Path

from omniscience_smoke import FORMAT, Table, advance, copies, game, key

# For a saved opening order, each seed deals a different first sheet.
SEEDS = (39, 27, 86, 163, 16, 7, 23, 67, 164, 1, 72, 127, 13, 9, 110, 34,
         77, 19, 132, 41, 14, 46, 59, 42, 6, 112, 68, 8, 12, 84, 3, 64,
         15, 85, 45, 33, 29, 11, 25, 26, 130, 2, 63, 20, 320, 28, 5, 44)
GOBLIN = "_____ Goblin"


def cast(t, card):
    t.choose(key(card))
    if "choice:1" in t.options:
        t.choose("choice:1")  # use the free cast


def offer(t):
    advance(t)
    cast(t, t.own["hand"][0])
    for _ in range(16):
        if t.request.get("message") == "选择一张贴纸。":
            assert t.seat == 1
            return
        if t.request["kind"] == "InputPassPriority":
            t.choose("ok")
        elif "confirm-cards" in t.options:
            t.choose("confirm-cards")
        elif t.options.get("choice:0") == "是":
            t.choose("choice:0")
        else:
            assert t.request["message"] == "选择要贴上贴纸的对象。", t.request
            t.choose(key(t.own["battlefield"][-1]))
    raise AssertionError(t.request)


def apply(t, label):
    t.choose(next(k for k, text in t.options.items() if text == label))
    for view in t.frame["views"]:
        card = view["players"][0]["battlefield"][-1]
        assert card["appliedStickers"] == [label], card
        assert card["printingKey"].startswith("UNF/")
    return card


def sheets():
    translations = Path(__file__).resolve().parents[2] / "Assets/StreamingAssets/CardTranslations/zh-CN.txt"
    rows = [row.split("|")[:2] for row in translations.read_text(encoding="utf-8-sig").splitlines()
            if "|贴纸|" in row and row.split("|")[0] != "Sticker sheet"]
    assert len(rows) == len(SEEDS) == 48
    for i, ((en, zh), seed) in enumerate(zip(sorted(rows), SEEDS)):
        words = en.replace("Hot Dog", "Hot_Dog").split()
        names = zh.split("／")
        assert len(words) == len(names) == 3
        with game(FORMAT, [copies(GOBLIN), copies("Island")], seed=seed, saved=True) as proc:
            t = Table(proc, 1)
            offer(t)
            assert len(t.options) == 9 and not t.own["battlefield"][0].get("appliedStickers")
            for j, (word, name) in enumerate(zip(words, names)):
                vowels = len(set(word.upper()) & set("AEIOUY"))
                assert t.options[f"choice:{j}"] == f"名称贴纸「{name}」 · {vowels} 个不同元音", (seed, t.options)
            j = i % 3
            label = t.options[f"choice:{j}"]
            card = apply(t, label)
            assert card["name"] == GOBLIN
            assert t.own["manaPool"] == [0, 0, 0, len(set(words[j].upper()) & set("AEIOUY")), 0, 0]
            if i == 0:
                offer(t)
                assert label not in t.options.values() and len(t.options) == 8
                other = next(iter(t.options.values()))
                apply(t, other)
                assert [c["appliedStickers"] for c in t.own["battlefield"]] == [[label], [other]]


def paid_and_art():
    cases = [
        ("Ticketomaton", "插画贴纸"),
        ("Ambassador Blorpityblorpboop", "异能贴纸 · 3 张门票 · 飞行"),
        ("Lineprancers", "力量／防御力贴纸 · 2 张门票 · 1/4"),
    ]
    for name, label in cases:
        with game(FORMAT, [copies(name), copies("Island")], seed=39, saved=True) as proc:
            t = Table(proc, 1)
            offer(t)
            if name == "Ticketomaton":
                assert not any("门票" in text for text in t.options.values())
            card = apply(t, label)
            if name == "Lineprancers":
                assert (card["power"], card["toughness"]) == (1, 4), card
            if name.startswith("Ambassador"):
                assert "FLYING" in card["grantedKeywords"]
            if name != "Ticketomaton":
                assert not t.own["counters"]


def change_zone():
    for spell in ("Lightning Bolt", "Unsummon"):
        with game(FORMAT, [copies(GOBLIN), copies(spell)], seed=39, saved=True) as proc:
            t = Table(proc, 1)
            offer(t)
            label = t.options["choice:0"]
            card = apply(t, label)
            t.choose("ok")
            cast(t, t.frame["views"][1]["players"][1]["hand"][0])
            t.choose(key(card))
            for _ in range(6):
                if not t.own["battlefield"]:
                    break
                t.choose("ok")
            assert not t.own["battlefield"]
            if spell == "Lightning Bolt":
                for view in t.frame["views"]:
                    assert view["players"][0]["graveyardCards"][0]["appliedStickers"] == [label]
            else:
                assert len(t.own["hand"]) == 3 and all(not c.get("appliedStickers") for c in t.own["hand"])
            offer(t)
            assert (label in t.options.values()) == (spell == "Unsummon")


if __name__ == "__main__":
    paid_and_art()
    change_zone()
    sheets()
    print("PASS 48 SUNF sheets, 144 name labels, paid stickers, art, same printing, graveyard and hand")
