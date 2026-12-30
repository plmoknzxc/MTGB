"""SA-specific corrections for pinned single-faced upstream scripts."""
from hashlib import sha256


_ORIGINAL = {
    "Proclamation of Rebirth": "7404343afc5f97337140f1e64fef133ad243a5e9a05f25fa1b160fa4e909c42a",
    "Sothera, the Supervoid": "57b1a1c665e7f2512f1864ca0187d11892cfba3ed6dfb1e090f82c81754a080f",
    "Serra Avatar": "5a337a8662500bc1ebb9169f4672f197aa0beead7e82de46ba440fd7c7d66d4b",
    "Undying Rage": "48499aa8dafcd2100b82264df3fce77bff20a8d2dc89d9bce0a030681198a723",
}

_SOTHERA = (
    "T:Mode$ Phase | Phase$ End of Turn | ValidPlayer$ You | TriggerZones$ Battlefield | "
    "CheckSVar$ Occupied | SVarCompare$ LTSeats | Execute$ SacSothera | "
    "TriggerDescription$ At the beginning of your end step, if a player controls no creatures, "
    "sacrifice Sothera, then put a creature card exiled with it onto the battlefield under your "
    "control with two additional +1/+1 counters on it.\n"
    "SVar:Occupied:PlayerCountPropertycontrolsCreature$Amount\n"
    "SVar:Seats:PlayerCountPlayers$Amount\n"
    "SVar:SacSothera:DB$ Sacrifice | Defined$ Self | SacValid$ Self | SubAbility$ ReturnOne\n"
    "SVar:ReturnOne:DB$ ChangeZone | Origin$ Exile | Destination$ Battlefield | "
    "ChangeType$ Creature.ExiledWithSource | ChangeNum$ 1 | Mandatory$ True | "
    "GainControl$ True | WithCountersType$ P1P1 | WithCountersAmount$ 2\n"
)


def normalize(script):
    name = script.partition("\n")[0].removeprefix("Name:")
    if name not in _ORIGINAL:
        return script
    if sha256(script.encode("utf8")).hexdigest() != _ORIGINAL[name]:
        raise ValueError(f"Review changed SA source before applying correction to {name}")
    if name == "Proclamation of Rebirth":
        # The pinned script prints Forecast only in Oracle. SA handles its timing and activation limit.
        if "Forecast$" in script or "Forecast — {5}{W}, Reveal this card from your hand:" not in script:
            raise ValueError("Review Forecast before supplementing Proclamation of Rebirth")
        ability = ("A:AB$ ChangeZone | Cost$ 5 W Reveal<1/CARDNAME> | Forecast$ True | "
                   "ValidTgts$ Creature.YouOwn+cmcLE1 | TgtZone$ Graveyard | Origin$ Graveyard | "
                   "Destination$ Battlefield | SpellDescription$ Forecast — Return target creature card "
                   "with mana value 1 or less from your graveyard to the battlefield.\n")
        return script.replace("Oracle:", ability + "Oracle:", 1)
    if name == "Sothera, the Supervoid":
        return script.replace("Oracle:", _SOTHERA + "Oracle:", 1)
    # In SA the origin of the ability is still on the battlefield at death.
    return script.replace(" | TriggerZones$ Graveyard", "", 1)
