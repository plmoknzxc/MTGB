"""Mana abilities whose cost, not just colour, identifies a choice."""
import re

MODES={
    ("T","C","1 T","Any"),("T","G","1 T","Any"),("T","C","1 T","U"),
    ("T","C","T","Any"),("T","G","1","Combo R W"),("1 G","Any"),
    *(("T",x,"Sac<1/CARDNAME>",x) for x in "WUBRG")
}
PRICES={"T":"{T}", "1 T":"{1}, {T}", "1":"{1}", "1 G":"{1}{G}",
        "Sac<1/CARDNAME>":"Sacrifice this artifact"}


def profile(script):
    lines=script.strip().splitlines()
    if len(lines)<5 or not re.fullmatch(r"ManaCost:(?:[1-8]|[WUBRG])(?: [WUBRG])*",lines[1]):
        return
    creature=bool(re.fullmatch(r"Types:(?:Artifact )?Creature [A-Za-z -]+",lines[2]))
    if not (creature and re.fullmatch(r"PT:\d+/\d+",lines[3]) or lines[2]=="Types:Artifact"):
        return
    start=4 if creature else 3
    if creature and lines[-2] in ("K:Fabricate:1","K:Fabricate:2"):
        n=int(lines[-2][-1])
        extra=lines[4:-2]
        if extra and extra not in [["K:"+k] for k in ("Haste","Menace","Flying","Reach","Trample")]:
            return
        prefix=extra[0][2:] if extra else ""
        if prefix=="Reach":
            prefix+=" (This creature can block creatures with flying.)"
        text=("a +1/+1 counter on it or create a 1/1 colorless Servo artifact creature token." if n==1 else
              "two +1/+1 counters on it or create two 1/1 colorless Servo artifact creature tokens.")
        if lines[-1]=="Oracle:"+(prefix+r"\n" if prefix else "")+f"Fabricate {n} (When this creature enters, put "+text+")":
            return dict(kind="Modular",event="nonland",target="Fabricate",ops=[["Fabricate",n,0]],
                        keys=[k[2:] for k in lines[4:-1]],cost="",creature=True,lines=lines[1:4],
                        trigger=f"装配{n}：在此生物上放{n}个+1/+1指示物，或派出{n}个1/1无色自动机衍生神器生物。")
        return
    keys=[]; oracle=[]; modes=[]; ops=[]
    for row in lines[start:-1]:
        if creature and not ops and not keys and row=="K:Deathtouch":
            keys.append("Deathtouch")
            oracle.append(keys[0])
            continue
        m=re.fullmatch(r"A:AB\$ Mana \| Cost\$ (.+?) \| Produced\$ (.+?) \| SpellDescription\$ (.+)",row)
        if not m or m[1] not in PRICES:
            return
        cost,out,desc=m.groups()
        add="Add "+{"Combo R W":"{R} or {W}", "Any":"one mana of any color"}.get(out,"{"+out+"}")+"."
        oracle.append(PRICES[cost]+": "+add)
        if desc!=add and desc!=oracle[-1] or "Sac<" in cost and creature:
            return
        modes.extend((cost,out))
        ops.append([out.removeprefix("Combo ").replace(" ",""),int("T" in cost.split()),int("Sac<" in cost)])
    if tuple(modes) in MODES and lines[-1]=="Oracle:"+r"\n".join(oracle):
        return dict(kind="Modular", event="nonland",target="ManaModes",ops=ops,keys=keys,
                    cost="",creature=creature,prices=modes[::2],lines=lines[1:start],trigger="")
