//! Each path is an independently reviewed transition, never a snapshot from the worker.
use mtg_engine::{scenario,Action,Decision,Game,CardDb,Target,PlayerId,ObjectId,Step,Zone,card::CounterKind};
use mtgb_sa::Printing;
use serde_json::json;
use std::sync::OnceLock;
const A:PlayerId=PlayerId(0);
const B:PlayerId=PlayerId(1);
fn step(g:&mut Game){
 let (p,a)=scenario::default_answer(g).unwrap();
 g.submit(p,a).unwrap();
}
fn until(g:&mut Game,stop:impl Fn(&Game)->bool){
 for _ in 0..110 {if stop(g){return}step(g)}
 panic!("timeout {:?}",g.pending());
}
fn find(g:&Game,n:&str,p:PlayerId)->ObjectId{
 *g.battlefield.iter().find(|&&o|g.obj(o).controller==p&&g.obj(o).card.name==n).unwrap_or_else(||panic!("missing {n}"))
}
fn state(g:&Game,id:ObjectId)->(i32,i32,i32){
 let v=g.card_view(id);
 (v.power.unwrap_or_default(),v.toughness.unwrap_or_default(),g.obj(id).counters.get(&CounterKind::P1P1).copied().unwrap_or_default())
}
fn has(g:&Game,id:ObjectId,key:&str)->bool{
 g.characteristics(id).keywords.iter().any(|k|format!("{k:?}")==key)
}
fn check_resource(g:&Game, id:ObjectId, key:&str) {
 let mut run=g.clone();
 let seat=g.obj(id).controller;
 assert!(!g.is_creature(id) && g.obj(id).card.types.has(mtg_engine::card::CardType::Artifact));
 if g.obj(id).tapped {
    assert!(g.legal_mana_actions(seat,&|o|o==id).is_empty());
 }
 until(&mut run,|s|!s.obj(id).tapped && matches!(s.pending(),Decision::Priority{player} if player==seat)
   && s.stack.is_empty() && (key!="c_a_map_explore" || (s.step==Step::Main1 && s.active==seat)));
 if matches!(key,"c_a_treasure_sac"|"c_a_powerstone_mana"){
   let stone=key=="c_a_powerstone_mana";
   let actions=run.legal_mana_actions(seat,&|o|o==id);
   assert_eq!(actions.len(),if stone{1}else{5});
   let mut results=std::collections::HashSet::new();
   for act in actions{
     let mut paid=run.clone();
     paid.submit(seat,act).unwrap();
     assert!(paid.stack.is_empty());
     assert_eq!(paid.battlefield.contains(&id),stone);
     if stone {assert!(paid.obj(id).tapped)}
     let mut delta=paid.player(seat).pool.counts();
     for (v,prev) in delta.iter_mut().zip(run.player(seat).pool.counts()){*v-=prev;}
     assert_eq!(delta.iter().sum::<u32>(),1);
     assert_eq!(delta[5],u32::from(stone));
     assert!(results.insert(delta));
   }
   return
 }
 let mut act=run.legal_actions_of_card(seat,id).into_iter().find(|v|matches!(v,Action::Activate{..})).expect("resource activation");
 if key=="c_a_blood_draw"{
   let (pool,n)=run.cost_pick_pool(seat,&act,0).unwrap();
   assert_eq!(n,1);
   if let Action::Activate{choices,..}=&mut act{choices.discard.clear();choices.cost_picks=vec![vec![pool[0]]];}
 }
 let prev=run.clone();
 run.submit(seat,act).unwrap();
 assert!(!run.battlefield.contains(&id));
 assert_eq!(run.stack.len(),1);
 if key=="c_a_blood_draw"{assert_eq!(run.player(seat).hand.len()+1,prev.player(seat).hand.len());}
 if key=="c_a_lander_search"{
   until(&mut run,|s|matches!(s.pending(),Decision::PickCards{..}));
   let Decision::PickCards{options,..}=run.pending() else{unreachable!()};
   let card=options[0];
   run.submit(seat,Action::PickCards{cards:vec![card]}).unwrap();
   assert!(run.battlefield.iter().any(|&x|run.obj(x).moved_from==Some(card)&&run.obj(x).tapped));
 }else{
   until(&mut run,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{..}));
   let a=run.player(seat);let b=prev.player(seat);
   match key{
    "c_a_food_sac"=>assert_eq!(a.life,b.life+3),
    "c_a_blood_draw"|"c_a_map_explore"=>{
      assert_eq!(a.hand.len(),b.hand.len()+usize::from(key=="c_a_map_explore"));
      assert_eq!(b.library.len(),a.library.len()+1);
    }
    _=>panic!("unreviewed resource {key}"),
   }
 }
}
fn one(db:&mut CardDb,p:&Printing,path:&str,index:usize,probe:Option<usize>){
 let parts:Vec<_>=path.split(':').collect();
 let [ev,who,expected]=parts[..] else{panic!("bad path")};
 let effects:Vec<_>=expected.split(',').collect();
 if matches!(ev,"storm"|"rebound"|"opt"|"prevent"|"hand"|"lands"|"leaveyard"|"sacrifice"|"drain"|"sweep"){transition179(db,p,ev,who,expected);return;}
 if matches!(ev,"mode0"|"mode1"|"buy"|"retrace"|"jump"){variant178(db,p,ev,who,&effects);return;}
 if matches!(ev,"combatspell"|"flash"){timing178(db,p,ev,who,&effects);return;}
 let name=p.name;
 let energy_act=ev=="a"&&p.script.contains("Cost$ PayEnergy");
 let mut mine=vec!["Forest","Swamp","Island","Plains","Mountain"].repeat(3);
 mine.extend(["Gigantosaurus","Memnite","Runeclaw Bear","Bone Saw"]);
 let mut other=vec!["Ornithopter","Gigantosaurus","Memnite","Runeclaw Bear","Forest","Swamp","Island","Plains","Mountain"];
 if ev=="block"{other.push("Phyrexian Walker");}
 let aura=p.script.contains("K:Enchant:Creature");
 if name=="The Brute" {mine.extend(["Mountain","Mountain"]);}
 let hand=energy_act || aura || matches!(ev,"sp"|"e"|"land");
 if !hand {mine.push(name)}
 let helper=if aura || energy_act{name}else{match ev{
 "gain"=>"Module Gain","green"=>"Hornet Sting",
 "spirit"=>"Lantern Kami","rally"=>"Expedition Envoy","body"=>"Memnite","foreign"=>"Module Instant","deadart"=>"Module Kill",
 "sp"|"e"|"land"=>name,"dead"|"enemydead"|"d"=>"Module Kill","targeted"|"hurt"=>"Hornet Sting","second"|"twice"|"instant"=>"Module Instant","ench"|"enchant"=>"Module Rite",
 "art"|"artspell"=>"Module Relic","ally"|"enemy"|"opponent"=>"Memnite","l"=>"Swamp",_=>"Forest"}};
 let mut cards=vec![helper,"Module Relic","Forest","Forest"];
 if ev=="rally" || p.script.contains("ValidCard$ Card.Historic") || p.script.contains("TargetsValid$ Creature"){cards.push("Module Instant");}
 let scry_spell=ev=="sp" && effects.iter().any(|v|v.starts_with("scry"));
 if scry_spell {cards.push("Module Kill");}
 let deploy=effects.iter().find(|e|matches!(**e,"putbody"|"puttapped"|"putland")).map(|s|if *s=="putbody"{"Runeclaw Bear"}else{"Forest"});
 if deploy.is_some(){cards.push("Runeclaw Bear");}
 if aura{cards.extend(["Module Kill","Module Clear","Module Evict"]);}
 if effects.contains(&"untilgone") || ev=="threshold" || ev=="delirium" {cards.push("Module Kill");}
 if ev=="delirium"{cards.push("Module Exile");}
 if effects.contains(&"split"){cards.push("Module Instant");mine.push("Prodigal Sorcerer");}
 if ev=="discount"{cards.extend(["Divination","Module Instant","Runeclaw Bear"]);}
 let grave=match ev{"threshold"=>vec!["Forest";5],"delirium"=>vec!["Forest","Runeclaw Bear"],_=>vec![]};
 let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
 {"graveyard":grave,"battlefield":mine,"hand":cards,"library":vec!["Plains";22]},
 {"battlefield":other,"hand":[if aura && ev=="opponent"{"Memnite"}else{helper},"Forest",if ev=="threshold"{"Module Exile"}else{"Mountain"}],"library":vec!["Forest";22]}],
 "start":{"turn":5,"active":if effects.contains(&"blockextra")||!aura && matches!(ev,"enemy"|"opponent"|"second"|"upkeep"|"drawn"){1}else{0},"phase":"main1"}})).unwrap()).unwrap();
 let mut src=if hand {g.player(A).hand[0]}else{find(&g,name,A)};
 if effects.contains(&"blockextra"){until(&mut g,|s|matches!(s.pending(),Decision::Priority{player:A}));}
 if energy_act {
   let mut none=g.clone();
   none.submit(A,Action::cast(src,vec![])).unwrap();
   step(&mut none);step(&mut none);
   src=find(&none,name,A);
   assert!(!none.legal_actions_of_card(A,src).iter().any(|a|matches!(a,Action::Activate{..})));
   g=none;
   if p.script.contains("CombatDamage$ True"){
     until(&mut g,|s|s.turn>=7&&matches!(s.pending(),Decision::DeclareAttackers{..}));
     g.submit(A,Action::DeclareAttackers{attackers:vec![(src,Target::Player(B))]}).unwrap();
     until(&mut g,|s|!s.stack.is_empty());
   }
   until(&mut g,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{player:A}));
 }
 let obj=match who{"h"=>find(&g,"Gigantosaurus",A),"f"=>find(&g,"Gigantosaurus",A),"r"=>find(&g,"Bone Saw",A),"m"=>find(&g,"Memnite",B),"x"=>find(&g,"Gigantosaurus",B),"l"=>find(&g,"Forest",B),_=>src};
 let target=if who=="b"{Target::Player(B)}else{Target::Object(obj)};
 if effects.contains(&"large"){
    assert!(g.check_action(A,&Action::cast(src,vec![Target::Object(find(&g,"Memnite",B))])).is_err());
 }
 if effects.contains(&"tappedonly") || effects.contains(&"steal"){
    if effects.contains(&"tappedonly"){assert!(g.check_action(A,&Action::cast(src,vec![target])).is_err());}
    std::sync::Arc::make_mut(&mut g.objects[obj.0 as usize]).tapped=true;
 }
 if scry_spell && (matches!(who,"x"|"m"|"l"|"f") || p.script.contains("ValidTgts$ Any ")){
    // Destroy the only target in response. No part of the spell, including scry, resolves.
    let mut cancelled=g.clone();
    let victim=if who=="b"{find(&g,"Gigantosaurus",B)}else{obj};
    let aim=vec![Target::Object(victim)];
    cancelled.submit(A,Action::cast(src,aim.clone())).unwrap();
    let kill=*g.player(A).hand.last().unwrap();
    cancelled.submit(A,Action::cast(kill,aim)).unwrap();
    for _ in 0..4 {
        assert!(matches!(cancelled.pending(),Decision::Priority{..}));
        step(&mut cancelled);
    }
    assert!(!cancelled.battlefield.contains(&victim) && cancelled.stack.is_empty());
    assert!(matches!(cancelled.pending(),Decision::Priority{..}));
    assert_eq!(cancelled.player(A).library,g.player(A).library);
 }
 if (effects.contains(&"freeze")&&!effects.contains(&"tap")) || (ev!="blocked" && effects.contains(&"untap"))||p.script.contains("Creature.tapped")&&effects.contains(&"destroy"){
  std::sync::Arc::make_mut(&mut g.objects[obj.0 as usize]).tapped=true;
 }
 if effects.contains(&"sleep"){
    let mut skip=g.clone();
    until(&mut skip,|s|s.turn==7&&s.step==Step::Main1);
    assert!(skip.obj(src).tapped);
    if name=="Deep-Slumber Titan"{
       let mut entry=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[{"hand":[name],"battlefield":vec!["Mountain";8]},{}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
       entry.submit(A,Action::cast(entry.player(A).hand[0],vec![])).unwrap();
       step(&mut entry);step(&mut entry);
       assert!(entry.obj(find(&entry,name,A)).tapped);
    }
 }
 let host=find(&g,"Gigantosaurus",if effects.contains(&"control")||effects.contains(&"vow")||ev=="host"{B}else{A});
 let mut src=src;
 if aura{
   let prev=g.clone();
   let illegal=Action::cast(src,vec![Target::Object(find(&g,"Forest",A))]);
   assert!(g.check_action(A,&illegal).is_err());
   if p.script.contains("K:Enchant:Creature.YouCtrl"){
     assert!(g.check_action(A,&Action::cast(src,vec![Target::Object(find(&g,"Gigantosaurus",B))])).is_err());
   }
   g.submit(A,Action::cast(src,vec![Target::Object(host)])).unwrap();
   step(&mut g);step(&mut g);
   src=find(&g,name,A);
   assert_eq!(g.obj(src).attached_to,Some(host));
   let affected=|g:&Game,active:bool|{
      for s in &effects{
        if let Some(k)=s.strip_prefix("give"){assert_eq!(has(g,host,k),active,"{k}")}
        if let Some(k)=s.strip_prefix("stat"){
          let (x,y,c)=state(&prev,host);let (u,v)=k.split_once('/').unwrap();
          let f=i32::from(active);
          assert_eq!(state(g,host),(x+u.parse::<i32>().unwrap()*f,y+v.parse::<i32>().unwrap()*f,c));
        }
        if *s=="control"{assert_eq!(g.obj(host).controller,if active{A}else{B});}
      }
   };
   affected(&g,true);
   if ev=="a"{until(&mut g,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{player}if player==A));}
   let mut removed=g.clone();
   if name=="Cartouche of Ambition" {
     let victim=find(&removed,"Gigantosaurus",B);
     until(&mut removed,|s|matches!(s.pending(),Decision::PickTargets{..}));
     removed.submit(A,Action::PickTargets{targets:vec![Target::Object(victim)]}).unwrap();
   }
   until(&mut removed,|g|g.stack.is_empty()&&matches!(g.pending(),Decision::Priority{player}if player==A));
   let mut host_left=removed.clone();
   // The host can leave even with shroud. The Aura then goes to the graveyard as a state-based action.
   let clear=host_left.player(A).hand.iter().copied().find(|&x|host_left.obj(x).card.name=="Module Clear").unwrap();
   host_left.submit(A,Action::cast(clear,vec![])).unwrap();
   step(&mut host_left);step(&mut host_left);
   assert_eq!(host_left.battlefield.contains(&host),effects.contains(&"umbra"));
   assert!(!host_left.battlefield.contains(&src));
   if effects.contains(&"umbra"){
     affected(&host_left,false);
     let mut exile=g.clone();
     evict(&mut exile,host);
     assert!(!exile.battlefield.contains(&host)&&!exile.battlefield.contains(&src));
   }
   assert_eq!(host_left.obj(host_left.obj(src).moved_to.unwrap()).zone,Zone::Graveyard);
   let remove=Action::cast(*removed.player(A).hand.iter().find(|&&x|removed.obj(x).card.name=="Module Kill").unwrap(),vec![Target::Object(src)]);
   removed.submit(A,remove).unwrap();step(&mut removed);step(&mut removed);
   assert!(!removed.battlefield.contains(&src));
   affected(&removed,false);
   if effects.contains(&"lock"){
     for (s,expected) in [(&mut g.clone(),true),(&mut removed.clone(),false)]{
       std::sync::Arc::make_mut(&mut s.objects[host.0 as usize]).tapped=true;
       until(s,|s|s.turn>=7&&s.step==Step::Main1);
       assert_eq!(s.obj(host).tapped,expected);
     }
   }
   if effects.contains(&"vow"){
      for (mut duel,ok) in [(g.clone(),false),(removed.clone(),true)]{
        until(&mut duel,|s|s.active==B&&matches!(s.pending(),Decision::DeclareAttackers{..}));
        assert_eq!(duel.submit(B,Action::DeclareAttackers{attackers:vec![(host,Target::Player(A))]}).is_ok(),ok);
      }
   }
   if ev=="static"{return;}
   if ev=="host"{
     let mut exile=g.clone();
     evict(&mut exile,host);
     assert_eq!(!exile.stack.is_empty(),p.name=="Valor of the Worthy");
     let id=*g.player(A).hand.iter().find(|&&i|g.obj(i).def.name=="Module Kill").unwrap();
     g.submit(A,Action::cast(id,vec![Target::Object(host)])).unwrap();
     step(&mut g);step(&mut g);
     assert!(!g.battlefield.contains(&host)&&!g.battlefield.contains(&src));
   }
   if ev=="lost"{g=removed;}
   if ev=="opponent"{until(&mut g,|s|s.active==B&&s.step==Step::Main1&&matches!(s.pending(),Decision::Priority{player:B}));}
   if ev=="dead"{let kill=g.player(A).hand.iter().position(|&id|g.obj(id).card.name=="Module Kill").unwrap();let id=g.player(A).hand[kill];g.submit(A,Action::cast(id,vec![Target::Object(find(&g,"Runeclaw Bear",A))])).unwrap();step(&mut g);step(&mut g);}
 }
 let mut below=0;
 match ev{
 "aura"|"lost"|"host"=>{},
 "dead" if aura=>{},
 "swing"|"own"|"threshold"|"delirium"|"discount"=>{condition_case(&mut g,ev,obj,&effects);return},
 "a"=>{
  let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{index:i,choices,..} if *i==index&&if who=="s"||aura{choices.targets.iter().flatten().next().is_none()}else{choices.targets.iter().flatten().any(|t|*t==target)})).expect("legal activation");
  let cost=p.script.lines().filter(|s|s.starts_with("A:AB$")&&!s.starts_with("A:AB$ Mana ")).nth(index).unwrap().split("Cost$ ").nth(1).unwrap().split(" |").next().unwrap();
  if cost.split_whitespace().any(|x|x=="T"){
   let mut tapped=g.clone();
   std::sync::Arc::make_mut(&mut tapped.objects[src.0 as usize]).tapped=true;
   assert!(tapped.check_action(A,&act).is_err());
  }
  if cost.split_whitespace().any(|s|matches!(s,"G"|"B"|"W"|"U"|"R")||s.parse::<usize>().is_ok_and(|n|n>0)){
   let mut short=g.clone();
   for &o in &g.battlefield {if o!=src{std::sync::Arc::make_mut(&mut short.objects[o.0 as usize]).tapped=true;}}
   assert!(short.check_action(A,&act).is_err(),"unpaid");
  }
  let life=g.player(A).life;
  let energy=CounterKind::Named("ENERGY".into());
  let old=g.player_counter(A,&energy);
  if effects.contains(&"blockextra"){blocks178(&g,obj,false);}
  g.submit(A,act).unwrap();
  if energy_act{assert_eq!(old-g.player_counter(A,&energy),if cost.contains("PayEnergy<2>"){2}else{1});}
  if cost.contains("PayLife<2>"){assert_eq!(life-2,g.player(A).life)}
  if cost.contains("Sac<1/CARDNAME>"){assert!(!g.battlefield.contains(&src))}
  else if cost.split_whitespace().any(|x|x=="T"){assert!(g.obj(src).tapped)}
 },
 "block"|"wing"=>{
  until(&mut g,|g|g.active==B && matches!(g.pending(),Decision::DeclareAttackers{..}));
  let attacker=find(&g,if ev=="wing"{"Ornithopter"}else{"Phyrexian Walker"},B);
  if ev=="wing"{
   let mut ground=g.clone();
   let id=find(&ground,"Memnite",B);
   ground.submit(B,Action::DeclareAttackers{attackers:vec![(id,Target::Player(A))]}).unwrap();
   until(&mut ground,|g|matches!(g.pending(),Decision::DeclareBlockers{..}));
   ground.submit(A,Action::DeclareBlockers{blocks:vec![(src,id)]}).unwrap();
   assert!(ground.stack.is_empty());
  }
  g.submit(B,Action::DeclareAttackers{attackers:vec![(attacker,Target::Player(A))]}).unwrap();
  until(&mut g,|g|matches!(g.pending(),Decision::DeclareBlockers{..}));
  g.submit(A,Action::DeclareBlockers{blocks:vec![(src,attacker)]}).unwrap();
 },
 "attack"|"hit"|"blocked"=>{
  until(&mut g,|g|matches!(g.pending(),Decision::DeclareAttackers{..}));
  let attacker=if p.script.contains("ValidCard$ Creature.YouCtrl"){find(&g,"Runeclaw Bear",A)}else{src};
  let mut attackers=vec![(attacker,Target::Player(B))];
  if effects[0].starts_with("other")||effects[0]=="allFirstStrike"{attackers.push((find(&g,"Gigantosaurus",A),Target::Player(B)));}
  if let Some(n)=effects[0].strip_prefix("spend"){
    let amount=n.parse::<i32>().unwrap();
    assert_eq!(g.player_counter(A,&CounterKind::Named("ENERGY".into())),0);
    let mut short=g.clone();
    short.submit(A,Action::DeclareAttackers{attackers:attackers.clone()}).unwrap();
    until(&mut short,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{..}));
    assert_eq!(state(&short,src),state(&g,src));
    assert_eq!(short.battlefield.len(),g.battlefield.len());
    g.players[0].counters.insert(CounterKind::Named("ENERGY".into()),amount);
  }
  g.submit(A,Action::DeclareAttackers{attackers}).unwrap();
  if ev=="blocked"{until(&mut g,|g|matches!(g.pending(),Decision::DeclareBlockers{..}));let blocker=find(&g,"Ornithopter",B);g.submit(B,Action::DeclareBlockers{blocks:vec![(blocker,src)]}).unwrap();}
 },
 "combat"|"otherdraw"|"end"|"upkeep"|"oppup"|"drawn"=>{
  until(&mut g,|g|!g.stack.is_empty()||matches!(g.pending(),Decision::PickTargets{..})||!matches!(g.pending(),Decision::Priority{..}|Decision::DeclareAttackers{..}|Decision::DeclareBlockers{..})&&g.step==Step::Upkeep);
 },
 "mana" if effects.contains(&"base")||effects.contains(&"charge")=>{vivid(db,p);return},
 "mana"=>{
  let (symbols,all)=effects[0].strip_suffix(".all").map_or((effects[0],false),|s|(s,true));
  let mut wanted=std::collections::HashSet::new();
  let mut amounts=[0_u32;6];
  for c in symbols.chars(){
    if !all {amounts=[0;6];}
    amounts["WUBRGC".find(c).unwrap()]+=1;
    if !all{assert!(wanted.insert(amounts));}
  }
  if all{wanted.insert(amounts);}
  let actions=g.legal_mana_actions(A,&|o|o==src);
  for act in actions{
    let mut clone=g.clone();
    clone.submit(A,act).unwrap();
    assert!(clone.obj(src).tapped && clone.stack.is_empty());
    assert_eq!(clone.player(A).life,g.player(A).life-i32::from(effects.contains(&"lose1")));
    if effects.contains(&"normal")||effects.contains(&"skip"){
      if !wanted.contains(&clone.player(A).pool.counts()){continue}
      let mut next=clone.clone();
      until(&mut next,|s|s.turn==7&&s.step==Step::Main1);
      assert_eq!(next.obj(src).tapped,effects.contains(&"skip"));
      until(&mut next,|s|s.turn==9&&s.step==Step::Main1);
      assert!(!next.obj(src).tapped);
    }
    assert!(wanted.remove(&clone.player(A).pool.counts()));
    assert!(clone.legal_mana_actions(A,&|o|o==src).is_empty());
  }
  assert!(wanted.is_empty(),"missing mana {wanted:?}");
  return
 },
 "land"|"l"=>{let act=g.legal_actions_of_card(A,g.player(A).hand[0]).into_iter().find(|x|matches!(x,Action::PlayLand{..})).unwrap();g.submit(A,act).unwrap();},
 _=>{
  if ev=="second"{until(&mut g,|g|g.active==A && g.step==Step::Main1 && matches!(g.pending(),Decision::Priority{..}));assert!(g.stack.is_empty());}
  if ev=="twice"{g.submit(A,Action::cast(g.player(A).hand[1],vec![])).unwrap();assert_eq!(g.stack.len(),1);step(&mut g);step(&mut g);assert!(g.stack.is_empty());}
  if ev=="foreign"{
    let mut mine=g.clone();
    mine.submit(A,Action::cast(mine.player(A).hand[0],vec![])).unwrap();
    assert_eq!(mine.stack.len(),1);
    until(&mut g,|g|g.active==B && g.step==Step::Main1 && matches!(g.pending(),Decision::Priority{player} if player==A));
  }
  if matches!(ev,"spirit"|"rally"|"body")||p.script.contains("ValidCard$ Card.Historic")||p.script.contains("TargetsValid$ Creature"){
    let mut unrelated=g.clone();
    let id=unrelated.player(A).hand[if ev=="spirit"||ev=="body"{1}else{4}];
    unrelated.submit(A,Action::cast(id,vec![])).unwrap();
    assert_eq!(unrelated.stack.len(),1);
    step(&mut unrelated);step(&mut unrelated);
    assert!(unrelated.stack.is_empty());
  }
  let actor=if matches!(ev,"enemy"|"opponent"){B}else{A};
  let targets=match ev{
  "deadart"=>vec![Target::Object(find(&g,"Bone Saw",A))],
  "sp" if who!="s"=>vec![target],
  "targeted" if who=="f"=>vec![target],
  "green"=>vec![Target::Object(find(&g,"Gigantosaurus",A))],
  "d"|"targeted"|"hurt"=>vec![Target::Object(src)],
  "dead"|"enemydead"=>vec![Target::Object(find(&g,"Runeclaw Bear",if ev=="dead"{A}else{B}))],
  _=>vec![]};
  g.submit(actor,Action::cast(g.player(actor).hand[0],targets)).unwrap();
  if matches!(ev,"green"|"targeted"|"twice"|"artspell"|"instant"|"enchant"|"opponent"|"body"|"spirit"|"foreign"){below=1}
  else if ev!="sp" {step(&mut g);step(&mut g);}
 }
 }
 if effects.contains(&"split"){test_split(&mut g);}
 if ev=="hit"{until(&mut g,|g|!g.stack.is_empty()||matches!(g.pending(),Decision::PickTargets{..}));assert!(g.player(B).life<20);}
 assert!(g.stack.len()>below||!matches!(g.pending(),Decision::Priority{..}),"missing event {ev}");
 if ev=="land" {assert_eq!(g.obj(find(&g,name,A)).tapped,p.script.contains("enters tapped"));}
 let obj=if ev=="attack" && effects.contains(&"add1") && p.script.contains("Alone$ True"){find(&g,"Runeclaw Bear",A)}else if matches!(ev,"land"|"e")&&who=="s"{find(&g,name,A)}else{obj};
 if effects.contains(&"untilgone"){
    if let Decision::PickTargets{player,options,..}=g.pending(){
        assert!(options.contains(&target));
        assert!(!options.contains(&Target::Object(find(&g,"Memnite",A))));
        g.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
    }
    assert!(matches!(g.pending(),Decision::Priority{..}));
    let permanent=find(&g,name,A);
    let mut gone=g.clone();
    kill(&mut gone,permanent);
    until(&mut gone,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{..}));
    assert!(gone.battlefield.contains(&obj));
 }
 let before=g.clone();
 if let Some(n)=probe {
   scry_boundaries(&before,n,below,&effects);
   return;
 }
 let mut arranged=false;
 for _ in 0..45{
  match g.pending(){
   Decision::Priority{..} if g.stack.len()==below=>break,
   Decision::Arrange{player:A,cards,purpose,piles,..}=>{
     use mtg_engine::decision::{Pile,Purpose};
     assert!(!arranged);arranged=true;
     let grave=effects.contains(&"surveil1")||effects.contains(&"surveil2");
     assert_eq!(purpose,if grave{Purpose::Surveil}else{Purpose::Scry});
     assert_eq!(piles,[Pile::LibraryTop,if grave{Pile::Graveyard}else{Pile::LibraryBottom}]);
     let count=if effects.contains(&"scry2")||effects.contains(&"surveil2"){2}else{1};
     let drawn=usize::from(effects.first()==Some(&"draw1"));
     assert_eq!(cards,before.player(A).library.iter().rev().skip(drawn).take(count).copied().collect::<Vec<_>>());
     if drawn==1 {assert_eq!(g.player(A).hand.len(),before.player(A).hand.len()+1);}
     if effects.contains(&"afterdraw1"){assert_eq!(g.player(A).hand,before.player(A).hand);}
     if count==2 && !grave {
       let mut split=g.clone();
       split.submit(A,Action::Arrange{piles:vec![vec![cards[1]],vec![cards[0]]]}).unwrap();
       if effects[0]=="scry2" && effects.iter().any(|e|e.starts_with("draw")) {
         assert!(split.player(A).hand.contains(&split.obj(cards[1]).moved_to.unwrap()));
       }else{assert_eq!(split.player(A).library.last(),Some(&cards[1]));}
       assert_eq!(split.player(A).library.first(),Some(&cards[0]));
     }
     let mut other=g.clone();
     other.submit(A,Action::Arrange{piles:vec![vec![],cards.clone()]}).unwrap();
     if grave{assert!(other.obj(cards[0]).moved_to.is_some_and(|o|other.obj(o).zone==Zone::Graveyard));}
     else{assert!(other.player(A).library[..count].contains(&cards[0]));}
     g.submit(A,Action::Arrange{piles:vec![cards,vec![]]}).unwrap();
   }
   Decision::PickCards{player:A,options,purpose:mtg_engine::decision::Purpose::AuraHost,..} if effects.contains(&"reattach")=>{
     let newhost=find(&g,"Runeclaw Bear",A);
     assert!(options.contains(&newhost)&&!options.contains(&host));
     assert!(g.clone().submit(A,Action::PickCards{cards:vec![host]}).is_err());
     g.submit(A,Action::PickCards{cards:vec![newhost]}).unwrap();
   }
   Decision::PickOptions{player:A,purpose:mtg_engine::decision::Purpose::PayCost,..} if effects[0].starts_with("spend")=>{
     let mut decline=g.clone();
     decline.submit(A,Action::PickOptions{picks:vec![1]}).unwrap();
     until(&mut decline,|d|d.stack.is_empty()&&matches!(d.pending(),Decision::Priority{..}));
     assert_eq!(state(&decline,src),state(&before,src));
     assert_eq!(decline.battlefield.len(),before.battlefield.len());
     assert_eq!(decline.player_counter(A,&CounterKind::Named("ENERGY".into())),before.player_counter(A,&CounterKind::Named("ENERGY".into())));
     g.submit(A,Action::PickOptions{picks:vec![0]}).unwrap();
   }
   Decision::PickCards{player:A,options,..} if deploy.is_some()=>{
      let n=deploy.unwrap();
      assert!(options.iter().all(|&id|g.obj(id).card.name==n));
      if p.script.contains("Optional$ True"){
        let mut no=g.clone();
        no.submit(A,Action::PickCards{cards:vec![]}).unwrap();
        assert_eq!(no.player(A).hand,before.player(A).hand);
      }
      g.submit(A,Action::PickCards{cards:vec![options[0]]}).unwrap();
   }
   Decision::PickTargets{player,options,..}=>{
    assert!(options.contains(&target),"{target:?} not in {options:?}");
    g.submit(player,Action::PickTargets{targets:vec![target]}).unwrap();
   }
   Decision::PickOptions{player,purpose:mtg_engine::decision::Purpose::Optional,..}=>{g.submit(player,Action::PickOptions{picks:vec![0]}).unwrap();}
   _=>step(&mut g)
  }
 }
 assert_eq!(g.stack.len(),below);
 assert!(matches!(g.pending(),Decision::Priority{..}));
 for seat in [A,B] {
  let delta=|prefix:&str|effects.iter().filter_map(|s|s.strip_prefix(prefix)?.strip_prefix(if seat==B{"B"}else{""})?.parse::<i32>().ok()).sum::<i32>();
  let old=before.player(seat);let new=g.player(seat);
  assert_eq!(new.life-old.life,delta("life")-delta("lose"),"life {seat:?}");
  let draws=delta("draw")+delta("afterdraw");
  assert_eq!(old.library.len() as i32-new.library.len() as i32,draws+delta("mill")-i32::from(seat==A && effects.iter().any(|e|matches!(*e,"deadtop"|"deadshuffle"|"shuffle"|"totop")))-i32::from(seat==B&&effects.contains(&"foetop")),"library");
  let empty=effects.contains(&if seat==A{"empty"}else{"emptyB"});
  if empty{assert!(old.hand.iter().all(|&x|g.obj(x).moved_to.is_some_and(|y|g.obj(y).zone==Zone::Graveyard)));}
  assert_eq!(new.hand.len() as i32-old.hand.len() as i32,draws-delta("drop")-if empty{old.hand.len() as i32}else{0}+i32::from(seat==B&&effects.contains(&"backhand"))-i32::from(deploy.is_some()&&seat==A)+i32::from(seat==A&&effects.contains(&"return"))+i32::from(effects.contains(&"bounce")&&seat==before.obj(obj).owner),"hand");
  if delta("mill")+delta("drop")>0{assert_eq!(new.graveyard.len() as i32-old.graveyard.len() as i32,delta("mill")+delta("drop")+i32::from(ev=="sp"&&seat==A));}
 }
 let mut temp=false;
 for effect in effects.iter().copied(){
  match effect{
   "scry1"|"scry2"|"surveil1"|"surveil2"=>assert!(arranged),
   "selfsac"=>assert_eq!(g.obj(g.obj(src).moved_to.unwrap()).zone,Zone::Graveyard),
   "twolimit"=>{
    let mut again=g.clone();
    let activate=|s:&Game|s.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{..}));
    let second=activate(&again).unwrap();
    again.submit(A,second.clone()).unwrap();
    step(&mut again);step(&mut again);
    let (x,y,n)=state(&before,src);
    assert_eq!(state(&again,src),(x+2,y,n));
    assert!(activate(&again).is_none()&&again.check_action(A,&second).is_err());
    until(&mut again,|s|s.active==B&&s.step==Step::Main1&&matches!(s.pending(),Decision::Priority{player}if player==A));
    assert!(activate(&again).is_some());
   }
   "large"|"tappedonly"=>assert!(!g.battlefield.contains(&obj)),
   "foetop"=>assert_eq!(g.player(B).library.last().copied(),g.obj(obj).moved_to),
   "afterdraw1"=>assert!(g.player(A).hand.contains(&g.obj(*before.player(A).library.last().unwrap()).moved_to.unwrap())),
   "steal"=>{
     assert_eq!(g.obj(obj).controller,A);
     assert!(!g.obj(obj).tapped && has(&g,obj,"Haste"));
     let mut next=g.clone();
     until(&mut next,|s|s.turn>g.turn);
     assert_eq!(next.obj(obj).controller,B);
     assert!(!has(&next,obj,"Haste"));
   }
   "shrinkall"=>{
     for seat in [A,B]{
        let big=find(&before,"Gigantosaurus",seat);
        let small=find(&before,"Memnite",seat);
        assert_eq!(state(&g,big),(8,8,0));
        assert!(!g.battlefield.contains(&small));
        let mut next=g.clone();
        until(&mut next,|s|s.turn>g.turn);
        assert_eq!(state(&next,big),state(&before,big));
     }
   }
   "blockextra"=>blocks178(&g,obj,true),
   "sleep"=>assert!(!g.obj(src).tapped),
   "sacfoe"=>{assert_eq!(g.player(B).graveyard.len(),1);assert!(before.is_creature(*before.battlefield.iter().find(|&&id|before.obj(id).controller==B&&!g.battlefield.contains(&id)).unwrap()));}
   "stun2"|"stun3"=>{
     let stun=CounterKind::Named("STUN".into());
     let mut next=g.clone();
     let count=if effect=="stun2"{2}else{3};
     for i in 0..=count+1{
       if i>0 {until(&mut next,|s|s.turn==4+2*i&&s.step==Step::Main1);}
       assert_eq!(next.obj(obj).tapped,i<=count);
       assert_eq!(next.obj(obj).counters.get(&stun).copied().unwrap_or(0),(count as i32-i as i32).max(0));
     }
   }
   "stun1"=>{
     let stun=CounterKind::Named("STUN".into());
     assert_eq!(g.obj(obj).counters.get(&stun),Some(&1));
     let mut next=g.clone();
     until(&mut next,|g|g.active==B&&g.step==Step::Main1);
     assert!(next.obj(obj).tapped);
     assert_eq!(next.obj(obj).counters.get(&stun).copied().unwrap_or(0),0);
     until(&mut next,|g|g.turn>=8&&g.active==B&&g.step==Step::Main1);
     assert!(!next.obj(obj).tapped);
   }
   s if s.starts_with("pool")=>{
     let colors=&s[4..];
     let after=g.player(A).pool.counts();
     let old=before.player(A).pool.counts();
     for (i,c) in "WUBRGC".chars().enumerate(){assert_eq!(after[i]-old[i],colors.matches(c).count() as u32);}
   }
   s if s.starts_with("energy")=>{
     let energy=CounterKind::Named("ENERGY".into());
     assert_eq!(g.player_counter(A,&energy)-before.player_counter(A,&energy),s[6..].parse::<i32>().unwrap());
   }
   "lock"|"control"=>assert!(aura),
   s if s.starts_with("stat")||s.starts_with("give")=>assert!(aura),
   "deadtop"|"deadshuffle"|"deadexile"|"shuffle"|"totop"=>{
      let mut moved=g.obj(src).moved_to.unwrap();
      if ev=="d"{assert_eq!(before.obj(moved).zone,Zone::Graveyard);moved=g.obj(moved).moved_to.unwrap();}
      if effect=="deadexile"{assert_eq!(g.obj(moved).zone,Zone::Exile);}
      else{
       assert_eq!(g.obj(moved).zone,Zone::Library);
       assert!(g.player(A).library.contains(&moved));
       if effect.ends_with("top"){assert_eq!(g.player(A).library.last(),Some(&moved));}
       else{assert_ne!(g.player(A).library.iter().filter(|&&id|id!=moved).copied().collect::<Vec<_>>(),before.player(A).library);}
      }
   }
   "freeze"|"skip"=>{
     let mut next=g.clone();
     let owner=if effect=="freeze"{B}else{A};
     let id=if owner==B{obj}else{src};
     let turn=g.turn+if owner==B{1}else{2};
     assert!(g.obj(id).tapped);
     until(&mut next,|g|g.turn==turn&&g.step==Step::Main1);
     assert!(next.obj(id).tapped);
     until(&mut next,|g|g.turn==turn+2&&g.step==Step::Main1);
     assert!(!next.obj(id).tapped);
   }
   "putland"|"putbody"|"puttapped"=>{
     let ids:Vec<_>=before.player(A).hand.iter().filter_map(|&o|g.obj(o).moved_to).collect();
     assert_eq!(ids.len(),1);
     assert!(g.battlefield.contains(&ids[0]));
     assert_eq!(g.obj(ids[0]).card.name,deploy.unwrap());
     assert_eq!(g.obj(ids[0]).tapped,effect=="puttapped");
   }
   "return"=>{
     let mut moved=g.obj(src).moved_to.unwrap();
     if ev=="lost"{assert_eq!(before.obj(moved).zone,Zone::Graveyard);moved=g.obj(moved).moved_to.unwrap();}
     assert_eq!(g.obj(moved).zone,Zone::Hand);
     assert!(g.player(A).hand.contains(&moved));
   }
   "taphost"=>assert!(g.obj(host).tapped),
   "exile"|"destroy"|"bounce"|"blink"=>{let new=g.obj(obj).moved_to.unwrap_or_else(||panic!("did not move {obj:?}: {name}"));assert_ne!(obj,new);let new=if effect=="blink"{g.obj(new).moved_to.unwrap()}else{new};assert_eq!(g.obj(new).zone,match effect{"exile"=>Zone::Exile,"destroy"=>Zone::Graveyard,"bounce"=>Zone::Hand,_=>Zone::Battlefield});}
   "tap"|"untap"=>{assert_ne!(g.obj(obj).tapped,before.obj(obj).tapped);assert_eq!(g.obj(obj).tapped,effect=="tap");}
   _ if effect.starts_with("team")||effect.starts_with("foes")=>{
    let side=if effect.starts_with("team"){A}else{B};
    for seat in [A,B]{
     for card in ["Runeclaw Bear","Gigantosaurus"]{
      let id=find(&before,card,seat);let (x,y,c)=state(&before,id);
      if effect[4..].starts_with(char::is_uppercase){
       assert_eq!(has(&g,id,&effect[4..]),seat==side);
      }else{
       let (dx,dy)=effect[4..].split_once('/').unwrap();
       let k=i32::from(seat==side);
       assert_eq!(state(&g,id),(x+k*dx.parse::<i32>().unwrap(),y+k*dy.parse::<i32>().unwrap(),c));
      }
     }
    }
    temp=true;
   }
   _ if effect.starts_with("tk")=>{
    let mut parts=effect[2..].split('.');
    let count=parts.next().unwrap().parse::<usize>().unwrap();
    let key=parts.next().unwrap();
    let mode=parts.next();
    assert!(matches!(mode,None|Some("both"|"opp"|"tap")));
    let spec=p.token.as_ref().unwrap();
    assert_eq!(spec.key,key);
    let token_name=spec.script.lines().next().unwrap().strip_prefix("Name:").unwrap();
    for seat in [A,B]{
      let want=if mode==Some("both") || (seat==B)==(mode==Some("opp")){count}else{0};
      let made:Vec<_>=g.battlefield.iter().copied().filter(|&o|g.obj(o).controller==seat && g.obj(o).token && !before.battlefield.contains(&o)).collect();
      assert_eq!(made.len(),want,"tokens {seat:?}");
      for id in made{
        assert_eq!(g.obj(id).owner,seat);
        assert_eq!(g.obj(id).card.name,token_name);
        assert_eq!(g.obj(id).tapped,mode==Some("tap"));
        if !spec.script.contains("\nPT:"){check_resource(&g,id,key);}
        if let Some(pt)=spec.script.lines().find_map(|l|l.strip_prefix("PT:")){
          let (x,y)=pt.split_once('/').unwrap();
          assert_eq!(state(&g,id),(x.parse().unwrap(),y.parse().unwrap(),0));
        }
      }
    }
   }
   "minus1"=>{let (x,y,c)=state(&before,obj);assert_eq!(state(&g,obj),(x-1,y-1,c));assert_eq!(g.obj(obj).counters.get(&CounterKind::M1M1),Some(&1));}
   "regen"=>{assert_eq!(before.obj(obj).regen_shields,0);assert_eq!(g.obj(obj).regen_shields,1);
     if aura{let mut branch=g.clone();kill(&mut branch,obj);assert!(branch.battlefield.contains(&obj)&&branch.obj(obj).tapped&&branch.obj(obj).regen_shields==0);}
   }
   "backhand"|"backmine"|"backplus"=>{
      let id=g.obj(g.obj(host).moved_to.unwrap()).moved_to.unwrap();
      if effect=="backhand"{assert!(g.player(B).hand.contains(&id))}
      else{assert!(g.battlefield.contains(&id)&&g.obj(id).controller==A&&g.obj(id).owner==B);assert_eq!(state(&g,id).2,i32::from(effect=="backplus"));}
   }
   "reattach"=>{
     let id=find(&g,name,A);
     let newhost=find(&g,"Runeclaw Bear",A);
     assert_eq!(g.obj(id).attached_to,Some(newhost));assert_eq!(state(&g,newhost),(1,1,0));
   }
   "empty"|"emptyB"|"split"=>{},
   "tappedentry"=>{
      let mut entry=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[{"hand":[name],"battlefield":["Swamp"]},{}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
      entry.submit(A,Action::cast(entry.player(A).hand[0],vec![])).unwrap();
      step(&mut entry);step(&mut entry);
      assert!(entry.obj(find(&entry,name,A)).tapped);
   }
   "sacland"|"sacbody"=>{
     let lost=before.battlefield.iter().copied().filter(|&id|!g.battlefield.contains(&id)).collect::<Vec<_>>();
     assert_eq!(lost.len(),1);let id=lost[0];assert_eq!(g.obj(id).controller,A);
     assert_eq!(before.is_creature(id),effect=="sacbody");
     assert_eq!(g.obj(g.obj(id).moved_to.unwrap()).zone,Zone::Graveyard);
   }
   "blast2"=>for seat in [A,B]{
     assert!(!g.battlefield.contains(&find(&before,"Memnite",seat)));
     assert_eq!(g.obj(find(&g,"Gigantosaurus",seat)).damage,2);
   },
   "untilgone"=>{
     let mut branch=g.clone();kill(&mut branch,find(&g,name,A));
     until(&mut branch,|s|s.stack.is_empty()&&matches!(s.pending(),Decision::Priority{..}));
     assert_ne!(find(&branch,"Gigantosaurus",B),obj);
   }
   "spend1"|"spend2"=>assert_eq!(g.player_counter(A,&CounterKind::Named("ENERGY".into())),0),
   _ if effect.starts_with("other")||effect=="allFirstStrike"=>{
      let mut next=g.clone();until(&mut next,|x|x.turn>g.turn);
      for id in [src,find(&g,"Gigantosaurus",A),find(&g,"Runeclaw Bear",A),find(&g,"Gigantosaurus",B)]{
        let other=id==find(&g,"Gigantosaurus",A);
        let (x,y,k)=state(&before,id);
        match effect{
          "otherFear"=>assert_eq!(has(&g,id,"Fear"),other),
          "allFirstStrike"=>assert_eq!(has(&g,id,"FirstStrike"),other||id==src),
          _=>assert_eq!(state(&g,id),(x+i32::from(other),y+i32::from(other&&effect=="other1/1"),k))
        }
        assert_eq!(state(&next,id),(x,y,k));
        for key in ["Fear","FirstStrike"]{assert_eq!(has(&next,id,key),has(&before,id,key));}
      }
   }
   _ if effect.starts_with("dmg")=>assert_eq!(g.obj(obj).damage,effect[3..].parse::<i32>().unwrap()),
   _ if effect.starts_with("add")=>{let (x,y,c)=state(&before,obj);let n=effect[3..].parse::<i32>().unwrap();assert_eq!(state(&g,obj),(x+n,y+n,c+n));}
   _ if effect.starts_with("p")=>{
    let (u,v)=effect[1..].split_once('/').unwrap();
    let (x,y,c)=state(&before,obj);
    assert_eq!(state(&g,obj),(x+u.parse::<i32>().unwrap(),y+v.parse::<i32>().unwrap(),c));temp=true;
   }
   _ if effect.starts_with(char::is_uppercase)=>{assert!(!has(&before,obj,effect)&&has(&g,obj,effect),"{effect}");temp=true;}
   _=>assert!(["life","lose","draw","drop","mill"].iter().any(|s|effect.starts_with(s)),"{effect}")
  }
 }
 if temp{
  let turn=g.turn;until(&mut g,|s|s.turn>turn);
  for effect in effects{
   if effect.starts_with("team")||effect.starts_with("foes"){
    for seat in [A,B]{
     for card in ["Runeclaw Bear","Gigantosaurus"]{
      let id=find(&before,card,seat);
      assert_eq!(state(&g,id),state(&before,id));
      if effect[4..].starts_with(char::is_uppercase){assert_eq!(has(&g,id,&effect[4..]),has(&before,id,&effect[4..]));}
     }
    }
   }
   if effect.starts_with('p')&&!effect.starts_with("pool"){assert_eq!(state(&g,obj),state(&before,obj),"cleanup");}
   if effect.starts_with(char::is_uppercase){assert!(!has(&g,obj,effect),"cleanup");}
  }
 }
}
include!("conditions177.rs");
include!("variants178.rs");
include!("transitions179.rs");
fn scry_boundaries(before:&Game,n:usize,below:usize,effects:&[&str]) {
 use mtg_engine::decision::Purpose;
 let draw_first=usize::from(effects.first()==Some(&"draw1"));
 let draw_last=effects.contains(&"afterdraw1");
 for size in [0,1,6] {
    // Start with the real spell or ability on the stack, then vary only
    // the library available to this resolution (not opening draws or costs).
    let mut g=before.clone();
    let lib=&mut g.players[0].library;
    lib.drain(..lib.len()-(size+draw_first));
    let original=lib.iter().rev().skip(draw_first).copied().collect::<Vec<_>>();
    until(&mut g,|s|matches!(s.pending(),Decision::Arrange{..}|Decision::GameOver{..})
        || (s.stack.len()==below && matches!(s.pending(),Decision::Priority{..})));
    if size==0 {
        if draw_last {assert!(matches!(g.pending(),Decision::GameOver{..}));}
        else {assert!(matches!(g.pending(),Decision::Priority{..}));}
        continue;
    }
    let Decision::Arrange{cards,purpose:Purpose::Scry,player:A,..}=g.pending() else{panic!("missing scry")};
    assert_eq!(cards,original[..size.min(n)]);
    for bad in [vec![vec![],vec![]],vec![cards.clone(),vec![cards[0]]]] {
        assert!(g.clone().submit(A,Action::Arrange{piles:bad}).is_err());
    }
    for mask in 0..(1<<cards.len()) {
        let mut top=vec![];
        let mut bottom=vec![];
        for (i,&id) in cards.iter().enumerate().rev() {
            if mask & (1<<i)==0 {top.push(id)} else {bottom.push(id)}
        }
        let mut expected=top.clone();
        expected.extend_from_slice(&original[cards.len()..]);
        expected.extend_from_slice(&bottom);
        let mut branch=g.clone();
        bottom.reverse();
        branch.submit(A,Action::Arrange{piles:vec![top,bottom]}).unwrap();
        if draw_last {
            let id=expected.remove(0);
            assert!(branch.player(A).hand.contains(&branch.obj(id).moved_to.unwrap()));
        }
        assert_eq!(branch.player(A).library.iter().rev().copied().collect::<Vec<_>>(),expected);
    }
 }
}

