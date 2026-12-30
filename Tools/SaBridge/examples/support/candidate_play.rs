//! Diagnostic only. This module is compiled only by candidate_play.py.
use crate::{practice, wire};
use mtg_engine::{scenario, Action, Decision, Game, PlayerId};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
};

const A: PlayerId = PlayerId(0);

fn observe(f: impl FnOnce()) -> String {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(()) => String::new(),
        Err(e) => e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "panic".into()),
    }
}

fn ai(mut g: Game) {
    let id = g.player(A).hand[0];
    let act = practice::bot(&g, A);
    assert!(
        matches!(act,Action::Cast{card,..}|Action::PlayLand{card,..} if card==id),
        "AI: {act:?}"
    );
    g.submit(A, act).unwrap();
    for _ in 0..100 {
        if g.cast_window().is_none()
            && g.stack.is_empty()
            && matches!(g.pending(), Decision::Priority { .. })
        {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        let who = g.pending().player().expect("game over");
        let action =
            if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
                Action::Pass
            } else {
                practice::bot(&g, who)
            };
        g.submit(who, action).unwrap();
    }
    panic!("AI decision limit");
}

fn prepare_priority(g: &mut Game, row: &Value) {
    use mtg_engine::Target;
    let b = PlayerId(1);
    match row["setup"].as_str() {
        Some(tag @ ("response" | "shock")) => {
            let t = if tag == "shock" {
                vec![Target::Player(A)]
            } else {
                vec![]
            };
            g.submit(b, Action::cast(g.player(b).hand[0], t)).unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.stack.len(), 1);
        }
        Some("ability") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| {
                    g.obj(id).controller == b && g.obj(id).card.name == "Prodigal Sorcerer"
                })
                .unwrap();
            let action = g
                .legal_actions_of_card(b, id)
                .into_iter()
                .find(|a| {
                    matches!(a,
                Action::Activate { choices, .. } if choices.targets.iter().flatten()
                    .copied().eq([Target::Player(A)]))
                })
                .expect("opposing targeted ability");
            g.submit(b, action).unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.stack.len(), 1);
        }
        Some("combat") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Rumbling Baloth")
                .unwrap();
            for _ in 0..10 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                g.submit(g.pending().player().unwrap(), Action::Pass)
                    .unwrap();
            }
            g.submit(
                b,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(A))],
                },
            )
            .unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
        }
        None => {}
        Some(_) => panic!("unknown preflight setup"),
    }
}

#[test]
fn rehearse() {
    let dir = PathBuf::from(std::env::var_os("SA_REHEARSE").unwrap());
    let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap();
    let mut db = practice::catalog_db(&[]);
    let tokens: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&read("tokens.json")).unwrap();
    for (key, value) in &tokens {
        db.add_token_script(key, value);
    }
    let replay = std::env::var_os("SA_REPLAY").is_some();
    let replies: Vec<Value> = if replay {
        read("unity.jsonl")
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect()
    } else {
        vec![]
    };
    let prefix = if replay { "replay-" } else { "" };
    let mut results = fs::File::create(dir.join(format!("{prefix}results.jsonl"))).unwrap();
    let mut output = fs::File::create(dir.join(format!("{prefix}frames.jsonl"))).unwrap();
    let mut frames = vec![];
    for line in read("cohort.jsonl").lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let start = frames.len();
        let mut bot = "no fixture".to_string();
        let err = observe(|| {
            let name = row["name"].as_str().unwrap();
            assert_eq!(
                practice::printing_by_key(row["key"].as_str().unwrap()).name,
                name
            );
            let mut g = scenario::build(
                &mut db,
                &serde_json::from_value(row["fixture"].clone()).unwrap(),
            )
            .unwrap();
            prepare_priority(&mut g, &row);
            bot = observe(|| ai(g.clone()));
            wire::wave_tests::drive(
                g,
                &row,
                &mut frames,
                &replies,
                |_, _, _, _| None,
                |state, _| {
                    assert!(state.stack.is_empty() && state.cast_window().is_none());
                },
            );
            assert!(frames.len() > start);
            assert_eq!(
                frames[start]["result"]["view"]["players"][0]["hand"][0]["printingKey"],
                row["key"]
            );
        });
        if !err.is_empty() {
            frames.truncate(start);
        }
        for frame in &frames[start..] {
            writeln!(output, "{frame}").unwrap();
        }
        let result = json!({"name":row["name"],"key":row["key"],"ai":bot,"menu":err,"actions":frames.len()-start});
        writeln!(results, "{result}").unwrap();
    }
    if replay {
        assert_eq!(replies.len(), frames.len());
        assert_eq!(
            fs::read(dir.join("replay-frames.jsonl")).unwrap(),
            fs::read(dir.join("frames.jsonl")).unwrap()
        );
        assert_eq!(read("replay-results.jsonl"), read("results.jsonl"));
    }
}

#[path="candidate_no_cost.rs"]
mod special_entry;
