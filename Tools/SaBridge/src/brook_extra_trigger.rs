//! Additional keyword paths from the original spells. These do not emit client frames.
use super::*;
use mtg_engine::{decision::Purpose, scenario, Step};

pub(super) fn check(r: &Value) {
    match r["seq"].as_u64() {
        Some(6734) => dredge(r["name"].as_str().unwrap()),
        Some(6737) => gravestorm(r["name"].as_str().unwrap()),
        _ => (),
    }
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..150 {
        if done(g) {
            return;
        }
        assert!(
            !matches!(
                g.pending(),
                Decision::PickCards {
                    purpose: Purpose::Dredge,
                    ..
                } | Decision::PickTargets {
                    purpose: Purpose::NewTargets,
                    ..
                }
            ),
            "unexpected choice {:?}",
            g.pending()
        );
        let (who, action) = scenario::default_answer(g).unwrap();
        g.submit(who, action).unwrap();
    }
    panic!("unsettled {:?}", g.pending());
}

fn quiet(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}

fn cast(g: &mut Game, name: &str, target: Option<Target>) {
    let card = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap();
    g.submit(A, Action::cast(card, target.into_iter().collect()))
        .unwrap();
}

fn dredge(name: &str) {
    let mut db = practice::catalog_db(&[]);
    for size in [1, 2, 3] {
        let library = &["Plains", "Island", "Mountain"][..size];
        let fx = json!({"name":name,"players":[
            {"battlefield":["Swamp","Swamp","Swamp","Swamp","Island","Island","Island"],
             "hand":[name,"Divination"],"graveyard":["Forest"],"library":library},
            {"hand":["Runeclaw Bear"],"library":["Swamp","Plains"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}});
        let mut g = scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
        let top: Vec<_> = g.player(A).library.iter().rev().copied().collect();
        cast(&mut g, name, Some(Target::Player(B)));
        advance(&mut g, quiet);
        assert!(g.player(B).hand.is_empty());
        let yard = &g.player(A).graveyard;
        let void = yard[1];
        let other = yard[0];
        assert_eq!(g.obj(void).card.name, name);
        // Three cards also allow the second draw of Divination to finish.
        if size == 3 {
            cast(&mut g, "Divination", None);
        }
        advance(&mut g, |s| {
            matches!(
                s.pending(),
                Decision::PickCards {
                    purpose: Purpose::Dredge,
                    ..
                }
            ) || s.active == A && s.turn > 5 && s.step == Step::Main1 && quiet(s)
        });
        let in_hand = |s: &Game, old| {
            s.player(A)
                .hand
                .iter()
                .any(|&id| s.obj(id).moved_from == Some(old))
        };
        if size == 1 {
            assert!(quiet(&g) && in_hand(&g, top[0]));
            assert!(g.player(A).graveyard.contains(&void));
            continue;
        }
        let Decision::PickCards {
            player: A,
            purpose: Purpose::Dredge,
            options,
            min: 0,
            max: 1,
            ..
        } = g.pending()
        else {
            panic!("missing dredge prompt")
        };
        assert_eq!(options, [void]);
        assert!(g
            .clone()
            .submit(A, Action::PickCards { cards: vec![other] })
            .is_err());
        if size == 2 {
            let mut decline = g.clone();
            decline
                .submit(A, Action::PickCards { cards: vec![] })
                .unwrap();
            advance(&mut decline, quiet);
            assert!(in_hand(&decline, top[0]));
            assert_eq!(decline.player(A).library.len(), 1);
            assert!(decline.player(A).graveyard.contains(&void));
        }
        g.submit(A, Action::PickCards { cards: vec![void] })
            .unwrap();
        advance(&mut g, quiet);
        assert!(in_hand(&g, void));
        assert!(!g.player(A).graveyard.contains(&void));
        for &old in &top[..2] {
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&id| g.obj(id).moved_from == Some(old)));
            assert!(!in_hand(&g, old));
        }
        if size == 3 {
            assert!(in_hand(&g, top[2]));
        }
        assert!(g.player(A).library.is_empty());
    }
}

