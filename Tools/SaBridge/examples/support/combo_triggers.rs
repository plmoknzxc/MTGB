//! Resolve draw, lifegain and life loss through player-targeted and multiplayer
//! effects. Model draws one card at a time but life changes as a single event.
//! A pair of casts in one turn distinguishes second-draw and first-only triggers.
use super::*;
use mtg_engine::card::CounterKind;
type Name = &'static str;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Event {
    Draw,
    Gain,
    Loss,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Recipient {
    Caster,
    Player,
    Opponent,
    All,
    Others,
}
#[derive(Clone, Copy)]
struct Spell {
    name: Name,
    kind: Event,
    who: Recipient,
    n: i32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Counter,
    Draw,
    Gain,
    Drain,
    HurtDrawer,
}
#[derive(Clone, Copy)]
struct Watch {
    name: Name,
    kind: Event,
    opponent: bool,
    second: bool,
    once: bool,
    active: bool,
    effect: Effect,
    amount: Option<i32>,
    rider: Option<Rider>,
}
#[derive(Clone, Copy)]
pub struct Case {
    spell: Spell,
    watch: Watch,
    follow: Option<Watch>,
    away: bool,
    aim_away: bool,
}
fn parsed(line: Name) -> impl Iterator<Item = Name> {
    line.split(" | ").take_while(|v| {
        !v.starts_with("SpellDescription$ ") && !v.starts_with("TriggerDescription$ ")
    })
}
fn field(line: Name, tag: &str) -> Option<Name> {
    parsed(line).find_map(|v| v.strip_prefix(tag))
}
fn spell(name: Name, s: Name) -> Option<Spell> {
    if !s.lines().all(|l| {
        l.is_empty()
            || matches!(
                l.split(':').next(),
                Some("Name" | "Types" | "ManaCost" | "Oracle")
            )
            || l.starts_with("A:SP$ ")
    }) {
        return None;
    }
    let cost = s.lines().find_map(|l| l.strip_prefix("ManaCost:"))?;
    if !cost
        .split_whitespace()
        .all(|c| matches!(c, "W" | "U" | "B" | "R" | "G") || c.parse::<u32>().is_ok())
    {
        return None;
    }
    let mut lines = s.lines().filter(|l| l.starts_with("A:SP$ "));
    let line = lines.next()?;
    if lines.next().is_some()
        || !parsed(line).skip(1).all(|v| {
            [
                "Defined$ ",
                "ValidTgts$ ",
                "TgtPrompt$ ",
                "NumCards$ ",
                "LifeAmount$ ",
                "NumDmg$ ",
            ]
            .iter()
            .any(|p| v.starts_with(p))
                || v == "ReplaceDyingDefined$ Targeted"
        })
    {
        return None;
    }
    let (kind, amount) = match parsed(line).next()? {
        "A:SP$ Draw" => (Event::Draw, "NumCards$ "),
        "A:SP$ GainLife" => (Event::Gain, "LifeAmount$ "),
        "A:SP$ DealDamage" => (Event::Loss, "NumDmg$ "),
        "A:SP$ LoseLife" => (Event::Loss, "LifeAmount$ "),
        _ => return None,
    };
    let who = match (field(line, "ValidTgts$ "), field(line, "Defined$ ")) {
        (Some("Player" | "Player,Planeswalker" | "Any"), None) => Recipient::Player,
        (Some("Opponent" | "Opponent,Planeswalker"), None) => Recipient::Opponent,
        (None, Some("Player")) => Recipient::All,
        (None, Some("Player.Opponent")) => Recipient::Others,
        (None, None | Some("You")) => Recipient::Caster,
        _ => return None,
    };
    let n = field(line, amount)?.parse().ok()?;
    (1..=10)
        .contains(&n)
        .then_some(Spell { name, kind, who, n })
}

#[derive(Clone, Copy)]
enum Rider {
    OpposingDraw(i32),
    CounterReward {
        threshold: i32,
        draw: i32,
        gain: i32,
    },
}

