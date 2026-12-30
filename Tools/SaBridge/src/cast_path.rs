//! Casts with separately chosen modes, costs and target slots.
use super::split_bridge;
use super::{printing, target_option, Answer, Menu, Selection};
use mtg_engine::{Action, Game, ObjectId, PlayerId, Target, Zone};
use mtg_engine::decision::Choices;
use std::collections::BTreeSet;

pub(super) fn handles(p: &super::Printing) -> bool {
    if super::mutate_bridge::price(p).is_some() {return true;}
    // Target groups on the prepared spell never belong to the creature cast.
    if p.script.contains("\nAlternateMode:Prepare\n"){return false}
    p.chain.is_some_and(|c| {
        p.name == "Blast from the Past" || c.event == "matrix_cast"
            || c.trigger_texts.iter().any(|(k, _)| *k == "SideSpell")
            // Trigger fixtures can also be spells with grouped targets,
            // multiple modes or both. Never collapse them to single_target.
            || matches!(p.name, "A-Cabaretti Charm" | "A-Deal Gone Bad" | "A-Ready to Rumble"
                | "A-Urza's Command" | "A-You Come to a River"
                | "Glyph of Delusion" | "Hulk's Thunderclap"
                | "Profane Transfusion" | "Return the Favor" | "Sazacap's Brew"
                | "Savage Beating" | "Display of Power" | "Second Sight" | "Sinister Waltz" | "Spectral Shift" | "Stolen Uniform"
                | "Sudden Substitution" | "Sunder the Gateway" | "Volcanic Offering")
            || matches!(c.target, "active202" | "trigger202") && p.script.contains("ManaCost:X")
            // Preflight uses the same separate slots as an admitted complex spell.
            || (cfg!(test) && c.target == "diagnostic" && (p.script.contains("ManaCost:X") || p.script.contains("A:SP$ Charm ") || p.script.matches("ValidTgts$").count() > 1
                || p.script.contains("TargetMax$") || p.script.contains("TargetMin$")))
            || matches!(c.target,"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202") && (p.script.matches("ValidTgts$").count()>1 || p.script.contains("TargetMin$") || p.script.contains("ManaCost:X") || p.script.contains("PayLife<X>") || p.script.contains("Discard<X/"))
            || matches!(c.target,"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202") && (p.script.contains("TargetMax$") || p.script.contains("K:AlternateAdditionalCost:") || p.name=="Chill Haunting")
            || matches!(c.target,"spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202") && (p.name == "Cruel Revival" || p.script.contains("A:SP$ Charm "))
            || matches!(c.target, "cast190" | "cast191")
                && (p.script.contains("A:SP$ Charm ")
                    || p.script.contains("K:AlternateAdditionalCost:"))
            || c.target == "cast189"
                && (p.script.matches("ValidTgts$").count() > 1
                    || p.script.contains("TargetMax$")
                    || p.script.contains("TargetMin$")
                    || p.script.contains("A:SP$ Charm "))
    })
}

#[derive(Clone)]
pub struct Path {
    pub card: ObjectId,
    // Lock the physical card's chosen face before choosing targets or X.
    pub side_spell: Option<bool>,
    pub split_face: Option<usize>,
    pub modes: Option<Vec<usize>>,
    pub x: Option<u32>,
    pub additional: Option<usize>,
    // A hand-menu cost choice remains binding through every target slot.
    pub payment_mode: Option<(bool, Option<PlayerId>, Option<mtg_engine::decision::AltCast>, Vec<usize>)>,
    origin: Option<(Zone, bool, Option<ObjectId>)>,
    pub groups: Vec<Vec<Target>>,
    pub current: Vec<Target>,
}

impl Path {
    pub fn new(card: ObjectId) -> Self {
        Self {
            card,
            side_spell: None,
            split_face: None,
            modes: None,
            x: None,
            additional: None,
            payment_mode: None,
            origin: None,
            groups: vec![],
            current: vec![],
        }
    }
    pub(super) fn for_cast(g: &Game, card: ObjectId, choices: &Choices) -> Self {
        let mut path = Self::new(card);
        path.origin = Some((g.obj(card).zone, choices.flashback, choices.permit));
        path.payment_mode = Some((choices.kicked, choices.assist, choices.alt, choices.optional_costs.clone()));
        path
    }
    fn same_payment(&self, choices: &Choices) -> bool {
        self.origin.is_none_or(|(_, flashback, permit)| (choices.flashback, choices.permit) == (flashback, permit))
            && self.payment_mode.as_ref().is_none_or(|mode|
                (choices.kicked, choices.assist, choices.alt) == (mode.0, mode.1, mode.2) && choices.optional_costs == mode.3)
    }
    pub fn selection(self) -> Selection {
        Selection {
            cast_path: Some(self),
            ..Default::default()
        }
    }
}

