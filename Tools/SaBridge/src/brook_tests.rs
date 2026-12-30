//! Per-card scenarios bound to real client callbacks and an independent bot run.
use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "brook_active.rs"]
mod active;
#[path = "brook_arrival.rs"]
mod arrival;
#[path = "brook_extra_timing.rs"]
mod extra_timing;
#[path = "brook_extra_trigger.rs"]
mod extra_trigger;
#[path = "brook_static.rs"]
mod passive;
#[path = "brook_spell.rs"]
mod spell;
#[path = "brook_trigger.rs"]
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
fn brook_resolution() {
    let mut db = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        include_str!("../brook_cases.jsonl"),
        500,
        "BROOK",
        "brook_tests::brook_resolution",
        |mut g, row, frames, replies| {
            extra_timing::check(row);
            extra_trigger::check(row);
            route!(row, check, g.clone(), row);
            route!(row, prepare, &mut g, row);
            route!(row, activate, g.clone(), row, frames, replies);
            super::wave_tests::client(g, row, frames, replies);
        },
    );
}
