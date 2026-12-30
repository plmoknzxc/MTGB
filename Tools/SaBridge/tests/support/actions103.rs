use super::*;
use mtg_engine::decision::Purpose;
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let target = p.chain.unwrap().target;
    let lib = vec!["Forest"; 12];
    let field = vec![
        "Mountain", "Mountain", "Mountain", "Mountain", "Forest", "Plains", "Swamp", "Island",
        GIANT, BEAR,
    ];
    let mut g = events99::fixture99(db, p, field, vec![p.name], lib.clone());
    let id = g.player(A).hand[0];
    let legal = |g: &Game| g.legal_actions_of_card(A, id);
    let activate = |g: &Game| {
        legal(g)
            .into_iter()
            .filter(|a| matches!(a, Action::Activate { .. }))
            .collect::<Vec<_>>()
    };
    let ally = find(&g, GIANT, A);
    let other = find(&g, BEAR, A);
    match target {
        "Ninjutsu" => {
            assert!(activate(&g).is_empty());
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(ally, Target::Player(B)), (other, Target::Player(B))],
                },
            )
            .unwrap();
            assert!(activate(&g).is_empty());
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            let enemy = find(&g, BEAR, B);
            for block in [true, false] {
                let mut v = g.clone();
                v.submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: if block { vec![(enemy, ally)] } else { vec![] },
                    },
                )
                .unwrap();
                let opts = activate(&v);
                assert!(!opts.is_empty());
                let (pool, amount) = v.cost_pick_pool(A, &opts[0], 0).unwrap();
                assert_eq!(amount, 1);
                assert_eq!(pool.contains(&ally), !block);
                assert!(pool.contains(&other));
                if block {
                    continue;
                }
                let mut action = opts[0].clone();
                if let Action::Activate { choices, .. } = &mut action {
                    choices.cost_picks = vec![vec![ally]];
                }
                v.submit(A, action).unwrap();
                assert!(!v.battlefield.contains(&ally));
                assert!(v.player(A).hand.contains(&id));
                resolve(&mut v);
                let new = find(&v, p.name, A);
                assert!(v.obj(new).tapped);
                let dmg = stats(&v, new)[0]
                    * if p.script.contains("K:Double Strike") {
                        2
                    } else {
                        1
                    };
                advance(&mut v, |s| s.turn == 5);
                assert_eq!(v.player(B).life, 20 - dmg);
                assert_eq!(
                    v.player(A).life,
                    if p.script.contains("K:Lifelink") {
                        20 + dmg
                    } else {
                        20
                    }
                );
            }
        }
        "Reinforce" => {
            let n = if p.script.contains("K:Reinforce:2:") {
                2
            } else {
                1
            };
            for (chosen, other) in [(ally, other), (other, ally)] {
                let mut s = g.clone();
                let a=activate(&s).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(chosen)]])).unwrap();
                s.submit(A, a).unwrap();
                assert!(s.player(A).hand.is_empty());
                assert_eq!(s.player(A).graveyard.len(), 1);
                assert_eq!(stats(&s, chosen)[2], 0);
                resolve(&mut s);
                assert_eq!(stats(&s, chosen)[2], n);
                assert_eq!(stats(&s, other)[2], 0);
            }
        }
        "Ritual" | "Kicker" => {
            let ritual = target == "Ritual";
            let mut short = events99::fixture99(db, p, vec!["Swamp", "Island"], vec![p.name], lib);
            let h = short.player(A).hand[0];
            assert_eq!(short.submit(A, Action::cast(h, vec![])).is_err(), ritual);
            if !ritual {
                resolve(&mut short);
                assert_eq!(stats(&short, find(&short, p.name, A)), [1, 1, 0]);
            }
            let a = legal(&g)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if ritual || choices.kicked))
                .unwrap();
            let (pool, n) = g.cost_pick_pool(A, &a, 0).unwrap();
            assert_eq!(n, 1);
            assert_eq!(pool.len(), 2);
            for take in pool {
                let mut s = g.clone();
                let mut act = a.clone();
                if let Action::Cast { choices, .. } = &mut act {
                    choices.sacrifice.clear();
                    choices.cost_picks = vec![vec![take]];
                }
                s.submit(A, act).unwrap();
                assert!(!s.battlefield.contains(&take));
                assert_eq!(s.player(A).hand.len(), usize::from(!ritual));
                assert_eq!(s.player(A).graveyard.len(), usize::from(ritual));
                resolve(&mut s);
                if ritual {
                    assert_eq!(s.player(A).pool.counts(), [0, 0, 4, 0, 0, 0]);
                } else {
                    assert_eq!(stats(&s, find(&s, p.name, A)), [2, 2, 1]);
                }
            }
        }
        "Restricted" => {
            let mut s = events99::fixture99(
                db,
                p,
                vec!["Mountain"; 4],
                vec![p.name, "Module Cost", "Hill Giant", "Shock"],
                lib,
            );
            play(&mut s, A, None);
            resolve(&mut s);
            assert_eq!(s.player(A).pool.counts(), [0, 0, 0, 7, 0, 0]);
            for (idx, &card) in s.player(A).hand.iter().enumerate() {
                assert_eq!(
                    s.legal_actions_of_card(A, card)
                        .iter()
                        .any(|a| matches!(a, Action::Cast { .. })),
                    idx < 2
                );
            }
        }
        "Transmute" | "Transfigure" | "ArtifactCycle" => {
            let trans = target == "Transfigure";
            let goal = match target {
                "Transfigure" => "Hill Giant",
                "Transmute" => "Module Spirit3",
                _ => "Great Furnace",
            };
            let mut s = events99::fixture99(
                db,
                p,
                vec![
                    "Forest", "Island", "Island", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp",
                    "Swamp", "Plains", "Mountain",
                ],
                vec![p.name],
                vec!["Module Cost", goal, "Memnite", "Island", "Module Spirit5"],
            );
            let mut h = s.player(A).hand[0];
            if trans {
                play(&mut s, A, None);
                resolve(&mut s);
                h = find(&s, p.name, A);
            }
            let a = s
                .legal_actions_of_card(A, h)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap_or_else(|| {
                    panic!(
                        "{} {:?} {:?}",
                        p.name,
                        s.pending(),
                        s.legal_actions_of_card(A, h)
                    )
                });
            s.submit(A, a).unwrap();
            assert_eq!(s.player(A).graveyard.len(), 1);
            resolve(&mut s);
            let Decision::PickCards {
                options,
                purpose: Purpose::Search,
                min: 0,
                max: 1,
                ..
            } = s.pending()
            else {
                panic!("{:?}", s.pending())
            };
            assert_eq!(
                options.len(),
                1,
                "{:?}",
                options
                    .iter()
                    .map(|&i| s.obj(i).card.name.clone())
                    .collect::<Vec<_>>()
            );
            assert_eq!(s.obj(options[0]).card.name, goal);
            for yes in [false, true] {
                let mut branch = s.clone();
                let events = branch
                    .submit(
                        A,
                        Action::PickCards {
                            cards: if yes { options.clone() } else { vec![] },
                        },
                    )
                    .unwrap();
                assert!(events
                    .iter()
                    .any(|e| matches!(e, mtg_engine::Event::Shuffled { player: A })));
                if trans {
                    assert_eq!(
                        branch
                            .battlefield
                            .iter()
                            .any(|&i| branch.obj(i).card.name == goal),
                        yes
                    );
                } else {
                    assert_eq!(branch.player(A).hand.len(), usize::from(yes));
                }
            }
        }
        "Assist" => {
            let mut s=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
         {"hand":[p.name],"battlefield":["Mountain","Forest","Forest","Forest","Forest","Forest","Forest","Forest"]},
         {"battlefield":["Island","Island"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let h = s.player(A).hand[0];
            let a = s
                .legal_actions_of_card(A, h)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.assist==Some(B)))
                .unwrap();
            s.submit(A, a).unwrap();
            assert!(matches!(
                s.pending(),
                Decision::PickNumber {
                    player: B,
                    purpose: Purpose::Assist,
                    min: 0,
                    max: 2,
                    ..
                }
            ));
            for n in [0, 1, 2] {
                let mut t = s.clone();
                t.submit(B, Action::PickNumber { n }).unwrap();
                assert_eq!(
                    t.battlefield
                        .iter()
                        .filter(|&&i| t.obj(i).controller == B && t.obj(i).tapped)
                        .count(),
                    n as usize
                );
                resolve(&mut t);
                find(&t, p.name, A);
            }
        }
        _ => panic!("{target}"),
    }
}
