use super::rochester::{attack, cast, scene};
use super::*;
const BLUE: &str = "Window Blue Tapper";
const WHITE: &str = "Window White";
const BEAST: &str = "Limited Large";
fn tick(g: &mut Game, turn: u32) {
    advance(g, |g| g.turn == turn && g.step == Step::Main1);
}
fn equip(g: &mut Game, id: ObjectId, host: ObjectId) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Object(host)]))).unwrap();
    g.submit(A, a).unwrap();
    resolve(g);
    assert_eq!(g.obj(id).attached_to, Some(host));
}
fn select(g: &mut Game, id: ObjectId) {
    if matches!(g.pending(), Decision::PickTargets { .. }) {
        g.submit(
            A,
            Action::PickTargets {
                targets: vec![Target::Object(id)],
            },
        )
        .unwrap();
    }
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let n = p.name;
    let k = p.chain.unwrap().target;
    match k {
        "SmallBlock" => {
            let g = scene(db, &[n], &["Limited Goblin", WHITE], &[], &[], &[]);
            let id = find(&g, n, A);
            assert!(!g.can_block(id, find(&g, "Limited Goblin", B)));
            assert!(g.can_block(id, find(&g, WHITE, B)));
        }
        "StealCounter" => {
            let mut g = scene(db, &[], &[WHITE], &[n], &[], &[]);
            let id = find(&g, WHITE, B);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            cast(&mut g, Target::Object(id));
            assert_eq!(find(&g, WHITE, A), id);
            assert!(!g.obj(id).tapped);
            assert_eq!(stats(&g, id), [4, 10, 1]);
            attack(&mut g, id);
            tick(&mut g, 5);
            assert_eq!(find(&g, WHITE, B), id);
            assert_eq!(stats(&g, id)[2], 1);
        }
        "RingBlue" | "EquipCurse" => {
            let ring = if k == "RingBlue" { n } else { "Bonesplitter" };
            let curse = [n];
            let mut g = scene(
                db,
                &[ring, BLUE, WHITE],
                &[],
                if k == "EquipCurse" { &curse[..] } else { &[] },
                &[],
                &[],
            );
            let id = find(&g, ring, A);
            let host = find(&g, BLUE, A);
            equip(&mut g, id, host);
            if k == "RingBlue" {
                let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().count()==0)).unwrap();
                g.submit(A, a).unwrap();
                resolve(&mut g);
                assert!(format!("{:?}", g.card_view(host).keywords).contains("Hexproof"));
                advance(&mut g, |g| !g.stack.is_empty());
                assert_eq!(g.turn, 6);
                resolve(&mut g);
                assert_eq!(stats(&g, host), [2, 2, 1]);
                tick(&mut g, 6);
                let other = find(&g, WHITE, A);
                equip(&mut g, id, other);
                tick(&mut g, 8);
                assert_eq!(stats(&g, other)[2], 0);
            } else {
                cast(&mut g, Target::Object(id));
                advance(&mut g, |g| !g.stack.is_empty());
                assert_eq!(g.turn, 6);
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
                assert!(g.battlefield.contains(&id));
            }
        }
        "SplitThree" | "TripleTap" => {
            for count in 0..=3 {
                let mut g = scene(db, &[WHITE], &[BEAR, WHITE], &[n], &[], &[]);
                let ids = [find(&g, WHITE, A), find(&g, BEAR, B), find(&g, WHITE, B)];
                let spell = g.player(A).hand[0];
                let mut a = Action::cast(
                    spell,
                    ids[..count].iter().copied().map(Target::Object).collect(),
                );
                if let Action::Cast{choices,..}=&mut a {
                    if count==0 {choices.targets=vec![vec![]];}
                }
                if k == "SplitThree" && count == 0 {
                    assert!(g.check_action(A, &a).is_err());
                    continue;
                }
                g.submit(A, a).unwrap();
                if let Decision::Allocate { suggested, .. } = g.pending() {
                    assert_eq!(suggested.iter().sum::<i32>(), 3);
                    g.submit(
                        A,
                        Action::Allocate {
                            amounts: match count {
                                1 => vec![3],
                                2 => vec![1, 2],
                                _ => vec![1, 1, 1],
                            },
                        },
                    )
                    .unwrap();
                }
                resolve(&mut g);
                for (i, id) in ids.into_iter().enumerate() {
                    if k == "TripleTap" {
                        assert_eq!(g.obj(id).tapped, i < count)
                    } else {
                        assert_eq!(
                            g.obj(id).damage,
                            if i >= count {
                                0
                            } else if i + 1 == count {
                                4 - count as i32
                            } else {
                                1
                            }
                        );
                    }
                }
            }
        }
        "AttackTap" | "EndBeast" => {
            let mut g = scene(db, &[n, BEAST, WHITE], &[BEAST, WHITE], &[], &[], &[]);
            let id = find(&g, n, A);
            let end = k == "EndBeast";
            if !end {
                attack(&mut g, id);
            }
            advance(&mut g, |g| {
                !g.stack.is_empty() || matches!(g.pending(), Decision::PickTargets { .. })
            });
            let target = find(&g, BEAST, if end { A } else { B });
            select(&mut g, target);
            resolve(&mut g);
            if end {
                assert_eq!(g.step, Step::End);
                assert_eq!(stats(&g, target), [5, 5, 1]);
            } else {
                assert!(g.obj(target).tapped);
                assert!(!g.obj(find(&g, WHITE, B)).tapped);
            }
        }
        "TapAura" => {
            let mut g = scene(db, &[], &[WHITE], &[n, KILL], &[], &[]);
            let id = find(&g, WHITE, B);
            cast(&mut g, Target::Object(id));
            assert!(!g.obj(id).tapped);
            resolve(&mut g);
            tick(&mut g, 5);
            assert!(g.obj(id).tapped);
            tick(&mut g, 6);
            let aura = find(&g, n, A);
            cast(&mut g, Target::Object(aura));
            tick(&mut g, 7);
            assert!(!g.obj(id).tapped);
        }
        "MultiDryad" => {
            let mut g = scene(
                db,
                &[n],
                &[],
                &["Window Elf", "Module Multi", BLUE],
                &[],
                &[],
            );
            let id = find(&g, n, A);
            for i in 0..3 {
                play(&mut g, A, None);
                if i > 0 {
                    resolve(&mut g);
                }
                assert_eq!(stats(&g, id)[2], i);
                resolve(&mut g);
            }
        }
        "GreenFlash" => {
            let mut g = scene(db, &[], &[], &[n, BEAST, BLUE], &[], &[]);
            tick(&mut g, 5);
            g.submit(B, Action::Pass).unwrap();
            let possible = |g: &Game, i: usize| {
                g.check_action(A, &Action::cast(g.player(A).hand[i], vec![]))
                    .is_ok()
            };
            assert!(!possible(&g, 1));
            play(&mut g, A, None);
            resolve(&mut g);
            g.submit(B, Action::Pass).unwrap();
            assert!(!possible(&g, 1));
            play(&mut g, A, None);
            resolve(&mut g);
            find(&g, BEAST, A);
        }
        "CatAttach" => {
            for take in [false, true] {
                let mut g = scene(db, &[n], &[], &["Holy Strength"], &[], &[]);
                let host = find(&g, n, A);
                cast(&mut g, Target::Object(host));
                resolve(&mut g);
                assert!(matches!(g.pending(), Decision::PickOptions { .. }));
                g.submit(
                    A,
                    Action::PickOptions {
                        picks: vec![usize::from(!take)],
                    },
                )
                .unwrap();
                let cat = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
                assert_eq!(
                    g.obj(find(&g, "Holy Strength", A)).attached_to,
                    Some(if take { cat } else { host })
                );
                assert_eq!(stats(&g, cat), if take { [3, 4, 0] } else { [2, 2, 0] });
            }
        }
        "EnterTapped" => {
            let mut g = scene(db, &[n], &[], &[WHITE], &[BEAR], &[]);
            play(&mut g, A, None);
            resolve(&mut g);
            assert!(!g.obj(find(&g, WHITE, A)).tapped);
            tick(&mut g, 5);
            play(&mut g, B, None);
            resolve(&mut g);
            assert!(g.obj(find(&g, BEAR, B)).tapped);
        }
        "StaffBlack" => {
            let mut g = scene(db, &[n], &[], &["Swamp", "Tenacious Dead", WHITE], &[], &[]);
            let card = g.player(A).hand[0];
            let a = g
                .legal_actions_of_card(A, card)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            assert_eq!(g.player(A).life, 21);
            play(&mut g, A, None);
            resolve(&mut g);
            assert_eq!(g.player(A).life, 22);
            resolve(&mut g);
            play(&mut g, A, None);
            resolve(&mut g);
            assert!(g.stack.is_empty());
            assert_eq!(g.player(A).life, 22);
        }
        "PermanentLife" => {
            let mut g = scene(db, &[n, WHITE], &[], &[KILL], &[], &[]);
            advance(&mut g, |g| !g.stack.is_empty());
            assert_eq!(g.turn, 6);
            let id = find(&g, WHITE, A);
            cast(&mut g, Target::Object(id));
            resolve(&mut g);
            assert_eq!(g.player(A).life, 21);
        }
        "ForestWolf" | "PowerSap" => {
            let mut g = scene(db, &[WHITE], &[BEAST], &[n], &[], &[]);
            play(&mut g, A, None);
            resolve(&mut g);
            let mut count = 0;
            for &id in &g.battlefield {
                if g.obj(id).token {
                    count += 1;
                    assert_eq!(
                        stats(&g, id),
                        if k == "ForestWolf" {
                            [2, 2, 0]
                        } else {
                            [1, 1, 0]
                        }
                    );
                }
            }
            assert_eq!(count, if k == "ForestWolf" { 4 } else { 3 });
        }
        "ForceLarge" | "IslandSlip" => {
            let slip = k == "IslandSlip";
            let who = if slip { n } else { WHITE };
            let mut g = scene(db, &[who], &[BEAR], &[n], &[], &[]);
            let id = find(&g, who, A);
            if slip {
                assert_eq!(stats(&g, id), [3, 3, 0]);
                let a = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                g.submit(A, a).unwrap();
                resolve(&mut g);
            } else {
                cast(&mut g, Target::Object(id));
                assert_eq!(stats(&g, id), [10, 16, 0]);
            }
            attack(&mut g, id);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. }) || g.step == Step::EndCombat
            });
            let guard = find(&g, BEAR, B);
            if slip {
                assert!(!g.can_block(guard, id));
            } else {
                assert!(g
                    .clone()
                    .submit(B, Action::DeclareBlockers { blocks: vec![] })
                    .is_err());
                g.submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(guard, id)],
                    },
                )
                .unwrap();
            }
            tick(&mut g, 5);
            assert!(!slip || g.can_block(guard, id));
            assert_eq!(stats(&g, id)[0], 3);
        }
        "HandExile" => {
            let mut g = scene(db, &[], &[], &[n], &[WHITE, BLUE, BEAST, RELIC], &[]);
            play(&mut g, A, None);
            resolve(&mut g);
            if matches!(g.pending(), Decision::PickTargets { .. }) {
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![Target::Player(B)],
                    },
                )
                .unwrap();
            }
            resolve(&mut g);
            let Decision::PickCards {
                options, player, ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(player, A);
            assert_eq!(options.len(), 2);
            for id in options {
                assert!(matches!(g.obj(id).card.name.as_str(), WHITE | BEAST));
                let mut t = g.clone();
                t.submit(A, Action::PickCards { cards: vec![id] }).unwrap();
                assert_eq!(t.player(B).hand.len(), 3);
                assert!(t.player(B).graveyard.is_empty());
            }
        }
        "SacRegen" => {
            let mut g = scene(db, &[n, BEAR], &[], &[KILL, KILL], &[], &[]);
            let id = find(&g, n, A);
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            assert_eq!(g.player(A).graveyard.len(), 1);
            resolve(&mut g);
            cast(&mut g, Target::Object(id));
            assert!(g.battlefield.contains(&id) && g.obj(id).tapped);
            cast(&mut g, Target::Object(id));
            assert!(!g.battlefield.contains(&id));
        }
        "ColorTeam" => {
            let mut g = scene(db, &[WHITE, BLUE], &[WHITE], &[n, "Shock"], &[], &[]);
            play(&mut g, A, None);
            resolve(&mut g);
            g.submit(A, Action::PickOptions { picks: vec![3] }).unwrap();
            for (card, seat, valid) in [(WHITE, A, false), (WHITE, B, true), (BLUE, A, true)] {
                let id = find(&g, card, seat);
                assert_eq!(
                    g.check_action(
                        A,
                        &Action::cast(g.player(A).hand[0], vec![Target::Object(id)])
                    )
                    .is_ok(),
                    valid
                );
            }
        }
        "DeadReturn" => {
            for pay in [false, true] {
                let mut g = scene(db, &[n], &[], &[KILL], &[], &[]);
                let id = find(&g, n, A);
                cast(&mut g, Target::Object(id));
                resolve(&mut g);
                g.submit(
                    A,
                    Action::PickOptions {
                        picks: vec![usize::from(!pay)],
                    },
                )
                .unwrap();
                assert_eq!(
                    g.battlefield
                        .iter()
                        .any(|&i| g.obj(i).card.name == n && g.obj(i).tapped),
                    pay
                );
            }
        }
        _ => unreachable!(),
    }
}
