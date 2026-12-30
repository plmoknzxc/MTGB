// Resolve real spells on two independent boards per boundary. Never derive expected results from the worker.
fn settle179(g: &mut Game) {
    until(g, |s| {
        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
    });
}
fn transition179(db: &mut CardDb, p: &Printing, ev: &str, who: &str, effect: &str) {
    for yes in [false, true] {
        let mut field = ["Island", "Forest", "Mountain", "Swamp", "Plains"].repeat(3);
        field.extend(["Gigantosaurus", "Runeclaw Bear", "Memnite"]);
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
      {"battlefield":field,"hand":[p.name,"Memnite","Bone Saw",if ev=="leaveyard"{"Module Exile"}else{"Island"},if matches!(ev,"lands"|"sacrifice"|"drain"|"sweep"){"Module Kill"}else{"Forest"},"Forest"],"graveyard":["Holy Day","Island"],"library":vec!["Forest";16]},
      {"hand":["Swamp","Forest"],"graveyard":["Holy Day"],"battlefield":["Runeclaw Bear","Island","Memnite","Forest","Mountain","Bone Saw","Gigantosaurus"],"library":vec!["Island";16]}],
      "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let hand = g.player(A).hand.clone();
        let h = find(&g, "Gigantosaurus", A);
        let x = find(&g, "Runeclaw Bear", B);
        let l = find(&g, "Island", B);
        let small = find(&g, "Memnite", A);
        let yard = g.player(A).graveyard[0];
        let rival = g.player(B).graveyard[0];
        let id = hand[0];
        let targets = match who {
            "b" => vec![Target::Player(B)],
            "h" => vec![Target::Object(h)],
            "l" => vec![Target::Object(l)],
            "x" => vec![Target::Object(x)],
            _ => vec![],
        };
        let copies = if yes && ev == "storm" { 2 } else { 0 };
        for &c in hand.iter().skip(1).take(copies) {
            g.submit(A, Action::cast(c, vec![])).unwrap();
            settle179(&mut g);
        }
        let old = g.clone();
        let mut cast = Action::cast(id, targets.clone());
        if ev == "sacrifice" {
            assert!(g.check_action(A, &cast).is_err());
            if let Action::Cast { choices, .. } = &mut cast {
                choices.cost_picks = vec![vec![small]];
            }
        }
        g.submit(A, cast).unwrap();
        if ev == "sacrifice" {
            assert_eq!(g.battlefield.len() + 1, old.battlefield.len());
        }
        match ev {
            "storm" => {
                let mut changes = 0;
                let mut searches = 0;
                assert_eq!(g.stack.len(), 1 + usize::from(copies > 0));
                for _ in 0..40 {
                    match g.pending() {
                        Decision::Priority { .. } if g.stack.is_empty() => break,
                        Decision::PickTargets {
                            options, player: A, ..
                        } => {
                            let new = match who {
                                "l" => Target::Object(find(&g, ["Forest", "Mountain"][changes], B)),
                                "x" => {
                                    Target::Object(find(&g, ["Bone Saw", "Memnite"][changes], B))
                                }
                                "b" if changes == 0 => Target::Player(A),
                                _ => targets[0],
                            };
                            assert!(options.contains(&new));
                            changes += 1;
                            g.submit(A, Action::PickTargets { targets: vec![new] })
                                .unwrap();
                        }
                        Decision::PickCards {
                            player: A, options, ..
                        } => {
                            assert_eq!(effect, "fetch");
                            searches += 1;
                            g.submit(
                                A,
                                Action::PickCards {
                                    cards: vec![options[0]],
                                },
                            )
                            .unwrap();
                        }
                        _ => step(&mut g),
                    }
                }
                assert!(g.stack.is_empty());
                assert_eq!(changes, if targets.is_empty() { 0 } else { copies });
                let n = (copies + 1) as i32;
                let to_me = i32::from(yes);
                match effect {
                    "gain" => assert_eq!(g.player(A).life, 20 + 3 * n),
                    "burn" => assert_eq!(
                        (g.player(A).life, g.player(B).life),
                        (20 - to_me, 20 - n + to_me)
                    ),
                    "drain" => assert_eq!(
                        (g.player(A).life, g.player(B).life),
                        (20 + 2 * (n - to_me), 20 - 2 * (n - to_me))
                    ),
                    "mill" => {
                        for (side, m) in [(A, to_me), (B, n - to_me)] {
                            assert_eq!(
                                old.player(side).library.len() - g.player(side).library.len(),
                                3 * m as usize
                            );
                        }
                    }
                    "damage" => assert_eq!(g.obj(h).damage, n),
                    "buff" => {
                        assert_eq!(state(&g, h), (10 + n, 10 + 2 * n, 0));
                        until(&mut g, |s| s.turn == 6);
                        assert_eq!(state(&g, h), (10, 10, 0));
                    }
                    "fetch" => {
                        assert_eq!(searches, n);
                        assert_eq!(g.player(A).hand.len(), old.player(A).hand.len() + copies);
                    }
                    "destroy" | "bounce" => {
                        assert_eq!(old.battlefield.len() - g.battlefield.len(), n as usize);
                        if effect == "destroy" {
                            assert_eq!(g.player(B).graveyard.len(), 1 + n as usize)
                        } else {
                            assert_eq!(g.player(B).hand.len(), 2 + n as usize)
                        }
                    }
                    s if s.starts_with("tk") => assert_eq!(
                        g.battlefield.iter().filter(|&&i| g.obj(i).token).count(),
                        n as usize * if s.starts_with("tk2") { 2 } else { 1 }
                    ),
                    _ => panic!("{effect}"),
                }
            }
            "rebound" => {
                for i in 1..=2 {
                    settle179(&mut g);
                    let a = g.player(A);
                    assert_eq!(a.exile.len(), usize::from(i == 1));
                    if i == 2 {
                        assert!(a.graveyard.iter().any(|&o| g.obj(o).card.name == p.name));
                    }
                    match effect {
                        "buff" => assert_eq!(state(&g, h), (12, 12, 0)),
                        "touch" => {
                            assert_eq!(state(&g, h), (12, 10, 0));
                            assert!(has(&g, h, "Deathtouch"));
                        }
                        "blink" => {
                            assert_ne!(find(&g, "Gigantosaurus", A), h);
                            assert_eq!(g.battlefield.len(), old.battlefield.len());
                        }
                        "anthem" => {
                            assert_eq!(state(&g, h), (12, 11, 0));
                            assert_eq!(state(&g, small), (3, 2, 0));
                            assert_eq!(state(&g, x), (2, 2, 0));
                        }
                        "burn" => assert_eq!(g.player(B).life, 20 - 2 * i),
                        "bounce" => assert_eq!(g.player(B).hand.len(), if i == 1 { 3 } else { 5 }),
                        s if s.starts_with("tk") => assert_eq!(
                            g.battlefield.iter().filter(|&&o| g.obj(o).token).count(),
                            i as usize
                        ),
                        _ => panic!("{effect}"),
                    }
                    if i == 2 {
                        break;
                    }
                    until(&mut g, |s| s.cast_window().is_some());
                    assert_eq!(g.turn, 7);
                    let card = g.cast_window().unwrap().card;
                    assert!(g.player(A).exile.contains(&card));
                    if !yes {
                        g.submit(A, Action::Pass).unwrap();
                        until(&mut g, |s| s.turn >= 9 && s.step == Step::Main1);
                        assert!(g.player(A).exile.contains(&card));
                        break;
                    }
                    let aim = match who {
                        "h" => Some(Target::Object(find(&g, "Gigantosaurus", A))),
                        "x" => Some(Target::Object(find(&g, "Bone Saw", B))),
                        "b" => Some(Target::Player(B)),
                        _ => None,
                    };
                    let act=g.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().next()==aim.as_ref())).unwrap();
                    g.submit(A, act).unwrap();
                    assert!(g.battlefield.iter().all(|&o| !g.obj(o).tapped));
                }
            }
            "opt" => {
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::PickTargets { .. })
                });
                let Decision::PickTargets {
                    player: A,
                    options,
                    min: 0,
                    max: 1,
                    ..
                } = g.pending()
                else {
                    panic!()
                };
                let pick = if effect == "bounce" { small } else { yard };
                assert!(options.contains(&Target::Object(pick)));
                assert_eq!(options.contains(&Target::Object(rival)), effect == "exile");
                assert!(!options.contains(&Target::Object(x)));
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: if yes {
                            vec![Target::Object(pick)]
                        } else {
                            vec![]
                        },
                    },
                )
                .unwrap();
                settle179(&mut g);
                assert_eq!(g.obj(pick).moved_to.is_some(), yes);
                if yes {
                    let new = g.obj(pick).moved_to.unwrap();
                    match effect {
                        "exile" => assert!(g.player(A).exile.contains(&new)),
                        "top" => assert_eq!(g.player(A).library.last(), Some(&new)),
                        "bounce" => assert!(g.player(A).hand.contains(&new)),
                        _ => panic!(),
                    }
                }
            }
            "prevent" => {
                settle179(&mut g);
                assert_eq!(g.obj(find(&g, p.name, A)).attached_to, Some(h));
                if effect == "shadow" {
                    assert!(has(&g, h, "Shadow"));
                }
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                let attack = Action::DeclareAttackers {
                    attackers: vec![(h, Target::Player(B))],
                };
                assert_eq!(g.clone().submit(A, attack).is_err(), effect == "combat");
                let mut attackers = vec![(small, Target::Player(B))];
                if yes && effect != "combat" {
                    attackers.push((h, Target::Player(B)));
                }
                g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
                until(&mut g, |s| s.step == Step::Main2);
                assert_eq!(g.player(B).life, 19);
            }
            "hand" | "lands" => {
                let mut count = 0;
                for _ in 0..18 {
                    match g.pending() {
                        Decision::Priority { .. } if g.stack.is_empty() => break,
                        Decision::PickCards {
                            player,
                            options,
                            min,
                            max,
                            ..
                        } => {
                            assert_eq!(player, if ev == "hand" { B } else { A });
                            if ev == "hand" {
                                assert_eq!(options.len(), 2);
                                assert!(options.iter().all(|o| g.player(B).hand.contains(o)))
                            } else {
                                assert!(options.iter().all(|&o| g.obj(o).controller == A
                                    && g.battlefield.contains(&o)
                                    && !g.is_creature(o)))
                            }
                            if effect != "upto" {
                                assert_eq!((min, max), (1, 1));
                            }
                            count = if yes { max } else { min };
                            let cards = if yes {
                                options.iter().rev().take(count).copied().collect()
                            } else {
                                options[..count].to_vec()
                            };
                            g.submit(player, Action::PickCards { cards }).unwrap();
                        }
                        Decision::PickOptions { player: A, .. } => {
                            assert_eq!(effect, "may");
                            g.submit(
                                A,
                                Action::PickOptions {
                                    picks: vec![usize::from(!yes)],
                                },
                            )
                            .unwrap();
                        }
                        _ => step(&mut g),
                    }
                }
                assert!(g.stack.is_empty());
                if ev == "hand" {
                    assert_eq!(count, 1);
                    assert_eq!(g.player(B).hand.len(), 1);
                    assert_eq!(g.player(B).life, if effect == "lose" { 17 } else { 20 });
                    let o = old.player(B).hand[usize::from(yes)];
                    let moved = g.obj(o).moved_to.unwrap();
                    if effect == "exile" {
                        assert!(g.player(B).exile.contains(&moved))
                    } else {
                        assert_eq!(g.player(B).library.last(), Some(&moved))
                    }
                } else if effect == "exile" || who == "leave" {
                    assert_eq!(g.player(A).exile.len(), 1);
                    if who != "leave" { continue; }
                    let src = find(&g, p.name, A);
                    g.submit(A, Action::cast(hand[4], vec![Target::Object(src)]))
                        .unwrap();
                    settle179(&mut g);
                    assert!(g.player(A).exile.is_empty());
                    assert_eq!(g.battlefield.len(), old.battlefield.len());
                } else {
                    assert_eq!(
                        count,
                        match effect {
                            "may" => usize::from(yes),
                            "upto" => 2 * usize::from(yes),
                            _ => 1,
                        }
                    );
                    assert_eq!(g.player(A).hand.len(), hand.len() - 1 + count);
                }
            }
            "leaveyard" => {
                settle179(&mut g);
                let o = find(&g, p.name, A);
                g.submit(
                    A,
                    Action::cast(
                        hand[3],
                        vec![Target::Object(if yes { yard } else { rival })],
                    ),
                )
                .unwrap();
                step(&mut g);
                step(&mut g);
                assert_eq!(g.stack.len(), usize::from(yes));
                if yes && effect == "scry1" {
                    until(&mut g, |s| matches!(s.pending(), Decision::Arrange { .. }));
                    let card = *g.player(A).library.last().unwrap();
                    g.submit(
                        A,
                        Action::Arrange {
                            piles: vec![vec![], vec![card]],
                        },
                    )
                    .unwrap();
                    assert_eq!(g.player(A).library.first(), Some(&card));
                }
                settle179(&mut g);
                assert_eq!(state(&g, o).2, i32::from(yes && effect == "counter"));
                assert_eq!(g.player(B).life, 20 - i32::from(yes && effect == "burn"));
            }
            "sacrifice" | "drain" => {
                if !yes {
                    g.submit(A, Action::cast(hand[4], vec![Target::Object(x)]))
                        .unwrap();
                }
                settle179(&mut g);
                let v = if ev == "drain" { 3 } else { 2 };
                assert_eq!(g.player(B).life, 20 - v * i32::from(yes));
                assert_eq!(g.player(A).life, 20 + 3 * i32::from(yes && ev == "drain"));
                assert_eq!(g.player(B).exile.len(), usize::from(yes && ev == "drain"));
                assert!(!g.battlefield.contains(&x));
            }
            "sweep" => {
                if who == "l" && !yes {
                    g.submit(A, Action::cast(hand[4], vec![Target::Object(l)]))
                        .unwrap();
                }
                settle179(&mut g);
                let n = match p.name {
                    "Devastate" => i32::from(yes),
                    "Sweltering Suns" => 3,
                    _ => 2,
                };
                for side in [A, B] {
                    assert_eq!(
                        g.player(side).life,
                        20 - if effect == "burn" { n } else { 0 }
                    );
                    assert_eq!(g.obj(find(&g, "Gigantosaurus", side)).damage, n);
                }
                assert_eq!(g.battlefield.contains(&small), n == 0);
                assert_eq!(g.battlefield.contains(&x), n < 2);
                assert_eq!(g.battlefield.contains(&l), who != "l");
            }
            _ => panic!(),
        }
    }
}
