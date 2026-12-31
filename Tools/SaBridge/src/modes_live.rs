//! Match-scoped auxiliary decks. Keep all private material out of shared command views.
use super::*;
use mtg_engine::{CardDb, CardDef};
use mtgb_sa::variants::{Kind, MATERIALS};
use std::sync::Arc;

// Existing Unity planar die widget accepts only a positive card-style ID. It
// represents a special action and must not collide with a plane's own ability.
pub(crate) const DIE_ID: u32 = i32::MAX as u32;

// Emissary's Ploy suspends the start procedure before the companion window.
pub(crate) fn before_companions(g: &Game) -> bool {
    matches!(g.pending(),Decision::PickNumber{source:Some(id),purpose:Purpose::ChooseNumber,..}
        if kind(g,id)==Some("conspiracy"))
}

#[derive(Deserialize, Default)]
pub(super) struct Agenda {
    #[serde(default)]
    names: Vec<String>,
}

pub(super) fn enabled(d: &Deck) -> bool {
    !d.planes.is_empty()
        || !d.schemes.is_empty()
        || !d.vanguards.is_empty()
        || !d.conspiracies.is_empty()
}

pub(crate) fn seats(format: &str, decks: &[Deck]) -> usize {
    // A Conspiracy table is still a Limited game, even if nobody registered
    // an agenda. Each player retains a distinct seat from the original draft.
    if format == "draft" && (3..=5).contains(&decks.len()) {
        let mut seen = std::collections::HashSet::new();
        if decks.iter().all(|deck| deck.draft.as_ref().is_some_and(|d|
            (1..=8).contains(&d.seat) && seen.insert(d.seat))) {
            return decks.len();
        }
        return 2;
    }
    // Seat count is independent of Commander Draft's 60-card exception.
    if format == "commander" && (3..=5).contains(&decks.len()) {
        return decks.len();
    }
    if format == "commander"
        || (!matches!(format, "duelcommander" | "brawl") && decks.len() == 4 && decks.iter().any(enabled))
    {
        4
    } else {
        2
    }
}

pub(super) fn resolve(
    db: &mut CardDb,
    ids: &mut Printings,
    key: &str,
    kind: Kind,
) -> Result<(Arc<CardDef>, &'static str), String> {
    let &(printed, _) = variant_printings()
        .iter()
        .find(|(k, _)| *k == key)
        .ok_or_else(|| format!("没有该辅助印刷 {key}"))?;
    let mut def = MATERIALS.resolve(db, key, kind)?;
    // Arc identity follows the same physical printing through shuffles,
    // including two copies of the same scheme printed in different sets.
    Arc::make_mut(&mut def);
    ids.auxiliary.push((def.clone(), printed));
    Ok((def, printed))
}

