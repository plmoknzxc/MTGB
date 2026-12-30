use super::*;
const B: PlayerId = PlayerId(1);

fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..150 {
        if done(g) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("missed condition at {:?}", g.pending())
}

fn create(
    db: &mut mtg_engine::CardDb,
    p: &Printing,
    mut us: serde_json::Value,
    them: serde_json::Value,
) -> Game {
    let mut field = vec![json!(p.name)];
    if let Some(more) = us["battlefield"].as_array() {
        field.extend(more.iter().cloned())
    }
    us["battlefield"] = json!(field);
    us["library"] = json!(["Forest", "Forest"]);
    let mut them = them;
    them["library"] = json!(["Island", "Island"]);
    let fixture = serde_json::from_value(
        json!({"name":p.name,"players":[us,them],"start":{"turn":4,"active":0,"phase":"main1"}}),
    )
    .unwrap();
    scenario::build(db, &fixture).unwrap_or_else(|e| panic!("{}: {e}", p.name))
}

fn stats(g: &Game, p: &Printing, expected: (i32, i32)) {
    let v = g.card_view(g.battlefield[0]);
    assert_eq!(
        (v.power.unwrap(), v.toughness.unwrap()),
        expected,
        "{}",
        p.name
    );
}

fn blocks(db: &mut mtg_engine::CardDb, p: &Printing) {
    let any = p.name == "Guardian of the Gateless";
    let mut g = create(
        db,
        p,
        json!({"battlefield":["Bonesplitter","Plains","Runeclaw Bear"]}),
        json!({"battlefield":["Runeclaw Bear","Runeclaw Bear","Runeclaw Bear"]}),
    );
    let ids = g.battlefield.clone();
    for equip in [false, true] {
        if equip {
            let a=g.legal_actions_of_card(A,ids[1]).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Object(ids[0])]))).unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
        }
        let mut h = g.clone();
        until(&mut h, |h| {
            h.active == B && matches!(h.pending(), Decision::DeclareAttackers { .. })
        });
        h.submit(
            B,
            Action::DeclareAttackers {
                attackers: ids[4..].iter().map(|&x| (x, Target::Player(A))).collect(),
            },
        )
        .unwrap();
        until(&mut h, |h| {
            matches!(h.pending(), Decision::DeclareBlockers { .. })
        });
        for n in 1..=3 {
            for b in [ids[0], ids[3]] {
                let mut test = h.clone();
                let blocks = ids[4..4 + n].iter().map(|&x| (b, x)).collect();
                let ok = test.submit(A, Action::DeclareBlockers { blocks }).is_ok();
                assert_eq!(
                    ok,
                    n == 1 || b == ids[0] && (any || equip && n == 2),
                    "{} n={n} equip={equip}",
                    p.name
                );
                if ok && any && b == ids[0] {
                    until(&mut test, |t| {
                        t.stack.is_empty() && matches!(t.pending(), Decision::Priority { .. })
                    });
                    stats(
                        &test,
                        p,
                        (3 + n as i32 + 2 * i32::from(equip), 3 + n as i32),
                    );
                }
            }
        }
    }
}

