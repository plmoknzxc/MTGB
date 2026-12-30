use super::*;
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let target = p.chain.unwrap().target;
    let mut field = vec![p.name, BEAR, "Forest", "Forest"];
    if target == "Morph" {
        field.push(p.name);
    }
    let mut g = events99::fixture99(db, p, field, vec![RELIC], vec!["Forest"; 12]);
    let id = find(&g, p.name, A);
    match target {
        "Reinforce" => return actions103::verify(db, p),
        "SingleDamage" => {
            let mut db=CardDb::from_texts([p.script,
                "Name:Half\nManaCost:0\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 2",
                "Name:Whole\nManaCost:0\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 4",
                "Name:Forest\nTypes:Basic Land Forest"]);
            for shots in [vec!["Half", "Half"], vec!["Whole"]] {
                let mut s=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":[p.name],"hand":shots,"library":["Forest"]},{"library":["Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                let ogre = find(&s, p.name, A);
                for _ in &shots {
                    play(&mut s, A, Some(ogre));
                    resolve(&mut s);
                }
                assert_eq!(s.battlefield.contains(&ogre), shots.len() == 2);
            }
            return;
        }
        "Mentor" => {
            let ally = find(&g, BEAR, A);
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B)), (ally, Target::Player(B))],
                },
            )
            .unwrap();
            while !matches!(g.pending(), Decision::DeclareBlockers { .. }) {
                let (who, a) = scenario::default_answer(&g).unwrap();
                g.submit(who, a).unwrap();
                assert_eq!(g.turn, 4);
            }
            assert_eq!(stats(&g, ally)[2], 1);
            return;
        }
        "Ward" => {
            play(&mut g, A, None);
            resolve(&mut g);
            assert_eq!(stats(&g, id), [2, 4, 0]);
            resolve(&mut g);
            advance(&mut g, |s| s.turn == 5);
            assert_eq!(stats(&g, id), [1, 3, 0]);
            return;
        }
        "Untap" => {
            assert!(g.legal_mana_actions(A, &|o| o == id).is_empty());
            events99::attack(&mut g, id);
        }
        "Identity" => {
            assert!(g.legal_mana_actions(A, &|o| o == id).is_empty());
            return;
        }
        "Dethrone" | "Lumber" | "Morph" => {}
        _ => panic!("{}", p.name),
    }
    let actions = g.legal_mana_actions(A, &|o| o == id);
    let mut outputs = std::collections::BTreeSet::new();
    for a in actions {
        let mut v = g.clone();
        v.submit(A, a).unwrap();
        if let Decision::PickCards { options, min, .. } = v.pending() {
            assert_eq!(min, if target == "Morph" { 2 } else { 1 });
            assert!(options
                .iter()
                .all(|&o| v.obj(o).card.name == if target == "Morph" { p.name } else { "Forest" }));
            v.submit(
                A,
                Action::PickCards {
                    cards: options[..min].to_vec(),
                },
            )
            .unwrap();
        }
        let mut states = vec![];
        if matches!(v.pending(), Decision::Allocate { .. }) {
            for r in 1..=2 {
                let mut z = v.clone();
                z.submit(
                    A,
                    Action::Allocate {
                        amounts: vec![r, 3 - r],
                    },
                )
                .unwrap();
                states.push(z);
            }
        } else {
            states.push(v);
        }
        for s in states {
            match target {
                "Dethrone" => assert_eq!(s.player(A).life, 17),
                "Untap" => assert!(!s.obj(id).tapped),
                "Morph" => assert_eq!(
                    s.battlefield
                        .iter()
                        .filter(|&&o| s.obj(o).tapped && s.obj(o).card.name == p.name)
                        .count(),
                    2
                ),
                "Lumber" => {
                    assert!(s.obj(id).tapped);
                    assert_eq!(s.player(A).graveyard.len(), 1);
                }
                _ => unreachable!(),
            }
            outputs.insert(s.player(A).pool.counts());
        }
    }
    let want = match target {
        "Lumber" => vec![
            [0, 0, 0, 3, 0, 0],
            [0, 0, 0, 2, 1, 0],
            [0, 0, 0, 1, 2, 0],
            [0, 0, 0, 0, 3, 0],
        ],
        "Dethrone" => vec![[0, 0, 0, 1, 0, 0]],
        _ => (0..5)
            .map(|i| {
                let mut a = [0; 6];
                a[i] = 1;
                a
            })
            .collect(),
    };
    assert_eq!(outputs, want.into_iter().collect(), "{}", p.name);
}
