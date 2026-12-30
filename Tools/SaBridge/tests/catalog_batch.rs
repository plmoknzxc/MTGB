mod support;

use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target, Zone};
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

#[test]
fn self_regeneration() {
    let mut db = catalog_db(&["Name:Regen Sweep\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature"]);
    let mut count = 0;
    for p in CARDS {
        if p.chain.is_some_and(|c|c.target=="SacRegen"){
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Memnite","Mountain"],"hand":["Shock"]},
                {"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.battlefield[0];
            let a=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
            g.submit(A,a).unwrap();pass(&mut g);pass(&mut g);
            g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(src)])).unwrap();
            pass(&mut g);pass(&mut g);
            assert!(g.battlefield.contains(&src)&&g.obj(src).tapped&&g.obj(src).damage==0);
            support::record(p.name);count+=1;continue;
        }
        let morph_regen=p.chain.is_some_and(|c|c.event=="pairs168" && c.target=="Morph")
            && p.script.contains("A:AB$ Regenerate");
        let fixed=p.activation.filter(|s|matches!(s.effect, Activation::Regenerate) && !s.sacrifices_source);
        // Implicit self is valid too (Skeletal Changeling). Enchanted creatures
        // are tested separately with an actual host and shield consumption.
        let paths = p.chain.is_some_and(|c| c.event == "scenarios171")
            && p.script.lines().any(|line| line.starts_with("A:AB$ Regenerate | ")
                && !line.split(" | ").any(|part| part == "Defined$ Enchanted"));
        if fixed.is_none() && !morph_regen && !paths {continue;}
        let name = p.name;
        let cost = if paths {
            p.script.split_once("Oracle:").unwrap().1.split(r"\n").find(|s|s.contains(": Regenerate ")).unwrap().split_once(':').unwrap().0
        } else { p
            .script
            .split_once("Oracle:")
            .unwrap()
            .1
            .split(r"\n")
            .find(|line|line.contains(": Regenerate this creature."))
            .unwrap()
            .split_once(": Regenerate this creature.")
            .unwrap()
            .0 };
        if let Some(spec)=fixed {
            assert_eq!(spec.cost, cost, "{name}");
            assert_eq!(spec.text, "重生此生物。");
        }else if !paths{
            assert_eq!(cost,"{2}");
            assert!(p.self_trigger.contains("重生"));
        }
        let mut field = vec![name];
        for symbol in cost.split(['{', '}']).filter(|s| !s.is_empty()) {
            match symbol {
                "W" => field.push("Plains"),
                "U" => field.push("Island"),
                "B" => field.push("Swamp"),
                "R" => field.push("Mountain"),
                "G" => field.push("Forest"),
                n => field.extend(vec!["Forest"; n.parse().unwrap()]),
            }
        }
        for spell in ["Murder", "Swords to Plowshares", "Wrath of God"] {
            let hexproof=p.script.lines().any(|l|l=="K:Hexproof");
            let cast=if hexproof && spell=="Murder" {"Regen Sweep"}else{spell};
            let state=serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":field,"library":["Island"]},
                {"hand":[cast,"Murder"],"battlefield":["Swamp","Swamp","Swamp","Swamp","Plains","Plains","Plains"],
                 "library":["Mountain"]}],"start":{"turn":3,"active":1,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(&mut db, &state).unwrap();
            let id = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).def.name == name)
                .unwrap();
            let targets = if cast == "Wrath of God" || cast=="Regen Sweep" {
                vec![]
            } else {
                vec![Target::Object(id)]
            };
            if hexproof && spell=="Swords to Plowshares" {
                assert!(g.check_action(B,&Action::cast(g.player(B).hand[0],targets)).is_err());
                continue;
            }
            g.submit(B, Action::cast(g.player(B).hand[0], targets))
                .unwrap();
            pass(&mut g);
            let actions = g.legal_actions_of_card(A, id);
            let regen_index=p.script.lines().filter(|l|l.starts_with("A:AB$")).position(|l|l.starts_with("A:AB$ Regenerate"));
            let actions:Vec<_>=actions.into_iter().filter(|a|!paths||matches!(a,Action::Activate{index,..} if Some(*index)==regen_index)).collect();
            let [action @ Action::Activate { choices, .. }] = actions.as_slice() else {
                panic!("{name}: {actions:?}")
            };
            assert!(choices.targets.iter().flatten().next().is_none());
            let mut poor = g.clone();
            let land = *g
                .battlefield
                .iter()
                .find(|&&l| l != id && g.obj(l).controller == A)
                .unwrap();
            std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
            assert!(
                poor.check_action(A, action).is_err(),
                "{name} short payment"
            );
            g.submit(A, action.clone()).unwrap();
            assert_eq!(g.stack.len(), 2);
            assert_eq!(g.obj(id).regen_shields, 0);
            assert!(g
                .battlefield
                .iter()
                .filter(|&&l| l != id && g.obj(l).controller == A)
                .all(|&l| g.obj(l).tapped));
            pass(&mut g);
            pass(&mut g);
            assert_eq!(g.obj(id).regen_shields, 1, "{name}");
            assert!(!g.obj(id).tapped);
            pass(&mut g);
            pass(&mut g);
            if spell == "Murder" {
                assert!(g.battlefield.contains(&id) && g.obj(id).tapped, "{name}");
                assert_eq!((g.obj(id).regen_shields, g.obj(id).damage), (0, 0));
                if hexproof {
                    assert!(g.check_action(B,&Action::cast(g.player(B).hand[0],vec![Target::Object(id)])).is_err());
                    continue;
                }
                g.submit(
                    B,
                    Action::cast(g.player(B).hand[0], vec![Target::Object(id)]),
                )
                .unwrap();
                pass(&mut g);
                pass(&mut g);
            }
            let dest = if spell == "Swords to Plowshares" {
                Zone::Exile
            } else {
                Zone::Graveyard
            };
            assert_eq!(
                g.obj(g.obj(id).moved_to.expect(name)).zone,
                dest,
                "{name} {spell}"
            );
        }
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
    println!("Checked {count} self-regeneration abilities");
}
