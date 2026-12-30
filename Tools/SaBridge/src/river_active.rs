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
    r["seq"].as_u64().unwrap() as usize - 7000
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
                    Target::Object(o) => g.obj(*o).card.name != if i == 22 { ALLY } else { BIG },
                    Target::Player(p) => {
                        if matches!(i, 34 | 38) {
                            *p != B
                        } else {
                            true
                        }
                    }
                });
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                let want = "Forest";
                options.sort_by_key(|&x| g.obj(x).card.name != want);
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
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
        21 | 31 => BIG,
        22 => ALLY,
        0 | 1 | 7 | 11 | 36 | 40 | 45 | 51 | 84 | 96 => "Runeclaw Bear",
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
    let id = find(g, n);
    let a = g.player(A);
    if i == 81 {
        assert_eq!(a.hand.len(), 2);
        assert_eq!(a.graveyard.len(), 5);
        assert!(a.hand.iter().chain(a.graveyard.iter()).any(|&id| matches!(
            g.obj(id).card.name.as_str(),
            "Approach of the Second Sun"
                | "Day of Judgment"
                | "Time Warp"
                | "Counterspell"
                | "Demonic Tutor"
                | "Doom Blade"
                | "Lightning Bolt"
                | "Claim the Firstborn"
                | "Krosan Grip"
                | "Regrowth"
                | "Despark"
                | "Electrolyze"
                | "Growth Spiral"
                | "Lightning Helix"
                | "Putrefy"
        )));
    }

    assert_eq!(g.obj(id).controller, A);
    match i {
        0 | 1 | 7 | 11 | 36 | 40 | 45 | 51 | 84 | 96 => {
            assert_eq!(g.obj(id).attached_to, Some(find(g, "Runeclaw Bear")))
        }
        8 => assert_eq!(pt(g, id), (4, 4)),
        21 => assert_eq!(pt(g, find(g, BIG)), (1, 1)),
        22 => assert_eq!(plus(g, find(g, ALLY)), 1),
        27 | 37 => {
            assert_eq!((a.hand.len(), a.library.len()), (1, 14));
            assert!(g.obj(a.hand[0]).def.types.has_supertype(mtg_engine::card::Supertype::Basic));
        }
        29 => assert!(has(g, &a.hand, n)),
        30 => assert_eq!(energy(g), 3),
        31 => {
            let x = find(g, BIG);
            assert_eq!(g.obj(x).controller, A);
            assert!(kw(g, x, Keyword::Haste));
        }
        47 | 80 => assert_eq!(a.hand.len(), 1),
        50 | 68 | 81 => assert!(g.obj(id).tapped),
        56 => assert_eq!(
            a.hand
                .iter()
                .filter(|&&x| g.obj(x).card.name == "Walking Corpse")
                .count(),
            2
        ),
        71 => assert_eq!(charge(g, id), 4),
        79 => assert_eq!(pt(g, id), (2, 2)),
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
        2 | 20 | 29 | 54 | 65 | 68 | 83 => vec![Target::Player(B)],
        4 => vec![obj("Bone Saw")],
        5 | 58 | 59 => vec![grave("Shock")],
        10 if j == 1 => vec![obj(ALLY)],
        12 | 27 | 30 | 32 | 41 | 60 | 69 | 77 | 82 | 86 | 98 if i != 60 || j == 0 => {
            vec![obj(ALLY)]
        }
        13 | 42 | 48 | 53 | 55 | 71 => vec![obj(BIG)],
        14 | 33 if j == 1 => vec![obj(BIG)],
        18 if j == 1 => vec![grave("Storm Crow")],
        21 | 31 if j == 1 => vec![Target::Player(B)],
        37 => vec![Target::Player(A), Target::Player(B), obj("Gigantosaurus")],
        39 => vec![grave("Storm Crow"), grave("Shock")],
        44 => vec![
            grave("Storm Crow"),
            grave("Flying Men"),
            grave("Fugitive Wizard"),
        ],
        57 => vec![grave("Bone Saw")],
        61 | 87 => vec![grave("Storm Crow")],
        74 => vec![Target::Object(id)],
        76 => vec![obj(ART)],
        89 => vec![Target::Player(A)],
        _ => vec![],
    };
    let favor = match i {
        62 => "Grizzly Bears",
        86 => "Storm Crow",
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
    if i == 38 {
        let life = g.player(B).life;
        next(&mut g, i);
        assert_eq!(life - g.player(B).life, 2);
    }

    if !matches!(i, 26 | 38 | 79) {
        next(&mut g, i)
    }
    if i == 6 {
        let mut h = g.clone();
        let card = at(&h, &h.player(A).hand, "Forest");
        let play = h
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. }))
            .unwrap();
        sub(&mut h, play);
        settle(&mut h, i);
        assert!(matches!(
            h.player(A).pool.counts(),
            [0, 0, 0, 1, 0, 0] | [0, 0, 0, 0, 1, 0]
        ));
    }
    if i == 75 {
        let mut h = g.clone();
        next(&mut h, i);
        cast(&mut h, i, "Memnite", vec![]);
        assert_eq!(pt(&h, src), (2, 2));
        cast(&mut h, i, "Ornithopter", vec![]);
        assert_eq!(pt(&h, src), (3, 3));
        next(&mut h, i);
        assert_eq!(pt(&h, src), (2, 2));
    }
    if i == 24 {
        let mut h = g.clone();
        cast(&mut h, i, "Ornithopter", vec![]);
        assert_eq!(plus(&h, find(&h, "Ornithopter")), 1);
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

    if i == 52 {
        let add = choose(&g, src, i, 0);
        submit(&mut g, Zone::Battlefield, add);
        assert_eq!(charge(&g, src), 1);
    }
    if matches!(
        i,
        34 | 38 | 43 | 49 | 50 | 52 | 53 | 55 | 58 | 68 | 75 | 80 | 81 | 93 | 95 | 97
    ) {
        let acts = g.legal_mana_actions(A, &|c| c == src);
        assert!(!acts.is_empty(), "missing mana {n}");
        for act in acts {
            let mut h = g.clone();
            submit(&mut h, Zone::Battlefield, act);
            let count = h
                .player(A)
                .pool
                .units()
                .iter()
                .filter(|u| u.source == Some(src))
                .count();
            assert_eq!(
                count,
                match i {
                    80 => 5,
                    81 | 95 => 2,
                    _ => 1,
                }
            );
            let mana = h.player(A).pool.counts();
            match i {
                34 => {
                    assert!(has(&h, &h.player(A).exile, n));
                    assert_eq!(mana, [0, 1, 0, 0, 0, 0]);
                    cast(&mut h, i, "Shock", vec![Target::Player(B)]);
                    assert_eq!(g.player(B).life - h.player(B).life, 4)
                }
                38 | 49 | 55 => assert_eq!(mana, [0, 0, 0, 0, 0, 1]),
                43 => {
                    assert_eq!(mana, [0, 0, 0, 1, 0, 0]);
                    assert_eq!(g.player(A).life - h.player(A).life, 1)
                }
                50 => assert_eq!(mana, [1, 0, 0, 0, 0, 0]),
                52 => assert_eq!(charge(&h, src), 0),
                58 | 75 => assert!(h.legal_mana_actions(A, &|c| c == src).is_empty()),
                68 => assert_eq!(mana, [0, 0, 1, 0, 0, 0]),
                80 => assert_eq!(mana, [1, 1, 1, 1, 1, 0]),
                53 | 81 => assert_eq!(mana[5], 0),
                93 => assert_eq!(h.player(A).exile.len(), g.player(A).exile.len() + 1),
                95 => {
                    assert_eq!(mana, [0, 0, 0, 1, 1, 0]);
                    assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1)
                }
                _ => {}
            }
            if replaying {
                break;
            }
        }
        if matches!(i, 34 | 38 | 52 | 75 | 80 | 81 | 95) {
            return;
        }
    }
    let total = if matches!(i, 10 | 13 | 14 | 16 | 18 | 21 | 31 | 33 | 60 | 64 | 98) {
        2
    } else {
        1
    };
    for j in 0..total {
        let mut b = g.clone();
        let (z, id) = if matches!(i, 36 | 58 | 78 | 92) {
            (Zone::Graveyard, at(&g, &g.player(A).graveyard, n))
        } else {
            (Zone::Battlefield, src)
        };
        let index = if i == 10 { 1 - j } else { j };
        let action = choose(&g, id, i, index);
        submit(&mut b, z, action);
        verify(&mut b, &g, i, index, id, n);
        if matches!(i, 10 | 16) {
            g = b
        }
    }
}
pub(super) fn check(g: Game, r: &Value) {
    if matches!(key(r), 64 | 88) {
        let i = key(r);
        let n = name(r);
        let mut fixture = r["fixture"].clone();
        fixture["players"][0]["battlefield"] = if i == 64 {
            json!(["Mountain", "Mountain", "Swamp"])
        } else {
            json!(["Forest", "Swamp", "Forest", "Forest"])
        };
        if i == 64 {
            fixture["players"][0]["hand"] = json!([n, "Shock"]);
        }
        let mut db = practice::catalog_db(&[]);
        let mut h = mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap())
            .unwrap();
        let card = h.player(A).hand[0];
        if i == 64 {
            assert!(!h
                .legal_actions_of_card(A, card)
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some())));
            cast(&mut h, i, "Shock", vec![Target::Player(B)]);
        }
        let alt=h.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if if i==64{choices.alt.is_some()}else{choices.face_down})).expect(n);
        sub(&mut h, alt);
        settle(&mut h, i);
        let x = find(&h, n);
        if i == 64 {
            assert_eq!(pt(&h, x), (2, 3));
            assert!(h
                .battlefield
                .iter()
                .all(|&id| id == x || h.obj(id).controller == B || h.obj(id).tapped));
        } else {
            assert!(h.obj(x).form.face_down);
            assert_eq!(pt(&h, x), (2, 2));
            next(&mut h, i);
            let reveal = choose(&h, x, i, 0);
            sub(&mut h, reveal);
            settle(&mut h, i);
            assert!(!h.obj(x).form.face_down);
            assert_eq!(plus(&h, x), 1);
        }
    }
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
    let host = || find(b, "Runeclaw Bear");
    let token = |t: &str| {
        *g.battlefield
            .iter()
            .find(|&&x| g.obj(x).token && g.characteristics(x).types.has_subtype(t))
            .expect(t)
    };
    match i {
        0 | 1 => {
            sent();
            let p = if i == 0 { (4, 1) } else { (3, 3) };
            assert_eq!(pt(g, host()), p);
            assert_eq!(pt(g, find(g, "Grizzly Bears")), p);
            next(g, i);
            assert_eq!(pt(g, host()), (2, 2));
        }
        2 => {
            assert_eq!(a.exile.len(), 2);
            assert_eq!(enemy.hand.len(), opponent.hand.len() + 1)
        }
        3 | 11 | 40 | 84 | 85 | 96 => {
            assert!(has(g, &a.hand, n));
            if i == 11 {
                assert!(has(g, &opponent.hand, "Runeclaw Bear"));
            }
            if i == 84 {
                assert_eq!(plus(g, host()), 2)
            }
            if i == 85 {
                assert_eq!(a.library.len(), before.library.len() + 1)
            }
        }
        4 => {
            sent();
            gone("Bone Saw");
            gain(3)
        }
        5 | 59 => {
            assert_eq!(g.obj(a.library[0]).card.name, "Shock");
            if i == 59 {
                let id = find(g, n);
                assert_eq!(pt(g, id), (1, 2))
            }
        }
        6 => {
            drew(1);
            assert_eq!(b.battlefield.len(), g.battlefield.len() + 1)
        }
        7 | 9 | 25 | 26 | 45 | 56 | 74 | 76 => {
            let x = match i {
                7 | 45 => host(),
                76 => find(b, ART),
                _ => id,
            };
            assert_eq!(g.obj(x).regen_shields, 1);
            if i == 26 {
                assert_eq!(before.hand.len(), a.hand.len() + 1)
            }
            advance(g, i, |h| h.pending().player() == Some(B));
            let card = g.player(B).hand[0];
            sub(g, Action::cast(card, vec![Target::Object(x)]));
            settle(g, i);
            assert!(g.battlefield.contains(&x) && g.obj(x).tapped);
            assert_eq!(g.obj(x).regen_shields, 0);
            if i == 45 {
                advance(g, i, |h| h.pending().player() == Some(B));
                let card = at(g, &g.player(B).hand, "Murder");
                sub(g, Action::cast(card, vec![Target::Object(x)]));
                settle(g, i);
                assert!(!g.battlefield.contains(&x));
                assert!(has(g, &g.player(A).hand, n));
            }
        }
        8 => {
            token("Treasure");
            delta(id, 1, 1)
        }
        10 if j == 1 => assert_eq!(g.obj(id).attached_to, Some(ally())),
        10 => delta(ally(), 2, 0),
        12 => assert!(kw(g, ally(), Flying)),
        13 if j == 0 => delta(big(), -1, -1),
        13 | 14 if j == 1 => {
            sent();
            gone(BIG)
        }
        14 => {
            assert_eq!(a.hand.len(), before.hand.len());
            assert_eq!(a.library.len() + 1, before.library.len())
        }
        15 => assert!(has(g, &a.hand, "Boulderborn Dragon")),
        16 if j == 0 => assert_eq!(plus(g, id), 1),
        16 => assert!(g.card_view(id).power.is_some() && kw(g, id, Menace)),
        17 => {
            gain(1);
            lost(1);
            gone(ART)
        }
        18 => {
            sent();
            assert_eq!(a.hand.len(), before.hand.len() + 1 + j);
            if j == 1 {
                assert!(has(g, &a.hand, "Storm Crow"))
            }
        }
        19 => {
            gone(ART);
            assert_eq!(a.hand.len(), before.hand.len());
            assert_eq!(a.library.len() + 1, before.library.len())
        }
        20 | 65 => {
            assert_eq!(opponent.library.len() + 1, enemy.library.len());
            assert_eq!(opponent.graveyard.len(), enemy.graveyard.len() + 1)
        }
        21 | 31 => {
            sent();
            if j == 0 {
                gain(3)
            } else {
                lost(3)
            }
        }
        22 => assert_eq!(plus(g, ally()), 2),
        23 => delta(id, 1, 0),
        24 => {
            sent();
            assert_eq!(plus(g, ally()), 1);
            assert_eq!(plus(g, find(b, ART)), 1)
        }
        27 => {
            sent();
            assert_eq!(plus(g, ally()), 1)
        }
        28 => {
            gain(1);
            assert_eq!(plus(g, id), 1);
            assert!(kw(g, id, Menace))
        }
        29 => lost(1),
        30 => {
            assert_eq!(energy(g), 1);
            attack(g, i, ally());
            assert_eq!(pt(g, ally()), (3, 2))
        }
        32 => assert!(has(g, &a.hand, ALLY)),
        33 if j == 1 => delta(big(), -1, -1),
        33 | 89 => {
            let life = a.life;
            cast(g, i, "Shock", vec![Target::Player(A)]);
            assert_eq!(g.player(A).life, life);
        }
        35 => {
            gone(ART);
            drew(1)
        }
        36 | 78 | 92 => assert!(has(g, &a.hand, n)),
        37 => {
            sent();
            gain(3);
            lost(3);
            drew(1);
            assert_eq!(opponent.hand.len() + 1, enemy.hand.len());
            assert_eq!(plus(g, find(g, "Gigantosaurus")), 3)
        }
        39 => {
            sent();
            assert_eq!(a.exile.len(), 2)
        }
        41 => {
            sent();
            assert!(kw(g, ally(), Flying));
            drew(1)
        }
        42 => {
            assert!(has(g, &opponent.hand, BIG));
            assert_eq!(a.hand.len(), before.hand.len() + 2)
        }
        43 | 62 | 97 => {
            assert_eq!(a.hand.len(), before.hand.len());
            assert_eq!(a.library.len() + 1, before.library.len());
        }
        44 => {
            sent();
            assert_eq!(a.hand.len(), before.hand.len() + 3);
            assert!(has(g, &a.hand, "Storm Crow"))
        }
        46 => {
            sent();
            drew(1)
        }
        47 => {
            sent();
            drew(2)
        }
        48 => {
            sent();
            gone(BIG);
            let life = a.life;
            cast(g, i, "Shock", vec![Target::Object(ally())]);
            assert!(has(g, &g.player(A).hand, n));
            assert_eq!(g.player(A).life, life / 2)
        }
        49 => {
            sent();
            drew(2);
            assert!(g.obj(token("Planet")).tapped)
        }
        50 => {
            sent();
            drew(2);
            gain(2)
        }
        51 => assert!(kw(g, host(), Defender)),
        53 => {
            sent();
            gone(BIG)
        }
        54 => {
            sent();
            lost(1)
        }
        55 => {
            sent();
            delta(big(), -1, -1)
        }
        57 => {
            assert!(has(g, &a.exile, "Bone Saw"));
            gain(2)
        }
        58 => {
            assert!(has(g, &a.exile, n));
            assert!(has(g, &a.exile, "Shock"))
        }
        60 if j == 0 => assert!(kw(g, ally(), Trample)),
        60 => {
            assert_eq!(plus(g, id), 3);
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { index: 1, .. })))
        }
        61 => {
            let crow = find(g, "Storm Crow");
            assert_eq!(pt(g, token("Zombie")), (2, 2));
            assert!(g.obj(id).tapped);
            cast(g, i, "Murder", vec![Target::Object(crow)]);
            assert!(has(g, &g.player(A).exile, "Storm Crow"));
        }
        63 => {
            gone(ART);
            gain(2)
        }
        64 if j == 0 => assert!(kw(g, id, Deathtouch)),
        64 => delta(id, 2, -2),
        66 => {
            sent();
            assert_eq!(a.library.len() + 1, before.library.len());
            assert_eq!(a.hand.len(), before.hand.len())
        }
        67 => {
            sent();
            drew(2)
        }
        68 => {
            sent();
            lost(3);
            assert_eq!(opponent.hand.len() + 1, enemy.hand.len())
        }
        69 => {
            sent();
            drew(1);
            assert_eq!(plus(g, ally()), 1)
        }
        70 => {
            sent();
            drew(1);
            gain(2)
        }
        71 => {
            delta(big(), -2, -2);
            assert_eq!(charge(g, id), 2)
        }
        72 => {
            assert!(has(g, &a.exile, n));
            assert_eq!(pt(g, token("Human")), (1, 1))
        }
        73 => assert!(kw(g, id, Flying)),
        77 => assert!(kw(g, ally(), Lifelink)),
        79 => {
            sent();
            delta(big(), -2, -2)
        }
        82 => {
            delta(ally(), 2, 2);
            assert!(kw(g, ally(), Trample))
        }
        83 => {
            lost(2);
            assert!(has(g, &a.graveyard, "Runeclaw Bear"))
        }
        86 => {
            assert_eq!(plus(g, ally()), 2);
            assert!(has(g, &a.exile, "Storm Crow"))
        }
        87 => {
            gone(ART);
            assert!(has(g, &a.hand, "Storm Crow"))
        }
        88 => assert_eq!(g.obj(id).regen_shields, 1),
        90 => assert_eq!(pt(g, token("Wolf")), (1, 1)),
        91 => {
            let bot = token("Robot");
            assert_eq!(pt(g, bot), (2, 2));
            assert!(g.obj(bot).tapped)
        }
        93 => assert_eq!(before.library.len(), a.library.len() + 1),
        94 => {
            sent();
            drew(2);
            gain(-2)
        }
        98 => {
            delta(ally(), 2, 2);
            if j == 1 {
                sent()
            } else {
                assert_eq!(a.hand.len() + 1, before.hand.len())
            }
        }
        _ => panic!("uncovered {i}"),
    }
}