// Some permanents have a second, mandatory trigger on a different
// player's draw or on the very counters awarded by the primary trigger.
fn rider(s: Name, primary: Name) -> Option<Rider> {
    for t in s.lines().filter(|v| *v != primary) {
        if t.starts_with("T:Mode$ Drawn | ValidPlayer$ Opponent |") {
            let tag = format!(
                "SVar:{}:DB$ LoseLife | Defined$ TriggeredPlayer | LifeAmount$ ",
                field(t, "Execute$ ")?
            );
            let n = s.lines().find_map(|l| l.strip_prefix(&tag))?.parse().ok()?;
            return Some(Rider::OpposingDraw(n));
        }
        if t.starts_with("T:Mode$ CounterAdded")
            && field(t, "ValidCard$ ") == Some("Card.Self")
            && field(t, "CounterType$ ") == Some("P1P1")
        {
            let threshold = if t.starts_with("T:Mode$ CounterAddedOnce |")
                && field(t, "ActivationLimit$ ") == Some("1")
            {
                1
            } else {
                field(t, "CounterAmount$ EQ")?.parse().ok()?
            };
            let tag = format!("SVar:{}:DB$ Draw | ", field(t, "Execute$ ")?);
            let a = s.lines().find_map(|l| l.strip_prefix(&tag))?;
            let draw = field(a, "NumCards$ ")?.parse().ok()?;
            let gain = if let Some(sub) = field(a, "SubAbility$ ") {
                let prefix = format!("SVar:{sub}:DB$ GainLife | Defined$ You | LifeAmount$ ");
                s.lines()
                    .find_map(|v| v.strip_prefix(&prefix))?
                    .parse()
                    .ok()?
            } else {
                0
            };
            return Some(Rider::CounterReward {
                threshold,
                draw,
                gain,
            });
        }
    }
    None
}

fn watch(name: Name, s: Name, t: Name) -> Option<Watch> {
    let kind = match parsed(t).next()? {
        "T:Mode$ LifeGained" => Event::Gain,
        "T:Mode$ LifeLost" => Event::Loss,
        "T:Mode$ Drawn" => Event::Draw,
        _ => return None,
    };
    if !parsed(t).skip(1).all(|v| {
        matches!(
            v,
            "PlayerTurn$ True"
                | "TriggerZones$ Battlefield"
                | "ActivationLimit$ 1"
                | "Number$ 2"
                | "FirstCardInDrawStep$ False"
        ) || ["Execute$ ", "ValidCard$ ", "ValidPlayer$ "]
            .iter()
            .any(|p| v.starts_with(p))
    }) {
        return None;
    }
    let opponent = match field(t, "ValidPlayer$ ").or_else(|| field(t, "ValidCard$ "))? {
        "You" | "Card.YouOwn" | "Card.YouCtrl" => false,
        "Opponent" | "Card.OppOwn" => true,
        _ => return None,
    };
    let prefix = format!("SVar:{}:", field(t, "Execute$ ")?);
    let a = s.lines().find_map(|v| v.strip_prefix(&prefix))?;
    let (effect, key) = match (parsed(a).next()?, field(a, "Defined$ ")) {
        ("DB$ PutCounter", Some("Self")) if field(a, "CounterType$ ") == Some("P1P1") => {
            (Effect::Counter, "CounterNum$ ")
        }
        ("DB$ Draw", Some("You") | None) => (Effect::Draw, "NumCards$ "),
        ("DB$ GainLife", Some("You") | None) => (Effect::Gain, "LifeAmount$ "),
        ("DB$ LoseLife", Some("Player.Opponent")) => (Effect::Drain, "LifeAmount$ "),
        ("DB$ DealDamage", Some("TriggeredPlayer")) => (Effect::HurtDrawer, "NumDmg$ "),
        _ => return None,
    };
    if !parsed(a)
        .skip(1)
        .all(|v| v.starts_with(key) || v.starts_with("Defined$ ") || v == "CounterType$ P1P1")
    {
        return None;
    }
    let amount = match field(a, key)? {
        "X" if s.lines().any(|v| v == "SVar:X:TriggerCount$LifeAmount") => None,
        n => Some(n.parse().ok()?),
    };
    Some(Watch {
        name,
        kind,
        opponent,
        effect,
        amount,
        rider: rider(s, t),
        second: field(t, "Number$ ").is_some(),
        once: field(t, "ActivationLimit$ ").is_some(),
        active: field(t, "PlayerTurn$ ").is_some(),
    })
}

#[derive(Clone, Copy, Default)]
struct Expected {
    delta: [i32; 4],
    drawn: [i32; 4],
    counter: [i32; 2],
    events: [i32; 2],
}
impl Case {
    fn aim(&self, seats: usize) -> usize {
        if self.aim_away {
            seats - 1
        } else {
            0
        }
    }
    fn watcher(&self, seats: usize) -> usize {
        if self.away {
            seats - 1
        } else {
            0
        }
    }

