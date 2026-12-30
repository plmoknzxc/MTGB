//! Cast, resolve and activate each printed ability with independent state checks.
use super::super::stride_tests::tap::replay;
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    Zone,
};
const ALLY: &str = "Elite Vanguard";
const BIG: &str = "Rumbling Baloth";
const SMALL: &str = "Fugitive Wizard";
const ART: &str = "Memnite";
fn key(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize - 6000
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .expect(n)
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&x| g.obj(x).card.name == n)
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let c = g.card_view(id);
    (c.power.unwrap(), c.toughness.unwrap())
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn sub(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a).unwrap();
}
fn advance(g: &mut Game, i: usize, goal: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if goal(g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let action = match g.pending() {
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(who)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap(),
            Decision::Priority { .. } => Action::Pass,

            Decision::PickTargets {
                mut options, max, ..
            } => {
                options.sort_by_key(|x| match x {
                    Target::Object(o) => g.obj(*o).card.name != BIG,
                    Target::Player(p) => *p != B,
                });
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                let want = match i {
                    39 => "Storm Crow",
                    45 => SMALL,
                    68 => "Raging Goblin",
                    81 => "Shock",
                    _ => "Forest",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != want);
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            _ => practice::bot(g, who),
        };
        sub(g, action);
    }
    panic!("timeout {i} {:?}", g.pending())
}
fn settle(g: &mut Game, i: usize) {
    advance(g, i, |h| {
        matches!(h.pending(), Decision::Priority { .. }) && h.stack.is_empty()
    })
}
fn main(g: &mut Game, p: PlayerId, i: usize) {
    advance(g, i, |h| {
        h.active == p
            && h.step == Step::Main1
            && h.stack.is_empty()
            && matches!(h.pending(),Decision::Priority{player}if player==p)
    })
}
pub(super) fn prepare(_: &mut Game, _: &Value) {}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if sel.hand_menu.is_some() {
        return m.choices.iter().position(|x| {
            matches!(
                x.answer,
                Answer::Submit(Action::PlayLand { .. } | Action::Cast { .. })
            )
        });
    }

    if !sel.cards.is_empty() {
        return None;
    }
    let wanted = match key(r) {
        17 | 42 | 83 => "Forest",
        45 => SMALL,
        68 => "Raging Goblin",
        71 | 99 => BIG,
        _ => return None,
    };
    m.choices.iter().position(|x| {
        x.key
            .strip_prefix("card:")
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| g.obj(ObjectId(n - 1)).card.name == wanted)
    })
}
fn at(g: &Game, ids: &[ObjectId], n: &str) -> ObjectId {
    *ids.iter().find(|&&x| g.obj(x).card.name == n).expect(n)
}
fn kw(g: &Game, x: ObjectId, k: Keyword) -> bool {
    g.card_view(x).keywords.contains(&k)
}
fn cast(g: &mut Game, i: usize, n: &str, ts: Vec<Target>) {
    let id = at(g, &g.player(A).hand, n);
    sub(g, Action::cast(id, ts));
    settle(g, i)
}
fn attack(g: &mut Game, i: usize, id: ObjectId) {
    advance(g, i, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    sub(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    );
    settle(g, i)
}
fn next(g: &mut Game, i: usize) {
    main(g, B, i);
    main(g, A, i)
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let i = key(r);
    let n = name(r);
    let a = g.player(A);

    if i == 17 {
        assert!(has(g, &a.graveyard, n));
        assert_eq!(a.life, 41);
        assert!(g.battlefield.iter().any(|&x| g.obj(x).controller == A
            && g.obj(x).tapped
            && g.obj(x).card.name == "Forest"));
        assert_eq!(a.library.len(), 14);
        return;
    }

    let id = find(g, n);
    assert_eq!(g.obj(id).controller, A);
    if matches!(i, 15 | 27 | 29 | 42 | 74 | 93 | 107) {
        assert!(g.obj(id).tapped)
    }
    match i {
        3 => assert!(!g.obj(id).tapped),
        4 | 11 | 95 | 96 => {
            let h = find(g, "Runeclaw Bear");
            assert_eq!(g.obj(id).attached_to, Some(h));
            assert_eq!(
                pt(g, h),
                match i {
                    4 => (-3, 2),
                    95 => (3, 5),
                    96 => (3, 3),
                    _ => (2, 2),
                }
            )
        }
        7 => assert!(!g.can_block(find(g, BIG), find(g, ALLY))),
        25 => assert_eq!((a.life, a.hand.len()), (39, 1)),
        28 | 102 => assert_eq!(a.life, 41),
        37 => assert_eq!((a.library.len(), a.graveyard.len()), (12, 8)),
        45 => assert!(has(g, &a.hand, SMALL)),
        48 => assert_eq!(pt(g, find(g, ALLY)), (1, 1)),
        51 => assert_eq!(a.life, 42),
        61 | 101 => assert_eq!(pt(g, id).0, 3),
        68 => assert!(has(g, &a.exile, "Raging Goblin")),
        71 => {
            let x = find(g, BIG);
            assert_eq!(g.obj(x).controller, A);
            assert!(kw(g, x, Keyword::Haste));
            assert!(g.characteristics(x).types.has_subtype("Villain"))
        }
        77 | 92 | 93 => assert_eq!(energy(g), if i == 93 { 3 } else { 2 }),
        83 => {
            assert_eq!(a.hand.len(), 1);
            assert_eq!(a.library.len(), 14);
            assert!(has(g, &a.hand, "Forest"))
        }
        100 => assert_eq!(a.hand.len(), 1),
        85 => assert_eq!(a.life, 43),
        99 => assert!(has(g, &g.player(B).exile, BIG)),
        _ => (),
    }
}
fn energy(g: &Game) -> i32 {
    g.player_counter(A, &CounterKind::Named("ENERGY".into()))
}
fn charge(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id)
        .counters
        .get(&CounterKind::Named("CHARGE".into()))
        .unwrap_or(&0)
}
fn choose(g: &Game, id: ObjectId, i: usize, j: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let grave = |n| Target::Object(at(g, &g.player(A).graveyard, n));
    let targets = match i {
        20 | 37 | 63 | 89 | 98 => vec![grave("Storm Crow")],
        80 if j == 1 => vec![grave("Storm Crow")],
        90 => vec![grave("Bone Saw"), grave("Fervor")],
        103 => vec![grave("Walking Corpse")],
        15 => vec![obj(ALLY), obj(ART)],
        5 | 6 | 45 => vec![obj("Ornithopter")],
        19 | 22 => vec![obj(ALLY)],
        65 | 69 if j == 1 => vec![obj(ALLY)],
        38 => vec![obj(SMALL)],
        74 => vec![obj("Mana Confluence")],
        43 if j == 0 => vec![Target::Player(B)],
        54 if j == 1 => vec![Target::Player(B)],
        0 | 12 | 23 | 36 | 44 | 55 | 64 | 68 | 69 | 77 | 84 | 88 | 105 if j == 0 => {
            vec![Target::Player(B)]
        }
        83 => vec![Target::Player(B), obj(BIG)],
        8 | 16 | 21 | 34 | 41 | 43 | 49 | 58 | 66 | 76 | 79 | 82 | 99 => vec![obj(BIG)],
        _ => vec![],
    };
    let favor = if i == 52 { "Raging Goblin" } else { ART };
    let mut actions = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .filter(|a| matches!(a,Action::Activate{index,..}if *index==j))
        .collect::<Vec<_>>();
    actions.sort_by_key(|act| {
        if let Action::Activate { choices: c, .. } = act {
            let t = c.targets.iter().flatten().copied().collect::<Vec<_>>();
            let cost = c
                .sacrifice
                .iter()
                .chain(c.cost_picks.iter().flatten())
                .copied()
                .collect::<Vec<_>>();
            (
                t != targets,
                c.x.abs_diff(2),
                !has(g, &cost, favor),
                cost.contains(&id),
            )
        } else {
            unreachable!()
        }
    });
    actions
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("missing activation {i} {j} {:?}", g.obj(id).zone))
}
fn run(mut g: Game, r: &Value, mut proof: Option<(&mut Vec<Value>, &[Value])>) {
    let i = key(r);
    let n = name(r);
    let init = g.clone();
    let source = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card,..}|Action::PlayLand{card,..}if card==source),
        "AI {i} {a:?}"
    );

    sub(&mut g, a);
    settle(&mut g, i);
    resolved(&g, r);

    if i == 17 {
        return;
    }
    let src = find(&g, n);
    if !matches!(i, 48 | 71 | 75 | 99) {
        next(&mut g, i)
    }
    match i {
        2 => {
            attack(&mut g, i, src);
            assert_eq!(energy(&g), 2)
        }
        5 | 45 => {
            if i == 5 && g.obj(src).form.face_down {
                let reveal = choose(&g, src, i, 0);
                sub(&mut g, reveal);
                settle(&mut g, i);
                assert!(!g.obj(src).form.face_down);
            }
            let x = find(&g, "Ornithopter");
            attack(&mut g, i, x)
        }
        10 => {
            cast(&mut g, i, "Gigantosaurus", vec![]);
            assert_eq!(plus(&g, src), 1);
            assert_eq!(g.player(A).pool.units().len(), 1)
        }
        11 => assert_eq!(g.player(A).life, 39),
        41 | 66 => {
            attack(&mut g, i, src);
            advance(&mut g, i, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            sub(&mut g, Action::DeclareBlockers { blocks: vec![] });
            advance(&mut g, i, |h| h.step == Step::Main2 && h.stack.is_empty());
            assert_eq!(plus(&g, src), 1)
        }
        46 => assert_eq!(g.player(A).life, 41),
        73 => {
            cast(&mut g, i, "Ornithopter", vec![]);
            assert_eq!(charge(&g, src), 1)
        }
        99 => {
            next(&mut g, i);
            cast(&mut g, i, "Disenchant", vec![Target::Object(src)]);
            assert_eq!(g.obj(find(&g, BIG)).controller, B)
        }
        _ => (),
    }
    let replaying = proof.is_some();
    let mut submit = |h: &mut Game, z: Zone, a: Action| {
        let a = if let Some((frames, replies)) = &mut proof {
            replay(h, r, z, a, frames, replies)
        } else {
            a
        };
        let mixed = matches!(a, Action::ActivateMana { color: None, .. });
        sub(h, a);
        if i == 107 {
            assert!(
                matches!(
                    h.pending(),
                    Decision::PickNumber {
                        min: 0,
                        max: 15,
                        ..
                    }
                ),
                "{:?}",
                h.pending()
            );
            assert!(h.clone().submit(A, Action::PickNumber { n: 16 }).is_err());
            rocket_choice(h, r, Action::PickNumber { n: 2 }, &mut proof);
            if mixed {
                rocket_choice(
                    h,
                    r,
                    Action::Allocate {
                        amounts: vec![1, 0, 1, 0, 0],
                    },
                    &mut proof,
                );
            }
        }
        settle(h, i)
    };
    let modes = match i {
        18 | 27 | 28 | 57 | 62 | 93 => 2,
        3 | 12 | 15 | 29 | 42 | 47 | 51 | 56 | 60 | 64 | 71 | 74 | 84 | 92 | 94 | 97 | 100
        | 103 | 107 => 1,
        _ => 0,
    };
    if modes > 0 {
        let actions = g.legal_mana_actions(A, &|x| x == src);
        let mut indices = std::collections::BTreeSet::new();
        let mut counts = std::collections::BTreeSet::new();
        assert!(!actions.is_empty(), "no mana {n}");
        for a in actions {
            let Action::ActivateMana { index, color, .. } = a else {
                unreachable!()
            };
            if !indices.insert(index) && replaying && !(i == 107 && color.is_none()) {
                continue;
            }
            let mut h = g.clone();
            let before = h.player(A).life;
            submit(&mut h, Zone::Battlefield, a);
            let units = h
                .player(A)
                .pool
                .units()
                .iter()
                .filter(|u| u.source == Some(src))
                .collect::<Vec<_>>();
            let count = units.len();
            if let Some(c) = color {
                assert!(units.iter().all(|u| u.color() == Some(c)))
            }

            assert!(units
                .iter()
                .all(|u| u.is_free() != (matches!(i, 47 | 84) || i == 62 && index == 1)));
            if i == 107 {
                if color.is_none() {
                    assert_eq!(h.player(A).pool.counts(), [1, 0, 1, 0, 0, 0])
                }
                assert_eq!(
                    h.battlefield
                        .iter()
                        .filter(|&&x| h.obj(x).controller == A && h.obj(x).tapped)
                        .count(),
                    2
                );
                assert!(has(&h, &h.player(A).graveyard, n));
                assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1)
            } else {
                assert!(h.obj(src).tapped)
            }
            if i == 92 || i == 93 && index == 1 {
                assert_eq!(energy(&h), energy(&g) - 1)
            }
            counts.insert((count, before - h.player(A).life));
        }
        assert_eq!(indices.len(), modes, "{n}");
        let expected = match i {
            18 => vec![(1, 0), (3, 0)],
            27 => vec![(0, 0), (3, 0)],
            56 | 107 => vec![(2, 0)],
            _ => vec![(1, 0)],
        };
        assert_eq!(counts.into_iter().collect::<Vec<_>>(), expected);
        if i == 71 {
            main(&mut g, B, i);
            assert_eq!(g.obj(find(&g, BIG)).controller, B)
        }
        if matches!(
            i,
            18 | 27 | 28 | 29 | 42 | 47 | 51 | 56 | 71 | 92 | 93 | 100 | 107
        ) {
            return;
        }
    }
    let total = if matches!(i, 43 | 54 | 65 | 69 | 80 | 105) {
        2
    } else {
        1
    };
    let mut previous = None;
    for j in 0..total {
        let mut b = if j == 1 && i == 54 {
            let mut h = previous.take().unwrap();
            next(&mut h, i);
            h
        } else {
            g.clone()
        };
        let (z, id) = match i {
            25 | 31 | 37 | 50 | 86 => (Zone::Graveyard, at(&b, &b.player(A).graveyard, n)),
            105 if j == 1 => {
                cast(&mut b, i, "Shock", vec![Target::Object(src)]);
                (Zone::Graveyard, at(&b, &b.player(A).graveyard, n))
            }
            99 => {
                b = init.clone();
                (Zone::Hand, source)
            }
            _ => (Zone::Battlefield, src),
        };
        let mut h = b.clone();
        let action = choose(&h, id, i, j);

        submit(&mut h, z, action);
        verify(&mut h, &b, i, j, id, n);
        previous = Some(h)
    }
}
pub(super) fn check(g: Game, r: &Value) {
    run(g, r, None)
}
pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, rp: &[Value]) {
    run(g, r, Some((f, rp)))
}
fn verify(g: &mut Game, b: &Game, i: usize, j: usize, id: ObjectId, n: &str) {
    use Keyword::*;
    let a = g.player(A);
    let before = b.player(A);
    let opponent = g.player(B);
    let enemy = b.player(B);
    let delta = |x, p, t| {
        let old = pt(b, x);
        assert_eq!(pt(g, x), (old.0 + p, old.1 + t), "{n}")
    };
    let lost = |x| assert_eq!(enemy.life - opponent.life, x);
    let gain = |x| assert_eq!(a.life - before.life, x);
    let drew = |x| {
        assert_eq!(before.library.len(), a.library.len() + x);
        assert_eq!(before.hand.len() + x, a.hand.len())
    };
    let sent = || assert!(has(g, &a.graveyard, n));
    let gone = |c: &str| assert!(!has(g, &g.battlefield, c));
    let ally = || find(b, ALLY);
    let big = || find(b, BIG);
    let aura = || find(b, "Runeclaw Bear");
    let token = |kind: &str, total: usize, stats: Option<(i32, i32)>, trait_: Option<Keyword>| {
        let added: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|x| !b.battlefield.contains(x))
            .collect();
        assert_eq!(added.len(), total);
        for &x in &added {
            assert!(
                g.obj(x).token
                    && g.obj(x).controller == A
                    && g.characteristics(x).types.has_subtype(kind),
                "{kind}"
            );
            if let Some(s) = stats {
                assert_eq!(pt(g, x), s)
            }
            if let Some(k) = &trait_ {
                assert!(kw(g, x, k.clone()))
            }
        }
    };
    let mill = |x| {
        assert_eq!(opponent.library.len() + x, enemy.library.len());
        assert_eq!(opponent.graveyard.len(), enemy.graveyard.len() + x)
    };
    let returned = |card| assert!(has(g, &a.hand, card));
    let added = |card: &str, tapped| {
        let x = find(g, card);
        assert!(!b.battlefield.contains(&x));
        assert_eq!(g.obj(x).controller, A);
        assert_eq!(g.obj(x).tapped, tapped);
        x
    };

    match i {
        0 => {
            lost(1);
            let x = *g.battlefield.last().unwrap();
            assert!(
                g.obj(x).token
                    && g.obj(x).controller == B
                    && g.characteristics(x).types.has_subtype("Squirrel")
            );
            assert_eq!(pt(g, x), (1, 1))
        }
        1 => {
            gain(-4);
            assert!(kw(g, id, Indestructible));
            attack(g, i, id);
            delta_attack(b, g, id);
            main(g, B, i);
            assert!(!kw(g, id, Indestructible))
        }
        2 => {
            assert_eq!(energy(g), 0);
            assert_ne!(find(g, n), id);
            assert!(!has(g, &a.exile, n))
        }
        3 | 9 | 75 | 80 if j == 0 => {
            assert_eq!(a.hand.len(), before.hand.len());
            assert_eq!(a.library.len() + 1, before.library.len());
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1);
            if i == 9 {
                assert_eq!(plus(g, id), 1)
            }
        }
        4 | 33 => {
            returned(n);
            gone(n);
            if i == 4 {
                delta(aura(), 5, 0)
            }
        }
        5 | 45 => {
            let x = find(g, "Ornithopter");
            assert!(
                b.obj(x).tapped && !g.obj(x).tapped && g.obj(id).tapped,
                "{x:?} {id:?} {} {} {}",
                b.obj(x).tapped,
                g.obj(x).tapped,
                g.obj(id).tapped
            )
        }
        6 | 79 => {
            let x = if i == 6 {
                find(g, "Ornithopter")
            } else {
                big()
            };
            cast(g, i, "Lightning Bolt", vec![Target::Object(x)]);
            assert!(g.battlefield.contains(&x));
            assert_eq!(g.obj(x).damage, if i == 6 { 1 } else { 2 })
        }
        7 => {
            delta(ally(), 1, 1);
            delta(find(b, ART), 1, 1);
            delta(big(), 0, 0)
        }
        8 => delta(big(), -2, 2),
        10 => {
            token("Fractal", 1, Some((2, 2)), None);
            assert_eq!(plus(g, *g.battlefield.last().unwrap()), 2)
        }
        11 | 96 => {
            assert_eq!(g.obj(aura()).regen_shields, 1);
            if i == 96 {
                sent();
                delta(aura(), -1, -1)
            }
        }
        12 | 23 | 64 => {
            lost(2);
            if i == 12 {
                sent()
            }
            if i == 64 {
                assert!(has(g, &a.graveyard, ART))
            }
        }
        13 => {
            gain(2);
            assert_eq!(plus(g, id), 1);
            assert!(has(g, &a.graveyard, ART))
        }
        14 => assert_eq!(g.tickets_of(A), 1),
        15 => {
            sent();
            for x in [ally(), find(b, ART)] {
                assert_eq!(plus(g, x), 1);
                assert!(kw(g, x, Vigilance) && kw(g, x, Lifelink))
            }
            assert_eq!(plus(g, big()), 0)
        }
        16 => {
            assert!(has(g, &a.exile, n) && has(g, &opponent.exile, BIG));
            gone(BIG)
        }
        19 => {
            delta(ally(), 2, 0);
            assert_eq!(before.hand.len(), a.hand.len() + 1)
        }
        20 | 80 | 89 => {
            added("Storm Crow", false);
            if i == 80 {
                sent()
            } else {
                assert!(has(g, &a.graveyard, ART));
                if i == 89 {
                    returned(n)
                } else {
                    gain(1);
                    lost(1)
                }
            }
        }
        21 | 34 | 38 | 58 | 66 => {
            let x = if i == 38 { find(g, SMALL) } else { big() };
            assert!(!b.obj(x).tapped && g.obj(x).tapped);
            if i == 34 {
                assert!(g.obj(ally()).tapped && g.obj(find(b, ART)).tapped)
            }
        }
        22 => {
            delta(ally(), 3, 3);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, ALLY))
        }
        24 => {
            drew(1);
            token("Food", 1, None, None);
            assert!(has(g, &a.graveyard, ART))
        }
        25 => {
            returned(n);
            assert!(!has(g, &a.graveyard, n))
        }
        26 => {
            drew(1);
            gain(-1);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).tapped
                        && matches!(g.obj(x).card.name.as_str(), ART | "Ornithopter"))
                    .count(),
                3
            )
        }
        30 | 40 | 52 | 101 => {
            assert_eq!(g.obj(id).regen_shields, 1);
            match i {
                30 => gain(-2),
                52 => assert!(has(g, &a.graveyard, "Raging Goblin")),
                101 => delta(id, -1, -1),
                _ => (),
            }
        }
        31 | 50 | 86 => {
            let x = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).moved_from == Some(id))
                .unwrap();
            assert_eq!(g.obj(x).tapped, i != 31);
            assert!(!has(g, &a.graveyard, n));
            if i == 31 {
                assert_eq!(a.exile.len(), 2)
            }
            if i == 50 {
                assert_eq!(a.hand.len() + 2, before.hand.len())
            }
        }
        32 | 35 => {
            added(
                if i == 32 {
                    "Hurloon Minotaur"
                } else {
                    "Watchwolf"
                },
                false,
            );
        }
        36 => {
            lost(3);
            assert!(has(g, &a.exile, "Storm Crow"))
        }
        37 => {
            returned("Storm Crow");
            assert!(has(g, &a.exile, n))
        }
        39 => {
            assert_eq!(plus(g, id), 2);
            returned("Storm Crow")
        }
        41 => assert_eq!(g.obj(big()).damage, 1),
        43 if j == 1 => {
            assert_eq!(g.obj(big()).damage, 1);
            next(g, i);
            assert!(g.obj(id).tapped)
        }
        43 | 44 | 70 | 105 if j == 0 => {
            lost(1);
            if i == 44 {
                sent()
            }
            if i == 70 {
                assert!(g.obj(id).tapped);
                cast(g, i, "Kitesail Corsair", vec![]);
                assert!(!g.obj(id).tapped)
            }
        }
        46 | 65 | 85 if j == 0 => {
            sent();
            drew(1)
        }
        48 => {
            delta(ally(), -1, 0);
            delta(big(), -1, 0)
        }
        49 => {
            gone(BIG);
            assert!(has(g, &opponent.hand, BIG))
        }
        53 => {
            returned("Forest");
            assert_eq!(a.library.len() + 1, before.library.len());
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1)
        }
        54 if j == 0 => assert_eq!(charge(g, id), 1),
        54 => mill(1),
        55 => {
            mill(3);
            assert!(has(g, &a.graveyard, ART));
            assert!(g.obj(id).tapped);
            cast(g, i, "Ornithopter", vec![]);
            assert!(!g.obj(id).tapped)
        }
        57 => {
            token("Treasure", 1, None, None);
            assert!(g.obj(find(g, "Boros Guildgate")).tapped)
        }
        59 | 60 => {
            sent();
            drew(2);
            if i == 60 {
                gain(-2)
            }
        }
        61 => {
            token("Soldier", 1, Some((1, 1)), None);
            delta(id, 1, 0)
        }
        62 => token("Ally", 1, Some((1, 1)), None),
        63 => assert!(has(g, &a.exile, "Storm Crow")),
        65 | 69 if j == 1 => {
            assert_eq!(g.obj(id).attached_to, Some(ally()));
            delta(ally(), 1, 0);
            assert!(kw(g, ally(), if i == 65 { FirstStrike } else { Trample }))
        }
        67 | 106 => {
            gain(1);
            assert!(has(g, &a.graveyard, ART));
            if i == 67 {
                lost(1)
            } else {
                drew(1)
            }
        }
        68 | 69 => {
            lost(3);
            if i == 69 {
                sent()
            }
        }
        72 => {
            drew(1);
            assert!(has(g, &a.graveyard, ART))
        }
        73 => token("Borg", 1, Some((1, 1)), None),
        74 => {
            sent();
            gone("Mana Confluence");
            assert!(has(g, &opponent.graveyard, "Mana Confluence"))
        }
        76 => delta(big(), 3, -2),
        77 | 84 => {
            mill(3);
            if i == 77 {
                assert_eq!(energy(g), 1)
            }
        }
        78 => {
            assert!(kw(g, id, Flying));
            assert!(g.obj(find(b, ART)).tapped || g.obj(ally()).tapped || g.obj(id).tapped)
        }
        81 => {
            assert_eq!(plus(g, id), 1);
            assert_eq!(a.library.len() + 1, before.library.len());
            assert_eq!(
                a.graveyard
                    .iter()
                    .filter(|&&x| g.obj(x).card.name == "Shock")
                    .count(),
                2
            )
        }
        82 => {
            sent();
            assert!(!g.can_block(big(), ally()));
            drew(1)
        }
        83 => {
            sent();
            gain(2);
            lost(2);
            drew(2);
            assert_eq!(g.obj(big()).damage, 2);
            token("Bear", 1, Some((2, 2)), None)
        }
        87 => {
            let (p, t) = pt(b, id);
            delta(id, p, t)
        }
        88 => {
            lost(1);
            assert_eq!(g.obj(id).damage, 1)
        }
        90 => {
            sent();
            returned("Bone Saw");
            returned("Fervor")
        }
        91 => {
            assert!(has(g, &a.exile, "Storm Crow"));
            token("Spirit", 1, Some((1, 1)), Some(Flying));
            delta(id, 1, 1)
        }
        94 => {
            sent();
            token("Scion", 3, Some((1, 1)), None)
        }
        95 => {
            sent();
            gone("Runeclaw Bear");
            returned("Runeclaw Bear")
        }
        97 => gain(2),
        98 => {
            returned("Storm Crow");
            assert!(has(g, &a.graveyard, SMALL))
        }
        99 => {
            sent();
            gone(BIG);
            assert!(has(g, &opponent.exile, BIG));
            main(g, B, i);
            assert_ne!(find(g, BIG), big());
            assert_eq!(g.obj(find(g, BIG)).controller, B)
        }
        102 => {
            gain(-1);
            lost(1)
        }
        103 => assert_eq!(
            g.obj(*a.library.last().unwrap()).card.name,
            "Walking Corpse"
        ),
        104 => {
            delta(id, -1, -1);
            assert!([Banding, Flying, FirstStrike, Trample]
                .into_iter()
                .any(|k| kw(g, id, k)))
        }
        105 => {
            let x = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).moved_from == Some(id))
                .unwrap();
            assert!(kw(g, x, Haste));
            main(g, B, i);
            assert!(has(g, &g.player(A).exile, n))
        }
        _ => panic!("unchecked {i} {j}"),
    }
}
fn delta_attack(before: &Game, after: &Game, id: ObjectId) {
    assert_eq!(pt(after, id).0, pt(before, id).0 + 2)
}

