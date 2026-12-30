//! Batch 189. Replay the cast and all prompt choices before exercising the trigger.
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
    matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}, {e:?}"));
}
pub(super) fn prepare(_g: &mut Game, _row: &Value) {}
pub(super) fn pick(
    _g: &Game,
    _row: &Value,
    _m: &practice::Menu,
    _sel: &Selection,
) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let n = row["name"].as_str().unwrap();
    let id = find(g, n);
    assert_eq!(g.obj(id).controller, A);
    assert!(g.obj(id).moved_from.is_some());
}
struct Run {
    i: u64,
    target: Option<Target>,
    arr: Vec<usize>,
    picks: usize,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,
            arr: vec![],
            picks: 0,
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
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            Decision::Arrange { cards, .. } => {
                self.arr.push(cards.len());
                bot()
            }
            Decision::PickTargets { options, max, .. } if p == A => {
                let ai = bot();
                self.picks += 1;
                if let Some(t) = self.target.filter(|x| options.contains(x)) {
                    Action::PickTargets { targets: vec![t] }
                } else if matches!(self.i, 22 | 30 | 33 | 38 | 43 | 94 | 102) {
                    Action::PickTargets {
                        targets: options.into_iter().take(max).collect(),
                    }
                } else {
                    ai
                }
            }
            Decision::PickCards { options, max, .. }
                if p == A
                    && matches!(
                        self.i,
                        1 | 6
                            | 9
                            | 20
                            | 21
                            | 22
                            | 28
                            | 33
                            | 34
                            | 37
                            | 43
                            | 45
                            | 50
                            | 51
                            | 55
                            | 62
                            | 64
                            | 68
                            | 69
                            | 73
                            | 76
                            | 82
                            | 87
                            | 88
                            | 102
                    ) =>
            {
                let mut cards = options;
                cards.sort_by_key(|&x| g.obj(x).card.name != WI);
                cards.truncate(max);
                Action::PickCards { cards }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } if p == A => Action::PickOptions {
                picks: vec![usize::from(self.i == 43)],
            },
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
    let i = row["seq"].as_u64().unwrap() - 3081;
    let n = row["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card:id,..}if card==id),
        "expected cast got {ai:?}"
    );
    submit(&mut g, ai);
    let mut r = Run::new(i);
    if i == 66 {
        r.target = Some(Target::Object(find(&g, BE)));
    }
    r.settle(&mut g);
    resolved(&g, row);
    let id = find(&g, n);
    let spell = g.obj(id).moved_from.unwrap();
    assert_eq!(g.obj(spell).moved_from, Some(card));
    effect(g, row, i, n, id, r);
}
fn effect(mut g: Game, row: &Value, i: u64, n: &str, id: ObjectId, mut r: Run) {
    let obj = |id| Some(Target::Object(id));
    let opp = Some(Target::Player(B));
    if i == 75 {
        assert_eq!(tok(&g, "Clue"), 1)
    }
    if matches!(i, 12 | 28 | 35 | 46 | 66 | 76) {
        let fixture = json!({"name":"play","players":[{"life":30,"hand":[],"battlefield":[n,"Gigantosaurus"],"library":vec!["Island";10]},{"life":30,"hand":[],"battlefield":[],"library":vec!["Island";10]}],"start":{"turn":5,"active":0,"phase":"main1"}});
        let mut db = practice::catalog_db(&[]);
        let mut v = mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap())
            .unwrap();
        let vehicle = find(&v, n);
        let helper = find(&v, "Gigantosaurus");
        assert!(!v.is_creature(vehicle));
        let mut test = Run::new(i);
        test.use_card(&mut v, vehicle, None);
        assert!(v.obj(helper).tapped && v.is_creature(vehicle));
        test.phase(&mut v, B, Step::Main1);
        assert!(!v.is_creature(vehicle));
    }
    match i {
        0 | 83 => {
            assert_eq!(power(&g, id), 2);
            r.next(&mut g);
            assert_eq!(power(&g, id), 3);
            if i == 0 {
                assert_eq!(g.player(B).life, 29)
            } else {
                r.hit(&mut g, id);
                assert_eq!(power(&g, id), 4)
            }
        }
        1 => {
            let before = find(&g, BE);
            r.phase(&mut g, B, Step::Main1);
            assert_ne!(before, find(&g, BE));
            assert!(g.player(A).exile.is_empty())
        }
        2 | 29 | 44 | 50 | 51 | 52 => {
            let who = g.obj(id).attached_to.unwrap();
            let p = g.obj(who).controller;
            assert_eq!(p, A);
            if i == 44 {
                assert!(kw(&g, who, Keyword::Flying));
                assert_eq!(power(&g, who), 5)
            }
            r.hit(&mut g, who);
            match i {
                44 => assert_eq!(g.player(B).hand.len(), 1),
                50 => assert_eq!(count(&g, &g.player(A).hand, WI), 1),
                51 => {
                    assert_eq!(g.player(A).library.len(), 23);
                    assert_eq!(count(&g, &g.battlefield, "Forest"), 2)
                }
                _ => assert_eq!(g.player(A).hand.len(), 1),
            }
        }
        7 => assert_eq!(count(&g, &g.player(B).exile, BA), 1),
        8 => {
            assert_eq!(power(&g, id), 1);
            r.next(&mut g);
            assert_eq!(g.player(A).graveyard.len(), 3);
            assert_eq!(g.player(A).library.len(), 21)
        }
        9 => {
            r.next(&mut g);
            assert_eq!(g.player(A).graveyard.len(), 2);
            assert_eq!(g.player(A).hand.len(), 3)
        }
        13 => assert!(g.obj(id).tapped),
        18 | 31 | 60 | 75 | 78 => {}
        20 => {
            r.next(&mut g);
            assert_eq!(g.player(A).life, 31)
        }
        25 => {
            let land = g.obj(id).attached_to.unwrap();
            assert_eq!(g.obj(land).controller, A);
            r.use_card(&mut g, land, None);
            assert_eq!(g.player(A).pool.counts().iter().sum::<u32>(), 3)
        }
        26 | 63 => {
            let t = find(&g, BA);
            assert_eq!(g.obj(t).controller, A);
            r.next(&mut g);
            if i == 26 {
                assert_eq!(g.obj(t).controller, B);
                assert!(g.player(A).graveyard.len() > 0)
            } else {
                assert_eq!(power(&g, t), 3)
            }
        }
        27 => {
            assert_eq!(g.player(B).hand.len(), 2);
            assert_eq!(tok(&g, "Clue"), 1)
        }
        30 => {
            assert_eq!(g.player(B).graveyard.len(), 2);
            assert_eq!(g.obj(id).damage, 6)
        }
        34 | 37 => {
            assert_eq!(count(&g, &g.player(A).exile, WI), 1);
            if i == 34 {
                assert_eq!(tok(&g, "Zombie"), 1)
            } else {
                assert_eq!(g.player(A).life, 32)
            }
        }
        35 | 46 | 67 => {
            let ally = find(&g, BE);
            r.target = obj(ally);
            r.attack(&mut g, A, ally);
            match i {
                35 => {
                    assert_eq!(g.player(A).library.len(), 23);
                    assert_eq!(g.player(A).graveyard.len(), 1)
                }
                46 => {
                    assert!(kw(&g, ally, Keyword::Deathtouch));
                    assert!(!g.obj(ally).tapped);
                    assert_eq!(power(&g, ally), 3)
                }
                _ => {
                    r.phase(&mut g, B, Step::Main1);
                    r.phase(&mut g, A, Step::Main1);
                    r.attack(&mut g, A, id);
                    assert!(kw(&g, ally, Keyword::Indestructible));
                    assert_eq!(plus(&g, ally), 1)
                }
            }
        }
        38 => assert_eq!(count(&g, &g.player(B).graveyard, "Memnite"), 1),
        62 => {
            let mut fx = row["fixture"].clone();
            fx["players"][0]["library"] = json!(vec![BE; 10]);
            let mut db = practice::catalog_db(&[]);
            let mut alt =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
            r.cast(&mut alt, A, n, None);
            assert_eq!(plus(&alt, find(&alt, n)), 1);
            assert_eq!(alt.player(A).graveyard.len(), 3);
            assert_eq!(g.player(A).library.len(), 21);
            assert_eq!(g.player(A).graveyard.len(), 2);
            assert_eq!(g.player(A).hand.len(), 1)
        }
        66 => {
            let ally = find(&g, BE);
            assert_eq!(power(&g, ally), 4);
            r.phase(&mut g, B, Step::Main1);
            assert_eq!(power(&g, ally), 2)
        }
        68 => {
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(tok(&g, "Soldier"), 1);
            assert_eq!(power(&g, id), 2)
        }
        69 => {
            r.next(&mut g);
            assert_eq!(plus(&g, find(&g, BE)), 1);
            assert_eq!(count(&g, &g.player(A).exile, "Island"), 1)
        }
        79 => {
            r.phase(&mut g, B, Step::Main1);
            assert_eq!(count(&g, &g.player(A).graveyard, n), 1)
        }
        82 => {
            assert_eq!(count(&g, &g.player(A).hand, BE), 1);
            assert_eq!(r.arr, vec![2])
        }
        102 => {
            assert!(!g.player(A).exile.is_empty())
        }
        103 => {
            assert_eq!(tok(&g, "Food"), 3);
            r.use_card(&mut g, id, None);
            assert_eq!(g.player(A).pool.counts()[5], 3)
        }
        _ => {}
    }
    if matches!(
        i,
        1 | 2
            | 7
            | 8
            | 9
            | 20
            | 25
            | 26
            | 27
            | 29
            | 30
            | 34
            | 35
            | 37
            | 38
            | 44
            | 46
            | 50
            | 51
            | 52
            | 62
            | 63
            | 66
            | 67
            | 68
            | 69
            | 79
            | 82
            | 83
            | 103
            | 0
    ) {
        return;
    }
    let mut h = vec!["Forest", "Island"];
    let mut extra = vec![];
    let mut oppboard = vec![];
    let mut grave = vec![];
    let mut he = vec!["Plains"; 3];
    let mut gyb = vec![];
    let mut lib = vec!["Island"; 24];
    match i {
        4 | 5 | 10 | 19 | 36 | 40 | 71 | 87 | 95 | 98 | 118 => h.push("Shock"),
        6 => grave = vec![WI, "Island", "Shock", "Memnite"],
        12 | 31 | 58 | 60 | 75 | 78 => h.push("Divination"),
        13 | 43 | 93 | 101 => h.push("Memnite"),
        14 => {
            h.push("Revitalize");
            grave.push(WI)
        }
        16 => h.push("Raise the Alarm"),
        22 | 65 | 81 | 114 | 115 => he.push("Murder"),
        80 => he.push("Giant Growth"),
        28 | 76 => extra.push(BA),
        32 | 96 => he.push("Ancestral Recall"),
        41 | 59 | 99 => {
            h.push("Raise Dead");
            grave.push(WI)
        }
        42 | 47 => h.push("Wandering Ones"),
        49 => h.push("Street Wraith"),
        54 => h.push("Rumbling Baloth"),
        57 => h.extend(["Wandering Ones", "Shock"]),
        70 | 72 | 74 => {
            h.push("Giant Growth");
            grave.push(WI)
        }
        73 => h.extend(["Wandering Ones", "Shock"]),
        77 => h.push(BE),
        85 => h.extend(["Suntail Hawk", "Wandering Ones"]),
        88 | 94 | 106 => grave.push(WI),
        104 => h.push("Suntail Hawk"),
        109 | 113 => h.push(WI),
        110 | 117 => h.push("Watchwolf"),
        111 => h.push("Ardent Soldier"),
        112 => {
            h.push("Dark Ritual");
            gyb.push(BA)
        }
        _ => {}
    }
    if matches!(i, 10 | 14 | 39 | 57 | 61 | 71 | 73 | 97 | 102 | 104 | 116) {
        oppboard.push(BA)
    }
    if matches!(
        i,
        18 | 31 | 42 | 60 | 65 | 70 | 72 | 74 | 81 | 86 | 94 | 109 | 113
    ) {
        extra.push(BE)
    }
    if matches!(i, 22 | 33 | 43) {
        h.push("Simic Initiate")
    }
    if i == 87 {
        h.push(WI);
        lib[2] = BE
    }
    if i == 92 {
        lib[1] = WI
    }

    if i == 19 {
        extra.push(BE)
    }
    if i == 89 {
        lib = vec!["Island"; 36]
    }
    if i == 111 {
        h.push("Ardent Soldier")
    }
    let mut lands = vec![
        "Swamp", "Swamp", "Island", "Island", "Mountain", "Mountain", "Forest", "Forest", "Plains",
        "Plains",
    ];
    lands.push(n);
    lands.extend(extra);
    let mut opp_lands = vec!["Swamp", "Swamp", "Forest", "Island"];
    opp_lands.extend(oppboard);
    let fixture = json!({"name":"play","players":[{"life":30,"hand":h,"battlefield":lands,"graveyard":grave,"library":lib},{"life":30,"hand":he,"battlefield":opp_lands,"graveyard":gyb,"library":vec!["Island";24]}],"start":{"turn":5,"active":0,"phase":"main1"}});
    let mut db = practice::catalog_db(&[]);
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap()).unwrap();
    let id = find(&g, n);
    let mut r = Run::new(i);
    let ally = |g: &Game| find(g, BE);
    let enemy = |g: &Game| find(g, BA);
    let shock = |r: &mut Run, g: &mut Game| r.cast(g, A, "Shock", opp);
    let hand = |g: &Game| g.player(A).hand.len();
    let cards = |g: &Game| g.player(A).library.len();
    let life = |g: &Game| g.player(A).life;
    let opphp = |g: &Game| g.player(B).life;
    let grave_size = |g: &Game| g.player(A).graveyard.len();
    let tap = |g: &Game| g.obj(id).tapped;
    let mana = |g: &Game| g.player(A).pool.counts().iter().sum::<u32>();
    match i {
        3 => {
            r.hit(&mut g, id);
            assert_eq!(
                (
                    hand(&g),
                    g.player(B).hand.len(),
                    grave_size(&g),
                    g.player(B).graveyard.len()
                ),
                (7, 7, 2, 3)
            )
        }
        4 => {
            let p = power(&g, id);
            shock(&mut r, &mut g);
            assert_eq!(tok(&g, "Treasure"), 1);
            assert_eq!(power(&g, id), p + 1)
        }
        5 => {
            r.target = opp;
            shock(&mut r, &mut g);
            assert_eq!((opphp(&g), hand(&g), cards(&g)), (27, 3, 23))
        }
        6 => {
            assert_eq!(power(&g, id), 4);
            r.hit(&mut g, id);
            assert_eq!(r.arr, vec![3])
        }
        10 | 71 => {
            let e = enemy(&g);
            r.target = obj(e);
            let p = power(&g, id);
            shock(&mut r, &mut g);
            if i == 10 {
                assert_eq!(power(&g, id), p + 1);
                assert!(g.obj(e).tapped);
                r.phase(&mut g, B, Step::Main1);
                assert!(g.obj(e).tapped);
                assert_eq!(power(&g, id), p)
            } else {
                r.attack(&mut g, A, id);
                r.until(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. }) || g.step == Step::Main2
                });
                assert!(g
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(e, id)]
                        }
                    )
                    .is_err())
            }
        }
        11 | 15 | 17 | 21 | 24 | 45 | 48 | 53 | 56 | 64 | 88 => {
            r.hit(&mut g, id);
            let b = g.player(B);
            match i {
                11 => assert_eq!(b.hand.len(), 1),
                15 | 21 | 53 | 56 => assert_eq!((b.hand.len(), b.graveyard.len()), (2, 1)),
                17 => assert_eq!((b.hand.len(), hand(&g)), (2, 3)),
                24 => assert_eq!(hand(&g), 3),
                45 => assert_eq!((b.hand.len(), b.exile.len()), (2, 1)),
                48 => assert_eq!((hand(&g), life(&g)), (3, 31)),
                64 => assert_eq!((hand(&g), cards(&g), grave_size(&g)), (2, 22, 2)),
                88 => assert_eq!(count(&g, &g.player(A).hand, WI), 1),
                _ => unreachable!(),
            }
        }
        12 | 31 | 60 | 75 | 78 => {
            let p = g.card_view(id).power;
            r.target = obj(id);
            r.cast(&mut g, A, "Divination", None);
            assert_eq!(cards(&g), 22);
            match i {
                12 => {
                    assert_eq!(tok(&g, "Thopter"), 1);
                    let t = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
                    assert!(kw(&g, t, Keyword::Flying));
                    assert_eq!(power(&g, t), 1)
                }
                31 | 78 => assert_eq!(plus(&g, id), 1),
                60 | 75 => {
                    assert_eq!(power(&g, id), p.unwrap() + if i == 60 { 2 } else { 1 });
                    assert!(kw(
                        &g,
                        id,
                        if i == 60 {
                            Keyword::Lifelink
                        } else {
                            Keyword::Vigilance
                        }
                    ));
                    r.phase(&mut g, B, Step::Main1);
                    assert_eq!(g.card_view(id).power, p)
                }
                _ => unreachable!(),
            }
        }
        13 => {
            r.hit(&mut g, id);
            assert!(tap(&g));
            r.next(&mut g);
            assert!(tap(&g));
            r.cast(&mut g, A, "Memnite", None);
            assert!(!tap(&g))
        }
        14 => {
            r.target = obj(g.player(A).graveyard[0]);
            r.cast(&mut g, A, "Revitalize", None);
            r.phase(&mut g, B, Step::Main1);
            assert_eq!(count(&g, &g.player(A).hand, WI), 1);
            assert_eq!(count(&g, &g.player(B).graveyard, BA), 1)
        }
        16 => {
            r.cast(&mut g, A, "Raise the Alarm", None);
            assert_eq!(tok(&g, "Soldier"), 2);
            r.phase(&mut g, B, Step::Main1);
            assert_eq!(hand(&g), 3)
        }
        18 | 77 | 86 => {
            let t = if i == 77 { id } else { ally(&g) };
            let p = power(&g, t);
            r.target = obj(t);
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            if i == 77 {
                assert_eq!(power(&g, t), p + 1);
                r.phase(&mut g, A, Step::Main2);
                r.cast(&mut g, A, BE, None);
                assert_eq!(power(&g, ally(&g)), 3)
            } else if i == 18 {
                assert_eq!(plus(&g, t), power(&g, id));
                assert!(kw(&g, t, Keyword::Haste))
            } else {
                assert_eq!(plus(&g, t), 1);
                assert!(kw(&g, t, Keyword::Trample))
            }
        }
        19 => {
            r.hit(&mut g, id);
            assert!(tap(&g));
            shock(&mut r, &mut g);
            assert!(!tap(&g))
        }
        22 | 33 => {
            r.cast(&mut g, A, "Simic Initiate", None);
            let t = find(&g, "Simic Initiate");
            assert_eq!(plus(&g, t), 1);
            if i == 22 {
                r.cast(&mut g, B, "Murder", obj(id));
                assert_eq!(count(&g, &g.player(A).graveyard, n), 1)
            } else {
                r.hit(&mut g, id)
            }
            assert_eq!(plus(&g, t), 2)
        }
        23 | 84 => {
            r.hit(&mut g, id);
            assert_eq!(plus(&g, id), 1)
        }
        28 | 76 => {
            r.use_card(&mut g, id, None);
            assert!(g.is_creature(id));
            r.hit(&mut g, id);
            if i == 28 {
                assert_eq!((grave_size(&g), hand(&g)), (2, 1))
            } else {
                assert_eq!(cards(&g), 20);
                assert_eq!(grave_size(&g), 3)
            }
        }
        32 => {
            r.cast(&mut g, B, "Ancestral Recall", opp);
            assert_eq!((hand(&g), plus(&g, id)), (3, 1))
        }
        36 => {
            shock(&mut r, &mut g);
            assert_eq!(plus(&g, id), 1);
            assert_eq!(opphp(&g), 28 - power(&g, id))
        }
        39 => {
            let e = enemy(&g);
            r.target = obj(e);
            r.hit(&mut g, id);
            assert_eq!(plus(&g, id), 2);
            assert_eq!(count(&g, &g.player(B).exile, BA), 1)
        }
        40 => {
            shock(&mut r, &mut g);
            assert_eq!(opphp(&g), 26);
            r.next(&mut g);
            assert_eq!(mana(&g), 4)
        }
        41 | 59 | 99 => {
            let t = g.player(A).graveyard[0];
            r.target = obj(id);
            r.cast(&mut g, A, "Raise Dead", obj(t));
            assert_eq!(count(&g, &g.player(A).hand, WI), 1);
            if i == 59 {
                assert_eq!((opphp(&g), life(&g)), (29, 31))
            } else {
                assert_eq!(plus(&g, id), 1);
                if i == 99 {
                    r.use_card(&mut g, id, None);
                    assert!(kw(&g, id, Keyword::Lifelink));
                    assert_eq!(hand(&g), 2)
                }
            }
        }
        42 => {
            r.cast(&mut g, A, "Wandering Ones", None);
            assert_eq!(grave_size(&g), 1)
        }
        43 => {
            r.cast(&mut g, A, "Simic Initiate", None);
            let t = find(&g, "Simic Initiate");
            r.cast(&mut g, A, "Memnite", None);
            assert_eq!(plus(&g, t), 2)
        }
        47 => {
            r.cast(&mut g, A, "Wandering Ones", None);
            assert_eq!(count(&g, &g.player(A).exile, n), 1);
            r.phase(&mut g, B, Step::Main1);
            assert_ne!(find(&g, n), id)
        }
        49 => {
            let w = g.player(A).hand[2];
            r.use_card(&mut g, w, None);
            assert_eq!(g.player(B).graveyard.len(), 2);
            r.next(&mut g);
            assert_eq!(r.arr, vec![1])
        }
        54 => {
            r.cast(&mut g, A, BA, None);
            assert_eq!((plus(&g, id), hand(&g)), (1, 3))
        }
        55 => {
            r.hit(&mut g, id);
            assert_eq!((cards(&g), grave_size(&g)), (23, 1))
        }
        57 => {
            r.target = obj(id);
            r.cast(&mut g, A, "Wandering Ones", None);
            assert!(kw(&g, id, Keyword::Flying));
            shock(&mut r, &mut g);
            assert_eq!((g.obj(id).damage, g.obj(enemy(&g)).damage), (0, 1))
        }
        58 => {
            r.next(&mut g);
            assert!(tap(&g));
            r.cast(&mut g, A, "Divination", None);
            assert!(!tap(&g))
        }
        61 => {
            r.phase(&mut g, B, Step::Main1);
            let e = enemy(&g);
            r.attack(&mut g, B, e);
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(id, e)],
                },
            );
            r.phase(&mut g, B, Step::Main2);
            assert_eq!(count(&g, &g.player(A).hand, n), 1)
        }
        65 | 81 => {
            if i == 81 {
                r.hit(&mut g, id);
                assert!(tap(&g))
            }
            let t = ally(&g);
            r.cast(&mut g, B, "Murder", obj(t));
            r.phase(&mut g, B, Step::Main1);
            if i == 81 {
                assert!(!tap(&g))
            } else {
                assert_eq!(plus(&g, id), 1)
            }
        }
        70 | 72 | 74 => {
            let t = ally(&g);
            if i == 70 {
                r.target = obj(g.player(A).graveyard[0])
            }
            let p = power(&g, id);
            r.cast(&mut g, A, "Giant Growth", obj(t));
            match i {
                70 => assert_eq!(count(&g, &g.battlefield, WI), 1),
                72 => {
                    assert_eq!(plus(&g, id), 1);
                    assert_eq!(r.arr, vec![1])
                }
                74 => {
                    assert_eq!(power(&g, id), p + 1);
                    assert!(kw(&g, id, Keyword::Lifelink));
                    r.phase(&mut g, B, Step::Main1);
                    assert_eq!(power(&g, id), p)
                }
                _ => unreachable!(),
            }
        }
        73 => {
            let e = enemy(&g);
            r.target = obj(e);
            r.cast(&mut g, A, "Wandering Ones", None);
            assert!(g.obj(e).tapped);
            shock(&mut r, &mut g);
            assert_eq!((hand(&g), grave_size(&g)), (2, 2))
        }
        80 => {
            r.cast(&mut g, B, "Giant Growth", obj(id));
            assert_eq!(count(&g, &g.player(A).graveyard, n), 1)
        }
        85 => {
            let p = power(&g, id);
            r.cast(&mut g, A, "Suntail Hawk", None);
            assert_eq!(power(&g, id), p + 1);
            r.cast(&mut g, A, "Wandering Ones", None);
            assert!(kw(&g, id, Keyword::Flying));
            r.phase(&mut g, B, Step::Main1);
            assert!(!kw(&g, id, Keyword::Flying));
            assert_eq!(power(&g, id), p)
        }
        87 => {
            r.cast(&mut g, A, WI, None);
            shock(&mut r, &mut g);
            assert_eq!(count(&g, &g.battlefield, BE), 1);
            assert_eq!(g.player(A).exile.len(), 2)
        }

        89 => {
            r.use_card(&mut g, id, None);
            assert_eq!(mana(&g), 2);
            let mut damage = 0;
            let mut win = 0;
            for _ in 0..10 {
                let old = life(&g);
                r.next(&mut g);
                match old - life(&g) {
                    0 => win += 1,
                    3 => damage += 1,
                    _ => panic!("bad coin delta"),
                }
            }
            assert!(win > 0 && damage > 0)
        }
        90 => {
            r.target = opp;
            r.use_card(&mut g, id, None);
            assert!(tap(&g));
            assert_eq!((hand(&g), opphp(&g)), (3, 29))
        }
        91 => {
            r.use_card(&mut g, id, opp);
            assert_eq!(opphp(&g), 29);
            r.next(&mut g);
            assert_eq!(hand(&g), 4)
        }
        92 => {
            r.use_card(&mut g, id, opp);
            assert_eq!((hand(&g), opphp(&g)), (1, 27));
            r.hit(&mut g, id);
            assert_eq!((hand(&g), cards(&g), grave_size(&g)), (3, 21, 2));
            assert_eq!(count(&g, &g.player(A).graveyard, WI), 1)
        }
        93 => {
            let before = g.battlefield.len();
            r.cast(&mut g, A, "Memnite", None);
            let m = find(&g, "Memnite");
            assert_eq!(cards(&g), 23);
            assert_eq!(g.battlefield.len(), before + 2);
            assert_eq!(hand(&g), 2);
            r.use_card(&mut g, id, obj(m));
            assert_eq!(count(&g, &g.player(A).hand, "Memnite"), 1);
            assert!(tap(&g))
        }
        94 => {
            r.target = obj(g.player(A).graveyard[0]);
            r.use_card(&mut g, id, None);
            assert!(tap(&g) && kw(&g, id, Keyword::Indestructible));
            assert_eq!(plus(&g, id), 1);
            assert_eq!(count(&g, &g.player(A).exile, WI), 1);
            assert_eq!(count(&g, &g.player(A).graveyard, BE), 1)
        }
        95 => {
            r.use_card(&mut g, id, opp);
            assert!(tap(&g));
            assert_eq!(opphp(&g), 29);
            shock(&mut r, &mut g);
            assert!(!tap(&g))
        }
        96 => {
            r.cast(&mut g, B, "Ancestral Recall", opp);
            assert_eq!(hand(&g), 3);
            let h = g.player(B).hand.len();
            r.use_card(&mut g, id, None);
            assert_eq!((hand(&g), g.player(B).hand.len()), (4, h + 1))
        }
        97 => {
            let e = enemy(&g);
            r.target = obj(e);
            r.use_card(&mut g, id, None);
            assert_eq!(plus(&g, id), 1);
            assert!(g.obj(e).tapped);
            r.phase(&mut g, B, Step::Main1);
            assert!(g.obj(e).tapped)
        }
        98 => {
            r.use_card(&mut g, id, None);
            assert_eq!(g.player(A).pool.counts()[5], 1);
            shock(&mut r, &mut g);
            r.phase(&mut g, A, Step::Main2);
            assert_eq!(r.arr, vec![1])
        }
        100 => {
            r.use_card(&mut g, id, None);
            assert!(kw(&g, id, Keyword::DoubleStrike));
            assert_eq!(plus(&g, id), 1);
            r.phase(&mut g, B, Step::Main1);
            assert!(!kw(&g, id, Keyword::DoubleStrike))
        }
        101 => {
            r.cast(&mut g, A, "Memnite", None);
            assert_eq!(tok(&g, "Mercenary"), 1);
            r.use_card(&mut g, id, None);
            assert_eq!(mana(&g), 2)
        }
        102 => {
            let e = enemy(&g);
            r.use_card(&mut g, id, obj(e));
            assert!(g.obj(e).tapped && tap(&g))
        }
        104 => {
            let e = enemy(&g);
            r.use_card(&mut g, id, obj(e));
            assert!(tap(&g) && g.obj(e).tapped);
            r.cast(&mut g, A, "Suntail Hawk", None);
            assert!(!tap(&g))
        }
        105 => {
            let t = g.card_view(id).toughness.unwrap();
            r.use_card(&mut g, id, None);
            assert_eq!(g.card_view(id).toughness, Some(t + 1));
            r.target = obj(id);
            r.hit(&mut g, id);
            assert!(!tap(&g))
        }
        106 => {
            let t = g.player(A).graveyard[0];
            r.use_card(&mut g, id, obj(t));
            assert_eq!((life(&g), cards(&g)), (31, 25));
            assert_eq!(g.obj(g.player(A).library[0]).card.name, WI)
        }
        107 => {
            let p = power(&g, id);
            r.use_card(&mut g, id, None);
            assert_eq!(power(&g, id), p + 2);
            assert!(!g
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            r.hit(&mut g, id);
            assert_eq!(grave_size(&g), 2)
        }
        108 => {
            let p = power(&g, id);
            r.use_card(&mut g, id, None);
            assert_eq!(power(&g, id), p + 2);
            r.phase(&mut g, B, Step::Main1);
            assert_eq!(count(&g, &g.player(A).hand, n), 1)
        }
        109 | 113 => {
            let t = ally(&g);
            r.use_card(&mut g, id, obj(t));
            assert!(tap(&g));
            if i == 109 {
                assert_eq!(power(&g, t), 3)
            } else {
                assert!(kw(&g, t, Keyword::Flying))
            }
            r.cast(&mut g, A, WI, None);
            assert!(!tap(&g))
        }
        110 => {
            r.use_card(&mut g, id, None);
            assert_eq!(opphp(&g), 29);
            assert!(tap(&g));
            r.cast(&mut g, A, "Watchwolf", None);
            assert!(!tap(&g))
        }
        111 => {
            r.use_card(&mut g, id, None);
            assert!(tap(&g));
            assert_eq!(mana(&g), 1);
            let card = g.player(A).hand[2];
            let mut a = Action::cast(card, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.kicked = true;
            }
            submit(&mut g, a);
            r.settle(&mut g);
            assert_eq!(life(&g), 32);
            assert_eq!(plus(&g, find(&g, "Ardent Soldier")), 1)
        }
        112 => {
            r.use_card(&mut g, id, opp);
            assert_eq!(count(&g, &g.player(B).exile, BA), 1);
            assert!(tap(&g));
            r.cast(&mut g, A, "Dark Ritual", None);
            assert!(!tap(&g))
        }
        114 | 115 => {
            r.use_card(&mut g, id, None);
            r.cast(&mut g, B, "Murder", obj(id));
            assert!(g.battlefield.contains(&id) && tap(&g));
            r.next(&mut g);
            let h = g.player(B).hand.len();
            r.hit(&mut g, id);
            if i == 114 {
                assert_eq!(g.player(B).hand.len(), h - 1)
            } else {
                assert_eq!(plus(&g, id), 1)
            }
        }
        116 => {
            r.target = opp;
            r.next(&mut g);
            assert_eq!(opphp(&g), 29);
            let e = enemy(&g);
            r.use_card(&mut g, id, obj(e));
            assert_eq!(count(&g, &g.player(B).graveyard, BA), 1);
            assert_eq!(count(&g, &g.player(A).graveyard, n), 1)
        }
        117 => {
            r.use_card(&mut g, id, None);
            assert_eq!(mana(&g), 1);
            r.cast(&mut g, A, "Watchwolf", None);
            assert_eq!(hand(&g), 3)
        }
        118 => {
            r.use_card(&mut g, id, None);
            assert_eq!((cards(&g), hand(&g), grave_size(&g)), (23, 3, 1));
            assert!(tap(&g));
            shock(&mut r, &mut g);
            assert!(!tap(&g))
        }
        _ => panic!("missing trigger {} {n}", i),
    }
}

