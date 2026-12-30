//! Only the local campaign host can supply this typed setup.
//! No rule text or paths are read from a save or from an opponent.
use super::*;

#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Expedition {
    own_life: i32,
    enemy_life: i32,
    enemy_extra_cards: u8,
    plane: Option<String>,
    traits: Vec<String>,
    #[serde(default)]
    carry: Vec<String>,
}

impl Expedition {
    pub(super) fn install(&self, g:&mut Game, db:&mut mtg_engine::CardDb, ids:&mut Printings) -> Result<(),String>{
        if self.own_life<=0 || self.enemy_life<=0 || self.enemy_extra_cards>1 ||
            self.carry.len()>500 ||
            self.traits.iter().collect::<std::collections::HashSet<_>>().len()!=self.traits.len() ||
            self.traits.iter().filter(|s|s.as_str()=="rogue_cursed_insight.txt").count()!=self.enemy_extra_cards as usize {
            return Err("远征生命或特质无效".into());
        }
        g.players[0].life=self.own_life;
        g.players[1].life=self.enemy_life;
        if self.enemy_extra_cards==1 {g.set_expedition_insight();}
        for file in &self.traits {
            if file.starts_with("rogue_npc_gonti_") {return Err("携带物品不能作为特质".into());}
            marker(g,db,ids,file)?;
        }
        for key in &self.carry {
            if key.starts_with("rogue_npc_gonti_") {
                marker(g,db,ids,key)?;
            } else {
                use mtg_engine::card::CardType::*;
                let id=physical(g,db,ids,key,Zone::Command)?;
                let types=&g.obj(id).card.types;
                if ![Artifact,Creature,Instant,Sorcery].iter().any(|&t|types.has(t)) || types.has(Land) {
                    return Err("远征携带牌类别不符".into());
                }
                g.seat.command.push(id);
                g.seat.expedition_carry.push(id);
            }
        }
        if let Some(name)=self.plane.as_deref().filter(|p|!p.is_empty()){
            use mtgb_sa::variants::{Kind,MATERIALS};
            let key=variant_printings().iter().filter_map(|(k,p)|
                (p.name==name && MATERIALS.label(k, Kind::Plane).is_ok()).then_some(*k))
                .min().ok_or_else(||format!("未知远征时空 {name}"))?;
            let (plane,_)=modes_live::resolve(db,ids,key,Kind::Plane)?;
            // A planeswalk leaves and re-enters this same plane. Its normal
            // triggers still run and the planar controller follows the turn.
            g.set_planechase(vec![vec![plane]],true);
        }
        Ok(())
    }
}

const fn trait_face(name:&'static str,zh:&'static str,rules:&'static str)->Printing{
    Printing{name,zh,script:"",chain:None,aura:None,damage:"",activation:None,modal:None,removal:"",pump:None,
        token:None,draw_activation:None,mana_risk:None,payment:"",alternate:false,copy_rules:"",
        target_text:"",self_trigger:rules}
}
// The legacy identifiers are stable save keys, never paths to executable data.
macro_rules! campaign_traits {
    ($($kind:ident => ($key:literal, $land:literal, $name:literal, $zh:literal, $hint:literal),)*) => {
        #[derive(Clone, Copy)]
        enum Trait { $($kind,)* }
        static RULES: &[(&str, &str, Printing, Trait)] = &[
            $(($key, $land, trait_face($name, $zh, $hint), Trait::$kind),)*
        ];
    }
}
include!("../variants/expedition_traits.rs");
#[path="expedition_effects.rs"]
mod effects;

#[test]
fn native_campaign_catalog() {
    let mut keys=std::collections::HashSet::new();
    let mut names=std::collections::HashSet::new();
    assert_eq!(RULES.len(),142);
    for &(key, land, ref p, id) in RULES {
        assert!(keys.insert(key) && names.insert(p.name), "{key}");
        assert!(land.is_empty() || INDEX.contains_key(land), "{land}");
        assert!(p.script.is_empty() && !p.zh.is_empty() && !p.self_trigger.is_empty(), "{key}");
        let def=effects::build(id, p.name);
        assert!(def.source.is_none() && def.name==p.name);
    }
}

pub(crate) fn face(name:&str)->Option<&'static Printing>{
    RULES.iter().find(|(_,_,p,_)|p.name==name).map(|(_,_,p,_)|p)
}

fn physical(g:&mut Game,db:&mut mtg_engine::CardDb,ids:&mut Printings,requested:&str,zone:Zone)->Result<ObjectId,String>{
    let (&key,&name)=INDEX.get_key_value(requested).ok_or_else(||format!("缺少远征印刷 {requested}"))?;
    let def=table_live::physical(db,key,name)?;
    let id=g.create_card(PlayerId(0),def,zone);
    ids.cards.insert(id,key);
    Ok(id)
}

fn marker(g:&mut Game,db:&mut mtg_engine::CardDb,ids:&mut Printings,file:&str)->Result<(),String>{
    let &(_,land,ref p,kind)=RULES.iter().find(|(f,_,_,_)|*f==file).ok_or("未知远征特质")?;
    let mut def=effects::build(kind,p.name);
    def.types.subtypes.push("ExpeditionTrait".into());
    for token in def.token_scripts() {
        def.tokens.insert(token.clone(),db.token(&token)?);
    }
    let id=g.create_card(PlayerId(0),std::sync::Arc::new(def),Zone::Command);
    g.seat.command.push(id);
    ids.cards.insert(id,"");
    match kind {
        Trait::WoundHead=>*g.seat.hand_mod.entry(PlayerId(0)).or_default()-=1,
        Trait::WoundLeftLeg=>g.seat.expedition_wound=true,
        Trait::RelicWisdom=>g.seat.expedition_wisdom=true,
        _=>{}
    }
    if !land.is_empty(){physical(g,db,ids,land,Zone::Battlefield)?;}
    Ok(())
}

