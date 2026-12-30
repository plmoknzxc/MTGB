use super::*;
fn legal(g: &Game, id: ObjectId) -> Vec<Action> {
    g.legal_actions_of_card(A, id)
}
fn cast(g: &Game, id: ObjectId, alt: bool) -> Option<Action> {
    legal(g, id)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()==alt))
}
fn lands(cost: &str) -> Vec<&'static str> {
    cost.split_whitespace()
        .flat_map(|s| {
            vec![
                match s {
                    "W" => "Plains",
                    "U" => "Island",
                    "B" => "Swamp",
                    "R" | "RG" => "Mountain",
                    _ => "Forest",
                };
                s.parse().unwrap_or(1)
            ]
        })
        .collect()
}
fn fixture(db: &mut CardDb, p: &Printing, field: Vec<&str>) -> Game {
    scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
      {"battlefield":field,"hand":[p.name,GIANT,GIANT,"Module Gain"],"library":vec!["Forest";24]},
      {"library":vec!["Forest";24]}],"start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap()
}
fn timed(db: &mut CardDb, p: &Printing) {
    let mut field = if p.name == "Pentad Prism" {
        vec!["Island", "Forest"]
    } else if p.script.contains("ManaCost:no cost") {
        vec![]
    } else {
        lands(p.script.lines().nth(1).unwrap()[9..].trim())
    };
    let mut g = fixture(db, p, field.clone());
    let card = g.player(A).hand[0];
    if field.is_empty() {
        assert!(cast(&g, card, false).is_none());
        field.push(p.name);
        g = fixture(db, p, field);
    } else {
        play(&mut g, A, None);
        resolve(&mut g);
        if p.name == "Rift Sower" {
            advance(&mut g, |s| s.turn == 6 && s.step == Step::Main1);
        }
    }
    let id = find(&g, p.name, A);
    if p.name == "Zagoth Crystal" {
        let mut cy = fixture(db, p, vec!["Island", "Island"]);
        let action = legal(&cy, cy.player(A).hand[0])
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        cy.submit(A, action).unwrap();
        resolve(&mut cy);
        assert_eq!(cy.player(A).hand.len(), 4);
        assert_eq!(cy.player(A).graveyard.len(), 1);
    }
    if p.name == "Pentad Prism" {
        let mut same = fixture(db, p, vec!["Forest", "Forest"]);
        play(&mut same, A, None);
        resolve(&mut same);
        let source = find(&same, p.name, A);
        let a = same.legal_mana_actions(A, &|i| i == source)[0].clone();
        same.submit(A, a).unwrap();
        assert!(same.legal_mana_actions(A, &|i| i == source).is_empty());
    }
    let expected = match p.name {
        "Workhorse" | "Sol Talisman" => vec![5],
        "Zagoth Crystal" => vec![1, 2, 4],
        _ => vec![0, 1, 2, 3, 4],
    };
    let times = match p.name {
        "Workhorse" => 4,
        "Morselhoarder" | "Pentad Prism" => 2,
        _ => 1,
    };
    for n in 1..=times {
        let actions = g.legal_mana_actions(A, &|i| i == id);
        assert_eq!(actions.len(), expected.len());
        for a in &actions {
            let mut single = g.clone();
            single.submit(A, a.clone()).unwrap();
            let pool = single.player(A).pool.counts();
            let amount = match p.name {
                "Lotus Bloom" => 3,
                "Sol Talisman" => 2,
                _ => 1,
            };
            let delta: Vec<i32> = pool
                .iter()
                .zip(g.player(A).pool.counts())
                .map(|(&v, b)| v as i32 - b as i32)
                .collect();
            assert_eq!(delta.iter().sum::<i32>(), amount);
            assert!(expected.iter().any(|&i| delta[i] == amount));
        }
        g.submit(A, actions[0].clone()).unwrap();
        if p.name == "Morselhoarder" {
            assert_eq!(
                stats(&g, id)[0],
                p.script.lines().nth(3).unwrap()[3..]
                    .split('/')
                    .next()
                    .unwrap()
                    .parse::<i32>()
                    .unwrap()
                    - 2
                    + n
            );
        }
    }
    assert!(g.legal_mana_actions(A, &|i| i == id).is_empty());
    assert_eq!(
        g.battlefield.contains(&id),
        !matches!(p.name, "Lotus Bloom" | "Workhorse")
    );
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    if p.chain.unwrap().event == "timed_mana" {
        return timed(db, p);
    }
    let c = p.chain.unwrap();
    let normal = lands(p.script.lines().nth(1).unwrap()[9..].trim());
    let mut full = fixture(db, p, normal.clone());
    play(&mut full, A, None);
    resolve(&mut full);
    let printed = find(&full, p.name, A);
    assert!(!full.card_view(printed).face_down);
    if p.name == "Dust Animus" {
        assert_eq!(stats(&full, printed), [2, 3, 0]);
    }
    if c.target == "Morph" {
        if !c.cost.contains('<') {
            super::batch78::morph(db, p);
            return;
        }
        let mut g = fixture(db, p, vec!["Island", "Island", "Island", GIANT, GIANT]);
        let card = g.player(A).hand[0];
        let face = legal(&g, card)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.face_down))
            .unwrap();
        g.submit(A, face).unwrap();
        resolve(&mut g);
        let id = find(&g, p.name, A);
        assert_eq!(stats(&g, id), [2, 2, 0]);
        assert!(g.card_view(id).face_down);
        let action = legal(&g, id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        let hand = g.player(A).hand.len();
        g.submit(A, action).unwrap();
        assert!(!g.card_view(id).face_down && g.stack.is_empty());
        match p.name {
            "Zombie Cutthroat" => assert_eq!(g.player(A).life, 15),
            "Putrid Raptor" => assert_eq!(g.player(A).hand.len(), hand - 1),
            "Raven Guild Initiate" => assert_eq!(g.player(A).hand.len(), hand + 1),
            _ => panic!(),
        }
        return;
    }
    let cost = lands(if c.target == "Foretell" { "2" } else { c.cost });
    let mut field = cost.clone();
    if c.target == "Spectacle" {
        field.push(GIANT);
    }
    let mut g = fixture(db, p, field);
    let card = g.player(A).hand[0];
    match c.target {
        "Surge" | "Spectacle" => {
            assert!(cast(&g, card, true).is_none());
            if c.target == "Surge" {
                g.submit(A, Action::cast(g.player(A).hand[3], vec![]))
                    .unwrap();
                resolve(&mut g);
            } else {
                let src = find(&g, GIANT, A);
                advance(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(src, Target::Player(B))],
                    },
                )
                .unwrap();
                advance(&mut g, |s| s.step == Step::Main2);
                assert!(g.player(B).life < 20);
            }
            let action = cast(&g, card, true).unwrap();
            g.submit(A, action).unwrap();
            resolve(&mut g);
            find(&g, p.name, A);
            assert!(g
                .battlefield
                .iter()
                .filter(|&&i| g.obj(i).card.name != p.name)
                .all(|&i| g.obj(i).tapped));
        }
        "Foretell" | "Plot" | "Warp" => {
            let mut before = normal.clone();
            before.extend(cost.clone());
            before.extend(lands(c.cost));
            let mut g = fixture(db, p, before);
            let card = g.player(A).hand[0];
            let action = if c.target == "Warp" {
                cast(&g, card, true).unwrap()
            } else {
                legal(&g, card)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap()
            };
            g.submit(A, action).unwrap();
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                cost.len()
            );
            if c.target == "Warp" {
                resolve(&mut g);
                find(&g, p.name, A);
                advance(&mut g, |s| !s.stack.is_empty());
                resolve(&mut g);
            }
            let ex = g.player(A).exile[0];
            assert_eq!(g.obj(ex).card.name, p.name);
            assert!(cast(&g, ex, true).is_none());
            if c.target == "Foretell" {
                assert!(g.exile_card_view(ex, B).name.is_empty());
                assert_eq!(g.exile_card_view(ex, A).real_name.as_deref(), Some(p.name));
            }
            advance(&mut g, |s| s.turn == 6 && s.step == Step::Main1);
            let action = cast(&g, ex, true).unwrap();
            g.submit(A, action).unwrap();
            let spent = match c.target {
                "Warp" => normal.len(),
                "Foretell" => lands(c.cost).len(),
                _ => 0,
            };
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                spent
            );
            resolve(&mut g);
            let id = find(&g, p.name, A);
            assert!(g.player(A).exile.is_empty());
            if p.name == "Dust Animus" {
                assert_eq!(stats(&g, id), [4, 5, 2]);
            }
            if c.target == "Warp" {
                advance(&mut g, |s| s.turn == 7);
                assert!(g.battlefield.contains(&id));
            }
        }
        _ => panic!(),
    }
}
