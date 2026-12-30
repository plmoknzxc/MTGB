//! Play a chain from the bridge menu. The reference model below only uses
//! printed values and the order of casts, never the engine's legal actions.
use super::*;
use mtg_engine::card::Keyword;

fn printed(name: &str, field: &str) -> &'static str {
    practice::printing(name)
        .face_script(false)
        .lines()
        .find_map(|l| l.strip_prefix(field))
        .expect("missing printed field")
}

fn counter(name: &str) -> bool {
    matches!(name, "Counterspell" | "Negate" | "Cancel" | "Dissipate")
}

fn stats(name: &str) -> (i32, i32) {
    let (p, t) = printed(name, "PT:").split_once('/').unwrap();
    (p.parse().unwrap(), t.parse().unwrap())
}

#[derive(Default)]
struct Body {
    dp: i32,
    dt: i32,
    counters: i32,
    damage: i32,
    hexproof: bool,
    indestructible: bool,
    moved: Option<&'static str>,
    life_gained: i32,
}

impl Body {
    fn apply(&mut self, spell: &str, own: bool, toughness: i32) {
        // All non-counter targets were chosen before the first resolution.
        // Returning to the battlefield does not restore that object identity.
        if self.moved.is_some() || (self.hexproof && !own) {
            return;
        }
        match spell {
            "Cloudshift" | "Flicker of Fate" => self.moved = Some("returned"),
            "Unsummon" | "Drown in Shapelessness" => self.moved = Some("hand"),
            "Snakeskin Veil" => {
                self.counters += 1;
                self.hexproof = true;
            }
            "Tamiyo's Safekeeping" => {
                self.indestructible = true;
                self.hexproof = true;
                self.life_gained += 2;
            }
            "Adamant Will" => {
                self.dp += 2;
                self.dt += 2;
                self.indestructible = true;
            }
            "Dive Down" => {
                self.dt += 3;
                self.hexproof = true;
            }
            "Blossoming Defense" | "Ranger's Guile" => {
                let amount = if spell == "Ranger's Guile" { 1 } else { 2 };
                self.dp += amount;
                self.dt += amount;
                self.hexproof = true;
            }
            _ => {
                let oracle = printed(spell, "Oracle:");
                if let Some(pump) = oracle.strip_prefix("Target creature gets ") {
                    let (p, t) = pump
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .split_once('/')
                        .unwrap();
                    self.dp += p.parse::<i32>().unwrap();
                    self.dt += t.parse::<i32>().unwrap();
                } else if oracle == "Destroy target creature." {
                    if !self.indestructible {
                        self.moved = Some("graveyard");
                    }
                } else {
                    let amount = oracle.rsplit_once(" deals ").expect("not a burn spell").1;
                    self.damage += amount
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .parse::<i32>()
                        .unwrap();
                }
            }
        }
        let hp = toughness + self.dt + self.counters;
        if hp <= 0 || (self.damage >= hp && !self.indestructible) {
            self.moved = Some("graveyard");
        }
    }

    fn snapshot(&self, base: (i32, i32)) -> Value {
        match self.moved {
            Some("returned") => json!(["returned", base.0, base.1, 0, false, false]),
            Some(zone) => json!([zone]),
            None => json!([
                "original",
                base.0 + self.dp + self.counters,
                base.1 + self.dt + self.counters,
                self.damage,
                self.hexproof,
                self.indestructible
            ]),
        }
    }
}

fn actual_body(g: &Game, id: ObjectId, owner: PlayerId) -> Value {
    let mut now = id;
    for _ in 0..2 {
        if let Some(next) = g.obj(now).moved_to {
            now = next;
        }
    }
    assert_eq!(g.obj(now).owner, owner);
    let player = g.player(owner);
    if player.hand.contains(&now) {
        assert!(g.battlefield.is_empty());
        return json!(["hand"]);
    }
    if player.graveyard.contains(&now) {
        assert!(g.battlefield.is_empty());
        return json!(["graveyard"]);
    }
    assert_eq!(g.battlefield.as_slice(), &[now]);
    assert_eq!(g.obj(now).controller, owner);
    let view = g.card_view(now);
    json!([
        if now == id { "original" } else { "returned" },
        view.power,
        view.toughness,
        g.obj(now).damage,
        view.keywords.contains(&Keyword::Hexproof),
        view.keywords.contains(&Keyword::Indestructible)
    ])
}

