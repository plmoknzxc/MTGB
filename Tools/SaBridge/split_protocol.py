"""Two-seat wire regression. Run split_protocol.py [worker] [case ...].

Use the actual deck/start and response protocol with no engine fixture injection.
Exercise both seat orders, private menus and public stack/battlefield snapshots.
"""
from contextlib import contextmanager
from functools import lru_cache
from pathlib import Path
import json, os, subprocess, sys, tempfile

ROOT = Path(__file__).resolve().parent
LAND = "Mana Confluence"
SIDES = ["LeftSplit", "RightSplit", "Original"]


@lru_cache(None)
def printing_map(worker):
    keys = {}
    for row in worker.with_name("printings.tsv").read_text("utf-8-sig").splitlines():
        key, name = row.split("\t")
        if "/" in key:
            keys.setdefault(name, key)
    return keys


def deck(keys, counts):
    entries = []
    for name, n in counts.items():
        edition, number = keys[name].split("/", 1)
        entries.append(dict(setCode=edition, collectorNumber=number, count=n))
    return {"cards": entries}


class Duel:
    def __init__(self, proc, first, keys):
        self.proc, self.first, self.keys = proc, first, keys
        self.turn = 1
        self.read()
        self.main(1)

    def read(self):
        raw = self.proc.stdout.readline()
        if not raw:
            raise AssertionError(("worker closed", self.proc.poll(), getattr(self, "options", None)))
        self.frame = json.loads(raw)
        if "request" not in self.frame:
            raise AssertionError(self.frame.get("type"))
        self.req = self.frame["request"]
        self.seat = self.req["seat"]
        self.kind = self.req["kind"]
        self.options = {o["id"]: o for o in self.req["options"]}
        self.views = self.frame["views"]
        assert len(self.views) == 2
        self.view, self.remote = self.views[::1 if self.first == 1 else -1]
        self.own, self.opp = self.view["players"][::1 if self.first == 1 else -1]
        for i, v in enumerate(self.views):
            assert not v["players"][1-i]["hand"], "opponent saw private hand"
        if os.environ.get("SA_SPLIT_TRACE") and self.kind not in ("InputPassPriority","InputAttack","InputBlock"):
            print(self.seat, self.kind, self.req.get("message"), {k:v.get("label") for k,v in self.options.items()})

    def choose(self, option, *, reject=False, stale=None, order=None):
        if not reject:
            assert option in self.options, (self.kind, option, list(self.options))
        msg = dict(type="respond", session="split", seat=self.seat, option=option,
                   requestId=stale if stale is not None else self.req["requestId"])
        if order is not None:
            msg["order"] = order
        before = self.frame
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()
        if reject:
            assert json.loads(self.proc.stdout.readline())["type"] == "rejected"
        self.read()
        if reject:
            assert self.frame == before

    def main(self, turn=None):
        if turn is not None:
            self.turn = turn
        for _ in range(160):
            if (self.seat == self.first and self.view["turn"] == self.turn and self.view["phase"] == "MAIN1"
                    and self.kind == "InputPassPriority" and not self.view["stackCount"]):
                return
            if "keep" in self.options:
                self.choose("keep")
            elif self.kind == "InputSelectCardsFromList" and "ok" not in self.options:
                self.choose(next(k for k,o in self.options.items() if k.startswith("card:") and not o.get("selected")))
            else:
                self.choose("ok")
        raise AssertionError("did not reach own main phase")

    def step(self):
        if "submit-order" in self.options:
            order = [int(k.split(":")[1]) for k in self.options if k.startswith("order:")]
            assert order and len(set(order)) == len(order)
            self.choose("submit-order",order=order)
            return
        for key in ("ok","keep","confirm-cards","yes","choice:0",f"player:{3-self.first}"):
            if key in self.options and not self.options[key].get("disabled"):
                self.choose(key)
                return
        for key,o in self.options.items():
            if key not in ("undo-mana","cancel","back") and not o.get("disabled") and not o.get("selected"):
                self.choose(key)
                return
        raise AssertionError((self.kind,self.req.get("message"),list(self.options)))

    def until(self, ready):
        for _ in range(180):
            if ready():
                return
            self.step()
        raise AssertionError((self.kind,self.req.get("message"),list(self.options)))

    def use(self, zone, name):
        assert self.seat == self.first
        cards = [c for c in self.own[zone] if c["name"] == name and not c.get("tapped")]
        assert cards, (zone, name, [c["name"] for c in self.own[zone]])
        c = cards[0]
        self.choose("card:" + str(c["id"]))
        return c

    def lands(self, n):
        for i in range(n):
            self.main(i*2 + 1)
            self.use("hand", LAND)

    def pay(self, colors):
        for color in colors:
            self.use("battlefield", LAND)
            self.choose(next(k for k,v in self.options.items() if "{"+color+"}" in v["label"]))

    def faces(self, name, choices, zone="hand"):
        src = self.use(zone, name)
        assert self.kind == "dialog" and self.req["message"] == "getAbilityToPlay"
        assert self.req["sourceCardId"] == src["id"]
        assert self.req["sourceCard"]["zone"] == ("Hand" if zone == "hand" else "Graveyard")
        if choices is None:
            choices = [i for i in range(3) if f"choice:{i}" in self.options]
            assert choices
        assert set(self.options) == {"cancel"} | {f"choice:{k}" for k in choices}, (name,list(self.options))
        for k in choices:
            face = self.options[f"choice:{k}"]["castingFace"]
            assert face["printingKey"] == self.keys[name] == src["printingKey"]
            assert face["id"] == src["id"] and face["stateName"] == SIDES[k]
            assert face["name"] == (name if k == 2 else name.split(" // ")[k])
            assert face["originalName"] == name and face["currentRules"] and face["manaCost"]
        return src

    def stack(self, name, k, origin="Hand"):
        for view in self.views:
            item, = [i for i in view["stackItems"] if i["source"]["printingKey"] == self.keys[name] and i["kind"] == "spell"]
            assert item["kind"] == "spell" and item["castFrom"] == origin, (item["kind"],item.get("castFrom"))
            c = item["source"]
            assert c["name"] == (name if k == 2 else name.split(" // ")[k]), c
            assert c["stateName"] == SIDES[k] and c["printingKey"] == self.keys[name]
            assert item["description"] == c["currentRules"] and c["currentRules"], (item["description"],c["currentRules"])

    def target(self, name, k, key):
        assert self.kind == "InputSelectTargets" and self.req["abilityKind"] == "spell"
        c = self.req["sourceCard"]
        assert c["stateName"] == SIDES[k] and c["printingKey"] == self.keys[name]
        assert self.req["abilityText"]
        self.choose(key)
        self.choose("ok")


