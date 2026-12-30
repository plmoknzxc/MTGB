//! Trusted physical printings and per-game choices for the supplemental table rules.
use super::*;
use mtg_engine::{
    card::{Border, Supertype},
    CardDb, CardDef,
};
use mtgb_sa::variants::{Kind, MATERIALS};
use std::{collections::HashSet, sync::Arc};

// Unity groups identical printings as DeckEntry. The wire fixtures can also
// supply one key per physical copy. Serde rejects a second alias for the field.
pub(super) fn aux_deck<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entries {
        Keys(Vec<String>),
        Grouped(Vec<Entry>),
    }
    match Entries::deserialize(d)? {
        Entries::Keys(keys) => Ok(keys),
        Entries::Grouped(entries) => {
            let mut keys = Vec::new();
            for entry in entries {
                if entry.count == 0 || entry.count > 500 - keys.len() {
                    return Err(serde::de::Error::custom("辅助牌库张数不符"));
                }
                let key = format!(
                    "{}/{}",
                    entry.set_code.trim(),
                    entry.collector_number.trim()
                );
                keys.resize(keys.len() + entry.count, key);
            }
            Ok(keys)
        }
    }
}

pub(crate) fn physical(db: &mut CardDb, key: &str, name: &str) -> Result<Arc<CardDef>, String> {
    // Same name, different rules. Never overwrite the shared name lookup for other copies.
    let mut def = if let Some(script) = table_script(key) {
        let mut physical = CardDef::parse(script).map_err(|e| e.0)?;
        for token in physical.token_scripts() {
            physical.tokens.insert(token.clone(), db.token(&token)?);
        }
        Arc::new(physical)
    } else {
        db.get(name)?
    };
    let set = key.split_once('/').ok_or("缺少印刷系列")?.0;
    if !def.types.has_supertype(Supertype::Basic) {
        let border = match set {
            "UGL" | "UNH" | "UST" | "UND" => Border::Silver,
            "2ED" | "3ED" | "4ED" | "5ED" | "6ED" | "7ED" | "8ED" | "9ED" | "CHR" => Border::White,
            _ => return Ok(def),
        };
        let physical = Arc::make_mut(&mut def);
        physical.border = border;
        for face in &mut physical.faces {
            Arc::make_mut(face).border = border;
        }
    }
    Ok(def)
}

#[derive(Default)]
pub(crate) struct Setup {
    ante: bool,
    booster: bool,
}
impl Setup {
    pub(crate) fn enable_ante(&mut self) { self.ante = true; }
    pub(crate) fn observe(&mut self, name: &str, zone: Zone) {
        self.ante |=
            zone == Zone::Library && printing(name).script.contains("\nSVar:VirtualAnte:1\n");
        self.booster |= matches!(
            name,
            "Booster Tutor" | "Ersta, Friend to All" | "Discord, Lord of Disharmony"
        );
    }

