"""Plan regressions from complete SA scripts. A match never grants admission."""
from collections import Counter, defaultdict
import hashlib
import json
import re

DISPLAY = {"SpellDescription","TriggerDescription","Description","TgtPrompt","StackDescription"}
AMOUNT = {"NumAtt","NumDef","NumDmg","CounterNum","LifeAmount","NumCards","TokenAmount","ChangeNum"}
PARAM = re.compile(r"([+-]?)[1-9]\d*$")


# SA scripts use the same field grammar for top-level abilities and named
# callbacks. A nested Mode/Event is not a numeric SVar, even if it has no args.
HEADS = {"A": ("AB", "SP"), "T": ("Mode",), "S": ("Mode",), "R": ("Event",),
         "SVar": ("AB", "SP", "DB", "Mode", "Event", "Kind")}
LINKS = {"Execute", "SubAbility", "ReplaceWith", "RepeatSubAbility",
         "TrueSubAbility", "FalseSubAbility", "WinSubAbility", "LoseSubAbility"}
LINK_LISTS = {"AddAbility", "AddTrigger", "AddTriggers", "AddStaticAbility",
              "Triggers", "Abilities", "StaticAbilities", "staticAbilities",
              "ReplacementEffects", "ResultSubAbilities"}
FIELD = re.compile(r"([A-Za-z][A-Za-z0-9_]*)\s*\$\s*(.+)")
REFERENCE = re.compile(r"[A-Za-z0-9_]+")
# A bare pipe also separates the printed ranges and explanations on die rolls
# and the level and ability on spacecraft. Never consume a $ field as prose.
RANGE_END = re.compile(r"(?:^|\s)\d+(?:[-—–]\d+|\+| or less)?$")
EXPRESSION_SOURCES = set("""
    Count Number SVar ActivePlayer TriggerObjectsCards DungeonsCompleted TriggerCount TriggerCountMax ReplaceCount
    AllTargeted ChosenCard ChosenPlayer Convoked Crewed DefendingPlayer
    DelayTriggerRemembered DelayTriggerRememberedLKI Discarded Emerged Enchanted
    Equipped Exiled ExiledCards ExiledWith Imprinted OriginalHost ParentTarget
    ParentTargeted Remembered RememberedLKI RememberedPlayer ReplacedCard
    ReplacedCardController Returned Revealed RevealedCards Sacrificed SacrificedLKI
    Self Tapped Targeted TargetedController TargetedLKICopy TargetedObjects
    TargetedOrController TargetedPlayer TriggerObjectsAttackers TriggerRemembered
    TriggeredAttacker TriggeredAttackers TriggeredAttackingPlayer TriggeredBlocker
    TriggeredBlockers TriggeredCard TriggeredCardController TriggeredCardLKI
    TriggeredCardLKICopy TriggeredCardOwner TriggeredCards TriggeredDefendingPlayer
    TriggeredNewCardLKICopy TriggeredPlayer TriggeredPlayersDefenders
    TriggeredPlayersOpponentVotedDiff TriggeredSource TriggeredSourceController
    TriggeredSpellAbility TriggeredTarget TriggeredTargets You
""".split())
# Preserve selectors and arithmetic verbatim. These are operands for later
# validation, not a claim that our planner can evaluate them.
SELECTOR = re.compile(r"PlayerCount[\w.]*|Valid\w* [\w.+!,]+|TriggeredSpellAbility>TargetedObjects")
LITERALS = {"NeedsToPlayVar", "BuffedBy", "AttachAITgts", "RollModifyCost", "AllowFreeCast"}


class ScriptError(ValueError):
    """A location and reason for the review queue, never a partial match."""


def _fields(raw):
    fields = {}
    previous = None
    for block in raw.split("|"):
        block = block.strip()
        match = FIELD.fullmatch(block)
        if not match:
            if (block and "$" not in block and previous in DISPLAY
                    and RANGE_END.search(fields[previous])):
                fields[previous] += " | " + block
                continue
            raise ScriptError("invalid_field")
        key, value = match.groups()
        if key in fields:
            raise ScriptError("duplicate_field:" + key)
        fields[key] = value
        previous = key
    return fields


