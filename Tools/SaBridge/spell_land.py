"""Review one physical MDFC at a time; require both an effect and a land test."""
from hashlib import sha256

LAND_CASE = "catalog_modal::every_modal_land_enters_produces_printed_mana_and_leaves_as_its_front"

# Front-specific tests for effects not represented by a generic module.
CASES = {
    "Stump Stomp": ("fcd19c31392ab208db6ae6490c3fbc12a3f875da6223e0eee12577322a8ce499", "Bite", "目标由你操控的生物对目标不由你操控的生物或鹏洛客造成等同于其力量的伤害。"),
    "Khalni Ambush": ("2011460961e2976b65a0e013bddd1b541f2847d0180bf177bea36a6ace79e20c", "Fight", "目标由你操控的生物与目标不由你操控的生物互斗。"),
    "Bridgeworks Battle": ("5ffa171af1021b01b731c6cb9f0615dd487bca6619aa82d8b474f4543a641306", "OptionalFight", "目标由你操控的生物得+2/+2直到回合结束。它与至多一个目标不由你操控的生物互斗。"),
    "Strength of the Harvest": ("dcdc839c02c38bcd736d07bc2d1ba2de18f5f0a7d4a0f9852b9526573defcbc0", "Creature", "结附于生物。你每操控一个生物和／或结界，所结附的生物便得+1/+1。"),
    "Song-Mad Treachery": ("19f5c7da37b6f4197c0714a742923ab436003af72ffc3f9c1abca770b8cb00f1", "Creature", "获得目标生物的操控权直到回合结束。重置该生物。它获得敏捷异能直到回合结束。"),
    "Sea Gate Restoration": ("464d21d39607c5bcc12ccbd994fe701d2fd836d7b671841f96f8b9f3b9705d64", "Draw", "抓等同于你手牌数量加一的牌。本盘游戏中，你的手牌数量没有上限。"),
    "Revitalizing Repast": ("a466b9eaaaa821f84122259288ddfbac18463152f995cd86f51a8a1092c010c0", "Creature", "在目标生物上放置一个+1/+1指示物。它获得不灭异能直到回合结束。"),
    "Malakir Rebirth": ("607b7f02af7af190c38444e89b30a1046e611b2c6d40beb90b2f26ac207b123e", "Creature", "选择目标生物。你失去2点生命。直到回合结束，该生物获得「当此生物死去时，将它在其拥有者的操控下横置移回战场。」"),
    "Legion Leadership": ("08e9db80caff84a5f424873cc6b57c015dee55e04a50bec0a877205d1969e81f", "Creature", "将目标生物的力量加倍，且它获得先攻异能直到回合结束。"),
    "Glasswing Grace": ("ed829e97383bc24b3f07bd2b4e83ab871d75d0ab0d8b2cb43f10fb7d0945f0df", "Creature", "结附于生物。所结附的生物得+2/+2且具有飞行与系命异能。"),
    "Blackbloom Rogue": ("66c0d00d27cb055996c32e40781af7090b5c99b7976c5ccec29857bb045ae6bc", "Threshold", "此生物具有威慑。只要任一对手的坟墓场中有八张或更多牌，此生物便得+3/+0。"),
    "Hagra Mauling": ("316ce217ec0b3115ee904b51930fe2e8b4c442cbf37e2e7e776e12a34d6e0027", "Creature", "消灭目标生物。"),
    "Kabira Takedown": ("0bfe20bdee2c7366f98ac75f66486776bb615044789fe818c7f4f4e2c7499481", "Creature,Planeswalker", "卡彼拉猎捕对目标生物或鹏洛客造成伤害，其数量等同于由你操控的生物数量。"),
    "Spikefield Hazard": ("4c25d43adca1bd958977594e3edb85f2a0f403d078bc3df523ddf8d02b6c818e", "Any", "尖岩原险境对任意一个目标造成1点伤害。若以此法受过伤害的永久物本回合中将死去，改为将它放逐。"),
    "Boggart Trawler": ("dcf5f3db3ce5fe7af8def82df11cb230bb4d9705d497395f76e7d8bc7098f897", "Player", "放逐目标牌手的坟墓场。"),
    "Umara Wizard": ("5a2bf1f1c7a238c8450fe82372ab933a6760f0ccf9a4a6e97cc2c8675dc9b577", "wizard", "每当你施放瞬间、法术或法术师咒语时，此生物获得飞行异能直到回合结束。"),
}
REUSE = {
    "Bala Ged Recovery": "target_spell",
    "Beyeen Veil": "target_spell",
    "Kazandu Mammoth": "enter_land",
    "Makindi Stampede": "target_spell",
    "Vastwood Fortification": "target_spell",
    "Zof Consumption": "spell",
}

import land_wave


def reviewed(row):
    return (row["name"] in land_wave.CASES or row["name"] in CASES or row["name"] in REUSE) and (
        row["status"] == "mapping_review" and bool(row["prints"])
        and set(row["prints"].values()) == {"other_layout"})

def profile(script):
    if "AlternateMode:Modal\n" not in script:
        return
    import catalog, modular, target_chain
    name = script.splitlines()[0][5:]
    if name not in land_wave.CASES and name not in CASES and name not in REUSE:
        return
    faces = catalog.modal_land(script, reviewed_front=True)
    if not faces or faces[2]:
        return
    front, back, _, life = faces
    if name in land_wave.CASES:
        spec = land_wave.profile(script)
        if not spec:
            return
    elif name in REUSE:
        spec = modular.profile(front) or target_chain.profile(front)
        if not spec or spec["event"] != REUSE[name]:
            return
    else:
        digest, target, label = CASES[name]
        if sha256(script.encode()).hexdigest() != digest:
            return
        lines = front.splitlines()
        event, op = {
            "Stump Stomp": ("target_spell", "Bite"),
            "Khalni Ambush": ("target_spell", "Fight"),
            "Bridgeworks Battle": ("target_spell", "OptionalFight"),
            "Strength of the Harvest": ("target_spell", "Aura"),
            "Song-Mad Treachery": ("target_spell", "GainControl"),
            "Sea Gate Restoration": ("spell", "Draw"),
            "Revitalizing Repast": ("target_spell", "PutCounter"),
            "Malakir Rebirth": ("target_spell", "Rebirth"),
            "Legion Leadership": ("target_spell", "DoublePower"),
            "Glasswing Grace": ("target_spell", "Aura"),
            "Blackbloom Rogue": ("static", "Threshold"),
            "Hagra Mauling": ("target_spell", "Destroy"),
            "Spikefield Hazard": ("target_spell", "DealDamage"),
            "Kabira Takedown": ("target_spell", "DealDamage"),
            "Boggart Trawler": ("target_enter", "ExileGraveyard"),
            "Umara Wizard": ("cast_wizard", "Flying"),
        }[name]
        spec = dict(kind="Modular",event=event,target=target,ops=[[op,0,0]],keys=[],frontCase=True,
                    trigger=label,creature=lines[2].startswith("Types:Creature"),
                    lines=lines[1:3]+[x for x in lines if x.startswith("PT:")])
    produced = script.split("\nALTERNATE\n")[1].split("Produced$ ")[1].split(" | ")[0]
    color = produced.removeprefix("Combo ").replace(" ", "")
    return dict(spec,landFace=dict(name=back,life=life,color=color))
