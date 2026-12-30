use super::*;

fn activate(g: &Game, id: ObjectId, target: Option<ObjectId>) -> Vec<Action> {
    g.legal_actions_of_card(A,id).into_iter().filter(|a|
        matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq(target.map(Target::Object)))).collect()
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let n = p.name;
    let k = p.chain.unwrap().target;
    let scene = |db: &mut CardDb,
                 own: Vec<&str>,
                 enemy: Vec<&str>,
                 hand: Vec<&str>,
                 op: Vec<&str>,
                 yard: Vec<&str>| {
        let mut board = own;
        board.extend([
            "Forest", "Forest", "Forest", "Forest", "Island", "Island", "Island", "Swamp", "Swamp",
            "Swamp", "Mountain", "Mountain", "Mountain", "Plains", "Plains", "Plains",
        ]);
        let mut opp = enemy;
        opp.extend(["Island", "Island", "Swamp", "Swamp", "Mountain", "Mountain"]);
        scenario::build(
            db,
            &serde_json::from_value(json!({"name":n,"players":[
        {"battlefield":board,"hand":hand,"graveyard":yard,"library":["Forest","Forest","Forest"]},
        {"battlefield":opp,"hand":op,"library":["Island","Island","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap()
    };
    match k {
        "Islands5" => {
            for five in [false,true] {
                let mut g=scene(db,vec![n],vec![BEAR],vec![],vec![],vec![]);
                let id=find(&g,n,A);
                if !five { let island=find(&g,"Island",A);g.battlefield.retain(|&i|i!=island); }
                advance(&mut g,|g| matches!(g.pending(),Decision::DeclareAttackers{..}));
                assert_eq!(g.submit(A,Action::DeclareAttackers{attackers:vec![(id,Target::Player(B))]}).is_ok(),five);
                if five { assert!(!g.can_block(find(&g,BEAR,B),id)); }
            }
        }
        "TapRuin" => {
            for land in [false,true] {
                let mut g=scene(db,vec![BEAR],vec![],vec![n,TAP],vec![],vec![]);
                let id=find(&g,if land {"Island"}else{BEAR},A);
                play(&mut g,A,Some(id));
                resolve(&mut g);
                let aura=find(&g,n,A);
                if land {
                    let act=g.legal_mana_actions(A,&|s|s==id).into_iter().find(|a|matches!(a,Action::ActivateMana{..})).unwrap();
                    g.submit(A,act).unwrap();
                } else {play(&mut g,A,Some(id));resolve(&mut g);}
                assert!(g.obj(id).tapped);
                assert_eq!(g.stack[0].source,aura);
                resolve(&mut g);
                assert!(!g.battlefield.contains(&id) && !g.battlefield.contains(&aura));
            }
        }
        "LureAttack" => {
            let mut g=scene(db,vec![n,BEAR],vec!["Window Elf"],vec![],vec![],vec![]);
            advance(&mut g,|g|g.turn==5 && g.step==Step::Main1);
            g.submit(B,Action::Pass).unwrap();
            let id=find(&g,n,A);
            let victim=find(&g,"Window Elf",B);
            assert!(activate(&g,id,Some(find(&g,BEAR,A))).is_empty());
            g.submit(A,activate(&g,id,Some(victim)).pop().unwrap()).unwrap();
            resolve(&mut g);
            assert!(g.obj(id).tapped);
            advance(&mut g,|g|matches!(g.pending(),Decision::DeclareAttackers{..}));
            assert!(g.clone().submit(B,Action::DeclareAttackers{attackers:vec![]}).is_err());
            g.submit(B,Action::DeclareAttackers{attackers:vec![(victim,Target::Player(A))]}).unwrap();
        }
        "Retarget"|"CopySpell" => {
            for change in [false,true] {
                let mut g=scene(db,vec![],vec![],vec!["Shock",n],vec![],vec![]);
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Player(A)])).unwrap();
                let src=g.stack[0].source;
                play(&mut g,A,Some(src));
                resolve(&mut g);
                g.submit(A,Action::PickTargets{targets:vec![Target::Player(if change {B}else{A})]}).unwrap();
                let copy=k=="CopySpell";
                assert_eq!(g.stack.len(),1+usize::from(copy));
                resolve(&mut g);
                if copy {resolve(&mut g);}
                assert_eq!(g.player(A).life,20-if change{0}else{2}-if copy{2}else{0});
                assert_eq!(g.player(B).life,if change{18}else{20});
                assert_eq!(g.player(A).graveyard.len(),2);
            }
        }
        "Pox" => {
            let mut g=scene(db,vec![BEAR],vec!["Window Elf"],vec![n,GAIN],vec![TAP],vec![]);
            play(&mut g,A,None);
            resolve(&mut g);
            for _ in 0..6 {
                if !matches!(g.pending(),Decision::PickCards{..}){break;}
                let (who,a)=scenario::default_answer(&g).unwrap();
                g.submit(who,a).unwrap();
            }
            for seat in [A,B] {
                assert_eq!(g.player(seat).life,19);
                assert!(g.player(seat).hand.is_empty());
                assert_eq!(g.player(seat).graveyard.len(),if seat==A{4}else{3});
                assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).controller==seat).count(),if seat==A{15}else{5});
            }
        }
        "CombatDraw" => {
            for blocked in [false,true] {
                let mut g=scene(db,vec!["Window Elf"],vec![BEAR],vec![n],vec![],vec![]);
                let id=find(&g,"Window Elf",A);
                let enemy=find(&g,BEAR,B);
                assert!(g.check_action(A,&Action::cast(g.player(A).hand[0],vec![Target::Object(enemy)])).is_err());
                play(&mut g,A,Some(id));resolve(&mut g);
                advance(&mut g,|g|matches!(g.pending(),Decision::DeclareAttackers{..}));
                g.submit(A,Action::DeclareAttackers{attackers:vec![(id,Target::Player(B))]}).unwrap();
                advance(&mut g,|g|matches!(g.pending(),Decision::DeclareBlockers{..}));
                g.submit(B,Action::DeclareBlockers{blocks:if blocked{vec![(enemy,id)]}else{vec![]}}).unwrap();
                advance(&mut g,|g|!g.stack.is_empty() || g.step==Step::EndCombat);
                assert_eq!(g.stack.len(),usize::from(!blocked));
                if !blocked{resolve(&mut g);}
                assert_eq!(g.player(A).hand.len(),if blocked{0}else{3});
            }
        }
        "ColorBurn" => {
            let mut g=scene(db,vec![],vec!["Window White","Window Elf","Window Blue Tapper"],vec![n],vec!["Counterspell"],vec![]);
            for (creature,allowed) in [("Window White",true),("Window Elf",false),("Window Blue Tapper",true)] {
                assert_eq!(g.check_action(A,&Action::cast(g.player(A).hand[0],vec![Target::Object(find(&g,creature,B))])).is_ok(),allowed);
            }
            let victim=find(&g,"Window White",B);
            play(&mut g,A,Some(victim));
            let spell=g.stack[0].source;
            g.submit(A,Action::Pass).unwrap();
            play(&mut g,B,Some(spell));resolve(&mut g);
            assert_eq!(g.stack.len(),1);
            resolve(&mut g);
            assert_eq!(g.card_view(victim).damage,if n=="Combust"{5}else{4});
        }
        "DiscardZombie" => {
            let mut g=scene(db,vec![n],vec![],vec![GAIN,TAP,BEAR],vec![],vec![]);
            let id=find(&g,n,A);
            let mut act=activate(&g,id,None).pop().unwrap();
            if let Action::Activate{choices,..}=&mut act {
                choices.discard.clear();
                choices.cost_picks=vec![g.player(A).hand[1..].to_vec()];
            }
            g.submit(A,act).unwrap();
            assert_eq!(g.obj(g.player(A).hand[0]).card.name,GAIN);
            assert!(activate(&g,id,None).is_empty());
            resolve(&mut g);
            let made=find(&g,"Zombie Token",A);
            assert!(g.obj(made).token);
            assert_eq!(stats(&g,made),[2,2,0]);
        }
        "AttackXR" => {
            for payment in [None,Some(0),Some(3)] {
                let mut g=scene(db,vec![n],vec![],vec![],vec![],vec![]);
                let id=find(&g,n,A);
                advance(&mut g,|g|matches!(g.pending(),Decision::DeclareAttackers{..}));
                g.submit(A,Action::DeclareAttackers{attackers:vec![(id,Target::Player(B))]}).unwrap();
                g.submit(A,Action::PickTargets{targets:vec![Target::Player(B)]}).unwrap();
                resolve(&mut g);
                g.submit(A,Action::PickOptions{picks:vec![usize::from(payment.is_none())]}).unwrap();
                if let Some(x)=payment {g.submit(A,Action::PickNumber{n:x}).unwrap();}
                assert_eq!(g.player(B).life,20-payment.unwrap_or(0) as i32);
                assert_eq!(g.battlefield.iter().filter(|&&i|g.obj(i).controller==A && g.obj(i).tapped && i!=id).count(),payment.map_or(0,|x|x as usize+1));
            }
        }
        "XEntry" => {
            for x in [0, 1, 5] {
                let mut g = scene(db, vec![], vec![], vec![n], vec![], vec![]);
                let mut cast = Action::cast(g.player(A).hand[0], vec![]);
                if let Action::Cast { choices, .. } = &mut cast {
                    choices.x = x as _;
                }
                g.submit(A, cast).unwrap();
                resolve(&mut g);
                if x == 0 {
                    assert_eq!(g.player(A).graveyard.len(), 1);
                    continue;
                }
                let id = find(&g, n, A);
                assert_eq!(stats(&g, id), [x; 3]);
                if n == "Primordial Hydra" {
                    advance(&mut g, |g| g.turn == 6 && !g.stack.is_empty());
                    assert_eq!(g.step, Step::Upkeep);
                    resolve(&mut g);
                    assert_eq!(stats(&g, id), [x * 2; 3]);
                    assert_eq!(
                        format!("{:?}", g.card_view(id).keywords).contains("Trample"),
                        x == 5
                    );
                }
            }
        }
        "NoBlock" | "SelfUntap" | "ElfMana" => {
            let mut g = scene(
                db,
                vec![n, "Window Elf", BEAR],
                vec!["Window Elf"],
                vec![],
                vec![],
                vec![],
            );
            let id = find(&g, n, A);
            let elf = find(&g, "Window Elf", B);
            if k == "NoBlock" {
                assert!(g.cant_block(id) || !g.can_block(id, elf));
                assert!(!g.cant_block(find(&g, BEAR, A)));
                assert_eq!(
                    g.can_block(elf, id),
                    n != "Tormented Soul" && !p.script.contains("K:Flying")
                );
            } else if k == "ElfMana" {
                let amount = match n {
                    "Elvish Archdruid" => 2,
                    "Priest of Titania" | "Circle of Dreams Druid" => 3,
                    "Rofellos, Llanowar Emissary" => 4,
                    _ => unreachable!(),
                };
                let action = g
                    .legal_mana_actions(A, &|s| s == id)
                    .into_iter()
                    .find(|a| matches!(a, Action::ActivateMana { .. }))
                    .unwrap();
                g.submit(A, action).unwrap();
                assert!(g.obj(id).tapped && g.stack.is_empty());
                assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 0, amount, 0]);
            } else {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
                let a = activate(&g, id, None).remove(0);
                g.submit(A, a).unwrap();
                assert!(g.obj(id).tapped);
                resolve(&mut g);
                assert!(!g.obj(id).tapped);
            }
        }
        "Vampire" | "Collapse" => {
            for block in [false, true] {
                let mut g = scene(db, vec![n], vec!["Pair Victim"], vec![], vec![], vec![]);
                let id = find(&g, n, A);
                let victim = find(&g, "Pair Victim", B);
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(B))],
                    },
                )
                .unwrap();
                if k == "Collapse" {
                    resolve(&mut g);
                }
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                g.submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: if block { vec![(victim, id)] } else { vec![] },
                    },
                )
                .unwrap();
                if k == "Vampire" && block || k == "Collapse" {
                    advance(&mut g, |g| !g.stack.is_empty());
                    assert_eq!(
                        g.step,
                        if k == "Collapse" {
                            Step::EndCombat
                        } else {
                            Step::CombatDamage
                        }
                    );
                    assert!(g.battlefield.contains(&id));
                    resolve(&mut g);
                }
                advance(&mut g, |g| g.step == Step::Main2);
                if k == "Vampire" {
                    assert_eq!(stats(&g, id)[2], i32::from(block));
                } else {
                    assert!(!g.battlefield.contains(&id));
                    assert_eq!(g.player(A).graveyard.len(), 1);
                }
            }
        }
        "Ghoul" => {
            let mut g = scene(
                db,
                vec![],
                vec![],
                vec![n],
                vec![],
                vec!["Limited Goblin", "Window Elf", "Forest"],
            );
            play(&mut g, A, None);
            resolve(&mut g);
            let Decision::PickCards {
                options,
                min: 0,
                max: 2,
                player: A,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), 2);
            for count in 0..=2 {
                let mut t = g.clone();
                let cards = options[..count].to_vec();
                let mut pt = [0, 0, 0];
                for &id in &cards {
                    let v = stats(&g, id);
                    pt[0] += v[0];
                    pt[1] += v[1];
                }
                t.submit(A, Action::PickCards { cards }).unwrap();
                if count == 0 {
                    assert_eq!(t.player(A).graveyard.len(), 4);
                } else {
                    assert_eq!(stats(&t, find(&t, n, A)), pt);
                    assert_eq!(t.player(A).graveyard.len(), 3 - count);
                }
            }
        }
        "Crown" => {
            for mask in 0..4 {
                let mut board = vec![n];
                if mask & 1 != 0 {
                    board.push("Scepter of Empires");
                }
                if mask & 2 != 0 {
                    board.push("Throne of Empires");
                }
                let mut g = scene(db, board, vec![BEAR], vec![], vec![], vec![]);
                let id = find(&g, n, A);
                let b = find(&g, BEAR, B);
                let a = activate(&g, id, Some(b)).remove(0);
                g.submit(A, a).unwrap();
                assert!(g.obj(id).tapped);
                resolve(&mut g);
                assert_eq!(g.obj(b).tapped, mask != 3);
                assert_eq!(g.obj(b).controller, if mask == 3 { A } else { B });
            }
        }
        "Shift" => {
            let g = scene(db, vec![n], vec![], vec![], vec![], vec![]);
            let id = find(&g, n, A);
            let acts = activate(&g, id, None);
            assert_eq!(acts.len(), 3, "{acts:?}");
            for (i, a) in acts.into_iter().enumerate() {
                let mut t = g.clone();
                t.submit(A, a).unwrap();
                resolve(&mut t);
                assert_eq!(stats(&t, id), [[4, 4, 0], [2, 2, 0], [0, 8, 0]][i]);
                let view = format!("{:?}", t.card_view(id));
                assert!(t
                    .characteristics(id)
                    .types
                    .has_subtype(["Rhino", "Bird", "Plant"][i]));
                assert!(!t.characteristics(id).types.has_subtype("Human"));
                assert_eq!(view.contains("Trample"), i == 0);
                assert_eq!(view.contains("Flying"), i == 1);
                assert!(activate(&t, id, None).is_empty());
                advance(&mut t, |g| g.turn == 5 && g.step == Step::Main1);
                assert_eq!(stats(&t, id), [1, 1, 0]);
            }
        }
        "Veil" => {
            let mut g = scene(
                db,
                vec![BEAR, "Window Blue Tapper"],
                vec![],
                vec![n, "Limited Goblin", "Unsummon"],
                vec!["Unsummon", "Doom Blade", "Shock", "Counterspell"],
                vec![],
            );
            let id = find(&g, BEAR, A);
            let legal = |g: &Game| {
                g.player(B)
                    .hand
                    .iter()
                    .take(3)
                    .map(|&c| {
                        g.check_action(B, &Action::cast(c, vec![Target::Object(id)]))
                            .is_ok()
                    })
                    .collect::<Vec<_>>()
            };
            let mut t = g.clone();
            t.submit(A, Action::Pass).unwrap();
            assert_eq!(legal(&t), [true, true, true]);
            let own_blue = |g: &Game| {
                g.check_action(
                    A,
                    &Action::cast(
                        g.player(A).hand.last().copied().unwrap(),
                        vec![Target::Object(id)],
                    ),
                )
                .is_ok()
            };
            assert!(own_blue(&g));
            play(&mut g, A, None);
            resolve(&mut g);
            assert!(
                !own_blue(&g),
                "own blue spell must not be able to target either"
            );
            assert!(!activate(&g, find(&g, "Window Blue Tapper", A), Some(id)).is_empty());
            let mut t = g.clone();
            t.submit(A, Action::Pass).unwrap();
            assert_eq!(legal(&t), [false, false, true]);
            play(&mut g, A, None);
            g.submit(A, Action::Pass).unwrap();
            g.submit(
                B,
                Action::cast(g.player(B).hand[3], vec![Target::Object(g.stack[0].source)]),
            )
            .unwrap();
            resolve(&mut g);
            assert_eq!(g.stack.len(), 1);
            resolve(&mut g);
            advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            assert_eq!(legal(&g), [true, true, true]);
        }
        "MustSwing" | "NeedsIsland" | "SoloBlock" => {
            for yes in [false, true] {
                let mut g = scene(
                    db,
                    vec![n, BEAR],
                    vec!["Window Fighter", "Window Elf"],
                    vec![],
                    vec![],
                    vec![],
                );
                let id = find(&g, n, A);
                if !yes && k == "MustSwing" {
                    std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
                }
                if !yes && k == "NeedsIsland" {
                    g.battlefield.retain(|c| {
                        g.objects[c.0 as usize].card.name != "Island"
                            || g.objects[c.0 as usize].controller != B
                    });
                }
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let attack = Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                };
                if k == "MustSwing" {
                    assert_eq!(
                        g.clone()
                            .submit(A, Action::DeclareAttackers { attackers: vec![] })
                            .is_ok(),
                        !yes
                    );
                    assert_eq!(g.submit(A, attack).is_ok(), yes);
                } else if k == "NeedsIsland" {
                    assert_eq!(g.submit(A, attack).is_ok(), yes);
                } else {
                    g.submit(A, attack).unwrap();
                    advance(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareBlockers { .. })
                    });
                    let mut blocks = vec![(find(&g, "Window Fighter", B), id)];
                    if !yes {
                        blocks.push((find(&g, "Window Elf", B), id));
                    }
                    assert_eq!(g.submit(B, Action::DeclareBlockers { blocks }).is_ok(), yes);
                }
            }
        }
        "TapIn" | "Rat" | "Loot" | "LootTap" | "EntryMana" | "Explore" => {
            if n == "Temur Tawnyback" {
                // Each hybrid symbol can use its color or two generic mana.
                for mask in 0..8 {
                    let mut sources = Vec::new();
                    for (i, land) in ["Forest", "Island", "Mountain"].iter().enumerate() {
                        if mask & (1 << i) == 0 {
                            sources.push(*land)
                        } else {
                            sources.extend(["Plains"; 2])
                        }
                    }
                    for short in [false, true] {
                        let mut field = sources.clone();
                        if short {
                            field.pop();
                        }
                        let mut t=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
                            {"battlefield":field,"hand":[n],"library":[BEAR]},{"library":["Forest"]}],
                            "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                        assert_eq!(
                            t.submit(A, Action::cast(t.player(A).hand[0], vec![]))
                                .is_ok(),
                            !short
                        );
                    }
                }
            }
            let tap = k == "LootTap";
            let mut g = scene(
                db,
                if tap { vec![n] } else { vec![] },
                vec![],
                if tap { vec![BEAR] } else { vec![n, BEAR] },
                vec![BEAR, "Mountain"],
                vec![],
            );
            if tap {
                let id = find(&g, n, A);
                let a = activate(&g, id, None).remove(0);
                g.submit(A, a).unwrap();
                assert!(g.obj(id).tapped);
            } else {
                play(&mut g, A, None);
                resolve(&mut g);
            }
            let id = find(&g, n, A);
            if k == "TapIn" {
                assert!(g.stack.is_empty() && g.obj(id).tapped);
                advance(&mut g, |g| g.turn == 6 && g.step == Step::Main1);
                assert!(!g.obj(id).tapped);
                return;
            }
            if k == "Explore" {
                let mut t = g.clone();
                resolve(&mut t);
                assert_eq!(t.player(A).hand.len(), 2);
                assert_eq!(t.player(A).library.len(), 2);
                assert_eq!(stats(&t, id)[2], 0);
                let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
          {"battlefield":["Plains","Swamp","Mountain","Forest","Island","Swamp","Forest"],"hand":[n],"library":[BEAR]},
          {"library":["Forest"]}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                play(&mut g, A, None);
                resolve(&mut g);
                resolve(&mut g);
                let Decision::Arrange { cards, .. } = g.pending() else {
                    panic!("{:?}", g.pending())
                };
                for away in [false, true] {
                    let mut t = g.clone();
                    let mut piles = vec![vec![], vec![]];
                    piles[away as usize] = cards.clone();
                    t.submit(A, Action::Arrange { piles }).unwrap();
                    assert_eq!(stats(&t, find(&t, n, A))[2], 1);
                    assert_eq!(t.player(A).graveyard.len(), away as usize);
                    assert_eq!(t.player(A).library.len(), (!away) as usize);
                }
                return;
            }
            assert_eq!(g.stack.len(), 1);
            resolve(&mut g);
            if k == "EntryMana" {
                assert_eq!(
                    g.player(A).pool.counts(),
                    match n {
                        "Priest of Gix" => [0, 0, 3, 0, 0, 0],
                        "Priest of Urabrask" => [0, 0, 0, 3, 0, 0],
                        "Akki Rockspeaker" => [0, 0, 0, 1, 0, 0],
                        _ => unreachable!(),
                    }
                );
            } else {
                let who = if k == "Rat" { B } else { A };
                let Decision::PickCards {
                    player,
                    options,
                    min: 1,
                    max: 1,
                    ..
                } = g.pending()
                else {
                    panic!("{:?}", g.pending())
                };
                assert_eq!(player, who);
                assert_eq!(options.len(), 2);
                assert_eq!(g.player(A).library.len(), if k == "Rat" { 3 } else { 2 });
                for c in options {
                    let mut t = g.clone();
                    t.submit(who, Action::PickCards { cards: vec![c] }).unwrap();
                    assert_eq!(t.player(who).hand.len(), 1);
                    assert_eq!(t.player(who).graveyard.len(), 1);
                    assert_eq!(
                        t.obj(t.player(who).graveyard[0]).card.name,
                        g.obj(c).card.name
                    );
                }
            }
        }
        "Slip" | "SlipTarget" => {
            let mut g = scene(
                db,
                vec![n, BEAR],
                vec!["Pair Victim"],
                vec![],
                vec![],
                vec![],
            );
            let id = find(&g, n, A);
            let victim = find(&g, "Pair Victim", B);
            let bear = find(&g, BEAR, A);
            let target = if k == "Slip" { id } else { bear };
            assert!(g.can_block(victim, target));
            let a = activate(&g, id, (target == bear).then_some(bear)).remove(0);
            g.submit(A, a).unwrap();
            resolve(&mut g);
            assert!(!g.can_block(victim, target));
            assert!(g.can_block(victim, if target == bear { id } else { bear }));
            advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            assert!(g.can_block(victim, target));
        }
        "PreventNext" | "PingBoth" => {
            let mut g = scene(
                db,
                vec![n],
                vec![],
                vec!["Limited Damage"; 3],
                vec![],
                vec![],
            );
            let id = find(&g, n, A);
            let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&v|v==Target::Player(B)))).unwrap();
            g.submit(A, a).unwrap();
            assert!(g.obj(id).tapped);
            resolve(&mut g);
            if k == "PingBoth" {
                assert_eq!(
                    (g.player(A).life, g.player(B).life),
                    if n == "Fireslinger" {
                        (19, 19)
                    } else {
                        (17, 18)
                    }
                );
            } else {
                let amount = p
                    .script
                    .split("Amount$ ")
                    .nth(1)
                    .unwrap()
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .parse::<i32>()
                    .unwrap();
                let mut expired = g.clone();
                advance(&mut expired, |g| g.turn == 5 && g.step == Step::Main1);
                expired.submit(B, Action::Pass).unwrap();
                expired
                    .submit(
                        A,
                        Action::cast(expired.player(A).hand[0], vec![Target::Player(B)]),
                    )
                    .unwrap();
                resolve(&mut expired);
                assert_eq!(expired.player(B).life, 18);
                for i in 1..=3 {
                    g.submit(
                        A,
                        Action::cast(g.player(A).hand[0], vec![Target::Player(B)]),
                    )
                    .unwrap();
                    resolve(&mut g);
                    assert_eq!(g.player(B).life, 20 - (i * 2 - amount).max(0));
                }
            }
        }
        "PhyrexianSlip" => {
            let g = scene(db, vec![n], vec!["Pair Victim"], vec![], vec![], vec![]);
            let id = find(&g, n, A);
            let blocker = find(&g, "Pair Victim", B);
            let choices = activate(&g, id, None);
            assert_eq!(choices.len(), 2);
            for (life, a) in choices.into_iter().enumerate() {
                let mut t = g.clone();
                t.submit(A, a).unwrap();
                assert_eq!(t.player(A).life, 20 - life as i32 * 2);
                assert_eq!(
                    t.battlefield
                        .iter()
                        .filter(|&&id| t.obj(id).controller == A && t.obj(id).tapped)
                        .count(),
                    1 - life
                );
                resolve(&mut t);
                assert!(!t.can_block(blocker, id));
                advance(&mut t, |g| g.turn == 5 && g.step == Step::Main1);
                assert!(t.can_block(blocker, id));
            }
        }
        "SnowSlip" | "SnowLoot" => {
            for snow in [false, true] {
                let land = if snow {
                    "Snow-Covered Island"
                } else {
                    "Island"
                };
                let mut g = scene(
                    db,
                    vec![n, land],
                    vec!["Window Fighter"],
                    vec![BEAR],
                    vec![],
                    vec![],
                );
                let id = find(&g, n, A);
                let mut actions = activate(&g, id, None);
                assert_eq!(!actions.is_empty(), snow);
                if !snow {
                    continue;
                }
                let victim = find(&g, "Window Fighter", B);
                g.submit(A, actions.remove(0)).unwrap();
                resolve(&mut g);
                assert!(g.obj(find(&g, land, A)).tapped);
                if k == "SnowSlip" {
                    assert!(!g.can_block(victim, id));
                    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
                    assert!(g.can_block(victim, id));
                } else {
                    assert!(g.obj(id).tapped);
                    let Decision::PickCards {
                        options,
                        min: 1,
                        max: 1,
                        player: A,
                        ..
                    } = g.pending()
                    else {
                        panic!("{:?}", g.pending())
                    };
                    assert_eq!(options.len(), 2);
                    g.submit(
                        A,
                        Action::PickCards {
                            cards: vec![options[1]],
                        },
                    )
                    .unwrap();
                    assert_eq!(
                        (
                            g.player(A).library.len(),
                            g.player(A).hand.len(),
                            g.player(A).graveyard.len()
                        ),
                        (2, 1, 1)
                    );
                }
            }
        }
        "Bazaar" => {
            for hand in [vec![], vec![BEAR, "Mountain"]] {
                let before = hand.len();
                let mut g = scene(db, vec![n], vec![], hand, vec![], vec![]);
                let id = find(&g, n, A);
                let a = activate(&g, id, None).remove(0);
                g.submit(A, a).unwrap();
                resolve(&mut g);
                let count = 3.min(before + 2);
                if let Decision::PickCards {
                    options,
                    min,
                    max,
                    player: A,
                    ..
                } = g.pending()
                {
                    assert_eq!((min as usize, max as usize), (count, count));
                    g.submit(
                        A,
                        Action::PickCards {
                            cards: options[..count].to_vec(),
                        },
                    )
                    .unwrap();
                }
                assert!(g.obj(id).tapped);
                assert_eq!(
                    (
                        g.player(A).library.len(),
                        g.player(A).hand.len(),
                        g.player(A).graveyard.len()
                    ),
                    (1, before + 2 - count, count)
                );
            }
        }
        "Cradle" => {
            for count in 0..=3 {
                let mut g = scene(
                    db,
                    vec![BEAR; count],
                    vec!["Window Elf"],
                    vec![n],
                    vec![],
                    vec![],
                );
                let land = g.player(A).hand[0];
                let action = g
                    .legal_actions_of_card(A, land)
                    .into_iter()
                    .find(|a| matches!(a, Action::PlayLand { .. }))
                    .unwrap();
                g.submit(A, action).unwrap();
                let id = find(&g, n, A);
                let actions = g.legal_mana_actions(A, &|s| s == id);
                assert!(!actions.is_empty() || count == 0);
                if let Some(a) = actions.into_iter().next() {
                    g.submit(A, a).unwrap();
                    assert!(g.obj(id).tapped);
                }
                assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 0, count as _, 0]);
            }
        }
        "DoubleLoot" | "OptionalLoot" | "Connive" => {
            let tap = k == "DoubleLoot";
            let mut g = scene(
                db,
                if tap { vec![n] } else { vec![] },
                vec![],
                if tap {
                    vec![BEAR]
                } else {
                    vec![n, BEAR, "Mountain"]
                },
                vec![],
                vec![],
            );
            if tap {
                let id = find(&g, n, A);
                let a = activate(&g, id, None).remove(0);
                g.submit(A, a).unwrap();
                assert!(g.obj(id).tapped);
            } else {
                play(&mut g, A, None);
                resolve(&mut g);
            }
            resolve(&mut g);
            let id = find(&g, n, A);
            let optional = k == "OptionalLoot";
            let pay = matches!(g.pending(), Decision::PickOptions { .. });
            if pay {
                assert!(optional);
                let mut no = g.clone();
                no.submit(A, Action::PickOptions { picks: vec![1] })
                    .unwrap();
                assert!(
                    no.player(A).graveyard.is_empty()
                        && no.player(A).hand.len() == 2
                        && no.player(A).library.len() == 3
                );
                g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
            }
            let Decision::PickCards {
                options,
                min,
                max: 1,
                player: A,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(min as usize, usize::from(!optional || pay));
            assert_eq!(options.len(), if optional { 2 } else { 3 });
            if optional && !pay {
                let mut t = g.clone();
                t.submit(A, Action::PickCards { cards: vec![] }).unwrap();
                assert_eq!(t.player(A).library.len(), 3);
                assert_eq!(t.player(A).hand.len(), 2);
                assert!(t.player(A).graveyard.is_empty());
            }
            for card in options {
                let mut t = g.clone();
                t.submit(A, Action::PickCards { cards: vec![card] })
                    .unwrap();
                assert_eq!(t.player(A).hand.len(), 2);
                assert_eq!(t.player(A).library.len(), if tap { 1 } else { 2 });
                assert_eq!(
                    t.obj(t.player(A).graveyard[0]).card.name,
                    g.obj(card).card.name
                );
                assert_eq!(
                    stats(&t, id)[2],
                    i32::from(k == "Connive" && g.obj(card).card.name == BEAR)
                );
            }
        }
        "BounceSelf" | "DeathReturn" | "EndBounce" => {
            let mut g = scene(db, vec![n], vec![], vec!["Murder"], vec![], vec![]);
            let id = find(&g, n, A);
            if k == "EndBounce" {
                advance(&mut g, |g| !g.stack.is_empty());
                assert_eq!(g.step, Step::End);
            } else if k == "DeathReturn" {
                play(&mut g, A, Some(id));
                resolve(&mut g);
                assert!(!g.battlefield.contains(&id));
                assert!(g
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&c| g.obj(c).card.name == n));
            } else {
                let a = activate(&g, id, None).remove(0);
                g.submit(A, a).unwrap();
            }
            if k != "DeathReturn" {
                assert!(g.battlefield.contains(&id));
            }
            assert!(!g.player(A).hand.iter().any(|&c| g.obj(c).card.name == n));
            resolve(&mut g);
            assert!(!g.battlefield.contains(&id));
            assert_eq!(
                g.player(A)
                    .hand
                    .iter()
                    .filter(|&&c| g.obj(c).card.name == n)
                    .count(),
                1
            );
            assert!(!g
                .player(A)
                .graveyard
                .iter()
                .any(|&c| g.obj(c).card.name == n));
        }
        "FrostTap" | "DisableBlock" => {
            let mut g = scene(
                db,
                vec![BEAR],
                vec!["Window Fighter", "Window Elf"],
                vec![n],
                vec![],
                vec![],
            );
            let id = find(&g, "Window Fighter", B);
            let other = find(&g, "Window Elf", B);
            let attacker = find(&g, BEAR, A);
            play(&mut g, A, None);
            resolve(&mut g);
            let Decision::PickTargets {
                options, player: A, ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert!(options.contains(&Target::Object(id)));
            assert_eq!(
                options.contains(&Target::Object(attacker)),
                k == "DisableBlock" && !p.script.contains("Creature.OppCtrl")
            );
            g.submit(
                A,
                Action::PickTargets {
                    targets: vec![Target::Object(id)],
                },
            )
            .unwrap();
            assert!(!g.obj(id).tapped);
            resolve(&mut g);
            assert!(g.can_block(other, attacker) && !g.cant_block(other));
            if k == "FrostTap" {
                assert!(g.obj(id).tapped);
                advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
                assert!(g.obj(id).tapped);
                advance(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
                assert!(!g.obj(id).tapped);
            } else {
                assert!(!g.obj(id).tapped && (g.cant_block(id) || !g.can_block(id, attacker)));
                advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
                assert!(g.can_block(id, attacker) && !g.cant_block(id));
            }
        }
        "AttackSurveil" | "DrainDamage" => {
            let mut g = scene(db, vec![n], vec![], vec![], vec![], vec![]);
            let id = find(&g, n, A);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            advance(&mut g, |g| !g.stack.is_empty());
            assert_eq!(g.player(A).life, 20);
            resolve(&mut g);
            if k == "DrainDamage" {
                let amount = stats(&g, id)[0];
                assert!(amount > 0);
                assert_eq!(
                    (g.player(A).life, g.player(B).life),
                    (20 + amount, 20 - amount)
                );
            } else {
                let Decision::Arrange { cards, .. } = g.pending() else {
                    panic!("{:?}", g.pending())
                };
                let amount = p
                    .script
                    .split("Surveil | Amount$ ")
                    .nth(1)
                    .unwrap()
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                assert_eq!(cards.len(), amount);
                for away in [false, true] {
                    let mut t = g.clone();
                    let mut piles = vec![vec![], vec![]];
                    piles[away as usize] = cards.clone();
                    t.submit(A, Action::Arrange { piles }).unwrap();
                    assert_eq!(t.player(A).graveyard.len(), if away { amount } else { 0 });
                }
            }
        }
        _ => panic!("unknown fixture {k}"),
    }
}
