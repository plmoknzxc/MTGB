//! Real casts, choices, payments and transitions from Terra spell fixtures.
use super::*;
use mtg_engine::{CardDb, Choices, Event, Zone::{self,*},Target::{Object,Player},
    card::{CardType,CounterKind,Keyword},decision::{AltCast,Opt}};

#[track_caller]
fn act(g:&mut Game, a:Action)->Vec<Event>{
    let p=g.pending().player().expect("game ended before spell interaction");
    g.submit(p,a.clone()).unwrap_or_else(|e|panic!("{a:?}: {e:?}, {:?}",g.pending()))
}
fn quiet(g:&Game)->bool{g.stack.is_empty()&&g.cast_window().is_none()&&matches!(g.pending(),Decision::Priority{..})}
fn fallback(g:&Game)->Action{mtg_engine::scenario::default_answer(g).expect("unexpected game over").1}
#[track_caller]
fn drive(g:&mut Game, until:impl Fn(&Game)->bool, mut pick:impl FnMut(&Game)->Option<Action>)->Vec<Event>{
    let mut events=vec![];
    for _ in 0..600 {
        if until(g){return events}
        let a=pick(g).unwrap_or_else(||fallback(g));
        if std::env::var_os("SPELL_TRACE").is_some(){eprintln!("Decision {:?}, action {a:?}",g.pending())}
        events.extend(act(g,a));
    }
    panic!("interaction stalled, {:?}",g.pending())
}
#[track_caller]
fn advance(g:&mut Game,until:impl Fn(&Game)->bool){drive(g,until,|_|None);}
#[track_caller]
fn settle(g:&mut Game)->Vec<Event>{drive(g,quiet,|_|None)}
#[track_caller]
fn ask(g:&mut Game, purpose:Purpose,p:PlayerId){
    advance(g,|s|quiet(s)||s.pending().purpose().is_some());
    assert_eq!(g.pending().purpose(),Some(purpose),"{:?}",g.pending());
    assert_eq!(g.pending().player(),Some(p));
}
fn option(i:usize)->Action{Action::PickOptions{picks:vec![i]}}
fn cards(v:&[ObjectId])->Action{Action::PickCards{cards:v.to_vec()}}
fn next(g:&mut Game){let t=g.turn;advance(g,|s|s.turn>t&&s.step==Step::Main1&&quiet(s))}
fn at(g:&mut Game, p:PlayerId){advance(g,|s|matches!(s.pending(),Decision::Priority{player} if player==p))}
fn mode(m:&[usize])->Choices{Choices{modes:m.to_vec(),..Choices::default()}}
fn x(n:u32)->Choices{Choices{x:n,..Choices::default()}}
fn cost(i:usize)->Choices{Choices{optional_costs:vec![i],..Choices::default()}}
fn one(t:Target)->Choices{Choices::targets(vec![vec![t]])}
fn two(a:Target,b:Target)->Choices{Choices::targets(vec![vec![a],vec![b]])}
#[track_caller]
fn play(g:&mut Game,id:ObjectId,choices:Choices)->ObjectId{
    let expected=choices.targets.clone();
    act(g,Action::Cast{card:id,choices});
    let spell=g.obj(id).moved_to.expect("cast did not change zones");
    assert_eq!(g.obj(spell).zone,Stack);
    let item=g.stack.iter().find(|s|s.card==Some(spell)).unwrap();
    if !expected.is_empty(){assert_eq!(item.targets,expected)}
    spell
}
#[track_caller]
fn cast(g:&mut Game,id:ObjectId,c:Choices)->Vec<Event>{
    play(g,id,c);settle(g)
}
#[track_caller]
fn invalid(g:&Game,id:ObjectId,c:Choices){
    let mut s=g.clone();
    let p=s.pending().player().unwrap();
    let before=(s.obj(id).zone,s.stack.len(),s.player(p).hand.clone(),tapped(&s,p));
    assert!(s.submit(p,Action::Cast{card:id,choices:c}).is_err(),"illegal cast accepted");
    assert_eq!(before,(s.obj(id).zone,s.stack.len(),s.player(p).hand.clone(),tapped(&s,p)));
}
fn tapped(g:&Game,p:PlayerId)->usize{g.permanents_of(p).iter().filter(|&&i|g.obj(i).tapped).count()}
fn can_cast(g:&Game,p:PlayerId,id:ObjectId)->bool{g.legal_actions_of_card(p,id).iter().any(|a|matches!(a,Action::Cast{..}))}
fn put(g:&mut Game,db:&mut CardDb,p:PlayerId,n:&str,z:Zone)->ObjectId{
    let id=g.create_card(p,db.get(n).unwrap(),z);g.refresh();id
}
#[track_caller]
fn field(g:&Game,p:PlayerId,n:&str)->ObjectId{
    g.permanents_of(p).into_iter().find(|&i|g.obj(i).card.name==n).unwrap_or_else(||panic!("missing {n}"))
}
#[track_caller]
fn moved(g:&Game,id:ObjectId,z:Zone)->ObjectId{
    let j=g.obj(id).moved_to.unwrap_or_else(||panic!("{} {:?} not moved to {z:?}",g.obj(id).card.name,g.obj(id).zone));
    assert_eq!(g.obj(j).zone,z,"{} moved incorrectly",g.obj(id).card.name);j
}
fn tokens(g:&Game,p:PlayerId)->Vec<ObjectId>{g.permanents_of(p).into_iter().filter(|&id|g.obj(id).token).collect()}
fn sub(g:&Game,i:ObjectId,name:&str)->bool{g.characteristics(i).types.has_subtype(name)}
fn kind(g:&Game,i:ObjectId,t:CardType)->bool{g.characteristics(i).is(t)}
fn kw(g:&Game,i:ObjectId,k:Keyword)->bool{g.card_view(i).keywords.contains(&k)}
fn stats(g:&Game,i:ObjectId)->(i32,i32){let c=g.card_view(i);(c.power.unwrap(),c.toughness.unwrap())}
fn counters(g:&Game,i:ObjectId,k:CounterKind)->i32{g.obj(i).counters.get(&k).copied().unwrap_or(0)}
fn plus(g:&Game,i:ObjectId)->i32{counters(g,i,CounterKind::P1P1)}
fn life(g:&Game)->(i32,i32){(g.player(A).life,g.player(B).life)}
fn hands(g:&Game)->(usize,usize){(g.player(A).hand.len(),g.player(B).hand.len())}
#[track_caller]
fn single(g:&Game,p:PlayerId,t:&str)->ObjectId{
    let ids=tokens(g,p);assert_eq!(ids.len(),1);
    let id=ids[0];assert!(sub(g,id,t),"{} missing subtype {}",g.obj(id).def.name,t);id
}
fn jace(g:&Game,n:i32)->ObjectId{
    let id=single(g,A,"Jace");
    assert!(kind(g,id,CardType::Planeswalker));
    assert_eq!(counters(g,id,CounterKind::loyalty()),n);
    assert_eq!(g.activated_of(id).len(),2);id
}
fn incubator(g:&Game,p:PlayerId,n:i32)->ObjectId{
    let id=single(g,p,"Incubator");
    assert!(kind(g,id,CardType::Artifact)&&!g.is_creature(id));
    assert_eq!(plus(g,id),n);id
}
fn transform(g:&mut Game,p:PlayerId,id:ObjectId,n:i32){
    at(g,p);
    act(g,Action::Activate{source:id,index:0,choices:Choices::default()});
    settle(g);assert!(sub(g,id,"Phyrexian")&&kind(g,id,CardType::Artifact));
    assert_eq!(stats(g,id),(n,n));
}
fn first(g:&Game)->ObjectId{g.player(A).hand[0]}
fn rolls(ev:&[Event],sides:i32)->Vec<i32>{ev.iter().filter_map(|e|match e{
    Event::DiceRolled{player:A,sides:s,result} if *s==sides=>Some(*result),_=>None
}).collect()}