    pub(crate) fn install(
        self,
        g: &mut Game,
        db: &mut CardDb,
        ids: &mut Printings,
        decks: &[Deck],
        limited: bool,
    ) -> Result<(), String> {
        if self.ante {
            if g.players.iter().any(|p| p.library.len() < 8) {
                return Err("虚拟赌注需要每席至少八张主牌".into());
            }
            g.enable_virtual_ante();
        }
        if self.booster {
            for n in 1..=TENTH_EDITION.len() {
                let requested = format!("10E/{n}");
                let (&key, &name) = INDEX
                    .get_key_value(requested.as_str())
                    .ok_or_else(|| format!("虚拟补充包缺少印刷 {requested}"))?;
                // A pack and the deck can contain different printings of the same name.
                ids.auxiliary
                    .push((Arc::new((*db.get(name)?).clone()), key));
            }
            next_pack(g, ids);
        }
        for (seat, deck) in decks.iter().enumerate() {
            let player = PlayerId(seat as u8);
            for (kind, keys, minimum) in [
                (
                    Kind::Attraction,
                    &deck.attractions,
                    if limited { 3 } else { 10 },
                ),
                (
                    Kind::Contraption,
                    &deck.contraptions,
                    if limited { 1 } else { 15 },
                ),
            ] {
                if keys.is_empty() {
                    continue;
                }
                if keys.len() < minimum || keys.len() > 500 {
                    return Err("辅助牌库张数不符".into());
                }
                let mut names = HashSet::new();
                let mut defs = Vec::new();
                for key in keys {
                    let mut def = MATERIALS.resolve(db, key, kind)?;
                    if !limited && !names.insert(def.name.clone()) {
                        return Err("构筑辅助牌库不能包含同名牌".into());
                    }
                    let &(printed, _) = variant_printings()
                        .iter()
                        .find(|(k, _)| *k == key.as_str())
                        .ok_or("没有该辅助印刷")?;
                    if kind == Kind::Contraption {
                        Arc::make_mut(&mut def).border = Border::Silver;
                    }
                    ids.auxiliary.push((def.clone(), printed));
                    defs.push(def);
                }
                if kind == Kind::Attraction {
                    g.set_attraction_deck(player, defs);
                } else {
                    g.set_contraption_deck(player, defs);
                }
            }
        }
        Ok(())
    }
}

// Regular nonfoil Tenth Edition boosters, 11 common / 3 uncommon / 1 rare.
// Assets/StreamingAssets/CardSearch.jsonl, 10E/1..363 in collector number order.
// The twenty additional basic land printings are outside these three sheets.
const TENTH_EDITION: &str = concat!(
    "uucrcucucrcrucrcrucucccurcrurrcrr",
    "crrucruccuuuuucrcuurccruccrrcuurr",
    "uccccrrcccccururruuccrcrrcrcuuruu",
    "cccrcrcccucuruuuurrrrccuucurcruuc",
    "uuucrcuccccrrcurucrucrrcurcrruuru",
    "rccruccurcrcrucucurcccururccuucrc",
    "uccurrucruccuccrcrcruucuucrcrrurr",
    "crrcrucrcuuucccurrcrruccccuucrruu",
    "rcccurrucccururrcccucurcuurrccrrc",
    "ccuuuucrrrucuuururrrururuurruruur",
    "ururuuurrruruuuurrrruuurrururcurr",
);

pub(crate) fn next_pack(g: &mut Game, ids: &Printings) {
    // The engine shuffles the finished pack at resolution. Forking for collation
    // keeps initial hands independent of any Booster Tutor in a sideboard.
    let mut rng = g.rng.fork(0x313045);
    let mut pack = Vec::with_capacity(15);
    for (rarity, n) in [(b'c', 11), (b'u', 3), (b'r', 1)] {
        let mut sheet: Vec<_> = TENTH_EDITION
            .bytes()
            .zip(ids.auxiliary.iter())
            .filter_map(|(r, (def, _))| (r == rarity).then_some(def))
            .collect();
        rng.shuffle(&mut sheet);
        pack.extend(sheet.into_iter().take(n).cloned());
    }
    g.set_virtual_booster_pool(pack);
}

pub(crate) fn public_cards(g: &Game) -> Vec<Vec<(ObjectId, &'static str)>> {
    // Command also contains invisible effects and permissions. Only these three
    // explicit collections were revealed by the table rules.
    let mut out = vec![Vec::new(); g.players.len()];
    for &id in g.virtual_ante() {
        let card = g.obj(id);
        if card.zone == Zone::Command {
            out[card.owner.0 as usize].push((id, "ante"));
        }
    }
    for (i, seat) in out.iter_mut().enumerate() {
        seat.extend(
            g.table_spell_offers(PlayerId(i as u8))
                .into_iter()
                .map(|id| (id, "spellOffer")),
        );
    }
    if let Decision::PickCards {
        player,
        source: Some(id),
        purpose: Purpose::ChooseCard,
        options,
        ..
    } = g.pending()
    {
        if g.obj(id).card.name == "Booster Tutor" {
            out[player.0 as usize].extend(
                options
                    .into_iter()
                    .filter(|&c| g.obj(c).zone == Zone::Command && g.obj(c).owner == player)
                    .map(|c| (c, "booster")),
            );
        }
    }
    out
}

