#[path = "support/combat207.rs"]
mod combat207;
#[path = "support/atlas_combat.rs"]
mod atlas_combat;
#[path="support/field_zero.rs"] mod field_zero;
#[path="support/field_station.rs"] mod field_station;
#[path="support/field_attack.rs"] mod field_attack;
#[path="support/mesa_attack.rs"] mod mesa_attack;
mod support;
#[path="support/eclipse_scope.rs"] pub(crate) mod eclipse;
#[path="support/crest217_catalog.rs"] pub(crate) mod crest217;
#[path="support/peak215_trigger.rs"] pub(crate) mod peak;
#[path="support/solar_combat.rs"] mod solar_combat;
#[path = "support/aura_evasion.rs"]
mod aura_evasion;
#[path="support/orbit_combat.rs"] mod orbit_combat;
#[path = "support/batch82.rs"]
mod batch82;

use mtg_engine::{scenario, Action, Decision, PlayerId, Target};
use serde_json::json;

use mtgb_sa::*;

#[test]
fn every_admitted_creature_attacks_and_checks_evasion() {
    let mut db = catalog_db(&[
        "Name:Atlas Guard\nManaCost:3 U\nTypes:Creature Bird\nPT:99/50\nK:Flying",
        "Name:Mesa Red Devotion\nManaCost:R R R R\nTypes:Enchantment",
        "Name:Mesa Shade\nManaCost:3\nTypes:Creature Shade\nPT:1/55\nK:Shadow\nK:Flying",
        "Name:Field Guard\nManaCost:1\nTypes:Creature Soldier\nPT:1/55\nK:Reach\nK:Horsemanship",
        "Name:Test Arms\nManaCost:1\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature.YouCtrl | AddPower$ 3",
        "Name:Test Coronation\nManaCost:0\nTypes:Sorcery\nA:SP$ BecomeMonarch | Defined$ Player.Opponent",
        "Name:Test Shelter\nManaCost:1\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature.YouCtrl | AddToughness$ 1",
        "Name:Test Defender\nManaCost:2\nTypes:Creature Wall\nPT:99/2\nK:Defender",
        "Name:Legendary Rider\nManaCost:3\nTypes:Legendary Creature Bird\nPT:99/2\nK:Flying",
        "Name:Test Blue Devotion\nManaCost:U U U U\nTypes:Enchantment",
        "Name:Test Devotion\nManaCost:G G G G\nTypes:Enchantment",
        "Name:Capital Pilot\nManaCost:1\nTypes:Creature Pilot\nPT:12/12",
        "Name:Station Pilot\nManaCost:1\nTypes:Creature Pilot\nPT:8/8",
        "Name:Test Pilot\nManaCost:1\nTypes:Creature Pilot\nPT:6/6",
        "Name:Test Ground\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2",
        "Name:Test Flyer\nManaCost:1 U\nTypes:Creature Bird\nPT:99/2\nK:Flying",
        "Name:Test Rider\nManaCost:3\nTypes:Artifact Creature Bird\nPT:99/2\nK:Flying\nK:Horsemanship",
        "Name:Test Spirit\nManaCost:3\nTypes:Creature Spirit\nPT:99/2",
        "Name:Test Heavy\nManaCost:3 B\nTypes:Creature Zombie\nPT:99/2",
        "Name:Test Small\nManaCost:1\nTypes:Creature Bird\nPT:1/2",
        "Name:Test Shadow\nManaCost:4\nTypes:Creature Shade\nPT:99/2\nK:Shadow",
    ]);
    let mut tested = 0;
    let atlas = atlas_combat::names();
    for card in CARDS {
        if matches!(card.name,"A-Capenna Express"|"A-Esika's Chariot") {
            eclipse::alchemy(&mut db,card.name);
            support::record(card.name);
            tested+=1;
            continue;
        }
        if eclipse::dfc(card) || card.name.starts_with("A-") && card.chain.is_some_and(|c|c.event=="play_entry") {
            if eclipse::combat(&mut db,card) {
                support::record(card.name);
                tested+=1;
            }
            continue;
        }
        // A Spacecraft starts as a noncreature. terra_perm attacks after
        // station 6 and checks the additional attacking token and its exile.
        if card.name == "U.S.S. Stargazer, Here and There" {continue;}
        if card.name == "My Precious" {
            atlas_combat::equipped_attack(&mut db, card.name);
            support::record(card.name);
            continue;
        }
        if atlas.contains(card.name) && atlas_combat::check(&mut db, card.name, card.face_script(false)) {
            support::record(card.name);
            tested += 1;
            continue;
        }
        if crate::catalog_combat::crest217::combat(&mut db,card.name,card.script) {
            support::record(card.name);
            tested += 1;continue;
        }
        if crate::peak_tests::contains(card.name) && crate::catalog_combat::peak::combat(&mut db,card.name,card.script) {
            support::record(card.name);
            tested+=1; continue;
        }
        if mesa_attack::check(&mut db,card) {
            support::record(card.name);
            tested += 1;
            continue;
        }
        if field_zero::check(&mut db,card)||field_station::check(&mut db,card)||field_attack::check(&mut db,card)||solar_combat::check(&mut db,card){support::record(card.name);tested+=1;continue;}
        if orbit_combat::check(&mut db,card.name){support::record(card.name);tested+=1;continue;}
        if card.script.contains("S:Mode$ CantBlockBy | ValidAttacker$ Creature.EnchantedBy | Description$ Enchanted creature can't be blocked.") {
            aura_evasion::check(&mut db, card.name, true);
            support::record(card.name);
            continue;
        }
        let Some(pt) = card.script.lines().find_map(|s| s.strip_prefix("PT:")) else {
            continue;
        };
        // The Ghoul has no linked cards in this combat fixture. Its linked P/T is tested on entry.
        let pt = if matches!(card.name,"Sutured Ghoul"|"Primal Clay") { "0/0" } else { pt };
        // The quantity matrix tests the formula. Combat uses the resulting stats on this board.
        let dynamic = card.name=="Kraven, Proud Predator" || (card.chain.is_some_and(|c|c.target.ends_with("189")) && (pt.contains('*') || pt.ends_with("/0"))) || card.script.contains("SVar:X:Count$") && card.script.contains("S:Mode$ Continuous")
            && card.chain.is_some_and(|c|c.event=="scenarios171");
        // Independent starting stats on this board, before any attack triggers.
        let pt = match card.name {
            // Pre-placed copies have no chosen opponent, draft records, or entry dice.
            // Glorious Anthem keeps them alive for combat. Real entries run in table_effects.
            "1996 World Champion" | "Cogwork Grinder" | "Elvish Impersonators" => "1/1",
            "Yavimaya Kavu" => "1/2", // The Kavu is red and green, Test Ground is green.
            "Wintermoor Commander" => "2/1",
            // One matching creature, one card in hand or one Forest on each side.
            "Pack Rat" | "Phyrexian Broodstar" | "Kiyomaro, First to Stand"
            | "Gaea's Liege" => "1/1",
            "Caller of the Hunt" => "3/3", // Test Flyer, Test Rider and Test Small are Birds.
            "Callaphe, Beloved of the Sea" => "2/3", // Two blue pips on Callaphe.
            "Malignus" => "10/10", // Half the sole opponent's 20 life.
            "Consuming Blob" => "0/1",
            "Skyshroud War Beast" => "1/1",
            "Unlicensed Hearse" => "0/0", // No exiled cards, supported by Glorious Anthem.
            "The Last Ride" => "3/3", // Starting life 10.
            "Dragonfly Swarm" => "0/3",
            "Robobrain War Mind" => "0/5",
            "Adeline, Resplendent Cathar" | "Namor the Sub-Mariner" => "1/4",
            "Korlash, Heir to Blackblade" | "Cultivator Colossus" | "Sandman, Shifting Scoundrel" |
            "Mythweaver Poq" | "The Mycotyrant" | "Boneyard Mycodrax" => "1/1",
            // No graveyard or exiled cards. One hand card, land or matching creature
            // is provided for each formula which needs one to survive.
            "Body of Knowledge" | "Tishana, Voice of Thunder" | "Doubtless One"
            | "Old Man Willow" | "Lt. Arex, Ever-Adapting" | "Silverwing Squadron" => "1/1",
            "Chimney Goyf" | "Polygoyf" | "Cosmogoyf" | "Lhurgoyf" => "0/1",
            "Fblthp, Knows the Way" => "2/2",
            "Veteran Warleader" => "1/1",
            "Kinetic Augur" => "0/4",
            "Renata, Called to the Hunt" => "2/3",
            "The Traveler" => "1/3",
            "Vile Aggregate" => "1/5",
            "Tymaret, Chosen from Death" => "2/2",
            "Rusting Golem" => "5/5",
            "Flourishing Bloom-Kin" => "1/1",
            "Snowmelt Stag" => "5/2",
            "Adamaro, First to Desire" => "1/1", // One card held by the defender.
            "Tarmogoyf" => "0/1", // Both graveyards start empty.
            "Altar Golem" => "7/7",
            "Ashaya, Soul of the Wild"|"Wayfaring Temple"|"Mwonvuli Ooze"=>"1/1",
            "Nameless One"=>"2/2", // Itself and the allied Fugitive Wizard.
            "Bronze Guardian"=>"1/5",
            "Dodgy Jalopy"=>"3/5",
            "Necrogoyf"=>"0/4",
            "Soramaro, First to Dream"|"Kalonian Twingrove"|"Umbra Stalker"=>"1/1",
            "Territorial Maro"=>"4/4",
            "Squawkroaster"=>"1/4",
            "Towering Gibbon"=>"4/4",
            "Horde of Boggarts"|"Kagemaro, First to Suffer"|"Kithkin Rabble"|"Kodama of the Center Tree"|"Moon-Vigil Adherents"|"Multani, Maro-Sorcerer"|"Mogg Squad" => "1/1",
            "Masumaro, First to Live" => "2/2",
            "Maraxus of Keld" => "1/2", // Tapping to attack removes Maraxus from the count.
            "Kolaghan Forerunners" => "1/3",
            "Abominable Treefolk"|"Awakened Amalgam"|"Regal Bunnicorn"|"Apocalypse Demon" => "1/1",
            "Collective Drone" => "1/2",
            "Control Win Condition" => "0/0",
            "Ancient Ooze" => "2/2",
            "Shambling Suit"|"Nishoba Brawler" => "1/3",
            "Wilderness Elemental" => "0/3",
            "Uktabi Wildcats" | "Aysen Crusader" | "Soulless One" => "2/2",
            "Ironroot Warlord" => "1/5",
            "Dauthi Warlord" => "2/1",
            "Overbeing of Myth" | "Faerie Swarm" | "Crowd of Cinders" => "1/1",
            "Braulios of Pheres Band" | "Ulvenwald Hydra" => "2/2",
            "Lumbering Worldwagon" => "2/4",
            "Daxos, Blessed by the Sun" => "2/2",
            "Suki, Kyoshi Warrior" => "1/4",
            "Geist-Honored Monk" => "1/1",
            "Serra Avatar" | "Soul of Eternity" => "20/20",
            "Rubblehulk" | "Territorial Kavu" => "2/2",
            "Uurg, Spawn of Turg" | "Daretti, Rocketeer Engineer" => "0/5",
            "Broodstar" | "Squelching Leeches" | "Drove of Elves" | "Drift of the Dead" => "1/1",
            "Nethergoyf" | "Souls of the Lost" => "0/1",
            "Archpriest of Iona" => "1/2",
            "Aquamorph Entity" => "5/1",
            "Nighthawk Scavenger" => "1/3",
            // Only the attacker belongs to its side of this battlefield.
            "Old Stickfingers" | "Keldon Warlord" | "Master of Etherium" | "Plague Rats" | "Consuming Aberration" => "1/1",
            _ => pt,
        };
        let power: i32 = if dynamic {0} else {pt.split_once('/').unwrap().0.parse().unwrap()};
        let turn_effect = card
            .script
            .split_once("Oracle:During your turn, this creature ")
            .map_or("", |(_, text)| text.split('.').next().unwrap());
        // A lord grants its own bonus only if its printed type belongs to
        // the group and the printed subject does not exclude the source.
        let continuous = card.chain.filter(|c| c.event == "continuous");
        let own_grant = continuous.filter(|c| {
            let (scope, tribe) = c.target.split_once(':').unwrap();
            !scope.ends_with("_other") && (tribe.is_empty()
                || card.script.lines().nth(2).unwrap().split_whitespace().any(|t| t == tribe))
        });
        let granted = card.script.split_once("Oracle:").and_then(|(_, rule)| {
            // Vraska grants vigilance only to artifact creatures, not herself.
            if matches!(card.name, "Brudiclad, Telchor Engineer" | "Vraska, Soul of Stone" | "Tannuk, Steadfast Second" | "Timber Protector" | "Neyali, Suns' Vanguard") {return None;}
            // The combat fixture starts unpaired. The pairing itself is checked separately.
            if card.script.lines().any(|s|s=="K:Soulbond") {return None;}
            // In this fixture "other" and conditional grants don't automatically
            // apply to the source. Only the listed creatures meet their own filter.
            if include_str!("../scope_cases.tsv").lines().any(|line|line.split('\t').next()==Some(card.name)) {
                return match card.name {
                    "Blur Sliver"|"Rushblade Commander"=>Some("haste"),
                    "Bonescythe Sliver"=>Some("double strike"),
                    "Caterwauling Boggart"=>Some("menace"),
                    "Corrosive Mentor"=>Some("wither"),
                    "Sentinel Sliver"=>Some("vigilance"),
                    "Shadow Sliver"|"Cutthroat il-Dal"=>Some("shadow"),
                    "Sidewinder Sliver"=>Some("flanking"),
                    "Syphon Sliver"=>Some("lifelink"),
                    "First Sliver's Chosen"=>Some("exalted"),
                    "Fen Stalker"=>Some("fear"),
                    _=>None,
                };
            }
            // This baseline battle has no creature names recorded at draft time.
            // The noted and unnoted branches are exercised in the table scenarios.
            if matches!(card.name,"Noble Banneret"|"Nylea, God of the Hunt"|"Alibou, Ancient Witness"|"Toby, Beastie Befriender"|"The Seriema"|"Emil, Vastlands Roamer"|"Envoy of the Ancestors"|"Kodama of the West Tree"|
                "Raksha Golden Cub"|"Workshop Elders"|"Thopter Engineer"|"Okoye, Dora Milaje Leader"|"Temperamental Oozewagg"|"Dominion Supervisor"|"Bloodsworn Steward"|"Smellerbee, Rebel Fighter"|"Bastion Protector"|"Deathleaper, Terror Weapon"|"Zamriel, Seraph of Steel"|"Garna, the Bloodflame"|"Dalakos, Crafter of Wonders") || continuous.is_some() || !card
                .script
                .contains("S:Mode$ Continuous | Affected$ Creature")
                || !card.script.contains(" | AddKeyword$ ")
            {
                return None;
            }
            rule.split_once(" have ")
                .map(|(_, text)| text.split('.').next().unwrap())
        });
        let has = |keyword: &str| {
            card.before_specialization().lines().any(|s| s == keyword)
                || combat207::own_keyword(card.name,keyword)
                || keyword=="K:Haste" && matches!(card.name,"Goblin Warchief"|"Galvanizing Sawship"|"Queen's Diamond")
                || keyword=="K:Vigilance" && card.name=="Queen's Diamond"
                || keyword=="K:Lifelink" && matches!(card.name,"Lumen-Class Frigate"|"Borg Queen, One Who Is Many")
                || card.script.lines().any(|line| line.starts_with("S:Mode$ Continuous | Affected$ Card.Self | AddKeyword$ ")
                    && line.split(" | ").nth(2).and_then(|v|v.strip_prefix("AddKeyword$ ")) == keyword.strip_prefix("K:")
                    && line.split(" | ").nth(3)==Some("Condition$ PlayerTurn")
                    && line.split(" | ").nth(4).is_some_and(|v|v.starts_with("Description$ ")))
                || (keyword=="K:First Strike" && matches!(card.name,"Spartan Veteran"|"Skilled Battlecarver"|"Bearer of Glory"|"Duelist of Deep Faith"|"Feisty Spikeling"|"Blood Petal Celebrant"|"Voldaren Stinger"|"Kor Scythemaster"|"Thorned Moloch"|"Spirit of the Night"|"Chieftain en-Dal"))
                || (keyword=="K:Flying" && matches!(card.name,"Vivid Flying Fish"|"Kitesail Corsair"|"Shuttle Ace"))
                || own_grant.is_some_and(|c| c.ops.iter().any(|o| o.0 == &keyword[2..]))
                || granted.is_some_and(|text| {
                    text.split(" and ")
                        .any(|word| word.eq_ignore_ascii_case(&keyword[2..]))
                })
                || !turn_effect.is_empty()
                    && turn_effect.ends_with(&format!("has {}", keyword[2..].to_lowercase()))
        };
        let station_power = match card.name {
            "Queen's Diamond" | "Galvanizing Sawship" | "Wurmwall Sweeper" => Some(8),
            "Lumen-Class Frigate" => Some(12),
            _ => combat207::station_power(card.name),
        };
        let station = station_power.is_some() || matches!(card.name, "Atmospheric Greenhouse" | "Candela, Aegis of Adagia" | "Fell Gravship" | "Larval Scoutlander" | "The Seriema" |
            "U.S.S. Enterprise-D, Galaxy-Class" | "Uthros Scanship" | "Warmaker Gunship");
        let flying = station || has("K:Flying") || card.name=="One, Borg Evolved";
        let vigilance = card.name=="U.S.S. Enterprise-D, Galaxy-Class" || has("K:Vigilance") || card.name=="One, Borg Evolved";
        // Dhalsim has reach and grants a skulk-like restriction only after its attack trigger.
        let dhalsim = card.name=="Dhalsim, Pliable Pacifist";
        let skulk = has("K:Skulk");
        let unblockable = matches!(card.name,"Stature, Size Shifter"|"Progenitus") || matches!(card.name,"Deluxe Dragster"|"Deathcult Rogue"|"Shifting Sliver"|"Serpent of Yawning Depths") || matches!(card.name,"Tormented Soul"|"Hooded Horror") || card.script.contains("K:Protection:Creature:") || card.before_specialization().lines().any(|s| {
            !matches!(card.name,"Herald of Secret Streams" | "Detective of the Month" | "Slippery Scoundrel") && s.starts_with("S:Mode$ CantBlockBy ") && !s.contains("_LEVEL") && s.ends_with("can't be blocked.")
        });
        let cant_block = card.name=="Rhonas the Indomitable" || !matches!(card.name,"Ethrimik, Imagined Fiend") && (card.name=="Howlpack Wolf" || !matches!(card.name,"Frightcrawler"|"Dirty Wererat"|"Wayward Swordtooth"|"Veteran Brawlers"|"Wirecat"|"Branded Brawlers"|"Blind-Spot Giant") && (matches!(card.name,"Gollum the Abandoned"|"Frenetic Raptor"|"Bojuka Brigand"|"Postmortem Professor"|"Pygmy Pyrosaur"|"Carrion Feeder"|"Razorjaw Oni") || card.script.contains("AddHiddenKeyword$ CARDNAME can't block.") || card.script.contains("S:Mode$ CantBlock | ValidCard$ Card.Self") || has("K:CARDNAME can't block.") || card.chain.is_some_and(|c|matches!(c.target,"NoBlock"|"GhoulBack"))));
        let air_only = card
            .script
            .contains("ValidAttacker$ Creature.withoutFlying");
        // The normal rider is not a legal blocker for every printed restriction.
        // Use a known legal substitute so the blocked damage path still runs.
        let limit = card
            .script
            .lines()
            // Level-dependent evasion is inactive in this level-zero fixture.
            .find(|s| s.starts_with("S:Mode$ CantBlockBy ") && !s.contains("_LEVEL"))
            .unwrap_or("");
        let shadow = has("K:Shadow");
        let spirit_only=card.script.contains("K:Protection:Creature.nonSpirit:");
        let blocker = if card.name=="Kibo, Uktabi Prince" {"Test Flyer"} else if card.name=="The Balrog, Durin's Bane" {"Legendary Rider"} else if card.name=="Locke, Treasure Hunter" {"Test Ground"} else if matches!(card.name,"Noggle Bandit"|"Flow of Maggots"|"Evil Eye of Orms-by-Gore") {"Test Defender"}
            else if matches!(card.name,"Ant-Man, Elusive Avenger"|"Fleet-Footed Monk"|"Sneaky Homunculus"|"Prehistoric Pet") {"Test Small"}
            else if matches!(card.name,"Zuo Ci, the Mocking Sage"|"Taoist Mystic"|"Roaring Slagwurm") {"Test Flyer"}
            else if matches!(card.name,"April O'Neil, Kunoichi Trainee"|"Exit Specialist") {"Test Ground"}
            else if spirit_only { "Test Spirit" } else if skulk || dhalsim || card.script.contains("K:Protection:Card.cmcGE3:") {
            "Test Small"
        } else if card.chain.is_some_and(|c| c.target=="Protection" && c.ops.iter().any(|op| op.0=="Artifact")) {
            "Test Flyer"
        } else if shadow {
            "Test Shadow"
        } else if limit.contains("ValidBlocker$ Creature.powerGE") {
            "Test Ground"
        } else if limit.contains("ValidBlocker$ Creature.withFlying ")
            || limit.contains("ValidBlocker$ Creature.nonBlack ")
            || limit.contains("ValidBlocker$ Creature.Artifact ")
        {
            "Test Heavy"
        } else {
            "Test Rider"
        };
        let ground_allowed = !matches!(card.name,"The Balrog, Durin's Bane"|"Nick Valentine, Private Eye"|"Dunerider Outlaw"|"Sandman, Shifting Scoundrel"|"Ant-Man, Elusive Avenger"|"Evil Eye of Orms-by-Gore"|"Fin-Clade Fugitives"|"Howlgeist"|
            "Prehistoric Pet"|"Rust-Shield Rampager"|"Sneaky Homunculus"|"Sidar Kondo of Jamuraa"|"Flow of Maggots"|"Fleet-Footed Monk"|"Linebreaker Baloth"|"Surge Mare"|"Noggle Bandit"|"Battering Wurm") && !unblockable && !spirit_only
            && (!skulk || power>=2)
            && !shadow
            && !limit.contains("ValidBlocker$ Creature.Green ")
            && !has("K:Protection from green")
            && !card.script.contains("K:Protection:Card.MonoColor:")
            && !has("K:Protection from each color")
            && !limit.contains("ValidBlocker$ Creature.powerLE2 ")
            && !limit.contains("ValidBlocker$ Creature.withoutFlying")
            && !limit.contains("ValidBlocker$ Creature.nonWall+withoutFlying ")
            && !limit.contains("ValidBlocker$ Creature.nonBlack ")
            && !limit.contains("ValidBlocker$ Creature.nonArtifact+")
            && !flying
            && !has("K:Fear")
            && !has("K:Horsemanship")
            && (!has("K:Intimidate") || card.script.lines().nth(1).unwrap().contains('G'));
        let crew = card.script.lines().any(|l| l.starts_with("K:Crew:"));
        let mut mine = vec![card.name];
        if card.name=="Mind Flayer, the Shadow" {
            mine.extend(["Island";3]);
        }
        if card.name=="Nylea, God of the Hunt" { mine.push("Test Devotion"); }
        if matches!(card.name,"Unlicensed Hearse"|"1996 World Champion"|"Cogwork Grinder"|"Elvish Impersonators") { mine.push("Glorious Anthem"); }
        if card.name=="Fblthp, Knows the Way"{mine.extend(["Plains","Island"]);}
        if card.name=="Floodtide Serpent"{mine.push("Test Shelter");}
        if matches!(card.name, "Braulios of Pheres Band" | "Ulvenwald Hydra" | "Lumbering Worldwagon") {
            mine.extend(["Forest"; 2]);
        }
        match card.name {
            "Cultivator Colossus" | "Sandman, Shifting Scoundrel" | "Mythweaver Poq" => mine.push("Forest"),
            "Korlash, Heir to Blackblade" => mine.push("Swamp"),
            "Multani, Yavimaya's Avatar" => mine.extend(["Island"; 2]),
            "Molten Man, Inferno Incarnate" => mine.extend(["Mountain"; 2]),
            "Leviathan" => mine.extend(["Island"; 2]),
            "Kalonian Twingrove" | "The Traveler" | "Old Man Willow" | "Lt. Arex, Ever-Adapting"
            | "Flourishing Bloom-Kin"=>mine.push("Forest"),
            "Nameless One"=>mine.push("Fugitive Wizard"),
            "Dack's Duplicate"|"Jwari Shapeshifter"|"Mirror Image"|"Stunt Double"|"Sakashima's Student"|"Mercurial Pretender"|"Omni-Changeling"|"Cryptborn Horror"|"Aberrant"|"Flesh Duplicate"|"Ghastly Remains"=>mine.push("Test Shelter"),
            "Territorial Maro"=>mine.extend(["Plains","Island"]),
            "Uktabi Wildcats"=>mine.extend(["Forest","Forest"]),
            "Mouser Mark III"|"Maraxus of Keld"|"Desperate Castaways"|"Steelclad Serpent"=>mine.push("Mind Stone"),
            "Thassa, God of the Sea" => mine.push("Test Blue Devotion"),
            "Wayward Swordtooth" => mine.extend(["Forest";9]),
            "Training Drone" => mine.extend(["Bonesplitter","Forest"]),
            "Gaea's Liege" => mine.push("Forest"),
            "Blind-Spot Giant" => mine.push("Hill Giant"),
            "Phantom Train" => mine.push("Memnite"),
            "Ma Chao, Western Warrior" | "Imoen, Trickster Friend" => mine.push("Ornithopter"),
            "Glacial Crasher"=>mine.push("Mountain"),
            "Famished Worldsire"=>mine.push("Test Shelter"),
            "Broodstar"=>mine.push("Mind Stone"),
            "Awakened Amalgam"|"Nishoba Brawler"=>mine.push("Forest"),
            "Thromok the Insatiable"|"Control Win Condition"=>mine.push("Test Shelter"),
            "Warden of the Chained"=>mine.push("Test Pilot"),
            "Ancient Ooze"=>mine.push("Grizzly Bears"),
            "Abominable Treefolk"=>{},
            "Drift of the Dead"=>mine.push("Snow-Covered Island"),
            "Squelching Leeches"=>mine.push("Swamp"),
            "Territorial Kavu"|"Rubblehulk"=>mine.extend(["Forest","Swamp"]),
            "Synth Infiltrator"=>mine.push("Test Shelter"),
            _=>{}
        }
        if card.name == "Daemogoth Titan" { mine.push("Test Pilot"); }
        // A pre-placed printed 0-toughness creature needs support. Test unassisted ETB separately.
        if (pt.ends_with("/0") && card.script.contains("K:etbCounter:P1P1:X"))
            || card.chain.is_some_and(|c| matches!(c.target,"XEntry"|"Ghoul")) || matches!(card.name,"Surgical Metamorph"|"Undercover Operative"|"Body Double"|"Gigantoplasm"|"Moritte of the Frost"|"Phyrexian Metamorph"|"Progenitor Mimic"|"Altered Ego"|"Wren's Run Hydra"|"Cryptic Trilobite"|"Etched Oracle"|"Arcbound Reclaimer"|"Vigean Hydropon"|"Zoanthrope"|"Sporocyst"|"Force of Savagery"|"Shimatsu the Bloodcloaked"|"Glasspool Mimic"|"Clone"|"Clever Impersonator"|"Primal Clay"|"Voracious Wurm"){mine.push("Test Shelter");}
        let entry = card.chain.filter(|c|matches!(c.target,"Transfer"|"EntryPlus"|"EntryMinus"|"Sunburst"))
            .map_or_else(||match card.name {
                "Xenosquirrels" | "Anthroplasm" => 2,
                "Skeleton Scavengers" => 1,
                "Spinal Parasite" => 5,
                "Chaotic Goo" => 3,
                "Floodchaser" | "Arcbound Overseer" => 6,
                "Heroes' Bane" | "Novijen Sages" | "Yorvo, Lord of Garenbrig" => 4,
                "Grakmaw, Skyclave Ravager" | "Junk Golem" | "Spike Breeder" | "Thopter Squadron" => 3,
                "Scrapyard Recombiner" | "Mindless Automaton" | "Phantom Nomad" | "Phantom Tiger" | "Phantom Nantuko" => 2,
                "Festercreep" | "Shinewend" | "Swarm Shambler" | "Solarion" => 1,
                "Termagant Swarm" | "Tervigon" | "Ingenious Prodigy" | "District Mascot" | "Servant of the Scale" | "Boss's Chauffeur" => 1,
                "Sporeback Troll" | "Vigean Graftmage" | "Aquastrand Spider" | "Big Mother Mouser" | "Rampant Rejuvenator" | "Scourge of Skola Vale" => 2,
                "Karstoderm" => 5,
                "Gyrus, Waker of Corpses" => 3, // X=0, three colored mana spent.
                "Spike Hatcher" | "Clockwork Dragon" | "Cytospawn Shambler" => 6,
                "Savage Firecat" => 7,
                "Spike Drone"|"Vebulid"=>1,
                "Fertilid"|"Spike Feeder"|"Spike Rogue"|"Spike Worker"|"Stingmoggie"=>2,
                "Reyhan, Last of the Abzan"|"Spike Soldier"=>3, "Slurrk, All-Ingesting"=>5,
                "Threefold Thunderhulk"|"Mindwarper"=>3,"Spike Colony"|"Spitting Hydra"=>4,"Hagra Constrictor"|"Botanical Brawler"|"Arcbound Tracker"|"Arcbound Shikari"|"Swarm of Bloodflies"|"Arcbound Whelp"=>2,"Mossborn Hydra"=>1,"Simic Initiate"|"Arcbound Ravager"|"Arcbound Slith"|"Arcbound Crusher"=>1,"Workhorse"|"Kalonian Hydra"=>4,"Arcbound Condor"|"Gargantos, the Endbringer"|"Rampaging Monument"=>3,"Morselhoarder"=>-2,_=>0}, |c| c.ops[0].1);
        let mut hand=Vec::new();
        if matches!(card.name,"Bouncing Beebles"|"Scrapdiver Serpent"|"Neurok Spy"){mine.extend(["Plains","Forest"]);hand.push("Disenchant");}
        if matches!(card.name,"Kiyomaro, First to Stand"|"Bebop & Rocksteady"|"Body of Knowledge"|"Tishana, Voice of Thunder") {hand.push("Forest");}
        if card.name=="Thalia and The Gitrog Monster" {mine.insert(0,"Forest");}
        if card.name=="Crown-Hunter Hireling" {hand.push("Test Coronation");mine.push("Test Pilot");}
        if matches!(card.name,"Kagemaro, First to Suffer"|"Masumaro, First to Live"|"Multani, Maro-Sorcerer"|"Overbeing of Myth"|"Soramaro, First to Dream") {hand.push("Forest");}
        if dynamic {
            mine.extend(["Swamp","Forest","Test Shelter"]);
            if card.name=="Serpent of the Endless Sea"{ mine.push("Island"); }
            hand.push("Forest");
        }
        // Fading sets Rusting Golem's characteristic values; it does not add +1/+1 counters.
        let cast_for_counters = entry!=0 || matches!(card.name,"Aquamorph Entity"|"Rusting Golem"|"Skyshroud War Beast"|"Caller of the Hunt");
        if cast_for_counters {
            hand.push(mine.pop().unwrap());
            if card.name=="Spinal Parasite" {
                mine.extend(["Forest","Island","Swamp","Mountain","Plains"]);
            } else {
                for symbol in card.script.lines().nth(1).unwrap()[9..].split_whitespace() {
                    mine.extend(vec![match symbol {"G"=>"Forest","R"|"RG"=>"Mountain","W"|"WB"=>"Plains","B"=>"Swamp",_=>"Island"};symbol.parse().unwrap_or(1)]);
                }
            }
        }
        if card.name=="War Falcon"{mine.push("Eager Cadet");}
        if station || card.name=="Shorikai, Genesis Engine" {
            mine.push(if station_power==Some(12) { "Capital Pilot" } else { "Station Pilot" });
        } else if crew || card.name=="Battlesong Berserker" { mine.push("Test Pilot"); }
        let single = card.chain.filter(|c| matches!(c.event, "single166" | "pairs167"));
        // Keep the attacking creature independent of its targeted bonus.
        if single.is_some_and(|c| matches!(c.ops[0].0,"buff"|"add")) {
            mine.push("Test Pilot");
        }
        let mut blockers = vec!["Test Ground", "Test Flyer", "Test Rider", "Test Heavy", "Test Shadow", "Test Small"];
        match card.name {
            "Gaea's Liege" => blockers.push("Forest"),
            "Goblin Rock Sled" => blockers.push("Mountain"),
            "Floodchaser" => blockers.push("Island"),
            "Hexmark Destroyer" => blockers.push("Test Spirit"),
            _ => {}
        }
        if card.name=="Tromokratis" {
            // The shadow creature cannot block a non-shadow attacker.
            blockers.retain(|&n|n!="Test Shadow");
        }
        if card.name=="The Balrog, Durin's Bane" { blockers.push("Legendary Rider"); }
        if card.name=="Skyshroud War Beast" { blockers.push("Mana Confluence"); }
        if matches!(card.name,"Noggle Bandit"|"Flow of Maggots"|"Evil Eye of Orms-by-Gore"){blockers.push("Test Defender");}
        if card.name=="Pathrazer of Ulamog"{blockers.splice(0..0,["Forest";3]);}
        if card.name=="Elesh Norn, Grand Cenobite"{blockers.push("Test Pilot");}
        if card.name=="Godhunter Octopus" {blockers.push("Test Shelter");}
        if card.name=="Mogg Jailer" {blockers.push("Test Arms");}
        if card.name=="Mogg Squad" {blockers.truncate(3);mine.push("Glorious Anthem");}
        if spirit_only { blockers.push("Test Spirit"); }
        // A death trigger can wipe out every 2-toughness defender. Keep a
        // 6/6 control alive so the next DeclareAttackers decision still exists.
        let death_sweep = card.chain.filter(|c| c.event == "target_death" && c.target == "Group:Creature");
        if death_sweep.is_some() || matches!(card.name,"Magma Phoenix"|"Night Incarnate"|"Elvish Dreadlord") { blockers.push("Test Pilot"); }
        if card.chain.is_some_and(|c| c.target == "Islands5") { mine.extend(["Island";5]); }
        if card.chain.is_some_and(|c| c.target == "NeedsIsland") || matches!(card.name,"Serpent of the Endless Sea"|"Slipstream Eel") { blockers.push("Island"); }
        // A solo attacker can exceed normal starting life. Keep the next turn observable.
        // Keep both players alive through a 99 damage reflection so the full
        // cleanup step and both final totals can still be checked.
        let reflect=matches!(card.name,"Spiteful Sliver"|"Brash Taunter"|"Black Panther, Most Dangerous"|"Barbed Servitor"|"Boros Reckoner"|"Donna Noble"|"Firedrinker Satyr"|"Thrashing Mudspawn"|"Truefire Captain"|"Coalhauler Swine"|"Filthy Cur"|"Jackal Pup"|"Mogg Maniac"|"Shinka Gatekeeper"|"Spitemare");
        let attacking_life=if reflect{120}else if card.name=="The Last Ride"{10}else{20};
        let defending_life = if card.name=="Nacatl War-Pride" {30} else if reflect {120} else if card.name == "Jumbo Cactuar" { 20000 } else if matches!(card.name,"Serra Avatar"|"Soul of Eternity") { 30 } else { 20 };
        let state = serde_json::from_value(json!({
            "name": card.zh,
            "players": [
                {"battlefield": mine, "hand":hand, "graveyard":if matches!(card.name,"Old Stickfingers"|"Boneyard Mycodrax"|"Nighthowler"){vec!["Memnite"]}else if card.name=="Umbra Stalker"{vec!["Dark Ritual"]}else if card.name=="Apocalypse Demon"{vec!["Forest"]}else{vec![]}, "life":if card.name=="Death's Shadow"{10}else{attacking_life}, "library": vec!["Forest";if matches!(card.name,"Body of Knowledge"|"Illusory Ambusher"|"Gloom Surgeon"){104}else{16}]},
                // The 99-power flying blocker mills its controller for 99
                // against a damage-mill trigger. Keep the next draw intact.
                {"battlefield": blockers, "hand":if card.name=="Adamaro, First to Desire"{vec!["Forest"]}else{vec![]}, "graveyard":if card.name=="Consuming Aberration"{vec!["Forest"]}else{vec![]}, "life":defending_life, "library": if matches!(card.name,"Krang & Shredder"|"Bismuth Mindrender"){vec!["Memnite","Forest","Forest"]}else{vec!["Forest";if card.name=="Ulamog, the Ceaseless Hunger" || card.chain.is_some_and(|c|c.target=="DamageMill"){104}else{16}]}}
            ],
            "start": {"turn": 2, "active": 0, "phase": "main1"}
        }))
        .unwrap();
        let mut game = scenario::build(&mut db, &state).unwrap();
        if card.name=="Mind Flayer, the Shadow" {
            let host = game.permanents_of(PlayerId(0)).into_iter().find(|&id|game.obj(id).card.name==card.name).unwrap();
            let lands: Vec<_> = game.permanents_of(PlayerId(0)).into_iter().filter(|&id|game.obj(id).card.name=="Island").collect();
            assert_eq!(lands.len(),3);
            assert!(!game.is_creature(host));
            for (i,id) in lands.into_iter().enumerate() {
                std::sync::Arc::make_mut(&mut game.objects[id.0 as usize]).owner = PlayerId(1);
                game.refresh();
                assert_eq!(game.is_creature(host),i==2);
                assert_eq!(game.attack_candidates().contains(&host),i==2);
            }
        }
        if cast_for_counters {
            let mut cast = Action::cast(game.player(PlayerId(0)).hand[0], vec![]);
            if matches!(card.name, "Ingenious Prodigy" | "Termagant Swarm" | "Tervigon") {
                // A positive X allows a legal block with the 1-power Bird and keeps 0/0s alive.
                if let Action::Cast { choices, .. } = &mut cast { choices.x = 1; }
            }
            if card.name=="Caller of the Hunt" {
                let owner=PlayerId(0);
                cast=game.legal_actions_of_card(owner,game.player(owner).hand[0]).into_iter()
                    .find(|act|matches!(game.announced_values(owner,act).as_slice(),
                           [mtg_engine::Announced::CreatureType(t)] if t=="Bird"))
                    .expect("choose Bird while casting");
            }
            game.submit(PlayerId(0),cast).unwrap();
            for _ in 0..2 {
                let Decision::Priority{player}=game.pending() else {panic!("{}",card.name)};
                game.submit(player,Action::Pass).unwrap();
            }
            if card.name=="Aquamorph Entity" {
                game.submit(PlayerId(0),Action::PickOptions{picks:vec![0]}).unwrap();
                let face=game.card_view(*game.battlefield.iter().find(|&&x|game.obj(x).def.name==card.name).unwrap());
                assert_eq!((face.power,face.toughness),(Some(5),Some(1)));
            }
            if card.name=="Threefold Thunderhulk" {
                assert_eq!(game.stack.len(),1);
                for p in [PlayerId(0),PlayerId(1)] {game.submit(p,Action::Pass).unwrap();}
                assert_eq!(game.battlefield.iter().filter(|&&id|game.obj(id).token).count(),3);
            }
            if has("K:Riot") {
                game.submit(PlayerId(0),Action::PickOptions{picks:vec![0]}).unwrap();
            }
            let id=*game.battlefield.iter().find(|&&id|game.obj(id).card.name==card.name).unwrap();
            std::sync::Arc::make_mut(&mut game.objects[id.0 as usize]).controlled_since=1;
        }
        if card.name=="Liberty Prime, Recharged" {
            game.players[0].counters.insert(mtg_engine::card::CounterKind::Named("ENERGY".into()),2);
            game.refresh();
        }
        let id = |name| {
            game.objects
                .iter()
                .find(|obj| obj.def.name == name)
                .unwrap()
                .id
        };
        let entry=entry+i32::from(entry!=0 && has("K:Riot"));
        let attacker = *game.battlefield.iter().find(|&&x|game.obj(x).def.name==card.name).unwrap_or_else(||panic!("{}",card.name));
        if card.chain.is_some_and(|c|c.target.ends_with("193") || c.target.ends_with("194") || c.target.ends_with("195"))
            && card.script.lines().any(|s|s.starts_with("PT:")&&(s.contains('*')||s.ends_with("/0"))) {
            let v=game.card_view(attacker);
            let toughness=pt.split_once('/').unwrap().1.parse::<i32>().unwrap();
            let support=i32::from(matches!(card.name,"Synth Infiltrator"|"Famished Worldsire"|"Ambitious Dragonborn"|"Thromok the Insatiable"|"Control Win Condition"));
            assert_eq!((v.power,v.toughness),(Some(power+entry),Some(toughness+entry+support)),"{}",card.name);
        }
        let ground = id("Test Ground");
        let rider = id(blocker);
        let flyer = id("Test Flyer");
        let owner = PlayerId(0);
        let opponent = PlayerId(1);
        // No hand (hellbent), and there are always other creatures here.
        let defender = matches!(card.name,"Gadrak, the Crown-Scourge"|"Chief Warg's Company"|"Rhonas the Indomitable"|"Deep-Sea Terror"|"Mogg Conscripts"|"Goblin Cohort"|"Silburlind Snapper"|"Bloodcrazed Goblin") || has("K:Defender") && card.name!="Slithering Shade" || matches!(card.name,"Vigean Hydropon"|"Grakk the Pacifist"|"Shauku, Endbringer"|"Magus of the Moat");
        if matches!(card.name,"Fblthp, Knows the Way"|"Veteran Warleader"){
            let view=game.card_view(attacker);
            assert_eq!((view.power,view.toughness),(Some(power),Some(if card.name=="Veteran Warleader"{1}else{2})));
        }
        if card.name=="Training Drone" {
            assert!(!game.attack_candidates().contains(&attacker));
            assert!(!game.can_block(attacker,ground));
            let gear=id("Bonesplitter");
            let action=game.legal_actions_of_card(owner,gear).into_iter()
                .find(|a|matches!(a,Action::Activate{..})).unwrap();
            game.submit(owner,action).unwrap();
            for p in [owner,opponent] {game.submit(p,Action::Pass).unwrap();}
            assert_eq!(game.obj(gear).attached_to,Some(attacker));
        }
        if card.name=="Phantom Train" {
            // This vehicle becomes a creature by sacrificing another permanent.
            assert!(!game.is_creature(attacker));
            let fodder=game.battlefield.iter().copied().find(|&i|game.obj(i).card.name=="Memnite").unwrap();
            let mut act=game.legal_actions_of_card(owner,attacker).into_iter()
                .find(|a|matches!(a,Action::Activate{..})).unwrap();
            if let Action::Activate{choices,..}=&mut act{
                choices.sacrifice.clear();
                choices.cost_picks=vec![vec![fodder]];
            }
            game.submit(owner,act).unwrap();
            for p in [owner,opponent]{game.submit(p,Action::Pass).unwrap();}
            assert!(game.is_creature(attacker));
            assert_eq!(game.card_view(attacker).power,Some(5));
            assert_eq!(game.player(owner).graveyard.len(),1);
        }
        if crew || station {
            assert!(!game.attack_candidates().contains(&attacker));
            let act = game.legal_actions_of_card(owner,attacker).into_iter()
                .find(|a| matches!(a,Action::Activate{index,choices,..} if
                    (card.name!="Unlicensed Hearse" || *index==1) &&
                    (card.name!="Bespoke Battlewagon" || !choices.tap.is_empty()))).unwrap();
            game.submit(owner,act).unwrap();
            for seat in [owner,opponent] { game.submit(seat, Action::Pass).unwrap(); }
            assert!(game.is_creature(attacker));
            if station {
                if card.name=="Fell Gravship" {assert!(game.card_view(attacker).keywords.contains(&mtg_engine::card::Keyword::Lifelink));}
                if card.name=="Atmospheric Greenhouse" {assert!(game.card_view(attacker).keywords.contains(&mtg_engine::card::Keyword::Trample));}
                assert_eq!(game.obj(attacker).counters[&mtg_engine::card::CounterKind::Named("CHARGE".into())],station_power.unwrap_or(8));
            }
        }
        if card.name=="Unlicensed Hearse" || card.name=="The Last Ride" || station {
            let pilot=if station && station_power==Some(12) {
                "Capital Pilot"
            } else if station { "Station Pilot" } else { "Test Pilot" };
            assert!(game.battlefield.iter().any(|&i|game.obj(i).card.name==pilot && game.obj(i).tapped));
        }
        if matches!(card.name,"Skyshroud War Beast"|"Adeline, Resplendent Cathar"|"Robobrain War Mind"|
            "The Last Ride"|"Namor the Sub-Mariner"|"Dragonfly Swarm"|"Cultivator Colossus"|"Mythweaver Poq"|
            "The Mycotyrant"|"Sandman, Shifting Scoundrel"|"Consuming Blob"|"Korlash, Heir to Blackblade"|"Boneyard Mycodrax") {
            let v=game.card_view(attacker);
            let expected=pt.split_once('/').unwrap().1.parse::<i32>().unwrap();
            assert_eq!((v.power,v.toughness),(Some(power),Some(expected)),"{}",card.name);
        }
        if card.name=="Unlicensed Hearse" {
            let v=game.card_view(attacker);
            assert_eq!((v.power,v.toughness),(Some(1),Some(1)));
        }
        assert_eq!(
            game.attack_candidates().contains(&attacker),
            !defender,
            "{}",
            card.name
        );
        let entry_turn = game.obj(attacker).controlled_since;
        std::sync::Arc::make_mut(&mut game.objects[attacker.0 as usize]).controlled_since = 2;
        assert_eq!(
            game.attack_candidates().contains(&attacker),
            !defender && has("K:Haste"),
            "{}",
            card.name
        );
        assert_eq!(
            game.summoning_sick_for_abilities(attacker),
            !has("K:Haste"),
            "{}",
            card.name
        );
        std::sync::Arc::make_mut(&mut game.objects[attacker.0 as usize]).controlled_since =
            entry_turn;
        assert_eq!(
            !game.cant_block(attacker) && game.can_block(attacker, flyer),
            !cant_block && ((flying && !matches!(card.name,"Kitesail Corsair"|"Vivid Flying Fish")) || has("K:Reach")),
            "{}",
            card.name
        );
        assert_eq!(
            !game.cant_block(attacker) && game.can_block(attacker, ground),
            !shadow
                && !cant_block
                && !air_only && !matches!(card.name,"Spitfire Handler"|"Masked Gorgon")
                && (card.name=="Sidar Kondo of Jamuraa" || !limit.contains("ValidAttacker$ Creature.powerLE2 "))
                && !limit.contains("ValidAttacker$ Creature.powerGE2 "),
            "{}",
            card.name
        );
        assert_eq!(
            game.can_block(ground, attacker),
            card.name!="Graxiplon" && ground_allowed || matches!(card.name,"Kitesail Corsair"|"Vivid Flying Fish"),
            "{}",
            card.name
        );
        assert_eq!(
            game.can_block(rider, attacker),
            // Graxiplon only has a defending player once declared. The three
            // Birds then enable blocks, including the non-Bird ground creature.
            !unblockable && !matches!(card.name,"Graxiplon"|"Pristine Angel"|"Archetype of Imagination"),
            "{}",
            card.name
        );
        if card.name=="Crown-Hunter Hireling" {
            // A legal teammate keeps the attack declaration open even when
            // the opposing player is not yet the monarch.
            let mut no_crown=game.clone();
            for _ in 0..40 {
                if matches!(no_crown.pending(),Decision::DeclareAttackers{player,..} if player==owner) {break;}
                let (who,a)=scenario::default_answer(&no_crown).unwrap();
                no_crown.submit(who,a).unwrap();
            }
            assert!(matches!(no_crown.pending(),Decision::DeclareAttackers{player,..} if player==owner));
            assert!(no_crown.submit(owner,Action::DeclareAttackers{attackers:vec![(attacker,Target::Player(opponent))]}).is_err());
            game.submit(owner,Action::cast(game.player(owner).hand[0],vec![])).unwrap();
            game.submit(owner,Action::Pass).unwrap();
            game.submit(opponent,Action::Pass).unwrap();
        }
        if card.name=="Militia Rallier" {
            for _ in 0..50 {
                if matches!(game.pending(),Decision::DeclareAttackers{..}) {break;}
                let (who,a)=scenario::default_answer(&game).unwrap();game.submit(who,a).unwrap();
            }
            assert!(matches!(game.pending(),Decision::DeclareAttackers{player,..} if player==owner));
            assert!(game.submit(owner, Action::DeclareAttackers {attackers:vec![(attacker,Target::Player(opponent))]}).is_err());
            // The joint attack and untap are exercised in the paired scenario.
            support::record(card.name);
            tested+=1;
            continue;
        }
        if card.chain.is_some_and(|c| c.target=="Formation" || c.target=="Mentor" && card.script.contains("K:CARDNAME can't attack or block alone.")) {
            // These creatures require a group fixture in place of solo combat.
            batch82::formation(&mut db, card);
            support::record(card.name);
            tested += 1;
            continue;
        }
        support::record(card.name);
        tested += 1;
        if defender {
            continue;
        }
        // The attack trigger on the creature itself changes damage before blockers.
        // The separate pump suite also verifies targeting, priority and cleanup.
        // A lord may boost itself before combat. Keep the independent printed
        // expectation here, including the difference between "all" and "other".
        let self_bonus = match card.name {
            "Andrios, Roaming Explorer" => 12, // Tapped and attacking, its own 4/3 becomes 16/9.
            "Undead Warchief" | "Training Drone" => 2,
            "The Juzam Master" | "Biowaste Blob" | "Daru Warchief" | "Gobhobbler Rats" | "Phantom Train"
            | "Nighthowler" => 1,
            "Pride of the Clouds" => 2, // Test Flyer and Test Rider.
            "Isleback Spawn" => 4, // Both libraries have sixteen cards.
            "Unlicensed Hearse" => 1,
            "Knight of Grace" => 1, // The defender controls Test Heavy, a black creature.
            "Molten Man, Inferno Incarnate" | "Multani, Yavimaya's Avatar" => 2,
            "Neheb, the Worthy" | "Gathan Raiders" => 2, // Empty hand.
            "Locutus, the One Who Speaks"=>1,
            "Guul Draz Specter"=>3, // The defending player has no hand.
            "Copperhoof Vorrac"=>6,
            "Scourge of Geier Reach" => 6, // All six opposing test creatures.
            "Scoria Cat" => 3, // No lands, no cards in hand or graveyard.
            "Gorilla Titan" => 4,
            "Carnage Interpreter" | "Spur Grappler" | "Demon's Jester" | "Dire Fleet Neckbreaker" => 2,
            "Thresher Lizard" => 1,
            "Battle Sliver" => 2,
            "Muscle Sliver" | "Predatory Sliver" | "Blade Sliver" | "Sinew Sliver" | "Kaysa"
            | "Assault Drone" => 1,
            _ => 0,
        };
        // The opposing Test Heavy is a black permanent.
        let self_bonus = self_bonus
            + own_grant.and_then(|c| c.ops.iter().find(|o| o.0 == "Boost")).map_or(0, |o| o.1)
            + i32::from(
                card.script
                    .contains("gets +1/+2 as long as an opponent controls a black permanent."),
            );
        // Rosa targets herself at the start of combat in this fixture.
        let rosa=card.name=="Rosa, Resolute White Mage";
        let entry=entry+i32::from(rosa);
        let power = if matches!(card.name,"Rasaad yn Bashir"|"Doran, the Siege Tower"|"Belligerent Brontodon"|"E. Honda, Sumo Champion"){game.card_view(attacker).toughness.unwrap()}else if dynamic {game.card_view(attacker).power.unwrap()}else{power};
        // Zimone assigns combat damage with the absolute value of her power.
        let power = if card.name=="Zimone the Calculating" {power.abs()} else {power};
        let power = power + entry + i32::from(matches!(card.name,"Operations Officer"|"Lionheart Glimmer"))
            + i32::from(has("K:Exalted"))
            + i32::from(has("K:Melee")) + i32::from(has("K:Dethrone"))
            + self_bonus
            + turn_effect
                .strip_prefix("gets +")
                .map_or(0, |s| s.split_once('/').unwrap().0.parse::<i32>().unwrap())
            + card
                .pump
                .filter(|p| p.attack && !p.targeted)
                .map_or(0, |p| p.delta[0]);
        let solo = card.chain.filter(|c| c.event=="combat_batch"
            && matches!(c.target,"attackSelf"|"solo"|"alone"|"own"|"noReadyLand"));
        let grants = |key: &str| solo.or(card.chain.filter(|c|c.target=="attack/attackers"))
            .is_some_and(|c| c.ops.iter().any(|o|o.0==key));
        let initial = game;
        for block in [false, true] {
            let mut bonus = i32::from(!block && card.name=="Frenzy Sliver");
            let mut life = [if card.name=="Death's Shadow"{-10}else{0}, 0];
            bonus += combat207::attack_bonus(card.name,block);
            match card.name {
                "Snooping Page" if !block => life[0]-=1,
                "Rampaging Ursaguana" => bonus+=2,
                "Iron-Craw Crusher" => bonus+=power, // only legal target is the attacker
                "Spiteful Sliver" if block => life[0]-=99,
                "Ainok Strike Leader" | "Ingris Stingerquill" => life[1]-=1,
                "Cyberman Patrol" if block => life[1]-=3,
                "Kroxa, Titan of Death's Hunger" => life[1]-=3, // defending hand is empty
                "Kibo, Uktabi Prince" => bonus+=1, // Test Rider is the only artifact the opponent can sacrifice.
                "Nacatl War-Pride" => life[1]-=18, // Six defenders generate six more 3/3 attackers.
                "Brash Taunter" if block => life[1]-=99,
                // The rider and Piru die simultaneously, leaving five other
                // nonlegendary creatures to receive 7 lifelink damage each.
                "Piru, the Volatile" if block => life[0]+=35,
                _=>{}
            }
            if card.name=="Shuttle Ace"{life[0]+=2;}
            if block && card.name=="Karplusan Wolverine"{life[0]-=1;}
            if block && card.name=="Slinking Giant"{bonus-=3;}
            // Only the creature itself attacks here. No spare mana or other attackers.
            match card.name {
                "Big Mother Mouser" | "Mortis Dogs"=>bonus+=2,
                "Blossoming Bogbeast"=>{bonus+=2;life[0]+=2;},
                "Cantankerous Captain" | "Eldrazi Linebreaker" | "Korok, Liberated Rage" |
                "Ornery Tumblewagg" | "Titans' Vanguard" | "Tribble Cluster" | "Tsagan, Raider Warlord" |
                "Silverwing Squadron"=>bonus+=1,
                "Dusk Urchins"=>bonus-=1,
                "Karn, Silver Golem" if block=>bonus-=4,
                "Silent Skimmer" | "Stampede Surfer"=>life[1]-=2,
                "Kurn, Son of Mogh"=>life[0]-=1,
                "Defiling Daemogoth" if !block=>{life[0]+=1;life[1]-=1;},
                "Alesha, Who Laughs at Fate"|"Ezio, Brash Novice"|"Herald of War"|"Kolaghan, the Storm's Fury"|
                "Killmonger, Ruthless Usurper"|"Sally Pride, Lioness Leader"|"Siege Veteran"|"Tegan Jovanka"=>bonus+=1,
                "Anim Pakal, Thousandth Moon"=>{bonus+=1;life[1]-=1;},
                "Badgey, Malicious Glitch"|"Screeching Soulbreaker"=>{life[0]+=1;life[1]-=1;},
                "Bellowing Fiend" if block=>{life[0]-=3;life[1]-=3;},
                "Burakos, Party Leader"|"Warren Warleader"=>life[1]-=1,
                "Carnage Gladiator"|"Vela the Night-Clad"|"Vengeful Dead" if block=>life[1]-=1,
                "Chainflail Centipede"=>bonus+=2,
                "Emissary of Despair" if !block=>life[1]-=1,
                "Goham Djinn"|"Halam Djinn"|"Ruham Djinn"|"Sulam Djinn"|"Zanam Djinn"=>bonus-=2,
                "Kari Zev, Skyship Raider"|"Spiteful Returned"=>life[1]-=2,
                "Nekusar, the Mindrazer"|"Seizan, Perverter of Truth"|"Sheoldred, the Apocalypse" if !block=>life[1]-=2,
                "Putrid Warrior"=>{life[0]-=1;life[1]-=1;},
                "Scuttling Doom Engine" if block=>life[1]-=6,
                "Sphinx Sovereign" if !block=>life[1]-=3,
                "Susurian Voidborn" if block=>{life[0]+=1;life[1]-=1;},
                "Atlas, Sizable Stooge"|"Dwynen, Gilt-Leaf Daen"|"Judge of Currents"=>life[0]+=1,
                "Death Charmer" if block=>life[1]-=2,
                "Soul Charmer" if block=>life[0]+=2,
                "Jund Sojourners" if block=>life[0]-=1,
                "Packsong Pup" if block=>life[0]+=power,
                "Shriek, Treblemaker" if block=>life[1]-=1,
                "Furnace Scamp" if !block=>life[1]-=3,
                "Boomer Scrapper"=>life[0]-=1,
                "Colossal Plow"=>life[0]+=3,
                "Drakuseth, Maw of Flames"=>life[0]-=4,
                "Glissa Sunslayer" if !block=>life[0]-=1,
                "Sangromancer" if block=>life[0]+=3,
                "Titan Hunter" if !block=>life[0]-=4,
                "Nyx Herald"|"Riot Ringleader"|"Slimy Dualleech"|"Telim'Tor"|"Thoughtweft Imbuer"|"Treetop Ambusher"|"Vile Deacon"=>bonus+=1,
                "Stonebrow, Krosan Hero"=>bonus+=2,
                "Patron of the Kitsune"|"Teacher's Pest"=>life[0]+=1,
                "Pugnacious Pugilist"=>life[1]-=1,
                // The blocked source dies before the token's delayed sacrifice.
                "Venerated Stormsinger"=>{life[0]+=1;life[1]-=1;},
                "Oroku Saki, Shredder Rising" if !block=>life[0]-=1,
                "Kothophed, Soul Hoarder" if block=>life[0]-=1,
                "Adanto Vanguard"|"Anointed Deacon"|"Patron of the Akki"|"Sazh Katzroy"|"Unchained Berserker"=>bonus+=2,
                "Butcher Orgg" if block=>life[1]-=4,
                "Alms Beast" if block=>life[1]+=99,
                "Al Bhed Salvagers" if block=>{life[0]+=1;life[1]-=1;},
                "Boggart Prankster"|"Nagao, Bound by Honor"|"Ouroboroid"|"Veteran of the Depths"=>bonus+=1,
                "Combustion Man"=>life[0]-=4,
                "Parhelion II"=>life[1]-=8,
                "Postmortem Professor"=>{life[0]+=1;life[1]-=1;},
                "Razorkin Needlehead"|"Thornbow Archer"=>life[1]-=1,
                "Rhys the Exiled"=>life[0]+=1,
                "Savanti Romero, Time's Exile"=>{bonus+=1;life[0]-=1;},
                "Slash, Reptile Rampager"=>life[1]-=2,
                "Soldevi Steam Beast"=>life[1]+=2,
                "Throatseeker" if !block=>life[0]+=3,
                "Arabella, Abandoned Doll"=>{life[0]+=1;life[1]-=1;},
                "General Kreat, the Boltbringer"=>life[1]-=2, // Goblin and its entry trigger.
                "Mardu Shadowspear"|"Calculating Lich"=>life[1]-=1,
                "Sardian Avenger"=>{bonus+=1;if block{life[1]-=1;}},
                "Gau, Feral Youth"|"Gary Clone"=>bonus+=1,
                "Gorilla Berserkers" if block=>bonus+=4,
                "Beckoning Will-o'-Wisp" | "Iron Man, Tony Stark" | "Temmet, Naktamun's Will"=>bonus+=1,
                "Kalonian Hydra"=>bonus+=4,
                "Basilica Stalker" | "Emissary of Hope" if !block=>life[0]+=1,
                "Black Widow, Deadly Hunter" if !block=>life[0]-=1,
                "Lightning Reaver" if !block=>life[1]-=1,
                "Geist of Saint Traft"=>life[1]-=4,
                "Krenko, Tin Street Kingpin" | "Predator Ooze" | "Dream Trawler" => bonus+=1,
                "Elephant-Mandrill" => bonus+=1, // Test Rider is the only opposing artifact.
                "Skyknight Vanguard" | "Ghost-Spider, Gwen Stacy" | "Hellrider" => life[1]-=1,
                "Suki, Kyoshi Warrior" => { bonus+=1; life[1]-=1; },
                "Wreck Remover" => life[0]+=1,
                "Selfless Samurai" => life[0]+=2,
                "Voice of the Vermin" => bonus+=2,
                "Canopy Stalker" if block => life[0]+=2,
                "Geralf's Messenger" | "Massacre Wurm" if block => life[1]-=2,
                "Terrors of the Track" if block => { life[0]+=1; life[1]-=1; },
                // Only the attacker is in its party / eligible for bolster.
                "Grotag Bug-Catcher" | "Dromoka Captain" => bonus+=1,
                "Pathbreaker Ibex" => bonus+=3,
                "Compassionate Healer" | "Wakandan Tusker" => life[0]+=1,
                "Shroudstomper"=>{life[0]+=2;life[1]-=2;},
                "Kokusho, the Evening Star" if block=>{life[0]+=5;life[1]-=5;},
                "Fangren Marauder" if block=>life[0]+=5,
                "Brushwagg" if block => bonus-=2,
                "Chub Toad"|"Dromosaur"|"Raging Gorilla" if block => bonus+=2,
                "Escaped Null" if block => bonus+=5,
                "Goblin Elite Infantry" if block => bonus-=1,
                // Newly attacking tokens go unblocked in this fixture even when
                // the creature that made them is blocked.
                "Leonin Warleader" => {life[1]-=2;life[0]+=2;},
                "Falconer Adept" | "Worf, Still Not Merry" => life[1]-=1,
                "Gemini Engine" => life[1]-=3,
                "Gahiji, Honored One"|"Battle-Rattle Shaman" => bonus+=2,
                "Eiganjo Exemplar" | "Black Panther, Claws of Bast" | "Most Valuable Slayer" => bonus+=1,
                "Dwarven Berserker" if block => bonus+=3,
                "Cave Tiger" if block => bonus+=1,
                "Ichorclaw Myr" if block => bonus+=2,
                "Rakdos Roustabout" if block => life[1]-=1,
                "Vedalken Ghoul" if block => life[1]-=4,
                "Frilled Deathspitter" if block => life[1]-=2,
                "Sun-Crowned Hunters" if block => life[1]-=3,
                "Hasran Ogress" => life[0]-=3,
                "Baleful Force" if !block => life[0]-=1,
                "Assault Intercessor" if block => life[1]-=2,
                "Gimli, Counter of Kills" if block => life[1]-=1,
                _=>{}
            }
            if block {
                life[1] -= card.script.lines().find_map(|s| s.strip_prefix("K:Afflict:"))
                    .map_or(0, |s| s.parse::<i32>().unwrap());
            }
            if let Some(chain) = card.chain {
                let fires = match chain.event {
                    "attack" => true,
                    "combat_batch" => solo.is_some(),
                    "taps" => !vigilance,
                    "blocked" | "dies_self" => block,
                    _ => false,
                };
                if fires {
                    for &(op, x, y) in chain.ops {
                        match op {
                            "GainLife" => {
                                life[0] += x;
                                life[1] += y;
                            }
                            "DealDamage" | "LoseLife" => {
                                life[0] -= x;
                                life[1] -= y;
                            }
                            "player" => life[1] -= x,
                            "Pump" | "PutCounter" => bonus += x,
                            _ => {}
                        }
                    }
                }
            }
            if let Some(c) = single {
                let (op,x,_) = c.ops[0];
                match (c.target,op) {
                    ("attack","team"|"attackers"|"teamCount"|"power") => bonus += x,
                    ("attack","life") => life[0] += x,
                    ("eachUpkeep","life") if !block => life[0] += x,
                    ("hurt","life") if block => life[0] += x,
                    _ => {}
                }
            }
            let vehicle_bonus=i32::from(matches!(card.name,"Renegade Freighter"|"Untethered Express"));
            let power = power + match card.name {
                "Holga, Relentless Rager" => 6, // Six defending creatures, even in the tapped control.
                "Inspirited Vanguard"|"Dromoka, the Eternal"|"Radiant, Archangel"=>2,
                "Haliya, Ascendant Cadet"|"Lavakin Brawler"|"Mayhem Patrol"|"Fangren Firstborn"|"Grasping Scoundrel"|"Akroan Hoplite"|"Goblin General"|"Rubblebelt Raiders"|"Cave People"=>1,
                "Kruge, Genesis Seeker"|"Laelia, the Blade Reforged"|"Araña, Heart of the Spider"=>1,
                "Elvish Berserker" if block=>1,
                "Asari Captain"|"Auron, Venerated Guardian"|"Sinkhole Surveyor"|"Thundering Raiju"=>1,
                "Dapper Shieldmate" | "Nobilis of War" => 2,
                "Haunted Hellride" | "Immersturm Predator" | "Prairie Survivalist" => 1,
                "Zurgo's Vanguard" => 1, // Counts its mobilized Warrior in addition to the Warrior's damage.
                _ => 0,
            } + 2*i32::from(card.name=="Brambleguard Captain") + i32::from(card.name=="Marshal of the Lost")
                + bonus + vehicle_bonus
                + if block {
                    card.script
                        .lines()
                        .find_map(|s| s.strip_prefix("K:Bushido:"))
                        .map_or(0, |s| s.parse::<i32>().unwrap())
                } else {
                    0
                };
            // Use the attack trigger's swapped values for both damage and survival.
            let toughness = if dynamic {initial.card_view(attacker).toughness.unwrap()}else{pt.split_once('/').unwrap().1.parse::<i32>().unwrap()};
            let toughness = toughness + match card.name {
                "Kruge, Genesis Seeker"|"Laelia, the Blade Reforged"|"Dromoka Captain"|"Marshal of the Lost"|"Araña, Heart of the Spider"=>1,
                "Pathbreaker Ibex"=>3,
                "Black Panther, Claws of Bast"=>1,
                "Brushwagg"|"Chub Toad" if block=>2,
                "Dromosaur"|"Raging Gorilla" if block=>-2,
                "Goblin Elite Infantry" if block=>-1,
                "Ichorclaw Myr" if block=>2,
                "Cave Tiger" if block=>1,
                _=>0
            };
            let mut rolled=false;
            let (mut power, toughness) = if grants("SwapPT") {
                (toughness + entry, power)
            } else {
                (power, toughness + entry + vehicle_bonus)
            };
            // Menace needs a group declaration, exercised in catalog_menace.
            if block && (unblockable || matches!(card.name,"Torrent Elemental"|"Novablast Wurm"|"Dream Prowler"|"Thing from the Deep"|"Yuan-Ti Malison"|"Archetype of Imagination"|"Meandering Towershell"|"Rotting Giant"|"Elesh Norn, Grand Cenobite"|"One, Borg Evolved") || has("K:Menace") || card.name=="Fear of the Dark") {
                continue;
            }
            let mut game = initial.clone();
            let mut combat_number = 0;
            if card.name=="Chained Throatseeker" {
                game.players[1].counters.insert(mtg_engine::card::CounterKind::Named("POISON".into()),1);
            }
            // At the start of the block step, the defending artifact closes
            // the block window. Remove it in the blocked control.
            let artifact_evasion=matches!(card.name,"Bouncing Beebles"|"Scrapdiver Serpent"|"Neurok Spy");
            let rider=if artifact_evasion && block {
                let spell=game.player(owner).hand[0];
                game.submit(owner,Action::cast(spell,vec![Target::Object(rider)])).unwrap();
                game.submit(owner,Action::Pass).unwrap();
                game.submit(opponent,Action::Pass).unwrap();
                assert!(!game.battlefield.contains(&rider));
                flyer
            }else{rider};
            let mandatory = card.name=="Nacatl War-Pride" || has("K:CARDNAME must be blocked if able.")
                || has("K:All creatures able to block CARDNAME do so.")
                || has("K:MustBeBlockedByAll:Creature.withFlying");
            if mandatory {
                // Preserve both damage controls. A legal solo block needs the
                // other defenders tapped, and an open attack needs all tapped.
                for id in game.battlefield.clone() {
                    if game.obj(id).controller==opponent && (!block || id!=rider) {
                        std::sync::Arc::make_mut(&mut game.objects[id.0 as usize]).tapped=true;
                    }
                }
            }
            let mut blocked_checked = false;
            let mut finished = false;
            for _ in 0..150 {
                match game.pending() {
                    Decision::GameOver {winners} if card.name=="Blightsteel Colossus" => {
                        // An unblocked 11/11 infect creature ends the game before the next turn.
                        assert!(!block && blocked_checked);
                        assert_eq!(winners,vec![owner]);
                        assert_eq!(game.poison(opponent),11);
                        assert_eq!(game.player(opponent).life,defending_life);
                        assert_eq!(game.player(owner).life,attacking_life);
                        assert!(game.battlefield.contains(&attacker) && game.battlefield.contains(&rider));
                        finished=true;
                        break;
                    }
                    // No other effect went on the stack this turn. Accepting
                    // the end-step change makes the unblocked Weird a 0/0.
                    Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Optional,..}
                        if card.name=="Geometric Weird" => {
                        assert!(!block);
                        let mut accept = game.clone();
                        accept.submit(player, Action::yes(true)).unwrap();
                        for _ in 0..8 {
                            if !accept.battlefield.contains(&attacker) {break;}
                            let (p,a) = scenario::default_answer(&accept).unwrap();
                            accept.submit(p,a).unwrap();
                        }
                        assert!(accept.player(owner).graveyard.iter().any(|&x|
                            accept.obj(x).moved_from == Some(attacker)));
                        game.submit(player, Action::yes(false)).unwrap();
                    }
                    // These optional costs remove or tap the lone attacker, grant menace,
                    // or remove it from combat. Keep a legal single-block control.
                    Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,..}
                        if matches!(card.name,"Ambassador Blorpityblorpboop"|"Felothar, Dawn of the Abzan"|"Reservoir Kraken"|"Mukotai Soulripper"|"Norin, Swift Survivalist")=>{
                        game.submit(player,Action::yes(false)).unwrap();
                    }
                    Decision::Allocate{player,spec,..} if card.name=="Butcher Orgg"=>{
                        assert_eq!(spec.total,6);
                        assert!(spec.targets.contains(&Target::Player(opponent)) && spec.targets.contains(&Target::Object(rider)));
                        let amounts=spec.targets.iter().map(|t|match t {
                            Target::Player(p) if *p==opponent=>if block{4}else{6},
                            Target::Object(x) if *x==rider && block=>2,
                            _=>0
                        }).collect();
                        game.submit(player,Action::Allocate{amounts}).unwrap();
                    }
                    Decision::PickTargets{player, ref options,..} if card.name=="Dreamshackle Geist" => {
                        let t=Target::Object(ground);
                        assert!(options.contains(&t));
                        game.submit(player,Action::PickTargets{targets:vec![t]}).unwrap();
                    }
                    Decision::PickCards{player, options, purpose:mtg_engine::decision::Purpose::Sacrifice, ..}
                        if card.name=="Daemogoth Titan" => {
                        let pilot = *options.iter().find(|&&i|game.obj(i).card.name=="Test Pilot").unwrap();
                        game.submit(player,Action::PickCards{cards:vec![pilot]}).unwrap();
                    }
                    Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Optional,..}
                        if matches!(card.name,"Vengeful Villagers"|"Attack-in-the-Box"|"The Falcon, Airship Restored") => {
                        // The dedicated attack fixture accepts and checks the delayed sacrifice.
                        game.submit(player,Action::PickOptions{picks:vec![1]}).unwrap();
                    }
                    Decision::PickTargets{player,options,..} if matches!(card.name,
                        "Steampath Charger"|"Shady Informant"|"Ember-Fist Zubera"|"Gang of Devils"|"Inferno Titan"|"Judith, the Scourge Diva"|
                        "Keldon Marauders"|"Murderous Redcap"|"Orcish Hellraiser") => {
                        let target=Target::Player(opponent);
                        assert!(options.contains(&target));
                        life[1]-=match card.name {
                            "Gang of Devils"|"Inferno Titan"=>3,
                            "Shady Informant"|"Orcish Hellraiser"=>2,
                            _=>1,
                        };
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::PickTargets{player,options,..} if card.name=="Skysovereign, Consul Flagship" => {
                        let victim=Target::Object(flyer);
                        assert!(options.contains(&victim));
                        game.submit(player,Action::PickTargets{targets:vec![victim]}).unwrap();
                    }
                    Decision::PickTargets {player, options, ..}
                        if matches!(card.name,"Blood Artist"|"Falkenrath Noble"|"Magmatic Force"|"Hissing Iguanar"|"Queza, Augur of Agonies"|"Goblin Medics"|"Storm God's Oracle"|"Tibalt's Rager") => {
                        let target=Target::Player(opponent);
                        assert!(options.contains(&target));
                        life[1]-=if matches!(card.name,"Magmatic Force"|"Storm God's Oracle") {3}else{1};
                        if matches!(card.name,"Blood Artist"|"Falkenrath Noble"|"Queza, Augur of Agonies"){life[0]+=1;}
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::PickTargets {player, options, ..} if matches!(card.name,"Battlesong Berserker"|"Most Valuable Slayer"|"Frilled Deathspitter"|"Sun-Crowned Hunters") => {
                        let target=match card.name {
                            "Battlesong Berserker"=>Target::Object(*game.battlefield.iter().find(|&&id|game.obj(id).card.name=="Test Pilot").unwrap()),
                            "Most Valuable Slayer"=>Target::Object(attacker),
                            _=>{assert!(block);Target::Player(opponent)}
                        };
                        assert!(options.contains(&target));
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::PickTargets{player,options,..} if card.name=="Battle-Rattle Shaman"=>{
                        assert!(options.contains(&Target::Object(attacker)));
                        game.submit(player,Action::PickTargets{targets:vec![Target::Object(attacker)]}).unwrap();
                    }
                    Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Optional,..} if card.name=="Battle-Rattle Shaman"=>{
                        game.submit(player,Action::PickOptions{picks:vec![0]}).unwrap();
                    }
                    Decision::PickTargets{player,options,..} if matches!(card.name,"Fire-Omen Crane"|"Needletooth Raptor")=>{
                        let aim=Target::Object(ground);
                        assert!(options.contains(&aim));
                        game.submit(player,Action::PickTargets{targets:vec![aim]}).unwrap();
                    }
                    Decision::PickTargets {player, options, ..} if single.is_some() => {
                        if single.unwrap().ops[0].0=="foeMill" {
                            let target=Target::Player(PlayerId(1));
                            assert!(options.contains(&target));
                            game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                            continue;
                        }
                        let aim = if single.unwrap().ops[0].0=="tap" {"Test Small"} else {"Test Pilot"};
                        let victim=game.battlefield.iter().copied().find(|&i|game.obj(i).card.name==aim && options.contains(&Target::Object(i)))
                            .or_else(||options.iter().find_map(|t|if let Target::Object(id)=t{Some(*id)}else{None})).expect(card.name);
                        assert!(options.contains(&Target::Object(victim)), "{}", card.name);
                        game.submit(player,Action::PickTargets{targets:vec![Target::Object(victim)]}).unwrap();
                    }
                    Decision::PickOptions {player, purpose:mtg_engine::decision::Purpose::PayCost,..}
                        if card.name=="Arrogant Poet" => {
                        game.submit(player,Action::PickOptions{picks:vec![1]}).unwrap();
                    }
                    Decision::PickTargets{player,options,min:1,max:1,..}
                        if matches!(card.name,"Vengeful Villagers"|"Tidus, Blitzball Star"|"Ashen Rider"|"Necropede"|"Wanderwine Distracter"|"Clamor Shaman"|"Erithizon"|"Grotag Thrasher"|"Mardu Roughrider"|"Careless Celebrant"|"Slaughterhouse Bouncer"|"Phyrexian Bloodstock") => {
                        let target=options.into_iter().find(|t| matches!(t,Target::Object(id) if *id!=rider && *id!=ground && *id!=attacker)).expect(card.name);
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::PickTargets{player,options,..} if card.name=="Plasma Jockey"=>{
                        let target=Target::Object(flyer);
                        assert!(options.contains(&target));
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::DeclareAttackers { player, .. } if player == owner => {
                        if dhalsim {
                            assert!(game.can_block(ground,attacker));
                            assert!(game.card_view(attacker).keywords.contains(&mtg_engine::card::Keyword::Hexproof));
                        }
                        if rosa {
                            assert!(game.characteristics(attacker).keywords.iter().any(|k|format!("{k:?}")=="Lifelink"));
                            assert_eq!(game.card_view(attacker).power,Some(power));
                        }

                        combat_number += 1;
                        let mut attackers=vec![(attacker,Target::Player(opponent))];
                        // A second zero-power attacker disables solo evasion.
                        if block && matches!(card.name,"Ma Chao, Western Warrior" | "Imoen, Trickster Friend") {
                            let mate=game.battlefield.iter().copied().find(|&x|game.obj(x).card.name=="Ornithopter").unwrap();
                            attackers.push((mate,Target::Player(opponent)));
                        }
                        if matches!(card.name,"Legion Warboss"|"Goblin Rabblemaster") {
                            assert!(game.clone().submit(player,Action::DeclareAttackers{attackers:attackers.clone()}).is_err());
                            let goblins:Vec<_>=game.battlefield.iter().copied().filter(|&i|game.obj(i).token && game.obj(i).controller==owner && game.characteristics(i).types.has_subtype("Goblin")).collect();
                            assert_eq!(goblins.len(),1);
                            assert_eq!(game.card_view(goblins[0]).power,Some(1));
                            attackers.push((goblins[0],Target::Player(opponent)));
                        }
                        game.submit(player,Action::DeclareAttackers{attackers})
                        .unwrap_or_else(|e| panic!("{}: {e}", card.name));
                        assert_eq!(game.obj(attacker).tapped, !vigilance, "{}", card.name);
                        if card.name=="Leviathan" {
                            assert_eq!(game.player(owner).graveyard.iter().filter(|&&id|game.obj(id).card.name=="Island").count(),2);
                        }
                    }
                    Decision::DeclareBlockers { player, .. } if player == opponent => {
                        if dhalsim {
                            assert!(!game.obj(attacker).tapped);
                            assert!(!game.card_view(attacker).keywords.contains(&mtg_engine::card::Keyword::Hexproof));
                            assert!(game.clone().submit(player,Action::DeclareBlockers{blocks:vec![(ground,attacker)]}).is_err());
                        }
                        if card.name=="Holga, Relentless Rager" {
                            assert_eq!(game.card_view(attacker).power,Some(10));
                        }
                        assert_eq!(
                            game.can_block(ground, attacker),
                            ground_allowed && !dhalsim && !matches!(card.name,"Titanium Man"|"Terra, Herald of Hope"|"Puppet Master, String Puller"),
                            "{}",
                            card.name
                        );
                        assert_eq!(
                            game.can_block(rider, attacker),
                            !unblockable && (!matches!(card.name,"Ma Chao, Western Warrior" | "Imoen, Trickster Friend") || block),
                            "{}",
                            card.name
                        );
                        if card.name=="Nacatl War-Pride" {
                            let copies:Vec<_>=game.battlefield.iter().copied()
                                .filter(|&i|game.obj(i).token && game.obj(i).card.name==card.name).collect();
                            assert_eq!(copies.len(),6);
                            assert!(copies.iter().all(|&i|game.obj(i).tapped));
                        }
                        blocked_checked = true;
                        let blocks = if card.name=="Karlach, Fury of Avernus" && combat_number==2 {
                            // The first strike killed the rider during the first combat.
                            assert_eq!(game.battlefield.contains(&rider),!block);
                            vec![]
                        } else if block && card.name=="Tromokratis" {
                            let group:Vec<_>=game.battlefield.iter().copied().filter(|&i|game.obj(i).controller==opponent).map(|i|(i,attacker)).collect();
                            assert_eq!(group.len(),5);
                            assert!(game.clone().submit(player,Action::DeclareBlockers{blocks:group[1..].to_vec()}).is_err());
                            group
                        } else if block && card.name=="Hexmark Destroyer" {
                            let mut group=vec![(rider,attacker),(ground,attacker),(flyer,attacker)];
                            for name in ["Test Heavy","Test Small","Test Spirit"] {
                                let id=game.battlefield.iter().copied().find(|&x|game.obj(x).card.name==name).unwrap();
                                group.push((id,attacker));
                            }
                            assert!(game.clone().submit(player,Action::DeclareBlockers{blocks:group[..5].to_vec()}).is_err());
                            group
                        } else if block && matches!(card.name,"Guile"|"Gorilla Berserkers"|"Rampaging Ceratops"|"Phyrexian Colossus"|"Troll of Khazad-dûm"|"Pathrazer of Ulamog") {
                            let pair=vec![(rider,attacker),(ground,attacker)];
                            assert!(game.clone().submit(player,Action::DeclareBlockers{blocks:pair}).is_err());
                            vec![(rider,attacker),(ground,attacker),(flyer,attacker)]
                        } else if block && matches!(card.name,"Frenzied Gorespawn"|"Rubblebelt Braggart"|"Frontier Warmonger"|"Carnage Interpreter"|"Hagra Constrictor"|"Pyreheart Wolf"|"Black Widow, Double Agent"|"Blood-Chin Rager") {
                            let solo=Action::DeclareBlockers{blocks:vec![(rider,attacker)]};
                            assert!(game.clone().submit(player,solo).is_err());
                            vec![(rider,attacker),(ground,attacker)]
                        } else if block {
                            vec![(rider, attacker)]
                        } else {
                            vec![]
                        };
                        game.submit(player, Action::DeclareBlockers { blocks })
                            .unwrap();
                    }
                    Decision::DeclareAttackers { player, .. } | Decision::Priority { player }
                        if player == opponent && (matches!(game.pending(), Decision::DeclareAttackers{..})
                        // Check the combat result before the defending player's upkeep taxes.
                        || (game.active==opponent && game.step==mtg_engine::Step::Upkeep && matches!(card.name,"Kataki, War's Wage"|"Magus of the Tabernacle"))
                        || (game.active==opponent && game.step==mtg_engine::Step::Main1 && matches!(card.name,"Zagorka, Mother of Sanctum"|"Piru, the Volatile"|"Balefire Dragon"|"Phyrexian Obliterator"|"Novablast Wurm"|"Blinding Angel"|"False Prophet"|"Bearer of the Heavens"))) => {
                        if card.name=="Bob, Reluctant HYDRA Agent" {
                            assert!(game.player(owner).hand.iter().any(|&id| game.obj(id).card.name==card.name));
                            assert_eq!(game.player(owner).life,22);
                            assert_eq!(game.player(opponent).life,defending_life-2);
                            finished=true; break;
                        }
                        if matches!(card.name,"Meandering Towershell"|"Rotting Giant"){
                            let zone=if card.name=="Rotting Giant"{&game.player(owner).graveyard}else{&game.player(owner).exile};
                            assert!(zone.iter().any(|&id|game.obj(id).card.name==card.name));
                            assert_eq!(game.player(opponent).life,defending_life);
                            finished=true;break;
                        }
                        if card.name=="Thing from the Deep" {
                            assert!(game.player(owner).graveyard.iter().any(|&id|game.obj(id).card.name==card.name));
                            assert_eq!(game.player(opponent).life,defending_life);
                            finished=true;
                            break;
                        }
                        if card.name=="Norin the Wary" {
                            // Exile removed Norin from combat before blocks.
                            assert!(!game.battlefield.contains(&attacker));
                            assert!(game.battlefield.iter().any(|&i|game.obj(i).card.name==card.name && game.obj(i).controller==owner));
                            assert_eq!(game.player(opponent).life,defending_life);
                            assert_eq!(game.player(owner).life,20);
                            assert!(game.battlefield.contains(&rider));
                            finished=true;
                            break;
                        }
                        if card.name=="Novablast Wurm" {
                            assert_eq!(game.battlefield,vec![attacker]);
                            assert_eq!(game.player(opponent).graveyard.len(),blockers.len());
                            assert_eq!(game.player(opponent).life,defending_life-power);
                            assert_eq!(game.player(owner).life,20);
                            finished=true;break;
                        }
                        if card.name=="Torrent Elemental" {
                            assert!(!blocked_checked);
                        }
                        if matches!(card.name,"Karlach, Fury of Avernus"|"Raphael, Tag Team Tough"|"Godo, Bandit Warlord") && !block {
                            assert_eq!(combat_number,2);
                        }
                        if matches!(card.name,"Velukan Dragon"|"Goblin Bowling Team") || card.name=="Sly Spy" && !block {assert!(rolled,"{}",card.name);}
                        if card.name=="Blightsteel Colossus" {
                            assert!(block);
                            assert_eq!(game.poison(opponent),9);
                        }
                        if matches!(card.name,"Ma Chao, Western Warrior" | "Imoen, Trickster Friend") {
                            assert_eq!(blocked_checked,block,"{} alone has no eligible blocker",card.name);
                        }
                        assert!(blocked_checked || matches!(card.name,"Ma Chao, Western Warrior"|"Imoen, Trickster Friend"|"Torrent Elemental"|"Dream Prowler"|"Yuan-Ti Malison"|"Archetype of Imagination"|"Elesh Norn, Grand Cenobite") || artifact_evasion && !block || unblockable || mandatory && !block, "{}", card.name);
                        let double = matches!(card.name,"Atarka, World Render"|"Bruse Tarl, Boorish Herder"|"One, Borg Evolved") || has("K:Double Strike") || matches!(card.name,"Avatar of Slaughter"|"Rakdos Pit Dragon"|"Seifer Almasy"|"Blade Historian"|"Rafiq of the Many"|"Squall, SeeD Mercenary");
                        let early = matches!(card.name,"Momentum Rumbler"|"Karlach, Fury of Avernus"|"Angelic Skirmisher"|"Purraj of Urborg"|"Soltari Lancer"|"Black Widow, Double Agent"|"Ankle Shanker"|"Most Valuable Slayer") || double || has("K:First Strike") || grants("First Strike");
                        let lethal = if card.name=="Gorilla Berserkers" {6} else if matches!(card.name,"Bolg, Erebor's Reckoning"|"Maha, Its Feathers Night"|"Godhead of Awe"|"Goblin Javelineer"|"Somberwald Vigilante") || matches!(card.name,"Kagha, Shadow Archdruid"|"Crossway Troublemakers") || has("K:Deathtouch") || has("K:Flanking") || card.name=="Smog Elemental" {
                            1
                        } else {
                            2
                        };
                        // First strike damage to a player grows this attacker before regular damage.
                        let second_hit = i32::from(!block && card.name == "Markov Blademaster");
                        let total = if double {
                            2 * power.max(0) + second_hit
                        } else {
                            power
                        };
                        let killed = power >= lethal;
                        match card.name {
                            "Crystal Golem" => assert_eq!(game.is_phased_out(attacker),!block),
                            "Gloom Surgeon" => assert_eq!(game.player(owner).exile.len(), if block {99}else{0}),
                            "Impetuous Devils" => assert!(game.player(owner).graveyard.iter().any(|&id|game.obj(id).card.name==card.name)),
                            _=>{}
                        }
                        let survived = !combat207::leaves_after_attack(card.name) && !matches!(card.name,"Impetuous Devils"|"Crystal Golem"|"Whispering Specter"|"Furnace Scamp"|"Gorbag of Minas Morgul"|"Dust Stalker"|"Frostbite Pyromental"|"Impaler Shrike"|"Keldon Battlewagon"|"RMS Titanic"|"Brackwater Elemental"|"Fog Elemental"|"Ichorid"|"Mardu Blazebringer"|"Phantom Whelp"|
                            "Quicksilver Behemoth"|"Saprazzan Outrigger"|"Windscouter"|"Vebulid"|"Drinker of Sorrow"|"Leyline Phantom"|"Obzedat, Ghost Council") && !(card.name=="Kathari Bomber" && !block) && !matches!(card.name,"Runaway Carriage"|"Lightning Serpent"|"Hell's Thunder"|"Hellspark Elemental"|"Inferno Hellion"|"Shatterskull Charger"|"Fleeting Effigy"|"Lightning Shrieker"|"Blitz Hellion"|"Arc Runner"|"Lightning Skelemental"|"Blistering Firecat"|"Cactuar"|"Lathnu Hellion"|"Stenchskipper") && !single.is_some_and(|c|c.target=="end") && ((!block && card.name!="Crumbling Colossus" && !card.chain.is_some_and(|c|c.target=="EndBounce"))
                            || matches!(card.name,"Gloom Surgeon"|"Pack Leader"|"Clergy of the Holy Nimbus"|"Knight of the Holy Nimbus"|"Mossbridge Troll") || combat207::survives_hit(card.name) || ((skulk || dhalsim) && toughness + entry > 1)
                            || matches!(card.name,"Leery Fogbeast"|"Ant-Man, Elusive Avenger"|"Primaris Chaplain"|"Angelic Guardian"|"Godhead of Awe") || has("K:Indestructible") || grants("Indestructible")
                            || matches!(card.name,"Acolyte of the Inferno"|"Grasping Giant"|"Inferno Elemental"|"Rust Scarab"|"Sevinne, the Chronoclasm"|
                                "Ironscale Hydra"|"Prehistoric Pet"|"Sylvan Basilisk"|"Tegan Jovanka"|"Armored Transport"|"Seraph of the Sword"|"Argothian Treefolk"|"Elven Warhounds"|"Istvan, Butcher of Eln"|"Uncle Istvan"|"Champion Lancer"|"Cho-Manno, Revolutionary"|"Dawn Elemental"|"Diamond Weapon"|"Everdawn Champion")
                            || matches!(card.name,"Gustcloak Runner"|"Gustcloak Sentinel"|"Ogre Leadfoot")
                            || (early && killed && card.name!="Avatar of Slaughter")
                            || ((rider == ground || matches!(card.name,"Doran, the Siege Tower"|"E. Honda, Sumo Champion"))
                                && toughness > 2));
                        assert_eq!(
                            game.battlefield.contains(&attacker),
                            survived,
                            "{}",
                            card.name
                        );
                        assert_eq!(
                            game.battlefield.contains(&rider),
                            card.name!="Elesh Norn, Grand Cenobite" && !(card.name=="Balefire Dragon" && !block) && (matches!(card.name,"Loafing Giant"|"Nivea, Beloved Battlemage"|"Ignoble Soldier"|"Leery Fogbeast"|"Grazilaxx, Illithid Scholar"|"Gustcloak Runner"|"Gustcloak Sentinel") || !block || (total < lethal && !matches!(card.name,"Plague Fiend"|"Quagmire Lamprey"|"Goblin Swine-Rider"|"Elven Warhounds"))) && !(matches!(card.name,"P-Joven and Chandler"|"Parapet Thrasher"|"Killmonger, Ruthless Usurper"|"Rustmouth Ogre"|"Trygon Predator"|"Caustic Wasps"|"Sunder Shaman"|"Scion of Calamity"|"Molder Slug") && !block),
                            "{}",
                            card.name
                        );
                        match card.name {
                            "Drinker of Sorrow" => assert!(game.player(owner).graveyard.iter().any(|&x|game.obj(x).card.name==card.name)),
                            "Leyline Phantom" if !block => assert!(game.player(owner).hand.iter().any(|&x|game.obj(x).card.name==card.name)),
                            "Obzedat, Ghost Council" if !block => assert!(game.player(owner).exile.iter().any(|&x|game.obj(x).card.name==card.name)),
                            "Elven Warhounds" if block => assert!(game.player(opponent).hand.iter().any(|&x|game.obj(x).card.name=="Test Rider")),
                            "Gorilla Berserkers" if block => assert!(!game.battlefield.contains(&ground) && !game.battlefield.contains(&flyer)),
                            _=>()
                        }
                        if let Some(chain) = death_sweep {
                            let penalty = if survived { 0 } else { chain.ops[0].2 };
                            assert!(game.battlefield.iter().any(|&id| game.obj(id).controller == opponent
                                && game.obj(id).def.name == "Test Pilot"), "{}", card.name);
                            assert_eq!(game.battlefield.contains(&ground), 2 + penalty > 0, "{}", card.name);
                        }
                        if !survived {
                            match card.name {
                                "Undead Augur"|"Midnight Reaper" | "Corpse Augur" => life[0]-=1,
                                "Silent-Chant Zubera"|"Sister Repentia"|"Tocasia's Onulet"=>life[0]+=2,
                                "Mycoid Shepherd"=>life[0]+=5,
                                "Sultai Flayer"=>life[0]+=4,
                                "Fyndhorn Druid" if block=>life[0]+=4,
                                "Blistergrub" => life[1]-=2,
                                "Haywire Mite"=>life[0]+=2,
                                "Cruel Celebrant" | "Vengeful Bloodwitch" | "Zulaport Cutthroat"=>{life[1]-=1;life[0]+=1;},
                                "Centaur Safeguard"=>life[0]+=3,
                                _=>{}
                            }
                        }
                        match card.name {
                            // The additional Human tokens remain unblocked even when the Garrison is blocked.
                            "Hanweir Garrison" => {
                                assert_eq!(game.permanents_of(owner).iter().filter(|&&x| game.obj(x).token
                                    && game.characteristics(x).types.has_subtype("Human")).count(), 2);
                                life[1] -= 2;
                            }
                            "Eleven, the Mage" => {
                                life[0]-=1;
                                assert_eq!(game.player(owner).hand.len(),1);
                            }
                            "Dhalsim, Pliable Pacifist" => {
                                assert_eq!(game.player(owner).hand.len(),usize::from(!block));
                                assert!(game.card_view(attacker).keywords.contains(&mtg_engine::card::Keyword::Hexproof));
                                assert!(game.can_block(ground,attacker));
                            }
                            // Mishra is the only declared attacker in this fixture.
                            "Mishra, Claimed by Gix" => { life[0] += 1; life[1] -= 1; },
                            "Abattoir Ghoul" if block && killed=>life[0]+=2,
                            "Shadowheart, Sharran Cleric" if survived=>{life[0]-=1;life[1]-=1;},
                            "Asylum Visitor" if survived=>life[0]-=1,
                            "Barbed Servitor" if !block=>life[0]-=1,
                            "Barbed Servitor" | "Donna Noble" if block=>life[1]-=99,
                            "Boros Reckoner" | "Truefire Captain" | "Firedrinker Satyr" | "Thrashing Mudspawn" if block=>life[0]-=99,
                            "Kami of the Honored Dead" | "Metropolis Reformer" if block=>life[0]+=99,
                            "Balduvian Berserker" | "Dreadhorde Butcher" | "Fireblade Charger" |
                            "Juri, Master of the Revue" | "Mortis Dogs" if !survived=>life[0]-=power,
                            "Heartfire Hero" if !survived=>life[1]-=power,
                            "Bottle Golems" | "Willow Geist" if !survived=>life[0]+=power,
                            "Flayer of the Hatebound" if block=>life[0]-=5,
                            "Rackling" if survived=>life[1]-=3,
                            "Paladin of Atonement" | "Skyfisher Spider" if !survived=>life[0]+=1,
                            "Wolverine Riders" if survived=>life[0]+=1,
                            "Ikra Shidiqi, the Usurper" if !block=>life[0]+=toughness,
                            "Faerie Bladecrafter" if !survived=>{life[0]+=power;life[1]-=power;},
                            "Flayed Nim" if block=>life[1]-=power,
                            "Emberwilde Caliph"=>life[0]-=power,
                            "Exalted Angel" | "Mourning Thrull" | "Sunhome Enforcer" | "Doubtless One"=>life[0]+=power,
                            "Alert Heedbonder" if survived=>life[0]+=1,
                            "Ancestor Dragon"|"Linden, the Steadfast Queen"=>life[0]+=1,
                            "Aven Riftwatcher" if !survived=>life[0]+=2,
                            "Kamber, the Plunderer" if block && killed=>life[0]+=1,
                            "Vein Ripper" if block=>{life[0]+=4;life[1]-=4;},
                            "Sporeweb Weaver" if block=>life[0]+=1,
                            "Cautious Survivor" if survived=>life[0]+=2,
                            "Essence Sliver"=>life[0]+=power,
                            "Flesh Reaver"=>life[0]-=power,
                            "Mindblade Render" if !block=>life[0]-=1,
                            "Burning-Eye Zubera" if block=>life[0]-=3,
                            "Gloom Sower" if block=>{life[0]+=2;life[1]-=2;},
                            "Pious Warrior" if block=>life[0]+=99,
                            "Grollub" if block=>life[1]+=99,
                            "Coalhauler Swine" if block=>{life[0]-=99;life[1]-=99;},
                            "Filthy Cur"|"Jackal Pup"|"Shinka Gatekeeper"|"Spitemare" if block=>life[0]-=99,
                            "Mogg Maniac" if block=>life[1]-=99,
                            "Leeching Sliver"=>life[1]-=1,
                            "Hellfire Mongrel" if survived=>life[1]-=2,
                            "Lavaborn Muse" if survived=>life[1]-=3,
                            "Mr. Orfeo, the Boulder" if !block=>life[1]-=power,
                            "Murk Dwellers" if !block=>life[1]-=2,
                            "Dreadhound" if block=>life[1]-=2,
                            // The defending player controls a nonblack, nonland permanent at upkeep.
                            "Urborg Stalker" if survived=>life[1]-=1,
                            "Scrawling Crawler"|"Fate Unraveler" if survived=>life[1]-=1,
                            "Plague Spitter" if !survived=>{life[0]-=1;life[1]-=1;},
                            "Overlord of the Boilerbilges"=>life[0]-=4,
                            "Sanctum Seeker"=>{life[0]+=1;life[1]-=1;},
                            "Maestros Diabolist"=>life[1]-=1,
                            "Sinkhole Surveyor"=>life[0]-=1,
                            "Magma Phoenix" if !survived=>{life[0]-=3;life[1]-=3;},
                            "Aurelia, the Warleader" if !block=>life[1]-=power,
                            _=>{}
                        }
                        if card.name=="Dross Harvester" {
                            // Sees simultaneous deaths, but only pays at end step if still present.
                            if !survived {life[0]+=2;}else{life[0]-=4;}
                            if block && killed {life[0]+=2;}
                        }
                        if block && killed && card.name=="Spiteful Prankster"{life[1]-=1;}
                        if block && total>=lethal && card.name=="Deathgreeter" {life[0]+=1;}
                        combat207::adjust_life(card.name,block,survived,killed,power,&mut life);
                        if card.name=="Crossway Troublemakers" && block { assert_eq!(game.player(owner).hand.len(),1); }
                        if card.name=="Bellowing Mauler" && !block {
                            assert!(game.player(owner).graveyard.iter().any(|&i|game.obj(i).card.name==card.name));
                        }
                        if !block && matches!(card.name,"Szadek, Lord of Secrets"|"The Mindskinner") {
                            assert_eq!(game.player(opponent).graveyard.len(),power as usize);
                            if card.name=="Szadek, Lord of Secrets" {
                                assert_eq!(game.card_view(attacker).power,Some(10));
                            }
                        }
                        let dealt = if matches!(card.name,"Loafing Giant"|"Szadek, Lord of Secrets"|"The Mindskinner") {0} else if !block {
                            total
                        } else if has("K:Trample") || card.name=="Kevin, Questing Dragon" || grants("Trample") || matches!(card.name,"Goreclaw, Terror of Qal Sisma"|"Atmospheric Greenhouse"|"Blossoming Bogbeast"|"Nyx Herald"|"Renegade Freighter"|"Dwarven Berserker"|"Pathbreaker Ibex"|"Master Symmetrist"|"Mirkwood Channeler"|"Perrie, the Pulverizer"|"Fangren Pathcutter") {
                            (total - lethal).max(0)
                        } else {
                            0
                        };
                        let life_loss = if has("K:Infect") { 0 } else { dealt + i32::from(dealt>0 && card.name=="Searing Soloist") };
                        // Both creatures may die in the same damage step. The source
                        // still sees the other creature leave the battlefield.
                        if block && total >= lethal {
                            if let Some(chain) = card.chain.filter(|c| {
                                matches!(c.event, "dies_other" | "dies_any" | "dies_enemy")
                            }) {
                                for &(op, x, y) in chain.ops {
                                    match op {
                                        "GainLife" => {
                                            life[0] += x;
                                            life[1] += y;
                                        }
                                        "DealDamage" | "LoseLife" => {
                                            life[0] -= x;
                                            life[1] -= y;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        match card.name {
                            "Archfiend of Despair" | "Absorbing Man and Titania" if !block => life[1]-=life_loss,
                            "Radioactive Man"|"Unstoppable Slasher"|"Virtus the Veiled" if !block => life[1]-=(defending_life-life_loss+1)/2,
                            _ => {}
                        }
                        assert_eq!(
                            game.player(opponent).life,
                            defending_life - life_loss + life[1] - 2*i32::from(card.name=="Hero of Bladehold") - card.script.lines().find_map(|l|l.strip_prefix("K:Mobilize:")).map_or(0,|n|if n=="X" && card.name=="Avenger of the Fallen" {0} else {n.parse::<i32>().unwrap()}),
                            "{} block={block} total={total} dealt={dealt} life={life:?} entry={entry} power={power} defending={defending_life}",
                            card.name
                        );
                        if card.name=="Tivash, Gloom Summoner" && !block {
                            assert!(game.battlefield.iter().any(|&id|game.obj(id).token && game.obj(id).controller==owner &&
                                game.characteristics(id).types.has_subtype("Demon") && game.card_view(id).power==Some(power)));
                            life[0]-=power;
                        }
                        if card.name=="Jeskai Shrinekeeper" && !block {life[0]+=1;}
                        if matches!(card.name,"Samite Herbalist"|"Chrome Companion"){life[0]+=1;}
                        if !survived && card.name=="Curious Farm Animals"{life[0]+=3;}
                        if !survived && card.name=="Phyrexian War Beast"{life[0]-=1;}
                        let gained = if card.name=="Selenia, the Cursed Heart" {2*power} else if matches!(card.name,"Bruse Tarl, Boorish Herder"|"One, Borg Evolved"){if block{power}else{2*power}}
                        else if matches!(card.name,"Fell Gravship"|"Battlegrace Angel"|"Victory's Herald"){power} else if !rosa && card.name!="Necromancer's Familiar" && (!has("K:Lifelink") || card.name=="Alms Beast") && !card.chain.is_some_and(|c|c.target=="DrainDamage") {
                            0
                        } else if double && (!block || !killed || has("K:Trample")) {
                            2 * power
                        } else {
                            power
                        };
                        assert_eq!(
                            game.player(owner).life,
                            attacking_life + gained + life[0] - i32::from(card.name=="Zhentarim Bandit") + 2*i32::from(card.name=="Kitchen Finks" && !survived),
                            "{}",
                            card.name
                        );
                        finished = true;
                        break;
                    }
                    Decision::PickTargets{player,options,min:1,max:1,..} if matches!(card.name,"Ballista Charger"|"Spiteful Prankster") => {
                        let target=Target::Player(opponent);
                        assert!(options.contains(&target));
                        if card.name=="Ballista Charger"{life[1]-=1;}
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::PickTargets{player,options,min:1,max:1,..}
                        if card.chain.is_some_and(|c|c.event=="zone_batch") => {
                        let target=match card.chain.unwrap().target {
                            "attack/any"=>{life[1]-=1;Target::Player(opponent)},
                            "deathOther/seats"=>{life[1]-=2;Target::Player(opponent)},
                            "attack/all"|"attack/enemy"=>Target::Object(ground),
                            other=>panic!("unexpected combat trigger {other}")
                        };
                        assert!(options.contains(&target));
                        game.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
                    }
                    Decision::PickTargets { player, options, min: 1, max: 1, .. }
                        if card.chain.is_some_and(|c| c.event == "target_death"
                            && (matches!(c.target, "Any" | "Player") || c.ops.iter().any(|op| op.0=="GainLife"))) => {
                        assert!(block && player == owner && !game.battlefield.contains(&attacker));
                        let target = if card.chain.unwrap().target=="Creature.OppCtrl" {
                            Target::Object(ground)
                        } else { Target::Player(opponent) };
                        assert!(options.contains(&target), "{}", card.name);
                        for &(op, x, _) in card.chain.unwrap().ops {
                            if matches!(op, "TargetLoseLife" | "DealDamage") { life[1] -= x; }
                            if op == "GainLife" { life[0] += x; }
                        }
                        game.submit(player, Action::PickTargets { targets: vec![target] }).unwrap();
                    }
                    // Test both normal damage paths after declining provoke.
                    // events99 checks the forced block when accepted.
                    Decision::PickOptions { player, purpose:mtg_engine::decision::Purpose::Optional,.. }
                        if card.name=="Hunter Sliver" || card.chain.is_some_and(|c|c.target=="Provoke") => {
                        game.submit(player,Action::PickOptions{picks:vec![1]}).unwrap();
                    }
                    _ => {
                        let (player, action) = scenario::default_answer(&game).unwrap_or_else(||panic!("{} {:?}",card.name,game.pending()));
                        let events=game.submit(player, action).unwrap();
                        for e in events {
                            if let mtg_engine::Event::DiceRolled{player,sides:6,result}=e {
                                if matches!(card.name, "Goblin Bowling Team" | "Sly Spy") {
                                    assert_eq!(player,owner);
                                    assert!((1..=6).contains(&result) && !rolled);
                                    rolled = true;
                                    if card.name=="Sly Spy" {life[1]-=result;} else {power+=result;}
                                }
                                if card.name=="Velukan Dragon" {
                                    assert_eq!(player,owner);
                                    assert!((1..=6).contains(&result));
                                    assert!(!rolled);
                                    rolled=true;
                                    power+=result-1;
                                }
                            }
                        }
                    }
                }
            }
            assert!(finished, "{} {:?} {:?}", card.name,game.step,game.pending());
        }
    }
    assert!(tested > 0);
    println!("Checked {tested} creature scripts in combat");
}

#[test]
fn graveyard_abilities() {
    use mtg_engine::{card::CounterKind, Game, Step};
    fn advance(g: &mut Game, stop: impl Fn(&Game) -> bool) {
        for _ in 0..80 {
            if stop(g) { return; }
            let (seat, action) = scenario::default_answer(g).unwrap();
            g.submit(seat, action).unwrap();
        }
        panic!("stalled at {:?}", g.pending());
    }
    let mut db = catalog_db(&["Name:Protected Bear\nManaCost:G\nTypes:Creature Bear\nPT:1/1\nK:Hexproof"]);
    let (a,b)=(PlayerId(0),PlayerId(1));
    let mut tested=0;
    for p in CARDS {
        let Some(key) = p.script.lines().find(|l| l.starts_with("K:Scavenge:") || l.starts_with("K:Unearth:")) else {continue};
        let counters = key.starts_with("K:Scavenge:");
        let price = key.rsplit(':').next().unwrap();
        let mut field=if p.name=="Dodgy Jalopy"{vec!["Runeclaw Bear"]}else{vec!["Memnite"]};
        for s in price.split_whitespace().filter(|s|*s!="PayEnergy<8>") {
            let land=match s { "W"=>"Plains","U"=>"Island","B"=>"Swamp","R"=>"Mountain",_=>"Forest" };
            field.extend(vec![land; s.parse().unwrap_or(1)]);
        }
        // The Research Desk is not a creature. Unearth must exile it on a nonland bounce too.
        let (responses,defenders) = if matches!(p.name,"Mishra's Research Desk"|"Mask of the Jadecrafter") {
            (["Into the Roil";2],vec!["Grizzly Bears","Protected Bear","Island","Island"])
        } else {
            (["Unsummon";2],vec!["Grizzly Bears","Protected Bear","Island"])
        };
        let spec = serde_json::from_value(json!({"name":p.name,"players":[
            {"graveyard":if p.name=="Boneyard Mycodrax"{vec![p.name,"Runeclaw Bear"]}else{vec![p.name]},"battlefield":field,"library":["Forest","Island","Forest","Island"]},
            {"hand":responses,"battlefield":defenders,"library":["Forest"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g=scenario::build(&mut db,&spec).unwrap();
        let src=g.player(a).graveyard[0];
        let ally=g.battlefield[0];
        let enemy=g.battlefield[field.len()];
        let actions=|g:&Game| g.legal_actions_of_card(a,src).into_iter()
            .filter(|x| matches!(x,Action::Activate{source,..} if *source==src)).collect::<Vec<_>>();
        if price=="PayEnergy<8>" {
            let energy=CounterKind::Named("ENERGY".into());
            g.players[0].counters.insert(energy.clone(),7);
            assert!(actions(&g).is_empty());
            g.players[0].counters.insert(energy,8);
        }
        let options=actions(&g);
        assert_eq!(options.len(),if counters {2} else {1},"{} {:?}",p.name,options);
        let aimed=|x:&Action,id| matches!(x,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(id)]]);
        if counters { assert!(options.iter().any(|x|aimed(x,enemy))); }
        let act=options.iter().find(|x|!counters || aimed(x,ally)).unwrap();
        let mut combat=g.clone();
        advance(&mut combat,|s|s.step!=Step::Main1);
        assert!(combat.check_action(a,act).is_err());
        let mut wrong=g.clone();
        wrong.submit(a,Action::Pass).unwrap();
        assert!(wrong.check_action(b,act).is_err());
        if field.len()>1 {
            let mut poor=g.clone();
            let id=poor.battlefield[1];
            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped=true;
            assert!(poor.check_action(a,act).is_err(),"{}",p.name);
        }
        g.submit(a,act.clone()).unwrap();
        assert_eq!(g.stack.len(),1);
        assert_eq!(g.player(a).graveyard.len(),usize::from(!counters || p.name=="Boneyard Mycodrax"));
        assert_eq!(g.player(a).exile.len(),usize::from(counters));
        assert!(g.battlefield[1..field.len()].iter().all(|&id|g.obj(id).tapped));
        // Lokhust forces a creature sacrifice on each side as it enters.
        let sacrifices=usize::from(p.name=="Lokhust Heavy Destroyer");
        let check_graves=|g:&Game| {
            assert_eq!(g.player(a).graveyard.len(),sacrifices+usize::from(p.name=="Boneyard Mycodrax"),"{}",p.name);
            if sacrifices==1 {
                assert_eq!(g.obj(g.player(a).graveyard[0]).card.name,"Memnite");
                assert_eq!(g.player(b).graveyard.iter().filter(|&&c|matches!(g.obj(c).card.name.as_str(),"Grizzly Bears"|"Protected Bear")).count(),1);
            }
        };
        let bounce=|g:&mut Game,id| {
            advance(g,|s|matches!(s.pending(),Decision::Priority{player} if player==b));
            let spell=g.legal_actions_of_card(b,g.player(b).hand[0]).into_iter().find(|x|
                matches!(x,Action::Cast{choices,..} if choices.targets==vec![vec![Target::Object(id)]])).unwrap();
            g.submit(b,spell).unwrap();
            advance(g,|s|s.stack.is_empty());
            assert_eq!(g.player(a).exile.len(),1);
            assert_eq!(g.obj(g.player(a).exile[0]).card.name,p.name);
            assert_eq!(g.player(a).hand.len(),if p.name=="Phyrexian Dragon Engine" {
                // Unearth returned the Engine from the graveyard. We accepted
                // discarding an empty hand, then drew the top three cards.
                assert_eq!(g.player(a).library.len(),1);
                assert_eq!(g.player(a).hand.iter().map(|&c|g.obj(c).card.name.as_str()).collect::<Vec<_>>(),
                           ["Forest","Island","Forest"]);
                3
            } else if p.name=="Kederekt Leviathan"{1}else if p.name=="Triarch Praetorian"{assert_eq!(g.player(a).life,18);2}else{usize::from(counters || matches!(p.name,"First-Sphere Gargantua"|"Scrapwork Rager"))},"{}",p.name);
            check_graves(g);
        };
        if counters { bounce(&mut g.clone(),ally); }
        advance(&mut g,|s|s.stack.is_empty());
        if counters {
            // Dodgy Jalopy sees the greatest mana value among our creatures.
            let power=if p.name=="Dodgy Jalopy"{2}else if p.name=="Boneyard Mycodrax"{1}else{p.script.split("PT:").nth(1).unwrap().split('/').next().unwrap().parse::<i32>().unwrap()};
            assert_eq!(g.obj(ally).counters[&CounterKind::P1P1],power);
            assert_eq!(g.card_view(ally).power,Some(if p.name=="Dodgy Jalopy"{2+power}else{1+power}));
            assert_eq!(g.card_view(enemy).power,Some(2));
        } else {
            let id=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==p.name).unwrap();
            assert!(!g.summoning_sick_for_abilities(id));
            bounce(&mut g.clone(),id);
            advance(&mut g,|s|s.step==Step::End);
            if matches!(p.name,"Hellspark Elemental"|"Hell's Thunder"){
                assert!(g.trigger_order_candidates(a).len()==2 || g.stack.len()==2);
            } else {assert_eq!(g.stack.len(),1);}
            advance(&mut g,|s|s.stack.is_empty() && matches!(s.pending(),Decision::Priority{..}));
            assert_eq!(g.player(a).exile.len(),1,"{}",p.name);
            assert_eq!(g.obj(g.player(a).exile[0]).card.name,p.name);
            check_graves(&g);
        }
        support::record(p.name);
        tested+=1;
    }
    assert!(tested>0);
}

#[test]
fn combat_keyword_triggers() {
    use mtg_engine::{card::CounterKind, Game, Step};
    fn advance(g: &mut Game, stop: impl Fn(&Game) -> bool) {
        for _ in 0..90 {
            if stop(g) { return; }
            let (seat, action) = scenario::default_answer(g).unwrap();
            g.submit(seat, action).unwrap();
        }
        panic!("stalled at {:?}", g.pending());
    }
    let mut db = catalog_db(&[
        "Name:Trigger Giant\nManaCost:1\nTypes:Creature Giant\nPT:4/8",
        "Name:Trigger Wall\nManaCost:1\nTypes:Creature Wall\nPT:0/9\nK:Flying",
        "Name:Heavy Wall\nManaCost:1\nTypes:Creature Wall\nPT:3/9\nK:Flying",
    ]);
    let (a, b) = (PlayerId(0), PlayerId(1));
    let mut tested = 0;
    for p in CARDS {
        let has = |key| p.script.lines().any(|s| s == key);
        let cry = has("K:Battle cry");
        let train = has("K:Training");
        let dethrone = has("K:Dethrone");
        let melee = has("K:Melee");
        let afflict = p.script.lines().find_map(|s| s.strip_prefix("K:Afflict:"))
            .map_or(0, |s| s.parse::<i32>().unwrap());
        if !(cry || train || dethrone || melee || afflict > 0) { continue; }
        // Alone at parity, attacking with an equal while behind, and with
        // two bigger allies while ahead. Only one trigger per source.
        for (life, friends) in [(20, 0), (21, 1), (19, 2)] {
            let equal = if p.script.contains("PT:1/") { "Memnite" } else { "Grizzly Bears" };
            let spec = serde_json::from_value(json!({
                "name":p.name,"players":[
                    {"battlefield":[p.name,equal,"Trigger Giant","Trigger Giant"],"library":["Forest","Forest"]},
                    {"life":life,"battlefield":if p.name=="Park Heights Maverick"{["Heavy Wall";2]}else if p.name=="Hero of Oxid Ridge"{["Trigger Wall","Heavy Wall"]}else{["Trigger Wall";2]},"library":["Island","Island"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &spec).unwrap();
            let field = g.battlefield.clone();
            let source = field[0];
            let pt = |g:&Game, id| (g.card_view(id).power.unwrap(), g.card_view(id).toughness.unwrap());
            let (power, toughness) = pt(&g, source);
            if train { assert_eq!(power, pt(&g, field[1]).0); }
            let others = match friends { 0 => &field[1..1], 1 => &field[1..2], _ => &field[2..4] };
            let attackers = std::iter::once(source).chain(others.iter().copied())
                .map(|id| (id, Target::Player(b))).collect();
            if p.name=="Fang of the Pack" {
                advance(&mut g, |g| matches!(g.pending(), Decision::PickTargets { .. }));
                g.submit(a,Action::PickTargets{targets:vec![Target::Object(field[1])]}).unwrap();
            }
            advance(&mut g, |g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            g.submit(a, Action::DeclareAttackers { attackers }).unwrap();
            let counter = i32::from(train && friends == 2 || dethrone && life >= 20);
            let doubled = p.name=="Wulfgar of Icewind Dale";
            let bonus = counter + i32::from(melee)+i32::from(doubled);
            let paired=matches!(p.name,"Hero of Oxid Ridge"|"Gryffwing Cavalry"|"Hero of Bladehold"|"Rhox Veteran"|"Primaris Chaplain");
            let shared=usize::from((p.name=="Fang of the Pack" && friends==1)||matches!(p.name,"Adriana, Captain of the Guard"|"Titania, Proud Pummeler"));
            let marchesa=p.name=="Marchesa, the Black Rose" && life>=20;
            let scourge=p.name=="Scourge of the Throne" && life>=20;
            if doubled || paired || shared>0 || marchesa || scourge || p.name=="Custodi Soulcaller" {advance(&mut g,|s|matches!(s.pending(),Decision::Priority{..}));}
            assert_eq!(g.stack.len(), usize::from(cry || bonus > 0)+usize::from(doubled)+usize::from(paired)+usize::from(scourge)+(shared+usize::from(marchesa))*others.len(), "{} {life}", p.name);
            let prior = field[1..4].iter().map(|&id| pt(&g,id)).collect::<Vec<_>>();
            advance(&mut g, |g| matches!(g.pending(), Decision::DeclareBlockers{..}));
            assert_eq!(pt(&g,source), (power+bonus,toughness+bonus), "{}", p.name);
            if p.name=="Hero of Oxid Ridge" {
                // Keep one legal blocker so the native declare-blockers decision is reachable.
                assert!(g.cant_block(field[4]));
                assert!(!g.cant_block(field[5]) && g.can_block(field[5],source));
            }
            for (&id, &(x,y)) in field[1..4].iter().zip(&prior) {
                let melee_bonus=i32::from(shared>0 && others.contains(&id));
                let permanent=i32::from(marchesa && others.contains(&id));
                assert_eq!(pt(&g,id), (x+i32::from(cry && others.contains(&id))+melee_bonus+permanent, y+melee_bonus+permanent));
            }
            let blocks = if afflict > 0 {
                field[4..].iter().take(friends).map(|&id| (id,source)).collect()
            } else { vec![] };
            g.submit(b, Action::DeclareBlockers { blocks }).unwrap();
            let lose = afflict > 0 && friends > 0;
            let unblocked=!lose && matches!(p.name,"Wildfire Eternal"|"Eternal of Harsh Truths");
            assert_eq!(g.stack.len(), usize::from(lose||unblocked), "{}", p.name);
            if lose {
                assert_eq!(g.player(b).life, life);
                advance(&mut g, |g| g.stack.is_empty());
                assert_eq!(g.player(b).life, life-afflict, "{}", p.name);
            }
            advance(&mut g, |g| g.active == b && g.step == Step::Main1);
            assert_eq!(pt(&g,source), (power+counter, toughness+counter), "{}", p.name);
            assert_eq!(g.obj(source).counters.get(&CounterKind::P1P1).copied().unwrap_or(0), counter);
            for (&id, &before) in field[1..4].iter().zip(&prior) {
                let permanent=i32::from(marchesa && others.contains(&id));
                assert_eq!(pt(&g,id), (before.0+permanent,before.1+permanent));
            }
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested > 0);
}

#[test]
fn mandatory_block_declarations() {
    let mut db=catalog_db(&[
        "Name:Flight A\nManaCost:0\nTypes:Creature Bird\nPT:0/12\nK:Flying",
        "Name:Flight B\nManaCost:0\nTypes:Creature Bird\nPT:0/12\nK:Flying",
        "Name:Grounded\nManaCost:0\nTypes:Creature Wall\nPT:0/12",
        "Name:Shade\nManaCost:0\nTypes:Creature Shade\nPT:0/12\nK:Shadow",
    ]);
    let a=PlayerId(0);
    let b=PlayerId(1);
    let mut tested=0;
    for p in CARDS {
        let all=eclipse::front(p).contains("K:All creatures able to block CARDNAME do so.");
        let flying=eclipse::front(p).contains("K:MustBeBlockedByAll:Creature.withFlying");
        if !all && !flying && !eclipse::front(p).contains("K:CARDNAME must be blocked if able.") {continue;}
        let spec=serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":[p.name,"Memnite"],"library":["Forest"]},
            {"battlefield":["Flight A","Flight B","Grounded","Shade"],"library":["Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g=scenario::build(&mut db,&spec).unwrap();
        let id=|name:&str| *g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
        let (source,mate,x,y,z,shade)=(id(p.name),id("Memnite"),id("Flight A"),id("Flight B"),id("Grounded"),id("Shade"));
        for _ in 0..40 {
            match g.pending(){
                Decision::DeclareAttackers{..}=>{
                    let attackers=vec![(mate,Target::Player(b)),(source,Target::Player(b))];
                    g.submit(a,Action::DeclareAttackers{attackers}).unwrap();
                }
                Decision::DeclareBlockers{..}=>break,
                _=>{let (who,act)=scenario::default_answer(&g).unwrap();g.submit(who,act).unwrap();}
            }
        }
        let Decision::DeclareBlockers{candidates,attackers,..}=g.pending() else {panic!("{}",p.name)};
        assert!(!g.can_block(shade,source));
        assert_eq!(g.required_blocks(&candidates,&attackers).len(),if all {3} else if flying || p.chain.is_some_and(|c|c.target=="NamedPartner") {2} else {1});
        let legal=|blocks|g.clone().submit(b,Action::DeclareBlockers{blocks}).is_ok();
        assert!(!legal(vec![]),"{}",p.name);
        assert!(!legal(vec![(x,source),(y,source),(z,source),(shade,source)]));
        assert_eq!(legal(vec![(x,source)]),!all && !flying && !p.chain.is_some_and(|c|c.target=="NamedPartner"),"{}",p.name);
        if p.name=="The Foretold Soldier" {
            assert!(legal(vec![(y,source),(z,mate)]));
            assert!(!legal(vec![(x,source),(y,source)]));
            assert!(!legal(vec![(x,source),(y,source),(z,source)]));
            support::record(p.name);tested+=1;continue;
        }
        assert_eq!(legal(vec![(x,source),(y,source),(z,mate)]),!all,"{}",p.name);
        assert_eq!(legal(vec![(x,source),(y,mate),(z,source)]),!all && !flying,"{}",p.name);
        assert!(legal(vec![(x,source),(y,source),(z,source)]));
        support::record(p.name);
        tested+=1;
    }
    assert!(tested>0);
}
