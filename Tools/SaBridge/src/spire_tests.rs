use mtg_engine::{decision::Purpose, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[allow(dead_code)]
#[path = "zenith_active.rs"]
mod active;
#[path = "crest217_static.rs"]
mod passive;
#[path = "crest217_spell.rs"]
mod spell;
macro_rules! wire_trigger_tests {
    () => {};
}
#[path = "crest217_trigger.rs"]
pub(crate) mod trigger;

fn cases() -> &'static std::collections::HashMap<String, Value> {
    static CASES: std::sync::OnceLock<std::collections::HashMap<String, Value>> =
        std::sync::OnceLock::new();
    CASES.get_or_init(|| {
        include_str!("../spire_cases.jsonl")
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .map(|r| (r["name"].as_str().unwrap().to_owned(), r))
            .collect()
    })
}

pub(crate) fn contains(name: &str) -> bool {
    cases().contains_key(name)
}

pub(crate) fn verify(name: &str) {
    thread_local! {
        static DB: std::cell::RefCell<mtg_engine::CardDb> = std::cell::RefCell::new(mtgb_sa::catalog_db(&[]));
    }
    let row = &cases()[name];
    DB.with(|cell| {
        let mut db = cell.borrow_mut();
        let spec = serde_json::from_value(row["fixture"].clone()).unwrap();
        let game = mtg_engine::scenario::build(&mut *db, &spec).unwrap();
        match row["part"].as_str().unwrap() {
            "active" => active::crest217::check(game, row, &mut db),
            "static" => passive::check(game, row, &mut db),
            "trigger" => trigger::check(game, row, &mut db),
            "spell" => spell::check(game, row, &mut db),
            _ => panic!("unknown spire case {name}"),
        }
    })
}
