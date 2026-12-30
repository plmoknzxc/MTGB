use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    decision::Choices,
    DevOp,
    Target::{Object, Player},
    Zone::{self, *},
};
#[track_caller]
fn act(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?}: {e:?}"));
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn advance(g: &mut Game, focus: Option<Target>, done: impl Fn(&Game) -> bool) {
    for _ in 0..200 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickTargets { ref options, .. }
                if focus.is_some_and(|t| options.contains(&t)) =>
            {
                Action::PickTargets {
                    targets: vec![focus.unwrap()],
                }
            }
            Decision::PickOptions {
                purpose: Purpose::PayCost,
                ..
            } => Action::yes(false),
            Decision::PickCards {
                options, max, min, ..
            } if max > 0
                && focus.is_some_and(|t| matches!(t,Object(i)if options.contains(&i)))
                && min <= 1 =>
            {
                Action::PickCards {
                    cards: vec![match focus.unwrap() {
                        Object(i) => i,
                        _ => unreachable!(),
                    }],
                }
            }
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        act(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn pass(g: &mut Game) {
    advance(g, None, quiet)
}
fn next(g: &mut Game) {
    let t = g.turn;
    advance(g, None, |g| g.turn > t && g.step == Step::Main1 && quiet(g))
}
fn find(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .unwrap_or_else(|| panic!("Missing {n}"))
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let c = g.card_view(id);
    (c.power.unwrap(), c.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn add(g: &mut Game, p: PlayerId, id: ObjectId, z: Zone) -> ObjectId {
    let v = g.create_card(p, g.obj(id).card.clone(), z);
    g.refresh();
    v
}
fn put(g: &mut Game, db: &mut mtg_engine::CardDb, p: PlayerId, n: &str, z: Zone) -> ObjectId {
    let id = g.create_card(p, db.get(n).unwrap_or_else(|_| panic!("No {n}")), z);
    g.refresh();
    id
}
#[track_caller]
fn moved(g: &Game, id: ObjectId, z: Zone) -> ObjectId {
    let k = g
        .obj(id)
        .moved_to
        .unwrap_or_else(|| panic!("{} not moved to {z:?}", g.obj(id).card.name));
    assert_eq!(g.obj(k).zone, z);
    k
}
fn casting(g: &Game, p: PlayerId, id: ObjectId) -> bool {
    g.legal_actions_of_card(p, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
}
fn cast(g: &mut Game, id: ObjectId, t: Vec<Target>) {
    act(g, Action::cast(id, t));
    pass(g)
}
fn play(g: &mut Game, id: ObjectId) {
    let a = g
        .legal_actions_of_card(g.pending().player().unwrap(), id)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
        .expect("no play");
    act(g, a);
    pass(g)
}
fn activate(g: &mut Game, id: ObjectId, t: &[Target]) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq(t.iter().copied()))).expect("no activation");
    act(g, a);
    pass(g)
}
fn attack(g: &mut Game, ids: &[ObjectId], target: PlayerId) {
    advance(g, None, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    act(
        g,
        Action::DeclareAttackers {
            attackers: ids.iter().map(|&i| (i, Player(target))).collect(),
        },
    );
    advance(g, None, |g| quiet(g) && g.pending().player() == Some(A));
}
fn tokens(g: &Game, p: PlayerId) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).controller == p && g.obj(id).token)
        .collect()
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}
fn tap(g: &mut Game, id: ObjectId) {
    g.dev(DevOp::Tap {
        card: id,
        tapped: true,
    })
    .unwrap();
    g.refresh()
}
fn setup(g: &mut Game, db: &mut mtg_engine::CardDb, n: &str, p: PlayerId, count: usize) {
    for _ in 0..count {
        put(g, db, p, n, Battlefield);
    }
}
fn mana(g: &mut Game, db: &mut mtg_engine::CardDb, p: PlayerId) {
    for n in ["Mountain", "Island", "Forest", "Swamp", "Plains"] {
        setup(g, db, n, p, 2)
    }
}
fn shock(g: &mut Game, db: &mut mtg_engine::CardDb, id: ObjectId) {
    let x = put(g, db, A, "Shock", Hand);
    cast(g, x, vec![Object(id)])
}
