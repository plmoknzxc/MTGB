//! Conditions which cannot be inferred from an ordinary main-phase cast.
use super::*;

fn build(fx: Value) -> Game {
    mtg_engine::scenario::build(
        &mut practice::catalog_db(&[]),
        &serde_json::from_value(fx).unwrap(),
    )
    .unwrap()
}
fn attack(g: &mut Game, attacker: PlayerId, defender: PlayerId, creatures: &[&str]) {
    until(
        g,
        |s| matches!(s.pending(),Decision::DeclareAttackers{player,..} if player==attacker),
    );
    let attackers = creatures
        .iter()
        .map(|n| (find(g, n), Target::Player(defender)))
        .collect();
    submit(g, Action::DeclareAttackers { attackers });
    until(g, |s| {
        matches!(s.pending(), Decision::Priority { player: A, .. })
    });
}
fn combat(r: &Value, life: bool) {
    let mut fx = r["fixture"].clone();
    if life {
        fx["start"]["active"] = json!(1)
    }
    let mut g = build(fx);
    if life {
        attack(&mut g, B, A, &[FOE, FLY])
    } else {
        attack(&mut g, A, B, &[BEAR])
    }
    let mut baseline = g.clone();
    let id = g.player(A).hand[0];
    submit(&mut g, Action::cast(id, vec![]));
    settle(&mut g);
    if life {
        assert_eq!(g.player(A).life, 46)
    }
    for s in [&mut baseline, &mut g] {
        until(s, |x| x.step == Step::Main2 && settled(x));
    }
    if life {
        assert_eq!((baseline.player(A).life, g.player(A).life), (34, 40))
    } else {
        assert_eq!((baseline.player(B).life, g.player(B).life), (38, 40))
    }
}
fn storm(r: &Value) {
    let mut fx = r["fixture"].clone();
    fx["players"][0]["hand"] = json!([name(r), ROCK, ROCK]);
    let mut g = build(fx);
    prepare(&mut g, r);
    for _ in 0..2 {
        let id = g.player(A).hand[1];
        submit(&mut g, Action::cast(id, vec![]));
        settle(&mut g);
    }
    let src = g.player(A).hand[0];
    submit(&mut g, Action::cast(src, vec![]));
    for _ in 0..60 {
        if settled(&g) {
            break;
        }
        let action = match g.pending() {
            Decision::PickCards { options, .. } => Action::PickCards {
                cards: vec![options[0]],
            },
            Decision::PickOptions { .. } => Action::PickOptions { picks: vec![0] },
            Decision::PickTargets { options, .. } => Action::PickTargets {
                targets: vec![options[0]],
            },
            _ => mtg_engine::scenario::default_answer(&g).unwrap().1,
        };
        submit(&mut g, action);
    }
    assert!(settled(&g));
    match name(r) {
        "Haze of Rage" => assert_eq!(stats(&g, find(&g, BEAR)), (5, 2)),
        "Dragonstorm" => assert_eq!(count(&g, &g.battlefield, "Shivan Dragon"), 3),
        "Radstorm" => assert_eq!(stats(&g, find(&g, ROCK)), (6, 6)),
        "All of History, All at Once" => assert_eq!(
            g.obj(find(&g, ROCK))
                .counters
                .get(&CounterKind::Named("TIME".into())),
            Some(&5)
        ),
        _ => unreachable!(),
    }
}
fn miracle(r: &Value) {
    let n = name(r);
    let mut fx = r["fixture"].clone();
    fx["players"][0]["hand"] = json!([]);
    fx["players"][0]["library"][0] = json!(n);
    fx["players"][0]["battlefield"] = match n {
        "Banishing Stroke" => json!(["Plains"]),
        "Reforge the Soul" => json!(["Mountain", "Mountain"]),
        _ => json!(["Island", "Island"]),
    };
    let mut h = build(fx);
    until(&mut h, |s| {
        matches!(
            s.pending(),
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            }
        )
    });
    submit(&mut h, Action::PickOptions { picks: vec![0] });
    until(&mut h, |s| s.cast_window().is_some());
    let id = h.cast_window().unwrap().card;
    let mut no = h.clone();
    submit(&mut no, Action::Pass);
    assert!(no.player(A).hand.contains(&id));
    let m = practice::menu(&h, &Selection::default(), false).unwrap();
    assert!(m.message.contains("奇迹") && m.choices.iter().any(|c| c.key == "yes"));
    let ai = practice::bot(&h, A);
    assert!(matches!(&ai,Action::Cast{card,choices} if *card==id&&choices.alt.is_some()));
    submit(&mut h, ai);
    settle(&mut h);
    match n {
        "Reforge the Soul" => assert_eq!(h.player(A).hand.len(), 7),
        "Banishing Stroke" => assert_eq!(h.obj(h.player(B).library[0]).card.name, FOE),
        _ => assert_eq!(next(&h).active, A),
    }
}
pub(super) fn verify(g: &Game, r: &Value) {
    if matches!(
        name(r),
        "Banishing Stroke" | "Reforge the Soul" | "Temporal Mastery"
    ) {
        miracle(r);
    }
    match name(r) {
        "Shattering Spree" | "Gleeful Sabotage" => copies(g, name(r)),
        "Ichor Slick" | "Just the Wind" | "Malevolent Whispers" | "Terminal Agony" => discarded(r),
        "Shivan Meteor" => {
            let mut h = g.clone();
            let id = h.player(A).hand[0];
            let action = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, action);
            let ex = h.player(A).exile[0];
            assert_eq!(
                h.obj(ex).counters.get(&CounterKind::Named("TIME".into())),
                Some(&2)
            );
            offer(&mut h, name(r), false);
            assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1);
        }
        "Spitting Image" => {
            let mut fx = r["fixture"].clone();
            fx["players"][0]["graveyard"] = json!([name(r)]);
            fx["players"][0]["hand"] = json!(["Shock", "Forest"]);
            let mut h = build(fx);
            let id = h.player(A).graveyard[0];
            let action = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut h, action);
            settle(&mut h);
            assert_eq!(count(&h, &h.player(A).graveyard, "Forest"), 1);
            assert_eq!(count(&h, &h.player(A).graveyard, name(r)), 1);
            assert_eq!(count(&h, &h.battlefield, FOE), 2);
        }
        "Skewer the Critics" => {
            let mut fx = r["fixture"].clone();
            fx["players"][0]["hand"] = json!([name(r), "Shock"]);
            fx["players"][0]["battlefield"] = json!(["Mountain", "Mountain"]);
            let mut h = build(fx);
            let id = h.player(A).hand[0];
            assert!(h.legal_actions_of_card(A, id).is_empty());
            let shock = h.player(A).hand[1];
            submit(&mut h, Action::cast(shock, vec![Target::Player(B)]));
            settle(&mut h);
            let alt=h.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.alt.is_some()&&choices.targets==vec![vec![Target::Player(B)]])).unwrap();
            submit(&mut h, alt);
            settle(&mut h);
            assert_eq!(h.player(B).life, 35);
        }
        "Blessed Reversal" => combat(r, true),
        "Constant Mists" => combat(r, false),
        "Haze of Rage" | "Dragonstorm" | "Radstorm" | "All of History, All at Once" => {
            storm(r);
        }
        "Void Rend" => {
            let mut fx = r["fixture"].clone();
            fx["players"][1]["battlefield"] = json!([FOE, "Island", "Island"]);
            fx["players"][1]["hand"] = json!(["Counterspell"]);
            let mut h = build(fx);
            let id = h.player(A).hand[0];
            let target = find(&h, FOE);
            submit(&mut h, Action::cast(id, vec![Target::Object(target)]));
            until(&mut h, |s| {
                matches!(s.pending(), Decision::Priority { player: B, .. })
            });
            let response = h
                .legal_actions_of_card(B, h.player(B).hand[0])
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut h, response);
            settle(&mut h);
            assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1);
        }
        "Crashing Tide" => {
            let mut h = g.clone();
            until(&mut h, |s| {
                s.active == B && matches!(s.pending(), Decision::Priority { player: A, .. })
            });
            let id = h.player(A).hand[0];
            let target = find(&h, FOE);
            submit(&mut h, Action::cast(id, vec![Target::Object(target)]));
            settle(&mut h);
            assert_eq!(count(&h, &h.player(B).hand, FOE), 1);
        }
        _ => (),
    }
}

