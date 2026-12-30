//! Reproducible offline triage only. Never used to grant worker access.
use mtg_engine::{scenario, Action, CardDb, Decision, PlayerId};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    panic::{catch_unwind, AssertUnwindSafe},
};

// Replay each action actually offered on the opening hand. Track interactive
// decisions and turn boundaries separately from the ordinary cast result.
fn branch(mut g: mtg_engine::Game, action: Action) -> Value {
    let mut choices = Vec::new();
    let kind = format!("{action:?}")
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    if let Err(e) = g.submit(PlayerId(0), action) {
        return json!({"kind":kind,"stage":"submit_failed","error":format!("{e:?}")});
    }
    let mut remaining = 240;
    let stage = loop {
        if remaining == 0 {
            break "step_limit";
        }
        if g.turn >= 8 {
            break "two_cycles";
        }
        remaining -= 1;
        if !matches!(
            g.pending(),
            Decision::Priority { .. }
                | Decision::DeclareBlockers { .. }
                | Decision::DeclareAttackers { .. }
        ) {
            let d = format!("{:?}", g.pending())
                .chars()
                .take(170)
                .collect::<String>();
            if !choices.contains(&d) && choices.len() < 10 {
                choices.push(d);
            }
        }
        let Some((seat, act)) = scenario::default_answer(&g) else {
            break "end_or_no_answer";
        };
        if let Err(e) = g.submit(seat, act) {
            return json!({"kind":kind,"stage":"default_failed","error":format!("{e:?}"),"choices":choices});
        }
    };
    json!({"kind":kind,"stage":stage,"turn":g.turn,"choices":choices})
}

fn run(name: &str, script: &str, tokens: &BTreeMap<String, String>) -> Value {
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let lands = basics.map(|s| format!("Name:{s}\nManaCost:no cost\nTypes:Basic Land {s}"));
    let mut db = CardDb::from_texts(lands.iter().map(String::as_str).chain([
        script, "Name:Snow-Covered Forest\nManaCost:no cost\nTypes:Basic Snow Land Forest",
        "Name:Spare\nManaCost:1\nTypes:Creature Elf Pirate Elemental Kithkin Vampire Goblin\nPT:1/1",
    ]));
    for (key, body) in tokens {
        db.add_token_script(key, body);
    }
    let a = PlayerId(0);
    let mut field = Vec::new();
    for s in script
        .lines()
        .find_map(|l| l.strip_prefix("ManaCost:"))
        .unwrap_or("")
        .split_whitespace()
    {
        if let Ok(n) = s.parse::<usize>() {
            field.extend(vec!["Forest"; n]);
        } else if let Some(i) = "WUBRG".find(s) {
            field.push(basics[i]);
        } else if let Some(i) = s.chars().find_map(|c| "WUBRG".find(c)) {
            field.push(basics[i]);
        }
    }
    let spec=serde_json::from_value(json!({"name":name,"players":[{"battlefield":field,"hand":[name],"library":vec!["Forest";24]},{"library":vec!["Island";24]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let Ok(mut g) = scenario::build(&mut db, &spec) else {
        return json!({"stage":"load"});
    };
    let card = g.player(a).hand[0];
    let mut out =
        json!({"stage":"cast_rejected","hand_actions":g.legal_actions_of_card(a,card).len()});
    out["branches"] = json!(g
        .legal_actions_of_card(a, card)
        .into_iter()
        .map(
            |action| catch_unwind(AssertUnwindSafe(|| branch(g.clone(), action)))
                .unwrap_or_else(|_| json!({"stage":"panic"}))
        )
        .collect::<Vec<_>>());
    if out["hand_actions"] == 0 {
        // Keep the unfunded control. Offer snow, a sacrifice, a reveal or
        // discard, and spare mana in a distinct follow-up scenario.
        field.extend([
            "Spare",
            "Snow-Covered Forest",
            "Plains",
            "Island",
            "Swamp",
            "Mountain",
            "Forest",
        ]);
        let retry=serde_json::from_value(json!({"name":name,"players":[{"battlefield":field,"hand":[name,"Spare"],"library":vec!["Forest";24]},{"library":vec!["Island";24]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let funded = scenario::build(&mut db, &retry).unwrap();
        let source = funded.player(a).hand[0];
        out["funded"] = json!(funded
            .legal_actions_of_card(a, source)
            .into_iter()
            .map(|action| branch(funded.clone(), action))
            .collect::<Vec<_>>());
    }
    if g.submit(a, Action::cast(card, vec![])).is_err() {
        return out;
    }
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            out["stage"] = json!("decision");
            return out;
        };
        if g.submit(player, Action::Pass).is_err() {
            out["stage"] = json!("pass_rejected");
            return out;
        }
    }
    out["stage"] = json!("resolved");
    out["pending"] = json!(format!("{:?}", g.pending())
        .chars()
        .take(120)
        .collect::<String>());
    out["stack"] = json!(g.stack.len());
    out["grave"] = json!(g.player(a).graveyard.len());
    out["pool"] = json!(g.player(a).pool.counts());
    if let Some(&id) = g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
    {
        let v = g.card_view(id);
        out["body"] = json!([v.power, v.toughness]);
        out["keywords"] = json!(v.keywords);
        out["abilities"] = json!(g.mana_abilities_of(id).len());
        out["stage"] = json!(if g.stack.is_empty()
            && matches!(g.pending(), Decision::Priority { .. })
        {
            "field"
        } else {
            "pending"
        });
        if script.contains("A:AB$ Mana") {
            let mut all = Vec::new();
            for _ in 0..50 {
                if g.turn > 4
                    && g.active == a
                    && matches!(g.pending(),Decision::Priority{player} if player==a)
                {
                    break;
                }
                let Some((who, action)) = scenario::default_answer(&g) else {
                    break;
                };
                if g.submit(who, action).is_err() {
                    break;
                }
            }
            if g.battlefield.contains(&id) {
                for action in g.legal_mana_actions(a, &|s| s == id) {
                    let mut copy = g.clone();
                    if copy.submit(a, action).is_ok() {
                        all.push(json!([
                            copy.player(a).pool.counts(),
                            copy.player(a).life,
                            copy.battlefield.contains(&id),
                            copy.obj(id).tapped
                        ]));
                    }
                }
            }
            out["mana"] = json!(all);
        }
    }
    out
}

fn main() {
    let (scripts, tokens): (BTreeMap<String, String>, BTreeMap<String, String>) =
        serde_json::from_reader(std::io::stdin().lock()).unwrap();
    for (name, script) in scripts {
        let result = catch_unwind(AssertUnwindSafe(|| run(&name, &script, &tokens)))
            .unwrap_or_else(|_| json!({"stage":"panic"}));
        println!("{}", json!({"name":name,"result":result}));
    }
}