pub(crate) fn check(g:Game,row:&Value,db:&mut CardDb){
    let name=row["name"].as_str().unwrap();
    assert_eq!(g.obj(first(&g)).card.name,name);
    match row["group"].as_str().unwrap(){
        "tokens"=>token_cases(g,name,db),
        "stack"=>stack_cases(g,name,db),
        "combat"=>combat_cases(g,name,db),
        "target"=>target_cases(g,name,db),
        "votes"=>vote_cases(g,name),
        "loops"=>loop_cases(g,name),
        "hands"=>hand_cases(g,name,db),
        _=>panic!("untested group {name}")
    }
}
fn token_cases(mut g:Game,n:&str,db:&mut CardDb){
    let id=first(&g);
    match n{
        "Excise the Imperfect"=>{
            let target=field(&g,B,"Rumbling Baloth");
            invalid(&g,id,one(Object(field(&g,B,"Forest"))));
            cast(&mut g,id,one(Object(target)));moved(&g,target,Exile);
            assert!(tokens(&g,A).is_empty());
            let token=incubator(&g,B,4);transform(&mut g,B,token,4);
        }
        "Glistening Dawn"=>{
            let lands=g.permanents_of(A).len() as i32;assert_eq!(lands,7);
            cast(&mut g,id,Choices::default());
            let t=tokens(&g,A);assert_eq!(t.len(),2);assert!(tokens(&g,B).is_empty());
            for i in &t{assert!(sub(&g,*i,"Incubator"));assert_eq!(plus(&g,*i),lands)}
            transform(&mut g,A,t[0],lands);assert!(!g.is_creature(t[1]));
        }
        "Sunder the Gateway"=>{
            let rock=field(&g,B,"Bone Saw");
            let mut other=g.clone();
            invalid(&g,id,Choices{modes:vec![0],..one(Object(field(&g,A,"Memnite")))});
            cast(&mut g,id,Choices{modes:vec![0],..one(Object(rock))});
            moved(&g,rock,Graveyard);incubator(&g,A,2);
            cast(&mut other,id,mode(&[1]));
            let t=single(&other,A,"Phyrexian");
            assert_eq!(stats(&other,t),(2,2));assert_eq!(plus(&other,t),2);
            assert_eq!(other.obj(rock).zone,Battlefield);
        }
        "Traumatic Revelation"=>{
            let target=g.player(B).hand[0];
            play(&mut g,id,one(Player(B)));
            ask(&mut g,Purpose::Optional,A);
            let mut decline=g.clone();act(&mut decline,Action::yes(false));settle(&mut decline);
            act(&mut g,Action::yes(true));ask(&mut g,Purpose::Discard,A);
            let Decision::PickCards{options,..}=g.pending()else{panic!()};
            assert_eq!(options,vec![target]);
            incubator(&decline,A,3);assert_eq!(decline.player(B).hand.len(),2);
            act(&mut g,cards(&[target]));settle(&mut g);
            moved(&g,target,Graveyard);assert!(tokens(&g,A).is_empty());
        }
        "Giant Opportunity"=>{
            let copy=put(&mut g,db,A,n,Hand);
            cast(&mut g,id,Choices::default());let food=tokens(&g,A);
            assert_eq!(food.len(),3);assert!(food.iter().all(|&i|sub(&g,i,"Food")));
            play(&mut g,copy,Choices::default());ask(&mut g,Purpose::Optional,A);
            let mut more=g.clone();act(&mut more,Action::yes(false));settle(&mut more);
            assert_eq!(tokens(&more,A).len(),6);assert!(tokens(&more,A).iter().all(|&k|sub(&more,k,"Food")));
            act(&mut g,Action::yes(true));ask(&mut g,Purpose::Sacrifice,A);
            assert!(matches!(g.pending(),Decision::PickCards{min:2,max:2,..}));
            let mut ev=act(&mut g,cards(&food[..2]));ev.extend(settle(&mut g));
            assert_eq!(ev.iter().filter(|e|matches!(e,Event::Sacrificed{card,player:A}if food.contains(card))).count(),2);
            let after=tokens(&g,A);
            assert_eq!(after.len(),2);
            assert_eq!(food.iter().filter(|i|after.contains(i)).count(),1);
            let giant=after.into_iter().find(|&i|sub(&g,i,"Giant")).unwrap();
            assert_eq!(stats(&g,giant),(7,7));
        }
        "One Dozen Eyes"=>{
            invalid(&g,id,mode(&[0,1]));
            for (m,b,i) in [(vec![0],1,0),(vec![1],0,5),(vec![0,1],1,5)]{
                let mut s=g.clone();
                let c=Choices{optional_costs:if m.len()==2{vec![0]}else{vec![]},..mode(&m)};
                cast(&mut s,id,c);
                assert_eq!(tapped(&s,A),if m.len()==2{9}else{6});
                let t=tokens(&s,A);assert_eq!(t.len(),b+i);
                assert_eq!(t.iter().filter(|&&x|sub(&s,x,"Beast")&&stats(&s,x)==(5,5)).count(),b);
                assert_eq!(t.iter().filter(|&&x|sub(&s,x,"Insect")&&stats(&s,x)==(1,1)).count(),i);
            }
        }
        "Profane Transfusion"=>{
            let before=life(&g);
            invalid(&g,id,one(Player(B)));
            cast(&mut g,id,Choices::targets(vec![vec![Player(A),Player(B)]]));
            assert_eq!(life(&g),(before.1,before.0));let diff=(before.0-before.1).abs();
            let h=single(&g,A,"Horror");
            assert!(kind(&g,h,CardType::Artifact));assert_eq!(stats(&g,h),(diff,diff));assert!(tokens(&g,B).is_empty());
        }
        "Sylvan Offering"=>{
            for num in [0,3]{
                let mut s=g.clone();cast(&mut s,id,x(num));
                for p in [A,B]{
                    let t=tokens(&s,p);
                    if num==0{assert!(t.is_empty());continue}
                    assert_eq!(t.len(),4);
                    assert_eq!(t.iter().filter(|&&x|sub(&s,x,"Treefolk")&&stats(&s,x)==(3,3)).count(),1);
                    assert_eq!(t.iter().filter(|&&x|sub(&s,x,"Elf")&&sub(&s,x,"Warrior")&&stats(&s,x)==(1,1)).count(),3);
                }
            }
        }
        "Violent Echoes"=>{
            let foe=field(&g,B,"Rumbling Baloth");
            let mut other=g.clone();let big=put(&mut other,db,B,"Colossal Dreadmaw",Battlefield);
            cast(&mut other,id,one(Object(big)));moved(&other,big,Graveyard);assert!(tokens(&other,A).is_empty());
            cast(&mut g,id,one(Object(foe)));moved(&g,foe,Graveyard);jace(&g,2);
        }
        "Rewrite Regrets"=>{
            let graves=g.player(A).graveyard.clone();
            for bad in [graves[1],graves[2],g.player(B).graveyard[0]]{invalid(&g,id,one(Object(bad)))}
            cast(&mut g,id,one(Object(graves[0])));
            let back=moved(&g,graves[0],Battlefield);assert_eq!(g.obj(back).controller,A);jace(&g,2);
        }
        "Jace's Machinations"=>{
            advance(&mut g,|s|s.active==B&&s.step==Step::Main1&&s.pending().player()==Some(A));
            cast(&mut g,id,Choices::default());let j=jace(&g,8);
            at(&mut g,A);let before=hands(&g);
            act(&mut g,Action::Activate{source:j,index:1,choices:Choices::default()});
            jace(&g,5);settle(&mut g);assert_eq!(hands(&g),(before.0+1,before.1));
            assert_eq!(g.active,B);
        }
        "Fatehold Charm"=>{
            let foe=field(&g,B,"Rumbling Baloth");let bear=field(&g,A,"Runeclaw Bear");
            let bot=field(&g,A,"Memnite");
            let mut s=g.clone();cast(&mut s,id,mode(&[0]));jace(&s,2);assert_eq!(hands(&s),(1,0));
            let mut s=g.clone();cast(&mut s,id,Choices{modes:vec![1],..one(Object(foe))});
            moved(&s,foe,Hand);assert!(tokens(&s,A).is_empty());
            cast(&mut g,id,mode(&[2]));
            assert_eq!(stats(&g,bear),(3,4));assert_eq!(stats(&g,bot),(2,3));assert_eq!(stats(&g,foe),(4,4));
            next(&mut g);assert_eq!(stats(&g,bear),(2,2));
        }
        "Kayla's Command"=>{
            let bear=field(&g,A,"Runeclaw Bear");
            invalid(&g,id,mode(&[0]));
            let mut s=g.clone();play(&mut s,id,mode(&[0,1]));
            drive(&mut s,quiet,|q|match q.pending(){
                Decision::PickCards{options,..} if options.contains(&bear)=>Some(cards(&[bear])),_=>None
            });
            let t=single(&s,A,"Construct");assert_eq!(stats(&s,t),(2,2));assert!(kind(&s,t,CardType::Artifact));
            assert_eq!(plus(&s,bear),1);assert!(kw(&s,bear,Keyword::DoubleStrike));
            next(&mut s);assert!(!kw(&s,bear,Keyword::DoubleStrike));assert_eq!(plus(&s,bear),1);
            play(&mut g,id,mode(&[2,3]));
            let land=*g.player(A).library.last().unwrap();
            let mut scry=false;
            drive(&mut g,quiet,|s|match s.pending(){
                Decision::PickCards{options,..}if options.contains(&land)=>Some(cards(&[land])),
                Decision::Arrange{purpose:Purpose::Scry,cards,..}=>{assert_eq!(cards.len(),2);scry=true;None}
                _=>None
            });
            assert!(scry);moved(&g,land,Hand);assert_eq!(life(&g),(22,20));
        }
        "Extinction Event"=>{
            let even=[field(&g,A,"Memnite"),field(&g,A,"Runeclaw Bear"),field(&g,B,"Rumbling Baloth")];
            let odd=field(&g,B,"Wind Drake");
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::ChooseEffect,A);
            for pick in 0..2{
                let mut s=g.clone();act(&mut s,option(pick));settle(&mut s);
                for c in even.into_iter().chain([odd]){
                    if (c==odd)==(pick==0){moved(&s,c,Exile);}else{assert_eq!(s.obj(c).zone,Battlefield)}
                }
            }
        }
        "Mercurial Transformation"=>{
            let fly=field(&g,B,"Wind Drake");
            invalid(&g,id,one(Object(field(&g,A,"Island"))));
            play(&mut g,id,one(Object(fly)));ask(&mut g,Purpose::ChooseEffect,A);
            for (i,t,v)in [(0,"Frog",1),(1,"Octopus",4)]{
                let mut s=g.clone();act(&mut s,option(i));settle(&mut s);
                assert!(sub(&s,fly,t)&&!sub(&s,fly,"Drake"));assert_eq!(stats(&s,fly),(v,v));
                assert!(!kw(&s,fly,Keyword::Flying));next(&mut s);
                assert!(kw(&s,fly,Keyword::Flying)&&sub(&s,fly,"Drake"));assert_eq!(stats(&s,fly),(2,2));
            }
        }
        "Turnabout"=>{
            let own=field(&g,A,"Runeclaw Bear");
            let ids=g.permanents_of(B);
            for i in 0..6{
                let mut s=g.clone();let was=i%2==1;
                if was{for &id in &ids{s.dev(mtg_engine::DevOp::Tap{card:id,tapped:true}).unwrap();}s.refresh()}
                play(&mut s,id,one(Player(B)));ask(&mut s,Purpose::ChooseEffect,A);
                act(&mut s,option(i));settle(&mut s);
                let t=[CardType::Artifact,CardType::Creature,CardType::Land][i/2];
                for &k in &ids{assert_eq!(s.obj(k).tapped,was^kind(&s,k,t))}
                assert!(!s.obj(own).tapped);
            }
        }
        "Zimone's Hypothesis"=>{
            let bear=field(&g,A,"Runeclaw Bear");let foe=field(&g,B,"Rumbling Baloth");
            let bot=field(&g,B,"Memnite");let fly=field(&g,B,"Wind Drake");
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::Optional,A);
            let mut odd=g.clone();act(&mut odd,Action::yes(false));ask(&mut odd,Purpose::ChooseEffect,A);
            act(&mut odd,option(0));settle(&mut odd);moved(&odd,bot,Hand);
            for k in [bear,foe,fly]{assert_eq!(odd.obj(k).zone,Battlefield);assert_eq!(plus(&odd,k),0)}
            act(&mut g,Action::yes(true));ask(&mut g,Purpose::ChooseCard,A);
            act(&mut g,cards(&[bear]));ask(&mut g,Purpose::ChooseEffect,A);assert_eq!(plus(&g,bear),1);
            act(&mut g,option(1));settle(&mut g);
            assert_eq!(stats(&g,bear),(3,3));moved(&g,foe,Hand);moved(&g,fly,Hand);assert_eq!(g.obj(bot).zone,Battlefield);
        }
        "Contraband Livestock"=>{
            let target=field(&g,B,"Rumbling Baloth");let mut seen=[false;3];
            for seed in 0..120{
                let mut s=g.clone();s.rng=mtg_engine::rng::Rng::new(seed);
                let ev=cast(&mut s,id,one(Object(target)));moved(&s,target,Exile);
                let dice=rolls(&ev,20);assert_eq!(dice.len(),1);
                let (i,t,pt)=match dice[0]{1..=9=>(0,"Ox",(4,4)),10..=19=>(1,"Boar",(2,2)),20=>(2,"Goat",(0,1)),_=>panic!()};
                let animal=single(&s,B,t);assert_eq!(stats(&s,animal),pt);seen[i]=true;
                assert!(tokens(&s,A).is_empty());if seen.iter().all(|x|*x){break}
            }
            assert_eq!(seen,[true;3]);
        }
        "Grave Endeavor"|"Reckless Endeavor"=>{
            let grave=n=="Grave Endeavor";let sides=if grave{10}else{12};
            play(&mut g,id,Choices::default());
            let ev=drive(&mut g,|s|quiet(s)||s.pending().purpose()==Some(Purpose::DiceResult),|_|None);
            let dice=rolls(&ev,sides);assert_eq!(dice.len(),2);assert_ne!(dice[0],dice[1]);
            let Decision::PickOptions{options,..}=g.pending()else{panic!("missing dice")};
            for i in 0..2{
                let mut s=g.clone();
                let chosen=dice[i];let other=dice[1-i];
                let pick=options.iter().position(|o|*o==Opt::Mode(chosen as usize)).unwrap();
                act(&mut s,option(pick));
                drive(&mut s,quiet,|q|match q.pending(){
                    Decision::PickCards{options,..} if grave=>{assert_eq!(options,vec![g.player(A).graveyard[0]]);Some(cards(&options))}
                    _=>None
                });
                if grave{
                    let back=moved(&s,g.player(A).graveyard[0],Battlefield);
                    assert_eq!(plus(&s,back),chosen);assert_eq!(stats(&s,back),(2+chosen,2+chosen));
                    assert_eq!(life(&s),(20+other,20-other))
                }else{
                    let t=tokens(&s,A);assert_eq!(t.len(),other as usize);assert!(t.iter().all(|&x|sub(&s,x,"Treasure")));
                    moved(&s,field(&g,A,"Memnite"),Graveyard);
                    let foe=field(&g,B,"Rumbling Baloth");
                    if chosen>=4{moved(&s,foe,Graveyard);}else{assert_eq!(s.obj(foe).damage,chosen)}
                }
            }
        }
        _=>panic!("untested token spell {n}")
    }
}