fn scry_cases()->&'static serde_json::Value{
 static SCRY:OnceLock<serde_json::Value>=OnceLock::new();
 SCRY.get_or_init(||serde_json::from_str(include_str!("../../scenarios175.json")).unwrap())
}
pub fn verify_scry(db:&mut CardDb,p:&Printing,n:usize)->bool {
 let Some(data)=scry_cases().get(p.name) else{return false};
 let mut found=false;
 for step in data[1].as_array().unwrap(){
    let path=step.as_str().unwrap();
    if path.contains("scry"){
        assert!(path.contains(&format!("scry{n}")));
        one(db,p,path,0,Some(n));
        found=true;
    }
 }
 assert!(found);
 true
}
pub fn verify(db:&mut CardDb,p:&Printing){
 static CASES:OnceLock<serde_json::Value>=OnceLock::new();
 let all=CASES.get_or_init(||serde_json::from_str(include_str!("../../scenarios171.json")).unwrap());
 static NEW:OnceLock<serde_json::Value>=OnceLock::new();
 let extra=NEW.get_or_init(||serde_json::from_str(include_str!("../../scenarios172.json")).unwrap());
 static CURRENT:OnceLock<serde_json::Value>=OnceLock::new();
 let current=CURRENT.get_or_init(||serde_json::from_str(include_str!("../../scenarios173.json")).unwrap());
 static MORE:OnceLock<serde_json::Value>=OnceLock::new();
 let more=MORE.get_or_init(||serde_json::from_str(include_str!("../../scenarios174.json")).unwrap());
 let scry=scry_cases();
 static GROUPS:OnceLock<serde_json::Value>=OnceLock::new();
 let groups=GROUPS.get_or_init(||serde_json::from_str(include_str!("../../scenarios176.json")).unwrap());
 static MORE177:OnceLock<serde_json::Value>=OnceLock::new();
 let cohort=MORE177.get_or_init(||serde_json::from_str(include_str!("../../scenarios177.json")).unwrap());
 static MORE178:OnceLock<serde_json::Value>=OnceLock::new();
 let variants=MORE178.get_or_init(||serde_json::from_str(include_str!("../../scenarios178.json")).unwrap());
 static MORE179:OnceLock<serde_json::Value>=OnceLock::new();
 let wave=MORE179.get_or_init(||serde_json::from_str(include_str!("../../scenarios179.json")).unwrap());
 let steps=wave.get(p.name).or_else(||variants.get(p.name)).or_else(||cohort.get(p.name)).or_else(||all.get(p.name)).or_else(||extra.get(p.name)).or_else(||current.get(p.name)).or_else(||more.get(p.name)).or_else(||scry.get(p.name)).or_else(||groups.get(p.name)).expect("reviewed scenario")[1].as_array().unwrap();
 assert_eq!(steps.len() as i32,p.chain.unwrap().ops[0].1);
 let mut index=0;
 for step in steps{
  let s=step.as_str().unwrap();
  one(db,p,s,index,None);
  if s.starts_with("a:"){index+=1;}
 }
 assert_eq!(index+steps.iter().filter(|v|v.as_str().unwrap().starts_with("mana:")).count(),p.script.matches("\nA:AB$").count());
}
