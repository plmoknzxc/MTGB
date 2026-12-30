//! Keep the engine's complete paid action. A level-up permanent can also
//! have a granted ability or a mana ability with the same numeric index.
use super::*;
use mtg_engine::{
    card::{
        effects::misc::TailEffect, faces::FormEffect, Ability, Amount, CostPart, CounterKind,
        Effect, Keyword, ValidExpr,
    },
    decision::AltCast,
    mana::{Color, ManaCost, Shard},
};

fn prototype(g: &Game, id: ObjectId) -> Option<(i32, i32)> {
    g.obj(id).card.keywords.iter().find_map(|k| match k {
        Keyword::Prototype(_, p, t) => Some((*p, *t)),
        _ => None,
    })
}

pub(super) fn hand(g: &Game, id: ObjectId) -> bool {
    g.obj(id).zone == Zone::Hand
        && prototype(g, id).is_some()
        && printing(&g.obj(id).card.name)
            .chain
            .is_some_and(|c| c.target == "trigger202")
}

pub(crate) fn permanent(g: &Game, id: ObjectId) -> bool {
    let o = g.obj(id);
    o.zone == Zone::Battlefield
        && !o.form.face_down
        && (o.card.types.has_subtype("Class")
            || o.card.types.has_subtype("Case")
            || o.card.keywords.iter().any(|k| {
                matches!(k, Keyword::LevelUp(_))
                    || matches!(k, Keyword::Prototype(..))
                        && mana_printing(g, id)
                            .is_some_and(|p| p.chain.is_some_and(|c| c.target == "trigger202"))
            }))
}

pub(crate) fn solved(g: &Game, id: ObjectId) -> bool {
    static SOLVED: LazyLock<ValidExpr> =
        LazyLock::new(|| ValidExpr::parse("Card.IsSolved").expect("case predicate"));
    let o = g.obj(id);
    o.card.types.has_subtype("Case") && g.card_matches(&SOLVED, id, id, o.controller)
}

pub(crate) fn suspected(g: &Game, id: ObjectId) -> bool {
    static SUSPECT: LazyLock<ValidExpr> =
        LazyLock::new(|| ValidExpr::parse("Card.IsSuspected").expect("suspect predicate"));
    let o = g.obj(id);
    o.card.types.has_subtype("Skeleton") && g.card_matches(&SUSPECT, id, id, o.controller)
}

// Some Class and Case cards have multiple printed paragraphs. Restrict a
// target prompt only when exactly one current rule can identify that choice.
pub(super) fn target_prompt(g: &Game, id: ObjectId, m: &mut Menu) {
    if m.kind != "InputSelectTargets" || !permanent(g, id) {
        return;
    }
    if let Some(line) = g
        .placing
        .as_ref()
        .filter(|p| p.trigger.source == id)
        .and_then(|p| trigger_text(g, id, &p.trigger.ability))
        .filter(|s| s.contains("目标"))
    {
        m.message = line.into();
        return;
    }
    let p = printing(&g.obj(id).card.name);
    let mut entries = p.self_trigger.lines().filter(|text| text.contains("目标"));
    if let Some(line) = entries.next() {
        if entries.next().is_none() {
            m.message = line.into()
        }
    }
}

pub(super) fn mana(cost: &ManaCost) -> String {
    let mut s = String::new();
    if cost.generic > 0 {
        s.push_str(&format!("{{{}}}", cost.generic));
    }
    s.push_str(&"{C}".repeat(cost.colorless as usize));
    s.push_str(&"{S}".repeat(cost.snow as usize));
    for c in Color::ALL {
        s.push_str(&format!("{{{c:?}}}").repeat(cost.colored[c.index()] as usize));
    }
    for shard in &cost.shards {
        s.push_str(&match shard {
            Shard::Hybrid(a, b) => format!("{{{a:?}/{b:?}}}"),
            Shard::TwoOr(c) => format!("{{2/{c:?}}}"),
            Shard::Phyrexian(c) => format!("{{{c:?}/P}}"),
            Shard::PhyrexianHybrid(a, b) => format!("{{{a:?}/{b:?}/P}}"),
            Shard::ColorlessOr(c) => format!("{{C/{c:?}}}"),
        });
    }
    if s.is_empty() {
        s.push_str("{0}");
    }
    s
}

