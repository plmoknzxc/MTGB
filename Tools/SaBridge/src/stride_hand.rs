//! Alternative casting and hand abilities for play-entry cards. Preserve the
//! legal action (including its exact cost objects) through the choice dialog.
use super::*;
use mtg_engine::Choices;

pub(super) fn madness_cost(p: &Printing) -> Option<&'static str> {
    let c = p.chain?;
    match c.target {
        "Madness" => Some(c.cost),
        "static190" | "cast191" | "arrival198" | "active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202" | "spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202" | "trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202" => p.script.lines().find_map(|l| l.strip_prefix("K:Madness:")),
        _ => None,
    }
}
pub(super) fn suspend(p: &Printing) -> bool {
    p.chain.is_some_and(|c| {
        c.target == "Suspend" || suspend_only(p.name) || p.name == "Rousing Refrain"
            || matches!(c.target, "trigger190" | "tap190" | "cast191" | "arrival198" | "spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202") && p.script.contains("K:Suspend:")
    })
}

fn mode(g: &Game, id: ObjectId) -> Option<(&'static str, &'static str)> {
    let o = g.obj(id);
    if o.token || o.zone != Zone::Hand || o.form.face_down {
        return None;
    }
    let p = printing(&o.card.name);
    if p.name=="Blast from the Past" { return Some(("Kicker","2 R")); }
    if p.chain?.target=="active201" {
        return p.script.lines().find_map(|l|l.strip_prefix("K:Kicker:").map(|cost|("Kicker",cost)));
    }
    // Older Transmute cards retain their dedicated menu.
    if p.chain?.target == "Transmute" && p.chain?.event != "play_entry" {
        return None;
    }
    if !matches!(
        p.chain?.target,
        "Transmute" | "trigger190" | "static190" | "cast190" | "arrival191" | "trigger191" | "static191" | "cast191"
            | "arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198" | "trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202" | "spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"
    ) {
        return None;
    }
    if p.name=="Clutch of Currents"{return Some(("Awaken","4 U"));}
    if matches!(p.name,"Coastal Discovery"|"Earthen Arms"|"Mire's Malice"|"Part the Waterveil") {
        return p.script.lines().find_map(|l|l.strip_prefix("K:Awaken:").map(|cost|("Awaken",cost)));
    }
    if matches!(p.name,"Gleeful Sabotage"|"Barkshell Blessing"|"Burn Trail"|"Memory Sluice"|"Disturbing Plot"|"Ghastly Discovery") {return Some(("Conspire",""));}
    if p.name == "Fear of Abduction" {
        return Some(("Exile", ""));
    }
    if p.script.contains("\nK:Bargain\n") {
        return Some(("Bargain",""));
    }
    if matches!(p.chain?.target,"spell200"|"spell201"|"spell202") {
        if let Some(cost)=p.script.split_once("PrecostDesc$ Cleave | Cost$ ").and_then(|(_,tail)|tail.split_once(" | ").map(|(c,_)|c)) {
            return Some(("Cleave",cost));
        }
        if let Some(cost)=p.script.lines().find_map(|l|l.strip_prefix("K:Prowl:")) {
            return Some(("Prowl",cost));
        }
    }
    if p.script.contains("\nK:Assist\n") {
        return Some(("Assist", ""));
    }
    p.script.lines().find_map(|line| {
        let (key, cost) = line.strip_prefix("K:")?.split_once(':')?;
        // These two spells have exactly one target both when cast and when
        // reinforced. Swell of Courage's normal spell has no targets and
        // variable reinforce uses a different payment path.
        if key == "Reinforce" && !matches!(p.name, "Earthbrawn" | "Fowl Strike") {
            return None;
        }
        matches!(
            key,
            "Morph"
                | "Casualty"
                | "Reinforce"
                | "Transmute"
                | "Disguise"
                | "Suspend"
                | "Plot"
                | "Foretell"
                | "Blitz"
                | "Surge"
                | "Dash"
                | "Evoke"
                | "Impending"
                | "Kicker"
                | "Multikicker"
                | "Overload"
                | "Buyback"
                | "Spectacle"
                | "Offspring"
                | "Warp"
                | "Sneak"
                | "Emerge"
        )
        .then_some((key, cost))
    })
}
fn normal(a: &Action) -> bool {
    matches!(a,Action::Cast{choices,..} if !choices.kicked && choices.times==0 && choices.alt.is_none() && !choices.face_down && choices.optional_costs.is_empty() && choices.assist.is_none() && choices.cost_picks.is_empty())
}
pub(super) fn handles(g: &Game, player: PlayerId, id: ObjectId) -> bool {
    let Some((key,_))=mode(g,id) else{return false};
    key=="Multikicker" || g.legal_actions_of_card(player,id).iter().any(|a| !normal(a))
}

