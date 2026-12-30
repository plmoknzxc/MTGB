//! Block permissions for conditional attackers, equipment and Auras in batch 200.
use super::*;
use mtg_engine::{Decision, Step};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn board(db: &mut CardDb, mut own: Vec<&str>, enemy: &[&str], hand: &[&str]) -> Game {
    for land in ["Mountain", "Plains", "Forest", "Island", "Swamp"] {
        own.extend([land; 3]);
    }
    let state = json!({"name":"conditional blockers","players":[
        {"battlefield":own,"hand":hand,"library":vec!["Island";12]},
        {"battlefield":enemy,"library":vec!["Forest";12]}],
        "start":{"active":0,"turn":4,"phase":"main1"}});
    scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap()
}
fn advance(g: &mut Game, test: impl Fn(&Game) -> bool) {
    for _ in 0..90 {
        if test(g) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("no expected decision {:?}", g.pending())
}
fn settle(g: &mut Game) {
    advance(g, |s| {
        s.stack.is_empty() && matches!(s.pending(),Decision::Priority{player}if player==A)
    });
}
fn cast(g: &mut Game, name: &str, targets: Vec<Target>) {
    let card = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap();
    g.submit(A, Action::cast(card, targets)).unwrap();
    settle(g)
}
fn block(g: &Game, blocker: &str, attacker: &str, allow: bool) {
    let (b, a) = (id(g, blocker), id(g, attacker));
    assert_ne!(g.obj(b).controller, g.obj(a).controller);
    assert_eq!(
        !g.cant_block(b) && g.can_block(b, a),
        allow,
        "{blocker} blocking {attacker}"
    )
}
fn declare(g: &mut Game, name: &str) {
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let attackers = vec![
        (id(g, name), Target::Player(B)),
        (id(g, "Small"), Target::Player(B)),
    ];
    g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
}
fn attempt(g: &Game, blocker: &str, attacker: &str, allowed: bool) {
    let blocks = vec![(id(g, blocker), id(g, attacker))];
    assert_eq!(
        g.clone()
            .submit(B, Action::DeclareBlockers { blocks })
            .is_ok(),
        allowed,
        "{blocker} vs {attacker}"
    );
}

pub(super) fn verify(db: &mut CardDb, n: &str) -> bool {
    match n {
        "Brotherhood Regalia"
        | "Hedgewitch's Mask"
        | "Hot Soup"
        | "Saddle of the Cavalier"
        | "Silver Shroud Costume" => {
            let mut g = board(db, vec![n, "Small", "Medium"], &["Large", "Huge"], &[]);
            let gear = id(&g, n);
            for (host, other) in [("Small", "Medium"), ("Medium", "Small")] {
                let obj = id(&g, host);
                let a=g.legal_actions_of_card(A,gear).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==[vec![Target::Object(obj)]])).unwrap();
                g.submit(A, a).unwrap();
                settle(&mut g);
                assert_eq!(g.obj(gear).attached_to, Some(obj));
                block(&g, "Large", host, n == "Hedgewitch's Mask");
                block(&g, "Huge", host, n == "Saddle of the Cavalier");
                block(&g, "Large", other, true);
                block(&g, "Huge", other, true);
                block(&g, host, "Large", true);
            }
            declare(&mut g, "Medium");
            attempt(&g, "Large", "Medium", n == "Hedgewitch's Mask");
            attempt(&g, "Huge", "Medium", n == "Saddle of the Cavalier");
            attempt(&g, "Huge", "Small", true);
        }
        "Cloak of Invisibility" | "Infiltrator's Magemark" => {
            let mut g = board(
                db,
                vec!["Small", "Medium"],
                &["Brick", "Guard", "Large"],
                &[n],
            );
            let c = id(&g, "Small");
            cast(&mut g, n, vec![Target::Object(c)]);
            block(&g, "Brick", "Small", n == "Cloak of Invisibility");
            block(&g, "Guard", "Small", n == "Infiltrator's Magemark");
            block(&g, "Large", "Small", false);
            block(&g, "Large", "Medium", true);
            block(&g, "Small", "Large", true);
        }
        "Ironclaw Curse" | "Spectral Grasp" => {
            let mut g = board(
                db,
                vec!["Medium", "Large", "Huge"],
                &["Brick", "Small"],
                &[n],
            );
            let c = id(&g, "Brick");
            block(&g, "Brick", "Large", true);
            cast(&mut g, n, vec![Target::Object(c)]);
            let curse = n == "Ironclaw Curse";
            assert_eq!(g.card_view(c).toughness, Some(if curse { 3 } else { 4 }));
            block(&g, "Brick", "Medium", curse);
            for attacker in ["Large", "Huge"] {
                block(&g, "Brick", attacker, false);
                block(&g, "Small", attacker, true);
                block(&g, attacker, "Brick", true);
            }
            if curse {
                g.dev(mtg_engine::DevOp::Counters {
                    card: c,
                    kind: mtg_engine::card::CounterKind::P1P1,
                    delta: 1,
                })
                .unwrap();
                block(&g, "Brick", "Large", true);
                block(&g, "Brick", "Huge", false)
            }
        }
        "Ayesha Tanaka, Armorer" | "Tanglewalker" => {
            for enabled in [false, true] {
                let walker = n == "Tanglewalker";
                let mut enemy = vec!["Medium", "Metal", "Metal"];
                if enabled {
                    enemy.push(if walker {
                        "Seat of the Synod"
                    } else {
                        "Memnite"
                    })
                }
                let mut g = board(
                    db,
                    vec![n, "Small", "Metal", "Metal", "Seat of the Synod"],
                    &enemy,
                    &[],
                );
                if enabled && walker {
                    advance(&mut g, |s| {
                        matches!(s.pending(), Decision::DeclareAttackers { .. })
                    });
                    let attackers = vec![
                        (id(&g, n), Target::Player(B)),
                        (id(&g, "Small"), Target::Player(B)),
                    ];
                    let total = attackers
                        .iter()
                        .map(|(id, _)| g.card_view(*id).power.unwrap())
                        .sum::<i32>();
                    g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
                    block(&g, "Medium", n, false);
                    block(&g, "Medium", "Small", false);
                    // No legal blocker exists, so the declaration step is skipped.
                    advance(&mut g, |s| {
                        s.step == Step::Main2
                            || matches!(s.pending(), Decision::DeclareBlockers { .. })
                    });
                    assert_eq!(g.step, Step::Main2);
                    assert_eq!(g.player(B).life, 20 - total);
                    continue;
                }
                declare(&mut g, n);
                for attacker in [n, "Small"] {
                    let allowed = !(enabled && (attacker == n || walker));
                    block(&g, "Medium", attacker, allowed);
                    attempt(&g, "Medium", attacker, allowed);
                }
            }
        }
        "Midnight Pathlighter" => {
            let g = board(
                db,
                vec![n, "Small"],
                &["Medium", "Isamaru, Hound of Konda"],
                &[],
            );
            for attacker in [n, "Small"] {
                block(&g, "Medium", attacker, false);
                block(&g, "Isamaru, Hound of Konda", attacker, true);
            }
            block(&g, n, "Medium", true);
        }
        "Geordi La Forge, Innovator" | "Jace's Sentinel" => {
            let helper = if n == "Jace's Sentinel" {
                "Test Jace"
            } else {
                "Test Spacecraft"
            };
            for ours in [false, true] {
                let mut own = vec![n, "Small"];
                let mut enemy = vec!["Medium"];
                if ours {
                    own.push(helper)
                } else {
                    enemy.push(helper)
                }
                let g = board(db, own, &enemy, &[]);
                block(&g, "Medium", n, !ours);
                block(&g, "Medium", "Small", true);
                block(&g, n, "Medium", true);
            }
        }
        "Glinting Creeper" => {
            let mut g = board(db, vec!["Small"], &["Medium", "Large"], &[n]);
            cast(&mut g, n, vec![]);
            assert!(g.card_view(id(&g, n)).power.unwrap() >= 2);
            block(&g, "Medium", n, false);
            block(&g, "Large", n, true);
            block(&g, n, "Medium", true);
            block(&g, "Medium", "Small", true);
        }
        "Haunting Figment" | "Illvoi Infiltrator" | "Nimble Brigand" => {
            let mut g = board(db, vec![n, "Small"], &["Medium"], &["Memnite", "Shock"]);
            block(&g, "Medium", n, true);
            cast(&mut g, "Memnite", vec![]);
            block(&g, "Medium", n, true);
            cast(&mut g, "Shock", vec![Target::Player(B)]);
            block(&g, "Medium", n, false);
            block(&g, "Medium", "Small", true);
            block(&g, n, "Medium", true);
            advance(&mut g, |s| s.active == B && s.step == Step::Main1);
            block(&g, "Medium", n, true);
        }
        "Cynical Loner" | "Duskwatch Hunter" => {
            let mut g = board(
                db,
                vec![n, "Small"],
                &["Medium", "Glimmer test", "Soldier test"],
                &[],
            );
            let c = id(&g, "Soldier test");
            std::sync::Arc::make_mut(&mut g.objects[c.0 as usize]).token = true;
            g.refresh();
            block(&g, "Glimmer test", n, n != "Cynical Loner");
            block(&g, "Soldier test", n, n != "Duskwatch Hunter");
            block(&g, "Medium", n, true);
            block(&g, n, "Medium", true);
            block(&g, "Glimmer test", "Small", true);
            block(&g, "Soldier test", "Small", true);
        }
        "Azure Fleet Admiral" => {
            let mut g = board(db, vec!["Small"], &["Medium"], &[n]);
            cast(&mut g, n, vec![]);
            assert_eq!(g.monarch(), Some(A));
            block(&g, "Medium", n, true);
            advance(&mut g, |s| {
                s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                B,
                Action::DeclareAttackers {
                    attackers: vec![(id(&g, "Medium"), Target::Player(A))],
                },
            )
            .unwrap();
            advance(&mut g, |s| s.active == A && s.step == Step::Main1);
            assert_eq!(g.monarch(), Some(B));
            block(&g, "Medium", n, false);
            block(&g, "Medium", "Small", true);
            block(&g, n, "Medium", true);
        }
        _ => return false,
    }
    true
}
