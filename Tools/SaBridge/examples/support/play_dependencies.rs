// Probe dependencies from a fresh DB per candidate. Only the isolated sample uses this.
use mtg_engine::{scenario, CardDb};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub fn catalog_db(extra: &[&str]) -> CardDb {
    let templates: BTreeMap<String, String> =
        serde_json::from_str(include_str!(env!("SAMPLE_TOKENS"))).unwrap();
    let mut db = worker::catalog_db(extra);
    let mut added = BTreeSet::new();
    for card in crate::CARDS {
        let state = serde_json::from_value(json!({
            "name": card.name,
            "players": [
                {"battlefield":[card.name], "library":["Forest"]},
                {"library":["Forest"]}
            ],
            "start":{"turn":2, "active":0, "phase":"main1"}
        }))
        .unwrap();
        let mut needed = BTreeSet::new();
        loop {
            let mut local = CardDb::from_texts(
                [
                    card.script,
                    worker::CARDS
                        .iter()
                        .find(|p| p.name == "Forest")
                        .unwrap()
                        .script,
                ]
                .into_iter(),
            );
            for spec in worker::token_specs() {
                local.add_token_script(spec.key, spec.script);
            }
            for &key in &needed {
                local.add_token_script(key, &templates[key]);
            }
            let Err(reason) = scenario::build(&mut local, &state) else {
                break;
            };
            let key = reason
                .split_once("衍生物 ")
                .and_then(|(_, tail)| tail.strip_suffix("：没有衍生物目录"))
                .and_then(|path| path.rsplit('：').next())
                .and_then(|key| templates.get_key_value(key))
                .map(|(k, _)| k.as_str())
                .unwrap_or_else(|| panic!("{reason}"));
            assert!(needed.insert(key), "{reason}");
            if added.insert(key) {
                db.add_token_script(key, &templates[key]);
            }
        }
        eprintln!(
            "DEPENDENCY\t{}\t{}",
            card.name,
            serde_json::to_string(&needed).unwrap()
        );
    }
    db
}
