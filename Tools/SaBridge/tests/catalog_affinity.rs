mod support;

use mtg_engine::{scenario, Action, Decision, PlayerId,Target};
use mtgb_sa::*;
use serde_json::json;

#[test]
fn count_only_matching_permanents_and_preserve_colors() {
    let mut db = catalog_db(&[
        "Name:Green Source\nManaCost:no cost\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ G",
        "Name:Affinity Ally\nManaCost:1\nTypes:Creature Ally\nPT:1/1",
        "Name:Affinity Bird\nManaCost:1\nTypes:Creature Bird\nPT:1/1",
        "Name:Affinity Dalek\nManaCost:1\nTypes:Creature Dalek\nPT:1/1",
        "Name:Affinity Food\nManaCost:1\nTypes:Artifact Food",
        "Name:Affinity Spirit\nManaCost:1\nTypes:Creature Spirit\nPT:1/1",
        "Name:Test Phyrexian\nManaCost:1\nTypes:Creature Phyrexian\nPT:1/1",
        "Name:Affinity Walker\nManaCost:1\nTypes:Planeswalker\nLoyalty:3",
        "Name:Test Vulcan\nManaCost:1\nTypes:Creature Vulcan\nPT:1/1",
        "Name:Test Cat\nManaCost:1\nTypes:Creature Cat\nPT:1/1",
        "Name:Test Lizard\nManaCost:1\nTypes:Creature Lizard\nPT:1/1",
        "Name:Test Item\nManaCost:1\nTypes:Artifact",
        "Name:Test Gear\nManaCost:1\nTypes:Artifact Equipment",
        "Name:Test Shrine\nManaCost:1\nTypes:Enchantment",
        "Name:Test Citizen\nManaCost:W\nTypes:Creature Human Citizen\nPT:1/1",
        "Name:Test Rogue\nManaCost:B\nTypes:Creature Rogue\nPT:1/1",
        "Name:Test Town\nManaCost:no cost\nTypes:Land Town",
        "Name:Affinity Elf\nManaCost:G\nTypes:Creature Elf\nPT:1/1",
        "Name:Affinity Frog\nManaCost:G\nTypes:Creature Frog\nPT:1/1",
        "Name:Affinity Gate\nManaCost:no cost\nTypes:Land Gate",
        "Name:Affinity Knight\nManaCost:W\nTypes:Creature Knight\nPT:1/1",
        "Name:Affinity Sliver\nManaCost:1\nTypes:Creature Sliver\nPT:1/1",
        "Name:Salvo Target\nManaCost:1\nTypes:Creature Construct\nPT:3/5\nK:Indestructible",
    ]);
    let a = PlayerId(0);
    let mut tested = 0;
    for p in CARDS.iter().filter(|p| p.script.contains("\nK:Affinity:")) {
        let oracle = p.script.split_once("Oracle:").unwrap().1;
        let text = oracle.strip_prefix("Affinity for ")
            .or_else(|| oracle.split_once("\\nAffinity for ").map(|(_, tail)| tail))
            .expect("missing printed affinity");
        let subject = text.split([' ', '\\']).next().unwrap();
        let matching = match subject {
            "Allies" => "Affinity Ally",
            "Birds" => "Affinity Bird",
            "Daleks" => "Affinity Dalek",
            "Foods" => "Affinity Food",
            "Spirits" => "Affinity Spirit",
            "artifacts" => "Test Item",
            "artifact" if text.starts_with("artifact creatures") => "Memnite",
            "tokens" => "Test Cat",
            "Equipment" => "Test Gear",
            "snow" if text.starts_with("snow lands") => "Snow-Covered Island",
            "enchantments" => "Test Shrine",
            "creatures" => "Runeclaw Bear",
            "Citizens" => "Test Citizen",
            "Cats"=>"Test Cat",
            "Lizards"=>"Test Lizard",
            "historic" => "Test Item",
            "Vulcans" => "Test Vulcan",
            "outlaws" => "Test Rogue",
            "Towns" => "Test Town",
            "planeswalkers" => "Affinity Walker",
            "Phyrexians" => "Test Phyrexian",
            "Elves" => "Affinity Elf",
            "Frogs" => "Affinity Frog",
            "Gates" => "Affinity Gate",
            "Humans" => "Test Citizen",
            "Knights" => "Affinity Knight",
            "Slivers" => "Affinity Sliver",
            "Plains" => "Plains",
            "Swamps" => "Swamp",
            "Forests" => "Forest",
            "Mountains" => "Mountain",
            "Islands" => "Island",
            _ => panic!("unknown {}", p.name),
        };
        let mut cost = p.script.lines().nth(1).unwrap()[9..].split_whitespace();
        let generic: usize = match cost.next().unwrap() {
            "X" if p.name=="Banquet Guests" => 3,
            n => n.parse().unwrap(),
        };
        let colored: Vec<_> = cost
            .map(|s| match s {
                "W" => "Plains",
                "U" => "Island",
                "B" => "Swamp",
                "R" => "Mountain",
                "G" if matching=="Forest" => "Green Source",
                "G" => "Forest",
                _ => panic!("{} {s}", p.name),
            })
            .collect();
        let filler = if matching == "Forest" {
            "Island"
        } else {
            "Forest"
        };
        let irrelevant = match subject {
            "artifact" => "Test Item",
            "Allies" | "Birds" | "Daleks" | "Frogs" | "Knights" | "Elves" | "Humans" | "Slivers" => "Runeclaw Bear",
            "Gates" => "Test Town",
            "tokens" => "Runeclaw Bear",
            "Equipment" => "Test Item",
            "snow" => "Plains",
            "Citizens" | "outlaws" => "Runeclaw Bear",
            "Towns" => "Swamp",
            "enchantments" => "Test Item",
            _ => "Test Shrine",
        };
        for matches in [0, 1, generic, generic + 1] {
            let mut field = vec![matching; matches];
            field.push(irrelevant);
            field.extend(vec![filler; generic.saturating_sub(matches)]);
            field.extend_from_slice(&colored);
            if p.name=="Lens Flare"{field.push("Gigantosaurus");}
            let mut opposing = vec![matching];
            if p.name == "Rebel Salvo" { opposing.push("Salvo Target"); }
            let library = if p.name == "Cantankerous Keepers" {
                vec!["Island", "Affinity Elf"].repeat(4)
            } else { vec!["Island"; 8] };
            let spec = serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":[p.name],"battlefield":field,"library":library},
                {"battlefield":opposing,"hand":if p.name=="Assert Authority"{vec!["Ornithopter"]}else{vec![]},"library":["Forest"]}],
                "start":{"turn":4,"active":usize::from(p.name=="Assert Authority"),"phase":"main1"}}))
            .unwrap();
            let mut g = scenario::build(&mut db, &spec).unwrap();
            for &id in &g.battlefield {
                if [matching, irrelevant].contains(&g.obj(id).def.name.as_str()) {
                    let obj=std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]);
                    obj.tapped = true;
                    if subject=="tokens" && obj.card.name==matching { obj.token=true; }
                }
            }
            let spell = g.player(a).hand[0];
            let target = g.battlefield.iter().find(|&&id|g.obj(id).owner!=a).copied().unwrap();
            let cast = if p.name=="Banquet Guests" {
                Action::Cast { card:spell, choices:mtg_engine::decision::Choices{x:generic as u32, ..Default::default()} }
            } else if matches!(p.name, "Polliwallop" | "Allies at Last") {
                let own = g.battlefield[matches];
                let mut action = Action::cast(spell,vec![]);
                if let Action::Cast { choices, .. } = &mut action {
                    choices.targets = vec![vec![Target::Object(own)], vec![Target::Object(target)]];
                }
                action
            } else if p.name == "Rebel Salvo" {
                let victim = *g.battlefield.last().unwrap();
                assert!(g.card_view(victim).keywords.contains(&mtg_engine::card::Keyword::Indestructible));
                Action::cast(spell, vec![Target::Object(victim)])
            } else if p.name=="Assert Authority" {
                let b=PlayerId(1);
                g.submit(b,Action::cast(g.player(b).hand[0],vec![])).unwrap();
                g.submit(b,Action::Pass).unwrap();
                Action::cast(spell,vec![Target::Object(g.stack[0].source)])
            }else if p.name=="Lens Flare" {
                let attacker=g.battlefield[field.len()-1];
                let spell=Action::cast(spell,vec![Target::Object(attacker)]);
                assert!(g.check_action(a,&spell).is_err());
                while !matches!(g.pending(),Decision::DeclareAttackers{..}){
                    let (p,x)=scenario::default_answer(&g).unwrap();g.submit(p,x).unwrap();
                }
                g.submit(a,Action::DeclareAttackers{attackers:vec![(attacker,Target::Player(PlayerId(1)))]}).unwrap();
                spell
            }else{Action::cast(spell, if matches!(p.name,"Into Thin Air"|"Scales of Shale"){vec![Target::Object(target)]}else{vec![]})};
            for &id in &g.battlefield {
                if g.obj(id).owner != a || g.obj(id).tapped {
                    continue;
                }
                let mut short = g.clone();
                std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
                assert!(
                    short.check_action(a, &cast).is_err(),
                    "{} discount too large at {matches}",
                    p.name
                );
            }
            g.submit(a, cast)
                .unwrap_or_else(|e| panic!("{} {matches}: {e}", p.name));
            if p.script.contains("\nK:Cascade\n") {
                assert_eq!(g.stack.len(),2);
                for _ in 0..2 {
                    let Decision::Priority{player}=g.pending() else{panic!("{}",p.name)};
                    g.submit(player,Action::Pass).unwrap();
                }
                assert!(g.cast_window().is_none());
                assert_eq!(g.player(a).library.len(),8);
            }
            assert_eq!(g.stack.len(), 1+usize::from(p.name=="Assert Authority"));
            assert!(g
                .battlefield
                .iter()
                .all(|&id| g.obj(id).owner != a || g.obj(id).tapped));
            assert_eq!(g.player(a).pool.counts(), [0; 6]);
            for _ in 0..2 {
                let Decision::Priority { player } = g.pending() else {
                    panic!("{}", p.name)
                };
                g.submit(player, Action::Pass).unwrap();
            }
            if matches!(p.name, "Bartz and Boko" | "Borg Cube") {
                for _ in 0..24 {
                    if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) { break; }
                    let (who,action) = scenario::default_answer(&g).unwrap();
                    g.submit(who,action).unwrap();
                }
                if p.name == "Bartz and Boko" {
                    assert_eq!(g.player(PlayerId(1)).graveyard.len(), usize::from(matches > 0));
                }
            }
            if p.name == "Allies at Last" {
                assert_eq!(g.player(PlayerId(1)).graveyard.len(), 1);
            }
            if p.name == "Cantankerous Keepers" {
                assert_eq!(g.stack.len(), 1);
                for _ in 0..2 {
                    let Decision::Priority { player } = g.pending() else { panic!("{}", p.name) };
                    g.submit(player, Action::Pass).unwrap();
                }
                let owner = g.player(a);
                assert_eq!((owner.library.len(),owner.hand.len(),owner.graveyard.len()), (4,2,2));
                assert!(owner.hand.iter().all(|&i| g.obj(i).card.name == "Affinity Elf"));
                assert!(owner.graveyard.iter().all(|&i| g.obj(i).card.name == "Island"));
            }
            if matches!(p.name, "Polliwallop" | "Rebel Salvo") {
                let grave = &g.player(PlayerId(1)).graveyard;
                assert_eq!(grave.len(), 1);
                assert_eq!(g.obj(grave[0]).card.name, if p.name=="Polliwallop" {"Affinity Frog"} else {"Salvo Target"});
            }
            if p.name=="Valkyrie Aerial Unit" {
                assert_eq!(g.stack.len(),1);
                for _ in 0..2 {let Decision::Priority{player}=g.pending() else{panic!("{}",p.name)};g.submit(player,Action::Pass).unwrap();}
                let Decision::Arrange{cards,..}=g.pending() else{panic!("{:?}",g.pending())};
                assert_eq!(cards.len(),2);
                g.submit(a,Action::Arrange{piles:vec![vec![cards[0]],vec![cards[1]]]}).unwrap();
                assert_eq!(g.player(a).library.len(),7);
                assert_eq!(g.player(a).graveyard.len(),1);assert_eq!(g.obj(g.player(a).graveyard[0]).card.name,g.obj(cards[1]).card.name);assert_eq!(g.player(a).library.last(),Some(&cards[0]));
            }
            if matches!(p.name,"Thought Monitor"|"Salt Road Packbeast") {
                assert_eq!(g.stack.len(),1);
                for _ in 0..2 {let Decision::Priority{player}=g.pending() else{panic!()};g.submit(player,Action::Pass).unwrap();}
                let drawn=if p.name=="Salt Road Packbeast"{1}else{2};
                assert_eq!(g.player(a).hand.len(),drawn);
                assert_eq!(g.player(a).library.len(),8-drawn);
            }
            if matches!(p.name,"Chromescale Drake"|"Reality Heist") {
                for _ in 0..16 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}){break}
                    let (p,x)=scenario::default_answer(&g).unwrap();g.submit(p,x).unwrap();
                }
                assert_eq!(g.player(a).library.len(),if p.name=="Reality Heist"{8}else{5});
            }
            if p.name=="Banish to Another Universe" {
                for _ in 0..16 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}){break}
                    let (p,x)=scenario::default_answer(&g).unwrap();g.submit(p,x).unwrap();
                }
                assert_eq!(g.player(PlayerId(1)).exile.len(),1);
            }
            if p.name=="Furnace Dragon" {
                assert_eq!(g.stack.len(),1);
                for _ in 0..2 {
                    let Decision::Priority{player}=g.pending() else {panic!()};
                    g.submit(player,Action::Pass).unwrap();
                }
                assert_eq!(g.player(a).exile.len(), matches);
                assert_eq!(g.player(PlayerId(1)).exile.len(),1);
            }
            if p.name=="Blinkmoth Infusion" {
                assert!(!g.obj(target).tapped);
                assert_eq!(g.battlefield.iter().filter(|&&id|!g.obj(id).tapped).count(),matches+1);
            }
            if matches!(p.name,"Emry, Lurker of the Loch"|"Imskir Iron-Eater") {
                assert_eq!(g.stack.len(),1);
                for _ in 0..2 {
                    let Decision::Priority{player}=g.pending() else {panic!("{}",p.name)};
                    g.submit(player,Action::Pass).unwrap();
                }
                if p.name.starts_with("Emry,") {
                    assert_eq!(g.player(a).graveyard.len(),4);
                    assert_eq!(g.player(a).library.len(),4);
                } else {
                    let draw=matches/2;
                    assert_eq!(g.player(a).hand.len(),draw);
                    assert_eq!(g.player(a).life,20-draw as i32);
                }
            }
            if p.name=="Refurbished Familiar" {
                assert_eq!(g.stack.len(),1);
                for _ in 0..12 {
                    if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break}
                    let (who,action)=scenario::default_answer(&g).unwrap();
                    g.submit(who,action).unwrap();
                }
                assert_eq!(g.player(a).library.len(),7);
                assert_eq!(g.player(a).hand.len(),1);
            }
            if matches!(p.name, "Demonic Junker" | "Krang, Master Mind" | "Goldwardens' Gambit" | "Icebreaker Kraken" | "The Crafter") {
                for _ in 0..32 {
                    if g.stack.is_empty() && matches!(g.pending(), Decision::Priority{..}) {break}
                    let (who,action) = scenario::default_answer(&g).unwrap();
                    g.submit(who,action).unwrap();
                }
                if p.name == "Krang, Master Mind" {
                    assert_eq!(g.player(a).hand.len(),4);
                }
                if p.name == "The Crafter" {
                    assert_eq!(g.battlefield.iter().filter(|&&i| g.obj(i).token && g.obj(i).controller == a).count(), 2);
                }
            }
            assert!(g.stack.is_empty(),"{}",p.name);
            if p.name=="Assert Authority" {
                let ex=&g.player(PlayerId(1)).exile;
                assert_eq!(ex.len(),1);
                assert_eq!(g.obj(ex[0]).card.name,"Ornithopter");
            }
            if p.name=="Scales of Shale" {
                assert_eq!(g.card_view(target).power,Some(3));
                assert!(g.card_view(target).keywords.contains(&mtg_engine::card::Keyword::Indestructible));
            }
            if p.script.contains("Types:Instant") {
                assert_eq!(g.player(a).graveyard.len(),1);
                if p.name=="Into Thin Air" {assert_eq!(g.player(PlayerId(1)).hand.len(),1);}
            } else if p.name == "Goldwardens' Gambit" {
                let rebels: Vec<_> = g.battlefield.iter().copied().filter(|&i| g.obj(i).token).collect();
                assert_eq!(rebels.len(), 5);
                for i in rebels {
                    let body = g.card_view(i);
                    assert!(g.characteristics(i).types.has_subtype("Rebel"));
                    assert_eq!((body.power, body.toughness), (Some(2), Some(2)));
                    assert!(body.keywords.contains(&mtg_engine::card::Keyword::Haste));
                }
                assert_eq!(g.player(a).graveyard.len(), 1);
            }else if p.script.contains("Types:Sorcery") {
                let amount = if text.contains("Draw two cards.") {
                    2
                } else if p.name == "Voyage Home" {
                    assert_eq!(g.player(a).life, 23);
                    3
                } else if text.contains("Draw four cards.") {
                    4
                } else {
                    panic!("{}", p.name)
                };
                assert_eq!(g.player(a).hand.len(), amount);
                assert_eq!(g.player(a).graveyard.len(), 1);
            } else {
                if p.name=="Broodstar" && matches==0 {
                    assert_eq!(g.player(a).graveyard.len(),1);
                    assert_eq!(g.obj(g.player(a).graveyard[0]).def.name,p.name);
                } else {
                    let &id=g.battlefield.iter().find(|&&id| g.obj(id).def.name == p.name).unwrap();
                    if p.name == "Banquet Guests" {
                        let size = Some(2 * generic as i32);
                        assert_eq!((g.card_view(id).power, g.card_view(id).toughness), (size, size));
                    }
                    if p.name == "Krang, Master Mind" {
                        assert_eq!(g.card_view(id).power, Some(1 + matches as i32));
                    }
                    if p.name=="Phyrexian Broodstar" {
                        let size=Some(1+matches as i32);
                        assert_eq!((g.card_view(id).power,g.card_view(id).toughness),(size,size));
                    }
                    if p.name=="Broodstar" { assert_eq!(g.card_view(id).power,Some(matches as i32)); }
                }
            }
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested > 0);
    println!("Checked {tested} affinity spells");
}
