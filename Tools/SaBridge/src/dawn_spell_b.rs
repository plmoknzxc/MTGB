//! Paid spell resolution and independent alternate paths for dawn.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    decision::Choices,
    Zone,
};
use Target::{Object, Player};
use Zone::{Battlefield, Exile, Graveyard, Hand, Library};

fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn settled(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn until(g: &mut Game, spell: &str, done: impl Fn(&Game) -> bool) {
    for _ in 0..500 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            _ if g.cast_window().is_some() => {
                let w = g.cast_window().unwrap();
                Action::Cast {
                    card: w.card,
                    choices: Choices {
                        alt: Some(w.alt),
                        targets: if spell == "Recurring Insight" {
                            vec![vec![Player(B)]]
                        } else {
                            vec![]
                        },
                        ..Default::default()
                    },
                }
            }
            Decision::PickCards {
                mut options,
                max,
                min,
                player,
                ..
            } if !spell.is_empty() && max > 0 => {
                if spell == "Weird Harvest" {
                    assert!(
                        options
                            .iter()
                            .all(|id| g.player(player).library.contains(id)),
                        "search offered another player’s cards"
                    )
                }

                let n = match spell {
                    "Weird Harvest" | "Rites of Refusal" | "Thassa's Intervention" => max.min(2),
                    _ => min.max(1),
                };
                options.sort_by_key(|&id| {
                    !matches!(
                        g.obj(id).card.name.as_str(),
                        "Runeclaw Bear" | "Rumbling Baloth"
                    )
                });
                Action::PickCards {
                    cards: options.into_iter().take(n).collect(),
                }
            }
            Decision::PickTargets { .. }
                if matches!(spell, "Reroute" | "Swerve" | "Spelltwine" | "Reinterpret") =>
            {
                Action::PickTargets {
                    targets: vec![Player(B)],
                }
            }
            Decision::PickNumber { max, .. }
                if matches!(spell, "Rites of Refusal" | "Weird Harvest") =>
            {
                Action::PickNumber { n: max.min(2) }
            }
            Decision::PickOptions {
                purpose: Purpose::ManaColor | Purpose::ChooseColor,
                ..
            } if spell == "Metamorphosis" => Action::PickOptions { picks: vec![4] },
            Decision::PickOptions {
                purpose: Purpose::PayCost,
                ..
            } if matches!(
                spell,
                "Rethink" | "Spell Shrivel" | "Rites of Refusal" | "Thassa's Intervention"
            ) =>
            {
                Action::yes(false)
            }
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a)
    }
    panic!("stalled {:?}", g.pending())
}
fn next_main(g: &mut Game) {
    let t = g.turn;
    until(g, "", |g| g.turn > t && g.step == Step::Main1 && settled(g))
}
fn cast(g: &mut Game, card: ObjectId, c: Choices) -> ObjectId {
    let spell = g.obj(card).card.name.clone();
    let costs = c.cost_picks.clone();
    submit(g, Action::Cast { card, choices: c });
    if spell == "Processor Assault" {
        assert_eq!(g.stack.len(), 1);
        moved(g, costs[0][0], Graveyard);
    }
    until(g, &spell, settled);
    g.obj(card).moved_to.unwrap()
}
fn moved(g: &Game, id: ObjectId, z: Zone) -> ObjectId {
    let new = g
        .obj(id)
        .moved_to
        .unwrap_or_else(|| panic!("{} expected {z:?}", g.obj(id).card.name));
    assert_eq!(g.obj(new).zone, z, "{}", g.obj(id).card.name);
    new
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn tokens(g: &Game, ty: &str, n: usize, stats: (i32, i32)) -> Vec<ObjectId> {
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            g.obj(id).token
                && g.obj(id).controller == A
                && g.characteristics(id).types.has_subtype(ty)
        })
        .collect();
    assert_eq!(ids.len(), n, "{ty}");
    if stats != (0, 0) {
        for &id in &ids {
            assert_eq!(pt(g, id), stats)
        }
    }
    ids
}
fn find(g: &Game, p: PlayerId, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == name)
        .expect(name)
}
fn add(g: &mut Game, p: PlayerId, id: ObjectId, z: Zone) -> ObjectId {
    g.create_card(p, g.obj(id).card.clone(), z)
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn available(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
}
fn attack(g: &mut Game, attackers: &[ObjectId], p: PlayerId) {
    until(g, "", |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: attackers.iter().map(|&id| (id, Player(p))).collect(),
        },
    );
    until(g, "", |g| settled(g) && g.pending().player() == Some(A))
}
fn response(mut g: Game, spell: &str, card: ObjectId) {
    let shock = g.player(A).graveyard[1];
    let mut extra = Vec::new();
    if spell == "Reinterpret" {
        extra.push(add(&mut g, A, shock, Hand))
    }
    if spell == "Rites of Refusal" {
        for _ in 0..2 {
            extra.push(add(&mut g, A, shock, Hand))
        }
    }
    if spell == "Thassa's Intervention" {
        add(&mut g, B, shock, Hand);
        let land = find(&g, A, "Mountain");
        add(&mut g, B, land, Battlefield);
        next_main(&mut g);
    }
    g.refresh();
    let top = *g.player(A).library.last().unwrap();
    let enemy = if spell == "Reroute" {
        let source = find(&g, B, "Prodigal Sorcerer");
        submit(
            &mut g,
            Action::Activate {
                source,
                index: 0,
                choices: Choices::targets(vec![vec![Player(A)]]),
            },
        );
        source
    } else {
        let id = if spell == "Thassa's Intervention" {
            g.player(B)
                .hand
                .iter()
                .copied()
                .find(|&id| g.obj(id).card.name == "Shock")
                .unwrap()
        } else {
            g.player(B).hand[0]
        };
        let targets = if matches!(spell, "Swerve" | "Thassa's Intervention") {
            vec![Player(A)]
        } else {
            vec![]
        };
        submit(&mut g, Action::cast(id, targets));
        g.obj(id).moved_to.unwrap()
    };
    until(&mut g, "", |g| g.pending().player() == Some(A));
    assert_eq!(g.stack.len(), 1);
    assert_eq!(g.stack[0].source, enemy);
    let target = if spell == "Reroute" {
        g.objects.iter().find(|o| o.zone == Zone::Stack).unwrap().id
    } else {
        enemy
    };
    let mut c = Choices::targets(vec![vec![Object(target)]]);
    if spell == "Thassa's Intervention" {
        c.x = 2;
        c.modes = vec![1]
    }
    if spell == "Rethink" {
        let mut pay = g.clone();
        submit(
            &mut pay,
            Action::Cast {
                card,
                choices: c.clone(),
            },
        );
        until(&mut pay, "", |g| {
            matches!(
                g.pending(),
                Decision::PickOptions {
                    player: B,
                    purpose: Purpose::PayCost,
                    ..
                }
            )
        });
        submit(&mut pay, Action::yes(true));
        until(&mut pay, "", settled);
        moved(&pay, enemy, Battlefield);
        assert_eq!(
            pay.battlefield
                .iter()
                .filter(|&&id| pay.obj(id).controller == B && pay.obj(id).tapped)
                .count(),
            4
        );
    }
    let me = cast(&mut g, card, c);
    moved(&g, me, Graveyard);
    match spell {
        "Swerve" | "Reroute" => {
            assert_eq!(
                (g.player(A).life, g.player(B).life),
                (40, if spell == "Swerve" { 38 } else { 39 })
            );
            if spell == "Reroute" {
                moved(&g, top, Hand);
            }
        }
        "Spell Shrivel" | "Void Shatter" => {
            moved(&g, enemy, Exile);
        }
        _ => {
            moved(&g, enemy, Graveyard);
            match spell {
                "Overwhelming Intellect" => {
                    moved(&g, top, Hand);
                    assert_eq!(g.player(A).hand.len(), 2);
                }
                "Reinterpret" => {
                    moved(&g, g.obj(extra[0]).moved_to.unwrap(), Graveyard);
                    assert_eq!(g.player(B).life, 38)
                }
                "Rites of Refusal" => {
                    for id in extra {
                        moved(&g, id, Graveyard);
                    }
                }
                "Thassa's Intervention" => assert_eq!(g.player(A).life, 40),
                "Rethink" => (),
                _ => unreachable!(),
            }
        }
    }
}
fn combat(mut g: Game, spell: &str, card: ObjectId, foe: ObjectId, fly: ObjectId) {
    let bear = find(&g, A, "Runeclaw Bear");
    let top = *g.player(A).library.last().unwrap();
    if spell == "Resounding Silence" {
        let mut cycle = g.clone();
        attack(&mut cycle, &[foe, fly], A);
        let a = cycle
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut cycle, a);
        moved(&cycle, card, Graveyard);
        until(&mut cycle, "", |g| {
            matches!(g.pending(), Decision::PickTargets { .. }) || settled(g)
        });
        if let Decision::PickTargets { .. } = cycle.pending() {
            submit(
                &mut cycle,
                Action::PickTargets {
                    targets: vec![Object(foe), Object(fly)],
                },
            );
            until(&mut cycle, "", settled)
        }
        moved(&cycle, top, Hand);
        moved(&cycle, foe, Exile);
        moved(&cycle, fly, Exile);
    }
    if spell == "Spinal Embrace" {
        // Last known toughness includes counters which cease to exist on leaving play.
        let mut buffed = g.clone();
        std::sync::Arc::make_mut(&mut buffed.objects[foe.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 2);
        buffed.refresh();
        attack(&mut buffed, &[foe], A);
        cast(&mut buffed, card, Choices::targets(vec![vec![Object(foe)]]));
        assert_eq!(pt(&buffed, foe), (6, 6));
        next_main(&mut buffed);
        moved(&buffed, foe, Graveyard);
        assert_eq!(buffed.player(A).life, 46);
    }
    attack(&mut g, &[foe], A);
    let mut plain = g.clone();
    until(&mut plain, "", |g| g.step == Step::Main2 && settled(g));
    assert_eq!(plain.player(A).life, 36);
    assert!(g.can_block(bear, foe));
    cast(&mut g, card, Choices::targets(vec![vec![Object(foe)]]));
    match spell {
        "Spinal Embrace" => {
            assert_eq!(g.obj(foe).controller, A);
            assert!(!g.obj(foe).tapped && kw(&g, foe, Keyword::Haste));
            next_main(&mut g);
            moved(&g, foe, Graveyard);
            assert_eq!(g.player(A).life, 44);
        }
        "Teleport" => assert!(!g.can_block(bear, foe)),
        "Resounding Silence" => {
            moved(&g, foe, Exile);
        }
        "Restrain" | "Warning" => {
            until(&mut g, "", |g| g.step == Step::Main2 && settled(g));
            assert_eq!(g.player(A).life, 40);
            if spell == "Restrain" {
                moved(&g, top, Hand);
            }
        }
        _ => unreachable!(),
    }
}
fn wheel(mut g: Game, card: ObjectId) {
    assert!(!available(&g, card));
    let a = g
        .legal_actions_of_card(A, card)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    submit(&mut g, a);
    until(&mut g, "", settled);
    let ex = moved(&g, card, Exile);
    for n in (1..=4).rev() {
        assert_eq!(
            g.obj(ex).counters.get(&CounterKind::Named("TIME".into())),
            Some(&n)
        );
        next_main(&mut g);
        if n > 1 {
            next_main(&mut g);
        }
    }
    let mut old = g.player(A).hand.clone();
    old.extend(&g.player(B).hand);
    let t = g.turn;
    until(&mut g, "Wheel of Fate", |g| {
        g.turn > t && g.step == Step::Main1 && settled(g)
    });
    moved(&g, g.obj(ex).moved_to.unwrap(), Graveyard);
    for id in old {
        moved(&g, id, Graveyard);
    }
    assert_eq!((g.player(A).hand.len(), g.player(B).hand.len()), (8, 7));
}

pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let spell = r["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    assert_eq!(g.obj(card).card.name, spell);
    let foe = find(&g, B, "Rumbling Baloth");
    let fly = find(&g, B, "Wind Drake");
    let metal = find(&g, B, "Memnite");
    let corpse = g.player(A).graveyard[0];
    let shock = g.player(A).graveyard[1];
    let dead = g.player(B).graveyard[0];
    match spell {
        "Overwhelming Intellect"
        | "Rethink"
        | "Reinterpret"
        | "Reroute"
        | "Rites of Refusal"
        | "Spell Shrivel"
        | "Void Shatter"
        | "Swerve" => return response(g, spell, card),
        "Resounding Silence" | "Restrain" | "Warning" | "Spinal Embrace" | "Teleport" => {
            return combat(g, spell, card, foe, fly)
        }
        "Wheel of Fate" => return wheel(g, card),
        "Thassa's Intervention" => response(g.clone(), spell, card),
        "Sacrifice" | "Metamorphosis" => {
            let victim = find(&g, A, "Rumbling Baloth");
            let c = Choices {
                sacrifice: vec![victim],
                ..Default::default()
            };
            cast(&mut g, card, c);
            moved(&g, victim, Graveyard);
            let pool = &g.player(A).pool;
            if spell == "Sacrifice" {
                assert_eq!(pool.counts(), [0, 0, 4, 0, 0, 0]);
            } else {
                assert_eq!(pool.counts(), [0, 0, 0, 0, 5, 0]);
                assert_eq!(pool.free_counts(), [0; 6]);
            }
            let follow = g.player(A).hand[0];
            let cast_id = cast(&mut g, follow, Choices::default());
            moved(&g, cast_id, Battlefield);
            assert_eq!(g.player(A).pool.total(), 1);
            return;
        }
        _ => (),
    }

    let bear = match spell {
        "Severed Strands" | "Volcanic Torrent" => add(&mut g, A, dead, Battlefield),
        _ => find(&g, A, "Runeclaw Bear"),
    };
    let mut helper = None;
    let mut source = bear;
    let mut c = Choices::default();
    let pair = |x, y| vec![vec![Object(x)], vec![Object(y)]];
    match spell {
        "Memory's Journey" => {
            c.targets = vec![vec![Player(A)], vec![Object(corpse), Object(shock)]]
        }
        "Midnight Ritual" => {
            let second = add(&mut g, A, dead, Graveyard);
            c.x = 2;
            c.targets = vec![vec![Object(corpse), Object(second)]];
            helper = Some(second);
        }
        "Mnemonic Betrayal" => helper = Some(add(&mut g, B, fly, Graveyard)),
        "Morgue Burst" | "Vengeful Rebirth" => {
            c.targets = vec![vec![Object(corpse)], vec![Player(B)]]
        }
        "Mutiny" => c.targets = pair(fly, foe),
        "Not Dead After All" | "Rabid Attack" | "Smoke Spirits' Aid" => {
            helper = Some(add(&mut g, A, shock, Hand));
            let rock = find(&g, A, "Memnite");
            c.targets = match spell {
                "Rabid Attack" => vec![vec![Object(bear), Object(rock)]],
                "Smoke Spirits' Aid" => {
                    c.x = 2;
                    vec![vec![Object(bear), Object(fly)]]
                }
                _ => vec![vec![Object(bear)]],
            }
        }
        "Orim's Thunder" | "Ruinous Intrusion" => {
            let strix = g.create_card(B, db.get("Tidehollow Strix").unwrap(), Battlefield);
            helper = Some(strix);
            c.kicked = spell == "Orim's Thunder";
            c.targets = pair(strix, if c.kicked { foe } else { bear });
        }
        "Perfect Intimidation" => {
            std::sync::Arc::make_mut(&mut g.objects[foe.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 2);
            c.modes = vec![0, 1];
            c.targets = vec![vec![Player(B)], vec![Object(foe)]];
        }
        "Processor Assault" => {
            let ex = g.player(B).exile[0];
            c.cost_picks = vec![vec![ex]];
            helper = Some(ex);
            c.targets = vec![vec![Object(foe)]]
        }
        "Procrastinate" => {
            c.x = 2;
            c.targets = vec![vec![Object(foe)]];
        }
        "Pyretic Rebirth" => c.targets = pair(corpse, foe),
        "Ram Through" => {
            source = g.create_card(A, db.get("Colossal Dreadmaw").unwrap(), Battlefield);
            c.targets = pair(source, fly);
        }
        "Recurring Insight" => c.targets = vec![vec![Player(B)]],
        "Righteous Fury" => {
            for id in [foe, bear] {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            }
        }
        "Sanguine Sacrament" => c.x = 3,
        "Scour the Desert" => c.targets = vec![vec![Object(g.player(A).graveyard[2])]],
        "Seize Opportunity" => {
            let mut other = g.clone();
            let top = *other.player(A).library.last().unwrap();
            let second = other.player(A).library[other.player(A).library.len() - 2];
            cast(
                &mut other,
                card,
                Choices {
                    modes: vec![0],
                    ..Default::default()
                },
            );
            let ex = moved(&other, top, Exile);
            let ex2 = moved(&other, second, Exile);
            assert!(available(&other, ex) && available(&other, ex2));
            next_main(&mut other);
            next_main(&mut other);
            assert!(available(&other, ex) && available(&other, ex2));
            next_main(&mut other);
            next_main(&mut other);
            assert!(!available(&other, ex) && !available(&other, ex2));
            c.modes = vec![1];
            c.targets = vec![vec![Object(bear), Object(fly)]];
        }
        "Self-Destruct" => {
            // A creature recipient has its own, different power. The second hit
            // must still use the original source, not the second target slot.
            let mut duel = g.clone();
            cast(&mut duel, card, Choices::targets(pair(bear, foe)));
            assert_eq!(duel.obj(foe).damage, 2);
            assert!(duel.is_on_battlefield(foe));
            moved(&duel, bear, Graveyard);
            c.targets = vec![vec![Object(bear)], vec![Player(B)]];
        }
        "Severed Strands" => {
            c.sacrifice = vec![bear];
            c.targets = vec![vec![Object(foe)]]
        }
        "Sparkmage's Gambit" | "Stall for Time" => {
            c.kicked = spell == "Stall for Time";
            c.targets = vec![vec![Object(foe), Object(fly)]];
        }
        "Spelltwine" => {
            let second = g.player(B).graveyard[1];
            helper = Some(second);
            c.targets = pair(shock, second)
        }
        "Spinning Wheel Kick" => {
            c.x = 2;
            c.targets = vec![vec![Object(bear)], vec![Object(foe), Object(fly)]]
        }
        "Stealth Mission" => c.targets = vec![vec![Object(bear)]],
        "Suffer the Past" => {
            let second = add(&mut g, B, fly, Graveyard);
            c.x = 2;
            c.targets = vec![vec![Object(dead), Object(second)]];
            helper = Some(second)
        }
        "Thassa's Intervention" => {
            c.modes = vec![0];
            c.x = 3
        }
        "Volcanic Torrent" => helper = Some(add(&mut g, A, fly, Library)),
        "Volcanic Vision" => c.targets = vec![vec![Object(shock)]],
        "Wanderwine Farewell" => {
            g.create_card(A, db.get("Merfolk Looter").unwrap(), Battlefield);
            c.targets = vec![vec![Object(foe), Object(fly)]];
            c.tap_to_pay = vec![bear];
        }
        "Weird Harvest" => c.x = 2,
        "Windswift Slice" => {
            source = add(&mut g, A, foe, Battlefield);
            c.targets = pair(source, fly);
        }
        "Wing Puncture" | "Troll Negotiations" => c.targets = pair(bear, fly),
        "Word of Blasting" => {
            let wall = find(&g, B, "Wall of Wood");
            helper = Some(wall);
            c.targets = vec![vec![Object(wall)]]
        }
        "Multani's Decree" | "Paraselene" => helper = Some(find(&g, B, "Glorious Anthem")),
        "Phyrexian Rebirth" | "Praetor's Counsel" | "Reign of the Pit" | "Wisdom of Ages" => (),
        "Nature's Way" | "Punishing Punch" | "Quarrel" | "Rabid Gnaw" | "Rocky Rebuke"
        | "Run Over" | "Spoils of the Hunt" | "Stew the Coneys" | "Super Combo"
        | "Sylvan Smite" | "Tail Slash" | "Tenderize" | "Venom Blast" => {
            match spell {
                "Punishing Punch" => {
                    add(&mut g, A, dead, Graveyard);
                }
                "Run Over" => {
                    let mut def = g.obj(bear).card.clone();
                    std::sync::Arc::make_mut(&mut def)
                        .types
                        .subtypes
                        .push("Mount".into());
                    source = g.create_card(A, def, Battlefield);
                }
                "Spoils of the Hunt" => {
                    let treasure =
                        g.create_card(A, db.token("c_a_treasure_sac").unwrap(), Battlefield);
                    g.refresh();
                    let make = Action::ActivateMana {
                        source: treasure,
                        index: 0,
                        color: Some(mtg_engine::mana::Color::G),
                    };
                    submit(&mut g, make);
                    assert_eq!(g.player(A).pool.total(), 1);
                }
                "Super Combo" => c.times = 1,
                "Sylvan Smite" => g.first_player = B,
                _ => (),
            }
            c.targets = pair(source, foe);
        }
        _ => panic!("{spell}"),
    }
    g.refresh();
    let old_rock = if spell == "Phyrexian Rebirth" {
        Some(find(&g, A, "Memnite"))
    } else {
        None
    };
    let grave = g.player(A).graveyard.clone();
    let enemy_hand = g.player(B).hand.clone();
    let top: Vec<_> = g.player(A).library.iter().copied().rev().collect();
    if spell == "Processor Assault" {
        let mut reject = g.clone();
        let mut invalid = c.clone();
        invalid.cost_picks = vec![vec![corpse]];
        assert!(reject
            .submit(
                A,
                Action::Cast {
                    card,
                    choices: invalid
                }
            )
            .is_err());
        assert!(reject.stack.is_empty() && reject.player(B).exile.contains(&helper.unwrap()));
    }
    if spell == "Suffer the Past" {
        let mut mixed = g.clone();
        let mut invalid = c.clone();
        invalid.targets = vec![vec![Object(dead), Object(corpse)]];
        assert!(mixed
            .submit(
                A,
                Action::Cast {
                    card,
                    choices: invalid
                }
            )
            .is_err());
        assert!(
            mixed.player(A).graveyard.contains(&corpse)
                && mixed.player(B).graveyard.contains(&dead)
        );
    }
    let paid = cast(&mut g, card, c);
    let a = g.player(A);
    let b = g.player(B);
    let life = (a.life, b.life);
    let damage = g.obj(foe).damage;
    let gone = |id, z| {
        moved(&g, id, z);
    };
    let aux = || helper.unwrap();
    let tapped = || {
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
            .count()
    };
    let plus = |id| {
        g.obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let stun = |id| {
        g.obj(id)
            .counters
            .get(&CounterKind::Named("STUN".into()))
            .copied()
            .unwrap_or(0)
    };
    match spell {
        "Memory's Journey" => {
            gone(corpse, Library);
            gone(shock, Library);
            let flash = moved(&g, paid, Graveyard);
            cast(
                &mut g,
                flash,
                Choices {
                    targets: vec![vec![Player(B)], vec![Object(dead)]],
                    flashback: true,
                    ..Default::default()
                },
            );
            moved(&g, dead, Library);
            moved(&g, g.obj(flash).moved_to.unwrap(), Exile);
        }
        "Midnight Ritual" => {
            gone(corpse, Exile);
            gone(aux(), Exile);
            tokens(&g, "Zombie", 2, (2, 2));
        }
        "Mnemonic Betrayal" => {
            gone(paid, Exile);
            let ex = moved(&g, dead, Exile);
            let left = moved(&g, aux(), Exile);
            assert!(available(&g, ex) && available(&g, left));
            let action = g
                .legal_actions_of_card(A, ex)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut g, action);
            until(&mut g, "", settled);
            let entered = moved(&g, g.obj(ex).moved_to.unwrap(), Battlefield);
            assert_eq!((g.obj(entered).controller, g.obj(entered).owner), (A, B));
            next_main(&mut g);
            moved(&g, left, Graveyard);
            assert!(g.is_on_battlefield(entered));
        }
        "Morgue Burst" | "Vengeful Rebirth" => {
            gone(corpse, Hand);
            assert_eq!(b.life, 38);
            if spell == "Vengeful Rebirth" {
                gone(paid, Exile)
            }
        }
        "Multani's Decree" | "Paraselene" => {
            gone(aux(), Graveyard);
            assert_eq!(a.life, if spell == "Paraselene" { 41 } else { 42 });
            assert!(g.is_on_battlefield(foe));
        }
        "Mutiny" | "Quarrel" | "Rocky Rebuke" | "Tail Slash" | "Tenderize" => assert_eq!(damage, 2),
        "Nature's Way" => {
            assert_eq!(damage, 2);
            assert!(kw(&g, bear, Keyword::Vigilance) && kw(&g, bear, Keyword::Trample));
            next_main(&mut g);
            assert!(!kw(&g, bear, Keyword::Vigilance) && !kw(&g, bear, Keyword::Trample));
        }
        "Not Dead After All" | "Rabid Attack" | "Smoke Spirits' Aid" => {
            let target = if spell == "Smoke Spirits' Aid" {
                fly
            } else {
                bear
            };
            if spell == "Rabid Attack" {
                assert_eq!(pt(&g, bear), (3, 2));
                assert_eq!(pt(&g, find(&g, A, "Memnite")), (2, 1));
            }
            if spell == "Smoke Spirits' Aid" {
                let auras = tokens(&g, "Aura", 2, (0, 0));
                for host in [bear, fly] {
                    assert!(auras.iter().any(|&id| g.obj(id).attached_to == Some(host)));
                }
            }
            cast(&mut g, aux(), Choices::targets(vec![vec![Object(target)]]));
            let dead = if spell == "Not Dead After All" {
                g.obj(target).moved_to.unwrap()
            } else {
                moved(&g, target, Graveyard)
            };
            match spell {
                "Rabid Attack" => {
                    moved(&g, top[0], Hand);
                }
                "Smoke Spirits' Aid" => {
                    assert_eq!(g.player(B).life, 39);
                    tokens(&g, "Treasure", 1, (0, 0));
                }
                _ => {
                    let returned = moved(&g, dead, Battlefield);
                    assert!(g.obj(returned).tapped);
                    let aura = tokens(&g, "Role", 1, (0, 0))[0];
                    assert_eq!(g.obj(aura).attached_to, Some(returned));
                    assert_eq!(pt(&g, returned), (3, 3));
                }
            }
        }
        "Orim's Thunder" => {
            gone(aux(), Graveyard);
            assert_eq!(damage, 2)
        }
        "Perfect Intimidation" => {
            for id in enemy_hand {
                gone(id, Exile)
            }
            assert!(g.obj(foe).counters.is_empty())
        }
        "Phyrexian Rebirth" => {
            for id in [bear, old_rock.unwrap(), foe, fly, metal] {
                gone(id, Graveyard)
            }
            tokens(&g, "Horror", 1, (5, 5));
        }
        "Praetor's Counsel" | "Wisdom of Ages" => {
            for id in grave {
                if spell == "Praetor's Counsel" || g.obj(id).card.name == "Shock" {
                    gone(id, Hand)
                } else {
                    assert!(a.graveyard.contains(&id))
                }
            }
            gone(paid, Exile);
            assert_eq!(g.hand_size_limit(A), None);
            assert_eq!(g.hand_size_limit(B), Some(7));
            next_main(&mut g);
            assert_eq!(g.hand_size_limit(A), None);
        }
        "Processor Assault" => {
            gone(aux(), Graveyard);
            gone(foe, Graveyard)
        }
        "Procrastinate" => {
            assert!(g.obj(foe).tapped);
            assert_eq!(stun(foe), 4);
            next_main(&mut g);
            assert!(g.obj(foe).tapped);
            assert_eq!(
                g.obj(foe).counters.get(&CounterKind::Named("STUN".into())),
                Some(&3)
            );
        }
        "Punishing Punch" => {
            assert_eq!(tapped(), 1);
            gone(foe, Graveyard);
        }
        "Pyretic Rebirth" => {
            gone(corpse, Hand);
            assert_eq!(damage, 2)
        }
        "Rabid Gnaw" | "Spoils of the Hunt" => {
            assert_eq!(pt(&g, bear), (3, 2));
            assert_eq!(damage, 3)
        }
        "Ram Through" => {
            gone(fly, Graveyard);
            assert_eq!(b.life, 36)
        }
        "Recurring Insight" => {
            let ex = moved(&g, paid, Exile);
            assert_eq!(a.hand.len(), enemy_hand.len());
            next_main(&mut g);
            let n = g.player(B).hand.len().min(7);
            let t = g.turn;
            until(&mut g, spell, |g| {
                g.turn > t && g.step == Step::Main1 && settled(g)
            });
            moved(&g, g.obj(ex).moved_to.unwrap(), Graveyard);
            assert_eq!(g.player(A).hand.len(), enemy_hand.len() + n + 1);
        }
        "Reign of the Pit" => {
            gone(bear, Graveyard);
            gone(foe, Graveyard);
            assert!(kw(&g, tokens(&g, "Demon", 1, (6, 6))[0], Keyword::Flying))
        }
        "Righteous Fury" => {
            gone(foe, Graveyard);
            gone(bear, Graveyard);
            assert!(g.is_on_battlefield(fly));
            assert_eq!(a.life, 44);
        }
        "Ruinous Intrusion" => {
            gone(aux(), Exile);
            assert_eq!(plus(bear), 2)
        }
        "Run Over" => {
            assert_eq!(damage, 2);
            assert_eq!(tapped(), 1)
        }
        "Sanguine Sacrament" => {
            assert_eq!(a.life, 46);
            assert_eq!(moved(&g, paid, Library), a.library[0])
        }
        "Scour the Desert" => {
            gone(grave[2], Exile);
            for id in tokens(&g, "Bird", 4, (1, 1)) {
                assert!(kw(&g, id, Keyword::Flying))
            }
        }
        "Seize Opportunity" => {
            for id in [bear, fly] {
                assert_eq!(pt(&g, id), (4, 3))
            }
            next_main(&mut g);
            for id in [bear, fly] {
                assert_eq!(pt(&g, id), (2, 2))
            }
        }
        "Self-Destruct" => {
            assert_eq!(b.life, 38);
            gone(bear, Graveyard);
        }
        "Severed Strands" => {
            gone(bear, Graveyard);
            gone(foe, Graveyard);
            assert_eq!(a.life, 42)
        }
        "Sparkmage's Gambit" => {
            for id in [foe, fly] {
                assert_eq!(g.obj(id).damage, 1);
            }
            attack(&mut g, &[bear], B);
            until(&mut g, "", |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let Decision::DeclareBlockers { candidates, .. } = g.pending() else {
                unreachable!()
            };
            assert!(
                candidates.contains(&metal)
                    && !candidates.contains(&foe)
                    && !candidates.contains(&fly),
                "{candidates:?}"
            );
        }
        "Spelltwine" => {
            for id in [shock, aux(), paid] {
                gone(id, Exile)
            }
            assert_eq!(b.life, 36)
        }
        "Spinning Wheel Kick" => {
            gone(fly, Graveyard);
            assert_eq!(damage, 2)
        }
        "Stall for Time" => {
            for id in [foe, fly] {
                assert!(g.obj(id).tapped);
                assert_eq!(stun(id), 1)
            }
            gone(top[0], Hand)
        }
        "Stealth Mission" => {
            assert_eq!(plus(bear), 2);
            assert!(!g.can_block(foe, bear))
        }
        "Stew the Coneys" => {
            assert_eq!(damage, 2);
            tokens(&g, "Food", 1, (0, 0));
        }
        "Suffer the Past" => {
            gone(dead, Exile);
            gone(aux(), Exile);
            assert_eq!(life, (42, 38))
        }
        "Super Combo" => {
            gone(foe, Graveyard);
            assert_eq!(tapped(), 4)
        }
        "Sylvan Smite" => {
            assert_eq!(plus(bear), 1);
            assert_eq!(damage, 3)
        }
        "Thassa's Intervention" => {
            assert_eq!(a.hand.len(), 2);
            assert_eq!(
                top[..3]
                    .iter()
                    .filter(|&&id| g.obj(id).moved_to.is_some_and(|x| a.hand.contains(&x)))
                    .count(),
                2
            );
        }
        "Troll Negotiations" => {
            gone(fly, Graveyard);
            assert_eq!(plus(bear), 2);
            assert_eq!(g.obj(bear).damage, 2)
        }
        "Venom Blast" => {
            gone(foe, Graveyard);
            assert_eq!(plus(bear), 2);
            assert_eq!(g.obj(bear).damage, 0)
        }
        "Volcanic Torrent" => {
            moved(
                &g,
                g.obj(aux())
                    .moved_to
                    .and_then(|id| g.obj(id).moved_to)
                    .unwrap(),
                Battlefield,
            );
            assert_eq!(damage, 2);
            gone(fly, Graveyard);
            gone(metal, Graveyard);
            assert_eq!(g.obj(bear).damage, 0)
        }
        "Volcanic Vision" => {
            gone(shock, Hand);
            gone(paid, Exile);
            gone(metal, Graveyard);
            assert_eq!((damage, g.obj(fly).damage, g.obj(bear).damage), (1, 1, 0))
        }
        "Wanderwine Farewell" => {
            gone(foe, Hand);
            gone(fly, Hand);
            assert!(g.obj(bear).tapped);
            tokens(&g, "Merfolk", 2, (1, 1));
        }
        "Weird Harvest" => {
            assert_eq!((a.hand.len(), b.hand.len()), (2, 4));
            assert_eq!((a.library.len(), b.library.len()), (23, 23));
        }
        "Windswift Slice" => {
            gone(fly, Graveyard);
            tokens(&g, "Elf", 2, (1, 1));
        }
        "Wing Puncture" => gone(fly, Graveyard),
        "Word of Blasting" => {
            gone(aux(), Graveyard);
            assert_eq!(b.life, 39)
        }
        _ => panic!("missing assertions {spell}"),
    }
}
