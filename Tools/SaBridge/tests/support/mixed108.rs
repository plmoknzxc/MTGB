use super::*;
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..80 {
        if done(g) {
            return;
        }
        let (who, action) = scenario::default_answer(g).unwrap();
        g.submit(who, action).unwrap();
    }
    panic!("unresolved decision: {:?}", g.pending());
}
pub(super) fn verify(p: &Printing) {
    probe(p.name, p.script)
}
fn probe(n: &str, s: &str) {
    let mut db=CardDb::from_texts([s,"Name:Fuel\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ Any",
 "Name:Forest\nTypes:Basic Land Forest","Name:Elf\nManaCost:0\nTypes:Creature Elf\nPT:4/7",
 "Name:Small\nManaCost:1\nTypes:Creature Human\nPT:1/1",
 "Name:Missile\nManaCost:0\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 1",
 "Name:Fetch\nManaCost:0\nTypes:Sorcery\nA:SP$ ChangeZone | Origin$ Library | Destination$ Hand | ChangeType$ Land | ChangeNum$ 1 | Shuffle$ True"]);
    let mut fixture = |board: Vec<&str>, hand: Vec<&str>, yard: Vec<&str>, lib: Vec<&str>| {
        let mut field = board;
        field.extend(vec!["Fuel"; 15]);
        scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":field,"hand":hand,"graveyard":yard,"library":lib},{"battlefield":["Small","Small","Fuel","Fuel"],"hand":["Missile","Small"],"graveyard":["Small","Small","Small","Small"],"library":vec!["Forest";10]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap()
    };
    let lib = vec!["Forest"; 15];

    let choose = |g: &mut Game, who: PlayerId, k: usize| {
        g.submit(who, Action::PickOptions { picks: vec![k] })
            .unwrap();
    };
    let pay_count = |g: &Game| g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count();
    let finish = |g: &mut Game| {
        advance(g, |s| {
            s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
        })
    };
    match n {
        "Serum Powder" => {
            let mut db = CardDb::from_texts([s, "Name:Forest\nTypes:Basic Land Forest"]);
            let mut g = Game::new(2, 607);
            for who in [A, B] {
                let def = db.get(if who == A { n } else { "Forest" }).unwrap();
                for _ in 0..60 {
                    g.create_card(who, def.clone(), mtg_engine::Zone::Library);
                }
            }
            g.start(A, 7);
            let Decision::Mulligan { hand, .. } = g.pending() else {
                panic!()
            };
            g.submit(
                A,
                Action::MulliganExile {
                    card: hand[0],
                    bottom: vec![],
                },
            )
            .unwrap();
            assert_eq!(g.player(A).exile.len(), 7);
            assert!(matches!(
                g.pending(),
                Decision::Mulligan {
                    taken: 0,
                    bottom: 0,
                    ..
                }
            ));
            g.submit(
                A,
                Action::Mulligan {
                    keep: false,
                    bottom: vec![],
                },
            )
            .unwrap();
            g.submit(
                B,
                Action::Mulligan {
                    keep: true,
                    bottom: vec![],
                },
            )
            .unwrap();
            let Decision::Mulligan {
                hand,
                bottom: 1,
                taken: 1,
                ..
            } = g.pending()
            else {
                panic!()
            };
            assert!(g
                .clone()
                .submit(
                    A,
                    Action::MulliganExile {
                        card: hand[0],
                        bottom: vec![]
                    }
                )
                .is_err());
            assert!(g
                .clone()
                .submit(
                    A,
                    Action::MulliganExile {
                        card: hand[0],
                        bottom: vec![hand[0]]
                    }
                )
                .is_err());
            g.submit(
                A,
                Action::MulliganExile {
                    card: hand[0],
                    bottom: vec![hand[1]],
                },
            )
            .unwrap();
            assert_eq!(g.player(A).library[0], hand[1]);
            assert_eq!(g.player(A).hand.len(), 6);
            assert_eq!(g.player(A).exile.len(), 13);
            assert!(matches!(
                g.pending(),
                Decision::Mulligan {
                    bottom: 0,
                    taken: 1,
                    ..
                }
            ));
            g.submit(
                A,
                Action::Mulligan {
                    keep: false,
                    bottom: vec![],
                },
            )
            .unwrap();
            assert!(matches!(
                g.pending(),
                Decision::Mulligan {
                    bottom: 2,
                    taken: 2,
                    ..
                }
            ));
        }
        "Zephyrim" => {
            let mut base = fixture(vec![], vec![], vec![], vec![n; 12]);
            advance(&mut base, |s| {
                matches!(s.pending(), Decision::PickOptions { .. })
            });
            let mut no = base.clone();
            choose(&mut no, A, 1);
            assert!(no.stack.is_empty() && no.cast_window().is_none());
            choose(&mut base, A, 0);
            assert_eq!(base.stack.len(), 1);
            advance(&mut base, |s| s.cast_window().is_some());
            let w = base.cast_window().unwrap();
            let mut keep = base.clone();
            keep.submit(A, Action::Pass).unwrap();
            assert!(keep.player(A).hand.contains(&w.card));
            for times in [0, 2] {
                let mut g = base.clone();
                let a = g
                    .legal_actions_of_card(A, w.card)
                    .into_iter()
                    .find(|a| matches!(a,Action::Cast{choices,..} if choices.times==times))
                    .unwrap();
                g.submit(A, a).unwrap();
                assert_eq!(pay_count(&g), 2 + 2 * times as usize);
                finish(&mut g);
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).card.name == n)
                        .count(),
                    1 + times as usize
                );
            }
        }
        "Surging Sentinels" => {
            use mtg_engine::decision::Purpose;
            let mut g = fixture(
                vec![],
                vec![n],
                vec![],
                vec![n, "Forest", n, "Small", "Elf", "Elf", "Elf", "Elf"],
            );
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::PickOptions { .. })
            });
            let mut no = g.clone();
            choose(&mut no, A, 1);
            finish(&mut no);
            assert_eq!(no.player(A).library.len(), 8);
            choose(&mut g, A, 0);
            let Decision::PickCards {
                options,
                purpose: Purpose::CastCard,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), 2);
            for k in 0..=2 {
                let mut f = g.clone();
                f.submit(
                    A,
                    Action::PickCards {
                        cards: options[..k].to_vec(),
                    },
                )
                .unwrap();
                let Decision::Arrange { cards, .. } = f.pending() else {
                    panic!("{:?}", f.pending())
                };
                assert_eq!(cards.len(), 4 - k);
                let wanted: Vec<_> = cards
                    .iter()
                    .map(|&id| f.obj(id).card.name.clone())
                    .collect();
                f.submit(
                    A,
                    Action::Arrange {
                        piles: vec![cards.into_iter().rev().collect()],
                    },
                )
                .unwrap();
                assert_eq!(
                    f.player(A)
                        .library
                        .iter()
                        .take(4 - k)
                        .map(|&id| f.obj(id).card.name.clone())
                        .collect::<Vec<_>>(),
                    wanted
                );
                if k == 2
                    && matches!(
                        f.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::TriggerOrder,
                            ..
                        }
                    )
                {
                    f.submit(A, Action::PickOptions { picks: vec![1, 0] })
                        .unwrap();
                }
                for _ in 0..k {
                    advance(&mut f, |s| {
                        matches!(s.pending(), Decision::PickOptions { .. })
                    });
                    choose(&mut f, A, 1);
                }
                finish(&mut f);
                assert_eq!(pay_count(&f), 3);
                assert_eq!(
                    f.battlefield
                        .iter()
                        .filter(|&&id| f.obj(id).card.name == n)
                        .count(),
                    1 + k
                );
            }
        }
        "Desperate Ritual" => {
            for count in 0..=2 {
                let mut g = fixture(vec![], vec![n, n, n], vec![], lib.clone());
                let hand = g.player(A).hand.clone();
                let mut a = Action::cast(hand[0], vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.splice = hand[1..1 + count].to_vec();
                }
                g.submit(A, a).unwrap();
                assert_eq!(pay_count(&g), 2 + 2 * count);
                assert_eq!(g.player(A).hand, hand[1..]);
                finish(&mut g);
                assert_eq!(
                    g.player(A).pool.counts(),
                    [0, 0, 0, 3 * (count as u32 + 1), 0, 0]
                );
            }
        }
        "Gleemox" => {
            assert!(s.lines().any(|l| l == "K:DeckLimit:0"));
            let mut g = fixture(vec![], vec![n], vec![], lib);
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            finish(&mut g);
            assert_eq!(pay_count(&g), 0);
            let id = *g.battlefield.last().unwrap();
            let mut colors = vec![];
            for a in g.legal_mana_actions(A, &|src| src == id) {
                let mut f = g.clone();
                f.submit(A, a).unwrap();
                colors.push(f.player(A).pool.counts());
                assert!(f.obj(id).tapped && f.legal_mana_actions(A, &|src| src == id).is_empty());
            }
            colors.sort();
            assert_eq!(
                colors,
                [
                    [0, 0, 0, 0, 1, 0],
                    [0, 0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0, 0],
                    [0, 1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0, 0]
                ]
            );
        }
        "Lys Alana Dignitary" | "Titania, Rugged Rumbler" => {
            let elf = n.starts_with("Lys");
            for mode in 0..3 {
                let g = fixture(
                    if mode == 1 { vec!["Elf"] } else { vec![] },
                    if mode == 2 { vec![n, "Elf"] } else { vec![n] },
                    vec![],
                    lib.clone(),
                );
                let id = g.player(A).hand[0];
                let actions = g.legal_actions_of_card(A, id);
                assert_eq!(
                    actions.len(),
                    if mode == 2 || elf && mode == 1 { 2 } else { 1 }
                );
                for a in actions {
                    let Action::Cast { choices, .. } = &a else {
                        panic!()
                    };
                    let mana = (choices.additional == 1) == elf;
                    let mut f = g.clone();
                    let e = f.submit(A, a).unwrap();
                    assert_eq!(
                        e.iter()
                            .any(|x| matches!(x, mtg_engine::Event::Revealed { .. })),
                        elf && !mana && mode == 2
                    );
                    assert_eq!(
                        pay_count(&f),
                        if elf { 2 } else { 3 } + if mana { 2 } else { 0 }
                    );
                    finish(&mut f);
                    assert_eq!(
                        f.player(A).hand.len(),
                        usize::from(mode == 2 && (elf || mana))
                    );
                }
            }
            if elf {
                for yard in ["Small", "Elf"] {
                    let mut g = fixture(vec![n], vec![], vec![yard], lib.clone());
                    let id = g.battlefield[0];
                    let opts = g.legal_mana_actions(A, &|src| src == id);
                    assert_eq!(opts.len(), usize::from(yard == "Elf"));
                    if let Some(a) = opts.first() {
                        g.submit(A, a.clone()).unwrap();
                        assert!(g.obj(id).tapped);
                        assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 0, 2, 0]);
                    }
                }
            } else {
                for mode in 0..3 {
                    let mut g = fixture(vec![n], vec![], vec![], lib.clone());
                    let id = g.battlefield[0];
                    g.submit(A, Action::Pass).unwrap();
                    g.submit(
                        B,
                        Action::cast(g.player(B).hand[0], vec![Target::Object(id)]),
                    )
                    .unwrap();
                    advance(&mut g, |s| {
                        !matches!(s.pending(), Decision::Priority { .. })
                    });
                    choose(&mut g, B, usize::from(mode != 0));
                    if mode != 0 {
                        choose(&mut g, B, usize::from(mode == 2));
                    }
                    finish(&mut g);
                    assert_eq!(g.player(B).hand.len(), usize::from(mode != 0));
                    assert_eq!(pay_count(&g), if mode == 1 { 2 } else { 0 });
                    assert_eq!(g.obj(id).damage, if mode == 2 { 0 } else { 1 });
                }
            }
        }
        "Panglacial Wurm" => {
            use mtg_engine::decision::Purpose;
            for take in [false, true] {
                let mut g = fixture(
                    vec![],
                    vec!["Fetch"],
                    vec![],
                    vec!["Small", n, "Forest", "Small"],
                );
                g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                    .unwrap();
                advance(&mut g, |s| {
                    !matches!(s.pending(), Decision::Priority { .. })
                });
                let Decision::PickCards {
                    purpose: Purpose::CastCard,
                    options,
                    ..
                } = g.pending()
                else {
                    panic!()
                };
                assert_eq!(options.len(), 1);
                g.submit(
                    A,
                    Action::PickCards {
                        cards: if take { options } else { vec![] },
                    },
                )
                .unwrap();
                if take {
                    choose(&mut g, A, 0);
                }
                let Decision::PickCards {
                    purpose: Purpose::Search,
                    options,
                    ..
                } = g.pending()
                else {
                    panic!("{:?}", g.pending())
                };
                assert_eq!(options.len(), 1);
                assert_eq!(g.stack.len(), usize::from(take));
                let events = g.submit(A, Action::PickCards { cards: options }).unwrap();
                assert!(events
                    .iter()
                    .any(|e| matches!(e, mtg_engine::Event::Shuffled { .. })));
                finish(&mut g);
                assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Forest");
                assert_eq!(pay_count(&g), if take { 7 } else { 0 });
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).card.name == n)
                        .count(),
                    usize::from(take)
                );
            }
        }
        _ => panic!(),
    }
}

