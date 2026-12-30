use super::*;

// Verify the spell as a separate action from a later activation or trigger.
// In particular, countering Desolation Twin must not counter its cast trigger.
pub fn verify(db: &mut mtg_engine::CardDb, p: &Printing) {
    let cost = &p.script.lines().nth(1).unwrap()[9..];
    // Choose X=2, including both instances of X on Gelatinous Genesis.
    let mut mana = token_mana::lands(&cost.replace('X', "2"));
    let sacrifice = matches!(p.chain.unwrap().target, "payment_rebirth"|"payment_pests"|"payment_carrion");
    let mut enemy = vec!["Island","Island"];
    if p.chain.unwrap().target=="limit_odds" { enemy.push("Memnite"); }
    for enough in [true, false] {
        let mut field = mana.clone();
        if sacrifice { field.push("Memnite"); }
        let state = serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":[p.name],"battlefield":field,"library":["Island"]},
            {"hand":["Counterspell"],"battlefield":enemy,"library":["Island"]}],
            "start":{"active":0,"turn":4,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(db, &state).unwrap();
        let source = g.player(A).hand[0];
        let targets = if p.chain.unwrap().target == "count_their_artifacts" {
            vec![Target::Player(B)]
        } else {
            vec![]
        };
        let mut action = Action::cast(source, targets);
        if sacrifice {
            let artifact = *g.battlefield.iter().find(|&&id| g.obj(id).card.name=="Memnite").unwrap();
            if let Action::Cast {choices,..} = &mut action {choices.cost_picks = vec![vec![artifact]];}
        }
        if cost.starts_with("X ") {
            if let Action::Cast { choices, .. } = &mut action {
                choices.x = 2;
            }
        }
        assert_eq!(g.check_action(A, &action).is_ok(), enough, "{}", p.name);
        if !enough {
            assert!(g.submit(A, action).is_err());
            continue;
        }
        g.submit(A, action).unwrap();
        if sacrifice {
            assert!(g.player(A).graveyard.iter().any(|&id| g.obj(id).card.name=="Memnite"));
        }
        let twin = p.chain.unwrap().target == "cast_self";
        assert_eq!(g.stack.len(), 1 + usize::from(twin));
        g.submit(A, Action::Pass).unwrap();
        g.submit(
            B,
            Action::cast(g.player(B).hand[0], vec![Target::Object(g.stack[0].source)]),
        )
        .unwrap();
        resolve(&mut g);
        assert_eq!(g.stack.len(), usize::from(twin));
        if twin {
            resolve(&mut g)
        }
        assert_eq!(
            g.battlefield.iter().filter(|&&id| g.obj(id).token).count(),
            usize::from(twin)
        );
        assert!(g
            .player(A)
            .graveyard
            .iter()
            .any(|&id| g.obj(id).card.name == p.name));
        mana.pop();
    }
}
