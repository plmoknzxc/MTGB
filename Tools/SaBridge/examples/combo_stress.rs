//! Cross compatible card roles found in the installed SA script catalog.
//! cargo run --release --example combo_stress [-- --key '...']
//! Use --replay-failures previous.jsonl to retest failure keys on a newer build.
//! Output is JSONL. Each key recovers a fixed board, menu path and effect
//! assertions. No listing is accepted as proof that an action can resolve.
#![allow(dead_code, unused_imports)]
#[path = "../src/arrange.rs"]
mod arrange;
#[path = "support/combo_attachments.rs"]
mod attachments;
#[path = "support/combo_cases.rs"]
mod cases;
#[path = "support/combo_combat.rs"]
mod combat;
#[path = "support/combo_effects.rs"]
mod effects;
#[path = "support/combo_hand.rs"]
mod hand;
#[path = "support/combo_land.rs"]
mod land;
#[path = "support/combo_permanent.rs"]
mod permanent;
#[path = "support/combo_resources.rs"]
mod resources;
#[path = "support/combo_stack.rs"]
mod stack;
#[path = "support/combo_triggers.rs"]
mod triggers;
#[path = "support/combo_zones.rs"]
mod zones;

#[path = "support/combo_lab.rs"]
mod combo_lab;
#[path = "support/lab_chain.rs"]
mod lab_chain;
#[path = "support/lab_stack.rs"]
mod lab_stack;
#[path = "support/lab_combat.rs"]
mod lab_combat;
#[path = "support/lab_arena.rs"]
mod lab_arena;
#[path = "support/lab_insight.rs"]
mod lab_insight;

#[path = "../src/cycling.rs"]
mod cycling;
#[cfg(test)]
#[path = "../src/four_seats.rs"]
mod four_seats;
#[path = "../src/payment.rs"]
mod payment;
#[path = "../src/practice.rs"]
mod practice;
#[path = "../src/settlement.rs"]
mod settlement;
mod wire {
    include!("../src/wire.rs");

    // Each scenario gets the same per-game state as a worker. In particular a
    // later action must see tokens and copies recorded by earlier resolutions.
    pub(super) struct Table {
        game: Game,
        memory: LibraryMemory,
        printings: practice::Printings,
    }
    impl From<Game> for Table {
        fn from(game: Game) -> Self {
            Self {
                game,
                memory: Default::default(),
                printings: Default::default(),
            }
        }
    }
    impl std::ops::Deref for Table {
        type Target = Game;
        fn deref(&self) -> &Game {
            &self.game
        }
    }
    impl std::ops::DerefMut for Table {
        fn deref_mut(&mut self) -> &mut Game {
            &mut self.game
        }
    }
    impl Table {
        pub(super) fn submit_choice(&mut self, action: Action) {
            let actor = self.game.pending().player().unwrap();
            self.memory
                .submit(&mut self.game, &mut self.printings, actor, action)
                .unwrap();
            while self.memory.reveal.is_some() {
                self.memory.acknowledge();
            }
        }
    }
}
use wire::Table as Game;

use mtg_engine::{
    mana::{Mana, ManaVia},
    scenario, Action, CardDb, Decision, ObjectId, PlayerId, Target,
};
use practice::{Answer, Selection};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    io::BufRead,
    panic::{catch_unwind, AssertUnwindSafe},
};

const A: PlayerId = PlayerId(0);

fn game(db: &mut CardDb, seats: usize, hand: &[&str], us: &[&str], them: &[&str]) -> Game {
    let mut players =
        vec![json!({"life":20,"library":["Island","Island","Island","Island"]}); seats];
    players[0]["hand"] = json!(hand);
    players[0]["battlefield"] = json!(us);
    // Use the last opponent in multiplayer to catch two-player assumptions.
    players[seats - 1]["battlefield"] = json!(them);
    let sc: scenario::Scenario = serde_json::from_value(
        json!({"name":"combo","players":players,"start":{"turn":5,"active":0,"phase":"main1"}}),
    )
    .unwrap();
    let mut g = scenario::build(db, &sc).unwrap();
    for color in 0..6 {
        g.players[0]
            .pool
            .add_n(Mana::new(color, None, ManaVia::Effect), 6);
    }
    assert_eq!(g.pending().player(), Some(A));
    g.into()
}

fn send(g: &mut Game, a: Action) {
    g.submit_choice(a);
}

fn settle(g: &mut Game) {
    for _ in 0..90 {
        assert!(g.game_over.is_none(), "unexpected game over");
        let a = match g.pending() {
            Decision::Priority { .. } if g.stack.is_empty() && g.cast_window().is_none() => return,
            Decision::Priority { .. } => Action::Pass,
            d => {
                let m = practice::menu(g, &Selection::default(), false).unwrap();
                assert!(!m.choices.is_empty(), "empty decision {:?}", m.kind);
                practice::bot(g, d.player().unwrap())
            }
        };
        send(g, a);
    }
    panic!("stack stalled");
}