fn change(q:&Game,t:Target)->Option<Action>{
    match q.pending(){
        Decision::PickTargets{purpose:Purpose::NewTargets,options,..}=>{
            assert!(options.contains(&t),"missing {t:?} in {options:?}");
            Some(Action::PickTargets{targets:vec![t]})
        }
        _=>None
    }
}
fn respond(g:&mut Game,t:Option<Target>)->ObjectId{
    let id=g.player(B).hand[0];
    let o=play(g,id,t.map(one).unwrap_or_default());
    at(g,A);assert_eq!(g.stack.len(),1);o
}
fn require_battlefield(g:&Game,target:ObjectId,p:PlayerId){
    let obj=moved(g,target,Battlefield);assert_eq!(g.obj(obj).controller,p);assert_eq!(g.obj(obj).owner,B);
}
fn stack_cases(mut g:Game,n:&str,db:&mut CardDb){
    let id=first(&g);
    match n{
        "Choreographed Sparks"=>{
            let mut s=g.clone();
            let spell=put(&mut s,db,A,"Shock",Hand);
            let shock=play(&mut s,spell,one(Player(B)));
            play(&mut s,id,Choices{modes:vec![0],..one(Object(shock))});
            drive(&mut s,quiet,|q|change(q,Player(A)));assert_eq!(life(&s),(18,18));
            let card=g.player(A).hand[1];
            let bear=play(&mut g,card,Choices::default());
            invalid(&g,id,Choices{modes:vec![0],..one(Object(bear))});
            cast(&mut g,id,Choices{modes:vec![1],..one(Object(bear))});
            let original=moved(&g,bear,Battlefield);
            let token=single(&g,A,"Bear");
            assert!(kw(&g,token,Keyword::Haste)&&!kw(&g,original,Keyword::Haste));
            assert_eq!(stats(&g,token),(2,2));
            next(&mut g);assert!(tokens(&g,A).is_empty());assert_eq!(g.obj(original).zone,Battlefield);
            return
        }
        "Increasing Vengeance"=>{
            let original=g.player(A).hand[1];
            let shock=play(&mut g,original,one(Player(B)));
            let stack=play(&mut g,id,one(Object(shock)));
            drive(&mut g,quiet,|q|change(q,Player(A)));assert_eq!(life(&g),(18,18));
            let again=moved(&g,stack,Graveyard);
            let spell=put(&mut g,db,A,"Shock",Hand);
            for _ in 0..2{put(&mut g,db,A,"Mountain",Battlefield);}
            let second=play(&mut g,spell,one(Player(B)));
            let fb=play(&mut g,again,Choices{flashback:true,..one(Object(second))});
            drive(&mut g,quiet,|q|change(q,Player(A)));
            assert_eq!(life(&g),(14,16));moved(&g,fb,Exile);return
        }
        "Interdict"=>{
            let source=field(&g,B,"Prodigal Sorcerer");
            let undo=put(&mut g,db,B,"Twiddle",Hand);
            put(&mut g,db,B,"Island",Battlefield);
            let activate=Action::Activate{source,index:0,choices:one(Player(A))};
            act(&mut g,activate.clone());assert!(g.obj(source).tapped);
            at(&mut g,A);let ability=g.stack_item_object(0).unwrap();
            invalid(&g,id,one(Object(source)));
            cast(&mut g,id,one(Object(ability)));
            assert_eq!(life(&g),(20,20));assert_eq!(hands(&g),(1,1));
            play(&mut g,undo,one(Object(source)));
            drive(&mut g,quiet,|q|match q.pending(){
                Decision::PickOptions{purpose:Purpose::TapOrUntap,..}=>Some(option(1)),_=>None
            });
            assert!(!g.obj(source).tapped);assert!(g.submit(B,activate.clone()).is_err());
            next(&mut g);at(&mut g,B);act(&mut g,activate);settle(&mut g);assert_eq!(life(&g),(19,20));return
        }
        "Endless Detour"=>{
            let permanent=field(&g,B,"Rumbling Baloth");
            let corpse=g.player(B).graveyard[0];
            let land=put(&mut g,db,B,"Forest",Graveyard);
            invalid(&g,id,one(Object(field(&g,A,"Forest"))));
            for (target,where_to) in [(permanent,0),(corpse,1),(land,0)]{
                let mut s=g.clone();play(&mut s,id,one(Object(target)));ask(&mut s,Purpose::ChooseEffect,B);
                act(&mut s,option(where_to));settle(&mut s);let new=moved(&s,target,Library);
                let lib=&s.player(B).library;assert_eq!(new,if where_to==0{*lib.last().unwrap()}else{lib[0]});
            }
            let bolt=put(&mut g,db,B,"Shock",Hand);put(&mut g,db,B,"Mountain",Battlefield);
            at(&mut g,B);let spell=play(&mut g,bolt,one(Player(A)));at(&mut g,A);
            play(&mut g,id,one(Object(spell)));ask(&mut g,Purpose::ChooseEffect,B);
            act(&mut g,option(1));settle(&mut g);
            assert_eq!(g.player(B).library[0],moved(&g,spell,Library));assert_eq!(life(&g),(20,20));
            return
        }
        "Dazzling Denial"=>{
            let bird=field(&g,A,"Suntail Hawk");
            let mut full=g.clone();
            for _ in 0..2{put(&mut full,db,B,"Forest",Battlefield);}
            let spell=respond(&mut full,None);play(&mut full,id,one(Object(spell)));
            ask(&mut full,Purpose::PayCost,B);act(&mut full,Action::yes(true));settle(&mut full);
            require_battlefield(&full,spell,B);assert_eq!(tapped(&full,B),6);
            let mut s=g.clone();
            let bolt=put(&mut s,db,B,"Shock",Hand);put(&mut s,db,B,"Mountain",Battlefield);
            cast(&mut s,bolt,one(Object(bird)));moved(&s,bird,Graveyard);
            let spell=respond(&mut s,None);
            play(&mut s,id,one(Object(spell)));ask(&mut s,Purpose::PayCost,B);
            act(&mut s,Action::yes(true));settle(&mut s);require_battlefield(&s,spell,B);assert_eq!(tapped(&s,B),5);
        }
        "Desertion"=>{
            let mut s=g.clone();
            let bolt=put(&mut s,db,B,"Shock",Hand);put(&mut s,db,B,"Mountain",Battlefield);
            let spell=play(&mut s,bolt,one(Player(A)));at(&mut s,A);
            cast(&mut s,id,one(Object(spell)));moved(&s,spell,Graveyard);assert_eq!(life(&s),(20,20));
            let mut artifact=g.clone();
            let prism=put(&mut artifact,db,B,"Prophetic Prism",Hand);
            let spell=play(&mut artifact,prism,Choices::default());at(&mut artifact,A);
            let top=*artifact.player(A).library.last().unwrap();
            cast(&mut artifact,id,one(Object(spell)));require_battlefield(&artifact,spell,A);
            moved(&artifact,top,Hand);assert_eq!(hands(&artifact),(1,1));
            let mut protected=g.clone();
            let smiter=put(&mut protected,db,B,"Loxodon Smiter",Hand);put(&mut protected,db,B,"Plains",Battlefield);
            let spell=play(&mut protected,smiter,Choices::default());at(&mut protected,A);
            let ev=cast(&mut protected,id,one(Object(spell)));
            assert!(ev.iter().any(|e|matches!(e,Event::CounterFailed{card}if *card==spell)));
            require_battlefield(&protected,spell,B);
        }
        "Change the Equation"=>{
            let mut s=g.clone();
            let small=put(&mut s,db,B,"Memnite",Hand);
            let spell=play(&mut s,small,Choices::default());at(&mut s,A);
            invalid(&s,id,Choices{modes:vec![1],..one(Object(spell))});
            cast(&mut s,id,Choices{modes:vec![0],..one(Object(spell))});moved(&s,spell,Graveyard);
        }
        "Anticognition"=>{
            let mut s=g.clone();
            let helper=put(&mut s,db,B,"Tormod's Crypt",Battlefield);
            let clear=s.legal_actions_of_card(B,helper).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==vec![vec![Player(B)]])).unwrap();
            act(&mut s,clear);
            settle(&mut s);assert!(s.player(B).graveyard.is_empty());
            for _ in 0..2{put(&mut s,db,B,"Island",Battlefield);}
            let spell=respond(&mut s,None);
            play(&mut s,id,one(Object(spell)));ask(&mut s,Purpose::PayCost,B);
            act(&mut s,Action::yes(true));settle(&mut s);require_battlefield(&s,spell,B);
        }
        _=>{}
    }
    let target=match n{
        "Brazen Bluff"|"Chef's Kiss"|"Display of Power"|"Invert Polarity"|"Return the Favor"|
        "Reverberation"|"Split Decision"|"Sudden Substitution"|"Tempt with Mayhem"|"Wyll's Reversal"=>Some(Player(A)),
        _=>None
    };
    let spell=respond(&mut g,target);let t=Object(spell);
    match n{
        "Anticognition"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::Scry,A);
            let Decision::Arrange{cards,..}=g.pending()else{panic!()};
            assert_eq!(cards.len(),2);act(&mut g,Action::Arrange{piles:vec![vec![cards[1]],vec![cards[0]]]});
            settle(&mut g);moved(&g,spell,Graveyard);assert_eq!(g.player(A).library[0],cards[0]);
        }
        "Assimilate Essence"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::PayCost,B);
            let mut s=g.clone();act(&mut s,Action::yes(false));settle(&mut s);
            moved(&s,spell,Graveyard);assert!(tokens(&s,A).is_empty());
            act(&mut g,Action::yes(true));settle(&mut g);
            require_battlefield(&g,spell,B);assert_eq!(tapped(&g,B),6);incubator(&g,A,2);
        }
        "Bilbo's Gambit"=>{
            let mut s=g.clone();cast(&mut s,id,one(t));let back=moved(&s,spell,Hand);
            assert!(can_cast(&s,B,back)&&tokens(&s,B).is_empty());
            cast(&mut g,id,Choices{gift_to:Some(B),optional_costs:vec![0],..one(t)});
            let back=moved(&g,spell,Hand);single(&g,B,"Treasure");
            assert!(!can_cast(&g,B,back));invalid(&g,back,Choices::default());
            next(&mut g);next(&mut g);assert!(can_cast(&g,B,back));
        }
        "Brazen Bluff"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::ChooseEffect,B);
            let mut s=g.clone();act(&mut s,option(0));settle(&mut s);moved(&s,spell,Exile);
            assert_eq!(life(&s),(20,20));assert_eq!(hands(&s),(1,0));
            let free=g.player(A).hand[0];act(&mut g,option(1));
            drive(&mut g,quiet,|s|{
                if s.cast_window().is_some(){
                    return s.legal_actions_of_card(A,free).into_iter().find(|a|matches!(a,Action::Cast{..}))
                }
                match s.pending(){Decision::PickCards{options,..}if options.contains(&free)=>Some(cards(&[free])),_=>None}
            });
            assert_eq!(life(&g),(18,20));assert_eq!(hands(&g),(2,0));moved(&g,spell,Graveyard);
        }
        "Change the Equation"=>{
            invalid(&g,id,Choices{modes:vec![0],..one(t)});
            cast(&mut g,id,Choices{modes:vec![1],..one(t)});moved(&g,spell,Graveyard);
        }
        "Chef's Kiss"=>{
            play(&mut g,id,one(t));
            advance(&mut g,|q|quiet(q)||(q.stack.len()==2&&q.stack.iter().all(|s|s.controller==A)));
            assert_eq!(g.stack.len(),2);assert!(g.stack.iter().all(|s|s.controller==A&&s.targets==vec![vec![Player(B)]]));
            settle(&mut g);assert_eq!(life(&g),(20,16));moved(&g,spell,Graveyard);
        }
        "Commandeer"=>{
            let mut s=g.clone();cast(&mut s,id,one(t));require_battlefield(&s,spell,A);assert_eq!(tapped(&s,A),7);
            let blue=g.player(A).hand[1..].to_vec();
            invalid(&g,id,Choices{alt:Some(AltCast::Static(0)),cost_picks:vec![vec![blue[0],blue[0]]],..one(t)});
            play(&mut g,id,Choices{alt:Some(AltCast::Static(0)),cost_picks:vec![blue.clone()],..one(t)});
            for i in blue{moved(&g,i,Exile);}assert_eq!(tapped(&g,A),0);
            settle(&mut g);require_battlefield(&g,spell,A);
        }
        "Countersculpt"=>{
            let mut s=g.clone();let jac=put(&mut s,db,A,"Jace Beleren",Hand);
            cast(&mut s,id,Choices{cost_picks:vec![vec![jac]],..one(t)});
            moved(&s,spell,Graveyard);assert_eq!(s.obj(jac).zone,Hand);assert_eq!(tapped(&s,A),2);jace(&s,1);
            cast(&mut g,id,Choices{additional:1,..one(t)});moved(&g,spell,Graveyard);
            assert_eq!(tapped(&g,A),3);jace(&g,1);
        }
        "Dazzling Denial"=>{
            cast(&mut g,id,one(t));moved(&g,spell,Graveyard);assert_eq!(tapped(&g,B),2);
        }
        "Denied!"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::NameCard,A);
            for word in ["Shock","Island"]{
                let mut s=g.clone();let mut events=act(&mut s,Action::NameCard{name:word.into()});events.extend(settle(&mut s));
                assert!(events.iter().any(|e|matches!(e,Event::Revealed{player:B,cards} if cards==&g.player(B).hand)));
                if word=="Shock"{moved(&s,spell,Graveyard);}else{require_battlefield(&s,spell,B)}
                assert_eq!(s.player(B).hand,g.player(B).hand);
            }
        }
        "Desertion"=>{
            let events=cast(&mut g,id,one(t));
            assert!(events.iter().any(|e|matches!(e,Event::Countered{card}if *card==spell)));
            let stolen=moved(&g,spell,Battlefield);
            assert!(events.iter().any(|e|matches!(e,Event::ZoneChanged{from,to,from_zone:Stack,to_zone:Battlefield,..}if *from==spell&&*to==stolen)));
            assert_eq!((g.obj(stolen).owner,g.obj(stolen).controller),(B,A));
        }
        "Display of Power"=>{
            let mut s=g.clone();cast(&mut s,id,Choices::targets(vec![vec![]]));assert_eq!(life(&s),(18,20));
            let helper=put(&mut g,db,A,"Shock",Hand);put(&mut g,db,A,"Mountain",Battlefield);
            let second=play(&mut g,helper,one(Player(B)));
            play(&mut g,id,Choices::targets(vec![vec![t,Object(second)]]));
            drive(&mut g,quiet,|q|change(q,Player(B)));assert_eq!(life(&g),(18,14));
        }
        "Ertai's Meddling"=>{
            invalid(&g,id,one(t));cast(&mut g,id,Choices{x:2,..one(t)});
            let held=moved(&g,spell,Exile);let delay=CounterKind::Named("DELAY".into());
            assert_eq!(counters(&g,held,delay.clone()),2);next(&mut g);
            assert_eq!(counters(&g,held,delay.clone()),2);next(&mut g);
            assert_eq!(counters(&g,held,delay),1);next(&mut g);
            advance(&mut g,|q|q.active==B&&q.step==Step::Upkeep&&q.stack.iter().any(|a|a.card.is_some()));
            let delayed=g.stack.last().unwrap();assert_eq!(delayed.controller,B);
            let again=delayed.card.unwrap();assert_eq!(g.obj(again).card.name,"Runeclaw Bear");
            settle(&mut g);require_battlefield(&g,again,B);
        }
        "Invert Polarity"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::CoinCall,A);
            let mut outcomes=vec![];
            for pick in 0..2{
                let mut s=g.clone();let mut ev=act(&mut s,option(pick));
                ev.extend(drive(&mut s,|q|quiet(q)||matches!(q.pending(),Decision::Priority{..}),|q|change(q,Player(B))));
                let won=ev.iter().find_map(|e|match e{Event::CoinFlipped{won,..}=>Some(*won),_=>None}).unwrap();
                outcomes.push(won);
                if won{assert_eq!(s.stack[0].controller,A);settle(&mut s);assert_eq!(life(&s),(20,18))}
                else{assert!(quiet(&s));assert_eq!(life(&s),(20,20))}
                moved(&s,spell,Graveyard);
            }
            assert_ne!(outcomes[0],outcomes[1]);
        }
        "Mages' Contest"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::Bid,B);
            let mut s=g.clone();act(&mut s,Action::PickNumber{n:1});settle(&mut s);
            moved(&s,spell,Graveyard);assert_eq!(life(&s),(19,20));
            act(&mut g,Action::PickNumber{n:3});ask(&mut g,Purpose::Bid,A);
            act(&mut g,Action::PickNumber{n:3});settle(&mut g);require_battlefield(&g,spell,B);
            assert_eq!(life(&g),(20,17));
        }
        "Return the Favor"=>{
            for (m,totals) in [(vec![0],(18,18)),(vec![1],(20,18)),(vec![0,1],(20,16))]{
                let mut s=g.clone();let extra=m.len();
                play(&mut s,id,Choices{modes:m,..Choices::targets(vec![vec![t];extra])});
                assert_eq!(tapped(&s,A),2+extra);
                drive(&mut s,quiet,|q|change(q,Player(B)));assert_eq!(life(&s),totals);
            }
        }
        "Reverberation"=>{
            let mut s=g.clone();settle(&mut s);assert_eq!(life(&s),(17,20));
            cast(&mut g,id,one(t));assert_eq!(life(&g),(20,17));moved(&g,spell,Graveyard);
        }
        "Split Decision"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::Vote,A);
            for votes in [[0,0],[0,1],[1,1]]{
                let mut s=g.clone();act(&mut s,option(votes[0]));ask(&mut s,Purpose::Vote,B);
                act(&mut s,option(votes[1]));drive(&mut s,quiet,|q|change(q,Player(B)));
                assert_eq!(life(&s),if votes==[0,0]{(20,20)}else{(18,18)});
            }
        }
        "Sudden Substitution"=>{
            let bear=field(&g,A,"Runeclaw Bear");let bolt=g.player(A).hand[1];
            assert!(can_cast(&g,A,bolt));
            let mut opposite=g.clone();let foe=put(&mut opposite,db,B,"Rumbling Baloth",Battlefield);
            let mine=play(&mut opposite,bolt,one(Player(B)));at(&mut opposite,A);
            play(&mut opposite,id,two(Object(mine),Object(foe)));
            ask(&mut opposite,Purpose::Optional,B);
            let mut keep=opposite.clone();act(&mut keep,Action::yes(false));settle(&mut keep);
            assert_eq!(keep.obj(foe).controller,A);assert_eq!(life(&keep),(18,18));
            act(&mut opposite,Action::yes(true));ask(&mut opposite,Purpose::NewTargets,B);
            act(&mut opposite,Action::PickTargets{targets:vec![Player(A)]});
            settle(&mut opposite);assert_eq!(life(&opposite),(16,20));assert_eq!(opposite.obj(foe).controller,A);
            play(&mut g,id,two(t,Object(bear)));assert!(!can_cast(&g,A,bolt));
            drive(&mut g,|q|q.stack.len()==1&&matches!(q.pending(),Decision::Priority{..}),|q|change(q,Player(B)));
            assert_eq!(g.obj(bear).controller,B);assert_eq!(g.stack[0].controller,A);
            settle(&mut g);assert_eq!(life(&g),(20,18));
        }
        "Tempt with Mayhem"=>{
            play(&mut g,id,one(t));ask(&mut g,Purpose::Optional,B);
            for accept in [false,true]{
                let mut s=g.clone();act(&mut s,Action::yes(accept));
                drive(&mut s,quiet,|q|change(q,Player(if q.pending().player()==Some(A){B}else{A})));
                assert_eq!(life(&s),if accept{(16,16)}else{(18,18)});
            }
        }
        "We Say Thee Nay!"=>{
            let mut s=g.clone();let bear=field(&g,A,"Runeclaw Bear");
            play(&mut s,id,one(t));ask(&mut s,Purpose::PayCost,B);act(&mut s,Action::yes(true));settle(&mut s);
            require_battlefield(&s,spell,B);assert!(!s.obj(bear).tapped);
            invalid(&g,id,Choices{optional_costs:vec![0],..one(t)});
            play(&mut g,id,Choices{optional_costs:vec![0],tap:vec![bear],..one(t)});
            assert!(g.obj(bear).tapped);settle(&mut g);moved(&g,spell,Graveyard);
        }
        "Wyll's Reversal"=>{
            let mut observed=[false;2];
            for seed in 0..24{
                let mut trial=g.clone();trial.rng=mtg_engine::rng::Rng::new(seed);
                let mut raw=0;
                for boost in [false,true]{
                    let mut q=trial.clone();
                    if boost{put(&mut q,db,A,"Emrakul, the Aeons Torn",Battlefield);}
                    play(&mut q,id,one(t));let ev=drive(&mut q,quiet,|q|change(q,Player(B)));
                    let d=rolls(&ev,20);assert_eq!(d.len(),1,"{ev:?}");
                    if boost{assert_eq!(raw,d[0])}else{raw=d[0];observed[usize::from(raw>=15)]=true}
                    assert_eq!(life(&q),if boost||raw>=15{(20,16)}else{(20,18)},"raw {raw} boost {boost}");
                }
                if observed==[true;2]{break}
            }
            assert_eq!(observed,[true;2]);
        }
        _=>panic!("untested response {n}")
    }
}


