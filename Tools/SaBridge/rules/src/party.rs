//! Match-local Commander Party rules. Abilities go through SA's normal
//! triggered-ability queue (APNAP ordering, priority, copies and counters).
use crate::card::{Ability, Amount, CardDef, Defined, Effect, Who};
use crate::card::ability::Node;
use crate::card::seat::SeatEffect;
use crate::events::Event;
use crate::ids::{ObjectId, PlayerId};
use crate::state::{Game, PendingTrigger, StackItem, Step, Target, TriggerCtx, Zone};
use crate::Unsupported;
use std::sync::Arc;

mod heroes;
mod nauctis;
mod rings;
mod frontier;
mod clans;
mod pizza;
mod ixalan;
mod loki;
pub const PIZZA_FACE:&str=pizza::FACE;

const CLAIM: &str = "Party.Claim";
const POINT: &str = "Party.Point";
const STEAL: &str = "Party.Steal";
const STONE: &str = "阿肯宝石";
const GUIDE: &str = "山中之心";

#[derive(Clone, Debug, Default)]
pub(crate) struct Party {
    guides: Vec<ObjectId>,
    quests: Vec<heroes::Quests>,
    marine: Vec<nauctis::Marine>,
    rings: rings::Rings,
    frontier: frontier::Frontier,
    clans: clans::Clans,
    pizza: pizza::Pizza,
    ixalan: ixalan::Ixalan,
    loki: loki::Loki,
    stone: Option<ObjectId>,
    points: Vec<u32>,
    stone_def: Option<Arc<CardDef>>,
}

impl Party {
    pub(crate) fn enabled(&self) -> bool { !self.guides.is_empty() }
}

fn operation(op: &str) -> Effect {
    Effect::Seat(Box::new(SeatEffect::Table {
        op: op.into(),
        who: Who::Defined(Defined::You),
    }))
}

impl Game {
    pub fn install_arkenstone(&mut self) -> Result<(), Unsupported> {
        let mut guide = CardDef::parse(concat!(
            "Name:山中之心\nManaCost:no cost\nTypes:Enchantment\n",
            "Oracle:己方生物首次对玩家造成战斗伤害时，若宝石无主，你获得阿肯宝石。\n"
        ))?;
        guide.types = Default::default();
        let guide = Arc::new(guide);
        let mut stone = CardDef::parse(concat!(
            "Name:阿肯宝石\nManaCost:no cost\nTypes:Enchantment\n",
            "S:Mode$ Continuous | Affected$ Creature.YouCtrl | AddPower$ 1 | AddToughness$ 1 | Description$ 你操控的生物得+1/+1。\n",
            "Oracle:你操控的生物得+1/+1。你的结束步骤开始时抓一张牌，维持开始时获得一点胜利点。\n"
        ))?;
        stone.types = Default::default();
        self.seat.party.stone_def = Some(Arc::new(stone));
        for i in 0..self.players.len() {
            let id = self.create_card(PlayerId(i as u8), guide.clone(), Zone::Command);
            self.seat.party.guides.push(id);
            self.seat.party.points.push(0);
        }
        Ok(())
    }

    pub fn arkenstone_enabled(&self) -> bool { self.seat.party.stone_def.is_some() }

    pub fn party_guide(&self, p: PlayerId) -> Option<ObjectId> {
        if let Some(leader)=self.loki(){return (leader==p).then(||self.seat.party.guides[0]);}
        self.seat.party.guides.get(p.0 as usize).copied()
    }

    pub fn party_stone(&self) -> Option<ObjectId> {
        self.seat.party.stone.filter(|&id| {
            self.obj(id).zone == Zone::Command && !self.player(self.obj(id).owner).lost
        })
    }

    pub fn party_points(&self, p: PlayerId) -> u32 {
        self.seat.party.points.get(p.0 as usize).copied().unwrap_or(0)
    }

