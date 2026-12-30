use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn until(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..100 {
        if stop(g) {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("Timeout {:?}", g.pending());
}
pub fn attack_tokens(db: &mut CardDb, name: &str) {
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":[name,"Runeclaw Bear","Island"],"hand":["Unsummon"],"library":["Forest","Forest"]},
        {"battlefield":["Memnite"],"library":["Island","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let src = g.battlefield[0];
    let foe = g.battlefield[3];
    if name == "Careening Mine Cart" {
        let crew = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        g.submit(A, crew).unwrap();
    }
    until(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    assert!(!g.battlefield.iter().any(|&id| g.obj(id).token));
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(src, Target::Player(B))],
        },
    )
    .unwrap();
    if name == "Goldlust Triad" {
        until(&mut g, |s| s.step == Step::Main2);
    } else {
        until(&mut g, |s| {
            s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
        });
    }
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&o| g.obj(o).token)
        .collect();
    let (count, kind) = match name {
        "Hero of Bladehold" => (2, "Soldier"),
        "Queen Brahne" => (1, "Wizard"),
        "Goldlust Triad" | "Careening Mine Cart" => (1, "Treasure"),
        _ => unreachable!(),
    };
    assert_eq!(ids.len(), count);
    for &o in &ids {
        assert_eq!(g.obj(o).controller, A);
        assert!(g.characteristics(o).types.has_subtype(kind));
        assert_eq!(g.obj(o).tapped, kind == "Soldier");
    }
    if kind == "Wizard" {
        g.submit(
            A,
            Action::cast(g.player(A).hand[0], vec![Target::Object(foe)]),
        )
        .unwrap();
        until(&mut g, |s| s.stack.is_empty());
        assert_eq!(g.player(B).life, 19);
    } else if kind == "Treasure" {
        let mut choices = g.legal_mana_actions(A, &|o| o == ids[0]);
        assert_eq!(choices.len(), 5);
        let mana = choices.pop().unwrap();
        g.submit(A, mana).unwrap();
        assert!(!g.battlefield.contains(&ids[0]));
    } else {
        until(&mut g, |s| s.step == Step::Main2);
        assert_eq!(g.player(B).life, 15);
    }
}
