//! Per-card scenarios bound to real client callbacks and an independent bot run.
use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "river_active.rs"]
mod active;
#[path = "river_arrival.rs"]
mod arrival;
#[path = "river_static.rs"]
mod passive;
#[path = "river_spell.rs"]
mod spell;
#[path = "river_trigger.rs"]
mod trigger;

macro_rules! route {
    ($row:expr, $fn:ident, $($x:expr),*) => {
        match $row["lane"].as_str().unwrap() {
            "spell" => spell::$fn($($x),*),
            "active" => active::$fn($($x),*),
            "arrival" => arrival::$fn($($x),*),
            "trigger" => trigger::$fn($($x),*),
            "static" => passive::$fn($($x),*),
            _=>panic!("unknown scenario type")
        }
    }
}

pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    route!(row, pick, g, row, m, sel)
}
pub(super) fn resolved(g: &Game, row: &Value) {
    route!(row, resolved, g, row)
}

#[test]
fn river_resolution() {
    let mut db = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        include_str!("../river_cases.jsonl"),
        500,
        "RIVER",
        "river_tests::river_resolution",
        |mut g, row, frames, replies| {
            route!(row, check, g.clone(), row);
            route!(row, prepare, &mut g, row);
            route!(row, activate, g.clone(), row, frames, replies);
            super::wave_tests::client(g, row, frames, replies);
        },
    );
}
