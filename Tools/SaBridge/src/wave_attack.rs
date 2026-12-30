//! Wave 186. Exercise original cards with real cast and combat actions.
//! A cloned position isolates activations which would tap, discard, or sacrifice
//! the source before its attack. Optional choices use explicit legal selections
//! when the bot would decline and leave the effect unobserved.
use crate::practice;
use mtg_engine::{card::Keyword, Game, ObjectId, Step, Target};
use mtg_engine::{Action, Decision, PlayerId};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn act(g: &mut Game, act: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, act).unwrap();
}
fn idle(g: &mut Game) {
    let action = match g.pending() {
        Decision::Priority { .. } => Action::Pass,
        Decision::DeclareAttackers { .. } => Action::DeclareAttackers { attackers: vec![] },
        Decision::DeclareBlockers { .. } => Action::DeclareBlockers { blocks: vec![] },
        _ => practice::bot(g, g.pending().player().unwrap()),
    };
    act(g, action);
}
fn settled(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).card.name == n)
        .expect(n)
}
fn pt(g: &Game, i: ObjectId) -> (i32, i32) {
    let c = g.card_view(i);
    (c.power.unwrap() as i32, c.toughness.unwrap() as i32)
}
fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life as i32, g.player(B).life as i32)
}
fn menu_spell(mut g: Game, s: u64, src: ObjectId, price: usize) {
    use practice::{Answer, Selection};
    let mut sel = Selection::default();
    let click = |g: &Game, sel: &Selection, key: &str| {
        practice::menu(g, sel, false)
            .unwrap()
            .choices
            .into_iter()
            .find(|c| c.key == key)
            .unwrap_or_else(|| panic!("missing {key}"))
            .answer
    };
    let key = |id: ObjectId| format!("card:{}", id.0 + 1);
    let first = click(&g, &sel, &key(src));
    let beast = find(&g, "Rumbling Baloth");
    let action = match s {
        1000 => {
            let Answer::AimAmount(template) = first else {
                panic!("divided spell")
            };
            sel.aiming = Some((src, false));
            sel.variable = Some(template);
            for k in ["player:2".to_owned(), key(beast)] {
                let Answer::PickNewTarget(t) = click(&g, &sel, &k) else {
                    panic!("choose target")
                };
                sel.new_targets.push(t);
            }
            click(&g, &sel, "ok")
        }
        1005 => {
            assert!(matches!(first,Answer::HandMenu(Some(i)) if i==src));
            sel.hand_menu = Some(src);
            let Answer::AimAmount(template) = click(&g, &sel, &format!("choice:{price}")) else {
                panic!("price")
            };
            sel.hand_menu = None;
            sel.aiming = Some((src, false));
            sel.variable = Some(template);
            let m = practice::menu(&g, &sel, false).unwrap();
            assert!(m
                .choices
                .iter()
                .any(|c| c.key == key(find(&g, "Storm Crow"))));
            click(&g, &sel, &key(beast))
        }
        1015 => {
            assert!(matches!(first,Answer::Aim(i,false) if i==src));
            sel.aiming = Some((src, false));
            let Answer::AimSecond(card, t) = click(&g, &sel, &key(beast)) else {
                panic!("fight")
            };
            assert_eq!((card, t), (src, beast));
            sel.first_target = Some(t);
            click(&g, &sel, &key(find(&g, "Runeclaw Bear")))
        }
        _ => unreachable!(),
    };
    let Answer::Submit(chosen) = action else {
        panic!("cast")
    };
    act(&mut g, chosen);
    if s == 1000 {
        advance_to(&mut g, |g| {
            matches!(g.pending(), Decision::Allocate { .. }) || settled(g)
        });
        let Decision::Allocate { spec, .. } = g.pending() else {
            panic!("missing allocation")
        };
        assert_eq!(spec.targets, [Target::Player(B), Target::Object(beast)]);
        let sel = Selection {
            amounts: Some(vec![1, 2]),
            ..Default::default()
        };
        let Answer::Submit(alloc) = click(&g, &sel, "confirm-amount") else {
            panic!("allocation")
        };
        act(&mut g, alloc);
    }
    settle(&mut g);
    if s == 1000 {
        assert_eq!(g.player(B).life, 29);
        assert_eq!(g.obj(beast).damage, 2);
    } else if s == 1005 {
        assert_eq!(g.player(A).life, 30 - 2 * price as i32);
        assert!(!g.battlefield.contains(&beast));
    } else {
        simple(&mut g, s, "Pounce");
    }
}
fn shock(g: &mut Game, target: Target) {
    if g.pending().player() == Some(A) {
        act(g, Action::Pass);
    }
    let card = g.player(B).hand[0];
    g.submit(B, Action::cast(card, vec![target])).unwrap();
    settle(g);
}
fn settle(g: &mut Game) {
    for _ in 0..64 {
        if settled(g) {
            return;
        }
        idle(g);
    }
    panic!("unresolved {:?}", g.pending())
}
fn advance_to(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..120 {
        if stop(g) {
            return;
        }
        idle(g);
    }
    panic!("unreached {:?}", g.pending())
}
fn activate(g: &mut Game, id: ObjectId, mana: bool, target: Option<ObjectId>) {
    use practice::{Answer, Selection};
    let name = g.obj(id).card.name.clone();
    let key = |i: ObjectId| format!("card:{}", i.0 + 1);
    let menu = |sel: &Selection| practice::menu(g, sel, false).unwrap();
    let click = |sel: &Selection, key: &str| {
        menu(sel)
            .choices
            .into_iter()
            .find(|c| c.key == key)
            .unwrap_or_else(|| panic!("{name}: missing {key}"))
            .answer
    };
    let mut sel = Selection::default();
    let mut answer = click(&sel, &key(id));
    if let Answer::HandMenu(Some(source)) = answer {
        assert_eq!(source, id);
        sel.hand_menu = Some(source);
        assert!(matches!(click(&sel,"choice:0"),Answer::Submit(Action::Cast{card,..}) if card==id));
        answer = click(&sel, "choice:1");
    }
    if let Answer::Aim(source, alt) = answer {
        assert_eq!(source, id);
        sel = Selection {
            aiming: Some((source, alt)),
            ..Default::default()
        };
        assert!(!menu(&sel).choices.iter().any(|c| c.key == key(id)));
        answer = click(&sel, &key(target.expect("activation target")));
    }
    if let Answer::Pay(action) = answer {
        sel.payment = Some(action);
        let cost = if g.crew_need(id).is_some() {
            find(g, "Rumbling Baloth")
        } else {
            g.player(A).hand[0]
        };
        assert!(!menu(&sel).choices.iter().any(|c| c.key == "ok"));
        assert!(matches!(click(&sel,&key(cost)),Answer::Toggle(t) if t==cost));
        sel.cards.push(cost);
        answer = click(&sel, "ok");
    }
    if let Answer::PermanentMenu(Some(source)) = answer {
        assert_eq!(source, id);
        sel.permanent = Some(source);
        let mut colors = std::collections::BTreeSet::new();
        for choice in menu(&sel).choices {
            if let Answer::Submit(a @ Action::ActivateMana { source, .. }) = choice.answer {
                assert_eq!(source, id);
                let mut branch = g.clone();
                branch.submit(A, a).unwrap();
                colors.insert(branch.player(A).pool.counts());
            }
        }
        let expected = if name == "Ruby, Daring Tracker" {
            vec![3, 4]
        } else {
            vec![0, 1, 2, 3, 4]
        };
        assert_eq!(colors.len(), expected.len());
        for index in expected {
            let mut unit = [0; 6];
            unit[index] = 1;
            assert!(
                colors.contains(&unit),
                "{name} missing {unit:?}, got {colors:?}"
            );
        }
        answer = click(&sel, "choice:0");
    }
    let Answer::Submit(action) = answer else {
        panic!("unresolved menu for {name}")
    };
    match &action {
        Action::ActivateMana { source, .. } => assert!(mana && *source == id),
        Action::Activate {
            source, choices, ..
        } => {
            assert!(!mana && *source == id);
            if let Some(t) = target {
                assert_eq!(choices.targets, vec![vec![Target::Object(t)]]);
            }
            if g.crew_need(id).is_some() {
                assert_eq!(choices.tap, vec![find(g, "Rumbling Baloth")]);
            }
        }
        _ => panic!("{name} selected {action:?}"),
    }
    g.submit(A, action).unwrap();
    settle(g);
}
pub(super) fn simple(g: &mut Game, s: u64, n: &str) {
    let a = g.player(A);
    let b = g.player(B);
    match s {
        1000 => assert_eq!(30 - b.life + g.obj(find(g, "Rumbling Baloth")).damage, 3),
        1001 => {
            assert!(b
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == "Hissing Miasma"));
            assert!(b
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == "Revenge of Ravens"));
            find(g, "Runeclaw Bear");
        }
        // Only in-match behavior. The fixture flags draft text separately.
        1002 | 1010 => assert!(g.card_view(find(g, n)).keywords.contains(&Keyword::Flying)),
        1003 => {
            let id = find(g, n);
            advance_to(g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
                    && g.attack_candidates().contains(&id)
            });
            assert!(g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            let action = practice::bot(g, A);
            act(g, action);
            assert!(g.obj(id).tapped);
        }
        1005 => {
            assert_eq!(a.life, 30);
            assert!(b
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == "Rumbling Baloth"));
        }
        1007 | 1015 => {
            assert!(b
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == "Runeclaw Bear"));
            if s == 1007 {
                assert_eq!(b.life, 26)
            }
            if s == 1015 {
                assert_eq!(g.obj(find(g, "Rumbling Baloth")).damage, 2)
            }
        }
        1009 => {
            let id = find(g, n);
            assert!(g.card_view(id).keywords.contains(&Keyword::FirstStrike));
            advance_to(g, |g| g.active == B);
            assert!(!g.card_view(id).keywords.contains(&Keyword::FirstStrike));
        }
        1011 => {
            assert_eq!(pt(g, find(g, "Storm Crow")), (2, 1));
            assert_eq!(a.hand.len(), 1);
        }
        1012 | 1019 => {
            assert_eq!(a.life, 30);
            assert!(b.graveyard.iter().any(|&i| g.obj(i).card.name == "Shock"));
        }
        1014 => {
            assert_eq!(b.life, 28);
            assert!(b.graveyard.iter().any(|&i| g.obj(i).card.name == "Island"));
        }
        1017 => {
            assert_eq!((a.library.len(), a.hand.len()), (16, 2));
            assert_eq!(
                a.graveyard
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == "Island")
                    .count(),
                2
            );
        }
        _ => unreachable!(),
    }
}

