//! Tarkir Dragonstorm. Each board belongs to one player and does not
//! contribute to the shared threshold after its controller leaves.
use super::*;
use crate::card::{Activated, CardType, Cost, CounterKind, Keyword, Mod};
use crate::decision::{Action, AltCast, Decision, Opt, Purpose};
use crate::duration::Until;
use crate::keywords::CastWindow;
use crate::mana::{Color, ManaVia};
use crate::pipeline::MoveOpts;

const NAMES: [&str; 5] = [
    "龙暴 · 铁木尔",
    "龙暴 · 玛尔都",
    "龙暴 · 苏勒台",
    "龙暴 · 洁斯凯",
    "龙暴 · 阿布赞",
];
const COLORS: [[Color; 3]; 5] = [
    [Color::G, Color::U, Color::R],
    [Color::R, Color::W, Color::B],
    [Color::B, Color::G, Color::U],
    [Color::U, Color::R, Color::W],
    [Color::W, Color::B, Color::G],
];
const SECOND: [&str; 5] = [
    "目标生物力量与防御力加倍并获得践踏直到回合结束。",
    "你操控的生物得+1/+1并获得敏捷直到回合结束。",
    "磨三张牌。你可以从中将一张永久物牌置于手上。",
    "本回合你从手上施放的下一个法术力值不大于四的瞬间或法术获得弹回。",
    "将三个+1/+1指示物分配给你操控的一至三个目标生物。",
];
const LAST:[&str;5]=["派出一条4/4红色飞行龙。你可以从自己坟墓场施放一个瞬间或法术，并可横置一个己方生物，以其力量减少通用费用。该咒语若将进入坟墓场，改为放逐。","派出一条4/4红色飞行龙，直到你的下一个结束步骤它具有动员3与敏捷。","你可以放逐自己坟墓场中至多一张目标生物牌。若如此作，派出其衍生复制品，它额外是4/4具有飞行的红色龙。否则派出一条4/4红色飞行龙。","派出一条4/4红色飞行龙，然后倾探3。","派出一条4/4红色飞行龙。它坚忍3。"];
const DRAGON: &str = "r_4_4_dragon_flying";
const WARRIOR: &str = "r_1_1_warrior";
const SPIRIT: &str = "w_x_x_spirit";
const MIDDLE: &str = "Party.ClanAction";
const TOP: &str = "Party.ClanDragon";
const MANA: &str = "Party.ClanMana";

#[derive(Clone, Debug, Default)]
struct Board {
    side: Option<usize>,
    points: u32,
    spent: Option<u32>,
    rebound: Option<u32>,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Clans {
    boards: Vec<Board>,
    definitions: Vec<Arc<CardDef>>,
    rebounding: Vec<ObjectId>,
    temur: Option<(ObjectId, Option<ObjectId>)>,
    prompt: &'static str,
}

impl Game {
    pub fn install_clans(&mut self, tokens: &[(&str, &str)]) -> Result<(), Unsupported> {
        let mut guide =
            CardDef::parse("Name:鞑契龙暴\nManaCost:no cost\nTypes:Enchantment\nOracle:鞑契龙暴")?;
        guide.types = Default::default();
        for key in [DRAGON, SPIRIT, WARRIOR] {
            let s = tokens
                .iter()
                .find(|t| t.0 == key)
                .ok_or_else(|| Unsupported(key.into()))?
                .1;
            guide
                .tokens
                .insert(key.into(), Arc::new(CardDef::parse(s)?));
        }
        let mut dragon = (*guide.tokens[DRAGON]).clone();
        dragon
            .tokens
            .insert(WARRIOR.into(), guide.tokens[WARRIOR].clone());
        guide.tokens.insert(DRAGON.into(), Arc::new(dragon));
        for side in 0..5 {
            let mut def = guide.clone();
            for (i, op) in [MANA, MANA, MANA, MIDDLE, TOP].into_iter().enumerate() {
                let mut ability = Ability {
                    nodes: vec![Node {
                        effect: operation(op),
                        condition: None,
                        optional: false,
                    }],
                    ..Default::default()
                };
                let template=match (side,i) {
                    (0,3)=>Some("DB$ Untap | ValidTgts$ Creature"),
                    (4,3)=>Some("DB$ Untap | ValidTgts$ Creature.YouCtrl | TargetMin$ 1 | TargetMax$ 3"),
                    (2,4)=>Some("DB$ ChangeZone | Origin$ Graveyard | Destination$ Exile | ValidTgts$ Creature.YouOwn | TgtZone$ Graveyard | TargetMin$ 0 | TargetMax$ 1"),
                    _=>None
                };
                if let Some(script) = template {
                    ability.slots =
                        crate::card::ability::compile(script, &Default::default())?.slots;
                }
                def.activated.push(Activated {
                    cost: Cost::parse("0")?,
                    ability,
                    sorcery_speed: true,
                    zone: Zone::Command,
                    once_per_turn: false,
                });
            }
            self.seat.party.clans.definitions.push(Arc::new(def));
        }
        let guide = Arc::new(guide);
        for i in 0..self.players.len() {
            let src = self.put_in_command(PlayerId(i as u8), guide.clone());
            self.seat.party.guides.push(src);
            self.seat.party.clans.boards.push(Default::default());
        }
        Ok(())
    }

