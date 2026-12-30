use super::*;
use mtg_engine::decision::Purpose;

fn cast(g: &mut Game, name: &str, target: Option<ObjectId>) {
    submit(g, name, target);
    resolve(g);
}

fn finish(g: &mut Game, expected: usize) {
    if matches!(
        g.pending(),
        Decision::PickOptions {
            purpose: Purpose::TriggerOrder,
            ..
        }
    ) {
        g.submit(
            A,
            Action::PickOptions {
                picks: (0..expected).rev().collect(),
            },
        )
        .unwrap();
    }
    assert_eq!(g.stack.len(), expected);
    for _ in 0..expected {
        assert_eq!(g.stack.last().unwrap().controller, A);
        resolve(g);
    }
}

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let entering = matches!(
        kind,
        "revolt"
            | "gates"
            | "tapped"
            | "lost"
            | "morbid"
            | "twins"
            | "servant"
            | "devotion"
            | "jedit"
            | "enter"
            | "planet"
    );
    for yes in [false, true] {
        let mut field = if entering {
            token_mana::lands(&p.script.lines().nth(1).unwrap()[9..])
        } else {
            vec![p.name]
        };
        let mut grave = vec![];
        let hand = vec![
            "Trial Remove",
            "Trial Remove",
            "Trial Mark",
            "Trial Fall",
            "Trial Recall",
            "Forest",
            "Memnite",
            p.name,
            "Shock",
        ];
        let mut away = vec!["Trial Cleric"];
        let mut amount = if yes { p.chain.unwrap().ops[0].1 } else { 0 };
        match kind {
            "gates" => field.extend(vec!["Boros Guildgate"; 1 + yes as usize]),
            "tapped" | "revolt" | "morbid" | "souls" | "library" | "decayed" => {
                field.push("Trial Blank")
            }
            "twins" => field.extend(["Trial Blank", if yes { "Trial Blank" } else { "Memnite" }]),
            "lost" => field.push("Mountain"),
            "tomb" => grave.extend(if yes {
                ["Trial Blank", "Memnite"]
            } else {
                ["Trial Stone", "Forest"]
            }),
            "enchantment" => field.extend(["Field of Souls", "Trial Stone"]),
            "jedit" => field.push("Forest"),
            "stone" => field.extend(["Mountain", "Forest"]),
            "servant" => {
                if yes {
                    grave.extend([p.name, p.name]);
                    amount = 2
                }
            }
            "devotion" => {
                if yes {
                    field.push("Trial Cleric");
                }
                amount = p.chain.unwrap().ops[0].1 + yes as i32;
            }
            "last" => amount = p.chain.unwrap().ops[0].1 + yes as i32,
            "minotaur" | "cleric" | "human" => {
                field.push("Trial Cleric");
                if yes {
                    amount = if kind == "human" { 2 } else { 3 }
                } else if kind != "human" {
                    amount = 1
                }
            }
            "zubera" => {
                if yes {
                    away.push(p.name);
                }
                amount = if yes { 2 } else { 1 };
            }
            "enter" | "planet" => {
                if !yes {
                    continue;
                }
            }
            _ => {}
        }
        if kind == "library" {
            field.push("Plains");
        }
        if kind == "decayed" {
            field.push("Memnite");
        }
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
          {"hand":hand,"battlefield":field,"graveyard":grave,"library":vec!["Island";16]},
          {"hand":["Forest","Memnite"],"battlefield":away,"library":vec!["Island";16]}],
          "start":{"active":0,"turn":4,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        let first = g.battlefield[0];
        let rival = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).owner == B)
            .unwrap();
        let helper = g.battlefield[1];
        let mut triggers = 1;
        let mut payer = 0;
        if entering {
            match kind {
                "morbid" | "revolt" if yes => {
                    let id = g.battlefield[field.len() - 1];
                    cast(&mut g, "Trial Remove", Some(id))
                }
                "lost" if yes => {
                    let spell = *g
                        .player(A)
                        .hand
                        .iter()
                        .find(|&&x| g.obj(x).card.name == "Shock")
                        .unwrap();
                    g.submit(A, Action::cast(spell, vec![Target::Player(B)]))
                        .unwrap();
                    resolve(&mut g);
                }
                "tapped" if yes => {
                    until(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareAttackers { .. })
                    });
                    let attacker = g.battlefield[field.len() - 1];
                    g.submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(attacker, Target::Player(B))],
                        },
                    )
                    .unwrap();
                    until(&mut g, |s| s.step == Step::Main2);
                }
                "jedit" => payer = 1,
                _ => {}
            }
            cast(&mut g, p.name, None);
            if amount == 0 && !matches!(kind, "servant" | "jedit") {
                triggers = 0
            }
            if yes && matches!(kind, "gates" | "twins" | "devotion") {
                let mut lost = g.clone();
                cast(
                    &mut lost,
                    "Trial Remove",
                    Some(g.battlefield[field.len() - 1]),
                );
                finish(&mut lost, 1);
                check_count(
                    &mut lost,
                    p,
                    if kind == "devotion" { amount - 1 } else { 0 },
                );
            }
        } else {
            match kind {
                "tomb" => cast(&mut g, "Trial Recall", None),
                "souls" | "library" => {
                    let opp = kind == "library";
                    if opp {
                        payer = 1
                    }
                    cast(
                        &mut g,
                        "Trial Remove",
                        Some(if yes || opp {
                            if opp {
                                rival
                            } else {
                                helper
                            }
                        } else {
                            rival
                        }),
                    );
                }
                "enchantment" => {
                    let id = if yes { helper } else { g.battlefield[2] };
                    cast(&mut g, "Trial Remove", Some(id))
                }
                "minotaur" | "cleric" | "human" | "zubera" => {
                    if yes {
                        cast(&mut g, "Trial Fall", None);
                        triggers = if kind == "zubera" { 2 } else { amount as usize };
                    } else {
                        cast(
                            &mut g,
                            "Trial Remove",
                            Some(if kind == "zubera" { first } else { rival }),
                        );
                    }
                }
                "decayed" => {
                    if yes {
                        cast(&mut g, "Trial Fall", None)
                    } else {
                        cast(&mut g, "Trial Remove", Some(helper));
                        finish(&mut g, 1);
                        cast(&mut g, "Trial Remove", Some(rival));
                        amount = 1;
                        triggers = 0;
                    }
                }
                "chamber" | "land" | "seed" | "stone" => {
                    let seat = if !yes && kind != "stone" { B } else { A };
                    if seat == B {
                        until(&mut g, |s| s.active == B && s.step == Step::Main1);
                        if kind != "land" {
                            amount = 1
                        }
                    }
                    if kind == "chamber" {
                        g.submit(
                            seat,
                            Action::cast(
                                *g.player(seat)
                                    .hand
                                    .iter()
                                    .find(|&&id| g.obj(id).card.name == "Memnite")
                                    .unwrap(),
                                vec![],
                            ),
                        )
                        .unwrap();
                        resolve(&mut g);
                    } else {
                        let id = *g
                            .player(seat)
                            .hand
                            .iter()
                            .find(|&&id| g.obj(id).card.name == "Forest")
                            .unwrap();
                        let act = g
                            .legal_actions_of_card(seat, id)
                            .into_iter()
                            .find(|a| matches!(a, Action::PlayLand { .. }))
                            .unwrap();
                        g.submit(seat, act).unwrap();
                        if kind == "stone" {
                            payer = 3
                        }
                    }
                    if seat == B && kind != "land" {
                        finish(&mut g, 1);
                        let ids = tokens(&g);
                        assert_eq!(ids.len(), 1);
                        assert_eq!((g.obj(ids[0]).owner, g.obj(ids[0]).controller), (B, B));
                        continue;
                    }
                }
                "death" | "fungus" | "scion" if !yes => {
                    cast(&mut g, "Trial Remove", Some(rival));
                }
                "death" | "fungus" | "scion" | "combat" | "last" | "modified" | "power" => {
                    if yes && matches!(kind, "last" | "modified" | "power") {
                        cast(&mut g, "Trial Mark", Some(first));
                    }
                    if yes && kind == "combat" {
                        until(&mut g, |s| s.step == Step::BeginCombat);
                    }
                    cast(&mut g, "Trial Remove", Some(first));
                }
                _ => panic!("{kind}"),
            }
            if amount == 0 && payer == 0 {
                triggers = 0
            }
        }
        let tapped = |s: &Game| s.battlefield.iter().filter(|&&x| s.obj(x).tapped).count();
        let before = tapped(&g);
        if kind == "zubera" && yes {
            assert_eq!(g.stack.len(), 2);
            assert_eq!(g.stack.last().unwrap().controller, B);
            resolve(&mut g);
            resolve(&mut g);
            for who in [A, B] {
                assert_eq!(
                    tokens(&g)
                        .iter()
                        .filter(|&&id| g.obj(id).owner == who)
                        .count(),
                    2
                );
            }
            continue;
        }
        finish(&mut g, triggers);
        if payer > 0 {
            assert!(matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::PayCost,
                    ..
                }
            ));
            g.submit(
                A,
                Action::PickOptions {
                    picks: vec![usize::from(!yes)],
                },
            )
            .unwrap();
            assert_eq!(tapped(&g) - before, if yes { payer } else { 0 });
        }
        assert!(g.stack.is_empty(), "{}", p.name);
        if kind == "planet" {
            let made = tokens(&g);
            assert_eq!(made.len(), 1);
            let id = made[0];
            assert!(g.obj(id).tapped && g.obj(id).card.types.has(CardType::Land));
            assert!(g.legal_mana_actions(A, &|x| x == id).is_empty());
            until(&mut g, |s| s.active == B && s.step == Step::Main1);
            until(&mut g, |s| s.active == A && s.step == Step::Main1);
            assert_eq!(g.legal_mana_actions(A, &|x| x == id).len(), 5);
            continue;
        }
        check_count(&mut g, p, amount);
        if yes && matches!(kind, "fungus" | "decayed") {
            until(&mut g, |s| s.active == B && s.step == Step::Main1);
            let id = *g
                .player(B)
                .hand
                .iter()
                .find(|&&x| g.obj(x).card.name == "Memnite")
                .unwrap();
            g.submit(B, Action::cast(id, vec![])).unwrap();
            resolve(&mut g);
            until(&mut g, |s| s.active == A && s.step == Step::Main1);
            cast(&mut g, "Memnite", None);
            until(&mut g, |s| {
                s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let attacker = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).controller == B && g.obj(x).card.name == "Memnite")
                .unwrap();
            g.submit(
                B,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(A))],
                },
            )
            .unwrap();
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            let guard = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).controller == A && g.obj(x).card.name == "Memnite")
                .unwrap();
            assert!(g.can_block(guard, attacker));
            for id in tokens(&g) {
                assert!(!g.can_block(id, attacker));
                assert!(g
                    .clone()
                    .submit(
                        A,
                        Action::DeclareBlockers {
                            blocks: vec![(id, attacker)]
                        }
                    )
                    .is_err());
            }
        }
        if kind == "stone" && yes {
            until(&mut g, |g| !g.stack.is_empty() || g.active == B);
            assert_eq!(g.active, A);
            finish(&mut g, 1);
            assert!(tokens(&g).is_empty());
        }
    }
}
