//! Independent simultaneous-combat model. Inputs describe creatures, never a
//! proposed assignment from the engine. One intended blocker per lane. In a
//! duel, a blocker also has to be offered every legal cross-lane alternative.
use super::*;
use mtg_engine::Step;

const LIFE: i32 = 60; // Four unblocked 7-power double strikers still leave a main phase.

struct Body {
    seat: usize,
    script: &'static str,
    power: i32,
    toughness: i32,
    damage: i32,
    dead: bool,
}

impl Body {
    fn new(name: &str, seat: usize) -> Self {
        let script = practice::printing(name).face_script(false);
        let (power, toughness) = script
            .lines()
            .find_map(|l| l.strip_prefix("PT:"))
            .unwrap()
            .split_once('/')
            .unwrap();
        Self {
            seat,
            script,
            power: power.parse().unwrap(),
            toughness: toughness.parse().unwrap(),
            damage: 0,
            dead: false,
        }
    }

    fn has(&self, k: &str) -> bool {
        self.script.lines().any(|l| l.strip_prefix("K:") == Some(k))
    }

    fn blocks(&self, attacker: &Self) -> bool {
        self.has("Shadow") == attacker.has("Shadow")
            && (!attacker.has("Flying") || self.has("Flying") || self.has("Reach"))
            && (!attacker.has("Horsemanship") || self.has("Horsemanship"))
            && (!attacker.has("Skulk") || self.power <= attacker.power)
    }

    fn strike(&self, first: bool) -> i32 {
        if !self.dead && (self.has("Double Strike") || self.has("First Strike") == first) {
            self.power.max(0)
        } else {
            0
        }
    }

    fn take(&mut self, amount: i32, wither: bool, touch: bool) {
        if amount <= 0 {
            return;
        }
        if wither {
            self.power -= amount;
            self.toughness -= amount;
        } else {
            self.damage += amount;
        }
        self.dead = self.toughness <= 0
            || (!self.has("Indestructible") && (touch || self.toughness <= self.damage));
    }

    fn outcome(&self) -> Value {
        if self.dead {
            return json!("graveyard");
        }
        json!([
            self.power,
            self.toughness,
            self.damage,
            self.seat == 0 && !self.has("Vigilance")
        ])
    }
}

// Resolve each pair separately: no triggers or other creatures modify these
// stats, and starting totals exceed maximum possible damage in the entire turn.
fn fight(life: &mut [i32], defender: usize, pair: &mut [Body]) {
    let (attacker, rest) = pair.split_first_mut().unwrap();
    let blocked = rest.first().is_some_and(|b| b.blocks(attacker));
    for first in [true, false] {
        if attacker.dead {
            break;
        }
        let outgoing = attacker.strike(first);
        let mut hit = outgoing;
        if blocked {
            let blocker = &mut rest[0];
            let incoming = blocker.strike(first);
            let mut assigned = 0;
            if !blocker.dead {
                let mut lethal = (blocker.toughness - blocker.damage).max(0);
                if attacker.has("Deathtouch") {
                    lethal = lethal.min(1);
                }
                assigned = if attacker.has("Trample") {
                    outgoing.min(lethal)
                } else {
                    outgoing
                };
                blocker.take(assigned, attacker.has("Wither"), attacker.has("Deathtouch"));
                attacker.take(incoming, blocker.has("Wither"), blocker.has("Deathtouch"));
                if blocker.has("Lifelink") {
                    life[defender] += incoming;
                }
            }
            // A killed blocker no longer receives damage on the second strike.
            hit = if attacker.has("Trample") {
                outgoing - assigned
            } else {
                0
            };
            if attacker.has("Lifelink") {
                life[0] += assigned;
            }
        }
        if attacker.has("Lifelink") {
            life[0] += hit;
        }
        life[defender] -= hit;
    }
}

fn choose(g: &Game, sel: &Selection, key: &str, row: &mut Value) -> Answer {
    let menu = practice::menu(g, sel, false).unwrap();
    let option = menu
        .choices
        .into_iter()
        .find(|c| c.key == key)
        .unwrap_or_else(|| panic!("missing combat choice {key}"));
    row["paths"].as_array_mut().unwrap().push(json!([key]));
    option.answer
}

fn confirm(g: &mut Game, sel: &Selection, key: &str, row: &mut Value) {
    let Answer::Submit(action) = choose(g, sel, key, row) else {
        panic!("combat choice did not submit")
    };
    send(g, action);
}

