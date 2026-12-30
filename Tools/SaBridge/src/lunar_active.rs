//! Isolated SA activation checks. Case numbers are fixed in lunar_cases.jsonl.
//! Resolve every explicit activation, including mana abilities (separately indexed).
use super::*;
use mtg_engine::{
    card::{CardDef, CounterKind, Keyword},
    decision::Purpose,
    DevOp, Zone,
};
const ALLY: &str = "Runeclaw Bear";
const BIG: &str = "Rumbling Baloth";
const ART: &str = "Memnite";
const AIR: &str = "Wind Drake";

fn answer(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{e:?} {a:?}"));
}
fn until(g: &mut Game, i: usize, done: impl Fn(&Game) -> bool) {
    for _ in 0..160 {
        if done(g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::PickTargets {
                mut options, max, ..
            } => {
                options.sort_by_key(|t| match t {
                    Target::Object(x) => g.obj(*x).card.name != if i == 196 { ALLY } else { BIG },
                    Target::Player(p) => *p != B,
                });
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.sort_by_key(|&x| {
                    g.obj(x).card.name
                        != match i {
                            89 | 224 | 243 => "Plains",
                            _ => AIR,
                        }
                });
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional | Purpose::PayCost,
                ..
            } => Action::PickOptions {
                picks: vec![usize::from(matches!(i, 17 | 210 | 234 | 301 | 354 | 355))],
            },
            Decision::PickNumber { max, .. } => Action::PickNumber { n: max },
            Decision::Arrange {
                purpose: Purpose::Scry | Purpose::Surveil,
                cards,
                ..
            } => Action::Arrange {
                piles: vec![vec![], cards],
            },
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            _ => practice::bot(g, who),
        };
        answer(g, a)
    }
    panic!("stalled {:?}", g.pending())
}
fn settle(g: &mut Game, i: usize) {
    until(g, i, |h| {
        matches!(h.pending(), Decision::Priority { .. }) && h.stack.is_empty()
    })
}
fn main_phase(g: &mut Game, i: usize, p: PlayerId) {
    until(g, i, |h| {
        h.active == p
            && h.step == Step::Main1
            && h.stack.is_empty()
            && matches!(h.pending(),Decision::Priority{player} if player==p)
    })
}
fn next(g: &mut Game, i: usize) {
    main_phase(g, i, B);
    main_phase(g, i, A)
}
fn find(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&x| g.obj(x).controller == p && g.obj(x).card.name == n)
        .expect(n)
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&x| g.obj(x).card.name == n)
}
fn pt(g: &Game, x: ObjectId) -> (i32, i32) {
    let v = g.card_view(x);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, x: ObjectId, k: Keyword) -> bool {
    g.card_view(x).keywords.contains(&k)
}
fn tokens(g: &Game, t: &str) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&x| g.obj(x).token && g.obj(x).controller == A && g.chars(x).types.has_subtype(t))
        .collect()
}
fn count(g: &Game, x: ObjectId, k: CounterKind) -> i32 {
    *g.obj(x).counters.get(&k).unwrap_or(&0)
}
fn named(k: &str) -> CounterKind {
    CounterKind::Named(k.into())
}
fn counter(g: &mut Game, card: ObjectId, kind: CounterKind, delta: i32) {
    g.dev(DevOp::Counters { card, kind, delta }).unwrap();
}
fn put(g: &mut Game, owner: PlayerId, n: &str, zone: Zone) {
    let def = CardDef::parse(practice::printing(n).script).unwrap();
    g.dev(DevOp::Put {
        owner,
        def: def.into(),
        zone,
        count: 1,
        ready: true,
        bottom: false,
    })
    .unwrap();
}
fn attack(g: &mut Game, i: usize, x: ObjectId) {
    until(g, i, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    answer(
        g,
        Action::DeclareAttackers {
            attackers: vec![(x, Target::Player(B))],
        },
    );
    settle(g, i)
}

fn activate(
    g: &mut Game,
    i: usize,
    id: ObjectId,
    j: usize,
    ts: Vec<Target>,
    replay: &mut impl FnMut(&Game, Action) -> Action,
) {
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
        let costs = c
            .sacrifice
            .iter()
            .chain(c.cost_picks.iter().flatten())
            .copied()
            .collect::<Vec<_>>();
        let want = match i {
            20 | 241 | 340 => ART,
            5 => "Goblin Piker",
            33 => "Mind Stone",
            _ => ALLY,
        };
        (
            t != ts,
            t.len().abs_diff(ts.len()),
            c.x.abs_diff(2),
            costs.contains(&id),
            !has(g, &costs, want),
            !has(g, &c.tap, ALLY),
        )
    });
    let a = actions
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no activation {j}"));
    let a = replay(g, a);
    answer(g, a);
    settle(g, i)
}
fn mana(
    g: &Game,
    i: usize,
    id: ObjectId,
    m: usize,
    replay: &mut impl FnMut(&Game, Action) -> Action,
) {
    let mut seen = vec![false; m];
    for a in g.legal_mana_actions(A, &|o| o == id) {
        let Action::ActivateMana { index, .. } = a else {
            unreachable!()
        };
        let mut h = g.clone();
        let a = replay(&h, a);
        answer(&mut h, a);
        settle(&mut h, i);
        let pool = h.player(A).pool.units();
        let gained = pool.iter().filter(|x| x.source == Some(id)).count();
        let amount = match (i, index) {
            (244 | 260 | 295 | 300, _) => 2,
            (26 | 148 | 298 | 329, _) | (321 | 325, 1) => 2,

            _ => 1,
        };
        assert_eq!(gained, amount, "mana ability {index}");
        if matches!(i, 34 | 83 | 140 | 146 | 273) {
            assert_eq!(count(&h, id, named("STORAGE")), 0)
        }
        if i == 349 {
            assert!(tokens(&h, "Saproling").is_empty())
        } else {
            assert!(h.obj(id).tapped);
        }
        seen[index] = true;
    }
    assert!(seen.iter().all(|x| *x), "missing mana activation {seen:?}")
}

