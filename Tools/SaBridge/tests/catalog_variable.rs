#[path = "support/variable207.rs"] mod variable207;
#[path = "support/terra_x.rs"]
mod terra_x;
#[path = "support/ridge.rs"]
mod ridge;
use crate::aurora_scope;
#[path = "support/orbit_cost.rs"]
mod orbit_cost;
#[path = "support/pulse_x.rs"]
mod pulse_x;
#[path = "support/nova_x.rs"]
mod nova_x;
#[path = "support/delta_x.rs"]
mod delta_x;
mod support;
#[path="support/dawn_x.rs"] mod dawn_x;
#[path="support/component_cases.rs"]
mod component_cases;
#[path="support/quantity.rs"]
mod quantity;
#[path="support/review165.rs"]
mod review165;
#[path = "support/token_mana.rs"]
mod token_mana;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target, Zone};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn setup(name: &str, field: &[&str], theirs: &[&str]) -> Game {
    let mut db = catalog_db(&[]);
    let setup=serde_json::from_value(json!({"name":name,"players":[{"hand":[name],"library":["Island","Mountain"],"battlefield":field},{"library":["Plains","Island"],"battlefield":theirs}],
 "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
    scenario::build(&mut db, &setup).unwrap()
}
fn resolve(g: &mut Game, x: u32) {
    let actions = g.legal_actions_of_card(A, g.player(A).hand[0]);
    let act = actions
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.x==x))
        .unwrap();
    g.submit(A, act).unwrap();
    assert_eq!(g.stack.last().unwrap().x, x);
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!()
        };
        g.submit(player, Action::Pass).unwrap();
    }
}
fn energy(g: &Game) -> i32 {
    g.player_counter(A, &mtg_engine::card::CounterKind::Named("ENERGY".into()))
}

#[test]
fn pay_energy_including_zero_and_prior_counters() {
    for old in [0, 2] {
        for x in 0..=3 {
            for n in 0..=x as i32 + old {
                let mut g = setup(
                    "Wrath of the Skies",
                    &["Plains", "Plains", "Forest", "Island", "Forest", "Island"],
                    &[
                        "Blood Moon",
                        "Grizzly Bears",
                        "Pithing Needle",
                        "Ancient Den",
                        "Island",
                        "Harbinger of the Seas",
                    ],
                );
                if old > 0 {
                    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
                    let tune = g.create_card(A, db.get("Tune the Narrative").unwrap(), Zone::Hand);
                    let action = g.legal_actions_of_card(A, tune).into_iter().next().unwrap();
                    g.submit(A, action).unwrap();
                    for p in [A, B] {
                        g.submit(p, Action::Pass).unwrap();
                    }
                    assert_eq!(energy(&g), old);
                }
                resolve(&mut g, x);
                if old + x as i32 > 0 {
                    assert!(
                        matches!(g.pending(),Decision::PickNumber{player:A,min:0,max,..} if max==old+x as i32)
                    );
                    for (p, v) in [(B, n), (A, -1), (A, old + x as i32 + 1)] {
                        assert!(g.clone().submit(p, Action::PickNumber { n: v }).is_err());
                    }
                    g.submit(A, Action::PickNumber { n }).unwrap();
                }
                assert!(matches!(
                    g.pending(),
                    Decision::PickOptions { player: A, .. }
                ));
                g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
                assert_eq!(energy(&g), old + x as i32 - n);
                for (name, mv) in [
                    ("Grizzly Bears", 2),
                    ("Blood Moon", 3),
                    ("Pithing Needle", 1),
                    ("Ancient Den", 0),
                    ("Harbinger of the Seas", 3),
                    ("Island", 100),
                ] {
                    assert_eq!(
                        g.battlefield.iter().any(|id| g.obj(*id).card.name == name),
                        mv > n,
                        "{name}: {old} + {x} - {n}"
                    );
                }
                assert!(matches!(g.pending(), Decision::Priority { player: A }));
            }
        }
    }
    support::record("Wrath of the Skies");
}
#[test]
fn converge_counts_colors_not_x_or_total() {
    for (mana, x, exiled) in [
        (vec!["Plains"], 0, false),
        (vec!["Plains", "Forest"], 1, true),
        (vec!["Plains", "Plains"], 1, false),
        (vec!["Plains", "Wastes", "Plains"], 2, false),
        (vec!["Plains", "Forest", "Island"], 2, true),
    ] {
        let mut g = setup("Prismatic Ending", &mana, &["Grizzly Bears", "Ancient Den"]);
        let id = g.player(A).hand[0];
        let actions = g.legal_actions_of_card(A, id);
        assert_eq!(actions.len(), x as usize + 1);
        let mut invalid = actions[0].clone();
        if let Action::Cast { choices, .. } = &mut invalid {
            choices.x = x + 1;
        }
        assert!(g.check_action(A, &invalid).is_err());
        resolve(&mut g, x);
        assert_eq!(g.player(B).exile.len(), usize::from(exiled));
        assert!(g
            .battlefield
            .iter()
            .any(|id| g.obj(*id).card.name == "Ancient Den"));
    }
    support::record("Prismatic Ending");
}

