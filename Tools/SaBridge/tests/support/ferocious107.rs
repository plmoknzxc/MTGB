use super::*;

fn check_mana(g: &Game, id: ObjectId, expected: &[u32]) {
    let options = g.legal_mana_actions(A, &|o| o == id);
    let mut outputs = vec![];
    for action in options {
        let mut f = g.clone();
        f.submit(A, action.clone()).unwrap();
        assert!(f.obj(id).tapped && f.stack.is_empty());
        let pool = f.player(A).pool.counts();
        assert_eq!(pool.iter().sum::<u32>(), pool[4]);
        outputs.push(pool[4]);
        assert!(f.legal_mana_actions(A, &|o| o == id).is_empty());
        assert!(f.submit(A, action).is_err());
    }
    outputs.sort();
    assert_eq!(outputs, expected);
}

pub(super) fn verify(_db: &mut CardDb, p: &Printing) {
    let mut db = CardDb::from_texts([
        p.script,
        "Name:Three\nManaCost:G\nTypes:Creature Elf\nPT:3/1",
        "Name:Four\nManaCost:G\nTypes:Creature Elf\nPT:4/1",
        "Name:Forest\nTypes:Basic Land Forest",
    ]);
    for helper in ["Three", "Four"] {
        let g = scenario::build(
            &mut db,
            &serde_json::from_value(json!({
                "name":p.name, "players":[
                    {"battlefield":[p.name,helper],"library":["Forest","Forest"]},
                    {"battlefield":["Four"],"library":["Forest","Forest"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            }))
            .unwrap(),
        )
        .unwrap();
        check_mana(
            &g,
            find(&g, p.name, A),
            if helper == "Four" { &[1, 4] } else { &[1] },
        );
    }
    let mut g = scenario::build(
        &mut db,
        &serde_json::from_value(json!({
            "name":p.name, "players":[
                {"battlefield":vec!["Forest";4],"graveyard":[p.name],"library":["Forest","Forest"]},
                {"library":["Forest","Forest"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap(),
    )
    .unwrap();
    let id = g.player(A).graveyard[0];
    let act = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    g.submit(A, act).unwrap();
    resolve(&mut g);
    let token = find(&g, p.name, A);
    assert!(g.obj(token).token);
    check_mana(&g, token, &[]);
    advance(&mut g, |s| s.turn >= 6 && s.step == Step::Main1);
    check_mana(&g, token, &[1, 4]);
}
