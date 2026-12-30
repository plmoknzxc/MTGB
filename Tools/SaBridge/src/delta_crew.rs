//! Batch 197 vehicles. Crew is separate from each card's primary scenario.
use super::*;

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..96 {
        if done(g) {
            return;
        }
        let (who, answer) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(who, answer).unwrap();
    }
    panic!("vehicle stalled at {:?}", g.pending())
}

pub(super) fn verify(original: &Game, row: &Value) {
    let seq = row["seq"].as_u64().unwrap();
    let need: usize = match seq {
        7926 | 8070 | 8754 | 8897 => 1,
        7568 | 7769 | 7804 | 7863 | 7867 | 7942 | 8021 | 8071 | 8862 => 2,
        _ => return,
    };
    let name = row["name"].as_str().unwrap();
    assert_eq!(original.obj(original.player(A).hand[0]).card.name, name);
    let fixture = json!({
        "name":name,
        "players":[
            {"battlefield":[name,"Memnite","Memnite","Memnite","Forest","Runeclaw Bear"],
             "library":["Forest","Island","Swamp"]},
            {"battlefield":["Rumbling Baloth"],"library":["Island","Island"]}
        ],
        "start":{"turn":4,"active":0,"phase":"main1"}
    });
    let mut db = practice::catalog_db(&[]);
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap()).unwrap();
    let id = g.battlefield[0];
    let pilots = g.battlefield[1..4].to_vec();
    assert_eq!(g.obj(id).card.name, name);
    assert_eq!(g.crew_need(id), Some(need as u32));
    assert!(!g.is_creature(id));
    let mut idle = g.clone();
    advance(&mut idle, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    assert!(
        idle.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(B))]
            }
        )
        .is_err(),
        "{name}: an uncrewed vehicle attacked"
    );
    let example = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{choices,..} if !choices.tap.is_empty()))
        .expect("vehicle must have a crew activation");
    let pay = |tap: Vec<ObjectId>| {
        let mut a = example.clone();
        if let Action::Activate { choices, .. } = &mut a {
            choices.tap = tap;
        }
        a
    };
    // Insufficient power, opponent, noncreature, duplicate and the vehicle itself.
    for bad in [
        pilots[..need - 1].to_vec(),
        vec![g.battlefield[6]],
        vec![g.battlefield[4]],
        vec![pilots[0]; 2],
        vec![id],
    ] {
        assert!(
            g.check_action(A, &pay(bad)).is_err(),
            "{name}: accepted illegal crew cost"
        );
    }
    // A single pilot with enough power can pay even for crew 2.
    let bear = g.battlefield[5];
    let mut single = g.clone();
    single.submit(A, pay(vec![bear])).unwrap();
    assert!(single.obj(bear).tapped);
    assert!(pilots.iter().all(|&x| !single.obj(x).tapped));
    let mut extra = g.clone();
    extra.submit(A, pay(pilots.clone())).unwrap();
    assert!(pilots.iter().all(|&x| extra.obj(x).tapped));

    let exact = pay(pilots[..need].to_vec());
    g.submit(A, exact.clone()).unwrap();
    assert_eq!(g.stack.len(), 1);
    assert!(!g.is_creature(id) && !g.obj(id).tapped);
    for (i, &x) in pilots.iter().enumerate() {
        assert_eq!(g.obj(x).tapped, i < need);
    }
    advance(&mut g, |s| {
        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
    });
    assert!(g.is_creature(id) && !g.obj(id).tapped);
    assert!(
        g.check_action(A, &exact).is_err(),
        "{name}: reused tapped pilots"
    );
    let (power, toughness) = g.obj(id).card.pt.unwrap();
    let v = g.card_view(id);
    assert_eq!((v.power, v.toughness), (Some(power), Some(toughness)));

    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == mtg_engine::Step::Main2
    });
    if seq == 8070 {
        assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 1, 0, 0]);
    }
    if matches!(g.pending(), Decision::DeclareBlockers { .. }) {
        g.submit(B, Action::DeclareBlockers { blocks: vec![] })
            .unwrap();
    }
    advance(&mut g, |s| {
        s.step == mtg_engine::Step::Main2 && s.stack.is_empty()
    });
    assert_eq!(g.player(B).life, 20 - power);
    assert_eq!(g.player(A).pool.counts(), [0; 6]);
    match seq {
        7769 => assert_eq!(
            (g.player(A).hand.len(), g.player(A).graveyard.len()),
            (0, 1)
        ),
        7804 => assert!(g.battlefield.iter().any(|&x| g.obj(x).token
            && g.obj(x).tapped
            && g.characteristics(x).types.has_subtype("Vibranium"))),
        8862 => assert_eq!(g.player(A).hand.len(), 1),
        8897 => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&x| g.obj(x).card.name == "Forest" && g.obj(x).tapped)
                .count(),
            1
        ),
        _ => (),
    }
    advance(&mut g, |s| {
        s.turn > 4 && matches!(s.pending(), Decision::Priority { .. })
    });
    assert!(
        !g.is_creature(id),
        "{name}: vehicle remained a creature past cleanup"
    );
}