fn same_slot(a: &[Target], b: &[Target]) -> bool {
    a.len() == b.len() && a.iter().all(|t| b.contains(t))
}

pub(super) fn finish(g: &Game, who: PlayerId, action: &Action) -> Answer {
    if let Some(unpaid) = split_bridge::sacrifice(g,action) { return Answer::Pay(unpaid); }
    if g.cost_pick_pool(who, action, 0).is_some() {
        let mut selected=action.clone();
        if let Action::Cast{card,choices}=&mut selected{
            if g.obj(*card).card.name=="Ruthless Disposal"{
                choices.cost_picks.clear();
                choices.sacrifice.clear();
                choices.discard.clear();
            }
        }
        Answer::Pay(selected)
    } else {
        Answer::Submit(action.clone())
    }
}

fn price_label(price: &str) -> Result<String, String> {
    if price == "Forage" {
        return Ok("觅食（放逐自己坟墓场中的三张牌或牺牲一个食品）".into());
    }
    if price.split(' ').all(|s| s.parse::<u32>().is_ok() || matches!(s,"W"|"U"|"B"|"R"|"G"|"C")) {
        return Ok(format!("支付 {{{}}}", price.replace(' ', "}{")));
    }
    if let Some(life) = price
        .strip_prefix("PayLife<")
        .and_then(|s| s.strip_suffix('>'))
    {
        return Ok(format!(
            "支付 {} 点生命",
            life.parse::<u32>().map_err(|_| "无效生命费用")?
        ));
    }
    let kind = price.split('/').nth(1).unwrap_or("").trim_end_matches('>');
    let text = match (price.split('/').next(), kind) {
        (Some("tapXType<1"), "Artifact") => "横置一个未横置的神器",
        (Some("Blight<2>"), "") => "使你的一个生物得两个-1/-1指示物",
        (Some("Blight<1>"), "") => "使你的一个生物得一个-1/-1指示物",
        (Some("Behold<1"), "Dragon") => "选择你操控的一条龙或展示手牌中的一张龙牌",
        (Some("Discard<1"), "Card") => "弃一张牌",
        (Some("Discard<1"), "Land") => "弃一张地牌",
        (Some("Sac<1"), "Artifact") => "牺牲一个神器",
        (Some("Sac<1"), "Creature") => "牺牲一个生物",
        (Some("Sac<1"), "Artifact;Creature") => "牺牲一个神器或生物",
        (Some("Sac<1"), "Creature;Planeswalker") => "牺牲一个生物或鹏洛客",
        (Some("Sac<1"), "Creature;Enchantment") => "牺牲一个生物或结界",
        _ => return Err("缺少额外费用说明".into()),
    };
    Ok(text.into())
}

fn finish_slot(g: &Game, who: PlayerId, path: &Path, action: &Action) -> Answer {
    let Action::Cast { choices, .. } = action else {
        unreachable!()
    };
    if path.groups.len() + 1 == choices.targets.len() {
        finish(g, who, action)
    } else {
        let mut next = path.clone();
        next.groups.push(std::mem::take(&mut next.current));
        Answer::CastPath(next)
    }
}

pub(crate) fn vengeance(g: &Game, card: ObjectId) -> bool {
    let obj = g.obj(card);
    obj.zone == Zone::Graveyard && printing(&obj.card.name).script.contains("\nAlternateMode:Vengeance\n")
}

