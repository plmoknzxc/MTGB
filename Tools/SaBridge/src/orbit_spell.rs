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
    if i(r) == 11829 && matches!(ai, Action::PlayLand { .. }) {
        submit(&mut g, ai);
        ai = practice::bot(&g, A)
    }
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id),
        "AI {} {ai:?}",
        name(r)
    );

    if let Action::Cast { choices, .. } = &ai {
        if matches!(
            i(r),
            11200
                | 11241
                | 11255
                | 11260
                | 11329
                | 11337
                | 11376
                | 11381
                | 11405
                | 11413
                | 11415
                | 11477
                | 11484
                | 11524
                | 11627
                | 11733
                | 11775
                | 11779
                | 11807
                | 11829
                | 12027
        ) {
            assert!(choices.x > 0, "AI did not spend X for {}", name(r));
        }
        if matches!(
            i(r),
            11329 | 11337 | 11543 | 11565 | 11679 | 11807 | 11986 | 12000 | 12001
        ) {
            assert!(
                choices.targets.iter().any(|v| !v.is_empty()),
                "AI chose no recipients for {}",
                name(r)
            );
        }
    }
    submit(&mut g, ai);
    for _ in 0..160 {
        if settled(&g) {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        if let Decision::GameOver { winners } = g.pending() {
            panic!("unexpected game over {winners:?}");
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

const RELIC: &str = "Darksteel Relic";
const ANG: &str = "Glorious Anthem";
const AIR: &str = "Air Elemental";

const CHANGE: &str = "Changeling Outcast";

fn cast_setup(g: &mut Game, name: &str, who: PlayerId, ts: Vec<Target>) {
    let mut db = practice::catalog_db(&[]);
    let id = g.create_card(who, db.get(name).unwrap(), mtg_engine::Zone::Hand);
    submit(g, Action::cast(id, ts));
    settle(g)
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let k = i(r);
    if matches!(
        k,
        11205 | 11378 | 11481 | 11500 | 11567 | 11628 | 11638 | 11764 | 11838
    ) {
        let idx = find(g, if k == 11481 { CHANGE } else { FOE });
        std::sync::Arc::make_mut(&mut g.objects[idx.0 as usize]).tapped = true;
    }
    if k == 11575 {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if k == 11527 {
        let id = find(g, "Bilious Skulldweller");
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 2);
    }
    g.refresh();
    match k {
        11269 | 11290 | 11325 | 11503 | 11815 | 11979 | 11807 | 11902 | 11937 | 12012 => {
            let mine = g.active == A;
            let attackers = g
                .battlefield
                .iter()
                .copied()
                .filter(|&o| g.is_creature(o) && g.obj(o).controller == g.active)
                .map(|o| (o, Target::Player(if mine { B } else { A })))
                .collect();
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(g, Action::DeclareAttackers { attackers });
            if k == 12012 || k == 11937 {
                until(g, |s| s.step == Step::Main2 && settled(s))
            }
            until(g, |s| settled(s) && s.pending().player() == Some(A));
        }
        11336 | 11717 | 11753 | 11792 | 11891 | 11983 => {
            let id = g.player(B).hand[0];
            submit(g, Action::cast(id, vec![Target::Player(A)]));
            submit(g, Action::Pass)
        }
        11259 => cast_setup(g, "Shock", A, vec![Target::Object(find(g, FOE))]),
        11347 => cast_setup(g, "Tome Scour", A, vec![Target::Player(B)]),
        11370 | 11916 => cast_setup(g, "Shock", A, vec![Target::Object(find(g, BEAR))]),
        11371 | 11683 | 11823 => cast_setup(g, "Revitalize", A, vec![]),
        11446 | 11543 | 11634 | 11769 => cast_setup(g, "Shock", A, vec![Target::Player(B)]),
        11648 => {
            let mut db = practice::catalog_db(&[]);
            g.dev(mtg_engine::DevOp::Token {
                owner: B,
                def: db.get(FOE).unwrap(),
                count: 1,
            })
            .unwrap();
        }
        11632 => {
            let mut db = practice::catalog_db(&[]);
            let c = g.create_card(A, db.get(BEAR).unwrap(), mtg_engine::Zone::Hand);
            g.dev(mtg_engine::DevOp::Move {
                card: c,
                zone: mtg_engine::Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
        }
        12024 => {
            let c = g.player(A).graveyard[0];
            g.dev(mtg_engine::DevOp::Move {
                card: c,
                zone: mtg_engine::Zone::Exile,
                bottom: false,
            })
            .unwrap();
        }
        11331 | 11953 => {
            g.dev(mtg_engine::DevOp::RigRoll {
                result: if k == 11331 { 20 } else { 3 },
            })
            .unwrap();
        }
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let k = i(r);
    let id = g.player(A).hand[0];
    let hand = |s: &Game, n| count(s, &s.player(A).hand, n);
    let bx = |s: &Game| s.player(B).life;
    match k {
        11206 => {
            assert!(g
                .check_action(A, &Action::cast(id, vec![Target::Object(find(&g, FOE))]))
                .is_err());
            let target = find(&g, BEAR);
            submit(&mut g, Action::cast(id, vec![Target::Object(target)]));
            settle(&mut g);
            assert_eq!(hand(&g, BEAR), 1);
            assert_eq!(
                g.battlefield.iter().filter(|&&o| g.obj(o).tapped).count(),
                1
            )
        }
        11257 => assert!(g
            .check_action(A, &Action::cast(id, vec![Target::Player(A); 2]))
            .is_err()),
        11435 => {
            let mut duplicate = Action::cast(id, vec![]);
            if let Action::Cast { choices, .. } = &mut duplicate {
                choices.targets = vec![vec![Target::Object(find(&g, BEAR))]; 2]
            }
            assert!(g.check_action(A, &duplicate).is_err())
        }
        11511 | 11786 => {
            submit(&mut g, Action::cast(id, vec![Target::Player(B)]));
            settle(&mut g);
            let card = *g.player(A).graveyard.last().unwrap();
            let returns = |s: &Game| {
                s.legal_actions_of_card(A, card)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
            };
            assert!(returns(&g).is_none());
            if k == 11511 {
                let turn = g.turn;
                until(&mut g, |s| {
                    s.turn > turn && s.step == Step::Upkeep && s.active == A && settled(s)
                })
            } else {
                let attacker = find(&g, BEAR);
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut g,
                    Action::DeclareAttackers {
                        attackers: vec![(attacker, Target::Player(B))],
                    },
                );
                until(&mut g, |s| s.step == Step::Main2 && settled(s))
            }
            let act = returns(&g).unwrap();
            submit(&mut g, act);
            settle(&mut g);
            assert_eq!(hand(&g, name(r)), 1);
            assert!(!g.player(A).graveyard.contains(&card));
        }
        11682 => {
            cast_setup(&mut g, "Shock", A, vec![Target::Player(B)]);
            submit(&mut g, Action::cast(id, vec![]));
            settle(&mut g);
            assert_eq!(g.player(A).exile.len(), 2);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&o| g.obj(o).token && kw(&g, o, Keyword::Haste))
                    .count(),
                2
            );
        }
        11837 => {
            submit(&mut g, Action::cast(id, vec![]));
            settle(&mut g);
            let grave = *g.player(A).graveyard.last().unwrap();
            let back = g
                .legal_actions_of_card(A, grave)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.flashback))
                .unwrap();
            submit(&mut g, back);
            settle(&mut g);
            assert_eq!(count(&g, &g.battlefield, "Clue Token"), 3);
            assert_eq!(count(&g, &g.player(A).exile, name(r)), 1);
        }
        12033 => {
            let mut cast = Action::cast(id, vec![]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.modes = vec![2]
            }
            submit(&mut g, cast);
            settle(&mut g);
            assert_eq!(count(&g, &g.battlefield, "Treasure Token"), 1);
            assert!(g.seat_markers(A).dungeon.is_some());
        }
        11538 => {
            let mut cast = Action::cast(id, vec![Target::Player(A), Target::Player(B)]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.assist = Some(B)
            }
            submit(&mut g, cast);
            assert!(matches!(
                g.pending(),
                Decision::PickNumber {
                    player: B,
                    purpose: mtg_engine::decision::Purpose::Assist,
                    ..
                }
            ));
            submit(&mut g, Action::PickNumber { n: 2 });
            settle(&mut g);
            assert_eq!((g.player(A).hand.len(), g.player(B).hand.len()), (1, 4));
            for (who, paid) in [(A, 1), (B, 2)] {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&o| g.obj(o).controller == who && g.obj(o).tapped)
                        .count(),
                    paid
                )
            }
        }
        11636 | 11798 | 11967 => {
            let action = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, action);
            settle(&mut g);
            match k {
                11636 => assert_eq!(count(&g, &g.battlefield, "Treasure Token"), 1),
                11967 => assert_eq!(hand(&g, "Storm Crow"), 1),
                _ => {
                    assert_eq!(count(&g, &g.player(A).exile, name(r)), 1);
                    let mut h = next(&next(&g));
                    let card = h.player(A).exile[0];
                    let free=h.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.alt==Some(mtg_engine::decision::AltCast::Plotted))).unwrap();
                    submit(&mut h, free);
                    settle(&mut h);
                    assert_eq!(count(&h, &h.battlefield, "Varmint Token"), 2)
                }
            }
        }
        11797 => {
            let o = find(&g, RELIC);
            submit(&mut g, Action::cast(id, vec![Target::Object(o)]));
            settle(&mut g);
            assert_eq!(stats(&g, o), (4, 4));
            assert!(!g.is_creature(find(&g, "Tormod's Crypt")))
        }
        11800 => {
            submit(&mut g, Action::cast(id, vec![Target::Player(B)]));
            until(&mut g, |s| {
                matches!(s.pending(), Decision::PickOptions { player: B, .. })
            });
            submit(&mut g, Action::yes(false));
            settle(&mut g);
            assert_eq!((bx(&g), g.player(A).hand.len()), (40, 3))
        }
        11811 => {
            let mut h = next(&g);
            submit(&mut h, Action::Pass);
            let cast = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut h, cast);
            settle(&mut h);
            assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1);
            assert_eq!(
                h.battlefield.iter().filter(|&&o| h.obj(o).tapped).count(),
                7
            )
        }
        11899 | 11986 => {
            let targets = if k == 11899 {
                vec![Target::Player(B)]
            } else {
                vec![Target::Object(find(&g, FOE)), Target::Object(find(&g, AIR))]
            };
            let mut db = practice::catalog_db(&[]);
            let shock = g.create_card(A, db.get("Shock").unwrap(), mtg_engine::Zone::Hand);
            let response = Action::cast(shock, vec![Target::Player(B)]);
            assert!(g.check_action(A, &response).is_ok());
            submit(&mut g, Action::cast(id, targets));
            assert!(g.check_action(A, &response).is_err());
            settle(&mut g);
            assert!(g.check_action(A, &response).is_ok())
        }
        12001 => {
            let mut empty = Action::cast(id, vec![]);
            if let Action::Cast { choices, .. } = &mut empty {
                choices.targets = vec![vec![]]
            }
            submit(&mut g, empty);
            assert!(!matches!(g.pending(), Decision::Allocate { .. }));
            settle(&mut g);
            assert_eq!((bx(&g), g.obj(find(&g, FOE)).damage), (40, 0))
        }
        _ => (),
    }
}

pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let k = i(r);
    if m.kind == "InputSelectCardsFromList" && matches!(k, 11200 | 11705 | 11829) {
        let kind = match k {
            11200 => "生物牌",
            11829 => "地牌",
            _ => "牌",
        };
        assert!(
            m.message.ends_with(&format!("弃掉2张{kind}")),
            "{}",
            m.message
        );
    }
    if k == 11206 && m.kind == "InputSelectTargets" {
        assert!(!m.message.contains("由你操控的"));
    }
    let pos = |key: &str| m.choices.iter().position(|c| c.key == key);
    let group = s
        .cast_path
        .as_ref()
        .map_or(usize::from(s.first_target.is_some()), |p| p.groups.len());
    let size = match k {
        11200 | 11241 | 11244 | 11245 | 11268 | 11325 | 11337 | 11373 | 11381 | 11413 | 11423
        | 11448 | 11477 | 11538 | 11632 | 11636 | 11692 | 11705 | 11733 | 11745 | 11775 | 11779
        | 11788 | 11823 | 11829 | 11938 | 11986 | 12009 | 12017 | 12027 | 12040 => 2,
        11451 | 11983 => 3,
        11792 => 4,
        11895 => 4,
        _ => 1,
    };
    if s.hand_menu.is_some() {
        if let Some(j) = m.choices.iter().position(|c| {
            c.label.contains("增幅")
                || c.label.contains("超载")
                || c.label.contains("贯通")
                || c.label.contains("助力")
                || c.label.contains("伺机")
        }) {
            return Some(j);
        }
        return pos("choice:0");
    }
    if let Some(p) = &s.cast_path {
        if p.modes.is_none() {
            let mode: &[usize] = match k {
                11293 | 11338 => &[1],
                11501 => &[2],
                11814 => &[0, 1],
                _ => &[0],
            };
            if let Some(j) = m.choices.iter().position(
                |c| matches!(&c.answer,Answer::CastPath(v)if v.modes.as_deref()==Some(mode)),
            ) {
                return Some(j);
            }
        }
        if p.current.len() >= size && m.kind == "InputSelectTargets" && pos("ok").is_some() {
            return pos("ok");
        }
    }
    if m.choices.iter().any(|c| c.label.starts_with("X =")) {
        let x = match k {
            11484 | 11524 => 4,
            _ => 2,
        };
        return pos(&format!("choice:{x}"));
    }
    if let Some(j) = m.choices.iter().position(|c| c.key.starts_with("stack:")) {
        return Some(j);
    }
    if matches!(k,11717|11849|11257 if group==0) {
        if let Some(j) = pos("player:1") {
            return Some(j);
        }
    } else if let Some(j) = pos("player:2") {
        return Some(j);
    }
    let n = match k {
        11297 | 11330 | 11373 | 11376 | 11401 | 11435 | 11453 | 11470 | 11667 | 11692 | 11790
        | 11802 | 11826 | 11938 | 12009 | 12017
            if group == 0 =>
        {
            BEAR
        }
        11293 | 11369 | 11634 | 11825 if group > 0 => BEAR,
        11261 | 11289 | 11290 | 11370 | 11380 | 11733 | 11779 | 12033 => ROCK,
        11545 => [FOE, AIR, "Shivan Dragon"][group.min(2)],
        11546 => [BEAR, FLY, ZOM][group.min(2)],
        11570 | 11668 | 12030 if group == 0 => CHANGE,
        11576 => "Nyxborn Courser",
        11817 => "Raging Goblin",
        11829 | 11929 => "Mountain",
        11797 => "Darksteel Relic",
        11636 | 11775
            if (k == 11775 || group == 1)
                && s.cast_path.as_ref().is_some_and(|p| !p.current.is_empty()) =>
        {
            FLY
        }
        11814 if group == 1 => FLY,
        11755 => "Divination",
        11406 => "Forest",
        11721 | 11484 | 11524 | 11596 | 11367 | 11627 => BEAR,
        _ => FOE,
    };
    if !s.cards.is_empty() || !s.new_targets.is_empty() {
        if s.cards.len() + s.new_targets.len() >= size {
            if let Some(j) = pos("ok").or_else(|| pos("confirm-cards")) {
                return Some(j);
            }
        }
        return m.choices.iter().position(|c| match c.answer {
            Answer::Toggle(id) => !s.cards.contains(&id),
            Answer::PickNewTarget(t) => !s.new_targets.contains(&t),
            _ => false,
        });
    }
    if let Some(j) = g
        .battlefield
        .iter()
        .rev()
        .chain(&g.player(A).graveyard)
        .filter(|&&id| g.obj(id).card.name == n)
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    pos("yes").or_else(|| pos("choice:0"))
}

