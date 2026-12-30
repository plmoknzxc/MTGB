// The initial state matches the two-client fixture. Additional probes use a
// cloned game to compare the same spell with and without a qualifying event.
fn resolve208(g: &mut Game, id: ObjectId, choices: Choices) {
    act(g, Action::Cast { card: id, choices });
    pass(g)
}
fn counters208(g: &mut Game, card: ObjectId, kind: CounterKind, delta: i32) {
    g.dev(DevOp::Counters { card, kind, delta }).unwrap();
    g.refresh();
}
fn poison208(g: &mut Game, delta: i32) {
    g.dev(DevOp::PlayerCounters {
        player: B,
        kind: CounterKind::Named("POISON".into()),
        delta,
    })
    .unwrap();
    g.refresh();
}
fn can_aim208(g: &Game, source: ObjectId, target: Target) -> bool {
    g.legal_actions_of_card(g.pending().player().unwrap(), source).iter()
        .any(|a| matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|t| *t==target)))
}
fn attacks208(g: &Game, id: ObjectId) -> bool {
    g.attack_candidates().contains(&id) && g.can_attack(id, Player(B))
}
fn untap208(g: &mut Game, card: ObjectId) {
    g.dev(DevOp::Tap {
        card,
        tapped: false,
    })
    .unwrap();
    g.refresh();
}
fn block208(g: &mut Game, blocker: ObjectId, attacker: ObjectId) {
    advance(g, None, |t| {
        matches!(t.pending(), Decision::DeclareBlockers { .. })
    });
    act(
        g,
        Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        },
    );
}
fn cost208(g: &Game, id: ObjectId) -> u32 {
    g.spell_cost(A, id, &Choices::default()).mana_value()
}
fn paid208(g: &mut Game, id: ObjectId, want: u32) {
    let used = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&k| {
                g.obj(k).controller == A
                    && g.obj(k).tapped
                    && g.chars(k).is(mtg_engine::card::CardType::Land)
            })
            .count()
    };
    assert_eq!(cost208(g, id), want);
    let old = used(g);
    cast(g, id, vec![]);
    assert_eq!(used(g), old + want as usize);
}
fn mana_ready208(g: &Game, id: ObjectId) -> bool {
    !g.legal_mana_actions(A, &|i| i == id).is_empty()
}
fn pass_to208(g: &mut Game, p: PlayerId, step: Step) {
    advance(g, None, |t| {
        quiet(t) && t.step == step && t.pending().player() == Some(p)
    })
}
fn alt208(g: &mut Game, id: ObjectId, mode: mtg_engine::decision::AltCast) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt==Some(mode)))
        .unwrap_or_else(|| panic!("no {mode:?}"));
    act(g, a);
    pass(g);
}
fn check_208(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    use mtg_engine::card::CardType;
    use mtg_engine::decision::AltCast;
    use Keyword::*;
    let n = r["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let bear = find(&g, A, "Runeclaw Bear");
    let foe = find(&g, B, "Rumbling Baloth");
    let mine = find(&g, A, "Memnite");
    let his = find(&g, B, "Memnite");
    let land = find(&g, A, "Forest");
    let drake = find(&g, B, "Wind Drake");
    let fresh = |g: &mut Game| {
        cast(g, src, vec![]);
        find(g, A, n)
    };
    match n {
        "Skymarcher Aspirant" => {
            let id = fresh(&mut g);
            assert!(!kw(&g, id, Flying));
            while g
                .battlefield
                .iter()
                .filter(|&&j| g.obj(j).controller == A)
                .count()
                < 10
            {
                assert!(!kw(&g, id, Flying));
                add(&mut g, A, land, Battlefield);
            }
            next(&mut g);
            assert!(kw(&g, id, Flying));
            return;
        }
        _ => {}
    }
    mana(&mut g, db, A);
    match n {
        "Benalish Lancer" | "Faerie Squadron" | "Shalai's Acolyte" | "Skyclave Sentinel"
        | "Gnarlid Pack" | "Quag Vampires" | "Enclave Elite" => {
            let multi = matches!(n, "Gnarlid Pack" | "Quag Vampires" | "Enclave Elite");
            let base = pt(&g, src);
            for k in 0..=if multi { 2 } else { 1 } {
                let mut t = g.clone();
                resolve208(
                    &mut t,
                    src,
                    Choices {
                        kicked: !multi && k == 1,
                        times: if multi { k } else { 0 },
                        ..Default::default()
                    },
                );
                let id = find(&t, A, n);
                let x = if multi {
                    k as i32
                } else if k == 0 {
                    0
                } else {
                    2
                };
                assert_eq!(plus(&t, id), x);
                growth(&t, id, base, x, x);
                match n {
                    "Benalish Lancer" => assert_eq!(kw(&t, id, FirstStrike), k > 0),
                    "Faerie Squadron" => assert_eq!(kw(&t, id, Flying), k > 0),

                    "Shalai's Acolyte" => assert!(kw(&t, id, Flying)),
                    "Skyclave Sentinel" => {
                        next(&mut t);
                        next(&mut t);
                        assert_eq!(attacks208(&t, id), k > 0);
                    }
                    "Enclave Elite" => {
                        assert!(!t.can_block(foe, id));
                    }
                    "Quag Vampires" => {
                        assert!(t.can_block(foe, id));
                        put(&mut t, db, B, "Swamp", Battlefield);
                        assert!(!t.can_block(foe, id));
                    }
                    _ => (),
                }
            }
            return;
        }
        "Greenwheel Liberator"
        | "Lifecraft Cavalry"
        | "Putrid Pals"
        | "Gravetiller Wurm"
        | "Hotheaded Giant"
        | "Heir of the Ancient Fang"
        | "Luxknight Breacher" => {
            for active in [false, true] {
                let mut t = g.clone();
                if active {
                    match n {
                        "Luxknight Breacher" => {
                            add(&mut t, A, mine, Battlefield);
                        }
                        "Heir of the Ancient Fang" => {
                            counters208(&mut t, bear, CounterKind::P1P1, 1)
                        }
                        _ => {
                            shock(&mut t, db, mine);
                            moved(&t, mine, Graveyard);
                        }
                    }
                }
                let id = fresh(&mut t);
                let x = match n {
                    "Luxknight Breacher" => 2 + i32::from(active),
                    "Hotheaded Giant" => {
                        if active {
                            0
                        } else {
                            -2
                        }
                    }
                    _ if !active => 0,
                    "Heir of the Ancient Fang" => 1,
                    "Gravetiller Wurm" => 4,
                    _ => 2,
                };
                growth(&t, id, pt(&g, src), x, x);
                assert_eq!(plus(&t, id), x.max(0));
                assert_eq!(
                    t.obj(id)
                        .counters
                        .get(&CounterKind::M1M1)
                        .copied()
                        .unwrap_or(0),
                    (-x).max(0)
                );
            }
            return;
        }
        "Centaur Chieftain" | "Cephalid Sage" | "Gloomdrifter" => {
            for i in [6, 7] {
                let mut t = g.clone();
                while t.player(A).graveyard.len() < i {
                    add(&mut t, A, land, Graveyard);
                }
                let lib = t.player(A).library.len();
                fresh(&mut t);
                let on = i == 7;
                match n {
                    "Centaur Chieftain" => {
                        assert_eq!(kw(&t, bear, Trample), on);
                        assert_eq!(pt(&t, bear), if on { (3, 3) } else { (2, 2) });
                        next(&mut t);
                        assert!(!kw(&t, bear, Trample));
                        assert_eq!(pt(&t, bear), (2, 2));
                    }
                    "Cephalid Sage" => {
                        assert_eq!(t.player(A).library.len(), lib - if on { 3 } else { 0 });
                        assert_eq!(t.player(A).hand.len(), usize::from(on));
                        assert_eq!(t.player(A).graveyard.len(), i + if on { 2 } else { 0 });
                    }
                    _ => {
                        assert_eq!(pt(&t, foe), if on { (2, 2) } else { (4, 4) });
                        if on {
                            moved(&t, bear, Graveyard);
                        }
                        next(&mut t);
                        assert_eq!(pt(&t, foe), (4, 4));
                    }
                }
            }
            return;
        }
        "Steel Exemplar" | "Vantress Paladin" | "Locthwain Paladin" => {
            let color = if n == "Locthwain Paladin" {
                "Swamp"
            } else {
                "Island"
            };
            for single in [false, true] {
                let mut t = g.clone();
                for j in t.battlefield.clone() {
                    if t.obj(j).controller == A {
                        tap(&mut t, j);
                    }
                }
                let mv = t.mana_value_of(src) as usize;
                setup(&mut t, db, color, A, if single { mv } else { 1 });
                if !single {
                    setup(&mut t, db, "Forest", A, mv - 1);
                }
                let id = fresh(&mut t);
                let x = if !single {
                    0
                } else if n == "Steel Exemplar" {
                    2
                } else {
                    1
                };
                assert_eq!(plus(&t, id), x);
                growth(&t, id, pt(&g, src), x, x);
            }
            return;
        }
        "Animal Boneyard" | "Tin Street Market" | "Squirrel Nest" | "Living Terrain"
        | "Goblin Caves" => {
            let target = if n == "Goblin Caves" {
                find(&g, A, "Mountain")
            } else {
                land
            };
            if n == "Goblin Caves" {
                let mut t = g.clone();
                cast(&mut t, src, vec![Object(land)]);
                let k = put(&mut t, db, A, "Goblin Piker", Battlefield);
                assert_eq!(pt(&t, k), (2, 1));
            }
            cast(&mut g, src, vec![Object(target)]);
            assert_eq!(g.obj(find(&g, A, n)).attached_to, Some(target));
            untap208(&mut g, target);
            match n {
                "Living Terrain" => {
                    assert!(g.chars(target).is(CardType::Land) && g.is_creature(target));
                    assert!(
                        g.chars(target).types.has_subtype("Treefolk")
                            && g.chars(target).has_color(mtg_engine::mana::Color::G)
                    );
                    assert_eq!(pt(&g, target), (5, 6));
                }
                "Goblin Caves" => {
                    for p in [A, B] {
                        let k = put(&mut g, db, p, "Goblin Piker", Battlefield);
                        assert_eq!(pt(&g, k), (2, 3));
                    }
                    assert_eq!(pt(&g, bear), (2, 2));
                }
                _ => {
                    let draw = g.player(A).library.len();
                    let discard = add(&mut g, A, land, Hand);
                    activate(&mut g, target, &[]);
                    assert!(g.obj(target).tapped);
                    match n {
                        "Animal Boneyard" => {
                            let cost = [bear, mine]
                                .into_iter()
                                .find(|i| !g.battlefield.contains(i))
                                .unwrap();
                            assert_eq!(g.player(A).life, if cost == bear { 42 } else { 41 });
                            moved(&g, cost, Graveyard);
                        }
                        "Tin Street Market" => {
                            moved(&g, discard, Graveyard);
                            assert_eq!(g.player(A).library.len() + 1, draw);
                        }
                        _ => {
                            let ts = tokens(&g, A);
                            assert_eq!(ts.len(), 1);
                            assert_eq!(pt(&g, ts[0]), (1, 1));
                            assert!(g.chars(ts[0]).types.has_subtype("Squirrel"));
                        }
                    }
                }
            }
            return;
        }
        "Bonds of Faith" | "Mishra's Domination" => {
            for ok in [true, false] {
                let mut t = g.clone();
                let k = match (n, ok) {
                    ("Bonds of Faith", true) => put(&mut t, db, A, "Fugitive Wizard", Battlefield),
                    ("Mishra's Domination", false) => foe,
                    _ => bear,
                };
                let base = pt(&t, k);
                cast(&mut t, src, vec![Object(k)]);
                assert_eq!(t.obj(find(&t, A, n)).attached_to, Some(k));
                assert_eq!(
                    t.cant_block(k) || !t.can_block(k, if k == foe { bear } else { foe }),
                    !ok
                );
                let x = if ok { 2 } else { 0 };
                growth(&t, k, base, x, x);
                if n == "Bonds of Faith" {
                    next(&mut t);
                    next(&mut t);
                    assert_eq!(attacks208(&t, k), ok);
                }
            }
            return;
        }
        "Daybreak Coronet" | "Face of Divinity" => {
            let face = n == "Face of Divinity";
            if face {
                cast(&mut g, src, vec![Object(bear)]);
                assert_eq!(pt(&g, bear), (4, 4));
                assert!(!kw(&g, bear, Lifelink) && !kw(&g, bear, FirstStrike));
            } else {
                assert!(!can_aim208(&g, src, Object(bear)));
            }
            let k = put(&mut g, db, A, "Holy Strength", Hand);
            cast(&mut g, k, vec![Object(bear)]);
            if !face {
                cast(&mut g, src, vec![Object(bear)]);
                assert!(kw(&g, bear, Vigilance));
            }
            assert_eq!(pt(&g, bear), if face { (5, 6) } else { (6, 7) });
            assert!(kw(&g, bear, Lifelink) && kw(&g, bear, FirstStrike));
            return;
        }
        "Curse of Death's Hold" | "Curse of Exhaustion" | "Curse of the Nightly Hunt" => {
            cast(&mut g, src, vec![Player(B)]);
            find(&g, A, n);
            match n {
                "Curse of Death's Hold" => {
                    assert_eq!(pt(&g, bear), (2, 2));
                    assert_eq!(pt(&g, foe), (3, 3));
                    moved(&g, his, Graveyard);
                }
                "Curse of Exhaustion" => {
                    next(&mut g);
                    mana(&mut g, db, B);
                    for i in 0..2 {
                        let k = add(&mut g, B, his, Hand);
                        assert_eq!(casting(&g, B, k), i == 0);
                        if i == 0 {
                            cast(&mut g, k, vec![]);
                        }
                    }
                }
                _ => {
                    assert!(g.must_attack(foe) && g.must_attack(his));
                    assert!(!g.must_attack(bear));
                }
            }
            return;
        }
        "Petrify" | "Realmbreaker's Grasp" => {
            for h in ["Prodigal Sorcerer", "Llanowar Elves"] {
                let mut t = g.clone();
                let k = put(&mut t, db, A, h, Battlefield);
                next(&mut t);
                next(&mut t);
                assert!(!t.legal_actions_of_card(A, k).is_empty() || mana_ready208(&t, k));
                cast(&mut t, src, vec![Object(k)]);
                assert_eq!(t.obj(find(&t, A, n)).attached_to, Some(k));
                assert!(!attacks208(&t, k) && t.cant_block(k));
                assert_eq!(
                    !t.legal_actions_of_card(A, k).is_empty() || mana_ready208(&t, k),
                    n == "Realmbreaker's Grasp" && h == "Llanowar Elves"
                );
            }
            return;
        }
        "Lion Umbra"
        | "Eternal Thirst"
        | "Zealot's Conviction"
        | "Skeletal Grimace"
        | "Snake Umbra"
        | "Canopy Cover"
        | "Spectral Shield"
        | "Withercrown"
        | "Brainwash" => {
            if n == "Lion Umbra" {
                assert!(!can_aim208(&g, src, Object(bear)));
                counters208(&mut g, bear, CounterKind::P1P1, 1);
            }
            cast(&mut g, src, vec![Object(bear)]);
            let aura_id = find(&g, A, n);
            assert_eq!(g.obj(aura_id).attached_to, Some(bear));
            match n {
                "Lion Umbra" | "Skeletal Grimace" | "Snake Umbra" => {
                    let regen = n == "Skeletal Grimace";
                    if n == "Lion Umbra" {
                        assert_eq!(pt(&g, bear), (6, 6));
                        assert!(kw(&g, bear, Reach) && kw(&g, bear, Vigilance));
                    } else {
                        assert_eq!(pt(&g, bear), (3, 3));
                    }
                    if n == "Snake Umbra" {
                        let lib = g.player(A).library.len();
                        attack(&mut g, &[bear], B);
                        next(&mut g);
                        assert_eq!(g.player(A).library.len() + 1, lib);
                        next(&mut g);
                    }
                    if regen {
                        activate(&mut g, bear, &[]);
                    }
                    let j = put(&mut g, db, A, "Murder", Hand);
                    cast(&mut g, j, vec![Object(bear)]);
                    assert!(g.battlefield.contains(&bear));
                    if regen {
                        assert!(g.obj(bear).tapped);
                    } else {
                        moved(&g, aura_id, Graveyard);
                    }
                }
                "Eternal Thirst" => {
                    assert!(kw(&g, bear, Lifelink));
                    shock(&mut g, db, mine);
                    assert_eq!(plus(&g, bear), 0);
                    shock(&mut g, db, his);
                    assert_eq!(plus(&g, bear), 1);
                }
                "Zealot's Conviction" => {
                    poison208(&mut g, 2);
                    assert_eq!(pt(&g, bear), (3, 3));
                    assert!(!kw(&g, bear, FirstStrike));
                    poison208(&mut g, 1);
                    assert_eq!(pt(&g, bear), (4, 3));
                    assert!(kw(&g, bear, FirstStrike));
                }
                "Spectral Shield" | "Canopy Cover" => {
                    let cover = n == "Canopy Cover";
                    if cover {
                        assert!(!g.can_block(foe, bear) && g.can_block(drake, bear));
                    } else {
                        assert_eq!(pt(&g, bear), (2, 4));
                    }
                    for p in [A, B] {
                        let k = put(&mut g, db, p, "Shock", Hand);
                        assert!(can_aim208(&g, k, Object(foe)));
                        assert_eq!(can_aim208(&g, k, Object(bear)), p == A && cover);
                        next(&mut g);
                        mana(&mut g, db, B);
                    }
                }
                "Withercrown" => {
                    assert_eq!(pt(&g, bear), (0, 2));
                    next(&mut g);
                    next(&mut g);
                    assert_eq!(g.player(A).life, 39);
                    assert!(g.battlefield.contains(&bear));
                }
                _ => {
                    assert_eq!(g.attack_tax(bear, Player(B)).mana_value(), 3);
                    assert!(g.attack_is_free(mine, Player(B)));
                }
            }
            return;
        }
        "Avatar of Hope"
        | "Avatar of Will"
        | "Mothrider Cavalry"
        | "Huskburster Swarm"
        | "Sailors' Bane"
        | "Lumbering Megasloth"
        | "Scion of Draco"
        | "Karador, Ghost Chieftain"
        | "Phyrexian Broodstar" => {
            let paid = match n {
                "Avatar of Hope" => {
                    life(&mut g, A, 4);
                    assert_eq!(cost208(&g, src), 8);
                    life(&mut g, A, 3);
                    2
                }
                "Avatar of Will" => {
                    assert_eq!(cost208(&g, src), 8);
                    for k in g.player(B).hand.clone() {
                        g.dev(DevOp::Remove { card: k }).unwrap();
                        g.refresh();
                    }
                    2
                }
                "Mothrider Cavalry" => {
                    assert_eq!(cost208(&g, src), 2);
                    add(&mut g, A, src, Hand);
                    assert_eq!(cost208(&g, src), 2);
                    let j = add(&mut g, A, bear, Hand);
                    assert_eq!(cost208(&g, src), 4);
                    g.dev(DevOp::Remove { card: j }).unwrap();
                    g.refresh();
                    2
                }
                "Huskburster Swarm" => {
                    assert_eq!(cost208(&g, src), 7);
                    add(&mut g, A, bear, Exile);
                    add(&mut g, A, land, Graveyard);
                    6
                }
                "Sailors' Bane" => {
                    assert_eq!(cost208(&g, src), 8);
                    put(&mut g, db, A, "Divination", Exile);
                    7
                }
                "Lumbering Megasloth" => {
                    assert_eq!(cost208(&g, src), 12);
                    poison208(&mut g, 2);
                    counters208(&mut g, foe, CounterKind::P1P1, 3);
                    7
                }
                "Scion of Draco" => 2,
                "Phyrexian Broodstar" => {
                    assert_eq!(cost208(&g, src), 8);
                    add(&mut g, A, src, Battlefield);
                    7
                }
                _ => {
                    assert_eq!(cost208(&g, src), 7);
                    add(&mut g, A, bear, Graveyard);
                    6
                }
            };
            paid208(&mut g, src, paid);
            let id = find(&g, A, n);
            match n {
                "Mothrider Cavalry" => {
                    assert_eq!(pt(&g, bear), (3, 3));
                    assert_eq!(pt(&g, id), (2, 2));
                    assert_eq!(pt(&g, foe), (4, 4));
                }
                "Karador, Ghost Chieftain" => {
                    let ks = g.player(A).graveyard.clone();
                    assert!(casting(&g, A, ks[0]) && casting(&g, A, ks[2]));
                    play(&mut g, ks[0]);
                    find(&g, A, "Walking Corpse");
                    assert!(!casting(&g, A, ks[2]));
                }
                "Scion of Draco" => {
                    for (h, k) in [
                        ("Savannah Lions", Vigilance),
                        ("Fugitive Wizard", Hexproof),
                        ("Walking Corpse", Lifelink),
                        ("Goblin Piker", FirstStrike),
                        ("Runeclaw Bear", Trample),
                    ] {
                        let me = put(&mut g, db, A, h, Battlefield);
                        let opp = put(&mut g, db, B, h, Battlefield);
                        assert!(kw(&g, me, k.clone()) && !kw(&g, opp, k));
                    }
                }
                "Avatar of Hope" => {
                    next(&mut g);
                    advance(&mut g, None, |t| {
                        matches!(t.pending(), Decision::DeclareAttackers { .. })
                    });
                    act(
                        &mut g,
                        Action::DeclareAttackers {
                            attackers: vec![(foe, Player(A)), (drake, Player(A))],
                        },
                    );
                    advance(&mut g, None, |t| {
                        matches!(t.pending(), Decision::DeclareBlockers { .. })
                    });
                    act(
                        &mut g,
                        Action::DeclareBlockers {
                            blocks: vec![(id, foe), (id, drake)],
                        },
                    );
                    next(&mut g);
                    assert_eq!(g.player(A).life, 3);
                }
                "Lumbering Megasloth" => assert!(g.obj(id).tapped),
                "Phyrexian Broodstar" => {
                    assert_eq!(pt(&g, id), (2, 2));
                    add(&mut g, A, id, Battlefield);
                    assert_eq!(pt(&g, id), (3, 3));
                }
                _ => (),
            }
            return;
        }
        "Copy Artifact"
        | "Sculpting Steel"
        | "Copy Land"
        | "Phyrexian Metamorph"
        | "Quicksilver Gargantuan"
        | "Body Double"
        | "Undercover Operative"
        | "Vesuva"
        | "Progenitor Mimic" => {
            let target = match n {
                "Copy Artifact" | "Sculpting Steel" => mine,
                "Copy Land" | "Vesuva" => land,
                "Body Double" => g.player(A).graveyard[0],
                _ => bear,
            };
            let old = g.battlefield.clone();
            let action = if n == "Vesuva" {
                Action::PlayLand {
                    card: src,
                    back: false,
                }
            } else {
                Action::cast(src, vec![])
            };
            act(&mut g, action);
            advance(&mut g, Some(Object(target)), quiet);
            let id = *g.battlefield.iter().find(|i| !old.contains(i)).unwrap();
            assert_eq!(g.chars(id).name, g.obj(target).card.name);
            if target == land {
                assert!(g.chars(id).is(CardType::Land));
                assert_eq!(g.obj(id).tapped, n == "Vesuva");
            } else {
                let want = match n {
                    "Quicksilver Gargantuan" => (7, 7),
                    _ => pt(&g, target),
                };
                assert_eq!(pt(&g, id), want);
            }
            match n {
                "Copy Artifact" | "Copy Land" => assert!(g.chars(id).is(CardType::Enchantment)),
                "Phyrexian Metamorph" => assert!(g.chars(id).is(CardType::Artifact)),
                "Undercover Operative" => {
                    shock(&mut g, db, id);
                    assert!(g.battlefield.contains(&id));
                    assert_eq!(g.obj(id).damage, 0);
                }
                "Progenitor Mimic" => {
                    next(&mut g);
                    next(&mut g);
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 1);
                    assert_eq!(pt(&g, ts[0]), (2, 2));
                }
                _ => (),
            }
            return;
        }
        "War-Name Aspirant" => {
            for yes in [false, true] {
                let mut t = g.clone();
                if yes {
                    attack(&mut t, &[bear], B);
                    advance(&mut t, None, |u| quiet(u) && u.step == Step::Main2);
                }
                let id = fresh(&mut t);
                assert_eq!(plus(&t, id), i32::from(yes));
                assert!(!t.can_block(his, id) && t.can_block(foe, id));
            }
            return;
        }
        "Harmonic Sliver" | "Lavabelly Sliver" | "Dormant Sliver" => {
            let lib = g.player(A).library.len();
            for j in 1..=2 {
                let k = if j == 1 {
                    src
                } else {
                    put(&mut g, db, A, "Sentinel Sliver", Hand)
                };
                let aim = if n == "Harmonic Sliver" {
                    Object(if j == 1 { his } else { mine })
                } else {
                    Player(B)
                };
                act(&mut g, Action::cast(k, vec![]));
                advance(&mut g, Some(aim), quiet);
                match n {
                    "Harmonic Sliver" => {
                        moved(&g, if j == 1 { his } else { mine }, Graveyard);
                    }
                    "Lavabelly Sliver" => {
                        assert_eq!(g.player(A).life, 40 + j);
                        assert_eq!(g.player(B).life, 40 - j);
                    }
                    _ => {
                        assert_eq!(g.player(A).library.len(), lib - j as usize);
                        assert!(kw(
                            &g,
                            find(&g, A, if j == 1 { n } else { "Sentinel Sliver" }),
                            Defender
                        ));
                    }
                }
            }
            return;
        }
        "Delraich"
        | "Demon of Death's Gate"
        | "Stalwart Valkyrie"
        | "Vine Dryad"
        | "Spider-Man, Web-Slinger" => {
            let spider = n == "Spider-Man, Web-Slinger";
            let x = match n {
                "Delraich" | "Demon of Death's Gate" => {
                    setup(&mut g, db, "Walking Corpse", A, 3);
                    vec![]
                }
                "Stalwart Valkyrie" => vec![g.player(A).graveyard[0]],
                "Vine Dryad" => vec![add(&mut g, A, bear, Hand)],
                _ => {
                    tap(&mut g, bear);
                    vec![bear]
                }
            };
            let lands = if spider {
                1
            } else if n == "Stalwart Valkyrie" {
                2
            } else {
                0
            };
            let used = |t: &Game| {
                t.battlefield
                    .iter()
                    .filter(|&&k| t.obj(k).tapped && t.chars(k).is(CardType::Land))
                    .count()
            };
            alt208(
                &mut g,
                src,
                if spider {
                    AltCast::WebSlinging
                } else {
                    AltCast::Static(0)
                },
            );
            let id = find(&g, A, n);
            assert_eq!(used(&g), lands);
            match n {
                "Delraich" | "Demon of Death's Gate" => {
                    assert_eq!(g.player(A).graveyard.len(), 5);
                    assert_eq!(g.player(A).life, if n == "Delraich" { 40 } else { 34 });
                    assert_eq!(
                        g.player(A)
                            .graveyard
                            .iter()
                            .filter(|&&j| g.obj(j).card.name == "Walking Corpse")
                            .count(),
                        4
                    );
                }
                "Spider-Man, Web-Slinger" => {
                    moved(&g, x[0], Hand);
                }
                _ => {
                    moved(&g, x[0], Exile);
                    if n == "Vine Dryad" {
                        assert!(g.can_block(foe, id));
                        add(&mut g, B, land, Battlefield);
                        assert!(!g.can_block(foe, id));
                    }
                }
            }
            return;
        }
        "Blightsteel Colossus" | "Darksteel Colossus" | "Progenitus" => {
            let id = fresh(&mut g);
            let lib = g.player(A).library.len();
            if n == "Progenitus" {
                let k = put(&mut g, db, A, "Shock", Hand);
                assert!(!can_aim208(&g, k, Object(id)));
                assert!(!g.can_block(foe, id));
            } else {
                assert!(kw(&g, id, Indestructible));
            }
            let j = put(&mut g, db, A, "Altar's Reap", Hand);
            resolve208(
                &mut g,
                j,
                Choices {
                    sacrifice: vec![id],
                    ..Default::default()
                },
            );
            assert_eq!(g.player(A).library.len(), lib - 1);
            assert!(g
                .player(A)
                .library
                .iter()
                .chain(g.player(A).hand.iter())
                .any(|&k| g.obj(k).card.name == n));
            assert!(!g.battlefield.contains(&id));
            return;
        }
        "Grafted Identity" => {
            resolve208(
                &mut g,
                src,
                Choices {
                    sacrifice: vec![mine],
                    ..Choices::targets(vec![vec![Object(foe)]])
                },
            );
            moved(&g, mine, Graveyard);
            assert_eq!(g.obj(foe).controller, A);
            assert_eq!(pt(&g, foe), (5, 5));
            assert_eq!(g.obj(find(&g, A, n)).attached_to, Some(foe));
            return;
        }
        "Nighthowler" | "Chromanticore" | "Triton Wavebreaker" => {
            let mut t = g.clone();
            let id = fresh(&mut t);
            resolve208(
                &mut g,
                src,
                Choices {
                    bestow: true,
                    ..Choices::targets(vec![vec![Object(bear)]])
                },
            );
            let aura = find(&g, A, n);
            assert_eq!(g.obj(aura).attached_to, Some(bear));
            assert!(!g.is_creature(aura));
            match n {
                "Chromanticore" => {
                    assert_eq!(pt(&g, bear), (6, 6));
                    for kwd in [Flying, FirstStrike, Vigilance, Trample, Lifelink] {
                        assert!(kw(&g, bear, kwd.clone()) && kw(&t, id, kwd));
                    }
                }
                "Nighthowler" => {
                    assert_eq!(pt(&g, bear), (4, 4));
                    assert_eq!(pt(&t, id), (2, 2));
                    add(&mut g, A, bear, Graveyard);
                    assert_eq!(pt(&g, bear), (5, 5));
                }
                _ => {
                    assert_eq!(pt(&g, bear), (3, 3));
                    for (u, j) in [(&mut g, bear), (&mut t, id)] {
                        let base = pt(u, j);
                        let k = put(u, db, A, "Shock", Hand);
                        cast(u, k, vec![Player(B)]);
                        growth(u, j, base, 1, 1);
                    }
                }
            }
            let k = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, k, vec![Object(bear)]);
            assert!(g.battlefield.contains(&aura) && g.is_creature(aura));
            assert_eq!(g.obj(aura).attached_to, None);
            return;
        }
        "Underworld Charger"
        | "Underworld Rage-Hound"
        | "Tenacious Underdog"
        | "Sabin, Master Monk"
        | "Timeline Culler"
        | "Undead Sprinter" => {
            let k = add(&mut g, A, src, Graveyard);
            match n {
                "Underworld Charger" | "Underworld Rage-Hound" => {
                    assert!(!casting(&g, A, k));
                    add(&mut g, A, mine, Graveyard);
                    alt208(&mut g, k, AltCast::Escape);
                    assert_eq!(g.player(A).exile.len(), 3);
                    let id = find(&g, A, n);
                    if n == "Underworld Charger" {
                        assert_eq!(plus(&g, id), 2);
                        assert!(g.cant_block(id));
                    } else {
                        assert_eq!(plus(&g, id), 1);
                        assert!(g.must_attack(id));
                    }
                }
                "Tenacious Underdog" | "Sabin, Master Monk" => {
                    let lib = g.player(A).library.len();
                    alt208(&mut g, k, AltCast::Blitz);
                    let id = find(&g, A, n);
                    assert!(kw(&g, id, Haste));
                    if n == "Tenacious Underdog" {
                        assert_eq!(g.player(A).life, 38);
                    } else {
                        moved(&g, src, Graveyard);
                    }
                    next(&mut g);
                    moved(&g, id, Graveyard);
                    assert_eq!(g.player(A).library.len() + 1, lib);
                }
                "Timeline Culler" => {
                    alt208(&mut g, k, AltCast::Warp);
                    assert_eq!(g.player(A).life, 38);
                    let id = find(&g, A, n);
                    next(&mut g);
                    let x = moved(&g, id, Exile);
                    next(&mut g);
                    play(&mut g, x);
                    find(&g, A, n);
                }
                _ => {
                    assert!(!casting(&g, A, k));
                    shock(&mut g, db, mine);
                    assert!(casting(&g, A, k));
                    play(&mut g, k);
                    let id = find(&g, A, n);
                    assert_eq!(plus(&g, id), 1);
                }
            }
            return;
        }
        "Raging Goblinoids" | "Spider-Islanders" | "Swarm, Being of Bees" => {
            let k = put(&mut g, db, A, "Faithless Looting", Hand);
            cast(&mut g, k, vec![]);
            let discarded = moved(&g, src, Graveyard);
            alt208(&mut g, discarded, AltCast::Mayhem);
            find(&g, A, n);
            return;
        }
        "Tectonic Reformation" => {
            let mut t = g.clone();
            let lib = t.player(A).library.len();
            activate(&mut t, src, &[]);
            moved(&t, src, Graveyard);
            assert_eq!(t.player(A).library.len() + 1, lib);
        }
        "Tectonic Split" => {
            let lands: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&i| g.obj(i).controller == A && g.chars(i).is(CardType::Land))
                .collect();
            let count = lands.len().div_ceil(2);
            resolve208(
                &mut g,
                src,
                Choices {
                    sacrifice: lands[..count].to_vec(),
                    ..Default::default()
                },
            );
            find(&g, A, n);
            assert_eq!(
                lands.iter().filter(|i| !g.battlefield.contains(i)).count(),
                count
            );
            let j = lands[count];
            untap208(&mut g, j);
            let a = g
                .legal_mana_actions(A, &|o| o == j)
                .into_iter()
                .find(|a| matches!(a,Action::ActivateMana{index,color:Some(_),..}if *index>0))
                .unwrap();
            act(&mut g, a);
            assert!(g.player(A).pool.counts().contains(&3));
            return;
        }
        "Ancient Imperiosaur" => {
            for taps in [vec![mine], vec![mine, bear]] {
                let mut t = g.clone();
                resolve208(
                    &mut t,
                    src,
                    Choices {
                        tap_to_pay: taps.clone(),
                        ..Default::default()
                    },
                );
                let id = find(&t, A, n);
                let x = taps.len() as i32 * 2;
                assert!(taps.iter().all(|&k| t.obj(k).tapped));
                assert_eq!(plus(&t, id), x);
                assert_eq!(pt(&t, id), (6 + x, 6 + x));
            }
            return;
        }
        "Sheriff of Safe Passage"
        | "Blacksnag Buzzard"
        | "Freestrider Commando"
        | "Visage Bandit" => {
            let mut t = g.clone();
            if n != "Visage Bandit" {
                let j = fresh(&mut t);
                assert_eq!(
                    plus(&t, j),
                    if n == "Sheriff of Safe Passage" { 3 } else { 0 }
                );
            }
            activate(&mut g, src, &[]);
            let ex = moved(&g, src, Exile);
            assert!(!casting(&g, A, ex));
            next(&mut g);
            next(&mut g);
            if n == "Blacksnag Buzzard" {
                shock(&mut g, db, mine);
            }
            let old = g.battlefield.clone();
            let a = g
                .legal_actions_of_card(A, ex)
                .into_iter()
                .find(
                    |a| matches!(a,Action::Cast{choices,..}if choices.alt==Some(AltCast::Plotted)),
                )
                .unwrap();
            act(&mut g, a);
            advance(&mut g, Some(Object(bear)), quiet);
            let j = *g.battlefield.iter().find(|i| !old.contains(i)).unwrap();
            match n {
                "Visage Bandit" => {
                    assert_eq!(g.chars(j).name, "Runeclaw Bear");
                    assert!(
                        g.chars(j).types.has_subtype("Shapeshifter")
                            && g.chars(j).types.has_subtype("Rogue")
                    );
                }
                _ => {
                    assert_eq!(g.obj(j).card.name, n);
                    assert_eq!(
                        plus(&g, j),
                        match n {
                            "Blacksnag Buzzard" => 1,
                            "Freestrider Commando" => 2,
                            _ => 3,
                        }
                    );
                }
            }
            return;
        }
        "Primal Whisperer"
        | "Bubble Smuggler"
        | "Crowd-Control Warden"
        | "Rampaging Ursaguana"
        | "Arno Dorian"
        | "Bayek of Siwa" => {
            let old = g.battlefield.clone();
            resolve208(
                &mut g,
                src,
                Choices {
                    face_down: true,
                    ..Default::default()
                },
            );
            let id = *g.battlefield.iter().find(|i| !old.contains(i)).unwrap();
            assert!(g.is_face_down(id));
            assert_eq!(pt(&g, id), (2, 2));
            activate(&mut g, id, &[]);
            assert!(!g.is_face_down(id));
            match n {
                "Bubble Smuggler" => {
                    assert_eq!(plus(&g, id), 4);
                    assert_eq!(pt(&g, id), (6, 5));
                }
                "Crowd-Control Warden" => {
                    assert_eq!(plus(&g, id), 2);
                    assert_eq!(pt(&g, id), (6, 6));
                }
                "Primal Whisperer" => {
                    assert_eq!(pt(&g, id), (2, 2));
                    let j = add(&mut g, A, id, Hand);
                    resolve208(
                        &mut g,
                        j,
                        Choices {
                            face_down: true,
                            ..Default::default()
                        },
                    );
                    assert_eq!(pt(&g, id), (4, 4));
                }
                "Rampaging Ursaguana" => {
                    attack(&mut g, &[id], B);
                    assert_eq!(pt(&g, id), (6, 6));
                    next(&mut g);
                    next(&mut g);
                    attack(&mut g, &[id], B);
                    assert_eq!(pt(&g, id), (8, 8));
                }
                "Arno Dorian" => {
                    let j = put(&mut g, db, A, "Royal Assassin", Battlefield);
                    assert_eq!(pt(&g, j), (3, 1));
                    assert_eq!(pt(&g, bear), (2, 2));
                }
                _ => {
                    assert!(kw(&g, mine, DoubleStrike) && !kw(&g, bear, DoubleStrike));
                    next(&mut g);
                    assert!(!kw(&g, mine, DoubleStrike));
                }
            }
            return;
        }
        "Armament of Nyx" => {
            for enchantment in [false, true] {
                let mut t = g.clone();
                let k = if enchantment {
                    put(&mut t, db, A, "Nyxborn Courser", Battlefield)
                } else {
                    bear
                };
                cast(&mut t, src, vec![Object(k)]);
                assert_eq!(kw(&t, k, DoubleStrike), enchantment);
                if !enchantment {
                    attack(&mut t, &[bear], B);
                    next(&mut t);
                    assert_eq!(t.player(B).life, 40);
                }
            }
            return;
        }
        "Gift of the Deity" => {
            let mut t = g.clone();
            let k = put(&mut t, db, A, "Walking Corpse", Battlefield);
            cast(&mut t, src, vec![Object(k)]);
            assert!(kw(&t, k, Deathtouch));
            assert_eq!(pt(&t, k), (3, 3));
            cast(&mut g, src, vec![Object(bear)]);
            assert_eq!(pt(&g, bear), (3, 3));
            assert!(!kw(&g, bear, Deathtouch));
            attack(&mut g, &[bear], B);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(foe, bear), (his, bear), (drake, bear)],
                },
            );
            return;
        }
        "Farmstead" | "Snow Devil" | "Essence Leak" | "Brand of Ill Omen" | "Indomitable Might"
        | "Glacial Plating" => {
            let host = if n == "Farmstead" { land } else { bear };
            cast(&mut g, src, vec![Object(host)]);
            let id = find(&g, A, n);
            assert_eq!(g.obj(id).attached_to, Some(host));
            match n {
                "Farmstead" => {
                    next(&mut g);
                    advance(&mut g, None, |t| {
                        matches!(
                            t.pending(),
                            Decision::PickOptions {
                                purpose: Purpose::PayCost,
                                ..
                            }
                        )
                    });
                    act(&mut g, Action::yes(true));
                    pass(&mut g);
                    assert_eq!(g.player(A).life, 41);
                }
                "Snow Devil" => {
                    assert!(kw(&g, bear, Flying) && !kw(&g, bear, FirstStrike));
                    put(&mut g, db, A, "Snow-Covered Forest", Battlefield);
                    next(&mut g);
                    advance(&mut g, None, |u| {
                        matches!(u.pending(), Decision::DeclareAttackers { .. })
                    });
                    act(
                        &mut g,
                        Action::DeclareAttackers {
                            attackers: vec![(foe, Player(A))],
                        },
                    );
                    block208(&mut g, bear, foe);
                    assert!(kw(&g, bear, FirstStrike));
                }
                "Essence Leak" => {
                    next(&mut g);
                    next(&mut g);
                    moved(&g, bear, Graveyard);
                }
                "Brand of Ill Omen" => {
                    let j = add(&mut g, A, mine, Hand);
                    let k = put(&mut g, db, A, "Shock", Hand);
                    assert!(!casting(&g, A, j) && casting(&g, A, k));
                    next(&mut g);
                    next(&mut g);
                    moved(&g, id, Graveyard);
                    assert!(casting(&g, A, j));
                }
                "Indomitable Might" => {
                    assert_eq!(pt(&g, bear), (5, 5));
                    attack(&mut g, &[bear], B);
                    block208(&mut g, his, bear);
                    next(&mut g);
                    assert_eq!(g.player(B).life, 35);
                    assert!(g.battlefield.contains(&his));
                }
                "Glacial Plating" => {
                    assert_eq!(pt(&g, bear), (2, 2));
                    counters208(&mut g, id, CounterKind::Named("AGE".into()), 2);
                    assert_eq!(pt(&g, bear), (8, 8));
                    next(&mut g);
                    next(&mut g);
                    moved(&g, id, Graveyard);
                }
                _ => unreachable!(),
            }
            return;
        }
        "Chomping Kavu" | "Gloomfang Mauler" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(bear)), quiet);
            let id = find(&g, A, n);
            assert_eq!(plus(&g, bear), if n == "Chomping Kavu" { 1 } else { 2 });
            if n == "Chomping Kavu" {
                assert!(!g.can_block(his, bear) && g.can_block(foe, bear));
                next(&mut g);
                assert!(g.can_block(his, bear) && !g.can_block(his, id));
            } else {
                assert!(kw(&g, bear, Menace) && kw(&g, id, Menace));
                let mut trial = g.clone();
                attack(&mut trial, &[bear], B);
                advance(&mut trial, None, |t| matches!(t.pending(), Decision::DeclareBlockers { .. }));
                assert!(trial.clone().submit(B, Action::DeclareBlockers { blocks: vec![(foe,bear)] }).is_err());
                act(&mut trial, Action::DeclareBlockers { blocks: vec![(foe,bear),(drake,bear)] });
                next(&mut g);
                assert!(!kw(&g, bear, Menace));
                next(&mut g);
                attack(&mut g, &[id], B);
                advance(&mut g, None, |t| matches!(t.pending(), Decision::DeclareBlockers { .. }));
                assert!(g.clone().submit(B, Action::DeclareBlockers { blocks: vec![(foe,id)] }).is_err());
                act(&mut g, Action::DeclareBlockers { blocks: vec![(foe,id),(drake,id)] });
            }
            return;
        }
        "Devouring Hellion" | "Hellkite Hatchling" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(bear)), quiet);
            let id = find(&g, A, n);
            moved(&g, bear, Graveyard);
            assert_eq!(plus(&g, id), if n == "Devouring Hellion" { 2 } else { 1 });
            if n == "Hellkite Hatchling" {
                assert!(kw(&g, id, Flying) && kw(&g, id, Trample));
            }
            return;
        }
        "Drownyard Behemoth" | "Thrasta, Tempest's Roar" => {
            if n == "Drownyard Behemoth" {
                alt208(&mut g, src, AltCast::Emerge);
                assert!(g.player(A).graveyard.len() == 3);
            } else {
                assert_eq!(cost208(&g, src), 12);
                let k = add(&mut g, A, mine, Hand);
                cast(&mut g, k, vec![]);
                paid208(&mut g, src, 9);
            }
            let id = find(&g, A, n);
            assert!(kw(&g, id, Hexproof));
            next(&mut g);
            assert!(!kw(&g, id, Hexproof));
            return;
        }
        "Petrified Wood-Kin" => {
            let k = put(&mut g, db, A, "Shock", Hand);
            cast(&mut g, k, vec![Player(B)]);
            let id = fresh(&mut g);
            assert_eq!(plus(&g, id), 2);
            let j = put(&mut g, db, A, "Shock", Hand);
            assert!(can_aim208(&g, j, Object(bear)) && !can_aim208(&g, j, Object(id)));
            return;
        }
        "Phyrexian Marauder" => {
            resolve208(
                &mut g,
                src,
                Choices {
                    x: 3,
                    ..Default::default()
                },
            );
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 3);
            assert!(g.cant_block(j));
            assert_eq!(g.attack_tax(j, Player(B)).mana_value(), 3);
            return;
        }
        "Brighthearth Banneret" => {
            let mut t = g.clone();
            activate(&mut t, src, &[Object(bear)]);
            assert_eq!(plus(&t, bear), 1);
            moved(&t, src, Graveyard);
            fresh(&mut g);
            let k = put(&mut g, db, A, "Air Elemental", Hand);
            paid208(&mut g, k, 4);
            let j = put(&mut g, db, A, "Goblin Piker", Hand);
            paid208(&mut g, j, 1);
            return;
        }
        _ => {}
    }
    let id = fresh(&mut g);
    match n {
        "Yavimaya Kavu" => {
            assert_eq!(pt(&g, id), (1, 3));
            put(&mut g, db, B, "Goblin Piker", Battlefield);
            assert_eq!(pt(&g, id), (2, 3));
            add(&mut g, A, bear, Battlefield);
            assert_eq!(pt(&g, id), (2, 4));
        }
        "Ascendant Evincar" => {
            assert_eq!(pt(&g, id), (3, 3));
            assert_eq!(pt(&g, bear), (1, 1));
            assert_eq!(pt(&g, foe), (3, 3));
            moved(&g, mine, Graveyard);
            moved(&g, his, Graveyard);
            for p in [A, B] {
                let k = put(&mut g, db, p, "Walking Corpse", Battlefield);
                assert_eq!(pt(&g, k), (3, 3));
            }
        }
        "Grimdancer" => assert_eq!(
            [Menace, Deathtouch, Lifelink]
                .into_iter()
                .filter(|k| kw(&g, id, k.clone()))
                .count(),
            2
        ),
        "Knight of Grace" | "Knight of Malice" => {
            let grace = n == "Knight of Grace";
            let base = pt(&g, id);
            put(
                &mut g,
                db,
                B,
                if grace {
                    "Walking Corpse"
                } else {
                    "Savannah Lions"
                },
                Battlefield,
            );
            growth(&g, id, base, 1, 0);
            next(&mut g);
            mana(&mut g, db, B);
            let k = put(
                &mut g,
                db,
                B,
                if grace { "Murder" } else { "Pacifism" },
                Hand,
            );
            assert!(can_aim208(&g, k, Object(bear)));
            assert!(!can_aim208(&g, k, Object(id)));
            let x = put(&mut g, db, B, "Shock", Hand);
            assert!(can_aim208(&g, x, Object(id)));
        }
        "Isleback Spawn" => {
            assert_eq!(pt(&g, id), (4, 8));
            for _ in 0..3 {
                let k = put(&mut g, db, A, "Divination", Hand);
                cast(&mut g, k, vec![]);
                assert_eq!(
                    pt(&g, id),
                    if g.player(A).library.len() <= 20 {
                        (8, 16)
                    } else {
                        (4, 8)
                    }
                );
            }
        }
        "Gnarled Sage" => {
            assert!(!kw(&g, id, Vigilance));
            assert_eq!(pt(&g, id), (4, 4));
            let k = put(&mut g, db, A, "Divination", Hand);
            cast(&mut g, k, vec![]);
            assert_eq!(pt(&g, id), (4, 6));
            assert!(kw(&g, id, Vigilance));
            next(&mut g);
            assert_eq!(pt(&g, id), (4, 4));
            assert!(!kw(&g, id, Vigilance));
        }
        "Ivory Guardians" => {
            assert_eq!(pt(&g, id), (3, 3));
            put(&mut g, db, A, "Goblin Piker", Battlefield);
            assert_eq!(pt(&g, id), (3, 3));
            put(&mut g, db, B, "Goblin Piker", Battlefield);
            assert_eq!(pt(&g, id), (4, 4));
        }
        "Tenacious Hunter" => {
            for delta in [1, -1] {
                assert_eq!(kw(&g, id, Vigilance), delta < 0);
                assert_eq!(kw(&g, id, Deathtouch), delta < 0);
                counters208(&mut g, foe, CounterKind::M1M1, delta);
            }
            assert!(!kw(&g, id, Vigilance) && !kw(&g, id, Deathtouch));
        }
        "Skyward Spider" => {
            assert!(!kw(&g, id, Flying));
            counters208(&mut g, id, CounterKind::P1P1, 1);
            assert!(kw(&g, id, Flying));
            counters208(&mut g, id, CounterKind::P1P1, -1);
            assert!(!kw(&g, id, Flying));
        }
        "Incisor Steed" => {
            poison208(&mut g, 2);
            assert_eq!(pt(&g, id), (1, 4));
            poison208(&mut g, 1);
            assert_eq!(pt(&g, id), (1, 4));
            add(&mut g, A, mine, Battlefield);
            assert_eq!(pt(&g, id), (4, 4));
            poison208(&mut g, -1);
            assert_eq!(pt(&g, id), (1, 4));
        }
        "Boneshard Slasher" => {
            while g.player(A).graveyard.len() < 7 {
                assert_eq!(pt(&g, id), (1, 1));
                add(&mut g, A, land, Graveyard);
            }
            assert_eq!(pt(&g, id), (3, 3));
            let k = put(&mut g, db, A, "Giant Growth", Hand);
            cast(&mut g, k, vec![Object(id)]);
            moved(&g, id, Graveyard);
        }
        "Gobhobbler Rats" => {
            assert_eq!(pt(&g, id), (3, 2));
            activate(&mut g, id, &[]);
            add(&mut g, A, land, Hand);
            assert_eq!(pt(&g, id), (2, 2));
            assert!(g.legal_actions_of_card(A, id).is_empty());
            shock(&mut g, db, id);
            assert!(g.battlefield.contains(&id) && g.obj(id).tapped);
        }
        "Solemnity" => {
            let k = put(&mut g, db, A, "Common Bond", Hand);
            resolve208(
                &mut g,
                k,
                Choices::targets(vec![vec![Object(bear)], vec![Object(foe)]]),
            );
            assert_eq!(plus(&g, bear) + plus(&g, foe), 0);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == "Common Bond"));
            let j = put(&mut g, db, A, "Glistener Elf", Hand);
            cast(&mut g, j, vec![]);
            let elf = find(&g, A, "Glistener Elf");
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[elf], B);
            next(&mut g);
            assert_eq!(g.player(B).life, 40);
            for p in [A, B] {
                assert_eq!(g.poison(p), 0);
            }
        }
        "Ninja's Kunai" | "Panther Habit" | "Pathway Arrows" | "Power Fist"
        | "Hulkbuster Armor" => {
            activate(&mut g, id, &[Object(bear)]);
            assert_eq!(g.obj(id).attached_to, Some(bear));
            match n {
                "Ninja's Kunai" => {
                    activate(&mut g, bear, &[Player(B)]);
                    moved(&g, id, Graveyard);
                    assert!(g.obj(bear).tapped);
                    assert_eq!(g.player(B).life, 37);
                }
                "Panther Habit" => {
                    shock(&mut g, db, bear);
                    assert_eq!(plus(&g, bear), 2);
                    assert_eq!(g.obj(bear).damage, 0);
                    assert_eq!(pt(&g, bear), (4, 4));
                }
                "Power Fist" => {
                    assert!(kw(&g, bear, Trample));
                    attack(&mut g, &[bear], B);
                    next(&mut g);
                    assert_eq!(plus(&g, bear), 2);
                    assert_eq!(g.player(B).life, 38);
                }
                "Pathway Arrows" => {
                    counters208(&mut g, his, CounterKind::P1P1, 1);
                    for k in [his, foe] {
                        untap208(&mut g, bear);
                        activate(&mut g, bear, &[Object(k)]);
                        assert_eq!(g.obj(k).damage, 1);
                        assert_eq!(g.obj(k).tapped, k == his);
                    }
                }
                _ => {
                    assert_eq!(pt(&g, bear), (9, 9));
                    assert!(kw(&g, bear, Flying));
                }
            }
        }
        "Bootleggers' Stash" => {
            untap208(&mut g, land);
            activate(&mut g, land, &[]);
            assert!(g.obj(land).tapped);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert!(g.chars(ts[0]).types.has_subtype("Treasure"));
        }
        "Co-Option Adjutant" | "Locutus of Borg" | "Tempered Sliver" | "Cyberman Patrol" => {
            let k = if n == "Tempered Sliver" {
                put(&mut g, db, A, "Sentinel Sliver", Battlefield)
            } else {
                mine
            };
            if k != mine {
                next(&mut g);
                next(&mut g);
            }
            let lib = g.player(A).library.len();
            attack(&mut g, &[k], B);
            if n == "Cyberman Patrol" {
                block208(&mut g, foe, k);
            }
            next(&mut g);
            match n {
                "Tempered Sliver" => assert_eq!(plus(&g, k), 1),
                "Co-Option Adjutant" => assert_eq!(g.player(A).library.len() + 1, lib),
                "Cyberman Patrol" => assert_eq!(g.player(B).life, 37),
                _ => {
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 1);
                    assert!(g.chars(ts[0]).types.has_subtype("Borg"));
                    assert_eq!(pt(&g, ts[0]), (1, 1));
                }
            }
        }
        "Acidic Sliver" | "Hollowhead Sliver" | "Crypt Sliver" | "Poultice Sliver"
        | "Psionic Sliver" | "Sedge Sliver" | "Spiteful Sliver" => {
            let k = put(&mut g, db, A, "Sentinel Sliver", Battlefield);
            next(&mut g);
            next(&mut g);
            match n {
                "Acidic Sliver" | "Psionic Sliver" => {
                    activate(&mut g, k, &[Player(B)]);
                    moved(&g, k, Graveyard);
                    assert_eq!(g.player(B).life, 38);
                }
                "Hollowhead Sliver" => {
                    let lib = g.player(A).library.len();
                    let discard = g.player(A).hand[0];
                    activate(&mut g, k, &[]);
                    moved(&g, discard, Graveyard);
                    assert!(g.obj(k).tapped);
                    assert_eq!(g.player(A).library.len() + 1, lib);
                }
                "Spiteful Sliver" => {
                    let j = put(&mut g, db, A, "Shock", Hand);
                    act(&mut g, Action::cast(j, vec![Object(k)]));
                    advance(&mut g, Some(Player(B)), quiet);
                    assert_eq!(g.player(B).life, 38);
                }
                _ => {
                    if n == "Sedge Sliver" {
                        assert_eq!(pt(&g, k), (3, 3));
                        activate(&mut g, k, &[]);
                    } else {
                        activate(&mut g, id, &[Object(k)]);
                        assert!(g.obj(id).tapped);
                    }
                    let j = put(&mut g, db, A, "Murder", Hand);
                    cast(&mut g, j, vec![Object(k)]);
                    assert!(g.battlefield.contains(&k) && g.obj(k).tapped);
                }
            }
        }
        "The Juzam Master" => {
            assert_eq!(pt(&g, id), (5, 5));
            assert_eq!(pt(&g, bear), (3, 2));
            assert_eq!(pt(&g, foe), (4, 4));
            next(&mut g);
            assert_eq!(g.player(B).life, 40);
            next(&mut g);
            assert_eq!(g.player(A).life, 37);
        }
        "Daru Warchief" | "Goblin Warchief" | "Undead Warchief" | "Herald of Slaanesh" => {
            let (h, expected, paid, buff) = match n {
                "Daru Warchief" => ("Glory Seeker", (3, 4), 1, (2, 3)),
                "Goblin Warchief" => ("Goblin Piker", (2, 1), 1, (2, 2)),
                "Undead Warchief" => ("Walking Corpse", (4, 3), 1, (3, 2)),
                _ => (n, (2, 2), 1, (2, 2)),
            };
            if n == "Herald of Slaanesh" {
                assert!(!kw(&g, id, Haste));
            }
            let k = put(&mut g, db, A, h, Hand);
            paid208(&mut g, k, paid);
            let obj = *g
                .battlefield
                .iter()
                .find(|&&j| j != id && g.obj(j).card.name == h && g.obj(j).controller == A)
                .unwrap();
            assert_eq!(pt(&g, obj), expected);
            assert_eq!(pt(&g, id), buff);
            if matches!(n, "Goblin Warchief" | "Herald of Slaanesh") {
                assert!(kw(&g, obj, Haste));
                assert!(kw(&g, id, Haste));
            }
            let k = add(&mut g, A, bear, Hand);
            assert_eq!(cost208(&g, k), 2);
        }
        "Locket of Yesterdays" => {
            let x = put(&mut g, db, A, "Divination", Hand);
            for i in 0..=2 {
                assert_eq!(cost208(&g, x), 3 - i);
                if i < 2 {
                    add(&mut g, A, x, Graveyard);
                }
            }
            let lib = g.player(A).library.len();
            paid208(&mut g, x, 1);
            assert_eq!(g.player(A).library.len() + 2, lib);
        }
        "Field of Dreams" | "Wizened Snitches" | "Sphinx of Jwar Isle" | "Goblin Spy" => {
            for p in [A, B] {
                for q in [A, B] {
                    assert_eq!(
                        g.may_look_at_top(p, q),
                        match n {
                            "Sphinx of Jwar Isle" => p == A && q == A,
                            "Goblin Spy" => p == A,
                            _ => true,
                        }
                    );
                }
            }
        }
        "Head of the Hunt" => {
            shock(&mut g, db, mine);
            moved(&g, mine, Graveyard);
            assert!(tokens(&g, A).is_empty());
            shock(&mut g, db, his);
            moved(&g, his, Exile);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 1);
            assert!(g.chars(ts[0]).types.has_subtype("Wolf"));
            assert_eq!(pt(&g, ts[0]), (2, 2));
        }
        "The Mindskinner" | "Szadek, Lord of Secrets" => {
            let mind = n == "The Mindskinner";
            if mind {
                assert!(!g.can_block(foe, id) && !g.can_block(drake, id));
            }
            next(&mut g);
            next(&mut g);
            let old = g.player(B).library.len();
            attack(&mut g, &[id], B);
            advance(&mut g, None, |u| quiet(u) && u.step == Step::Main2);
            assert_eq!(g.player(B).life, 40);
            assert_eq!(old - g.player(B).library.len(), if mind { 10 } else { 5 });
            if !mind {
                assert_eq!(plus(&g, id), 5);
            }
        }
        "Timber Protector" => {
            let k = put(&mut g, db, A, "Treefolk Seedlings", Battlefield);
            assert!(kw(&g, k, Indestructible) && kw(&g, land, Indestructible));
            assert!(!kw(&g, id, Indestructible) && !kw(&g, bear, Indestructible));
            let old = pt(&g, k);
            let x = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, x, vec![Object(id)]);
            growth(&g, k, old, -1, -1);
            assert!(!kw(&g, k, Indestructible) && !kw(&g, land, Indestructible));
        }
        "Blind-Spot Giant" | "Wirecat" | "Training Drone" | "Pillar of War" | "Novice Knight"
        | "Walking Dream" | "Lurker" | "Tromokratis" => {
            next(&mut g);
            next(&mut g);
            match n {
                "Walking Dream" => {
                    assert!(!g.can_block(foe, id));
                    attack(&mut g, &[id], B);
                    next(&mut g);
                    next(&mut g);
                    assert!(g.obj(id).tapped);
                }
                "Lurker" => {
                    let k = put(&mut g, db, A, "Shock", Hand);
                    assert!(!can_aim208(&g, k, Object(id)) && can_aim208(&g, k, Object(foe)));
                    attack(&mut g, &[id], B);
                    assert!(can_aim208(&g, k, Object(id)));
                }
                "Tromokratis" => {
                    assert!(kw(&g, id, Hexproof));
                    attack(&mut g, &[id], B);
                    assert!(!kw(&g, id, Hexproof));
                    advance(&mut g, None, |u| {
                        matches!(u.pending(), Decision::DeclareBlockers { .. })
                    });
                    assert!(g
                        .clone()
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(foe, id)]
                            }
                        )
                        .is_err());
                    act(
                        &mut g,
                        Action::DeclareBlockers {
                            blocks: vec![(foe, id), (drake, id), (his, id)],
                        },
                    );
                }
                _ => {
                    let before = n == "Wirecat";
                    assert_eq!(attacks208(&g, id), before);
                    let both = matches!(n, "Blind-Spot Giant" | "Wirecat" | "Training Drone");
                    if both {
                        assert_eq!(!g.cant_block(id) && g.can_block(id, foe), before);
                    }
                    match n {
                        "Blind-Spot Giant" => {
                            put(&mut g, db, A, "Hill Giant", Battlefield);
                        }
                        "Training Drone" => {
                            let k = put(&mut g, db, A, "Darksteel Axe", Battlefield);
                            activate(&mut g, k, &[Object(id)]);
                        }
                        _ => {
                            let k = put(&mut g, db, A, "Holy Strength", Hand);
                            cast(&mut g, k, vec![Object(id)]);
                        }
                    }
                    assert_eq!(attacks208(&g, id), !before);
                    if both {
                        assert_eq!(!g.cant_block(id) && g.can_block(id, foe), !before);
                    }
                }
            }
        }
        "Song of Serenity" => {
            assert!(attacks208(&g, bear));
            let k = put(&mut g, db, A, "Holy Strength", Hand);
            cast(&mut g, k, vec![Object(bear)]);
            assert!(!attacks208(&g, bear) && g.cant_block(bear));
            assert!(attacks208(&g, mine) && !g.cant_block(mine));
        }
        "Kulrath Knight" => {
            counters208(&mut g, bear, CounterKind::P1P1, 1);
            counters208(&mut g, foe, CounterKind::P1P1, 1);
            assert!(attacks208(&g, bear) && !g.cant_block(bear));
            assert!(g.cant_block(foe));
            next(&mut g);
            assert!(
                !g.attack_candidates().contains(&foe) && g.attack_candidates().contains(&drake)
            );
        }
        "Frenzied Saddlebrute" => {
            let k = add(&mut g, A, bear, Hand);
            cast(&mut g, k, vec![]);
            let j = *g
                .battlefield
                .iter()
                .find(|&&x| x != bear && g.obj(x).card.name == "Runeclaw Bear")
                .unwrap();
            assert!(attacks208(&g, j) && !kw(&g, j, Haste));
            attack(&mut g, &[j], B);
            next(&mut g);
            assert_eq!(g.player(B).life, 38);
        }
        "Warmonger's Chariot" | "Rolling Stones" | "Guardians of Oboro" => {
            let j = put(&mut g, db, A, "Wall of Wood", Battlefield);
            next(&mut g);
            next(&mut g);
            if n != "Rolling Stones" {
                assert!(!attacks208(&g, j));
            }
            if n == "Warmonger's Chariot" {
                activate(&mut g, id, &[Object(j)]);
                assert_eq!(pt(&g, j), (2, 5));
            }
            if n == "Guardians of Oboro" {
                counters208(&mut g, j, CounterKind::P1P1, 1);
                assert!(!attacks208(&g, id));
            }
            assert!(attacks208(&g, j));
            attack(&mut g, &[j], B);
            assert!(g.obj(j).tapped);
        }
        "Sedris, the Traitor King"
        | "Solemn Doomguide"
        | "Dregscape Sliver"
        | "Young Deathclaws" => {
            let k = match n {
                "Solemn Doomguide" => put(&mut g, db, A, "Fugitive Wizard", Graveyard),
                "Dregscape Sliver" => put(&mut g, db, A, "Sentinel Sliver", Graveyard),
                _ => g.player(A).graveyard[0],
            };
            let host = g.obj(k).card.name.clone();
            if n == "Young Deathclaws" {
                activate(&mut g, k, &[Object(bear)]);
                moved(&g, k, Exile);
                assert_eq!(plus(&g, bear), 2);
            } else {
                activate(&mut g, k, &[]);
                let j = find(&g, A, &host);
                assert!(kw(&g, j, Haste));
                next(&mut g);
                moved(&g, j, Exile);
            }
        }
        "Tectonic Reformation" | "Rhet-Tomb Mystic" => {
            let k = add(
                &mut g,
                A,
                if n == "Rhet-Tomb Mystic" { bear } else { land },
                Hand,
            );
            let lib = g.player(A).library.len();
            activate(&mut g, k, &[]);
            moved(&g, k, Graveyard);
            assert_eq!(g.player(A).library.len() + 1, lib);
        }
        "Danitha, New Benalia's Light" | "Lurrus of the Dream-Den" | "The Holodeck" => {
            let first = if n.starts_with("Danitha") {
                put(&mut g, db, A, "Darksteel Axe", Graveyard)
            } else {
                g.player(A).graveyard[0]
            };
            let second = add(&mut g, A, first, Graveyard);
            assert!(casting(&g, A, first) && casting(&g, A, second));
            assert!(!casting(&g, A, g.player(A).graveyard[1]));
            let h = g.obj(first).card.name.clone();
            play(&mut g, first);
            find(&g, A, &h);
            assert!(!casting(&g, A, second));
            next(&mut g);
            next(&mut g);
            assert!(casting(&g, A, second));
        }
        "Deeproot Historian" => {
            let k = put(&mut g, db, A, "Llanowar Elves", Graveyard);
            assert!(!casting(&g, A, k));
            let j = add(&mut g, A, land, Hand);
            alt208(&mut g, k, AltCast::Retrace);
            moved(&g, j, Graveyard);
            find(&g, A, "Llanowar Elves");
        }
        "Dearly Departed" => {
            let j = put(&mut g, db, A, "Murder", Hand);
            cast(&mut g, j, vec![Object(id)]);
            moved(&g, id, Graveyard);
            for h in ["Fugitive Wizard", "Walking Corpse"] {
                let k = put(&mut g, db, A, h, Hand);
                cast(&mut g, k, vec![]);
                assert_eq!(plus(&g, find(&g, A, h)), i32::from(h == "Fugitive Wizard"));
            }
        }
        "Marvin, Murderous Mimic" | "Resplendent Mentor" => {
            let h = if n == "Marvin, Murderous Mimic" {
                "Prodigal Sorcerer"
            } else {
                "Savannah Lions"
            };
            let j = put(&mut g, db, A, h, Battlefield);
            next(&mut g);
            next(&mut g);
            if n == "Resplendent Mentor" {
                activate(&mut g, j, &[]);
                assert_eq!(g.player(A).life, 41);
                assert!(g.obj(j).tapped);
            } else {
                activate(&mut g, id, &[Player(B)]);
                assert_eq!(g.player(B).life, 39);
                assert!(g.obj(id).tapped && !g.obj(j).tapped);
            }
        }
        "Upwelling" => {
            for p in [A, B] {
                g.dev(DevOp::Mana {
                    player: p,
                    colors: vec![2],
                    amount: 3,
                })
                .unwrap();
            }
            next(&mut g);
            for p in [A, B] {
                assert_eq!(g.player(p).pool.count(2), 3);
            }
        }
        "Mana Maze" => {
            let white = put(&mut g, db, A, "Savannah Lions", Hand);
            let red = put(&mut g, db, A, "Goblin Piker", Hand);
            let blue = put(&mut g, db, A, "Fugitive Wizard", Hand);
            assert!(!casting(&g, A, blue) && casting(&g, A, white));
            cast(&mut g, white, vec![]);
            assert!(casting(&g, A, blue) && casting(&g, A, red));
            let j = add(&mut g, A, white, Hand);
            assert!(!casting(&g, A, j));
        }
        "Damping Matrix" => {
            let j = put(&mut g, db, A, "Prodigal Sorcerer", Battlefield);
            let k = put(&mut g, db, A, "Llanowar Elves", Battlefield);
            let l = put(&mut g, db, A, "Darksteel Axe", Battlefield);
            next(&mut g);
            next(&mut g);
            assert!(
                g.legal_actions_of_card(A, j).is_empty()
                    && g.legal_actions_of_card(A, l).is_empty()
            );
            assert!(mana_ready208(&g, k));
        }
        "Dense Foliage" => {
            let red = put(&mut g, db, A, "Shock", Hand);
            let green = put(&mut g, db, A, "Giant Growth", Hand);

            assert!(can_aim208(&g, red, Player(B)));
            assert!(!can_aim208(&g, red, Object(bear)) && !can_aim208(&g, green, Object(foe)));
            let j = put(&mut g, db, A, "Prodigal Sorcerer", Battlefield);
            next(&mut g);
            next(&mut g);
            activate(&mut g, j, &[Object(foe)]);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "City of Solitude" | "Dragonlord Dromoka" | "Wardscale Dragon" => {
            let j = put(&mut g, db, B, "Prodigal Sorcerer", Battlefield);
            mana(&mut g, db, B);
            let k = put(&mut g, db, B, "Shock", Hand);
            next(&mut g);
            assert!(casting(&g, B, k));
            next(&mut g);
            if n == "Wardscale Dragon" {
                attack(&mut g, &[id], B);
            }
            act(&mut g, Action::Pass);
            assert_eq!(g.pending().player(), Some(B));
            assert!(!casting(&g, B, k));
            assert_eq!(
                g.legal_actions_of_card(B, j).is_empty(),
                n == "City of Solitude"
            );
        }
        "Vernal Equinox"
        | "Quick Sliver"
        | "Final-Word Phantom"
        | "Captain Mar-Vell, Space-Born" => {
            let k = if n == "Quick Sliver" {
                put(&mut g, db, A, "Sentinel Sliver", Hand)
            } else {
                add(&mut g, A, bear, Hand)
            };
            let j = put(&mut g, db, A, "Divination", Hand);
            mana(&mut g, db, B);
            next(&mut g);
            if n.starts_with("Captain") {
                let x = put(&mut g, db, B, "Shock", Hand);
                cast(&mut g, x, vec![Player(A)]);
            }
            pass_to208(&mut g, A, Step::Main1);
            if n == "Final-Word Phantom" {
                assert!(!casting(&g, A, k));
                pass_to208(&mut g, A, Step::End);
            }
            assert!(casting(&g, A, k));
            assert_eq!(
                casting(&g, A, j),
                matches!(n, "Final-Word Phantom" | "Captain Mar-Vell, Space-Born")
            );
            let count = g.battlefield.len();
            cast(&mut g, k, vec![]);
            assert_eq!(g.battlefield.len(), count + 1);
        }
        "Branded Brawlers" | "Veteran Brawlers" => {
            next(&mut g);
            next(&mut g);
            assert!(!attacks208(&g, id));
            assert!(g.cant_block(id) || !g.can_block(id, foe));
            for k in g.battlefield.clone() {
                if g.chars(k).is(CardType::Land) {
                    tap(&mut g, k);
                }
            }
            assert!(attacks208(&g, id) && !g.cant_block(id) && g.can_block(id, foe));
        }
        "Archon of Emeria" => {
            let k = add(&mut g, A, mine, Hand);
            assert!(!casting(&g, A, k));
            next(&mut g);
            let l = put(&mut g, db, B, "Command Tower", Hand);
            play(&mut g, l);
            assert!(g.obj(find(&g, B, "Command Tower")).tapped);
            let k = add(&mut g, B, his, Hand);
            assert!(casting(&g, B, k));
            cast(&mut g, k, vec![]);
            let x = add(&mut g, B, his, Hand);
            assert!(!casting(&g, B, x));
        }
        "Angelic Arbiter" => {
            let mut t = g.clone();
            next(&mut t);
            let k = add(&mut t, B, his, Hand);
            cast(&mut t, k, vec![]);
            assert!(!t.attack_candidates().contains(&foe));
            next(&mut g);
            advance(&mut g, None, |u| {
                matches!(u.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, Player(A))],
                },
            );
            pass_to208(&mut g, B, Step::Main2);
            let j = add(&mut g, B, his, Hand);
            assert!(!casting(&g, B, j));
        }
        "Seeker of Slaanesh" => {
            next(&mut g);
            advance(&mut g, None, |u| {
                matches!(u.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(foe, Player(A))],
                },
            );
        }
        "Inspiring Statuary" | "Ironheart, Clever Champion" => {
            let j = put(&mut g, db, A, "Divination", Hand);
            let lib = g.player(A).library.len();
            assert!(!g.obj(mine).tapped);
            resolve208(
                &mut g,
                j,
                Choices {
                    tap_to_pay: vec![mine],
                    ..Default::default()
                },
            );
            assert!(g.obj(mine).tapped);
            assert_eq!(g.player(A).library.len() + 2, lib);
        }
        "Bone-Cairn Butcher" => {
            next(&mut g);
            next(&mut g);
            attack(&mut g, &[id], B);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for &j in &ts {
                assert!(
                    kw(&g, j, Deathtouch)
                        && g.obj(j).tapped
                        && g.chars(j).types.has_subtype("Warrior")
                );
                assert_eq!(pt(&g, j), (1, 1));
            }
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
            assert_eq!(g.player(B).life, 34);
        }
        "Callaphe, Beloved of the Sea" | "Jubilant Skybonder" => {
            let j = put(&mut g, db, A, "Wind Drake", Battlefield);
            if n.starts_with("Callaphe") {
                assert_eq!(pt(&g, id), (3, 3));
            }
            next(&mut g);
            mana(&mut g, db, B);
            let k = put(&mut g, db, B, "Shock", Hand);
            let tax = if n.starts_with("Callaphe") { 1 } else { 2 };
            for (obj, cost) in [(j, 1 + tax), (bear, if tax == 1 { 2 } else { 1 }), (foe, 1)] {
                assert_eq!(
                    g.spell_cost(B, k, &Choices::targets(vec![vec![Object(obj)]]))
                        .mana_value(),
                    cost
                );
            }
            cast(&mut g, k, vec![Object(j)]);
            moved(&g, j, Graveyard);
        }
        "Galvanizing Sawship" | "Lumen-Class Frigate" => {
            let saw = n == "Galvanizing Sawship";
            assert!(!g.is_creature(id));
            let charge = CounterKind::Named("CHARGE".into());
            activate(&mut g, id, &[]);
            let j = if g.obj(bear).tapped { bear } else { mine };
            assert!(g.obj(j).tapped);
            let count = if j == bear { 2 } else { 1 };
            assert_eq!(g.obj(id).counters.get(&charge), Some(&count));
            let want = if saw { 3 } else { 12 };
            counters208(&mut g, id, charge.clone(), want - 1 - count);
            if !saw {
                assert_eq!(pt(&g, bear), (3, 3));
            }
            assert!(!g.is_creature(id));
            counters208(&mut g, id, charge, 1);
            assert!(
                g.is_creature(id)
                    && kw(&g, id, Flying)
                    && kw(&g, id, if saw { Haste } else { Lifelink })
            );
            assert_eq!(pt(&g, id), if saw { (6, 5) } else { (3, 5) });
        }
        "Goblin Rock Sled" => {
            next(&mut g);
            next(&mut g);
            assert!(!attacks208(&g, id));
            put(&mut g, db, B, "Mountain", Battlefield);
            assert!(attacks208(&g, id));
            attack(&mut g, &[id], B);
            next(&mut g);
            next(&mut g);
            assert!(g.obj(id).tapped);
            next(&mut g);
            next(&mut g);
            assert!(!g.obj(id).tapped);
        }
        "Walking Sarcophagus" => {
            assert_eq!(g.speed(A), 1);
            for x in 2..=4 {
                let k = put(&mut g, db, A, "Shock", Hand);
                cast(&mut g, k, vec![Player(B)]);
                assert_eq!(g.speed(A), x);
                assert_eq!(pt(&g, id), if x == 4 { (3, 3) } else { (2, 1) });
                next(&mut g);
                next(&mut g);
            }
        }
        "Gloom Surgeon" | "Vampiric Sliver" => {
            next(&mut g);
            next(&mut g);
            let lib = g.player(A).library.len();
            attack(&mut g, &[id], B);
            block208(&mut g, if n == "Gloom Surgeon" { foe } else { his }, id);
            next(&mut g);
            if n == "Gloom Surgeon" {
                assert_eq!(g.player(A).library.len() + 4, lib);
                assert_eq!(g.player(A).exile.len(), 4);
                assert!(g.battlefield.contains(&id));
            } else {
                moved(&g, his, Graveyard);
                assert_eq!(plus(&g, id), 1);
            }
        }
        "Tyrranax Rex" => {
            assert!(kw(&g, id, Trample) && kw(&g, id, Haste));
            attack(&mut g, &[id], B);
            next(&mut g);
            assert_eq!(g.player(B).life, 32);
            assert_eq!(g.poison(B), 4);
        }
        "Malignus" => {
            for l in [40, 39, 38] {
                life(&mut g, B, l);
                let x = (l + 1) / 2;
                assert_eq!(pt(&g, id), (x, x));
            }
            next(&mut g);
            next(&mut g);
            let k = put(&mut g, db, A, "Fog", Hand);
            cast(&mut g, k, vec![]);
            attack(&mut g, &[id], B);
            next(&mut g);
            assert_eq!(g.player(B).life, 19);
        }
        "True-Name Nemesis" => {
            let k = put(&mut g, db, A, "Shock", Hand);
            let me = can_aim208(&g, k, Object(id));
            assert_eq!(g.can_block(foe, id), !me);
            next(&mut g);
            mana(&mut g, db, B);
            let j = put(&mut g, db, B, "Shock", Hand);
            assert_eq!(can_aim208(&g, j, Object(id)), !me);
        }
        "Thrun, Breaker of Silence" => {
            assert!(kw(&g, id, Indestructible));
            next(&mut g);
            assert!(!kw(&g, id, Indestructible));
            mana(&mut g, db, B);
            let k = put(&mut g, db, B, "Shock", Hand);
            let j = put(&mut g, db, B, "Giant Growth", Hand);
            assert!(
                can_aim208(&g, k, Object(bear))
                    && !can_aim208(&g, k, Object(id))
                    && can_aim208(&g, j, Object(id))
            );
        }
        "Flooded Woodlands" | "Reclamation" => {
            let j = put(&mut g, db, A, "Walking Corpse", Battlefield);
            next(&mut g);
            next(&mut g);
            let green = n == "Flooded Woodlands";
            assert_eq!(g.attack_is_free(j, Player(B)), green);
            assert_eq!(g.attack_is_free(bear, Player(B)), !green);
            let old = g.player(A).graveyard.len();
            attack(&mut g, &[j, bear], B);
            assert_eq!(g.player(A).graveyard.len(), old + 1);
            assert!(g
                .chars(*g.player(A).graveyard.last().unwrap())
                .is(CardType::Land));
        }
        "Omnipresence" | "Zaffai and the Tempests" => {
            for j in g.battlefield.clone() {
                if g.obj(j).controller == A {
                    tap(&mut g, j);
                }
            }
            let free = n == "Omnipresence";
            let x = if free {
                add(&mut g, A, bear, Hand)
            } else {
                put(&mut g, db, A, "Divination", Hand)
            };
            let y = add(&mut g, A, x, Hand);
            let v = put(&mut g, db, A, "Rumbling Baloth", Hand);
            assert!(!casting(&g, A, v));
            let lib = g.player(A).library.len();
            assert!(casting(&g, A, x));
            play(&mut g, x);
            if !free {
                assert_eq!(g.player(A).library.len() + 2, lib);
            }
            assert_eq!(casting(&g, A, y), free);
        }
        "Lotus Ring" | "Ambulatory Reactor" | "Nexos" => {
            let k = if n == "Lotus Ring" {
                activate(&mut g, id, &[Object(bear)]);
                assert_eq!(pt(&g, bear), (5, 5));
                assert!(kw(&g, bear, Vigilance));
                bear
            } else if n == "Nexos" {
                untap208(&mut g, land);
                land
            } else {
                mine
            };
            let a = g
                .legal_mana_actions(A, &|t| t == k)
                .into_iter()
                .last()
                .unwrap();
            act(&mut g, a);
            if n == "Lotus Ring" {
                moved(&g, bear, Graveyard);
                assert!(g.player(A).pool.counts().contains(&3));
            } else {
                assert!(g.obj(k).tapped);
                assert_eq!(g.player(A).pool.count(5), if n == "Nexos" { 2 } else { 1 });
                assert_eq!(g.player(A).pool.free_counts()[5], 0);
            }
        }
        "Sachi, Daughter of Seshiro" => {
            let k = put(&mut g, db, A, "River Boa", Battlefield);
            assert_eq!(pt(&g, k), (2, 2));
            next(&mut g);
            next(&mut g);
            let a = g.legal_mana_actions(A, &|o| o == id)[0].clone();
            act(&mut g, a);
            assert_eq!(g.player(A).pool.count(4), 2);
        }
        "Sunglasses of Urza" => {
            for j in g.battlefield.clone() {
                if g.obj(j).controller == A {
                    tap(&mut g, j);
                }
            }
            g.dev(DevOp::Mana {
                player: A,
                colors: vec![0],
                amount: 1,
            })
            .unwrap();
            let k = put(&mut g, db, A, "Shock", Hand);
            cast(&mut g, k, vec![Player(B)]);
            assert_eq!(g.player(B).life, 38);
            assert_eq!(g.player(A).pool.count(0), 0);
        }

        _ => panic!("uncovered {n}"),
    }
}
