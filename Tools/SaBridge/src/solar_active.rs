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
        12041, 12044, 12045, 12046, 12047, 12048, 12049, 12051, 12052, 12067, 12070, 12071, 12086,
        12087, 12088, 12103, 12104, 12114, 12116, 12117, 12118, 12119, 12120, 12121, 12124, 12125,
        12126, 12129, 12131, 12132, 12134, 12135, 12136, 12137, 12139, 12140, 12141, 12142, 12143,
        12144, 12145, 12146, 12147, 12148, 12153, 12154, 12190, 12191, 12192, 12193, 12194, 12195,
        12198, 12234, 12254, 12255, 12257, 12259, 12260, 12287, 12291, 12292, 12295, 12296, 12297,
        12300, 12303, 12310, 12335, 12336, 12337, 12338, 12339, 12340, 12341, 12342, 12343, 12344,
        12345, 12355, 12356, 12357, 12358, 12359, 12360, 12361, 12376, 12377, 12378, 12379, 12380,
        12381, 12387, 12388, 12389, 12390, 12391, 12392, 12393, 12396, 12410, 12411, 12412, 12413,
        12414, 12415, 12416, 12417, 12418, 12419, 12420, 12421, 12422, 12423, 12424, 12427, 12435,
        12443, 12448, 12452, 12460, 12470, 12478, 12479, 12480, 12481, 12482, 12483, 12484, 12485,
        12486, 12487, 12488, 12489, 12493, 12519, 12525, 12532, 12533, 12538, 12539, 12541, 12542,
        12543, 12544, 12545, 12546, 12547, 12548, 12549, 12550, 12551, 12552, 12553, 12554, 12555,
        12556, 12557, 12558, 12559, 12560, 12561, 12562, 12563, 12564, 12565, 12566, 12567, 12568,
        12569, 12570, 12571, 12572, 12573, 12574, 12575, 12576, 12577, 12582, 12606, 12607, 12618,
        12628, 12650, 12660,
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
                    Target::Object(o) => g.obj(*o).card.name != if i == 115 { ALLY } else { BIG },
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
                    117 => ART,
                    183 => "Runeclaw Bear",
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
                picks: vec![usize::from(matches!(i,79..=85|128..=130|152|153))],
            },
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            Decision::PickNumber {
                purpose: mtg_engine::decision::Purpose::PayCost,
                max,
                ..
            } if matches!(i,86..=91|100..=104) => Action::PickNumber { n: max },
            Decision::Allocate {
                purpose: mtg_engine::decision::Purpose::ManaCombination,
                spec,
                ..
            } => Action::Allocate {
                amounts: vec![spec.total, 0],
            },
            Decision::Arrange {
                purpose:
                    mtg_engine::decision::Purpose::Scry | mtg_engine::decision::Purpose::Surveil,
                cards,
                ..
            } => Action::Arrange {
                piles: vec![vec![], cards],
            },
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
    if key(r) == 26 && matches!(g.pending(), Decision::Arrange { .. }) {
        return m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)));
    }
    if sel.variable.is_some() {
        return m.choices.iter().position(|c| c.key == "choice:2");
    }
    if sel.hand_menu.is_some() {
        if matches!(key(r), 12 | 92 | 178) {
            let pos=m.choices.iter().position(|x|matches!(&x.answer,Answer::Submit(Action::Cast{choices,..}) if choices.kicked)).expect("missing kicker");
            assert!(m.choices[pos].label.contains("增幅"));
            return Some(pos);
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
        146 => "Raging Goblin",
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
const PILOT: &str = "Ancient Brontodon";
const AIR: &str = "Wind Drake";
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
        .find(|&&id| g.obj(id).card.name == n && !g.obj(id).token && g.obj(id).moved_from.is_some())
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

fn count(g: &Game, id: ObjectId, kind: &str) -> i32 {
    *g.obj(id)
        .counters
        .get(&CounterKind::Named(kind.into()))
        .unwrap_or(&0)
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let n = name(r);
    let i = key(r);
    let id = source_id(g, n);
    let a = g.player(A);
    let b = g.player(B);
    assert_eq!(g.obj(id).controller, A);
    assert_eq!(g.obj(id).zone, Zone::Battlefield);
    if matches!(i,1..=4|6|8|43|50|68..=75|77..=78|86|88..=91|105..=114|137|138) {
        assert!(g.obj(id).tapped)
    }
    if matches!(i, 1..=9 | 59) {
        assert_eq!(g.memory(id).unwrap().chosen_colors.len(), 1);
    }
    match i {
        0 => assert!(has(g, &b.hand, BIG)),
        9 | 25 | 116 => {
            let c = g.obj(id).attached_to.unwrap();
            assert!(g.is_creature(c));
            match i {
                9 => assert!(g
                    .card_view(c)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, Keyword::ProtectionFrom(_, Some(_))))),
                25 => assert!(kw(g, c, Keyword::Menace)),
                _ => assert!(kw(g, c, Keyword::Haste)),
            }
        }
        15 => assert_eq!(num(g, "Rabbit"), 1),
        16 => assert_eq!(a.library.len(), 19),
        23 | 36 => assert_eq!(a.hand.len(), 1),
        26 => assert_eq!(num(g, "Clue"), 1),
        48 => assert!(kw(g, id, Keyword::Trample)),
        52 => assert!(kw(g, id, Keyword::Defender)),
        125..=127 => assert_eq!(count(g, id, "FADE"), 5),
        135 => assert_eq!(plus(g, id), 4),
        143 => assert!(has(g, &b.graveyard, "Idle Thoughts")),
        146 => assert_eq!(a.exile.len() + b.exile.len(), 1),
        162 => assert_eq!(pt(g, find(g, BIG)), (3, 3)),
        179 | 180 => assert_eq!(plus(g, id), 3),
        184 => assert_eq!(a.life + b.life, 79),
        _ => (),
    }
}
fn can(g: &Game, id: ObjectId, j: usize) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a,Action::Activate{index,..} if *index==j))
}
fn before(g: &mut Game, i: usize, id: ObjectId) {
    if !matches!(i, 35..=40 | 44 | 54 | 141 | 182) {
        next(g, i)
    }
    match i {
        18 | 121 => {
            tap(g, find(g, ALLY));
        }
        22 => {
            let land = g.player(A).hand[0];
            let a = g
                .legal_actions_of_card(A, land)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            sub(g, a);
            settle(g, i);
        }
        24 => next(g, i),
        25 | 26 => {
            g.dev(mtg_engine::DevOp::Move {
                card: id,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
            settle(g, i);
        }
        33 | 40 | 44 | 163 => counter(g, find(g, ALLY), CounterKind::P1P1, 2),
        53 | 132 => cast(g, i, "Raise the Alarm", vec![]),
        56 => {
            assert!(!can(g, id, 0));
            attack(g, i, id);
        }
        57 => cast(g, i, "Bone Saw", vec![]),
        67 => tap(g, find(g, "Abbey Griffin")),
        79..=85 | 128..=130 | 152..=155 => {
            assert!(!can(g, id, 0));
            main(g, B, i);
            let cast_id = at(
                g,
                &g.player(B).hand,
                if i == 154 { "Runeclaw Bear" } else { "Shock" },
            );
            let ts = if i == 154 {
                vec![]
            } else {
                vec![Target::Player(A)]
            };
            sub(g, Action::cast(cast_id, ts));
            advance(g, i, |h| {
                matches!(h.pending(),Decision::Priority{player}if player==A) && !h.stack.is_empty()
            });
        }
        148 => cast(g, i, "Shock", vec![Target::Object(find(g, ALLY))]),
        160 | 161 | 176 | 177 => {
            assert!(!can(g, id, 0));
            next(g, i);
            assert!(!can(g, id, 0));
            next(g, i);
            assert_eq!(count(g, id, "SPORE"), 3)
        }
        _ => (),
    }
}
fn choose(g: &Game, id: ObjectId, i: usize, j: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let gy = |n| Target::Object(at(g, &g.player(A).graveyard, n));
    let targets = match (i, j) {
        (10 | 11 | 39 | 58 | 61 | 64 | 127 | 142 | 143 | 162, _)
        | (21 | 45 | 165, 0)
        | (173, 1) => vec![obj(BIG)],
        (14, _) => vec![obj(AIR)],
        (18 | 121, _) | (164, 0) | (165, 1) => vec![obj(ALLY)],
        (19 | 21, 1) | (42 | 46 | 49 | 126, _) => vec![obj("Forest")],
        (24, _) => vec![gy("Storm Crow"), gy("Forest")],
        (28 | 30 | 37 | 125 | 147 | 149 | 183, _) | (145, 0) | (164, 1) => vec![Target::Player(B)],
        (31, 1) => vec![gy("Ornithopter")],
        (32, _) => vec![Target::Player(A), Target::Player(B)],
        (43, _) => vec![obj("Forest"), obj("Plains")],
        (57, _) => vec![Target::Object(token(g, "Clue"))],
        (60, _) => vec![obj("Goblin Piker")],
        (66, _) => vec![obj(SMALL)],
        (67, _) => vec![obj("Abbey Griffin")],
        (93..=98, _) => vec![obj(PILOT)],
        (144, 0) => vec![gy("Storm Crow")],
        (179 | 180, _) => vec![Target::Object(id)],
        _ => vec![],
    };
    let mut actions = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .filter(|a| matches!(a,Action::Activate{index,..} if *index==j))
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
        let desired = match i {
            139 | 140 => ALLY,
            27 => "Llanowar Elves",
            _ => ART,
        };
        (
            t != targets,
            c.x.abs_diff(2),
            t.len().abs_diff(targets.len()),
            cost.contains(&id),
            !has(g, &cost, desired),
            !has(g, &c.tap, PILOT),
        )
    });
    actions
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("missing {i} {j} {:?}", g.legal_actions_of_card(A, id)))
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
    let mut a = practice::bot(&g, A);
    if i == 152 {
        if matches!(a,Action::Cast{ref choices,..} if choices.face_down) {
            sub(&mut g, a);
            settle(&mut g, i);
            let c = source_id(&g, n);
            assert_eq!(pt(&g, c), (2, 2));
            assert!(g.obj(c).form.face_down);
            g = original.clone();
            a = Action::cast(source, vec![]);
        }
    }
    assert!(
        matches!(a,Action::Cast{card,..}|Action::PlayLand{card,..}if card==source),
        "AI {i} {a:?}"
    );
    sub(&mut g, a);
    settle(&mut g, i);
    resolved(&g, r);
    let mut id = source_id(&g, n);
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
        sub(h, a);
        settle(h, i);
    };
    if matches!(i, 12 | 92 | 178) {
        for kicked in [false, true] {
            let mut h = original.clone();
            let mut a = Action::cast(source, vec![]);
            let Action::Cast {
                ref mut choices, ..
            } = a
            else {
                unreachable!()
            };
            choices.kicked = kicked;
            sub(&mut h, a);
            settle(&mut h, i);
            let c = source_id(&h, n);
            if i == 178 {
                assert_eq!(
                    h.battlefield
                        .iter()
                        .filter(|&&o| h.obj(o).token && h.obj(o).tapped && h.obj(o).card.name == n)
                        .count(),
                    2 * usize::from(kicked)
                );
            } else {
                assert_eq!(
                    plus(&h, c),
                    if kicked {
                        if i == 12 {
                            1
                        } else {
                            2
                        }
                    } else {
                        0
                    }
                )
            }
        }
    }
    if matches!(i, 4 | 52 | 121) {
        let mut h = original.clone();
        if i == 121 {
            tap(&mut h, find(&original, BIG));
        }
        let a = choose(&h, source, i, usize::from(i != 4));
        submit(&mut h, a);
        assert!(has(&h, &h.player(A).graveyard, n));
        assert_eq!(h.player(A).hand.len(), 1);
        if i == 52 {
            assert!(has(&h, &h.player(A).hand, n))
        }
        if i == 121 {
            assert!(!h.obj(find(&h, BIG)).tapped)
        }
    }
    before(&mut g, i, id);
    if matches!(i, 25 | 26) {
        id = at(&g, &g.player(A).graveyard, n)
    }
    if i == 18 {
        assert!(!can(&g, id, 0));
        let def = mtg_engine::card::CardDef::parse(
            "Name:Test Gideon\nManaCost:2 W\nTypes:Planeswalker Gideon\nLoyalty:4",
        )
        .unwrap();
        g.dev(mtg_engine::DevOp::Put {
            owner: A,
            def: def.into(),
            zone: Zone::Battlefield,
            count: 1,
            ready: true,
            bottom: false,
        })
        .unwrap();
        settle(&mut g, i);
    }
    if i == 23 {
        let mut h = g.clone();
        let a = choose(&h, id, i, 1);
        for invalid in [
            vec![],
            vec![find(&h, ALLY)],
            vec![find(&h, BIG)],
            vec![find(&h, PILOT); 2],
        ] {
            let mut bad = a.clone();
            let Action::Activate {
                ref mut choices, ..
            } = bad
            else {
                unreachable!()
            };
            choices.tap = invalid;
            assert!(h.check_action(A, &bad).is_err());
        }
        submit(&mut h, a);
        assert_eq!(pt(&h, id), (6, 5));
        assert!(h.is_creature(id));
        next(&mut h, i);
        assert!(!h.is_creature(id))
    }
    if i == 115 {
        let a = choose(&g, id, i, 1);
        submit(&mut g, a);
        attack(&mut g, i, id);
        assert_eq!(plus(&g, find(&g, ALLY)), 1);
    }
    if matches!(i, 120 | 137 | 138) {
        let pilot = find(&g, PILOT);
        for _ in 0..if i == 120 { 1 } else { 2 } {
            let mut a = choose(&g, id, i, 0);
            let Action::Activate {
                ref mut choices, ..
            } = a
            else {
                unreachable!()
            };
            let pick = if g.obj(pilot).tapped {
                *g.battlefield
                    .iter()
                    .find(|&&o| g.obj(o).card.name == PILOT && !g.obj(o).tapped)
                    .unwrap()
            } else {
                pilot
            };
            choices.cost_picks = vec![vec![pick]];
            let old = count(&g, id, "CHARGE");
            submit(&mut g, a);
            assert!(g.obj(pick).tapped);
            assert_eq!(count(&g, id, "CHARGE"), old + pt(&g, pick).0);
        }
        if i == 120 {
            assert!(
                g.is_creature(id) && kw(&g, id, Keyword::Flying) && kw(&g, id, Keyword::Vigilance)
            )
        }
    }
    let total = script
        .lines()
        .filter(|l| l.starts_with("A:AB$ ") && !l.starts_with("A:AB$ Mana"))
        .count();
    for j in 0..total {
        let mut h = g.clone();
        if matches!((i, j), (45 | 160 | 161, 1)) {
            let a = choose(&h, id, i, 0);
            submit(&mut h, a);
        }
        let a = choose(&h, id, i, j);
        let b = h.clone();
        if i == 24 {
            for targets in 0..2 {
                let partial = b.legal_actions_of_card(A,id).into_iter().find(|a|
                    matches!(a,Action::Activate{choices,..} if choices.x==2 && choices.targets.iter().flatten().count()==targets)).unwrap();
                let mut fork = b.clone();
                submit(&mut fork, partial);
                assert_eq!(
                    fork.player(A).exile.len() + fork.player(B).exile.len(),
                    targets
                );
                assert_eq!(fork.player(A).hand, b.player(A).hand);
                assert!(has(&fork, &fork.player(A).graveyard, n));
            }
        }
        if i == 124 {
            let mut repeat = h.clone();
            for _ in 0..3 {
                submit(&mut repeat, a.clone());
            }
            let mut three = repeat.clone();
            main(&mut three, B, i);
            assert!(three.battlefield.contains(&id));
            submit(&mut repeat, a.clone());
            main(&mut repeat, B, i);
            assert!(has(&repeat, &repeat.player(A).graveyard, n))
        }
        // The isolated planeswalker fixture has no printing in the client catalog.
        if i == 18 {
            sub(&mut h, a);
            settle(&mut h, i)
        } else {
            submit(&mut h, a);
        }
        verify(&mut h, &b, i, j, id, n);
        if matches!(i,86..=91|100..=104) {
            next(&mut h, i);
            g = h;
        }
    }
    if script.lines().any(|l| l.starts_with("A:AB$ Mana")) {
        let actions = g.legal_mana_actions(A, &|o| o == id);
        assert!(!actions.is_empty(), "mana {n} {:?}", g.obj(id).counters);
        for a in actions {
            let mut h = g.clone();
            let Action::ActivateMana { index, color, .. } = a else {
                unreachable!()
            };
            submit(&mut h, a.clone());
            let produced = h
                .player(A)
                .pool
                .units()
                .iter()
                .filter(|m| m.source == Some(id))
                .count();
            let expected = match (i, index) {
                (137, 1) => g
                    .battlefield
                    .iter()
                    .filter(|&&o| g.obj(o).controller == A && g.is_creature(o))
                    .count(),
                (138, 1) => g
                    .battlefield
                    .iter()
                    .filter(|&&o| {
                        g.obj(o).controller == A
                            && g.chars(o).types.has(mtg_engine::card::CardType::Artifact)
                    })
                    .count(),
                _ => 1,
            };
            assert_eq!(produced, expected, "{n} {index} {color:?}");
            if matches!(i,86..=91|100..=104) && (!matches!(i, 87 | 100..=104) || index == 1) {
                assert_eq!(count(&h, id, "STORAGE"), 0)
            }
            if i == 17 {
                assert_eq!(h.player(A).life, g.player(A).life - i32::from(index == 1))
            }
            if i == 47 {
                assert!(has(&h, &h.player(A).graveyard, n))
            }
            if i == 182 {
                assert!(h.obj(id).tapped);
                main(&mut h, B, i);
                assert!(!h.obj(id).tapped)
            }
            if matches!(i, 122 | 123) {
                for _ in 1..3 {
                    submit(&mut h, a.clone())
                }
                let mut three = h.clone();
                main(&mut three, B, i);
                assert!(three.battlefield.contains(&id));
                submit(&mut h, a.clone());
                main(&mut h, B, i);
                assert!(has(&h, &h.player(A).graveyard, n))
            }
        }
    }
}

