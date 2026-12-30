mod support;
#[path = "support/evasion199.rs"]
mod evasion199;
#[path = "support/evasion200.rs"]
mod evasion200;
#[path = "support/aura_evasion.rs"]
mod aura_evasion;

use mtg_engine::{scenario, Action, CardDb, Game, ObjectId, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;

fn setup(db: &mut CardDb, own: &[&str], enemy: &[&str]) -> Game {
    let s = serde_json::from_value(json!({"name":"restrictions","players":[
        {"battlefield":own,"hand":["Shock"],"library":["Island","Island"]},
        {"battlefield":enemy,"library":["Island","Island"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    scenario::build(db, &s).unwrap()
}

fn id(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&o| g.obj(o).def.name == name)
        .expect(name)
}

#[test]
fn printed_block_limits_apply_in_the_right_direction() {
    let mut db = catalog_db(&[
        "Name:Test Ox\nManaCost:1\nTypes:Creature Ox\nPT:2/2",
        "Name:Test Legend\nManaCost:1\nTypes:Legendary Creature Human\nPT:2/2",
        "Name:Test Ashiok\nManaCost:1\nTypes:Legendary Planeswalker Ashiok\nLoyalty:3",
        "Name:Test Vehicle\nManaCost:2\nTypes:Artifact Creature Vehicle\nPT:3/3",
        "Name:Trial Saproling\nManaCost:1\nTypes:Creature Saproling\nPT:1/1",
        "Name:Test Spirit\nManaCost:W\nTypes:Creature Spirit\nPT:1/1",
        "Name:Test Scion\nManaCost:1\nTypes:Creature Eldrazi Scion\nPT:1/1",
        "Name:Small\nManaCost:G\nTypes:Creature Human\nPT:1/1",
        "Name:Medium\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2",
        "Name:Large\nManaCost:2 G\nTypes:Creature Dinosaur\nPT:3/3",
        "Name:Huge\nManaCost:3 G\nTypes:Creature Beast\nPT:4/4",
        "Name:Brick\nManaCost:1 R\nTypes:Creature Wall\nPT:1/4",
        "Name:Metal\nManaCost:2\nTypes:Artifact Creature Golem\nPT:2/2",
        "Name:White\nManaCost:W\nTypes:Creature Soldier\nPT:1/1",
        "Name:Black\nManaCost:B\nTypes:Creature Zombie\nPT:1/1",
        "Name:Red\nManaCost:R\nTypes:Creature Goblin\nPT:1/1",
        "Name:Air\nManaCost:U\nTypes:Creature Bird\nPT:1/1\nK:Flying",
        "Name:Reach\nManaCost:G\nTypes:Creature Spider\nPT:1/1\nK:Reach",
        "Name:Guard\nManaCost:1\nTypes:Creature Soldier\nPT:1/3\nK:Defender",
        "Name:Test Jace\nManaCost:2 U\nTypes:Legendary Planeswalker Jace\nLoyalty:4",
        "Name:Test Spacecraft\nManaCost:2\nTypes:Artifact Spacecraft",
        "Name:Glimmer test\nManaCost:2\nTypes:Creature Glimmer\nPT:2/2",
        "Name:Soldier test\nManaCost:2\nTypes:Creature Soldier\nPT:2/2",
    ]);
    let others = [
        "Small", "Medium", "Large", "Huge", "Brick", "Metal", "White", "Black", "Red", "Air",
        "Reach",
    ];
    let mut failures = vec![];
    for p in CARDS {
        if matches!(p.name,"A-Kargan Intimidator"|"A-Futurist Operative") {
            crate::catalog_combat::eclipse::alchemy(&mut db,p.name);
            support::record(p.name);
            continue;
        }
        if p.name == "Shadowheart, Sharran Cleric" {
            // Only the green specialization excludes blockers of power 2 or less.
            for payment in [None, Some("Forest"), Some("Island")] {
                let state = serde_json::from_value(json!({"name":"specialize blocker threshold","players":[
                    {"battlefield":[p.name,"Swamp","Swamp"],"hand":[payment.unwrap_or("Forest")],"library":["Island","Island"]},
                    {"life":13,"battlefield":others,"library":["Island","Island"]}],
                    "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
                let mut g = scenario::build(&mut db,&state).unwrap();
                let actor = PlayerId(0);
                let source = id(&g, p.name);
                if payment.is_some() {
                    let discard = vec![g.player(actor).hand[0]];
                    g.submit(actor, Action::Activate {
                        source, index:0, choices:mtg_engine::Choices { discard, ..Default::default() }
                    }).unwrap();
                }
                for _ in 0..48 {
                    if matches!(g.pending(),mtg_engine::Decision::DeclareAttackers{..}) { break; }
                    let (who,a)=scenario::default_answer(&g).unwrap();
                    g.submit(who,a).unwrap();
                }
                g.submit(actor, Action::DeclareAttackers {
                    attackers:vec![(source,Target::Player(PlayerId(1)))]
                }).unwrap();
                for blocker in ["Small","Medium","Large","Huge"] {
                    let expected = payment != Some("Forest") || matches!(blocker, "Large"|"Huge");
                    assert_eq!(g.can_block(id(&g,blocker),source),expected,"{payment:?} {blocker}");
                }
            }
            support::record(p.name);
            continue;
        }
        if p.name == "Imoen, Trickster Friend" {
            let mut g = setup(&mut db, &[p.name, "Memnite"], &others);
            let imoen = id(&g,p.name);
            let mate = id(&g,"Memnite");
            for _ in 0..48 {
                if matches!(g.pending(),mtg_engine::Decision::DeclareAttackers{..}) { break; }
                let (who,a)=scenario::default_answer(&g).unwrap();
                g.submit(who,a).unwrap();
            }
            for alone in [true,false] {
                let mut branch = g.clone();
                let mut attackers = vec![(imoen,Target::Player(PlayerId(1)))];
                if !alone { attackers.push((mate,Target::Player(PlayerId(1)))); }
                branch.submit(PlayerId(0),Action::DeclareAttackers{attackers}).unwrap();
                for name in others {
                    assert_eq!(branch.can_block(id(&g,name),imoen), !alone, "{name}");
                }
            }
            support::record(p.name);
            continue;
        }
        if crate::catalog_combat::eclipse::dfc(p) {
            if p.face_script(false).contains("S:Mode$ CantBlockBy ") {
                let mut g=setup(&mut db,&[p.name,"Memnite"],&["Small","Huge"]);
                let source=id(&g,p.name);
                for _ in 0..48 {
                    if matches!(g.pending(),mtg_engine::Decision::DeclareAttackers{..}) { break; }
                    let(who,a)=scenario::default_answer(&g).unwrap();
                    g.submit(who,a).unwrap();
                }
                for alone in [true,false] {
                    let mut branch=g.clone();
                    let mut attackers=vec![(source,Target::Player(PlayerId(1)))];
                    if !alone { attackers.push((id(&g,"Memnite"),Target::Player(PlayerId(1)))); }
                    branch.submit(PlayerId(0),Action::DeclareAttackers{attackers}).unwrap();
                    // A lone unblockable attacker can skip the blocker decision.
                    let group_only=matches!(p.name,"Gutter Skulker"|"A-Gutter Skulker") && !alone;
                    assert_eq!(branch.can_block(id(&g,"Small"),source),group_only,"{}",p.name);
                    assert_eq!(branch.can_block(id(&g,"Huge"),source),group_only || p.name=="Shrill Howler","{}",p.name);
                }
                support::record(p.name);
            }
            continue;
        }
        // Block legality here varies with the level counter. mosaic_levels
        // submits blocks before and after each threshold, including black blockers.
        if matches!(p.name, "Hada Spy Patrol" | "Zulaport Enforcer") {continue;}
        if crate::catalog_combat::crest217::evasion(&mut db,p.name) {
            support::record(p.name);
            continue;
        }
        if crate::peak_tests::contains(p.name) && crate::catalog_combat::peak::evasion(&mut db,p.name) {
            support::record(p.name);
            continue;
        }
        // Check restrictions with the corresponding equipped, enchanted, or counters-bearing host.
        if matches!(p.name,
            "Frost Fair Lure Fish"
                | "Futurist Operative"
                | "Gríma, Saruman's Footman"
                | "Jasmine Boreal of the Seven"
                | "Kithkin Armor"
                | "Technodrome"
                | "Topiary Stomper"
        ) {
            crate::mesa_tests::trigger::supplement(&mut db, p.name);
            support::record(p.name);
            continue;
        }
        if matches!(p.name,
            "Artifact Ward"
                | "Expedition Lookout"
                | "Ichor Synthesizer"
                | "Nightwhorl Hermit"
                | "Wrecking Ball Arm"
        ) {
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        if p.script.contains("S:Mode$ CantBlockBy | ValidAttacker$ Creature.EnchantedBy | Description$ Enchanted creature can't be blocked.") {
            aura_evasion::check(&mut db, p.name, false);
            support::record(p.name);
            continue;
        }
        if !p.before_specialization().contains("S:Mode$ CantBlockBy ") {
            continue;
        }
        if matches!(p.name, "Elusive Otter" | "Sword Coast Serpent") {
            let mut g = setup(&mut db, &[p.name,"Mountain"], &["Small","Medium"]);
            let (a,b) = (PlayerId(0),PlayerId(1));
            let (source,small,medium) = (id(&g,p.name),id(&g,"Small"),id(&g,"Medium"));
            assert!(g.can_block(small,source) && g.can_block(medium,source));
            g.submit(a,Action::cast(g.player(a).hand[0],vec![Target::Player(b)])).unwrap();
            for _ in 0..8 {
                if g.stack.is_empty() { break; }
                let (who,act) = scenario::default_answer(&g).unwrap();
                g.submit(who,act).unwrap();
            }
            assert!(g.stack.is_empty() && g.player(b).life == 18);
            let prowess = p.name == "Elusive Otter";
            assert_eq!(g.card_view(source).power,Some(if prowess {2} else {6}));
            assert!(!g.can_block(small,source));
            assert_eq!(g.can_block(medium,source),prowess);
            assert!(g.can_block(source,small));
            for _ in 0..80 {
                if g.active == b { break; }
                let (who,act) = scenario::default_answer(&g).unwrap();
                g.submit(who,act).unwrap();
            }
            assert_eq!(g.active,b);
            assert!(g.can_block(small,source) && g.can_block(medium,source));
            support::record(p.name);
            continue;
        }
        if matches!(p.name,
        "Blazing Torch" | "Delney, Streetwise Lookout" | "June, Bounty Hunter" |
        "Nahiri's Binding" | "Secret Tunnel" | "Steel of the Godhead" |
        "Storm, Windrider"
        ) {
            if matches!(p.name, "June, Bounty Hunter" | "Secret Tunnel") {
                let land = p.name == "Secret Tunnel";
                let mut g = scenario::build(&mut db, &serde_json::from_value(json!({
                    "name":p.name, "players":[
                        {"hand":[if land {"Animate Land"} else {"Divination"}],
                         "battlefield":[p.name,"Small","Forest","Island","Island"],"library":["Swamp","Mountain"]},
                        {"battlefield":["Medium"]}
                    ], "start":{"turn":2,"active":0,"phase":"main1"}
                })).unwrap()).unwrap();
                let (src, other, blocker) = (id(&g, p.name), id(&g, "Small"), id(&g, "Medium"));
                let (a,b) = (PlayerId(0), PlayerId(1));
                if land {
                    assert!(!g.is_creature(src));
                } else {
                    assert!(g.can_block(blocker, src));
                }
                let targets = if land { vec![Target::Object(src)] } else { vec![] };
                g.submit(a, Action::cast(g.player(a).hand[0], targets)).unwrap();
                for player in [a,b] { g.submit(player, Action::Pass).unwrap(); }
                assert!(g.is_creature(src) && !g.can_block(blocker, src), "{}", p.name);
                assert!(g.can_block(blocker, other));
            }
            crate::field_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        if p.name == "Become the Pilot" {
            let a = PlayerId(0);
            for own in [false, true] {
                let state = serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":["Medium","Island","Island","Forest","Forest","Forest"],"hand":[p.name]},
                    {"battlefield":["Metal","Large"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g = scenario::build(&mut db, &state).unwrap();
                let host = id(&g, if own {"Medium"} else {"Metal"});
                let blocker = id(&g,"Large");
                g.submit(a, Action::cast(g.player(a).hand[0], vec![Target::Object(host)])).unwrap();
                for s in [a, PlayerId(1)] { g.submit(s, Action::Pass).unwrap(); }
                let aura = id(&g,p.name);
                assert_eq!(g.obj(aura).attached_to,Some(host));
                assert_eq!(g.obj(host).controller,a);
                assert_eq!(g.can_block(blocker,host),!own);
                g.dev(mtg_engine::DevOp::Remove{card:aura}).unwrap();
                g.refresh();
                assert_eq!(g.obj(host).controller,if own {a} else {PlayerId(1)});
                if own {assert!(g.can_block(blocker,host));}
            }
            support::record(p.name);
            continue;
        }
        if p.name == "Observed Stasis" {
            let a = PlayerId(0);
            let state = serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":["Medium","Island","Island","Island","Island"],"hand":[p.name],"library":["Island","Island"]},
                {"battlefield":["Metal"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(&mut db,&state).unwrap();
            let (host, attacker) = (id(&g,"Metal"),id(&g,"Medium"));
            assert!(g.can_block(host,attacker));
            g.submit(a,Action::cast(g.player(a).hand[0],vec![Target::Object(host)])).unwrap();
            for _ in 0..12 {
                if !g.can_block(host,attacker) { break; }
                let (who,act)=scenario::default_answer(&g).unwrap();
                g.submit(who,act).unwrap();
            }
            assert_eq!(g.obj(id(&g,p.name)).attached_to,Some(host));
            assert!(!g.can_block(host,attacker));
            support::record(p.name);
            continue;
        }
        if p.name == "Mishra's Domination" {
            let a = PlayerId(0);
            for own in [false, true] {
                let state = serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":["Medium","Mountain","Forest"],"hand":[p.name]},
                    {"battlefield":["Metal"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g = scenario::build(&mut db, &state).unwrap();
                let (host, other) = if own { (id(&g,"Medium"), id(&g,"Metal")) }
                    else { (id(&g,"Metal"), id(&g,"Medium")) };
                assert!(g.can_block(host, other));
                g.submit(a, Action::cast(g.player(a).hand[0], vec![Target::Object(host)])).unwrap();
                for s in [a, PlayerId(1)] { g.submit(s, Action::Pass).unwrap(); }
                assert_eq!(g.obj(id(&g,p.name)).attached_to, Some(host));
                let expected = Some(if own { 4 } else { 2 });
                assert_eq!((g.card_view(host).power, g.card_view(host).toughness), (expected, expected));
                assert_eq!(g.can_block(host, other), own);
                assert!(g.can_block(other, host));
            }
            support::record(p.name);
            continue;
        }
        if p.name == "Training Drone" {
            let a = PlayerId(0);
            let mut g = setup(&mut db, &[p.name, "Small", "Darksteel Axe", "Forest", "Forest"], &["Medium"]);
            let (drone, axe, other) = (id(&g,p.name), id(&g,"Darksteel Axe"), id(&g,"Medium"));
            for equipped in [false, true] {
                if equipped {
                    let act = g.legal_actions_of_card(a,axe).into_iter().find(|v|
                        matches!(v,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(drone)]])).unwrap();
                    g.submit(a,act).unwrap();
                    for s in [a, PlayerId(1)] { g.submit(s, Action::Pass).unwrap(); }
                    assert_eq!(g.obj(axe).attached_to, Some(drone));
                }
                assert_eq!(g.can_block(drone, other), equipped);
                assert!(g.can_block(other, drone));
                let mut trial = g.clone();
                for _ in 0..20 {
                    if matches!(trial.pending(), mtg_engine::Decision::DeclareAttackers{player,..} if player == a) { break; }
                    let (who, action) = scenario::default_answer(&trial).unwrap();
                    trial.submit(who, action).unwrap();
                }
                assert!(matches!(trial.pending(), mtg_engine::Decision::DeclareAttackers{player,..} if player == a));
                let attack = Action::DeclareAttackers{ attackers: vec![(drone,Target::Player(PlayerId(1)))] };
                assert_eq!(trial.submit(a,attack).is_ok(), equipped);
            }
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"Canopy Cover"|"Bilbo's Ring"|"My Precious") {
            granted_blocks(&mut db,p,&others);
            support::record(p.name);
            continue;
        }
        if matches!(p.name, "Locke, Treasure Hunter" | "Ghost of Ramirez DePietro" |
            "Nick Valentine, Private Eye" | "Ox Drover" | "The Balrog, Durin's Bane" |
            "The Mindskinner" | "War-Name Aspirant" | "Sandman, Shifting Scoundrel" |
            "Stature, Size Shifter" | "Rhonas the Indomitable" | "Swimmer in Nightmares" |
            "Cephalid Inkmage") {
            let defenders = ["Small","Medium","Large","Brick","Metal","Test Ox","Test Legend"];
            for enabled in [false,true] {
                let mut own = vec![p.name, "Forest"];
                if enabled {own.extend(["Huge","Test Ashiok"]);}
                let state = serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":own,"graveyard":vec!["Island";if enabled {7}else{6}]},
                    {"battlefield":defenders}],
                    "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g=scenario::build(&mut db,&state).unwrap();
                let x=id(&g,p.name);
                if enabled && p.name=="Stature, Size Shifter" {
                    g.dev(mtg_engine::DevOp::Counters{card:x,kind:mtg_engine::card::CounterKind::P1P1,delta:1}).unwrap();
                    assert_eq!(g.card_view(x).power,Some(2));
                }
                for name in defenders {
                    let other=id(&g,name);
                    let blocks=match p.name {
                        "Locke, Treasure Hunter"=>name!="Large",
                        "Ghost of Ramirez DePietro"=>!matches!(name,"Large"|"Brick"),
                        "Nick Valentine, Private Eye"=>name=="Metal",
                        "Ox Drover"=>name!="Test Ox",
                        "The Balrog, Durin's Bane"=>name=="Test Legend",
                        "The Mindskinner"=>false,
                        "War-Name Aspirant"=>!matches!(name,"Small"|"Brick"),
                        "Sandman, Shifting Scoundrel"=>name=="Large",
                        "Stature, Size Shifter"=>enabled,
                        "Rhonas the Indomitable"=>true,
                        "Cephalid Inkmage"|"Swimmer in Nightmares"=>!enabled,
                        _=>unreachable!()
                    };
                    assert_eq!(g.can_block(other,x),blocks,"{} blocked by {name}, condition={enabled}",p.name);
                    assert_eq!(g.can_block(x,other),p.name!="Rhonas the Indomitable"||enabled,
                               "{} blocking {name}, condition={enabled}",p.name);
                }
            }
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c|c.target.ends_with("200")) && evasion200::verify(&mut db,p.name) {
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c|c.target.ends_with("199")) {
            evasion199::verify(&mut db, p.name);
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"Invisibility"|"Tetsuko Umezawa, Fugitive") {
            let state=serde_json::from_value(json!({"name":p.name,"players":[
               {"battlefield":["Island","Island","Small","Large"],"hand":[p.name]},
               {"battlefield":["Brick","Medium"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let small=id(&g,"Small");let large=id(&g,"Large");let wall=id(&g,"Brick");let medium=id(&g,"Medium");
            let aura=p.name=="Invisibility";
            assert!(g.can_block(medium,small));
            g.submit(PlayerId(0),Action::cast(g.player(PlayerId(0)).hand[0],if aura{vec![Target::Object(small)]}else{vec![]})).unwrap();
            for s in [PlayerId(0),PlayerId(1)] {g.submit(s, Action::Pass).unwrap();}
            assert!(!g.can_block(medium,small));assert_eq!(g.can_block(wall,small),aura);
            assert!(g.can_block(wall,large)&&g.can_block(medium,large));
            support::record(p.name);
            continue;
        }
        if p.name=="Deepchannel Mentor" {
            let g=setup(&mut db,&[p.name,"Merfolk of the Pearl Trident","Small"],&["Medium","Air"]);
            let (mentor,blue,green)=(id(&g,p.name),id(&g,"Merfolk of the Pearl Trident"),id(&g,"Small"));
            let (blocker,flyer)=(id(&g,"Medium"),id(&g,"Air"));
            for other in [blocker,flyer] {
                assert!(!g.can_block(other,mentor) && !g.can_block(other,blue));
                assert!(g.can_block(other,green));
            }
            assert!(g.can_block(mentor,blocker));
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"Metathran Elite"|"Skarrgan Pit-Skulk") {
            let state=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Plains","Large"],"hand":["Holy Strength"]},
                {"battlefield":["Small","Medium"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let (this,large,small,medium)=(id(&g,p.name),id(&g,"Large"),id(&g,"Small"),id(&g,"Medium"));
            assert!(g.can_block(small,this) && g.can_block(medium,this));
            g.submit(PlayerId(0),Action::cast(g.player(PlayerId(0)).hand[0],vec![Target::Object(this)])).unwrap();
            for s in [PlayerId(0),PlayerId(1)] {g.submit(s,Action::Pass).unwrap();}
            assert_eq!(g.obj(id(&g,"Holy Strength")).attached_to,Some(this));
            assert!(!g.can_block(small,this));
            assert_eq!(g.can_block(medium,this),p.name=="Skarrgan Pit-Skulk");
            assert!(g.can_block(small,large) && g.can_block(this,small));
            support::record(p.name);
            continue;
        }
        if p.name=="Herald of Secret Streams" {
            let mut g=setup(&mut db,&[p.name,"Small"],&["Medium"]);
            let (x,y)=(id(&g,"Small"),id(&g,"Medium"));
            assert!(g.can_block(y,x));
            std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).counters.insert(mtg_engine::card::CounterKind::P1P1,1);
            assert!(!g.can_block(y,x));
            assert!(g.can_block(x,y));
            support::record(p.name);
            continue;
        }
        if matches!(p.name, "Neurok Spy" | "Bouncing Beebles" | "Scrapdiver Serpent" | "Bubbling Beebles") {
            for extra in ["Metal", "Glorious Anthem", "Huge"] {
                let mut g = setup(&mut db, &[p.name], &["Medium", extra]);
                while !matches!(g.pending(),mtg_engine::Decision::DeclareAttackers { .. }) {
                    let (who, act) = scenario::default_answer(&g).unwrap();
                    g.submit(who,act).unwrap();
                }
                g.submit(PlayerId(0),Action::DeclareAttackers{attackers:vec![(id(&g,p.name),Target::Player(PlayerId(1)))]}).unwrap();
                let enabled = if p.name == "Bubbling Beebles" {extra=="Glorious Anthem"} else {extra=="Metal"};
                assert_eq!(g.can_block(id(&g,"Medium"),id(&g,p.name)), !enabled, "{} vs {extra}",p.name);
            }
            support::record(p.name);
            continue;
        }
        if p.name == "Seeker" {
            let state=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":["Plains","Plains","Plains","Plains","Small"],"hand":[p.name]},
                {"battlefield":["Large","White","Metal"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let target=id(&g,"Small");
            g.submit(PlayerId(0),Action::cast(g.player(PlayerId(0)).hand[0],vec![Target::Object(target)])).unwrap();
            for who in [PlayerId(0),PlayerId(1)] {g.submit(who,Action::Pass).unwrap();}
            for body in ["Large","White","Metal"] {assert_eq!(g.can_block(id(&g,body),target),body!="Large");}
            support::record(p.name);
            continue;
        }
        if matches!(p.name, "Taoist Mystic" | "Zuo Ci, the Mocking Sage" | "Noggle Bandit") {
            for blocker in ["Wall of Wood", "Guan Yu, Sainted Warrior", "Large"] {
                let g=setup(&mut db,&[p.name],&[blocker]);
                let allowed=if p.name=="Noggle Bandit"{blocker=="Wall of Wood"}else{blocker!="Guan Yu, Sainted Warrior"};
                assert_eq!(g.can_block(id(&g,blocker),id(&g,p.name)),allowed, "{} {blocker}",p.name);
            }
            support::record(p.name);
            continue;
        }
        if p.name=="Way of the Thief" {
            for land in ["Plains","Azorius Guildgate"] {
                let spec=serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":["Small","Island","Island","Island","Island",land],"hand":[p.name]},
                    {"battlefield":["Medium","Azorius Guildgate"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g=scenario::build(&mut db,&spec).unwrap();
                let host=id(&g,"Small");
                let defender=id(&g,"Medium");
                assert!(g.can_block(defender,host));
                g.submit(PlayerId(0),Action::cast(g.player(PlayerId(0)).hand[0],vec![Target::Object(host)])).unwrap();
                for who in [PlayerId(0),PlayerId(1)] {g.submit(who,Action::Pass).unwrap();}
                assert_eq!(g.obj(id(&g,p.name)).attached_to,Some(host));
                assert_eq!(g.can_block(defender,host),land!="Azorius Guildgate");
            }
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"Pompous Gadabout"|"Rubblebelt Runner"|"Vindictive Mob") {
            let spec=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name]},
                {"battlefield":["Medium","Trial Saproling","Large","Plains","Plains","Plains"],"hand":["Ainok Tracker"]}],
                "start":{"turn":4,"active":1,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&spec).unwrap();
            let b=PlayerId(1);
            let morph=g.legal_actions_of_card(b,g.player(b).hand[0]).into_iter()
                .find(|a|matches!(a,Action::Cast{choices,..} if choices.face_down)).unwrap();
            g.submit(b,morph).unwrap();
            for who in [b,PlayerId(0)] {g.submit(who,Action::Pass).unwrap();}
            let face_down=*g.battlefield.iter().find(|&&id|g.is_face_down(id)).unwrap();
            let token=id(&g,"Large");
            std::sync::Arc::make_mut(&mut g.objects[token.0 as usize]).token=true;
            let x=id(&g,p.name);
            assert!(g.can_block(id(&g,"Medium"),x));
            assert_eq!(g.can_block(face_down,x),p.name!="Pompous Gadabout");
            assert_eq!(g.can_block(token,x),p.name!="Rubblebelt Runner");
            assert_eq!(g.can_block(id(&g,"Trial Saproling"),x),p.name!="Vindictive Mob");
            support::record(p.name);
            continue;
        }
        if p.name=="Field of Reality" {
            let state=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":["Small","Island","Island","Island"],"hand":[p.name]},
                {"battlefield":["Test Spirit","Medium"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let host=id(&g,"Small");
            assert!(g.can_block(id(&g,"Test Spirit"),host));
            g.submit(PlayerId(0),Action::cast(g.player(PlayerId(0)).hand[0],vec![Target::Object(host)])).unwrap();
            for who in [PlayerId(0),PlayerId(1)] {g.submit(who,Action::Pass).unwrap();}
            assert!(!g.can_block(id(&g,"Test Spirit"),host));
            assert!(g.can_block(id(&g,"Medium"),host));
            support::record(p.name);
            continue;
        }
        if p.name=="Hooded Horror" {
            for own in [vec![p.name],vec![p.name,"Small"]] {
                let g=setup(&mut db,&own,&["Medium"]);
                assert_eq!(g.can_block(id(&g,"Medium"),id(&g,p.name)),own.len()>1);
            }
            support::record(p.name);
            continue;
        }
        if p.name=="Kraken of the Straits" {
            let g=setup(&mut db,&[p.name,"Island","Island"],&["Small","Medium"]);
            assert!(!g.can_block(id(&g,"Small"),id(&g,p.name)));
            assert!(g.can_block(id(&g,"Medium"),id(&g,p.name)));
            support::record(p.name);
            continue;
        }
        if p.name=="Kor Castigator" {
            let g=setup(&mut db,&[p.name],&["Test Scion","Medium"]);
            assert!(!g.can_block(id(&g,"Test Scion"),id(&g,p.name)));
            assert!(g.can_block(id(&g,"Medium"),id(&g,p.name)));
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"Air Bladder"|"Stratus Walk"|"Aqueous Form"|"Dust Corona"|"Treetop Bracers"|
                "Black Scarab"|"Red Scarab"|"Green Scarab"|"Blue Scarab"|"White Scarab"|
                "Prowler's Helm"|"Skyblinder Staff"|"Whispersilk Cloak"|"Thieves' Tools"|
                "Bower Passage"|"Chaosphere"|"Dense Canopy"|"Sidar Kondo of Jamuraa"|"Demolition Stomper") {
            granted_blocks(&mut db,p,&others);
            support::record(p.name);
            continue;
        }
        if matches!(p.name, "Bothersome Quasit" | "Fugitive Droid" | "Furtive Courier" |
                "Detective of the Month" | "Slippery Scoundrel") {
            use mtg_engine::Decision;
            let (a,b)=(PlayerId(0),PlayerId(1));
            let goad=p.name=="Bothersome Quasit";
            let sacrifice=p.name=="Furtive Courier";
            let blessing=matches!(p.name,"Detective of the Month"|"Slippery Scoundrel");
            let mut own=vec![p.name,"Mountain"];
            if goad {own.push("Small");}
            if sacrifice {own.extend(["Expedition Map","Island"]);}
            if blessing {own.extend(["Forest";7]);}
            let mut g=setup(&mut db,&own,&["Medium","Large"]);
            let (src,blocker,other)=(id(&g,p.name),id(&g,"Medium"),id(&g,"Large"));
            assert!(g.can_block(blocker,src)&&!g.cant_block(blocker));
            let action=if goad {
                Action::cast(g.player(a).hand[0],vec![Target::Player(b)])
            }else if sacrifice {
                g.legal_actions_of_card(a,id(&g,"Expedition Map")).into_iter()
                    .find(|act|matches!(act,Action::Activate{..})).unwrap()
            }else{
                let c=g.create_card(a,db.get("Memnite").unwrap(),mtg_engine::Zone::Hand);
                Action::cast(c,vec![])
            };
            g.submit(a,action).unwrap();
            for _ in 0..40 {
                if g.stack.is_empty()&&matches!(g.pending(),Decision::Priority{..}) {break}
                if matches!(g.pending(),Decision::PickTargets{..}) && goad {
                    g.submit(a,Action::PickTargets{targets:vec![Target::Object(blocker)]}).unwrap();
                } else {
                    let (seat,act)=scenario::default_answer(&g).unwrap();
                    g.submit(seat,act).unwrap();
                }
            }
            assert!(g.stack.is_empty()&&matches!(g.pending(),Decision::Priority{..}));
            if goad {
                assert!(g.must_attack(blocker));
                assert!(!g.cant_block(other)&&g.can_block(other,src));
                // Attack with the non-menace ally. Menace on Quasit would itself
                // invalidate a single block, masking a missing goad restriction.
                let ally=id(&g,"Small");
                for _ in 0..40 {
                    if matches!(g.pending(),Decision::DeclareAttackers{..}) {break}
                    let (seat,act)=scenario::default_answer(&g).unwrap();
                    g.submit(seat,act).unwrap();
                }
                g.submit(a,Action::DeclareAttackers{attackers:vec![(ally,Target::Player(b))]}).unwrap();
                for _ in 0..40 {
                    if matches!(g.pending(),Decision::DeclareBlockers{..}) {break}
                    let (seat,act)=scenario::default_answer(&g).unwrap();
                    g.submit(seat,act).unwrap();
                }
                assert!(matches!(g.pending(),Decision::DeclareBlockers{player,..} if player==b));
                let block=|id|Action::DeclareBlockers{blocks:vec![(id,ally)]};
                g.clone().submit(b,block(other)).expect("ungoaded blocker");
                assert!(g.submit(b,block(blocker)).is_err(),"goaded creature blocked");
            } else {
                assert!(!g.can_block(blocker,src)&&!g.can_block(other,src));
                assert!(g.can_block(src,blocker));
                for _ in 0..100 {
                    if g.active==b {break}
                    let (seat,act)=scenario::default_answer(&g).unwrap();
                    g.submit(seat,act).unwrap();
                }
                assert_eq!(g.active,b);
                assert_eq!(g.can_block(blocker,src),!blessing);
            }
            support::record(p.name);
            continue;
        }
        if p.name == "Ratonhnhaké:ton" {
            // The restriction tracks this permanent's damage history, not its controller's.
            let mut g = setup(&mut db, &[p.name], &others);
            let source = id(&g, p.name);
            let a = PlayerId(0);
            let b = PlayerId(1);
            let hexproof = |g: &Game| g.card_view(source).keywords.contains(&mtg_engine::card::Keyword::Hexproof);
            assert!(hexproof(&g));
            for name in others {
                let defender = id(&g, name);
                assert!(!g.can_block(defender, source), "{name}");
                assert_eq!(g.can_block(source, defender), name != "Air", "{name}");
            }
            for _ in 0..100 {
                match g.pending() {
                    mtg_engine::Decision::DeclareAttackers { player, .. } if player == a => {
                        g.submit(a, Action::DeclareAttackers { attackers: vec![(source,Target::Player(b))] }).unwrap();
                        assert!(hexproof(&g));
                    }
                    mtg_engine::Decision::Priority { .. } if g.step == mtg_engine::Step::Main2 => break,
                    _ => {
                        let (seat, action) = scenario::default_answer(&g).unwrap();
                        g.submit(seat, action).unwrap();
                    }
                }
            }
            assert_eq!(g.step, mtg_engine::Step::Main2);
            assert_eq!(g.player(b).life, 17);
            assert!(!hexproof(&g));
            for name in others {
                assert!(g.can_block(id(&g, name), source), "{name}");
            }
            let tokens: Vec<_> = g.permanents_of(a).into_iter().filter(|&id| g.obj(id).token).collect();
            assert_eq!(tokens.len(), 1);
            let token = tokens[0];
            assert!(g.characteristics(token).types.has_subtype("Assassin"));
            assert_eq!((g.card_view(token).power, g.card_view(token).toughness), (Some(1), Some(1)));
            assert!(g.card_view(token).keywords.contains(&mtg_engine::card::Keyword::Menace));
            support::record(p.name);
            continue;
        }
        if p.name == "Deluxe Dragster" {
            let mut g = setup(&mut db, &[p.name,"Medium"], &["Metal","Test Vehicle"]);
            let src=id(&g,p.name);
            assert!(!g.is_creature(src));
            let crew = g.legal_actions_of_card(PlayerId(0),src).into_iter().find(|a| matches!(a,Action::Activate{..})).unwrap();
            g.submit(PlayerId(0),crew).unwrap();
            for who in [PlayerId(0),PlayerId(1)] {g.submit(who,Action::Pass).unwrap();}
            assert!(g.is_creature(src));
            assert!(!g.can_block(id(&g,"Metal"),src));
            assert!(g.can_block(id(&g,"Test Vehicle"),src));
            assert!(g.can_block(src,id(&g,"Metal")));
            support::record(p.name);
            continue;
        }
        let rule = p
            .script
            .lines()
            .find(|s| s.starts_with("S:Mode$ CantBlockBy "))
            .unwrap()
            .split_once("Description$ This creature ")
            .or_else(||p.face_script(false).lines().find_map(|s|s.split_once("Description$ Bilbo ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ The Destined Thief ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Ant-Man ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ NICKNAME ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Daxos ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Fear Gas — Wraith ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Lydia Frye ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Gollum ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Ukkima ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Legolas ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ April O'Neil ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Red Ghost ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Zurgo ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Creatures with power ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Trelane ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ Prowler ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Description$ CARDNAME ")))
            .or_else(||p.script.lines().find_map(|s|s.split_once("Intangibility — Ghost ")))
            .unwrap_or_else(|| panic!("{}", p.name))
            .1;
        let rule = rule.strip_prefix("can't ").unwrap_or(rule);
        let g = setup(&mut db, &[p.name], &others);
        let this = id(&g, p.name);
        let can_fly = p
            .script
            .lines()
            .any(|s| matches!(s, "K:Flying" | "K:Reach"));
        for name in others {
            let other = id(&g, name);
            let power = g.card_view(other).power.unwrap();
            let mut can_defend = p.name != "Marang River Prowler" && (name != "Air" || can_fly) && !p.script.contains("K:CARDNAME can't block.");
            let can_be_blocked = match rule {
                "be blocked." => false,
                "be blocked except by Walls." => name=="Brick",
                "be blocked by creatures with greater power." => power<=1,
                "less than this creature's power can't block creatures you control." => power>=1,
                "be blocked by red creatures." => !matches!(name,"Brick"|"Red"),
                "be blocked by black creatures." => name!="Black",
                "be blocked by white creatures." if p.name!="Dauthi Horror" => name!="White",
                "be blocked by Humans." => name!="Small",
                "greater than this creature's power can't block it." => power <= g.card_view(this).power.unwrap(),
                "less than this creature's power can't block it." => power >= g.card_view(this).power.unwrap(),
                "be blocked as long as it\'s attacking alone." => true,
                "block and can't be blocked." => {can_defend=false;false},
                "be blocked by creatures with power 3 or greater." => power < 3,
                "be blocked by creatures with power 4 or greater." => power < 4,
                "block creatures with power 2 or less." => {
                    can_defend &= power > 2;
                    if p.name=="Sunweb" {matches!(name,"Air"|"Reach")} else {matches!(name,"Metal"|"Red"|"Brick")}
                }
                "be blocked by creatures with power 2 or less." => power > 2,
                "be blocked by creatures with power 3 or less." => power > 3,
                "be blocked by creatures with flying." => name != "Air",
                "be blocked except by creatures with flying." => name == "Air",
                "be blocked except by creatures with flying or reach." => {
                    matches!(name, "Air" | "Reach")
                }
                "be blocked except by Walls and/or creatures with flying." => {
                    matches!(name, "Air" | "Brick")
                }
                "be blocked by non-Wall creatures." => name == "Brick",
                "be blocked by creatures with power 2 or greater." => {if p.name=="Sneaky Homunculus"{can_defend &= power<2}power < 2},
                "be blocked by Walls." => name != "Brick",
                "be blocked by white creatures." if p.name=="Dauthi Horror"=>{can_defend=false;false},
                "be blocked by blue creatures." => name!="Air" && (!p.script.lines().any(|s|s=="K:Flying") || name=="Reach"),
                "be blocked by green creatures." => !matches!(name,"Small"|"Medium"|"Large"|"Huge"|"Reach"),
                "be blocked by Dinosaurs." => name != "Large",
                "be blocked by artifact creatures." => name != "Metal",
                "be blocked except by black creatures." => name == "Black",
                "be blocked by black and/or red creatures." => {
                    !matches!(name, "Black" | "Red" | "Brick")
                }
                "be blocked except by artifact creatures and/or white creatures." => {
                    matches!(name, "Metal" | "White")
                }
                "be blocked except by artifact creatures and/or red creatures." => {
                    matches!(name, "Metal" | "Red" | "Brick")
                }
                _ => {
                    can_defend &= match rule {
                        "can block only creatures with flying." => name == "Air",
                        "block." => false,
                        "block creatures with power 3 or greater." => power < 3,
                        "attack or block unless it has five or more +1/+1 counters on it." => {
                            let mut awake = g.clone();
                            awake.dev(mtg_engine::DevOp::Counters{card:this,kind:mtg_engine::card::CounterKind::P1P1,delta:5}).unwrap();
                            assert!(awake.can_block(this,other));
                            false
                        }
                        "block artifact creatures." => name != "Metal",
                        "block creatures with power greater than this creature's power." => power <= g.card_view(this).power.unwrap(),
                        "block creatures with power 2 or greater." => power < 2,
                        "block black creatures." => name != "Black",
                        "block white creatures with power 2 or greater." => name != "White" || power < 2,
                        "block Humans." => name != "Small",
                        _ => panic!("{}: {rule}", p.name),
                    };
                    (p.name!="Sneaky Homunculus" || power<2) && (!p.script.lines().any(|s| s == "K:Flying") || matches!(name, "Air" | "Reach"))
                }
            };
            if g.can_block(other, this) != can_be_blocked || (!g.cant_block(this) && g.can_block(this, other)) != can_defend
            {
                failures.push((p.name, name, can_be_blocked, can_defend));
            }
        }
        support::record(p.name);
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn landwalk_uses_defending_players_subtypes() {
    let mut db = catalog_db(&[
        "Name:Unique Land\nManaCost:no cost\nTypes:Legendary Land",
        "Name:Trial Snow Plains\nManaCost:no cost\nTypes:Basic Snow Land Plains",
        "Name:Trial Snow Forest\nManaCost:no cost\nTypes:Basic Snow Land Forest",
        "Name:Trial Snow Swamp\nManaCost:no cost\nTypes:Basic Snow Land Swamp",
    ]);
    let mut types = std::collections::BTreeSet::new();
    for p in CARDS {
        let walks: Vec<_> = p
            .script
            .lines()
            .filter_map(|s| s.strip_prefix("K:Landwalk:"))
            .collect();
        if walks.is_empty() {
            continue;
        }
        for &land in &walks {
            let special = match land {
                "Desert"=>Some(("Desert","Island")),
                "Land.Snow"=>Some(("Snow-Covered Island","Island")),
                "Land.Legendary"=>Some(("Unique Land","Tundra")),
                "Land.nonBasic"=>Some(("Taiga","Forest")),
                "Swamp.Snow"=>Some(("Trial Snow Swamp","Swamp")),
                "Snow.Plains"=>Some(("Trial Snow Plains","Plains")),
                "Forest.Snow"=>Some(("Trial Snow Forest","Forest")),
                "Land.untapped"=>Some(("Island","Island")),
                _=>None,
            };
            if let Some((yes,no))=special {
                for (theirs,allowed) in [(yes,false),(no,true)] {
                    let mut g=setup(&mut db,&[p.name,"Plains"],&["Ornithopter",theirs]);
                    if land=="Land.untapped" && allowed {
                        let i=id(&g,theirs);
                        std::sync::Arc::make_mut(&mut g.objects[i.0 as usize]).tapped=true;
                    }
                    assert_eq!(g.can_block(id(&g,"Ornithopter"),id(&g,p.name)),allowed,"{} vs {theirs}",p.name);
                }
                continue;
            }
            let dual = match land {
                "Plains" | "Island" => "Tundra",
                "Swamp" | "Mountain" => "Badlands",
                "Forest" => "Taiga",
                _ => panic!("untested landwalk {land}"),
            };
            let other = ["Island", "Forest", "Plains", "Mountain", "Swamp"]
                .into_iter()
                .find(|l| !walks.contains(l))
                .unwrap();
            for (theirs, allowed) in [(land, false), (dual, false), (other, true)] {
                // A flyer isolates landwalk even when the attacker also flies.
                let g = setup(&mut db, &[p.name, land], &["Ornithopter", theirs]);
                let allowed = if p.name=="Stormtide Leviathan" {
                    let defending_land = *g.battlefield.last().unwrap();
                    assert!(g.chars(defending_land).types.has_subtype("Island"));
                    let empty=setup(&mut db,&[p.name,land],&["Ornithopter"]);
                    assert!(empty.can_block(id(&empty,"Ornithopter"),id(&empty,p.name)));
                    false
                } else {allowed};
                assert_eq!(
                    g.can_block(id(&g, "Ornithopter"), id(&g, p.name)),
                    allowed,
                    "{} vs {theirs}",
                    p.name
                );
            }
            types.insert(land);
        }
        support::record(p.name);
    }
    assert_eq!(types.len(), 5);
}

#[test]
fn color_artifact_and_horsemanship_are_independent_checks() {
    let mut db = catalog_db(&[
        // Reach isolates fear on attackers that also fly. Non-reaching
        // blockers remain covered by the general combat fixture.
        "Name:Metal\nManaCost:3\nTypes:Artifact Creature Golem\nPT:1/1\nK:Reach",
        "Name:Black\nManaCost:B\nTypes:Creature Zombie\nPT:1/1\nK:Reach",
        "Name:White\nManaCost:W\nTypes:Creature Human\nPT:1/1\nK:Reach",
        "Name:Red\nManaCost:R\nTypes:Creature Goblin\nPT:1/1\nK:Reach",
        "Name:Horseman\nManaCost:1 U\nTypes:Creature Human\nPT:1/1\nK:Horsemanship\nK:Reach",
    ]);
    let blockers = ["Metal", "Black", "White", "Red", "Horseman"];
    for p in CARDS {
        // Check restrictions with the corresponding equipped, enchanted, or counters-bearing host.
        if matches!(p.name, "Arcbound Fiend") {
            crate::mesa_tests::trigger::supplement(&mut db, p.name);
            support::record(p.name);
            continue;
        }
        let has = |k| crate::catalog_combat::eclipse::front(p).lines().any(|s| s == k);
        let expected = if has("K:Horsemanship") {
            [false, false, false, false, true]
        } else if has("K:Fear") {
            [true, true, false, false, false]
        } else if has("K:Intimidate") {
            let cost = p.script.lines().nth(1).unwrap();
            [
                true,
                cost.contains('B'),
                cost.contains('W'),
                cost.contains('R'),
                cost.contains('U'),
            ]
        } else {
            continue;
        };
        let g = setup(&mut db, &[p.name], &blockers);
        for (name, allowed) in blockers.into_iter().zip(expected) {
            assert_eq!(
                g.can_block(id(&g, name), id(&g, p.name)),
                allowed,
                "{} vs {name}",
                p.name
            );
        }
        support::record(p.name);
    }
}

#[test]
fn targeted_spells_respect_controller_and_reject_forged_targets() {
    let a = PlayerId(0);
    let b = PlayerId(1);
    let mut db = catalog_db(&[]);
    for p in CARDS {
        if crate::catalog_combat::crest217::hexproof(&mut db,p.name) {
            support::record(p.name);
            continue;
        }
        if crate::peak_tests::contains(p.name) && crate::catalog_combat::peak::hexproof(&mut db,p.name) {
            support::record(p.name);
            continue;
        }
        let has = |k| crate::catalog_combat::eclipse::front(p).lines().any(|s| s == k);
        let monocolored = has("K:Hexproof:Card.MonoColor:monocolored");
        if has("K:Hexproof:Card.Blue:blue") || monocolored {
            for own in [true,false] {
                for spell in ["Unsummon", "Shock", "Terminate"] {
                    if !monocolored && spell == "Terminate" {continue;}
                    let mut field = vec!["Island", "Mountain", "Swamp"];
                    if own {field.push(p.name);}
                    let other=if own {vec![]}else{vec![p.name]};
                    let spec=serde_json::from_value(json!({"name":p.name,
                        "players":[{"battlefield":field,"hand":[spell]},{"battlefield":other}],
                        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                    let mut g=scenario::build(&mut db,&spec).unwrap();
                    let target=id(&g,p.name);
                    let source=g.player(a).hand[0];
                    let allowed = own || if monocolored { spell == "Terminate" } else { spell == "Shock" };
                    let aim=Target::Object(target);
                    assert_eq!(g.legal_actions_of_card(a,source).iter().any(|x|
                        matches!(x,Action::Cast{choices,..} if choices.targets==vec![vec![aim]])),allowed);
                    assert_eq!(g.submit(a,Action::cast(source,vec![aim])).is_ok(),allowed);
                    if allowed {
                        for who in [a,b]{g.submit(who,Action::Pass).unwrap();}
                        if p.name=="General Ferrous Rokiric" && spell=="Terminate" && own {
                            // A multicolored removal spell triggers the General before destroying it.
                            assert_eq!(g.stack.len(),1);
                            assert!(g.battlefield.iter().any(|&i|g.obj(i).token && g.obj(i).controller==a && g.card_view(i).power==Some(4)));
                            for who in [a,b]{g.submit(who,Action::Pass).unwrap();}
                        }
                        if spell=="Shock" {assert_eq!(g.obj(target).damage,2);}
                        else {assert!(!g.battlefield.contains(&target));}
                    } else {
                        assert!(g.stack.is_empty() && g.player(a).hand.contains(&source));
                    }
                }
            }
            support::record(p.name);
            continue;
        }
        if has("K:Hexproof:Artifact,Enchantment") {
            // Restricted hexproof must check the source and the controller separately.
            let mut restricted = catalog_db(&[
                "Name:Rod\nTypes:Artifact\nA:AB$ Tap | Cost$ T | ValidTgts$ Creature",
                "Name:Seal\nTypes:Enchantment\nA:AB$ Tap | Cost$ T | ValidTgts$ Creature",
                "Name:Dummy\nTypes:Creature\nPT:1/1",
            ]);
            for own in [true, false] {
                for source in ["Rod", "Seal", "Shock"] {
                    let mut g = if own {
                        setup(&mut restricted, &["Mountain", "Rod", "Seal", "Dummy", p.name], &[])
                    } else {
                        setup(&mut restricted, &["Mountain", "Rod", "Seal", "Dummy"], &[p.name])
                    };
                    let target = id(&g, p.name);
                    let src = if source == "Shock" { g.player(a).hand[0] } else { id(&g, source) };
                    let allowed = own || source == "Shock";
                    let actions = g.legal_actions_of_card(a, src);
                    let aimed = |action: &Action, who| matches!(action,
                        Action::Activate {choices, ..} | Action::Cast {choices, ..}
                        if choices.targets == vec![vec![Target::Object(who)]]);
                    let mut attempt = actions.iter().find(|x| aimed(x, id(&g, "Dummy"))).unwrap().clone();
                    assert_eq!(actions.iter().any(|x| aimed(x, target)), allowed, "{source} own={own}");
                    match &mut attempt {
                        Action::Activate { choices, .. } | Action::Cast { choices, .. } =>
                            choices.targets = vec![vec![Target::Object(target)]],
                        _ => unreachable!(),
                    }
                    assert_eq!(g.submit(a, attempt).is_ok(), allowed, "{source} own={own}");
                    if allowed {
                        g.submit(a, Action::Pass).unwrap();
                        g.submit(b, Action::Pass).unwrap();
                        if source == "Shock" {
                            assert_eq!(g.obj(target).damage, 2);
                        } else {
                            assert!(g.obj(target).tapped);
                        }
                    } else {
                        assert!(!g.obj(src).tapped && !g.obj(target).tapped && g.stack.is_empty());
                    }
                }
            }
            support::record(p.name);
            continue;
        }
        if p.name=="Diplomatic Immunity" {
            let spec=serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":[p.name,"Disenchant"],"battlefield":["Island","Island","Plains","Plains","Runeclaw Bear"]},
                {"hand":["Disenchant"],"battlefield":["Plains","Plains"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&spec).unwrap();
            let bear=id(&g,"Runeclaw Bear");
            g.submit(a,Action::cast(g.player(a).hand[0],vec![Target::Object(bear)])).unwrap();
            g.submit(a,Action::Pass).unwrap();g.submit(b,Action::Pass).unwrap();
            let aura=id(&g,p.name);
            for who in [a,b] {
                let spell=g.player(who).hand[0];
                assert!(g.legal_actions_of_card(who,spell).is_empty());
                assert!(g.submit(who,Action::cast(spell,vec![Target::Object(aura)])).is_err());
                g.submit(who,Action::Pass).unwrap();
            }
            support::record(p.name);
            continue;
        }
        if p.name=="Lotus Field" {
            // Shock cannot target lands. Stone Rain exercises both sides of hexproof.
            for own in [true,false] {
                let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":["Mountain","Mountain","Mountain",if own {p.name}else{"Forest"}],"hand":["Stone Rain"]},
                    {"battlefield":[if own {"Forest"}else{p.name}]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()).unwrap();
                let t=Target::Object(id(&g,p.name));
                let spell=g.player(a).hand[0];
                assert_eq!(g.legal_actions_of_card(a,spell).iter().any(|act|matches!(act,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|&v|v==t))),own);
                assert_eq!(g.submit(a,Action::cast(spell,vec![t])).is_ok(),own);
                if own {for who in [a,b] {g.submit(who,Action::Pass).unwrap();}assert_eq!(g.player(a).graveyard.len(),2);}
            }
            support::record(p.name);
            continue;
        }
        if !has("K:Hexproof") && !has("K:Shroud") {
            continue;
        }
        if matches!(p.name,"Valgavoth's Lair"|"Tectonic Split") {
            // Shock cannot target these noncreatures, even under our control.
            for own in [true,false] {
                let mut field=vec!["Island","Island"];
                if own {field.push(p.name);}
                let opp=if own {vec![]}else{vec![p.name]};
                let state=serde_json::from_value(json!({"name":p.name,"players":[
                    {"battlefield":field,"hand":["Boomerang"]},{"battlefield":opp}],
                    "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g=scenario::build(&mut db,&state).unwrap();
                let target=id(&g,p.name);
                let spell=g.player(a).hand[0];
                let offered=g.legal_actions_of_card(a,spell).iter().any(|act|
                    matches!(act,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|&v|v==Target::Object(target))));
                assert_eq!(offered,own,"{}",p.name);
                assert_eq!(g.submit(a,Action::cast(spell,vec![Target::Object(target)])).is_ok(),own);
                if own {
                    for who in [a,b] {g.submit(who,Action::Pass).unwrap();}
                    assert!(g.player(a).hand.iter().any(|&id|g.obj(id).def.name==p.name));
                } else {
                    assert!(g.player(a).hand.contains(&spell));
                    assert!(g.battlefield.contains(&target));
                }
            }
            support::record(p.name);
            continue;
        }
        for own in [true, false] {
            let mut g = if matches!(p.name,"Control Win Condition" | "1996 World Champion") {
                // No turns taken or chosen opponent on a pre-placed copy. Keep it alive for the shroud check.
                if own {setup(&mut db,&["Mountain","Glorious Anthem",p.name],&[])}
                else {setup(&mut db,&["Mountain"],&["Glorious Anthem",p.name])}
            } else if matches!(p.name,"Dungrove Elder"|"Flora Colossus") {
                if own {setup(&mut db,&["Mountain","Forest",p.name],&[])}
                else {setup(&mut db,&["Mountain"],&["Forest",p.name])}
            } else if own {
                setup(&mut db, &["Mountain", p.name], &[])
            } else {
                setup(&mut db, &["Mountain"], &[p.name])
            };
            let allowed = own && !has("K:Shroud");
            let target = id(&g, p.name);
            let spell = g.player(a).hand[0];
            let acts = g.legal_actions_of_card(a, spell);
            let offered = |t| {
                acts.iter().any(|act| matches!(act,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|&v|v==t)))
            };
            assert!(offered(Target::Player(b)), "{}", p.name);
            assert_eq!(offered(Target::Object(target)), allowed, "{}", p.name);
            let result = g.submit(a, Action::cast(spell, vec![Target::Object(target)]));
            assert_eq!(result.is_ok(), allowed, "{} own={own} {result:?}", p.name);
            if allowed {
                let bonus = i32::from(has("K:Prowess"));
                if bonus>0 {
                    assert_eq!(g.stack.len(),2);
                    assert_eq!(g.stack.last().unwrap().source,target);
                    g.submit(a, Action::Pass).unwrap();
                    g.submit(b, Action::Pass).unwrap();
                }
                assert_eq!(g.stack.len(),1);
                g.submit(a, Action::Pass).unwrap();
                g.submit(b, Action::Pass).unwrap();
                let toughness: i32 = match p.name {
                    "Drove of Elves"=>g.battlefield.iter().filter(|&&id|g.obj(id).controller==a && g.obj(id).def.name=="Drove of Elves").count() as i32,
                    "Dungrove Elder"=>1, // one Forest
                    "Flora Colossus"=>2, // one Mountain and one Forest
                    _=>p
                    .script
                    .lines()
                    .find(|l| l.starts_with("PT:"))
                    .unwrap()
                    .split_once('/')
                    .unwrap()
                    .1
                    .parse()
                    .unwrap(),
                };
                assert_eq!(g.battlefield.contains(&target), toughness+bonus > 2, "{}", p.name);
                if toughness+bonus>2 {
                    assert_eq!(g.obj(target).damage,2);
                    assert_eq!(g.card_view(target).toughness,Some(toughness+bonus));
                }
            } else {
                assert!(g.player(a).hand.contains(&spell));
                assert!(!g.obj(id(&g, "Mountain")).tapped);
            }
        }
        support::record(p.name);
    }
}

// The permanent imposing a restriction can differ from the attacker. Resolve
// the attachment or crew ability, then check both directions on the same host.
fn granted_blocks(db: &mut CardDb, p: &Printing, others: &[&str]) {
    let aura = p.script.contains("Types:Enchantment Aura");
    let equip = p.script.contains("Equipment");
    let vehicle = p.name == "Demolition Stomper";
    let mut field = vec!["Medium", "Huge", "Small", "Plains","Forest","Island","Mountain","Swamp"];
    if !aura { field.push(p.name); }
    let s = serde_json::from_value(json!({"name":p.name,"players":[
        {"battlefield":field,"hand":if aura{vec![p.name]}else{vec![]},"library":["Island","Island"]},
        {"battlefield":others,"library":["Island","Island"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db,&s).unwrap();
    let a=PlayerId(0);
    let host = id(&g,if vehicle {p.name} else {"Medium"});
    if aura {
        g.submit(a,Action::cast(g.player(a).hand[0],vec![Target::Object(host)])).unwrap();
    } else if equip || vehicle {
        let act=g.legal_actions_of_card(a,id(&g,p.name)).into_iter()
            .find(|act|matches!(act,Action::Activate{choices,..} if
                vehicle && !choices.tap.is_empty() || choices.targets==vec![vec![Target::Object(host)]]))
            .expect(p.name);
        g.submit(a,act).unwrap();
    }
    for _ in 0..20 {
        if g.stack.is_empty() && matches!(g.pending(),mtg_engine::Decision::Priority{..}) {break}
        let (who,action)=scenario::default_answer(&g).unwrap();
        g.submit(who,action).unwrap();
    }
    assert!(g.is_creature(host));
    if equip || aura {assert_eq!(g.obj(id(&g,p.name)).attached_to,Some(host))}
    for &name in others {
        let other=*g.battlefield.iter().find(|&&u|g.obj(u).controller==PlayerId(1)&&g.obj(u).card.name==name).unwrap();
        let air=name=="Air";
        let capable=matches!(name,"Air"|"Reach");
        let blocked=match p.name {
            "Air Bladder"|"Stratus Walk"|"Canopy Cover"|"Sidar Kondo of Jamuraa"=>capable,
            "Treetop Bracers"=>air,
            "Prowler's Helm"=>name=="Brick",
            "Bilbo's Ring"|"My Precious"|"Aqueous Form"|"Thieves' Tools"|"Whispersilk Cloak"=>false,
            "Black Scarab"=>name!="Black",
            "Red Scarab"=>!matches!(name,"Red"|"Brick"),
            "White Scarab"=>name!="White",
            "Green Scarab"=>!matches!(name,"Small"|"Medium"|"Huge"|"Large"|"Reach"),
            "Blue Scarab"|"Skyblinder Staff"|"Dust Corona"|"Chaosphere"|"Bower Passage"|"Dense Canopy"=>!air,
            "Demolition Stomper"=>g.card_view(other).power.unwrap()>2,
            _=>unreachable!()
        };
        let defends=match p.name {
            "Air Bladder"|"Stratus Walk"=>air,
            "Chaosphere"=>true,
            _=>!air
        };
        assert_eq!(g.can_block(other,host),blocked,"{} blocked by {name}",p.name);
        assert_eq!(g.can_block(host,other),defends,"{} blocking {name}",p.name);
    }
}

