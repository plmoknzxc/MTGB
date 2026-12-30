use super::*;
use mtg_engine::{
    card::{CardType, CounterKind},
    scenario, Event, Zone,
};
fn submit(g: &mut Game, a: Action) -> Vec<Event> {
    g.submit(g.pending().player().unwrap(), a).unwrap()
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..150 {
        if done(g) {
            return;
        }
        let (_, a) = scenario::default_answer(g).unwrap();
        submit(g, a);
    }
    panic!("no progress {:?}", g.pending())
}
fn ready(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && g.pending() == Decision::Priority { player: A }
}
fn next(g: &mut Game) {
    let turn = g.turn;
    until(g, |h| {
        h.turn > turn && h.active == A && h.step == Step::Main1 && ready(h)
    })
}
fn ability(g: &Game, id: ObjectId, i: usize) -> Option<Action> {
    g.legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{index,..}if *index==i))
}
fn loyalty(g: &Game, id: ObjectId) -> i32 {
    g.obj(id).counters[&CounterKind::loyalty()]
}
fn ultimate(g: &mut Game, id: ObjectId) {
    let a = ability(g, id, 2).expect("ultimate");
    submit(g, a);
    assert_eq!(g.stack.len(), 1);
    assert!(!g.battlefield.contains(&id));
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&o| g.obj(o).moved_from == Some(id)));
    until(g, |h| matches!(h.pending(), Decision::PickCards { .. }));
}
pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let name = r["name"].as_str().unwrap();
    let c = g.player(A).hand[0];
    let artifact = g.create_card(A, db.get("Mind Stone").unwrap(), Zone::Battlefield);
    let source = g.create_card(A, db.get("Shock").unwrap(), Zone::Hand);
    g.refresh();
    submit(&mut g, Action::cast(c, vec![]));
    until(&mut g, ready);
    let id = *g
        .battlefield
        .iter()
        .find(|&&o| g.obj(o).card.name == name)
        .unwrap();
    assert_eq!(g.obj(id).def.activated.len(), 3);
    assert_eq!(loyalty(&g, id), 4);
    {
        let mut h = g.clone();
        assert!(!h.chars(artifact).is(CardType::Creature));
        let a=h.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index:1,choices,..}if choices.targets==vec![vec![Target::Object(artifact)]])).expect("animate");
        submit(&mut h, a);
        assert_eq!(h.stack[0].targets, vec![vec![Target::Object(artifact)]]);
        until(&mut h, ready);
        assert_eq!(loyalty(&h, id), 4);
        assert!(ability(&h, id, 0).is_none());
        until(&mut h, |g| g.active == B && g.step == Step::Main1);
        let v = h.card_view(artifact);
        assert_eq!((v.power, v.toughness), (Some(5), Some(5)));
        assert!(
            h.chars(artifact).is(CardType::Artifact) && h.chars(artifact).is(CardType::Creature)
        );
        next(&mut h);
        let v = h.card_view(artifact);
        assert_eq!((v.power, v.toughness), (None, None));
        assert!(
            !h.chars(artifact).is(CardType::Creature) && h.chars(artifact).is(CardType::Artifact)
        );
    }
    for old in 4..7 {
        assert!(ability(&g, id, 2).is_none());
        let hand = g.player(A).hand.len();
        let a = ability(&g, id, 0).unwrap();
        submit(&mut g, a);
        assert_eq!(loyalty(&g, id), old + 1);
        assert_eq!(g.player(A).hand.len(), hand);
        until(&mut g, ready);
        assert_eq!(g.player(A).hand.len(), hand + 1);
        assert!(ability(&g, id, 0).is_none());
        next(&mut g);
    }
    let hand = g.player(A).hand.clone();
    assert_eq!(hand.len(), 7);
    ultimate(&mut g, id);
    match g.pending() {
        Decision::PickCards {
            player: A,
            options,
            min: 0,
            max,
            ..
        } => {
            assert_eq!(options, hand);
            assert_eq!(max, hand.len());
        }
        d => panic!("{d:?}"),
    }
    let foreign = g.player(B).hand[0];
    for bad in [vec![foreign], vec![source, source]] {
        let d = g.pending();
        assert!(g.submit(A, Action::PickCards { cards: bad }).is_err());
        assert_eq!(g.pending(), d);
    }
    for cards in [vec![], vec![hand[2], source], hand.clone()] {
        let mut h = g.clone();
        let answer = confirm_selection(&h, &hand, &cards);
        let events = submit(&mut h, answer);
        assert!(ready(&h));
        let left: Vec<_> = hand
            .iter()
            .copied()
            .filter(|c| !cards.contains(c))
            .collect();
        assert_eq!(h.player(A).hand, left);
        assert_eq!(
            h.battlefield.iter().filter(|&&o| h.is_face_down(o)).count(),
            cards.len()
        );
        assert!(!events.iter().any(|e| matches!(e, Event::Revealed { .. })));
        for old in cards {
            let new = h.obj(old).moved_to.unwrap();
            assert!(h.battlefield.contains(&new) && h.is_face_down(new));
            let v = h.card_view_for(new, B);
            assert_eq!(v.controller, A);
            assert_eq!(v.real_name, None);
            assert_ne!(v.name, h.obj(old).card.name);
            assert_eq!(
                h.card_view_for(new, A).real_name.as_deref(),
                Some(h.obj(old).card.name.as_str())
            );
            assert_eq!((v.power, v.toughness), (Some(5), Some(5)));
            assert!(h.chars(new).is(CardType::Creature) && h.chars(new).is(CardType::Artifact));
            assert!(v.keywords.is_empty());
        }
    }
}

fn confirm_selection(g: &Game, hand: &[ObjectId], cards: &[ObjectId]) -> Action {
    use crate::practice::{menu, Answer, Selection};
    let mut selected = Selection::default();
    for step in 0..=cards.len() {
        let m = menu(g, &selected, false).expect("Tezzeret hand picker");
        assert_eq!(m.kind, "InputSelectCardsFromList");
        let toggles: Vec<_> = m
            .choices
            .iter()
            .filter_map(|c| match c.answer {
                Answer::Toggle(id) => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(toggles.len(), hand.len());
        assert!(hand.iter().all(|id| toggles.contains(id)));
        let action = m
            .choices
            .into_iter()
            .find_map(|c| match c.answer {
                Answer::Submit(Action::PickCards { cards }) => Some(cards),
                _ => None,
            })
            .expect("confirm current subset");
        assert_eq!(action, selected.cards);
        if step == cards.len() {
            return Action::PickCards { cards: action };
        }
        selected.cards.push(cards[step]);
    }
    unreachable!()
}
