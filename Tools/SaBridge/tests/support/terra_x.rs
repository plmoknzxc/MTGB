//! Exercise the same stack, combat and vote scenarios as the live cast tests.
use mtg_engine::{Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target, decision::Purpose};
use serde_json::Value;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "../../src/terra_spell.rs"]
mod spells;

pub(super) fn verify(db: &mut CardDb, name: &str) -> bool {
    match name {
        "Ertai's Meddling" | "Outmaneuver" | "Winter's Chill" | "Forth Eorlingas!"
        | "Sylvan Offering" | "Path of the Ghosthunter" => {
            let row = include_str!("../../terra_cases.jsonl").lines()
                .map(|s| serde_json::from_str::<Value>(s).unwrap())
                .find(|r| r["name"] == name).unwrap();
            let spec = serde_json::from_value(row["fixture"].clone()).unwrap();
            spells::check(mtg_engine::scenario::build(db, &spec).unwrap(), &row, db);
        }
        "Bladecoil Serpent" | "Gyrus, Waker of Corpses" => {
            let serpent = name == "Bladecoil Serpent";
            let lands: &[&str] = if serpent { &["Mountain"; 8] } else {
                &["Swamp", "Mountain", "Forest", "Forest", "Forest"]
            };
            for x in 0..=2 {
                let mut g = super::setup(name, lands, &[]);
                let id = g.player(A).hand[0];
                let cast = |x| Action::Cast { card:id, choices:mtg_engine::Choices { x, ..Default::default() } };
                assert!(g.check_action(A, &cast(3)).is_err());
                g.submit(A, cast(x)).unwrap();
                assert_eq!(g.stack.last().unwrap().x, x);
                for _ in 0..30 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) { break; }
                    let (who, a) = mtg_engine::scenario::default_answer(&g).unwrap();
                    g.submit(who,a).unwrap();
                }
                assert!(g.stack.is_empty());
                let spent = x as i32 + if serpent {6} else {3};
                assert_eq!(g.battlefield.iter().filter(|&&k|g.obj(k).tapped).count(),spent as usize);
                let body = *g.battlefield.iter().find(|&&k|g.obj(k).card.name==name).unwrap();
                let v = g.card_view(body);
                let (power,toughness) = if serpent {(5+spent/2,4)} else {(spent,spent)};
                assert_eq!((v.power,v.toughness),(Some(power),Some(toughness)));
            }
        }
        "Heaven // Earth" | "Supply // Demand" => {
            let heaven = name == "Heaven // Earth";
            let lands: &[&str] = if heaven { &["Forest"; 4] } else { &["Plains","Forest","Forest","Forest","Forest"] };
            for x in 0..=3 {
                let mut g = super::setup(name, lands, &["Wind Drake", "Runeclaw Bear"]);
                let card = g.player(A).hand[0];
                let cast = |x| Action::Cast { card, choices:mtg_engine::Choices {
                    x, face:Some(0), ..Default::default()
                }};
                assert!(g.check_action(A, &cast(4)).is_err());
                g.submit(A, cast(x)).unwrap();
                assert_eq!(g.stack.last().unwrap().x, x);
                for _ in 0..30 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) { break; }
                    let (who, a) = mtg_engine::scenario::default_answer(&g).unwrap();
                    g.submit(who,a).unwrap();
                }
                assert!(g.stack.is_empty());
                assert_eq!(g.battlefield.iter().filter(|&&k|g.obj(k).tapped).count(),lands.len()-3+x as usize);
                if heaven {
                    let find = |name: &str| g.battlefield.iter().copied().find(|&k|g.obj(k).card.name==name);
                    assert_eq!(g.obj(find("Runeclaw Bear").unwrap()).damage,0);
                    assert_eq!(find("Wind Drake").is_some(), x<2);
                    if let Some(id) = find("Wind Drake") { assert_eq!(g.obj(id).damage, x as i32); }
                } else {
                    let tokens: Vec<_> = g.battlefield.iter().copied().filter(|&k|g.obj(k).token).collect();
                    assert_eq!(tokens.len(),x as usize);
                    for id in tokens {
                        let v=g.card_view(id);
                        assert_eq!((v.power,v.toughness),(Some(1),Some(1)));
                        assert_eq!(g.obj(id).controller,A);
                    }
                }
            }
        }
        _ => return false,
    }
    true
}
