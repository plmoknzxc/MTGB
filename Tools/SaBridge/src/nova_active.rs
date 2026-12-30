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
    r["seq"].as_u64().unwrap() as usize - 8950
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
                    Target::Object(o) => g.obj(*o).card.name != want(i),
                    Target::Player(p) => {
                        if matches!(i, 129 | 153) {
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
                let want = match i {
                    47 => "Storm Crow",
                    95 => ALLY,
                    70 | 227 => "Forest",
                    45 => "Cateran Brute",
                    290 => ALLY,
                    319 => "Bone Saw",
                    _ => "Forest",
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
                picks: vec![usize::from(i == 320)],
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
    let wanted = want(key(r));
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
fn energy(g: &Game) -> i32 {
    g.player_counter(A, &CounterKind::Named("ENERGY".into()))
}
fn charge(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id)
        .counters
        .get(&CounterKind::Named("CHARGE".into()))
        .unwrap_or(&0)
}
const LEG: &str = "Isamaru, Hound of Konda";
const HOST: &str = "Grizzly Bears";
const SMALL: &str = "Fugitive Wizard";

fn want(i: usize) -> &'static str {
    match i {
        28 | 172 | 181 => BIG,
        47 | 98 | 211 => "Storm Crow",
        337 => SMALL,
        22 | 52 | 63 | 72 | 85 | 91 | 92 | 107 | 126 | 198 | 221 | 252 | 265 | 284 | 318 | 334
        | 335 => HOST,
        _ => ALLY,
    }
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
    let i = key(r);
    let id = find(g, name(r));
    let a = g.player(A);
    assert_eq!(g.obj(id).controller, A);

    match i {
        15 => assert_eq!(num(g, "Blood"), 1),
        28 => assert_eq!(pt(g, find(g, BIG)), (3, 3)),
        30 | 279 => assert_eq!(plus(g, id), 1),
        36 => assert_eq!(a.life, 43),
        38 | 111 | 299 | 301 | 303 => assert!(g.obj(id).tapped),
        40 => assert_eq!(energy(g), 3),
        42 => assert_eq!(num(g, "Food"), 1),
        67 => assert_eq!(num(g, "Citizen"), 1),
        90 => assert_eq!(charge(g, id), 1),
        95 | 138 => assert_eq!(a.hand.len(), 1),
        108 => assert_eq!(num(g, "Food"), 3),
        109 | 235 | 280 | 281 | 283 | 287 => assert_eq!(plus(g, id), 2),
        125 => assert!(g.is_creature(id)),
        133 => assert_eq!(g.player(B).life, 43),
        196 => assert!(g
            .battlefield
            .iter()
            .any(|&x| g.obj(x).token && g.obj(x).card.name == name(r))),
        202 => assert_eq!(num(g, "Thopter"), 1),
        206 => assert_eq!(num(g, "Citizen"), 2),
        243 => assert_eq!(num(g, "Gremlin"), 2),
        260 => assert_eq!(charge(g, id), 3),
        282 => assert_eq!(plus(g, id), 3),
        286 => assert_eq!(num(g, "Treasure"), 2),
        22 | 52 | 63 | 72 | 85 | 91 | 92 | 107 | 126 | 198 | 221 | 252 | 265 | 284 | 318 | 334
        | 335 | 203 => assert!(g.obj(id).attached_to.is_some()),
        _ => (),
    }
}
fn choose(g: &Game, id: ObjectId, i: usize, j: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let gy = |n| Target::Object(at(g, &g.player(A).graveyard, n));
    let foe = |n| Target::Object(at(g, &g.player(B).graveyard, n));
    let targets = match i {
        5 | 11 | 12 | 13 | 28 | 32 | 33 | 41 | 42 | 56 | 88 | 102 | 110 | 120 | 136 | 140 | 143
        | 147 | 163 | 174 | 176 | 179 | 180 | 185 | 192 | 193 | 202 | 207 | 213 | 233 | 237
        | 241 | 249 | 257 | 278 | 285 | 297 | 298 | 320 | 324 | 329 | 331 | 340 => vec![obj(BIG)],
        3 | 8 | 26 | 49 | 50 | 87 | 104 | 106 | 115 | 152 | 153 | 160 | 178 | 188 | 205 | 210
        | 217 | 220 | 224 | 235 | 254 | 258 | 259 | 279 | 280 | 281 | 282 | 283 | 292 | 302
        | 305 | 311 | 338 => vec![obj(ALLY)],
        7 | 17 | 21 | 54 | 64 | 84 | 86 | 100 | 101 | 135 | 139 | 158 | 191 | 232 | 240 | 260
        | 262 | 263 | 295 | 309 => vec![Target::Player(B)],
        24 | 109 | 146 | 214 | 319 => vec![Target::Player(A)],
        25 | 117 => vec![obj(BIG), obj(SMALL)],
        27 => vec![obj(ALLY), obj(ART)],
        31 if j == 1 => vec![obj(ALLY)],
        107 => vec![obj(HOST)],
        34 => vec![obj("Argothian Treefolk")],
        37 => vec![obj("Bone Saw"), obj(BIG), obj("Mana Confluence")],
        43 | 48 | 99 | 145 | 167 | 189 | 246 | 247 => vec![gy("Storm Crow")],
        46 | 123 => vec![obj("Ornithopter")],
        57 if j == 0 => vec![gy("Storm Crow")],
        57 | 296 if j == 1 => vec![obj(BIG)],
        23 | 65 | 127 | 142 | 209 | 287 => vec![obj("Bone Saw")],
        76 => vec![foe("Forest"), foe("Raging Goblin")],
        78 => vec![gy(["Forest", "Shock", "Storm Crow"][j])],
        81 => vec![obj("Wind Drake")],
        85 => vec![obj("Wind Drake")],
        275 => vec![obj(BIG), Target::Player(B)],
        90 => vec![Target::Player(B), obj(BIG)],
        103 => vec![foe("Raging Goblin")],
        128 => vec![obj(ALLY)],
        130 | 274 | 330 => vec![Target::Object(id)],
        155 => match j {
            1 => vec![obj(ALLY)],
            2 | 3 => vec![Target::Player(A)],
            4 => vec![gy("Storm Crow")],
            _ => vec![],
        },
        159 if j == 1 => vec![obj(LEG)],
        159 => vec![obj(BIG)],
        165 => vec![obj("Coastline Chimera")],
        169 => vec![gy("Walking Corpse")],
        170 => vec![obj("Raging Goblin")],
        175 => vec![gy("Forest")],
        199 if j == 1 => vec![gy("Storm Crow"), gy("Shock")],
        230 | 310 => vec![obj("Forest")],
        231 => vec![obj("Mana Confluence")],
        234 => vec![obj("Llanowar Elves")],
        238 => vec![obj(LEG)],
        333 => vec![obj("Atmospheric Greenhouse")],
        _ => vec![],
    };
    let mut actions = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .filter(|a| matches!(a,Action::Activate{index,..}if *index==j))
        .collect::<Vec<_>>();
    actions.sort_by_key(|a| {
        if let Action::Activate { choices: c, .. } = a {
            let t = c.targets.iter().flatten().copied().collect::<Vec<_>>();
            let cost = c
                .sacrifice
                .iter()
                .chain(c.cost_picks.iter().flatten())
                .copied()
                .collect::<Vec<_>>();
            (
                t != targets,
                std::cmp::Reverse(t.len()),
                c.x.abs_diff(if i == 142 { 0 } else { 2 }),
                cost.contains(&id),
                !has(g, &cost, ART),
                if i == 192 {
                    cost.len().abs_diff(2)
                } else {
                    usize::MAX - cost.len()
                },
            )
        } else {
            unreachable!()
        }
    });
    actions.into_iter().next().unwrap_or_else(|| {
        panic!(
            "missing activation {i} {j} {:?}",
            g.legal_actions_of_card(A, id)
        )
    })
}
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

fn before(g: &mut Game, i: usize, id: ObjectId) {
    if matches!(i, 21 | 25 | 161) {
        main(g, B, i);
        advance(g, i, |h| {
            h.active == A
                && h.step == Step::Upkeep
                && h.pending().player() == Some(A)
                && h.stack.is_empty()
        });
    } else if !matches!(i, 4 | 104 | 123 | 176 | 332 | 337) {
        next(g, i)
    }
    match i {
        7 => {
            let life = g.player(A).life;
            let c = g.create_card(A, g.obj(find(g, ART)).card.clone(), Zone::Hand);
            sub(g, Action::cast(c, vec![]));
            settle(g, i);
            assert_eq!(g.player(A).life, life + 1)
        }
        9 => cast(g, i, BIG, vec![]),
        22 => tap(g, g.obj(id).attached_to.unwrap()),
        26 => {
            cast(g, i, "Kami of Old Stone", vec![]);
            assert_eq!(num(g, "Spirit"), 1)
        }
        33 | 80 | 81 | 140 | 278 | 331 => {
            main(g, B, i);
            let x = find(g, if i == 81 { "Wind Drake" } else { BIG });
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            sub(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(x, Target::Player(A))],
                },
            );
            settle(g, i);
            if i == 331 {
                advance(g, i, |h| {
                    matches!(h.pending(), Decision::DeclareBlockers { .. })
                });
                sub(
                    g,
                    Action::DeclareBlockers {
                        blocks: vec![(id, x)],
                    },
                );
                settle(g, i)
            }
            if i == 81 {
                advance(g, i, |h| h.step == Step::EndCombat)
            }
            if i == 278 {
                advance(g, i, |h| h.step == Step::CombatDamage)
            }
            if g.pending().player() == Some(B) {
                sub(g, Action::Pass)
            }
        }
        38 => cast(g, i, "Whitesun's Passage", vec![]),
        46 | 216 => cast(g, i, "Ornithopter", vec![]),
        166 => {
            assert_eq!(energy(g), 0);
            let mut unpaid = g.clone();
            attack(&mut unpaid, i, id);
            assert!(!unpaid.battlefield.contains(&id));
            assert!(has(
                &unpaid,
                &unpaid.player(A).graveyard,
                &g.obj(id).card.name
            ));
        }
        168 => {
            assert_eq!(energy(g), 1);
            attack(g, i, id);
            assert_eq!(energy(g), 2);
        }
        172 => {
            assert!(!g.obj(id).tapped);
            attack(g, i, id);
            assert!(g.obj(id).tapped);
            assert!(has(g, &g.player(B).graveyard, BIG));
        }
        339 => {
            let base = pt(g, id);
            let def = practice::catalog_db(&[]).get("Llanowar Elves").unwrap();
            let c = g.create_card(A, def, Zone::Hand);
            sub(g, Action::cast(c, vec![]));
            settle(g, i);
            assert_eq!(pt(g, id), (base.0 + 1, base.1 + 1));
            let mut cleanup = g.clone();
            main(&mut cleanup, B, i);
            assert_eq!(pt(&cleanup, id), base);
        }
        332 => {
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            let team = vec![find(g, ALLY), find(g, ART)];
            sub(
                g,
                Action::DeclareAttackers {
                    attackers: team.into_iter().map(|x| (x, Target::Player(B))).collect(),
                },
            );
            settle(g, i)
        }
        49 | 319 => attack(
            g,
            i,
            find(g, if i == 319 { &g.obj(id).card.name } else { ALLY }),
        ),
        58 | 246 => cast(g, i, "Raise the Alarm", vec![]),
        94 => {
            assert_eq!(plus(g, id), 0);
            next(g, i);
            assert_eq!(plus(g, id), 2)
        }
        96 => {
            let c = at(g, &g.player(A).hand, "Blaze");
            let a = g
                .legal_actions_of_card(A, c)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            sub(g, a);
            settle(g, i);
            assert_eq!(charge(g, id), 2)
        }
        98 => {
            advance(g, i, |h| {
                h.step == Step::BeginCombat
                    && h.stack.is_empty()
                    && matches!(h.pending(), Decision::Priority { .. })
            });
            assert!(has(g, &g.player(A).exile, "Storm Crow"))
        }
        118 => cast(g, i, ART, vec![]),
        123 => {
            let c = g.create_card(
                A,
                practice::catalog_db(&[]).get("Ornithopter").unwrap(),
                Zone::Hand,
            );
            sub(g, Action::cast(c, vec![]));
            settle(g, i)
        }
        135 | 146 | 276 => next(g, i),
        136 | 273 | 239 | 288 => {
            let mut team = vec![find(g, ALLY)];
            if i == 239 || i == 273 {
                team = vec![id]
            }
            if i == 288 {
                team.extend(
                    g.battlefield
                        .iter()
                        .copied()
                        .filter(|&x| g.obj(x).card.name == ART),
                )
            }
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            sub(
                g,
                Action::DeclareAttackers {
                    attackers: team.into_iter().map(|x| (x, Target::Player(B))).collect(),
                },
            );
            settle(g, i);
            advance(g, i, |h| h.step == Step::Main2);
            if i == 288 {
                assert_eq!(energy(g), 6)
            }
            if i == 239 {
                assert_eq!(num(g, "Food"), 1);
                next(g, i);
                attack(g, i, id);
                assert_eq!(num(g, "Food"), 2)
            }
            if i == 273 {
                assert_eq!(num(g, "Soldier"), 1);
                assert_eq!(pt(g, token(g, "Soldier")), (1, 1));
                next(g, i)
            }
        }
        200 => tap(g, id),
        184 | 328 => {
            g.dev(mtg_engine::DevOp::Remove { card: id }).unwrap();
        }
        190 | 313 => counter(g, id, CounterKind::P1P1, 1),
        215 | 267 => cast(g, i, "Shock", vec![Target::Object(find(g, ALLY))]),
        238 => {
            let c = g.add_commander(A, g.obj(at(g, &g.player(A).graveyard, LEG)).card.clone());
            sub(g, Action::cast(c, vec![]));
            settle(g, i)
        }
        327 | 333 => {
            let script = if i == 327 {
                practice::TEST_VIVIEN.script
            } else {
                practice::TEST_SHIP.script
            };
            let mut db = practice::catalog_db(&[script]);
            let def = db
                .get(if i == 327 {
                    "Vivien Reid"
                } else {
                    "Atmospheric Greenhouse"
                })
                .unwrap();
            g.dev(mtg_engine::DevOp::Put {
                owner: A,
                def,
                zone: Zone::Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            settle(g, i)
        }
        337 => {
            let def = practice::catalog_db(&[]).get("Candy Trail").unwrap();
            g.dev(mtg_engine::DevOp::Put {
                owner: A,
                def,
                zone: Zone::Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            settle(g, i)
        }
        _ => (),
    }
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
    let id = find(&g, n);
    if g.obj(id).form.face_down {
        let a = choose(&g, id, i, 0);
        sub(&mut g, a);
        settle(&mut g, i);
        assert!(!g.obj(id).form.face_down)
    }
    match i {
        177 => assert!(has(&g, &g.player(A).hand, "Marauder's Axe")),
        181 => assert!(has(&g, &g.player(B).hand, BIG)),
        289 => assert!(has(&g, &g.player(A).hand, "Bone Saw")),
        333 => assert!(has(&g, &g.player(A).hand, "Forest")),
        337 => {
            assert!(has(&g, &g.player(B).graveyard, SMALL));
            assert_eq!(g.obj(id).damage, 1)
        }
        _ => (),
    }
    before(&mut g, i, id);
    if i == 125 {
        // The entry animation has expired. Crew must now pay two power.
        let mut h = g.clone();
        assert!(!h.is_creature(id));
        assert_eq!(h.crew_need(id), Some(2));
        let example = h
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{choices,..} if !choices.tap.is_empty()))
            .unwrap();
        let pay = |pilots| {
            let mut a = example.clone();
            let Action::Activate {
                ref mut choices, ..
            } = a
            else {
                unreachable!()
            };
            choices.tap = pilots;
            a
        };
        let c = find(&h, ART);
        let pilot = find(&h, ALLY);
        for bad in [
            vec![c],
            vec![c, c],
            vec![find(&h, BIG)],
            vec![find(&h, "Forest")],
            vec![id],
        ] {
            assert!(h.check_action(A, &pay(bad)).is_err());
        }
        sub(&mut h, pay(vec![pilot]));
        assert!(!h.is_creature(id) && h.obj(pilot).tapped && !h.obj(c).tapped);
        settle(&mut h, i);
        assert!(h.is_creature(id));
        assert_eq!(pt(&h, id), (4, 2));
        assert!(h.check_action(A, &pay(vec![pilot])).is_err());
        next(&mut h, i);
        assert!(!h.is_creature(id));
    }
    let mut submit = |h: &mut Game, z: Zone, a: Action| {
        let a = if let Some((frames, replies)) = &mut proof {
            replay(h, r, z, a, frames, replies)
        } else {
            a
        };

        // Chosen sacrifices have to be paid while putting the ability
        // on the stack. Test the same action with an opponent’s permanent.
        let sacrifice = match &a {
            Action::Activate { index, choices, .. }
                if matches!(
                    i,
                    15 | 53
                        | 58
                        | 82
                        | 93
                        | 104
                        | 106
                        | 112
                        | 128
                        | 129
                        | 133
                        | 147
                        | 148
                        | 149
                        | 157
                        | 166
                        | 177
                        | 181
                        | 201
                        | 215
                        | 269
                        | 286
                        | 298
                        | 300
                        | 308
                        | 322
                        | 324
                        | 337
                ) || matches!(i, 45 | 73) && *index == 0
                    || i == 202 && *index == 1 =>
            {
                let payment = choices
                    .sacrifice
                    .iter()
                    .chain(choices.cost_picks.iter().flatten())
                    .copied()
                    .collect::<Vec<_>>();
                assert_eq!(payment.len(), 1, "{n} {a:?}");
                let cost = payment[0];
                assert_eq!(h.obj(cost).controller, A);
                assert!(h.battlefield.contains(&cost));
                let foreign = *h
                    .battlefield
                    .iter()
                    .find(|&&x| h.obj(x).controller == B)
                    .unwrap();
                for picks in [vec![foreign], vec![cost, cost]] {
                    let mut forged = a.clone();
                    let Action::Activate {
                        choices: ref mut c, ..
                    } = forged
                    else {
                        unreachable!()
                    };
                    c.sacrifice.clear();
                    c.cost_picks = vec![picks];
                    let mut invalid = h.clone();
                    assert!(invalid.submit(A, forged).is_err(), "{n}");
                    assert_eq!(invalid.battlefield, h.battlefield);
                    assert_eq!(invalid.stack.len(), h.stack.len());
                }
                Some(cost)
            }
            _ => None,
        };
        sub(h, a);
        if let Some(cost) = sacrifice {
            assert!(!h.battlefield.contains(&cost));
            assert!(!h.stack.is_empty());
        }
        settle(h, i)
    };
    let script = practice::printing(n).script;
    let mana = script
        .lines()
        .filter(|l| l.starts_with("A:AB$ Mana "))
        .count();
    if mana > 0 {
        let mut m = g.clone();
        if matches!(i, 62 | 307) {
            let a = choose(&m, id, i, 0);
            submit(&mut m, Zone::Battlefield, a);
            next(&mut m, i)
        }
        if i == 96 {
            next(&mut m, i)
        }
        let acts = m.legal_mana_actions(A, &|o| o == id);
        let mut seen = std::collections::BTreeSet::new();
        for a in acts {
            let Action::ActivateMana { index: j, .. } = a else {
                unreachable!()
            };
            let mut h = m.clone();
            submit(&mut h, Zone::Battlefield, a);
            seen.insert(j);
            let total = h
                .player(A)
                .pool
                .units()
                .iter()
                .filter(|u| u.source == Some(id))
                .count();
            let colors = h.player(A).pool.counts();
            let allowed: &[usize] = match (i, j) {
                (0, _) => &[0],
                (9 | 115, _) => &[3],
                (190, _) => &[1],
                (219, _) | (147, 1) => &[2],
                (1 | 62 | 147 | 307, 0)
                | (
                    61 | 81 | 111 | 124 | 156 | 162 | 196 | 223 | 228 | 238 | 245 | 253 | 261 | 303
                    | 304 | 306 | 314 | 340,
                    _,
                )
                | (96, 1) => &[5],
                (70 | 222 | 326, _) => &[1, 2, 3],
                (2, _) => &[0, 2, 4],
                (227, _) => &[0, 3, 4],
                _ => &[0, 1, 2, 3, 4],
            };
            assert!(
                colors
                    .iter()
                    .enumerate()
                    .all(|(k, &v)| v == 0 || allowed.contains(&k)),
                "{i} {j} {colors:?}"
            );
            match i {
                74 => assert_eq!(colors, [0, 1, 1, 0, 0, 0]),
                251 => assert_eq!(colors, [0, 0, 1, 1, 0, 0]),
                270 => assert_eq!(colors, [1, 1, 0, 0, 0, 0]),
                147 if j == 1 => assert_eq!(h.player(A).life + 1, m.player(A).life),
                _ => (),
            }

            let expected = match i {
                9 => 4,
                16 if j > 0 => 4,
                62 if j > 0 => 3,
                74 | 138 | 222 | 251 | 270 | 299 => 2,
                96 | 307 if j > 0 => 2,
                321 => 3,
                339 => pt(&h, id).0 as usize,
                _ => 1,
            };
            assert_eq!(total, expected, "{n} {j} {colors:?}");
            match i {
                74 | 251 | 270 | 299 => {
                    assert_eq!(h.player(A).hand.len(), m.player(A).hand.len() + 1);
                    assert!(has(&h, &h.player(A).graveyard, n))
                }
                138 => assert_eq!(colors.iter().filter(|&&x| x > 0).count(), 2),
                29 => {
                    main(&mut h, B, i);
                    assert_eq!(h.player(A).hand.len(), m.player(A).hand.len() + 1)
                }
                315 => {
                    next(&mut h, i);
                    assert!(has(&h, &h.player(A).hand, n))
                }
                62 if j > 0 => assert_eq!(energy(&h), 0),
                307 if j > 0 => assert_eq!(charge(&h, id), 0),
                _ => (),
            }
        }
        assert_eq!(seen.len(), mana, "{n} {seen:?}");
    }
    let total = script
        .lines()
        .filter(|l| l.starts_with("A:AB$ ") && !l.starts_with("A:AB$ Mana "))
        .count();
    for j in 0..total {
        let mut h = g.clone();
        let (zone, x) = match i {
            2 | 3 | 8 | 36 | 38 | 50 | 93 | 108 | 125 | 133 | 141 | 161 | 184 | 212 | 226 | 327
            | 328
                if j == 0 =>
            {
                (Zone::Graveyard, at(&h, &h.player(A).graveyard, n))
            }
            184 => (Zone::Exile, at(&h, &h.player(A).exile, n)),
            57 | 107 | 152 | 257 | 258 | 259 => {
                h = original.clone();
                (Zone::Hand, source)
            }
            _ => (Zone::Battlefield, id),
        };
        if j == 1 {
            match i {
                54 => tap(&mut h, x),
                73 => {
                    let a = choose(&h, x, i, 0);
                    submit(&mut h, zone, a);
                    assert_eq!(charge(&h, x), 1)
                }
                121 => cast(&mut h, i, "Ornithopter", vec![]),
                317 => {
                    let a = choose(&h, x, i, 0);
                    submit(&mut h, zone, a);
                    assert!(kw(&h, x, Keyword::Banding));
                    advance(&mut h, i, |z| {
                        matches!(z.pending(), Decision::DeclareAttackers { .. })
                    });
                    let ally = find(&h, ALLY);
                    sub(
                        &mut h,
                        Action::DeclareAttackers {
                            attackers: vec![(x, Target::Player(B)), (ally, Target::Player(B))],
                        },
                    );
                    assert!(matches!(
                        h.pending(),
                        Decision::PickCards {
                            purpose: mtg_engine::decision::Purpose::Band,
                            ..
                        }
                    ));
                    settle(&mut h, i);
                    assert!(!kw(&h, ally, Keyword::Trample));
                }
                281 => {
                    let c = find(&h, ALLY);
                    counter(&mut h, c, CounterKind::P1P1, 1)
                }
                _ => (),
            }
        }
        let old = h.clone();
        let a = choose(&h, x, i, j);
        let Action::Activate { ref choices, .. } = a else {
            unreachable!()
        };
        if matches!(i, 4 | 144 | 173 | 197 | 208 | 272) {
            let mut duplicate = h.clone();
            sub(&mut duplicate, a.clone());
            settle(&mut duplicate, i);
            next(&mut duplicate, i);
            assert!(
                duplicate.check_action(A, &a).is_err(),
                "once per permanent: {n}"
            );
        }
        if i == 335 {
            assert_eq!(choices.announced.len(), 1);
            // Reject an opposing Bear and a friendly non-Bear independently.
            assert_eq!(h.obj(find(&h, HOST)).controller, B);
            assert_eq!(h.obj(find(&h, BIG)).controller, A);
            let mut wrong = a.clone();
            let Action::Activate {
                choices: ref mut other,
                ..
            } = wrong
            else {
                unreachable!()
            };
            let paid = other
                .cost_picks
                .iter_mut()
                .find(|v| v.len() == 2)
                .expect("two creatures");
            paid[0] = find(&h, HOST);
            assert!(h.check_action(A, &wrong).is_err());
            let mut mixed = a.clone();
            let Action::Activate {
                choices: ref mut picks,
                ..
            } = mixed
            else {
                unreachable!()
            };
            let mixed_pair = picks.cost_picks.iter_mut().find(|v| v.len() == 2).unwrap();
            mixed_pair[0] = find(&h, BIG);
            assert!(h.check_action(A, &mixed).is_err());
            let mut missing = a.clone();
            let Action::Activate {
                choices: ref mut blank,
                ..
            } = missing
            else {
                unreachable!()
            };
            blank.announced.clear();
            assert!(h.check_action(A, &missing).is_err());
        }
        let amount = choices.x as i32;
        submit(&mut h, zone, a);
        verify(&mut h, &old, i, j, x, n, amount);
        match i {
            40 | 181 | 337 => {
                let buff = if i == 40 {
                    Keyword::Hexproof
                } else if i == 181 {
                    Keyword::Menace
                } else {
                    Keyword::Indestructible
                };
                assert!(!kw(&old, id, buff.clone()));
                main(&mut h, B, i);
                assert!(!kw(&h, id, buff));
                if i == 181 {
                    assert!(!kw(&h, id, Keyword::Haste))
                }
                assert_eq!(plus(&h, id), 1);
            }
            166 => {
                next(&mut h, i);
                attack(&mut h, i, id);
                assert!(h.battlefield.contains(&id));
                assert_eq!(energy(&h), 0);
            }
            313 => {
                let target = token(&h, "Spirit");
                let def = practice::catalog_db(&[]).get("Shock").unwrap();
                let shock = h.create_card(A, def, Zone::Hand);
                sub(&mut h, Action::cast(shock, vec![Target::Object(target)]));
                settle(&mut h, i);
                assert_eq!(num(&h, "Spirit"), 1);
                assert_eq!(plus(&h, id), 1);
            }
            _ => (),
        }
    }
}
fn verify(g: &mut Game, b: &Game, i: usize, j: usize, id: ObjectId, n: &str, x: i32) {
    use Keyword::*;
    let a = g.player(A);
    let p = b.player(A);
    let op = g.player(B);
    let o = b.player(B);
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
    let ally = || find(b, ALLY);
    let big = || find(b, BIG);
    let host = || find(b, HOST);
    let leg = || find(b, LEG);
    let add = |t: &str, v: usize| assert_eq!(num(g, t), num(b, t) + v, "{n}");

    let dead = || assert!(has(g, &a.graveyard, n));
    let bounced = |t: &str| assert!(has(g, &a.hand, t), "{t}");
    let damage = |v: i32| assert_eq!(g.obj(big()).damage, v);
    let tap = |c| assert!(!b.obj(c).tapped && g.obj(c).tapped);
    let untap = |c| assert!(b.obj(c).tapped && !g.obj(c).tapped);
    let loot = || {
        assert_eq!(a.hand.len(), p.hand.len());
        assert_eq!(a.library.len() + 1, p.library.len())
    };
    let mill = |v: usize| assert_eq!(op.graveyard.len(), o.graveyard.len() + v);
    let regen = |c| assert_eq!(g.obj(c).regen_shields, 1);
    let plus_one = |t| assert_eq!(plus(g, t), plus(b, t) + 1);
    let key = |c, k| assert!(kw(g, c, k), "{n} {c:?}");
    let exile = |t| assert!(has(g, &a.exile, t));
    let killed = |t| assert!(has(g, &op.graveyard, t));
    let discard = |count: usize| {
        assert_eq!(op.hand.len() + count, o.hand.len());
        assert_eq!(op.graveyard.len(), o.graveyard.len() + count)
    };
    let enemy_hand = |t| assert!(has(g, &op.hand, t));
    let counter = |c| g.obj(c).counters.values().sum::<i32>();
    let removed = || assert_eq!(plus(g, id) + 1, plus(b, id));
    let new_tapped = || {
        assert!(g
            .battlefield
            .iter()
            .any(|&x| !b.battlefield.contains(&x) && g.obj(x).controller == A && g.obj(x).tapped))
    };
    let protection = |c| {
        assert!(g
            .card_view(c)
            .keywords
            .iter()
            .any(|k| matches!(k, ProtectionFrom(..) | Protection(_))))
    };
    match i {
        0 => {
            plus_one(ally());
            plus_one(find(g, ART));
            assert_eq!(plus(g, big()), 0)
        }
        1 => {
            add("Shapeshifter", 1);
            assert_eq!(pt(g, token(g, "Shapeshifter")), (1, 1))
        }
        2 | 38 | 93 | 133 | 327 => bounced(n),
        3 | 8 | 50 => {
            exile(n);
            if i != 8 {
                plus_one(ally())
            }
            if i == 8 {
                key(ally(), Lifelink)
            }
            if i == 50 {
                key(ally(), Trample)
            }
        }
        4 => assert_eq!(plus(g, id), 3),
        5 if j == 0 => {
            enemy_hand(BIG);
            dead()
        }
        5 | 31 | 53 | 73 | 134 | 164 | 178 | 191 | 229 | 266 | 294 | 296
            if (i == 5 || i == 191 || i == 294) && j == 1
                || matches!(i, 31 | 178 | 296) && j == 0
                || matches!(i, 53 | 134 | 164 | 229 | 266)
                || i == 73 && j == 1 =>
        {
            drew(1)
        }
        6 => {
            assert_eq!(charge(g, id), 1);
            find(g, "Flying Men");
        }
        7 => {
            gain(-50);
            loss(50)
        }
        10 => {
            drew(5);
            dead()
        }
        11 | 32 | 110 | 159 | 174 | 237 | 275 => {
            let x = if i == 159 && j == 1 { leg() } else { big() };
            if i == 174 {
                gain(-2)
            }
            if i == 275 {
                assert_eq!(op.hand.len(), o.hand.len() + 1)
            }
            cast(g, i, "Shock", vec![Target::Object(x)]);
            assert_eq!(
                g.obj(x).damage,
                if matches!(i, 237 | 275) || i == 159 && j == 1 {
                    0
                } else {
                    1
                }
            );
        }
        12 => {
            killed(BIG);
            assert_eq!(charge(g, id), 1);
            next(g, i);
            assert_eq!(g.player(A).pool.counts()[2], 1)
        }
        13 => {
            exile(n);
            assert!(has(g, &op.exile, BIG))
        }
        14 | 68 | 77 | 194 => delta(id, if i == 68 { 2 } else { 1 }, if i == 68 { 2 } else { 1 }),
        15 | 322 => {
            gain(2);
            loss(2)
        }
        17 => {
            drew(1);
            loss(-3)
        }
        18 => delta(id, pt(b, id).1, 0),
        19 => {
            key(find(g, "Ornithopter"), Haste);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, "Ornithopter"))
        }
        20 => {
            delta(id, 1, 0);
            delta(find(g, ART), 1, 0)
        }
        21 if j == 1 => discard(2),
        21 | 44 | 45 | 66 | 69 | 82 | 83 | 131 | 154 | 176 | 248 | 341
            if i != 45 && i != 176 || i == 45 && j == 0 || i == 176 && j == 1 =>
        {
            regen(id)
        }
        22 => untap(b.obj(id).attached_to.unwrap()),
        23 | 127 | 142 | 287 => killed("Bone Saw"),
        24 | 60 | 146 | 214 | 255 => {
            let life = a.life;
            cast(g, i, "Shock", vec![Target::Player(A)]);
            assert_eq!(
                g.player(A).life,
                life - if matches!(i, 214 | 255) { 1 } else { 0 }
            );
            if i == 214 {
                main(g, B, i);
                assert!(has(g, &g.player(A).hand, n))
            }
        }
        25 => {
            enemy_hand(BIG);
            enemy_hand(SMALL)
        }
        26 => {
            exile(ALLY);
            main(g, B, i);
            assert_ne!(find(g, ALLY), find(b, ALLY))
        }
        27 => {
            for x in [ally(), find(g, ART)] {
                delta(x, 2, 2);
                key(x, Flying)
            }
        }
        28 | 42 | 278 | 331 => killed(BIG),
        30 => {
            removed();
            key(id, Hexproof)
        }
        31 | 178 => {
            let y = if i == 31 { 2 } else { 3 };
            delta(ally(), y, y);
            key(ally(), if i == 31 { Flying } else { Trample });
            drew(1)
        }
        33 => damage(3),
        34 => regen(find(g, "Argothian Treefolk")),
        35 | 232 | 325 => loss(1),
        36 => assert_eq!(g.obj(a.library[a.library.len() - 3]).card.name, n),
        37 => {
            for t in ["Bone Saw", BIG, "Mana Confluence"] {
                killed(t)
            }
        }
        39 => match j {
            0 => key(id, Vigilance),
            1 => key(id, Lifelink),
            2 => bounced(n),
            _ => {
                let d = pt(g, id).0 - pt(b, id).0;
                assert_eq!(d.abs(), 1);
                delta(id, d, -d)
            }
        },
        40 => {
            plus_one(id);
            key(id, Hexproof);
            assert_eq!(energy(g), 0)
        }
        41 | 188 => {
            bounced(n);
            regen(if i == 41 { big() } else { ally() })
        }
        43 => assert_eq!(g.obj(a.library[0]).card.name, "Storm Crow"),
        45 => {
            find(g, "Cateran Brute");
        }
        46 | 123 => plus_one(find(g, "Ornithopter")),
        47 | 71 => {
            bounced(n);
            gain(if i == 47 { -1 } else { -2 })
        }
        48 => {
            exile("Storm Crow");
            add("Zombie", 1);
            assert_eq!(pt(g, token(g, "Zombie")), (3, 3))
        }
        49 => {
            let life = op.life;
            advance(g, i, |h| h.step == Step::Main2);
            assert_eq!(g.player(B).life, life)
        }
        51 => delta(id, 3, -3),
        52 | 63 | 92 | 198 | 221 | 265 | 284 | 318 => {
            assert!(has(g, &op.exile, HOST));
            if i == 198 {
                add("Ally", 1)
            }
            if i == 265 {
                add("Blood", 1)
            }
        }
        54 if j == 1 => {
            untap(id);
            delta(id, -1, -1)
        }
        54 | 84 | 139 | 191 | 240 | 263 => discard(1),
        55 => bounced("Flying Men"),
        56 | 163 => {
            bounced(n);
            enemy_hand(BIG)
        }
        57 if j == 0 => {
            dead();
            bounced("Storm Crow")
        }
        57 => {
            dead();
            enemy_hand(BIG)
        }
        58 => {
            add("Beast", 1);
            key(token(g, "Beast"), Flying);
            assert_eq!(num(g, "Soldier"), 1)
        }
        59 => drew(1),
        61 | 109 | 245 | 253 | 301 | 314 => {
            new_tapped();
            assert_eq!(a.library.len() + 1, p.library.len());
            if i == 109 {
                removed()
            } else if i != 301 {
                dead()
            } else {
                main(g, B, i);
                assert!(has(g, &g.player(A).hand, n))
            }
        }
        62 => assert_eq!(energy(g), 3),
        64 | 86 => mill(1),
        65 => assert_eq!(charge(g, find(g, "Bone Saw")), 1 + j as i32),
        67 => drew(3),
        72 => {
            dead();
            protection(host())
        }
        73 => assert_eq!(charge(g, id), 1),
        75 => {
            add("Soldier", 1);
            key(token(g, "Soldier"), Lifelink)
        }
        76 => {
            assert_eq!(op.exile.len(), 2);
            assert_eq!(a.hand.len(), p.hand.len() + 1)
        }
        78 => {
            exile(["Forest", "Shock", "Storm Crow"][j]);
            match j {
                0 => assert_eq!(a.pool.units().len(), 1),
                1 => loss(2),
                _ => gain(2),
            }
        }
        80 => {
            let life = a.life;
            advance(g, i, |h| h.step == Step::Main2);
            assert_eq!(g.player(A).life, life - 3)
        }
        81 | 85 => assert_eq!(g.obj(find(g, "Wind Drake")).damage, 1),
        87 => {
            bounced(ALLY);
            assert_eq!(a.hand.len(), p.hand.len() + 2)
        }
        88 | 143 | 179 | 193 | 213 | 233 | 297 | 298 | 324 | 340 => regen(big()),
        89 | 114 => delta(id, 1, 0),
        90 => {
            loss(1);
            damage(1)
        }
        185 => {
            assert!(has(g, &op.exile, BIG));
            main(g, B, i);
            assert_ne!(find(g, BIG), find(b, BIG))
        }
        91 | 334 => assert!(has(g, &op.library, HOST)),
        94 => assert_eq!(plus(g, id), 3),
        95 => {
            bounced(ALLY);
            assert_eq!(a.library.len() + 4, p.library.len())
        }
        97 => {
            let c = token(g, "Fractal");
            assert_eq!(plus(g, c), 5);
            key(c, Trample)
        }
        98 => {
            assert_eq!(plus(g, id), 2);
            let x = find(g, "Storm Crow");
            key(x, Haste);
            assert_eq!(counter(x), 1)
        }
        99 => bounced("Storm Crow"),
        100 => mill(3),
        101 => {
            gain(1);
            loss(1)
        }
        102 => enemy_hand(BIG),
        103 => {
            assert!(has(g, &op.exile, "Raging Goblin"));
            add("Spirit", 1);
            assert_eq!(pt(g, token(g, "Spirit")), (2, 2))
        }
        104 => plus_one(ally()),
        105 => gain(2),
        106 | 128 => regen(ally()),
        107 | 152 => {
            let c = if i == 107 { host() } else { ally() };
            dead();
            delta(c, 3, if i == 107 { 3 } else { 1 });
            key(c, if i == 107 { Reach } else { Trample })
        }
        108 => {
            assert_eq!(num(g, "Food"), 0);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).card.name == n)
                    .count(),
                2
            )
        }
        112 => {
            assert!(x >= 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).card.name == ALLY && !b.battlefield.contains(&c)))
        }
        113 => {
            loss(2);
            add("Soldier", 1)
        }
        115 => assert!(g
            .card_view(ally())
            .keywords
            .iter()
            .any(|k| matches!(k, Firebending(..)))),
        116 | 129 | 157 | 269 => plus_one(id),
        117 => {
            damage(3);
            killed(SMALL)
        }
        118 => {
            gain(-2);
            drew(1)
        }
        119 if j == 0 => {
            key(id, FirstStrike);
            assert_eq!(a.exile.len(), 3)
        }
        119 => {
            exile(n);
            main(g, B, i);
            assert_ne!(find(g, n), id)
        }
        120 => {
            delta(id, 2, 2);
            key(id, Fear);
            delta(big(), -2, -2)
        }
        121 | 183 | 310 | 323 if i != 310 || j == 1 => {
            loot();
            if i == 323 {
                assert_eq!(counter(id), 1)
            }
            if i == 183 {
                assert_eq!(a.pool.counts()[3], 2)
            }
        }
        122 => plus_one(id),
        124 => {
            let t = token(g, "Gargoyle");
            assert_eq!(pt(g, t), (3, 4));
            key(t, Flying)
        }
        125 => {
            let c = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).card.name == n && counter(c) == 1)
                .unwrap();
            assert!(g.is_creature(c))
        }
        126 => bounced(HOST),
        130 => delta(id, 1, 0),
        132 => gain(1),
        135 => {
            assert!(x > 0);
            discard(x as usize);
            assert_eq!(a.hand.len() + 2, p.hand.len())
        }
        136 => {
            assert!(x > 0);
            delta(big(), -x, -x);
            assert_eq!(num(b, "Treasure") - num(g, "Treasure"), x as usize)
        }
        137 => {
            assert_eq!(plus(g, id), 2);
            bounced(n)
        }
        140 => damage(1),
        141 | 184 | 212 | 226 | 328 => {
            let c = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).card.name == n && !b.battlefield.contains(&c))
                .unwrap();
            assert!(g.obj(c).tapped);
            if i == 226 {
                assert_eq!(plus(g, c), 2)
            }
            if i == 328 {
                assert_eq!(pt(g, c), (4, 3))
            }
        }
        144 | 208 | 272 => assert_eq!(plus(g, id), 2),
        145 => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Storm Crow"),
        147 => delta(big(), -2, -2),
        148 => key(id, DoubleStrike),
        149 => plus_one(id),
        151 => {
            assert_eq!(charge(g, id), 1);
            drew(1)
        }
        153 => {
            key(ally(), Hexproof);
            key(ally(), Indestructible)
        }
        155 => match j {
            0 => {
                key(ally(), Trample);
                key(big(), Haste)
            }
            1 => plus_one(ally()),
            2 => gain(5),
            3 => drew(1),
            _ => {
                find(g, "Storm Crow");
            }
        },
        156 => {
            add("Kobold", 1);
            assert_eq!(pt(g, token(g, "Kobold")), (0, 1))
        }
        158 => {
            assert_eq!(plus(g, id), 3);
            loss(3)
        }
        160 if j == 0 => delta(ally(), 1, 0),
        160 => key(ally(), Flying),
        161 => {
            assert!(!has(g, &a.graveyard, n));
            assert_eq!(g.battlefield.len(), b.battlefield.len() + 1)
        }
        165 => {
            let c = find(g, "Coastline Chimera");
            delta(c, 2, 2);
            key(c, Trample)
        }
        166 => {
            drew(1);
            assert_eq!(energy(g), 2)
        }
        167 => {
            exile("Storm Crow");
            plus_one(id)
        }
        168 => delta(id, 1, 0),
        169 => bounced("Walking Corpse"),
        170 | 187 => {
            let c = if i == 170 {
                find(g, "Raging Goblin")
            } else {
                ally()
            };
            delta(c, 1, 0);
            key(c, Flying);
            let name = g.obj(c).card.name.clone();
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, &name))
        }
        171 | 293 => add("Ally", 1),
        172 | 200 => {
            untap(id);
            if i == 200 {
                gain(-8)
            }
        }
        173 => key(id, DoubleStrike),
        175 => bounced("Forest"),
        176 => damage(1),
        177 => assert_eq!(energy(g), 2),
        180 => {
            delta(big(), -1, -1);
            assert!(!g.can_block_when_attacking(big(), ally()))
        }
        181 => {
            plus_one(id);
            key(id, Menace);
            key(id, Haste)
        }
        182 => {
            add("Beast", 1);
            assert_eq!(pt(g, token(g, "Beast")), (3, 3))
        }
        186 => {
            add("Mite", 1);
            let c = token(g, "Mite");
            key(c, FirstStrike);
            assert_eq!(pt(g, c), (2, 1))
        }
        189 => exile("Storm Crow"),
        192 => {
            assert!(x > 0);
            delta(big(), -x, -x);
            assert_eq!(a.exile.len(), p.exile.len() + x as usize)
        }
        195 => key(find(g, ART), Menace),
        197 => {
            plus_one(id);
            key(id, DoubleStrike)
        }
        199 if j == 0 => assert_eq!(a.graveyard.len(), p.graveyard.len() + 2),
        199 => {
            exile(n);
            assert!(has(g, &a.library, "Storm Crow") && has(g, &a.library, "Shock"))
        }
        201 => delta(id, 2, 1),
        202 if j == 0 => delta(find(g, ART), 1, 0),
        202 | 257 => assert!(!g.can_block_when_attacking(big(), ally())),
        203 => {
            let c = b.obj(id).attached_to.unwrap();
            assert!(!g.battlefield.contains(&c));
            assert!(g
                .obj(c)
                .moved_to
                .is_some_and(|x| g.obj(x).zone == Zone::Graveyard))
        }
        204 => assert_eq!(pt(g, token(g, "Soldier")), (2, 5)),
        205 | 220 | 224 | 254 => bounced(ALLY),
        206 => add("Treasure", 1),
        207 => {
            assert!(has(g, &op.library, BIG));
            find(g, "Runeclaw Bear");
        }
        209 => regen(find(g, "Bone Saw")),
        210 => {
            assert!(x > 0);
            delta(ally(), x, x);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, ALLY))
        }
        211 => {
            assert_eq!(op.hand.len(), o.hand.len() + 3);
            find(g, "Storm Crow");
        }
        215 => {
            drew(1);
            assert_eq!(num(g, "Rat"), 0)
        }
        216 => key(token(g, "Robot"), Haste),
        217 => {
            delta(id, 3, 3);
            delta(ally(), 3, 3)
        }
        218 => {
            removed();
            bounced("Forest")
        }
        219 => add("Spirit", 1),
        222 => {
            assert_eq!(a.hand.len(), p.hand.len() + 1);
            assert_eq!(a.library.len() + 2, p.library.len())
        }
        225 => key(id, if j == 0 { Lifelink } else { Indestructible }),
        228 => drew(2),
        230 => assert!(g
            .battlefield
            .iter()
            .any(|&x| !b.battlefield.contains(&x) && g.obj(x).card.name == "Forest")),
        231 => killed("Mana Confluence"),
        234 => delta(find(g, "Llanowar Elves"), 2, 2),
        235 | 279 | 280 | 281 | 282 | 283 if j == 0 => {
            plus_one(ally());
            if i != 279 {
                removed()
            } else {
                dead()
            }
        }
        236 => {
            let c = find(g, BIG);
            cast(g, i, "Shock", vec![Target::Object(c)]);
            assert_eq!(g.obj(c).damage, 1)
        }
        238 => bounced(LEG),
        239 => {
            drew(1);
            assert_eq!(num(g, "Food"), 0)
        }
        241 if j == 0 => damage(3),
        241 => killed(BIG),
        242 => {
            drew(1);
            gain(5)
        }
        243 => {
            assert_eq!(energy(g), 0);
            key(ally(), Haste);
            delta(ally(), 1, 0)
        }
        244 => assert_eq!(pt(g, token(g, "Crab")), (1, 4)),
        246 => {
            exile("Storm Crow");
            add("Soldier", 1)
        }
        247 => {
            exile("Storm Crow");
            assert_eq!(plus(g, token(g, "Fractal")), 2)
        }
        249 => tap(big()),
        250 => key(id, Deathtouch),
        252 => assert_eq!(g.obj(op.library[op.library.len() - 3]).card.name, HOST),
        256 => {
            drew(1);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).card.name == ART && g.obj(c).tapped)
                    .count(),
                2
            )
        }
        258 | 259 => {
            dead();
            key(ally(), if i == 258 { Flying } else { FirstStrike })
        }
        260 => {
            mill(2);
            assert_eq!(charge(g, id), 2)
        }
        262 | 309 => loss(1),
        264 => add("Myr", 1),
        267 => {
            drew(1);
            gain(1)
        }
        268 => gain(if j == 0 { 1 } else { 3 }),
        271 => bounced("Ornithopter"),
        273 => {
            drew(1);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(
                        |&&c| g.obj(c).tapped && g.characteristics(c).types.has_subtype("Soldier")
                    )
                    .count(),
                3
            )
        }
        274 => delta(id, 1, 1),
        276 => {
            assert!(!a.hand.is_empty());
            gain(2 * a.hand.len() as i32)
        }
        277 => {
            assert_eq!(a.hand.len(), p.hand.len() + 1);
            bounced("Mountain")
        }
        280 => {
            removed();
            gain(2)
        }
        281 => {
            plus_one(id);
            assert_eq!(plus(g, ally()), 0)
        }
        282 => {
            removed();
            delta(id, 1, 1)
        }
        285 => {
            killed(BIG);
            assert_eq!(g.obj(id).controller, B)
        }
        286 => {
            add("Citizen", 1);
            assert_eq!(num(g, "Treasure"), 1)
        }
        288 => {
            assert_eq!(energy(g), 0);
            let c = token(g, "Construct");
            key(c, Trample);
            assert_eq!(pt(g, c), (6, 12))
        }
        289 | 290 => {
            let c = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == A && g.obj(c).card.name == "Bone Saw")
                .unwrap();
            if i == 290 {
                assert!(g.obj(c).attached_to.is_some())
            }
        }
        291 => {
            delta(id, 2, 0);
            gain(-1)
        }
        292 => plus_one(ally()),
        294 => gain(5),
        295 => {
            loss(1);
            assert_eq!(g.obj(id).damage, 1)
        }
        296 => {
            enemy_hand(BIG);
            drew(1)
        }
        300 => key(id, Indestructible),
        302 => key(ally(), Deathtouch),
        303 => {
            dead();
            drew(1)
        }
        304 if j == 0 => assert!(g.obj(token(g, "Vibranium")).tapped),
        304 => drew(1),
        305 => {
            removed();
            plus_one(ally())
        }
        307 => assert_eq!(charge(g, id), 1),
        308 => gain(4),
        310 => {
            bounced("Forest");
            assert_eq!(a.hand.len(), p.hand.len() + 1)
        }
        311 => key(ally(), [Deathtouch, Vigilance, DoubleStrike][j].clone()),
        312 if j == 0 => delta(id, 2, 0),
        312 => key(id, FirstStrike),
        313 => {
            removed();
            add("Spirit", 2)
        }
        316 => {
            delta(id, 3, 3);
            assert!(g.characteristics(id).types.has_subtype("Berserker"))
        }
        317 if j == 0 => key(id, Banding),
        317 => key(ally(), Trample),
        319 => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Bone Saw"),
        320 => tap(big()),
        329 => {
            gain(-7);
            killed(BIG)
        }
        330 => bounced(n),
        332 => delta(ally(), 1, 0),
        333 => assert_eq!(charge(g, find(g, "Atmospheric Greenhouse")), 2),
        335 => {
            assert!(has(g, &op.exile, HOST));
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).controller == A
                        && g.obj(c).tapped
                        && g.characteristics(c).types.has_subtype("Bear"))
                    .count(),
                2
            )
        }
        336 => new_tapped(),
        337 => {
            plus_one(id);
            key(id, Indestructible);
            tap(id)
        }
        338 => protection(ally()),
        _ => panic!("unverified ability {n} {i}/{j}"),
    }
}
