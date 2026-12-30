use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::decision::{Choices, Purpose};
use mtg_engine::{
    scenario, Action, CardDb, Decision, DevOp, Game, ObjectId, PlayerId, Step, Target, Zone,
};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn advance(g: &mut Game, n: &str, stop: impl Fn(&Game) -> bool) {
    observe(g, n, stop, |_| {});
}

fn observe(
    g: &mut Game,
    n: &str,
    stop: impl Fn(&Game) -> bool,
    mut record: impl FnMut(mtg_engine::Event),
) {
    for _ in 0..170 {
        if stop(g) {
            return;
        }
        let (who, mut a) = scenario::default_answer(g).unwrap();
        match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => {
                a = Action::yes(matches!(
                    n,
                    "Copycrook"
                        | "Malleable Impostor"
                        | "Phantasmal Image"
                        | "Pirated Copy"
                        | "Waxen Shapethief"
                ))
            }
            Decision::PickOptions {
                purpose: Purpose::PayCost,
                ..
            } => a = Action::yes(n == "Qal Sisma Behemoth"),
            Decision::PickCards { options, .. }
                if matches!(
                    n,
                    "Copycrook"
                        | "Malleable Impostor"
                        | "Phantasmal Image"
                        | "Pirated Copy"
                        | "Waxen Shapethief"
                ) && options.iter().any(|&c| g.obj(c).card.name == "Test Ground") =>
            {
                a = Action::PickCards {
                    cards: vec![*options
                        .iter()
                        .find(|&&c| g.obj(c).card.name == "Test Ground")
                        .unwrap()],
                };
            }
            Decision::PickCards { min: 0, .. } => a = Action::PickCards { cards: vec![] },
            Decision::PickTargets {
                options, min, max, ..
            } if min == 1 && max == 1 => {
                let aim = if matches!(n, "Clockwork Hydra" | "Thorncaster Sliver") {
                    Target::Player(B)
                } else {
                    Target::Object(
                        g.battlefield
                            .iter()
                            .copied()
                            .find(|&i| g.obj(i).controller == A && g.obj(i).card.name == n)
                            .unwrap_or(g.battlefield[0]),
                    )
                };
                if options.contains(&aim) {
                    a = Action::PickTargets { targets: vec![aim] }
                }
            }
            _ => (),
        }
        g.submit(who, a).expect(n).into_iter().for_each(&mut record);
    }
    panic!("{n}: stalled {:?}", g.pending())
}
fn ready(g: &Game) -> bool {
    g.stack.is_empty()
        && matches!(g.pending(), Decision::Priority { player: A })
        && g.cast_window().is_none()
}
fn find(g: &Game, owner: PlayerId, n: &str) -> ObjectId {
    g.battlefield
        .iter()
        .copied()
        .find(|&i| g.obj(i).controller == owner && g.obj(i).card.name == n)
        .expect(n)
}
fn set_counter(g: &mut Game, id: ObjectId, k: &str, v: i32) {
    g.dev(DevOp::Counters {
        card: id,
        kind: if k == "+" {
            CounterKind::P1P1
        } else {
            CounterKind::Named(k.into())
        },
        delta: v,
    })
    .unwrap();
}

