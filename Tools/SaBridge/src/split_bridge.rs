//! SA split cards have one physical printing, even with a selected face.
//! Bind choices to the native face index. A name can occur on several cards.
use super::{cast_path, printing, Answer, Menu, Printing, Selection};
use mtg_engine::{
    card::{faces::FormEffect, Effect, Layout},
    Action, Game, ObjectId, PlayerId, Zone,
};
use serde_json::Value;

const FUSED: usize = 2;
pub(crate) fn split(g: &Game, id: ObjectId) -> bool {
    let o = g.obj(id);
    !o.form.face_down && o.card.layout == Layout::Split && o.card.faces.len() == 2
}
pub(crate) fn room(g: &Game, id: ObjectId) -> bool {
    split(g, id) && g.obj(id).card.types.has_subtype("Room")
}
fn face_field(p: &Printing, k: usize, prefix: &str) -> &'static str {
    p.script.split("\nALTERNATE\n").nth(k)
        .and_then(|s| s.lines().find_map(|line| line.strip_prefix(prefix)))
        .unwrap_or("")
}
fn price(p: &Printing, k: usize) -> String {
    if k == FUSED {
        return format!("{}{}", price(p, 0), price(p, 1));
    }
    face_field(p, k, "ManaCost:").split_whitespace().map(|s| match s.as_bytes() {
        [a,b] if b"WUBRG".contains(a) && b"WUBRGP".contains(b) =>
            format!("{{{}/{}}}", *a as char, *b as char),
        _ => format!("{{{s}}}"),
    }).collect()
}
fn zh(p: &Printing, k: usize) -> &'static str {
    p.zh.split(" // ").nth(k).unwrap_or(p.zh)
}
pub(crate) fn rules(p: &Printing, k: usize) -> &'static str {
    let tag = match k { 0 => "SplitLeft", 1 => "SplitRight", _ => return p.self_trigger };
    p.chain.and_then(|c| c.trigger_texts.iter().find_map(|(key,v)| (*key == tag).then_some(*v)))
        .unwrap_or(p.self_trigger)
}
pub(crate) fn current(g: &Game, id: ObjectId) -> usize {
    let o = g.obj(id);
    o.card.faces.iter().position(|f| f.name == o.def.name).unwrap_or(FUSED)
}
pub(super) fn display_name(g: &Game, id: ObjectId, p: &Printing) -> &'static str {
    zh(p, current(g, id))
}
pub(crate) fn effect_source(g:&Game,id:ObjectId) -> Option<ObjectId> {
    let host = g.effect_host(id);
    (host!=id && split(g,host)).then_some(host)
}
fn triggered_face(g:&Game, id:ObjectId, trigger:Option<usize>) -> usize {
    if let Some(host) = effect_source(g,id) {
        let name=&g.obj(id).card.name;
        return g.obj(host).card.faces.iter().position(|f|f.name==*name).unwrap_or_else(||current(g,host));
    }
    let o = g.obj(id);
    match trigger {
        Some(i) if o.form.unlocked == [true,true] && i < o.def.triggers.len() =>
            usize::from(i >= o.card.faces[0].triggers.len()),
        _ => current(g, id),
    }
}
pub(crate) fn stack_text(g: &Game, id: ObjectId, p: &Printing, trigger: Option<usize>) -> &'static str {
    rules(p,triggered_face(g,id,trigger))
}
pub(crate) fn choice_face(g:&Game, id:ObjectId) -> usize {
    if let Some(r) = &g.resolving {
        let source=r.item.source;
        if source==id || effect_source(g,source)==Some(id) {
            return triggered_face(g,source,r.item.ctx.more.as_ref().and_then(|m|m.trigger_index))
        }
    }
    let trigger=g.placing.as_ref().filter(|p|p.trigger.source==id)
        .and_then(|p|p.trigger.ctx.more.as_ref()?.trigger_index);
    triggered_face(g,id,trigger)
}
pub(super) fn choice_text(g:&Game,id:ObjectId)->&'static str {
    let p=printing(&g.obj(id).card.name);
    rules(p,choice_face(g,id))
}
pub(super) fn has_x(g:&Game, id:ObjectId, k:usize) -> bool {
    g.obj(id).card.faces.iter().enumerate().any(|(i,f)| (k == FUSED || k == i) && f.mana_cost.x > 0)
}
pub(super) fn faces(g:&Game, who:PlayerId, path:&cast_path::Path, m:&mut Menu) -> Result<(),String> {
    let card = path.card;
    let p = printing(&g.obj(card).card.name);
    let actions = g.legal_actions_of_card(who,card);
    m.kind = "dialog";
    m.message = "getAbilityToPlay".into();
    let mut extra = FUSED + 1;
    for k in 0..=FUSED {
        let mut seen = vec![];
        for a in &actions {
            let Action::Cast{choices:c,..} = a else {continue};
            if c.face != Some(k) {continue}
            let mode = (c.kicked,c.assist,c.alt,c.optional_costs.clone());
            if seen.contains(&mode) {continue}
            let option = if seen.is_empty() {k} else {extra += 1; extra - 1};
            seen.push(mode.clone());
            let answer = if c.targets.is_empty() && c.modes.is_empty() && !has_x(g,card,k) {
                cast_path::finish(g,who,a)
            } else {
                let mut next = path.clone();
                next.split_face = Some(k);
                next.payment_mode = Some(mode);
                Answer::CastPath(next)
            };
            let kind = if k == FUSED {"融咒"} else if k == 1 && p.script.contains("K:Aftermath") {"余响"}
                else {"施放"};
            m.push(format!("choice:{option}"),format!("{kind} · {} {}",zh(p,k),price(p,k)),answer);
        }
    }
    if m.choices.is_empty() {return Err("当前没有可施放的分割牌牌面".into())}
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}