pub(super) fn activate(mut game: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let i = row["seq"].as_u64().unwrap() - 3081;
    if i < 89 {
        return;
    }
    let name = row["name"].as_str().unwrap();
    let g = if i == 103 {
        Run::new(i).cast(&mut game, A, name, None);
        assert_eq!(tok(&game, "Food"), 3);
        game
    } else {
        let lands = vec![
            "Island", "Swamp", "Plains", "Mountain", "Forest", "Forest", name, BE,
        ];

        let fixture = json!({"name":"play","players":[{"life":30,"hand":["Forest","Island"],"battlefield":lands,"graveyard":[WI],"library":vec!["Island";16]},{"life":30,"hand":["Mountain"],"battlefield":[BA],"graveyard":[CW],"library":vec!["Plains";16]}],"start":{"turn":5,"active":0,"phase":"main1"}});
        let mut db = practice::catalog_db(&[]);
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap()).unwrap()
    };
    let id = find(&g, name);
    for j in 0..if i == 98 { 2 } else { 1 } {
        let is_mana = matches!(i, 89 | 98 | 101 | 103 | 111 | 117);
        let mut h = g.clone();
        let a = super::tap::select(&h, row, j, is_mana, Some((frames, replies)));
        let mut r = Run::new(i);
        submit(&mut h, a);
        r.settle(&mut h);
        if is_mana {
            assert!(h.obj(id).tapped);
            assert!(!h.player(A).pool.units().is_empty());
            if i == 103 {
                assert_eq!(h.player(A).pool.counts()[5], 3)
            }
        }
    }
}