def _expression(ref, raw):
    source, sep, value = raw.partition("$")
    if not sep:
        if (ref in LITERALS or raw.lower() in ("true", "false")
                or re.fullmatch(r"[+-]?\d+(?:[-+]\w+)?", raw)
                or re.fullmatch(r"SVar:\w+:(?i:true|false)", raw)):
            return ("literal", ref, raw)
        raise ScriptError("unknown_literal:" + ref)
    if not (source in EXPRESSION_SOURCES or SELECTOR.fullmatch(source)):
        raise ScriptError("unknown_expression:" + source)
    if not value.strip() or "|" in value or value.endswith(("$", "/")):
        raise ScriptError("invalid_expression:" + source)
    if source == "Count":
        return ("count", ref, value)
    return ("expression", ref, source, value)


def _operation(tag, raw, ref, links):
    fields = _fields(raw)
    if tag == "DeckRule":
        kind, command = "DeckRule", ref
    else:
        kind = next((key for key in HEADS[tag] if key in fields), None)
        if not kind:
            raise ScriptError("missing_operation:" + tag)
        command = fields.pop(kind)
        if tag == "SVar":
            # Binding names matter even when two DB actions have the same
            # signature. Keep the operation reusable independently of its name.
            yield ("definition", ref, kind, command)
    yield ("operation", tag, kind, command)
    for k, v in sorted(fields.items()):
        if k in DISPLAY:
            continue
        # Values written during resolution (e.g. CostCountersRemoved) need
        # not be file-local. Only check fields requiring named definitions.
        if k in ("CheckSVar", "BranchConditionSVar"):
            links.append((v, False))
        if k in LINKS or k in LINK_LISTS:
            if k in LINKS:
                links.append((v, True))
            else:
                for item in re.split(r"\s*[,&]\s*", v):
                    if k == "ResultSubAbilities":
                        # Keep the entire case table in the signature, including
                        # range boundaries, ordering and any fallback.
                        label, sep, item = item.partition(":")
                        if not sep or not label:
                            raise ScriptError("invalid_roll_table")
                    links.append((item.strip(), True))
            yield ("link", k, v)
            continue
        if k in AMOUNT and (match := PARAM.fullmatch(v)):
            v = match[1] + "#"
        category = ("cost" if k == "Cost" else "target" if k.startswith(("Tgt", "Target", "Valid"))
                    else "condition" if k.startswith(("Condition", "Activation", "IsPresent", "Optional"))
                    else "parameter")
        yield (category, command, k, v)


def _face(lines, offset):
    """Definitions and references are scoped to one face."""
    parts = []
    definitions = set()
    operations = set()
    references = []
    for number, line in enumerate(lines, offset):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        tag, sep, raw = line.partition(":")
        raw = raw.strip()
        if tag == "Oracle" and sep:
            continue  # An empty printed text field is legal.
        try:
            if not sep or not raw:
                raise ScriptError("empty_directive:" + tag)
            if tag in ("Name", "PT", "ManaCost", "Types"):
                continue
            if tag == "K":
                parts.append(("keyword", raw))
                continue
            if tag in ("Colors", "Loyalty", "Variant", "Text", "Defense", "Lights", "HandLifeModifier"):
                parts.append(("attribute", tag, raw))
                continue
            ref = None
            if tag in ("SVar", "DeckRule"):
                ref, sep, raw = raw.partition(":")
                raw = raw.strip()
                if not sep or not REFERENCE.fullmatch(ref) or not raw:
                    raise ScriptError("invalid_binding:" + tag)
                if tag == "SVar":
                    if ref in definitions:
                        raise ScriptError("duplicate_binding:" + ref)
                    definitions.add(ref)
                    if raw.partition("$")[0].strip() not in HEADS[tag]:
                        parts.append(_expression(ref, raw))
                        continue
                    operations.add(ref)
            elif tag not in HEADS:
                raise ScriptError("unknown_directive:" + tag)
            links = []
            parts.extend(_operation(tag, raw, ref, links))
            references.extend((number, target, action) for target, action in links)
        except ScriptError as exc:
            raise ScriptError(f"{number}:{exc}") from None
    for number, target, action in references:
        if target not in (operations if action else definitions):
            raise ScriptError(f"{number}:unresolved_link:{target}")
    if not any(p[0] == "keyword" or (p[0] == "operation" and p[1] != "SVar") for p in parts):
        raise ScriptError(f"{offset}:no_ability")
    return tuple(parts)


