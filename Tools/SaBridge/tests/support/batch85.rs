use super::*;

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let chain = p.chain.unwrap();
    let n = if chain.event=="pairs168" {
        p.script.lines().find_map(|l|l.strip_prefix("K:Soulshift:").or_else(||l.strip_prefix("K:Afterlife:"))).unwrap().parse().unwrap()
    } else {chain.ops[0].1};
    if chain.ops.iter().any(|op|op.0=="Extort") {
        for land in ["Plains", "Swamp", "Island"] {
            let mut g = scenario::build(db, &serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,land],"hand":[BEAR],"library":["Forest"]},
                {"hand":[CANTRIP],"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let mut other = g.clone();
            other.submit(A, Action::Pass).unwrap();
            play(&mut other,B,None);
            assert_eq!(other.stack.len(),1);
            play(&mut g,A,None);
            assert_eq!(g.stack.len(),2);
            resolve(&mut g);
            if land == "Island" {
                assert!(matches!(g.pending(), Decision::Priority{..}));
                assert_eq!((g.player(A).life,g.player(B).life),(20,20));
                continue;
            }
            for pick in [0,1] {
                let mut fork = g.clone();
                fork.submit(A,Action::PickOptions{picks:vec![pick]}).unwrap();
                assert_eq!(fork.obj(find(&fork,land,A)).tapped,pick==0);
                assert_eq!((fork.player(A).life,fork.player(B).life),if pick==0 {(21,19)} else {(20,20)});
                resolve(&mut fork);
                find(&fork,BEAR,A);
            }
        }
        if chain.target=="Extort" { return; }
    }
    for legal in [true,false] {
        let mut grave=vec![BEAR.to_string(),format!("Module Spirit{}",n+1)];
        if chain.target=="Afterlife" { grave.clear(); }
        else if legal { grave.extend(["Lantern Kami".to_string(),format!("Module Spirit{n}")]); }
        let mut g = scenario::build(db, &serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":[p.name],"graveyard":grave,"library":["Forest"]},
            {"hand":[KILL,"Module Exile"],"graveyard":["Lantern Kami"],"library":["Island"]}],
            "start":{"turn":4,"active":1,"phase":"main1"}})).unwrap()).unwrap();
        let src = find(&g,p.name,A);
        play(&mut g,B,Some(src));
        resolve(&mut g);
        assert!(g.player(A).graveyard.contains(&g.obj(src).moved_to.unwrap()));
        if chain.target=="Afterlife" {
            assert_eq!(g.stack.len(),1);
            resolve(&mut g);
            assert_eq!(g.battlefield.len(),n as usize);
            for &id in &g.battlefield {
                let obj=g.obj(id);
                assert!(obj.token && obj.controller==A && !obj.tapped);
                assert_eq!(obj.card.name,"Spirit Token");
                assert_eq!(stats(&g,id),[1,1,0]);
                use mtg_engine::mana::Color;
                assert!(obj.def.colors.len()==2 && obj.def.colors.contains(&Color::W) && obj.def.colors.contains(&Color::B));
                assert!(obj.def.keywords.contains(&mtg_engine::card::Keyword::Flying));
            }
            return;
        }
        if chain.ops.iter().filter(|op|op.0=="Soulshift").count()==2 &&
           matches!(g.pending(),Decision::PickOptions{player:A,min:2,max:2,..}) {
            g.submit(A,Action::PickOptions{picks:vec![1,0]}).unwrap();
        }
        if !legal {
            assert!(g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}),"{:?}",g.pending());
            continue;
        }
        if chain.ops.iter().filter(|op|op.0=="Soulshift").count()==2 {
            repeated(g);
            continue;
        }
        let Decision::PickTargets{player:A,min:1,max:1,options,..}=g.pending() else {panic!("{:?}",g.pending())};
        assert_eq!(options.len(),2);
        for &id in &g.player(A).graveyard[2..4] {
            assert!(options.contains(&Target::Object(id)));
            let mut selected=g.clone();
            selected.submit(A,Action::PickTargets{targets:vec![Target::Object(id)]}).unwrap();
            assert_eq!(selected.stack.len(),1);
            let mut gone=selected.clone();
            play(&mut gone,B,Some(id));
            resolve(&mut gone);
            resolve(&mut gone);
            assert!(gone.player(A).hand.is_empty() && !gone.player(A).graveyard.contains(&id));
            resolve(&mut selected);
            for pick in [0,1] {
                let mut fork=selected.clone();
                fork.submit(A,Action::PickOptions{picks:vec![pick]}).unwrap();
                assert_eq!(fork.player(A).graveyard.contains(&id),pick==1);
                assert_eq!(fork.player(A).hand.len(),1-pick);
                if pick==0 { assert_eq!(fork.obj(id).moved_to,Some(fork.player(A).hand[0])); }
            }
        }
    }
}

fn repeated(mut g:Game) {
    let ids=g.player(A).graveyard[2..4].to_vec();
    for id in &ids {
        let Decision::PickTargets{player:A,min:1,max:1,options,..}=g.pending() else {panic!("{:?}",g.pending())};
        assert_eq!(options.len(),2);
        assert!(ids.iter().all(|&i| options.contains(&Target::Object(i))));
        g.submit(A,Action::PickTargets{targets:vec![Target::Object(*id)]}).unwrap();
    }
    assert_eq!(g.stack.len(),2);
    for choices in [[0,0],[1,0],[0,1],[1,1]] {
        let mut fork=g.clone();
        for (i,pick) in choices.into_iter().enumerate() {
            resolve(&mut fork);
            fork.submit(A,Action::PickOptions{picks:vec![pick]}).unwrap();
            assert_eq!(fork.player(A).graveyard.contains(&ids[1-i]),pick==1);
        }
        assert_eq!(fork.player(A).hand.len(),2-choices.iter().sum::<usize>());
    }
}