fn attack(g:&mut Game,ids:&[ObjectId],target:PlayerId){
    advance(g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
    act(g,Action::DeclareAttackers{attackers:ids.iter().map(|&i|(i,Player(target))).collect()});
    at(g,A);assert_eq!(g.step,Step::DeclareAttackers);
}
fn blocks(g:&mut Game,v:&[(ObjectId,ObjectId)]){
    advance(g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
    act(g,Action::DeclareBlockers{blocks:v.to_vec()});
    at(g,A);assert_eq!(g.step,Step::DeclareBlockers);
}
fn postcombat(g:&mut Game){
    let turn=g.turn;
    advance(g,|s|s.step==Step::Main2&&quiet(s));assert_eq!(g.turn,turn)
}
fn combat_cases(mut g:Game,n:&str,db:&mut CardDb){
    let id=first(&g);
    match n{
        "Blaze of Glory"=>{
            let guard=field(&g,A,"Runeclaw Bear");let big=field(&g,B,"Rumbling Baloth");
            let small=field(&g,B,"Runeclaw Bear");
            at(&mut g,A);invalid(&g,id,one(Object(guard)));
            let flyer=field(&g,B,"Wind Drake");
            attack(&mut g,&[big,small,flyer],A);invalid(&g,id,one(Object(big)));
            cast(&mut g,id,one(Object(guard)));
            advance(&mut g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
            let pair=(guard,big);
            assert_eq!(g.tail_block_capacity(guard),None);
            assert!(!g.can_block(guard,flyer));
            let required=g.required_blocks(&[guard],&[big,small,flyer]);
            assert_eq!(required.len(),2);assert!(required.contains(&pair)&&required.contains(&(guard,small)));
            assert!(g.submit(A,Action::DeclareBlockers{blocks:vec![pair]}).is_err());
            act(&mut g,Action::DeclareBlockers{blocks:vec![pair,(guard,small)]});
            assert_eq!(g.combat.as_ref().unwrap().blocks.len(),2);postcombat(&mut g);
            assert_eq!(life(&g),(18,20));moved(&g,guard,Graveyard);
        }
        "Camouflage"=>{
            invalid(&g,id,Choices::default());let bear=field(&g,A,"Runeclaw Bear");let bot=field(&g,A,"Memnite");
            let first=field(&g,B,"Rumbling Baloth");let second=field(&g,B,"Runeclaw Bear");
            attack(&mut g,&[bear,bot],B);cast(&mut g,id,Choices::default());
            advance(&mut g,|s|s.step==Step::DeclareBlockers);
            for i in [first,second]{
                let Decision::PickCards{purpose:Purpose::BlockPile,player:B,options,min:0,..}=g.pending()else{panic!("expected blocking pile, {:?}",g.pending())};
                assert!(options.contains(&i));if i==second{assert!(!options.contains(&first))}
                act(&mut g,cards(&[i]));
            }
            let b=&g.combat.as_ref().unwrap().blocks;
            assert_eq!(b.len(),2);assert_ne!(b[0].1,b[1].1);assert_ne!(b[0].0,b[1].0);
            postcombat(&mut g);assert_eq!(life(&g),(20,20));moved(&g,bear,Graveyard);moved(&g,bot,Graveyard);
        }
        "Cobra Trap"=>{
            let alt=Choices{alt:Some(AltCast::Static(0)),..Choices::default()};
            invalid(&g,id,alt.clone());
            let mut full=g.clone();cast(&mut full,id,Choices::default());assert_eq!(tapped(&full,A),6);
            let rock=field(&g,A,"Bone Saw");
            let mut self_hit=g.clone();
            let shatter=put(&mut self_hit,db,A,"Shatter",Hand);
            put(&mut self_hit,db,A,"Mountain",Battlefield);
            put(&mut self_hit,db,A,"Wastes",Battlefield);
            cast(&mut self_hit,shatter,one(Object(rock)));moved(&self_hit,rock,Graveyard);
            invalid(&self_hit,id,alt.clone());
            at(&mut g,B);
            let destroy=g.player(B).hand[0];cast(&mut g,destroy,one(Object(rock)));
            moved(&g,rock,Graveyard);at(&mut g,A);
            let mut expired=g.clone();next(&mut expired);at(&mut expired,A);invalid(&expired,id,alt.clone());
            cast(&mut g,id,alt);assert_eq!(tapped(&g,A),1);
            for s in [&g,&full]{
                let t=tokens(s,A);assert_eq!(t.len(),4);
                assert!(t.iter().all(|&i|sub(s,i,"Snake")&&stats(s,i)==(1,1)));
            }
        }
        "Festival"=>{
            let big=field(&g,B,"Rumbling Baloth");
            at(&mut g,A);assert_eq!(g.step,Step::Upkeep);
            let mut before=g.clone();attack(&mut before,&[big],A);invalid(&before,id,Choices::default());
            cast(&mut g,id,Choices::default());
            advance(&mut g,|s|s.step==Step::BeginCombat);assert!(!g.attack_candidates().contains(&big));
            postcombat(&mut g);assert_eq!(life(&g),(20,20));next(&mut g);next(&mut g);
            attack(&mut g,&[big],A);
        }
        "Forth Eorlingas!"=>{
            cast(&mut g,id,x(2));let v=tokens(&g,A);assert_eq!(v.len(),2);
            for &i in &v{
                assert!(sub(&g,i,"Human")&&sub(&g,i,"Knight"));assert_eq!(stats(&g,i),(2,2));
                assert!(kw(&g,i,Keyword::Trample)&&kw(&g,i,Keyword::Haste))
            }
            assert!(g.monarch().is_none());attack(&mut g,&v,B);postcombat(&mut g);
            assert_eq!(life(&g),(20,16));assert_eq!(g.monarch(),Some(A));
        }
        "Glyph of Delusion"|"Glyph of Reincarnation"=>{
            let wall=field(&g,A,"Wall of Wood");let bear=field(&g,B,"Runeclaw Bear");
            attack(&mut g,&[bear],A);blocks(&mut g,&[(wall,bear)]);
            if n=="Glyph of Delusion"{
                invalid(&g,id,two(Object(wall),Object(wall)));
                let other=put(&mut g,db,A,"Wall of Wood",Battlefield);
                invalid(&g,id,two(Object(other),Object(bear)));
                let choices=g.legal_actions_of_card(A,id);
                assert!(choices.iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets==vec![vec![Object(wall)],vec![Object(bear)]])));
                assert!(!choices.iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets.first()==Some(&vec![Object(other)]))));
                cast(&mut g,id,two(Object(wall),Object(bear)));
                let glyph=CounterKind::Named("GLYPH".into());
                assert_eq!(counters(&g,bear,glyph.clone()),2);
                for remaining in [1,0]{
                    next(&mut g);next(&mut g);
                    assert_eq!(counters(&g,bear,glyph.clone()),remaining);assert!(g.obj(bear).tapped);
                }
                next(&mut g);next(&mut g);assert!(!g.obj(bear).tapped);
            }else{
                invalid(&g,id,one(Object(wall)));postcombat(&mut g);
                let corpse=g.player(B).graveyard[0];
                at(&mut g,A);play(&mut g,id,one(Object(wall)));
                drive(&mut g,quiet,|s|match s.pending(){
                    Decision::PickCards{options,..}if options.contains(&corpse)=>Some(cards(&[corpse])),_=>None
                });
                moved(&g,bear,Graveyard);let new=moved(&g,corpse,Battlefield);assert_eq!(g.obj(new).controller,B);
                assert_eq!(g.obj(wall).zone,Battlefield);
            }
        }
        "Illusionist's Gambit"=>{
            let attacker=field(&g,B,"Rumbling Baloth");
            attack(&mut g,&[attacker],A);invalid(&g,id,Choices::default());blocks(&mut g,&[]);
            assert!(g.obj(attacker).tapped);cast(&mut g,id,Choices::default());
            assert!(!g.obj(attacker).tapped);assert!(g.combat.as_ref().unwrap().attackers.is_empty());
            let turn=g.turn;
            advance(&mut g,|s|s.step==Step::BeginCombat);assert_eq!(g.turn,turn);
            assert!(!g.can_attack(attacker,Player(A)));postcombat(&mut g);assert_eq!(life(&g),(20,20));
        }
        "Melee"=>{
            let bear=field(&g,A,"Runeclaw Bear");
            invalid(&g,id,Choices::default());attack(&mut g,&[bear],B);cast(&mut g,id,Choices::default());
            advance(&mut g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
            assert_eq!(g.pending().player(),Some(A));act(&mut g,Action::DeclareBlockers{blocks:vec![]});
            postcombat(&mut g);assert_eq!(life(&g),(20,20));assert!(!g.obj(bear).tapped);
        }
        "Mirror Strike"=>{
            let attacker=field(&g,B,"Rumbling Baloth");
            attack(&mut g,&[attacker],A);invalid(&g,id,one(Object(attacker)));blocks(&mut g,&[]);
            let mut before=g.clone();postcombat(&mut before);assert_eq!(life(&before),(16,20));
            cast(&mut g,id,one(Object(attacker)));postcombat(&mut g);assert_eq!(life(&g),(20,16));
        }
        "Outmaneuver"=>{
            let bear=field(&g,A,"Runeclaw Bear");let foe=field(&g,B,"Rumbling Baloth");
            attack(&mut g,&[bear],B);blocks(&mut g,&[(foe,bear)]);
            invalid(&g,id,Choices{x:2,..one(Object(bear))});
            let mut before=g.clone();postcombat(&mut before);assert_eq!(life(&before),(20,20));
            assert_eq!(before.obj(foe).damage,2);
            cast(&mut g,id,Choices{x:1,..one(Object(bear))});postcombat(&mut g);
            assert_eq!(life(&g),(20,18));assert_eq!(g.obj(foe).damage,0);moved(&g,bear,Graveyard);
        }
        "Savage Beating"=>{
            let bear=field(&g,A,"Runeclaw Bear");invalid(&g,id,mode(&[0]));
            attack(&mut g,&[bear],B);
            for m in [vec![0],vec![1],vec![0,1]]{
                let mut s=g.clone();let twice=m.contains(&0);let again=m.contains(&1);
                cast(&mut s,id,Choices{optional_costs:if m.len()==2{vec![0]}else{vec![]},..mode(&m)});
                assert_eq!(s.obj(bear).tapped,!again);assert_eq!(kw(&s,bear,Keyword::DoubleStrike),twice);
                if again{
                    let turn=s.turn;attack(&mut s,&[bear],B);assert_eq!(s.turn,turn)
                }
                postcombat(&mut s);assert_eq!(life(&s),(20,if twice&&again{12}else{16}));
                next(&mut s);assert!(!kw(&s,bear,Keyword::DoubleStrike));
            }
        }
        "The Last Ronin's Technique"=>{
            let bear=field(&g,A,"Runeclaw Bear");let mut normal=g.clone();
            cast(&mut normal,id,Choices::default());
            let t=tokens(&normal,A);assert_eq!(t.len(),3);assert!(t.iter().all(|&i|!normal.obj(i).tapped));
            let sneak=Choices{alt:Some(AltCast::Sneak),cost_picks:vec![vec![bear]],..Choices::default()};
            invalid(&g,id,sneak.clone());
            attack(&mut g,&[bear],B);blocks(&mut g,&[]);
            play(&mut g,id,sneak);moved(&g,bear,Hand);settle(&mut g);
            let t=tokens(&g,A);assert_eq!(t.len(),3);assert_eq!(tapped(&g,A),5);
            for i in t{
                assert_eq!(stats(&g,i),(1,1));assert!(["Ninja","Turtle","Spirit"].iter().all(|t|sub(&g,i,t)));
                assert!(g.obj(i).tapped&&g.combat.as_ref().unwrap().attackers.contains(&(i,Player(B))))
            }
            postcombat(&mut g);assert_eq!(life(&g),(20,17))
        }
        "Winter's Chill"=>{
            let big=field(&g,B,"Rumbling Baloth");let small=field(&g,B,"Runeclaw Bear");
            attack(&mut g,&[big,small],A);
            invalid(&g,id,Choices{x:2,..Choices::targets(vec![vec![Object(big),Object(small)]])});
            play(&mut g,id,Choices{x:1,..one(Object(big))});ask(&mut g,Purpose::PayCost,B);
            for payment in 0..=2{
                let mut s=g.clone();act(&mut s,Action::yes(payment==2));
                if payment<2{ask(&mut s,Purpose::PayCost,B);act(&mut s,Action::yes(payment==1));}
                settle(&mut s);assert_eq!(tapped(&s,B),2+payment);assert_eq!(s.obj(big).zone,Battlefield);
                if payment==1{
                    let mut blocked=s.clone();let guard=field(&blocked,A,"Rumbling Baloth");
                    blocks(&mut blocked,&[(guard,big)]);postcombat(&mut blocked);
                    for k in [guard,big]{assert_eq!(blocked.obj(k).zone,Battlefield);assert_eq!(blocked.obj(k).damage,0);}
                    assert_eq!(life(&blocked),(18,20));
                }
                postcombat(&mut s);
                assert_eq!(life(&s),if payment==1{(18,20)}else{(14,20)});
                if payment==0{moved(&s,big,Graveyard);}else{assert_eq!(s.obj(big).zone,Battlefield)}
            }
        }
        _=>panic!("untested combat {n}")
    }
}


