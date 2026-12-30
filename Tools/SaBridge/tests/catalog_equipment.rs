mod support;

use mtg_engine::{scenario, Action, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::{catalog_db, Activation, CARDS};
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

fn equip(g: &Game, source: ObjectId, host: ObjectId) -> Option<Action> {
    g.legal_actions_of_card(A,source).into_iter().find(|a|matches!(a,
        Action::Activate{choices,index,..} if (g.obj(source).card.name!="Toe-Breaking Helmet" || *index==1) && choices.targets.iter().flatten().copied().eq([Target::Object(host)])))
}

fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}

fn keywords(g: &Game, id: ObjectId) -> std::collections::BTreeSet<String> {
    g.card_view(id)
        .keywords
        .iter()
        .map(|k| match k {
            mtg_engine::card::Keyword::Ward(cost) if matches!(cost.mana.generic,1|2|4) && cost.parts.is_empty() => format!("ward{{{}}}",cost.mana.generic),
            _ => format!("{k:?}").to_lowercase(),
        })
        .collect()
}

// Use two legendary creatures with no shared color or type. This isolates equip bonuses
// from triggered text and also exercises Konda's Banner's attachment restriction.
fn peak_equipment(db: &mut mtg_engine::CardDb, name: &str, script: &str) {
    fn settle(g: &mut Game) {
        for _ in 0..48 {
            if g.stack.is_empty() && matches!(g.pending(), Decision::Priority{player:A}) { return; }
            let (p, a) = scenario::default_answer(g).unwrap();
            g.submit(p, a).unwrap();
        }
        panic!("{:?}",g.pending());
    }
    let cost = match name {
        "Crystal Fragments" | "Neglected Heirloom" | "Elbrus, the Binding Blade"
        | "Dire Flail" | "Paleontologist's Pick-Axe" => 1,
        "A-Goggles of Night" => 1,
        "A-Elven Bow" | "A-Plate Armor" => 3,
        "Pact Weapon" => 0,
        "Healer's Headdress" | "Captain's Hook" | "Spare Dagger" | "Mace of Disruption" => 1,
        "Black Mage's Rod" | "Diviner's Wand" | "Nazgûl Battle-Mace" | "Sanctuary Blade" | "Screaming Shield" => 3,
        _ => 2,
    };
    let fee = if name=="A-Cori-Steel Cutter" {"1 R".to_string()} else if cost == 0 { "Discard<1/Card>".to_string() } else { cost.to_string() };
    assert!(script.lines().any(|l| l == format!("K:Equip:{fee}")), "{name}");
    let mut board = vec![name, "Peak Hawk", "Peak Bear", "Test Hidden"];
    board.extend([if name=="A-Cori-Steel Cutter" {"Mountain"} else {"Forest"};6]);
    board.extend(["Plains";2]);
    let spec = serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":board,"hand":["Island","Island","Disenchant"],"library":["Island","Forest"]},
        {"battlefield":["Memnite","Plains"],"hand":["Swords to Plowshares"],"library":["Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db,&spec).unwrap();
    let (source, first, second) = (g.battlefield[0], g.battlefield[1], g.battlefield[2]);
    let choose = |g:&Game, host| g.legal_actions_of_card(A,source).into_iter().find(|a| matches!(a,
        Action::Activate{choices,index,..} if (name!="Healer's Headdress" || *index==1)
        && choices.targets==vec![vec![Target::Object(host)]]
        && (cost!=0 || g.player(A).hand.iter().any(|&c| g.obj(c).card.name=="Island" &&
            (choices.discard.contains(&c)||choices.cost_picks.iter().flatten().any(|&x|x==c))))));
    let first_action = choose(&g,first).expect(name);
    for invalid in [source,g.battlefield[3],g.battlefield[4],g.battlefield[board.len()]] {
        assert!(choose(&g,invalid).is_none(),"{name}");
        let mut illegal = first_action.clone();
        let Action::Activate { choices, .. } = &mut illegal else { unreachable!() };
        choices.targets=vec![vec![Target::Object(invalid)]];
        assert!(g.check_action(A,&illegal).is_err(),"{name}");
    }
    if cost>0 {
        let mut poor = g.clone();
        for &land in &g.battlefield[4+cost-1..board.len()] {
            std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped=true;
        }
        assert!(choose(&poor,first).is_none(),"{name}");
    }
    let delta = match name {
        "Crystal Fragments" | "Neglected Heirloom" => (1,1),
        "A-Ancestral Katana" => (2,2),
        "A-Elven Bow" => (1,2),
        "A-Plate Armor" => (3,3),
        "A-Jackhammer" => (2,0),
        "Dowsing Dagger" => (2,1),
        "Elbrus, the Binding Blade" => (1,0),
        "Avarice Amulet" | "Captain's Hook" | "Sanctuary Blade" | "Dire Flail" => (2,0),
        "Healer's Headdress" | "Mace of Disruption" => (0,2),
        "Black Mage's Rod" | "Medic's Kitesail" | "Spare Dagger" => (1,0),
        "Pin Collection" => (1,1),
        "Screaming Shield" => (0,3),
        "Konda's Banner" | "Sword of Once and Future" | "Sword of Wealth and Power" => (2,2),
        _ => (0,0),
    };
    let stats = |g:&Game, id| { let v=g.card_view(id); (v.power.unwrap(),v.toughness.unwrap()) };
    let taps = |g:&Game| g.battlefield.iter().filter(|&&i|g.obj(i).controller==A && g.obj(i).tapped).count();
    for (index,host) in [first,second].into_iter().enumerate() {
        let old = g.obj(source).attached_to;
        let action=choose(&g,host).expect(name);
        g.submit(A,action).unwrap();
        assert_eq!(g.obj(source).attached_to,old);
        assert_eq!(taps(&g),cost*(index+1),"{name}");
        if cost==0 { assert_eq!(g.player(A).graveyard.len(),index+1); }
        assert!(choose(&g,first).is_none(),"{name}");
        let mut lost=g.clone();
        pass(&mut lost);
        lost.submit(B,Action::cast(lost.player(B).hand[0],vec![Target::Object(host)])).unwrap();
        settle(&mut lost);
        assert!(!lost.battlefield.contains(&host));
        assert_eq!(lost.obj(source).attached_to,old,"{name}");
        settle(&mut g);
        assert_eq!(g.obj(source).attached_to,Some(host),"{name}");
        assert_eq!(stats(&g,host),(4+delta.0,4+delta.1),"{name}");
        let v=keywords(&g,host);
        let mut expected = std::collections::BTreeSet::new();
        let words:&[&str]=match name {
            "A-Cori-Steel Cutter"=>&["haste"],
            "A-Elven Bow"=>&["reach"],
            "A-Plate Armor"=>&["ward{1}"],
            "Avarice Amulet"=>&["vigilance"],
            "Captain's Hook" | "Infantry Shield"=>&["menace"],
            "Medic's Kitesail"=>&["flying"],
            "Nazgûl Battle-Mace"=>&["annihilator(1)","menace","deathtouch"],
            "Sword of Once and Future"=>&["protection(u)","protection(b)"],
            _=>&[],
        };
        expected.extend(words.iter().map(|s|s.to_string()));
        let protections=match name {"Sanctuary Blade"=>1,"Mace of Disruption"|"Sword of Wealth and Power"=>2,_=>0};
        assert_eq!(v.iter().filter(|s|s.starts_with("protectionfrom(")).count(),protections,"{name}");
        assert_eq!(v.into_iter().filter(|s|!s.starts_with("protectionfrom(")).collect::<std::collections::BTreeSet<_>>(),expected,"{name}");
        if let Some(kind)=match name {"Astrologian's Planisphere"|"Black Mage's Rod"=>Some("Wizard"),"Captain's Hook"=>Some("Pirate"),_=>None} {
            assert!(g.chars(host).types.has_subtype(kind));
        }
        let other=if host==first {second} else {first};
        if index==1 && name=="Captain's Hook" {assert!(!g.battlefield.contains(&other));}
        else {
            assert_eq!(stats(&g,other),(4,4),"{name}");
            assert!(keywords(&g,other).is_empty(),"{name}");
        }
    }
    let disenchant=*g.player(A).hand.iter().find(|&&c|g.obj(c).card.name=="Disenchant").unwrap();
    g.submit(A,Action::cast(disenchant,vec![Target::Object(source)])).unwrap();
    settle(&mut g);
    assert!(!g.battlefield.contains(&source),"{name}");
    if name=="Captain's Hook" {assert!(!g.battlefield.contains(&second));}
    else {
        assert!(keywords(&g,second).is_empty(),"{name}");
        let size=if name=="Astrologian's Planisphere"{5}else{4};
        assert_eq!(stats(&g,second),(size,size),"{name}");
    }
}

#[test]
fn equip_move_and_detach() {
    let mut db = catalog_db(&[
        "Name:Peak Hawk\nManaCost:3 W\nTypes:Legendary Creature Bird\nPT:4/4",
        "Name:Peak Bear\nManaCost:3 U\nTypes:Legendary Creature Bear\nPT:4/4",
        "Name:Test Flyer\nManaCost:4\nTypes:Creature Bird\nPT:4/4\nK:Flying",
        "Name:Test Bear\nManaCost:4\nTypes:Creature Bear\nPT:4/4",
        "Name:Test Hidden\nManaCost:4\nTypes:Creature Bear\nPT:4/4\nK:Shroud",
    ]);
    let mut count = 0;
    for p in CARDS.iter().filter(|p| crate::catalog_combat::eclipse::front(p).contains("\nK:Equip:")) {
        // These require a name library or protection/blocker checks and a d20.
        // Their attach and combat assertions run in variants/more.rs, cases 41 and 76.
        if matches!(p.name, "Killer Cosplay" | "Sword of Dungeons & Dragons") { continue; }
        if crate::catalog_combat::eclipse::dfc(p) || p.name.starts_with("A-") {
            peak_equipment(&mut db,p.name,p.face_script(false));
            support::record(p.name);
            count+=1;
            continue;
        }
        // Both faces and the resolved permanent are exercised by atlas_resolution.
        // terra_perm tests attachment to created tokens and the Kaldra set.
        if matches!(p.name, "Blade of Shared Souls" | "Dancer's Chakrams"
            | "Helm of Kaldra" | "Summoner's Grimoire") { continue; }
        if matches!(p.name, "Glamdring, Foe-hammer" | "Horn of Valhalla" | "My Precious" | "Two-Handed Axe") { continue; }
        if crate::catalog_combat::crest217::equipment(&mut db,p.name) {
            support::record(p.name);
            count += 1;continue;
        }
        let name = p.name;
        if matches!(name,
            "Assimilation Aegis"
            | "Astrologian's Planisphere"
            | "Avarice Amulet"
            | "Black Mage's Rod"
            | "Blinding Powder"
            | "Captain's Hook"
            | "Conformer Shuriken"
            | "Diviner's Wand"
            | "Field-Tested Frying Pan"
            | "Glowcap Lantern"
            | "Healer's Headdress"
            | "Infantry Shield"
            | "Konda's Banner"
            | "Mace of Disruption"
            | "Medic's Kitesail"
            | "Nazgûl Battle-Mace"
            | "Pact Weapon"
            | "Pin Collection"
            | "Razor Boomerang"
            | "Sanctuary Blade"
            | "Screaming Shield"
            | "Spare Dagger"
            | "Sword of Once and Future"
            | "Sword of Wealth and Power"
            | "Veteran's Armaments") {
            peak_equipment(&mut db, name, p.script);
            crate::peak_tests::verify(name);
            support::record(name);
            count += 1;
            continue;
        }
        // Granted activated abilities and conditional bonuses do not parse as keyword names.
        if matches!(name, "Arc Spitter"|"Arm-Mounted Anchor"|"Assault Suit"|"Blue Mage's Cane"|"Candlestick"|"Ceremonial Knife"|"Citizen's Crowbar"|"Combadge"|"Deconstruction Hammer"|"Diamond Pick-Axe"|"Dragon Throne of Tarkir"|"Dragonfire Blade"|"Excalibur, Sword of Eden"|"Giant's Amulet"|"Hand of Vecna"|"Heartseeker"|"Holy Avenger"|"Hunter's Axe"|"Iconic Shield"|"Infinity Formula"|"Kusari-Gama"|"Leonin Bola"|"Malefic Scythe"|"Manriki-Gusari"|"Mjölnir, Hammer of Thor"|"Pirate Hat"|"Reaper's Scythe"|"Sage's Nouliths"|"Strata Scythe"|"Sunfire Torch"|"Sword of Fire and Ice and War and Peace"|"Sword of Sinew and Steel"|"The Reaver Cleaver"|"Thornbite Staff"|"Trusty Boomerang"|"Umbral Mantle"|"Voltaic Whip"|"Web-Shooters"|"White Mage's Staff"|"Witches' Eye"|"Wolfhunter's Quiver"|"Wrecking Ball Arm") {
            let mut field=vec![name,"Isamaru, Hound of Konda","Ruhan of the Fomori"];
            field.extend(["Plains";32]);
            let spec=serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":field,"library":["Forest","Forest"]},
                {"battlefield":["Memnite"],"library":["Island"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
            let mut game=scenario::build(&mut db,&spec).unwrap();
            let (source,first,second)=(game.battlefield[0],game.battlefield[1],game.battlefield[2]);
            assert_eq!(game.obj(source).attached_to,None);
            for host in [first,second] {
                let action=equip(&game,source,host).unwrap_or_else(||panic!("equip {name}"));
                game.submit(A,action).unwrap();
                for _ in 0..48 {
                    if game.stack.is_empty() && matches!(game.pending(),Decision::Priority{..}) {break;}
                    let (who,answer)=scenario::default_answer(&game).unwrap();
                    game.submit(who,answer).unwrap();
                }
                assert_eq!(game.obj(source).attached_to,Some(host),"{name}");
            }
            support::record(name);
            count+=1;
            continue;
        }
        if attachment209::verify(&mut db, name) {
            support::record(name);
            count += 1;
            continue;
        }
        if name == "Sigil of Distinction" {
            // Equipping spends the counters that also set the stat bonus.
            crate::field_tests::verify(name);
            support::record(name);
            count += 1;
            continue;
        }
        let ring = p.chain.is_some_and(|c| matches!(c.target,"RingBlue"|"RingBlack"|"RingWhite"));
        let oracle = p.script.split_once("Oracle:").unwrap().1;
        if p.chain.is_some_and(|c| c.target.ends_with("198") || c.event.ends_with("198")) {
            nova(&mut db,name,oracle);support::record(name);count+=1;continue;
        }
        let orbit=p.chain.is_some_and(|c| c.target.ends_with("200") || c.target.ends_with("201"));
        let greatsword=name=="Dark Knight's Greatsword";
        let piston=name=="Piston Sledge";
        let armor=name=="Shredder's Armor";
        let sacrifice = matches!(name,"Demonmail Hauberk"|"Dissection Tools") || armor || piston;
        let axe=name=="Inventor's Axe";
        let lash=name=="Nightmare Lash";
        let delta=p.chain.is_some_and(|c| c.target.ends_with("197") || c.event.ends_with("197"));
        let (printed, price) = if name=="Robe of the Archmagi" {
            assert!(p.script.contains("K:Equip:1:Creature.Shaman,Creature.Warlock,Creature.Wizard:"));
            oracle.split_once(r"\nEquip").unwrap()
        } else { oracle.rsplit_once(if greatsword || name=="Paladin's Arms" {" — Equip"}else{r"\nEquip"}).unwrap() };
        let price = price.split(r"\n").next().unwrap().split(" (").next().unwrap().trim();
        let price = if name=="Plate Armor" {price.split_once(". ").unwrap().0} else {price};
        let discard = matches!(name,"Bloodthorn Flail"|"Murderer's Axe");
        let cost = if piston || greatsword {
            assert_eq!(price,if piston {"—Sacrifice an artifact."}else{"—Pay 3 life. Activate only once each turn."});
            0
        } else if name=="Bloodthorn Flail" {
            assert_eq!(price,"—Pay {3} or discard a card.");
            3
        } else if name=="Murderer's Axe" {
            assert_eq!(price,"—Discard a card.");
            0
        } else if axe || lash || armor {
            assert_eq!(price, if axe {"—Pay {E}{E}."} else if lash {"—Pay 3 life."} else {"—Sacrifice another nonland permanent. Activate only once each turn."});
            0
        } else if sacrifice {
            assert_eq!(price, "—Sacrifice a creature.");
            0
        } else {
            price.split('}').filter_map(|s| s.strip_prefix('{'))
                .map(|m| m.parse::<usize>().unwrap_or(1)).sum::<usize>()
        };
        if orbit {
            let tokens=match name {
                "Piston Sledge" => "Sac<1/Artifact>".into(),
                "Dark Knight's Greatsword" => "PayLife<3>:::ActivationLimit$ 1".into(),
                "Paladin's Arms" => "4:Creature.YouCtrl:Lightbringer and Hero's Shield".into(),
                _ => price.trim_start_matches('{').trim_end_matches('}').replace("}{"," "),
            };
            assert!(p.script.lines().any(|l|l==format!("K:Equip:{tokens}")),"{name}: {price}");
        } else if delta || p.chain.is_some_and(|c|c.event=="play_entry") {
            let symbols = match name {
                "Shredder's Armor" => "Sac<1/Permanent.nonLand+Other>::ActivationLimit$ 1".to_owned(),
                "Nightmare Lash" => "PayLife<3>".to_owned(),
                "Ravager's Mace" => "2 B R".to_owned(),
                "Inventor's Axe" => "PayEnergy<2>".to_owned(),
                "Demonmail Hauberk" | "Dissection Tools" => "Sac<1/Creature>".to_owned(),
                "Concealed Weapon" => "1 R".to_owned(),
                "Scavenged Blade" => "2 R".to_owned(),
                "Bloodthorn Flail" => "3:::AlternateCost$ Discard<1/Card>".to_owned(),
                "Murderer's Axe" => "Discard<1/Card>".to_owned(),
                "Skyclave Pick-Axe" => "2 G".to_owned(),
                "Warrior's Blades" => "3:::ReduceCost$ X:This ability costs {1} less to activate for each +1/+1 counter on the creature it targets".to_owned(),
                "Celestial Armor" => "3 W".to_owned(),
                "Caduceus, Staff of Hermes" => "W W".to_owned(),
                "Falcon's Wing Harness" => "2 U".to_owned(),
                "Fiendlash" => "2 R".to_owned(),
                "Hexplate Wallbreaker" => "3 R".to_owned(),
                "Mind Carver" => "2 B".to_owned(),
                "Improvised Arsenal" => "R".to_owned(),
                "Colossal Dreadmask" => "3 G G".to_owned(),
                _ => cost.to_string(),
            };
            assert!(p.script.lines().any(|l|l==format!("K:Equip:{symbols}")), "{name}");
        } else if name=="Echo Circlet"{assert_eq!(cost,1);}
        else if ring { assert_eq!(cost,1); }
        else {
            let spec=p.activation.unwrap();
            assert!(matches!(spec.effect, Activation::Equip));
            assert_eq!(spec.cost, format!("佩带{{{cost}}}"));
        }
        // Both test hosts are colorless, so Ghostfire Blade costs two less.
        let cost = match name {
            "Ghostfire Blade" => cost - 2,
            // Both target creatures have four power before the Belt is attached.
            "Belt of Giant Strength" => cost - 4,
            _ => cost,
        };
        let rule = if orbit || p.chain.is_some_and(|c| c.target.ends_with("202")) {
            printed.split(r"\n").find(|s|s.starts_with("Equipped creature ")).unwrap_or("")
        } else if delta {
            printed.split(r"\n").find(|s|s.starts_with("Equipped creature ") || s.starts_with("During your turn, equipped creature ")).unwrap_or_else(||panic!("{name}"))
        } else if matches!(name,"Champion's Helm"|"Goldvein Pick") { printed.split(r"\n").next().unwrap() } else if name=="Adventuring Gear" {""} else if p.chain.is_some_and(|c|c.event=="play_entry") {printed.rsplit(r"\n").next().unwrap()} else {printed}.split(" (").next().unwrap().trim_end_matches('.');
        // Only the host change applies here. Check dynamic stats on this board
        // with 20 life, one card in hand and no instants in either graveyard.
        let rule=match name{
            "Belt of Giant Strength"=>"Equipped creature gets +6/+6",
            // Quoted triggers and activations aren't keywords or permanent modifiers.
            "Cement Shoes" => "Equipped creature gets +3/+3",
            "Conqueror's Flail" | "Lobe Lobber" | "Red Mage's Rapier" => "",
            "Kaldra Compleat" => "Equipped creature gets +5/+5 and has first strike, trample, indestructible and haste",
            "Livewire Lash" => "Equipped creature gets +2/+0",
            "Quintessential Katana" | "Thief's Knife" => "Equipped creature gets +1/+1",
            "Summoning Materia" => "Equipped creature gets +2/+2 and has vigilance",
            "Sword of Forge and Frontier" | "Sword of Truth and Justice" => "Equipped creature gets +2/+2",
            // The two hosts have mana value four and no colors. No creature was exiled here.
            "Bilbo's Ring" => "Equipped creature has hexproof",
            "Caduceus, Staff of Hermes" => "Equipped creature has lifelink",
            "Chainsaw" | "Sword of the Squeak" => "Equipped creature gets +0/+0",
            "Crown of Gondor" => "Equipped creature gets +3/+3", // Flyer, Bear and Hidden.
            "Falcon's Wing Harness" => "Equipped creature gets +1/+1 and has flying and ward{1}",
            "Glamdring" => "Equipped creature has first strike", // No instant or sorcery in graveyard.
            "Mind Carver" => "Equipped creature gets +1/+0",
            "Mask of Immolation" | "Viridian Longbow" => "", // Granted actions checked after each move.
            "Sword of War and Peace" => "Equipped creature gets +2/+2",
            "Vibranium Strike Gauntlets" => "Equipped creature gets +3/+0 and has trample",
            "Mortarpod" => "Equipped creature gets +0/+1",
            "Surestrike Trident" => "Equipped creature has first strike",
            "Sword of Hearth and Home" => "Equipped creature gets +2/+2",
            "Skyclave Pick-Axe" => "",
            "Civic Saber" => "Equipped creature gets +0/+0",
            "Hedron Matrix" => "Equipped creature gets +4/+4",
            "Drach'Nyen" => "Equipped creature has menace",
            "Heavy Arbalest" | "Siren Song Lyre" | "Paradise Mantle" => "",
            "Wrench" => "Equipped creature gets +1/+1 and has vigilance",
            "Nim Deathmantle"=>"Equipped creature gets +2/+2 and has intimidate",
            "Maul of the Skyclaves"=>"Equipped creature gets +2/+2 and has flying and first strike",
            "Angelic Armaments"=>"Equipped creature gets +2/+2 and has flying",
            "Brotherhood Regalia"=>"Equipped creature has ward{2}",
            "Dark Knight's Greatsword"=>"Equipped creature gets +3/+0",
            "Glaive of the Guildpact"=>"Equipped creature gets +0/+0 and has vigilance and menace",
            "Jousting Lance"=>"Equipped creature gets +2/+0 and has first strike",
            "Lashwrithe"=>"Equipped creature gets +4/+4",
            "Lavaspur Boots"=>"Equipped creature gets +1/+0 and has haste and ward{1}",
            "Long-Lost Lances"=>"Equipped creature gets +2/+0 and has first strike and vigilance",
            "Paladin's Arms"=>"Equipped creature gets +2/+1 and has ward{1}",
            "Relic Axe"=>"Equipped creature gets +1/+1",
            "Tangleweave Armor"=>"Equipped creature gets +0/+0",
            "Raven Wings"=>"Equipped creature gets +1/+0 and has flying",
            "Ravager's Mace"=>"Equipped creature has menace", // No party members here.
            "Nightmare Lash"=>"Equipped creature gets +1/+1",
            "Vorrac Battlehorns"=>"Equipped creature has trample",
            "Prosthetic Injector"=>"Equipped creature gets +0/+2 and has toxic(1)",
            "Manaforce Mace" => "Equipped creature gets +2/+2",
            "Demonspine Whip" | "Leering Emblem" | "Bronze Cudgels" | "Mystery Key" => "",
            "Sharpened Pitchfork" => "Equipped creature has first strike",
            "Ring of Valkas" => "Equipped creature has haste",
            "Captain's Claws" | "Shard of Broken Glass" => "Equipped creature gets +1/+0",
            "Aettir and Priwen"=>"Equipped creature gets +16/+16",
            "Runechanter's Pike"=>"Equipped creature has first strike",
            "Knife"=>"Equipped creature gets +1/+0 and has first strike",
            "Lightning Spear"=>"Equipped creature gets +1/+0 and has trample",
            "Hookblade"=>"Equipped creature gets +1/+0 and has flying",
            "Mantle of Tides"=>"Equipped creature gets +1/+2",
            _=>rule
        };
        let (power, toughness) = rule.split_once("gets ").map_or((0, 0), |(_, s)| {
            let (x, y) = s
                .split_whitespace()
                .next()
                .unwrap()
                .split_once('/')
                .unwrap();
            (x.parse::<i32>().unwrap(), y.parse::<i32>().unwrap())
        });
        // The baseline board has no enchantments. The two-enchantment case is exercised on resolution.
        let (power,toughness)=if name=="Helm of the Gods"{(0,0)}else{(power,toughness)};
        let mut field = vec![name, "Test Flyer", "Test Bear", "Test Hidden", "Island"];
        field.extend(vec!["Plains"; 2 * cost + 1]);
        let (power,toughness)=if name=="Blackblade Reforged" {
            let lands = (field.len() - 4) as i32;
            (lands, lands)
        } else { (power,toughness) };
        match name {
            "Fiendlash"|"Hexplate Wallbreaker"=>field[5..7].fill("Mountain"),
            "Falcon's Wing Harness"=>field[5..7].fill("Island"),
            "Mind Carver"=>field[5..7].fill("Swamp"),
            "Improvised Arsenal"=>field[5..7].fill("Mountain"),
            "Colossal Dreadmask"=>field[5..9].fill("Forest"),
            _=>{}
        }
        if name=="Ravager's Mace" {field[5..9].copy_from_slice(&["Swamp","Mountain","Swamp","Mountain"]); }
        if name=="Goblin Morningstar" {field[5..7].fill("Mountain");}
        if name=="Poet's Quill" {field[5..7].fill("Swamp");}
        if name=="Skyclave Pick-Axe" {field[5..7].fill("Forest");}
        if lash { field[4]="Swamp"; }
        if matches!(name,"Scavenged Blade"|"Concealed Weapon") { field[5]="Mountain";field[6]="Mountain"; }
        if matches!(name,"Siren Song Lyre"|"Wrench") {field.extend(["Plains";3]);}
        if name=="Lashwrithe"{field[5..9].fill("Swamp");}
        if name=="Cori-Steel Cutter"{field[5]="Mountain";field[6]="Mountain";}
        if name=="Dredging Claw"{field[5]="Swamp";field[6]="Swamp";}
        let hand = if discard {vec!["Island","Island","Disenchant"]} else {vec!["Disenchant"]};
        if sacrifice { field.extend(["Memnite", "Memnite"]); }
        let state=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":hand,"library":["Plains","Plains"]},
            {"battlefield":["Test Bear","Island"],"hand":["Unsummon"],"library":["Island","Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let src = g.battlefield[0];
        let flying = g.battlefield[1];
        let bear = g.battlefield[2];
        let original = [keywords(&g, flying), keywords(&g, bear)];
        let energy=mtg_engine::card::CounterKind::Named("ENERGY".into());
        if axe {
            assert!(equip(&g,src,flying).is_none());
            g.players[0].counters.insert(energy.clone(),4);
        }
        if lash || greatsword {
            let mut poor=g.clone();
            poor.players[0].life=2;
            assert!(equip(&poor,src,flying).is_none());
        }
        let action = equip(&g, src, flying).unwrap_or_else(|| panic!("{name}: missing target"));
        for &invalid in &[
            src,
            g.battlefield[3],
            g.battlefield[4],
            g.battlefield[field.len()],
        ] {
            assert!(equip(&g, src, invalid).is_none(), "{name}: invalid host");
            let mut bad = action.clone();
            let Action::Activate { choices, .. } = &mut bad else {
                unreachable!()
            };
            choices.targets = vec![vec![Target::Object(invalid)]];
            assert!(
                g.check_action(A, &bad).is_err(),
                "{name} illegal target accepted"
            );
        }
        if cost > 0 {
            let mut poor = g.clone();
            if name=="Lashwrithe"{poor.players[0].life=1;}
            for &id in &g.battlefield[4 + cost - 1..field.len()] {
                std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
            }
            assert!(
                poor.check_action(A, &action).is_err(),
                "{name} insufficient mana"
            );
        }
        for (step, host) in [flying, bear].into_iter().enumerate() {
            if (armor || greatsword) && step==1 {
                assert!(equip(&g,src,bear).is_none());
                for _ in 0..100 {
                    if g.active==A && g.step==mtg_engine::Step::Main1 && equip(&g,src,bear).is_some(){break;}
                    let (player,action)=scenario::default_answer(&g).unwrap();
                    g.submit(player,action).unwrap();
                }
            }
            let pay_card=discard && (step==1 || cost==0);
            let a = if pay_card {
                let card=g.player(A).hand[0];
                assert_eq!(g.obj(card).card.name,"Island");
                g.legal_actions_of_card(A,src).into_iter().find(|a| matches!(a,
                    Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(host)]]
                        && (choices.discard.contains(&card) || choices.cost_picks.iter().flatten().any(|&x| x==card))))
                    .unwrap_or_else(||panic!("{name} missing discard {:?}",g.legal_actions_of_card(A,src)))
            } else if sacrifice {
                let fodder = *g.battlefield.iter().find(|&&o|g.obj(o).card.name == "Memnite").unwrap();
                let mut a = equip(&g, src, host).unwrap();
                let Action::Activate { choices, .. } = &mut a else {unreachable!()};
                choices.sacrifice = vec![fodder];
                a
            } else {
                equip(&g, src, host).unwrap()
            };
            let previous = g.obj(src).attached_to;
            g.submit(A, a).unwrap();
            if axe {assert_eq!(g.player_counter(A,&energy), 2-2*step as i32);}
            if lash || greatsword {assert_eq!(g.player(A).life,17-3*step as i32);}
            if pay_card {
                assert_eq!(g.player(A).graveyard.len(),if cost==0 {step+1} else {1});
                assert_eq!(g.obj(*g.player(A).graveyard.last().unwrap()).card.name,"Island");
            }
            if sacrifice { assert_eq!(g.player(A).graveyard.len(),step+1); }
            assert_eq!(g.obj(src).attached_to, previous);
            assert_eq!(g.stack[0].source, src);
            assert_eq!(g.stack[0].targets, vec![vec![Target::Object(host)]]);
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                cost * (step + 1 - usize::from(pay_card)) + if name=="Enormous Energy Blade" { step } else { 0 },
                "{name}"
            );
            assert!(equip(&g, src, bear).is_none(), "{name} sorcery speed");
            // Removing the proposed host in response does not detach the old one.
            let mut gone = g.clone();
            pass(&mut gone);
            let response = gone.submit(B, Action::cast(gone.player(B).hand[0], vec![Target::Object(host)]));
            if name == "Conqueror's Flail" && previous.is_some() {
                // The old attachment still forbids opponents from casting a response.
                assert!(response.is_err());
                assert_eq!(gone.obj(src).attached_to, previous);
                assert!(gone.battlefield.contains(&host));
            } else {
                response.unwrap();
                resolve(&mut gone);
                if !gone.stack.is_empty() {
                    resolve(&mut gone);
                }
                assert_eq!(gone.obj(src).attached_to, previous, "{name} lost target");
                assert!(!gone.battlefield.contains(&host));
            }
            resolve(&mut g);
            assert_eq!(g.obj(src).attached_to, Some(host), "{name}");
            if name=="Enormous Energy Blade" {
                assert_eq!(g.stack.len(),1);
                assert!(!g.obj(host).tapped);
                resolve(&mut g);
                assert!(g.obj(host).tapped);
            }
            for (i, id) in [flying, bear].into_iter().enumerate() {
                let mut expected = original[i].clone();
                let v = g.card_view(id);
                let (a, d) = if id == host {
                    (power, toughness)
                } else {
                    (0, 0)
                };
                assert_eq!(
                    (v.power, v.toughness),
                    (Some(4 + a), Some(4 + d)),
                    "{name} {i}"
                );
                let extra_type=match name {
                    "Nim Deathmantle"=>Some("Zombie"),
                    "Red Mage's Rapier"=>Some("Wizard"),
                    "Thief's Knife"=>Some("Rogue"),
                    "Angelic Armaments"=>Some("Angel"),
                    "Brotherhood Regalia"=>Some("Assassin"),
                    "Dark Knight's Greatsword"|"Paladin's Arms"=>Some("Knight"),
                    "Monk's Fist"=>Some("Monk"),
                    "Warrior's Sword"=>Some("Warrior"),
                    _=>None,
                };
                if let Some(t)=extra_type{assert_eq!(g.chars(id).types.has_subtype(t),id==host,"{name} {i}");}
                if name=="Nim Deathmantle" {assert_eq!(g.chars(id).colors.contains(&mtg_engine::mana::Color::B),id==host);}
                if name=="Angelic Armaments" {assert_eq!(g.chars(id).colors.contains(&mtg_engine::mana::Color::W),id==host);}
                if id == host {
                    if let Some((_, grants)) = rule.split_once(" has ") {
                        let words = grants.replace(", and ", ", ").replace(" and ", ", ");
                        expected.extend(words.split(", ").map(|x| x.replace(' ', "")));
                    }
                    if name == "Sword of Forge and Frontier" {
                        expected.extend(["protection(g)".into(), "protection(r)".into()]);
                    }
                    if name == "Sword of Truth and Justice" {
                        expected.extend(["protection(w)".into(), "protection(u)".into()]);
                    }
                    if name=="Sword of War and Peace" {
                        expected.insert("protection(r)".into());
                        expected.insert("protection(w)".into());
                    }
                    if name == "Sword of Hearth and Home" {
                        expected.insert("protection(g)".into());
                        expected.insert("protection(w)".into());
                    }
                    if name == "Nemesis Mask" {
                        expected.insert("allmustblock(none)".into());
                    }
                    if rule.contains("is every creature type") {
                        expected.insert("changeling".into());
                    }
                    if rule.contains("loses flying") {
                        expected.remove("flying");
                    }
                }
                assert_eq!(keywords(&g, id), expected, "{name} {i}");
                if matches!(name, "Mortarpod" | "Surestrike Trident" | "Mask of Immolation" | "Viridian Longbow") {
                    let activation = g.legal_actions_of_card(A, id).into_iter().find(|a|
                        matches!(a, Action::Activate { choices, .. } if choices.targets==vec![vec![Target::Player(B)]]));
                    assert_eq!(activation.is_some(), id == host, "{name} moved grant");
                    if let Some(action) = activation {
                        let mut fork = g.clone();
                        fork.submit(A, action).unwrap();
                        assert_eq!(fork.obj(src).attached_to, if name=="Viridian Longbow" {Some(host)} else {None});
                        if matches!(name,"Mortarpod"|"Mask of Immolation") {
                            assert!(!fork.battlefield.contains(&id));
                        } else {
                            assert!(fork.obj(host).tapped);
                        }
                        resolve(&mut fork);
                        assert_eq!(fork.player(B).life, if name=="Surestrike Trident" { 16 } else { 19 });
                    }
                }
                if name=="Paradise Mantle" {
                    let mana=g.legal_mana_actions(A,&|source|source==id);
                    assert_eq!(!mana.is_empty(),id==host,"{name} mana grant");
                    for action in mana {
                        let mut h=g.clone();
                        h.submit(A,action).unwrap();
                        assert!(h.obj(id).tapped);
                        assert_eq!(h.player(A).pool.total(),1);
                    }
                }
                if matches!(name,"Heavy Arbalest"|"Siren Song Lyre"|"Wrench") {
                    // Activate each grant on the new host and check it left the former host.
                    let victim=g.battlefield[field.len()];
                    let ability=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(
                        a, Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(victim)]]
                    ));
                    assert_eq!(ability.is_some(),id==host,"{name}: grant");
                    if let Some(a)=ability {
                        let mut fork=g.clone();
                        fork.submit(A,a).unwrap();
                        assert!(fork.obj(host).tapped);
                        resolve(&mut fork);
                        if name=="Heavy Arbalest" { assert_eq!(fork.obj(victim).damage,2); }
                        else { assert!(fork.obj(victim).tapped); }
                    }
                }
            }
        }
        g.submit(
            A,
            Action::cast(*g.player(A).hand.iter().find(|&&id|g.obj(id).card.name=="Disenchant").unwrap(), vec![Target::Object(src)]),
        )
        .unwrap();
        if matches!(name, "Wizard's Staff" | "Red Mage's Rapier") {
            // Disenchant is itself a noncreature spell. Resolve the granted
            // trigger(s) before testing detachment and the surviving boost.
            let triggers = if name == "Wizard's Staff" { 2 } else { 1 };
            assert_eq!(g.stack.len(), triggers + 1, "{name}");
            for _ in 0..triggers { resolve(&mut g); }
        }
        if name=="Leering Emblem" {
            assert_eq!(g.stack.len(),2);
            resolve(&mut g);
            assert_eq!(g.card_view(bear).power,Some(6));
        }
        resolve(&mut g);
        if matches!(name, "Vibranium Energy Daggers" | "Kaldra Compleat") {
            assert!(g.battlefield.contains(&src));
            assert_eq!(g.obj(src).attached_to,Some(bear));
            assert_eq!(g.card_view(bear).power,Some(if name == "Kaldra Compleat" { 9 } else { 6 }));
            support::record(name);count+=1;continue;
        }
        assert!(!g.battlefield.contains(&src),"{name}");
        assert_eq!(keywords(&g, bear), original[1], "{name}");
        assert_eq!(
            (g.card_view(bear).power, g.card_view(bear).toughness),
            match name {
                "Leering Emblem" | "Wizard's Staff" => (Some(6), Some(6)),
                "Red Mage's Rapier" => (Some(6), Some(4)),
                _ => (Some(4), Some(4)),
            }
        );
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
}

// Two nonhuman hosts and no graveyards, counters or enchantments. Check
// the actual modifier on each attachment, and that the old host recovers.
fn nova(db: &mut mtg_engine::CardDb, name: &str, oracle: &str) {
    let mut own = vec![name, "Test Flyer", "Test Bear", "Test Hidden"];
    for land in ["Plains", "Mountain", "Forest", "Swamp", "Island"] {
        own.extend([land; 5]);
    }
    let state=serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":own,"hand":["Disenchant"],"library":["Plains"]},
        {"battlefield":["Test Bear"],"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let id = g.battlefield[0];
    let f = g.battlefield[1];
    let b = g.battlefield[2];
    if name == "Gavel of the Righteous" {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(mtg_engine::card::CounterKind::Named("CHARGE".into()), 2);
        g.refresh();
    }
    for bad in [
        id,
        g.battlefield[3],
        g.battlefield[4],
        *g.battlefield.last().unwrap(),
    ] {
        assert!(equip(&g, id, bad).is_none(), "{name} illegal host");
    }
    let stats = |s: &Game, c| {
        let v = s.card_view(c);
        (v.power.unwrap() - 4, v.toughness.unwrap() - 4)
    };
    let delta = match name {
        "Adaptive Omnitool" | "Bearded Axe" | "Nettlecyst" | "Thran Power Suit" => (1, 1),
        "Banshee's Blade"
        | "Excalibur II"
        | "Bonehoard"
        | "Mace of the Valiant"
        | "Opaline Bracers"
        | "Stoneforge Masterwork" => (0, 0),
        "Staff of Titania" => (5, 5),
        "Cranial Ram" => (1, 1),
        "Pennon Blade" | "Kemba's Banner" => (3, 3),
        "Hexgold Hoverwings" => (1, 0),
        _ => oracle
            .split_once("Equipped creature gets ")
            .map_or((0, 0), |(_, s)| {
                let (x, y) = s.split_once('/').unwrap();
                (
                    x.parse().unwrap(),
                    y.trim_end_matches('.')
                        .split(|c: char| !(c.is_ascii_digit() || c == '+' || c == '-'))
                        .next()
                        .unwrap()
                        .parse()
                        .unwrap(),
                )
            }),
    };
    for (i, (host, other)) in [(f, b), (b, f)].into_iter().enumerate() {
        let a=if name=="Gavel of the Righteous"{g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index:1,choices,..} if choices.targets==vec![vec![Target::Object(host)]]))}else{equip(&g,id,host)}.unwrap_or_else(||panic!("{name} no equip {i}"));
        g.submit(A, a).unwrap();
        resolve(&mut g);
        assert_eq!(g.obj(id).attached_to, Some(host), "{name}");
        assert_eq!(stats(&g, other), (0, 0), "{name} old host");
        assert_eq!(
            stats(&g, host),
            if name == "Stoneforge Masterwork" {
                (i as i32, i as i32)
            } else if name == "Gavel of the Righteous" {
                (1 - i as i32, 1 - i as i32)
            } else {
                delta
            },
            "{name}"
        );
    }
    if g.card_view(id)
        .keywords
        .contains(&mtg_engine::card::Keyword::Indestructible)
    {
        return;
    }
    g.submit(
        A,
        Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
    )
    .unwrap();
    resolve(&mut g);
    assert_eq!(stats(&g, b), (0, 0), "{name}");
    assert!(!g.battlefield.contains(&id), "{name}");
}

