//! X may determine a cost (sacrifice X lands) or the number of tokens.
use super::*;
pub(super) fn fill(
    g: &Game,
    player: PlayerId,
    id: ObjectId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    let n = &g.obj(id).card.name;
    if n == "Iron Fist, Hero for Hire" {
        if sel.loyalty_index.is_none() {
            m.kind = "dialog";
            m.message = "getAbilityToPlay".into();
            m.push(
                "choice:0",
                surge_menu::line(printing(n), false, 0),
                Answer::AimLoyalty(id, 0),
            );
        } else {
            m.kind = "InputSelectTargets";
            m.message = "选择至多五个目标来分配 5 点伤害".into();
            let mut targets = sel.new_targets.clone();
            let candidate = |chosen: &[Target]| {
                let a = Action::Activate {
                    source: id,
                    index: 0,
                    choices: mtg_engine::Choices {
                        targets: vec![chosen.to_vec()],
                        ..Default::default()
                    },
                };
                g.check_action(player, &a).is_ok().then_some(a)
            };
            if let Some(a) = candidate(&targets) {
                m.push(
                    "ok",
                    format!("确认 {} 个目标", targets.len()),
                    Answer::Submit(a),
                );
            }
            if targets.len() < 5 {
                for t in g
                    .battlefield
                    .iter()
                    .copied()
                    .map(Target::Object)
                    .chain((0..2).map(|p| Target::Player(PlayerId(p))))
                {
                    if targets.contains(&t) {
                        continue;
                    }
                    targets.push(t);
                    if candidate(&targets).is_some() {
                        let (key, label) = target_option(g, player, t)?;
                        m.push(key, label, Answer::PickNewTarget(t));
                    }
                    targets.pop();
                }
            }
        }
        m.push("cancel", "取消", Answer::PermanentMenu(None));
        return Ok(true);
    }
    if n != "Copper-Leaf Angel" && n != "Treasure Vault" {
        return Ok(false);
    }
    let all = g.legal_actions_of_card(player, id);
    if n == "Treasure Vault" {
        m.kind = "dialog";
        m.message = "选择异能或 X 的数值".into();
        for a in g.legal_mana_actions(player, &|x| x == id) {
            m.push("choice:0", "产生 {C}", Answer::Submit(a));
        }
        for a in all {
            if let Action::Activate { ref choices, .. } = a {
                m.push(
                    format!("choice:{}", m.choices.len()),
                    format!("牺牲宝窖，派出 {} 个珍宝", choices.x),
                    Answer::Submit(a),
                );
            }
        }
    } else if sel.loyalty_index.is_none() {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        m.push(
            "choice:0",
            "牺牲任意数量的地，放置等量的 +1/+1 指示物",
            Answer::AimLoyalty(id, 0),
        );
    } else {
        m.kind = "InputSelectTargets";
        m.message = "选择要牺牲的地".into();
        let mut selected = sel
            .new_targets
            .iter()
            .filter_map(|t| {
                if let Target::Object(x) = t {
                    Some(*x)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let candidate = |chosen: &[ObjectId]| {
            let a = Action::Activate {
                source: id,
                index: 0,
                choices: mtg_engine::Choices {
                    x: chosen.len() as u32,
                    sacrifice: chosen.to_vec(),
                    ..Default::default()
                },
            };
            g.check_action(player, &a).is_ok().then_some(a)
        };
        if let Some(a) = candidate(&selected) {
            m.push(
                "ok",
                format!("牺牲 {} 张地", selected.len()),
                Answer::Submit(a),
            );
        }
        for &x in &g.battlefield {
            if selected.contains(&x) {
                continue;
            }
            selected.push(x);
            if candidate(&selected).is_some() {
                let t = Target::Object(x);
                let (key, label) = target_option(g, player, t)?;
                m.push(key, label, Answer::PickNewTarget(t));
            }
            selected.pop();
        }
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}
