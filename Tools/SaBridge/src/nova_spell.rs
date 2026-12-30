//! Real spell casts with independently checked AI and client choices.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const FLY: &str = "Wind Drake";
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..250 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn settled(s: &Game) -> bool {
    s.stack.is_empty()
        && s.cast_window().is_none()
        && matches!(s.pending(), Decision::Priority { .. })
}
fn settle(g: &mut Game) {
    until(g, settled)
}
fn next(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |s| {
        s.turn > g.turn && s.step == Step::Main1 && settled(s)
    });
    h
}

pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];

    let mut ai = practice::bot(&g, A);
    if i(r) == 9657 && matches!(ai,Action::Cast{card,..} if card!=id) {
        submit(&mut g, ai);
        settle(&mut g);
        ai = practice::bot(&g, A);
    }
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..160 {
        if settled(&g) {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI stalled {:?}", g.pending());
}

fn i(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
}

const ZOM: &str = "Walking Corpse";
const MULTI: &str = "Tidehollow Strix";
fn foe_land(g: &Game) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Mountain")
        .unwrap()
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    let k = i(r);
    match k {
        9314 | 9336 | 9399 | 9442 | 9485 | 9493 | 9563 | 9305 | 9416 | 9427 | 9428 | 9469
        | 9488 | 9647 => {
            let id = find(
                g,
                match k {
                    9314 => ROCK,
                    9563 => FLY,
                    9336 | 9399 | 9442 | 9485 | 9493 => BEAR,
                    _ => FOE,
                },
            );
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        }
        9301 | 9417 | 9580 => {
            let id = find(g, BEAR);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
            if k == 9580 {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                    .counters
                    .insert(CounterKind::Named("STUN".into()), 1);
            }
        }
        9331 | 9369 | 9377 | 9461 | 9501 => {
            let n = match k {
                9331 => "Divination",
                9369 => "Shock",
                9461 => MULTI,
                _ => BEAR,
            };
            let mut db = practice::catalog_db(&[]);
            g.create_card(A, db.get(n).unwrap(), mtg_engine::Zone::Sideboard);
        }
        _ => (),
    }
    g.refresh();
    match k {
        9294 | 9307 | 9310 | 9332 | 9342 | 9388 | 9389 | 9410 | 9498 | 9511 | 9579 | 9589
        | 9694 => {
            let mine = g.active == A;
            let attacker = find(g, if mine { BEAR } else { FOE });
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(if mine { B } else { A }))],
                },
            );
            if matches!(k, 9579 | 9589) {
                until(g, |s| s.step == Step::Main2 && settled(s))
            }
            until(g, |s| settled(s) && s.pending().player() == Some(A));
        }
        9463 | 9538 => until(g, |s| s.step == Step::BeginCombat && settled(s)),
        9298 | 9376 | 9510 | 9577 | 9578 | 9435 | 9470 | 9475 | 9653 | 9303 | 9306 | 9334
        | 9346 | 9353 | 9360 | 9366 | 9387 | 9393 | 9423 | 9441 | 9443 | 9445 | 9446 | 9449
        | 9452 | 9472 | 9489 | 9502 | 9503 | 9504 | 9517 | 9530 | 9535 | 9541 | 9602 | 9604
        | 9631 | 9655 | 9710 => {
            let id = g.player(B).hand[0];
            let tg = if matches!(k, 9303 | 9298 | 9376 | 9510 | 9577 | 9578) {
                vec![Target::Object(find(g, BEAR))]
            } else if g.obj(id).card.name == ROCK {
                vec![]
            } else {
                vec![Target::Player(A)]
            };
            submit(g, Action::cast(id, tg));
            until(g, |s| {
                s.pending().player() == Some(A) && !s.stack.is_empty()
            });
        }
        9318 | 9358 | 9395 | 9424 | 9450 | 9611 | 9622 | 9676 => {
            let tg = match k {
                9395 => vec![],
                9622 => vec![Target::Player(B)],
                _ => vec![Target::Object(find(g, BEAR))],
            };
            submit(g, Action::cast(g.player(A).hand[1], tg));
            if k != 9395 {
                settle(g)
            }
        }
        9615 => {
            let act = g
                .legal_actions_of_card(A, g.player(A).hand[1])
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(g, act);
            settle(g)
        }
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let source = g.player(A).hand[0];
    match i(r) {
        9456 | 9544 => {
            submit(&mut g, Action::cast(source, vec![]));
            until(&mut g, |s| {
                matches!(s.pending(), Decision::PickCards { .. })
            });
            let Decision::PickCards {
                min, max, options, ..
            } = g.pending()
            else {
                unreachable!()
            };
            let petals = i(r) == 9544;
            assert_eq!(
                (min, max, options.len()),
                if petals { (0, 3, 3) } else { (0, 5, 5) }
            );
            let mut declined = g.clone();
            submit(&mut declined, Action::PickCards { cards: vec![] });
            settle(&mut declined);
            let p = declined.player(A);
            if petals {
                assert_eq!((p.hand.len(), p.library.len()), (3, 17));
                for n in ["Storm Crow", BEAR, FLY] {
                    assert_eq!(count(&declined, &p.hand, n), 1);
                }
                assert_eq!(count(&declined, &p.graveyard, name(r)), 1);
                for k in [1, 2] {
                    assert!(g
                        .clone()
                        .submit(
                            A,
                            Action::PickCards {
                                cards: options[..k].to_vec()
                            }
                        )
                        .is_err());
                }
            } else {
                assert_eq!((p.hand.len(), p.library.len(), p.exile.len()), (5, 15, 1));
                assert_eq!(declined.battlefield.len(), g.battlefield.len());
                let before = g.battlefield.len();
                submit(&mut g, Action::PickCards { cards: options });
                settle(&mut g);
                assert_eq!(g.battlefield.len(), before + 5);
                assert!(g.player(A).hand.is_empty());
                assert_eq!(count(&g, &g.player(A).exile, name(r)), 1);
            }
        }
        9296 | 9509 | 9572 | 9586 | 9636 => {
            let ability = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .expect("cycling");
            submit(&mut g, ability);
            settle(&mut g);
            assert_eq!(
                (
                    count(&g, &g.player(A).hand, "Storm Crow"),
                    count(&g, &g.player(A).graveyard, name(r))
                ),
                (1, 1)
            );
        }
        9330 => {
            let cast = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.modes==[1]))
                .unwrap();
            submit(&mut g, cast);
            settle(&mut g);
            let devils: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).token)
                .collect();
            assert_eq!(devils.len(), 3);
            for id in devils {
                assert_eq!(g.obj(id).controller, A);
                assert!(g.characteristics(id).types.has_subtype("Devil"));
                assert_eq!(stats(&g, id), (1, 1));
                assert!(kw(&g, id, Keyword::Haste));
            }
        }
        9500 => {
            submit(&mut g, Action::cast(source, vec![]));
            until(&mut g, |s| {
                matches!(
                    s.pending(),
                    Decision::PickOptions {
                        purpose: mtg_engine::decision::Purpose::Optional,
                        ..
                    }
                )
            });
            let token = find(&g, "Lander Token");
            assert!(g.obj(token).token && g.obj(token).controller == A);
            submit(&mut g, Action::yes(false));
            settle(&mut g);
            assert!(g.battlefield.contains(&token));
            assert_eq!(g.obj(find(&g, FOE)).damage, 0);
        }
        9656 => {
            let mut db = practice::catalog_db(&[]);
            let shock = g.create_card(A, db.get("Shock").unwrap(), mtg_engine::Zone::Hand);
            until(&mut g, |s| s.step == Step::BeginCombat && settled(s));
            let target = find(&g, FOE);
            let cast = Action::cast(source, vec![Target::Object(target)]);
            assert!(g.check_action(A, &cast).is_err());
            submit(&mut g, Action::cast(shock, vec![Target::Player(B)]));
            settle(&mut g);
            submit(&mut g, cast);
            settle(&mut g);
            assert_eq!(g.obj(target).controller, A);
        }
        9309 => {
            // No playable battle is required in a registered deck. Check the positive
            // search with a typed fixture as well as the ordinary empty search.
            let mut db =
                practice::catalog_db(&["Name:Test Battle\nManaCost:1 U\nTypes:Battle\nDefense:4"]);
            let mut fixture = r["fixture"].clone();
            fixture["players"][0]["library"] = json!(["Test Battle", "Forest"]);
            let mut copy =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap())
                    .unwrap();
            let mut cast = Action::cast(copy.player(A).hand[0], vec![]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.x = 1
            }
            submit(&mut copy, cast);
            until(&mut copy, |s| {
                matches!(s.pending(), Decision::PickCards { .. })
            });
            let Decision::PickCards { options, .. } = copy.pending() else {
                unreachable!()
            };
            assert_eq!(options.len(), 1);
            submit(&mut copy, Action::PickCards { cards: options });
            settle(&mut copy);
            assert_eq!(count(&copy, &copy.battlefield, "Test Battle"), 1);
        }
        _ => (),
    }
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let k = i(r);
    let pos = |key: &str| m.choices.iter().position(|c| c.key == key);
    if k == 9544 && m.kind == "OrderCards" {
        let n = s.cards.len();
        assert_eq!(pos("draw-three").is_some(), n == 0);
        assert_eq!(pos("confirm-cards").is_some(), n == 3);
        assert_eq!(
            m.choices
                .iter()
                .filter(|c| matches!(c.answer, Answer::Toggle(_)))
                .count(),
            3
        );
        if n == 3 {
            return pos("confirm-cards");
        }
        let card = [BEAR, FLY, "Storm Crow"][n];
        return m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Toggle(id) if g.obj(id).card.name==card));
    }
    if k == 9580 && pos("choice:1").is_some() {
        if let Some(j) = m.choices.iter().position(|c| c.label == "+1/+1 指示物") {
            assert!(m.choices.iter().any(|c| c.label == "晕眩 指示物"));
            return Some(j);
        }
        // Each remaining kind gets a separate quantity question. Remove the
        // +1/+1 counter, then decline to remove the stun counter.
        if matches!(g.pending(), Decision::PickNumber { .. })
            && g.obj(find(g, BEAR))
                .counters
                .get(&CounterKind::P1P1)
                .copied()
                .unwrap_or(0)
                == 0
        {
            return pos("choice:0");
        }
        return pos("choice:1");
    }
    if s.hand_menu.is_some() {
        return pos("choice:0");
    }
    let group = s
        .cast_path
        .as_ref()
        .map_or(usize::from(s.first_target.is_some()), |p| p.groups.len());
    let size = match k {
        9328 | 9368 | 9456 | 9491 | 9568 | 9652 | 9697 | 9701 | 9716 => 2,
        9345 | 9700 => 3,
        _ => 1,
    };
    if let Some(p) = &s.cast_path {
        if p.modes.is_none() {
            let mode: &[usize] = match k {
                9333 => &[2],
                9339 | 9356 | 9357 | 9457 | 9490 | 9626 | 9650 | 9684 => &[1],
                9532 | 9553 => &[0, 1],
                _ => &[0],
            };
            if let Some(j) = m.choices.iter().position(
                |c| matches!(&c.answer,Answer::CastPath(v) if v.modes.as_deref()==Some(mode)),
            ) {
                return Some(j);
            }
        }
        if m.kind == "InputSelectTargets" && p.current.len() >= size && pos("ok").is_some() {
            return pos("ok");
        }
    }
    if m.message == "选择 X 的数值" || m.choices.iter().any(|c| c.label.starts_with("X =")) {
        let x = match k {
            9292 | 9374 | 9391 | 9565 | 9573 | 9595 | 9616 | 9681 | 9694 | 9708 => 1,
            _ => 2,
        };
        if let Some(j) = pos(&format!("choice:{x}")) {
            return Some(j);
        }
    }
    if k == 9453 && pos("choice:3").is_some() {
        return pos("choice:3");
    }
    if let Some(j) = m.choices.iter().position(|c| c.key.starts_with("stack:")) {
        return Some(j);
    }
    if matches!(k, 9338 | 9435 | 9470 | 9475 | 9653) {
        if let Some(j) = pos("player:1") {
            return Some(j);
        }
    } else if !matches!(k, 9298 | 9376 | 9510 | 9577 | 9578 | 9658) {
        if let Some(j) = pos("player:2") {
            return Some(j);
        }
    }
    let t = match k {
        9518 if g.player(A).hand.is_empty() => "Storm Crow",
        9518 => BEAR,
        9348 => FLY,
        9608 if s.payment.is_none() => FLY,
        9608 => BEAR,
        9606 | 9623 if group > 0 => FLY,
        9684 => BEAR,
        9315 | 9547 | 9606 | 9623 | 9689 | 9715 if group > 0 => FOE,
        9319 | 9359 | 9362 | 9365 | 9374 | 9402 | 9408 | 9413 | 9431 | 9455 | 9464 | 9476
        | 9483 | 9505 | 9532 | 9543 | 9553 | 9557 | 9560 | 9561 | 9564 | 9571 | 9573 | 9575
        | 9586 | 9591 | 9592 | 9593 | 9594 | 9595 | 9596 | 9597 | 9616 | 9628 | 9640 | 9678
        | 9686 | 9708 | 9715 => BEAR,
        9298 | 9307 | 9308 | 9310 | 9315 | 9322 | 9364 | 9370 | 9376 | 9400 | 9417 | 9419
        | 9420 | 9448 | 9466 | 9482 | 9485 | 9495 | 9510 | 9514 | 9539 | 9547 | 9577 | 9578
        | 9580 | 9606 | 9607 | 9613 | 9617 | 9620 | 9623 | 9636 | 9646 | 9654 | 9689 | 9690 => BEAR,
        9337 => ZOM,
        9326 | 9339 | 9340 | 9404 | 9438 | 9478 | 9519 | 9525 | 9537 | 9559 | 9572 | 9649 => ROCK,
        9497 | 9600 => "Glorious Anthem",
        9672 => "Shock",
        _ => FOE,
    };
    if !s.cards.is_empty()
        || !s.new_targets.is_empty()
        || m.choices
            .iter()
            .any(|c| matches!(c.answer, Answer::Toggle(_) | Answer::PickNewTarget(_)))
    {
        if s.cards.len() + s.new_targets.len() >= size {
            if let Some(j) = pos("ok").or_else(|| pos("confirm-cards")) {
                return Some(j);
            }
        } else {
            for preferred in [true, false] {
                if let Some(j) = m.choices.iter().position(|c| match c.answer {
                    Answer::Toggle(id) => {
                        !s.cards.contains(&id)
                            && (k != 9568
                                || !s
                                    .cards
                                    .iter()
                                    .any(|&x| g.obj(x).card.name == g.obj(id).card.name))
                            && (!preferred || g.obj(id).card.name == t)
                    }
                    Answer::PickNewTarget(u) => {
                        !s.new_targets.contains(&u)
                            && (!preferred
                                || matches!(u,Target::Object(id)if g.obj(id).card.name==t))
                    }
                    _ => false,
                }) {
                    return Some(j);
                }
            }
        }
    }
    if t == "Mountain" {
        if let Some(j) = pos(&format!("card:{}", foe_land(g).0 + 1)) {
            return Some(j);
        }
    }
    if let Some(j) = g
        .battlefield
        .iter()
        .chain(&g.player(A).graveyard)
        .filter(|&&id| g.obj(id).card.name == t)
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    pos("yes")
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let k = i(r);
    let n = name(r);
    let p = g.player(A);
    let b = g.player(B);
    let hand = |n| count(g, &p.hand, n);
    let bh = |n| count(g, &b.hand, n);
    let yard = |n| count(g, &p.graveyard, n);
    let foe = |n| count(g, &b.graveyard, n);
    let field = |n| count(g, &g.battlefield, n);
    let ex = |n| count(g, &b.exile, n);
    let ax = |n| count(g, &p.exile, n);
    let obj = |n| g.obj(find(g, n));
    let pt = |n| stats(g, find(g, n));
    let has = |n, key| kw(g, find(g, n), key);
    let token = |who, sub: &str| {
        g.battlefield
            .iter()
            .filter(|&&id| {
                g.obj(id).token
                    && g.obj(id).controller == who
                    && g.characteristics(id).types.has_subtype(sub)
            })
            .count()
    };
    let tap = |n| obj(n).tapped;
    let ctr = |n, c| obj(n).counters.get(&c).copied().unwrap_or(0);
    let plus = |n| ctr(n, CounterKind::P1P1);
    let stun = |n| ctr(n, CounterKind::Named("STUN".to_string()));
    let h = p.hand.len();
    let j = b.hand.len();
    let l = p.library.len();
    let f = g.battlefield.len();
    let dmg = || obj(FOE).damage;
    let draw = || assert_eq!((h, l), (1, 19));
    let shock = || assert_eq!((foe("Shock"), p.life), (1, 40));
    let dead = || assert_eq!(foe(FOE), 1);
    let sub = |n, t: &str| g.characteristics(find(g, n)).types.has_subtype(t);
    let team = |t: &str| token(A, t);
    let army = |t: &'static str, n| assert_eq!((team("Army"), plus(t), pt(t)), (1, n, (n, n)));
    let exile = || assert_eq!(ex(FOE), 1);
    let revived = || assert_eq!((field(BEAR), yard(BEAR)), (1, 0));
    let bolstered = || assert_eq!((plus(BEAR), pt(BEAR)), (1, (3, 3)));
    let ring = || assert_eq!(g.seat_markers(A).ring_level, 1);
    let drawn_next = || {
        assert_eq!(
            next(g).player(A).library.len(),
            l - 1 - usize::from(g.active == B)
        )
    };
    let white = mtg_engine::mana::Color::W;
    let blue = mtg_engine::mana::Color::U;
    let color = |n, c| g.characteristics(find(g, n)).colors.contains(&c);
    let until_end = |n: &str| {
        let later = next(g);
        assert_eq!(count(&later, &later.battlefield, n), 0)
    };
    match k {
        9292 => assert_eq!((yard("Desolation Twin"), j, b.graveyard.len()), (1, 2, 1)),
        9293 | 9294 | 9350 | 9385 | 9386 | 9391 | 9412 | 9471 | 9487 | 9598 | 9639 | 9704
        | 9705 => assert_eq!((bh(FOE), field(FOE)), (1, 0)),
        9295 => assert_eq!((ex("Shock"), p.life), (1, 39)),
        9296 => assert!(has(BEAR, Protection(white)) && !has(FOE, Protection(white))),
        9297 | 9316 | 9330 | 9384 | 9389 | 9394 | 9398 | 9428 | 9430 | 9434 | 9488 | 9516
        | 9549 | 9601 | 9629 | 9632 | 9644 | 9647 | 9673 | 9680 => dead(),
        9298 | 9376 | 9510 | 9577 | 9578 => {
            shock();
            assert_eq!(
                (field(BEAR), obj(BEAR).damage, tap(BEAR)),
                (1, 0, k != 9298)
            );
            if k == 9577 {
                draw()
            }
        }
        9299 => assert_eq!(
            (f, p.exile.len(), ex(FOE), yard("Desolation Twin")),
            (0, 8, 1, 1)
        ),
        9300 | 9564 => {
            revived();
            assert_eq!(ax(n), 1)
        }
        9301 => {
            dead();
            assert_eq!(plus(BEAR), 2)
        }
        9302 => {
            assert_eq!((team("Plant"), pt("Plant Token")), (1, (0, 1)));
            draw()
        }
        9303 | 9334 | 9346 | 9353 | 9393 | 9441 | 9443 | 9472 | 9489 | 9502 | 9503 | 9504
        | 9602 | 9631 => shock(),
        9304 => assert!(has(BEAR, Lifelink) && !has(FOE, Lifelink)),
        9305 | 9311 | 9414 | 9469 | 9546 | 9583 | 9614 | 9693 => exile(),
        9306 => assert!(foe(ROCK) == 1 && g.seat_markers(A).dungeon.is_some()),
        9307 => assert!(pt(BEAR) == (4, 4) && has(BEAR, Trample)),
        9308 => assert!(
            pt(BEAR) == (3, 3)
                && has(BEAR, Trample)
                && has(BEAR, Haste)
                && obj("Monster Role").attached_to == Some(find(g, BEAR))
        ),
        9309 => assert_eq!((l, f), (20, 11)),
        9310 => assert!(pt(BEAR) == (3, 3) && has(BEAR, DoubleStrike) && has(BEAR, Trample)),
        9312 => {
            dead();
            assert_eq!(yard("Desolation Twin"), 1)
        }
        9313 => {
            assert_eq!(pt(FOE), (2, 2));
            army("Zombie Army Token", 2)
        }
        9314 => assert!(!tap(ROCK)),
        9315 => {
            assert!(has(BEAR, Indestructible));
            assert_eq!((pt(BEAR), obj(BEAR).damage, dmg()), ((3, 2), 4, 3))
        }
        9317 | 9465 => assert!(g.cant_block(find(g, FOE)) || has(FOE, CantBlock)),
        9318 => {
            assert_eq!(yard(BEAR), 1);
            draw()
        }
        9319 => {
            assert_eq!(g.obj(*p.library.last().unwrap()).card.name, BEAR);
            assert_eq!(count(&next(g), &next(g).player(A).hand, BEAR), 1)
        }
        9320 | 9321 | 9689 => {
            dead();
            assert_eq!(yard(BEAR), 1)
        }
        9322 | 9371 | 9717 => assert_eq!(pt(BEAR), (3, 3)),
        9323 | 9343 | 9490 | 9669 => assert_eq!(dmg(), 2),
        9324 => assert_eq!((team("Goblin"), pt("Goblin Token")), (2, (1, 1))),
        9325 => assert_eq!(
            (l, f, field("Storm Crow"), field(BEAR), field(FLY)),
            (15, 16, 1, 1, 1)
        ),
        9456 => {
            assert_eq!((l, f, h, ax(n)), (15, 18, 3, 1));
            assert_eq!(
                (
                    field("Storm Crow"),
                    field(BEAR),
                    hand(FLY),
                    hand("Island"),
                    hand("Swamp")
                ),
                (1, 1, 1, 1, 1)
            );
        }
        9326 | 9537 | 9559 | 9649 => assert_eq!(foe(ROCK), 1),
        9327 | 9674 => assert_eq!((field(ROCK), field("Glorious Anthem")), (1, 1)),
        9328 => assert!(tap(FOE)),
        9329 | 9373 => assert_eq!(dmg(), 3),
        9331 | 9369 | 9377 | 9461 | 9501 => {
            assert_eq!((ax(n), p.sideboard.len(), h), (1, 0, 1));
            assert_eq!(
                hand(match k {
                    9331 => "Divination",
                    9369 => "Shock",
                    9461 => MULTI,
                    _ => BEAR,
                }),
                1
            );
            if k == 9377 {
                assert_eq!(p.life, 20)
            }
        }
        9332 => assert_eq!(g.obj(b.library[b.library.len() - 2]).card.name, FOE),
        9333 => assert_eq!(team("Citizen"), 2),
        9335 => assert!(team("Horror") == 1 && has("Horror Token", Flying) && ax(n) == 1),
        9336 | 9399 => assert!(!tap(BEAR)),
        9337 => assert_eq!(hand(ZOM), 1),
        9338 => assert_eq!((l, h, p.graveyard.len()), (16, 2, 3)),
        9339 => assert_eq!(ex(ROCK), 1),
        9340 => assert_eq!(
            (l, b.library.len(), field(ROCK), yard(BEAR)),
            (21, 16, 0, 0)
        ),
        9341 | 9425 | 9447 | 9683 => assert_eq!(b.life, 38),
        9342 => assert_eq!((pt(FOE), ctr(FOE, CounterKind::M1M1)), ((3, 3), 1)),
        9344 | 9406 | 9474 | 9621 => assert_eq!(dmg(), 1),
        9345 => assert_eq!((p.life, h, team("Wizard")), (38, 2, 1)),
        9347 | 9548 => drawn_next(),
        9348 => assert_eq!((foe(FLY), hand(BEAR)), (1, 1)),
        9349 => assert_eq!((team("Romulan"), l, h), (2, 18, 1)),
        9351 => {
            draw();
            assert!(tap(FOE) && pt(FOE) == (0, 4) && has(FOE, SkipNextUntap))
        }
        9352 => {
            assert_eq!(h, 2);
            army("Zombie Army Token", 2)
        }
        9354 => assert_eq!((b.life, dmg(), p.life), (39, 2, 37)),
        9355 => {
            assert_eq!((h, l, p.graveyard.len()), (1, 16, 4));
            assert_eq!(hand("Storm Crow"), 1);
            assert_eq!((yard(BEAR), yard(FLY), yard("Island")), (1, 1, 1));
        }
        9356 => assert_eq!((h, l, yard("Storm Crow")), (1, 18, 1)),
        9357 => {
            assert!(tap(FOE) && stun(FOE) == 1);
            draw()
        }
        9358 | 9424 | 9483 | 9561 | 9594 | 9595 | 9611 => revived(),
        9359 => {
            revived();
            assert!(has(BEAR, Haste));
            until_end(BEAR)
        }
        9360 => assert_eq!((p.life, ex("Shock"), b.library.len()), (40, 2, 14)),
        9361 | 9429 => assert_eq!((team("Centaur"), pt("Centaur Token")), (2, (3, 3))),
        9362 => assert_eq!((hand(BEAR), plus(ZOM)), (1, 1)),
        9363 => assert_eq!((field(ROCK), l, b.library.len(), ex(ROCK)), (2, 18, 14, 1)),
        9364 => {
            draw();
            assert!(has(BEAR, Haste) && color(BEAR, mtg_engine::mana::Color::R))
        }
        9365 => assert_eq!((p.life, b.life, h, j, foe(FOE)), (45, 35, 4, 0, 1)),
        9366 => {
            shock();
            army("Zombie Army Token", 2)
        }
        9367 => assert_eq!(ex(FLY), 1),
        9368 => assert_eq!((l, h, f), (18, 1, 12)),
        9370 => assert!(pt(BEAR) == (4, 4) && sub(BEAR, "Dragon") && has(BEAR, Flying)),
        9372 | 9540 | 9682 => {
            assert_eq!(pt(FOE), (1, 1));
            if k == 9682 {
                assert!(sub(FOE, "Frog") && color(FOE, blue))
            }
        }
        9374 | 9457 | 9505 | 9539 | 9560 | 9571 | 9593 | 9686 => assert_eq!(hand(BEAR), 1),
        9375 => assert_eq!((foe(ZOM), ax(ROCK)), (1, 1)),
        9378 => assert_eq!(field("Hurloon Minotaur"), 1),
        9379 => {
            army("Orc Army Token", 1);
            assert_eq!(pt(FOE), (1, 4))
        }
        9380 => assert_eq!(
            (foe(FOE), foe(ROCK), foe("Glorious Anthem"), yard("Plains")),
            (1, 1, 1, 1)
        ),
        9381 => assert_eq!((l, p.exile.len(), h), (6, 13, 1)),
        9382 => {
            draw();
            assert_eq!(pt(FOE), (0, 4))
        }
        9383 => {
            exile();
            assert_eq!(team("Angel"), 1)
        }
        9387 | 9423 | 9655 => assert_eq!((ex("Shock"), p.life), (1, 40)),
        9388 | 9576 => assert_eq!(pt(BEAR), (4, 2)),
        9390 | 9478 | 9572 => assert_eq!(bh(ROCK), 1),
        9392 | 9582 | 9635 => assert_eq!(
            (p.life, b.life),
            (
                match k {
                    9392 => 42,
                    9582 => 44,
                    _ => 43,
                },
                40
            )
        ),
        9395 => assert_eq!(
            (
                field(ROCK),
                g.battlefield.iter().filter(|&&id| g.obj(id).token).count()
            ),
            (2, 1)
        ),
        9396 => assert_eq!(pt(FOE), (0, 4)),
        9397 | 9609 => assert_eq!((h, l), (3, 17)),
        9400 => {
            ring();
            assert_eq!(pt(BEAR), (5, 5))
        }
        9401 => assert_eq!((ex(ROCK), ex(BEAR)), (1, 1)),
        9402 => assert_eq!((l, hand(BEAR)), (17, 1)),
        9403 => {
            exile();
            assert_eq!(yard(BEAR), 1)
        }
        9404 => assert_eq!(field(ROCK), 2),
        9405 => assert_eq!((foe("Shock"), ax("Desolation Twin")), (1, 1)),
        9407 => {
            draw();
            assert_eq!(b.life, 38)
        }
        9408 => assert_eq!((hand(BEAR), bh(FLY)), (1, 1)),
        9409 => assert!(team("Angel") == 1 && has("Angel Token", Flying)),
        9410 => {
            dead();
            bolstered()
        }
        9411 | 9630 => assert_eq!(bh(FLY), 1),
        9413 => {
            revived();
            assert!(sub(BEAR, "Zombie"));
            assert_eq!(g.obj(p.library[0]).card.name, n)
        }
        9415 => {
            dead();
            assert_eq!(token(B, "Treasure"), 2)
        }
        9416 => assert!(tap(FOE) && next(g).obj(find(g, FOE)).tapped),
        9417 => assert_eq!(plus(BEAR), 3),
        9418 => assert_eq!((pt("Weird Token"), h, ax(n)), ((2, 2), 1, 1)),
        9419 => {
            dead();
            assert_eq!(ax(BEAR), 1);
            let a = next(g);
            assert_eq!(count(&a, &a.battlefield, BEAR), 1)
        }
        9420 => assert_eq!(pt(BEAR), (4, 4)),
        9421 => assert_eq!((b.life, dmg()), (35, 3)),
        9422 => assert!(team("Bird") == 2 && has("Bird Token", Flying)),
        9426 => {
            assert_eq!(yard("Island"), 7);
            assert_eq!(next(g).player(A).exile.len(), 7)
        }
        9427 | 9536 => {
            assert_eq!(bh(FOE), 1);
            draw()
        }
        9431 => {
            revived();
            assert!(has(BEAR, Indestructible))
        }
        9432 => {
            dead();
            assert_eq!(token(B, "Clue"), 1)
        }
        9433 => assert_eq!(p.life, 45),
        9435 => {
            shock();
            draw()
        }
        9436 | 9497 => assert_eq!(bh("Glorious Anthem"), 1),
        9437 => assert_eq!(pt(FOE), (6, 4)),
        9438 => assert_eq!(foe(ROCK), 1),
        9439 => assert_eq!(foe("Raging Goblin"), 1),
        9440 => assert_eq!((ex("Shock"), b.life), (1, 38)),
        9442 => assert!(!tap(BEAR) && has(BEAR, Flying) && has(BEAR, DoubleStrike)),
        9444 => assert_eq!(team("Clue"), 1),
        9445 => {
            shock();
            drawn_next()
        }
        9446 => {
            shock();
            assert_eq!(field("Storm Crow"), 1)
        }
        9448 => assert!(has(BEAR, Banding)),
        9449 => {
            shock();
            assert_eq!(foe("Swamp"), 1)
        }
        9450 => assert_eq!(field(BEAR), 4),
        9451 => assert_eq!((dmg(), b.life), (2, 38)),
        9452 => assert_eq!((p.life, b.life), (38, 38)),
        9453 => assert_eq!(
            (
                dmg(),
                g.player_counter(A, &CounterKind::Named("ENERGY".into()))
            ),
            (3, 0)
        ),
        9454 | 9667 => assert_eq!(
            (h, j, l, b.library.len(), ax(n)),
            (7, 7, 13, 11, usize::from(k == 9454))
        ),
        9455 => {
            assert_eq!(hand(BEAR), 1);
            army("Goblin Army Token", 3)
        }
        9458 => {
            assert_eq!(ax(BEAR), 1);
            let a = next(g);
            assert_eq!(count(&a, &a.battlefield, BEAR), 1)
        }
        9459 => {
            assert!(team("Giant") == 1 && has("Giant Warrior Token", Haste));
            until_end("Giant Warrior Token")
        }
        9460 => assert_eq!((l, field("Forest")), (19, 3)),
        9462 => assert_eq!(team("Goblin"), 3),
        9463 => assert!(has(BEAR, Menace) && has(FOE, Menace)),
        9464 | 9575 => {
            revived();
            bolstered()
        }
        9466 => assert_eq!(pt(BEAR), (4, 4)),
        9467 | 9659 => assert_eq!(g.obj(b.library[0]).card.name, FOE),
        9468 => assert_eq!((j, b.graveyard.len()), (0, 4)),
        9470 | 9475 | 9653 => {
            assert_eq!(p.life, if k == 9470 { 39 } else { 40 });
            if k != 9475 {
                drawn_next()
            }
        }
        9473 => assert_eq!(foe("Shock"), 2),
        9476 => assert_eq!((ax(BEAR), ex(FLY), p.life), (1, 1, 42)),
        9477 => assert!(team("Rhino") == 2 && has("Rhino Token", Trample)),
        9479 | 9619 => assert!(g.battlefield.iter().any(|&id| g.obj(id).card.name
            == if k == 9479 { "Plains" } else { "Mountain" }
            && g.card_view(id).power == Some(3)
            && g.card_view(id).toughness == Some(if k == 9479 { 3 } else { 1 }))),
        9480 | 9512 => assert_eq!((foe("Shock"), j), (1, 2)),
        9481 => {
            dead();
            assert_eq!((l, h), (18, 1))
        }
        9482 => {
            assert!(has(BEAR, Flying) && pt(BEAR) == (4, 4));
            draw()
        }
        9484 => {
            dead();
            assert_eq!(token(B, "Officer"), 2)
        }
        9485 => {
            assert!(!tap(BEAR));
            drawn_next()
        }
        9486 => assert_eq!(b.life, 39),
        9491 => assert_eq!((foe(FLY), dmg()), (1, 3)),
        9492 => assert_eq!(g.obj(*b.library.last().unwrap()).card.name, FOE),
        9493 => assert!(!tap(BEAR) && has(BEAR, Indestructible) && has(BEAR, Hexproof)),
        9494 => assert_eq!((team("Ogre"), pt("Ogre Warrior Token")), (1, (4, 3))),
        9495 => assert_eq!(pt(BEAR), (5, 5)),
        9496 | 9664 => {
            assert!(has("Desolation Twin", Haste));
            if k == 9496 {
                assert_eq!(pt("Desolation Twin"), (4, 4))
            }
            until_end("Desolation Twin")
        }
        9498 => {
            dead();
            assert_eq!(p.life, 42)
        }
        9499 => assert_eq!((foe("Divination"), h, b.library.len()), (1, 2, 14)),
        9500 => assert_eq!((team("Lander"), dmg()), (0, 2)),
        9506 | 9703 => assert_eq!(pt(FOE), (3, 3)),
        9507 => assert_eq!((yard(BEAR), field(FOE), l), (1, 2, 19)),
        9508 | 9574 => draw(),
        9509 | 9528 | 9570 => assert_eq!((ex("Shock"), j), (1, 2)),
        9511 => assert_eq!(pt(BEAR), (3, 2)),
        9513 => assert_eq!((yard(BEAR), foe(FOE), j), (1, 1, 3)),
        9514 | 9646 => {
            assert_eq!(pt(BEAR), (4, 5));
            draw()
        }
        9515 => assert_eq!(team("Soldier"), 2),
        9517 => assert_eq!((p.life, b.life), (38, 36)),
        9518 => {
            // Both choices must come from the original top three cards.
            assert_eq!((l, h, p.graveyard.len()), (18, 1, 2));
            assert_eq!((hand("Storm Crow"), yard(BEAR), yard(n)), (1, 1, 1));
            assert_eq!(g.obj(p.library[0]).card.name, FLY);
            assert_eq!(g.obj(*p.library.last().unwrap()).card.name, "Island");
        }
        9519 => {
            assert!(obj(ROCK).controller == A && has(ROCK, Haste));
            until_end(ROCK)
        }
        9520 | 9712 => assert_eq!(b.life, 37),
        9521 => {
            army("Orc Army Token", 1);
            draw();
            assert_eq!(p.life, 39)
        }
        9522 => assert_eq!(ex("Mountain"), 1),
        9523 => {
            assert_eq!((l, h, yard("Storm Crow")), (17, 2, 1));
            assert_eq!((hand(BEAR), hand(FLY)), (1, 1));
        }
        9524 => assert!(pt("Elemental Token") == (3, 3) && has("Elemental Token", Flying)),
        9525 => {
            assert_eq!(foe(ROCK), 1);
            drawn_next()
        }
        9526 => assert_eq!((l, field("Storm Crow")), (19, 1)),
        9527 => {
            exile();
            assert_eq!(ax(BEAR), 1)
        }
        9529 => assert_eq!(hand("Forest"), 1),
        9530 => assert_eq!(ex(ROCK), 1),
        9531 => assert_eq!((j, b.graveyard.len()), (1, 2)),
        9532 => {
            revived();
            assert_eq!(p.life, 44)
        }
        9533 => assert_eq!(
            (field("Bone Saw"), field(ROCK), field("Glorious Anthem")),
            (1, 1, 1)
        ),
        9534 => {
            army("Orc Army Token", 1);
            assert!(has(FOE, Lifelink))
        }
        9535 => assert_eq!((foe(ROCK), field(ROCK)), (1, 0)),
        9538 => {
            assert!(has(FOE, CantBlock));
            drawn_next()
        }
        9541 => assert_eq!((foe("Forest"), p.life), (1, 38)),
        9542 => assert_eq!(foe("Serra Angel"), 1),
        9543 => assert_eq!((pt(BEAR), ctr(BEAR, CounterKind::M1M1)), ((1, 1), 1)),
        9544 => {
            assert_eq!((hand(n), l), (1, 20));
            assert_eq!(g.obj(*p.library.last().unwrap()).card.name, "Island");
            for (i, card) in [BEAR, FLY, "Storm Crow"].iter().enumerate() {
                assert_eq!(g.obj(p.library[i]).card.name, *card);
            }
        }
        9545 => assert_eq!((b.life, dmg()), (37, 3)),
        9547 => assert_eq!((yard(BEAR), dmg()), (1, 2)),
        9550 => assert_eq!((f, l), (12, 19)),
        9551 => assert_eq!(field("Jasmine Boreal"), 1),
        9552 => draw(),
        9650 => {
            draw();
            assert_eq!(hand("Storm Crow"), 1);
            for (j, card) in [BEAR, FLY, "Island"].iter().enumerate() {
                assert_eq!(g.obj(p.library[j]).card.name, *card);
            }
            assert_eq!(g.obj(*p.library.last().unwrap()).card.name, "Swamp");
        }
        9553 => {
            revived();
            assert_eq!(b.life, 38)
        }
        9554 => assert_eq!(
            (l, b.library.len(), p.graveyard.len(), b.graveyard.len()),
            (22, 13, 1, 3)
        ),
        9555 => assert!(color(FOE, white)),
        9556 | 9677 | 9699 => assert_eq!(b.life, 36),
        9557 => assert_eq!((pt(BEAR), pt(FLY)), ((1, 1), (1, 1))),
        9558 => {
            army("Goblin Army Token", 2);
            draw();
            assert_eq!(p.life, 39)
        }
        9562 => assert_eq!((b.life, j), (38, 1)),
        9563 => assert!(!tap(FLY) && pt(FLY) == (4, 4)),
        9565 | 9618 => assert_eq!(ax("Shock"), 1),
        9566 => assert_eq!(ex(MULTI), 1),
        9567 => {
            assert_eq!(b.library.len(), 14);
            drawn_next()
        }
        9568 => assert_eq!((f, l), (13, 18)),
        9569 => {
            assert!(!has("Dauthi Slayer", Shadow));
            draw()
        }
        9573 => assert_eq!((ax(n), hand(BEAR), yard("Desolation Twin")), (1, 1, 1)),
        9579 => {
            assert!(!tap(BEAR));
            let mut v = g.clone();
            until(&mut v, |s| s.step == Step::BeginCombat);
            assert_eq!(g.turn, v.turn)
        }
        9580 => {
            assert_eq!(plus(BEAR), 0);
            assert_eq!(stun(BEAR), 1);
            draw()
        }
        9581 => assert_eq!((f, yard("Plains"), l), (11, 1, 19)),
        9584 => assert_eq!(field("Glorious Anthem"), 1),
        9585 | 9637 => assert_eq!(field(FOE), 2),
        9586 => assert_eq!((b.library.len(), foe(BEAR)), (16, 0)),
        9587 | 9692 => assert!(has(FOE, Indestructible)),
        9588 => assert_eq!((field(ROCK), yard(ROCK), l), (1, 1, 19)),
        9589 => assert_eq!((hand(BEAR), b.life), (1, 38)),
        9590 => assert_eq!(hand(ROCK), 1),
        9591 | 9708 => assert_eq!((hand(BEAR), ax(n)), (1, 1)),
        9592 => assert_eq!(
            obj("Young Hero Role Token").attached_to,
            Some(find(g, BEAR))
        ),
        9596 => {
            revived();
            assert_eq!(p.life, 42)
        }
        9597 => {
            revived();
            assert_eq!(obj(FLY).controller, A)
        }
        9599 => assert_eq!(
            (field(ROCK), field("Bone Saw"), yard("Glorious Anthem")),
            (1, 1, 1)
        ),
        9600 => assert_eq!(foe("Glorious Anthem"), 1),
        9603 => assert_eq!((field(ROCK), yard(BEAR), l), (1, 1, 18)),
        9604 => {
            shock();
            army("Orc Army Token", 1)
        }
        9605 => assert!(has("Satyr Token", CantBlock)),
        9606 => {
            bolstered();
            assert_eq!((foe(FLY), obj(BEAR).damage), (1, 2))
        }
        9607 => assert!(pt(BEAR) == (6, 4) && sub(BEAR, "Wurm")),
        9608 => assert_eq!((hand(FLY), yard(BEAR)), (1, 1)),
        9610 => assert_eq!((p.life, hand("Snow-Covered Forest")), (42, 1)),
        9612 => {
            dead();
            assert_eq!(b.life, 38)
        }
        9613 | 9636 => {
            let n = if k == 9613 { 5 } else { 4 };
            assert!(pt(BEAR) == (n, n) && color(BEAR, blue) && sub(BEAR, "Serpent"))
        }
        9615 => assert_eq!((hand("Forgotten Cave"), h), (1, 2)),
        9616 => assert_eq!((hand(BEAR), p.life), (1, 39)),
        9617 => {
            bolstered();
            assert!(has(BEAR, Vigilance))
        }
        9620 => assert_eq!(plus(BEAR), 2),
        9622 => {
            draw();
            assert_eq!(b.life, 36)
        }
        9623 => assert_eq!((foe(FLY), yard(BEAR)), (1, 1)),
        9624 => {
            ring();
            assert_eq!(bh(FOE), 1)
        }
        9625 => assert_eq!((ex("Divination"), h, b.library.len()), (1, 2, 6)),
        9626 | 9711 => assert_eq!((h, l), (2, 18)),
        9627 => assert_eq!((ex("Shock"), team("Spirit")), (1, 1)),
        9628 => assert_eq!((hand(BEAR), bh(FOE), bh(FLY)), (1, 1, 1)),
        9633 => assert_eq!((h, l), (4, 16)),
        9634 => assert!(team("Elf") == 1 && has("Elf Knight Token", Vigilance)),
        9638 => {
            assert!(pt("Construct Token") == (6, 12) && has("Construct Token", Trample));
            until_end("Construct Token")
        }
        9640 => {
            assert!(pt(BEAR) == (1, 1) && has(BEAR, Flying) && sub(BEAR, "Spirit") && ax(n) == 1)
        }
        9641 => assert_eq!((ex(FOE), ex(FLY)), (1, 1)),
        9642 => assert_eq!(b.library.len(), 11),
        9643 => assert_eq!((foe(ROCK), dmg()), (1, 1)),
        9645 => {
            exile();
            let v = next(g);
            assert_eq!(count(&v, &v.battlefield, FOE), 1)
        }
        9648 => assert!(plus(BEAR) == 1 && has(BEAR, Trample)),
        9651 => {
            army("Orc Army Token", 2);
            assert_eq!(team("Treasure"), 1)
        }
        9652 => assert_eq!((foe(FLY), dmg()), (1, 2)),
        9654 => assert!(plus(BEAR) == 2 && has(BEAR, Vigilance) && has(BEAR, Trample)),
        9656 | 9695 => {
            assert!(obj(FOE).controller == A && has(FOE, Haste));
            assert_eq!(next(g).obj(find(g, FOE)).controller, B)
        }
        9657 => {
            let mut v = g.clone();
            let id = p.hand[0];
            submit(&mut v, Action::cast(id, vec![]));
            settle(&mut v);
            assert_eq!(v.player(A).hand.len(), 4)
        }
        9658 => {
            assert_eq!(ax("Plains"), 1);
            drawn_next()
        }
        9660 => {
            ring();
            assert_eq!((l, f), (19, 13))
        }
        9661 => {
            army("Orc Army Token", 2);
            assert_eq!(foe("Shock"), 1)
        }
        9662 => assert!(color(FOE, blue)),
        9663 => assert_eq!(hand("Holy Strength"), 1),
        9665 => {
            assert!(has("Weird Token", Flying) && has("Weird Token", Defender));
            until_end("Weird Token")
        }
        9666 => {
            dead();
            assert_eq!(hand(BEAR), 1)
        }
        9668 => assert_eq!(ex("Think Twice"), 1),
        9670 => assert_eq!(foe("Stone Idol Trap"), 1),
        9671 => {
            assert!(obj(BEAR).controller == A && has(BEAR, Haste));
            until_end(BEAR)
        }
        9672 => {
            army("Orc Army Token", 2);
            assert_eq!(g.obj(*p.library.last().unwrap()).card.name, "Shock")
        }
        9675 => assert_eq!(foe(FLY), 1),
        9676 => {
            exile();
            assert_eq!(field(BEAR), 3)
        }
        9678 => assert_eq!((hand(BEAR), team("Clue")), (1, 1)),
        9679 => assert_eq!(pt("Elemental Token"), (2, 2)),
        9681 => assert_eq!((yard("Desolation Twin"), bh(FOE)), (1, 1)),
        9684 => assert!(has(BEAR, DoubleStrike)),
        9685 => assert_eq!(hand("Counterspell"), 1),
        9687 => assert_eq!(hand("Storm Crow"), 1),
        9688 => assert_eq!((hand(BEAR), l, pt("Storm Crow")), (1, 18, (2, 2))),
        9690 => {
            assert!(has(BEAR, Flying));
            drawn_next()
        }
        9691 => {
            exile();
            assert_eq!(field("Isamaru, Hound of Konda"), 1)
        }
        9694 => {
            exile();
            assert_eq!(yard("Serra Angel"), 1)
        }
        9696 => assert_eq!(pt(FOE), (2, 2)),
        9697 => assert_eq!((f, l, h), (13, 17, 1)),
        9698 => {
            dead();
            assert_eq!(b.life, 39)
        }
        9700 => assert_eq!((foe(FOE), yard("Plains"), yard("Island")), (1, 1, 1)),
        9701 => assert_eq!((foe(FOE), foe(FLY)), (1, 1)),
        9702 => assert_eq!((dmg(), hand("Storm Crow")), (3, 1)),
        9706 => assert_eq!((j, b.graveyard.len()), (1, 2)),
        9707 => bolstered(),
        9709 => assert_eq!((l, h, yard("Storm Crow")), (17, 2, 1)),
        9710 => assert_eq!((p.life, foe(ROCK)), (37, 1)),
        9713 => assert_eq!((b.life, field("Swamp")), (38, 3)),
        9714 => {
            exile();
            assert_eq!(yard(BEAR), 1)
        }
        9715 => {
            dead();
            revived();
            assert_eq!(ax(n), 1)
        }
        9716 => assert_eq!((h, l), (2, 18)),
        9718 => {
            exile();
            assert_eq!(token(B, "Clue"), 1)
        }
        _ => panic!("unknown spell {k}"),
    }
}