fn play_entry_x(db:&mut CardDb,p:&Printing) {
    let name=p.name;
    for x in 0..=2 {
        let cost=p.script.lines().find_map(|s|s.strip_prefix("ManaCost:")).unwrap().replace('X',&x.to_string());
        let mut field=token_mana::lands(&cost);
        let mana=field.len();
        if name=="Gluttonous Hellkite" {
            assert_eq!(mana,3+2*x as usize);
            field.extend(["Runeclaw Bear","Memnite"]);
        }
        if name=="Jaya's Immolating Inferno" {field.push("Isamaru, Hound of Konda");}
        if name=="Primal Might" {field.push("Runeclaw Bear");}
        let top=if matches!(name,"Invasion of Ikoria"|"Enshrined Memories"|"Liliana's Indignation") {"Runeclaw Bear"}else{"Swamp"};
        let victim=if matches!(name,"Detonate"|"Molder") {["Memnite","Sol Ring","Mind Stone"][x as usize]}else if matches!(name,"Kaervek's Purge"|"Repeal"|"Stolen by the Fae"|"Disembowel"|"Killing Glare"){["Ornithopter","Llanowar Elves","Runeclaw Bear"][x as usize]}else if matches!(name,"Brightflame"|"Khaaaaaaaaaaaannn!"|"Planequake"){"Runeclaw Bear"}else if name=="Orcish Catapult" {"Rumbling Baloth"}else{"Ornithopter"};
        let state=serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name],"library":[top,top,top],"battlefield":field,"graveyard":if name=="Skeletal Scrying"{vec!["Island";2]}else{vec![]}},
            {"library":["Forest","Forest","Forest"],"hand":if matches!(name,"Mind Twist"|"Mind Shatter"|"Mind Warp"|"Repeal"){vec!["Forest","Forest"]}else{vec![]},"battlefield":["Island","Island",victim],
             "graveyard":if name=="Spoils of War"{vec!["Memnite";x as usize]}else{vec![]}}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g=scenario::build(db,&state).unwrap();
        match name {
            "Ornate Imitations" => {
                let texts=["Savannah Lions","Grizzly Bears"].map(|n|db.script_text(n).unwrap());
                let pool=CardDb::from_texts(texts.iter().map(String::as_str));
                g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(pool)));
            }
            "Incite Insight"=>g.set_contraption_deck(A,vec![db.get("Faerie Aerie").unwrap();15]),
            "Whimsy"=>{
                // Fix each of the X independent effects to the card draw slot.
                let seed=(1..100_000).find(|&seed|{
                    let mut rng=mtg_engine::rng::Rng::new(seed);
                    (0..x).all(|_|rng.below(16)==3)
                }).unwrap();
                g.rng=mtg_engine::rng::Rng::new(seed);
            }
            _=>{}
        }
        let thing=*g.battlefield.last().unwrap();
        let targets=match name{
            "Alabaster Potion"=>vec![Target::Player(A)],
            "Sealed Fate"|"Liliana's Indignation"|"Inside Information"|"Outrageous Robbery"=>vec![Target::Player(B)],
            "Kaervek's Purge"|"Brightflame"|"Khaaaaaaaaaaaannn!"=>vec![Target::Object(thing)],
            "Mind Twist"|"Mind Shatter"|"Mind Warp"|"Blue Sun's Zenith"|"Damnable Pact"|"Choco-Comet"|"Lava Burst"|"Red Sun's Zenith"|"Jaya's Immolating Inferno"=>vec![Target::Player(B)],
            "Fanning the Flames"|"Traumatic Critique"|"Bonfire of the Damned"=>vec![Target::Player(B)],
            "Disembowel"|"Killing Glare"=>vec![Target::Object(thing)],
            "Slice from the Shadows"|"Battle at the Bridge"|"Unwilling Recruit"=>vec![Target::Object(thing)],
            "Molder"|"Molten Note"|"Gang Up"|"Detonate"|"Stolen by the Fae"|"Repeal"|"Unexpectedly Absent"|"Dominate"=>vec![Target::Object(thing)],
            _=>vec![],
        };
        let mut action=Action::cast(g.player(A).hand[0],targets);
        if let Action::Cast{choices,..}=&mut action {
            choices.x=x;
            if name=="Orcish Catapult" { choices.targets=vec![vec![]]; }
            if name=="Alabaster Potion" {choices.modes=vec![0];}
            if name=="Spoils of War" {choices.targets=vec![if x>0{vec![Target::Object(thing)]}else{vec![]}];}
            if name=="Skeletal Scrying" && x>0{
                choices.cost_picks=vec![g.player(A).graveyard[..x as usize].to_vec()];
            }
            if name=="Primal Might" {
                choices.targets=vec![vec![Target::Object(g.battlefield[mana])],vec![Target::Object(thing)]];
            }
        }
        if name=="Ornate Imitations" && x==0 {
            assert!(g.check_action(A,&action).is_err());
            assert!(g.battlefield.iter().all(|&id|!g.obj(id).tapped));
            continue;
        }
        if x>0 && matches!(name,"Kaervek's Purge"|"Killing Glare"|"Disembowel") {
            let mut low=action.clone();
            if let Action::Cast{choices,..}=&mut low {choices.x-=1;}
            assert!(g.check_action(A,&low).is_err(),"{name} invalid target at X={}",x-1);
        }
        if name=="Gluttonous Hellkite" {
            let mut too_much=action.clone();
            if let Action::Cast{choices,..}=&mut too_much {choices.x+=1;}
            assert!(g.check_action(A,&too_much).is_err());
        }
        g.submit(A,action).unwrap_or_else(|e|panic!("{name} X={x} {e:?}"));
        if matches!(g.pending(),Decision::Allocate{..}) {
            let (player,allocation)=scenario::default_answer(&g).unwrap();
            g.submit(player,allocation).unwrap();
        }
        if name=="Gluttonous Hellkite" {
            assert_eq!(g.stack.len(),2);
            assert_eq!(g.stack[0].x,x);
        } else {
            assert_eq!(g.stack.last().unwrap().x,x);
        }
        assert_eq!(g.battlefield.iter().filter(|&&i|g.obj(i).tapped).count(),mana,"{name}");
        for _ in 0..32 {
            if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break;}
            let (player,a)=match g.pending() {
                Decision::PickCards{player,options,max,..} => (player,Action::PickCards{cards:options.into_iter().take(max).collect()}),
                Decision::PickOptions{player,..} if name=="New Frontiers" => (player,Action::PickOptions{picks:vec![0]}),
                _=>scenario::default_answer(&g).unwrap(),
            };
            g.submit(player,a).unwrap_or_else(|e|panic!("{name} X={x} {e:?}"));
        }
        assert!(g.stack.is_empty()&&matches!(g.pending(),Decision::Priority{..}),"{name}");
        let amount=x as usize;
        let tokens:Vec<_>=g.battlefield.iter().copied().filter(|&i|g.obj(i).token).collect();
        match name {
            "Bringer of Green Zenith's Twilight"=>{
                let id=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
                assert_eq!(g.card_view(id).power,Some(2+x as i32));
                assert_eq!(g.card_view(id).toughness,Some(2+x as i32));
            }
            "Incite Insight"=>{
                assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).card.name=="Faerie Aerie").count(),amount);
            }
            "Orcish Catapult"=>{
                assert_eq!(g.card_view(thing).toughness,Some(4-x as i32));
                assert_eq!(g.card_view(thing).power,Some(4));
            }
            "Ornate Imitations"=>{
                for (i,unit) in ["Savannah Lions","Grizzly Bears"].iter().enumerate(){
                    assert_eq!(g.battlefield.iter().any(|&id|g.obj(id).card.name==*unit && !g.obj(id).token),i<amount);
                }
            }
            "Planequake"=>{
                assert_eq!(g.battlefield.contains(&thing),x<2);
                if x<2 { assert_eq!(g.obj(thing).damage,x as i32); }
                else { assert!(g.player(B).graveyard.iter().any(|&id|g.obj(id).moved_from==Some(thing))); }
            }
            "Whimsy"=>{
                assert_eq!(g.player(A).hand.len(),amount);
                assert_eq!(g.player(A).library.len(),3-amount);
            }
            "A-Ochre Jelly" => {
                let jelly = g.battlefield.iter().copied().find(|&id|g.obj(id).card.name==name);
                if x==0 {
                    assert!(jelly.is_none());
                    assert!(g.player(A).graveyard.iter().any(|&id|g.obj(id).card.name==name));
                } else {
                    let id=jelly.unwrap();
                    assert_eq!(g.obj(id).counters.get(&mtg_engine::card::CounterKind::P1P1),Some(&(x as i32)));
                    assert_eq!(g.card_view(id).power,Some(x as i32));
                    assert_eq!(g.card_view(id).toughness,Some(x as i32));
                }
            }
            "A-The Meathook Massacre" => {
                // The Alchemy printing has no opposing death life gain.
                assert_eq!(g.player(A).life,20);
                assert_eq!(g.battlefield.contains(&thing),x<2);
                if x<2 {assert_eq!(g.card_view(thing).toughness,Some(2-x as i32));}
                else {assert!(g.player(B).graveyard.iter().any(|&id|g.obj(id).moved_from==Some(thing)));}
            }
            "Invasion of Ikoria" | "Invasion of New Phyrexia" => {
                let battle = g.battlefield.iter().copied().find(|&id|g.obj(id).card.name==name).unwrap();
                assert_eq!(g.obj(battle).form.protector,Some(B));
                if name=="Invasion of Ikoria" {
                    // All three cards are non-Human two-drops.
                    let bears=g.battlefield.iter().filter(|&&id|g.obj(id).controller==A&&g.obj(id).card.name=="Runeclaw Bear").count();
                    assert_eq!(bears,usize::from(x>=2),"{name} X={x}");
                    assert_eq!(g.player(A).library.len(),3-bears);
                } else {
                    assert_eq!(tokens.len(),amount,"{name} X={x}");
                    for id in tokens {
                        let v=g.card_view(id);
                        assert!(g.chars(id).types.has_subtype("Knight"));
                        assert_eq!((v.power,v.toughness),(Some(2),Some(2)));
                        assert!(v.keywords.contains(&mtg_engine::card::Keyword::Vigilance));
                    }
                }
            }
            "Gluttonous Hellkite"=>{
                // The opponent has only one creature, even at X=2.
                assert_eq!(g.player(A).graveyard.len(),amount);
                assert_eq!(g.player(B).graveyard.len(),amount.min(1));
                assert_eq!(g.battlefield.contains(&thing),x==0);
                let id=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
                let bonus=2*(amount+amount.min(1)) as i32;
                let plus=mtg_engine::card::CounterKind::P1P1;
                assert_eq!(g.obj(id).counters.get(&plus).copied().unwrap_or(0),bonus);
                let view=g.card_view(id);
                assert_eq!((view.power,view.toughness),(Some(3+bonus),Some(3+bonus)));
            }
            "Brightflame"=>{
                assert_eq!(g.player(A).life,20+x as i32);
                assert_eq!(g.player(B).graveyard.len(),usize::from(x==2));
                if x<2{assert_eq!(g.obj(thing).damage,x as i32);}
            }
            "Inside Information"|"Outrageous Robbery"=>assert_eq!((g.player(B).library.len(),g.player(B).exile.len()),(3-amount,amount)),
            "Kaervek's Purge"=>{
                assert_eq!(g.obj(g.player(B).graveyard[0]).moved_from,Some(thing));
                assert_eq!(g.player(B).life,20-x as i32);
            }
            "Khaaaaaaaaaaaannn!"=>{
                assert_eq!(g.battlefield.contains(&thing),x==0);
                assert_eq!(g.player(B).exile.len(),usize::from(x>0));
            }
            "Liliana's Indignation"=>{
                assert_eq!(g.player(A).graveyard.len(),amount+1);
                assert_eq!(g.player(B).life,20-2*x as i32);
            }
            "Defenders of Humanity"=>{
                assert_eq!(tokens.len(),amount);
                for id in tokens {
                    let v=g.card_view(id);
                    assert_eq!((v.power,v.toughness),(Some(2),Some(2)));
                    assert!(v.keywords.contains(&mtg_engine::card::Keyword::Vigilance));
                }
            }
            "Mana Bloom"|"Kurbis, Harvest Celebrant"=>{
                let id=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
                use mtg_engine::card::CounterKind;
                let (kind,expected)=if name=="Mana Bloom" {
                    (CounterKind::Named("CHARGE".into()),x as i32)
                } else {(CounterKind::P1P1, x as i32 + 2)};
                assert_eq!(g.obj(id).counters.get(&kind).copied().unwrap_or(0),expected,"{name} X={x}");
            }
            "Occult Epiphany"=>{
                assert_eq!((g.player(A).library.len(),g.player(A).hand.len(),g.player(A).graveyard.len()),(3-amount,0,amount+1));
                assert_eq!(tokens.len(),usize::from(x>0));
                for id in tokens{
                    let view=g.card_view(id);
                    assert_eq!((view.power,view.toughness),(Some(1),Some(1)));
                    assert!(view.keywords.contains(&mtg_engine::card::Keyword::Flying));
                }
            }
            "Blue Sun's Zenith"|"Damnable Pact"=>{
                assert_eq!(g.player(B).hand.len(),amount);
                assert_eq!(g.player(B).life,if name=="Damnable Pact"{20-x as i32}else{20});
            }
            "Choco-Comet"|"Lava Burst"|"Red Sun's Zenith"|"Jaya's Immolating Inferno"=>{
                assert_eq!(g.player(B).life,20-x as i32);
                assert_eq!(tokens.len(),usize::from(name=="Choco-Comet"));
            }
            "White Sun's Zenith"|"Song of Totentanz"|"United Front"=>{
                assert_eq!(tokens.len(),amount,"{name}");
                for i in tokens {assert_eq!(g.card_view(i).power,Some(if name=="Song of Totentanz"{1}else{2}));}
            }
            "Unexpectedly Absent"=>{
                let lib=&g.player(B).library;
                assert_eq!(lib.len(),4);
                assert_eq!(g.obj(lib[lib.len()-1-amount]).card.name,"Ornithopter");
            }
            "Bonfire of the Damned"=>{
                assert_eq!((g.player(A).life,g.player(B).life),(20,20-x as i32));
                assert_eq!(g.player(B).graveyard.len(),usize::from(x==2));
                if x<2 {assert_eq!(g.obj(thing).damage,x as i32);}
            }
            "Disembowel"|"Killing Glare"=>{
                assert!(!g.battlefield.contains(&thing));
                assert_eq!(g.player(B).graveyard.len(),1);
                assert_eq!(g.obj(g.player(B).graveyard[0]).card.name,victim);
            }
            "Dominate"=>assert_eq!(g.obj(thing).controller,A),
            "Tectonic Break"=>{
                assert_eq!(g.player(A).graveyard.len(),1+amount);
                assert_eq!(g.player(B).graveyard.len(),amount);
            }
            "New Frontiers"=>for who in [A,B] {assert_eq!(g.player(who).library.len(),3-amount);},
            "Enshrined Memories"|"Diabolic Revelation"=>assert_eq!(g.player(A).hand.len(),amount,"{name}"),
            "Pull from Tomorrow"=>assert_eq!(g.player(A).hand.len(),amount.saturating_sub(1)),
            "Exsanguinate"=>assert_eq!((g.player(A).life,g.player(B).life),(20+x as i32,20-x as i32)),
            "Starstorm"|"Slice from the Shadows"|"Battle at the Bridge"=>{
                assert_eq!(g.player(B).graveyard.len(),usize::from(x==2));
                if x<2 {
                    assert_eq!(g.card_view(thing).toughness,Some(if name=="Starstorm"{2}else{2-x as i32}));
                    if name=="Starstorm" {assert_eq!(g.obj(thing).damage,x as i32);}
                }
                assert_eq!(g.player(A).life,if name=="Battle at the Bridge"{20+x as i32}else{20});
            }
            "Primal Might"=>{
                assert_eq!(g.card_view(g.battlefield[mana]).power,Some(2+x as i32));
                assert_eq!(g.player(B).graveyard.len(),1);
            }
            "Universal Surveillance"|"Transcendent Message"=>assert_eq!(g.player(A).hand.len(),amount),
            "Fanning the Flames"|"Traumatic Critique"=>{
                assert_eq!(g.player(B).life,20-x as i32);
                assert_eq!(g.player(A).hand.len(),usize::from(name=="Traumatic Critique"));
            }
            "March of the Multitudes"=>{
                assert_eq!(tokens.len(),amount);
                for id in tokens {assert_eq!(g.card_view(id).power,Some(1));}
            }
            "Alabaster Potion"=>assert_eq!(g.player(A).life,20+x as i32),
            "Sealed Fate"=>assert_eq!(g.player(B).exile.len(),usize::from(x>0)),
            "Spoils of War"=>assert_eq!(g.card_view(thing).power,Some(x as i32)),
            "Terisiare's Devastation"=>{
                assert_eq!(g.player(A).life,20-x as i32);
                assert_eq!(tokens.len(),amount);
                assert!(tokens.iter().all(|&id|g.obj(id).tapped&&g.characteristics(id).types.has_subtype("Powerstone")));
                assert_eq!(g.battlefield.contains(&thing),x<2);
                if x<2 {assert_eq!(g.card_view(thing).toughness,Some(2-x as i32));}
            }
            "Fractal Summoning"|"Wild Hypothesis"=>{
                assert_eq!(tokens.len(),usize::from(x>0));
                for id in tokens {assert_eq!(g.card_view(id).power,Some(x as i32));}
            }
            "Krakilin"|"Worldsoul Colossus"|"Skyrider Elf"|"Contortionist Troupe"=>{
                let power=if name=="Skyrider Elf"{2}else{x as i32};
                let creature=g.battlefield.iter().find(|&&id|g.obj(id).card.name==name);
                assert_eq!(creature.and_then(|&id|g.card_view(id).power),(power>0).then_some(power));
            }
            "Unwilling Recruit"=>{
                assert_eq!(g.obj(thing).controller,A);
                assert_eq!(g.card_view(thing).power,Some(x as i32));
            }
            "Gaze of Granite"=>{assert!(!g.battlefield.contains(&thing));assert_eq!(g.battlefield.len(),mana+2);}
            "Mind Twist"|"Mind Shatter"|"Mind Warp"=>assert_eq!(g.player(B).hand.len(),2-x as usize),
            "Gang Up"|"Molder"|"Molten Note"=>{
                assert!(!g.battlefield.contains(&thing));
                assert_eq!(g.player(B).graveyard.len(),1,"{name} X={x}");
                assert_eq!(g.player(A).life,if name=="Molder"{20+x as i32}else{20});
            }
            "Detonate"|"Meltdown"=>{
                assert!(!g.battlefield.contains(&thing));
                assert_eq!(g.player(B).graveyard.len(),1);
                assert_eq!(g.player(B).life,if name=="Detonate"{20-x as i32}else{20});
            }
            "Skeletal Scrying"=>{
                assert_eq!(g.player(A).exile.len(),amount);
                assert_eq!(g.player(A).hand.len(),amount);
                assert_eq!(g.player(A).life,20-x as i32);
            }
            "Stolen by the Fae"=>{
                assert_eq!(g.player(B).hand.len(),1);
                assert_eq!(tokens.len(),amount);
                for id in tokens {
                    let v=g.card_view(id);
                    assert_eq!((v.power,v.toughness),(Some(1),Some(1)));
                    assert!(v.keywords.contains(&mtg_engine::card::Keyword::Flying));
                }
            }
            "Repeal"=>{assert_eq!(g.player(B).hand.len(),3);assert_eq!(g.player(A).hand.len(),1);assert!(!g.battlefield.contains(&thing));}
            _=>panic!("unreviewed X spell {name}"),
        }
        if name.ends_with("Sun's Zenith") {
            assert!(g.player(A).library.iter().any(|&i|g.obj(i).card.name==name));
        }
    }
}