#[allow(dead_code, unused_imports)]
mod attachment209 {
    use mtg_engine::decision::Purpose;
    use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Step, Target};
    const A: PlayerId = PlayerId(0);
    const B: PlayerId = PlayerId(1);
    include!("../src/aurora_spell_common.rs");
    fn board(db: &mut mtg_engine::CardDb) -> Game {
        let scene = serde_json::json!({"name":"attachment","players":[
            {"battlefield":["Runeclaw Bear","Walking Corpse","Forest"],"library":["Forest","Plains","Island","Swamp"],"life":40},
            {"battlefield":["Rumbling Baloth","Wind Drake"],"library":["Island","Island","Plains"],"life":40}
        ],"start":{"turn":5,"active":0,"phase":"main1"}});
        let mut g =
            mtg_engine::scenario::build(db, &serde_json::from_value(scene).unwrap()).unwrap();
        for _ in 0..3 {
            mana(&mut g, db, A);
        }
        g
    }
    pub(super) fn verify(db: &mut mtg_engine::CardDb, n: &str) -> bool {
        use Keyword::*;
        let (price, stat) = match n {
            "Hulkbuster Armor" => (6, (9, 9)),
            "Ninja's Kunai" => (1, (2, 2)),
            "Pathway Arrows" | "Power Fist" => (2, (2, 2)),
            "Lotus Ring" => (3, (5, 5)),

            "Commander's Plate" => (5, (5, 5)),
            "Bard's Bow" => (6, (4, 4)),
            "Samurai's Katana" => (5, (4, 4)),
            "Ninja's Blades" => (2, (3, 3)),
            "Machinist's Arsenal" => (4, (4, 4)),
            "Bladehold War-Whip" => (5, (2, 2)),

            "The Key to the Vault" => (3, (2, 2)),
            _ => return false,
        };
        let mut g = board(db);
        mana(&mut g, db, A);
        let src = put(&mut g, db, A, n, Hand);
        cast(&mut g, src, vec![]);
        let j = find(&g, A, n);
        let first = find(&g, A, "Runeclaw Bear");
        let second = find(&g, A, "Walking Corpse");
        let foe = find(&g, B, "Rumbling Baloth");
        let hidden = put(&mut g, db, A, "Sphinx of Jwar Isle", Battlefield);
        let action = |g: &Game, h| {
            g.legal_actions_of_card(A,j).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Object(h)])))
        };
        assert!(action(&g, foe).is_none() && action(&g, hidden).is_none());
        let paid = |g: &Game| {
            g.battlefield
                .iter()
                .filter(|&&k| {
                    g.obj(k).controller == A
                        && g.chars(k).is(mtg_engine::card::CardType::Land)
                        && g.obj(k).tapped
                })
                .count()
        };
        for h in [first, second] {
            let a = action(&g, h).unwrap();
            let prior = g.obj(j).attached_to;
            let old = paid(&g);
            act(&mut g, a);
            assert_eq!(paid(&g), old + price);
            let mut moved_host = g.clone();
            let k = put(&mut moved_host, db, A, "Unsummon", Hand);
            act(&mut moved_host, Action::cast(k, vec![Object(h)]));
            pass(&mut moved_host);
            moved(&moved_host, h, Hand);
            assert_eq!(moved_host.obj(j).attached_to, prior);
            pass(&mut g);
            assert_eq!(g.obj(j).attached_to, Some(h));
            let other = if h == first { second } else { first };
            assert_eq!(pt(&g, h), stat);
            assert_eq!(pt(&g, other), (2, 2));
            let key = match n {
                "Hulkbuster Armor" => Some(Flying),
                "Lotus Ring" => Some(Vigilance),
                "Bladehold War-Whip" => Some(DoubleStrike),
                "Power Fist" | "Samurai's Katana" => Some(Trample),
                "Bard's Bow" => Some(Reach),
                _ => None,
            };
            if let Some(k) = key {
                assert!(kw(&g, h, k.clone()) && !kw(&g, other, k));
            }
            if matches!(n, "Ninja's Kunai" | "Pathway Arrows") {
                assert!(!g.activated_of(h).is_empty() && g.activated_of(other).is_empty());
            }
            if n == "Lotus Ring" {
                assert!(
                    !g.mana_abilities_of(h).is_empty() && g.mana_abilities_of(other).is_empty()
                );
            }
        }
        if n == "Commander's Plate" {
            let x = put(&mut g, db, A, "Wrath of God", Hand);
            cast(&mut g, x, vec![]);
            moved(&g, second, Graveyard);
        } else {
            let x = put(&mut g, db, A, "Unsummon", Hand);
            cast(&mut g, x, vec![Object(second)]);
            moved(&g, second, Hand);
        }
        assert_eq!(g.obj(j).attached_to, None);
        assert!(g.battlefield.contains(&j));
        true
    }
}
