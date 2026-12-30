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
fn index(row: &Value) -> u64 {
    row["case"].as_u64().unwrap()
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
    matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}: {e:?}"));
}
struct Run {
    i: u64,
    target: Option<Target>,
    arr: Vec<usize>,
    mode: usize,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,
            arr: vec![],
            mode: 0,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                scenario::default_answer(g).unwrap().1
            }
            Decision::PickTargets { options, .. }
                if self.target.is_some_and(|v| options.contains(&v)) =>
            {
                Action::PickTargets {
                    targets: vec![self.target.unwrap()],
                }
            }
            Decision::Arrange { cards, .. } => {
                self.arr.push(cards.len());
                practice::bot(g, p)
            }
            Decision::PickCards {
                mut options, max, ..
            } if p == A => {
                let pick = match self.i {
                    26 => BE,
                    27 => "Memnite",
                    65 => "Storm Crow",
                    69 => "Tempest Hawk",
                    84 => "Rumbling Baloth",
                    _ => "Plains",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != pick);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions { options, .. } if self.i == 15 && options.len() == 3 => {
                Action::PickOptions {
                    picks: vec![self.mode],
                }
            }
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(true),
            _ => practice::bot(g, p),
        };
        submit(g, a);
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
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let i = index(row);
    if matches!(i, 14 | 38 | 43 | 49 | 81 | 104) {
        let bear = find(g, BE);
        std::sync::Arc::make_mut(&mut g.objects[bear.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if i == 8 {
        let bone = find(g, "Ornithopter");
        std::sync::Arc::make_mut(&mut g.objects[bone.0 as usize]).tapped = true;
    }
}
pub(super) fn pick(_: &Game, _: &Value, _: &practice::Menu, _: &Selection) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let id = find(g, row["name"].as_str().unwrap());
    assert_eq!(g.obj(id).controller, A);
    assert!(g.obj(id).moved_from.is_some());
    if matches!(index(row), 83 | 93 | 105) {
        assert!(g.obj(id).attached_to.is_some())
    }
    if index(row) == 104 {
        assert_eq!(plus(g, id), 4)
    }
}
pub(super) fn activate(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    if matches!(index(row), 0 | 51 | 92) {
        secondary(&mut g, row, frames, replies);
    }
    if index(row) == 0 {
        specialize(row);
    }
    super::super::stride_tests::trigger::branch(row, frames, replies)
}
pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let i = index(row);
    let n = row["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card:id,..}if id==card),
        "expected cast got {a:?}"
    );
    let mut r = Run::new(i);
    if i == 84 {
        r.target = Some(Target::Object(g.player(A).graveyard[0]))
    }
    submit(&mut g, a);
    r.settle(&mut g);
    resolved(&g, row);
    let src = find(&g, n);
    assert_ne!(src, card);
    if matches!(i, 10 | 47 | 64 | 71 | 77) {
        paired(row, i);
        return;
    }
    effect(&mut g, row, i, src, &mut r);
}
fn effect(g: &mut Game, row: &Value, i: u64, src: ObjectId, r: &mut Run) {
    use Keyword::*;
    let n = row["name"].as_str().unwrap();
    let opp = Target::Player(B);
    let obj = |id| Some(Target::Object(id));
    let bear = find(g, BE);
    let crow = find(g, CW);
    let enemy = find(g, OP);
    let hand = |g: &Game| g.player(A).hand.len();
    let enemy_hand = |g: &Game| g.player(B).hand.len();
    let life = |g: &Game| g.player(A).life;
    let enemy_life = |g: &Game| g.player(B).life;
    let gy = |g: &Game| g.player(B).graveyard.len();
    let a_gy = |g: &Game| g.player(A).graveyard.len();
    match i {
        26 => {
            assert_eq!(count(g, &g.battlefield, BE), 2);
            assert_eq!(count(g, &g.battlefield, "Gigantosaurus"), 0);
            return;
        }
        84 => {
            assert_eq!(count(g, &g.battlefield, "Rumbling Baloth"), 1);
            assert_eq!(a_gy(g), 2)
        }
        85 | 94 => {
            let h = hand(g);
            r.phase(g, B, Step::Main1);
            if i == 85 {
                assert_eq!(hand(g), h + 1)
            } else {
                assert_eq!(enemy_life(g), 39)
            }
            return;
        }
        95 => {
            r.phase(g, B, Step::Main1);
            r.mana(
                g,
                *g.battlefield
                    .iter()
                    .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Island")
                    .unwrap(),
            );
            assert_eq!(life(g), 40);
            let c = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Forest")
                .unwrap();
            r.mana(g, c);
            assert_eq!(life(g), 41);
            return;
        }
        11 | 30 | 37 | 46 | 48 => {
            let before = hand(g);
            r.attack(g, B, &[enemy], Target::Player(A));
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(src, enemy)],
                },
            );
            r.settle(g);
            match i {
                11 => {
                    assert_eq!(stat(g, src), (3, 2));
                    assert!(kw(g, src, FirstStrike))
                }
                30 => {
                    r.phase(g, B, Step::Main2);
                    assert_eq!(count(g, &g.player(B).hand, OP), 1);
                    assert!(!g.battlefield.contains(&enemy))
                }
                37 => assert_eq!(enemy_life(g), 34),
                46 => assert_eq!(hand(g), before + 1),
                48 => assert_eq!(stat(g, src), (4, 5)),
                _ => unreachable!(),
            }
            return;
        }
        _ => (),
    }
    r.next(g);
    let h = hand(g);
    let eh = enemy_hand(g);
    let l = life(g);
    let el = enemy_life(g);
    let grave = gy(g);
    let ours = a_gy(g);
    match i {
        0 | 1 | 7 | 8 | 14 | 16 | 18 | 20 | 22 | 24 | 36 | 38 | 40 | 44 | 45 | 50 | 52 | 54
        | 56 | 57 | 59 | 62 | 65 | 66 | 67 | 68 | 70 | 72 | 79 | 84 | 90 | 91 | 98 | 102 | 104 => {
            let knight = || find(g, "Knight Errant");
            let mut attack = vec![src];
            match i {
                1 => attack.push(find(g, "Affa Protector")),
                7 => attack.extend([bear, crow]),
                8 => r.target = obj(find(g, "Ornithopter")),
                18 | 20 => attack = vec![bear, crow],
                22 => r.target = obj(knight()),
                36 | 44 | 59 => {
                    attack.push(bear);
                    r.target = obj(bear)
                }
                38 | 90 | 102 => {
                    attack = vec![bear];
                    r.target = obj(bear);
                    if i == 102 {
                        attack.extend([find(g, "Grizzly Bears"), crow]);
                    }
                }
                45 => r.target = obj(find(g, "Agate-Blade Assassin")),
                54 | 62 => r.target = obj(bear),
                72 => r.target = obj(find(g, "Merfolk of the Pearl Trident")),
                79 | 91 => r.target = obj(enemy),
                _ => (),
            }
            r.attack(g, A, &attack, opp);
            match i {
                0 => {
                    assert_eq!(hand(g), 2);
                    assert_eq!(a_gy(g), ours + h)
                }
                1 => assert_eq!(stat(g, src), (5, 4)),
                7 => {
                    for id in attack {
                        assert_eq!(plus(g, id), 1);
                        assert!(kw(g, id, Indestructible));
                    }
                    r.phase(g, B, Step::Main1);
                    assert!(!kw(g, src, Indestructible))
                }
                8 => assert!(!g.obj(find(g, "Ornithopter")).tapped),
                14 => assert_eq!(enemy_life(g), el - 1),
                16 => assert_eq!(stat(g, src), (4, 7)),
                18 => {
                    assert_eq!(hand(g), h + 1);
                    assert_eq!(stat(g, bear), (3, 2))
                }
                20 | 98 => {
                    let t = tok(g, if i == 20 { "Construct" } else { "Angel" });
                    assert_eq!(stat(g, t), if i == 20 { (2, 1) } else { (4, 4) });
                    assert!(
                        kw(g, t, Flying)
                            && g.obj(t).tapped
                            && g.combat.as_ref().unwrap().attackers.contains(&(t, opp))
                    );
                    r.phase(g, A, Step::Main2);
                    assert_eq!(g.battlefield.contains(&t), i == 20);
                    r.phase(g, A, Step::End);
                    assert!(!g.battlefield.contains(&t))
                }
                22 => assert!(kw(g, find(g, "Knight Errant"), Flying)),
                24 => {
                    assert_eq!(count(g, &g.player(A).hand, "Tempered Steel"), 1);
                    assert_eq!(stat(g, tok(g, "Myr")), (1, 1))
                }
                36 => {
                    assert!(kw(g, bear, Trample));
                    assert!(kw(g, src, Trample))
                }
                38 | 59 => assert_eq!(hand(g), h + 1),
                40 => {
                    assert_eq!(gy(g), grave + 1);
                    assert_eq!(stat(g, src), (6, 6))
                }
                44 | 62 => assert!(kw(g, bear, Flying)),
                45 => assert!(kw(g, find(g, "Agate-Blade Assassin"), Deathtouch)),
                50 => assert_eq!(stat(g, tok(g, "Gremlin")), (1, 1)),
                52 | 57 => {
                    assert!(g.obj(src).tapped);
                    r.next(g);
                    if i == 52 {
                        let t = tok(g, "Elemental");
                        assert!(kw(g, t, Haste));
                        assert_eq!(stat(g, t), (3, 1))
                    } else {
                        assert_eq!(gy(g), grave + 2);
                        assert_eq!(enemy_hand(g), eh)
                    }
                }
                54 => assert_eq!(stat(g, bear), (3, 3)),
                56 => assert_eq!(enemy_hand(g), eh - 1),
                65 => {
                    assert_eq!(hand(g), h + 1);
                    assert_eq!(a_gy(g), ours + 1)
                }
                66 => {
                    assert_eq!(g.obj(enemy).damage, 1);
                    assert_eq!(count(g, &g.player(B).graveyard, "Memnite"), 1)
                }
                67 => {
                    assert_eq!(a_gy(g), ours + 2);
                    assert_eq!(gy(g), grave)
                }
                68 => {
                    assert_eq!(hand(g), h);
                    assert_eq!(a_gy(g), ours + 1);
                    assert_eq!(stat(g, src), (6, 6))
                }
                70 => {
                    assert_eq!(hand(g), h + 1);
                    assert_eq!(life(g), l - 1)
                }
                72 => assert_eq!(stat(g, find(g, "Merfolk of the Pearl Trident")), (3, 1)),
                79 => {
                    assert_eq!(stat(g, enemy), (-1, 2));
                    assert_eq!(hand(g), h + 1)
                }
                84 => assert_eq!(gy(g), grave + 2),
                90 => assert!(kw(g, bear, DoubleStrike)),
                91 => {
                    r.until(g, |g| {
                        matches!(g.pending(), Decision::DeclareBlockers { .. })
                    });
                    assert!(!g.can_block(enemy, src));
                    assert!(g.can_block(find(g, "Memnite"), src))
                }
                102 => {
                    assert_eq!(stat(g, bear), (3, 2));
                    assert_eq!(stat(g, find(g, "Grizzly Bears")), (3, 2));
                    assert_eq!(stat(g, crow), (1, 2))
                }
                104 => {
                    assert_eq!(plus(g, src), 8);
                    assert_eq!(plus(g, bear), 2);
                    assert_eq!(plus(g, crow), 0)
                }
                _ => unreachable!("unmapped trigger case {i} for {n}"),
            }
        }
        2 | 3 | 4 | 5 | 9 | 17 | 19 | 35 | 42 | 43 | 49 | 51 | 55 | 69 | 73 | 76 | 81 | 92 | 96
        | 101 | 103 => {
            if i == 2 && g.is_face_down(src) {
                let act = g
                    .legal_actions_of_card(A, src)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                submit(g, act);
                r.settle(g);
                assert!(!g.is_face_down(src));
            }
            let attacker = if matches!(i, 43 | 49 | 81 | 96 | 101 | 103) {
                bear
            } else {
                src
            };
            if i == 49 {
                r.cast(g, A, BE, None);
                assert_eq!(plus(g, src), 1);
            }
            if i == 96 {
                let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&t|t==Target::Object(bear)))).unwrap();
                submit(g, act);
                r.settle(g);
                assert_eq!(g.obj(src).attached_to, Some(bear));
            }
            if i == 9 {
                r.target = obj(find(g, "Bone Saw"))
            }
            let land = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Island")
                .unwrap();
            if i == 35 {
                r.target = obj(land)
            }
            let before = hand(g);
            r.attack(g, A, &[attacker], opp);
            r.phase(g, A, Step::CombatDamage);
            assert!(enemy_life(g) < el);
            match i {
                2 => {
                    assert_eq!(life(g), l + 1, "facedown={}", g.is_face_down(src));
                    assert_eq!(r.arr, vec![1])
                }
                3 | 81 => {
                    assert_eq!(life(g), l - 1);
                    assert_eq!(hand(g), before + 1)
                }
                4 => {
                    assert_eq!(hand(g), before + 2);
                    assert_eq!(enemy_hand(g), eh + 2)
                }
                5 => {
                    assert!(!g.obj(src).tapped);
                    r.phase(g, A, Step::BeginCombat);
                    assert!(!g.can_attack(src, opp))
                }
                9 => {
                    assert_eq!(gy(g), grave + 1);
                    assert_eq!(count(g, &g.player(B).graveyard, "Bone Saw"), 1)
                }
                17 => assert_eq!(life(g), l + 2),
                19 | 43 | 49 | 92 | 101 | 103 => assert_eq!(hand(g), before + 1),
                35 => {
                    assert!(g.obj(land).tapped);
                    r.phase(g, B, Step::Main1);
                    assert!(g.obj(land).tapped);
                    r.phase(g, A, Step::Main1);
                    r.phase(g, B, Step::Main1);
                    assert!(!g.obj(land).tapped)
                }
                42 => {
                    assert_eq!(hand(g), before + 1);
                    assert_eq!(count(g, &g.player(A).hand, "Fugitive Wizard"), 1)
                }
                51 => {
                    tok(g, "Mutagen");
                }
                55 => {
                    assert_eq!(g.obj(enemy).damage, 1);
                    assert_eq!(count(g, &g.player(B).graveyard, "Memnite"), 1)
                }
                69 => assert_eq!(count(g, &g.player(A).hand, n), 1),
                73 => {
                    r.phase(g, A, Step::Main2);
                    let start = enemy_life(g);
                    r.target = Some(opp);
                    r.cast(g, A, "Shock", Some(opp));
                    assert_eq!(enemy_life(g), start - 4)
                }
                76 => {
                    assert_eq!(enemy_hand(g), eh - 1);
                    assert_eq!(hand(g), before)
                }
                96 => {
                    assert_eq!(hand(g), before + 1);
                    assert_eq!(a_gy(g), ours + 1)
                }
                _ => unreachable!(),
            }
        }
        6 => {
            r.cast(g, A, "Ageless Guardian", None);
            assert_eq!(life(g), l + 2)
        }
        12 => {
            r.cast(g, A, "Shock", Some(opp));
            assert_eq!(plus(g, src), 1)
        }
        13 => {
            r.cast(g, A, "Bone Saw", None);
            assert_eq!(hand(g), h);
            r.cast(g, A, "Giant Growth", obj(bear));
            assert_eq!(hand(g), h - 1)
        }
        15 => {
            r.cast(g, A, "Shock", Some(opp));
            assert_eq!(stat(g, src), (5, 5))
        }
        21 => {
            r.cast(g, A, "Divination", None);
            assert_eq!(stat(g, tok(g, "Spirit")), (1, 1));
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).token).count(),
                1
            )
        }
        23 | 61 => {
            let target = if i == 23 { src } else { bear };
            r.cast(g, A, "Battlegrowth", obj(target));
            assert_eq!(plus(g, bear), if i == 23 { 1 } else { 2 });
            assert_eq!(plus(g, crow), if i == 23 { 1 } else { 0 });
        }
        25 => {
            let card = g.player(A).hand[0];
            let mut a = Action::cast(card, vec![]);
            if let Action::Cast {
                ref mut choices, ..
            } = a
            {
                choices.kicked = true;
            }
            submit(g, a);
            r.settle(g);
            assert_eq!(plus(g, src), 1);
            assert_eq!(enemy_life(g), el - 1);
            assert_eq!(plus(g, find(g, "Ardent Soldier")), 1)
        }
        27 => {
            r.cast(g, A, "Giant Growth", obj(src));
            assert_eq!(plus(g, src), 1);
            assert_eq!(count(g, &g.player(A).graveyard, "Memnite"), 1)
        }
        28 => {
            let name = "Arnim Zola, Bio-Fanatic";
            r.cast(g, A, name, None);
            assert_eq!(count(g, &g.battlefield, name), 2);
            assert_ne!(tok(g, name), src)
        }
        29 => {
            r.cast(g, A, "Shock", Some(opp));
            let t = tok(g, "Robot");
            assert!(kw(g, t, Flying));
            assert_eq!(stat(g, t), (2, 1));
            r.attack(g, A, &[bear], opp);
            assert_eq!(stat(g, bear), (3, 2))
        }
        31 | 60 | 82 => {
            r.target = if i == 31 {
                obj(src)
            } else if i == 60 {
                Some(opp)
            } else {
                obj(bear)
            };
            r.cast(g, A, "Faithless Looting", None);
            match i {
                31 => assert_eq!(plus(g, src), 2),
                60 => assert_eq!(enemy_life(g), el - 2),
                _ => assert!(kw(g, bear, Flying)),
            }
        }
        32 => {
            r.cast(g, A, "Giant Growth", obj(src));
            assert_eq!(a_gy(g), ours + 2)
        }
        33 => {
            r.cast(g, A, "Divination", None);
            assert_eq!(enemy_life(g), el - 2);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
                    .count(),
                2
            )
        }
        34 => {
            assert!(kw(g, src, Defender));
            r.cast(g, A, "Silvercoat Lion", None);
            assert!(!kw(g, src, Defender));
            r.attack(g, A, &[src], opp);
            r.phase(g, B, Step::Main1);
            assert!(kw(g, src, Defender))
        }
        39 => {
            r.cast(g, A, "Giant Growth", obj(bear));
            assert_eq!(plus(g, src), 1)
        }
        41 | 75 => {
            r.phase(g, B, Step::Main1);
            r.target = obj(enemy);
            r.cast(g, A, "Shock", Some(opp));
            if i == 41 {
                assert_eq!(stat(g, enemy), (1, 1))
            } else {
                assert_eq!(r.arr, vec![2])
            }
        }
        53 | 58 => {
            r.target = Some(opp);
            r.cast(g, A, "Gigantosaurus", None);
            if i == 53 {
                assert_eq!(enemy_life(g), el - 5)
            } else {
                tok(g, "Food");
            }
        }
        63 => {
            assert!(!g.can_block(src, enemy));
            r.cast(g, A, "Sacred Nectar", None);
            assert_eq!(life(g), l + 4);
            assert_eq!(enemy_life(g), el - 1)
        }
        74 => {
            r.cast(g, A, "Fugitive Wizard", None);
            assert_eq!(stat(g, src), (3, 3))
        }
        78 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, "Shock", obj(src));
            assert_eq!(hand(g), h + 2);
            assert_eq!(g.obj(src).damage, 2)
        }
        80 => {
            r.target = obj(enemy);
            r.cast(g, A, "Shock", Some(opp));
            assert_eq!(count(g, &g.player(B).exile, OP), 1);
            r.phase(g, A, Step::End);
            assert_ne!(find(g, OP), enemy)
        }
        83 | 93 | 105 => {
            let land = g.obj(src).attached_to.unwrap();
            let p = g.obj(land).controller;
            if p == B {
                r.phase(g, B, Step::Main1);
            }
            r.mana(g, land);
            if i == 93 {
                assert_eq!(g.player(p).life, 38)
            } else {
                assert_eq!(g.player(p).pool.total(), if i == 83 { 2 } else { 3 })
            }
        }
        86 => {
            r.cast(g, A, "Bone Saw", None);
            assert_eq!(hand(g), h);
            r.cast(g, A, "Pacifism", obj(enemy));
            assert_eq!(hand(g), h)
        }
        87 => {
            assert_eq!(stat(g, src), (1, 1));
            r.cast(g, A, "Memnite", None);
            assert_eq!(gy(g), grave + 2);
            assert_eq!(stat(g, src), (3, 3))
        }
        88 => {
            r.cast(g, A, "Llanowar Elves", None);
            assert_eq!(stat(g, tok(g, "Elf")), (1, 1))
        }
        89 => {
            r.cast(g, A, OP, None);
            assert_eq!(life(g), l + 1)
        }
        97 => {
            assert_eq!(plus(g, src), 1);
            assert_eq!(stat(g, tok(g, "Tentacle")), (1, 1))
        }
        99 => {
            r.cast(g, A, "Bone Saw", None);
            assert_eq!(count(g, &g.battlefield, "Bone Saw"), 3);
            r.phase(g, B, Step::Main1);
            r.cast(g, B, "Shock", Some(Target::Player(A)));
            assert_eq!(life(g), l);
            r.cast(g, B, "Shock", Some(Target::Player(A)));
            assert_eq!(life(g), l - 2)
        }
        100 => {
            r.cast(g, A, "Pacifism", obj(src));
            assert_eq!(stat(g, src), (2, 4));
            assert_eq!(hand(g), h)
        }
        _ => unreachable!("unmapped trigger case {i} for {n}"),
    }
}
fn paired(row: &Value, i: u64) {
    let mut db=practice::catalog_db(&[
 "Name:Test Journey\nManaCost:1 G\nTypes:Creature Warrior\nPT:2/2\nAlternateMode:Adventure\nALTERNATE\nName:Journey Reward\nManaCost:W\nTypes:Sorcery Adventure\nA:SP$ GainLife | LifeAmount$ 2\n",
 "Name:Test Ral\nManaCost:0\nTypes:Legendary Planeswalker Ral\nLoyalty:5\n",
 "Name:Test Siege\nManaCost:0\nTypes:Battle Siege\nDefense:9\n",
 ]);
    let n = row["name"].as_str().unwrap();
    let mut fx = row["fixture"].clone();
    let helper = match i {
        10 | 64 => "Test Journey",
        47 => "Test Ral",
        _ => "Test Siege",
    };
    fx["players"][0]["library"][0] = json!(helper);
    let mut g = scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
    let mut r = Run::new(i);
    r.cast(&mut g, A, n, None);
    let src = find(&g, n);
    r.next(&mut g);
    let spell = g.player(A).hand[0];
    if matches!(i, 10 | 64) {
        let opt = g.legal_actions_of_card(A, spell);
        let alt = opt
            .iter()
            .find(|a| matches!(a,Action::Cast{choices,..}if choices.face.is_some()))
            .unwrap_or_else(|| panic!("{opt:?}"));
        submit(&mut g, alt.clone());
        r.settle(&mut g);
        assert_eq!(g.player(A).life, if i == 10 { 44 } else { 42 });
        assert_eq!(g.player(A).hand.len(), usize::from(i == 64));
        assert_eq!(count(&g, &g.player(A).exile, helper), 1);
        return;
    }
    let mut baseline = g.clone();
    r.attack(&mut baseline, A, &[src], Target::Player(B));
    let (p, t) = stat(&baseline, src);
    assert_eq!((p, t), stat(&g, src));
    r.cast(&mut g, A, helper, None);
    if i == 47 {
        r.next(&mut g);
        let cards = g.player(A).hand.len() as i32;
        assert!(cards > 0);
        r.attack(&mut g, A, &[src], Target::Player(B));
        assert_eq!(stat(&g, src), (p + cards, t));
    } else {
        let siege = find(&g, helper);
        r.attack(&mut g, A, &[src], Target::Object(siege));
        assert_eq!(
            stat(&g, src),
            if i == 71 { (p + 1, t + 1) } else { (p * 2, t) }
        );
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
    ids.set_fixture(src, key);
    let wanted = match i {
        0 => {
            r.cast(g, A, n, None);
            src = find(g, n);
            r.next(g);
            g.player(A).hand[0]
        }
        51 => src,
        92 => {
            let bear = find(g, BE);
            assert!(g
                .legal_actions_of_card(A, src)
                .iter()
                .all(|a| !matches!(a, Action::Activate { .. })));
            r.attack(g, A, &[bear], Target::Player(B));
            r.phase(g, A, Step::DeclareBlockers);
            bear
        }
        _ => unreachable!(),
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
                    Answer::Submit(Action::Cast { choices, .. }) => i == 51 && choices.times == 2,
                    Answer::Submit(Action::Activate { source, .. }) => {
                        *source == src && sel.cards.contains(&wanted)
                    }
                    Answer::Pay(_) => true,
                    Answer::Toggle(id) => *id == wanted && sel.cards.is_empty(),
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
        if i == 51 && step == 1 {
            assert!(m.message.contains("{3}"));
            assert!(m.choices.iter().all(|c| c.key != "choice:3"));
        }
        let seq = frames.len() + 1;
        let mut view = views(g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let options = m
            .choices
            .iter()
            .map(|c| {
                let mut opt = json!({"id":c.key,"label":c.label});
                match c.answer {
                    Answer::Toggle(id) => {
                        opt["card"] = card(
                            g,
                            &ids,
                            &g.card_view_for(id, A),
                            if i == 0 { "Hand" } else { "Battlefield" },
                        );
                        opt["selected"] = json!(sel.cards.contains(&id));
                    }
                    Answer::Pay(_) if step > 0 => opt["faceKind"] = json!("activation"),
                    _ => (),
                }
                opt
            })
            .collect::<Vec<_>>();
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"requestId":seq,"options":options,"minCount":1,"maxCount":1});
        if step > 0 {
            req["sourceCardId"] = json!(src.0 + 1);
            req["sourceCard"] = card(
                g,
                &ids,
                &g.card_view_for(src, A),
                if i == 0 { "Battlefield" } else { "Hand" },
            );
        }
        let op = if step == 0 && i == 0 {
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
            Answer::ChooseAmount(a) => {
                sel = Selection {
                    variable: Some(a),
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
    match i {
        0 => {
            assert_eq!(g.obj(src).card.name, "Ambergris, Agent of Law");
            assert_eq!(stat(g, src), (4, 3));
            assert_eq!(count(g, &g.player(A).graveyard, "Plains"), 1)
        }
        51 => {
            assert_eq!(count(g, &g.battlefield, n), 3);
            let team = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).card.name == n && g.obj(id).token)
                .collect::<Vec<_>>();
            assert_eq!(team.len(), 2);
            r.next(g);
            r.attack(g, A, &[team[0]], Target::Player(B));
            r.phase(g, A, Step::Main2);
            tok(g, "Mutagen");
        }
        92 => {
            let ninja = find(g, n);
            assert!(g.obj(ninja).tapped);
            assert_eq!(count(g, &g.player(A).hand, BE), 1);
            assert!(!g.battlefield.contains(&wanted));
            let current: Vec<_> = g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .iter()
                .copied()
                .filter(|(id, _)| g.battlefield.contains(id))
                .collect();
            assert_eq!(current, vec![(ninja, Target::Player(B))]);
            r.phase(g, A, Step::Main2);
            assert_eq!(g.player(B).life, 38);
            assert_eq!(g.player(A).hand.len(), 2)
        }
        _ => unreachable!(),
    }
}
fn specialize(row: &Value) {
    let mut db = practice::catalog_db(&[]);
    let n = row["name"].as_str().unwrap();
    for (i, land) in ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .into_iter()
        .enumerate()
    {
        let mut fx = row["fixture"].clone();
        fx["players"][0]["graveyard"] = json!([]);
        fx["players"][0]["hand"] = json!([n, land, "Memnite"]);
        let mut g = scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
        let mut r = Run::new(0);
        r.cast(&mut g, A, n, None);
        let src = find(&g, n);
        let a = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut g, a);
        r.settle(&mut g);
        let face = practice::specialized(&g.obj(src).card.name).unwrap();
        assert_eq!(
            face.state,
            format!("Specialize{}", ['W', 'U', 'B', 'R', 'G'][i])
        );
        assert_eq!(face.base, n);
        assert!(face.zh.chars().any(|c| c >= '一' && c <= '龥'));
        assert_eq!(g.player(A).hand.len(), 1);
        assert_eq!(count(&g, &g.player(A).graveyard, land), 1);
        let bear = find(&g, BE);
        let enemy = find(&g, OP);
        r.target = Some(Target::Object(if i == 2 { enemy } else { bear }));
        r.attack(&mut g, A, &[src], Target::Player(B));
        assert_eq!(g.player(A).hand.len(), if i == 1 { 3 } else { 2 });
        assert_eq!(count(&g, &g.player(A).graveyard, "Memnite"), 1);
        match i {
            0 => {
                assert_eq!(stat(&g, bear), (4, 4));
                assert_eq!(stat(&g, src), (4, 3))
            }
            1 => assert_eq!(g.player(A).hand.len(), 3),
            2 => assert!(!g.battlefield.contains(&enemy)),
            3 => assert_eq!(g.player(B).life, 38),
            4 => assert_eq!(plus(&g, bear), 2),
            _ => unreachable!(),
        }
    }
}