fn verify(g: &mut Game, b: &Game, i: usize, j: usize, id: ObjectId, n: &str) {
    use mtg_engine::{card::CardType, mana::Color};
    use Keyword::*;
    let a = g.player(A);
    let p = b.player(A);
    let op = g.player(B);
    let o = b.player(B);
    let ally = if i == 148 {
        at(b, &p.graveyard, ALLY)
    } else {
        find(b, ALLY)
    };
    let big = if i == 0 {
        at(b, &o.hand, BIG)
    } else {
        find(b, BIG)
    };
    let forest = find(b, "Forest");
    let air = find(b, AIR);
    let inc = |c, x| assert_eq!(plus(g, c), plus(b, c) + x);
    let draw = |x: usize| {
        assert_eq!(a.library.len() + x, p.library.len());
        assert_eq!(a.hand.len(), p.hand.len() + x);
    };
    let gone = || assert!(has(g, &a.graveyard, n));
    let art = |c| assert!(g.chars(c).types.has(CardType::Artifact));
    let body = |c, x, y| {
        assert!(g.is_creature(c));
        assert_eq!(pt(g, c), (x, y))
    };
    let gain = |c, k: Keyword| assert!(!kw(b, c, k.clone()) && kw(g, c, k));
    let delta = |c, x: i32, y: i32| {
        let old = pt(b, c);
        assert_eq!(pt(g, c), (old.0 + x, old.1 + y))
    };
    let tapped = |c| assert!(!b.obj(c).tapped && g.obj(c).tapped);
    let untap = |c| assert!(b.obj(c).tapped && !g.obj(c).tapped);
    let shield = |c| assert_eq!(g.obj(c).regen_shields, b.obj(c).regen_shields + 1);
    let top = || *p.library.last().unwrap();
    if matches!(i, 0 | 17 | 23 | 35..=41 | 44 | 54 | 56) {
        assert!(!can(g, id, j), "once {n}")
    }
    match i {
        0 => {
            body(id, 3, 3);
            inc(id, 3);
            art(id)
        }
        9 => assert!(has(g, &a.hand, n)),
        10 => {
            assert!(g.chars(big).colors.contains(&Color::U));
            assert!(g.chars(big).colors.contains(&Color::G))
        }
        11 | 58 => art(big),
        12 | 184 => shield(id),
        13 => gain(id, Reach),
        14 => {
            tapped(air);
            assert_eq!(g.obj(air).damage, 1);
            main(g, B, i);
            assert!(g.obj(air).tapped)
        }
        15 | 16 => {
            gone();
            assert_eq!(a.life, p.life + 3);
            if i == 15 {
                assert_eq!(num(g, "Rabbit"), 2)
            } else {
                assert_eq!(a.library.len() + 1, p.library.len())
            }
        }
        17 => {
            body(id, 7, 7);
            inc(id, 7);
            art(id)
        }
        18 | 121 => untap(ally),
        19 if j == 0 => {
            gain(ally, Trample);
            gain(id, Trample);
            assert!(!kw(g, big, Trample))
        }
        19 | 21 | 46 | 49 if i != 21 || j == 1 => {
            assert!(g.chars(forest).types.has(CardType::Land));
            let x = match i {
                46 => 1,
                49 => 3,
                _ => 4,
            };
            body(forest, x, x);
            if i != 19 {
                assert!(kw(g, forest, Haste))
            }
            if i == 46 {
                assert!(kw(g, forest, Indestructible) && kw(g, forest, Vigilance))
            }
            main(g, B, i);
            assert!(!g.is_creature(forest))
        }
        20 => {
            body(id, 2, 3);
            art(id)
        }
        21 => assert!(!g.can_block(big, ally)),
        22 => body(id, 7, 7),
        23 => {
            body(id, 8, 7);
            inc(id, 2)
        }
        24 => {
            gone();
            assert_eq!(a.exile.len(), 2);
            assert_eq!(a.hand.len(), p.hand.len())
        }
        25 | 26 => {
            assert!(has(g, &a.hand, n));
            if i == 26 {
                assert_eq!(num(g, "Clue") + 1, num(b, "Clue"))
            }
        }
        27 => {
            gone();
            assert!(has(g, &a.graveyard, "Llanowar Elves"));
            assert!(has(g, &g.battlefield, PILOT))
        }
        28 => {
            assert_eq!((a.life + 2, op.life + 2), (p.life, o.life));
            gain(id, Indestructible)
        }
        29 => {
            gone();
            let x = count(b, id, "CHARGE");
            assert_eq!(x, 2);
            for victim in ["Grizzly Bears", "Runeclaw Bear"] {
                assert!(has(g, &op.graveyard, victim));
            }
            for kept in [ALLY, ART, BIG, AIR, "Forest"] {
                assert!(has(g, &g.battlefield, kept))
            }
        }
        30 => {
            gone();
            assert_eq!(op.hand.len() + 1, o.hand.len());
            assert_eq!(op.life + 3, o.life)
        }
        31 if j == 0 => {
            gone();
            draw(1)
        }
        31 => assert!(has(g, &g.battlefield, "Ornithopter")),
        32 => {
            draw(1);
            assert_eq!(op.hand.len(), o.hand.len() + 1);
            let a = choose(g, id, i, j);
            sub(g, a);
            settle(g, i);
            assert_eq!(num(g, "Treasure"), 1)
        }
        33 | 65 | 118 => draw(1),
        34 => {
            gain(id, Menace);
            inc(id, 1)
        }
        35 => {
            inc(id, 2);
            draw(2)
        }
        36 => {
            assert!(!p.hand.is_empty());
            inc(id, p.hand.len() as i32)
        }
        37 => {
            inc(id, 2);
            assert_eq!(op.life + 1, o.life)
        }
        38 => inc(id, 2),
        39 => {
            inc(id, 1);
            assert!(has(g, &op.graveyard, BIG));
            assert_eq!(g.obj(id).damage, 4)
        }
        40 => {
            inc(id, 2);
            inc(ally, 2)
        }
        41 => {
            inc(id, 2);
            gain(id, Trample)
        }
        42 => {
            inc(forest, 2);
            body(forest, 2, 2);
            assert!(kw(g, forest, Haste))
        }
        43 => {
            gone();
            tapped(forest);
            tapped(find(b, "Plains"))
        }
        44 => {
            inc(id, 3);
            draw(2)
        }
        45 if j == 0 => tapped(big),
        45 => {
            gone();
            draw(1)
        }
        47 => body(id, 3, 3),
        48 => {
            gain(id, Flying);
            assert!(!kw(g, id, Trample))
        }
        50 => {
            body(id, 3, 3);
            gain(id, Trample)
        }
        51 => {
            body(id, 4, 2);
            art(id)
        }
        52 => assert!(!kw(g, id, Defender)),
        53 => {
            gain(ally, Vigilance);
            delta(ally, 1, 1);
            delta(big, 0, 0)
        }
        54 => {
            inc(id, 1);
            assert_eq!(num(g, "Merfolk"), 2);
            body(token(g, "Merfolk"), 1, 1)
        }
        55 => {
            assert_eq!(a.hand.len() + 1, p.hand.len());
            let t = token(g, "Knight");
            body(t, 2, 2);
            assert!(kw(g, t, Vigilance))
        }
        56 => {
            untap(id);
            inc(id, 1)
        }
        57 => {
            let c = token(b, "Clue");
            body(c, 3, 1);
            gain(c, Flying);
            art(c)
        }
        59 => assert_eq!(
            op.graveyard.len() + a.graveyard.len(),
            o.graveyard.len() + p.graveyard.len() + 1
        ),
        60 => gain(find(b, "Goblin Piker"), Haste),
        61 => {
            delta(big, 1, 0);
            art(big)
        }
        62 => delta(find(b, "Avian Changeling"), 1, 0),
        63 => {
            gain(find(b, "Avian Changeling"), DoubleStrike);
            gain(id, DoubleStrike)
        }
        64 => {
            inc(big, 1);
            art(big);
            gone()
        }
        66 => tapped(find(b, SMALL)),
        67 => {
            let t = find(b, "Abbey Griffin");
            untap(t);
            delta(t, 1, 1)
        }
        68..=78 => {
            assert_eq!(num(g, "Clue"), 1);
            tapped(id)
        }
        79..=85 | 128..=130 | 152..=155 => {
            let spell = if i == 154 { "Runeclaw Bear" } else { "Shock" };
            assert!(has(g, &op.graveyard, spell));
            assert_eq!(a.life, p.life);
            if i == 129 {
                assert_eq!(pt(g, find(g, n)), (1, 1))
            } else if i <= 130 {
                gone()
            } else {
                tapped(id)
            }
            if i >= 154 {
                assert_eq!(a.hand.len() + 1, p.hand.len())
            }
        }
        86..=91 | 100..=104 => {
            tapped(id);
            assert_eq!(count(g, id, "STORAGE"), 1)
        }
        92 => delta(id, 2, 0),
        93..=98 => {
            let c = find(b, PILOT);
            let (x, y) = [(2, -2), (0, 3), (1, -1), (0, 2), (1, 1), (2, 0)][i - 93];
            delta(c, x, y);
            tapped(id);
            main(g, B, i);
            assert_eq!(pt(g, c), (pt(b, c).0 + x, pt(b, c).1 + y))
        }
        99 => {
            let c = token(g, "Gnome");
            body(c, 1, 1);
            art(c)
        }
        105..=109 | 166..=171 => {
            assert!(a.library[..if i == 166 { 2 } else { 1 }].contains(&top()));
            assert_eq!(a.library.len(), p.library.len())
        }
        110..=114 | 172..=175 if j == 0 => {
            assert_eq!(a.library.len() + 1, p.library.len());
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 1);
            assert!(has(g, &a.graveyard, &b.obj(top()).card.name))
        }
        115 => {
            gone();
            gain(ally, Hexproof);
            gain(ally, Indestructible);
            assert!(!kw(g, find(b, ART), Indestructible))
        }
        116 => delta(b.obj(id).attached_to.unwrap(), 1, 0),
        117 => {
            gain(id, Indestructible);
            assert!(has(g, &a.hand, ART))
        }
        119 | 124 | 134 | 181 => delta(id, 1, 0),
        125..=127 => {
            assert_eq!(count(g, id, "FADE") + 1, count(b, id, "FADE"));
            assert_eq!(op.exile.len() + a.exile.len(), 1);
            if i == 125 {
                assert_eq!(op.hand.len() + 1, o.hand.len())
            }
            if i == 126 {
                assert!(has(g, &a.exile, "Forest"))
            }
            if i == 127 {
                assert!(has(g, &op.exile, BIG))
            }
            g.dev(mtg_engine::DevOp::Move {
                card: id,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
            settle(g, i);
            assert_eq!(g.player(A).exile.len() + g.player(B).exile.len(), 0)
        }
        131 | 132 => draw(1),
        133 => {
            assert_eq!(g.battlefield.len(), b.battlefield.len() + 1);
            assert_eq!(a.library.len() + 1, p.library.len())
        }
        135 => inc(id, 1),
        136 => {
            assert_eq!(a.library.len() + 1, p.library.len());
            assert_eq!(a.hand.len(), p.hand.len());
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 1)
        }
        139 | 140 => {
            gain(id, if i == 139 { Indestructible } else { Flying });
            inc(id, 1);
            assert!(has(g, &a.graveyard, ALLY))
        }
        142 | 143 => assert_eq!(g.chars(big).colors, [Color::W]),
        144 if j == 0 => assert!(has(g, &a.exile, "Storm Crow")),
        145 if j == 0 => assert_eq!(op.exile.len(), 1),
        144..=146 | 151 => {
            assert!(a.graveyard.is_empty() && op.graveyard.is_empty());
            assert!(has(g, &a.exile, n));
            if i == 145 || i == 146 {
                draw(1)
            }
        }
        147 => {
            assert_eq!(op.library.len(), o.library.len() + o.graveyard.len());
            assert!(op.graveyard.is_empty())
        }
        148 => {
            assert!(has(g, &a.hand, ALLY));
            assert!(has(g, &a.graveyard, "Storm Crow"));
            gone()
        }
        149 => {
            gone();
            assert_eq!(op.exile.len(), o.graveyard.len());
            assert!(op.graveyard.is_empty())
        }
        150 => {
            assert_eq!(a.library.len(), p.library.len() + p.graveyard.len());
            assert!(a.graveyard.is_empty())
        }
        156 | 157 => {
            assert_eq!(op.life + 1, o.life);
            assert_eq!(a.life + 1, p.life);
            assert_eq!(g.obj(air).damage, i32::from(i == 156));
            assert_eq!(g.obj(big).damage, i32::from(i == 157))
        }
        158 => {
            gone();
            draw(1)
        }
        159 => {
            gone();
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 2);
            assert_eq!(a.hand.len(), p.hand.len() + 1);
            assert_eq!(a.library.len() + 2, p.library.len())
        }
        160 | 161 | 176 | 177 if j == 0 => {
            assert_eq!(count(g, id, "SPORE"), 0);
            body(token(g, "Saproling"), 1, 1)
        }
        160 | 161 => {
            assert_eq!(num(g, "Saproling"), 0);
            assert_eq!(a.life, p.life + 2)
        }
        162 => delta(big, -1, -1),
        163 => inc(ally, 1),
        164 if j == 1 => assert_eq!((a.life, op.life), (p.life + 2, o.life - 2)),
        165 if j == 0 => assert_eq!(g.obj(big).damage, 2),
        164 | 165 => assert!(g
            .card_view(ally)
            .keywords
            .iter()
            .any(|k| matches!(k, Protection(_)))),
        173 => {
            gone();
            assert!(has(g, &op.graveyard, BIG))
        }
        179 => gain(id, Flying),
        180 => gain(id, Shroud),
        183 => {
            gone();
            assert!(has(g, &op.graveyard, "Runeclaw Bear"));
            assert_eq!(op.hand.len() + 1, o.hand.len())
        }
        _ => panic!("unverified {i}:{j}"),
    }
}
