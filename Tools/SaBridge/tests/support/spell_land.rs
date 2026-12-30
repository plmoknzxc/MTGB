use super::*;

fn setup_faces(db:&mut CardDb,p:&Printing,mine:Vec<&str>,enemy:Vec<&str>,next:&str)->Game {
    let state=json!({"name":p.name,"players":[
        {"battlefield":mine,"hand":[p.name,next],"library":["Island","Island"],"graveyard":["Forest","Island"]},
        {"battlefield":enemy,"library":["Island","Island"],"graveyard":[BEAR]}],
        "start":{"turn":4,"active":0,"phase":"main1"}});
    scenario::build(db,&serde_json::from_value(state).unwrap()).unwrap()
}

fn verify_pair(db:&mut CardDb,p:&Printing) {
    let optional=p.name=="Bridgeworks Battle";
    let bite=p.name=="Stump Stomp";
    let mut field=vec!["Forest";if bite {2}else{3}];
    field.extend(["Runeclaw Bear",GIANT]);
    let mut enemies=vec!["Runeclaw Bear",GIANT];
    if bite {enemies.push("Module Walker");}
    let g=setup_faces(db,p,field,enemies,KILL);
    let hand=g.player(A).hand[0];
    let own=find(&g,"Runeclaw Bear",A);
    let other=find(&g,"Runeclaw Bear",B);
    let targets=|a,b|vec![Target::Object(a),Target::Object(b)];
    assert!(g.check_action(A,&Action::cast(hand,targets(other,own))).is_err());
    assert!(g.check_action(A,&Action::cast(hand,targets(own,own))).is_err());
    let mut combinations=std::collections::BTreeSet::new();
    for action in g.legal_actions_of_card(A,hand) {
        let Action::Cast{ref choices,..}=action else {continue};
        let [left,right]=choices.targets.as_slice() else {panic!("missing target group")};
        let [Target::Object(id)]=left.as_slice() else {panic!()};
        let attacker=*id;
        let victim=match right.as_slice(){
            [] if optional=>None,
            [Target::Object(id)]=>Some(*id),
            _=>panic!("illegal second target")
        };
        assert_eq!(g.obj(attacker).controller,A);
        if let Some(id)=victim {assert_eq!(g.obj(id).controller,B);}
        assert!(combinations.insert((attacker.0,victim.map(|id|id.0))));
        let mut h=g.clone();
        h.submit(A,action).unwrap();
        resolve(&mut h);
        if attacker!=own {continue;}
        if victim==Some(other){
            assert!(!h.battlefield.contains(&other));
            assert_eq!(h.battlefield.contains(&own),optional||bite);
            if optional {assert_eq!(h.obj(own).damage,2);}
            if bite {assert_eq!(h.obj(own).damage,0);}
        }
        if optional && (victim.is_none() || victim==Some(other)) {
            assert_eq!(stats(&h,own),[4,4,0]);
            advance(&mut h,|s|s.turn>4);
            assert_eq!(stats(&h,own),[2,2,0]);
        }
        if bite {
            let walker=find(&h,"Module Walker",B);
            assert_eq!(h.obj(walker).counters[&CounterKind::loyalty()],if victim==Some(walker){8}else{10});
        }
    }
    assert_eq!(combinations.len(),if optional||bite {6}else{4});
    // If either creature is removed in response, no fight damage is dealt.
    for removed in [own,other] {
        let mut h=g.clone();
        let action=h.legal_actions_of_card(A,hand).into_iter().find(|a|matches!(a,
            Action::Cast{choices,..} if choices.targets.iter().flatten().copied().collect::<Vec<_>>()==targets(own,other))).unwrap();
        h.submit(A,action).unwrap();
        assert!(matches!(h.pending(),Decision::Priority{player:A}));
        play(&mut h,A,Some(removed));
        resolve(&mut h);
        resolve(&mut h);
        let survivor=if removed==own {other}else{own};
        assert_eq!(h.obj(survivor).damage,0);
        if optional && survivor==own {assert_eq!(stats(&h,own),[4,4,0]);}
    }
}