pub fn check(db: &mut CardDb, p: &mtgb_sa::Printing) -> bool {
    let n = p.name;
    if !matches!(
        n,
        "Abomination of Llanowar"
            | "Agrus Kos, Wojek Veteran"
            | "Angrath's Marauders"
            | "Apocalypse Hydra"
            | "Arcbound Fiend"
            | "Archfiend of Spite"
            | "Archfiend of the Dross"
            | "Badgermole"
            | "Banquet Guests"
            | "Black Widow, Super Spy"
            | "Blind Zealot"
            | "Bloatfly Swarm"
            | "Bloodthirsty Conqueror"
            | "Bog Hoodlums"
            | "Bright-Palm, Soul Awakener"
            | "Cacophony Scamp"
            | "Calamity Bearer"
            | "Captain N'ghathrod"
            | "Clockwork Hydra"
            | "Copycrook"
            | "Crackling Drake"
            | "Crovax the Cursed"
            | "Cytoplast Root-Kin"
            | "Deftblade Elite"
            | "Djeru and Hazoret"
            | "Doctor Doom, King of Latveria"
            | "Dragon Man, Reformed Robot"
            | "Dragonhawk, Fate's Tempest"
            | "Duggan, Private Detective"
            | "Ebonblade Reaper"
            | "Edgar Markov"
            | "Entropic Specter"
            | "Ephara, God of the Polis"
            | "Escaped Shapeshifter"
            | "Evolving Adaptive"
            | "Expedition Lookout"
            | "Felothar the Steadfast"
            | "Firewake Sliver"
            | "Fumulus, the Infestation"
            | "Futurist Operative"
            | "Ghosts of the Innocent"
            | "Gitrog, Horror of Zhava"
            | "Glass Asp"
            | "Glittering Lion"
            | "Goblin Traprunner"
            | "Greensleeves, Maro-Sorcerer"
            | "Haakon, Stromgald Scourge"
            | "Haktos the Unscarred"
            | "Harmonious Archon"
            | "Haunting Apparition"
            | "Hazoret the Fervent"
            | "Hazoret, Godseeker"
            | "Ichor Synthesizer"
            | "Identity Thief"
            | "Imaryll, Elfhame Elite"
            | "Jack of Hearts, Volatile Hero"
            | "Jin Sakai, Ghost of Tsushima"
            | "K'Vort-Class Raider"
            | "Kangee, Sky Warden"
            | "Karametra, God of Harvests"
            | "Kardur, Doomscourge"
            | "Kinscaer Harpoonist"
            | "Klothys, God of Destiny"
            | "Knight Rampager"
            | "Krydle of Baldur's Gate"
            | "Lazotep Sliver"
            | "Lo and Li, Twin Tutors"
            | "Loot, the Anomaly"
            | "Lost Order of Jarkeld"
            | "MacCready, Lamplight Mayor"
            | "Magmatic Sprinter"
            | "Malleable Impostor"
            | "Manifold Mouse"
            | "Minas Tirith Garrison"
            | "Mirkwood Trapper"
            | "Mistform Wall"
            | "Mogis, God of Slaughter"
            | "Monstrous War-Leech"
            | "Necrite"
            | "Nightwhorl Hermit"
            | "Non-Human Cannonball"
            | "Obelisk Spider"
            | "Obosh, the Preypiercer"
            | "Oketra the True"
            | "Okoye, Mighty and Adored"
            | "Overclocked Electromancer"
            | "Pallimud"
            | "Patrolling Peacemaker"
            | "Perforating Artist"
            | "Phantasmal Image"
            | "Pharika, God of Affliction"
            | "Pirated Copy"
            | "Porcelain Zealot"
            | "Preacher of the Schism"
            | "Primo, the Unbounded"
            | "Prince of Thralls"
            | "Prismatic Dragon"
            | "Purphoros, Bronze-Blooded"
            | "Putrid Imp"
            | "Qal Sisma Behemoth"
            | "Radha's Firebrand"
            | "Rampaging Geoderm"
            | "Ravener"
            | "Reaver Titan"
            | "Reinforced Ronin"
            | "Riptide Entrancer"
            | "Risen Executioner"
            | "Roc Hatchling"
            | "Rot-Curse Rakshasa"
            | "Rotisserie Elemental"
            | "Sephara, Sky's Blade"
            | "Sewer Nemesis"
            | "She-Hulk, Wallbreaker"
            | "Shrouded Serpent"
            | "Siege Behemoth"
            | "Sisterhood of Karn"
            | "Sliv-Mizzet, Hivemind"
            | "Spitting Slug"
            | "Stangg, Echo Warrior"
            | "Stronghold Overseer"
            | "Sylvan Shepherd"
            | "Technodrome"
            | "Thalakos Deceiver"
            | "Thayan Evokers"
            | "The Celestial Toymaker"
            | "The Foretold Soldier"
            | "Themberchaud"
            | "Thorncaster Sliver"
            | "Thrull Champion"
            | "Thunderbond Vanguard"
            | "Tidewalker"
            | "Tonberry"
            | "Topiary Stomper"
            | "Twinflame Tyrant"
            | "U.S.S. Defiant, Mirror Migrant"
            | "Unbreathing Horde"
            | "Uro, Titan of Nature's Wrath"
            | "Uthros Research Craft"
            | "Valley Flamecaller"
            | "Vantress Gargoyle"
            | "Vexyr, Ich-Tekik's Heir"
            | "Vislor Turlough"
            | "Warren Torchmaster"
            | "Waxen Shapethief"
            | "Wilhelt, the Rotcleaver"
            | "Wolverine, Best There Is"
            | "Wolverine, Claws Out"
            | "Wulfgar of Icewind Dale"
    ) {
        return false;
    }
    // Enter from the stack for counters, copies and "as enters" choices.
    let cast = matches!(
        n,
        "Apocalypse Hydra"
            | "Arcbound Fiend"
            | "Banquet Guests"
            | "Bloatfly Swarm"
            | "Clockwork Hydra"
            | "Copycrook"
            | "Crovax the Cursed"
            | "Cytoplast Root-Kin"
            | "Entropic Specter"
            | "Evolving Adaptive"
            | "Haktos the Unscarred"
            | "Haunting Apparition"
            | "Lost Order of Jarkeld"
            | "Malleable Impostor"
            | "Pallimud"
            | "Patrolling Peacemaker"
            | "Phantasmal Image"
            | "Pirated Copy"
            | "Primo, the Unbounded"
            | "Ravener"
            | "Roc Hatchling"
            | "Sewer Nemesis"
            | "Sisterhood of Karn"
            | "Tidewalker"
            | "Unbreathing Horde"
            | "Waxen Shapethief"
    );
    let mut field = vec!["Forest", "Island"];
    if cast {
        field.extend([
            "Forest", "Island", "Plains", "Plains", "Swamp", "Swamp", "Mountain", "Mountain",
        ])
    } else {
        field.push(n)
    }
    if matches!(
        n,
        "K'Vort-Class Raider"
            | "Reaver Titan"
            | "U.S.S. Defiant, Mirror Migrant"
            | "Uthros Research Craft"
    ) {
        field.push("Capital Pilot")
    }
    if matches!(
        n,
        "Copycrook"
            | "Malleable Impostor"
            | "Phantasmal Image"
            | "Pirated Copy"
            | "Waxen Shapethief"
    ) {
        field.push("Test Ground")
    }
    let mut opp = vec![
        "Test Ground",
        "Field Guard",
        "Field Guard",
        "Field Guard",
        "Island",
    ];
    match n {
        "Arcbound Fiend" | "Blind Zealot" => opp.push("Test Heavy"),
        "Stronghold Overseer" | "Thalakos Deceiver" => opp.push("Mesa Shade"),
        "Escaped Shapeshifter" => opp.push("Test Flyer"),
        "Bright-Palm, Soul Awakener"
        | "Haktos the Unscarred"
        | "Radha's Firebrand"
        | "Reaver Titan" => opp.extend(["Test Heavy", "Test Flyer", "Test Spirit"]),
        _ => (),
    }
    let mut hand = if cast { vec![n] } else { vec![] };
    if matches!(
        n,
        "Duggan, Private Detective" | "Minas Tirith Garrison" | "Vantress Gargoyle"
    ) {
        hand.extend(["Island"; 4])
    }
    let grave = match n {
        "Crackling Drake" | "Dragon Man, Reformed Robot" | "Monstrous War-Leech" => {
            vec!["Shock", "Test Shelter"]
        }
        "Unbreathing Horde" => vec!["Test Heavy"; 3],
        _ => vec!["Forest"; 2],
    };
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
 {"life":40,"hand":hand,"battlefield":field,"graveyard":grave,"library":vec!["Island";20]},
 {"life":40,"hand":["Plains","Plains"],"battlefield":opp,"graveyard":["Test Ground","Forest"],"library":vec!["Test Ground";20]}],"start":{"turn":5,"phase":"main1","active":0}})).unwrap()).unwrap();
    let ground = find(&g, B, "Test Ground");
    if n == "Pallimud" {
        let i = find(&g, B, "Island");
        g.dev(DevOp::Tap {
            card: i,
            tapped: true,
        })
        .unwrap();
    }
    if cast {
        let src = g.player(A).hand[0];
        let x = if p.script.contains("ManaCost:X ") {
            3
        } else {
            0
        };
        g.submit(
            A,
            Action::Cast {
                card: src,
                choices: Choices {
                    x,
                    ..Default::default()
                },
            },
        )
        .expect(n);
        advance(&mut g, n, ready);
    }
    let id = find(&g, A, n);
    if cast {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).controlled_since = 1;
    }
    let mut add = |g: &mut Game, s: &str, z: Zone| {
        g.create_card(A, db.get(s).unwrap(), z);
        g.refresh();
    };
    let before = g.attack_candidates().contains(&id);
    match n {
        "Ephara, God of the Polis"
        | "Karametra, God of Harvests"
        | "Klothys, God of Destiny"
        | "Mogis, God of Slaughter"
        | "Pharika, God of Affliction"
        | "Purphoros, Bronze-Blooded" => {
            assert!(!before && !g.is_creature(id), "{n}");
            let color = match n {
                "Ephara, God of the Polis" => "Test Blue Devotion",
                "Mogis, God of Slaughter" | "Purphoros, Bronze-Blooded" => "Mesa Red Devotion",
                _ => "Test Devotion",
            };
            for _ in 0..2 {
                add(&mut g, color, Zone::Battlefield);
            }
        }
        "Oketra the True" | "Technodrome" | "Topiary Stomper" => {
            assert!(!before, "{n}");
            match n {
                "Topiary Stomper" => {
                    for _ in 0..4 {
                        add(&mut g, "Forest", Zone::Battlefield);
                    }
                    assert!(!g.attack_candidates().contains(&id));
                    add(&mut g, "Forest", Zone::Battlefield);
                }
                "Oketra the True" => {
                    for _ in 0..2 {
                        add(&mut g, "Test Ground", Zone::Battlefield);
                    }
                    assert!(!g.attack_candidates().contains(&id));
                    add(&mut g, "Test Ground", Zone::Battlefield);
                }
                _ => {
                    set_counter(&mut g, id, "+", 2);
                    assert!(!g.attack_candidates().contains(&id));
                    set_counter(&mut g, id, "+", 1);
                }
            }
        }
        "Hazoret, Godseeker" => {
            assert!(!before);
            g.seat.speed.insert(A, 3);
            g.refresh();
            assert!(!g.attack_candidates().contains(&id));
            g.seat.speed.insert(A, 4);
            g.refresh();
        }
        "K'Vort-Class Raider"
        | "Mistform Wall"
        | "Reaver Titan"
        | "U.S.S. Defiant, Mirror Migrant"
        | "Uthros Research Craft" => {
            assert!(!before, "{n}");
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect(n);
            g.submit(A, a).expect(n);
            advance(&mut g, n, ready);
        }
        "Expedition Lookout" | "Vantress Gargoyle" => {
            assert!(!before || !g.can_attack(id, Target::Player(B)), "{n}");
            let threshold = if n == "Expedition Lookout" { 8 } else { 7 };
            while g.player(B).graveyard.len() < threshold - 1 {
                g.create_card(B, db.get("Island").unwrap(), Zone::Graveyard);
            }
            g.refresh();
            assert!(
                !g.attack_candidates().contains(&id) || !g.can_attack(id, Target::Player(B)),
                "{n} below threshold"
            );
            g.create_card(B, db.get("Island").unwrap(), Zone::Graveyard);
            g.refresh();
            assert!(
                g.attack_candidates().contains(&id) && g.can_attack(id, Target::Player(B)),
                "{n} at threshold"
            );
        }
        "Djeru and Hazoret" | "Hazoret the Fervent" => {
            let mut many = g.clone();
            for _ in 0..2 {
                add(&mut many, "Island", Zone::Hand);
            }
            if n == "Hazoret the Fervent" {
                assert!(!many.attack_candidates().contains(&id));
            } else {
                assert!(!many.card_view(id).keywords.contains(&Keyword::Haste));
            }
        }
        "Ichor Synthesizer" | "Nightwhorl Hermit" | "Putrid Imp" => {
            assert!(g.can_block(ground, id) && g.can_block(id, ground), "{n}");
            if n == "Ichor Synthesizer" {
                set_counter(&mut g, id, "OIL", 3);
                assert!(g.can_block(ground, id));
                assert_eq!(g.card_view(id).power, Some(1));
                set_counter(&mut g, id, "OIL", 1)
            } else {
                for _ in 0..4 {
                    add(&mut g, "Island", Zone::Graveyard);
                }
                assert!(g.can_block(ground, id) && g.can_block(id, ground));
                assert_eq!(g.card_view(id).power, Some(1));
                add(&mut g, "Island", Zone::Graveyard);
            }
        }
        "Roc Hatchling" => {
            assert_eq!(g.card_view(id).power, Some(0));
            set_counter(&mut g, id, "SHELL", -3);
            assert_eq!(g.card_view(id).power, Some(0));
            assert!(!g.card_view(id).keywords.contains(&Keyword::Flying));
            set_counter(&mut g, id, "SHELL", -1);
        }
        "Sylvan Shepherd" => {
            g.dev(DevOp::RigRoll { result: 20 }).unwrap();
        }
        _ => (),
    }
    if n == "Escaped Shapeshifter" {
        let mut plain = g.clone();
        let card = find(&plain, B, "Test Flyer");
        plain
            .dev(DevOp::Move {
                card,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
        assert!(!plain.card_view(id).keywords.contains(&Keyword::Flying));
    }
    let fresh = {
        let mut fresh = g.clone();
        std::sync::Arc::make_mut(&mut fresh.objects[id.0 as usize]).controlled_since = 5;
        fresh
    };
    let has = |k: &str| p.script.lines().any(|l| l == k);
    let haste = has("K:Haste")
        || matches!(
            n,
            "Djeru and Hazoret" | "Firewake Sliver" | "K'Vort-Class Raider"
        );
    assert_eq!(
        fresh.attack_candidates().contains(&id),
        haste,
        "{n}: summoning sickness"
    );
    assert_eq!(
        fresh.summoning_sick_for_abilities(id),
        !haste,
        "{n}: tap cost"
    );
    let airborne = has("K:Flying")
        || matches!(
            n,
            "Escaped Shapeshifter"
                | "K'Vort-Class Raider"
                | "Roc Hatchling"
                | "Sliv-Mizzet, Hivemind"
                | "U.S.S. Defiant, Mirror Migrant"
                | "Uthros Research Craft"
        );
    assert_eq!(
        g.card_view(id).keywords.contains(&Keyword::Flying),
        airborne,
        "{n}: flying"
    );
    let cannot = matches!(
        n,
        "Bog Hoodlums" | "Putrid Imp" | "Risen Executioner" | "Rot-Curse Rakshasa"
    );
    let shadow = matches!(n, "Stronghold Overseer" | "Thalakos Deceiver");
    assert_eq!(
        !g.cant_block(id) && g.can_block(id, ground),
        !cannot && !shadow,
        "{n}: blocking ground"
    );
    let mut sky = g.clone();
    let flyer = sky.create_card(B, db.get("Test Flyer").unwrap(), Zone::Battlefield);
    sky.refresh();
    assert_eq!(
        !sky.cant_block(id) && sky.can_block(id, flyer),
        !cannot && !shadow && (airborne || has("K:Reach")),
        "{n}: blocking flying"
    );
    if n == "Qal Sisma Behemoth" {
        let mut short = g.clone();
        let mana = find(&short, A, "Forest");
        short
            .dev(DevOp::Tap {
                card: mana,
                tapped: true,
            })
            .unwrap();
        advance(&mut short, n, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. }) || s.step == Step::Main2
        });
        assert!(
            short.step == Step::Main2
                || short
                    .submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(id, Target::Player(B))]
                        }
                    )
                    .is_err(),
            "{n}: short"
        );
    }

    if n == "Vantress Gargoyle" {
        let mut short = g.clone();
        let card = short.player(A).hand[0];
        short
            .dev(DevOp::Move {
                card,
                zone: Zone::Graveyard,
                bottom: false,
            })
            .unwrap();
        assert!(short.cant_block(id) || !short.can_block(id, ground));
    }
    if matches!(n, "Djeru and Hazoret" | "Firewake Sliver") {
        assert!(g.card_view(id).keywords.contains(&Keyword::Haste), "{n}");
    }
    assert!(g.attack_candidates().contains(&id), "{n} {:?}", g.pending());
    advance(&mut g, n, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let attack = Action::DeclareAttackers {
        attackers: vec![(id, Target::Player(B))],
    };
    if n == "The Foretold Soldier" {
        let mut clear = g.clone();
        for card in clear.battlefield.clone() {
            if clear.obj(card).controller == B && clear.is_creature(card) {
                clear
                    .dev(DevOp::Move {
                        card,
                        zone: Zone::Exile,
                        bottom: false,
                    })
                    .unwrap();
            }
        }
        clear.submit(A, attack.clone()).expect(n);
        advance(&mut clear, n, |s| s.step == Step::Main2);
        assert_eq!(clear.player(B).life, 34);
        assert_eq!(clear.obj(clear.obj(id).moved_to.unwrap()).zone, Zone::Exile);
    }
    if matches!(n, "Krydle of Baldur's Gate" | "Shrouded Serpent") {
        let mut paid = g.clone();
        let serpent = n == "Shrouded Serpent";
        if serpent {
            for _ in 0..3 {
                paid.create_card(B, db.get("Island").unwrap(), Zone::Battlefield);
            }
            paid.refresh();
        }
        paid.submit(A, attack.clone()).expect(n);
        advance(&mut paid, n, |s| {
            matches!(
                s.pending(),
                Decision::PickOptions {
                    purpose: Purpose::PayCost,
                    ..
                } | Decision::DeclareBlockers { .. }
            ) || s.step == Step::Main2
        });
        let payer = if serpent { B } else { A };
        assert!(
            matches!(paid.pending(),Decision::PickOptions{player,purpose:Purpose::PayCost,..}if player==payer),
            "{n}: {:?}",
            paid.pending()
        );
        paid.submit(payer, Action::yes(true)).unwrap();
        advance(&mut paid, n, |s| {
            matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == Step::Main2
        });
        if serpent {
            paid.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(ground, id)],
                },
            )
            .unwrap();
            advance(&mut paid, n, |s| s.step == Step::Main2);
            assert_eq!(paid.player(B).life, 40);
        } else {
            assert_eq!(paid.step, Step::Main2);
            assert_eq!(paid.player(B).life, 38);
        }
    }
    let mut events = g.submit(A, attack).expect(n);
    observe(
        &mut g,
        n,
        |s| matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == Step::Main2,
        |ev| events.push(ev),
    );
    assert!(
        events.iter().any(
            |ev| matches!(ev, mtg_engine::Event::AttackersDeclared { attackers }
        if attackers.as_slice() == [(id,Target::Player(B))])
        ),
        "{n}: attacker and defender"
    );
    let power = match n {
        "Abomination of Llanowar"
        | "Crackling Drake"
        | "Dragon Man, Reformed Robot"
        | "Evolving Adaptive"
        | "Futurist Operative"
        | "Manifold Mouse"
        | "Monstrous War-Leech"
        | "Pallimud"
        | "Sisterhood of Karn"
        | "Thunderbond Vanguard"
        | "Uthros Research Craft" => 1,
        "Copycrook"
        | "Entropic Specter"
        | "Greensleeves, Maro-Sorcerer"
        | "Haunting Apparition"
        | "Malleable Impostor"
        | "Nightwhorl Hermit"
        | "Patrolling Peacemaker"
        | "Phantasmal Image"
        | "Pirated Copy"
        | "Putrid Imp"
        | "Sewer Nemesis"
        | "Thayan Evokers"
        | "Tidewalker"
        | "Waxen Shapethief" => 2,
        "Apocalypse Hydra" | "Arcbound Fiend" | "Clockwork Hydra" | "Ichor Synthesizer"
        | "Mirkwood Trapper" | "Porcelain Zealot" | "Ravener" | "Roc Hatchling"
        | "Thrull Champion" | "Unbreathing Horde" => 3,
        "Crovax the Cursed"
        | "Cytoplast Root-Kin"
        | "Duggan, Private Detective"
        | "Minas Tirith Garrison"
        | "Okoye, Mighty and Adored"
        | "Overclocked Electromancer"
        | "Rampaging Geoderm"
        | "Wolverine, Claws Out" => 4,
        "Agrus Kos, Wojek Veteran"
        | "Bloatfly Swarm"
        | "Edgar Markov"
        | "Kangee, Sky Warden"
        | "Lost Order of Jarkeld" => 5,
        "Banquet Guests" | "Primo, the Unbounded" | "Technodrome" | "Wulfgar of Icewind Dale" => 6,
        _ => p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("PT:"))
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .parse::<i32>()
            .expect(n),
    };
    assert_eq!(g.card_view(id).power, Some(power), "{n}: attacking PT");
    if n == "Thayan Evokers" {
        assert!(g.player(A).hand.iter().any(|&c| g.obj(c).card.name == n));
    }
    let bypass = matches!(
        n,
        "Expedition Lookout"
            | "Futurist Operative"
            | "Ichor Synthesizer"
            | "Nightwhorl Hermit"
            | "Shrouded Serpent"
    );
    let forced = n == "The Foretold Soldier";
    let menace = matches!(
        n,
        "Abomination of Llanowar"
            | "Black Widow, Super Spy"
            | "Captain N'ghathrod"
            | "Doctor Doom, King of Latveria"
            | "Gitrog, Horror of Zhava"
            | "K'Vort-Class Raider"
            | "Rotisserie Elemental"
    );
    let mut open = g.clone();
    if !bypass && !forced {
        open.submit(B, Action::DeclareBlockers { blocks: vec![] })
            .expect(n);
        advance(&mut open, n, |s| s.step == Step::Main2);
    }
    let extras = match n {
        "Goblin Traprunner" | "Stangg, Echo Warrior" => {
            let (expected, pt) = if n == "Goblin Traprunner" {
                let flips: Vec<_> = events
                    .iter()
                    .filter_map(|e| match e {
                        mtg_engine::Event::CoinFlipped { player: A, won, .. } => Some(*won),
                        _ => None,
                    })
                    .collect();
                assert_eq!(flips.len(), 3);
                (flips.into_iter().filter(|&win| win).count(), (1, 1))
            } else {
                (1, (3, 4))
            };
            let tokens: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&x| g.obj(x).controller == A && g.obj(x).token)
                .collect();
            assert_eq!(tokens.len(), expected, "{n}: attacking tokens");
            for token in tokens {
                let v = g.card_view(token);
                assert_eq!((v.power, v.toughness), (Some(pt.0), Some(pt.1)));
                assert!(g.obj(token).tapped);
                assert!(g
                    .combat
                    .as_ref()
                    .unwrap()
                    .attackers
                    .contains(&(token, Target::Player(B))));
            }
            expected as i32 * pt.0
        }
        "Clockwork Hydra"
        | "Fumulus, the Infestation"
        | "Krydle of Baldur's Gate"
        | "Thorncaster Sliver"
        | "Valley Flamecaller" => 1,
        "Reaver Titan" => 5,
        "Doctor Doom, King of Latveria" => 2,
        _ => 0,
    };
    let damage = match n {
        "Angrath's Marauders"
        | "Calamity Bearer"
        | "Jin Sakai, Ghost of Tsushima"
        | "Manifold Mouse"
        | "Obosh, the Preypiercer"
        | "Oketra the True"
        | "Twinflame Tyrant"
        | "Wolverine, Best There Is" => 2 * power,
        "Ebonblade Reaper" => power + (41 - power) / 2,
        "Felothar the Steadfast" => 5,
        "Ghosts of the Innocent" => power / 2,
        "Loot, the Anomaly" => 2,
        _ => power,
    };
    if !forced {
        assert_eq!(open.player(B).life, 40 - damage - extras, "{n}: unblocked");
    }
    let own = match n {
        "Bloodthirsty Conqueror" => 40 + power,
        "Ebonblade Reaper" => 20,
        "Fumulus, the Infestation" | "Krydle of Baldur's Gate" => 41,
        "Sephara, Sky's Blade" => 40 + power,
        "Preacher of the Schism" => 39,
        "Sylvan Shepherd" => 45,
        "Uro, Titan of Nature's Wrath" => 43,
        _ => 40,
    };
    if !forced {
        assert_eq!(open.player(A).life, own, "{n}: own life");
    }
    let vigilant = has("K:Vigilance") || matches!(n, "Djeru and Hazoret");
    assert_eq!(g.obj(id).tapped, !vigilant, "{n}: tapped");
    if bypass {
        assert_eq!(g.step, Step::Main2, "{n}");
        return true;
    }
    if n == "Rot-Curse Rakshasa" {
        assert_eq!(
            open.obj(open.obj(id).moved_to.unwrap()).zone,
            Zone::Graveyard
        );
    }
    if n == "Qal Sisma Behemoth" {
        assert!(g
            .battlefield
            .iter()
            .all(|&x| g.obj(x).controller != A || g.obj(x).tapped));
    }
    let block = |x| Action::DeclareBlockers {
        blocks: vec![(x, id)],
    };

    if airborne
        || matches!(
            n,
            "Arcbound Fiend"
                | "Blind Zealot"
                | "Bright-Palm, Soul Awakener"
                | "MacCready, Lamplight Mayor"
                | "Reaver Titan"
                | "Stronghold Overseer"
                | "Thalakos Deceiver"
        )
    {
        assert!(g.clone().submit(B, block(ground)).is_err(), "{n}: ground");
    }
    if forced {
        assert!(g
            .clone()
            .submit(B, Action::DeclareBlockers { blocks: vec![] })
            .is_err());
        let guard = find(&g, B, "Field Guard");
        assert!(g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(ground, id), (guard, id)]
                }
            )
            .is_err());
    }
    let guards: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&b| g.obj(b).controller == B && g.can_block(b, id))
        .collect();
    assert!(!guards.is_empty(), "{n}");
    if menace {
        assert!(guards.len() >= 2, "{n}: two distinct eligible guards");
        assert!(g.clone().submit(B, block(guards[0])).is_err(), "{n} menace");
        g.submit(
            B,
            Action::DeclareBlockers {
                blocks: guards.iter().take(2).map(|&b| (b, id)).collect(),
            },
        )
        .expect(n);
    } else {
        let guard = guards
            .iter()
            .copied()
            .find(|&b| g.obj(b).card.name == "Field Guard" && g.clone().submit(B, block(b)).is_ok())
            .or_else(|| {
                guards
                    .iter()
                    .copied()
                    .find(|&b| g.clone().submit(B, block(b)).is_ok())
            })
            .expect(n);
        g.submit(B, block(guard)).expect(n);
    }
    let blocks = &g.combat.as_ref().expect(n).blocks;
    assert_eq!(
        blocks
            .iter()
            .filter(|&&(_, attacker)| attacker == id)
            .count(),
        if menace { 2 } else { 1 },
        "{n}: actual blockers"
    );
    advance(&mut g, n, |s| s.step == Step::Main2);
    let leak = match n {
        "Clockwork Hydra" | "Fumulus, the Infestation" | "Thorncaster Sliver" => 1,
        "Lazotep Sliver" => 2,
        "Obelisk Spider" => 1,
        "Reaver Titan" => 5,
        "Archfiend of Spite" => 1,
        "Doctor Doom, King of Latveria" => 2,
        "Goblin Traprunner" | "Stangg, Echo Warrior" => extras,
        _ => 0,
    };
    assert_eq!(g.player(B).life, 40 - leak, "{n}: blocked");
    true
}
