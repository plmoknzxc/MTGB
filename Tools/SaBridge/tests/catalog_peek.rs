mod support;

use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Step, Target, Zone};
use mtgb_sa::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

#[test]
fn only_controller_sees_target_library_after_resolution() {
    let mut db = catalog_db(&[]);
    let mut tested = 0;
    for p in CARDS {
        let Some(ActivatedSpec {
            effect: Activation::Peek(n),
            sacrifices_source: sac,
            ..
        }) = p.activation
        else {
            continue;
        };
        let s=serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":[p.name,"Island","Island"],"library":["Mountain","Swamp","Forest","Plains"]},
            {"library":["Mountain","Island","Plains","Forest"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
        let game = scenario::build(&mut db, &s).unwrap();
        let src = game.battlefield[0];
        let actions = game.legal_actions_of_card(A, src);
        assert_eq!(actions.len(), 2, "{}", p.name);
        for owner in [A, B] {
            let mut g = game.clone();
            let library = g.player(owner).library.clone();
            let act=actions.iter().find(|a| matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Player(owner)]))).unwrap();
            g.submit(A, act.clone()).unwrap();
            assert_eq!(g.stack.len(), 1);
            if sac {
                assert_eq!(g.obj(g.obj(src).moved_to.unwrap()).zone, Zone::Graveyard);
            } else if p.script.contains("Cost$ T ") {
                assert!(g.obj(src).tapped);
            } else {
                assert!(g.battlefield[1..].iter().all(|&id| g.obj(id).tapped));
            }
            assert!(g.legal_actions_of_card(A, src).is_empty());
            assert!(g.known_library(A, owner).is_empty());
            pass(&mut g);
            assert!(g.known_library(A, owner).is_empty());
            pass(&mut g);
            assert_eq!(g.player(owner).library, library);
            assert_eq!(
                g.known_library(A, owner),
                library
                    .iter()
                    .rev()
                    .copied()
                    .take(n)
                    .enumerate()
                    .collect::<Vec<_>>(),
                "{}",
                p.name
            );
            assert!(g.known_library(B, owner).is_empty());
            assert!(g.player(A).hand.is_empty());
            for _ in 0..64 {
                if g.step == Step::Upkeep && g.active == B {
                    break;
                }
                let (who, answer) = scenario::default_answer(&g).unwrap();
                g.submit(who, answer).unwrap();
            }
            assert_eq!((g.step, g.active), (Step::Upkeep, B));
            assert_eq!(g.stack.len(), usize::from(sac));
            if sac {
                assert_eq!(g.stack[0].controller, A);
                assert!(g.player(A).hand.is_empty());
                let top = *g.player(A).library.last().unwrap();
                pass(&mut g);
                pass(&mut g);
                assert_eq!(g.player(A).hand.len(), 1);
                assert_eq!(g.obj(g.player(A).hand[0]).moved_from, Some(top));
                for _ in 0..64 {
                    if g.step == Step::Upkeep && g.active == A {
                        break;
                    }
                    let (who, answer) = scenario::default_answer(&g).unwrap();
                    g.submit(who, answer).unwrap();
                }
                assert_eq!((g.step, g.active), (Step::Upkeep, A));
                assert!(g.stack.is_empty());
            }
        }
        support::record(p.name);
        tested += 1;
    }
    assert_eq!(tested, 3);
}
