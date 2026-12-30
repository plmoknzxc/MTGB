use mtg_engine::{decision::Purpose, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
#[path = "../../src/supplement_static.rs"]
mod extra;

// These grants have conditions or affected objects outside the generic templates.
pub(super) fn verify(name: &str, feature: &str) -> bool {
    let Some(row) = include_str!("../../supplement_cases.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|r| {
            r["name"] == name
                && r["verified_features"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|f| f == feature)
        })
    else {
        return false;
    };
    let mut db = mtgb_sa::catalog_db(&[]);
    let mut g = mtg_engine::scenario::build(
        &mut db,
        &serde_json::from_value(row["fixture"].clone()).unwrap(),
    )
    .unwrap();
    for basic in ["Forest", "Island", "Swamp", "Mountain", "Plains"] {
        for _ in 0..2 {
            g.create_card(A, db.get(basic).unwrap(), mtg_engine::Zone::Battlefield);
        }
    }
    g.refresh();
    extra::check(g, &row, &mut db);
    true
}
