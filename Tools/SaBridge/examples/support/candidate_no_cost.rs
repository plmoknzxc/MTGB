//! Native-only boundaries for candidate fixtures. No admission or UI credit.
use super::*;
use mtg_engine::{Step, Target};

fn check(name: &str) {
    let mut db = practice::catalog_db(&[]);

    let spec=serde_json::from_value(json!({"name":name,"players":[
  {"hand":[name,"Reach Through Mists"],"library":vec!["Forest";30],"battlefield":["Island","Island","Island","Mountain"]},
  {"hand":["Swamp"],"library":vec!["Island";30]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(&mut db, &spec).unwrap();
    let id = g.player(A).hand[0];
    let acts = g.legal_actions_of_card(A, id);
    assert!(!acts.iter().any(|a| matches!(a, Action::Cast { .. })));
    if name == "Evermind" {
        let mut cast = Action::cast(g.player(A).hand[1], vec![]);
        if let Action::Cast { choices, .. } = &mut cast {
            choices.splice.push(id);
        }
        g.submit(A, cast).unwrap();
        for _ in 0..15 {
            if g.stack.is_empty() {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        assert!(g.stack.is_empty());
        assert_eq!(g.player(A).hand.len(), 3);
        assert!(g.player(A).hand.contains(&id));
        return;
    }
    assert_eq!(acts.len(), 1);
    assert!(matches!(acts[0],Action::Activate{source,..} if source==id));
    g.submit(A, acts[0].clone()).unwrap();
    for _ in 0..320 {
        if g.cast_window().is_some() {
            let source = g.cast_window().unwrap().card;
            assert_eq!(g.obj(source).card.name, name);
            let mut cast = g
                .legal_actions(A)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{card,..}if *card==source))
                .expect("suspended action");
            if let Action::Cast { choices, .. } = &mut cast {
                if name == "Ancestral Vision" {
                    choices.targets = vec![vec![Target::Player(A)]];
                }
            }
            assert_eq!(g.player(A).hand.len(), 4);
            assert_eq!(g.step, Step::Upkeep);
            g.submit(A, cast).unwrap();
            for _ in 0..30 {
                if g.stack.is_empty() {
                    break;
                }
                let (p, a) = scenario::default_answer(&g).unwrap();
                g.submit(p, a).unwrap();
            }
            assert!(g.stack.is_empty());
            assert_eq!(g.player(A).hand.len(), 7);
            if name == "Wheel of Fate" {
                assert_eq!(g.player(PlayerId(1)).hand.len(), 7);
            }
            return;
        }
        let (p, a) = scenario::default_answer(&g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("missing suspend cast")
}
#[test]
fn ancestral_vision_after_four_upkeeps() {
    check("Ancestral Vision");
}
#[test]
fn wheel_of_fate_refills_both_players() {
    check("Wheel of Fate");
}
#[test]
fn evermind_splices_and_remains_in_hand() {
    check("Evermind");
}
#[test]
fn sacrifice_rituals_require_real_payoffs() {
    let mut db = practice::catalog_db(&[]);
    for (name, land, payoff) in [
        ("Metamorphosis", "Forest", "Rumbling Baloth"),
        ("Burnt Offering", "Swamp", "Scathe Zombies"),
    ] {
        for worthwhile in [false, true] {
            let mut hand = vec![name];
            if worthwhile {
                hand.push(payoff);
            }
            let spec=serde_json::from_value(json!({"name":name,"players":[
 {"hand":hand,"battlefield":[land,"Rumbling Baloth"],"library":["Island"]},{"library":["Forest"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(&mut db, &spec).unwrap();
            let source = g.player(A).hand[0];
            let a = practice::bot(&g, A);
            if !worthwhile {
                assert!(matches!(a, Action::Pass));
                continue;
            }
            assert!(matches!(a,Action::Cast{card,..} if card==source));
            let next = g.player(A).hand[1];
            g.submit(A, a).unwrap();
            for _ in 0..24 {
                if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                    break;
                }
                let p = g.pending().player().unwrap();
                let action = if matches!(g.pending(), Decision::Priority { .. }) {
                    Action::Pass
                } else {
                    practice::bot(&g, p)
                };
                g.submit(p, action).unwrap();
            }
            assert!(g.stack.is_empty());
            let cast = practice::bot(&g, A);
            assert!(
                matches!(cast,Action::Cast{card,..} if card==next),
                "{name} {cast:?}"
            );
            g.submit(A, cast).unwrap();
        }
    }
}
