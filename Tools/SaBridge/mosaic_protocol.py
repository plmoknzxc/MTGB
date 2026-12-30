"""Route the same approved face and live printing to the mechanism-specific checks."""


def check(name, row, spec):
    from land_smoke import KEYS
    if (name != row["name"] or (row["seq"], row["lane"]) != (spec["fixture"], spec["lane"])
            or KEYS[name] not in row["printings"]):
        raise ValueError("Mismatched multi-face fixture " + name)
    if row["group"] == "split":
        import split_protocol as protocol
    elif row["group"] == "prepare":
        import prepare_protocol as protocol
    elif row["group"] in ("case", "class", "leveler", "prototype"):
        import levels_protocol as protocol
    else:
        raise ValueError("Unknown multi-face family " + name)
    return protocol.check(name, row, spec)
