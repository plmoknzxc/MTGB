use super::*;

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let mut field = vec!["Island"; 8];
    let boars = kind == "boar";
    if !boars {
        field.push(p.name);
    }
    if kind == "egg" {
        field.push("Mountain");
    }
    let mut hand = vec!["Trial Remove"; 9];
    if kind == "egg" {
        hand.push("Forest");
    }
    if boars {
        hand.push(p.name);
        field.extend(["Forest", "Forest"]);
    }
    let state = serde_json::from_value(json!({"name":p.name,"players":[
 {"hand":hand,"battlefield":field,"library":vec!["Island";8]},
 {"hand":["Unsummon"],"battlefield":["Island"],"library":vec!["Island";8]}],
 "start":{"turn":3,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    if boars {
        submit(&mut g, p.name, None);
    } else if kind == "egg" {
        let land = *g.player(A).hand.last().unwrap();
        let action = g
            .legal_actions_of_card(A, land)
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. }))
            .unwrap();
        g.submit(A, action).unwrap();
        assert_eq!(g.stack.len(), 1);
        assert!(tokens(&g).is_empty());
    } else {
        let source = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).card.name == p.name)
            .unwrap();
        let mut returned = g.clone();
        bounce(&mut returned, source);
        assert!(tokens(&returned).is_empty() && returned.stack.is_empty());
        submit(&mut g, "Trial Remove", Some(source));
        resolve(&mut g);
        assert_eq!(g.stack.len(), 1);
        assert!(tokens(&g).is_empty());
    }
    resolve(&mut g);
    check(&mut g, p);
    let mut generation = tokens(&g);
    let steps: &[(&str, usize, i32)] = match kind {
        "egg" => &[("Dragon Token", 1, 2)],
        "boar" => &[("Food Token", 3, 0)],
        "ooze" => &[("Ooze Token", 4, 1)],
        "worm" => &[("Whale Token", 1, 6), ("Kraken Token", 1, 9)],
        _ => panic!("{kind}"),
    };
    for &(name, count, size) in steps {
        let mut returned = g.clone();
        bounce(&mut returned, generation[0]);
        assert!(returned.stack.is_empty());
        assert_eq!(tokens(&returned).len(), generation.len() - 1);
        for &obj in &generation {
            submit(&mut g, "Trial Remove", Some(obj));
            resolve(&mut g);
            assert_eq!(g.stack.len(), 1);
            assert_eq!(g.stack[0].source, obj);
            assert!(!g.battlefield.contains(&obj));
            resolve(&mut g);
        }
        generation = tokens(&g);
        assert_eq!(generation.len(), count);
        for &id in &generation {
            let v = g.card_view(id);
            assert_eq!(v.name, name);
            assert_eq!((g.obj(id).owner, g.obj(id).controller), (A, A));
            if size != 0 {
                assert_eq!((v.power, v.toughness), (Some(size), Some(size)));
            } else {
                assert!(g.obj(id).card.types.has(CardType::Artifact));
            }
        }
    }
    let last = generation[0];
    if kind == "egg" {
        assert!(format!("{:?}", g.card_view(last).keywords).contains("Flying"));
        g.submit(A, activate(&g, last).unwrap()).unwrap();
        resolve(&mut g);
        assert_eq!(g.card_view(last).power, Some(3));
    }
    if boars {
        let life = g.player(A).life;
        g.submit(A, activate(&g, last).unwrap()).unwrap();
        assert!(!g.battlefield.contains(&last));
        assert_eq!(g.player(A).life, life);
        resolve(&mut g);
        assert_eq!(g.player(A).life, life + 3);
    } else {
        submit(&mut g, "Trial Remove", Some(last));
        resolve(&mut g);
        assert!(g.stack.is_empty());
    }
    assert_eq!(tokens(&g).len(), generation.len() - 1);
}
