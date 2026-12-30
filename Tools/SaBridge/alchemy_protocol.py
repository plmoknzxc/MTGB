"""Verify rebalanced printing identity from both live seats."""
import lunar_protocol
from land_smoke import KEYS, table
from wave_protocol import _advance


def check(name, row, spec):
    key = KEYS[name]
    if (name != row["name"] or (row["seq"], row["lane"]) != (spec["fixture"], spec["lane"])
            or key not in row["printings"]):
        raise ValueError("Mismatched rebalance fixture " + name)
    import alchemy_target_protocol
    if name in alchemy_target_protocol.NAMES:
        return alchemy_target_protocol.check(name, row, spec)
    if row["group"] != "None":
        import alchemy_faces_protocol
        return alchemy_faces_protocol.check(name, row, spec)
    if row["kind"] == "land":
        with table({name: 60}, 1, life=40) as t:
            t.use("hand", name)
            for _ in range(20):
                if t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]:
                    for v in t.frame["views"]:
                        land, = v["players"][0]["battlefield"]
                        assert land["name"] == name and land["printingKey"] == key
                    return
                _advance(t)
            raise AssertionError((name, t.options))
    return lunar_protocol.check(name, dict(spec, lane=row["kind"]))
