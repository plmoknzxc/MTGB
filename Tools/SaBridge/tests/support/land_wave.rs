use super::*;
use mtg_engine::card::Keyword;

fn finish(g: &mut Game, yes: bool) {
    for _ in 0..30 {
        let (seat, action) = match g.pending() {
            Decision::Priority{..} if g.stack.is_empty() => return,
            Decision::PickCards{player,options,min,..} =>
                (player,Action::PickCards{cards:options.into_iter().take(if yes {1}else{min}).collect()}),
            Decision::PickOptions{player,options,..} =>
                (player,Action::PickOptions{picks:vec![if yes {0}else{options.len()-1}]}),
            _ => scenario::default_answer(g).unwrap(),
        };
        g.submit(seat,action).unwrap();
    }
    panic!("resolution did not finish")
}
fn count(g:&Game,seat:PlayerId,name:&str)->usize{
    g.battlefield.iter().filter(|&&id|g.obj(id).controller==seat && g.obj(id).card.name==name).count()
}

fn special(db:&mut CardDb,p:&Printing,yes:bool){
    use mtg_engine::mana::Color;
    let k=p.chain.unwrap().target;
    let hand=match k {
        "Bandit"|"Shelters"=>if yes {if k=="Bandit" {"Module Generic"}else{"Module Test Spell"}}else{"Module Generic"},
        "Forum"=>if yes {"Module Multi"}else{"Module Green"},
        "Headquarters"=>"Module Assassin",
        "Primal"=>"Module Elemental",
        "Gond"=>"Module Gate",
        _=>"Module Generic",
    };
    let field=match k{
        "Arena" if yes=>vec!["Mountain"],
        "Pool" if yes=>vec!["Swamp","Wastes"],
        "Crater" if yes=>vec!["Runeclaw Bear"],
        "Forum"=>vec!["Plains","Island"],
        _=>vec![],
    };
    let spec=json!({"name":p.name,"players":[{"hand":[p.name,hand,"Module Green"],"battlefield":field,
            "library":["Island","Island","Island"]},{"hand":["Module Counter"],
            "battlefield":if yes {vec!["Tundra"]}else{vec![]},"library":["Forest","Forest"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}});
    let mut g=scenario::build(db,&serde_json::from_value(spec).unwrap()).unwrap();
    if k=="Tower" && yes {
        g.add_commander(A,db.get("Module Multi").unwrap());
        g.add_commander(B,db.get("Runeclaw Bear").unwrap());
    }
    let drop=|s:&mut Game| {
        let a=s.legal_actions_of_card(A,s.player(A).hand[0]).into_iter().find(|a|matches!(a,Action::PlayLand{..})).unwrap();
        s.submit(A,a).unwrap();
    };
    drop(&mut g);
    finish(&mut g,yes);
    let id=find(&g,p.name,A);
    let mana=|g:&Game|g.legal_mana_actions(A,&|x|x==id);
    if k=="Arena"{
        assert_eq!(g.obj(id).tapped,!yes);
        if yes {
            let a=mana(&g).into_iter().find(|a|matches!(a,Action::ActivateMana{index:1,..})).unwrap();
            g.submit(A,a).unwrap();
            assert_eq!(g.player(A).pool.counts(),[0,0,0,2,0,0]);
            play(&mut g,A,None);finish(&mut g,yes);
            let obj=find(&g,hand,A);
            assert!(g.characteristics(obj).keywords.contains(&Keyword::Haste));
            advance(&mut g,|s|s.turn==6 && s.step==Step::Main1);
            assert!(g.obj(id).tapped && !g.characteristics(obj).keywords.contains(&Keyword::Haste));
            advance(&mut g,|s|s.turn==8 && s.step==Step::Main1);
            assert!(!g.obj(id).tapped);
        }
        return;
    }
    if k=="Arbor"{
        assert_eq!(stats(&g,id),[1,1,0]);
        assert!(mana(&g).is_empty());
    }
    if k=="Primal"{assert_eq!(g.obj(id).tapped,!yes);}
    if matches!(k,"Bandit"|"Shelters"){assert!(g.obj(id).tapped);}
    if g.obj(id).tapped || k=="Arbor" {advance(&mut g,|s|s.turn==6 && s.step==Step::Main1);}
    if k=="Gond" {
        let spec=json!({"name":p.name,"players":[{"hand":["Module Gate"],"battlefield":if yes {vec![p.name]}else{vec![]}},{}],"start":{"turn":4,"active":0,"phase":"main1"}});
        let mut state=scenario::build(db,&serde_json::from_value(spec).unwrap()).unwrap();
        drop(&mut state);
        assert_eq!(state.obj(find(&state,"Module Gate",A)).tapped,!yes);
        if yes {assert_eq!(state.legal_mana_actions(A,&|x|x==find(&state,p.name,A)).len(),2);}
        return
    }
    let options=mana(&g);
    if matches!(k,"Orchard"|"Pool"|"Crater"|"Tower"){
        if !yes {assert!(options.is_empty());return}
        let mut outputs=vec![];
        for a in options {
            let mut copy=g.clone();
            copy.submit(A,a).unwrap();
            outputs.push(copy.player(A).pool.counts());
        }
        let expected=match k{"Orchard"=>vec![0,1],"Pool"=>vec![2,5],"Tower"=>vec![0,4],_=>vec![4]};
        assert_eq!(outputs.len(),expected.len());
        for index in expected {let mut unit=[0;6];unit[index]=1;assert!(outputs.contains(&unit),"{outputs:?}");}
        return
    }
    let life=g.player(A).life;
    let mode=if matches!(k,"Headquarters"|"Primal"|"Forum"){1}else{0};
    let a=options.into_iter().find(|a|matches!(a,Action::ActivateMana{index,color,..} if *index==mode && (mode==0 || *color==Some(Color::G)))).unwrap();
    g.submit(A,a).unwrap();
    let card=g.player(A).hand[0];
    match k{
        "Arbor"=>assert_eq!(g.player(A).pool.counts(),[0,0,0,0,1,0]),
        "Headquarters"|"Primal"=>{
            assert!(g.check_action(A,&Action::cast(card,vec![])).is_ok());
            assert!(g.check_action(A,&Action::cast(g.player(A).hand[1],vec![])).is_err());
            play(&mut g,A,None);finish(&mut g,yes);
            assert_eq!(count(&g,A,hand),1);
        }
        "Forum"=>{
            play(&mut g,A,None);finish(&mut g,yes);
            assert_eq!(stats(&g,find(&g,hand,A))[2],i32::from(yes));
        }
        "Bandit"=>{
            assert_eq!(life-g.player(A).life,3);
            play(&mut g,A,None);finish(&mut g,yes);
            let obj=find(&g,hand,A);
            assert!(g.characteristics(obj).keywords.contains(&Keyword::Haste));
            advance(&mut g,|s|s.turn==7);
            assert!(g.characteristics(obj).keywords.contains(&Keyword::Haste));
        }
        "Shelters"=>{
            assert_eq!(life-g.player(A).life,2);
            play(&mut g,A,None);
            g.submit(A,Action::Pass).unwrap();
            let counter=g.legal_actions_of_card(B,g.player(B).hand[0]).into_iter().find(|a|matches!(a,Action::Cast{..})).unwrap();
            g.submit(B,counter).unwrap();resolve(&mut g);
            assert_eq!(!g.stack.is_empty(),yes);
        }
        _=>unreachable!(),
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let k=p.chain.unwrap().target;
    for yes in [true,false] {
        if p.chain.unwrap().event=="special_land" {special(db,p,yes);continue;}
        let mut field=vec!["Island","Island","Island","Mountain","Mountain","Mountain","Forest","Forest","Forest","Swamp","Swamp","Swamp","Plains","Plains","Plains","Runeclaw Bear","Memnite"];
        if yes && k=="SpawnCast" {field=vec!["Wastes","Wastes","Wastes","Wastes","Wastes","Forest","Forest","Runeclaw Bear","Memnite"];}
        let spec=json!({"name":p.name,"players":[
            {"hand":[p.name,"Shock","Forest","Plains"],"battlefield":field,"graveyard":["Memnite","Shock","Runeclaw Bear"],
             "library":["Runeclaw Bear","Shock","Island","Memnite","Divination","Plains","Forest","Forest","Island","Forest"]},
            {"hand":["Divination","Forest"],"battlefield":["Memnite","Runeclaw Bear","Tundra","Forest"],"library":["Forest","Memnite","Plains","Forest"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}});
        let mut g=scenario::build(db,&serde_json::from_value(spec).unwrap()).unwrap();
        let id=g.player(A).hand[0];
        if yes && matches!(k,"Ray"|"Inspiration") {
            let mut energy=g.clone();
            let tune=energy.create_card(A,db.get("Tune the Narrative").unwrap(),mtg_engine::Zone::Hand);
            energy.submit(A,Action::cast(tune,vec![])).unwrap();
            resolve(&mut energy);
            let spell=Action::cast(id,if k=="Ray" {vec![Target::Player(B)]}else{vec![]});
            energy.submit(A,spell).unwrap();
            resolve(&mut energy);
            if k=="Ray"{
                energy.submit(A,Action::PickNumber{n:2}).unwrap();
                let Decision::PickCards{options,max:2,..}=energy.pending() else {panic!("missing stun choice")};
                assert_eq!(options.len(),2);
                energy.submit(A,Action::PickCards{cards:vec![options[0]]}).unwrap();
                let stun=CounterKind::Named("STUN".into());
                assert_eq!(energy.obj(options[0]).counters.get(&stun),Some(&1));
                assert!(!energy.obj(options[1]).counters.contains_key(&stun));
            }else{
                energy.submit(A,Action::PickOptions{picks:vec![0]}).unwrap();
                assert_eq!(energy.player(A).hand.len(),6);
            }
            assert_eq!(energy.player_counter(A,&CounterKind::Named("ENERGY".into())),0);
        }
        let bear=find(&g,"Runeclaw Bear",A);
        let other=find(&g,"Runeclaw Bear",B);
        let mem=find(&g,"Memnite",B);
        let land=find(&g,"Tundra",B);
        let forest=find(&g,"Forest",B);
        let acts=g.legal_actions_of_card(A,id);
        assert!(acts.iter().any(|a|matches!(a,Action::PlayLand{..})));
        let before=g.player(A).life;
        let cast=|g:&mut Game,t:Target|g.submit(A,Action::cast(id,vec![t])).unwrap();
        match k {
            "Freyalise"=>{
                play(&mut g,A,None);
                finish(&mut g,yes);
                assert_eq!(g.player(A).life-before,if yes {2}else{0});
                assert_eq!(g.player(A).hand.len(),if yes {5}else{3});
                assert_eq!(g.battlefield.contains(&bear),!yes);
            }
            "SpawnCast"|"Angels"=>{
                play(&mut g,A,None);
                finish(&mut g,yes);
                let angels=k=="Angels";
                let tokens:Vec<_>=g.battlefield.iter().copied().filter(|&x|g.obj(x).token).collect();
                assert_eq!(tokens.len(),if angels||yes {2}else{0});
                for x in tokens {
                    assert_eq!(stats(&g,x),if angels {[4,4,0]}else{[0,1,0]});
                    if angels {assert!(g.characteristics(x).keywords.contains(&Keyword::Flying));}
                    else {
                        let a=g.legal_mana_actions(A,&|j|j==x).into_iter().next().unwrap();
                        g.submit(A,a).unwrap();
                        assert!(!g.battlefield.contains(&x));
                    }
                }
                if angels {
                    assert!(g.characteristics(bear).keywords.contains(&Keyword::Indestructible));
                    assert!(!g.characteristics(other).keywords.contains(&Keyword::Indestructible));
                    advance(&mut g,|s|s.turn==6);
                    assert!(!g.characteristics(bear).keywords.contains(&Keyword::Indestructible));
                }
            }
            "Mimic"=>{
                play(&mut g,A,None);
                finish(&mut g,yes);
                assert_eq!(g.battlefield.len(),field.len()+4+usize::from(yes));
                if yes {assert_eq!(stats(&g,*g.battlefield.last().unwrap()),[2,2,0]);}
            }
            "Insight"|"Predation"|"Ray"=>{
                if k!="Ray" {assert!(g.check_action(A,&Action::cast(id,vec![Target::Player(A)])).is_err());}
                cast(&mut g,Target::Player(B));
                finish(&mut g,yes);
                if k=="Insight" {
                    assert_eq!(g.player(B).exile.len(),3);
                    assert!(g.player(B).exile.iter().any(|&x|!g.legal_actions_of_card(A,x).is_empty()));
                }else if k=="Predation"{
                    assert_eq!(g.player(B).hand.len(),1);
                    assert_eq!(g.obj(g.player(B).graveyard[0]).card.name,"Divination");
                }else{
                    assert!(g.obj(other).tapped && g.obj(mem).tapped && !g.obj(bear).tapped);
                }
            }
            "Inspiration"|"Valakut"=>{
                play(&mut g,A,None);
                finish(&mut g,yes);
                assert_eq!(g.player(A).hand.len(),4);
                assert_eq!(g.player(A).graveyard.len(),if k=="Valakut"{4}else{5});
                assert_eq!(g.player(A).library.len(),if k=="Valakut"{9}else{8});
            }
            "Vision"|"Teachings"|"Symbiosis"=>{
                play(&mut g,A,None);
                finish(&mut g,yes);
                if k=="Symbiosis"{
                    assert_eq!(g.battlefield.len(),field.len()+4+usize::from(yes));
                    if yes {assert_eq!(stats(&g,*g.battlefield.last().unwrap())[2],3);}
                }else{
                    assert_eq!(g.player(A).hand.len(),3+usize::from(yes));
                    if yes {assert!(matches!(g.obj(*g.player(A).hand.last().unwrap()).card.name.as_str(),"Shock"|"Divination"));}
                }
            }
            "Monk"=>{
                play(&mut g,A,None);
                finish(&mut g,yes);
                assert_eq!(g.player(A).hand.len(),4);
                let monk=find(&g,p.name,A);
                g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Player(B)])).unwrap();
                finish(&mut g,yes);
                assert_eq!(stats(&g,monk),[3,3,0]);
            }
            "Fury"=>{
                let a=acts.iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.sacrifice==[bear] && choices.targets[0]==[Target::Player(B)])).unwrap();
                g.submit(A,a.clone()).unwrap();
                assert!(!g.battlefield.contains(&bear));
                finish(&mut g,yes);
                assert_eq!(g.player(B).life,before-2);
            }
            "Shelter"=>{
                assert!(g.check_action(A,&Action::cast(id,vec![Target::Object(other)])).is_err());
                play(&mut g,A,Some(bear));
                finish(&mut g,yes);
                assert_ne!(g.characteristics(bear).keywords,g.characteristics(other).keywords);
                advance(&mut g,|s|s.turn==5);
                assert_eq!(g.characteristics(bear).keywords,g.characteristics(other).keywords);
            }
            "Eruption"=>{
                play(&mut g,A,Some(land));
                finish(&mut g,yes);
                assert!(!g.battlefield.contains(&land));
                assert_eq!(g.battlefield.iter().filter(|&&x|g.obj(x).controller==B && g.obj(x).tapped).count(),usize::from(yes));
            }
            "Endures"|"Otawara"|"Sokenzan"|"Takenuma"=>{
                let target=match k {"Endures"=>Some(land),"Otawara"=>Some(other),_=>None};
                let a=acts.iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq(target.map(Target::Object)))).unwrap();
                assert!(!acts.iter().any(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|t|*t==Target::Object(forest)))));
                g.submit(A,a.clone()).unwrap();
                assert_eq!(g.player(A).graveyard.len(),4);
                finish(&mut g,yes);
                match k{
                    "Endures"=>{assert!(!g.battlefield.contains(&land));assert_eq!(g.battlefield.len(),field.len()+3+usize::from(yes));}
                    "Otawara"=>{assert_eq!(g.player(B).hand.len(),3);assert!(!g.battlefield.contains(&other));}
                    "Takenuma"=>{assert_eq!(g.player(A).graveyard.len(),if yes {6}else{7});assert_eq!(g.player(A).hand.len(),if yes {4}else{3});}
                    _=>{
                        let tokens:Vec<_>=g.battlefield.iter().copied().filter(|&x|g.obj(x).token).collect();
                        assert_eq!(tokens.len(),2);
                        for &x in &tokens {assert_eq!(stats(&g,x),[1,1,0]);assert!(g.characteristics(x).keywords.contains(&Keyword::Haste));}
                        advance(&mut g,|s|s.turn==5);
                        for x in tokens {assert!(!g.characteristics(x).keywords.contains(&Keyword::Haste));}
                    }
                }
            }
            "Eiganjo"=>{
                assert!(!acts.iter().any(|a|matches!(a,Action::Activate{..})));
                advance(&mut g,|s|matches!(s.pending(), Decision::DeclareAttackers{..}));
                g.submit(A,Action::DeclareAttackers{attackers:vec![(bear,Target::Player(B))]}).unwrap();
                let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
                g.submit(A,a).unwrap();finish(&mut g,yes);
                assert!(!g.battlefield.contains(&bear) && g.battlefield.contains(&other));
            }
            "Specimen"=>{
                g.submit(A,Action::cast(g.player(A).hand[1],vec![Target::Object(other)])).unwrap();
                play(&mut g,A,None);
                finish(&mut g,yes);
                assert_eq!(g.battlefield.contains(&other),yes);
            }
            "AwakenX"=>{
                let gy=&g.player(A).graveyard;
                let mut a=Action::cast(id,vec![Target::Object(gy[0]),Target::Object(gy[2])]);
                let Action::Cast{choices,..}=&mut a else{unreachable!()};
                choices.x=if yes {2}else{1};
                assert_eq!(g.check_action(A,&a).is_ok(),yes);
                if yes {g.submit(A,a).unwrap();finish(&mut g,yes);assert_eq!(count(&g,A,"Runeclaw Bear"),2);assert_eq!(count(&g,A,"Memnite"),2);}
            }
            "Smashing"=>{
                let mut a=Action::cast(id,vec![Target::Object(other),Target::Object(mem)]);
                let Action::Cast{choices,..}=&mut a else {unreachable!()};
                choices.x=if yes {3}else{6};
                g.submit(A,a).unwrap();
                let Decision::Allocate{spec,..}=g.pending() else{panic!("{:?}",g.pending())};
                assert_eq!(spec.total,if yes {3}else{12});
                assert_eq!(spec.min_each,1);
                g.submit(A,Action::Allocate{amounts:vec![spec.total-1,1]}).unwrap();
                finish(&mut g,yes);
                assert!(!g.battlefield.contains(&other) && !g.battlefield.contains(&mem));
            }
            _=>panic!("incomplete scenario {k}"),
        }
    }
}
