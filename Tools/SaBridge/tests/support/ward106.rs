use super::*;
use mtg_engine::decision::Purpose;

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let evidence = p.chain.unwrap().target == "Evidence";
    if !evidence {
        let mut cycle=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"hand":[p.name],"battlefield":["Island","Island"],"library":["Forest","Swamp","Island"]},{"library":["Forest"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let card = cycle.player(A).hand[0];
        let a = cycle
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        cycle.submit(A, a).unwrap();
        assert!(cycle.player(A).hand.is_empty() && cycle.player(A).graveyard.len() == 1);
        resolve(&mut cycle);
        let Decision::PickCards {
            options,
            purpose: Purpose::Search,
            ..
        } = cycle.pending()
        else {
            panic!("{:?}", cycle.pending())
        };
        assert_eq!(options.len(), 1);
        assert_eq!(cycle.obj(options[0]).card.name, "Swamp");
        cycle
            .submit(A, Action::PickCards { cards: options })
            .unwrap();
        assert_eq!(cycle.obj(cycle.player(A).hand[0]).card.name, "Swamp");
    }
    for funded in [false, true] {
        let mut hand = vec![KILL];
        if funded {
            hand.extend([BEAR, GIANT]);
        }
        let mut yard = vec![RELIC, "Module Spirit3"];
        if funded {
            yard.extend(["Module Spirit3", GIANT]);
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
          "players":[{"battlefield":[p.name],"library":["Forest"]},{"hand":hand,"graveyard":yard,"library":["Island"]}],
          "start":{"turn":4,"active":1,"phase":"main1"}})).unwrap()).unwrap();
        let id = find(&g, p.name, A);
        play(&mut g, B, Some(id));
        assert_eq!(g.stack.len(), 2);
        resolve(&mut g);
        if !funded {
            if let Decision::PickOptions { .. } = g.pending() {
                g.submit(B, Action::PickOptions { picks: vec![1] }).unwrap();
            }
            assert!(g.battlefield.contains(&id) && g.stack.is_empty());
            continue;
        }
        let mut decline = g.clone();
        decline
            .submit(B, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert!(decline.battlefield.contains(&id) && decline.stack.is_empty());
        assert_eq!(decline.player(B).hand.len(), 2);
        g.submit(B, Action::PickOptions { picks: vec![0] }).unwrap();
        let Decision::PickCards {
            player: B, options, ..
        } = g.pending()
        else {
            panic!("{:?}", g.pending())
        };
        if evidence {
            assert_eq!(options.len(), 4);
            let low = g.player(B).graveyard[1];
            let mut partial = g.clone();
            partial
                .submit(B, Action::PickCards { cards: vec![low] })
                .unwrap();
            assert_eq!(partial.player(B).graveyard.len(), 4);
            assert!(
                matches!(partial.pending(),Decision::PickCards{purpose:Purpose::CostExile,options,..} if !options.contains(&low))
            );
            partial
                .submit(
                    B,
                    Action::PickCards {
                        cards: vec![g.player(B).graveyard[2]],
                    },
                )
                .unwrap();
            resolve(&mut partial);
            assert!(!partial.battlefield.contains(&id));
            assert!(g
                .clone()
                .submit(
                    B,
                    Action::PickCards {
                        cards: vec![low, low]
                    }
                )
                .is_err());
            for picks in [
                vec![g.player(B).graveyard[3]],
                g.player(B).graveyard[1..3].to_vec(),
            ] {
                let mut f = g.clone();
                let n = picks.len();
                f.submit(B, Action::PickCards { cards: picks }).unwrap();
                assert_eq!(f.player(B).graveyard.len(), 4 - n);
                resolve(&mut f);
                assert!(!f.battlefield.contains(&id));
            }
        } else {
            assert_eq!(options.len(), 2);
            for &card in &options {
                let mut f = g.clone();
                f.submit(B, Action::PickCards { cards: vec![card] })
                    .unwrap();
                assert_eq!(f.player(B).hand.len(), 1);
                assert_eq!(
                    f.obj(*f.player(B).graveyard.last().unwrap()).card.name,
                    g.obj(card).card.name
                );
                resolve(&mut f);
                assert!(!f.battlefield.contains(&id));
            }
        }
    }
}
