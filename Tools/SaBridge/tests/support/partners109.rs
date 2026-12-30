use super::*;

pub(super) fn verify(p: &Printing) {
    let n = p.name;
    let mut db = CardDb::from_texts([
        p.script,
        "Name:Forest\nTypes:Basic Land Forest",
        "Name:Small\nManaCost:1\nTypes:Creature Human\nPT:1/2",
        "Name:XX\nManaCost:G G\nTypes:Creature Elf\nPT:1/1",
        "Name:Colors\nManaCost:W U B R G\nTypes:Creature Elf\nPT:1/1",
        "Name:Virtus the Veiled\nManaCost:2 B\nTypes:Legendary Creature Assassin\nPT:1/1",
    ]);
    if n == "Jegantha, the Wellspring" {
        for valid in [true, false] {
            let mut g = Game::new(2, 819);
            for who in [A, B] {
                let def = db
                    .get(if !valid && who == A { "XX" } else { "Forest" })
                    .unwrap();
                for _ in 0..60 {
                    g.create_card(who, def.clone(), mtg_engine::Zone::Library);
                }
            }
            let card = g.create_card(A, db.get(n).unwrap(), mtg_engine::Zone::Sideboard);
            g.start(A, 7);
            if !valid {
                assert!(matches!(g.pending(), Decision::Mulligan { .. }));
                assert!(g.companion_of(A).is_none());
                continue;
            }
            g.submit(A, Action::PickCards { cards: vec![card] })
                .unwrap();
            let id = g.companion_of(A).unwrap();
            for _ in 0..160 {
                let options = g.legal_actions_of_card(A, id);
                if !options.is_empty() {
                    assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&i| g.obj(i).owner == A)
                            .count(),
                        3
                    );
                    assert!(g
                        .legal_actions_glance(A)
                        .iter()
                        .any(|v| matches!(v,Action::Activate{source,..}if *source==id)));
                    g.submit(A, options[0].clone()).unwrap();
                    assert!(g.stack.is_empty() && g.companion_of(A).is_none());
                    break;
                }
                let (who, mut a) = scenario::default_answer(&g).unwrap();
                if matches!(g.pending(),Decision::Priority{player} if player==A) {
                    if let Some(play) = g
                        .legal_actions_glance(A)
                        .into_iter()
                        .find(|a| matches!(a, Action::PlayLand { .. }))
                    {
                        a = play
                    }
                }
                g.submit(who, a).unwrap();
            }
            assert!(g.player(A).hand.iter().any(|&id| g.obj(id).card.name == n));
        }
        let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":[n],"hand":["Small","Colors"],"library":["Forest"]},{"library":["Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let a = g.legal_mana_actions(A, &|_| true)[0].clone();
        g.submit(A, a).unwrap();
        assert_eq!(g.player(A).pool.counts(), [1, 1, 1, 1, 1, 0]);
        let hand = &g.player(A).hand;
        assert!(g.clone().submit(A, Action::cast(hand[0], vec![])).is_err());
        g.submit(A, Action::cast(hand[1], vec![])).unwrap();
        assert_eq!(g.player(A).pool.counts(), [0; 6]);
        return;
    }
    let mut build = |cast: bool| {
        let mut field = vec!["Forest"; 4];
        if !cast {
            field.push(n)
        }
        scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":field,"hand":[n],"library":["Virtus the Veiled","Forest"]},{"battlefield":["Small","Small"],"library":["Forest","Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap()
    };
    let mut g = build(true);
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    for who in [A, B] {
        g.submit(who, Action::Pass).unwrap();
    }
    let Decision::PickTargets { options, .. } = g.pending() else {
        panic!()
    };
    assert_eq!(options.len(), 2);
    g.submit(
        A,
        Action::PickTargets {
            targets: vec![Target::Player(A)],
        },
    )
    .unwrap();
    for who in [A, B] {
        g.submit(who, Action::Pass).unwrap();
    }
    let Decision::PickCards { options, .. } = g.pending() else {
        panic!()
    };
    assert_eq!(options.len(), 1);
    let events = g.submit(A, Action::PickCards { cards: options }).unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(e, mtg_engine::Event::Shuffled { .. })));
    assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Virtus the Veiled");
    for count in 1..=2 {
        let mut f = build(false);
        let id = f.battlefield[4];
        let bs = f.battlefield[5..].to_vec();
        if count == 1 {
            std::sync::Arc::make_mut(&mut f.objects[bs[1].0 as usize]).tapped = true;
        }
        advance(&mut f, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        f.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(B))],
            },
        )
        .unwrap();
        assert!(!f.obj(id).tapped);
        advance(&mut f, |s| {
            matches!(s.pending(), Decision::DeclareBlockers { .. })
        });
        for k in 0..=count {
            assert_eq!(
                k == count,
                f.clone()
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: bs[..k].iter().map(|&b| (b, id)).collect()
                        }
                    )
                    .is_ok()
            );
        }
    }
}
