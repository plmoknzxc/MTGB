//! God of Mischief. Heroes share turns and hand knowledge, but do not
//! share life, poison, commander tax, loss or private libraries.
use super::*;
use crate::card::{CardType, CounterKind, Keyword, Mod, Supertype};
use crate::decision::{Action, Decision, Opt, Purpose};
use crate::duration::Until;
use crate::pipeline::MoveOpts;

pub(super) const NAME: &str = "洛基的诡计";
const TRICK: &str = "Party.Trick";
const TRICKS:[(&str,&str);10]=[
("时间戏法","移去所有诡计上的诡计指示物，包括本项。"),
("壮丽幻象","派出三个3/3蓝色虚影衍生生物。"),
("无序之主","你的其他生物成为目标己方生物的非传奇复制品直到回合结束。"),
("择乱而行","你可从每位对手操控的神器或结界中各选至多一个，消灭之。"),
("秘法欺瞒","本回合你施放的咒语减少一点通用法术力。"),
("祸乱降临","消灭目标对手操控的所有生物。"),
("混乱使者","你可从每位对手操控的生物中各选至多一个。本回合你获得其操控权，重置之。它们额外是反派并具有敏捷直到回合结束。"),
("幻境揭幕","展示牌库顶三张牌，其中所有地进战场，其余入手。"),
("谋士洞见","抓五张牌。弃两张牌，除非你弃一张瞬间或法术。"),
("随兴织法","横置对手操控的所有生物，并各放一个晕眩指示物。")
];

#[derive(Default, Debug, Clone)]
pub(super) struct Loki {
    leader: Option<PlayerId>,
    resume: Option<PlayerId>,
    response: Vec<PlayerId>,
    // The stack can change controller or acquire a new item of the same size.
    // Never deduplicate by card name.
    last: Option<(usize, ObjectId, PlayerId)>,
    abilities: Vec<Arc<Ability>>,
    used: [bool; 10],
    chosen_turn: u32,
    discount: Option<u32>,
}

impl Game {
    pub fn loki(&self) -> Option<PlayerId> {
        self.seat.party.loki.leader
    }
    pub fn hero_resume(&self) -> Option<PlayerId> {
        self.seat.party.loki.resume
    }
    pub fn loki_share(&self, viewer: PlayerId, other: PlayerId) -> bool {
        self.loki().is_some_and(|p| {
            p != viewer && p != other && !self.player(viewer).lost && !self.player(other).lost
        })
    }
    fn hero_after(&self, p: PlayerId) -> Option<PlayerId> {
        let leader = self.loki().or_else(|| self.archenemy())?;
        let mut q = p;
        for _ in 0..self.players.len() {
            q = self.next_in_turn_order(q);
            if q != leader && !self.player(q).lost {
                return Some(q);
            }
        }
        None
    }
    pub fn handoff_hero(&mut self, p: PlayerId) -> bool {
        let Some(leader) = self.loki().or_else(|| self.archenemy()) else {
            return false;
        };
        if self.active == leader
            || p == leader
            || self.pending() != (Decision::Priority { player: p })
            || !self.stack.is_empty()
        {
            return false;
        }
        let Some(q) = self.hero_after(p) else {
            return false;
        };
        self.priority = Some(q);
        self.passes = 0;
        true
    }
    pub(crate) fn loki_new_step(&mut self) {
        let board = &mut self.seat.party.loki;
        board.response.clear();
        board.last = None;
        board.resume = None;
    }
    // A hero's spell gives Loki the first response. Once it resolves,
    // the uncovered item gets its own full response round. Capture the
    // continuation of the bottom item once, not once per nested response.
    pub(crate) fn loki_ready(&mut self) {
        let Some(loki) = self.loki() else { return };
        let key = self
            .stack
            .last()
            .map(|top| (self.stack.len(), top.source, top.controller));
        if key == self.seat.party.loki.last {
            return;
        }
        self.seat.party.loki.last = key;
        self.passes = 0;
        let Some((_, _, caster)) = key else {
            if let Some(resume) = self.seat.party.loki.resume.take() {
                self.priority = if self.player(resume).lost {
                    self.hero_after(resume)
                } else {
                    Some(resume)
                };
            }
            self.seat.party.loki.response.clear();
            return;
        };
        if self.active != loki && self.hero_resume().is_none() {
            let opener = self.stack[0].controller;
            self.seat.party.loki.resume = if opener == loki {
                Some(self.active)
            } else {
                self.hero_after(opener)
            };
        }
        let mut order = Vec::new();
        if caster != loki && !self.player(loki).lost {
            order.push(loki)
        }
        let mut q = caster;
        for _ in 0..self.alive().len() {
            q = self.next_alive_after(q);
            if q != loki || caster == loki {
                order.push(q)
            }
        }
        self.priority = order.first().copied();
        self.seat.party.loki.response = order;
    }
    pub(crate) fn loki_next(&self, p: PlayerId) -> PlayerId {
        // On an empty hero step the leader responds last, even when a bot
        // passes across the end of the seating order. Ordinary spells still
        // use SA's normal response order, not Loki's special stack rules.
        let Some(loki) = self.loki().or_else(|| self.archenemy().filter(|_| self.stack.is_empty())) else {
            return self.next_in_turn_order(p);
        };
        let order = &self.seat.party.loki.response;
        if let Some(i) = order.iter().position(|&q| q == p) {
            if let Some(&next) = order[i + 1..].iter().find(|&&q| !self.player(q).lost) {
                return next;
            }
        }
        if self.active != loki && p != loki && !self.player(loki).lost {
            if self.passes as usize >= self.alive().len() - 1 {
                return loki;
            }
            if let Some(q) = self.hero_after(p) {
                return q;
            }
        }
        self.next_in_turn_order(p)
    }
}

