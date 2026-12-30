fn timing178(db: &mut CardDb, p: &Printing, ev: &str, who: &str, effects: &[&str]) {
    for late in [false, true] {
        let mut board = ["Plains", "Forest", "Mountain", "Island", "Swamp"].repeat(2);
        board.extend(["Runeclaw Bear", "Gigantosaurus"]);
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
        {"battlefield":board,"hand":[p.name],"library":vec!["Forest";12]},
        {"battlefield":["Runeclaw Bear","Memnite"],"library":vec!["Forest";12]}],
        "start":{"turn":5,"active":if late&&ev=="flash"{1}else{0},"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        let host = find(&g, "Runeclaw Bear", A);
        let enemy = find(&g, "Runeclaw Bear", B);
        let src = g.player(A).hand[0];
        if ev == "combatspell" {
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(host, Target::Player(B))],
                },
            )
            .unwrap();
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: if late { vec![(enemy, host)] } else { vec![] },
                },
            )
            .unwrap();
        }
        until(&mut g, |s| {
            matches!(s.pending(), Decision::Priority { player: A })
        });
        let targets = if who == "h" {
            vec![Target::Object(host)]
        } else {
            vec![]
        };
        g.submit(A, Action::cast(src, targets)).unwrap();
        step(&mut g);
        step(&mut g);
        let other = find(&g, "Gigantosaurus", A);
        if ev == "combatspell" {
            assert_eq!(has(&g, host, "FirstStrike"), who == "attack");
            assert_eq!(has(&g, enemy, "FirstStrike"), who == "block" && late);
            assert!(!has(&g, other, "FirstStrike"));
            assert_eq!(state(&g, host).0, 2 + i32::from(effects.contains(&"boost")));
            assert_eq!(state(&g, enemy).0, 2);
            continue;
        }
        let permanent = find(&g, p.name, A);
        if who == "h" {
            assert_eq!(g.obj(permanent).attached_to, Some(host))
        }
        for applied in [true, !late] {
            for &e in effects {
                if let Some(delta) = e.strip_prefix("stat") {
                    let (a, b) = delta.split_once('/').unwrap();
                    let f = i32::from(applied);
                    assert_eq!(
                        state(&g, host),
                        (
                            2 + f * a.parse::<i32>().unwrap(),
                            2 + f * b.parse::<i32>().unwrap(),
                            0
                        )
                    );
                    assert_eq!(state(&g, other).1, 10 + i32::from(who == "s" && applied));
                    assert_eq!(state(&g, enemy).1, 2);
                } else if e == "black" {
                    assert_eq!(
                        format!("{:?}", g.characteristics(host).colors) == "[B]",
                        applied
                    );
                } else {
                    assert_eq!(has(&g, host, e.strip_prefix("give").unwrap()), applied);
                }
            }
            if g.turn == 5 {
                until(&mut g, |s| s.turn == 6 && s.step == Step::Main1);
            }
        }
        assert_eq!(g.battlefield.contains(&permanent), !late);
        assert_eq!(
            g.player(A)
                .graveyard
                .iter()
                .any(|&id| g.obj(id).card.name == p.name),
            late
        );
    }
}