fn forced_block(g: &Game) {
    let mut h = g.clone();
    let attacker = find(g, BEAR);
    let blocker = find(g, FOE);
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        &mut h,
        Action::DeclareAttackers {
            attackers: vec![(attacker, Target::Player(B))],
        },
    );
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    assert!(h
        .clone()
        .submit(B, Action::DeclareBlockers { blocks: vec![] })
        .is_err());
    submit(
        &mut h,
        Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        },
    );
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use mtg_engine::mana::Color;
    use Keyword::*;
    let a = g.player(A);
    let b = g.player(B);
    let hand = |n| count(g, &a.hand, n);
    let bh = |n| count(g, &b.hand, n);
    let ours = |n| count(g, &a.graveyard, n);
    let foe = |n| count(g, &b.graveyard, n);
    let field = |n| count(g, &g.battlefield, n);
    let ex = |n| count(g, &b.exile, n);
    let obj = |n| g.obj(find(g, n));
    let pt = |n| stats(g, find(g, n));
    let has = |n, k| kw(g, find(g, n), k);
    let sub = |n, t: &str| g.characteristics(find(g, n)).types.has_subtype(t);
    let color = |n| g.characteristics(find(g, n)).colors.clone();
    let plus = |n| {
        obj(n)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let dmg = |n| obj(n).damage;
    let tapped = |n| obj(n).tapped;
    let h = a.hand.len();
    let life = (a.life, b.life);
    let k = i(r);

    let ax = |n| count(g, &a.exile, n);
    let ctr = |n, c| obj(n).counters.get(&c).copied().unwrap_or(0);
    let tm = |n: &str| {
        g.battlefield
            .iter()
            .filter(|&&id| {
                g.obj(id).token
                    && g.obj(id).controller == A
                    && g.characteristics(id).types.has_subtype(n)
            })
            .count()
    };
    let copied = |n: &str, who| {
        g.battlefield
            .iter()
            .filter(|&&id| {
                g.obj(id).token && g.obj(id).controller == who && g.obj(id).card.name == n
            })
            .count()
    };
    let mana = |s: &Game| {
        s.battlefield
            .iter()
            .filter(|&&id| {
                s.obj(id).controller == A
                    && s.obj(id).tapped
                    && ["Forest", "Island", "Swamp", "Mountain", "Plains"]
                        .contains(&s.obj(id).card.name.as_str())
            })
            .count()
    };
    let cost = mana(g);
    let later_field = |n| {
        let later = next(g);
        count(&later, &later.battlefield, n)
    };
    let dead = || assert_eq!((foe(FOE), field(FOE)), (1, 0));
    let tuck = |depth: usize| {
        assert_eq!(field(FOE), 0);
        assert_eq!(g.obj(b.library[b.library.len() - 1 - depth]).card.name, FOE);
    };
    let countered = || assert_eq!((foe("Shock"), a.life, b.hand.len()), (1, 40, 0));
    let revived = || {
        assert_eq!(
            (field(BEAR), field(FLY), ours(BEAR), ours(FLY)),
            (1, 1, 0, 0)
        )
    };
    let pair = || assert_eq!((hand(BEAR), hand(FLY)), (1, 1));
    let fight = |pt_after| assert_eq!((dmg(FOE), pt(FOE), foe(BEAR)), (2, pt_after, 1));
    let clue = || assert_eq!(tm("Clue"), 1);
    const CROW: &str = "Storm Crow";
    const ARMY: &str = "Zombie Army Token";
    const ELD: &str = "Eldrazi Devastator";
    const STRIX: &str = "Tidehollow Strix";
    match k {
        11260 => assert_eq!(count(g, &a.library, name(r)), 1),
        11264 | 11401 | 11705 | 11755 | 11788 | 11954 => assert_eq!(ax(name(r)), 1),
        _ => assert_eq!(ours(name(r)), 1),
    }
    match k {
        11200 => assert_eq!((bh(FOE), bh(FLY), ours(ELD), cost), (1, 1, 2, 3)),
        11203 => assert_eq!((b.hand.len(), b.graveyard.len(), b.life), (1, 2, 37)),
        11205 | 11500 | 11628 | 11638 | 11838 | 11884 => {
            dead();
            assert_eq!(cost, 2)
        }
        11206 => assert_eq!((bh(FOE), field(BEAR), cost), (1, 1, 2)),
        11223 => {
            assert_eq!((foe(ROCK), foe(STRIX), field(CROW), ax(BEAR)), (1, 1, 1, 1));
            assert!(has(CROW, Haste));
            let later = next(g);
            assert_eq!(count(&later, &later.player(A).hand, CROW), 1)
        }
        11241 => assert_eq!((field(CHANGE), field("Kitesail Corsair")), (1, 1)),
        11244 => assert_eq!((bh(FOE), bh(FLY), field(BEAR), cost), (1, 1, 1, 5)),
        11245 => assert_eq!((foe(FOE), bh(FLY)), (1, 1)),
        11255 => assert_eq!(
            (obj(BEAR).controller, obj(BEAR).owner, pt(BEAR)),
            (A, B, (2, 2))
        ),
        11256 => assert_eq!((field(FOE), count(g, &a.library, FOE)), (2, 0)),
        11257 => assert_eq!(
            (h, b.hand.len(), a.library.len(), b.library.len()),
            (3, 3, 17, 15)
        ),
        11259 => {
            dead();
            assert_eq!((b.life, cost), (38, 2))
        }
        11260 => assert_eq!((pt(FOE), ctr(FOE, CounterKind::M1M1)), ((2, 2), 2)),
        11261 | 11289 => {
            assert_eq!(pt(ROCK), (3, 3));
            assert!(has(ROCK, Indestructible));
            assert_eq!(has(ROCK, Hexproof), k == 11261)
        }
        11264 | 11963 => assert_eq!((ex(FOE), obj(BEAR).controller), (1, B)),
        11266 | 11555 | 11504 => assert_eq!(
            (bh(FOE), hand(CROW), cost),
            (1, 1, if k == 11504 { 2 } else { 4 })
        ),
        11268 | 11632 | 11823 => {
            pair();
            assert_eq!(
                cost,
                if k == 11268 {
                    4
                } else if k == 11632 {
                    2
                } else {
                    3
                }
            )
        }
        11269 => {
            assert_eq!(pt(BEAR), (6, 2));
            let later = next(g);
            assert_eq!(count(&later, &later.player(A).graveyard, BEAR), 1)
        }
        11278 | 11800 => assert_eq!(life, (40, 36)),
        11281 | 11338 | 11811 => dead(),
        11290 => assert!(pt(ROCK) == (4, 4) && has(ROCK, Trample)),
        11292 => assert_eq!((foe("Glistener Elf"), b.life), (1, 37)),
        11293 | 11369 => fight((4, 4)),
        11297 => assert!(field(BEAR) == 1 && sub(BEAR, "Spirit") && has(BEAR, Flying)),
        11311 => assert_eq!((b.life, dmg(FOE)), (38, 2)),
        11325 => assert_eq!((bh(FOE), bh(FLY), field(FOE), field(FLY)), (1, 1, 0, 0)),
        11329 => assert_eq!((b.life, cost), (38, 5)),
        11330 => {
            clue();
            assert_eq!(pt(BEAR), (3, 3))
        }
        11331 | 11438 | 11747 | 11928 => assert_eq!((h, a.library.len()), (3, 17)),
        11336 => {
            countered();
            assert_eq!((ours("Shock"), b.life), (1, 38))
        }
        11337 => {
            dead();
            assert_eq!((b.life, cost), (30, 8))
        }
        11347 => assert_eq!((h, b.graveyard.len()), (5, 5)),
        11355 => assert_eq!((bh(FOE), bh(FLY), cost), (1, 1, 7)),
        11367 => {
            assert_eq!(obj(BEAR).controller, B);
            let mut later = g.clone();
            cast_setup(&mut later, "Shock", A, vec![Target::Object(find(g, BEAR))]);
            let o = later.obj(find(&later, BEAR));
            assert_eq!((o.controller, o.tapped, o.damage), (A, true, 0))
        }
        11368 => assert_eq!(ex(FOE), 1),
        11370 => assert_eq!((foe(ROCK), a.life), (1, 43)),
        11371 => {
            tuck(1);
            assert_eq!(cost, 5)
        }
        11372 => assert_eq!((field(BEAR), hand("Island")), (1, 2)),
        11373 => {
            for n in [BEAR, FLY] {
                assert!(pt(n) == (4, 2) && has(n, FirstStrike) && has(n, Vigilance))
            }
            assert_eq!(cost, 4)
        }
        11374 | 11622 | 11806 | 11967 | 11974 | 11988 => tuck(0),
        11376 | 11518 | 11682 => {
            let n = if k == 11518 { FOE } else { BEAR };
            assert_eq!(copied(n, A), if k == 11376 { 2 } else { 1 });
            assert!(g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).token)
                .all(|&id| kw(g, id, Haste)));
            assert_eq!(later_field(n), usize::from(k != 11682));
            if k == 11682 {
                assert_eq!(ax(BEAR), 1)
            }
        }
        11378 | 11503 | 11815 | 11979 => {
            tuck(0);
            assert_eq!(cost, 3)
        }
        11380 => assert_eq!((foe(ROCK), h), (1, 2)),
        11381 => {
            assert_eq!((ex(FOE), ex(FLY), tm("Clue")), (1, 1, 2));
            let mut later = g.clone();
            until(&mut later, |s| s.step == Step::End && settled(s));
            for n in [FOE, FLY] {
                assert!(later.obj(find(&later, n)).tapped)
            }
        }
        11401 => assert_eq!((copied(BEAR, B), field(BEAR)), (1, 2)),
        11405 => assert_eq!((field(BEAR), b.life, bh("Shock")), (1, 38, 1)),
        11406 => {
            let o = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Forest" && g.is_creature(id))
                .unwrap();
            assert!(
                stats(g, o) == (4, 4)
                    && kw(g, o, Haste)
                    && g.characteristics(o).types.has_subtype("Elemental")
            );
            assert!(!next(g).is_creature(o))
        }
        11413 | 11788 => revived(),
        11415 => assert_eq!((pt(FOE), a.life), ((2, 2), 42)),
        11423 => assert_eq!(
            (field("Forest"), field("Island"), cost, a.library.len()),
            (3, 3, 6, 18)
        ),
        11424 => assert_eq!((life, ex(FOE)), ((41, 39), 1)),
        11430 => assert!(hand(BEAR) == 1 && g.seat_markers(A).dungeon.is_some()),
        11435 => {
            assert_eq!(plus(BEAR), 1);
            forced_block(g)
        }
        11441 => assert_eq!((hand(CROW), h, dmg(FOE)), (1, 3, 3)),
        11446 => {
            pair();
            assert_eq!((ours(CROW), cost), (1, 4))
        }
        11448 => assert_eq!(
            (hand("Mountain"), ours("Forest"), a.library.len()),
            (1, 1, 18)
        ),
        11451 => assert_eq!((ours(CROW), ours(BEAR), cost), (1, 1, 0)),
        11453 => assert!(pt(BEAR) == (5, 4) && !has(BEAR, Haste) && !has(BEAR, Trample)),
        11456 => {
            let mut h = g.clone();
            let mut db = practice::catalog_db(&[]);
            let c = h.create_card(A, db.get("Shock").unwrap(), mtg_engine::Zone::Hand);
            submit(&mut h, Action::cast(c, vec![Target::Player(B)]));
            for _ in 0..60 {
                if settled(&h) {
                    break;
                }
                let action = match h.pending() {
                    Decision::PickTargets { .. } => Action::PickTargets {
                        targets: vec![Target::Player(B)],
                    },
                    _ => mtg_engine::scenario::default_answer(&h).unwrap().1,
                };

                submit(&mut h, action);
            }
            assert_eq!(h.player(B).life, 36)
        }
        11470 => {
            assert_eq!(hand(BEAR), 1);
            let mut h = g.clone();
            submit(&mut h, Action::cast(a.hand[0], vec![]));
            settle(&mut h);
            assert_eq!(stats(&h, find(&h, BEAR)), (5, 5))
        }
        11477 | 11775 | 12027 => assert!(tapped(FOE) && tapped(FLY)),
        11481 | 11567 | 11648 | 11926 => {
            let n = if k == 11481 { CHANGE } else { FOE };
            assert!(obj(n).controller == A && !tapped(n) && has(n, Haste));
            assert_eq!(next(g).obj(find(g, n)).controller, B);
            match k {
                11481 => assert_eq!(pt(n), (4, 1)),
                11567 => clue(),
                11648 => assert_eq!((pt(n), cost), ((6, 4), 1)),
                _ => assert_eq!(cost, 1),
            }
        }
        11484 | 11524 | 11596 => {
            assert_eq!(foe(BEAR), 1);
            let t = match k {
                11484 => "Goblin",
                11524 => "Treasure",
                _ => "Blood",
            };
            assert_eq!(tm(t), 2);
            if k == 11524 {
                assert!(g
                    .battlefield
                    .iter()
                    .filter(|&&o| g.obj(o).token)
                    .all(|&o| g.obj(o).tapped))
            }
        }

        11501 => assert_eq!(foe(FLY), 1),
        11511 | 11786 | 11812 => assert_eq!(b.life, 37),
        11527 => assert_eq!(foe("Bilious Skulldweller"), 1),
        11538 => assert_eq!((hand(CROW), b.hand.len(), b.library.len()), (1, 4, 14)),
        11543 | 11679 | 11807 | 12000 => assert_eq!(dmg(FOE), 2),
        11545 => assert_eq!(
            [FOE, AIR, "Shivan Dragon"].map(|n| ctr(n, CounterKind::M1M1)),
            [1, 2, 3]
        ),
        11546 => assert_eq!([BEAR, FLY, ZOM].map(plus), [1, 2, 3]),
        11556 | 11780 => {
            let n = if k == 11556 { 2 } else { 3 };
            assert_eq!((tm("Army"), plus(ARMY), pt(ARMY)), (1, n, (n, n)))
        }
        11565 => assert_eq!(b.life, 33),
        11569 => assert!(tapped(FOE) && h == 0 && next(g).player(A).hand.len() == 1),
        11570 => assert_eq!((pt(CHANGE), dmg(CHANGE), foe(ROCK)), ((3, 2), 1, 1)),
        11575 => assert_eq!((dmg(FOE), b.life), (3, 38)),
        11576 => {
            let n = "Nyxborn Courser";
            assert!(pt(n) == (4, 6) && has(n, Indestructible) && has(n, Hexproof))
        }
        11581 | 11793 => {
            if k == 11581 {
                assert_eq!(obj(FOE).controller, A)
            } else {
                assert_eq!(pt("Snake Token"), (5, 4))
            }
            let later = next(&next(g));
            assert!(cost > 0);
            assert_eq!(mana(&later), cost);
            assert_eq!(mana(&next(&next(&later))), 0)
        }
        11621 => {
            tuck(1);
            clue()
        }
        11627 => assert_eq!((obj(BEAR).controller, cost), (A, 3)),
        11634 => {
            fight((5, 6));
            assert_eq!(cost, 2)
        }
        11636 => {
            assert_eq!(
                (dmg(FOE), b.life, h, pt("Elemental Token")),
                (2, 38, 2, (4, 4))
            );
            assert!(tapped(FOE) && tapped(FLY))
        }
        11650 => {
            assert_eq!(pt(FOE), (1, 1));
            assert_eq!(stats(&next(g), find(g, FOE)), (1, 1));
            assert_eq!(stats(&next(&next(g)), find(g, FOE)), (4, 4))
        }
        11667 => assert_eq!(pt(BEAR), (7, 7)),
        11668 => assert!(pt(CHANGE) == (2, 1) && has(CHANGE, Trample) && hand(CROW) == 1),
        11683 => {
            dead();
            assert_eq!((cost, a.life), (4, 43))
        }
        11692 => assert_eq!((plus(BEAR), plus(FLY), cost), (1, 1, 4)),
        11701 => assert_eq!((field(BEAR), ours(BEAR), cost), (1, 0, 2)),
        11702 => {
            clue();
            dead();
            assert_eq!((ours(BEAR), ours(FLY)), (1, 1))
        }
        11705 => {
            pair();
            assert_eq!(ours(ELD), 2)
        }
        11706 => assert!(
            has("Spirit Token", Flying) && count(g, &a.library, BEAR) == 2 && ours(BEAR) == 0
        ),
        11717 => assert_eq!((a.life, cost, foe("Shock")), (40, 2, 1)),
        11721 => assert!(foe(BEAR) == 1 && pt(FLY) == (5, 2) && has(FLY, Trample)),
        11733 | 11779 => {
            assert_eq!((foe(ROCK), foe(STRIX)), (1, 1));
            if k == 11733 {
                assert_eq!(tm("Pest"), 4)
            } else {
                assert_eq!(tm("Gremlin"), 2)
            }
        }
        11738 => assert_eq!((h, b.hand.len(), foe("Shock")), (2, 2, 1)),
        11743 | 12021 => {
            dead();
            assert_eq!(obj(BEAR).controller, B)
        }
        11745 => {
            pair();
            assert_eq!((ours(CROW), cost), (1, 3))
        }
        11753 => {
            countered();
            assert_eq!(tm("Soldier"), 1)
        }
        11754 => assert_eq!(a.life, 26),
        11755 => assert_eq!((ax("Divination"), h), (1, 2)),
        11760 => {
            let n = "Ovalchase Dragster";
            assert!(pt(n) == (6, 1) && has(n, Haste) && has(BEAR, Haste));
            let later = next(g);
            assert_eq!(count(&later, &later.player(A).graveyard, n), 1)
        }
        11764 => assert_eq!((ex(FOE), cost), (1, 3)),
        11769 => assert_eq!((tm("Monk"), cost), (2, 3)),
        11777 => assert_eq!((field(ANG), pt(ROCK)), (1, (2, 2))),
        11783 => assert!(sub(FOE, "Dinosaur") && pt(FOE) == (4, 3)),
        11784 => {
            for n in [ROCK, ANG, "Island"] {
                assert!(g.battlefield.iter().any(|&o| g.obj(o).card.name == n
                    && g.characteristics(o).types.has_subtype("Elemental")
                    && stats(g, o) == (6, 6)))
            }
        }
        11785 => assert_eq!((foe("Accursed Spirit"), b.life), (1, 38)),
        11787 => {
            tuck(0);
            assert_eq!(tm("Mutagen"), 1)
        }
        11789 => {
            tuck(0);
            assert_eq!(tm("Zombie"), 1)
        }
        11790 => {
            assert!(pt(BEAR) == (8, 8) && has(BEAR, Trample));
            forced_block(g)
        }
        11791 => assert_eq!((bh("Divination"), b.hand.len(), h), (1, 2, 2)),
        11792 | 11983 | 11891 => {
            countered();
            assert_eq!(cost, if k == 11891 { 2 } else { 0 })
        }
        11796 => assert_eq!((hand(ANG), g.seat_markers(A).ring_level), (1, 1)),
        11797 => {
            for n in [RELIC, "Tormod's Crypt"] {
                assert_eq!((pt(n), plus(n)), ((4, 4), 4))
            }
            assert_eq!((cost, plus(ROCK)), (6, 0))
        }
        11798 => assert_eq!(tm("Varmint"), 2),
        11799 => assert_eq!((ours("Divination"), h, cost), (1, 3, 6)),
        11801 => assert_eq!(copied(FOE, A), 5),
        11802 => assert_eq!(
            (hand(BEAR), bh(FOE), ax("Island"), ax("Swamp"), cost),
            (1, 1, 1, 1, 3)
        ),
        11810 => assert_eq!(b.life, 35),
        11814 => {
            tuck(0);
            assert_eq!(bh(FLY), 1)
        }
        11816 => {
            let n = "Elvish Warrior";
            assert!(
                pt(n) == (4, 4) && has(n, Lifelink) && pt(BEAR) == (4, 3) && !has(BEAR, Lifelink)
            )
        }
        11817 => {
            let n = "Raging Goblin";
            assert!(pt(n) == (2, 1) && has(n, FirstStrike) && has(n, Haste))
        }
        11825 => fight((6, 6)),
        11826 => assert_eq!((pt(BEAR), dmg(BEAR), foe(ZOM)), ((4, 4), 2, 1)),
        11829 => assert_eq!((ours("Plains"), ours("Island"), foe("Mountain")), (1, 1, 2)),
        11831 => assert_eq!((tm("Soldier"), cost, a.library.len()), (2, 6, 19)),
        11837 => clue(),
        11848 => {
            assert!(has(BEAR, Haste) && ours("Swamp") == 1);
            let later = next(g);
            assert_eq!(count(&later, &later.player(A).exile, BEAR), 1)
        }
        11849 => assert!(
            pt(BEAR) == (2, 3) && has(BEAR, Changeling) && !kw(&next(g), find(g, BEAR), Changeling)
        ),
        11885 => assert_eq!(
            (tm("Servo"), ours("Divination"), h, bh("Shock")),
            (3, 1, 2, 1)
        ),
        11886 => assert_eq!((foe("Nyxborn Brute"), b.life), (1, 37)),
        11895 => assert_eq!((b.graveyard.len(), b.library.len()), (0, 19)),
        11899 => assert!(pt(FLY) == (0, 2) && !has(FLY, Flying)),
        11902 => {
            tuck(0);
            assert_eq!(cost, 2)
        }
        11903 => assert_eq!((color(FOE), h), (vec![Color::W], 1)),
        11906 => {
            tuck(1);
            assert_eq!(cost, 3)
        }
        11916 => assert_eq!((hand(CHANGE), cost), (1, 2)),
        11924 => {
            tuck(1);
            assert!(tapped(BEAR) && tapped(FLY))
        }
        11925 => assert!(has(FOE, DoubleStrike) && has(FOE, Trample)),
        11929 => assert_eq!((foe("Mountain"), b.life, dmg(FOE)), (1, 37, 1)),
        11937 => assert_eq!((hand(CROW), a.library.len(), cost), (1, 19, 1)),
        11938 => assert_eq!((hand(BEAR), bh(FOE), cost), (1, 1, 2)),
        11940 => assert_eq!(
            (ex("Shock"), ex("Divination"), foe(BEAR), b.hand.len()),
            (1, 1, 1, 2)
        ),
        11953 => tuck(3),
        11954 => assert_eq!(
            (h, b.hand.len(), a.graveyard.len(), b.graveyard.len()),
            (7, 7, 0, 0)
        ),
        11970 | 11971 => assert_eq!((tapped(FOE), h), (true, usize::from(k == 11971))),
        11986 => assert_eq!((foe(FOE), foe(AIR)), (1, 1)),
        11997 => assert_eq!((h, a.life, cost), (2, 38, 2)),
        12001 => assert_eq!(b.life, 34),
        12009 => {
            assert_eq!((ax(BEAR), ax(FLY)), (1, 1));
            let later = next(g);
            assert_eq!(
                (
                    count(&later, &later.battlefield, BEAR),
                    count(&later, &later.battlefield, FLY)
                ),
                (1, 1)
            )
        }
        12012 => {
            assert!(!tapped(BEAR) && b.life == 38);
            let mut more = g.clone();
            until(&mut more, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(more.turn, g.turn);
            submit(&mut more, Action::DeclareAttackers { attackers: vec![] });
            until(&mut more, |s| s.step == Step::Main2);
            assert_eq!(more.turn, g.turn)
        }
        12013 => assert_eq!((tm("Knight"), later_field("Knight Token")), (3, 0)),
        12016 => assert_eq!((foe("Serra Angel"), cost), (1, 1)),
        12017 => {
            for n in [BEAR, FLY] {
                assert!(pt(n) == (4, 4) && has(n, Lifelink))
            }
        }
        12024 => assert_eq!((ex(FOE), cost), (1, 2)),
        12029 => assert_eq!(
            (pt(FOE), ours("Divination"), h, bh("Shock")),
            ((1, 1), 1, 2, 1)
        ),
        12030 => assert!(pt(CHANGE) == (3, 3) && has(CHANGE, Flying)),
        12033 => assert_eq!(foe(ROCK), 1),
        12040 => assert_eq!(
            (hand(BEAR), field("Forest"), cost, a.library.len()),
            (1, 3, 5, 18)
        ),
        _ => panic!("unverified spell {}", name(r)),
    }
}
