use super::*;
#[path = "leap_alternate.rs"]
mod alternate;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::{Step, Zone};
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
fn idx(r: &Value) -> usize {
    r["case"].as_u64().unwrap() as usize
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, zone: &[ObjectId], n: &str) -> usize {
    zone.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, c: ObjectId, k: Keyword) -> bool {
    g.card_view(c).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a)
    }
    panic!("stalled {:?}", g.pending())
}
fn settle(g: &mut Game) {
    until(g, |s| {
        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
    })
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    if idx(r) == 31 {
        for storm in [false, true] {
            let mut fixture = r["fixture"].clone();
            if storm {
                fixture["players"][0]["hand"] = json!([name(r), "Memnite"]);
            }
            let mut h = mtg_engine::scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fixture).unwrap(),
            )
            .unwrap();
            if storm {
                let rock = h.player(A).hand[1];
                submit(&mut h, Action::cast(rock, vec![]));
                settle(&mut h);
            }
            let attacking = [find(&h, BEAR), find(&h, "Wind Drake")];
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut h,
                Action::DeclareAttackers {
                    attackers: attacking.iter().map(|&x| (x, Target::Player(B))).collect(),
                },
            );
            until(&mut h, |s| {
                matches!(s.pending(), Decision::Priority { player: A, .. })
            });
            let sh = h.player(A).hand[0];
            submit(&mut h, Action::cast(sh, vec![Target::Player(A)]));
            settle(&mut h);
            assert_eq!(
                attacking
                    .iter()
                    .filter(|x| h.battlefield.contains(x))
                    .count(),
                if storm { 0 } else { 1 }
            );
            assert_eq!(count(&h, &h.battlefield, ROCK), 1 + storm as usize);
        }
    }
    let src = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    if idx(r) == 25 && matches!(ai,Action::Activate{source,..}if source==src) {
        submit(&mut g, ai);
        settle(&mut g);
        assert_eq!(g.player(A).hand.len(), 1);
        assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
        return;
    }
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI did not finish")
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if idx(r) == 29 && g.cast_window().is_some() {
        return m.choices.iter().position(|c| c.key == "yes");
    }
    if idx(r) == 9 {
        return m
            .choices
            .iter()
            .position(|c| c.key == "choice:2" || c.key == "player:2");
    }
    if matches!(idx(r), 1 | 34) && s.cards.len() < (if idx(r) == 1 { 2 } else { 4 }) {
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Toggle(id) if !s.cards.contains(&id)))
        {
            return Some(j);
        }
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(c.answer,Answer::Aim(_,false)) || matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow && !choices.kicked));
    }
    None
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    if matches!(idx(r), 24 | 28) {
        let id = find(g, ROCK);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).token = true;
    }
    if idx(r) == 36 {
        let id = find(g, FOE);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    if matches!(idx(r), 5 | 15) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
}
pub(super) fn activate(_: Game, r: &Value, f: &mut Vec<Value>, a: &[Value]) {
    alternate::activate(r, f, a)
}
pub(super) fn resolved(g: &Game, r: &Value) {
    alternate::verify(r);
    let i = idx(r);
    let n = name(r);
    let p = g.player(A);
    let b = g.player(B);
    let mine = |label| count(g, &g.battlefield, label);
    let yard = |label| count(g, &p.graveyard, label);
    let foe = |label| count(g, &b.graveyard, label);
    let lands = |owner| {
        g.battlefield
            .iter()
            .filter(|&&x| {
                g.obj(x).controller == owner
                    && matches!(
                        g.obj(x).card.name.as_str(),
                        "Plains" | "Forest" | "Island" | "Swamp" | "Mountain"
                    )
            })
            .count()
    };
    let buff = |x: &str, k| kw(g, find(g, x), k);
    assert!(yard(n) >= 1, "{n}");
    match i {
        0 => {
            assert_eq!((p.hand.len(), p.library.len(), lands(A)), (1, 17, 11));
            assert!(g.obj(*g.battlefield.last().unwrap()).tapped);
        }
        1 | 3 => {
            let k = if i == 1 { 2 } else { 1 };
            assert_eq!(
                (yard("Plains"), p.library.len(), lands(A)),
                (1, 19 - k, 9 + k)
            );
            assert!(g
                .battlefield
                .iter()
                .rev()
                .take(k)
                .all(|&x| !g.obj(x).tapped));
        }
        2 => assert_eq!(
            (foe("Ornithopter"), mine("Bone Saw"), mine(ROCK)),
            (1, 1, 1)
        ),
        4 => assert_eq!(stats(g, find(g, BEAR)), (1, 1)),
        5 => {
            assert_eq!(p.hand.len(), 1);
            assert!(buff(BEAR, Keyword::Indestructible));
            assert!(!buff(ROCK, Keyword::Indestructible));
        }
        6 => {
            assert_eq!((foe(FOE), mine(FOE)), (1, 0));
            assert_eq!(b.library.len() + lands(B), 19);
        }
        7 => assert!(g.obj(find(g, BEAR)).tapped),
        8 => assert_eq!((p.hand.len(), p.library.len(), yard("Plains")), (2, 16, 1)),
        9 => assert_eq!((b.hand.len(), b.graveyard.len()), (1, 3)),
        10 => assert_eq!((b.hand.len(), b.graveyard.len(), p.hand.len()), (2, 2, 1)),
        11 | 14 => assert_eq!(p.life, 37),
        12 | 17 | 18 | 33 => assert_eq!((yard(BEAR), mine(BEAR), mine(FOE)), (1, 0, 1)),
        13 => {
            let x = g.obj(find(g, BEAR));
            assert!(x.token && x.controller == B);
            assert_eq!(count(g, &p.exile, BEAR), 1);
        }
        15 => {
            assert_eq!(p.hand.len(), 2);
            assert_eq!(stats(g, find(g, BEAR)), (4, 4));
        }
        16 => assert_eq!(p.life, 38),
        19 => assert_eq!(
            (p.library.len(), p.hand.len(), yard("Island"), yard("Swamp")),
            (16, 1, 1, 1)
        ),
        20 => assert_eq!(
            (mine(ROCK), p.hand.len(), count(g, &p.hand, ROCK)),
            (0, 2, 1)
        ),
        21 | 29 => assert_eq!(
            (mine(BEAR), p.library.len()),
            (2, if i == 21 { 10 } else { 18 })
        ),
        22 => assert_eq!((yard(BEAR), p.hand.len(), p.library.len()), (1, 1, 18)),
        23 => {
            assert_eq!(
                (p.library.len(), b.library.len(), foe("Raging Goblin")),
                (10, 16, 0)
            );
            assert_eq!(g.obj(find(g, "Raging Goblin")).controller, A);
        }
        24 | 28 => {
            assert_eq!(mine(ROCK), 2);
            assert_eq!(mine(BEAR), 1);
            assert_eq!(buff(BEAR, Keyword::Indestructible), i == 28);
            assert!(!buff(FOE, Keyword::Indestructible));
        }
        25 => assert_eq!(
            (
                yard(BEAR),
                yard(ROCK),
                yard("Wind Drake"),
                foe(FOE),
                foe("Bone Saw"),
                foe("Ornithopter"),
                lands(A)
            ),
            (1, 1, 1, 1, 1, 1, 10)
        ),
        26 => {
            assert_eq!(p.hand.len(), 1);
            assert!(buff(BEAR, Keyword::Trample));
            assert_eq!(stats(g, find(g, BEAR)), (3, 2));
        }
        27 => assert_eq!(
            (mine(BEAR), foe(FOE), foe("Ornithopter"), mine("Bone Saw")),
            (1, 1, 1, 1)
        ),
        30 => {
            for x in [BEAR, ROCK, "Wind Drake"] {
                assert!(buff(x, Keyword::Trample) && buff(x, Keyword::Infect));
            }
            assert_eq!(stats(g, find(g, BEAR)), (3, 3));
            assert!(!buff(FOE, Keyword::Infect));
        }
        31 => assert_eq!((mine(BEAR), mine(ROCK), mine(FOE)), (1, 1, 1)),
        32 => assert_eq!((p.hand.len(), yard(n), foe(n)), (3, 2, 1)),
        34 => assert_eq!(
            (
                mine("Storm Crow"),
                mine("Wind Drake"),
                mine("Bone Saw"),
                yard("Forest"),
                yard("Shock")
            ),
            (1, 2, 2, 0, 1)
        ),
        35 => assert_eq!(
            (
                yard(ROCK),
                foe("Ornithopter"),
                foe("Bone Saw"),
                mine(BEAR),
                lands(A)
            ),
            (1, 1, 1, 1, 10)
        ),
        36 => {
            for x in [FOE, "Ornithopter", BEAR] {
                let c = g.obj(find(g, x));
                assert!(c.controller == A && !c.tapped && buff(x, Keyword::Haste));
            }
            let mut after = g.clone();
            until(&mut after, |s| s.active == B && s.step == Step::Main1);
            assert_eq!(after.obj(find(&after, FOE)).controller, B);
        }
        _ => unreachable!(),
    }
}
