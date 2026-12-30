//! Shared tracks for Commander Party. Choose between steps, after the last
//! draw-step priority window. Both choices run inside the replayable engine.
use super::*;
use crate::decision::{Action, Decision, Opt, Purpose};
use crate::mana::ManaCost;

const NAMES: [&str; 4] = [
    "力量之戒 · 霍比特人",
    "力量之戒 · 精灵",
    "力量之戒 · 矮人",
    "力量之戒 · 刚铎与洛汗",
];
const BOONS: [&str; 4] = [
    "派出一个食品。",
    "占卜二。",
    "在至多一个目标生物上放一个护盾指示物。",
    "在至多一个目标生物上放一个+1/+1指示物。",
];
const GIFTS: [&str; 4] = [
    "抓一张牌",
    "派出一个已横置的珍宝",
    "派出一个2/2红色人类／骑士",
    "本回合己方生物不能被阻挡，每位对手派出一个3/3具有威慑的黑色怨灵",
];
const TRACK: [&str; 4] = ["精灵三戒", "矮人七戒", "人类九戒", "至尊魔戒"];
const MAX: [u8; 4] = [3, 7, 9, 1];
const FOOD: &str = "c_a_food_sac";
const TREASURE: &str = "c_a_treasure_sac";
const RIDER: &str = "r_2_2_human_knight";
const WRAITH: &str = "b_3_3_wraith_menace";

#[derive(Debug, Clone, Default)]
pub(super) struct Rings {
    tracks: [u8; 4],
    seats: Vec<Faction>,
    free: Vec<ObjectId>,
    abilities: Vec<Arc<Ability>>,
}

#[derive(Debug, Clone, Default)]
struct Faction {
    side: Option<usize>,
    tempted: bool,
    recovered: Option<u32>,
}

impl Game {
    pub fn install_rings(&mut self, tokens: &[(&str, &str)]) -> Result<(), Unsupported> {
        let mut guide = CardDef::parse(
            "Name:力量之戒\nManaCost:no cost\nTypes:Enchantment\nOracle:选择中洲阵营。",
        )?;
        guide.types = Default::default();
        for k in [FOOD, TREASURE, RIDER, WRAITH] {
            let text = tokens
                .iter()
                .find(|t| t.0 == k)
                .ok_or_else(|| Unsupported(k.into()))?
                .1;
            guide
                .tokens
                .insert(k.into(), Arc::new(CardDef::parse(text)?));
        }
        let guide = Arc::new(guide);
        for script in [
            "DB$ Token | TokenScript$ c_a_food_sac", "DB$ Scry | ScryNum$ 2",
            "DB$ PutCounter | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 1 | CounterType$ SHIELD | CounterNum$ 1",
            "DB$ PutCounter | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 1 | CounterType$ P1P1 | CounterNum$ 1",
        ] {
            let ab = crate::card::ability::compile(script, &Default::default())?;
            self.seat.party.rings.abilities.push(Arc::new(ab.clone()));
            let mut extra = ab;
            extra.nodes.push(Node { effect: Effect::Draw { amount: Amount::Fixed(1), who: Who::Defined(Defined::You) }, condition: None, optional: false });
            self.seat.party.rings.abilities.push(Arc::new(extra));
        }
        for i in 0..self.players.len() {
            let src = self.create_card(PlayerId(i as u8), guide.clone(), Zone::Command);
            self.seat.party.guides.push(src);
            self.seat.party.rings.seats.push(Faction::default());
        }
        Ok(())
    }

    pub fn rings_enabled(&self) -> bool {
        !self.seat.party.rings.seats.is_empty()
    }

