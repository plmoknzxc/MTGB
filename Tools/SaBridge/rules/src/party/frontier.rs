//! Thunder Junction. The five locations are shared. Claiming the bounty is
//! part of activating the ability; countering the reward does not put it back.
use super::*;
use crate::card::{Activated, Cost, CounterKind};
use crate::decision::{Action, Decision, Opt, Purpose};
const LOCATIONS: [&str; 5] = ["银行", "邮局", "驻军营地", "杂货店", "酒馆"];
const GIFTS: [&str; 5] = [
    "每枚派出一个已横置的珍宝",
    "每两枚抓一张牌",
    "每枚派出一个1/1红色佣兵",
    "在所选生物上放置等量+1/+1指示物",
    "重置至多等量的目标永久物",
];
const ACTIONS: [&str; 6] = [
    "Party.Bank",
    "Party.Post",
    "Party.Garrison",
    "Party.Store",
    "Party.Saloon",
    "Party.Pay",
];
const PLACE: &str = "Party.Place";
const CLAIM: &str = "Party.Capture";
const TREASURE: &str = "c_a_treasure_sac";
const HIRE: &str = "r_1_1_mercenary_pump_sorcery";
pub(super) const NAME: &str = "光雷驿悬赏";

#[derive(Debug, Clone, Default)]
pub(super) struct Frontier {
    amounts: [i32; 5],
    wanted: Vec<i32>,
    robbed: Vec<Option<u32>>,
    placing: u8,
}

impl Game {
    pub fn install_frontier(&mut self, tokens: &[(&str, &str)]) -> Result<(), Unsupported> {
        let mut guide = CardDef::parse(
            "Name:光雷驿悬赏\nManaCost:no cost\nTypes:Enchantment\nOracle:光雷驿悬赏",
        )?;
        guide.types = Default::default();
        for k in [TREASURE, HIRE] {
            let text = tokens
                .iter()
                .find(|t| t.0 == k)
                .ok_or_else(|| Unsupported(k.into()))?
                .1;
            guide
                .tokens
                .insert(k.into(), Arc::new(CardDef::parse(text)?));
        }
        for (i, op) in ACTIONS.iter().enumerate() {
            let mut ability = Ability {
                nodes: vec![Node {
                    effect: operation(op),
                    condition: None,
                    optional: false,
                }],
                ..Default::default()
            };
            if i == 4 {
                ability.slots = crate::card::ability::compile(
                    "DB$ Untap | ValidTgts$ Permanent | TargetMin$ 0 | TargetMax$ 1",
                    &Default::default(),
                )?
                .slots;
            }
            guide.activated.push(Activated {
                cost: Cost::parse(if i == 5 { "X" } else { "0" })?,
                ability,
                sorcery_speed: true,
                zone: Zone::Command,
                once_per_turn: false,
            });
        }
        let guide = Arc::new(guide);
        for i in 0..self.players.len() {
            let src = self.put_in_command(PlayerId(i as u8), guide.clone());
            self.seat.party.guides.push(src);
            self.seat.party.frontier.wanted.push(0);
            self.seat.party.frontier.robbed.push(None);
        }
        Ok(())
    }

