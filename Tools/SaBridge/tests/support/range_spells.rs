use super::*;
use mtg_engine::Zone;

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

pub fn verify(db: &mut CardDb, p: &Printing) {
    let chain = p.chain.unwrap();
    let (_, min, max) = chain.ops[0];
    let (effect, a, b) = chain.ops[1];
    let grave = effect == "Recover";
    let (good, bad) = match chain.target {
        "Land" => ("Swamp", "Runeclaw Bear"),
        "Artifact" => ("Sol Ring", "Runeclaw Bear"),
        "Permanent.nonLand" => ("Sol Ring", "Swamp"),
        "Creature.withoutFlying" => ("Runeclaw Bear", "Serra Angel"),
        "Creature,Enchantment" => ("Module Rite", "Sol Ring"),
        "Creature.YouOwn" => ("Runeclaw Bear", "Forest"),
        "Permanent.YouOwn" => ("Runeclaw Bear", "Shock"),
        "Creature" | "Creature.YouCtrl" => ("Runeclaw Bear", "Forest"),
        other => panic!("{other}"),
    };
    let mut mana = vec![];
    for part in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
        match part {
            "W" => mana.push("Plains"),
            "U" => mana.push("Island"),
            "R" => mana.push("Mountain"),
            "G" => mana.push("Forest"),
            "B" => mana.push("Swamp"),
            _ => mana.extend(vec!["Island"; part.parse().unwrap()]),
        }
    }
    let mut pool = vec![good; 4];
    pool.push(bad);
    let mut state = json!({"name":p.name,"players":[
        {"battlefield":mana,"hand":[p.name],"library":["Island","Plains"]},
        {"hand":[if grave {"Module Exile"} else {"Module Kill"}],"library":["Forest","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}});
    let zone = if grave { "graveyard" } else { "battlefield" };
    let own = grave || chain.target == "Creature.YouCtrl";
    if !own {
        state["players"][1][zone] = json!(pool);
    } else {
        if !grave {
            pool.extend(mana);
        }
        state["players"][0][zone] = json!(pool);
        state["players"][1][zone] = json!([good]);
    }
    let g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
    let source = g.player(A).hand[0];
    let seat = if own { A } else { B };
    let objects = if grave {
        &g.player(seat).graveyard
    } else {
        &g.battlefield
    };
    let by_name = |n: &str| {
        objects
            .iter()
            .copied()
            .filter(|&i| g.obj(i).card.name == n && g.obj(i).owner == seat)
            .collect::<Vec<_>>()
    };
    let ids = by_name(good);
    assert_eq!(ids.len(), 4);
    let mut illegal = vec![by_name(bad)[0]];
    if own {
        illegal.push(if grave {
            g.player(B).graveyard[0]
        } else {
            find(&g, good, B)
        });
    }
    let cast = |picks: &[ObjectId]| {
        let mut action = Action::cast(source, vec![]);
        // Optional targeting still has one target slot when the user chooses zero.
        if let Action::Cast { choices, .. } = &mut action {
            choices.targets = vec![picks.iter().copied().map(Target::Object).collect()];
        }
        action
    };
    for id in illegal {
        assert!(g.clone().submit(A, cast(&[ids[0], id])).is_err());
    }
    assert!(g.clone().submit(A, cast(&[ids[0], ids[0]])).is_err());
    let mut poor = g.clone();
    for id in poor.battlefield.clone() {
        std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
    }
    assert!(poor.submit(A, cast(&ids[..2])).is_err());
    for count in 0..=4 {
        let mut branch = g.clone();
        let result = branch.submit(A, cast(&ids[..count]));
        if !(min..=max).contains(&(count as i32)) {
            assert!(result.is_err());
            continue;
        }
        result.unwrap();
        assert_eq!(branch.stack[0].targets.iter().flatten().count(), count);
        if count == 2 {
            let mut changed = branch.clone();
            pass(&mut changed);
            let reply = changed.player(B).hand[0];
            changed
                .submit(B, Action::cast(reply, vec![Target::Object(ids[0])]))
                .unwrap();
            resolve(&mut changed);
            assert!(changed.obj(ids[0]).moved_to.is_some());
            resolve(&mut changed);
            check(&changed, ids[1], effect, a, b);
            assert!(changed.stack.is_empty());
        }
        resolve(&mut branch);
        assert!(branch.stack.is_empty());
        for &id in &ids[..count] {
            check(&branch, id, effect, a, b);
            for &(key, _, _) in &chain.ops[1..] {
                if matches!(key, "First Strike" | "Lifelink" | "Flying") {
                    assert!(branch
                        .card_view(id)
                        .keywords
                        .iter()
                        .any(|k| format!("{k:?}") == key.replace(' ', "")));
                }
            }
        }
        for &id in &ids[count..] {
            assert!(branch.obj(id).moved_to.is_none());
            assert_eq!(branch.obj(id).tapped, g.obj(id).tapped);
            assert_eq!(branch.card_view(id).power, g.card_view(id).power);
            assert_eq!(branch.card_view(id).keywords, g.card_view(id).keywords);
        }
    }
}

fn check(g: &Game, id: ObjectId, effect: &str, a: i32, b: i32) {
    match effect {
        "Tap" => assert!(g.obj(id).tapped),
        "PutCounter" => assert_eq!(g.obj(id).counters.get(&CounterKind::P1P1), Some(&1)),
        "Pump" => assert_eq!(
            (g.card_view(id).power, g.card_view(id).toughness),
            (Some(2 + a), Some(2 + b))
        ),
        "Flying" => assert!(g
            .card_view(id)
            .keywords
            .iter()
            .any(|k| format!("{k:?}") == "Flying")),
        other => {
            let dest = match other {
                "Recover" | "Bounce" => Zone::Hand,
                "Destroy" => Zone::Graveyard,
                "Exile" => Zone::Exile,
                _ => panic!("{other}"),
            };
            let moved = g.obj(id).moved_to.unwrap();
            assert_eq!(g.obj(moved).zone, dest);
            assert_eq!(g.obj(moved).owner, g.obj(id).owner);
        }
    }
}
