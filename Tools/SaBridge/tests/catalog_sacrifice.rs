mod support;

use mtg_engine::{scenario, Action, Decision, ObjectId, PlayerId, Target};
use mtgb_sa::{catalog_db, Activation, CARDS};
use serde_json::json;
use std::sync::Arc;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn paid(template: &Action, picks: Vec<ObjectId>) -> Action {
    let mut action = template.clone();
    let Action::Activate { choices, .. } = &mut action else {
        unreachable!()
    };
    choices.sacrifice.clear();
    choices.cost_picks = vec![picks];
    action
}

#[test]
fn choose_one_permanent_and_pay_before_resolution() {
    let mut db = catalog_db(&[
        "Name:Test Atog\nManaCost:1\nTypes:Creature Atog\nPT:1/1",
        "Name:Test Goblin\nManaCost:R\nTypes:Creature Goblin\nPT:1/1",
        "Name:Test Zombie\nManaCost:B\nTypes:Creature Zombie\nPT:1/1",
        "Name:Test Beast\nManaCost:G\nTypes:Creature Beast\nPT:1/1",
        "Name:Test Defender\nManaCost:W\nTypes:Creature Human\nPT:1/1\nK:Defender",
        "Name:Test Relic\nManaCost:1\nTypes:Artifact",
        "Name:Test Token\nManaCost:1\nTypes:Creature Soldier\nPT:1/1",
        "Name:Test Target\nManaCost:2\nTypes:Creature Human\nPT:1/9\nK:Flying",
        "Name:Test Enchantment\nManaCost:1\nTypes:Enchantment",
        "Name:Test Elemental\nManaCost:R\nTypes:Creature Elemental\nPT:1/1",
    ]);
    let mut count = 0;
    for p in CARDS {
        if p.chain.is_some_and(|c| c.target == "spend_altar") {
            let g = scenario::build(&mut db, &serde_json::from_value(json!({
                "name":p.name, "players":[
                    {"hand":["Forest","Test Beast"], "battlefield":[p.name,"Test Beast","Test Target","Forest"]},
                    {"hand":["Swamp"], "battlefield":["Test Beast"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap()).unwrap();
            let src = g.battlefield[0];
            let template = g.legal_actions_of_card(A, src).into_iter()
                .find(|a|matches!(a,Action::Activate{..})).unwrap();
            let candidates: Vec<_> = g.player(A).hand.iter().chain(&g.player(B).hand)
                .chain(&g.battlefield).copied().collect();
            let mut valid = 0;
            for &discard in &candidates {
                for &sac in &candidates {
                    let mut branch = g.clone();
                    let mut action = template.clone();
                    let Action::Activate { choices, .. } = &mut action else { unreachable!() };
                    choices.sacrifice.clear();
                    choices.discard.clear();
                    choices.cost_picks = vec![vec![discard],vec![sac]];
                    let ok = g.player(A).hand.contains(&discard) && g.battlefield[1..3].contains(&sac);
                    assert_eq!(branch.submit(A,action).is_ok(),ok,"{discard:?} {sac:?}");
                    assert_eq!(branch.obj(src).tapped,ok);
                    assert_eq!(branch.player(A).life,if ok {18} else {20});
                    assert_eq!(branch.player(A).graveyard.len(),if ok {2} else {0});
                    assert_eq!(branch.stack.len(),usize::from(ok));
                    assert!(!branch.battlefield.iter().any(|&id| branch.obj(id).token));
                    if ok {
                        valid += 1;
                        assert!(!branch.battlefield.contains(&sac));
                        assert!(!branch.player(A).hand.contains(&discard));
                    } else {
                        assert_eq!(branch.battlefield,g.battlefield);
                        assert_eq!(branch.player(A).hand,g.player(A).hand);
                    }
                }
            }
            assert_eq!(valid,4);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c| c.event=="token_event" && matches!(c.target,"sac_land"|"oven"|"trader")) {
            let land_cost = p.chain.unwrap().target=="sac_land";
            let board = if land_cost { [p.name,"Forest","Island","Mountain","Test Beast"] }
                else { [p.name,"Test Beast","Test Target","Test Atog","Forest"] };
            let g = scenario::build(&mut db, &serde_json::from_value(json!({
                "name":p.name, "players":[
                    {"battlefield":board},
                    {"battlefield":["Forest","Test Beast"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap()).unwrap();
            let action = g.legal_actions_of_card(A, g.battlefield[0]).into_iter()
                .find(|a|matches!(a,Action::Activate{..})).unwrap();
            for (i, &land) in g.battlefield.iter().enumerate() {
                let mut branch = g.clone();
                let valid = (1..=3).contains(&i);
                assert_eq!(branch.submit(A,paid(&action,vec![land])).is_ok(),valid);
                if !valid {continue;}
                assert!(!branch.battlefield.contains(&land));
                assert_eq!(branch.stack.len(),1);
                assert!(!branch.battlefield.iter().any(|&id|branch.obj(id).token));
                branch.submit(A,Action::Pass).unwrap();
                branch.submit(B,Action::Pass).unwrap();
                let expected=if land_cost || (p.chain.unwrap().target=="oven" && i==2){2}else{1};
                assert_eq!(branch.battlefield.iter().filter(|&&id|branch.obj(id).token).count(),expected,"{}",p.name);
                assert_eq!(branch.player(A).life, if p.chain.unwrap().target=="trader"{19}else{20});
            }
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c|c.target=="SacRegen") {
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Test Beast","Test Goblin","Test Relic"]},
                {"battlefield":["Test Beast"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let src=g.battlefield[0];
            let action=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
            for (index,&id) in g.battlefield.iter().enumerate(){
                let mut copy=g.clone();
                let valid=matches!(index,1|2);
                assert_eq!(copy.submit(A,paid(&action,vec![id])).is_ok(),valid);
                if valid {assert!(!copy.battlefield.contains(&id));assert_eq!(copy.stack.len(),1);}
            }
            support::record(p.name);count+=1;continue;
        }
        if let Some(c)=p.chain.filter(|c|c.target=="Lumber"
            || c.event=="costed_mana" && matches!(c.cost,"goblin"|"sacrifice"|"scrap"|"cleric")
            || c.event=="land_mana" && c.cost.split(',').any(|op|op=="sacrifice")) {
            let index=c.cost.split(',').position(|op|op=="sacrifice").unwrap_or(0);
            let eligible=match c.cost {"sac"=>"Forest","goblin"=>"Test Goblin","scrap"=>"Test Relic",_=>"Test Beast"};
            let mut game=scenario::build(&mut db,&serde_json::from_value(json!({
                "name":p.name,"players":[{"battlefield":[p.name,eligible,eligible,"Test Enchantment"]},
                {"battlefield":[eligible]}],"start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap()).unwrap();
            let source=game.battlefield[0];
            let action=game.legal_mana_actions(A,&|s|s==source).into_iter()
                .find(|a| matches!(a,Action::ActivateMana{index:i,..} if *i==index)).unwrap();
            game.submit(A,action).unwrap();
            let Decision::PickCards{options,min:1,max:1,..}=game.pending() else {panic!("{}",p.name)};
            assert!(game.stack.is_empty());
            assert_eq!(game.player(A).pool.counts(),[0;6]);
            for &id in &game.battlefield {
                let ok=game.obj(id).controller==A && (game.obj(id).card.name==eligible ||
                    id==source && matches!(p.name,"Skirk Prospector"|"Krark-Clan Ironworks"));
                assert_eq!(options.contains(&id),ok,"{} {:?}",p.name,id);
                let mut paid=game.clone();
                assert_eq!(paid.submit(A,Action::PickCards{cards:vec![id]}).is_ok(),ok);
                if ok {
                    assert!(paid.stack.is_empty() && !paid.battlefield.contains(&id));
                    assert_eq!(paid.player(A).graveyard.len(),1);
                    assert_eq!(paid.player(A).pool.counts().iter().sum::<u32>(),c.ops[index].0.len() as u32);
                    if c.event=="land_mana" {
                        assert!(paid.obj(source).tapped);
                        assert_eq!(paid.player(A).pool.counts(),[0,0,2,0,0,0]);
                    }
                }
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="pairs168") && matches!(p.name,"Flesh-Eater Imp"|"Seismic Monstrosaur") {
            let land=p.script.contains("Sac<1/Land>");
            let g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Memnite","Mountain","Forest","Forest","Island"],"library":["Island"]},
                {"battlefield":["Memnite","Mountain"],"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let id=g.battlefield[0];
            let act=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
            for (j,&t) in g.battlefield.iter().enumerate(){
                let mut fork=g.clone();
                let ok=if land {(2..6).contains(&j)}else{j<2};
                assert_eq!(fork.submit(A,paid(&act,vec![t])).is_ok(),ok,"{} {j}",p.name);
                if !ok{assert_eq!(fork.battlefield,g.battlefield);continue;}
                assert_eq!(fork.stack.len(),1);
                assert!(!fork.battlefield.contains(&t));
                assert_eq!(fork.obj(fork.player(A).graveyard[0]).moved_from,Some(t));
                assert!(fork.player(A).hand.is_empty());
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        let fixed = p.activation.filter(|s| s.choose_sacrifice);
        let chain = p.chain.filter(|c| {
            c.event == "target_activate"
                && p.script.contains("Sac<1/")
                && !p.script.contains("Sac<1/CARDNAME")
        });
        // Token generators choose the same individual sacrifice. They carry
        // no target and their post-payment effects are verified in catalog_tokens.
        let token_payment = p.chain.is_some_and(|c| c.event=="token_event" && c.target.starts_with("payment_"))
            && p.script.lines().any(|s|s.starts_with("A:AB$ Token") && s.contains("Sac<1/") && !s.contains("Sac<1/CARDNAME"));
        if fixed.is_none() && chain.is_none() && !token_payment {
            continue;
        }
        let name = p.name;
        let oracle = p
            .script
            .split_once("Oracle:")
            .unwrap()
            .1
            .rsplit(r"\n")
            .next()
            .unwrap();
        let (cost, effect) = oracle.trim_end().split_once(": ").unwrap();
        let (mana, what) = cost.split_once("Sacrifice ").unwrap();
        let lands: Vec<_> = mana
            .split('{')
            .skip(1)
            .flat_map(|part| match part.split('}').next().unwrap() {
                "T" => vec![],
                "B" => vec!["Swamp"],
                "U" => vec!["Island"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                "W" => vec!["Plains"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        let mut field = vec![
            name,
            "Test Goblin",
            "Test Zombie",
            "Test Beast",
            "Test Defender",
            "Test Relic",
            "Test Token",
            "Steel Wall",
            "Grizzly Bears",
            "Forest",
            "Island",
        ];
        // Add a matching permanent without increasing the available mana.
        field[10] = match what {
            "an Atog creature" => "Test Atog",
            "a blue creature" => "Wind Drake",
            "an enchantment" => "Test Enchantment",
            "an Elemental" => "Test Elemental",
            "a Swamp" => "Swamp",
            _ => "Island",
        };
        let mana_start = field.len();
        field.extend_from_slice(&lands);
        let s = serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field,"library":["Plains","Forest"]},
            {"battlefield":["Test Target",(if chain.is_some_and(|c|c.target=="Land.nonBasic") {"Mana Confluence"} else {"Forest"}),"Test Enchantment","Test Relic"],"library":["Island","Island"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(&mut db, &s).unwrap();
        if p.script.contains("ActivationPhases$ Upkeep |") {
            assert!(g.legal_actions_of_card(A,g.battlefield[0]).iter().all(|a| !matches!(a,Action::Activate{..})));
            while g.active!=A || g.step!=mtg_engine::Step::Upkeep {
                assert!(g.turn<=6);
                let (seat,answer)=scenario::default_answer(&g).unwrap();
                g.submit(seat,answer).unwrap();
            }
        }
        if name=="Fungus Elemental" {
            assert!(g.legal_actions_of_card(A,g.battlefield[0]).is_empty());
            let mut state=json!({"name":name,"players":[{"battlefield":field,"hand":[name],"library":["Island"]},{"battlefield":["Test Target"],"library":["Forest"]}],"start":{"turn":5,"active":0,"phase":"main1"}});
            let row=state["players"][0]["battlefield"].as_array_mut().unwrap();
            row.remove(0);
            row.extend(vec![json!("Forest");4]);
            g=scenario::build(&mut db,&serde_json::from_value(state).unwrap()).unwrap();
            g.submit(A,Action::cast(g.player(A).hand[0],vec![])).unwrap();
            for seat in [A,B]{g.submit(seat,Action::Pass).unwrap();}
            let src=*g.battlefield.last().unwrap();
            let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
            let (pool,n)=g.cost_pick_pool(A,&act,0).unwrap();
            assert_eq!(n,1);
            assert!(pool.len()>1);
            for victim in pool{
                assert_eq!(g.obj(victim).card.name,"Forest");
                let mut branch=g.clone();
                if branch.submit(A,paid(&act,vec![victim])).is_ok(){
                    assert!(!branch.battlefield.contains(&victim)&&branch.stack.len()==1);
                }else{assert!(!g.obj(victim).tapped);}
            }
            assert!(g.clone().submit(A,paid(&act,vec![src])).is_err());
            support::record(name);
            count+=1;
            continue;
        }
        let ids = g.battlefield.clone();
        let src = ids[0];
        Arc::make_mut(&mut g.objects[ids[6].0 as usize]).token = true;
        for &id in &ids[9..mana_start] {
            Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        }
        let enemy = ids[field.len()];
        if name=="Elven Palisade" {
            while !matches!(g.pending(),Decision::DeclareAttackers{..}){
                let (who,act)=scenario::default_answer(&g).unwrap();g.submit(who,act).unwrap();
            }
            g.submit(A,Action::DeclareAttackers{attackers:vec![(ids[1],Target::Player(B))]}).unwrap();
        }
        let target = if let Some(c) = chain {
            match c.target {
                "Frontier158"|"Frontier164"=>None,
                "Frontier161"=>Some(Target::Object(ids[1])),
                "Frontier114"=>Some(Target::Object(ids[field.len()+3])),
                "Frontier109"|"Frontier112"|"Frontier162"|"Frontier181"|"Frontier186"|"Frontier189"=>Some(Target::Object(enemy)),
                "Creature.YouCtrl" => Some(Target::Object(ids[1])),
                "Land" | "Land.nonBasic" => Some(Target::Object(ids[field.len() + 1])),
                "Enchantment" => Some(Target::Object(ids[field.len() + 2])),
                "Artifact" => Some(Target::Object(ids[field.len() + 3])),
                "Player" | "Opponent" | "Player,Planeswalker" => Some(Target::Player(B)),
                "Self" => None,
                t if t.starts_with("Seats:") || t.starts_with("Group:") => None,
                "Permanent" | "Creature" | "Creature.nonBlack" | "Creature.withFlying" => {
                    Some(Target::Object(enemy))
                }
                t => panic!("add sacrifice target fixture for {name}: {t}"),
            }
        } else if effect.contains("any target") {
            Some(Target::Player(B))
        } else if effect.contains("target creature") {
            Some(Target::Object(enemy))
        } else {
            None
        };
        let action = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| {
                matches!(a,
            Action::Activate {choices,..} if choices.targets.iter().flatten().copied().eq(target))
            })
            .unwrap_or_else(|| panic!("no activation for {name}"));
        let (pool, n) = g.cost_pick_pool(A, &action, 0).unwrap();
        assert_eq!(n, 1);
        assert!(g.cost_pick_pool(A, &action, 1).is_none());
        assert!(
            !pool.is_empty() && pool.iter().all(|id| ids[..field.len()].contains(id)),
            "{name}"
        );
        let eligible = match what {
            "a permanent" => vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            "a nontoken permanent" => vec![1, 2, 3, 4, 5, 7, 8, 9, 10],
            "a nonland permanent" | "an artifact or creature" | "another artifact or creature"
            | "another creature or artifact" | "an artifact or another creature" => vec![1, 2, 3, 4, 5, 6, 7, 8],
            "another creature or an enchantment" => vec![1, 2, 3, 4, 6, 7, 8],
            "a blue creature" => vec![10],
            "a non-Ooze creature" | "a creature" | "another creature" => vec![1, 2, 3, 4, 6, 7, 8],
            "an artifact" | "another artifact" => vec![5, 7],
            "an artifact or land" => vec![5, 7, 9, 10],
            "a land" => vec![9, 10],
            "a Forest" => vec![9],
            "a basic land"=>vec![9,10],
            "an Atog creature"=>vec![10],
            "a red or white creature"=>vec![1,4],
            "an enchantment" | "an Elemental" | "a Swamp" => vec![10],
            "a Human" => vec![4],
            "a Goblin" => vec![1],
            "a Zombie" => vec![2],
            "a Beast" => vec![3],
            "a creature with defender" => vec![4, 7],
            "a Wall" => vec![7],
            "a token" => vec![6],
            _ => panic!("{name}: {what}"),
        };
        for i in 1..mana_start {
            assert_eq!(
                pool.contains(&ids[i]),
                eligible.contains(&i),
                "{name}: {}",
                field[i]
            );
        }
        let types = p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("Types:"))
            .unwrap();
        let has = |word| types.split_whitespace().any(|t| t == word);
        let self_allowed = match what {
            "a permanent" | "a nontoken permanent" | "a nonland permanent" => true,
            "a creature" => has("Creature"),
            "an artifact or creature" => has("Creature") || has("Artifact"),
            "an artifact" | "an artifact or land" => has("Artifact"),
            "a creature with defender" => p.script.lines().any(|s| s == "K:Defender"),
            "a Goblin" | "a Zombie" | "a Beast" | "a Wall" | "a Human" => has(&what[2..]),
            "an Elemental" => has("Elemental"),
            "an Atog creature"=>has("Atog"),
            _ => false,
        };
        assert_eq!(pool.contains(&src), self_allowed, "{name}");
        assert_eq!(
            g.check_action(A, &paid(&action, vec![src])).is_ok(),
            self_allowed,
            "{name}"
        );
        for invalid in [vec![], vec![enemy], vec![ids[eligible[0]]; 2]] {
            assert!(
                g.check_action(A, &paid(&action, invalid)).is_err(),
                "{name}"
            );
        }
        if !lands.is_empty() {
            let mut short = g.clone();
            Arc::make_mut(&mut short.objects[ids[mana_start].0 as usize]).tapped = true;
            assert!(short.check_action(A, &action).is_err(), "{name}");
        }
        if mana.contains("{T}") {
            let mut tapped = g.clone();
            Arc::make_mut(&mut tapped.objects[src.0 as usize]).tapped = true;
            assert!(tapped.check_action(A, &action).is_err(), "{name}");
        }
        for victim in pool {
            let mut trial = g.clone();
            trial
                .submit(A, paid(&action, vec![victim]))
                .unwrap_or_else(|e| panic!("{name}: {victim:?} {e}"));
            assert!(!trial.battlefield.contains(&victim), "{name}");
            assert_eq!(trial.battlefield.len() + 1, g.battlefield.len(), "{name}");
            assert_eq!(trial.battlefield.contains(&src), victim != src, "{name}");
            assert_eq!(
                trial.player(A).graveyard.len(),
                usize::from(victim != ids[6]),
                "{name}"
            );
            assert_eq!(trial.stack.len(), 1);
            assert_eq!(trial.stack[0].source, src);
            assert_eq!(trial.player(A).life, 20);
            assert_eq!(trial.player(B).life, 20);
            assert!(trial.player(A).hand.is_empty());
            assert_eq!(trial.obj(enemy).damage, 0);
            if victim != src {
                assert_eq!(trial.obj(src).tapped, mana.contains("{T}"), "{name}");
            }
            for &land in &ids[mana_start..field.len()] {
                assert!(victim == land || trial.obj(land).tapped, "{name}");
            }
            // Modular resolution, including target loss, is independently required
            // by catalog_modular. Check every possible payment here before priority.
            let Some(spec) = fixed else { continue };
            for _ in 0..2 {
                let Decision::Priority { player } = trial.pending() else {
                    panic!("{name}")
                };
                trial.submit(player, Action::Pass).unwrap();
            }
            assert!(trial.stack.is_empty());
            assert_eq!(trial.pending(), Decision::Priority { player: A });
            match spec.effect {
                Activation::Draw(1) => {
                    assert_eq!(effect, "Draw a card.");
                    assert_eq!(trial.player(A).hand.len(), 1, "{name}");
                }
                Activation::GainLife(n) => {
                    assert_eq!(effect, format!("You gain {n} life."));
                    assert_eq!(trial.player(A).life, 20 + n as i32, "{name}");
                }
                Activation::DealDamage(n) => {
                    assert!(effect.contains(&format!("deals {n} damage")));
                    if target == Some(Target::Player(B)) {
                        assert_eq!(trial.player(B).life, 20 - n as i32, "{name}");
                    } else {
                        assert_eq!(trial.obj(enemy).damage, n as i32, "{name}");
                    }
                }
                _ => panic!("{name}"),
            }
        }
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn full_payment_pool_outlives_the_action_samples() {
    let mut db = catalog_db(&[]);
    let mut field = vec!["Claws of Gix"];
    field.extend(vec!["Forest"; 80]);
    let s = serde_json::from_value(json!({"name":"many permanents","players":[
        {"battlefield":field,"library":["Plains","Forest"]},
        {"library":["Island","Island"]}],
        "start":{"turn":5,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(&mut db, &s).unwrap();
    let src = g.battlefield[0];
    let actions = g.legal_actions_of_card(A, src);
    let action = actions
        .iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    let (pool, n) = g.cost_pick_pool(A, action, 0).unwrap();
    assert_eq!((pool.len(), n), (81, 1));
    let victim = pool
        .into_iter()
        .find(|v| {
            !actions.iter().any(|a| {
                matches!(a,
        Action::Activate{choices,..} if choices.sacrifice.contains(v) ||
        choices.cost_picks.iter().flatten().any(|p| p==v))
            })
        })
        .unwrap();
    g.submit(A, paid(action, vec![victim])).unwrap();
    assert!(!g.battlefield.contains(&victim));
    assert_eq!(g.battlefield.len(), 80);
}
