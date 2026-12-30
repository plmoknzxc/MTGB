use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword, Keyword::*},
    DevOp, Zone,
};
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a).unwrap();
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::ChooseColor,
                ..
            } => Action::PickOptions { picks: vec![3] },
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(true),
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.cast_window().is_none()
        && g.stack.is_empty()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn move_to(g: &mut Game, card: ObjectId, zone: Zone) {
    g.dev(DevOp::Move {
        card,
        zone,
        bottom: false,
    })
    .unwrap();
    g.refresh()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn field(g: &Game, n: &str, p: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).controller == p && g.obj(c).card.name == n)
        .expect(n)
}
fn activate(g: &mut Game, id: ObjectId, t: Target) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().copied().eq([t]))).expect("legal activation");
    submit(g, a);
    advance(g, quiet)
}
fn control(g: &Game, c: ObjectId) -> bool {
    !g.legal_mana_actions(A, &|o| o == c).is_empty()
}
fn limit(g: &mut Game, player: PlayerId, n: usize, prefer: &str) {
    let mut lands: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            g.obj(c).controller == player
                && g.characteristics(c)
                    .types
                    .has(mtg_engine::card::CardType::Land)
        })
        .collect();
    lands.sort_by_key(|&c| g.obj(c).card.name != prefer);
    assert!(lands.len() >= n);
    for (pos, c) in lands.into_iter().enumerate() {
        g.dev(DevOp::Tap {
            card: c,
            tapped: pos >= n,
        })
        .unwrap();
    }
    g.refresh()
}
fn activates(g: &Game, p: PlayerId, id: ObjectId) -> bool {
    g.legal_actions_of_card(p, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { .. }))
}
fn play(g: &mut Game, c: ObjectId, t: Vec<Target>) {
    submit(g, Action::cast(c, t));
    advance(g, quiet)
}
fn play_named(g: &mut Game, db: &mut mtg_engine::CardDb, n: &str, t: Vec<Target>) {
    let c = g.create_card(A, db.get(n).unwrap(), Zone::Hand);
    play(g, c, t)
}
fn later(g: &mut Game) {
    let turn = g.turn;
    advance(g, |s| {
        s.turn > turn && s.active == A && s.step == Step::Main1 && quiet(s)
    });
}
fn made(g: &Game, c: ObjectId) -> bool {
    g.legal_actions_of_card(A, c)
        .iter()
        .any(|a| matches!(a,Action::Cast{card,..}if *card==c))
}
fn source(g: &Game, n: &str) -> ObjectId {
    field(g, n, A)
}
fn strike(g: &mut Game, c: ObjectId) {
    later(g);
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(c, Target::Player(B))],
        },
    );
    advance(g, |s| s.player(B).life < 40 && quiet(s))
}
pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let i = r["seq"].as_u64().unwrap();
    let n = r["name"].as_str().unwrap();
    let hand = g.player(A).hand[0];
    let mine = field(&g, "Memnite", A);
    let bear = field(&g, "Runeclaw Bear", A);
    let foe = field(&g, "Rumbling Baloth", B);
    let forest = field(&g, "Forest", A);
    if i == 12937 {
        let mut zero = g.clone();
        play(&mut zero, hand, vec![]);
        assert!(!zero
            .battlefield
            .iter()
            .any(|&id| zero.obj(id).card.name == n));
        play_named(&mut g, db, "Shock", vec![Target::Player(B)]);
        assert_eq!(g.player(B).life, 38)
    }
    if matches!(i, 12919 | 13471 | 13366 | 13778) {
        let prep = match i {
            12919 => "Glorious Anthem",
            13471 => "+2 Mace",
            13366 => "Halimar Excavator",
            _ => "Scathe Zombies",
        };
        play_named(&mut g, db, prep, vec![])
    }
    if i == 13882 {
        g.create_card(A, db.get("Forest").unwrap(), Zone::Hand);
    }
    if matches!(i, 12925 | 12956 | 13192 | 13278 | 12809) {
        if i == 12809 {
            let mut normal = g.clone();
            submit(&mut normal, Action::cast(hand, vec![]));
            assert_eq!(normal.stack.len(), 1);
            move_to(&mut g, mine, Zone::Graveyard);
            move_to(&mut g, forest, Zone::Graveyard);
            submit(&mut g, Action::cast(hand, vec![]));
            assert_eq!(g.stack.len(), 2);
            return;
        }
        let (lands, budget) = match i {
            12925 => ("Swamp", 4),
            12956 => ("Mountain", 5),
            13192 => ("Mountain", 5),
            _ => ("Forest", 3),
        };
        let mut normal = g.clone();
        limit(&mut normal, A, budget, lands);
        assert!(!made(&normal, hand), "full cost control");
        if i == 13192 {
            play_named(&mut g, db, "Shock", vec![Target::Player(B)])
        } else if i == 13278 {
            g.create_card(A, db.get("Forest").unwrap(), Zone::Hand);
            let s = g.create_card(A, db.get("Tormenting Voice").unwrap(), Zone::Hand);
            let a=g.legal_actions_of_card(A,s).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if !choices.discard.contains(&hand)&&!choices.cost_picks.iter().flatten().any(|&c|c==hand))).unwrap();
            submit(&mut g, a);
            advance(&mut g, quiet);
        } else {
            let s = g.create_card(A, db.get("Village Rites").unwrap(), Zone::Hand);
            let a = g
                .legal_actions_of_card(A, s)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut g, a);
            advance(&mut g, quiet);
            assert!(!g.battlefield.contains(&mine) || !g.battlefield.contains(&bear))
        }
        limit(&mut g, A, budget, lands);
        assert!(made(&g, hand), "discount");
        let a = g
            .legal_actions_of_card(A, hand)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap();
        submit(&mut g, a);
        advance(&mut g, quiet);
        source(&g, n);
        return;
    }
    if i == 13636 {
        play_named(&mut g, db, "Jayemdae Tome", vec![]);
    }
    if i == 13675 || i == 12895 || i == 14103 {
        play_named(&mut g, db, "Metallic Sliver", vec![])
    }
    if i == 14035 {
        play_named(&mut g, db, "Azure Mage", vec![]);
    }
    if i == 13045 {
        g.create_card(
            B,
            db.get("Teferi, Time Raveler").unwrap(),
            Zone::Battlefield,
        );
        g.refresh()
    }
    if i == 13254 {
        g.create_card(B, db.get("Dauthi Slayer").unwrap(), Zone::Battlefield);
        g.refresh()
    }
    let tome = if i == 13636 {
        field(&g, "Jayemdae Tome", A)
    } else {
        mine
    };
    let old = g.battlefield.clone();
    if i == 13882 {
        let a = g
            .legal_actions_of_card(A, hand)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .expect("valid additional cost");
        submit(&mut g, a);
        advance(&mut g, quiet);
    } else {
        play(
            &mut g,
            hand,
            match i {
                13636 => vec![Target::Object(tome)],
                13845 | 13648 => vec![Target::Object(bear)],
                _ => vec![],
            },
        );
    }
    let id = *g
        .battlefield
        .iter()
        .find(|&&id| !old.contains(&id) && g.obj(id).controller == A && g.obj(id).card.name == n)
        .or_else(|| {
            g.battlefield
                .iter()
                .find(|&&id| !old.contains(&id) && g.obj(id).controller == A)
        })
        .expect("permanent did not remain");
    match i {
        12726 | 12822 => {
            for (delta, on) in [(2, false), (1, true), (-1, false)] {
                g.dev(DevOp::PlayerCounters {
                    player: B,
                    kind: CounterKind::parse("Poison"),
                    delta,
                })
                .unwrap();
                g.refresh();
                assert!(kw(&g, id, Flying));
                if i == 12726 {
                    assert_eq!(kw(&g, id, DoubleStrike), on)
                } else {
                    assert_eq!(kw(&g, id, Deathtouch), on);
                    assert_eq!(kw(&g, id, Lifelink), on)
                }
            }
        }
        12937 => assert_eq!(stats(&g, id), (2, 2)),
        14039 => {
            assert!(!kw(&g, id, Lifelink) && !kw(&g, id, Deathtouch));
            let len = g.player(A).hand.len();
            play_named(&mut g, db, "Divination", vec![]);
            assert_eq!(g.player(A).hand.len(), len + 2);
            assert!(kw(&g, id, Lifelink) && kw(&g, id, Deathtouch));
            later(&mut g);
            assert!(!kw(&g, id, Lifelink) && !kw(&g, id, Deathtouch))
        }
        14054 | 13424 | 13572 => {
            let p = if i == 14054 { stats(&g, id).0 } else { 0 };
            if i == 13572 {
                assert!(g.obj(id).tapped);
                move_to(&mut g, id, Zone::Graveyard);
                let y = *g.player(A).graveyard.last().unwrap();
                assert!(!made(&g, y))
            }
            play_named(&mut g, db, "Revitalize", vec![]);
            assert_eq!(g.player(A).life, if i == 13424 { 40 } else { 43 });
            if i == 14054 {
                assert_eq!(stats(&g, id).0, p + 2);
                later(&mut g);
                assert_eq!(stats(&g, id).0, p)
            }
            if i == 13572 {
                let y = *g
                    .player(A)
                    .graveyard
                    .iter()
                    .find(|&&c| g.obj(c).card.name == n)
                    .unwrap();
                assert!(made(&g, y));
                play(&mut g, y, vec![]);
                assert!(g.obj(source(&g, n)).tapped)
            }
        }
        13615 | 14029 => {
            if i == 13615 {
                play_named(&mut g, db, "Shock", vec![Target::Object(foe)]);
                assert!(!g.battlefield.contains(&foe))
            } else {
                let (p, t) = stats(&g, id);
                play_named(&mut g, db, "Shock", vec![Target::Player(B)]);
                assert_eq!(g.player(B).life, 37);
                assert_eq!(stats(&g, id), (p + 1, t + 1))
            }
            move_to(&mut g, id, Zone::Exile);
            play_named(&mut g, db, "Shock", vec![Target::Player(B)]);
            assert_eq!(g.player(B).life, if i == 13615 { 38 } else { 35 });
        }
        13280 | 12860 => {
            let p = stats(&g, id);
            if i == 13280 {
                assert!(!kw(&g, id, Vigilance))
            }
            strike(&mut g, id);
            if i == 13280 {
                assert!(kw(&g, id, Vigilance));
                assert_eq!(stats(&g, id), (p.0 + 1, p.1 + 1));
                later(&mut g);
                assert!(control(&g, id))
            } else {
                assert_eq!(g.player(A).exile.len(), 1)
            }
        }
        13462 | 13915 => {
            for zone in [Zone::Graveyard, Zone::Exile] {
                let mut h = g.clone();
                move_to(&mut h, id, zone);
                later(&mut h);
                let y = if zone == Zone::Graveyard {
                    *h.player(A).graveyard.last().unwrap()
                } else {
                    *h.player(A).exile.last().unwrap()
                };
                eprintln!(
                    "checking {zone:?} {} {:?}",
                    h.obj(y).card.name,
                    h.check_action(A, &Action::cast(y, vec![]))
                );
                if i == 13462 && zone == Zone::Exile {
                    assert!(!made(&h, y));
                    continue;
                }
                assert!(made(&h, y), "missing cast from {zone:?}");
                play(&mut h, y, vec![]);
                source(&h, n);
            }
        }
        13553 | 13882 => {
            let (p, t) = stats(&g, id);
            assert_eq!(t, p + 1);
            if i == 13553 {
                assert_eq!(p, 2);
                move_to(&mut g, bear, Zone::Graveyard);
                assert_eq!(stats(&g, id), (2, 3));
                move_to(&mut g, mine, Zone::Graveyard);
                assert_eq!(stats(&g, id), (3, 4));
                move_to(&mut g, forest, Zone::Graveyard);
                assert_eq!(stats(&g, id), (4, 5))
            } else {
                assert_eq!(p, 2);
                move_to(&mut g, mine, Zone::Graveyard);
                assert_eq!(stats(&g, id), (3, 4))
            }
        }
        13425 => {
            for ty in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
                assert!(g.characteristics(forest).types.has_subtype(ty))
            }
            assert!(!g
                .characteristics(field(&g, "Island", B))
                .types
                .has_subtype("Forest"));
            move_to(&mut g, id, Zone::Exile);
            assert!(!g.characteristics(forest).types.has_subtype("Swamp"))
        }
        13497 | 12919 | 13471 | 12953 | 13366 | 13479 | 13495 | 13585 | 13778 | 13779 | 13939 => {
            let copied = g.card_view(id).name.clone();
            assert_ne!(copied, n);
            let model = *old
                .iter()
                .find(|&&c| g.card_view(c).name == copied)
                .expect("copy target");
            assert_eq!(g.card_view(model).power, g.card_view(id).power);
            assert_eq!(g.card_view(model).toughness, g.card_view(id).toughness);
            if i == 12953 {
                assert!(kw(&g, id, Haste))
            }
            if i == 13779 {
                assert!(g.characteristics(id).types.has_subtype("Ninja"))
            }
            if matches!(i, 13495 | 13479) {
                assert_eq!(g.obj(model).controller, A)
            }
            if i == 13366 {
                assert!(g.characteristics(id).types.has_subtype("Ally"))
            }
            if i == 12919 {
                assert_eq!(copied, "Glorious Anthem");
                assert_eq!(stats(&g, bear), (4, 4))
            }
            if i == 13471 {
                assert_eq!(copied, "+2 Mace")
            }
            if i == 13778 {
                assert!(matches!(
                    copied.as_str(),
                    "Scathe Zombies" | "Forest" | "Memnite" | "Wind Drake"
                ))
            }
        }
        13170 => {
            assert!(kw(&g, id, Reach));
            let mate = *g
                .battlefield
                .iter()
                .find(|&&c| c != id && g.obj(c).controller == A && kw(&g, c, Reach))
                .expect("reach pair");
            move_to(&mut g, mate, Zone::Exile);
            assert!(!kw(&g, id, Reach))
        }
        13453 | 14122 | 13672 | 13841 | 13761 | 13892 | 13893 | 13271 | 13740 => {
            let next = match i {
                13453 => {
                    later(&mut g);
                    "Runeclaw Bear"
                }
                14122 => "Glorious Anthem",
                13672 | 13893 => "Divination",
                13761 => "Metallic Sliver",
                13892 => "Craw Wurm",
                _ => "Runeclaw Bear",
            };
            let c = g.create_card(A, db.get(next).unwrap(), Zone::Hand);
            submit(&mut g, Action::cast(c, vec![]));
            if matches!(i, 13453 | 14122 | 13672 | 13841) {
                assert_eq!(g.stack.len(), 2, "trigger and spell");
            } else {
                let spell = g.stack.last().unwrap().card.unwrap();
                assert!(g.spell_uncounterable(spell));
                if i == 13740 {
                    advance(&mut g, quiet);
                    let unit = *g
                        .battlefield
                        .iter()
                        .find(|&&c| !old.contains(&c) && c != id && g.obj(c).card.name == next)
                        .unwrap();
                    eprintln!(
                        "riot {:?} {:?}",
                        stats(&g, unit),
                        g.card_view(unit).keywords
                    );
                    assert!(stats(&g, unit) == (3, 3) || kw(&g, unit, Haste))
                }
            }
        }
        12820 | 14007 | 13040 => {
            for yes in [false, true] {
                let mut h = g.clone();
                if yes {
                    play_named(&mut h, db, "Ornithopter", vec![]);
                    move_to(&mut h, mine, Zone::Exile);
                }
                if i == 12820 {
                    h.dev(DevOp::Tap {
                        card: id,
                        tapped: true,
                    })
                    .unwrap();
                    later(&mut h);
                    assert_eq!(h.obj(id).tapped, !yes)
                }
                if i == 14007 {
                    assert_eq!(
                        format!("{:?}", h.card_view(bear).keywords).contains("Ward"),
                        yes
                    )
                }
                if i == 13040 {
                    advance(&mut h, |s| {
                        s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
                    });
                    limit(&mut h, B, 0, "Island");
                    let ok = h
                        .submit(
                            B,
                            Action::DeclareAttackers {
                                attackers: vec![(foe, Target::Player(A))],
                            },
                        )
                        .is_ok();
                    assert_eq!(ok, !yes)
                }
            }
        }
        12879 | 13264 | 13530 => {
            let next = g.create_card(
                A,
                db.get(if i == 13530 {
                    "Hollow One"
                } else {
                    "Mind Stone"
                })
                .unwrap(),
                Zone::Hand,
            );
            let budget = match i {
                12879 => 0,
                13264 => 1,
                _ => 3,
            };
            limit(&mut g, A, budget, "Forest");
            let mut normal = g.clone();
            move_to(&mut normal, id, Zone::Exile);
            assert!(!made(&normal, next));
            let a = g
                .legal_actions_of_card(A, next)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("discount");
            submit(&mut g, a);
            advance(&mut g, quiet);
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).card.name == g.obj(next).card.name));
        }
        12895 => {
            let ally = source(&g, "Metallic Sliver");
            for c in [ally, id] {
                assert!(activates(&g, A, c))
            }
            assert!(!activates(&g, A, bear));
            move_to(&mut g, id, Zone::Exile);
            assert!(!activates(&g, A, ally))
        }
        12999 | 13187 | 14103 => {
            let other = if i == 14103 {
                source(&g, "Metallic Sliver")
            } else if i == 13187 {
                mine
            } else {
                *g.battlefield
                    .iter()
                    .find(|&&c| {
                        c != id && format!("{:?}", g.card_view(c).keywords).contains("Protect")
                    })
                    .expect("paired target")
            };
            for c in [id, other] {
                assert!(
                    format!("{:?}", g.card_view(c).keywords).contains("Protect"),
                    "keywords: {:?}",
                    g.card_view(c).keywords
                )
            }
            move_to(&mut g, id, Zone::Exile);
            assert!(!format!("{:?}", g.card_view(other).keywords).contains("Protect"));
        }
        13045 => {
            let w = field(&g, "Teferi, Time Raveler", B);
            advance(&mut g, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            limit(&mut g, B, 0, "Island");
            assert!(!activates(&g, B, w));
            move_to(&mut g, id, Zone::Exile);
            assert!(activates(&g, B, w))
        }
        13127 => {
            let p = stats(&g, id);
            if p == (5, 5) {
                assert!(!kw(&g, id, Haste))
            } else {
                assert_eq!(p, (3, 3));
                assert!(kw(&g, id, Haste));
                move_to(&mut g, id, Zone::Graveyard);
                advance(&mut g, quiet);
                assert!(g.player(A).hand.iter().any(|&c| g.obj(c).card.name == n))
            }
        }
        13186 => {
            assert!(!kw(&g, id, DoubleStrike));
            for _ in 0..4 {
                play_named(&mut g, db, "Cloister Gargoyle", vec![]);
                later(&mut g)
            }
            assert!(kw(&g, id, DoubleStrike))
        }
        13198 => {
            assert_eq!(stats(&g, id), (1, 2));
            let s = g.create_card(A, db.get("Village Rites").unwrap(), Zone::Hand);
            let a = g
                .legal_actions_of_card(A, s)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut g, a);
            advance(&mut g, quiet);
            assert_eq!(stats(&g, id), (3, 2));
            assert!(kw(&g, id, Menace));
            later(&mut g);
            assert_eq!(stats(&g, id), (1, 2))
        }
        13207 => {
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Target::Player(B)), (mine, Target::Player(B))],
                },
            );
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err())
        }
        13150 | 13254 | 13341 | 13675 | 13845 | 13909 | 14107 => {
            if i == 13150 {
                play_named(&mut g, db, "Holy Strength", vec![Target::Object(id)])
            }
            let attacker = if i == 13254 {
                field(&g, "Dauthi Slayer", B)
            } else {
                foe
            };
            later(&mut g);
            advance(&mut g, |s| {
                s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(A))],
                },
            );
            if matches!(i, 13150 | 13675 | 13845) {
                advance(&mut g, |s| quiet(s) && s.pending().player() == Some(A));
                let c = if i == 13845 {
                    bear
                } else if i == 13675 {
                    source(&g, "Metallic Sliver")
                } else {
                    id
                };
                activate(&mut g, c, Target::Object(attacker));
                assert_eq!(g.obj(attacker).damage, if i == 13675 { 1 } else { 2 })
            } else {
                advance(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                if i == 14107 {
                    assert_eq!(stats(&g, attacker), (3, 4))
                }
                if matches!(i, 14107 | 13909) {
                    assert!(g
                        .clone()
                        .submit(A, Action::DeclareBlockers { blocks: vec![] })
                        .is_err())
                }
                if i == 13254 {
                    assert!(g
                        .clone()
                        .submit(
                            A,
                            Action::DeclareBlockers {
                                blocks: vec![(bear, attacker)]
                            }
                        )
                        .is_err())
                }
                submit(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(id, attacker)],
                    },
                );
                if i == 13341 {
                    advance(&mut g, |s| s.step == Step::Main2);
                    assert_eq!(stats(&g, id), (6, 6));
                    assert_eq!(g.obj(id).damage, 0)
                }
            }
        }
        13289 => {
            for n in [6, 7] {
                let mut h = g.clone();
                while h.player(A).graveyard.len() < n {
                    let c = h.player(A).library[0];
                    move_to(&mut h, c, Zone::Graveyard)
                }
                h.create_card(A, db.get("Craw Wurm").unwrap(), Zone::Hand);
                let m = h.create_card(B, db.get("Memnite").unwrap(), Zone::Hand);
                advance(&mut h, |s| {
                    s.active == B && s.step == Step::Main1 && quiet(s)
                });
                submit(&mut h, Action::cast(m, vec![]));
                assert_eq!(h.stack.len(), n - 5)
            }
        }
        13346 => {
            play_named(&mut g, db, "Gather the Townsfolk", vec![]);
            later(&mut g);
            let t = *g.battlefield.iter().find(|&&c| g.obj(c).token).unwrap();
            assert!(control(&g, t));
            assert!(!control(&g, bear));
            move_to(&mut g, id, Zone::Exile);
            assert!(!control(&g, t))
        }
        13422 => {
            for yes in [false, true] {
                let mut h = g.clone();
                if yes {
                    move_to(&mut h, id, Zone::Exile)
                }
                let count = h.player(A).library.len();
                play_named(&mut h, db, "Cultivate", vec![]);
                assert_eq!(count - h.player(A).library.len(), if yes { 2 } else { 0 });
            }
        }
        13636 | 14035 => {
            let c = if i == 13636 {
                tome
            } else {
                source(&g, "Azure Mage")
            };
            for m in [1, 2] {
                let mut h = g.clone();
                limit(&mut h, A, m, "Island");
                assert_eq!(activates(&h, A, c), m == 2);
                if m == 2 {
                    move_to(&mut h, id, Zone::Exile);
                    assert!(!activates(&h, A, c))
                }
            }
        }
        13648 | 13894 | 13903 => {
            advance(&mut g, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            let shock = g.create_card(B, db.get("Shock").unwrap(), Zone::Hand);
            g.create_card(B, db.get("Mountain").unwrap(), Zone::Battlefield);
            g.refresh();
            let cast = Action::cast(
                shock,
                vec![Target::Object(if i == 13648 { bear } else { id })],
            );
            if i == 13894 {
                assert!(g.check_action(B, &cast).is_err());
                assert!(g
                    .check_action(B, &Action::cast(shock, vec![Target::Object(bear)]))
                    .is_ok());
            } else {
                submit(&mut g, cast);
                if i == 13903 {
                    assert_eq!(g.stack.len(), 2);
                    advance(&mut g, quiet);
                    assert_eq!(g.obj(id).damage, 0)
                } else {
                    advance(&mut g, quiet);
                    assert!(g.battlefield.contains(&bear));
                    assert_eq!(g.obj(bear).damage, 0)
                }
            }
        }
        14149 => {
            let c = g.create_card(
                A,
                db.get("Chatter of the Squirrel").unwrap(),
                Zone::Graveyard,
            );
            g.refresh();
            assert!(!made(&g, c));
            move_to(&mut g, id, Zone::Exile);
            assert!(made(&g, c));
        }
        12681 | 13307 => {
            for above in [false, true] {
                let mut h = g.clone();
                if i == 12681 && above {
                    play_named(&mut h, db, "Shock", vec![Target::Player(B)])
                }
                let c = h.create_card(
                    A,
                    db.get(if i == 13307 && above {
                        "Craw Wurm"
                    } else {
                        "Runeclaw Bear"
                    })
                    .unwrap(),
                    Zone::Hand,
                );
                submit(&mut h, Action::cast(c, vec![]));
                assert_eq!(h.stack.len(), if above { 2 } else { 1 })
            }
        }
        _ => panic!("not set up {n}"),
    }
}