pub(crate) fn library_action(g: &Game, player: PlayerId, id: ObjectId) -> bool {
    let obj = g.obj(id);
    obj.owner == player && obj.zone == Zone::Library && obj.card.name == "1996 World Champion"
}

pub(crate) fn auxiliary(g: &Game, id: ObjectId) -> bool {
    let types = &g.obj(id).def.types;
    modes_live::source(g, id) || types.has_subtype("Attraction") || types.has_subtype("Contraption")
}

pub(crate) fn source(g: &Game, id: ObjectId) -> bool {
    auxiliary(g, id) || is_table_card(&g.obj(id).card.name)
}

pub(super) fn score(g: &Game, who: PlayerId, action: &Action) -> Option<i32> {
    let Action::Cast { card, choices } = action else {
        return None;
    };
    let target = choices.targets.iter().flatten().next();
    let friendly = match target {
        Some(Target::Object(id)) => g.same_team(g.obj(*id).controller,who),
        Some(Target::Player(p)) => g.same_team(*p,who),
        _ => false,
    };
    Some(match g.obj(*card).card.name.as_str() {
        "Skyshroud Ambush" => pair_score(g, action, "Fight"),
        "Graveyard Dig" => 4 * choices.targets.iter().flatten().count() as i32,
        "Command Performance" => {
            if choices.modes.as_slice() == [0, 2] {
                6
            } else {
                3
            }
        }
        "Spell Suck" => match target {
            Some(Target::Object(id))
                if g.stack_index_of(*id).is_some_and(|i| {
                    g.stack[i].controller != who && !g.spell_uncounterable(*id)
                }) =>
            {
                8
            }
            _ => 0,
        },
        "Sarah's Wings" | "You're in Command" | "Cardboard Carapace" => {
            if friendly {
                4
            } else {
                0
            }
        }
        "Ensoul Ring" => {
            if friendly {
                2
            } else {
                6
            }
        }
        "Once More with Feeling" => {
            let p = g.player(who);
            if p.library.len() + p.hand.len().saturating_sub(1) < 7 {
                0
            } else if p.life <= 5 || p.hand.len() <= 2 {
                6
            } else {
                0
            }
        }
        "Darkpact" | "Ass Whuppin'" | "Command the Chaff" => {
            if friendly {
                0
            } else {
                6
            }
        }
        _ => return None,
    })
}

pub(super) fn answer(g: &Game, player: PlayerId, action: &Action) -> Option<Answer> {
    let id = match action {
        Action::Cast { card, .. } => *card,
        Action::Activate { source, .. } | Action::ActivateMana { source, .. } => *source,
        _ => return None,
    };
    let obj = g.obj(id);
    if library_action(g, player, id) {
        return Some(Answer::HandMenu(Some(id)));
    }
    if obj.zone == Zone::Hand
        && matches!(
            obj.card.name.as_str(),
            "Command Performance"
                | "Graveyard Dig"
                | "Bringer of Green Zenith's Twilight"
                | "Sojourner's Enforcermite"
        )
    {
        return Some(Answer::HandMenu(Some(id)));
    }
    if obj.zone == Zone::Command
        && g.table_spell_offers(player).contains(&id)
        && !variable_cost(g, id)
    {
        // Keep SA's permit and alternative cost when the ticket is selected.
        return Some(cast_answer(g, action.clone(), false));
    }
    if obj.zone == Zone::Hand
        && is_table_card(&obj.card.name)
        && matches!(action, Action::Cast { .. })
        && (variable_cost(g, id) || obj.card.name == "Midlife Upgrade")
    {
        return Some(Answer::ChooseAmount(action.clone()));
    }
    if (obj.zone == Zone::Battlefield || modes_live::active(g,id))
        && source(g, id)
        && !obj.form.face_down
        && matches!(
            action,
            Action::Activate { .. } | Action::ActivateMana { .. }
        )
    {
        return Some(Answer::PermanentMenu(Some(id)));
    }
    None
}