pub(super) fn check(mut g: Game, r: &Value) {
    let n = r["name"].as_str().unwrap();
    let s = r["seq"].as_u64().unwrap();
    let src = g.player(A).hand[0];
    assert_eq!(g.obj(src).card.name, n);

    if matches!(s, 1000 | 1005 | 1015) {
        for price in 0..=if s == 1005 { 2 } else { 0 } {
            menu_spell(g.clone(), s, src, price);
        }
    }
    if s == 1005 {
        advance_to(&mut g, |g| {
            g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        let beast = find(&g, "Rumbling Baloth");
        act(
            &mut g,
            Action::DeclareAttackers {
                attackers: vec![(beast, Target::Player(A))],
            },
        );
        act(&mut g, Action::Pass);
    }
    if matches!(s, 1012 | 1019) {
        act(&mut g, Action::Pass);
        let shock = g.player(B).hand[0];
        act(&mut g, Action::cast(shock, vec![Target::Player(A)]));
        act(&mut g, Action::Pass);
    }
    if s == 1495 {
        let mut other = g.clone();
        let t = find(&other, "Storm Crow");
        activate(&mut other, src, false, Some(t));
        assert_eq!(other.obj(t).damage, 1);
        assert!(other.player(A).hand.is_empty());
        assert!(other
            .player(A)
            .graveyard
            .iter()
            .any(|&i| other.obj(i).moved_from == Some(src)));
        assert_eq!(
            other
                .battlefield
                .iter()
                .filter(|&&i| other.obj(i).tapped)
                .count(),
            3
        );
    }
    let cast = practice::bot(&g, A);
    assert!(
        matches!(&cast,Action::Cast{card,..} if *card==src),
        "{cast:?}"
    );
    act(&mut g, cast);
    for _ in 0..50 {
        if settled(&g) {
            break;
        }
        idle(&mut g);
    }
    assert!(settled(&g));
    if s < 1020 {
        return simple(&mut g, s, n);
    }
    let id = find(&g, n);
    let spell = g.obj(id).moved_from.expect("permanent came from stack");
    assert_eq!(g.obj(spell).moved_from, Some(src));
    assert_eq!(g.obj(id).controller, A);
    match s {
        1445 => assert_eq!(pt(&g, id), (5, 5)),
        1493 => assert_eq!(pt(&g, id), (3, 4)),
        1489 => {
            assert!(g
                .card_view(find(&g, "Storm Crow"))
                .keywords
                .contains(&Keyword::Haste));
            assert!(!g.card_view(id).keywords.contains(&Keyword::Haste));
        }
        1454 => assert!(!g
            .legal_actions(A)
            .iter()
            .any(|a| matches!(a,Action::ActivateMana{source,..} if *source==id))),
        _ => (),
    }
    let other = if matches!(s, 1460 | 1476 | 1477) {
        Some(find(&g, "Storm Crow"))
    } else {
        None
    };
    let indirect_attack = matches!(s, 1437 | 1454 | 1472 | 1474 | 1492 | 1495);
    if matches!(s, 1434 | 1481 | 1435) {
        advance_to(&mut g, |g| {
            g.active == A && g.step == Step::Main1 && g.player(A).library.len() == 19
        });
        if s == 1435 {
            assert!(!g.card_view(id).keywords.contains(&Keyword::Flying));
        } else {
            assert!(!g.is_creature(id));
        }
        activate(&mut g, id, false, None);
        if s == 1435 {
            assert!(g.card_view(id).keywords.contains(&Keyword::Flying))
        } else {
            assert!(g.obj(find(&g, "Rumbling Baloth")).tapped);
            assert!(g.is_creature(id));
            assert_eq!(pt(&g, id), if s == 1434 { (3, 2) } else { (4, 4) });
        }
    }
    if matches!(s, 1498 | 1502) {
        assert_eq!(
            g.obj(id)
                .counters
                .get(&mtg_engine::card::CounterKind::Named("SHIELD".into())),
            Some(&1)
        );
    }
    if s == 1449 {
        let mut alt = g.clone();
        advance_to(&mut alt, |g| {
            g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        let wizard = find(&alt, "Fugitive Wizard");
        act(
            &mut alt,
            Action::DeclareAttackers {
                attackers: vec![(wizard, Target::Player(A))],
            },
        );
        advance_to(&mut alt, |g| {
            matches!(g.pending(), Decision::DeclareBlockers { .. })
        });
        act(
            &mut alt,
            Action::DeclareBlockers {
                blocks: vec![(id, wizard)],
            },
        );
        settle(&mut alt);
        assert_eq!(alt.player(A).graveyard.len(), 3);
    }
    if s == 1474 {
        let mut alt = g.clone();
        shock(&mut alt, Target::Player(A));
        assert_eq!(alt.player(A).exile.len(), 1);
        advance_to(&mut alt, |g| g.active == B);
        assert_ne!(find(&alt, n), id);
    }
    if matches!(s, 1452 | 1478 | 1480 | 1485 | 1486) {
        let mut alt = g.clone();
        if s != 1485 {
            advance_to(&mut alt, |g| {
                g.active == A && g.step == Step::Main1 && g.player(A).library.len() == 19
            });
        }
        match s {
            1452 | 1478 => {
                let discard = alt.player(A).hand[0];
                assert!(
                    !alt.obj(id).tapped && !alt.card_view(id).keywords.contains(&Keyword::Hexproof)
                );
                activate(&mut alt, id, false, None);
                assert!(alt.player(A).hand.is_empty());
                assert!(alt
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&i| alt.obj(i).moved_from == Some(discard)));
                assert!(
                    alt.obj(id).tapped && alt.card_view(id).keywords.contains(&Keyword::Hexproof)
                );
                advance_to(&mut alt, |g| g.active == B);
                assert!(!alt.card_view(id).keywords.contains(&Keyword::Hexproof));
            }
            1480 | 1485 => {
                activate(&mut alt, id, true, None);
                assert!(alt.obj(id).tapped);
                assert_eq!(alt.player(A).pool.units().len(), 1);
                if s == 1480 {
                    assert_eq!(alt.player(A).pool.counts(), [0, 0, 0, 0, 1, 0]);
                }
            }
            1486 => {
                let t = find(&alt, "Storm Crow");
                activate(&mut alt, id, false, Some(t));
                assert!(!alt.battlefield.contains(&id));
                assert!(alt.card_view(t).keywords.contains(&Keyword::Indestructible));
                advance_to(&mut alt, |g| g.active == B);
                assert!(!alt.card_view(t).keywords.contains(&Keyword::Indestructible));
            }
            _ => unreachable!(),
        }
    }

    let check = |g: &Game, k: usize| {
        let a = g.player(A);
        let crow = || pt(g, find(g, "Storm Crow"));
        match s {
            1038 => {
                assert_eq!(a.life, 30 + 2 * k as i32);
                assert_eq!(crow(), (1 + k as i32, 2 + k as i32));
                assert_eq!(
                    pt(g, find(g, "Rumbling Baloth")),
                    (4 + k as i32, 4 + k as i32)
                );
            }
            1277 => assert_eq!(crow(), (1 + 2 * k as i32, 2 + 2 * k as i32)),
            1219 => {
                // One creature in the initial graveyard. Milling lands does not count.
                assert_eq!(pt(g, id), (3, 3));
                assert_eq!(a.graveyard.len(), 2 + k * 2);
                assert_eq!(
                    a.graveyard
                        .iter()
                        .filter(|&&i| g.obj(i).card.name == "Island")
                        .count(),
                    2 * k
                );
            }
            1108 | 1328 => {
                assert_eq!(a.graveyard.len(), 2 + k);
                assert_eq!(a.library.len(), 20 - k - (k - 1));
                assert_eq!(a.hand.len(), k - 1);
                if s == 1328 {
                    assert_eq!(pt(g, id), (2, 3));
                }
            }
            1290 | 1292 => {
                let count = if s == 1290 { k } else { 2 * k };
                assert_eq!(
                    g.battlefield.len(),
                    r["cost"].as_u64().unwrap() as usize + 3 + count
                );
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).card.name == "Island" && g.obj(i).tapped)
                        .count(),
                    count / k
                );
            }
            1380 => {
                assert_eq!(a.graveyard.len(), 2 - k);
                assert_eq!(g.battlefield.len(), 9 + k);
            }
            _ => (),
        }
    };
    check(&g, 1);
    let defender = matches!(s, 1466 | 1469 | 1483);
    let attacker = if defender { B } else { A };
    for _ in 0..120 {
        if g.active == attacker
            && matches!(g.pending(), Decision::DeclareAttackers { .. })
            && (defender || indirect_attack || g.attack_candidates().contains(&id))
        {
            break;
        }
        idle(&mut g);
    }
    if matches!(s, 1465 | 1455) {
        assert_eq!(g.player(A).library.len(), 20);
    }
    if s == 1467 {
        assert!(g
            .clone()
            .submit(A, Action::DeclareAttackers { attackers: vec![] })
            .is_err());
    }
    if matches!(s, 1457 | 1494) {
        let mut small = g.clone();
        let crow = find(&g, "Storm Crow");
        act(
            &mut small,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(B)), (crow, Target::Player(B))],
            },
        );
        assert!(small.stack.is_empty());
        assert_eq!(pt(&small, id), (2, 2));
    }
    let atk = if s == 1486 {
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        }
    } else {
        practice::bot(&g, attacker)
    };
    let total = match s {
        1380 => 4,
        1435 | 1442 | 1443 | 1448 | 1460 | 1464 | 1476 | 1477 | 1485 | 1489 | 1496 | 1502 => 2,
        1434..=1436
        | 1438
        | 1446
        | 1447
        | 1452
        | 1454
        | 1468
        | 1472
        | 1474
        | 1478
        | 1480
        | 1481
        | 1486
        | 1490..=1492
        | 1495
        | 1498 => 1,
        1437 | 1455 | 1456 => 1,
        1439 | 1277 => 2,
        _ => 3,
    };
    assert!(
        matches!(&atk,Action::DeclareAttackers{attackers} if attackers.len()==total&&attackers.iter().all(|(_,t)|*t==Target::Player(if defender{A}else{B}))&&(defender||indirect_attack||attackers.iter().any(|(i,_)|*i==id))),
        "{atk:?}"
    );
    let before = g.player(A).library.len();
    let hand = g.player(A).hand.len();
    act(&mut g, atk);
    assert!(!settled(&g), "no trigger");
    let count = match s {
        1465 | 1466 | 1469 | 1483 => 3,
        1501 => 2,
        _ => 1,
    };
    if count == 1 && matches!(s, 1461 | 1455) {
        assert_eq!(g.stack.len(), 1);
    }
    if count > 1 {
        let m = practice::menu(&g, &Default::default(), false).unwrap();
        let options = m.choices.iter().map(|c| c.key.clone()).collect::<Vec<_>>();
        let mut expected = (1..=count)
            .map(|i| format!("order:{i}"))
            .collect::<Vec<_>>();
        expected.push("submit-order".into());
        assert_eq!(options, expected);
        assert_eq!(g.pending().player(), Some(A));
        let order = practice::bot(&g, A);
        act(&mut g, order);
        assert_eq!(g.stack.len(), count);
        assert!(g.stack.iter().all(|item| item.source == id));
    }
    let mut arrange = false;
    let mut changes = vec![];
    for _ in 0..64 {
        if settled(&g) {
            break;
        }
        arrange |= s == 1478 && format!("{:?}", g.pending()).contains("Arrange");
        if matches!(s, 1436 | 1446) {
            if let Decision::PickCards {
                options,
                min: 0,
                max: 1,
                ..
            } = g.pending()
            {
                let chosen = options[0];
                act(
                    &mut g,
                    Action::PickCards {
                        cards: vec![chosen],
                    },
                );
                continue;
            }
        }
        if let Decision::PickTargets { options, .. } = g.pending() {
            let x = match s {
                1435 => Some(g.player(B).graveyard[0]),
                1442 | 1447 | 1490 | 1492 => Some(find(&g, "Runeclaw Bear")),
                1476 | 1477 => other,
                1502 => Some(find(&g, "Rumbling Baloth")),
                _ => None,
            };
            if let Some(t) = x {
                let target = Target::Object(t);
                assert!(options.contains(&target));
                act(
                    &mut g,
                    Action::PickTargets {
                        targets: vec![target],
                    },
                );
                continue;
            }
        }
        let old = life(&g);
        idle(&mut g);
        if life(&g) != old {
            changes.push(life(&g));
        }
    }
    assert!(settled(&g));
    check(&g, 2);
    let c = || find(&g, "Storm Crow");
    let b = || find(&g, "Rumbling Baloth");
    let a = g.player(A);
    match s {
        1038 | 1277 | 1219 | 1108 | 1328 | 1290 | 1292 | 1380 => (),
        1465 => assert_eq!(changes, [(30, 29), (30, 28), (30, 27)]),
        1466 => assert_eq!(changes, [(30, 29), (30, 28), (30, 27)]),
        1483 => assert_eq!(changes, [(31, 29), (32, 28), (33, 27)]),
        1469 | 1501 => {
            assert_eq!(a.library.len(), before - count);
            assert_eq!(a.hand.len(), hand + count);
        }
        1461 => assert_eq!(changes, [(30, 27)]),
        1455 => {
            assert_eq!(changes, [(30, 28)]);
            assert!(!g.obj(id).tapped);
        }
        1286 => assert_eq!(pt(&g, id), (2, 2)),
        1494 => assert_eq!(pt(&g, id), (7, 7)),
        1457 => assert_eq!(pt(&g, id), (3, 3)),
        1437 => assert_eq!(pt(&g, c()), (2, 3)),
        1439 => {
            assert_eq!(pt(&g, c()), (5, 6));
            assert!(g.card_view(c()).keywords.contains(&Keyword::Trample));
        }
        1440 | 1470 => {
            assert_eq!(a.library.len(), before - 1);
            assert_eq!(a.hand.len(), hand);
            assert_eq!(a.graveyard.len(), 3);
            if s == 1470 {
                assert_eq!(life(&g), (31, 29));
            } else {
                assert_eq!(pt(&g, id), (1, 2));
            }
        }
        1444 | 1487 => {
            find(
                &g,
                if s == 1444 {
                    "Fugitive Wizard"
                } else {
                    "Hissing Miasma"
                },
            );
        }
        1445 => {
            assert_eq!(a.library.len(), before - 1);
            assert_eq!(a.hand.len(), hand);
            find(&g, "Island");
            assert_eq!(pt(&g, id), (6, 6));
        }
        1449 => assert_eq!(a.graveyard.len(), 3),
        1450 => {
            assert_eq!(pt(&g, c()), (5, 6));
            assert_eq!(pt(&g, b()), (8, 8));
        }
        1409 | 1451 => {
            let p = g.player(if s == 1409 { A } else { B });
            assert_eq!(p.exile.len(), 1);
            assert_eq!(
                g.obj(p.exile[0]).card.name,
                if s == 1409 {
                    "Fugitive Wizard"
                } else {
                    "Storm Crow"
                }
            );
        }
        1456 => assert_eq!(pt(&g, find(&g, "Runeclaw Bear")), (0, 2)),
        1459 => {
            assert_eq!(pt(&g, c()), (2, 2));
            assert_eq!(pt(&g, b()), (5, 4));
        }
        1467 => {
            assert_eq!(pt(&g, c()), (2, 3));
            assert_eq!(pt(&g, b()), (5, 5));
            assert_eq!(pt(&g, id), (4, 4));
        }
        1479 => {
            for x in [id, c(), b()] {
                assert!(g.card_view(x).keywords.contains(&Keyword::Menace));
            }
        }
        1471 | 1488 | 1493 => {
            let typ = match s {
                1471 => "Goblin",
                1488 => "Soldier",
                _ => "Ally",
            };
            let tokens = g
                .battlefield
                .iter()
                .filter(|&&i| g.obj(i).card.name.contains(typ))
                .collect::<Vec<_>>();
            assert_eq!(tokens.len(), if s == 1471 { 2 } else { 1 });
            for &x in tokens {
                assert_eq!(pt(&g, x), (1, 1));
                assert_eq!(g.obj(x).tapped, s != 1471);
            }
            if s == 1471 {
                assert_eq!(pt(&g, id), (2, 3));
            } else {
                if s == 1493 {
                    assert_eq!(pt(&g, id), (4, 4));
                }
                for _ in 0..50 {
                    if g.step == Step::Main2 {
                        break;
                    }
                    idle(&mut g)
                }
                assert_eq!(g.step, Step::Main2);
                assert_eq!(life(&g), (30, if s == 1493 { 20 } else { 23 }));
            }
        }
        1441 => {
            assert_eq!(pt(&g, id), (6, 4));
            for _ in 0..50 {
                if g.active == B {
                    break;
                }
                idle(&mut g)
            }
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == n));
        }
        1434 | 1436 | 1446 => {
            assert_eq!(a.hand.len(), hand);
            assert_eq!(a.library.len(), before - 1);
            assert_eq!(a.graveyard.len(), 3);
            if s == 1446 {
                assert!(pt(&g, id) == (3, 2) || before == 20);
            }
        }
        1435 => assert_eq!(g.player(B).exile.len(), 1),
        1438 => {
            assert_eq!(a.hand.len(), hand + 1);
            assert_eq!(a.library.len(), before - 1);
            assert!(a.hand.iter().all(|&x| g.obj(x).card.name == "Bone Saw"));
        }
        1442 | 1447 | 1468 | 1492 => {
            assert!(g.obj(find(&g, "Runeclaw Bear")).tapped);
            if s == 1492 {
                assert_eq!(pt(&g, c()), (2, 3));
            }
        }
        1443 => assert_eq!(pt(&g, id), (5, 5)),
        1448 => {
            assert_eq!(pt(&g, id), (3, 3));
            assert_eq!(pt(&g, c()), (4, 5));
        }
        1452 => {
            assert_eq!(a.hand.len(), hand + 1);
            assert_eq!(a.library.len(), before - 1);
            assert_eq!(pt(&g, id), (5, 5));
        }
        1454 => {
            assert_eq!(g.obj(id).counters.values().copied().sum::<i32>(), 1);
            activate(&mut g, id, true, None);
            assert_eq!(g.player(A).pool.units().len(), 1);
            assert_eq!(g.obj(id).counters.values().copied().sum::<i32>(), 0);
        }
        1460 | 1476 | 1477 => {
            assert!(!g.battlefield.contains(&other.unwrap()));
            if s != 1477 {
                assert!(a.exile.iter().any(|&x| g.obj(x).card.name == "Storm Crow"));
                advance_to(&mut g, |g| g.active == B);
            }
            assert_ne!(find(&g, "Storm Crow"), other.unwrap());
            if s == 1476 {
                assert_eq!(pt(&g, id), (3, 3));
            }
        }
        1464 => {
            let p = pt(&g, id).0;
            assert!(p == 3 || before == 20);
            assert_eq!(pt(&g, c()), (1 + p, 2));
        }
        1472 => {
            let goblin = *g
                .battlefield
                .iter()
                .find(|&&i| g.obj(i).card.name.contains("Goblin"))
                .unwrap();
            assert!(g.obj(goblin).tapped);
            assert_eq!(pt(&g, goblin), (1, 1));
            let crow = c();
            activate(&mut g, id, false, None);
            assert!(!g.battlefield.contains(&id));
            assert_eq!(pt(&g, goblin), (1, 4));
            assert_eq!(pt(&g, crow), (1, 5));
            advance_to(&mut g, |g| g.active == B);
            assert_eq!(pt(&g, goblin), (1, 1));
            assert_eq!(pt(&g, crow), (1, 2));
        }
        1474 => {
            assert!(!g.battlefield.contains(&id));
            assert_eq!(a.exile.len(), 1);
            advance_to(&mut g, |g| g.active == B);
            assert_ne!(find(&g, n), id);
        }
        1478 => {
            assert!(arrange);
            assert_eq!(a.library.len(), before);
        }
        1480 => assert_eq!(a.pool.counts(), [0, 0, 0, 2, 0, 0]),
        1481 => {
            assert_eq!(a.library.len(), before - 1);
            assert!(g.obj(find(&g, "Island")).tapped);
        }
        1485 => assert_eq!(pt(&g, id), (3, 4)),
        1486 => assert!(g.card_view(id).keywords.contains(&Keyword::Lifelink)),
        1489 => {
            assert_eq!(a.hand.len(), total);
            assert_eq!(a.graveyard.len(), 2 + hand);
            assert_eq!(a.library.len(), before - total);
        }
        1490 => {
            advance_to(&mut g, |g| {
                g.step == Step::Main2 || matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            if g.step != Step::Main2 {
                let target = find(&g, "Runeclaw Bear");
                assert!(g
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(target, id)]
                        }
                    )
                    .is_err());
            }
        }
        1491 => {
            assert!(g.card_view(id).keywords.contains(&Keyword::DoubleStrike));
            advance_to(&mut g, |g| g.step == Step::Main2);
            assert_eq!(life(&g), (30, 24));
            find(&g, "Runeclaw Bear");
            find(&g, "Fugitive Wizard");
        }
        1495 => assert_eq!(pt(&g, c()), (2, 3)),
        1496 => assert!(!g.obj(id).tapped || !g.obj(c()).tapped),
        1498 => assert_eq!(pt(&g, id), (4, 4)),
        1502 => assert!(g.card_view(b()).keywords.contains(&Keyword::Flying)),
        _ => panic!("missing assertion"),
    }
    if matches!(s, 1434 | 1435 | 1481) {
        advance_to(&mut g, |g| g.active == B);
        if s == 1435 {
            assert!(!g.card_view(id).keywords.contains(&Keyword::Flying));
        } else {
            assert!(!g.is_creature(id));
        }
    }
    if s == 1108 {
        // Three additional attacks, each drawing and discarding exactly one.
        // Keep only the Scavenger attacking to avoid lethal before threshold.
        for cards in 4..=7 {
            assert_eq!(g.player(A).graveyard.len(), cards);
            assert_eq!(pt(&g, id), if cards == 7 { (3, 3) } else { (2, 2) });
            assert_eq!(
                g.card_view(id).keywords.contains(&Keyword::Deathtouch),
                cards == 7
            );
            if cards == 7 {
                break;
            }
            advance_to(&mut g, |g| {
                g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            );
            settle(&mut g);
        }
    }
    if s == 1286 {
        advance_to(&mut g, |g| {
            matches!(g.pending(), Decision::DeclareBlockers { .. })
        });
        let wizard = find(&g, "Fugitive Wizard");
        act(
            &mut g,
            Action::DeclareBlockers {
                blocks: vec![(wizard, id)],
            },
        );
        advance_to(&mut g, |g| g.step == Step::Main2);
        assert_eq!(pt(&g, id), (3, 3));
        assert!(g
            .player(B)
            .graveyard
            .iter()
            .any(|&x| g.obj(x).card.name == "Fugitive Wizard"));
    }
    if matches!(s, 1409 | 1479) {
        for _ in 0..if s == 1409 { 3 } else { 1 } {
            shock(&mut g, Target::Object(id));
        }
        assert!(!g.battlefield.contains(&id));
        if s == 1409 {
            assert!(g.player(A).exile.is_empty());
            find(&g, "Fugitive Wizard");
        } else {
            assert_eq!(pt(&g, find(&g, n)), (2, 2));
        }
    }
}
