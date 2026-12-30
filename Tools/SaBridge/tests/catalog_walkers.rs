mod support;

use mtg_engine::card::CounterKind;
use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const TEFERI: &str = "Teferi, Time Raveler";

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
        {"library":vec!["Island";10],"battlefield":["Island","Plains","Island","Island","Plains","Island"],"hand":[TEFERI,TEFERI,"Tome Scour"]},
        {"library":vec!["Forest";10],"battlefield":["Grizzly Bears","Grizzly Bears","Island"],"hand":["Opt"]}],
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
fn bounce_or_draw() {
    for targeted in [false, true] {
        let (mut g, id) = setup();
        let bear = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == "Grizzly Bears")
            .unwrap();
        assert!(ability(&g, id, 1, Some(id)).is_none());
        let a = ability(&g, id, 1, targeted.then_some(bear)).unwrap();
        g.submit(A, a).unwrap();
        assert_eq!(loyalty(&g, id), 1);
        assert_eq!(g.stack[0].ctx.more.as_ref().unwrap().ability_index, Some(1));
        advance(&mut g);
        advance(&mut g);
        assert_eq!(g.player(A).hand.len(), 3);
        assert_eq!(g.player(B).hand.len(), 1 + usize::from(targeted));
        assert_eq!(g.battlefield.contains(&bear), !targeted);
        assert!(ability(&g, id, 0, None).is_none());
    }
    support::record(TEFERI);
}
#[test]
fn sorcery_windows_and_expiration() {
    let (mut g, id) = setup();
    g.submit(A, ability(&g, id, 0, None).unwrap()).unwrap();
    assert_eq!(loyalty(&g, id), 5);
    advance(&mut g);
    assert!(!can_cast(&g, B, "Opt"));
    advance(&mut g);
    until(&mut g, |g| g.active == B && g.step == Step::Main1);
    assert!(can_cast(&g, B, "Opt"));
    g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
        .unwrap();
    advance(&mut g);
    assert!(can_cast(&g, A, "Tome Scour"));
    until(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    assert!(!can_cast(&g, A, "Tome Scour"));
}
#[test]
fn split_combat_and_kill() {
    let (mut g, id) = setup();
    until(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { player: B, .. })
    });
    let Decision::DeclareAttackers {
        candidates,
        defenders,
        ..
    } = g.pending()
    else {
        unreachable!()
    };
    assert!(defenders.contains(&Target::Object(id)));
    for split in [true, false] {
        let mut g = g.clone();
        let to = if split {
            Target::Player(A)
        } else {
            Target::Object(id)
        };
        g.submit(
            B,
            Action::DeclareAttackers {
                attackers: vec![(candidates[0], Target::Object(id)), (candidates[1], to)],
            },
        )
        .unwrap();
        until(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.player(A).life, if split { 18 } else { 20 });
        assert_eq!(g.battlefield.contains(&id), split);
        if split {
            assert_eq!(loyalty(&g, id), 2);
        }
    }
}
#[test]
fn same_name_keep_one() {
    let (mut g, id) = setup();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    advance(&mut g);
    advance(&mut g);
    assert!(matches!(
        g.pending(),
        Decision::PickCards {
            purpose: Purpose::LegendKeep,
            ..
        }
    ));
    g.submit(A, Action::PickCards { cards: vec![id] }).unwrap();
    assert!(g.battlefield.contains(&id));
    assert_eq!(g.player(A).graveyard.len(), 1);
}