pub(super) fn install(
    g: &mut Game,
    db: &mut CardDb,
    ids: &mut Printings,
    decks: &[Deck],
    limited: bool,
    life: i32,
) -> Result<(), String> {
    let plane_count = decks.iter().filter(|d| !d.planes.is_empty()).count();
    let shared = plane_count == 1;
    if plane_count != 0 && !shared && plane_count != decks.len() {
        return Err("个人时空牌库需要每席各自登记".into());
    }
    let mut planes = Vec::new();
    let mut boss = None;
    for (i, d) in decks.iter().enumerate() {
        let who = PlayerId(i as u8);
        if !d.planes.is_empty() {
            let minimum = if shared { 40 } else { 10 };
            if !(minimum..=500).contains(&d.planes.len()) {
                return Err(format!("时空牌库须有 {minimum} 至 500 张牌"));
            }
            let mut deck = Vec::with_capacity(d.planes.len());
            let mut seen = std::collections::HashSet::new();
            let mut phenomena = 0;
            for key in &d.planes {
                let kind = if MATERIALS.label(key, Kind::Phenomenon).is_ok() {
                    phenomena += 1;
                    Kind::Phenomenon
                } else {
                    Kind::Plane
                };
                let (def, _) = resolve(db, ids, key, kind)?;
                if !seen.insert(def.name.clone()) {
                    return Err("时空牌库不能有同名牌".into());
                }
                deck.push(def);
            }
            if phenomena > if shared { 2 * decks.len() } else { 2 } {
                return Err("时空牌库中的现象过多".into());
            }
            planes.push(deck);
        }
        if !d.schemes.is_empty() {
            if boss.replace(who).is_some() {
                return Err("只有一个席位可以登记魔王邪计牌库".into());
            }
            if !(20..=500).contains(&d.schemes.len()) {
                return Err("邪计牌库须有 20 至 500 张牌".into());
            }
            let mut counts = HashMap::new();
            let mut stack = Vec::with_capacity(d.schemes.len());
            for key in &d.schemes {
                let (def, _) = resolve(db, ids, key, Kind::Scheme)?;
                let count = counts.entry(def.name.clone()).or_insert(0);
                *count += 1;
                if *count > 2 {
                    return Err("同名邪计最多两张".into());
                }
                stack.push(def);
            }
            g.set_scheme_deck(who, stack);
        }
    }
    if !planes.is_empty() {
        g.set_planechase(planes, shared);
    }
    if let Some(p) = boss {
        let expected = g.seat.rules.map_or(20, |r| r.starting_life);
        if life != expected {
            return Err(format!("魔王局的英雄起始生命应为 {expected}"));
        }
        g.set_archenemy(p);
    }
    for (i, d) in decks.iter().enumerate() {
        let who = PlayerId(i as u8);
        if d.vanguards.len() > 1 {
            return Err("每席至多登记一张先锋头像".into());
        }
        if let Some(key) = d.vanguards.first() {
            let (def, key) = resolve(db, ids, key, Kind::Vanguard)?;
            let id = g.add_vanguard(who, def);
            ids.cards.insert(id, key);
        }
        if d.conspiracies.len() > 500
            || (!d.conspiracy_names.is_empty() && d.conspiracy_names.len() != d.conspiracies.len())
        {
            return Err("诡局牌张数或议程名称组数不符".into());
        }
        for (j, key) in d.conspiracies.iter().enumerate() {
            let names = d
                .conspiracy_names
                .get(j)
                .map(|n| n.names.clone())
                .unwrap_or_default();
            let (def, key) = resolve(db, ids, key, Kind::Conspiracy)?;
            let id = g
                .add_conspiracy(who, def, names)
                .map_err(|e| format!("诡局登记失败：{e}"))?;
            ids.cards.insert(id, key);
        }
        if limited && !g.conspiracy_deck_legal(who, 40) {
            return Err(format!(
                "限制赛主牌至少需要 {} 张且须满足诡局限制",
                g.conspiracy_minimum(who, 40)
            ));
        }
    }
    Ok(())
}

pub(crate) fn kind(g: &Game, id: ObjectId) -> Option<&'static str> {
    let types = &g.obj(id).def.types;
    [
        ("Plane", "plane"),
        ("Phenomenon", "phenomenon"),
        ("Scheme", "scheme"),
        ("Vanguard", "vanguard"),
        ("Conspiracy", "conspiracy"),
    ]
    .into_iter()
    .find_map(|(sub, key)| types.has_subtype(sub).then_some(key))
}
pub(crate) fn source(g: &Game, id: ObjectId) -> bool {
    matches!(g.obj(id).zone, Zone::Command | Zone::Gone) && kind(g, id).is_some()
}
pub(crate) fn active(g: &Game, id: ObjectId) -> bool {
    g.obj(id).zone == Zone::Command && kind(g, id).is_some()
}
pub(super) fn rival(g: &Game, who: PlayerId) -> PlayerId {
    let next = g.next_alive_after(who);
    if g.is_opponent(who, next) {
        next
    } else {
        g.opponents(who).into_iter().next().unwrap_or(next)
    }
}

pub(super) fn roll(g: &Game, a: &Action) -> bool {
    let Action::Activate { source, index, .. } = a else {
        return false;
    };
    g.is_planechase()
        && kind(g, *source) == Some("plane")
        && g.activated_of(*source).get(*index).is_some_and(|ab| {
            ab.ability.nodes.iter().any(|n| {
                matches!(
                    n.effect,
                    mtg_engine::card::Effect::Keyword(
                        mtg_engine::card::keyword::additions::KwEffect::PlanarDie
                    )
                )
            })
        })
}