fn card(g: &mtg_engine::Game, n: &str) -> ObjectId {
    *g.player(A)
        .hand
        .iter()
        .find(|&&i| g.obj(i).card.name == n)
        .expect("missing spell")
}

fn menu_cast(
    g: &mtg_engine::Game,
    id: ObjectId,
    targets: &[ObjectId],
    sacrifice: &[ObjectId],
    row: &mut Value,
) -> Option<Action> {
    let wanted: Vec<_> = targets.iter().copied().map(Target::Object).collect();
    menu_targets(g, id, &wanted, sacrifice, row)
}
fn menu_targets(
    g: &mtg_engine::Game,
    id: ObjectId,
    targets: &[Target],
    sacrifice: &[ObjectId],
    row: &mut Value,
) -> Option<Action> {
    let start = Selection::default();
    let m = practice::menu(g, &start, false).unwrap();
    let key = format!("card:{}", id.0 + 1);
    let answer = m.choices.into_iter().find(|c| c.key == key)?.answer;
    let mut path = vec![key];
    let mut budget = 1024;
    let a = select(
        g,
        id,
        targets,
        sacrifice,
        &start,
        answer,
        &mut path,
        &mut budget,
    )?;
    row["paths"].as_array_mut().unwrap().push(json!(path));
    Some(a)
}

fn select(
    g: &mtg_engine::Game,
    source: ObjectId,
    targets: &[Target],
    sac: &[ObjectId],
    s: &Selection,
    answer: Answer,
    path: &mut Vec<String>,
    budget: &mut u16,
) -> Option<Action> {
    use Answer::*;
    assert!(
        path.len() <= 18 && *budget > 0,
        "menu search exhausted {path:?}"
    );
    *budget -= 1;
    let next = match answer {
        Submit(a) => {
            let Action::Cast { card, ref choices } = a else {
                return None;
            };
            let picked: Vec<_> = choices.targets.iter().flatten().copied().collect();
            let costs: Vec<_> = choices
                .sacrifice
                .iter()
                .chain(choices.cost_picks.iter().flatten())
                .copied()
                .collect();
            if card != source || costs != sac || picked.len() != targets.len() {
                return None;
            }
            let wanted = targets;
            // One "up to two" group is unordered. Separate target groups are ordered.
            if picked != wanted
                && !(choices.targets.len() == 1
                    && wanted.len() == 2
                    && picked[0] == wanted[1]
                    && picked[1] == wanted[0])
            {
                return None;
            }
            return Some(a);
        }
        CastPath(p) => p.selection(),
        HandMenu(Some(id)) => Selection {
            hand_menu: Some(id),
            ..Default::default()
        },
        ChooseAmount(a) => Selection {
            variable: Some(a),
            ..Default::default()
        },
        AimAmount(a) => Selection {
            aiming: Some((source, false)),
            variable: Some(a),
            ..Default::default()
        },
        Pay(a) => Selection {
            payment: Some(a),
            ..Default::default()
        },
        Aim(h, alt) => Selection {
            aiming: Some((h, alt)),
            ..Default::default()
        },
        AimSecond(h, first) => Selection {
            aiming: Some((h, false)),
            first_target: Some(first),
            ..Default::default()
        },
        Toggle(id) if !s.cards.contains(&id) => {
            let mut cards = s.cards.clone();
            cards.push(id);
            Selection {
                cards,
                aiming: s.aiming,
                variable: s.variable.clone(),
                payment: s.payment.clone(),
                ..Default::default()
            }
        }
        _ => return None,
    };
    let menu = practice::menu(g, &next, false).unwrap();
    for c in menu.choices {
        if c.key == "cancel" {
            continue;
        }
        path.push(c.key);
        if let Some(a) = select(g, source, targets, sac, &next, c.answer, path, budget) {
            return Some(a);
        }
        path.pop();
    }
    None
}

fn cast(g: &mut Game, n: &str, targets: &[ObjectId], sac: &[ObjectId], row: &mut Value) {
    row["stage"] = json!(format!("menu {n}"));
    let id = card(g, n);
    let a = menu_cast(g, id, targets, sac, row).unwrap_or_else(|| {
        panic!("missing menu route for {n}, targets={targets:?}, sacrifice={sac:?}")
    });
    row["stage"] = json!(format!("submit {n}"));
    send(g, a);
    row["stage"] = json!(format!("resolve {n}"));
    settle(g);
    row["stage"] = json!(format!("verify {n}"));
    assert!(g.obj(id).moved_to.is_some());
}