pub(super) fn check(
    db: &mut CardDb,
    seats: usize,
    spec: &Value,
    row: &mut Value,
) -> (Value, Value) {
    row["stage"] = json!("combat setup");
    let names: Vec<_> = spec["cards"]
        .as_array()
        .unwrap()
        .iter()
        .chain(spec["extras"].as_array().unwrap())
        .map(|s| s.as_str().unwrap())
        .collect();
    assert!((2..=8).contains(&names.len()));
    let defending = |lane: usize| seats - 1 - (lane % (seats - 1));
    let mut fields = vec![Vec::new(); seats];
    let mut bodies = Vec::new();
    for (i, &name) in names.iter().enumerate() {
        let seat = if i % 2 == 0 { 0 } else { defending(i / 2) };
        fields[seat].push(name);
        bodies.push(Body::new(name, seat));
    }
    let players = fields
        .iter()
        .map(|field| {
            json!({
                "life": LIFE, "battlefield":field, "library":["Forest","Island","Plains"]
            })
        })
        .collect::<Vec<_>>();
    let setup = serde_json::from_value(json!({"name":"lab-combat", "players":players,
        "start":{"turn":5, "active":0, "phase":"main1"}}))
    .unwrap();
    let mut g: Game = scenario::build(db, &setup).unwrap().into();
    let ids: Vec<_> = names
        .iter()
        .zip(&bodies)
        .map(|(&name, body)| {
            *g.battlefield
                .iter()
                .find(|&&id| {
                    g.obj(id).controller.0 as usize == body.seat && g.obj(id).card.name == name
                })
                .unwrap()
        })
        .collect();
    let mut attacked = false;
    let mut defended = BTreeSet::new();
    let mut expected_blocks = BTreeSet::new();
    for i in (1..ids.len()).step_by(2) {
        for j in (0..ids.len()).step_by(2) {
            if bodies[i].seat == defending(j / 2) && bodies[i].blocks(&bodies[j]) {
                expected_blocks.insert((i, j));
            }
        }
    }
    let mut actual_blocks = BTreeSet::new();
    for _ in 0..128 {
        if g.step == Step::Main2 {
            break;
        }
        match g.pending() {
            Decision::Priority { .. } => send(&mut g, Action::Pass),
            Decision::DeclareAttackers { player, .. } => {
                row["stage"] = json!("combat attack menu");
                assert!(!attacked && player == A);
                attacked = true;
                let mut sel = Selection::default();
                for i in (0..ids.len()).step_by(2) {
                    let to = defending(i / 2);
                    let key = format!("attack:{}:player:{}", ids[i].0 + 1, to + 1);
                    let Answer::Attacker(id, Some(Target::Player(p))) = choose(&g, &sel, &key, row)
                    else {
                        panic!("attack option not routed")
                    };
                    assert_eq!((id, p.0 as usize), (ids[i], to));
                    sel.attackers.push((id, Target::Player(p)));
                }
                confirm(&mut g, &sel, "ok", row);
            }
            Decision::DeclareBlockers { player, .. } => {
                row["stage"] = json!("combat block menu");
                let owner = player.0 as usize;
                assert!(owner != 0 && defended.insert(owner));
                let mut sel = Selection::default();
                let initial = practice::menu(&g, &sel, false).unwrap();
                for ch in initial.choices {
                    if let Answer::Block(id, attacker) = ch.answer {
                        let i = ids
                            .iter()
                            .position(|&c| c == id)
                            .expect("unrelated blocker");
                        let j = ids
                            .iter()
                            .position(|&c| c == attacker)
                            .expect("unrelated attacker");
                        assert_eq!(bodies[i].seat, owner);
                        assert!(actual_blocks.insert((i, j)));
                    }
                }
                for i in (1..ids.len()).step_by(2) {
                    if bodies[i].seat == owner && expected_blocks.contains(&(i, i - 1)) {
                        let key = format!("block:{}:{}", ids[i].0 + 1, ids[i - 1].0 + 1);
                        let Answer::Block(id, attacker) = choose(&g, &sel, &key, row) else {
                            panic!("block option not routed")
                        };
                        assert_eq!((id, attacker), (ids[i], ids[i - 1]));
                        sel.blocks.push((id, attacker));
                    }
                }
                confirm(&mut g, &sel, "ok", row);
            }
            Decision::Allocate { player, .. } => {
                row["stage"] = json!("combat allocation");
                assert_eq!(player, A);
                confirm(&mut g, &Selection::default(), "confirm-amount", row);
            }
            other => panic!("unexpected combat decision {other:?}"),
        }
    }
    row["stage"] = json!("combat outcome");
    assert!(attacked && g.step == Step::Main2);
    let mut life = vec![LIFE; seats];
    for (lane, pair) in bodies.chunks_mut(2).enumerate() {
        fight(&mut life, defending(lane), pair);
    }
    let expected = json!({"life":life, "blocks":expected_blocks,
        "objects":bodies.iter().map(Body::outcome).collect::<Vec<_>>()});
    let actual_life: Vec<_> = g.players.iter().map(|p| p.life).collect();
    let actual_objects = ids
        .iter()
        .zip(&bodies)
        .map(|(&id, body)| {
            if !g.battlefield.contains(&id) {
                let next = g.obj(id).moved_to.expect("missing combatant");
                assert!(g.players[body.seat].graveyard.contains(&next));
                return json!("graveyard");
            }
            let view = g.card_view(id);
            assert_eq!(g.obj(id).controller.0 as usize, body.seat);
            json!([
                view.power,
                view.toughness,
                g.obj(id).damage,
                g.obj(id).tapped
            ])
        })
        .collect::<Vec<_>>();
    (
        expected,
        json!({"life":actual_life, "blocks":actual_blocks, "objects":actual_objects}),
    )
}
