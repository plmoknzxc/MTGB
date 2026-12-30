//! Native split casts, aftermath, fuse, and both door orders of Rooms.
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
        if !matches!(g.pending(),Decision::Priority{..}) && std::env::var_os("SPLIT_TRACE").is_some(){eprintln!("Decision {:?}, action {a:?}",g.pending())}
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

fn none()->Choices{Choices::default()}
fn many(ts:&[ObjectId])->Choices{Choices::targets(vec![ts.iter().map(|&k|Object(k)).collect()])}
fn slots(ts:&[Target])->Choices{Choices::targets(ts.iter().map(|&t|vec![t]).collect())}
fn one_id(t:ObjectId)->Choices{one(Object(t))}
fn face(k:usize,c:Choices)->Choices{Choices{face:Some(k),..c}}
fn top(g:&Game,p:PlayerId)->ObjectId{*g.player(p).library.last().unwrap()}
fn yard(g:&Game,p:PlayerId,i:usize)->ObjectId{g.player(p).graveyard[i]}
fn count(g:&Game,p:PlayerId,t:CardType)->usize{g.permanents_of(p).into_iter().filter(|&k|kind(g,k,t)).count()}
fn b(g:&Game,p:PlayerId)->ObjectId{field(g,p,"Runeclaw Bear")}
fn big(g:&Game,p:PlayerId)->ObjectId{field(g,p,"Rumbling Baloth")}
fn bot(g:&Game,p:PlayerId)->ObjectId{field(g,p,"Memnite")}
fn air(g:&Game)->ObjectId{field(g,B,"Wind Drake")}
fn fresh(g:&Game,p:PlayerId)->Vec<ObjectId>{g.permanents_of(p).into_iter().filter(|&k|g.obj(k).form.face_down).collect()}
fn hand(g:&Game,p:PlayerId,n:&str)->ObjectId{g.player(p).hand.iter().copied().find(|&k|g.obj(k).card.name==n).unwrap()}
#[track_caller]
fn group(g:&Game,t:&str,n:usize,pt:(i32,i32),ks:&[Keyword]){
    let ids=tokens(g,A);assert_eq!(ids.len(),n,"{t}");
    for id in ids{assert!(sub(g,id,t));assert_eq!(stats(g,id),pt);for k in ks{assert!(kw(g,id,k.clone()))}}
}
fn choose(q:&Game,ids:&[ObjectId])->Option<Action>{
    match q.pending(){
        Decision::PickCards{options,min,max,..}=>{
            let picks:Vec<_>=ids.iter().copied().filter(|i|options.contains(i)).take(max).collect();
            if !picks.is_empty()&&picks.len()>=min{return Some(cards(&picks))}
        }
        Decision::PickTargets{options,min,max,..}=>{
            let targets:Vec<_>=ids.iter().copied().map(Object).filter(|i|options.contains(i)).take(max).collect();
            if !targets.is_empty()&&targets.len()>=min{return Some(Action::PickTargets{targets})}
        }
        _=>{}
    }
    None
}
fn moved_end(g:&Game,id:ObjectId,z:Zone)->ObjectId{
    let k=moved(g,id,z);assert_eq!(g.obj(k).card.name,g.obj(id).card.name);k
}
fn lands_tapped(g:&Game)->usize{g.permanents_of(A).iter().filter(|&&k|kind(g,k,CardType::Land)&&g.obj(k).tapped).count()}
#[track_caller]
fn start(g:&mut Game,id:ObjectId,k:usize,c:Choices)->ObjectId{
    assert_eq!(g.pending().player(),Some(A));
    let card=g.obj(id).card.clone();
    let right=card.faces[1].extra.aftermath && k==1;
    assert_eq!(g.obj(id).zone,if right{Graveyard}else{Hand});
    let cost=if k==2{card.mana_cost.clone()}else{card.faces[k].mana_cost.clone()};
    let price=cost.mana_value()+c.x*cost.x;
    let tapped_before=lands_tapped(g);
    let stack=play(g,id,face(k,c));
    assert_eq!(g.mana_value_of(stack),price);
    assert_eq!(lands_tapped(g),tapped_before+price as usize,"mana spent");
    if k<2{assert_eq!(g.obj(stack).def.name,card.faces[k].name)}
    else{assert_eq!(g.obj(stack).def.name,card.name)}
    assert_eq!(g.obj(stack).card.name,card.name);
    stack
}
#[track_caller]
fn resolve(g:&mut Game,id:ObjectId,k:usize,c:Choices,pick:impl FnMut(&Game)->Option<Action>)->ObjectId{
    let z=if (k==1&&g.obj(id).card.faces[1].extra.aftermath) || (k==0&&g.obj(id).card.name=="Bound // Determined"){Exile}
    else if g.obj(id).card.types.has_subtype("Room"){Battlefield}else{Graveyard};
    let stack=start(g,id,k,c);
    drive(g,quiet,pick);
    let dest=moved_end(g,stack,z);
    if z!=Battlefield{assert_eq!(g.obj(dest).def.name,g.obj(id).card.name)}
    dest
}
#[track_caller]
fn half(g:&mut Game,id:ObjectId,k:usize,c:Choices)->ObjectId{resolve(g,id,k,c,|_|None)}
fn can(g:&Game,id:ObjectId)->Vec<usize>{
    let mut f:Vec<_>=g.legal_actions_of_card(A,id).into_iter().filter_map(|a|if let Action::Cast{choices,..}=a{choices.face}else{None}).collect();
    f.sort();f.dedup();f
}
fn forced_blocks(g:&mut Game,creature:ObjectId){
    attack(g,&[creature],B);advance(g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
    let Action::DeclareBlockers{blocks}=fallback(g) else{panic!()};
    assert_eq!(blocks.len(),4);assert!(blocks.iter().all(|&(_,a)|a==creature));
    assert!(g.submit(B,Action::DeclareBlockers{blocks:vec![]}).is_err());
    act(g,Action::DeclareBlockers{blocks});
}
pub(crate) fn check(g:Game,row:&Value,db:&mut CardDb){
    let n=row["name"].as_str().unwrap();
    let id=g.player(A).hand[0];let card=&g.obj(id).card;
    assert_eq!(card.name,n);assert_eq!(card.faces.len(),2);
    assert_eq!(card.faces[0].name.clone()+" // "+&card.faces[1].name,n);
    assert_eq!(g.mana_value_of(id),card.faces.iter().map(|x|x.mana_cost.mana_value()).sum::<u32>());
    let legal=can(&g,id);
    if std::env::var_os("SPLIT_TRACE").is_some(){eprintln!("hand faces {legal:?}")}
    if card.types.has_subtype("Room"){
        assert_eq!(legal,[0,1]);rooms(g,id,n,db)
    }else if card.faces[1].extra.aftermath{
        assert!(legal.iter().all(|&k|k==0));aftermath(g,id,n,db)
    }else if card.faces.iter().any(|x|x.extra.fuse){
        assert_eq!(legal,[0,1,2]);fuse(g,id,n,db)
    }else{
        assert!(legal.iter().all(|&k|k<2));regular(g,id,n,db)
    }
}
fn fuse(g:Game,id:ObjectId,n:&str,db:&mut CardDb){
    use Keyword::*;
    let a=b(&g,A);let z=b(&g,B);let enemy=big(&g,B);let ally=big(&g,A);
    let h=yard(&g,A,0);
    for k in 0..=2{
        let mut q=g.clone();
        let left=k!=1;let right=k!=0;
        match n{
            "Alive // Well"=>{
                half(&mut q,id,k,none());
                group(&q,"Centaur",left as usize,(3,3),&[]);
                assert_eq!(life(&q),(30+if right{6+2*left as i32}else{0},31));
            }
            "Armed // Dangerous"=>{
                half(&mut q,id,k,if k==2{two(Object(a),Object(a))}else{one_id(a)});
                assert_eq!(stats(&q,a),if left{(3,3)}else{(2,2)});assert_eq!(kw(&q,a,DoubleStrike),left);
                if right{forced_blocks(&mut q,a)}
            }
            "Beck // Call"=>{
                half(&mut q,id,k,none());
                group(&q,"Bird",if right{4}else{0},(1,1),&[Flying]);
                if !right{
                    let extra=put(&mut q,db,A,"Memnite",Hand);
                    cast(&mut q,extra,none());
                }
                assert_eq!(hands(&q).0,[1,0,4][k]);
            }
            "Breaking // Entering"=>{
                let corpse=yard(&g,B,0);
                resolve(&mut q,id,k,if left{one(Player(B))}else{none()},|s|choose(s,&[corpse]));
                assert_eq!(q.player(B).library.len(),24-8*left as usize);
                assert_eq!(q.player(B).graveyard.len(),2+8*left as usize-right as usize);
                if right{
                    let j=moved(&q,corpse,Battlefield);assert_eq!(q.obj(j).controller,A);assert!(kw(&q,j,Haste));
                    next(&mut q);assert!(!kw(&q,j,Haste));
                }
            }
            "Catch // Release"=>{
                tap_as_cost_setup(&mut q,db,z);
                let sacrifices=resolve_release(&mut q,id,k,if left{one_id(z)}else{none()},z,a,enemy);
                if right{assert_eq!(sacrifices,6);assert_eq!(count(&q,A,CardType::Land),14);assert_eq!(count(&q,B,CardType::Land),1);}
                if left{
                    assert_eq!(q.obj(z).controller,A);assert!(!q.obj(z).tapped&&kw(&q,z,Haste));
                    next(&mut q);assert_eq!(q.obj(z).controller,B);assert!(!kw(&q,z,Haste));
                }
            }
            "Double Jump // Flying Kick"=>{
                let c=match k{0=>one_id(a),1=>two(Object(a),Object(enemy)),_=>slots(&[Object(a),Object(a),Object(enemy)])};
                half(&mut q,id,k,c);
                assert_eq!(kw(&q,a,Flying),left);assert_eq!(stats(&q,a),if left{(5,5)}else{(2,2)});
                if k==2{moved(&q,enemy,Graveyard);}else{assert_eq!(q.obj(enemy).damage,2*right as i32);}
                next(&mut q);assert_eq!(stats(&q,a),(2,2));assert_eq!(kw(&q,a,Flying),left);
            }
            "Down // Dirty"=>{
                let c=match k{0=>one(Player(B)),1=>one_id(h),_=>two(Player(B),Object(h))};
                half(&mut q,id,k,c);
                assert_eq!(hands(&q),(right as usize,3-2*left as usize));
                if right{moved(&q,h,Hand);}
            }
            "Far // Away"=>{
                let c=match k{0=>one_id(z),1=>one(Player(B)),_=>two(Object(z),Player(B))};
                resolve(&mut q,id,k,c,|s|choose(s,&[enemy]));
                if left{moved(&q,z,Hand);}if right{moved(&q,enemy,Graveyard);}
                assert_eq!(count(&q,B,CardType::Creature),4-left as usize-right as usize);
            }
            "Flesh // Blood"=>{
                let mut ts=vec![];if left{ts.extend([Object(h),Object(a)])}if right{ts.extend([Object(a),Player(B)])}
                half(&mut q,id,k,slots(&ts));assert_eq!(plus(&q,a),2*left as i32);
                if left{moved(&q,h,Exile);}
                assert_eq!(life(&q),(30,[31,29,27][k]));
            }
            "Gallifrey Falls // No More"=>{
                half(&mut q,id,k,if right{many(&[a,ally])}else{none()});
                if left{moved(&q,z,Exile);moved(&q,enemy,Exile);}
                if right{
                    assert!(q.is_phased_out(a)&&q.is_phased_out(ally));
                    next(&mut q);next(&mut q);assert!(!q.is_phased_out(a));
                }else{moved(&q,a,Exile);}
            }
            "Give // Take"=>{
                if k==1{
                    let again=put(&mut q,db,A,n,Hand);
                    half(&mut q,again,0,one_id(a));assert_eq!(plus(&q,a),3);
                }
                half(&mut q,id,k,if k==2{two(Object(a),Object(a))}else{one_id(a)});
                assert_eq!(plus(&q,a),if right{0}else{3});assert_eq!(hands(&q).0,3*right as usize);
            }
            "Profit // Loss"=>{
                half(&mut q,id,k,none());
                let (u,v)=(2+left as i32,2-right as i32);
                assert_eq!(stats(&q,a),(u,u));assert_eq!(stats(&q,z),(v,v));
                if right{moved(&q,bot(&g,B),Graveyard);}
                next(&mut q);assert_eq!(stats(&q,a),(2,2));assert_eq!(stats(&q,z),(2,2));
            }
            "Protect // Serve"=>{
                let c=match k{0=>one_id(a),1=>one_id(z),_=>two(Object(a),Object(z))};
                half(&mut q,id,k,c);
                assert_eq!(stats(&q,a),if left{(4,6)}else{(2,2)});assert_eq!(stats(&q,z),if right{(-4,2)}else{(2,2)});
            }
            "Ready // Willing"=>{
                tap_as_cost_setup(&mut q,db,a);half(&mut q,id,k,none());
                assert_eq!(kw(&q,a,Indestructible),left);assert_eq!(q.obj(a).tapped,!left);
                assert_eq!(kw(&q,a,Lifelink),right);assert_eq!(kw(&q,ally,Deathtouch),right);
                assert!(!kw(&q,z,Lifelink));next(&mut q);assert!(!kw(&q,a,Lifelink)&&!kw(&q,ally,Indestructible));
            }
            "Toil // Trouble"=>{
                half(&mut q,id,k,if k==2{two(Player(B),Player(B))}else{one(Player(B))});
                assert_eq!(hands(&q).1,if left{5}else{3});assert_eq!(life(&q),(30,[29,28,24][k]));
            }
            "Turn // Burn"=>{
                let t=air(&g);
                half(&mut q,id,k,if k==2{two(Object(t),Object(t))}else{one_id(t)});
                if right{moved(&q,t,Graveyard);}else{
                    assert!(!kw(&q,t,Flying));assert!(sub(&q,t,"Weird"));assert_eq!(stats(&q,t),(0,1));
                    next(&mut q);assert!(kw(&q,t,Flying));assert_eq!(stats(&q,t),(2,2));
                }
            }
            "Wear // Tear"=>{
                let ench=field(&q,B,"Glorious Anthem");let art=bot(&q,B);
                let c=match k{0=>one_id(art),1=>one_id(ench),_=>two(Object(art),Object(ench))};
                half(&mut q,id,k,c);
                if left{moved(&q,art,Graveyard);}if right{moved(&q,ench,Graveyard);}
            }
            _=>panic!("missing fuse {n}")
        }
    }
}
fn resolve_release(g:&mut Game,id:ObjectId,k:usize,c:Choices,stolen:ObjectId,a:ObjectId,enemy:ObjectId)->usize{
    let stack=start(g,id,k,c);
    let own=bot(g,A);let opp=bot(g,B);
    let l=field(g,A,"Forest");let r=field(g,B,"Mountain");
    let ev=drive(g,quiet,|s|{
        if let Decision::PickCards{min,max,..}=s.pending(){assert_eq!((min,max),(3,3));}
        choose(s,&[a,enemy,own,opp,l,r])
    });
    moved(g,stack,Graveyard);
    ev.iter().filter(|e|matches!(e,Event::Sacrificed{..})).count()
}

fn tap_as_cost_setup(g:&mut Game,db:&mut CardDb,i:ObjectId){
    let spell=put(g,db,A,"Twiddle",Hand);cast(g,spell,one_id(i));assert!(g.obj(i).tapped)
}

fn incoming(g:&mut Game)->ObjectId{
    at(g,B);let j=g.player(B).hand[0];assert_eq!(g.obj(j).card.name,"Shock");
    let bolt=play(g,j,one(Player(A)));at(g,A);bolt
}
fn target_change(q:&Game,t:Target)->Option<Action>{
    match q.pending(){
        Decision::PickTargets{purpose:Purpose::NewTargets,options,..}=>{
            assert!(options.contains(&t));Some(Action::PickTargets{targets:vec![t]})
        }
        _=>None
    }
}
fn aftermath(mut g:Game,id:ObjectId,n:&str,db:&mut CardDb){
    use Keyword::*;
    let a=b(&g,A);let z=b(&g,B);let enemy=big(&g,B);let ally=big(&g,A);
    let h=yard(&g,A,0);let j=yard(&g,A,1);let flyer=air(&g);
    // Keep the physical card across hand, stack, graveyard and exile.
    let grave=match n{
        "Appeal // Authority"=>{
            let t=half(&mut g,id,0,one_id(a));
            assert!(kw(&g,a,Trample));assert_eq!(stats(&g,a),(5,5));t
        }
        "Claim // Fame"=>{
            invalid(&g,id,face(0,one_id(j)));let t=half(&mut g,id,0,one_id(h));
            moved(&g,h,Battlefield);t
        }
        "Commit // Memory"=>{
            let before=top(&g,B);
            let t=half(&mut g,id,0,one_id(z));
            let lib=&g.player(B).library;assert_eq!(lib[lib.len()-2],moved(&g,z,Library));assert_eq!(top(&g,B),before);t
        }
        "Consign // Oblivion"=>{
            let t=half(&mut g,id,0,one_id(z));
            moved(&g,z,Hand);assert_eq!(hands(&g).1,4);t
        }
        "Cut // Ribbons"=>{
            let t=half(&mut g,id,0,one_id(enemy));moved(&g,enemy,Graveyard);t
        }
        "Destined // Lead"=>{
            let t=half(&mut g,id,0,one_id(a));assert_eq!(stats(&g,a),(3,2));assert!(kw(&g,a,Indestructible));t
        }
        "Driven // Despair"=>{
            let t=half(&mut g,id,0,none());
            assert!(kw(&g,a,Trample));assert!(!kw(&g,z,Trample));t
        }
        "Dusk // Dawn"=>{
            let t=half(&mut g,id,0,none());moved(&g,ally,Graveyard);moved(&g,enemy,Graveyard);
            assert_eq!(g.obj(a).zone,Battlefield);t
        }
        "Failure // Comply"=>{
            let bolt=incoming(&mut g);let t=half(&mut g,id,0,one_id(bolt));
            moved(&g,bolt,Hand);assert_eq!(life(&g),(30,31));t
        }
        "Farm // Market"=>{
            invalid(&g,id,face(0,one_id(a)));attack(&mut g,&[a],B);
            let t=half(&mut g,id,0,one_id(a));moved(&g,a,Graveyard);postcombat(&mut g);t
        }
        "Grind // Dust"=>{
            let t=half(&mut g,id,0,many(&[z,enemy]));assert_eq!(counters(&g,z,CounterKind::M1M1),1);
            assert_eq!(stats(&g,enemy),(3,3));assert_eq!(stats(&g,z),(1,1));t
        }
        "Heaven // Earth"=>{
            let t=half(&mut g,id,0,x(2));moved(&g,flyer,Graveyard);assert_eq!(g.obj(a).damage,0);t
        }
        "Indulge // Excess"=>{
            let t=half(&mut g,id,0,none());attack(&mut g,&[a,ally],B);settle(&mut g);
            group(&g,"Citizen",2,(1,1),&[]);assert!(tokens(&g,A).iter().all(|&i|g.obj(i).tapped));
            postcombat(&mut g);assert_eq!(life(&g),(30,23));t
        }
        "Insult // Injury"=>{
            let prevent=put(&mut g,db,A,"Healing Salve",Hand);
            let t=half(&mut g,id,0,none());
            cast(&mut g,prevent,Choices{modes:vec![1],..one(Object(enemy))});t
        }
        "Leave // Chance"=>{
            let t=half(&mut g,id,0,many(&[a,ally]));moved(&g,a,Hand);moved(&g,ally,Hand);assert_eq!(hands(&g).0,2);t
        }
        "Mouth // Feed"=>{
            let t=half(&mut g,id,0,none());group(&g,"Hippo",1,(3,3),&[]);t
        }
        "Never // Return"=>{
            let t=half(&mut g,id,0,one_id(enemy));moved(&g,enemy,Graveyard);t
        }
        "Onward // Victory"=>{
            let t=half(&mut g,id,0,one_id(a));assert_eq!(stats(&g,a),(4,2));t
        }
        "Prepare // Fight"=>{
            tap_as_cost_setup(&mut g,db,a);
            let t=half(&mut g,id,0,one_id(a));assert_eq!(stats(&g,a),(4,4));assert!(kw(&g,a,Lifelink)&&!g.obj(a).tapped);t
        }
        "Rags // Riches"=>{
            let t=half(&mut g,id,0,none());moved(&g,a,Graveyard);moved(&g,z,Graveyard);
            assert_eq!(stats(&g,ally),(2,2));assert_eq!(stats(&g,enemy),(2,2));t
        }
        "Reason // Believe"=>{
            let stack=start(&mut g,id,0,none());ask(&mut g,Purpose::Scry,A);
            let Decision::Arrange{cards,..}=g.pending()else{panic!()};assert_eq!(cards.len(),3);
            act(&mut g,Action::Arrange{piles:vec![vec![cards[0]],vec![cards[1],cards[2]]]});settle(&mut g);
            assert_eq!(top(&g,A),cards[0]);assert!(g.player(A).library[..2].contains(&cards[2])&&g.player(A).library[..2].contains(&cards[1]));moved(&g,stack,Graveyard)
        }
        "Reduce // Rubble"=>{
            let bolt=incoming(&mut g);let t=half(&mut g,id,0,one_id(bolt));
            moved(&g,bolt,Graveyard);assert_eq!(life(&g),(30,31));t
        }
        "Refuse // Cooperate"=>{
            let bolt=incoming(&mut g);let stack=start(&mut g,id,0,one_id(bolt));
            advance(&mut g,|s|s.stack.len()==1&&s.pending().player()==Some(A));assert_eq!(life(&g),(30,30));
            moved(&g,stack,Graveyard)
        }
        "Road // Ruin"|"Spring // Mind"=>{
            let land=g.player(A).library.iter().copied().find(|&c|g.obj(c).def.name=="Forest").unwrap();
            let t=resolve(&mut g,id,0,none(),|q|choose(q,&[land]));
            let new_land=moved(&g,land,Battlefield);assert!(g.obj(new_land).tapped);assert_eq!(count(&g,A,CardType::Land),16);t
        }
        "Start // Finish"=>{
            let t=half(&mut g,id,0,none());group(&g,"Warrior",2,(1,1),&[Vigilance]);t
        }
        "Struggle // Survive"=>{
            let stack=start(&mut g,id,0,one_id(enemy));let ev=settle(&mut g);
            assert!(ev.iter().any(|e|matches!(e,Event::Damage{target:Object(i),amount:15,..}if *i==enemy)));
            moved(&g,enemy,Graveyard);moved(&g,stack,Graveyard)
        }
        _=>panic!("missing aftermath {n}")
    };
    assert_eq!(can(&g,grave),[1],"graveyard cast for {n}");
    match n{
        "Appeal // Authority"=>{
            invalid(&g,grave,face(1,many(&[a,z])));half(&mut g,grave,1,many(&[z,enemy]));
            assert!(g.obj(z).tapped&&g.obj(enemy).tapped&&!g.obj(flyer).tapped);
            assert!(kw(&g,ally,Vigilance)&&!kw(&g,z,Vigilance));next(&mut g);assert!(!kw(&g,a,Trample)&&!kw(&g,ally,Vigilance));
        }
        "Claim // Fame"=>{
            let j=moved(&g,h,Battlefield);half(&mut g,grave,1,one_id(j));assert!(kw(&g,j,Haste));assert_eq!(stats(&g,j),(4,2));
            next(&mut g);assert!(!kw(&g,j,Haste));assert_eq!(stats(&g,j),(2,2));
        }
        "Commit // Memory"=>{
            half(&mut g,grave,1,none());assert_eq!(hands(&g),(7,7));
            for p in [A,B]{assert!(g.player(p).graveyard.is_empty())}
            let new=g.obj(h).moved_to.unwrap();assert_eq!(g.obj(new).card.name,g.obj(h).card.name);
            assert!(g.player(A).library.contains(&new)||g.player(A).hand.contains(&g.obj(new).moved_to.unwrap()));
            assert_eq!((g.player(A).library.len(),g.player(B).library.len()),(20,23));
        }
        "Consign // Oblivion"=>{
            half(&mut g,grave,1,one(Player(B)));assert_eq!(hands(&g).1,2);assert_eq!(g.player(B).graveyard.len(),4)
        }
        "Cut // Ribbons"=>{
            let mut zero=g.clone();half(&mut zero,grave,1,x(0));assert_eq!(life(&zero),(30,31));
            half(&mut g,grave,1,x(4));assert_eq!(life(&g),(30,27))
        }
        "Destined // Lead"=>{half(&mut g,grave,1,one_id(a));forced_blocks(&mut g,a)}
        "Driven // Despair"=>{
            half(&mut g,grave,1,none());assert!(kw(&g,a,Menace));assert!(!kw(&g,z,Menace));
            attack(&mut g,&[a,ally],B);postcombat(&mut g);assert_eq!(life(&g),(30,25));assert_eq!(hands(&g),(2,1))
        }
        "Dusk // Dawn"=>{
            half(&mut g,grave,1,none());moved(&g,h,Hand);assert_eq!(g.obj(j).zone,Graveyard);assert_eq!(hands(&g).0,1)
        }
        "Failure // Comply"=>{
            let bolt=hand(&g,B,"Shock");put(&mut g,db,B,"Mountain",Battlefield);
            resolve(&mut g,grave,1,none(),|q|if matches!(q.pending(),Decision::NameCard{..}){Some(Action::NameCard{name:"Shock".into()})}else{None});
            at(&mut g,B);invalid(&g,bolt,one(Player(A)));next(&mut g);assert!(!can_cast(&g,B,bolt));
            next(&mut g);at(&mut g,B);cast(&mut g,bolt,one(Player(A)));assert_eq!(life(&g),(28,31))
        }
        "Farm // Market"=>{
            let seen=top(&g,A);half(&mut g,grave,1,none());
            assert_eq!(hands(&g).0,0);assert_eq!(g.player(A).library.len(),22);
            let x=g.obj(seen).moved_to.unwrap();let y=moved(&g,x,Graveyard);assert_eq!(g.obj(y).card.name,g.obj(seen).card.name);
        }
        "Grind // Dust"=>{
            invalid(&g,grave,face(1,many(&[a])));half(&mut g,grave,1,many(&[z,enemy]));
            moved(&g,z,Exile);moved(&g,enemy,Exile);
        }
        "Heaven // Earth"=>{
            half(&mut g,grave,1,x(3));moved(&g,z,Graveyard);moved(&g,a,Graveyard);assert_eq!(g.obj(ally).damage,3)
        }
        "Indulge // Excess"=>{
            half(&mut g,grave,1,none());let t=tokens(&g,A);assert_eq!(t.iter().filter(|&&i|sub(&g,i,"Treasure")).count(),4)
        }
        "Insult // Injury"=>{
            half(&mut g,grave,1,two(Object(enemy),Player(B)));moved(&g,enemy,Graveyard);assert_eq!(life(&g),(30,27))
        }
        "Leave // Chance"=>{
            let to_discard=g.player(A).hand.clone();let next=top(&g,A);
            resolve(&mut g,grave,1,none(),|s|choose(s,&to_discard));
            for i in to_discard{moved(&g,i,Graveyard);}moved(&g,next,Hand);assert_eq!(hands(&g).0,2)
        }
        "Mouth // Feed"=>{
            half(&mut g,grave,1,none());assert_eq!(hands(&g).0,2)
        }
        "Never // Return"=>{
            let dead=moved(&g,enemy,Graveyard);half(&mut g,grave,1,one_id(dead));moved(&g,dead,Exile);group(&g,"Zombie",1,(2,2),&[])
        }
        "Onward // Victory"=>{
            half(&mut g,grave,1,one_id(a));assert!(kw(&g,a,DoubleStrike));attack(&mut g,&[a],B);postcombat(&mut g);assert_eq!(life(&g),(30,23))
        }
        "Prepare // Fight"=>{
            half(&mut g,grave,1,two(Object(a),Object(z)));moved(&g,z,Graveyard);assert_eq!(g.obj(a).damage,2);assert_eq!(life(&g),(34,31))
        }
        "Rags // Riches"=>{
            half(&mut g,grave,1,none());assert_eq!(g.obj(enemy).controller,A);next(&mut g);assert_eq!(g.obj(enemy).controller,A)
        }
        "Reason // Believe"=>{
            let i=top(&g,A);let mut decline=g.clone();
            resolve(&mut decline,grave,1,none(),|s|match s.pending(){Decision::PickOptions{..}=>Some(Action::yes(false)),_=>None});moved(&decline,i,Hand);
            resolve(&mut g,grave,1,none(),|s|choose(s,&[i]));moved(&g,i,Battlefield);
        }
        "Reduce // Rubble"=>{
            let m=field(&g,B,"Mountain");assert!(g.obj(m).tapped);half(&mut g,grave,1,many(&[m]));
            next(&mut g);assert!(g.obj(m).tapped);next(&mut g);next(&mut g);assert!(!g.obj(m).tapped);
        }
        "Refuse // Cooperate"=>{
            let bolt=g.stack[0].card.unwrap();resolve(&mut g,grave,1,one_id(bolt),|q|target_change(q,Player(B)));
            assert_eq!(life(&g),(28,28))
        }
        "Road // Ruin"=>{
            let stack=start(&mut g,grave,1,one_id(enemy));let ev=settle(&mut g);
            assert!(ev.iter().any(|e|matches!(e,Event::Damage{target:Object(i),amount:16,..}if *i==enemy)));
            moved(&g,enemy,Graveyard);moved(&g,stack,Exile);
        }
        "Spring // Mind"=>{half(&mut g,grave,1,none());assert_eq!(hands(&g).0,2)}
        "Start // Finish"=>{
            let token=tokens(&g,A)[0];invalid(&g,grave,face(1,one_id(enemy)));
            let stack=start(&mut g,grave,1,Choices{sacrifice:vec![token],..one_id(enemy)});
            assert!(!g.permanents_of(A).contains(&token));assert_eq!(g.obj(enemy).zone,Battlefield);
            settle(&mut g);moved(&g,enemy,Graveyard);moved(&g,stack,Exile);assert_eq!(tokens(&g,A).len(),1);
        }
        "Struggle // Survive"=>{
            half(&mut g,grave,1,none());for p in [A,B]{assert!(g.player(p).graveyard.is_empty());assert_eq!(g.player(p).library.len(),27)}
            moved(&g,h,Library);
        }
        _=>panic!("missing right half {n}")
    }
}


fn pick_from_library(g:&Game,p:PlayerId,name:&str)->ObjectId{
    g.player(p).library.iter().copied().find(|&i|g.obj(i).def.name==name).unwrap()
}
fn mill_arrange(q:&Game,len:usize)->Option<Action>{
    if let Decision::Arrange{purpose:Purpose::Surveil,cards,..}=q.pending(){
        assert_eq!(cards.len(),len);return Some(Action::Arrange{piles:vec![vec![],cards]})
    }
    None
}
fn divided(g:&mut Game,id:ObjectId,k:usize){
    let t=b(g,B);let mut single=g.clone();
    half(&mut single,id,k,one(Player(B)));assert_eq!(life(&single),(30,29));
    half(g,id,k,Choices::targets(vec![vec![Object(t),Player(B)]]));assert_eq!(life(g),(30,30));assert_eq!(g.obj(t).damage,1)
}
fn forbid_block(g:&mut Game,attacker:ObjectId,blocker:ObjectId){
    attack(g,&[attacker],B);advance(g,|s|matches!(s.pending(),Decision::DeclareBlockers{..})||s.step==Step::Main2);
    if g.step!=Step::Main2{
        assert!(g.submit(B,Action::DeclareBlockers{blocks:vec![(blocker,attacker)]}).is_err());
        act(g,Action::DeclareBlockers{blocks:vec![]});postcombat(g)
    }
    assert_eq!(g.player(B).life,29)
}
fn regular(g:Game,id:ObjectId,n:&str,db:&mut CardDb){
    use Keyword::*;
    let a=b(&g,A);let z=b(&g,B);let enemy=big(&g,B);let ally=big(&g,A);let flying=air(&g);
    let own=bot(&g,A);let opp=bot(&g,B);
    let h=yard(&g,A,0);let j=yard(&g,A,1);let ex=yard(&g,B,0);
    let l=field(&g,A,"Forest");let r=field(&g,B,"Island");
    let mut left=g.clone();let mut right=g.clone();
    match n{
        "Assault // Battery"=>{
            half(&mut left,id,0,one(Player(B)));assert_eq!(life(&left),(30,29));
            half(&mut right,id,1,none());group(&right,"Elephant",1,(3,3),&[])
        }
        "Assure // Assemble"=>{
            half(&mut left,id,0,one_id(a));assert_eq!(plus(&left,a),1);assert!(kw(&left,a,Indestructible));next(&mut left);assert!(!kw(&left,a,Indestructible));assert_eq!(stats(&left,a),(3,3));
            half(&mut right,id,1,none());group(&right,"Knight",3,(2,2),&[Vigilance]);assert!(tokens(&right,A).iter().all(|&i|sub(&right,i,"Elf")))
        }
        "Bedeck // Bedazzle"=>{
            half(&mut left,id,0,one_id(ally));assert_eq!(stats(&left,ally),(7,1));
            let nonbasic=field(&right,B,"Evolving Wilds");
            invalid(&right,id,face(1,two(Object(r),Player(B))));
            half(&mut right,id,1,two(Object(nonbasic),Player(B)));moved(&right,nonbasic,Graveyard);assert_eq!(life(&right),(30,29))
        }
        "Bind // Liberate"|"Repudiate // Replicate"=>{
            let src=field(&left,B,"Prodigal Sorcerer");at(&mut left,B);
            act(&mut left,Action::Activate{source:src,index:0,choices:one(Player(A))});at(&mut left,A);
            let ability=left.stack_item_object(0).unwrap();assert!(left.obj(src).tapped);invalid(&left,id,face(0,one_id(src)));
            half(&mut left,id,0,one_id(ability));assert_eq!(life(&left),(30,31));
            if n.starts_with("Bind"){
                assert_eq!(hands(&left).0,1);
                half(&mut right,id,1,one_id(a));let wait=moved(&right,a,Exile);next(&mut right);moved(&right,wait,Battlefield);
            }else{
                invalid(&right,id,face(1,one_id(z)));half(&mut right,id,1,one_id(a));group(&right,"Bear",1,(2,2),&[]);
            }
        }
        "Boom // Bust"=>{
            invalid(&left,id,face(0,two(Object(r),Object(l))));
            half(&mut left,id,0,two(Object(l),Object(r)));moved(&left,l,Graveyard);moved(&left,r,Graveyard);
            assert_eq!(count(&left,A,CardType::Land),14);
            half(&mut right,id,1,none());for p in [A,B]{assert_eq!(count(&right,p,CardType::Land),0)}assert_eq!(stats(&right,z),(2,2))
        }
        "Bound // Determined"=>{
            let colored=put(&mut left,db,A,"Watchwolf",Battlefield);
            resolve(&mut left,id,0,none(),|s|choose(s,&[colored,h,j]));
            moved(&left,colored,Graveyard);moved(&left,h,Hand);moved(&left,j,Hand);assert_eq!(hands(&left).0,2);
            half(&mut right,id,1,none());assert_eq!(hands(&right).0,1);
            let spell=put(&mut right,db,A,"Shock",Hand);let counter=put(&mut right,db,B,"Counterspell",Hand);put(&mut right,db,B,"Island",Battlefield);
            let bolt=play(&mut right,spell,one(Player(B)));at(&mut right,B);
            let ev=cast(&mut right,counter,one_id(bolt));assert!(ev.iter().any(|e|matches!(e,Event::CounterFailed{card}if *card==bolt)));assert_eq!(life(&right),(30,29))
        }
        "Carnival // Carnage"=>{
            half(&mut left,id,0,one_id(z));assert_eq!(left.obj(z).damage,1);assert_eq!(life(&left),(30,30));
            half(&mut right,id,1,one(Player(B)));assert_eq!(life(&right),(30,28));assert_eq!(hands(&right).1,1)
        }
        "Cease // Desist"=>{
            let c=|x|Choices::targets(vec![vec![Object(h),Object(x)],vec![Player(A)]]);
            invalid(&left,id,face(0,c(ex)));
            half(&mut left,id,0,c(j));moved(&left,h,Exile);moved(&left,j,Exile);assert_eq!(life(&left),(32,31));assert_eq!(hands(&left).0,1);
            let ench=field(&right,B,"Glorious Anthem");
            half(&mut right,id,1,none());for i in [own,opp,ench]{moved(&right,i,Graveyard);}assert_eq!(stats(&right,z),(2,2))
        }
        "Collision // Colossus"=>{
            invalid(&left,id,face(0,one_id(z)));half(&mut left,id,0,one_id(flying));moved(&left,flying,Graveyard);
            half(&mut right,id,1,one_id(a));assert_eq!(stats(&right,a),(6,4));assert!(kw(&right,a,Trample))
        }
        "Connive // Concoct"=>{
            invalid(&left,id,face(0,one_id(enemy)));half(&mut left,id,0,one_id(z));assert_eq!(left.obj(z).controller,A);
            resolve(&mut right,id,1,none(),|q|mill_arrange(q,3).or_else(||choose(q,&[j])));
            assert_eq!(right.player(A).library.len(),21);moved(&right,j,Battlefield);assert_eq!(right.player(A).graveyard.len(),6)
        }
        "Consecrate // Consume"=>{
            half(&mut left,id,0,one_id(ex));moved(&left,ex,Exile);assert_eq!(hands(&left).0,1);
            half(&mut right,id,1,one(Player(B)));moved(&right,enemy,Graveyard);assert_eq!(life(&right),(34,31))
        }
        "Coward // Killer"=>{
            let c=put(&mut left,db,A,"Ancestral Vision",Hand);
            let sus=left.legal_actions_of_card(A,c).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
            act(&mut left,sus);settle(&mut left);let waiting=moved(&left,c,Exile);let time=CounterKind::Named("TIME".into());assert_eq!(counters(&left,waiting,time.clone()),4);
            resolve(&mut left,id,0,one_id(z),|q|choose(q,&[waiting]));assert_eq!(counters(&left,waiting,time),5);
            assert!(sub(&left,z,"Coward")&&sub(&left,z,"Bear"));forbid_block(&mut left,a,z);
            half(&mut right,id,1,one_id(z));moved(&right,z,Graveyard);moved(&right,a,Graveyard);assert_eq!(right.obj(enemy).damage,0)
        }
        "Crime // Punishment"=>{
            invalid(&left,id,face(0,one_id(h)));half(&mut left,id,0,one_id(ex));let stolen=moved(&left,ex,Battlefield);assert_eq!(left.obj(stolen).controller,A);assert_eq!(left.obj(stolen).owner,B);
            half(&mut right,id,1,x(2));moved(&right,a,Graveyard);moved(&right,z,Graveyard);assert_eq!(stats(&right,enemy),(4,4))
        }
        "Dead // Gone"=>{
            half(&mut left,id,0,one_id(z));moved(&left,z,Graveyard);
            invalid(&right,id,face(1,one_id(a)));half(&mut right,id,1,one_id(z));moved(&right,z,Hand);
        }
        "Depose // Deploy"=>{
            half(&mut left,id,0,one_id(z));assert!(left.obj(z).tapped);assert_eq!(hands(&left).0,1);
            half(&mut right,id,1,none());group(&right,"Thopter",2,(1,1),&[Flying]);assert_eq!(life(&right),(35,31))
        }
        "Discovery // Dispersal"=>{
            let third=left.player(A).library[21];
            resolve(&mut left,id,0,none(),|q|mill_arrange(q,2));moved(&left,third,Hand);assert_eq!(left.player(A).graveyard.len(),6);
            let discard=g.player(B).hand[0];
            resolve(&mut right,id,1,none(),|q|choose(q,&[enemy,discard]));moved(&right,enemy,Hand);moved(&right,discard,Graveyard);assert_eq!(hands(&right).1,3)
        }
        "Expansion // Explosion"=>{
            let bolt=incoming(&mut left);resolve(&mut left,id,0,one_id(bolt),|q|target_change(q,Player(B)));assert_eq!(life(&left),(28,29));
            half(&mut right,id,1,Choices{x:3,..two(Player(B),Player(A))});assert_eq!(life(&right),(30,28));assert_eq!(hands(&right).0,3)
        }
        "Fast // Furious"=>{
            let removed=left.player(A).hand[1];let first=top(&left,A);
            resolve(&mut left,id,0,none(),|q|choose(q,&[removed]));moved(&left,removed,Graveyard);moved(&left,first,Hand);assert_eq!(hands(&left).0,3);
            half(&mut right,id,1,none());moved(&right,z,Graveyard);moved(&right,a,Graveyard);assert_eq!(right.obj(enemy).damage,3);assert_eq!(right.obj(flying).damage,0)
        }
        "Find // Finality"=>{
            half(&mut left,id,0,many(&[h,j]));moved(&left,h,Hand);moved(&left,j,Hand);
            resolve(&mut right,id,1,none(),|q|choose(q,&[ally]));
            assert_eq!(plus(&right,ally),2);assert_eq!(stats(&right,ally),(2,2));moved(&right,enemy,Graveyard);moved(&right,a,Graveyard);
            next(&mut right);assert_eq!(stats(&right,ally),(6,6))
        }
        "Fire // Ice"=>{
            divided(&mut left,id,0);half(&mut right,id,1,one_id(r));assert!(right.obj(r).tapped);assert_eq!(hands(&right).0,1)
        }
        "Flotsam // Jetsam"=>{
            half(&mut left,id,0,none());assert_eq!(left.player(A).graveyard.len(),7);single(&left,A,"Clue");
            let before=top(&g,B);
            let mut picked=None;
            resolve(&mut right,id,1,none(),|q|{
                if let Some(w)=q.cast_window(){
                    picked=Some(w.card);return q.legal_actions_of_card(A,w.card).into_iter().find(|a|matches!(a,Action::Cast{..}))
                }
                if let Decision::PickCards{options,..}=q.pending(){
                    if let Some(&bolt)=options.iter().find(|&&i|q.obj(i).def.name=="Shock"){picked=Some(bolt);return Some(cards(&[bolt]))}
                }
                if let Decision::PickTargets{purpose:Purpose::CastTargets,..}=q.pending(){return Some(Action::PickTargets{targets:vec![Player(B)]})}
                None
            });
            assert_eq!(right.player(B).library.len(),21);moved(&right,before,Graveyard);
            let played=picked.expect("cast from opponent graveyard");assert_eq!(right.obj(played).card.name,"Shock");
            let on_stack=right.obj(played).moved_to.unwrap();moved(&right,on_stack,Exile);assert_eq!(life(&right),(30,29));assert_eq!(lands_tapped(&right),6)
        }
        _=>regular_more(g,id,n,db)
    }
}


fn regular_more(g:Game,id:ObjectId,n:&str,db:&mut CardDb){
    use Keyword::*;
    let a=b(&g,A);let z=b(&g,B);let enemy=big(&g,B);let ally=big(&g,A);let flying=air(&g);
    let own=bot(&g,A);let opp=bot(&g,B);let h=yard(&g,A,0);let j=yard(&g,A,1);let ex=yard(&g,B,0);
    let l=field(&g,A,"Forest");let r=field(&g,B,"Island");
    let mut left=g.clone();let mut right=g.clone();
    match n{
        "Flower // Flourish"=>{
            let forest=pick_from_library(&left,A,"Forest");
            resolve(&mut left,id,0,none(),|q|choose(q,&[forest]));moved(&left,forest,Hand);
            half(&mut right,id,1,none());assert_eq!(stats(&right,a),(4,4));assert_eq!(stats(&right,own),(3,3));assert_eq!(stats(&right,z),(2,2))
        }
        "Fuss // Bother"=>{
            attack(&mut left,&[a,ally],B);half(&mut left,id,0,none());
            assert_eq!((plus(&left,a),plus(&left,ally),plus(&left,own),plus(&left,z)),(1,1,0,0));
            resolve(&mut right,id,1,none(),|q|mill_arrange(q,2));
            group(&right,"Thopter",3,(1,1),&[Flying]);assert_eq!(right.player(A).library.len(),22);
        }
        "Hide // Seek"=>{
            half(&mut left,id,0,one_id(opp));assert_eq!(left.player(B).library[0],moved(&left,opp,Library));
            let card=pick_from_library(&right,B,"Rumbling Baloth");
            resolve(&mut right,id,1,one(Player(B)),|q|choose(q,&[card]));
            moved(&right,card,Exile);assert_eq!(life(&right),(34,31));assert_eq!(right.player(B).library.len(),23);
        }
        "Hit // Run"=>{
            resolve(&mut left,id,0,one(Player(B)),|q|choose(q,&[enemy]));moved(&left,enemy,Graveyard);assert_eq!(life(&left),(30,27));
            attack(&mut right,&[a,ally],B);half(&mut right,id,1,none());
            assert_eq!(stats(&right,a),(3,2));assert_eq!(stats(&right,ally),(5,4));assert_eq!(stats(&right,own),(1,1))
        }
        "Hustle // Bustle"=>{
            half(&mut left,id,0,one_id(a));advance(&mut left,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
            assert!(left.submit(A,Action::DeclareAttackers{attackers:vec![]}).is_err());
            act(&mut left,Action::DeclareAttackers{attackers:vec![(a,Player(B))]});
            let morph=put(&mut right,db,A,"Willbender",Hand);
            let stack=play(&mut right,morph,Choices{face_down:true,..none()});settle(&mut right);let hidden=moved(&right,stack,Battlefield);
            assert!(right.obj(hidden).form.face_down);
            let mut decline=right.clone();
            resolve(&mut decline,id,1,none(),|q|match q.pending(){
                Decision::PickCards{min,max,options,..}=>{assert_eq!((min,max),(0,1));assert_eq!(options,[hidden]);Some(cards(&[]))}
                _=>None
            });
            assert!(decline.obj(hidden).form.face_down);assert_eq!(stats(&decline,hidden),(4,4));assert!(kw(&decline,hidden,Trample));
            resolve(&mut right,id,1,none(),|q|choose(q,&[hidden]));
            assert!(!right.obj(hidden).form.face_down);assert_eq!(stats(&right,a),(4,4));assert!(kw(&right,a,Trample));assert_eq!(stats(&right,z),(2,2));
        }
        "Illusion // Reality"=>{
            use mtg_engine::mana::Color;
            resolve(&mut left,id,0,one_id(a),|q|match q.pending(){
                Decision::PickOptions{options,..}=>options.iter().position(|o|*o==Opt::Color(Color::U)).map(option),_=>None});
            assert_eq!(left.characteristics(a).colors,[Color::U]);next(&mut left);assert_eq!(left.characteristics(a).colors,[Color::G]);
            half(&mut right,id,1,one_id(opp));moved(&right,opp,Graveyard);
        }
        "Incubation // Incongruity"=>{
            let card=top(&g,A);let mut order=g.player(A).library[19..23].to_vec();order.sort();
            resolve(&mut left,id,0,none(),|q|choose(q,&[card]));moved(&left,card,Hand);
            let mut bottom=left.player(A).library[..4].iter().map(|&k|left.obj(k).moved_from.unwrap_or(k)).collect::<Vec<_>>();bottom.sort();assert_eq!(order,bottom);
            half(&mut right,id,1,one_id(z));moved(&right,z,Exile);
            let token=single(&right,B,"Lizard");assert!(sub(&right,token,"Frog"));assert_eq!(stats(&right,token),(3,3));assert!(tokens(&right,A).is_empty())
        }
        "Integrity // Intervention"|"Wax // Wane"=>{
            half(&mut left,id,0,one_id(a));assert_eq!(stats(&left,a),(4,4));next(&mut left);assert_eq!(stats(&left,a),(2,2));
            if n.starts_with("Integrity"){half(&mut right,id,1,one(Player(B)));assert_eq!(life(&right),(33,28))}
            else{let ench=field(&g,B,"Glorious Anthem");half(&mut right,id,1,one_id(ench));moved(&right,ench,Graveyard);assert_eq!(stats(&right,z),(2,2));}
        }
        "Invert // Invent"=>{
            let spider=field(&g,B,"Giant Spider");let wall=put(&mut left,db,A,"Wall of Wood",Battlefield);
            assert_eq!(stats(&left,spider),(2,4));assert_eq!(stats(&left,wall),(0,3));
            half(&mut left,id,0,many(&[spider,wall]));assert_eq!(stats(&left,spider),(4,2));moved(&left,wall,Graveyard);next(&mut left);assert_eq!(stats(&left,spider),(2,4));
            let i=pick_from_library(&g,A,"Shock");let s=pick_from_library(&g,A,"Divination");
            resolve(&mut right,id,1,none(),|q|choose(q,&[i,s]));moved(&right,i,Hand);moved(&right,s,Hand);assert_eq!(hands(&right).0,2);
        }
        "Knowing // Half the Battle"=>{
            half(&mut left,id,0,none());assert_eq!(hands(&left).0,3);assert_eq!(left.player(A).library.len(),21);
            // A Battle is a search target only. This fixture claims no Battle cast.
            let battle=mtg_engine::CardDef::parse("Name:Fixture Battle\nManaCost:2 W\nTypes:Battle Siege\nDefense:5").unwrap();
            let t=right.create_card(A,std::sync::Arc::new(battle),Library);right.refresh();
            resolve(&mut right,id,1,none(),|q|match q.pending(){
                Decision::PickCards{options,..}=>{assert_eq!(options,[t]);Some(cards(&[t]))},_=>None});
            moved(&right,t,Hand);assert_eq!(hands(&right).0,1)
        }
        "Life // Death"=>{
            half(&mut left,id,0,none());assert!(left.is_creature(l)&&kind(&left,l,CardType::Land)&&!left.is_creature(r));
            assert_eq!(stats(&left,l),(1,1));next(&mut left);assert!(!left.is_creature(l));
            half(&mut right,id,1,one_id(j));moved(&right,j,Battlefield);assert_eq!(life(&right),(26,31));
        }
        "Night // Day"=>{
            half(&mut left,id,0,one_id(a));assert_eq!(stats(&left,a),(1,1));
            half(&mut right,id,1,one(Player(B)));assert_eq!(stats(&right,a),(2,2));assert_eq!(stats(&right,z),(3,3));assert_eq!(stats(&right,opp),(2,2))
        }
        "Odds // Ends"=>{
            let mut outcomes=[false,false];
            for seed in 0..32{
                let mut q=left.clone();q.rng=mtg_engine::rng::Rng::new(seed);
                let bolt=incoming(&mut q);let st=start(&mut q,id,0,one_id(bolt));let ev=drive(&mut q,quiet,|s|target_change(s,Player(B)));
                let heads=ev.iter().find_map(|e|if let Event::CoinFlipped{heads,..}=e{Some(*heads)}else{None}).unwrap();
                outcomes[heads as usize]=true;assert_eq!(life(&q),if heads{(30,31)}else{(28,29)});moved(&q,st,Graveyard);moved(&q,bolt,Graveyard);
                if outcomes==[true,true]{break}
            }
            assert_eq!(outcomes,[true,true]);
            attack(&mut right,&[a,ally],B);half(&mut right,id,1,one(Player(A)));moved(&right,a,Graveyard);moved(&right,ally,Graveyard);assert_eq!(stats(&right,own),(1,1));
        }
        "Order // Chaos"=>{
            invalid(&left,id,face(0,one_id(a)));attack(&mut left,&[a],B);half(&mut left,id,0,one_id(a));moved(&left,a,Exile);
            half(&mut right,id,1,none());forbid_block(&mut right,a,z)
        }
        "Pain // Suffering"=>{
            let discard=left.player(B).hand[0];resolve(&mut left,id,0,one(Player(B)),|q|choose(q,&[discard]));
            moved(&left,discard,Graveyard);assert_eq!(hands(&left).1,2);
            half(&mut right,id,1,one_id(r));moved(&right,r,Graveyard);
        }
        "Pure // Simple"=>{
            let creature=field(&g,B,"Loxodon Smiter");let equip=field(&g,B,"Bone Saw");
            invalid(&left,id,face(0,one_id(z)));half(&mut left,id,0,one_id(creature));moved(&left,creature,Graveyard);
            let aura=put(&mut right,db,A,"Pacifism",Hand);let st=play(&mut right,aura,one_id(creature));settle(&mut right);let attached=moved(&right,st,Battlefield);
            assert_eq!(right.obj(attached).attached_to,Some(creature));half(&mut right,id,1,none());moved(&right,attached,Graveyard);moved(&right,equip,Graveyard);
            assert_eq!(right.obj(creature).zone,Battlefield)
        }
        "Push // Pull"=>{
            invalid(&left,id,face(0,one_id(z)));tap_as_cost_setup(&mut left,db,z);half(&mut left,id,0,one_id(z));moved(&left,z,Graveyard);
            let card=yard(&g,B,2);invalid(&right,id,face(1,many(&[h,ex])));
            half(&mut right,id,1,many(&[ex,card]));
            let targets=[moved(&right,ex,Battlefield),moved(&right,card,Battlefield)];
            for i in targets{assert_eq!(right.obj(i).controller,A);assert!(kw(&right,i,Haste))}
            next(&mut right);for i in targets{moved(&right,i,Graveyard);}
        }
        "Research // Development"=>{
            let extra:Vec<_>=["Mountain","Rumbling Baloth","Shock","Wind Drake","Island"].iter().map(|s|put(&mut left,db,A,s,Sideboard)).collect();
            resolve(&mut left,id,0,none(),|q|choose(q,&extra[..4]));
            for &i in &extra[..4]{moved(&left,i,Library);}assert_eq!(left.player(A).library.len(),28);assert_eq!(left.player(A).sideboard,[extra[4]]);
            for draw in [false,true]{
                let mut q=right.clone();let mut decisions=0;
                resolve(&mut q,id,1,none(),|s|if let Decision::PickOptions{player,..}=s.pending(){
                    assert_eq!(player,B);decisions+=1;Some(Action::yes(draw))
                }else{None});
                assert_eq!(decisions,3);group(&q,"Elemental",if draw{0}else{3},(3,1),&[]);assert_eq!(hands(&q).0,if draw{3}else{0});
            }
        }
        "Response // Resurgence"=>{
            invalid(&left,id,face(0,one_id(ally)));attack(&mut left,&[ally],B);half(&mut left,id,0,one_id(ally));moved(&left,ally,Graveyard);
            half(&mut right,id,1,none());assert!(kw(&right,a,FirstStrike)&&kw(&right,a,Vigilance));
            let turn=right.turn;for _ in 0..2{attack(&mut right,&[a],B);assert!(!right.obj(a).tapped);postcombat(&mut right);assert_eq!(right.turn,turn);}
            assert_eq!(life(&right),(30,27));
        }
        "Revival // Revenge"=>{
            invalid(&left,id,face(0,one_id(j)));half(&mut left,id,0,one_id(h));moved(&left,h,Battlefield);
            half(&mut right,id,1,one(Player(B)));assert_eq!(life(&right),(60,15))
        }
        "Rise // Fall"=>{
            half(&mut left,id,0,two(Object(h),Object(z)));moved(&left,h,Hand);moved(&left,z,Hand);
            let other=g.player(B).hand[1];let stack=start(&mut right,id,1,one(Player(B)));let ev=settle(&mut right);moved(&right,stack,Graveyard);
            assert!(ev.iter().any(|e|matches!(e,Event::Revealed{player:B,cards} if cards.len()==2&&cards.contains(&other)&&cards.contains(&g.player(B).hand[0]))));
            moved(&right,other,Graveyard);assert_eq!(right.player(B).hand,[g.player(B).hand[0]]);
        }
        "Rough // Tumble"=>{
            half(&mut left,id,0,none());moved(&left,z,Graveyard);assert_eq!(left.obj(enemy).damage,2);assert_eq!(left.obj(flying).damage,0);
            half(&mut right,id,1,none());moved(&right,flying,Graveyard);assert_eq!(right.obj(enemy).damage,0);assert_eq!(right.obj(z).damage,0)
        }
        "Said // Done"=>{
            let instant=yard(&g,A,2);invalid(&left,id,face(0,one_id(h)));half(&mut left,id,0,one_id(instant));moved(&left,instant,Hand);
            half(&mut right,id,1,many(&[z,enemy]));assert!(right.obj(z).tapped&&right.obj(enemy).tapped);
            next(&mut right);assert!(right.obj(z).tapped&&right.obj(enemy).tapped);next(&mut right);next(&mut right);assert!(!right.obj(z).tapped&&!right.obj(enemy).tapped)
        }
        "Spite // Malice"=>{
            let bolt=incoming(&mut left);half(&mut left,id,0,one_id(bolt));moved(&left,bolt,Graveyard);assert_eq!(life(&left),(30,31));
            let black=put(&mut right,db,B,"Vampire Nighthawk",Battlefield);invalid(&right,id,face(1,one_id(black)));half(&mut right,id,1,one_id(z));moved(&right,z,Graveyard);
        }
        "Stand // Deliver"=>{
            half(&mut left,id,0,one_id(ally));for dmg in [0,2]{let bolt=put(&mut left,db,A,"Shock",Hand);cast(&mut left,bolt,one_id(ally));assert_eq!(left.obj(ally).damage,dmg);}
            half(&mut right,id,1,one_id(r));moved(&right,r,Hand);
        }
        "Start // Fire"=>{
            half(&mut left,id,0,none());group(&left,"Warrior",2,(1,1),&[Vigilance]);divided(&mut right,id,1);
            let mut matching=g.clone();
            let grave=put(&mut matching,db,A,"Start // Finish",Graveyard);
            let unrelated=put(&mut matching,db,A,"Dead // Gone",Hand);
            let same_right=put(&mut matching,db,A,"Fire // Ice",Library);
            let action=put(&mut matching,db,A,"Surgical Extraction",Hand);
            play(&mut matching,action,one_id(grave));drive(&mut matching,quiet,|s|choose(s,&[id]));
            moved(&matching,id,Exile);assert_eq!(matching.obj(unrelated).zone,Hand);assert_eq!(matching.obj(same_right).zone,Library);
            let mut converse=g.clone();
            let grave=put(&mut converse,db,A,"Fire // Ice",Graveyard);
            let action=put(&mut converse,db,A,"Surgical Extraction",Hand);
            play(&mut converse,action,one_id(grave));drive(&mut converse,quiet,|s|choose(s,&[id]));
            moved(&converse,id,Exile);
        }
        "Status // Statue"=>{
            half(&mut left,id,0,one_id(a));assert_eq!(stats(&left,a),(3,3));assert!(kw(&left,a,Deathtouch));
            invalid(&right,id,face(1,one_id(r)));half(&mut right,id,1,one_id(opp));moved(&right,opp,Graveyard);
        }
        "Supply // Demand"=>{
            half(&mut left,id,0,x(3));group(&left,"Saproling",3,(1,1),&[]);
            let chosen=pick_from_library(&g,A,"Watchwolf");resolve(&mut right,id,1,none(),|q|choose(q,&[chosen]));moved(&right,chosen,Hand);
        }
        "Thrash // Threat"=>{
            half(&mut left,id,0,two(Object(ally),Object(enemy)));moved(&left,enemy,Graveyard);assert_eq!(left.obj(ally).damage,0);
            half(&mut right,id,1,none());group(&right,"Beast",1,(4,4),&[Trample])
        }
        "Trial // Error"=>{
            attack(&mut left,&[a],B);blocks(&mut left,&[(z,a)]);let mut reverse=left.clone();
            half(&mut left,id,0,one_id(a));moved(&left,z,Hand);assert_eq!(left.obj(a).zone,Battlefield);
            half(&mut reverse,id,0,one_id(z));moved(&reverse,a,Hand);assert_eq!(reverse.obj(z).zone,Battlefield);
            let helix=put(&mut right,db,B,"Lightning Helix",Hand);at(&mut right,B);let incoming=play(&mut right,helix,one(Player(A)));at(&mut right,A);
            half(&mut right,id,1,one_id(incoming));moved(&right,incoming,Graveyard);assert_eq!(life(&right),(30,31))
        }
        "Warrant // Warden"=>{
            invalid(&left,id,face(0,one_id(a)));attack(&mut left,&[a],B);half(&mut left,id,0,one_id(a));assert_eq!(top(&left,A),moved(&left,a,Library));
            half(&mut right,id,1,none());group(&right,"Sphinx",1,(4,4),&[Flying,Vigilance])
        }
        _=>panic!("missing regular {n}")
    }
}


fn room_pick(g:&Game,n:&str,indices:&[ObjectId])->Option<Action>{
    if let Decision::Arrange{purpose:Purpose::Surveil,cards,..}=g.pending(){
        return Some(Action::Arrange{piles:vec![vec![],cards]})
    }
    if let Decision::PickCards{options,min,max,..}=g.pending(){
        match n{
            "Central Elevator // Promising Stairs"=>{
                assert!(options.iter().all(|&x|g.obj(x).card.name=="Glassworks // Shattered Yard"));
                return Some(cards(&options[..1]))
            }
            "Polluted Cistern // Dim Oubliette"|"Crude Abattoir // Unsavory Kitchen"=>{
                assert_eq!((min,max),(1,1));assert!(options.len()>=2);
            }
            "Greenhouse // Rickety Gazebo" if max==2=>{
                assert_eq!(min,0);assert_eq!(options.len(),3);return Some(cards(&options[..2]))
            }
            "Moldering Gym // Weight Room" if options.iter().any(|&x|kind(g,x,CardType::Land))&&options.len()>2=>{
                return Some(cards(&options[..1]))
            }
            _=>{}
        }
    }
    choose(g,indices)
}
fn unlock(g:&mut Game,room:ObjectId,door:usize,pick:impl FnMut(&Game)->Option<Action>){
    let cost=g.obj(room).card.faces[door].mana_cost.mana_value() as usize;
    let before=lands_tapped(g);
    let activation=g.legal_actions_of_card(A,room).into_iter().find(|a|matches!(a,Action::Activate{..})).expect("other door was locked and payable");
    let mut events=act(g,activation);
    assert_eq!(lands_tapped(g)-before,cost);
    events.extend(drive(g,quiet,pick));
    assert!(events.iter().any(|e|matches!(e,Event::DoorUnlocked{card,door:d,fully:true}if *card==room&&*d==door)));
    assert_eq!(g.obj(room).form.unlocked,[true,true]);
    assert_eq!(g.obj(room).def.name,g.obj(room).card.name);
    assert_eq!(g.mana_value_of(room),g.obj(room).card.mana_cost.mana_value());
    assert!(!g.legal_actions_of_card(A,room).iter().any(|a|matches!(a,Action::Activate{..})))
}
fn rooms(g:Game,id:ObjectId,n:&str,db:&mut CardDb){
    let a=b(&g,A);let z=b(&g,B);let enemy=big(&g,B);let ally=big(&g,A);
    let h=yard(&g,A,0);let j=yard(&g,A,1);
    let mut indices=match n{
        "Bottomless Pool // Locker Room"|"Meat Locker // Drowned Diner"|"Crude Abattoir // Unsavory Kitchen"=>vec![z],
        "Cramped Vents // Access Maze"|"Glassworks // Shattered Yard"|"Roaring Furnace // Steaming Sauna"=>vec![enemy],
        "Grand Entryway // Elegant Rotunda"=>vec![a,ally],
        "Defiled Crypt // Cadaver Lab"|"Surgical Suite // Hospital Room"|"Polluted Cistern // Dim Oubliette"=>vec![h],
        _=>vec![a]
    };
    indices.push(top(&g,A));indices.extend_from_slice(&g.player(A).hand[1..]);
    for k in 0..2{
        let mut q=g.clone();
        let room=resolve(&mut q,id,k,none(),|s|room_pick(s,n,&indices));
        assert_eq!(q.obj(room).form.unlocked,[k==0,k==1]);assert_eq!(q.obj(room).def.name,g.obj(id).card.faces[k].name);
        assert_eq!(q.mana_value_of(room),g.obj(id).card.faces[k].mana_cost.mana_value());
        let single=q.clone();
        unlock(&mut q,room,1-k,|s|room_pick(s,n,&indices));
        if std::env::var_os("SPLIT_TRACE").is_some(){eprintln!("order {k} {:?} {:?} -> {:?} {:?}, tokens {:?}, down {:?}",life(&single),hands(&single),life(&q),hands(&q),tokens(&q,A),fresh(&q,A))}
        verify_room(&g,single,q,k,room,n,db)
    }
}


fn alt(g:&Game,id:ObjectId,cost:AltCast)->Option<Choices>{
    g.legal_actions_of_card(A,id).into_iter().find_map(|a|match a{Action::Cast{choices,..}if choices.alt==Some(cost)=>Some(choices),_=>None})
}
fn will_trigger(g:&mut Game,name:&str,db:&mut CardDb,target:Target){
    let spell=put(g,db,A,name,Hand);cast(g,spell,one(target));
}
fn verify_room(initial:&Game,isolated:Game,mut q:Game,k:usize,room:ObjectId,n:&str,db:&mut CardDb){
    use Keyword::*;
    let a=b(initial,A);let z=b(initial,B);let enemy=big(initial,B);let ally=big(initial,A);
    let own=bot(initial,A);let opp=bot(initial,B);let h=yard(initial,A,0);let j=yard(initial,A,1);
    let top_card=top(initial,A);let end=|g:&mut Game|advance(g,|s|s.step==Step::End&&quiet(s));
    match n{
        "Bottomless Pool // Locker Room"=>{
            assert_eq!(hands(&isolated).1,3+(k==0)as usize);
            moved(&q,z,Hand);attack(&mut q,&[a,ally],B);postcombat(&mut q);
            assert_eq!(life(&q),(30,25));assert_eq!(hands(&q).0,1);
        }
        "Central Elevator // Promising Stairs"=>{
            let unique=pick_from_library(initial,A,"Glassworks // Shattered Yard");
            moved(&q,unique,Hand);assert_eq!(hands(&q).0,1);
            next(&mut q);drive(&mut q,|s|s.active==A&&s.step==Step::Main1&&quiet(s),|s|mill_arrange(s,1));
            assert_eq!(q.player(A).graveyard.len(),4);assert_eq!(q.player(A).library.len(),23);
            // Four different Rooms, two doors each. Staying below eight must not win.
            for _ in 0..16{put(&mut q,db,A,"Plains",Battlefield);}
            for other in ["Dazzling Theater // Prop Room","Dollmaker's Shop // Porcelain Gallery","Secret Arcade // Dusty Parlor"]{
                let extra=put(&mut q,db,A,other,Hand);
                let field=resolve(&mut q,extra,0,none(),|_|None);
                unlock(&mut q,field,1,|_|None);
            }
            next(&mut q);
            drive(&mut q,|s|matches!(s.pending(),Decision::GameOver{..}),|s|mill_arrange(s,1));
            assert_eq!(q.pending(),Decision::GameOver{winners:vec![A]});
        }
        "Charred Foyer // Warped Space"=>{
            let foreign=put(&mut q,db,A,"Memnite",Exile);
            next(&mut q);next(&mut q);
            let spell=moved(&q,top_card,Exile);assert!(!can_cast(&q,A,foreign));
            let free=alt(&q,spell,AltCast::PermitCost).expect("free spell from exile");
            let st=play(&mut q,spell,free);settle(&mut q);moved(&q,st,Battlefield);assert_eq!(lands_tapped(&q),0);
        }
        "Cramped Vents // Access Maze"=>{
            moved(&q,enemy,Graveyard);assert_eq!(life(&q),(32,31));
            let bear=hand(&q,A,"Runeclaw Bear");let other=hand(&q,A,"Rumbling Baloth");
            assert_eq!(alt(&isolated,bear,AltCast::PermitCost).is_some(),k==1);
            let alternative=alt(&q,bear,AltCast::PermitCost).expect("pay life for creature");
            let before=lands_tapped(&q);let st=play(&mut q,bear,alternative);settle(&mut q);
            moved(&q,st,Battlefield);assert_eq!(life(&q),(30,31));assert_eq!(lands_tapped(&q),before);
            assert!(alt(&q,other,AltCast::PermitCost).is_none());
        }
        "Crude Abattoir // Unsavory Kitchen"=>{
            moved(&q,z,Graveyard);
            let bear=hand(&q,A,"Runeclaw Bear");
            if k==0{
                assert_eq!(stats(&q,bear),(2,2));will_trigger(&mut q,"Shock",db,Object(enemy));
            }
            assert_eq!(stats(&q,hand(&q,A,"Rumbling Baloth")),(4,4));
            let st=play(&mut q,bear,none());settle(&mut q);let actual=moved(&q,st,Battlefield);
            assert_eq!(stats(&q,actual),(4,2));assert!(kw(&q,actual,Haste));
            next(&mut q);assert_eq!(stats(&q,actual),(4,2));assert!(kw(&q,actual,Haste));
        }
        "Dazzling Theater // Prop Room"=>{
            let card=hand(&q,A,"Rumbling Baloth");let before=lands_tapped(&q);
            let st=play(&mut q,card,Choices{tap_to_pay:vec![a,ally,own],..none()});settle(&mut q);moved(&q,st,Battlefield);
            assert_eq!(lands_tapped(&q),before+1);assert!(q.obj(a).tapped&&q.obj(ally).tapped&&q.obj(own).tapped);
            next(&mut q);assert!(!q.obj(a).tapped&&!q.obj(ally).tapped&&!q.obj(own).tapped);
        }
        "Defiled Crypt // Cadaver Lab"=>{
            moved(&q,h,Hand);assert_eq!(tokens(&q,A).len(),(k==0)as usize);
            for prey in [j,yard(initial,A,2)]{
                let retrieve=put(&mut q,db,A,"Regrowth",Hand);
                cast(&mut q,retrieve,one_id(prey));moved(&q,prey,Hand);
                group(&q,"Horror",1,(2,2),&[]);assert!(kind(&q,tokens(&q,A)[0],CardType::Enchantment))
            }
        }
        "Derelict Attic // Widow's Walk"=>{
            assert_eq!(life(&q),(28,31));assert_eq!(hands(&q).0,2);
            let mut pair=q.clone();attack(&mut pair,&[a,ally],B);settle(&mut pair);assert_eq!(stats(&pair,a),(2,2));assert!(!kw(&pair,a,Deathtouch));
            attack(&mut q,&[a],B);settle(&mut q);assert_eq!(stats(&q,a),(3,2));assert!(kw(&q,a,Deathtouch));next(&mut q);assert!(!kw(&q,a,Deathtouch))
        }
        "Dollmaker's Shop // Porcelain Gallery"=>{
            assert_eq!(stats(&q,a),(3,3));assert_eq!(stats(&q,ally),(3,3));
            attack(&mut q,&[a,ally],B);settle(&mut q);
            group(&q,"Toy",1,(4,4),&[]);assert_eq!(stats(&q,a),(4,4));assert_eq!(stats(&q,z),(2,2));assert!(kind(&q,tokens(&q,A)[0],CardType::Artifact))
        }
        "Experimental Lab // Staff Room"=>{
            let f=fresh(&q,A);assert_eq!(f.len(),1);let manifest=f[0];assert!(kw(&q,manifest,Trample));assert_eq!(plus(&q,manifest),2);assert_eq!(stats(&q,manifest),(4,4));
            next(&mut q);next(&mut q);attack(&mut q,&[manifest],B);
            let mut counters=q.clone();drive(&mut counters,|s|s.step==Step::Main2&&quiet(s),|s|if matches!(s.pending(),Decision::PickOptions{..}){Some(option(1))}else{None});
            assert_eq!(plus(&counters,manifest),3);assert!(counters.obj(manifest).form.face_down);
            postcombat(&mut q);assert!(!q.obj(manifest).form.face_down);assert_eq!(q.obj(manifest).def.name,"Runeclaw Bear");assert!(kw(&q,manifest,Trample))
        }
        "Funeral Room // Awakening Hall"=>{
            moved(&q,h,Battlefield);moved(&q,j,Battlefield);assert_eq!(q.player(A).graveyard.len(),1);
            will_trigger(&mut q,"Shock",db,Object(a));moved(&q,a,Graveyard);assert_eq!(life(&q),(31,30))
        }
        "Glassworks // Shattered Yard"=>{
            moved(&q,enemy,Graveyard);assert_eq!(life(&q),(30,31));end(&mut q);assert_eq!(life(&q),(30,30));next(&mut q);end(&mut q);assert_eq!(life(&q),(30,30));
        }
        "Grand Entryway // Elegant Rotunda"=>{
            group(&q,"Glimmer",1,(1,1),&[]);assert!(kind(&q,tokens(&q,A)[0],CardType::Enchantment));
            assert_eq!((plus(&q,a),plus(&q,ally),plus(&q,own)),(1,1,0));
            assert_eq!(plus(&isolated,a),k as i32);assert_eq!(tokens(&isolated,A).len(),1-k);
        }
        "Greenhouse // Rickety Gazebo"=>{
            assert_eq!(q.player(A).library.len(),20);assert_eq!(hands(&q).0,2);assert_eq!(q.player(A).graveyard.len(),5);
            for &card in q.player(A).hand.iter(){assert!(q.obj(card).card.types.is_permanent());let was=q.obj(card).moved_from.unwrap();assert!(initial.player(A).library[20..].contains(&q.obj(was).moved_from.unwrap()))}
            let land=q.permanents_of(A).into_iter().find(|&i|kind(&q,i,CardType::Land)&&!q.obj(i).tapped).unwrap();
            let acts=q.legal_mana_actions(A,&|x|x==land);
            for color in mtg_engine::mana::Color::ALL{
                let action=acts.iter().find(|a|matches!(a,Action::ActivateMana{color:Some(c),..}if *c==color)).unwrap();
                let mut s=q.clone();act(&mut s,action.clone());assert_eq!(s.player(A).pool.count(color as usize),1)
            }
        }
        "Meat Locker // Drowned Diner"=>{
            assert!(q.obj(z).tapped);let stun=CounterKind::Named("STUN".into());assert_eq!(counters(&q,z,stun.clone()),2);
            assert_eq!(hands(&q).0,2);assert_eq!(q.player(A).library.len(),21);assert_eq!(q.player(A).graveyard.len(),4);
            next(&mut q);assert_eq!(counters(&q,z,stun),1);assert!(q.obj(z).tapped)
        }
        "Mirror Room // Fractured Realm"=>{
            group(&q,"Reflection",if k==0{1}else{2},(2,2),&[]);
            for c in tokens(&q,A){assert!(sub(&q,c,"Bear"))}
        }
        "Moldering Gym // Weight Room"=>{
            assert_eq!(count(&q,A,CardType::Land),16);assert_eq!(q.player(A).library.len(),21);
            let face=fresh(&q,A);assert_eq!(face.len(),1);assert_eq!(stats(&q,face[0]),(5,5));assert_eq!(plus(&q,face[0]),3);
            let land=q.permanents_of(A).into_iter().find(|&a|kind(&q,a,CardType::Land)&&q.obj(a).moved_from.is_some()).unwrap();assert!(q.obj(land).tapped);
        }
        _=>verify_room_more(initial,isolated,q,k,room,n,db)
    }
}


fn verify_room_more(g:&Game,mut isolated:Game,mut q:Game,k:usize,room:ObjectId,n:&str,db:&mut CardDb){
    use Keyword::*;
    let a=b(g,A);let z=b(g,B);let ally=big(g,A);let enemy=big(g,B);let h=yard(g,A,0);
    let first=top(g,A);let second=g.player(A).library[22];
    let end=|g:&mut Game|advance(g,|s|s.step==Step::End&&quiet(s));
    match n{
        "Painter's Studio // Defaced Gallery"=>{
            let bear=moved(&q,first,Exile);let shock=moved(&q,second,Exile);
            let extra=put(&mut q,db,A,"Runeclaw Bear",Exile);assert!(can_cast(&q,A,bear)&&!can_cast(&q,A,extra));
            let c=alt(&q,bear,AltCast::Permitted).unwrap();let st=play(&mut q,bear,c);settle(&mut q);moved(&q,st,Battlefield);
            attack(&mut q,&[a],B);settle(&mut q);assert_eq!(stats(&q,a),(3,2));assert_eq!(stats(&q,ally),(4,4));
            next(&mut q);next(&mut q);assert!(can_cast(&q,A,shock));next(&mut q);at(&mut q,A);assert!(!can_cast(&q,A,shock));
        }
        "Polluted Cistern // Dim Oubliette"=>{
            moved(&q,h,Battlefield);assert_eq!(q.player(A).library.len(),21);assert_eq!(q.player(A).graveyard.len(),5);
            assert_eq!(life(&q),(30,if k==0{28}else{31}));
        }
        "Restricted Office // Lecture Hall"=>{
            moved(&q,ally,Graveyard);moved(&q,enemy,Graveyard);
            assert!(kw(&q,a,Hexproof));assert!(!kw(&q,room,Hexproof)&&!kw(&q,z,Hexproof));at(&mut q,B);
            let shock=hand(&q,B,"Shock");invalid(&q,shock,one_id(a));
        }
        "Roaring Furnace // Steaming Sauna"=>{
            assert_eq!(q.obj(enemy).damage,2);for _ in 0..6{put(&mut q,db,A,"Island",Hand);}
            end(&mut q);assert_eq!(hands(&q).0,9);next(&mut q);assert_eq!(hands(&q).0,9);
        }
        "Secret Arcade // Dusty Parlor"=>{
            let creature=hand(&q,A,"Runeclaw Bear");assert!(kind(&q,a,CardType::Enchantment));assert!(!kind(&q,z,CardType::Enchantment));
            assert!(!kind(&q,field(&q,A,"Plains"),CardType::Enchantment));
            let st=play(&mut q,creature,none());assert!(kind(&q,st,CardType::Enchantment));
            drive(&mut q,quiet,|s|choose(s,&[a]));let new=moved(&q,st,Battlefield);
            assert!(kind(&q,new,CardType::Enchantment));assert_eq!(plus(&q,a),2);
        }
        "Smoky Lounge // Misty Salon"=>{
            let power=if k==0{2}else{1};group(&q,"Spirit",1,(power,power),&[Flying]);
            if k==0{
                next(&mut isolated);next(&mut isolated);
                assert_eq!(isolated.player(A).pool.count(3),2);assert_eq!(isolated.player(A).pool.free_counts(),[0;6]);
                will_trigger(&mut isolated,"Shock",db,Player(B));assert_eq!(lands_tapped(&isolated),1);assert_eq!(isolated.player(A).pool.count(3),2);
                act(&mut isolated,Action::Activate{source:room,index:0,choices:none()});settle(&mut isolated);
                assert_eq!(lands_tapped(&isolated),3);assert_eq!(isolated.player(A).pool.count(3),0);
                group(&isolated,"Spirit",1,(2,2),&[Flying]);
            }
        }
        "Solitary Study // Endless Corridor"=>{
            assert_eq!(stats(&q,a),(3,2));assert_eq!(stats(&q,z),(2,2));assert!(kw(&q,a,FirstStrike));
            assert_eq!(hands(&q).0,1);let duplicate=q.player(A).hand[0];assert_eq!(q.obj(duplicate).card.name,n);
            assert_eq!(can(&q,duplicate),[0,1]);next(&mut q);assert!(!kw(&q,a,FirstStrike));assert_eq!(stats(&q,a),(3,2));
        }
        "Spiked Corridor // Torture Pit"=>{
            group(&q,"Devil",3,(1,1),&[]);let devil=tokens(&q,A)[0];let shock=put(&mut q,db,A,"Shock",Hand);
            play(&mut q,shock,one_id(devil));drive(&mut q,quiet,|s|match s.pending(){
                Decision::PickTargets{options,..} if options.contains(&Player(B))=>Some(Action::PickTargets{targets:vec![Player(B)]}),_=>None});
            assert_eq!(tokens(&q,A).len(),2);assert_eq!(life(&q),(30,28));
            attack(&mut q,&[a],B);postcombat(&mut q);assert_eq!(life(&q),(30,26))
        }
        "Surgical Suite // Hospital Room"=>{
            moved(&q,h,Battlefield);assert_eq!(q.obj(yard(g,A,1)).zone,Graveyard);
            attack(&mut q,&[a],B);settle(&mut q);assert_eq!(plus(&q,a),1);assert_eq!(plus(&q,ally),0)
        }
        "Ticket Booth // Tunnel of Hate"=>{
            assert_eq!(fresh(&q,A).len(),1);assert_eq!(q.player(A).library.len(),22);
            assert_eq!(q.player(A).graveyard.len(),4);attack(&mut q,&[a],B);settle(&mut q);
            assert!(kw(&q,a,DoubleStrike));assert!(!kw(&q,ally,DoubleStrike));postcombat(&mut q);assert_eq!(life(&q),(30,27))
        }
        "Underwater Tunnel // Slimy Aquarium"=>{
            assert_eq!(q.player(A).library.len(),20);assert_eq!(q.player(A).graveyard.len(),6);
            let m=fresh(&q,A);assert_eq!(m.len(),1);assert_eq!(plus(&q,m[0]),1);assert_eq!(stats(&q,m[0]),(3,3));
        }
        "Unholy Annex // Ritual Chamber"=>{
            group(&q,"Demon",1,(6,6),&[Flying]);end(&mut q);assert_eq!(life(&q),(32,29));assert_eq!(hands(&q).0,1);
            if k==0{end(&mut isolated);assert_eq!(life(&isolated),(28,31));assert_eq!(hands(&isolated).0,1)}
        }
        "Walk-In Closet // Forgotten Cellar"=>{
            let land=yard(g,A,3);let bolt=yard(g,A,2);
            let action=q.legal_actions_of_card(A,land).into_iter().find(|s|matches!(s,Action::PlayLand{..})).unwrap();
            act(&mut q,action);moved(&q,land,Battlefield);
            let c=alt(&q,bolt,AltCast::Permitted).unwrap();
            let st=play(&mut q,bolt,Choices{targets:vec![vec![Object(a)]],..c});settle(&mut q);
            moved(&q,st,Exile);moved(&q,a,Exile);
            next(&mut q);next(&mut q);assert!(!can_cast(&q,A,h));
        }
        _=>panic!("missing room {n}")
    }
}