def parse(script):
    """Return all components or raise ScriptError; no admission decision here."""
    lines = script.splitlines()
    if "ALTERNATE" not in lines:
        return _face(lines, 1)
    pivot = lines.index("ALTERNATE")
    front = lines[:pivot]
    if front.count("AlternateMode:Modal") != 1 or lines.count("ALTERNATE") != 1:
        raise ScriptError(f"{pivot + 1}:invalid_faces")
    # The two faces may independently name an X or a DB action. Do not
    # resolve a dangling front-face link against the back or vice versa.
    front[front.index("AlternateMode:Modal")] = ""
    return (("face", "Modal", "front"), *_face(front, 1),
            ("face", "Modal", "back"), *_face(lines[pivot + 1:], pivot + 2))


def split(script):
    """Compatibility API for the quantity and isolated-review tools."""
    try:
        return parse(script)
    except ScriptError:
        return None


def build(cards, scripts, checks, additions, out):
    """Partition every pending identity and select earlier witnesses for a fast trial."""
    counts=Counter()
    exact={}
    known=defaultdict(set)
    by_event=defaultdict(set)
    deferred=[]
    for card in cards:
        name=card["name"]
        if card["status"] not in ("active","candidate"):
            continue
        sources=scripts.get(name,())
        if len(sources)!=1 or hashlib.sha256(sources[0].encode()).hexdigest()!=card["script_sha256"]:
            if card["status"]=="candidate":
                raise ValueError("Stale source "+name)
            continue
        reason = None
        try:
            parts = parse(sources[0])
        except ScriptError as exc:
            parts, reason = None, str(exc)
        if card["status"]=="active":
            if not parts or not card["cases"]:
                continue
            exact.setdefault(parts,name)
            if name in checks:
                for part in parts:
                    known[part].add(name)
                spec=checks[name]
                by_event[spec.get("event",spec["kind"])].add(name)
        else:
            deferred.append((name,parts,reason))
    selected=set(additions)
    related=Counter()
    with (out/"candidate-review.jsonl").open("w",encoding="utf8") as f:
        for name,parts,reason in deferred:
            if name in additions:
                status="compiled"
                profile=checks[name]
                if not parts:
                    # Existing bespoke profiles can have non-standard scripts.
                    related.update(by_event[profile.get("event",profile["kind"])])
                for part in set(parts or ()):
                    if part[0] in ("operation","keyword","target","condition","cost","count","expression"):
                        related.update(known[part])
            elif not parts:
                status="unparsed"
            elif parts in exact:
                status="similar_structure"
            elif all(part in known for part in parts):
                status="known_parts"
            else:
                status="missing_parts"
            counts[status]+=1
            row = dict(name=name, status=status, peer=exact.get(parts),
                       missing=[p for p in parts or () if p not in known])
            if status == "unparsed":
                row["reason"] = reason
            f.write(json.dumps(row, ensure_ascii=False) + "\n")
    # Include a representative per overlapping event and operation, so a very
    # common effect never crowds every other interaction out of a preview.
    neighbors={}
    for name in sorted(related,key=lambda n:(-related[n],n)):
        spec=checks[name]
        family=spec.get("event",spec["kind"])
        for op in spec.get("ops",[]) or [[""]]:
            neighbors.setdefault((family,op[0]),name)
    selected.update(neighbors.values())
    plan=dict(candidates=len(deferred), counts=counts, additions=sorted(additions),
              preview=sorted(selected), protocol_only=True)
    (out/"mechanic-plan.json").write_text(json.dumps(plan,ensure_ascii=False,indent=2),encoding="utf8")
    return plan
