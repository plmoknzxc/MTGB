use super::*;
#[path = "nova_static_late.rs"]
mod late;
use mtg_engine::card::{CounterKind, Keyword};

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
    if idx(r) >= 10572 {
        return late::check(g, r);
    }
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
    if idx(r) >= 10572 {
        return late::pick(_g, r, m, s);
    }
    let i = idx(r);

    if matches!(i, 10314 | 10383) {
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

pub(super) fn prepare(g: &mut Game, r: &Value) {
    if idx(r) >= 10572 {
        return late::prepare(g, r);
    }
    let i = idx(r) - 10000;
    if matches!(i, 480 | 485 | 496 | 497 | 525 | 549 | 559 | 546) {
        for _ in 0..if matches!(i, 496 | 525) { 2 } else { 1 } {
            let c = g.player(A).hand[1];
            submit(
                g,
                Action::cast(
                    c,
                    if i == 546 {
                        vec![Target::Player(B)]
                    } else {
                        vec![]
                    },
                ),
            );
            advance(g, quiet);
        }
    }
    if i == 545 {
        let c = find(g, "Snow-Covered Forest");
        std::sync::Arc::make_mut(&mut g.objects[c.0 as usize]).tapped = true;
    }
    g.refresh()
}
pub(super) fn activate(mut g: Game, r: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    if idx(r) >= 10572 {
        return late::activate(g, r, frames, replies);
    }
    if idx(r) == 10501 {
        let b = find(&g, BEAR);
        let a=g.legal_actions_of_card(A,g.player(A).hand[0]).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.bestow&&choices.targets==vec![vec![Target::Object(b)]] )).unwrap();
        submit(&mut g, a);
        advance(&mut g, quiet);
        assert_eq!(stats(&g, b), (4, 4));
        assert!(kw(&g, b, Keyword::Intimidate));
    }
}
fn equip(g: &mut Game, id: ObjectId, b: ObjectId) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==vec![vec![Target::Object(b)]])).expect("equip");
    submit(g, a);
    advance(g, quiet);
    assert_eq!(g.obj(id).attached_to, Some(b));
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
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    if idx(r) >= 10572 {
        return late::resolved(g, r);
    }
    let i = idx(r) - 10000;
    let n = name(r);
    let mut h = g.clone();
    if matches!(i, 520 | 571 | 478 | 476) {
        let c = *g
            .player(A)
            .library
            .iter()
            .find(|&&o| g.obj(o).card.name != "Forest")
            .unwrap();
        if i == 476 {
            let id = h.add_commander(A, g.obj(c).card.clone());
            submit(&mut h, Action::cast(id, vec![]));
            advance(&mut h, quiet)
        } else {
            h.create_card(A, g.obj(c).card.clone(), mtg_engine::Zone::Hand);
            h.refresh();
        }
    }
    let b = || find(g, BEAR);
    let x = find(g, n);
    let p = |a, t| assert_eq!(stats(g, x), (a, t));
    let k = |q| assert!(kw(g, x, q));
    let attached = || g.obj(x).attached_to.expect("attached");
    let enemy = || {
        *g.battlefield
            .iter()
            .find(|&&o| g.obj(o).controller == B && g.is_creature(o))
            .unwrap()
    };
    let typ = |id, t| g.characteristics(id).types.types.contains(&t);
    let ward = |q| Ward(mtg_engine::card::Cost::parse(q).unwrap());
    let shield = || {
        let mut s = g.clone();
        submit(&mut s, Action::Pass);
        let shock = s.player(B).hand[0];
        assert!(s
            .check_action(B, &Action::cast(shock, vec![Target::Player(A)]))
            .is_err());
        assert!(s
            .check_action(B, &Action::cast(shock, vec![Target::Player(B)]))
            .is_ok());
    };
    match i {
        472 => {
            p(8, 8);
            k(Flying);
            shield()
        }
        473 | 474 | 475 | 487 | 489 | 522 | 552 | 563 | 567 | 570 => {
            let c = attached();
            assert_eq!(c, b());
            assert_eq!(
                stats(g, c),
                match i {
                    474 => (4, 3),
                    475 => (1, 1),
                    487 | 489 | 563 => (4, 4),
                    522 => (4, 2),
                    567 => (3, 1),
                    _ => (2, 2),
                }
            );
            match i {
                473 | 552 => assert!(kw(g, c, Flying)),
                475 => assert!(g.characteristics(c).types.has_subtype("Frog")),
                487 | 489 | 563 => assert!(!g.can_block(enemy(), c)),
                567 => assert!(g.must_attack(c)),
                570 => {
                    advance(&mut h, |s| {
                        s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
                    });
                    submit(
                        &mut h,
                        Action::DeclareAttackers {
                            attackers: vec![(c, Target::Player(A))],
                        },
                    );
                    advance(&mut h, |s| s.active == A);
                    assert_eq!(h.player(A).life, 40)
                }
                _ => (),
            }
        }
        476 => {
            let id = find(&h, "Isamaru, Hound of Konda");
            assert!(kw(&h, id, Indestructible));
            advance(&mut h, |s| s.active == B);
            assert!(!kw(&h, id, Indestructible));
        }
        477 => {
            assert!(kw(g, b(), Flying) && !kw(g, enemy(), Flying))
        }
        478 => {
            let kor = find(g, "Kor Aeronaut");
            let z = *h.player(A).hand.last().unwrap();
            submit(&mut h, Action::cast(z, vec![]));
            advance(&mut h, quiet);
            let eq = find(&h, "Bone Saw");
            equip(&mut h, eq, x);
            assert_eq!(stats(&h, kor), (4, 4))
        }
        479 | 484 | 488 | 495 | 499 | 502 | 506 | 510 | 511 | 512 | 523 | 551 | 553 | 556 | 565 => {
            let host = if matches!(i, 488 | 499) {
                find(g, "Elite Vanguard")
            } else {
                b()
            };
            equip(&mut h, x, host);
            let bonus = match i {
                479 | 502 | 523 => (2, 1),
                484 | 488 => (1, 1),
                495 | 510 | 511 | 565 => (2, 0),
                499 | 553 => (3, 0),
                506 => (2, 2),
                556 => (1, 0),
                _ => (0, 0),
            };
            let v = stats(g, host);
            assert_eq!(stats(&h, host), (v.0 + bonus.0, v.1 + bonus.1));
            let has = |q| assert!(kw(&h, host, q));
            match i {
                479 => has(ward("2")),
                488 => has(Vigilance),
                499 => has(Lifelink),
                502 => has(Trample),
                506 => assert!(h.cant_block(host)),
                511 => k(Indestructible),
                512 => has(Indestructible),
                551 => has(Shroud),
                _ => (),
            }
        }
        480 => p(3, 3),
        481 => {
            let id = b();
            assert!(typ(id, mtg_engine::card::CardType::Land));
            p(7, 7)
        }
        482 | 533 => {
            assert_eq!(g.land_plays_limit(A), if i == 482 { 3 } else { 2 });
            assert_eq!(g.land_plays_limit(B), 1)
        }
        483 | 493 => votes(n, i == 483),
        485 => {
            k(Indestructible);
            k(Trample)
        }
        486 => assert!(kw(g, b(), Intimidate)),
        490 | 507 | 518 | 519 | 540 | 555 => {
            let t = attached();
            assert!(g.obj(t).token);
            assert_eq!(
                stats(g, t),
                match i {
                    490 => (2, 2),
                    507 => (1, 1),
                    518 => (4, 4),
                    519 => (2, 1),
                    540 => (1, 1),
                    _ => (2, 3),
                }
            );
            if i == 518 || i == 519 {
                assert!(kw(g, t, Flying))
            }
        }
        491 | 505 | 514 | 537 => {
            let c = b();
            assert_eq!(stats(g, c), (3, 3));
            assert!(kw(
                g,
                c,
                match i {
                    491 => Flying,
                    505 => Lifelink,
                    _ => DoubleStrike,
                }
            ));
            advance(&mut h, |s| s.active == B);
            assert!(!kw(
                &h,
                c,
                match i {
                    491 => Flying,
                    505 => Lifelink,
                    _ => DoubleStrike,
                }
            ))
        }
        492 => assert!(!g.can_block(enemy(), b())),
        494 | 538 => {
            let c = b();
            let gained = |s: &Game| {
                if i == 494 {
                    kw(s, c, Trample)
                } else {
                    !s.can_block(enemy(), c)
                }
            };
            assert!(!gained(g));
            let spell = h.player(A).hand[0];
            submit(&mut h, Action::cast(spell, vec![Target::Object(x)]));
            advance(&mut h, quiet);
            assert!(gained(&h));
        }
        496 => p(4, 4),
        497 => p(5, 5),
        498 => {
            p(2, 5);
            assert!(kw(g, find(g, "Memnite"), ward("2")))
        }
        500 => {
            k(FirstStrike);
            assert!(!g.obj(x).counters.is_empty());
            shield()
        }
        501 => {
            k(Intimidate);
            p(2, 2)
        }
        503 => {
            k(Flying);
            k(Lifelink);
            p(6, 6)
        }
        504 | 516 => {
            assert!(!g.can_block(enemy(), b()));
            if i == 504 {
                assert!(kw(g, b(), Reach))
            }
        }
        508 | 513 | 557 | 561 => {
            let a = *g
                .battlefield
                .iter()
                .find(|&&o| g.obj(o).controller == A && g.is_creature(o) && o != x)
                .unwrap();
            assert!(g.can_block(enemy(), a))
        }
        509 => {
            k(Defender);
            shield()
        }
        515 | 517 => {
            let crew = g
                .legal_actions_of_card(A, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, crew);
            advance(&mut h, quiet);
            assert!(h.is_creature(x));
            assert_eq!(stats(&h, x), if i == 515 { (10, 7) } else { (4, 5) })
        }
        520 => {
            let c = h.player(A).hand[0];
            assert!(h
                .legal_actions_of_card(A, c)
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..}if choices.face_down)))
        }
        521 => assert!(kw(g, find(g, "Changeling Outcast"), Melee)),
        524 => {
            k(Trample);
            p(2, 2);
            std::sync::Arc::make_mut(&mut h.objects[x.0 as usize])
                .counters
                .insert(CounterKind::Named("AGE".into()), 2);
            h.refresh();
            assert_eq!(stats(&h, x), (4, 4))
        }
        525 => p(6, 5),
        526 => {
            let e = find(g, "Llanowar Elves");
            assert!(kw(g, e, Shroud))
        }
        527 => assert!(
            stats(g, x) == (5, 6) || g.battlefield.iter().filter(|&&o| g.obj(o).token).count() == 2
        ),
        528 => {
            assert_eq!(stats(g, b()), (4, 4));
            assert_eq!(stats(g, enemy()), (2, 2))
        }
        529 => assert!(g
            .battlefield
            .iter()
            .all(|&o| typ(o, mtg_engine::card::CardType::Enchantment))),
        530 => {
            std::sync::Arc::make_mut(&mut h.objects[x.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
            h.refresh();
            assert!(kw(&h, x, Lifelink))
        }
        531 => {
            assert!(!g.can_block(enemy(), x));
            assert!(g.can_block(find(g, "Wall of Wood"), x))
        }
        532 => assert!(g.characteristics(attached()).types.has_subtype("Swamp")),
        534 => {
            k(Flying);
            p(1, 2)
        }
        535 => p(3, 3),
        536 => {
            let c = g.player(A).hand[0];
            let target = |o| {
                g.check_action(A, &Action::cast(c, vec![Target::Object(o)]))
                    .is_ok()
            };
            assert!(!target(b()) && target(find(g, "Llanowar Elves")))
        }
        539 => {
            p(7, 4);
            assert!(!g.can_block(enemy(), x) && g.can_block(find(g, "Rumbling Baloth"), x))
        }
        541 => {
            assert_eq!(g.obj(x).def.name, BEAR);
            assert!(g.obj(x).counters.values().any(|&c| c == 3));
            advance(&mut h, |s| s.active == B);
            advance(&mut h, |s| {
                s.active == A && quiet(s) && s.obj(x).counters.values().any(|&c| c == 2)
            })
        }
        542 => assert_eq!(stats(g, b()), (3, 3)),
        543 => p(3, 4),
        544 => p(2, 1),
        545 => {
            let s = find(g, "Snow-Covered Forest");
            advance(&mut h, |s| {
                s.active == B && matches!(s.pending(), Decision::Priority { .. })
            });
            assert!(h.obj(s).tapped)
        }
        546 => p(4, 4),
        547 => p(3, 2),
        548 => assert_eq!(stats(g, find(g, "Llanowar Elves")), (2, 2)),
        549 => k(DoubleStrike),
        550 => p(5, 5),
        554 => assert!(kw(g, find(g, "Isamaru, Hound of Konda"), ward("2"))),
        558 => assert_eq!(g.hand_size_limit(A), None),
        559 => {
            p(3, 3);
            k(Trample)
        }
        560 => {
            assert_eq!(stats(g, b()), (0, 2));
            assert_eq!(stats(g, enemy()), (3, 2))
        }
        562 => assert!(kw(g, find(g, "Exploration"), Shroud)),
        564 => {
            assert!(!g.is_creature(x));
            let a = g
                .legal_actions_of_card(A, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, a);
            advance(&mut h, quiet);
            assert!(h.is_creature(x));
            assert_eq!(stats(&h, x), (5, 5))
        }
        566 => p(2, 2),
        568 => p(4, 3),
        569 => p(2, 1),
        571 => {
            assert_eq!(stats(g, b()), (1, 1));
            let c = h.player(A).hand[0];
            assert!(h.check_action(A, &Action::cast(c, vec![])).is_ok())
        }
        _ => panic!("unreviewed {n}"),
    }
}
