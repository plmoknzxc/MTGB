//! Verify both controllers, exact payment, and rejected payments for static cost modifiers.
use super::*;
use mtg_engine::mana::{Mana, ManaVia};
const A: PlayerId = PlayerId(0);

pub(super) fn resolved(game: &Game, row: &Value) {
    if row["modifier"].is_string() {
        let a = game.player(A);
        assert!(
            game.battlefield
                .iter()
                .filter(|&&id| game.obj(id).controller == A
                    && game.obj(id).card.name != row["modifier"]
                    && game.obj(id).card.name != row["name"])
                .all(|&id| game.obj(id).tapped),
            "unused lands {}",
            row["modifier"]
        );
        if let Some(draw) = row["draw"].as_u64() {
            assert_eq!(a.hand.len(), draw as usize);
            assert_eq!(a.graveyard.len(), 1);
            assert_eq!(game.obj(a.graveyard[0]).card.name, row["name"]);
            return;
        }
    }
    assert!(
        game.battlefield.iter().any(|&id| {
            let obj = game.obj(id);
            obj.controller == A && obj.card.name == row["name"]
        }),
        "did not resolve {}",
        row["name"]
    );
}

// The follow-up hand uses an admitted card and exactly the required basic lands.
// A land short must remove the play action, even for the opponent's tax.
fn followup(db: &mut mtg_engine::CardDb, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let mut follow = row["followup"].clone();
    let spell = follow["name"].as_str().unwrap().to_owned();
    assert_eq!(
        practice::printing_by_key(follow["key"].as_str().unwrap()).name,
        spell
    );
    let holder = follow["holder"].as_u64().unwrap() as usize;
    let lands = follow["paid"]
        .as_str()
        .unwrap()
        .chars()
        .map(|c| ["Plains", "Island", "Swamp", "Mountain", "Forest"]["WUBRG".find(c).unwrap()])
        .collect::<Vec<_>>();
    let mut f = row["fixture"].clone();
    f["players"][0]["hand"] = json!([spell]);
    f["players"][0]["battlefield"] = json!(lands);
    if holder == 0 {
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .push(row["name"].clone());
    } else {
        f["players"][1]["battlefield"] = json!([row["name"]]);
    }
    let off_turn = row["condition"] == "off_turn";
    if off_turn {
        f["start"]["active"] = json!(1);
    }
    let mut g = mtg_engine::scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap();
    if off_turn {
        g.submit(PlayerId(1), Action::Pass).unwrap();
    }
    if row["condition"] == "tapped" {
        let id = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == row["name"])
            .unwrap();
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    let mut short = g.clone();
    let id = short.battlefield[0];
    assert_eq!(short.obj(id).card.name, lands[0]);
    std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
    let key = format!("card:{}", short.player(A).hand[0].0 + 1);
    assert!(
        !practice::menu(&short, &Selection::default(), false)
            .unwrap()
            .choices
            .iter()
            .any(|c| c.key == key),
        "unfunded {spell}"
    );
    follow["modifier"] = row["name"].clone();
    follow["lane"] = row["lane"].clone();
    follow["seq"] = row["seq"].clone();
    follow["cost"] = json!(lands.len());
    if matches!(spell.as_str(), "Weave Fate" | "Divination") {
        follow["draw"] = json!(2);
    }
    run_ai(g.clone(), &follow);
    super::wave_tests::client(g, &follow, frames, replies);
}

fn run_ai(mut g: Game, row: &Value) {
    let cast = practice::bot(&g, A);
    assert!(
        matches!(cast, Action::Cast{card,..} if card == g.player(A).hand[0]),
        "{cast:?}"
    );
    g.submit(A, cast).unwrap();
    for _ in 0..20 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return resolved(&g, row);
        }
        let who = g.pending().player().unwrap();
        g.submit(who, practice::bot(&g, who)).unwrap();
    }
    panic!("bot failed to resolve {}", row["name"]);
}

