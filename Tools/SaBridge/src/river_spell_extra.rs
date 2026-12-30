//! Alternate casts checked independently from the ordinary player path.
use super::*;
pub(super) fn check(g: &Game, r: &Value) {
    walker(r);
    let k = i(r);
    let mut h = g.clone();
    let id = h.player(A).hand[0];
    let n = name(r);
    match k {
        5 | 20 => {
            let mut x = variant(r, |v| {
                v[0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("Rod of Ruin"))
            });
            let card = x.player(A).hand[0];
            let discounted = |g: &Game| {
                g.legal_actions_of_card(A, card)
                    .into_iter()
                    .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()))
            };
            assert!(discounted(&x).is_none());
            let rod = find(&x, "Rod of Ruin");
            let shot=x.legal_actions_of_card(A,rod).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==[vec![Target::Player(B)]])).unwrap();
            submit(&mut x, shot);
            settle(&mut x);
            let a = discounted(&x).unwrap();
            submit(&mut x, a);
            settle(&mut x);
            assert_eq!(count(&x, &x.player(A).graveyard, n), 1);
        }
        9 | 84 | 105 | 70 => {
            let a = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("foretell or suspend");
            submit(&mut h, a);
            settle(&mut h);
            let hidden = h.player(A).exile[0];
            assert!(h.legal_actions_of_card(A, hidden).is_empty());
            if k != 70 {
                until(&mut h, |s| {
                    s.active == A && s.turn > g.turn && s.step == Step::Main1 && settled(s)
                });
                let cast = h
                    .legal_actions_of_card(A, hidden)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .expect("foretold");
                submit(&mut h, cast);
                settle(&mut h);
                assert_eq!(count(&h, &h.player(A).graveyard, n), 1);
            } else {
                assert_eq!(
                    h.obj(hidden).counters[&CounterKind::Named("TIME".into())],
                    10
                );
            }
        }
        52 => {
            h.set_deck_note(
                A,
                n,
                mtg_engine::deck_notes::DeckNote {
                    numbers: vec![1, 3, 2],
                    ..Default::default()
                },
            );
            let t = find(&h, FOE);
            submit(&mut h, Action::cast(id, vec![Target::Object(t)]));
            settle(&mut h);
            assert_eq!(h.obj(t).damage, 3);
        }
        24 | 25 | 44 | 50 | 80 | 122 => {
            let a = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("hand ability");
            let mut who = None;
            if let Action::Activate { choices, .. } = &a {
                if let Some(Target::Object(t)) = choices.targets.iter().flatten().next() {
                    who = Some(*t)
                }
            }
            submit(&mut h, a);
            settle(&mut h);
            assert_eq!(count(&h, &h.player(A).graveyard, n), 1);
            if matches!(k, 24 | 44) {
                assert_eq!(
                    h.obj(who.unwrap()).counters[&CounterKind::P1P1],
                    if k == 24 { 1 } else { 2 }
                );
            } else {
                assert_eq!(h.player(A).hand.len(), 1);
            }
        }
        39 | 58 => {
            let t = find(&h, FOE);
            let mut cast = Action::cast(
                id,
                vec![if k == 39 {
                    Target::Object(t)
                } else {
                    Target::Player(B)
                }],
            );
            if let Action::Cast { choices, .. } = &mut cast {
                if k == 39 {
                    choices.kicked = true
                } else {
                    choices.modes = vec![1]
                }
            }
            submit(&mut h, cast);
            settle(&mut h);
            if k == 39 {
                assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1);
            } else {
                assert_eq!(stats(&h, t), (3, 3))
            }
        }
        71 | 74 | 88 | 94 => splice(r),
        8 | 15 | 17 | 41 | 53 | 76 | 109 | 116 | 117 => optional(r),
        32 | 48 | 56 | 78 | 123 => grave(r),
        _ => {}
    }
}
fn splice(r: &Value) {
    let k = i(r);
    let mut h = variant(r, |v| {
        v[0]["hand"] = json!(["Desperate Ritual", name(r)]);
        v[0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .push(json!("Savannah Lions"));
    });
    let host = h.player(A).hand[0];
    let extra = h.player(A).hand[1];
    let mut cast = Action::cast(host, vec![]);
    assert_eq!(practice::splice_pool(&h, A, &cast), [extra]);
    let target = find(&h, FOE);
    let white = find(&h, "Savannah Lions");
    if let Action::Cast { choices, .. } = &mut cast {
        choices.splice.push(extra);
        if k != 71 {
            choices.targets.push(vec![Target::Object(target)])
        }
        if k == 74 {
            choices.cost_picks.push(vec![white])
        }
    }
    submit(&mut h, cast);
    settle(&mut h);
    assert_eq!(h.player(A).hand, [extra]);
    match k {
        71 => assert_eq!(stats(&h, target), (2, 2)),
        74 => assert!(
            h.obj(white).tapped
                && kw(&h, target, Keyword::FirstStrike)
                && stats(&h, target) == (5, 4)
        ),
        88 => assert_eq!(stats(&h, target), (6, 6)),
        94 => assert!(kw(&h, target, Keyword::Flying)),
        _ => unreachable!(),
    }
}
fn optional(r: &Value) {
    let k = i(r);
    let mut g = variant(r, |v| {
        let f = v[0]["battlefield"].as_array_mut().unwrap();
        f.push(json!("Swamp"));
    });
    let id = g.player(A).hand[0];
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if !choices.optional_costs.is_empty()&& !choices.targets.iter().flatten().any(|t|*t==Target::Player(A)))).expect("optional");
    let m = practice::menu(
        &g,
        &Selection {
            hand_menu: Some(id),
            ..Default::default()
        },
        false,
    )
    .unwrap();
    assert!(m.choices.len() >= 3, "optional {}", m.message);
    submit(&mut g, a);
    if k == 76 {
        for _ in 0..20 {
            if settled(&g) {
                break;
            }
            let action = match g.pending() {
                Decision::PickCards { options, .. } => Action::PickCards {
                    cards: vec![options[0]],
                },
                _ => mtg_engine::scenario::default_answer(&g).unwrap().1,
            };
            submit(&mut g, action)
        }
    }
    settle(&mut g);
    let p = g.player(A);
    let b = g.player(B);
    match k {
        8 | 41 | 116 | 117 => {
            assert_eq!(count(&g, &p.hand, name(r)), 1);
            if k == 41 {
                assert_eq!(p.life, 37);
            }
            if k == 117 {
                assert_eq!(b.hand.len(), 2);
            }
        }
        15 => assert_eq!(p.library.len(), 16),
        17 => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).card.name == "Walking Corpse" && g.obj(id).tapped)
                .count(),
            2
        ),
        53 => assert_eq!(p.hand.len(), 2),
        76 => assert_eq!(p.hand.len(), 2),
        109 => assert_eq!(b.library.len() + p.library.len(), 27),
        _ => unreachable!(),
    }
}
fn grave(r: &Value) {
    let k = i(r);
    let mut g = variant(r, |v| {
        v[0]["hand"] = json!([]);
        v[0]["graveyard"] = json!([
            name(r),
            "Shock",
            "Forest",
            "Plains",
            "Forest",
            "Forest",
            "Forest"
        ]);
        if k == 32 {
            v[0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!(BEAR));
        }
    });
    let id = g.player(A).graveyard[0];
    let mut s = Selection::default();
    let choice = |s: &Selection, key: &str| {
        let m = practice::menu(&g, s, false).unwrap();
        m.choices
            .into_iter()
            .find(|c| c.key == key)
            .unwrap_or_else(|| panic!("missing {key} {}", m.message))
            .answer
    };
    let key = |id: ObjectId| format!("card:{}", id.0 + 1);
    let mut result = choice(&s, &key(id));
    if let Answer::Aim(source, alt) = result {
        s.aiming = Some((source, alt));
        let target = match k {
            32 => key(find(&g, FOE)),
            48 => "player:2".into(),
            123 => key(find(&g, "Colossal Dreadmaw")),
            _ => panic!("unexpected aim"),
        };
        result = choice(&s, &target);
    }
    if let Answer::Pay(cost) = result {
        s = Selection {
            payment: Some(cost),
            ..Default::default()
        };
        s.cards = match k {
            32 => vec![find(&g, BEAR)],
            48 => g.player(A).graveyard[1..4].to_vec(),
            56 => g.player(A).graveyard[1..6].to_vec(),
            _ => panic!("unexpected cost"),
        };
        result = choice(&s, "ok");
    }
    let Answer::Submit(a) = result else {
        panic!("grave cast")
    };
    submit(&mut g, a);
    settle(&mut g);
    let p = g.player(A);
    match k {
        32 => assert_eq!(
            (count(&g, &p.hand, BEAR), count(&g, &g.player(B).hand, FOE)),
            (1, 1)
        ),
        48 => assert_eq!((g.player(B).life, p.exile.len()), (38, 3)),
        56 => assert_eq!((p.hand.len(), p.exile.len()), (1, 5)),
        78 => assert_eq!(p.library.len(), 17),
        123 => assert_eq!(count(&g, &g.player(B).graveyard, "Colossal Dreadmaw"), 1),
        _ => unreachable!(),
    }
    if matches!(k, 32 | 78 | 123) {
        assert_eq!(count(&g, &p.exile, name(r)), 1);
    }
}
fn walker(r: &Value) {
    let n = name(r);
    let search = match n {
        "Dovin's Dismissal" => "Dovin, Architect of Law",
        "Gideon's Battle Cry" => "Gideon, the Oathsworn",
        "Liliana's Scorn" => "Liliana, Death Mage",
        "Liberating Combustion" => "Chandra, Pyrogenius",
        _ => return,
    };
    // Only the name and zone are relevant. This fixture is not a playable printing.
    let mut db = practice::catalog_db(&[]);
    if db.script_text(search).is_none() {
        db.add_custom_card(&format!(
            "Name:{search}\nTypes:Legendary Planeswalker\nLoyalty:4"
        ));
    }
    for zone in ["library", "graveyard"] {
        let mut fx = r["fixture"].clone();
        fx["players"][0][zone] = json!([search, "Forest"]);
        let mut g =
            mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
        prepare(&mut g, r);
        let source = g.player(A).hand[0];
        let targets = if i(r) == 54 {
            vec![]
        } else {
            vec![Target::Object(find(&g, FOE))]
        };
        submit(&mut g, Action::cast(source, targets));
        for _ in 0..10 {
            if settled(&g) {
                break;
            }
            let decision = match g.pending() {
                Decision::PickCards { options, .. } => {
                    let pick = *options
                        .iter()
                        .find(|&&id| g.obj(id).card.name == search)
                        .unwrap();
                    Action::PickCards { cards: vec![pick] }
                }
                Decision::PickOptions { .. } => Action::PickOptions { picks: vec![0] },
                _ => Action::Pass,
            };
            submit(&mut g, decision)
        }
        assert!(settled(&g));
        assert_eq!(
            count(&g, &g.player(A).hand, search),
            1,
            "{search} from {zone}"
        );
    }
}