pub fn verify(db:&mut CardDb,p:&Printing) {
    assert!(p.modal.is_some_and(|m|!m.front_land));
    match p.name {
        "Hagra Mauling"=>{
            for basic in [true,false] {
                for lands in 2..=4 {
                    let mut opp=vec![BEAR];
                    if basic {opp.push("Forest");}
                    let mut g=setup_faces(db,p,vec!["Swamp";lands],opp,RELIC);
                    let id=find(&g,BEAR,B);
                    let spell=Action::cast(g.player(A).hand[0],vec![Target::Object(id)]);
                    let cost=if basic {4}else{3};
                    assert_eq!(g.submit(A,spell).is_ok(),lands>=cost);
                    if lands>=cost {
                        assert_eq!(g.battlefield.iter().filter(|&&k|g.obj(k).tapped).count(),cost);
                        resolve(&mut g);
                        assert!(!g.battlefield.contains(&id));
                        assert_eq!(g.player(B).graveyard.len(),2);
                    }
                }
            }
        }
        "Kabira Takedown"=>{
            for amount in 0..=3 {
                let mut own=vec!["Plains";2];
                own.extend(vec![BEAR;amount]);
                for target in [BEAR,"Module Walker"] {
                    let mut g=setup_faces(db,p,own.clone(),vec![BEAR,"Module Walker"],RELIC);
                    let id=find(&g,target,B);
                    play(&mut g,A,Some(id));
                    resolve(&mut g);
                    if target==BEAR {assert_eq!(g.obj(id).damage as usize,amount);}
                    else {assert_eq!(g.obj(id).counters[&CounterKind::loyalty()],10-amount as i32);}
                }
            }
        }
        "Spikefield Hazard"=>{
            for same_turn in [false,true] {
                let mut g=setup_faces(db,p,vec!["Mountain"],vec![BEAR],KILL);
                let id=find(&g,BEAR,B);
                play(&mut g,A,Some(id));
                resolve(&mut g);
                assert_eq!(g.obj(id).damage,1);
                if !same_turn {advance(&mut g,|s|s.turn>4 && matches!(s.pending(),Decision::Priority{player:A}));}
                play(&mut g,A,Some(id));
                resolve(&mut g);
                assert_eq!(g.player(B).graveyard.len(),if same_turn {1}else{2});
                assert_eq!(g.player(B).exile.iter().any(|&k|g.obj(k).card.name==BEAR),same_turn);
            }
            let mut g=setup_faces(db,p,vec!["Mountain"],vec![],RELIC);
            g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Player(B)])).unwrap();
            resolve(&mut g);
            assert_eq!(g.player(B).life,19);
        }
        "Boggart Trawler"=>{
            for seat in [A,B] {
                let mut g=setup_faces(db,p,vec!["Swamp";3],vec![],RELIC);
                play(&mut g,A,None);
                resolve(&mut g);
                assert!(matches!(g.pending(),Decision::PickTargets{..}));
                g.submit(A,Action::PickTargets{targets:vec![Target::Player(seat)]}).unwrap();
                resolve(&mut g);
                assert_eq!(g.player(A).graveyard.len(),if seat==A {0}else{2});
                assert_eq!(g.player(B).graveyard.len(),if seat==B {0}else{1});
                assert_eq!(g.player(seat).exile.len(),if seat==A {2}else{1});
            }
        }
        "Umara Wizard"=>{
            for (follow,trigger) in [(CANTRIP,true),(GAIN,true),("Module Wizard",true),(BEAR,false),(RELIC,false)] {
                let mut g=setup_faces(db,p,vec!["Island";5],vec![],follow);
                play(&mut g,A,None);
                resolve(&mut g);
                let id=find(&g,p.name,A);
                play(&mut g,A,None);
                assert_eq!(g.stack.len(),1+usize::from(trigger));
                if trigger {resolve(&mut g);}
                resolve(&mut g);
                let has_flying=|state:&Game| state.characteristics(id).keywords.contains(&mtg_engine::card::Keyword::Flying);
                assert_eq!(has_flying(&g),trigger);
                advance(&mut g,|s|s.turn>4);
                assert!(!has_flying(&g));
            }
        }
        "Blackbloom Rogue" => {
            for grave in [7,8,9] {
                let state=json!({"name":p.name,"players":[
                    {"hand":[p.name,"Module Exile"],"graveyard":vec![BEAR;10],"battlefield":vec!["Swamp";3]},
                    {"graveyard":vec![BEAR;grave]}],
                    "start":{"turn":4,"active":0,"phase":"main1"}});
                let mut g=scenario::build(db,&serde_json::from_value(state).unwrap()).unwrap();
                play(&mut g,A,None);
                resolve(&mut g);
                let id=find(&g,p.name,A);
                assert_eq!(stats(&g,id),[if grave>=8 {5}else{2},3,0]);
                let target=g.player(B).graveyard[0];
                play(&mut g,A,Some(target));
                resolve(&mut g);
                assert_eq!(stats(&g,id),[if grave>8 {5}else{2},3,0]);
            }
        }
        "Sea Gate Restoration" => {
            for count in [0,3,6] {
                let mut hand=vec![p.name];
                hand.extend(vec![BEAR;count]);
                let state=json!({"name":p.name,"players":[
                    {"hand":hand,"library":vec!["Forest";20],"battlefield":vec!["Island";7]},
                    {"library":["Island","Island"]}],
                    "start":{"turn":4,"active":0,"phase":"main1"}});
                let mut g=scenario::build(db,&serde_json::from_value(state).unwrap()).unwrap();
                play(&mut g,A,None);
                resolve(&mut g);
                assert_eq!(g.player(A).hand.len(),2*count+1);
                advance(&mut g,|s|s.turn>4);
                assert_eq!(g.player(A).hand.len(),2*count+1);
            }
        }
        "Song-Mad Treachery" => {
            let mut g=setup_faces(db,p,vec!["Mountain";5],vec![GIANT],TAP);
            let id=find(&g,GIANT,B);
            g.submit(A,Action::cast(g.player(A).hand[1],vec![Target::Object(id)])).unwrap();
            resolve(&mut g);
            assert!(g.obj(id).tapped);
            play(&mut g,A,Some(id));
            resolve(&mut g);
            assert_eq!(find(&g,GIANT,A),id);
            assert!(!g.obj(id).tapped);
            assert!(g.characteristics(id).keywords.contains(&mtg_engine::card::Keyword::Haste));
            advance(&mut g,|s|s.turn>4);
            assert_eq!(find(&g,GIANT,B),id);
            assert!(!g.characteristics(id).keywords.contains(&mtg_engine::card::Keyword::Haste));
        }
        "Malakir Rebirth" => {
            for seat in [A,B] {
                for now in [false,true] {
                    let mut g=setup_faces(db,p,vec!["Swamp",GIANT],vec![GIANT],KILL);
                    let target=find(&g,GIANT,seat);
                    play(&mut g,A,Some(target));
                    resolve(&mut g);
                    assert_eq!(g.player(A).life,18);
                    if !now {advance(&mut g,|s|s.turn>4 && matches!(s.pending(),Decision::Priority{player:A}));}
                    play(&mut g,A,Some(target));
                    resolve(&mut g);
                    assert!(!g.battlefield.contains(&target));
                    assert_eq!(g.stack.len(),usize::from(now));
                    if now {
                        resolve(&mut g);
                        let reborn=find(&g,GIANT,seat);
                        assert_ne!(target,reborn);
                        assert!(g.obj(reborn).tapped);
                    }
                }
            }
        }
        "Revitalizing Repast"|"Legion Leadership"|"Glasswing Grace"|"Strength of the Harvest"=>{
            use mtg_engine::card::Keyword;
            let cost=match p.name {
                "Revitalizing Repast"=>vec!["Swamp"],
                "Legion Leadership"=>vec!["Mountain";2],
                "Glasswing Grace"=>vec!["Plains";5],
                _=>vec!["Forest";3]
            };
            let mut field=cost;
            field.extend([GIANT,"Module Dual"]);
            let mut g=setup_faces(db,p,field,vec![BEAR],KILL);
            let target=find(&g,GIANT,A);
            play(&mut g,A,Some(target));
            resolve(&mut g);
            let has=|g:&Game,k|g.characteristics(target).keywords.contains(&k);
            match p.name {
                "Revitalizing Repast"=>{
                    assert_eq!(stats(&g,target),[6,10,1]);
                    assert!(has(&g,Keyword::Indestructible));
                    play(&mut g,A,Some(target));
                    resolve(&mut g);
                    assert!(g.battlefield.contains(&target));
                    advance(&mut g,|s|s.turn>4);
                    assert_eq!(stats(&g,target),[6,10,1]);
                    assert!(!has(&g,Keyword::Indestructible));
                }
                "Legion Leadership"=>{
                    assert_eq!(stats(&g,target),[10,9,0]);
                    assert!(has(&g,Keyword::FirstStrike));
                    advance(&mut g,|s|s.turn>4);
                    assert_eq!(stats(&g,target),[5,9,0]);
                    assert!(!has(&g,Keyword::FirstStrike));
                }
                _=>{
                    let aura=find(&g,p.name,A);
                    if p.name=="Glasswing Grace" {
                        assert_eq!(stats(&g,target),[7,11,0]);
                        assert!(has(&g,Keyword::Flying) && has(&g,Keyword::Lifelink));
                    } else {
                        // The enchanted creature, one enchantment creature and the Aura.
                        assert_eq!(stats(&g,target),[8,12,0]);
                        let mut branch=g.clone();
                        let dual=find(&branch,"Module Dual",A);
                        play(&mut branch,A,Some(dual));
                        resolve(&mut branch);
                        assert_eq!(stats(&branch,target),[7,11,0]);
                    }
                    play(&mut g,A,Some(aura));
                    resolve(&mut g);
                    assert_eq!(stats(&g,target),[5,9,0]);
                    assert!(!has(&g,Keyword::Flying) && !has(&g,Keyword::Lifelink));
                }
            }
        }
        "Khalni Ambush"|"Bridgeworks Battle"|"Stump Stomp"=>verify_pair(db,p),
        _=>panic!("missing spell face test {}",p.name)
    }
}
