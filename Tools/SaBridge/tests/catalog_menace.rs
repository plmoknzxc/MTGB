mod support;

use mtg_engine::{scenario, Action, Decision, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;

#[test]
fn menace_requires_a_group_or_no_block() {
    let mut db = catalog_db(&[
        "Name:Trial Mark\nManaCost:0\nTypes:Sorcery\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 1",
    ]);
    let mut checked = 0;
    for p in CARDS.iter().filter(|p| {
        if crate::catalog_combat::eclipse::dfc(p) {return crate::catalog_combat::eclipse::front(p).lines().any(|s|s=="K:Menace");}
        p.name == "Great Ugly-Looking Goblin"
            || p.before_specialization().lines().any(|s| s == "K:Menace")
            || p.script.contains(" | AddKeyword$ Menace | Description$ ")
                && p.script.contains(" have menace.")
            || p.script.contains("Affected$ Creature.Artifact+YouCtrl | AddKeyword$ Menace | AddTrigger$")
    }) {
        let mut field = vec![p.name];
        let mark = p.name == "Great Ugly-Looking Goblin";
        if mark { field.push("Runeclaw Bear"); }
        if p.name=="Gisa, the Hellraiser" { field.push("Walking Corpse"); }
        if p.name=="Bontu the Glorified" { field.splice(0..0, ["Swamp","Swamp","Memnite"]); }
        // A directly placed 0/0 has no draft counters. The anthem keeps
        // this attacker alive through the first state-based action.
        if p.name=="Pyretic Hunter" {field.insert(0,"Glorious Anthem");}
        if p.name=="Urza, Chief Artificer" {field.push("Memnite");}
        if p.name == "Demon Wall" { field.splice(0..0, ["Swamp"; 6]); }
        if p.name == "Iroas, God of Victory" { field.push("Savannah Lions"); }
        if p.name == "Piper of the Swarm" { field.push("Diseased Vermin"); }
        if p.name=="Angrath, Captain of Chaos" {field.push("Runeclaw Bear");}
        if p.name=="Artillery Enthusiast" {field.push("Runeclaw Bear");field.insert(0,"Bonesplitter");field.insert(0,"Forest");}
        if p.name=="Roshan, Hidden Magister" {field.extend(["Island";3]);}
        match p.name {
            "Ninja Teen" => field.extend(["Swamp","Swamp","Runeclaw Bear"]),
            "Rogue Class" => field.extend(["Island","Island","Swamp","Runeclaw Bear"]),
            _ => {}
        }
        let modular=p.name=="Arcbound Tracker";
        let crew = p.script.lines().any(|l| l.starts_with("K:Crew:"));
        if crew { field.insert(0, "Gigantosaurus"); }
        if p.script.contains("\nTypes:Enchantment\n") {
            field.push(match p.name {
                "Graf Harvest" => "Walking Corpse",
                "Blight Mound" => "Overgrown Pest",
                _ => "Savannah Lions",
            });
        }
        let s = serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":if modular{vec!["Mountain";3]}else{field.clone()},"hand":if modular{vec![p.name]}else if mark{vec!["Trial Mark"]}else if p.name=="Roshan, Hidden Magister"{vec!["Willbender"]}else{vec![]},"library":vec!["Island";8]},
            {"battlefield":["Wind Drake","Wind Drake","Wind Drake"],"library":vec!["Island";10]}],
            "start":{"turn":2,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(&mut db, &s).unwrap();
        let a = PlayerId(0);
        let b = PlayerId(1);
        if modular {
            g.submit(a,Action::cast(g.player(a).hand[0],vec![])).unwrap();
            for who in [a,b]{g.submit(who,Action::Pass).unwrap();}
            let id=*g.battlefield.last().unwrap();
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).controlled_since=0;
        }
        let original = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).def.name == *field.last().unwrap())
            .unwrap();
        if matches!(p.name,"Ninja Teen" | "Rogue Class") {
            let class = g.battlefield[0];
            let menace = |g: &mtg_engine::Game| g.card_view(original).keywords.contains(&mtg_engine::card::Keyword::Menace);
            assert!(!menace(&g));
            let level=g.legal_actions_of_card(a,class).into_iter()
                .find(|x|matches!(x,Action::Activate{..})).expect("class level 2");
            g.submit(a,level).unwrap();
            for who in [a,b]{g.submit(who,Action::Pass).unwrap();}
            assert_eq!(g.obj(class).form.class_level,2);
            assert!(menace(&g));
        }
        // Echoing Assault grants menace only to tokens. Attack with the original
        // Lions and inspect the newly attacking copy at the blocking decision.
        let attacker=if p.name=="Roshan, Hidden Magister" {
            let cast=g.legal_actions_of_card(a,g.player(a).hand[0]).into_iter().find(|x|matches!(x,Action::Cast{choices,..} if choices.face_down)).unwrap();
            g.submit(a,cast).unwrap();
            for who in [a,b]{g.submit(who,Action::Pass).unwrap();}
            let id=*g.battlefield.last().unwrap();
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).controlled_since=0;
            assert!(g.is_face_down(id));
            id
        } else {original};
        if mark {
            let menace = |g: &mtg_engine::Game, id| g.card_view(id).keywords.contains(&mtg_engine::card::Keyword::Menace);
            assert!(!menace(&g, attacker));
            g.submit(a, Action::cast(g.player(a).hand[0], vec![Target::Object(attacker)])).unwrap();
            for seat in [a,b] { g.submit(seat, Action::Pass).unwrap(); }
            assert_eq!(g.card_view(attacker).power, Some(3));
            assert!(menace(&g, attacker) && !menace(&g, g.battlefield[0]));
        }
        if p.name=="Ketramose, the New Dawn" {
            for _ in 0..6 {g.create_card(a,db.get("Island").unwrap(),mtg_engine::Zone::Exile);}
            g.refresh();
            assert!(!g.attack_candidates().contains(&attacker));
            g.create_card(a,db.get("Island").unwrap(),mtg_engine::Zone::Exile);
            g.refresh();
            assert!(g.attack_candidates().contains(&attacker));
        }
        if p.name=="Bontu the Glorified" {
            assert!(!g.attack_candidates().contains(&attacker));
            let activate = g.legal_actions_of_card(a,attacker).into_iter().find(|v|matches!(v,Action::Activate{..})).unwrap();
            g.submit(a,activate).unwrap();
            for _ in 0..16 {
                if matches!(g.pending(),Decision::Priority{..}) && g.stack.is_empty(){break}
                let (who,act)=scenario::default_answer(&g).unwrap();
                g.submit(who,act).unwrap();
            }
            assert!(g.attack_candidates().contains(&attacker));
            assert_eq!(g.player(b).life,19);
        }
        if p.name=="Artillery Enthusiast" {
            let gear=g.battlefield[1];
            let equip=g.legal_actions_of_card(a,gear).into_iter().find(|x|matches!(x,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(attacker)]])).unwrap();
            g.submit(a,equip).unwrap();
            for who in [a,b]{g.submit(who,Action::Pass).unwrap();}
        }
        if p.name == "Demon Wall" {
            let ability = g.legal_actions_of_card(a, attacker).into_iter()
                .find(|action| matches!(action, Action::Activate { .. })).unwrap();
            g.submit(a, ability).unwrap();
            for seat in [a, b] { g.submit(seat, Action::Pass).unwrap(); }
            assert_eq!(g.card_view(attacker).power, Some(5));
        }
        if crew {
            let action = g.legal_actions_of_card(a,attacker).into_iter()
                .find(|v| matches!(v,Action::Activate {..})).unwrap();
            g.submit(a,action).unwrap();
            for seat in [a,b] { g.submit(seat,Action::Pass).unwrap(); }
            assert!(g.is_creature(attacker));
        }
        for _ in 0..32 {
            match g.pending() {
                Decision::DeclareAttackers { player, .. } if player == a => {
                    g.submit(
                        a,
                        Action::DeclareAttackers {
                            attackers: vec![(attacker, Target::Player(b))],
                        },
                    )
                    .unwrap();
                }
                Decision::DeclareBlockers { .. } => break,
                Decision::PickOptions {player,options,..} if p.name=="Gitrog, Horror of Zhava" && options.contains(&mtg_engine::decision::Opt::No) => {
                    g.submit(player,Action::yes(false)).unwrap();
                }
                Decision::PickCards {player,min:0,..} if p.name=="Gitrog, Horror of Zhava" => {
                    g.submit(player,Action::PickCards{cards:vec![]}).unwrap();
                }
                Decision::PickOptions {player, purpose:mtg_engine::decision::Purpose::Optional,..}
                    if p.name=="Shakedown Heavy" => {
                    assert_eq!(player,b);
                    let mut draw=g.clone();
                    draw.submit(b,Action::PickOptions{picks:vec![0]}).unwrap();
                    for _ in 0..32{
                        if draw.step==mtg_engine::Step::Main2 {break}
                        let (who,action)=scenario::default_answer(&draw).unwrap();
                        draw.submit(who,action).unwrap();
                    }
                    assert_eq!(draw.step,mtg_engine::Step::Main2);
                    assert!(!draw.obj(attacker).tapped);
                    assert_eq!(draw.player(a).hand.len(),1);
                    assert_eq!(draw.player(b).life,20);
                    // Declining leaves the Ogre attacking, with menace.
                    g.submit(b,Action::PickOptions{picks:vec![1]}).unwrap();
                }
                _ => {
                    let (who, action) = scenario::default_answer(&g).unwrap();
                    g.submit(who, action).unwrap();
                }
            }
        }
        let Decision::DeclareBlockers { candidates, .. } = g.pending() else {
            panic!("{}", p.name)
        };
        if p.name=="Calculating Lich" {
            assert_eq!(g.player(b).life,19,"attack trigger before blocks");
        }
        if p.name=="Shakedown Heavy" {
            assert!(g.obj(attacker).tapped && g.player(a).hand.is_empty());
        }
        if p.name=="Blight Mound" {
            assert_eq!(g.card_view(original).power,Some(3));
        }
        if p.name=="Casey Jones, Back Alley Brute" {
            assert_eq!(g.obj(original).counters.values().sum::<i32>(),1);
            assert_eq!(g.player(b).life,19);
        }
        let echo=p.name=="Echoing Assault";
        let attacker=if echo {
            let copy=*g.battlefield.iter().find(|&&id|g.obj(id).token && g.obj(id).controller==a).expect("attacking copy");
            assert!(!g.card_view(original).keywords.contains(&mtg_engine::card::Keyword::Menace));
            assert!(g.card_view(copy).keywords.contains(&mtg_engine::card::Keyword::Menace));
            copy
        }else{attacker};
        assert_eq!(candidates.len(), 3);
        let assign = |n: usize| Action::DeclareBlockers {
            blocks: candidates.iter().take(n).map(|&x| (x, attacker)).collect(),
        };
        assert!(g.submit(b, assign(1)).is_err(), "{}", p.name);
        assert!(g
            .submit(
                b,
                Action::DeclareBlockers {
                    blocks: vec![(candidates[0], attacker); 2]
                }
            )
            .is_err());
        for n in [0, 2, 3] {
            if n==2 && p.name=="Sonorous Howlbonder" {
                assert!(g.clone().submit(b, assign(n)).is_err());
                continue;
            }
            let mut game = g.clone();
            game.submit(b, assign(n)).unwrap();
            for _ in 0..64 {
                if game.step == mtg_engine::Step::Main2 {
                    break;
                }
                let (who, act) = scenario::default_answer(&game).unwrap();
                game.submit(who, act).unwrap();
            }
            assert_eq!(game.step, mtg_engine::Step::Main2);
            let power = g.card_view(attacker).power.unwrap();
            // Each fresh Wind Drake needs two damage before trample can spill over.
            let damage = if n == 0 {
                power
            } else if crate::catalog_combat::eclipse::front(p).lines().any(|s| s == "K:Trample") {
                (power - 2 * n as i32).max(0)
            } else {
                0
            };
            let extra_loss = match p.name {
                "Bontu the Glorified" => 1,
                "Junji, the Midnight Sky" if n==3 => {assert!(!game.battlefield.contains(&attacker));2},
                "Indoraptor, the Perfect Hybrid" if n==3 => {assert!(!game.battlefield.contains(&attacker));power},
                _=>0
            };
            let class_loss = if p.name=="Ninja Teen" && n>0 {
                assert!(game.player(a).graveyard.iter().any(|&id|game.obj(id).moved_from==Some(attacker)));
                1
            } else { 0 };
            let guest_loss = if p.name == "Rapacious Guest" {
                assert_eq!(game.battlefield.contains(&attacker), n == 0);
                if n == 0 { 0 } else { power }
            } else { 0 };
            let lancer_died = p.name=="Locthwain Lancer" && n==3;
            if lancer_died {
                assert!(!game.battlefield.contains(&attacker));
                assert_eq!(game.player(a).hand.len(),1);
            }
            let bonebrute_loss = if p.name=="Hunted Bonebrute" && n>0 {
                assert!(!game.battlefield.contains(&attacker));
                assert!(game.player(a).graveyard.iter().any(|&id|game.obj(id).moved_from==Some(attacker)));
                3
            } else { 0 };
            assert_eq!(
                game.player(b).life,
                20 - damage - class_loss - extra_loss - guest_loss - bonebrute_loss - i32::from(p.name=="Casey Jones, Back Alley Brute") - if p.name == "Flaming Tyrannosaurus" && !game.battlefield.contains(&attacker) {power} else {0} - 2*i32::from(echo) - 2*i32::from(p.name=="Kari Zev, Skyship Raider") - i32::from(lancer_died) - i32::from(matches!(p.name,"Ghost-Spider, Gwen Stacy"|"Calculating Lich")) - 2*i32::from(p.name=="Assault Intercessor" && n>0) - p.script.lines().find_map(|l|l.strip_prefix("K:Mobilize:")).map_or(0, |n|n.parse::<i32>().unwrap()),
                "{} {n}",
                p.name
            );
        }
        support::record(p.name);
        checked += 1;
    }
    assert!(checked > 0);
    println!("Menace scripts checked: {checked}");
}
