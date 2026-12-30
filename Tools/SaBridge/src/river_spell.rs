//! Real spell casts with independently checked AI and client choices.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const FLY: &str = "Wind Drake";
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..250 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn settled(s: &Game) -> bool {
    s.stack.is_empty()
        && s.cast_window().is_none()
        && matches!(s.pending(), Decision::Priority { .. })
}
fn settle(g: &mut Game) {
    until(g, settled)
}
fn next(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |s| {
        s.turn > g.turn && s.step == Step::Main1 && settled(s)
    });
    h
}

pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];
    if i(r) == 82 {
        g.players[B.0 as usize].life = 5;
    }
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..160 {
        if i(r) == 82 && g.player(B).life <= 0 {
            assert_eq!(g.player(B).life, 0);
            return;
        }
        if settled(&g) {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI stalled {:?}", g.pending());
}

fn variant(r: &Value, setup: impl FnOnce(&mut Value)) -> Game {
    let mut fx = r["fixture"].clone();
    setup(&mut fx["players"]);
    mtg_engine::scenario::build(
        &mut practice::catalog_db(&[]),
        &serde_json::from_value(fx).unwrap(),
    )
    .unwrap()
}

fn i(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize - 7176
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    use std::sync::Arc;
    let t = match i(r) {
        2 | 22 | 123 => Some(BEAR),
        18 | 63 | 99 => Some(FOE),
        107 => Some("Island"),
        114 => Some(ROCK),
        _ => None,
    };
    if let Some(t) = t {
        let id = if i(r) == 107 {
            *g.battlefield
                .iter()
                .find(|&&x| g.obj(x).controller == B && g.obj(x).card.name == t)
                .unwrap()
        } else {
            find(g, t)
        };
        Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    if matches!(i(r), 21 | 23 | 91) {
        let id = find(g, BEAR);
        Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if i(r) == 95 {
        let id = find(g, "Bone Saw");
        let t = find(g, FOE);
        Arc::make_mut(&mut g.objects[id.0 as usize]).attached_to = Some(t);
    }
    if i(r) == 59 {
        let mut db = practice::catalog_db(&[]);
        g.create_card(A, db.get("Bone Saw").unwrap(), mtg_engine::Zone::Sideboard);
    }
    g.refresh();
}
#[path = "river_spell_extra.rs"]
mod extra;
pub(super) fn activate(g: Game, r: &Value, _f: &mut Vec<Value>, _a: &[Value]) {
    extra::check(&g, r);
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let pos = |k: &str| m.choices.iter().position(|c| c.key == k);
    let second = r["second"] == true;
    let k = i(r);
    if k == 13 && pos("choice:2").is_some() {
        return pos("choice:2");
    }
    if matches!(k, 10 | 11 | 41 | 75) {
        for &id in &g.battlefield {
            if g.obj(id).controller == B && g.obj(id).card.name == "Island" {
                if let Some(j) = pos(&format!("card:{}", id.0 + 1)) {
                    return Some(j);
                }
            }
        }
    }
    if s.hand_menu.is_some() {
        return pos(if second { "choice:1" } else { "choice:0" });
    }
    if let Some(p) = &s.cast_path {
        if p.modes.is_none() && k == 58 {
            return pos(if second { "choice:1" } else { "choice:0" });
        }
        if m.kind == "InputSelectTargets"
            && p.current.len() >= if matches!(k, 0 | 5 | 42 | 47) { 2 } else { 1 }
        {
            return pos("ok");
        }
    }
    if let Some(j) = pos("player:2") {
        return Some(j);
    }
    if k == 0 && s.cast_path.as_ref().is_some_and(|p| !p.current.is_empty()) {
        return pos(&format!("card:{}", find(g, FLY).0 + 1));
    }
    let target = match k {
        0 | 2 | 3 | 21 | 23 | 24 | 37 | 40 | 49 | 62 | 65 | 69 | 74 | 81 | 84 | 86 | 88 | 94
        | 98 | 105 | 119 | 124
            if !(k == 21 && s.cards.is_empty() && s.aiming.is_some()) =>
        {
            BEAR
        }
        10 | 11 | 41 | 75 => "Island",
        25 | 89 => BEAR,
        27 | 44 | 55 => FLY,
        46 => "Glorious Anthem",
        101 | 114 | 122 => ROCK,
        121 => "Mind Stone",
        123 => "Colossal Dreadmaw",
        _ => FOE,
    };
    let size = match k {
        5 | 42 | 47 | 34 | 66 | 67 | 106 => 2,
        93 => 3,
        _ => 1,
    };
    if !s.new_targets.is_empty()
        || !s.cards.is_empty()
        || m.choices
            .iter()
            .any(|c| matches!(c.answer, Answer::Toggle(_) | Answer::PickNewTarget(_)))
    {
        if s.cards.len() + s.new_targets.len() < size {
            for preferred in [true, false] {
                if let Some(j) = m.choices.iter().position(|c| match c.answer {
                    Answer::Toggle(id) => {
                        !s.cards.contains(&id) && (!preferred || g.obj(id).card.name == target)
                    }
                    Answer::PickNewTarget(t) => {
                        !s.new_targets.contains(&t)
                            && (!preferred
                                || matches!(t,Target::Object(id) if g.obj(id).card.name==target))
                    }
                    _ => false,
                }) {
                    return Some(j);
                }
            }
        } else if let Some(j) = pos("ok") {
            return Some(j);
        }
    }
    if let Some(j) = g
        .battlefield
        .iter()
        .chain(g.player(A).graveyard.iter())
        .filter(|&&id| g.obj(id).card.name == target)
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    if let Some(j) = pos("yes") {
        return Some(j);
    }
    None
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let p = g.player(A);
    let b = g.player(B);
    let n = name(r);
    let k = i(r);
    let hand = |n| count(g, &p.hand, n);
    let yard = |n| count(g, &p.graveyard, n);
    let foe = |n| count(g, &b.graveyard, n);
    let field = |n| count(g, &g.battlefield, n);
    let ex = |n| count(g, &b.exile, n);
    let obj = |n| g.obj(find(g, n));
    let pt = |n| stats(g, find(g, n));
    let has = |n, key| kw(g, find(g, n), key);
    let plus = |n| {
        obj(n)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    use Keyword::*;
    match k {
        0 => {
            assert_eq!(pt(BEAR), (3, 2));
            assert_eq!(pt(FLY), (3, 2));
            assert!(has(BEAR, Lifelink) && has(FLY, Lifelink));
        }
        1 => {
            assert_eq!(b.hand.len(), 2);
            assert_eq!(count(g, &p.exile, n), 1)
        }
        2 => {
            assert!(!obj(BEAR).tapped);
            assert!(!g.can_block(find(g, FOE), find(g, BEAR)))
        }
        3 => assert!(pt(BEAR) == (4, 2) && has(BEAR, Indestructible)),
        4 => assert_eq!((foe(FOE), foe(FLY)), (1, 1)),
        5 => assert_eq!(hand(BEAR) + hand(FLY), 2),
        6 | 28 | 50 | 79 | 92 | 96 | 126 => assert_eq!(foe(FOE), 1),
        7 => assert_eq!(p.hand.len(), 2),
        8 => assert_eq!(p.hand.len(), 3),
        9 | 32 => assert_eq!(count(g, &b.hand, FOE), 1),
        10 => assert_eq!((foe("Island"), b.hand.len()), (1, 2)),
        11 => assert_eq!(
            (foe("Island"), foe(ROCK), foe(BEAR), b.library.len()),
            (1, 1, 1, 12)
        ),
        12 => assert_eq!(
            (p.graveyard.len(), b.graveyard.len(), yard(BEAR), foe(FOE)),
            (7, 6, 1, 1)
        ),
        13 => assert_eq!(
            (p.hand.len(), b.graveyard.len(), yard(BEAR), obj(FOE).damage),
            (0, 2, 1, 2)
        ),
        14 => assert_eq!((p.hand.len(), foe(FOE)), (1, 1)),
        15 => assert_eq!((p.hand.len(), p.library.len()), (1, 18)),
        16 => assert_eq!((foe("Shock"), b.life), (1, 38)),
        17 => assert_eq!(p.hand.len(), 1),
        18 => assert_eq!(g.obj(*b.library.last().unwrap()).card.name, FOE),
        19 => assert_eq!((g.battlefield.len(), p.hand.len()), (11, 1)),
        20 => assert_eq!(foe("Shock"), 1),
        21 => assert_eq!((foe(FOE), plus(BEAR)), (1, 2)),
        22 => assert_eq!((p.life, obj(BEAR).tapped), (43, false)),
        23 => assert!(has(BEAR, DoubleStrike) && p.hand.len() == 1),
        24 | 105 => assert_eq!(pt(BEAR), if k == 24 { (5, 5) } else { (6, 6) }),
        25 | 89 => assert_eq!(foe(BEAR), 1),
        26 => assert_eq!(hand("Glacial Ray"), 1),
        27 => assert_eq!(
            (has(FOE, CantBlock), has(FLY, CantBlock), obj(FLY).damage),
            (true, true, 1)
        ),
        29 => assert_eq!((p.hand.len(), field("Island")), (2, 3)),
        30 | 58 | 61 | 85 | 128 => assert_eq!(ex(FOE), 1),
        31 => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).token && g.characteristics(id).types.has_subtype("Snake"))
                .count(),
            2
        ),
        33 => assert_eq!(g.obj(b.library[0]).card.name, FOE),
        34 => assert_eq!(p.library.len(), 17),
        35 => assert_eq!(b.exile.len(), 1),
        36 => assert_eq!((obj(FOE).damage, p.life), (3, 43)),
        37 => {
            assert_eq!(pt(BEAR), (3, 3));
            assert_eq!(next(g).player(A).hand.len(), 1)
        }
        38 => assert_eq!((foe("Baleful Strix"), p.hand.len()), (1, 1)),
        39 => assert_eq!(obj(FOE).damage, 2),
        40 => assert!(!obj(BEAR).tapped && field(BEAR) == 1),
        41 | 75 => assert_eq!(foe("Island"), 1),
        42 | 47 => assert_eq!(
            (p.hand.len(), p.library.len(), p.graveyard.len()),
            (1, 21, 1)
        ),
        43 => assert_eq!((p.life, b.life), (40, 40)),
        44 => assert_eq!(foe(FLY), 1),
        45 => assert_eq!(obj(FOE).damage, 3),
        46 => assert_eq!(foe("Glorious Anthem"), 1),
        48 => assert_eq!(b.life, 38),
        49 => assert!(
            pt(BEAR) == (5, 5) && has(BEAR, Trample) && kw(&next(g), find(g, BEAR), Trample)
        ),
        51 => assert_eq!(foe(FOE), 1),
        52 => assert_eq!(obj(FOE).damage, 0),
        53 => assert_eq!((p.hand.len(), p.graveyard.len()), (1, 2)),
        54 => assert_eq!(plus(BEAR), 1),
        55 => assert!(
            pt(FLY) == (3, 3)
                && !has(FLY, Flying)
                && g.characteristics(find(g, FLY))
                    .types
                    .has_subtype("Elephant")
        ),
        56 => assert_eq!(p.hand.len(), 1),
        57 => assert_eq!((yard(BEAR), pt(FLY), pt(FOE)), (1, (1, 1), (1, 1))),
        59 => assert_eq!((hand("Bone Saw"), count(g, &p.exile, n)), (1, 1)),
        60 => assert_eq!((b.library.len(), obj(ROCK).controller), (7, A)),
        62 => assert_eq!(pt(BEAR), (7, 7)),
        63 => assert!(
            obj(FOE).controller == A
                && !obj(FOE).tapped
                && has(FOE, Haste)
                && (5..=10).contains(&pt(FOE).0)
        ),
        64 => assert!(obj(FOE).tapped && has(FOE, SkipNextUntap)),
        65 => assert!((2..=8).contains(&pt(BEAR).0)),
        66 => assert_eq!((p.exile.len(), obj(FOE).damage), (2, 2)),
        67 => assert_eq!((p.exile.len(), b.life), (2, 38)),
        68 => assert_eq!((p.exile.len(), next(g).player(A).hand.len()), (1, 1)),
        69 => assert!(
            pt(BEAR) == (3, 2)
                && has(BEAR, FirstStrike)
                && kw(&next(g), find(g, BEAR), FirstStrike)
        ),
        70 => assert_eq!(p.life, 60),
        71 => assert_eq!((yard(BEAR), pt(FOE)), (1, (2, 2))),
        72 => assert_eq!((p.life, plus(BEAR)), (44, 2)),
        73 => assert_eq!((b.hand.len(), b.library.len()), (2, 14)),
        74 => assert!(has(BEAR, FirstStrike) && pt(BEAR) == (3, 2)),
        76 => assert_eq!(p.hand.len(), 1),
        77 => assert!(p.hand.len() == 1 && g.cant_block(find(g, FOE))),
        78 => assert_eq!((p.library.len(), hand("Shock")), (17, 1)),
        80 => assert_eq!(ex(ROCK), 1),
        81 => assert!(
            pt(BEAR) == (4, 4)
                && has(BEAR, Flying)
                && g.characteristics(find(g, BEAR)).types.has_subtype("Horror")
        ),
        82 => assert_eq!((b.life, p.hand.len(), g.battlefield.len()), (35, 0, 1)),
        83 => assert!(b.hand.len() == 1 && has("Changeling Outcast", Menace)),
        84 => assert!(has(BEAR, DoubleStrike) && pt(BEAR) == (3, 3)),
        86 => assert!(pt(BEAR) == (4, 4) && has(BEAR, Trample) && has(BEAR, MustBeBlocked)),
        87 | 88 => assert_eq!(pt(BEAR), (4, 4)),
        90 => assert_eq!(p.hand.len(), 1),
        91 => assert_eq!(pt(FOE), (1, 1)),
        93 => assert_eq!((b.library.len(), b.graveyard.len()), (12, 4)),
        94 => assert!(has(BEAR, Flying)),
        95 => assert_eq!((foe(FOE), foe("Bone Saw")), (1, 1)),
        97 => assert_eq!((b.hand.len(), hand("Walking Corpse")), (2, 1)),
        98 => assert!(has(BEAR, Indestructible) && has(BEAR, Hexproof)),
        99 => assert!(
            obj(FOE).controller == A && !obj(FOE).tapped && has(FOE, Haste) && has(FOE, Menace)
        ),
        100 => assert_eq!(g.obj(b.library[b.library.len() - 3]).card.name, "Shock"),
        101 => assert_eq!((foe(ROCK), p.life), (1, 43)),
        102 => {
            assert!(pt(BEAR) == (4, 2) && has(BEAR, Haste) && obj(BEAR).controller == A);
            let h = next(g);
            assert_eq!(count(&h, &h.player(B).graveyard, BEAR), 1)
        }
        103 => assert!(has(ROCK, Flying) && !has(BEAR, Flying)),
        104 => assert_eq!(p.hand.len(), 2),
        106 => assert_eq!(p.graveyard.len(), 3),
        107 => {
            let h = next(g);
            assert!(h
                .battlefield
                .iter()
                .any(|&id| h.obj(id).controller == B && h.obj(id).tapped))
        }
        108 => assert_eq!(
            (p.library.len(), p.graveyard.len(), g.battlefield.len()),
            (18, 2, 12)
        ),
        109 => assert_eq!(b.library.len(), 11),
        110 => assert!(obj(FOE).tapped && p.hand.len() == 1),
        111 | 117 => assert_eq!(b.hand.len(), 2),
        112 => assert_eq!(p.hand.len(), 2),
        113 => assert!(obj(ROCK).tapped && !obj(FOE).tapped),
        114 => assert!(obj(ROCK).controller == A && has(ROCK, Haste) && !obj(ROCK).tapped),
        115 => assert_eq!(
            (b.hand.len(), b.library.len(), b.life, p.life),
            (1, 14, 39, 41)
        ),
        116 => assert!(obj(FOE).tapped),
        118 => assert_eq!((foe("Shock"), p.life), (1, 38)),
        119 => assert_eq!(pt(BEAR), (6, 6)),
        120 => assert_eq!(field("Forest"), 3),
        121 => assert_eq!((p.life, foe("Mind Stone")), (42, 1)),
        122 => assert_eq!(foe(ROCK), 1),
        123 => assert!(obj("Colossal Dreadmaw").damage > 0 && !obj(BEAR).tapped),
        124 => assert!(
            has(BEAR, Flying)
                && pt(BEAR) == (4, 4)
                && g.characteristics(find(g, BEAR)).types.has_subtype("Dragon")
        ),
        125 => assert_eq!(foe(FOE), 1),
        127 => assert_eq!(p.hand.len(), 2),
        _ => panic!("unverified {n}"),
    }
}