    pub fn clans_enabled(&self) -> bool {
        !self.seat.party.clans.boards.is_empty()
    }
    pub fn clan_board(&self, id: ObjectId) -> bool {
        self.clans_enabled() && self.seat.party.guides.contains(&id)
    }
    fn board_for(&self, p: PlayerId) -> &Board {
        &self.seat.party.clans.boards[p.0 as usize]
    }
    pub fn clan_side(&self, p: PlayerId) -> Option<usize> {
        self.board_for(p).side
    }
    pub fn clan_name(&self, p: PlayerId) -> &'static str {
        self.clan_side(p).map_or("鞑契龙暴", |i| NAMES[i])
    }
    pub fn clan_prompt(&self) -> &'static str {
        self.seat.party.clans.prompt
    }
    pub fn clan_choice(&self, i: usize) -> String {
        format!("{} · {} {}", NAMES[i], SECOND[i], LAST[i])
    }
    pub fn clan_rule(&self, p: PlayerId) -> String {
        self.clan_side(p).map_or_else(||"选择氏族".into(),|i|format!("施放主将、龙咒语或从手上施放法术力值至少为四的非生物咒语时，或你的一个或多个生物对一位对手造成战斗伤害时，积累一个阵营指示物。每个自己的回合限一次，于法术时机移去指示物。\n1：加一点氏族色组的法术力。\n3：{}\n6：{}\n结束步骤开始时，若共有至少十五个指示物，每位有指示物的玩家免费发动最后一项异能，然后清空龙暴。",SECOND[i],LAST[i]))
    }
    fn storm_total(&self) -> u32 {
        self.players
            .iter()
            .filter(|p| !p.lost)
            .map(|p| self.board_for(p.id).points)
            .sum()
    }
    pub fn clan_status(&self, p: PlayerId) -> String {
        format!(
            "阵营指示物 {} · 龙暴 {}/15",
            self.board_for(p).points,
            self.storm_total()
        )
    }
    pub fn clan_label(&self, p: PlayerId, index: usize) -> String {
        let i = self.clan_side(p).unwrap();
        match index {
            3 => format!("移去3个 · {}", SECOND[i]),
            4 => format!("移去6个 · {}", LAST[i]),
            _ => format!("移去1个 · 加{{{:?}}}", COLORS[i][index]),
        }
    }
    pub(super) fn clan_text(&self, p: PlayerId, op: &str) -> Option<&'static str> {
        let i = self.clan_side(p)?;
        match op {
            MIDDLE => Some(SECOND[i]),
            TOP => Some(LAST[i]),
            _ => None,
        }
    }
    pub(crate) fn choose_clans(&mut self) {
        for i in 0..self.players.len() {
            let src = self.seat.party.guides[i];
            let Some(Action::PickOptions { picks }) = self.mid_ask(Decision::PickOptions {
                player: PlayerId(i as u8),
                source: Some(src),
                options: (0..5).map(Opt::Mode).collect(),
                min: 1,
                max: 1,
                purpose: Purpose::ChooseEffect,
            }) else {
                return;
            };
            self.seat.party.clans.boards[i].side = Some(picks[0]);
            let def = self.seat.party.clans.definitions[picks[0]].clone();
            self.obj_mut(src).card = def.clone();
            self.obj_mut(src).def = def;
        }
        self.refresh();
    }
    pub(crate) fn clan_allowed(&self, p: PlayerId, index: usize) -> bool {
        let b = self.board_for(p);
        self.active == p
            && b.side.is_some()
            && b.spent != Some(self.turn)
            && b.points >= [1, 1, 1, 3, 6][index]
    }
    pub(crate) fn clan_spend(&mut self, p: PlayerId, src: ObjectId, index: usize) {
        let b = &mut self.seat.party.clans.boards[p.0 as usize];
        b.points -= [1, 1, 1, 3, 6][index];
        b.spent = Some(self.turn);
        let side = b.side.unwrap();
        if index < 3 {
            self.add_mana(
                p,
                COLORS[side][index].index(),
                1,
                Some(src),
                ManaVia::Ability(index),
            );
            self.emit(Event::AbilityActivated {
                player: p,
                source: src,
            });
        } else if index == 3 && side == 4 {
            let item = self.stack.last_mut().unwrap();
            item.ctx.amount = item.targets[0].len() as i32;
            if let Target::Object(id) = item.targets[0][0] {
                item.ctx.card = Some(id);
            }
        }
    }
    pub(super) fn observe_clans(&mut self, e: &Event) {
        match e {
            Event::SpellCast {
                player: p,
                card: id,
                ..
            } => {
                let c = self.chars(*id);
                let from_hand = self.obj(*id).ext.cast_from == Some(Zone::Hand);
                let reward = self.is_commander(*id)
                    || crate::filter::valid::has_subtype(&c, "Dragon")
                    || (from_hand && !c.is(CardType::Creature) && self.mana_value_of(*id) >= 4);
                let rebound = from_hand
                    && (c.is(CardType::Instant) || c.is(CardType::Sorcery))
                    && self.mana_value_of(*id) <= 4;
                let b = &mut self.seat.party.clans.boards[p.0 as usize];
                if reward {
                    b.points += 1;
                }
                if rebound && b.rebound == Some(self.turn) {
                    b.rebound = None;
                    self.seat.party.clans.rebounding.push(*id);
                }
            }
            Event::DamageBatch { hits } => {
                let mut seen = Vec::new();
                for &(src, t, n, combat) in hits {
                    let Target::Player(q) = t else { continue };
                    if !combat || n <= 0 || !self.is_creature(src) {
                        continue;
                    }
                    let p = self.obj(src).controller;
                    if p == q || seen.contains(&(p, q)) || self.player(p).lost {
                        continue;
                    }
                    seen.push((p, q));
                    self.seat.party.clans.boards[p.0 as usize].points += 1;
                }
            }
            Event::StepBegan {
                step: Step::End, ..
            } if self.storm_total() >= 15 => {
                for p in self.apnap() {
                    if self.player(p).lost || self.board_for(p).points == 0 {
                        continue;
                    }
                    let source = self.party_guide(p).unwrap();
                    let ability = Arc::new(self.obj(source).def.activated[4].ability.clone());
                    self.pending_triggers.push(PendingTrigger {
                        source,
                        controller: p,
                        ability,
                        optional: false,
                        ctx: Default::default(),
                    });
                    self.seat.party.clans.boards[p.0 as usize].points = 0;
                }
            }
            _ => {}
        }
    }
    pub fn clan_returns(&self, id: ObjectId) -> bool {
        self.clans_enabled()
            && self
                .obj(id)
                .moved_from
                .is_some_and(|old| self.clan_rebound(old))
    }
    pub(crate) fn close_temur(&mut self, id: ObjectId) {
        if self.seat.party.clans.temur.is_some_and(|(c, _)| c == id) {
            self.seat.party.clans.temur = None;
        }
    }
    pub(crate) fn clan_rebound(&self, id: ObjectId) -> bool {
        self.seat.party.clans.rebounding.contains(&id)
    }
    pub fn temur_window(&self, id: ObjectId) -> bool {
        self.seat.party.clans.temur.is_some_and(|(c, _)| c == id)
            && self.cast_window().is_some_and(|w| w.card == id)
    }
    pub(crate) fn temur_tap(&self, id: ObjectId) -> Option<ObjectId> {
        if self.temur_window(id) {
            self.seat.party.clans.temur?.1
        } else {
            None
        }
    }
    fn clan_cards(
        &mut self,
        p: PlayerId,
        src: ObjectId,
        options: Vec<ObjectId>,
        prompt: &'static str,
    ) -> Option<Vec<ObjectId>> {
        if options.is_empty() {
            return Some(vec![]);
        }
        self.seat.party.clans.prompt = prompt;
        let Some(Action::PickCards { cards }) = self.mid_ask(Decision::PickCards {
            player: p,
            source: Some(src),
            purpose: Purpose::ChooseCard,
            options,
            min: 0,
            max: 1,
        }) else {
            return None;
        };
        self.seat.party.clans.prompt = "";
        Some(cards)
    }

    pub(super) fn clan_resolve(&mut self, op: &str, item: &StackItem) {
        let p = item.controller;
        let src = item.source;
        let Some(i) = self.clan_side(p) else { return };
        if op == MIDDLE {
            match i {
                0 => {
                    if let Some(&Target::Object(id)) = item.targets.iter().flatten().next() {
                        let c = self.chars(id);
                        self.add_timed(
                            vec![id],
                            vec![
                                Mod::AddPower(Amount::Fixed(c.power.unwrap_or(0))),
                                Mod::AddToughness(Amount::Fixed(c.toughness.unwrap_or(0))),
                                Mod::AddKeyword(Keyword::Trample),
                            ],
                            vec![Until::EndOfTurn],
                        );
                    }
                }
                1 => {
                    let ids = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&id| self.obj(id).controller == p && self.is_creature(id))
                        .collect();
                    self.add_timed(
                        ids,
                        vec![
                            Mod::AddPower(Amount::Fixed(1)),
                            Mod::AddToughness(Amount::Fixed(1)),
                            Mod::AddKeyword(Keyword::Haste),
                        ],
                        vec![Until::EndOfTurn],
                    );
                }
                2 => {
                    let n = self.trx_mill_amount(p, 3).max(0) as usize;
                    let top: Vec<_> = self
                        .player(p)
                        .library
                        .iter()
                        .rev()
                        .take(n)
                        .copied()
                        .collect();
                    let mut picks = vec![];
                    for id in top {
                        let moved = self.move_object(id, Zone::Graveyard, MoveOpts::default());
                        self.flt_note_milled(moved, false);
                        if let Some(id) = moved {
                            if self.obj(id).zone == Zone::Graveyard
                                && self.obj(id).def.types.is_permanent()
                            {
                                picks.push(id);
                            }
                        }
                    }
                    if let Some(cards) =
                        self.clan_cards(p, src, picks, "可将其中一张永久物牌置于手上")
                    {
                        if let Some(&id) = cards.first() {
                            self.move_object(id, Zone::Hand, MoveOpts::default());
                        }
                    }
                }
                3 => self.seat.party.clans.boards[p.0 as usize].rebound = Some(self.turn),
                _ => {
                    for &target in item.targets.iter().flatten() {
                        if let Target::Object(id) = target {
                            let n = if item.ctx.card == Some(id) {
                                4 - item.ctx.amount
                            } else {
                                1
                            };
                            self.add_counters(id, CounterKind::P1P1, n);
                        }
                    }
                }
            }
            return;
        }
        if op != TOP {
            return;
        }
        let mut dragon = self.obj(src).def.tokens[DRAGON].clone();
        let mut copy = None;
        if i == 2 {
            if let Some(&Target::Object(id)) = item.targets.iter().flatten().next() {
                if let Some(exiled) = self.move_object(id, Zone::Exile, MoveOpts::default()) {
                    if self.obj(exiled).zone == Zone::Exile {
                        let mut def = (*self.obj(exiled).def).clone();
                        def.pt = Some((4, 4));
                        def.colors = vec![Color::R];
                        if !def.types.has_subtype("Dragon") {
                            def.types.subtypes.push("Dragon".into());
                        }
                        if !def.keywords.contains(&Keyword::Flying) {
                            def.keywords.push(Keyword::Flying);
                        }
                        dragon = Arc::new(def);
                        copy = Some(exiled);
                    }
                }
            }
        }
        let mut made = Vec::new();
        for _ in 0..self.token_count(p, &dragon, 1) {
            let token = if copy.is_some() {
                self.create_token_copy(p, dragon.clone(), false, src)
            } else {
                self.create_token(p, dragon.clone(), false)
            };
            let Some(id) = token else { break };
            if let Some(original) = copy {
                self.kw.copied_permanent.insert(id, original);
            }
            made.push(id);
        }
        match i {
            0 => {
                let spells = self
                    .player(p)
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let c = self.chars(id);
                        (c.is(CardType::Instant) || c.is(CardType::Sorcery))
                            && !self.obj(id).def.ext.no_mana_cost
                    })
                    .collect();
                let Some(picked) = self.clan_cards(p, src, spells, "可从坟墓场施放一个瞬间或法术")
                else {
                    return;
                };
                let Some(&card) = picked.first() else { return };
                let options = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| {
                        self.obj(id).controller == p && !self.obj(id).tapped && self.is_creature(id)
                    })
                    .collect();
                let Some(tap) =
                    self.clan_cards(p, src, options, "可横置一个生物，以其力量减少通用费用")
                else {
                    return;
                };
                self.seat.party.clans.temur = Some((card, tap.first().copied()));
                self.open_cast_window(CastWindow {
                    player: p,
                    card,
                    alt: AltCast::Free,
                    decline_to: None,
                    face: None,
                });
            }
            1 => self.add_timed(
                made,
                vec![
                    Mod::AddKeyword(Keyword::MobilizeN(3)),
                    Mod::AddKeyword(Keyword::Haste),
                ],
                vec![Until::NextEndStep {
                    player: Some(p),
                    turn: self.turn,
                    step: self.step,
                }],
            ),
            3 => {
                let _ =
                    self.tail_discover(&Who::Defined(Defined::You), &Amount::Fixed(3), false, item);
            }
            4 => {
                for id in made {
                    if self.is_on_battlefield(id) {
                        let Some(Action::PickOptions { picks }) =
                            self.mid_ask(Decision::PickOptions {
                                player: p,
                                source: Some(src),
                                purpose: Purpose::Endure,
                                options: vec![Opt::Mode(0), Opt::Mode(1)],
                                min: 1,
                                max: 1,
                            })
                        else {
                            return;
                        };
                        if picks[0] == 0 {
                            self.add_counters(id, CounterKind::P1P1, 3);
                            continue;
                        }
                    }
                    self.endure_spirit(src, p, 3);
                }
            }
            _ => {}
        }
    }
}
