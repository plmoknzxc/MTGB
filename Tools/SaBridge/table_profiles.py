"""Table-only actions and special printed cards. Physical keys are reviewed individually."""
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import re
from variants import registry

HERE = Path(__file__).resolve().parent
CASE = "wire::table_tests::table_resolution"
EFFECT = "variant_effects::table_effects"
DIGEST = "1b9b2f017474fc7c32348d7682486071a18b5ac955fe09e14e82992802581f77"


def sha(s):
    return hashlib.sha256(s.encode()).hexdigest()


@lru_cache(None)
def cases():
    data = (HERE / "table_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != DIGEST:
        raise ValueError("Revalidate the table fixtures and printing identities")
    # Exact feature-to-scenario links. Combat, legendary, payment and mana
    # coverage remain independently required by the catalog suites.
    raw = (HERE / "table_features.json").read_text(encoding="utf8")
    if sha(raw) != "b3fb0cb1360e2d803524421e42c00688b3ea2857d4a81cfe3d6dbdbead0216a0":
        raise ValueError("Review table effect witnesses")
    witnesses = json.loads(raw)
    scripts = {}
    for file, (expected, count) in registry.TABLE_INPUTS.items():
        raw = (registry.HERE / file).read_text(encoding="utf8")
        if sha(raw) != expected or len(raw.splitlines()) != count:
            raise ValueError("Revalidate " + file)
        for line in raw.splitlines():
            row = json.loads(line)
            scripts[row["name"]] = row
    result, keys = {}, set()
    for seq, line in enumerate(data.splitlines(), 34464):
        row = json.loads(line)
        name = row["name"]
        record = scripts[name]
        script = record["script"]
        if (seq != row["seq"] or name in result or row["script_sha256"] != sha(script)
                or row["faces"] != re.findall("^Name:(.*)$", script, re.M)
                or row["faces"][0] != name or row["names"][0] != row["zh"]
                or row["printings"] != record.get("keys", record.get("printings"))
                or row["key"] not in row["printings"] or keys.intersection(row["printings"])
                or row["fixture"]["players"][0]["hand"][0] != name):
            raise ValueError("Inconsistent table profile " + name)
        keys.update(row["printings"])
        result[name] = dict(row, script=script, variants=record.get("variants", {}),
                            verified_features=witnesses.pop(name, ()))
    if witnesses or len(result) != 181 or len(keys) != 248 or scripts.keys() != result.keys():
        raise ValueError("Incomplete table cohort")
    result.update(hosts())
    return result


HOST_CASE = "wire::table_tests::host_resolution"
HOST_EFFECT = "variant_effects::dedicated_zones"


@lru_cache(None)
def hosts():
    data = (HERE / "host_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != "1664bf470b086291997d90fc3154c43c95ff9e34c709f33fd580523fcb5ce7f2":
        raise ValueError("Review Host cast scenarios")
    material = (registry.HERE / "special.jsonl").read_text(encoding="utf8")
    if sha(material) != registry.SPECIAL:
        raise ValueError("Review Host identities")
    # host::check_effect runs twice (duel and four seats), both on entry
    # and after augment. Only credit the exact groups asserted there.
    if sha((registry.HERE / "host.rs").read_text(encoding="utf8")) != "bc9aef19043d6bae519d553f4ca96a7fc0bc6806adc15134c660a91c11bd6237":
        raise ValueError("Revalidate Host effect assertions")
    effects = {
        (8, "Gnome-Made Engine"): "effect:CreatureToken",
        (11, "Mother Kangaroo"): "effect:GrowthTrigger",
        (15, "Voracious Vacuum"): "effect:TargetedCounter",
        (16, "Wild Crocodile"): "effect:EntrySearch",
    }
    registered = {r["name"]: r for r in map(json.loads, material.splitlines()) if r["kind"] == "Host"}
    result, keys = {}, set()
    for i, row in enumerate(map(json.loads, data.splitlines()), 34645):
        name = row["name"]
        original = registered.pop(name)
        script = original.get("script", row["upstream"])
        if (row["seq"] != i or sha(row["upstream"]) != original["source_sha256"]
                or sha(script) != row["script_sha256"] or sha(script) != original["sha256"]
                or row["zh"] != original["zh"] or row["printings"] != original["printings"]
                or keys.intersection(row["printings"]) or row["key"] not in row["printings"]
                or row["fixture"]["players"][0]["hand"] != [name]):
            raise ValueError("Invalid Host profile " + name)
        feature = effects.pop((original["index"], name), None)
        result[name] = dict(row, script=script, variants={}, verified_features=[feature] if feature else [])
        keys.update(row["printings"])
    if registered or effects or len(result) != 17 or len(keys) != 24:
        raise ValueError("Incomplete Host set")
    return result


def required(name):
    return (HOST_CASE, HOST_EFFECT) if name in hosts() else (CASE, EFFECT)


def reviewed(card):
    row = cases().get(card["name"])
    if card["name"] in hosts():
        return (card["prints"] == row["prior"] and card["zh"] == row["zh"]
                and card["script_sha256"] == sha(row["upstream"]) and card["probe"] == "loaded")
    return bool(row and card["prints"] == row["prior"] and card["zh"] == row["zh"]
                and card["script_sha256"] is None and card["probe"] == "unmatched")


def register(scripts, zh):
    for n, row in cases().items():
        if (scripts.get(n) != [row["upstream"]] if n in hosts() else bool(scripts.get(n))) or row["names"] != [zh.get(f) for f in row["faces"]]:
            raise ValueError("Upstream supplied a script or labels changed for " + n)
        scripts[n] = [row["script"]]


def profile(name, script, translations):
    row = cases()[name]
    if script != row["script"]:
        raise ValueError("Revalidate table card " + name)
    def text(face):
        rule = translations.get(face, "").replace("\\n", "\n").strip()
        if not re.search("[一-鿿]", rule) and face not in ("Goblin Bruiser", "Titanic Pelagosaur"):
            raise ValueError("Missing translated rules for " + face)
        return rule
    front = text(name)
    labels = {"AlignedRules": front}
    if row["group"] == "Adventure":
        labels.update(FrontSpell=row["zh"], SideSpell=row["names"][1],
                      FrontRules=front, SideRules=text(row["faces"][1]))
    if row["group"] == "Transform":
        labels.update(ReverseName=row["names"][1], ReverseRules=text(row["faces"][1]))
    types = script.splitlines()[2][6:].split()
    return dict(kind="Entry", event="play_entry", fixture=row["seq"], lane="trigger",
                target="Specialize" if row["group"] == "Specialize" else "trigger202",
                trigger=front, triggerTexts=labels, creature="Creature" in types,
                templates=[], ops=[[op, 0, 0] for op in re.findall(r"^SVar:[^:]+:DB\$ (\w+)", script, re.M)],
                requires=list(required(name)))


def specialize(row, zh, rules):
    sections = re.split(r"^SPECIALIZE:(\w+)\n", row["script"], flags=re.M)
    if sections[1::2] != ["WHITE", "BLUE", "BLACK", "RED", "GREEN"]:
        raise ValueError("Expected all five specialize faces " + row["name"])
    for code, face, part in zip("WUBRG", row["faces"][1:], sections[2::2], strict=True):
        if not part.startswith("Name:" + face + "\n") or not rules[face]:
            raise ValueError("Unexpected specialization " + face)
        yield (row["name"], face, zh[face], "Specialize"+code, part, rules[face])


def verify_printing(name, record):
    row = cases()[name]
    if (record["ambiguous"] or record["name"] != name or record["splitType"] != row["group"]
            or row["identity"].get(record["key"]) != sha(json.dumps(record["faces"], sort_keys=True))):
        raise ValueError("Review printing " + record["key"])


def layout(name, key):
    return cases()[name]["search"][key]


def admit(path, modules, index, seen):
    if not cases().keys() <= modules.keys():
        raise ValueError("Incomplete table profiles")
    todo = {key: name for name, r in cases().items() for key in r["printings"]}
    in_search = {key for r in cases().values() for key in r["search"]}
    if (seen & todo.keys() != in_search or index.keys() & todo.keys() != in_search
            or any(index[k] != todo[k] for k in in_search)):
        raise ValueError("Changed table search membership")
    with path.open(encoding="utf-8-sig") as h:
        for line in h:
            record = json.loads(line)
            key = record["key"]
            if key in todo:
                name = todo.pop(key)
                verify_printing(name, record)
                index[key] = name
    if todo:
        raise ValueError("Missing table printing " + min(todo))




def support(scripts, text, literal):
    """Keep auxiliary printings out of the normal deck whitelist."""
    # Validate both the unmodified source and the exact reviewed die/target override.
    source = dict(scripts)
    for name, row in hosts().items():
        if scripts.get(name) != [row["script"]]:
            raise ValueError("Changed Host rule " + name)
        source[name] = [row["upstream"]]
    materials = registry.prepare(source)
    rules = dict(text)
    rules.update({
        "Costume Shop": "造访～你可以在一个由你拥有的非地永久物上贴一张贴纸。",
        "P-No Way Out": "无路可逃进场时上面有三个惧怖指示物。\n你永远无法离开～若此时空上有惧怖指示物且一位牌手将时空换境，则改为引发混沌。\n每当你掷时空骰时，显化惧怖。\n每当引发混沌时，每位牌手可以将一个由其操控的牌面朝下的永久物翻回正面。从此时空上移去一个惧怖指示物。",
    })
    lines = ["pub fn is_table_card(name: &str) -> bool { matches!(name,",
             " | ".join(map(literal, cases())), ") }",
             "pub fn table_script(key: &str) -> Option<&'static str> { match key {"]
    for row in cases().values():
        for key, script in row["variants"].items():
            lines.append(f"{literal(key)} => Some({literal(script)}),")
    lines += ["_ => None, } }", "pub fn variant_printings() -> &'static [(&'static str, Printing)] { &["]
    for name, row in materials.items():
        if name in hosts():
            continue  # Normal main-deck printing.
        label = literal(rules[name].replace("\\n", "\n").strip())
        for key in row["printings"]:
            lines.append(f'({literal(key)}, Printing {{ name:{literal(name)}, zh:{literal(row["zh"])}, '
                         f'script:{literal(row["script"])}, copy_rules:{label}, self_trigger:{label}, target_text:{label}, '
                         'chain:None, aura:None, damage:"", activation:None, modal:None, removal:"", pump:None, '
                         'token:None, payment:"", alternate:false, draw_activation:None, mana_risk:None }),')
    lines += ["] }", "static TABLE_TOKENS: &[TokenSpec] = &["]
    from variants.token_labels import specs
    for key, script, name, colors, keywords, rule in specs(registry.HERE):
        lines.append(f'TokenSpec {{ child:None, key:{literal(key)}, script:{literal(script)}, zh:{literal(name)}, '
                     f'colors:{colors}, keywords:{literal(keywords)}, rule:{literal(rule)} }},')
    lines.append("];\n")
    return "\n".join(lines), "".join(json.dumps(r, ensure_ascii=False, separators=(",", ":"))+"\n"
                                    for r in materials.values())
