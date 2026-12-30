use super::*;

fn paid(mut action: Action, ids: &[ObjectId]) -> Action {
    let (Action::Cast { choices, .. } | Action::Activate { choices, .. }) = &mut action else {
        panic!()
    };
    choices.sacrifice.clear();
    choices.discard.clear();
    choices.cost_picks = vec![ids.to_vec()];
    action
}

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    match kind {
        "soil" | "bearscape" | "dead" | "marshal" | "caller" | "influence" => {
            return from_zone(db, p, kind)
        }
        "gisa" | "ooze" | "bed" | "pests" | "carrion" => return sacrifice(db, p, kind),
        _ => (),
    }
    let (price, need, helper, taps, self_ok) = match kind {
        "evangel" => ("1", 1, "Trial Blank", true, false),
        "priest" => ("", 2, "Trial Blank", true, false),
        "cohort" => ("", 1, "Universal Automaton", true, false),
        "elves" => ("", 5, "Trial Blank", true, true),
        "shaman" => ("3 B", 1, "Universal Automaton", false, true),
        "warrens" => ("2 R", 2, "Universal Automaton", false, false),
        "claw" => ("", 2, "Trial Blank", false, false),
        "rebirth" => ("R", 1, "Trial Stone", false, false),
        _ => panic!("{kind}"),
    };
    let spell = kind == "rebirth";
    let mut field = token_mana::lands(price);
    if !spell {
        field.push(p.name);
    }
    let hand = if spell {
        vec![p.name]
    } else {
        vec!["Trial Remove", "Trial Tap"]
    };
    field.extend(vec![helper; need + 1]);
    let bad = if matches!(kind, "elves" | "cohort" | "shaman" | "warrens" | "rebirth") {
        "Trial Snake"
    } else {
        "Trial Shrine"
    };
    field.push(bad);
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":hand,"battlefield":field,"library":["Island"]},
        {"battlefield":[helper,"Memnite"],"library":["Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    let find = |name: &str, who| {
        g.battlefield
            .iter()
            .copied()
            .find(|&id| g.obj(id).card.name == name && g.obj(id).controller == who)
            .unwrap()
    };
    let src = if spell {
        g.player(A).hand[0]
    } else {
        find(p.name, A)
    };
    let other = find(helper, B);
    let invalid = find(bad, A);
    let victim = find("Memnite", B);
    if kind == "priest" {
        assert!(activate(&g, src).is_none());
        submit(&mut g, "Trial Remove", Some(victim));
        resolve(&mut g);
    }
    let action = if spell {
        Action::cast(src, vec![])
    } else {
        activate(&g, src).unwrap_or_else(|| panic!("{}", p.name))
    };
    let (pool, n) = g.cost_pick_pool(A, &action, 0).unwrap();
    assert_eq!(n, need);
    let mut helpers = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).controller == A && g.obj(id).card.name == helper)
        .collect::<Vec<_>>();
    assert_eq!(helpers.len(), n + 1);
    assert_eq!(
        pool.len(),
        n + 1 + usize::from(self_ok),
        "{} {:?}",
        p.name,
        pool
    );
    assert_eq!(pool.contains(&src), self_ok);
    assert!(helpers.iter().all(|id| pool.contains(id)));
    let spare = helpers.remove(0);
    if taps {
        let mut branch = g.clone();
        submit(&mut branch, "Trial Tap", Some(spare));
        resolve(&mut branch);
        assert!(branch.obj(spare).tapped);
        assert!(!branch
            .cost_pick_pool(A, &action, 0)
            .unwrap()
            .0
            .contains(&spare));
        let mut invalid = helpers.clone();
        invalid[0] = spare;
        assert!(branch.submit(A, paid(action.clone(), &invalid)).is_err());
    }
    for id in [other, invalid, src] {
        if id == src && self_ok {
            continue;
        }
        let mut rejected = helpers.clone();
        rejected[0] = id;
        assert!(
            g.clone()
                .submit(A, paid(action.clone(), &rejected))
                .is_err(),
            "{} {:?}",
            p.name,
            id
        );
    }
    assert!(
        g.clone()
            .submit(A, paid(action.clone(), &helpers[..n - 1]))
            .is_err(),
        "short {}",
        p.name
    );
    if n > 1 {
        assert!(
            g.clone()
                .submit(A, paid(action.clone(), &vec![spare; n]))
                .is_err(),
            "duplicate {}",
            p.name
        );
    }
    if self_ok {
        let mut alt = g.clone();
        let mut ids = helpers.clone();
        ids[0] = src;
        alt.submit(A, paid(action.clone(), &ids)).unwrap();
        if taps {
            assert!(alt.obj(src).tapped);
        } else {
            assert!(!alt.battlefield.contains(&src));
        }
        resolve(&mut alt);
        check(&mut alt, p);
    }
    g.submit(A, paid(action, &helpers)).unwrap();
    assert!(tokens(&g).is_empty() && g.stack.len() == 1);
    assert!(g.battlefield.contains(&spare) && !g.obj(spare).tapped);
    for id in helpers {
        if taps {
            assert!(g.obj(id).tapped);
        } else {
            assert!(!g.battlefield.contains(&id));
        }
    }
    if taps {
        assert_eq!(g.obj(src).tapped, !self_ok);
    }
    if !spell {
        assert!(activate(&g, src).is_none(), "can repeat {}", p.name);
    }
    resolve(&mut g);
    check(&mut g, p);
}

