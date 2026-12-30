//! A face-down shared deck, scoped to this game. Only the physical
//! equipment carries a reward. Copies never take a slot in the deck.
use super::*;
use crate::card::{CardType, CounterKind, Mod, Supertype};
use crate::decision::{Action, Decision, Purpose};
use crate::duration::Until;
use crate::pipeline::MoveOpts;
use std::collections::{BTreeMap, VecDeque};

const ISSUE: &str = "Party.PizzaIssue";
const DELIVER: &str = "Party.PizzaDeliver";
const NAME: &str = "神秘披萨";
const NINJA: &str = "b_1_1_ninja";
pub(super) const FACE:&str="Name:神秘披萨\nManaCost:no cost\nTypes:Artifact Food Equipment\nK:Equip:1\nA:AB$ GainLife | Cost$ 2 T | LifeAmount$ 3 | SpellDescription$ 你获得3点生命。\nOracle:佩带{1}。当佩带此武具的生物对牌手造成战斗伤害时，你可以送达披萨并结算奖励。{2}，{T}，将此食品置于披萨牌库底：你获得3点生命。若此牌将离开战场，改为将其置于披萨牌库底。";
const PRIZES: [&str; 10] = [
    "每位对手失去3点生命并弃一张牌。你抓一张牌并获得3点生命。",
    "在一个己方目标生物上放一个护盾指示物。只要它有护盾指示物，它额外是龟。",
    "派出三个1/1黑色忍者。",
    "检视牌库顶两张牌，匿伏其中一张，将另一张置于牌库顶或坟墓场。",
    "你和防御牌手各可搜寻一张基本地，将其横置进场并洗牌。",
    "目标生物的拥有者将其洗入牌库，展示至第一张生物牌，将该生物放进战场，其余牌随机置底。",
    "每位对手各至多一个目标生物受煽惑。",
    "你与防御牌手各磨三张牌，然后各可从自己的坟墓场回收一张永久物牌。",
    "你与防御牌手各可弃掉手牌并抓四张。防御牌手若如此作，披萨对其造成4点伤害。",
    "重置所有己方生物。",
];

#[derive(Clone, Debug, Default)]
pub(super) struct Pizza {
    deck: VecDeque<usize>,
    out: BTreeMap<ObjectId, usize>,
    face: Option<Arc<CardDef>>,
    prompt: &'static str,
    last: Option<(PlayerId, usize)>,
}

