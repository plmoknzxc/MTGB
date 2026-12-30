//! Trigger cases: a legal AI cast followed by combat, spell or ability events.
//! The human cast starts separately from the identical pre-event state.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
const CW: &str = "Storm Crow";
const OP: &str = "Walking Corpse";
// The trigger lane occupies the contiguous, frozen sequence 5371 through 5499.
fn index(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap() - 5371
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&c| g.obj(c).card.name == n).count()
}
fn stat(g: &Game, id: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&id));
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn tok(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| {
            g.obj(c).token
                && g.obj(c).controller == A
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .unwrap_or_else(|| panic!("missing {n} token"))
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}: {e:?}"));
}
struct Run {
    i: u64,
    target: Option<Target>,
    roll: Option<i32>,
    accept: bool,
    mode: usize,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,
            roll: None,
            accept: true,
            mode: 0,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("declined free cast"),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                scenario::default_answer(g).unwrap().1
            }
            Decision::PickTargets { options, .. }
                if self.i != 63 && self.target.is_some_and(|v| options.contains(&v)) =>
            {
                Action::PickTargets {
                    targets: vec![self.target.unwrap()],
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } if p == A => {
                let wanted = match self.i {
                    127 => "Bone Saw",
                    105 => "Rumbling Baloth",
                    45 => "Forest",
                    _ => "Plains",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != wanted);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } if self.i == 63 => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::TriggerMode,
                ..
            } => Action::PickOptions {
                picks: vec![self.mode],
            },
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(self.accept),
            Decision::PickNumber { .. } if self.i == 48 => Action::PickNumber { n: 2 },
            _ => practice::bot(g, p),
        };
        for evt in g
            .submit(p, a.clone())
            .unwrap_or_else(|e| panic!("bad {a:?}: {e:?}"))
        {
            if let mtg_engine::Event::DiceRolled { result, .. } = evt {
                self.roll = Some(result)
            }
        }
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..150 {
            if done(g) {
                return;
            }
            self.step(g)
        }
        panic!("stuck {:?}", g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn phase(&mut self, g: &mut Game, p: PlayerId, step: Step) {
        self.until(g, |g| ready(g) && g.active == p && g.step == step)
    }
    fn next(&mut self, g: &mut Game) {
        self.phase(g, B, Step::Main1);
        self.phase(g, A, Step::Main1)
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, ids: &[ObjectId], to: Target) {
        self.until(g, |g| {
            g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        submit(
            g,
            Action::DeclareAttackers {
                attackers: ids.iter().map(|&id| (id, to)).collect(),
            },
        );
        self.settle(g)
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, name: &str, target: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, Action::Pass)
        }
        let id = *g
            .player(p)
            .hand
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name);
        submit(g, Action::cast(id, target.into_iter().collect()));
        self.settle(g)
    }
    fn mana(&mut self, g: &mut Game, id: ObjectId) {
        submit(
            g,
            Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            },
        );
        self.settle(g)
    }
}
const BA: &str = "Rumbling Baloth";
const ME: &str = "Memnite";
const BS: &str = "Bone Saw";
const SH: &str = "Shock";
const VI: &str = "Vampire Noble";
const SA: &str = "Sacred Nectar";
const GG: &str = "Giant Growth";
const PN: &str = "Pacifism";
const IS: &str = "Isamaru, Hound of Konda";
fn tokens(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| {
            g.obj(c).controller == A
                && g.obj(c).token
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .count()
}
fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life, g.player(B).life)
}
fn hand(g: &Game, p: PlayerId) -> usize {
    g.player(p).hand.len()
}
fn grave(g: &Game, p: PlayerId, n: &str) -> usize {
    count(g, &g.player(p).graveyard, n)
}
fn tapped(g: &Game) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
        .count()
}
fn land(g: &mut Game, r: &mut Run, p: PlayerId, n: &str) {
    let card = *g
        .player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap();
    submit(g, Action::PlayLand { card, back: false });
    r.settle(g);
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if index(row) == 18 {
        let bear = find(g, BE);
        std::sync::Arc::make_mut(&mut g.objects[bear.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
}
pub(super) fn pick(_: &Game, _: &Value, _: &practice::Menu, _: &Selection) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let src = source(g, row);
    assert_eq!(g.obj(src).controller, A);
    assert!(g.obj(src).moved_from.is_some());
    match index(row) {
        0 => assert_eq!(life(g), (43, 37)),
        8 | 81 => assert_eq!(plus(g, src), 1),
        13 | 14 | 60 | 82 | 104 | 122 => assert!(g.obj(src).attached_to.is_some()),
        113 => assert_eq!(plus(g, src), 2),
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    super::super::stride_tests::trigger::branch(row, frames, replies);
    if matches!(index(row), 41 | 50 | 97 | 105 | 108 | 127) {
        secondary(&mut g, row, frames, replies)
    }
}
pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let n = row["name"].as_str().unwrap();
    let mut r = Run::new(index(row));
    let card = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card:id,..}if id==card),
        "expected cast got {a:?}"
    );
    submit(&mut g, a);
    r.settle(&mut g);
    resolved(&g, row);
    let src = source(&g, row);
    assert_ne!(src, card);
    if !row["support"].as_array().unwrap().is_empty() {
        // Give the player the other spells needed to exercise the trigger in a separate game.
        let mut f = row["fixture"].clone();
        f["players"][0]["hand"]
            .as_array_mut()
            .unwrap()
            .extend(row["support"].as_array().unwrap().clone());
        let mut db = practice::catalog_db(&[]);
        g = scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
        r.cast(&mut g, A, n, None);
    }
    let src = source(&g, row);
    effect(&mut g, &mut r, src, n);
}
fn effect(g: &mut Game, r: &mut Run, src: ObjectId, n: &str) {
    use Keyword::*;
    let i = r.i;
    let opp = Target::Player(B);
    let obj = |id| Some(Target::Object(id));
    let gy = |g: &Game, p| g.player(p).graveyard.len();
    let host = || g.obj(src).attached_to.unwrap();
    match i {
        // Abundant Maw
        0 => {
            assert_eq!(life(g), (43, 37));
            return;
        }
        // Binding Grasp, Carnophage, Hungry Mist
        13 | 22 | 59 => {
            let id = if i == 13 { host() } else { src };
            if i == 13 {
                assert_eq!(stat(g, id).1, if g.obj(id).card.name == ME { 2 } else { 3 });
                assert_eq!(g.card_view(id).controller, A)
            }
            for pay in [false, true] {
                let mut copy = g.clone();
                let g = &mut copy;
                r.accept = pay;
                r.next(g);
                if i == 22 {
                    assert_eq!(g.obj(id).tapped, !pay);
                    assert_eq!(life(g).0, if pay { 39 } else { 40 })
                } else {
                    assert_eq!(g.battlefield.contains(&src), pay);
                    assert_eq!(grave(g, A, n), usize::from(!pay));
                    assert_eq!(tapped(g), if pay { 2 } else { 0 });
                    if i == 13 && !pay {
                        assert_eq!(g.card_view(id).controller, B)
                    }
                }
            }
            return;
        }
        // Blight
        14 => {
            let id = host();
            let p = g.obj(id).controller;
            r.phase(g, p, Step::Main1);
            let name = g.obj(id).card.name.clone();
            r.mana(g, id);
            assert!(!g.battlefield.contains(&id));
            assert_eq!(grave(g, p, &name), 1);
            assert_eq!(grave(g, A, n), 1);
            return;
        }
        // Ice Cage
        60 => {
            let id = host();
            r.phase(g, B, Step::Main1);
            assert!(!g.attack_candidates().contains(&id));
            assert!(g.legal_mana_actions(B, &|x| x == id).is_empty());
            r.cast(g, B, SH, obj(id));
            assert_eq!(grave(g, A, n), 1);
            return;
        }
        // Narcolepsy
        82 => {
            let id = host();
            assert!(!g.obj(id).tapped);
            r.phase(g, B, Step::Main1);
            assert!(g.obj(id).tapped);
            r.cast(g, B, SH, obj(id));
            assert_eq!(grave(g, A, n), 1);
            return;
        }
        // Unstable Mutation
        122 => {
            let id = host();
            let base = if g.obj(id).card.name == BE { 2 } else { 1 };
            assert_eq!(stat(g, id), (base + 3, base + 3));
            r.next(g);
            assert_eq!(stat(g, id), (base + 2, base + 2));
            for _ in 0..base + 2 {
                r.next(g)
            }
            assert_eq!(grave(g, A, n), 1);
            assert!(!g.battlefield.contains(&id));
            return;
        }
        _ => (),
    }
    let bear = find(g, BE);
    let crow = find(g, CW);
    let enemy = find(g, OP);
    let a_hand = |g: &Game| hand(g, A);
    let b_hand = |g: &Game| hand(g, B);
    let h = a_hand(g);
    match i {
        7 | 31 | 58 | 63 | 66 | 69 | 71 | 84 => {
            let wolf = "Timberpack Wolf";
            if i == 7 {
                assert_eq!(stat(g, src), (4, 2))
            }
            let t = if i == 58 { find(g, wolf) } else { bear };
            if i == 63 {
                let mut c = g.clone();
                r.accept = false;
                r.phase(&mut c, A, Step::BeginCombat);
                assert_eq!(plus(&c, bear) + plus(&c, crow), 0);
                r.accept = true;
            }
            r.target = obj(t);
            r.phase(g, A, Step::BeginCombat);
            match i {
                // Archpriest of Iona
                7 => {
                    assert_eq!(stat(g, bear), (3, 3));
                    assert!(kw(g, bear, Flying))
                }
                // Duke Ulder Ravengard
                31 => assert!(kw(g, bear, Haste) && kw(g, bear, Myriad)),
                // Howling Moon
                58 => {
                    assert_eq!(stat(g, t), (4, 4));
                    r.phase(g, B, Step::Main1);
                    assert_eq!(stat(g, t), (2, 2));
                    r.cast(g, B, SH, Some(opp));
                    assert_eq!(tokens(g, "Wolf"), 0);
                    r.cast(g, B, SH, Some(opp));
                    assert_eq!(stat(g, tok(g, "Wolf")), (2, 2))
                }
                // Jubilant Mascot
                63 => assert_eq!((plus(g, bear), plus(g, crow), plus(g, src)), (1, 1, 0)),
                // Kinbinding
                66 => {
                    assert_eq!(stat(g, tok(g, "Kithkin")), (2, 2));
                    assert_eq!(stat(g, bear), (3, 3))
                }
                // Leinore, Autumn Sovereign
                69 => {
                    assert_eq!(plus(g, bear), 1);
                    assert_eq!(a_hand(g), h + 1)
                }
                // Leonin Vanguard
                71 => {
                    assert_eq!(stat(g, src), (2, 2));
                    assert_eq!(life(g).0, 41)
                }
                // Nessian Hornbeetle
                84 => assert_eq!(plus(g, src), 1),
                _ => unreachable!(),
            }
            r.phase(g, B, Step::Main1);
            if i == 71 {
                assert_eq!(stat(g, src), (1, 1))
            }
            assert_eq!(
                stat(g, bear),
                if matches!(i, 69 | 63) { (3, 3) } else { (2, 2) }
            );
            assert!(!kw(g, bear, Flying) && !kw(g, bear, Haste) && !kw(g, bear, Myriad));
            return;
        }
        // Bottomless Pit
        17 => {
            r.phase(g, B, Step::Main1);
            assert_eq!((gy(g, B), b_hand(g)), (2, 3));
            r.phase(g, A, Step::Main1);
            assert_eq!((gy(g, A), a_hand(g)), (4, 1));
            return;
        }
        // Burning Vengeance, Tormod, the Desecrator
        19 | 119 => {
            r.target = Some(opp);
            let spell = *g.player(A).graveyard.last().unwrap();
            let action = g
                .legal_actions_of_card(A, spell)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(g, action);
            r.settle(g);
            assert_eq!(count(g, &g.player(A).exile, "Think Twice"), 1);
            assert_eq!(a_hand(g), 1);
            if i == 19 {
                assert_eq!(life(g).1, 38)
            } else {
                let zombie = tok(g, "Zombie");
                assert!(g.obj(zombie).tapped);
                assert_eq!(stat(g, zombie), (2, 2))
            }
            return;
        }
        // Dragonscale General
        29 => {
            r.attack(g, A, &[bear, find(g, BA)], opp);
            r.phase(g, A, Step::End);
            assert_eq!(plus(g, bear), 2);
            assert_eq!(plus(g, crow), 0);
            return;
        }
        34 | 39 | 43 | 52 | 54 | 55 | 86 | 101 | 102 => {
            r.target = obj(bear);
            r.next(g);
            match i {
                // Extravagant Replication
                34 => {
                    assert_ne!(tok(g, BE), bear);
                    assert_eq!(stat(g, tok(g, BE)), (2, 2))
                }
                // Goblin Assault
                39 => {
                    let gob = tok(g, "Goblin");
                    assert_eq!(stat(g, gob), (1, 1));
                    assert!(kw(g, gob, Haste));
                    must_attack(g, r, gob)
                }
                // Graveborn Muse
                43 => assert_eq!((a_hand(g), life(g).0), (3, 38)),
                // Hollowhenge Overlord
                52 => {
                    assert_eq!(tokens(g, "Wolf"), 2);
                    assert_eq!(stat(g, tok(g, "Wolf")), (2, 2))
                }
                // Honden of Cleansing Fire, Honden of Night's Reach
                54 | 55 => assert_eq!((life(g).0, b_hand(g)), (44, 2)),
                // Nut Collector
                86 => assert_eq!(stat(g, tok(g, "Squirrel")), (3, 3)),
                // Scrawling Crawler
                101 => assert_eq!((a_hand(g), b_hand(g), life(g).1), (2, 5, 38)),
                // Scute Mob
                102 => assert_eq!(plus(g, src), 4),
                _ => unreachable!(),
            }
            return;
        }
        36 | 37 | 64 | 75 | 76 | 79 | 85 | 88 | 91 | 124 => {
            r.phase(g, B, Step::Main1);
            let eh = b_hand(g);
            let before = gy(g, B);
            if matches!(i, 37 | 64 | 75 | 79 | 88) {
                r.cast(g, B, SH, Some(Target::Player(A)))
            }
            if matches!(i, 85 | 91) {
                land(g, r, B, "Forest")
            }
            match i {
                // Fate Unraveler
                36 => assert_eq!(life(g).1, 39),
                // Forced Fruition
                37 => assert_eq!(b_hand(g), eh + 6),
                // Kambal, Consul of Allocation
                64 => assert_eq!(life(g), (40, 38)),
                // Lurking Predators
                75 => {
                    assert_eq!(stat(g, find(g, BA)), (4, 4));
                    r.cast(g, B, SH, Some(Target::Player(A)));
                    assert_ne!(
                        g.obj(*g.player(A).library.last().unwrap()).card.name,
                        "Forest"
                    )
                }
                // Magus of the Vineyard
                76 => {
                    assert_eq!(g.player(B).pool.total(), 2);
                    r.phase(g, A, Step::Main1);
                    assert_eq!(g.player(A).pool.total(), 2)
                }
                // Memory Erosion
                79 => assert_eq!(gy(g, B), before + 3),
                // Nightshade Harvester
                85 => assert_eq!((plus(g, src), life(g).1), (1, 39)),
                // Oppression
                88 => {
                    assert_eq!(gy(g, B), before + 2);
                    assert_eq!(b_hand(g), eh - 2)
                }
                // Polluted Bonds
                91 => assert_eq!(life(g), (42, 38)),
                // Vernal Bloom
                124 => {
                    for (name, amount) in [("Island", 1), ("Forest", 3)] {
                        let c = *g
                            .battlefield
                            .iter()
                            .find(|&&c| g.obj(c).controller == B && g.obj(c).card.name == name)
                            .unwrap();
                        r.mana(g, c);
                        assert_eq!(g.player(B).pool.total(), amount)
                    }
                }
                _ => unreachable!(),
            }
            return;
        }
        // Howling Golem, Jedit Ojanen of Efrava, Lesser Gargadon
        57 | 62 | 72 => {
            let mut c = g.clone();
            r.attack(&mut c, B, &[enemy], Target::Player(A));
            r.until(&mut c, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                &mut c,
                Action::DeclareBlockers {
                    blocks: vec![(src, enemy)],
                },
            );
            r.settle(&mut c);
            match i {
                // Howling Golem
                57 => assert_eq!((a_hand(&c), b_hand(&c)), (1, 5)),
                // Jedit Ojanen of Efrava
                62 => assert_eq!(stat(&c, tok(&c, "Cat")), (2, 2)),
                // Lesser Gargadon
                72 => assert_eq!(gy(&c, A), 4),
                _ => unreachable!(),
            }
        }
        // Wilderness Reclamation
        128 => {
            assert_eq!(tapped(g), 4);
            r.phase(g, A, Step::End);
            assert_eq!(tapped(g), 0);
            return;
        }
        _ => (),
    }
    r.next(g);
    let h = a_hand(g);
    let eh = b_hand(g);
    let before = gy(g, A);
    match i {
        1 | 3 | 4 | 6 | 9 | 33 | 73 | 83 | 90 | 94 | 99 | 104 | 106 | 109 | 118 | 120 => {
            let old = g.obj(src).attached_to;
            r.target = obj(enemy);
            if i == 104 {
                assert!(kw(g, old.unwrap(), Indestructible))
            }
            if i == 73 {
                r.cast(g, A, BS, None);
                assert_eq!(life(g).0, 40)
            }
            if i == 33 {
                let mut c = g.clone();
                r.accept = false;
                r.cast(&mut c, A, ME, None);
                assert!(c.battlefield.contains(&enemy));
                r.accept = true
            }
            r.cast(g, A, ME, None);
            let m = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == ME && g.obj(id).controller == A)
                .unwrap();
            match i {
                // Agate Instigator
                1 => {
                    assert_eq!(tokens(g, n), 1);
                    assert_eq!(stat(g, tok(g, n)), (1, 1));
                    assert_eq!(life(g).1, 37)
                }
                // Altar of the Brood
                3 => assert_eq!(gy(g, B), 2),
                // Anafenza, Kin-Tree Spirit
                4 => assert_eq!(plus(g, m) + plus(g, crow), 1),
                // April O'Neil, Hacktivist
                6 => {
                    r.phase(g, A, Step::End);
                    assert_eq!(a_hand(g), h + 1)
                }
                // Auriok Champion
                9 => {
                    assert_eq!(life(g).0, 41);
                    assert!(!g.can_block(enemy, src));
                }
                // Equilibrium
                33 => {
                    assert_eq!(count(g, &g.player(B).hand, OP), 1);
                    assert_eq!(tapped(g), 1)
                }
                // Lotho, Corrupt Shirriff
                73 => {
                    assert_eq!(life(g).0, 39);
                    tok(g, "Treasure");
                }
                // Narset, Jeskai Waymaster
                83 => {
                    r.phase(g, A, Step::End);
                    assert_eq!(a_hand(g), 1);
                    assert_eq!(grave(g, A, "Plains"), 1)
                }
                // Path of Discovery
                90 => assert_eq!(count(g, &g.player(A).hand, "Forest"), 1),
                // Primeval Bounty
                94 => {
                    assert_eq!(stat(g, tok(g, "Beast")), (3, 3));
                    r.target = obj(bear);
                    r.cast(g, A, BS, None);
                    assert_eq!(plus(g, bear), 3);
                    land(g, r, A, "Plains");
                    assert_eq!(life(g).0, 43)
                }
                // Sarah Jane Smith
                99 => {
                    assert_eq!(tokens(g, "Clue"), 1);
                    r.cast(g, A, BS, None);
                    assert_eq!(tokens(g, "Clue"), 1)
                }
                // Shielded by Faith
                104 => {
                    assert_eq!(g.obj(src).attached_to, Some(m));
                    assert!(kw(g, m, Indestructible));
                    assert!(!kw(g, old.unwrap(), Indestructible));
                    r.phase(g, B, Step::Main1);
                    r.cast(g, B, SH, obj(m));
                    assert!(g.battlefield.contains(&m))
                }
                // Skyknight Squire
                106 => {
                    for v in 1..=3 {
                        if v > 1 {
                            r.cast(g, A, ME, None)
                        }
                        assert_eq!(plus(g, src), v);
                        assert_eq!(kw(g, src, Flying), v == 3);
                        assert_eq!(g.characteristics(src).types.has_subtype("Knight"), v == 3)
                    }
                }
                // Standstill
                109 => {
                    assert_eq!(grave(g, A, n), 1);
                    assert_eq!(b_hand(g), eh + 3)
                }
                // Torens, Fist of the Angels
                118 => {
                    let soldier = tok(g, "Soldier");
                    assert_eq!(stat(g, soldier), (1, 1));
                    r.next(g);
                    r.attack(g, A, &[src, soldier, find(g, BA)], opp);
                    assert_eq!((plus(g, soldier), plus(g, src)), (1, 1))
                }
                // Treasury Thrull
                120 => {
                    assert_eq!(life(g), (41, 39));
                    r.target = obj(g.player(A).graveyard[0]);
                    r.attack(g, A, &[src], opp);
                    assert_eq!(count(g, &g.player(A).hand, BA), 1)
                }
                _ => unreachable!(),
            }
        }
        // Ascendant Packleader
        8 => {
            r.cast(g, A, BA, None);
            assert_eq!(plus(g, src), 2)
        }
        16 | 45 | 46 | 47 | 87 | 95 | 110 => {
            r.target = obj(bear);
            let (spell, target, cost) = match i {
                // Bontu's Monument
                16 => (OP, None, 1),
                // Hazoret's Monument
                45 => ("Goblin Piker", None, 1),
                // Herald of the Pantheon, Starfield Mystic
                46 | 110 => (PN, obj(enemy), 1),
                // Hero of Iroas
                47 => (PN, obj(src), 1),
                // Oketra's Monument
                87 => ("Silvercoat Lion", None, 1),
                // Rhonas's Monument
                95 => ("Grizzly Bears", None, 1),
                _ => unreachable!(),
            };
            r.cast(g, A, spell, target);
            assert_eq!(tapped(g), cost);
            match i {
                // Bontu's Monument
                16 => assert_eq!(life(g), (41, 39)),
                // Hazoret's Monument
                45 => {
                    assert_eq!(grave(g, A, "Forest"), 2);
                    assert_eq!(a_hand(g), 1)
                }
                // Herald of the Pantheon
                46 => assert_eq!(life(g).0, 41),
                // Hero of Iroas
                47 => assert_eq!(plus(g, src), 1),
                // Oketra's Monument
                87 => {
                    let t = tok(g, "Warrior");
                    assert!(kw(g, t, Vigilance));
                    assert_eq!(stat(g, t), (1, 1))
                }
                // Rhonas's Monument
                95 => {
                    assert_eq!(stat(g, bear), (4, 4));
                    assert!(kw(g, bear, Trample));
                    r.phase(g, B, Step::Main1);
                    assert_eq!(stat(g, bear), (2, 2));
                    assert!(!kw(g, bear, Trample))
                }
                // Starfield Mystic
                110 => {
                    r.cast(g, A, "Disenchant", obj(find(g, PN)));
                    assert_eq!(plus(g, src), 1)
                }
                _ => unreachable!(),
            }
        }
        // Captain Ripley Vance
        21 => {
            r.target = Some(opp);
            r.cast(g, A, BS, None);
            r.cast(g, A, ME, None);
            assert_eq!(plus(g, src), 0);
            r.cast(g, A, "Ornithopter", None);
            assert_eq!(plus(g, src), 1);
            assert_eq!(life(g).1, 36)
        }
        23 | 26 | 28 | 49 | 67 | 78 | 80 | 92 | 113 | 125 | 126 => {
            let t = match i {
                26 | 80 | 113 | 125 | 126 => obj(bear),
                // High Priest of Penance, Polyraptor
                49 | 92 => obj(src),
                // Marionette Master
                78 => obj(find(g, ME)),
                _ => Some(opp),
            };
            r.target = if i == 49 { obj(enemy) } else { Some(opp) };
            r.cast(g, A, SH, t);
            match i {
                // Chandra's Pyreling
                23 => {
                    assert_eq!(stat(g, src), (2, 3));
                    assert!(kw(g, src, DoubleStrike));
                    r.phase(g, B, Step::Main1);
                    assert!(!kw(g, src, DoubleStrike))
                }
                // Cordial Vampire
                26 => assert_eq!(
                    (plus(g, src), plus(g, find(g, VI)), plus(g, crow)),
                    (1, 1, 0)
                ),
                // Double Vision
                28 => {
                    assert_eq!(life(g).1, 36);
                    r.cast(g, A, SH, t);
                    assert_eq!(life(g).1, 34)
                }
                // High Priest of Penance
                49 => {
                    assert_eq!(grave(g, B, OP), 1);
                    assert_eq!(grave(g, A, n), 1)
                }
                // Kor Firewalker
                67 => assert_eq!(life(g), (41, 38)),
                // Marionette Master
                78 => {
                    let p = stat(g, src).0;
                    assert_eq!(plus(g, src) + tokens(g, "Servo") as i32, 3);
                    assert_eq!(life(g).1, 40 - p)
                }
                // Mortuary
                80 => {
                    assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, BE);
                    assert_eq!(grave(g, A, BE), 0)
                }
                // Polyraptor
                92 => {
                    assert_eq!(stat(g, tok(g, n)), (5, 5));
                    assert_eq!(g.obj(src).damage, 2)
                }
                // Swarm of Bloodflies
                113 => assert_eq!(plus(g, src), 3),
                // Vindictive Vampire
                125 => assert_eq!(life(g), (41, 39)),
                // Vraan, Executioner Thane
                126 => {
                    assert_eq!(life(g), (42, 38));
                    r.cast(g, A, SH, obj(crow));
                    assert_eq!(life(g), (42, 38));
                    assert_eq!(grave(g, A, CW), 1)
                }
                _ => unreachable!(),
            }
        }
        // Double Down
        27 => {
            r.cast(g, A, "Merfolk Spy", None);
            assert_eq!(tokens(g, "Merfolk Spy"), 1);
            assert_eq!(count(g, &g.battlefield, "Merfolk Spy"), 2)
        }
        // Grixis Slavedriver
        44 => {
            r.cast(g, A, "Unsummon", obj(src));
            assert_eq!(stat(g, tok(g, "Zombie")), (2, 2));
            assert_eq!(count(g, &g.player(A).hand, n), 1)
        }
        // Hero of Leina Tower
        48 => {
            let mut c = g.clone();
            r.accept = false;
            r.cast(&mut c, A, GG, obj(src));
            assert_eq!((plus(&c, src), tapped(&c)), (0, 1));
            r.accept = true;
            r.cast(g, A, GG, obj(src));
            assert_eq!(plus(g, src), 2);
            assert_eq!(tapped(g), 3)
        }
        // Homunculus Horde
        53 => {
            r.cast(g, A, "Divination", None);
            assert_eq!(tokens(g, n), 1);
            assert_eq!(a_hand(g), h + 1)
        }
        // Horror of the Broken Lands
        56 => {
            r.cast(g, A, "Faithless Looting", None);
            assert_eq!(stat(g, src), (8, 6));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, src), (4, 4))
        }
        // Labyrinth Guardian
        68 => {
            r.cast(g, A, GG, obj(src));
            assert_eq!(grave(g, A, n), 1)
        }
        // Mana Echoes
        77 => {
            r.cast(g, A, "Grizzly Bears", None);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        // Mossborn Hydra
        81 => {
            land(g, r, A, "Plains");
            assert_eq!(plus(g, src), 2);
            r.next(g);
            land(g, r, A, "Forest");
            assert_eq!(plus(g, src), 4)
        }
        // Storm of Saruman, The Sixth Doctor
        111 | 116 => {
            if i == 111 {
                r.cast(g, A, BS, None)
            }
            r.cast(g, A, IS, None);
            assert_eq!(tokens(g, IS), 1);
            assert_eq!(count(g, &g.battlefield, IS), 2);
            if i == 116 {
                r.cast(g, A, BS, None);
                assert_eq!(tokens(g, BS), 0)
            }
        }
        // The Gaffer
        115 => {
            r.cast(g, A, SA, None);
            r.phase(g, A, Step::End);
            assert_eq!(a_hand(g), h);
            assert_eq!(life(g).0, 44)
        }
        _ => combat(g, r, src, n, before),
    }
}
fn must_attack(g: &mut Game, r: &mut Run, id: ObjectId) {
    r.until(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    assert!(g
        .clone()
        .submit(A, Action::DeclareAttackers { attackers: vec![] })
        .is_err());
    r.attack(g, A, &[id], Target::Player(B))
}

fn source(g: &Game, row: &Value) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| {
            g.obj(id).card.name == row["name"] && g.obj(id).moved_from.is_some() && !g.obj(id).token
        })
        .expect("cast permanent")
}
fn combat(g: &mut Game, r: &mut Run, src: ObjectId, n: &str, before: usize) {
    use Keyword::*;
    let i = r.i;
    let bear = find(g, BE);
    let crow = find(g, CW);
    let enemy = find(g, OP);
    let opp = Target::Player(B);
    let h = hand(g, A);
    let eh = hand(g, B);
    let obj = |id| Some(Target::Object(id));
    let mut atk = vec![src];
    match i {
        // Akroan Hoplite, Copperhorn Scout, Rubblebelt Raiders
        2 | 25 | 96 => atk.extend([bear, crow]),
        // Anje's Ravager
        5 => {
            must_attack(g, r, src);
            assert_eq!(hand(g, A), 3);
            assert_eq!(g.player(A).graveyard.len(), before + h);
            return;
        }
        // Aurochs
        10 => atk.push(find(g, n)),
        // Axelrod Gunnarson
        11 => r.target = Some(opp),
        // Bred for the Hunt, Keeper of Fables
        18 | 65 => atk = vec![bear, crow],
        // Cadira, Caller of the Small
        20 => {
            r.cast(g, A, "Raise the Alarm", None);
            assert_eq!(tokens(g, "Soldier"), 2)
        }
        // Colossal Whale
        24 => r.target = obj(enemy),
        // Dreadhorde Arcanist, Seifer Almasy
        30 | 103 => r.target = obj(*g.player(A).graveyard.last().unwrap()),
        // Goldvein Pick
        41 => {
            let action=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&t|t==Target::Object(bear)))).unwrap();
            submit(g, action);
            r.settle(g);
            assert_eq!(g.obj(src).attached_to, Some(bear));
            assert_eq!(stat(g, bear), (3, 3));
            atk = vec![bear]
        }
        // Gollum, Obsessed Stalker
        42 => {
            assert!(!g.can_block(enemy, src));
            r.cast(g, A, SA, None);
            let mut c = g.clone();
            r.phase(&mut c, A, Step::End);
            assert_eq!(life(&c), (44, 40))
        }
        // Hoard Hauler, Salvation Engine, Weatherlight
        50 | 97 | 127 => {
            let mut a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            let need = if i == 97 { 6 } else { 3 };
            assert_eq!(g.crew_need(src), Some(need));
            if let Action::Activate { choices, .. } = &mut a {
                choices.tap = vec![bear]
            }
            assert!(g.check_action(A, &a).is_err());
            let pilots = if i == 97 {
                assert_eq!(stat(g, find(g, ME)), (3, 3));
                r.target = obj(*g.player(A).graveyard.last().unwrap());
                vec![find(g, "Gigantosaurus")]
            } else {
                vec![bear, crow]
            };
            if let Action::Activate { choices, .. } = &mut a {
                choices.tap = pilots.clone()
            }
            submit(g, a);
            r.settle(g);
            assert!(pilots.iter().all(|&id| g.obj(id).tapped));
            assert!(g.is_creature(src));
        }
        // Hoarding Ogre
        51 => {
            let mut bands = [false; 3];
            for seed in 0..256 {
                let mut c = g.clone();
                c.rng = mtg_engine::rng::Rng::new(seed);
                r.roll = None;
                r.attack(&mut c, A, &atk, opp);
                let v = r.roll.unwrap();
                let count = match v {
                    1..=9 => 1,
                    10..=19 => 2,
                    20 => 3,
                    _ => panic!("d20 {v}"),
                };
                assert_eq!(tokens(&c, "Treasure"), count);
                bands[count - 1] = true;
                if bands.iter().all(|&b| b) {
                    break;
                }
            }
            assert_eq!(bands, [true; 3]);
            return;
        }
        // Initiate's Companion
        61 => r.target = obj(src),
        // Orcish Siegemaster
        89 => {
            assert!(kw(g, find(g, "Goblin Piker"), Trample));
            assert!(!kw(g, bear, Trample))
        }
        // Port Razer
        93 => atk.push(bear),
        // Sanctum Seeker
        98 => atk.push(find(g, VI)),
        // Scaretiller, Territorial Kavu
        100 | 114 => {
            for mode in 0..=1 {
                let mut c = g.clone();
                let g = &mut c;
                r.mode = mode;
                r.target = obj(*g.player(A).graveyard.last().unwrap());
                r.attack(g, A, &atk, opp);
                match (i, mode) {
                    (100, 0) => {
                        assert_eq!(hand(g, A), 0);
                        assert_eq!(count(g, &g.battlefield, "Plains"), 3);
                        assert_eq!(tapped(g), 2)
                    }
                    (100, 1) => {
                        assert_eq!(grave(g, A, "Forest"), 0);
                        assert_eq!(count(g, &g.battlefield, "Forest"), 4);
                        assert_eq!(tapped(g), 2)
                    }
                    (114, 0) => {
                        assert_eq!(stat(g, src), (5, 5));
                        assert_eq!(grave(g, A, "Plains"), 1);
                        assert_eq!(count(g, &g.player(A).hand, "Forest"), 1)
                    }
                    (114, 1) => assert_eq!(count(g, &g.player(A).exile, "Forest"), 1),
                    _ => unreachable!(),
                }
            }
            return;
        }
        // Spring-Leaf Avenger
        108 => r.target = obj(g.player(A).graveyard[0]),
        // Svyelun of Sea and Sky
        112 => {
            assert!(kw(g, src, Indestructible));
            assert!(g
                .card_view(find(g, "Merfolk of the Pearl Trident"))
                .keywords
                .iter()
                .any(|k| matches!(k, Ward(_))))
        }
        // Thing from the Deep
        117 => {
            let mut c = g.clone();
            r.accept = false;
            r.attack(&mut c, A, &atk, opp);
            assert_eq!(grave(&c, A, n), 1);
            r.accept = true
        }
        _ => (),
    }
    r.attack(g, A, &atk, opp);
    let gy = |g: &Game| g.player(A).graveyard.len();
    match i {
        // Akroan Hoplite
        2 => assert_eq!(stat(g, src), (4, 2)),
        // Aurochs
        10 => assert_eq!(stat(g, src), (3, 3)),
        // Axelrod Gunnarson, Battle-Scarred Goblin, Elvish Berserker
        11 | 12 | 32 => {
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let m = find(g, ME);
            let blocks = if i == 11 {
                vec![(enemy, src)]
            } else if i == 32 {
                vec![(find(g, "Ornithopter"), src), (m, src)]
            } else {
                vec![(enemy, src), (m, src)]
            };
            submit(g, Action::DeclareBlockers { blocks });
            r.settle(g);
            match i {
                // Axelrod Gunnarson
                11 => {
                    r.phase(g, A, Step::Main2);
                    assert_eq!(life(g), (41, 36));
                    assert_eq!(grave(g, B, OP), 1)
                }
                // Battle-Scarred Goblin
                12 => {
                    assert_eq!(g.obj(enemy).damage, 1);
                    assert_eq!(grave(g, B, ME), 1)
                }
                // Elvish Berserker
                32 => {
                    assert_eq!(stat(g, src), (3, 3));
                    r.phase(g, B, Step::Main1);
                    assert_eq!(stat(g, src), (1, 1))
                }
                _ => unreachable!(),
            }
        }
        // Colossal Whale
        24 => {
            assert_eq!(count(g, &g.player(B).exile, OP), 1);
            r.cast(g, A, "Unsummon", obj(src));
            assert_ne!(find(g, OP), enemy)
        }
        // Copperhorn Scout
        25 => assert!(g.obj(src).tapped && !g.obj(bear).tapped && !g.obj(crow).tapped),
        // Dreadhorde Arcanist
        30 => {
            assert_eq!(count(g, &g.player(A).exile, "Reach Through Mists"), 1);
            assert_eq!(hand(g, A), h + 1)
        }
        // Fallowsage, Svyelun of Sea and Sky
        35 | 112 => assert_eq!(hand(g, A), h + 1),
        // Goblin General
        40 => {
            assert_eq!(stat(g, src), (2, 2));
            assert_eq!(stat(g, find(g, "Goblin Piker")), (3, 2));
            assert_eq!(stat(g, bear), (2, 2))
        }

        // Howling Golem
        57 => assert_eq!((hand(g, A), hand(g, B)), (h + 1, eh + 1)),
        // Jedit Ojanen of Efrava
        62 => {
            let id = tok(g, "Cat");
            assert_eq!(stat(g, id), (2, 2));
            assert!(g.characteristics(id).types.has_subtype("Warrior"));
            assert!(!g.can_block(enemy, src))
        }
        // Lesser Gargadon
        72 => assert_eq!(gy(g), before + 1),
        // Orcish Siegemaster
        89 => assert_eq!(stat(g, src), (4, 5)),
        // Rubblebelt Raiders
        96 => assert_eq!(plus(g, src), 3),
        // Salvation Engine
        97 => {
            assert_eq!(grave(g, A, BS), 0);
            assert_eq!(count(g, &g.battlefield, BS), 2)
        }
        // Sanctum Seeker
        98 => assert_eq!(life(g), (42, 38)),
        // Thing from the Deep
        117 => {
            assert!(g.battlefield.contains(&src));
            assert_eq!(grave(g, A, "Island"), 1)
        }
        // Tuya Bearclaw
        121 => assert_eq!(stat(g, src), (6, 6)),
        // Vedalken Humiliator
        123 => {
            assert_eq!(stat(g, enemy), (1, 1));
            let flier = find(g, "Wind Drake");
            assert_eq!(stat(g, flier), (1, 1));
            assert!(!kw(g, flier, Flying));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, enemy), (2, 2));
            assert_eq!(stat(g, flier), (2, 2));
            assert!(kw(g, flier, Flying))
        }
        // Port Razer
        93 => {
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(g.active, A);
            assert!(!g.obj(src).tapped && !g.obj(bear).tapped);
            assert!(!g.can_attack(src, opp));
            r.attack(g, A, &[bear], opp);
            r.phase(g, A, Step::Main2);
            assert_eq!(life(g).1, 32)
        }
        _ => {
            if i == 103 {
                assert!(kw(g, src, DoubleStrike))
            }
            r.phase(g, A, Step::Main2);
            match i {
                // Bloodmad Vampire
                15 => assert_eq!(plus(g, src), 1),
                // Bred for the Hunt, Keeper of Fables, Lu Xun, Scholar General
                18 | 65 | 74 => assert_eq!(hand(g, A), h + 1),
                // Cadira, Caller of the Small
                20 => {
                    assert_eq!(tokens(g, "Rabbit"), 2);
                    assert_eq!(stat(g, tok(g, "Rabbit")), (1, 1))
                }
                // Giant Adephage, Spawnwrithe
                38 | 107 => {
                    assert_eq!(tokens(g, n), 1);
                    assert_eq!(stat(g, tok(g, n)), stat(g, src))
                }
                // Goldvein Pick
                41 => {
                    assert_eq!(tokens(g, "Treasure"), 1);
                    let action=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&t|t==Target::Object(crow)))).unwrap();
                    submit(g, action);
                    r.settle(g);
                    assert_eq!(g.obj(src).attached_to, Some(crow));
                    assert_eq!(stat(g, bear), (2, 2));
                    assert_eq!(stat(g, crow), (2, 3));
                    r.phase(g, B, Step::Main1);
                    r.cast(g, B, SH, obj(crow));
                    r.cast(g, B, SH, obj(crow));
                    assert!(g.battlefield.contains(&src) && g.obj(src).attached_to.is_none());
                }
                // Gollum, Obsessed Stalker
                42 => {
                    assert_eq!(life(g), (44, 39));
                    r.phase(g, A, Step::End);
                    assert_eq!(life(g), (44, 35))
                }
                // Hoard Hauler
                50 => assert_eq!(tokens(g, "Treasure"), 2),
                // Initiate's Companion
                61 => assert!(!g.obj(src).tapped),
                // Leonardo, Cutting Edge
                70 => {
                    assert_eq!(life(g), (41, 39));
                    assert_eq!(plus(g, src), 1)
                }
                // Seifer Almasy
                103 => {
                    assert_eq!(count(g, &g.player(A).exile, "Reach Through Mists"), 1);
                    assert_eq!(hand(g, A), h + 1);
                    assert_eq!(life(g).1, 34)
                }
                // Silent-Blade Oni
                105 => {
                    let id = find(g, BA);
                    assert_eq!(g.obj(id).controller, A);
                    assert_eq!(g.obj(id).owner, B)
                }
                // Spring-Leaf Avenger
                108 => assert_eq!(count(g, &g.player(A).hand, BA), 1),
                // Weatherlight
                127 => {
                    assert_eq!(count(g, &g.player(A).hand, BS), 1);
                    assert_eq!(g.player(A).library.len(), 15)
                }
                _ => panic!("no combat verification {n}"),
            }
        }
    }
}
fn secondary(g: &mut Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    use super::super::{card, views, LibraryMemory};
    let n = row["name"].as_str().unwrap();
    let key = row["key"].as_str().unwrap();
    let i = index(row);
    let mut sel = Selection::default();
    let mut ids = practice::Printings::default();
    let mut mem = LibraryMemory::default();
    let mut r = Run::new(i);
    let mut src = g.player(A).hand[0];
    let bear = find(g, BE);
    let ninja = matches!(i, 105 | 108);
    if ninja {
        assert!(!g
            .legal_actions_of_card(A, src)
            .iter()
            .any(|a| matches!(a, Action::Activate { .. })));
        r.attack(g, A, &[bear], Target::Player(B));
        r.phase(g, A, Step::DeclareBlockers);
    } else {
        r.cast(g, A, n, None);
        src = find(g, n);
        r.next(g);
    }
    ids.set_fixture(src, key);
    if i == 41 {
        let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&v|v==Target::Object(bear)))).unwrap();
        let selected = super::super::stride_tests::tap::replay(
            g,
            row,
            mtg_engine::Zone::Battlefield,
            act,
            frames,
            replies,
        );
        submit(g, selected);
        r.settle(g);
        assert_eq!(g.obj(src).attached_to, Some(bear));
        return;
    }
    let wanted = if ninja {
        vec![bear]
    } else if i == 97 {
        vec![find(g, "Gigantosaurus")]
    } else {
        vec![bear, find(g, CW)]
    };
    let mut paid = false;
    for step in 0..6 {
        let m = practice::menu(g, &sel, false).unwrap();
        let pos = m
            .choices
            .iter()
            .position(|c| {
                if step == 0 {
                    return c.key == format!("card:{}", src.0 + 1);
                }
                match &c.answer {
                    Answer::Submit(Action::Activate { source, .. }) => {
                        *source == src && sel.cards == wanted
                    }
                    Answer::Pay(_) => true,
                    Answer::Toggle(id) => wanted.get(sel.cards.len()) == Some(id),
                    _ => false,
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{n} {step} {} {:?}",
                    m.message,
                    m.choices
                        .iter()
                        .map(|c| (&c.key, &c.label))
                        .collect::<Vec<_>>()
                )
            });
        let seq = frames.len() + 1;
        let mut view = views(g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let options = m
            .choices
            .iter()
            .map(|c| {
                let mut opt = json!({"id":c.key,"label":c.label});
                match c.answer {
                    Answer::Toggle(id) => {
                        opt["card"] = card(g, &ids, &g.card_view_for(id, A), "Battlefield");
                        opt["selected"] = json!(sel.cards.contains(&id));
                    }
                    Answer::Pay(_) if step > 0 => opt["faceKind"] = json!("activation"),
                    _ => (),
                }
                opt
            })
            .collect::<Vec<_>>();
        let (min, max) = if sel.payment.is_some() {
            m.tap_limit
                .map(|limit| (0, limit))
                .unwrap_or((m.bottom, m.bottom))
        } else {
            (1, 1)
        };
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"requestId":seq,"options":options,"minCount":min,"maxCount":max});
        if step > 0 {
            req["sourceCardId"] = json!(src.0 + 1);
            req["sourceCard"] = card(
                g,
                &ids,
                &g.card_view_for(src, A),
                if ninja { "Hand" } else { "Battlefield" },
            );
        }
        let op = if step == 0 && !ninja {
            "target"
        } else if step == 0 {
            "cast"
        } else if sel.payment.is_some() {
            "target"
        } else {
            "mode"
        };
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"option":m.choices[pos].key,"key":key,"operation":op}}));
        if let Some(v) = replies.get(seq - 1) {
            assert_eq!(v["name"], n);
            assert_eq!(v["seq"], seq);
            assert_eq!(v["key"], key);
            assert_eq!(v["index"], pos);
            assert_eq!(v["error"], "");
            assert_eq!(v["calls"], 1);
        }
        match m.choices[pos].answer.clone() {
            Answer::HandMenu(hand_menu) => {
                sel = Selection {
                    hand_menu,
                    ..Default::default()
                }
            }
            Answer::Pay(a) => {
                sel = Selection {
                    payment: Some(a),
                    ..Default::default()
                }
            }
            Answer::Toggle(c) => sel.cards.push(c),
            Answer::Submit(a) => {
                mem.submit(g, &mut ids, A, a).unwrap();
                r.settle(g);
                paid = true;
                break;
            }
            _ => panic!("bad optional path {n}"),
        }
    }
    assert!(paid);
    if ninja {
        let new = find(g, n);
        assert!(
            g.obj(new).tapped
                && g.combat
                    .as_ref()
                    .unwrap()
                    .attackers
                    .contains(&(new, Target::Player(B)))
        );
        assert_eq!(count(g, &g.player(A).hand, BE), 1);
        assert!(!g.battlefield.contains(&bear));
        r.target = Some(Target::Object(g.player(A).graveyard[0]));
        r.phase(g, A, Step::Main2);
        assert_eq!(life(g).1, 34);
        if i == 105 {
            assert_eq!(g.obj(find(g, BA)).owner, B)
        } else {
            assert_eq!(count(g, &g.player(A).hand, BA), 1)
        }
    } else {
        assert!(g.is_creature(src) && wanted.iter().all(|&id| g.obj(id).tapped));
    }
}
