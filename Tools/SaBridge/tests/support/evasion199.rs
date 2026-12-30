//! Batch 199. Each restriction is checked in both directions with and without
//! its enabling player, subtype, or spell history.
use super::*;
use mtg_engine::Decision;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn board(db: &mut CardDb, mut own: Vec<&str>, other: &[&str], hand: &[&str]) -> Game {
    own.extend(["Island"; 6]);
    own.push("Plains");
    let fixture = json!({"name":"blocking 199","players":[
 {"battlefield":own,"hand":hand,"library":["Island","Plains","Forest","Swamp"]},
 {"battlefield":other,"library":["Forest","Swamp"]}],
 "start":{"active":0,"phase":"main1","turn":3}});
    scenario::build(db, &serde_json::from_value(fixture).unwrap()).unwrap()
}
fn cast(g: &mut Game, name: &str, target: Option<ObjectId>) {
    let card = *g
        .player(A)
        .hand
        .iter()
        .find(|&&u| g.obj(u).card.name == name)
        .expect(name);
    g.submit(
        A,
        Action::cast(card, target.into_iter().map(Target::Object).collect()),
    )
    .unwrap();
    for who in [A, B] {
        g.submit(who, Action::Pass).unwrap();
    }
    assert!(g.stack.is_empty())
}
fn attack(g: &mut Game, n: &str) {
    while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    let src = id(g, n);
    let mut attackers = vec![(src, Target::Player(B))];
    if n == "Graxiplon" {
        // A legal second attacker keeps the blocker decision open below the threshold.
        attackers.push((id(g, "Large"), Target::Player(B)));
    }
    g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
}
fn declaration(g: &Game, attacker: &str, blocker: &str, legal: bool) {
    let mut copy = g.clone();
    if !matches!(copy.pending(), Decision::DeclareBlockers { .. })
        && copy.step == mtg_engine::Step::Main1
    {
        attack(&mut copy, attacker);
    }
    for _ in 0..12 {
        if matches!(copy.pending(), Decision::DeclareBlockers { .. }) {
            let blocks = vec![(id(&copy, blocker), id(&copy, attacker))];
            let result = copy.submit(B, Action::DeclareBlockers { blocks });
            assert_eq!(result.is_ok(), legal, "{blocker} blocking {attacker}");
            return;
        }
        let (who, action) = scenario::default_answer(&copy).unwrap();
        copy.submit(who, action).unwrap();
    }
    panic!("no blocker declaration for {attacker}");
}
fn sample(db: &mut CardDb, n: &str, types: &str) {
    db.add_custom_card(&format!("Name:{n}\nManaCost:2\nTypes:{types}\nPT:2/2"));
}
fn allowed(g: &Game, blocker: &str, attacker: &str, expected: bool) {
    let b = id(g, blocker);
    let a = id(g, attacker);
    assert_ne!(g.obj(b).controller, g.obj(a).controller);
    assert_eq!(
        !g.cant_block(b) && g.can_block(b, a),
        expected,
        "{blocker} blocking {attacker}"
    );
}
pub(super) fn verify(db: &mut CardDb, n: &str) {
    match n {
        "Graxiplon" => {
            sample(db, "Human Wizard", "Creature Human Wizard");
            sample(db, "Human Knight", "Creature Human Knight");
            // Two Humans and an unrelated Bear do not meet the threshold.
            for three in [false, true] {
                let mut g = board(
                    db,
                    vec![n, "Large"],
                    &[
                        "Small",
                        "Human Wizard",
                        if three { "Human Knight" } else { "White" },
                        "Medium",
                    ],
                    &[],
                );
                attack(&mut g, n);
                for defender in ["Small", "Human Wizard", "Medium"] {
                    allowed(&g, defender, n, three);
                    allowed(&g, defender, "Large", true);
                }
                declaration(&g, n, "Medium", three);
            }
        }
        "Shifting Sliver" | "Serpent of Yawning Depths" => {
            let global = n == "Shifting Sliver";
            for what in if global {
                vec!["Sliver"]
            } else {
                vec!["Kraken", "Leviathan", "Octopus", "Serpent"]
            } {
                sample(db, "Own kin", &format!("Creature {what}"));
                sample(db, "Their kin", &format!("Creature {what}"));
                let mut g = board(
                    db,
                    vec![n, "Large", "Own kin"],
                    &["Medium", "Their kin"],
                    &["Boomerang"],
                );
                for attacker in [n, "Own kin"] {
                    allowed(&g, "Their kin", attacker, true);
                    allowed(&g, "Medium", attacker, false)
                }
                allowed(&g, "Medium", "Large", true);
                allowed(&g, "Large", "Their kin", !global);
                allowed(&g, "Own kin", "Their kin", true);
                let src = id(&g, n);
                cast(&mut g, "Boomerang", Some(src));
                assert!(!g.battlefield.contains(&src));
                allowed(&g, "Medium", "Own kin", true);
                allowed(&g, "Large", "Their kin", true)
            }
        }
        "Howlpack Wolf" => {
            sample(db, "Trial Wolf", "Creature Wolf");
            sample(db, "Trial Werewolf", "Creature Werewolf");
            for kin in ["Trial Wolf", "Trial Werewolf"] {
                let mut g = board(
                    db,
                    vec![n, kin, "Large"],
                    &["Medium", "Trial Werewolf"],
                    &["Boomerang"],
                );
                let host = *g
                    .battlefield
                    .iter()
                    .find(|&&c| g.obj(c).controller == A && g.obj(c).card.name == kin)
                    .unwrap();
                allowed(&g, n, "Medium", true);
                cast(&mut g, "Boomerang", Some(host));
                assert!(!g.battlefield.contains(&host));
                allowed(&g, n, "Medium", false);
                allowed(&g, "Large", "Medium", true);
                allowed(&g, "Medium", n, true)
            }
        }
        "Arctic Foxes" => {
            for snow in [true, false] {
                let mut g = board(
                    db,
                    vec![n, "Large", "Snow-Covered Island"],
                    &[
                        "Medium",
                        "Small",
                        "Huge",
                        if snow {
                            "Snow-Covered Forest"
                        } else {
                            "Forest"
                        },
                    ],
                    &[],
                );
                attack(&mut g, n);
                for blocker in ["Medium", "Huge"] {
                    allowed(&g, blocker, n, !snow);
                    allowed(&g, blocker, "Large", true)
                }
                allowed(&g, "Small", n, true)
            }
        }
        "Temple Thief" => {
            sample(db, "Living charm", "Enchantment Creature Spirit");
            let mut g = board(
                db,
                vec![n, "Large"],
                &["Living charm", "Medium", "Small"],
                &["Holy Strength", "Boomerang"],
            );
            allowed(&g, "Living charm", n, false);
            allowed(&g, "Medium", n, true);
            declaration(&g, n, "Medium", true);
            let host = id(&g, "Medium");
            cast(&mut g, "Holy Strength", Some(host));
            let aura = id(&g, "Holy Strength");
            assert_eq!(g.obj(aura).attached_to, Some(host));
            declaration(&g, n, "Medium", false);
            allowed(&g, "Medium", n, false);
            allowed(&g, "Medium", "Large", true);
            allowed(&g, n, "Medium", true);
            allowed(&g, "Small", n, true);
            cast(&mut g, "Boomerang", Some(aura));
            declaration(&g, n, "Medium", true);
            allowed(&g, "Medium", n, true)
        }
        "Tome Anima" | "Relic Runner" => {
            let second = if n == "Tome Anima" {
                "Think Twice"
            } else {
                "Memnite"
            };
            let mut g = board(db, vec![n, "Large"], &["Medium"], &["Think Twice", second]);
            allowed(&g, "Medium", n, true);
            cast(&mut g, "Think Twice", None);
            allowed(&g, "Medium", n, true);
            cast(&mut g, second, None);
            allowed(&g, "Medium", n, false);
            allowed(&g, n, "Medium", true);
            allowed(&g, "Medium", "Large", true);
            for _ in 0..100 {
                if g.active == B && g.step == mtg_engine::Step::Main1 {
                    break;
                }
                let (who, a) = scenario::default_answer(&g).unwrap();
                g.submit(who, a).unwrap();
            }
            assert_eq!(g.active, B);
            allowed(&g, "Medium", n, true);
        }
        "Deathcult Rogue" | "Rampart Smasher" => {
            sample(db, "Trial Rogue", "Creature Rogue");
            sample(db, "Trial Knight", "Creature Knight");
            let blockers = [
                "Small",
                "Medium",
                "Large",
                "Huge",
                "Brick",
                "Metal",
                "White",
                "Black",
                "Red",
                "Air",
                "Reach",
                "Trial Rogue",
                "Trial Knight",
            ];
            let g = setup(db, &[n], &blockers);
            for b in blockers {
                let legal = if n == "Deathcult Rogue" {
                    b == "Trial Rogue"
                } else {
                    !matches!(b, "Brick" | "Trial Knight")
                };
                allowed(&g, b, n, legal);
                allowed(&g, n, b, b != "Air")
            }
        }
        _ => panic!("unexpected blocking restriction {n}"),
    }
}