/// Project decisions from a fixed, trusted trait using the normal dialogs.
/// Do not claim choices from the affected creatures or their own abilities.
pub(super) fn choice(g:&Game,sel:&Selection,m:&mut Menu)->Result<bool,String>{
    let pending=g.pending();
    let id=match &pending{
        Decision::PickOptions{source:Some(id),..} | Decision::PickCards{source:Some(id),..}
            | Decision::PickTargets{source:Some(id),..} if g.expedition_trait(*id)=>*id,
        _=>return Ok(false),
    };
    let p=printing(&g.obj(id).card.name);
    let prompt=||format!("{} · {}",p.zh,p.self_trigger);
    match pending{
        Decision::PickOptions{purpose:Purpose::Optional|Purpose::PayCost,options,min:1,max:1,..}
                if options==[Opt::Yes,Opt::No]=>{
            m.kind="InputConfirm";
            m.message=prompt();
            m.push("yes","是",Answer::Submit(Action::yes(true)));
            m.push("no","否",Answer::Submit(Action::yes(false)));
        }
        Decision::PickOptions{purpose:Purpose::TriggerMode,options,min:0,max:1,..}
                if p.name=="Henzie Trait - Henzie's Connections" && options==[Opt::Mode(0),Opt::Mode(1),Opt::Mode(2)]=>{
            m.kind="dialog";
            m.message="亨齐的人脉 · 选择一项或跳过".into();
            for (i,label) in ["派出珍宝，失去1点生命","抓一张牌，失去2点生命","派出3/2变形兽，失去3点生命"].into_iter().enumerate(){
                m.push(format!("choice:{i}"),label,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
            m.push("skip","跳过",Answer::Submit(Action::PickOptions{picks:vec![]}));
        }
        Decision::PickOptions{purpose:Purpose::ChooseColor,options,min:1,max:1,..}=>{
            use mtg_engine::mana::Color;
            m.kind="dialog";
            m.message=prompt();
            for (i,opt) in options.into_iter().enumerate(){
                let Opt::Color(color)=opt else{return Err("特质颜色无效".into())};
                let label=match color{Color::W=>"白色",Color::U=>"蓝色",Color::B=>"黑色",Color::R=>"红色",Color::G=>"绿色"};
                m.push(format!("choice:{i}"),label,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickTargets{purpose:Purpose::TriggerTargets,player,options,min,max:1,..}=>{
            m.kind="InputSelectTargets";
            m.message=prompt();
            for target in options{
                let (key,text)=target_option(g,player,target)?;
                m.push(key,text,Answer::Submit(Action::PickTargets{targets:vec![target]}));
            }
            if min==0{m.push("ok","不选择目标",Answer::Submit(Action::PickTargets{targets:vec![]}));}
        }
        Decision::PickTargets{purpose:Purpose::TriggerTargets,options,min,max,..}
                if options.iter().all(|t|matches!(t,Target::Object(_)))=>{
            m.kind="InputSelectCardsFromList";
            m.message=prompt();
            let cards=options.into_iter().filter_map(|t|if let Target::Object(id)=t{Some(id)}else{None}).collect::<Vec<_>>();
            m.card_choices(g,&cards,sel,max);
            if sel.cards.len()>=min{
                m.push("ok","确认目标",Answer::Submit(Action::PickTargets{targets:sel.cards.iter().copied().map(Target::Object).collect()}));
            }
        }
        Decision::PickCards{purpose:Purpose::Search|Purpose::Dig,options,min,max,..}=>{
            m.kind="InputSelectCardsFromList";
            m.message=prompt();
            m.card_choices(g,&options,sel,max);
            if sel.cards.len()>=min{
                m.push("ok","确认",Answer::Submit(Action::PickCards{cards:sel.cards.clone()}));
            }
        }
        _=>return Ok(false),
    }
    Ok(true)
}


// Only apply the campaign prices to actually granted keywords. Preserve
// printed prices on creatures that already have their own version.
fn owns(g: &Game, id: ObjectId, name: &str) -> bool {
    g.seat.command.iter().any(|&src| g.expedition_trait(src)
        && g.obj(src).owner == g.obj(id).owner && g.obj(src).zone == Zone::Command
        && g.obj(src).card.name == name)
}

pub(crate) fn squad(g: &Game, id: ObjectId) -> bool {
    owns(g, id, "Event Trait - Codex Astartes")
        && g.card_view(id).keywords.iter().any(|k| matches!(k, mtg_engine::card::Keyword::Squad(_)))
}

pub(crate) fn mutagen(g: &Game, id: ObjectId) -> bool {
    owns(g, id, "Event Trait - Mutagen")
        && g.card_view(id).keywords.iter().any(|k| matches!(k, mtg_engine::card::Keyword::Mutate(_)))
}

pub(crate) fn ninjutsu(g: &Game, id: ObjectId, index: usize) -> bool {
    owns(g, id, "Event Trait - Ninjutsu Mastery")
        && g.activated_of(id).get(index).is_some_and(|a| a.ability.nodes.iter().any(|n|
            matches!(n.effect, mtg_engine::card::Effect::Keyword(
                mtg_engine::card::keyword::additions::KwEffect::Ninjutsu))))
}

pub(super) fn charlatan(g: &Game, id: ObjectId) -> bool {
    g.is_commander(id) && owns(g, id, "Tyvar Trait - Charlatan Commander")
}