fn word(g:&mut Game,purpose:Purpose,word:Opt,absent:&[Opt]){
    ask(g,purpose,A);
    let Decision::PickOptions{options,..}=g.pending()else{panic!("expected text change")};
    assert!(absent.iter().all(|o|!options.contains(o)));
    act(g,option(options.iter().position(|o|o==&word).expect("missing word")));
}
fn change_land(g:&mut Game){
    word(g,Purpose::TextFrom,Opt::Subtype("Forest".into()),&[]);
    word(g,Purpose::TextTo,Opt::Subtype("Island".into()),&[Opt::Subtype("Forest".into())])
}
fn change_color(g:&mut Game){
    use mtg_engine::mana::Color;
    word(g,Purpose::TextFrom,Opt::Color(Color::R),&[]);
    word(g,Purpose::TextTo,Opt::Color(Color::G),&[Opt::Color(Color::R)])
}
fn target_cases(mut g:Game,n:&str,_db:&mut CardDb){
    use mtg_engine::mana::Color;
    let id=first(&g);
    match n{
        "Crystal Spray"|"Mind Bend"|"Spectral Shift"|"Trait Doctoring"|"Whim of Volrath"|"Magical Hack"=>{
            let land=field(&g,B,"Forest");let angel=field(&g,B,"Abbey Gargoyles");
            let permanent=matches!(n,"Magical Hack"|"Mind Bend"|"Spectral Shift");
            assert!(kw(&g,angel,Keyword::Protection(Color::R))&&sub(&g,land,"Forest"));
            let modes=if n=="Magical Hack"{vec![vec![]]}else if n=="Spectral Shift"{vec![vec![0],vec![1],vec![0,1]]}else{vec![vec![0],vec![1]]};
            for m in modes{
                let mut s=g.clone();
                let land_first=n=="Spectral Shift";
                let has_land=m.is_empty()||m.contains(&usize::from(!land_first));
                let has_color=m.contains(&usize::from(land_first));
                let buyback=n=="Whim of Volrath"&&has_land;
                let mut c=mode(&m);
                if m.len()==2||buyback{c.optional_costs=vec![0]}
                if has_land{c.targets.push(vec![Object(land)])}
                if has_color{c.targets.push(vec![Object(angel)])}
                let stack=play(&mut s,id,c);
                if has_land{change_land(&mut s)}
                if has_color{change_color(&mut s)}
                if n=="Trait Doctoring"{
                    let bear=field(&s,A,"Runeclaw Bear");
                    ask(&mut s,Purpose::Cipher,A);act(&mut s,cards(if has_land{std::slice::from_ref(&bear)}else{&[]}));
                }
                settle(&mut s);
                assert_eq!(sub(&s,land,"Island"),has_land);
                assert_eq!(sub(&s,land,"Forest"),!has_land);
                assert_eq!(kw(&s,angel,Keyword::Protection(Color::G)),has_color);
                assert_eq!(kw(&s,angel,Keyword::Protection(Color::R)),!has_color);
                if buyback{moved(&s,stack,Hand);assert_eq!(tapped(&s,A),3);}
                else if n=="Trait Doctoring"&&has_land{
                    moved(&s,stack,Exile);
                    let bear=field(&s,A,"Runeclaw Bear");
                    attack(&mut s,&[bear],B);
                    advance(&mut s,|q|q.cast_window().is_some()||q.step==Step::Main2);
                    let copy=s.cast_window().expect("missing cipher copy").card;
                    play(&mut s,copy,Choices{alt:Some(AltCast::Free),modes:vec![0],..one(Object(angel))});
                    change_color(&mut s);settle(&mut s);
                    assert!(kw(&s,angel,Keyword::Protection(Color::G)));
                }
                else{moved(&s,stack,Graveyard);if n=="Crystal Spray"{assert_eq!(hands(&s),(1,0))}}
                next(&mut s);assert_eq!(sub(&s,land,"Island"),has_land&&permanent);
                assert_eq!(kw(&s,angel,Keyword::Protection(Color::G)),has_color&&permanent);
            }
        }
        "Artificial Evolution"=>{
            let bear=field(&g,A,"Runeclaw Bear");
            play(&mut g,id,one(Object(bear)));
            word(&mut g,Purpose::TextFrom,Opt::Subtype("Bear".into()),&[]);
            word(&mut g,Purpose::TextTo,Opt::Subtype("Elf".into()),&[Opt::Subtype("Wall".into()),Opt::Subtype("Bear".into())]);
            settle(&mut g);assert!(sub(&g,bear,"Elf")&&!sub(&g,bear,"Bear"));next(&mut g);
            assert!(sub(&g,bear,"Elf"));assert_eq!(stats(&g,bear),(2,2));
        }
        "New Blood"=>{
            let bear=field(&g,B,"Runeclaw Bear");let vamp=field(&g,A,"Vampire Noble");
            invalid(&g,id,Choices{cost_picks:vec![vec![bear]],..one(Object(bear))});
            play(&mut g,id,Choices{cost_picks:vec![vec![vamp]],..one(Object(bear))});
            assert!(g.obj(vamp).tapped);assert_eq!(g.obj(bear).controller,B);
            word(&mut g,Purpose::TextFrom,Opt::Subtype("Bear".into()),&[]);
            settle(&mut g);next(&mut g);assert_eq!(g.obj(bear).controller,A);
            assert!(sub(&g,bear,"Vampire")&&!sub(&g,bear,"Bear"));
        }
        "Enchantment Alteration"=>{
            let bear=field(&g,A,"Runeclaw Bear");let other=field(&g,B,"Rumbling Baloth");
            let aura=g.player(A).hand[1];
            cast(&mut g,aura,one(Object(bear)));
            let attached=field(&g,A,"Holy Strength");
            assert_eq!(g.obj(attached).attached_to,Some(bear));assert_eq!(stats(&g,bear),(3,4));
            invalid(&g,id,one(Object(bear)));cast(&mut g,id,one(Object(attached)));
            assert_eq!(g.obj(attached).attached_to,Some(other));assert_eq!(stats(&g,bear),(2,2));assert_eq!(stats(&g,other),(5,6));
        }
        "Stolen Uniform"=>{
            let equip=field(&g,B,"Bone Saw");let bear=field(&g,A,"Runeclaw Bear");
            invalid(&g,id,two(Object(bear),Object(equip)));
            cast(&mut g,id,two(Object(equip),Object(bear)));
            assert_eq!(g.obj(equip).controller,A);assert_eq!(g.obj(equip).attached_to,Some(bear));assert_eq!(stats(&g,bear),(3,2));
            next(&mut g);assert_eq!(g.obj(equip).controller,B);assert_eq!(g.obj(equip).attached_to,None);
            assert_eq!(stats(&g,bear),(2,2));
        }
        "Assimilate the Wounded"=>{
            let ancient=g.player(B).graveyard[0];invalid(&g,id,one(Object(ancient)));
            let bear=field(&g,B,"Runeclaw Bear");let bolt=g.player(A).hand[1];
            cast(&mut g,bolt,one(Object(bear)));let corpse=moved(&g,bear,Graveyard);
            cast(&mut g,id,one(Object(corpse)));
            let converted=moved(&g,corpse,Battlefield);
            assert_eq!((g.obj(converted).controller,g.obj(converted).owner),(A,B));
            assert!(kind(&g,converted,CardType::Artifact)&&g.is_creature(converted)&&sub(&g,converted,"Borg")&&!sub(&g,converted,"Bear"));
            assert_eq!(plus(&g,converted),1);assert_eq!(stats(&g,converted),(3,3));assert_eq!(g.obj(ancient).zone,Graveyard);
        }
        "Hyperion's Atomic Vision"=>{
            let hero=g.player(A).hand[1];let bear=field(&g,B,"Runeclaw Bear");
            invalid(&g,id,one(Object(bear)));
            g.dev(mtg_engine::DevOp::Tap{card:bear,tapped:true}).unwrap();g.refresh();
            let mut s=g.clone();play(&mut s,id,one(Object(bear)));
            drive(&mut s,quiet,|q|{assert_ne!(q.pending().purpose(),Some(Purpose::Scry));None});
            moved(&s,bear,Graveyard);
            play(&mut g,id,Choices{optional_costs:vec![0],cost_picks:vec![vec![hero]],..one(Object(bear))});
            ask(&mut g,Purpose::Scry,A);assert_eq!(g.obj(hero).zone,Hand);
            let Decision::Arrange{cards,..}=g.pending()else{panic!()};assert_eq!(cards.len(),2);
            act(&mut g,Action::Arrange{piles:vec![vec![cards[1]],vec![cards[0]]]});settle(&mut g);
            assert_eq!(g.player(A).library[0],cards[0]);moved(&g,bear,Graveyard);
        }
        "Hulk's Thunderclap"=>{
            let gamma=g.player(A).hand[1];let source=field(&g,A,"Rumbling Baloth");
            let bear=field(&g,B,"Runeclaw Bear");let artifact=field(&g,B,"Bone Saw");
            let mut s=g.clone();let c=two(Object(source),Object(bear));
            let mut normal=c.clone();normal.targets.push(vec![]);
            let mut illegal=normal.clone();illegal.targets[2].push(Object(artifact));invalid(&g,id,illegal);
            cast(&mut s,id,normal.clone());moved(&s,bear,Graveyard);assert_eq!(s.obj(artifact).zone,Battlefield);
            let mut paid=Choices{optional_costs:vec![0],cost_picks:vec![vec![gamma]],..normal};
            invalid(&g,id,paid.clone());paid.targets[2].push(Object(artifact));
            let actions=g.legal_actions_of_card(A,id);
            for extra in [false,true]{
                assert!(actions.iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.optional_costs.is_empty()!=extra&&choices.targets[2].len()==usize::from(extra))));
            }
            let event=cast(&mut g,id,paid);moved(&g,artifact,Graveyard);moved(&g,bear,Graveyard);
            assert!(event.iter().any(|e|matches!(e,Event::Damage{source:a,target:Object(k),amount:4,..}if *a==source&&*k==bear)));
            assert_eq!(g.obj(gamma).zone,Hand);
        }
        "Titan's Presence"=>{
            let reveal=g.player(A).hand[1];
            for (target,exiled)in [("Runeclaw Bear",true),("Craw Wurm",false)]{
                let mut s=g.clone();let t=field(&s,B,target);
                invalid(&s,id,Choices{cost_picks:vec![vec![id]],..one(Object(t))});
                cast(&mut s,id,Choices{cost_picks:vec![vec![reveal]],..one(Object(t))});
                assert_eq!(s.obj(reveal).zone,Hand);
                if exiled{moved(&s,t,Exile);}else{assert_eq!(s.obj(t).zone,Battlefield)}
            }
        }
        "Volcanic Offering"=>{
            let land=field(&g,B,"Evolving Wilds");let other=field(&g,B,"Terramorphic Expanse");
            let big=field(&g,B,"Rumbling Baloth");let fly=field(&g,B,"Wind Drake");
            let me=field(&g,A,"Runeclaw Bear");let basic=field(&g,B,"Forest");
            let c=Choices::targets(vec![vec![Object(land)],vec![],vec![Object(big)],vec![]]);
            act(&mut g,Action::Cast{card:id,choices:c});
            for (chosen,excluded)in [(other,basic),(fly,me)]{
                let Decision::PickTargets{purpose:Purpose::TargetsForOther,player:B,options,..}=g.pending()else{panic!("expected opposing selection {:?}",g.pending())};
                assert!(options.contains(&Object(chosen))&&!options.contains(&Object(excluded)));
                act(&mut g,Action::PickTargets{targets:vec![Object(chosen)]});
            }
            assert_eq!(g.stack.last().unwrap().targets.iter().flatten().cloned().collect::<Vec<_>>(),vec![Object(land),Object(other),Object(big),Object(fly)]);
            settle(&mut g);for k in [land,other,big,fly]{moved(&g,k,Graveyard);}
            for k in [me,basic]{assert_eq!(g.obj(k).zone,Battlefield)}
        }
        _=>panic!("untested target {n}")
    }
}