// Verify other printed abilities independently, retaining the original state
// for the activation and the menu replay.
fn cast_extra(g: &mut Game, i: usize, name: &str, ts: Vec<Target>) {
    put(g, A, name, Zone::Hand);
    let x = *g.player(A).hand.last().unwrap();
    answer(g, Action::cast(x, ts));
    settle(g, i)
}
fn secondary(base: &Game, i: usize, id: ObjectId, ally: ObjectId, big: ObjectId) {
    let mut g = base.clone();
    let hp = g.player(A).life;
    let life = g.player(B).life;
    let hand = g.player(A).hand.len();
    let field = Zone::Battlefield;
    use Keyword::*;
    let x = CounterKind::P1P1;
    match i {
        10 | 13 | 63 | 123 | 216 | 264 | 309 | 326 | 329 | 335 => {
            if matches!(i, 216 | 309 | 326) {
                g.dev(DevOp::Tap {
                    card: id,
                    tapped: true,
                })
                .unwrap();
            }
            match i {
                13 | 309 => cast_extra(&mut g, i, BIG, vec![]),
                10 | 123 => cast_extra(&mut g, i, ALLY, vec![]),
                216 => cast_extra(&mut g, i, ART, vec![]),
                329 => {
                    for _ in 0..3 {
                        cast_extra(&mut g, i, ART, vec![])
                    }
                }
                335 => cast_extra(&mut g, i, "Watchwolf", vec![]),
                _ => cast_extra(&mut g, i, "Shock", vec![Target::Player(B)]),
            }
            match i {
                10 | 123 => assert_eq!(g.player(A).life, hp + 1),
                13 => assert_eq!(g.player(B).life, life - 1),
                63 => assert_eq!(g.player(B).life, life - 3),
                216 | 309 | 326 => assert!(!g.obj(id).tapped),
                264 => {
                    assert_eq!(pt(&g, id), (3, 3));
                    assert!(kw(&g, id, Flying))
                }
                329 => assert_eq!(g.player(A).exile.len(), 1),
                335 => {
                    let t = tokens(&g, "Powerstone");
                    assert_eq!(t.len(), 1);
                    assert!(g.obj(t[0]).tapped)
                }
                _ => unreachable!(),
            }
        }
        12 => {
            for _ in 0..2 {
                cast_extra(&mut g, i, "Shock", vec![Target::Player(A)]);
                put(&mut g, A, "Mountain", field)
            }
            assert_eq!(count(&g, id, named("CHARGE")), 4)
        }
        27 | 50 | 57 | 67 | 71 | 96 | 101 | 116 | 127 | 161 | 163 | 177 | 179 | 207 | 227 | 286
        | 296 | 320 | 322 => {
            let attacker = if matches!(i, 71 | 227 | 286) {
                ally
            } else {
                id
            };
            let size = pt(&g, attacker).0;
            attack(&mut g, i, attacker);
            if i == 179 {
                let n = [ally, find(&g, A, ART)]
                    .iter()
                    .filter(|&&o| g.obj(o).tapped)
                    .count() as i32;
                assert!(n > 0);
                assert_eq!(pt(&g, id), (size + n, 2 + n));
                return;
            }
            if i == 101 {
                until(&mut g, i, |h| {
                    matches!(h.pending(), Decision::DeclareBlockers { .. })
                });
                answer(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(big, id)],
                    },
                );
            }
            until(&mut g, i, |h| {
                h.step == Step::Main2
                    && h.stack.is_empty()
                    && matches!(h.pending(), Decision::Priority { .. })
            });
            match i {
                27 | 71 | 322 => assert_eq!(g.player(A).hand.len(), hand + 1),
                50 => assert_eq!(count(&g, id, x), 5),
                57 => assert_eq!(pt(&g, tokens(&g, "Army")[0]), (3, 3)),
                67 => {
                    assert_eq!(g.player(A).library.len() + 1, base.player(A).library.len());
                    assert_eq!(
                        g.player(A).graveyard.len(),
                        base.player(A).graveyard.len() + 1
                    )
                }
                96 | 296 => assert_eq!(g.player(B).exile.len(), 1),
                101 => assert_eq!(g.player(B).life, life - size),
                116 => assert_eq!(g.player(A).hand.len(), hand + size as usize),
                127 | 286 => assert_eq!(count(&g, attacker, x), 1),
                161 => assert_eq!(tokens(&g, "Treasure").len(), 1),
                163 => assert!(!g.battlefield.contains(&id)),
                177 => assert_eq!(tokens(&g, "Elf").len(), size as usize),
                207 => assert!(!g.battlefield.contains(&big)),
                227 => assert_eq!(tokens(&g, "Clue").len(), 1),
                320 => assert_eq!(g.player(A).life, hp + size),
                _ => unreachable!(),
            }
        }
        32 | 99 | 102 | 118 => {
            cast_extra(&mut g, i, "Shock", vec![Target::Object(id)]);
            match i {
                32 => assert!(g.player(B).life == life - 2 || g.obj(big).damage == 2),
                99 => assert_eq!(g.player(A).life, hp - 2),
                102 => assert_eq!(pt(&g, tokens(&g, "Horror")[0]), (2, 2)),
                118 => assert_eq!(g.obj(big).damage, pt(base, id).0),
                _ => unreachable!(),
            }
        }
        47 | 230 | 265 | 346 => {
            let target = match i {
                230 => {
                    counter(&mut g, id, x, 1);
                    id
                }
                265 => {
                    g.dev(DevOp::Move {
                        card: id,
                        zone: Zone::Graveyard,
                        bottom: false,
                    })
                    .unwrap();
                    find(&g, A, "Mountain")
                }
                346 => g.obj(id).attached_to.unwrap(),
                _ => find(&g, A, "Forest"),
            };
            let actions = g.legal_mana_actions(A, &|o| o == target);
            let a = actions
                .into_iter()
                .find(|a| matches!(a,Action::ActivateMana{index,..} if *index>=1))
                .expect("granted mana");
            answer(&mut g, a);
            settle(&mut g, i);
            assert_eq!(
                g.player(A)
                    .pool
                    .units()
                    .iter()
                    .filter(|m| m.source == Some(target))
                    .count(),
                if i == 230 { 2 } else { 1 }
            );
        }
        74 => {
            cast_extra(&mut g, i, "Revitalize", vec![]);
            assert_eq!(g.player(B).life, life - 1)
        }
        95 | 100 => {
            let mut h = base.clone();
            let card = h.obj(id).card.name.clone();
            put(&mut h, A, "Mountain", field);
            cast_extra(&mut h, i, "Shock", vec![Target::Player(B)]);
            cast_extra(&mut h, i, &card, vec![]);
            assert_eq!(h.player(A).pool.total(), if i == 95 { 3 } else { 2 })
        }
        112 => assert_eq!(g.player(A).life, 43),
        129 => {
            assert!(g.obj(big).tapped);
            assert_eq!(count(&g, big, named("STUN")), 0)
        }
        132 => {
            cast_extra(&mut g, i, ART, vec![]);
            assert_eq!(g.player(B).life, life - 1)
        }
        145 => {
            let c = g.obj(id).attached_to.unwrap();
            activate(&mut g, i, c, 0, vec![Target::Player(B)], &mut |_, a| a);
            assert_eq!(g.player(B).life, life - 1)
        }
        156 | 162 | 310 => {
            main_phase(&mut g, i, B);
            until(&mut g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            answer(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(big, Target::Player(A))],
                },
            );
            until(&mut g, i, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            answer(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(id, big)],
                },
            );
            settle(&mut g, i);
            let old = pt(base, id);
            assert_eq!(
                pt(&g, id),
                match i {
                    156 => (old.0 + 7, old.1 + 7),
                    162 => (old.0 - 4, old.1 + 4),
                    _ => (old.0 + 1, old.1 + 1),
                }
            );
        }
        170 => assert_eq!(hp, 37),
        174 => {
            until(&mut g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(pt(&g, tokens(&g, "Klingon")[0]), (2, 1));
            main_phase(&mut g, i, B);
            assert!(tokens(&g, "Klingon").is_empty())
        }
        182 => {
            let before = g.player(A).library.len();
            attack(&mut g, i, id);
            assert!(g.player(A).library.len() < before || count(&g, id, x) == 1)
        }
        184 => assert_eq!(pt(&g, find(&g, A, ART)), (2, 2)),
        188 | 199 => {
            let c = pt(&g, id);
            for _ in 0..5 {
                put(&mut g, A, "Shock", Zone::Graveyard)
            }
            assert_eq!(pt(&g, id), (c.0 + 3, c.1 + i32::from(i == 188)))
        }
        197 | 354 => {
            put(&mut g, A, "Merfolk of the Pearl Trident", field);
            assert_eq!(pt(&g, find(&g, A, "Merfolk of the Pearl Trident")), (2, 2))
        }
        200 => assert!(!g.can_block(big, id)),
        272 => assert!(kw(&g, ally, Haste)),
        299 => {
            assert_eq!(pt(&g, id), (5, 2));
            main_phase(&mut g, i, B);
            assert_ne!(pt(&g, id), (5, 2))
        }
        319 => {
            assert_eq!(count(&g, id, CounterKind::M1M1), 4);
            cast_extra(&mut g, i, ALLY, vec![]);
            cast_extra(&mut g, i, AIR, vec![]);
            assert_eq!(count(&g, id, CounterKind::M1M1), 2)
        }
        325 => assert_eq!(g.player(A).graveyard.len(), 3),
        _ => (),
    }
}

