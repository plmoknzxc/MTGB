#[path = "../tests/support/component_lab.rs"]
mod component_lab;
use component_lab::check;
use mtg_engine::CardDb;
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{self, BufRead, Write},
    panic::{catch_unwind, AssertUnwindSafe},
};

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let mut dest = io::BufWriter::new(io::stdout().lock());
    let required = [
        "Island",
        "Plains",
        "Swamp",
        "Mountain",
        "Forest",
        "Gigantosaurus",
        "Runeclaw Bear",
        "Bone Saw",
        "Holy Day",
        "Memnite",
        "Ornithopter",
        "Fervor",
        "Fugitive Wizard",
        "Scion of Ugin",
        "Amrou Kithkin",
        "Vampire Noble",
        "Sledding Otter-Penguin",
        "Sleek Schooner",
        "Storm Crow",
        "Whitesun's Passage",
        "Azorius Guildgate",
        "Dimir Guildgate",
        "Gruul Guildgate",
    ];
    let base: Vec<_> = mtgb_sa::CARDS
        .iter()
        .filter(|p| required.contains(&p.name))
        .map(|p| p.script)
        .collect();
    assert_eq!(base.len(), required.len());
    for row in io::BufReader::new(File::open(std::env::args().nth(1).unwrap()).unwrap()).lines() {
        let data: Value = serde_json::from_str(&row.unwrap()).unwrap();
        let plan = &data["plan"];
        let mut done = 0;
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut db = CardDb::from_texts(
                base.iter()
                    .copied()
                    .chain([plan["script"].as_str().unwrap()]),
            );
            // A second, inactive ability on the same card can require its own token
            // definition at parse time. Supply the reviewed catalog including children.
            if plan["script"].as_str().unwrap().contains("TokenScript$") {
                for t in mtgb_sa::token_specs() {
                    db.add_token_script(t.key, t.script);
                }
            }
            for sample in data["samples"].as_array().unwrap() {
                check(&mut db, plan, sample);
                done += 1;
            }
        }));
        let error = result.err().map(|err| {
            err.downcast_ref::<String>()
                .cloned()
                .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "native error".to_owned())
        });
        writeln!(
            dest,
            "{}",
            json!({"id":data["id"],"done":done,"error":error})
        )
        .unwrap();
        dest.flush().unwrap();
    }
}