fn from_zone(db: &mut CardDb, p: &Printing, kind: &str) {
    let (price, n) = match kind {
        "soil" => ("1", 2),
        "bearscape" => ("1 G", 2),
        "dead" => ("2 R", 1),
        "marshal" => ("2 B", 1),
        "caller" => ("3 B", 1),
        "influence" => ("", 1),
        _ => panic!("{kind}"),
    };
    let mut field = token_mana::lands(price);
    field.push(p.name);
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":["Trial Stone","Island","Forest"],"battlefield":field,
          "graveyard":["Memnite","Trial Blank","Island"],"library":["Island"]},
        {"graveyard":["Trial Blank","Memnite","Island"],"library":["Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    let src = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == p.name)
        .unwrap();
    let action = activate(&g, src).unwrap_or_else(|| panic!("{}", p.name));
    let (pool, count) = g.cost_pick_pool(A, &action, 0).unwrap();
    assert_eq!(count, n);
    let own = g.player(A).graveyard.clone();
    let opp = g.player(B).graveyard.clone();
    let hand = g.player(A).hand.clone();
    let ids = match kind {
        "soil" => {
            assert_eq!(pool.len(), 4);
            assert!(!pool.contains(&own[2]) && !pool.contains(&opp[2]));
            assert!(g
                .clone()
                .submit(A, paid(action.clone(), &[own[0], opp[0]]))
                .is_err());
            let mut alt = g.clone();
            alt.submit(A, paid(action.clone(), &own[..2])).unwrap();
            resolve(&mut alt);
            check(&mut alt, p);
            &opp[..2]
        }
        "bearscape" => {
            assert_eq!(pool.len(), 3);
            assert!(g
                .clone()
                .submit(A, paid(action.clone(), &opp[..2]))
                .is_err());
            &own[1..]
        }
        "influence" => {
            assert_eq!(pool.len(), 2);
            assert!(g
                .clone()
                .submit(A, paid(action.clone(), &hand[..1]))
                .is_err());
            &hand[2..]
        }
        _ => {
            assert_eq!(pool.len(), 2);
            assert!(g
                .clone()
                .submit(A, paid(action.clone(), &own[2..]))
                .is_err());
            assert!(g
                .clone()
                .submit(A, paid(action.clone(), &opp[..1]))
                .is_err());
            &own[1..2]
        }
    };
    assert!(ids.iter().all(|id| pool.contains(id)));
    assert!(g
        .clone()
        .submit(A, paid(action.clone(), &ids[..n - 1]))
        .is_err());
    g.submit(A, paid(action, ids)).unwrap_or_else(|e|panic!("{} {e:?}",p.name));
    if kind == "influence" {
        assert_eq!(g.player(A).hand.len(), 2);
        assert_eq!(
            g.obj(*g.player(A).graveyard.last().unwrap()).card.name,
            "Forest"
        );
    } else {
        let who = if kind == "soil" { B } else { A };
        assert_eq!(g.player(who).graveyard.len(), 3 - n);
        assert_eq!(g.player(who).exile.len(), n);
        assert!(ids.iter().all(|id| !g.player(who).graveyard.contains(id)));
    }
    assert!(tokens(&g).is_empty() && g.stack.len() == 1);
    resolve(&mut g);
    check(&mut g, p);
    if kind == "dead" {
        for _ in 0..60 {
            if !g.stack.is_empty() {
                break;
            }
            step(&mut g);
        }
        assert_eq!(g.stack.len(), 1);
        assert_eq!(tokens(&g).len(), 1);
        resolve(&mut g);
        assert!(tokens(&g).is_empty());
    }
}

fn sacrifice(db: &mut CardDb, p: &Printing, kind: &str) {
    let (price, spell) = match kind {
        "gisa" => ("B", false),
        "ooze" => ("1 G", false),
        "bed" => ("1 U U", false),
        "pests" => ("B G", true),
        "carrion" => ("1 B B", true),
        _ => panic!(),
    };
    let mut field = token_mana::lands(price);
    if !spell {
        field.push(p.name);
    }
    field.extend(["Wind Drake", "Ornithopter"]);
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":["Trial Growth","Trial Remove",p.name],"battlefield":field,"library":["Island"]},
        {"battlefield":["Wind Drake"],"library":["Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    let victim = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Wind Drake" && g.obj(id).controller == A)
        .unwrap();
    // 2 printed power, 3 mana value, 5 last known power.
    submit(&mut g, "Trial Growth", Some(victim));
    resolve(&mut g);
    assert_eq!(g.card_view(victim).power, Some(5));
    let src = if spell {
        *g.player(A).hand.last().unwrap()
    } else {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == p.name)
            .unwrap()
    };
    let action = if spell {
        Action::cast(src, vec![])
    } else {
        activate(&g, src).unwrap()
    };
    let (pool, n) = g.cost_pick_pool(A, &action, 0).unwrap();
    assert_eq!(n, 1);
    assert!(pool.contains(&victim) && !pool.contains(&src));
    assert!(pool.iter().all(|&id| g.obj(id).controller == A));
    let zero = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Ornithopter")
        .unwrap();
    if kind == "bed" {
        assert!(g.clone().submit(A, paid(action.clone(), &[zero])).is_err());
    } else {
        let mut alt = g.clone();
        alt.submit(A, paid(action.clone(), &[zero])).unwrap();
        resolve(&mut alt);
        assert!(tokens(&alt).is_empty());
    }
    if kind == "ooze" {
        let mut alt = g.clone();
        submit(&mut alt, "Trial Remove", Some(zero));
        assert!(activate(&alt, src).is_none());
    }
    assert!(g.clone().submit(A, paid(action.clone(), &[])).is_err());
    g.submit(A, paid(action, &[victim])).unwrap();
    assert!(!g.battlefield.contains(&victim) && tokens(&g).is_empty());
    assert_eq!(g.stack.len(), 1);
    resolve(&mut g);
    if kind == "ooze" {
        let made = tokens(&g);
        assert_eq!(made.len(), 1);
        let view = g.card_view(made[0]);
        assert_eq!((view.power, view.toughness), (Some(5), Some(5)));
        assert!(g.characteristics(made[0]).types.has_subtype("Ooze"));
    } else {
        check_count(&mut g, p, if kind == "bed" { 3 } else { 5 });
    }
    if kind == "pests" {
        let before = g.player(A).life;
        let target = tokens(&g)[0];
        submit(&mut g, "Trial Remove", Some(target));
        resolve(&mut g);
        assert_eq!(g.stack.len(), 1);
        resolve(&mut g);
        assert_eq!(g.player(A).life, before + 1);
    }
}
