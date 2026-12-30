//! Batch 191. Replay the cast and all prompt choices before exercising the trigger.
use crate::practice::{self, Selection};
use mtg_engine::{
    card::{CounterKind, Keyword},
    Action, Decision, Game, ObjectId, PlayerId, Step, Target,
};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BE: &str = "Runeclaw Bear";
const BA: &str = "Rumbling Baloth";
const CW: &str = "Storm Crow";
const WI: &str = "Fugitive Wizard";
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap_or_else(|| panic!("missing {n} on board"))
}
fn count(g: &Game, v: &[ObjectId], n: &str) -> usize {
    v.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn tok(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| {
            g.obj(id).controller == A
                && g.obj(id).token
                && g.characteristics(id).types.has_subtype(n)
        })
        .count()
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    assert!(g.battlefield.contains(&id));
    g.card_view(id).keywords.contains(&k)
}
fn power(g: &Game, id: ObjectId) -> i32 {
    assert!(g.battlefield.contains(&id));
    g.card_view(id).power.unwrap()
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}, {e:?}"));
}

const ME: &str = "Memnite";
const AN: &str = "Glorious Anthem";
const BO: &str = "Bone Saw";
fn idx(r: &Value) -> u64 {
    r["arrival_idx"].as_u64().unwrap()
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    if matches!(idx(r), 21 | 24) {
        let id = find(g, if idx(r) == 21 { BE } else { ME });
        let k = if idx(r) == 21 {
            CounterKind::P1P1
        } else {
            CounterKind::Named("OIL".to_owned())
        };
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(k, 1);
    }
}
pub(super) fn activate(g: Game, row: &Value, f: &mut Vec<Value>, p: &[Value]) {
    match idx(row) {
        53 => {
            let mut r = row.clone();
            r["case"] = json!(4100);
            super::super::stride_tests::passive::attached::activate(g, &r, f, p);
        }
        106 => assist(g, row, f, p),
        _ => super::super::stride_tests::trigger::branch(row, f, p),
    }
}
pub(super) fn pick(_g: &Game, _r: &Value, _m: &practice::Menu, _s: &Selection) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let n = row["name"].as_str().unwrap();
    let i = idx(row);
    if count(g, &g.battlefield, n) == 0 {
        assert!(
            matches!(i, 27 | 29 | 66 | 124),
            "unexpected moved source {n}"
        );
        assert_eq!(
            count(g, &g.player(A).graveyard, n)
                + count(g, &g.player(A).exile, n)
                + count(g, &g.player(A).hand, n),
            1
        );
    } else {
        assert_eq!(g.obj(find(g, n)).controller, A)
    }
}
struct Run {
    look: Option<ObjectId>,
    i: u64,
    target: Option<Target>,
    arr: Vec<usize>,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            look: None,
            i,
            target: None,
            arr: vec![],
        }
    }
    fn idle(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let bot = || {
            let a = practice::bot(g, p);
            g.check_action(p, &a).unwrap();
            a
        };
        let a = match g.pending() {
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap_or_else(|| panic!("missing cast window action: {:?}", g.cast_window())),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            Decision::Arrange { cards, .. } => {
                self.arr.push(cards.len());
                bot()
            }
            Decision::PickTargets { options, max, .. } if p == A => {
                let _ = bot();

                if let Some(t) = self.target.filter(|x| options.contains(x)) {
                    Action::PickTargets { targets: vec![t] }
                } else {
                    Action::PickTargets {
                        targets: options.into_iter().take(max).collect(),
                    }
                }
            }
            Decision::PickCards { options, max, .. } if p == A => {
                if self.i == 83 {
                    assert_eq!(max, 0);
                    assert_eq!(options.len(), 1);
                    self.look = Some(options[0]);
                }
                let mut cards = options;
                cards.sort_by_key(|&c| g.obj(c).card.name != if self.i == 40 { WI } else { BE });
                if self.i == 137 {
                    assert_eq!(cards.len(), 3);
                    assert!(g
                        .clone()
                        .submit(
                            p,
                            Action::PickCards {
                                cards: cards.clone()
                            }
                        )
                        .is_err());
                    cards.retain(|&c| g.obj(c).card.name != "Spined Wurm")
                }
                cards.truncate(max);
                Action::PickCards { cards }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::PayCost,
                ..
            } if p == A => Action::yes(!matches!(
                self.i,
                10 | 23 | 25 | 30 | 61 | 65 | 76 | 78 | 95 | 103
            )),
            Decision::PickOptions { min: 1, max: 1, .. } if p == A => {
                Action::PickOptions { picks: vec![0] }
            }
            _ => bot(),
        };
        submit(g, a);
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..200 {
            if done(g) {
                return;
            }
            self.idle(g)
        }
        panic!("stalled {:?}", g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn phase(&mut self, g: &mut Game, p: PlayerId, s: Step) {
        self.until(g, |g| g.active == p && g.step == s && ready(g))
    }
    fn next(&mut self, g: &mut Game) {
        self.phase(g, B, Step::Main1);
        self.phase(g, A, Step::Main1);
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, id: ObjectId) {
        self.until(g, |g| {
            g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        assert!(g.attack_candidates().contains(&id));
        submit(
            g,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(if p == A { B } else { A }))],
            },
        );
        self.settle(g);
    }
    fn hit(&mut self, g: &mut Game, id: ObjectId) {
        self.attack(g, A, id);
        self.phase(g, A, Step::Main2);
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, name: &str, t: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, Action::Pass)
        }
        let card = *g
            .player(p)
            .hand
            .iter()
            .find(|&&x| g.obj(x).card.name == name)
            .expect(name);
        submit(g, Action::cast(card, t.into_iter().collect()));
        self.settle(g);
    }
    fn use_card(&mut self, g: &mut Game, id: ObjectId, target: Option<Target>) {
        let aa = g.legal_actions(A);
        let action = aa
            .iter()
            .find(|a| match a {
                Action::Activate {
                    source, choices, ..
                } => {
                    *source == id
                        && target.is_none_or(|t| choices.targets.iter().flatten().any(|&x| x == t))
                }
                Action::ActivateMana { source, .. } => *source == id && target.is_none(),
                _ => false,
            })
            .unwrap_or_else(|| panic!("missing action for {target:?} {aa:?}"));
        submit(g, action.clone());
        self.settle(g)
    }
}

