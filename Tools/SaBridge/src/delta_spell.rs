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

    let ai = practice::bot(&g, A);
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
const OUT: &str = "Changeling Outcast";
const ZOM: &str = "Walking Corpse";
const MULTI: &str = "Tidehollow Strix";
fn foe_land(g: &Game) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Mountain")
        .unwrap()
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    use std::sync::Arc;
    let k = i(r);
    let tap =
        |g: &mut Game, id: ObjectId| Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    match k {
        8238 | 8263 | 8285 | 8398 | 8476 | 8538 | 8543 | 8673 => tap(g, find(g, FOE)),
        8264 | 8603 => {
            tap(g, find(g, FOE));
            tap(g, find(g, FLY));
        }
        8276 | 8369 | 8451 | 8633 => tap(g, find(g, BEAR)),
        8388 => {
            for id in g.battlefield.clone() {
                if g.obj(id).controller == B && g.obj(id).card.name != FOE {
                    tap(g, id)
                }
            }
        }
        8308 => {
            let aura = find(g, "Bone Saw");
            let to = find(g, FOE);
            Arc::make_mut(&mut g.objects[aura.0 as usize]).attached_to = Some(to);
        }
        8288 | 8399 | 8408 | 8634 | 8640 | 8649 | 8609 => {
            let id = find(g, BEAR);
            Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
        }
        _ => (),
    }
    g.refresh();
    match k {
        8235 | 8240 | 8252 | 8259 | 8315 | 8327 | 8328 | 8330 | 8434 | 8463 | 8481 | 8571
        | 8585 | 8608 | 8620 => {
            let mine = g.active == A;
            let attacker = find(
                g,
                if mine {
                    BEAR
                } else if k == 8585 {
                    ZOM
                } else {
                    FOE
                },
            );
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(if mine { B } else { A }))],
                },
            );
            if matches!(k, 8235 | 8315 | 8327 | 8608) {
                until(g, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                let blocker = find(g, if k == 8608 { ZOM } else { BEAR });
                submit(
                    g,
                    Action::DeclareBlockers {
                        blocks: vec![(blocker, attacker)],
                    },
                )
            }
            if matches!(k, 8463 | 8481 | 8620) {
                until(g, |s| s.step == Step::Main2 && settled(s))
            }
            until(g, |s| s.pending().player() == Some(A) && settled(s));
        }
        8291 | 8332 | 8400 | 8474 | 8539 | 8542 | 8544 | 8669 => {
            submit(
                g,
                Action::cast(g.player(B).hand[0], vec![Target::Player(A)]),
            );
            until(g, |s| {
                s.pending().player() == Some(A) && !s.stack.is_empty()
            })
        }
        8511 => {
            let turn = g.turn;
            until(g, |s| {
                s.turn > turn && s.active == A && s.step == Step::Main1 && settled(s)
            })
        }
        8287 | 8532 => {
            submit(
                g,
                Action::cast(g.player(A).hand[1], vec![Target::Object(find(g, FOE))]),
            );
            settle(g)
        }
        8359 | 8466 | 8402 | 8605 => {
            let t = match k {
                8605 => vec![],
                8466 => vec![Target::Object(find(g, FOE))],
                8359 => vec![Target::Object(find(g, ROCK))],
                _ => vec![Target::Player(B)],
            };
            submit(g, Action::cast(g.player(A).hand[1], t));
            settle(g)
        }
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, r: &Value, _f: &mut Vec<Value>, _a: &[Value]) {
    let k = i(r);
    let source = g.player(A).hand[0];
    match k {
        8246 => {
            // Replace the nonlegendary target to verify when the counter is applied.
            let mut fx = r["fixture"].clone();
            let legend = "Jasmine Boreal";
            fx["players"][0]["battlefield"][10] = json!(legend);
            let mut db = practice::catalog_db(&[]);
            let mut h =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
            let target = find(&h, legend);
            let opponent = find(&h, FOE);
            let mut cast = Action::cast(h.player(A).hand[0], vec![]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.targets =
                    vec![vec![Target::Object(target)], vec![Target::Object(opponent)]];
            }
            submit(&mut h, cast);
            settle(&mut h);
            assert_eq!(h.obj(target).counters.get(&CounterKind::P1P1), Some(&1));
            assert_eq!((h.obj(target).damage, stats(&h, target)), (4, (5, 6)));
            assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1);
        }
        8273 | 8389 | 8417 | 8482 | 8622 | 8631 | 8677 => {
            let (modes, kind, amount) = match k {
                8273 => (vec![1], "Mite", 2),
                8389 => (vec![1], "Warrior", 2),
                8417 => (vec![2], "Food", 1),
                8482 => (vec![1, 2], "Food", 1),
                8622 => (vec![1], "Inkling", 1),
                8631 => (vec![2], "Elf", 1),
                8677 => (vec![1], "Soldier", 3),
                _ => unreachable!(),
            };
            let cast = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.modes==modes))
                .expect("token mode");
            submit(&mut g, cast);
            settle(&mut g);
            let tokens = |sub: &str| {
                g.battlefield
                    .iter()
                    .copied()
                    .filter(|&id| {
                        g.obj(id).token
                            && g.obj(id).controller == A
                            && g.characteristics(id).types.has_subtype(sub)
                    })
                    .collect::<Vec<_>>()
            };
            let made = tokens(kind);
            assert_eq!(made.len(), amount);
            if k == 8389 {
                assert!(made.iter().all(|&id| kw(&g, id, Keyword::FirstStrike)));
            }
            if k == 8417 {
                assert_eq!(g.player(A).hand.len(), 1);
            }
            if k == 8482 {
                assert_eq!(tokens("Human").len(), 1);
            }
            if k == 8622 {
                assert!(kw(&g, made[0], Keyword::Flying));
            }
        }
        8370 => {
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
            submit(&mut g, Action::yes(false));
            settle(&mut g);
            assert_eq!(
                (
                    g.player(A).library.len(),
                    g.player(B).library.len(),
                    count(&g, &g.battlefield, BEAR)
                ),
                (15, 15, 1)
            );
        }
        8618 => {
            // Positive subtype fixture is independent of catalog admission. There are
            // no legal Trap cards in the normal hand-cast test's library.
            let mut db = practice::catalog_db(&[
                "Name:Trap fixture\nManaCost:1 U\nTypes:Instant Trap\nA:SP$ Draw | NumCards$ 1",
            ]);
            let mut fx = r["fixture"].clone();
            fx["players"][0]["library"] = json!(["Trap fixture", "Shock", "Island"]);
            let mut h =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
            let id = h.player(A).hand[0];
            submit(&mut h, Action::cast(id, vec![]));
            until(&mut h, |s| {
                matches!(s.pending(), Decision::PickCards { .. })
            });
            let Decision::PickCards { options, .. } = h.pending() else {
                unreachable!()
            };
            assert_eq!(options.len(), 1);
            assert_eq!(h.obj(options[0]).card.name, "Trap fixture");
            submit(&mut h, Action::PickCards { cards: options });
            settle(&mut h);
            assert_eq!(count(&h, &h.player(A).hand, "Trap fixture"), 1);
        }
        8540 => {
            let mut cast = Action::cast(source, vec![Target::Object(find(&g, FOE))]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.kicked = true
            }
            submit(&mut g, cast);
            settle(&mut g);
            assert_eq!(count(&g, &g.player(B).graveyard, FOE), 1)
        }
        8255 | 8299 | 8336 | 8351 | 8476 | 8570 | 8572 => {
            let a = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("cycling");
            submit(&mut g, a);
            if matches!(k, 8255 | 8572) {
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::PickCards { .. })
                });
                let Decision::PickCards { options, .. } = g.pending() else {
                    unreachable!()
                };
                assert!(!options.is_empty());
                submit(
                    &mut g,
                    Action::PickCards {
                        cards: vec![options[0]],
                    },
                );
            }
            settle(&mut g);
            assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        8455 | 8579 | 8599 | 8654 => {
            let a = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("foretell");
            submit(&mut g, a);
            settle(&mut g);
            let id = g.player(A).exile[0];
            assert!(g.legal_actions_of_card(A, id).is_empty());
            let turn = g.turn;
            until(&mut g, |s| {
                s.active == A && s.turn > turn && s.step == Step::Main1 && settled(s)
            });
            let cast = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("foretold cast");
            submit(&mut g, cast);
            settle(&mut g);
            assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
        }
        8461 | 8552 => {
            let a = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if !choices.optional_costs.is_empty()))
                .expect("buyback");
            submit(&mut g, a);
            settle(&mut g);
            assert_eq!(count(&g, &g.player(A).hand, name(r)), 1);
            if k == 8461 {
                assert_eq!((g.player(A).life, g.player(A).graveyard.len()), (42, 1))
            } else {
                assert_eq!(g.player(A).life, 36)
            }
        }
        _ => (),
    }
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let k = i(r);
    let pos = |key: &str| m.choices.iter().position(|c| c.key == key);
    if matches!(k, 8362 | 8675) {
        if let Some(at) = pos("ok") {
            if let Answer::Submit(Action::Cast { choices, .. }) = &m.choices[at].answer {
                assert_eq!(
                    choices.targets,
                    [vec![Target::Object(find(g, BEAR))], vec![Target::Player(B)]]
                );
            }
        }
    }
    if s.hand_menu.is_some() {
        return pos("choice:0");
    }
    let size = match k {
        8301 | 8343 => 2,
        8602 if g.pending().player() == Some(A) => 2,
        8411 => 3,
        8236 | 8254 | 8260 | 8274 | 8284 | 8289 | 8299 | 8303 | 8336 | 8345 | 8352 | 8367
        | 8377 | 8420 | 8468 | 8485 | 8502 | 8531 | 8535 | 8572 | 8581 | 8599 | 8633 | 8656
        | 8664 => 2,
        8549 | 8596 => 3,
        8534 => 4,
        _ => 1,
    };
    let group = s
        .cast_path
        .as_ref()
        .map_or(usize::from(s.first_target.is_some()), |p| p.groups.len());
    if let Some(p) = &s.cast_path {
        if p.modes.is_none() {
            let mode: &[usize] = match k {
                8282 => &[2, 3],
                8313 | 8350 | 8559 | 8564 => &[1],
                8380 => &[1, 3],
                8436 => &[0, 3],
                8438 => &[0, 2],
                8546 => &[2, 3],
                _ => &[0],
            };
            if let Some(j) = m.choices.iter().position(
                |c| matches!(&c.answer,Answer::CastPath(v) if v.modes.as_deref()==Some(mode)),
            ) {
                return Some(j);
            }
        }
        if m.kind == "InputSelectTargets" && p.current.len() >= size {
            if let Some(j) = pos("ok") {
                return Some(j);
            }
        }
    }
    let x = match k {
        8272 | 8415 | 8658 => 1,
        _ => 2,
    };
    if m.message == "选择 X 的数值" || m.choices.iter().any(|c| c.label.starts_with("X =")) {
        if let Some(j) = pos(&format!("choice:{x}")) {
            return Some(j);
        }
    }
    if k == 8582 {
        if let Some(j) = m.choices.iter().position(|c| c.label == "蓝色") {
            return Some(j);
        }
    }
    if matches!(k, 8590 | 8564 | 8600 | 8614) {
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(j);
        }
    }
    if k == 8370 && pos("choice:0").is_some() {
        return pos("choice:0");
    }
    if k == 8644 && !g.player(A).hand.is_empty() {
        if let Some(j) = pos("choice:1") {
            return Some(j);
        }
    }
    if matches!(k, 8484 | 8663) {
        if let Some(j) = pos("choice:1") {
            return Some(j);
        }
        if let Some(j) = pos("no") {
            return Some(j);
        }
    }
    if matches!(
        k,
        8248 | 8353
            | 8250
            | 8265
            | 8263
            | 8272
            | 8293
            | 8297
            | 8304
            | 8309
            | 8319
            | 8328
            | 8340
            | 8362
            | 8378
            | 8379
            | 8380
            | 8381
            | 8402
            | 8404
            | 8414
            | 8427
            | 8428
            | 8436
            | 8438
            | 8440
            | 8445
            | 8510
            | 8514
            | 8527
            | 8533
            | 8546
            | 8548
            | 8566
            | 8587
            | 8611
            | 8622
            | 8627
            | 8641
            | 8650
            | 8652
            | 8670
            | 8675
            | 8678
            | 8576
            | 8541
            | 8393
            | 8575
            | 8291
            | 8332
            | 8400
            | 8542
            | 8544
    ) {
        if let Some(j) = pos("player:2") {
            return Some(j);
        }
    }
    if matches!(k, 8325 | 8539 | 8669) {
        if let Some(j) = pos("player:1") {
            return Some(j);
        }
    }
    let t = match k {
        8502 if s.cast_path.as_ref().is_some_and(|p| !p.current.is_empty()) => FLY,
        8556 => ROCK,
        8579 if group > 0 => ZOM,
        8258 if group == 0 => BEAR,
        8258 => "Forest",
        8297 if group == 1 => BEAR,
        8297 => FOE,
        8345 if s.cast_path.as_ref().is_some_and(|p| p.current.len() == 1) => FLY,
        8243 | 8246 | 8300 | 8311 | 8351 | 8365 | 8399 | 8495 | 8516 | 8579 | 8609 | 8662
            if group > 0 =>
        {
            FOE
        }
        8311 | 8365 => "Colossal Dreadmaw",
        8314 | 8547 | 8565 => OUT,
        8442 | 8448 => MULTI,
        8446 | 8235 | 8236 | 8239 | 8242 | 8243 | 8244 | 8246 | 8249 | 8251 | 8255 | 8259
        | 8260 | 8262 | 8276 | 8279 | 8300 | 8305 | 8310 | 8315 | 8317 | 8318 | 8320 | 8323
        | 8325 | 8341 | 8345 | 8351 | 8362 | 8363 | 8369 | 8373 | 8374 | 8385 | 8395 | 8399
        | 8408 | 8411 | 8415 | 8419 | 8423 | 8424 | 8437 | 8450 | 8451 | 8459 | 8469 | 8471
        | 8475 | 8495 | 8497 | 8498 | 8512 | 8513 | 8516 | 8520 | 8554 | 8561 | 8567 | 8568
        | 8579 | 8597 | 8605 | 8609 | 8623 | 8633 | 8657 | 8662 | 8663 | 8665 | 8671 | 8675 => BEAR,
        8418 | 8491 | 8493 | 8517 | 8528 | 8338 | 8430 | 8435 => "Mountain",
        8349 | 8417 | 8486 | 8506 | 8592 | 8631 => FLY,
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
                        !s.cards.contains(&id) && (!preferred || g.obj(id).card.name == t)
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
    let bounced = || assert_eq!((bh(FOE), bh(FLY)), (1, 1));
    let dead = || assert_eq!(foe(FOE), 1);
    let return_bear = || assert_eq!((field(BEAR), yard(BEAR)), (1, 0));
    let top = || assert_eq!(g.obj(*b.library.last().unwrap()).card.name, FOE);
    let protection = |n| {
        g.card_view(find(g, n))
            .keywords
            .iter()
            .any(|kw| matches!(kw, Protection(_) | ProtectionFrom(..)))
    };
    match k {
        8235 | 8315 => {
            assert_eq!(pt(BEAR), (4, 4));
            draw()
        }
        8236 => assert!(
            pt(BEAR) == (3, 2)
                && pt(FLY) == (3, 2)
                && has(BEAR, FirstStrike)
                && has(FLY, FirstStrike)
        ),
        8237 => assert_eq!((pt(BEAR), ctr(BEAR, CounterKind::M1M1)), ((1, 1), 1)),
        8238 => assert_eq!((foe(FOE), p.life), (1, 41)),
        8239 | 8419 | 8499 => assert_eq!((hand(BEAR), bh(FOE)), (1, 1)),
        8240 | 8490 | 8589 | 8638 => top(),
        8241 => assert_eq!((foe(FOE), token(B, "Spirit")), (1, 1)),
        8242 => assert!(pt(BEAR) == (3, 3) && has(BEAR, Deathtouch)),
        8243 => assert!(has(BEAR, Indestructible) && pt(BEAR) == (3, 2) && dmg() == 3),
        8244 => assert_eq!(pt(BEAR), (3, 4)),
        8245 | 8346 | 8357 | 8358 | 8390 | 8470 | 8483 | 8508 | 8522 | 8559 | 8560 | 8626 => {
            assert_eq!(hand(BEAR), 1)
        }
        8246 | 8351 => assert_eq!((yard(BEAR), b.graveyard.len()), (1, usize::from(k == 8351))),
        8247 => assert_eq!((ex(FOE), token(B, "Angel")), (1, 1)),
        8248 => assert_eq!((foe(FOE), b.life), (1, 37)),
        8249 => assert_eq!(pt(BEAR), (3, 3)),
        8250 | 8265 => assert_eq!((b.life, dmg()), (38, 1)),
        8251 => assert!(pt(BEAR) == (5, 5) && has(BEAR, Vigilance)),
        8252 => assert_eq!(dmg(), 1),
        8253 | 8302 | 8666 => assert!(tap(FOE)),
        8254 => assert_eq!((ex(FOE), ex(FLY), p.life), (1, 1, 35)),
        8255 => assert_eq!((foe(FOE), plus(BEAR)), (1, 1)),
        8256 | 8580 | 8661 => assert_eq!(pt(FOE), (3, 3)),
        8257 => assert_eq!((yard(BEAR), dmg()), (1, 2)),
        8258 => assert_eq!((field(BEAR), hand("Forest")), (1, 1)),
        8259 => assert_eq!(pt(BEAR), (4, 2)),
        8260 => assert_eq!((plus(BEAR), plus(FLY)), (1, 1)),
        8261 => assert_eq!((ax(BEAR), token(A, "Spirit")), (1, 1)),
        8262 | 8563 => assert!(protection(BEAR)),
        8263 => assert!(obj(FOE).controller == A && has(FOE, Haste) && !tap(FOE) && b.life == 38),
        8264 | 8286 | 8313 | 8603 | 8529 => {
            assert_eq!((h, l), (2, 18));
            if k == 8286 {
                assert_eq!(p.life, 38)
            }
        }
        8266 => assert_eq!((foe(FOE), token(B, "Ox")), (1, 1)),
        8267 => assert_eq!(p.pool.total(), 3),
        8268 | 8334 | 8392 => assert_eq!(hand("Bone Saw"), 1),
        8269 => assert_eq!((hand("Mountain"), token(A, "Bird")), (1, 1)),
        8270 => assert_eq!((bh(FOE), token(A, "Army")), (1, 1)),
        8271 => assert_eq!((hand(ZOM), h), (1, 2)),
        8272 => assert_eq!((j, yard("Serra Angel"), dmg()), (4, 1, 1)),
        8402 => assert_eq!((b.life, h), (37, 1)),
        8467 => assert_eq!(dmg(), 3),
        8273 | 8488 | 8540 | 8606 => assert_eq!(dmg(), 2),
        8274 | 8336 | 8664 => {
            assert!(tap(FOE) && tap(FLY) && has(FOE, SkipNextUntap) && has(FLY, SkipNextUntap))
        }
        8275 | 8354 | 8653 | 8660 => {
            assert_eq!(l, if k == 8354 { 20 } else { 19 });
            assert_eq!(
                f,
                r["fixture"]["players"][0]["battlefield"]
                    .as_array()
                    .unwrap()
                    .len()
                    + 2
            );
            if k == 8354 {
                assert_eq!(count(g, &p.library, n), 1)
            }
        }
        8276 => assert!(!tap(BEAR) && pt(BEAR) == (4, 4)),
        8277 | 8333 | 8383 | 8389 | 8505 | 8536 | 8538 | 8552 | 8667 => dead(),
        8278 => assert_eq!((foe(ROCK), token(A, "Pest")), (1, 1)),
        8279 => assert_eq!(plus(BEAR), 2),
        8280 => assert_eq!((ex(FOE), token(B, "Shapeshifter")), (1, 1)),
        8281 => assert_eq!(ex(ROCK), 1),
        8282 => {
            assert!(tap(FOE));
            draw()
        }
        8283 => assert_eq!((foe(ROCK), p.pool.total()), (1, 1)),
        8284 | 8502 => assert_eq!((foe(FOE), foe(FLY)), (1, 1)),
        8285 | 8398 => dead(),
        8287 => assert_eq!((bh(FOE), yard("Holy Strength")), (1, 1)),
        8288 => assert_eq!((field(BEAR), foe(FOE)), (1, 1)),
        8289 => assert_eq!((foe(FOE), foe(BEAR)), (1, 1)),
        8290 | 8356 => assert_eq!((foe(FOE), token(A, "Treasure")), (1, 1)),
        8291 | 8542 | 8544 => assert_eq!((p.life, b.life), (40, 38)),
        8292 => assert_eq!(plus("Serra Angel"), 2),
        8293 | 8427 | 8576 => assert_eq!(b.life, 38),
        8294 | 8585 => {
            if k == 8294 {
                assert_eq!(ex(ZOM), 1)
            } else {
                assert_eq!((foe(ZOM), p.life), (1, 42))
            }
        }
        8295 | 8484 => assert_eq!((l, h), (19, 1)),
        8296 | 8382 | 8416 | 8478 | 8479 | 8569 | 8573 | 8607 => return_bear(),
        8297 => assert_eq!(
            (p.life, b.life, pt(BEAR), pt(FOE)),
            (41, 39, (3, 3), (3, 3))
        ),
        8298 | 8444 => assert_eq!((hand("Shock"), ax(n)), (1, 1)),
        8299 => assert!(tap(FOE) && tap(FLY)),
        8300 | 8327 | 8368 | 8376 | 8551 | 8599 | 8639 => {
            assert_eq!((foe(FOE), yard(BEAR)), (1, 1))
        }
        8301 | 8409 | 8429 | 8629 => draw(),
        8303 => assert_eq!((dmg(), obj(FLY).damage), (1, 1)),
        8304 => assert_eq!((p.life, b.life), (41, 39)),
        8305 => {
            assert_eq!(ax(BEAR), 1);
            let end = next(g);
            assert_eq!(count(&end, &end.battlefield, BEAR), 1)
        }
        8306 => assert_eq!((foe(FOE), token(B, "Lander")), (1, 1)),
        8307 => assert_eq!((hand(BEAR), token(A, "Soldier")), (1, 1)),
        8308 => assert_eq!((yard(BEAR), yard("Bone Saw"), foe(FOE)), (1, 1, 1)),
        8309 => assert_eq!(b.life, 38),
        8310 => assert!(pt(BEAR) == (7, 7) && has(BEAR, Trample)),
        8311 | 8365 => assert_eq!((plus("Colossal Dreadmaw"), foe(FOE)), (1, 1)),
        8312 => assert_eq!(obj(BEAR).controller, A),
        8314 => assert_eq!(plus(OUT), 1),
        8316 | 8317 | 8318 => assert_eq!(plus(BEAR), 2),
        8319 => assert_eq!((h, j), (2, 5)),
        8320 | 8450 => assert_eq!(field(BEAR), 2),
        8321 => assert_eq!(plus("Shivan Dragon"), 2),
        8322 => assert_eq!(token(A, "Zombie"), 1),
        8323 => assert!(plus(BEAR) == 1 && protection(BEAR)),
        8324 => assert_eq!((foe(ROCK), token(A, "Food")), (1, 1)),
        8325 => assert_eq!((l, plus(BEAR)), (19, 2)),
        8326 => assert_eq!((foe(FOE), b.life), (1, 45)),
        8328 => assert_eq!((p.life, b.life), (36, 36)),
        8329 => {
            draw();
            assert_eq!(hand(BEAR) + hand("Storm Crow"), 1);
            assert_eq!(g.obj(*p.library.last().unwrap()).card.name, FLY);
        }
        8330 | 8434 => assert_eq!(dmg(), 2),
        8331 => assert_eq!((yard(BEAR), field(FOE)), (1, 1)),
        8332 => assert_eq!((p.life, b.life), (38, 38)),
        8335 => assert_eq!(token(A, "Goblin"), 2),
        8337 | 8417 | 8592 | 8631 => assert_eq!(foe(FLY), 1),
        8338 => assert_eq!((p.life, foe(FOE), foe("Mountain")), (37, 1, 1)),
        8339 => assert_eq!((ex(ROCK), token(B, "Spirit")), (1, 1)),
        8340 => assert_eq!((l, h, yard(BEAR)), (20, 1, 0)),
        8341 | 8512 => assert!(
            plus(BEAR) == 1
                && has(BEAR, Trample)
                && has(BEAR, Indestructible)
                && has(BEAR, Hexproof)
        ),
        8342 => assert_eq!((foe(FOE), token(A, "Planet")), (1, 1)),
        8343 => assert_eq!((l, f), (18, 18)),
        8344 => assert_eq!((foe(FOE), token(B, "Map")), (1, 2)),
        8345 => {
            assert!(obj(BEAR).controlled_since == g.turn && obj(FLY).controlled_since == g.turn)
        }
        8347 => assert_eq!((ex(FOE), token(A, "Gold")), (1, 1)),
        8348 => assert_eq!((h, token(A, "Glimmer")), (2, 1)),
        8349 => assert_eq!((foe(FLY), token(A, "Spider")), (1, 1)),
        8350 => assert_eq!(dmg(), 2),
        8352 | 8367 | 8377 | 8485 | 8572 => bounced(),
        8353 => assert_eq!((hand(BEAR), foe(FOE)), (1, 1)),
        8355 => assert_eq!(ctr(FOE, CounterKind::M1M1), 2),
        8359 => assert_eq!(obj(ROCK).controller, A),
        8360 => assert_eq!((foe(FOE), token(A, "Blood")), (1, 2)),
        8361 | 8449 | 8636 => assert_eq!(bh(FOE), 1),
        8362 | 8675 => assert_eq!(obj(BEAR).controller, B),
        8363 => assert_eq!((pt(BEAR), p.life), ((4, 2), 38)),
        8364 | 8545 | 8555 | 8637 | 8659 => assert_eq!(foe(ROCK), 1),
        8366 => assert_eq!((h, yard("Desolation Twin"), token(A, "Army")), (2, 1, 1)),
        8369 => assert!(
            plus(BEAR) == 1
                && pt(BEAR) == (4, 4)
                && !tap(BEAR)
                && g.characteristics(find(g, BEAR)).types.has_subtype("Doctor")
        ),
        8370 => assert_eq!(
            (l, b.library.len(), field(BEAR), field(ROCK)),
            (10, 10, 1, 1)
        ),
        8371 => assert_eq!((yard(BEAR), p.pool.total()), (1, 3)),
        8372 => assert_eq!((h, token(A, "Faerie")), (3, 1)),
        8373 => assert!(pt(BEAR) == (6, 2) && has(BEAR, Trample)),
        8374 => assert!(has(BEAR, Indestructible) && ax(n) == 1),
        8375 => assert_eq!(h, 2),
        8378 => assert_eq!(
            (bh(FOE), b.life, token(A, "Monk"), h, p.life),
            (1, 36, 2, 2, 44)
        ),
        8379 => assert_eq!(ex(ROCK), 1),
        8380 => assert_eq!((j, b.life), (2, 38)),
        8381 => assert_eq!((b.life, dmg()), (38, 2)),
        8384 => assert_eq!((bh(FOE), token(A, "Spirit")), (1, 1)),
        8385 => assert_eq!((pt(BEAR), token(A, "Citizen")), ((4, 4), 1)),
        8386 | 8412 | 8528 | 8628 | 8658 | 8676 => {
            assert!(has(FOE, CantBlock) || g.cant_block(find(g, FOE)))
        }
        8387 => assert_eq!((l, h, token(A, "Spawn")), (16, 1, 1)),
        8388 => assert_eq!(p.pool.total(), 7),
        8391 => assert_eq!((l, h), (18, 1)),
        8393 => assert_eq!((ax(n), ax("Giant Growth"), pt(FOE)), (1, 1, (7, 7))),
        8394 => assert_eq!((l, b.library.len(), yard(BEAR), foe(ROCK)), (21, 16, 0, 0)),
        8395 => assert!(
            pt(BEAR) == (5, 3) && has(BEAR, Trample) && token(B, "Role") + token(A, "Role") == 1
        ),
        8396 => assert_eq!((ax(BEAR), ex(ROCK)), (1, 1)),
        8397 => assert_eq!(token(A, "Robot"), 1),
        8399 => assert_eq!((yard(BEAR), dmg()), (1, 3)),
        8400 => assert_eq!((b.life, p.life, bh("Shock")), (38, 40, 1)),
        8401 => assert_eq!((token(A, "Zombie"), yard(BEAR), foe(FOE)), (6, 1, 1)),
        8403 => assert_eq!(pt(FOE), (3, 3)),
        8404 => assert_eq!((b.exile.len(), b.library.len()), (1, 14)),
        8405 => {
            assert!(tap(FOE));
            draw()
        }
        8406 => assert_eq!((foe(FOE), p.life), (1, 41)),
        8407 => assert_eq!(
            (b.exile.len(), tap(ROCK), obj(ROCK).controller),
            (1, true, A)
        ),
        8408 => {
            assert!(has(BEAR, Indestructible));
            draw()
        }
        8410 | 8456 | 8463 | 8593 | 8608 | 8612 => assert_eq!(ex(FOE), 1),
        8411 => assert_eq!(hand(BEAR), 3),
        8413 => assert_eq!((p.exile.len(), l, count(g, &p.library, BEAR)), (20, 1, 1)),
        8414 => assert_eq!((b.library.len(), b.graveyard.len()), (12, 3)),
        8415 => assert!(has(BEAR, Landwalk("Island".into()))),
        8418 => assert_eq!((foe("Mountain"), b.life), (1, 37)),
        8420 => assert_eq!((h, l, f), (1, 18, 12)),
        8421 => assert!(has(BEAR, Indestructible) && has(BEAR, Hexproof)),
        8422 => assert_eq!((j, b.library.len()), (2, 16)),
        8423 => assert_eq!((field(BEAR), token(A, "Shapeshifter")), (1, 1)),
        8424 => assert!(has(BEAR, DoubleStrike)),
        8425 => assert_eq!(dmg(), 3),
        8426 => assert_eq!((l, yard(BEAR)), (21, 0)),
        8428 => assert_eq!((b.life, h, l), (37, 1, 19)),
        8430 => assert!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller != g.obj(id).owner)
                .count()
                == 2
        ),
        8431 => assert_eq!((foe(FOE), token(B, "Ape")), (1, 1)),
        8432 => {
            assert!(has(BEAR, Haste));
            let e = next(g);
            assert_eq!(count(&e, &e.player(A).exile, BEAR), 1)
        }
        8433 => assert_eq!((h, l, p.graveyard.len()), (2, 16, 3)),
        8435 => assert_eq!((foe("Mountain"), h), (1, 1)),
        8436 => assert_eq!((b.life, h), (47, 1)),
        8437 => assert_eq!((plus(BEAR), l), (1, 19)),
        8438 => assert_eq!((b.life, token(B, "Treasure")), (38, 1)),
        8439 | 8518 => assert_eq!(plus(BEAR), 1),
        8440 | 8678 => assert_eq!((p.life, b.life), (41, 39)),
        8441 => assert_eq!((j, foe(FOE)), (4, 1)),
        8442 => {
            assert!(has(MULTI, DoubleStrike));
            draw()
        }
        8443 => assert_eq!((hand(BEAR), field("Forest")), (1, 3)),
        8445 => assert_eq!((dmg(), b.life), (3, 37)),
        8446 => assert_eq!(plus(BEAR), 2),
        8447 | 8509 | 8654 => assert_eq!(pt(BEAR), (4, 3)),
        8448 => assert_eq!(ex(MULTI), 1),
        8451 => assert_eq!(
            (pt(BEAR), tap(BEAR), pt("Grizzly Bears")),
            ((4, 2), false, (4, 2))
        ),
        8452 => assert_eq!((foe(FOE), token(B, "Frog")), (1, 1)),
        8453 => assert_eq!((tap(FOE), stun(FOE), h), (true, 1, 1)),
        8454 => assert_eq!((h, l, p.pool.total()), (1, 17, 5)),
        8455 => assert_eq!((ex(FOE), token(B, "Bird")), (1, 1)),
        8457 => assert_eq!((foe(ROCK), h), (1, 1)),
        8458 => assert_eq!((h, l), (3, 17)),
        8459 => assert_eq!(
            (field(FLY), field(BEAR), count(g, &p.library, BEAR)),
            (1, 0, 2)
        ),
        8460 => assert_eq!((h, ax(n)), (1, 1)),
        8461 => assert_eq!(p.life, 42),
        8462 => assert_eq!(hand(MULTI), 1),
        8464 => assert_eq!((foe(FOE), yard(BEAR)), (1, 1)),
        8465 => assert!(g
            .legal_actions_of_card(A, p.graveyard[0])
            .iter()
            .any(|a| matches!(a, Action::Cast { .. }))),
        8466 => assert_eq!((ax("Giant Growth"), pt(FOE)), (1, (10, 10))),
        8468 | 8574 => assert_eq!((foe(ROCK), foe("Glorious Anthem")), (1, 1)),
        8469 => {
            assert_eq!(field(BEAR), 2);
            assert_eq!(token(A, "Bear"), 1);
        }
        8471 => assert!(has(BEAR, Indestructible) && token(A, "Servo") == 1),
        8472 => assert_eq!((field("Bone Saw"), token(A, "Powerstone")), (1, 1)),
        8473 => assert_eq!((foe(FOE), yard(FOE)), (1, 1)),
        8474 => assert_eq!((bh("Shock"), p.life, h), (1, 40, 1)),
        8475 => assert_eq!(pt(BEAR), (5, 5)),
        8476 => dead(),
        8477 => assert_eq!((hand(BEAR), h), (1, 2)),
        8480 => assert_eq!((hand(BEAR), p.life), (1, 44)),
        8481 => dead(),
        8482 => assert_eq!((l, token(A, "Human")), (19, 1)),
        8486 => assert!(tap(FLY)),
        8487 => assert_eq!((pt(FOE), yard(BEAR)), ((2, 2), 1)),
        8489 => assert_eq!((l, f), (19, 12)),
        8491 => assert_eq!((foe("Mountain"), b.life), (1, 39)),
        8492 | 8571 => assert_eq!(dmg(), 2),
        8493 => assert_eq!(foe("Mountain"), 1),
        8494 => {
            assert!(tap(FOE) && has(FOE, SkipNextUntap));
            draw()
        }
        8495 => assert_eq!((pt(BEAR), pt(FOE)), ((2, 4), (2, 4))),
        8496 => assert_eq!((ax(BEAR), token(A, "Zombie")), (1, 1)),
        8497 => assert!(pt(BEAR) == (4, 2) && has(BEAR, Trample)),
        8498 => assert!(pt(BEAR) == (3, 3) && has(BEAR, Hexproof) && token(A, "Role") == 1),
        8500 => assert_eq!(hand("Think Twice"), 1),
        8501 | 8553 => assert!(tap(FOE) && has(FOE, SkipNextUntap)),
        8503 => assert_eq!(pt(BEAR), (5, 5)),
        8504 => assert_eq!(hand("Forgotten Cave"), 1),
        8506 => assert_eq!(foe(FLY), 1),
        8507 => {
            assert_eq!((foe(FOE), token(A, "Warrior")), (1, 2));
            let e = next(g);
            assert_eq!(e.battlefield.len(), 10)
        }
        8510 => assert_eq!((b.life, hand("Shock")), (37, 1)),
        8511 => assert_eq!(dmg(), 1),
        8513 => assert!(pt(BEAR) == (4, 2) && has(BEAR, Lifelink) && has(BEAR, Indestructible)),
        8514 => assert_eq!((foe(FOE), j, b.life), (1, 2, 37)),
        8515 => assert_eq!((h, ctr(BEAR, CounterKind::M1M1)), (2, 1)),
        8516 => assert_eq!((pt(BEAR), pt(FOE)), ((6, 2), (0, 4))),
        8517 => assert_eq!(foe("Mountain"), 1),
        8519 => assert!(g
            .obj(*p.library.last().unwrap())
            .def
            .types
            .has(mtg_engine::card::CardType::Land)),
        8520 => {
            assert_eq!(obj(BEAR).controlled_since, g.turn);
            draw()
        }
        8521 => assert_eq!(obj(ROCK).controller, A),
        8523 => assert_eq!((h, j), (3, 6)),
        8524 => assert_eq!((ax(BEAR), hand(BEAR)), (1, 1)),
        8525 => assert_eq!((hand(BEAR), ax(n)), (1, 1)),
        8526 => assert_eq!((foe(ROCK), token(A, "Lander")), (1, 1)),
        8527 | 8566 | 8595 => assert_eq!(j, 1),
        8530 => assert_eq!((j, token(A, "Pest")), (2, 1)),
        8531 => assert!(tap(FOE) && has(FOE, SkipNextUntap) && tap(FLY) && has(FLY, SkipNextUntap)),
        8532 => assert_eq!((yard("Holy Strength"), field(FOE)), (1, 1)),
        8533 => assert_eq!(b.life, 37),
        8534 => assert!(h == 3 && [BEAR, ROCK, FLY, "Court Cleric"].into_iter().all(tap)),
        8535 => assert!(h == 2 && g.obj(p.hand[0]).card.name != g.obj(p.hand[1]).card.name),
        8537 => assert_eq!(pt(FOE), (4, 1)),
        8539 => assert_eq!(p.life, 40),
        8541 => assert_eq!(b.life, 38),
        8543 => assert!(
            obj(FOE).controller == A && !tap(FOE) && has(FOE, Haste) && token(A, "Powerstone") == 1
        ),
        8546 => assert_eq!((j, b.life, foe(FOE)), (4, 39, 1)),
        8547 | 8565 => {
            assert_eq!(field(OUT), 1);
            draw()
        }
        8548 => assert_eq!(j, 2),
        8549 => assert_eq!(
            (h, l, hand(BEAR), hand("Storm Crow"), hand(FLY)),
            (3, 17, 1, 1, 1)
        ),
        8550 => {
            assert!(has("Island", Shroud));
            draw()
        }
        8554 => assert_eq!(obj(BEAR).controlled_since, g.turn),
        8556 => assert_eq!((foe(ROCK), token(A, "Treasure")), (1, 1)),
        8557 => assert_eq!((foe(FOE), p.life, b.life), (1, 41, 39)),
        8558 => assert_eq!((foe(FOE), yard("Cantor of the Refrain")), (1, 1)),
        8561 => {
            assert_eq!(pt(BEAR), (3, 2));
            let e = next(g);
            assert_eq!(count(&e, &e.player(A).graveyard, BEAR), 2)
        }
        8562 => assert_eq!(ex("Mana Confluence"), 2),
        8567 | 8665 => assert!(pt(BEAR) == (4, 4) && has(BEAR, Flying)),
        8568 => assert_eq!(pt(BEAR), (4, 4)),
        8570 | 8616 => assert_eq!((tap(FOE), stun(FOE)), (true, 3)),
        8575 => assert_eq!((ax("Giant Growth"), pt(FOE)), (1, (7, 7))),
        8577 | 8624 => assert_eq!((pt(FOE), h), ((0, 4), 1)),
        8578 => assert_eq!((foe(FOE), token(B, "Human")), (1, 1)),
        8579 => assert_eq!((plus(BEAR), foe(ZOM)), (1, 1)),
        8581 => assert_eq!(
            (tap(FOE), tap(FLY), stun(FOE), stun(FLY)),
            (true, true, 1, 1)
        ),
        8582 => assert_eq!(foe(FLY), 1),
        8583 => assert_eq!((h, l, hand(BEAR)), (2, 16, 1)),
        8584 => assert_eq!(p.life, 44),
        8586 => assert_eq!((pt(BEAR), h), ((3, 3), 1)),
        8587 => assert_eq!((b.library.len(), b.graveyard.len()), (11, 4)),
        8588 => dead(),
        8590 => assert_eq!((l, p.graveyard.len()), (15, 6)),
        8591 => assert_eq!((foe(FOE), token(A, "Food")), (1, 1)),
        8594 => assert_eq!((l, h), (18, 2)),
        8596 => assert_eq!((token(A, "Food"), foe(FOE), yard(BEAR)), (3, 1, 1)),
        8597 => {
            assert!(protection(BEAR));
            draw()
        }
        8598 => assert_eq!((bh(FOE), h), (1, 1)),
        8600 => assert_eq!(
            (h, hand(FLY), yard(BEAR), yard("Storm Crow"), l),
            (1, 1, 1, 1, 17)
        ),
        8601 => assert_eq!((field(BEAR), foe(FOE), token(A, "Food")), (1, 1, 1)),
        8602 => {
            assert_eq!((ax(n), b.library.len(), l), (1, 15, 20));
            let permanents = |who| {
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == who)
                    .count()
            };
            assert_eq!((h + permanents(A), j + permanents(B)), (15, 4));
            // Seat B is the bot during client replay and plays every land it drew.
            assert_eq!((permanents(A), permanents(B)), (2, 4));
            assert!(g.battlefield.iter().all(|&id| g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Land)));
            assert_eq!((p.graveyard.len(), b.graveyard.len()), (0, 0));
        }
        8604 => assert_eq!((l, h), (19, 1)),
        8605 => assert_eq!((pt(BEAR), h), ((5, 5), 1)),
        8609 => assert_eq!((foe(ZOM), obj(BEAR).damage), (1, 2)),
        8610 => assert_eq!(p.life, 42),
        8611 => assert_eq!((foe("Shock"), token(A, "Army")), (1, 1)),
        8613 => assert_eq!((p.life, pt(FOE)), (38, (2, 2))),
        8614 => {
            draw();
            assert_eq!(hand("Island"), 1)
        }
        8615 | 8621 => assert_eq!(foe("Glorious Anthem"), 1),
        8617 => assert_eq!((p.life, token(A, "Wizard"), ax(n)), (39, 1, 1)),
        8618 => assert_eq!((h, l), (0, 20)),
        8619 => assert_eq!((yard(ROCK), field("Bone Saw")), (1, 1)),
        8620 => assert_eq!((yard(BEAR), p.life, b.life, h), (1, 43, 35, 3)),
        8622 => dead(),
        8623 => assert_eq!(pt(BEAR), (4, 4)),
        8625 => assert!(has(BEAR, Lifelink)),
        8627 => assert_eq!((j, b.life, foe(FOE)), (2, 39, 1)),
        8630 => assert_eq!(obj("Bone Saw").attached_to, Some(find(g, BEAR))),
        8633 => assert_eq!((plus(BEAR), plus(FLY), tap(BEAR)), (1, 1, false)),
        8634 => assert_eq!((hand(BEAR), plus(BEAR)), (1, 2)),
        8635 => assert_eq!((l, f, p.graveyard.len(), ax(n)), (18, 12, 1, 1)),
        8640 => assert!(
            field(BEAR) == 2
                && g.battlefield
                    .iter()
                    .any(|&id| g.obj(id).counters.get(&CounterKind::P1P1) == Some(&2))
        ),
        8641 => assert_eq!((foe("Shock"), j), (1, 2)),
        8642 => return_bear(),
        8643 => assert_eq!((foe(FOE), token(A, "Faerie")), (1, 1)),
        8644 => assert_eq!((hand(BEAR), foe(FOE)), (1, 1)),
        8645 => assert_eq!((h, l), (3, 18)),
        8646 => assert_eq!(p.life, 43),
        8647 => assert_eq!((hand(MULTI), ax(n)), (1, 1)),
        8648 => {
            assert_eq!(pt("Plains"), (3, 3));
            draw()
        }
        8649 => assert_eq!((h, plus(BEAR)), (3, 2)),
        8650 => assert_eq!(j, 0),
        8651 => {
            assert_eq!(ex(FOE), 1);
            let e = next(g);
            assert_eq!(count(&e, &e.battlefield, FOE), 1)
        }
        8652 => assert_eq!(b.life, 36),
        8655 => assert_eq!((h, token(A, "Citizen")), (1, 1)),
        8656 => {
            bounced();
            assert_eq!(h, 2)
        }
        8657 => assert!(pt(BEAR) == (4, 4) && has(BEAR, Flying) && has(BEAR, Hexproof)),
        8662 => assert_eq!((pt(BEAR), foe(ZOM)), ((4, 4), 1)),
        8663 => assert_eq!(pt(BEAR), (7, 7)),
        8668 => {
            assert_eq!(pt(FOE), (1, 1));
            let mut h = g.clone();
            let card = p.graveyard[0];
            let a = h
                .legal_actions_of_card(A, card)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("graveyard activation");
            submit(&mut h, a);
            settle(&mut h);
            assert_eq!(count(&h, &h.player(A).exile, n), 1);
            assert_eq!(stats(&h, find(&h, BEAR)), (3, 3));
        }
        8669 => assert_eq!((p.life, h), (40, 1)),
        8670 => assert_eq!((b.library.len(), foe(ROCK), h), (16, 0, 1)),
        8671 => assert_eq!((pt(BEAR), pt("Grizzly Bears")), ((3, 3), (3, 3))),
        8672 => assert_eq!(field(OUT), 1),
        8673 => assert!(obj(FOE).controller == A && !tap(FOE) && has(FOE, Haste)),
        8674 => assert!(field(BEAR) == 1 && tap(BEAR)),
        8677 => assert!(tap(FOE)),
        8564 => assert_eq!(
            (
                h,
                hand(FLY),
                hand("Island"),
                yard(BEAR),
                yard("Storm Crow"),
                l
            ),
            (2, 1, 1, 1, 1, 16)
        ),
        8632 => assert_eq!((foe(FOE), b.life), (1, 38)),
        _ => panic!("missing spell contract {k}"),
    }
}