// The cost example present in an enumerated action must not silently sacrifice
// the first creature. Preserve both the chosen door/half and all target slots.
pub(super) fn sacrifice(g:&Game, a:&Action) -> Option<Action> {
    let Action::Cast{card,choices} = a else {return None};
    if choices.face != Some(1) || g.obj(*card).card.name != "Start // Finish" {return None}
    let mut c = choices.clone();
    c.cost_picks.clear();
    c.sacrifice.clear();
    Some(Action::Cast{card:*card,choices:c})
}
pub(super) fn cost(g:&Game, who:PlayerId, a:&Action, sel:&Selection, m:&mut Menu) -> Result<(),String> {
    let Action::Cast{card,choices} = a else {return Err("缺少余响费用来源".into())};
    let paid = |id| {
        let mut c = choices.clone();
        c.sacrifice = vec![id];
        Action::Cast{card:*card,choices:c}
    };
    let pool:Vec<_> = g.permanents_of(who).into_iter()
        .filter(|&id| g.check_action(who,&paid(id)).is_ok()).collect();
    m.kind = "InputSelectCardsFromList";
    m.message = "作为施放此咒语的额外费用，牺牲一个生物。".into();
    m.bottom = 1;
    m.card_choices(g,&pool,sel,1);
    if let [id] = sel.cards.as_slice() {
        if pool.contains(id) { m.push("ok","确认牺牲",Answer::Submit(paid(*id))); }
    }
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}

// Native ability indices are compacted as doors unlock. Inspect the actual
// effect, so ability index 0 can unlock the right door as well as the left.
fn door(g:&Game, a:&Action) -> Option<usize> {
    let Action::Activate{source,index,..} = a else {return None};
    g.activated_of(*source).get(*index)?.ability.nodes.iter().find_map(|n| match n.effect {
        Effect::Form(FormEffect::UnlockDoor(k)) => Some(k), _ => None
    })
}
pub(super) fn unlock(g:&Game, who:PlayerId, id:ObjectId, m:&mut Menu) -> Result<(),String> {
    let p = printing(&g.obj(id).card.name);
    m.kind = "dialog";
    m.message = "one: Choose Room to unlock".into();
    for a in g.legal_actions_of_card(who,id) {
        let Some(k) = door(g,&a) else {continue};
        if g.obj(id).form.unlocked[k] {continue}
        m.push(format!("choice:{k}"),format!("解锁 · {} {}",zh(p,k),price(p,k)),Answer::Submit(a));
    }
    if m.choices.is_empty() {return Err("当前没有可解锁的门".into())}
    m.push("cancel","取消",Answer::PermanentMenu(None));
    Ok(())
}

