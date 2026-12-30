//! Final Fantasy Commander Party. The public guide is created by the room,
//! never registered in a deck. Its activation still uses normal costs, limits
//! and priority; quest choices suspend and resume the same stack item.
use super::*;
use crate::card::{Activated, CardType, Cost, CounterKind, Keyword};
use crate::decision::{Action, Decision, Purpose};

pub(super) const HERO: &str = "英雄任务";
const RECRUIT: &str = "Party.Recruit";
const QUEST: &str = "Party.Quest";
const QUESTS: [&str; 5] = [
    "战斗入门 · 本回合有对手受到战斗伤害", "学习魔法 · 本回合你已施放至少两个咒语",
    "扩充队伍 · 操控至少四个生物", "探索世界 · 操控至少六个地", "打倒最终首领 · 操控一个本回合对玩家造成过战斗伤害的英雄",
];
const REWARDS: [&str; 6] = ["金币 · 珍宝", "基萨尔野菜 · 食品", "经验值 · +1/+1指示物", "眼药 · 占卜2", "重要道具 · 抓一张牌", "凤凰尾巴 · 回收生物牌"];

#[derive(Debug, Clone, Default)]
pub(super) struct Quests {
    step: usize,
    reward: Option<i32>,
    spells: usize,
    hit: Vec<(ObjectId, PlayerId)>,
}

fn reward(die: i32) -> &'static str {
    REWARDS.get((die - 1) as usize).copied().unwrap_or("")
}

fn ability(effect: Effect) -> Ability {
    Ability { slots: vec![], nodes: vec![Node { effect, condition: None, optional: false }], modes: None }
}

impl Game {
    pub fn install_quests(&mut self, tokens: &[(&str, &str)]) -> Result<(), Unsupported> {
        let mut guide = CardDef::parse("Name:英雄任务\nManaCost:no cost\nTypes:Enchantment\nOracle:英雄任务")?;
        guide.types = Default::default();
        guide.activated.push(Activated {
            cost: Cost::parse("2")?, ability: ability(operation(RECRUIT)),
            sorcery_speed: true, zone: Zone::Command, once_per_turn: true,
        });
        for key in ["c_1_1_hero", "c_a_treasure_sac", "c_a_food_sac"] {
            let text = tokens.iter().find(|t| t.0 == key).ok_or_else(|| Unsupported(key.into()))?.1;
            guide.tokens.insert(key.into(), Arc::new(CardDef::parse(text)?));
        }
        let guide = Arc::new(guide);
        for i in 0..self.players.len() {
            let id = self.put_in_command(PlayerId(i as u8), guide.clone());
            self.seat.party.guides.push(id);
            self.seat.party.quests.push(Quests::default());
        }
        Ok(())
    }

    pub fn quests_enabled(&self) -> bool { !self.seat.party.quests.is_empty() }

    pub fn quest_status(&self, p: PlayerId) -> String {
        let q = &self.seat.party.quests[p.0 as usize];
        let mut text = format!("任务 {}/5 · {}", q.step, QUESTS.get(q.step).copied().unwrap_or("已完成"));
        if let Some(die) = q.reward {
            text += &format!("\n上次奖励 · {die}");
            if !reward(die).is_empty() { text += &format!(" · {}", reward(die)); }
        }
        text
    }

    pub fn quest_rules(&self) -> String {
        format!("{{2}}：若你未操控英雄衍生物，派出一个1/1无色英雄。只能于法术时机起动，每回合限一次。\n在你的结束步骤开始时，若你操控英雄，可以依序完成下一项符合的任务，掷一颗六面骰领取奖励。完成第五项便获胜。\n{}\n骰点1至6：{}", QUESTS.join("\n"), REWARDS.join("；"))
    }

    pub fn quest_prompt(&self, p: PlayerId) -> String {
        let q = &self.seat.party.quests[p.0 as usize];
        format!("完成任务「{}」并领取奖励？", QUESTS.get(q.step).copied().unwrap_or("已完成"))
    }

