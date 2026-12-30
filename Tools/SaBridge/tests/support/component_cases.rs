#[path = "component_lab.rs"]
mod runner;

use serde_json::Value;
use std::sync::OnceLock;

pub fn verify(db: &mut mtg_engine::CardDb, p: &mtgb_sa::Printing) -> bool {
    static ENTRIES: OnceLock<Value> = OnceLock::new();
    let all = ENTRIES.get_or_init(|| {
        let mut cases = serde_json::Map::new();
        for raw in [
            include_str!("../../components182.json"),
            include_str!("../../components183.json"),
        ] {
            let batch: serde_json::Map<String, Value> = serde_json::from_str(raw).unwrap();
            assert!(!batch.is_empty());
            for (n, c) in batch {
                assert!(cases.insert(n, c).is_none());
            }
        }
        Value::Object(cases)
    });
    let Some(entry) = all.get(p.name) else {
        return false;
    };
    let mut actual = entry[2]["plan"].clone();
    actual["script"] = Value::from(p.script);
    let plan = &actual;
    assert_eq!(plan["mode"], "original");
    assert_eq!(plan["name"], p.name);
    let cases = entry[2]["samples"].as_array().unwrap();
    assert!(!cases.is_empty());
    for sample in cases {
        runner::check(db, plan, sample);
    }
    true
}
