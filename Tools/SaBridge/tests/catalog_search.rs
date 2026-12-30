mod support;
#[path="support/search_wave.rs"]
mod search_wave;

use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Zone};
use serde_json::json;

use mtgb_sa::*;
const A: PlayerId = PlayerId(0);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("expected priority {:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

// Independent from SA's type filter. Include a typed dual, a snow dual, a
// shockland, an untyped dual and a basic with no basic land type.
fn eligible(rule: &str, name: &str) -> bool {
    let types: &[&str] = match name {
        "Plains" => &["Plains", "basic land"],
        "Island" => &["Island", "basic land"],
        "Swamp" => &["Swamp", "basic land"],
        "Mountain" => &["Mountain", "basic land"],
        "Forest" => &["Forest", "basic land"],
        "Wastes" => &["basic land"],
        "Tundra" => &["Plains", "Island"],
        "Highland Forest" => &["Mountain", "Forest", "snow land"],
        "Breeding Pool" => &["Forest", "Island"],
        "Snow-Covered Island" => &["Island", "snow land", "basic land"],
        _ => &[],
    };
    if rule.contains("a basic land type") { return types.iter().any(|t|matches!(*t,"Plains"|"Island"|"Swamp"|"Mountain"|"Forest")); }
    types.iter().any(|t| rule.contains(t))
}

#[test]
fn every_land_search_pays_filters_moves_and_shuffles() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let library = [
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
        "Wastes",
        "Tundra",
        "Highland Forest",
        "Breeding Pool",
        "Snow-Covered Island",
        "Tranquil Cove",
        "Sol Ring",
        "Forest",
        "Runeclaw Bear",
    ];
    let mut tested = 0;
    for p in CARDS.iter().filter(|p| {
        // Opponent replacement searches, including the tapped/untapped result, run in land_wave.
        // Creature searches from the Garruk emblem and six Apostles are covered in classic.rs.
        !p.chain.is_some_and(|c|matches!(c.event,"search_wave"|"play_entry") || c.event=="flashback_spell" && c.target.starts_with("library_")) && !matches!(p.name,"Boseiju, Who Endures"|"Sundering Eruption"|"Garruk, Caller of Beasts"|"Shadowborn Apostle") &&
        // Moving an already revealed card (e.g. Druidic Satchel) is not a search.
        p.script.lines().any(|line| {
            line.contains("Origin$ Library | Destination$ Battlefield")
                && !line.split(" | ").any(|field| field == "Defined$ Remembered")
        })
    }) {
        let oracle = p.script.split("Oracle:").nth(1).unwrap();
        let cost = p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("ManaCost:"))
            .unwrap();
        let land = cost == "no cost";
        let mana = if land {
            0
        } else {
            1 + cost
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap()
        };
        let fixture = serde_json::from_value(json!({
            "name":p.zh,
            "players":[{"hand":[p.name],"battlefield":vec!["Forest";mana],"library":library},
                       {"library":["Forest","Forest"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let src = g.player(A).hand[0];
        let play = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{}", p.name));
        g.submit(A, play).unwrap();
        if land {
            let id = g.battlefield[0];
            let tapped = oracle.starts_with("This land enters tapped.") || p.name=="Potential Horizon";
            assert_eq!(g.obj(id).tapped, tapped, "{}", p.name);
            if tapped {
                assert!(g.legal_actions_of_card(A, id).is_empty());
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = false;
            }
            let activate = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap_or_else(|| panic!("no activation {}", p.name));
            g.submit(A, activate).unwrap();
            assert!(
                g.battlefield.is_empty() && g.player(A).graveyard.len() == 1,
                "{}",
                p.name
            );
            assert_eq!(
                g.player(A).life,
                if oracle.contains("Pay 1 life") {
                    19
                } else {
                    20
                }
            );
        } else {
            assert!(g.battlefield.iter().all(|&id| g.obj(id).tapped));
        }
        assert_eq!(g.stack.len(), 1, "{}", p.name);
        pass(&mut g);
        pass(&mut g);
        let granger=p.name=="Yavimaya Granger";
        if granger {
            assert_eq!(g.stack.len(),1);
            pass(&mut g);pass(&mut g);
            g.submit(A,Action::PickOptions{picks:vec![0]}).unwrap();
        }
        let Decision::PickCards {
            player: A,
            purpose: Purpose::Search,
            options,
            min,
            max,
            ..
        } = g.pending()
        else {
            panic!("{} {:?}", p.name, g.pending())
        };
        let before = g.player(A).library.clone();
        let expected: Vec<_> = before
            .iter()
            .copied()
            .filter(|&id| eligible(oracle, &g.obj(id).def.name))
            .collect();
        assert_eq!(options.len(), expected.len(), "{}", p.name);
        assert!(expected.iter().all(|id| options.contains(id)), "{}", p.name);
        assert_eq!(
            (min, max),
            (0, if oracle.contains("two basic") { 2 } else { 1 }),
            "{}",
            p.name
        );
        let illegal = *before.iter().find(|id| !options.contains(id)).unwrap();
        assert!(
            g.clone()
                .submit(
                    A,
                    Action::PickCards {
                        cards: vec![illegal]
                    }
                )
                .is_err(),
            "{}",
            p.name
        );
        let mut variants = vec![vec![]];
        variants.extend(options.iter().map(|&id| vec![id]));
        if max > 1 {
            variants.push(options[..max].to_vec());
        }
        for picks in variants {
            let mut trial = g.clone();
            trial
                .submit(
                    A,
                    Action::PickCards {
                        cards: picks.clone(),
                    },
                )
                .unwrap();
            let shock = picks
                .iter()
                .any(|&id| g.obj(id).def.name == "Breeding Pool");
            if shock {
                let Decision::PickOptions {
                    purpose: Purpose::PayCost,
                    ..
                } = trial.pending()
                else {
                    panic!("{} shock {:?}", p.name, trial.pending())
                };
                trial
                    .submit(A, Action::PickOptions { picks: vec![0] })
                    .unwrap();
                assert_eq!(trial.player(A).life, g.player(A).life - 2);
            }
            assert!(
                matches!(trial.pending(), Decision::Priority { .. }),
                "{} {:?}",
                p.name,
                trial.pending()
            );
            assert_eq!(trial.battlefield.len(), mana + picks.len() + usize::from(granger), "{}", p.name);
            for &id in &picks {
                let new = trial
                    .battlefield
                    .iter()
                    .copied()
                    .find(|&n| trial.obj(n).moved_from == Some(id))
                    .unwrap();
                assert_eq!(trial.obj(new).zone, Zone::Battlefield);
                assert_eq!(
                    trial.obj(new).tapped,
                    oracle.contains("battlefield tapped")
                        || g.obj(id).def.name == "Highland Forest",
                    "{} fetching {}",
                    p.name,
                    g.obj(id).def.name
                );
            }
            let left: Vec<_> = before
                .iter()
                .copied()
                .filter(|id| !picks.contains(id))
                .collect();
            let after = &trial.player(A).library;
            assert_eq!(left.len(), after.len());
            assert!(left.iter().all(|id| after.contains(id)));
            assert_ne!(&left, after, "no shuffle {}", p.name);
        }
        tested += 1;
        support::record(p.name);
    }
    assert!(tested >= 26);
    println!("Checked {tested} search scripts, every eligible land and failed search");
}

#[test]
fn entry_search_to_hand() {
    let mut db = catalog_db(&[
        "Name:Wave Shrine\nManaCost:1\nTypes:Enchantment Shrine",
        "Name:Wave Cave\nManaCost:no cost\nTypes:Land Cave",
        "Name:Sample Gate\nManaCost:no cost\nTypes:Land Gate",
        "Name:Sample Wall\nManaCost:1 U\nTypes:Creature Wall\nPT:0/4\nK:Defender",
        "Name:Sample King\nManaCost:5 R\nTypes:Legendary Creature Goblin\nPT:6/2",
        "Name:Sample Myr\nManaCost:2\nTypes:Artifact Creature Myr\nPT:3/3",
        "Name:Sample Three\nManaCost:3\nTypes:Artifact",
        "Name:Sample Four\nManaCost:4\nTypes:Artifact",
        "Name:Sample Five\nManaCost:5\nTypes:Artifact",
        "Name:Sample Six\nManaCost:6\nTypes:Artifact",
    ]);
    let library = [
        "Island",
        "Snow-Covered Island",
        "Wastes",
        "Tundra",
        "Swamp",
        "Sample Gate",
        "Sample Wall",
        "Sample King",
        "Sample Myr",
        "Sample Three",
        "Sample Four",
        "Sample Five",
        "Sample Six",
        "Shock",
        "Sol Ring",
        "Ornithopter",
        "Arcane Flight",
        "Runeclaw Bear",
        "Island",
    ];
    let mut count = 0;
    for p in CARDS.iter().filter(|p| p.entry_search().is_some() && !p.chain.is_some_and(|c|c.event=="play_entry")) {
        if p.chain.is_some_and(|c| c.event=="search_wave") {
            search_wave::verify(&mut db,p,true);
            support::record(p.name);
            continue;
        }
        let name = p.name;
        let oracle = p.script.split_once("Oracle:").unwrap().1;
        let noun = oracle
            .split_once("search your library for ")
            .unwrap()
            .1
            .split_once(',')
            .unwrap()
            .0;
        let eligible: &[&str] = match noun {
            "a Swamp card" => &["Swamp"],
            "a basic land card" => &["Island", "Snow-Covered Island", "Wastes", "Swamp"],
            "a basic land card or Gate card" => {
                &["Island", "Snow-Covered Island", "Wastes", "Swamp", "Sample Gate"]
            }
            "a creature card with defender" => &["Sample Wall"],
            "a legendary card"
            | "a Goblin card"
            | "a creature card with mana value 6 or greater" => &["Sample King"],
            "a Myr card" | "an artifact card with mana value 2" => &["Sample Myr"],
            "a creature card with power 2 or less" => {
                &["Ornithopter", "Runeclaw Bear", "Sample Wall"]
            }
            "a creature card with toughness 2 or less" => {
                &["Ornithopter", "Runeclaw Bear", "Sample King"]
            }
            "an Aura card" => &["Arcane Flight"],
            "an artifact card with mana value 1 or less" => &["Sol Ring", "Ornithopter"],
            "an artifact card with mana value 3" => &["Sample Three"],
            "an artifact card with mana value 4 or 5" => &["Sample Four", "Sample Five"],
            "an artifact card with mana value 6 or greater" => &["Sample Six"],
            _ => panic!("{name}: {noun}"),
        };
        let field = p.script.lines().nth(1).unwrap()[9..]
            .split_whitespace()
            .flat_map(|x| match x {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect::<Vec<_>>();
        let setup = serde_json::from_value(json!({"name":name,"players":[
             {"hand":[name],"battlefield":field,"library":library},
             {"hand":[if name=="Strixhaven Skycoach" {"Disenchant"} else {"Unsummon"}],"battlefield":["Island","Plains"],"library":["Island","Island"]}],
             "start":{"turn":3,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut game = scenario::build(&mut db, &setup).unwrap();
        let before = game.player(A).library.clone();
        game.submit(A, Action::cast(game.player(A).hand[0], vec![]))
            .unwrap();
        pass(&mut game);
        pass(&mut game);
        assert_eq!(game.stack.len(), 1, "{name}");
        let host = game.stack[0].source;
        assert!(game.battlefield.contains(&host));
        for remove in [false, true] {
            let mut g = game.clone();
            if remove {
                pass(&mut g);
                let b = PlayerId(1);
                g.submit(
                    b,
                    Action::cast(g.player(b).hand[0], vec![mtg_engine::Target::Object(host)]),
                )
                .unwrap();
                pass(&mut g);
                pass(&mut g);
                assert!(!g.battlefield.contains(&host));
            }
            pass(&mut g);
            pass(&mut g);
            if oracle.contains("you may search") {
                assert!(
                    matches!(g.pending(),Decision::PickOptions{player:A,purpose:Purpose::Optional,source:Some(id),..} if id==host),
                    "{name} {:?}",
                    g.pending()
                );
                let mut no = g.clone();
                let events = no
                    .submit(A, Action::PickOptions { picks: vec![1] })
                    .unwrap();
                assert!(!events.iter().any(|e| matches!(
                    e,
                    mtg_engine::Event::Shuffled { .. } | mtg_engine::Event::Revealed { .. }
                )));
                assert_eq!(no.player(A).library, before);
                assert!(matches!(no.pending(), Decision::Priority { .. }));
                g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
            }
            let Decision::PickCards {
                player: A,
                source: Some(src),
                purpose: Purpose::Search,
                options,
                min: 0,
                max: 1,
                ..
            } = g.pending()
            else {
                panic!("{name} {:?}", g.pending())
            };
            assert_eq!(src, host);
            for &id in &before {
                let printed = &g.obj(id).def.name;
                assert_eq!(
                    options.contains(&id),
                    eligible.contains(&printed.as_str()),
                    "{name}: {printed}"
                );
            }
            let wrong = *before.iter().find(|id| !options.contains(id)).unwrap();
            assert!(g
                .clone()
                .submit(A, Action::PickCards { cards: vec![wrong] })
                .is_err());
            for pick in std::iter::once(None).chain(options.iter().copied().map(Some)) {
                let mut trial = g.clone();
                let cards = pick.into_iter().collect::<Vec<_>>();
                let events = trial
                    .submit(
                        A,
                        Action::PickCards {
                            cards: cards.clone(),
                        },
                    )
                    .unwrap();
                assert_eq!(
                    events
                        .iter()
                        .filter(|e| matches!(e, mtg_engine::Event::Shuffled { player: A }))
                        .count(),
                    1,
                    "shuffle {name}"
                );
                let shown = events
                    .iter()
                    .filter_map(|e| {
                        if let mtg_engine::Event::Revealed { player: A, cards } = e {
                            Some(cards)
                        } else {
                            None
                        }
                    })
                    .flatten()
                    .copied()
                    .collect::<Vec<_>>();
                assert_eq!(shown, cards, "reveal {name}");
                let after = trial.player(A);
                assert_eq!(after.library.len() + cards.len(), before.len());
                assert_eq!(after.hand.len(), cards.len() + usize::from(remove && name!="Strixhaven Skycoach"));
                for id in cards {
                    assert!(!after.library.contains(&id));
                    assert!(after
                        .hand
                        .iter()
                        .any(|&h| trial.obj(h).moved_from == Some(id)));
                }
                assert!(matches!(trial.pending(), Decision::Priority { .. }));
            }
        }
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
    println!("Entry search: {count}");
}
