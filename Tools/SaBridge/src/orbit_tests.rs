//! Per-card scenarios bound to real client callbacks and an independent bot run.
use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "orbit_active.rs"]
mod active;
#[path = "orbit_static.rs"]
mod passive;
#[path = "orbit_spell.rs"]
mod spell;
#[path = "orbit_trigger.rs"]
mod trigger;

macro_rules! route {
    ($row:expr, $fn:ident, $($x:expr),*) => {
        match $row["lane"].as_str().unwrap() {
            "spell" => spell::$fn($($x),*),
            "active" => active::$fn($($x),*),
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
fn orbit_resolution() {
    let mut db = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        include_str!("../orbit_cases.jsonl"),
        843,
        "ORBIT",
        "orbit_tests::orbit_resolution",
        |mut g, row, frames, replies| {
            route!(row, check, g.clone(), row);
            route!(row, prepare, &mut g, row);
            route!(row, activate, g.clone(), row, frames, replies);
            super::wave_tests::client(g, row, frames, replies);
        },
    );
}
