//! Reuse each cast prerequisite, then introduce seeded cast/landfall observers.
//! Observe each trigger as it resolves: the spell underneath can remove all
//! witnesses, reset counters, or start a subgame. A final snapshot isn't enough.
use super::*;
use mtg_engine::card::{CardType, CounterKind};

fn play(db: &mut CardDb, row: &Value, result: &mut Value) -> Result<(), String> {
    let n = row["name"].as_str().unwrap();
    let size = row["seats"].as_u64().unwrap() as u8;
    let actor = match size {
        2 => PlayerId(0),
        4 => C,
        _ => panic!("bad table"),
    };
    let mut g = context(db, row, n, actor);
    assert_eq!(g.players.len(), size as usize);
    if practice::needs_card_library(n) {
        g.set_card_library(practice::test_library());
    }
    let id = if row["mesa_setup"] == "from_graveyard" {
        g.player(actor).graveyard[0]
    } else {
        g.player(actor).hand[0]
    };
    assert_eq!(g.obj(id).card.name, n, "source");
    assert_eq!(g.pending().player(), Some(actor), "priority");
    let land = g.obj(id).def.types.has(CardType::Land);
    let suspend = suspend_from_hand(n);
    let trace = std::env::var_os("MTGB_CAST_TRACE").is_some();
    let mut witnesses = vec![];
    for w in row["watch"].as_array().unwrap() {
        let name = w[0].as_str().unwrap();
        let offset = w[1].as_u64().unwrap() as u8;
        let controller = if land {
            actor
        } else {
            PlayerId((actor.0 + 1 + offset % (size - 1)) % size)
        };
        let oid = g.create_card(
            controller,
            db.get(name).unwrap(),
            mtg_engine::Zone::Battlefield,
        );
        witnesses.push((oid, controller, name == "Sunscorch Regent", 0u32));
    }
    assert!(!witnesses.is_empty());
    g.refresh();
    result["stage"] = json!("offer");
    let actions = g.legal_actions_of_card(actor, id);
    let choices: Vec<_> = actions
        .iter()
        .filter(|a| match a {
            Action::Cast { card, .. } => *card == id && !land && !suspend,
            Action::PlayLand { card, .. } => *card == id && land,
            Action::Activate { source, .. } => *source == id && suspend,
            _ => false,
        })
        .collect();
    if choices.is_empty() {
        return Err("no legal play".into());
    }
    let selection = row["branch"].as_u64().unwrap() as usize % choices.len();
    let action = choices[selection];
    if trace {
        eprintln!("{n} {size} {id:?} selected {action:?}");
    }
    result["variants"] = json!(choices.len());
    result["choice"] = json!(selection);
    result["action"] = json!(if land {
        "land"
    } else if suspend {
        "suspend"
    } else {
        "cast"
    });
    let m = practice::menu(&g, &Selection::default(), false)?;
    let key = format!("card:{}", id.0 + 1);
    if !m.choices.iter().any(|c| c.key == key) {
        return Err("source missing from menu".into());
    }
    result["source"] = json!(key);
    result["before"] = snapshot(&g);
    result["stage"] = json!("payment");
    // With X equal to the caster's life, the duel ends before any cast
    // trigger can go on the stack. The other three players continue in FFA.
    let lethal_cost = matches!(
        n,
        "Necrologia"
            | "Hatred"
            | "Toxic Deluge"
            | "Bond of Agony"
            | "Vicious Rivalry"
            | "Fire Covenant"
            | "Fix What's Broken"
    ) && matches!(action, Action::Cast { choices, .. } if choices.x as i32 == g.player(actor).life);
    crate::payment::submit(&mut g, actor, action.clone()).map_err(|e| format!("play {e:?}"))?;
    if lethal_cost {
        assert!(g.player(actor).lost && g.player(actor).life == 0);
        assert_eq!(g.game_over.is_some(), size == 2);
        result["paidLastLife"] = json!(true);
    }
    if suspend {
        advance(&mut g, |s| s.cast_window().is_some());
    }
    let subgame = matches!(n, "Enter the Dungeon" | "The Countdown Is at One");
    result["stage"] = json!("resolve");
    for step in 0..2048 {
        if matches!(g.pending(), Decision::GameOver { .. })
            || (matches!(g.pending(), Decision::Priority { .. })
                && g.stack.is_empty()
                && g.cast_window().is_none()
                && (!subgame
                    || g.player(actor)
                        .graveyard
                        .iter()
                        .any(|&i| g.obj(i).card.name == n)))
        {
            result["steps"] = json!(step);
            result["after"] = snapshot(&g);
            result["counts"] = json!(witnesses.iter().map(|w| w.3).collect::<Vec<_>>());
            if g.player(actor).hand.contains(&id) || g.player(actor).graveyard.contains(&id) {
                return Err("old source did not move".into());
            }
            if witnesses.iter().any(|w| w.3 == 0) && !(lethal_cost && size == 2) {
                return Err("trigger did not resolve".into());
            }
            return Ok(());
        }
        let p = g.pending().player().ok_or("no acting seat")?;
        let next = if matches!(g.pending(), Decision::Priority { .. }) && g.cast_window().is_none()
        {
            Action::Pass
        } else {
            practice::bot(&g, p)
        };
        // An answer to a resolving trigger may remove a spell *below*
        // the top item (Dash Hopes). Only compare on priority passes.
        let top = g
            .stack
            .last()
            .filter(|_| matches!(&next, Action::Pass))
            .map(|i| i.source);
        let countered = g
            .stack
            .last()
            .filter(|s| {
                n == "Consign to Memory" && g.obj(s.source).card.name == n && s.card.is_some()
            })
            .and_then(|s| {
                let Target::Object(obj) = *s.targets.first()?.first()? else {
                    return None;
                };
                let idx = g.stack_index_of(obj)?;
                let source = g.stack[idx].source;
                witnesses
                    .iter()
                    .position(|w| w.0 == source)
                    .map(|pos| (pos, obj, plus(&g, source)))
            });
        let watched = witnesses.iter_mut().find(|w| Some(w.0) == top);
        let before = watched
            .as_ref()
            .map(|w| (plus(&g, w.0), g.player(w.1).life));
        let len = g.stack.len();
        if trace {
            eprintln!(
                "{}:{:?} {:?} {next:?}",
                n,
                p,
                g.stack
                    .iter()
                    .map(|i| (i.source, g.obj(i.source).card.name.as_str(), i.controller))
                    .collect::<Vec<_>>()
            );
        }
        g.submit(p, next).map_err(|e| format!("resolve {e:?}"))?;
        if let (Some(w), Some((counter, hp))) = (watched, before) {
            if g.stack.len() < len && !g.stack.iter().any(|i| i.source == w.0) && w.3 == 0 {
                let now = plus(&g, w.0);
                if now != counter + 1 {
                    return Err(format!("counter expected {} got {now}", counter + 1));
                }
                if w.2 && g.player(w.1).life != hp + 1 {
                    return Err("regent life mismatch".into());
                }
                w.3 += 1;
            }
        }
        // A replicate copy can legally counter a witness's ability. Check
        // both its exact stack identity and the absence of its counter.
        if let Some((pos, obj, initial)) = countered {
            if g.stack.len() + 2 == len && g.stack_index_of(obj).is_none() {
                let w = &mut witnesses[pos];
                assert_eq!(plus(&g, w.0), initial);
                assert_eq!(w.3, 0);
                w.3 = 2;
            }
        }
    }
    Err("decision limit".into())
}