@contextmanager
def duel(worker, first, name, *, seed=819, extra=None, foe=None):
    worker,keys = worker if isinstance(worker,tuple) else (worker,printing_map(worker))
    pool = {name: 10, LAND: 50}
    if extra:
        pool.update(extra)
    decks = [deck(keys, foe or {"Island":60})] * 2
    decks[first-1] = deck(keys, pool)
    with tempfile.TemporaryDirectory(prefix="sa-split-") as tmp:
        start = Path(tmp) / "start.json"
        start.write_text(json.dumps(dict(session="split", seed=seed, formatId="none", startingLife=100,
            firstPlayerSeat=first, aiSeat=0, aiSeats=[], decks=decks)), encoding="utf-8")
        with subprocess.Popen([worker,start], stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                              encoding="utf-8", cwd=tmp,env=dict(os.environ,RUST_MIN_STACK="67108864")) as proc:
            try:
                yield Duel(proc, first, keys)
            finally:
                proc.stdin.close()
                proc.wait(timeout=10)


ROUTES = {
    "Alive // Well": (0, "GGGG", ""),
    "Appeal // Authority": (0, "G", "ally"),
    "Armed // Dangerous": (0, "GR", "ally"),
    "Assault // Battery": (0, "R", ""),
    "Assure // Assemble": (0, "GG", "ally"),
    "Beck // Call": (0, "GU", ""),
    "Bedeck // Bedazzle": (0, "BB", "ally"),
    "Bind // Liberate": (1, "GW", "ally"),
    "Boom // Bust": (1, "GGGGGR", ""),
    "Bottomless Pool // Locker Room": (0, "U", "ally:room"),
    "Bound // Determined": (1, "GU", ""),
    "Breaking // Entering": (0, "UB", ""),
    "Carnival // Carnage": (1, "GGBR", ""),
    "Catch // Release": (0, "GUR", ""),
    "Cease // Desist": (1, "GGGGGG", ""),
    "Central Elevator // Promising Stairs": (0, "GGGU", ":room"),
    "Charred Foyer // Warped Space": (0, "GGGR", ":room"),
    "Claim // Fame": (0, "B", "yard"),
    "Collision // Colossus": (1, "RG", "ally"),
    "Commit // Memory": (0, "GGGU", "ally"),
    "Connive // Concoct": (0, "GGUU", "ally"),
    "Consecrate // Consume": (1, "GGWB", ""),
    "Consign // Oblivion": (0, "GU", "ally"),
    "Coward // Killer": (0, "GR", "ally"),
    "Cramped Vents // Access Maze": (0, "GGGB", "foe:room"),
    "Crime // Punishment": (1, "GBG", ":x"),
    "Crude Abattoir // Unsavory Kitchen": (0, "R", "ally:room"),
    "Cut // Ribbons": (0, "GR", "ally"),
    "Dazzling Theater // Prop Room": (0, "GGGW", ":room"),
    "Dead // Gone": (0, "R", "ally"),
    "Defiled Crypt // Cadaver Lab": (0, "GGGB", ":room"),
    "Depose // Deploy": (0, "GW", "ally"),
    "Derelict Attic // Widow's Walk": (0, "GGB", ":room"),
    "Destined // Lead": (0, "GB", "ally"),
    "Discovery // Dispersal": (0, "GU", ""),
    "Dollmaker's Shop // Porcelain Gallery": (0, "GW", ":room"),
    "Double Jump // Flying Kick": (0, "GU", "ally"),
    "Down // Dirty": (0, "GGGB", ""),
    "Driven // Despair": (0, "GG", ""),
    "Dusk // Dawn": (0, "GGWW", ""),
    "Expansion // Explosion": (1, "GUURR", ":x"),
    "Experimental Lab // Staff Room": (0, "GGGG", ":room"),
    "Failure // Comply": (0, "GU", "shock"),
    "Far // Away": (1, "GGB", ""),
    "Farm // Market": (0, "GGW", "combat"),
    "Fast // Furious": (0, "GGR", ""),
    "Find // Finality": (0, "BB", ""),
    "Fire // Ice": (0, "GR", ""),
    "Flesh // Blood": (1, "RG", "ally"),
    "Flotsam // Jetsam": (0, "GG", ""),
    "Flower // Flourish": (0, "G", ""),
    "Funeral Room // Awakening Hall": (0, "GGB", ":room"),
    "Fuss // Bother": (0, "GGR", ""),
    "Gallifrey Falls // No More": (1, "GGW", "ally"),
    "Give // Take": (0, "GGG", "ally"),
    "Glassworks // Shattered Yard": (0, "GGR", "foe:room"),
    "Grand Entryway // Elegant Rotunda": (0, "GW", ":room"),
    "Greenhouse // Rickety Gazebo": (0, "GGG", ":room"),
    "Grind // Dust": (0, "GB", "ally"),
    "Heaven // Earth": (0, "GG", ":x"),
    "Hide // Seek": (1, "WB", ""),
    "Hit // Run": (0, "GBR", ""),
    "Hustle // Bustle": (0, "U", "ally"),
    "Illusion // Reality": (1, "GGG", "ally"),
    "Incubation // Incongruity": (0, "G", ""),
    "Indulge // Excess": (0, "GGR", ""),
    "Insult // Injury": (0, "GGR", ""),
    "Integrity // Intervention": (0, "R", "ally"),
    "Invert // Invent": (0, "U", "ally"),
    "Knowing // Half the Battle": (1, "GGR", ""),
    "Leave // Chance": (0, "GW", ""),
    "Life // Death": (0, "G", ""),
    "Meat Locker // Drowned Diner": (0, "GGU", "ally:room"),
    "Mirror Room // Fractured Realm": (0, "GGU", "ally:room"),
    "Moldering Gym // Weight Room": (0, "GGG", ":room"),
    "Mouth // Feed": (0, "GGG", ""),
    "Never // Return": (0, "GBB", "ally"),
    "Night // Day": (1, "GGW", ""),
    "Odds // Ends": (1, "GGGRW", ""),
    "Onward // Victory": (0, "GGR", "ally"),
    "Order // Chaos": (1, "GGR", ""),
    "Pain // Suffering": (0, "B", ""),
    "Painter's Studio // Defaced Gallery": (0, "GGR", ":room"),
    "Polluted Cistern // Dim Oubliette": (1, "GGGGB", "yard:room"),
    "Prepare // Fight": (0, "GW", "ally"),
    "Profit // Loss": (0, "GW", ""),
    "Protect // Serve": (0, "GGW", "ally"),
    "Pure // Simple": (1, "GGW", ""),
    "Push // Pull": (1, "GGGGBB", "yard"),
    "Rags // Riches": (0, "GGBB", ""),
    "Ready // Willing": (0, "GGW", ""),
    "Reason // Believe": (0, "U", ""),
    "Reduce // Rubble": (0, "GGU", "shock"),
    "Refuse // Cooperate": (0, "GGGR", "shock"),
    "Repudiate // Replicate": (1, "GGU", "ally"),
    "Research // Development": (1, "GGGUR", ""),
    "Response // Resurgence": (1, "GGGRW", ""),
    "Restricted Office // Lecture Hall": (0, "GGWW", ":room"),
    "Revival // Revenge": (1, "GGGGWB", ""),
    "Rise // Fall": (1, "BR", ""),
    "Road // Ruin": (0, "GGG", ""),
    "Roaring Furnace // Steaming Sauna": (0, "GR", "foe:room"),
    "Rough // Tumble": (0, "GR", ""),
    "Said // Done": (1, "GGGU", "ally"),
    "Secret Arcade // Dusty Parlor": (0, "GGGGW", ":room"),
    "Smoky Lounge // Misty Salon": (0, "GGR", ":room"),
    "Solitary Study // Endless Corridor": (0, "GW", ":room"),
    "Spiked Corridor // Torture Pit": (0, "GGGR", ":room"),
    "Spite // Malice": (1, "GGGB", "ally"),
    "Spring // Mind": (0, "GGG", ""),
    "Stand // Deliver": (0, "W", "ally"),
    "Start // Finish": (0, "GGW", ""),
    "Start // Fire": (0, "GGW", ""),
    "Status // Statue": (0, "B", "ally"),
    "Struggle // Survive": (0, "GGR", "ally"),
    "Supply // Demand": (0, "GGW", ":x"),
    "Surgical Suite // Hospital Room": (0, "GW", "yard:room"),
    "Thrash // Threat": (1, "GGRG", ""),
    "Ticket Booth // Tunnel of Hate": (0, "GGR", ":room"),
    "Toil // Trouble": (0, "GGB", ""),
    "Trial // Error": (0, "WU", "ally"),
    "Turn // Burn": (1, "GR", ""),
    "Underwater Tunnel // Slimy Aquarium": (0, "U", ":room"),
    "Unholy Annex // Ritual Chamber": (0, "GGB", ":room"),
    "Walk-In Closet // Forgotten Cellar": (0, "GGG", ":room"),
    "Warrant // Warden": (1, "GGGWU", ""),
    "Wax // Wane": (0, "G", "ally"),
    "Wear // Tear": (0, "GR", "ally"),
}

