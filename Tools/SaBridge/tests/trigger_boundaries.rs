//! Extra negative and cleanup cases for the pinned trigger cohort.
//! Run with cargo test --release --test trigger_boundaries against the same catalog.
use mtg_engine::{Action, Decision, Game, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn step(g: &mut Game) {
    let player = g.pending().player().unwrap();
    let action = match g.pending() {
        Decision::Priority { .. } => Action::Pass,
        Decision::DeclareAttackers { .. } => Action::DeclareAttackers { attackers: vec![] },
        Decision::DeclareBlockers { .. } => Action::DeclareBlockers { blocks: vec![] },
        _ => mtg_engine::scenario::default_answer(g).unwrap().1,
    };
    g.submit(player, action).unwrap();
}
#[test]
fn absent_trigger_conditions_and_end_of_turn_cleanup() {
    let mut db = mtgb_sa::catalog_db(&[]);
    let mut total = 0;
    for line in include_str!("../trigger_cases.jsonl").lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let name = row["name"].as_str().unwrap();
        let event = row["event"].as_str().unwrap();
        if !matches!(event, "attack" | "raid" | "revolt")
            && !matches!(
                name,
                "Heartlash Cinder"
                    | "Moonshaker Cavalry"
                    | "Kor Bladewhirl"
                    | "Gurmag Rakshasa"
                    | "Erkenbrand, Lord of Westfold"
                    | "Beregond of the Guard"
            )
        {
            continue;
        }
        let mut g = mtg_engine::scenario::build(
            &mut db,
            &serde_json::from_value(row["fixture"].clone()).unwrap(),
        )
        .unwrap();
        let rival_hand = g.player(B).hand.len();
        let src = g.player(A).hand[0];
        g.submit(A, Action::cast(src, vec![])).unwrap();
        step(&mut g);
        step(&mut g);
        let id = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap();
        if matches!(event, "raid" | "revolt") {
            assert!(
                g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
                "premature trigger {name}"
            );
            assert_eq!(g.player(A).life, 30);
            assert_eq!(g.player(B).hand.len(), rival_hand);
            assert!(g.player(A).hand.is_empty());
            println!("absent condition PASS {name}");
            total += 1;
            continue;
        }
        if event == "attack" {
            for _ in 0..96 {
                if g.active == A
                    && matches!(g.pending(), Decision::DeclareAttackers { .. })
                    && g.attack_candidates().contains(&id)
                {
                    break;
                }
                step(&mut g)
            }
            let attackers = g
                .attack_candidates()
                .into_iter()
                .map(|i| (i, Target::Player(B)))
                .collect::<Vec<_>>();
            assert_eq!(attackers.len(), 3);
            g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
        }
        assert!(
            !g.stack.is_empty() || !matches!(g.pending(), Decision::Priority { .. }),
            "{name}"
        );
        let original = g
            .battlefield
            .iter()
            .copied()
            .filter(|&i| g.obj(i).controller == A && g.card_view(i).power.is_some())
            .map(|i| {
                let c = g.card_view(i);
                (
                    i,
                    c.power.unwrap(),
                    c.toughness.unwrap(),
                    c.keywords.clone(),
                )
            })
            .collect::<Vec<_>>();
        for _ in 0..96 {
            if g.active == B && g.step == Step::Main1 {
                break;
            }
            step(&mut g);
        }
        assert!(g.active == B && g.step == Step::Main1, "{name}");
        for (i, p, t, k) in original {
            let after = g.card_view(i);
            let permanent =
                if name == "Wilderland Scrounger" || (name == "Dromoka Captain" && i == id) {
                    1
                } else {
                    0
                };
            assert_eq!(
                (after.power, after.toughness),
                (Some(p + permanent), Some(t + permanent)),
                "{name} {}",
                g.obj(i).card.name
            );
            assert_eq!(after.keywords, k, "{name} {}", g.obj(i).card.name);
        }
        println!("cleanup PASS {name}");
        total += 1;
    }
    assert_eq!(total, 24);
}
