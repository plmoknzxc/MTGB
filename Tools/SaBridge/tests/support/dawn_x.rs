//! Exercise X with the actual target sets, additional costs, and resulting objects.
use mtg_engine::{decision::Purpose, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
#[path = "../../src/dawn_spell_a.rs"]
mod spell_a;
#[path = "../../src/dawn_spell_b.rs"]
mod spell_b;
#[path = "../../src/dawn_trigger.rs"]
mod trigger;
pub(super) fn verify(db: &mut mtg_engine::CardDb, p: &mtgb_sa::Printing) -> bool {
    let Some(row) = include_str!("../../dawn_cases.jsonl")
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .find(|r| r["name"] == p.name)
    else {
        return false;
    };
    let mut g =
        mtg_engine::scenario::build(db, &serde_json::from_value(row["fixture"].clone()).unwrap())
            .unwrap();
    match row["part"].as_str().unwrap() {
        "spell_a" => spell_a::check(g, &row, db),
        "spell_b" => spell_b::check(g, &row, db),
        "trigger" => trigger::check(g, &row, db),
        "active" if p.name == "Hangarback Walker" => {
            let id = g.player(A).hand[0];
            for x in 0..=2 {
                let mut h = g.clone();
                let mut a = Action::cast(id, vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.x = x;
                }
                h.submit(A, a).unwrap();
                assert_eq!(
                    h.battlefield
                        .iter()
                        .filter(|&&i| h.obj(i).controller == A && h.obj(i).tapped)
                        .count(),
                    2 * x as usize
                );
                for _ in 0..16 {
                    if h.stack.is_empty() && matches!(h.pending(), Decision::Priority { .. }) {
                        break;
                    }
                    let (who, answer) = mtg_engine::scenario::default_answer(&h).unwrap();
                    h.submit(who, answer).unwrap();
                }
                assert!(h.stack.is_empty());
                let walker = h
                    .battlefield
                    .iter()
                    .find(|&&i| h.obj(i).card.name == p.name);
                if x == 0 {
                    assert!(walker.is_none());
                    assert!(h
                        .player(A)
                        .graveyard
                        .iter()
                        .any(|&i| h.obj(i).card.name == p.name));
                } else {
                    let v = h.card_view(*walker.unwrap());
                    assert_eq!((v.power, v.toughness), (Some(x as i32), Some(x as i32)));
                }
            }
        }
        _ => panic!("{}", p.name),
    }
    true
}