fn hand(g: &Game, player: PlayerId, id: ObjectId, m: &mut Menu) -> Result<(), String> {
    let name = g.obj(id).card.name.as_str();
    m.kind = "dialog";
    m.message = if name == "Command Performance" {
        "选择两项"
    } else {
        "getAbilityToPlay"
    }
    .into();
    let mut seen = HashSet::new();
    for a in g.legal_actions_of_card(player, id) {
        let (label, next) = match &a {
            Action::Activate { .. } if library_action(g, player, id) => (
                "弃掉手牌，搜寻冠军并置于牌库顶".to_string(),
                Answer::Submit(a),
            ),
            Action::Activate { .. } if name == "Sojourner's Enforcermite" => {
                ("从手牌启动异能".to_string(), Answer::Submit(a))
            }
            Action::Cast { choices, .. } if name == "Command Performance" => {
                let modes = ["打开游乐设施", "掷骰拜访", "获得两张门票", "贴贴纸"];
                let label = choices
                    .modes
                    .iter()
                    .map(|&i| modes.get(i).copied().ok_or("无效的表演模式"))
                    .collect::<Result<Vec<_>, _>>()?
                    .join("、");
                (label, Answer::Submit(a))
            }
            Action::Cast { choices, .. } if name == "Graveyard Dig" => {
                let split = choices.alt == Some(mtg_engine::decision::AltCast::Cleave);
                (
                    if split {
                        "{2}{B/G}{B/G} · 选择任意颜色的生物牌"
                    } else {
                        "{1}{B/G} · 选择黑色或绿色生物牌"
                    }
                    .to_string(),
                    Answer::AimAmount(a),
                )
            }
            Action::Cast { choices, .. } if name == "Bringer of Green Zenith's Twilight" => {
                if choices.alt.is_some() {
                    ("支付{W}{U}{B}{R}{G}，X为5".into(), Answer::Submit(a))
                } else {
                    ("支付{X}{G}{G}".into(), Answer::ChooseAmount(a))
                }
            }
            Action::Cast { .. } => ("施放".to_string(), cast_answer(g, a, false)),
            _ => continue,
        };
        if seen.insert(label.clone()) {
            m.push(format!("choice:{}", m.choices.len()), label, next);
        }
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

fn ability_label(g: &Game, id: ObjectId, index: usize) -> String {
    let p = printing(&g.obj(id).card.name);
    let line = p
        .script
        .lines()
        .filter(|s| s.starts_with("A:AB$ ") && !s.starts_with("A:AB$ Mana "))
        .nth(index);
    let cost = line
        .and_then(|s| s.split("Cost$ ").nth(1))
        .and_then(|s| s.split(" | ").next())
        .unwrap_or("");
    let price = if let Some(n) = cost
        .strip_prefix("AddCounter<")
        .and_then(|s| s.strip_suffix("/LOYALTY>"))
    {
        format!("+{n}")
    } else if let Some(n) = cost
        .strip_prefix("SubCounter<")
        .and_then(|s| s.strip_suffix("/LOYALTY>"))
    {
        format!("−{n}")
    } else if cost.split_whitespace().all(|s| s.len() == 1) {
        cost_symbols(cost)
    } else {
        String::new()
    };
    let text = p
        .self_trigger
        .lines()
        .filter(|s| s.contains('：') || s.contains(':'))
        .nth(index)
        .unwrap_or(p.zh);
    format!("{price} · {text}（异能 {}）", index + 1)
}

fn ability(
    g: &Game,
    player: PlayerId,
    id: ObjectId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<(), String> {
    let mut actions = g.legal_actions_of_card(player, id);
    if modes_live::active(g,id) {actions.retain(|a|!modes_live::roll(g,a));}
    if let Some(aim) = sel.loyalty_index {
        m.kind = "InputSelectTargets";
        m.message = ability_label(g, id, aim);
        for a in actions {
            let Action::Activate { index, choices, .. } = &a else {
                continue;
            };
            if *index != aim {
                continue;
            }
            let targets = choices
                .targets
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            if !targets.starts_with(&sel.new_targets) {
                continue;
            }
            let (key, label, next) = if let Some(&t) = targets.get(sel.new_targets.len()) {
                let (key, label) = target_option(g, player, t)?;
                let next = if targets.len() > sel.new_targets.len() + 1 {
                    Answer::PickNewTarget(t)
                } else {
                    paid(g, player, a)
                };
                (key, label, next)
            } else {
                ("ok".into(), "确认目标".into(), paid(g, player, a))
            };
            if !m.choices.iter().any(|c| c.key == key) {
                m.push(key, label, next);
            }
        }
    } else {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        for a in &actions {
            if let Action::Activate { index, choices, .. } = a {
                let aimed = actions.iter().any(|other| {
                    matches!(other, Action::Activate { index:i,choices,.. }
                    if i==index && choices.targets.iter().flatten().next().is_some())
                });
                let key = format!("choice:{index}");
                if m.choices.iter().any(|c| c.key == key) {
                    continue;
                }
                let variable=modes_live::active(g,id) && g.activated_of(id).get(*index).is_some_and(|a|a.cost.mana.x>0);
                let next = if variable {
                    Answer::ChooseAmount(a.clone())
                } else if aimed {
                    Answer::AimLoyalty(id, *index)
                } else {
                    paid(g, player, a.clone())
                };
                let mut label = ability_label(g, id, *index);
                if !variable && choices.x > 0 {
                    label.push_str(&format!(" · X = {}", choices.x));
                }
                m.push(key, label, next);
            }
        }
        for a in g.legal_mana_actions(player, &|src| src == id) {
            if let Action::ActivateMana { source, color, .. } = &a {
                if *source == id {
                    let text = color.map_or_else(
                        || "产生法术力".to_string(),
                        |c| format!("产生法术力 · {{{c:?}}}"),
                    );
                    let mut i = m.choices.len();
                    while m.choices.iter().any(|c| c.key == format!("choice:{i}")) {
                        i += 1;
                    }
                    m.push(format!("choice:{i}"), text, Answer::Submit(a));
                }
            }
        }
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(())
}

pub(super) fn paid(g: &Game, player: PlayerId, a: Action) -> Answer {
    if g.cost_pick_pool(player, &a, 0)
        .is_some_and(|(pool, n)| n > 0 && pool.len() > n)
    {
        Answer::Pay(a)
    } else {
        Answer::Submit(a)
    }
}

pub(super) fn priority(
    g: &Game,
    player: PlayerId,
    sel: &Selection,
    m: &mut Menu,
) -> Result<bool, String> {
    if let Some(id) = sel.hand_menu {
        if library_action(g, player, id)
            || matches!(
                g.obj(id).card.name.as_str(),
                "Command Performance"
                    | "Graveyard Dig"
                    | "Bringer of Green Zenith's Twilight"
                    | "Sojourner's Enforcermite"
            )
        {
            hand(g, player, id, m)?;
            return Ok(true);
        }
    }
    if let Some(id) = sel.permanent.or_else(|| {
        sel.aiming
            .filter(|_| sel.loyalty_index.is_some())
            .map(|a| a.0)
    }) {
        if source(g, id) {
            ability(g, player, id, sel, m)?;
            return Ok(true);
        }
    }
    if let Some(Action::Cast { card, choices }) = &sel.variable {
        if g.obj(*card).card.name == "Graveyard Dig" {
            m.kind = "InputSelectCardsFromList";
            m.message = "选择至多两张符合条件的生物牌移回手上。".into();
            m.tap_limit = Some(2);
            let cast = |cards: &[ObjectId]| {
                let mut c = choices.clone();
                c.targets = vec![cards.iter().copied().map(Target::Object).collect()];
                Action::Cast {
                    card: *card,
                    choices: c,
                }
            };
            let legal: Vec<_> = g
                .player(player)
                .graveyard
                .iter()
                .copied()
                .filter(|&id| g.check_action(player, &cast(&[id])).is_ok())
                .collect();
            m.card_choices(g, &legal, sel, 2);
            let submit = cast(&sel.cards);
            if g.check_action(player, &submit).is_ok() {
                m.push("ok", "确认目标", Answer::Submit(submit));
            }
            m.push("cancel", "取消", Answer::HandMenu(None));
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn prompt(g: &Game, id: ObjectId) -> String {
    let title = object_name(g, id);
    let name = g.obj(id).card.name.as_str();
    let text = match g.pending() {
        Decision::PickCards {
            purpose: Purpose::ChooseCard,
            ..
        } if name == "Booster Tutor" => "从展示的虚拟补充包中选一张牌加入手牌。",
        Decision::PickCards {
            purpose: Purpose::ChooseCard,
            ..
        } if name == "Falling Star" => "选择瞄准位置。落点可能偏向相邻生物，也可能落空。",
        Decision::PickCards {
            purpose: Purpose::CastCard,
            ..
        } if name == "Command the Chaff" => "可从目标对手的备牌中选一张牌免费施放。",
        Decision::PickCards {
            purpose: Purpose::Search,
            ..
        } if name == "1996 World Champion" => "搜寻冠军，展示后洗牌并置于牌库顶。",
        Decision::PickOptions {
            purpose: Purpose::ChooseSprocket,
            ..
        } => "选择机巧的曲柄槽。",
        Decision::PickOptions {
            purpose: Purpose::ChoosePlayer,
            ..
        } => "选择一位牌手。",
        Decision::PickOptions {
            purpose: Purpose::ChooseEffect,
            ..
        } if name == "Face to Face" => "秘密选择石头、布或剪刀。三局两胜，平局重来。",
        Decision::PickOptions {
            purpose: Purpose::ChooseEffect,
            ..
        } if name == "Buzzing Whack-a-Doodle" => "秘密选择一个模式。双方选择不同则获得嗡鸣异能。",
        Decision::PickOptions {
            purpose: Purpose::Optional,
            ..
        } => match name {
            "Rebirth" => "是否将牌库顶牌作为本局赌注，将生命总值改为20？",
            "Amulet of Quoz" | "Timmerian Fiends" => "是否追加牌库顶牌作为本局赌注？",
            "Bronze Tablet" | "Tempest Efreet" => "是否支付10点生命以阻止本局所有权交换？",
            _ => "是否执行此效果？",
        },
        Decision::PickNumber { .. } if name == "Shoe Tree" => "选择鞋子指示物数量。",
        _ => printing(name).self_trigger,
    };
    if text.is_empty() {
        title.into()
    } else {
        format!("{title} · {text}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn auxiliary_decks_preserve_unity_copy_order_and_reject_double_registration() {
        let deck: Deck = from_value(json!({
            "cards":[],
            "attractions":[
                {"setCode":"UNF","collectorNumber":"200a","count":2},
                {"setCode":"UNF","collectorNumber":"201a","count":1}
            ],
            "contraptionDeck":["UST/167","UST/168"]
        }))
        .unwrap();
        assert_eq!(deck.attractions, ["UNF/200a", "UNF/200a", "UNF/201a"]);
        assert_eq!(deck.contraptions, ["UST/167", "UST/168"]);
        assert!(
            from_value::<Deck>(json!({"cards":[],"attractions":[],"attractionDeck":[]})).is_err()
        );
        assert!(
            from_value::<Deck>(json!({"cards":[],"contraptions":[],"contraptionDeck":[]})).is_err()
        );
        for count in [0, 501] {
            assert!(from_value::<Deck>(json!({"cards":[],"contraptions":[
                {"setCode":"UST","collectorNumber":"167","count":count}
            ]}))
            .is_err());
        }
    }

    #[test]
    fn tenth_edition_booster_sheets_cover_nonbasic_printings() {
        assert_eq!(TENTH_EDITION.len(), 363);
        for rarity in [b'c', b'u', b'r'] {
            assert_eq!(TENTH_EDITION.bytes().filter(|&r| r == rarity).count(), 121);
        }
    }
}
