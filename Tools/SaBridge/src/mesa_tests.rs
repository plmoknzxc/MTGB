use mtg_engine::{decision::Purpose, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[allow(dead_code)]
#[path = "zenith_active.rs"]
mod active;
#[path = "mesa213_spell.rs"]
mod spell;
#[path = "mesa213_trigger.rs"]
pub(crate) mod trigger;
#[path = "mesa213_static.rs"]
mod passive;

pub(crate) fn verify(name: &str) {
    static CASES: std::sync::OnceLock<std::collections::HashMap<String, Value>> = std::sync::OnceLock::new();
    let row = &CASES.get_or_init(|| include_str!("../mesa_cases.jsonl").lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .map(|r| (r["name"].as_str().unwrap().to_owned(), r)).collect())[name];
    let mut db = mtgb_sa::catalog_db(&[]);
    let spec = serde_json::from_value(row["fixture"].clone()).unwrap();
    let game = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    match row["part"].as_str().unwrap() {
        "active" => active::mesa213::check(game,row,&mut db),
        "static" => passive::check(game,row,&mut db),
        "trigger" => trigger::check(game,row,&mut db),
        "spell" => spell::check(game,row,&mut db),
        _ => panic!("unknown mesa case {name}"),
    }
}