pub(super) fn special_actions(g: &Game, player: PlayerId, actions: &mut Vec<Action>, m: &mut Menu) {
    // The priority glance keeps one activation per source. On a plane with
    // its own printed activation (Talon Gates), rolling is a separate button.
    // Recover only a legal roll for that same plane, never fabricate one.
    if g.is_planechase() && !actions.iter().any(|a| roll(g, a)) {
        let extra = actions.iter().find_map(|a| match a {
            Action::Activate { source, .. } if kind(g, *source) == Some("plane") =>
                g.legal_actions_of_card(player, *source).into_iter().find(|a| roll(g, a)),
            _ => None,
        });
        actions.extend(extra);
    }
    let mut offered = false;
    actions.retain(|a| {
        let Action::Activate { source, .. } = a else {
            return true;
        };
        if !active(g, *source) {
            return true;
        }
        if roll(g, a) {
            if !offered {
                let cost = g.planar_rolls_this_turn();
                m.push(
                    format!("card:{DIE_ID}"),
                    format!("掷时空骰 · 支付{{{cost}}}"),
                    Answer::Submit(a.clone()),
                );
                offered = true;
            }
            return false;
        }
        if g.agenda_hidden(*source) {
            if let Some((title, _)) = g.agenda_for(*source, player) {
                m.push(
                    format!("card:{}", source.0 + 1),
                    format!("揭示「{}」", printing(&title).zh),
                    Answer::Submit(a.clone()),
                );
            }
            return false;
        }
        true
    });
}

pub(super) fn bot_priority(g: &Game, who: PlayerId, actions: &mut Vec<Action>) -> Option<Action> {
    let mut use_card = None;
    for a in actions.iter() {
        let Action::Activate {
            source,
            index,
            choices,
        } = a
        else {
            continue;
        };
        if !active(g, *source) {
            continue;
        }
        if g.agenda_hidden(*source) {
            if g.agenda_for(*source, who).is_some() {
                return Some(a.clone());
            }
            continue;
        }
        if roll(g, a) {
            if g.planar_rolls_this_turn() == 0 {
                return Some(a.clone());
            }
            continue;
        }
        // Repeated free activations can cycle without advancing priority.
        // Spend a single activation per source/index and avoid allied harm.
        if !g.stack.is_empty()
            || !g.is_turn_of(who)
            || g.step != mtg_engine::Step::Main2
            || g.obj(*source).activations.get(index).copied().unwrap_or(0) > 0
        {
            continue;
        }
        let offensive = printing(&g.obj(*source).card.name)
            .script
            .lines()
            .filter(|l| l.starts_with("A:AB$ "))
            .nth(*index)
            .is_some_and(|line| {
                ["Destroy", "DealDamage", "LoseLife", "Discard", "Curse"]
                    .iter()
                    .any(|s| line.contains(s))
            });
        if choices.targets.iter().flatten().any(|t| {
            let owner = match t {
                Target::Player(p) => *p,
                Target::Object(id) => g.obj(*id).controller,
            };
            offensive != g.is_opponent(who, owner)
        }) {
            continue;
        }
        if g.check_action(who, a).is_ok() {
            use_card = Some(a.clone());
            break;
        }
    }
    actions.retain(|a| !matches!(a,Action::Activate{source,..} if active(g,*source)));
    use_card
}

pub(super) fn opening(g: &Game, m: &mut Menu) -> Result<bool, String> {
    let Decision::PickOptions {
        player,
        source: Some(id),
        purpose: Purpose::ChoosePile,
        options,
        ..
    } = g.pending()
    else {
        return Ok(false);
    };
    let Some(hands) = g.backup_plan_hands(player) else {
        return Ok(false);
    };
    if hands.len() != options.len() || kind(g, id) != Some("conspiracy") {
        return Err("备用计划手牌与选择数量不一致".into());
    }
    m.kind = "dialog";
    m.message = "选择一组起手牌，其余洗回牌库。".into();
    for (idx, h) in hands.iter().enumerate() {
        let names = h
            .iter()
            .map(|&c| object_name(g, c))
            .collect::<Vec<_>>()
            .join("、");
        m.push(
            format!("choice:{idx}"),
            format!("第 {} 组 · {names}", idx + 1),
            Answer::Submit(Action::PickOptions { picks: vec![idx] }),
        );
    }
    Ok(true)
}

