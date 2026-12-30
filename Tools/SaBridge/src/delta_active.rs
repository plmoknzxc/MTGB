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
    r["seq"].as_u64().unwrap() as usize - 7500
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
                        if matches!(i, 155) {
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
        89 | 117 | 203 | 225 | 239 | 260 | 305 => HOST,
        60 => BIG,
        248 => SMALL,
        22 => "Channeler Initiate",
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
        0 => assert_eq!(energy(g), 6),
        2 => assert_eq!(num(g, "Clue"), 1),
        5 | 6 => assert_eq!(plus(g, id), if i == 5 { 1 } else { 2 }),
        11 | 12 => assert_eq!(num(g, "Blood"), 1),
        14 | 255 | 265 => assert_eq!(num(g, "Food"), 1),
        16 | 19 | 38 | 70 | 167 => assert_eq!(g.obj(id).counters.values().sum::<i32>(), 2),
        21 => assert_eq!((a.life, g.player(B).life), (41, 44)),
        22 => assert_eq!(pt(g, id), (0, 1)),
        24 | 75 => assert_eq!(num(g, "Kithkin"), 3),
        25 => assert_eq!(num(g, "Servo"), 1),
        30 | 59 | 111 | 195 | 241 | 309 => assert!(plus(g, id) > 0),
        31 => assert_eq!(plus(g, id), 5),
        39 => assert_eq!(energy(g), 6),
        42 => assert_eq!(num(g, "Zombie"), 1),
        51 | 314 => assert_eq!(energy(g), 3),
        52 | 82 | 156 | 198 | 268 | 269 | 271 | 272 | 274 | 295 => assert!(g.obj(id).tapped),
        53 => assert_eq!(plus(g, id), 4),
        60 => {
            let enemy = g.obj(find(g, BIG));
            assert!(enemy.tapped);
            assert_eq!(enemy.counters.values().sum::<i32>(), 1)
        }
        32 => assert_eq!(plus(g, id), 1),
        41 => assert_eq!(g.obj(id).counters.values().sum::<i32>(), 3),
        144 | 317 => assert_eq!(g.obj(id).counters.values().sum::<i32>(), 3),
        168 => assert_eq!(g.obj(id).counters.values().sum::<i32>(), 2),
        196 => assert_eq!(plus(g, id), 5),
        162 => assert_eq!(num(g, "Zombie"), 1),
        77 | 79 => assert_eq!(num(g, "Spirit"), 1),
        84 => assert_eq!(num(g, "Soldier"), 1),
        89 | 117 | 203 | 225 | 239 | 260 | 305 => {
            assert_eq!(g.obj(id).attached_to, Some(find(g, HOST)))
        }
        90 => assert_eq!(num(g, "Detective"), 1),
        97 => assert_eq!(pt(g, token(g, "Plant")), (0, 1)),
        98 => assert_eq!(num(g, "Kithkin"), 3),
        112 | 276 | 283 => {
            assert_eq!(plus(g, id), 3);
            if i == 276 {
                assert_eq!(num(g, "Gnome"), 3)
            }
        }
        145 => assert_eq!(num(g, "Thopter"), 2),
        149 | 229 => assert_eq!(a.hand.len(), 1),
        154 => assert_eq!(num(g, "Mercenary"), 1),
        165 => assert_eq!(num(g, "Mutagen"), 1),
        185 => assert_eq!(plus(g, find(g, ALLY)), 1),
        204 => assert_eq!(a.life, 41),
        209 | 304 => assert_eq!(num(g, "Vibranium"), if i == 209 { 2 } else { 1 }),
        210 | 218 => assert_eq!(num(g, "Goblin"), if i == 210 { 3 } else { 2 }),
        215 => assert_eq!(num(g, "Treasure"), 1),
        221 | 264 => assert_eq!(energy(g), 2),
        232 | 233 => assert_eq!(plus(g, id), 4),
        248 => assert!(has(g, &g.player(B).exile, SMALL)),
        252 => assert_eq!(pt(g, find(g, ALLY)), (4, 3)),
        278 => assert_eq!(num(g, "Gnome"), 2),
        _ => (),
    }
}
fn choose(g: &Game, id: ObjectId, i: usize, j: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let gy = |n| Target::Object(at(g, &g.player(A).graveyard, n));
    let targets = match i {
        4 | 12 | 13 | 94 | 104 | 266 | 16 | 20 | 45 | 60 | 64 | 69 | 70 | 77 | 78 | 96 | 100
        | 107 | 116 | 123 | 136 | 137 | 150 | 155 | 157 | 172 | 175 | 189 | 191 | 194 | 211
        | 221 | 228 | 230 | 233 | 234 | 243 | 277 | 298 => {
            vec![obj(if i == 45 { "Barony Vampire" } else { BIG })]
        }
        6 | 187 | 209 => vec![gy("Bone Saw")],
        8 => vec![gy("Gigantosaurus")],
        11 => vec![gy("Storm Crow"), gy("Flying Men")],
        15 | 50 | 93 | 128 | 139 | 207 | 208 | 256 | 316 => vec![obj(LEG)],
        5 | 9 | 19 | 29 | 32 | 34 | 72 | 82 | 99 | 126 | 129 | 146 | 166 | 169 | 174 | 182
        | 185 | 197 | 205 | 212 | 222 | 224 | 232 | 270 | 306 | 311 => vec![obj(ALLY)],
        23 | 27 | 35 | 89 | 48 | 71 | 95 | 102 | 112 | 118 | 134 | 142 | 145 | 163 | 190 | 210
        | 218 | 237 | 255 | 265 | 267 | 283 | 296 | 301 | 315 | 321 | 323 | 324 => {
            vec![Target::Player(B)]
        }
        28 => vec![obj("Leatherback Baloth"), obj(BIG)],
        39 | 73 | 133 | 167 | 248 | 282 => vec![gy("Storm Crow")],
        40 | 85 | 119 | 241 | 281 | 317 => vec![obj("Bone Saw")],
        42 => vec![Target::Object(token(g, "Zombie"))],
        47 | 308 | 312 => vec![obj("Mana Confluence")],
        49 => vec![obj("Affa Protector")],
        53 | 285 => vec![Target::Player(A)],
        74 => vec![obj("Azorius Guildgate")],
        80 | 251 => vec![obj(SMALL)],
        90 => vec![Target::Object(token(g, "Detective"))],
        108 => vec![obj("Llanowar Elves")],
        130 if j == 1 => vec![obj(BIG)],
        152 if j == 1 => vec![gy("Shock")],
        160 => vec![gy("Storm Crow"), gy("Forest"), gy("Shock")],
        161 => vec![gy("Amrou Seekers")],
        170 | 200 => vec![obj("Snow-Covered Forest")],
        173 => vec![obj(SMALL)],
        176 => vec![obj("Bellows Lizard")],
        183 => vec![obj("Ornithopter")],
        186 => vec![gy(ALLY)],
        216 => vec![obj("Storm Crow")],
        220 | 284 => vec![obj(HOST)],
        238 => vec![obj(BIG)],
        253 => vec![Target::Player(B)],
        258 => vec![obj("Ageless Guardian")],
        260 => vec![obj("Glorious Anthem")],
        279 => vec![obj(if j == 0 { BIG } else { ALLY })],
        280 => vec![obj("Bog Rats")],
        289 => vec![obj(ALLY), obj(ART)],
        290 => vec![Target::Object(id)],
        309 if j == 1 => vec![Target::Player(B)],
        310 => vec![obj(BIG)],
        313 => vec![obj(BIG), obj(ALLY), obj(ART)],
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
                i != 313 && t != targets,
                std::cmp::Reverse(t.len()),
                c.x.abs_diff(2),
                cost.contains(&id),
                !has(g, &cost, ART),
                if i == 137 {
                    cost.len().abs_diff(4)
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
fn hand(g: &mut Game, n: &str, count: u32) {
    let def = g.obj(at(g, &g.player(A).library, n)).card.clone();
    g.dev(mtg_engine::DevOp::Put {
        owner: A,
        def,
        zone: Zone::Hand,
        count,
        ready: false,
        bottom: false,
    })
    .unwrap();
}
fn opp(g: &mut Game, i: usize) {
    main(g, B, i);
    sub(g, Action::Pass)
}
// Run alternate branches on a separate board so that a change to trigger
// preparation cannot alter the choices submitted by the interaction replay.
fn extra_trigger(mut h: Game, i: usize, id: ObjectId) {
    match i {
        94 | 119 | 287 => {
            let mut db = practice::catalog_db(&[]);
            let n = match i {
                94 => "Whitesun's Passage",
                119 => "Giant Growth",
                _ => "Ainok Tracker",
            };
            let def = db.get(n).unwrap();
            assert_eq!(plus(&h, id), 0);
            if i == 287 {
                let c = h.create_card(A, def, Zone::Hand);
                let morph = h
                    .legal_actions_of_card(A, c)
                    .into_iter()
                    .find(|a| matches!(a,Action::Cast{choices,..} if choices.face_down))
                    .unwrap();
                sub(&mut h, morph);
                settle(&mut h, i);
                assert!(h.battlefield.iter().any(|&o| h.is_face_down(o)));
                assert_eq!(plus(&h, id), 0);
                next(&mut h, i);
                assert_eq!(plus(&h, id), 1);
                next(&mut h, i);
                assert_eq!(plus(&h, id), 1);
            } else if i == 94 {
                for j in 1..=3 {
                    let life = h.player(A).life;
                    h.create_card(A, def.clone(), Zone::Hand);
                    cast(&mut h, i, n, vec![]);
                    assert_eq!(h.player(A).life, life + 5);
                    assert_eq!(plus(&h, id), 2 * j);
                    next(&mut h, i);
                    assert_eq!(
                        h.legal_actions_of_card(A, id)
                            .iter()
                            .any(|a| matches!(a, Action::Activate { .. })),
                        j == 3
                    );
                }
            } else {
                for j in 1..=2 {
                    h.create_card(A, def.clone(), Zone::Hand);
                    cast(&mut h, i, n, vec![Target::Object(id)]);
                    // Valiant grants +0/+2 only once, separately from each +3/+3.
                    assert_eq!(pt(&h, id), (3 + 3 * j, 3 + 3 * j));
                }
                next(&mut h, i);
                assert_eq!(pt(&h, id), (3, 1));
            }
        }
        261 | 276 | 304 => {
            if i == 304 {
                let crew = choose(&h, id, i, 1);
                sub(&mut h, crew);
                settle(&mut h, i);
                assert!(h.is_creature(id));
            }
            let life = h.player(A).life;
            let prior = h.battlefield.clone();
            attack(&mut h, i, id);
            match i {
                261 => assert_eq!(h.player(A).life, life + 1),
                276 => assert_eq!(num(&h, "Gnome"), 6),
                _ => {
                    assert_eq!(num(&h, "Vibranium"), 2);
                    assert!(h
                        .battlefield
                        .iter()
                        .any(|&o| !prior.contains(&o) && h.obj(o).token && h.obj(o).tapped));
                }
            }
        }
        _ => unreachable!(),
    }
}

fn before(g: &mut Game, i: usize, id: ObjectId) {
    let n = g.obj(id).card.name.clone();
    if !matches!(i, 61 | 149 | 168 | 214 | 248 | 252) {
        next(g, i)
    }
    if matches!(i, 94 | 119 | 261 | 276 | 287 | 304) {
        extra_trigger(g.clone(), i, id);
    }
    match i {
        5 | 9 | 32 | 34 | 72 | 99 => attack(g, i, find(g, ALLY)),
        10 | 43 | 57 | 58 | 78 | 86 | 133 | 211 | 290 | 297 => attack(g, i, id),
        60 => counter(g, find(g, BIG), CounterKind::Named("STUN".into()), 1),
        17 => {
            cast(g, i, "Shock", vec![Target::Object(id)]);
            assert_eq!(plus(g, id), 1)
        }
        27 | 206 | 177 => {
            g.dev(mtg_engine::DevOp::PlayerCounters {
                player: A,
                kind: CounterKind::Named("ENERGY".into()),
                delta: match i {
                    177 => 5,
                    _ => 3,
                },
            })
            .unwrap();
            if i == 177 {
                let c = g.player(A).hand[0];
                let land = g
                    .legal_actions_of_card(A, c)
                    .into_iter()
                    .find(|a| matches!(a, Action::PlayLand { .. }))
                    .unwrap();
                sub(g, land);
                settle(g, i);
                assert_eq!(energy(g), 6)
            }
        }
        48 => {
            hand(g, "Shock", 2);
            for _ in 0..3 {
                cast(g, i, "Shock", vec![Target::Player(B)])
            }
            assert_eq!(energy(g), 6)
        }
        29 | 159 => attack(g, i, find(g, ALLY)),
        33 | 55 => {
            for c in [BIG, "Gigantosaurus"] {
                if !has(g, &g.player(A).hand, c) {
                    hand(g, c, 1);
                }
                cast(g, i, c, vec![])
            }
            assert_eq!(plus(g, id), 2)
        }
        35 | 186 => cast(g, i, "Shock", vec![Target::Object(find(g, ALLY))]),
        45 => attack(g, i, find(g, "Barony Vampire")),
        56 => {
            for _ in 0..2 {
                attack(g, i, id);
                next(g, i)
            }
            assert_eq!(num(g, "Blood"), 2)
        }
        68 => {
            let card = "Skullport Merchant";
            next(g, i);
            for _ in 0..2 {
                cast(g, i, card, vec![])
            }
        }
        67 => opp(g, i),
        103 => {
            hand(g, "Shock", 2);
            for _ in 0..2 {
                cast(g, i, "Shock", vec![Target::Player(B)])
            }
            assert_eq!(num(g, "Clue"), 1);
            opp(g, i)
        }
        85 => {
            let x = find(g, "Gigantosaurus");
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            sub(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B)), (x, Target::Player(B))],
                },
            );
            settle(g, i);
            assert_eq!(plus(g, id), 1);
            next(g, i);
            counter(g, find(g, ALLY), CounterKind::P1P1, 1)
        }
        266 | 280 => {
            cast(
                g,
                i,
                "Shock",
                vec![Target::Object(find(g, "Walking Corpse"))],
            );
            if i == 266 {
                assert_eq!(num(g, "Spirit"), 1)
            } else {
                assert_eq!(num(g, "Rat"), 1);
                attack(g, i, find(g, "Bog Rats"))
            }
        }
        69 | 116 | 216 | 228 | 258 | 277 => {
            main(g, B, i);
            let x = find(
                g,
                match i {
                    216 => "Storm Crow",
                    258 => "Ageless Guardian",
                    _ => BIG,
                },
            );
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
            if i == 69 {
                advance(g, i, |h| h.step == Step::CombatDamage)
            }
            if i == 277 {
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
            if g.pending().player() == Some(B) {
                sub(g, Action::Pass)
            }
        }
        74 | 83 | 108 | 139 | 170 | 200 => tap(
            g,
            match i {
                74 => find(g, "Azorius Guildgate"),
                83 => id,
                108 => find(g, "Llanowar Elves"),
                139 => find(g, LEG),
                _ => find(g, "Snow-Covered Forest"),
            },
        ),
        79 | 231 | 102 => next(g, i),
        81 | 88 | 110 | 183 | 204 | 219 | 235 | 262 => {
            let c = match i {
                81 => ALLY,
                88 => "Raise the Alarm",
                110 => "Llanowar Elves",
                183 | 235 => "Ornithopter",
                204 => "Serra Angel",
                219 => "Glorious Anthem",
                _ => "Amateur Hero",
            };
            cast(g, i, c, vec![])
        }
        82 | 100 | 125 | 129 | 132 | 165 | 166 | 226 => {
            counter(g, find(g, ALLY), CounterKind::P1P1, 2)
        }
        91 => {
            assert!(g.legal_actions_of_card(A, id).is_empty());
            let x = find(g, "Glorious Anthem");
            let mut def = g.obj(x).def.clone();
            std::sync::Arc::make_mut(&mut def)
                .types
                .subtypes
                .push("Room".to_string());
            g.dev(mtg_engine::DevOp::Put {
                owner: A,
                def,
                zone: Zone::Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
        }
        94 => counter(g, id, CounterKind::P1P1, 6),
        101 | 140 => cast(g, i, "Shock", vec![Target::Player(B)]),
        106 => {
            hand(g, "Shock", 2);
            for _ in 0..3 {
                cast(g, i, "Shock", vec![Target::Player(B)])
            }
        }
        107 | 135 => counter(
            g,
            id,
            CounterKind::Named("CHARGE".into()),
            if i == 107 { 3 } else { 1 },
        ),
        143 => {
            g.dev(mtg_engine::DevOp::PlayerCounters {
                player: B,
                kind: CounterKind::Named("POISON".into()),
                delta: 3,
            })
            .unwrap();
        }
        175 => {
            cast(g, i, "Shock", vec![Target::Player(B)]);
            let x = find(g, ALLY);
            attack(g, i, x);
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            sub(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(find(g, BIG), x)],
                },
            );
            settle(g, i)
        }
        259 => {
            next(g, i);
            next(g, i)
        }

        295 => tap(g, find(g, ALLY)),
        _ => (),
    }
    match i {
        35 | 81 | 110 => assert_eq!(plus(g, id), 1),
        106 => assert_eq!(plus(g, id), 3),
        _ => (),
    }
    if matches!(i, 26 | 82 | 316) {
        let c = g.add_commander(A, g.obj(at(g, &g.player(A).graveyard, LEG)).card.clone());
        if i == 316 {
            sub(g, Action::cast(c, vec![]));
            settle(g, i)
        }
    }
    if i == 138 {
        use mtg_engine::mana::Color::*;
        g.set_deck_note(
            A,
            &n,
            mtg_engine::deck_notes::DeckNote {
                colors: vec![W, U, G],
                ..Default::default()
            },
        )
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
    before(&mut g, i, id);
    let mut submit = |h: &mut Game, z: Zone, a: Action| {
        let a = if let Some((frames, replies)) = &mut proof {
            replay(h, r, z, a, frames, replies)
        } else {
            a
        };
        let sacrifice = matches!(
            i,
            2 | 13
                | 14
                | 21
                | 75
                | 91
                | 101
                | 115
                | 122
                | 141
                | 145
                | 154
                | 163
                | 178
                | 184
                | 202
                | 210
                | 215
                | 217
                | 218
                | 245
                | 255
                | 257
                | 265
                | 275
                | 276
                | 285
                | 291
                | 300
                | 307
        ) || i == 193 && matches!(a, Action::Activate { index: 1, .. });
        let before = if sacrifice && matches!(a, Action::Activate { .. }) {
            let mut invalid = a.clone();
            if let Action::Activate { choices, .. } = &mut invalid {
                let bad = find(h, BIG);
                choices.sacrifice.clear();
                choices.cost_picks = vec![vec![bad]];
                assert!(
                    h.clone().submit(A, invalid).is_err(),
                    "foreign sacrifice {i}"
                );
            }
            Some(h.battlefield.clone())
        } else {
            None
        };
        sub(h, a);
        if let Some(before) = before {
            let gone = before
                .into_iter()
                .filter(|x| !h.battlefield.contains(x))
                .collect::<Vec<_>>();
            assert_eq!(gone.len(), 1, "sacrifice {i}");
            assert_eq!(h.obj(gone[0]).controller, A);
            assert!(!h.stack.is_empty());
        }
        settle(h, i)
    };
    if matches!(
        i,
        8 | 22
            | 26
            | 28
            | 30
            | 50
            | 52
            | 67
            | 81
            | 82
            | 83
            | 93
            | 97
            | 101
            | 103
            | 105
            | 110
            | 113
            | 116
            | 120
            | 128
            | 138
            | 139
            | 143
            | 147
            | 156
            | 163
            | 164
            | 172
            | 173
            | 176
            | 181
            | 183
            | 198
            | 202
            | 204
            | 207
            | 208
            | 230
            | 236
            | 244
            | 246
            | 249
            | 250
            | 262
            | 268
            | 269
            | 271
            | 272
            | 273
            | 274
            | 277
            | 287
            | 292
            | 293
            | 295
            | 298
            | 299
            | 308
            | 312
            | 316
    ) {
        let mut m = g.clone();
        if i == 83 {
            m.dev(mtg_engine::DevOp::Tap {
                card: id,
                tapped: false,
            })
            .unwrap();
        }
        if i == 236 {
            let act = choose(&m, id, i, 0);
            submit(&mut m, Zone::Battlefield, act);
            assert_eq!(num(&m, "Goat"), 1);
            next(&mut m, i)
        }
        let acts = m.legal_mana_actions(A, &|o| o == id);
        assert!(!acts.is_empty(), "no mana {n}");
        let mut seen = std::collections::BTreeSet::new();
        for act in acts {
            let j = if let Action::ActivateMana { index, .. } = act {
                index
            } else {
                unreachable!()
            };
            let mut h = m.clone();
            submit(&mut h, Zone::Battlefield, act);
            seen.insert(j);
            let total = h
                .player(A)
                .pool
                .units()
                .iter()
                .filter(|u| u.source == Some(id))
                .count();
            let mana = h.player(A).pool.counts();
            assert_eq!(
                total,
                match i {
                    30 | 81 | 103 | 110 | 164 | 172 | 249 | 277 => 2,
                    _ => 1,
                },
                "{n} {mana:?}"
            );
            let color = match i {
                26 | 50 | 82 | 93 | 113 | 272 => 0,
                269 => 1,
                208 | 271 => 2,
                101 | 181 | 207 | 268 | 277 => 3,
                97 | 110 | 128 | 164 | 274 | 287 => 4,
                28 | 30 | 67 | 83 | 103 | 105 | 116 | 163 | 172 | 173 | 183 | 202 | 204 | 230
                | 246 | 250 | 293 | 299 | 308 | 312 | 316 => 5,
                _ => 6,
            };
            if color < 6 {
                assert_eq!(mana[color] as usize, total, "{n} {mana:?}")
            }
            match i {
                52 => assert_eq!(charge(&h, id), 1),
                22 => assert_eq!(pt(&h, id), (1, 2)),
                30 => assert_eq!(plus(&h, id) + 1, plus(&m, id)),
                101 => assert_eq!(num(&h, "Spirit"), 0),
                138 => assert_eq!(mana[2] + mana[3] + mana[5], 0),
                143 | 181 => assert_eq!(m.player(B).life - h.player(B).life, 1),
                236 if j > 0 => {
                    assert_eq!(num(&h, "Goat"), 0);
                    assert_eq!(h.player(A).life, m.player(A).life + 1)
                }
                249 => {
                    assert_eq!(mana, [1, 0, 0, 0, 1, 0]);
                    assert_eq!(h.player(A).hand.len(), m.player(A).hand.len() + 1)
                }
                _ => (),
            }
        }
        if i == 236 {
            let act = choose(&m, id, i, 1);
            let life = m.player(A).life;
            submit(&mut m, Zone::Battlefield, act);
            assert_eq!(num(&m, "Goat"), 0);
            assert_eq!(m.player(A).life, life + 1);
            assert_eq!(m.player(A).pool.units().len(), 1)
        }
        if matches!(i, 147 | 176 | 198 | 273) {
            assert_eq!(seen.len(), 2)
        }
        if matches!(
            i,
            22 | 52
                | 81
                | 97
                | 101
                | 103
                | 110
                | 113
                | 138
                | 143
                | 147
                | 156
                | 164
                | 181
                | 204
                | 236
                | 244
                | 249
                | 250
                | 262
                | 273
                | 287
                | 292
        ) {
            return;
        }
    }
    let total = if matches!(
        i,
        27 | 66
            | 68
            | 71
            | 88
            | 107
            | 111
            | 130
            | 135
            | 142
            | 152
            | 169
            | 175
            | 193
            | 203
            | 205
            | 224
            | 279
            | 304
            | 309
            | 319
    ) {
        2
    } else {
        1
    };
    for j in 0..total {
        let mut h = g.clone();
        let (zone, x) = if matches!(
            i,
            21 | 36 | 37 | 46 | 56 | 65 | 79 | 153 | 180 | 182 | 185 | 261 | 286 | 305
        ) || i == 68 && j == 0
        {
            (Zone::Graveyard, at(&h, &h.player(A).graveyard, n))
        } else if i == 295 {
            h = original.clone();
            tap(&mut h, find(&original, ALLY));
            (Zone::Hand, source)
        } else {
            (Zone::Battlefield, id)
        };
        if i == 205 && j == 1 {
            let c = find(&h, ALLY);
            counter(&mut h, c, CounterKind::P1P1, 1)
        }
        if i == 203 && j == 1 {
            let c = find(&h, HOST);
            tap(&mut h, c)
        }
        let old = h.clone();
        let act = choose(&h, x, i, j);
        let amount = if let Action::Activate { choices, .. } = &act {
            choices.x as i32
        } else {
            0
        };
        submit(&mut h, zone, act);
        verify(&mut h, &old, i, j, x, n, amount);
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
    let gone = |t: &str| assert!(!has(g, &g.battlefield, t));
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
    match i {
        0 => {
            bounced(n);
            assert_eq!(energy(g), 2)
        }
        1 | 92 | 120 | 264 | 294 => {
            loot();
            if i == 294 {
                gain(-1)
            }
            if i == 264 {
                assert_eq!(energy(g), 1)
            }
        }
        2 => {
            assert!(x > 0);
            drew(x as usize);
            gain(x);
            assert_eq!(num(g, "Clue"), 0)
        }
        3 => gain(10),
        4 | 155 | 211 | 221 | 243 | 310 => {
            tap(big());
            if i == 211 {
                untap(id)
            }
            if i == 221 {
                assert_eq!(energy(g), 1)
            }
        }
        34 => assert_eq!(g.obj(ally()).damage, 1),
        5 | 9 | 32 | 72 | 99 => {
            gone(ALLY);
            if i == 5 {
                assert_eq!(plus(g, id), 0)
            }
        }
        6 => {
            assert_eq!(plus(g, id), 1);
            assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Bone Saw")
        }
        7 | 116 => {
            let c = if i == 7 { n } else { BIG };
            gone(c);
            assert!(has(g, if i == 7 { &a.exile } else { &op.exile }, c));
            advance(g, i, |h| has(h, &h.battlefield, c));
            if i == 116 {
                assert!(g.obj(find(g, c)).tapped)
            }
        }
        8 => {
            dead();
            bounced("Gigantosaurus")
        }
        10 | 302 => {
            delta(id, 1, 1);
            delta(ally(), 1, 1)
        }
        11 => {
            dead();
            bounced("Storm Crow");
            bounced("Flying Men")
        }
        12 | 70 => delta(big(), -2, -2),
        13 | 194 => {
            delta(big(), -3, -3);
            if i == 194 {
                drew(1);
                dead()
            }
        }
        14 => {
            assert_eq!(plus(g, id), 2);
            assert!(kw(g, id, Trample));
            let mut after = g.clone();
            next(&mut after, i);
            assert_eq!(plus(&after, id), 2);
            assert!(!kw(&after, id, Trample));
        }
        15 => {
            dead();
            gone(LEG)
        }
        16 | 191 => assert!(!g.can_block_when_attacking(big(), ally())),
        17 => {
            assert_eq!(plus(g, id), 0);
            drew(1)
        }
        18 => {
            loss(1);
            assert!(g.obj(id).tapped);
            cast(g, i, "White Knight", vec![]);
            assert!(!g.obj(id).tapped)
        }
        19 => assert!(kw(g, ally(), Indestructible)),
        20 | 77 | 94 | 228 | 266 => {
            assert!(has(g, &op.exile, BIG));
            if i == 77 {
                assert!(has(g, &a.exile, n))
            }
            if i == 94 {
                assert_eq!(plus(g, id), 0)
            }
        }
        21 => {
            gain(1);
            loss(1);
            gone("Candy Trail");
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).card.name == n)
                    .count(),
                2
            )
        }
        23 | 71 | 102 | 309 if i == 23 || i == 102 || j == 1 => {
            let d = if i == 309 { 1 } else { x };
            assert!(d > 0);
            loss(d)
        }
        24 | 98 => {
            delta(id, if i == 24 { 2 } else { 3 }, 0);
            assert!(kw(g, id, Flying))
        }
        25 => {
            dead();
            add("Servo", 1)
        }
        26 | 198 | 202 | 217 | 229 | 245 | 268 | 271 | 272 | 274 | 275 => {
            drew(1);
            if i == 245 {
                assert_eq!(plus(g, id), 1)
            }
        }
        27 if j == 0 => assert_eq!(energy(g), 4),
        27 => {
            loss(2);
            assert_eq!(energy(g), 0)
        }
        28 => {
            gone(BIG);
            assert_eq!(g.obj(find(g, "Leatherback Baloth")).damage, 4)
        }
        29 => {
            gain(1);
            delta(ally(), 1, 0)
        }
        30 | 57 | 59 | 111 | 195 | 309 if j == 0 => assert_eq!(plus(g, id), plus(b, id) + 1),
        31 => {
            add("Spirit", 1);
            assert_eq!(plus(g, id), plus(b, id) - 1)
        }
        33 | 188 => assert!(kw(g, id, Indestructible)),
        35 | 71 | 163 | 267 | 283 | 321 => loss(1),
        36 | 37 | 46 | 65 | 153 | 305 => bounced(n),
        38 | 55 | 122 | 124 | 127 | 171 | 178 | 184 | 214 | 288 | 303 | 318 | 322 => regen(id),
        39 => {
            assert!(g.obj(find(g, "Storm Crow")).tapped);
            assert_eq!(energy(g), 2)
        }
        40 => assert!(has(g, &op.exile, "Bone Saw")),
        41 => assert!(has(g, &g.battlefield, "Gigantosaurus")),
        42 => assert!(kw(g, token(g, "Zombie"), Deathtouch)),
        43 => {
            untap(id);
            delta(id, 1, 0)
        }
        44 | 75 | 227 => gain(1),
        45 => delta(find(b, "Barony Vampire"), 1, 1),
        47 | 308 | 312 => {
            gone("Mana Confluence");
            if i == 308 {
                add("Treasure", 1)
            }
            if i == 312 {
                assert!(g.obj(find(g, "Wastes")).token && g.obj(find(g, "Wastes")).controller == B)
            }
        }
        48 | 134 | 237 | 265 => loss(3),
        49 => assert!(kw(g, find(g, "Affa Protector"), Indestructible)),
        50 | 238 | 285 => {
            let t = match i {
                50 => Target::Object(leg()),
                238 => Target::Object(big()),
                _ => Target::Player(A),
            };
            cast(g, i, "Shock", vec![t]);
            match t {
                Target::Object(o) => assert_eq!(g.obj(o).damage, if i == 238 { 1 } else { 0 }),
                _ => assert_eq!(g.player(A).life, b.player(A).life),
            }
        }
        51 | 320 => {
            let y = pt(b, id).0;
            delta(id, y, y)
        }

        53 | 177 => drew(3),
        54 | 293 | 299 => {
            let count = if i == 54 { 2 } else { 1 };
            assert_eq!(a.library.len() + count, p.library.len());
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| !b.battlefield.contains(&x) && g.obj(x).tapped)
                    .count(),
                count
            )
        }
        56 | 79 | 261 | 286 => {
            let y = *g
                .battlefield
                .iter()
                .find(|&&c| !b.battlefield.contains(&c) && g.obj(c).card.name == n)
                .expect(n);
            assert_eq!(g.obj(y).tapped, i != 56);
            if i == 79 {
                add("Spirit", 1)
            }
        }
        58 => delta(id, 2, 0),
        60 => {
            gone(n);
            gone(BIG);
            assert_eq!(a.library.len(), p.library.len() + 1);
            assert_eq!(op.library.len(), o.library.len() + 1)
        }
        61 | 88 | 105 | 125 | 165 | 199 | 206 | 215 | 226 | 252 if j == 0 => drew(1),
        62 => delta(id, 3, 0),
        63 => assert!(kw(g, id, Shroud)),
        64 => {
            gone(BIG);
            add("Spirit", 1);
            assert_eq!(g.obj(token(g, "Spirit")).controller, B)
        }
        66 => delta(id, 1 + j as i32, 1 + j as i32),
        67 | 121 => bounced(n),
        68 if j == 0 => bounced(n),
        68 | 269 | 304 if i != 304 || j == 1 => {
            assert!(g.card_view(id).power.is_some());
            assert!(g.battlefield.iter().any(|&x| g.obj(x).controller == A
                && x != id
                && g.obj(x).tapped
                && g.card_view(x).power.is_some()))
        }
        69 | 107 | 298 if i != 107 || j == 1 => gone(BIG),
        73 | 133 | 167 => {
            find(g, "Storm Crow");
        }
        74 => untap(find(b, "Azorius Guildgate")),
        76 => delta(id, 2, 2),
        78 => {
            untap(id);
            gone(BIG)
        }
        80 => {
            gone(SMALL);
            drew(1)
        }
        82 | 270 => assert!(kw(g, ally(), Lifelink)),
        83 => {
            tap(leg());
            untap(id)
        }
        84 => {
            dead();
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).controller == A && g.obj(c).card.name == "Bone Saw"))
        }
        85 | 119 | 241 | 317 => gone("Bone Saw"),
        86 | 130 | 319 if j == 0 || i == 319 => {
            assert_eq!(a.hand.len(), p.hand.len() + 1);
            assert_eq!(a.library.len() + 1, p.library.len())
        }
        87 => {
            delta(id, 2, 0);
            tap(id);
            assert!(kw(g, id, Indestructible))
        }
        88 => assert_eq!(pt(g, token(g, "Eldrazi")), (10, 10)),
        89 | 145 | 210 | 255 | 323 => loss(2),
        90 => {
            let z = token(g, "Detective");
            delta(z, 2, 0);
            assert!(kw(g, z, Vigilance))
        }
        91 => {
            assert!(has(g, &a.graveyard, "Glorious Anthem"));
            loss(2);
            drew(1)
        }
        93 => assert!(has(g, &op.hand, LEG)),
        95 => {
            gain(3);
            loss(0)
        }
        149 | 278 => gain(3),
        96 => assert!(has(g, &op.hand, BIG)),
        100 => delta(big(), -1, -1),
        104 | 189 => damage(1),
        106 => {
            drew(1);
            assert_eq!(plus(g, id), 0)
        }
        107 | 135 if j == 0 => assert_eq!(charge(g, id), charge(b, id) + 1),
        108 => untap(find(b, "Llanowar Elves")),
        109 => {
            drew(1);
            gain(-1)
        }
        111 => {
            assert_eq!(plus(g, ally()), 1);
            assert_eq!(plus(g, find(g, ART)), 1)
        }
        112 | 296 | 324 => assert_eq!(op.hand.len() + 1, o.hand.len()),
        114 => {
            assert_eq!(plus(g, id), 1);
            assert_eq!(plus(g, ally()), 1)
        }
        115 => {
            assert_eq!(plus(g, id), 1);
            assert!(kw(g, id, Vigilance))
        }
        117 => delta(host(), 1, 1),
        118 => {
            assert!(x > 0);
            loss(x)
        }
        123 => {
            assert!(x > 0);
            damage(x);
            assert_eq!(op.hand.len(), o.hand.len() + x as usize)
        }
        126 => assert!(g
            .card_view(ally())
            .keywords
            .iter()
            .any(|k| matches!(k, ProtectionFrom(..) | Protection(_)))),
        128 => delta(leg(), 1, 1),
        129 => assert!(kw(g, ally(), Indestructible) && kw(g, ally(), Lifelink)),
        130 => gone(BIG),
        131 | 168 => gain(2),
        132 => {
            let d = plus(b, ally()) - plus(g, ally());
            assert!(d > 0);
            assert_eq!(pt(g, token(g, "Ooze")), (d, d))
        }
        135 => {
            drew(1);
            assert_eq!(op.hand.len(), o.hand.len() + 1)
        }
        136 => {
            assert!(x > 0);
            damage(x)
        }
        137 => {
            let d = (a.exile.len() - p.exile.len()) as i32;
            assert!(d > 0);
            if d >= 4 {
                gone(BIG)
            } else {
                delta(big(), -d, -d)
            }
        }
        139 => untap(leg()),
        140 => {
            bounced(n);
            assert_eq!(a.hand.len(), p.hand.len() + 4)
        }
        141 => {
            delta(id, 1, 1);
            loss(1)
        }
        142 => mill(if j == 0 { 1 } else { 12 }),
        144 => delta(id, 1, 1),
        146 | 159 => {
            let d = pt(b, id).0;
            delta(ally(), d, if i == 146 { d } else { 0 })
        }
        148 => {
            find(g, "Jace, Memory Adept");
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, "Jace, Memory Adept"))
        }
        150 => delta(big(), -2, -2),
        151 => assert!(kw(g, id, Trample)),
        152 if j == 0 => loot(),
        152 => bounced("Shock"),
        154 | 300 => {
            assert!(kw(g, id, Indestructible));
            tap(id)
        }
        157 => {
            gone(BIG);
            bounced("Ageless Guardian")
        }
        158 => {
            delta(id, 1, 0);
            main(g, B, i);
            assert!(has(g, &g.player(A).graveyard, n))
        }
        160 => assert_eq!(a.exile.len(), 3),
        161 => {
            find(g, "Amrou Seekers");
        }
        162 => {
            loss(2);
            assert_eq!(a.exile.len(), 1)
        }
        166 => bounced(ALLY),
        169 if j == 0 => assert!(kw(g, ally(), Landwalk("Swamp".into()))),
        169 => regen(id),
        170 | 200 => untap(find(g, "Snow-Covered Forest")),
        172 => {
            tap(big());
            gain(-1)
        }
        173 => bounced(SMALL),
        174 => {
            gone(ALLY);
            assert!(has(g, &a.library, ALLY))
        }
        175 if j == 0 => delta(big(), -1, -1),
        175 => loss(1),
        176 => {
            let z = find(g, "Bellows Lizard");
            delta(z, 1, 0);
            assert!(kw(g, z, Haste))
        }
        179 => assert!(kw(g, id, Flying)),
        180 => {
            assert_eq!(a.library.len() + 4, p.library.len());
            assert_eq!(a.graveyard.len(), p.graveyard.len() + 3)
        }
        182 | 185 => {
            assert_eq!(plus(g, ally()), if i == 185 { 4 } else { 1 });
            assert!(has(g, &a.exile, n))
        }
        183 => assert_eq!(plus(g, find(g, "Ornithopter")), 1),
        186 => bounced(ALLY),
        187 | 209 => {
            let y = *g
                .battlefield
                .iter()
                .find(|&&c| !b.battlefield.contains(&c) && g.obj(c).card.name == "Bone Saw")
                .unwrap();
            if i == 209 {
                assert_eq!(g.obj(y).counters.values().sum::<i32>(), 1)
            }
        }
        190 => {
            assert!(x > 0);
            mill(x as usize)
        }
        192 => add("Saproling", 1),
        193 => delta(id, 1, 1),
        196 => delta(id, 2, 2),
        197 => delta(ally(), 0, 1),
        201 => drew(2),
        203 => {
            if j == 0 {
                tap(host())
            } else {
                untap(host())
            }
        }
        205 if j == 0 => assert_eq!(plus(g, ally()), 1),
        205 => drew(1),
        207 => assert!(kw(g, leg(), FirstStrike)),
        208 => assert!(kw(g, leg(), Fear)),
        212 => delta(ally(), 1, 0),
        213 | 263 => {
            assert_eq!(plus(g, id), 2);
            assert!(kw(g, id, if i == 213 { Flying } else { Trample }))
        }
        216 => gone("Storm Crow"),
        218 => {
            loss(1);
            gain(1)
        }
        219 => delta(id, 1, 1),
        220 => {
            bounced(n);
            bounced(HOST)
        }
        222 => assert!(kw(g, ally(), Trample)),
        223 => {
            assert_eq!(a.hand.len(), p.hand.len() + 2);
            delta(id, 2, 2)
        }
        224 if j == 0 => assert!(kw(g, ally(), Flying)),
        224 | 297 => {
            let z = if i == 224 { ally() } else { id };
            if i != 297 {
                attack(g, i, z)
            }
            main(g, B, i);
            assert_eq!(g.player(B).life, b.player(B).life)
        }
        225 | 239 => regen(host()),
        230 => {
            damage(2);
            assert!(g.obj(token(g, "Planet")).tapped)
        }
        231 => {
            assert_eq!(a.hand.len(), p.hand.len() + 2);
            assert_eq!(a.library.len() + 4, p.library.len())
        }
        232 => {
            assert_eq!(plus(g, id), 3);
            assert_eq!(plus(g, ally()), 1)
        }
        233 => {
            assert_eq!(plus(g, id), 3);
            damage(1)
        }
        234 => {
            damage(1);
            add("Splinter", 1)
        }
        235 => drew(1),
        240 => {
            assert_eq!(plus(g, id), 1);
            assert_eq!(pt(g, token(g, "Elephant")), (3, 3))
        }
        242 => {
            bounced(n);
            bounced("Bone Saw")
        }
        246 => {
            add("Officer", 2);
            assert!(g.obj(token(g, "Planet")).tapped)
        }
        247 => add("Pincher", 1),
        248 | 282 => assert_eq!(g.obj(a.library[0]).card.name, "Storm Crow"),
        251 => tap(find(g, SMALL)),
        253 => assert_eq!(op.exile.len(), 5),
        254 => {
            assert_eq!(a.hand.len(), p.hand.len() + 1);
            assert_eq!(a.library.len() + 1, p.library.len())
        }
        256 => delta(leg(), 2, 2),
        257 => {
            assert_eq!(plus(g, id), 1);
            assert!(kw(g, id, Indestructible))
        }
        258 => assert_eq!(g.obj(find(g, "Ageless Guardian")).damage, 1),
        259 => {
            drew(1);
            assert_eq!(num(g, "Clue"), 0)
        }
        260 => {
            dead();
            gone("Glorious Anthem")
        }
        276 => assert_eq!(plus(g, id), 4),
        277 => damage(2),
        279 if j == 0 => delta(big(), -2, -2),
        279 => assert_eq!(g.obj(id).attached_to, Some(ally())),
        280 => assert!(kw(g, find(g, "Bog Rats"), Deathtouch)),
        281 => tap(find(g, "Bone Saw")),
        284 => regen(host()),
        289 => {
            delta(ally(), 2, 2);
            delta(find(g, ART), 2, 2)
        }
        290 => assert!(kw(g, id, Indestructible)),
        291 | 307 => {
            assert_eq!(plus(g, id), 1);
            assert!(kw(g, id, Menace))
        }
        295 => {
            bounced(ALLY);
            assert!(g.obj(find(g, n)).tapped)
        }
        301 => {
            mill(3);
            drew(1)
        }
        304 => delta(id, 1, 0),
        306 | 311 => delta(ally(), 1, 1),
        313 => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&x| g.obj(x).tapped && !b.obj(x).tapped && g.card_view(x).power.is_some())
                .count(),
            3
        ),
        314 => {
            assert_eq!(energy(g), 0);
            add("Thopter", 1)
        }
        315 => {
            assert_eq!(g.obj(id).controller, B);
            assert_eq!(a.pool.counts(), [0, 0, 4, 0, 0, 0])
        }
        316 => assert!(kw(g, leg(), Lifelink)),
        _ => panic!("missing {i} {j}"),
    }
}
