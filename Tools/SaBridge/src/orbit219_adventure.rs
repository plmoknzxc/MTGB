//! Alternate spell, its resolution and permission to play the same card from exile.
use super::*;

pub(crate) fn check(_: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let name = row["name"].as_str().unwrap();
    for four in [false, true] {
        run(db, name, four, row["omen"] == true);
    }
}

fn run(db: &mut mtg_engine::CardDb, n: &str, four: bool, omen: bool) {
    let mut field = [F, I, W, R, S].repeat(4);
    field.extend([BEAR, "Benalish Knight", "Bonesplitter"]);
    let mut library = [F, DRAKE, SH, MEM, F].repeat(4);
    match n {
        "Kellan, Daring Traveler" => library=vec![BEAR;20],
        "Beluna Grandsquall" => library = vec![n; 20],
        "Kellan, the Fae-Blooded" => library = vec!["Bonesplitter"; 20],
        "The Arkenstone" => library = vec!["Isamaru, Hound of Konda"; 20],
        "Thranduil, Sindarin Liege" => library = vec![F; 20],
        "Twice Upon a Time" => {
            field.extend(["The First Doctor", "The Third Doctor"]);
            library = vec!["The Tenth Doctor"; 20];
        }
        _ => {}
    }
    let mut spec = json!({"name":"Adventure","start":{"turn":5,"active":0,"phase":"main1"},
      "players":[{"life":40,"library":library,"battlefield":field,"hand":[n,F,I],"graveyard":[MEM,SH]},
                 {"life":40,"library":library,"battlefield":[BAL,DRAKE,MEM,R],"hand":[S,I]}]});
    if four {
        for _ in 0..2 {
            spec["players"]
                .as_array_mut()
                .unwrap()
                .push(json!({"life":40,"library":library}));
        }
    }
    let mut t = Test {
        g: scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
        events: vec![],
        aim: P(B),
        prefer: "",
        all: false,
        yes: true,
        count: None,
    };
    if four {
        t.g.set_commander_rules(mtg_engine::seat::CommanderRules::COMMANDER);
    }
    let src = t.g.player(A).hand[0];
    let bear = t.find(A, BEAR);
    let big = t.find(B, BAL);
    let fly = t.find(B, DRAKE);
    let mem = t.find(B, MEM);
    let knight = t.find(A, "Benalish Knight");
    let artifact = t.find(A, "Bonesplitter");
    let gy = |name: &str| {
        *t.g.player(A)
            .graveyard
            .iter()
            .find(|&&i| t.name(i) == name)
            .unwrap()
    };
    let body = gy(MEM);
    let shock = gy(SH);
    let mut preferred = O(bear);
    match n {
        "Twice Upon a Time" => t.prefer = "The Tenth Doctor",
        "Stormkeld Curator" => {
            t.g.set_card_library(practice::test_library());
        }
        "Fae of Wishes" => {
            t.add(db, A, SH, Zone::Sideboard);
            t.add(db, A, MEM, Zone::Sideboard);
        }
        "Virtue of Knowledge" | "Emerald Dragon" => {
            let rock = t.add(db, A, if n == "Virtue of Knowledge" { "Jayemdae Tome" } else { "Mind Stone" }, Battlefield);
            let ability = t
                .legal(rock)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            t.submit(ability);
        }
        "Hezrou" | "Horned Loch-Whale" => {
            t.enemy(big);
            if n == "Hezrou" {
                t.block(bear, big);
            }
            preferred = O(big);
        }
        "Stonehide Ancient" => preferred = P(B),
        "Twinmaw Stormbrood" => preferred = O(big),
        "Animating Faerie" => preferred = O(artifact),
        "Aquatic Alchemist" => preferred = O(shock),
        "Ghost Lantern"
        | "Order of Midnight"
        | "Fell Horseman"
        | "Virtue of Strength"
        | "Tlincalli Hunter"
        | "Woodland Acolyte"
        | "Crystal Dragon"
        | "Ishgard, the Holy See" => preferred = O(body),
        "Embereth Shieldbreaker" | "Guardian Naga" | "Stormkeld Vanguard" => preferred = O(mem),
        "Beluna's Gatekeeper"
        | "Brazen Borrower"
        | "Scalding Viper"
        | "Sword Coast Serpent"
        | "Ettercap"
        | "Gingerbread Hunter"
        | "Virtue of Persistence"
        | "Accident-Prone Apprentice" => preferred = O(fly),
        "Giant Killer"
        | "Smaug, the Great Calamity"
        | "Murderous Rider"
        | "Porcine Portent"
        | "Queen of Ice"
        | "Bellowing Bruiser"
        | "Obyra's Attendants"
        | "Vantress Transmuter" => preferred = O(big),
        "Threadbind Clique" => {
            std::sync::Arc::make_mut(&mut t.g.objects[big.0 as usize]).tapped = true;
            preferred = O(big);
        }
        "Silverflame Squire" | "Dread Linnorm" => {
            std::sync::Arc::make_mut(&mut t.g.objects[bear.0 as usize]).tapped = true
        }
        "Cruel Somnophage"
        | "Merfolk Secretkeeper"
        | "Reaper of Night"
        | "Jidoor, Aristocratic Capital"
        | "Decadent Dragon"
        | "Bonecrusher Giant"
        | "Virtue of Courage"
        | "Frolicking Familiar"
        | "Heartflame Duelist"
        | "Amethyst Dragon" => preferred = P(B),
        "Hypnotic Sprite" | "Sapphire Dragon" | "Spellscorn Coven" | "Runescale Stormbrood" => {
            let burn = t.add(db, B, SH, Hand);
            t.submit(Action::Pass);
            t.submit(Action::cast(burn, vec![P(A)]));
            if t.g.pending().player() == Some(B) {
                t.submit(Action::Pass);
            }
        }
        _ => {}
    }
    // In a four-seat response window every intervening seat must pass.
    // Likewise the attacking player has priority after attackers/blockers.
    for _ in 0..3 {
        if !matches!(t.g.pending(), Decision::Priority {player} if player != A) { break; }
        t.submit(Action::Pass);
    }
    assert!(matches!(t.g.pending(), Decision::Priority {player} if player == A), "{n}");
    let actions = t.legal(src);
    // The hand is deduplicated by object id. Verify both costs remain
    // reachable via that same button, including lands and response windows.
    let menu = practice::menu(&t.g, &Selection::default(), false).unwrap();
    let button = menu.choices.iter().find(|c| c.key == format!("card:{}", src.0 + 1))
        .unwrap_or_else(|| panic!("{n}: missing hand action"));
    let Answer::CastPath(path) = &button.answer else { panic!("{n}: missing face selection") };
    let faces = practice::menu(&t.g, &path.clone().selection(), false).unwrap();
    for side in [false, true] {
        let allowed = actions.iter().any(|a| match a {
            Action::PlayLand { .. } => !side,
            Action::Cast { choices, .. } => choices.face.is_some() == side,
            _ => false,
        });
        let opt = faces.choices.iter().find(|c| c.key == format!("choice:{}", usize::from(side)));
        assert_eq!(opt.is_some(), allowed, "{n}: wrong face permissions");
        let Some(opt) = opt else { continue };
        assert!(opt.label.chars().any(|c| ('一'..='龥').contains(&c)));
        match &opt.answer {
            Answer::CastPath(p) => {
                assert_eq!(p.side_spell, Some(side));
                let next = practice::menu(&t.g, &p.clone().selection(), false).unwrap();
                assert!(next.choices.iter().any(|c| c.key != "cancel"));
            }
            Answer::Submit(Action::PlayLand { .. }) => assert!(!side),
            Answer::Submit(Action::Cast { choices, .. }) | Answer::Pay(Action::Cast { choices, .. }) =>
                assert_eq!(choices.face.is_some(), side),
            _ => panic!("{n}: unexpected face action"),
        }
    }
    if n == "Bonecrusher Giant" {
        // Losing the sole target before resolution must not grant a second cast.
        let mut fizzled = t.clone();
        let burn = fizzled.add(db, A, SH, Hand);
        let stomp = actions
            .iter()
            .find(|a| {
                matches!(a, Action::Cast {choices,..} if choices.face.is_some()
                && choices.targets.iter().flatten().copied().eq([O(fly)]))
            })
            .expect("Stomp targeting Wind Drake");
        fizzled.submit(stomp.clone());
        fizzled.spell(burn, O(fly));
        fizzled.check(fizzled.last(fly), Graveyard);
        fizzled.check(fizzled.last(src), Graveyard);
        assert!(!fizzled.can(fizzled.last(src)));
    }
    let mut action = actions
        .iter()
        .filter(|a| matches!(a,Action::Cast{choices,..}if choices.face.is_some()))
        .max_by_key(|a| {
            if let Action::Cast { choices, .. } = a {
                let ts: Vec<_> = choices.targets.iter().flatten().copied().collect();
                (
                    match n {
                        "Callous Sell-Sword" => ts == [O(bear), P(B)],
                        "Elusive Otter" => choices.x == 2,
                        "Illithid Harvester" => choices.x == 1,
                        _ => true,
                    },
                    ts.contains(&preferred),
                    if matches!(
                        n,
                        "Amethyst Dragon" | "Picnic Ruiner" | "Ondu Knotmaster" | "Elusive Otter"
                    ) {
                        ts.len() == 1
                    } else {
                        true
                    },
                    ts.contains(&P(B)) || ts.contains(&O(big)),
                    ts.contains(&O(knight)),
                    ts.len(),
                )
            } else {
                unreachable!()
            }
        })
        .unwrap_or_else(|| panic!("{n}: missing alternate cast"))
        .clone();
    if let Action::Cast { choices, .. } = &mut action {
        if matches!(
            n,
            "An Unexpected Party"
                | "James, Wandering Dad"
                | "Horn of Valhalla"
                | "Scavenger Regent"
                | "Stormkeld Curator"
        ) {
            choices.x = 2;
        }
    }
    if n == "Bilbo Baggins, Burglar" {
        t.submit(action);
        t.until(|g| {
            matches!(
                g.pending(),
                Decision::Arrange {
                    purpose: Purpose::Scry,
                    ..
                }
            )
        });
        let top: Vec<_> =
            t.g.player(A)
                .library
                .iter()
                .rev()
                .copied()
                .take(2)
                .collect();
        t.submit(Action::Arrange {
            piles: vec![vec![], top.clone()],
        });
        t.until(ready);
        assert!(top.iter().all(|x| t.g.player(A).library[..2].contains(x)));
    } else {
        t.run(action);
    }
    let ex = t.last(src);
    if omen {
        t.check(ex, Library);
        assert!(t.g.player(A).library.contains(&ex) && !t.can(ex));
        assert!(t
            .events
            .iter()
            .any(|event| matches!(event, Event::Shuffled { player: A, .. })));
        match n {
            "Bloomvine Regent" => {
                assert_eq!(t.count(&t.g.player(A).hand, F), 2);
                assert_eq!(t.count(&t.g.battlefield, F), 5);
                assert_eq!(t.lib(A), 19);
            }
            "Cunning Azurescale" | "Sagu Wildling" => {
                assert_eq!(t.hand(A), 3);
                assert_eq!(t.lib(A), 20);
            }
            "Dirgur Island Dragon" => {
                t.tap(bear, true);
                assert_eq!(t.hand(A), 3);
            }
            "Disruptive Stormbrood" => t.check(t.last(bear), Graveyard),
            "Feral Deathgorger" => {
                t.ctr(bear, 1);
                assert_eq!(t.hand(A), 3);
            }
            "Marang River Regent" => {
                assert_eq!(t.hand(A), 4);
                assert_eq!(t.lib(A), 18);
            }
            "Pearl Lake Warden" => {
                assert_eq!(t.count(&t.g.battlefield, F), 5);
                assert_eq!(t.lib(A), 20);
            }
            "Purging Stormbrood" => {
                t.pt(bear, 4, 4);
                t.has(bear, "Lifelink");
                t.has(bear, "Hexproof");
            }
            "Riling Dawnbreaker" => {
                t.token("Soldier", 2, 2);
            }
            "Runescale Stormbrood" => {
                t.life(40, 40);
                t.dead(B, SH);
            }
            "Scavenger Regent" => {
                t.pt(big, 2, 2);
                t.check(t.last(bear), Graveyard);
            }
            "Stonehide Ancient" => t.life(40, 38),
            "Stormshriek Feral" => {
                assert_eq!(t.hand(A), 3);
                assert_eq!(t.lib(A), 19);
            }
            "Twinmaw Stormbrood" => t.check(t.last(big), Graveyard),
            "Whirlwing Stormbrood" => t.ctr(bear, 3),
            _ => panic!("unhandled Omen {n}"),
        }
        // Omen shuffles into the library. Cast a separate copy, never the shuffled object.
        let copy = t.add(db,A,n,Hand);
        t.cast(copy);
        let permanent=t.last(copy);
        t.still(permanent);
        super::atlas_front::check(&mut t,db,n,permanent,four);
        super::atlas_activated::check(&mut t,db,n,permanent);
        return;
    }
    t.check(ex, Exile);
    assert!(t.g.player(A).exile.contains(&ex));
    match n {
        "Bilbo Baggins, Burglar" => assert_eq!(t.hand(A), 2),
        "Horned Loch-Whale" => t.check(t.last(big), Library),
        "Hezrou" => t.pt(bear, 1, 1),
        "Twice Upon a Time" => t.held(A, "The Tenth Doctor"),
        "Stormkeld Curator" => {
            let auras =
                t.g.player(A)
                    .hand
                    .iter()
                    .filter(|&&id| t.kind(id, "Aura"))
                    .count();
            assert_eq!((t.hand(A), auras), (4, 2));
        }
        "Fae of Wishes" => {
            t.held(A, SH);
            assert_eq!(t.g.player(A).sideboard.len(), 1);
        }
        "Emerald Dragon" => assert_eq!(t.lib(A), 20),
        "Virtue of Knowledge" => assert_eq!(t.lib(A), 18),
        "Accident-Prone Apprentice" => {
            t.pt(fly, 1, 1);
            assert!(t.kind(fly, "Frog") && !t.kw(fly, "Flying"));
        }
        "Albiorix, Goose Tyrant" => {
            assert_eq!(t.hand(A), 2);
            t.tokens("Food", 1);
        }
        "Altar of Bhaal" => {
            let id = t.token("Skeleton", 4, 1);
            t.tap(id, true);
            t.has(id, "Menace");
        }
        "Amethyst Dragon" => t.life(40, 36),
        "An Unexpected Party" => {
            t.tokens("Dwarf", 2);
        }
        "Animating Faerie" => {
            t.pt(artifact, 4, 4);
            t.ctr(artifact, 4);
        }
        "Aquatic Alchemist" => {
            t.check(t.last(shock), Library);
            assert_eq!(t.lib(A), 21);
        }
        "Ardenvale Tactician" | "Velvetwing Butterflies" => {
            t.tap(bear, true);
            t.tap(big, true);
        }
        "Beanstalk Giant" => {
            assert_eq!(t.lib(A), 19);
            assert_eq!(t.g.battlefield.len(), 28);
        }
        "Beanstalk Wurm" | "Beorn, Reluctant Host" | "Kellan, Inquisitive Prodigy" => {
            if n.starts_with("Kellan") {
                t.tokens("Clue", 1);
            }
            for _ in 0..2 {
                let land = t.g.player(A).hand[0];
                t.land(land);
                t.still(t.last(land));
            }
        }
        "Bellowing Bruiser" => {
            t.attack(bear);
            assert!(!t.blocks(bear, big));
            t.phase(A, Step::Main2);
        }
        "Beluna Grandsquall" => {
            assert_eq!(t.lib(A), 13);
            assert_eq!(t.hand(A), 9);
        }
        "Beluna's Gatekeeper" | "Brazen Borrower" | "Scalding Viper" | "Sword Coast Serpent" => {
            t.check(t.last(fly), Hand)
        }
        "Besotted Knight" | "Conceited Witch" | "Ferocious Werefox" => {
            t.pt(bear, 3, 3);
            assert!(t
                .all_tokens(A)
                .iter()
                .any(|&x| t.g.obj(x).attached_to == Some(bear)));
        }
        "Bilbo, Luckwearer" => {
            assert_eq!(t.g.obj(bear).controller, B);
            assert_eq!(t.g.obj(big).controller, A);
        }
        "Blessed Hippogriff" => t.has(bear, "Indestructible"),
        "Bofur, Reliable Guardian" => {
            t.has(bear, "Indestructible");
            t.has(bear, "Hexproof");
        }
        "Bonecrusher Giant" | "Virtue of Courage" => t.life(40, 38),
        "Bramble Familiar" => {
            assert_eq!(t.lib(A), 13);
            assert_eq!(t.g.battlefield.len(), 28);
        }
        "Brightcap Badger" => {
            for id in t.tokens("Saproling", 2) {
                t.pt(id, 1, 1);
            }
        }
        "Callous Sell-Sword" => {
            t.check(t.last(bear), Graveyard);
            t.life(40, 38);
        }
        "Cheeky House-Mouse" => t.pt(bear, 3, 3),
        "Colossal Badger" => {
            assert_eq!(t.lib(A), 16);
            t.ctr(bear, 2);
        }
        "Cruel Somnophage" | "Merfolk Secretkeeper" => assert_eq!(t.lib(B), 16),
        "Crystal Dragon"
        | "Ishgard, the Holy See"
        | "Ghost Lantern"
        | "Fell Horseman"
        | "Order of Midnight"
        | "Virtue of Strength" => t.check(t.last(body), Hand),
        "Curious Pair" | "Gumdrop Poisoner" | "Hollow Scavenger" => {
            t.tokens("Food", 1);
        }
        "Decadent Dragon" => {
            assert_eq!(t.lib(B), 18);
            assert_eq!(t.amount(B, Exile), 2);
        }
        "Devouring Sugarmaw" => {
            t.token("Human", 1, 1);
            t.tokens("Food", 1);
        }
        "Dread Linnorm" => {
            t.ctr(bear, 2);
            t.tap(bear, false);
            t.has(bear, "Hexproof");
        }
        "Elusive Otter" | "Ondu Knotmaster" | "Picnic Ruiner" => assert_eq!(
            t.va(bear) + t.va(knight),
            if n == "Picnic Ruiner" { 3 } else { 2 }
        ),
        "Embereth Shieldbreaker" | "Stormkeld Vanguard" => t.check(t.last(mem), Graveyard),
        "Ettercap" | "Gingerbread Hunter" => t.check(t.last(fly), Graveyard),
        "Faerie Guidemother" => {
            t.pt(bear, 4, 3);
            t.has(bear, "Flying");
        }
        "Fang Dragon" | "Glóin the Mighty" => {
            t.check(t.last(mem), Graveyard);
            assert_eq!(t.g.obj(big).damage, 1);
            assert_eq!(t.g.obj(bear).damage, 0);
        }
        "Flaxen Intruder" => {
            for id in t.tokens("Bear", 3) {
                t.pt(id, 2, 2);
            }
        }
        "Foulmire Knight" | "Mosswood Dreadknight" => {
            t.life(39, 40);
            assert_eq!(t.hand(A), 3);
        }
        "Frolicking Familiar" => t.life(40, 39),
        "Galvanic Giant" => {
            assert_eq!(t.lib(A), 16);
            assert_eq!(t.hand(A), 4);
        }
        "Gandalf, Goblins' Bane" | "Questing Druid" => {
            assert_eq!(t.lib(A), 18);
            assert_eq!(t.amount(A, Exile), 3);
        }
        "Garenbrig Carver" | "Intrepid Trufflesnout" | "Silverflame Squire" => {
            t.pt(bear, 4, 4);
            t.tap(bear, false);
        }
        "Garruk's Lost Wolf" => {
            assert_eq!(t.lib(A), 16);
            assert_eq!(t.hand(A), 3);
        }
        "Giant Killer" | "Threadbind Clique" | "Smaug, the Great Calamity" => {
            t.check(t.last(big), Graveyard)
        }
        "Glamdring, Foe-hammer" => {
            assert_eq!(t.lib(A), 14);
            t.held(A, SH);
        }
        "Gollum, Silent Slinker" => {
            t.ctr(bear, 1);
            t.life(40, 42);
        }
        "Grabby Giant" | "Young Red Dragon" => {
            t.tokens("Treasure", 1);
        }
        "Gray Slaad" => assert_eq!(t.lib(A), 16),
        "Great Ugly-Looking Goblin" => {
            t.token("Army", 2, 2);
        }
        "Guardian Naga" => t.check(t.last(mem), Exile),
        "Heartflame Duelist" => t.life(40, 37),
        "Hearth Elemental" => {
            assert_eq!(t.lib(A), 18);
            assert_eq!(t.amount(A, Graveyard), 4);
            assert_eq!(t.hand(A), 2);
        }
        "Hildibrand Manderville" => {
            t.token("Zombie", 2, 2);
        }
        "Horn of Valhalla" => {
            t.tokens("Soldier", 2);
        }
        "Hypnotic Sprite" | "Sapphire Dragon" => {
            t.life(40, 40);
            t.dead(B, SH);
        }
        "Illithid Harvester" => t.tap(bear, true),
        "Imodane's Recruiter" => {
            for id in t.tokens("Knight", 2) {
                t.pt(id, 2, 2);
                t.has(id, "Vigilance");
            }
        }
        "James, Wandering Dad" => {
            t.tokens("Clue", 2);
        }
        "Jidoor, Aristocratic Capital" => assert_eq!(t.lib(B), 10),
        "Karvanista, Loyal Lupari" => t.has(knight, "Indestructible"),
        "Kellan, Daring Traveler" => {
            t.tokens("Map", 2);
        }
        "Kellan, the Fae-Blooded" => t.held(A, "Bonesplitter"),
        "Lake-town Mariners" => {
            assert_ne!(t.last(bear), bear);
            assert_ne!(t.last(knight), knight);
            t.still(t.last(bear));
            t.still(t.last(knight));
        }
        "Lindblum, Industrial Regency" => {
            t.token("Wizard", 0, 1);
        }
        "Lonesome Unicorn" | "Virtue of Loyalty" => {
            let x = t.token("Knight", 2, 2);
            t.has(x, "Vigilance");
        }
        "Lovestruck Beast" => {
            t.token("Human", 1, 1);
        }
        "Merchant of the Vale" => {
            assert_eq!(t.lib(A), 19);
            assert_eq!(t.hand(A), 2);
        }
        "Midgar, City of Mako" | "My Precious" => {
            assert_eq!(t.lib(A), 18);
            assert_eq!(t.hand(A), 4);
            assert_eq!(t.amount(A, Graveyard), 3);
        }
        "Minecart Daredevil" => t.pt(bear, 4, 3),
        "Monster Manual" => {
            assert_eq!(t.lib(A), 15);
            assert_eq!(t.hand(A), 3);
        }
        "Moonshae Pixie" => t.has(bear, "Flying"),
        "Most Decrepit Old Bird" | "Picklock Prankster" => {
            assert_eq!(t.lib(A), 16);
            t.held(A, SH);
        }
        "Murderous Rider" => {
            t.check(t.last(big), Graveyard);
            t.life(38, 40);
        }
        "Oakhame Ranger" => {
            t.tokens("Human", 2);
        }
        "Obyra's Attendants" => t.pt(big, 0, 4),
        "Pegasus Guardian" => {
            assert_ne!(t.last(bear), bear);
            t.still(t.last(bear));
        }
        "Pollen-Shield Hare" => {
            t.pt(bear, 4, 4);
            t.has(bear, "Vigilance");
        }
        "Porcine Portent" => t.check(t.last(big), Exile),
        "Promise of Aclazotz" => {
            t.token("Demon", 4, 3);
            assert_eq!(t.amount(A, Graveyard), 3);
        }
        "Queen of Ice" => t.tap(big, true),
        "Ratcatcher Trainee" => {
            t.tokens("Rat", 2);
        }
        "Realm-Cloaked Giant" => {
            for id in [big, fly, bear, knight, mem] {
                t.check(t.last(id), Graveyard);
            }
        }
        "Reaper of Night" => assert_eq!(t.hand(B), 0),
        "Rimrock Knight" => t.pt(bear, 4, 2),
        "Rosethorn Acolyte" => assert_eq!(t.g.player(A).pool.total(), 1),
        "Sea Hag" => t.pt(bear, 3, 2),
        "Shepherd of the Flock" => t.check(t.last(bear), Hand),
        "Shrouded Shepherd" => {
            t.pt(big, 3, 3);
            t.check(t.last(mem), Graveyard);
        }
        "Smitten Swordmaster" => {
            t.life(41, 39);
            if four {
                assert_eq!(t.hp(PlayerId(2)), 39);
                assert_eq!(t.hp(PlayerId(3)), 39);
            }
        }
        "Spellscorn Coven" => {
            t.life(40, 40);
            t.held(B, SH);
        }
        "Steady Tortoise" => {
            let x = t.token("Rabbit", 1, 1);
            t.has(x, "Haste");
        }
        "Tempest Hart" => {
            assert_eq!(t.lib(A), 18);
            assert_eq!(t.hand(A), 2);
        }
        "The Arkenstone" => t.held(A, "Isamaru, Hound of Konda"),
        "Thranduil, Sindarin Liege" => {
            assert_eq!(t.lib(A), 16);
            assert_eq!(t.hand(A), 4);
        }
        "Tlincalli Hunter" => {
            t.check(t.last(body), Exile);
            assert!(t.can(t.last(body)));
        }
        "Topaz Dragon" => {
            t.has(bear, "Deathtouch");
            t.has(knight, "Deathtouch");
        }
        "Tuinvale Treefolk" => t.ctr(bear, 2),
        "Twining Twins" => t.check(t.last(bear), Exile),
        "Two-Handed Axe" | "Two-Headed Hunter" => t.has(bear, "DoubleStrike"),
        "Vantress Transmuter" => {
            t.tap(big, true);
            t.pt(big, 1, 1);
        }
        "Virtue of Persistence" => {
            t.life(42, 40);
            t.check(t.last(fly), Graveyard);
        }
        "Woodland Acolyte" => t.check(t.last(body), Library),
        "Young Blue Dragon" => {
            assert_eq!(t.hand(A), 3);
            assert_eq!(t.lib(A), 19);
        }
        "Zanarkand, Ancient Metropolis" => {
            let x = t.token("Hero", 21, 21);
            t.ctr(x, 20);
        }
        _ => panic!("unhandled Adventure {n}"),
    }
    if matches!(n, "Hezrou" | "Horned Loch-Whale") {
        t.phase(A, Step::Main1);
    }
    let available = t.legal(ex);
    assert!(!available
        .iter()
        .any(|a| matches!(a,Action::Cast{choices,..}if choices.face.is_some())));
    let front = available
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
        .unwrap_or_else(|| panic!("no front permission {n}"));
    if n=="An Unexpected Party" { t.prefer="Bear"; }
    t.run(front);
    let permanent = t.last(ex);
    if n == "Twice Upon a Time" {
        t.check(permanent, Exile);
        t.end();
        t.until(|g| g.step == Step::Main1 && ready(g));
        assert_eq!(t.g.active, A);
        return;
    }
    t.still(permanent);
    assert_eq!(t.name(permanent), n);
    assert_eq!(t.g.obj(permanent).controller, A);
    super::atlas_front::check(&mut t,db,n,permanent,four);
    super::atlas_activated::check(&mut t,db,n,permanent);
    if n == "Twining Twins" {
        t.end();
        t.still(t.last(bear));
    }
}
