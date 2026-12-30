use crate::aurora_scope;
#[path = "support/ridge.rs"]
mod ridge;
#[path = "support/put_counter.rs"]
mod put_counter;
#[path="support/component_cases.rs"]
mod component_cases;
#[path="support/quantity.rs"]
mod quantity;
mod support;
#[path="support/token_mana.rs"]
mod token_mana;

use mtg_engine::{scenario, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn exhaust_convoke(g: &mut Game, script: &str) {
    if script.contains("\nK:Convoke\n") {
        for &id in &g.battlefield {
            if g.obj(id).controller == A
                && g.obj(id)
                    .def
                    .types
                    .has(mtg_engine::card::CardType::Creature)
            {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            }
        }
    }
}

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&k| g.obj(k).card.name == n)
        .unwrap()
}
fn next_turn(g: &mut Game) {
    for _ in 0..100 {
        if g.active == B && g.step == Step::Main1 {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("cleanup never finished")
}

fn play_entry_group(db:&mut mtg_engine::CardDb,p:&Printing){
    use mtg_engine::card::Keyword;
    let name=p.name;
    let attacking=matches!(name,"Pack Attack"|"Hydrolash"|"Stampede"|"Volcanic Rush"|"Dinosaur Stampede"|"Mercadia's Downfall"|"Gorilla War Cry");
    let cost=p.script.lines().find_map(|s|s.strip_prefix("ManaCost:")).unwrap();
    let mut field=token_mana::lands(if name=="Nuclear Fallout"{"1 B B"}else{cost});
    if name=="Dead of Winter" {field[0]="Snow-Covered Swamp";}
    let mana=field.len();
    field.extend(["Early Giant","Elvish Warrior"]);
    if name=="Battle of Wolf 359" {field.push("Ornithopter");}
    if matches!(name,"Magnetic Flux"|"Emergency Regeneration"){field.push("Memnite");}
    if matches!(name,"Olivia's Wrath"|"Vampiric Fury") {field.push("Barony Vampire");}
    let yard=if name=="Deluge of Doom"{vec!["Forest","Island","Shock"]}else{vec![]};
    let state=serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":field,"hand":[name,"Flash Giant","Late Giant"],"graveyard":yard,"library":["Forest","Forest"]},
        {"battlefield":if name=="Mercadia's Downfall"{vec!["Opposing Giant","Mana Confluence","Memnite"]}else{vec!["Opposing Giant","Memnite"]},"library":["Island","Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g=scenario::build(db,&state).unwrap();
    let mine=find(&g,"Early Giant");
    let other=find(&g,"Opposing Giant");
    let elf=find(&g,"Elvish Warrior");
    let artifact=*g.battlefield.last().unwrap();
    if matches!(name,"Tenacity"|"Ready // Willing") {std::sync::Arc::make_mut(&mut g.objects[mine.0 as usize]).tapped=true;}
    if attacking {attack(&mut g,mine);}
    let targets=if name=="Shields of Velis Vel"{vec![Target::Player(A)]}else if matches!(name,"Echoing Decay"|"Echoing Courage"){vec![Target::Object(other)]}else if matches!(name,"Arms of Hadar"|"Neutralize the Guards"|"Misstep"|"Ember Gale"|"Mana Vapors"|"Exhaustion"|"Marsh Casualties") {vec![Target::Player(B)]}else{vec![]};
    if matches!(name,"Misstep"|"Exhaustion") {std::sync::Arc::make_mut(&mut g.objects[other.0 as usize]).tapped=true;}
    let mut cast=Action::cast(g.player(A).hand[0],targets);
    // This fixture pays the front cost and tests the front PumpAll. The
    // other half and fused casts have separate scenarios in mosaic_split.
    if p.script.lines().any(|line| line == "AlternateMode:Split") {
        let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
        choices.face = Some(0);
    }
    if name=="Undercity Uprising" {
        if let Action::Cast{choices,..}=&mut cast{choices.targets=vec![vec![Target::Object(elf)],vec![Target::Object(artifact)]];}
    }
    if matches!(name,"Toxic Deluge"|"Nuclear Fallout") {if let Action::Cast{choices,..}=&mut cast{choices.x=1;}}
    if matches!(name,"Duty Beyond Death"|"Ichor Explosion"|"The Needs of the Many") {
        if let Action::Cast{choices,..}=&mut cast{choices.sacrifice=vec![elf];}
    }
    // Roll the temporary branch here. The spell test separately rigs a 20
    // and checks that counters, not temporary bonuses, are applied.
    if name=="Overwhelming Encounter" {
        g.dev(mtg_engine::DevOp::RigRoll{result:5}).unwrap();
    }
    let mut poor=g.clone();
    std::sync::Arc::make_mut(&mut poor.objects[g.battlefield[0].0 as usize]).tapped=true;
    assert!(poor.check_action(A,&cast).is_err(),"{name} short");
    g.submit(A,cast).unwrap_or_else(|e|panic!("{name} {e:?}"));
    assert!(g.battlefield.iter().take(mana).all(|&i|g.obj(i).tapped));
    g.submit(A,Action::cast(g.player(A).hand[0],vec![])).unwrap();
    resolve(&mut g);
    let flash=find(&g,"Flash Giant");
    resolve(&mut g);
    for _ in 0..8 {
        if matches!(g.pending(),Decision::Priority{..}) {break;}
        let (who,action)=scenario::default_answer(&g).unwrap();g.submit(who,action).unwrap();
    }
    let (own,enemy)=match name {
        "Profit // Loss"=>((1,1),(0,0)),
        "Rags // Riches"=>((-2,-2),(-2,-2)),
        "Ready // Willing"=>{
            assert!(!g.obj(mine).tapped);
            ((0,0),(0,0))
        }
        "Ambitious Assault" | "Outlaws' Fury" | "Warhost's Frenzy" => ((2,0),(0,0)),
        "Aven Warcraft" => ((0,2),(0,0)),
        "Break of Day" | "Steeling Stance" | "Strength of Night" => ((1,1),(0,0)),
        "Predatory Rampage" => ((3,3),(0,0)),
        "Storm the Citadel" => ((2,2),(0,0)),
        "Gleam of Resistance" => ((1,2),(0,0)),
        "Flawless Maneuver" | "The Needs of the Many" | "Savage Offensive" => {
            let kw = if name != "Savage Offensive" { Keyword::Indestructible } else { Keyword::FirstStrike };
            for id in [mine,flash] { assert!(g.card_view(id).keywords.contains(&kw)); }
            assert!(!g.card_view(other).keywords.contains(&kw));
            ((0,0),(0,0))
        }
        "Dirge of Dread"=>((0,0),(0,0)),
        "Gnawing Crescendo"=>((2,0),(0,0)),
        "Heroic Charge"=>((2,1),(0,0)),
        "Ichor Explosion"|"Malicious Eclipse"|"Death Frenzy"=>((-2,-2),(-2,-2)),
        "Pack Attack"=>((1,0),(0,0)),
        "Shields of Velis Vel"=>((0,1),(0,0)),
        "Yahenni's Expertise"=>((-3,-3),(-3,-3)),
        "Rush of Battle"=>((2,1),(0,0)),
        "Battle Frenzy"=>((1,0),(0,0)),
        "Echoing Courage"=>((0,0),(2,2)),
        "Echoing Decay"=>((0,0),(-2,-2)),
        "Emergency Regeneration"|"Heroic Intervention"|"Nature's Cloak"=>((0,0),(0,0)),
        "Nuclear Fallout"=>((-2,-2),(-2,-2)),
        "Volatile Claws"=>((2,0),(0,0)),
        "In Oketra's Name"|"Dauntless Unity"=>((1,1),(0,0)),
        "Dead of Winter"=>((-1,-1),(-1,-1)),
        "Dinosaur Stampede"|"Red Alert!"=>((2,0),(0,0)),
        "Exhaustion"|"Gorilla War Cry"|"Undercity Uprising"=>((0,0),(0,0)),
        "Marsh Casualties"=>((0,0),(-1,-1)),
        "Mercadia's Downfall"=>((1,0),(0,0)),
        "Ember Gale"|"Mana Vapors"|"Magnetic Flux"=>((0,0),(0,0)),
        "Kjeldoran War Cry"=>((1,1),(0,0)),
        "Glistening Deluge"=>((-1,-1),(-1,-1)),
        "Hideous Laughter"=>((-2,-2),(-2,-2)),
        "Rabbit Response"|"Sanctified Charge"|"Warhorn Blast"=>((2,1),(0,0)),
        "Surge of Thoughtweft"=>((1,1),(0,0)),
        "Rising Miasma"=>((-2,-2),(-2,-2)),
        "Skyshroud Blessing"|"Spare from Evil"=>((0,0),(0,0)),
        "Toxic Deluge"=>((-1,-1),(-1,-1)),
        "Neutralize the Guards"|"The Black Breath"=>((0,0),(-1,-1)),
        "Arms of Hadar"=>((0,0),(-2,-2)),
        "Mutilate"=>((-2,-2),(-2,-2)),
        "Mephitic Vapors"=>((-1,-1),(-1,-1)),
        "Overwhelming Stampede"=>((12,12),(0,0)),
        "Klothys's Design"=>((2,2),(0,0)),
        "Stampede"|"Haze of Rage"=>((1,0),(0,0)),
        "Triumph of the Hordes"=>((1,1),(0,0)),
        "Volcanic Rush"=>((2,0),(0,0)),
        "Hydrolash"=>((-2,0),(0,0)),
        "Duty Beyond Death"=>((1,1),(0,0)),
        "On the Job"=>((2,1),(0,0)),
        "Roilmage's Trick"=>((0,0),(-2,0)),
        "Misstep"|"Ruthless Invasion"=>((0,0),(0,0)),
        "Afterlife Insurance"|"Vampiric Fury"=>((0,0),(0,0)),
        "Battle of Wolf 359"|"Olivia's Wrath"=>((-1,-1),(-1,-1)),
        "Deluge of Doom"|"Hazardous Conditions"=>((-2,-2),(-2,-2)),
        "Feast of Succession"=>((-4,-4),(-4,-4)),
        "Joraga Invocation"=>((3,3),(0,0)),
        "Swell of Courage"=>((2,2),(0,0)),
        "Tenacity"|"Pride of Conquerors"=>((1,1),(0,0)),
        "Overwhelming Encounter"=>((2,2),(0,0)),
        "Rhystic Shield"=>((0,3),(0,0)),
        // None of the giants are outlaws or have counters here.
        // The per-card cases supply the positive recipients.
        "Dead Before Sunrise"|"Mutational Advantage"|"Sozin's Comet"=>((0,0),(0,0)),
        _=>panic!("unreviewed group spell {name}"),
    };
    let trample=matches!(name,"Overwhelming Encounter"|"Triumph of the Hordes"|"Overwhelming Stampede"|"Stampede"|"Volcanic Rush");
    let duty=matches!(name,"Duty Beyond Death"|"The Needs of the Many");
    assert_eq!(g.battlefield.contains(&elf),!duty && !matches!(name,"Ichor Explosion"|"Feast of Succession"|"Glistening Deluge"|"Yahenni's Expertise"),"{name}");
    match name {
        "Death Frenzy"=>{
            assert_eq!(g.card_view(elf).toughness, Some(1));
            assert!(g.player(B).graveyard.iter().any(|&id|g.obj(id).moved_from==Some(artifact)));
            assert_eq!(g.stack.len(),1);
            assert_eq!(g.player(A).life,20);
            resolve(&mut g);
            assert_eq!(g.player(A).life,21);
        }
        "Ichor Explosion"|"Malicious Eclipse"=>{
            let destination=if name=="Malicious Eclipse"{&g.player(B).exile}else{&g.player(B).graveyard};
            assert!(destination.iter().any(|&id|g.obj(id).moved_from==Some(artifact)));
        }
        "Pack Attack"=>assert_eq!(g.player(A).hand.len(),2),
        "Rush of Battle"=>{
            assert!(g.card_view(elf).keywords.contains(&Keyword::Lifelink));
            assert!(!g.card_view(mine).keywords.contains(&Keyword::Lifelink));
        }
        "Yahenni's Expertise"=>assert!(!g.battlefield.contains(&artifact)),
        "Undercity Uprising"=>assert!(!g.battlefield.contains(&artifact)&&g.obj(elf).damage==1),
        "Gorilla War Cry"=>assert!([mine,other,flash].iter().all(|&id|g.card_view(id).keywords.contains(&Keyword::Menace))),
        "Afterlife Insurance"=>assert_eq!(g.player(A).hand.len(),2),
        "Feast of Succession"=>assert_eq!(g.monarch(),Some(A)),
        "Battle of Wolf 359"=>assert_eq!(g.card_view(artifact).toughness,Some(1)),
        "Ember Gale"=>assert!(!g.can_block(other,mine)&&g.can_block(mine,other)),
        "Magnetic Flux"=>assert!(g.card_view(find(&g,"Memnite")).keywords.contains(&Keyword::Flying)&&!g.card_view(artifact).keywords.contains(&Keyword::Flying)),
        "Battle Frenzy"=>assert_eq!(g.card_view(elf).toughness,Some(4)),
        "Emergency Regeneration"=>{
            let v=g.card_view(find(&g,"Memnite"));
            for k in [Keyword::Hexproof,Keyword::Indestructible] {
                assert!(v.keywords.contains(&k)&&!g.card_view(artifact).keywords.contains(&k));
            }
        }
        "Tenacity"=>assert!(!g.obj(mine).tapped),
        "Olivia's Wrath"|"Vampiric Fury"=>{
            let v=g.card_view(find(&g,"Barony Vampire"));
            assert_eq!(v.power,Some(if name=="Vampiric Fury"{5}else{3}));
            assert_eq!(v.keywords.contains(&Keyword::FirstStrike),name=="Vampiric Fury");
        }
        _=>()
    }
    let granted=match name {
        "Overwhelming Encounter"=>Some(Keyword::Vigilance),
        "Shields of Velis Vel"=>Some(Keyword::Changeling),
        "Heroic Intervention"=>Some(Keyword::Hexproof),
        "Undercity Uprising"=>Some(Keyword::Deathtouch),
        "Afterlife Insurance"=>Some(Keyword::Afterlife(1)),
        "Tenacity"=>Some(Keyword::Lifelink),
        "Joraga Invocation"=>Some(Keyword::MustBeBlocked),
        _=>None,
    };
    if name=="Ruthless Invasion" {
        attack(&mut g,mine);
        while !matches!(g.pending(),Decision::DeclareBlockers{..}) {pass(&mut g);}
        for (blocker,ok) in [(other,false),(artifact,true)] {
            let action=Action::DeclareBlockers{blocks:vec![(blocker,mine)]};
            assert_eq!(g.clone().submit(B,action).is_ok(),ok,"{name} {blocker:?}");
        }
    }
    for (id,(a,d)) in [(mine,own),(other,enemy),(flash,if attacking{(0,0)}else{own})] {
        let v=g.card_view(id);
        if name=="Dirge of Dread"{assert!(v.keywords.contains(&Keyword::Fear));}
        assert_eq!((v.power,v.toughness),(Some(12+a),Some(12+d)),"{name}");
        assert_eq!(v.keywords.contains(&Keyword::Trample),trample && (id==mine || !attacking && id==flash));
        if name=="Triumph of the Hordes" {assert_eq!(v.keywords.contains(&Keyword::Infect),id!=other);}
        assert_eq!(v.keywords.contains(&Keyword::Indestructible),(duty || matches!(name,"Heroic Intervention"|"Flawless Maneuver"|"Ready // Willing")) && id!=other);
        if let Some(k)=&granted {assert_eq!(v.keywords.contains(k),id!=other,"{name}");}
    }
    for _ in 0..48 {
        if g.step==Step::Main2 || !attacking && name!="Ruthless Invasion" {break;}
        let (who,action)=scenario::default_answer(&g).unwrap();g.submit(who,action).unwrap();
    }
    g.submit(A,Action::cast(g.player(A).hand[0],vec![])).unwrap();resolve(&mut g);
    let late=g.card_view(find(&g,"Late Giant"));
    assert_eq!((late.power,late.toughness),(Some(12),Some(12)));
    assert!(late.keywords.is_empty());
    next_turn(&mut g);
    if name=="Rush of Battle" {assert!(!g.card_view(elf).keywords.contains(&Keyword::Lifelink));}
    if name=="Vampiric Fury" {
        let v=g.card_view(find(&g,"Barony Vampire"));
        assert_eq!(v.power,Some(3));
        assert!(!v.keywords.contains(&Keyword::FirstStrike));
    }
    for id in [mine,flash,other] {
        let v=g.card_view(id);
        if let Some(k)=&granted {assert!(!v.keywords.contains(k),"{name}");}
        if name=="Dirge of Dread"{assert!(!v.keywords.contains(&Keyword::Fear));}
        let base=12+i32::from(name=="Duty Beyond Death" && id!=other);
        assert_eq!((v.power,v.toughness),(Some(base),Some(base)),"{name} cleanup");
        if name=="Triumph of the Hordes" {assert!(!v.keywords.contains(&Keyword::Infect));}
        assert!(!v.keywords.contains(&Keyword::Trample) && !v.keywords.contains(&Keyword::Indestructible));
        assert!(!g.cant_block(id));
    }
    assert_eq!(g.obj(other).tapped,matches!(name,"Misstep"|"Exhaustion"));
}

fn peak_group(db: &mut mtg_engine::CardDb, name: &str) {
    use mtg_engine::card::Keyword::Flying;
    if name == "Wind Shear" {
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name],"battlefield":["Forest","Forest","Forest","Sky Giant","Wind Drake","Early Giant"],"library":["Island"]},
            {"library":["Plains"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &spec).unwrap();
        let air = find(&g, "Sky Giant");
        let other = find(&g, "Wind Drake");
        let ground = find(&g, "Early Giant");
        while !matches!(g.pending(), Decision::DeclareAttackers { .. }) { pass(&mut g); }
        g.submit(A, Action::DeclareAttackers { attackers: vec![
            (air, Target::Player(B)), (ground, Target::Player(B))
        ] }).unwrap();
        g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
        resolve(&mut g);
        assert_eq!((g.card_view(air).power, g.card_view(air).toughness), (Some(2), Some(2)));
        assert!(!g.card_view(air).keywords.contains(&Flying));
        assert_eq!(g.card_view(ground).power, Some(12));
        assert!(g.card_view(other).keywords.contains(&Flying));
        assert_eq!(g.card_view(other).power, Some(2));
        next_turn(&mut g);
        assert_eq!((g.card_view(air).power, g.card_view(air).toughness), (Some(4), Some(4)));
        assert!(g.card_view(air).keywords.contains(&Flying));
        return;
    }
    for (lands, own, enemy) in [
        (["Island", "Wastes", "Wastes"], 12, 11),
        (["Mountain", "Wastes", "Wastes"], 13, 12),
        (["Island", "Mountain", "Wastes"], 13, 11),
    ] {
        let mut field = lands.to_vec();
        field.push("Early Giant");
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name,"Flash Giant","Late Giant"],"battlefield":field,"library":["Forest"]},
            {"battlefield":["Opposing Giant"],"library":["Plains"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &spec).unwrap();
        g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
        g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
        resolve(&mut g);
        resolve(&mut g);
        g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
        resolve(&mut g);
        for (card, power) in [("Early Giant", own), ("Flash Giant", own),
                              ("Late Giant", 12), ("Opposing Giant", enemy)] {
            assert_eq!(g.card_view(find(&g, card)).power, Some(power), "{lands:?} {card}");
        }
        next_turn(&mut g);
        for card in ["Early Giant", "Flash Giant", "Late Giant", "Opposing Giant"] {
            assert_eq!(g.card_view(find(&g, card)).power, Some(12));
        }
    }
}

#[test]
fn groups_lock_on_resolution_and_expire() {
    let mut db = catalog_db(&[
        "Name:Early Giant\nManaCost:9\nTypes:Creature Giant\nPT:12/12\nK:Shroud",
        "Name:Flash Giant\nManaCost:0\nTypes:Creature Giant\nPT:12/12\nK:Flash",
        "Name:Late Giant\nManaCost:0\nTypes:Creature Giant\nPT:12/12",
        "Name:Opposing Giant\nManaCost:9\nTypes:Creature Giant\nPT:12/12",
        "Name:Sky Giant\nManaCost:6\nTypes:Creature Giant\nPT:4/4\nK:Flying",
    ]);
    let mut count = 0;
    for p in CARDS.iter().filter(|p| p.face_script(false).contains("A:SP$ PumpAll ")) {
        // The batch scenarios supply each spell's actual conditions, extra costs and targets.
        if matches!(p.name, "Chance for Glory" | "Dominaria's Judgment" | "Everybody Lives!"
            | "Full Steam Ahead" | "Golden Demise" | "Massacre" | "Noxious Assault"
            | "Ritual of Hope" | "Ruinous Waterbending" | "Sandman's Quicksand" | "Valley Rally") {
            crate::spire_tests::verify(p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if matches!(p.name, "Unnerving Assault" | "Wind Shear") {
            peak_group(&mut db, p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        // These fixtures include the correct timing, special costs, targets,
        // controller and delayed effects for each kind of group modifier.
        if matches!(p.name, "Bold Defense" | "Cloudkill" | "Cry of the Carnarium"
            | "Ego Erasure" | "Feed the Bog" | "Festering March"
            | "Kytheon's Tactics" | "Lethargy Trap" | "Roar of Jukai"
            | "Root Manipulation" | "Surge of Salvation" | "Swarm Surge"
            | "Take to the Streets" | "Unbreakable Formation" | "Vivien's Stampede"
            | "Warrior's Stand" | "Yuan-Ti Scaleshield" | "Zealous Display") {
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if matches!(p.name,"Dark Triumph" | "Mycoid Resurrection" | "Flaying Tendrils" | "Ramosian Rally" | "The Destruction of Praxis" | "Treetop Defense" | "Ultimate Magic: Holy") {
            crate::field_tests::verify(p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.name == "Tears of Rage" {
            ridge::verify(p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="play_entry") {
            if !aurora_scope::verify(p.name) { play_entry_group(&mut db,p); }
            support::record(p.name);count+=1;continue;
        }
        if component_cases::verify(&mut db,p) {
            support::record(p.name);
            count+=1;
            continue;
        }
        if let Some(route)=quantity::path(p) {
            quantity::verify(&mut db,p,route);
            support::record(p.name);
            count+=1;
            continue;
        }
        let name = p.name;
        let printed = p.script.split_once("Oracle:").unwrap().1;
        let rule = if printed.starts_with("Cascade") || printed.starts_with("Convoke") || printed.starts_with("Affinity for ") {
            printed.split_once("\\n").unwrap().1
        } else {
            printed
        }
        .split(" (")
        .next()
        .unwrap()
        .trim()
        .to_lowercase();
        // Giants here are colorless, the Lions are white, and nobody is in combat.
        // catalog_modular also checks the positive cases with real attackers and blockers.
        let scope = p.chain.and_then(|c| match (c.event, c.target) {
            ("combat_window", _) => Some(c.ops[0].0),
            ("scenarios171",_) if rule.starts_with("attacking creatures ")=>Some("attacking"),
            ("scenarios171",_) if rule.starts_with("blocking creatures ")=>Some("blocking"),
            ("pairs167","spell") if c.ops[0].0=="group" => Some(if name=="Pursue Glory"{"attacking"}else{"YouCtrl"}),
            ("flashback_spell", "rally_attacking") => {
                assert!(rule.starts_with("attacking creatures get "), "{name}");
                Some("attacking")
            }
            ("flashback_spell", "rally_own") => {
                assert!(rule.starts_with("creatures you control get "), "{name}");
                Some("YouCtrl")
            }
            _ => None,
        });
        let (mine, theirs, lions_a, lions_b) = match scope {
            Some("attacking" | "blocking" | "Black") => (false, false, false, false),
            Some("YouCtrl") => (true, false, true, false),
            Some("White+YouCtrl") => (false, false, true, false),
            Some("White") => (false, false, true, true),
            Some("nonWhite") => (true, true, false, false),
            Some("nonBlack" | "nonArtifact" | "nonElf") => (true, true, true, true),
            Some(other) => panic!("unsupported scope {other}"),
            None => {
                let mine = rule.contains("creatures you control") || rule.starts_with("all creatures");
                let theirs = rule.contains("creatures your opponents control") || rule.starts_with("all creatures");
                assert!(mine || theirs, "{name}");
                (mine, theirs, mine, theirs)
            }
        };
        let delta = rule.split_once(" get ").map_or([0, 0], |(_, rest)| {
            let (a, d) = rest
                .split_whitespace()
                .next()
                .unwrap()
                .split_once('/')
                .unwrap();
            [a.parse::<i32>().unwrap(), d.parse::<i32>().unwrap()]
        });
        let declared = if p.chain.is_some_and(|c| c.event=="scenarios171") {
            match name {
                "Warlord's Fury"|"Crash Through"=>[0,0], "Uncomfortable Chill"=>[-2,0], "Blinding Spray"=>[-4,0],
                "Ambush"|"Headlong Rush"=>[0,0], "Rally the Forces"=>[1,0],
                "Great Teacher's Decree"=>[2,1], "Drown in Sorrow"=>[-2,-2], "Artifist Acumen"=>[0,0],
                _=>panic!("Unreviewed group spell {name}"),
            }
        }else if name=="Biting Rain"{[-2,-2]}else if name=="Violent Outburst"{[1,0]}else if name=="Marshaling Cry"{[1,1]}else if p.chain.is_some_and(|c|c.target=="RallyUntap") {
            match name { "War Flare"=>[2,1], "Rallying Roar"=>[1,1], "Rally to Battle"=>[1,3], _=>unreachable!() }
        } else if scope.is_some() {
            let (_, x, y) = p.chain.unwrap().ops[0];
            [x, y]
        } else if let Some(c) = p.chain {
            assert!(c.target.starts_with("Group:") && c.event == "target_spell");
            c.ops.iter().find(|o|o.0 == "Pump").map_or([0,0], |o| [o.1,o.2])
        } else {
            p.pump.unwrap().delta
        };
        assert_eq!(declared, delta, "{name}");
        let mut field = vec!["Early Giant", "Savannah Lions"];
        for symbol in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
            field.extend(match symbol {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            });
        }
        // Only the friendly Savannah Lions reduces the generic part of this spell.
        if p.script.contains("K:Affinity:Cat") {
            assert_eq!(field.remove(2),"Forest");
        }
        let state = serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":[name,"Flash Giant","Late Giant"],"library":["Forest","Forest"]},
            {"battlefield":["Opposing Giant","Savannah Lions"],"library":["Island","Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let lions: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| g.obj(id).card.name == "Savannah Lions")
            .collect();
        let cast = Action::cast(g.player(A).hand[0], vec![]);
        let mut poor = g.clone();
        let mana = field.len() - 2;
        let land = find(&g, field[2]);
        exhaust_convoke(&mut poor, p.script);
        std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
        assert!(
            poor.check_action(A, &cast).is_err(),
            "{name}: insufficient mana"
        );
        g.submit(A, cast).unwrap();
        assert_eq!(
            g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
            mana,
            "{name}"
        );
        assert!(g.stack[0].targets.iter().flatten().next().is_none());
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        resolve(&mut g);
        let giants = [
            (find(&g, "Early Giant"), mine),
            (find(&g, "Flash Giant"), mine),
            (find(&g, "Opposing Giant"), theirs),
        ];
        let original = giants.map(|(id, _)| g.card_view(id));
        assert!(original
            .iter()
            .all(|v| v.power == Some(12) && v.toughness == Some(12)));
        if name=="Violent Outburst" {assert_eq!(g.stack.len(),2);resolve(&mut g);}
        resolve(&mut g);
        if name=="Drown in Sorrow" {
            let Decision::Arrange{player:A,purpose:mtg_engine::decision::Purpose::Scry,cards,..}=g.pending()
                else{panic!("missing scry after group modifier")};
            assert_eq!(cards.len(),1);
            g.submit(A,Action::Arrange{piles:vec![cards,vec![]]}).unwrap();
        }
        assert!(g.stack.is_empty());
        for &id in &lions {
            let affected = if g.obj(id).owner == A { lions_a } else { lions_b };
            assert_eq!(
                g.battlefield.contains(&id),
                !(affected && delta[1] < 0),
                "{name} state action"
            );
        }
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        resolve(&mut g);
        let late = g.card_view(find(&g, "Late Giant"));
        assert_eq!(
            (late.power, late.toughness),
            (Some(12), Some(12)),
            "{name} late"
        );
        assert!(late.keywords.is_empty(), "{name} late keywords");
        for (i, (id, affected)) in giants.into_iter().enumerate() {
            let v = g.card_view(id);
            let [a, d] = if affected { delta } else { [0, 0] };
            assert_eq!(
                (v.power, v.toughness),
                (Some(12 + a), Some(12 + d)),
                "{name} {i}"
            );
            let mut expected = original[i]
                .keywords
                .iter()
                .map(|k| format!("{k:?}").to_lowercase())
                .collect::<std::collections::BTreeSet<_>>();
            if affected {
                if let Some((_, rest)) = rule.split_once(" gain ") {
                    let names = rest
                        .split(" until")
                        .next()
                        .unwrap()
                        .trim_end_matches('.')
                        .replace(", and ", ", ")
                        .replace(" and ", ", ");
                    expected.extend(names.split(", ").map(|s| s.replace(' ', "")));
                }
            }
            assert_eq!(
                v.keywords
                    .iter()
                    .map(|k| format!("{k:?}").to_lowercase())
                    .collect::<std::collections::BTreeSet<_>>(),
                expected,
                "{name} {i}"
            );
        }
        next_turn(&mut g);
        for (i, (id, _)) in giants.into_iter().enumerate() {
            let v = g.card_view(id);
            assert_eq!(
                (v.power, v.toughness),
                (Some(12), Some(12)),
                "{name} cleanup"
            );
            assert_eq!(v.keywords, original[i].keywords, "{name} cleanup");
        }
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
}

fn attack(g: &mut Game, id: ObjectId) {
    for _ in 0..20 {
        if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            return;
        }
        pass(g);
    }
    panic!("no attack step")
}
#[test]
fn every_temporary_modifier() {
    assert!(check_modifiers(false) >= 318);
}

#[test]
fn permanent_counters() {
    let mut scaled = catalog_db(&[]);
    for card in CARDS {
        if let Some(route)=quantity::path(card).filter(|r|r.contains(":cast.counter.")){
            quantity::verify(&mut scaled,card,route);
            support::record(card.name);
        }
    }
    assert!(check_modifiers(true) >= 14);
    let mut ranged = catalog_db(&[]);
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c|
        c.event=="range_spell" && c.ops[1].0=="PutCounter")) {
        let st = serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":["Runeclaw Bear","Runeclaw Bear","Runeclaw Bear","Plains","Forest","Forest"],
             "hand":[p.name],"library":["Island"]},{"library":["Plains"]}],
             "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut ranged, &st).unwrap();
        let ids:Vec<_>=g.battlefield.iter().copied().filter(|&i|g.obj(i).card.name=="Runeclaw Bear").collect();
        assert_eq!(ids.len(),3);
        g.submit(A,Action::cast(g.player(A).hand[0], ids[..2].iter().copied().map(Target::Object).collect())).unwrap();
        resolve(&mut g);
        next_turn(&mut g);
        for (idx,&id) in ids.iter().enumerate() {
            assert_eq!(g.card_view(id).power,Some(if idx==2 {2} else {3}));
        }
        support::record(p.name);
    }
    // These scripts are chains, not single pump profiles. Check that their
    // counter bonuses survive cleanup separately from temporary keywords.
    let mut db = catalog_db(&["Name:Counter Test Bear\nManaCost:2\nTypes:Creature Bear\nPT:2/2"]);
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c|
        c.event=="flashback_spell" && c.target.starts_with("battle_")) && p.script.contains("A:SP$ PutCounter ")) {
        let st = serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":["Counter Test Bear","Plains","Forest","Mountain","Island"],
             "hand":[p.name],"library":["Island"]},{"library":["Plains"]}],
             "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &st).unwrap();
        let id = find(&g, "Counter Test Bear");
        let mut cast = Action::cast(g.player(A).hand[0], vec![Target::Object(id)]);
        if p.chain.unwrap().target=="battle_winter" {
            if let Action::Cast { choices, .. } = &mut cast { choices.targets.push(vec![]); }
        }
        g.submit(A,cast).unwrap();
        resolve(&mut g);
        next_turn(&mut g);
        let amount = match p.chain.unwrap().target {
            "battle_dominance" | "battle_ignition" => 2,
            "battle_predict" | "battle_glory" | "battle_winter" | "battle_travel" => 1,
            other => panic!("unchecked permanent counters {other}"),
        };
        assert_eq!(g.obj(id).counters.get(&mtg_engine::card::CounterKind::P1P1),Some(&amount), "{}",p.name);
        assert_eq!(g.card_view(id).power,Some(2+amount));
    }
}

#[test]
fn opposing_counters_cancel_and_zero_toughness_bypasses_indestructible() {
    use mtg_engine::card::CounterKind::{M1M1, P1P1};
    let mut db = catalog_db(&["Name:Trial Construct\nManaCost:4\nTypes:Artifact Creature Construct\nPT:3/3\nK:Indestructible"]);
    for (field, survivors) in [("Serra Angel", true), ("Trial Construct", false)] {
        let state = serde_json::from_value(json!({"name":field,"players":[
            {"battlefield":["Forest","Swamp","Swamp","Swamp",field],"hand":["Battlegrowth","Blight Rot"],"library":["Plains"]},
            {"library":["Island"]}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let id = find(&g, field);
        for i in 0..2 {
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
            )
            .unwrap();
            resolve(&mut g);
            if i == 0 {
                assert_eq!(g.obj(id).counters.get(&P1P1), Some(&1));
            }
        }
        assert_eq!(g.battlefield.contains(&id), survivors);
        if survivors {
            assert!(!g.obj(id).counters.contains_key(&P1P1));
            assert_eq!(g.obj(id).counters.get(&M1M1), Some(&3));
            assert_eq!(g.card_view(id).toughness, Some(1));
        } else {
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&c| g.obj(c).moved_from == Some(id)));
        }
    }
}

fn check_modifiers(permanent: bool) -> usize {
    let mut db = catalog_db(&[
        "Name:Test Giant\nManaCost:9\nTypes:Creature Giant\nPT:12/12",
        "Name:Test Dragon\nManaCost:9\nTypes:Creature Dragon\nPT:10/10",
    ]);
    let mut count = 0;
    for p in CARDS {
        let Some(spec) = p.pump.filter(|_| !p.script.contains("A:SP$ PumpAll ")) else {
            continue;
        };
        if p.script.contains("$ PutCounter ") != permanent {
            continue;
        }
        let name = p.name;
        let printed = p.script.split_once("Oracle:").unwrap().1;
        let text = printed
            .split("\\n")
            .find(|l| {
                l.contains(if permanent {
                    " counter"
                } else {
                    "until end of turn"
                })
            })
            .unwrap()
            .to_lowercase();
        let atk = text.starts_with("whenever this creature attacks, ");
        let ability = text.starts_with('{');
        let targeted = text.contains("target creature");
        let mut field = vec!["Test Giant", "Runeclaw Bear"];
        let cost = if ability {
            text.split_once(':').unwrap().0.to_uppercase()
        } else {
            p.script
                .lines()
                .nth(1)
                .unwrap()
                .strip_prefix("ManaCost:")
                .unwrap()
                .split_whitespace()
                .map(|m| format!("{{{m}}}"))
                .collect::<String>()
        };
        let lands: Vec<_> = cost
            .split(['{', '}'])
            .filter(|m| !m.is_empty() && *m != ", ")
            .flat_map(|m| match m {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                "T" => vec![],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        if atk || ability {
            field.push(name);
        }
        if !atk {
            field.extend(&lands);
        }
        let limited = text.ends_with("activate only once each turn.");
        if limited {
            field.extend(&lands);
        }
        let hand = if atk || ability { vec![] } else { vec![name] };
        let state=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":hand,"library":vec!["Plains";6]},
            {"battlefield":["Test Dragon","Island"],"hand":["Unsummon"],"library":vec!["Island";6]}],
            "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let source = if atk || ability {
            find(&g, name)
        } else {
            g.player(A).hand[0]
        };
        let dest = if !targeted {
            source
        } else if text.contains("an opponent controls") {
            find(&g, "Test Dragon")
        } else {
            find(&g, "Test Giant")
        };
        let candidates = if targeted {
            g.battlefield
                .iter()
                .copied()
                .filter(|&id| {
                    g.is_creature(id)
                        && (!text.contains("another target") || id != source)
                        && (!text.contains("you control") || g.obj(id).controller == A)
                        && (!text.contains("an opponent controls") || g.obj(id).controller == B)
                })
                .map(Target::Object)
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let orig = g.card_view(dest);
        assert_eq!(
            (spec.attack, !spec.cost.is_empty(), spec.targeted),
            (atk, ability, targeted),
            "{name}"
        );
        if atk {
            attack(&mut g, source);
            if let Decision::PickTargets {
                options,
                min: 1,
                max: 1,
                ..
            } = g.pending()
            {
                assert_eq!(options.len(), candidates.len(), "{name}");
                assert!(options.iter().all(|t| candidates.contains(t)), "{name}");
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![Target::Object(dest)],
                    },
                )
                .unwrap();
            } else if targeted {
                assert_eq!(candidates.len(), 1, "{name} {:?}", g.pending());
            }
        } else {
            let actions = g.legal_actions_of_card(A, source);
            let mut targets: Vec<Target> = vec![];
            let mut choice = None;
            for action in actions {
                let ts = match &action {
                    Action::Cast { choices, .. } if !ability => &choices.targets,
                    Action::Activate { choices, .. } if ability => &choices.targets,
                    _ => continue,
                };
                let selected = ts.iter().flatten().copied().collect::<Vec<_>>();
                targets.extend(&selected);
                if selected
                    == if targeted {
                        vec![Target::Object(dest)]
                    } else {
                        vec![]
                    }
                {
                    choice = Some(action);
                }
            }
            assert_eq!(
                targets.len(),
                candidates.len(),
                "{name} {targets:?} {candidates:?}"
            );
            assert!(
                targets.iter().all(|t: &Target| candidates.contains(t)),
                "{name}"
            );
            let choice = choice.unwrap_or_else(|| panic!("no {name} action"));
            if cost.contains("{T}") {
                let mut tapped = g.clone();
                std::sync::Arc::make_mut(&mut tapped.objects[source.0 as usize]).tapped = true;
                assert!(
                    tapped.check_action(A, &choice).is_err(),
                    "{name} already tapped"
                );
            }
            if !lands.is_empty() && !limited {
                let mut poor = g.clone();
                let land = find(&poor, lands[0]);
                exhaust_convoke(&mut poor, p.script);
                std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
                assert!(
                    poor.check_action(A, &choice).is_err(),
                    "{name} without enough mana"
                );
            }
            g.submit(A, choice.clone())
                .unwrap_or_else(|e| panic!("{name} {e}"));
            if cost.contains("{T}") {
                assert!(g.obj(source).tapped, "{name}")
            }
            if limited {
                assert!(g.check_action(A, &choice).is_err(), "{name} once per turn");
            }
        }
        assert_eq!(g.stack.len(), 1, "{name} {:?}", g.pending());
        if targeted {
            assert!(
                g.stack[0]
                    .targets
                    .iter()
                    .flatten()
                    .any(|&t| t == Target::Object(dest)),
                "{name}"
            )
        }
        assert_eq!(
            g.card_view(dest).power,
            orig.power,
            "{name} before resolution"
        );
        if targeted {
            let mut gone = g.clone();
            pass(&mut gone);
            gone.submit(
                B,
                Action::cast(gone.player(B).hand[0], vec![Target::Object(dest)]),
            )
            .unwrap();
            resolve(&mut gone);
            assert!(!gone.battlefield.contains(&dest));
            if !gone.stack.is_empty() {
                resolve(&mut gone)
            }
            assert!(gone.stack.is_empty(), "{name} lost target");
        }
        resolve(&mut g);
        if permanent {
            let base = (orig.power.unwrap(), orig.toughness.unwrap());
            let change = put_counter::verify(&g, dest, base, &text, name);
            assert_eq!(spec.delta, [change; 2], "{name}");
            next_turn(&mut g);
            put_counter::verify(&g, dest, base, &text, name);
            support::record(name);
            count += 1;
            continue;
        }
        let [mut a, mut d] = [0, 0];
        if let Some((_, s)) = text.split_once("gets ") {
            let (x, y) = s
                .split_whitespace()
                .next()
                .unwrap()
                .split_once('/')
                .unwrap();
            a = x.parse::<i32>().unwrap();
            d = y.parse::<i32>().unwrap();
        }
        assert_eq!(spec.delta, [a, d], "{name}");
        assert!(g.battlefield.contains(&dest), "{name} died");
        let after = g.card_view(dest);
        assert_eq!(after.power, Some(orig.power.unwrap() + a), "{name}");
        assert_eq!(after.toughness, Some(orig.toughness.unwrap() + d), "{name}");
        if let Some((_, s)) = text.split_once("gains ") {
            for kw in s.split_once(" until").unwrap().0.split(" and ") {
                assert!(
                    after
                        .keywords
                        .iter()
                        .any(|k| format!("{k:?}").to_lowercase() == kw.replace(' ', "")),
                    "{name}: {kw} {:?}",
                    after.keywords
                );
            }
        }
        next_turn(&mut g);
        let end = g.card_view(dest);
        assert_eq!(
            (end.power, end.toughness, end.keywords),
            (orig.power, orig.toughness, orig.keywords),
            "{name} after cleanup"
        );
        support::record(name);
        count += 1;
    }
    println!("modifiers checked {count}, permanent={permanent}");
    count
}
