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
    r["seq"].as_u64().unwrap() as usize - 10698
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
                    Target::Object(o) => g.obj(*o).card.name != BIG,
                    Target::Player(p) => *p != B,
                });
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                let want = if i == 85 { ALLY } else { "Plains" };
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
                picks: vec![usize::from(i == 39)],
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
pub(super) fn pick(_: &Game, _: &Value, _: &practice::Menu, _: &Selection) -> Option<usize> {
    None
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
pub(super) fn resolved(g: &Game, r: &Value) {
    let id = source_id(g, name(r));
    assert_eq!(g.obj(id).controller, A);
    assert_eq!(g.obj(id).card.activated.len(), 1);
    assert!(!has(g, &g.player(A).hand, name(r)));
}

fn support(g: &mut Game, i: usize, name: &str, count: u32) {
    let def = mtg_engine::card::CardDef::parse(practice::printing(name).script).unwrap();
    g.dev(mtg_engine::DevOp::Put {
        owner: A,
        def: def.into(),
        zone: Zone::Battlefield,
        count,
        ready: true,
        bottom: false,
    })
    .unwrap();
    settle(g, i);
}

fn can_use(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { .. }))
}
fn before(g: &mut Game, i: usize, id: ObjectId) {
    if matches!(i, 31 | 91 | 117) {
        assert!(!can_use(g, id));
        main(g, B, i);
        let step = if i == 31 { Step::Draw } else { Step::Upkeep };
        advance(g, i, |h| {
            h.active == A
                && h.step == step
                && matches!(h.pending(), Decision::Priority{player}if player==A)
        });
        return;
    }
    if i != 12 {
        next(g, i)
    }
    match i {
        0 | 3 | 4 | 64 => {
            tap(g, find(g, "Forest"));
            tap(g, find(g, "Plains"))
        }
        1 => tap(g, find(g, ART)),
        2 => {
            for c in g.battlefield.clone() {
                if matches!(g.obj(c).card.name.as_str(), "Forest" | "Plains") {
                    tap(g, c)
                }
            }
        }
        7 => tap(g, find(g, "Forest")),
        11 | 119 => {
            assert!(!can_use(g, id));
            attack(g, i, id);
            if i == 11 {
                advance(g, i, |h| {
                    h.step == Step::Main2
                        && matches!(h.pending(),Decision::Priority{player}if player==A)
                });
            }
        }
        17 => {
            let c = find(g, ALLY);
            attack(g, i, c);
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            sub(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(find(g, BIG), c)],
                },
            );
            settle(g, i)
        }
        18 | 102 => {
            assert!(!can_use(g, id));
            support(
                g,
                i,
                if i == 18 {
                    "Jiang Yanggu"
                } else {
                    "Liliana Vess"
                },
                1,
            );
        }
        23 | 26 => tap(g, find(g, ALLY)),
        30 => cast(g, i, "Ornithopter", vec![]),
        37 => cast(
            g,
            i,
            "Parallax Dementia",
            vec![Target::Object(find(g, ALLY))],
        ),
        43 => {
            assert!(!can_use(g, id));
            let card = at(g, &g.player(A).hand, "Plains");
            sub(g, Action::PlayLand { card, back: false });
            settle(g, i);
        }
        54 => {
            assert!(!can_use(g, id));
            cast(g, i, "Shock", vec![Target::Object(find(g, SMALL))]);
        }
        56 | 62 | 72 | 73 | 79 => attack(g, i, find(g, ALLY)),
        68 => {
            for c in g.battlefield.clone() {
                if g.obj(c).controller == B
                    && matches!(g.obj(c).card.name.as_str(), "Island" | "Mountain")
                {
                    tap(g, c)
                }
            }
        }
        71 => {
            assert!(!can_use(g, id));
            counter(g, id, CounterKind::P1P1, 2)
        }
        75 | 104 => {
            cast(g, i, "Shock", vec![Target::Player(A)]);
            if i == 104 {
                attack(g, i, find(g, ALLY));
                advance(g, i, |h| {
                    h.step == Step::Main2
                        && matches!(h.pending(),Decision::Priority{player}if player==A)
                });
            }
        }
        80 | 111 => cast(g, i, "Bonesplitter", vec![]),
        82 => support(g, i, "Buzz Buggy", 2),
        84 => support(g, i, "Cathedral of Serra", 1),
        85 => {
            counter(g, find(g, ALLY), CounterKind::P1P1, 2);
            counter(g, find(g, HOST), CounterKind::P1P1, 1)
        }
        99 => {
            tap(g, find(g, BIG));
            tap(g, find(g, SMALL));
        }
        105 => {
            assert!(!can_use(g, id));
            advance(g, i, |h| {
                h.step == Step::BeginCombat
                    && matches!(h.pending(),Decision::Priority{player}if player==A)
            });
        }
        _ => (),
    }
}
fn choose(g: &Game, id: ObjectId, i: usize) -> Action {
    let obj = |n| Target::Object(find(g, n));
    let opponent_land = |n| {
        Target::Object(
            *g.battlefield
                .iter()
                .find(|&&x| g.obj(x).controller == B && g.obj(x).card.name == n)
                .unwrap(),
        )
    };
    let targets = match i {
        0 | 3 | 4 | 64 => vec![obj("Forest"), obj("Plains")],
        1 => vec![obj(ART)],
        7 => vec![obj("Forest")],
        11 | 61 | 82 | 102 | 119 => vec![Target::Player(B)],
        20 | 27 | 34 | 35 | 39 | 55 | 60 | 67 | 71 | 85 | 87 | 94 | 95 | 96 | 97 | 114 => {
            vec![obj(BIG)]
        }
        23 | 26 | 40 | 62 | 92 => vec![obj(ALLY)],
        33 | 47 | 48 | 103 => vec![opponent_land("Mountain")],
        68 => vec![opponent_land("Island")],
        36 | 42 | 86 => vec![opponent_land("Mountain"), opponent_land("Island")],
        45 => vec![obj(HOST), obj(SMALL)],
        65 => vec![obj("Bone Saw")],
        80 | 111 => vec![obj("Bonesplitter")],
        84 => vec![obj(LEG)],
        101 => vec![obj(HOST)],
        108 => vec![obj(SMALL)],
        116 => vec![obj("Mana Confluence")],
        118 => vec![obj("Snow-Covered Mountain")],
        _ => vec![],
    };
    if i == 85 {
        let first = find(g, ALLY);
        let second = find(g, HOST);
        let a = Action::Activate {
            source: id,
            index: 0,
            choices: mtg_engine::Choices {
                targets: vec![targets],
                x: 3,
                cost_picks: vec![vec![first, second]],
                counter_takes: [first, first, second]
                    .into_iter()
                    .map(|card| mtg_engine::decision::CounterTake {
                        card,
                        kind: CounterKind::P1P1,
                        n: 1,
                    })
                    .collect(),
                ..Default::default()
            },
        };
        g.check_action(A, &a).unwrap();
        return a;
    }
    let want = match i {
        10 | 15 | 21 => "Raging Goblin",
        44 | 91 | 103 | 106 => HOST,
        13 | 90 => "Forest",
        _ => ART,
    };
    let x = match i {
        80 => 1,
        94 | 95 => 4,
        _ => 2,
    };
    let mut actions = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .filter(|a| matches!(a, Action::Activate { index: 0, .. }))
        .collect::<Vec<_>>();
    if i == 32 {
        assert!(actions.iter().all(|a|matches!(a,Action::Activate{choices,..} if choices.x as usize==g.player(B).hand.len())));
    }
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
            cost.contains(&id),
            !has(g, &cost, want),
        )
    });
    actions.into_iter().next().unwrap_or_else(|| {
        panic!(
            "missing activation {i} {:?}",
            g.legal_actions_of_card(A, id)
        )
    })
}

