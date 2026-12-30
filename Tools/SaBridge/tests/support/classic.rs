use super::rochester::{attack, cast, scene};
use super::*;
const W: &str = "Window White";
const S: &str = "Window Fighter";
const R: &str = "Limited Goblin";
const BIG: &str = "Limited Large";
fn step(g: &mut Game, t: u32) {
    advance(g, |g| g.turn == t && g.step == Step::Main1);
}
fn field(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&x| g.obj(x).card.name == n)
        .count()
}
fn act(g: &mut Game, id: ObjectId, i: usize, target: Option<Target>) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index,choices,..} if *index==i && choices.targets.iter().flatten().copied().eq(target))).unwrap_or_else(||panic!("missing activation {i} {target:?} {:?}",g.legal_actions_of_card(A,id)));
    g.submit(A, a).unwrap();
    resolve(g);
}
fn first(g: &mut Game) {
    play(g, A, None);
    resolve(g);
}
fn choose(g: &mut Game, i: usize) {
    g.submit(A, Action::PickOptions { picks: vec![i] }).unwrap();
}
fn cards(g: &mut Game, ids: Vec<ObjectId>) {
    g.submit(A, Action::PickCards { cards: ids }).unwrap();
}
fn through(g: &mut Game) {
    advance(g, |g| !g.stack.is_empty());
    resolve(g);
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let n = p.name;
    let k = p.chain.unwrap().target;
    match k {
        "Falcon" => {
            for (ally, allowed) in [(W, false), (S, true), ("White Knight", true)] {
                let g = scene(db, &[n, ally], &[], &[], &[], &[]);
                assert_eq!(g.attack_candidates().contains(&find(&g, n, A)), allowed);
            }
        }
        "DeathMana" | "Execute" | "Fury" => {
            let mut g = scene(db, &[W], &[R, W], &[n], &[], &[]);
            let victim = find(&g, R, B);
            let other = find(&g, W, B);
            cast(
                &mut g,
                if k == "Fury" {
                    Target::Player(B)
                } else {
                    Target::Object(victim)
                },
            );
            if k == "Fury" {
                assert_eq!(g.player(B).life, 16);
                assert_eq!(g.obj(other).damage, 1);
                assert_eq!(g.obj(victim).damage, 1);
            } else {
                assert!(!g.battlefield.contains(&victim));
            }
            if k == "DeathMana" {
                assert_eq!(g.player(A).pool.counts(), [0, 0, 3, 0, 0, 0]);
            }
            if k == "Execute" {
                assert_eq!(stats(&g, other)[0], 1);
                step(&mut g, 5);
                assert_eq!(stats(&g, other)[0], 3);
            }
            assert_eq!(g.obj(find(&g, W, A)).damage, 0);
        }
        "Haven" => {
            let mut g = scene(db, &["Forest"], &[], &[n], &[], &[]);
            let id = find(&g, "Forest", A);
            cast(&mut g, Target::Object(id));
            resolve(&mut g);
            assert_eq!(g.player(A).life, 22);
            step(&mut g, 6);
            let a = g
                .legal_mana_actions(A, &|x| x == id)
                .into_iter()
                .find(|a| matches!(a, Action::ActivateMana { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            choose(&mut g, 0);
            assert_eq!(g.player(A).pool.counts(), [1, 0, 0, 0, 1, 0]);
        }
        "HalfMill" => {
            for count in [40, 41] {
                let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":vec!["Island";5],"hand":[n],"library":["Island"]},{"library":vec!["Island";count]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                cast(&mut g, Target::Player(B));
                assert_eq!(g.player(B).graveyard.len(), 20);
                assert_eq!(g.player(B).library.len(), count - 20);
            }
        }
        "Specter" => {
            let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":[n],"library":["Island"]},{"library":[R,"Island",R],"hand":[R,R,"Forest",W],"graveyard":[R,W]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let id = find(&g, n, A);
            attack(&mut g, id);
            through(&mut g);
            let Decision::PickCards {
                player: A, options, ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), 3);
            let c = g.player(B).hand[0];
            cards(&mut g, vec![c]);
            let Decision::PickCards {
                player: A,
                options,
                min: 4,
                max: 4,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert!(options.iter().all(|&x| g.obj(x).card.name == R));
            cards(&mut g, options);
            assert_eq!(
                (
                    g.player(B).hand.len(),
                    g.player(B).library.len(),
                    g.player(B).graveyard.len()
                ),
                (2, 1, 1)
            );
        }
        "Slag" => {
            let mut g = scene(db, &[W, "Bonesplitter"], &[], &[n], &[], &[]);
            let id = find(&g, W, A);
            let equip = find(&g, "Bonesplitter", A);
            act(&mut g, equip, 0, Some(Target::Object(id)));
            cast(&mut g, Target::Object(id));
            assert_eq!(g.obj(id).damage, 5);
            assert!(!g.battlefield.contains(&equip));
        }
        "Reckon" => {
            let mut g = scene(db, &[R, BIG], &[n], &[], &[], &[]);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![
                        (find(&g, R, A), Target::Player(B)),
                        (find(&g, BIG, A), Target::Player(B)),
                    ],
                },
            )
            .unwrap();
            advance(&mut g, |g| !g.stack.is_empty());
            assert_eq!(g.stack.len(), 2);
            resolve(&mut g);
            resolve(&mut g);
            assert_eq!(g.player(A).life, 18);
        }
        "Gnaw" => {
            let mut g = scene(db, &[n, R], &[], &[], &[], &[]);
            let id = find(&g, n, A);
            act(&mut g, id, 0, Some(Target::Player(B)));
            assert_eq!(
                (
                    g.player(A).life,
                    g.player(B).life,
                    g.player(A).graveyard.len()
                ),
                (21, 19, 1)
            );
        }
        "RingBlack" | "RingWhite" => {
            let black = k == "RingBlack";
            let mut g = scene(
                db,
                &[n, if black { "Window Black" } else { W }],
                &[],
                &[KILL],
                &[],
                &[],
            );
            let (id, host) = (g.battlefield[0], g.battlefield[1]);
            act(&mut g, id, usize::from(black), Some(Target::Object(host)));
            step(&mut g, 5);
            through(&mut g);
            assert_eq!(stats(&g, host), [4, 10, 1]);
            step(&mut g, 6);
            if black {
                act(&mut g, id, 0, None);
                cast(&mut g, Target::Object(host));
                assert!(g.battlefield.contains(&host) && g.obj(host).tapped);
            } else {
                attack(&mut g, host);
                assert!(!g.obj(host).tapped);
            }
        }
        "VoidStalker" => {
            let mut g = scene(db, &[n], &[BIG], &[], &[], &[]);
            let a = find(&g, n, A);
            let b = find(&g, BIG, B);
            act(&mut g, a, 0, Some(Target::Object(b)));
            assert_eq!(
                (g.player(A).library.len(), g.player(B).library.len()),
                (41, 41)
            );
        }
        "Captain" | "Krenko" | "Birth" | "InvokeAngel" => {
            let mut g = scene(db, &[R, W], &[], &[n], &[], &[]);
            first(&mut g);
            let (count, power) = match k {
                "Captain" => {
                    resolve(&mut g);
                    (3, 2)
                }
                "Krenko" => {
                    step(&mut g, 6);
                    let id = find(&g, n, A);
                    act(&mut g, id, 0, None);
                    (2, 1)
                }
                "Birth" => {
                    choose(&mut g, 0);
                    assert_eq!(g.player(A).hand.len() + g.player(A).graveyard.len(), 1);
                    (2, 1)
                }
                _ => {
                    let c = find(&g, W, A);
                    cards(&mut g, vec![c]);
                    assert!(g.obj(c).tapped && !g.obj(find(&g, R, A)).tapped);
                    (1, 4)
                }
            };
            let ids: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).token)
                .collect();
            assert_eq!(ids.len(), count);
            for id in ids {
                assert_eq!(stats(&g, id)[0], power);
                if k == "InvokeAngel" {
                    assert!(format!("{:?}", g.card_view(id).keywords).contains("Flying"));
                }
            }
        }

        "FlyerCost" => {
            for has in [false, true] {
                let flyer = [n];
                let mut g = scene(
                    db,
                    if has { &flyer[..] } else { &[] },
                    &[],
                    &["Wind Drake"],
                    &[],
                    &[],
                );
                first(&mut g);
                assert_eq!(
                    g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
                    if has { 2 } else { 3 }
                );
            }
        }
        "Bless" => {
            let mut g = scene(db, &[R], &[], &[n], &[], &[]);
            let host = find(&g, R, A);
            cast(&mut g, Target::Object(host));
            let id = find(&g, n, A);
            act(&mut g, id, 0, None);
            assert_eq!(stats(&g, host), [3, 3, 0]);
            step(&mut g, 5);
            assert_eq!(stats(&g, host), [2, 2, 0]);
        }
        "Primadox" => {
            let mut g = scene(db, &[n, R], &[], &[], &[], &[]);
            step(&mut g, 5);
            through(&mut g);
            let id = find(&g, R, A);
            cards(&mut g, vec![id]);
            assert_eq!(g.obj(g.player(A).hand[0]).card.name, R);
        }
        "Benediction" => {
            let mut g = scene(db, &[n, R], &[W], &[], &[], &[]);
            let id = find(&g, R, A);
            let enemy = find(&g, W, B);
            attack(&mut g, id);
            for _ in 0..8 {
                match g.pending() {
                    Decision::Priority { .. } if !g.stack.is_empty() => resolve(&mut g),
                    Decision::PickOptions {
                        options, max: 1, ..
                    } if options.len() == 2 => choose(&mut g, 0),
                    Decision::PickTargets { .. } => {
                        g.submit(
                            A,
                            Action::PickTargets {
                                targets: vec![Target::Object(enemy)],
                            },
                        )
                        .unwrap();
                    }
                    Decision::Priority { .. } => break,
                    _ => {
                        let (a, b) = scenario::default_answer(&g).unwrap();
                        g.submit(a, b).unwrap();
                    }
                }
            }
            assert_eq!(stats(&g, id)[0], 3);
            assert!(g.obj(enemy).tapped);
        }
        "ManaSliver" => {
            let mut g = scene(db, &[n, GIANT, W], &[], &[], &[], &[]);
            for card in [n, GIANT, W] {
                let id = find(&g, card, A);
                let acts = g.legal_mana_actions(A, &|x| x == id);
                if card == W {
                    assert!(acts.is_empty());
                    continue;
                }
                assert_eq!(acts.len(), 5);
                g.submit(A, acts[0].clone()).unwrap();
                assert!(g.obj(id).tapped);
            }
            assert_eq!(g.player(A).pool.counts().iter().sum::<u32>(), 2);
        }
        "Sleep" => {
            let mut g = scene(db, &[R], &[BIG, W], &[n], &[], &[]);
            cast(&mut g, Target::Player(B));
            let enemy = find(&g, W, B);
            assert!(
                g.obj(enemy).tapped
                    && g.obj(find(&g, BIG, B)).tapped
                    && !g.obj(find(&g, R, A)).tapped
            );
            step(&mut g, 5);
            assert!(g.obj(enemy).tapped);
            step(&mut g, 7);
            assert!(!g.obj(enemy).tapped);
        }
        "Giant" => {
            let mut g = scene(db, &[], &[R, W], &[n], &[], &[]);
            first(&mut g);
            resolve(&mut g);
            for i in 0..2 {
                let mut t = g.clone();
                choose(&mut t, i);
                assert_eq!(field(&t, R), i);
                assert_eq!(field(&t, W), 1);
            }
        }
        "Clone" => {
            let mut g = scene(db, &[], &[BIG], &[n], &[], &[]);
            first(&mut g);
            let mut decline = g.clone();
            choose(&mut decline, 1);
            assert_eq!(decline.player(A).graveyard.len(), 1);
            choose(&mut g, 0);
            let id = find(&g, BIG, B);
            cards(&mut g, vec![id]);
            assert!(g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).controller == A && stats(&g, x) == [4, 4, 0]));
        }
        "Wall" | "Seraph" => {
            let mut g = scene(db, &[BIG], &[n], &[], &[], &[]);
            let id = find(&g, BIG, A);
            let guard = find(&g, n, B);
            attack(&mut g, id);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(guard, id)],
                },
            )
            .unwrap();
            if k == "Wall" {
                resolve(&mut g);
                step(&mut g, 6);
                assert!(g.obj(id).tapped);
                step(&mut g, 8);
                assert!(!g.obj(id).tapped);
            } else {
                advance(&mut g, |g| g.step == Step::EndCombat);
                assert_eq!(g.obj(guard).damage, 0);
                assert!(g.battlefield.contains(&guard));
                assert_eq!(g.obj(id).damage, 3);
            }
        }
        "GhoulBack" => {
            let mut g = scene(db, &[], &[], &["Swamp"], &[], &[n]);
            let id = g.player(A).hand[0];
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            for i in 0..2 {
                let mut t = g.clone();
                choose(&mut t, i);
                assert_eq!(t.player(A).graveyard.len(), i);
                assert_eq!(t.player(A).hand.len(), 1 - i);
            }
        }
        "Boar" => {
            let mut g = scene(db, &[], &[], &[n], &[], &[]);
            first(&mut g);
            let id = find(&g, n, A);
            assert!(!g.attack_candidates().contains(&id));
            act(&mut g, id, 0, None);
            assert!(g.attack_candidates().contains(&id));
            assert_eq!(stats(&g, id), [3, 3, 0]);
        }
        "Fight" => {
            let mut g = scene(db, &[BIG], &[R], &[n], &[], &[]);
            let id = find(&g, BIG, A);
            let x = find(&g, R, B);
            let a=g.legal_actions_of_card(A,g.player(A).hand[0]).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.targets==[vec![Target::Object(id)],vec![Target::Object(x)]])).unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            assert_eq!(g.obj(id).damage, 2);
            assert_eq!(field(&g, R), 0);
        }
        "Apostle" => {
            let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":[n,n,n,n,n,n,"Swamp"],"library":["Island","Havoc Demon"]},{"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let id = find(&g, n, A);
            act(&mut g, id, 0, None);
            assert_eq!(g.player(A).graveyard.len(), 6);
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), 1);
            cards(&mut g, options);
            assert_eq!(field(&g, "Havoc Demon"), 1);
        }
        "Hauler" => {
            let mut g = scene(db, &[n], &[], &[], &[], &[R]);
            let id = find(&g, n, A);
            let target = g.player(A).graveyard[0];
            act(&mut g, id, 0, Some(Target::Object(target)));
            assert_eq!(g.obj(g.player(A).hand[0]).card.name, R);
            assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, n);
        }
        "Maulhorn" => {
            for ally in [W, "Advocate of the Beast"] {
                let mut g = scene(db, &[n, ally], &[], &[], &[], &[]);
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                assert_eq!(
                    g.submit(A, Action::DeclareAttackers { attackers: vec![] })
                        .is_ok(),
                    ally != W
                );
            }
        }
        "WildGuess" | "Fortify" => {
            let g = scene(db, &[R], &[W], &[n, BIG], &[], &[]);
            let acts = g.legal_actions_of_card(A, g.player(A).hand[0]);
            assert_eq!(acts.len(), if k == "WildGuess" { 1 } else { 2 });
            let mut results = vec![];
            for a in acts {
                let mut t = g.clone();
                t.submit(A, a).unwrap();
                resolve(&mut t);
                if k == "WildGuess" {
                    assert_eq!(t.player(A).hand.len(), 2);
                    assert_eq!(t.player(A).graveyard.len(), 2);
                    assert_eq!(t.player(A).library.len(), 38);
                } else {
                    results.push(stats(&t, find(&t, R, A)));
                    assert_eq!(stats(&t, find(&t, W, B)), [3, 9, 0]);
                    step(&mut t, 5);
                    assert_eq!(stats(&t, find(&t, R, A)), [2, 2, 0]);
                }
            }
            if k == "Fortify" {
                results.sort();
                assert_eq!(results, [[2, 4, 0], [4, 2, 0]]);
            }
        }
        "Clay" => {
            let mut g = scene(db, &[], &[], &[n], &[], &[]);
            first(&mut g);
            for (i, (pt, key)) in [
                ([3, 3, 0], ""),
                ([2, 2, 0], "Flying"),
                ([1, 6, 0], "Defender"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut t = g.clone();
                choose(&mut t, i);
                let id = find(&t, n, A);
                assert_eq!(stats(&t, id), pt);
                assert!(format!("{:?}", t.card_view(id).keywords).contains(key));
            }
        }

        "Odric" => {
            for count in [3, 4] {
                let mut g = scene(db, &[n, R, BIG, W], &[BEAR], &[], &[], &[]);
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let attackers = g.battlefield[..count]
                    .iter()
                    .map(|&id| (id, Target::Player(B)))
                    .collect();
                g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
                if count == 4 {
                    resolve(&mut g);
                }
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                let guard = find(&g, BEAR, B);
                let id = find(&g, n, A);
                g.submit(
                    if count == 4 { A } else { B },
                    Action::DeclareBlockers {
                        blocks: vec![(guard, id)],
                    },
                )
                .unwrap();
            }
        }
        "Garruk" => {
            let mut library = vec!["Forest"; 24];
            library[0] = W;
            library.push(R);
            let mut ult=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":vec!["Forest";6],"hand":[n,BIG],"library":library},{"library":vec!["Island";10]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            first(&mut ult);
            let id = find(&ult, n, A);
            for t in [6, 8, 10] {
                act(&mut ult, id, 0, None);
                step(&mut ult, t);
            }
            act(&mut ult, id, 2, None);
            assert_eq!(ult.mem.command.len(), 1);
            let emblem = ult.mem.command[0];
            assert_eq!(
                ult.obj(emblem).card.name,
                "Emblem — Garruk, Caller of Beasts"
            );
            play(&mut ult, A, None);
            assert_eq!(ult.stack.len(), 2);
            resolve(&mut ult);
            assert!(
                matches!(
                    ult.pending(),
                    Decision::PickOptions {
                        purpose: mtg_engine::decision::Purpose::Optional,
                        ..
                    }
                ),
                "{:?}",
                ult.pending()
            );
            choose(&mut ult, 0);
            let Decision::PickCards { options, .. } = ult.pending() else {
                panic!()
            };
            cards(&mut ult, vec![options[0]]);
            assert_eq!(field(&ult, R), 1);
            let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":vec!["Forest";6],"hand":[n,BIG,W],"library":[R,"Forest",R,W,"Forest"]},{"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            first(&mut g);
            let id = find(&g, n, A);
            let mut plus = g.clone();
            act(&mut plus, id, 0, None);
            for _ in 0..6 {
                if matches!(plus.pending(), Decision::Priority { .. }) {
                    break;
                }
                let (who, a) = scenario::default_answer(&plus).unwrap();
                plus.submit(who, a).unwrap();
            }
            assert_eq!(plus.player(A).hand.len(), 5);
            assert_eq!(plus.player(A).library.len(), 2);
            act(&mut g, id, 1, None);
            choose(&mut g, 0);
            let c = g.player(A).hand[0];
            cards(&mut g, vec![c]);
            assert_eq!(field(&g, BIG), 1);
        }
        "Witch" => {
            let mut g = scene(db, &[n], &["Island"], &[], &["Opt"], &[]);
            g.submit(A, Action::Pass).unwrap();
            play(&mut g, B, None);
            assert_eq!(g.stack.len(), 2);
            resolve(&mut g);
            assert_eq!(stats(&g, find(&g, n, A)), [4, 4, 1]);
        }
        "Clock" => {
            let mut g = scene(db, &[n, RELIC, RIDER], &[], &[], &[], &[]);
            let id = find(&g, n, A);
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            let mut a = a;
            let Action::Activate {
                ref mut choices, ..
            } = a
            else {
                unreachable!()
            };
            choices.targets = vec![vec![Target::Object(id)]];
            choices.cost_picks = vec![vec![id, find(&g, RELIC, A)]];
            g.submit(A, a).unwrap();
            assert!(g.obj(id).tapped);
            resolve(&mut g);
            assert!(!g.obj(id).tapped && g.obj(find(&g, RELIC, A)).tapped);
        }
        "Court" => {
            for i in 0..2 {
                let mut g = scene(db, &[n, R], &[W], &[], &[], &[]);
                let id = find(&g, n, A);
                let guard = find(&g, W, B);
                let x = find(&g, R, A);
                act(
                    &mut g,
                    id,
                    i,
                    Some(Target::Object(if i == 0 { x } else { guard })),
                );
                if i == 0 {
                    advance(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareAttackers { .. })
                    });
                    assert!(g
                        .submit(A, Action::DeclareAttackers { attackers: vec![] })
                        .is_err());
                } else {
                    attack(&mut g, x);
                    advance(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareBlockers { .. })
                    });
                    assert!(g
                        .submit(B, Action::DeclareBlockers { blocks: vec![] })
                        .is_err());
                }
            }
        }
        "Shade" | "Wishes" => {
            let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[{"battlefield":vec!["Swamp";10],"hand":[n],"library":[R,"Swamp","Forest"]},{"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            first(&mut g);
            let id = find(&g, n, A);
            if k == "Shade" {
                resolve(&mut g);
                choose(&mut g, 0);
            } else {
                act(&mut g, id, 0, None);
                assert_eq!(g.obj(id).counters.values().copied().sum::<i32>(), 2);
            }
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), if k == "Shade" { 1 } else { 3 });
            let c = g
                .player(A)
                .library
                .iter()
                .copied()
                .find(|&c| g.obj(c).card.name == "Swamp")
                .unwrap();
            cards(&mut g, vec![c]);
            assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Swamp");
            if k == "Shade" {
                act(&mut g, id, 0, None);
                assert_eq!(stats(&g, id)[0], 2);
            }
        }
        "Raider" => {
            let mut g = scene(db, &[n], &[], &[R], &[], &[]);
            let id = find(&g, n, A);
            attack(&mut g, id);
            through(&mut g);
            choose(&mut g, 0);
            if matches!(g.pending(), Decision::PickCards { .. }) {
                let c = g.player(A).hand[0];
                cards(&mut g, vec![c]);
            }
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(g.player(A).library.len(), 39);
        }
        "Wurm" => {
            let mut g = scene(db, &[], &[], &[GAIN, n], &[], &[]);
            first(&mut g);
            first(&mut g);
            assert_eq!(stats(&g, find(&g, n, A)), [5, 5, 3]);
        }
        "StaffRed" | "StaffGreen" | "StaffWhite" | "StaffBlue" => {
            let (land, matching) = match k {
                "StaffBlue" => ("Island", "Fugitive Wizard"),
                "StaffGreen" => ("Forest", "Llanowar Elves"),
                "StaffWhite" => ("Plains", "Eager Cadet"),
                _ => ("Mountain", R),
            };
            let mut g = scene(db, &[n], &[], &[land, matching, "Memnite"], &[], &[]);
            let a = g
                .legal_actions_of_card(A, g.player(A).hand[0])
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            first(&mut g);
            resolve(&mut g);
            first(&mut g);
            assert_eq!(g.player(A).life, 22);
        }
        "PreventSource" => {
            let mut g = scene(db, &[R], &[BIG], &[n], &[], &[]);
            let x = find(&g, R, A);
            let guard = find(&g, BIG, B);
            first(&mut g);
            cards(&mut g, vec![guard]);
            attack(&mut g, x);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(guard, x)],
                },
            )
            .unwrap();
            advance(&mut g, |g| g.step == Step::EndCombat);
            assert!(g.battlefield.contains(&x));
            assert_eq!(g.obj(guard).damage, 2);
        }
        "Newt" => {
            let mut g = scene(db, &[n], &[W], &[KILL], &[], &[]);
            let id = find(&g, n, A);
            let victim = find(&g, W, B);
            cast(&mut g, Target::Object(id));
            resolve(&mut g);
            assert_eq!(stats(&g, victim), [2, 8, 0]);
            step(&mut g, 5);
            assert_eq!(stats(&g, victim), [3, 9, 0]);
        }

        _ => panic!("missing {k}"),
    }
}
