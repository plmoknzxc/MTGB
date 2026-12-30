include!("aurora_spell_common.rs");

fn cycle(g: &mut Game, id: ObjectId, t: Target) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .expect("cycling");
    let top = *g.player(A).library.last().unwrap();
    act(g, a);
    advance(g, Some(t), quiet);
    moved(g, id, Graveyard);
    moved(g, top, Hand);
}
fn spell(g: &mut Game, id: ObjectId, c: Choices) -> ObjectId {
    act(
        g,
        Action::Cast {
            card: id,
            choices: c,
        },
    );
    let k = g.obj(id).moved_to.unwrap();
    pass(g);
    k
}
fn pair(x: ObjectId, y: ObjectId) -> Vec<Vec<Target>> {
    vec![vec![Object(x)], vec![Object(y)]]
}
pub(super) fn check(mut g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let n = row["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let bear = find(&g, A, "Runeclaw Bear");
    let mine = find(&g, A, "Memnite");
    let foe = find(&g, B, "Rumbling Baloth");
    let fly = find(&g, B, "Wind Drake");
    let rock = find(&g, B, "Memnite");
    let forest = find(&g, A, "Forest");
    let body = g.player(A).graveyard[0];
    let shock_id = g.player(A).graveyard[1];
    let top = *g.player(A).library.last().unwrap();
    let mut c = Choices::default();
    let one = |x| vec![Object(x)];

    match n {
        "Bilbo's Burglaring" | "Tempted by the Oriq" | "Mass Manipulation" => {
            let mut controlled = vec![rock];
            if n == "Mass Manipulation" {
                controlled.push(foe);
                c.x = 2;
                let mut wrong = c.clone();
                wrong.targets = vec![one(rock)];
                assert!(g
                    .check_action(
                        A,
                        &Action::Cast {
                            card: src,
                            choices: wrong
                        }
                    )
                    .is_err());
            }
            if n == "Tempted by the Oriq" {
                assert!(g.check_action(A, &Action::cast(src, one(foe))).is_err())
            }
            c.targets = vec![controlled.iter().copied().map(Object).collect()];
            spell(&mut g, src, c);
            next(&mut g);
            for i in controlled {
                assert_eq!(g.obj(i).controller, A);
                assert_eq!(g.obj(i).owner, B);
            }
            assert_eq!(g.obj(fly).controller, B);
        }
        "Against All Odds" => {
            c.modes = vec![0, 1];
            c.targets = pair(bear, body);
            spell(&mut g, src, c);
            let ex = g.obj(bear).moved_to.unwrap();
            moved(&g, ex, Battlefield);
            moved(&g, body, Battlefield);
        }
        "Wave of Reckoning" => {
            cast(&mut g, src, vec![]);
            for i in [bear, foe, mine, fly, rock] {
                moved(&g, i, Graveyard);
            }
        }
        "Malicious Malfunction" => {
            cast(&mut g, src, vec![]);
            for i in [bear, mine, fly, rock] {
                moved(&g, i, Exile);
            }
            assert_eq!(pt(&g, foe), (2, 2));
            next(&mut g);
            assert_eq!(pt(&g, foe), (4, 4));
        }
        "Choking Tethers" | "Death Pulse" | "Decree of Savagery" | "Deem Worthy"
        | "Renewed Faith" | "Primal Boost" | "Slice and Dice" | "Sunfire Balm" => {
            let mut side = g.clone();
            cycle(&mut side, src, Object(foe));
            match n {
                "Choking Tethers" => {
                    assert!(side.obj(foe).tapped);
                    assert!(!side.obj(fly).tapped);
                    cast(
                        &mut g,
                        src,
                        vec![Object(foe), Object(fly), Object(rock), Object(bear)],
                    );
                    for id in [foe, fly, rock, bear] {
                        assert!(g.obj(id).tapped);
                    }
                    assert!(!g.obj(mine).tapped);
                }
                "Death Pulse" => {
                    assert_eq!(pt(&side, foe), (3, 3));
                    next(&mut side);
                    assert_eq!(pt(&side, foe), (4, 4));
                    cast(&mut g, src, one(foe));
                    moved(&g, foe, Graveyard);
                }
                "Decree of Savagery" => {
                    assert_eq!(plus(&side, foe), 4);
                    cast(&mut g, src, vec![]);
                    assert_eq!([plus(&g, bear), plus(&g, mine), plus(&g, foe)], [4, 4, 0]);
                }
                "Deem Worthy" => {
                    assert_eq!(side.obj(foe).damage, 2);
                    cast(&mut g, src, one(foe));
                    moved(&g, foe, Graveyard);
                }
                "Renewed Faith" => {
                    assert_eq!(side.player(A).life, 42);
                    cast(&mut g, src, vec![]);
                    assert_eq!(g.player(A).life, 46);
                }
                "Primal Boost" => {
                    assert_eq!(pt(&side, foe), (5, 5));
                    cast(&mut g, src, one(foe));
                    assert_eq!(pt(&g, foe), (8, 8));
                    next(&mut g);
                    assert_eq!(pt(&g, foe), (4, 4));
                }
                "Slice and Dice" => {
                    assert_eq!(side.obj(foe).damage, 1);
                    moved(&side, rock, Graveyard);
                    cast(&mut g, src, vec![]);
                    for i in [bear, foe, fly, rock, mine] {
                        moved(&g, i, Graveyard);
                    }
                }
                "Sunfire Balm" => {
                    shock(&mut side, db, foe);
                    assert_eq!(side.obj(foe).damage, 1);
                    cast(&mut g, src, one(foe));
                    mana(&mut g, db, A);
                    for d in [0, 0, 2] {
                        shock(&mut g, db, foe);
                        assert_eq!(g.obj(foe).damage, d);
                    }
                }
                _ => unreachable!(),
            }
        }
        "For the Family" | "You're Not Alone" => {
            for bonus in [2, 4] {
                let mut z = g.clone();
                if bonus == 4 {
                    let count = if n == "For the Family" { 2 } else { 1 };
                    for _ in 0..count {
                        add(&mut z, A, mine, Battlefield);
                    }
                }
                cast(&mut z, src, one(bear));
                assert_eq!(pt(&z, bear), (2 + bonus, 2 + bonus));
                next(&mut z);
                assert_eq!(pt(&z, bear), (2, 2));
            }
        }
        "Outmuscle" | "Bionic Blow" | "Hunter's Mark" | "Horrific Assault" | "Wolf Strike"
        | "Epic Fight" => {
            let dest = if n == "Hunter's Mark" { fly } else { foe };
            c.targets = pair(bear, dest);
            match n {
                "Outmuscle" => {
                    let mut weak = g.clone();
                    for i in g.battlefield.clone() {
                        if g.obj(i).controller == A && g.obj(i).card.name == "Forest" && i != forest
                        {
                            tap(&mut weak, i);
                        }
                    }
                    spell(&mut weak, src, c.clone());
                    moved(&weak, bear, Graveyard);
                    assert!(!kw(&weak, foe, Keyword::Indestructible));
                    for l in ["Island", "Swamp", "Mountain", "Plains"] {
                        let i = find(&g, A, l);
                        tap(&mut g, i);
                    }
                }
                "Epic Fight" => {
                    c.modes = vec![0, 1];
                    c.targets.insert(0, one(bear));
                }
                "Bionic Blow" => c.x = 2,
                "Horrific Assault" => {
                    put(&mut g, db, A, "Eldrazi Devastator", Battlefield);
                }
                _ => (),
            }
            spell(&mut g, src, c);
            match n {
                "Epic Fight" => {
                    moved(&g, bear, Graveyard);
                    moved(&g, foe, Graveyard);
                }
                "Bionic Blow" => {
                    moved(&g, foe, Graveyard);
                    assert_eq!(pt(&g, bear), (4, 2));
                    assert_eq!(g.obj(bear).damage, 0);
                }
                "Hunter's Mark" => {
                    moved(&g, fly, Graveyard);
                    assert_eq!(pt(&g, bear), (3, 3));
                    assert_eq!(
                        g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count(),
                        1
                    );
                }
                "Outmuscle" => {
                    assert_eq!(g.obj(foe).damage, 3);
                    assert_eq!(g.obj(bear).damage, 4);
                    assert!(kw(&g, bear, Keyword::Indestructible));
                    assert!(!kw(&g, foe, Keyword::Indestructible));
                    assert_eq!(g.obj(bear).zone, Battlefield);
                    assert_eq!(plus(&g, bear), 1);
                    next(&mut g);
                    assert!(!kw(&g, bear, Keyword::Indestructible));
                }
                _ => {
                    assert_eq!(g.obj(foe).damage, 2);
                    assert_eq!(g.obj(bear).damage, 0);
                    if n == "Horrific Assault" {
                        assert_eq!(g.player(A).life, 43);
                    }
                }
            }
        }
        "Infernal Reckoning" => {
            assert!(g.check_action(A, &Action::cast(src, one(bear))).is_err());
            cast(&mut g, src, one(rock));
            moved(&g, rock, Exile);
            assert_eq!(g.player(A).life, 41);
        }
        "Dire Tactics" => {
            for human in [true, false] {
                let mut z = g.clone();
                if human {
                    put(&mut z, db, A, "Fugitive Wizard", Battlefield);
                }
                cast(&mut z, src, one(foe));
                moved(&z, foe, Exile);
                assert_eq!(z.player(A).life, if human { 40 } else { 36 });
            }
        }
        "Clear the Land" => {
            let tops = |g: &Game, p| {
                g.player(p)
                    .library
                    .iter()
                    .rev()
                    .take(5)
                    .copied()
                    .collect::<Vec<_>>()
            };
            let cards = [tops(&g, A), tops(&g, B)];
            cast(&mut g, src, vec![]);
            for (ids, p) in cards.into_iter().zip([A, B]) {
                for i in ids {
                    if matches!(g.obj(i).card.name.as_str(), "Forest" | "Plains") {
                        let id = moved(&g, i, Battlefield);
                        assert!(g.obj(id).tapped);
                        assert_eq!(g.obj(id).controller, p);
                    } else {
                        moved(&g, i, Exile);
                    }
                }
            }
        }
        "Into the Story" => {
            for more in [false, true] {
                let mut z = g.clone();
                if more {
                    for _ in 0..6 {
                        add(&mut z, B, forest, Graveyard);
                    }
                }
                cast(&mut z, src, vec![]);
                assert_eq!(z.player(A).hand.len(), 4);
                assert_eq!(
                    z.battlefield.iter().filter(|&&i| z.obj(i).tapped).count(),
                    if more { 4 } else { 7 }
                );
            }
        }
        "Ad Nauseam" => {
            let k = add(&mut g, A, foe, Library);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickOptions { .. })
            });
            act(&mut g, Action::yes(false));
            pass(&mut g);
            assert_eq!(g.player(A).life, 36);
            moved(&g, k, Hand);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Treasure Hunt" | "Explosive Revelation" | "Yuna's Whistle" => {
            let goal = add(&mut g, A, foe, Library);
            let l = add(&mut g, A, forest, Library);
            act(
                &mut g,
                Action::cast(
                    src,
                    if n == "Explosive Revelation" {
                        vec![Player(B)]
                    } else {
                        vec![]
                    },
                ),
            );
            advance(&mut g, Some(Object(bear)), quiet);
            moved(&g, goal, Hand);
            if n == "Treasure Hunt" {
                moved(&g, l, Hand);
            } else {
                assert_eq!(g.player(A).library.first(), Some(&moved(&g, l, Library)));
                if n == "Yuna's Whistle" {
                    assert_eq!(plus(&g, bear), 4);
                } else {
                    assert_eq!(g.player(B).life, 36);
                }
            }
        }
        "Tasha's Hideous Laughter" => {
            for _ in 0..6 {
                add(&mut g, B, foe, Library);
            }
            cast(&mut g, src, vec![]);
            assert_eq!(g.player(B).exile.len(), 5);
            assert!(g
                .player(B)
                .exile
                .iter()
                .all(|&i| g.obj(i).card.name == "Rumbling Baloth"));
            assert!(g.player(A).exile.is_empty());
        }
        "Mind Grind" => {
            assert!(g.check_action(A, &Action::cast(src, vec![])).is_err());
            let t = [
                add(&mut g, B, forest, Library),
                add(&mut g, B, foe, Library),
                add(&mut g, B, forest, Library),
            ];
            c.x = 2;
            spell(&mut g, src, c);
            for i in t {
                moved(&g, i, Graveyard);
            }
            assert_eq!(g.player(B).graveyard.len(), 4);
        }
        "Pulse of the Fields" | "Pulse of the Forge" | "Pulse of the Tangle" => {
            for back in [true, false] {
                let mut z = g.clone();
                if back {
                    if n == "Pulse of the Tangle" {
                        add(&mut z, B, mine, Battlefield);
                    } else {
                        let x = put(&mut z, db, A, "Sign in Blood", Hand);
                        mana(&mut z, db, A);
                        cast(&mut z, x, vec![Player(A)]);
                        for _ in 0..2 {
                            let s = add(&mut z, A, shock_id, Hand);
                            cast(&mut z, s, vec![Player(A)]);
                        }
                    }
                }
                if n == "Pulse of the Forge" {
                    c.targets = vec![vec![Player(B)]];
                }
                let k = spell(&mut z, src, c.clone());
                moved(&z, k, if back { Hand } else { Graveyard });
                match n {
                    "Pulse of the Forge" => assert_eq!(z.player(B).life, 36),
                    "Pulse of the Fields" => {
                        assert_eq!(z.player(A).life, if back { 38 } else { 44 })
                    }
                    _ => {
                        let ts = tokens(&z, A);
                        assert_eq!(ts.len(), 1);
                        assert_eq!(pt(&z, ts[0]), (3, 3));
                    }
                }
            }
        }
        "Ritual of the Returned" => {
            let from = add(&mut g, A, fly, Graveyard);
            cast(&mut g, src, one(from));
            moved(&g, from, Exile);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert!(g.characteristics(ts[0]).types.has_subtype("Zombie"));
            assert_eq!(pt(&g, ts[0]), (2, 2));
        }
        "Predator's Rapport" => {
            cast(&mut g, src, one(bear));
            assert_eq!(g.player(A).life, 44);
        }
        "Searing Blaze" => {
            for played in [true, false] {
                let mut z = g.clone();
                if played {
                    let l = add(&mut z, A, forest, Hand);
                    act(
                        &mut z,
                        Action::PlayLand {
                            card: l,
                            back: false,
                        },
                    );
                    pass(&mut z);
                }
                c.targets = vec![vec![Player(B)], one(foe)];
                spell(&mut z, src, c.clone());
                let d = if played { 3 } else { 1 };
                assert_eq!(z.player(B).life, 40 - d);
                assert_eq!(z.obj(foe).damage, d);
            }
        }
        "Shed Weakness" => {
            g.dev(DevOp::Counters {
                card: bear,
                kind: CounterKind::M1M1,
                delta: 1,
            })
            .unwrap();
            g.refresh();
            cast(&mut g, src, one(bear));
            assert_eq!(pt(&g, bear), (4, 4));
            assert!(g.obj(bear).counters.is_empty());
            next(&mut g);
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Talara's Bane" => {
            let target = add(&mut g, B, foe, Hand);
            cast(&mut g, src, vec![Player(B)]);
            assert_eq!(g.player(A).life, 44);
            moved(&g, target, Graveyard);
        }
        "Into the Fray" => {
            cast(&mut g, src, one(bear));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Player(B))],
                },
            );
        }
        "Plumb the Forbidden" => {
            c.sacrifice = vec![bear, mine];
            c.x = 2;
            spell(&mut g, src, c);
            moved(&g, bear, Graveyard);
            moved(&g, mine, Graveyard);
            assert_eq!(g.player(A).life, 37);
            assert_eq!(g.player(A).hand.len(), 3);
        }
        "Grab the Prize" => {
            for nonland in [false, true] {
                let mut z = g.clone();
                let pay = add(&mut z, A, if nonland { bear } else { forest }, Hand);
                c.discard = vec![pay];
                spell(&mut z, src, c.clone());
                moved(&z, pay, Graveyard);
                assert_eq!(z.player(A).hand.len(), g.player(A).hand.len() + 1);
                assert_eq!(z.player(B).life, if nonland { 38 } else { 40 });
            }
        }
        "Corpse Explosion" => {
            c.cost_picks = vec![vec![body]];
            spell(&mut g, src, c);
            moved(&g, body, Exile);
            for i in [bear, mine, rock, fly] {
                moved(&g, i, Graveyard);
            }
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Induce Despair" | "Living Destiny" => {
            let k = add(&mut g, A, bear, Hand);
            c.cost_picks = vec![vec![k]];
            if n == "Induce Despair" {
                c.targets = vec![one(foe)]
            }
            spell(&mut g, src, c);
            assert!(g.player(A).hand.contains(&k));
            if n == "Induce Despair" {
                assert_eq!(pt(&g, foe), (2, 2));
            } else {
                assert_eq!(g.player(A).life, 42);
            }
        }
        "Ignorant Bliss" => {
            let k = add(&mut g, A, bear, Hand);
            cast(&mut g, src, vec![]);
            let ex = moved(&g, k, Exile);
            assert!(g.player(A).hand.is_empty());
            next(&mut g);
            moved(&g, ex, Hand);
            moved(&g, top, Hand);
            assert_eq!(g.player(A).hand.len(), 2);
        }
        "Drafna's Restoration" => {
            let k = add(&mut g, A, mine, Graveyard);
            c.targets = vec![vec![Player(A)], one(k)];
            spell(&mut g, src, c);
            let l = moved(&g, k, Library);
            assert_eq!(g.player(A).library.last(), Some(&l));
        }
        "Their Number Is Legion" => {
            c.x = 2;
            let k = spell(&mut g, src, c);
            moved(&g, k, Exile);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for i in ts {
                assert!(g.obj(i).tapped);
                assert_eq!(pt(&g, i), (2, 2));
            }
            assert_eq!(g.player(A).life, 43);
        }
        "Resuscitate" => {
            cast(&mut g, src, vec![]);
            activate(&mut g, bear, &[]);
            shock(&mut g, db, bear);
            assert!(g.battlefield.contains(&bear));
            assert!(g.obj(bear).tapped);
            assert_eq!(g.obj(bear).damage, 0);
        }

        "Arachnogenesis" | "Galadhrim Ambush" | "Deep Wood" | "Exile" | "Fog of War" | "Yare" => {
            if !matches!(n, "Deep Wood" | "Yare" | "Exile") {
                next(&mut g);
            }
            if n == "Yare" {
                attack(&mut g, &[foe, fly, rock], A);
            } else {
                attack(&mut g, &[foe, fly], A);
            }
            if n == "Exile" {
                cast(&mut g, src, one(foe));
                moved(&g, foe, Exile);
                assert_eq!(g.player(A).life, 44);
            } else if n == "Yare" {
                cast(&mut g, src, one(bear));
                assert_eq!(pt(&g, bear), (5, 2));
                advance(&mut g, None, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                act(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(bear, foe), (bear, rock)],
                    },
                );
            } else {
                cast(&mut g, src, vec![]);
                if matches!(n, "Arachnogenesis" | "Galadhrim Ambush") {
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 2);
                    for id in ts {
                        if n == "Arachnogenesis" {
                            assert!(g.characteristics(id).types.has_subtype("Spider"));
                            assert_eq!(pt(&g, id), (1, 2));
                            assert!(kw(&g, id, Keyword::Reach));
                        } else {
                            assert!(g.characteristics(id).types.has_subtype("Elf"));
                            assert_eq!(pt(&g, id), (1, 1));
                        }
                    }
                }
                next(&mut g);
                assert_eq!(g.player(A).life, if n == "Fog of War" { 41 } else { 40 });
            }
        }

        "Bolt Bend" | "Complicate" | "Counterpoint" | "Illumination" | "Spectral Denial"
        | "Spelljack" => {
            let other = g.player(B).hand[0];
            if n == "Bolt Bend" {
                add(&mut g, A, foe, Battlefield);
            }
            if n == "Spectral Denial" {
                add(&mut g, A, foe, Battlefield);
                c.x = 2;
            }
            act(
                &mut g,
                Action::cast(
                    other,
                    if n == "Bolt Bend" {
                        vec![Player(A)]
                    } else {
                        vec![]
                    },
                ),
            );
            let item = g.obj(other).moved_to.unwrap();
            advance(&mut g, None, |g| g.pending().player() == Some(A));
            if n == "Complicate" {
                let mut side = g.clone();
                cycle(&mut side, src, Object(item));
                moved(&side, item, Graveyard);
            }
            c.targets = vec![one(item)];
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            if n == "Counterpoint" {
                advance(&mut g, Some(Object(body)), |g| {
                    g.cast_window().is_some() || quiet(g)
                });
                if let Some(w) = g.cast_window() {
                    let card = w.card;
                    let alt = w.alt;
                    assert_eq!(card, body);
                    act(
                        &mut g,
                        Action::Cast {
                            card,
                            choices: Choices {
                                alt: Some(alt),
                                ..Default::default()
                            },
                        },
                    );
                    pass(&mut g);
                }
                find(&g, A, "Walking Corpse");
            } else {
                advance(&mut g, Some(Player(B)), quiet);
            }
            if n == "Spelljack" {
                let ex = moved(&g, item, Exile);
                next(&mut g);
                play(&mut g, ex);
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(
                            |&&i| g.obj(i).controller == A && g.obj(i).card.name == "Runeclaw Bear"
                        )
                        .count(),
                    2
                );
            } else {
                moved(&g, item, Graveyard);
                if n == "Bolt Bend" {
                    assert_eq!(g.player(A).life, 40);
                    assert_eq!(g.player(B).life, 38);
                    assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&i| g.obj(i).controller == A && g.obj(i).tapped)
                            .count(),
                        1
                    );
                }
                if n == "Illumination" {
                    assert_eq!(g.player(B).life, 42);
                }
            }
        }
        "Break the Spell" => {
            for owner in [A, B] {
                let mut z = g.clone();
                let enchant = put(&mut z, db, owner, "Favorable Winds", Battlefield);
                cast(&mut z, src, one(enchant));
                moved(&z, enchant, Graveyard);
                assert_eq!(z.player(A).hand.len(), usize::from(owner == A));
            }
        }
        "Icy Blast" => {
            for fierce in [false, true] {
                let mut z = g.clone();
                if fierce {
                    add(&mut z, A, foe, Battlefield);
                }
                c.x = 2;
                c.targets = vec![vec![Object(foe), Object(fly)]];
                spell(&mut z, src, c.clone());
                assert!(z.obj(foe).tapped && z.obj(fly).tapped);
                next(&mut z);
                for i in [foe, fly] {
                    assert_eq!(z.obj(i).tapped, fierce);
                }
            }
        }
        "Bail Out" | "Scintillating Encore" => {
            cast(&mut g, src, one(bear));
            let power = if n == "Bail Out" { 2 } else { 4 };
            assert_eq!(pt(&g, bear), (power, 2));
            shock(&mut g, db, bear);
            let dead = g.obj(bear).moved_to.unwrap();
            let new = moved(&g, dead, Battlefield);
            assert!(g.obj(new).tapped);
            assert_eq!(pt(&g, new), (power, 2));
            assert_eq!(g.player(B).life, if n == "Bail Out" { 39 } else { 40 });
        }
        "Bygone Marvels" => {
            for threshold in [false, true] {
                let mut z = g.clone();
                if threshold {
                    for _ in 0..7 {
                        add(&mut z, A, forest, Graveyard);
                    }
                }
                act(&mut z, Action::cast(src, one(body)));
                let k = z.obj(src).moved_to.unwrap();
                let mut height = z.stack.len();
                for _ in 0..50 {
                    if quiet(&z) {
                        break;
                    }
                    let a = mtg_engine::scenario::default_answer(&z).unwrap().1;
                    act(&mut z, a);
                    height = height.max(z.stack.len());
                }
                assert!(quiet(&z));
                assert_eq!(height, if threshold { 3 } else { 1 });
                moved(&z, body, Hand);
                if !threshold {
                    moved(&z, k, Exile);
                }
            }
        }
        "Covetous Elegy" => {
            act(&mut g, Action::cast(src, vec![]));
            for _ in 0..60 {
                if quiet(&g) {
                    break;
                }
                let a = match g.pending() {
                    Decision::PickCards { options, .. } => Action::PickCards {
                        cards: options.into_iter().take(2).collect(),
                    },
                    _ => mtg_engine::scenario::default_answer(&g).unwrap().1,
                };
                act(&mut g, a);
            }
            assert!(quiet(&g));
            assert_eq!(g.player(B).graveyard.len(), 2);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for i in ts {
                assert!(g.obj(i).tapped && g.characteristics(i).types.has_subtype("Treasure"));
            }
        }
        "Demoralize" => {
            for threshold in [false, true] {
                let mut z = g.clone();
                if threshold {
                    for _ in 0..5 {
                        add(&mut z, A, forest, Graveyard);
                    }
                }
                cast(&mut z, src, vec![]);
                for i in [bear, fly, foe] {
                    assert!(kw(&z, i, Keyword::Menace));
                }
                assert_eq!(z.cant_block(foe), threshold);
                next(&mut z);
                assert!(!kw(&z, bear, Keyword::Menace) && !z.cant_block(foe));
            }
        }
        "Gift of Estates" => {
            let mut z = g.clone();
            cast(&mut z, src, vec![]);
            assert!(z.player(A).hand.is_empty());
            setup(&mut g, db, "Island", B, 10);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::PickCards { .. })
            });
            if let Decision::PickCards { options, max, .. } = g.pending() {
                assert_eq!(max, 3);
                assert!(options.iter().all(|&i| g.obj(i).card.name == "Plains"));
                act(
                    &mut g,
                    Action::PickCards {
                        cards: options.into_iter().take(3).collect(),
                    },
                );
            }
            pass(&mut g);
            assert_eq!(g.player(A).hand.len(), 3);
        }
        "Glacial Dragonhunt" => {
            let k = add(&mut g, A, fly, Library);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::Discard,
                        ..
                    }
                ) || quiet(g)
            });
            let drawn = g.obj(k).moved_to.unwrap();
            act(&mut g, Action::PickCards { cards: vec![drawn] });
            advance(&mut g, Some(Object(foe)), quiet);
            moved(&g, drawn, Graveyard);
            assert_eq!(g.obj(foe).damage, 3);
        }
        "Wrenn's Resolve"
        | "Extract Power"
        | "Lidless Gaze"
        | "Zenith Festival"
        | "Xander's Pact"
        | "Opera Love Song"
        | "You Find Some Prisoners" => {
            let all = matches!(n, "Extract Power" | "Lidless Gaze");
            let theft = matches!(n, "Xander's Pact" | "You Find Some Prisoners");
            let k = add(&mut g, if theft { B } else { A }, bear, Library);
            let extra = if all {
                Some(add(&mut g, B, mine, Library))
            } else {
                None
            };
            if n == "Zenith Festival" {
                c.x = 2;
            }
            if n == "You Find Some Prisoners" {
                let mut z = g.clone();
                let mut a = Choices::default();
                a.modes = vec![0];
                a.targets = vec![one(rock)];
                spell(&mut z, src, a);
                moved(&z, rock, Graveyard);
                c.modes = vec![1];
                c.targets = vec![vec![Player(B)]];
            }
            if n == "Opera Love Song" {
                let mut z = g.clone();
                let mut a = Choices::default();
                a.modes = vec![1];
                a.targets = vec![vec![Object(bear), Object(foe)]];
                spell(&mut z, src, a);
                assert_eq!(pt(&z, bear), (4, 2));
                assert_eq!(pt(&z, foe), (6, 4));
                c.modes = vec![0];
            }
            spell(&mut g, src, c);
            let ex = moved(&g, k, Exile);
            if let Some(extra) = extra {
                let other = moved(&g, extra, Exile);
                assert!(casting(&g, A, other));
            }
            if !all && !theft {
                assert_eq!(g.player(A).exile.len(), 2);
                assert!(casting(&g, A, moved(&g, top, Exile)));
                let mut late = g.clone();
                next(&mut late);
                next(&mut late);
                next(&mut late);
                next(&mut late);
                assert!(!casting(&late, A, ex));
            }
            play(&mut g, ex);
            if n == "Xander's Pact" {
                assert_eq!(g.player(A).life, 38);
            }
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).controller == A && g.obj(i).card.name == "Runeclaw Bear")
                    .count(),
                2
            );
        }
        "Inevitable Betrayal" => {
            assert!(!casting(&g, A, src));
            setup(&mut g, db, "Island", A, 2);
            let k = add(&mut g, B, foe, Library);
            for _ in 0..5 {
                add(&mut g, B, forest, Library);
            }
            activate(&mut g, src, &[]);
            let ex = moved(&g, src, Exile);
            for t in (1..=3).rev() {
                assert_eq!(
                    g.obj(ex).counters.get(&CounterKind::Named("TIME".into())),
                    Some(&t)
                );
                next(&mut g);
                if t > 1 {
                    next(&mut g);
                }
            }
            advance(&mut g, None, |g| g.cast_window().is_some());
            let w = g.cast_window().unwrap();
            let card = w.card;
            let alt = w.alt;
            c.alt = Some(alt);
            c.targets = vec![vec![Player(B)]];
            act(&mut g, Action::Cast { card, choices: c });
            advance(&mut g, Some(Object(k)), quiet);
            let t = moved(&g, k, Battlefield);
            assert_eq!(g.obj(t).controller, A);
        }
        "Perilous Voyage" => {
            act(&mut g, Action::cast(src, one(rock)));
            advance(&mut g, None, |g| {
                matches!(g.pending(),Decision::Arrange{purpose:Purpose::Scry,ref cards,..} if cards.len()==2)
                    || quiet(g)
            });
            assert!(!quiet(&g));
            pass(&mut g);
            moved(&g, rock, Hand);
        }
        "Predators' Hour" => {
            let top = *g.player(B).library.last().unwrap();
            cast(&mut g, src, vec![]);
            assert!(kw(&g, bear, Keyword::Menace));
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |g| g.step == Step::Main2 && quiet(g));
            let ex = moved(&g, top, Exile);
            assert!(casting(&g, A, ex));
            next(&mut g);
            assert!(!kw(&g, bear, Keyword::Menace));
        }
        "Mission Briefing" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(shock_id)), quiet);
            let a = g
                .legal_actions_of_card(A, shock_id)
                .into_iter()
                .find(
                    |a| matches!(a,Action::Cast{choices,..} if choices.targets==[vec![Player(B)]]),
                )
                .unwrap();
            act(&mut g, a);
            pass(&mut g);
            let k = g.obj(shock_id).moved_to.unwrap();
            moved(&g, k, Exile);
            assert_eq!(g.player(B).life, 38);
        }
        "Pyrophobia" => {
            let coward = put(&mut g, db, B, "Universal Automaton", Battlefield);
            cast(&mut g, src, one(foe));
            assert_eq!(g.obj(foe).damage, 3);
            assert!(g.cant_block(coward));
            next(&mut g);
            assert!(!g.cant_block(coward));
        }
        "Summons of Saruman" => {
            let k = put(&mut g, db, A, "Divination", Library);
            c.x = 3;
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: c,
                },
            );
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::CastCard,
                        ..
                    }
                ) || quiet(g)
            });
            let chosen = moved(&g, k, Graveyard);
            act(
                &mut g,
                Action::PickCards {
                    cards: vec![chosen],
                },
            );
            advance(&mut g, None, |g| g.cast_window().is_some() || quiet(g));
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert_eq!(plus(&g, ts[0]), 3);
            if let Some(w) = g.cast_window() {
                let card = w.card;
                let alt = w.alt;
                assert_eq!(chosen, card);
                act(
                    &mut g,
                    Action::Cast {
                        card,
                        choices: Choices {
                            alt: Some(alt),
                            ..Default::default()
                        },
                    },
                );
                pass(&mut g);
            }
            assert_eq!(g.player(A).hand.len(), 2);
        }
        "Valgavoth's Onslaught" => {
            let count = g.player(A).library.len();
            c.x = 2;
            spell(&mut g, src, c);
            assert_eq!(g.player(A).library.len(), count - 4);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.is_face_down(i) && pt(&g, i) == (4, 4) && plus(&g, i) == 2)
                    .count(),
                2
            );
        }
        "Vivi's Persistence" => {
            cast(&mut g, src, vec![]);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert_eq!(pt(&g, ts[0]), (0, 1));
            let s = add(&mut g, A, shock_id, Hand);
            cast(&mut g, s, vec![Player(B)]);
            assert_eq!(g.player(B).life, 37);
            let commander = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            g.refresh();
            act(&mut g, Action::cast(commander, vec![]));
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::PayCost,
                        ..
                    }
                )
            });
            let mut combat = g.clone();
            act(&mut g, Action::yes(true));
            pass(&mut g);
            assert!(g.player(A).hand.iter().any(|&i| g.obj(i).card.name == n));
            act(&mut combat, Action::yes(false));
            pass(&mut combat);
            assert!(!combat
                .player(A)
                .hand
                .iter()
                .any(|&i| combat.obj(i).card.name == n));
            next(&mut combat);
            next(&mut combat);
            let hero = find(&combat, A, "Isamaru, Hound of Konda");
            advance(&mut combat, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut combat,
                Action::DeclareAttackers {
                    attackers: vec![(hero, Player(B))],
                },
            );
            advance(&mut combat, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::PayCost,
                        ..
                    }
                )
            });
            act(&mut combat, Action::yes(true));
            pass(&mut combat);
            assert!(combat
                .player(A)
                .hand
                .iter()
                .any(|&i| combat.obj(i).card.name == n));
        }
        "Waltz of Rage" => {
            cast(&mut g, src, one(bear));
            assert_eq!(g.obj(foe).damage, 2);
            for k in [mine, rock, fly] {
                moved(&g, k, Graveyard);
            }
            let ex = moved(&g, top, Exile);
            assert!(casting(&g, A, ex));
        }

        "Imaginary Threats" => {
            next(&mut g);
            act(&mut g, Action::Pass);
            cast(&mut g, src, vec![Player(B)]);
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, Player(A)), (fly, Player(A)), (rock, Player(A))],
                },
            );
            next(&mut g);
            next(&mut g);
            for i in [foe, fly, rock] {
                assert!(g.obj(i).tapped);
            }
        }
        "Thought Partition" => {
            let k = add(&mut g, B, bear, Hand);
            act(&mut g, Action::cast(src, vec![Player(B)]));
            advance(&mut g, Some(Object(k)), quiet);
            assert_eq!(g.mana_value_of(k), 5);
            assert_eq!(
                g.characteristics(k).colors,
                vec![mtg_engine::mana::Color::W]
            );
        }
        "Bloodline Bidding" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::ChooseType,
                        ..
                    }
                )
            });
            if let Decision::PickOptions { options, .. } = g.pending() {
                let i = options
                    .iter()
                    .position(|o| format!("{o:?}").contains("Zombie"))
                    .unwrap();
                act(&mut g, Action::PickOptions { picks: vec![i] });
            }
            pass(&mut g);
            moved(&g, body, Battlefield);
            assert!(g.player(A).graveyard.contains(&shock_id));
        }
        _ => panic!("uncovered {n}"),
    }
}