pub fn fill(g: &Game, who: PlayerId, path: &Path, m: &mut Menu) -> Result<(), String> {
    let card = path.card;
    let obj = g.obj(card);
    let prepared=super::prepare_bridge::face(g,card);
    if path.origin.is_some_and(|(zone, ..)| zone != obj.zone) {
        return Err("施放来源已改变".into());
    }
    let p = prepared.unwrap_or_else(||printing(&obj.card.name));
    if let Some(price)=super::mutate_bridge::price(p).or_else(|| super::expedition::mutagen(g,path.card).then_some("3")){
        return super::mutate_bridge::fill(g,who,path,m,price);
    }
    if split_bridge::split(g,card) {
        if path.split_face.is_none() { return split_bridge::faces(g,who,path,m); }
    } else if !(obj.zone == Zone::Hand && (handles(p) || path.payment_mode.is_some())
        || path.origin.is_some()
        || path.side_spell == Some(true) && vengeance(g, card)
        || prepared.is_some() && g.prepared_caster(card)==Some(who)) {
        return Err("施放来源已改变".into());
    }
    let label = |tag: &str| p.chain?.trigger_texts.iter()
        .find_map(|(k, v)| (*k == tag).then_some(*v));
    if let Some(side) = label("SideSpell").filter(|_| path.side_spell.is_none()) {
        m.kind = "dialog";
        m.message = "选择施放方式".into();
        let actions = g.legal_actions_of_card(who, card);
        for (i, title) in [label("FrontSpell").ok_or("缺少正面牌名")?, side].into_iter().enumerate() {
            let secondary = i == 1;
            let mut options = actions.iter().filter(|a| match a {
                Action::PlayLand { .. } => !secondary,
                Action::Cast { choices, .. } => choices.face.is_some() == secondary,
                _ => false,
            });
            let Some(first) = options.next() else { continue };
            let answer = if matches!(first, Action::PlayLand { .. }) {
                Answer::Submit(first.clone())
            } else if options.next().is_none() && matches!(first, Action::Cast { choices, .. }
                if choices.targets.is_empty() && choices.modes.is_empty() && choices.x == 0) {
                finish(g, who, first)
            } else {
                let mut next = path.clone();
                next.side_spell = Some(secondary);
                Answer::CastPath(next)
            };
            m.push(format!("choice:{i}"), title, answer);
        }
        if m.choices.is_empty() {
            return Err("当前没有可施放的牌面".into());
        }
        m.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    let spell_text = match path.side_spell {
        Some(true) => label("SideRules").ok_or("缺少副面说明")?,
        Some(false) => label("FrontRules").ok_or("缺少正面说明")?,
        None => path.split_face.map_or(if p.self_trigger.is_empty() { p.copy_rules } else { p.self_trigger }, |k|split_bridge::rules(p,k)),
    };
    let labels: Vec<_> = if p.name=="Essence Filter" {vec!["消灭所有结界","消灭所有非白色结界"]}
    else if p.name=="Lava Storm" {vec!["对每个攻击生物各造成2点伤害","对每个阻挡生物各造成2点伤害"]}
    else if p.name=="Catastrophe" {vec!["消灭所有地","消灭所有生物，且不能重生"]}
    else if p.script.contains("K:Spree") {p.self_trigger.lines().map(str::trim).filter(|s|s.starts_with('+')).collect()}
    else if p.script.contains("Pawprint$") {
        spell_text.lines().map(str::trim).filter(|line| line.starts_with("{P}") || line.starts_with("{Ar}")).collect()
    }
    else if p.name=="Vision of Love"{vec!["牺牲一个神器，然后抓两张牌","弃一张牌，然后抓两张牌"]}else if p.name=="Winding Way" {vec!["生物","地"]} else {spell_text
        .lines()
        .filter_map(|line| line.trim().strip_prefix('•').map(str::trim))
        .collect()};
    // A permanent may list modes for an ETB, death trigger or activated
    // ability. Offer a cast-mode dialog only for modes on the cast itself.
    let mut modes = BTreeSet::new();
    let mut may_skip = false;
    if path.modes.is_none() && !labels.is_empty() {
        for a in g.legal_actions_of_card(who, card) {
            if let Action::Cast { choices, .. } = a {
                if path.same_payment(&choices)
                    && path.side_spell.is_none_or(|side| side == choices.face.is_some())
                    && path.split_face.is_none_or(|k| choices.face == Some(k)) {
                    if choices.modes.is_empty() {
                        may_skip = true;
                    } else {
                        modes.insert((choices.modes.len(), choices.modes));
                    }
                }
            }
        }
    }
    if !modes.is_empty() {
        m.kind = "dialog";
        m.message = "选择施放模式".into();
        for (i, (_, picked)) in modes.into_iter().enumerate() {
            let title = picked
                .iter()
                .map(|&idx| labels.get(idx).copied().ok_or("缺少中文模式"))
                .collect::<Result<Vec<_>, _>>()?
                .join("\n");
            let mut next = path.clone();
            next.modes = Some(picked);
            m.push(format!("choice:{i}"), title, Answer::CastPath(next));
        }
        // Keep all existing nonempty choice numbers. Some spells also allow
        // zero modes even when there are legal targets for the other choices.
        if may_skip {
            let mut next = path.clone();
            next.modes = Some(vec![]);
            m.push(format!("choice:{}", m.choices.len()), "不选择任何模式", Answer::CastPath(next));
        }
    } else {
        let modes = path.modes.as_deref().unwrap_or(&[]);
        let index = path.groups.len();
        let mut legal = g.legal_actions_of_card_pinned(who, card, modes, &path.groups);
        if let Some(k) = path.split_face {
            legal.retain(|a| matches!(a,Action::Cast{choices,..} if choices.face == Some(k)));
        }
        if let Some(side) = path.side_spell {
            legal.retain(|a| matches!(a, Action::Cast { choices, .. } if choices.face.is_some() == side));
        }
        legal.retain(|a| matches!(a, Action::Cast{choices,..} if path.same_payment(choices)));
        let extra = p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("K:AlternateAdditionalCost:"));
        let has_x = if let Some(k) = path.split_face {
            split_bridge::has_x(g,card,k)
        } else if let Some(side) = path.side_spell {
            p.script.lines().filter_map(|s| s.strip_prefix("ManaCost:")).nth(usize::from(side))
                .is_some_and(|s| s.split_whitespace().any(|v| v == "X"))
        } else { p.script.contains("Waterbend<X>") || p.script.contains("Sac<X/") || p.script.contains("PayLife<X>") || p.script.contains("Discard<X/") || p.name=="Chill Haunting" || p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("ManaCost:"))
            .is_some_and(|s| s.split_whitespace().any(|v| v == "X")) };
        let casts = legal.iter().filter_map(|a| match a {
            Action::Cast { choices, .. } if choices.modes == modes => Some(choices),
            _ => None,
        });
        if let Some(costs) = extra.filter(|_| path.additional.is_none()) {
            m.kind = "dialog";
            m.message = "选择额外费用".into();
            let costs: Vec<_> = costs.split(':').collect();
            for i in casts.map(|c| c.additional).collect::<BTreeSet<_>>() {
                let mut next = path.clone();
                next.additional = Some(i);
                m.push(
                    format!("choice:{i}"),
                    price_label(costs.get(i).ok_or("额外费用索引错误")?)?,
                    Answer::CastPath(next),
                );
            }
            m.push("cancel", "取消", Answer::HandMenu(None));
            return Ok(());
        }
        if has_x && path.x.is_none() {
            m.kind = "dialog";
            m.message = "选择 X 的数值".into();
            for x in casts
                .filter(|c| c.additional == path.additional.unwrap_or(0))
                .map(|c| c.x)
                .collect::<BTreeSet<_>>()
            {
                let mut next = path.clone();
                next.x = Some(x);
                m.push(
                    format!("choice:{x}"),
                    format!("X = {x}"),
                    Answer::CastPath(next),
                );
            }
            m.push("cancel", "取消", Answer::HandMenu(None));
            return Ok(());
        }
        let mut options = BTreeSet::new();
        let mut complete = None;
        let mut slot_count = 0;
        let mut candidates = BTreeSet::new();
        let mut multi_target = None;
        for a in &legal {
            let Action::Cast { choices, .. } = a else {
                continue;
            };
            if choices.x != path.x.unwrap_or(0)
                || choices.additional != path.additional.unwrap_or(0)
                || choices.modes != modes
                || choices.targets.len() < index
                || !path
                    .groups
                    .iter()
                    .zip(&choices.targets)
                    .all(|(x, y)| same_slot(x, y))
            {
                continue;
            }
            if choices.targets.is_empty() {
                if index == 0 && path.current.is_empty() && g.check_action(who, a).is_ok() {
                    m.kind = "dialog";
                    m.message = spell_text.into();
                    m.push("ok", "确认施放", finish(g, who, a));
                    break;
                }
                continue;
            }
            let Some(slot) = choices.targets.get(index) else {
                continue;
            };
            if !path.current.is_empty() && index + 1 == choices.targets.len() {
                candidates.extend(slot.iter().copied());
                if slot.len() > 1 {
                    multi_target.get_or_insert(choices);
                }
            }
            if !path.current.iter().all(|t| slot.contains(t)) {
                continue;
            }
            slot_count = choices.targets.len();
            if slot.len() == path.current.len() && g.check_action(who, a).is_ok() {
                complete = Some(a.clone());
            }
            options.extend(slot.iter().filter(|t| !path.current.contains(t)).copied());
        }
        // SA samples large combinations. Once the earlier groups are pinned,
        // verify missing extensions of the last group one target at a time.
        // Keep the selected payment, face, modes and X on the candidate cast.
        if let Some(template) = multi_target {
            let cast = |extra: Option<Target>| {
                let mut choices = template.clone();
                choices.targets[index].clone_from(&path.current);
                choices.targets[index].extend(extra);
                Action::Cast { card, choices }
            };
            if complete.is_none() {
                let selected = cast(None);
                if g.check_action(who, &selected).is_ok() {
                    complete = Some(selected);
                    slot_count = index + 1;
                }
            }
            // Cross-target restrictions can reject every sampled triple.
            // Only the rules engine knows the actual maximum for this cast.
            for target in candidates {
                if !path.current.contains(&target) && !options.contains(&target)
                    && g.check_action(who, &cast(Some(target))).is_ok()
                {
                    options.insert(target);
                    slot_count = index + 1;
                }
            }
        }
        if slot_count > 0 {
            m.kind = "InputSelectTargets";
            let prompt = if matches!(path.payment_mode,Some((_,_,Some(mtg_engine::decision::AltCast::Cleave),_))) {
                p.self_trigger.replace("［由你操控的］","")
            } else if modes.is_empty() {
                spell_text.to_string()
            } else {
                modes
                    .iter()
                    .map(|&i| labels.get(i).copied().ok_or("缺少模式说明"))
                    .collect::<Result<Vec<_>, _>>()?
                    .join("\n")
            };
            let lines: Vec<_> = prompt.lines().filter(|l| l.contains("目标")).collect();
            let rule = if lines.len() == slot_count {
                lines[index]
            } else {
                prompt.as_str()
            };
            m.message = format!(
                "第 {} / {} 组目标 · 已选 {}\n{}",
                index + 1,
                slot_count,
                path.current.len(),
                rule
            );
            for target in options {
                let (key, label) = target_option(g, who, target)?;
                let mut next = path.clone();
                next.current.push(target);
                m.push(key, label, Answer::CastPath(next));
            }
            if let Some(action) = complete {
                let label = if path.current.is_empty() {
                    "不选此组目标"
                } else {
                    "确认目标"
                };
                m.push("ok", label, finish_slot(g, who, path, &action));
            }
        }
    }
    if m.choices.is_empty() {
        return Err("当前选择没有合法的后续操作".into());
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

// Score the whole target assignment, keeping the source and destination of
// a fight, a split pump or a bounce-and-recover effect separate.
pub(super) fn score(g: &Game, who: PlayerId, p: &super::Printing, action: &Action) -> Option<i32> {
    let Action::Cast { choices, .. } = action else {
        return None;
    };
    let x = choices.x.min(50) as i32;
    let friendly = matches!(
        p.name,
        "Cloudshift"
            | "Otherworldly Journey"
            | "Quantum Misalignment"
            | "Miraculous Recovery"
            | "Acrobatic Maneuver"
            | "Blur"
            | "Emerge Unscathed"
            | "Long Road Home"
            | "Turn to Mist"
            | "Center Soul"
            | "Disturbed Burial"
            | "Flicker of Fate"
            | "Footsteps of the Goryo"
            | "Justiciar's Portal"
            | "Quasiduplicate"
            | "Wings of Velis Vel"
            | "Dig Site Inventory"
            | "Liberate"
            | "Planar Incision"
            | "Profound Journey"
            | "Spaceshift"
            | "Viridescent Wisps"
            | "Flame On!"
            | "Turn the Earth"
    );
    if p.name == "Grave Upheaval" {
        return Some(
            choices
                .targets
                .iter()
                .flatten()
                .filter_map(|t| match t {
                    Target::Object(id) => {
                        Some(4 + g.card_view(*id).power.unwrap_or_default().max(0))
                    }
                    _ => None,
                })
                .max()
                .unwrap_or_default(),
        );
    }
    if p.name == "Avengers Disassembled" {
        let mut score = 0;
        if choices.modes.contains(&0) {
            score += g
                .battlefield
                .iter()
                .filter(|&&id| {
                    g.is_creature(id) && g.card_view(id).toughness.is_some_and(|v| v <= 3)
                })
                .map(|&id| if g.obj(id).controller == who { -4 } else { 4 })
                .sum::<i32>();
        }
        if choices.modes.contains(&1) {
            score += if choices
                .targets
                .iter()
                .flatten()
                .any(|t| matches!(t,Target::Object(id) if g.obj(*id).controller==who))
            {
                -4
            } else {
                1
            };
        }
        return Some(score);
    }
    if matches!(p.name, "March of the Multitudes" | "Fractal Summoning") {
        return Some(if x > 0 { 3 + x } else { 0 });
    }
    if p.name == "Blasphemous Act" {
        return Some(
            g.battlefield
                .iter()
                .filter(|&&id| {
                    g.is_creature(id) && g.card_view(id).toughness.is_some_and(|v| v <= 13)
                })
                .map(|&id| if g.obj(id).controller == who { -4 } else { 4 })
                .sum(),
        );
    }
    let enemy = matches!(
        p.name,
        "Drown in Filth" | "Shamble Back" | "Unwilling Recruit"
    );
    // For Charms, a target slot belongs to the selected mode. Reading
    // ValidTgts in script order mixes unrelated choices (pump vs removal).
    let modal = p
        .chain
        .is_some_and(|c| matches!(c.target, "cast190" | "cast191"))
        .then(|| p.script.lines().find(|l| l.starts_with("A:SP$ Charm ")))
        .flatten()
        .and_then(|line| line.split_once("Choices$ "))
        .and_then(|(_, choices)| choices.split_whitespace().next());
    let mut selected = Vec::new();
    if let Some(names) = modal {
        for &index in &choices.modes {
            let key = names.split(',').nth(index)?;
            let line = p.script.lines().find(|l| {
                l.strip_prefix("SVar:")
                    .and_then(|s| s.split_once(':'))
                    .is_some_and(|(k, _)| k == key)
            })?;
            if line.contains("ValidTgts$") {
                selected.push(line);
            }
        }
        if choices.targets.iter().all(Vec::is_empty) {
            return Some(match (p.name, choices.modes.as_slice()) {
                (
                    "Defend the Campus"
                    | "Your Temple Is Under Attack"
                    | "Goblin Surprise"
                    | "You See a Pair of Goblins",
                    [0],
                )
                | ("You Meet in a Tavern", [1]) => {
                    let affected = g
                        .battlefield
                        .iter()
                        .filter(|&&c| g.obj(c).controller == who && g.is_creature(c))
                        .count();
                    2 * affected as i32
                }
                ("Goblin Surprise" | "You See a Pair of Goblins", [1]) => 5,
                _ => 3,
            });
        }
    }
    if !handles(p) && !friendly && !enemy && choices.targets.iter().flatten().count() < 2 {
        return None;
    }
    let mut score = 0;
    for (index, slot) in choices.targets.iter().enumerate() {
        let line = selected.get(index).copied().unwrap_or_else(|| {
            p.script
                .lines()
                .filter(|l| l.contains("ValidTgts$"))
                .nth(index)
                .unwrap_or("")
        });
        let want_self = friendly
            || !enemy
                && (line.contains("YouCtrl")
                    || line.contains("YouOwn")
                    || line.contains("$ Draw ")
                    || line.contains("$ GainLife ")
                    || line.contains("$ Untap ")
                    || line.contains("$ PutCounter ") && !line.contains("Stun")
                    || line.contains("$ Pump")
                        && !line.contains("NumAtt$ -")
                        && !line.contains("NumDef$ -")
                        && !line.contains("KW$ HIDDEN CARDNAME can't")
                    || line.contains("Origin$ Graveyard") && line.contains("Destination$ Hand"));
        let want_self = if modal.is_some() && line.contains("ValidTgts$ Opponent") {
            false
        } else {
            want_self
        };
        for t in slot {
            let owner = match t {
                Target::Object(id) => g.obj(*id).controller,
                Target::Player(id) => *id,
            };
            score += if (owner == who) == want_self { 5 } else { -5 };
        }
    }
    Some(if score > 0 {
        score + x
    } else if choices.targets.iter().all(Vec::is_empty)
        && (p.script.contains("$ Draw ") || friendly)
    {
        2
    } else {
        0
    })
}
