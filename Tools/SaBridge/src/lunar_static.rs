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
        let a = mtg_engine::scenario::default_answer(g).unwrap().1;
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
pub(super) fn check(mut g: Game, r: &Value) {
    let i = r["seq"].as_u64().unwrap();
    let n = r["name"].as_str().unwrap();
    let bear = field(&g, "Runeclaw Bear", A);
    let mine = field(&g, "Memnite", A);
    let foe = field(&g, "Rumbling Baloth", B);
    let rock = field(&g, "Memnite", B);
    let forest = field(&g, "Forest", A);
    let src = g.player(A).hand[0];
    let mut before = g.clone();
    let land = matches!(i, 12766 | 12976 | 13827 | 14065);
    let aura = g.obj(src).card.name == n && practice::printing(n).script.contains("\nK:Enchant:");
    let host = if land { forest } else { bear };
    let ts = if aura {
        vec![Target::Object(host)]
    } else {
        vec![]
    };
    submit(&mut g, Action::cast(src, ts));
    advance(&mut g, quiet);
    let id = field(&g, n, A);
    if aura {
        assert_eq!(g.obj(id).attached_to, Some(host));
    }
    if matches!(i, 12770 | 12888 | 13255 | 13257 | 13601 | 13848) {
        activate(&mut g, id, Target::Object(host));
        assert_eq!(g.obj(id).attached_to, Some(host));
    }
    match i {
        13047 => {
            assert!(kw(&g, id, Haste));
            move_to(&mut g, mine, Zone::Exile);
            assert!(!kw(&g, id, Haste))
        }
        13190 | 13344 | 13426 | 14110 | 13635 => {
            let (p, t) = stats(&g, id);
            if i == 13344 {
                for j in 2..=10 {
                    let c = g.player(B).library[0];
                    move_to(&mut g, c, Zone::Graveyard);
                    assert_eq!(stats(&g, id), if j < 10 { (1, 1) } else { (5, 5) });
                }
            } else if i == 13190 {
                move_to(&mut g, forest, Zone::Graveyard);
                assert_eq!(stats(&g, id), (1, 1));
                move_to(&mut g, mine, Zone::Graveyard);
                assert_eq!(stats(&g, id), (3, 3));
                assert!(kw(&g, id, Deathtouch))
            } else if i == 13426 || i == 13635 {
                assert_eq!((p, t), (2, 3));
                move_to(&mut g, foe, Zone::Graveyard);
                assert_eq!(stats(&g, id), if i == 13426 { (3, 4) } else { (2, 3) });
                move_to(&mut g, forest, Zone::Graveyard);
                assert_eq!(stats(&g, id), (3, 4));
            } else {
                for j in 3..=7 {
                    let c = g.player(A).library[0];
                    move_to(&mut g, c, Zone::Graveyard);
                    assert_eq!(stats(&g, id), if j < 7 { (4, 4) } else { (7, 7) });
                }
            }
        }
        12924 => {
            assert_eq!(stats(&g, id), (0, 1));
            move_to(&mut g, foe, Zone::Exile);
            assert_eq!(stats(&g, id), (0, 1));
            move_to(&mut g, bear, Zone::Exile);
            assert_eq!(stats(&g, id), (1, 2));
        }
        13398 => {
            let p = g.card_view(id).power.unwrap();
            let c = g
                .player(A)
                .library
                .iter()
                .find(|&&x| g.obj(x).card.name == "Wind Drake")
                .copied()
                .unwrap();
            move_to(&mut g, c, Zone::Battlefield);
            assert_eq!(p, 3);
            assert_eq!(g.card_view(id).power, Some(3));
            let def = g.obj(foe).card.clone();
            g.dev(DevOp::Put {
                owner: A,
                def,
                zone: Zone::Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            g.refresh();
            assert_eq!(stats(&g, id).0, 4);
        }
        13997 => {
            assert_eq!(g.card_view(id).power, Some(5));
            for name in ["Swamp", "Mountain"] {
                for c in g.battlefield.clone() {
                    if g.obj(c).card.name == name {
                        move_to(&mut g, c, Zone::Exile)
                    }
                }
            }
            assert_eq!(g.card_view(id).power, Some(3));
        }
        14019 | 13764 => {
            assert_eq!(stats(&g, mine), if i == 14019 { (1, 2) } else { (2, 1) });
            assert_eq!(stats(&g, rock), (1, 1));
            assert_eq!(stats(&g, bear), (2, 2));
            move_to(&mut g, id, Zone::Exile);
            assert_eq!(stats(&g, mine), (1, 1));
        }
        14081 => {
            assert_eq!(g.card_view(id).power, Some(2));
            move_to(&mut g, mine, Zone::Exile);
            assert_eq!(g.card_view(id).power, Some(1));
        }
        14004 => {
            let c = g
                .player(A)
                .library
                .iter()
                .find(|&&x| g.obj(x).card.name == "Wind Drake")
                .copied()
                .unwrap();
            move_to(&mut g, c, Zone::Battlefield);
            let drake = field(&g, "Wind Drake", A);
            assert_eq!(stats(&g, drake), (3, 3));
            assert_eq!(stats(&g, field(&g, "Wind Drake", B)), (2, 2));
            move_to(&mut g, id, Zone::Exile);
            assert_eq!(stats(&g, drake), (2, 2));
        }
        13810 | 14063 | 14065 | 13343 => {
            if i == 13343 {
                g.dev(DevOp::Counters {
                    card: bear,
                    kind: CounterKind::P1P1,
                    delta: 1,
                })
                .unwrap();
            }
            for card in [mine, forest, bear] {
                g.dev(DevOp::Tap { card, tapped: true }).unwrap();
            }
            g.refresh();
            advance(&mut g, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(!g.obj(mine).tapped, matches!(i, 13810 | 14063));
            assert_eq!(!g.obj(forest).tapped, matches!(i, 13810 | 14065));
            assert_eq!(!g.obj(bear).tapped, matches!(i, 13810 | 13343));
        }
        12800 | 12888 | 13257 | 13540 | 12770 | 12696 | 13901 | 12913 | 13320 | 14038 | 13875 => {
            let pt = match i {
                12800 | 12696 | 13875 => (3, 3),
                12888 => (3, 2),
                13257 | 13540 => (4, 4),
                12770 => (2, 3),
                13901 => (1, 1),
                12913 => (5, 5),
                13320 => (4, 2),
                14038 => (2, 4),
                _ => unreachable!(),
            };
            assert_eq!(stats(&g, bear), pt);
            if i == 13901 {
                assert!(kw(&g, bear, Defender))
            }
            if i == 12696 {
                assert!(kw(&g, bear, Reach))
            }
            if i == 12913 {
                advance(&mut g, |s| {
                    s.active == A && s.turn > 5 && s.step == Step::Main1 && quiet(s)
                });
                assert_eq!(stats(&g, bear), (4, 4))
            }
            if i == 13320 {
                let len = g.player(A).hand.len();
                move_to(&mut g, bear, Zone::Graveyard);
                advance(&mut g, quiet);
                assert_eq!(g.player(A).hand.len(), len + 1);
                return;
            }
            move_to(&mut g, id, Zone::Exile);
            assert_eq!(stats(&g, bear), if i == 12913 { (1, 1) } else { (2, 2) });
        }
        13066 => {
            assert!(!g.is_creature(bear));
            move_to(&mut g, id, Zone::Exile);
            assert!(g.is_creature(bear));
        }
        12766 | 13266 | 13638 | 13660 | 13433 | 13255 | 12976 | 13848 => {
            g.dev(DevOp::Tap {
                card: host,
                tapped: false,
            })
            .unwrap();
            g.refresh();
            if i == 13433 {
                assert!(kw(&g, host, Haste))
            }
            if i == 12976 || i == 13848 {
                assert!(!g.obj(foe).tapped);
                activate(&mut g, host, Target::Object(foe));
                assert!(g.obj(foe).tapped)
            } else {
                activate(&mut g, host, Target::Player(B));
                assert_eq!(g.player(B).life, if i == 13255 { 38 } else { 39 })
            }
            assert!(g.obj(host).tapped);
        }
        12680 | 12887 | 12940 | 13526 | 13601 | 14069 => {
            assert!(!control(&before, bear));
            assert!(control(&g, bear));
            let a = g.legal_mana_actions(A, &|o| o == bear)[0].clone();
            submit(&mut g, a);
            assert!(g.obj(bear).tapped);
            g.dev(DevOp::Tap {
                card: bear,
                tapped: false,
            })
            .unwrap();
            move_to(&mut g, id, Zone::Exile);
            assert!(!control(&g, bear));
        }
        13214 | 13358 | 13827 | 14033 => {
            g.dev(DevOp::Tap {
                card: forest,
                tapped: false,
            })
            .unwrap();
            g.refresh();
            let count = |s: &Game| s.legal_mana_actions(A, &|o| o == forest).len();
            assert_eq!(count(&before), 1);
            let acts = g.legal_mana_actions(A, &|o| o == forest);
            let mut colors = std::collections::BTreeSet::new();
            for a in acts {
                let mut h = g.clone();
                submit(&mut h, a);
                let pool = h.player(A).pool.units();
                let u: Vec<_> = pool.iter().filter(|u| u.source == Some(forest)).collect();
                if u.len() == if i == 13827 { 2 } else { 1 } {
                    colors.insert(format!("{:?}", u[0].color));
                }
            }
            assert_eq!(colors.len(), 5);
            move_to(&mut g, id, Zone::Exile);
            assert_eq!(count(&g), 1);
        }
        13722 => {
            assert_eq!(g.card_view(id).power, Some(3));
            let c = g
                .player(A)
                .library
                .iter()
                .find(|&&x| g.obj(x).card.name == "Wind Drake")
                .copied()
                .unwrap();
            move_to(&mut g, c, Zone::Battlefield);
            assert_eq!(stats(&g, field(&g, "Wind Drake", A)), (3, 3));
        }
        13906 => {
            for (p, x) in [(A, bear), (B, foe)] {
                let def = g.obj(x).card.clone();
                g.dev(DevOp::Put {
                    owner: p,
                    def,
                    zone: Zone::Battlefield,
                    count: 1,
                    ready: true,
                    bottom: false,
                })
                .unwrap();
                assert_eq!(g.obj(*g.battlefield.last().unwrap()).tapped, p == B);
            }
        }
        13864 | 14142 => {
            assert!(!g.can_block(foe, id));
            if i == 13864 {
                assert!(kw(&g, id, Hexproof))
            } else {
                assert!(kw(&g, id, DoubleStrike))
            }
        }
        13770 => {
            assert_eq!(stats(&g, id), (5, 5));
            advance(&mut g, |s| {
                s.turn > 5 && s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(stats(&g, id), (4, 4))
        }
        13626 | 13703 | 13854 => {
            let a = before
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.kicked||choices.times==1))
                .unwrap();
            submit(&mut before, a);
            advance(&mut before, quiet);
            let k = field(&before, n, A);
            if i == 13703 {
                assert_ne!(g.obj(id).counters, before.obj(k).counters)
            } else {
                let p = if i == 13626 { 2 } else { 1 };
                assert_eq!(before.obj(k).counters.get(&CounterKind::P1P1), Some(&p));
                assert!(!g.obj(id).counters.contains_key(&CounterKind::P1P1));
                if i == 13626 {
                    assert_eq!(before.player(A).life, 37)
                }
            }
        }
        13072 | 13373 | 13456 | 13611 | 13315 | 13332 | 13517 => {
            let owner = if matches!(i, 13315 | 13332 | 13517) {
                A
            } else {
                B
            };
            let count = if matches!(i, 13456 | 13611) { 3 } else { 1 };
            assert!(g.stack.is_empty());
            advance(&mut g, |s| {
                !s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
            });
            assert_eq!(g.active, owner);
            assert_eq!(g.stack.len(), count);
            if count == 1 && owner == A {
                advance(&mut g, quiet);
                if i == 13315 {
                    assert_eq!(
                        [mine, bear]
                            .iter()
                            .filter(|c| g.battlefield.contains(c))
                            .count(),
                        1
                    )
                }
                if i == 13332 {
                    assert!(!g.battlefield.contains(&bear))
                }
                if i == 13517 {
                    assert!(!g.battlefield.contains(&bear) || g.player(A).life == 38)
                }
            }
        }
        13557 => {
            assert_eq!(stats(&g, id), (2, 2));
            move_to(&mut before, mine, Zone::Exile);
            submit(&mut before, Action::cast(src, vec![]));
            advance(&mut before, quiet);
            assert_eq!(stats(&before, field(&before, n, A)), (3, 3));
        }
        12912 => {
            assert_eq!(stats(&g, bear), (4, 4));
            assert!(kw(&g, bear, Flying));
            move_to(&mut g, id, Zone::Exile);
            assert!(!kw(&g, bear, Flying));
            assert_eq!(stats(&g, bear), (2, 2));
        }
        13272 | 13970 | 13171 | 12794 => {
            advance(&mut g, |s| {
                s.active == A && s.turn > 5 && s.step == Step::Main1 && quiet(s)
            });
            if i == 13171 {
                assert!(control(&g, id));
                assert!(!control(&g, bear));
                let a = g.legal_mana_actions(A, &|c| c == id)[0].clone();
                submit(&mut g, a);
                assert!(g.obj(id).tapped);
                assert_eq!(g.player(A).pool.total(), 1)
            } else if i == 13970 {
                activate(&mut g, id, Target::Object(foe));
                assert!(g.obj(foe).tapped)
            } else if i == 12794 {
                let card = g.player(A).hand[0];
                move_to(&mut g, card, Zone::Exile);
                activate(&mut g, id, Target::Player(B));
                assert_eq!(g.player(B).life, 39)
            } else {
                let a = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                submit(&mut g, a);
                advance(&mut g, quiet);
                assert_eq!(g.player(A).life, 38);
                assert!(!g.battlefield.contains(&id));
                assert!(g.player(A).hand.iter().any(|&c| g.obj(c).card.name == n))
            }
        }
        12784 | 12780 | 13020 => {
            let unit = id;
            let p = A;
            let def = if p == A { B } else { A };
            let mut g = g;

            advance(&mut g, |s| {
                s.active == p
                    && s.turn > 5
                    && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let top = *g.player(def).library.last().unwrap();
            let topname = g.obj(top).card.name.clone();
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(unit, Target::Player(def))],
                },
            );
            advance(&mut g, |s| s.player(def).life < 40 && quiet(s));
            assert_eq!(
                g.player(def).life,
                if i == 12784 {
                    39
                } else {
                    40 - stats(&g, unit).1
                }
            );
            if i == 12784 {
                advance(&mut g, |s| s.player(def).exile.len() == 1);
                assert_eq!(g.player(def).exile.len(), 1);
                assert_eq!(g.obj(g.player(def).exile[0]).card.name, topname)
            }
        }
        _ => panic!("unsupported {i}"),
    }
}
