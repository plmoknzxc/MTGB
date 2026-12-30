//! Offline diagnostic only. Never adds a candidate to the duel catalog.
use mtg_engine::CardDb;
use std::collections::BTreeMap;
use std::io;

#[derive(serde::Deserialize)]
struct Sources {
    scripts: BTreeMap<String, String>,
    tokens: BTreeMap<String, String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input: Sources = serde_json::from_reader(io::stdin().lock())?;
    // Match printing::catalog_db. Split cards register a first-half alias,
    // which must not shadow an actual standalone card with the same name.
    let scripts = input.scripts.iter()
        .filter(|(name, _)| name.contains(" // "))
        .chain(input.scripts.iter().filter(|(name, _)| !name.contains(" // ")))
        .map(|(_, text)| text.as_str());
    let mut db = CardDb::from_texts(scripts);
    for (key, body) in input.tokens {
        db.add_token_script(&key, &body);
    }
    // Match the runtime token overlay, without importing any auxiliary cards
    // that would mask a missing or mismatched candidate script.
    let extra: BTreeMap<String, String> =
        serde_json::from_str(include_str!("../variants/tokens.json"))?;
    for (key, body) in extra {
        db.add_token_script(&key, &body);
    }
    let mut results = BTreeMap::new();
    for name in input.scripts.keys() {
        let error = match db.get(name) {
            Ok(card) if card.name == *name => None,
            Ok(card) => Some(format!("名称不一致 {}", card.name)),
            Err(reason) => Some(reason),
        };
        results.insert(name, error);
    }
    serde_json::to_writer(io::stdout().lock(), &results)?;
    Ok(())
}