// Use the last seat as defender. With four players, extra responses come
// from both intervening seats before returning to the original caster.
fn caster(i: usize, seats: usize) -> PlayerId {
    PlayerId(match i % seats {
        0 => 0,
        1 => (seats - 1) as u8,
        n => (n - 1) as u8,
    })
}

pub(super) fn check(
    db: &mut CardDb,
    seats: usize,
    spec: &Value,
    row: &mut Value,
) -> (Value, Value) {
    let cards = spec["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 3);
    let host = cards[0].as_str().unwrap();
    let base = stats(host);
    let spells: Vec<_> = cards[1..]
        .iter()
        .chain(spec["extras"].as_array().unwrap())
        .map(|v| v.as_str().unwrap())
        .collect();
    let defender = caster(1, seats);
    let mut players =
        vec![json!({"life":20,"hand":[],"library":["Island","Island","Island"]}); seats];
    players[defender.0 as usize]["battlefield"] = json!([host]);
    for (i, name) in spells.iter().enumerate() {
        players[caster(i, seats).0 as usize]["hand"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
    }
    let sc: scenario::Scenario =
        serde_json::from_value(json!({"name":"response-chain","players":players,
        "start":{"active":0,"turn":5,"phase":"main1"}}))
        .unwrap();
    let mut g: Game = scenario::build(db, &sc).unwrap().into();
    for p in &mut g.players {
        for color in 0..6 {
            p.pool.add_n(Mana::new(color, None, ManaVia::Effect), 12);
        }
    }
    let original = g.battlefield[0];
    let mut live = Vec::new();
    for (i, &name) in spells.iter().enumerate() {
        let target = if counter(name) { live[i - 1] } else { original };
        let who = caster(i, seats);
        let source = player_spell(&mut g, who, name, &[Target::Object(target)], row);
        assert_eq!(g.stack.len(), i + 1);
        assert_eq!(g.stack[i].controller, who);
        assert_eq!(
            g.stack[i]
                .targets
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>(),
            [Target::Object(target)]
        );
        live.push(source);
    }
    assert!(g.players.iter().all(|p| p.hand.is_empty()));
    let mut body = Body::default();
    let mut size = live.len();
    let mut expected = Vec::new();
    let mut actual = Vec::new();
    let mut exile = vec![false; size];
    while size > 0 {
        let i = size - 1;
        let name = spells[i];
        row["stage"] = json!(format!("resolve {name}"));
        if counter(name) {
            exile[i - 1] = name == "Dissipate";
            size -= 2;
        } else {
            body.apply(name, caster(i, seats) == defender, base.1);
            size -= 1;
        }
        for _ in 0..seats {
            assert!(matches!(g.pending(), Decision::Priority { .. }));
            send(&mut g, Action::Pass);
        }
        assert_eq!(g.stack.len(), size, "unexpected stack depth after {name}");
        for (idx, &id) in live.iter().enumerate() {
            if idx < size {
                assert_eq!(g.stack[idx].source, id);
                continue;
            }
            let after = g.obj(id).moved_to.expect("resolved spell still on stack");
            let owner = caster(idx, seats);
            assert_eq!(g.obj(after).owner, owner);
            let zone = if exile[idx] {
                &g.player(owner).exile
            } else {
                &g.player(owner).graveyard
            };
            assert!(zone.contains(&after), "wrong zone for {}", spells[idx]);
        }
        let mut life = vec![20; seats];
        life[defender.0 as usize] += body.life_gained;
        expected.push(json!([name, body.snapshot(base), life]));
        actual.push(json!([
            name,
            actual_body(&g, original, defender),
            g.players.iter().map(|p| p.life).collect::<Vec<_>>()
        ]));
    }
    row["stage"] = json!("end of turn");
    let turn = g.turn;
    for _ in 0..90 {
        if g.turn != turn {
            break;
        }
        let answer = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } => Action::DeclareAttackers { attackers: vec![] },
            d => panic!("unexpected cleanup decision: {d:?}"),
        };
        send(&mut g, answer);
    }
    assert_ne!(g.turn, turn);
    let clean = Body {
        counters: body.counters,
        moved: body.moved,
        ..Body::default()
    };
    expected.push(json!(["cleanup", clean.snapshot(base)]));
    actual.push(json!(["cleanup", actual_body(&g, original, defender)]));
    row["stage"] = json!("stack trajectory");
    (json!(expected), json!(actual))
}