// Exact SA b49fb2d plane scripts used only to seed a two-plane scenario.
const THE_EON_FOG: &str = r#"Name:The Eon Fog
ManaCost:no cost
Types:Plane Equilor
R:Event$ BeginPhase | Phase$ Untap | ValidPlayer$ Player | Skip$ True | ActiveZones$ Command | Description$ Players skip their untap steps.
T:Mode$ ChaosEnsues | TriggerZones$ Command | Execute$ TrigUntap | TriggerDescription$ Whenever chaos ensues, untap all permanents you control.
SVar:TrigUntap:DB$ UntapAll | ValidCards$ Permanent.YouCtrl
Oracle:Players skip their untap steps.\nWhenever chaos ensues, untap all permanents you control.
"#;
const NAAR_ISLE: &str = r#"Name:Naar Isle
ManaCost:no cost
Types:Plane Wildfire
T:Mode$ Phase | Phase$ Upkeep | ValidPlayer$ You | TriggerZones$ Command | Execute$ TrigFlame | TriggerDescription$ At the beginning of your upkeep, put a flame counter on Naar Isle, then Naar Isle deals damage to you equal to the number of flame counters on it.
SVar:TrigFlame:DB$ PutCounter | Defined$ Self | CounterType$ FLAME | CounterNum$ 1 | SubAbility$ DBDamage
SVar:DBDamage:DB$ DealDamage | Defined$ You | NumDmg$ X
SVar:X:Count$CardCounters.FLAME
T:Mode$ ChaosEnsues | TriggerZones$ Command | Execute$ TrigChaos | TriggerDescription$ Whenever chaos ensues, Naar Isle deals 3 damage to target player or planeswalker.
SVar:TrigChaos:DB$ DealDamage | ValidTgts$ Player,Planeswalker | NumDmg$ 3
Oracle:At the beginning of your upkeep, put a flame counter on Naar Isle, then Naar Isle deals damage to you equal to the number of flame counters on it.\nWhenever chaos ensues, Naar Isle deals 3 damage to target player or planeswalker.
"#;

fn votes(g:&mut Game,picks:[usize;2])->Vec<Event>{
    let mut ev=vec![];
    for (p,i)in [A,B].into_iter().zip(picks){
        ask(g,Purpose::Vote,p);ev.extend(act(g,option(i)));
    }
    ev.extend(settle(g));ev
}
fn path_spell(mut g:Game,n:&str){
    use std::sync::Arc;
    let id=first(&g);
    let card=|script:&str|Arc::new(mtg_engine::CardDef::parse(script).unwrap());
    g.set_planechase(vec![vec![card(THE_EON_FOG),card(NAAR_ISLE)]],true);
    g.planar_start();let old=g.face_up_planes()[0];
    let old_name=g.obj(old).card.name.clone();
    let hands_before=g.player(A).hand.clone();
    let lands=g.player(A).library.iter().rev().take(2).copied().collect::<Vec<_>>();
    let corpse=*g.player(B).library.last().unwrap();
    let choices=match n{
        "Path of the Enigma"=>one(Player(B)),
        "Path of the Ghosthunter"=>x(3),
        _=>Choices::default()
    };
    play(&mut g,id,choices);
    drive(&mut g,|q|quiet(q)||q.pending().purpose()==Some(Purpose::Vote),|q|match q.pending(){
        Decision::PickCards{options,..}if n=="Path of the Animist"=>{
            assert!(lands.iter().all(|k|options.contains(k)));
            Some(cards(&lands))
        }
        Decision::PickCards{options,..}if n=="Path of the Schemer"=>{
            let selected=moved(q,corpse,Graveyard);assert!(options.contains(&selected));Some(cards(&[selected]))
        }
        _=>None
    });
    match n{
        "Path of the Animist"=>for l in lands{let land=moved(&g,l,Battlefield);assert!(g.obj(land).tapped)},
        "Path of the Enigma"=>assert_eq!(hands(&g),(0,4)),
        "Path of the Ghosthunter"=>{
            let t=tokens(&g,A);assert_eq!(t.len(),3);
            for c in t{assert!(sub(&g,c,"Spirit")&&kw(&g,c,Keyword::Flying));assert_eq!(stats(&g,c),(1,1))}
        }
        "Path of the Pyromancer"=>{
            for &k in &hands_before[1..]{moved(&g,k,Graveyard);}
            assert_eq!(hands(&g),(3,0));assert_eq!(g.player(A).pool.counts(),[0,0,0,2,0,0]);
        }
        "Path of the Schemer"=>{
            let milled=g.obj(corpse).moved_to.unwrap();
            let unit=moved(&g,milled,Battlefield);
            assert_eq!((g.obj(unit).owner,g.obj(unit).controller),(B,A));
            assert!(g.is_creature(unit)&&kind(&g,unit,CardType::Artifact));
            assert_eq!((g.player(A).graveyard.len(),g.player(B).graveyard.len()),(2,1));
        }
        _=>panic!("unknown path")
    }
    for picks in [[0,0],[0,1],[1,1]]{
        let mut s=g.clone();let events=votes(&mut s,picks);
        let after=s.planar_view().unwrap();
        if picks==[0,0]{
            assert!(events.iter().any(|e|matches!(e,Event::PlaneswalkedFrom{plane,..} if *plane==old)));
            assert_eq!(after.journey.len(),2);assert_eq!(after.chaos_count,0);
            assert_ne!(s.obj(after.face_up[0]).card.name,old_name);
        }else{
            assert_eq!(after.face_up,vec![old]);assert_eq!(after.chaos_count,1);
            assert!(events.iter().any(|e|matches!(e,Event::ChaosEnsued{player:A,..})));
            if old_name=="The Eon Fog"{assert_eq!(tapped(&s,A),0)}
            else{assert_eq!(life(&s),(17,20))}
        }
    }
}
fn vote_cases(mut g:Game,n:&str){
    let id=first(&g);
    match n{
        n if n.starts_with("Path of the ")=>path_spell(g,n),
        "Truth or Consequences"=>{
            play(&mut g,id,Choices::default());
            for picks in [[0,0],[0,1],[1,1]]{
                let mut s=g.clone();votes(&mut s,picks);let consequence=picks.iter().sum::<usize>();
                assert_eq!(hands(&s),(2-consequence,0));assert_eq!(life(&s),(20,20-3*consequence as i32));
            }
        }
        "Fateful Tempest"=>{
            let top=g.player(A).library.iter().rev().take(2).copied().collect::<Vec<_>>();
            play(&mut g,id,Choices::default());
            for picks in [[0,0],[0,1],[1,1]]{
                let mut s=g.clone();votes(&mut s,picks);let present=picks.iter().sum::<usize>();
                assert_eq!(life(&s),(20,[15,16,20][present]));
                for (k,&v)in top.iter().enumerate(){
                    moved(&s,v,if k<2-present{Graveyard}else{Exile});
                }
                if present==1{
                    let permitted=moved(&s,top[1],Exile);next(&mut s);next(&mut s);
                    assert!(can_cast(&s,A,permitted));next(&mut s);next(&mut s);assert!(!can_cast(&s,A,permitted));
                }
            }
        }
        "Wheel of Misfortune"|"Goblin Game"=>{
            let wheel=n=="Wheel of Misfortune";
            play(&mut g,id,Choices::default());
            let mut votes=vec![[1,3],[3,1],[3,3]];
            if wheel{votes.extend([[0,0],[0,2]])}
            for picks in votes{
                let mut s=g.clone();
                for (p,i)in [A,B].into_iter().zip(picks){
                    ask(&mut s,Purpose::ChooseNumber,p);
                    assert!(matches!(s.pending(),Decision::PickNumber{min,..}if min==i32::from(!wheel)));
                    act(&mut s,Action::PickNumber{n:i});
                    if p==A{assert_eq!(life(&s),(20,20));assert_eq!(hands(&s),hands(&g))}
                }
                settle(&mut s);
                let [a,b]=picks;
                if wheel{
                    assert_eq!(life(&s),(if a>=b{20-a}else{20},if b>=a{20-b}else{20}));
                    assert_eq!(hands(&s),(if a>b{7}else{1},if b>a{7}else{2}));
                    for (p,high)in [(A,a>b),(B,b>a)]{
                        for &k in &g.player(p).hand{
                            if high{moved(&s,k,Graveyard);}else{assert_eq!(s.obj(k).zone,Hand)}
                        }
                    }
                }else{
                    assert_eq!(life(&s),((20-a)/if a<=b{2}else{1},(20-b)/if b<=a{2}else{1}));
                }
            }
        }
        "Grenzo's Rebuttal"=>{
            let a=field(&g,A,"Runeclaw Bear");let b=field(&g,B,"Rumbling Baloth");
            let am=field(&g,A,"Mountain");let bm=field(&g,B,"Forest");
            let aa=field(&g,A,"Bone Saw");let ba=field(&g,B,"Bone Saw");
            play(&mut g,id,Choices::default());
            drive(&mut g,quiet,|q|match q.pending(){
                Decision::PickCards{player,options,..}=>{
                    assert!(options.iter().all(|&k|q.obj(k).controller!=player));
                    let pick=if player==A{[ba,b,bm]}else{[aa,a,am]};
                    assert!(pick.iter().all(|c|options.contains(c)));Some(cards(&pick))
                }
                _=>None
            });
            for k in [a,b,am,bm,aa,ba]{moved(&g,k,Graveyard);}
            let ogre=single(&g,A,"Ogre");assert_eq!(stats(&g,ogre),(4,4));
        }
        "Order of Succession"=>{
            let a=field(&g,A,"Runeclaw Bear");let b=field(&g,B,"Rumbling Baloth");let fly=field(&g,B,"Wind Drake");
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::Direction,A);
            for choice in 0..2{
                let mut s=g.clone();act(&mut s,option(choice));ask(&mut s,Purpose::ChooseCard,A);
                act(&mut s,cards(&[fly]));settle(&mut s);
                assert_eq!((s.obj(a).controller,s.obj(b).controller,s.obj(fly).controller),(B,B,A));
                assert_eq!((s.obj(a).owner,s.obj(fly).owner),(A,B));
            }
        }
        "Regna's Sanction"|"Zndrsplt's Judgment"=>{
            let friend=field(&g,A,"Runeclaw Bear");let foe=field(&g,B,"Rumbling Baloth");let fly=field(&g,B,"Wind Drake");
            let sanction=n=="Regna's Sanction";
            let purpose=if sanction{Purpose::AssignGroup}else{Purpose::ChooseEffect};
            play(&mut g,id,Choices::default());
            let mut count=0;
            drive(&mut g,quiet,|q|match q.pending(){
                Decision::PickOptions{player:A,purpose:p,..} if p==purpose=>{count+=1;Some(option(count-1))}
                Decision::PickCards{player,options,..}=>{
                    let chosen=if player==B{foe}else{friend};assert!(options.contains(&chosen));Some(cards(&[chosen]))
                }
                _=>None
            });
            assert_eq!(count,2);
            if sanction{
                assert_eq!(plus(&g,friend),1);assert_eq!(plus(&g,fly),0);assert!(g.obj(fly).tapped);assert!(!g.obj(foe).tapped);
            }else{
                moved(&g,foe,Hand);assert_eq!(g.obj(fly).zone,Battlefield);
                assert_eq!(g.obj(friend).zone,Battlefield);let copy=single(&g,A,"Bear");
                assert_eq!(stats(&g,copy),(2,2));assert!(tokens(&g,B).is_empty());
            }
        }
        "Rite of Ruin"=>{
            let kinds=[CardType::Artifact,CardType::Creature,CardType::Land];
            for (i,amounts) in [[1,2,3],[1,3,2],[2,1,3],[3,1,2],[2,3,1],[3,2,1]].into_iter().enumerate(){
                let mut s=g.clone();cast(&mut s,id,mode(&[i]));
                for p in [A,B]{
                    for (ty,count)in kinds.into_iter().zip(amounts){
                        let removed=g.permanents_of(p).into_iter().filter(|&k|kind(&g,k,ty)&&s.obj(k).moved_to.is_some_and(|m|s.obj(m).zone==Graveyard)).count();
                        assert_eq!(removed,count);
                    }
                }
            }
        }
        _=>panic!("unknown votes {n}")
    }
}


