use super::*;
fn alt(g: &Game, id: ObjectId) -> Option<Action> {
    g.legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()))
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let t = p.chain.unwrap().target;
    match t {
        "Specialize" => specialize::verify(p),
        "Fogey" => fogey::verify(p),
        "Companion" | "NamedPartner" => partners109::verify(p),
        "MiracleSquad" | "Ripple" | "Powder" | "Splice" | "DeckZero" | "SearchCast" | "Behold" | "EitherWard" => mixed108::verify(p),
        "DiscardWard" | "Evidence" => ward106::verify(db, p),
        "Squad" | "GraveSquad" => squad106::verify(db, p),
        "Eternalize" => ferocious107::verify(db, p),
        "LandEscape" | "CascadeEscape" => escape107::verify(db, p),
        "ExtraMana" => {
            let mut field = vec![p.name];
            field.extend(vec!["Forest"; 15]);
            let mut local = CardDb::from_texts([
                p.script,
                "Name:Small\nManaCost:1\nTypes:Creature Human\nPT:1/1",
                "Name:Forest\nTypes:Basic Land Forest",
                "Name:Island\nTypes:Basic Land Island",
            ]);
            for forest in [false, true] {
                let g = scenario::build(
                    &mut local,
                    &serde_json::from_value(json!({"name":p.name,
                 "players":[{"battlefield":field,"hand":["Small"],"library":["Forest","Forest"]},
                 {"battlefield":["Small",if forest{"Forest"}else{"Island"}],"library":["Forest"]}],
                 "start":{"turn":4,"active":0,"phase":"main1"}}))
                    .unwrap(),
                )
                .unwrap();
                let mut combat = g.clone();
                let id = find(&combat, p.name, A);
                let enemy = find(&combat, "Small", B);
                events99::attack(&mut combat, id);
                assert_eq!(combat.can_block(enemy, id), !forest);
                if !forest {
                    advance(&mut combat, |f| {
                        matches!(f.pending(), Decision::DeclareBlockers { .. })
                    });
                    combat
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(enemy, id)],
                            },
                        )
                        .unwrap();
                }
                let card = g.player(A).hand[0];
                let actions = g.legal_actions_of_card(A, card);
                let mut paid = std::collections::BTreeSet::new();
                for action in actions {
                    let Action::Cast { choices, .. } = &action else {
                        continue;
                    };
                    let n = choices.announced[0] as i32;
                    let mut f = g.clone();
                    f.submit(A, action).unwrap();
                    resolve(&mut f);
                    assert_eq!(stats(&f, find(&f, "Small", A)), [1 + n, 1 + n, n]);
                    assert_eq!(
                        f.battlefield.iter().filter(|&&o| f.obj(o).tapped).count(),
                        1 + n as usize
                    );
                    paid.insert(n);
                }
                assert_eq!(paid, (0..=14).collect());
            }
        }
        "Soulshift" => {
            upkeep100::compare_quality(p);
            super::batch85::verify(db, p);
        }
        "Dredge" => {
            for len in [2, 3, 5] {
                let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"hand":[CANTRIP],"graveyard":[p.name],"library":vec!["Forest";len]},{"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                let id = g.player(A).graveyard[0];
                play(&mut g, A, None);
                resolve(&mut g);
                if len >= 3 {
                    assert!(matches!(
                        g.pending(),
                        Decision::PickCards {
                            purpose: mtg_engine::decision::Purpose::Dredge,
                            ..
                        }
                    ));
                    let mut d = g.clone();
                    d.submit(A, Action::PickCards { cards: vec![id] }).unwrap();
                    assert_eq!(d.obj(d.player(A).hand[0]).card.name, p.name);
                    assert_eq!(d.player(A).library.len(), len - 3);
                    g.submit(A, Action::PickCards { cards: vec![] }).unwrap();
                }
                assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Forest");
                assert_eq!(g.player(A).library.len(), len - 1);
            }
        }
        "Assign" | "Redirect" => {
            let red = t == "Redirect";
            let atk = if red { p.name } else { GIANT };
            let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":[atk],"library":["Forest"]},{"battlefield":if red{vec![BEAR,RIDER]}else{vec![p.name,BEAR,RIDER]},"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let id = find(&g, atk, A);
            let (x, y) = (find(&g, BEAR, B), find(&g, RIDER, B));
            events99::attack(&mut g, id);
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: if red { vec![] } else { vec![(x, id), (y, id)] },
                },
            )
            .unwrap();
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::Allocate { .. }) || s.step == Step::Main2
            });
            let Decision::Allocate { player, spec, .. } = g.pending() else {
                panic!("no allocation")
            };
            assert_eq!(player, if red { A } else { B });
            let action = |a, b| Action::Allocate {
                amounts: spec
                    .targets
                    .iter()
                    .map(|&u| {
                        if u == Target::Object(x) {
                            a
                        } else if u == Target::Object(y) {
                            b
                        } else {
                            0
                        }
                    })
                    .collect(),
            };
            if red {
                assert!(g.clone().submit(A, action(2, 2)).is_err());
            }
            let (a, b) = if red { (4, 0) } else { (2, 3) };
            assert!(g
                .clone()
                .submit(if red { B } else { A }, action(a, b))
                .is_err());
            g.submit(player, action(a, b)).unwrap();
            advance(&mut g, |s| s.step == Step::Main2);
            assert_eq!(
                (g.obj(x).damage, g.obj(y).damage, g.player(B).life),
                (a, b, 20)
            );
        }
        "WebSlinging" | "Freerunning" => {
            let web = t == "WebSlinging";
            let field = vec!["Plains", "Forest", "Forest", "Swamp", GIANT, "Memnite"];
            let mut g = events99::fixture99(db, p, field, vec![p.name], vec!["Forest"; 12]);
            let card = g.player(A).hand[0];
            assert!(alt(&g, card).is_none());
            let id = find(&g, GIANT, A);
            let small = find(&g, "Memnite", A);
            if !web {
                let mut neg = g.clone();
                events99::attack(&mut neg, small);
                advance(&mut neg, |s| s.step == Step::Main2);
                assert!(alt(&neg, card).is_none());
            }
            events99::attack(&mut g, id);
            advance(&mut g, |s| s.step == Step::Main2);
            let a = alt(&g, card).expect("missing alt");
            if web {
                assert_eq!(g.cost_pick_pool(A, &a, 0).unwrap().0, vec![id]);
            }
            g.submit(A, a).unwrap();
            resolve(&mut g);
            find(&g, p.name, A);
            assert_eq!(!g.battlefield.contains(&id), web);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&o| g.obj(o).tapped && !g.is_creature(o))
                    .count(),
                if web { 3 } else { 4 }
            );
        }
        "Mayhem" => {
            let mut g = events99::fixture99(
                db,
                p,
                vec!["Mountain"; 5],
                vec!["Trial Discard", p.name],
                vec!["Forest"; 10],
            );
            play(&mut g, A, None);
            resolve(&mut g);
            let oid = g
                .player(A)
                .graveyard
                .iter()
                .copied()
                .find(|&c| g.obj(c).card.name == p.name)
                .unwrap();
            let a = alt(&g, oid).unwrap();
            let mut later = g.clone();
            advance(&mut later, |s| s.turn == 6 && s.step == Step::Main1);
            assert!(alt(&later, oid).is_none());
            g.submit(A, a).unwrap();
            resolve(&mut g);
            find(&g, p.name, A);
        }
        _ => unreachable!(),
    }
}
