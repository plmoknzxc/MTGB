//! Cross creatures parsed from SA scripts. The oracle below does not use
//! engine characteristics, damage suggestions, or AI decisions as expectations.
use super::*;
use mtg_engine::{card::Keyword, Step};

#[derive(Clone, Copy)]
struct Body {
    name: &'static str,
    script: &'static str,
    power: i32,
    toughness: i32,
    colors: u8,
    protected: u8,
    artifact: bool,
    walk: Option<&'static str>,
    toxic: i32,
    grant: Option<&'static str>,
}

fn color(c: char) -> Option<u8> {
    "WUBRG".find(c).map(|n| 1 << n)
}

impl Body {
    fn parse(p: &'static mtgb_sa::Printing) -> Option<Self> {
        let script = p.script;
        let field = |tag: &str| script.lines().find_map(|l| l.strip_prefix(tag));
        let types = field("Types:")?;
        if !types.split_whitespace().any(|t| t == "Creature") {
            return None;
        }
        let (pow, tough) = field("PT:")?.split_once('/')?;
        let power: i32 = pow.parse().ok()?;
        let toughness: i32 = tough.parse().ok()?;
        if power < 0 || toughness <= 0 {
            return None;
        }
        let mut colors = 0;
        for sym in field("ManaCost:")?.chars() {
            if !sym.is_ascii_digit() && !matches!(sym, ' ' | '/') {
                colors |= color(sym)?;
            }
        }
        let mut protected = 0;
        let mut walk = None;
        let mut toxic = 0;
        for line in script.lines() {
            let (tag, value) = line.split_once(':')?;
            match tag {
                "Name" | "Types" | "ManaCost" | "PT" | "Oracle" => (),
                // An unactivated AB doesn't affect the board. Only admit these
                // to the separate pool below, never to the spell/casting tests.
                "A" if value.starts_with("AB$ ") => (),
                "SVar" if script.contains("\nA:AB$ ") => (),
                "K" => match value {
                    "First Strike"
                    | "Double Strike"
                    | "Trample"
                    | "Lifelink"
                    | "Deathtouch"
                    | "Indestructible"
                    | "Wither"
                    | "Infect"
                    | "Flying"
                    | "Reach"
                    | "Vigilance"
                    | "Haste"
                    | "Flash"
                    | "Menace"
                    | "Defender"
                    | "CARDNAME can't block."
                    | "Horsemanship"
                    | "Shadow"
                    | "Fear"
                    | "Intimidate"
                    | "Skulk"
                    | "Shroud"
                    | "Hexproof"
                    | "Prowess"
                    | "Changeling" => (),
                    "Protection from white" => protected |= 1,
                    "Protection from blue" => protected |= 2,
                    "Protection from black" => protected |= 4,
                    "Protection from red" => protected |= 8,
                    "Protection from green" => protected |= 16,
                    "Protection:Artifact:Protection from artifacts" => protected |= 32,
                    v if v.starts_with("Toxic:") => toxic += v[6..].parse::<i32>().ok()?,
                    v if v.starts_with("Landwalk:") && walk.is_none() => {
                        let land = v.strip_prefix("Landwalk:")?;
                        if !matches!(land, "Plains" | "Island" | "Swamp" | "Mountain" | "Forest") {
                            return None;
                        }
                        walk = Some(land);
                    }
                    _ => return None,
                },
                _ => return None,
            }
        }
        let body = Body {
            name: p.name,
            script,
            power,
            toughness,
            colors,
            protected,
            artifact: types.split_whitespace().any(|t| t == "Artifact"),
            walk,
            toxic,
            grant: None,
        };
        body.nonlethal().then_some(body)
    }
    fn nonlethal(self) -> bool {
        let hits = if self.has("Double Strike") { 2 } else { 1 };
        // Check the board at Main2, so all cases must survive an unblocked attack.
        self.power * hits < 20
            && (self.toxic + if self.has("Infect") { self.power } else { 0 }) * hits < 10
    }
    fn has(self, k: &str) -> bool {
        self.grant == Some(k)
            || self
                .script
                .lines()
                .any(|line| line.strip_prefix("K:") == Some(k))
    }
    /// Derive the expected post-activation profile from unconditional self pumps.
    /// Dynamic values, extra payments and target selection need other oracles.
    fn pumped(mut self) -> Option<Self> {
        let mut abilities = self.script.lines().filter_map(|s| s.strip_prefix("A:"));
        let pump = abilities.next()?.strip_prefix("AB$ Pump | ")?;
        if abilities.next().is_some() || self.has("Defender") {
            return None;
        }
        let mut defined = false;
        let mut paid = false;
        let before = (self.power, self.toughness);
        for field in pump.split('|') {
            let (name, v) = field.trim().split_once("$ ")?;
            match name {
                "Cost"
                    if v.chars()
                        .all(|c| c == ' ' || c.is_ascii_digit() || color(c).is_some()) =>
                {
                    paid = true
                }
                "Defined" if v == "Self" => defined = true,
                "ActivationLimit" if v.parse::<usize>().ok()? > 0 => (),
                "SpellDescription" | "PlayerTurn" | "SorcerySpeed" => (),
                "NumAtt" => self.power += v.parse::<i32>().ok()?,
                "NumDef" => self.toughness += v.parse::<i32>().ok()?,
                "KW" if matches!(
                    v,
                    "First Strike"
                        | "Double Strike"
                        | "Flying"
                        | "Menace"
                        | "Trample"
                        | "Deathtouch"
                        | "Indestructible"
                        | "Lifelink"
                        | "Vigilance"
                        | "Infect"
                        | "Wither"
                        | "Intimidate"
                        | "Fear"
                        | "Shadow"
                ) =>
                {
                    self.grant = Some(v)
                }
                _ => return None,
            }
        }
        (defined
            && paid
            && self.nonlethal()
            && self.power >= 0
            && self.toughness > 0
            && ((self.power, self.toughness) != before || self.grant.is_some()))
        .then_some(self)
    }
    fn protected_from(self, other: Self) -> bool {
        self.protected & other.colors != 0 || self.protected & 32 != 0 && other.artifact
    }
    fn can_block(self, a: Self, land: bool) -> bool {
        !land
            && !self.has("CARDNAME can't block.")
            && !a.protected_from(self)
            && (!a.has("Flying") || self.has("Flying") || self.has("Reach"))
            && (!a.has("Fear") || self.artifact || self.colors & 4 != 0)
            && (!a.has("Intimidate") || self.artifact || self.colors & a.colors != 0)
            && (!a.has("Skulk") || self.power <= a.power)
            && (!a.has("Horsemanship") || self.has("Horsemanship"))
            && self.has("Shadow") == a.has("Shadow")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Test {
    Duel,
    Fresh,
    Pair,
    Walk,
    Passive,
    Pump,
}

#[derive(Clone, Copy)]
pub struct Case {
    attacker: Body,
    blocker: Body,
    test: Test,
}

pub fn matrix() -> Vec<Case> {
    let (activated, bodies): (Vec<_>, Vec<_>) = practice::CARDS
        .iter()
        .filter_map(Body::parse)
        .partition(|b| b.script.contains("\nA:AB$ "));
    // Cover both roles of every compatible creature. Prefer complementary
    // abilities over the quadratic product of interchangeable attackers.
    let mut out = Vec::new();
    let mut used = BTreeSet::new();
    let mut add = |attacker: Body, blocker: Body, test: Test| {
        let c = Case {
            attacker,
            blocker,
            test,
        };
        if used.insert(c.key(2)) {
            out.push(c)
        }
    };
    let pool = |ability| {
        bodies
            .iter()
            .copied()
            .filter(|b| b.has(ability))
            .collect::<Vec<_>>()
    };
    let keywords = [
        "First Strike",
        "Double Strike",
        "Indestructible",
        "Deathtouch",
        "Lifelink",
        "Trample",
        "Flying",
        "Reach",
        "Wither",
        "Infect",
        "Vigilance",
        "Defender",
        "Menace",
        "Haste",
        "Fear",
        "Shadow",
        "Horsemanship",
    ];
    let groups: Vec<_> = keywords.iter().map(|k| pool(*k)).collect();
    for (k, group) in keywords.iter().zip(&groups) {
        assert!(!group.is_empty(), "empty role {k}");
    }
    let anchor = |name| *bodies.iter().find(|c| c.name == name).unwrap();
    let bear = anchor("Grizzly Bears");
    for (i, &body) in bodies.iter().enumerate() {
        let select = |idx: usize| {
            let p = &groups[idx % groups.len()];
            p[(i / keywords.len() + i) % p.len()]
        };
        // Every body takes a turn on defense, including creatures that can't block.
        let atk = select(i);
        add(
            if atk.has("Defender") { bear } else { atk },
            body,
            Test::Duel,
        );
        let defense = select(i + 7);
        if body.has("Haste") || body.has("Defender") || i % 19 == 0 {
            add(body, defense, Test::Fresh);
        }
        if body.has("Defender") {
            continue;
        }
        add(body, defense, Test::Duel);
        if body.walk.is_some() {
            add(body, bear, Test::Walk);
            add(body, bear, Test::Duel);
        }
        if body.has("Menace") {
            let b = if body.has("Flying") {
                anchor("Wind Drake")
            } else {
                bear
            };
            add(body, b, Test::Pair);
            add(body, b, Test::Duel);
        }
        if body.has("Flying") {
            add(body, select(7), Test::Duel);
        }
        if body.has("Trample") || body.has("Double Strike") {
            add(body, anchor("Memnite"), Test::Duel);
        }
        if body.protected != 0 || body.has("Fear") || body.has("Intimidate") {
            for allow in [true, false] {
                if let Some(&b) = bodies.iter().find(|&&b| {
                    b.power > 0
                        && b.can_block(body, false) == allow
                        && !b.has("Shadow")
                        && !b.has("CARDNAME can't block.")
                }) {
                    add(body, b, Test::Duel);
                }
            }
        }
    }
    // Force contact for every pair of damage-related keyword roles. The
    // rotation alone can leave the combatants separated by evasion.
    let damaging = [
        "First Strike",
        "Double Strike",
        "Indestructible",
        "Deathtouch",
        "Lifelink",
        "Trample",
        "Wither",
        "Infect",
    ];
    let group = |k| &groups[keywords.iter().position(|&name| name == k).unwrap()];
    for role in damaging {
        let attackers = group(role);
        for opposing in damaging {
            if opposing == "Trample" {
                continue;
            }
            let defenders = group(opposing);
            let (a, b) = attackers
                .iter()
                .copied()
                .filter(|a| a.power > 0 && !a.has("Defender") && !a.has("Menace"))
                .find_map(|a| {
                    defenders
                        .iter()
                        .copied()
                        .find(|&b| b.power > 0 && b.can_block(a, false))
                        .map(|b| (a, b))
                })
                .unwrap_or_else(|| panic!("missing contact for {role} vs {opposing}"));
            add(a, b, Test::Duel);
        }
    }
    // Pair every body with an inactive activated ability once. Where possible,
    // also activate a pump on the actual card and check it through cleanup.
    for &body in &activated {
        if let Some(a) = body.pumped() {
            add(a, bear, Test::Pump);
        }
    }
    let mut pending = std::collections::VecDeque::from(activated);
    // Choose an attacker from the back and find a legal blocker from the front.
    // Put defenders first so they always get the defensive role.
    pending
        .make_contiguous()
        .sort_by_key(|a| !a.has("Defender"));
    while let Some(a) = pending.pop_back() {
        if a.has("Defender") {
            add(bear, a, Test::Passive);
            continue;
        }
        let b = if pending.is_empty() {
            bear
        } else {
            let pos = pending
                .iter()
                .position(|b| b.can_block(a, false))
                .unwrap_or(0);
            pending.remove(pos).unwrap()
        };
        add(a, b, Test::Passive);
    }
    assert!(
        bodies.len() > 900
            && out.len() > 4500
            && out.iter().filter(|c| c.test == Test::Pump).count() >= 200,
        "unexpected combat coverage: {} keyword bodies / {} pairs",
        bodies.len(),
        out.len()
    );
    out
}

#[derive(Clone, Copy)]
struct Combatant {
    body: Body,
    damage: i32,
    minus: i32,
    dead: bool,
    gain: i32,
}

impl Combatant {
    fn new(body: Body) -> Self {
        Self {
            body,
            damage: 0,
            minus: 0,
            dead: false,
            gain: 0,
        }
    }
    fn power(&self, early: bool) -> i32 {
        if self.dead || !(self.body.has("Double Strike") || self.body.has("First Strike") == early)
        {
            0
        } else {
            (self.body.power - self.minus).max(0)
        }
    }
    fn receive(&mut self, from: Body, n: i32) {
        if self.body.protected_from(from) || n == 0 {
            return;
        }
        if from.has("Wither") || from.has("Infect") {
            self.minus += n;
        } else {
            self.damage += n;
        }
        if self.minus >= self.body.toughness
            || (!self.body.has("Indestructible")
                && (self.damage + self.minus >= self.body.toughness || from.has("Deathtouch")))
        {
            self.dead = true;
        }
    }
    fn check(&self, g: &Game, id: ObjectId) {
        assert_eq!(
            g.battlefield.contains(&id),
            !self.dead,
            "survival {}",
            self.body.name
        );
        if self.dead {
            assert!(g
                .player(g.obj(id).owner)
                .graveyard
                .iter()
                .any(|&x| g.obj(x).card.name == self.body.name));
        } else {
            assert_eq!(g.obj(id).damage, self.damage, "damage {}", self.body.name);
            assert_eq!(
                g.card_view(id).power,
                Some(self.body.power - self.minus),
                "power {}",
                self.body.name
            );
            assert_eq!(
                g.card_view(id).toughness,
                Some(self.body.toughness - self.minus),
                "toughness {}",
                self.body.name
            );
        }
    }
}

fn confirm(g: &mut Game, sel: &Selection, key: &str, row: &mut Value) {
    let m = practice::menu(g, sel, false).unwrap();
    let answer = m
        .choices
        .into_iter()
        .find(|c| c.key == key)
        .unwrap_or_else(|| panic!("missing {key}"))
        .answer;
    let Answer::Submit(a) = answer else {
        panic!("cannot submit {key}")
    };
    row["paths"].as_array_mut().unwrap().push(json!([key]));
    send(g, a);
}

impl Case {
    pub fn family(&self) -> &'static str {
        match self.test {
            Test::Duel => "combat",
            Test::Fresh => "combatFresh",
            Test::Pair => "combatMenace",
            Test::Walk => "combatLandwalk",
            Test::Passive => "combatPassive",
            Test::Pump => "combatPump",
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut key = format!(
            "{seats}|{}|{}|{}",
            self.family(),
            self.attacker.name,
            self.blocker.name
        );
        if self.test == Test::Walk {
            key.push('|');
            key.push_str(self.attacker.walk.unwrap());
        }
        key
    }

    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let (a, b) = (self.attacker, self.blocker);
        let fresh = self.test == Test::Fresh;
        let pair = self.test == Test::Pair;
        let defender = PlayerId((seats - 1) as u8);
        let mut defense = vec![b.name];
        if pair {
            defense.push(b.name);
        }
        if self.test == Test::Walk {
            defense.push(a.walk.unwrap());
        }
        let mut g = if fresh {
            let spare = if a.name == "Memnite" {
                "Grizzly Bears"
            } else {
                "Memnite"
            };
            let mut g = game(db, seats, &[a.name], &[spare], &defense);
            cast(&mut g, a.name, &[], &[], row);
            g
        } else {
            game(db, seats, &[], &[a.name], &defense)
        };
        let attacker = *g
            .battlefield
            .iter()
            .find(|&&c| g.obj(c).controller == A && g.obj(c).card.name == a.name)
            .unwrap();
        let mut unpumped = None;
        if self.test == Test::Pump {
            row["stage"] = json!("activate combat pump");
            unpumped = Some(g.card_view(attacker));
            let mut sel = Selection::default();
            let key = format!("card:{}", attacker.0 + 1);
            let first = practice::menu(&g, &sel, false)
                .unwrap()
                .choices
                .into_iter()
                .find(|c| c.key == key)
                .unwrap_or_else(|| panic!("missing {key}"));
            let mut path = vec![key];
            let answer = if let Answer::PermanentMenu(Some(id)) = first.answer {
                assert_eq!(id, attacker);
                sel.permanent = Some(id);
                let pick = practice::menu(&g, &sel, false).unwrap().choices.into_iter()
                    .find(|c| matches!(c.answer, Answer::Submit(Action::Activate{source,..}) if source==attacker))
                    .expect("no pump choice");
                path.push(pick.key);
                pick.answer
            } else {
                first.answer
            };
            let Answer::Submit(action @ Action::Activate { source, .. }) = answer else {
                panic!("pump not submitted")
            };
            assert_eq!(source, attacker);
            row["paths"].as_array_mut().unwrap().push(json!(path));
            send(&mut g, action);
            settle(&mut g);
            let view = g.card_view(attacker);
            assert_eq!(
                (view.power, view.toughness),
                (Some(a.power), Some(a.toughness))
            );
            if let Some(k) = a.grant {
                assert!(
                    view.keywords.contains(&Keyword::parse_simple(k).unwrap()),
                    "missing {k}"
                );
            }
        }
        let blockers: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&c| g.obj(c).controller == defender && g.obj(c).card.name == b.name)
            .collect();
        assert_eq!(blockers.len(), if pair { 2 } else { 1 });
        let attack = !a.has("Defender") && (!fresh || a.has("Haste"));
        let eligible = b.can_block(a, self.test == Test::Walk);
        let block = attack && eligible && (pair || !a.has("Menace"));
        let mut attacked = false;
        let mut blocked = false;
        let mut complete = false;
        let mut allocations = Vec::new();
        for _ in 0..72 {
            assert!(g.game_over.is_none());
            if g.step == Step::Main2 {
                complete = true;
                break;
            }
            match g.pending() {
                Decision::Priority { .. } => send(&mut g, Action::Pass),
                Decision::DeclareAttackers { player, .. } => {
                    row["stage"] = json!("attack menu");
                    assert_eq!(player, A);
                    let mut sel = Selection::default();
                    let m = practice::menu(&g, &sel, false).unwrap();
                    let key = format!("attack:{}:player:{seats}", attacker.0 + 1);
                    assert_eq!(m.choices.iter().any(|c| c.key == key), attack);
                    if attack {
                        row["paths"].as_array_mut().unwrap().push(json!([key]));
                        sel.attackers.push((attacker, Target::Player(defender)));
                        assert!(practice::menu(&g, &sel, false)
                            .unwrap()
                            .choices
                            .iter()
                            .any(|c| c.key == format!("attack-remove:{}", attacker.0 + 1)));
                    }
                    confirm(&mut g, &sel, "ok", row);
                    attacked = attack;
                    assert_eq!(g.obj(attacker).tapped, attack && !a.has("Vigilance"));
                }
                Decision::DeclareBlockers { player, .. } => {
                    row["stage"] = json!("block menu");
                    assert_eq!(player, defender);
                    let mut sel = Selection::default();
                    for &id in &blockers {
                        let m = practice::menu(&g, &sel, false).unwrap();
                        let key = format!("block:{}:{}", id.0 + 1, attacker.0 + 1);
                        assert_eq!(m.choices.iter().any(|c| c.key == key), block);
                        if block {
                            if pair && !sel.blocks.is_empty() {
                                assert!(
                                    !m.choices.iter().any(|c| c.key == "ok"),
                                    "one blocker on menace"
                                );
                            }
                            row["paths"].as_array_mut().unwrap().push(json!([key]));
                            sel.blocks.push((id, attacker));
                        }
                    }
                    confirm(&mut g, &sel, "ok", row);
                    blocked = block;
                }
                Decision::Allocate {
                    player, suggested, ..
                } => {
                    row["stage"] = json!("damage assignment");
                    assert_eq!(player, A);
                    allocations.push(suggested);
                    confirm(&mut g, &Selection::default(), "confirm-amount", row);
                }
                other => panic!("unexpected decision {other:?}"),
            }
        }
        assert!(complete, "combat did not end");
        assert_eq!((attacked, blocked), (attack, block));
        row["stage"] = json!("damage and life");
        let mut left = Combatant::new(a);
        let mut right = vec![Combatant::new(b); blockers.len()];
        let mut lost = 0;
        let mut poison = 0;
        let mut assigned = allocations.iter();
        if attack {
            for early in [true, false] {
                if left.dead {
                    break;
                }
                let power = left.power(early);
                let mut remaining = power;
                if block {
                    let active: Vec<_> = right.iter_mut().filter(|c| !c.dead).collect();
                    let mut incoming = 0;
                    let mut outgoing = 0;
                    let mut amounts = vec![];
                    let n_blockers = active.len();
                    for (i, c) in active.into_iter().enumerate() {
                        let n = c.power(early);
                        if !a.protected_from(b) {
                            incoming += n;
                            if b.has("Lifelink") {
                                c.gain += n;
                            }
                        }
                        let lethal = (b.toughness - c.damage - c.minus).max(0);
                        let lethal = if a.has("Deathtouch") {
                            lethal.min(1)
                        } else {
                            lethal
                        };
                        let given =
                            if !a.has("Trample") && (i + 1 == n_blockers || power < 2 * lethal) {
                                remaining
                            } else {
                                remaining.min(lethal)
                            };
                        amounts.push(given);
                        if !b.protected_from(a) {
                            outgoing += given;
                        }
                        c.receive(a, given);
                        remaining -= given;
                    }
                    if power > 0
                        && (amounts.len() > 1
                            || !amounts.is_empty() && a.has("Trample") && remaining > 0)
                    {
                        if a.has("Trample") {
                            amounts.push(remaining);
                        }
                        assert_eq!(assigned.next(), Some(&amounts), "assigned damage");
                    }
                    if a.has("Lifelink") {
                        left.gain += outgoing;
                    }
                    left.receive(b, incoming);
                    if !a.has("Trample") {
                        remaining = 0;
                    }
                }
                if remaining > 0 {
                    if a.has("Infect") {
                        poison += remaining;
                    } else {
                        lost += remaining;
                    }
                    poison += a.toxic;
                    if a.has("Lifelink") {
                        left.gain += remaining;
                    }
                }
            }
        }
        assert!(assigned.next().is_none());
        left.check(&g, attacker);
        assert_eq!(g.player(A).graveyard.len(), usize::from(left.dead));
        assert_eq!(
            g.player(defender).graveyard.len(),
            right.iter().filter(|c| c.dead).count()
        );
        for (state, id) in right.iter().zip(blockers) {
            state.check(&g, id);
        }
        for seat in 0..seats {
            let player = PlayerId(seat as u8);
            let life = if player == A {
                20 + left.gain
            } else if player == defender {
                20 - lost + right.iter().map(|c| c.gain).sum::<i32>()
            } else {
                20
            };
            assert_eq!(g.player(player).life, life, "life seat {seat}");
            assert_eq!(
                g.poison(player),
                if player == defender { poison } else { 0 }
            );
        }
        let check_cleanup = unpumped.is_some() && !left.dead;
        if let Some(start) = unpumped.filter(|_| !left.dead) {
            row["stage"] = json!("combat pump cleanup");
            let turn = g.turn;
            for _ in 0..32 {
                if g.turn != turn {
                    break;
                }
                assert!(matches!(g.pending(), Decision::Priority { .. }));
                send(&mut g, Action::Pass);
            }
            assert_ne!(turn, g.turn, "turn did not end");
            let end = g.card_view(attacker);
            assert_eq!(
                (end.power, end.toughness, end.keywords),
                (start.power, start.toughness, start.keywords)
            );
            assert_eq!(g.obj(attacker).damage, 0);
        }
        row["combat"] = json!({"attack":attack,"block":block,"assigned":allocations.len(),"damage":lost,"poison":poison,"cleanup":check_cleanup});
    }
}