fn joined(g:Game,n:&str){
    let id=first(&g);
    for contributions in [[1,2],[0,0]]{
        let mut s=g.clone();
        play(&mut s,id,Choices::default());
        let sum=contributions.into_iter().sum::<i32>() as usize;
        let mut bidders=vec![];let mut searched=vec![];
        drive(&mut s,quiet,|q|match q.pending(){
            Decision::PickNumber{player,purpose:Purpose::ChooseNumber|Purpose::PayCost,..}=>{
                bidders.push(player);Some(Action::PickNumber{n:contributions[player.0 as usize]})
            }
            Decision::PickCards{player,options,max,..}if n=="Collective Voyage"=>{
                assert_eq!(max,sum);let take=&options[..sum];
                assert!(take.iter().all(|&k|q.obj(k).owner==player&&kind(q,k,CardType::Land)));
                searched.extend_from_slice(take);Some(cards(take))
            }
            _=>None
        });
        assert_eq!(bidders,vec![A,B]);
        for p in [A,B]{
            let paid=contributions[p.0 as usize]as usize+usize::from(p==A);
            assert_eq!(g.permanents_of(p).into_iter().filter(|&k|s.obj(k).tapped).count(),paid);
            match n{
                "Alliance of Arms"=>{
                    let t=tokens(&s,p);assert_eq!(t.len(),sum);
                    assert!(t.iter().all(|&k|sub(&s,k,"Soldier")&&stats(&s,k)==(1,1)));
                }
                "Collective Voyage"=>{
                    assert_eq!(searched.len(),2*sum);
                    for &k in &searched{
                        let land=moved(&s,k,Battlefield);
                        assert!(s.obj(land).tapped);assert_eq!(s.obj(land).controller,g.obj(k).owner);
                    }
                    assert_eq!(s.permanents_of(p).len(),g.permanents_of(p).len()+sum);
                }
                "Shared Trauma"|"Minds Aglow"=>{
                    let z=if n=="Shared Trauma"{Graveyard}else{Hand};
                    let library=&g.player(p).library;
                    assert_eq!(s.player(p).library.len()+sum,library.len());
                    for &k in library.iter().rev().take(sum){moved(&s,k,z);}
                }
                _=>panic!()
            }
        }
    }
}
fn loop_cases(mut g:Game,n:&str){
    let id=first(&g);
    match n{
        "Alliance of Arms"|"Collective Voyage"|"Shared Trauma"|"Minds Aglow"=>joined(g,n),
        "Plague of Vermin"=>{
            play(&mut g,id,Choices::default());
            for pair in [[1,2],[2,0],[0,0]]{
                for (p,num)in [A,B].into_iter().zip(pair){
                    ask(&mut g,Purpose::ChooseNumber,p);
                    assert!(tokens(&g,p).is_empty());
                    act(&mut g,Action::PickNumber{n:num});
                }
            }
            settle(&mut g);assert_eq!(life(&g),(17,18));
            for (p,total)in [(A,3),(B,2)]{
                let rats=tokens(&g,p);assert_eq!(rats.len(),total);
                assert!(rats.iter().all(|&i|sub(&g,i,"Rat")&&stats(&g,i)==(1,1)));
            }
        }
        "Choice of Damnations"=>{
            play(&mut g,id,one(Player(B)));ask(&mut g,Purpose::ChooseNumber,B);
            act(&mut g,Action::PickNumber{n:1});ask(&mut g,Purpose::ChooseEffect,A);
            let mut decline=g.clone();act(&mut decline,option(0));settle(&mut decline);
            assert_eq!(life(&decline),(20,19));assert_eq!(decline.permanents_of(B).len(),3);
            let all=g.permanents_of(B);
            act(&mut g,option(1));ask(&mut g,Purpose::Sacrifice,B);
            act(&mut g,cards(&all[..2]));settle(&mut g);
            assert_eq!(life(&g),(20,20));assert_eq!(g.permanents_of(B),all[2..]);
        }
        "Explosion of Riches"=>{
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::Optional,B);
            for yes in [false,true]{
                let mut s=g.clone();act(&mut s,Action::yes(yes));settle(&mut s);
                assert_eq!(hands(&s),(1,usize::from(yes)));
                assert_eq!(life(&s),if yes{(20,10)}else{(20,15)});
            }
        }
        "Trade Secrets"=>{
            play(&mut g,id,one(Player(B)));
            for (k,qty)in [3,0,4].into_iter().enumerate(){
                ask(&mut g,Purpose::ChooseNumber,A);
                assert_eq!(g.player(B).hand.len(),2*(k+1));
                assert!(matches!(g.pending(),Decision::PickNumber{min:0,max:4,..}));
                act(&mut g,Action::PickNumber{n:qty});ask(&mut g,Purpose::Optional,B);
                act(&mut g,Action::yes(k<2));
            }
            settle(&mut g);assert_eq!(hands(&g),(7,6));
        }
        "Game of Chaos"=>{
            play(&mut g,id,one(Player(B)));
            let mut delta=0;
            for i in 0..3{
                ask(&mut g,Purpose::CoinCall,A);
                let ev=act(&mut g,option(i%2));
                let won=ev.iter().find_map(|e|match e{Event::CoinFlipped{player:A,won,..}=>Some(*won),_=>None}).unwrap();
                let decider=if won{A}else{B};
                delta+=if won{1<<i}else{-(1<<i)};
                ask(&mut g,Purpose::Optional,decider);assert_eq!(life(&g),(20+delta,20-delta));act(&mut g,Action::yes(i<2));
            }
            settle(&mut g);assert_eq!(life(&g),(20+delta,20-delta));
        }
        "Shrouded Lore"=>{
            let grave=g.player(A).graveyard.clone();
            play(&mut g,id,one(Player(B)));ask(&mut g,Purpose::ChooseCard,B);
            act(&mut g,cards(&[grave[0]]));ask(&mut g,Purpose::PayCost,A);
            let mut s=g.clone();act(&mut s,Action::yes(false));settle(&mut s);moved(&s,grave[0],Hand);
            act(&mut g,Action::yes(true));ask(&mut g,Purpose::ChooseCard,B);
            let Decision::PickCards{options,..}=g.pending()else{panic!()};
            assert!(!options.contains(&grave[0]));assert!(options.contains(&grave[1]));
            act(&mut g,cards(&[grave[1]]));
            ask(&mut g,Purpose::PayCost,A);
            let mut all=g.clone();act(&mut all,Action::yes(true));
            drive(&mut all,quiet,|q|match q.pending(){
                Decision::PickCards{options,player,..}=>{assert_eq!(player,B);assert_eq!(options,vec![grave[2]]);Some(cards(&[grave[2]]))}
                _=>None
            });
            moved(&all,grave[2],Hand);assert_eq!(tapped(&all,A),3);
            assert_eq!(all.obj(grave[0]).zone,Graveyard);assert_eq!(all.obj(grave[1]).zone,Graveyard);
            act(&mut g,Action::yes(false));settle(&mut g);
            moved(&g,grave[1],Hand);assert_eq!(g.obj(grave[0]).zone,Graveyard);assert_eq!(tapped(&g,A),2);
        }
        "Forbidden Ritual"=>{
            let bear=field(&g,A,"Runeclaw Bear");let bot=field(&g,A,"Memnite");
            play(&mut g,id,one(Player(B)));
            for (i,k)in [bear,bot].into_iter().enumerate(){
                ask(&mut g,Purpose::Sacrifice,A);act(&mut g,cards(&[k]));moved(&g,k,Graveyard);
                ask(&mut g,Purpose::Optional,A);assert_eq!(life(&g),(20,18-2*i as i32));act(&mut g,Action::yes(i==0));
            }
            settle(&mut g);assert_eq!(life(&g),(20,16));
        }
        "Lim-Dûl's Vault"=>{
            let top=g.player(A).library.iter().rev().take(10).copied().collect::<Vec<_>>();
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::PayCost,A);
            for pay in [false,true]{
                let mut s=g.clone();
                act(&mut s,Action::yes(pay));
                let want=if pay{&top[5..]}else{&top[..5]};
                let mut order=vec![];let mut arranged=0;
                drive(&mut s,quiet,|q|match q.pending(){
                    Decision::Arrange{cards,piles,player,purpose,..}=>{
                        use mtg_engine::decision::Pile;
                        assert_eq!(player,A);assert_eq!(purpose,Purpose::LibraryOrder);
                        assert_eq!(cards.len(),5);
                        let bottom=pay&&arranged==0;
                        let original=if bottom{&top[..5]}else{want};
                        assert_eq!(piles,vec![if bottom{Pile::LibraryBottom}else{Pile::LibraryTop}]);
                        assert!(cards.iter().all(|c|original.contains(c)||q.obj(*c).moved_from.is_some_and(|k|original.contains(&k))));
                        order=cards.iter().rev().copied().collect::<Vec<_>>();
                        arranged+=1;Some(Action::Arrange{piles:vec![order.clone()]})
                    }
                    Decision::PickOptions{purpose:Purpose::PayCost,..}=>Some(Action::yes(false)),_=>None
                });
                assert_eq!(life(&s),(if pay{19}else{20},20));
                let after=s.player(A).library.iter().rev().take(5).copied().collect::<Vec<_>>();
                assert!(after.iter().all(|v|want.contains(v)||s.obj(*v).moved_from.is_some_and(|k|want.contains(&k))),"wrong top {after:?} vs {want:?}");assert_eq!(arranged,1+usize::from(pay));assert_eq!(after,order);
            }
        }
        "Dance with Calamity"=>{
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::Optional,A);
            assert_eq!(g.player(A).exile.len(),0);
            for (count,chosen) in [(0,0),(2,0),(2,1),(2,2),(6,2),(7,0)]{
                let mut s=g.clone();let mut accepted=0;let mut offered=0;
                let ev=drive(&mut s,quiet,|q|match q.pending(){
                    Decision::PickOptions{purpose:Purpose::Optional,player:A,..}=>{
                        assert_eq!(q.player(A).exile.len(),accepted);
                        accepted+=1;Some(Action::yes(accepted<=count))
                    }
                    Decision::PickCards{purpose:Purpose::CastCard,player:A,options,min,max,..}=>{
                        assert!(count>0&&count<=6);assert_eq!((min,max),(0,count));
                        assert_eq!(options.len(),count);assert!(options.iter().all(|k|q.obj(*k).zone==Exile));
                        offered+=1;Some(cards(&options[..chosen]))
                    }
                    _=>None
                });
                assert_eq!(offered,usize::from(count>0&&count<=6));
                assert_eq!(ev.iter().filter(|e|matches!(e,Event::SpellCast{player:A,..})).count(),chosen);
                assert_eq!(s.player(A).exile.len(),count-chosen);
                assert_eq!(s.permanents_of(A).iter().filter(|&&x|s.is_creature(x)).count(),chosen);
                assert!(s.player(A).exile.iter().all(|&k|!can_cast(&s,A,k)));
            }
        }
        _=>panic!("untested repeat {n}")
    }
}


