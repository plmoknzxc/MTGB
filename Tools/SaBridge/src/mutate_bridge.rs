//! Mutate uses a real alternate cast. Retain the checked cost and target all
//! the way to submission, and leave the over/under decision to resolution.
use super::{cast_path, printing, target_option, Answer, Menu, Printing, Printings};
use mtg_engine::{decision::AltCast, Action, Game, ObjectId, PlayerId, Target, Zone};

// A meld pair uses the same physical-parts list but is displayed via its back face.
pub fn mutated(g: &Game, id: ObjectId) -> bool {
    !g.merged_cards(id).is_empty()
        && !(g.obj(id).card.layout == mtg_engine::card::Layout::Meld && g.shows_back(id))
}

pub fn price(p: &Printing) -> Option<&'static str> {
    p.script.lines().find_map(|s| s.strip_prefix("K:Mutate:"))
}
fn symbols(price: &str) -> String {
    price
        .split_whitespace()
        .map(|s| match s.as_bytes() {
            [a, b] if b"WUBRG".contains(a) && b"WUBRG".contains(b) => {
                format!("{{{}/{}}}", *a as char, *b as char)
            }
            _ => format!("{{{s}}}"),
        })
        .collect()
}

pub(super) fn fill(
    g: &Game,
    who: PlayerId,
    path: &cast_path::Path,
    m: &mut Menu,
    cost: &str,
) -> Result<(), String> {
    let id = path.card;
    let p = printing(&g.obj(id).card.name);
    let actions = g.legal_actions_of_card(who, id);
    let alternate = actions.iter().find_map(|a| match a {
        Action::Cast { choices, .. } if choices.alt == Some(AltCast::Mutate) => Some(choices),
        _ => None,
    });
    let grave = g.obj(id).zone == Zone::Graveyard;
    if path.payment_mode.is_none() && !grave {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        if let Some(a) = actions
            .iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_none()))
        {
            let normal = p
                .script
                .lines()
                .find_map(|s| s.strip_prefix("ManaCost:"))
                .ok_or("缺少生物费用")?;
            m.push(
                "choice:0",
                format!("施放生物 {}", symbols(normal)),
                Answer::Submit(a.clone()),
            );
        }
        if let Some(c) = alternate {
            let mut next = path.clone();
            next.payment_mode = Some((c.kicked, c.assist, c.alt, c.optional_costs.clone()));
            m.push(
                "choice:1",
                format!("合变 {}", symbols(cost)),
                Answer::CastPath(next),
            );
        }
        // Blitz is a separate way to cast the creature. It neither targets
        // nor merges with a permanent, even if mutate is also available.
        for (index, a) in actions.iter().enumerate() {
            let Action::Cast { choices, .. } = a else { continue };
            if choices.alt.map(AltCast::kind) == Some(AltCast::Blitz) {
                m.push(
                    format!("choice:{}", index + 2),
                    super::stride_hand::blitz_label(g, who, id, choices),
                    cast_path::finish(g, who, a),
                );
            }
        }
    } else {
        let choices = alternate.ok_or("没有可用的合变施放方式")?;
        m.kind = "InputSelectTargets";
        m.message = format!("合变 {} · 选择一个由你拥有的非人类生物。", symbols(cost));
        for &host in &g.battlefield {
            let mut selected = choices.clone();
            let target = Target::Object(host);
            selected.targets = vec![vec![target]];
            let action = Action::Cast {
                card: id,
                choices: selected,
            };
            if g.check_action(who, &action).is_ok() {
                let (key, label) = target_option(g, who, target)?;
                m.push(key, label, Answer::Submit(action));
            }
        }
    }
    if m.choices.is_empty() {
        return Err("无合法的施放选项".into());
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

// Trigger and activation indices belong to the concatenated definition, even
// when the printed top card is a different creature.
pub fn source(
    g: &Game,
    id: ObjectId,
    trigger: Option<usize>,
    ability: Option<usize>,
) -> Option<&'static Printing> {
    if !mutated(g, id) {
        return None;
    }
    let parts = g.merged_cards(id);
    let mut index = trigger.or(ability)?;
    for piece in parts {
        let size = if trigger.is_some() {
            piece.def.triggers.len()
        } else {
            piece.def.activated.len()
        };
        if index < size {
            return (!piece.token).then(|| printing(&piece.def.name));
        }
        index -= size;
    }
    None
}

pub fn choice(g: &Game, id: ObjectId) -> Option<&'static Printing> {
    if !mutated(g, id) {
        return None;
    }
    if let Some(ctx) = g
        .placing
        .as_ref()
        .filter(|p| p.trigger.source == id)
        .and_then(|p| p.trigger.ctx.more.as_ref())
    {
        return source(g, id, ctx.trigger_index, None);
    }
    let ctx = g
        .resolving
        .as_ref()
        .filter(|r| r.item.source == id)?
        .item
        .ctx
        .more
        .as_ref()?;
    source(g, id, ctx.trigger_index, ctx.ability_index)
}

pub fn display(g: &Game, ids: &Printings, id: ObjectId, result: &mut serde_json::Value) {
    let parts = g.merged_cards(id);
    if !mutated(g, id) {
        return;
    }
    let Some(top) = parts.first() else { return };
    if let Some(origin) = top.origin.filter(|_| !top.token) {
        let p = printing(&top.def.name);
        result["printingKey"] = ids.key(g, origin).into();
        result["currentType"] = p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("Types:"))
            .unwrap_or("")
            .into();
        result["manaCost"] = symbols(
            p.script
                .lines()
                .find_map(|s| s.strip_prefix("ManaCost:"))
                .unwrap_or(""),
        )
        .into();
        if let Some((power, toughness)) = top.def.pt {
            result["basePower"] = power.into();
            result["baseToughness"] = toughness.into();
            result["effectiveBasePower"] = power.into();
            result["effectiveBaseToughness"] = toughness.into();
        }
        if let Some(fields) = result.as_object_mut() {
            for field in [
                "token",
                "tokenSourcePrintingKey",
                "stackableStateKnown",
                "stackablePermanent",
                "stackableSupport",
            ] {
                fields.remove(field);
            }
        }
    }
    let mut text = Vec::new();
    for (k, piece) in parts.iter().enumerate() {
        let (title, rules) = if piece.token {
            let Some((_, spec)) = piece.origin.and_then(|origin| ids.tokens.get(&origin)) else {
                continue;
            };
            (spec.zh, spec.keywords)
        } else {
            let p = printing(&piece.def.name);
            (p.zh, p.copy_rules)
        };
        text.push(format!(
            "{}「{}」",
            if k == 0 { "上层" } else { "下层" },
            title
        ));
        if !rules.is_empty() {
            text.push(rules.to_owned());
        }
    }
    result["currentRules"] = text.join("\n").into();
    result["currentColors"] = g
        .characteristics(id)
        .colors
        .iter()
        .fold(0u8, |v, c| v | (1 << c.index()))
        .into();
}
