//! Keep ordinary ability indexes separate from mana indexes. Never collapse
//! multiple costs for the same target into an implicit sacrifice or discard.
use super::*;

pub(super) fn handles(g: &Game, id: ObjectId) -> bool {
    let o = g.obj(id);
    o.zone == Zone::Battlefield
        && !o.token
        && !o.form.face_down
        && mana_printing(g, id).is_some_and(|p| {
            matches!(p.name, "Argoth, Sanctum of Nature" | "Hanweir Battlements")
                || g.shows_back(id) && matches!(p.name, "Urza, Lord Protector" | "Titania, Voice of Gaea")
                || p.chain.is_some_and(|c| {
                matches!(c.target, "tap189" | "tap190" | "tap191" | "active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202")
                    || (matches!(c.target,"static191" | "arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202" | "trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202")
                        && (p.script.contains("\nK:Equip:") || p.script.contains("\nK:Outlast:")))
                    || (matches!(c.target, "trigger189" | "trigger190" | "static190" | "trigger191" | "static191" | "arrival191")
                        && p.script.lines().any(|l| l.starts_with("A:AB$ ")))
            })
        })
}
pub(super) fn line(p: &Printing, mana: bool, index: usize) -> &'static str {
    if p.name == "Springjack Pasture" && !mana && index == 1
        || p.name == "The Belligerent and Useless Island" && !mana {
        return p.copy_rules.lines().last().unwrap_or(p.copy_rules);
    }
    if !mana && index == 0 && p.chain.is_some_and(|c| matches!(c.target,"static191" | "arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202" | "trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202")) {
        if let Some(cost) = p.script.lines().find_map(|l| l.strip_prefix("K:Equip:")) {
            return match cost {
                "1" => "佩带{1}",
                "3" => "佩带{3}",
                "4" => "佩带{4}",
                "3 W" => "佩带{3}{W}",
                "Sac<1/Creature>" => "佩带～牺牲一个生物",
                _ => p.copy_rules,
            };
        }
        if p.script.contains("\nK:Outlast:G\n") {
            return "延生{G}，{T}：在此生物上放置一个+1/+1指示物。只能于法术时机起动。";
        }
        if p.script.contains("\nK:Outlast:W\n") {
            return "延生{W}，{T}：在此生物上放置一个+1/+1指示物。只能于法术时机起动。";
        }
    }
    let mut text = p
        .copy_rules
        .lines()
        .filter(|l| l.contains('：') || l.contains(": "));
    let mut n = 0;
    for l in p.script.lines().filter(|l| l.starts_with("A:AB$ ")) {
        let row = text.next().unwrap_or(p.copy_rules);
        if (l.starts_with("A:AB$ Mana ") || l.starts_with("A:AB$ ManaReflected ")) == mana {
            if n == index {
                return row;
            }
            n += 1
        }
    }
    p.copy_rules
}
fn path(a: &Action) -> Vec<Target> {
    let Action::Activate { choices, .. } = a else {
        return vec![];
    };
    choices
        .targets
        .iter()
        .flatten()
        .copied()
        .chain(
            choices
                .sacrifice
                .iter()
                .chain(&choices.discard)
                .copied()
                .map(Target::Object),
        )
        .collect()
}
pub(super) fn fill(
    g: &Game,
    player: PlayerId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    let Some(id) = sel.permanent.or_else(|| {
        sel.aiming
            .filter(|_| sel.loyalty_index.is_some())
            .map(|x| x.0)
    }) else {
        return Ok(false);
    };
    if !handles(g, id) {
        return Ok(false);
    }
    let p = printing(&g.obj(id).card.name);
    let ability_text = |index: usize| {
        if g.shows_back(id) && matches!(p.name, "Urza, Lord Protector" | "Titania, Voice of Gaea") {
            if let Some(rules) = reverse(p, "ReverseRules") {
                return rules.lines().filter(|s| s.contains('：') || s.contains(": ")).nth(index).unwrap_or(rules);
            }
        }
        line(p, false, index)
    };
    let actions = g.legal_actions_of_card(player, id);
    if let Some(index) = sel.loyalty_index {
        m.kind = "InputSelectTargets";
        m.message = if p.chain.is_some_and(|c| matches!(c.target,"static191" | "arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202" | "trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202")) && p.script.contains("\nK:Equip:") {
            "选择要佩带的生物"
        } else {
            ability_text(index)
        }.into();
        let slot = sel.new_targets.len();
        for a in actions {
            let Action::Activate {
                index: i,
                ref choices,
                ..
            } = a
            else {
                continue;
            };
            if index != i {
                continue;
            }
            let steps = path(&a);
            if !steps.starts_with(&sel.new_targets) {
                continue;
            }
            let Some(&t) = steps.get(slot) else { continue };
            let (key, label) = if let Target::Object(id) = t {
                if g.obj(id).zone == Zone::Hand {
                    m.kind = "dialog";
                    (format!("choice:{}", m.choices.len()), label(g, id))
                } else {
                    target_option(g, player, t)?
                }
            } else {
                target_option(g, player, t)?
            };
            if m.choices.iter().any(|c| c.key == key) {
                continue;
            }
            if slot >= choices.targets.iter().flatten().count() {
                m.message = if choices.sacrifice.is_empty() {
                    "选择要弃掉的牌"
                } else {
                    "选择要牺牲的永久物"
                }
                .into();
            }
            let answer = if slot + 1 < steps.len() {
                Answer::PickNewTarget(t)
            } else {
                Answer::Submit(a)
            };
            m.push(key, label, answer);
        }
    } else {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        let mut offset = 0;
        for a in actions {
            let Action::Activate { index, .. } = a else {
                continue;
            };
            offset = offset.max(index + 1);
            let key = format!("choice:{index}");
            if m.choices.iter().any(|c| c.key == key) {
                continue;
            }
            let optional_targets = p.chain.is_some_and(|c| matches!(c.target,"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))
                && p.script.contains("TargetMin$ 0");
            let station = p.script.contains("K:Station:");
            let ans = if loyalty_damage_limit(g, &a).is_some() {
                Answer::ChooseAmount(a)
            } else if path(&a).is_empty() && !optional_targets && !station {
                Answer::Submit(a)
            } else {
                Answer::AimLoyalty(id, index)
            };
            m.push(key, if station {"驻站：横置另一个由你操控的生物"}else{ability_text(index)}, ans);
        }
        for a in g.legal_mana_actions(player, &|s| s == id) {
            let Action::ActivateMana { index, color, .. } = a else {
                continue;
            };
            let label = line(p, true, index);
            let label = if (p.name=="Wizard's Rockets" || index==1 && p.script.contains("SubCounter<X/STORAGE> | Produced$ Combo")) && color.is_none() {
                format!("任意颜色组合 · {label}")
            } else if let Some(c) = color {
                format!("{{{c:?}}} · {label}")
            } else {
                label.to_string()
            };
            m.push(format!("choice:{offset}"), label, Answer::Submit(a));
            offset += 1;
        }
    }
    if m.choices.is_empty() {
        return Err(format!("{}没有可用异能", p.zh));
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}
