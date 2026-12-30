"""Exercise merge, flip and meld using both public seat projections."""
from land_smoke import KEYS


def check(name, row, spec):
    if (name != row["name"] or (row["seq"], row["lane"]) != (spec["fixture"], spec["lane"])
            or KEYS[name] not in row["printings"]):
        raise ValueError("Mismatched merge fixture " + name)
    if row["family"] == "mutate":
        import mutate_protocol as protocol
    elif row["family"] == "flip":
        import flip_protocol as protocol
    elif row["family"] == "meld":
        import meld_protocol as protocol
    else:
        raise ValueError("Unexpected merge family " + name)
    return protocol.check(name, row, spec)