// Verify the price independently of the high-mana fixtures that exercise
// resolution. In particular each X in a double-X cost must be paid.
fn peak_x(db: &mut CardDb, p: &Printing) {
    let name = p.name;
    let cost = p.script.lines().nth(1).unwrap().strip_prefix("ManaCost:").unwrap();
    let counter = p.script.contains("A:SP$ Counter ");
    let combat = name == "Choking Vines";
    for x in 0..=2 {
        let mut field = token_mana::lands(&cost.replace('X', &x.to_string()));
        if matches!(name, "Drain Life" | "Soul Burn") {
            field.fill("Swamp");
        }
        let mana = field.len();
        field.extend(["Memnite","Runeclaw Bear"]);
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name],"battlefield":field,"graveyard":["Memnite","Runeclaw Bear"],"library":["Island"]},
            {"hand":["Memnite"],"battlefield":["Wind Drake","Rumbling Baloth","Jace Beleren"],"library":["Plains"]}],
            "start":{"turn":4,"active":usize::from(counter || combat),"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &spec).unwrap();
        let card = g.player(A).hand[0];
        let mine = g.battlefield[mana];
        let foe = g.battlefield[mana+2];
        let walker = g.battlefield[mana+4];
        if counter {
            g.submit(B, Action::cast(g.player(B).hand[0], vec![])).unwrap();
            g.submit(B, Action::Pass).unwrap();
        }
        if combat {
            for _ in 0..48 {
                if g.step == mtg_engine::Step::DeclareBlockers && g.pending() == (Decision::Priority { player:A }) {break;}
                let (who, action) = match g.pending() {
                    Decision::DeclareAttackers { .. } => (B, Action::DeclareAttackers {
                        attackers: vec![(foe, Target::Player(A)), (g.battlefield[mana+3], Target::Player(A))],
                    }),
                    _ => scenario::default_answer(&g).unwrap(),
                };
                g.submit(who, action).unwrap();
            }
            assert_eq!(g.step, mtg_engine::Step::DeclareBlockers);
        }
        let mut cast = Action::cast(card, vec![]);
        let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
        choices.x = x;
        let first = |ids: &[mtg_engine::ObjectId]| ids[..x as usize].iter().copied().map(Target::Object).collect::<Vec<_>>();
        choices.targets = match name {
            "Attempted Murder" | "March of Wretched Sorrow" => vec![vec![Target::Object(foe)]],
            "Captain's Maneuver" => vec![vec![Target::Player(A)], vec![Target::Player(B)]],
            "Curse of the Swine" | "Snowborn Simulacra" => vec![first(&g.battlefield[mana..])],
            "Finale of Promise" => vec![vec![], vec![]],
            "Demonfire" | "Disintegrate" | "Drain Life" | "Flaming Gambit" | "Increasing Confusion"
            | "Light Up the Night" | "Shining Shoal" | "Soul Burn" => vec![vec![Target::Player(B)]],
            "March of Burgeoning Life" | "March of Otherworldly Light" => vec![vec![Target::Object(mine)]],
            "March of Swirling Mist" => vec![first(&g.battlefield[mana..])],
            _ if counter => vec![vec![Target::Object(g.stack[0].source)]],
            "Argothian Uprooting" => vec![first(&g.battlefield)],
            "Change of Plans" | "Indomitable Creativity" => vec![first(&g.battlefield[mana..])],
            "Choking Vines" => vec![first(&g.battlefield[mana+2..])],
            "Hour of Eternity" | "Long Rest" => vec![first(&g.player(A).graveyard)],
            "Aurelia's Fury" if x == 0 => vec![vec![]],
            "Aurelia's Fury" | "Guardian Angel" | "Divine Deflection" | "Draconic Debut" | "Fireball" => vec![vec![Target::Player(B)]],
            "Clan Defiance" => { choices.modes = vec![2]; vec![vec![Target::Player(B)]] }
            "Confront the Past" => { choices.modes = vec![1]; vec![vec![Target::Object(walker)]] }
            "Timecrafting" => { choices.modes = vec![0]; vec![vec![Target::Object(mine)]] }
            "Lifecraft Awakening" | "Venarian Gold" => vec![vec![Target::Object(mine)]],
            "Fear, Fire, Foes!" | "Illuminate" | "Ravaging Blaze" | "Shellshock" | "Temper" => vec![vec![Target::Object(foe)]],
            _ => vec![],
        };
        if name == "Celestial Reunion" || p.script.contains("Announce$ Exiled") {
            choices.announced = vec![0];
        }
        if matches!(name, "Expansive Reapplication" | "Welcome the Darkness" | "March of Burgeoning Life") && x == 0 {
            assert!(g.check_action(A, &cast).is_err());
            continue;
        }
        if mana > 0 {
            let mut short = g.clone();
            std::sync::Arc::make_mut(&mut short.objects[g.battlefield[0].0 as usize]).tapped = true;
            assert!(short.check_action(A, &cast).is_err(), "{name} short at X={x}");
        }
        g.submit(A, cast).unwrap_or_else(|e| panic!("{name} X={x} {e:?}"));
        if matches!(g.pending(), Decision::Allocate { .. }) {
            let (who, action) = scenario::default_answer(&g).unwrap();
            g.submit(who, action).unwrap();
        }
        assert_eq!(g.stack.last().unwrap().x, x, "{name}");
        assert!(g.battlefield[..mana].iter().all(|&id| g.obj(id).tapped), "{name} X={x}");
    }
}