    pub(super) fn faction_name(&self, p: PlayerId) -> &'static str {
        self.seat.party.rings.seats[p.0 as usize]
            .side
            .map_or("力量之戒", |f| NAMES[f])
    }

    pub fn faction_boon(&self, p: PlayerId) -> &'static str {
        self.seat.party.rings.seats[p.0 as usize]
            .side
            .map_or("选择中洲阵营。", |f| BOONS[f])
    }

    pub fn ring_status(&self, p: PlayerId) -> String {
        let r = &self.seat.party.rings;
        let prefix = if r.seats[p.0 as usize].tempted {
            "已受诱惑 · "
        } else {
            ""
        };
        format!(
            "{prefix}精灵 {}/3 · 矮人 {}/7 · 人类 {}/9",
            r.tracks[0], r.tracks[1], r.tracks[2]
        )
    }

    pub fn ring_choices(&self, p: PlayerId) -> (&'static str, Vec<String>) {
        let r = &self.seat.party.rings;
        if r.seats[p.0 as usize].side.is_none() {
            (
                "选择中洲阵营",
                (0..4)
                    .map(|i| format!("{} · {}", NAMES[i].split(" · ").last().unwrap(), BOONS[i]))
                    .collect(),
            )
        } else {
            (
                "选择力量之戒",
                (0..4)
                    .map(|i| format!("{} {}/{} · {}", TRACK[i], r.tracks[i], MAX[i], GIFTS[i]))
                    .collect(),
            )
        }
    }

    fn ring_pick(&mut self, p: PlayerId, src: ObjectId) -> Option<usize> {
        match self.mid_ask(Decision::PickOptions {
            player: p,
            source: Some(src),
            purpose: Purpose::ChooseEffect,
            options: (0..4).map(Opt::Mode).collect(),
            min: 1,
            max: 1,
        }) {
            Some(Action::PickOptions { picks }) => picks.first().copied(),
            _ => None,
        }
    }

    pub(crate) fn choose_factions(&mut self) {
        for i in 0..self.seat.party.rings.seats.len() {
            let id = self.seat.party.guides[i];
            let Some(f) = self.ring_pick(PlayerId(i as u8), id) else {
                return;
            };
            self.seat.party.rings.seats[i].side = Some(f);
        }
    }

    pub(super) fn observe_rings(&mut self, e: &Event) {
        if let Event::ZoneChanged {
            to,
            to_zone: Zone::Battlefield,
            ..
        } = *e
        {
            if !self.is_commander(to) {
                return;
            }
            for i in 0..self.players.len() {
                let p = PlayerId(i as u8);
                if self.player(p).lost {
                    continue;
                }
                let Some(source) = self.party_guide(p) else {
                    continue;
                };
                let r = &self.seat.party.rings;
                let seat = &r.seats[i];
                if seat.tempted {
                    continue;
                }
                if let Some(f) = seat.side {
                    let ab = r.abilities[f * 2 + usize::from(self.obj(to).owner == p)].clone();
                    self.pending_triggers.push(PendingTrigger {
                        source,
                        controller: p,
                        ability: ab,
                        optional: false,
                        ctx: Default::default(),
                    });
                }
            }
        }
    }

    pub(crate) fn cleanup_ring(&mut self) {
        self.seat.party.rings.free.clear();
    }

    pub(crate) fn freed_by_ring(&self, id: ObjectId) -> bool {
        self.seat.party.rings.free.contains(&id)
    }

    fn ring_token(&mut self, id: ObjectId, p: PlayerId, key: &str, tapped: bool) {
        let def = self.obj(id).def.tokens[key].clone();
        let count = self.token_count(p, &def, 1);
        for _ in 0..count {
            if self.create_token(p, def.clone(), tapped).is_none() {
                break;
            }
        }
    }

    pub(crate) fn after_ring_draw(&mut self) {
        let p = self.active;
        if self.player(p).lost {
            return;
        }
        let i = p.0 as usize;
        let Some(src) = self.party_guide(p) else {
            return;
        };
        let opponents: Vec<_> = (0..self.players.len())
            .map(|j| PlayerId(j as u8))
            .filter(|&other| !self.player(other).lost && self.is_opponent(p, other))
            .collect();
        if self.seat.party.rings.seats[i].tempted {
            self.lose_life(p, 4);
            let cost = ManaCost {
                generic: 2,
                ..Default::default()
            };
            if let Some(pay) = self.plan_payment(p, &cost, &[]) {
                if self.mid_yes(p, src) {
                    self.pay_mana(p, &cost, &pay);
                    let seat = &mut self.seat.party.rings.seats[i];
                    seat.tempted = false;
                    seat.recovered = Some(self.turn);
                    for q in opponents {
                        self.draw_cards(q, 1);
                    }
                }
            }
            return;
        }
        if self.seat.party.rings.seats[i].recovered == Some(self.turn) {
            return;
        }
        let Some(k) = self.ring_pick(p, src) else {
            return;
        };
        self.seat.party.rings.tracks[k] += 1;
        match k {
            0 => {
                self.draw_cards(p, 1);
            }
            1 => self.ring_token(src, p, TREASURE, true),
            2 => self.ring_token(src, p, RIDER, false),
            _ => {
                let cards: Vec<_> = self
                    .permanents_of(p)
                    .into_iter()
                    .filter(|&o| self.is_creature(o))
                    .collect();
                self.seat.party.rings.free.extend(cards);
                for q in opponents {
                    self.ring_token(src, q, WRAITH, false);
                }
            }
        }
        if self.seat.party.rings.tracks[k] == MAX[k] {
            self.seat.party.rings.tracks[k] = 0;
            self.seat.party.rings.seats[i].tempted = true;
        }
    }
}
