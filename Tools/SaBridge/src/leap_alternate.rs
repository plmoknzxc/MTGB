//! Cast modes which change the origin, cost or legal targets of a spell.
use super::super::super::{card, views, LibraryMemory};
use super::*;
fn fixture(r: &Value, poor: bool) -> Game {
    let n = name(r);
    let i = idx(r);
    let mut fx = r["fixture"].clone();
    let p = &mut fx["players"][0];
    let count = match i {
        2 | 16 => 5,
        18 | 29 => 4,
        11 | 14 => 1,
        12 => 7,
        33 => 2,
        _ => unreachable!(),
    };
    let mut field = vec![
        match i {
            12 => "Swamp",
            18 => "Plains",
            _ => "Mountain",
        };
        count - usize::from(poor)
    ];
    field.push(ROCK);
    if matches!(i, 11 | 33) {
        field.push("Pulsating Illusion");
    }
    p["battlefield"] = json!(field);
    p["hand"] = match i {
        12 => json!([]),
        29 => json!(["Shock", "Forest"]),
        _ => json!([n]),
    };
    p["graveyard"] = if matches!(i, 12 | 29) {
        json!([n])
    } else {
        json!([])
    };
    p["library"] = json!([BEAR, "Island", "Plains", "Swamp", "Forest", BEAR]);
    fx["players"][1]["battlefield"] = if i == 2 {
        json!(["Ornithopter", "Bone Saw", BEAR])
    } else {
        json!([FOE])
    };
    let mut db = practice::catalog_db(&[]);
    mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap()
}
fn offer(g: &mut Game, i: usize) -> ObjectId {
    if matches!(i, 11 | 33) {
        let c = find(g, "Pulsating Illusion");
        let a = g
            .legal_actions_of_card(A, c)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(g, a);
        until(g, |s| s.cast_window().is_some());
        g.cast_window().unwrap().card
    } else if matches!(i, 12 | 29) {
        g.player(A).graveyard[0]
    } else {
        g.player(A).hand[0]
    }
}
pub(super) fn verify(r: &Value) {
    let i = idx(r);
    if !matches!(i, 2 | 11 | 12 | 14 | 16 | 18 | 29 | 33) {
        return;
    }
    let mut g = fixture(r, true);
    if matches!(i, 11 | 33) {
        let c = find(&g, "Pulsating Illusion");
        let a = g
            .legal_actions_of_card(A, c)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut g, a);
        settle(&mut g);
        assert!(g.cast_window().is_none());
        assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
        return;
    }
    let id = offer(&mut g, i);
    for a in g.legal_actions_of_card(A, id) {
        assert!(
            matches!(&a,Action::Cast{choices,..} if matches!(i,2|16)&&choices.alt.is_none()&&!choices.kicked),
            "{} underpaid {a:?}",
            name(r)
        );
    }
}
pub(super) fn activate(r: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let i = idx(r);
    if !matches!(i, 2 | 11 | 12 | 14 | 16 | 18 | 29 | 33) {
        return;
    }
    let mut g = fixture(r, false);
    let src = offer(&mut g, i);
    let mut ids = practice::Printings::default();
    let mut mem = LibraryMemory::default();
    let mut sel = Selection::default();
    let key = r["key"].as_str().unwrap();
    let n = name(r);
    ids.set_fixture(src, key);
    let mut done = false;
    for tick in 0..12 {
        let m = practice::menu(&g, &sel, false).unwrap();
        let at_window = g.cast_window().is_some();
        if at_window && sel.aiming.is_none() && matches!(i, 11 | 14 | 33) {
            let mut ai = g.clone();
            let a = practice::bot(&ai, A);
            assert!(matches!(&a, Action::Cast { .. }), "{n} missed cast {a:?}");
            submit(&mut ai, a);
            settle(&mut ai);
            if i == 33 {
                assert_eq!(count(&ai, &ai.player(B).graveyard, FOE), 1)
            } else {
                assert_eq!(ai.player(B).life, 37);
            }
            let mut skip = g.clone();
            submit(&mut skip, Action::Pass);
            settle(&mut skip);
            assert_eq!(
                count(
                    &skip,
                    if i == 14 {
                        &skip.player(A).exile
                    } else {
                        &skip.player(A).graveyard
                    },
                    n
                ),
                1
            );
        }
        let pos = m
            .choices
            .iter()
            .position(|c| {
                if sel.aiming.is_some() {
                    return if i == 33 {
                        c.key == format!("card:{}", find(&g, FOE).0 + 1)
                    } else {
                        c.key == "player:2"
                    };
                }
                if at_window {
                    return c.key == "yes";
                }
                if tick == 0 {
                    return c.key == format!("card:{}", src.0 + 1);
                }
                match &c.answer {
                    Answer::Toggle(id) => sel.cards.is_empty() && g.obj(*id).card.name == "Forest",
                    Answer::Submit(Action::Cast { choices, .. }) => {
                        if i == 29 {
                            !sel.cards.is_empty()
                        } else {
                            choices.alt.is_some()
                        }
                    }
                    Answer::Submit(Action::Activate { .. }) => i == 14,
                    Answer::Aim(_, true) => i == 16,
                    _ => false,
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{n} {tick} {} {:?}",
                    m.message,
                    m.choices
                        .iter()
                        .map(|c| (&c.key, &c.label))
                        .collect::<Vec<_>>()
                )
            });
        if sel.hand_menu.is_some() {
            let keyword = match i {
                2 | 18 => "超载",
                14 => "延缓",
                16 => "增幅",
                _ => unreachable!(),
            };
            assert!(m.choices[pos].label.contains(keyword));
        }
        if sel.payment.is_some() {
            assert!(m.message.contains("弃一张地牌"));
            assert!(!m
                .choices
                .iter()
                .any(|c| matches!(c.answer,Answer::Toggle(id) if g.obj(id).card.name=="Shock")));
        }
        if at_window && sel.aiming.is_none() {
            assert!(m.message.contains(match i {
                14 => "延缓",
                29 => "倾曳",
                _ => "疯魔",
            }));
        }
        let seq = frames.len() + 1;
        let mut view = views(&g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let mut opts = Vec::new();
        for c in &m.choices {
            let mut opt = json!({"id":c.key,"label":c.label});
            if let Answer::Toggle(id) = c.answer {
                opt["card"] = card(&g, &ids, &g.card_view_for(id, A), "Hand");
                opt["selected"] = json!(sel.cards.contains(&id));
            } else if sel.hand_menu.is_some() {
                match c.answer {
                    Answer::Submit(Action::Activate { .. }) => {
                        opt["faceKind"] = json!("activation")
                    }
                    Answer::Aim(_, true) | Answer::Submit(Action::Cast { .. }) => {
                        opt["faceKind"] = json!("alternative")
                    }
                    _ => (),
                }
            }
            opts.push(opt);
        }
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"requestId":seq,"options":opts,"minCount":1,"maxCount":1});
        let op = if m.kind == "InputPassPriority" {
            if g.obj(src).zone == Zone::Graveyard {
                "activate"
            } else {
                "cast"
            }
        } else if sel.payment.is_some() || sel.aiming.is_some() {
            "target"
        } else {
            "mode"
        };
        if op != "cast" {
            let id = sel
                .aiming
                .map(|x| x.0)
                .or_else(|| g.cast_window().map(|w| w.card))
                .unwrap_or(src);
            req["sourceCardId"] = json!(id.0 + 1);
            req["sourceCard"] = card(
                &g,
                &ids,
                &g.card_view_for(id, A),
                match g.obj(id).zone {
                    Zone::Exile => "Exile",
                    Zone::Graveyard => "Graveyard",
                    _ => "Hand",
                },
            );
        }
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"option":m.choices[pos].key,"key":key,"operation":op}}));
        if let Some(v) = replies.get(seq - 1) {
            assert_eq!(v["name"], n);
            assert_eq!(v["seq"], seq);
            assert_eq!(v["key"], key);
            assert_eq!(v["index"], pos);
            assert_eq!(v["error"], "");
            assert_eq!(v["calls"], 1);
        }
        match m.choices[pos].answer.clone() {
            Answer::HandMenu(hand_menu) => {
                sel = Selection {
                    hand_menu,
                    ..Default::default()
                }
            }
            Answer::Aim(id, alt) => {
                sel = Selection {
                    aiming: Some((id, alt)),
                    ..Default::default()
                }
            }
            Answer::Pay(a) => {
                sel = Selection {
                    payment: Some(a),
                    ..Default::default()
                }
            }
            Answer::Toggle(id) => sel.cards.push(id),
            Answer::Submit(a) => {
                let offer = matches!(a, Action::Activate { .. }) || i == 29 && !at_window;
                mem.submit(&mut g, &mut ids, A, a).unwrap();
                if offer {
                    if i == 14 {
                        assert_eq!(g.player(A).exile.len(), 1);
                        let ex = g.player(A).exile[0];
                        assert_eq!(
                            g.obj(ex).counters.get(&CounterKind::Named("TIME".into())),
                            Some(&1)
                        );
                    }
                    until(&mut g, |s| s.cast_window().is_some());
                    sel = Selection::default();
                    continue;
                }
                settle(&mut g);
                done = true;
                break;
            }
            _ => panic!("bad branch {n}"),
        }
    }
    assert!(done);
    let p = g.player(A);
    let b = g.player(B);
    assert_eq!(
        count(&g, if i == 12 { &p.exile } else { &p.graveyard }, n),
        1
    );
    match i {
        2 => {
            assert_eq!(
                count(&g, &b.graveyard, "Bone Saw") + count(&g, &b.graveyard, "Ornithopter"),
                2
            );
            find(&g, ROCK);
            find(&g, BEAR);
        }
        11 | 14 => assert_eq!(b.life, 37),
        12 | 33 => assert_eq!(count(&g, &b.graveyard, FOE), 1),
        16 => assert_eq!(b.life, 36),
        18 => {
            assert_eq!(count(&g, &b.graveyard, FOE), 1);
            assert_eq!(count(&g, &p.graveyard, ROCK), 1);
        }
        29 => {
            find(&g, BEAR);
            assert_eq!(count(&g, &p.graveyard, "Forest"), 1);
        }
        _ => unreachable!(),
    }
}
