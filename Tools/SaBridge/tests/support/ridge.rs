use mtg_engine::{decision::Purpose, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[allow(dead_code)]
#[path = "../../src/zenith_active.rs"]
mod active;
mod spell {
    include!("../../src/zenith_spell.rs");
}

// Build the same legal targets, timing and costs used in the spell scenarios.
pub(super) fn verify(name: &str) {
    let row = include_str!("../../ridge_cases.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing spell scenario for {name}"));
    let mut db = mtgb_sa::catalog_db(&[]);
    let spec = serde_json::from_value(row["fixture"].clone()).unwrap();
    let game = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    spell::check(game, &row, &mut db);
}
