mod support;
#[path = "support/cycling207.rs"]
mod cycling207;

use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Event, Game, PlayerId};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

#[test]
fn pay_discard_respond_draw_or_search() {
    let mut db = catalog_db(cycling207::FIXTURES);
    let library = [
        "Forest",
        "Plains",
        "Swamp",
        "Mountain",
        "Island",
        "Wastes",
        "Tundra",
        "Great Furnace","Memnite","Ornithopter",
        "Runeclaw Bear","Fugitive Wizard",
        "Snow-Covered Island",
    ];
    let mut tested = 0;
    for p in CARDS {
        let branches = p
            .script
            .lines()
            .filter(|line| line.starts_with("K:Cycling:") || line.starts_with("K:TypeCycling:"))
            .collect::<Vec<_>>();
        if branches.is_empty() {
            continue;
        }
        tested += 1;
        if cycling207::verify(&mut db, p.name) {
            assert_eq!(branches.len(), 1);
            continue;
        }
        for (index, line) in branches.iter().enumerate() {
            let cost = line
                .split(':')
                .nth(if line.starts_with("K:Cycling:") { 2 } else { 3 })
                .unwrap();
            let mana = cost
                .split_whitespace()
                .flat_map(|m| match m {
                    "WU" | "W" => vec!["Plains"],
                    "X" => vec!["Forest"],
                    "U" => vec!["Island"],
                    "B" => vec!["Swamp"],
                    "R" => vec!["Mountain"],
                    "G" | "R/G" | "GW" => vec!["Forest"],
                    "BR" | "UB" => vec!["Swamp"],
                    "PayLife<2>" => vec![],
                    n => vec!["Forest"; n.parse().unwrap()],
                })
                .collect::<Vec<_>>();
            let variable = cost.starts_with("X ");
            let extra = match p.name {
                "Rampaging War Mammoth" | "Webstrike Elite" => vec!["Sol Ring"],
                "Choking Tethers" | "Death Pulse" | "Decree of Savagery" | "Deem Worthy" |
                "Naya Sojourners" | "Primal Boost" | "Slice and Dice" | "Sunfire Balm" |
                "Agonasaur Rex" | "Esper Sojourners" | "Decree of Pain" | "Quakefoot Cyclops" => vec!["Runeclaw Bear"],
                "Resounding Silence" => vec!["Runeclaw Bear", "Wind Drake", "Memnite"],
                _ => vec![],
            };
            let build = |db: &mut CardDb, lands: &[&str], life: i32| {
                let mut library = library.to_vec();
                if line.starts_with("K:TypeCycling:Halfling:") {
                    library.push("Cycle Halfling");
                }
                if line.starts_with("K:TypeCycling:Sliver:") {
                    library.push("Sentinel Sliver");
                }
                let fixture=serde_json::from_value(json!({"name":p.zh,
                "players":[{"life":life, "hand":[p.name],"battlefield":lands,"library":library},{"library":vec!["Island";5],"battlefield":extra,"hand":if p.name=="Resounding Scream"{vec!["Island";2]}else{vec![]}}],
                "start":{"turn":2,"active":1,"phase":"main1"}
            })).unwrap();
                let mut g = scenario::build(db, &fixture).unwrap();
                if p.name == "Complicate" {
                    let b = PlayerId(1);
                    let spell = g.create_card(b, db.get("Memnite").unwrap(), mtg_engine::Zone::Hand);
                    g.refresh();
                    g.submit(b, Action::cast(spell, vec![])).unwrap();
                }
                pass(&mut g);
                g
            };
            let mut g = build(&mut db, &mana, 20);
            let silence = p.name == "Resounding Silence";
            let attackers: Vec<_> = g.battlefield.iter().copied()
                .filter(|&id| silence && g.obj(id).controller == PlayerId(1)).take(2).collect();
            if silence {
                assert_eq!(attackers.len(), 2);
                for _ in 0..20 {
                    if matches!(g.pending(), Decision::DeclareAttackers { .. }) { break; }
                    pass(&mut g);
                }
                g.submit(PlayerId(1), Action::DeclareAttackers {
                    attackers: attackers.iter().map(|&id| (id, mtg_engine::Target::Player(A))).collect()
                }).unwrap();
                pass(&mut g);
                assert_eq!(g.pending().player(), Some(A));
            }
            let src = g.player(A).hand[0];
            let action = |game: &Game| {
                game.legal_actions_of_card(A, game.player(A).hand[0])
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index:i, .. } if branches.len()==1 || *i as usize==index))
            };
            if matches!(cost,"R/G"|"BR"|"GW"|"UB"|"WU") {
                let mut red=build(&mut db,&[match cost {"WU"=>"Island","GW"=>"Plains","UB"=>"Island",_=>"Mountain"}],20);
                let alternate=action(&red).expect(p.name);
                red.submit(A,alternate).unwrap();
                pass(&mut red);
                pass(&mut red);
                assert_eq!(red.player(A).hand.len(),1);
                assert!(action(&build(&mut db,&[if cost=="UB"{"Plains"}else if cost=="WU"{"Mountain"}else{"Island"}],20)).is_none());
            }
            if variable {
                let poor=build(&mut db,&mana[1..],20);
                let mut one=action(&poor).expect(p.name);
                if let Action::Activate{choices,..}=&mut one {choices.x=1;}
                assert!(poor.check_action(A,&one).is_err());
            } else if mana.is_empty() {
                assert!(action(&build(&mut db, &[], 1)).is_none());
                assert!(action(&build(&mut db, &[], 2)).is_some());
            } else {
                assert!(
                    action(&build(&mut db, &mana[1..], 20)).is_none(),
                    "{}",
                    p.name
                );
            }
            let mut a = action(&g).unwrap_or_else(|| panic!("{} {cost}", p.name));
            // Glance advertises the first action per source. Opening the card
            // enumerates all branches, each of which must be legal on its own.
            if index == 0 {
                let glance = g.legal_actions_glance(A);
                if !glance.contains(&a) {
                    // A castable instant can be first. Only a legal cast of this
                    // exact card can represent both branches in the summary.
                    let cast = glance.iter().find(|action| matches!(action,
                        Action::Cast { card, .. } if *card == src)).expect(p.name);
                    assert!(g.check_action(A, cast).is_ok());
                }
            }
            if variable {
                if let Action::Activate{choices,..}=&mut a {choices.x=1;}
            }
            assert!(g.check_action(A, &a).is_ok(), "{} {line}", p.name);
            g.submit(A, a.clone()).unwrap();
            assert!(g.check_action(A, &a).is_err());
            if p.name == "Ichor Slick" {
                // Madness replaces the discard above cycling. This fixture has
                // neither the mana nor a target, so SA auto-declines.
                assert_eq!(g.stack.len(), 2);
                assert!(g.player(A).graveyard.is_empty());
                let ex = g.player(A).exile[0];
                assert_eq!(g.obj(ex).moved_from, Some(src));
                pass(&mut g);
                pass(&mut g);
                assert!(g.cast_window().is_none());
                assert!(g.player(A).exile.is_empty());
                assert_eq!(g.obj(g.player(A).graveyard[0]).moved_from, Some(ex));
            } else {
                assert_eq!(g.obj(g.player(A).graveyard[0]).moved_from, Some(src));
            }
            assert_eq!(g.player(A).life, if mana.is_empty() { 18 } else { 20 });
            assert!(g.battlefield.iter().filter(|&&id| g.obj(id).controller==A).all(|&id| g.obj(id).tapped));
            assert!(g.player(A).hand.is_empty());
            if silence {
                use mtg_engine::Target;
                let targets = attackers.iter().copied().map(Target::Object).collect::<Vec<_>>();
                let bystander = *g.battlefield.last().unwrap();
                assert!(matches!(g.pending(), Decision::PickTargets {
                    purpose: Purpose::TriggerTargets, min: 0, max: 2, ..
                }));
                assert!(g.clone().submit(A, Action::PickTargets {
                    targets: vec![Target::Object(bystander)]
                }).is_err());
                g.submit(A, Action::PickTargets { targets }).unwrap();
                assert_eq!(g.stack.len(), 2);
                pass(&mut g);
                pass(&mut g);
                assert!(g.player(A).hand.is_empty());
                assert!(g.battlefield.contains(&bystander));
                let exiled = &g.player(PlayerId(1)).exile;
                assert_eq!(exiled.len(), 2);
                for id in attackers {
                    assert!(exiled.iter().any(|&other| g.obj(other).moved_from == Some(id)));
                }
            }
            if matches!(p.name, "Vizier of Tumbling Sands" | "Fractured Sanity") {
                let land = g.battlefield[0];
                if p.name == "Vizier of Tumbling Sands" {
                    assert!(matches!(g.pending(),Decision::PickTargets{purpose:Purpose::TriggerTargets,..}));
                    g.submit(A, Action::PickTargets { targets: vec![mtg_engine::Target::Object(land)] }).unwrap();
                }
                assert_eq!(g.stack.len(), 2);
                pass(&mut g);
                pass(&mut g);
                assert!(g.player(A).hand.is_empty());
                if p.name == "Vizier of Tumbling Sands" {
                    assert!(!g.obj(land).tapped);
                    assert!(g.battlefield.iter().skip(1).all(|&id| g.obj(id).tapped));
                } else {
                    assert_eq!(g.player(PlayerId(1)).graveyard.len(), 4);
                }
            }
            if matches!(p.name, "Resounding Scream" | "Resounding Thunder" | "Resounding Wave"
                | "Agonasaur Rex" | "Esper Sojourners" | "Decree of Pain" | "Shefet Monitor"
                | "Stir the Sands" | "Drownyard Lurker") || variable {
                use mtg_engine::Target;
                let b=PlayerId(1);
                let last=*g.battlefield.last().unwrap();
                if let Decision::PickTargets{purpose:Purpose::TriggerTargets,..}=g.pending() {
                    let targets=match p.name {
                        "Resounding Scream" | "Resounding Thunder"=>vec![Target::Player(b)],
                        "Resounding Wave"=>vec![Target::Object(g.battlefield[0]),Target::Object(g.battlefield[1])],
                        _=>vec![Target::Object(last)]
                    };
                    g.submit(A,Action::PickTargets{targets}).unwrap();
                }
                assert_eq!(g.stack.len(),2,"{}",p.name);
                for _ in 0..16 {
                    if g.stack.len()==1 && matches!(g.pending(),Decision::Priority{..}){break;}
                    let (player,a)=match g.pending() {
                        Decision::PickCards{options,..}=>(A,Action::PickCards{cards:vec![options[0]]}),
                        _=>scenario::default_answer(&g).unwrap(),
                    };
                    g.submit(player,a).unwrap();
                }
                assert_eq!(g.player(A).hand.len(),if p.name=="Resounding Wave"{2}else{0});
                match p.name {
                    "Resounding Thunder"=>assert_eq!(g.player(b).life,14),
                    "Resounding Scream"=>assert_eq!(g.player(b).graveyard.len(),2),
                    "Resounding Wave"=>assert_eq!(g.battlefield.len(),mana.len()-2),
                    "Shefet Monitor"=>assert_eq!(g.battlefield.len(),mana.len()+1),
                    "Agonasaur Rex"=>assert_eq!(g.card_view(last).power,Some(4)),
                    "Esper Sojourners"=>assert!(g.obj(last).tapped),
                    "Decree of Pain"|"Rampaging War Mammoth"|"Webstrike Elite"=>assert_eq!(g.obj(g.player(b).graveyard[0]).moved_from,Some(last)),
                    _=>{
                        let ty=match p.name {"Shark Typhoon"=>"Shark","Stir the Sands"=>"Zombie","Drownyard Lurker"=>"Spawn","Valor's Flagship"=>"Pilot",_=>unreachable!()};
                        assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).controller==A&&g.obj(id).token&&g.characteristics(id).types.has_subtype(ty)).count(),1)
                    }
                }
            }
            if matches!(p.name,
                "Bant Sojourners" | "Choking Tethers" | "Complicate" | "Death Pulse"
                | "Decree of Savagery" | "Deem Worthy" | "Grixis Sojourners" | "Jund Sojourners"
                | "Krosan Tusker" | "Naya Sojourners" | "Primal Boost" | "Renewed Faith"
                | "Slice and Dice" | "Sunfire Balm" | "Warped Tusker"
            ) {
                check_cycle_trigger(&mut g, p.name);
            }
            if p.name == "Radiant Smite" {
                let life = g.player(A).life;
                assert_eq!(g.stack.len(), 2);
                pass(&mut g);
                pass(&mut g);
                assert_eq!(g.player(A).life, life + 2);
            }
            if matches!(p.name, "Decree of Annihilation" | "Solar Blast") {
                let b = PlayerId(1);
                let life = g.player(b).life;
                let lands: Vec<_> = g.battlefield.iter().copied()
                    .filter(|&id| g.characteristics(id).types.has(mtg_engine::card::CardType::Land)).collect();
                if p.name == "Solar Blast" && matches!(g.pending(), Decision::PickTargets{..}) {
                    g.submit(A, Action::PickTargets{targets:vec![mtg_engine::Target::Player(b)]}).unwrap();
                }
                assert_eq!(g.stack.len(), 2);
                pass(&mut g);
                pass(&mut g);
                if p.name == "Solar Blast" {
                    if let Decision::PickOptions{player,..}=g.pending() {g.submit(player,Action::yes(true)).unwrap();}
                    assert_eq!(g.player(b).life,life-1);
                } else {
                    assert!(!lands.is_empty());
                    assert!(lands.iter().all(|id| !g.battlefield.contains(id)));
                }
            }
            if p.name == "Decree of Justice" {
                // The optional X payment resolves before the cycling draw. All three lands
                // were spent on cycling. Repeat with two additional lands and pay for two Soldiers.
                assert_eq!(g.stack.len(),2);
                let mut funded = g.clone();
                for _ in 0..2 {
                    funded.create_card(A, db.get("Forest").unwrap(), mtg_engine::Zone::Battlefield);
                }
                funded.refresh();
                for branch in [&mut g,&mut funded] {pass(branch);pass(branch);}
                assert!(g.player(A).hand.is_empty());
                assert!(!g.battlefield.iter().any(|&i|g.obj(i).token));
                if matches!(funded.pending(),Decision::PickOptions{purpose:Purpose::PayCost,..}) {
                    funded.submit(A,Action::yes(true)).unwrap();
                }
                assert!(matches!(funded.pending(),Decision::PickNumber{min:0,max:2,..}),"{:?}",funded.pending());
                funded.submit(A,Action::PickNumber{n:2}).unwrap();
                assert_eq!(funded.stack.len(),1);
                assert!(funded.player(A).hand.is_empty());
                let soldiers:Vec<_>=funded.battlefield.iter().copied().filter(|&i|funded.obj(i).token).collect();
                assert_eq!(soldiers.len(),2);
                for i in soldiers {
                    assert!(funded.chars(i).types.has_subtype("Soldier"));
                    assert_eq!((funded.card_view(i).power,funded.card_view(i).toughness),(Some(1),Some(1)));
                }
                pass(&mut funded);
                pass(&mut funded);
                assert_eq!(funded.player(A).hand.len(),1);
            }
            if matches!(p.name, "Magmakin Artillerist" | "Quakefoot Cyclops") {
                let victim=PlayerId(1);
                let life=g.player(victim).life;
                let target=g.battlefield.iter().copied().find(|&id|g.obj(id).card.name=="Runeclaw Bear");
                if p.name=="Quakefoot Cyclops" && matches!(g.pending(),Decision::PickTargets{..}) {
                    g.submit(A,Action::PickTargets{targets:vec![mtg_engine::Target::Object(target.unwrap())]}).unwrap();
                }
                assert_eq!(g.stack.len(),2);
                pass(&mut g);
                pass(&mut g);
                if p.name=="Magmakin Artillerist" {assert_eq!(g.player(victim).life, life-1);}
                else {
                    assert!(target.is_some());
                    // Check an actual block against the cycled and cast versions.
                    crate::field_tests::verify(p.name);
                }
            }
            if p.name=="Yidaro, Wandering Monster" {
                // The first cycling trigger shuffles the discarded card back before the draw.
                assert_eq!(g.stack.len(),2);
                let old = g.player(A).graveyard[0];
                pass(&mut g);
                pass(&mut g);
                assert!(g.player(A).graveyard.is_empty());
                assert!(g.player(A).library.iter().any(|&c| g.obj(c).moved_from==Some(old)));
            }
            assert_eq!(g.stack.len(), 1, "{}", p.name);
            let before_hand = g.player(A).hand.len();
            let before = g.player(A).library.clone();
            pass(&mut g);
            pass(&mut g);
            if line.starts_with("K:Cycling:") {
                assert_eq!(
                    g.obj(g.player(A).hand[before_hand]).moved_from,
                    before.last().copied()
                );
                assert_eq!(g.player(A).library.len(), before.len() - 1);
                continue;
            }
            let Decision::PickCards {
                purpose: Purpose::Search,
                options,
                min: 0,
                max: 1,
                ..
            } = g.pending()
            else {
                panic!("{} {:?}", p.name, g.pending())
            };
            let ty = line.split(':').nth(2).unwrap();
            for &id in &before {
                let expected = match g.obj(id).card.name.as_str() {
                    "Tundra" => matches!(ty, "Island" | "Plains"),
                    "Wastes" => ty == "Basic",
                    "Snow-Covered Island" => matches!(ty, "Basic" | "Island"),
                    "Great Furnace" => ty=="Land.Artifact",
                    "Fugitive Wizard" => ty=="Wizard",
                    "Cycle Halfling" => ty=="Halfling",
                    "Sentinel Sliver" => ty=="Sliver",
                    "Runeclaw Bear"|"Memnite"|"Ornithopter" => false,
                    n => ty == "Basic" || n == ty,
                };
                assert_eq!(
                    options.contains(&id),
                    expected,
                    "{} {}",
                    p.name,
                    g.obj(id).card.name
                );
                if !expected {
                    assert!(g
                        .clone()
                        .submit(A, Action::PickCards { cards: vec![id] })
                        .is_err());
                }
            }
            for choice in options.into_iter().map(Some).chain([None]) {
                let mut game = g.clone();
                let cards = choice.into_iter().collect::<Vec<_>>();
                let events = game
                    .submit(
                        A,
                        Action::PickCards {
                            cards: cards.clone(),
                        },
                    )
                    .unwrap();
                assert!(events
                    .iter()
                    .any(|e| matches!(e, Event::Shuffled { player: A })));
                let revealed: Vec<_> = events
                    .iter()
                    .filter_map(|e| {
                        if let Event::Revealed { player: A, cards } = e {
                            Some(cards.clone())
                        } else {
                            None
                        }
                    })
                    .flatten()
                    .collect();
                assert_eq!(revealed, cards);
                assert_eq!(game.player(A).hand.len(), cards.len());
                if let Some(id) = choice {
                    assert_eq!(game.obj(game.player(A).hand[0]).moved_from, Some(id));
                }
            }
        }
        support::record(p.name);
    }
    assert!(tested > 0);
    println!("Cycling scripts checked: {tested}");
}

