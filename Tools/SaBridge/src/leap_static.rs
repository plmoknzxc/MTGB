use super::*;
#[path = "leap_reductions.rs"]
mod reductions;
#[path = "leap_replacements.rs"]
mod replacements;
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
    let src = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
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
pub(super) fn pick(_: &Game, _: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}
pub(super) fn prepare(_: &mut Game, _: &Value) {}
pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, v: &[Value]) {
    replacements::activate(r, f, v);
    if matches!(idx(r), 0 | 3 | 22 | 33) {
        super::super::stride_tests::trigger::branch(r, f, v);
    }
    if matches!(idx(r), 18 | 24 | 25 | 36 | 50) {
        let mut row = r.clone();
        row["case"] = json!(4000 + idx(r));
        super::super::stride_tests::passive::attached::activate(g, &row, f, v);
    }
}
pub(super) fn resolved(g: &Game, r: &Value) {
    reductions::verify(r);
    replacements::verify(r);
    let i = idx(r);
    let n = name(r);
    if matches!(i, 68 | 70 | 75 | 80 | 83 | 84) {
        let host = g.obj(find(g, n)).attached_to.unwrap();
        assert_eq!(host, find(g, BEAR));
        let types = &g.characteristics(host).types;
        use mtg_engine::mana::Color;
        match i {
            68 => {
                assert_eq!(stats(g, host), (0, 1));
                assert!(types.has_subtype("Insect") && kw(g, host, Keyword::Indestructible));
            }
            84 => {
                assert_eq!(stats(g, host), (0, 4));
                assert!(types.has_subtype("Treefolk"));
            }
            80 | 83 => {
                let mut fx = r["fixture"].clone();
                fx["players"][0]["hand"] = json!([n, "Unsummon"]);
                let mut test = mtg_engine::scenario::build(
                    &mut practice::catalog_db(&[]),
                    &serde_json::from_value(fx).unwrap(),
                )
                .unwrap();
                let bear = find(&test, BEAR);
                let spell = test.player(A).hand[1];
                let ward = test.player(A).hand[0];
                let bounce = |x| Action::cast(spell, vec![Target::Object(x)]);
                assert!(test.check_action(A, &bounce(bear)).is_ok());
                submit(&mut test, Action::cast(ward, vec![Target::Object(bear)]));
                settle(&mut test);
                assert_eq!(test.check_action(A, &bounce(bear)).is_err(), i == 80);
                assert!(test.check_action(A, &bounce(find(&test, ROCK))).is_ok());
                if i == 83 {
                    assert!(kw(g, host, Keyword::Protection(Color::G)))
                }
            }
            75 => assert!(!g.can_block(find(g, FOE), host)),
            70 => {
                let mut combat = g.clone();
                until(&mut combat, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut combat,
                    Action::DeclareAttackers {
                        attackers: vec![(host, Target::Player(B))],
                    },
                );
                until(&mut combat, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                let blocker = find(&combat, FOE);
                submit(
                    &mut combat,
                    Action::DeclareBlockers {
                        blocks: vec![(blocker, host)],
                    },
                );
                until(&mut combat, |g| g.step == Step::Main2);
                for x in [host, blocker] {
                    assert!(combat.battlefield.contains(&x));
                    assert_eq!(combat.obj(x).damage, 0);
                }
            }
            _ => unreachable!(),
        }
    }
    if i != 81 {
        assert!(
            g.battlefield
                .iter()
                .any(|&id| g.obj(id).controller == A && g.obj(id).card.name == n),
            "{} missing",
            n
        );
    }
    if matches!(i, 18 | 24 | 25 | 36 | 50) {
        super::super::stride_tests::passive::attached::verify(g, 4000 + i as u64, n);
    }
}
