fn more_check(row: &Value, db: &mut CardDb, n: &str, i: usize, mut t: T) {
    let counter = |t: &T, k: &str| {
        t.g.obj(t.id(A, n))
            .counters
            .get(&mtg_engine::card::CounterKind::Named(k.into()))
            .copied()
            .unwrap_or(0)
    };
    match i {
        11 => {
            for (x, y) in [(0, 0), (1, 1), (0, 1), (1, 0)] {
                let mut u = t.clone();
                u.play(Action::cast(u.held(n), vec![]));
                for k in [x, y] {
                    u.until(|g| {
                        matches!(
                            g.pending(),
                            Decision::PickOptions {
                                purpose: Purpose::ChooseEffect,
                                ..
                            }
                        )
                    });
                    u.play(Action::PickOptions { picks: vec![k] });
                }
                u.until(quiet);
                let host = u.id(A, n);
                assert_eq!(u.g.obj(host).def.activated.len(), 1);
                let which = if x == y { x } else { 2 };
                u.activate(
                    n,
                    if which == 0 {
                        Choices::targets(vec![vec![P(D)]])
                    } else {
                        Default::default()
                    },
                );
                assert_eq!(u.g.player(D).life, if which == 0 { 18 } else { 20 });
                assert_eq!(u.g.player(A).life, if which == 1 { 23 } else { 20 });
                assert_eq!(u.g.player(A).hand.len(), if which == 2 { 2 } else { 1 });
            }
        }
        28 => {
            t.rig(2);
            t.rig(5);
            t.cast(n, vec![]);
            let c = t.id(A, n);
            t.pt(c, 2, 5);
            t.phase(B, Step::Main1);
            t.pt(c, 2, 5)
        }
        30 => {
            t.cast(n, vec![]);
            let host = t.id(A, n);
            let mut totals = std::collections::BTreeSet::new();
            for k in [0, 1] {
                let mut u = t.clone();
                let before = u.g.player(A).pool.counts().iter().sum::<u32>();
                u.play(Action::ActivateMana {
                    source: host,
                    index: 0,
                    color: None,
                });
                u.until(|g| {
                    matches!(
                        g.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::CoinCall,
                            ..
                        }
                    )
                });
                u.play(Action::PickOptions { picks: vec![k] });
                u.until(quiet);
                totals.insert(u.g.player(A).pool.counts().iter().sum::<u32>() + 1 - before);
            }
            assert_eq!(totals, std::collections::BTreeSet::from([0, 2]));
            t.dev(DevOp::Tap {
                card: host,
                tapped: true,
            });
            t.play(Action::Activate {
                source: host,
                index: 0,
                choices: Choices::targets(vec![vec![P(B)]]),
            });
            t.until(quiet);
            assert!(!t.g.obj(host).tapped);
            assert_eq!(t.g.player(B).hand.len(), 0);
            t.play(Action::Activate {
                source: host,
                index: 1,
                choices: Choices {
                    x: 3,
                    ..Default::default()
                },
            });
            t.until(quiet);
            t.pt(host, 3, 3);
            assert!(t.g.chars(host).types.has_subtype("Construct"));
            t.phase(B, Step::Main1);
            assert!(!t.g.is_creature(host));
        }
        35 => {
            assert_eq!(row["variants"].as_object().unwrap().len(), 3);
            t.cast(n, vec![]);
            t.assembled(1);
            let host = t.id(A, n);
            t.pt(host, 3, 1);
            t.kill(host);
            t.assembled(2);
            let h = t.id(A, n);
            t.pt(h, 4, 2);
            t.kill(h);
            assert_eq!(t.num(A, n), 0);
            db.add_custom_card(row["variants"]["UST/82c"].as_str().unwrap());
            let mut u = fixture(db, n, i, true);
            u.rig(2);
            u.rig(6);
            u.cast(n, vec![]);
            let h = u.id(A, n);
            u.pt(h, 3, 2);
            assert_eq!(u.num(A, "Goblin Token"), 4);
            u.phase(B, Step::Main1);
            u.phase(A, Step::Main1);
            u.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            let v = u.id(A, BEAR);
            u.play(Action::DeclareAttackers {
                attackers: vec![(h, P(B)), (v, P(B))],
            });
            u.until(quiet);
            u.pt(v, 3, 2);
            db.add_custom_card(row["variants"]["UST/82d"].as_str().unwrap());
            let mut w = fixture(db, n, i, true);
            w.put(db, A, GRIZ, Library);
            w.rig(4);
            w.play(Action::cast(w.held(n), vec![]));
            w.until(|g| g.cast_window().is_some());
            let cast =
                w.g.legal_actions(A)
                    .into_iter()
                    .find(|x| matches!(x, Action::Cast { .. }))
                    .unwrap();
            w.play(cast);
            w.until(quiet);
            w.pt(w.id(A, n), 3, 3);
            assert_eq!(w.num(A, GRIZ), 1);
            assert_eq!(w.g.player(B).life, 16);
            assert_eq!(w.g.player(C).life, 20);
            let mut z = fixture(db, n, i, true);
            z.put(db, A, "Goblin Blastronauts", Hand);
            z.cast("Goblin Blastronauts", vec![]);
            z.put(db, A, GRIZ, Library);
            z.rig(6);
            z.rig(3);
            z.play(Action::cast(z.held(n), vec![]));
            z.until(|g| g.cast_window().is_some());
            let cast =
                z.g.legal_actions(A)
                    .into_iter()
                    .find(|x| matches!(x, Action::Cast { .. }))
                    .unwrap();
            z.play(cast);
            z.until(|g| {
                quiet(g)
                    || matches!(
                        g.pending(),
                        Decision::PickTargets {
                            purpose: Purpose::TriggerTargets,
                            min: 0,
                            ..
                        }
                    )
            });
            assert!(!quiet(&z.g), "copied trigger must offer a new target");
            z.play(Action::PickTargets {
                targets: vec![P(C)],
            });
            z.until(quiet);
            assert_eq!(z.g.player(B).life, 14);
            assert_eq!(z.g.player(C).life, 17);
            db.add_custom_card(row["script"].as_str().unwrap());
        }
        37 | 58 => {
            t.cast(n, vec![]);
            let h = t.id(A, n);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.rig(5);
            t.atk(h);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(B).life, if i == 37 { 14 } else { 13 });
            assert_eq!(t.g.player(D).life, 20);
        }
        42 => {
            let mut idx = mtg_engine::interact::NameIndex::default();
            for k in [F, BEAR, ROCK] {
                idx.faces
                    .extend(mtg_engine::interact::NameFacts::from_script(
                        &db.script_text(k).unwrap(),
                    ));
            }
            t.g.set_name_index(Arc::new(idx));

            t.put(db, D, BEAR, Hand);
            t.put(db, C, BEAR, Graveyard);
            t.play(Action::cast(t.held(n), vec![]));
            t.until(|g| matches!(g.pending(), Decision::NameCard { .. }));
            let mut u = t.g.clone();
            assert!(u.submit(A, Action::NameCard { name: F.into() }).is_err());
            t.play(Action::NameCard { name: BEAR.into() });
            t.until(quiet);
            for c in &t.g.objects {
                if c.def.name == BEAR {
                    assert_eq!(c.zone, Gone);
                }
            }
            for p in ALL {
                assert_eq!(t.num(p, ROCK), 1);
            }
        }
        44 => {
            t.cast(n, vec![]);
            for p in ALL {
                assert!(t.g.player(p).library.is_empty());
                assert_eq!(t.g.player(p).hand.len(), 21);
                assert_eq!(t.g.hand_size_limit(p), None);
            }
            let mut u = t.g.clone();
            assert!(u
                .submit(A, Action::cast(t.held(SHOCK), vec![P(B)]))
                .is_err());
            t.phase(B, Step::Main1);
            assert!(!t.g.player(B).lost);
            t.kill(t.id(A, n));
            assert_eq!(t.g.alive(), ALL);
            for p in ALL {
                assert!(t.g.player(p).hand.is_empty());
                assert!(t.g.player(p).graveyard.is_empty());
                assert_eq!(t.g.player(p).library.len(), if p == A { 23 } else { 22 });
            }
        }
        45 => {
            t.cast(n, vec![]);
            t.opened(1);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            t.put(db, A, F, Battlefield);
            let h = t.g.player(A).hand.len();
            t.rig(1);
            t.rig(6);
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::DieModify,
                        ..
                    }
                )
            });
            let mut u = t.clone();
            u.play(Action::PickOptions { picks: vec![] });
            u.until(quiet);
            assert_eq!(u.g.player(A).hand.len(), h + 1);
            assert!(!u.g.obj(u.id(A, F)).tapped);
            t.play(Action::PickOptions { picks: vec![0] });
            t.until(quiet);
            assert_eq!(t.g.player(A).hand.len(), h + 2);
            assert!(t.g.obj(t.id(A, F)).tapped);
            t.dev(DevOp::Mana {
                player: A,
                colors: vec![3],
                amount: 15,
            });
            t.put(db, A, "Steamfloggery", Hand);
            t.rig(1);
            t.play(Action::cast(t.held("Steamfloggery"), vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickOptions { .. }));
            assert!(matches!(
                t.g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::ChooseSprocket,
                    ..
                }
            ));
            t.until(quiet);
            t.assembled(1)
        }
        47 => {
            for yes in [true, false] {
                let mut u = t.clone();
                u.yes = yes;
                u.play(Action::PlayLand {
                    card: u.held(n),
                    back: false,
                });
                u.until(quiet);
                assert_eq!(u.num(A, n), usize::from(yes));
                if yes {
                    let c = u.id(A, n);
                    assert!(u.g.obj(c).tapped);
                    for k in [
                        "Plains",
                        "Island",
                        "Swamp",
                        "Mountain",
                        "Forest",
                        "Cave",
                        "Gate",
                        "Locus",
                        "Mine",
                        "Power-Plant",
                        "Urza's",
                    ] {
                        assert!(u.g.chars(c).types.has_subtype(k), "{k}")
                    }
                }
            }
        }
        57 => {
            for v in 0..=2 {
                let mut u = t.clone();
                u.play(Action::cast(u.held(n), vec![]));
                u.until(|g| matches!(g.pending(), Decision::PickNumber { min: 0, max: 2, .. }));
                u.play(Action::PickNumber { n: v });
                u.until(quiet);
                assert_eq!(counter(&u, "SHOE"), v);
                u.pt(u.id(A, n), 3 + v, 3 + v);
            }
        }
        61 => {
            for (x, y) in [(1, 1), (2, 1), (6, 6), (5, 6), (3, 4), (3, 3)] {
                let mut u = t.clone();
                u.rig(x);
                u.rig(y);
                u.cast(n, vec![]);
                let total = x + y;
                if matches!(total, 2 | 3 | 12) {
                    assert_eq!(u.num(A, n), 0);
                    continue;
                }
                if total == 6 {
                    let mut w = u.clone();
                    w.rig(2);
                    w.rig(5);
                    w.phase(B, Step::Main1);
                    w.phase(A, Step::Main1);
                    assert_eq!(w.num(A, n), 0);
                    u.rig(1);
                    u.rig(5);
                    u.phase(B, Step::Main1);
                    u.phase(A, Step::Main1);
                    assert_eq!(u.num(A, n), 1);
                }
                u.rig(2);
                u.rig(5);
                u.phase(B, Step::Main1);
                u.phase(A, Step::Main1);
                assert_eq!(u.num(A, n), 1);
            }
        }
        74 => {
            t.put(db, A, F, Battlefield);
            for rolls in [
                vec![1],
                vec![2],
                vec![3],
                vec![4],
                vec![5],
                vec![6, 6, 2, 3, 5],
            ] {
                let mut u = t.clone();
                for &v in &rolls {
                    u.rig(v);
                }
                u.cast(n, vec![]);
                assert_eq!(u.num(A, F), usize::from(!rolls.contains(&3)));
                for p in ALL {
                    assert_eq!(
                        u.num(p, ROCK),
                        usize::from(!rolls.contains(&2) && !rolls.contains(&4))
                    );
                    assert_eq!(u.num(p, BEAR), usize::from(!rolls.contains(&4)));
                    assert_eq!(u.g.player(p).life, if rolls.contains(&4) { 17 } else { 20 });
                    assert_eq!(
                        u.g.player(p).hand.len(),
                        if rolls.contains(&5) { 7 } else { 1 }
                    );
                }
            }
        }
        77 => {
            t.rig(2);
            t.cast(n, vec![]);
            assert_eq!(counter(&t, "FUNK"), 2);
            for count in [1, 0] {
                t.phase(B, Step::Main1);
                t.phase(A, Step::Main1);
                assert_eq!(counter(&t, "FUNK"), count);
            }
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            assert_eq!(t.num(A, n), 0)
        }
        _ => unreachable!(),
    }
}