fn payment(g: &Game, expected: &str, label: &str) {
    let mut parts = expected.split_whitespace();
    let mut mana = vec![5; parts.next().unwrap().parse::<usize>().unwrap()];
    mana.extend(parts.map(|x| "WUBRG".find(x).unwrap()));
    let action = Action::cast(g.player(A).hand[0], vec![]);
    let funded = |pool: &[usize]| {
        let mut h = g.clone();
        for &c in pool {
            h.players[0]
                .pool
                .add_n(Mana::new(c, None, ManaVia::Effect), 1);
        }
        h
    };
    if !mana.is_empty() {
        assert!(
            funded(&mana[1..]).check_action(A, &action).is_err(),
            "{label} accepted less than {expected}"
        );
    }
    for color in 0..5 {
        if let Some(i) = mana.iter().position(|&m| m == color) {
            let mut wrong = mana.clone();
            wrong[i] = 5;
            assert!(
                funded(&wrong).check_action(A, &action).is_err(),
                "{label} ignored color in {expected}"
            );
        }
    }
    let mut paid = funded(&mana);
    paid.submit(A, action)
        .unwrap_or_else(|e| panic!("{label} rejected {expected}: {e:?}"));
    assert!(
        paid.players[0].pool.units().is_empty(),
        "{label} over-discounted {expected}"
    );
    assert_eq!(paid.stack.len(), 1, "{label}");
}

#[test]
fn spell_costs() {
    const DATA: &str = include_str!("../cost_cases.jsonl");
    // Synthetic spells are isolated from both the play catalog and the AI.
    let mut db = practice::catalog_db(&[]);
    let mut actual = practice::catalog_db(&[]);
    let mut probes = Vec::new();
    for line in DATA.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        for p in row["probes"].as_array().unwrap() {
            let types = p[0].as_str().unwrap();
            let mana = p[1].as_str().unwrap();
            let extra = if types.contains("Creature") {
                "\nPT:2/2"
            } else if matches!(types, "Instant" | "Sorcery") {
                "\nA:SP$ Draw | NumCards$ 1"
            } else {
                ""
            };
            probes.push(format!(
                "Name:Cost Probe {types} {mana}\nManaCost:{mana}\nTypes:{types}{extra}"
            ));
        }
    }
    probes.sort();
    probes.dedup();
    let mut tests = practice::catalog_db(&probes.iter().map(String::as_str).collect::<Vec<_>>());
    super::leap_tests::run_cases(
        &mut db,
        DATA,
        45,
        "COST",
        "cost_tests::spell_costs",
        |g, row, frames, replies| {
            let name = row["name"].as_str().unwrap();
            for p in row["probes"].as_array().unwrap() {
                let spell = format!(
                    "Cost Probe {} {}",
                    p[0].as_str().unwrap(),
                    p[1].as_str().unwrap()
                );
                for side in 0..3 {
                    let mut f = json!({"name":"cost","players":[{"hand":[spell],"library":["Island"]},{"library":["Forest"]}],"start":{"turn":5,"active":0,"phase":"main1"}});
                    if side > 0 {
                        f["players"][side - 1]["battlefield"] = json!([name]);
                    }
                    let mut test = mtg_engine::scenario::build(
                        &mut tests,
                        &serde_json::from_value(f.clone()).unwrap(),
                    )
                    .unwrap();
                    if let Some(condition) = row["condition"].as_str() {
                        payment(
                            &test,
                            p[1].as_str().unwrap(),
                            &format!("{name} inactive / {spell}"),
                        );
                        match condition {
                            "off_turn" => {
                                f["start"]["active"] = json!(1);
                                test = mtg_engine::scenario::build(
                                    &mut tests,
                                    &serde_json::from_value(f).unwrap(),
                                )
                                .unwrap();
                                test.submit(PlayerId(1), Action::Pass).unwrap();
                            }
                            "tapped" => {
                                if side > 0 {
                                    let id = test.battlefield[0];
                                    std::sync::Arc::make_mut(&mut test.objects[id.0 as usize])
                                        .tapped = true;
                                }
                            }
                            _ => panic!("unknown condition {condition}"),
                        }
                    }
                    payment(
                        &test,
                        p[side + 1].as_str().unwrap(),
                        &format!("{name} / {spell} / side {side}"),
                    );
                }
            }
            run_ai(g.clone(), row);
            super::wave_tests::client(g, row, frames, replies);
            followup(&mut actual, row, frames, replies);
        },
    );
}