fn gravestorm(name: &str) {
    let mut db = practice::catalog_db(&[]);
    let fx = json!({"name":name,"players":[
        {"battlefield":["Swamp","Swamp","Swamp","Mountain","Mountain","Plains","Plains","Island","Runeclaw Bear"],
         "hand":["Shock","Disenchant","Unsummon",name],"graveyard":["Storm Crow"],"library":["Forest","Swamp","Island","Mountain"]},
        {"battlefield":["Bone Saw","Memnite"],"library":["Island","Plains","Forest","Swamp"]}],
        "start":{"turn":5,"active":0,"phase":"main1"}});
    let mut g = scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
    let target = |s: &Game, n: &str| {
        Some(Target::Object(
            *s.battlefield
                .iter()
                .find(|&&id| s.obj(id).card.name == n)
                .unwrap(),
        ))
    };
    // A bounce and the resolving instant both move cards, neither counts.
    let bounce = target(&g, "Memnite");
    cast(&mut g, "Unsummon", bounce);
    advance(&mut g, quiet);
    assert_eq!(g.player(B).hand.len(), 1);
    harvest(g.clone(), name, 0);
    for (i, (spell, permanent, owner)) in
        [("Shock", "Runeclaw Bear", A), ("Disenchant", "Bone Saw", B)]
            .into_iter()
            .enumerate()
    {
        let victim = target(&g, permanent);
        cast(&mut g, spell, victim);
        advance(&mut g, quiet);
        assert!(g
            .player(owner)
            .graveyard
            .iter()
            .any(|&id| g.obj(id).card.name == permanent));
        harvest(g.clone(), name, i + 1);
    }
    advance(&mut g, |s| {
        s.turn > 5 && s.active == A && s.step == Step::Main1 && quiet(s)
    });
    harvest(g, name, 0);
}

fn harvest(mut g: Game, name: &str, copies: usize) {
    let before = [A, B].map(|p| {
        (
            g.player(p).hand.len(),
            g.player(p).life,
            g.player(p).library.len(),
        )
    });
    cast(&mut g, name, Some(Target::Player(B)));
    let original = g.stack[0].card.unwrap();
    assert_eq!(g.stack.len(), 1 + usize::from(copies > 0));
    for i in 0..copies {
        advance(&mut g, |s| {
            matches!(
                s.pending(),
                Decision::PickTargets {
                    purpose: Purpose::NewTargets,
                    ..
                }
            )
        });
        let d = g.pending();
        assert_eq!(g.copy_targets_left(&d), Some(copies - i));
        let Decision::PickTargets {
            player: A,
            source: Some(source),
            options,
            min: 1,
            max: 1,
            ..
        } = d
        else {
            unreachable!()
        };
        assert_eq!(source, original);
        assert_eq!(options.len(), 2);
        assert!([A, B].iter().all(|&p| options.contains(&Target::Player(p))));
        assert!(g
            .clone()
            .submit(A, Action::PickTargets { targets: vec![] })
            .is_err());
        g.submit(
            A,
            Action::PickTargets {
                targets: vec![Target::Player(if i == 0 { A } else { B })],
            },
        )
        .unwrap();
    }
    assert_eq!(g.stack.len(), 1 + copies);
    for (i, item) in g.stack.iter().enumerate() {
        let card = item.card.unwrap();
        assert_eq!(g.obj(card).card.name, name);
        assert_eq!(g.obj(card).token, i != 0);
        assert_eq!(
            item.targets,
            vec![vec![Target::Player(if i == 1 { A } else { B })]]
        );
    }
    advance(&mut g, quiet);
    let own = usize::from(copies > 0);
    for (i, n) in [own, 1 + copies - own].into_iter().enumerate() {
        let p = g.player([A, B][i]);
        let (hand, life, library) = before[i];
        assert_eq!(p.life, life - n as i32);
        assert_eq!(p.hand.len(), hand - usize::from(i == 0) + n);
        assert_eq!(p.library.len(), library - n);
    }
    assert_eq!(
        g.player(A)
            .graveyard
            .iter()
            .filter(|&&id| g.obj(id).card.name == name)
            .count(),
        1
    );
}