pub(super) fn check(db: &mut mtg_engine::CardDb, p: &Printing) -> bool {
    let make = |db: &mut mtg_engine::CardDb, us| create(db, p, us, json!({}));
    match p.name {
        "Guardian of the Gateless" | "Kemba's Legion" => blocks(db, p),
        "Geralf's Masterpiece" | "Stingerback Terror" => {
            for n in [0, 1, 3, 6] {
                let g = create(
                    db,
                    p,
                    json!({"hand":vec!["Forest";n]}),
                    json!({"hand":["Forest","Forest"]}),
                );
                stats(&g, p, (7 - n as i32, 7 - n as i32));
            }
        }
        "Akiri, Line-Slinger" | "Tempest Djinn" | "Radiant, Archangel" => {
            let (piece, other, base) = match p.name {
                "Tempest Djinn" => ("Island", "Plains", (0, 4)),
                "Akiri, Line-Slinger" => ("Ornithopter", "Island", (0, 3)),
                _ => ("Ornithopter", "Runeclaw Bear", (3, 3)),
            };
            for n in [0, 2] {
                for opp in [false, true] {
                    let mut field = vec![piece; n];
                    field.push(other);
                    let g = create(
                        db,
                        p,
                        json!({"battlefield":field}),
                        json!({"battlefield":vec![piece;usize::from(opp)]}),
                    );
                    let flying = p.name == "Radiant, Archangel";
                    let both = if flying { n as i32 + i32::from(opp) } else { 0 };
                    stats(
                        &g,
                        p,
                        (base.0 + if flying { both } else { n as i32 }, base.1 + both),
                    );
                }
            }
        }
        "Murasa Behemoth" | "Wight of the Reliquary" => {
            let land = p.name == "Murasa Behemoth";
            let (target, other) = if land {
                ("Forest", "Ornithopter")
            } else {
                ("Ornithopter", "Forest")
            };
            for n in [0, 1, 3] {
                let mut yard = vec![target; n];
                yard.push(other);
                let mut g = create(
                    db,
                    p,
                    json!({"battlefield":["Tormod's Crypt"],"graveyard":yard}),
                    json!({"graveyard":[target]}),
                );
                let base = if land { 5 } else { 2 };
                let size = base + if land { 3 * i32::from(n > 0) } else { n as i32 };
                stats(&g, p, (size, size));
                g.submit(
                    A,
                    Action::Activate {
                        source: g.battlefield[1],
                        index: 0,
                        choices: Choices::targets(vec![vec![Target::Player(A)]]),
                    },
                )
                .unwrap();
                resolve(&mut g);
                stats(&g, p, (base, base));
            }
        }
        "Divinity of Pride" => {
            for life in [24, 25, 26] {
                let g = create(db, p, json!({"life":life}), json!({"life":30}));
                stats(&g, p, if life >= 25 { (8, 8) } else { (4, 4) });
            }
        }
        "Snarling Warg" => {
            for race in ["Trial Goblin", "Trial Orc", "Runeclaw Bear"] {
                let g = create(
                    db,
                    p,
                    json!({"battlefield":[race]}),
                    json!({"battlefield":["Trial Goblin"]}),
                );
                stats(
                    &g,
                    p,
                    if race == "Runeclaw Bear" {
                        (3, 4)
                    } else {
                        (4, 4)
                    },
                );
            }
        }
        "Rabid Wombat" => {
            let mut g = make(
                db,
                json!({"battlefield":["Plains","Plains","Plains","Ornithopter"],"hand":["Holy Strength","Holy Strength","Holy Strength"]}),
            );
            stats(&g, p, (0, 1));
            for (i, n) in [(4, 0), (0, 1), (0, 2)] {
                g.submit(
                    A,
                    Action::cast(g.player(A).hand[0], vec![Target::Object(g.battlefield[i])]),
                )
                .unwrap();
                resolve(&mut g);
                stats(&g, p, (3 * n, 1 + 4 * n));
            }
        }
        "High Sentinels of Arashin" => {
            let mut g = create(
                db,
                p,
                json!({"battlefield":["Ornithopter","Runeclaw Bear","Forest","Forest","Forest","Forest","Forest"],"hand":vec!["Battlegrowth";5]}),
                json!({"battlefield":["Runeclaw Bear"]}),
            );
            stats(&g, p, (3, 4));
            for (i, n) in [(8, 0), (1, 1), (1, 1), (2, 2), (0, 3)] {
                g.submit(
                    A,
                    Action::cast(g.player(A).hand[0], vec![Target::Object(g.battlefield[i])]),
                )
                .unwrap();
                resolve(&mut g);
                stats(&g, p, (3 + n, 4 + n));
            }
        }
        "Thunderblust" => {
            let mut g = make(db, json!({"hand":["Trial Minus"]}));
            let trample = |g: &Game| {
                g.card_view(g.battlefield[0])
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Trample)
            };
            assert!(!trample(&g));
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(g.battlefield[0])]),
            )
            .unwrap();
            resolve(&mut g);
            assert!(trample(&g));
            stats(&g, p, (6, 1));
        }
        "Stoic Sphinx" => {
            let mut g = make(db, json!({"hand":["Ornithopter"]}));
            let hex = |g: &Game| {
                g.card_view(g.battlefield[0])
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Hexproof)
            };
            assert!(hex(&g));
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            assert!(!hex(&g));
            resolve(&mut g);
            assert!(!hex(&g));
            until(&mut g, |g| {
                g.active == B && g.step == mtg_engine::Step::Main1
            });
            assert!(hex(&g));
        }
        "Pristine Angel" | "Dragonlord Ojutai" => {
            let mut g = make(db, json!({"hand":["Shock"],"battlefield":["Mountain"]}));
            let id = g.battlefield[0];
            for tapped in [false, true] {
                if tapped {
                    until(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareAttackers { .. })
                    });
                    g.submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(id, Target::Player(B))],
                        },
                    )
                    .unwrap();
                    until(
                        &mut g,
                        |g| matches!(g.pending(),Decision::Priority{player} if player==A),
                    );
                }
                assert_eq!(g.obj(id).tapped, tapped);
                if p.name == "Pristine Angel" {
                    assert_eq!(
                        g.clone()
                            .submit(
                                A,
                                Action::cast(g.player(A).hand[0], vec![Target::Object(id)])
                            )
                            .is_ok(),
                        tapped
                    );
                } else {
                    assert_eq!(
                        g.card_view(id)
                            .keywords
                            .contains(&mtg_engine::card::Keyword::Hexproof),
                        !tapped
                    );
                }
            }
        }
        "Karakyk Guardian" => {
            let mut g = make(db, json!({}));
            let id = g.battlefield[0];
            let hex = |g: &Game| {
                g.card_view(id)
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Hexproof)
            };
            assert!(hex(&g));
            until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            assert!(hex(&g));
            until(&mut g, |g| g.player(B).life < 20);
            assert!(!hex(&g));
            until(&mut g, |g| {
                g.active == B && g.step == mtg_engine::Step::Main1
            });
            assert!(!hex(&g));
        }
        "Crew Captain" => {
            let fixture=serde_json::from_value(json!({"name":p.name,"players":[{"hand":[p.name],"battlefield":["Mountain","Forest","Swamp"]},{"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(db, &fixture).unwrap();
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            resolve(&mut g);
            let id = *g.battlefield.last().unwrap();
            let indestructible = |g: &Game| {
                g.card_view(id)
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Indestructible)
            };
            assert!(indestructible(&g));
            until(&mut g, |g| {
                g.active == B && g.step == mtg_engine::Step::Main1
            });
            assert!(!indestructible(&g));
        }
        _ => return false,
    }
    true
}
