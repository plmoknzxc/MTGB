use super::*;
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let grave = p.chain.unwrap().target == "GraveSquad";
    let g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":vec![if grave{"Swamp"}else{"Plains"};7],"hand":[p.name],"graveyard":vec![GIANT;9],"library":vec!["Forest";15]},{"library":["Forest","Forest","Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let card = g.player(A).hand[0];
    let actions = g.legal_actions_of_card(A, card);
    for times in 0..=2 {
        let mut act = actions
            .iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.times==times))
            .unwrap()
            .clone();
        if times > 0 && grave {
            let (pool, n) = g.cost_pick_pool(A, &act, 0).unwrap();
            assert_eq!(pool.len(), 9);
            assert_eq!(n, times as usize * 4);
            let mut invalid = act.clone();
            let Action::Cast { choices, .. } = &mut invalid else {
                panic!()
            };
            choices.cost_picks = vec![vec![pool[0]; n]];
            assert!(g.check_action(A, &invalid).is_err());
            let Action::Cast { choices, .. } = &mut act else {
                panic!()
            };
            choices.cost_picks = vec![pool[pool.len() - n..].to_vec()];
        }
        let mut f = g.clone();
        f.submit(A, act).unwrap();
        resolve(&mut f);
        assert_eq!(f.stack.len(), usize::from(times > 0));
        if times > 0 {
            resolve(&mut f);
        }
        let bodies = f
            .battlefield
            .iter()
            .copied()
            .filter(|&id| f.obj(id).card.name == p.name)
            .collect::<Vec<_>>();
        assert_eq!(bodies.len(), times as usize + 1);
        assert_eq!(
            bodies.iter().filter(|&&id| f.obj(id).token).count(),
            times as usize
        );
        assert_eq!(
            f.player(A).graveyard.len(),
            if grave { 9 - 4 * times as usize } else { 9 }
        );
        if grave && times > 0 {
            assert_eq!(f.player(A).graveyard[0], g.player(A).graveyard[0]);
        }
        assert_eq!(
            f.battlefield.iter().filter(|&&o| f.obj(o).tapped).count(),
            if grave { 3 } else { 3 + 2 * times as usize }
        );
        if times == 2 && p.chain.unwrap().target == "Squad" {
            advance(&mut f, |s| {
                s.turn >= 6 && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            f.submit(
                A,
                Action::DeclareAttackers {
                    attackers: bodies.iter().map(|&id| (id, Target::Player(B))).collect(),
                },
            )
            .unwrap();
            f.submit(
                A,
                Action::PickOptions {
                    picks: vec![2, 1, 0],
                },
            )
            .unwrap();
            assert_eq!(f.stack.len(), 3);
            for _ in 0..3 {
                resolve(&mut f);
            }
            for id in bodies {
                assert_eq!(stats(&f, id), [4, 2, 0]);
            }
        }
    }
}
