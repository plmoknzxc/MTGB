mod support;

use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::{
    scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target, Zone,
};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const VAC: &str = "Ghost Vacuum";

fn game(n: usize) -> Game {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let mut field = vec![VAC, VAC];
    field.extend(vec!["Island"; n]);
    let s = serde_json::from_value(json!({"name":VAC,"players":[
        {"library":vec!["Island";8],"battlefield":field,"graveyard":["Opt","Grizzly Bears"]},
        {"library":vec!["Forest";8],"graveyard":["Grizzly Bears","Wall of Omens"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    scenario::build(&mut db, &s).unwrap()
}
fn advance(g: &mut Game) {
    let (p, a) = match g.pending() {
        Decision::Priority { player } => (player, Action::Pass),
        _ => scenario::default_answer(g).expect("advance"),
    };
    g.submit(p, a).unwrap();
}
fn next_main(g: &mut Game) {
    let turn = g.turn + 2;
    for _ in 0..120 {
        if g.turn == turn
            && g.step == Step::Main1
            && g.pending() == (Decision::Priority { player: A })
        {
            return;
        }
        advance(g);
    }
    panic!("{:?}", g.pending())
}
fn activate(g: &Game, source: ObjectId, target: Option<ObjectId>) -> Option<Action> {
    g.legal_actions_of_card(A,source).into_iter().find(|a|matches!(a,Action::Activate{index,choices,..} if
        *index==usize::from(target.is_none())&&choices.targets.iter().flatten().copied().eq(target.map(Target::Object))))
}
fn use_ability(g: &mut Game, source: ObjectId, target: Option<ObjectId>) {
    g.submit(A, activate(g, source, target).unwrap()).unwrap();
    advance(g);
    advance(g);
}
#[test]
fn linked_only_to_this_permanent() {
    let mut g = game(6);
    let (a, b) = (g.battlefield[0], g.battlefield[1]);
    let opp = g.player(B).graveyard[0];
    let own = g.player(A).graveyard[1];
    assert!(activate(&g, a, Some(b)).is_none());
    use_ability(&mut g, a, Some(opp));
    assert!(g.obj(a).tapped);
    assert!(activate(&g, a, None).is_none());
    use_ability(&mut g, b, Some(own));
    next_main(&mut g);
    let spell = g.player(A).graveyard[0];
    use_ability(&mut g, a, Some(spell));
    next_main(&mut g);
    use_ability(&mut g, a, None);
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&id| g.obj(id).card.name == VAC));
    assert!(g.battlefield.contains(&b));
    let creatures: Vec<_> = g
        .battlefield
        .iter()
        .filter(|&&c| g.card_view(c).power.is_some())
        .copied()
        .collect();
    assert_eq!(creatures.len(), 1);
    let id = creatures[0];
    for _ in 0..2 {
        let c = g.card_view(id);
        assert_eq!(
            (c.controller, c.owner, c.power, c.toughness),
            (A, B, Some(1), Some(1))
        );
        assert!(c.keywords.contains(&Keyword::Flying));
        assert!(
            c.counters
                .contains(&(CounterKind::Named("FLYING".into()), 1)),
            "{:?}",
            c.counters
        );
        let state = g.characteristics(id);
        assert!(state.types.has_subtype("Spirit") && state.types.has_subtype("Bear"));
        assert_eq!(g.obj(g.obj(own).moved_to.unwrap()).zone, Zone::Exile);
        assert_eq!(g.obj(g.obj(spell).moved_to.unwrap()).zone, Zone::Exile);
        next_main(&mut g);
    }
    support::record(VAC);
}
#[test]
fn timing_cost_and_returned_trigger() {
    let g = game(5);
    assert!(activate(&g, g.battlefield[0], None).is_none());
    let mut g = game(6);
    let (a, b) = (g.battlefield[0], g.battlefield[1]);
    let wall = g.player(B).graveyard[1];
    g.submit(A, activate(&g, a, Some(wall)).unwrap()).unwrap();
    assert!(activate(&g, b, None).is_none());
    g.submit(A, activate(&g, b, Some(wall)).unwrap()).unwrap();
    for _ in 0..4 {
        advance(&mut g);
    }
    next_main(&mut g);
    let n = g.player(A).hand.len();
    use_ability(&mut g, b, None);
    assert_eq!(g.stack.len(), 1);
    advance(&mut g);
    advance(&mut g);
    assert_eq!(g.player(A).hand.len(), n + 1);
}
