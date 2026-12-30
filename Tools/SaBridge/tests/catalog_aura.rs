#[path="support/orbit_aura.rs"]
mod orbit_aura;
#[path="support/scenarios171.rs"]
mod scenarios171;
#[path="support/quantity.rs"]
mod quantity;
#[path = "support/aura207.rs"]
mod aura207;
mod support;
#[path = "support/creature_aura.rs"]
mod creature_aura;

use mtg_engine::{scenario, Action, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::{catalog_db, CARDS};
use serde_json::json;
use std::collections::BTreeSet;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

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

fn bounce(g: &mut Game, host: ObjectId) {
    pass(g);
    g.submit(
        B,
        Action::cast(g.player(B).hand[0], vec![Target::Object(host)]),
    )
    .unwrap();
    resolve(g);
    assert!(!g.battlefield.contains(&host));
}

fn keywords(g: &Game, id: ObjectId) -> BTreeSet<String> {
    g.card_view(id)
        .keywords
        .iter()
        .map(|k| format!("{k:?}").to_lowercase())
        .collect()
}

#[test]
fn screams_without_another_host_stays_in_graveyard() {
    let name = "Screams from Within";
    let mut db = catalog_db(&[
        "Name:Remove\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature",
    ]);
    let setup = json!({"name":name, "players":[
        {"battlefield":["Swamp","Swamp","Swamp","Runeclaw Bear"],
         "hand":[name,"Remove"],"library":["Plains"]},
        {"library":["Plains"]}],"start":{"turn":3,"phase":"main1","active":0}});
    let mut g = scenario::build(&mut db, &serde_json::from_value(setup).unwrap()).unwrap();
    let bear = *g.battlefield.iter().find(|&&x| g.obj(x).def.name == "Runeclaw Bear").unwrap();
    for index in 0..2 {
        g.submit(A, Action::cast(g.player(A).hand[0], vec![Target::Object(bear)])).unwrap();
        resolve(&mut g);
        if index == 0 {
            assert!(g.battlefield.iter().any(|&x| g.obj(x).attached_to == Some(bear)));
        }
    }
    assert_eq!(g.stack.len(), 1);
    resolve(&mut g);
    assert!(matches!(g.pending(), Decision::Priority { .. }));
    assert!(g.stack.is_empty());
    assert!(g.player(A).graveyard.iter().any(|&x| g.obj(x).def.name == name));
    assert!(!g.battlefield.iter().any(|&x| g.obj(x).def.name == name));
    support::record(name);
}

#[test]
fn enchant_and_lose_host() {
    let mut db = catalog_db(&[
 "Name:Module Clear Lands\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Land",
 "Name:Module Clear\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
        "Name:Module Evict\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent",
        "Name:Module Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Card | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Exile",
 "Name:Module Instant\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
 "Name:Module Relic\nManaCost:0\nTypes:Artifact",
 "Name:Module Rite\nManaCost:0\nTypes:Enchantment",
        "Name:Test White Host\nManaCost:W\nTypes:Creature Bear\nPT:2/2",
        "Name:Test Ability Host\nManaCost:4 G\nTypes:Creature Bear\nPT:5/5\nA:AB$ GainLife | Cost$ T | LifeAmount$ 1",
        "Name:Test Host\nManaCost:4 G\nTypes:Creature Bear\nPT:5/5",
        "Name:Test Flyer\nManaCost:4 G\nTypes:Creature Bird\nPT:5/5\nK:Flying",
        "Name:Test Metal\nManaCost:1\nTypes:Artifact Creature Golem\nPT:1/1\nK:Shroud",
        "Name:Test Black\nManaCost:B\nTypes:Creature Rat\nPT:1/1\nK:Shroud",
        "Name:Test Hidden\nManaCost:5\nTypes:Creature Bear\nPT:5/5\nK:Shroud",
        "Name:Test Shield\nManaCost:5\nTypes:Creature Bear\nPT:5/5\nK:Hexproof",
    ]);
    let mut count = 0;
    for p in CARDS.iter().filter(|p| crate::catalog_combat::eclipse::front(p).contains("\nK:Enchant:")) {
        // The ordinary host here is an opponent's creature. These need
        // own creatures, lands, a walker, a player or an instant in a graveyard.
        // terra_perm uses the correct target and checks the linked effects.
        if matches!(p.name, "Caribou Range" | "Cloak of Confusion" | "Cocoon"
            | "Crackling Emergence" | "Craving of Yeenoghu" | "Elspeth's Talent"
            | "Harmonious Emergence" | "Liliana's Talent" | "Moonlit Meditation"
            | "Overencumbered" | "Power Leak" | "Rowan's Talent" | "Saving Grace"
            | "Spellweaver Volute" | "Teferi's Talent" | "Vivien's Talent"
            | "With Great Power . . .") { continue; }
        if crate::catalog_combat::crest217::aura(&mut db,p.name) {
            support::record(p.name);
            count += 1;continue;
        }
        if crate::peak_tests::contains(p.name) && crate::catalog_combat::peak::aura(&mut db,p.name) {
            support::record(p.name);
            count+=1; continue;
        }
        let name = p.name;
        // Use appropriate hosts for the narrower and conditional enchant restrictions.
        if matches!(name,
            "Brilliant Wings"
                | "Captured by the Consulate"
                | "Genju of the Fens"
                | "Mechanized Production"
                | "Psychic Overload"
                | "Puppet Crafting"
                | "Relic Ward"
                | "Rune of Flight"
                | "Rune of Might"
                | "Rune of Mortality"
                | "Rune of Speed"
                | "Rune of Sustenance"
                | "Zoetic Glyph"
        ) {
            crate::mesa_tests::trigger::supplement(&mut db, name);
            support::record(name);
            count += 1;
            continue;
        }
        if matches!(name,
            "Anti-Magic Aura"
                | "Awaken the Ancient"
                | "Bound in Gold"
                | "Dream Leash"
                | "Enthralling Hold"
                | "Hot Springs"
                | "Intercessor's Arrest"
                | "Leyline Immersion"
                | "Mystic Might"
        ) {
            crate::mesa_tests::verify(name);
            support::record(name);
            count += 1;
            continue;
        }
        if attachment209::verify(&mut db, name) {
            support::record(name);
            count += 1;
            continue;
        }
        if aura207::verify(&mut db, name) {
            assert!(p.copy_rules.contains("结附"), "{name}");
            support::record(name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c|c.target.ends_with("200") || c.target.ends_with("201") || matches!(name,"Nature's Embrace"|"Enchantmentize"))&&orbit_aura::verify(&mut db,name,p.script) {
            support::record(name);count+=1;continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("198") || c.event.ends_with("198")) {
            nova(&mut db,name,p.script);support::record(name);count+=1;continue;
        }
        if crate::catalog_combat::eclipse::front(p).lines().any(|l| l == "K:Enchant:Player") {
            // The enchanted player can be either seat. A permanent is never a valid host.
            for owner in [A, B] {
                let mana = ["Plains", "Island", "Swamp", "Mountain", "Forest"].repeat(4);
                let mut g = scenario::build(&mut db, &serde_json::from_value(json!({
                    "name": name, "players": [
                        {"hand": [name], "battlefield": mana, "library": ["Island"]},
                        {"hand": ["Module Evict"], "library": ["Swamp"]}
                    ], "start": {"turn": 4, "active": 0, "phase": "main1"}
                })).unwrap()).unwrap();
                let src = g.player(A).hand[0];
                assert!(g.check_action(A, &Action::cast(src, vec![Target::Object(g.battlefield[0])])).is_err());
                g.submit(A, Action::cast(src, vec![Target::Player(owner)])).unwrap();
                resolve(&mut g);
                let aura = g.curses_on(owner);
                assert_eq!(aura.len(), 1, "{name}");
                assert_eq!(g.obj(aura[0]).card.name, name);
                assert!(g.curses_on(if owner == A { B } else { A }).is_empty());
                bounce(&mut g, aura[0]);
                assert!(g.curses_on(owner).is_empty());
            }
            support::record(name);
            count += 1;
            continue;
        }
        if name == "Dance of the Dead" {
            // This Aura starts on a graveyard card and reattaches to the reanimated object.
            crate::field_tests::verify(name);
            support::record(name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="play_entry"){
            // wave_resolution checks the attached ability. Here test host legality, loss
            // of attachment and any subsequent return trigger with a fresh cast.
            assert!(p.copy_rules.contains("结附"),"{name}");
            let land=p.script.lines().any(|line|matches!(line,"K:Enchant:Land"|"K:Enchant:Island"|"K:Enchant:Mountain"|"K:Enchant:Land:land"|"K:Enchant:Forest"))
                || matches!(name,"Chained to the Rocks" | "Dimensional Exile" | "On Thin Ice" | "Uncontrolled Infestation");
            let hand=if matches!(name,"Alpha Authority"|"Crystal Carapace"|"Chains of Custody"|"Starlit Mantle") {vec![name,"Unsummon"]} else if matches!(name, "Protective Bubble" | "Pledge of Loyalty" | "Spectra Ward" | "Spectral Cloak") {vec![name,"Module Clear"]}
                else if name=="Trace of Abundance" {vec![name,"Module Clear Lands"]} else {vec![name]};
            let mut field=vec![if matches!(name,"Threads of Disloyalty"|"Runner's Bane") { "Runeclaw Bear" } else if matches!(name,"Domineer"|"Power Artifact"|"Disruption Aura"|"Quiet Disrepair"|"Ensoul Artifact"|"Tezzeret's Touch") { "Memnite" } else { "Test Host" }, "Test Hidden"];
            if name == "Animate Wall" { field[0] = "Wall of Wood"; }
            if matches!(name,"Relic Bane" | "A-Mightstone's Animation") { field[0] = "Memnite"; }
            for basic in ["Island","Forest","Mountain","Plains","Swamp"] {field.extend([basic;4]);}
            field[2]=match name{
                "Chained to the Rocks" | "Genju of the Spires" => "Mountain",
                "Utopia Sprawl"=>"Forest",
                "On Thin Ice"=>"Snow-Covered Island",
                "Uncontrolled Infestation"=>"Mana Confluence",
                _=>field[2],
            };
            if name=="Pledge of Loyalty" {field.push("Storm Crow");}
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":field,"hand":hand,"library":["Forest","Island","Forest","Forest"]},
                {"battlefield":["Test Host","Island"],"hand":[if land || matches!(name, "Blue Ward" | "In Too Deep" | "Sugar Coat") {"Module Evict"} else {"Unsummon"}]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.player(A).hand[0];
            let host=g.battlefield[if land {2} else if name=="Seatower Imprisonment" {field.len()} else {0}];
            let cast=|id|Action::cast(src,vec![Target::Object(id)]);
            assert!(g.check_action(A,&cast(g.battlefield[1])).is_err());
            assert_eq!(g.check_action(A,&cast(g.battlefield[if land {0} else {2}])).is_ok(), name == "Faith's Fetters", "{name}");
            if name == "Threads of Disloyalty" {
                assert!(g.check_action(A, &cast(g.battlefield[field.len()])).is_err());
            }
            if matches!(name,"Entangling Vines" | "Glimmerdust Nap") {
                assert!(g.check_action(A,&cast(host)).is_err());
                std::sync::Arc::make_mut(&mut g.objects[host.0 as usize]).tapped=true;
                g.refresh();
            }
            if name=="Utopia Sprawl" {
                assert!(g.check_action(A,&cast(g.battlefield[3])).is_err()); // Island
                // Pay from a different Forest so the host can produce mana this turn.
                g.submit(A,Action::ActivateMana{source:g.battlefield[6],index:0,color:None}).unwrap();
            }
            g.submit(A,cast(host)).unwrap_or_else(|e|panic!("{name} {e:?}"));
            if name == "Supernatural Rescue" {
                let opponent = g.battlefield[field.len()];
                g.submit(A,Action::PickTargets{targets:vec![Target::Object(opponent)]}).unwrap();
                resolve(&mut g);
                assert!(g.obj(opponent).tapped);
                assert_eq!(g.stack.len(),1);
            }
            resolve(&mut g);
            if name=="Utopia Sprawl" {
                assert!(matches!(g.pending(),Decision::PickOptions{
                    player:A,purpose:mtg_engine::decision::Purpose::ChooseColor,..
                }),"{:?}",g.pending());
                g.submit(A,Action::PickOptions{picks:vec![3]}).unwrap();
                g.submit(A,Action::ActivateMana{source:host,index:0,color:None}).unwrap();
                assert_eq!(g.player(A).pool.counts(),[0,0,0,1,1,0]);
            }
            if name=="Ward of Lights" {
                assert!(matches!(g.pending(), Decision::PickOptions {purpose:mtg_engine::decision::Purpose::ChooseColor,..}));
                g.submit(A,Action::PickOptions{picks:vec![3]}).unwrap();
                assert!(g.card_view(host).keywords.iter().any(|k| matches!(k, mtg_engine::card::Keyword::ProtectionFrom(..))));
            }
            let aura=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
            assert_eq!(g.obj(aura).attached_to,Some(host));
            for _ in 0..24 {
                if g.stack.is_empty()&&matches!(g.pending(),Decision::Priority{..}){break;}
                let (p,act)=scenario::default_answer(&g).unwrap();g.submit(p,act).unwrap();
            }
            assert!(g.stack.is_empty(),"{name}");
            if matches!(name, "Protective Bubble" | "Trace of Abundance" | "Pledge of Loyalty" | "Spectra Ward" | "Spectral Cloak") {
                // Pledge also protects from blue here because we control Storm Crow.
                // Verify rejection before removing the host without targeting.
                if matches!(name,"Pledge of Loyalty" | "Spectra Ward") {
                    assert!(g.card_view(host).keywords.iter().any(|k| matches!(k, mtg_engine::card::Keyword::ProtectionFrom(..))));
                    assert_eq!(g.obj(aura).attached_to,Some(host));
                } else {
                    assert!(keywords(&g,host).contains("shroud"));
                }
                let mut response=g.clone();
                pass(&mut response);
                assert!(response.submit(B,Action::cast(response.player(B).hand[0],vec![Target::Object(host)])).is_err());
                g.submit(A,Action::cast(g.player(A).hand[0],vec![])).unwrap();
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else if matches!(name,"Alpha Authority" | "Starlit Mantle") {
                let mut foe=g.clone();
                pass(&mut foe);
                assert!(foe.submit(B,Action::cast(foe.player(B).hand[0],vec![Target::Object(host)])).is_err());
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(host)])).unwrap();
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else if matches!(name,"Crystal Carapace" | "Chains of Custody") {
                // One Island funds Unsummon but leaves no mana for ward {2}.
                pass(&mut g);
                g.submit(B,Action::cast(g.player(B).hand[0],vec![Target::Object(host)])).unwrap();
                assert_eq!(g.stack.len(),2);
                resolve(&mut g);
                assert!(g.stack.is_empty() && g.battlefield.contains(&host));
                assert_eq!(g.obj(aura).attached_to,Some(host));
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(host)])).unwrap();
                assert_eq!(g.stack.len(),1);
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else if matches!(name, "Ice Cage" | "Sleeping Potion" | "Illusionary Armor") {
                if name == "Sleeping Potion" { assert!(g.obj(host).tapped); }
                pass(&mut g);
                g.submit(B, Action::cast(g.player(B).hand[0], vec![Target::Object(host)])).unwrap();
                assert_eq!(g.stack.len(), 2);
                resolve(&mut g);
                assert!(!g.battlefield.contains(&aura) && g.battlefield.contains(&host));
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else {
                bounce(&mut g,host);
            }
            assert!(!g.battlefield.contains(&aura));
            if matches!(name,"Rancor"|"Fortitude") {
                assert_eq!(g.stack.len(),1);
                resolve(&mut g);
                assert!(g.player(A).hand.iter().any(|&id|g.obj(id).card.name==name));
            }else{
            assert!(g.player(A).graveyard.iter().any(|&id|g.obj(id).card.name==name),"{name}");
            }
            support::record(name);count+=1;continue;
        }
        if p.chain.is_some_and(|c|c.event=="scenarios171") {
            if let Some(route)=quantity::path(p) {
                quantity::verify(&mut db,p,route);
            } else {
                scenarios171::verify(&mut db,p);
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c|matches!(c.target,"TapAura"|"EquipCurse"|"Haven"|"Bless")) {
            let curse=name=="Artificer's Hex";
            let land=name=="Verdant Haven";
            let target=if curse{"Bonesplitter"}else if land{"Forest"}else{"Test Host"};
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":["Island","Island","Swamp","Plains","Test Host","Bonesplitter","Forest","Plains"],"hand":[name,"Disenchant"],"library":["Island"]},
                {"battlefield":["Test Host","Island"],"hand":["Unsummon"],"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let host=g.battlefield[if curse{5}else if land{6}else{4}];
            assert_eq!(g.obj(host).card.name,target);
            let other=g.battlefield[if curse{4}else{5}];
            let spell=g.player(A).hand[0];
            assert!(g.check_action(A,&Action::cast(spell,vec![Target::Object(other)])).is_err());
            g.submit(A,Action::cast(spell,vec![Target::Object(host)])).unwrap();
            resolve(&mut g);
            if name=="Claustrophobia" {resolve(&mut g);assert!(g.obj(host).tapped);}
            if land {resolve(&mut g);assert_eq!(g.player(A).life,22);}
            let aura=*g.battlefield.iter().find(|&&i|g.obj(i).card.name==name).unwrap();
            assert_eq!(g.obj(aura).attached_to,Some(host));
            if land {
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(aura)])).unwrap();
                resolve(&mut g);
            }else if curse{
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(host)])).unwrap();
            } else if name=="Alpha Authority" {
                let mut foe=g.clone();
                pass(&mut foe);
                assert!(foe.submit(B,Action::cast(foe.player(B).hand[0],vec![Target::Object(host)])).is_err());
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(host)])).unwrap();
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else if matches!(name, "Ice Cage" | "Sleeping Potion") {
                if name == "Sleeping Potion" { assert!(g.obj(host).tapped); }
                pass(&mut g);
                g.submit(B, Action::cast(g.player(B).hand[0], vec![Target::Object(host)])).unwrap();
                assert_eq!(g.stack.len(), 2);
                resolve(&mut g);
                assert!(!g.battlefield.contains(&aura) && g.battlefield.contains(&host));
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else {
                bounce(&mut g,host);
                assert!(!g.battlefield.contains(&aura));
            }
            if curse { resolve(&mut g); }
            assert!(!g.battlefield.contains(&aura));
            support::record(name);count+=1;continue;
        }
        if p.chain.is_some_and(|c| c.target=="ShellLock") {
            for artifact in [true,false] {
                let state=serde_json::from_value(json!({"name":name,"players":[
                    {"battlefield":["Island","Island","Island"],"hand":[name],"library":["Island"]},
                    {"battlefield":["Test Ability Host","Elixir of Immortality","Island","Island"],
                     "hand":["Disenchant"],"library":["Island","Island"]}],
                    "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
                let mut g=scenario::build(&mut db,&state).unwrap();
                let host=g.battlefield[3+usize::from(artifact)];
                let cast=|id|Action::cast(g.player(A).hand[0],vec![Target::Object(id)]);
                assert!(g.check_action(A,&cast(g.battlefield[0])).is_err());
                g.submit(A,cast(host)).unwrap();
                pass(&mut g);
                let ability=|g:&Game|g.legal_actions_of_card(B,host).into_iter().find(|a|matches!(a,Action::Activate{..}));
                assert!(ability(&g).is_some());
                pass(&mut g);
                let aura=*g.battlefield.iter().find(|&&i|g.obj(i).card.name==name).unwrap();
                pass(&mut g);
                assert!(ability(&g).is_none());
                assert!(!g.obj(host).tapped);
                std::sync::Arc::make_mut(&mut g.objects[host.0 as usize]).tapped=true;
                for _ in 0..80 {
                    if g.turn==5 && g.step==mtg_engine::Step::Main1 {break;}
                    let (who,a)=scenario::default_answer(&g).unwrap();
                    g.submit(who,a).unwrap();
                }
                assert_eq!(g.turn,5);
                assert!(g.obj(host).tapped && g.battlefield.contains(&aura));
            }
            support::record(name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target=="TapRuin") {
            let state=serde_json::from_value(json!({
                "name":name,"players":[
                    {"battlefield":["Test Host","Test Metal","Test Hidden","Swamp","Swamp","Swamp","Swamp"],
                     "hand":[name],"library":["Island"]},
                    {"battlefield":["Test Host","Island"],"hand":["Unsummon"],"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let host=g.battlefield[0];
            let cast=|target|Action::cast(g.player(A).hand[0],vec![Target::Object(target)]);
            for (i,&id) in g.battlefield.iter().enumerate(){
                assert_eq!(g.check_action(A,&cast(id)).is_ok(),!matches!(i,1|2));
            }
            g.submit(A,cast(host)).unwrap();
            resolve(&mut g);
            assert!(g.battlefield.iter().any(|&id|g.obj(id).card.name==name));
            bounce(&mut g,host);
            assert_eq!(g.obj(g.player(A).graveyard[0]).card.name,name);
            support::record(name);
            count+=1;
            continue;
        }
        let (label, good) = p.aura.unwrap();
        assert!(label.starts_with("结附于生物。"));
        let case = creature_aura::case(name);
        let rule = if case.is_some() || p.chain.is_some_and(|c|c.event=="pairs167" && matches!(c.ops[0].0,"flame"|"chains")) { "" } else { p
            .face_script(false)
            .split_once(r"\nEnchanted creature ")
            .unwrap()
            .1
            .split(r"\n").next().unwrap()
            .split(" (")
            .next()
            .unwrap()
            .trim()
            .trim_end_matches('.') };
        let (x, y) = rule.strip_prefix("gets ").map_or((0, 0), |s| {
            let (x, y) = s
                .split_whitespace()
                .next()
                .unwrap()
                .split_once('/')
                .unwrap();
            (x.parse::<i32>().unwrap(), y.parse::<i32>().unwrap())
        });
        // Three friendly creatures plus this Aura, regardless of the host's controller.
        let (x,y)=if rule.ends_with("for each creature and/or enchantment you control") {
            (4*x,4*y)
        } else {(x,y)};
        let grounded = rule.ends_with("loses flying");
        let defender = rule.contains("has defender");
        if case.is_none() {
            assert_eq!(good, x >= 0 && y >= 0 && !defender && !grounded, "{name}");
        }
        let mut expected = BTreeSet::new();
        if let Some((_, keys)) = rule.split_once("has ") {
            let words = keys
                .trim_end_matches(" and loses flying")
                .replace(", and ", ", ")
                .replace(" and ", ", ");
            expected.extend(words.split(", ").map(|s| s.replace(' ', "")));
        }
        let flyer = grounded || case.as_ref().is_some_and(|c| c.strip());
        let base = if matches!(name,"Arrest"|"Arachnus Web") { "Test Ability Host" } else if flyer { "Test Flyer" } else { "Test Host" };
        let mut field = vec![base, "Test Hidden", "Test Shield"];
        field.extend(
            p.script
                .lines()
                .nth(1)
                .unwrap()
                .strip_prefix("ManaCost:")
                .unwrap()
                .split_whitespace()
                .flat_map(|m| match m {
                    "W" | "WU" | "WB" => vec!["Plains"],
                    "U" => vec!["Island"],
                    "B" | "BR" | "BG" | "UB" => vec!["Swamp"],
                    "R" => vec!["Mountain"],
                    "G" | "GW" => vec!["Forest"],
                    n => vec!["Forest"; n.parse().unwrap()],
                }),
        );
        let state = serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":[name],"library":["Plains","Plains"]},
            {"battlefield":[base,"Test Shield","Island","Plains","Plains","Plains","Test Metal","Test Black"],
             "hand":["Unsummon","Disenchant","Wrath of God"],"library":["Island","Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let initial = scenario::build(&mut db, &state).unwrap();
        let src = initial.player(A).hand[0];
        let ids = &initial.battlefield;
        let cast = |id| Action::cast(src, vec![Target::Object(id)]);
        let hosts = [ids[0], ids[field.len()]];
        let original = keywords(&initial, hosts[0]);
        assert_eq!(original.contains("flying"), flyer);
        let legal = initial.legal_actions_of_card(A, src);
        assert_eq!(legal.iter().filter(|a| matches!(a,Action::Cast{..})).count(), 3, "{name} legal hosts");
        for &id in ids {
            let allowed = hosts.contains(&id) || id == ids[2];
            assert_eq!(
                initial.check_action(A, &cast(id)).is_ok(),
                allowed,
                "{name} target {id:?}"
            );
        }
        assert!(
            initial.check_action(A, &Action::cast(src, vec![])).is_err(),
            "{name} missing target"
        );
        let mut poor = initial.clone();
        std::sync::Arc::make_mut(&mut poor.objects[ids[3].0 as usize]).tapped = true;
        assert!(
            poor.check_action(A, &cast(hosts[0])).is_err(),
            "{name} short on mana"
        );
        for host in hosts {
            let mut g = initial.clone();
            g.submit(A, cast(host)).unwrap();
            if name=="Surging Might" {
                assert_eq!(g.stack.len(),2);
                for _ in 0..20{
                    if g.stack.len()==1 && matches!(g.pending(),mtg_engine::Decision::Priority{..}){break}
                    let (p,a)=scenario::default_answer(&g).unwrap();g.submit(p,a).unwrap();
                }
                assert_eq!(g.stack.len(),1);
            }
            assert_eq!(g.stack[0].targets, vec![vec![Target::Object(host)]]);
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                field.len() - 3
            );
            assert_eq!(g.card_view(host).power, Some(5));
            let mut gone = g.clone();
            bounce(&mut gone, host);
            if !gone.stack.is_empty() {
                resolve(&mut gone);
            }
            assert!(
                gone.player(A)
                    .graveyard
                    .iter()
                    .any(|&id| gone.obj(id).card.name == name),
                "{name} countered by rules"
            );
            resolve(&mut g);
            if let Some(delta) = case.as_ref().map(|c| c.entry_life()).filter(|n| *n != 0) {
                assert_eq!(gone.player(A).life, 20);
                assert_eq!(g.stack.len(), 1);
                assert_eq!(g.player(A).life, 20);
                resolve(&mut g);
                assert_eq!((g.player(A).life, g.player(B).life), (20 + delta, 20));
            }
            let aura = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .unwrap();
            assert_eq!(g.obj(aura).attached_to, Some(host), "{name}");
            for id in hosts {
                let view = g.card_view(id);
                if id == host && case.is_some() {
                    case.as_ref().unwrap().check(&g, host, hosts, good);
                } else if id == host {
                    assert_eq!(
                        (view.power, view.toughness),
                        (Some(5 + x), Some(5 + y)),
                        "{name}"
                    );
                    if matches!(name,"Red Ward"|"Black Ward") {
                        let color=name.split_whitespace().next().unwrap().to_lowercase();
                        assert!(keywords(&g,id).iter().any(|key| *key==format!("protection({})",&color[..1])),"{name} {:?}",keywords(&g,id));
                    } else {assert_eq!(keywords(&g, id), expected, "{name}");}
                } else {
                    assert_eq!((view.power, view.toughness), (Some(5), Some(5)));
                    assert_eq!(keywords(&g, id), original);
                }
            }
            if host == hosts[0] && case.is_none() {
                assert_eq!(g.attack_candidates().contains(&host), !defender, "{name}");
                if grounded {
                    assert!(!g.can_block(host, hosts[1]), "{name}");
                }
                if expected.contains("fear") || expected.contains("intimidate") {
                    assert!(g.can_block(ids[field.len() + 6], host), "{name} artifact");
                    assert_eq!(
                        g.can_block(ids[field.len() + 7], host),
                        expected.contains("fear"),
                        "{name} black"
                    );
                    assert_eq!(
                        g.can_block(hosts[1], host),
                        expected.contains("intimidate"),
                        "{name} green"
                    );
                }
                if expected.contains("menace") {
                    let mut combat = g.clone();
                    for _ in 0..32 {
                        match combat.pending() {
                            Decision::DeclareAttackers { .. } => {
                                combat
                                    .submit(
                                        A,
                                        Action::DeclareAttackers {
                                            attackers: vec![(host, Target::Player(B))],
                                        },
                                    )
                                    .unwrap();
                            }
                            Decision::DeclareBlockers { .. } => break,
                            _ => pass(&mut combat),
                        };
                    }
                    assert!(matches!(combat.pending(), Decision::DeclareBlockers { .. }));
                    let pair = vec![(hosts[1], host), (ids[field.len() + 1], host)];
                    assert!(combat
                        .submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: pair[..1].to_vec()
                            }
                        )
                        .is_err());
                    combat
                        .submit(B, Action::DeclareBlockers { blocks: pair })
                        .unwrap();
                }
            }
            let mut freed = g.clone();
            pass(&mut freed);
            if name=="Diplomatic Immunity" {
                assert!(freed.submit(B,Action::cast(freed.player(B).hand[1],vec![Target::Object(aura)])).is_err());
                assert!(freed.submit(B,Action::cast(freed.player(B).hand[0],vec![Target::Object(host)])).is_err());
            }else{
            freed
                .submit(
                    B,
                    Action::cast(freed.player(B).hand[1], vec![Target::Object(aura)]),
                )
                .unwrap();
            resolve(&mut freed);
            assert!(!freed.battlefield.contains(&aura));
            let normal = freed.card_view(host);
            assert_eq!((normal.power, normal.toughness), (Some(5), Some(5)));
            assert_eq!(keywords(&freed, host), original);
            assert_eq!(freed.characteristics(host).types, initial.characteristics(host).types);
            assert_eq!(freed.characteristics(host).colors, initial.characteristics(host).colors);
            assert_eq!(freed.card_view(host).name, initial.card_view(host).name);
            assert_eq!(freed.obj(host).controller, initial.obj(host).controller);
            if host == hosts[0] {
                assert!(freed.attack_candidates().contains(&host));
                assert!(!freed.cant_block(host));
                assert!(freed.can_block(host, hosts[1]));
                assert!(freed.can_block(hosts[1], host));
                if name == "Arrest" {
                    assert!(freed.legal_actions_of_card(A, host).iter().any(|a| matches!(a, Action::Activate { .. })));
                }
            }
            }
            if matches!(name, "Super Strength" | "Shield of Duty and Reason") || expected.contains("shroud") || host == hosts[0] && expected.contains("hexproof") {
                for _ in 0..60 {
                    if g.active == B && g.step == mtg_engine::Step::Main1 {
                        break;
                    }
                    let (seat, action) = scenario::default_answer(&g).unwrap();
                    g.submit(seat, action).unwrap();
                }
                g.submit(B, Action::cast(g.player(B).hand[2], vec![]))
                    .unwrap();
                resolve(&mut g);
                assert!(!g.battlefield.contains(&host));
            } else {
                bounce(&mut g, host);
            }
            assert!(!g.battlefield.contains(&aura), "{name} stayed without host");
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&id| g.obj(id).card.name == name));
        }
        support::record(name);
        count += 1;
    }
    println!("Creature Auras checked: {count}");
    assert!(count > 0);
}

#[test]
fn nyxborn_bestow_and_return_to_creature() {
    let mut db = catalog_db(&[]);
    for (name, color, generic, power, tough) in [
        ("Nyxborn Eidolon", "Swamp", 4, 2, 1),
        ("Nyxborn Rollicker", "Mountain", 1, 1, 1),
        ("Nyxborn Shieldmate", "Plains", 2, 1, 2),
        ("Nyxborn Triton", "Island", 4, 2, 3),
        ("Nyxborn Wolf", "Forest", 4, 3, 1),
    ] {
        let mut field=vec!["Runeclaw Bear",color];
        field.extend(vec!["Wastes";generic]);
        let spec=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":[name]},
            {"battlefield":["Island"],"hand":["Unsummon"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g=scenario::build(&mut db,&spec).unwrap();
        let host=g.battlefield[0];
        let source=g.player(A).hand[0];
        let action=g.legal_actions_of_card(A,source).into_iter().find(|a|
            matches!(a,Action::Cast{choices,..} if choices.bestow && choices.targets==vec![vec![Target::Object(host)]]))
            .unwrap_or_else(||panic!("{name} missing bestow"));
        let mut short=g.clone();
        let land=g.battlefield[generic+1];
        std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped=true;
        assert!(short.check_action(A,&action).is_err(),"{name}");
        assert!(short.check_action(A,&Action::cast(source,vec![])).is_ok());
        g.submit(A,action).unwrap();
        assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).tapped).count(),generic+1);
        assert_eq!(g.stack[0].targets,vec![vec![Target::Object(host)]]);
        let creature=|g:&Game| {
            let id=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
            assert_eq!(g.obj(id).attached_to,None);
            assert!(g.is_creature(id));
            assert_eq!((g.card_view(id).power,g.card_view(id).toughness),(Some(power),Some(tough)));
            id
        };
        // Losing the target while the spell is on the stack still produces a creature.
        let mut lost=g.clone();
        bounce(&mut lost,host);
        resolve(&mut lost);
        creature(&lost);
        resolve(&mut g);
        let aura=*g.battlefield.iter().find(|&&id|g.obj(id).card.name==name).unwrap();
        assert_eq!(g.obj(aura).attached_to,Some(host));
        assert!(!g.is_creature(aura));
        assert_eq!((g.card_view(host).power,g.card_view(host).toughness),(Some(2+power),Some(2+tough)));
        bounce(&mut g,host);
        assert_eq!(creature(&g),aura,"{name} stays on battlefield after detaching");
        support::record(name);
    }
}

#[test]
fn protection_from_aura_distinguishes_old_and_new_attachments() {
    let mut db = catalog_db(&[]);
    for name in ["Tattoo Ward", "Spectra Ward"] {
        let mut field = vec!["Runeclaw Bear", "Elite Vanguard"];
        field.extend(["Plains"; 7]);
        let spec=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"hand":["Holy Strength",name,"Holy Strength"]},
            {"battlefield":["Island"],"hand":["Unsummon"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &spec).unwrap();
        let host = g.battlefield[0];
        let other = g.battlefield[1];
        let cards = g.player(A).hand.clone();
        for &card in &cards[..2] {
            g.submit(A, Action::cast(card, vec![Target::Object(host)])).unwrap();
            resolve(&mut g);
        }
        let attached = |n: &str| g.battlefield.iter().any(|&i| {
            g.obj(i).card.name == n && g.obj(i).attached_to == Some(host)
        });
        let keep_all = name == "Spectra Ward";
        assert!(attached(name));
        assert_eq!(attached("Holy Strength"), keep_all);
        assert_eq!(g.player(A).graveyard.len(), usize::from(!keep_all));
        assert_eq!((g.card_view(host).power, g.card_view(host).toughness),
            if keep_all { (Some(5), Some(6)) } else { (Some(3), Some(3)) });
        let new_aura = |target| Action::cast(cards[2], vec![Target::Object(target)]);
        assert!(g.check_action(A, &new_aura(host)).is_err());
        assert!(g.check_action(A, &new_aura(other)).is_ok());
        pass(&mut g);
        let bounce = Action::cast(g.player(B).hand[0], vec![Target::Object(host)]);
        assert_eq!(g.check_action(B, &bounce).is_err(), keep_all);
        support::record(name);
    }
}

fn nova(db: &mut mtg_engine::CardDb, name: &str, script: &str) {
    let restriction = script
        .lines()
        .find_map(|l| l.strip_prefix("K:Enchant:"))
        .unwrap();
    let host = match restriction.split(':').next().unwrap() {
        "Land" | "Forest,Plains" | "Land.Basic+YouCtrl" => "Forest",
        "Swamp" => "Swamp",
        "Artifact.OppCtrl" | "Artifact" => "Module Relic",
        "Enchantment" => "Module Rite",
        _ => "Test Host",
    };
    let mut own = vec![host, "Test Hidden"];
    for land in ["Island", "Forest", "Mountain", "Plains", "Swamp"] {
        own.extend([land; 4]);
    }
    let state=serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":own,"hand":[name,"Module Evict","Module Evict","Module Evict"],"library":["Forest","Island","Forest","Forest"]},
        {"battlefield":[host,"Test Host"],"library":["Island","Island","Island","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let src = g.player(A).hand[0];
    let id = g.battlefield[if restriction.contains("OppCtrl") {
        own.len()
    } else {
        0
    }];
    let cast = |o| Action::cast(src, vec![Target::Object(o)]);
    assert!(
        g.check_action(A, &cast(g.battlefield[1])).is_err(),
        "{name}"
    );
    g.submit(A, cast(id))
        .unwrap_or_else(|e| panic!("{name} {e:?}"));
    let finish = |s: &mut Game| {
        for _ in 0..64 {
            if s.stack.is_empty() && matches!(s.pending(), Decision::Priority { player: A }) {
                return;
            }
            let (p, a) = mtg_engine::scenario::default_answer(s).unwrap();
            s.submit(p, a).unwrap_or_else(|e| panic!("{name} {e:?}"));
        }
        panic!("{name} decision");
    };
    finish(&mut g);
    let exists = |s: &Game| {
        s.battlefield
            .iter()
            .find(|&&o| s.obj(o).card.name == name)
            .copied()
    };
    let aura = exists(&g).unwrap_or_else(|| panic!("{name} missing"));
    assert_eq!(g.obj(aura).attached_to, Some(id), "{name}");
    let evict = *g
        .player(A)
        .hand
        .iter()
        .find(|&&c| g.obj(c).card.name == "Module Evict")
        .expect(name);
    g.submit(A, Action::cast(evict, vec![Target::Object(id)]))
        .unwrap_or_else(|e| panic!("{name} evict {e:?}"));
    finish(&mut g);
    assert!(
        !g.battlefield.contains(&id) && exists(&g).is_none(),
        "{name}"
    );
    let dest = if name == "Spreading Algae" {
        &g.player(A).hand
    } else {
        &g.player(A).graveyard
    };
    assert!(dest.iter().any(|&o| g.obj(o).card.name == name), "{name}");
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
        if !matches!(
            n,
            "Canopy Cover"
                | "Curse of Death's Hold"
                | "Curse of Exhaustion"
                | "Curse of the Nightly Hunt"
                | "Daybreak Coronet"
                | "Earthlore"
                | "Essence Leak"
                | "Genju of the Cedars"
                | "Grafted Identity"
                | "Lion Umbra"
                | "Observed Stasis"
                | "Spectral Shield"
        ) {
            return false;
        }
        let mut g = board(db);
        let src = put(&mut g, db, A, n, Hand);
        let bear = find(&g, A, "Runeclaw Bear");
        let other = find(&g, A, "Walking Corpse");
        let foe = find(&g, B, "Rumbling Baloth");
        let choices = |g: &Game, x| {
            g.legal_actions_of_card(A,src).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|&v|v==x)))
        };
        if n.starts_with("Curse of ") {
            assert!(!choices(&g, Object(bear)));
            assert!(choices(&g, Player(A)) && choices(&g, Player(B)));
            cast(&mut g, src, vec![Player(A)]);
            let id = find(&g, A, n);
            let spell = add(&mut g, A, bear, Hand);
            let check = |g: &Game, on: bool| match n {
                "Curse of Death's Hold" => {
                    assert_eq!(pt(g, bear), if on { (1, 1) } else { (2, 2) });
                    assert_eq!(pt(g, foe), (4, 4));
                }
                "Curse of the Nightly Hunt" => {
                    assert_eq!(g.must_attack(bear), on);
                    assert!(!g.must_attack(foe));
                }
                _ => assert_eq!(casting(g, A, spell), !on),
            };
            check(&g, true);
            let k = put(&mut g, db, B, "Naturalize", Hand);
            mana(&mut g, db, B);
            act(&mut g, Action::Pass);
            cast(&mut g, k, vec![Object(id)]);
            moved(&g, id, Graveyard);
            check(&g, false);
            return true;
        }
        let target = match n {
            "Daybreak Coronet" | "Lion Umbra" => {
                assert!(!choices(&g, Object(bear)));
                let j = put(&mut g, db, A, "Holy Strength", Hand);
                cast(&mut g, j, vec![Object(bear)]);
                assert!(!choices(&g, Object(other)));
                bear
            }
            "Earthlore" | "Genju of the Cedars" => find(&g, A, "Forest"),
            "Grafted Identity" | "Observed Stasis" => foe,

            _ => bear,
        };
        assert!(choices(&g, Object(target)));
        assert!(!choices(&g, Player(B)));
        if n == "Grafted Identity" {
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: Choices {
                        sacrifice: vec![other],
                        ..Choices::targets(vec![vec![Object(target)]])
                    },
                },
            );
            pass(&mut g);
            moved(&g, other, Graveyard);
        } else {
            cast(&mut g, src, vec![Object(target)]);
        }
        let id = find(&g, A, n);
        assert_eq!(g.obj(id).attached_to, Some(target));
        match n {
            "Grafted Identity" => {
                assert_eq!(pt(&g, foe), (5, 5));
                assert_eq!(g.obj(foe).controller, A);
            }

            "Daybreak Coronet" => {
                assert!(
                    kw(&g, bear, Vigilance) && kw(&g, bear, Lifelink) && kw(&g, bear, FirstStrike)
                );
                assert_eq!(pt(&g, bear), (6, 7));
            }
            "Lion Umbra" => {
                assert!(kw(&g, bear, Vigilance) && kw(&g, bear, Reach));
                assert_eq!(pt(&g, bear), (6, 7));
            }
            "Spectral Shield" | "Canopy Cover" => {
                let k = put(&mut g, db, B, "Unsummon", Hand);
                mana(&mut g, db, B);
                act(&mut g, Action::Pass);
                assert!(g
                    .clone()
                    .submit(B, Action::cast(k, vec![Object(bear)]))
                    .is_err());
                cast(&mut g, k, vec![Object(other)]);
                moved(&g, other, Hand);
            }
            _ => {}
        }
        let is_land = g.chars(target).is(mtg_engine::card::CardType::Land);
        let removal = put(
            &mut g,
            db,
            A,
            if is_land {
                "Stone Rain"
            } else {
                "Module Clear"
            },
            Hand,
        );
        if g.chars(target).is(mtg_engine::card::CardType::Land) {
            cast(&mut g, removal, vec![Object(target)]);
        } else if matches!(n, "Lion Umbra") {
            let k = put(&mut g, db, A, "Unsummon", Hand);
            cast(&mut g, k, vec![Object(target)]);
        } else {
            cast(&mut g, removal, vec![]);
        }
        assert!(!g.battlefield.contains(&target));
        assert!(!g.battlefield.contains(&id));
        if n == "Genju of the Cedars" {
            assert!(g.player(A).hand.iter().any(|&k| g.obj(k).card.name == n));
        } else {
            moved(&g, id, Graveyard);
        }
        true
    }
}