fn blocks178(s: &Game, blocker: ObjectId, allowed: bool) {
    let mut duel = s.clone();
    until(&mut duel, |s| {
        s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let one = find(&duel, "Gigantosaurus", B);
    let two = find(&duel, "Runeclaw Bear", B);
    duel.submit(
        B,
        Action::DeclareAttackers {
            attackers: vec![(one, Target::Player(A)), (two, Target::Player(A))],
        },
    )
    .unwrap();
    until(&mut duel, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    assert_eq!(
        duel.submit(
            A,
            Action::DeclareBlockers {
                blocks: vec![(blocker, one), (blocker, two)]
            }
        )
        .is_ok(),
        allowed
    );
}
// Exercise both routes independently, including insufficient mana, illegal
// targets and the additional discard. Never use the worker as the oracle.
fn variant178(db: &mut CardDb, p: &Printing, ev: &str, who: &str, effects: &[&str]) {
    let recast = matches!(ev, "retrace" | "jump");
    for extra in [false, true] {
        if extra && !recast && ev != "buy" {
            break;
        }
        let grave = extra && recast;
        let mut board = ["Plains", "Swamp", "Mountain", "Island", "Forest"].repeat(4);
        board.push("Gigantosaurus");
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
      {"battlefield":board,"hand":["Forest","Module Instant",if grave{"Plains"}else{p.name}],
       "graveyard":if grave{vec![p.name]}else{vec![]},"library":vec!["Forest";20]},
      {"battlefield":["Gigantosaurus","Ornithopter","Bone Saw","Module Rite"],"hand":["Forest","Swamp"],"library":vec!["Forest";20]}],
      "start":{"active":0,"turn":5,"phase":"main1"}})).unwrap()).unwrap();
        let src = if grave {
            g.player(A).graveyard[0]
        } else {
            g.player(A).hand[2]
        };
        let victim = match who {
            "fly" => find(&g, "Ornithopter", B),
            "ench" => find(&g, "Module Rite", B),
            "artifact" => find(&g, "Bone Saw", B),
            "body" if effects.contains(&"noattack") => find(&g, "Gigantosaurus", A),
            _ => find(&g, "Gigantosaurus", B),
        };
        let aim = match who {
            "b" => Some(Target::Player(B)),
            "s" => None,
            _ => Some(Target::Object(victim)),
        };
        let route = |a: &Action| {
            matches!(a,Action::Cast{choices,..} if match ev{
        "mode0"=>choices.modes==[0],"mode1"=>choices.modes==[1],
        "buy"=>choices.optional_costs.len()==usize::from(extra),_=>true})
        };
        let target = |a: &Action| {
            if let Action::Cast { choices, .. } = a {
                choices.targets.iter().flatten().next().copied()
            } else {
                None
            }
        };
        let mut short = g.clone();
        for id in short.battlefield.clone() {
            std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
        }
        assert!(
            !short.legal_actions_of_card(A, src).iter().any(route),
            "missing mana"
        );
        let actions = g.legal_actions_of_card(A, src);
        if ev.starts_with("mode") {
            let wrong = if ev == "mode0" && who != "fly" {
                find(&g, "Bone Saw", B)
            } else {
                find(&g, "Gigantosaurus", B)
            };
            assert!(!actions
                .iter()
                .filter(|a| route(a))
                .any(|a| target(a) == Some(Target::Object(wrong))));
        }
        let mut act = actions
            .into_iter()
            .find(|a| route(a) && target(a) == aim)
            .expect("cast route");
        if grave {
            let (pool, count) = g.cost_pick_pool(A, &act, 0).expect("discard");
            assert_eq!(count, 1);
            assert_eq!(pool.contains(&g.player(A).hand[1]), ev == "jump");
            assert!(pool.contains(&g.player(A).hand[0]));
            if let Action::Cast { choices, .. } = &mut act {
                choices.discard.clear();
                choices.cost_picks = vec![vec![g.player(A).hand[0]]];
            }
        }
        let before = g.clone();
        g.submit(A, act).unwrap();
        assert_eq!(g.stack.len(), 1);
        if grave {
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, "Forest");
        }
        until(&mut g, |s| {
            s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
        });
        let owner = g.player(A);
        let place = if grave && ev == "jump" {
            &owner.exile
        } else if extra && ev == "buy" {
            &owner.hand
        } else {
            &owner.graveyard
        };
        assert!(
            place.iter().any(|&o| g.obj(o).card.name == p.name),
            "destination"
        );
        for &effect in effects {
            match effect {
                "tap" => assert!(g.obj(victim).tapped),
                "destroy" => assert!(g
                    .player(B)
                    .graveyard
                    .iter()
                    .any(|&id| g.obj(id).card.name == g.obj(victim).card.name)),
                "bounce" => assert!(g
                    .player(B)
                    .hand
                    .iter()
                    .any(|&id| g.obj(id).card.name == "Gigantosaurus")),
                "noattack" => {
                    let mut duel = g.clone();
                    until(&mut duel, |s| {
                        matches!(s.pending(), Decision::DeclareAttackers { .. })
                    });
                    assert!(duel
                        .submit(
                            A,
                            Action::DeclareAttackers {
                                attackers: vec![(victim, Target::Player(B))]
                            }
                        )
                        .is_err());
                }
                "Flying" | "Haste" => assert!(has(&g, victim, effect)),
                "dropB1" => assert_eq!(g.player(B).hand.len(), 1),
                "drawB1" => assert_eq!(g.player(B).hand.len(), 3),
                "life2" => assert_eq!(owner.life, 22),
                e if e.starts_with("loseB") => {
                    assert_eq!(g.player(B).life, 20 - e[5..].parse::<i32>().unwrap())
                }
                e if e.starts_with("draw") => {
                    assert_eq!(owner.hand.len(), 2 + e[4..].parse::<usize>().unwrap())
                }
                e if e.starts_with("p") => {
                    let (power, toughness) = e[1..].split_once('/').unwrap();
                    let (x, y, _) = state(&before, victim);
                    assert_eq!(
                        state(&g, victim),
                        (
                            x + power.parse::<i32>().unwrap(),
                            y + toughness.parse::<i32>().unwrap(),
                            0
                        )
                    );
                }
                e if e.starts_with("tk") => {
                    let (amount, key) = e[2..].split_once('.').unwrap();
                    let spec = p.token.as_ref().unwrap();
                    assert_eq!(spec.key, key);
                    let made: Vec<_> = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| g.obj(id).token)
                        .collect();
                    assert_eq!(made.len(), amount.parse::<usize>().unwrap());
                    for id in made {
                        assert_eq!(g.obj(id).controller, A);
                        assert_eq!(
                            g.obj(id).card.name,
                            spec.script
                                .lines()
                                .next()
                                .unwrap()
                                .strip_prefix("Name:")
                                .unwrap()
                        );
                    }
                }
                e if e.starts_with("dmg") && who == "fly" => {
                    assert!(!g.battlefield.contains(&victim))
                }
                e if e.starts_with("dmg") => {
                    assert_eq!(g.obj(victim).damage, e[3..].parse::<i32>().unwrap())
                }
                _ => panic!("unverified effect {effect}"),
            }
        }
    }
}
