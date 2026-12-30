//! Offline only. No link to the worker's admission list or coverage registry.
use mtg_engine::{scenario, Action, CardDb, Decision, PlayerId, Zone};
use serde::Deserialize;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Deserialize)]
struct Trial {
    name: String,
    script: String,
    lands: Vec<String>,
    pt: [i32; 2],
}

fn check(db: &mut CardDb, t: &Trial) -> &'static str {
    let a = PlayerId(0);
    let spec = serde_json::from_value(json!({"name": t.name, "players":[
        {"hand":[t.name],"battlefield": t.lands, "library":vec!["Forest"; 12]},
        {"library":vec!["Island";12]}],"start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &spec).expect("candidate scenario failed to load");
    let id = g.player(a).hand[0];
    let cast = Action::cast(id, vec![]);
    let mut poor = g.clone();
    let land = poor.battlefield[0];
    std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
    if poor.check_action(a, &cast).is_ok() {
        return "short_payment_accepted";
    }
    if g.submit(a, cast).is_err() {
        return "cast_rejected";
    }
    if g.stack.len() != 1
        || !g.player(a).hand.is_empty()
        || g.battlefield.iter().any(|&l| !g.obj(l).tapped)
    {
        return "check_cost_or_stack";
    }
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            return "casting_decision";
        };
        g.submit(player, Action::Pass).unwrap();
    }
    if !matches!(g.pending(), Decision::Priority { .. }) {
        return "entry_decision";
    }
    if !g.stack.is_empty() {
        return "trigger_pending";
    }
    let Some(&body) = g.battlefield.iter().find(|&&x| g.obj(x).def.name == t.name) else {
        return "not_in_play";
    };
    if g.obj(body).controller != a || g.obj(body).zone != Zone::Battlefield {
        return "check_controller";
    }
    let view = g.card_view(body);
    if (view.power, view.toughness) != (Some(t.pt[0]), Some(t.pt[1])) {
        return "check_modified_stats";
    }
    "cast_only"
}

fn main() {
    let (trials, tokens): (Vec<Trial>, std::collections::BTreeMap<String, String>) =
        serde_json::from_reader(std::io::stdin().lock()).unwrap();
    // Share definitions only. Each trial builds a fresh game.
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .map(|name| format!("Name:{name}\nManaCost:no cost\nTypes:Basic Land {name}"));
    let make_db = || {
        let mut db = CardDb::from_texts(
            basics
                .iter()
                .map(String::as_str)
                .chain(trials.iter().map(|t| t.script.as_str())),
        );
        for (key, body) in &tokens {
            db.add_token_script(key, body);
        }
        db
    };
    let mut db = make_db();
    for t in &trials {
        let result = catch_unwind(AssertUnwindSafe(|| check(&mut db, t))).unwrap_or("panic");
        if result == "panic" {
            db = make_db();
        }
        println!("{}", json!({"name":t.name,"result":result}));
    }
}
