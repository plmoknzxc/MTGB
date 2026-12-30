use super::*;

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let cost = &p.script.lines().nth(1).unwrap()[9..];
    if matches!(kind, "humans" | "wall" | "exile") {
        independent_groups(db, p);
    }
    let variable = cost.starts_with("X ");
    for x in [0, 2] {
        let mut field = token_mana::lands(&cost.replace('X', &x.to_string()));
        let mut grave = vec![];
        let mut amount = p.chain.unwrap().ops[0].1;
        let mut size = None;
        let hand = vec![
            p.name,
            "Trial Fall",
            "Trial Ward",
            "Trial Ward",
            "Trial Blank",
            "Trial Recall",
        ];
        if x != 0 {
            match kind {
                "converge" => {
                    field = vec!["Island", "Island", "Swamp", "Mountain"];
                }
                "power" | "toughness" => field.extend(["Trial Blank", "Giant Spider"]),
                "attack" | "death" => field.extend(["Trial Blank"; 2]),
                "wolf" => grave.push(p.name),
                "zero" => field.push("Glorious Anthem"),
                _ => {}
            }
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":hand,"battlefield":field,"library":vec!["Island";8]},
            {"graveyard":grave,"hand":["Unsummon"],"battlefield":["Colossal Dreadmaw","Island"],"library":vec!["Island";8]}],
            "start":{"active":0,"turn":4,"phase":"main1"}})).unwrap()).unwrap();
        match kind {
            "life" => {
                for _ in 0..x {
                    submit(&mut g, "Trial Ward", None);
                    resolve(&mut g);
                }
                amount = x;
            }
            "attack" => {
                if x > 0 {
                    until(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareAttackers { .. })
                    });
                    let attackers = g
                        .attack_candidates()
                        .into_iter()
                        .map(|id| (id, Target::Player(B)))
                        .collect();
                    g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
                }
                amount = x;
            }
            "death" => {
                if x > 0 {
                    submit(&mut g, "Trial Fall", None);
                    resolve(&mut g);
                }
                amount = i32::from(x > 0);
                size = Some(3);
            }
            "power" | "toughness" => {
                amount = i32::from(x > 0);
                size = Some(if kind == "power" { 2 } else { 4 });
            }
            "wolf" => size = Some(if x == 0 { 2 } else { 3 }),
            "zero" => {
                amount = if x == 0 { 0 } else { 3 };
                size = Some(1);
            }
            "double" | "size" => {
                amount = if kind == "double" {
                    x
                } else {
                    i32::from(x > 0)
                };
                size = Some(x);
            }
            "paid" | "land" | "dino" => amount = x,
            "converge" => amount = if x == 0 { 1 } else { 3 },
            "exile" | "humans" | "wall" | "prowess" => {}
            _ => panic!("{kind}"),
        }
        let id = g.player(A).hand[0];
        let mut act = Action::cast(id, vec![]);
        if variable {
            if let Action::Cast { choices, .. } = &mut act {
                choices.x = x as _;
            }
            let mut too_much = act.clone();
            if let Action::Cast { choices, .. } = &mut too_much {
                choices.x += 1;
            }
            assert!(g.check_action(A, &too_much).is_err());
        }
        g.submit(A, act).unwrap();
        assert!(tokens(&g).is_empty());
        resolve(&mut g);
        let made = tokens(&g);
        assert_eq!(made.len(), amount as usize, "{} x={x}", p.name);
        if let Some(pt) = size {
            for &id in &made {
                let v = g.card_view(id);
                assert_eq!(
                    (v.power, v.toughness),
                    (Some(pt), Some(pt)),
                    "{} x={x}",
                    p.name
                );
                assert_eq!((v.owner, v.controller), (A, A));
                assert!(!v.tapped);
                if kind == "zero" {
                    assert!(format!("{:?}", v.keywords).contains("Flying"));
                }
            }
        } else {
            check_count(&mut g, p, amount);
        }
        match kind {
            "wolf" => {
                submit(&mut g, "Trial Recall", None);
                resolve(&mut g);
                assert_eq!(g.card_view(made[0]).power, Some(1));
            }
            "land" if x > 0 => {
                for &id in &made {
                    assert!(g.obj(id).card.types.has(CardType::Land));
                    assert!(g.legal_mana_actions(A, &|i| i == id).is_empty());
                }
                until(&mut g, |g| g.active == B && g.step == Step::Main1);
                until(&mut g, |g| g.active == A && g.step == Step::Main1);
                for id in made {
                    assert_eq!(g.legal_mana_actions(A, &|i| i == id).len(), 1);
                }
            }
            "exile" | "wall" | "humans" => {
                for &id in &made {
                    assert_eq!(g.attack_candidates().contains(&id), kind != "wall");
                }
                until(&mut g, |g| g.step == Step::End);
                assert_eq!(g.stack.len(), 1, "{:?}", g.pending());
                assert_eq!(tokens(&g), made);
                let mut partial = g.clone();
                bounce(&mut partial, made[0]);
                resolve(&mut partial);
                assert!(tokens(&partial).is_empty());
                resolve(&mut g);
                assert!(tokens(&g).is_empty());
            }
            "prowess" => {
                submit(&mut g, "Trial Blank", None);
                assert_eq!(g.stack.len(), 1);
                resolve(&mut g);
                submit(&mut g, "Trial Ward", None);
                if g.trigger_order_candidates(A).len() == 2 {
                    g.submit(A, Action::PickOptions { picks: vec![1, 0] })
                        .unwrap();
                }
                assert_eq!(g.stack.len(), 3);
                for _ in 0..3 {
                    resolve(&mut g);
                }
                for &id in &made {
                    assert_eq!(g.card_view(id).power, Some(2));
                }
                until(&mut g, |g| g.active == B && g.step == Step::Main1);
                for &id in &made {
                    assert_eq!(g.card_view(id).power, Some(1));
                }
            }
            _ => {}
        }
    }
}

// A second copy of the same spell must not share remembered objects.
fn independent_groups(db: &mut CardDb, p: &Printing) {
    let mana = token_mana::lands(&p.script.lines().nth(1).unwrap()[9..]).repeat(2);
    let state = serde_json::from_value(json!({
        "name":p.name, "players":[
            {"hand":[p.name,p.name],"battlefield":mana,"library":["Island"]},
            {"library":["Island"]}],
        "start":{"active":0,"turn":4,"phase":"main1"}
    }))
    .unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    submit(&mut g, p.name, None);
    resolve(&mut g);
    let first = tokens(&g);
    assert!(!first.is_empty());
    submit(&mut g, p.name, None);
    resolve(&mut g);
    assert_eq!(tokens(&g).len(), 2 * first.len());
    until(&mut g, |g| g.step == Step::End);
    assert_eq!(g.trigger_order_candidates(A).len(), 2);
    for picks in [vec![0, 1], vec![1, 0]] {
        let mut branch = g.clone();
        branch.submit(A, Action::PickOptions { picks }).unwrap();
        assert_eq!(branch.stack.len(), 2);
        resolve(&mut branch);
        let rest = tokens(&branch);
        assert_eq!(rest.len(), first.len());
        assert!(rest == first || rest.iter().all(|id| !first.contains(id)));
        resolve(&mut branch);
        assert!(tokens(&branch).is_empty());
    }
}
