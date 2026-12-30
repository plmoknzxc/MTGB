"""Route the same approved face and live printing to the mechanism-specific checks."""


def check(name, row, spec):
    from land_smoke import KEYS
    if (name != row["name"] or (row["seq"], row["lane"]) != (spec["fixture"], spec["lane"])
            or KEYS[name] not in row["printings"]):
        raise ValueError("Mismatched multi-face fixture " + name)
    if row["group"] == "modal_dfc":
        import eclipse_modal_protocol as protocol
    elif row["group"] == "transform":
        import eclipse_transform_protocol as protocol
    else:
        raise ValueError("Unknown double-faced family " + name)
    return protocol.check(name, row, spec)