pub(super) fn check(g: Game, r: &Value) {
    run(g, r, |_, a| a)
}
/// Replay selected activations through the supplied menu, then verify the actual resolution.
pub(super) fn run(mut g: Game, r: &Value, mut replay: impl FnMut(&Game, Action) -> Action) {
    let i = r["active_case"].as_u64().unwrap() as usize;
    let n = r["name"].as_str().unwrap();
    let script = practice::printing(n).script;
    let original = g.clone();
    let hand = g.player(A).hand[0];
    let cast = if matches!(i, 145 | 346) {
        Action::cast(
            hand,
            vec![Target::Object(find(
                &g,
                A,
                if i == 346 { "Forest" } else { ALLY },
            ))],
        )
    } else if matches!(i, 257 | 357 | 258) {
        Action::cast(hand, vec![])
    } else {
        practice::bot(&g, A)
    };
    assert!(matches!(cast,Action::Cast{card,..}|Action::PlayLand{card,..} if card==hand));
    answer(&mut g, cast);
    settle(&mut g, i);
    let id = find(&g, A, n);
    let ally = if i == 217 {
        find(&g, A, ART)
    } else {
        find(&g, A, ALLY)
    };
    let big = if i == 236 {
        assert!(has(&g, &g.player(B).exile, BIG));
        find(&g, B, AIR)
    } else {
        find(&g, B, BIG)
    };
    let art = find(&g, A, ART);
    let enemy_art = if i == 55 { art } else { find(&g, B, ART) };
    let air = find(&g, B, AIR);
    let mut hit = 0;
    let mut mana_count = 0;
    let mut abilities = Vec::new();
    for line in script.lines().filter(|s| s.starts_with("A:AB$ ")) {
        if line.starts_with("A:AB$ Mana ") {
            mana_count += 1
        } else {
            abilities.push(line)
        }
    }
    match i {
        2 => assert_eq!(g.player_counter(A, &named("ENERGY")), 3),
        4 => assert_eq!(g.player(A).graveyard.len(), 5),
        11 => assert_eq!(count(&g, id, named("FADE")), 5),
        15 | 64 => assert_eq!(
            count(&g, id, CounterKind::P1P1),
            if i == 15 { 2 } else { 6 }
        ),
        25 | 35 | 98 | 108 | 187 | 193 | 232 | 261 | 268 | 282 | 292 | 306 | 308 | 311 | 321
        | 327 | 342 => assert!(g.obj(id).tapped),
        39 | 81 => assert_eq!(tokens(&g, "Scion").len(), if i == 39 { 1 } else { 2 }),
        46 => assert_eq!(tokens(&g, "Rat").len(), 1),
        50 => assert_eq!(count(&g, id, CounterKind::P1P1), 6),
        82 => assert_eq!(g.player(B).graveyard.len(), 4),
        93 => assert_eq!(g.player(A).exile.len(), 1),
        129 => {
            assert!(g.obj(big).tapped);
            assert_eq!(count(&g, big, named("STUN")), 1)
        }
        124 => assert_eq!(pt(&g, big), (2, 2)),
        126 => assert!(kw(&g, ally, Keyword::Trample)),
        136 => assert_eq!(tokens(&g, "Treasure").len(), 3),
        142 => assert_eq!(tokens(&g, "Food").len(), 1),
        153 => assert_eq!(g.player(A).hand.len(), 1),
        154 => assert_eq!(count(&g, id, CounterKind::P1P1), 4),
        180 => assert_eq!(tokens(&g, "Soldier").len(), 3),
        196 => assert_eq!(count(&g, ally, CounterKind::P1P1), 1),
        222 => assert!(has(&g, &g.player(A).hand, "Walking Corpse")),
        223 => assert!(g.player(B).life == 38 || g.obj(big).damage == 2),
        224 => assert_eq!(g.player(A).library.len(), 24),
        225 => assert_eq!(g.player(A).hand.len(), 1),
        226 => {
            assert_eq!(tokens(&g, "Soldier").len(), 2);
            assert_eq!(g.player(A).life, 42)
        }
        240 => assert_eq!(tokens(&g, "Thopter").len(), 1),
        248 => assert_eq!(tokens(&g, "Kobold").len(), 6),
        280 => assert_eq!(count(&g, id, CounterKind::P1P1), 2),
        303 => assert_eq!(g.player(A).exile.len() + g.player(B).exile.len(), 1),
        305 => assert_eq!(tokens(&g, "Spawn").len(), 3),
        359 => assert_eq!(tokens(&g, "Thopter").len(), 2),
        _ => (),
    }
    next(&mut g, i);
    secondary(&g, i, id, ally, big);
    let field = Zone::Battlefield;
    if i == 211 {
        put(&mut g, A, ART, Zone::Library)
    }
    if matches!(
        i,
        28 | 71 | 84 | 90 | 130 | 171 | 192 | 200 | 247 | 294 | 298 | 305 | 315
    ) {
        put(&mut g, A, "Wastes", field)
    }
    if matches!(i, 23 | 37 | 41 | 151 | 193 | 259 | 313 | 366) {
        put(&mut g, A, AIR, Zone::Library)
    }
    match i {
        9 | 236 => {
            for _ in 0..3 {
                attack(&mut g, i, ally);
                next(&mut g, i)
            }
        }
        5 => put(&mut g, A, "Goblin Piker", field),
        17 | 40 => {
            put(&mut g, A, "Mind Stone", field);
            let x = find(&g, A, "Mind Stone");
            let a = g
                .legal_actions_of_card(A, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            answer(&mut g, a);
            until(&mut g, i, |h| {
                !h.stack.is_empty() && matches!(h.pending(),Decision::Priority{player} if player==A)
            })
        }
        29 => put(&mut g, A, "Blood-Chin Rager", field),
        30 | 128 => {
            g.dev(DevOp::Move {
                card: id,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
            settle(&mut g, i);
            attack(&mut g, i, ally);
            until(&mut g, i, |h| {
                h.step == Step::Main2
                    && h.stack.is_empty()
                    && matches!(h.pending(),Decision::Priority{player} if player==A)
            })
        }
        51 => {
            put(&mut g, A, "Apocalypse Runner", Zone::Hand);
            let x = *g.player(A).hand.last().unwrap();
            answer(&mut g, Action::cast(x, vec![]));
            settle(&mut g, i)
        }
        70 => {
            put(&mut g, A, "Shock", Zone::Hand);
            let x = *g.player(A).hand.last().unwrap();
            answer(&mut g, Action::cast(x, vec![Target::Player(B)]));
            settle(&mut g, i)
        }
        177 => {
            for _ in 0..10 {
                put(&mut g, A, "Llanowar Elves", field)
            }
        }
        206 => put(&mut g, A, "Forest", Zone::Library),
        217 => put(&mut g, A, "Isamaru, Hound of Konda", Zone::Hand),
        256 => {
            put(&mut g, A, "Shivan Dragon", field);
            let dragon = find(&g, A, "Shivan Dragon");
            attack(&mut g, i, dragon)
        }
        239 => {
            for _ in 0..3 {
                attack(&mut g, i, ally);
                next(&mut g, i)
            }
        }
        244 | 260 | 295 | 300 => {
            g.dev(DevOp::Move {
                card: art,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
            put(
                &mut g,
                A,
                if i == 300 {
                    "Walking Corpse"
                } else {
                    "Mind Stone"
                },
                field,
            )
        }
        281 => put(&mut g, B, "Forest", Zone::Library),
        33 | 120 | 139 | 162 | 211 | 323 | 350 => put(&mut g, A, "Mind Stone", field),
        34 | 83 | 140 | 146 | 273 => {
            g.dev(DevOp::Tap {
                card: id,
                tapped: false,
            })
            .unwrap();
            assert_eq!(count(&g, id, named("STORAGE")), 1)
        }
        54 | 94 | 245 | 334 => {
            attack(&mut g, i, ally);
            until(&mut g, i, |h| {
                h.step == Step::Main2
                    && h.stack.is_empty()
                    && matches!(h.pending(),Decision::Priority{player} if player==A)
            })
        }
        57 => put(&mut g, A, "Goblin Piker", field),
        65 => put(&mut g, A, "Isamaru, Hound of Konda", field),
        77 => counter(&mut g, id, CounterKind::P1P1, 1),
        109 => put(&mut g, A, "Basking Broodscale", Zone::Library),
        132 | 164 | 194 => put(&mut g, A, ART, field),
        165 => {
            put(&mut g, A, "Isamaru, Hound of Konda", Zone::Hand);
            put(&mut g, A, "Isamaru, Hound of Konda", field)
        }
        195 => {
            let x = g.player(A).hand[0];
            g.dev(DevOp::Move {
                card: x,
                zone: Zone::Library,
                bottom: true,
            })
            .unwrap();
            put(&mut g, A, AIR, Zone::Hand)
        }
        250 => {
            for _ in 0..3 {
                put(&mut g, A, "Forest", field)
            }
        }
        292 => put(&mut g, A, "Swamp", field),
        322 => put(&mut g, A, "Guild Thief", field),
        365 => {
            for _ in 0..2 {
                put(&mut g, A, ART, Zone::Hand);
                let id = *g.player(A).hand.last().unwrap();
                answer(&mut g, Action::cast(id, vec![]));
                settle(&mut g, i)
            }
        }
        12 => counter(&mut g, id, named("CHARGE"), 4),
        16 => attack(&mut g, i, ally),

        55 | 56 | 241 | 316 | 340 | 351 => counter(&mut g, ally, CounterKind::P1P1, 1),
        61 | 228 | 356 => put(&mut g, B, "Island", Zone::Exile),
        62 => put(&mut g, A, "Pacifism", Zone::Graveyard),
        69 | 97 | 249 | 331 | 332 | 337 | 349 | 353 => {
            next(&mut g, i);
            next(&mut g, i);
            assert_eq!(count(&g, id, named("SPORE")), 3)
        }
        92 => put(&mut g, A, "Llanowar Elves", field),
        112 => attack(&mut g, i, id),
        114 => put(&mut g, A, "Fugitive Wizard", field),
        129 | 272 => {
            g.dev(DevOp::Tap {
                card: ally,
                tapped: true,
            })
            .unwrap();
        }
        150 => put(&mut g, A, "Raging Goblin", field),
        167 | 251 => {
            g.dev(DevOp::Tap {
                card: id,
                tapped: true,
            })
            .unwrap();
        }
        201 => put(&mut g, B, AIR, Zone::Library),
        233 | 235 => put(&mut g, A, "Elite Vanguard", field),
        252 => put(&mut g, A, AIR, field),
        287 => {
            main_phase(&mut g, i, B);
            until(
                &mut g,
                i,
                |h| matches!(h.pending(),Decision::Priority{player}if player==A),
            )
        }
        286 => put(&mut g, A, BIG, field),
        310 => counter(&mut g, id, CounterKind::P1P1, 1),
        44 | 66 | 75 | 80 | 87 | 88 | 110 | 143 | 144 | 210 | 220 | 234 | 266 | 291 | 301 | 304
        | 347 | 354 | 355 | 357 => {
            let spell = if i == 304 { ALLY } else { "Shock" };
            put(&mut g, B, spell, Zone::Hand);
            for land in ["Mountain", "Forest", "Forest"] {
                put(&mut g, B, land, field)
            }
            main_phase(&mut g, i, B);
            let x = *g
                .player(B)
                .hand
                .iter()
                .find(|&&o| g.obj(o).card.name == spell)
                .unwrap();
            let target = if i == 304 {
                vec![]
            } else if matches!(i, 75 | 110 | 143 | 144 | 266) {
                vec![Target::Object(ally)]
            } else {
                vec![Target::Player(A)]
            };
            answer(&mut g, Action::cast(x, target));
            until(&mut g, i, |h| {
                !h.stack.is_empty() && matches!(h.pending(),Decision::Priority{player}if player==A)
            });
        }
        _ => (),
    }
    for (j, line) in abilities.iter().enumerate() {
        let (mut h, source) = if matches!(i, 30 | 128) {
            (g.clone(), *g.player(A).graveyard.last().unwrap())
        } else if line.contains("ActivationZone$ Hand") {
            (original.clone(), hand)
        } else {
            (g.clone(), id)
        };
        let who = match (i, j) {
            (
                0 | 9 | 14 | 24 | 236 | 71 | 165 | 253 | 72 | 160 | 182 | 322 | 89 | 91 | 119 | 138
                | 172 | 208 | 254 | 267 | 279 | 316 | 328 | 359,
                _,
            )
            | (121 | 154 | 190 | 332 | 353, 1) => ally,
            (
                8 | 28 | 39 | 46 | 48 | 61 | 69 | 81 | 84 | 112 | 131 | 268 | 274 | 292 | 314 | 361,
                _,
            ) => big,
            (70, _) => tokens(&h, "Fractal")[0],
            (57, _) => find(&h, A, "Goblin Piker"),
            (65, _) => find(&h, A, "Isamaru, Hound of Konda"),
            (120 | 139 | 162 | 350, _) | (323, 0) => find(&h, A, "Mind Stone"),
            (77, _) => enemy_art,
            (157, 0) | (323, 1) => art,
            (157, 1) => ally,
            (15 | 64 | 106 | 197, _) => id,
            (53 | 113 | 129 | 141 | 154 | 175 | 262 | 271 | 240 | 272, _) => ally,
            (92, _) => find(&h, A, "Llanowar Elves"),
            (114, _) => find(&h, A, "Fugitive Wizard"),
            (189 | 205, _) => find(&h, B, "Island"),
            (233 | 235, _) => find(&h, A, "Elite Vanguard"),
            (238 | 270, _) => enemy_art,
            (190, 0) => art,
            (121, 0) | (284 | 336 | 344, _) => h.player(A).graveyard[0],
            _ => big,
        };
        let ts = match i {
            5 | 7 | 11 | 20 | 29 | 33 | 38 | 185 | 213 | 58 | 90 | 96 | 117 | 133 | 134 | 137
            | 167 | 186 | 200 | 201 | 221 | 229 | 258 | 281 | 305 | 324 | 337 => {
                vec![Target::Player(B)]
            }
            183 => vec![Target::Object(ally)],
            _ if line.contains("ValidTgts$") => vec![Target::Object(who)],
            _ => vec![],
        };
        if i == 155 && j == 1 {
            counter(&mut h, id, CounterKind::loyalty(), 3)
        }
        if i == 287 && j == 1 {
            until(&mut h, i, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            answer(
                &mut h,
                Action::DeclareAttackers {
                    attackers: vec![(big, Target::Player(A))],
                },
            );
            until(
                &mut h,
                i,
                |g| matches!(g.pending(),Decision::Priority{player} if player==A),
            )
        }
        if i == 190 && j == 0 {
            h.dev(DevOp::Tap {
                card: art,
                tapped: true,
            })
            .unwrap();
        }
        if i == 177 {
            // Lathril pays {T} herself. The priority preview must still find
            // all ten other Elves, but never reuse her as the tenth.
            let available = |game: &Game| game.legal_actions_glance(A).iter().any(|action|
                matches!(action, Action::Activate{source:card,index,..} if *card==source && *index==j));
            assert!(available(&h));
            let mut short = h.clone();
            short.dev(DevOp::Tap {card:find(&h,A,"Llanowar Elves"), tapped:true}).unwrap();
            assert!(!available(&short));
        }
        let b = h.clone();
        activate(&mut h, i, source, j, ts, &mut replay);
        let a = h.player(A);
        let p = b.player(A);
        let q = h.player(B);
        let o = b.player(B);
        let delta = |x, u: i32, v: i32| {
            let (pow, t) = pt(&b, x);
            assert_eq!(pt(&h, x), (pow + u, t + v))
        };
        let gain = |x, k: Keyword| assert!(!kw(&b, x, k.clone()) && kw(&h, x, k));
        let plus = |x, v: i32| {
            assert_eq!(
                count(&h, x, CounterKind::P1P1),
                count(&b, x, CounterKind::P1P1) + v
            )
        };
        let token = |t: &str, size| {
            let ids = tokens(&h, t);
            assert_eq!(ids.len(), tokens(&b, t).len() + 1);
            let x = *ids.last().unwrap();
            assert_eq!(pt(&h, x), size);
            x
        };
        let draw = |n: usize| {
            assert_eq!(a.library.len() + n, p.library.len());
            assert_eq!(a.hand.len(), p.hand.len() + n)
        };
        let evade = |x| assert!(b.can_block(big, x) && !h.can_block(big, x));
        let hit_b = |v: i32| assert_eq!(q.life, o.life - v);
        let top = |k: usize| p.library[p.library.len() - k];
        let cast_exiled = |x: ObjectId| {
            let z = *a
                .exile
                .iter()
                .chain(&q.exile)
                .find(|&&z| h.obj(z).moved_from == Some(x))
                .expect("exile");
            assert!(
                !h.legal_actions_of_card(A, z).is_empty(),
                "exile permission"
            );
        };
        if line.contains("Sac<1/CARDNAME>") {
            assert!(!h.battlefield.contains(&id) && has(&h, &a.graveyard, n))
        }
        if line.contains("Cost$ T ") || line.contains(" T |") {
            assert!(h.obj(id).tapped || !h.battlefield.contains(&id))
        }
        use Keyword::*;
        match (i, j) {
            (0 | 71 | 72 | 91 | 119 | 182 | 254 | 267 | 279 | 328 | 359, _)
            | (89 | 157 | 160 | 190, 1) => evade(ally),
            (1 | 45 | 68 | 78 | 358, _) => cast_exiled(top(1)),
            (
                2 | 79 | 98 | 108 | 124 | 174 | 176 | 199 | 232 | 269 | 306 | 342 | 343 | 345 | 364,
                _,
            ) => {
                let n = if i == 79 || i == 124 { 2 } else { 1 };
                if i == 2 {
                    assert_eq!(h.player_counter(A, &named("ENERGY")), 2);
                    assert_eq!(a.library.first(), Some(&top(1)))
                } else {
                    assert_eq!(a.library.len() + n, p.library.len());
                    for k in 1..=n {
                        assert!(a
                            .graveyard
                            .iter()
                            .any(|&x| h.obj(x).moved_from == Some(top(k))))
                    }
                }
                if i == 79 {
                    assert_eq!(a.life, p.life - 2)
                }
            }
            (165, 0) => evade(ally),
            (165, 1) => {
                assert!(has(&h, &a.graveyard, "Isamaru, Hound of Konda"));
                assert_eq!(a.library.len() + 2, p.library.len());
                assert_eq!(a.hand.len(), p.hand.len() + 1)
            }
            (211, _) => assert!(h
                .battlefield
                .iter()
                .any(|&x| h.obj(x).moved_from == Some(top(1)))),
            (218, _) => {
                assert!(has(&h, &a.exile, n));
                attack(&mut h, i, ally);
                let x = find(&h, A, n);
                assert!(h.obj(x).tapped && !h.can_block(big, x));
                main_phase(&mut h, i, B);
                assert_eq!(h.player(B).life, o.life - 4)
            }
            (253 | 297, _) | (287, 0) => {
                if i == 297 {
                    assert!(!h.can_block(ally, big));
                    main_phase(&mut h, i, B)
                }
                until(&mut h, i, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let p = h.active;
                assert!(h
                    .submit(p, Action::DeclareAttackers { attackers: vec![] })
                    .is_err())
            }
            (256, _) => {
                assert!(has(&h, &a.graveyard, "Shivan Dragon"));
                assert_eq!(a.life, p.life + 5)
            }
            (30, _) => {
                assert_ne!(find(&h, A, n), id);
            }
            (51, _) => {
                token("Pilot", (1, 1));
            }
            (70, _) => {
                assert_eq!(pt(&h, who), (1, 1));
                evade(who)
            }
            (128, _) => assert!(has(&h, &a.hand, n)),
            (177, _) => {
                hit_b(10);
                assert_eq!(a.life, p.life + 10);
                assert_eq!(
                    h.battlefield
                        .iter()
                        .filter(|&&x| h.obj(x).tapped && h.obj(x).card.name == "Llanowar Elves")
                        .count(),
                    10
                )
            }
            (217, _) => {
                assert!(has(&b, &p.hand, ALLY));
                assert_eq!(a.library.len() + 2, p.library.len());
                assert_eq!(a.hand.len(), p.hand.len() + 1)
            }
            (239, _) => {
                assert_eq!(b.player_counter(A, &named("ENERGY")), 3);
                assert_eq!(h.player_counter(A, &named("ENERGY")), 0);
                token("Golem", (3, 3));
            }
            (317, _) => {
                assert_eq!(a.library.len() + 3, p.library.len());
                assert_eq!(q.library.len() + 3, o.library.len());
                token("Zombie", (4, 4));
            }
            (335, _) => {
                draw(2);
                for k in 1..=2 {
                    assert!(a.hand.iter().any(|&x| h.obj(x).moved_from == Some(top(k))))
                }
            }
            (9, _) => gain(ally, Haste),
            (17 | 40, _) => {
                assert_eq!(p.hand.len(), a.hand.len());
                assert_eq!(a.library.len(), p.library.len());
                assert!(has(&h, &a.graveyard, "Mind Stone"))
            }
            (155, 0) => {
                draw(1);
                assert_eq!(count(&h, id, CounterKind::loyalty()), 5);
                assert_eq!(
                    count(&h, ally, CounterKind::P1P1) + count(&h, art, CounterKind::P1P1),
                    1
                )
            }
            (155, 1) => {
                evade(ally);
                evade(art)
            }
            (236, _) => plus(ally, 1),
            (287, 1) => {
                delta(big, -1, -1);
                delta(air, 0, 0)
            }
            (14, _) => {
                evade(ally);
                gain(ally, Lifelink)
            }
            (27, _) => gain(id, Haste),
            (29, _) => {
                hit_b(2);
                assert_eq!(a.life, p.life + 2)
            }
            (33, _) => hit_b(2),
            (43, _) => {
                for x in [ally, art, id] {
                    delta(x, 1, 0);
                    gain(x, Haste)
                }
            }
            (54 | 173, _) => {
                assert_eq!(p.exile.len(), 1);
                assert!(a.exile.is_empty());
                assert_eq!(a.hand.len(), 1);
                assert_eq!(h.obj(a.hand[0]).moved_from, Some(p.exile[0]))
            }
            (57, _) => evade(who),
            (59, _) => {
                assert_eq!(p.hand.len(), 1);
                assert_eq!(a.hand.len(), 1);
                assert_ne!(p.hand, a.hand);
                assert_eq!(a.library.len(), p.library.len())
            }
            (60, _) => {
                assert_eq!(count(&h, id, named("STORAGE")), 1);
                next(&mut h, i);
                g = h
            }
            (65, _) => gain(who, Menace),
            (76, _) => {
                assert_eq!(count(&b, id, named("VERSE")), 1);
                assert_eq!(q.hand.len() + 1, o.hand.len());
                assert_eq!(q.graveyard.len(), o.graveyard.len() + 1)
            }
            (77, _) => {
                assert!(!h.battlefield.contains(&enemy_art));
                assert_eq!(q.graveyard.len(), o.graveyard.len() + 1)
            }
            (94, _) => {
                assert_eq!(a.hand.len(), p.hand.len() + 1);
                assert_eq!(a.library.len() + 2, p.library.len())
            }
            (105, _) => {
                assert_eq!(a.hand.len(), p.hand.len());
                assert_eq!(a.library.len() + 1, p.library.len());
                assert_eq!(h.obj(*a.hand.last().unwrap()).moved_from, Some(top(1)))
            }
            (109, _) => {
                assert!(has(&h, &a.hand, "Basking Broodscale"));
                assert_eq!(tokens(&h, "Scion").len(), 1)
            }
            (115 | 194 | 289, _) => {
                draw(1);
                assert_eq!(h.obj(*a.hand.last().unwrap()).moved_from, Some(top(1)))
            }
            (117, _) => hit_b(1),
            (120 | 139 | 350, _) => {
                assert!(has(&h, &a.graveyard, "Mind Stone"));
                match i {
                    120 => assert!(has(&h, &a.graveyard, n)),
                    139 => delta(id, 2, 0),
                    _ => assert_eq!(a.life, p.life - 2),
                }
            }
            (122, _) => {
                assert!(a.hand.is_empty());
                assert_eq!(a.library.len() + 2, p.library.len());
                assert_eq!(a.graveyard.len(), p.graveyard.len() + 4)
            }
            (132 | 245, _) => cast_exiled(top(1)),
            (145, _) => assert!(has(&h, &a.hand, n)),
            (157, 0) => assert_eq!(count(&h, art, named("CHARGE")), 2),
            (157, 2) => {
                assert_eq!(a.library.len() + 1, p.library.len());
                assert!(h
                    .battlefield
                    .iter()
                    .any(|&x| !b.battlefield.contains(&x) && h.obj(x).tapped))
            }
            (158, _) => {
                assert_eq!(count(&h, id, named("STUN")), 1);
                for k in 1..=pt(&b, id).0 {
                    cast_exiled(top(k as usize))
                }
            }
            (159, _) => {
                assert_eq!(q.hand.len(), o.hand.len());
                assert!(!q.hand.iter().any(|x| o.hand.contains(x)));
                assert_eq!(o.library.len(), q.library.len())
            }
            (160, 0) => {
                let life = p.life;
                put(&mut h, A, "Shock", Zone::Hand);
                let x = *h.player(A).hand.last().unwrap();
                answer(&mut h, Action::cast(x, vec![Target::Object(ally)]));
                settle(&mut h, i);
                assert_eq!(h.player(A).life, life);
                assert_eq!(h.obj(ally).damage, 1)
            }
            (161, _) => delta(id, 1, 0),
            (162, _) | (323, 0) => assert_eq!(pt(&h, who), (2, 2)),
            (164, _) => {
                assert_eq!(a.library.len() + 3, p.library.len());
                assert_eq!(a.hand.len(), p.hand.len() + 2);
                assert_eq!(a.graveyard.len(), p.graveyard.len() + 4)
            }
            (183, _) => {
                draw(1);
                assert_eq!(tokens(&h, "Role").len(), 1)
            }
            (184, _) => {
                assert_eq!(h.obj(big).damage, 2);
                assert_eq!(a.life, p.life + 2);
                assert!(has(&h, &a.graveyard, n))
            }
            (185, _) => {
                assert_eq!(q.library.len() + 1, o.library.len());
                assert_eq!(q.graveyard.len(), o.graveyard.len() + 1);
                assert_eq!(q.hand.len(), o.hand.len())
            }
            (186, _) => {
                assert_eq!(q.library.len() + 1, o.library.len());
                assert_eq!(q.graveyard.len(), o.graveyard.len() + 1)
            }
            (188, _) => {
                assert_eq!(a.exile.len(), 2);
                assert_eq!(
                    a.exile
                        .iter()
                        .filter(|&&x| !h.legal_actions_of_card(A, x).is_empty())
                        .count(),
                    1
                )
            }
            (195, 0) => draw(2),
            (195, 1) => assert_eq!(h.obj(big).damage, 3),
            (213, _) => hit_b(7),
            (214, _) => {
                assert_eq!(a.exile.len(), 5);
                assert_eq!(tokens(&h, "Myr").len(), 5)
            }
            (228, _) => {
                assert!(q.exile.is_empty() && has(&h, &q.graveyard, "Island"));
                assert_eq!(a.library.len() + 1, p.library.len());
                assert_eq!(a.hand.len(), p.hand.len())
            }
            (242, _) => {
                assert!(has(&h, &a.exile, ALLY) && has(&h, &q.exile, BIG));
                main_phase(&mut h, i, B);
                assert_ne!(find(&h, A, ALLY), ally);
                assert_ne!(find(&h, B, BIG), big)
            }
            (275, _) => {
                assert!(has(&h, &a.graveyard, ALLY));
                assert!(h.battlefield.contains(&big));
                assert!(!h.battlefield.contains(&ally))
            }
            (281, _) => {
                assert_eq!(q.exile.len(), 1);
                assert_eq!(h.obj(q.exile[0]).moved_from, o.library.last().copied());
                assert_eq!(a.life, p.life + 1)
            }
            (286, _) => draw(2),
            (288, _) => {
                assert_eq!(a.library.len() + 2, p.library.len());
                assert_eq!(a.hand.len(), p.hand.len() + 1);
                token("Pilot", (1, 1));
            }
            (302, _) => {
                assert_eq!(a.hand.len(), p.hand.len() + 2);
                assert_eq!(a.library.len() + a.hand.len(), p.library.len());
                assert_eq!(a.graveyard.len(), p.graveyard.len() + a.hand.len())
            }
            (314, _) => {
                let power = pt(&b, id).0;
                delta(big, -power, -power)
            }
            (323, 1) => {
                gain(art, Deathtouch);
                gain(art, Lifelink)
            }
            (333, _) => assert!(has(&h, &q.graveyard, BIG)),
            (338, _) => {
                assert_eq!(q.exile.len(), 1);
                assert!(o
                    .library
                    .iter()
                    .rev()
                    .take(2)
                    .any(|&x| h.obj(q.exile[0]).moved_from == Some(x)))
            }
            (348, _) => {
                assert_eq!(a.hand.len(), p.hand.len());
                assert_eq!(a.library.len() + 1, p.library.len());
                assert_eq!(a.graveyard.len(), p.graveyard.len() + 1)
            }
            (365, _) => {
                let x = token("Knight", (2, 2));
                assert!(kw(&h, x, Vigilance))
            }
            (3, 0) => {
                assert!(has(&h, &a.exile, n));
                main_phase(&mut h, i, B);
                assert_ne!(find(&h, A, n), id)
            }
            (3, 1) | (67 | 82 | 111 | 127 | 197 | 299 | 310 | 322 | 341, _) => evade(id),
            (3, 2) => delta(id, 1, -1),
            (3, 3) => delta(id, -1, 1),
            (4, _) => {
                assert!(has(&b, &p.graveyard, "Forest"));
                assert!(!has(&h, &a.graveyard, "Forest"));
                assert!(h
                    .battlefield
                    .iter()
                    .any(|&x| h.obj(x).card.name == "Forest" && h.obj(x).tapped))
            }
            (5 | 20 | 38, _) => {
                hit_b(if i == 20 { 1 } else { 2 });
                if i == 38 {
                    assert_eq!(a.life, p.life + 2)
                }
            }
            (7, _) => {
                assert_eq!(q.library.len() + 2, o.library.len());
                assert_eq!(q.graveyard.len(), o.graveyard.len() + 2)
            }
            (8 | 189 | 205 | 238 | 270 | 274, _) => {
                assert!(h.obj(who).tapped);
                main_phase(&mut h, i, B);
                assert!(h.obj(who).tapped)
            }
            (11, _) => {
                hit_b(1);
                assert_eq!(count(&h, id, named("FADE")), 3)
            }
            (12, _) => {
                draw(1);
                assert_eq!(a.life, p.life + 2);
                assert_eq!(count(&h, id, named("CHARGE")), 0)
            }
            (13 | 102 | 135 | 181 | 206 | 215 | 250 | 277 | 280 | 50 | 21, _) => {
                plus(
                    id,
                    match i {
                        13 | 102 | 206 | 280 => 2,
                        181 => 3,
                        215 => 5,
                        250 => 4,
                        _ => 1,
                    },
                );
                match i {
                    21 => {
                        token("Spawn", (0, 1));
                    }
                    135 => {
                        gain(id, Vigilance);
                        gain(id, Haste);
                        gain(id, Indestructible)
                    }
                    181 => assert_eq!(a.life, p.life - 5),
                    206 => cast_exiled(top(1)),
                    _ => (),
                }
            }
            (15, _) => gain(id, Reach),
            (64, _) => gain(id, Trample),
            (16, _) => {
                assert!(has(&h, &a.exile, ALLY));
                assert_eq!(a.life, p.life + 2)
            }
            (18, 0) => {
                assert_eq!(a.library.len() + 1, p.library.len());
                assert_eq!(a.exile.len(), 1);
                next(&mut h, i);
                g = h
            }
            (18, 1) => {
                assert_eq!(a.hand.len(), p.hand.len() + 1);
                assert!(a.exile.is_empty())
            }
            (22 | 137, _) => hit_b(2),
            (23 | 37 | 193 | 259 | 313, _) => {
                draw(1);
                assert!(a.hand.iter().any(|&x| h.obj(x).moved_from == Some(top(1))));
                let depth = match i {
                    23 => 3,
                    193 => 5,
                    _ => 4,
                };
                assert_eq!(a.library.last(), Some(&top(depth + 1)))
            }
            (24 | 42 | 156 | 168 | 208 | 252, _) => {
                let x = if i == 24 || i == 208 { ally } else { id };
                assert!(h
                    .card_view(x)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, Protection(_) | ProtectionFrom(..))))
            }
            (25, _) => {
                token("Rat", (1, 1));
            }
            (26 | 73 | 125 | 166 | 202, _) => {
                assert_eq!(a.life, p.life + if i == 125 { pt(&b, id).0 } else { 2 })
            }
            (28 | 61 | 81 | 112, _) => {
                assert!(!b.obj(big).tapped && h.obj(big).tapped);
                if i == 81 {
                    assert_eq!(tokens(&h, "Scion").len(), 1)
                }
            }
            (52, _) => assert_eq!(
                count(&h, id, named("CHARGE")),
                count(&b, id, named("CHARGE")) + 1
            ),
            (32, _) => gain(id, FirstStrike),
            (39 | 46 | 292, _) => {
                delta(big, -2, -2);
                if i == 292 {
                    assert_eq!(tokens(&h, "Elf").len(), 2)
                }
            }
            (41 | 151 | 366, _) => {
                let x = find(&h, A, AIR);
                assert_eq!(h.obj(x).moved_from, Some(top(1)));
                if i == 151 {
                    assert!(kw(&h, x, Haste));
                    main_phase(&mut h, i, B);
                    assert!(has(&h, &h.player(A).graveyard, AIR))
                }
            }
            (
                44 | 66 | 75 | 80 | 87 | 88 | 110 | 143 | 144 | 210 | 220 | 234 | 266 | 291 | 301
                | 304 | 347 | 354 | 355 | 357,
                _,
            ) => {
                assert_eq!(a.life, p.life);
                if i != 88 {
                    assert!(h.battlefield.contains(&ally));
                    assert_eq!(h.obj(ally).damage, 0);
                }
                assert_eq!(q.graveyard.len(), o.graveyard.len() + 1);
                assert_eq!(
                    h.obj(*q.graveyard.last().unwrap()).card.name,
                    if i == 304 { ALLY } else { "Shock" }
                );
            }
            (48, 0) | (116 | 169 | 296, _) => delta(id, 1, 1),
            (48, 1) | (131, _) => assert_eq!(h.obj(big).damage, pt(&b, id).0),
            (49, _) => gain(id, Menace),
            (53, 0) => {
                assert!(has(&h, &a.exile, ALLY));
                g = h
            }
            (53, 1) => {
                assert_ne!(find(&h, A, ALLY), ally);
                assert!(a.exile.is_empty())
            }
            (55 | 56 | 196 | 241 | 340 | 351, _) => plus(ally, if i == 55 { 2 } else { 1 }),
            (58, _) => {
                draw(1);
                assert!(q.graveyard.is_empty());
                assert_eq!(q.library.len(), o.library.len() + o.graveyard.len())
            }
            (62, _) => assert!(has(&h, &a.hand, "Pacifism")),
            (69 | 249 | 331 | 332 | 349 | 353, 0) => {
                token("Saproling", (1, 1));
                assert_eq!(count(&h, id, named("SPORE")), 0);
                g = h
            }
            (69, 1) => delta(big, -1, -1),
            (74, _) => delta(id, 2, 0),
            (84, _) => {
                let x = find(&h, B, BIG);
                assert!(x != big && h.obj(x).tapped)
            }
            (89, 0) | (243, _) => {
                assert!(h.battlefield.iter().any(|&x| !b.battlefield.contains(&x)
                    && h.obj(x).card.name == "Plains"
                    && h.obj(x).tapped))
            }
            (90, _) => {
                hit_b(1);
                assert_eq!(a.life, p.life + 1)
            }
            (92 | 114 | 235, _) => {
                delta(who, 2, 2);
                gain(
                    who,
                    match i {
                        92 => Trample,
                        114 => Shroud,
                        _ => Vigilance,
                    },
                )
            }
            (93, _) => {
                let x = token("Samurai", (2, 2));
                assert!(kw(&h, x, Vigilance));
                assert_eq!(a.exile.len(), 2)
            }
            (95 | 100 | 191 | 204, _) => {
                assert_eq!(a.hand.len(), p.hand.len());
                assert_eq!(a.library.len() + 1, p.library.len());
                assert!(!a.hand.contains(&p.hand[0]))
            }
            (96, _) => {
                draw(1);
                assert_eq!(q.exile.len(), o.exile.len() + 1)
            }
            (97 | 101 | 293, _) => assert_eq!(h.obj(id).regen_shields, b.obj(id).regen_shields + 1),
            (99, _) => {
                delta(id, 1, 0);
                assert_eq!(a.life, p.life - 1)
            }
            (104 | 227, _) => {
                assert_eq!(tokens(&h, "Clue").len(), 1);
                if i == 227 {
                    assert_eq!(a.life, p.life + 2);
                    assert!(has(&h, &a.exile, "Walking Corpse"))
                }
            }
            (106, _) => gain(id, Haste),
            (113, 0) => delta(ally, 2, 2),
            (113, 1) => delta(ally, 4, 4),
            (118 | 170 | 207 | 248 | 320, _) => delta(id, 1, 0),
            (121, 0) => assert!(has(&h, &a.hand, "Walking Corpse")),
            (121, 1) => plus(ally, 1),
            (126, _) => {
                assert_eq!(pt(&h, id), (4, 4));
                assert!(h.chars(id).types.has_subtype("Juggernaut"))
            }
            (129 | 272, _) => assert!(!h.obj(ally).tapped),
            (130, _) => delta(id, 2, 1),
            (133, _) => {
                assert!(count(&b, id, named("CHARGE")) > 0);
                hit_b(count(&b, id, named("CHARGE")))
            }
            (134, _) => hit_b(pt(&b, id).0),
            (136, _) => {
                cast_exiled(top(1));
                assert_eq!(tokens(&h, "Treasure").len(), 2)
            }
            (138, _) => gain(ally, Shroud),
            (141 | 172 | 175 | 262 | 271, _) => {
                if i == 172 {
                    assert_eq!(pt(&h, ally), (2, 4))
                }
                let life = q.life;
                attack(&mut h, i, ally);
                main_phase(&mut h, i, B);
                assert_eq!(h.player(B).life, life)
            }
            (147, _) => {
                hit_b(1);
                assert_eq!(a.life, p.life - 1);
                assert_eq!(h.obj(air).damage, 1);
                assert_eq!(h.obj(id).damage, 1);
                assert_eq!(h.obj(big).damage, 0)
            }
            (150, _) => delta(id, 1, 0),
            (152 | 171, _) => {
                delta(id, 1, 0);
                gain(id, Menace)
            }
            (153, _) => {
                let x = token("Thopter", (1, 1));
                assert!(kw(&h, x, Flying))
            }
            (154, _) => {
                plus(id, -1);
                plus(ally, 1);
                gain(ally, Haste)
            }
            (163, _) => delta(id, 2, 0),
            (167 | 229, _) => cast_exiled(*o.library.last().unwrap()),
            (179, _) => {
                let x = token("Soldier", (1, 1));
                assert!(kw(&h, x, Lifelink))
            }
            (180, _) => {
                gain(ally, Indestructible);
                gain(art, Indestructible);
                assert!(!kw(&h, big, Indestructible))
            }
            (190, 0) => assert!(!h.obj(art).tapped),
            (192, _) => delta(id, 2, -2),
            (200, _) => {
                assert_eq!(q.hand.len() + 1, o.hand.len());
                assert_eq!(q.exile.len(), o.exile.len() + 1)
            }
            (201, _) => {
                delta(id, 3, 3);
                assert!(has(&h, &q.graveyard, AIR))
            }
            (203, _) => {
                draw(1);
                assert_eq!(a.library.first(), Some(&top(1)))
            }
            (212, _) => assert_eq!(
                tokens(&h, "Spirit").len(),
                b.battlefield
                    .iter()
                    .filter(|&&x| b.obj(x).controller == A)
                    .count()
            ),
            (216 | 221 | 258 | 305 | 324 | 326 | 337, _) => {
                hit_b(1 + i32::from(i == 305));
                match i {
                    221 => assert_eq!(tokens(&h, "Blood").len(), 1),
                    324 => cast_exiled(top(1)),
                    _ => (),
                }
            }
            (219, _) => assert_eq!(tokens(&h, "Food").len(), 1),
            (222..=226 | 264 | 283 | 318 | 352 | 362, _) => {
                let depth = if i <= 226 { 2 } else { 1 };
                assert_eq!(a.library.len(), p.library.len());
                assert_eq!(a.library.last(), Some(&top(depth + 1)));
                for k in 1..=depth {
                    assert!(a.library[..depth].contains(&top(k)))
                }
            }
            (233, _) => {
                assert_eq!(pt(&b, who), (3, 2));
                gain(who, Vigilance)
            }
            (237, _) => {
                assert!(has(&h, &a.exile, n));
                assert!(has(&h, &a.exile, ALLY));
                assert!(has(&h, &q.exile, BIG));
                assert!(h.battlefield.iter().all(|&x| !h.is_creature(x)))
            }
            (240, _) => delta(ally, 2, 0),
            (246, _) => {
                token("Spawn", (0, 1));
            }
            (249 | 303, 1) | (247 | 298 | 312 | 346 | 363, 0) => draw(1),
            (251, _) => assert_eq!(a.exile.len(), p.exile.len() + 1),
            (255, _) => delta(id, 2, 0),
            (263, _) => {
                delta(id, 2, 2);
                gain(id, Lifelink)
            }
            (268, _) => plus(big, 2),
            (276, _) => {
                let x = find(&h, A, "New Planet");
                assert!(h.obj(x).token && h.obj(x).tapped);
                delta(id, 2, 2)
            }
            (278 | 290, _) => {
                assert!(a.graveyard.is_empty() && q.graveyard.is_empty());
                assert!(has(&h, &a.exile, "Walking Corpse") && has(&h, &q.exile, ALLY));
                if i == 290 {
                    draw(1)
                }
            }
            (284, _) => {
                assert!(has(&h, &a.exile, "Walking Corpse"));
                assert_eq!(h.obj(id).damage, 2)
            }
            (285, _) => draw(2),
            (294, _) => gain(id, Deathtouch),
            (303, 0) => {
                assert!(q.graveyard.is_empty() && !o.graveyard.is_empty());
                assert!(has(&h, &q.exile, ALLY))
            }
            (307, 0) => gain(id, Flying),
            (307, 1) => {
                gain(ally, Hexproof);
                gain(art, Indestructible)
            }
            (315, _) => {
                delta(id, 1, 2);
                assert!(!h
                    .legal_actions_of_card(A, id)
                    .iter()
                    .any(|x| matches!(x, Action::Activate { .. })))
            }
            (316, _) => {
                gain(ally, Flying);
                gain(ally, Vigilance)
            }
            (319, _) => gain(id, Shroud),
            (331, 1) => delta(id, 1, 2),
            (332, 1) => delta(ally, 1, 1),
            (336, _) => {
                assert!(has(&h, &a.exile, "Walking Corpse"));
                assert_eq!(tokens(&h, "Mutagen").len(), 1)
            }
            (339, _) => {
                delta(ally, 2, 2);
                delta(big, 2, 2)
            }
            (344, _) => {
                assert!(has(&h, &a.exile, "Walking Corpse"));
                assert_eq!(a.life, p.life + 1)
            }
            (353, 1) => gain(ally, Haste),
            (356, _) => {
                token("Scion", (1, 1));
                assert!(q.exile.is_empty());
                assert!(has(&h, &q.graveyard, "Island"))
            }
            (361, _) => {
                delta(big, 4, 0);
                main_phase(&mut h, i, B);
                assert!(has(&h, &h.player(A).graveyard, n))
            }
            _ => panic!("uncovered {i} {j}"),
        }
        hit += 1;
    }
    if mana_count > 0 {
        mana(&g, i, id, mana_count, &mut replay);
        hit += mana_count
    }
    assert!(hit > 0)
}
