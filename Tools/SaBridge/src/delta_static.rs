use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
fn idx(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, c: ObjectId, k: Keyword) -> bool {
    g.card_view(c).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let src = g.player(A).hand[0];

    let mut ai = practice::bot(&g, A);
    for _ in 0..4 {
        if matches!(ai, Action::Cast{card,..}|Action::PlayLand{card,..} if card==src) {
            break;
        }
        assert!(
            matches!(ai, Action::Cast { .. } | Action::PlayLand { .. }),
            "AI {} {ai:?}",
            name(r)
        );
        submit(&mut g, ai);
        advance(&mut g, quiet);
        ai = practice::bot(&g, A);
    }
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI did not finish")
}
pub(super) fn pick(_g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = idx(r);
    if matches!(i, 8679 | 8687 | 8767) {
        if let Some(j) = m.choices.iter().position(|c| c.label == "2") {
            return Some(j);
        }
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickCards { options, max, .. } => Action::PickCards {
                cards: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(true),
            Decision::PickOptions {
                min: 1,
                max: 1,
                options,
                ..
            } => Action::PickOptions {
                picks: vec![if options.len() == 2
                    && g.objects.iter().any(|o| o.card.name == "Shambling Ghast")
                {
                    1
                } else {
                    0
                }],
            },
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a)
    }
    panic!("{:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
fn declare(g: &mut Game, id: ObjectId) {
    advance(g, |s| {
        s.active == A
            && matches!(s.pending(), Decision::DeclareAttackers { .. })
            && s.attack_candidates().contains(&id)
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    );
}
fn attack(g: &mut Game, id: ObjectId) {
    declare(g, id);
    advance(g, quiet)
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    if matches!(i, 8683 | 8684 | 8716 | 8717 | 8749) {
        let c = find(g, if i == 8716 { "Bog Glider" } else { BEAR });
        let o = std::sync::Arc::make_mut(&mut g.objects[c.0 as usize]);
        match i {
            8717 => o.token = true,
            8749 => {
                o.counters.insert(CounterKind::Named("LEVEL".into()), 1);
            }
            _ => o.tapped = true,
        }
    }
    if i == 8701 {
        g.set_deck_note(
            A,
            name(r),
            mtg_engine::deck_notes::DeckNote {
                types: vec!["Bear".into()],
                ..Default::default()
            },
        );
    }
    if i == 8759 {
        g.players[1]
            .counters
            .insert(CounterKind::Named("POISON".into()), 1);
    }
    if matches!(i, 8719 | 8741 | 8698 | 8746 | 8721) {
        let t = match i {
            8698 => vec![Target::Player(B)],
            8721 => vec![Target::Object(find(g, "Memnite"))],
            _ => vec![],
        };
        submit(g, Action::cast(g.player(A).hand[1], t));
        advance(g, quiet);
    }
    g.refresh()
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r);
    let n = name(r);
    let mut h = g.clone();
    let x = find(g, n);
    let b = || find(g, BEAR);
    let p = |a, t| assert_eq!(stats(g, x), (a, t));
    let k = |q| assert!(kw(g, x, q));
    let aura = |a, t| {
        let c = g.obj(x).attached_to.unwrap();
        assert_eq!(stats(g, c), (a, t));
        c
    };
    let cast = |s: &mut Game| {
        submit(s, Action::cast(s.player(A).hand[0], vec![]));
        advance(s, quiet)
    };
    let equip = |s: &mut Game, eq| {
        let act=s.legal_actions_of_card(A,eq).into_iter().find(|a|matches!(a, Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(b())]])).expect("equip");
        submit(s, act);
        advance(s, quiet);
        assert_eq!(s.obj(eq).attached_to, Some(b()));
    };
    match i {
        8679 => assert!(stats(g, x).0 > 0),
        8680 => {
            let c = g.obj(x).attached_to.unwrap();
            assert!(g.obj(c).token);
            assert_eq!(stats(g, c), (3, 1))
        }
        8681 => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).token && kw(g, id, Flying))
                .count(),
            2
        ),
        8682 => assert!(kw(g, b(), Haste)),
        8683 | 8684 | 8716 => {
            let c = if i == 8716 {
                find(g, "Bog Glider")
            } else {
                b()
            };
            advance(&mut h, |s| {
                s.turn > g.turn && s.active == A && s.step == Step::Main1
            });
            assert!(h.obj(c).tapped)
        }
        8685 | 8704 => {
            k(Hexproof);
            advance(&mut h, |s| s.active == B);
            assert!(!kw(&h, x, Hexproof))
        }
        8686 | 8764 => {
            let need = if i == 8686 { 4 } else { 2 };
            assert!(
                g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count()
                    >= need + r["cost"].as_u64().unwrap() as usize
            );
            p(4, 4)
        }
        8687 | 8767 => {
            assert!(stats(g, x).0 > 0);
            assert!(!g.obj(x).counters.is_empty())
        }
        8688 => {
            p(3, 2);
            k(Shroud)
        }
        8689 => {
            declare(&mut h, x);
            assert!(!h.can_block(find(g, "Memnite"), x))
        }
        8711 | 8717 | 8729 | 8742 | 8761 => {
            let c = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == B)
                .unwrap();
            assert!(!g.can_block(c, x))
        }
        8690 | 8705 | 8706 | 8707 | 8710 | 8754 | 8755 | 8757 | 8760 => {
            equip(&mut h, x);
            let (pt, key) = match i {
                8690 => {
                    assert_eq!(h.player(A).life, 37);
                    ((5, 5), None)
                }
                8705 => ((2, 4), None),
                8706 => ((4, 2), Some(FirstStrike)),
                8707 => ((5, 3), Some(Trample)),
                8710 => ((3, 2), Some(Flying)),
                8754 => ((2, 2), Some(Haste)),
                8755 => ((2, 5), None),
                8757 => ((4, 4), None),
                _ => ((2, 2), Some(Trample)),
            };
            assert_eq!(stats(&h, b()), pt);
            if let Some(q) = key {
                assert!(kw(&h, b(), q))
            }
        }
        8691 | 8713 => {
            let c = aura(if i == 8691 { 1 } else { 0 }, 1);
            assert!(!kw(g, c, Flying))
        }
        8692..=8696 => {
            let (a, t) = [(2, 1), (1, 1), (1, 2), (2, 3), (3, 1)][i - 8692];
            p(a, t)
        }
        8697 => {
            assert!(!kw(g, x, Flying));
            std::sync::Arc::make_mut(&mut h.objects[x.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
            h.refresh();
            assert!(kw(&h, x, Flying))
        }
        8698 => k(DoubleStrike),
        8699 => {
            cast(&mut h);
            assert!(h.obj(find(&h, "Memnite")).tapped)
        }
        8700 | 8715 | 8768 => {
            let x = if i == 8768 {
                find(g, "Rumbling Baloth")
            } else {
                x
            };
            declare(&mut h, x);
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(b(), x), (find(g, "Memnite"), x)]
                    }
                )
                .is_err());
            submit(
                &mut h,
                Action::DeclareBlockers {
                    blocks: vec![(b(), x)],
                },
            )
        }
        8701 => assert_eq!(stats(g, b()), (3, 3)),
        8702 => {
            advance(&mut h, |s| {
                s.turn > g.turn && s.active == A && s.step == Step::Main1
            });
            cast(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && s.turn > g.turn + 2
            });
            let ally = find(&h, BEAR);
            assert_eq!(stats(&h, ally), (2, 2));
            let eq = find(&h, "+2 Mace");
            let a=h.legal_actions_of_card(A,eq).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==vec![vec![Target::Object(x)]])).unwrap();
            submit(&mut h, a);
            advance(&mut h, quiet);
            assert_eq!(stats(&h, ally), (3, 2))
        }
        8703 => assert!(stats(g, x) == (5, 5) || g.player(B).life == 35),
        8708 | 8712 | 8733 | 8743 => {
            if i == 8708 {
                p(4, 3)
            }
            assert!(g.must_attack(x))
        }
        8709 | 8762 => {
            attack(&mut h, b());
            assert_eq!(stats(&h, b()), (3, 2))
        }
        8714 => {
            k(Trample);
            assert!(!g.obj(x).counters.is_empty())
        }
        8718 => p(2, 4),
        8719 => p(4, 4),
        8720 | 8736 => {
            let who = g.obj(b()).controller;
            advance(&mut h, |s| {
                s.active == who && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut h,
                Action::DeclareAttackers {
                    attackers: vec![(b(), Target::Player(if who == A { B } else { A }))],
                },
            );
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!((h.player(A).life, h.player(B).life), (40, 40))
        }
        8721 => assert_eq!(g.obj(x).counters.get(&CounterKind::P1P1), Some(&1)),
        8722 | 8730 | 8744 | 8765 => {
            let c = aura(4, 4);
            if i == 8744 {
                assert!(kw(g, c, Trample))
            }
        }
        8723 => assert!(kw(g, find(g, "Plains"), Shroud)),
        8724 => {
            let c = aura(-1, 2);
            assert!(!kw(g, c, Flying))
        }
        8725 => {
            aura(3, 3);
        }
        8726 => {
            p(6, 9);
            assert_eq!(g.player(A).exile.len(), 2)
        }
        8727 => p(2, 2),
        8728 => assert!(stats(g, x) == (7, 7) || g.player(A).life == 44),
        8731 => assert!(kw(g, b(), Shroud)),
        8732 => assert!(kw(g, find(g, "+2 Mace"), Shroud)),
        8734 => p(3, 4),
        8735 => assert!(g.can_block(b(), find(g, "Witch Engine"))),
        8766 => assert!(!g.can_attack(x, Target::Player(B))),
        8737 | 8758 | 8763 => {
            advance(&mut h, |s| {
                s.turn > g.turn && s.active == A && s.step == Step::Main1
            });
            assert!(!h.attack_candidates().contains(&x));
            if i == 8758 {
                p(5, 5);
                assert!(h.cant_block(x))
            }
        }
        8738 => {
            aura(3, 4);
        }
        8739 => {
            aura(4, 3);
        }
        8740 | 8741 => k(FirstStrike),
        8745 => p(10, 10),
        8746 => {
            assert!(kw(g, b(), Trample));
            assert_eq!(stats(g, b()), (3, 2))
        }
        8747 => assert!(g.characteristics(b()).colors.is_empty()),
        8748 => assert_eq!(stats(g, find(g, "Rakdos Cackler")), (2, 1)),
        8749 => assert_eq!(stats(g, b()), (4, 4)),
        8750 => p(4, 4),
        8751 => assert!(g.cant_block(b())),
        8752 => {
            assert_eq!(stats(g, b()), (3, 3));
            cast(&mut h);
            assert_eq!(stats(&h, b()), (4, 4))
        }
        8753 => p(3, 3),
        8756 => p(6, 6),
        8759 => k(Infect),
        _ => panic!("{n} {i}"),
    }
}
