use super::*;

fn generated(g: &Game) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token)
        .collect()
}

fn through(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if stop(g) {
            return;
        }
        let (who, act) = scenario::default_answer(g).unwrap();
        g.submit(who, act).unwrap();
    }
    panic!("phase timeout {:?}", g.pending())
}

fn combat(g: &mut Game, kind: &str) {
    let id = generated(g)[0];
    let haste = matches!(kind, "cats" | "vampire");
    let turn = g.turn + if haste { 0 } else { 2 };
    through(g, |s| {
        s.turn == turn && matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
    through(g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    if kind == "fire" {
        assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 1, 0, 0]);
    }
    if kind == "wurm" {
        let mut blocked = g.clone();
        let guard = find(g, B, "Module Spirit3");
        blocked
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(guard, id)],
                },
            )
            .unwrap();
        through(&mut blocked, |s| s.step == Step::Main2);
        assert_eq!(blocked.player(B).life, 21 - stats(g, id)[0]);
    }
    if kind == "dragon" {
        let fly = find(g, B, "Ornithopter");
        assert!(g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(fly, id)]
                }
            )
            .is_err());
    }
    g.submit(B, Action::DeclareBlockers { blocks: vec![] })
        .unwrap();
    if kind == "dragon" {
        through(g, |s| {
            matches!(s.pending(), Decision::PickTargets { .. }) || s.step == Step::Main2
        });
        let Decision::PickTargets { options, .. } = g.pending() else {
            panic!("no dragon trigger")
        };
        let relic = find(g, B, RELIC);
        assert!(
            options.contains(&Target::Object(relic))
                && options.contains(&Target::Object(find(g, B, "Ornithopter")))
        );
        assert!(!options.contains(&Target::Object(find(g, A, RELIC))));
        g.submit(
            A,
            Action::PickTargets {
                targets: vec![Target::Object(relic)],
            },
        )
        .unwrap();
        through(g, |s| s.step == Step::Main2);
        assert_eq!(g.obj(relic).controller, A);
        assert_eq!(g.obj(relic).owner, B);
        assert_eq!(g.player(B).life, 14);
        return;
    }
    through(g, |s| s.step == Step::Main2);
    match kind {
        "fire" => assert_eq!(g.player(A).pool.counts(), [0; 6]),
        "wurm" => assert_eq!(g.player_counter(B, &CounterKind::Named("POISON".into())), 1),
        "decayed" => assert!(!g.battlefield.contains(&id)),
        "cats" | "vampire" => {
            if kind == "vampire" {
                assert_eq!((g.player(A).life, g.player(B).life), (23, 17));
            }
            assert!(g.battlefield.contains(&id));
            through(g, |s| s.turn > turn);
            assert!(generated(g).is_empty());
        }
        _ => panic!(),
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing, kind: &str, price: &str) {
    for grave in [false, true] {
        let cost = if grave {
            price.split(':').next().unwrap()
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let mana = token_mana::lands(&cost.replace('X', "2"));
        let build = |db: &mut CardDb, lands: &[&str], active: u32| {
            let mut board = lands.to_vec();
            if kind == "cats" && grave {
                board.extend(["Mountain", "Mountain"]);
            }
            board.extend(["Module Spirit3", "Limited Goblin", RELIC]);
            let mut yard = vec![
                "Memnite", "Memnite", "Shock", "Shock", "Forest", "Forest", "Forest",
            ];
            let mut hand = vec!["Limited Damage"];
            if grave {
                yard.insert(0, p.name);
            } else {
                hand.insert(0, p.name);
            }
            let cfg = json!({"name":p.name,"players":[{"hand":hand,"graveyard":yard,"battlefield":board,"library":vec!["Island";10]},
        {"hand":["Module Counter"],"battlefield":[RELIC,"Module Spirit3","Ornithopter"],"library":vec!["Swamp";10]}],"start":{"turn":4,"active":active,"phase":"main1"}});
            scenario::build(db, &serde_json::from_value(cfg).unwrap()).unwrap()
        };
        let action = |g: &Game| {
            let mut act = cast(g, grave, None);
            if let Action::Cast { choices, .. } = &mut act {
                if kind == "cats" {
                    choices.x = 2;
                }
                if kind == "cats" && grave {
                    choices.sacrifice = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| g.obj(id).card.name == "Mountain")
                        .take(2)
                        .collect();
                }
                if kind == "cobble" {
                    choices.x = 1;
                    choices.sacrifice = vec![find(g, A, "Limited Goblin")];
                }
            }
            act
        };
        let mut short = build(db, &mana[1..], 0);
        if !(grave && kind == "cats") {
            assert!(
                short.submit(A, action(&short)).is_err(),
                "{} {grave} short",
                p.name
            );
        }
        let mut away = build(db, &mana, 1);
        away.submit(B, Action::Pass).unwrap();
        assert_eq!(
            away.submit(A, action(&away)).is_ok(),
            p.script.contains("Types:Instant"),
            "{} timing",
            p.name
        );
        let mut g = build(db, &mana, 0);
        let act = action(&g);
        if grave && kind == "glory" {
            for trimmed in [4, 5] {
                let mut reduced = build(db, &mana[trimmed..], 0);
                reduced.add_commander(A, db.get("Module Multi").unwrap());
                reduced.add_commander(A, db.get("Module Spirit4").unwrap());
                reduced.add_commander(B, db.get("Module Spirit8").unwrap());
                assert_eq!(
                    reduced.submit(A, action(&reduced)).is_ok(),
                    trimmed == 4,
                    "commander discount {trimmed}"
                );
            }
        }
        if kind == "wurm" {
            for poison in [2, 3] {
                let mut other = g.clone();
                other.players[1]
                    .counters
                    .insert(CounterKind::Named("POISON".into()), poison);
                other.players[0]
                    .counters
                    .insert(CounterKind::Named("POISON".into()), 4);
                let source = if grave {
                    other.player(A).graveyard[0]
                } else {
                    other.player(A).hand[0]
                };
                let filter = mtg_engine::card::filter::valid::ValidExpr::parse(
                    "Player.Opponent+counters_GE3_POISON",
                )
                .unwrap();
                let plain = mtg_engine::card::Amount::CountValid(filter);
                assert_eq!(
                    other.eval_amount(&plain, source, A, 0, &Default::default()),
                    i32::from(poison == 3)
                );
                other.submit(A, act.clone()).unwrap();
                resolve(&mut other);
                assert_eq!(generated(&other).len(), if poison == 3 { 2 } else { 1 });
            }
        }
        if kind == "cobble" || kind == "cats" {
            let mut zero = g.clone();
            zero.submit(A, cast(&g, grave, None)).unwrap();
            resolve(&mut zero);
            assert!(generated(&zero).is_empty());
            if kind == "cobble" || grave {
                let mut invalid = act.clone();
                if let Action::Cast { choices, .. } = &mut invalid {
                    choices.x = 2;
                    choices.sacrifice = vec![choices.sacrifice[0]; 2];
                }
                assert!(g.clone().submit(A, invalid).is_err());
            }
        }
        g.submit(A, act).unwrap();
        let mut counter = g.clone();
        counter.submit(A, Action::Pass).unwrap();
        counter
            .submit(
                B,
                Action::cast(
                    counter.player(B).hand[0],
                    vec![Target::Object(counter.stack[0].source)],
                ),
            )
            .unwrap();
        resolve(&mut counter);
        destination(&counter, p, grave);
        assert_eq!(counter.battlefield, g.battlefield);
        assert_eq!(counter.player(A).life, 20);
        resolve(&mut g);
        destination(&g, p, grave);
        match kind {
            "cats" | "vampire" | "wurm" | "fire" | "dragon" | "decayed" => combat(&mut g, kind),
            "cobble" => assert_eq!(stats(&g, generated(&g)[0]), [2, 2, 0]),
            "spirits" => {
                let bonus = i32::from(grave);
                assert_eq!(
                    stats(&g, find(&g, A, "Module Spirit3")),
                    [1 + bonus, 1 + bonus, bonus]
                );
                assert_eq!(stats(&g, find(&g, B, "Module Spirit3")), [1, 1, 0]);
            }
            "otter" | "storm" => {
                let id = generated(&g)[0];
                let pt = stats(&g, id)[0];
                g.submit(
                    A,
                    Action::cast(g.player(A).hand[0], vec![Target::Player(B)]),
                )
                .unwrap();
                if kind == "otter" {
                    resolve(&mut g);
                    assert_eq!(stats(&g, id)[0], pt + 1);
                }
                resolve(&mut g);
                assert_eq!(stats(&g, id)[0], pt + 1);
                through(&mut g, |s| s.turn == 5);
                assert_eq!(stats(&g, id)[0], pt + i32::from(kind == "storm"));
            }
            "spider" => {
                let spider = generated(&g)[0];
                through(&mut g, |s| {
                    s.turn == 5 && matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                let fly = find(&g, B, "Ornithopter");
                g.submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(fly, Target::Player(A))],
                    },
                )
                .unwrap();
                through(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                g.submit(
                    A,
                    Action::DeclareBlockers {
                        blocks: vec![(spider, fly)],
                    },
                )
                .unwrap();
            }
            _ => assert!(!generated(&g).is_empty()),
        }
    }
}
