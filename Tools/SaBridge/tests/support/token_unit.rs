use super::*;

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let name = p.name;
    let mut field = vec![
        "Memnite", "Plains", "Forest", "Mountain", "Mountain", "Mountain",
    ];
    let spell = kind == "posse";
    let discard = matches!(kind, "harrier" | "elves");
    let entry = kind == "entry";
    if !spell && !entry {
        field.push(name);
    }
    let state=serde_json::from_value(json!({"name":name,"players":[
 {"hand":[name,"Trial Remove","Holy Strength","Swamp"],"battlefield":field,"library":vec!["Island";6]},
 {"battlefield":["Memnite"],"library":vec!["Island";6]}],
 "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let find = |g: &Game, n: &str, who| {
        *g.battlefield
            .iter()
            .find(|&&x| g.obj(x).controller == who && g.obj(x).card.name == n)
            .unwrap()
    };
    if spell {
        for x in [0, 1, 2] {
            let mut branch = g.clone();
            let mut act = Action::cast(g.player(A).hand[0], vec![]);
            if let Action::Cast { choices, .. } = &mut act {
                choices.x = x;
            }
            branch.submit(A, act).unwrap();
            resolve(&mut branch);
            assert_eq!(tokens(&branch).len(), x as usize);
            if x == 2 {
                g = branch;
            }
        }
    } else {
        let src = if entry {
            g.player(A).hand[0]
        } else {
            find(&g, name, A)
        };
        if discard {
            let mut act = activate(&g, src).unwrap();
            let discarded = g.player(A).hand[3];
            if let Action::Activate { choices, .. } = &mut act {
                choices.discard.clear();
                choices.cost_picks = vec![vec![discarded]];
            }
            g.submit(A, act).unwrap();
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&x| g.obj(x).card.name == "Swamp"));
        } else {
            let (idx, tg) = match kind {
                "dragon" => (2, vec![Target::Object(src)]),
                "death" => (1, vec![Target::Object(src)]),
                "entry" => (0, vec![]),
                _ => panic!("unexpected case"),
            };
            g.submit(A, Action::cast(g.player(A).hand[idx], tg))
                .unwrap();
            resolve(&mut g);
        }
        assert!(tokens(&g).is_empty());
        resolve(&mut g);
    }
    check(&mut g, p);
    let id = tokens(&g)[0];
    if kind == "dragon" {
        for pt in [3, 4] {
            let act = activate(&g, id).unwrap();
            g.submit(A, act).unwrap();
            resolve(&mut g);
            assert_eq!(g.card_view(id).power, Some(pt));
        }
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        assert_eq!(g.card_view(id).power, Some(2));
        return;
    }
    assert!(activate(&g, id).is_none());
    assert!(g.legal_mana_actions(A, &|x| x == id).is_empty());
    until(&mut g, |g| g.active == B && g.step == Step::Main1);
    until(&mut g, |g| g.active == A && g.step == Step::Main1);
    if kind == "elves" {
        let acts = g.legal_mana_actions(A, &|x| x == id);
        assert_eq!(acts.len(), 1);
        g.submit(A, acts.into_iter().next().unwrap()).unwrap();
        assert!(g.obj(id).tapped && g.stack.is_empty());
        return;
    }
    if kind != "harrier" {
        let mut combat = g.clone();
        until(&mut combat, |g| g.step == Step::BeginCombat);
        assert!(activate(&combat, id).is_none());
    }
    let mut act = activate(&g, id).unwrap();
    for target in [find(&g, "Memnite", B), find(&g, "Memnite", A)] {
        if let Action::Activate { choices, .. } = &mut act {
            choices.targets = vec![vec![Target::Object(target)]];
        }
        assert_eq!(
            g.check_action(A, &act).is_ok(),
            kind == "harrier" || g.obj(target).controller == A
        );
    }
    let ally = find(&g, "Memnite", A);
    g.submit(A, act).unwrap();
    assert!(g.obj(id).tapped);
    resolve(&mut g);
    if kind == "harrier" {
        assert!(g.obj(ally).tapped);
    } else {
        assert_eq!(g.card_view(ally).power, Some(2));
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        assert_eq!(g.card_view(ally).power, Some(1));
    }
}
