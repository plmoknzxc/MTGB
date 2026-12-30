use mtg_engine::{decision::Purpose, scenario, Action, CardDb, Decision, Game, PlayerId};
use mtgb_sa::Printing;
use serde_json::json;
const A: PlayerId = PlayerId(0);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

// Independent positive and negative witnesses for each disjunct.
fn examples(filter: &str) -> (Vec<&'static str>, &'static str) {
    match filter {
        "any" => (vec!["Module Bear", "Forest", "Shock"], ""),
        "Card.Colorless" => (vec!["Forest", "Module Relic"], "Window Green"),
        "Card.Green" => (vec!["Window Green", "Module Multi"], "Forest"),
        "Card.Human" => (vec!["Window White"], "Window Elf"),
        "Artifact" => (vec!["Module Relic", "Module Rider"], "Window Green"),
        "Land" => (vec!["Forest", "Island"], "Module Relic"),
        "Creature" => (vec!["Module Bear", "Module Rider"], "Module Relic"),
        "Creature.powerLE2" => (vec!["Yard Three", "Module Bear"], "Yard Four"),
        "Creature.Mount,Land.Plains" => (vec!["Dig Tribes", "Plains"], "Island"),
        "Card.nonCreature+nonLand" => {
            (vec!["Shock", "Module Rite", "Module Relic"], "Module Rider")
        }
        "Artifact,Enchantment" => (vec!["Module Relic", "Module Rite"], "Forest"),
        "Creature,Enchantment" => (vec!["Window Elf", "Module Rite"], "Module Relic"),
        "Instant,Sorcery" => (vec!["Shock", "Stone Rain"], "Module Rite"),
        "Creature,Land" => (vec!["Module Bear", "Forest"], "Module Relic"),
        "Enchantment,Land" => (vec!["Module Rite", "Forest"], "Module Relic"),
        "Artifact,Creature,Land" => (vec!["Module Relic", "Forest", "Module Bear"], "Module Rite"),
        "Artifact,Pirate" => (vec!["Module Relic", "Dig Tribes"], "Module Bear"),
        "Dinosaur,Land" | "Card.Mutant,Card.Ninja,Card.Turtle,Card.Land" => {
            (vec!["Dig Tribes", "Forest"], "Module Bear")
        }
        "Permanent.Snow" => (vec!["Dig Snow", "Snow-Covered Island"], "Island"),
        "Goblin,Swamp,Mountain" => (vec!["Limited Goblin", "Swamp", "Mountain"], "Island"),
        "Elf,Swamp,Forest" => (vec!["Window Elf", "Forest", "Swamp"], "Island"),
        "Elemental,Island,Mountain" => (vec!["Dig Tribes", "Island", "Mountain"], "Forest"),
        "Kithkin,Forest,Plains" => (vec!["Dig Tribes", "Forest", "Plains"], "Island"),
        "Merfolk,Plains,Island" => (vec!["Dig Tribes", "Plains", "Island"], "Mountain"),
        other => panic!("{other}"),
    }
}

