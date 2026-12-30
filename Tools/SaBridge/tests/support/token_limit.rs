use super::*;
pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let name = p.name;
    let spell = kind == "odds";
    let mut field = vec![
        "Plains", "Plains", "Plains", "Plains", "Mountain", "Mountain", "Forest", "Forest",
    ];
    if !spell {
        field.push(name);
    }
    let opponents = if matches!(kind, "keeper" | "odds") {
        vec!["Memnite", "Memnite"]
    } else {
        vec![]
    };
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":name,"players":[
         {"hand":[name,"Trial Remove"],"battlefield":field,"library":vec!["Island";10]},
         {"battlefield":opponents,"library":vec!["Island";10]}],
         "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    let src = if spell {
        g.player(A).hand[0]
    } else {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap()
    };
    if spell || kind == "keeper" {
        // At parity there is no eligible opponent. In a multiplayer game
        // Even the Odds also fails when just one of the opponents is tied.
        let mut board = vec!["Plains", "Plains", "Plains", "Forest"];
        if !spell {
            board.push(name);
        }
        for others in [false, true] {
            let mut players = vec![
                json!({"hand":[name],"battlefield":board,"library":["Island"]}),
                json!({"battlefield":if spell {vec![]}else{vec!["Memnite"]},"library":["Island"]}),
            ];
            if others {
                players.push(json!({"battlefield":["Memnite","Memnite"],"library":["Island"]}));
            }
            let parity = scenario::build(
                db,
                &serde_json::from_value(json!({"name":name,"players":players,
                "start":{"turn":3,"active":0,"phase":"main1"}}))
                .unwrap(),
            )
            .unwrap();
            if spell {
                assert!(
                    parity
                        .check_action(A, &Action::cast(parity.player(A).hand[0], vec![]))
                        .is_err(),
                    "parity {others}"
                );
            } else {
                let id = *parity
                    .battlefield
                    .iter()
                    .find(|&&id| parity.obj(id).card.name == name)
                    .unwrap();
                let legal = activate(&parity, id);
                assert_eq!(legal.is_some(), others);
                if let Some(Action::Activate { choices, .. }) = legal {
                    assert_eq!(choices.targets, vec![vec![Target::Player(PlayerId(2))]]);
                }
            }
        }
    }
    if spell {
        for a in 0..3 {
            for b in 0..3 {
                for c in 0..3 {
                    let mut mine = field.clone();
                    mine.extend(vec!["Memnite"; a]);
                    let players = vec![
                        json!({"hand":[name],"battlefield":mine,"library":["Island"]}),
                        json!({"battlefield":vec!["Memnite";b],"library":["Island"]}),
                        json!({"battlefield":vec!["Memnite";c],"library":["Island"]}),
                    ];
                    let grid = scenario::build(
                        db,
                        &serde_json::from_value(json!({"name":name,"players":players,
                        "start":{"turn":3,"active":0,"phase":"main1"}}))
                        .unwrap(),
                    )
                    .unwrap();
                    let action = Action::cast(grid.player(A).hand[0], vec![]);
                    assert_eq!(
                        grid.check_action(A, &action).is_ok(),
                        a < b && a < c,
                        "{a} {b} {c}"
                    );
                }
            }
        }
    }
    if matches!(kind, "liberator" | "usher" | "untap") {
        assert!(activate(&g, src).is_none(), "before attack");
        until(&mut g, |g| {
            matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(src, Target::Player(B))],
            },
        )
        .unwrap();
        until(&mut g, |g| g.step == Step::Main2);
    }
    if spell {
        g.submit(A, Action::cast(src, vec![])).unwrap();
    } else {
        let act = activate(&g, src).expect("should have action");
        g.submit(A, act).unwrap();
        assert!(activate(&g, src).is_none(), "duplicate");
    }
    assert_eq!(g.stack.len(), 1);
    assert!(tokens(&g).is_empty());
    if kind == "keeper" {
        let mut branch = g.clone();
        let enemy = *branch
            .battlefield
            .iter()
            .find(|&&id| branch.obj(id).controller == B)
            .unwrap();
        submit(&mut branch, "Trial Remove", Some(enemy));
        resolve(&mut branch);
        resolve(&mut branch);
        check(&mut branch, p);
    }
    resolve(&mut g);
    check(&mut g, p);
    if kind == "security" {
        let id = tokens(&g)[0];
        let remove = *g
            .player(A)
            .hand
            .iter()
            .find(|&&c| g.obj(c).card.name == "Trial Remove")
            .unwrap();
        g.submit(A, Action::cast(remove, vec![Target::Object(id)]))
            .unwrap();
        resolve(&mut g);
        assert!(activate(&g, src).is_none());
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        g.submit(B, Action::Pass).unwrap();
        assert!(activate(&g, src).is_some());
    }
    if kind == "untap" {
        assert!(!g.obj(src).tapped);
    }
    if kind == "exert" {
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        until(&mut g, |g| g.active == A && g.step == Step::Main1);
        assert!(g.obj(src).tapped);
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        until(&mut g, |g| g.active == A && g.step == Step::Main1);
        assert!(!g.obj(src).tapped);
    }
}
