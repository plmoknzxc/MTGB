use mtg_engine::{scenario,Action,Decision,Target,Game,PlayerId,CardDb,Step,ObjectId};
use serde_json::json;
const A:PlayerId=PlayerId(0);const B:PlayerId=PlayerId(1);
fn step(g:&mut Game) {
 let (p,a)=scenario::default_answer(g).unwrap();
 g.submit(p,a).unwrap();
}
fn until(g:&mut Game, stop:impl Fn(&Game)->bool) {
 for _ in 0..300 {if stop(g){return} step(g)}
 panic!("Timeout {:?}",g.pending());
}
fn settle(g:&mut Game) {
 until(g,|g|g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}));
}
fn stats(g:&Game,id:ObjectId)->(i32,i32){
 let v=g.card_view(id);(v.power.unwrap(),v.toughness.unwrap())
}
fn has(g:&Game,id:ObjectId,kw:&str)->bool{
 g.characteristics(id).keywords.iter().any(|k|format!("{k:?}")==kw)
}
fn token(g:&Game)->Vec<ObjectId>{g.battlefield.iter().copied().filter(|&o|g.obj(o).token).collect()}
fn select(g:&mut Game,target:Target) {
 for _ in 0..50{
   if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}){return}
   match g.pending(){
    Decision::PickTargets{player,options,..} if options.contains(&target)=>g.submit(player,Action::PickTargets{targets:vec![target]}).unwrap(),
    Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Optional,..}=>g.submit(player,Action::PickOptions{picks:vec![0]}).unwrap(),
    _=>{step(g);continue}
   };
 }
 panic!("no resolution")
}
fn probe(db:&mut CardDb, name:&str,i:usize) {
 let mut field=vec!["Forest","Plains","Swamp","Island","Mountain"].repeat(4);
 field.extend(["Ornithopter","Runeclaw Bear","Gigantosaurus","Memnite","Watchwolf","Wall of Wood"]);
 let mut enemy=vec!["Gigantosaurus","Ornithopter","Runeclaw Bear","Memnite","Swamp"];
 if i==120 {enemy.push("Swamp");}
 let follow=if matches!(i,80|100){"Desperate Ritual"}else if matches!(i,33|162|164|175){"Unsummon"}else if i==26 {"Lightning Bolt"}else{"Ornithopter"};
 let mut spec=json!({"name":name,"players":[
  {"battlefield":field,"hand":[name,follow,"Forest","Runeclaw Bear"],"library":["Island","Forest","Ornithopter","Runeclaw Bear","Forest","Plains","Memnite","Swamp","Watchwolf","Island","Island","Llanowar Elves"],"graveyard":["Forest","Runeclaw Bear","Unsummon","Island","Swamp"]},
  {"battlefield":enemy,"hand":["Ornithopter","Forest"],"library":["Forest","Island","Plains","Mountain"]}],
  "start":{"turn":5,"active":0,"phase":"main1"}});
 if matches!(i,191|194) {
    spec["players"].as_array_mut().unwrap().extend(vec![json!({"library":["Forest","Forest","Forest"]});2]);
 }
 let mut g=scenario::build(db,&serde_json::from_value(spec).unwrap()).unwrap();
 let find=|g:&Game,n:&str,p:PlayerId|g.battlefield.iter().copied().find(|&o|g.obj(o).controller==p && g.obj(o).card.name==n);
 let id=g.player(A).hand[0];
 let bear=find(&g,"Runeclaw Bear",A).unwrap();let foe=find(&g,"Gigantosaurus",B).unwrap();
 let metal=find(&g,"Memnite",B).unwrap();
 let friend=find(&g,"Gigantosaurus",A).unwrap();
 if i==65||i==84{
    until(&mut g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
    g.submit(A,Action::DeclareAttackers{attackers:vec![(friend,Target::Player(B))]}).unwrap();
 }
 if i==26 {g.submit(A,Action::cast(g.player(A).hand[1],vec![Target::Object(foe)])).unwrap();settle(&mut g);}
 if i==50||i==86 {std::sync::Arc::make_mut(&mut g.objects[foe.0 as usize]).tapped=true;}
 secondary(&g,id,i,bear,friend,foe);
 let acts=g.legal_actions_of_card(A,id);
 let mut cast=acts.into_iter().filter(|a|matches!(a,Action::Cast{choices,..} if choices.alt.is_none() && !choices.face_down)).max_by_key(|a|if let Action::Cast{choices,..}=a{
    choices.targets.iter().flatten().map(|t|match *t{Target::Player(p) if p==B=>3,Target::Object(o) if o==foe=>2,Target::Object(o) if o==metal=>1,_=>0}).sum::<i32>()
 }else{0}).expect("normal cast missing");
 if matches!(i,47|55|196|230) {cast=Action::cast(id,vec![]);}
 if i==85 {cast=Action::cast(id,[0,3,4].iter().map(|&j|Target::Object(g.player(A).graveyard[j])).collect());}
 if i==95 {cast=Action::cast(id,vec![Target::Object(foe)]);}
 if i==100 {cast=Action::cast(id,vec![Target::Object(find(&g,"Wall of Wood",A).unwrap())]);}
 if matches!(i,47|55|196|230){
   for n in [1,2,50]{
     let mut s=g.clone();let mut a=Action::cast(id,vec![]);
     if let Action::Cast{choices,..}=&mut a{choices.times=n;}
     let call=s.submit(A,a);
     if n==50{assert!(call.is_err());continue;}
     call.unwrap();settle(&mut s);
     let copies=token(&s);
     if i==55{
        assert_eq!(s.player(B).graveyard.len(),1+n as usize);
     }else{
        assert_eq!(copies.len(),n as usize);
        assert!(copies.iter().all(|&o|s.obj(o).card.name==name));
        if i==47{assert_eq!(s.player(A).hand.len(),4+n as usize);}
        if i==230{assert_eq!(stats(&s,bear),(3+n as i32,3+n as i32));}
        if i==196{
           until(&mut s,|g|g.turn==7 && matches!(g.pending(),Decision::DeclareAttackers{..}));
           let team=s.battlefield.iter().copied().filter(|&o|s.obj(o).card.name==name).map(|o|(o,Target::Player(B))).collect();
           let before=s.player(A).hand.len();s.submit(A,Action::DeclareAttackers{attackers:team}).unwrap();
           until(&mut s,|g|g.step==Step::Main2);assert_eq!(s.player(A).hand.len(),before+1+n as usize);
        }
     }
   }
 }
if matches!(i,80|100) {
   let wall=find(&g,"Wall of Wood",A).unwrap();
   let mut s=g.clone();
   let ritual=s.player(A).hand[1];
   let mut sp=Action::cast(ritual,vec![]);
   if let Action::Cast{choices,..}=&mut sp{
      choices.splice=vec![id];
      choices.targets=vec![vec![if i==80{Target::Player(B)}else{Target::Object(wall)}]];
   }
   s.submit(A,sp).unwrap();settle(&mut s);
   assert!(s.player(A).hand.contains(&id));assert_eq!(s.player(A).pool.counts(),[0,0,0,3,0,0]);
   if i==80{assert_eq!(s.player(B).life,18);}else{assert!(!s.battlefield.contains(&wall));}
 }
 g.submit(A,cast).unwrap();
 if matches!(i,62|67|72|73|91|151|214) {
    until(&mut g,|s|matches!(s.pending(),Decision::Priority{..}));
    let n=if i==214 {2}else{1};
    assert_eq!(g.stack.len(),n+1);
    let mut free=g.clone();
    until(&mut free,|s|s.cast_window().is_some());
    let hit=free.cast_window().unwrap().card;
    assert_eq!(free.obj(hit).card.name,"Ornithopter");
    let action=free.legal_actions_of_card(A,hit).into_iter().find(|a|matches!(a,Action::Cast{..})).unwrap();
    free.submit(A,action).unwrap();
    assert_eq!(free.stack.len(),n+1);
    until(&mut free,|s|s.stack.len()==n);
    let stack=free.obj(hit).moved_to.unwrap();
    assert!(free.battlefield.iter().any(|&o|free.obj(o).moved_from==Some(stack)));
 }
 if matches!(i,48|50|64|120) {until(&mut g,|s| !s.stack.is_empty());}
 assert!(!g.stack.is_empty());
 let target=match i {48=>Target::Player(B),5|26|50=>Target::Object(foe),1=>Target::Object(metal),_=>Target::Object(bear)};
 if matches!(i,98|99){
   until(&mut g,|s|matches!(s.pending(),Decision::PickCards{..}));
   let Decision::PickCards{options,player,..}=g.pending() else {panic!()};
   let cards=options.into_iter().take(if i==98 {2}else{1}).collect();
   g.submit(player,Action::PickCards{cards}).unwrap();
 }
 select(&mut g,target);
 let src=find(&g,name,A);
 if (61..=107).contains(&i) {assert!(g.player(A).graveyard.iter().any(|&o|g.obj(o).card.name==name));}
 else if i!=14&&i!=55 {assert!(src.is_some(),"permanent missing");}

 if i==65 {
    let gy=*g.player(A).graveyard.last().unwrap();
    let again=g.legal_actions_of_card(A,gy).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![Target::Object(friend)]])).unwrap();
    g.submit(A,again).unwrap();settle(&mut g);
    assert_eq!(g.obj(friend).damage,6);
    assert_eq!(g.obj(g.player(A).exile[0]).card.name,name);
    return;
 }
 let t=token(&g);
 let target=Target::Object;
 let pt=|id|stats(&g,id);
 match i{
   0=>{assert_eq!(g.player(A).hand.len(),3);assert_eq!(g.player(A).graveyard.len(),6);}
   1=>{assert!(!g.battlefield.contains(&metal));assert_eq!(g.player(B).exile.len(),1);}
   2|8|25|33|45|79|90=>{
       let (num,kind,x,y)=match i{2=>(1,"Soldier",1,1),8=>(1,"Thopter",1,1),25=>(1,"Shapeshifter",2,2),33=>(1,"Treasure",0,0),45=>(2,"Soldier",1,1),79=>(2,"Zombie",2,2),_=>(4,"Bird",1,1)};
       assert_eq!(t.len(),num);
       for &id in &t{
          assert!(g.characteristics(id).types.has_subtype(kind));
          if i!=33 {assert_eq!(pt(id),(x,y));}
          if matches!(i,8|90){assert!(has(&g,id,"Flying"));}
          if i==25{assert!(g.card_matches(&mtg_engine::card::ValidExpr::parse("Dragon").unwrap(),id,src.unwrap(),A));}
       }
   }
   3|36|40=>{
     assert!(has(&g,bear,if i==36{"Deathtouch"}else{"Indestructible"}));
     if i==36{assert!(has(&g,bear,"Lifelink"));}
     assert_eq!(pt(bear),(2+i32::from(i==40),2));
   }
   5|26|64|70=>assert!(g.player(B).graveyard.iter().any(|&o|g.obj(o).moved_from==Some(foe))),
   10=>assert_eq!(pt(bear),(4,4)),
   11=>{assert_eq!(g.player(A).hand.len(),4);assert_eq!(g.player(A).graveyard.len(),7);assert_eq!(g.player(A).library.len(),9);}
   14=>assert_eq!(g.player(A).hand.len(),6),
   23=>assert_eq!(g.player(A).library.len(),12),
   24=>assert_eq!(g.player(A).hand.len(),4),
   37=>assert!((11..=12).contains(&g.player(A).library.len())),
   44=>assert_eq!((g.player(A).hand.len(),g.player(B).hand.len()),(2,1)),
   47=>assert_eq!(g.player(A).hand.len(),4),
   48=>assert_eq!(g.player(B).life,24),
   50=>assert!(g.player(B).hand.iter().any(|&o|g.obj(o).moved_from==Some(foe))),
   55=>assert_eq!((g.player(A).graveyard.len(),g.player(B).graveyard.len()),(6,1)),
   61=>{assert_eq!(pt(foe),(8,8));assert!(!g.battlefield.contains(&bear));}
   62|63=>assert_eq!(g.obj(foe).damage,4),
   65|84=>assert_eq!(g.obj(friend).damage,if i==65{3}else{5}),
   67=>assert_eq!(g.player(A).life,24),
   69=>assert_eq!(g.player(B).hand.len(),4),
   71|74=>assert_eq!(pt(foe),if i==71{(9,9)}else{(7,10)}),
   72=>assert!(g.cant_block(foe)||!g.can_block(foe,bear)),
   73|101=>assert!(g.player(B).hand.iter().any(|&o|g.obj(o).moved_from==Some(foe))),
   80|103=>assert_eq!(g.player(B).life,18),
   85=>assert_eq!(g.player(A).hand.len(),6),
   86=>{
       assert_eq!(g.obj(foe).controller,A);assert!(has(&g,foe,"Haste")&&!g.obj(foe).tapped);
       until(&mut g,|s|s.turn==6);
       assert_eq!(g.obj(foe).controller,B);assert!(!has(&g,foe,"Haste"));
   }
   88|107=>{assert_eq!(pt(bear),(3,2+i32::from(i==88)));assert_eq!(pt(foe),(10,10));if i==88{assert!(has(&g,bear,"Vigilance"));}}
   91|94=>assert!(g.player(B).graveyard.iter().any(|&o|g.obj(o).moved_from==Some(metal))),
   95=>{assert_eq!(pt(foe),(7,7));assert_eq!(g.obj(foe).damage,0);}
   98=>assert_eq!(g.player(A).hand.len(),5),
   99=>assert_eq!(g.player(A).library.len(),11),
   100=>assert!(find(&g,"Wall of Wood",A).is_none()),
   102=>assert_eq!(g.player(B).hand.len(),1),
   162|164=>{
      let before=g.player(A).graveyard.len();
      let instant=g.player(A).hand[0];
      g.submit(A,Action::cast(instant,vec![target(foe)])).unwrap();
      assert!(g.stack.len()>=2 || matches!(g.pending(),Decision::PickOptions{..}|Decision::PickTargets{..}));
      select(&mut g,target(bear));
      if i==162 {assert!(has(&g,bear,"Flying"));}else{assert_eq!(g.player(A).graveyard.len(),before+2);}
   }
   186|187=>{
      let hand=g.player(A).hand.len();
      until(&mut g,|s|s.turn==7 && s.step==Step::Main1 && !s.stack.is_empty());
      settle(&mut g);
      if i==187{assert_eq!(g.player(A).pool.counts(),[0,0,0,0,2,0]);}else{assert_eq!(g.player(A).hand.len(),hand+2);}
   }
   198|230=>assert_eq!(pt(bear),(3,3)),
   214=>assert!(has(&g,bear,"Haste")),
   217=>assert!(!g.can_block(foe,src.unwrap())),
   218|227=>assert_eq!(pt(foe),(12,12)),
   _=>{}
 }

 if matches!(i,33|162|175){
    let src=src.unwrap();let mut s=g.clone();let (x,y)=stats(&s,src);
    if i==162 {assert_eq!((x,y), (4,4));}
    else {
       s.submit(A,Action::cast(s.player(A).hand[0],vec![target(foe)])).unwrap();
       settle(&mut s);assert_eq!(stats(&s,src),(x+1,y+1));
       until(&mut s,|g|g.turn==6);assert_eq!(stats(&s,src),(x,y));
    }
 }
 if i==120 {
    let src=src.unwrap();
    until(&mut g,|s|matches!(s.pending(),Decision::Priority{player:B}));
    let act=g.legal_actions_of_card(B,src);
    let a=act.into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();let mut s=g.clone();let (x,y)=stats(&s,src);s.submit(B,a).unwrap();settle(&mut s);assert_eq!(stats(&s,src),(x+1,y+1));
 }
 if matches!(i,197|206|210|211|226|212) {
    let src=src.unwrap();
    until(&mut g,|s|s.turn==7 && s.step==Step::Main1);
    if i==197 {
       assert!(!has(&g,src,"FirstStrike"));
       let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
       g.submit(A,act).unwrap();settle(&mut g);
       assert!(g.obj(src).tapped && has(&g,src,"FirstStrike") && !has(&g,bear,"FirstStrike"));
    }
    if i==226 {
       let (x,y)=stats(&g,bear);
       until(&mut g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
       g.submit(A,Action::DeclareAttackers{attackers:vec![(bear,Target::Player(B))]}).unwrap();
       let count=g.battlefield.iter().filter(|&&o|g.obj(o).controller==A&&g.is_creature(o)).count() as i32;
       select(&mut g,target(foe));assert_eq!(stats(&g,bear),(x+count,y+count));
    }
    if i==206 {
       let equip=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(bear)]])).unwrap();
       g.submit(A,equip).unwrap();settle(&mut g);
    }
    if i==212{
       until(&mut g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
       g.submit(A,Action::DeclareAttackers{attackers:vec![(src,Target::Player(B))]}).unwrap();
       select(&mut g,target(foe));until(&mut g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
       assert!(g.clone().submit(B,Action::DeclareBlockers{blocks:vec![(foe,src),(metal,src)]}).is_err());
       g.submit(B,Action::DeclareBlockers{blocks:vec![(foe,src)]}).unwrap();
    }
    if matches!(i,206|210|211) {
       let blocker=if i==206{bear}else{src};
       let enemy=find(&g,"Runeclaw Bear",B).unwrap();
       until(&mut g,|s|s.turn==8 && matches!(s.pending(),Decision::DeclareAttackers{..}));
       g.submit(B,Action::DeclareAttackers{attackers:vec![(foe,Target::Player(A)),(metal,Target::Player(A)),(enemy,Target::Player(A))]}).unwrap();
       until(&mut g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
       for n in [2,3]{
          let a=Action::DeclareBlockers{blocks:[foe,metal,enemy].iter().take(n).map(|&id|(blocker,id)).collect()};
          assert_eq!(g.clone().submit(A,a).is_ok(),n==2||i==210);
       }
    }
 }
 if (109..=160).contains(&i) && i!=158 {
   until(&mut g,|s|s.turn==7 && s.step==Step::Main1);
   let before=g.clone();
   let src=src.unwrap();
   let actions=g.legal_actions_of_card(A,src);
   let want=match i{139|160=>metal,159=>foe,_=>bear};
   let mut act=actions.into_iter().filter(|a|matches!(a,Action::Activate{..})).max_by_key(|a|match a{
       Action::Activate{choices,..}=>usize::from(choices.targets.iter().flatten().any(|t|*t==target(want))),_=>0
   }).expect("activation missing");
   if i==123 { if let Action::Activate{choices,..}=&mut act {choices.sacrifice=vec![bear];} }
   g.submit(A,act).unwrap();settle(&mut g);
   let boost=|id,x,y|{let (p,t)=stats(&before,id); assert_eq!(stats(&g,id),(p+x,t+y));};
   match i {
      114|141=>{let n=if i==114{2}else{-1};boost(bear,n,n);assert!(!g.battlefield.contains(&src));}
      117=>assert!(g.obj(src).tapped),
      120|123|129|145=>boost(src,1,1),
      127=>boost(src,2,0),
      132=>assert!(g.battlefield.contains(&src)),
      135=>boost(src,2,2),
      139|160=>{assert!(!g.battlefield.contains(&src));assert!(!g.battlefield.contains(&metal));}
      143=>{assert_eq!(g.player(A).hand.len(),before.player(A).hand.len()+1);assert_eq!(g.battlefield.len(),before.battlefield.len()-1);}
      146=>{boost(bear,1,1);assert!(!g.battlefield.contains(&src));}
      151=>{assert!(has(&g,bear,"Flying"));assert!(!has(&g,foe,"Flying"));assert!(!g.battlefield.contains(&src));}
      153=>assert!(has(&g,src,"Trample")),
      159=>assert!(g.obj(src).tapped && g.obj(foe).tapped),
      _=>panic!("unknown activation")
   }
 }
 if (168..=182).contains(&i)||(190..=196).contains(&i){
   let src=src.unwrap();until(&mut g,|s|s.turn==if matches!(i,191|194){9}else{7} && s.step==Step::Main1);
   if !g.is_creature(src){
    let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{..})).expect("crew missing");
    g.submit(A,act).unwrap();settle(&mut g);
   }
   until(&mut g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
   let mut attackers=vec![(src,Target::Player(B))];
   if i==173{attackers.push((bear,Target::Player(B)))}
   let h=g.player(A).hand.len();
   let life=g.player(B).life;
   let (p,t)=stats(&g,src);
   let count=token(&g).len();
   if i==173 {std::sync::Arc::make_mut(&mut g.objects[friend.0 as usize]).tapped=true;}
   g.submit(A,Action::DeclareAttackers{attackers}).unwrap();
   let goal=match i{168=>target(g.player(A).graveyard[0]),169=>Target::Player(B),173=>target(friend),_=>target(foe)};
   select(&mut g,if i==194 {target(bear)} else {goal});
   match i{
     191|194=>{
       let copied=token(&g);assert_eq!(copied.len(),if i==191{2}else{4});
       assert!(copied.iter().all(|&o|g.obj(o).tapped&&g.obj(o).card.name==name));
     },
     168=>assert!(!g.player(A).exile.is_empty()),
     169=>assert_eq!(g.player(B).life,life-1),
     170|175=>assert_eq!(token(&g).len(),count+1),
     171=>assert!(!g.can_block(foe,src)),
     172=>assert_eq!(token(&g).len(),count+2),
     173=>assert!(!g.obj(friend).tapped),
     174|178=>assert!(g.obj(foe).tapped),
     176=>assert!(has(&g,src,"DoubleStrike")),
     177=>{assert!(has(&g,src,"Trample"));assert_eq!(stats(&g,src),(p+1,t+1));}
     182=>assert_eq!(stats(&g,src),(p+1,t+1)),
     _=>{}
   }
   for _ in 0..160{
      if g.step==Step::Main2{break;}
      match g.pending(){
         Decision::PickTargets{player,options,..} if options.contains(&target(bear))=>{g.submit(player,Action::PickTargets{targets:vec![target(bear)]}).unwrap();},
         _=>step(&mut g),
      }
   }
   assert_eq!(g.step,Step::Main2);
   
   match i{
      190=>assert_eq!(stats(&g,src),(p+1,t+1)),
      191=>assert_eq!(token(&g).len(),count+3),
      194=>assert_eq!(g.battlefield.iter().map(|&o|g.obj(o).counters.get(&mtg_engine::card::CounterKind::P1P1).copied().unwrap_or(0)).sum::<i32>(),5),
      196=>assert_eq!(g.player(A).hand.len(),h+1),
      _=>{}
   }
 }
}