def fire_ice(worker, first):
    name = "Fire // Ice"
    for k in (0,1):
        with duel(worker,first,name) as t:
            t.lands(2)
            t.pay("RU")
            src = t.faces(name,[0,1])
            stale = t.req["requestId"]
            t.choose("choice:2",reject=True)
            t.choose("cancel")
            assert src in t.own["hand"]
            t.faces(name,[0,1])
            t.choose("choice:1",reject=True,stale=stale)
            t.choose(f"choice:{k}")
            target = f"player:{3-first}" if k==0 else f"card:{t.own['battlefield'][0]['id']}"
            t.target(name,k,target)
            t.stack(name,k)
            hand = len(t.own["hand"])
            t.main()
            assert t.opp["life"] == 100 - (2 if k==0 else 0)
            assert len(t.own["hand"]) == hand + k
            assert any(c["name"] == name and c["printingKey"] == src["printingKey"] for c in t.own["graveyardCards"])


def fuse(worker, first):
    name = "Alive // Well"
    with duel(worker,first,name) as t:
        t.lands(5)
        t.pay("GGGGW")
        life = t.own["life"]
        t.faces(name,[0,1,2])
        t.choose("choice:2")
        t.stack(name,2)
        t.main()
        assert t.own["life"] == life + 2
        assert sum(bool(c.get("token")) for c in t.own["battlefield"]) == 1


