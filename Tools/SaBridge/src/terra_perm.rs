//! Native rules scenarios for permanents. The only game changes after setup come
//! from legal submissions. Additional helper cards are introduced as fixture data.
use super::*;
use mtg_engine::{CardDb,Event,Zone,scenario,decision::Opt,Target::{Object as O,Player as P},Zone::{Battlefield,Exile,Graveyard,Hand,Library}};
const ROOM:&str=r#"Name:Bottomless Pool
ManaCost:U
Types:Enchantment Room
T:Mode$ UnlockDoor | ValidPlayer$ You | ThisDoor$ True | Execute$ TrigBounce | TriggerDescription$ When you unlock this door, return up to one target creature to its owner's hand.
SVar:TrigBounce:DB$ ChangeZone | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 1 | Origin$ Battlefield | Destination$ Hand
AlternateMode:Split
Oracle:When you unlock this door, return up to one target creature to its owner's hand.\n(You may cast either half. That door unlocks on the battlefield. As a sorcery, you may pay the mana cost of a locked door to unlock it.)
ALTERNATE
Name:Locker Room
ManaCost:4 U
Types:Enchantment Room
T:Mode$ DamageDoneOnce | ValidSource$ Creature.YouCtrl | ValidTarget$ Player | CombatDamage$ True | TriggerZones$ Battlefield | Execute$ TrigDraw | TriggerDescription$ Whenever one or more creatures you control deal combat damage to a player, draw a card.
SVar:TrigDraw:DB$ Draw | NumCards$ 1
Oracle:Whenever one or more creatures you control deal combat damage to a player, draw a card.\n(You may cast either half. That door unlocks on the battlefield. As a sorcery, you may pay the mana cost of a locked door to unlock it.)
"#;
const ANGLER:&str=r#"Name:Baithook Angler
ManaCost:1 U
Types:Creature Human Peasant
PT:2/1
K:Disturb:1 U
AlternateMode:DoubleFaced
Oracle:Disturb {1}{U} (You may cast this card from your graveyard transformed for its disturb cost.)
ALTERNATE
Name:Hook-Haunt Drifter
ManaCost:no cost
Types:Creature Spirit
Colors:blue
PT:1/2
K:Flying
R:Event$ Moved | ValidCard$ Card.Self | Destination$ Graveyard | ReplaceWith$ DBExile | Description$ If Hook-Haunt Drifter would be put into a graveyard from anywhere, exile it instead.
SVar:DBExile:DB$ ChangeZone | Defined$ ReplacedCard | Origin$ All | Destination$ Exile
Oracle:Flying\nIf Hook-Haunt Drifter would be put into a graveyard from anywhere, exile it instead.
"#;
const BEAR:&str="Runeclaw Bear";
const MEM:&str="Memnite";
const BAL:&str="Rumbling Baloth";
const DRAKE:&str="Wind Drake";
const PW:&str="Jace Beleren";
const SH:&str="Shock";
fn ready(g:&Game)->bool{matches!(g.pending(),Decision::Priority{..})&&g.stack.is_empty()&&g.cast_window().is_none()}
#[derive(Clone)]
struct T {
 g:Game, aim:Target, yes:bool, pref:&'static str, mode:usize, alt:Option<usize>, all:bool, num:[i32;4],
 pick:Option<usize>, events:Vec<Event>, trace:bool,
}
#[allow(dead_code)]
impl T{
 fn new(g:Game)->Self{Self{g,aim:P(B),yes:true,pref:"",mode:0,alt:None,all:false,num:[2,1,1,1],pick:None,events:vec![],trace:std::env::var_os("TRACE").is_some()}}
 fn play(&mut self,a:Action){
    let p=self.g.pending().player().expect("game has ended");
    if self.trace && !matches!(a,Action::Pass){eprintln!("{:?} {:?} => {a:?}",self.g.step,self.g.pending());}
    let ev=self.g.submit(p,a.clone()).unwrap_or_else(|e|panic!("{p:?} {a:?} {e:?}"));if self.trace && !ev.is_empty(){eprintln!("EVENT {ev:?}")}self.events.extend(ev);
 }
 fn until(&mut self,done:impl Fn(&Game)->bool){
    for _ in 0..500{
       if done(&self.g){return}
       let a=match self.g.pending(){
         Decision::PickOptions{purpose:Purpose::Optional|Purpose::PayCost,options,..} if matches!(options.first(),Some(Opt::Yes))=>Action::yes(self.yes),
         Decision::PickOptions{purpose:Purpose::DieModify,min:0,..}=>Action::PickOptions{picks:if self.yes{vec![self.mode]}else{Vec::new()}},
         Decision::PickOptions{purpose:Purpose::ChooseDungeon,options,..}=>Action::PickOptions{picks:vec![options.iter().position(|x|matches!(x,Opt::CardName(n) if n=="Tomb of Annihilation")).unwrap()]},
         Decision::PickOptions{purpose:Purpose::TriggerMode|Purpose::ChooseEffect|Purpose::Direction|Purpose::Conjure,player,options,max,..}=>{
            let mode=if player==B{self.alt.unwrap_or(self.mode)}else{self.mode};
            assert!(self.mode<options.len(),"mode {} of {:?}",self.mode,options);
            Action::PickOptions{picks:if self.all{(0..max).collect()}else{vec![mode]}}
         }
         Decision::PickOptions{options,..} if options.iter().all(|x|matches!(x,Opt::Subtype(_))) && !self.pref.is_empty()=>{
            let n=options.iter().position(|x|matches!(x,Opt::Subtype(s)if s==self.pref)).expect("requested type absent");
            Action::PickOptions{picks:vec![n]}
         }
         Decision::PickNumber{player,min,max,..}=>Action::PickNumber{n:self.num[player.0 as usize].clamp(min,max)},
         Decision::PickCards{mut options,min,max,..}=>{
             options.sort_by_key(|&x|self.name(x)!=self.pref);
             options.truncate(self.pick.unwrap_or(max).clamp(min,max));
             Action::PickCards{cards:options}
         }
         Decision::PickTargets{mut options,min,max,..} if min<=1=>{
             options.sort_by_key(|&x|x!=self.aim);
             options.truncate(if self.all{max}else{max.min(1)});
             Action::PickTargets{targets:options}
         }
         Decision::Priority{player,..} if self.g.cast_window().is_some()&&self.yes=>{
             let id=self.g.cast_window().unwrap().card;
             self.g.legal_actions_of_card(player,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.is_empty()||choices.targets.iter().flatten().any(|v|*v==self.aim))).unwrap_or(Action::Pass)
         }
         _=>scenario::default_answer(&self.g).unwrap_or_else(||panic!("stopped {:?}",self.g.pending())).1,
       };
       self.play(a);
    }
    panic!("stalled {:?}",self.g.pending())
 }
 fn run(&mut self,a:Action){self.play(a); self.until(ready)}
 fn phase(&mut self,p:PlayerId,s:Step){self.until(|g|g.active==p&&g.step==s&&ready(g))}
 fn up(&mut self){self.phase(B,Step::Main1);self.phase(A,Step::Upkeep)}
 fn next(&mut self){self.phase(B,Step::Main1);self.phase(A,Step::Main1)}
 fn main2(&mut self){self.phase(A,Step::Main2)}
 fn end(&mut self){self.phase(A,Step::End)}
 fn declare(&mut self,p:PlayerId){self.until(|g|g.active==p&&matches!(g.pending(),Decision::DeclareAttackers{..}))}
 fn group(&mut self,ids:&[ObjectId]){self.declare(A);self.run(Action::DeclareAttackers{attackers:ids.iter().map(|&x|(x,P(B))).collect()})}
 fn attack(&mut self,id:ObjectId){self.group(&[id])}
 fn hit(&mut self,id:ObjectId){self.attack(id);self.main2()}
 fn blocks(&mut self,a:ObjectId,b:ObjectId)->bool{
   self.until(|g|matches!(g.pending(),Decision::DeclareBlockers{..})||g.step==Step::Main2);
   self.g.step!=Step::Main2&&self.g.clone().submit(B,Action::DeclareBlockers{blocks:vec![(b,a)]}).is_ok()
 }
 fn last(&self,mut id:ObjectId)->ObjectId{while let Some(x)=self.g.obj(id).moved_to{id=x}id}
 fn zone(&self,id:ObjectId,z:Zone){let x=self.last(id);assert_eq!(self.g.obj(x).zone,z,"{}",self.name(x))}
 fn cast(&mut self,c:ObjectId)->ObjectId{self.run(Action::cast(c,vec![]));self.last(c)}
 fn spell(&mut self,c:ObjectId,t:Target)->ObjectId{self.run(Action::cast(c,vec![t]));self.last(c)}
 fn aura(&mut self,c:ObjectId,t:ObjectId)->ObjectId{let x=self.spell(c,O(t));assert_eq!(self.g.obj(x).attached_to,Some(t));x}
 fn legal(&self,id:ObjectId)->Vec<Action>{self.g.legal_actions_of_card(self.g.pending().player().unwrap(),id)}
 fn can(&self,id:ObjectId)->bool{self.legal(id).iter().any(|a|matches!(a,Action::Cast{..}|Action::PlayLand{..}))}
 fn act_if(&mut self,id:ObjectId,pred:impl Fn(&Action)->bool){let all=self.legal(id);let a=all.iter().find(|a|pred(a)).unwrap_or_else(||panic!("{} action unavailable {all:?}",self.name(id))).clone();self.run(a)}
 fn act(&mut self,id:ObjectId){self.act_if(id,|a|matches!(a,Action::Activate{..}))}
 fn index(&mut self,id:ObjectId,i:usize){self.act_if(id,|a|matches!(a,Action::Activate{index,..}if *index==i))}
 fn tgt(&mut self,id:ObjectId,t:Target){self.act_if(id,|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&x|x==t)))}
 fn mana(&mut self,id:ObjectId){let a=self.g.legal_mana_actions(A,&|x|x==id).into_iter().next().expect("mana action");self.run(a);self.tap(id,true)}
 fn land(&mut self,id:ObjectId){self.run(Action::PlayLand{card:id,back:false})}
 fn add(&mut self,db:&mut CardDb,p:PlayerId,n:&str,z:Zone)->ObjectId{let x=self.g.create_card(p,db.get(n).unwrap(),z);self.g.refresh();x}
 fn extra(&mut self,db:&mut CardDb,n:&str)->ObjectId{self.add(db,A,n,Hand)}
 fn follow(&mut self,db:&mut CardDb,n:&str)->ObjectId{let c=self.extra(db,n);self.cast(c)}
 fn target(&mut self,db:&mut CardDb,n:&str,t:Target)->ObjectId{let c=self.extra(db,n);self.spell(c,t)}
 fn name(&self,id:ObjectId)->&str{&self.g.obj(id).card.name}
 fn find(&self,p:PlayerId,n:&str)->ObjectId{*self.g.battlefield.iter().find(|&&x|self.g.obj(x).controller==p&&self.name(x)==n).unwrap_or_else(||panic!("no {n}"))}
 fn kind(&self,x:ObjectId,k:&str)->bool{self.g.characteristics(x).types.has_subtype(k)}
 fn kw(&self,x:ObjectId,k:&str)->bool{self.g.card_view(x).keywords.iter().any(|w|format!("{w:?}")==k)}
 fn has(&self,x:ObjectId,k:&str){assert!(self.kw(x,k),"{k} missing {:?}",self.g.card_view(x))}
 fn pt(&self,x:ObjectId,p:i32,t:i32){assert!(self.g.battlefield.contains(&x));let v=self.g.card_view(x);assert_eq!((v.power,v.toughness),(Some(p),Some(t)),"{}",v.name)}
 fn tap(&self,x:ObjectId,on:bool){assert!(self.g.battlefield.contains(&x));assert_eq!(self.g.obj(x).tapped,on)}
 fn ctr(&self,x:ObjectId,v:i32){assert!(self.g.battlefield.contains(&x));assert_eq!(self.g.obj(x).counters.values().sum::<i32>(),v,"{}",self.name(x))}
 fn pc(&self,p:PlayerId)->i32{self.g.player(p).counters.values().sum()}
 fn hp(&self,p:PlayerId)->i32{self.g.player(p).life}
 fn life(&self,a:i32,b:i32){assert_eq!((self.hp(A),self.hp(B)),(a,b))}
 fn hand(&self,p:PlayerId)->usize{self.g.player(p).hand.len()}
 fn tokens_of(&self,p:PlayerId,k:&str,n:usize)->Vec<ObjectId>{
   let v=self.g.battlefield.iter().copied().filter(|&x|self.g.obj(x).controller==p&&self.g.obj(x).token&&(k.is_empty()||self.kind(x,k))).collect::<Vec<_>>();
   assert_eq!(v.len(),n,"{p:?} {k} tokens");v
 }
 fn tokens(&self,k:&str,n:usize)->Vec<ObjectId>{self.tokens_of(A,k,n)}
 fn token(&self,k:&str,p:i32,t:i32)->ObjectId{let x=self.tokens(k,1)[0];self.pt(x,p,t);x}
 fn in_fixture(db:&mut CardDb,f:Value)->Self{
    Self::new(scenario::build(db,&serde_json::from_value(f).unwrap()).unwrap())
 }
 fn four(row:&Value,db:&mut CardDb)->Self{
    let mut f=row["fixture"].clone();let enemy=f["players"][1].clone();f["players"].as_array_mut().unwrap().extend([enemy.clone(),enemy]);
    Self::in_fixture(db,f)
 }
 fn seeded(row:&Value,db:&mut CardDb,seed:u64)->Self{
  let mut f=row["fixture"].clone();f["seed"]=seed.into();
  Self::new(scenario::build(db,&serde_json::from_value(f).unwrap()).unwrap())
 }
 fn disturb(&mut self){
    let angler=self.g.create_card(A,std::sync::Arc::new(mtg_engine::CardDef::parse(ANGLER).unwrap()),Graveyard);
    self.g.refresh();let paid=self.land_taps();self.act_if(angler,|a|matches!(a,Action::Cast{..}));self.zone(angler,Battlefield);
    let front=self.last(angler);self.pt(front,1,2);self.has(front,"Flying");assert_eq!(self.land_taps()-paid,2);
 }
 fn room(&mut self)->ObjectId{
  let room=self.g.create_card(A,std::sync::Arc::new(mtg_engine::CardDef::parse(ROOM).unwrap()),Hand);
  self.g.refresh();let target=self.find(B,BAL);self.play(Action::Cast{card:room,choices:mtg_engine::Choices{face:Some(0),..Default::default()}});
  self.aim=O(target);self.until(ready);self.zone(room,Battlefield);self.zone(target,Hand);self.last(room)
 }
 fn land_taps(&self)->usize{self.g.battlefield.iter().filter(|&&id|self.g.obj(id).controller==A&&self.g.obj(id).tapped&&self.g.characteristics(id).types.has(mtg_engine::card::CardType::Land)).count()}
 fn hand_grave(&mut self,db:&mut CardDb,n:&str)->ObjectId{let x=self.add(db,A,n,Graveyard);self.act_if(x,|a|matches!(a,Action::Cast{choices,..}if choices.flashback));self.zone(x,Exile);x}
 fn retain(&mut self,db:&mut CardDb,n:&str)->ObjectId{let k=self.g.add_commander(A,db.get(n).unwrap());self.g.refresh();k}
 fn enemy_spell(&mut self,db:&mut CardDb,n:&str,id:ObjectId){
  let s=self.add(db,B,n,Hand);self.add(db,B,"Mountain",Battlefield);self.phase(B,Step::Main1);self.spell(s,O(id));
 }
 fn activate_x(&mut self,x:ObjectId,n:u32){self.run(Action::Activate{source:x,index:0,choices:mtg_engine::Choices{x:n,..Default::default()}})}
 fn countercast(&mut self,db:&mut CardDb,c:ObjectId){
   let counter=self.add(db,B,"Counterspell",Hand);
   for _ in 0..2{self.add(db,B,"Island",Battlefield);}
   self.play(Action::cast(c,vec![]));
   self.until(|g|g.pending().player()==Some(B)&&matches!(g.pending(),Decision::Priority{..}));
   let stack=self.last(c);assert!(self.g.stack.iter().any(|s|s.card==Some(stack)));
   self.spell(counter,O(stack));self.zone(counter,Graveyard)
 }
 fn zones(&self){
  for &x in &self.g.battlefield{if !matches!(self.name(x),"Forest"|"Plains"|"Mountain"|"Swamp"|"Island"){eprintln!("{:?}",self.g.card_view(x))}}
  for p in [A,B]{let s=self.g.player(p);eprintln!("{p:?} life {} hand {:?} grave {:?} counters {:?}",s.life,s.hand.iter().map(|&x|self.name(x)).collect::<Vec<_>>(),s.graveyard.iter().map(|&x|self.name(x)).collect::<Vec<_>>(),s.counters)}
 }
}
pub(crate) fn check(g:Game,row:&Value,db:&mut CardDb){
 let i=row["perm_id"].as_u64().unwrap() as usize;
 let n=row["name"].as_str().unwrap();
 let mut t=T::new(g);
 let c=t.g.player(A).hand[0];
 assert_eq!(t.name(c),n);
 let bear=t.find(A,BEAR);let mem=t.find(A,MEM);let bal=t.find(B,BAL);let drake=t.find(B,DRAKE);
 match i{
  // Drafters must also pass separate draft validation.
  3|22|57|61|133=>{
   let (p,d)=match i{3=>(2,1),22=>(3,3),57=>(3,2),61=>(2,2),133=>(1,1),_=>unreachable!()};
   let x=t.cast(c);t.pt(x,p,d);
   t.declare(A);assert!(t.g.clone().submit(A,Action::DeclareAttackers{attackers:vec![(x,P(B))]}).is_err());
   t.next();t.hit(x);t.life(40,40-p);t.tap(x,true)
  }
  23|31|32|71|80|99|110=>{
    let x=t.cast(c);
    let k=match i{23|80=>4,110=>5,_=>2};
    let token=t.tokens("Incubator",1)[0];t.ctr(token,k);assert!(!t.g.is_creature(token));
    t.life(if i==110{45}else{40},40);
    if i==23{let mut split=t.clone();split.yes=false;split.act(token);assert_eq!(split.hand(A),0);split.yes=true;split.follow(db,"Norn's Inquisitor");let y=split.tokens("Incubator",1)[0];split.act(y);assert_eq!(split.hand(A),1);
       let mut mixed=t.clone();mixed.disturb();assert_eq!(mixed.hand(A),1);mixed.act(token);assert_eq!(mixed.hand(A),1);
       let mut reverse=t.clone();reverse.act(token);reverse.disturb();assert_eq!(reverse.hand(A),1);reverse.next();reverse.disturb();assert_eq!(reverse.hand(A),3);
       let mut queued=t.clone();queued.follow(db,"Norn's Inquisitor");let other=queued.tokens("Incubator",2).into_iter().find(|&z|z!=token).unwrap();
       let a=queued.legal(token).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();queued.play(a);queued.act(other);assert_eq!(queued.hand(A),1);assert!(queued.g.is_creature(token)&&queued.g.is_creature(other));
    }
    if i==31{let cost=t.land_taps();t.tgt(x,O(token));assert_eq!(t.land_taps()-cost,5)}else{let cost=t.land_taps();t.act(token);assert_eq!(t.land_taps()-cost,2)}
    assert!(t.kind(token,"Phyrexian")&&t.g.is_creature(token));
    let after=match i{31=>4,71=>3,_=>k};t.ctr(token,after);
    let v=after+i32::from(i==99);t.pt(token,v,v);
    match i{
      23=>{assert_eq!(t.hand(A),1);t.follow(db,"Norn's Inquisitor");let y=t.tokens("Incubator",1)[0];t.act(y);assert_eq!(t.hand(A),1)}
      32=>{t.has(x,"Flying");t.follow(db,"Runeclaw Bear");t.tokens("Incubator",0);t.follow(db,"Phyrexian Walker");t.tokens("Incubator",1);}
      80|110=>{let kw=if i==80{"Vigilance"}else{"Reach"};t.has(token,kw);assert!(!t.kw(bear,kw))}
      99=>t.pt(bear,2,2),
      _=>{}
    }
  }
  11=>{for (land,draw,left,power) in [("Island",3,2,5),("Swamp",0,0,5),("Mountain",0,2,8),("Forest",0,2,5)]{
     let mut f=row["fixture"].clone();f["players"][0]["battlefield"]=serde_json::to_value([land;6]).unwrap();let mut v=T::in_fixture(db,f);let x=v.cast(v.g.player(A).hand[0]);v.pt(x,power,4);assert_eq!((v.hand(A),v.hand(B)),(draw,left));assert_eq!(v.kw(x,"Haste"),power>5);assert_eq!(v.kw(x,"Trample"),power>5)}
     let x=t.cast(c);assert_eq!((t.hand(A),t.hand(B)),(1,1));t.pt(x,6,4);t.has(x,"Haste");t.has(x,"Trample");t.phase(B,Step::Main1);t.pt(x,5,4);assert!(!t.kw(x,"Trample")&&!t.kw(x,"Haste"))}
  12=>{let x=t.cast(c);t.has(x,"Shadow");assert!(!t.kw(x,"Deathtouch"));t.next();t.attack(x);t.has(x,"Deathtouch");assert!(!t.blocks(x,bal));t.main2();t.life(40,38);let r=t.token("Rat",1,1);assert!(t.kind(r,"Rogue")&&!t.kw(x,"Deathtouch"));t.next();t.group(&[x,r]);t.has(r,"Deathtouch");t.main2();t.tokens("Rat",2);}
  35=>{let other=t.find(B,BEAR);let basic=t.find(B,"Forest");t.cast(c);t.zone(other,Graveyard);t.zone(bear,Graveyard);t.zone(basic,Battlefield);let newer=t.follow(db,MEM);t.zone(mem,Graveyard);t.pt(newer,1,1);let f=t.extra(db,"Forest");t.land(f);t.zone(basic,Battlefield)}
  72=>{let ids=t.g.player(A).graveyard.clone();t.cast(c);for (z,id) in [Graveyard,Graveyard,Hand,Hand].into_iter().zip(ids){t.zone(id,z)}}
  77=>{let mut no=t.clone();no.yes=false;no.cast(c);no.zone(c,Graveyard);
       let x=t.cast(c);assert_eq!(t.hand(A),3);t.next();t.tgt(x,O(bal));t.zone(x,Hand);t.zone(bal,Graveyard);let sheep=t.tokens_of(B,"Sheep",1)[0];t.pt(sheep,0,1);}
  81=>{let mut zero=t.clone();zero.num[0]=0;let x=zero.cast(c);zero.life(40,40);zero.act(x);zero.tokens("Minion",0);assert!(zero.events.iter().any(|e|matches!(e,Event::TokenCreated{name,..}if name.contains("Minion"))));
     for paid in [1,5]{let mut u=t.clone();u.num=[paid,0,0,0];let x=u.cast(c);u.life(40-paid,40);u.act(x);u.tap(x,true);let z=u.token("Minion",paid,paid);assert!(u.kind(z,"Phyrexian"));}}
  88=>{let x=t.cast(c);assert_eq!(t.g.legal_mana_actions(A,&|id|id==x).len(),5);t.mana(x);assert_eq!(t.g.player(A).pool.total(),1);for k in 1..8{t.up();t.ctr(x,k);t.tokens("",0);}t.up();t.ctr(x,0);let ts=t.tokens("",8);for z in ts{assert_eq!(t.name(z),"Replicated Ring");assert_eq!(t.g.legal_mana_actions(A,&|id|id==z).len(),5);t.mana(z);}assert_eq!(t.g.player(A).pool.total(),8);}
  95=>{let x=t.cast(c);t.ctr(x,7);let mut fade=t.clone();for remaining in (0..7).rev(){fade.up();fade.ctr(x,remaining);}fade.up();fade.zone(x,Graveyard);t.act(x);let sap=t.token("Saproling",6,6);t.act(x);t.ctr(x,5);for z in t.tokens("Saproling",2){t.pt(z,5,5)}t.up();t.pt(sap,4,4);t.target(db,"Disenchant",O(x));t.zone(x,Graveyard);t.tokens("Saproling",0);}
  96=>{for (m,k) in ["Citizen","Camarid","Thrull","Goblin","Saproling"].into_iter().enumerate(){let mut u=t.clone();u.mode=m;let x=u.cast(c);u.act(x);u.tap(x,true);u.tokens("",1);u.token(k,1,1);}}
  118|138|139=>{
    let x=t.cast(c);let trip=i==118;let pt=if trip{9}else if i==138{6}else{3};t.pt(x,pt,pt);
    let kws:&[&str]=if trip{&["Flying","Vigilance","Trample"]}else{&["Deathtouch","Lifelink"]};
    for &k in kws{t.has(x,k)}
    t.target(db,"Disenchant",O(x));t.zone(x,Graveyard);
    let ts=t.tokens(if trip{"Golem"}else{"Wurm"},kws.len());
    for (k,&kw) in kws.iter().enumerate(){
        let matching:Vec<_>=ts.iter().copied().filter(|&z|t.kw(z,kw)).collect();assert_eq!(matching.len(),1);let z=matching[0];
        assert_eq!(kws.iter().filter(|&&q|t.kw(z,q)).count(),1);
        if !trip{assert!(t.kind(z,"Phyrexian"))}
        if i==139{t.pt(z,1+k as i32,2-k as i32)}else{t.pt(z,3,3)}
    }
  }
  141=>{let mut no=t.clone();no.cast(c);no.end();no.tokens("",0);
   for (extra,want) in [(0,5),(1,0),(2,7)]{let mut u=t.clone();for _ in 0..extra{u.add(db,A,"Plains",Battlefield);}u.cast(c);let f=u.extra(db,"Forest");u.land(f);u.end();if want==0{u.tokens("",0);}else{let z=u.token("Fractal",want,want);u.ctr(z,want);assert_eq!(u.name(z),"Primo, the Indivisible");}}
  }
  5=>{
   for m in [0,1]{
    let mut u=t.clone();u.mode=m;let x=u.cast(c);let(p,d)=if m==0{(5,1)}else{(1,5)};u.pt(x,p,d);u.next();u.pt(x,p,d);
    let mut v=t.clone();v.mode=m;v.act_if(c,|a|matches!(a,Action::Cast{choices,..}if choices.face_down));let y=v.last(c);
    v.pt(y,2,2);assert!(v.g.is_face_down(y));v.act(y);assert!(!v.g.is_face_down(y));v.pt(y,p,d)
   }
  }
  6=>{
   for m in [0,1]{let mut u=t.clone();u.mode=m;u.alt=Some(1-m);let x=u.cast(c);u.has(x,"Flying");let a=3*(m as i32);let b=3-a;
    u.pt(x,6+b,6+a);u.pt(bear,2+b,2+a);u.pt(bal,4+a,4+b);u.target(db,"Unsummon",O(x));u.pt(bear,2,2);u.pt(bal,4,4);}
  }
  7|8|19|36|37|41|48|64|65|75|78|79|108|114|136=>{
    let mut u=t.clone();u.mode=1;let x=t.cast(c);let y=u.cast(c);t.mode=0;u.mode=0;
    match i{
     7=>{t.end();t.pt(bear,3,3);t.pt(mem,2,2);t.pt(bal,4,4);t.ctr(bear,1);
        let mut no=u.clone();no.end();no.pt(bal,4,4);no.pt(drake,2,2);u.target(db,SH,O(mem));u.pref=BAL;u.end();u.zone(bal,Graveyard);u.pt(drake,2,2);u.pt(bear,2,2)}
     8=>{let dead=t.g.player(A).graveyard.clone();t.end();t.zone(dead[0],Battlefield);t.zone(dead[1],Graveyard);let z=t.last(dead[0]);t.ctr(z,1);t.target(db,SH,O(z));t.zone(z,Exile);
        u.aim=O(bear);u.target(db,SH,O(mem));u.ctr(bear,2);u.pt(bear,4,4);u.end();u.zone(dead[0],Graveyard);}
     19=>{t.aim=O(mem);t.phase(A,Step::BeginCombat);t.ctr(mem,2);t.pt(mem,3,3);t.ctr(bear,0);u.aim=O(bal);u.phase(B,Step::BeginCombat);u.tap(bal,true);u.tap(drake,false);u.ctr(bear,0)}
     36=>{t.main2();assert_eq!(t.g.player(A).pool.count(mtg_engine::mana::Color::G.index()),2);t.next();assert_eq!(t.g.player(A).pool.total(),2);
        u.aim=O(drake);u.follow(db,BEAR);u.pt(drake,2,2);let z=u.follow(db,DRAKE);u.zone(z,Graveyard);u.zone(drake,Graveyard)}
     37=>{t.group(&[bear,mem]);t.main2();assert_eq!(t.hand(A),1);t.life(40,37);t.pt(bear,2,2);
        u.pt(bear,3,2);u.has(bear,"Trample");u.has(bear,"Haste");u.pt(bal,4,4);let z=u.follow(db,MEM);u.hit(z);u.life(40,38);assert_eq!(u.hand(A),0);}
     41=>{let l=t.add(db,A,"Island",Graveyard);assert!(!t.can(l));t.target(db,SH,P(B));assert_eq!(t.g.player(B).graveyard.len(),4);t.follow(db,"Divination");assert_eq!(t.g.player(B).graveyard.len(),8);
         let k=u.add(db,A,"Island",Graveyard);let z=u.add(db,A,BEAR,Graveyard);assert!(u.can(k)&&!u.can(z));u.land(k);u.zone(k,Battlefield)}
     48=>{for _ in 0..2{t.target(db,"Battlegrowth",O(bear));}t.ctr(bear,2);assert_eq!(t.hand(A),1);t.next();t.target(db,"Battlegrowth",O(bear));assert_eq!(t.hand(A),3);
        u.aim=O(mem);u.group(&[mem,bear]);u.ctr(mem,1);u.has(mem,"Menace");u.ctr(bear,0);u.phase(B,Step::Main1);assert!(!u.kw(mem,"Menace"));u.ctr(mem,1)}
     64=>{t.follow(db,MEM);t.token("Myr",1,1);t.end();assert_eq!(t.g.player(A).graveyard.len(),14);
        let mut win=u.clone();u.end();assert_eq!(u.g.player(A).graveyard.len(),15);assert_eq!(u.hand(A),0);assert!(!u.g.player(B).lost);
        win.extra(db,MEM);win.pref=MEM;win.until(|g|matches!(g.pending(),Decision::GameOver{..}));assert!(matches!(win.g.pending(),Decision::GameOver{winners}if winners==vec![A]));assert_eq!(win.g.player(A).graveyard.len(),15)}
     65=>{t.next();assert_eq!((t.hand(A),t.g.player(A).graveyard.len(),t.g.player(A).library.len()),(1,1,23));
        let s=u.add(db,B,SH,Hand);u.add(db,B,"Mountain",Battlefield);u.phase(B,Step::Main1);
        for target in [P(A),O(bear)]{assert!(u.g.clone().submit(B,Action::cast(s,vec![target])).is_err())}
        assert!(u.g.clone().submit(B,Action::cast(s,vec![P(B)])).is_ok());u.add(db,B,"Island",Battlefield);u.spell(s,P(A));u.life(38,40)}
     75=>{let f=*t.g.player(A).library.last().unwrap();t.next();t.zone(f,Exile);let ex=t.last(f);assert!(t.can(ex));let mut later=t.clone();later.next();assert!(!later.can(ex));t.land(ex);t.zone(ex,Battlefield);
       u.target(db,"Unsummon",O(bear));u.zone(bear,Hand);u.life(40,39);u.target(db,SH,O(mem));u.life(40,38)}
     78=>{let ids=t.g.player(A).graveyard.clone();t.up();t.zone(ids[0],Hand);t.zone(ids[1],Graveyard);t.life(40,40);u.up();u.life(42,38);u.zone(ids[0],Graveyard)}
     79=>{t.target(db,SH,O(mem));let z=t.token("Horror",2,2);t.target(db,SH,O(z));t.tokens("Horror",0);
       let mut no=u.clone();no.yes=false;no.end();assert_eq!(no.hand(A),0);u.pref=BEAR;u.end();u.zone(bear,Hand);assert_eq!(u.hand(A),2)}
     108=>{t.up();assert_eq!((t.hand(A),t.hand(B)),(1,4));u.declare(B);u.run(Action::DeclareAttackers{attackers:vec![(bal,P(A)),(drake,P(A))]});assert_eq!(u.pc(B),4);assert_eq!(u.pc(A),0)}
     114=>{t.follow(db,BAL);t.pt(x,4,4);t.phase(B,Step::Main1);t.pt(x,2,2);
      u.follow(db,BAL);u.pt(y,2,2);u.life(40,40);u.target(db,SH,P(B));u.life(40,36);u.follow(db,"Divination");u.life(40,34)}
     136=>{let z=t.follow(db,"Captain Lannery Storm");t.attack(z);t.tokens("Treasure",2);
       u.up();let g=u.token("Goblin",1,1);u.has(g,"Lifelink");u.has(g,"Haste");u.hit(g);u.life(41,39);u.phase(B,Step::Main1);assert!(!u.kw(g,"Lifelink")&&!u.kw(g,"Haste"))}
     _=>unreachable!()
    }
  }
  9=>{t.cast(c);t.main2();t.life(40,40);t.tokens("",0);
      for mode in 0..4{let mut u=t.clone();u.all=mode==3;u.mode=mode%3;u.next();u.life(40-if mode==3{6}else{mode as i32+1},40);assert_eq!(u.hand(A),1+usize::from(mode==1||mode==3));
       u.tokens("Treasure",usize::from(mode==0||mode==3));if mode>=2{let s=u.token("Shapeshifter",3,2);u.has(s,"Changeling");assert!(mtg_engine::filter::valid::has_subtype(&u.g.characteristics(s),"Bear"));}u.main2();u.life(40-if mode==3{6}else{mode as i32+1},40);}
  }
  63=>{for (a,b) in [(2,4),(4,2),(3,3)]{let mut u=t.clone();u.num=[a,b,0,0];let x=u.cast(c);u.has(x,"Haste");u.has(x,"Trample");u.life(40-if a>=b{a}else{0},40-if b>=a{b}else{0});let n=if a>=b{2}else{0};u.ctr(x,n);u.pt(x,3+n,3+n);}}

  30|53|58|90|112|122=>{
   let j=t.find(A,PW);t.ctr(j,3);
   if i==53{t.cast(c);}else{t.aura(c,j);}
   assert_eq!(t.g.activated_of(j).len(),4);
   match i{
    30=>{t.index(j,3);t.ctr(j,4);t.pt(bear,4,4);t.has(bear,"Vigilance");for s in t.tokens("Soldier",3){t.pt(s,1,1);assert!(!t.kw(s,"Vigilance"))}t.phase(B,Step::Main1);t.pt(bear,2,2);assert!(!t.kw(bear,"Vigilance"))}
    53=>{let mut no=t.clone();no.attack(bear);no.tap(bear,true);assert!(no.blocks(bear,bal));
     for _ in 0..3{t.index(j,0);t.next()}t.ctr(j,9);t.index(j,3);t.ctr(j,1);let z=t.token("Leviathan",8,8);t.has(z,"Hexproof");t.aim=O(bear);t.attack(bear);t.tap(bear,false);assert!(!t.blocks(bear,bal));}
    58=>{let mut defend=t.clone();defend.declare(B);defend.run(Action::DeclareAttackers{attackers:vec![(drake,O(j))]});defend.phase(B,Step::Main2);defend.ctr(j,1);defend.zone(drake,Graveyard);
      let ids=[t.g.player(A).graveyard[0],t.g.player(B).graveyard[0]];
      for _ in 0..3{t.index(j,0);t.next()}t.ctr(j,9);t.index(j,3);t.ctr(j,1);
      for id in ids{t.zone(id,Battlefield);assert_eq!(t.g.obj(t.last(id)).controller,A)}
    }
    90=>{t.aim=O(mem);t.tgt(j,O(bear));t.ctr(j,4);for (id,p,d) in [(bear,4,2),(mem,3,1)]{t.pt(id,p,d);t.has(id,"FirstStrike");t.has(id,"Trample")}t.phase(B,Step::Main1);t.pt(bear,2,2);t.pt(mem,1,1);assert!(!t.kw(mem,"Trample"))}
    112=>{let mut no=t.clone();no.until(|g|g.active==B&&g.step==Step::Main1&&g.pending().player()==Some(A));assert!(!no.legal(j).iter().any(|a|matches!(a,Action::Activate{..})));
       t.follow(db,"Divination");t.ctr(j,5);for _ in 0..2{t.index(j,0);t.next()}t.ctr(j,13);t.index(j,3);t.ctr(j,1);t.until(|g|g.active==B&&g.step==Step::Main1&&g.pending().player()==Some(A));t.index(j,0);t.ctr(j,4)}
    122=>{let mut no=t.clone();no.yes=false;no.pick=Some(0);no.index(j,3);assert_eq!(no.hand(A),0);
       t.follow(db,MEM);t.ctr(j,4);let before=t.g.player(A).library.clone();let m=before.len();t.pref=DRAKE;t.index(j,3);t.ctr(j,5);t.zone(before[m-2],Hand);let after=&t.g.player(A).library;
       assert_eq!(after.len(),m-1);assert_eq!(t.name(*after.last().unwrap()),"Plains");for off in [1,3,4]{assert!(after[..3].contains(&t.last(before[m-off])))}}
    _=>unreachable!()
   }
  }
  83=>{
    t.aim=O(bal);t.cast(c);t.zone(bal,Library);assert_eq!(*t.g.player(B).library.last().unwrap(),t.last(bal));
    t.target(db,SH,P(B));t.tokens("Jace",0);t.next();t.target(db,SH,P(B));let j=t.tokens("Jace",1)[0];t.ctr(j,1);t.target(db,SH,P(B));t.ctr(j,1);t.next();t.target(db,SH,P(B));t.ctr(j,2);t.tokens("Jace",1);
  }
  94|115|126..=132=>{
    let x=t.cast(c);let j=t.tokens("Jace",1)[0];let k=match i{94=>1,115=>3,130=>2,132=>7,_=>5};t.ctr(j,k);
    assert_eq!(t.g.activated_of(j).len(),if matches!(i,115|128|129){2}else{3});
    match i{
     94=>{t.index(j,0);t.ctr(j,0);t.next();t.index(j,2);t.ctr(j,2);t.life(41,39);}
     115=>{t.has(x,"Flash");t.act(x);t.zone(x,Graveyard);let z=t.extra(db,BEAR);t.countercast(db,z);t.zone(z,Battlefield);let y=t.extra(db,BEAR);t.countercast(db,y);t.zone(y,Graveyard)}
     126=>{t.index(j,2);t.ctr(j,2);t.follow(db,MEM);t.target(db,SH,P(B));t.life(40,36);t.target(db,SH,P(B));t.life(40,34)}
     127=>{let mut no=t.clone();no.yes=false;no.index(j,2);no.ctr(j,3);no.tokens("Beast",0);no.pt(mem,1,1);t.pref=MEM;t.index(j,2);t.ctr(j,3);t.zone(mem,Graveyard);let z=t.token("Beast",4,4);t.has(z,"Trample")}
     128=>{let mut no=t.clone();no.index(j,0);no.ctr(j,4);assert_eq!(no.hand(A),0);t.index(j,1);t.ctr(j,2);assert_eq!(t.hand(A),2)}
     129=>{let f=t.extra(db,"Forest");let d=t.extra(db,"Plains");let k=t.extra(db,"Island");t.land(f);assert!(!t.can(d));t.index(j,0);t.life(41,40);t.ctr(j,4);assert!(t.can(d));t.land(d);assert!(!t.can(k));}
     130=>{t.index(j,2);t.ctr(j,3);assert_eq!(t.g.player(A).pool.count(mtg_engine::mana::Color::R.index()),1)}
     131=>{t.act_if(j,|a|matches!(a,Action::Activate{index:2,choices,..}if choices.targets.iter().flatten().copied().eq([O(bal),P(B)])));t.ctr(j,1);assert_eq!(t.g.obj(bal).damage,2);t.life(40,38)}
     132=>{t.index(j,2);t.ctr(j,3);let z=t.token("Beast",4,4);t.has(z,"Trample")}
     _=>unreachable!()
    }
  }
  13=>{
    let x=t.aura(c,bear);t.group(&[bear,mem]);t.phase(A,Step::EndCombat);t.zone(bear,Graveyard);assert_eq!(t.g.obj(x).attached_to,Some(mem));t.tap(mem,false);t.life(40,37);
    t.declare(A);assert_eq!(t.g.turn,9);t.hit(mem);t.zone(mem,Graveyard);t.zone(x,Graveyard);t.life(40,36)
  }
  16=>{
   let land=*t.g.battlefield.iter().rev().find(|&&x|t.name(x)=="Forest").unwrap();let x=t.aura(c,land);
   assert!(!t.legal(x).iter().any(|a|matches!(a,Action::Activate{..})));t.next();t.act(land);t.tap(land,true);t.token("Caribou",0,1);t.act(x);t.tokens("Caribou",0);t.life(41,40)
  }
  20=>{t.aura(c,bear);let mut no=t.clone();no.yes=false;no.hit(bear);no.life(40,38);assert_eq!(no.hand(B),2);
   t.hit(bear);t.life(40,40);assert_eq!(t.hand(B),1);assert_eq!(t.g.player(B).graveyard.len(),1)}
  21=>{let x=t.aura(c,bear);t.tap(bear,true);t.ctr(x,3);
    for k in [2,1,0]{t.up();t.tap(bear,true);t.ctr(x,k);t.pt(bear,2,2);assert!(!t.kw(bear,"Flying"))}
    t.up();t.zone(x,Graveyard);t.tap(bear,false);t.ctr(bear,1);t.pt(bear,3,3);t.has(bear,"Flying");t.next();t.has(bear,"Flying")}
  24|45=>{let land=t.find(A,"Forest");let x=t.aura(c,land);t.has(land,"Haste");assert!(t.kind(land,"Spirit")&&t.g.characteristics(land).types.has(mtg_engine::card::CardType::Land));if i==45{t.pt(land,4,5);t.has(land,"Vigilance")}else{t.pt(land,3,3)}
     t.target(db,"Stone Rain",O(land));t.zone(x,Graveyard);t.zone(land,Battlefield);assert!(!t.g.is_creature(land));t.has(land,"Indestructible");
     t.next();assert!(!t.kw(land,"Indestructible"));t.target(db,"Stone Rain",O(land));t.zone(land,Graveyard)}
  25=>{let x=t.aura(c,bear);t.pt(bear,5,4);t.has(bear,"Haste");let mut atk=t.clone();atk.declare(A);assert!(atk.g.clone().submit(A,Action::DeclareAttackers{attackers:vec![]}).is_err());atk.hit(bear);atk.life(40,35);
     for v in [4,3]{t.target(db,"Disenchant",O(t.last(x)));t.zone(x,Graveyard);t.pt(bear,2,2);t.tgt(t.last(x),O(bear));t.zone(x,Battlefield);assert_eq!(t.g.obj(t.last(x)).attached_to,Some(bear));t.pt(bear,v,v-1);t.next()}}
  34=>{let x=t.cast(c);t.pt(x,2,2);t.has(x,"Flying");t.target(db,"Murder",O(x));t.zone(x,Graveyard);t.next();let y=t.extra(db,"Pacifism");
    let mut decline=t.clone();decline.yes=false;decline.pick=Some(0);decline.activate_x(decline.last(x),2);decline.zone(x,Exile);decline.zone(y,Hand);let mut small=t.clone();small.activate_x(small.last(x),1);small.zone(x,Exile);small.zone(y,Hand);
    t.activate_x(t.last(x),2);let z=t.last(x);if t.trace{t.zones();}t.pt(z,4,4);assert_eq!(t.g.obj(t.last(y)).attached_to,Some(z));t.target(db,"Pacifism",O(z));t.pt(z,6,6);t.target(db,"Disenchant",O(t.last(y)));t.pt(z,4,4)}
  66=>{t.aura(c,bear);let mut no=t.clone();no.yes=false;no.follow(db,"Raise the Alarm");no.tokens("Soldier",2);no.tokens("Bear",0);
    t.follow(db,"Raise the Alarm");for z in t.tokens("Bear",2){t.pt(z,2,2);assert_eq!(t.name(z),BEAR)}t.follow(db,"Raise the Alarm");t.tokens("Bear",2);t.tokens("Soldier",2);t.next();t.follow(db,"Raise the Alarm");t.tokens("Bear",4);}
  76=>{t.spell(c,P(B));for k in ["Clue","Food","Junk"]{t.tokens_of(B,k,1);}t.tokens("",0);
    let mut no=t.clone();no.yes=false;no.phase(B,Step::BeginCombat);no.until(|g|matches!(g.pending(),Decision::DeclareAttackers{..})||g.step==Step::Main2);
    assert!(no.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![(bal,P(A))]}).is_err());
    for _ in 0..2{t.add(db,B,"Island",Battlefield);}t.declare(B);t.run(Action::DeclareAttackers{attackers:vec![(bal,P(A))]});t.phase(B,Step::Main2);t.life(36,40);
    assert_eq!(t.g.battlefield.iter().filter(|&&z|t.name(z)=="Island"&&t.g.obj(z).controller==B&&t.g.obj(z).tapped).count(),3)}
  84=>{let enchanted=t.find(B,"Glorious Anthem");t.aura(c,enchanted);
     let mut no=t.clone();no.yes=false;no.phase(B,Step::Upkeep);no.life(40,38);no.tap(no.find(B,"Island"),false);
     for k in 0..=3{let mut u=t.clone();for _ in 1..k{u.add(db,B,"Island",Battlefield);}
       u.until(|g|matches!(g.pending(),Decision::PickOptions{purpose:Purpose::PayCost,..}));assert_eq!(u.g.pending().player(),Some(B));u.play(Action::yes(true));
       u.until(|g|matches!(g.pending(),Decision::PickNumber{purpose:Purpose::PayCost,..}));assert!(matches!(u.g.pending(),Decision::PickNumber{player:B,min:0,max,..} if max==k.max(1)));u.play(Action::PickNumber{n:k});u.until(ready);u.life(40,38+k.min(2));
       assert_eq!(u.g.battlefield.iter().filter(|&&x|u.g.obj(x).controller==B&&u.name(x)=="Island"&&u.g.obj(x).tapped).count(),k as usize);
       u.until(|g|g.pending().player()==Some(A));u.target(db,SH,P(B));u.life(40,36+k.min(2));}}
  97=>{t.aura(c,bear);t.pt(bear,2,5);t.target(db,SH,P(A));t.life(40,40);assert_eq!(t.g.obj(bear).damage,2);t.target(db,SH,O(mem));t.pt(mem,1,1);assert_eq!(t.g.obj(bear).damage,4);t.next();t.target(db,SH,P(A));t.life(38,40);assert_eq!(t.g.obj(bear).damage,0)}
  104=>{let s=t.g.player(A).graveyard[0];let g=t.g.player(B).graveyard[0];let x=t.aura(c,s);
     let mut no=t.clone();no.yes=false;no.pick=Some(0);no.follow(db,"Divination");no.zone(s,Graveyard);no.life(40,40);assert_eq!(no.g.obj(x).attached_to,Some(s));
     let mut f=row["fixture"].clone();f["players"][0]["graveyard"]=serde_json::to_value([SH]).unwrap();f["players"][1]["graveyard"]=serde_json::to_value(Vec::<&str>::new()).unwrap();let mut none=T::in_fixture(db,f);let shock=none.g.player(A).graveyard[0];let aura=none.aura(none.g.player(A).hand[0],shock);none.follow(db,"Divination");none.life(40,38);none.zone(shock,Exile);none.zone(aura,Graveyard);
     t.pref="Giant Growth";t.follow(db,"Divination");t.life(40,38);t.zone(s,Exile);assert_eq!(t.g.obj(x).attached_to,Some(g));assert_eq!(t.hand(A),2)}
  137=>{let x=t.aura(c,bear);t.pt(bear,4,4);t.target(db,SH,P(A));t.life(40,40);assert_eq!(t.g.obj(bear).damage,2);t.target(db,"Pacifism",O(bear));t.pt(bear,6,6);
    let boot=t.follow(db,"Swiftfoot Boots");t.tgt(boot,O(bear));t.pt(bear,8,8);t.next();t.target(db,"Disenchant",O(x));t.pt(bear,2,2);t.target(db,SH,P(A));t.life(38,40)}

  0=>{t.pref="Merfolk";let x=t.cast(c);let m=t.token("Merfolk",1,1);let g=t.token("Goblin",1,1);t.token("Human",1,1);
    assert!(!t.legal(x).iter().any(|a|matches!(a,Action::Activate{..})));t.next();t.group(&[m,g,bear]);let mut miss=t.clone();miss.tgt(x,O(g));miss.zone(x,Graveyard);miss.pt(g,1,1);assert!(!miss.kw(g,"Deathtouch"));
    t.tgt(x,O(m));t.zone(x,Graveyard);t.ctr(m,3);t.pt(m,4,4);t.has(m,"Deathtouch");t.phase(B,Step::Main1);t.pt(m,4,4);assert!(!t.kw(m,"Deathtouch"))}
  2=>{let x=t.cast(c);for n in [0,1,2]{let mut u=t.clone();u.num=[n,0,0,0];u.act(x);u.tap(x,true);assert_eq!(u.pc(A),2-n);if n==0{u.tokens("",0);}else{u.token("Aetherborn",n,n);}}}
  4=>{let x=t.cast(c);t.phase(A,Step::BeginCombat);let z=t.token("Alien",1,1);t.has(z,"Haste");t.ctr(x,1);t.declare(A);assert!(t.g.clone().submit(A,Action::DeclareAttackers{attackers:vec![]}).is_err());
      t.main2();t.life(40,39);t.next();t.phase(A,Step::BeginCombat);let ts=t.tokens("Alien",2);t.ctr(x,2);let y=*ts.iter().find(|&&v|v!=z).unwrap();t.pt(z,1,1);t.pt(y,2,2);t.ctr(y,1);}
  10=>{let mut no=t.clone();no.yes=false;let w=no.cast(c);let r=no.token("Rebel",2,2);assert_eq!(no.g.obj(w).attached_to,Some(r));
     t.aim=O(mem);let x=t.cast(c);let z=t.tokens("",1)[0];assert_eq!(t.g.obj(x).attached_to,Some(z));if t.trace{t.zones()}assert_eq!(t.g.card_view(z).name,MEM);t.pt(z,1,1);
     t.yes=false;t.tgt(x,O(bear));assert_eq!(t.g.obj(x).attached_to,Some(bear));t.pt(z,2,2);assert!(t.kind(z,"Rebel"));}
  14=>{let x=t.cast(c);t.follow(db,"Raise the Alarm");for z in t.tokens("Soldier",2){t.has(z,"Haste")}assert!(!t.kw(x,"Haste"));
     let mut no=t.clone();no.pick=Some(0);no.phase(A,Step::BeginCombat);let m=no.token("Myr",2,1);no.has(m,"Haste");no.tokens("Soldier",2);
     t.pref="Phyrexian Myr Token";t.phase(A,Step::BeginCombat);for z in t.tokens("Myr",3){t.pt(z,2,1);t.has(z,"Haste");assert!(t.kind(z,"Phyrexian"))}}
  17=>{let x=t.cast(c);for z in t.tokens("Insect",2){t.pt(z,1,1)}t.next();
    let mut no=t.clone();no.yes=false;no.pick=Some(0);no.attack(x);no.tokens("Insect",2);no.tokens("Curse",0);
    t.attack(x);t.tokens("Insect",1);let curse=t.tokens("Curse",1)[0];assert_eq!(t.g.curses_on(B),vec![curse]);t.main2();t.life(40,38);t.phase(B,Step::Upkeep);t.life(40,37);
    t.phase(A,Step::Main1);t.attack(x);t.tokens("Insect",0);t.tokens("Curse",2);t.phase(B,Step::Upkeep);t.life(40,33);
    let mut u=T::four(row,db);let card=u.g.player(A).hand[0];let x=u.cast(card);u.phase(B,Step::Main1);u.phase(A,Step::Main1);let bear=u.find(A,BEAR);let d=PlayerId(2);
    u.declare(A);u.run(Action::DeclareAttackers{attackers:vec![(bear,P(B)),(x,P(d))]});let curse=u.tokens("Curse",1)[0];assert_eq!(u.g.curses_on(d),vec![curse]);assert!(u.g.curses_on(B).is_empty());u.phase(B,Step::Upkeep);assert_eq!(u.hp(B),38);u.phase(d,Step::Upkeep);assert_eq!(u.hp(d),37);}
  26=>{t.follow(db,"Sanctum of Stone Fangs");t.cast(c);let prior=t.tokens("Monk",2);for &m in &prior{t.pt(m,1,1)}
     t.follow(db,"Honden of Seeing Winds");t.tokens("Monk",3);for m in prior{t.pt(m,2,2)}t.phase(B,Step::Main1);for m in t.tokens("Monk",3){t.pt(m,1,1)}}
  27=>{let x=t.cast(c);assert!(!t.kw(x,"Indestructible"));let mut no=t.clone();no.end();no.tokens("Horse",0);
    t.follow(db,"Sacred Nectar");t.end();t.life(44,40);let z=t.token("Horse",5,5);t.has(z,"Indestructible");t.target(db,"Murder",O(z));t.pt(z,5,5)}
  33=>{let x=t.cast(c);let w=t.tokens("Wizard",5);for &z in &w{t.pt(z,1,1);assert!(t.kind(z,"Human"))}t.act(x);assert_eq!(t.hand(A),6);t.pt(x,12,12);for z in w{t.pt(z,7,7)}t.pt(bear,2,2);t.phase(B,Step::Main1);t.pt(x,6,6)}
  38=>{let x=t.cast(c);t.target(db,SH,O(mem));let f=t.token("Fox",2,2);t.has(f,"Vigilance");t.target(db,SH,O(bear));let m=t.token("Moonfolk",1,2);t.has(m,"Flying");
      let y=t.follow(db,MEM);t.target(db,SH,O(y));let r=t.token("Rat",1,1);t.has(r,"Lifelink");t.next();t.act(x);for z in [f,m,r,x]{t.ctr(z,1)}t.ctr(bal,0);
      let z=t.follow(db,MEM);t.target(db,SH,O(z));t.tokens("Fox",2);}
  39=>{let x=t.cast(c);t.has(x,"Trample");t.next();let mut u=t.clone();t.group(&[x,bear,mem]);let z=t.token("Dinosaur",2,2);t.has(z,"Trample");t.tap(z,true);t.main2();t.life(40,23);
     u.mode=1;u.group(&[x,bear,mem]);for z in u.tokens("Vampire",2){u.pt(z,1,1);u.has(z,"Lifelink");u.tap(z,false)}u.main2();u.life(40,25)}
  42=>{let x=t.cast(c);t.life(46,40);assert_eq!(t.hand(A),5);for z in t.tokens("Bat",3){t.pt(z,2,1);t.has(z,"Flying")}
    t.pref="Bat Token";t.end();t.life(44,40);t.tokens("Bat",2);assert_eq!(t.hand(A),4);
    t.target(db,"Disenchant",O(x));t.zone(x,Graveyard);t.life(38,40);assert_eq!(t.hand(A),1);t.tokens("Bat",0);assert_eq!(t.g.permanents_of(A).iter().filter(|&&id|t.g.is_creature(id)).count(),1)}
  43=>{for (m,role) in ["Royal","Sorcerer","Monster"].into_iter().enumerate(){
     let mut u=t.clone();u.mode=m;let x=u.cast(c);let y=u.tokens("Role",1)[0];assert_eq!(u.g.obj(y).attached_to,Some(x));assert!(u.name(y).contains(role),"{}",u.name(y));u.pt(x,3,4);
     if m==2{u.has(x,"Trample")}let z=u.follow(db,MEM);u.pt(z,2,2);u.tokens("Role",2);u.follow(db,"Raise the Alarm");u.tokens("Role",2);
     if m==1{u.next();let top=*u.g.player(A).library.last().unwrap();u.declare(A);u.play(Action::DeclareAttackers{attackers:vec![(x,P(B))]});u.until(|g|matches!(g.pending(),Decision::Arrange{purpose:Purpose::Scry,..}));assert!(matches!(u.g.pending(),Decision::Arrange{player:A,cards,..} if cards==[top]));u.play(Action::Arrange{piles:vec![vec![],vec![top]]});u.until(ready);assert_eq!(u.g.player(A).library[0],top)}
     if m==0{u.yes=false;u.enemy_spell(db,SH,x);u.zone(x,Battlefield);assert_eq!(u.g.obj(x).damage,0);}}
  }
  44=>{t.cast(c);let x=t.last(c);t.ctr(x,3);t.pt(x,3,3);let ids=t.g.player(A).graveyard.clone();t.next();t.aim=O(ids[1]);t.attack(x);
    t.zone(ids[0],Exile);t.zone(ids[1],Graveyard);let z=t.token("Bear",2,2);t.tap(z,true);t.main2();t.life(40,35);t.tokens("",0);}
  49=>{let x=t.cast(c);t.end();let r=t.tokens_of(B,"Rat",1)[0];t.pt(r,1,1);t.has(r,"Deathtouch");t.next();t.attack(x);assert!(!t.blocks(x,r));t.main2();t.target(db,SH,O(r));t.ctr(x,1);t.pt(x,3,3);t.ctr(bear,0)}
  68=>{let x=t.cast(c);let b=t.follow(db,"Typhoid Rats");t.target(db,SH,O(b));t.ctr(x,0);t.target(db,SH,O(mem));t.ctr(x,1);t.next();t.act(x);t.ctr(x,0);let z=t.tokens("",1)[0];let v=t.g.card_view(z);assert!((1..=3).contains(&v.power.unwrap())&&(1..=3).contains(&v.toughness.unwrap()));let s=t.add(db,B,"Swamp",Battlefield);t.zone(s,Battlefield);t.next();t.attack(z);assert!(!t.blocks(z,bal))}
  85=>{let x=t.cast(c);t.follow(db,"Raise the Alarm");t.tokens("Soldier",2);t.token("Frog",1,1);t.act(x);t.ctr(x,1);t.pt(x,3,4);t.tokens("Frog",0);t.tokens("Soldier",2);}
  86=>{let x=t.cast(c);t.follow(db,BAL);t.tokens("",0);t.next();
   for m in [0,1]{let mut u=t.clone();u.mode=m;u.follow(db,"Serra Angel");let z=if m==0{u.token("Beast",3,3)}else{let bird=u.token("Bird",2,2);u.has(bird,"Flying");bird};
    for id in [x,z]{let mut v=u.clone();v.yes=false;v.enemy_spell(db,SH,id);v.zone(id,Battlefield);assert_eq!(v.g.obj(id).damage,0);}}
  }
  87=>{let x=t.cast(c);t.ctr(x,1);let g=t.tokens_of(B,"Goblin",1)[0];t.pt(g,1,1);t.next();let mut u=t.clone();t.act(x);t.ctr(x,0);t.tap(x,true);let k=t.token("Knight",2,2);let red=t.extra(db,SH);assert!(t.g.clone().submit(A,Action::cast(red,vec![O(k)])).is_err());t.pt(k,2,2);
      let mana=u.g.legal_mana_actions(A,&|id|id==x);assert_eq!(mana.len(),1,"legal mana choices");u.play(mana[0].clone());assert!(matches!(u.g.pending(),Decision::PickNumber{player:A,min:1,max:1,..}));assert!(u.g.clone().submit(A,Action::PickNumber{n:0}).is_err());u.play(Action::PickNumber{n:1});u.until(ready);u.ctr(x,0);assert_eq!(u.g.player(A).pool.total(),1);
      let mut v=T::four(row,db);let x=v.cast(v.g.player(A).hand[0]);v.ctr(x,3);for p in 1..4{v.tokens_of(PlayerId(p),"Goblin",1);}v.next();v.num[0]=2;v.mana(x);v.ctr(x,1);assert_eq!(v.g.player(A).pool.total(),2);}
  105=>{let x=t.cast(c);t.has(x,"Flying");t.has(x,"Lifelink");t.follow(db,"Sacred Nectar");assert_eq!(t.pc(A),4);t.next();let h=t.hand(A);t.activate_x(x,3);t.tap(x,true);assert_eq!(t.pc(A),1);assert_eq!(t.hand(A),h+3)}
  107=>{let x=t.cast(c);t.has(x,"FirstStrike");let mut no=t.clone();no.attack(mem);no.life(40,40);t.attack(bear);t.life(40,37);t.next();t.group(&[bear,x]);t.life(40,32)}
  116=>{let x=t.cast(c);t.end();t.pt(bal,3,3);t.pt(drake,1,1);t.ctr(bear,0);t.ctr(bal,1);t.phase(B,Step::End);t.pt(bal,2,2);t.zone(drake,Graveyard);t.token("Slug",1,1);
       t.until(|g|g.pending().player()==Some(A));let slug=t.tokens("Slug",1)[0];t.act_if(x,|a|matches!(a,Action::Activate{choices,..}if choices.sacrifice.contains(&slug)||choices.cost_picks.iter().flatten().any(|&z|z==slug)));t.tokens("Slug",0);assert_eq!(t.hand(A),1);}
  124=>{let x=t.cast(c);let j=t.tokens("Book",1)[0];t.has(j,"Hexproof");let mut empty=t.clone();empty.next();let before=empty.hand(A);empty.tgt(x,O(j));assert_eq!(empty.hand(A),before);assert_eq!(t.name(j),"Volo's Journal");t.follow(db,BEAR);t.follow(db,BEAR);t.follow(db,DRAKE);t.next();let h=t.hand(A);t.tgt(x,O(j));t.tap(x,true);assert_eq!(t.hand(A),h+2)}
  134=>{let x=t.cast(c);let s=t.token("Snail",1,1);t.follow(db,"Typhoid Rats");t.ctr(s,1);t.pt(s,2,2);t.tokens("Snail",1);t.act(x);t.tokens("Snail",0);t.life(40,38);assert_eq!(t.hand(A),2)}
  142=>{let x=t.cast(c);t.has(x,"FirstStrike");let mut no=t.clone();no.phase(A,Step::BeginCombat);no.tokens("",0);
      for k in [1,3]{let mut u=t.clone();for _ in 0..k{u.add(db,A,"Plains",Battlefield);u.follow(db,"Elite Vanguard");}u.phase(A,Step::BeginCombat);for z in u.tokens("Knight",2){u.pt(z,2,2);u.has(z,"Haste");u.has(z,"Trample");assert!(u.kind(z,"Human"))}assert_eq!(u.hand(A),usize::from(k==3))}}

  15=>{let d=t.g.player(A).hand[1];let mut none=t.clone();none.yes=false;none.cast(c);none.life(40,40);none.zone(mem,Battlefield);none.zone(d,Hand);for m in [0,1]{let mut u=t.clone();u.mode=m;u.pref=SH;let x=u.cast(c);u.life(40,38);if m==0{u.zone(mem,Graveyard);u.zone(d,Hand)}else{u.zone(d,Graveyard);u.zone(mem,Battlefield)}
    u.next();u.act_if(x,|a|matches!(a,Action::Activate{index,choices,..}if *index==1-m&&choices.targets.iter().flatten().any(|&z|z==P(B))));u.tap(x,true);u.life(40,36);u.zone(mem,Graveyard);u.zone(d,Graveyard)}}
  18=>{let gob=t.g.player(A).hand[1];let mut no=t.clone();no.cast(gob);no.target(db,SH,O(no.last(gob)));assert!(!no.can(c));
    let mut board=t.clone();board.cast(gob);board.act_if(c,|a|matches!(a,Action::Cast{..}));board.zone(gob,Exile);board.target(db,"Murder",O(board.last(c)));board.zone(gob,Hand);
    t.act_if(c,|a|matches!(a,Action::Cast{..}));let x=t.last(c);t.zone(gob,Exile);t.pt(x,5,5);let mut instant=t.clone();instant.phase(A,Step::BeginCombat);assert!(!instant.legal(x).iter().any(|a|matches!(a,Action::Activate{..})));t.pref=BAL;t.act_if(x,|a|matches!(a,Action::Activate{choices,..} if choices.cost_picks.iter().flatten().any(|&id|id==x)));t.ctr(x,2);t.pt(x,3,3);t.life(39,40);t.ctr(bal,2);t.pt(bal,2,2);t.target(db,"Unsummon",O(x));t.zone(gob,Hand);t.zone(x,Hand)}
  28=>{let leader=t.retain(db,"Rafiq of the Many");let x=t.cast(c);let z=t.token("Hero",3,3);t.has(z,"Lifelink");assert!(t.kind(z,"Performer"));assert_eq!(t.g.obj(x).attached_to,Some(z));
    t.next();let l=t.cast(leader);t.pt(l,5,5);t.has(l,"Lifelink");t.tgt(x,O(l));t.pt(z,1,1);assert!(!t.kw(z,"Lifelink"));t.pt(l,5,5);t.has(l,"Lifelink");assert!(t.kind(l,"Performer"))}
  29|89=>{let mut normal=t.clone();let x=normal.cast(c);if i==29{normal.pt(x,7,7);normal.has(x,"Vigilance");normal.has(x,"Trample")}else{normal.pt(x,2,2);normal.has(x,"Flanking");let s=normal.extra(db,"Murder");assert!(normal.g.clone().submit(A,Action::cast(s,vec![O(x)])).is_err());}
    t.act(c);t.zone(c,Exile);let steps=if i==29{4}else{3};assert_eq!(t.g.obj(t.last(c)).counters.values().sum::<i32>(),steps);
    for k in 1..=steps{t.up();if k<steps{t.zone(c,Exile);assert_eq!(t.g.obj(t.last(c)).counters.values().sum::<i32>(),steps-k);}
      if i==29{for z in t.tokens("Dinosaur",k as usize){t.has(z,"Flying");t.has(z,"Haste");if k==steps{t.pt(z,3,3);t.has(z,"Trample");t.has(z,"Vigilance")}else{t.pt(z,2,2)}}}else if k<steps{t.tokens("Knight",0);}}
    t.zone(c,Battlefield);if i==89{let z=t.token("Knight",2,2);t.has(z,"Flanking");t.has(z,"Haste");t.phase(A,Step::Main1);let mut a=t.clone();let pac=a.extra(db,"Pacifism");assert!(a.g.submit(A,Action::cast(pac,vec![O(z)])).is_err(),"Protection from white must prevent targeting");
    a.zone(pac,Hand);a.zone(z,Battlefield);
    // The same white Aura can enchant the original Knight (protection from black).
    a.spell(pac,O(a.last(c)));a.zone(pac,Battlefield);a.zone(z,Battlefield);}}
  46=>{let x=t.cast(c);t.tgt(x,O(bear));for kw in ["FirstStrike","Trample","Haste"]{t.has(bear,kw)}t.index(x,0);t.tokens("",0);
    t.next();let sword=t.follow(db,"Sword of Kaldra");let shield=t.follow(db,"Shield of Kaldra");t.index(x,0);let k=t.token("Avatar",9,9);assert_eq!(t.name(k),"Kaldra");for z in [x,sword,shield]{assert_eq!(t.g.obj(z).attached_to,Some(k))}t.has(k,"Indestructible");assert!(!t.kw(bear,"Haste"))}
  47=>{t.cast(c);t.token("Soldier",1,1);t.follow(db,"The Birth of Meletis");t.tokens("Soldier",2);t.tokens("Angel",0);t.next();t.tokens("Angel",0);t.next();let z=t.token("Angel",4,4);t.has(z,"Vigilance");t.has(z,"Flying")}
  52=>{let x=t.cast(c);t.has(x,"Flying");t.has(x,"Lifelink");let u=t.extra(db,BEAR);let d=t.extra(db,DRAKE);let f=t.extra(db,"Forest");t.pref=BEAR;let mut land=t.clone();
     let before=t.land_taps();let gy=t.add(db,A,"Think Twice",Graveyard);let flashback=t.legal(gy).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.flashback)).unwrap();t.play(flashback);t.until(|g|matches!(g.pending(),Decision::PickCards{purpose:Purpose::CastCard,..}));assert!(matches!(t.g.pending(),Decision::PickCards{player:A,options,min:0,max:1,..} if options==[u]));let mut skip=t.clone();skip.pick=Some(0);skip.until(ready);skip.zone(u,Hand);skip.zone(f,Hand);t.until(ready);t.zone(gy,Exile);t.zone(u,Battlefield);t.zone(d,Hand);t.zone(f,Hand);assert_eq!(t.land_taps()-before,3);
     land.play(Action::cast(u,vec![]));land.until(ready);land.zone(f,Hand);land.pref="Forest";land.hand_grave(db,"Think Twice");land.zone(d,Hand);land.zone(f,Battlefield)}
  54=>{let mut no=t.clone();no.yes=false;no.cast(c);assert_eq!(no.g.obj(bear).controller,A);let x=t.cast(c);t.has(x,"Vigilance");assert_eq!((t.g.obj(bear).controller,t.g.obj(bal).controller),(B,A));t.next();t.hit(x);t.tap(x,false);assert_eq!((t.g.obj(bear).controller,t.g.obj(mem).controller,t.g.obj(bal).controller),(A,B,A))}
  55=>{let elf=t.add(db,B,"Llanowar Elves",Battlefield);t.countercast(db,c);let x=t.last(c);t.pt(x,7,7);t.phase(B,Step::Upkeep);let z=t.token("Squirrel",1,1);assert!(t.kind(z,"Serpent")&&t.kind(z,"Phyrexian"));let mut locked=t.clone();assert_eq!(locked.g.legal_mana_actions(B,&|a|a==elf).len(),1);
     locked.until(|g|g.pending().player()==Some(A));locked.tgt(x,O(elf));locked.phase(B,Step::Main1);locked.tokens("Squirrel",0);assert!(locked.g.legal_mana_actions(B,&|a|a==elf).is_empty());locked.declare(B);assert!(locked.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![]}).is_err());assert!(locked.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![(elf,P(A))]}).is_ok());
     let mut u=t.clone();
     u.until(|g|g.pending().player()==Some(A));u.act_if(x,|a|matches!(a,Action::Activate{choices,..}if choices.modes==[1]));u.has(x,"Indestructible");u.tokens("Squirrel",0);u.phase(A,Step::Main1);assert!(!u.kw(x,"Indestructible"));
     t.phase(A,Step::Main1);t.tokens("Squirrel",2);let h=t.hand(A);t.hit(z);assert_eq!(t.hand(A),h+1);t.tgt(x,O(bal));t.tokens("Squirrel",1);}
  56=>{t.pref="Swamp";t.cast(c);t.zone(c,Graveyard);t.life(40,37);assert_eq!(t.hand(B),1);let dead=t.last(c);t.next();t.pref=BEAR;
    t.act_if(dead,|a|matches!(a,Action::Cast{choices,..}if choices.alt==Some(mtg_engine::decision::AltCast::Escape)));let x=t.last(c);t.pt(x,6,6);assert_eq!(t.g.player(A).exile.len(),5);t.life(40,37);
    t.next();t.pref="Forest";t.attack(x);t.life(40,34)}
  60=>{let x=t.cast(c);t.has(x,"Flying");let mut plain=t.clone();plain.next();plain.attack(x);assert!(plain.blocks(x,drake));
    let mut ring=t.clone();let spell=ring.add(db,B,"Birthday Escape",Hand);ring.add(db,B,"Island",Battlefield);ring.phase(B,Step::Main1);ring.pref=DRAKE;ring.cast(spell);assert_eq!(ring.g.seat_markers(B).ring_bearer,Some(drake));ring.phase(A,Step::Main1);ring.attack(x);assert!(!ring.blocks(x,drake));
    for count in 1..=8{t.add(db,A,"Mountain",Battlefield);t.target(db,SH,P(B));for z in t.tokens("Wraith",count){t.has(z,"Menace");if count==8{t.pt(z,9,9)}else{t.pt(z,3,3)}}}
    t.pt(x,9,9);t.phase(B,Step::Main1);t.pt(x,4,3);for z in t.tokens("Wraith",8){t.pt(z,3,3)}}
  62=>{let x=t.cast(c);t.has(x,"Flying");t.next();t.token("Gamer",1,1);t.next();t.tokens("Clue",1);t.next();t.tokens("Treasure",1);t.next();t.zone(x,Battlefield);assert_ne!(t.last(x),x);t.next();t.tokens("Gamer",2);}
  69=>{let x=t.cast(c);t.up();t.tokens("Food",3);t.up();for z in t.tokens("Performer",2){t.pt(z,2,2)}t.up();assert_eq!(t.g.player(A).graveyard.len(),1);assert_eq!(t.hand(A),2);t.up();t.life(25,40);t.zone(x,Graveyard)}
  73=>{let ids=t.g.player(A).graveyard.clone();t.cast(c);let check=|u:&T|{let h=&u.g.player(A).hand;assert_eq!(h.iter().filter(|&&k|u.g.characteristics(k).types.has(mtg_engine::card::CardType::Land)).count(),1);assert_eq!(h.len(),2)};
     check(&t);let mut same=t.clone();same.target(db,"Regrowth",O(ids[0]));assert_eq!(same.hand(A),3);t.next();let h=t.hand(A);t.target(db,"Regrowth",O(ids[0]));assert_eq!(t.hand(A),h+2);t.target(db,"Regrowth",O(ids[1]));assert_eq!(t.hand(A),h+4)}
  82=>{t.cast(c);t.hit(mem);assert_eq!(t.pc(A),2);let mut no=t.clone();no.num=[0,0,0,0];no.end();no.tokens("",0);assert_eq!(no.pc(A),2);t.end();assert_eq!(t.pc(A),0);let z=t.tokens("Vehicle",1)[0];assert_eq!(t.name(z),"Nalaar Aetherjet");t.has(z,"Flying");t.next();t.act(z);t.pt(z,2,2)}
  91=>{let leader=t.retain(db,"Rafiq of the Many");let x=t.cast(c);t.has(x,"Reach");t.has(x,"Defender");let k=t.land_taps();let l=t.cast(leader);t.pt(l,3,3);assert_eq!(t.land_taps()-k,3);for z in t.tokens("",3){t.pt(z,1,1);assert_eq!(t.g.characteristics(z).colors.len(),5);assert!(t.g.characteristics(z).types.has(mtg_engine::card::CardType::Artifact))}}
  98=>{let x=t.cast(c);t.has(x,"Flying");t.has(x,"Menace");t.next();t.attack(x);assert_eq!((t.pc(A),t.pc(B)),(2,2));t.main2();t.target(db,"Tome Scour",P(B));for z in t.tokens("Zombie",3){t.pt(z,2,2);assert!(t.kind(z,"Mutant"))}t.target(db,"Tome Scour",P(B));t.tokens("Zombie",3);}
  100=>{let x=t.cast(c);t.has(x,"Flying");t.has(x,"Lifelink");t.next();t.hit(x);t.life(44,38);t.target(db,"Murder",O(x));t.zone(x,Graveyard);let curse=t.tokens("Curse",1)[0];assert_eq!(t.name(curse),"Selenia's Curse");assert_eq!(t.g.curses_on(B),vec![curse]);t.target(db,SH,P(B));t.life(44,34);t.target(db,SH,P(A));t.life(42,34);t.target(db,"Disenchant",O(curse));assert!(t.g.curses_on(B).is_empty());t.next();t.target(db,SH,P(B));t.life(42,32);
    let mut u=T::four(row,db);let x=u.cast(u.g.player(A).hand[0]);let d=PlayerId(3);u.aim=P(d);u.target(db,"Murder",O(x));assert_eq!(u.g.curses_on(d),u.tokens("Curse",1));u.target(db,SH,P(d));assert_eq!(u.hp(d),36);u.target(db,SH,P(B));assert_eq!(u.hp(B),38);}
  102=>{let mut cycling=t.clone();cycling.activate_x(c,3);cycling.zone(c,Graveyard);assert_eq!(cycling.hand(A),1);let s=cycling.token("Shark",3,3);cycling.has(s,"Flying");
     t.cast(c);t.follow(db,MEM);t.tokens("",0);t.follow(db,"Divination");let z=t.token("Shark",3,3);t.has(z,"Flying");assert_eq!(t.hand(A),2)}
  103=>{let x=t.cast(c);let dog=t.token("Dog",2,2);assert_eq!(t.name(dog),"Tiny");t.has(dog,"Trample");assert!(t.kind(dog,"Detective"));t.next();t.hit(dog);t.tokens("Food",1);t.tokens("Clue",1);t.act(x);t.pt(dog,3,3);t.ctr(dog,1);t.tokens("",2);t.ctr(x,0)}
  106=>{let mut starter=row["fixture"].clone();starter["start"]["turn"]=1.into();starter["start"]["phase"]="end".into();starter["start"]["active"]=1.into();let early=scenario::build(db,&serde_json::from_value(starter).unwrap()).unwrap();let mut t=T::new(early);t.phase(A,Step::Main1);let c=t.g.player(A).hand[0];for _ in 0..3{assert!(!t.can(c));t.next()}assert!(t.can(c));let x=t.cast(c);t.has(x,"DoubleStrike");t.has(x,"Vigilance");let mut no=t.clone();no.end();no.life(40,40);t.hand_grave(db,"Think Twice");t.end();t.life(40,38);
    }
  111=>{let x=t.cast(c);t.target(db,"Pacifism",O(bal));let z=t.token("Frog",3,3);assert_eq!(t.name(z),"Keimi");t.life(40,40);t.target(db,"Pacifism",O(mem));t.tokens("Frog",1);t.life(41,39);t.next();
     let ground=t.add(db,B,BEAR,Battlefield);t.tgt(x,O(z));t.group(&[x,z]);for y in [x,z]{assert!(!t.blocks(y,ground));assert!(t.blocks(y,drake))}}
  113=>{let x=t.cast(c);t.has(x,"Flying");t.ctr(x,3);t.pt(x,4,4);t.pick=Some(0);t.up();t.ctr(x,1);let ts=t.tokens("Tetravite",2);t.phase(A,Step::Main1);
     for z in ts{t.has(z,"Flying");t.pt(z,1,1);let mut a=t.clone();let pac=a.extra(db,"Pacifism");a.spell(pac,O(z));a.zone(pac,Graveyard);a.zone(z,Battlefield)}
     t.num=[0,0,0,0];t.pick=Some(2);t.up();t.ctr(x,3);t.tokens("Tetravite",0);}
  117=>{let mut f=row["fixture"].clone();f["players"][0]["life"]=1.into();let mut low=T::in_fixture(db,f);low.cast(low.g.player(A).hand[0]);low.target(db,SH,P(A));low.life(3,40);assert!(!low.g.player(A).lost);let x=t.cast(c);t.zone(x,Battlefield);t.target(db,SH,P(A));t.life(16,40);t.target(db,SH,P(A));t.life(18,40);let s=t.extra(db,SH);t.play(Action::cast(s,vec![P(A)]));t.until(|g|matches!(g.pending(),Decision::GameOver{..}));assert!(t.g.player(A).lost);assert_eq!(t.hp(A),20)}
  119=>{let x=t.cast(c);assert!(!t.g.is_creature(x));let a=t.follow(db,BAL);t.act_if(x,|v|matches!(v,Action::Activate{choices,..}if choices.tap.contains(&a)||choices.cost_picks.iter().flatten().any(|&id|id==a)));t.ctr(x,4);assert!(!t.g.is_creature(x));t.act(x);t.ctr(x,6);t.has(x,"Flying");t.pt(x,4,3);
    t.next();t.attack(x);let z=t.token("Illusion",4,3);t.has(z,"Flying");t.tap(z,true);t.main2();t.life(40,32);t.tokens("Illusion",0);}
  121=>{for k in 0..=2 {let mut f=row["fixture"].clone();let lands=match k{0=>["Mountain","Mountain"],1=>["Forest","Forest"],_=>["Forest","Mountain"]};f["players"][0]["battlefield"]=serde_json::to_value(lands).unwrap();let mut u=T::in_fixture(db,f);let card=u.g.player(A).hand[0];u.act_if(card,|v|matches!(v,Action::Cast{choices,..}if choices.alt==Some(mtg_engine::decision::AltCast::Evoke)));u.zone(card,Graveyard);u.life(if k==1{42}else{40},if k==0{37}else{40});assert_eq!(u.hand(A),usize::from(k==1));assert_eq!(u.land_taps(),2);}
      let x=t.cast(c);t.pt(x,4,4);t.life(42,37);assert_eq!(t.hand(A),1);assert_eq!(t.g.player(A).library.len(),24)}
  123=>{let mut f=row["fixture"].clone();f["players"][0]["life"]=10.into();let mut pay=T::in_fixture(db,f);pay.aim=O(pay.find(B,BAL));pay.num[0]=3;let hellion=pay.cast(pay.g.player(A).hand[0]);pay.life(7,40);let mut decline=pay.clone();decline.yes=false;decline.up();decline.zone(hellion,Graveyard);decline.life(7,40);
     pay.up();pay.zone(hellion,Battlefield);assert_eq!(pay.land_taps(),7);pay.up();pay.zone(hellion,Battlefield);assert_eq!(pay.land_taps(),0);
     t.aim=O(bal);t.num=[3,0,0,0];let x=t.cast(c);t.life(37,40);assert_eq!(t.g.obj(bal).damage,3);t.up();t.zone(x,Graveyard)}
  135=>{let x=t.cast(c);t.mana(x);assert_eq!(t.g.player(A).pool.total(),1);t.next();t.target(db,"Scar",O(bal));t.ctr(x,1);t.target(db,"Scar",O(bear));t.ctr(x,2);t.act(x);t.zone(x,Graveyard);for z in t.tokens("Scarecrow",2){t.pt(z,2,2);t.tap(z,true)}}
  140=>{let x=t.cast(c);t.has(x,"Vigilance");t.has(x,"Trample");let mut no=t.clone();no.yes=false;no.mode=1;no.end();no.tokens_of(B,"",0);no.declare(B);assert!(no.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![(bal,P(A))]}).is_ok());
     let mut solo=t.clone();solo.alt=Some(1);solo.end();solo.tokens_of(B,"",0);solo.tokens_of(A,"",1);solo.declare(B);assert!(solo.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![(bal,P(A))]}).is_ok());
     t.end();for p in [A,B]{let z=t.tokens_of(p,"",1)[0];assert_eq!(t.name(z),"Sanctum");t.tap(z,true)}
     t.phase(B,Step::Main1);t.until(|g|matches!(g.pending(),Decision::DeclareAttackers{..})||g.step==Step::Main2);assert!(t.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![(bal,P(A))]}).is_err());t.phase(A,Step::Main1);let z=t.tokens("",1)[0];assert_eq!(t.g.legal_mana_actions(A,&|x|x==z).len(),5);t.mana(z);assert_eq!(t.g.player(A).pool.total(),1);t.mode=1;t.declare(B);assert!(t.g.clone().submit(B,Action::DeclareAttackers{attackers:vec![(bal,P(A))]}).is_ok());}

  1=>{t.cast(c);t.zone(c,Hand);assert_eq!(t.g.seat_markers(A).dungeon.unwrap().0,"Tomb of Annihilation");
     for _ in 0..4{if t.g.dungeons_completed(A)>0{break}t.next();t.cast(t.last(c));t.zone(c,Hand);}
     assert_eq!(t.g.dungeons_completed(A),1);t.next();let x=t.cast(t.last(c));t.pt(x,5,5);t.next();
     let mut no=t.clone();no.yes=false;no.attack(x);no.token("Zombie",2,2);t.pref=BAL;t.attack(x);t.zone(bal,Graveyard);t.tokens("Zombie",0);}
  40=>{let mut u=t.clone();let dead=t.g.player(A).graveyard[0];let x=t.cast(c);t.has(x,"Flying");t.zone(dead,Hand);t.spell(t.last(dead),O(bal));let z=t.token("Spirit",3,1);t.has(z,"Flying");
     let room=u.room();u.mode=1;u.cast(c);u.zone(dead,Graveyard);let token=u.token("Spirit",3,1);u.has(token,"Flying");assert!(u.name(room).contains("Locker Room"))}
  50|74|101=>{let mut kinds=std::collections::BTreeSet::new();
    for seed in 0..60{
      let mut u=T::seeded(row,db,seed);let c=u.g.player(A).hand[0];let x=u.cast(c);
      match i{
       50=>{u.act(x);u.zone(x,Graveyard);let z=u.tokens("",1)[0];u.tap(z,true);let k=u.name(z).to_string();assert!(!u.legal(z).iter().any(|a|matches!(a,Action::Activate{..}|Action::ActivateMana{..})));u.next();
         let bear=u.find(A,BEAR);let bal=u.find(B,BAL);
         match k.as_str(){
          "Banana Token"=>{let choices=u.g.legal_mana_actions(A,&|id|id==z);assert_eq!(choices.len(),2);for wanted in [mtg_engine::mana::Color::R,mtg_engine::mana::Color::G]{let mut v=u.clone();let a=choices.iter().find(|a|matches!(a,Action::ActivateMana{color:Some(c),..}if *c==wanted)).unwrap().clone();v.run(a);v.tokens("",0);v.life(42,40);assert_eq!(v.g.player(A).pool.count(wanted.index()),1)}u.run(choices[0].clone());}
          "Shell"=>{u.tgt(z,P(B));u.life(40,38)}
          "Star"=>{u.tgt(z,O(bear));u.has(bear,"Deathtouch");u.has(bear,"Indestructible");u.phase(B,Step::Main1);assert!(!u.kw(bear,"Indestructible"))}
          "Best Shell"=>{u.tgt(z,O(bal));u.zone(bal,Graveyard)}
          _=>panic!("unknown item {k}")
         }
         u.tokens("",0);kinds.insert(k);if kinds.len()==4{break}
       }
       74=>{u.up();let z=u.tokens("Human",1)[0];u.has(z,"Haste");let k=if u.kind(z,"Cleric"){u.pt(z,2,1);u.has(z,"Lifelink");"Cleric"}else if u.kind(z,"Warrior"){u.pt(z,3,1);u.has(z,"Trample");"Warrior"}else{assert!(u.kind(z,"Rogue"));u.pt(z,1,2);u.life(40,39);"Rogue"};kinds.insert(k.into());if kinds.len()==3{break}}
       101=>{let z=u.tokens("Vehicle",1)[0];assert_eq!(u.name(z),"The Blackjack");u.next();u.act(z);u.pt(z,3,3);u.has(z,"Flying");u.hit(z);u.life(40,37);
         let coins=u.events.iter().filter_map(|e|if let Event::CoinFlipped{player,won,..}=e{assert_eq!(*player,A);Some(*won)}else{None}).collect::<Vec<_>>();assert_eq!(coins.len(),1);
         for treasure in u.tokens("Treasure",if coins[0]{2}else{0}){u.tap(treasure,true)}kinds.insert(coins[0].to_string());if kinds.len()==2{break}}
       _=>unreachable!()
      }
    }
    assert_eq!(kinds.len(),match i{50=>4,74=>3,_=>2})
  }
  51=>{t.cast(c);let mut no=t.clone();no.yes=false;no.follow(db,"Raise the Alarm");no.tokens("Soldier",2);
    for m in [0,1]{let mut u=t.clone();let s=u.extra(db,"Raise the Alarm");u.play(Action::cast(s,vec![]));u.until(|g|matches!(g.pending(),Decision::PickOptions{purpose:Purpose::Optional,..}));u.play(Action::yes(true));u.yes=m==1;u.until(ready);
       let(k,p,d,kw)=if m==0{("Cat",2,2,"Haste")}else{("Dog",3,1,"Vigilance")};for z in u.tokens(k,2){u.pt(z,p,d);u.has(z,kw)}}
  }
  59=>{t.cast(c);assert!(t.g.seat_markers(A).initiative);t.tokens("Treasure",1);assert_eq!(t.g.seat_markers(A).dungeon.unwrap().0,"Undercity");
    t.declare(B);t.run(Action::DeclareAttackers{attackers:vec![(bal,P(A))]});t.phase(B,Step::Main2);assert!(t.g.seat_markers(B).initiative);t.next();t.attack(bear);t.tokens("Treasure",2);t.main2();assert!(t.g.seat_markers(A).initiative);
    for _ in 0..5{if t.g.dungeons_completed(A)>0{break}t.next()}assert_eq!(t.g.dungeons_completed(A),1);let d=t.token("Dragon",5,5);t.has(d,"Flying")}
  67=>{let mut f=row["fixture"].clone();let enemy=f["players"][1].clone();f["players"].as_array_mut().unwrap().extend([enemy.clone(),enemy]);
     for m in [0,1]{let game=scenario::build(db,&serde_json::from_value(f.clone()).unwrap()).unwrap();let mut u=T::new(game);u.mode=m;u.cast(u.g.player(A).hand[0]);
       for direction in [m,1-m]{u.declare(A);let attacker=u.find(A,BEAR);for n in 1..4{let ok=u.g.clone().submit(A,Action::DeclareAttackers{attackers:vec![(attacker,P(PlayerId(n)))]}).is_ok();assert_eq!(ok,n==if direction==0{1}else{3});}u.mode=1-m;u.next()}
     }
  }
  70=>{let mut won=false;for seed in 0..60{let mut u=T::seeded(row,db,seed);let c=u.g.player(A).hand[0];u.cast(c);let mut no=u.clone();let mut minus=u.clone();u.follow(db,"Contact Other Plane");let rolled=u.events.iter().find_map(|e|if let Event::DiceRolled{result,..}=e{Some(*result)}else{None}).unwrap();
       if rolled==6{no.yes=false;no.follow(db,"Contact Other Plane");no.tokens("Zombie",0);no.life(40,40);assert!(no.events.iter().any(|e|matches!(e,Event::DiceRolled{result:5,..})));minus.mode=1;minus.follow(db,"Contact Other Plane");minus.tokens("Zombie",0);minus.life(39,40);assert!(minus.events.iter().any(|e|matches!(e,Event::DiceRolled{result:4,..})));let z=u.token("Zombie",2,2);assert!(u.kind(z,"Employee"));u.life(39,40);u.follow(db,"Contact Other Plane");u.life(39,40);won=true;break}else{u.tokens("Zombie",0);}}
       assert!(won)}
  92=>{let spellbook=["Faith's Fetters","Inspiring Cleric","Invoke the Divine","Ritual of Rejuvenation"].map(|n|db.script_text(n).unwrap());let lib=mtg_engine::db::CardLibrary::new(CardDb::from_texts(spellbook.iter().map(|s|s.as_str())));t.g.set_card_library(std::sync::Arc::new(lib));
    for(m,n)in ["Faith's Fetters","Inspiring Cleric","Invoke the Divine","Ritual of Rejuvenation"].into_iter().enumerate(){let mut option=t.clone();option.mode=m;option.cast(c);let h=option.g.player(A).hand[0];assert_eq!(option.name(h),n);assert_eq!(option.hand(A),1);option.end();option.tokens("Avatar",0);option.next();assert!(!option.legal(h).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.alt.is_some())));}
     t.mode=1;let x=t.cast(c);t.has(x,"Lifelink");assert_eq!(t.hand(A),1);let h=t.g.player(A).hand[0];assert_eq!(t.name(h),"Inspiring Cleric");let cost=t.land_taps();t.act_if(h,|a|matches!(a,Action::Cast{choices,..}if choices.alt.is_some()));assert_eq!(cost,t.land_taps());t.life(44,40);t.end();t.token("Avatar",4,4);}
  93=>{let x=t.cast(c);for k in 1..=4{
     t.add(db,A,"Island",Battlefield);t.add(db,A,"Forest",Battlefield);t.target(db,"Twiddle",O(x));t.tap(x,true);match k{1=>{t.token("Human",1,1);},2=>{let z=t.token("Spirit",1,1);t.has(z,"Flying")},3=>{let z=t.token("Angel",4,4);t.has(z,"Flying")},4=>{t.tokens("",3);},_=>unreachable!()}
     t.target(db,"Gather Courage",O(bear));t.tap(x,false);
    }t.next();t.target(db,"Twiddle",O(x));t.tokens("Human",2);}
  109=>{let x=t.cast(c);let h=t.token("Hero",1,1);assert_eq!(t.g.obj(x).attached_to,Some(h));assert!(t.kind(h,"Shaman"));t.tgt(x,O(bear));assert!(t.kind(bear,"Shaman"));assert!(!t.kind(h,"Shaman"));let mut skip=t.clone();skip.pick=Some(0);let y=skip.extra(db,"Nyxborn Courser");skip.hit(bear);skip.life(40,38);skip.zone(y,Hand);
    for (n,pow,en) in [(BAL,4,false),("Nyxborn Courser",2,true)]{let mut u=t.clone();u.pref=n;let y=u.extra(db,n);u.hit(bear);u.zone(y,Battlefield);u.tap(u.last(y),en);assert!(!u.events.iter().any(|e|matches!(e,Event::Tapped{card} if *card==u.last(y))));u.life(40,38-if en{pow}else{0})}}
  120=>{let x=t.cast(c);t.has(x,"Vigilance");let r=t.room();t.ctr(x,1);t.act(r);t.ctr(x,2);t.target(db,"Battlegrowth",O(x));t.ctr(x,3);t.next();t.target(db,"Murder",O(x));t.zone(x,Graveyard);let z=t.token("Spirit",3,3);t.has(z,"Flying")}
  125=>{let x=t.cast(c);let mut no=t.clone();no.yes=false;no.follow(db,"Contact Other Plane");assert_eq!(no.g.obj(x).damage,0);no.tokens("",0);t.follow(db,"Contact Other Plane");assert_eq!(t.g.obj(x).damage,1);let z=t.token("Dragon",5,4);assert!(t.kind(z,"Spirit"));t.next();t.hit(z);t.life(40,35);t.tokens("Dragon",0);}

  _=>panic!("missing scenario for {n}")
 }
}