fn rare_check(db: &mut CardDb, n: &str, i: usize, mut t: T) {
    let a = t.id(A, BEAR);
    let b = t.id(B, BEAR);
    match i {
        5 => {
            t.cast(n, vec![]);
            let h = t.id(A, n);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.atk(h);
            assert!(!t.g.can_block(b, h));
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(B).life, 20 - t.g.card_view(h).power.unwrap());
        }
        34 => {
            t.play(Action::cast(t.held(n), vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickNumber { .. }));
            t.play(Action::PickNumber { n: 2 });
            t.until(quiet);
            let rock = t.id(B, ROCK);
            t.aim = vec![O(rock)];
            t.put(db, A, ROCK, Hand);
            t.cast(ROCK, vec![]);
            t.pt(rock, 1, 1);
            t.put(db, A, DRAKE, Hand);
            t.cast(DRAKE, vec![]);
            t.pt(rock, 2, 2);
            t.phase(B, Step::Main1);
            t.pt(rock, 1, 1);
        }
        41 => {
            let k = "Elvish Visionary";
            let scripts = [k, BEAR, DRAKE, F].map(|v| db.script_text(v).unwrap());
            let cards = CardDb::from_texts(scripts.iter().map(String::as_str));
            t.g.set_card_library(Arc::new(mtg_engine::db::CardLibrary::new(cards)));
            t.cast(n, vec![]);
            let gear = t.id(A, n);
            t.play(Action::Activate {
                source: gear,
                index: 0,
                choices: Choices::targets(vec![vec![O(a)]]),
            });
            t.until(|g| matches!(g.pending(), Decision::NameCard { .. }));
            let mut u = t.g.clone();
            assert!(u
                .submit(A, Action::NameCard { name: DRAKE.into() })
                .is_err());
            t.play(Action::NameCard { name: k.into() });
            t.until(quiet);
            t.pt(a, 1, 1);
            assert_eq!(t.g.obj(a).def.name, k);
            t.kill(gear);
            t.pt(a, 2, 2);
            assert_eq!(t.g.obj(a).def.name, BEAR);
        }
        82 => {
            t.cast(n, vec![]);
            let h = t.id(A, n);
            for (p, step) in [
                (A, Step::Upkeep),
                (A, Step::Draw),
                (D, Step::End),
                (D, Step::Main2),
                (D, Step::BeginCombat),
                (D, Step::Main1),
                (D, Step::Upkeep),
                (D, Step::Draw),
                (C, Step::End),
            ] {
                t.phase(p, step);
                assert!(t.g.turn <= 10);
            }
            t.kill(h);
            t.phase(D, Step::Main1);
            assert_eq!(t.g.turn, 11);
        }
        _ => unreachable!(),
    }
}
fn pool_check(db: &mut CardDb, n: &str, i: usize, mut t: T) {
    let a = t.id(A, BEAR);
    let b = t.id(B, BEAR);
    let pay = |w: &mut T| {
        w.dev(DevOp::Mana {
            player: A,
            colors: vec![0, 1, 2, 3, 4, 5],
            amount: 9,
        })
    };
    let cast_copy = |w: &mut T| {
        w.until(|g| {
            matches!(
                g.pending(),
                Decision::PickTargets {
                    purpose: Purpose::CastTargets,
                    ..
                }
            )
        });
        w.play(Action::PickTargets {
            targets: vec![P(B)],
        });
        w.until(quiet);
    };
    match i {
        4 | 12 => {
            let mut g = Game::new(4, 226);
            for p in ALL {
                g.create_card(p, db.get(if p == A { n } else { F }).unwrap(), Library);
            }
            let spell = g.create_card(A, db.get(SHOCK).unwrap(), Sideboard);
            let creature = g.create_card(A, db.get(BEAR).unwrap(), Sideboard);
            g.create_card(A, db.get(F).unwrap(), Sideboard);
            g.create_card(B, db.get(BEAR).unwrap(), Sideboard);
            for p in ALL {
                for _ in 0..5 {
                    g.create_card(p, db.get(F).unwrap(), Library);
                }
            }
            g.set_fixed_opening_hand(A, vec![n.into()]);
            g.start(A, 1);
            t.g = g;
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::ChooseCard,
                        ..
                    }
                )
            });
            let chosen = if i == 4 { spell } else { creature };
            let Decision::PickCards {
                player,
                options,
                min,
                max,
                ..
            } = t.g.pending()
            else {
                unreachable!()
            };
            assert_eq!((player, options, min, max), (A, vec![chosen], 0, 1));
            let mut u = t.clone();
            u.play(Action::PickCards { cards: vec![] });
            u.phase(A, Step::Main1);
            assert!(u.g.player(A).exile.is_empty());
            t.play(Action::PickCards {
                cards: vec![chosen],
            });
            t.phase(A, Step::Main1);
            let ex = t.g.player(A).exile[0];
            assert_eq!(t.g.obj(ex).moved_from, Some(chosen));
            for p in ALL {
                for _ in 0..4 {
                    t.put(db, p, F, Library);
                }
            }
            pay(&mut t);
            t.play(Action::cast(t.held(n), vec![]));
            if i == 4 {
                cast_copy(&mut t);
                assert_eq!(t.g.player(B).life, 18);
                assert_eq!(t.g.player(A).exile, vec![ex]);
                assert_eq!(t.zone_count(A, Graveyard, SHOCK), 0)
            } else {
                t.until(quiet);
                t.phase(B, Step::Main1);
                t.phase(A, Step::Main1);
                pay(&mut t);
                let mut v = t.g.clone();
                assert!(v
                    .submit(
                        A,
                        Action::Activate {
                            source: t.id(A, n),
                            index: 0,
                            choices: Choices {
                                x: 1,
                                cost_picks: vec![vec![ex]],
                                ..Default::default()
                            }
                        }
                    )
                    .is_err());
                t.activate(
                    n,
                    Choices {
                        x: 2,
                        cost_picks: vec![vec![ex]],
                        ..Default::default()
                    },
                );
                let tok = t.id(A, BEAR);
                assert!(t.g.obj(tok).token);
                t.pt(tok, 2, 2);
                assert_eq!(t.g.player(A).exile, vec![ex]);
            }
        }
        7 => {
            t.cast(n, vec![]);

            let host = t.id(A, n);
            let be = "Beeble Token";
            let loyalty = |t: &T| {
                t.g.obj(host)
                    .counters
                    .get(&mtg_engine::card::CounterKind::loyalty())
                    .copied()
                    .unwrap_or(0)
            };
            assert_eq!(t.num(A, be), 4);
            assert_eq!(loyalty(&t), 4);
            let chosen = t.id(A, be);
            assert!(t.g.can_block(b, chosen));
            t.activate(n, Choices::targets(vec![vec![O(chosen)]]));
            assert_eq!(loyalty(&t), 5);
            assert_eq!(t.num(A, be), 5);
            assert!(!t.g.can_block(b, chosen));
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            let h = t.g.player(A).hand.len();
            t.play(Action::Activate {
                source: host,
                index: 1,
                choices: Choices::default(),
            });
            t.until(quiet);
            assert_eq!(t.g.player(A).hand.len(), h + 1);
            assert_eq!(loyalty(&t), 4);
            assert_eq!(t.num(A, be), 4);
            t.kill(t.id(A, be));
            assert_eq!(loyalty(&t), 3);
            t.dev(DevOp::Counters {
                card: host,
                kind: mtg_engine::card::CounterKind::loyalty(),
                delta: 2,
            });
            assert_eq!(t.num(A, be), 5);
        }
        36 => {
            t.cast(n, vec![]);
            t.opened(1);
            t.put(db, A, "Steamfloggery", Hand);
            t.rig(6);
            t.rig(2);
            let mut u = t.clone();
            u.yes = false;
            u.cast("Steamfloggery", vec![]);
            u.assembled(6);
            t.cast("Steamfloggery", vec![]);
            t.assembled(8);
            let mut u = fixture(db, n, 80, true);
            u.cast(n, vec![]);
            u.phase(B, Step::Main1);
            u.phase(A, Step::Upkeep);
            u.rig(6);
            u.rig(6);
            u.rig(2);
            u.phase(A, Step::Main1);
            assert_eq!(u.num(A, "Treasure Token"), 4);
        }
        46 => {
            t.cast(n, vec![]);
            let source = t.id(A, n);
            t.cast(SHOCK, vec![P(B)]);
            t.opened(1);
            assert_eq!(t.g.player(B).life, 18);
            let att = t.id(A, ATTR);
            let shock = *t.g.player(A).graveyard.last().unwrap();
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            t.rig(1);
            t.phase(A, Step::Main1);
            pay(&mut t);
            let mut u = t.g.clone();
            assert!(u
                .submit(
                    A,
                    Action::Activate {
                        source,
                        index: 0,
                        choices: Choices {
                            x: 2,
                            targets: vec![vec![O(shock)]],
                            ..Default::default()
                        }
                    }
                )
                .is_err());
            t.activate(
                n,
                Choices {
                    x: 1,
                    targets: vec![vec![O(shock)]],
                    ..Default::default()
                },
            );
            assert_eq!(t.zone_count(A, Exile, SHOCK), 1);
            assert_eq!(
                t.g.obj(att)
                    .counters
                    .get(&mtg_engine::card::CounterKind::Named("MIDWAY".into())),
                Some(&1)
            );
            t.kill(source);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            t.rig(6);
            cast_copy(&mut t);
            assert_eq!(t.g.player(B).life, 16);
            assert_eq!(t.zone_count(A, Exile, SHOCK), 1);
            t.opened(1);
            t.kill(att);
            t.visit(6);
            assert_eq!(t.g.player(B).life, 16);
        }
        76 => {
            let blockers = ["Merfolk Windrobber", "Soul Warden"].map(|name| {
                t.put(db, B, name, Battlefield);
                let id = t.id(B, name);
                assert!(t.g.can_block(id, a));
                id
            });
            t.cast(n, vec![]);
            t.activate(n, Choices::targets(vec![vec![O(a)]]));
            t.pt(a, 4, 4);
            for id in blockers {
                assert!(!t.g.can_block(id, a));
            }
            assert!(t.g.can_block(b, a));
            t.rig(20);
            t.rig(7);
            t.atk(a);
            t.phase(A, Step::Main2);
            assert_eq!(t.num(A, "Dragon Token"), 2);
            let d = t.id(A, "Dragon Token");
            t.pt(d, 4, 4);
            assert!(t.has(d, Keyword::Flying));
            assert!(t.g.table_is_gold(d));
            t.kill(t.id(A, n));
            t.pt(a, 2, 2);
            for id in blockers {
                assert!(t.g.can_block(id, a));
            }
        }
        _ => unreachable!(),
    }
}