pub(super) fn check(mut g: Game, row: &Value) {
    let i = idx(row);
    let n = row["name"].as_str().unwrap();
    prepare(&mut g, row);
    let card = g.player(A).hand[0];
    let bot = practice::bot(&g, A);
    assert!(
        matches!(bot,Action::Cast{card:id,..}if id==card),
        "AI {bot:?}"
    );
    let primary=g.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if !choices.face_down&&choices.alt.is_none()&&choices.assist.is_none()&&choices.optional_costs.is_empty())).unwrap();
    if primary != bot {
        let mut clone = g.clone();
        submit(&mut clone, bot);
        Run::new(i).settle(&mut clone);
    }
    submit(&mut g, primary);
    let mut r = Run::new(i);
    let t = match i {
        0 | 26 | 31 | 37 | 41 | 72 | 73 | 93 | 100 => Some(BE),
        21 | 61 | 94 | 124 => Some(BA),
        12 | 67 => Some(WI),
        _ => None,
    };
    if let Some(t) = t {
        r.target = Some(Target::Object(find(&g, t)))
    }
    if i == 91 {
        r.target = Some(Target::Player(B))
    }
    r.settle(&mut g);
    resolved(&g, row);
    let id = find(&g, n);
    if i == 53 {
        super::super::stride_tests::passive::attached::verify(&g, 4100, n);
    }
    secondary(row);
    effect(g, row, i, n, id, r)
}
fn effect(mut g: Game, row: &Value, i: u64, n: &str, id: ObjectId, mut r: Run) {
    let own = |g: &Game| g.player(A).life;
    let opp = |g: &Game| g.player(B).life;
    let hand = |g: &Game| g.player(A).hand.len();
    let lib = |g: &Game| g.player(A).library.len();
    let has = |g: &Game, name: &str| count(g, &g.player(A).hand, name);
    let gy = |g: &Game, name: &str| count(g, &g.player(A).graveyard, name);
    let dead = |g: &Game, name: &str| count(g, &g.player(B).graveyard, name);
    let turn = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let upkeep = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Upkeep);
    let obj = |id| Some(Target::Object(id));
    let kill = |g: &mut Game, r: &mut Run, id| r.cast(g, B, "Murder", obj(id));
    let kill_bear = |g: &mut Game, r: &mut Run| {
        let b = find(g, BE);
        kill(g, r, b)
    };
    let energy = |g: &Game| g.player_counter(A, &CounterKind::Named("ENERGY".to_owned()));
    let ctr = |g: &Game, id| g.obj(id).counters.values().sum::<i32>();
    let land = |g: &mut Game, r: &mut Run| {
        r.next(g);
        let c = g.player(A).hand[0];
        submit(
            g,
            Action::PlayLand {
                card: c,
                back: false,
            },
        );
        r.settle(g)
    };
    let ally = |g: &Game| find(g, BE);
    let tapped = |g: &Game, n| g.obj(find(g, n)).tapped;
    match i {
        0 | 9 | 26 | 31 | 41 | 72 => {
            let b = ally(&g);
            assert_eq!(
                power(&g, b),
                match i {
                    0 | 31 => 4,
                    41 => 2,
                    _ => 3,
                }
            );
            if matches!(i, 0 | 9) {
                assert!(kw(&g, b, Keyword::Vigilance))
            }
            if matches!(i, 9 | 31 | 41) {
                assert!(kw(&g, b, Keyword::Flying))
            }
            if i == 26 {
                assert!(kw(&g, b, Keyword::Haste))
            }
            turn(&mut g, &mut r);
            assert_eq!(power(&g, b), 2);
            assert!(
                !kw(&g, b, Keyword::Flying)
                    && !kw(&g, b, Keyword::Vigilance)
                    && !kw(&g, b, Keyword::Haste)
            );
        }
        1 => {
            upkeep(&mut g, &mut r);
            assert_eq!(plus(&g, id), 1);
            assert_eq!(g.player(A).exile.len(), 2)
        }
        2 => {
            turn(&mut g, &mut r);
            assert_eq!(plus(&g, id), 1)
        }
        3 => {
            assert_eq!(lib(&g), 15);
            assert_eq!(has(&g, "Plains"), 1);
            assert_eq!(gy(&g, "Plains"), 2);
            assert_eq!(plus(&g, id), 0)
        }
        5 => {
            assert_eq!(power(&g, id), 2);
            turn(&mut g, &mut r);
            assert_eq!(power(&g, id), 1)
        }
        6 => assert!(kw(&g, id, Keyword::Haste)),
        7 => {
            upkeep(&mut g, &mut r);
            assert_eq!(plus(&g, id), 0);
            for q in [BA, WI] {
                assert_eq!(plus(&g, find(&g, q)), 1)
            }
        }
        8 => {
            turn(&mut g, &mut r);
            assert_eq!(own(&g), 42)
        }
        10 | 23 | 25 | 30 | 65 | 76 | 78 | 95 | 103 => {
            if i == 10 {
                assert_eq!(hand(&g), 1)
            }
            if i == 78 {
                assert_eq!(own(&g), 45)
            }
            if i == 103 {
                assert!(tapped(&g, BA));
                assert!(!tapped(&g, n))
            }
            upkeep(&mut g, &mut r);
            assert_eq!(gy(&g, n), 1);
        }
        12 | 67 => {
            assert_eq!(dead(&g, WI), 1);
            assert_eq!(g.obj(id).damage, 1)
        }
        13 => {
            assert_eq!(hand(&g), 1);
            turn(&mut g, &mut r);
            assert_eq!(hand(&g), 0);
            r.phase(&mut g, A, Step::Main1);
            assert_eq!(hand(&g), 2)
        }
        14 => {
            r.next(&mut g);
            r.hit(&mut g, id);
            assert_eq!(opp(&g), 38)
        }
        15 => {
            assert_eq!(r.arr, vec![2]);
            assert_eq!(
                g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count(),
                7
            )
        }
        16 | 99 => {
            turn(&mut g, &mut r);
            assert_eq!(gy(&g, n), 1)
        }
        17 | 38 | 68 | 108 => {
            kill(&mut g, &mut r, id);
            assert_eq!(hand(&g), 1);
            let v = &g.obj(g.player(A).hand[0]).card.name;
            if i == 38 {
                assert!(practice::printing_by_key(row["key"].as_str().unwrap())
                    .script
                    .split("Spellbook$ ")
                    .nth(1)
                    .unwrap()
                    .lines()
                    .next()
                    .unwrap()
                    .split(',')
                    .any(|x| x == v))
            } else {
                assert_eq!(
                    v,
                    match i {
                        17 => BO,
                        68 => "Plains",
                        _ => n,
                    }
                )
            }
        }
        18 => {
            turn(&mut g, &mut r);
            assert!(g.battlefield.contains(&id));
            r.phase(&mut g, A, Step::Main1);
            turn(&mut g, &mut r);
            assert_eq!(has(&g, n), 1)
        }
        20 => {
            kill(&mut g, &mut r, id);
            assert_eq!(count(&g, &g.player(A).exile, n), 1);
            for q in [CW, "Suntail Hawk"] {
                find(&g, q);
            }
        }
        21 | 94 => {
            assert!(tapped(&g, BA));
            if i == 94 {
                assert_eq!(ctr(&g, find(&g, BA)), 1)
            }
            turn(&mut g, &mut r);
            assert!(tapped(&g, BA));
            r.next(&mut g);
            turn(&mut g, &mut r);
            assert!(!tapped(&g, BA))
        }
        24 => {
            assert_eq!(dead(&g, WI), 1);
            assert_eq!(g.obj(ally(&g)).damage, 1);
            assert_eq!(g.obj(find(&g, ME)).damage, 0)
        }
        27 => {
            assert_eq!(gy(&g, BE), 1);
            kill(&mut g, &mut r, id);
            assert_eq!(count(&g, &g.player(A).exile, n), 1)
        }
        29 => assert_eq!(has(&g, AN), 1),
        32 | 98 => {
            upkeep(&mut g, &mut r);
            assert_eq!(has(&g, n), 1)
        }
        33 => {
            assert_eq!(energy(&g), 2);
            r.next(&mut g);
            assert_eq!(energy(&g), 1);
            assert!(!g.obj(id).tapped)
        }
        34 => {
            assert_eq!(power(&g, id), 2);
            upkeep(&mut g, &mut r);
            assert_eq!(hand(&g), 0);
            assert_eq!(g.player(B).graveyard.len(), 1);
            assert_eq!(power(&g, id), 2)
        }
        35 => assert_eq!(has(&g, "Veteran Armorsmith"), 4),
        37 | 73 | 100 => {
            assert_eq!(has(&g, BE), 1);
            assert_eq!(plus(&g, id), if i == 73 { 1 } else { 0 })
        }
        39 => assert_eq!(has(&g, BE), 1),
        40 => {
            assert_eq!(g.player(A).exile.len(), 1);
            assert_eq!(count(&g, &g.player(B).exile, BA), 1);
            kill(&mut g, &mut r, id);
            assert_eq!(count(&g, &g.player(B).hand, BA), 1);
            assert_eq!(hand(&g), 1)
        }
        43 => {
            r.hit(&mut g, id);
            assert_eq!(opp(&g), 35);
            assert_eq!(hand(&g), 1)
        }
        44 | 71 | 77 | 88 | 96 => assert_eq!(
            own(&g),
            match i {
                44 => 42,
                71 => 37,
                77 | 88 => 44,
                _ => 43,
            }
        ),
        45 => {
            assert_eq!(has(&g, "Plains"), 1);
            assert_eq!(gy(&g, "Lightning Bolt"), 1)
        }
        46 | 59 => {
            r.next(&mut g);
            let pool = &g.player(A).pool;
            assert_eq!(
                pool.counts(),
                if i == 46 {
                    [0, 0, 0, 0, 2, 0]
                } else {
                    [1, 1, 1, 1, 1, 0]
                }
            );
            if i == 59 {
                assert_eq!(pool.free_counts(), [0; 6])
            }
        }
        47 => assert!(tapped(&g, WI) && tapped(&g, BA) && !tapped(&g, n)),
        48 => {
            r.until(&mut g, |g| {
                g.step == Step::Upkeep && g.active == A && !g.stack.is_empty()
            });
            let mut hit = false;
            while !ready(&g) {
                let p = g.pending().player().unwrap();
                let ev = g.submit(p, Action::Pass).unwrap();
                hit|=ev.iter().any(|e|matches!(e,mtg_engine::Event::Revealed{player,cards} if *player==A&&cards.len()==1&&g.player(A).hand.contains(&cards[0])))
            }
            assert!(hit)
        }
        50 | 56 | 57 | 60 | 86 | 87 | 104 | 116 | 118 | 133 => {
            kill_bear(&mut g, &mut r);
            if matches!(i, 87 | 104 | 116) {
                let b = find(&g, WI);
                kill(&mut g, &mut r, b)
            }
            if matches!(i, 56 | 57 | 60) {
                turn(&mut g, &mut r)
            }
            match i {
                50 | 57 | 86 => assert_eq!(r.arr, vec![1]),
                56 | 60 | 87 | 104 => {
                    assert_eq!(plus(&g, id), 1);
                    if i == 104 {
                        assert_eq!(tok(&g, "Treasure"), 1)
                    }
                }
                116 | 133 => assert_eq!(hand(&g), 1),
                118 => {
                    assert_eq!((own(&g), opp(&g)), (41, 39));
                    kill(&mut g, &mut r, id);
                    assert_eq!((own(&g), opp(&g)), (42, 38))
                }
                _ => unreachable!(),
            }
        }
        52 | 53 => {
            upkeep(&mut g, &mut r);
            if i == 52 {
                assert_eq!(gy(&g, "Lightning Bolt"), 1)
            } else {
                assert_eq!(own(&g), 39)
            }
        }
        54 => {
            let other = g.player(A).graveyard[0];
            r.target = obj(other);
            kill(&mut g, &mut r, id);
            assert_eq!(g.obj(g.player(A).library[0]).card.name, CW)
        }
        55 => {
            assert_eq!(gy(&g, BO), 1);
            assert_eq!(dead(&g, BO), 1)
        }
        58 => {
            turn(&mut g, &mut r);
            assert_eq!(hand(&g), 0);
            r.phase(&mut g, A, Step::Main1);
            turn(&mut g, &mut r);
            assert_eq!(hand(&g), 2)
        }
        61 => {
            assert_eq!(count(&g, &g.player(B).exile, BA), 1);
            turn(&mut g, &mut r);
            find(&g, BA);
        }
        62 => {
            assert_eq!(energy(&g), 2);
            turn(&mut g, &mut r);
            assert_eq!(energy(&g), 0);
            assert!(g.battlefield.contains(&id));
            r.phase(&mut g, A, Step::Main1);
            turn(&mut g, &mut r);
            assert_eq!(gy(&g, n), 1)
        }
        63 => {
            r.hit(&mut g, id);
            assert_eq!(ctr(&g, id), 1);
            turn(&mut g, &mut r);
            assert_eq!(opp(&g), 36)
        }
        64 => {
            r.next(&mut g);
            r.hit(&mut g, id);
            turn(&mut g, &mut r);
            assert_eq!(plus(&g, id), 1);
            assert_eq!(hand(&g), 2)
        }
        66 => {
            assert_eq!(dead(&g, WI), 1);
            assert_eq!(gy(&g, BE), 1)
        }
        69 => {
            kill(&mut g, &mut r, id);
            assert_eq!(tok(&g, "Food"), 1)
        }
        70 => {
            let b = find(&g, BA);
            assert_eq!(power(&g, b), 1);
            r.next(&mut g);
            assert_eq!(power(&g, b), 4)
        }
        74 => assert_eq!(has(&g, "Plains"), 1),
        75 => {
            kill(&mut g, &mut r, id);
            assert_eq!(tok(&g, "Pest"), 2);
            r.next(&mut g);
            let t = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
            r.hit(&mut g, t);
            assert_eq!(own(&g), 41)
        }
        79 => {
            land(&mut g, &mut r);
            let b = ally(&g);
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(b, Target::Player(B)), (id, Target::Player(B))],
                },
            );
            r.settle(&mut g);
            assert_eq!(power(&g, b), 3);
            turn(&mut g, &mut r);
            assert_eq!(power(&g, b), 2)
        }
        80 => {
            kill(&mut g, &mut r, id);
            assert!(kw(&g, ally(&g), Keyword::Flying))
        }
        82 | 106 => assert_eq!(has(&g, "Shock"), 1),
        83 => {
            assert_eq!(r.look, Some(*g.player(B).library.last().unwrap()));
            assert_eq!(g.player(B).library.len(), 22)
        }
        84 | 130 => assert_eq!(hand(&g), 1),
        85 => assert_eq!(plus(&g, id), 2),
        89 => {
            find(&g, CW);
        }
        90 => {
            upkeep(&mut g, &mut r);
            assert_eq!(has(&g, AN), 1)
        }
        91 => assert_eq!(g.player(B).hand.len(), 2),
        92 | 97 => {
            let t = if i == 92 { ally(&g) } else { id };
            let p = power(&g, t);
            r.phase(&mut g, A, Step::BeginCombat);
            assert_eq!(power(&g, t), p + 1);
            turn(&mut g, &mut r);
            if i == 92 {
                assert_eq!(plus(&g, t), 1);
                assert!(!kw(&g, t, Keyword::Flying))
            } else {
                assert_eq!(power(&g, t), p)
            }
        }
        93 => {
            assert_eq!(count(&g, &g.player(A).exile, BE), 1);
            turn(&mut g, &mut r);
            find(&g, BE);
        }
        101 => {
            r.next(&mut g);
            r.hit(&mut g, id);
            assert_eq!(lib(&g), 14);
            assert_eq!(g.player(A).graveyard.len(), 3);
            assert_eq!(tok(&g, "Zombie"), 1)
        }
        102 => {
            assert_eq!(energy(&g), 3);
            r.next(&mut g);
            r.hit(&mut g, id);
            assert_eq!(plus(&g, id), 1);
            assert_eq!(energy(&g), 0)
        }
        105 => {
            assert!(g
                .battlefield
                .iter()
                .any(|&o| o != id && g.obj(o).controller == A && !g.obj(o).tapped));
            turn(&mut g, &mut r);
            assert!(g
                .battlefield
                .iter()
                .all(|&o| o == id || g.obj(o).controller != A || g.obj(o).tapped))
        }
        107 => {
            upkeep(&mut g, &mut r);
            assert_eq!(g.card_view(id).toughness, Some(3))
        }
        109 => assert_eq!(dead(&g, AN), 1),
        111 => {
            assert_eq!(lib(&g), 17);
            find(&g, "Plains");
        }
        113 | 141 | 142 => {
            let b = ally(&g);
            assert_eq!(power(&g, b), if i == 141 { 5 } else { 4 });
            kill_bear(&mut g, &mut r);
            if i == 113 {
                assert_eq!(has(&g, n), 1)
            } else {
                assert_eq!(tok(&g, if i == 141 { "Elephant" } else { "Griffin" }), 1)
            }
        }
        114 => {
            let mut fewer = row["fixture"].clone();
            fewer["players"][0]["hand"] = json!([]);
            fewer["players"][0]["battlefield"] = json!([n, "Plains", "Plains"]);
            fewer["players"][1]["battlefield"] = json!(["Island"]);
            let mut db = practice::catalog_db(&[]);
            let mut h =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(fewer).unwrap())
                    .unwrap();
            let mut q = Run::new(114);
            upkeep(&mut h, &mut q);
            assert_eq!(hand(&h), 0);
            upkeep(&mut g, &mut r);
            assert_eq!(hand(&g), 3);
            assert_eq!(lib(&g), 15);
        }
        115 => assert_eq!(dead(&g, BA), 1),
        117 => {
            upkeep(&mut g, &mut r);
            assert_eq!(tok(&g, "Faerie"), 1);
            assert_eq!(own(&g), 39)
        }
        119 | 121 | 123 => {
            land(&mut g, &mut r);
            match i {
                119 => assert_eq!(g.player(A).pool.units().len(), 1),
                121 => assert_eq!(hand(&g), 1),
                _ => assert_eq!(tok(&g, "Treasure") + tok(&g, "Food"), 1),
            }
        }
        120 => {
            let land = find(&g, "Evolving Wilds");
            r.use_card(&mut g, land, None);
            assert_eq!(tok(&g, "Elemental"), 1)
        }
        122 => {
            assert_eq!(plus(&g, id), 4);
            upkeep(&mut g, &mut r);
            assert_eq!(tok(&g, "Saproling"), 4)
        }
        124 => assert_eq!(count(&g, &g.player(B).hand, BA), 1),
        125 => {
            r.next(&mut g);
            assert_eq!(has(&g, "Shock"), 1);
            r.cast(&mut g, A, "Shock", Some(Target::Player(B)));
            assert_eq!(power(&g, id), 8);
            turn(&mut g, &mut r);
            assert_eq!(power(&g, id), 4)
        }
        126 => {
            r.next(&mut g);
            assert_eq!((own(&g), opp(&g)), (39, 39))
        }
        127 => {
            r.target = Some(Target::Player(A));
            kill(&mut g, &mut r, id);
            assert_eq!((own(&g), hand(&g)), (38, 2))
        }
        128 => {
            kill(&mut g, &mut r, id);
            upkeep(&mut g, &mut r);
            assert_eq!(has(&g, n), 1)
        }
        129 => {
            r.next(&mut g);
            r.hit(&mut g, id);
            turn(&mut g, &mut r);
            assert_eq!(plus(&g, id), 1)
        }
        131 => {
            r.next(&mut g);
            assert_eq!(own(&g), 40);
            turn(&mut g, &mut r);
            assert_eq!(own(&g), 38)
        }
        132 => {
            r.target = obj(g.player(A).graveyard[0]);
            kill(&mut g, &mut r, id);
            assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, CW)
        }
        134 => assert_eq!(dead(&g, BO), 1),
        135 => {
            upkeep(&mut g, &mut r);
            assert_eq!(own(&g), 42)
        }
        137 => {
            kill(&mut g, &mut r, id);
            find(&g, BE);
            find(&g, BA);
            assert_eq!(count(&g, &g.battlefield, "Spined Wurm"), 0)
        }
        138 => {
            r.target = obj(find(&g, BA));
            kill(&mut g, &mut r, id);
            assert_eq!(dead(&g, BA), 1)
        }
        139 => assert_eq!(count(&g, &g.player(B).exile, BA), 1),
        140 => {
            r.next(&mut g);
            assert_eq!(hand(&g), 2)
        }
        143 => {
            assert_eq!(r.arr, vec![3]);
            let t = find(&g, WI);
            r.cast(&mut g, B, "Shock", obj(t));
            kill_bear(&mut g, &mut r);
            kill(&mut g, &mut r, id);
            assert_eq!(hand(&g), 3)
        }
        4 => {
            r.phase(&mut g, A, Step::BeginCombat);
            assert_eq!(plus(&g, id), 0)
        }
        22 | 28 | 36 | 42 | 49 | 110 => assert_eq!(hand(&g), 0),
        11 | 19 | 51 | 81 | 112 | 136 => assert!(g.battlefield.contains(&id)),
        _ => unreachable!(),
    }
}