#[test]
fn swampwalk_uses_defending_players_land_types() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    for (land, block) in [("Island", true), ("Swamp", false), ("Fetid Pools", false)] {
        let fixture = serde_json::from_value(json!({"name":"swampwalk",
            "players":[{"battlefield":["Street Wraith","Swamp"],"library":["Swamp","Swamp"]},
                       {"battlefield":["Runeclaw Bear",land],"library":["Island","Island"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let g = scenario::build(&mut db, &fixture).unwrap();
        let id = |n: &str| g.objects.iter().find(|o| o.def.name == n).unwrap().id;
        assert_eq!(
            g.can_block(id("Runeclaw Bear"), id("Street Wraith")),
            block,
            "{land}"
        );
    }
}

// These triggers resolve above the cycling activation, before its independent draw.
fn check_cycle_trigger(g: &mut Game, name: &str) {
    use mtg_engine::Target;
    let b = PlayerId(1);
    let last = *g.battlefield.last().unwrap();
    if let Decision::PickTargets { purpose: Purpose::TriggerTargets, options, .. } = g.pending() {
        let choice = match name {
            "Jund Sojourners" => Target::Player(b),
            "Sunfire Balm" => Target::Player(A),
            "Grixis Sojourners" => Target::Object(g.player(A).graveyard[0]),
            "Complicate" => options[0],
            _ => Target::Object(last),
        };
        g.submit(A, Action::PickTargets {targets: vec![choice]}).unwrap();
    }
    assert_eq!(g.stack.len(), if name == "Complicate" { 3 } else { 2 }, "{name}");
    for _ in 0..16 {
        if g.stack.len() == 1 && matches!(g.pending(), Decision::Priority { .. }) {break;}
        let (player, action) = match g.pending() {
            Decision::PickCards { purpose: Purpose::Search, options, .. } => {
                let forest = *options.iter().find(|&&id| g.obj(id).card.name == "Forest").unwrap();
                (A, Action::PickCards { cards: vec![forest] })
            }
            _ => scenario::default_answer(g).unwrap(),
        };
        g.submit(player, action).unwrap_or_else(|e| panic!("{name} {e:?}"));
    }
    assert_eq!(g.player(A).hand.len(), usize::from(name == "Krosan Tusker"), "{name}");
    match name {
        "Bant Sojourners" | "Warped Tusker" => {
            let (kind, power) = if name == "Bant Sojourners" { ("Soldier", 1) } else { ("Spawn", 0) };
            let tokens: Vec<_> = g.battlefield.iter().filter(|&&id| g.obj(id).token).copied().collect();
            assert_eq!(tokens.len(), 1);
            let id = tokens[0];
            assert_eq!(g.obj(id).controller, A);
            assert!(g.characteristics(id).types.has_subtype(kind));
            assert_eq!((g.card_view(id).power, g.card_view(id).toughness), (Some(power), Some(1)));
        }
        "Choking Tethers" => assert!(g.obj(last).tapped),
        "Complicate" => assert_eq!(g.obj(g.player(b).graveyard[0]).card.name, "Memnite"),
        "Death Pulse" | "Decree of Savagery" | "Naya Sojourners" | "Primal Boost" => {
            let pt = match name { "Death Pulse" => 1, "Decree of Savagery" => 6, _ => 3 };
            assert_eq!((g.card_view(last).power, g.card_view(last).toughness), (Some(pt), Some(pt)));
            let counters = match name { "Decree of Savagery" => 4, "Naya Sojourners" => 1, _ => 0 };
            assert_eq!(g.obj(last).counters.values().sum::<i32>(), counters);
        }
        "Deem Worthy" => assert_eq!(g.obj(g.player(b).graveyard[0]).moved_from, Some(last)),
        "Grixis Sojourners" => assert_eq!(g.obj(g.player(A).exile[0]).card.name, name),
        "Jund Sojourners" => assert_eq!(g.player(b).life, 19),
        "Krosan Tusker" => assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Forest"),
        "Renewed Faith" => assert_eq!(g.player(A).life, 22),
        "Slice and Dice" => assert_eq!(g.obj(last).damage, 1),
        "Sunfire Balm" => {
            // Finish the independent draw on a fork and attack with the unblocked 2/2.
            let mut combat = g.clone();
            for _ in 0..20 {
                if matches!(combat.pending(), Decision::DeclareAttackers { .. }) { break; }
                pass(&mut combat);
            }
            combat.submit(b, Action::DeclareAttackers {
                attackers: vec![(last, Target::Player(A))],
            }).unwrap();
            for _ in 0..24 {
                if combat.step == mtg_engine::Step::Main2 { break; }
                let (p, a) = scenario::default_answer(&combat).unwrap();
                combat.submit(p, a).unwrap();
            }
            assert_eq!(combat.step, mtg_engine::Step::Main2);
            assert_eq!(combat.player(A).life, 19);
        }
        _ => unreachable!(),
    }
}