pub(super) fn check(g: Game, r: &Value) {
    run(g, r, None)
}
pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, rp: &[Value]) {
    run(g, r, Some((f, rp)))
}
fn run(mut g: Game, r: &Value, proof: Option<(&mut Vec<Value>, &[Value])>) {
    let i = key(r);
    let n = name(r);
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
    let id = if i == 113 {
        at(&g, &g.player(A).graveyard, n)
    } else {
        id
    };
    let b = g.clone();
    let a = choose(&g, id, i);
    let Action::Activate { choices: ref c, .. } = a else {
        unreachable!()
    };
    let x = c.x as i32;
    if proof.is_none() {
        boundaries(&b, i, id, &a)
    }
    let z = g.obj(id).zone;
    let h = &mut g;
    let a = if let Some((frames, replies)) = proof {
        replay(h, r, z, a, frames, replies)
    } else {
        a
    };

    // Chosen sacrifices have to be paid while putting the ability
    // on the stack. Test the same action with an opponent’s permanent.
    let sacrifice = match &a {
        Action::Activate { choices, .. }
            if matches!(
                i,
                8 | 10 | 13 | 15 | 21 | 43 | 44 | 57 | 73 | 79 | 88 | 90 | 91 | 93 | 103 | 106
            ) =>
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
    assert!(!h.stack.is_empty());
    if let Some(cost) = sacrifice {
        assert!(!h.battlefield.contains(&cost));
    }
    let printed_cost = practice::printing(n)
        .script
        .split_once("Cost$ ")
        .unwrap()
        .1
        .split(" | ")
        .next()
        .unwrap();
    if printed_cost.contains("Sac<1/CARDNAME>") {
        assert!(!h.battlefield.contains(&id));
        assert!(has(h, &h.player(A).graveyard, n));
    } else if printed_cost.split_whitespace().any(|s| s == "T") {
        assert!(!b.obj(id).tapped && h.obj(id).tapped);
    }
    settle(h, i);
    verify(&mut g, &b, i, id, n, x);
}
fn verify(g: &mut Game, b: &Game, i: usize, id: ObjectId, n: &str, x: i32) {
    use mtg_engine::card::CardType;
    use mtg_engine::mana::Color;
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
    let ally = find(b, ALLY);
    let big = find(b, BIG);
    let art = find(b, ART);
    let host = || find(b, HOST);
    let dead = || assert!(has(g, &a.graveyard, n));
    let damage = |v: i32| assert_eq!(g.obj(big).damage, v);
    let tap = |c| assert!(!b.obj(c).tapped && g.obj(c).tapped);
    let untap = |c| assert!(b.obj(c).tapped && !g.obj(c).tapped);
    let inc = |t| assert_eq!(plus(g, t), plus(b, t) + 1);
    let key = |c, k| assert!(kw(g, c, k), "{n} {c:?}");
    let killed = |t| assert!(has(g, &op.graveyard, t), "{t}");
    let enemy = |name| {
        *b.battlefield
            .iter()
            .find(|&&c| b.obj(c).controller == B && b.obj(c).card.name == name)
            .unwrap()
    };
    let land = || enemy(if i == 68 { "Island" } else { "Mountain" });
    let subtype = |c, t| assert!(g.chars(c).types.has_subtype(t), "{:?}", g.chars(c).types);
    let fly = || find(b, "Wind Drake");
    let fade = |h: &Game| {
        *h.obj(find(h, "Parallax Dementia"))
            .counters
            .get(&CounterKind::Named("FADE".into()))
            .unwrap_or(&0)
    };
    let bands = |h: &Game| {
        h.chars(find(h, LEG))
            .keywords
            .iter()
            .any(|k| matches!(k, BandsWithOther(_)))
    };
    match i {
        0 | 3 | 4 | 64 => {
            if matches!(i, 3 | 4) {
                assert_eq!(x, 2)
            }
            untap(find(b, "Forest"));
            untap(find(b, "Plains"));
            tap(id)
        }
        1 => untap(art),
        2 => {
            dead();
            for &c in &g.battlefield {
                match g.obj(c).card.name.as_str() {
                    "Forest" => untap(c),
                    "Plains" => assert!(g.obj(c).tapped),
                    _ => (),
                }
            }
        }
        5 => {
            inc(id);
            inc(art);
            assert_eq!(plus(g, ally), 0)
        }
        6 => {
            assert_eq!(pt(g, ally), (1, 2));
            assert_eq!(pt(g, id), (pt(b, id).1, pt(b, id).0));
        }
        7 => {
            untap(find(b, "Forest"));
            tap(art)
        }
        8 => {
            inc(id);
            inc(find(b, "Avian Changeling"));
            assert_eq!(plus(g, ally), 0)
        }
        9 => drew(2),
        10 | 15 => {
            let t = i32::from(i == 15);
            delta(id, 2 - t, t);
            delta(find(b, "Goblin Piker"), 2 - t, t);
            delta(ally, 0, 0);
        }
        11 => loss(1),
        12 | 13 | 16 | 19 | 31 | 38 | 43 | 93 => drew(1),
        14 | 46 => {
            let (v, w) = if i == 14 { (1, 0) } else { (3, 3) };
            assert_ne!(id, find(b, n));
            delta(id, v, w);
            delta(find(b, n), v, w);
            delta(ally, 0, 0)
        }
        17 => {
            delta(ally, 1, 0);
            key(ally, Trample);
            delta(big, 0, 0)
        }
        18 => gain(4),
        20 | 27 | 34 | 35 | 39 | 55 | 60 | 67 => {
            tap(big);
            if i == 67 {
                tap(find(b, "Avian Changeling"));
                tap(id)
            }
            if i == 60 {
                dead()
            }
        }
        21 => {
            delta(id, 0, 0);
            delta(find(b, "Orcish Spy"), 1, 1)
        }
        22 => {
            dead();
            gain(2)
        }
        23 | 26 => {
            untap(ally);
            assert!(has(
                g,
                &a.hand,
                if i == 23 { "Forest" } else { "Llanowar Elves" }
            ));
        }
        24 => {
            tap(art);
            gain(2)
        }
        25 | 52 => {
            killed("Idle Thoughts");
            assert!(has(g, &a.graveyard, "Glorious Anthem"));
            if i == 25 {
                assert!(g.battlefield.contains(&id))
            } else {
                dead()
            }
        }
        28 | 29 => gain(1),
        30 => {
            inc(find(g, "Ornithopter"));
            assert_eq!(plus(g, ally), 0)
        }
        32 => {
            drew(1);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).controller == A
                        && g.obj(c).tapped
                        && g.chars(c).types.has(CardType::Land))
                    .count(),
                o.hand.len()
            )
        }
        33 | 47 | 48 | 68 | 103 => {
            subtype(
                land(),
                match i {
                    33 => "Island",
                    47 | 68 => "Swamp",
                    _ => "Forest",
                },
            );
            assert!(!g.chars(land()).types.has_subtype(if i == 68 {
                "Island"
            } else {
                "Mountain"
            }));
        }
        36 | 42 => {
            assert_eq!(x, 2);
            tap(land());
            tap(enemy("Island"))
        }
        37 => {
            dead();
            assert_eq!(fade(g), fade(b) + 1)
        }
        40 => key(ally, Haste),
        41 => {
            assert_eq!(x, 2);
            assert!(
                b.attack_candidates().contains(&host()) && !g.attack_candidates().contains(&host())
            );
            assert!(g.attack_candidates().contains(&ally));
            assert!(b.can_block(host(), big) && !g.can_block(host(), big));
            key(host(), CantAttackOrBlock)
        }
        44 | 91 | 106 => {
            gain(2);
            assert!(has(g, &a.graveyard, HOST));
            if i == 106 {
                drew(1)
            }
        }
        45 => {
            killed(SMALL);
            assert_eq!(g.obj(host()).damage, 1)
        }
        49 | 51 => {
            assert!(!b.chars(id).colors.is_empty());
            assert!(g.chars(id).colors.is_empty())
        }
        50 => {
            dead();
            damage(2);
            killed("Wind Drake");
            killed(SMALL)
        }
        53 => {
            assert!(b.chars(id).colors.is_empty());
            assert_eq!(g.chars(id).colors.len(), 5)
        }
        54 => loss(2),
        56 | 72 | 73 | 79 => {
            if matches!(i, 56 | 72) {
                dead()
            } else {
                assert!(has(g, &a.graveyard, "Snow-Covered Mountain"))
            }
            let mut control = b.clone();
            main(&mut control, B, i);
            assert_eq!(control.player(B).life, o.life - 2);
            main(g, B, i);
            assert_eq!(g.player(B).life, o.life)
        }
        57 => gain(3),
        58 | 69 | 81 | 88 | 90 => {
            damage(1);
            killed(SMALL);
            assert_eq!(g.obj(fly()).damage, 0);
            if i == 58 {
                assert_eq!(g.obj(id).damage, 0)
            }
        }
        59 => {
            damage(0);
            assert_eq!(g.obj(fly()).damage, 1)
        }
        61 => {
            drew(2);
            assert_eq!(g.obj(id).controller, B)
        }
        62 => assert_eq!(pt(g, ally), (0, 1)),
        63 | 77 => {
            let d = if i == 63 { 6 } else { 4 };
            gain(-d);
            loss(d);
            killed(BIG);
            if i == 63 {
                killed("Wind Drake");
                dead()
            } else {
                assert_eq!(g.obj(fly()).damage, 0)
            }
        }
        65 => tap(find(b, "Bone Saw")),
        66 | 112 | 115 => {
            let d = if i == 112 {
                assert_eq!(x, 2);
                2
            } else {
                1
            };
            gain(-d);
            loss(d);
            damage(d);
            killed(SMALL);
            if i == 115 {
                assert_eq!(a.exile.len(), p.exile.len() + 1)
            }
        }
        70 | 113 => {
            assert_eq!(a.library.len() + 1, p.library.len());
            assert_eq!(a.hand.len(), p.hand.len());
            assert_eq!(g.battlefield.len(), b.battlefield.len() + 1);
            if i == 113 {
                assert!(has(g, &a.exile, n))
            }
        }
        71 => killed(BIG),
        74 => delta(id, 2, 2),
        75 | 104 => {
            dead();
            gain(if i == 75 { 2 } else { 4 })
        }
        76 => {
            assert_eq!(pt(g, id), (4, pt(b, id).1));
            key(id, Trample)
        }
        78 => assert_eq!(pt(g, id), (5, 5)),
        80 => {
            assert_eq!(x, 1);
            assert!(has(g, &a.graveyard, "Bonesplitter"))
        }
        82 => {
            dead();
            loss(2)
        }
        83 => {
            assert_eq!(pt(g, id), (4, 4));
            subtype(id, "Bear");
            assert_eq!(g.chars(id).colors, [Color::G])
        }
        84 => assert!(bands(b) && !bands(g)),
        85 => {
            assert_eq!(x, 3);
            delta(big, -3, -3);
            assert_eq!(plus(g, ally) + plus(g, host()), 0)
        }
        86 => {
            assert_eq!(x, 2);
            dead();
            killed("Mountain");
            killed("Island")
        }
        87 | 97 => assert_eq!(pt(g, big), (0, 2)),
        89 => {
            damage(0);
            killed("Wind Drake");
            gain(-2);
            loss(2)
        }
        92 => assert_eq!(pt(g, ally), (7, 7)),
        94 | 95 => {
            assert_eq!(x, 4);
            killed(BIG)
        }
        96 => {
            assert_eq!(pt(g, big), (3, 3));
            subtype(big, "Frog");
            assert!(!g.chars(big).types.has_subtype("Beast"))
        }
        98 => {
            assert_eq!(pt(g, id), (8, 8));
            subtype(id, "Golem");
            key(id, Trample)
        }
        99 => {
            dead();
            damage(3);
            killed(SMALL);
            assert_eq!(g.obj(fly()).damage, 0);
            gain(-3);
            loss(3)
        }
        100 => {
            delta(ally, 1, 1);
            delta(art, 1, 1);
            delta(big, 0, 0);
            key(ally, Vigilance);
            assert!(!kw(g, art, Vigilance))
        }
        101 => {
            assert_eq!(pt(g, host()), (2, 1));
            key(host(), Flying)
        }
        102 | 119 => {
            let d = if i == 102 { 2 } else { 1 };
            gain(d);
            loss(d)
        }
        105 => {
            assert_eq!(pt(g, id), (3, 6));
            subtype(id, "Golem");
            advance(g, i, |h| h.step == Step::Main2);
            assert!(!g.is_creature(id))
        }
        107 => {
            assert_eq!(x, 2);
            assert_eq!(pt(g, id), (2, 2));
            subtype(id, "Construct")
        }
        108 => {
            killed(SMALL);
            assert_eq!(g.obj(fly()).damage, 1);
            assert_eq!(g.obj(find(g, "Storm Crow")).damage, 1);
            damage(0)
        }
        109 => {
            assert!(has(g, &a.graveyard, "Shock"));
            assert_eq!(a.hand.len() + 1, p.hand.len());
            delta(id, 1, 1);
            delta(find(b, "Avian Changeling"), 1, 1);
            delta(ally, 0, 0)
        }
        110 => {
            gain(-21);
            assert_eq!(pt(g, id), (4, 4));
            subtype(id, "Horror");
            subtype(id, "Phyrexian");
            key(id, Flying);
            assert!(!g.chars(id).types.has(CardType::Enchantment))
        }
        111 => assert_eq!(pt(g, find(b, "Bonesplitter")), (4, 4)),
        114 => assert_eq!(pt(g, id), (4, pt(b, id).1)),
        116 => {
            killed("Mana Confluence");
            assert!(!g.obj(id).tapped)
        }
        117 => {
            dead();
            killed(BIG);
            assert!(has(g, &a.graveyard, ALLY));
            assert!(g.battlefield.contains(&art) && g.battlefield.contains(&land()))
        }
        118 => {
            let c = find(g, "Snow-Covered Mountain");
            assert_eq!(pt(g, c), (2, 2));
            key(c, Flying);
            subtype(c, "Elemental");
            assert!(g.chars(c).types.has(CardType::Land));
            assert_eq!(g.chars(c).colors, [Color::U])
        }
        _ => panic!("{n}"),
    }
    if matches!(i, 23 | 26 | 74 | 109 | 119) {
        assert!(!can_use(g, id))
    }
    // Check both sides of cleanup, including land effects that do not
    // share the normal end-of-turn duration.
    match i {
        6 | 10 | 14 | 15 | 40 | 46 | 49 | 51 | 53 | 74 | 76 | 78 | 100 | 109 => {
            main(g, B, i);
            for c in [ally, id] {
                assert_eq!(pt(g, c), pt(b, c));
                assert_eq!(g.chars(c).colors, b.chars(c).colors);
                assert_eq!(g.chars(c).keywords, b.chars(c).keywords)
            }
        }
        33 | 47 | 48 | 68 | 103 => {
            let target = land();
            advance(g, i, |h| {
                h.step == Step::End && matches!(h.pending(), Decision::Priority { .. })
            });
            assert!(!g.chars(target).types.has_subtype(if i == 68 {
                "Island"
            } else {
                "Mountain"
            }));
            advance(g, i, |h| {
                h.active == B
                    && h.step == Step::Upkeep
                    && matches!(h.pending(), Decision::Priority { .. })
            });
            if i == 68 {
                // Choke must see the original Island during the untap action.
                // An expiry at the end of the step would let it untap as a Swamp.
                assert!(b.obj(target).tapped && g.obj(target).tapped);
                let control = enemy("Mountain");
                assert!(b.obj(control).tapped && !g.obj(control).tapped);
            }
            if i == 103 {
                assert!(g.chars(target).types.has_subtype("Forest"))
            } else {
                assert_eq!(g.chars(target).types, b.chars(target).types)
            }
        }
        41 => {
            main(g, B, i);
            assert!(g.can_block(host(), big));
        }
        83 | 98 | 107 | 111 => {
            let c = if i == 111 {
                find(b, "Bonesplitter")
            } else {
                id
            };
            main(g, B, i);
            assert!(!g.is_creature(c));
        }
        84 => {
            main(g, B, i);
            assert!(bands(g))
        }
        85 | 87 | 96 | 97 => {
            main(g, B, i);
            assert_eq!(pt(g, big), pt(b, big));
            assert_eq!(g.chars(big).types, b.chars(big).types)
        }
        92 | 101 => {
            let c = if i == 92 { ally } else { host() };
            main(g, B, i);
            assert_eq!(pt(g, c), pt(b, c));
            assert_eq!(g.chars(c).keywords, b.chars(c).keywords)
        }
        110 | 114 | 118 => {
            let c = if i == 118 {
                find(b, "Snow-Covered Mountain")
            } else {
                id
            };
            let old = pt(g, c);
            main(g, B, i);
            assert_eq!(pt(g, c), old)
        }
        _ => (),
    }
}