def fuse_targets(worker, first):
    name = "Toil // Trouble"
    with duel(worker,first,name) as t:
        t.lands(6)
        t.pay("BBBBBR")
        t.faces(name,[0,1,2])
        t.choose("choice:2")
        target = f"player:{3-first}"
        t.target(name,2,target)
        t.target(name,2,target)
        t.stack(name,2)
        before = t.opp["life"]
        t.main()
        # First half makes the target draw two, then Trouble counts those cards.
        hand = t.remote["players"][2-first]["hand"]
        assert len(hand) == 9 and t.opp["life"] == before - 2 - len(hand)


def aftermath(worker, first):
    name = "Start // Finish"
    with duel(worker,first,name) as t:
        t.lands(3)
        t.pay("WBW")
        src = t.faces(name,[0])
        t.choose("choice:1",reject=True)
        t.choose("choice:0")
        t.stack(name,0)
        t.main(7)
        tokens = [c for c in t.own["battlefield"] if c.get("token")]
        assert len(tokens)==2
        target, payment = (f"card:{c['id']}" for c in tokens)
        t.pay("BBW")
        grave = t.faces(name,[1],"graveyardCards")
        assert src["id"] != grave["id"] and src["printingKey"] == grave["printingKey"]
        t.choose("choice:0",reject=True)
        t.choose("choice:1")
        assert t.req["sourceCard"]["zone"] == "Graveyard"
        t.target(name,1,target)
        assert t.kind == "InputSelectCardsFromList"
        assert set(t.options) == {"cancel",target,payment}
        assert t.req["sourceCard"]["stateName"] == SIDES[1]
        t.choose(payment)
        t.choose("cancel")
        assert all(c in t.own["battlefield"] for c in tokens) and grave in t.own["graveyardCards"]
        t.faces(name,[1],"graveyardCards")
        t.choose("choice:1")
        t.target(name,1,target)
        t.choose(payment)
        t.choose("ok")
        t.stack(name,1,"Graveyard")
        assert tokens[1] not in t.own["battlefield"] and tokens[0] in t.own["battlefield"]
        t.main()
        assert not any(c.get("token") for c in t.own["battlefield"])
        assert any(c["name"]==name and c["printingKey"]==src["printingKey"] for c in t.own["exileCards"])