fn player_spell(
    g: &mut Game,
    who: PlayerId,
    n: &str,
    targets: &[Target],
    row: &mut Value,
) -> ObjectId {
    for _ in 0..g.players.len() {
        if g.pending().player() == Some(who) {
            break;
        }
        assert!(matches!(g.pending(), Decision::Priority { .. }));
        send(g, Action::Pass);
    }
    assert_eq!(g.pending().player(), Some(who));
    let id = *g
        .player(who)
        .hand
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .unwrap();
    row["stage"] = json!(format!("menu {n}"));
    let a =
        menu_targets(g, id, targets, &[], row).unwrap_or_else(|| panic!("no menu path for {n}"));
    row["stage"] = json!(format!("submit {n}"));
    send(g, a);
    let spell = g.obj(id).moved_to.expect("did not leave hand");
    assert_eq!(g.obj(spell).zone, mtg_engine::Zone::Stack);
    assert_eq!(
        g.stack.last().unwrap().source,
        spell,
        "unexpected cast trigger"
    );
    spell
}
fn run(
    filter: Option<&BTreeSet<String>>,
    family: Option<&str>,
    mut emit: impl FnMut(Value),
) -> usize {
    let mut db = practice::catalog_db(&[]);
    let mut failed = 0;
    let mut count = 0;
    let mut seen = BTreeSet::new();
    // One shared path for every group, including replay and the integration test.
    let mut check = |key: String,
                     group: &str,
                     seats: usize,
                     verify: &mut dyn FnMut(&mut CardDb, &mut Value)| {
        if family.is_some_and(|want| want != group) {
            return;
        }
        assert!(seen.insert(key.clone()), "duplicate case: {key}");
        if filter.is_some_and(|keys| !keys.contains(&key)) {
            return;
        }
        let mut row = json!({"key":key,"family":group,"seats":seats,"stage":"setup","paths":[],"status":"pass"});
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| verify(&mut db, &mut row))) {
            row["status"] = json!("failure");
            row["error"] = json!(e
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| e.downcast_ref::<&str>().copied())
                .unwrap_or("unknown panic")
                .chars()
                .take(300)
                .collect::<String>());
            failed += 1;
        } else {
            row["stage"] = json!("checked");
        }
        count += 1;
        emit(row);
    };
    macro_rules! groups {
        ($($group:ident),+)=>{$(
            for case in $group::matrix(){
                for seats in [2,4] {
                    check(case.key(seats),case.family(),seats,&mut |db,row|case.check(db,seats,row));
                }
            }
        )+}
    }
    groups!(
        cases,
        combat,
        zones,
        resources,
        stack,
        attachments,
        triggers,
        permanent,
        effects,
        land,
        hand
    );
    if let Some(keys) = filter {
        assert_eq!(
            count,
            keys.len(),
            "unknown cases: {:?}",
            keys.difference(&seen).collect::<Vec<_>>()
        );
    } else {
        assert!(count > 0, "empty matrix");
    }
    failed
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut family = None;
    let keys = match args.as_slice() {
        [flag] if flag=="--lab-catalog" => return combo_lab::catalog(),
        [flag] if flag=="--entry-regressions" => {
            let mut db = practice::catalog_db(&[]);
            lab_arena::spawn_regression(&mut db);
            lab_arena::supplier_regression(&mut db);
            println!("Entry trigger source, suppression and mixed batches passed at 2 and 4 seats");
            return;
        }
        [flag] if flag=="--lab" => return combo_lab::run(),
        [flag] if flag=="--catalog"=>{
            let names:Vec<_>=practice::CARDS.iter().map(|p|p.name).collect();
            println!("{}",json!(names));
            return;
        }
        [flag, group] if flag=="--family"=>{family=Some(group.as_str());None},
        [] => None,
        [flag, key] if flag == "--key" => Some(BTreeSet::from([key.clone()])),
        [flag, input] if flag == "--replay-failures" => {
            let reader = std::io::BufReader::new(std::fs::File::open(input).unwrap());
            let mut wanted = BTreeSet::new();
            for line in reader.lines() {
                let row: Value = serde_json::from_str(&line.unwrap()).expect("invalid result row");
                match row["status"].as_str() {
                    Some("failure") => {
                        wanted.insert(row["key"].as_str().expect("missing key").to_owned());
                    }
                    Some("pass") => (),
                    _ => panic!("invalid status: {row}"),
                }
            }
            eprintln!("{} distinct failing cases to replay", wanted.len());
            Some(wanted)
        }
        _ => panic!("usage: combo_stress [--lab | --lab-catalog | --catalog | --family name | --key exact-key | --replay-failures results.jsonl]"),
    };
    if run(keys.as_ref(), family, |row| println!("{row}")) != 0 {
        std::process::exit(1)
    }
}

#[test]
fn combinations_both_table_sizes() {
    assert_eq!(
        run(None, None, |row| if row["status"] != "pass" {
            eprintln!("{row}")
        }),
        0
    );
}