fn description(g: &Game, id: ObjectId, a: &Ability) -> Option<String> {
    // A response can change the level after activation. Read the announced
    // effect, including granted abilities, instead of today's counter count.
    let effect = &a.nodes.first()?.effect;
    match effect {
        Effect::Form(FormEffect::ClassLevel(lv)) => return Some(format!("将职业升至 {lv} 级")),
        Effect::PutCounter {
            kind: CounterKind::Named(k),
            ..
        } if k == "LEVEL" => return Some(if g.obj(id).card.name == "Under-Construction Skyscraper" {
            "升级，在此地上放置一个等级指示物"
        } else {
            "升级，在此生物上放置一个等级指示物"
        }.into()),
        _ => {}
    }
    let name = g.obj(id).card.name.as_str();
    Some(
        match name {
            "Brimstone Mage"
                if matches!(
                    effect,
                    Effect::DealDamage {
                        amount: Amount::Fixed(3),
                        ..
                    }
                ) =>
            {
                "对任意一个目标造成3点伤害"
            }
            "Brimstone Mage" => "对任意一个目标造成1点伤害",
            "Echo Mage"
                if g.obj(id)
                    .card
                    .activated
                    .get(1)
                    .is_some_and(|ab| &ab.ability == a) =>
            {
                "复制目标瞬间或法术咒语两次，你可以为复制品选择新目标"
            }
            "Echo Mage" => "复制目标瞬间或法术咒语，你可以为复制品选择新目标",
            "Enclave Cryptologist"
                if !a
                    .nodes
                    .iter()
                    .any(|n| matches!(n.effect, Effect::Discard { .. })) =>
            {
                "抓一张牌"
            }
            "Enclave Cryptologist" => "抓一张牌，然后弃一张牌",
            "Guul Draz Assassin"
                if matches!(
                    effect,
                    Effect::Pump {
                        power: Amount::Fixed(-4),
                        ..
                    }
                ) =>
            {
                "目标生物得-4/-4直到回合结束"
            }
            "Guul Draz Assassin" => "目标生物得-2/-2直到回合结束",
            "Kazandu Tuskcaller"
                if matches!(
                    effect,
                    Effect::Token {
                        amount: Amount::Fixed(2),
                        ..
                    }
                ) =>
            {
                "派出两个3/3绿色象衍生生物"
            }
            "Kazandu Tuskcaller" => "派出一个3/3绿色象衍生生物",
            "Kargan Dragonlord" | "Fallaji Dragon Engine" => "此生物得+1/+0直到回合结束",
            "Autonomous Assembler" => "在目标由你操控的组装工人上放置一个+1/+1指示物",
            "Rootwire Amalgam" => {
                "派出力量和防御力各为此生物力量三倍的魔像，它获得敏捷直到回合结束"
            }
            "Depth Charge Colossus" => "重置此生物",
            "Case of the Burning Masks" => {
                "放逐你牌库顶的三张牌，选择其中一张，本回合你可以使用该牌"
            }
            "Case of the Filched Falcon" => {
                "在目标非生物神器上放置四个+1/+1指示物，它额外成为具有飞行异能的0/0鸟生物"
            }
            "Case of the Stashed Skeleton" => "从你的牌库中搜寻一张牌，将它置于手上，然后洗牌",
            "Case of the Uneaten Feast" => "本回合中，你可以从你的坟墓场施放其中的生物牌",
            _ => return None,
        }
        .into(),
    )
}

fn trigger_text(g: &Game, id: ObjectId, a: &Ability) -> Option<&'static str> {
    let o = g.obj(id);
    if let Some(lv) = o
        .card
        .extra
        .class_levels
        .iter()
        .find(|lv| lv.triggers.iter().any(|t| &t.ability == a))
    {
        let header = format!("等级{}", lv.level);
        let mut text = printing(&o.card.name).self_trigger.lines();
        text.find(|line| line.ends_with(&header))?;
        return text.next();
    }
    if o.card.types.has_subtype("Case") {
        if a.nodes.iter().any(
            |n| matches!(&n.effect, Effect::Tail(t) if matches!(t.as_ref(),TailEffect::Solve{..})),
        ) {
            return Some("侦结此案件。");
        }
        let index = o.card.triggers.iter().position(|t| &t.ability == a)?;
        let mut text = printing(&o.card.name).self_trigger.lines();
        return if index == 0 {
            text.next().filter(|line| !line.starts_with("侦办"))
        } else {
            text.find(|line| line.starts_with("侦结"))
        };
    }
    if (o.card.types.has_subtype("Class") || prototype(g, id).is_some())
        && o.card.triggers.len() == 1
        && &o.card.triggers[0].ability == a
    {
        let p = printing(&o.card.name);
        if p.chain.is_some_and(|c| c.target == "trigger202") {
            return p.self_trigger.lines().find(|l| {
                l.starts_with('当')
                    || l.starts_with('每')
                    || l.starts_with('在')
                    || l.contains("～每当")
            });
        }
    }
    None
}

pub(crate) fn stack_text(
    g: &Game,
    item: &mtg_engine::state::StackItem,
    kind: &str,
) -> Option<String> {
    let a = item.ability.as_deref()?;
    match kind {
        "ability" => description(g, item.source, a),
        "trigger" => trigger_text(g, item.source, a).map(str::to_owned),
        _ => None,
    }
}

