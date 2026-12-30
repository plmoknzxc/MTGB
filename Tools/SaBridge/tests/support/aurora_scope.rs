//! Rerun the actual card scenario where a generic vanilla permanent or X=0
//! cannot represent the printed restrictions, targets, or payment choices.
use mtg_engine::{decision::Purpose, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
#[path = "../../src/aurora_active.rs"]
mod active;
#[path = "../../src/aurora_charm.rs"]
mod charm;
#[path = "../../src/aurora_static.rs"]
mod passive;
#[path = "../../src/aurora_spell.rs"]
mod spell;
#[path = "../../src/aurora_trigger.rs"]
mod trigger;

pub(super) fn verify(name: &str) -> bool {
    static CASES: std::sync::OnceLock<std::collections::HashMap<String, Value>> =
        std::sync::OnceLock::new();
    let rows = CASES.get_or_init(|| {
        include_str!("../../aurora_cases.jsonl")
            .lines()
            .map(|line| {
                let row: Value = serde_json::from_str(line).unwrap();
                (row["name"].as_str().unwrap().to_string(), row)
            })
            .collect()
    });
    let Some(row) = rows.get(name) else {
        return false;
    };
    let mut db = mtgb_sa::catalog_db(&[]);
    let g = mtg_engine::scenario::build(
        &mut db,
        &serde_json::from_value(row["fixture"].clone()).unwrap(),
    )
    .unwrap();
    match row["part"].as_str().unwrap() {
        "spell" => spell::check(g, row, &mut db),
        "charm" => charm::check(g, row, &mut db),
        "static" => passive::check(g, row, &mut db),
        "trigger" => trigger::check(g, row, &mut db),
        "active" => active::check(g, row, &mut db),
        _ => unreachable!(),
    }
    true
}
