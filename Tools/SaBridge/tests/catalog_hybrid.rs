mod support;
#[path = "support/mosaic_mana.rs"]
mod mosaic_mana;
#[path = "support/peak215_spell.rs"]
mod peak215_spell;

use mtg_engine::{scenario, Action, Decision, PlayerId};
use mtgb_sa::*;
use serde_json::json;

fn land(c: u8) -> &'static str {
    match c {
        b'W' => "Plains",
        b'U' => "Island",
        b'B' => "Swamp",
        b'R' => "Mountain",
        b'G' => "Forest",
        _ => panic!("unexpected hybrid mana symbol"),
    }
}

#[test]
fn all_hybrid_payments_and_color_boundaries() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    let mut tested = 0;
    for p in CARDS {
        if mosaic_mana::check(&mut db, p) {
            support::record(p.name);
            tested += 1;
            continue;
        }
        let Some(cost) = p.script.lines().find_map(|s| s.strip_prefix("ManaCost:")) else {
            continue;
        };
        let hybrid: Vec<_> = cost
            .split_whitespace()
            .filter(|s| s.len() == 2 && s.bytes().all(|b| b"WUBRG".contains(&b)))
            .collect();
        if hybrid.is_empty() {
            continue;
        }
        if p.name == "Hogaak, Arisen Necropolis" {
            peak215_spell::hogaak(&mut db, p.name);
            support::record(p.name);
            tested += 1;
            continue;
        }
        let mut fixed = vec![];
        for unit in cost.split_whitespace() {
            if let Ok(n) = unit.parse::<usize>() {
                fixed.extend(vec!["Wastes"; n]);
            } else if unit == "X" {
                fixed.push("Wastes"); // Explicit X=1, including the short-payment check.
            } else if unit.len() == 1 {
                fixed.push(land(unit.as_bytes()[0]));
            }
        }
        // The fixture has no spare card to discard, so pay the additional generic cost.
        if p.name=="Pumpkin Bombardment" || p.chain.is_some_and(|c|c.target=="EitherWard"){fixed.extend(["Wastes";2]);}
        let mut payments = std::collections::BTreeSet::new();
        for mask in 0..1usize << hybrid.len() {
            let mut choice: Vec<_> = hybrid
                .iter()
                .enumerate()
                .map(|(i, unit)| land(unit.as_bytes()[(mask >> i) & 1]))
                .collect();
            choice.sort();
            payments.insert(choice);
        }
        for choice in payments {
            let mut sources = fixed.clone();
            sources.extend(choice);
            for test in ["exact", "wrong", "short"] {
                let mut field = sources.clone();
                if test == "wrong" {
                    *field.last_mut().unwrap() = "Wastes";
                }
                if test == "short" {
                    field.pop();
                }
                let mana_count=field.len();
                // A legal land drop cannot prove that the front is castable.
                let needs_target = matches!(p.name,"Scintillating Encore"|"Barkshell Blessing"|"Snakeform"|"Inside Out"|"Poison the Well"|"Cauldron Haze"|"Fire at Will"|"Turn to Mist"|"Gift of Orzhova"|"Spitting Image"|"Slave of Bolas") || p.chain.is_some_and(|c| c.event=="target_spell" || c.target=="aura" || c.event=="scenarios171" && p.script.contains("K:Enchant:Creature"));
                let needs_target = needs_target || p.script.lines().any(|l| l=="K:Enchant:Creature")
                    || matches!(p.name,"Gaze of the Gorgon"|"Mercy Killing"|"Pumpkin Bombardment"|"Rise of Extus"|"Stand United");
                let needs_target=needs_target || p.name=="Traitor's Roar" || matches!(p.name,"Incriminating Impetus"|"Pit Fight"|"Fate Transfer"|"Reknit"|"Aethertow"|"Hog-Monkey Rampage"|"Square Up"|"Crystallization"|"Ferocity of the Hunt"|"Sundering Growth");
                let needs_target = needs_target || matches!(p.name,"Make Your Mark" | "Mirrorweave" | "Rhino's Rampage");
                if p.name=="Bioshift" { field.extend(["Runeclaw Bear","Memnite"]); }
                if p.name=="Scarscale Ritual" { field.push("Gigantosaurus"); }
                if needs_target && p.chain.unwrap().target != "Land" {
                    let sample = match p.chain.unwrap().target {
                        _ if p.name=="Poison the Well" => "Wastes",
                        _ if p.name=="Sundering Growth" => "Memnite",
                        "Artifact,Enchantment" | "Artifact" => "Memnite",
                        _ => "Gigantosaurus",
                    };
                    if p.name!="Poison the Well" {field.push(sample);}
                }
                let bite = p.chain.is_some_and(|c| c.target=="Bite") || matches!(p.name,"Pit Fight"|"Hog-Monkey Rampage"|"Rhino's Rampage");
                let enemies = if matches!(p.name,"Biomantic Mastery" | "Din of the Fireherd") {vec!["Memnite"]} else if p.name=="Poison the Well"{vec!["Forest"]}else if bite || p.name=="Fate Transfer" {vec!["Runeclaw Bear"]} else {vec![]};
                let spec = serde_json::from_value(json!({"name":p.name,"players":[
                    {"hand":if p.name=="Overbeing of Myth"{vec![p.name,"Swamp"]}else{vec![p.name]},"battlefield":field,"library":["Swamp","Island"],"graveyard":["Forest"]},
                    {"library":["Island"],"battlefield":enemies,"hand":["Opt"],"graveyard":if p.name=="Memory Plunder"{vec!["Shock"]}else{vec![]}}],"start":{"turn":3,"active":0,"phase":"main1"}}))
                .unwrap();
                let mut g = scenario::build(&mut db, &spec).unwrap();
                let id = g.player(a).hand[0];
                if p.name=="Guttural Response" { blue_instant(&mut g); }
                if matches!(p.name,"Fire at Will"|"Aethertow") || p.chain.is_some_and(|c| c.event=="target_spell" && c.target=="Creature.attacking,Creature.blocking") {
                    // Pay the same budget in combat, after the bear becomes a legal target.
                    assert!(!g.legal_actions_of_card(a,id).iter().any(|x| matches!(x,Action::Cast{..})));
                    let bear = *g.battlefield.last().unwrap();
                    while !matches!(g.pending(),Decision::DeclareAttackers{..}) {
                        let Decision::Priority { player } = g.pending() else { panic!("{}",p.name) };
                        g.submit(player,Action::Pass).unwrap();
                    }
                    g.submit(a,Action::DeclareAttackers {
                        attackers:vec![(bear,mtg_engine::Target::Player(PlayerId(1)))]
                    }).unwrap();
                }
                let legal = g.legal_actions_of_card(a, id);
                assert_eq!(
                    legal.iter().any(|act| matches!(act,Action::Cast{..})),
                    test == "exact",
                    "{} {test} {field:?}",
                    p.name
                );
                let targets = if p.name=="Biomantic Mastery" {
                    vec![mtg_engine::Target::Player(a),mtg_engine::Target::Player(PlayerId(1))]
                } else if bite || p.name=="Fate Transfer" {
                    // Keep both targets even when the short-payment fixture drops a land.
                    g.battlefield.iter().skip(mana_count).map(|&k|mtg_engine::Target::Object(k)).collect()
                } else if matches!(p.name,"Din of the Fireherd"|"Moonhold"|"Dream Salvage"|"Tyrannize"|"Evil Boros Charm"|"Bloodsoaked Insight"|"Suppression Ray"|"Memory Sluice"|"Coerced Confession"|"Covetous Urge") {
                    vec![mtg_engine::Target::Player(mtg_engine::PlayerId(1))]
                } else if p.name=="Memory Plunder" {
                    vec![mtg_engine::Target::Object(g.player(PlayerId(1)).graveyard[0])]
                } else if p.name=="Beckon Apparition" {
                    vec![mtg_engine::Target::Object(g.player(a).graveyard[0])]
                } else if p.name=="Guttural Response" {
                    vec![mtg_engine::Target::Object(g.stack[0].source)]
                } else if needs_target || p.name=="Trace of Abundance" {
                    vec![mtg_engine::Target::Object(*g.battlefield.last().unwrap())]
                } else {
                    vec![]
                };
                let mut cast = Action::cast(id, targets);
                if matches!(p.name,"Cankerous Thirst"|"Repel Intruders"|"Tam's Resistance"|"Torrent of Souls"|"Graveyard Dig") {
                    let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
                    choices.targets = match p.name {
                        "Cankerous Thirst" => vec![vec![], vec![]],
                        "Torrent of Souls" => vec![vec![], vec![mtg_engine::Target::Player(a)]],
                        _ => vec![vec![]],
                    };
                }
                if p.name=="Bioshift" {
                    let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
                    choices.targets = vec![g.battlefield.iter().skip(mana_count).map(|&i|mtg_engine::Target::Object(i)).collect()];
                }
                if p.name=="Pumpkin Bombardment" {
                    let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
                    choices.additional=1;
                }
                if matches!(p.name,"Rise of Extus"|"River's Grasp") {
                    let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
                    if p.name=="River's Grasp" {
                        choices.targets=vec![vec![],vec![mtg_engine::Target::Player(PlayerId(1))]];
                    } else {
                        choices.targets.push(vec![]);
                    }
                }
                if p.name=="Wheel of Sun and Moon" {
                    let Action::Cast{choices,..}=&mut cast else {unreachable!()};
                    choices.targets=vec![vec![mtg_engine::Target::Player(a)]];
                }
                if p.name=="Scarscale Ritual" {
                    let Action::Cast{choices,..}=&mut cast else {unreachable!()};
                    choices.cost_picks=vec![vec![*g.battlefield.last().unwrap()]];
                }
                if matches!(p.name,"Charge the Sanctum"|"Evil Boros Charm") {
                    let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
                    choices.modes=vec![0];
                }
                if cost.split_whitespace().any(|unit|unit=="X") {
                    let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
                    choices.x=1;
                }
                if bite {
                    let Action::Cast{choices,..}=&mut cast else {unreachable!()};
                    let second=choices.targets[0].pop().unwrap();
                    choices.targets.push(vec![second]);
                }
                if test != "exact" {
                    assert!(g.check_action(a,&cast).is_err());
                    continue;
                }
                g.submit(a, cast).unwrap_or_else(|e|panic!("{} {e:?}",p.name));
                if p.name=="Fire at Will" && matches!(g.pending(),Decision::Allocate{..}) {
                    let (who,action)=scenario::default_answer(&g).unwrap();
                    g.submit(who,action).unwrap();
                }
                assert!(g.battlefield.iter().take(sources.len()).all(|&id| g.obj(id).tapped));
                assert_eq!(g.player(a).pool.counts(), [0; 6]);
                if matches!(p.name,"Demigod of Revenge"|"The Fourteenth Doctor") {
                    assert_eq!(g.stack.len(),2);
                    for who in [a,PlayerId(1)] { g.submit(who,Action::Pass).unwrap(); }
                }
                if p.name=="Drowner of Truth" {
                    // This fixture paid generic mana with Wastes.
                    assert_eq!(g.stack.len(),2);
                    for _ in 0..2 {
                        let Decision::Priority{player}=g.pending() else {panic!("{}",p.name)};
                        g.submit(player,Action::Pass).unwrap();
                    }
                    assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).token).count(),2);
                }
                assert_eq!(g.stack.len(), 1+usize::from(p.name=="Guttural Response"));
                for _ in 0..2 {
                    let Decision::Priority { player } = g.pending() else {
                        panic!("{}", p.name)
                    };
                    g.submit(player, Action::Pass).unwrap();
                }
                if matches!(p.name,"Worldpurge"|"The Fourteenth Doctor"|"Memory Plunder"|"Tyrannize"|"Rise of Extus"|"River's Grasp"|"Elvish Elegy"|"Din of the Fireherd"|"Bioshift") {
                    for _ in 0..8 {
                        if g.cast_window().is_none() && g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}){break;}
                        let (who,answer)=scenario::default_answer(&g).unwrap();
                        g.submit(who,answer).unwrap();
                    }
                    assert!(g.cast_window().is_none()&&g.stack.is_empty());
                }
                if p.name=="Biomantic Mastery" {
                    assert_eq!((g.player(a).hand.len(),g.player(PlayerId(1)).hand.len()),(1,1));
                    assert_eq!(g.obj(g.player(a).hand[0]).card.name,"Swamp");
                }
                if p.name=="Incriminating Impetus" {
                    let id=g.battlefield[mana_count];
                    for _ in 0..2 {
                        let Decision::Priority{player}=g.pending() else{panic!()};
                        g.submit(player,Action::Pass).unwrap();
                    }
                    assert!(g.stack.is_empty());
                    assert_eq!(g.card_view(id).power,Some(12));
                    for kw in [mtg_engine::card::Keyword::CantBlock,mtg_engine::card::Keyword::Menace]{
                        assert!(g.card_view(id).keywords.contains(&kw),"{:?}",g.card_view(id).keywords);
                    }
                }
                if p.name=="Overbeing of Myth" {
                    let body=g.card_view(*g.battlefield.last().unwrap());
                    assert_eq!((body.power,body.toughness),(Some(1),Some(1)));
                }
                if p.name=="Guttural Response" {
                    assert!(g.stack.is_empty());
                    assert_eq!(g.player(PlayerId(1)).graveyard.len(),1);
                }
                if p.name=="Snakeform" {
                    let body=g.card_view(*g.battlefield.last().unwrap());
                    assert_eq!((body.power,body.toughness),(Some(1),Some(1)));
                    assert_eq!(g.player(a).hand.len(),1);
                }
                if p.name=="How to Keep an Izzet Mage Busy" {
                    assert_eq!(g.player(a).hand.len(),1);
                    assert_ne!(g.player(a).hand[0],id);
                    assert_eq!(g.obj(g.player(a).hand[0]).card.name,p.name);
                } else if p.face_script(false).lines().filter_map(|s|s.strip_prefix("Types:")).any(|line|line.split_whitespace().any(|t|matches!(t,"Instant"|"Sorcery"))) {
                    if p.name=="Manamorphose" {
                        for _ in 0..5 {
                            if matches!(g.pending(),Decision::Priority{..}) {break;}
                            let (who,action)=scenario::default_answer(&g).unwrap();
                            g.submit(who,action).unwrap();
                        }
                        assert_eq!(g.player(a).pool.units().len(),2);
                        assert_eq!(g.player(a).hand.len(),1);
                    }
                    assert!(g.player(a).graveyard.iter().any(|&id| g.obj(id).def.name == p.name));
                } else if p.name=="Cryptborn Horror" {
                    assert!(g.player(a).graveyard.iter().any(|&id|g.obj(id).card.name==p.name));
                } else if p.chain.is_some_and(|c| matches!(c.target,"Unleash"|"Riot")) {
                    for pick in [0,1] {
                        let mut fork=g.clone();
                        fork.submit(a,Action::PickOptions{picks:vec![pick]}).unwrap();
                        let src=*fork.battlefield.iter().find(|&&id|fork.obj(id).def.name==p.name).unwrap();
                        assert_eq!(fork.obj(src).counters.get(&mtg_engine::card::CounterKind::P1P1).copied().unwrap_or(0),i32::from(pick==0));
                    }
                } else {
                    assert!(g.battlefield.iter().any(|&id| g.obj(id).def.name == p.name),"{}",p.name);
                }
            }
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested > 0);
    println!("Checked {tested} hybrid spells");
}