// A spell can gain blitz while being cast (Henzie). Its printed keywords
// alone cannot tell us which methods are legal, or what they cost.
pub(super) fn blitz_choice(g: &Game, player: PlayerId, id: ObjectId) -> bool {
    let o = g.obj(id);
    if o.token || !(matches!(o.zone, Zone::Hand | Zone::Graveyard) || (o.zone == Zone::Command && g.is_commander(id))) {
        return false;
    }
    let p = printing(&o.card.name);
    if split_bridge::split(g,id) || mutate_bridge::price(p).is_some()
        || !(o.def.mana_cost.mana_value() >= 4 && g.is_creature(id) || p.script.contains("\nK:Blitz:")) {
        return false;
    }
    let blitz = mtg_engine::decision::AltCast::Blitz;
    let probe = Choices { alt: Some(blitz), ..Choices::default() };
    g.spell_cost_parts(player, id, &probe).is_some()
        && g.legal_actions_of_card(player, id).iter()
            .any(|a| matches!(a, Action::Cast {choices,..} if choices.alt.map(mtg_engine::decision::AltCast::kind) == Some(blitz)))
}

pub(super) fn blitz_label(g: &Game, player: PlayerId, id: ObjectId, choices: &Choices) -> String {
    let cost = levels_bridge::mana(&g.spell_cost(player,id,choices));
    let discard = g.spell_cost_parts(player,id,choices).and_then(|cost| {
        cost.parts.iter().find_map(|part| match part {
            mtg_engine::card::cost::CostPart::Discard { n, .. } => Some(format!(" · 弃{n}张牌")),
            _ => None,
        })
    }).unwrap_or_default();
    format!("急袭 {cost}{discard} · 获得敏捷")
}
fn describe(g: &Game, key: &str, cost: &str, a: &Action) -> Option<String> {
    let timed = |name: &str| {
        let (n, c) = cost.split_once(':')?;
        Some(format!("{name} {n}—{}", cost_symbols(c)))
    };
    let c = cost_symbols(cost);
    match a {
        Action::Activate { .. } => match key {
            "Kicker" if matches!(a,Action::Activate{source,..} if g.obj(*source).card.name=="Blast from the Past") => Some("循环 {1}{R}".into()),
            "Suspend" => timed("延缓"),
            "Reinforce" => timed("补强"),
            "Transmute" => Some(format!("易质 {c}")),
            "Foretell" => Some("预示 {2} · 面朝下放逐".into()),
            "Plot" => Some(format!("设谋 {c}")),
            _ => None,
        },
        Action::Cast {card, choices: v} => {
            if normal(a) {
                return Some("施放".into());
            }
            // Cost object ids distinguish otherwise identical copies of the
            // same card. Do not silently pick the first legal sacrifice.
            let pick = || v.cost_picks.first()?.first().map(|&id| label(g, id));
            Some(match key {
                "Kicker" if g.obj(*card).card.name=="Blast from the Past" && v.optional_costs.contains(&0) =>
                    if v.kicked { "增幅并购回 · 额外支付 {2}{R} 和 {4}{R}".into() } else { "购回 · 额外支付 {4}{R}".into() },
                "Exile" => format!("放逐{}以施放", pick()?),
                "Cleave" if v.alt.is_some() => format!("贯通 {c}"),
                "Bargain" if !v.optional_costs.is_empty() => "加码 · 牺牲一个神器、结界或衍生物".into(),
                "Prowl" if v.alt.is_some() => format!("伺机 {c}"),
                "Assist" if v.assist.is_some() && printing(&g.obj(*card).card.name).copy_rules.contains("助力") => "助力 · 请对手协助支付".into(),
                "Assist" if v.assist.is_some() => "协力 · 请对手协助支付".into(),
                "Disguise" if v.face_down => "面朝下施放 {3} · 2/2，守护{2}".into(),
                "Morph" if v.face_down => "面朝下施放 {3} · 2/2".into(),
                "Kicker" if cost.contains(':') => {
                    // Kicker:A:B has two independent costs, keyed by kicked and
                    // optional_costs[0]. Keep each payment visible in the menu.
                    let (first, second) = cost.split_once(':')?;
                    let mut payments = Vec::new();
                    if v.kicked { payments.push(cost_symbols(first)); }
                    if v.optional_costs.contains(&0) { payments.push(cost_symbols(second)); }
                    if payments.is_empty() { return None; }
                    format!("增幅 · 额外支付 {}", payments.join(" 和 "))
                }
                "Kicker" if v.kicked && cost=="Sac<2/Land>" => "增幅 · 牺牲两个地".into(),
                "Kicker" if v.kicked && cost=="Behold<1/Dragon>" => "增幅 · 展示手上的龙牌或选择你操控的龙".into(),
                "Multikicker" if v.times > 0 => format!("多重增幅 · 支付 {} 次 {c}", v.times),
                "Kicker" if v.kicked => format!("增幅 · 额外支付 {c}"),
                "Buyback" if cost.starts_with("PayLife<3>")=>"购回 · 支付3点生命并随机弃一张牌".into(),
                "Buyback" if cost.starts_with("Discard<2/")=>"购回 · 弃两张牌".into(),
                "Buyback" if cost.starts_with("Sac<3/Island") => "购回 · 牺牲三个海岛".into(),
                "Buyback" if cost.starts_with("Sac<") => "购回 · 牺牲一个地".into(),
                "Buyback" => format!("购回 · 额外支付 {c}"),
                "Casualty" => format!("催命 {cost} · 牺牲一个力量不小于{cost}的生物"),
                "Conspire" => "协力 · 横置两个由你操控、与此咒语有共通颜色的生物".into(),
                "Awaken" if cost.contains(':') => timed("醒转")?,
                "Awaken" => format!("醒转 3 · {c}"),
                "Spectacle" => format!("揭幕 {c}"),
                "Overload" if v.alt.is_some() => format!("超载 {c}"),
                "Offspring" if !v.optional_costs.is_empty() => format!("繁生 · 额外支付 {c}"),
                "Emerge" => format!("化生 {c} · 牺牲{}", label(g, *v.sacrifice.first()?)),
                "Evoke" if cost.starts_with("ExileFromHand<") => format!("呼魂 · 放逐{}", pick()?),
                "Sneak" => format!("奇袭 {c} · 将{}移回手上", pick()?),
                "Impending" => timed("隐现")?,
                "Evoke" => format!("呼魂 {c}"),
                "Dash" => format!("掩袭 {c}"),
                "Surge" => format!("潮涌 {c}"),
                "Blitz" => blitz_label(g, g.obj(*card).owner, *card, v),
                "Warp" => format!("跃迁 {c}"),
                _ => return None,
            })
        }
        _ => None,
    }
}
pub(super) fn fill(g: &Game, p: PlayerId, s: &Selection, m: &mut Menu) -> Result<bool, String> {
    let Some(id) = s.hand_menu else {
        return Ok(false);
    };
    let Some((key, cost)) = mode(g, id) else {
        return Ok(false);
    };
    m.kind = "dialog";
    m.message = "getAbilityToPlay".into();
    let mut actions = g.legal_actions_of_card(p, id);
    // The action list may contain just a witness for a repeatable cost.
    // Marshal's Anthem chooses its targets later, on entry.
    if key=="Multikicker" {
        let Some(Action::Cast{choices,..})=actions.iter().find(|a| normal(a)) else {
            return Err("缺少多重增幅的基础施放方式".into());
        };
        actions=(0..=999).map(|times| {
            let mut choices=choices.clone();
            choices.times=times;
            Action::Cast{card:id,choices}
        }).take_while(|a|g.check_action(p,a).is_ok()).collect();
    }
    actions.sort_by_key(|a| !normal(a));
    // The option label identifies the casting method, not the chosen opponent.
    // A duel can have one forced target while a larger table has several.
    let choose_cast_target = actions.iter().filter(|a| normal(a))
        .filter(|a| matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().count()==1))
        .take(2).count() == 2;
    for action in actions {
        let text = describe(g, key, cost, &action).ok_or("无法识别手牌的施放方式")?;
        if !m.choices.iter().any(|c| c.label == text) {
            m.push(
                format!("choice:{}", m.choices.len()),
                text,
                if matches!(key,"Kicker"|"Assist"|"Cleave") && cast_path::handles(printing(&g.obj(id).card.name))
                    && matches!(action,Action::Cast{..}) {
                    let Action::Cast{choices,..}=&action else {unreachable!()};
                    let mut path=cast_path::Path::new(id);
                    path.payment_mode=Some((choices.kicked,choices.assist,choices.alt,choices.optional_costs.clone()));
                    Answer::CastPath(path)
                } else if normal(&action)&&cast_path::handles(printing(&g.obj(id).card.name)){
                    Answer::CastPath(cast_path::Path::new(id))
                } else if choose_cast_target && normal(&action) {
                    // The method button is shared by all legal targets. Never
                    // commit the first witness (e.g. an Aura with plot).
                    Answer::Aim(id,false)
                } else if key=="Reinforce" {
                    Answer::Aim(id,!normal(&action))
                } else if key=="Conspire" && !normal(&action) && single_target(&action).is_none() {
                    Answer::Pay(action)
                } else if key=="Awaken" && normal(&action) && single_target(&action).is_none() {
                    Answer::Submit(action)
                } else if key=="Awaken" {
                    Answer::Aim(id,!normal(&action))
                } else if matches!(key,"Casualty"|"Bargain") && single_target(&action).is_some() {
                    // Both the normal and the copied spell require the player's target.
                    Answer::Aim(id,!normal(&action))
                } else if (matches!(key,"Casualty"|"Bargain") || key=="Buyback" && cost.starts_with("Sac<")
                    || key=="Kicker" && cost=="Behold<1/Dragon>") && !normal(&action) {
                    Answer::Pay(action)
                } else if (matches!(key, "Kicker" | "Overload" | "Suspend" | "Spectacle" | "Buyback" | "Conspire" | "Transmute")
                    || matches!(g.obj(id).card.name.as_str(),"Grip of the Roil"|"Clutch of the Undercity"|"Demon Bolt"))
                    && matches!(action,Action::Cast{..}) && single_target(&action).is_some()
                    && printing(&g.obj(id).card.name).chain.is_some_and(|c| matches!(c.target, "cast191" | "spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"))
                {
                    Answer::Aim(id, key != "Suspend" && !normal(&action))
                } else {
                    Answer::Submit(action)
                },
            );
        }
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(true)
}