pub fn verify(db: &mut CardDb, p: &Printing) {
    let c = p.chain.unwrap();
    let (event, n, k) = c.ops[0];
    let (dest, optional, visibility) = c.ops[1];
    let (n, k) = (n as usize, k as usize);
    let (yes, no) = examples(c.target.strip_prefix("Dig:").unwrap());
    for side in [0, 1] {
        let mut lands = vec![];
        for cost in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
            if let Ok(count) = cost.parse::<usize>() {
                lands.extend(vec!["Forest"; count]);
            } else {
                lands.push(match cost.as_bytes()[side.min(cost.len() - 1)] {
                    b'W' => "Plains",
                    b'U' => "Island",
                    b'B' => "Swamp",
                    b'R' => "Mountain",
                    b'G' => "Forest",
                    _ => panic!("mana"),
                });
            }
        }
        for len in (0..=n).chain([n + 3]) {
            let mut library: Vec<_> = yes.iter().copied().cycle().take(len).collect();
            if no != "" && len == n && side == 0 {
                library.fill(no)
            }
            if no != "" && len > n && side == 1 {
                library[3] = no;
            }
            let state=serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":[p.name],"library":library,"battlefield":lands},
                {"hand":[],"library":["Island","Forest"]}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(db, &state).unwrap();
            let src = g.player(A).hand[0];
            let act = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            let mut short = g.clone();
            let land = g.battlefield[0];
            std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
            assert!(short.submit(A, act.clone()).is_err());
            g.submit(A, act).unwrap();
            if event == "entry" {
                pass(&mut g);
                pass(&mut g);
            }
            assert_eq!(g.stack.len(), 1);
            let before = g.player(A).library.clone();
            let top: Vec<_> = before.iter().rev().copied().take(n).collect();
            let fits: Vec<_> = top
                .iter()
                .copied()
                .filter(|&id| yes.contains(&g.obj(id).card.name.as_str()))
                .collect();
            let high = k.min(fits.len());
            let low = if optional == 1 { 0 } else { high };
            pass(&mut g);
            let Decision::Priority { player } = g.pending() else {
                panic!()
            };
            let events = g.submit(player, Action::Pass).unwrap();
            let reveals: Vec<_> = events
                .iter()
                .filter_map(|e| {
                    if let mtg_engine::Event::Revealed { cards, .. } = e {
                        Some(cards.clone())
                    } else {
                        None
                    }
                })
                .flatten()
                .collect();
            assert_eq!(reveals, if visibility == 2 { top.clone() } else { vec![] });
            let asking = matches!(g.pending(), Decision::PickCards { .. });
            if let Decision::PickCards {
                player: A,
                options,
                purpose: Purpose::Dig,
                min,
                max,
                ..
            } = g.pending()
            {
                assert_eq!(g.pending_looked(), top);
                assert_eq!(options, fits);
                assert_eq!((min, max), (low, high));
                for invalid in [vec![src], vec![top[0]; 2], top.clone(), vec![]] {
                    if invalid.len() >= low
                        && invalid.len() <= high
                        && invalid.iter().all(|v| fits.contains(v))
                        && invalid.first() != invalid.get(1)
                    {
                        continue;
                    }
                    if invalid.is_empty() && low == 0 {
                        continue;
                    }
                    assert!(g
                        .clone()
                        .submit(A, Action::PickCards { cards: invalid })
                        .is_err());
                }
            } else {
                assert!(len == 0 || (optional == 0 && len <= k));
            }
            for mask in 0usize..1 << fits.len() {
                let count = mask.count_ones() as usize;
                if !(low..=high).contains(&count) {
                    continue;
                }
                let mut branch = g.clone();
                let chosen: Vec<_> = fits
                    .iter()
                    .enumerate()
                    .rev()
                    .filter_map(|(i, &id)| (mask & (1 << i) != 0).then_some(id))
                    .collect();
                if asking {
                    let events = branch
                        .submit(
                            A,
                            Action::PickCards {
                                cards: chosen.clone(),
                            },
                        )
                        .unwrap();
                    let shown: Vec<_> = events
                        .iter()
                        .filter_map(|e| {
                            if let mtg_engine::Event::Revealed { cards, .. } = e {
                                Some(cards.clone())
                            } else {
                                None
                            }
                        })
                        .flatten()
                        .collect();
                    assert_eq!(
                        shown,
                        if visibility == 1 {
                            chosen.clone()
                        } else {
                            vec![]
                        }
                    );
                }
                let mut rest: Vec<_> = top
                    .iter()
                    .copied()
                    .filter(|i| !chosen.contains(i))
                    .collect();
                if dest == "Bottom" && rest.len() > 1 {
                    let Decision::Arrange {
                        player: A,
                        purpose: Purpose::LibraryOrder,
                        cards,
                        ..
                    } = branch.pending()
                    else {
                        panic!()
                    };
                    assert_eq!(cards, rest);
                    assert!(branch
                        .clone()
                        .submit(
                            A,
                            Action::Arrange {
                                piles: vec![vec![rest[0]; rest.len()]]
                            }
                        )
                        .is_err());
                    rest.rotate_left(1);
                    branch
                        .submit(
                            A,
                            Action::Arrange {
                                piles: vec![rest.clone()],
                            },
                        )
                        .unwrap();
                    rest.reverse();
                }
                assert!(
                    matches!(branch.pending(), Decision::Priority { .. })
                        && branch.stack.is_empty()
                );
                let a = branch.player(A);
                let prior = |&i| branch.obj(i).moved_from.unwrap_or(i);
                assert_eq!(a.hand.len(), count);
                assert!(a.hand.iter().map(prior).all(|i| chosen.contains(&i)));
                let yard: Vec<_> = a
                    .graveyard
                    .iter()
                    .map(prior)
                    .filter(|i| top.contains(i))
                    .collect();
                if dest == "Mill" {
                    assert_eq!(yard.len(), rest.len());
                    assert!(rest.iter().all(|i| yard.contains(i)));
                    rest.clear();
                } else {
                    assert!(yard.is_empty());
                }
                assert_eq!(&a.library[rest.len()..], &before[..len - top.len()]);
                let bottom: Vec<_> = a.library.iter().take(rest.len()).map(prior).collect();
                if dest == "Random" {
                    assert!(rest.iter().all(|i| bottom.contains(i)))
                } else {
                    assert_eq!(bottom, rest);
                }
            }
        }
    }
}