    fn predict(&self, seats: usize, count: usize) -> Expected {
        let mut x = Expected::default();
        let host = self.watcher(seats);
        let mut queue = vec![];
        for _ in 0..count {
            for seat in 0..seats {
                if match self.spell.who {
                    Recipient::Caster => seat == 0,
                    Recipient::All => true,
                    Recipient::Others => seat != 0,
                    _ => seat == self.aim(seats),
                } {
                    queue.push((seat, self.spell.kind, self.spell.n));
                }
            }
            let mut steps = 0;
            while let Some((seat, kind, n)) = queue.pop() {
                steps += 1;
                assert!(steps < 200, "unexpected model cycle");
                if kind == Event::Draw && n > 1 {
                    queue.push((seat, kind, n - 1));
                }
                match kind {
                    Event::Draw => x.drawn[seat] += 1,
                    Event::Gain => x.delta[seat] += n,
                    Event::Loss => x.delta[seat] -= n,
                }
                for (i, w) in [Some(self.watch), self.follow]
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    if let Some(Rider::OpposingDraw(n)) = w.rider {
                        if kind == Event::Draw && seat != host {
                            queue.push((seat, Event::Loss, n));
                            x.events[i] += 1;
                        }
                    }
                    if w.kind != kind
                        || w.opponent != (host != seat)
                        || w.active && host != 0
                        || w.second && x.drawn[seat] != 2
                        || w.once && x.events[i] > 0
                    {
                        continue;
                    }
                    x.events[i] += 1;
                    let amount = w.amount.unwrap_or(n);
                    match w.effect {
                        Effect::Counter => {
                            let old = x.counter[i];
                            x.counter[i] += amount;
                            if let Some(Rider::CounterReward {
                                threshold,
                                draw,
                                gain,
                            }) = w.rider
                            {
                                if old < threshold && x.counter[i] >= threshold {
                                    queue.push((host, Event::Draw, draw));
                                    if gain > 0 {
                                        queue.push((host, Event::Gain, gain));
                                    }
                                }
                            }
                        }
                        Effect::Gain => queue.push((host, Event::Gain, amount)),
                        Effect::Draw => queue.push((host, Event::Draw, amount)),
                        Effect::HurtDrawer => queue.push((seat, Event::Loss, amount)),
                        Effect::Drain => {
                            for p in 0..seats {
                                if p != host {
                                    queue.push((p, Event::Loss, amount))
                                }
                            }
                        }
                    }
                }
            }
        }
        x
    }
}

