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
    r["seq"].as_u64().unwrap() as usize - 5000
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
                    13 => "Festering Newt",
                    27 | 44 | 66 => "Island",
                    28 => "Runeclaw Bear",
                    40 => "Llanowar Elves",
                    86 | 90 => "Ornithopter",
                    104 => "Storm Crow",
                    111 => "Vial of Dragonfire",
                    123 => "Fervor",
                    125 => "Raging Goblin",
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
        if key(r) == 112 {
            return m
                .choices
                .iter()
                .position(|x| matches!(x.answer, Answer::Submit(Action::PlayLand { .. })));
        }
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
        27 => "Island",
        32 | 112 => "Forest",
        40 => "Llanowar Elves",
        116 => BIG,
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
    if i == 112 {
        assert!(has(g, &a.graveyard, n));
        assert_eq!(a.life, 41);
        assert!(g.battlefield.iter().any(|&x| g.obj(x).controller == A
            && g.obj(x).tapped
            && g.obj(x).card.name == "Forest"));
        assert_eq!(a.library.len(), 14);
        return;
    }
    let id = if i == 23 {
        *g.battlefield.last().unwrap()
    } else {
        find(g, n)
    };
    assert_eq!(g.obj(id).controller, A);
    if matches!(i, 23 | 27 | 29 | 30 | 47 | 48 | 91 | 92 | 104 | 121) {
        assert!(g.obj(id).tapped)
    }
    match i {
        1 => assert_eq!(a.hand.len(), 1),
        4 => {
            assert!(kw(g, find(g, ALLY), Keyword::Hexproof));
            assert!(!kw(g, find(g, BIG), Keyword::Hexproof))
        }
        17 | 49 | 52 | 68 | 126 => {
            assert_eq!(g.obj(id).attached_to, Some(find(g, "Runeclaw Bear")))
        }
        27 => assert!(has(g, &a.hand, "Island")),
        32 => assert_eq!(a.hand.len(), 1),
        37 => assert_eq!(pt(g, id), (3, 3)),
        57 => assert_eq!((a.life, g.player(B).life), (41, 39)),
        63 | 77 => assert_eq!(pt(g, find(g, "Raging Goblin")), (2, 2)),
        75 => assert_eq!(pt(g, id), (3, 3)),
        93 => assert_eq!((a.life, a.hand.len()), (39, 1)),
        113 => assert_eq!(pt(g, id), (15, 15)),
        116 => {
            let c = find(g, BIG);
            assert_eq!(g.obj(c).controller, A);
            assert!(kw(g, c, Keyword::Haste))
        }
        123 => {
            assert!(kw(g, find(g, "Asceticism"), Keyword::Shroud));
            assert!(!kw(g, id, Keyword::Shroud))
        }
        128 => assert_eq!(pt(g, id).0, 1),
        _ => (),
    }
}
fn choose(g: &Game, id: ObjectId, i: usize, j: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let grave = |n| Target::Object(at(g, &g.player(A).graveyard, n));
    let targets = match i {
        3 | 91 | 124 => vec![grave("Storm Crow")],
        56 | 72 => vec![grave("Fervor")],
        24 if j == 1 => vec![grave("Shock")],
        36 => vec![obj(ALLY), obj(BIG)],
        10 | 24 | 28 | 62 | 77 | 78 | 81 | 107 => vec![Target::Player(B)],
        67 if j == 0 => vec![Target::Player(B)],
        22 | 63 | 74 => vec![obj("Bone Saw")],
        42 => vec![obj("Mana Confluence")],
        46 => vec![obj("Llanowar Elves")],
        61 => vec![obj("Raging Goblin")],
        68 | 108 => vec![obj("Runeclaw Bear")],
        76 if j == 1 => vec![obj(BIG)],
        1 | 4 | 18 | 19 | 34 | 43 | 67 | 73 | 76 | 97 | 98 | 105 | 113 => vec![obj(ALLY)],
        5 | 12 | 25 | 58 | 59 | 85 | 87 | 88 | 89 | 95 | 99 => vec![obj(BIG)],
        _ => vec![],
    };
    let favor = match i {
        35 | 41 | 67 | 128 => "Forest",
        124 => "Swamp",
        63 => "Raging Goblin",
        _ => ART,
    };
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
            (t != targets, !has(g, &cost, favor), cost.contains(&id))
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
    if i == 112 {
        return;
    }
    let src = if i == 23 {
        *g.battlefield.last().unwrap()
    } else {
        find(&g, n)
    };
    if i == 40 {
        assert_eq!(
            g.obj(*g.player(A).library.last().unwrap()).card.name,
            "Llanowar Elves"
        )
    }
    if i == 8 {
        assert_eq!(g.player(A).hand.len(), 2)
    }
    if i == 45 {
        find(&g, "Runeclaw Bear");
    }
    if !matches!(
        i,
        8 | 14 | 17 | 49 | 52 | 55 | 57 | 60 | 87 | 109 | 114 | 116 | 126 | 127 | 128
    ) {
        next(&mut g, i)
    }
    match i {
        0 => cast(&mut g, i, "Angel's Mercy", vec![]),
        70 => cast(&mut g, i, BIG, vec![]),
        77 => cast(&mut g, i, "Raging Goblin", vec![]),
        108 => {
            let id = find(&g, "Runeclaw Bear");
            attack(&mut g, i, id)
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
        sub(h, a);
        settle(h, i)
    };
    let modes = match i {
        0 | 6 | 19 | 29 | 53 | 73 | 81 | 110 => 2,
        7 | 21 | 23 | 27 | 30 | 31 | 32 | 33 | 37 | 38 | 40 | 42 | 43 | 44 | 47 | 48 | 51 | 54
        | 60 | 61 | 66 | 69 | 70 | 72 | 80 | 83 | 84 | 91 | 92 | 94 | 95 | 96 | 103 | 104 | 108
        | 111 | 115 | 121 | 130 | 133 => 1,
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
            if !indices.insert(index) && replaying {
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
                .all(|u| u.is_free() != (matches!(i, 31 | 69 | 111) || i == 53 && index == 1)));

            counts.insert((count, before - h.player(A).life));
            assert!(h.obj(src).tapped);
            if i == 47 {
                assert_ne!(units[0].color, units[1].color)
            }
            if i == 133 {
                assert_eq!(g.player(B).life, h.player(B).life + 1)
            }
            if i == 69 {
                cast(&mut h, i, "Gigantosaurus", vec![]);
                assert_eq!(plus(&h, src), 1);
                assert!(!h.obj(src).tapped)
            }
        }
        assert_eq!(indices.len(), modes, "{n}");
        let expected = match i {
            0 => vec![(1, 0), (7, 0)],
            6 | 29 => vec![(1, 0), (3, 0)],
            23 => vec![(3, 0)],
            27 | 31 | 47 | 69 | 111 | 115 => vec![(2, 0)],
            73 | 81 | 110 => vec![(1, 0), (1, 1)],
            _ => vec![(1, 0)],
        };
        assert_eq!(counts.into_iter().collect::<Vec<_>>(), expected);
        if i == 70 {
            assert_eq!(plus(&g, src), 1)
        }
        if matches!(
            i,
            0 | 6
                | 23
                | 27
                | 29
                | 30
                | 31
                | 32
                | 37
                | 38
                | 40
                | 47
                | 53
                | 60
                | 69
                | 70
                | 115
                | 121
                | 130
                | 133
        ) {
            return;
        }
    }
    let total = if matches!(
        i,
        24 | 26 | 52 | 58 | 62 | 67 | 76 | 101 | 105 | 106 | 107 | 109
    ) {
        2
    } else {
        1
    };
    let mut previous = None;
    for j in 0..total {
        let mut b = if j == 1 && matches!(i, 52 | 105) {
            previous.take().unwrap()
        } else {
            g.clone()
        };
        let (z, id) = match i {
            39 | 64 | 68 => (Zone::Graveyard, at(&b, &b.player(A).graveyard, n)),
            58 if j == 1 => {
                b = init.clone();
                (Zone::Hand, source)
            }
            113 => {
                b = init.clone();
                let ally = find(&b, ALLY);
                attack(&mut b, i, ally);
                (Zone::Hand, source)
            }
            _ => (Zone::Battlefield, src),
        };
        let mut h = b.clone();
        let action = choose(&h, id, i, j);
        if i == 68 {
            assert!(
                matches!(&action,Action::Activate{choices,..}if choices.targets==vec![vec![Target::Object(find(&b,"Runeclaw Bear"))]]),
                "{action:?}"
            )
        }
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
        1 => {
            sent();
            assert!(!g.can_block(ally(), big()));
            assert!(b.attack_candidates().contains(&ally()));
            assert!(!g.attack_candidates().contains(&ally()));
            main(g, B, i);
            assert!(g.can_block(ally(), big()))
        }
        2 => {
            assert!(kw(g, id, MustBeBlocked));
            attack(g, i, id);
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            sub(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(big(), id)],
                },
            );
            settle(g, i);
            assert!(!g.obj(id).tapped);
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. }) || h.step == Step::Main2
            });
            assert!(matches!(g.pending(), Decision::DeclareAttackers { .. }))
        }
        3 => {
            sent();
            let x = added("Storm Crow", false);
            assert!(kw(g, x, Haste));
            main(g, B, i);
            assert!(!g.battlefield.contains(&x));
            assert!(has(g, &g.player(A).graveyard, "Storm Crow"))
        }
        4 => assert_eq!(g.obj(ally()).regen_shields, 1),
        5 | 12 | 88 => assert!(!b.obj(big()).tapped && g.obj(big()).tapped),
        7 | 41 | 44 | 66 | 83 | 96 => {
            let lands: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|x| !b.battlefield.contains(x))
                .collect();
            assert_eq!(lands.len(), 1);
            let x = lands[0];
            assert!(g.obj(x).tapped);
            assert_eq!(
                g.obj(x).card.name,
                if matches!(i, 44 | 66) {
                    "Island"
                } else {
                    "Forest"
                }
            );
            assert_eq!(a.library.len() + 1, before.library.len());
            if i == 41 {
                delta(id, 2, 2);
                assert!(has(g, &a.graveyard, "Forest"))
            } else {
                sent()
            }
        }
        8 => {
            sent();
            assert!(kw(g, ally(), Haste) && kw(g, find(g, ART), Haste) && !kw(g, big(), Haste));
            main(g, B, i);
            assert!(!kw(g, ally(), Haste))
        }
        9 => {
            token("Treasure", 1, None, None);
            next(g, i);
            assert_eq!(g.player(A).life, before.life - 2)
        }
        10 => {
            lost(1);
            assert!(has(g, &a.graveyard, ART));
            assert!(g.obj(id).tapped);
            cast(g, i, SMALL, vec![]);
            assert!(!g.obj(id).tapped)
        }
        11 => {
            delta(id, 2, 0);
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|x| matches!(x, Action::Activate { .. })));
            next(g, i);
            assert_eq!(pt(g, id), pt(b, id));
            assert!(g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|x| matches!(x, Action::Activate { .. })))
        }
        13 => {
            added("Festering Newt", true);
        }
        14 => {
            gain(-2);
            drew(1)
        }
        15 => {
            sent();
            assert_eq!(before.library.len(), a.library.len() + 1);
            assert_eq!(a.hand.len(), before.hand.len() + 1);
            for &x in a.library.iter().rev().take(2) {
                assert!(before
                    .library
                    .iter()
                    .rev()
                    .take(3)
                    .chain(&before.hand)
                    .any(|&o| b.obj(o).card.name == g.obj(x).card.name))
            }
        }
        16 | 75 | 102 => {
            assert_eq!(g.obj(id).regen_shields, 1);
            if i == 102 {
                assert_eq!(a.hand.len() + 1, before.hand.len());
                assert!(has(g, &a.graveyard, "Shock"))
            }
        }
        17 => {
            sent();
            delta(aura(), 0, -2);
            assert_eq!(g.obj(aura()).regen_shields, 1)
        }
        18 => {
            let mut f = b.clone();
            attack(&mut f, i, id);
            let (p, t) = pt(b, id);
            assert_eq!(pt(&f, id), (p + 1, t - 2));
            assert!(kw(g, ally(), Landwalk("Mountain".into())));
            assert!(!g.can_block(big(), ally()))
        }
        19 => {
            sent();
            assert_eq!(plus(g, ally()), 2)
        }
        20 => {
            assert!(kw(g, id, Protection(mtg_engine::mana::Color::B)));
            let p = pt(b, id).0;
            delta(id, p, p)
        }
        21 | 92 => {
            token("Soldier", 2, Some((1, 1)), None);
            if i == 92 {
                sent()
            }
        }
        22 => {
            sent();
            gone("Bone Saw");
            assert!(has(g, &opponent.graveyard, "Bone Saw"));
            lost(2)
        }
        24 if j == 0 => mill(1),
        24 => {
            sent();
            returned("Shock");
            assert!(!has(g, &a.graveyard, "Shock"))
        }
        25 | 85 => {
            cast(g, i, "Lightning Bolt", vec![Target::Object(big())]);
            assert_eq!(g.obj(big()).damage, if i == 25 { 2 } else { 1 })
        }
        26 if j == 0 => {
            assert!(has(g, &a.graveyard, "Shock"));
            assert_eq!(a.hand.len(), before.hand.len());
            assert_eq!(a.library.len() + 1, before.library.len())
        }
        26 | 48 | 107 if j == 1 || i == 48 => {
            sent();
            drew(1)
        }
        28 => {
            assert!(has(g, &a.graveyard, ART));
            assert!(has(g, &opponent.graveyard, "Runeclaw Bear"));
            assert_eq!(opponent.hand.len() + 1, enemy.hand.len())
        }
        33 => {
            sent();
            token("Dragon", 1, Some((5, 5)), Some(Flying))
        }
        34 => {
            delta(ally(), 2, 2);
            main(g, B, i);
            assert!(!g.battlefield.contains(&ally()));
            assert!(has(g, &g.player(A).hand, ALLY))
        }
        35 => {
            assert!(has(g, &a.graveyard, "Shock"));
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 2);
            let lands: Vec<_> = g
                .battlefield
                .iter()
                .filter(|x| !b.battlefield.contains(x))
                .collect();
            assert_eq!(lands.len(), 2);
            assert!(lands.iter().all(|&&x| !g.obj(x).tapped));
            assert_eq!(before.library.len(), a.library.len() + 2)
        }
        36 => {
            assert!(has(g, &a.graveyard, ART));
            delta(ally(), 2, 2);
            delta(big(), -2, -2)
        }
        39 | 45 | 49 | 50 | 64 => {
            returned(n);
            if matches!(i, 39 | 64) {
                assert!(!has(g, &a.graveyard, n));
                assert!(a.hand.iter().any(|&x| g.obj(x).moved_from == Some(id)))
            } else {
                gone(n)
            }
            if i == 50 {
                gain(-1)
            }
            if i == 64 {
                assert!(has(g, &a.graveyard, ART))
            }
            if i == 49 {
                let mut still = b.clone();
                main(&mut still, B, i);
                assert!(!still.attack_candidates().contains(&aura()));
                main(g, B, i);
                assert!(g.attack_candidates().contains(&aura()))
            }
        }
        42 => {
            sent();
            gone("Mana Confluence");
            assert!(has(g, &opponent.graveyard, "Mana Confluence"))
        }
        43 => {
            delta(ally(), 1, 0);
            assert!(kw(g, ally(), Indestructible));
            assert!(!kw(g, find(g, ART), Indestructible))
        }
        46 => {
            assert_eq!(plus(g, find(g, "Llanowar Elves")), 1);
            next(g, i);
            let a = g.legal_mana_actions(A, &|x| x == id).remove(0);
            sub(g, a);
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 0, 1, 0])
        }
        51 => {
            sent();
            token("Thopter", 2, Some((1, 1)), Some(Flying))
        }
        52 => {
            assert_eq!(b.obj(aura()).tapped, j == 1);
            assert_eq!(g.obj(aura()).tapped, j == 0)
        }
        54 => {
            for x in [ally(), find(g, ART)] {
                assert_eq!(plus(g, x), 1)
            }
            assert_eq!(plus(g, big()), 0)
        }
        55 => {
            drew(1);
            assert_eq!(plus(g, id), 1);
            main(g, B, i);
            assert!(g.battlefield.iter().any(|&x| g.obj(x).token
                && g.obj(x).controller == A
                && g.obj(x).tapped
                && g.characteristics(x).types.has_subtype("Powerstone")))
        }
        56 => {
            added("Fervor", false);
            assert!(has(g, &a.graveyard, "Asceticism"))
        }
        57 => {
            assert!(has(g, &a.exile, n));
            assert!(has(g, &a.graveyard, ART));
            main(g, B, i);
            assert_ne!(find(g, n), id);
            assert_eq!((g.player(A).life, g.player(B).life), (42, 38))
        }
        58 if j == 0 => assert_eq!(g.obj(big()).damage, 2),
        58 | 95 => {
            sent();
            gone(BIG);
            assert!(has(g, &opponent.graveyard, BIG))
        }
        59 | 99 => {
            assert!(g.obj(big()).tapped);
            assert_eq!(
                [ally(), find(g, ART)]
                    .into_iter()
                    .filter(|&x| g.obj(x).tapped)
                    .count(),
                1
            )
        }
        61 => delta(find(g, "Raging Goblin"), 2, 0),
        62 if j == 1 => {
            sent();
            cast(g, i, "Lightning Bolt", vec![Target::Player(B)]);
            assert_eq!(g.player(B).life, enemy.life - 1)
        }
        62 | 107 | 110 => {
            sent();
            lost(2)
        }
        63 => {
            assert!(has(g, &a.graveyard, "Raging Goblin"));
            gone("Bone Saw");
            assert!(has(g, &opponent.graveyard, "Bone Saw"))
        }
        65 | 94 => {
            assert!(has(g, &a.exile, "Storm Crow"));
            if i == 65 {
                token("Zombie", 1, Some((2, 2)), Some(Menace))
            } else {
                token("Spirit", 1, Some((1, 1)), Some(Flying))
            }
        }
        67 if j == 0 => {
            lost(2);
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1)
        }
        67 => delta(ally(), 2, 2),
        68 => {
            assert!(
                !a.graveyard.contains(&id),
                "Gryff's Boon remained in graveyard"
            );
            assert!(has(g, &a.graveyard, "Storm Crow"));
            let x = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).moved_from == Some(id))
                .expect("source returned");
            assert_eq!(g.obj(x).attached_to, Some(aura()));
            delta(aura(), 1, 0);
            assert!(kw(g, aura(), Flying))
        }
        71 => {
            sent();
            let x = find(g, "Isamaru, Hound of Konda");
            delta(x, 1, 0);
            assert!(kw(g, x, Indestructible));
            assert!(!kw(g, ally(), Indestructible))
        }
        72 => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Fervor"),
        73 => {
            sent();
            delta(ally(), 3, 3)
        }
        74 => {
            sent();
            gain(2);
            gone("Bone Saw");
            assert!(has(g, &opponent.exile, "Bone Saw"))
        }
        76 => {
            let (who, card) = if j == 0 { (A, ALLY) } else { (B, BIG) };
            assert!(has(g, &g.player(who).exile, card));
            cast(g, i, "Disenchant", vec![Target::Object(id)]);
            assert_eq!(g.obj(find(g, card)).controller, who);
            assert!(!has(g, &g.player(who).exile, card))
        }
        77 => lost(1),
        78 => {
            sent();
            drew(1);
            assert_eq!(enemy.hand.len(), opponent.hand.len() + 1);
            assert_eq!(opponent.graveyard.len(), enemy.graveyard.len() + 1)
        }
        79 => {
            assert_eq!(a.hand.len(), before.hand.len());
            assert_eq!(a.library.len() + 1, before.library.len());
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 1);
            token("Faerie", 1, Some((1, 1)), Some(Flying))
        }
        80 => drew(2),
        81 => {
            sent();
            mill(4)
        }
        82 => {
            delta(id, -1, -1);
            assert!([
                DoubleStrike,
                Protection(mtg_engine::mana::Color::R),
                Vigilance,
                Shadow
            ]
            .into_iter()
            .any(|k| kw(g, id, k)))
        }
        84 => {
            sent();
            token("Junk", 3, None, None)
        }
        86 => {
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 3);
            let new: Vec<_> = g
                .battlefield
                .iter()
                .filter(|x| !b.battlefield.contains(x))
                .collect();
            assert_eq!(new.len(), 1);
            assert_eq!(g.obj(*new[0]).card.name, "Ornithopter")
        }
        87 => {
            gain(-1);
            delta(big(), -1, -1)
        }
        89 => {
            assert!(has(g, &a.graveyard, "Llanowar Elves"));
            delta(big(), -2, -2)
        }
        90 => {
            returned(ART);
            added("Ornithopter", false);
        }
        91 => {
            sent();
            returned("Storm Crow")
        }
        93 => {
            sent();
            gain(-1);
            drew(1)
        }
        97 => {
            let x = find(g, ALLY);
            assert_ne!(x, ally());
            assert_eq!(g.obj(x).controller, A);
            assert!(!has(g, &a.exile, ALLY))
        }
        98 => {
            returned(ALLY);
            gone(ALLY)
        }
        100 | 101 if j == 0 => assert!(kw(g, id, FirstStrike)),
        101 | 109 if j == 1 => delta(id, 1, 0),
        103 => {
            assert!(has(g, &a.graveyard, ART));
            gain(1)
        }
        104 => {
            sent();
            assert_eq!(a.library.len() + 4, before.library.len());
            added("Storm Crow", true);
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 4)
        }
        105 if j == 0 => assert!(kw(g, ally(), Flying)),
        105 => {
            assert!(kw(b, ally(), Flying));
            gone(ALLY);
            assert!(has(g, &a.graveyard, ALLY))
        }
        106 => {
            delta(id, 1, 1);
            if j == 0 {
                assert!(has(g, &a.graveyard, "Shock"))
            } else {
                assert_eq!(a.exile.len(), before.exile.len() + 2)
            }
        }
        108 => {
            sent();
            gone("Runeclaw Bear");
            assert!(has(g, &a.graveyard, "Runeclaw Bear"))
        }
        109 => {
            assert!(kw(g, id, Flying));
            assert!(kw(g, id, DoubleStrike))
        }
        111 => returned("Vial of Dragonfire"),
        113 => {
            sent();
            delta(ally(), 15, 15)
        }
        114 => token("Pegasus", 1, Some((1, 1)), Some(Flying)),
        116 => {
            delta(id, 2, 0);
            delta(ally(), 2, 0);
            delta(big(), 2, 0);
            lost(2);
            main(g, B, i);
            assert_eq!(g.obj(big()).controller, B);
            assert!(!kw(g, big(), Haste))
        }
        117 => token("Snake", 1, Some((1, 1)), None),
        118 => {
            lost(1);
            for x in [id, ally(), find(g, ART)] {
                assert!(g.obj(x).tapped)
            }
        }
        119 => {
            assert_eq!(a.hand.len(), 2);
            assert_eq!(
                a.graveyard.len(),
                before.graveyard.len() + before.hand.len()
            );
            assert_eq!(a.library.len() + 2, before.library.len())
        }
        120 | 129 => {
            gain(1);
            drew(1);
            assert!(has(g, &a.graveyard, ART))
        }
        122 => {
            for x in [ally(), id, find(g, ART)] {
                delta(x, 1, 1);
                assert!(kw(g, x, Vigilance))
            }
            delta(big(), 0, 0)
        }
        123 => {
            sent();
            assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Fervor")
        }
        124 => {
            gain(-2);
            assert!(has(g, &a.graveyard, "Swamp"));
            added("Storm Crow", false);
        }
        125 => {
            returned("Raging Goblin");
            assert!(has(g, &a.graveyard, SMALL))
        }
        126 => delta(aura(), -1, -1),
        127 => drew(1),
        128 => {
            gain(2);
            assert_eq!(pt(g, id).0, 2)
        }
        131 => gain(3),
        132 => {
            sent();
            drew(2)
        }
        _ => panic!("unchecked {i} {j}"),
    }
}
