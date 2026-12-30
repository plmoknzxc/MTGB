"""Replay Limited rule windows with two real seats and private wire snapshots."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import table
from static_smoke import main, permanent

TUTORS = {
    "Lay of the Land": "Forest", "Sylvan Scrying": "Forest",
    "Eladamri's Call": "Memnite", "Fabricate": "Bonesplitter",
    "Steelshaper's Gift": "Bonesplitter", "Open the Armory": "Bonesplitter",
    "Idyllic Tutor": "Holy Strength", "Solve the Equation": "Shock",
    "Time of Need": "Isamaru, Hound of Konda", "Call the Gatewatch": "Teferi, Hero of Dominaria",
    "Demonic Tutor": "Memnite", "Diabolic Tutor": "Memnite",
}
COLORS = {
    "Angel's Feather": ("Eager Cadet", "W"), "Kraken's Eye": ("Fugitive Wizard", "U"),
    "Demon's Horn": ("Typhoid Rats", "B"), "Dragon's Claw": ("Raging Goblin", "R"),
    "Wurm's Tooth": ("Llanowar Elves", "G"),
}


def resolve(t):
    assert t.view["stackCount"]
    t.choose("ok")
    t.choose("ok")


def search(t, name, helper, reveal):
    assert t.request["kind"] == "InputSelectCardsFromList"
    options = [o for o in t.request["options"] if "card" in o]
    allowed = {helper}
    if not reveal:
        allowed.update((name, "Mana Confluence"))
        assert len(options) == t.own["libraryCount"]
        assert t.request["minCount"] == 1 and "ok" not in t.options
        t.choose("ok", reject=True)
    else:
        if name == "Sylvan Scrying":
            allowed.add("Mana Confluence")
        if name == "Solve the Equation":
            allowed.add(name)
        assert t.request["minCount"] == 0 and "ok" in t.options
    assert {o["card"]["name"] for o in options} == allowed
    before = t.own
    t.choose(next(o["id"] for o in options if o["card"]["name"] == helper))
    t.choose("ok")
    if reveal:
        assert t.request["kind"] == "RevealCards"
        assert [c["name"] for c in t.request["previewCards"]] == [helper]
        t.choose("confirm-cards")
    assert t.request["kind"] == "InputPassPriority"
    assert t.own["libraryCount"] == before["libraryCount"] - 1
    assert t.own["handCount"] == before["handCount"] + 1
    assert sum(c["name"] == helper for c in t.own["hand"]) == 1 + sum(
        c["name"] == helper for c in before["hand"])
    assert not t.frame["views"][1]["players"][0]["libraryCards"]


def check(name, spec, colors):
    from pipeline_smoke import pay
    case = spec["target"]
    if case in ("Falcon","DeathMana","Haven","HalfMill","Specter","Slag","Reckon","Gnaw","RingBlack","VoidStalker","Captain","InvokeAngel","FlyerCost","Bless","Primadox","Benediction","ManaSliver","Sleep","Giant","Clone","Wall","GhoulBack","Boar","Fight","RingWhite","Apostle","Birth","Hauler","Maulhorn","WildGuess","Fortify","Clay","Odric","Garruk","Witch","Execute","Fury","Krenko","Clock","Court","Shade","Raider","Wurm","Wishes","StaffRed","PreventSource","Seraph","Newt","StaffBlue","StaffWhite","StaffGreen"):
        from classic_checks import check as classic
        return classic(name, spec, colors)
    if case in ("SmallBlock","StealCounter","RingBlue","TripleTap","AttackTap","TapAura","SplitThree","EndBeast","MultiDryad","GreenFlash","CatAttach","EnterTapped","StaffBlack","PermanentLife","ForestWolf","ForceLarge","IslandSlip","HandExile","PowerSap","SacRegen","ColorTeam","DeadReturn","EquipCurse"):
        from opponent_checks import check as opponent
        return opponent(name, spec, colors)
    if case in ("ShellLock", "ArcticBoost", "ShelterAll", "AirStomp", "Bottle", "ServantSwitch", "SpyReveal", "OrderTop", "EdictSingle", "JaceMemory", "QuickenNext", "EdictEach", "SelfStrike", "ExileBurn", "ReanimateOwn", "DrawDiscardOwn", "ThiefDraw", "PaidDraw", "HandLoss", "RallyUntap"):
        from rochester_checks import check as rochester
        return rochester(name, spec, colors)
    if case in ("Islands5", "TapRuin", "LureAttack", "Retarget", "Pox", "CombatDraw", "ColorBurn", "DiscardZombie", "CopySpell", "AttackXR"):
        from third_pair_checks import check as third_pair
        return third_pair(name, spec, colors)
    if case in ("Crown","Ghoul","Vampire","Veil","SelfUntap","Shift","XEntry","Collapse","NoBlock","ElfMana",
                "Explore","MustSwing","TapIn","LootTap","PreventNext","Loot","Rat","NeedsIsland","SlipTarget","SoloBlock","PingBoth","Slip","EntryMana",
                "Cradle","DoubleLoot","EndBounce","BounceSelf","AttackSurveil","OptionalLoot","DeathReturn","DrainDamage","FrostTap","DisableBlock","Connive","SnowLoot","SnowSlip","Bazaar","PhyrexianSlip"):
        from second_pair_checks import check as second_pair
        return second_pair(name,spec,colors)
    if case in ("HandPick","Freeze","FreezeTwo","Prevent","Tunneler","Bypass","Throw","DamageMill","Ring",
                "Angel","CatchUp","Satchel","Web","RegenAura","Shield"):
        from pick_two_checks import check as pick_two
        return pick_two(name,spec,colors)
    helper = TUTORS.get(name)
    if case == "ColorLife":
        helper, symbol = COLORS[name]
    if case == "ArborUntap":
        helper = "Forest"
    land = "Forest" if case == "ForestCount" else "Mana Confluence"
    copies = 6 if len(colors) >= 10 else 12
    deck = {name: copies}
    if helper:
        deck[helper] = 4
    deck[land] = 60 - sum(deck.values())
    with table(deck, 1, life=60, opponent={"Memnite": 60}) as t:
        for i in range(len(colors)):
            turn = 2*i + 1
            main(t, turn)
            t.use("hand", land)
            if i == 0 and case in ("Borrow", "BurnBoth", "Stonehorn"):
                second(t)
                play_other(t, "Memnite")
                turn = 3
                main(t, turn)
        if land != "Forest":
            pay(t, colors)
        life = t.own["life"]
        t.use("hand", name)
        if case in ("Borrow", "BurnBoth", "ExtraTarget"):
            assert t.request["abilityText"] == spec["trigger"]
            t.choose("player:1" if case == "ExtraTarget" else key(permanent(t.opp, "Memnite")))
        resolve(t)
        if case in ("Tutor", "RevealTutor"):
            search(t, name, helper, case == "RevealTutor")
        elif case in ("Harvest", "ForestCount"):
            assert t.own["life"] == life + len(colors)
        elif case == "Stonehorn":
            assert t.view["stackItems"][0]["description"] == spec["trigger"]
            resolve(t)
            t.forward(lambda: t.view["turn"] == turn+1 and t.view["phase"] == "MAIN1")
            t.forward(lambda: t.request["kind"] == "InputAttack" and t.seat == 2)
            assert t.view["turn"] == turn+3
        elif case == "Borrow":
            t.forward(lambda: t.request["kind"] == "InputAttack")
            card = permanent(t.own, "Memnite")
            assert t.view["turn"] == turn and "attack:"+str(card["id"])+":player:2" in t.options
            t.forward(lambda: t.view["turn"] == turn+1)
            assert permanent(t.opp, "Memnite")["id"] == card["id"]
        elif case == "BurnBoth":
            assert not t.opp["battlefield"]
            damage = {"Chandra's Outrage": 2, "First Volley": 1}.get(name, 0)
            assert t.opp["life"] == 60 - damage
            assert t.own["life"] == life - (0 if damage else 2)
        elif case in ("Extra", "ExtraTarget"):
            owners = [1, 1, 2] if name == "Time Stretch" else [1, 2]
            for offset, seat in enumerate(owners, 1):
                t.forward(lambda: t.view["turn"] == turn+offset and t.view["phase"] == "MAIN1")
                assert t.seat == seat
        elif case == "ArborUntap":
            main(t, turn+2)
            t.use("hand", "Forest")
            forest = t.use("battlefield", "Forest")
            t.use("battlefield", name)
            assert set(t.options) - {"cancel"} == {key(forest)}
            t.choose(key(forest))
            resolve(t)
            assert not permanent(t.own, "Forest")["tapped"] and permanent(t.own, name)["tapped"]
        else:
            if case == "DrawMill":
                t.forward(lambda: t.request["kind"] == "InputSelectTargets")
                t.choose("player:2")
            elif case == "ColorLife":
                main(t, turn+2)
                pay(t, symbol)
                t.use("hand", helper)
            elif case == "Seeker":
                t.forward(lambda: t.view["turn"] == turn+1 and t.view["phase"] == "MAIN1" and t.seat == 2)
                play_other(t, "Memnite")
                resolve(t)
            else:
                assert case == "Barbs"
                main(t, turn+2)
                pay(t, "G")
            before, other = t.own, t.opp
            assert all(any(item["description"] == spec["trigger"] and item["kind"] == "trigger"
                           for item in view["stackItems"]) for view in t.frame["views"])
            resolve(t)
            if case == "Barbs":
                assert t.own["life"] == before["life"] - 1
                return
            assert t.request["kind"] == "InputConfirm" and t.seat == 1
            t.choose("yes")
            if case == "DrawMill":
                assert t.opp["libraryCount"] == other["libraryCount"] - 1
                assert len(t.opp["graveyardCards"]) == len(other["graveyardCards"]) + 1
            elif case == "ColorLife":
                assert t.own["life"] == before["life"] + 1
            else:
                assert t.opp["life"] == other["life"] - 1