fn time(g:&Game,id:ObjectId)->i32{counters(g,id,CounterKind::Named("TIME".into()))}
fn suspend(g:&mut Game,id:ObjectId)->ObjectId{
    let action=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{source,..}if *source==id)).unwrap();
    act(g,action);settle(g);moved(g,id,Exile)
}
fn release(g:&mut Game,id:ObjectId,n:i32)->ObjectId{
    for remaining in (1..=n).rev(){
        assert_eq!(time(g,id),remaining);next(g);assert_eq!(g.active,B);assert_eq!(time(g,id),remaining);
        advance(g,|s|s.cast_window().is_some()||(s.active==A&&s.step==Step::Main1&&quiet(s)));
        assert_eq!(time(g,id),remaining-1);
    }
    assert_eq!(g.cast_window().unwrap().card,id);
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{..})).unwrap();
    let Action::Cast{choices,..}=a else{unreachable!()};
    play(g,id,choices)
}
fn hand_cases(mut g:Game,n:&str,db:&mut CardDb){
    let id=first(&g);
    match n{
        "Archival Whorl"=>{
            let their_hand=g.player(B).hand.clone();let their_grave=g.player(B).graveyard.clone();
            for gift in [true,false]{
                let mut s=g.clone();
                cast(&mut s,id,if gift{Choices{gift_to:Some(B),..cost(0)}}else{Choices::default()});
                assert_eq!(s.player(A).hand.len(),7);assert_eq!(s.player(A).library.len(),15);
                assert_eq!(s.player(A).graveyard.len(),1);
                for k in g.player(A).hand[1..].iter().chain(g.player(A).graveyard.iter()){
                    assert!(s.obj(*k).moved_to.is_some());
                }
                if gift{
                    let t=tokens(&s,B);assert_eq!(t.len(),1);
                    assert_eq!(s.obj(t[0]).def.name,"Rhystic Study");assert!(kind(&s,t[0],CardType::Enchantment));
                    assert_eq!(s.player(B).hand,their_hand);assert_eq!(s.player(B).graveyard,their_grave);
                }else{
                    assert_eq!(s.player(B).hand.len(),7);assert!(s.player(B).graveyard.is_empty());
                    assert_eq!(s.player(B).library.len(),15);assert!(tokens(&s,B).is_empty());
                }
            }
        }
        "Hypergenesis"=>{
            let own=g.player(A).hand[1];let other=g.player(B).hand[0];
            assert!(!can_cast(&g,A,id));let ex=suspend(&mut g,id);assert_eq!(tapped(&g,A),3);
            let stack=release(&mut g,ex,3);
            let mut answered=vec![];
            drive(&mut g,quiet,|q|match q.pending(){
                Decision::PickCards{player,options,..}=>{
                    answered.push(player);
                    assert!(options.iter().all(|&i|q.obj(i).owner==player&&q.obj(i).zone==Hand));
                    let selected=if player==A{own}else{other};
                    Some(if options.contains(&selected){cards(&[selected])}else{cards(&[])})
                }
                _=>None
            });
            assert_eq!(answered,vec![A,B,A,B]);moved(&g,stack,Graveyard);
            for (k,p)in [(own,A),(other,B)]{let v=moved(&g,k,Battlefield);assert_eq!(g.obj(v).controller,p)}
        }
        "Restore Balance"=>{
            assert!(!can_cast(&g,A,id));let ex=suspend(&mut g,id);assert_eq!(tapped(&g,A),1);
            let stack=release(&mut g,ex,6);
            let count=g.player(A).hand.len();
            assert!(g.player(B).hand.len()>count);
            settle(&mut g);moved(&g,stack,Graveyard);
            assert_eq!(hands(&g),(count,count));assert_eq!(g.permanents_of(B).len(),1);
            assert!(g.permanents_of(B).iter().all(|&k|kind(&g,k,CardType::Land)));
            assert_eq!(g.player(B).graveyard.iter().filter(|&&k|kind(&g,k,CardType::Creature)).count()>=2,true);
        }
        "Rousing Refrain"=>{
            let mut s=g.clone();let ex=suspend(&mut s,id);assert_eq!(tapped(&s,A),2);
            let again=release(&mut s,ex,3);let count=s.player(B).hand.len()as u32;settle(&mut s);
            assert_eq!(s.player(A).pool.counts(),[0,0,0,count,0,0]);assert_eq!(time(&s,moved(&s,again,Exile)),3);
            invalid(&g,id,one(Player(A)));let normal=play(&mut g,id,one(Player(B)));
            settle(&mut g);assert_eq!(g.player(A).pool.counts(),[0,0,0,3,0,0]);
            let kept=moved(&g,normal,Exile);assert_eq!(time(&g,kept),3);
            let ordinary=put(&mut g,db,A,"Mountain",Battlefield);
            act(&mut g,Action::ActivateMana{source:ordinary,index:0,color:None});
            assert_eq!(g.player(A).pool.counts(),[0,0,0,4,0,0]);
            postcombat(&mut g);assert_eq!(g.player(A).pool.counts(),[0,0,0,3,0,0]);
            next(&mut g);assert_eq!(g.player(A).pool.counts(),[0;6]);
            next(&mut g);assert_eq!(time(&g,kept),2);
        }
        "Mindblaze"=>{
            play(&mut g,id,one(Player(B)));ask(&mut g,Purpose::NameCard,A);
            act(&mut g,Action::NameCard{name:"Rumbling Baloth".into()});ask(&mut g,Purpose::ChooseNumber,A);
            assert!(matches!(g.pending(),Decision::PickNumber{min:1,..}));
            for i in 1..=3{
                let mut s=g.clone();act(&mut s,Action::PickNumber{n:i});settle(&mut s);
                assert_eq!(life(&s),(20,if i==2{12}else{20}));assert_ne!(s.player(B).library,g.player(B).library);
            }
        }
        "Perch Protection"=>{
            let bear=field(&g,A,"Runeclaw Bear");let shock=g.player(B).hand[0];
            let mut s=g.clone();let normal=play(&mut s,id,Choices::default());settle(&mut s);
            moved(&s,normal,Exile);assert_eq!(s.obj(bear).zone,Battlefield);
            let t=tokens(&s,A);assert_eq!(t.len(),4);assert!(t.iter().all(|&i|sub(&s,i,"Bird")&&kw(&s,i,Keyword::Flying)&&stats(&s,i)==(2,2)));
            let gifted=play(&mut g,id,Choices{gift_to:Some(B),..cost(0)});
            settle(&mut g);moved(&g,gifted,Exile);
            assert_eq!(g.obj(bear).zone,PhasedOut);assert!(g.permanents_of(A).is_empty());
            for _ in 0..2{
                next(&mut g);assert_eq!(g.active,B);invalid(&g,shock,one(Player(A)));
            }
            next(&mut g);assert_eq!(g.active,A);assert_eq!(g.obj(bear).zone,Battlefield);assert_eq!(tokens(&g,A).len(),4);
            at(&mut g,B);cast(&mut g,shock,one(Player(A)));assert_eq!(life(&g),(18,20));
        }
        "Realms Uncharted"=>{
            let top=g.player(A).library.iter().rev().take(4).copied().collect::<Vec<_>>();
            let dup=g.player(A).library[0];
            play(&mut g,id,Choices::default());ask(&mut g,Purpose::Search,A);
            assert!(g.submit(A,cards(&[top[0],top[1],dup,top[2]])).is_err());
            act(&mut g,cards(&top));ask(&mut g,Purpose::ChooseCard,B);
            let Decision::PickCards{options,min:2,max:2,..}=g.pending()else{panic!("expected two lands")};assert_eq!(options.len(),4);
            act(&mut g,cards(&options[..2]));settle(&mut g);
            for (i,&k)in options.iter().enumerate(){moved(&g,k,if i<2{Graveyard}else{Hand});}
            assert_eq!(g.player(A).hand.len(),2);assert_eq!(g.player(A).library.len(),16);assert_eq!(g.player(A).graveyard.len(),3);
        }
        "Sazacap's Brew"=>{
            let bear=field(&g,A,"Runeclaw Bear");let discard=g.player(A).hand[1];
            let mut s=g.clone();
            cast(&mut s,id,Choices{discard:vec![discard],..Choices::targets(vec![vec![Player(B)],vec![]])});
            moved(&s,discard,Graveyard);assert_eq!(hands(&s),(0,2));assert_eq!(stats(&s,bear),(2,2));assert!(tokens(&s,B).is_empty());
            play(&mut g,id,Choices{discard:vec![discard],optional_costs:vec![0],gift_to:Some(B),..two(Player(A),Object(bear))});
            moved(&g,discard,Graveyard);assert_eq!(hands(&g),(0,0));settle(&mut g);
            let t=single(&g,B,"Fish");assert!(g.obj(t).tapped);assert_eq!(stats(&g,t),(1,1));assert_eq!(hands(&g),(2,0));
            assert_eq!(stats(&g,bear),(4,2));next(&mut g);assert_eq!(stats(&g,bear),(2,2));
        }
        "Second Sight"=>{
            for m in [vec![0],vec![1],vec![0,1]]{
                let mut s=g.clone();let mut c=mode(&m);
                if m.contains(&0){c.targets=vec![vec![Player(B)]]}
                if m.len()==2{c.optional_costs=vec![0]}
                play(&mut s,id,c);assert_eq!(tapped(&s,A),2+m.len());
                for &idx in &m{
                    let owner=if idx==0{B}else{A};
                    ask(&mut s,Purpose::Rearrange,A);
                    let Decision::Arrange{cards,..}=s.pending()else{panic!()};
                    assert_eq!(cards,g.player(owner).library.iter().rev().take(5).copied().collect::<Vec<_>>());
                    act(&mut s,Action::Arrange{piles:vec![cards.iter().rev().copied().collect()]});
                    assert_eq!(*s.player(owner).library.last().unwrap(),cards[4]);
                }
                settle(&mut s);
                for (p,i)in [(A,1),(B,0)]{assert_eq!(g.player(p).library==s.player(p).library,!m.contains(&i))}
            }
        }
        "Shahrazad"=>{
            let stack=play(&mut g,id,Choices::default());
            advance(&mut g,|s|s.turn==1);
            assert_eq!(hands(&g),(7,7));assert_eq!((g.player(A).library.len(),g.player(B).library.len()),(3,1));
            advance(&mut g,|s|quiet(s)&&s.player(A).library.len()==10);
            moved(&g,stack,Graveyard);
            assert_eq!(life(&g),(20,10));assert_eq!(g.player(B).library.len(),8);
            assert_eq!(g.permanents_of(A).len(),2);
        }
        "Sinister Waltz"=>{
            let graves=&g.player(A).graveyard;
            let ts=graves[..3].iter().map(|&i|Object(i)).collect::<Vec<_>>();
            invalid(&g,id,Choices::targets(vec![ts[..2].to_vec()]));
            let mut bottom=std::collections::BTreeSet::new();
            for seed in 0..40{
                let mut s=g.clone();s.rng=mtg_engine::rng::Rng::new(seed);
                cast(&mut s,id,Choices::targets(vec![ts.clone()]));
                let mut count=0;
                for &k in &graves[..3]{
                    let after=s.obj(k).moved_to.unwrap();
                    match s.obj(after).zone{
                        Battlefield=>{assert_eq!(s.obj(after).controller,A);count+=1}
                        Library=>{assert_eq!(s.player(A).library[0],after);bottom.insert(k);}
                        _=>panic!("wrong graveyard destination")
                    }
                }
                assert_eq!(count,2);assert_eq!(s.obj(graves[3]).zone,Graveyard);if bottom.len()==3{break}
            }
            assert_eq!(bottom.len(),3)
        }
        "Summitfest Closing Ceremony"=>{
            let tidings=g.player(A).hand[1];assert_eq!(g.intensity(id),Some(3));
            let mut s=g.clone();let other=put(&mut s,db,A,"Concentrate",Hand);
            cast(&mut s,other,Choices::default());assert_eq!(s.intensity(id),Some(3));
            cast(&mut s,id,Choices::default());assert_eq!(s.player(A).pool.counts(),[0,3,0,3,0,0]);
            cast(&mut g,tidings,Choices::default());assert_eq!(g.intensity(id),Some(4));assert_eq!(hands(&g),(5,0));
            cast(&mut g,id,Choices::default());assert_eq!(g.player(A).pool.counts(),[0,4,0,4,0,0]);assert_eq!(hands(&g),(5,0));
        }
        "This Is How It Ends"=>{
            let original=field(&g,B,"Rumbling Baloth");let other=field(&g,B,"Wind Drake");
            play(&mut g,id,one(Object(original)));ask(&mut g,Purpose::ChooseEffect,B);
            moved(&g,original,Library);
            let mut s=g.clone();act(&mut s,option(0));settle(&mut s);assert_eq!(life(&s),(20,15));assert_eq!(s.obj(other).zone,Battlefield);
            act(&mut g,option(1));settle(&mut g);moved(&g,other,Library);assert_eq!(life(&g),(20,20));
        }
        _=>panic!("untested hand spell {n}")
    }
}

