//! Variable +1/+1 counter payments. The first selection is the target.
//! Each subsequent click spends one counter, including on the same creature.
use super::*;
use mtg_engine::{card::CounterKind, decision::CounterTake, Choices};

pub(super) fn counter_cost(
    g: &Game,
    player: PlayerId,
    source: ObjectId,
    index: usize,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    m.kind = "InputSelectTargets";
    let Some((&target, payments)) = sel.new_targets.split_first() else {
        for a in g.legal_actions_of_card(player, source) {
            let Action::Activate {
                index: which,
                choices,
                ..
            } = a
            else {
                continue;
            };
            if which != index {
                continue;
            }
            let Some(&t) = choices.targets.first().and_then(|ts| ts.first()) else {
                continue;
            };
            let (key, label) = target_option(g, player, t)?;
            if !m.choices.iter().any(|c| c.key == key) {
                m.push(key, label, Answer::PickNewTarget(t));
            }
        }
        m.push("cancel", "取消", Answer::PermanentMenu(None));
        return Ok(true);
    };
    let kind = CounterKind::P1P1;
    let mut choices = Choices {
        targets: vec![vec![target]],
        x: payments.len() as u32,
        ..Default::default()
    };
    let mut picks = Vec::new();
    for &pay in payments {
        let Target::Object(card) = pay else {
            return Err("只能从生物上移去指示物".into());
        };
        if !picks.contains(&card) {
            picks.push(card)
        }
        choices.counter_takes.push(CounterTake {
            card,
            kind: kind.clone(),
            n: 1,
        });
    }
    if !picks.is_empty() {
        choices.cost_picks.push(picks);
    }
    m.message = format!(
        "选择要移去 +1/+1 指示物的生物，每次移去一个（已选 {} 个）",
        choices.x
    );
    let candidate = |choices| Action::Activate {
        source,
        index,
        choices,
    };
    let current = candidate(choices.clone());
    if g.check_action(player, &current).is_ok() {
        m.push(
            "ok",
            format!("确认移去 {} 个指示物", choices.x),
            Answer::Submit(current),
        );
    }
    for &card in &g.battlefield {
        let t = Target::Object(card);
        let used = payments.iter().filter(|&&c| c == t).count();
        let available = g.obj(card).counters.get(&kind).copied().unwrap_or(0).max(0) as usize;
        if available <= used || g.obj(card).controller != player || !g.is_creature(card) {
            continue;
        }
        let mut next = choices.clone();
        next.x += 1;
        next.counter_takes.push(CounterTake {
            card,
            kind: kind.clone(),
            n: 1,
        });
        if next.cost_picks.is_empty() {
            next.cost_picks.push(Vec::new());
        }
        if !next.cost_picks[0].contains(&card) {
            next.cost_picks[0].push(card);
        }
        if g.check_action(player, &candidate(next)).is_ok() {
            let (key, label) = target_option(g, player, t)?;
            m.push(
                key,
                format!("{label}（还可移去 {} 个）", available - used),
                Answer::PickNewTarget(t),
            );
        }
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}
