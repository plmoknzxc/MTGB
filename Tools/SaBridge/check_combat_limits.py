"""Additional protocol regression for attacking power cutoffs. Run on a staged or installed worker."""
from equipment_smoke import key
from land_smoke import table
from pipeline_smoke import pay
from static_smoke import main, permanent


def verify(name, limit, power, creature):
    with table({name:12, creature:4, "Mana Confluence":44}, 1, life=40) as t:
        for i in range(power):
            main(t, 1 + 2*i)
            t.use("hand", "Mana Confluence")
        pay(t, "G"*power)
        t.use("hand", creature)
        main(t, 1 + 2*power)
        attacker = permanent(t.own, creature)
        assert attacker["power"] == power
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose(f"attack:{attacker['id']}:player:2")
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority")
        pay(t, "W" if name == "Searing Light" else "WG")
        spell = next(c for c in t.own["hand"] if c["name"] == name)
        assert (key(spell) in t.options) == (power <= limit), (name, power, t.options)
        if power > limit:
            t.choose(key(spell), reject=True)
            assert not t.view["stackCount"] and permanent(t.own, creature)["id"] == attacker["id"]
            return
        t.use("hand", name)
        assert t.request["kind"] == "InputSelectTargets"
        t.choose(key(attacker))
        assert t.view["stackCount"] == 1
        t.forward(lambda: not t.view["stackCount"])
        for view in t.frame["views"]:
            me = view["players"][0]
            assert not any(c["id"] == attacker["id"] for c in me["battlefield"])
            assert any(c["name"] == creature for c in me["graveyardCards"])


if __name__ == "__main__":
    for spell, cap in [("Searing Light", 2), ("Puncturing Light", 3), ("Terashi's Verdict", 3)]:
        for strength, sample in [(2, "Grizzly Bears"), (3, "Centaur Courser"), (4, "Rumbling Baloth")]:
            verify(spell, cap, strength, sample)
            print("PASS", spell, strength)

