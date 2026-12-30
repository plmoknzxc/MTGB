//! Second-action expectations for keyword pairs. Standard keyword suites run
//! independently on the same printing, not a reduced version of the card.
use super::*;

fn settle(g:&mut Game) {
    advance(g,|s| s.stack.is_empty() && matches!(s.pending(),Decision::Priority{..}));
}
fn start(db:&mut CardDb,name:&str,field:Vec<&str>,hand:Vec<&str>,foes:Vec<&str>,enemy:Vec<&str>)->Game{
    scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
       {"battlefield":field,"library":["Island",UNIT,"Forest",ART,"Island","Forest"],"hand":hand,"graveyard":[UNIT,OTHER,AIR]},
       {"battlefield":foes,"library":["Island","Island","Island"],"hand":enemy,"graveyard":[AIR]}],
       "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap()
}
fn attack(g:&mut Game,attacker:ObjectId) {
    advance(g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
    g.submit(A,Action::DeclareAttackers{attackers:vec![(attacker,Target::Player(B))]}).unwrap();
}
pub(super) fn keyword(p:&Printing) {
    let mut db=fixture(p);
    let mut field=vec![p.name,UNIT,AIR];
    if p.script.contains("K:Echo:") || p.script.contains("K:Cumulative upkeep:") {
        let echo=p.script.contains("K:Echo:");
        let cost=p.script.lines().find(|l|l.starts_with("K:Echo:")||l.starts_with("K:Cumulative upkeep:")).unwrap().split(':').nth(2).unwrap();
        let mut g=start(&mut db,p.name,pay(&p.script.lines().nth(1).unwrap()[9..]),vec![p.name],vec![ART,UNIT],vec![]);
        cast(&mut g,A,vec![]);
        settle(&mut g);
        let id=find(&g,p.name,A);
        advance(&mut g,|s|s.turn==7 && s.step==Step::Upkeep && !s.stack.is_empty());
        let mut unpaid=g.clone();
        advance(&mut unpaid,|s|matches!(s.pending(),Decision::PickOptions{..}));
        unpaid.submit(A,Action::PickOptions{picks:vec![1]}).unwrap();
        settle(&mut unpaid);
        assert!(!unpaid.battlefield.contains(&id));
        advance(&mut g,|s|matches!(s.pending(),Decision::PickOptions{..}));
        g.submit(A,Action::PickOptions{picks:vec![0]}).unwrap();
        settle(&mut g);
        assert!(g.battlefield.contains(&id));
        assert_eq!(g.battlefield.iter().filter(|&&o|g.obj(o).controller==A&&g.obj(o).tapped).count(),pay(cost).len());
        advance(&mut g,|s|s.turn==9&&s.step==Step::Upkeep);
        assert_eq!(g.stack.is_empty(),echo);
    }
    if p.script.contains("K:Ward:") {
        let mut g=start(&mut db,p.name,field.clone(),vec![],vec![],vec!["Sample Hit"]);
        let id=find(&g,p.name,A);
        g.submit(A,Action::Pass).unwrap();
        cast(&mut g,B,vec![Target::Object(id)]);
        assert_eq!(g.stack.len(),2);
        settle(&mut g);
        assert_eq!(g.obj(id).damage,0);
        assert_eq!(g.player(B).graveyard.len(),2);
    }
    if p.script.contains("K:Afflict:") {
        let mut g=start(&mut db,p.name,field.clone(),vec![],vec![UNIT],vec![]);
        let id=find(&g,p.name,A);
        let blocker=find(&g,UNIT,B);
        attack(&mut g,id);
        advance(&mut g,|s|matches!(s.pending(), Decision::DeclareBlockers{..}));
        g.submit(B,Action::DeclareBlockers{blocks:vec![(blocker,id)]}).unwrap();
        assert_eq!(g.stack.len(),1);
        settle(&mut g);
        assert_eq!(g.player(B).life,18);
    }
    if p.script.contains("K:Modular:") {
        field.remove(0);
        field.extend(pay(&p.script.lines().nth(1).unwrap()[9..]));
        let mut g=start(&mut db,p.name,field,vec![p.name],vec![],vec![]);
        cast(&mut g,A,vec![]);settle(&mut g);
        assert_eq!(stats(&g,find(&g,p.name,A)).2,2);
    }
}
pub(super) fn effect(p:&Printing,ev:&str,op:&str,x:i32,y:i32,kw:&str) {
    let mut db=fixture(p);
    if ev=="static" {
        let mut g=start(&mut db,p.name,vec![p.name],vec![],vec![UNIT,AIR],vec![]);
        let id=find(&g,p.name,A);
        if op=="must" {
            advance(&mut g,|s|matches!(s.pending(), Decision::DeclareAttackers{..}));
            assert!(g.must_attack(id));
            assert!(g.clone().submit(A,Action::DeclareAttackers{attackers:vec![]}).is_err());
            attack(&mut g,id);
        }else if op=="noBlock" {
            assert!(g.cant_block(id)|| !g.can_block(id,find(&g,UNIT,B)));
        }else{
            assert_eq!(op,"evade");
            for n in [UNIT,AIR] {assert!(!g.can_block(find(&g,n,B),id));}
            if p.script.contains("K:CARDNAME can't block.") {assert!(g.cant_block(id)|| !g.can_block(id,find(&g,UNIT,B)));}
        }
        return;
    }
    let mut mine=pay(&p.script.lines().nth(1).unwrap()[9..]);
    mine.extend([UNIT,AIR]);
    if op=="flame"{mine.extend(["Mountain","Swamp","Swamp","Swamp","Swamp"]);}
    let mut g=start(&mut db,p.name,mine,vec![p.name],vec![UNIT,AIR,ART,RITE,RITE,RITE],vec![]);
    let a=find(&g,UNIT,A);let air=find(&g,AIR,A);
    let b=find(&g,UNIT,B);let bird=find(&g,AIR,B);let artifact=find(&g,ART,B);
    if ev=="aura" {
        if op=="control" {
            cast(&mut g,A,vec![Target::Object(b)]);settle(&mut g);
            assert_eq!(g.obj(b).controller,A);
            assert_eq!(stats(&g,b),(2+x,5+y,0));
            assert!(g.characteristics(b).keywords.iter().any(|k|format!("{k:?}")==kw));
            return;
        }
        cast(&mut g,A,vec![Target::Object(a)]); settle(&mut g);
        if op=="chains" {
            for turn in [6,7] {
                advance(&mut g,|s|s.turn==turn&&s.step==Step::Upkeep && !s.stack.is_empty());
                assert!(!g.obj(a).tapped);settle(&mut g);
                assert!(g.obj(a).tapped);
            }
            return;
        }
        if op=="flame" {
            let aura=find(&g,p.name,A);
            advance(&mut g,|s|s.turn==7&&s.step==Step::Main1);
            let count=if p.script.contains("PayLife"){3}else{1};
            for i in 1..=count {
                let act=g.legal_actions_of_card(A,aura).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
                g.submit(A,act).unwrap();settle(&mut g);
                assert_eq!(stats(&g,a),(2+i*x,5+i*y,0));
            }
            if count==3 {
                assert_eq!(g.player(A).life,17);
                assert!(!g.legal_actions_of_card(A,aura).iter().any(|a|matches!(a,Action::Activate{..})));
            }
            advance(&mut g,|s|s.turn==8);assert_eq!(stats(&g,a),(2,5,0));
            return;
        }
        if op=="protection" {
            assert!(g.characteristics(a).keywords.iter().any(|k|format!("{k:?}")==format!("Protection({})",&kw[..1])),"{:?}",g.characteristics(a).keywords);
            return;
        }
        assert_eq!(stats(&g,a),(2+x,5+y,0));
        assert_eq!(stats(&g,b),(2,5,0));
        if !kw.is_empty(){assert!(g.characteristics(a).keywords.iter().any(|k|format!("{k:?}")==kw));}
        return;
    }
    if op=="fog" || p.name=="Pursue Glory" {
        attack(&mut g,a);
        advance(&mut g,|s| s.step==Step::DeclareBlockers && matches!(s.pending(),Decision::Priority{player:A}));
    }
    let home=g.player(A).graveyard.clone();
    let ids:Vec<ObjectId>=match op {
        "exile"=>g.battlefield.iter().copied().filter(|&i|g.obj(i).card.name==RITE).take(x as usize).collect(),
        "return"=>home[..2].to_vec(),
        "exileGY"|"reanimate"=>vec![home[0]],
        "convoke"=>vec![a,air],
        "remove"=>vec![b],
        "bounce" if x==2=>vec![b,bird],
        "bounce"=>vec![artifact],
        _=>vec![],
    };
    let source=g.player(A).hand[0];
    let targets=|ids:&[ObjectId]|ids.iter().copied().map(Target::Object).collect::<Vec<_>>();
    if ids.len()>1 {
        let bad=Action::cast(source,targets(&[ids[0],ids[0]]));
        assert!(g.check_action(A,&bad).is_err());
        for count in 0..ids.len() {
            let empty=Action::cast(source,targets(&ids[..count]));
            let mut test=g.clone();
            let legal=(count>0 && p.name!="Essence Fracture")||p.script.contains("TargetMin$ 0");
            let mut action=empty;
            if count==0 {if let Action::Cast{choices,..}=&mut action {choices.targets=vec![vec![]];}}
            assert_eq!(test.submit(A,action).is_ok(),legal,"{count}");
            if legal { settle(&mut test); }
        }
    }
    cast(&mut g,A,targets(&ids));
    assert_eq!(g.stack.len(),1);
    if matches!(op,"search"|"tutor"){
        advance(&mut g,|s|matches!(s.pending(),Decision::PickCards{..}));
        let Decision::PickCards{player,options,..}=g.pending() else{unreachable!()};
        let chosen:Vec<_>=options.iter().copied().filter(|&i|if op=="search"{matches!(g.obj(i).card.name.as_str(),"Forest"|"Island")}else{g.obj(i).card.name==UNIT}).take(x.max(1) as usize).collect();
        assert_eq!(chosen.len(),x.max(1) as usize);
        g.submit(player,Action::PickCards{cards:chosen}).unwrap();
    }
    settle(&mut g);
    match op {
        "fog"=>{advance(&mut g,|s|s.step==Step::Main2);assert_eq!(g.player(B).life,20);}
        "fogAir"=>{for id in [air,bird]{assert_eq!(g.obj(id).damage,3)}for id in [a,b]{assert_eq!(g.obj(id).damage,0)}for side in [A,B]{assert_eq!(g.player(side).life,17)}}
        "search"=>assert_eq!(g.battlefield.iter().filter(|&&id|g.obj(id).controller==A &&g.obj(id).tapped && matches!(g.obj(id).card.name.as_str(),"Forest"|"Island")).count(),pay(&p.script.lines().nth(1).unwrap()[9..]).len()+x as usize),
        "tutor"=>assert_eq!(g.obj(g.player(A).hand[0]).card.name,UNIT),
        "exile"|"exileGY"=>for o in ids{assert!(g.player(if op=="exile"{B}else{A}).exile.iter().any(|&id|g.obj(id).moved_from==Some(o)));},
        "bounce"|"return"=>for o in ids{assert!(g.player(if op=="bounce"{B}else{A}).hand.iter().any(|&id|g.obj(id).moved_from==Some(o)));},
        "reanimate"=>assert!(g.battlefield.iter().any(|&id|g.obj(id).moved_from==Some(home[0])&&g.obj(id).controller==A)),
        "remove"=>assert!(g.player(B).graveyard.iter().any(|&id|g.obj(id).moved_from==Some(b))),
        "convoke"|"group"=>{
            assert_eq!(stats(&g,a),(2+x,5+y,0));
            assert_eq!(stats(&g,air),if p.name=="Pursue Glory"{(1,4,0)}else{(1+x,4+y,0)});
            assert_eq!(stats(&g,b),(2,5,0));
            if !kw.is_empty(){assert!(g.characteristics(a).keywords.iter().any(|k|format!("{k:?}")==kw));}
            advance(&mut g,|s|s.turn>5);assert_eq!(stats(&g,a),(2,5,0));
        }
        _=>panic!("{op}")
    }
}

// Verify identities across zone changes, not just zone sizes. Also check
// controller, mana-value and card-type restrictions before choosing.
pub(super) fn zones(p:&Printing, ev:&str, op:&str) {
    let mut db=fixture(p);
    let mut field=vec![UNIT, AIR];
    let mut hand=vec![];
    if ev=="entry" {
        field.extend(pay(&p.script.lines().nth(1).unwrap()[9..]));
        hand.push(p.name);
    } else {field.extend([p.name,"Forest","Forest"]);}
    let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
        {"battlefield":field,"hand":hand,"library":[UNIT,"Island","Forest",ART],
         "graveyard":[UNIT,"Sample Hit","Sample Heavy"]},
        {"battlefield":[UNIT,AIR],"library":["Island","Forest",UNIT],"graveyard":[AIR]}],
        "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let b=find(&g,UNIT,B);
    let grave=g.player(A).graveyard.clone();
    let id=match op {
        "freeze"|"bounceOne"=>b,
        "retrieveSpell"=>grave[1],
        _=>grave[0]
    };
    if ev=="entry" {
        if op=="freeze" {std::sync::Arc::make_mut(&mut g.objects[b.0 as usize]).tapped=true;}
        cast(&mut g,A,vec![]);
        for _ in 0..2 {
            let Decision::Priority{player}=g.pending() else{panic!()};
            g.submit(player,Action::Pass).unwrap();
        }
        if let Decision::PickTargets{options,..}=g.pending(){
            let in_list=|o|options.contains(&Target::Object(o));
            assert!(in_list(id));
            match op {
                "freeze"=>assert!(!in_list(find(&g,UNIT,A))),
                "retrieve"|"retrieveSpell"=>{
                    assert!(!in_list(g.player(B).graveyard[0]));
                    assert_ne!(in_list(grave[0]),in_list(grave[1]));
                    assert_eq!(in_list(grave[2]),op=="retrieve" && !p.script.contains("cmcLE3"));
                }
                _=>{}
            }
        }
    } else {
        let src=find(&g,p.name,A);
        let acts=g.legal_actions_of_card(A,src);
        let picks=|o|acts.iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|t|*t==Target::Object(o))));
        assert_eq!(picks(g.player(B).graveyard[0]).is_some(),!p.script.contains("Card.YouOwn"));
        g.submit(A,picks(id).unwrap().clone()).unwrap();
        assert_eq!(g.battlefield.contains(&src), !p.script.contains("Sac<"));
    }
    if op.starts_with("basic") {
        for _ in 0..12 {
            if let Decision::PickCards{player,options,..}=g.pending(){
                let valid=options.iter().copied().filter(|&o|g.obj(o).card.name=="Island").collect::<Vec<_>>();
                assert_eq!(valid.len(),1);
                g.submit(player,Action::PickCards{cards:valid}).unwrap();
                break
            }
            if let Decision::PickOptions{player,..}=g.pending(){
                g.submit(player,Action::PickOptions{picks:vec![0]}).unwrap();
            }else{let (a,x)=scenario::default_answer(&g).unwrap();g.submit(a,x).unwrap();}
        }
    }
    choices(&mut g,Target::Object(id),0,true);
    let a=g.player(A);
    let moved=|o:&ObjectId|g.obj(*o).moved_from==Some(id);
    match op{
        "basicTop"=>assert_eq!(g.obj(*a.library.last().unwrap()).card.name,"Island"),
        "basicHand"=>assert_eq!(g.obj(a.hand[0]).card.name,"Island"),
        "basicField"=>assert!(g.battlefield.iter().any(|&o|g.obj(o).card.name=="Island" && g.obj(o).tapped)),
        "retrieveSpell" if p.script.contains("Destination$ Library")=>assert!(moved(a.library.last().unwrap())),
        "retrieve"|"retrieveSpell"=>assert!(a.hand.iter().any(moved)),
        "bounceOne"=>assert!(g.player(B).hand.iter().any(moved)),
        "bottomCard"=>assert!(moved(&a.library[0])),
        "exileCard"=>assert!(a.exile.iter().any(moved)),
        "freeze"=>{
            advance(&mut g,|s|s.turn==6 && s.step==Step::Main1);
            assert!(g.obj(b).tapped);
            advance(&mut g,|s|s.turn==8 && s.step==Step::Main1);
            assert!(!g.obj(b).tapped);
        }
        _=>panic!("{op}")
    }
}
