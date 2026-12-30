use super::*;

pub(super) fn scene(
    db: &mut CardDb,
    own: &[&str],
    enemy: &[&str],
    hand: &[&str],
    opp: &[&str],
    yard: &[&str],
) -> Game {
    let mut board = own.to_vec();
    for land in ["Plains", "Island", "Mountain", "Swamp", "Forest"] {
        board.extend([land; 4]);
    }
    scenario::build(
        db,
        &serde_json::from_value(json!({"name":"rochester",
        "players":[{"battlefield":board,"hand":hand,"graveyard":yard,"library":vec!["Forest";40]},
            {"battlefield":enemy,"hand":opp,"library":vec!["Island";40]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap()
}

pub(super) fn cast(g: &mut Game, target: Target) {
    g.submit(A, Action::cast(g.player(A).hand[0], vec![target]))
        .unwrap();
    resolve(g);
}

fn activate_at(g: &mut Game, id: ObjectId, i: usize, targets: &[Target]) {
    let mut act = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{index,..} if *index==i))
        .unwrap();
    if let Action::Activate { choices, .. } = &mut act {
        if !targets.is_empty() || i == 2 {
            choices.targets = vec![targets.to_vec()];
        }
    }
    g.submit(A, act).unwrap();
    resolve(g);
}

fn pick(g: &mut Game) {
    for _ in 0..6 {
        if !matches!(g.pending(), Decision::PickCards { .. }) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
}

pub(super) fn attack(g: &mut Game, id: ObjectId) {
    advance(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let n = p.name;
    let case = p.chain.unwrap().target;
    match case {
        "ShellLock" => {
            let mut g = scene(db, &[], &["Window Blue Tapper"], &[n, KILL], &[], &[]);
            let host = find(&g, "Window Blue Tapper", B);
            let active = |g: &Game| {
                g.legal_actions_of_card(B, host)
                    .iter()
                    .any(|a| matches!(a, Action::Activate { .. }))
            };
            cast(&mut g, Target::Object(host));
            let mut locked = g.clone();
            locked.submit(A, Action::Pass).unwrap();
            assert!(!active(&locked));
            let aura = find(&g, n, A);
            cast(&mut g, Target::Object(aura));
            g.submit(A, Action::Pass).unwrap();
            assert!(active(&g));
        }
        "ArcticBoost" | "ServantSwitch" => {
            let mut g = scene(db, &[n], &[], &[], &[], &[]);
            let id = find(&g, n, A);
            let base = stats(&g, id);
            if case == "ArcticBoost" {
                assert_eq!(base, [3, 2, 0]);
                activate_at(&mut g, id, 0, &[]);
                assert!(format!("{:?}", g.card_view(id).keywords).contains("Lifelink"));
                attack(&mut g, id);
                advance(&mut g, |g| g.step == Step::EndCombat);
                assert_eq!((g.player(A).life, g.player(B).life), (23, 17));
            } else {
                activate_at(&mut g, id, 0, &[]);
                assert_eq!(stats(&g, id), [4, 3, 0]);
                for _ in 0..2 {
                    activate_at(&mut g, id, 1, &[]);
                }
                assert_eq!(stats(&g, id), [2, 5, 0]);
            }
            advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            assert_eq!(stats(&g, id), base);
            assert!(!format!("{:?}", g.card_view(id).keywords).contains("Lifelink"));
        }
        "ShelterAll" => {
            let aimed = p.script.contains("ValidTgts$ Creature");
            for who in [A, B] {
                let mut g = scene(db, &[BEAR], &[BEAR], &[n, "Shock", "Shock"], &[], &[]);
                let id = find(&g, BEAR, who);
                play(&mut g, A, aimed.then_some(id));
                resolve(&mut g);
                cast(&mut g, Target::Object(id));
                assert_eq!(
                    g.obj(id).damage,
                    if aimed || who == A || n == "Forfend" {
                        0
                    } else {
                        2
                    }
                );
                cast(&mut g, Target::Player(who));
                assert_eq!(
                    g.player(who).life,
                    if who == A && matches!(n, "Endure" | "Safe Passage") {
                        20
                    } else {
                        18
                    }
                );
            }
        }
        "AirStomp" => {
            let mut g = scene(db, &[BEAR], &["Pair Victim", BEAR], &[n], &[], &[]);
            play(&mut g, A, None);
            resolve(&mut g);
            if n == "Seismic Elemental" {
                resolve(&mut g);
            }
            let ground = find(&g, BEAR, B);
            let air = find(&g, "Pair Victim", B);
            assert!(g.cant_block(ground) && g.cant_block(find(&g, BEAR, A)) && !g.cant_block(air));
            let attacker = find(&g, BEAR, A);
            attack(&mut g, attacker);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            for defender in [ground, air] {
                assert_eq!(
                    g.clone()
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(defender, attacker)]
                            }
                        )
                        .is_ok(),
                    defender == air
                );
            }
            advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            assert!(!g.cant_block(ground));
        }
        "Bottle" => {
            for remove in [false, true] {
                let mut g = scene(db, &[n], &[], &[], &[KILL], &[BEAR, TAP]);
                let id = find(&g, n, A);
                let act = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                g.submit(A, act).unwrap();
                assert!(g.obj(id).tapped);
                if remove {
                    g.submit(A, Action::Pass).unwrap();
                    play(&mut g, B, Some(id));
                    resolve(&mut g);
                }
                resolve(&mut g);
                assert_eq!(g.player(A).life, 25);
                assert_eq!(g.player(A).library.len(), 43);
                assert!(g.player(A).graveyard.is_empty() && !g.battlefield.contains(&id));
                assert_eq!(g.player(B).graveyard.len(), usize::from(remove));
            }
        }
        "SpyReveal" | "ThiefDraw" => {
            for blocked in [true, false] {
                let mut g = scene(db, &[n], &[BEAR], &[], &[TAP, GAIN], &[]);
                let id = find(&g, n, A);
                attack(&mut g, id);
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                let blocks = if blocked {
                    vec![(find(&g, BEAR, B), id)]
                } else {
                    vec![]
                };
                g.submit(B, Action::DeclareBlockers { blocks }).unwrap();
                advance(&mut g, |g| !g.stack.is_empty() || g.step == Step::EndCombat);
                assert_eq!(g.stack.len(), usize::from(!blocked));
                if !blocked {
                    resolve(&mut g);
                }
                assert_eq!(
                    g.player(A).hand.len(),
                    usize::from(!blocked && case == "ThiefDraw")
                );
                assert_eq!(g.player(B).hand.len(), 2);
            }
        }
        "OrderTop" => {
            let shuffle = matches!(n, "Ponder" | "Omen");
            for yes in [false, true] {
                if yes && !shuffle {
                    continue;
                }
                let mut g = scene(db, &[], &[], &[n], &[], &[]);
                if n == "Halimar Depths" {
                    let a = g
                        .legal_actions_of_card(A, g.player(A).hand[0])
                        .into_iter()
                        .find(|a| matches!(a, Action::PlayLand { .. }))
                        .unwrap();
                    g.submit(A, a).unwrap();
                } else {
                    play(&mut g, A, None);
                    if p.script.contains("Types:Creature") {
                        resolve(&mut g);
                    }
                }
                resolve(&mut g);
                let Decision::Arrange {
                    mut cards, player, ..
                } = g.pending()
                else {
                    panic!("{:?}", g.pending())
                };
                assert_eq!(player, A);
                let amount = match n {
                    "Index" => 5,
                    "Sage Owl" | "Sage of Epityr" | "Spire Owl" | "Sage Aven" => 4,
                    _ => 3,
                };
                assert_eq!(cards.len(), amount);
                assert!(cards.iter().copied().eq(g
                    .player(A)
                    .library
                    .iter()
                    .rev()
                    .take(amount)
                    .copied()));
                cards.reverse();
                g.submit(
                    A,
                    Action::Arrange {
                        piles: vec![cards.clone()],
                    },
                )
                .unwrap();
                if shuffle {
                    g.submit(
                        A,
                        Action::PickOptions {
                            picks: vec![usize::from(!yes)],
                        },
                    )
                    .unwrap();
                    assert_eq!(g.player(A).hand.len(), 1);
                    if !yes {
                        assert_eq!(g.obj(g.player(A).hand[0]).moved_from, Some(cards[0]));
                    }
                }
                if !yes {
                    assert!(g
                        .player(A)
                        .library
                        .iter()
                        .rev()
                        .take(amount - usize::from(shuffle))
                        .copied()
                        .eq(cards.into_iter().skip(usize::from(shuffle))));
                }
            }
        }
        "EdictSingle" | "EdictEach" => {
            let mut g = scene(
                db,
                &["Module Dual", "Module Dual"],
                &[BEAR, "Module Dual", "Pair Victim", RELIC, RITE, "Island"],
                &[n],
                &[],
                &[],
            );
            if n == "Celestial Flare" {
                advance(&mut g, |g| {
                    g.turn == 5 && matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let victim = find(&g, BEAR, B);
                g.submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(victim, Target::Player(A))],
                    },
                )
                .unwrap();
                g.submit(B, Action::Pass).unwrap();
            }
            if case == "EdictSingle" {
                assert_eq!(
                    g.check_action(
                        A,
                        &Action::cast(g.player(A).hand[0], vec![Target::Player(A)])
                    )
                    .is_ok(),
                    !matches!(n, "Cruel Edict" | "Run Afoul")
                );
                cast(&mut g, Target::Player(B));
            } else {
                play(&mut g, A, None);
                resolve(&mut g);
            }
            pick(&mut g);
            let count = if n == "Barter in Blood" { 2 } else { 1 };
            assert_eq!(g.player(B).graveyard.len(), count);
            let both = matches!(
                n,
                "Innocent Blood" | "Barter in Blood" | "Crack the Earth" | "Simplify" | "Tremble"
            );
            assert_eq!(
                g.player(A).graveyard.len(),
                1 + if both { count } else { 0 }
            );
            assert_eq!(
                g.player(B).life,
                if n == "Geth's Verdict" { 19 } else { 20 }
            );
            let victim = g.obj(g.player(B).graveyard[0]).card.name.as_str();
            match n {
                "Celestial Flare" => assert_eq!(victim, BEAR),
                "Run Afoul" | "Clip Wings" => assert_eq!(victim, "Pair Victim"),
                "Tremble" | "Yawning Fissure" => assert_eq!(victim, "Island"),
                "Simplify" => assert!(matches!(victim, "Module Dual" | RITE)),
                "Tribute to the Wild" => assert!(matches!(victim, "Module Dual" | RITE | RELIC)),
                _ => {}
            }
        }
        "JaceMemory" => {
            for targets in [vec![], vec![A], vec![B], vec![A, B]] {
                let mut g = scene(db, &[], &[], &[n], &[], &[]);
                play(&mut g, A, None);
                resolve(&mut g);
                let id = find(&g, n, A);
                let mut mill = g.clone();
                activate_at(&mut mill, id, 1, &[Target::Player(B)]);
                assert_eq!(mill.player(B).graveyard.len(), 10);
                for i in 0..3 {
                    if i > 0 {
                        advance(&mut g, |g| g.turn == 4 + 2 * i && g.step == Step::Main1);
                    }
                    activate_at(&mut g, id, 0, &[Target::Player(B)]);
                    assert_eq!(g.player(B).graveyard.len(), (i + 1) as usize);
                    assert_eq!(g.player(A).hand.len(), (2 * i + 1) as usize);
                    assert!(!g
                        .legal_actions_of_card(A, id)
                        .iter()
                        .any(|a| matches!(a, Action::Activate { .. })));
                }
                advance(&mut g, |g| g.turn == 10 && g.step == Step::Main1);
                let before = [g.player(A).hand.len(), g.player(B).hand.len()];
                activate_at(
                    &mut g,
                    id,
                    2,
                    &targets
                        .iter()
                        .copied()
                        .map(Target::Player)
                        .collect::<Vec<_>>(),
                );
                assert!(!g.battlefield.contains(&id));
                for (i, seat) in [A, B].into_iter().enumerate() {
                    assert_eq!(
                        g.player(seat).hand.len(),
                        before[i] + 20 * usize::from(targets.contains(&seat))
                    );
                }
            }
        }
        "QuickenNext" => {
            let mut g = scene(db, &[], &[], &[n, GAIN, GAIN], &[], &[]);
            advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            g.submit(B, Action::Pass).unwrap();
            let available = |g: &Game| {
                g.check_action(A, &Action::cast(*g.player(A).hand.last().unwrap(), vec![]))
                    .is_ok()
            };
            assert!(!available(&g));
            play(&mut g, A, None);
            resolve(&mut g);
            g.submit(B, Action::Pass).unwrap();
            let mut expire = g.clone();
            advance(&mut expire, |g| g.turn == 6 && g.step == Step::Upkeep);
            assert!(!expire
                .check_action(A, &Action::cast(expire.player(A).hand[0], vec![]))
                .is_ok());
            assert_eq!(g.player(A).hand.len(), 3);
            play(&mut g, A, None);
            resolve(&mut g);
            g.submit(B, Action::Pass).unwrap();
            assert_eq!(g.player(A).life, 23);
            assert!(g
                .check_action(A, &Action::cast(g.player(A).hand[0], vec![]))
                .is_err());
        }
        "SelfStrike" | "ExileBurn" => {
            for lethal in [false, true] {
                let victim = if lethal {
                    "Module Generic"
                } else {
                    "Window White"
                };
                let mut g = scene(db, &[], &[victim], &[n, KILL], &[], &[]);
                let id = find(&g, victim, B);
                cast(&mut g, Target::Object(id));
                assert_eq!(g.battlefield.contains(&id), !lethal);
                if !lethal {
                    let amount = match n {
                        "Bot Bashing Time" => 6,
                        "Feed the Flames" | "Puncturing Blow" | "Reduce to Ashes" => 5,
                        "Lava Coil" => 4,
                        "Magma Spray" | "Scorchmark" => 2,
                        _ => 3,
                    };
                    assert_eq!(g.card_view(id).damage, amount);
                    if case == "ExileBurn" {
                        let mut expired = g.clone();
                        advance(&mut expired, |g| g.turn == 6 && g.step == Step::Main1);
                        cast(&mut expired, Target::Object(id));
                        assert_eq!(expired.player(B).graveyard.len(), 1);
                    }
                    cast(&mut g, Target::Object(id));
                }
                assert_eq!(
                    g.player(B).graveyard.len(),
                    usize::from(case == "SelfStrike")
                );
                assert!(!g.battlefield.contains(&id));
            }
        }
        "ReanimateOwn" => {
            let mut g = scene(db, &[], &[], &[n], &[], &[BEAR, TAP]);
            let id = g.player(A).graveyard[0];
            assert!(g
                .check_action(
                    A,
                    &Action::cast(
                        g.player(A).hand[0],
                        vec![Target::Object(g.player(A).graveyard[1])]
                    )
                )
                .is_err());
            cast(&mut g, Target::Object(id));
            assert_eq!(g.obj(find(&g, BEAR, A)).moved_from, Some(id));
            assert_eq!(
                g.player(A).life,
                if n == "Emerge from the Cocoon" {
                    23
                } else {
                    20
                }
            );
        }
        "DrawDiscardOwn" | "HandLoss" | "PaidDraw" => {
            let mut g = scene(
                db,
                &[],
                &[],
                &[n, GAIN, TAP, BEAR],
                &[BEAR, GAIN, TAP, KILL],
                &[],
            );
            if case == "PaidDraw" || n == "Wistful Thinking" {
                cast(&mut g, Target::Player(B));
            } else {
                play(&mut g, A, None);
                resolve(&mut g);
            }
            pick(&mut g);
            let (draw_a, draw_b, discard_a, discard_b) = match n {
                "Wistful Thinking" => (0, 2, 0, 4),
                "Careful Study" => (2, 0, 2, 0),
                "Catalog" => (2, 0, 1, 0),
                "Thoughtflare" => (4, 0, 2, 0),
                "Unnerve" => (0, 0, 0, 2),
                "Delirium Skeins" => (0, 0, 3, 3),
                "Harrowing Journey" => (0, 3, 0, 0),
                _ if case == "PaidDraw" => (0, 2, 0, 0),
                _ => (3, 0, 1, 0),
            };
            for (seat, draw, discard) in [(A, draw_a, discard_a), (B, draw_b, discard_b)] {
                assert_eq!(g.player(seat).library.len(), 40 - draw);
                assert_eq!(
                    g.player(seat).graveyard.len(),
                    discard + usize::from(seat == A)
                );
                assert_eq!(
                    g.player(seat).hand.len(),
                    4 + draw - discard - usize::from(seat == A)
                );
            }
            assert_eq!(
                g.player(B).life,
                20 - if case == "PaidDraw" { draw_b as i32 } else { 0 }
            );
        }
        "RallyUntap" => {
            let mut g = scene(db, &[BEAR], &[BEAR], &[n], &[], &[]);
            let own = find(&g, BEAR, A);
            let other = find(&g, BEAR, B);
            for id in [own, other] {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            }
            play(&mut g, A, None);
            resolve(&mut g);
            assert!(!g.obj(own).tapped && g.obj(other).tapped);
            assert_eq!(stats(&g, other), [0, 9, 0]);
            assert_eq!(
                stats(&g, own),
                match n {
                    "Rally to Battle" => [1, 12, 0],
                    "War Flare" => [2, 10, 0],
                    _ => [1, 10, 0],
                }
            );
            advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            assert_eq!(stats(&g, own), [0, 9, 0]);
        }
        _ => panic!("unknown Rochester window {case}"),
    }
}