// An activated ability in hand is not a casting cost. Keep the exact
// legal action, including X and the index for dual typecycling.
pub(super) fn hand_ability(g: &Game, id: ObjectId, a: &Action) -> Option<String> {
    let Action::Activate { index, choices, .. } = a else { return None };
    let script = printing(&g.obj(id).card.name).script;
    if let Some(label) = mode(g,id).and_then(|(k,c)| describe(g,k,c,a)) {
        return Some(label);
    }
    if cycling::available(script) {
        let line = cycling::option(script, *index as usize);
        let label = cycling::label(line);
        return Some(if label.contains("{X}") {
            format!("{label} · X = {}", choices.x)
        } else { label });
    }
    script.lines().find_map(|l| {
        let (key,cost) = l.strip_prefix("K:")?.split_once(':')?;
        describe(g,key,cost,a)
    })
}

// Free casting is a separate legal cost, not permission to spend the emblem
// automatically on the printed cost. Preserve that choice when picking targets.
pub(super) fn draft_costs(g: &Game, player: PlayerId, id: ObjectId, menu: &mut Menu) -> bool {
    use mtg_engine::decision::AltCast::{Blitz, PermitCost};
    let p = printing(&g.obj(id).card.name);
    if split_bridge::split(g,id) || mutate_bridge::price(p).is_some() {
        return false;
    }
    let actions = g.legal_actions_of_card(player, id);
    let blitz = actions.iter().any(|a| matches!(a,Action::Cast{choices,..} if choices.alt.map(mtg_engine::decision::AltCast::kind) == Some(Blitz)));
    if p.modal.is_some() && !blitz { return false; }
    if !blitz && !actions.iter().any(|a| matches!(a,Action::Cast{choices,..} if choices.alt == Some(PermitCost))) {
        return false;
    }
    let method = mode(g,id);
    let side = p.chain.and_then(|c| c.trigger_texts.iter().find_map(|(key,name)| (*key=="SideSpell").then_some(*name)));
    let emblem = g.mem.command.iter().any(|&e| g.obj(e).controller == player && g.obj(e).card.name == "全知全能徽记");
    let mut entries = Vec::new();
    for a in actions {
        if let (Some(land),Action::PlayLand{..})=(p.modal,&a) {
            let name=if land.back_for(&a) {land.zh} else {p.zh};
            entries.push((format!("使用地牌 · {name}"),Answer::Submit(a)));
            continue;
        }
        let Action::Cast { choices, .. } = &a else {
            // Leave specialised target pickers to their original handlers.
            let Some(label) = hand_ability(g,id,&a) else { return false };
            if matches!(&a,Action::Activate{choices,..} if !choices.targets.is_empty()) {
                return false;
            }
            entries.push((label, Answer::Submit(a)));
            continue;
        };
        let free = choices.alt == Some(PermitCost);
        let mut base = a.clone();
        if free {
            if let Action::Cast { choices, .. } = &mut base { choices.alt = None; }
        }
        let extra = method.and_then(|(k,c)| describe(g,k,c,&base));
        let text = if free && !emblem {
            let source = choices.permit.or_else(|| g.play_permits(player,id).first().map(|&(src,_)|src));
            let name = source.map(|src| object_name(g,src)).unwrap_or("依效果施放");
            if matches!(name, "全知全能" | "全知全能徽记") {
                format!("{name} · 不支付法术力费用")
            } else {
                format!("{name} · 依许可费用施放")
            }
        } else if free {
            match extra.as_deref() {
                None | Some("施放") if !choices.kicked => "全知全能徽记 · 不支付法术力费用".to_owned(),
                Some(label) => format!("全知全能徽记 · {label}"),
                None => "全知全能徽记 · 增幅".to_owned(),
            }
        } else if choices.alt.map(mtg_engine::decision::AltCast::kind) == Some(Blitz) {
            let mut label = blitz_label(g,player,id,choices);
            if choices.kicked { label.push_str(" · 增幅"); }
            label
        } else if blitz && normal(&a) {
            format!("正常施放 {}", levels_bridge::mana(&g.spell_cost(player,id,choices)))
        } else if choices.alt.is_some() && p.alternate && !p.payment.is_empty() {
            format!("替代费用：{}。",p.payment)
        } else if let Some(label) = extra { label }
        else if choices.kicked { "增幅施放".to_owned() }
        else if choices.alt.is_some() { "替代费用施放".to_owned() }
        else { "施放".to_owned() };
        let text = if let Some(title)=side.filter(|_| choices.face.is_some()) {
            let name = title.split(" {").next().unwrap_or(title);
            format!("{name} · {text}")
        } else { text };
        if entries.iter().any(|(label,_)| label == &text) { continue; }
        let mana_x = p.script.lines().find_map(|l|l.strip_prefix("ManaCost:"))
            .is_some_and(|cost|cost.split_whitespace().any(|v|v=="X"));
        // For "choose up to" spells the first legal action can have no modes
        // or targets. Selecting the payment must not commit that sample.
        let optional_modes = p.script.lines().any(|line|
            line.starts_with("A:SP$ Charm ") && line.contains("MinCharmNum$ 0"));
        let answer = if !choices.targets.is_empty() || !choices.modes.is_empty() || mana_x
            || optional_modes || p.script.contains("K:AlternateAdditionalCost:") {
            let mut path = cast_path::Path::for_cast(g,id,choices);
            if side.is_some() { path.side_spell=Some(choices.face.is_some()); }
            if free && mana_x { path.x = Some(0); }
            Answer::CastPath(path)
        } else {
            cast_path::finish(g,player,&a)
        };
        entries.push((text,answer));
    }
    menu.kind = "dialog";
    menu.message = "getAbilityToPlay".into();
    for (i,(label,answer)) in entries.into_iter().enumerate() {
        menu.push(format!("choice:{i}"),label,answer);
    }
    menu.push("cancel","取消",Answer::HandMenu(None));
    true
}
