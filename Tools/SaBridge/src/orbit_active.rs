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
// The cohort is interleaved across lanes. Keep the case numbers pinned
// even when an unrelated card is deferred from the release.
fn key(r: &Value) -> usize {
    const SEQUENCES: &[u64] = &[
        11201, 11204, 11207, 11211, 11219, 11225, 11230, 11234, 11242, 11247, 11263, 11267, 11272,
        11273, 11275, 11277, 11296, 11300, 11301, 11304, 11306, 11308, 11315, 11316, 11322, 11326,
        11333, 11339, 11341, 11342, 11349, 11350, 11351, 11358, 11362, 11363, 11365, 11379, 11385,
        11387, 11388, 11392, 11394, 11395, 11400, 11404, 11407, 11409, 11410, 11412, 11417, 11419,
        11426, 11427, 11431, 11436, 11440, 11443, 11444, 11447, 11449, 11455, 11458, 11460, 11461,
        11462, 11463, 11466, 11472, 11490, 11491, 11498, 11502, 11509, 11510, 11512, 11525, 11531,
        11532, 11533, 11535, 11553, 11557, 11558, 11560, 11562, 11564, 11566, 11577, 11579, 11580,
        11584, 11589, 11590, 11591, 11592, 11595, 11602, 11604, 11607, 11608, 11609, 11610, 11611,
        11613, 11614, 11618, 11623, 11624, 11626, 11630, 11633, 11635, 11639, 11642, 11644, 11646,
        11651, 11656, 11660, 11661, 11662, 11671, 11672, 11674, 11676, 11681, 11684, 11685, 11686,
        11687, 11689, 11693, 11696, 11697, 11698, 11699, 11704, 11709, 11710, 11715, 11719, 11726,
        11727, 11728, 11729, 11734, 11735, 11737, 11744, 11756, 11761, 11766, 11771, 11781, 11795,
        11808, 11809, 11822, 11830, 11833, 11836, 11841, 11844, 11845, 11846, 11854, 11858, 11859,
        11862, 11866, 11868, 11870, 11871, 11876, 11877, 11879, 11880, 11882, 11889, 11892, 11896,
        11898, 11908, 11912, 11917, 11918, 11927, 11941, 11949, 11950, 11960, 11966, 11968, 11969,
        11972, 11975, 11976, 11978, 11980, 11982, 11984, 11990, 11994, 11996, 11999, 12002, 12004,
        12010, 12018, 12031, 12034, 12038,
    ];
    SEQUENCES
        .binary_search(&r["seq"].as_u64().unwrap())
        .unwrap()
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == n && !g.obj(x).token)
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
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{e:?} {a:?}"));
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
                    Target::Object(o) => g.obj(*o).card.name != if i == 96 { ALLY } else { BIG },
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
                    210 => "Savannah Lions",
                    136 => ART,
                    120 | 137 => HOST,
                    _ => "Plains",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != want);
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::PickOptions {
                picks: vec![usize::from(matches!(i, 20 | 30 | 105))],
            },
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
    if sel.variable.is_some() {
        return m.choices.iter().position(|c| c.key == "choice:2");
    }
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
        96 => ALLY,
        24 => "Storm Crow",
        65 => "Raging Goblin",
        138 => "Boon Satyr",
        _ => BIG,
    };
    m.choices.iter().position(|x| {
        x.key
            .strip_prefix("card:")
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| g.obj(ObjectId(n - 1)).card.name == wanted)
    })
}
fn at(g: &Game, ids: &[ObjectId], n: &str) -> ObjectId {
    *ids.iter()
        .find(|&&x| g.obj(x).card.name == n && !g.obj(x).token)
        .expect(n)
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
const LEG: &str = "Isamaru, Hound of Konda";
const HOST: &str = "Grizzly Bears";
const SMALL: &str = "Fugitive Wizard";

fn tap(g: &mut Game, id: ObjectId) {
    g.dev(mtg_engine::DevOp::Tap {
        card: id,
        tapped: true,
    })
    .unwrap();
}
fn counter(g: &mut Game, id: ObjectId, kind: CounterKind, delta: i32) {
    g.dev(mtg_engine::DevOp::Counters {
        card: id,
        kind,
        delta,
    })
    .unwrap();
}

fn source_id(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n && g.obj(id).moved_from.is_some())
        .expect(n)
}
fn num(g: &Game, t: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&x| g.obj(x).token && g.characteristics(x).types.has_subtype(t))
        .count()
}
fn token(g: &Game, t: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).token && g.characteristics(x).types.has_subtype(t))
        .expect(t)
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let id = find(g, name(r));
    assert_eq!(g.obj(id).controller, A);
    assert!(!has(g, &g.player(A).hand, name(r)));
    let i = key(r);
    match i {
        9 => {
            let t = token(g, "Germ");
            assert_eq!(pt(g, t), (4, 4));
            assert!(kw(g, t, Keyword::Lifelink) && kw(g, t, Keyword::Vigilance));
        }
        25 => assert_eq!(plus(g, id), 2),
        31 | 46 | 72 | 113 | 133 | 140 => assert!(g.obj(id).tapped),
        35 => assert_eq!(
            pt(g, id),
            (
                g.obj(id).card.pt.unwrap().0 + 1,
                g.obj(id).card.pt.unwrap().1 + 1
            )
        ),
        65 => assert_eq!(pt(g, find(g, ALLY)), (3, 2)),
        67 => assert_eq!(plus(g, id), 5),
        94 => assert_eq!(num(g, "Soldier"), 2),
        107 => assert_eq!(g.player(A).life, 44),
        110 => {
            let colors = g
                .battlefield
                .iter()
                .filter(|&&c| g.obj(c).controller == A && g.obj(c).tapped)
                .map(|&c| g.obj(c).card.name.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            assert!(!colors.is_empty());
            assert_eq!(plus(g, id), colors.len() as i32);
        }
        114 => assert!(kw(g, id, Keyword::Defender) && kw(g, id, Keyword::Indestructible)),
        115 => assert_eq!(num(g, "Goblin"), 2),
        174 | 175 => assert_eq!(plus(g, id), 3),
        191 => assert_eq!(num(g, "Food"), 1),
        207 => assert_eq!(plus(g, id), 1),
        _ => (),
    }
}
fn can(g: &Game, id: ObjectId, j: usize) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a,Action::Activate{index,..}if *index==j))
}
fn before(g: &mut Game, i: usize, id: ObjectId) {
    if matches!(i, 7 | 51 | 76 | 127 | 132 | 136 | 196) {
        if i == 196 {
            next(g, i)
        }
        main(g, B, i);
        advance(g, i, |h| {
            h.active == A
                && h.step == Step::Upkeep
                && h.stack.is_empty()
                && matches!(h.pending(),Decision::Priority{player}if player==A)
        });
        return;
    }
    if !matches!(i, 125 | 139) {
        next(g, i)
    }
    match i {
        1 | 26 | 36 | 87 | 94 | 175 | 178 => {
            if i == 178 {
                next(g, i);
                next(g, i)
            }
            attack(g, i, find(g, if i == 94 { HOST } else { ALLY }));
        }
        2 | 112 | 116 => next(g, i),
        14 => {
            let cards = g.player(A).library.len();
            attack(g, i, id);
            assert_eq!(g.player(A).library.len() + 1, cards);
        }
        18 => cast(g, i, "Skullport Merchant", vec![]),
        19 => {
            tap(g, id);
            cast(g, i, ALLY, vec![]);
            assert!(!g.obj(id).tapped)
        }
        31 => cast(g, i, "Shock", vec![Target::Object(find(g, ART))]),
        33 | 160 | 190 => tap(g, find(g, ALLY)),
        39 | 70 | 212 => {
            if i == 70 {
                next(g, i);
                next(g, i)
            }
            for _ in 0..if i == 70 { 3 } else { 1 } {
                cast(g, i, "Ornithopter", vec![])
            }
        }
        40 | 59 | 68 | 81 | 95 => attack(g, i, id),
        73 | 186 => cast(g, i, "Raise the Alarm", vec![]),
        78 | 103 => {
            tap(g, find(g, "Forest"));
            tap(g, find(g, "Plains"))
        }
        82 => {
            tap(g, find(g, LEG));
            tap(g, find(g, "Jasmine Boreal"))
        }
        92 | 151 | 176 => {
            attack(g, i, id);
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            sub(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(find(g, BIG), id)],
                },
            );
            settle(g, i);
            if i == 151 {
                assert_eq!(pt(g, id), (2, 2))
            }
        }
        98 => cast(g, i, "Shivan Dragon", vec![]),
        102 => cast(g, i, "Bone Saw", vec![]),
        89 | 106 => tap(g, id),
        134 => {
            next(g, i);
            next(g, i)
        }
        139 => {
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            let c = token(g, "Mutant");
            sub(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(c, Target::Player(B))],
                },
            );
            settle(g, i)
        }
        140 => cast(g, i, HOST, vec![]),
        155 => {
            advance(g, i, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let attackers = [id, find(g, ALLY), find(g, "Avian Changeling")]
                .into_iter()
                .map(|c| (c, Target::Player(B)))
                .collect();
            sub(g, Action::DeclareAttackers { attackers });
            settle(g, i);
            assert_eq!(pt(g, id), (4, 3));
        }
        171 | 194 => {
            if i == 171 {
                counter(g, id, CounterKind::P1P1, 2)
            }
            let hand = at(g, &g.player(A).hand, "Evolving Wilds");
            let play = g
                .legal_actions_of_card(A, hand)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            sub(g, play);
            settle(g, i);
            let land = find(g, "Evolving Wilds");
            let sacrifice = choose(g, land, i, 0);
            sub(g, sacrifice);
            settle(g, i);
            if i == 171 {
                assert_eq!(plus(g, id), 3)
            } else {
                let t = token(g, "Plant");
                assert_eq!(pt(g, t), (0, 1))
            }
        }
        195 => counter(g, find(g, ALLY), CounterKind::P1P1, 1),
        199 => attack(g, i, find(g, "Walking Corpse")),
        _ => (),
    }
}
fn choose(g: &Game, id: ObjectId, i: usize, j: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let gy = |n| Target::Object(at(g, &g.player(A).graveyard, n));
    let targets = match i {
        2 => vec![obj(BIG), obj(SMALL)],
        3 | 11 | 19 | 20 | 30 | 35 | 54 | 59 | 123 | 135 | 143 | 158 | 165 | 172 | 189 | 192
        | 204 | 212 => vec![obj(BIG)],
        4 => vec![obj("Avian Changeling")],
        61 | 121 => vec![obj("Giant Spider")],
        5 | 167 => vec![obj(BIG), obj(SMALL)],
        8 => vec![obj("Snow-Covered Forest")],
        9 | 49 if j == 1 => vec![obj(ALLY)],
        17 | 32 | 99 | 125 | 156 => vec![Target::Player(B)],
        21 if j == 0 => vec![gy("Storm Crow"), gy("Serra Angel")],
        29 | 33 | 67 | 97 | 131 | 160 | 161 | 174 | 175 | 180 | 185 | 186 | 190 | 116 | 122
            if !matches!(
                (i, j),
                (67, 0) | (161, 1) | (174, 1) | (175, 1) | (186, 1) | (190, 0)
            ) =>
        {
            vec![obj(ALLY)]
        }
        39 => vec![obj("Ornithopter")],
        40 => vec![gy("Storm Crow")],
        41 | 124 | 129 | 181 if i != 181 || j == 1 => vec![obj("Mountain")],
        47 | 104 | 152 | 174 | 202 => vec![obj("Forest")],
        65 => vec![obj(BIG)],
        66 => vec![gy("Storm Crow")],
        69 | 108 | 119 => vec![obj(ART)],
        73 => vec![Target::Object(token(g, "Soldier"))],
        75 => vec![obj("Grayscaled Gharial")],
        76 => vec![gy("Storm Crow")],
        78 if j == 0 => vec![obj("Forest")],
        78 | 103 => vec![obj("Forest"), obj("Plains")],
        82 if j == 0 => vec![obj(LEG)],
        82 => vec![obj(LEG), obj("Jasmine Boreal")],
        84 | 86 => vec![obj("Wind Drake")],
        85 | 211 if j == 0 => vec![obj(SMALL)],
        95 => vec![obj(ALLY)],
        105 | 197 | 199 => vec![obj("Walking Corpse")],
        109 => vec![gy(LEG)],
        127 => vec![gy("Abbey Griffin")],
        138 => vec![Target::Object(
            *g.player(A)
                .graveyard
                .iter()
                .find(|&&c| {
                    matches!(
                        g.obj(c).card.name.as_str(),
                        "Baleful Eidolon" | "Boon Satyr"
                    )
                })
                .unwrap(),
        )],
        139 => vec![Target::Object(token(g, "Mutant"))],
        141 => vec![obj("Ancient Brontodon")],
        145 => vec![obj(HOST)],
        155 => vec![obj(ALLY), obj(BIG)],
        163 => vec![obj("Bone Saw")],
        168 => vec![gy("Ornithopter")],
        181 => vec![Target::Object(id)],
        183 => vec![obj("Bone Saw"), obj("Bonesplitter")],
        191 if j == 0 => vec![Target::Object(token(g, "Food"))],
        193 => vec![obj("Wind Drake")],
        194 => vec![gy("Forest")],
        211 if j == 1 => vec![obj("Bone Saw")],
        _ => vec![],
    };
    let x = if i == 144 { 1 } else { 2 };
    let mut actions = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .filter(|a| matches!(a,Action::Activate{index,..}if *index==j))
        .collect::<Vec<_>>();
    actions.sort_by_key(|a| {
        let Action::Activate { choices: c, .. } = a else {
            unreachable!()
        };
        let t = c.targets.iter().flatten().copied().collect::<Vec<_>>();
        let cost = c
            .sacrifice
            .iter()
            .chain(c.cost_picks.iter().flatten())
            .copied()
            .collect::<Vec<_>>();
        (
            t != targets,
            c.x.abs_diff(x),
            if matches!(i, 5 | 167) {
                t.len().abs_diff(2)
            } else {
                0
            },
            cost.contains(&id),
            !has(g, &cost, ART),
            !c.modes.contains(&0),
        )
    });
    actions.into_iter().next().unwrap_or_else(|| {
        panic!(
            "missing {i} {j} {:?}",
            g.legal_actions_of_card(A, id)
                .iter()
                .map(|a| if let Action::Activate { index, .. } = a {
                    *index
                } else {
                    999
                })
                .collect::<Vec<_>>()
        )
    })
}
pub(super) fn check(g: Game, r: &Value) {
    run(g, r, None)
}
pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, rp: &[Value]) {
    run(g, r, Some((f, rp)))
}
fn run(mut g: Game, r: &Value, mut proof: Option<(&mut Vec<Value>, &[Value])>) {
    let i = key(r);
    let n = name(r);
    let original = g.clone();
    let source = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card,..}|Action::PlayLand{card,..} if card==source),
        "AI {i} {a:?}"
    );
    sub(&mut g, a);
    settle(&mut g, i);
    resolved(&g, r);
    let id = source_id(&g, n);
    before(&mut g, i, id);
    if i == 24 {
        g.dev(mtg_engine::DevOp::Move {
            card: id,
            zone: Zone::Graveyard,
            bottom: false,
        })
        .unwrap();
        settle(&mut g, i);
    }
    let script = practice::printing(n).script;
    let mut submit = |h: &mut Game, a: Action| {
        let oid = match &a {
            Action::Activate { source, .. } | Action::ActivateMana { source, .. } => *source,
            _ => unreachable!(),
        };
        let a = if let Some((frames, replies)) = &mut proof {
            replay(h, r, h.obj(oid).zone, a, frames, replies)
        } else {
            a
        };
        let cost = match &a {
            Action::Activate { index, choices, .. }
                if matches!(
                    i,
                    11 | 41 | 57 | 76 | 94 | 101 | 115 | 132 | 149 | 170 | 177
                ) || i == 67 && *index == 1
                    || i == 18 && *index == 0 =>
            {
                let cards = choices
                    .sacrifice
                    .iter()
                    .chain(choices.cost_picks.iter().flatten())
                    .copied()
                    .collect::<Vec<_>>();
                assert_eq!(cards.len(), 1);
                let x = cards[0];
                assert_eq!(h.obj(x).controller, A);
                let foreign = *h
                    .battlefield
                    .iter()
                    .find(|&&c| h.obj(c).controller == B)
                    .unwrap();
                for picks in [vec![foreign], vec![x, x]] {
                    let mut wrong = a.clone();
                    let Action::Activate {
                        choices: ref mut c, ..
                    } = wrong
                    else {
                        unreachable!()
                    };
                    c.sacrifice.clear();
                    c.cost_picks = vec![picks];
                    let mut copy = h.clone();
                    assert!(copy.submit(A, wrong).is_err());
                    assert_eq!(copy.battlefield, h.battlefield);
                }
                Some(x)
            }
            _ => None,
        };
        if let Action::Activate { index, .. } = &a {
            if matches!(
                (i, *index),
                (69, 1) | (110, 0) | (19 | 54 | 123 | 135 | 189 | 192, 0)
            ) {
                alternate_choices(h, r, oid, &a, &mut proof);
            }
        }
        sub(h, a);
        if let Some(x) = cost {
            assert!(!h.battlefield.contains(&x) && !h.stack.is_empty())
        }
        settle(h, i)
    };
    if i == 167 {
        assert_eq!(plus(&g, id), 1);
        let mut h = original.clone();
        sub(&mut h, Action::cast(source, vec![]));
        advance(&mut h, i, |s| {
            matches!(
                s.pending(),
                Decision::PickOptions {
                    purpose: mtg_engine::decision::Purpose::ChooseEffect,
                    ..
                }
            )
        });
        sub(&mut h, Action::PickOptions { picks: vec![1] });
        settle(&mut h, i);
        let c = find(&h, n);
        assert_eq!(plus(&h, c), 0);
        assert!(kw(&h, c, Keyword::Haste) && !can(&h, c, 0));
    }
    if i == 195 {
        for x in [4, 5] {
            let mut h = original.clone();
            let mut a = Action::cast(source, vec![]);
            let Action::Cast {
                ref mut choices, ..
            } = a
            else {
                unreachable!()
            };
            choices.x = x;
            sub(&mut h, a);
            settle(&mut h, i);
            assert_eq!(plus(&h, find(&h, n)), x as i32);
            assert_eq!(h.player(A).hand.len(), usize::from(x == 5));
        }
    }
    if let Some(need) = g.crew_need(id) {
        assert!(!g.is_creature(id));
        let mut h = g.clone();
        let example = h
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{choices,..}if !choices.tap.is_empty()))
            .unwrap();
        let pay = |pilots| {
            let mut action = example.clone();
            let Action::Activate {
                ref mut choices, ..
            } = action
            else {
                unreachable!()
            };
            choices.tap = pilots;
            action
        };
        let pilot = find(&h, "Ancient Brontodon");
        for wrong in [vec![], vec![pilot, pilot], vec![id], vec![find(&h, BIG)]] {
            assert!(h.check_action(A, &pay(wrong)).is_err())
        }
        if need > 1 {
            assert!(h.check_action(A, &pay(vec![find(&h, ALLY)])).is_err())
        }
        submit(&mut h, pay(vec![pilot]));
        assert!(h.is_creature(id) && h.obj(pilot).tapped);
        assert_eq!(pt(&h, id), h.obj(id).card.pt.unwrap());
        assert!(h.check_action(A, &pay(vec![pilot])).is_err());
        next(&mut h, i);
        assert!(!h.is_creature(id));
    }
    if i == 81 {
        let mut h = original.clone();
        assert!(!can(&h, source, 1));
        let c = find(&h, ALLY);
        attack(&mut h, i, c);
        advance(&mut h, i, |q| {
            matches!(q.pending(), Decision::DeclareBlockers { .. })
        });
        sub(&mut h, Action::DeclareBlockers { blocks: vec![] });
        settle(&mut h, i);
        let a = choose(&h, source, i, 1);
        submit(&mut h, a);
        assert!(has(&h, &h.player(A).hand, ALLY) && h.obj(find(&h, n)).tapped);
        main(&mut h, B, i);
        assert_eq!(h.player(B).life, 40);
        assert_eq!(h.obj(find(&h, "Raging Goblin")).controller, A);
    }
    let mana = script
        .lines()
        .filter(|l| l.starts_with("A:AB$ Mana"))
        .count();
    if mana > 0 {
        let actions = g.legal_mana_actions(A, &|o| o == id);
        assert!(!actions.is_empty(), "mana {n}");
        for a in actions {
            let mut h = g.clone();
            submit(&mut h, a);
            let colors = h.player(A).pool.counts();
            let count = h
                .player(A)
                .pool
                .units()
                .iter()
                .filter(|u| u.source == Some(id))
                .count();
            let expected = match i {
                99 => g
                    .battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).controller == A && g.is_creature(c) && pt(&g, c).0 >= 4)
                    .count(),
                203 => pt(&g, id).1 as usize,
                _ => 1,
            };
            assert_eq!(count, expected, "{n}");
            match i {
                37 => assert!(has(&h, &h.player(A).graveyard, n)),
                56 | 60 => assert_eq!(colors[5], 0),
                75 => assert_eq!(colors[3], 1),
                79 => assert_eq!(h.player(A).life, g.player(A).life - 1),
                99 | 140 => assert_eq!(colors[4] as usize, expected),
                _ => assert_eq!(colors[5] as usize, expected),
            }
        }
    }
    let total = script
        .lines()
        .filter(|l| l.starts_with("A:AB$ ") && !l.starts_with("A:AB$ Mana"))
        .count();
    for j in 0..total {
        let mut h = g.clone();
        let oid = match i {
            20 | 24 | 31 | 45 | 51 | 53 | 97 | 111 | 132 | 136 | 154 | 196 | 200 => {
                at(&h, &h.player(A).graveyard, n)
            }
            21 if j == 1 => at(&h, &h.player(A).graveyard, n),
            _ => id,
        };
        match (i, j) {
            (91 | 153, 1) => {
                let a = choose(&h, id, i, 0);
                sub(&mut h, a);
                settle(&mut h, i);
                if i == 153 {
                    next(&mut h, i)
                }
            }
            (172, 2) => {
                main(&mut h, B, i);
                advance(&mut h, i, |q| {
                    matches!(q.pending(), Decision::DeclareAttackers { .. })
                });
                let big = find(&h, BIG);
                sub(
                    &mut h,
                    Action::DeclareAttackers {
                        attackers: vec![(big, Target::Player(A))],
                    },
                );
                advance(
                    &mut h,
                    i,
                    |q| matches!(q.pending(),Decision::Priority{player}if player==A),
                );
            }
            (183, 1) => {
                for name in ["Bone Saw", "Bonesplitter"] {
                    let c = find(&h, name);
                    tap(&mut h, c)
                }
            }
            _ => (),
        }
        let a = choose(&h, oid, i, j);
        let Action::Activate { choices: ref c, .. } = a else {
            unreachable!()
        };
        if matches!(i, 5 | 167) {
            let big = find(&h, BIG);
            let single=h.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==[vec![Target::Object(big)]])).unwrap();
            let mut fork = h.clone();
            submit(&mut fork, single);
            assert_eq!(fork.obj(big).damage, 2);
            assert_eq!(fork.obj(find(&h, SMALL)).damage, 0);
        }
        if matches!((i, j), (16, 1) | (90, 0) | (176, 1) | (48, 3)) {
            use mtg_engine::mana::Color;
            assert_eq!(c.modes, [0]);
            for mode in 1..if i == 48 { 2 } else { 5 } {
                let mut variant = a.clone();
                let Action::Activate {
                    ref mut choices, ..
                } = variant
                else {
                    unreachable!()
                };
                choices.modes = vec![mode];
                let mut fork = h.clone();
                submit(&mut fork, variant);
                if i == 48 {
                    let old = pt(&h, id);
                    assert_eq!(pt(&fork, id), (old.0 - 1, old.1 + 1))
                } else {
                    assert_eq!(fork.chars(id).colors, [Color::ALL[mode]])
                }
            }
        }
        let x = c.x as i32;
        let b = h.clone();
        submit(&mut h, a);
        verify(&mut h, &b, i, j, oid, n, x);
    }
    if matches!(i, 9 | 49 | 45 | 51 | 54 | 196) {
        let mut h = if matches!(i, 45 | 51 | 196) {
            original
        } else {
            g.clone()
        };
        if i == 54 {
            h.dev(mtg_engine::DevOp::Move {
                card: id,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
            settle(&mut h, i);
        }
        let oid = match i {
            45 | 51 | 196 => source,
            54 => at(&h, &h.player(A).graveyard, n),
            _ => id,
        };
        let a = choose(&h, oid, i, total);
        let b = h.clone();
        submit(&mut h, a);
        match i {
            9 | 49 => {
                let c = find(&h, ALLY);
                assert_eq!(h.obj(id).attached_to, Some(c));
                assert_eq!(pt(&h, c), if i == 9 { (6, 5) } else { (3, 6) });
                if i == 9 {
                    assert_eq!(num(&h, "Germ"), 0);
                    assert!(kw(&h, c, Keyword::Vigilance) && kw(&h, c, Keyword::Lifelink))
                }
                let mut retarget = choose(&h, id, i, total);
                let Action::Activate {
                    ref mut choices, ..
                } = retarget
                else {
                    unreachable!()
                };
                choices.targets = vec![vec![Target::Object(find(&h, BIG))]];
                assert!(h.clone().submit(A, retarget.clone()).is_err());
                let other = find(&h, ART);
                let Action::Activate {
                    ref mut choices, ..
                } = retarget
                else {
                    unreachable!()
                };
                choices.targets = vec![vec![Target::Object(other)]];
                submit(&mut h, retarget);
                assert_eq!(pt(&h, c), (2, 1));
                assert_eq!(h.obj(id).attached_to, Some(other));
                if i == 49 {
                    let animate = choose(&h, id, i, 0);
                    submit(&mut h, animate);
                    assert!(h.is_creature(id) && h.obj(id).attached_to.is_none());
                    assert_eq!(pt(&h, other), (1, 1));
                }
            }
            45 | 196 => {
                assert!(has(&h, &h.player(A).graveyard, n));
                assert_eq!(h.player(A).library.len() + 1, b.player(A).library.len())
            }
            51 => assert!(has(&h, &h.player(A).hand, "Plains")),
            54 => assert!(h
                .battlefield
                .iter()
                .any(|&o| h.obj(o).card.name == n && kw(&h, o, Keyword::Haste))),
            _ => unreachable!(),
        }
    }
}
fn alternate_choices(
    g: &Game,
    r: &Value,
    id: ObjectId,
    a: &Action,
    proof: &mut Option<(&mut Vec<Value>, &[Value])>,
) {
    use mtg_engine::decision::Purpose;
    let i = key(r);
    let keyword = matches!(i, 69 | 110);
    let target = match i {
        69 => find(g, ART),
        110 => id,
        _ => find(g, BIG),
    };
    for pick in 0..if keyword { 3 } else { 2 } {
        let mut h = g.clone();
        if !keyword && pick == 1 {
            tap(&mut h, target)
        }
        sub(&mut h, a.clone());
        advance(&mut h, i, |s| {
            matches!(
                s.pending(),
                Decision::PickOptions {
                    purpose: Purpose::ChooseKeyword | Purpose::TapOrUntap,
                    ..
                }
            )
        });
        assert_eq!(practice::entry_followup::source(&h), Some(id));
        let sel = Selection::default();
        let menu = practice::menu(&h, &sel, false).unwrap();
        let labels: &[&str] = match i {
            69 => &["飞行", "践踏", "敏捷"],
            110 => &["飞行", "先攻", "敏捷"],
            _ => &["横置", "重置"],
        };
        assert_eq!(
            menu.choices
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            labels
        );
        let choice = &menu.choices[pick];
        let Answer::Submit(answer) = choice.answer.clone() else {
            panic!("expected a choice")
        };
        if let Some((frames, replies)) = proof {
            let seq = frames.len() + 1;
            let mut ids = practice::Printings::default();
            let key = r["key"].as_str().unwrap();
            ids.set_fixture(id, key);
            let mut view = views(
                &h,
                &ids,
                &LibraryMemory::default(),
                "Constructed",
                1,
                true,
                &sel,
            )
            .remove(0);
            let mut req = followup_request(&h, id, &ids, &sel, &menu, A).unwrap();
            req["requestId"] = json!(seq);
            assert_eq!(req["options"][pick]["id"], choice.key);
            view["request"] = req;
            view["awaitingInput"] = true.into();
            frames.push(json!({"seq":seq,"name":name(r),"result":{"view":view,"index":pick,"key":key,"option":choice.key,"operation":"followup"}}));
            if let Some(v) = replies.get(seq - 1) {
                assert_eq!(v["name"], name(r));
                assert_eq!(v["seq"], seq);
                assert_eq!(v["key"], key);
                assert_eq!(v["error"], "");
                assert_eq!(v["calls"], 1);
                assert_eq!(v["index"], pick);
            }
        }
        sub(&mut h, answer);
        settle(&mut h, i);
        if keyword {
            let options = [
                Keyword::Flying,
                if i == 69 {
                    Keyword::Trample
                } else {
                    Keyword::FirstStrike
                },
                Keyword::Haste,
            ];
            for (j, k) in options.into_iter().enumerate() {
                assert_eq!(kw(&h, target, k), j == pick)
            }
        } else {
            assert_eq!(h.obj(target).tapped, pick == 0)
        }
    }
}
fn verify(g: &mut Game, b: &Game, i: usize, j: usize, id: ObjectId, n: &str, x: i32) {
    use mtg_engine::card::CardType;
    use mtg_engine::mana::Color;
    use Keyword::*;
    let a = g.player(A);
    let p = b.player(A);
    let op = g.player(B);
    let o = b.player(B);
    let ally = || find(b, ALLY);
    let big = || find(b, BIG);
    let art = || find(b, ART);
    let fly = || find(b, "Wind Drake");
    let own = |h: &Game, t: &str| {
        h.battlefield
            .iter()
            .filter(|&&c| h.obj(c).controller == A && h.obj(c).card.name == t)
            .count()
    };
    let delta = |c, y: i32, z: i32| {
        let old = pt(b, c);
        assert_eq!(pt(g, c), (old.0 + y, old.1 + z), "{n}")
    };
    let gain = |v: i32| assert_eq!(a.life - p.life, v);
    let loss = |v: i32| assert_eq!(o.life - op.life, v);
    let drew = |v: usize| {
        assert_eq!(a.hand.len(), p.hand.len() + v);
        assert_eq!(a.library.len() + v, p.library.len())
    };
    let dead = || assert!(has(g, &a.graveyard, n));
    let bounced = |t| assert!(has(g, &a.hand, t), "{t}");
    let tap = |c| assert!(!b.obj(c).tapped && g.obj(c).tapped);
    let untap = |c| assert!(b.obj(c).tapped && !g.obj(c).tapped);
    let inc = |c, v| assert_eq!(plus(g, c), plus(b, c) + v);
    let key = |c, k| assert!(kw(g, c, k), "{n} {c:?}");
    let killed = |t| assert!(has(g, &op.graveyard, t), "{t}");
    let subtype = |c, t| assert!(g.chars(c).types.has_subtype(t), "{:?}", g.chars(c).types);
    let color = |c, t| assert_eq!(g.chars(c).colors, [t]);
    let body = |c, p, t| {
        assert!(g.is_creature(c));
        assert_eq!(pt(g, c), (p, t))
    };
    let land = |c| assert!(g.chars(c).types.has(CardType::Land));
    let add = |t, p, z| {
        assert_eq!(num(g, t), num(b, t) + 1, "{n}");
        let c = token(g, t);
        body(c, p, z);
        c
    };
    let regenerate = |c| assert_eq!(g.obj(c).regen_shields, b.obj(c).regen_shields + 1);
    let damage = |c, d| assert_eq!(g.obj(c).damage, b.obj(c).damage + d);
    let counters = |h: &Game, c, kind: &str| {
        *h.obj(c)
            .counters
            .get(&CounterKind::Named(kind.into()))
            .unwrap_or(&0)
    };
    let forest = || find(b, "Forest");
    let mountain = || find(b, "Mountain");
    let grave_exile = || assert!(has(g, &a.exile, n));
    let discard = |v: usize| assert_eq!(a.hand.len() + v, p.hand.len());
    let discard_op = |v: usize| {
        assert_eq!(op.hand.len() + v, o.hand.len());
        assert_eq!(op.graveyard.len(), o.graveyard.len() + v)
    };
    let swung = || find(b, "Walking Corpse");
    match i {
        0 => {
            inc(find(g, "Avian Changeling"), 1);
            inc(id, 0);
            inc(ally(), 0)
        }
        1 | 36 | 94 | 175 | 178 if i != 175 || j == 1 => {
            if i == 1 {
                dead()
            }
            if i == 36 {
                discard(1)
            }
            if i == 94 {
                assert_eq!(num(g, "Soldier"), 1)
            }
            if i == 175 {
                inc(id, -1)
            }
            if i == 178 {
                assert_eq!(counters(g, id, "SPORE"), 0)
            }
            let mut h = b.clone();
            main(&mut h, B, i);
            assert_eq!(h.player(B).life, o.life - 2);
            main(g, B, i);
            assert_eq!(g.player(B).life, o.life);
        }
        2 => {
            assert_eq!(x, 2);
            assert!(has(g, &op.hand, BIG) && has(g, &op.hand, SMALL));
            discard(2)
        }
        3 => {
            if j == 0 {
                key(big(), Changeling)
            } else {
                assert!(!g.chars(big()).types.has_subtype("Beast"))
            }
        }
        4 => inc(find(g, "Avian Changeling"), 1),
        5 | 167 => {
            damage(big(), 1);
            killed(SMALL);
            if i == 5 {
                discard(1)
            } else {
                assert!(plus(g, id) > 0)
            }
        }
        6 | 162 | 205 => inc(id, 2),
        7 => {
            dead();
            gain(4)
        }
        8 => {
            let c = find(g, "Snow-Covered Forest");
            body(c, 2, 2);
            land(c)
        }
        9 => {
            bounced(n);
            assert_eq!(num(g, "Germ"), 0)
        }
        10 => assert!(!b.chars(id).colors.is_empty() && g.chars(id).colors.is_empty()),
        11 => {
            inc(id, 1);
            damage(big(), 1);
            assert!(!g.can_block(big(), ally()))
        }
        12 => {
            inc(id, 1);
            drew(2)
        }
        13 | 164 | 208 => {
            drew(1);
            if i == 164 {
                assert_eq!(counters(g, id, "CHARGE") + 1, counters(b, id, "CHARGE"))
            }
            if i == 208 {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&c| g.obj(c).tapped && g.chars(c).types.has(CardType::Land))
                        .count(),
                    3
                )
            }
        }
        14 => {
            assert_eq!(g.obj(a.library[a.library.len() - 3]).card.name, n);
            assert!(!g.battlefield.contains(&id))
        }
        15 => {
            dead();
            key(ally(), Indestructible);
            key(art(), Indestructible);
            assert!(!kw(g, big(), Indestructible))
        }
        16 if j == 0 => delta(id, 1, 1),
        16 | 90 | 176 if i != 176 || j == 1 => color(id, Color::W),
        17 => discard_op(2),
        18 => {
            body(id, 6, 6);
            assert_eq!(num(g, "Treasure") + 1, num(b, "Treasure"))
        }
        19 | 35 | 54 | 123 | 135 | 189 | 192 | 212 => {
            tap(big());
            if matches!(i, 123 | 192) {
                discard(1)
            }
            if i == 35 {
                for c in g.battlefield.clone() {
                    if g.obj(c).controller == A && g.obj(c).card.name == "Island" {
                        g.dev(mtg_engine::DevOp::Move {
                            card: c,
                            zone: Zone::Hand,
                            bottom: false,
                        })
                        .unwrap();
                    }
                }
                assert_eq!(pt(g, id), (2, 1))
            }
        }
        20 => {
            grave_exile();
            assert!(has(g, &op.exile, BIG))
        }
        21 if j == 0 => {
            assert_eq!(x, 2);
            assert_eq!(own(g, "Storm Crow"), 1);
            assert_eq!(own(g, "Serra Angel"), 1);
            assert_eq!(a.graveyard.len(), p.graveyard.len())
        }
        21 => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, n),
        22 | 187 => {
            assert_eq!(x, 2);
            body(id, x, x);
            if i == 187 {
                key(id, Defender);
                subtype(id, "Wall")
            } else {
                subtype(id, "Construct");
                main(g, B, i);
                assert!(has(g, &g.player(A).graveyard, n))
            }
        }
        23 => {
            body(id, 2 + j as i32, 1 + j as i32);
            assert_eq!(kw(g, id, Flying), j == 0)
        }
        24 | 53 | 154 | 200 => {
            grave_exile();
            drew(1);
            gain(if i == 24 { 0 } else { -1 })
        }
        25 => {
            inc(id, -1);
            damage(big(), 1);
            gain(-1);
            loss(1);
            assert_eq!(g.obj(id).damage, 0)
        }
        26 => {
            delta(ally(), 1, 0);
            delta(art(), 0, 0)
        }
        27 => {
            inc(id, 2);
            body(id, 2, 2);
            land(id)
        }
        28 => {
            delta(id, 3, 0);
            key(id, Trample);
            assert!(!can(g, id, 0));
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, n))
        }
        29 => {
            body(ally(), 5, 5);
            key(ally(), Trample)
        }
        30 => assert!(has(g, &op.hand, BIG)),
        31 | 132 | 136 => {
            assert_eq!(own(g, n), own(b, n) + 1);
            if i == 136 {
                assert!(has(g, &a.graveyard, ART));
                delta(find(g, n), -1, 0)
            }
            if i == 31 {
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&c| g.obj(c).card.name == n && g.obj(c).tapped))
            }
        }
        32 => discard_op(1),
        33 | 160 => {
            untap(ally());
            assert!(!can(g, id, 0));
            if i == 160 {
                bounced("Forest")
            }
        }
        34 => {
            body(id, 2, 2);
            key(id, Indestructible)
        }
        37 => body(id, 5, 5),
        38 => {
            delta(id, 5, 3);
            key(id, Flying);
            key(id, Trample);
            subtype(id, "Dragon")
        }
        39 => inc(find(g, "Ornithopter"), 2),
        40 => bounced("Storm Crow"),
        41 => {
            subtype(mountain(), "Island");
            assert!(!g.chars(mountain()).types.has_subtype("Mountain"))
        }
        42 | 131 | 186 | 207 if i != 186 || j == 0 => inc(
            if matches!(i, 42 | 207) { id } else { ally() },
            if i == 131 { 2 } else { 1 },
        ),
        43 => {
            key(add("Spirit", 1, 1), Flying);
            gain(2)
        }
        44 => {
            body(id, 7, 6);
            assert_eq!(p.graveyard.len(), a.graveyard.len() + 1);
            assert_eq!(p.exile.len() + 1, a.exile.len())
        }
        45 => {
            bounced(n);
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 1)
        }
        46 => {
            dead();
            gain(if j == 0 { 4 } else { 8 })
        }
        47 => {
            body(forest(), 2, 2);
            land(forest());
            subtype(forest(), "Treefolk")
        }
        48 => match j {
            0 => key(id, Menace),
            1 => key(id, Deathtouch),
            2 => key(id, Undying),
            3 => delta(id, 1, -1),
            _ => unreachable!(),
        },
        49 => {
            body(id, 1, 5);
            key(id, Flying)
        }
        50 => {
            bounced(n);
            discard(0)
        }
        51 => bounced(n),
        196 => {
            bounced(n);
            discard(0);
            assert!(!has(g, &a.graveyard, n))
        }
        52 | 128 | 173 => {
            let (v, z) = match i {
                52 => (4, 3),
                128 => (2, 2),
                _ => (3, 3),
            };
            body(id, v, z);
            land(id);
            key(id, Changeling);
            if i != 128 {
                key(id, Vigilance)
            }
        }
        55 => {
            dead();
            loss(3);
            gain(-3);
            killed(BIG)
        }
        56 => body(id, 4, 4),
        57 => {
            gain(1);
            delta(id, 2, 2)
        }
        58 => body(id, 5, 2),
        59 => {
            damage(big(), 1);
            assert!(!g.can_block(big(), id))
        }
        60 => {
            body(id, 3, 3);
            subtype(id, "Dinosaur")
        }
        61 | 121 => {
            let c = find(g, "Giant Spider");
            color(c, Color::U);
            assert!(b.can_block(c, id) && !g.can_block(c, id));
            main(g, B, i);
            assert!(g.can_block(c, id))
        }
        62 | 114 => {
            key(id, Flying);
            assert!(!kw(g, id, Defender));
            if i == 114 {
                assert!(!kw(g, id, Indestructible))
            }
        }
        63 | 64 => {
            assert_eq!(own(g, n), 2);
            for &c in &b.battlefield {
                if b.obj(c).card.name == n {
                    delta(c, 1, 0)
                }
            }
            delta(ally(), 0, 0)
        }
        65 => {
            killed(BIG);
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 2)
        }
        66 => {
            assert!(has(g, &a.exile, "Storm Crow"));
            let t = add("Soldier", 1, 1);
            subtype(t, "Human")
        }
        67 if j == 0 => {
            inc(id, -1);
            add("Saproling", 1, 1);
        }
        67 => inc(ally(), 1),
        68 => {
            inc(id, 5);
            assert_eq!(o.life, 44)
        }
        69 => {
            if j == 0 {
                delta(art(), 1, 1)
            } else {
                key(art(), Flying)
            }
        }
        70 | 101 => {
            add("Golem", 3, 3);
            if i == 70 {
                assert_eq!(counters(b, id, "CHARGE"), 3);
                assert_eq!(counters(g, id, "CHARGE"), 0)
            }
        }
        71 => {
            discard(1);
            key(id, Flying)
        }
        72 => {
            body(id, 2, 2);
            subtype(id, "Golem")
        }
        73 => {
            let c = token(g, "Soldier");
            body(c, 4, 4);
            subtype(c, "Bear");
            subtype(c, "Soldier")
        }
        74 => {
            assert_eq!(x, 2);
            discard(1);
            killed("Bone Saw");
            assert!(has(g, &a.graveyard, ART))
        }
        75 => {
            let c = find(g, "Grayscaled Gharial");
            assert!(kw(b, c, Landwalk("Island".into())) && !kw(g, c, Landwalk("Island".into())))
        }
        76 => assert_eq!(own(g, "Storm Crow"), 1),
        77 => {
            body(id, 5, 5);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).controller == A && g.is_creature(c) && g.obj(c).tapped)
                    .count(),
                2
            )
        }
        78 | 103 => {
            untap(forest());
            if j == 1 || i == 103 {
                untap(find(g, "Plains"))
            }
            if i == 78 && j == 1 {
                next(g, i);
                assert!(g.obj(id).tapped)
            }
        }
        79 | 150 if j == 0 => {
            assert_eq!(own(g, "Mountain"), own(b, "Mountain") + 1);
            discard(1);
            if i == 79 {
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&c| g.obj(c).card.name == "Mountain" && g.obj(c).tapped))
            }
        }
        79 => {
            dead();
            drew(1)
        }
        80 => {
            body(id, 3, 4);
            land(id);
            assert!(has(g, &a.exile, "Forest"))
        }
        81 | 88 | 106 | 125 | 151 | 176 if !matches!((i, j), (106, 1) | (125, 0)) => {
            regenerate(id);
            if i == 176 {
                main(g, B, i);
                assert_eq!(plus(g, id), 1)
            }
        }
        82 => {
            untap(find(g, LEG));
            if j == 1 {
                untap(find(g, "Jasmine Boreal"))
            }
        }
        83 => {
            body(id, 3, 3);
            key(id, Flying)
        }
        84 => body(fly(), 0, 2),
        85 => assert_eq!(
            op.graveyard
                .iter()
                .filter(|&&c| g.obj(c).card.name == SMALL)
                .count(),
            2
        ),
        86 => {
            body(id, 2, 2);
            killed("Wind Drake")
        }
        87 => {
            delta(ally(), 1, 1);
            delta(art(), 0, 0)
        }
        89 => {
            drew(1);
            main(g, B, i);
            assert_eq!(plus(g, id), 1)
        }
        91 if j == 0 => {
            inc(id, 1);
            add("Soldier", 2, 2);
        }
        91 => {
            dead();
            let t = token(g, "Soldier");
            key(t, Indestructible);
            key(t, Hexproof);
            assert!(!kw(g, ally(), Indestructible))
        }
        92 => {
            delta(big(), -1, -1);
            assert!(!can(g, id, 0))
        }
        93 => {
            delta(id, 3, 3);
            key(id, Deathtouch);
            attack(g, i, id);
            main(g, B, i);
            assert_eq!(plus(g, id), 1)
        }
        95 => {
            bounced(ALLY);
            key(id, Indestructible);
            killed("Bone Saw")
        }
        96 => delta(id, 5, 5),
        97 => {
            inc(
                ally(),
                p.graveyard
                    .iter()
                    .filter(|&&c| b.obj(c).card.types.has(CardType::Land))
                    .count() as i32,
            );
            grave_exile()
        }
        98 => {
            delta(id, 1, 0);
            delta(find(g, "Shivan Dragon"), 1, 0);
            body(token(g, "Dragon"), 6, 5);
            key(token(g, "Dragon"), Flying)
        }
        99 => loss(pt(b, id).0),
        100 => {
            delta(id, -2, 2);
            assert!(!kw(g, id, Flying))
        }
        102 => {
            assert_eq!(plus(b, id), 1);
            body(id, 2, 2);
            key(id, Flying)
        }
        104 if j == 0 => {
            dead();
            body(forest(), 3, 3);
            land(forest())
        }
        104 => {
            dead();
            drew(1)
        }
        105 => regenerate(swung()),
        106 => untap(id),
        107 => {
            dead();
            regenerate(ally());
            regenerate(art())
        }
        108 | 119 => regenerate(art()),
        109 => {
            dead();
            assert_eq!(own(g, LEG), 1)
        }
        110 => {
            inc(id, -1);
            key(id, Flying)
        }
        111 => {
            grave_exile();
            assert_eq!(a.hand.len(), p.hand.len() + 1);
            assert_eq!(a.library.len() + 2, p.library.len())
        }
        112 => {
            discard(2);
            killed(BIG);
            assert!(g.battlefield.contains(&id));
            assert!(has(g, &a.graveyard, ALLY))
        }
        113 | 133 => {
            dead();
            killed(BIG);
            killed("Bone Saw");
            assert!(has(g, &a.graveyard, "Idle Thoughts"));
            assert!(g.battlefield.contains(&forest()))
        }
        115 => {
            body(id, 3, 3);
            assert_eq!(num(g, "Goblin"), 1)
        }
        116 => {
            dead();
            assert_eq!(x, 2);
            delta(ally(), x, x);
            discard(0)
        }
        117 => {
            add("Servo", 2, 2);
        }
        118 => {
            key(add("Illusion", 1, 1), Flying);
            assert_eq!(a.hand.len(), p.hand.len() + 1)
        }
        120 => {
            assert_eq!(x, 2);
            bounced(n);
            assert_eq!(own(g, HOST), 1)
        }
        122 => {
            key(ally(), Trample);
            assert_eq!(a.hand.len(), p.hand.len() + 1)
        }
        124 => {
            dead();
            body(mountain(), 3, 3);
            land(mountain());
            assert!(g.chars(mountain()).types.has(CardType::Artifact))
        }
        125 => {
            loss(4);
            assert_eq!(a.exile.len(), p.exile.len() + 1)
        }
        126 => {
            dead();
            assert_eq!(num(g, "Elf"), 3);
            body(token(g, "Elf"), 2, 2)
        }
        127 => {
            bounced(n);
            bounced("Abbey Griffin")
        }
        129 => {
            land(mountain());
            assert!(g.chars(mountain()).types.has(CardType::Artifact))
        }
        130 => {
            add("Myr", 2, 2);
        }
        134 => {
            discard(3);
            assert!(has(g, &a.exile, n));
            main(g, B, i);
            assert!(g.obj(find(g, n)).tapped)
        }
        137 => assert_eq!(own(g, HOST), 1),
        138 => {
            dead();
            bounced("Boon Satyr");
            bounced("Baleful Eidolon")
        }
        139 => {
            let t = token(g, "Mutant");
            key(t, Indestructible);
            main(g, B, i);
            assert!(g.battlefield.contains(&t))
        }
        140 => {
            inc(find(g, HOST), 1);
            inc(ally(), 0)
        }
        141 => key(find(g, "Ancient Brontodon"), Haste),
        142 => bounced(n),
        143 | 158 => {
            let c = big();
            cast(g, i, "Shock", vec![Target::Object(c)]);
            assert_eq!(g.obj(c).damage, if i == 143 { 0 } else { 1 })
        }
        144 => assert!(has(g, &a.exile, "Shock")),
        145 => {
            key(find(g, HOST), Trample);
            body(find(g, HOST), 3, 3);
            body(ally(), 2, 1)
        }
        146 | 147 => {
            damage(big(), 1);
            gain(-1);
            loss(1);
            killed(SMALL)
        }
        148 => {
            inc(id, 1);
            key(add("Hero", 3, 2), Vigilance)
        }
        149 => {
            key(id, Indestructible);
            tap(id);
            gain(1);
            loss(1)
        }
        150 => body(id, 2, 4),
        152 => {
            body(forest(), 2, 2);
            color(forest(), Color::G);
            land(forest())
        }
        153 if j == 0 => assert_eq!(counters(g, id, "CHARGE"), 1),
        153 => {
            dead();
            killed(SMALL);
            assert!(has(g, &a.graveyard, ALLY));
            assert!(g.battlefield.contains(&art()))
        }
        155 => {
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
                    blocks: vec![(big(), ally())],
                },
            );
        }
        156 => {
            loss(1);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, n))
        }
        157 => {
            inc(id, 1);
            body(id, 4, 3);
            assert!(!can(g, id, 0));
            attack(g, i, id);
            assert_eq!(num(g, "Treasure"), 1)
        }
        159 => delta(id, 1, 0),
        161 if j == 0 => {
            assert_eq!(x, 2);
            delta(ally(), 2, 0);
            tap(art());
            tap(find(g, "Ornithopter"))
        }
        161 => {
            add("Robot", 2, 2);
        }
        163 => {
            dead();
            killed("Bone Saw")
        }
        165 => {
            dead();
            drew(2)
        }
        166 => {
            assert_eq!(x, 2);
            killed("Wind Drake");
            damage(big(), 0)
        }
        168 => bounced("Ornithopter"),
        169 => {
            gain(1);
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 1)
        }
        170 => {
            delta(id, 2, 0);
            key(id, FirstStrike)
        }
        171 => {
            bounced(n);
            bounced("Forest");
            bounced("Mountain")
        }
        172 => match j {
            0 => delta(id, 1, 0),
            1 => delta(id, 0, 1),
            2 => damage(big(), 1),
            _ => unreachable!(),
        },
        174 | 175 if j == 0 => {
            inc(id, -1);
            inc(ally(), 1)
        }
        174 => {
            inc(id, -1);
            body(forest(), 3, 3);
            inc(forest(), 1)
        }
        177 => {
            damage(fly(), 1);
            damage(big(), 0)
        }
        179 => match j {
            0 => key(id, Flying),
            1 => key(id, FirstStrike),
            2 => delta(id, 1, 0),
            _ => unreachable!(),
        },
        180 => {
            key(ally(), Flying);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, ALLY))
        }
        181 if j == 0 => {
            delta(id, 1, 1);
            key(id, Landwalk("Island".into()))
        }
        181 => {
            subtype(mountain(), "Island");
            assert!(!g.chars(mountain()).types.has_subtype("Mountain"))
        }
        182 => {
            damage(big(), 1);
            damage(id, 0);
            damage(fly(), 0)
        }
        183 => {
            for s in ["Bone Saw", "Bonesplitter"] {
                let c = find(g, s);
                if j == 0 {
                    tap(c)
                } else {
                    untap(c)
                }
            }
        }
        184 => key(id, FirstStrike),
        185 => {
            assert_eq!(g.chars(ally()).colors.len(), 5);
            let test = |q: &Game, c| {
                let mut h = q.clone();
                advance(
                    &mut h,
                    i,
                    |s| matches!(s.pending(), Decision::Priority{player} if player==B),
                );
                h.submit(
                    B,
                    Action::cast(at(q, &q.player(B).hand, "Shock"), vec![Target::Object(c)]),
                )
                .is_ok()
            };
            assert!(test(b, ally()) && !test(g, ally()) && test(g, id));
        }
        186 => {
            body(id, 6, 6);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).token && g.obj(c).tapped)
                    .count(),
                2
            )
        }
        188 => {
            let t = add("Human", 1, 1);
            g.dev(mtg_engine::DevOp::Life { player: A, life: 5 })
                .unwrap();
            assert_eq!(pt(g, t), (3, 3));
            assert_eq!(pt(g, id), (2, 2));
        }
        190 => {
            if j == 0 {
                assert!(!kw(g, id, Defender))
            } else {
                untap(ally())
            }
        }
        191 if j == 0 => body(token(g, "Food"), 4, 4),
        191 => {
            dead();
            gain(3)
        }
        193 => killed("Wind Drake"),
        194 => {
            bounced("Forest");
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 2)
        }
        195 => {
            dead();
            key(ally(), Hexproof);
            key(ally(), Indestructible);
            assert!(!kw(g, art(), Indestructible))
        }
        197 => assert!(has(g, &op.exile, "Walking Corpse")),
        198 => {
            dead();
            assert!(has(g, &op.exile, BIG));
            add("Ninja", 1, 1);
        }
        199 => key(swung(), if j == 0 { Lifelink } else { Deathtouch }),
        201 => {
            discard(1);
            loss(2);
            gain(2)
        }
        202 => {
            body(forest(), 2, 2);
            subtype(forest(), "Elemental");
            land(forest())
        }
        204 => {
            dead();
            killed(BIG)
        }
        206 => {
            inc(id, 1);
            body(id, 3, 4);
            key(id, Flying);
            tap(ally());
            tap(art());
            tap(find(g, "Ancient Brontodon"))
        }
        209 => {
            damage(fly(), 1);
            damage(big(), 0);
            gain(-1);
            loss(1);
            assert_eq!(a.exile.len(), p.exile.len() + 2)
        }
        210 => {
            assert_eq!(own(g, "Savannah Lions"), 1);
            assert_eq!(counters(g, id, "VERSE"), 1)
        }
        211 => match j {
            0 => killed(SMALL),
            1 => killed("Bone Saw"),
            2 => gain(3),
            _ => unreachable!(),
        },
        _ => panic!("{n} {j}"),
    }
}