impl Game {
    pub fn install_pizza(&mut self, ninja: &str) -> Result<(), Unsupported> {
        let mut guide =
            CardDef::parse("Name:披萨派送\nManaCost:no cost\nTypes:Enchantment\nOracle:披萨派送")?;
        guide.types = Default::default();
        let guide = Arc::new(guide);
        let mut face = CardDef::parse(FACE)?;
        face.tokens
            .insert(NINJA.into(), Arc::new(CardDef::parse(ninja)?));
        self.seat.party.pizza.face = Some(Arc::new(face));
        let mut deck: Vec<_> = (0..PRIZES.len()).collect();
        self.rng.shuffle(&mut deck);
        self.seat.party.pizza.deck = deck.into();
        for i in 0..self.players.len() {
            let id = self.create_card(PlayerId(i as u8), guide.clone(), Zone::Command);
            self.seat.party.guides.push(id);
            self.seat.party.points.push(0);
        }
        Ok(())
    }
    pub fn pizza_enabled(&self) -> bool {
        self.seat.party.pizza.face.is_some()
    }
    pub fn pizza_card(&self, id: ObjectId) -> bool {
        self.pizza_enabled() && self.obj(id).card.name == NAME
    }
    pub fn pizza_prompt(&self) -> &'static str {
        self.seat.party.pizza.prompt
    }
    pub fn pizza_status(&self) -> String {
        let pizza = &self.seat.party.pizza;
        let mut s = format!("披萨牌库 {} 张", pizza.deck.len());
        if let Some((p, i)) = pizza.last {
            s += &format!(" · {}号位送达{}", p.0 + 1, i + 1);
        }
        s
    }
    pub fn pizza_rule(&self) -> String {
        let mut s="在你的结束步骤开始时，若你未操控神秘披萨，则领取一张。佩带者对牌手造成战斗伤害时，你可以送达披萨，结算奖励并将它置于披萨牌库底。".to_owned();
        if let Some((_, i)) = self.seat.party.pizza.last {
            s += "\n上次送达的奖励为";
            s += PRIZES[i];
        }
        s
    }
    pub(super) fn pizza_text(&self, item: &StackItem) -> Option<&'static str> {
        let a = item.ability.as_ref()?;
        if let Effect::Seat(e) = &a.nodes.first()?.effect {
            if let SeatEffect::Table { op, .. } = &**e {
                match op.as_str() {
                    ISSUE => return Some("若你未操控神秘披萨，则领取一张。"),
                    DELIVER => return Some("你可以送达神秘披萨并翻开奖励。"),
                    _ => {}
                }
            }
        }
        if self.pizza_card(item.source) {
            return Some(if a.slots.is_empty() {
                "你获得3点生命。"
            } else {
                "将神秘披萨佩带在目标生物上。"
            });
        }
        None
    }
    fn needs_pizza(&self, p: PlayerId) -> bool {
        !self.player(p).lost
            && !self.seat.party.pizza.deck.is_empty()
            && !self
                .battlefield
                .iter()
                .any(|&id| self.obj(id).controller == p && self.obj(id).def.name == NAME)
    }
    pub(crate) fn pizza_redirect(&self, id: ObjectId, to: Zone) -> Zone {
        if !matches!(to, Zone::Battlefield | Zone::PhasedOut)
            && self.seat.party.pizza.out.contains_key(&id)
        {
            Zone::Gone
        } else {
            to
        }
    }
    pub(super) fn observe_pizza(&mut self, ev: &Event) {
        match *ev {
            Event::StepBegan {
                step: Step::End,
                active,
                ..
            } if self.needs_pizza(active) => {
                if let Some(src) = self.party_guide(active) {
                    self.party_trigger(src, operation(ISSUE), Default::default())
                }
            }
            Event::ZoneChanged {
                from,
                to_zone: Zone::Gone,
                ..
            } => {
                let pizza = &mut self.seat.party.pizza;
                if let Some(i) = pizza.out.remove(&from) {
                    pizza.deck.push_back(i);
                }
            }
            Event::Damage {
                source,
                target: Target::Player(q),
                combat: true,
                amount,
            } if amount > 0 => {
                let attached: Vec<_> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| {
                        self.obj(id).attached_to == Some(source)
                            && self.seat.party.pizza.out.contains_key(&id)
                    })
                    .collect();
                for src in attached {
                    self.party_trigger(
                        src,
                        operation(DELIVER),
                        TriggerCtx {
                            player: Some(q),
                            ..Default::default()
                        },
                    );
                }
            }
            _ => {}
        }
    }
    pub(super) fn resolve_pizza(&mut self, op: &str, item: &StackItem) {
        let p = item.controller;
        let src = item.source;
        if op == ISSUE && self.needs_pizza(p) {
            let i = self.seat.party.pizza.deck.pop_front().unwrap();
            let id = self.create_card(
                p,
                self.seat.party.pizza.face.clone().unwrap(),
                Zone::Command,
            );
            if let Some(new) = self
                .move_object(id, Zone::Battlefield, MoveOpts::default())
                .filter(|&x| self.is_on_battlefield(x))
            {
                self.seat.party.pizza.out.insert(new, i);
            } else {
                self.seat.party.pizza.deck.push_back(i);
            }
        } else if op == DELIVER && self.is_on_battlefield(src) {
            let Some(i) = self.seat.party.pizza.out.get(&src).copied() else {
                return;
            };
            let Some(q) = item.ctx.player else { return };
            if self.offer_pizza(p, src, "送达神秘披萨并翻开奖励？") != Some(true) {
                return;
            }
            self.seat.party.pizza.last = Some((p, i));
            if self.pizza_reward(i, src, p, q).is_some() && self.is_on_battlefield(src) {
                self.move_object(src, Zone::Gone, MoveOpts::default());
            }
        }
    }
    fn offer_pizza(&mut self, p: PlayerId, src: ObjectId, msg: &'static str) -> Option<bool> {
        self.seat.party.pizza.prompt = msg;
        let answer = self.mid_ask(Decision::yes_no(p, src))?;
        self.seat.party.pizza.prompt = "";
        Some(answer == Action::yes(true))
    }
    fn pizza_pick(
        &mut self,
        p: PlayerId,
        src: ObjectId,
        options: Vec<ObjectId>,
        min: usize,
        msg: &'static str,
    ) -> Option<Option<ObjectId>> {
        if options.is_empty() {
            return Some(None);
        }
        self.seat.party.pizza.prompt = msg;
        let Action::PickCards { cards } = self.mid_ask(Decision::PickCards {
            player: p,
            source: Some(src),
            purpose: Purpose::ChooseCard,
            options,
            min,
            max: 1,
        })?
        else {
            return None;
        };
        self.seat.party.pizza.prompt = "";
        Some(cards.first().copied())
    }
    fn pizza_targets(&self, p: PlayerId, src: ObjectId, ctl: Option<PlayerId>) -> Vec<ObjectId> {
        let a =
            crate::card::ability::compile("DB$ Untap | ValidTgts$ Creature", &Default::default())
                .unwrap();
        self.legal_targets(&a.slots[0], src, p)
            .into_iter()
            .filter_map(|t| match t {
                Target::Object(id) if ctl.is_none_or(|c| self.obj(id).controller == c) => Some(id),
                _ => None,
            })
            .collect()
    }
    fn pizza_reward(&mut self, i: usize, src: ObjectId, p: PlayerId, q: PlayerId) -> Option<()> {
        match i {
            0 => {
                let opp = self.opponents(p);
                for &a in &opp {
                    self.lose_life(a, 3);
                }
                for a in opp {
                    if let Some(id) =
                        self.pizza_pick(a, src, self.player(a).hand.clone(), 1, "弃一张手牌")?
                    {
                        self.discard_card(a, id);
                    }
                }
                self.draw_cards(p, 1);
                self.gain_life(p, 3);
            }
            1 => {
                if let Some(id) = self.pizza_pick(
                    p,
                    src,
                    self.pizza_targets(p, src, Some(p)),
                    1,
                    "选择一个己方生物放置护盾指示物",
                )? {
                    self.add_counters(id, CounterKind::Named("SHIELD".into()), 1);
                    self.add_timed(
                        vec![id],
                        vec![Mod::AddSubtype("Turtle".into())],
                        vec![Until::PizzaShield(id)],
                    );
                }
            }
            2 => {
                let ninja = self.seat.party.pizza.face.as_ref()?.tokens[NINJA].clone();
                let count = self.token_count(p, &ninja, 3);
                let batch = self.begin_token_batch();
                for _ in 0..count {
                    if self.create_token(p, ninja.clone(), false).is_none() {
                        break;
                    }
                }
                self.end_token_batch(batch);
            }
            3 => {
                let top: Vec<_> = self
                    .player(p)
                    .library
                    .iter()
                    .rev()
                    .take(2)
                    .copied()
                    .collect();
                if let Some(c) = self.pizza_pick(p, src, top.clone(), 1, "选择一张牌匿伏")? {
                    if let Some(new) = self.move_object(
                        c,
                        Zone::Battlefield,
                        MoveOpts {
                            controller: Some(p),
                            face: crate::faces::EnterAs::FaceDown,
                            ..Default::default()
                        },
                    ) {
                        if self.obj(new).form.face_down {
                            self.obj_mut(new).form.manifested = true;
                            self.set_face(new, crate::faces::face_down_ward_def());
                        }
                    }
                    if let Some(id) = top
                        .into_iter()
                        .find(|&id| id != c && self.obj(id).zone == Zone::Library)
                    {
                        if self.offer_pizza(p, src, "将另一张牌置于坟墓场？")? {
                            self.move_object(id, Zone::Graveyard, MoveOpts::default());
                        }
                    }
                }
            }
            4 => {
                for a in [p, q] {
                    if self.player(a).lost
                        || !self.offer_pizza(a, src, "搜寻一张基本地并横置进场？")?
                    {
                        continue;
                    }
                    let opts = self
                        .player(a)
                        .library
                        .iter()
                        .copied()
                        .filter(|&id| {
                            let t = &self.obj(id).def.types;
                            t.has(CardType::Land) && t.has_supertype(Supertype::Basic)
                        })
                        .collect();
                    if let Some(id) =
                        self.pizza_pick(a, src, opts, 0, "可选择一张基本地横置进场")?
                    {
                        self.move_object(
                            id,
                            Zone::Battlefield,
                            MoveOpts {
                                controller: Some(a),
                                tapped: true,
                                ..Default::default()
                            },
                        );
                    }
                    self.shuffle_library(a);
                }
            }
            5 => {
                if let Some(id) = self.pizza_pick(
                    p,
                    src,
                    self.pizza_targets(p, src, None),
                    1,
                    "选择一个生物洗入其拥有者的牌库",
                )? {
                    let a = self.obj(id).owner;
                    self.move_object(id, Zone::Library, MoveOpts::default());
                    self.shuffle_library(a);
                    let mut top = Vec::new();
                    let mut found = None;
                    for &card in self.player(a).library.iter().rev() {
                        top.push(card);
                        if self.obj(card).def.types.has(CardType::Creature) {
                            found = Some(card);
                            break;
                        }
                    }
                    if !top.is_empty() {
                        self.emit(Event::Revealed {
                            player: a,
                            cards: top.clone(),
                        });
                    }
                    if let Some(card) = found {
                        top.pop();
                        self.move_object(
                            card,
                            Zone::Battlefield,
                            MoveOpts {
                                controller: Some(a),
                                ..Default::default()
                            },
                        );
                    }
                    top.retain(|id| self.player(a).library.contains(id));
                    self.rng.shuffle(&mut top);
                    let lib = &mut self.player_mut(a).library;
                    lib.retain(|id| !top.contains(id));
                    lib.splice(0..0, top);
                }
            }
            6 => {
                for a in self.opponents(p) {
                    if let Some(id) = self.pizza_pick(
                        p,
                        src,
                        self.pizza_targets(p, src, Some(a)),
                        0,
                        "可选择该对手的一个生物进行煽惑",
                    )? {
                        self.fx.goaded.push(crate::effects::objects::state::Goaded {
                            source: Some(src),
                            target: id,
                            by: p,
                            until: vec![Until::NextTurnOf {
                                player: p,
                                turn: self.turn,
                            }],
                        });
                    }
                }
            }
            7 => {
                for a in [p, q] {
                    if self.player(a).lost {
                        continue;
                    }
                    let n = self.trx_mill_amount(a, 3).max(0) as usize;
                    let top: Vec<_> = self
                        .player(a)
                        .library
                        .iter()
                        .rev()
                        .take(n)
                        .copied()
                        .collect();
                    for id in top {
                        let moved = self.move_object(id, Zone::Graveyard, MoveOpts::default());
                        self.flt_note_milled(moved, false);
                    }
                    let opts = self
                        .player(a)
                        .graveyard
                        .iter()
                        .copied()
                        .filter(|&id| self.obj(id).def.types.is_permanent())
                        .collect();
                    if let Some(id) =
                        self.pizza_pick(a, src, opts, 0, "可将一张永久物牌从坟墓场移回手上")?
                    {
                        self.move_object(id, Zone::Hand, MoveOpts::default());
                    }
                }
            }
            8 => {
                for a in [p, q] {
                    if self.player(a).lost
                        || !self.offer_pizza(
                            a,
                            src,
                            if a == q {
                                "弃掉手牌并抓四张牌？若如此作，神秘披萨对你造成4点伤害。"
                            } else {
                                "弃掉手牌并抓四张牌？"
                            },
                        )?
                    {
                        continue;
                    }
                    for id in self.player(a).hand.clone() {
                        self.discard_card(a, id);
                    }
                    self.draw_cards(a, 4);
                    if a == q {
                        self.deal_damage(src, Target::Player(a), 4, false);
                    }
                }
            }
            9 => {
                for id in self.battlefield.clone() {
                    if self.obj(id).controller == p && self.is_creature(id) {
                        self.untap(id);
                    }
                }
            }
            _ => unreachable!(),
        }
        Some(())
    }
}
