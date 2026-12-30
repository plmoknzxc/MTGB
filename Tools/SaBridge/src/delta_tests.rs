//! Per-card scenarios bound to real client callbacks and an independent bot run.
use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "delta_crew.rs"]
mod crew;
#[path = "delta_active.rs"]
mod active;
#[path = "delta_arrival.rs"]
mod arrival;
#[path = "delta_early.rs"]
mod early;
#[path = "delta_static.rs"]
mod passive;
#[path = "delta_response.rs"]
mod response;
#[path = "delta_spell.rs"]
mod spell;
#[path = "delta_trigger.rs"]
mod trigger;

macro_rules! route {
    ($row:expr, $fn:ident, $($x:expr),*) => {
        match $row["lane"].as_str().unwrap() {
            "response" => response::$fn($($x),*),
            "spell" => spell::$fn($($x),*),
            "active" => active::$fn($($x),*),
            "arrival" => arrival::$fn($($x),*),
            "trigger" if $row["seq"].as_u64().unwrap() <= 8858 => early::$fn($($x),*),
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
fn delta_resolution() {
    let mut db = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        include_str!("../delta_cases.jsonl"),
        1450,
        "DELTA",
        "delta_tests::delta_resolution",
        |mut g, row, frames, replies| {
            crew::verify(&g, row);
            route!(row, check, g.clone(), row);
            route!(row, prepare, &mut g, row);
            route!(row, activate, g.clone(), row, frames, replies);
            super::wave_tests::client(g, row, frames, replies);
        },
    );
}
