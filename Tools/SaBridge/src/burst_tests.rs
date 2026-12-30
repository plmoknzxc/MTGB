//! Replay the same player requests in the client and check the resolved rules.
use super::*;
const A: PlayerId = PlayerId(0);
#[path = "burst_use.rs"]
mod activation;
#[path = "burst_move.rs"]
mod movement;
#[path = "burst_spell.rs"]
pub(super) mod spell;
#[path = "burst_turn.rs"]
mod turn;
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    let s = row["seq"].as_u64()?;
    if s < 2000 {
        return None;
    }
    if matches!(s, 2305 | 2318 | 2329) && matches!(g.pending(), Decision::PickCards { .. }) {
        if let Some(i) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Toggle(id) if !sel.cards.contains(&id)))
        {
            return Some(i);
        }
    }
    if row["lane"] == "move" {
        if let Some(i) = movement::pick(g, row, m, sel) {
            return Some(i);
        }
    }
    let key = |k: &str| m.choices.iter().position(|c| c.key == k);
    if matches!(g.pending(), Decision::Allocate { .. }) {
        return m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Submit(_)));
    }
    if m.kind == "InputSelectTargets" {
        if s == 2380 {
            return m.choices.iter().position(|c| {
                c.key.starts_with("card:")
                    && g.is_creature(ObjectId(c.key[5..].parse::<u32>().unwrap() - 1))
            });
        }
        if !sel.new_targets.is_empty() && key("ok").is_some() {
            return key("ok");
        }
        if s != 2370 && key("player:2").is_some() {
            return key("player:2");
        }
        if let Some(i) = m.choices.iter().position(|c| {
            c.key.starts_with("card:")
                && g.obj(ObjectId(c.key[5..].parse::<u32>().unwrap() - 1))
                    .controller
                    != A
                && !matches!(s, 2166 | 2380)
        }) {
            return Some(i);
        }
        if let Some(i) = m
            .choices
            .iter()
            .position(|c| c.key.starts_with("card:") || c.key.starts_with("stack:"))
        {
            return Some(i);
        }
    }
    if sel.variable.is_some() && sel.aiming.is_none() && key("choice:2").is_some() {
        return key("choice:2");
    }
    None
}

#[test]
fn burst_resolution() {
    run_group(
        include_str!("../burst_cases.jsonl"),
        498,
        "burst_resolution",
        "BURST",
    );
}

#[test]
fn recovery_resolution() {
    run_group(
        include_str!("../recovery_cases.jsonl"),
        2,
        "recovery_resolution",
        "RECOVERY",
    );
}

fn run_group(data: &str, expected: usize, case: &str, tag: &str) {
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
            match row["lane"].as_str().unwrap() {
                "spell" => spell::prepare(&mut g, &row),
                "move" => {
                    movement::prepare(&mut g, &row);
                    movement::check(g.clone(), &row);
                }
                "turn" => {
                    turn::check(g.clone(), &row);
                    turn::prepare(&mut g, &row);
                }
                "use" => activation::check(g.clone(), &row),
                _ => panic!("missing fixture"),
            }
            super::wave_tests::client(g, &row, &mut frames, replies.as_deref().unwrap_or(&[]));
            assert!(frames.len() > start);
        }));
        if result.is_err() {
            frames.truncate(start);
            eprintln!("BURST_FAILED {n}");
            failures.push(n.to_string())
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
            eprintln!("MTGB_CASE\twire::burst_tests::{case}\t{n}");
        }
    }
}
