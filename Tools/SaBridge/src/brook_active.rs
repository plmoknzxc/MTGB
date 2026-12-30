//! Cast, resolve and activate each printed ability with independent state checks.
use super::super::stride_tests::tap::replay;
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    Zone,
};
const ALLY: &str = "Elite Vanguard";
const BIG: &str = "Rumbling Baloth";

const ART: &str = "Memnite";
fn key(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize - 6500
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
                    Target::Object(o) => {
                        g.obj(*o).card.name != if i == 103 { "Storm Crow" } else { BIG }
                    }
                    Target::Player(_) => true,
                });
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                let want = match i {
                    6 => "Mountain",
                    28 => "Enormous Baloth",
                    34 | 68 => "Mothdust Changeling",
                    41 | 105 => "Ornithopter",
                    77 => "Selfless Spirit",
                    103 => "Storm Crow",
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
        28 => "Enormous Baloth",
        91 => BIG,
        39 => ART,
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

    let id = find(g, n);
    assert_eq!(g.obj(id).controller, A);
    if matches!(i, 3 | 35 | 39 | 42 | 79 | 95 | 104 | 108) {
        assert!(g.obj(id).tapped)
    }
    match i {
        98 => {
            let mut db = practice::catalog_db(&[]);
            let spec = serde_json::from_value(serde_json::json!({"name":n,"players":[
             {"battlefield":[n,ALLY,"Mountain","Island","Prodigal Pyromancer","Prodigal Sorcerer"],"hand":["Shock","Unsummon"],"library":["Island","Plains"]},
             {"battlefield":["Mountain","Island","Prodigal Pyromancer","Prodigal Sorcerer"],"hand":["Shock","Unsummon"],"library":["Island","Plains"]}],
             "start":{"turn":5,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut base = mtg_engine::scenario::build(&mut db, &spec).unwrap();
            for p in [A, B] {
                main(&mut base, p, i);
                for (source, legal) in [("Prodigal Pyromancer", false), ("Prodigal Sorcerer", true)]
                {
                    let id = *base
                        .battlefield
                        .iter()
                        .find(|&&x| base.obj(x).controller == p && base.obj(x).card.name == source)
                        .unwrap();
                    let actions = base.legal_actions_of_card(p, id);
                    let can_ping = |target| {
                        actions.iter().any(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&t|t==Target::Object(find(&base,target)))))
                    };
                    assert!(can_ping(ALLY));
                    assert_eq!(can_ping(n), legal, "{p:?} {source}");
                }
                for (slot, target, legal) in [(0, n, false), (1, n, true), (0, ALLY, true)] {
                    let mut h = base.clone();
                    let spell = h.player(p).hand[slot];
                    let action = Action::cast(spell, vec![Target::Object(find(&h, target))]);
                    assert_eq!(
                        h.submit(p, action).is_ok(),
                        legal,
                        "{p:?} spell {slot} vs {target}"
                    );
                }
            }
        }
        2 => assert_eq!(pt(g, id), (9, 9)),
        4 | 81 => assert!(g.cant_block(id)),
        65 => assert!(!g.can_block(id, find(g, BIG))),
        12 => assert!(charge(g, id) > 0),
        14 | 44 | 49 | 50 | 51 | 61 | 99 => {
            let x = g.obj(id).attached_to.unwrap();
            assert_eq!(g.obj(x).controller, A);
            match i {
                14 => assert_eq!(pt(g, x), (4, 4)),
                49 | 61 => assert!(kw(g, x, Keyword::Flying)),
                50 => {
                    assert_eq!(pt(g, x), (3, 2));
                    assert!(kw(g, x, Keyword::FirstStrike))
                }
                51 => {
                    assert_eq!(pt(g, x), (2, 2));
                    assert!(kw(g, x, Keyword::Reach))
                }
                99 => {
                    assert_eq!(pt(g, x), (3, 3));
                    assert!(kw(g, x, Keyword::Trample))
                }
                _ => (),
            }
        }
        28 => assert_eq!(plus(g, id), 1),
        29 => assert_eq!(pt(g, find(g, "Llanowar Elves")), (2, 2)),
        39 => assert_eq!(
            g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
            2
        ),
        91 => assert!(has(g, &g.player(B).graveyard, BIG)),
        95 => assert_eq!(charge(g, id), 3),
        117 => assert_eq!((energy(g), a.life), (3, 43)),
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
        0 if j == 1 => vec![obj("Ornithopter")],
        11 if j == 1 => vec![],
        85 if j == 1 => vec![obj(ALLY)],
        0 | 11 | 24 | 25 | 32 | 58 | 67 | 90 | 91 | 92 | 98 | 107 | 113 => vec![Target::Player(B)],
        12 | 22 | 28 | 31 | 48 | 82 | 112 | 116 => vec![obj(ALLY)],
        17 => vec![obj("Bone Saw")],
        19 | 26 | 47 | 111 | 114 | 115 | 119 => vec![grave("Storm Crow")],
        20 => vec![obj("Walking Corpse")],
        33 => vec![grave("Storm Crow"), grave("Forest"), grave("Shock")],
        62 if j == 0 => vec![Target::Player(B)],
        62 => vec![grave("Storm Crow")],
        68 if j == 1 => vec![],
        77 => vec![obj("Mana Confluence")],
        97 => vec![obj("Wind Drake")],
        10 | 13 | 37 | 40 | 53 | 55 | 57 | 68 | 73 | 80 | 86 | 87 | 89 => vec![obj(BIG)],
        85 => vec![Target::Player(B)],
        _ => vec![],
    };
    let favor = match i {
        24 => "Soul Warden",
        72 => "Llanowar Elves",
        26 => "Shock",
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

    let src = find(&g, n);
    if !matches!(i, 73 | 107) {
        next(&mut g, i)
    }
    match i {
        2 | 63 | 65 | 72 | 94 | 110 => {
            attack(&mut g, i, src);
            if matches!(i, 65 | 72) {
                assert_eq!(g.player(A).life, if i == 65 { 41 } else { 42 })
            }
            if i == 65 {
                assert_eq!(g.player(B).life, 39);
            }
            if i == 94 {
                assert_eq!(g.player(B).life, 42)
            }
            if matches!(i, 2 | 63 | 110) {
                advance(&mut g, i, |h| h.step == Step::Main2 && h.stack.is_empty());
                if i == 110 {
                    assert_eq!(plus(&g, src), 1)
                } else {
                    next(&mut g, i);
                    assert!(g.obj(src).tapped)
                }
            }
        }
        18 | 44 | 53 => {
            let x = find(
                &g,
                match i {
                    18 => "Blinking Spirit",
                    44 => "Runeclaw Bear",
                    _ => ALLY,
                },
            );
            attack(&mut g, i, x);
            if i == 53 {
                advance(&mut g, i, |h| {
                    matches!(h.pending(), Decision::DeclareBlockers { .. })
                });
                let blocker = find(&g, BIG);
                sub(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(blocker, x)],
                    },
                );
                settle(&mut g, i)
            }
        }
        20 if g.obj(src).form.face_down => {
            let reveal = choose(&g, src, i, 0);
            sub(&mut g, reveal);
            settle(&mut g, i);
            assert!(!g.obj(src).form.face_down)
        }
        36 => {
            let card = at(&g, &g.player(A).hand, "Forest");
            sub(&mut g, Action::PlayLand { card, back: false });
            settle(&mut g, i);
            let worm = find(&g, "Worm Token");
            assert!(g.obj(worm).token && kw(&g, worm, Keyword::CantBlock));
            assert!(!g.can_block(worm, find(&g, BIG)));
            assert_eq!(pt(&g, worm), (2, 2))
        }
        57 | 68 => cast(&mut g, i, "Sleep", vec![Target::Player(B)]),
        82 => cast(&mut g, i, "Bone Saw", vec![]),
        102 => {
            cast(&mut g, i, "Opt", vec![]);
            assert_eq!(plus(&g, src), 2)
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
        31 | 64 | 96 => 2,
        3 | 7 | 9 | 10 | 15 | 16 | 17 | 29 | 39 | 42 | 45 | 55 | 66 | 79 | 95 | 97 | 100 | 104
        | 106 | 108 | 109 | 114 => 1,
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

            assert!(units.iter().all(|u| u.is_free() != matches!(i, 3 | 109)));
            assert_eq!(
                count,
                match (i, index) {
                    (3 | 66 | 109, _) => 2,
                    (29, _) | (96, 1) => 3,
                    _ => 1,
                },
                "{n}"
            );
            if i == 10 {
                assert!(h.legal_mana_actions(A, &|x| x == src).is_empty())
            } else {
                assert!(h.obj(src).tapped)
            }
            if i == 95 {
                assert_eq!(charge(&h, src), 2)
            }
            counts.insert(before - h.player(A).life);
        }
        assert_eq!(indices.len(), modes, "{n}");
        assert_eq!(
            counts.into_iter().collect::<Vec<_>>(),
            vec![if i == 15 { -1 } else { 0 }]
        );
        if matches!(i, 3 | 9 | 15 | 29 | 39 | 42 | 64 | 66 | 95 | 96) {
            return;
        }
    }
    let total = if matches!(i, 0 | 11 | 22 | 38 | 58 | 62 | 68 | 69 | 85 | 103 | 118) {
        2
    } else {
        1
    };
    let mut previous = None;
    for j in 0..total {
        let b = if j == 1 && matches!(i, 11 | 22 | 38 | 103) {
            previous.take().unwrap()
        } else {
            g.clone()
        };
        let mut b = b;
        let (z, id) = match i {
            14 | 19 | 35 | 51 | 65 | 81 | 99 => {
                (Zone::Graveyard, at(&b, &b.player(A).graveyard, n))
            }
            38 | 103 if j == 1 => (Zone::Graveyard, at(&b, &b.player(A).graveyard, n)),
            79 => {
                b = init.clone();
                (Zone::Hand, source)
            }
            _ => (Zone::Battlefield, src),
        };
        let mut h = b.clone();
        let index = if matches!(i, 22 | 103) { 1 - j } else { j };
        let action = choose(&h, id, i, index);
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
    let returned = |card| assert!(has(g, &a.hand, card));
    let added = |card: &str, tapped| {
        let x = find(g, card);
        assert!(!b.battlefield.contains(&x));
        assert_eq!(g.obj(x).controller, A);
        assert_eq!(g.obj(x).tapped, tapped);
        x
    };

    let sacrificed = |c| assert!(has(g, &a.graveyard, c));
    let tapped = |x| assert!(!b.obj(x).tapped && g.obj(x).tapped);
    let search = |count| {
        assert_eq!(before.library.len(), a.library.len() + count);
        assert!(g.battlefield.iter().any(|&x| !b.battlefield.contains(&x)
            && g.obj(x).controller == A
            && g.obj(x).tapped
            && g.obj(x).card.name == "Forest"))
    };
    match i {
        0 if j == 1 => {
            let x = find(b, "Ornithopter");
            cast(g, i, "Lightning Bolt", vec![Target::Object(x)]);
            assert!(g.battlefield.contains(&x));
            assert_eq!(g.obj(x).damage, 1);
        }
        11 if j == 1 => {
            delta(id, -1, -1);
            assert!(b.obj(id).tapped && !g.obj(id).tapped)
        }
        85 if j == 1 => assert!(kw(g, ally(), Vigilance)),
        0 | 11 | 32 | 58 | 85 => {
            if i == 32 {
                sacrificed(ART)
            }
            cast(g, i, "Lightning Bolt", vec![Target::Player(B)]);
            assert_eq!(enemy.life - g.player(B).life, if i == 58 { 1 } else { 2 })
        }
        1 => {
            sacrificed(ART);
            gain(1);
            lost(1)
        }
        2 | 63 => {
            assert!(b.obj(id).tapped && !g.obj(id).tapped);
            if i == 2 {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&x| g.obj(x).tapped && g.obj(x).controller == A)
                        .count(),
                    5
                )
            }
        }
        4 => {
            gain(-3);
            assert!(kw(g, id, Indestructible))
        }
        5 => {
            delta(id, -1, -1);
            assert!([Flying, Vigilance, Deathtouch, Haste]
                .into_iter()
                .any(|k| kw(g, id, k)))
        }
        69 if j == 1 => drew(1),
        6 | 69 | 75 | 84 | 109 => {
            assert_eq!(before.hand.len(), a.hand.len());
            assert_eq!(before.library.len(), a.library.len() + 1);
            assert_eq!(before.graveyard.len() + 1, a.graveyard.len());
            if i == 75 {
                lost(2)
            }
            if i == 84 {
                sacrificed("Ornithopter")
            }
            if i == 6 {
                tapped(id);
                cast(g, i, "Ornithopter", vec![]);
                assert!(!g.obj(id).tapped)
            }
        }
        7 => {
            sent();
            gain(2);
            lost(2);
            token("Planet", 1, None, None);
            assert!(g.obj(find(g, "New Planet")).tapped)
        }
        8 => {
            gone(n);
            assert_eq!(before.library.len(), a.library.len() + 3);
            assert_eq!(before.graveyard.len() + 4, a.graveyard.len());
            assert!(has(g, &a.hand, n) || has(g, &a.graveyard, n))
        }
        10 => {
            sent();
            gone(BIG);
            assert!(has(g, &opponent.graveyard, BIG))
        }
        12 => {
            delta(ally(), 1, 1);
            assert_eq!(charge(b, id), charge(g, id) + 1)
        }
        13 => {
            sent();
            assert_eq!(g.obj(big()).damage, 3)
        }
        14 | 35 | 51 | 99 => {
            returned(n);
            assert!(!has(g, &a.graveyard, n))
        }
        16 => {
            sent();
            gain(4)
        }
        17 => tapped(find(b, "Bone Saw")),
        18 => {
            delta(find(b, "Blinking Spirit"), 1, 0);
            delta(ally(), 0, 0)
        }
        19 => {
            returned("Storm Crow");
            assert!(has(g, &a.exile, n))
        }
        20 => assert_eq!(g.obj(find(g, "Walking Corpse")).regen_shields, 1),
        21 => {
            delta(id, 1, 1);
            assert!(g.battlefield.iter().any(|&x| g.obj(x).tapped))
        }
        22 if j == 0 => assert_eq!(g.obj(id).attached_to, Some(ally())),
        22 => delta(ally(), 1, 0),
        23 => assert!(kw(g, id, FirstStrike)),
        24 => {
            gain(2);
            lost(2);
            sacrificed("Soul Warden")
        }
        25 => {
            assert_eq!(opponent.hand.len() + 1, enemy.hand.len());
            assert_eq!(opponent.graveyard.len(), enemy.graveyard.len() + 1)
        }
        26 => {
            returned("Storm Crow");
            assert_eq!(a.exile.len(), 2)
        }
        27 => {
            assert_eq!(plus(g, id), 1);
            token("Thopter", 1, Some((1, 1)), Some(Flying));
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        28 | 82 => delta(ally(), 1, 1),
        30 => delta(id, 2, -2),
        31 => {
            sent();
            assert_eq!(plus(g, ally()), 2)
        }
        33 => {
            assert_eq!(a.exile.len(), 3);
            assert_eq!(a.graveyard.len(), 1)
        }
        68 if j == 0 => {
            assert!(b.obj(big()).tapped);
            gone(BIG);
            assert!(has(g, &opponent.graveyard, BIG))
        }
        34 | 68 => {
            added("Mothdust Changeling", false);
        }
        36 => {
            delta(ally(), 2, 0);
            delta(find(b, "Worm Token"), 2, 0);
            delta(id, 2, 0);
            delta(big(), 0, 0)
        }
        37 | 73 | 80 | 86 | 89 => {
            tapped(big());
            if matches!(i, 80 | 89) {
                for x in [ally(), find(b, ART), id] {
                    tapped(x)
                }
            }
        }
        38 if j == 1 => {
            let x = added(n, false);
            assert!(kw(g, x, Haste));
            main(g, B, i);
            assert!(has(g, &g.player(A).exile, n))
        }
        38 | 104 | 108 => {
            sent();
            drew(1)
        }
        40 => {
            delta(big(), -1, -1);
            assert_eq!(plus(g, id), 1)
        }
        41 | 105 => {
            added("Ornithopter", false);
            if i == 41 {
                sent()
            }
        }
        43 | 72 | 94 | 110 => {
            assert_eq!(g.obj(id).regen_shields, 1);
            if i == 43 {
                sacrificed(ART)
            }
            if i == 72 {
                sacrificed("Llanowar Elves")
            }
        }
        44 => {
            let x = find(b, "Runeclaw Bear");
            assert!(b.obj(x).tapped && !g.obj(x).tapped)
        }
        45 => {
            sent();
            token("Zombie", 1, Some((2, 2)), None)
        }
        46 => {
            assert_eq!(before.graveyard.len(), 6);
            assert!(!kw(b, id, Shroud));
            assert_eq!(a.graveyard.len(), 7);
            delta(id, 2, 2);
            assert!(kw(g, id, Trample) && kw(g, id, Shroud))
        }
        47 => {
            gain(1);
            assert!(has(g, &a.exile, "Storm Crow"))
        }
        48 => assert!(kw(g, ally(), Protection(mtg_engine::mana::Color::R))),
        49 | 50 => {
            sent();
            for c in ["Runeclaw Bear", "Grizzly Bears"] {
                let x = find(g, c);
                assert!(kw(g, x, if i == 49 { Flying } else { FirstStrike }));
                if i == 50 {
                    assert_eq!(pt(g, x), (3, 2))
                }
            }
        }
        52 => {
            sent();
            returned("Forest");
            assert_eq!(before.hand.len() + 1, a.hand.len())
        }
        53 => {
            assert!(kw(g, ally(), Indestructible));
            assert_eq!(g.obj(big()).damage, 1)
        }
        54 => {
            sent();
            search(2);
            assert_eq!(before.hand.len() + 1, a.hand.len())
        }
        55 => {
            assert!(has(g, &a.exile, n) && has(g, &opponent.library, BIG));
            gone(BIG)
        }
        56 => gain(2),
        57 => {
            assert!(b.obj(big()).tapped && !g.obj(big()).tapped);
            assert_eq!(g.obj(big()).controller, A);
            assert!(kw(g, big(), Haste));
            main(g, B, i);
            assert_eq!(g.obj(big()).controller, B)
        }
        59 => {
            delta(find(b, ART), 1, 2);
            delta(ally(), 0, 0)
        }
        60 => {
            sacrificed(ART);
            search(1)
        }
        61 => {
            sent();
            returned("Runeclaw Bear")
        }
        62 if j == 0 => assert!(has(g, &opponent.exile, "Raging Goblin")),
        62 => {
            sent();
            drew(1);
            assert!(has(g, &a.exile, "Storm Crow"))
        }
        65 | 81 => {
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).card.name == n)
                    .count(),
                2
            );
            assert!(has(
                g,
                &a.exile,
                if i == 65 { "Shock" } else { "Storm Crow" }
            ))
        }
        67 => {
            lost(2);
            sent()
        }
        70 => {
            sacrificed(ART);
            drew(1)
        }
        71 => delta(id, 3, 3),
        74 => drew(2),
        76 => {
            delta(id, 2, 2);
            assert_eq!(
                [id, ally(), find(b, ART)]
                    .iter()
                    .filter(|&&x| g.obj(x).tapped)
                    .count(),
                2
            )
        }
        77 => {
            sent();
            returned("Selfless Spirit");
            assert_eq!(
                g.obj(*opponent.library.last().unwrap()).card.name,
                "Mana Confluence"
            )
        }
        78 => {
            gain(1);
            assert_eq!(a.exile.len(), 1);
            assert_eq!(a.library.len() + 1, before.library.len())
        }
        79 => {
            sacrificed(n);
            assert_eq!(plus(g, ally()), 1)
        }
        83 => {
            tapped(id);
            assert!(kw(g, id, Indestructible))
        }
        87 => delta(big(), -2, 0),
        88 => {
            search(1);
            assert_eq!(a.hand.len() + 1, before.hand.len())
        }
        90 => {
            sent();
            lost(pt(b, id).0)
        }
        91 => {
            sacrificed(n);
            lost(4);
            assert_eq!(a.graveyard.len(), before.graveyard.len() + 3)
        }
        92 => {
            sacrificed(ART);
            lost(1)
        }
        93 => assert_eq!(g.obj(a.library[0]).card.name, "Bone Saw"),
        97 => {
            sent();
            gone("Wind Drake");
            assert!(has(g, &opponent.graveyard, "Wind Drake"))
        }
        98 => lost(1),
        100 => assert_eq!(plus(g, id), 1),
        101 => {
            returned(n);
            gone(n)
        }
        102 => {
            assert_eq!(plus(g, id), 0);
            token("Insect", 2, Some((1, 1)), None)
        }
        103 if j == 0 => {
            assert_eq!(pt(g, id), (4, 3));
            attack(g, i, id);
            advance(g, i, |h| h.step == Step::Main2 && h.stack.is_empty());
            assert!(has(g, &g.player(A).graveyard, n));
            assert_eq!(g.obj(find(g, "Storm Crow")).controller, A);
        }
        103 => {
            added(n, true);
        }
        106 => assert_eq!(g.tickets_of(A), 1),
        107 => {
            sent();
            lost(1)
        }
        111 => {
            returned("Storm Crow");
            assert_eq!(a.hand.len(), before.hand.len())
        }
        112 => {
            assert!(kw(g, ally(), Landwalk("Forest".into())));
            assert!(!g.can_block(big(), ally()))
        }
        113 => {
            sent();
            assert_eq!(opponent.exile.len(), 2);
            assert_eq!(opponent.hand.len() + 2, enemy.hand.len())
        }
        114 => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Storm Crow"),
        115 => {
            sacrificed(ART);
            sacrificed(ALLY);
            added("Storm Crow", false);
        }
        116 => {
            returned(n);
            returned(ALLY)
        }
        117 => {
            sent();
            gain(3);
            assert_eq!(energy(g), 6)
        }
        118 => {
            gain(-2);
            assert!(kw(
                g,
                id,
                Landwalk(if j == 0 { "Forest" } else { "Swamp" }.into())
            ))
        }
        119 => {
            let x = added("Storm Crow", false);
            assert!(g.characteristics(x).types.has_subtype("Skeleton"));
            assert!(!kw(g, x, Flying))
        }
        _ => panic!("unchecked {i} {j}"),
    }
}