fn rocket_choice(
    g: &mut Game,
    r: &Value,
    action: Action,
    proof: &mut Option<(&mut Vec<Value>, &[Value])>,
) {
    let menu = practice::menu(g, &Selection::default(), false).unwrap();
    assert_eq!(menu.kind, "dialog");
    let pos = menu
        .choices
        .iter()
        .position(|c| matches!(&c.answer,Answer::Submit(a) if *a==action))
        .unwrap();
    if let Some((frames, replies)) = proof {
        let seq = frames.len() + 1;
        let source = match g.pending() {
            Decision::PickNumber {
                source: Some(x), ..
            }
            | Decision::Allocate {
                source: Some(x), ..
            } => x,
            _ => unreachable!(),
        };
        let key = r["key"].as_str().unwrap();
        let mut ids = practice::Printings::default();
        ids.set_fixture(source, key);
        let mut view = views(
            g,
            &ids,
            &LibraryMemory::default(),
            "Constructed",
            1,
            true,
            &Selection::default(),
        )
        .remove(0);
        let options: Vec<_> = menu
            .choices
            .iter()
            .map(|c| json!({"id":c.key,"label":c.label}))
            .collect();
        view["request"] = json!({"seat":1,"playerSeat":1,"kind":menu.kind,"message":menu.message,"options":options,"requestId":seq,"sourceCardId":source.0+1,"sourceCard":card(g,&ids,&g.card_view_for(source,A),"Battlefield")});
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":name(r),"result":{"view":view,"index":pos,"key":key,"option":menu.choices[pos].key,"operation":"mode"}}));
        if let Some(v) = replies.get(seq - 1) {
            assert_eq!(v["name"], name(r));
            assert_eq!(v["seq"], seq);
            assert_eq!(v["key"], key);
            assert_eq!(v["error"], "");
            assert_eq!(v["calls"], 1);
            assert_eq!(v["index"], pos)
        }
    }
    sub(g, action)
}