fn secondary(row: &Value) {
    let i = idx(row);
    let n = row["name"].as_str().unwrap();
    let mut hand = Vec::new();
    let mut field = vec![
        "Swamp", "Swamp", "Mountain", "Mountain", "Island", "Island", "Island", "Forest", "Forest",
        "Forest", "Plains", "Plains", "Plains",
    ];
    let mut gy = Vec::new();
    let mut op = Vec::new();
    let mut lib = vec!["Forest"; 12];
    let mut in_hand = false;
    let target = match i {
        22 => "Chandra, Flame's Catalyst",
        28 => "Domri, City Smasher",
        36 => "Vivien, Nature's Avenger",
        42 => "Garruk, Savage Herald",
        49 => "Ajani, Inspiring Leader",
        110 => "Mu Yanling, Celestial Wind",
        _ => "",
    };
    match i {
        114 => op.extend(["Island"; 10]),
        3 => {
            lib = vec!["Island"; 12];
            in_hand = true
        }
        4 => field.push("Ajani, Inspiring Leader"),
        6 => {
            gy.push(n);
            hand.push("Swamp")
        }
        11 => {
            gy.push(BE);
            hand.push("Raise Dead")
        }
        19 | 112 | 136 => hand.push(ME),
        22 | 28 | 36 | 42 | 49 | 110 => {
            lib[1] = target;
            in_hand = true
        }
        43 => op.push(CW),
        51 => {
            hand.push("Divination");
            gy.push(CW)
        }
        81 => {
            gy.push(n);
            hand.push(AN)
        }
        _ => return,
    }
    if in_hand {
        hand.insert(0, n)
    } else if !gy.contains(&n) {
        field.push(n)
    }
    // The search cares only about the exact name. Supply the named planeswalkers
    // independently of their admission status; no loyalty actions are exercised.
    let def = format!(
        "Name:{}\nManaCost:4 W W\nTypes:Legendary Planeswalker {}\nLoyalty:4",
        if target == "" {
            "Ajani, Inspiring Leader"
        } else {
            target
        },
        match i {
            22 => "Chandra",
            28 => "Domri",
            36 => "Vivien",
            42 => "Garruk",
            110 => "Yanling",
            _ => "Ajani",
        }
    );
    let mut db = practice::catalog_db(&[&def]);
    let st = json!({"name":"extra","players":[{"hand":hand,"battlefield":field,"library":lib,"graveyard":gy},{"hand":["Murder"],"battlefield":([op,vec!["Swamp";3]].concat()),"library":["Plains","Island"]}],"start":{"turn":5,"phase":"main1","active":0}});
    let mut g = mtg_engine::scenario::build(&mut db, &serde_json::from_value(st).unwrap()).unwrap();
    let mut r = Run::new(i);
    let cast = |g: &mut Game, r: &mut Run, v| r.cast(g, A, v, None);
    match i {
        114 => {
            assert_eq!(
                field.len() - 1,
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == B)
                    .count()
            );
            r.phase(&mut g, A, Step::Upkeep);
            assert_eq!(g.player(A).hand.len(), 0)
        }
        3 => {
            cast(&mut g, &mut r, n);
            assert_eq!(plus(&g, find(&g, n)), 1);
            assert_eq!(g.player(A).graveyard.len(), 3)
        }
        4 => {
            r.phase(&mut g, A, Step::BeginCombat);
            assert_eq!(plus(&g, find(&g, n)), 1)
        }
        6 => {
            let c = g.player(A).hand[0];
            submit(
                &mut g,
                Action::PlayLand {
                    card: c,
                    back: false,
                },
            );
            r.settle(&mut g);
            find(&g, n);
        }
        11 => {
            let t = g.player(A).graveyard[0];
            r.cast(&mut g, A, "Raise Dead", Some(Target::Object(t)));
            assert_eq!(plus(&g, find(&g, n)), 1)
        }
        19 | 112 | 136 => {
            cast(&mut g, &mut r, ME);
            assert_eq!(g.player(A).hand.len(), 1);
            if i == 136 {
                r.phase(&mut g, A, Step::Upkeep);
                assert_eq!(r.arr, vec![1])
            }
        }
        22 | 28 | 36 | 42 | 49 | 110 => {
            cast(&mut g, &mut r, n);
            assert_eq!(count(&g, &g.player(A).hand, target), 1)
        }
        43 => {
            let id = find(&g, n);
            let b = find(&g, CW);
            r.attack(&mut g, A, id);
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(b, id)],
                },
            );
            r.phase(&mut g, A, Step::Main2);
            assert_eq!(plus(&g, id), 1)
        }
        51 => {
            cast(&mut g, &mut r, "Divination");
            let t = find(&g, n);
            assert_eq!(plus(&g, t), 1);
            r.cast(&mut g, B, "Murder", Some(Target::Object(t)));
            find(&g, CW);
        }
        81 => {
            cast(&mut g, &mut r, AN);
            assert_eq!(count(&g, &g.player(A).hand, n), 1)
        }
        _ => unreachable!(),
    }
}