#[test]
fn phyrexian_mana_and_life_boundaries() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    let mut tested = 0;
    for p in CARDS {
        let Some(price) = p.script.lines().find_map(|s| s.strip_prefix("ManaCost:")) else { continue };
        let units: Vec<_> = price.split_whitespace().collect();
        if !units.iter().any(|u| matches!(u.as_bytes(), [_, b'P'])) { continue; }
        let variable=units[0]=="X";
        let base = if variable {2} else {units[0].parse::<usize>().unwrap_or(0)};
        let (symbols, fixed): (Vec<_>, Vec<_>) = units[usize::from(base!=0)..]
            .iter().copied().partition(|u| u.ends_with('P'));
        let fixed: Vec<_> = fixed.iter().map(|u| land(u.as_bytes()[0])).collect();
        let n=symbols.len();
        assert!(symbols.iter().all(|u| *u == symbols[0]));
        let targeted=p.script.contains("A:SP$") && p.script.contains("ValidTgts$");
        for missing in 0..=n {
            for (short,life) in [(false,20),(true,20),(false,1),(false,3)] {
                if short && base+fixed.len()==0 {continue}
                let mut field=vec!["Wastes";base];
                field.extend_from_slice(&fixed);
                if short {field.remove(0);}
                let opposing=p.name=="Act of Aggression";
                let grave=p.name=="Noxious Revival";
                if targeted && !opposing && !grave && p.name!="Surgical Extraction" {field.push("Memnite");}
                field.extend(vec![land(symbols[0].as_bytes()[0]);n-missing]);
                let fixture=serde_json::from_value(json!({"name":p.name,"players":[
                    {"hand":[p.name],"life":life,"battlefield":field,"library":["Forest","Forest","Island"],"graveyard":["Runeclaw Bear"]},
                    {"library":["Island"],"hand":["Opt"],"battlefield":if opposing{vec!["Memnite"]}else{vec![]},
                    "graveyard":["Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g=scenario::build(&mut db,&fixture).unwrap();
                if p.name=="Mental Misstep" {blue_instant(&mut g);}
                let id=g.player(a).hand[0];
                let legal=g.legal_actions_of_card(a,id);
                for paid in 0..=n+1 {
                    let ok=!(short && base==0) && paid>=missing+usize::from(short) && paid<=n && life>=2*paid as i32;
                    let target=if p.name=="Gitaxian Probe" {vec![mtg_engine::Target::Player(PlayerId(1))]}
                        else if p.name=="Mental Misstep" {vec![mtg_engine::Target::Object(g.stack[0].source)]}
                        else if matches!(p.name,"Postmortem Lunge"|"Surgical Extraction") {vec![mtg_engine::Target::Object(g.player(a).graveyard[0])]}
                        else if grave {vec![mtg_engine::Target::Object(g.player(PlayerId(1)).graveyard[0])]}
                        else if opposing {vec![mtg_engine::Target::Object(*g.battlefield.last().unwrap())]}
                        else if targeted{vec![mtg_engine::Target::Object(g.battlefield[base-usize::from(short)])]}else{vec![]};
                    let mut action=Action::cast(id,target);
                    if let Action::Cast{choices,..}=&mut action {choices.phyrexian_life=paid as u32;if variable {choices.x=2;}}
                    let offered=legal.iter().any(|v|matches!(v,Action::Cast{choices,..} if choices.phyrexian_life==paid as u32 && (!variable || choices.x==2)));
                    assert_eq!(offered,ok,"{} {field:?} life {life} paid {paid}, offered {legal:?}",p.name);
                    assert_eq!(g.check_action(a,&action).is_ok(),ok,"{} life {life} paid {paid}",p.name);
                    if !ok {continue;}
                    let mut branch=g.clone();
                    branch.submit(a,action).unwrap();
                    assert_eq!(branch.player(a).life,life-2*paid as i32);
                    assert_eq!(branch.battlefield.iter().filter(|&&id|branch.obj(id).tapped).count(),base+fixed.len()+n-paid);
                    assert_eq!(branch.stack.len(),1+usize::from(p.name=="Mental Misstep"));
                    for _ in 0..2 {
                        let Decision::Priority{player}=branch.pending() else {panic!("{}",p.name)};
                        branch.submit(player,Action::Pass).unwrap();
                    }
                    if p.name=="Surgical Extraction" {
                        for _ in 0..10 {
                            if branch.stack.is_empty() && matches!(branch.pending(),Decision::Priority{..}) {break;}
                            let (who,answer)=scenario::default_answer(&branch).unwrap();
                            branch.submit(who,answer).unwrap();
                        }
                    }
                    if p.name=="Apostle's Blessing" {
                        let Decision::PickOptions {player,..} = branch.pending() else {panic!("expected protection choice")};
                        branch.submit(player,Action::PickOptions{picks:vec![0]}).unwrap();
                    }
                    if p.name=="Phyrexian Metamorph" {
                        // No creature or artifact to copy here. A 0/0 dies to state-based actions.
                        assert!(branch.player(a).graveyard.iter().any(|&id|branch.obj(id).def.name==p.name));
                    } else if p.name=="Tezzeret's Gambit" {
                        assert_eq!(branch.player(a).hand.len(),2);
                        assert_eq!(branch.player(a).library.len(),1);
                        assert!(branch.player(a).graveyard.iter().any(|&id|branch.obj(id).def.name==p.name));
                    } else if targeted || matches!(p.name,"Marrow Shards"|"Ruthless Invasion"|"Corrosive Gale") {
                        assert!(branch.player(a).graveyard.iter().any(|&id|branch.obj(id).def.name==p.name));
                    } else {
                        assert!(branch.battlefield.iter().any(|&id|branch.obj(id).def.name==p.name));
                    }
                }
            }
        }
        tested+=1;
        support::record(p.name);
    }
    assert!(tested>0);
}

fn blue_instant(g:&mut mtg_engine::Game) {
    let b=PlayerId(1);
    g.dev(mtg_engine::DevOp::Mana{player:b,colors:vec![1],amount:1}).unwrap();
    g.submit(PlayerId(0),Action::Pass).unwrap();
    g.submit(b,Action::cast(g.player(b).hand[0],vec![])).unwrap();
    g.submit(b,Action::Pass).unwrap();
}