    fn is_hero(&self, c: ObjectId) -> bool {
        self.is_creature(c) && (self.chars(c).types.has_subtype("Hero") || self.has_keyword(c, &Keyword::Changeling))
    }

    pub(super) fn observe_quests(&mut self, event: &Event) {
        match *event {
            Event::StepBegan { step: Step::Untap, .. } => {
                for q in &mut self.seat.party.quests { q.hit.clear(); q.spells = 0; }
            }
            Event::SpellCast { player, .. } => self.seat.party.quests[player.0 as usize].spells += 1,
            Event::Damage { source, target: Target::Player(p), combat: true, amount } if amount > 0 => {
                for q in &mut self.seat.party.quests { q.hit.push((source,p)); }
            }
            Event::StepBegan { active, step: Step::End, .. } if self.permanents_of(active).iter().any(|&c|self.is_hero(c)) => {
                if let Some(guide) = self.party_guide(active) {
                    self.party_trigger(guide, operation(QUEST), Default::default());
                }
            }
            _ => {}
        }
    }

    pub(super) fn quest_text(op: &str) -> Option<&'static str> {
        match op {
            RECRUIT => Some("招募一个1/1无色英雄衍生物。"),
            QUEST => Some("检查下一项英雄任务"),
            _ => None,
        }
    }

    pub(super) fn quest_resolve(&mut self, op: &str, item: &StackItem) {
        let p = item.controller;
        let src = item.source;
        let board = self.permanents_of(p);
        if op == RECRUIT {
            if !board.iter().any(|&c| self.obj(c).token && self.is_hero(c)) {
                self.table_make_tokens(src, "c_1_1_hero", 1);
            }
            return;
        }
        if op != QUEST || !board.iter().any(|&c| self.is_hero(c)) { return; }
        let q = &self.seat.party.quests[p.0 as usize];
        let ok = match q.step {
            0 => q.hit.iter().any(|&(_,other)| self.is_opponent(p, other)),
            1 => q.spells >= 2,
            2 => board.iter().filter(|&&c| self.is_creature(c)).count() >= 4,
            3 => board.iter().filter(|&&c| self.chars(c).types.has(CardType::Land)).count() >= 6,
            4 => q.hit.iter().any(|&(c,_)| board.contains(&c) && self.is_hero(c)),
            _ => false,
        };
        if !ok || !matches!(self.mid_ask(Decision::yes_no(p, src)), Some(Action::PickOptions { picks }) if picks == [0]) { return; }
        let die = self.table_dice(p, 1)[0];
        let q = &mut self.seat.party.quests[p.0 as usize];
        q.step += 1;
        q.reward = Some(die);
        let won = q.step == 5;
        match die {
            1 => self.table_make_tokens(src, "c_a_treasure_sac", 1),
            2 => self.table_make_tokens(src, "c_a_food_sac", 1),
            3 | 6 => {
                let options: Vec<_> = if die == 3 {
                    board.into_iter().filter(|&c| self.is_creature(c)).collect()
                } else {
                    self.player(p).graveyard.iter().copied().filter(|&c| self.chars(c).types.has(CardType::Creature)).collect()
                };
                if !options.is_empty() {
                    if let Some(Action::PickCards { cards }) = self.mid_ask(Decision::PickCards {
                        player: p, source: Some(src), purpose: Purpose::ChooseCard, options, min: 1, max: 1,
                    }) {
                        if die == 3 { self.add_counters(cards[0], CounterKind::P1P1, 1); }
                        else { self.move_object(cards[0], Zone::Hand, Default::default()); }
                    }
                }
            }
            4 => {
                let scry = Effect::Scry { amount: Amount::Fixed(2), who: Who::Defined(Defined::You) };
                self.exec_asking(Arc::new(ability(scry)), src, p, Default::default(), false);
            }
            5 => { self.draw_cards(p, 1); }
            _ => {}
        }
        if won { self.party_win(p, src); }
    }
}
