use super::*;

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let lunar = p.chain.unwrap().target == "LandEscape";
    let land = if lunar { "Island" } else { "Mountain" };
    let cost = if lunar { 5 } else { 3 };
    for enough in [false, true] {
        let mut yard = vec![p.name];
        yard.extend(vec![GIANT; if enough { cost + 3 } else { cost - 1 }]);
        let fixture = serde_json::from_value(json!({
            "name":p.name,
            "players":[
                {"battlefield":["Forest",land,land,land,land,land,land],
                 "graveyard":yard,"library":["Island","Module Gain","Forest"]},
                {"library":["Island","Island"]}
            ],
            "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let g = scenario::build(db, &fixture).unwrap();
        let id = g.player(A).graveyard[0];
        let escape = g
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()));
        assert_eq!(escape.is_some(), enough);
        if !enough {
            continue;
        }
        let mut act = escape.unwrap();
        let (pool, n) = g.cost_pick_pool(A, &act, lunar as usize).unwrap();
        assert_eq!(n, cost);
        assert!(!pool.contains(&id));
        assert_eq!(pool.len(), cost + 3);
        let mut payments = vec![];
        if lunar {
            let (lands, count) = g.cost_pick_pool(A, &act, 0).unwrap();
            assert_eq!((lands.len(), count), (7, 1));
            payments.push(vec![lands[6]]);
        }
        payments.push(pool[3..].to_vec());
        if let Action::Cast { choices, .. } = &mut act {
            choices.cost_picks = payments.clone();
        }
        let mut invalid = act.clone();
        if let Action::Cast { choices, .. } = &mut invalid {
            choices.cost_picks.last_mut().unwrap()[0] = id;
        }
        assert!(g.check_action(A, &invalid).is_err());
        let mut duplicate = act.clone();
        if let Action::Cast { choices, .. } = &mut duplicate {
            choices.cost_picks.last_mut().unwrap()[0] = pool[4];
        }
        assert!(g.check_action(A, &duplicate).is_err());
        for take in [false, true] {
            let mut f = g.clone();
            f.submit(A, act.clone()).unwrap();
            assert_eq!(f.player(A).graveyard.len(), 3);
            assert_eq!(f.player(A).exile.len(), cost + lunar as usize);
            for chosen in payments.iter().flatten() {
                assert!(f
                    .player(A)
                    .exile
                    .iter()
                    .any(|&id| f.obj(id).moved_from == Some(*chosen)));
            }
            if !lunar {
                assert_eq!(f.stack.len(), 2);
                resolve(&mut f);
                let free = f.cast_window().unwrap().card;
                assert_eq!(f.obj(free).card.name, "Module Gain");
                if take {
                    let cast = f
                        .legal_actions_of_card(A, free)
                        .into_iter()
                        .find(|a| matches!(a, Action::Cast { .. }))
                        .unwrap();
                    f.submit(A, cast).unwrap();
                    resolve(&mut f);
                    assert_eq!(f.player(A).life, 23);
                } else {
                    f.submit(A, Action::Pass).unwrap();
                    assert_eq!(f.player(A).library.len(), 3);
                    assert!(f
                        .player(A)
                        .library
                        .iter()
                        .any(|&id| f.obj(id).moved_from == Some(free)));
                }
                // The previously untouched card stays above every returned card.
                assert_eq!(f.player(A).library.last(), g.player(A).library.first());
            }
            resolve(&mut f);
            assert!(f.stack.is_empty());
            assert_eq!(
                stats(&f, find(&f, p.name, A)),
                if lunar { [6, 6, 0] } else { [4, 3, 0] }
            );
        }
    }
}