fn assist(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    use super::super::{card, views, LibraryMemory};
    use practice::Answer;
    let n = row["name"].as_str().unwrap();
    let key = row["key"].as_str().unwrap();
    let id = g.player(A).hand[0];
    let mut ids = practice::Printings::default();
    ids.set_fixture(id, key);
    let mut sel = Selection::default();
    for step in 0..2 {
        let m = practice::menu(&g, &sel, false).unwrap();
        let pos=m.choices.iter().position(|c|if step==0{c.key==format!("card:{}",id.0+1)}else{matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.assist==Some(B))}).unwrap();
        let seq = frames.len() + 1;
        let mut view = views(
            &g,
            &ids,
            &LibraryMemory::default(),
            "Constructed",
            1,
            true,
            &sel,
        )
        .remove(0);
        let options = m
            .choices
            .iter()
            .map(|c| {
                let mut o = json!({"id":c.key,"label":c.label});
                if let Answer::Submit(Action::Cast { choices, .. }) = &c.answer {
                    if choices.assist.is_some() {
                        o["faceKind"] = json!("alternative")
                    } else {
                        o["castingFace"] = card(&g, &ids, &g.card_view_for(id, A), "Hand")
                    }
                }
                o
            })
            .collect::<Vec<_>>();
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options,"requestId":seq});
        if step == 1 {
            req["sourceCardId"] = json!(id.0 + 1);
            req["sourceCard"] = card(&g, &ids, &g.card_view_for(id, A), "Hand");
        }
        let op = if step == 1 { "mode" } else { "cast" };
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"key":key,"option":m.choices[pos].key,"operation":op}}));
        if let Some(v) = replies.get(seq - 1) {
            assert_eq!(v["name"], n);
            assert_eq!(v["seq"], seq);
            assert_eq!(v["key"], key);
            assert_eq!(v["error"], "");
            assert_eq!(v["calls"], 1);
            assert_eq!(v["index"], pos);
        }
        match m.choices[pos].answer.clone() {
            Answer::HandMenu(Some(s)) => {
                assert_eq!(s, id);
                sel.hand_menu = Some(s)
            }
            Answer::Submit(a) => {
                submit(&mut g, a);
                assert!(matches!(
                    g.pending(),
                    Decision::PickNumber {
                        player: B,
                        purpose: mtg_engine::decision::Purpose::Assist,
                        ..
                    }
                ));
                let mut r = Run::new(106);
                submit(&mut g, Action::PickNumber { n: 2 });
                r.settle(&mut g);
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&x| g.obj(x).controller == B && g.obj(x).tapped)
                        .count(),
                    2
                );
                assert_eq!(count(&g, &g.player(A).hand, "Shock"), 1);
                find(&g, n);
                return;
            }
            _ => panic!("invalid branch {n}"),
        }
    }
    panic!("missing {n}")
}
