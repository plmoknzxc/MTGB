//! Activated abilities outside the battlefield and activations with both target
//! and cost decisions. Keep each decision tied to a legal SA action.
use super::*;
#[path = "leap_menu.rs"]
mod leap_menu;
#[path = "pulse_menu.rs"]
mod pulse_menu;
pub(super) fn handles(g: &Game, id: ObjectId) -> bool {
    !g.obj(id).token
        && !g.obj(id).form.face_down
        && mana_printing(g, id).is_some_and(|p| {
            p.chain
                .is_some_and(|c| matches!(c.target, "tap190" | "tap191" | "active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))
        })
}
pub(super) fn hand(g: &Game, id: ObjectId) -> bool {
    g.obj(id).zone == Zone::Hand
        && handles(g, id)
        && mana_printing(g, id).is_some_and(|p| {
            p.script.contains("ActivationZone$ Hand")
                || (p.chain.is_some_and(|c|c.target=="active200") && p.script.contains("K:Ninjutsu:")
                    && g.legal_actions_of_card(g.obj(id).controller, id).iter().any(|a|matches!(a,Action::Activate{..})))
                || (p.chain.is_some_and(|c|c.target=="active201") &&
                    (p.script.contains("K:Transmute:") || p.script.contains("K:Cycling:")))
                || p.script.contains("K:Reinforce:")
                || p.script.contains("K:Morph:")
                || p.script.contains("K:Suspend:")
                || (p.chain.is_some_and(|c| c.target == "tap191") && p.script.contains("K:Dash:"))
                || (p.script.contains("K:Offering:")
                    && g.legal_actions_of_card(g.obj(id).controller, id)
                        .iter()
                        .any(is_offering))
        })
}
fn is_offering(a: &Action) -> bool {
    matches!(a,Action::Cast{choices,..} if choices.alt==Some(mtg_engine::decision::AltCast::Offering))
}
fn offering(
    g: &Game,
    player: PlayerId,
    id: ObjectId,
    aim: bool,
    m: &mut Menu,
) -> Result<bool, String> {
    // Each legal sacrifice has its own mana discount. Never silently use the
    // first Moonfolk found by the rules engine.
    let mut offer = false;
    m.kind = if aim { "InputSelectTargets" } else { "dialog" };
    m.message = if aim {
        "选择要牺牲的月人"
    } else {
        "getAbilityToPlay"
    }
    .into();
    for a in g.legal_actions_of_card(player, id) {
        let Action::Cast { choices, .. } = &a else {
            continue;
        };
        if is_offering(&a) {
            offer = true;
            if aim {
                let &sac = choices.sacrifice.first().ok_or("缺少月人献祭")?;
                let (key, label) = target_option(g, player, Target::Object(sac))?;
                m.push(key, label, Answer::Submit(a));
            }
        } else if !aim {
            m.push("choice:0", "施放生物", Answer::Submit(a));
        }
    }
    if !aim && offer {
        m.push(
            format!("choice:{}", m.choices.len()),
            "月人献祭",
            Answer::Aim(id, true),
        );
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(true)
}
// Some printed lines combine two costs, while SA numbers them separately.
fn activation_label(p: &Printing, index: usize, hand: bool) -> String {
    if matches!(p.name, "Crystal Shard" | "Skeleton Shard") {
        let cost = match (p.name, index) {
            (_, 0) => "{3}",
            ("Crystal Shard", _) => "{U}",
            _ => "{B}",
        };
        if let Some((_, effect)) = p.copy_rules.split_once('：') {
            return format!("{cost}，{{T}}：{effect}");
        }
    }
    // Keyword activations can follow the explicit A:AB lines. Use the
    // keyword line alone so it cannot be confused with the preceding ability.
    if p.chain.is_some_and(|c| matches!(c.target,"active198"|"active199"|"active200"|"active201"|"active202")) {
        let prefix = match (hand, index) {
            (true, _) if p.script.contains("K:Transmute:") => Some("易质"),
            (true, _) if p.script.contains("K:Ninjutsu:") => Some("忍术"),
            (true, _) if p.script.contains("K:Cycling:") => Some("循环"),
            (false, 1) if p.script.contains("K:Equip:") => Some("佩带{"),
            (false, 1) if p.script.contains("K:Reconfigure:") => Some("重配"),
            (false, 1) if p.script.contains("K:Specialize:") => Some("精进"),
            (false, 1) if p.name == "Flying Drone" => return surge_menu::line(p, false, 0).to_owned(),
            _ => None,
        };
        if let Some(line) = prefix.and_then(|s| p.copy_rules.lines().find(|l| l.starts_with(s))) {
            return line.to_owned();
        }
    }
    if p.name == "Pearl Shard" {
        let cost = if index == 0 { "{3}" } else { "{W}" };
        if let Some((_, effect)) = p.copy_rules.split_once('：') {
            return format!("{cost}，{{T}}：{effect}");
        }
    }
    if hand && p.script.contains("K:Reinforce:") {
        return p.copy_rules.lines().last().unwrap_or(p.copy_rules).to_owned();
    }
    if hand {
        if let Some((ticks, cost))= p.script.lines()
            .find_map(|s| s.strip_prefix("K:Suspend:"))
            .and_then(|s| s.split_once(':'))
        {
            return format!("延缓 {ticks}—{}", cost_symbols(cost));
        }
    }
    surge_menu::line(p, false, index).to_owned()
}
fn actions(g: &Game, player: PlayerId, id: ObjectId, m: &mut Menu, hand: bool) {
    m.kind = "dialog";
    m.message = "getAbilityToPlay".into();
    let p = printing(&g.obj(id).card.name);
    let mut seen = Vec::new();
    for a in g.legal_actions_of_card(player, id) {
        let (key, label, answer) = match &a {
            Action::PlayLand { .. } if hand => (
                format!("choice:{}", m.choices.len()),
                "打出地牌".into(),
                Answer::Submit(a),
            ),
            Action::Cast { choices, .. } if hand => {
                let mode = if choices.face_down {
                    "面朝下施放 {3}"
                } else if choices.alt == Some(mtg_engine::decision::AltCast::Dash) {
                    "疾奔 {R}"
                } else {
                    "施放"
                };
                if seen.contains(&mode) {
                    continue;
                }
                seen.push(mode);
                (
                    format!("choice:{}", m.choices.len()),
                    mode.into(),
                    Answer::Submit(a),
                )
            }
            Action::Activate { index, choices, .. } => {
                let key = format!("choice:{}", if hand { m.choices.len() } else { *index });
                let label = activation_label(p, *index, hand);
                if p.chain.is_some_and(|c|matches!(c.target,"active200"|"active201"|"active202")) {
                    if !choices.tap.is_empty() {
                        let saddle=p.script.lines().find_map(|l|l.strip_prefix("K:Saddle:")?.parse::<u32>().ok());
                        if let Some(need) = g.crew_need(id).or(saddle) {
                            if !m.choices.iter().any(|c| c.key == key) {
                                let keyword=if saddle.is_some() {"乘驾"}else{"搭载"};
                                m.push(key, format!("{keyword}{need}"), Answer::Pay(a));
                            }
                            continue;
                        }
                    }
                    if let [mode] = choices.modes.as_slice() {
                        let variants = if p.script.contains("Choices$ DBUp,DBDown") {
                            &["+1/-1", "-1/+1"][..]
                        } else {
                            &["白色","蓝色","黑色","红色","绿色"][..]
                        };
                        if let Some(text) = variants.get(*mode) {
                            let key = format!("choice:{}",m.choices.len());
                            m.push(key,format!("{label}（{text}）"),Answer::Submit(a));
                            continue;
                        }
                    }
                }
                if m.choices.iter().any(|c| c.label == label) {
                    continue;
                }
                let prompt = p.script.contains("Cost$ X ") || !choices.targets.is_empty()
                    || !choices.cost_picks.is_empty()
                    || !choices.sacrifice.is_empty()
                    || !choices.discard.is_empty();
                (
                    key,
                    label,
                    if loyalty_damage_limit(g, &a).is_some() {
                        Answer::ChooseAmount(a)
                    } else if prompt {
                        Answer::AimLoyalty(id, *index)
                    } else {
                        Answer::Submit(a)
                    },
                )
            }
            _ => continue,
        };
        m.push(key, label, answer);
    }
    // Urborg and Yavimaya can give a non-mana land several intrinsic
    // abilities, even when its printed activation has no legal targets.
    if !hand && g.obj(id).zone == Zone::Battlefield {
        let abilities = g.mana_abilities_of(id);
        let mut key = g.obj(id).def.activated.len();
        for action in g.legal_mana_actions(player, &|source| source == id) {
            let Action::ActivateMana { index, .. } = action else { continue };
            let Some(output) = tap_mana_output(&abilities[index], &action) else { continue };
            while m.choices.iter().any(|c| c.key == format!("choice:{key}")) { key += 1; }
            m.push(format!("choice:{key}"), format!("{{T}}：加{output}。"), Answer::Submit(action));
            key += 1;
        }
    }
}
fn attachment(g: &Game, id: ObjectId, keyword: &str) -> bool {
    !g.obj(id).token
        && !g.obj(id).form.face_down
        && mana_printing(g, id).is_some_and(|p| {
            p.chain
                .is_some_and(|c| matches!(c.target, "static190" | "static191" | "arrival191" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202"))
                && p.script.contains(keyword)
        })
}
pub(super) fn bestow(g: &Game, id: ObjectId) -> bool {
    g.obj(id).zone == Zone::Hand && attachment(g, id, "K:Bestow:")
}
pub(super) fn reconfigure(g: &Game, id: ObjectId) -> bool {
    g.obj(id).zone == Zone::Battlefield && attachment(g, id, "K:Reconfigure:")
}
fn attached(
    g: &Game,
    player: PlayerId,
    id: ObjectId,
    aim: bool,
    m: &mut Menu,
) -> Result<bool, String> {
    let bestowed = bestow(g, id);
    let printing = printing(&g.obj(id).card.name);
    let cost = printing
        .script
        .lines()
        .find_map(|s| {
            s.strip_prefix(if bestowed {
                "K:Bestow:"
            } else {
                "K:Reconfigure:"
            })
        })
        .unwrap()
        .split_whitespace()
        .map(|x| format!("{{{x}}}"))
        .collect::<String>();
    let mut direct = None;
    let mut targets = Vec::new();
    for a in g.legal_actions_of_card(player, id) {
        let target = match &a {
            Action::Cast { choices, .. } if bestowed && choices.bestow => {
                choices.targets.first().and_then(|v| v.first()).copied()
            }
            Action::Cast { .. } if bestowed => None,
            Action::Activate { choices, .. } if !bestowed => {
                choices.targets.first().and_then(|v| v.first()).copied()
            }
            _ => continue,
        };
        if let Some(t) = target {
            targets.push((t, a))
        } else {
            direct = Some(a)
        }
    }
    if aim {
        m.kind = "InputSelectTargets";
        m.message = if bestowed {
            "选择神授要结附的生物"
        } else {
            "选择要重配到的己方生物"
        }
        .into();
        for (t, a) in targets {
            let (key, label) = target_option(g, player, t)?;
            m.push(key, label, Answer::Submit(a));
        }
    } else {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        if let Some(a) = direct {
            let label = if bestowed {
                "施放生物".to_owned()
            } else {
                format!("卸装 {cost}")
            };
            let answer = if bestowed && variable_cost(g, id) {
                Answer::ChooseAmount(a)
            } else {
                Answer::Submit(a)
            };
            m.push("choice:0", label, answer);
        }
        if !targets.is_empty() {
            let label = if bestowed { "神授" } else { "重配" };
            // SA enumerates the same host once for every payable X. Keep
            // the bestow cost, then ask for X before listing legal hosts.
            let answer = if bestowed && cost.contains("{X}") {
                Answer::ChooseAmount(targets.remove(0).1)
            } else {
                Answer::Aim(id, true)
            };
            m.push(
                format!("choice:{}", m.choices.len()),
                format!("{label} {cost}"),
                answer,
            );
        }
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}
// Lock the amount before asking for card identities. Otherwise a prefix
// may be both a complete target group and the start of an additional cost,
// mixing battlefield targets, hand cards and an X dialog in one request.
fn amount(p: &Printing, index: usize) -> bool {
    index == 0 && (p.name == "Martyr of Bones" || p.chain.is_some_and(|c| c.target == "active200")
        && matches!(p.name, "Alexi, Zephyr Mage" | "Arc Mage" | "Champion of Stray Souls"
            | "Martyr of Spores" | "Secluded Starforge"))
}
pub(super) fn fill(
    g: &Game,
    player: PlayerId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    // An identical set of targets can be legal for every loyalty payment.
    // Keep X independent of the engine's sampled activation order.
    if let Some(action @ Action::Activate { source, index, choices }) = &sel.variable {
        if let Some(limit) = loyalty_damage_limit(g, action) {
            let candidate = |x, targets| Action::Activate {
                source: *source,
                index: *index,
                choices: mtg_engine::Choices { x, targets: vec![targets], ..Default::default() },
            };
            let text = activation_label(printing(&g.obj(*source).card.name), *index, false);
            if sel.aiming.is_none() {
                m.kind = "dialog";
                m.message = format!("{text}\n选择要移去的忠诚指示物数量。");
                for x in 0..=loyalty(g, *source).max(0) as u32 {
                    let a = candidate(x, vec![]);
                    if g.check_action(player, &a).is_ok() {
                        m.push(format!("choice:{x}"), format!("X = {x}"), Answer::AimAmount(a));
                    }
                }
            } else {
                m.kind = "InputSelectTargets";
                m.message = format!("{text}（X = {}）", choices.x);
                for t in g.players.iter().map(|p| Target::Player(p.id))
                    .chain(g.battlefield.iter().copied().map(Target::Object))
                {
                    if !sel.new_targets.contains(&t) {
                        if sel.new_targets.len() >= limit { continue; }
                        let mut next = sel.new_targets.clone();
                        next.push(t);
                        if g.check_action(player, &candidate(choices.x, next)).is_err() { continue; }
                    }
                    let (key, label) = target_option(g, player, t)?;
                    m.push(key, label, Answer::PickNewTarget(t));
                }
                let selected = candidate(choices.x, sel.new_targets.clone());
                if g.check_action(player, &selected).is_ok() {
                    m.push("ok", format!("确认 {} 个目标", sel.new_targets.len()), Answer::Submit(selected));
                }
            }
            m.push("cancel", "取消", Answer::PermanentMenu(None));
            return Ok(true);
        }
    }
    if let Some(id) = sel
        .hand_menu
        .or_else(|| sel.aiming.map(|v| v.0))
        .filter(|&id| {
            g.obj(id).zone == Zone::Hand
                && handles(g, id)
                && printing(&g.obj(id).card.name)
                    .script
                    .contains("K:Offering:")
        })
    {
        return offering(g, player, id, sel.aiming.is_some(), m);
    }
    if let Some(id) = sel
        .hand_menu
        .or(sel.permanent)
        .or_else(|| sel.aiming.map(|v| v.0))
        .filter(|&x| sel.variable.is_none() && (bestow(g, x) || reconfigure(g, x)))
    {
        return attached(g, player, id, sel.aiming.is_some(), m);
    }
    let announced = match &sel.variable {
        Some(Action::Activate{source,index,choices}) if handles(g,*source)
            && amount(printing(&g.obj(*source).card.name),*index) => Some((*source,*index,choices)),
        _ => None,
    };
    let id = sel.hand_menu.or(sel.permanent).or_else(|| announced.map(|v|v.0)).or_else(|| {
        sel.aiming
            .filter(|_| sel.loyalty_index.is_some())
            .map(|x| x.0)
    });
    let Some(id) = id.filter(|&id| handles(g, id)) else {
        return Ok(false);
    };
    let p = printing(&g.obj(id).card.name);
    // Preserve the kicked flag and cost in the hand-ability menu.
    if sel.hand_menu.is_some() && p.chain.is_some_and(|c| c.target=="active201")
        && p.script.contains("K:Kicker:") {
        return Ok(false);
    }
    if p.chain.is_some_and(|c| c.target == "tap191") && leap_menu::fill(g, player, id, sel, m)? {
        return Ok(true);
    }
    if let Some(index) = sel.loyalty_index.or_else(||announced.map(|v|v.1)) {
        let active199 = p.chain.is_some_and(|c| matches!(c.target,"active199"|"active200"|"active201"|"active202"));
        if p.script.contains("K:Station:") {
            m.kind="InputSelectTargets";
            m.message="驻站：横置另一个由你操控的生物".into();
            for &c in &g.battlefield {
                let a=Action::Activate{source:id,index,choices:mtg_engine::Choices{cost_picks:vec![vec![c]],..Default::default()}};
                if g.check_action(player,&a).is_ok(){
                    let (key,label)=target_option(g,player,Target::Object(c))?;
                    m.push(key,label,Answer::Submit(a));
                }
            }
            m.push("cancel","取消",Answer::PermanentMenu(None));
            return Ok(true);
        }
        if active199 && p.script.contains("RemoveAnyCounter<X/P1P1/Creature.YouCtrl/") {
            m.message = activation_label(p,index,false);
            return pulse_menu::counter_cost(g,player,id,index,sel,m);
        }
        let active200 = p.chain.is_some_and(|c|c.target=="active200");
        let paired = amount(p,index);
        let exact_x = active199 && !amount(p,0) && p.script.contains("TargetMin$ X | TargetMax$ X");
        if exact_x || (!paired && p.chain.is_some_and(|c| matches!(c.target,"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202")) && p.script.contains("TargetMin$ 0 | TargetMax$ X")) {
            // SA's glance can suggest zero targets. Revalidate every prefix,
            // including confirmation without choosing any creature.
            m.kind = "InputSelectTargets";
            m.message = activation_label(p, index, g.obj(id).zone == Zone::Hand);
            let candidate = |targets: Vec<Target>| Action::Activate {
                source: id,
                index,
                choices: mtg_engine::Choices {
                    x: if exact_x { targets.len() as u32 } else { 0 },
                    targets: vec![targets], ..Default::default()
                },
            };
            let selected = candidate(sel.new_targets.clone());
            if g.check_action(player, &selected).is_ok() {
                let count = sel.new_targets.len();
                let label = if exact_x { format!("确认选择 {count} 个目标（X = {count}）") } else { format!("确认 {count} 个目标") };
                m.push("ok", label, Answer::Submit(selected));
            }
            let pool = if p.script.contains("TgtZone$ Graveyard") {
                &g.player(player).graveyard
            } else {
                &g.battlefield
            };
            for &obj in pool {
                let t = Target::Object(obj);
                if sel.new_targets.contains(&t) { continue; }
                let mut targets = sel.new_targets.clone();
                targets.push(t);
                if g.check_action(player, &candidate(targets)).is_ok() {
                    let (key, label) = target_option(g, player, t)?;
                    m.push(key, label, Answer::PickNewTarget(t));
                }
            }
            m.push("cancel", "取消", Answer::PermanentMenu(None));
            return Ok(true);
        }
        let slot = sel.new_targets.len();
        let x_cost = !paired && (p.script.contains("Cost$ X ") || p.script.contains("SubCounter<X/CHARGE>"));
        m.kind = "InputSelectTargets";
        m.message = activation_label(p, index, g.obj(id).zone == Zone::Hand);
        for a in g.legal_actions_of_card(player, id) {
            let Action::Activate {
                index: which,
                ref choices,
                ..
            } = a
            else {
                continue;
            };
            if which != index {
                continue;
            }
            if paired {
                let divided = p.name == "Arc Mage";
                let number = |c: &mtg_engine::Choices| if divided {
                    c.targets.iter().flatten().count() as u32
                } else {
                    c.x
                };
                let n = number(choices);
                let martyr = p.name == "Martyr of Bones";
                let targets = choices.targets.iter().flatten().count();
                if let Some((_,_,choice)) = announced {
                    if n != number(choice) || martyr && targets != choice.targets.iter().flatten().count() { continue; }
                } else if martyr {
                    // Announce both sizes so optional graveyard targets and
                    // black cards in hand never share a selection request.
                    m.kind = "dialog";
                    m.message = "选择展示的手牌数和放逐目标数".into();
                    let label = format!("展示 {n} 张黑色牌，放逐 {targets} 个目标");
                    if m.choices.iter().any(|c| c.label==label) {continue;}
                    let key = format!("choice:{}",m.choices.len());
                    m.push(key,label,if n==0 {Answer::Submit(a)}else{Answer::ChooseAmount(a)});
                    continue;
                } else {
                    m.kind = "dialog";
                    m.message = if divided { "选择伤害的分配方式" } else { "选择 X 的数值" }.into();
                    let key = format!("choice:{n}");
                    if m.choices.iter().any(|c|c.key == key) { continue; }
                    let label = if divided {
                        if n==1 {"一个目标受到2点伤害"} else {"两个目标各受到1点伤害"}.into()
                    } else {
                        format!("X = {n}")
                    };
                    let no_steps = choices.targets.iter().flatten().next().is_none()
                        && choices.sacrifice.is_empty() && choices.discard.is_empty()
                        && choices.cost_picks.iter().flatten().next().is_none();
                    m.push(key,label,if no_steps {Answer::Submit(a)}else{Answer::ChooseAmount(a)});
                    continue;
                }
            }
            // This cost requires at least one +1/+1 counter. There is no
            // zero-cost alternative, and the source cannot tap for itself.
            if (p.name == "Ooze Flux" && choices.cost_picks.iter().flatten().next().is_none())
                || (p.name == "Necron Overlord" && choices.cost_picks.iter().flatten().any(|&c| c == id))
            {
                continue;
            }
            let goal = choices
                .targets
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            let mut steps = goal.clone();
            steps.extend(
                choices
                    .sacrifice
                    .iter()
                    .chain(&choices.discard)
                    .chain(choices.cost_picks.iter().flatten())
                    .copied()
                    .map(Target::Object),
            );
            if !steps.starts_with(&sel.new_targets) {
                continue;
            }
            // For optional target groups a legal prefix can itself be a complete action.
            // Keep both choices when another legal action extends the same prefix.
            // Tapping X artifacts is a cost, including X=0. Keep the board selectable
            // while offering confirmation for every legal prefix.
            let tap_artifacts = p.chain.is_some_and(|c| c.target=="active202")
                && p.script.contains("tapXType<X/Artifact>");
            let optional = tap_artifacts || (active200 && !paired && p.script.contains("DividedAsYouChoose$")) || p.chain.is_some_and(|c| matches!(c.target,"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202")) && (p.script.contains("TargetMin$ 0") || p.name=="Painbringer");
            let Some(&t) = steps.get(slot) else {
                if x_cost {
                    m.kind = "dialog";
                    m.message = if active199 && p.script.contains("SVar:X:PlayerCountOpponents$HighestCardsInHand") {
                        "确认 X 的数值（等同于对手的手牌数量）"
                    } else {
                        "选择 X 的数值"
                    }.into();
                    m.push(
                        format!("choice:{}", choices.x),
                        format!("X = {}", choices.x),
                        Answer::Submit(a),
                    );
                } else if optional {
                    if !m.choices.iter().any(|c| c.key=="ok") {
                        let confirm = if tap_artifacts {
                            format!("确认横置 {} 件神器", slot - goal.len())
                        } else if p.name=="Painbringer" {
                            format!("确认放逐 {} 张牌", slot - goal.len())
                        } else {
                            format!("确认 {} 个目标", slot)
                        };
                        m.push("ok", confirm, Answer::Submit(a));
                    }
                } else if choices.targets.first().is_some_and(|v| v.len() < 2)
                    && p.script.contains("TargetMin$ 0")
                {
                    m.push("ok", format!("放逐所选的 {} 张牌", slot), Answer::Submit(a));
                } else if slot == 0 {
                    m.kind = "dialog";
                    m.message = if g.obj(id).zone == Zone::Exile { "从放逐区启动异能" } else { "从坟墓场启动异能" }.into();
                    m.push(
                        "choice:0",
                        surge_menu::line(p, false, index),
                        Answer::Submit(a),
                    );
                }
                continue;
            };
            let (key, label) = if let Target::Object(o) = t {
                if g.obj(o).zone == Zone::Hand {
                    m.kind = "dialog";
                    (format!("choice:{}", o.0 + 1), label(g, o))
                } else {
                    target_option(g, player, t)?
                }
            } else {
                target_option(g, player, t)?
            };
            if m.choices.iter().any(|c| c.key == key) {
                continue;
            }
            if slot >= goal.len() {
                m.message = if tap_artifacts {
                    "选择要横置的神器"
                } else if active200 && p.script.contains("K:Ninjutsu:") {
                    "将一个未受阻挡的攻击生物移回手上"
                } else if p.script.contains("Reveal<X/Card.Black>") {
                    "选择要展示的黑色手牌"
                } else if active200 && p.script.contains("Reveal<X/") {
                    "选择要展示的绿色手牌"
                } else if active199 && p.script.contains("Return<1/") {
                    "选择要移回其拥有者手上的永久物"
                } else if p.script.contains("Return<1/Artifact>") {
                    "选择要移回手上的神器"
                } else if p.script.contains("Discard<1/Card> Sac<1/Land>") && slot == goal.len() {
                    "选择要牺牲的地"
                } else if !choices.discard.is_empty() {
                    "选择要弃掉的牌"
                } else if !choices.sacrifice.is_empty() {
                    "选择要牺牲的永久物"
                } else if p.script.contains("ExileFromGrave") {
                    "选择要从坟墓场放逐的牌"
                } else {
                    "选择要横置的永久物"
                }
                .into();
            }
            let more = (optional && p.name!="Martyr of Bones") || slot + 1 < steps.len()
                || x_cost
                || (!active200 && p.script.contains("TargetMax$ 2") && slot == 0);
            m.push(
                key,
                label,
                if more {
                    Answer::PickNewTarget(t)
                } else {
                    Answer::Submit(a)
                },
            );
        }
        // A variable payment can offer both a legal prefix and further
        // permanents. Keep the board selectable while confirming that prefix.
        if matches!(p.name, "Necron Overlord" | "Ooze Flux" | "Springjack Pasture")
            && m.choices.iter().any(|c| c.key.starts_with("card:"))
        {
            m.kind = "InputSelectTargets";
            m.message = match p.name {
                "Ooze Flux" => "选择要移去 +1/+1 指示物的生物",
                "Springjack Pasture" => "选择要牺牲的山羊",
                _ => "选择要横置的神器",
            }.into();
            for choice in &mut m.choices {
                if choice.key.starts_with("choice:") {
                    choice.key = "ok".into();
                    choice.label = if p.name == "Springjack Pasture" {
                        "不牺牲山羊".into()
                    } else {
                        format!("确认横置 {slot_count} 件神器", slot_count = slot.saturating_sub(1))
                    };
                }
            }
        }
    } else if sel.hand_menu.is_some() {
        actions(g, player, id, m, true);
    } else if sel.permanent.is_some() && !p.script.contains("A:AB$ Mana ") && !p.script.contains("A:AB$ ManaReflected ")
        && !matches!(p.name,"Empowered Autogenerator"|"The Belligerent and Useless Island") {
        actions(g, player, id, m, false);
    } else {
        return Ok(false);
    }
    if m.choices.is_empty() {
        return Err(format!("{}没有可用异能", p.zh));
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}
