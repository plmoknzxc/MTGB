use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::{Step, Zone};
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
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
fn count(g: &Game, zone: &[ObjectId], n: &str) -> usize {
    zone.iter().filter(|&&id| g.obj(id).card.name == n).count()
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
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a)
    }
    panic!("stalled {:?}", g.pending())
}
fn settle(g: &mut Game) {
    until(g, |s| {
        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
    })
}
// Independent boards vary one condition at a time, keeping the UI fixture intact.
fn alternate(r: &Value, update: impl FnOnce(&mut Value)) -> Game {
    let mut fx = r["fixture"].clone();
    update(&mut fx["players"]);
    mtg_engine::scenario::build(
        &mut practice::catalog_db(&[]),
        &serde_json::from_value(fx).unwrap(),
    )
    .unwrap()
}

fn edge(r: &Value) {
    let n = name(r);
    match n {
        "Slipstream Eel" => {
            let mut h = alternate(r, |ps| {
                ps[0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(BEAR));
                ps[1]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|x| x != "Island")
            });
            cast(&mut h, n, None);
            turn(&mut h);
            let eel = find(&h, n);
            assert!(!h.can_attack(eel, Target::Player(B)));
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(h
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(eel, Target::Player(B))]
                    }
                )
                .is_err());
            let play = practice::bot(&h, A);
            assert!(
                matches!(play,Action::DeclareAttackers{attackers} if attackers==vec![(find(&h,BEAR),Target::Player(B))])
            );
        }
        "Nighthawk Scavenger" => {
            let mut h = alternate(r, |ps| {
                ps[0]["graveyard"] = ps[1]["graveyard"].take();
                ps[1]["graveyard"] = json!([]);
            });
            cast(&mut h, n, None);
            assert_eq!(stats(&h, find(&h, n)), (1, 3))
        }
        "Moldervine Cloak" => {
            let mut h = alternate(r, |ps| {
                ps[0]["hand"] = json!([]);
                ps[0]["graveyard"] = json!([n]);
            });
            let len = h.player(A).library.len();
            let cloak = h.player(A).graveyard[0];
            until(&mut h, |s| {
                matches!(
                    s.pending(),
                    Decision::PickCards {
                        purpose: mtg_engine::decision::Purpose::Dredge,
                        ..
                    }
                )
            });
            let mut no = h.clone();
            submit(&mut no, Action::PickCards { cards: vec![] });
            main(&mut no, A);
            assert_eq!(no.player(A).library.len(), len - 1);
            assert_eq!(no.player(A).graveyard, vec![cloak]);
            submit(&mut h, Action::PickCards { cards: vec![cloak] });
            main(&mut h, A);
            assert_eq!(h.player(A).library.len(), len - 2);
            assert_eq!(count(&h, &h.player(A).graveyard, "Plains"), 2);
            assert_eq!(count(&h, &h.player(A).hand, n), 1)
        }
        "Insatiable Gorgers" => {
            let mut h = alternate(r, |ps| {
                ps[0]["battlefield"] = json!([
                    "Pulsating Illusion",
                    "Forest",
                    "Forest",
                    "Forest",
                    "Mountain"
                ]);
            });
            let id = find(&h, "Pulsating Illusion");
            assert!(!h
                .legal_actions_of_card(A, h.player(A).hand[0])
                .iter()
                .any(|a| matches!(a, Action::Cast { .. })));
            let act = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, act);
            until(&mut h, |s| s.cast_window().is_some());
            let card = h.cast_window().unwrap().card;
            assert_eq!(h.obj(card).card.name, n);
            let mut no = h.clone();
            submit(&mut no, Action::Pass);
            settle(&mut no);
            assert_eq!(count(&no, &no.player(A).graveyard, n), 1);
            let play = practice::bot(&h, A);
            assert!(matches!(play,Action::Cast{card:x,..} if x==card));
            submit(&mut h, play);
            settle(&mut h);
            assert_eq!(stats(&h, find(&h, n)), (5, 3))
        }
        _ => (),
    }
}
pub(super) fn check(mut g: Game, r: &Value) {
    edge(r);
    prepare(&mut g, r);
    let src = g.player(A).hand[0];
    let i = idx(r) - 5299;
    if i == 13 {
        let mut h = g.clone();
        let a = h
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.bestow))
            .unwrap();
        submit(&mut h, a);
        settle(&mut h);
        assert_eq!(stats(&h, find(&h, BEAR)), (6, 4));
    }
    if i == 52 {
        let mut h = g.clone();
        let ally = find(&h, BEAR);
        attack(&mut h, &[ally]);
        until(&mut h, |x| {
            x.legal_actions_of_card(A, src)
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
        });
        let action = h
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
            .unwrap();
        submit(&mut h, action);
        settle(&mut h);
        let raphael = find(&h, name(r));
        assert_eq!(count(&h, &h.player(A).hand, BEAR), 1);
        assert!(h.obj(raphael).tapped && kw(&h, raphael, Keyword::DoubleStrike));
    }
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    if i == 54 {
        let mut h = g.clone();
        until(&mut h, |x| {
            matches!(x.pending(), Decision::Priority { player: B })
        });
        let counter = *h
            .player(B)
            .hand
            .iter()
            .find(|&&x| h.obj(x).card.name == "Counterspell")
            .unwrap();
        let action = h
            .legal_actions_of_card(B, counter)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap();
        submit(&mut h, action);
        settle(&mut h);
        assert_eq!(h.obj(find(&h, name(r))).controller, A);
        assert_eq!(count(&h, &h.player(B).graveyard, "Counterspell"), 1)
    }
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            assert_eq!(g.obj(find(&g, name(r))).controller, A);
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
    if matches!(idx(r), 5306 | 5319 | 5342) {
        return m.choices.iter().position(|choice| {
            choice
                .key
                .strip_prefix("card:")
                .and_then(|x| x.parse::<u32>().ok())
                .is_some_and(|x| {
                    let object = g.obj(ObjectId(x - 1));
                    object.controller == B
                        && object.card.name
                            == if idx(r) == 5342 {
                                "Llanowar Elves"
                            } else {
                                "Island"
                            }
                })
        });
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    if idx(r) == 5318 {
        let commander = find(g, BEAR);
        g.seat.commanders.push((A, commander));
        g.seat.tax.insert(commander, 2);
    }
    if matches!(idx(r), 5299 | 5336 | 5337 | 5364) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
}
fn main(g: &mut Game, who: PlayerId) {
    until(g, |h| {
        h.active == who
            && h.step == Step::Main1
            && h.stack.is_empty()
            && matches!(h.pending(),Decision::Priority{player}if player==who)
    })
}
fn turn(g: &mut Game) {
    main(g, B);
    main(g, A)
}
fn attack(g: &mut Game, xs: &[ObjectId]) {
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: xs.iter().map(|&x| (x, Target::Player(B))).collect(),
        },
    );
    settle(g)
}
fn cast(g: &mut Game, n: &str, target: Option<ObjectId>) {
    let who = g.pending().player().unwrap();
    let id = *g
        .player(who)
        .hand
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .expect(n);
    submit(
        g,
        Action::cast(id, target.into_iter().map(Target::Object).collect()),
    );
    settle(g)
}
pub(super) fn activate(mut g: Game, r: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    use super::super::stride_tests::tap::replay;
    let i = idx(r) - 5299;
    if i == 13 {
        let mut row = r.clone();
        row["case"] = r["seq"].clone();
        super::super::stride_tests::passive::attached::activate(g, &row, frames, replies);
        return;
    }
    if !matches!(i, 0 | 4 | 23 | 24 | 65 | 71) {
        return;
    }
    let src = g.player(A).hand[0];
    if i == 24 {
        let a = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|x| matches!(x, Action::Activate { .. }))
            .unwrap();
        let a = replay(&g, r, Zone::Hand, a, frames, replies);
        submit(&mut g, a);
        until(&mut g, |h| {
            matches!(h.pending(), Decision::PickCards { .. })
        });
        let Decision::PickCards { options, .. } = g.pending() else {
            unreachable!()
        };
        assert_eq!(options.len(), 1);
        assert_eq!(g.obj(options[0]).card.name, BEAR);
        submit(&mut g, Action::PickCards { cards: options });
        settle(&mut g);
        assert_eq!(count(&g, &g.player(A).hand, BEAR), 1);
        assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
        return;
    }
    submit(&mut g, Action::cast(src, vec![]));
    settle(&mut g);
    turn(&mut g);
    let id = find(&g, name(r));
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| match a {
            Action::Activate { choices, .. } => match i {
                0 | 65 => true,
                4 => choices.targets == vec![vec![Target::Object(find(&g, ROCK))]],
                23 | 71 => {
                    choices.targets == vec![vec![Target::Object(find(&g, BEAR))]]
                        && (i != 23 || choices.sacrifice == vec![find(&g, ROCK)])
                }
                _ => false,
            },
            _ => false,
        })
        .expect(name(r));
    let a = replay(&g, r, Zone::Battlefield, a, frames, replies);
    submit(&mut g, a);
    settle(&mut g);
    if i == 0 || i == 65 {
        assert_eq!(g.obj(id).counters.get(&CounterKind::P1P1), Some(&1));
        assert!(
            g.obj(id).tapped
                && kw(
                    &g,
                    id,
                    if i == 0 {
                        Keyword::Lifelink
                    } else {
                        Keyword::Trample
                    }
                )
        )
    } else {
        let host = find(&g, if i == 4 { ROCK } else { BEAR });
        assert_eq!(g.obj(id).attached_to, Some(host));
        match i {
            4 => {
                assert_eq!(stats(&g, host), (4, 1));
                assert!(kw(&g, host, Keyword::Changeling))
            }
            23 => {
                assert_eq!(stats(&g, host), (6, 4));
                assert_eq!(count(&g, &g.player(A).graveyard, ROCK), 1)
            }
            71 => {
                assert!(kw(&g, host, Keyword::Flying));
                assert!(g
                    .card_view(host)
                    .keywords
                    .iter()
                    .any(|k| matches!(k,Keyword::Ward(c) if c.mana.generic==4)))
            }
            _ => unreachable!(),
        }
    }
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r) - 5299;
    let n = name(r);
    let id = find(g, n);
    assert_eq!(g.obj(id).controller, A);
    let bear = || find(g, BEAR);
    let foe = || find(g, FOE);
    let crow = || find(g, "Storm Crow");
    let source = |k| assert!(kw(g, id, k), "{n}");
    let host = || g.obj(id).attached_to.expect("attached");
    let mut h = g.clone();
    match i {
        0 | 65 => {
            let k = if i == 0 { Lifelink } else { Trample };
            assert!(kw(g, bear(), k.clone()) && !kw(g, id, k))
        }
        1 => {
            assert!(kw(g, bear(), Melee));
            turn(&mut h);
            attack(&mut h, &[id, bear()]);
            assert_eq!(stats(&h, bear()), (3, 3));
            assert_eq!(stats(&h, id), (5, 5))
        }
        2 => {
            turn(&mut h);
            let can = h.attack_candidates();
            assert!(can.contains(&id) && can.contains(&find(g, ROCK)) && !can.contains(&bear()))
        }
        3 => {
            assert_eq!(stats(g, bear()), (3, 3));
            assert!(kw(g, bear(), Vigilance));
            attack(&mut h, &[bear()]);
            assert!(!h.obj(bear()).tapped)
        }
        4 | 23 | 71 => assert!(g.obj(id).attached_to.is_none()),
        5 => assert_eq!(stats(g, find(g, ROCK)), (2, 2)),
        6 => {
            source(Hexproof);
            main(&mut h, B);
            assert!(h.must_attack(crow()));
            assert!(!g.must_attack(bear()))
        }
        7 | 20 => {
            let t = host();
            assert_eq!(g.obj(t).owner, B);
            assert_eq!(g.obj(t).controller, A)
        }
        8 => {
            source(Indestructible);
            assert!(kw(g, find(g, "Arbaaz Mir"), Indestructible));
            assert!(!kw(g, find(g, "Forest"), Indestructible))
        }
        9 => {
            for c in [id, crow(), bear()] {
                assert!(kw(g, c, DoubleStrike));
                assert!(g.must_attack(c))
            }
        }
        10 | 17 => {
            let land = find(g, if i == 10 { "Mana Confluence" } else { "Island" });
            if !g.obj(land).tapped {
                let a = g.legal_mana_actions(A, &|x| x == land).remove(0);
                submit(&mut h, a)
            }
            assert!(h.obj(land).tapped);
            turn(&mut h);
            assert!(h.obj(land).tapped);
            assert!(!h.obj(find(g, "Forest")).tapped)
        }
        11 => {
            assert!(g.cant_block(crow()) && g.cant_block(bear()))
        }
        12 | 52 => {
            assert!(!kw(g, bear(), DoubleStrike));
            attack(&mut h, &[bear()]);
            assert!(kw(&h, bear(), DoubleStrike) && !kw(&h, id, DoubleStrike))
        }
        13 => {
            assert_eq!(stats(g, id), (4, 2));
            source(Flash)
        }
        14 => {
            assert_eq!(stats(g, id), (1, 1));
            source(Flying);
            assert_eq!(
                g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
                9
            )
        }
        15 | 30 => {
            let attacker = if i == 15 { id } else { bear() };
            turn(&mut h);
            attack(&mut h, &[attacker]);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            let block = |xs: Vec<ObjectId>| Action::DeclareBlockers {
                blocks: xs.into_iter().map(|x| (x, attacker)).collect(),
            };
            assert!(h.clone().submit(B, block(vec![foe(), crow()])).is_err());
            assert!(h.clone().submit(B, block(vec![foe()])).is_ok());
            assert!(h.submit(B, block(vec![crow()])).is_ok())
        }
        16 | 35 => {
            let saw = find(g, "Bone Saw");
            let a = g
                .legal_actions_of_card(A, saw)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, a);
            settle(&mut h);
            assert_eq!(stats(&h, id), (4, if i == 16 { 3 } else { 1 }))
        }
        18 | 62 => {
            turn(&mut h);
            let ring = find(g, "Sol Ring");
            assert!(!h.obj(ring).tapped);
            assert!(h.legal_mana_actions(A, &|x| x == ring).is_empty())
        }
        19 => assert_eq!(stats(g, bear()), (4, 4)),
        21 => {
            source(Myriad);
            assert!(kw(g, find(g, ROCK), Myriad))
        }
        22 => {
            source(Shadow);
            assert!(!g.can_block(find(g, "Soltari Foot Soldier"), id));
            assert!(g.can_block(find(g, "Dauthi Slayer"), id))
        }
        24 => assert!(!g.can_block(foe(), id)),
        25 => {
            attack(&mut h, &[bear()]);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                &mut h,
                Action::DeclareBlockers {
                    blocks: vec![(foe(), bear())],
                },
            );
            until(&mut h, |s| s.obj(foe()).damage > 0);
            assert_eq!(h.obj(foe()).damage, 2);
            assert!(h.battlefield.contains(&bear()));
            assert_eq!(h.obj(bear()).damage, 0)
        }
        26 => {
            turn(&mut h);
            let mut group = h.clone();
            attack(&mut h, &[id]);
            attack(&mut group, &[id, bear()]);
            assert!(!h.can_block(foe(), id));
            assert!(group.can_block(foe(), id))
        }
        27 => {
            source(Defender);
            assert_eq!(stats(g, id), (4, 4))
        }
        28 => {
            source(Hexproof);
            assert_eq!(stats(g, id), (2, 2))
        }
        29 => assert_eq!(stats(g, id), (1, 4)),
        31 => {
            assert!(!g.can_block(find(g, "Ornithopter"), id));
            assert!(g.can_block(foe(), id))
        }
        32 => {
            turn(&mut h);
            cast(&mut h, "Bone Saw", None);
            assert_eq!(stats(&h, id), (2, 3));
            attack(&mut h, &[id]);
            assert_eq!(h.player(A).pool.counts(), [0, 0, 0, 2, 0, 0]);
            until(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(A).pool.counts(), [0; 6]);
            main(&mut h, B);
            assert_eq!(stats(&h, id), (1, 2))
        }
        33 => {
            assert_eq!(host(), crow());
            let ty = &g.characteristics(host()).types;
            assert!(ty.has_subtype("Spirit") && !ty.has_subtype("Bird"));
            assert!(g.cant_block(host()));
            main(&mut h, B);
            assert!(!h.attack_candidates().contains(&host()))
        }
        34 => {
            assert_eq!(host(), bear());
            assert_eq!(stats(g, bear()), (3, 3));
            assert!(kw(g, bear(), Lifelink) && kw(g, bear(), Flying))
        }
        36 => {
            turn(&mut h);
            attack(&mut h, &[id]);
            assert_eq!(stats(&h, id), (2, 1))
        }
        37 => {
            assert_eq!(
                g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
                5
            );
            turn(&mut h);
            cast(&mut h, BEAR, None);
            assert_eq!(
                h.battlefield.iter().filter(|&&x| h.obj(x).tapped).count(),
                1
            )
        }
        38 => {
            assert!(!g.can_block(foe(), bear()));
            assert!(g.can_block(foe(), id))
        }
        39 => {
            source(Flash);
            let wolf = find(g, "Young Wolf");
            assert!(kw(g, wolf, Trample));
            assert_eq!(stats(g, wolf), (2, 2))
        }
        40 | 66 => {
            turn(&mut h);
            assert!(h.must_attack(id));
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(h
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            attack(&mut h, &[id]);
            if i == 66 {
                assert_eq!(h.player(B).graveyard.len(), 2)
            }
        }
        41 => {
            submit(&mut h, Action::Pass);
            let shock = h.player(B).hand[1];
            assert!(h
                .check_action(B, &Action::cast(shock, vec![Target::Player(A)]))
                .is_err());
            assert!(h
                .check_action(B, &Action::cast(shock, vec![Target::Player(B)]))
                .is_ok())
        }
        42 | 46 => {
            main(&mut h, B);
            let land = h.player(B).hand[0];
            submit(
                &mut h,
                Action::PlayLand {
                    card: land,
                    back: false,
                },
            );
            settle(&mut h);
            for card in [ROCK, "Raging Goblin"] {
                cast(&mut h, card, None)
            }
            for card in ["Forest", ROCK, "Raging Goblin"] {
                let x = *h
                    .battlefield
                    .iter()
                    .find(|&&x| h.obj(x).controller == B && h.obj(x).card.name == card)
                    .unwrap();
                assert!(h.obj(x).tapped)
            }
        }
        43 => {
            let elf = find(g, "Llanowar Elves");
            assert_eq!(host(), elf);
            assert!(kw(g, elf, CantAttackOrBlock));
            assert!(!g.can_block(elf, bear()));
            main(&mut h, B);
            assert!(!h.attack_candidates().contains(&elf));
            assert!(h.legal_mana_actions(B, &|x| x == elf).is_empty())
        }
        44 => {
            turn(&mut h);
            assert!(!kw(&h, id, Flying));
            cast(&mut h, "Giant Growth", Some(id));
            assert!(kw(&h, id, Flying))
        }
        45 => {
            let other = find(g, "Changeling Outcast");
            assert_eq!(stats(g, other), (3, 3));
            assert!(kw(g, other, Haste))
        }
        47 => {
            assert_eq!(count(g, &g.player(A).exile, BEAR), 1);
            assert!(g.player(A).graveyard.is_empty())
        }
        48 => {
            assert_eq!(host(), bear());
            assert_eq!(stats(g, bear()), (5, 5))
        }
        49 => {
            assert_eq!(stats(g, id), (5, 3));
            for k in [Flying, Lifelink, Deathtouch] {
                source(k)
            }
        }
        50 => {
            source(Extort);
            assert!(kw(g, bear(), Extort));
            turn(&mut h);
            let card = h.player(A).hand[0];
            submit(&mut h, Action::cast(card, vec![]));
            until(&mut h, |x| x.stack.len() == 3);
            for _ in 0..2 {
                until(&mut h, |x| {
                    !matches!(x.pending(), Decision::Priority { .. })
                });
                assert!(
                    matches!(h.pending(), Decision::PickOptions { .. }),
                    "{:?}",
                    h.pending()
                );
                submit(&mut h, Action::PickOptions { picks: vec![0] });
            }
            settle(&mut h);
            assert_eq!((h.player(A).life, h.player(B).life), (42, 38))
        }
        51 => {
            assert!(!kw(g, id, Hexproof));
            for x in [bear(), find(g, "Forest")] {
                assert!(kw(g, x, Hexproof))
            }
        }
        53 => {
            assert_eq!(count(g, &g.battlefield, n), 2);
            assert_eq!(stats(g, id), (3, 1))
        }
        54 => assert!(g
            .card_view(id)
            .keywords
            .iter()
            .any(|k| matches!(k, Protection(_) | ProtectionFrom(..)))),
        55 | 68 => {
            turn(&mut h);
            until(&mut h, |s| {
                s.active == B
                    && s.step == Step::Main1
                    && matches!(s.pending(), Decision::Priority { player: A })
            });
            let card = if i == 55 { ROCK } else { BEAR };
            cast(&mut h, card, None);
            assert_eq!(h.obj(find(&h, card)).controller, A)
        }
        56 | 57 => {
            assert!(!g.can_block(foe(), id) && g.can_block(crow(), id));
            assert_eq!(g.can_block(find(g, "Giant Spider"), id), i == 56);
            if i == 56 {
                turn(&mut h);
                attack(&mut h, &[id, bear()]);
                assert_eq!(stats(&h, bear()), (3, 2))
            } else {
                source(Hexproof)
            }
        }
        58 => {
            turn(&mut h);
            assert!(h.can_attack(id, Target::Player(B)));
            attack(&mut h, &[id])
        }
        59 => {
            assert_eq!(stats(g, id), (8, 8));
            assert_eq!(stats(g, find(g, "Winged Sliver")), (2, 2));
            source(Flying)
        }
        60 => {
            assert_eq!(stats(g, id), (40, 40));
            turn(&mut h);
            let ex = h.player(A).graveyard[0];
            let a = h
                .legal_actions_of_card(A, ex)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .unwrap();
            submit(&mut h, a);
            settle(&mut h);
            assert!(h
                .player(A)
                .exile
                .iter()
                .any(|&x| h.obj(x).moved_from == Some(ex)));
            assert!(h
                .battlefield
                .iter()
                .any(|&x| h.obj(x).token && kw(&h, x, Haste) && stats(&h, x) == (40, 40)))
        }
        61 => assert_eq!(stats(g, id), (4, 4)),
        63 => {
            assert_eq!(stats(g, id), (4, 4));
            let t = &g.characteristics(id).types;
            assert!(
                t.has_subtype("Synth")
                    && t.has_subtype("Beast")
                    && t.has(mtg_engine::card::CardType::Artifact)
            )
        }
        64 => {
            assert_eq!(host(), crow());
            assert_eq!(g.obj(crow()).owner, B);
            assert_eq!(g.obj(crow()).controller, A)
        }
        67 => {
            turn(&mut h);
            cast(&mut h, "Holy Strength", Some(id));
            assert_eq!(stats(&h, id), (8, 9))
        }
        69 => {
            assert_eq!(host(), crow());
            assert!(kw(g, crow(), Intimidate));
            assert_eq!(stats(g, crow()), (3, 4));
            assert!(!g.can_attack(crow(), Target::Player(A)))
        }
        70 => {
            assert_eq!(host(), bear());
            assert!(g
                .card_view(bear())
                .keywords
                .iter()
                .any(|k| matches!(k, Protection(_) | ProtectionFrom(..))))
        }
        _ => panic!("unverified {i}"),
    }
}