#[test]
fn every_simple_x_spell() {
    let mut count = 0;
    let mut token_count = 0;
    let mut scaled = catalog_db(&[]);
    for p in CARDS.iter().filter(|p| {
        !p.chain.is_some_and(|c| c.target=="XEntry") && p.face_script(false).contains("\nManaCost:X ")
            && !matches!(p.name, "Wrath of the Skies" | "Prismatic Ending")
    }) {
        if crate::spire_tests::contains(p.name) {
            peak_x(&mut scaled, p);
            crate::spire_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        if crate::peak_tests::contains(p.name) {
            peak_x(&mut scaled, p);
            crate::peak_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        // This batch includes variable modes, timing conditions and stack
        // restrictions. Use the actual target and effect fixture for each one.
        if matches!(p.name, "Animist's Awakening" | "Apocalypse Hydra" | "Banquet Guests"
            | "Blitzball Stadium" | "Broodguard Elite" | "Burn from Within"
            | "Comet Storm" | "Contaminated Drink" | "Dance of the Manse"
            | "Dark Salvation" | "Delve too Deep" | "Drown in Dreams"
            | "Dyadrine, Synthesis Amalgam" | "Ecological Appreciation" | "Empty the Laboratory"
            | "End-Blaze Epiphany" | "Endless Scream" | "Even the Score"
            | "Extract Brain" | "Faerie Fencing" | "Ghitu Fire"
            | "Guiding Hydra" | "Hydroid Krasis" | "Iceberg"
            | "Kaervek's Torch" | "Klauth's Will" | "Kozilek's Command"
            | "March of the Canonized" | "Mawloc" | "Mishra's Command"
            | "Nyxborn Hydra" | "Power Sink" | "Primo, the Unbounded"
            | "Purphoros's Intervention" | "Ravener" | "Read the Runes"
            | "Silver Scrutiny" | "Slumbering Trudge" | "Sphere of Annihilation"
            | "Strength of the Tajuru" | "Subterranean Tremors" | "The Ruinous Wrecking Crew"
            | "Titan's Revenge" | "Torch the Witness" | "West Coast Expansion"
            | "Wildcall") {
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        if matches!(p.name, "Aggressive Biomancy" | "Blazing Shoal" | "Blot Out the Sky"
            | "Blue Sun's Twilight" | "Crater's Claws" | "Dominion Infiltration" | "Doomsday Confluence"
            | "Eiganjo Uprising" | "Finale of Devastation" | "For the Common Good" | "Fractalize"
            | "Here Comes a New Hero!" | "Kamahl's Druidic Vow" | "Killing Wave" | "Martial Coup"
            | "Nourishing Shoal" | "Open into Wonder" | "Repulsive Mutation" | "White Sun's Twilight"
            | "Astral Cornucopia" | "Chalice of the Void" | "Haldir, Lórien Lieutenant"
            | "Neverwinter Hydra" | "The Goose Mother" | "The Master of Keys") {
            // Variable targets, choices, alternate costs and thresholds use their exact scenarios.
            crate::field_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        if matches!(p.name, "Storm King's Thunder" | "Duelist's Flame" | "Wake the Dead") {
            ridge::verify(p.name);
            support::record(p.name);
            continue;
        }
        if terra_x::verify(&mut scaled,p.name) || variable207::verify(&mut scaled,p) {
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c| c.event=="play_entry") && aurora_scope::verify(p.name) {
            support::record(p.name);
            continue;
        }
        if matches!(p.name,"Pterafractyl"|"The Meathook Massacre"|"Ajani's Anguish"){
            for x in 0..=2 {
                let mut g=setup(p.name,&["Forest","Island","Mountain","Swamp","Swamp","Forest"],&["Grizzly Bears"]);
                resolve(&mut g,x);
                for _ in 0..20{
                    if g.stack.is_empty()&&matches!(g.pending(),Decision::Priority{..}){break;}
                    if let Decision::PickTargets{options,..}=g.pending(){
                        assert!(options.contains(&Target::Player(B)));
                        g.submit(A,Action::PickTargets{targets:vec![Target::Player(B)]}).unwrap();
                    }else{let (who,a)=scenario::default_answer(&g).unwrap();g.submit(who,a).unwrap();}
                }
                assert!(g.stack.is_empty());
                match p.name{
                    "Pterafractyl"=>{assert_eq!(g.player(A).life,22);assert_eq!(g.battlefield.iter().any(|&i|g.obj(i).card.name==p.name&&g.card_view(i).toughness==Some(x as i32)),x!=0);}
                    "Ajani's Anguish"=>assert_eq!(g.player(B).life,20-x as i32),
                    _=>{assert_eq!(g.player(A).life,20+i32::from(x==2));assert_eq!(g.player(B).graveyard.len(),usize::from(x==2));}
                }
            }
            support::record(p.name);continue;
        }
        if p.chain.is_some_and(|c|c.event=="play_entry") && p.chain.is_some_and(|c|c.target.ends_with("202")) && dawn_x::verify(&mut scaled,p) {
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="play_entry") {
            if p.chain.is_some_and(|c|c.target.ends_with("200")) {
                orbit_cost::verify(&mut scaled,p);
            } else if p.chain.is_some_and(|c| c.target=="spell199") {
                pulse_x::verify(&mut scaled,p);
            } else if p.chain.is_some_and(|c| c.target.ends_with("198")) {
                nova_x::verify(&mut scaled,p);
            } else if p.chain.is_some_and(|c| c.target.ends_with("197")) {
                delta_x::verify(&mut scaled,p);
            } else {
                play_entry_x(&mut scaled,p);
            }
            support::record(p.name);continue;
        }
        if component_cases::verify(&mut scaled,p) {
            support::record(p.name);
            continue;
        }
        if let Some(route) = quantity::path(p) {
            assert!(route.starts_with("qty:paid."));
            quantity::verify(&mut scaled,p,route);
            support::record(p.name);
            continue;
        }
        if p.name=="Salvaged Imitations" {
            review165::verify(&mut mtgb_sa::catalog_db(&[]),p);
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c| c.event == "token_event" || c.target == "make_cats") {
            // Use the token catalogue and the printed fixed component of
            // the cost, including one generic payment per occurrence of X.
            for x in 0..=2u32 {
                let cost = &p.script.lines().nth(1).unwrap()[9..];
                let lands = token_mana::lands(&cost.replace('X', &x.to_string()));
                let mut g = setup(p.name, &lands, &[]);
                resolve(&mut g, x);
                let made = g.battlefield.iter().filter(|&&id| g.obj(id).token).count();
                let expected = match p.chain.unwrap().target {
                    "quantity_converge" => if x > 0 { 2 } else { 1 },
                    "quantity_size" => usize::from(x > 0),
                    _ => x as usize,
                };
                assert_eq!(made, expected, "{} X={x}", p.name);
            }
            token_count += 1;
            support::record(p.name);
            continue;
        }
        count += 1;
        let rule = p.script.split_once("Oracle:").unwrap().1.trim();
        for x in 0..=2 {
            let mut g = setup(
                p.name,
                if p.name=="Agadeem's Awakening" {&["Swamp";6]} else {
                    &["Mountain","Mountain","Island","Island","Forest","Forest"]
                },
                &["Grizzly Bears", "Wind Drake", "Ornithopter"],
            );
            let who = if rule.contains("Target player") {
                Some(Target::Player(A))
            } else if rule.ends_with("to any target.") {
                Some(Target::Player(B))
            } else if p.name == "Heat Ray" {
                Some(Target::Object(
                    *g.battlefield
                        .iter()
                        .find(|id| g.obj(**id).card.name == "Grizzly Bears")
                        .unwrap(),
                ))
            } else {
                None
            };
            let actions = g.legal_actions_of_card(A, g.player(A).hand[0]);
            let act = actions
                .into_iter()
                .find(|a| match a {
                    Action::Cast { choices, .. } => {
                        choices.x == x && choices.targets.iter().flatten().next().copied() == who
                    }
                    _ => false,
                })
                .unwrap_or_else(|| panic!("{} X={x}", p.name));
            g.submit(A, act).unwrap();
            let stack = g.stack.last().unwrap();
            assert_eq!(stack.x, x);
            for player in [A, B] {
                g.submit(player, Action::Pass).unwrap();
            }
            assert!(g.stack.is_empty());
            let draw = rule.contains("X cards");
            assert_eq!(g.player(A).hand.len(), if draw { x as usize } else { 0 });
            assert_eq!(
                g.player(B).hand.len(),
                if p.name == "Prosperity" {
                    x as usize
                } else {
                    0
                }
            );
            let both = rule.contains("each player");
            assert_eq!(
                g.player(A).life,
                20 - if both { x as i32 } else { 0 },
                "{}",
                p.name
            );
            assert_eq!(
                g.player(B).life,
                20 - if both || rule.ends_with("any target.") {
                    x as i32
                } else {
                    0
                },
                "{}",
                p.name
            );
            for (name, flying, artifact) in [
                ("Grizzly Bears", false, false),
                ("Wind Drake", true, false),
                ("Ornithopter", true, true),
            ] {
                let hit = match p.name {
                    "Savage Twister" | "Rolling Earthquake" => true,
                    "Hurricane" | "Squall Line" | "Windstorm" => flying,
                    "Earthquake" | "Magmaquake" | "Fault Line" | "Heat Ray" => !flying,
                    "Delete" => !artifact,
                    _ => false,
                };
                let alive = g
                    .battlefield
                    .iter()
                    .find(|id| g.obj(**id).card.name == name);
                assert_eq!(alive.is_none(), hit && x == 2, "{} {name} {x}", p.name);
                if let Some(&id) = alive {
                    assert_eq!(
                        g.card_view(id).damage as i32,
                        if hit { x as i32 } else { 0 },
                        "{} {name}",
                        p.name
                    );
                }
            }
        }
        support::record(p.name);
    }
    assert_eq!(count, 19);
    assert!(token_count >= 7);
}

#[test]
fn zero_cost_artifacts_can_be_cast_without_mana() {
    for name in ["Memnite", "Phyrexian Walker", "Ornithopter"] {
        let mut g = setup(name, &[], &[]);
        resolve(&mut g, 0);
        assert_eq!(g.battlefield.len(), 1);
        assert_eq!(g.obj(g.battlefield[0]).card.name, name);
    }
}
