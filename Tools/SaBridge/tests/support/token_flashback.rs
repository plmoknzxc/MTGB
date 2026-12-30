use super::*;

// Both graveyard re-casting and the replacement on leaving the stack must
// work independently of the ordinary cast and counter tested by token_spell.
pub fn verify(db: &mut CardDb, p: &Printing, inspect: fn(&mut Game, &Printing)) {
    let price = p
        .script
        .lines()
        .find_map(|l| l.strip_prefix("K:Flashback:"))
        .unwrap();
    assert_eq!(price, p.chain.unwrap().cost);
    let mana = token_mana::lands(price);
    let instant = p.script.lines().any(|l| l == "Types:Instant");
    let build = |db: &mut CardDb, field: &[&str], active: usize| {
        let state = serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":field, "graveyard":[p.name], "library":["Forest"]},
            {"hand":["Counterspell"], "battlefield":["Island","Island"], "library":["Island"]}],
            "start":{"active":active,"turn":5,"phase":"main1"}}))
        .unwrap();
        scenario::build(db, &state).unwrap()
    };
    let mut g = build(db, &mana, 0);
    let src = g.player(A).graveyard[0];
    let cast = g
        .legal_actions_of_card(A, src)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { choices, .. } if choices.flashback))
        .unwrap_or_else(|| panic!("{}: missing flashback", p.name));
    assert!(g.clone().submit(A, Action::cast(src, vec![])).is_err());
    // Generic symbols can be paid with Forests. Remove *all* sources of
    // the chosen required color, retaining the exact total mana value.
    let wrong = vec![
        if mana.last() == Some(&"Island") {
            "Swamp"
        } else {
            "Island"
        };
        mana.len()
    ];
    for field in [&mana[1..], &wrong[..]] {
        let mut short = build(db, field, 0);
        assert_eq!(short.player(A).graveyard.len(), 1);
        let mut attempt = cast.clone();
        if let Action::Cast { card, .. } = &mut attempt {
            *card = short.player(A).graveyard[0];
        }
        assert!(short.submit(A, attempt).is_err(), "{}", p.name);
        assert!(short.stack.is_empty() && short.player(A).exile.is_empty());
        assert_eq!(short.player(A).graveyard.len(), 1);
        assert!(short.battlefield.iter().all(|&x| !short.obj(x).tapped));
    }
    let mut response = build(db, &mana, 1);
    response.submit(B, Action::Pass).unwrap();
    let mut action = cast.clone();
    if let Action::Cast { card, .. } = &mut action {
        *card = response.player(A).graveyard[0];
    }
    assert_eq!(response.submit(A, action).is_ok(), instant, "{}", p.name);

    g.submit(A, cast).unwrap();
    assert!(g.player(A).graveyard.is_empty() && g.player(A).exile.is_empty());
    assert_eq!(g.stack.len(), 1);
    assert!(tokens(&g).is_empty());
    for counter in [false, true] {
        let mut test = g.clone();
        if counter {
            test.submit(A, Action::Pass).unwrap();
            test.submit(
                B,
                Action::cast(
                    test.player(B).hand[0],
                    vec![Target::Object(test.stack[0].source)],
                ),
            )
            .unwrap();
        }
        resolve(&mut test);
        assert!(
            test.stack.is_empty() && test.player(A).graveyard.is_empty(),
            "{}",
            p.name
        );
        assert_eq!(test.player(A).exile.len(), 1, "{}", p.name);
        let id = test.player(A).exile[0];
        assert_eq!(test.obj(id).card.name, p.name);
        assert!(test
            .legal_actions_of_card(A, id)
            .iter()
            .all(|a| !matches!(a, Action::Cast { .. })));
        if counter {
            assert!(tokens(&test).is_empty());
        } else {
            inspect(&mut test, p);
        }
    }
}