def aftermath_x(worker, first):
    name = "Heaven // Earth"
    with duel(worker,first,name) as t:
        t.lands(3)
        t.pay("GRR")
        t.faces(name,[0])
        t.choose("choice:0")
        assert t.req["sourceCard"]["stateName"] == SIDES[0]
        assert set(t.options) == {"cancel","choice:0","choice:1","choice:2"}
        t.choose("choice:2")
        t.choose("ok")
        t.stack(name,0)
        t.main(7)
        t.pay("GRR")
        t.faces(name,[1],"graveyardCards")
        t.choose("choice:1")
        assert t.req["sourceCard"]["stateName"] == SIDES[1]
        assert set(t.options) == {"cancel","choice:0","choice:1"}
        t.choose("choice:1")
        t.choose("ok")
        t.stack(name,1,"Graveyard")
        t.main()
        assert any(c["name"]==name for c in t.own["exileCards"])


def room(worker, first):
    name = "Dazzling Theater // Prop Room"
    halves = name.split(" // ")
    for k in (0,1):
        with duel(worker,first,name) as t:
            t.lands(4)
            t.pay("WWWW")
            src = t.faces(name,[0,1])
            t.choose(f"choice:{k}")
            t.stack(name,k)
            t.main(9)
            doors = [c for c in t.own["battlefield"] if c.get("room")]
            door, = doors
            assert door["printingKey"] == src["printingKey"] and door["name"] == halves[k]
            assert door["stateName"] == SIDES[k]
            assert [door["leftRoom"],door["rightRoom"]] == halves
            assert [door["leftRoomUnlocked"],door["rightRoomUnlocked"]] == [k==0,k==1]
            t.pay("W"*(3+k))
            t.use("battlefield",halves[k])
            assert t.req["selectionPurpose"] == "roomDoor"
            key = f"choice:{1-k}"
            assert set(t.options) == {"cancel",key}
            preview = t.options[key]["card"]
            assert preview["id"] == door["id"] and preview["stateName"] == SIDES[1-k]
            assert preview["name"] == halves[1-k] and t.options[key]["modeCost"] == preview["manaCost"]
            t.choose(f"choice:{k}",reject=True)
            t.choose("cancel")
            assert door in t.own["battlefield"]
            t.use("battlefield",halves[k])
            t.choose(key)
            t.main()
            for view in t.views:
                card, = [c for c in view["players"][first-1]["battlefield"] if c.get("room")]
                assert card["id"] == door["id"] and card["name"] == name
                assert card["leftRoomUnlocked"] and card["rightRoomUnlocked"]
            assert f"card:{door['id']}" not in t.options