    pub fn party_name(&self, id: ObjectId) -> Option<&'static str> {
        if !self.seat.party.enabled() { return None; }
        if self.loki().is_some(){return self.loki_board(id).then_some(loki::NAME);}
        if self.ixalan_enabled() {return self.ixalan_board(id).then_some(ixalan::NAME);}
        if self.pizza_enabled() { return self.seat.party.guides.contains(&id).then_some("披萨派送"); }
        if self.clan_board(id) {return Some(self.clan_name(self.obj(id).owner));}
        if self.frontier_board(id) {return Some(frontier::NAME);}
        if self.rings_enabled() {
            return self.seat.party.guides.contains(&id).then(|| self.faction_name(self.obj(id).owner));
        }
        let def = &self.obj(id).def;
        if self.nauctis_enabled() {
            let p = self.obj(id).owner;
            if self.party_guide(p) == Some(id) { return Some(self.region_name(p)); }
            return self.dive_markers(p).any(|m| m == id).then_some("深潜");
        }
        if self.seat.party.guides.contains(&id) { Some(if self.quests_enabled() { heroes::HERO } else { GUIDE }) }
        else if self.seat.party.stone_def.as_ref().is_some_and(|s| Arc::ptr_eq(s, def)) { Some(STONE) }
        else { None }
    }

    pub fn party_ability(&self, item: &StackItem) -> Option<&'static str> {
        if self.loki_board(item.source){return Self::loki_text(item);}
        if self.ixalan_board(item.source) {return Self::ixalan_text(item);}
        if self.pizza_enabled() {return self.pizza_text(item);}
        if self.nauctis_enabled() {
            if let Effect::Seat(e) = &item.ability.as_ref()?.nodes.first()?.effect {
                if let SeatEffect::Table {op, ..} = &**e { return Self::marine_text(op); }
            }
            return None;
        }
        self.party_name(item.source)?;
        if self.rings_enabled() { return Some(self.faction_boon(self.obj(item.source).owner)); }
        match &item.ability.as_ref()?.nodes.first()?.effect {
            Effect::Draw { .. } => Some("在你的结束步骤开始时，抓一张牌。"),
            Effect::Seat(e) => match &**e {
                SeatEffect::Table { op, .. } => match op.as_str() {
                    CLAIM => Some("争夺无主的阿肯宝石"),
                    POINT => Some("获得一点胜利点，累积三点则获胜。"),
                    STEAL => Some("对持有者造成战斗伤害的生物之操控者取得阿肯宝石。"),
                    _ if self.clan_board(item.source) => self.clan_text(self.obj(item.source).owner,op),
                    _ => Self::quest_text(op).or_else(||Self::frontier_text(op)),
                },
                _ => None,
            },
            _ => None,
        }
    }

    fn party_trigger(&mut self, source: ObjectId, effect: Effect, ctx: TriggerCtx) {
        let node = Node { effect, condition: None, optional: false };
        let ability = Arc::new(Ability { slots: vec![], nodes: vec![node], modes: None });
        self.pending_triggers.push(PendingTrigger {
            source, controller: self.obj(source).controller, ability, optional: false, ctx,
        });
    }

    pub(crate) fn party_observe(&mut self, event: &Event) {
        if self.loki().is_some(){return self.observe_loki(event);}
        if self.ixalan_enabled() {return self.observe_ixalan(event);}
        if self.pizza_enabled() {return self.observe_pizza(event);}
        if self.clans_enabled() { return self.observe_clans(event); }
        if self.frontier_enabled() { return self.observe_frontier(event); }
        if self.rings_enabled() { return self.observe_rings(event); }
        if self.nauctis_enabled() { return self.observe_marine(event); }
        if self.quests_enabled() { return self.observe_quests(event); }
        if !self.arkenstone_enabled() { return; }
        let stone = self.party_stone();
        match *event {
            Event::Damage { source, target: Target::Player(p), combat: true, amount }
                if amount > 0 && self.is_creature(source) => {
                let attacker = self.obj(source).controller;
                if self.player(attacker).lost { return; }
                let ctx = TriggerCtx { player: Some(attacker), card: Some(source), ..Default::default() };
                if let Some(id) = stone {
                    if self.obj(id).owner == p && attacker != p {
                        self.party_trigger(id, operation(STEAL), ctx);
                    }
                } else if let Some(guide) = self.party_guide(attacker) {
                    self.party_trigger(guide, operation(CLAIM), ctx);
                }
            }
            Event::StepBegan { active, step, .. } => {
                let Some(id) = stone.filter(|&id| self.obj(id).owner == active) else { return };
                match step {
                    Step::Upkeep => self.party_trigger(id, operation(POINT), Default::default()),
                    Step::End => self.party_trigger(id,
                        Effect::Draw { amount: Amount::Fixed(1), who: Who::Defined(Defined::You) },
                        Default::default()),
                    _ => {}
                }
            }
            Event::PlayerLost { player } if self.seat.party.stone.is_some_and(|id| self.obj(id).owner == player) => {
                self.remove_stone();
            }
            _ => {}
        }
    }

    fn remove_stone(&mut self) {
        if let Some(id) = self.seat.party.stone.take() {
            self.mem.command.retain(|&c| c != id);
            self.mem.effects.remove(&id);
            self.refresh();
        }
    }

    fn give_stone(&mut self, to: PlayerId) {
        if self.player(to).lost || self.party_stone().is_some_and(|id| self.obj(id).owner == to) { return; }
        let Some(def) = self.seat.party.stone_def.clone() else { return; };
        self.remove_stone();
        let id = self.create_card(to, def, Zone::Command);
        self.seat.party.stone = Some(id);
        self.mem.command.push(id);
        self.mem.effects.insert(id, crate::memory::EffectObj {
            host: id, until: vec![], exile_on_moved: None, forget_on_moved: None, follow_moves: false,
        });
        self.refresh();
    }

    fn party_win(&mut self, p: PlayerId, source: ObjectId) {
        if self.player(p).lost || self.trx_win_prevented(p) { return; }
        self.track.outcome_source = Some(source);
        for other in self.alive() {
            if other != p && self.game_over.is_none() { self.lose(other); }
        }
    }

    pub(crate) fn party_resolve(&mut self, op: &str, item: &StackItem) {
        if self.loki().is_some(){return self.resolve_loki(item);}
        if self.ixalan_enabled() {return self.resolve_ixalan(op,item);}
        if self.pizza_enabled() {return self.resolve_pizza(op,item);}
        if self.clans_enabled() { return self.clan_resolve(op,item); }
        if self.frontier_enabled() { return self.frontier_resolve(op, item); }
        if self.nauctis_enabled() { return self.marine_resolve(op, item); }
        if self.quests_enabled() { return self.quest_resolve(op, item); }
        if !self.arkenstone_enabled() { return; }
        let p = item.controller;
        match op {
            CLAIM if self.party_stone().is_none() => self.give_stone(p),
            STEAL if self.party_stone() == Some(item.source) => {
                if let Some(card) = item.ctx.card {
                    self.give_stone(self.obj(card).controller);
                } else if let Some(attacker) = item.ctx.player {
                    self.give_stone(attacker);
                }
            }
            POINT if !self.player(p).lost => {
                let points = &mut self.seat.party.points[p.0 as usize];
                *points += 1;
                if *points >= 3 { self.party_win(p, item.source); }
            }
            _ => {}
        }
    }
}