// Only overlay visible split cards and chooser previews. Keep the physical
// printing key and object ID so targets, graveyard copies and art stay bound.
fn overlay(p:&Printing, k:usize, view:&mut Value) {
    if k == FUSED {
        view["name"] = p.name.into();
        view["stateName"] = "Original".into();
        view["currentType"] = view["originalType"].clone();
    } else {
        view["name"] = face_field(p,k,"Name:").into();
        view["stateName"] = (if k == 0 {"LeftSplit"} else {"RightSplit"}).into();
        view["currentType"] = face_field(p,k,"Types:").into();
    }
    view["currentRules"] = rules(p,k).into();
    view["manaCost"] = price(p,k).into();
    view["backFace"] = false.into();
}
pub(crate) fn card(g:&Game, id:ObjectId, view:&mut Value) {
    let o = g.obj(id);
    let p = printing(&o.card.name);
    let l = face_field(p,0,"Types:");
    let r = face_field(p,1,"Types:");
    view["originalName"] = p.name.into();
    view["originalType"] = if l == r {l.into()} else {format!("{l} // {r}").into()};
    view["originalManaCost"] = format!("{} // {}",price(p,0),price(p,1)).into();
    view["originalRules"] = p.self_trigger.into();
    let k = current(g,id);
    overlay(p,k,view);
    if k == FUSED && o.zone != Zone::Stack {
        view["manaCost"] = view["originalManaCost"].clone();
    }
    if room(g,id) {
        view["room"] = true.into();
        view["leftRoom"] = o.card.faces[0].name.as_str().into();
        view["rightRoom"] = o.card.faces[1].name.as_str().into();
        view["leftRoomUnlocked"] = o.form.unlocked[0].into();
        view["rightRoomUnlocked"] = o.form.unlocked[1].into();
        if o.zone == Zone::Battlefield && !o.form.unlocked.iter().any(|v| *v) {
            // A Room put onto the battlefield without being cast is nameless.
            view["name"] = "".into();
            view["currentRules"] = "".into();
            view["manaCost"] = "".into();
        }
    }
}
fn cast_face(answer:&Answer) -> Option<usize> {
    match answer {
        Answer::CastPath(path) => path.split_face,
        Answer::Submit(Action::Cast{choices,..}) | Answer::Pay(Action::Cast{choices,..}) => choices.face,
        _ => None,
    }
}
pub(crate) fn preview(g:&Game, id:ObjectId, k:usize, source:&mut Value) {
    let p = printing(&g.obj(id).card.name);
    overlay(p,k,source);
}
pub(crate) fn spell_menu(g:&Game, path:&cast_path::Path, m:&Menu, mut source:Value, req:&mut Value) -> Result<(),String> {
    let id = path.card;
    if source["faceDown"] == true {return Err("分割牌来源不可见".into())}
    if let Some(k) = path.split_face {
        preview(g,id,k,&mut source);
    } else {
        for (opt,choice) in req["options"].as_array_mut().ok_or("缺少分割牌选项")?.iter_mut().zip(&m.choices) {
            let Some(k) = cast_face(&choice.answer) else {continue};
            let mut face = source.clone();
            preview(g,id,k,&mut face);
            opt["faceKind"] = "main".into();
            opt["castingFace"] = face;
        }
    }
    req["sourceCardId"] = (id.0+1).into();
    req["sourceCard"] = source;
    Ok(())
}
pub(crate) fn doors(g:&Game,id:ObjectId,m:&Menu,req:&mut Value)->Result<(),String>{
    let source = req["sourceCard"].clone();
    req["selectionPurpose"] = "roomDoor".into();
    for (opt,choice) in req["options"].as_array_mut().ok_or("缺少隔间选项")?.iter_mut().zip(&m.choices) {
        let Answer::Submit(a) = &choice.answer else {continue};
        let Some(k) = door(g,a) else {continue};
        let mut face = source.clone();
        preview(g,id,k,&mut face);
        opt["card"] = face;
        opt["modeCost"] = price(printing(&g.obj(id).card.name),k).into();
    }
    Ok(())
}

// On a split card a target slot belongs to the chosen spell, or to the
// concatenated spells when fused. Never collapse the slots to a single target.
pub(super) fn score(g: &Game, who: PlayerId, action: &Action) -> Option<i32> {
    use mtg_engine::Target;
    let Action::Cast { card, choices: c } = action else { return None };
    if !split(g, *card) { return None; }
    let face = c.face?;
    let p = printing(&g.obj(*card).card.name);
    let names = |k| face_field(p,k,"Name:");
    let mut value = if face == FUSED { 5 } else { 3 };
    if has_x(g,*card,face) {
        if c.x == 0 && !matches!(names(face),"Punishment") { return Some(0); }
        value += c.x.min(12) as i32;
    }
    let first_slots = if face==FUSED {
        match names(0) {
            "Flesh" | "Rise" => 2,
            "Beck" | "Profit" | "Ready" | "Start" | "Gallifrey Falls" => 0,
            _ => 1,
        }
    } else {0};
    for (i, slot) in c.targets.iter().enumerate() {
        let (k,j) = if face!=FUSED {(face,i)} else if i<first_slots {(0,i)} else {(1,i-first_slots)};
        let friendly = match names(k) {
            "Boom" | "Blood" | "Fight" | "Flying Kick" | "Thrash" | "Rise" => j==0,
            "Flesh" | "Explosion" => j==1,
            "Appeal" | "Armed" | "Dangerous" | "Assure" | "Liberate" | "Claim" | "Fame"
            | "Colossus" | "Destined" | "Lead" | "Double Jump" | "Dirty" | "Find"
            | "No More" | "Give" | "Take" | "Integrity" | "Leave" | "Death" | "Onward"
            | "Victory" | "Prepare" | "Protect" | "Replicate" | "Revival" | "Said"
            | "Stand" | "Status" | "Toil" | "Wax" => true,
            _ => false,
        };
        for t in slot {
            let owner = match t {Target::Object(id)=>g.obj(*id).controller,Target::Player(p)=>*p};
            if matches!(names(k),"Expansion"|"Cooperate"|"Pull") { value += 1; continue; }
            if (owner==who || g.same_team(who,owner))!=friendly { return Some(0); }
            value+=4;
        }
    }
    Some(value)
}