SPECIAL = {
    "Fire // Ice": fire_ice,
    "Alive // Well": fuse,
    "Toil // Trouble": fuse_targets,
    "Start // Finish": aftermath,
    "Heaven // Earth": aftermath_x,
    "Dazzling Theater // Prop Room": room,
}


def _other(t, name):
    assert t.seat == 2
    card = next(c for c in t.remote["players"][1]["hand"] if c["name"] == name)
    t.choose("card:"+str(card["id"]))


def _prepare(t, support, cost):
    start = 1
    if support == "ally":
        t.use("hand","Memnite")
        t.main()
    elif support == "yard":
        # Keep eight cards to cleanup. Choose the exact creature to discard.
        t.main(3)
        rock = next(c for c in t.own["hand"] if c["name"] == "Memnite")
        t.until(lambda: t.seat == 1 and t.kind == "InputSelectCardsFromList")
        t.choose("card:"+str(rock["id"]))
        t.choose("ok")
        t.main(5)
        assert any(c["name"]=="Memnite" for c in t.own["graveyardCards"])
        start = 5
    for i in range(len(cost)):
        turn = start + i*2
        t.main(turn)
        t.use("hand",LAND)
        if support not in ("foe","shock","combat") or (i and support=="foe"):
            continue
        t.until(lambda: t.seat == 2 and t.view["turn"] == turn+1 and t.view["phase"] == "MAIN1"
                and t.kind=="InputPassPriority" and t.view["stackCount"]==0)
        if not i:
            _other(t,"Mountain" if support=="shock" else "Memnite")
        if i+1 == len(cost) and support == "shock":
            _other(t,"Shock")
            t.choose("player:1")
            t.until(lambda: t.seat==1 and t.view["stackCount"]==1)
            item, = t.view["stackItems"]
            assert item["source"]["name"]=="Shock"
            return "stack:"+str(item["id"])
        if i+1 == len(cost) and support == "combat":
            t.until(lambda: t.seat==2 and t.kind=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            t.until(lambda: t.seat==1 and t.kind=="InputPassPriority")
            creature, = [c for c in t.opp["battlefield"] if c.get("attacking")]
            return "card:"+str(creature["id"])


def _regular(worker, name):
    face,cost,route = ROUTES[name]
    support,*flags = route.split(":")
    ally = support in ("ally","yard")
    extra = {name:12,"Memnite":12,LAND:36} if ally else None
    foe = ({"Mountain":36,"Shock":24} if support=="shock" else
           {"Mountain":36,"Memnite":24} if support in ("foe","combat") else None)
    with duel(worker,1,name,extra=extra,foe=foe) as t:
        target = _prepare(t,support,cost)
        t.pay(cost)
        src = t.faces(name,None)
        option = t.options[f"choice:{face}"]
        side = name.split(" // ")[face]
        assert option["castingFace"]["name"] == side
        t.choose(f"choice:{face}")
        if "x" in flags:
            assert "X" in t.req["message"]
            t.choose("choice:1")
        if target:
            t.target(name,face,target)
        def on_stack():
            return any(s["kind"] == "spell" and s["source"]["printingKey"] == src["printingKey"]
                       for s in t.view["stackItems"])
        t.until(on_stack)
        t.stack(name,face)
        assert src not in t.own["hand"]
        if target:
            item, = [s for s in t.view["stackItems"] if s["source"]["name"] == side]
            key = "stackId" if support=="shock" else "id"
            assert any(o.get(key) == int(target.split(":")[1]) for o in item["targets"]),item["targets"]
        zone = "battlefield" if "room" in flags else "graveyardCards"
        def done():
            return (not on_stack() and not t.view["stackCount"] and t.kind == "InputPassPriority"
                    and any(c["printingKey"] == src["printingKey"] for c in t.own[zone]))
        t.until(done)
        for view in t.views:
            final = [c for c in view["players"][0][zone] if c["printingKey"] == src["printingKey"]]
            assert final
            if "room" in flags:
                assert any(c["name"]==side and c["room"] and c["stateName"]==SIDES[face] and
                           [c["leftRoomUnlocked"],c["rightRoomUnlocked"]]==[face==0,face==1] for c in final)
            else:
                assert any(c["name"]==name and c["stateName"]=="Original" for c in final)


def _check(worker, name):
    if name in SPECIAL:
        for first in (1,2):
            SPECIAL[name](worker,first)
    else:
        _regular(worker,name)


def check(name, row, spec):
    from land_smoke import KEYS, WORKER
    assert row["group"] == "split" and name == row["name"]
    assert (row["seq"],row["lane"]) == (spec["fixture"],spec["lane"])
    assert KEYS[name] in row["printings"]
    _check((WORKER,KEYS),name)


if __name__ == "__main__":
    worker = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else ROOT / "local/worker.exe"
    failed = []
    for index,name in enumerate(ROUTES):
        if len(sys.argv)>2 and not ({str(index),name,getattr(SPECIAL.get(name),"__name__","")} & set(sys.argv[2:])):
            continue
        try:
            _check(worker,name)
            print("PASS",index,name,sep="\t",flush=True)
        except Exception as e:
            import traceback
            traceback.print_exc()
            print("FAIL",index,name,type(e).__name__,str(e)[:250],sep="\t",flush=True)
            failed.append(index)
    if failed:
        raise SystemExit(f"Failed {failed}")
