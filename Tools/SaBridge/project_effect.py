"""Compose existing combat keyword, cost and linear effect fixtures. Recognition only."""
import re
from collections import Counter


def profile(script):
    import modular
    import target_chain
    lines=script.strip().splitlines()
    if (len(lines)<5 or not lines[0].startswith("Name:") or not lines[-1].startswith("Oracle:")
            or not re.fullmatch(r"ManaCost:(?:[1-9]|[WUBRG]{1,2})(?: [WUBRG]{1,2})*",lines[1])):
        return
    creature=lines[2].startswith("Types:") and "Creature" in lines[2][6:].split()
    header=4 if creature else 3
    body=lines[header:-1]
    keys=[l[2:] for l in body if l.startswith("K:")]
    if set(keys)-modular.KEYS or len(keys)!=len(set(keys)) or keys and not creature:
        return
    action=[l for l in body if not l.startswith("K:")]
    if not action or not action[0].startswith(("T:","A:SP$ ","A:AB$ ")):
        return
    # Consume all keyword clauses before the last paragraph, matching multiplicity.
    clauses=lines[-1][7:].split(r"\n")
    rule=clauses.pop()
    printed=re.sub(r" \([^()]*\)","",";".join(clauses))
    if Counter(x.strip().lower() for x in re.split("[;,]",printed) if x.strip())!=Counter(k.lower() for k in keys):
        return
    cost=lines[1][9:].split()
    if any(len(c)==2 and c[0]==c[1] for c in cost):
        return
    hybrid=any(len(c)==2 for c in cost)
    projected=lines[:header]
    projected[1]="ManaCost:"+" ".join(x[0] for x in cost)
    # Keep the entire effect, ignore only trailing reminder text outside the
    # trigger sentence already checked by the existing independent recognizers.
    if action[0].startswith("T:"):
        desc=modular.fields(action[0][2:]).get("TriggerDescription")
        if not desc:
            return
        if rule!=desc and rule.startswith(desc) and re.fullmatch(r" \([^()]*\)",rule[len(desc):]):
            rule=desc
    reduced="\n".join(projected+action+["Oracle:"+rule])
    spec=modular.profile(reduced) or target_chain.targeted(reduced)
    if not spec or spec.get("event") not in {
            "target_spell","target_enter","target_activate","target_death","enter_self","dies_self","spell"}:
        return
    if hybrid and spec["event"] not in ("target_spell","target_enter","enter_self","dies_self"):
        return
    if spec["event"] in ("target_death","dies_self") and "Shroud" in keys:
        return
    return dict(spec,keys=sorted(keys),lines=lines[1:header],composed=True)
