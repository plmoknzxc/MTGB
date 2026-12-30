"""Seeded paired special-zone games over the packaged SA line protocol.

Use --output with a new directory. Repeat a failed pair with the same seed
and --name, or --replay with its original JSONL file.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import random
import sys
import time
import traceback

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "variants" / "protocol"))
import wire
import modes
import attractions
import sticker_smoke

TRANSLATIONS = HERE.parents[1] / "Assets/StreamingAssets/CardTranslations/zh-CN.txt"

# Chaos frequently has no legal target on an empty board. Only use cards
# available in a real opening hand, with no direct placement into a zone.
TARGETS = {
    "Memnite": {"Isle of Vesuva", "Bloodhill Bastion", "Akoum", "Orochi Colony", "Bowie Base One",
                "TARDIS Bay", "The Lux Foundation Library", "Kharasha Foothills", "The Zephyr Maze",
                "Raven's Run", "Velis Vel", "Immersturm", "Glen Elendra", "Takenuma", "Glimmervoid Basin",
                "The Hippodrome", "Towashi", "Pursued by Something", "Mondassian Colony Ship"},
    "Ornithopter": {"The Windy City"},
    "Forest": {"Murasa", "Norn's Dominion", "Sea of Sand"},
    "Llanowar Elves": {"Bant", "Naya", "Feeding Grounds"},
    "Street Wraith": {"Nephalia", "Grixis", "The Caldaia"},
    "Mishra's Bauble": {"Coal Hill School", "Ghirapur"},
    "Raging Goblin": {"Besieged Viking Village"},
    "opponent": {"Lake Silencio", "Stormcage Containment Facility"},
}
SETUP = {plane: card for card, planes in TARGETS.items() for plane in planes}
END_SCHEMES = {"Your Inescapable Doom", "My Forces Are Innumerable", "I Am Duskmourn"}
SPELL_SCHEMES = {"Mine Is the Only Truth", "The Very Soil Shall Shake", "Fear My Authority",
                 "Reality Is Mine to Control", "Because I Have Willed It"}


def sticker_sheets():
    rows = [line.split("|")[:2] for line in TRANSLATIONS.read_text(encoding="utf-8-sig").splitlines()
            if "|贴纸|" in line and not line.startswith("Sticker sheet|")]
    assert len(rows) == len(sticker_smoke.SEEDS) == 48
    return {name: (zh, seed) for (name, zh), seed in zip(sorted(rows), sticker_smoke.SEEDS)}


def rng(seed, name):
    return random.Random(f"{seed}:{name}")


def sample(kind, count, randomizer):
    rows = [r for r in wire.ROWS if r["kind"] == kind]
    return [randomizer.choice(r["printings"]) for r in randomizer.sample(rows, count)]


def calibrate(kind, seats, seed):
    # Find shuffle slots using visible objects, never inspect hidden deck order.
    # These probe seeds usually give immediate chaos or planeswalk respectively.
    # The batch seed controls the accompanying cards, printings and order.
    r = rng(seed, kind)
    if kind == "Scheme":
        pool = modes.physicals(kind, 20)
        with wire.launch(modes.scheme_config(pool, seats), {}) as t:
            t.reach(lambda: bool(modes.find_scheme(t)))
            first = pool.index(modes.find_scheme(t))
        opening = wire.NAMES["A Display of My Dark Power"]["printings"][0]
        pool = modes.replace(sample(kind, 20, r), first, opening)
        with wire.launch(modes.scheme_config(pool, seats), {}) as t:
            second = pool.index(modes.populated_scheme(t, opening))
        assert first != second
        return first, second, pool
    probe = {("Plane", 2): 20261231, ("Plane", 4): 20261238,
             ("Phenomenon", 2): 20261232, ("Phenomenon", 4): 20261236}
    pool = modes.suite_planes()
    cfg = modes.planar(pool, seats)
    cfg["seed"] = probe[kind, seats]
    with wire.launch(cfg, {}) as t:
        t.reach(lambda: bool(modes.planes(t)))
        face, = modes.planes(t)
        first = pool.index(face)
        if kind == "Phenomenon":
            second = pool.index(modes.walk(t, face)[0])
        else:
            second = None
    return first, second, face, cfg["seed"]


def target_deck(cfg, card):
    if card == "opponent":
        cfg["decks"][1].update(wire.cards({modes.ROCK: 60}))
    elif card in ("Llanowar Elves", "Raging Goblin"):
        land = "Forest" if card == "Llanowar Elves" else "Mountain"
        cfg["decks"][0].update(wire.cards({land: 30, card: 30}))
    else:
        cfg["decks"][0].update(wire.cards({card: 60}))


def supply_target(t, proof, card):
    proof["setup"] = card
    if card == "opponent":
        t.reach(lambda: wire.main(t, 2))
        attractions.cast(t, modes.ROCK)
        t.reach(lambda: wire.main(t), limit=450)
        assert attractions.have(t, 2, "battlefield", modes.ROCK)
        return
    if card in ("Llanowar Elves", "Raging Goblin"):
        t.play(wire.KEYS["Forest" if card == "Llanowar Elves" else "Mountain"])
        t.reach(lambda: wire.main(t))
    copies = 3 if proof["name"] == "Raven's Run" else 1 + proof.get("sacrifices", 0)
    for _ in range(copies):
        t.play(wire.KEYS[card])
        t.reach(lambda: wire.main(t))
    if card == "Mishra's Bauble":
        t.choose(wire.key(t.player(1)["battlefield"][0]))
        t.reach(lambda: wire.main(t))
    if card == "Raging Goblin":
        body, = attractions.have(t, 1, "battlefield", card)
        t.reach(lambda: t.request["kind"] == "InputAttack")
        t.choose(f"attack:{body['id']}:player:2")
        t.choose("ok")
        t.reach(lambda: wire.quiet(t) and t.seat == 1 and t.view["phase"] == "MAIN2")
        assert t.player(2)["life"] == 19
    if card in ("Mishra's Bauble", "Street Wraith"):
        assert card in t.player(1)["graveyard"]
    else:
        assert attractions.have(t, 1, "battlefield", card)


def kharasha(t, proof):
    bodies = attractions.have(t, 1, "battlefield", modes.ROCK)
    target = wire.key(bodies[0])
    t.reach(lambda: t.options.get("choice:0") == "X = 0", limit=60, preferred=[target])
    proof["beforeAmountInputs"] = t.history.hexdigest()
    assert t.seat == 1 and "牺牲" in t.request["message"]
    assert t.options == {f"choice:{n}": f"X = {n}" for n in range(len(bodies) + 1)}
    amount = proof.get("sacrifices", 0)
    choice = f"choice:{amount}"
    t.reject(choice, seat=t.seats)
    t.choose(choice)
    if amount:
        t.reach(lambda: wire.key(bodies[-1]) in t.options, limit=20)
        assert t.seat == 1 and target in t.options
        t.choose(wire.key(bodies[-1]))
    t.reach(lambda: wire.quiet(t), limit=90)
    for view in t.views:
        owner = view["players"][0]
        if amount:
            assert not owner["battlefield"] and owner["graveyard"] == [modes.ROCK, modes.ROCK]
        else:
            assert owner["battlefield"][0]["id"] == bodies[0]["id"] and not owner["graveyard"]
    proof.update(effect="chaos sacrifice and damage", sacrifices=amount)


def planar_effect(t, proof):
    name = proof["name"]
    # Require a new public stack source from the roll even where casting the
    # helper already triggered another ability of the same plane.
    assert proof["sources"][proof["key"]] == "trigger"
    assert proof["die"][-1][1] == "chaos"
    for view in t.views:
        own, opponent, *_ = view["players"]
        if name in ("Isle of Vesuva", "Akoum", "Raven's Run"):
            assert not own["battlefield"]
            assert own["graveyard"].count(modes.ROCK) == (3 if name == "Raven's Run" else 1)
        elif name == "Glimmervoid Basin":
            for p in view["players"][1:]:
                copy, = p["battlefield"]
                assert copy["name"] == modes.ROCK and copy["token"]
        elif name == "Lake Silencio":
            assert not opponent["battlefield"] and opponent["exileCount"] == 1
        elif name == "Pursued by Something":
            # Exiling the original is only half the effect. A permanent
            # returns as a new object and all observers must see the move.
            body, = own["battlefield"]
            assert body["name"] == modes.ROCK and body["id"] != proof["originalId"]
            assert not own["graveyard"] and own["exileCount"] == 0
            assert own["handCount"] == proof["beforeRollHand"]
            proof["returnedId"] = body["id"]
        elif name == "The Windy City":
            assert not own["battlefield"] and own["exileCount"] == 1
        elif name in ("Ghirapur", "Nephalia", "Coal Hill School"):
            assert not own["graveyard"] and own["handCount"] == proof["beforeRollHand"] + 1
        elif name in ("Murasa", "Towashi", "Feeding Grounds"):
            body, = [c for c in own["battlefield"] if c["creature"]]
            expected = 2 if name == "Feeding Grounds" else 4
            assert body["power"] == body["toughness"] == expected
        else:
            return
    proof["effect"] = "chaos board or zone change"


def planar(proof, r, calibration):
    first, second, face, seed = calibration
    k = proof["key"]
    pool = sample("Plane", 40, r)
    if second is not None:
        pool = modes.replace(pool, first, face)
    pool = modes.replace(pool, second if second is not None else first, k)
    cfg = modes.planar(pool, proof["seats"])
    cfg["seed"] = seed
    helper = SETUP.get(proof["name"])
    if helper:
        target_deck(cfg, helper)
    proof["pool"] = pool
    with wire.launch(cfg, proof) as t:
        t.reach(lambda: bool(modes.planes(t)))
        assert modes.planes(t) == [pool[first]]
        assert all(v["planarShared"] and sum(v["planarDeckCounts"]) == 39 for v in t.views)
        t.reach(lambda: wire.main(t))
        if helper:
            supply_target(t, proof, helper)
            if proof["name"] == "Pursued by Something":
                body, = t.player(1)["battlefield"]
                proof["originalId"] = body["id"]
            proof["beforeRollHand"] = t.player(1)["handCount"]
            proof.get("sources", {}).pop(k, None)
        assert t.view["planarDieCost"] == 0
        t.reject(modes.die(t), seat=proof["seats"])
        if second is not None:
            assert modes.walk(t, face, k)[0] == k
            assert wire.public_stack(t, k) or k in modes.planes(t)
            t.reach(lambda: wire.quiet(t) and modes.planes(t)
                    and all(wire.INDEX[p]["kind"] == "Plane" for p in modes.planes(t)), limit=400)
        else:
            if proof["name"] == "Lair of the Ashen Idol":
                assert k not in modes.planes(t) and t.view["turn"] == 1
                proof["effect"] = "upkeep forced planeswalk"
            else:
                assert k in modes.planes(t)
            modes.roll(t, proof)
            if proof["name"] == "Kharasha Foothills":
                kharasha(t, proof)
            t.reach(lambda: wire.quiet(t), limit=240)
            if proof["name"] == "The Drum, Mining Facility" and proof["die"][-1][1] == "chaos":
                assert proof["sources"][k] == "trigger"
                for v in t.views:
                    assert (v["turn"], v["turnSeat"], v["planarDieCost"]) == (2, 2, 0)
                proof["effect"] = "chaos ended turn and reset roll cost"
            else:
                assert t.view["planarDieCost"] == 1
            if helper:
                planar_effect(t, proof)
        proof["after"] = modes.planes(t)
        proof["observed"] = True


def ongoing_scheme(t, proof):
    name, k = proof["name"], proof["key"]
    if name in END_SCHEMES:
        t.reach(lambda: t.view["turn"] > 1 and wire.quiet(t), limit=280)
        assert proof["sources"][k] == "trigger"
        for view in t.views:
            if name == "Your Inescapable Doom":
                assert sorted(p["life"] for p in view["players"]) == [19] + [20] * (t.seats - 2) + [40]
            elif name == "My Forces Are Innumerable":
                token, = view["players"][1]["battlefield"]
                assert token["token"] and token["power"] == token["toughness"] == 3
            else:
                return
        proof["effect"] = "end step damage or token"
    elif name == "My Tendrils Run Deep":
        t.reach(lambda: wire.main(t, modes.BOSS))
        for _ in range(2):
            t.play(wire.KEYS["Forest"])
            t.reach(lambda: wire.main(t, modes.BOSS))
        assert len(attractions.have(t, modes.BOSS, "battlefield", "Forest")) == 2
        assert not any(wire.key(c) in t.options for c in attractions.have(t, modes.BOSS, "hand", "Forest"))
        proof["effect"] = "two lands in one turn"
    elif name in SPELL_SCHEMES:
        t.reach(lambda: wire.main(t, modes.BOSS))
        before = t.player(modes.BOSS)
        spell = "Signal Pest" if name == "Because I Have Willed It" else modes.ROCK
        assert not before["battlefield"] and not any(before["manaPool"])
        attractions.cast(t, spell)
        t.reach(lambda: wire.main(t, modes.BOSS))
        if name == "Reality Is Mine to Control":
            assert proof["sources"][k] == "trigger"
            return
        for v in t.views:
            boss = v["players"][1]
            body, = boss["battlefield"]
            assert body["name"] == spell
            if name == "Mine Is the Only Truth":
                assert boss["handCount"] == before["handCount"]
                assert boss["libraryCount"] == before["libraryCount"] - 1
            elif name in ("Fear My Authority", "The Very Soil Shall Shake"):
                assert body["power"] == body["toughness"] == 3
                assert ("FEAR" if name == "Fear My Authority" else "TRAMPLE") in body["keywords"]
        proof["effect"] = "draw, creature bonus or discount"


def scheme(proof, r, calibration):
    first, second, populated = calibration
    k = proof["key"]
    needs_targets = proof["name"] in {"Your Will Is Not Your Own", "Make Yourself Useful",
                                      "Ignite the Cloneforge!", "What's Yours Is Now Mine"}
    pool = (modes.replace(populated, second, k) if needs_targets else
            modes.replace(sample("Scheme", 20, r), first, k))
    seats = proof["seats"]
    proof["pool"] = pool
    cfg = modes.scheme_config(pool, seats)
    if proof["name"] == "Because I Have Willed It":
        cfg["decks"][modes.BOSS - 1].update(wire.cards({"Signal Pest": 60}))
    with wire.launch(cfg, proof) as t:
        for v in t.views:
            assert v["archenemySeat"] == v["firstPlayerSeat"] == modes.BOSS
            assert [p["life"] for p in v["players"]] == [20, 40] + [20] * (seats - 2)
            assert [p["schemeDeckCount"] for p in v["players"]] == [0, 20] + [0] * (seats - 2)
        if needs_targets:
            assert modes.populated_scheme(t, pool[first]) == k
        else:
            t.reach(lambda: bool(modes.find_scheme(t)))
        assert modes.find_scheme(t) == k and t.view["turnSeat"] == modes.BOSS
        assert all(v["players"][1]["schemeDeckCount"] == 19 for v in t.views)
        assert wire.public_stack(t, k) or wire.same(t, "commandCards", modes.BOSS, k)
        t.reject(next(iter(t.options)), seat=t.seat % seats + 1)
        t.reach(lambda: wire.quiet(t), limit=240)
        ongoing_scheme(t, proof)
        proof["after"] = [p["life"] for p in t.view["players"]]
        if proof["name"] == "I Delight in Your Convulsions":
            for v in t.views:
                assert [p["life"] for p in v["players"]] == [17, 40 + 3 * (seats - 1)] + [17] * (seats - 2)
            proof["effect"] = "three life transferred per opponent"
        proof["observed"] = True


def limited_table(cfg, seats):
    # Four-seat Limited starts require a table variant. Hanna's cost reduction
    # belongs to the last seat, who never casts a spell in these test cases.
    if seats == 4:
        cfg["decks"][-1]["vanguards"] = wire.entries(wire.NAMES["Hanna"]["printings"][:1])
    assert len(cfg["decks"]) == seats
    return cfg


def sticker(proof, r, sheet):
    zh, seed = sheet
    names = zh.split("／")
    words = proof["name"].replace("Hot Dog", "Hot_Dog").split()
    assert len(names) == len(words) == 3
    vowels = [len(set(w.upper()) & set("AEIOUY")) for w in words]
    seats = proof["seats"]
    decks = [wire.cards({sticker_smoke.GOBLIN: 40})] + [wire.cards({"Island": 40}) for _ in range(seats - 1)]
    cfg = limited_table(wire.config(decks, "omniscience-draft", seed=seed), seats)
    cfg["noShuffle"] = True
    with wire.launch(cfg, proof) as t:
        t.reach(lambda: wire.main(t))
        goblin = t.player(1)["hand"][0]
        sticker_smoke.cast(t, goblin)
        t.reach(lambda: t.request.get("message") == "选择一张贴纸。", limit=35)
        assert t.seat == 1 and len(t.options) == 9
        for i, name in enumerate(names):
            assert t.options[f"choice:{i}"] == f"名称贴纸「{name}」 · {vowels[i]} 个不同元音"
        j = r.randrange(3)
        choice = f"choice:{j}"
        label = t.options[choice]
        t.reject(choice, seat=seats)
        assert not t.player(1)["battlefield"][-1].get("appliedStickers")
        t.choose(choice)
        for v in t.views:
            card, = v["players"][0]["battlefield"]
            assert card["name"] == goblin["name"] and card["printingKey"] == goblin["printingKey"]
            assert card["appliedStickers"] == [label]
            assert v["players"][0]["manaPool"] == [0, 0, 0, vowels[j], 0, 0]
        proof.update(observed=True, label=label, redMana=vowels[j], effect="name applied and red mana added")


def auxiliary(proof, r):
    kind, k, seats = proof["kind"], proof["key"], proof["seats"]
    cfg = attractions.register(kind, k)
    cfg["decks"].extend(wire.cards({attractions.ROCK: 60}) for _ in range(seats - 2))
    cfg["seed"] = r.randrange(1, 2**31)
    with wire.launch(limited_table(cfg, seats), proof) as t:
        attractions.prepare(t, kind, proof["name"])
        obj = attractions.open_card(t, kind, cfg, k, proof)
        attractions.visit(t, obj, proof)
        assert proof["trigger"][2] == k and proof["opened"] == k
        proof.update(observed=True, effect=proof.get("result"))


def vanguard(proof, r):
    seats, k = proof["seats"], proof["key"]
    row = wire.INDEX[k]
    ds = [wire.cards({"Forest": 40, modes.ROCK: 20}) for _ in range(seats)]
    ds[0]["vanguards"] = wire.entries([k])
    with wire.launch(wire.config(ds, seed=r.randrange(1, 2**31)), proof) as t:
        t.reach(lambda: t.request["kind"] in ("InputMulligan", "InputLondonMulligan"))
        face = wire.same(t, "commandCards", 1, k)
        assert face["markerKind"] == "vanguard"
        opening = [(20 + row["life"], 7 + row["hand"])] + [(20, 7)] * (seats - 1)
        for v in t.views:
            assert [(p["life"], p["handCount"]) for p in v["players"]] == opening
        proof.update(opening=opening[0], effect="life and hand modifiers")
        t.reach(lambda: wire.main(t), limit=240)
        assert wire.same(t, "commandCards", 1, k)["id"] == face["id"]
        t.reject("ok", seat=seats)
        for name in ("Forest", modes.ROCK):
            available = [wire.key(c) for c in t.player(1)["hand"] if c["name"] == name and wire.key(c) in t.options]
            if available:
                t.choose(available[0])
                t.reach(lambda: wire.main(t), limit=160)
                proof.setdefault("played", []).append(name)
        proof["observed"] = True


def run(job, seed, calibration, sheets):
    kind, name, seats = job
    started = time.monotonic()
    r = rng(seed, name)
    proof = dict(kind=kind, name=name, seats=seats, batchSeed=seed)
    try:
        # Sheets are materials identified from the offered names, not castable printings.
        proof["key"] = None if kind == "Sticker" else r.choice(wire.NAMES[name]["printings"])
        if kind == "Scheme":
            scheme(proof, r, calibration[kind, seats].result())
        elif kind in ("Plane", "Phenomenon"):
            planar(proof, r, calibration[kind, seats].result())
            if name == "Kharasha Foothills":
                # A single legal target only exercises X=0 safely. Supply a
                # second creature so X=1 can sacrifice a different object.
                paid = dict(name=name, key=proof["key"], seats=seats, sacrifices=1)
                proof["paidBranch"] = paid
                planar(paid, r, calibration[kind, seats].result())
        elif kind == "Sticker":
            sticker(proof, r, sheets[name])
        elif kind in attractions.DRIVER:
            auxiliary(proof, r)
        elif kind == "Vanguard":
            vanguard(proof, r)
        elif kind == "Conspiracy":
            modes.conspiracy(proof["key"], proof, seats)
            proof.update(observed=True, effect=proof.get("result"))
            if name in ("Immediate Action", "Muzzio's Preparations"):
                assert proof["playedNamedCard"] == modes.ROCK
                proof["effect"] = "named card bonus"
            elif name in ("Power Play", "Sovereign's Realm"):
                proof["effect"] = "opening rules"
        else:
            raise ValueError(kind)
        assert proof["observed"] and proof["frames"] > 1 and proof["inputs"]
        proof["stackSource"] = proof["key"] in proof.get("sources", {})
        proof["passed"] = True
    except Exception:
        proof.update(passed=False, error=traceback.format_exc()[-1600:])
    proof["seconds"] = round(time.monotonic() - started, 3)
    return proof


def repeat_failures(results, folder, seed, sheets, workers):
    # Rebuild shuffle calibration in fresh workers too. Keep the first
    # failure even if the second launch succeeds or diverges.
    failed = {(r["name"], r["seats"]): r for r in results if not r["passed"]}
    if not failed:
        return 0
    names = {name for name, _ in failed}
    jobs = [(r["kind"], r["name"], r["seats"]) for r in results if r["name"] in names]
    reproduced = 0
    with (folder/"repeat.jsonl").open("x", encoding="utf8") as log, ThreadPoolExecutor(workers) as pool:
        probes = {(k, s): pool.submit(calibrate, k, s, seed)
                  for k, s in sorted({(k, s) for k, _, s in jobs if k in ("Plane", "Phenomenon", "Scheme")})}
        for again in pool.map(lambda job: run(job, seed, probes, sheets), jobs):
            prior = failed.get((again["name"], again["seats"]))
            if prior:
                # Ignore timing, PIDs and process exit races. Require both
                # the same action prefix and the same failing source frame.
                def signature(row):
                    lines = row["error"].splitlines()
                    return ([line.strip() for line in lines if line.strip().startswith('File "')][-2:],
                            lines[-1].partition(":")[0], row.get("context"))
                again["reproduced"] = (not again["passed"]
                    and all(k in prior and k in again and again[k] == prior[k]
                            for k in ("key", "start", "inputs"))
                    and signature(again) == signature(prior))
                reproduced += int(again["reproduced"])
            print(json.dumps(again, ensure_ascii=False), file=log, flush=True)
    return reproduced


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--seed", type=int, default=20261230)
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--kind", action="append", choices=sorted({"Sticker"} | {r["kind"] for r in wire.ROWS}))
    parser.add_argument("--name", action="append")
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    if not __debug__ or args.jobs < 1:
        parser.error("run with assertions enabled and positive --jobs")
    sheets = sticker_sheets()
    rows = {r["name"]: r["kind"] for r in wire.ROWS}
    assert not sheets.keys() & rows.keys()
    rows.update(dict.fromkeys(sheets, "Sticker"))
    names = set(args.name or rows)
    previous = {}
    if args.replay:
        if args.name or args.kind:
            parser.error("--replay runs the original failed pairs without additional filters")
        failures = [j for j in map(json.loads, args.replay.read_bytes().splitlines()) if not j["passed"]]
        names = {j["name"] for j in failures}
        if not failures:
            parser.error("no failed games to replay")
        args.seed, = {j["batchSeed"] for j in failures}
        previous = {(j["name"], j["seats"]): j for j in failures}
        assert len(previous) == len(failures), "duplicate failures in replay log"
    if names - rows.keys():
        parser.error(f"unknown names: {names - rows.keys()}")
    names = sorted(n for n in names if not args.kind or rows[n] in args.kind)
    if not names:
        parser.error("empty selection")
    random.Random(args.seed).shuffle(names)
    jobs = [(rows[n], n, seats) for n in names for seats in (2, 4)]
    binding = wire.load()
    binding["translations"] = wire.sha(TRANSLATIONS)
    binding["scripts"] = {p.name: wire.sha(p) for p in map(Path, (__file__, wire.__file__,
                                modes.__file__, attractions.__file__, sticker_smoke.__file__))}
    args.output.mkdir(parents=True, exist_ok=False)

    def save(name, data):
        (args.output / name).write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf8")

    if args.replay:
        binding["replayLog"] = wire.sha(args.replay)
    save("plan.json", dict(binding, seed=args.seed, jobs=jobs))
    results = []
    with (args.output / "games.jsonl").open("x", encoding="utf8") as log, ThreadPoolExecutor(args.jobs) as pool:
        probes = {(k, s): pool.submit(calibrate, k, s, args.seed)
                  for k, s in sorted({(k, s) for k, _, s in jobs if k in ("Plane", "Phenomenon", "Scheme")})}
        for p in pool.map(lambda job: run(job, args.seed, probes, sheets), jobs):
            old = previous.get((p["name"], p["seats"]))
            if old:
                p["replay"] = {k: old[k] == p.get(k) for k in ("key", "start", "inputs") if k in old}
                if "beforeAmountInputs" in p and "inputs" in old:
                    p["replay"]["beforeAmountInputs"] = p["beforeAmountInputs"] == old["inputs"]
                if p["passed"] and any(not p["replay"].get(k, True) for k in ("start", "key")):
                    p.update(passed=False, error="changed replay setup")
            results.append(p)
            log.write(json.dumps(p, ensure_ascii=False, separators=(",", ":")) + "\n")
            log.flush()
            if not p["passed"]:
                print("FAIL", p["name"], p["seats"], p["error"][-230:], p.get("stderr", ""), flush=True)
            elif len(results) % 50 == 0:
                print(len(results), "/", len(jobs), flush=True)
    ok = [p for p in results if p["passed"]]
    assert [(p["kind"], p["name"], p["seats"]) for p in results] == jobs
    assert all((a.get("key"), a["name"]) == (b.get("key"), b["name"])
               for a, b in zip(results[::2], results[1::2]) if a["passed"] and b["passed"])
    summary = dict(planned=len(jobs), passed=len(ok), failed=len(results) - len(ok))
    summary["reproduced"] = repeat_failures(results, args.output, args.seed, sheets, args.jobs)
    for metric in ("observed", "stackSource", "effect"):
        paired = {n for n, count in Counter(p["name"] for p in ok if p.get(metric)).items() if count == 2}
        summary[metric] = dict(Counter(rows[n] for n in paired))
    save("summary.json", dict(summary, **binding))
    print(json.dumps(summary))
    return int(bool(summary["failed"]))


if __name__ == "__main__":
    sys.exit(main())