fn secondary(initial:&Game,id:ObjectId,i:usize,bear:ObjectId,friend:ObjectId,foe:ObjectId){
 let mut g=initial.clone();
 let legal=|s:&Game|s.legal_actions_of_card(A,id).into_iter();
 let alt=|s:&Game|legal(s).find(|a|matches!(a,Action::Cast{choices,..} if choices.alt.is_some()));
 let activate=|s:&Game|legal(s).find(|a|matches!(a,Action::Activate{..}));
 match i {
  3|36=>{
    assert!(activate(&g).is_none());
    until(&mut g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
    g.submit(A,Action::DeclareAttackers{attackers:vec![(bear,Target::Player(B))]}).unwrap();
    until(&mut g,|s|matches!(s.pending(),Decision::DeclareBlockers{..}));
    let mut blocked=g.clone();
    blocked.submit(B,Action::DeclareBlockers{blocks:vec![(foe,bear)]}).unwrap();
    assert!(activate(&blocked).is_none());
    g.submit(B,Action::DeclareBlockers{blocks:vec![]}).unwrap();
    let mut a=activate(&g).unwrap();
    if let Action::Activate{choices,..}=&mut a {choices.cost_picks=vec![vec![bear]];}
    g.submit(A,a).unwrap();
    assert!(!g.battlefield.contains(&bear));
    select(&mut g,Target::Object(friend));
    let ninja=*g.battlefield.iter().find(|&&o|g.obj(o).card.name==g.obj(id).card.name).unwrap();
    assert!(g.obj(ninja).tapped);
    assert!(has(&g,friend,if i==3{"Indestructible"}else{"Deathtouch"}));
    until(&mut g,|s|s.step==Step::Main2);
    assert_eq!(g.player(B).life,20-stats(&g,ninja).0);
  }
  10=>{
    g.submit(A,alt(&g).unwrap()).unwrap();select(&mut g,Target::Object(bear));
    let blitz=*g.battlefield.last().unwrap();
    assert!(has(&g,blitz,"Haste"));
    assert_eq!(stats(&g,bear),(4,4));
    until(&mut g,|s|s.turn==6);
    assert!(!g.battlefield.contains(&blitz));assert_eq!(g.player(A).hand.len(),4);
  }
  26=>{
    g.submit(A,activate(&g).unwrap()).unwrap();
    let ex=g.player(A).exile[0];assert!(!g.legal_actions_of_card(A,ex).iter().any(|a|matches!(a,Action::Cast{..})));
    until(&mut g,|s|s.turn==7 && s.step==Step::Main1);
    let a=g.legal_actions_of_card(A,ex).into_iter().find(|a|matches!(a,Action::Cast{..})).unwrap();
    g.submit(A,a).unwrap();settle(&mut g);assert!(g.player(A).exile.is_empty());
  }
  48|50|64=>{
    // Both players may decline or pay the generic portion only.
    let a=legal(&g).find(|a|matches!(a,Action::Cast{choices,..} if choices.assist==Some(B))).unwrap();
    g.submit(A,a).unwrap();
    assert!(matches!(g.pending(),Decision::PickNumber{player:B,min:0,max:1,..}));
    for n in [0,1] {
      let mut fork=g.clone();fork.submit(B,Action::PickNumber{n}).unwrap();
      assert_eq!(fork.stack.len(),1);
      let land=*fork.battlefield.iter().find(|&&o|fork.obj(o).controller==B&&fork.obj(o).card.name=="Swamp").unwrap();
      assert_eq!(fork.obj(land).tapped,n==1);
    }
  }
  63|69=>{
    assert!(alt(&g).is_none());
    g.submit(A,Action::cast(g.player(A).hand[1],vec![])).unwrap();settle(&mut g);
    let a=alt(&g).unwrap();g.submit(A,a).unwrap();settle(&mut g);
    assert_eq!(g.battlefield.iter().filter(|&&o|g.obj(o).tapped).count(),if i==63{2}else{3});
  }
  74=>{
    g.submit(A,activate(&g).unwrap()).unwrap();
    until(&mut g,|s|matches!(s.pending(),Decision::PickCards{..}));
    let Decision::PickCards{options,..}=g.pending() else {panic!()};
    assert!(!options.is_empty()&&options.iter().all(|&o|g.mana_value_of(o)==1));
    g.submit(A,Action::PickCards{cards:vec![options[0]]}).unwrap();settle(&mut g);
    assert_eq!(g.player(A).hand.len(),4);
  }
  117|132|159|210|217=>{
    let a=legal(&g).find(|a|matches!(a,Action::Cast{choices,..} if choices.face_down)).unwrap();
    g.submit(A,a).unwrap();settle(&mut g);
    let down=*g.battlefield.last().unwrap();
    assert!(g.card_view(down).face_down);assert_eq!(stats(&g,down),(2,2));
    let a=g.legal_actions_of_card(A,down).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
    g.submit(A,a).unwrap();assert!(g.stack.is_empty()&&!g.card_view(down).face_down);
    assert_eq!(stats(&g,down),g.obj(id).card.pt.unwrap());
  }
  _=>{}
 }
}
pub(super) fn verify(db:&mut CardDb,p:&mtgb_sa::Printing){
 let chain=p.chain.unwrap();
 let i=chain.ops.last().unwrap().1 as usize;
 probe(db,p.name,i);
 match chain.target{
  "Dredge"=>super::branches105::verify(db,p),
  "Crew"=>super::batch81::crew(db,p),
  "Afflict"=>super::single166::paired_keyword(p),
  "Enlist"|"Provoke"=>super::events99::verify(db,p),
  "Mobilize"=>super::skills102::verify(db,p),
  "Fabricate"|"Modular"|"Unearth"|"Affinity"|"Equip"|"Splice"|"Myriad"|"Battle cry"|"Convoke"|"Prowess"|"Double team"|"Squad"|"Ripple"=>{},
 "Changeling"|"Wither"|"Devour"|"Riot"|"CARDNAME can't attack alone."|"Vanishing"|"Outlast"=>{},
  "Soulshift"|"Afterlife"=>super::batch85::verify(db,p),
  "Cycling"|"TypeCycling"|"Ninjutsu"|"Fear"|"Madness"|"Blitz"|"Flash"|"Landwalk"|"Foretell"|"Assist"|"Cascade"|"Surge"|"Flashback"|"Transmute"|"Suspend"|"Morph"|"Infect"|"Mentor"|"Exalted"|"Ward"=>{},
  _=>panic!("unknown keyword {}",chain.target)
 }
}
