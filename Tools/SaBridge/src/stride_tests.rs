//! Per-card scenarios bound to real client callbacks and an independent bot run.
use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "stride_cast.rs"]
mod cast;
#[path = "stride_static.rs"]
pub(super) mod passive;
#[path = "stride_tap.rs"]
pub(super) mod tap;
#[path = "stride_trigger.rs"]
pub(super) mod trigger;

macro_rules! route {
    ($row:expr, $fn:ident, $($x:expr),*) => {
        match $row["lane"].as_str().unwrap() {
            "cast" => cast::$fn($($x),*),
            "tap" => tap::$fn($($x),*),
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
fn stride_resolution() {
    let data = include_str!("../stride_cases.jsonl");
    let expected = 500;
    let tag = "STRIDE";
    let case = "stride_resolution";
    let mut db = practice::catalog_db(&[]);
    let mut frames = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    let replies: Option<Vec<Value>> =
        std::env::var_os(format!("MTGB_SA_{tag}_RECEIPTS")).map(|p| {
            std::fs::read_to_string(p)
                .unwrap()
                .lines()
                .map(|s| serde_json::from_str(s).unwrap())
                .collect()
        });
    for line in data.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let n = row["name"].as_str().unwrap();
        let start = frames.len();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let p = practice::printing_by_key(row["key"].as_str().unwrap());
            assert_eq!(p.name, n);
            assert_eq!(p.chain.unwrap().event, "play_entry");
            let g = mtg_engine::scenario::build(
                &mut db,
                &serde_json::from_value(row["fixture"].clone()).unwrap(),
            )
            .unwrap();
            let mut g = g;
            route!(row, check, g.clone(), &row);
            route!(row, prepare, &mut g, &row);
            if matches!(row["lane"].as_str(), Some("static" | "cast")) {
                trigger::branch(&row, &mut frames, replies.as_deref().unwrap_or(&[]));
            }
            if row["lane"] == "static" {
                passive::activate(
                    g.clone(),
                    &row,
                    &mut frames,
                    replies.as_deref().unwrap_or(&[]),
                );
            } else if row["lane"] == "cast" {
                cast::activate(
                    g.clone(),
                    &row,
                    &mut frames,
                    replies.as_deref().unwrap_or(&[]),
                );
            } else if row["lane"] == "tap" {
                tap::activate(
                    g.clone(),
                    &row,
                    &mut frames,
                    replies.as_deref().unwrap_or(&[]),
                );
            } else if row["lane"] == "trigger" {
                trigger::activate(
                    g.clone(),
                    &row,
                    &mut frames,
                    replies.as_deref().unwrap_or(&[]),
                );
            }
            super::wave_tests::client(g, &row, &mut frames, replies.as_deref().unwrap_or(&[]));
            assert!(frames.len() > start);
        }));
        if result.is_err() {
            frames.truncate(start);
            eprintln!("STRIDE_FAILED {n}");
            failures.push(n.to_string());
            // Recorded indices are global. After rolling back this case,
            // comparing subsequent cards to its receipts gives false failures.
            if replies.is_some() {
                break;
            }
        } else {
            assert!(names.insert(n.to_string()));
        }
    }
    if let Some(path) = std::env::var_os(format!("MTGB_SA_{tag}_FRAMES")) {
        let mut f = io::BufWriter::new(fs::File::create(path).unwrap());
        for frame in &frames {
            writeln!(f, "{frame}").unwrap();
        }
        f.flush().unwrap();
    }
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(names.len(), expected);
    if let Some(r) = replies {
        assert_eq!(frames.len(), r.len());
    }
    if std::env::var_os("MTGB_SA_EVIDENCE").is_some() {
        for n in names {
            eprintln!("MTGB_CASE\twire::stride_tests::{case}\t{n}");
        }
    }
}
