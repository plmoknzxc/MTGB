use super::*;
use mtg_engine::card::Keyword;

const BEAR: &str = "Runeclaw Bear";
fn idx(r: &Value) -> usize {
    r["idx"].as_u64().unwrap() as usize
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

    // Keep the condition helper out of AI's other cast choices.
    while g.player(A).hand.len() > 1 {
        let id = g.player(A).hand[1];
        remove(&mut g, id)
    }
    if matches!(idx(r), 12 | 17 | 28 | 104 | 105) {
        let id = find(&g, "Trusty Machete");
        remove(&mut g, id)
    }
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
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let n = match idx(r) {
        0 | 20 | 30 => BEAR,
        9 | 10 => "Sky Skiff",
        25 => "Grizzly Bears",
        36 => "Steel Overseer",
        95 => "Shivan Dragon",
        _ => "",
    };
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down&&choices.alt.is_none()&&!choices.bestow&&!choices.kicked&&choices.times==0));
    }
    if !n.is_empty() {
        let id = find(g, n);
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| c.key == format!("card:{}", id.0 + 1))
        {
            return Some(j);
        }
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

use mtg_engine::{DevOp, Zone};
fn play(g: &mut Game, targets: Vec<Target>) {
    let card = g.player(A).hand[0];
    submit(g, Action::cast(card, targets));
    advance(g, quiet);
}
fn remove(g: &mut Game, card: ObjectId) {
    g.dev(DevOp::Move {
        card,
        zone: Zone::Exile,
        bottom: false,
    })
    .unwrap();
    g.refresh()
}
fn available(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. }))
}
fn attacks(g: &mut Game, id: ObjectId, who: PlayerId) {
    let other = if who == A { B } else { A };
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(other))],
        },
    )
}
fn next_attack(g: &mut Game, who: PlayerId, id: ObjectId) {
    advance(g, |s| {
        s.active == who
            && matches!(s.pending(), Decision::DeclareAttackers { .. })
            && s.attack_candidates().contains(&id)
    });
}
fn hand(g: &Game, n: &str) -> ObjectId {
    *g.player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn cast(g: &mut Game, n: &str, ts: Vec<Target>) {
    submit(g, Action::cast(hand(g, n), ts));
    advance(g, quiet)
}
fn tapped(g: &Game) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
        .count()
}
fn p1(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&mtg_engine::card::CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    let src = hand(g, name(r));
    let mut h = g.clone();
    match i {
        4 | 53..=57 | 74..=77 | 80 => {
            let mut a = Action::cast(src, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                if i == 80 {
                    choices.times = 2
                } else {
                    choices.kicked = true
                }
            }
            submit(&mut h, a);
            advance(&mut h, quiet);
            let id = find(&h, name(r));
            assert_eq!(
                p1(&h, id),
                match i {
                    4 => 1,
                    74 | 75 => 3,
                    76 | 77 => 4,
                    _ => 2,
                }
            );
            if i == 56 {
                assert!(kw(&h, id, Keyword::Trample))
            }
        }
        14 => {
            let id = find(g, BEAR);
            let a=h.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.bestow&&choices.targets==vec![vec![Target::Object(id)]])).unwrap();
            submit(&mut h, a);
            advance(&mut h, quiet);
            assert_eq!(stats(&h, id), (6, 6));
            assert!(kw(&h, id, Keyword::FirstStrike) && kw(&h, id, Keyword::Flying));
            let arch = find(&h, name(r));
            remove(&mut h, id);
            assert!(h.is_creature(arch) && h.obj(arch).attached_to.is_none());
        }
        24 => {
            let cost = g.hand_display_cost(A, src).mana_value();
            cast(&mut h, "Divination", vec![]);
            assert_eq!(h.hand_display_cost(A, src).mana_value() + 2, cost)
        }
        38 => {
            g.seat.commanders.push((A, find(g, BEAR)));
            g.refresh()
        }
        58..=62 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Swamp")
                .unwrap();
            remove(&mut h, id);
            submit(
                &mut h,
                Action::PlayLand {
                    card: src,
                    back: false,
                },
            );
            advance(&mut h, quiet);
            assert!(h.obj(find(&h, name(r))).tapped)
        }
        63 | 64 | 70 | 71 | 72 => {
            let ids = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).controller == A)
                .collect::<Vec<_>>();
            if i == 72 {
                remove(&mut h, find(g, "Memnite"))
            } else {
                for &id in &ids[8..] {
                    remove(&mut h, id)
                }
            }
            play(&mut h, vec![]);
            let id = find(&h, name(r));
            match i {
                63 => assert_eq!(stats(&h, id), (0, 3)),
                64 => assert!(!kw(&h, id, Keyword::DoubleStrike)),
                70 => assert_eq!(stats(&h, id), (3, 3)),
                71 => assert_eq!(stats(&h, id), (2, 3)),
                _ => assert_eq!(stats(&h, id), (3, 3)),
            }
        }
        73 => {
            assert_eq!(g.hand_display_cost(A, src).mana_value(), 5);
            remove(&mut h, g.player(A).graveyard[0]);
            assert_eq!(h.hand_display_cost(A, src).mana_value(), 7)
        }
        78 | 79 => {
            cast(&mut h, "Shock", vec![Target::Object(find(g, "Memnite"))]);
            play(&mut h, vec![]);
            assert_eq!(p1(&h, find(&h, name(r))), 2)
        }
        81 => {
            remove(&mut h, find(g, "Desert"));
            play(&mut h, vec![]);
            assert!(!kw(&h, find(&h, name(r)), Keyword::Trample))
        }
        93 => {
            assert!(available(g, src))
        }
        99 => {
            remove(&mut h, src);
            let id = *h.player(A).exile.last().unwrap();
            assert!(available(&h, id));
            let a = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut h, a);
            advance(&mut h, quiet);
            assert_eq!(stats(&h, find(&h, name(r))), (3, 3))
        }
        _ => {}
    }
}
fn votes(n: &str, optional: bool) {
    let mut db=practice::catalog_db(&["Name:Test Ballot\nManaCost:0\nTypes:Sorcery\nA:SP$ Vote | Choices$ Gain,Lose\nSVar:Gain:DB$ GainLife | LifeAmount$ 1\nSVar:Lose:DB$ LoseLife | LifeAmount$ 1"]);
    let mut g=mtg_engine::scenario::build(&mut db,&serde_json::from_value(json!({"name":"ballot","players":[{"battlefield":[n],"hand":["Test Ballot"]},{}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let src = g.player(A).hand[0];
    submit(&mut g, Action::cast(src, vec![]));
    for (who, m) in [(A, 1), (A, if optional { 0 } else { 1 }), (B, 1)] {
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::PickOptions { .. }) || quiet(s)
        });
        assert!(
            matches!(g.pending(),Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Vote,min,..}if player==who&&min==m),
            "{:?}",
            g.pending()
        );
        submit(
            &mut g,
            Action::PickOptions {
                picks: vec![usize::from(who == B)],
            },
        );
    }
    advance(&mut g, quiet);
    assert_eq!(g.player(A).life, 21);
}

fn villain(n: &str) {
    let mut db=practice::catalog_db(&["Name:Test Villain\nManaCost:0\nTypes:Sorcery\nA:SP$ VillainousChoice | Defined$ Opponent | Choices$ Gain,Lose\nSVar:Gain:DB$ GainLife | LifeAmount$ 1\nSVar:Lose:DB$ LoseLife | LifeAmount$ 1"]);
    let mut g=mtg_engine::scenario::build(&mut db,&serde_json::from_value(json!({"name":"choices","players":[{"battlefield":[n],"hand":["Test Villain"]},{}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let src = g.player(A).hand[0];
    submit(&mut g, Action::cast(src, vec![]));
    for _ in 0..2 {
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::PickOptions { .. }) || quiet(s)
        });
        assert!(matches!(
            g.pending(),
            Decision::PickOptions { player: B, .. }
        ));
        submit(&mut g, Action::PickOptions { picks: vec![0] })
    }
    advance(&mut g, quiet);
    assert_eq!(g.player(A).life, 22)
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
fn equip(g: &mut Game, src: ObjectId, host: ObjectId) {
    let target = |id| {
        g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().copied().eq([Target::Object(id)])))
    };
    assert!(target(find(g, "Grizzly Bears")).is_none());
    let act = target(host).unwrap();
    submit(g, act);
    advance(g, quiet);
    assert_eq!(g.obj(src).attached_to, Some(host));
}
fn opponent(h: &mut Game) {
    advance(h, |s| s.active == B && s.step == Step::Main1 && quiet(s))
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r);
    let x = find(g, name(r));
    let mut h = g.clone();
    let b = || find(g, BEAR);
    let f = || find(g, "Grizzly Bears");
    let host = || g.obj(x).attached_to.expect(name(r));
    let sub = |s: &Game, id, t: &str| s.characteristics(id).types.has_subtype(t);
    let giant = || find(g, "Hill Giant");
    match i {
        0 | 1 | 15 | 20 => {
            let id = if i == 0 || i == 20 { host() } else { x };
            assert!(
                g.card_view(id)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, Protection(_) | ProtectionFrom(..))),
                "{:?}",
                g.card_view(id).keywords
            )
        }
        2 | 3 | 11 | 35 => {
            assert!(!g.attack_is_free(f(), Target::Player(A)));
            if i == 35 {
                assert!(!g.can_attack(find(g, "Sengir Vampire"), Target::Player(A)))
            }
            remove(&mut h, x);
            assert!(h.attack_is_free(f(), Target::Player(A)))
        }
        4 | 53..=57 | 74..=77 | 78 | 79 | 80 => {
            assert_eq!(p1(g, x), 0);
            if i == 56 {
                assert!(!kw(g, x, Trample))
            }
        }
        5..=8 | 19 | 21 | 22 => {
            let ids = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| {
                    g.obj(id).controller == B
                        && match i {
                            5 | 6 => ["Memnite", "Icy Manipulator", "Ornithopter"]
                                .contains(&g.obj(id).card.name.as_str()),
                            7 | 8 => g.is_creature(id),
                            21 => g.obj(id).card.name == "Darksteel Citadel",
                            _ => true,
                        }
                })
                .collect::<Vec<_>>();
            for &card in &ids {
                h.dev(DevOp::Tap { card, tapped: true }).unwrap();
            }
            opponent(&mut h);
            let untapped = ids
                .iter()
                .copied()
                .filter(|&id| !h.obj(id).tapped)
                .collect::<Vec<_>>();
            if i == 19 {
                assert!(!untapped.is_empty() && untapped.len() < ids.len());
                assert!(
                    untapped.iter().all(|&id| h.is_creature(id))
                        || untapped.iter().all(|&id| matches!(
                            h.obj(id).card.name.as_str(),
                            "Swamp" | "Mountain"
                        ))
                        || untapped
                            .iter()
                            .all(|&id| ["Memnite", "Ornithopter", "Icy Manipulator"]
                                .contains(&h.obj(id).card.name.as_str()))
                )
            } else {
                assert_eq!(untapped.len(), if i == 22 { 2 } else { 1 })
            }
        }
        9 | 10 => {
            assert_eq!(host(), find(g, "Sky Skiff"));
            assert_eq!(stats(g, host()), if i == 9 { (4, 5) } else { (5, 3) });
            assert!(kw(g, host(), if i == 9 { Flying } else { FirstStrike }));
            remove(&mut h, x);
            assert!(!h.is_creature(host()))
        }
        12 | 40 | 104 | 105 | 17 | 28 => {
            let src = if i == 12 || i == 40 {
                x
            } else {
                find(g, "Trusty Machete")
            };
            let id = match i {
                12 => b(),
                40 => find(g, "Memnite"),
                _ => x,
            };
            let before = stats(g, id);
            equip(&mut h, src, id);
            let cost = match i {
                12 => 2,
                17 => 0,
                _ => 1,
            };
            assert_eq!(tapped(&h) - tapped(g), cost);
            match i {
                12 => assert_eq!(stats(&h, id), (5, 5)),
                40 => assert_eq!(stats(&h, id), (3, 3)),
                17 => {
                    assert!(kw(&h, x, DoubleStrike) && kw(&h, x, Indestructible));
                    opponent(&mut h);
                    assert!(!kw(&h, x, DoubleStrike))
                }
                28 => assert_eq!(stats(&h, find(g, "Knight Errant")), (3, 3)),
                _ => {
                    assert_eq!(stats(&h, id), (before.0 + 2, before.1 + 1));
                    assert_eq!(
                        g.hand_display_cost(A, hand(g, "Short Sword")).mana_value(),
                        0
                    )
                }
            }
        }
        13 => assert!(stats(g, x).0 >= 1 && stats(g, x).0 == stats(g, x).1),
        14 => assert_eq!(stats(g, x), (4, 4)),
        16 | 18 => {
            opponent(&mut h);
            let id = find(&h, "Evolving Wilds");
            let a = h
                .legal_actions_of_card(B, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, a);
            advance(&mut h, |s| {
                quiet(s) || matches!(s.pending(), Decision::PickCards { .. })
            });
            if i == 16 {
                assert!(quiet(&h));
                assert_eq!(h.player(B).library.len(), 9)
            } else {
                assert!(
                    matches!(h.pending(),Decision::PickCards{options,..}if options.len()==4),
                    "{:?}",
                    h.pending()
                )
            }
        }
        23 => {
            votes(name(r), true);
            villain(name(r))
        }
        24 => assert!(kw(g, find(g, "Suntail Hawk"), Vigilance)),
        25 => assert_eq!(stats(g, host()), (-1, 2)),
        26 => {
            next_attack(&mut h, A, x);
            let d = Target::Player(B);
            assert!(h.check_attackers(&[x, b()], &[d], &[(x, d)]).is_err());
            assert!(h
                .check_attackers(&[x, b()], &[d], &[(x, d), (b(), d)])
                .is_ok())
        }
        27 => {
            assert!(sub(g, find(g, "Mountain"), "Island"));
            assert_eq!(stats(g, find(g, "Merfolk of the Pearl Trident")), (2, 2))
        }
        29 => {
            assert_eq!(g.hand_size_limit(B), Some(6));
            assert_eq!(g.hand_size_limit(A), Some(7))
        }
        30 => {
            assert!(!g.is_creature(host()) && sub(g, host(), "Forest"))
        }
        31 => {
            assert_eq!(stats(g, x), (6, 6));
            assert!(kw(g, x, Flying));
            h.dev(DevOp::Life {
                player: A,
                life: 29,
            })
            .unwrap();
            h.refresh();
            assert_eq!(stats(&h, x), (1, 1))
        }
        32 | 39 => {
            let id = if i == 32 {
                find(g, "Rootwalla")
            } else {
                hand(g, "Drifting Meadow")
            };
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, a);
            advance(&mut h, quiet);
            assert_eq!(tapped(&h) - tapped(g), usize::from(i == 32));
            if i == 32 {
                assert_eq!(stats(&h, id), (4, 4))
            } else {
                assert_eq!(h.player(A).library.len() + 1, g.player(A).library.len())
            }
        }
        33 => {
            assert!(sub(g, find(g, "Swamp"), "Island"));
            assert!(!g.attack_candidates().contains(&b()));
            assert!(g.attack_candidates().contains(&find(g, "Suntail Hawk")))
        }
        34 => {
            assert!(g.battlefield.iter().any(|&id| g.obj(id).controller == B
                && g.is_creature(id)
                && !g.can_attack(id, Target::Player(A))));
            assert!(g.can_attack(find(g, "Suntail Hawk"), Target::Player(A)))
        }
        36 => {
            opponent(&mut h);
            assert!(!h.attack_candidates().contains(&host()));
            assert!(h.legal_actions_of_card(B, host()).is_empty());
            remove(&mut h, x);
            assert!(!h.legal_actions_of_card(B, host()).is_empty())
        }
        37 => {
            cast(&mut h, "Llanowar Elves", vec![]);
            assert!(!available(&h, hand(g, "Shock")));
            assert!(available(&h, hand(g, "Memnite")))
        }
        38 => {
            opponent(&mut h);
            let card = h.player(B).hand[0];
            let a = Action::cast(card, vec![Target::Object(b())]);
            submit(&mut h, a);
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&id| h.obj(id).controller == B && h.obj(id).tapped)
                    .count(),
                4
            )
        }
        41..=52 => {
            assert_eq!(g.paired_with(x), Some(b()));
            assert_eq!(g.paired_with(b()), Some(x));
            match i {
                41 | 50 | 52 => {
                    let a = if i == 41 {
                        2
                    } else if i == 50 {
                        1
                    } else {
                        4
                    };
                    assert_eq!(stats(g, b()), (2 + a, 2 + a));
                    remove(&mut h, x);
                    assert_eq!(stats(&h, b()), (2, 2))
                }
                _ => {
                    let k = match i {
                        42 => Hexproof,
                        43 => FirstStrike,
                        44 => Haste,
                        45 => Lifelink,
                        46 => Deathtouch,
                        47 => Trample,
                        48 => DoubleStrike,
                        49 => Vigilance,
                        51 => Flying,
                        _ => unreachable!(),
                    };
                    assert!(kw(g, x, k.clone()) && kw(g, b(), k.clone()));
                    remove(&mut h, x);
                    assert!(!kw(&h, b(), k))
                }
            }
            assert!(h.paired_with(b()).is_none())
        }
        58..=62 => {
            assert!(!g.obj(x).tapped);
            assert_eq!(
                g.legal_mana_actions(A, &|id| id == x).into_iter().count(),
                2
            )
        }
        63 => assert_eq!(stats(g, x), (3, 3)),
        64 => assert!(kw(g, x, DoubleStrike)),
        70 => assert_eq!(stats(g, x), (5, 5)),
        71 => assert_eq!(stats(g, x), (3, 4)),
        65 | 66 | 82 => {
            assert_eq!(h.speed(A), 1);
            for j in 2..=4 {
                if j > 2 {
                    opponent(&mut h);
                    advance(&mut h, |s| {
                        s.active == A && s.step == Step::Main1 && quiet(s)
                    })
                }
                cast(&mut h, "Shock", vec![Target::Player(B)]);
                assert_eq!(h.speed(A), j);
                match i {
                    65 => assert_eq!(kw(&h, x, Lifelink), j == 4),
                    66 => assert_eq!(kw(&h, x, Vigilance), j == 4),
                    _ => {
                        assert_eq!(stats(&h, b()).0, 2 + j as i32);
                        assert_eq!(
                            h.hand_display_cost(A, hand(g, "Divination")).mana_value(),
                            1
                        )
                    }
                }
            }
        }
        67..=69 => {
            assert_eq!(g.must_attack(x), i != 68);
            assert!(g.required_blocks(&[x], &[f()]).contains(&(x, f())))
        }
        72 => {
            assert_eq!(stats(g, x), (4, 3));
            assert!(kw(g, x, Vigilance));
            remove(&mut h, find(g, "Memnite"));
            assert!(kw(&h, x, Vigilance))
        }
        73 => assert_eq!(stats(g, x), (4, 5)),
        81 => {
            assert_eq!(stats(g, x), (4, 2));
            assert!(kw(g, x, Trample))
        }
        83 => assert!(g.can_block(x, find(g, "Dauthi Slayer"))),
        84 => {
            let card = hand(g, "Healing Salve");
            let a=g.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|t|*t==Target::Player(A)))).unwrap();
            submit(&mut h, a);
            advance(&mut h, quiet);
            assert_eq!(h.player(A).life, g.player(A).life)
        }
        85 | 86 => {
            cast(&mut h, "Battlegrowth", vec![Target::Object(x)]);
            assert_eq!(p1(&h, x), 0);
            let mut k = g.clone();
            cast(&mut k, "Battlegrowth", vec![Target::Object(b())]);
            assert_eq!(p1(&k, b()), 1)
        }
        87 | 88 => {
            let id = find(g, "Ornithopter");
            if i == 88 {
                assert!(kw(g, id, Hexproof))
            }
            next_attack(&mut h, A, id);
            attacks(&mut h, id, A);
            opponent(&mut h);
            assert_eq!(h.player(B).life, g.player(B).life - 2)
        }
        89 => {
            cast(&mut h, "Shock", vec![Target::Object(giant())]);
            opponent(&mut h);
            assert_eq!(h.obj(giant()).damage, 2)
        }
        90 => {
            h.dev(DevOp::Tap {
                card: x,
                tapped: true,
            })
            .unwrap();
            opponent(&mut h);
            assert!(!h.obj(x).tapped)
        }
        91 | 92 => {
            assert!(!g.can_block(x, giant()) && g.can_block(x, f()));
            opponent(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert!(!h.can_attack(x, Target::Player(B)));
            h.dev(DevOp::Tap {
                card: giant(),
                tapped: true,
            })
            .unwrap();
            h.refresh();
            assert!(h.can_attack(x, Target::Player(B)))
        }
        93 | 94 => {
            let n = if i == 93 {
                "Hill Giant"
            } else {
                "Muscle Sliver"
            };
            let id = hand(g, n);
            if i == 93 {
                h.seat.commanders.push((A, id));
                h.refresh();
            }
            let before = h.player(A).library.len();
            submit(&mut h, Action::cast(id, vec![]));
            advance(&mut h, |s| s.player(A).library.len() < before || quiet(s));
            assert!(h.player(A).library.len() < before)
        }
        95 => assert_eq!(stats(g, host()), (1, 1)),
        96..=98 => {
            assert!(g.stx_hand_visible(B, A));
            assert_eq!(g.stx_hand_visible(A, B), i != 98)
        }
        99 => assert_eq!(stats(g, x), (3, 3)),
        100..=103 => {
            let id = hand(g, "Memnite");
            submit(&mut h, Action::cast(id, vec![]));
            let spell = h.stack.last().unwrap().source;
            assert!(h.spell_uncounterable(spell));
            if i == 103 {
                assert!(kw(g, b(), Trample))
            }
        }
        _ => unreachable!(),
    }
}
