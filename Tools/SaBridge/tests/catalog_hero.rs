mod support;

use mtg_engine::card::CounterKind;
use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const TEFERI: &str = "Teferi, Hero of Dominaria";

fn advance(g: &mut Game) {
    let (p, a) = match g.pending() {
        Decision::Priority { player } => (player, Action::Pass),
        Decision::DeclareAttackers { player, .. } => {
            (player, Action::DeclareAttackers { attackers: vec![] })
        }
        Decision::DeclareBlockers { player, .. } => {
            (player, Action::DeclareBlockers { blocks: vec![] })
        }
        _ => scenario::default_answer(g).expect("advance"),
    };
    g.submit(p, a).unwrap();
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..100 {
        if done(g) {
            return;
        }
        advance(g);
    }
    panic!("{:?}", g.pending())
}
fn loyalty(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&CounterKind::loyalty())
        .copied()
        .unwrap_or(0)
}
fn setup() -> (Game, ObjectId) {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let s=serde_json::from_value(json!({"name":TEFERI,"players":[
        {"library":vec!["Island";24],"battlefield":["Island","Plains","Island","Island","Plains","Island"],"hand":[TEFERI,TEFERI,"Tome Scour"]},
        {"library":vec!["Forest";24],"battlefield":["Grizzly Bears","Grizzly Bears","Island"],"hand":["Opt"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(&mut db, &s).unwrap();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    advance(&mut g);
    assert!(can_cast(&g, B, "Opt"));
    advance(&mut g);
    let id = *g
        .battlefield
        .iter()
        .find(|&&c| g.obj(c).card.name == TEFERI)
        .unwrap();
    assert_eq!(loyalty(&g, id), 4);
    (g, id)
}
fn can_cast(g: &Game, p: PlayerId, name: &str) -> bool {
    let id = *g
        .player(p)
        .hand
        .iter()
        .find(|&&c| g.obj(c).card.name == name)
        .unwrap();
    g.legal_actions_of_card(p, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. }))
}
fn ability(g: &Game, id: ObjectId, i: usize, tgt: Option<ObjectId>) -> Option<Action> {
    g.legal_actions_of_card(A, id).into_iter().find(|a| {
        matches!(a,Action::Activate{index,choices,..} if
        *index==i&&choices.targets.iter().flatten().copied().eq(tgt.map(Target::Object)))
    })
}

#[test]
fn delay() {
    let (mut g, id) = setup();
    let a = ability(&g, id, 0, None).unwrap();
    g.submit(A, a).unwrap();
    assert_eq!(loyalty(&g, id), 5);
    until(&mut g, |g| g.stack.is_empty());
    assert_eq!(g.player(A).hand.len(), 3);
    until(&mut g, |g| !g.stack.is_empty());
    let item = &g.stack[0];
    assert_eq!(g.step, Step::End);
    assert_eq!(item.source, id);
    assert!(item.ctx.more.as_ref().is_some_and(|m| m.triggered));
    until(&mut g, |g| {
        matches!(g.pending(), Decision::PickCards { .. })
    });
    let Decision::PickCards {
        player: A,
        source: Some(src),
        purpose: Purpose::ChooseCard,
        options,
        min: 0,
        max: 2,
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    assert_eq!(src, id);
    assert_eq!(options.len(), 5);
    for n in 0..=2 {
        let mut branch = g.clone();
        branch
            .submit(
                A,
                Action::PickCards {
                    cards: options[..n].to_vec(),
                },
            )
            .unwrap();
        for (i, c) in options.iter().enumerate() {
            assert_eq!(branch.obj(*c).tapped, i >= n)
        }
    }
}
#[test]
fn tuck() {
    for own in [false, true] {
        let (mut g, id) = setup();
        let land = g.battlefield[0];
        assert!(ability(&g, id, 1, Some(land)).is_none());
        let bear = *g
            .battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == "Grizzly Bears")
            .unwrap();
        let target = if own { id } else { bear };
        let a = ability(&g, id, 1, Some(target)).unwrap();
        g.submit(A, a).unwrap();
        assert_eq!(loyalty(&g, id), 1);
        until(&mut g, |g| g.stack.is_empty());
        assert!(!g.battlefield.contains(&target));
        let lib = &g.player(if own { A } else { B }).library;
        assert_eq!(g.obj(lib[lib.len() - 3]).card.name, g.obj(target).card.name);
    }
    support::record(TEFERI);
}
#[test]
fn emblem() {
    let (mut g, id) = setup();
    for _ in 0..4 {
        let a = ability(&g, id, 0, None).unwrap();
        g.submit(A, a).unwrap();
        until(&mut g, |g| g.active == B);
        until(&mut g, |g| g.active == A && g.step == Step::Main1);
    }
    let a = ability(&g, id, 2, None).unwrap();
    g.submit(A, a).unwrap();
    assert!(!g.battlefield.contains(&id));
    until(&mut g, |g| g.stack.is_empty());
    assert_eq!(g.mem.command.len(), 1);
    let emblem = g.mem.command[0];
    assert_eq!(
        g.obj(emblem).card.name,
        "Emblem — Teferi, Hero of Dominaria"
    );
    assert_eq!(g.effect_host(emblem), id);
    until(&mut g, |g| {
        matches!(g.pending(), Decision::PickTargets { .. })
    });

    let Decision::PickTargets {
        player: A,
        source: Some(src),
        purpose: Purpose::TriggerTargets,
        options,
        min: 1,
        max: 1,
    } = g.pending()
    else {
        panic!()
    };
    assert!(g.mem.command.contains(&src));
    assert_eq!(options.len(), 3);
    let Target::Object(target) = options[0] else {
        panic!()
    };
    g.submit(
        A,
        Action::PickTargets {
            targets: vec![options[0]],
        },
    )
    .unwrap();
    assert_eq!(g.stack[0].source, src);
    until(&mut g, |g| g.stack.is_empty());
    assert!(!g.battlefield.contains(&target));
    assert_eq!(g.player(B).exile.len(), 1);
}