// A spell queued by a keyword must be independently declinable. Exercise
// both responses before following the actual spell to its destination.
fn offer(g: &mut Game, n: &str, decline_to_yard: bool) {
    until(g, |s| s.cast_window().is_some());
    let id = g.cast_window().unwrap().card;
    assert_eq!(g.obj(id).card.name, n);
    let mut no = g.clone();
    submit(&mut no, Action::Pass);
    settle(&mut no);
    let p = no.player(A);
    assert_eq!(
        count(
            &no,
            if decline_to_yard {
                &p.graveyard
            } else {
                &p.exile
            },
            n
        ),
        1
    );
    let mut a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. }))
        .unwrap();
    if let Action::Cast { choices, .. } = &mut a {
        if !choices.targets.is_empty() {
            choices.targets = vec![vec![Target::Object(find(g, FOE))]];
        }
    }
    submit(g, a);
    for _ in 0..60 {
        if settled(g) {
            break;
        }
        let action = if let Some(w) = g.cast_window() {
            g.legal_actions_of_card(A, w.card)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap()
        } else {
            mtg_engine::scenario::default_answer(g).unwrap().1
        };
        submit(g, action)
    }
    assert_eq!(count(g, &g.player(A).graveyard, n), 1);
}
pub(super) fn after(g: &Game, r: &Value) {
    let n = name(r);
    match n {
        "Surreal Memoir" | "Into the Time Vortex" => {
            let mut h = g.clone();
            offer(&mut h, n, false);
            if n == "Surreal Memoir" {
                assert_eq!(
                    count(&h, &h.player(A).hand, "Shock")
                        + count(&h, &h.player(A).hand, "Lightning Bolt"),
                    2
                )
            } else {
                assert_eq!(h.battlefield.len(), g.battlefield.len() + 1)
            }
        }
        "Shenanigans" => {
            let mut h = g.clone();
            until(&mut h, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: Purpose::Dredge,
                        ..
                    }
                )
            });
            let id = h.player(A).graveyard[0];
            submit(&mut h, Action::PickCards { cards: vec![id] });
            settle(&mut h);
            assert_eq!(count(&h, &h.player(A).hand, n), 1);
            assert_eq!(h.player(A).library.len(), 19);
        }
        _ => (),
    }
}
fn discarded(r: &Value) {
    let n = name(r);
    let mut fx = r["fixture"].clone();
    fx["players"][0]["battlefield"]
        .as_array_mut()
        .unwrap()
        .push(json!("Pulsating Illusion"));
    let mut h = build(fx);
    let id = find(&h, "Pulsating Illusion");
    let a = h
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    submit(&mut h, a);
    offer(&mut h, n, true);
    match n {
        "Ichor Slick" => assert_eq!(stats(&h, find(&h, FOE)), (1, 1)),
        "Just the Wind" => assert_eq!(count(&h, &h.player(B).hand, FOE), 1),
        "Terminal Agony" => assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1),
        "Malevolent Whispers" => assert_eq!(h.obj(find(&h, FOE)).controller, A),
        _ => unreachable!(),
    }
}
fn copies(g: &Game, n: &str) {
    let mut h = g.clone();
    let id = h.player(A).hand[0];
    let mut a = Action::cast(id, vec![Target::Object(find(&h, "Bone Saw"))]);
    if let Action::Cast { choices, .. } = &mut a {
        if n == "Shattering Spree" {
            choices.times = 1
        } else {
            choices.optional_costs = vec![0];
            let mut s = Selection {
                payment: Some(a.clone()),
                ..Default::default()
            };
            for unit in ["Grizzly Bears", BEAR] {
                let m = practice::menu(&h, &s, false).unwrap();
                assert!(!m.choices.iter().any(|c| c.key == "ok"));
                let id = find(&h, unit);
                assert!(m
                    .choices
                    .iter()
                    .any(|c| matches!(c.answer,Answer::Toggle(x) if x==id)));
                s.cards.push(id);
            }
            let m = practice::menu(&h, &s, false).unwrap();
            a = m
                .choices
                .into_iter()
                .find_map(|c| {
                    if let Answer::Submit(a) = c.answer {
                        Some(a)
                    } else {
                        None
                    }
                })
                .unwrap();
        }
    }
    submit(&mut h, a);
    until(&mut h, |s| {
        matches!(s.pending(), Decision::PickTargets { .. })
    });
    let id = find(&h, "Ornithopter");
    submit(
        &mut h,
        Action::PickTargets {
            targets: vec![Target::Object(id)],
        },
    );
    settle(&mut h);
    assert_eq!(count(&h, &h.player(B).graveyard, "Bone Saw"), 1);
    assert_eq!(count(&h, &h.player(B).graveyard, "Ornithopter"), 1);
}