pub fn matrix() -> Vec<Case> {
    let mut spells = vec![];
    let mut watches = vec![];
    for p in practice::CARDS {
        let s = p.script;
        if s.contains("ALTERNATE") || s.contains("AlternateMode:") || p.name.contains('|') {
            continue;
        }
        if let Some(sp) = spell(p.name, s) {
            spells.push(sp);
        }
        if s.lines().any(|l| {
            l.starts_with("S:")
                || l.starts_with("R:")
                || l.starts_with("T:Mode$ SpellCast")
                || l.starts_with("T:Mode$ DamageDone")
                || l.starts_with("PT:0/0")
        }) {
            continue;
        }
        for t in s.lines().filter(|v| v.starts_with("T:Mode$ ")) {
            if let Some(w) = watch(p.name, s, t) {
                watches.push(w)
            }
        }
    }
    eprintln!(
        "trigger roles {} spells, {} watches",
        spells.len(),
        watches.len()
    );
    assert!(spells.len() > 25 && watches.len() > 25);
    let mut out = vec![];
    for (i, &spell) in spells.iter().enumerate() {
        for (j, &watch) in watches
            .iter()
            .enumerate()
            .filter(|(_, w)| w.kind == spell.kind)
        {
            for aim_away in [false, true] {
                if aim_away && !matches!(spell.who, Recipient::Player | Recipient::Opponent)
                    || !aim_away && spell.who == Recipient::Opponent
                {
                    continue;
                }
                for away in [false, true] {
                    let c = Case {
                        spell,
                        watch,
                        aim_away,
                        away,
                        follow: None,
                    };
                    let predicted = c.predict(4, 2);
                    // Keep each positive interaction as well as a rotating set
                    // of controls for the wrong player or the wrong turn.
                    if predicted.events[0] == 0 {
                        if (i + j) % 4 == 0 {
                            out.push(c)
                        }
                        continue;
                    }
                    out.push(c);
                    // Terminate each two-hop chain with a counter to avoid
                    // infinite feedback. Rotate its witness across scripts.
                    let next = match watch.effect {
                        Effect::Counter => continue,
                        Effect::Draw => Event::Draw,
                        Effect::Gain => Event::Gain,
                        Effect::Drain | Effect::HurtDrawer => Event::Loss,
                    };
                    for &follow in watches
                        .iter()
                        .cycle()
                        .skip((i * 13 + j) % watches.len())
                        .take(watches.len())
                    {
                        if follow.kind != next
                            || follow.name == watch.name
                            || follow.effect != Effect::Counter
                        {
                            continue;
                        }
                        let chain = Case {
                            follow: Some(follow),
                            ..c
                        };
                        if chain.predict(4, 2).events[1] > 0 {
                            out.push(chain);
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

impl Case {
    pub fn family(&self) -> &'static str {
        match (self.spell.kind, self.follow.is_some()) {
            (Event::Draw, false) => "trigger-draw",
            (Event::Gain, false) => "trigger-gain",
            (Event::Loss, false) => "trigger-loss",
            (Event::Draw, true) => "trigger-draw-chain",
            (Event::Gain, true) => "trigger-gain-chain",
            (Event::Loss, true) => "trigger-loss-chain",
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut k = format!(
            "{seats}|{}|{}|{}|watch={}|aim={}",
            self.family(),
            self.spell.name,
            self.watch.name,
            if self.away { "last" } else { "self" },
            if self.aim_away { "last" } else { "self" }
        );
        if let Some(w) = self.follow {
            k.push('|');
            k.push_str(w.name);
        }
        k
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let spell = self.spell;
        let names: Vec<_> = [Some(self.watch), self.follow]
            .into_iter()
            .flatten()
            .map(|w| w.name)
            .collect();
        // End a test before player elimination would invalidate the next cast.
        let repeats = if self.predict(seats, 2).delta.iter().any(|&d| d <= -20) {
            1
        } else {
            2
        };
        let hand = vec![spell.name; repeats];
        let mut players = vec![json!({"life":20,"library":vec!["Island";22]}); seats];
        players[0]["hand"] = json!(hand);
        players[self.watcher(seats)]["battlefield"] = json!(names);
        let sc:scenario::Scenario=serde_json::from_value(json!({"name":"triggers","players":players,"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
        let mut g: Game = scenario::build(db, &sc).unwrap().into();
        for color in 0..6 {
            g.players[0]
                .pool
                .add_n(Mana::new(color, None, ManaVia::Effect), 6);
        }
        let targets = if matches!(spell.who, Recipient::Player | Recipient::Opponent) {
            vec![Target::Player(g.players[self.aim(seats)].id)]
        } else {
            vec![]
        };
        for turn in 1..=repeats {
            row["cast"] = json!(turn);
            row["stage"] = json!("pick recipient");
            let a = menu_targets(&g, card(&g, spell.name), &targets, &[], row)
                .expect("missing player cast");
            row["stage"] = json!("resolve triggers");
            send(&mut g, a);
            settle(&mut g);
            let expected = self.predict(seats, turn);
            row["events"] = json!(expected.events);
            row["stage"] = json!("player state");
            for (i, p) in g.players.iter().enumerate() {
                let drawn = expected.drawn[i] as usize;
                let uncast = if i == 0 { repeats - turn } else { 0 };
                assert_eq!(p.life, 20 + expected.delta[i], "seat {i}, cast {turn}");
                assert_eq!(
                    g.cards_drawn_this_turn(p.id) as usize,
                    drawn,
                    "draws seat {i}"
                );
                assert_eq!(p.hand.len(), drawn + uncast, "hand seat {i}");
                assert_eq!(p.library.len(), 22 - drawn, "library seat {i}");
                assert_eq!(
                    p.graveyard.len(),
                    if i == 0 { turn } else { 0 },
                    "graveyard seat {i}"
                );
            }
            row["stage"] = json!("watcher counters");
            for (i, &name) in names.iter().enumerate() {
                let o = g
                    .battlefield
                    .iter()
                    .copied()
                    .find(|&o| g.obj(o).card.name == name)
                    .expect("watcher left battlefield");
                let received = g
                    .obj(o)
                    .counters
                    .get(&CounterKind::P1P1)
                    .copied()
                    .unwrap_or(0);
                assert_eq!(received as i32, expected.counter[i], "{name}, cast {turn}");
            }
        }
    }
}