// Search permission belongs only to the searching player. Test every seat with
// the Magistrate controlled by that seat and by each of its three opponents.
#[test]
fn search_cast_restrictions_four_seats() {
    use mtg_engine::decision::Purpose;
    let wurm = "Panglacial Wurm";
    let magistrate = "Drannith Magistrate";
    let law = "Rule of Law";
    let script = |name: &str| CARDS.iter().find(|c| c.name == name).unwrap().script;
    let mut db = CardDb::from_texts([
        script(wurm), script(magistrate), script(law),
        "Name:Forest\nTypes:Basic Land Forest",
        "Name:Fetch\nManaCost:0\nTypes:Sorcery\nA:SP$ ChangeZone | Origin$ Library | Destination$ Hand | ChangeType$ Land | ChangeNum$ 1 | Shuffle$ True",
    ]);
    for seat in 0..4 {
        for owner in 0..4 {
            for restriction in [magistrate, law] {
                let active = PlayerId(seat as u8);
                let allowed = restriction == magistrate && seat == owner;
                let mut players = vec![json!({"battlefield":[], "library":[wurm, "Forest"]}); 4];
                players[seat]["hand"] = json!(["Fetch"]);
                players[seat]["battlefield"] = json!(vec!["Forest"; 7]);
                players[owner]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(restriction));
                let scenario = json!({
                    "name": wurm, "players": players,
                    "start": {"turn": 4, "active": seat, "phase": "main1"}
                });
                let mut g =
                    scenario::build(&mut db, &serde_json::from_value(scenario).unwrap()).unwrap();
                g.submit(active, Action::cast(g.player(active).hand[0], vec![]))
                    .unwrap();
                advance(&mut g, |s| {
                    !matches!(s.pending(), Decision::Priority { .. })
                });
                if allowed {
                    let Decision::PickCards {
                        player,
                        purpose: Purpose::CastCard,
                        options,
                        ..
                    } = g.pending()
                    else {
                        panic!("missing search permission: {:?}", g.pending())
                    };
                    assert_eq!(player, active);
                    assert_eq!(options.len(), 1);
                    assert!(g.player(active).library.contains(&options[0]));
                    assert_eq!(g.obj(options[0]).card.name, wurm);
                    g.submit(active, Action::PickCards { cards: options })
                        .unwrap();
                    g.submit(active, Action::PickOptions { picks: vec![0] })
                        .unwrap();
                }
                let Decision::PickCards {
                    player,
                    purpose: Purpose::Search,
                    options,
                    ..
                } = g.pending()
                else {
                    panic!(
                        "searcher {seat}, {restriction} in seat {owner}: {:?}",
                        g.pending()
                    )
                };
                assert_eq!(player, active);
                assert_eq!(options.len(), 1);
                assert_eq!(g.obj(options[0]).card.name, "Forest");
                assert_eq!(g.stack.len(), usize::from(allowed));
                let events = g
                    .submit(active, Action::PickCards { cards: options })
                    .unwrap();
                assert_eq!(
                    events
                        .iter()
                        .filter(|e| matches!(e, mtg_engine::Event::Shuffled { .. }))
                        .count(),
                    1
                );
                advance(&mut g, |s| {
                    s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
                });
                assert_eq!(g.player(active).hand.len(), 1);
                assert_eq!(g.obj(g.player(active).hand[0]).card.name, "Forest");
                assert_eq!(
                    g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count(),
                    7 * usize::from(allowed)
                );
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).card.name == wurm)
                        .count(),
                    usize::from(allowed)
                );
                for i in 0..4 {
                    let p = PlayerId(i);
                    assert_eq!(
                        g.player(p).library.len(),
                        if p == active {
                            usize::from(!allowed)
                        } else {
                            2
                        }
                    );
                }
            }
        }
    }
}
