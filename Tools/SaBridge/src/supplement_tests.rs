use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
#[path = "supplement_static.rs"]
mod extra;

#[test]
fn supplement_resolution() {
    let mut db = practice::catalog_db(&[]);
    let mut setup = practice::catalog_db(&[]);
    let data = include_str!("../supplement_cases.jsonl");
    super::leap_tests::run_cases(
        &mut db,
        data,
        data.lines().count(),
        "SUPPLEMENT",
        "supplement_tests::supplement_resolution",
        |g, row, frames, replies| {
            let mut trial = g.clone();
            for name in ["Forest", "Island", "Swamp", "Mountain", "Plains"] {
                for _ in 0..2 {
                    trial.create_card(A, setup.get(name).unwrap(), mtg_engine::Zone::Battlefield);
                }
            }
            trial.refresh();
            extra::check(trial, row, &mut setup);
            super::lunar_tests::ai(g.clone());
            super::wave_tests::drive(
                g,
                row,
                frames,
                replies,
                |_, _, _, _| None,
                |s, _| {
                    assert!(s.cast_window().is_none() && s.stack.is_empty());
                },
            );
        },
    );
}