    pub fn frontier_enabled(&self) -> bool {
        !self.seat.party.frontier.wanted.is_empty()
    }
    pub fn frontier_board(&self, id: ObjectId) -> bool {
        self.frontier_enabled() && self.seat.party.guides.contains(&id)
    }
    pub fn bounty(&self, i: usize) -> i32 {
        self.seat.party.frontier.amounts[i]
    }
    pub fn wanted(&self, p: PlayerId) -> i32 {
        self.seat.party.frontier.wanted[p.0 as usize]
    }
    pub fn frontier_status(&self, p: PlayerId) -> String {
        let n = self.wanted(p);
        let who = if n > 0 {
            format!("逃犯 · 赏金 {n}")
        } else {
            "守法市民".into()
        };
        format!(
            "{who}\n{}",
            (0..5)
                .map(|i| format!("{} {}", LOCATIONS[i], self.bounty(i)))
                .collect::<Vec<_>>()
                .join("　")
        )
    }
    pub fn placing_bounty(&self) -> u8 {
        self.seat.party.frontier.placing
    }
    pub fn location_text(&self, i: usize) -> String {
        format!("{} · {} · {}", LOCATIONS[i], self.bounty(i), GIFTS[i])
    }
    pub(super) fn frontier_text(op: &str) -> Option<&'static str> {
        match op {
            PLACE => Some("分配两枚赏金"),
            CLAIM => Some("领取逃犯赏金"),
            "Party.Bank" => Some("抢劫银行：每枚赏金派出一个已横置的珍宝。"),
            "Party.Post" => Some("抢劫邮局：每两枚赏金抓一张牌。"),
            "Party.Garrison" => Some("抢劫驻军营地：每枚赏金派出一个1/1红色佣兵。"),
            "Party.Store" => Some("抢劫杂货店：在所选生物上放置等量+1/+1指示物。"),
            "Party.Saloon" => Some("抢劫酒馆：重置至多等量的目标永久物。"),
            "Party.Pay" => Some("支付{X}，移去自己身上的X枚赏金。"),
            _ => None,
        }
    }
    pub(crate) fn frontier_allowed(&self, p: PlayerId, index: usize) -> bool {
        if index == 5 {
            self.wanted(p) > 0
        } else {
            self.wanted(p) == 0 && self.seat.party.frontier.robbed[p.0 as usize] != Some(self.turn)
        }
    }
    pub(crate) fn rob_location(&mut self, p: PlayerId, index: usize) {
        if index >= 5 {
            return;
        }
        let f = &mut self.seat.party.frontier;
        let count = std::mem::take(&mut f.amounts[index]);
        f.wanted[p.0 as usize] = count;
        f.robbed[p.0 as usize] = Some(self.turn);
        self.stack.last_mut().unwrap().ctx.amount = count;
    }

    pub(super) fn observe_frontier(&mut self, e: &Event) {
        match e {
            Event::StepBegan {
                step: Step::End,
                active,
                ..
            } if !self.player(*active).lost => {
                let src = self.party_guide(*active).unwrap();
                self.party_trigger(src, operation(PLACE), Default::default());
            }
            Event::DamageBatch { hits } => {
                let mut seen = Vec::new();
                for &(src, target, n, combat) in hits {
                    let Target::Player(q) = target else { continue };
                    if !combat || n <= 0 || !self.is_creature(src) || self.wanted(q) == 0 {
                        continue;
                    }
                    let p = self.obj(src).controller;
                    if self.wanted(p) != 0 || seen.contains(&(p, q)) || self.player(p).lost {
                        continue;
                    }
                    seen.push((p, q));
                    let id = self.party_guide(p).unwrap();
                    self.party_trigger(
                        id,
                        operation(CLAIM),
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

    pub(super) fn frontier_resolve(&mut self, op: &str, item: &StackItem) {
        let p = item.controller;
        let src = item.source;
        let n = item.ctx.amount;
        match op {
            PLACE => {
                for i in 1..=2 {
                    self.seat.party.frontier.placing = i;
                    let Some(Action::PickOptions { picks }) = self.mid_ask(Decision::PickOptions {
                        player: p,
                        source: Some(src),
                        purpose: Purpose::ChooseEffect,
                        options: (0..5).map(Opt::Mode).collect(),
                        min: 1,
                        max: 1,
                    }) else {
                        return;
                    };
                    self.seat.party.frontier.amounts[picks[0]] += 1;
                }
                self.seat.party.frontier.placing = 0;
            }
            CLAIM => {
                let Some(q) = item.ctx.player else { return };
                let amount = self.wanted(q);
                self.draw_cards(p, 1);
                if amount > 0 && !self.player(q).lost {
                    self.lose_life(q, amount);
                }
                self.seat.party.frontier.wanted[q.0 as usize] = 0;
            }
            "Party.Pay" => {
                self.seat.party.frontier.wanted[p.0 as usize] =
                    (self.wanted(p) - item.x as i32).max(0)
            }
            _ if n <= 0 => {}
            "Party.Bank" => {
                let def = self.obj(src).def.tokens[TREASURE].clone();
                for _ in 0..self.token_count(p, &def, n) {
                    if self.create_token(p, def.clone(), true).is_none() {
                        break;
                    }
                }
            }
            "Party.Post" => {
                if n >= 2 {
                    self.draw_cards(p, n / 2);
                }
            }
            "Party.Garrison" => self.table_make_tokens(src, HIRE, n),
            "Party.Store" => {
                let options: Vec<_> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| self.is_creature(id))
                    .collect();
                if !options.is_empty() {
                    if let Some(Action::PickCards { cards }) = self.mid_ask(Decision::PickCards {
                        player: p,
                        source: Some(src),
                        purpose: Purpose::ChooseCard,
                        options,
                        min: 1,
                        max: 1,
                    }) {
                        self.add_counters(cards[0], CounterKind::P1P1, n);
                    }
                }
            }
            "Party.Saloon" => {
                for &t in item.targets.iter().flatten() {
                    if let Target::Object(id) = t {
                        if self.is_on_battlefield(id) {
                            self.untap(id);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
