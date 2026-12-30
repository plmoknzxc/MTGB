mod support;

use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, Decision, PlayerId};
use mtgb_sa::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const OTHER: &str = "Unrelated Legend";

#[test]
fn keep_one_same_name_per_controller() {
    let mut db =
        catalog_db(&["Name:Kirin Sanctuary\nManaCost:1\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature | AddKeyword$ Indestructible","Name:Test Shelter\nManaCost:1\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature | AddToughness$ 1","Name:Unrelated Legend\nManaCost:G\nTypes:Legendary Creature Bear\nPT:9/9"]);
    let mut tested = 0;
    for card in CARDS {
        let Some(types) = card.script.lines().find_map(|s| s.strip_prefix("Types:")) else {
            continue;
        };
        if !["Legendary", "Creature"]
            .iter()
            .all(|t| types.split_whitespace().any(|x| x == *t))
        {
            continue;
        }
        let name = card.name;
        // Simultaneous duplicates isolate the legend rule from cast, clone, and enter choices.
        if crate::catalog_combat::eclipse::dfc(card) || matches!(name,
            "1996 World Champion" | "The Keeper of the Yellow Hat" | "Fluros of Myra's Marvels"
            | "Kharis & The Beholder" | "The Covert Blue Mage" | "P-Joven and Chandler"
            | "Alania, Divergent Storm"
            | "Spider-Man 2099" | "The Marvelous Scientist" | "Squall, Gunblade Duelist"
            | "Gyrus, Waker of Corpses"
            | "Arachne, Psionic Weaver"
            | "Aragorn, the Uniter"
            | "Azlask, the Swelling Scourge"
            | "Baron Helmut Zemo"
            | "Black Panther, Wakandan King"
            | "Brimaz, Blight of Oreskos"
            | "Captain Jean-Luc Picard"
            | "Cayth, Famed Mechanist"
            | "Darigaaz Reincarnated"
            | "Deadpool, Trading Card"
            | "Eluge, the Shoreless Sea"
            | "Emrakul, the Aeons Torn"
            | "Emrakul, the Exigent Doom"
            | "Emrakul, the Promised End"
            | "Eshki, Temur's Roar"
            | "Flubs, the Fool"
            | "Gollum, Riddle Master"
            | "Gonti, Night Minister"
            | "Henry Wu, InGen Geneticist"
            | "Jason Bright, Glowing Prophet"
            | "Kai Winn, Faithless Leader"
            | "Koh, the Face Stealer"
            | "Kozilek, the Broken Reality"
            | "Lady Loki, Agent of Chaos"
            | "Leonardo, Sewer Samurai"
            | "Lily Bowen, Raging Grandma"
            | "Mimeoplasm, Revered One"
            | "Minthara of the Absolute"
            | "Olag and Miau, New Friends"
            | "Overseer of Vault 76"
            | "Polukranos, Unchained"
            | "Rin and Seri, Inseparable"
            | "Rohgahh, Kher Keep Overlord"
            | "Rory Williams"
            | "Saheeli, Radiant Creator"
            | "Sakashima of a Thousand Faces"
            | "Sakashima the Impostor"
            | "Salacinder and Soot, Rascals"
            | "Sin, Unending Cataclysm"
            | "Syr Joshua and Syr Saxon"
            | "The Beast, Deathless Prince"
            | "The Fourteenth Doctor"
            | "The Ghoul, Gunslinger"
            | "The Kingpin of Crime"
            | "The Mimeoplasm"
            | "Ulalek, Fused Atrocity"
            | "Ulamog, the Defiler"
            | "Ulasht, the Hate Seed"
            | "Urtet, Remnant of Memnarch"
            | "Vial Smasher the Fierce"
            | "Zabaz, the Glimmerwasp"
            | "Abby, Merciless Soldier"
            | "Alistair, the Brigadier"
            | "Anafenza, the Foremost"
            | "Ant-Man, Reformed Rogue"
            | "Ao, the Dawn Sky"
            | "Asmoranomardicadaistinaculdacar"
            | "Avacyn, Angel of Horror"
            | "Ayula, Queen Among Bears"
            | "Colonel Autumn"
            | "Daghatar the Adamant"
            | "Denry Klin, Editor in Chief"
            | "Endrek Sahr, Master Breeder"
            | "Gandalf, Westward Voyager"
            | "Haru, Hidden Talent"
            | "Hogaak, Arisen Necropolis"
            | "Kozilek, the Great Distortion"
            | "Kratos, Stoic Father"
            | "Lae'zel, Githyanki Warrior"
            | "Lagrella, the Magpie"
            | "Liesa, Shroud of Dusk"
            | "Lord Xander, the Collector"
            | "Marath, Will of the Wild"
            | "Massimo, the Magician"
            | "Neera, Wild Mage"
            | "Omarthis, Ghostfire Initiate"
            | "Pantlaza, Sun-Favored"
            | "Pramikon, Sky Rampart"
            | "Rayami, First of the Fallen"
            | "Sauron, the Dark Lord"
            | "Sekki, Seasons' Guide"
            | "Sethron, Hurloon General"
            | "Skeleton Ship"
            | "Slinza, the Spiked Stampede"
            | "Sliver Weftwinder"
            | "Talion, the Kindly Lord"
            | "The Everforger"
            | "The Master, Formed Anew"
            | "Toph, Hardheaded Teacher"
            | "Varis, Silverymoon Ranger"
            | "Veko, Death's Doorkeeper"
            | "Verazol, the Split Current"
            | "Vorinclex, Voice of Hunger"
            | "Vren, the Relentless"
            | "Vrestin, Menoptra Leader"
            | "Xantcha, Sleeper Agent"
            | "Ygra, Eater of All"
            | "Ardbert, Warrior of Darkness"|"Arixmethes, Slumbering Isle"|"Calix, Guided by Fate"|"Chameleon, Master of Disguise"|"Crovax the Cursed"|"Duggan, Private Detective"|"Edgar Markov"|"Emrakul, the World Anew"|"Go-Shintai of Life's Origin"|"Greensleeves, Maro-Sorcerer"|"Haakon, Stromgald Scourge"|"Hei Bai, Spirit of Balance"|"Herigast, Erupting Nullkite"|"Hidetsugu and Kairi"|"High Perfect Morcant"|"Hydro-Man, Fluid Felon"|"Karametra, God of Harvests"|"Maralen, Fae Ascendant"|"Millicent, Restless Revenant"|"Morophon, the Boundless"|"Primo, the Unbounded"|"Rakdos, Lord of Riots"|"Rendmaw, Creaking Nest"|"Rukarumel, Biologist"|"Saskia the Unyielding"|"Sefris of the Hidden Ways"|"Swordsman, Sharp Scoundrel"|"The Eighth Doctor"|"The Fantastic Four"|"Thorin, King of Durin's Folk"|"Ultron the Annihilator"|"Umbris, Fear Manifest"|"Umori, the Collector"|"Uro, Titan of Nature's Wrath"|"Volo, Guide to Monsters") {
            let setup=serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":["Test Shelter",name,name,OTHER],"library":["Forest"]},
                {"battlefield":["Test Shelter",name],"library":["Island"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
            let mut game=scenario::build(&mut db,&setup).unwrap();
            let find=|owner,n:&str| game.battlefield.iter().copied().filter(|&id|game.obj(id).controller==owner && game.obj(id).def.name==n).collect::<Vec<_>>();
            let pair=find(A,name);
            assert_eq!(pair.len(),2,"{name}");
            let opponent=find(B,name)[0];
            let unrelated=find(A,OTHER)[0];
            if matches!(game.pending(),Decision::Priority{..}) {game.submit(A,Action::Pass).unwrap();}
            if matches!(name,"Sakashima of a Thousand Faces"|"Syr Joshua and Syr Saxon") {
                assert!(matches!(game.pending(),Decision::Priority{..}),"{name}");
                for id in [opponent,unrelated,pair[0],pair[1]] {assert!(game.battlefield.contains(&id));}
                support::record(name);
                tested+=1;
                continue;
            }
            let Decision::PickCards{player:A,purpose:Purpose::LegendKeep,options,min:1,max:1,..}=game.pending() else {panic!("{name} {:?}",game.pending())};
            assert_eq!(options.len(),2,"{name}");
            for i in 0..2{
                assert!(options.contains(&pair[i]));
                let mut branch=game.clone();
                branch.submit(A,Action::PickCards{cards:vec![pair[i]]}).unwrap();
                if name == "Rayami, First of the Fallen" {
                    // Several identical exile replacements apply. Choose one before checking the zone change.
                    for _ in 0..8 {
                        if !branch.battlefield.contains(&pair[1-i]) { break; }
                        assert!(matches!(branch.pending(),Decision::PickOptions{purpose:Purpose::ReplacementOrder,..}),"{:?}",branch.pending());
                        let (who,answer)=scenario::default_answer(&branch).unwrap();
                        branch.submit(who,answer).unwrap();
                    }
                }
                for id in [opponent,unrelated,pair[i]] {assert!(branch.battlefield.contains(&id),"{name}");}
                assert!(!branch.battlefield.contains(&pair[1-i]),"{name}");
                // An opposing replacement can exile the duplicate instead of letting it die.
                let destination = if matches!(name, "Anafenza, the Foremost" | "Darigaaz Reincarnated" | "Vren, the Relentless" | "Valentin, Dean of the Vein" | "Rayami, First of the Fallen") {
                    &branch.player(A).exile
                } else {
                    &branch.player(A).graveyard
                };
                assert!(destination.iter().any(|&id|branch.obj(id).moved_from==Some(pair[1-i])),"{name}");
            }
            tested+=1;
            support::record(name);
            continue;
        }
        let mut own = vec![name, OTHER];
        if matches!(name, "Haldir, Lórien Lieutenant" | "M.O.D.O.K.") {
            // The old Haldir has no counters. Two M.O.D.O.K.s would kill the opposing copy.
            own.push("Test Shelter");
        }
        // Let both existing Kirins survive the old copy's destroy trigger.
        if name == "Celestial Kirin" { own.push("Kirin Sanctuary"); }
        if matches!(name,"Tishana, Voice of Thunder"|"Reyhan, Last of the Abzan") { own.push("Test Shelter"); }
        if matches!(name,"Mikaeus, the Lunarch"|"Soramaro, First to Dream"|"Kagemaro, First to Suffer"|"Masumaro, First to Live"|"Multani, Maro-Sorcerer"|"Dakkon Blackblade"|"Molimo, Maro-Sorcerer"){own.push("Test Shelter");}
        let devour = matches!(name,"Shimatsu the Bloodcloaked"|"Thromok the Insatiable");
        if matches!(name, "Grakmaw, Skyclave Ravager" | "Maga, Traitor to Mortals" | "Yorvo, Lord of Garenbrig") {
            // The existing copies were placed directly in the fixture without entry counters.
            own.push("Test Shelter");
        }
        if devour || matches!(name,"Ghave, Guru of Spores"|"Slurrk, All-Ingesting"|"The Spike Cactus"|"Gargantos, the Endbringer") {own.push("Test Shelter");}
        let cost = card
            .script
            .lines()
            .find_map(|s| s.strip_prefix("ManaCost:"))
            .unwrap();
        for unit in cost.split_whitespace() {
            own.extend(match unit {
                // Pay the colored half of monocolored hybrid symbols.
                "C" => vec!["Wastes"],
                "X" | "W" | "WB" | "WU" | "2W" => vec!["Plains"],
                "U" | "UR" | "UB" | "2U" => vec!["Island"],
                "B" | "BR" | "PB" | "BP" | "BG" | "2B" => vec!["Swamp"],
                "R" | "RW" | "2R" => vec!["Mountain"],
                "G" | "GU" | "RG" | "GW" | "2G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap_or_else(|_|panic!("{name}: {n}"))],
            });
        }
        if card.chain.is_some_and(|c|c.target=="zone_jedit"){own.push("Forest");}
        if card.chain.is_some_and(|c|c.target=="EitherWard"){own.extend(["Forest";2]);}
        // Three Kaerveks give one another -2/-2. Cover that simultaneous
        // state-based action separately from the two surviving choices.
        let rival = if name == "Kaervek, the Spiteful" {
            OTHER
        } else {
            name
        };
        let mut opposing_board = vec![rival];
        match name {
            "Captain Pike, Fullness of Time" => opposing_board.push("Island"),
            "Korlash, Heir to Blackblade" => opposing_board.push("Swamp"),
            "Molten Man, Inferno Incarnate" => opposing_board.push("Mountain"),
            "Multani, Yavimaya's Avatar" | "Mythweaver Poq" | "Sandman, Shifting Scoundrel" =>
                opposing_board.push("Forest"),
            _ => {}
        }
        if matches!(name,"Adamaro, First to Desire"|"Kiyomaro, First to Stand"|"Kurbis, Harvest Celebrant"|"Moritte of the Frost") { own.push("Test Shelter"); }
        if matches!(name,"Braulios of Pheres Band"|"Lumra, Bellow of the Woods"|"Lt. Arex, Ever-Adapting"|"Old Man Willow") { opposing_board.push("Forest"); }
        let yard=match name {
            "Melek, Reforged Researcher"=>vec!["Shock"],
            "Proft, Sinister Mastermind" => vec!["Forest"; 7],
            "Old Stickfingers"=>vec!["Runeclaw Bear"],
            _=>vec![],
        };
        let library=match name {
            "Sauron, Lord of the Rings" => vec!["Island"; 8],
            "Old Stickfingers"=>vec!["Memnite";2],
            "Kozilek, Butcher of Truth"=>vec!["Island";6],
            _=>vec!["Island";2],
        };
        let fixture = serde_json::from_value(json!({
            "name":name,
            "players":[
                {"hand":[name],"battlefield":own,"graveyard":yard,"library":library},
                {"battlefield":opposing_board,"graveyard":yard,"hand":if matches!(name,"Adamaro, First to Desire"|"Tishana, Voice of Thunder"){vec!["Forest"]}else{vec![]},"library":["Island","Island"]}
            ],
            "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let id = |who, title| {
            *g.battlefield
                .iter()
                .find(|&&o| g.obj(o).owner == who && g.obj(o).def.name == title)
                .unwrap_or_else(|| panic!("{name}: missing {title} for {who:?}"))
        };
        let old = id(A, name);
        let opposing = id(B, rival);
        let other = id(A, OTHER);
        let card_id = g.player(A).hand[0];
        let cast = if card.chain.is_some_and(|c| c.target=="ExtraMana") {
            // The first Chorus requires an explicit zero when casting another.
            g.legal_actions_of_card(A,card_id).into_iter()
                .find(|a|matches!(a,Action::Cast{choices,..} if choices.announced==[0])).unwrap()
        } else {
            let mut action = Action::cast(card_id,vec![]);
            if cost.split_whitespace().any(|c|c=="X") {
                if let Action::Cast { choices, .. } = &mut action { choices.x=1; }
            }
            action
        };
        if matches!(name, "Codie, Vociferous Codex" | "Llawan, Cephalid Empress") {
            // Codie prevents our permanent spells and the opposing Llawan prevents our
            // blue creatures. Putting a second copy onto the battlefield is legal.
            assert!(g.check_action(A, &cast).is_err());
            let second = g.create_card(A, db.get(name).unwrap(), mtg_engine::Zone::Battlefield);
            g.refresh();
            g.submit(A, Action::Pass).unwrap();
            let Decision::PickCards { player: A, purpose: Purpose::LegendKeep, options, min: 1, max: 1, .. } = g.pending()
                else { panic!("{name}: {:?}", g.pending()) };
            assert_eq!(options.len(), 2);
            assert!(options.contains(&old) && options.contains(&second));
            for (keep, lose) in [(old, second), (second, old)] {
                let mut branch = g.clone();
                branch.submit(A, Action::PickCards { cards: vec![keep] }).unwrap();
                assert!(branch.battlefield.contains(&keep) && branch.battlefield.contains(&opposing));
                assert!(!branch.battlefield.contains(&lose));
                assert!(branch.player(A).graveyard.iter().any(|&id| branch.obj(id).moved_from == Some(lose)));
            }
            tested += 1;
            support::record(name);
            continue;
        }
        g.submit(A,cast).unwrap();
        if name == "Gustha Ebbasdotter" {
            // It is A's turn, not an opponent's turn. The first spell must not trigger Gustha.
            assert_eq!(g.stack.len(), 1);
        }
        if name=="Maelstrom Wanderer" {support::resolve_double_cascade(&mut g);}
        if name=="Surtr, Fiery Jötun" {
            g.submit(A,Action::PickTargets{targets:vec![mtg_engine::Target::Player(B)]}).unwrap();
        }
        if matches!(name,"Jhoira, Weatherlight Captain"|"Surtr, Fiery Jötun"|"Abigale, Poet Laureate"){
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.stack[1].source,old);
        }
        let source = g.stack[0].source;
        if name=="Old Stickfingers" {
            // The X=1 cast trigger changes the original copy before the new one enters.
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.card_view(old).toughness,Some(1));
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
            assert_eq!(g.stack.len(),1);
            assert_eq!(g.player(A).graveyard.len(),2);
            assert_eq!(g.obj(g.player(A).graveyard[1]).card.name,"Memnite");
            assert_eq!(g.card_view(old).toughness,Some(2));
            assert_eq!(g.card_view(opposing).toughness,Some(1));
        }
        if card.chain.is_some_and(|c| c.target.ends_with("190") || c.target.ends_with("193") || c.target.ends_with("194") || c.target.ends_with("195") || c.target.ends_with("197") || c.target.ends_with("198") || c.target.ends_with("199")) || matches!(name, "Glóin, Dwarf Emissary" | "Jenson Carthalion, Druid Exile" | "Ramos, Dragon Engine"
                | "Basim Ibn Ishaq" | "Celestial Kirin" | "Cloudhoof Kirin" | "Infernal Kirin" |
                "Quandrix, the Proof" | "Imoti, Celebrant of Bounty" | "Skyfire Kirin" | "Jamie McCrimmon" | "Prossh, Skyraider of Kher" |
                "Rashmi and Ragavan" | "Kozilek, Butcher of Truth" | "The First Sliver" | "Ulamog, the Infinite Gyre" | "Chulane, Teller of Tales" | "Tibor and Lumia" | "Iceman and Firestar"
                | "Circu, Dimir Lobotomist" | "Gev, Scaled Scorch" | "Liberator, Urza's Battlethopter"
                | "Lozhan, Dragons' Legacy" | "Momir Vig, Simic Visionary" | "Ms. Bumbleflower"
                | "Providence of Night" | "Rashmi, Eternities Crafter" | "Sauron, Lord of the Rings"
                | "Shanid, Sleepers' Scourge" | "Spider-Man India" | "Teval, Arbiter of Virtue"
                | "Thurid, Mare of Destiny" | "Traxos, Scourge Eternal"
                | "Selvala, Eager Trailblazer" | "Traxos, Scourge of Kroog" | "Hikari, Twilight Guardian"
                | "Emperor Mihail II" | "God-Eternal Oketra" | "Jodah, the Unifier" | "Silk, Web Weaver") {
            // Finish the old copy's cast triggers before resolving the new one.
            // Hikari must decline the exile so both keep choices are still reachable.
            for _ in 0..32 {
                let action = match g.pending() {
                    Decision::Priority { .. } if g.stack.len()==1 => break,
                    Decision::PickCards {player:A, purpose:Purpose::LegendKeep, options, min:1,max:1,..}
                        if matches!(name,"Providence of Night"|"Thurid, Mare of Destiny") => {
                        // The copy resolves first. Retain the original nontoken legend
                        // here, then exercise both choices when the actual spell enters.
                        assert_eq!(options.len(), 2);
                        assert!(options.contains(&old));
                        let token=*options.iter().find(|&&id|id!=old).unwrap();
                        assert!(g.obj(token).token);
                        assert_eq!(g.obj(token).card.name, name);
                        Action::PickCards {cards:vec![old]}
                    }
                    Decision::PickTargets {options,..} if name == "Lozhan, Dragons' Legacy" => {
                        let target=mtg_engine::Target::Player(B);
                        assert!(options.contains(&target));
                        Action::PickTargets{targets:vec![target]}
                    }
                    Decision::PickTargets {options,..} if name=="Ulamog, the Infinite Gyre" => {
                        let land=options.into_iter().find(|t| matches!(t,mtg_engine::Target::Object(id) if g.obj(*id).card.name=="Forest")).unwrap();
                        Action::PickTargets{targets:vec![land]}
                    }
                    Decision::PickTargets {options,..} if name=="Ulamog, the Ceaseless Hunger" => {
                        let targets=options.into_iter().filter(|t|matches!(t,mtg_engine::Target::Object(id) if *id!=old && *id!=opposing && *id!=other)).take(2).collect();
                        Action::PickTargets{targets}
                    }
                    Decision::PickOptions { purpose: Purpose::Optional, .. } =>
                        Action::PickOptions { picks: vec![1] },
                    _ => scenario::default_answer(&g).unwrap().1,
                };
                let who = g.pending().player().unwrap();
                g.submit(who, action).unwrap();
            }
            assert_eq!(g.stack.len(),1,"{name}");
            assert_eq!(g.stack[0].source,source);
            assert!(g.battlefield.contains(&old));
        }
        if name=="Norin the Wary" {
            assert_eq!(g.stack.len(),3);
            assert_eq!(g.stack[2].source,opposing);
            assert_eq!(g.stack[1].source,old);
        }
        if card.chain.is_some_and(|c| c.target == "action_mutagen_creature") {
            // Both existing copies trigger on either player's creature cast.
            // APNAP puts the opponent's trigger on top, before the new legend enters.
            assert_eq!(g.stack.len(), 3);
            for (who, src) in [(B, opposing), (A, old)] {
                let top = g.stack.last().unwrap();
                assert_eq!((top.controller, top.source), (who, src));
                g.submit(A, Action::Pass).unwrap();
                g.submit(B, Action::Pass).unwrap();
                let made: Vec<_> = g.battlefield.iter().copied()
                    .filter(|&id| g.obj(id).token && g.obj(id).controller == who).collect();
                assert_eq!(made.len(), 1);
                assert_eq!(g.obj(made[0]).card.name, "Mutagen Token");
            }
            assert_eq!(g.stack.len(), 1);
        }
        if matches!(name,"Kyoki, Sanity's Eclipse"|"Sam Kirk, Xenoanthropologist") {
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.stack[1].source,if name.starts_with("Kyoki"){old}else{opposing});
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
            assert_eq!(g.stack.len(),1);
            if name.starts_with("Sam Kirk") {
                assert!(g.battlefield.iter().any(|&i|g.obj(i).token && g.obj(i).controller==B));
            }
        }
        if name=="Kodama of the South Tree" {
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.stack[1].source,old);
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
            assert_eq!(g.card_view(other).power,Some(10));
        }
        if name == "Madame Hydra" {
            // The old copy sees its controller cast a Villain, before the legend choice.
            assert_eq!(g.stack.len(), 2);
            assert_eq!(g.stack[1].source, old);
            g.submit(A, Action::Pass).unwrap();
            g.submit(B, Action::Pass).unwrap();
            assert_eq!(g.stack.len(), 1);
            let made: Vec<_> = g.battlefield.iter().copied().filter(|&id| g.obj(id).token).collect();
            assert_eq!(made.len(), 1);
            assert_eq!(g.obj(made[0]).controller, A);
            assert!(g.characteristics(made[0]).types.has_subtype("Villain"));
        }
        if card.chain.is_some_and(|c| c.event == "cast_enchantment")
            && card.script.contains("Enchantment Creature ")
        {
            assert_eq!(g.stack.len(), 2, "{name}");
            assert_eq!(g.stack.last().unwrap().source, old);
            g.submit(A, Action::Pass).unwrap();
            g.submit(B, Action::Pass).unwrap();
            assert_eq!(g.player(A).life, 21, "{name}");
            assert_eq!(g.player(A).hand.len(), 1, "{name}");
            assert_eq!(g.stack.len(), 1);
        }
        g.submit(A, Action::Pass).unwrap();
        g.submit(B, Action::Pass).unwrap();
        if name=="Exava, Rakdos Blood Witch" {
            assert!(matches!(g.pending(),Decision::PickOptions{player:A,purpose:Purpose::Optional,..}));
            g.submit(A,Action::yes(false)).unwrap();
        }
        if name=="Iron Man, Tony Stark" {
            assert_eq!(g.stack.len(),1);
            assert!(g.battlefield.iter().any(|&id|g.obj(id).token && g.characteristics(id).types.has_subtype("Robot")));
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if matches!(name,"Bounteous Kirin"|"Iron Man, Bleeding Edge") {
            assert!(matches!(g.pending(),Decision::PickOptions{player:A,source:Some(id),purpose:Purpose::Optional,..} if id==old));
            g.submit(A,Action::yes(false)).unwrap();
            assert_eq!(g.stack.len(),1);
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if name=="Abigale, Poet Laureate" {
            assert_eq!(g.stack.len(),1);
            assert!(g.obj(old).ext.prepared);
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if name=="Jhoira, Weatherlight Captain"||name=="Surtr, Fiery Jötun" {
            assert_eq!(g.stack.len(),1);
            if name=="Surtr, Fiery Jötun" {assert_eq!(g.player(B).life,17);}
            else {assert_eq!(g.player(A).hand.len(),1);}
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if name=="Sol'kanar the Swamp King" {
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.player(B).life,21);
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
            assert_eq!(g.player(A).life,21);
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if name=="The Vision and Scarlet Witch" {
            // The old copy saw the spell cast and resolved its trigger above it.
            assert_eq!(g.stack.len(),1);
            assert_eq!(g.player(A).pool.counts(),[0,0,0,1,0,0]);
            assert_eq!(g.card_view(old).power,Some(4));
            assert_eq!(g.card_view(opposing).power,Some(3));
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if name=="General Ferrous Rokiric" {
            assert_eq!(g.stack.len(),1);
            assert!(g.battlefield.iter().any(|&id|g.obj(id).token && g.obj(id).controller==A &&
                g.characteristics(id).types.has_subtype("Golem") && g.card_view(id).power==Some(4)));
            for who in [A,B]{g.submit(who,Action::Pass).unwrap();}
        }
        if name=="The Lord of Pain" {
            // Both Lords saw the first spell. Resolve both before the legend choice.
            assert_eq!((g.player(A).life,g.player(B).life),(20,15));
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.stack[1].source,old);
            for who in [A,B]{g.submit(who,Action::Pass).unwrap();}
            assert_eq!((g.player(A).life,g.player(B).life),(20,10));
            assert_eq!(g.stack.len(),1);
            for who in [A,B]{g.submit(who,Action::Pass).unwrap();}
        }
        if name=="Lucky the Pizza Dog" {
            assert_eq!(g.stack.len(),1);
            assert!(g.battlefield.iter().any(|&id|g.obj(id).token && g.characteristics(id).types.has_subtype("Food")));
            g.submit(A,Action::Pass).unwrap();
            g.submit(B,Action::Pass).unwrap();
        }
        if devour {g.submit(A,Action::PickCards{cards:vec![]}).unwrap();}
        // The spell cast exiles both existing Norins first. The same-name
        // choice occurs only when the old copy returns at the end step.
        let (old,opposing) = if name=="Norin the Wary" {
            for _ in 0..64 {
                if matches!(g.pending(),Decision::PickCards{purpose:Purpose::LegendKeep,..}){break;}
                let (p,action)=scenario::default_answer(&g).unwrap();
                g.submit(p,action).unwrap();
            }
            let returned=|before| *g.battlefield.iter().find(|&&id|
                g.obj(id).moved_from.is_some_and(|exiled|g.obj(exiled).moved_from==Some(before))
            ).expect("Norin returned from exile");
            (returned(old),returned(opposing))
        } else { (old,opposing) };
        if name=="Kevin, Questing Dragon" {
            assert!(matches!(g.pending(),Decision::PickCards{player:A,purpose:Purpose::Sacrifice,min:0,ref options,..} if options.contains(&old) && options.contains(&other)));
            g.submit(A,Action::PickCards{cards:vec![]}).unwrap();
        }
        if name=="Tesak, Judith's Hellhound" {
            // Both Tesaks provide unleash. Decline each independent replacement.
            for _ in 0..2 {
                assert!(matches!(g.pending(),Decision::PickOptions{player:A,purpose:Purpose::Optional,..}));
                g.submit(A,Action::PickOptions{picks:vec![1]}).unwrap();
            }
        }
        if name=="Moritte of the Frost" {
            assert!(matches!(g.pending(),Decision::PickCards{player:A,purpose:Purpose::CopyChoice,min:0,ref options,..} if options.contains(&old)));
            g.submit(A,Action::PickCards{cards:vec![]}).unwrap();
        }
        if name == "Rick, Steadfast Leader" {
            use mtg_engine::decision::Opt;
            // Choose the incoming Rick's two keywords before checking the legend rule.
            let Decision::PickOptions { player: A, source: Some(id), purpose: Purpose::ChooseEffect,
                options, min: 1, max: 1 } = g.pending() else { panic!("{name}: {:?}", g.pending()) };
            assert_eq!(g.obj(id).card.name, name);
            assert_ne!(id, old);
            assert!(matches!(options.as_slice(), [Opt::Mode(0), Opt::Mode(1), Opt::Mode(2)]));
            g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
        }
        if matches!(name, "Iona, Shield of Emeria" | "Nyota Uhura, Communications"
            | "Spider-Punk" | "Stenn, Paranoid Partisan") {
            // Resolve the entering copy’s replacement choices before applying the legend rule.
            for _ in 0..8 {
                if matches!(g.pending(), Decision::PickCards { purpose: Purpose::LegendKeep, .. }) { break; }
                let (who, answer) = scenario::default_answer(&g).unwrap();
                g.submit(who, answer).unwrap();
            }
        }
        if matches!(name, "Council of Reeds" | "Sliver Gravemother") {
            assert!(matches!(g.pending(),Decision::Priority{player:A}));
            assert!(g.battlefield.contains(&old) && g.battlefield.contains(&opposing));
            assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).controller==A&&g.obj(id).card.name==name).count(),2);
            tested+=1;
            support::record(name);
            continue;
        }
        let Decision::PickCards {
            player: A,
            purpose: Purpose::LegendKeep,
            options,
            min: 1,
            max: 1,
            ..
        } = g.pending()
        else {
            panic!("{name}: {:?}", g.pending());
        };
        let new = *g
            .battlefield
            .iter()
            .find(|&&o| g.obj(o).moved_from == Some(source))
            .unwrap_or_else(|| {
                panic!(
                    "{name}: source={source:?} choices={options:?} board={:?} grave={:?}",
                    g.battlefield,
                    g.player(A).graveyard
                )
            });
        assert_eq!(options.len(), 2, "{name}");
        assert!(options.contains(&old) && options.contains(&new), "{name}");
        for (keep, lose) in [(old, new), (new, old)] {
            let mut branch = g.clone();
            branch
                .submit(A, Action::PickCards { cards: vec![keep] })
                .unwrap();
            assert!(
                branch.battlefield.contains(&keep) && !branch.battlefield.contains(&lose),
                "{name}"
            );
            assert!(
                branch.battlefield.contains(&opposing) && branch.battlefield.contains(&other),
                "{name}"
            );
            assert_eq!(branch.player(B).graveyard,g.player(B).graveyard);
            if name == "Rick, Steadfast Leader" {
                use mtg_engine::card::Keyword::{FirstStrike, Lifelink, Vigilance};
                // The initial battlefield copy never chose a pair. Only a surviving
                // incoming Rick can grant the selected abilities to our Humans.
                for keyword in [FirstStrike, Vigilance] {
                    assert_eq!(branch.has_keyword(keep, &keyword), keep == new);
                    assert!(!branch.has_keyword(opposing, &keyword));
                }
                assert!(!branch.has_keyword(keep, &Lifelink));
            }
            let grave = &branch.player(A).graveyard;
            if name == "Progenitus" {
                assert_eq!(grave, &g.player(A).graveyard);
                let library=&branch.player(A).library;
                assert_eq!(library.len(),g.player(A).library.len()+1);
                assert_eq!(library.iter().filter(|&&id|branch.obj(id).moved_from==Some(lose)).count(),1);
            } else if matches!(name, "Liesa, Forgotten Archangel" | "Gisa, Glorious Resurrector"
                | "Kalitas, Traitor of Ghet" | "Nemata, Primeval Warden" | "Valgavoth, Terror Eater") {
                // An opposing replacement redirects the losing creature to exile.
                assert_eq!(grave, &g.player(A).graveyard);
                assert_eq!(branch.player(A).exile.len(),g.player(A).exile.len()+1);
                assert_eq!(branch.obj(*branch.player(A).exile.last().unwrap()).moved_from, Some(lose));
                assert!(branch.stack.is_empty());
            } else {
                assert_eq!(grave.len(), g.player(A).graveyard.len()+1, "{name}");
                assert!(grave.starts_with(&g.player(A).graveyard));
                assert_eq!(branch.obj(*grave.last().unwrap()).moved_from, Some(lose), "{name}");
            }
            if name=="Old Stickfingers" {
                assert_eq!(branch.card_view(keep).power,Some(3));
                assert_eq!(branch.card_view(keep).toughness,Some(3));
                assert_eq!(branch.card_view(opposing).toughness,Some(1));
            }
            if card.chain.is_some_and(|c|c.target=="human/all") {
                // Both copies saw the new Human enter, even the one put into
                // the graveyard by the legend rule before targets are chosen.
                assert!(matches!(branch.pending(), Decision::PickOptions {
                    player:A, purpose:Purpose::TriggerOrder, min:2, max:2, ..
                }));
                branch.submit(A, Action::PickOptions { picks:vec![1,0] }).unwrap();
                for id in [other, keep] {
                    let Decision::PickTargets { player:A, options, .. } = branch.pending() else {panic!("{name}")};
                    let target = mtg_engine::Target::Object(id);
                    assert!(options.contains(&target));
                    assert!(!options.contains(&mtg_engine::Target::Object(lose)));
                    branch.submit(A,Action::PickTargets{targets:vec![target]}).unwrap();
                }
                assert_eq!(branch.stack.len(),2);
                for id in [old,new] {
                    assert!(branch.stack.iter().any(|item|item.source==id));
                }
                for _ in 0..2 {
                    branch.submit(A,Action::Pass).unwrap();
                    branch.submit(B,Action::Pass).unwrap();
                }
                for id in [other,keep] {
                    assert!(branch.card_view(id).keywords.iter().any(|k|format!("{k:?}")=="DoubleStrike"));
                }
            }
            if matches!(name,"Will Riker, Assuming Command"|"Foggy Nelson, On Retainer") {
                // The trigger belongs to the incoming copy, even when it leaves.
                if let Decision::PickTargets {player:A, options, ..} = branch.pending() {
                    assert!(options.contains(&mtg_engine::Target::Object(other)));
                    assert_eq!(options.contains(&mtg_engine::Target::Object(old)), keep==old);
                    assert!(!options.contains(&mtg_engine::Target::Object(new)));
                    branch.submit(A,Action::PickTargets{targets:vec![mtg_engine::Target::Object(other)]}).unwrap();
                } else {
                    assert_eq!(keep,new);
                }
                assert_eq!(branch.stack.last().unwrap().source,new);
                branch.submit(A,Action::Pass).unwrap();
                branch.submit(B,Action::Pass).unwrap();
                if name=="Foggy Nelson, On Retainer" {
                    assert_eq!(branch.card_view(other).power,g.card_view(other).power.map(|v|v+1));
                    assert!(branch.card_view(other).keywords.iter().any(|k|format!("{k:?}")=="Hexproof"));
                } else {
                    assert_eq!(branch.card_view(other).power,Some(10));
                }
            }
            if card.chain.is_some_and(|c| c.target=="lostLandOrCreature/own") {
                let Decision::PickTargets { player:A, options, .. } = branch.pending() else {panic!("{name}")};
                let target = mtg_engine::Target::Object(other);
                assert_eq!(options.len(), 2);
                assert!(options.contains(&target) && options.contains(&mtg_engine::Target::Object(keep)));
                branch.submit(A,Action::PickTargets{targets:vec![target]}).unwrap();
                assert_eq!(branch.stack.len(),1);
                assert_eq!(branch.stack[0].source,keep);
                branch.submit(A,Action::Pass).unwrap();
                branch.submit(B,Action::Pass).unwrap();
                assert_eq!(branch.card_view(other).power,Some(10));
            }
            if name == "Sek'Kuar, Deathkeeper" {
                // Only the survivor sees another creature die.
                assert_eq!(branch.stack.len(), 1);
                assert_eq!(branch.stack[0].source, keep);
                branch.submit(A, Action::Pass).unwrap();
                branch.submit(B, Action::Pass).unwrap();
                let made: Vec<_> = branch.battlefield.iter().copied()
                    .filter(|&id| branch.obj(id).token).collect();
                assert_eq!(made.len(), 1);
                assert_eq!(branch.obj(made[0]).controller, A);
                assert!(branch.characteristics(made[0]).types.has_subtype("Graveborn"));
            }
            if card.chain.is_some_and(|c|c.target=="zone_jedit") {
                assert!(matches!(branch.pending(),Decision::PickOptions{purpose:Purpose::TriggerOrder,..}));
                branch.submit(A,Action::PickOptions{picks:vec![1,0]}).unwrap();
                assert_eq!(branch.stack.len(),2);
                for source in [old,new] {
                    assert!(branch.stack.iter().any(|item|item.source==source));
                }
                for choice in [1,0] {
                    branch.submit(A, Action::Pass).unwrap();
                    branch.submit(B, Action::Pass).unwrap();
                    assert!(matches!(branch.pending(),Decision::PickOptions{purpose:Purpose::PayCost,..}));
                    branch.submit(A,Action::PickOptions{picks:vec![choice]}).unwrap();
                }
                assert_eq!(branch.battlefield.iter().filter(|&&id|branch.obj(id).token).count(),1);
            }
            if card.chain.is_some_and(|c|c.target=="zone_minotaur") {
                // Both friendly copies and the opposing copy see the legend-rule death.
                branch.submit(A,Action::PickOptions{picks:vec![1,0]}).unwrap();
                assert_eq!(branch.stack.len(),3);
                assert_eq!(branch.stack.last().unwrap().source,opposing);
                for _ in 0..3 {
                    branch.submit(A, Action::Pass).unwrap();
                    branch.submit(B, Action::Pass).unwrap();
                }
                for (seat,count) in [(A,2),(B,1)] {
                    assert_eq!(branch.battlefield.iter().filter(|&&id|branch.obj(id).token && branch.obj(id).controller==seat).count(),count);
                }
            }
            if name=="Mabel, Valley Hero" {
                // Only the new Mabel entered this turn. Both copies saw it.
                if matches!(branch.pending(),Decision::PickOptions{purpose:Purpose::TriggerOrder,..}){
                    branch.submit(A,Action::PickOptions{picks:vec![1,0]}).unwrap();
                }
                if keep==new{
                    for _ in 0..2 {
                        if let Decision::PickTargets{options,..}=branch.pending(){
                            assert_eq!(options,vec![mtg_engine::Target::Object(new)]);
                            branch.submit(A,Action::PickTargets{targets:options}).unwrap();
                        }
                    }
                    assert_eq!(branch.stack.len(),2);
                    for _ in 0..2{
                        branch.submit(A,Action::Pass).unwrap();
                        branch.submit(B,Action::Pass).unwrap();
                    }
                    assert_eq!(branch.card_view(new).power,Some(3));
                } else {
                    assert!(branch.stack.is_empty());
                }
            }
            if name=="Elas il-Kor, Sadistic Pilgrim" {
                assert!(matches!(branch.pending(),Decision::PickOptions{purpose:Purpose::TriggerOrder,min:2,max:2,..}));
                branch.submit(A,Action::PickOptions{picks:vec![1,0]}).unwrap();
                assert_eq!(branch.stack.len(),2);
            }
            if name=="Saru, Unthreatened" {
                if keep==old {
                    assert!(matches!(branch.pending(),Decision::PickTargets{source:Some(id),..} if id==new));
                    branch.submit(A,Action::PickTargets{targets:vec![mtg_engine::Target::Object(other)]}).unwrap();
                }
                assert_eq!(branch.stack.last().unwrap().targets,vec![vec![mtg_engine::Target::Object(other)]]);
                assert_eq!(branch.stack.last().unwrap().source,new);
            }
            if name=="Sun Ce, Young Conquerer" {
                assert!(matches!(branch.pending(),Decision::PickTargets{source:Some(id),..} if id==new));
                branch.submit(A,Action::PickTargets{targets:vec![mtg_engine::Target::Object(keep)]}).unwrap();
                assert_eq!(branch.stack.last().unwrap().source,new);
            }
            if matches!(name, "Beregond of the Guard" | "Erkenbrand, Lord of Westfold") {
                // Both Humans saw the entry before the legend rule removed one.
                assert!(matches!(branch.pending(), Decision::PickOptions {
                    player: A, purpose: Purpose::TriggerOrder, min: 2, max: 2, ..
                }));
                let picks = if keep == old { vec![0, 1] } else { vec![1, 0] };
                branch.submit(A, Action::PickOptions { picks }).unwrap();
                assert_eq!(branch.stack.len(), 2);
                for id in [old, new] {
                    assert!(branch.stack.iter().any(|s| s.source == id && s.controller == A));
                }
                for count in 1..=2 {
                    branch.submit(A, Action::Pass).unwrap();
                    branch.submit(B, Action::Pass).unwrap();
                    assert_eq!(branch.card_view(other).power, Some(9 + count));
                    let grants_vigilance = name == "Beregond of the Guard";
                    assert_eq!(branch.card_view(other).toughness, Some(if grants_vigilance { 9 + count } else { 9 }));
                    assert_eq!(branch.card_view(keep).keywords.contains(&mtg_engine::card::Keyword::Vigilance), grants_vigilance);
                    assert_eq!(branch.card_view(opposing).power, g.card_view(opposing).power);
                }
            }
            if card.chain.is_some_and(|c|c.event=="play_entry") {
                if name == "Kozilek, Butcher of Truth" {
                    // Whichever copy is kept, shuffle exactly once from the new graveyard object.
                    let grave_id = *branch.player(A).graveyard.last().unwrap();
                    assert_eq!(branch.obj(grave_id).moved_from, Some(lose));
                    assert_eq!(branch.stack.iter().filter(|s| s.source == grave_id).count(), 1);
                    assert!(!branch.stack.iter().any(|s| s.source == lose));
                }
                let expected = match name {
                    // Triggers from entry or the legend-rule death are collected
                    // together before priority. Check their exact source identities.
                    "Anax, Hardened in the Forge" | "Kemba, Kha Enduring" | "Sokka and Suki"
                    | "Unesh, Criosphinx Sovereign" => Some([old, new]),
                    "God-Eternal Bontu" | "God-Eternal Rhonas" | "The Spot, Living Portal"
                    | "Yannik, Scavenging Sentinel" => Some([new, lose]),
                    "Chief of the Wilds" => Some([old, old]),
                    "Arahbo, the First Fang" | "Ayara, First of Locthwain" | "Balin, Loremaster"
                    | "Be'lakor, the Dark Master" | "Clement, the Worrywort" | "Curzon Dax, Bound by Blood"
                    | "Evelyn, the Covetous" | "Haliya, Guided by Light" | "Havi, the All-Father"
                    | "Miara, Thorn of the Glade" | "Nick Valentine, Private Eye" | "Orah, Skyclave Hierophant"
                    | "Pashalik Mons" | "Saradoc, Master of Buckland" | "Shadow the Hedgehog"
                    | "Spot, Felis catus" | "Titania, Nature's Force" => Some([old,new]),
                    "Hazezon Tamar" | "Iname as One" | "Mysterio, Master of Illusion"
                    | "Stangg" | "Molten Man, Inferno Incarnate" => Some([new,lose]),
                    "Phlage, Titan of Fire's Fury" => Some([new,new]),
                    "Grakmaw, Skyclave Ravager" if lose == new => Some([old,new]),
                    "Colfenor, the Last Yew" | "Donna Noble" | "Elenda, the Dusk Rose" |
                    "Fíli the Pathfinder" | "Orca, Siege Demon" | "Radagast the Brown" |
                    "Vogar, Necropolis Tyrant" => Some([old,new]),
                    "Splinter, the Mentor" | "General Kudro of Drannith" | "Omnath, Locus of Rage" |
                    "Anje, Maid of Dishonor" | "Captain Kathryn Janeway" | "Ganax, Astral Hunter" |
                    "Hawkeye, Trick Shot" | "McCoy, Not a Bricklayer" | "Munda, Ambush Leader" |
                    "Rocksteady, Mutant Marauder" => Some([old,new]),
                    "Bilbo, Retired Burglar" | "Cynette, Jelly Drover" | "Nevinyrral, Urborg Tyrant" => Some([new,lose]),
                    "Rat King, Pale Piper" | "Vela the Night-Clad" => Some([old,new]),
                    // The fixture places the old copy without entry counters.
                    "Slurrk, All-Ingesting" | "Reyhan, Last of the Abzan" if lose == new => Some([old,new]),
                    "Aerid Konstrari" => Some([new,lose]),
                    "Elrond, Lord of Rivendell" | "Frodo Baggins" => Some([old,new]),
                    "Aatchik, Emerald Radian" => Some([new,keep]),
                    "Gylwain, Casting Director" | "Wick, the Whorled Mind" => Some([old,new]),
                    "Kroxa, Titan of Death's Hunger" => Some([new,new]),
                    "Daxos, Blessed by the Sun" => Some([old,keep]),
                    "Splinter, Aging Champion" | "Inga Rune-Eyes" | "Torsten, Founder of Benalia" => Some([new,lose]),
                    "Will the Wise" | "Toluz, Clever Conductor" | "Jet, Freedom Fighter" | "Elder Owyn Lyons" | "Roalesk, Apex Hybrid" => Some([new,lose]),
                    "Totentanz, Swarm Piper" | "Loran, Disciple of History" | "Genghis Frog" | "Quickbeam, Upstart Ent" | "Arbaaz Mir" | "Judith, the Scourge Diva" | "Giott, King of the Dwarves" | "Appa, the Vigilant" | "Ardoz, Cobbler of War" | "Nighthawk, Dark Defender" => Some([old,new]),
                    _ => None,
                };
                if let Some(sources)=expected {
                    let Decision::PickOptions{player:A,purpose:Purpose::TriggerOrder,options,min:2,max:2,..}=branch.pending() else {panic!("missing order for {name}")};
                    let mut ordered=sources.map(mtg_engine::decision::Opt::Source);
                    if options!=ordered {ordered.reverse();}
                    assert_eq!(options,ordered,"{name}");
                    branch.submit(A,Action::PickOptions{picks:vec![1,0]}).unwrap();
                }
                for _ in 0..8 {
                    let d=branch.pending();
                    if matches!(d,Decision::Priority{..}) {break;}
                    match &d {
                        Decision::PickTargets{source:Some(id),..}|Decision::PickOptions{source:Some(id),..} => {
                            if let Some(pair)=expected {
                                assert!(pair.contains(id),"{name}");
                            } else {
                                let trigger_source=if matches!(name,"Bhaal, Lord of Murder"|"Genku, Future Shaper") {keep} else if matches!(name,"Yosei, the Morning Star"|"Jugan, the Rising Star"|"Grakmaw, Skyclave Ravager"|"Kairi, the Swirling Sky"|"Kura, the Boundless Sky"|"Ukkima, Stalking Shadow"|"Atsushi, the Blazing Sky"|"Juri, Master of the Revue"|"Keiga, the Tide Star"|"Chancellor Gorkon"|"Momo, Playful Pet"|"Iname, Life Aspect"){lose}else if matches!(name,"Reaper King"|"Black Panther, Vanguard"|"Galadriel, Light of Valinor"|"Lita, Little Orphan Amphibian"){old}else{new};
                                assert_eq!(*id,trigger_source,"{name}");
                            }
                        }
                        _ => panic!("unexpected legend decision {name} {d:?}")
                    }
                    let (who,action)=mtg_engine::scenario::default_answer(&branch).unwrap();
                    branch.submit(who,action).unwrap();
                }
            }
            if card.chain.is_some_and(|c| c.target=="NamedPartner") {
                // The entering legend's partner trigger survives either keep choice.
                assert!(matches!(branch.pending(), Decision::PickTargets { player:A, source:Some(id), .. } if id==new));
                branch.submit(A,Action::PickTargets{targets:vec![mtg_engine::Target::Player(A)]}).unwrap();
                assert_eq!(branch.stack.last().unwrap().source,new);
            }
            assert!(
                matches!(branch.pending(), Decision::Priority { player: A }),
                "{name} {:?}",branch.pending()
            );
        }
        tested += 1;
        support::record(name);
    }
    assert!(tested >= 50);
}