// Preserve the native target and price witnesses for each legal X. A player
// first chooses the price, then the target, then any sacrifice or discard.
pub(super) fn amount(
    g: &Game,
    who: PlayerId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    let Some(Action::Activate {
        source,
        index,
        choices,
    }) = &sel.variable
    else {
        return Ok(false);
    };
    if !active(g, *source) {
        return Ok(false);
    }
    let aiming = sel.aiming.is_some();
    m.kind = if aiming {
        "InputSelectTargets"
    } else {
        "dialog"
    };
    m.message = format!(
        "{} · {}",
        object_name(g, *source),
        if aiming {
            "选择目标"
        } else {
            "选择 X 的值"
        }
    );
    let mut keys = std::collections::HashSet::new();
    for action in g.legal_actions_of_card(who, *source) {
        let Action::Activate {
            index: i,
            choices: c,
            ..
        } = &action
        else {
            continue;
        };
        if i != index {
            continue;
        }
        let target = c.targets.iter().flatten().next().copied();
        let (key, label) = if aiming {
            if c.x != choices.x {
                continue;
            }
            let Some(t) = target else { continue };
            target_option(g, who, t)?
        } else {
            (format!("choice:{}", c.x), format!("X = {}", c.x))
        };
        if !keys.insert(key.clone()) {
            continue;
        }
        let answer = if !aiming && target.is_some() {
            Answer::AimAmount(action)
        } else {
            table_live::paid(g, who, action)
        };
        m.push(key, label, answer);
    }
    if m.choices.is_empty() {
        return Err("没有可用的异能选项".into());
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}

pub(super) fn trigger_mode(
    g: &Game,
    id: ObjectId,
    options: &[Opt],
    min: usize,
    max: usize,
    m: &mut Menu,
) -> Result<bool, String> {
    if !source(g, id) {
        return Ok(false);
    }
    let name = g.obj(id).card.name.as_str();
    let lines: &[&str] = match name {
        "Ketria" if options.len() == 2 => &["放进战场", "置于手上"],
        "Ketria" => &["警戒", "威慑", "践踏"],
        "I Will Savor Your Agony" => &["消灭目标生物", "目标牌手抓一张牌", "目标牌手获得5点生命"],
        "Introductions Are in Order" => &["搜寻并展示生物牌", "从手上将生物牌放进战场"],
        "Kneel Before My Legions" => &["派出稻草人", "强化己方生物"],
        "My Wings Enfold All" => &["抓两张牌", "本回合复制瞬间与法术"],
        "You Exist Only to Amuse" => &["派出魔鬼", "削弱对手的生物"],
        _ => return Ok(false),
    };
    // The engine supplies several distinct selectable slots for repeatable
    // modes. Collapse only slot permutations with identical printed choices.
    if options.len() > 9 || min > max {
        return Err("模式数量异常".into());
    }
    let mut seen = std::collections::HashSet::new();
    m.kind = "dialog";
    m.message = printing(name).self_trigger.into();
    for mask in 0..(1usize << options.len()) {
        if !(min..=max).contains(&(mask.count_ones() as usize)) {
            continue;
        }
        let picks = (0..options.len())
            .filter(|&i| mask & (1 << i) != 0)
            .collect::<Vec<_>>();
        let mut modes = Vec::new();
        for &i in &picks {
            let Opt::Mode(j) = &options[i] else {
                return Err("模式格式异常".into());
            };
            modes.push(*j);
        }
        modes.sort_unstable();
        if !seen.insert(modes.clone()) {
            continue;
        }
        let words = modes
            .into_iter()
            .map(|i| lines.get(i).copied().ok_or("模式编号异常"))
            .collect::<Result<Vec<_>, _>>()?;
        let label = if words.is_empty() {
            "不选择模式".into()
        } else {
            words.join("、")
        };
        m.push(
            format!("choice:{}", m.choices.len()),
            label,
            Answer::Submit(Action::PickOptions { picks }),
        );
    }
    Ok(true)
}