fn plus(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}

#[test]
fn run() {
    let Some(path) = std::env::var_os("MTGB_CAST_PLAN") else {
        return;
    };
    let mut db = practice::catalog_db(&[]);
    let mut out = std::io::BufWriter::new(
        std::fs::File::create(std::env::var_os("MTGB_CAST_REPORT").unwrap()).unwrap(),
    );
    let mut failed = 0;
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let mut result =
            json!({"name":row["name"],"seats":row["seats"],"key":row["key"],"stage":"setup"});
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            play(&mut db, &row, &mut result)
        })) {
            Ok(Ok(())) => result["stage"] = json!("checked"),
            Ok(Err(e)) => result["error"] = json!(e),
            Err(e) => {
                result["panic"] = json!(e
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| e.downcast_ref::<&str>().copied())
                    .unwrap_or("assertion")
                    .chars()
                    .take(700)
                    .collect::<String>())
            }
        }
        if result["stage"] != "checked" {
            failed += 1
        }
        writeln!(out, "{result}").unwrap();
        out.flush().unwrap();
    }
    assert_eq!(failed, 0, "cast interactions failed");
}

// A failed four-seat branch paid for the spell with an opposing Hydra.
// Exercise the entire legal-action set, not only one seeded selection.
#[test]
fn scarscale_cannot_pay_with_an_opposing_creature() {
    let mut db = practice::catalog_db(&[]);
    let spell = "Scarscale Ritual";
    for actor in [PlayerId(0), C] {
        for own in [false, true] {
            let mut lands = vec!["Island", "Swamp", "Forest"];
            if own {
                lands.push("Runeclaw Bear");
            }
            let plan = json!({"fixture":{"players":[
                {"life":40,"hand":[spell],"battlefield":lands,"library":vec!["Forest";20]},
                {"life":40,"hand":["Island"],"battlefield":["Managorger Hydra"],"library":vec!["Island";20]}
            ]}});
            let mut g = context(&mut db, &plan, spell, actor);
            let id = g.player(actor).hand[0];
            let actions: Vec<_> = g
                .legal_actions_of_card(actor, id)
                .into_iter()
                .filter(|a| matches!(a,Action::Cast { card, .. } if *card == id))
                .collect();
            let menu = practice::menu(&g, &Selection::default(), false).unwrap();
            assert_eq!(
                menu.choices
                    .iter()
                    .any(|v| v.key == format!("card:{}", id.0 + 1)),
                own
            );
            assert_eq!(!actions.is_empty(), own);
            if !own {
                continue;
            }
            let bear = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == actor && g.obj(c).card.name == "Runeclaw Bear")
                .unwrap();
            for a in &actions {
                let Action::Cast { choices, .. } = a else {
                    unreachable!()
                };
                assert_eq!(choices.cost_picks, vec![vec![bear]]);
            }
            let deck = g.player(actor).library.len();
            crate::payment::submit(&mut g, actor, actions[0].clone()).unwrap();
            assert_eq!(g.obj(bear).counters.get(&CounterKind::M1M1), Some(&1));
            for &c in &g.battlefield {
                if g.obj(c).controller != actor {
                    assert!(!g.obj(c).counters.contains_key(&CounterKind::M1M1));
                }
            }
            settle(&mut g).unwrap();
            assert_eq!(g.player(actor).library.len(), deck - 2);
            assert_eq!(g.player(actor).hand.len(), 2);
        }
    }
}