fn activation(g: &Game, player: PlayerId, id: ObjectId, action: &Action) -> Result<String, String> {
    let Action::Activate { index, choices, .. } = action else {
        return Err("异能来源无效".into());
    };
    let acts = g.activated_of(id);
    let act = acts.get(*index).ok_or("异能序号已失效")?;
    let cost = g
        .activation_cost(player, id, *index, choices)
        .ok_or("异能费用已失效")?;
    let mut prices = vec![];
    if cost.mana_value() > 0 || act.cost.mana.mana_value() > 0 {
        prices.push(mana(&cost))
    }
    if act.cost.tap {
        prices.push("{T}".into())
    }
    if act.cost.parts.contains(&CostPart::SacSelf) {
        prices.push(
            if g.obj(id).card.types.has_subtype("Case") {
                "牺牲此案件"
            } else {
                "牺牲此生物"
            }
            .into(),
        );
    }
    let text = description(g, id, &act.ability).unwrap_or_else(|| "起动异能".into());
    Ok(if prices.is_empty() {
        text
    } else {
        format!("{}：{text}", prices.join("，"))
    })
}

pub(super) fn fill(
    g: &Game,
    player: PlayerId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    if let Some(id) = sel.hand_menu.filter(|&id| hand(g, id)) {
        m.kind = "dialog";
        m.message = "选择施放方式".into();
        let actions = g.legal_actions_of_card(player, id);
        for alt in [None, Some(AltCast::Prototype)] {
            let Some(a) = actions
                .iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt==alt))
            else {
                continue;
            };
            let Action::Cast { choices, .. } = a else {
                unreachable!()
            };
            let (label, pt) = if alt.is_some() {
                ("试作", prototype(g, id))
            } else {
                ("正常施放", g.obj(id).card.pt)
            };
            let (p, t) = pt.ok_or("缺少试作身材")?;
            let cost = mana(&g.spell_cost(player, id, choices));
            m.push(
                format!("choice:{}", m.choices.len()),
                format!("{label} {cost} · {p}/{t}"),
                Answer::Submit(a.clone()),
            );
        }
        m.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(true);
    }
    let Some(id) = sel
        .permanent
        .or_else(|| {
            sel.aiming
                .filter(|_| sel.loyalty_index.is_some())
                .map(|x| x.0)
        })
        .filter(|&id| permanent(g, id))
    else {
        return Ok(false);
    };
    let actions = g.legal_actions_of_card(player, id);
    if let Some(index) = sel.loyalty_index {
        m.kind = "InputSelectTargets";
        for a in actions {
            let Action::Activate {
                index: i,
                ref choices,
                ..
            } = a
            else {
                continue;
            };
            if i != index {
                continue;
            }
            let Some(&t) = choices.targets.iter().flatten().next() else {
                continue;
            };
            if m.message.is_empty() {
                m.message = activation(g, player, id, &a)?
            }
            let (key, label) = target_option(g, player, t)?;
            if !m.choices.iter().any(|c| c.key == key) {
                m.push(key, label, Answer::Submit(a))
            }
        }
    } else {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        let mut seen = vec![];
        for a in actions {
            let Action::Activate {
                index, ref choices, ..
            } = a
            else {
                continue;
            };
            if seen.contains(&index) {
                continue;
            }
            seen.push(index);
            let label = activation(g, player, id, &a)?;
            let answer = if choices.targets.iter().flatten().next().is_some() {
                Answer::AimLoyalty(id, index)
            } else {
                Answer::Submit(a)
            };
            m.push(format!("choice:{}", m.choices.len()), label, answer);
        }
        for a in g.legal_mana_actions(player, &|source| source == id) {
            let Action::ActivateMana { color, index, .. } = a else {
                continue;
            };
            let text = match g.obj(id).card.name.as_str() {
                "Under-Construction Skyscraper" => {
                    let abilities = g.mana_abilities_of(id);
                    let ability = &abilities[index];
                    let symbol = color.map_or_else(|| "C".to_owned(), |c| format!("{c:?}"));
                    let extra = if ability.ext.then.is_some() {
                        "占卜1。"
                    } else if matches!(ability.produce, ManaProduce::OneOfOrColorless(_)) {
                        "（等级1-7）"
                    } else { "" };
                    format!("{{T}}：加{{{symbol}}}。{extra}")
                }
                "Joraga Treespeaker" => "{T}：加{G}{G}".into(),
                "Cradle Clearcutter" => "{T}：加等同于此生物力量数量的{G}".into(),
                _ => color.map_or_else(
                    || "起动法术力异能".to_owned(),
                    |c| format!("产生法术力 {{{c:?}}}"),
                ),
            };
            m.push(
                format!("choice:{}", m.choices.len()),
                text,
                Answer::Submit(a),
            );
        }
    }
    if m.choices.is_empty() {
        return Err("异能已不可用".into());
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(true)
}