impl Game {
    pub fn install_loki(&mut self, p: PlayerId) -> Result<(), Unsupported> {
        let mut def=CardDef::parse("Name:洛基的诡计\nManaCost:no cost\nTypes:Enchantment\nOracle:在你每回合的第一个行动阶段选择一项未使用的诡计。")?;
        def.types = Default::default();
        let illusion = CardDef::parse(
            "Name:Illusion Token\nManaCost:no cost\nColors:blue\nTypes:Creature Illusion\nPT:3/3",
        )?;
        def.tokens.insert("illusion".to_owned(), Arc::new(illusion));
        let guide = self.create_card(p, Arc::new(def), Zone::Command);
        self.seat.party.guides.push(guide);
        self.seat.party.loki.leader = Some(p);
        self.set_allied_teams(
            (0..self.players.len())
                .map(|i| if i == p.0 as usize { 1 } else { 2 })
                .collect(),
        );
        for i in 0..TRICKS.len() {
            let spec=match i{
                2=>Some("DB$ Untap | ValidTgts$ Creature.YouCtrl"),
                3=>Some("DB$ Untap | ValidTgts$ Artifact.OppCtrl,Enchantment.OppCtrl | TargetMin$ 0 | TargetMax$ 3 | TargetsForEachPlayer$ True"),
                5=>Some("DB$ LoseLife | ValidTgts$ Opponent | LifeAmount$ 1"),
                6=>Some("DB$ GainControl | ValidTgts$ Creature.OppCtrl | TargetMin$ 0 | TargetMax$ 3 | TargetsForEachPlayer$ True | LoseControl$ EOT | Untap$ True"),
                _=>None
            };
            let mut ability = Ability::default();
            if let Some(script) = spec {
                let compiled = crate::card::ability::compile(script, &Default::default())?;
                ability.slots = compiled.slots;
                if i == 6 {
                    ability.nodes = compiled.nodes;
                }
            }
            ability.nodes.push(Node {
                effect: operation(TRICK),
                condition: None,
                optional: false,
            });
            self.seat.party.loki.abilities.push(Arc::new(ability));
        }
        Ok(())
    }
    pub fn loki_board(&self, id: ObjectId) -> bool {
        self.loki().is_some() && self.seat.party.guides.first() == Some(&id)
    }
    pub fn loki_tricks(&self) -> impl Iterator<Item = (&'static str, &'static str, bool)> + '_ {
        TRICKS
            .iter()
            .enumerate()
            .map(|(i, &(name, rules))| (name, rules, self.seat.party.loki.used[i]))
    }
    pub(crate) fn loki_discount(&self, p: PlayerId) -> bool {
        self.loki() == Some(p) && self.seat.party.loki.discount == Some(self.turn)
    }
    pub(super) fn observe_loki(&mut self, event: &Event) {
        if let Event::StepBegan {
            step: Step::Main1,
            active,
            ..
        } = *event
        {
            if self.loki() != Some(active)
                || self.player(active).lost
                || self.seat.party.loki.chosen_turn == self.turn
            {
                return;
            }
            self.seat.party.loki.chosen_turn = self.turn;
            let options: Vec<_> = self
                .loki_tricks()
                .enumerate()
                .filter_map(|(i, (_, _, used))| (!used).then_some(Opt::Mode(i)))
                .collect();
            if !options.is_empty() {
                self.awaiting = Some(Decision::PickOptions {
                    player: active,
                    source: self.party_guide(active),
                    purpose: Purpose::ChooseEffect,
                    options,
                    min: 1,
                    max: 1,
                });
            }
        }
    }
    pub(crate) fn loki_answer(&mut self, i: usize) {
        self.seat.party.loki.used[i] = true;
        self.pending_triggers.push(PendingTrigger {
            source: self.seat.party.guides[0],
            controller: self.loki().unwrap(),
            ability: self.seat.party.loki.abilities[i].clone(),
            optional: false,
            ctx: TriggerCtx {
                amount: i as i32,
                ..Default::default()
            },
        });
    }
    pub(super) fn loki_text(item: &StackItem) -> Option<&'static str> {
        TRICKS.get(item.ctx.amount as usize).map(|s| s.1)
    }

    pub(super) fn resolve_loki(&mut self, item: &StackItem) {
        let p = item.controller;
        let src = item.source;
        if self.player(p).lost {
            return;
        }
        let targets = || {
            item.targets.iter().flatten().filter_map(|&x| {
                if let Target::Object(id) = x {
                    Some(id)
                } else {
                    None
                }
            })
        };
        match item.ctx.amount {
            0 => self.seat.party.loki.used.fill(false),
            1 => {
                let token = self.obj(src).def.tokens["illusion"].clone();
                let n = self.token_count(p, &token, 3);
                let batch = self.begin_token_batch();
                for _ in 0..n {
                    if self.create_token(p, token.clone(), false).is_none() {
                        break;
                    }
                }
                self.end_token_batch(batch);
            }
            2 => {
                let Some(id) = targets().next() else { return };
                let mut def = self.copiable(id, &Default::default());
                Arc::make_mut(&mut def)
                    .types
                    .supertypes
                    .retain(|&s| s != Supertype::Legendary);
                let looks = self.look_of(id);
                let others: Vec<_> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| c != id && self.obj(c).controller == p && self.is_creature(c))
                    .collect();
                for c in others {
                    self.become_copy(c, def.clone(), looks.clone(), vec![Until::EndOfTurn]);
                }
            }
            3 => {
                for c in targets() {
                    self.destroy(c);
                }
            }
            4 => self.seat.party.loki.discount = Some(self.turn),
            5 => {
                let Some(&Target::Player(q)) = item.targets.iter().flatten().next() else {
                    return;
                };
                let ids: Vec<_> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.obj(c).controller == q && self.is_creature(c))
                    .collect();
                for c in ids {
                    self.destroy(c);
                }
            }
            6 => {
                let ids = targets().filter(|&c| self.obj(c).controller == p).collect();
                self.add_timed(
                    ids,
                    vec![
                        Mod::AddSubtype("Villain".into()),
                        Mod::AddKeyword(Keyword::Haste),
                    ],
                    vec![Until::EndOfTurn],
                );
            }
            7 => {
                let cards: Vec<_> = self
                    .player(p)
                    .library
                    .iter()
                    .rev()
                    .take(3)
                    .copied()
                    .collect();
                if cards.is_empty() {
                    return;
                }
                self.emit(Event::Revealed {
                    player: p,
                    cards: cards.clone(),
                });
                for c in cards {
                    let zone = if self.obj(c).def.types.has(CardType::Land) {
                        Zone::Battlefield
                    } else {
                        Zone::Hand
                    };
                    self.move_object(c, zone, MoveOpts::default());
                }
            }
            8 => {
                self.draw_cards(p, 5);
                let hand = self.player(p).hand.clone();
                if hand.is_empty() {
                    return;
                }
                let spells: Vec<_> = hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = &self.obj(c).def.types;
                        t.has(CardType::Instant) || t.has(CardType::Sorcery)
                    })
                    .collect();
                let one = if spells.is_empty() {
                    false
                } else {
                    let Some(a) = self.mid_ask(Decision::yes_no(p, src)) else {
                        return;
                    };
                    a == Action::yes(true)
                };
                let n = if one { 1 } else { hand.len().min(2) };
                let Some(Action::PickCards { cards }) = self.mid_ask(Decision::PickCards {
                    player: p,
                    source: Some(src),
                    purpose: Purpose::ChooseCard,
                    options: if one { spells } else { hand },
                    min: n,
                    max: n,
                }) else {
                    return;
                };
                for c in cards {
                    self.discard_card(p, c);
                }
            }
            9 => {
                let ids: Vec<_> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.is_opponent(p, self.obj(c).controller) && self.is_creature(c))
                    .collect();
                for &c in &ids {
                    self.tap(c);
                }
                for c in ids {
                    self.add_counters(c, CounterKind::Named("STUN".into()), 1);
                }
            }
            _ => unreachable!(),
        }
    }
}
