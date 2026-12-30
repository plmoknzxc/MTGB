//! Scope and boundary checks for continuous rules and combat restrictions.
use super::*;
fn verify(g: &Game, id: ObjectId, expected: &[usize]) {
    let player = g.obj(id).controller;
    let mut f = g.clone();
    until(
        &mut f,
        |s| matches!(s.pending(),Decision::Priority{player:p}if p==player),
    );
    let root = practice::menu(&f, &Selection::default(), false).unwrap();
    let answer = &root
        .choices
        .iter()
        .find(|x| x.key == format!("card:{}", id.0 + 1))
        .unwrap()
        .answer;
    let mut offered = Vec::new();
    match answer {
        Answer::Submit(a) => offered.push(a.clone()),
        Answer::PermanentMenu(Some(x)) if *x == id => {
            let dialog = practice::menu(
                &f,
                &Selection {
                    permanent: Some(id),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
            for item in dialog.choices {
                if let Answer::Submit(a) = item.answer {
                    if let Action::ActivateMana { index, .. } = &a {
                        if g.obj(id).card.name == "Mana Confluence" {
                            assert_eq!(item.label.contains("生命"), *index >= 2, "{}", item.label)
                        }
                        if g.obj(id).card.name == "Eldrazi Temple" && *index == 0 {
                            assert!(
                                item.label.contains("{B}") || item.label.contains("{G}"),
                                "{}",
                                item.label
                            )
                        }
                    }
                    offered.push(a);
                }
            }
        }
        _ => panic!("missing land menu"),
    }
    let mut produced = Vec::new();
    for a in f.legal_mana_actions(player, &|x| x == id) {
        assert!(offered.contains(&a), "{} {a:?}", g.obj(id).card.name);
        let mut h = f.clone();
        let pays_life = g.obj(id).card.name == "Mana Confluence"
            && matches!(a,Action::ActivateMana{index,..} if index>=2);
        submit(&mut h, a);
        assert_eq!(
            h.player(player).life,
            f.player(player).life - i32::from(pays_life)
        );
        let unit = h
            .player(player)
            .pool
            .units()
            .iter()
            .find(|m| m.source == Some(id))
            .unwrap();
        produced.push(unit.color);
    }
    produced.sort();
    produced.dedup();
    assert_eq!(produced, expected, "{}", g.obj(id).card.name)
}
pub(super) fn check(r: &Value) {
    let n = name(r);
    let i = idx(r);
    let mut db = practice::catalog_db(&[
        "Name:Rules Probe Rhino\nManaCost:2\nTypes:Creature Rhino\nPT:2/2",
        "Name:Rules Probe Siege\nManaCost:1\nTypes:Battle Siege\nDefense:5",
        "Name:Rules Probe Legend\nManaCost:1\nTypes:Legendary Creature Knight\nPT:2/2",
    ]);
    let mut game = |ours: &[&str], theirs: &[&str]| build(&mut db, "Forest", ours, theirs);
    let fly = "Wind Drake";
    match i {
        0 | 34 => {
            let g = game(&[n], &[fly, FOE]);
            let id = find(&g, n);
            let air = find(&g, fly);
            let ground = find(&g, FOE);
            if i == 0 {
                assert!(g.can_block(id, air));
                assert!(!g.can_block(id, ground))
            } else {
                assert!(!g.can_block(air, id));
                assert!(g.can_block(ground, id));
                assert!(g.can_block(id, air))
            }
        }
        3 | 33 => {
            let ally = if i == 3 { "Rules Probe Rhino" } else { ROCK };
            let g = game(&[n, ally, BEAR], &[ally, FOE]);
            let id = find(&g, n);
            assert_eq!(stats(&g, id), if i == 3 { (5, 4) } else { (3, 2) });
            for &x in &g.battlefield {
                if x == id {
                    continue;
                }
                let same = g.obj(x).card.name == ally;
                let applies = same && g.obj(x).controller == A;
                assert_eq!(kw(&g, x, Keyword::Menace), applies);
                if i == 33 && same {
                    assert_eq!(stats(&g, x), (1 + i32::from(applies), 1));
                }
            }
        }
        21 => {
            for opposing in [fly, FOE] {
                let mut g = game(&[n, fly, BEAR], &[opposing]);
                let id = find(&g, n);
                let target = Target::Player(B);
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                let a = Action::DeclareAttackers {
                    attackers: vec![(id, target)],
                };
                assert_eq!(g.can_attack(id, target), opposing == fly);
                assert_eq!(g.submit(A, a).is_ok(), opposing == fly)
            }
        }
        22 => {
            for tapped in [false, true] {
                let mut g = game(&[n, BEAR], &[]);
                let id = find(&g, n);
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = tapped;
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                assert_eq!(
                    g.clone()
                        .submit(A, Action::DeclareAttackers { attackers: vec![] })
                        .is_ok(),
                    tapped
                );
                assert_eq!(
                    g.clone()
                        .submit(
                            A,
                            Action::DeclareAttackers {
                                attackers: vec![(id, Target::Player(B))]
                            }
                        )
                        .is_ok(),
                    !tapped
                );
            }
        }
        48 => {
            for battle in [false, true] {
                let mut g = game(&[n, "Rules Probe Siege"], &[]);
                let id = find(&g, n);
                let siege = find(&g, "Rules Probe Siege");
                std::sync::Arc::make_mut(&mut g.objects[siege.0 as usize])
                    .form
                    .protector = Some(B);
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut g,
                    Action::DeclareAttackers {
                        attackers: vec![(
                            id,
                            if battle {
                                Target::Object(siege)
                            } else {
                                Target::Player(B)
                            },
                        )],
                    },
                );
                assert_eq!(kw(&g, id, Keyword::Indestructible), battle);
                until(&mut g, |s| s.active == B && s.step == Step::Main1);
                assert!(!kw(&g, id, Keyword::Indestructible));
            }
        }
        60 | 66 => {
            let g = game(&[n, "Island", BEAR, "Eldrazi Temple"], &["Plains"]);
            let (category, color) = if i == 60 { ("Swamp", 2) } else { ("Forest", 4) };
            for (card, original, colors) in [
                (n, None, vec![color]),
                ("Island", Some("Island"), vec![1, color]),
                ("Plains", Some("Plains"), vec![0, color]),
            ] {
                let id = find(&g, card);
                let shape = g.characteristics(id);
                assert!(shape.types.has_subtype(category));
                if let Some(t) = original {
                    assert!(shape.types.has_subtype(t))
                }
                verify(&g, id, &colors);
            }
            verify(&g, find(&g, "Eldrazi Temple"), &[color, 5]);
            if i == 66 {
                let both = game(
                    &[
                        n,
                        "Urborg, Tomb of Yawgmoth",
                        "Eldrazi Temple",
                        "Mana Confluence",
                    ],
                    &["Swamp"],
                );
                verify(&both, find(&both, "Eldrazi Temple"), &[2, 4, 5]);
                verify(&both, find(&both, "Mana Confluence"), &[0, 1, 2, 3, 4]);
                verify(&both, find(&both, "Swamp"), &[2, 4]);
            }
            assert!(!g
                .characteristics(find(&g, BEAR))
                .types
                .has_subtype(category));
        }
        63 => {
            let g = game(
                &[n, "Elite Vanguard", "Ageless Guardian", BEAR],
                &[FOE, "Fugitive Wizard"],
            );
            let block = find(&g, FOE);
            for card in [n, "Elite Vanguard", "Ageless Guardian"] {
                assert!(!g.can_block(block, find(&g, card)))
            }
            assert!(g.can_block(block, find(&g, BEAR)));
            assert!(g.can_block(find(&g, BEAR), find(&g, "Fugitive Wizard")));
        }
        69 => {
            for own in [false, true] {
                for size in [1, 2, 3] {
                    let s=serde_json::from_value(json!({"name":n,"players":[{"hand":vec!["Forest";size],"battlefield":[n,BEAR,ROCK],"library":["Island"]},{"hand":["Forest","Island","Plains"],"battlefield":[BEAR,ROCK],"library":["Forest"]}],"start":{"turn":3,"active":usize::from(!own),"phase":"main1"}})).unwrap();
                    let mut g = mtg_engine::scenario::build(&mut db, &s).unwrap();
                    let (p, o) = if own { (A, B) } else { (B, A) };
                    let x = *g
                        .battlefield
                        .iter()
                        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == BEAR)
                        .unwrap();
                    until(&mut g, |s| {
                        matches!(s.pending(), Decision::DeclareAttackers { .. })
                    });
                    assert_eq!(g.player(A).hand.len(), size);
                    assert_eq!(
                        g.submit(
                            p,
                            Action::DeclareAttackers {
                                attackers: vec![(x, Target::Player(o))]
                            }
                        )
                        .is_ok(),
                        size >= 2,
                        "{own} {size}"
                    );
                }
            }
        }
        73 => {
            let mut g = game(&[n, BEAR], &[FOE]);
            let id = g.add_commander(A, db.get("Rules Probe Legend").unwrap());
            let enemy = find(&g, FOE);
            g.seat.commanders.push((B, enemy));
            spend(&mut g, 0, 1);
            submit(&mut g, Action::cast(id, vec![]));
            settle(&mut g);
            let leader = find(&g, "Rules Probe Legend");
            assert!(g.is_commander(leader));
            assert!(g.is_commander(enemy));
            assert_eq!(stats(&g, leader), (4, 4));
            assert!(kw(&g, leader, Keyword::Indestructible));
            assert_eq!(stats(&g, enemy), (4, 4));
            assert!(!kw(&g, enemy, Keyword::Indestructible));
            let ally = find(&g, BEAR);
            assert_eq!(stats(&g, ally), (2, 2));
            assert!(!kw(&g, ally, Keyword::Indestructible));
        }
        _ => unreachable!(),
    }
}