// Independent alternatives start before the activation, not from its result.
fn boundaries(b: &Game, i: usize, id: ObjectId, a: &Action) {
    let mut h = b.clone();
    let invalid = |c: &mut mtg_engine::Choices| match i {
        0 | 3 | 4 | 36 | 42 | 64 | 86 => {
            c.targets[0].pop();
        }
        11 => c.targets[0][0] = Target::Player(A),
        32 => c.x -= 1,
        45 => c.targets[1][0] = c.targets[0][0],
        80 | 94 | 95 => c.x += 1,
        _ => unreachable!(),
    };
    match i {
        0 | 3 | 4 | 11 | 32 | 36 | 42 | 45 | 64 | 80 | 86 | 94 | 95 => {
            let mut bad = a.clone();
            let Action::Activate {
                ref mut choices, ..
            } = bad
            else {
                unreachable!()
            };
            invalid(choices);
            assert!(h.submit(A, bad).is_err());
            assert_eq!(h.stack.len(), b.stack.len());
            assert_eq!(h.battlefield, b.battlefield);
            assert_eq!(h.obj(id).tapped, b.obj(id).tapped);
        }
        12 => {
            next(&mut h, i);
            let cards = h.player(A).hand.len();
            assert!(cards > 0);
            sub(&mut h, a.clone());
            settle(&mut h, i);
            assert_eq!(h.player(A).hand.len(), cards);
        }
        16 | 19 | 24 | 28 | 29 => {
            attack(&mut h, i, find(b, ALLY));
            assert!(!can_use(&h, id));
        }
        38 => {
            for c in b.battlefield.iter().copied().take(5) {
                h.dev(mtg_engine::DevOp::Remove { card: c }).unwrap();
            }
            settle(&mut h, i);
            assert!(!can_use(&h, id));
        }
        39 => {
            let def = b.obj(find(b, "Plains")).card.clone();
            h.dev(mtg_engine::DevOp::Put {
                owner: B,
                def,
                zone: Zone::Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            settle(&mut h, i);
            sub(&mut h, a.clone());
            settle(&mut h, 0);
            assert!(!h.obj(find(b, BIG)).tapped);
            assert!(h
                .battlefield
                .iter()
                .any(|&c| h.obj(c).controller == B && h.obj(c).tapped));
        }
        68 => {
            let land = find(b, "Mountain");
            let mut own = a.clone();
            let Action::Activate {
                ref mut choices, ..
            } = own
            else {
                unreachable!()
            };
            choices.targets[0][0] = Target::Object(land);
            sub(&mut h, own);
            settle(&mut h, i);
            main(&mut h, B, i);
            assert!(h.chars(land).types.has_subtype("Swamp"));
            main(&mut h, A, i);
            assert_eq!(h.chars(land).types, b.chars(land).types);
        }
        93 => {
            // Suspect through its own ETB. The chosen creature must be
            // evaluated from its last known state after the cost is paid.
            cast(&mut h, i, "Person of Interest", vec![]);
            let suspect = find(&h, "Person of Interest");
            assert!(kw(&h, suspect, Keyword::Menace));
            let cards = h.player(A).hand.len();
            let pay=h.legal_actions_of_card(A,id).into_iter().find(|a|
                matches!(a,Action::Activate{choices,..}if choices.sacrifice.contains(&suspect)||choices.cost_picks.iter().flatten().any(|&c|c==suspect))).unwrap();
            sub(&mut h, pay);
            assert!(!h.battlefield.contains(&suspect));
            settle(&mut h, i);
            assert_eq!(h.player(A).hand.len(), cards + 2);
        }
        112 => {
            for &c in &b.battlefield {
                if b.obj(c).card.name == "Swamp" {
                    tap(&mut h, c)
                }
            }
            assert!(h.check_action(A, a).is_err());
        }
        116 => {
            let land = *h
                .battlefield
                .iter()
                .find(|&&c| h.obj(c).controller == B && h.obj(c).card.name == "Mountain")
                .unwrap();
            let mut basic = a.clone();
            let Action::Activate {
                ref mut choices, ..
            } = basic
            else {
                unreachable!()
            };
            choices.targets[0][0] = Target::Object(land);
            sub(&mut h, basic);
            settle(&mut h, i);
            assert!(h.obj(id).tapped && !h.battlefield.contains(&land));
        }
        _ => (),
    }
}
