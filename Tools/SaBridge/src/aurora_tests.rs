use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
use mtg_engine::decision::Purpose;
use mtg_engine::{ObjectId, Step};
fn prepare_priority(g: &mut Game, row: &Value) {
    use mtg_engine::Target;
    let b = PlayerId(1);
    match row["setup"].as_str() {
        Some(tag @ ("response" | "shock")) => {
            let t = if tag == "shock" {
                vec![Target::Player(A)]
            } else {
                vec![]
            };
            g.submit(b, Action::cast(g.player(b).hand[0], t)).unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.stack.len(), 1);
        }
        Some("ability") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| {
                    g.obj(id).controller == b && g.obj(id).card.name == "Prodigal Sorcerer"
                })
                .unwrap();
            let action = g
                .legal_actions_of_card(b, id)
                .into_iter()
                .find(|a| {
                    matches!(a,
                Action::Activate { choices, .. } if choices.targets.iter().flatten()
                    .copied().eq([Target::Player(A)]))
                })
                .expect("opposing targeted ability");
            g.submit(b, action).unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.stack.len(), 1);
        }
        Some("combat") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Rumbling Baloth")
                .unwrap();
            for _ in 0..10 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                g.submit(g.pending().player().unwrap(), Action::Pass)
                    .unwrap();
            }
            g.submit(
                b,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(A))],
                },
            )
            .unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
        }
        None => {}
        Some(_) => panic!("unknown preflight setup"),
    }
}

#[path = "aurora_active.rs"]
mod active;
#[path = "aurora_charm.rs"]
mod charm;
#[path = "aurora_static.rs"]
mod passive;
#[path = "aurora_spell.rs"]
mod spell;
#[path = "aurora_trigger.rs"]
mod trigger;
#[test]
fn aurora_resolution() {
    let mut db = practice::catalog_db(&[]);
    let mut setup = practice::catalog_db(&[]);
    let data = include_str!("../aurora_cases.jsonl");
    super::leap_tests::run_cases(
        &mut db,
        data,
        data.lines().count(),
        "AURORA",
        "aurora_tests::aurora_resolution",
        |mut g, row, frames, replies| {
            match row["part"].as_str().unwrap() {
                "active" => active::check(g.clone(), row, &mut setup),
                "spell" => spell::check(g.clone(), row, &mut setup),
                "charm" => charm::check(g.clone(), row, &mut setup),
                "static" => passive::check(g.clone(), row, &mut setup),
                "trigger" => trigger::check(g.clone(), row, &mut setup),
                _ => panic!("unknown effect lane"),
            }
            prepare_priority(&mut g, row);
            if row["name"] == "Inevitable Betrayal" {
                let mut bot = g.clone();
                let card = bot.player(A).hand[0];
                let a = practice::bot(&bot, A);
                assert!(matches!(a, Action::Activate{source,..} if source==card));
                bot.submit(A, a).unwrap();
                assert!(!bot.player(A).hand.contains(&card));
            } else {
                super::lunar_tests::ai(g.clone());
            }
            super::wave_tests::drive(
                g,
                row,
                frames,
                replies,
                |_, row, m, _| match row["name"].as_str() {
                    Some("Ad Nauseam") => m.choices.iter().position(|c| c.key == "choice:1"),
                    Some("Stark's Ingenuity" | "Fblthp, Knows the Way") => m
                        .choices
                        .iter()
                        .position(|c| c.key == "choice:2" && c.label.contains('2')),
                    _ => None,
                },
                |s, _| {
                    assert!(s.cast_window().is_none() && s.stack.is_empty());
                },
            );
        },
    );
}
