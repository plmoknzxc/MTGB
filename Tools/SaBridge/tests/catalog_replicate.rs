use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const CONSIGN: &str = "Consign to Memory";

fn setup(name: &str) -> Game {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let s=serde_json::from_value(json!({"name":"stack abilities","players":[
    {"hand":[name],"battlefield":["Island","Island","Island"],"library":["Island","Island"]},
    {"hand":["Ornithopter",CONSIGN,"Wall of Omens"],"battlefield":["Island","Island","Plains","Plains","Merfolk Looter"],"library":["Forest","Forest"]}],
    "start":{"turn":2,"active":1,"phase":"main1"}})).unwrap();
    scenario::build(&mut db, &s).unwrap()
}

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}
fn response(g: &Game, p: PlayerId, name: &str, i: usize, n: u32) -> Option<Action> {
    let card = *g
        .player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)?;
    let id = g.stack_item_object(i)?;
    let mut act = g.legal_actions_of_card(p, card).into_iter().find(
        |a| matches!(a,Action::Cast{choices,..} if choices.targets==[vec![Target::Object(id)]]),
    )?;
    if let Action::Cast { choices, .. } = &mut act {
        choices.times = n;
    }
    g.check_action(p, &act).ok()?;
    Some(act)
}
#[test]
fn ability_target_is_not_its_source() {
    for name in [CONSIGN, "Stifle", "Disallow"] {
        for etb in [false, true] {
            let mut g = setup(name);
            let source = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Merfolk Looter")
                .unwrap();
            if etb {
                g.submit(B, Action::cast(g.player(B).hand[2], vec![]))
                    .unwrap();
                resolve(&mut g);
            } else {
                let a = g
                    .legal_actions_of_card(B, source)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                g.submit(B, a).unwrap();
            }
            assert_eq!(g.stack.len(), 1);
            assert_ne!(g.stack_item_object(0), Some(g.stack[0].source));
            let permanent = g.stack[0].source;
            pass(&mut g);
            let action = response(&g, A, name, 0, 0);
            assert_eq!(action.is_some(), etb || name != CONSIGN, "{name} {etb}");
            if let Some(a) = action {
                g.submit(A, a).unwrap();
                resolve(&mut g);
                assert!(g.stack.is_empty());
                assert!(g.battlefield.contains(&permanent));
                assert_eq!(g.player(B).library.len(), 2);
            }
        }
    }
}

#[test]
fn counter_only_the_copy_trigger() {
    let mut g = setup(CONSIGN);
    g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
        .unwrap();
    pass(&mut g);
    assert!(response(&g, A, CONSIGN, 0, 3).is_none());
    g.submit(A, response(&g, A, CONSIGN, 0, 2).unwrap())
        .unwrap();
    assert_eq!(g.stack.len(), 3);
    assert_eq!(g.stack[1].source, g.stack[2].source);
    assert_ne!(g.stack_item_object(1), g.stack_item_object(2));
    let mut copies = g.clone();
    resolve(&mut copies);
    assert_eq!(copies.stack.len(), 4);
    assert!(copies.stack[2..]
        .iter()
        .all(|s| copies.obj(s.source).token && s.targets == copies.stack[1].targets));
    pass(&mut g);
    assert!(response(&g, B, CONSIGN, 1, 0).is_none());
    g.submit(B, response(&g, B, CONSIGN, 2, 1).unwrap())
        .unwrap();
    resolve(&mut g);
    let Decision::PickTargets {
        purpose: Purpose::NewTargets,
        options,
        ..
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    let t = Target::Object(g.stack_item_object(0).unwrap());
    assert!(
        options.contains(&t) && options.contains(&Target::Object(g.stack_item_object(2).unwrap()))
    );
    let mut redirected = g.clone();
    redirected
        .submit(B, Action::PickTargets { targets: vec![t] })
        .unwrap();
    assert_eq!(redirected.stack.last().unwrap().targets, [vec![t]]);
    let trigger = Target::Object(g.stack_item_object(2).unwrap());
    g.submit(
        B,
        Action::PickTargets {
            targets: vec![trigger],
        },
    )
    .unwrap();
    resolve(&mut g);
    assert_eq!(g.stack.len(), 3);
    assert!(g.stack.iter().all(|s| s.card.is_some()));
    resolve(&mut g);
    resolve(&mut g);
    assert!(g.stack.is_empty());
    assert_eq!(g.player(A).graveyard.len(), 1);
    assert_eq!(g.player(B).graveyard.len(), 2);
}
