//! Trigger scenarios. Only the initial position is arranged. Turn transitions,
//! combat, triggered abilities, costs and zone changes are produced by SA.
use crate::practice;
use mtg_engine::{card::Keyword, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const CROW: &str = "Storm Crow";
const BEAR: &str = "Runeclaw Bear";
const WIZ: &str = "Fugitive Wizard";
const BIG: &str = "Rumbling Baloth";

fn find(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).card.name == name)
        .expect(name)
}
fn count(g: &Game, zone: &[ObjectId], title: &str) -> usize {
    zone.iter()
        .filter(|&&i| g.obj(i).card.name == title)
        .count()
}
fn stats(g: &Game, i: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&i));
    let v = g.card_view(i);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn counters(g: &Game, id: ObjectId, n: i32) {
    assert_eq!(
        g.obj(id).counters.get(&mtg_engine::card::CounterKind::P1P1),
        Some(&n)
    );
}
fn token(g: &Game, kind: &str, pt: Option<(i32, i32)>) -> ObjectId {
    let objects = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| {
            g.obj(i).controller == A
                && g.obj(i).token
                && g.characteristics(i).types.has_subtype(kind)
        })
        .collect::<Vec<_>>();
    assert_eq!(objects.len(), 1, "missing {kind}");
    let id = objects[0];
    if let Some(expected) = pt {
        assert_eq!(stats(g, id), expected);
    }
    id
}
fn submit(g: &mut Game, p: PlayerId, a: Action) {
    assert_eq!(g.pending().player(), Some(p));
    g.submit(p, a).unwrap();
}
fn ready(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
struct Run {
    seq: u64,
    source: ObjectId,
    arranged: Vec<usize>,
    revealed: Vec<ObjectId>,
}
impl Run {
    fn idle(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let action = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } => Action::DeclareAttackers { attackers: vec![] },
            Decision::DeclareBlockers { .. } => Action::DeclareBlockers { blocks: vec![] },
            Decision::Arrange { cards, .. } => {
                self.arranged.push(cards.len());
                practice::bot(g, p)
            }
            Decision::PickTargets { options, .. } if p == A => {
                // Some scenarios need a specific legal choice to isolate the effect.
                // Check the bot's own decision as well before choosing that target.
                let ai = practice::bot(g, p);
                g.check_action(p, &ai).unwrap();
                let obj = |n| Target::Object(find(g, n));
                let targets = match self.seq {
                    2010 | 2026 | 2209 | 2217 | 2227 | 2248 | 2276 => vec![obj("Simic Initiate")],
                    2120 | 2165 | 2250 | 2449 => vec![Target::Player(B)],
                    2129 | 2159 | 2183 | 2185 | 2198 | 2252 | 2255 | 2263 => vec![obj(BEAR)],
                    2141 | 2273 => vec![Target::Object(self.source), obj(CROW)],
                    2173 => vec![Target::Object(
                        *g.battlefield
                            .iter()
                            .find(|&&i| g.obj(i).tapped && g.obj(i).controller == A)
                            .unwrap(),
                    )],
                    2172 | 2184 | 2190 => vec![obj(CROW)],
                    2191 | 2193 | 2204 | 2257 | 2258 => vec![Target::Object(self.source)],
                    2200 => vec![obj(BIG)],
                    _ => return submit(g, p, ai),
                };
                assert!(
                    targets.iter().all(|t| options.contains(t)),
                    "{targets:?} {options:?}"
                );
                Action::PickTargets { targets }
            }
            _ => practice::bot(g, p),
        };
        if self.seq == 2250 {
            for event in g.submit(p, action).unwrap() {
                if let mtg_engine::Event::LookedAtHand {
                    viewer,
                    player,
                    cards,
                } = event
                {
                    assert_eq!(viewer, A);
                    assert_eq!(player, B);
                    self.revealed.extend(cards);
                }
            }
        } else {
            submit(g, p, action);
        }
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..180 {
            if done(g) {
                return;
            }
            self.idle(g);
        }
        panic!("{} stalled {:?} {:?}", self.seq, g.step, g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn main(&mut self, g: &mut Game, p: PlayerId) {
        self.until(g, |g| g.active == p && g.step == Step::Main1 && ready(g))
    }
    fn next(&mut self, g: &mut Game) {
        self.main(g, B);
        self.main(g, A)
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, units: &[ObjectId]) {
        self.until(g, |g| {
            g.active == p
                && matches!(g.pending(), Decision::DeclareAttackers { .. })
                && units.iter().all(|i| g.attack_candidates().contains(i))
        });
        let target = Target::Player(if p == A { B } else { A });
        submit(
            g,
            p,
            Action::DeclareAttackers {
                attackers: units.iter().map(|&i| (i, target)).collect(),
            },
        );
        self.settle(g);
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, n: &str, target: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, g.pending().player().unwrap(), Action::Pass)
        }
        let card = *g
            .player(p)
            .hand
            .iter()
            .find(|&&i| g.obj(i).card.name == n)
            .expect(n);
        submit(g, p, Action::cast(card, target.into_iter().collect()));
        self.settle(g);
    }
    fn shock(&mut self, g: &mut Game, id: ObjectId) {
        self.cast(g, B, "Shock", Some(Target::Object(id)))
    }
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if row["seq"] == 2261 {
        submit(g, A, Action::Pass);
        let card = g.player(B).hand[0];
        submit(g, B, Action::cast(card, vec![Target::Player(A)]));
        submit(g, B, Action::Pass);
    }
}
pub(super) fn check(mut g: Game, row: &Value) {
    let s = row["seq"].as_u64().unwrap();
    let name = row["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    assert_eq!(g.obj(src).card.name, name);
    prepare(&mut g, row);
    let cast = practice::bot(&g, A);
    assert!(
        matches!(&cast,Action::Cast{card,..} if *card==src),
        "{cast:?}"
    );
    submit(&mut g, A, cast);
    let mut run = Run {
        seq: s,
        source: src,
        arranged: vec![],
        revealed: vec![],
    };
    run.settle(&mut g);
    let id = find(&g, name);
    run.source = id;
    let spell = g.obj(id).moved_from.expect("stack source");
    assert_eq!(g.obj(spell).moved_from, Some(src));
    assert_eq!(g.obj(id).controller, A);
    match s {
        2000 | 2001 => {
            assert_eq!(count(&g, &g.player(B).exile, BEAR), 1);
            run.cast(&mut g, B, "Disenchant", Some(Target::Object(id)));
            assert_eq!(g.obj(find(&g, BEAR)).controller, B);
            assert!(g.player(B).exile.is_empty());
        }
        2002 => {
            assert!(g.attack_candidates().contains(&id));
            for n in [CROW, BEAR] {
                assert!(g.obj(find(&g, n)).tapped)
            }
            assert!(!g.obj(id).tapped);
        }
        2040 | 2216 => {
            assert_eq!(g.obj(find(&g, BEAR)).damage, 1);
            assert_eq!(g.obj(find(&g, CROW)).damage, i32::from(s == 2216));
            assert_eq!(g.player(B).life, if s == 2040 { 29 } else { 30 });
            assert_eq!(g.obj(id).damage, 0);
        }
        2130 | 2187 => {
            if s == 2187 {
                run.next(&mut g);
            }
            let bear = find(&g, BEAR);
            run.main(&mut g, B);
            assert!(!g.attack_candidates().contains(&bear));
            run.main(&mut g, A);
            if s == 2130 {
                run.main(&mut g, B);
                assert!(g.attack_candidates().contains(&bear));
            }
        }
        2165 => {
            assert!(g.player(B).graveyard.is_empty());
            assert_eq!(g.player(B).exile.len(), 2);
        }
        2261 => {
            assert_eq!(g.player(A).life, 30);
            assert_eq!(count(&g, &g.player(B).graveyard, "Shock"), 1);
        }
        2019 | 2044 | 2057 | 2087 | 2098 | 2107 | 2119 | 2120 | 2162 | 2181 | 2200 | 2213
        | 2224 | 2225 | 2229 | 2234 | 2260 | 2263 | 2337 | 2350 => {
            if s == 2263 {
                let bear = find(&g, BEAR);
                run.attack(&mut g, B, &[bear]);
                assert!(g.obj(bear).tapped);
                run.main(&mut g, A);
            } else {
                run.next(&mut g);
            }
            let a = g.player(A);
            match s {
                2019 => assert_eq!((a.hand.len(), a.library.len()), (2, 18)),
                2044 | 2087 => {
                    assert_eq!(count(&g, &a.hand, name), 1);
                    assert!(!g.battlefield.contains(&id));
                }
                2057 => {
                    assert!(a
                        .pool
                        .units()
                        .iter()
                        .all(|unit| unit.source == Some(id) && unit.restrict.is_some()));
                    assert_eq!(a.pool.counts(), [0, 1, 0, 1, 0, 0]);
                }
                2098 => assert!(run.arranged.contains(&3)),
                2107 => {
                    assert_eq!(a.library.len(), 18);
                    assert!(!g.obj(find(&g, "Island")).tapped);
                }
                2119 | 2260 => {
                    let x = g.obj(find(&g, WIZ));
                    assert_eq!(x.controller, A);
                    assert_eq!(x.owner, if s == 2119 { B } else { A });
                }
                2120 => assert_eq!(g.player(B).life, 29),
                2162 => {
                    assert!(a.graveyard.is_empty());
                    assert!(g.obj(find(&g, "Island")).tapped);
                }
                2181 => assert_eq!(stats(&g, find(&g, BEAR)), (0, 1)),
                2200 => assert_eq!(g.obj(find(&g, BIG)).damage, 3),
                2213 => {
                    assert_eq!(count(&g, &a.graveyard, CROW), 1);
                    assert!(g.battlefield.contains(&id));
                }
                2224 | 2225 | 2229 => assert_eq!(count(&g, &a.graveyard, name), 1),
                2234 => assert_eq!(count(&g, &a.hand, name), 1),
                2263 => {
                    let bear = find(&g, BEAR);
                    assert_eq!(g.obj(bear).controller, A);
                    assert!(!g.obj(bear).tapped);
                    assert!(g.attack_candidates().contains(&bear));
                    assert!(g.card_view(bear).keywords.contains(&Keyword::Haste));
                    run.main(&mut g, B);
                    assert_eq!(g.obj(bear).controller, B);
                }
                2337 => assert_eq!((a.life, g.player(B).life), (31, 29)),
                2350 => assert_eq!(
                    (a.hand.len(), a.library.len(), a.graveyard.len()),
                    (1, 18, 1)
                ),
                _ => unreachable!(),
            }
        }
        2020 | 2022 | 2060 | 2082 | 2093 => {
            let bear = find(&g, BEAR);
            run.attack(&mut g, B, &[bear]);
            if s == 2022 {
                token(&g, "Clue", None);
                return;
            }
            run.until(&mut g, |x| {
                matches!(x.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                &mut g,
                A,
                Action::DeclareBlockers {
                    blocks: vec![(id, bear)],
                },
            );
            run.settle(&mut g);
            if s == 2082 {
                assert_eq!(stats(&g, id), (3, 2));
                assert!(g.card_view(id).keywords.contains(&Keyword::FirstStrike));
                run.until(&mut g, |x| x.step == Step::Main2);
                assert!(!g.battlefield.contains(&bear));
                assert!(g.battlefield.contains(&id));
                assert_eq!(g.obj(id).damage, 0);
            } else if s == 2093 {
                assert_eq!(count(&g, &g.player(A).hand, name), 1);
            } else {
                run.main(&mut g, A);
                run.main(&mut g, B);
                assert!(g.obj(bear).tapped);
                run.main(&mut g, A);
                run.main(&mut g, B);
                assert!(!g.obj(bear).tapped);
            }
        }
        2023 | 2050 | 2074 | 2078 | 2099 | 2173 | 2222 | 2237 | 2275 => {
            if s == 2078 {
                submit(&mut g, A, Action::Pass);
                let hit = g.player(B).hand[0];
                submit(&mut g, B, Action::cast(hit, vec![Target::Object(id)]));
                run.until(&mut g, |g| {
                    g.stack.len() == 1 && matches!(g.pending(), Decision::Priority { .. })
                });
                assert_eq!(stats(&g, id), (2, 2));
                run.settle(&mut g);
            } else {
                run.shock(&mut g, id);
            }
            let a = g.player(A);
            match s {
                2023 => {
                    assert_eq!(stats(&g, find(&g, CROW)), (2, 3));
                    counters(&g, find(&g, CROW), 1);
                    assert!(g.obj(id).counters.is_empty());
                }
                2050 => assert_eq!(count(&g, &g.player(B).graveyard, "Mountain"), 1),
                2074 => {
                    assert_eq!(a.library.len(), 19);
                    assert_eq!(count(&g, &a.graveyard, WIZ), 1);
                    token(&g, "Soldier", Some((1, 1)));
                }
                2078 | 2222 => assert_eq!(count(&g, &a.graveyard, name), 1),
                2099 => {
                    assert_eq!(a.library.len(), 19);
                    assert!(g.obj(find(&g, "Island")).tapped);
                }
                2173 => assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).controller == A && !g.obj(i).tapped && i != id)
                        .count(),
                    1
                ),
                2237 => {
                    assert!(!g.battlefield.contains(&id));
                    token(&g, "Clue", None);
                }
                2275 => {
                    assert_eq!(a.hand.len(), 1);
                    run.next(&mut g);
                    run.cast(&mut g, A, "Shock", Some(Target::Player(B)));
                    assert_eq!(stats(&g, id), (6, 8));
                }
                _ => unreachable!(),
            }
        }
        2030 | 2039 | 2053 | 2095 | 2191 | 2218 | 2220 | 2335 => {
            if s == 2335 {
                run.attack(&mut g, A, &[id]);
                assert!(g.obj(id).tapped);
            }
            let victim = find(&g, CROW);
            let before = if s == 2095 { (0, 0) } else { stats(&g, id) };
            run.shock(&mut g, victim);
            assert_eq!(count(&g, &g.player(A).graveyard, CROW), 1);
            run.main(&mut g, B);
            if s == 2053 || s == 2095 {
                assert_eq!(g.player(A).hand.len(), 1);
            } else {
                let bonus = if s == 2191 { 2 } else { 1 };
                assert_eq!(stats(&g, id), (before.0 + bonus, before.1 + bonus));
                counters(&g, id, bonus);
                if s == 2335 {
                    assert!(!g.obj(id).tapped);
                }
            }
        }
        2033 | 2058 | 2066 | 2067 | 2223 | 2257 | 2352 => {
            let crow = find(&g, CROW);
            let mut units = vec![crow];
            if !matches!(s, 2058 | 2257) {
                units.push(find(&g, BIG));
            }
            run.attack(&mut g, A, &units);
            if s == 2058 {
                token(&g, "Clue", None);
                return;
            }
            if s == 2257 {
                assert_eq!(stats(&g, id), (4, 4));
                return;
            }
            run.main(&mut g, B);
            match s {
                2033 => assert_eq!(g.player(B).life, 23),
                2066 => assert_eq!(g.player(A).life, 32),
                2067 => assert_eq!(stats(&g, id), (3, 4)),
                2223 => {
                    assert_eq!(stats(&g, crow), (2, 3));
                    assert_eq!(stats(&g, units[1]), (5, 5));
                }
                2352 => {
                    assert_eq!(count(&g, &g.player(A).graveyard, "Primeval Titan"), 1);
                    assert_eq!(g.player(A).hand.len(), 2);
                }
                _ => unreachable!(),
            }
        }
        2141 | 2172 | 2180 | 2184 | 2259 | 2273 => {
            run.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            let c = find(&g, CROW);
            let expected = match s {
                2141 => (2, 3),
                2172 => (3, 2),
                2180 => (3, 4),
                2184 => (2, 1),
                2259 | 2273 => (2, 2),
                _ => unreachable!(),
            };
            assert_eq!(stats(&g, c), expected);
            if s == 2141 {
                assert_eq!(stats(&g, id), (2, 3));
                counters(&g, c, 1);
                counters(&g, id, 1);
            }
            if s == 2273 {
                assert_eq!(stats(&g, id), (2, 3));
            }
        }
        _ => extra(&mut g, &mut run, id),
    }
}
fn extra(g: &mut Game, r: &mut Run, id: ObjectId) {
    let s = r.seq;
    match s {
        2064 | 2080 | 2083 | 2094 | 2096 | 2097 | 2105 | 2109 | 2115 | 2159 | 2175 | 2182
        | 2190 | 2204 | 2207 | 2211 | 2212 | 2236 | 2244 | 2246 | 2252 | 2262 | 2264 | 2267
        | 2271 | 2274 | 2336 => {
            let mut units = vec![id];
            if s == 2190 {
                units.push(find(g, CROW))
            }
            r.attack(g, A, &units);
            let a = g.player(A);
            let b = g.player(B);
            match s {
                2115 => {
                    assert_eq!(stats(g, find(g, CROW)), (3, 4));
                    return;
                }
                2159 => {
                    denied(g, r, id);
                    return;
                }
                2182 => {
                    assert_eq!(stats(g, find(g, CROW)), (2, 3));
                    return;
                }
                2190 => {
                    assert!(!g.obj(find(g, CROW)).tapped);
                    return;
                }
                2252 => {
                    assert_eq!(stats(g, find(g, BEAR)), (1, 2));
                    return;
                }
                2336 => {
                    assert_eq!(a.life, 31);
                    assert!(r.arranged.contains(&1));
                    return;
                }
                _ => (),
            }
            let hand = a.hand.len();
            let deck = a.library.len();
            let opp = b.hand.len();
            r.until(g, |g| g.step == Step::Main2 && ready(g));
            assert!(g.player(B).life < 30);
            let a = g.player(A);
            let b = g.player(B);
            match s {
                2064 | 2109 | 2212 => {
                    let n = if s == 2212 { 2 } else { 1 };
                    assert_eq!(a.hand.len(), hand + n);
                    assert_eq!(a.library.len(), deck - n);
                }
                2080 | 2175 | 2204 | 2236 => {
                    r.next(g);
                    match s {
                        2080 => assert_eq!(g.player(A).life, 32),
                        2175 => assert_eq!(stats(g, find(g, BEAR)), (-1, 2)),
                        2204 => assert!(g.card_view(id).keywords.contains(&Keyword::Intimidate)),
                        _ => assert_eq!(g.player(A).hand.len(), hand + 2),
                    }
                }
                2083 => assert_eq!(a.graveyard.len(), 1),
                2094 | 2207 => {
                    assert_eq!(b.hand.len(), opp - 1);
                    assert_eq!(b.graveyard.len(), 1);
                }
                2096 => {
                    assert_eq!(a.hand.len(), hand - 1);
                    find(g, "Goblin Piker");
                }
                2097 => {
                    assert_eq!(count(g, &a.hand, "Forest"), 2);
                    assert_eq!(a.library.len(), deck - 1);
                }
                2105 | 2271 => {
                    assert!(g.obj(find(g, "Island")).tapped);
                    assert_eq!(a.library.len(), deck - 1);
                }
                2211 => {
                    assert_eq!(a.life, 32);
                    r.main(g, B);
                    assert_eq!(g.player(B).graveyard.len(), 2);
                }
                2244 => {
                    find(g, "Bone Saw");
                    assert!(a.graveyard.is_empty());
                }
                2246 => {
                    assert_eq!(stats(g, id), (7, 7));
                    counters(g, id, 1);
                }
                2262 | 2274 => {
                    assert!(a.graveyard.is_empty());
                    assert_eq!(a.hand.len(), hand + 1);
                }
                2264 => {
                    assert_eq!(stats(g, id), (4, 5));
                    assert_eq!(stats(g, find(g, CROW)), (2, 3));
                    assert_eq!(a.life, 33);
                }
                2267 => {
                    assert_eq!(count(g, &a.hand, "Mountain"), 1);
                    assert_eq!(g.battlefield.len(), 1);
                }
                _ => unreachable!(),
            }
        }
        2049 | 2089 | 2104 | 2068 | 2214 | 2449 => {
            if matches!(s, 2068 | 2214 | 2449) {
                r.next(g);
            }
            r.main(g, B);
            r.cast(
                g,
                B,
                if matches!(s, 2068 | 2214 | 2449) {
                    "Ravenous Rats"
                } else {
                    WIZ
                },
                None,
            );
            match s {
                2049 => {
                    token(g, "Clue", None);
                }
                2089 => assert_eq!(g.player(B).pool.counts(), [0, 0, 0, 0, 1, 0]),
                2104 => {
                    token(g, "Snake", Some((1, 1)));
                }
                2068 => assert_eq!(stats(g, id), (4, 3)),
                2214 => assert_eq!(stats(g, id), (2, 2)),
                2449 => assert_eq!((g.player(A).life, g.player(B).life), (31, 29)),
                _ => unreachable!(),
            }
        }
        2208 => {
            r.shock(g, id);
            let spider = token(g, "Spider", Some((1, 2)));
            assert!(g.card_view(spider).keywords.contains(&Keyword::Reach));
        }
        2240 => {
            r.main(g, B);
            assert_eq!(count(g, &g.player(A).graveyard, "Island"), 1);
            assert_eq!(g.player(A).library.len(), 19);
        }
        2010 | 2026 | 2209 | 2217 | 2227 | 2248 | 2276 => {
            r.next(g);
            r.cast(g, A, "Simic Initiate", None);
            let seed = find(g, "Simic Initiate");
            assert_eq!(stats(g, seed), (1, 1));
            match s {
                2209 | 2227 | 2248 => {
                    r.attack(g, A, &[id]);
                    r.until(g, |g| g.step == Step::Main2 && ready(g));
                }
                2217 => r.shock(g, id),
                2276 => r.main(g, B),
                _ => {
                    r.next(g);
                    r.cast(g, A, "Shock", Some(Target::Player(B)));
                }
            }
            assert_eq!(stats(g, seed), (2, 2));
            counters(g, seed, 2);
        }
        2250 => {
            assert_eq!(r.revealed.len(), 1);
            assert_eq!(r.revealed, g.player(B).hand);
        }
        _ => cast_event(g, r, id),
    }
}
fn denied(g: &mut Game, r: &mut Run, id: ObjectId) {
    let bear = find(g, BEAR);
    if r.seq != 2159 {
        r.attack(g, A, &[id]);
    }
    assert!(g.card_view(bear).keywords.contains(&Keyword::CantBlock));
    r.until(g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    assert!(
        g.submit(
            B,
            Action::DeclareBlockers {
                blocks: vec![(bear, id)]
            }
        )
        .is_err(),
        "allowed {:?} {:?}",
        g.card_view(bear).keywords,
        g.obj(bear).tapped
    );
    submit(
        g,
        B,
        Action::DeclareBlockers {
            blocks: vec![(find(g, WIZ), id)],
        },
    );
    r.main(g, B);
    assert!(!g.card_view(bear).keywords.contains(&Keyword::CantBlock));
}
fn cast_event(g: &mut Game, r: &mut Run, id: ObjectId) {
    let s = r.seq;
    r.next(g);
    let player = Some(Target::Player(B));
    let self_target = Some(Target::Object(id));
    match s {
        2037 | 2081 | 2228 => {
            let card = g.player(A).hand[0];
            let mut a = Action::cast(card, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.kicked = true;
            }
            submit(g, A, a);
            r.settle(g);
            assert_eq!(stats(g, find(g, "Ardent Soldier")), (2, 3));
            match s {
                2037 => {
                    assert_eq!(stats(g, id), (3, 3));
                    assert!(g.card_view(id).keywords.contains(&Keyword::Menace));
                }
                2081 => assert_eq!(stats(g, id), (5, 5)),
                _ => assert!(r.arranged.contains(&2)),
            }
        }
        2047 | 2256 => {
            r.cast(g, A, "Divination", None);
            if s == 2047 {
                assert_eq!(g.player(A).hand.len(), 1);
                assert_eq!(count(g, &g.battlefield, "Island"), 2);
                let new_land = *g
                    .battlefield
                    .iter()
                    .find(|&&i| g.obj(i).card.name == "Island" && g.obj(i).moved_from.is_some())
                    .unwrap();
                assert!(g.obj(new_land).tapped);
            } else {
                assert_eq!(count(g, &g.player(B).graveyard, BEAR), 1);
            }
        }
        2063 | 2072 | 2185 | 2186 | 2205 | 2231 | 2348 => {
            r.cast(g, A, "Reach Through Mists", None);
            match s {
                2063 => {
                    assert_eq!(g.obj(id).damage, 2);
                    assert_eq!(g.obj(find(g, BIG)).damage, 2);
                    assert_eq!(g.obj(find(g, CROW)).damage, 0);
                }
                2072 => {
                    let c = find(g, CROW);
                    assert_eq!(stats(g, c), (2, 3));
                    assert!(g.card_view(c).keywords.contains(&Keyword::Trample));
                }
                2185 => denied(g, r, id),
                2186 => assert_eq!(g.player(B).exile.len(), 1),
                2205 => assert_eq!(count(g, &g.player(B).graveyard, "Command Tower"), 1),
                2231 => {
                    assert!(g
                        .card_view(id)
                        .keywords
                        .contains(&Keyword::Landwalk("Forest".into())));
                }
                2348 => {
                    assert!(!g.battlefield.contains(&id));
                    assert_eq!(g.player(A).hand.len(), 2);
                }
                _ => unreachable!(),
            }
        }
        2129 | 2138 | 2193 | 2206 | 2269 | 2332 | 2498 => {
            r.cast(g, A, "Giant Growth", self_target);
            match s {
                2129 => denied(g, r, id),
                2138 => {
                    find(g, WIZ);
                    assert!(g
                        .player(A)
                        .graveyard
                        .iter()
                        .all(|&i| g.obj(i).card.name != WIZ));
                }
                2193 => assert_eq!(stats(g, id), (5, 5)),
                2206 => assert_eq!(count(g, &g.player(B).hand, "Hissing Miasma"), 1),
                2269 => {
                    assert_eq!(stats(g, id), (5, 7));
                    assert_eq!(stats(g, find(g, CROW)), (2, 3));
                }
                2332 => {
                    assert!(g.card_view(id).keywords.contains(&Keyword::Flying));
                    assert!(r.arranged.contains(&1));
                }
                2498 => {
                    let bear = find(g, BEAR);
                    assert!(g.obj(bear).tapped);
                    r.main(g, B);
                    assert!(g.obj(bear).tapped);
                    r.main(g, A);
                    r.main(g, B);
                    assert!(!g.obj(bear).tapped);
                }
                _ => unreachable!(),
            }
        }
        2226 | 2325 => {
            r.cast(
                g,
                A,
                "Raise Dead",
                Some(Target::Object(g.player(A).graveyard[0])),
            );
            assert_eq!(count(g, &g.player(A).hand, WIZ), 1);
            token(
                g,
                if s == 2226 { "Spirit" } else { "Detective" },
                Some((2, 2)),
            );
            if s == 2325 {
                token(g, "Clue", None);
            }
        }
        2233 | 2270 | 2307 => {
            r.cast(g, A, "Lone Missionary", None);
            assert_eq!(g.player(A).life, 34);
            match s {
                2233 => {
                    r.main(g, B);
                    let bat = token(g, "Bat", Some((1, 1)));
                    assert!(g.card_view(bat).keywords.contains(&Keyword::Flying));
                }
                2270 => assert_eq!(stats(g, id), (3, 2)),
                _ => {
                    assert_eq!(stats(g, id), (3, 3));
                    assert!(r.arranged.contains(&1));
                }
            }
        }
        2242 => {
            r.cast(g, A, "Bone Saw", None);
            find(g, WIZ);
            assert!(g.player(A).graveyard.is_empty());
        }
        2052 | 2059 | 2100 | 2103 | 2183 | 2198 | 2238 | 2241 | 2255 | 2258 | 2265 | 2268 => {
            if matches!(s, 2265 | 2268) {
                r.next(g);
                r.cast(g, A, "Shock", player);
            }
            if s == 2255 {
                r.main(g, B);
            }
            r.cast(g, A, "Shock", player);
            match s {
                2052 | 2268 => {
                    token(g, "Clue", None);
                }
                2059 => {
                    let army = token(g, "Army", Some((1, 1)));
                    assert!(g.characteristics(army).types.has_subtype("Goblin"));
                    counters(g, army, 1);
                }
                2100 => assert_eq!(g.player(B).life, 26),
                2103 => assert_eq!(count(g, &g.player(A).hand, "Island"), 1),
                2183 | 2198 => denied(g, r, id),
                2238 => assert_eq!(stats(g, id), (4, 4)),
                2241 => assert_eq!(stats(g, id), (5, 1)),
                2255 => assert_eq!(stats(g, find(g, BEAR)), (1, 1)),
                2258 => assert_eq!(stats(g, id), (2, 2)),
                2265 => {
                    assert_eq!(g.player(A).hand.len(), 1);
                    assert_eq!(g.player(A).graveyard.len(), 4);
                }
                _ => unreachable!(),
            }
        }
        _ => panic!("missing assertion {s}"),
    }
}
