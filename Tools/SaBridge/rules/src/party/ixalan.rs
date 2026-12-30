//! Race to the Inner Sun. Route occupancy changes on resolution. A chosen
//! blessing is reserved for the entire game, even if its player leaves.
use super::*;
use crate::card::{CardType, CounterKind};
use crate::decision::{Action, AltCast, Decision, Opt, Purpose};
use crate::effects::objects::ObjEffect;
use crate::keywords::CastWindow;
use crate::pipeline::MoveOpts;

pub(super) const NAME: &str = "寻找内阳奇密理";
const MAP: [&str; 9] = [
    "欧拉兹卡",
    "莽霸联盟 · 派出珍宝",
    "暮影军团 · 抓二失二",
    "川流使 · 两个辟邪人鱼",
    "烈阳帝国 · 践踏恐龙",
    "智蕈 · 令永久物牌从坟墓场进场",
    "豹族 · 强化一个生物",
    "欧尔特克 · 复制一个神器",
    "内阳奇密理",
];
const GODS: [&str; 6] = [
    "塔克尊神",
    "阿洛佐兹",
    "巴帕提尊神",
    "安雄理尊神",
    "卡司勒尊神",
    "远古祖神",
];
const RULES:[&str;6]=[
"你派出的生物衍生物数量改为三倍。在你的维持开始时，若你操控至少六十个生物，你赢得此盘游戏。",
"每当你攻击一位手牌数多于你的牌手，该牌手弃两张牌。以此法弃掉的永久物牌在你操控下进战场。每张以此法弃掉的瞬间或法术牌使其拥有者失去4点生命。",
"每当你从手上施放瞬间咒语，它获得弹回。每当你从放逐区施放瞬间，复制之。你可以为复制品选择新的目标。",
"若一个来源将对一位对手造成少于4点伤害，改为造成4点。若一个来源将对一位对手造成至少8点伤害，改为造成两倍伤害。",
"每当你操控的一个生物对牌手造成战斗伤害，你可以展示你牌库顶等量的牌，将其中所有生物牌和地牌横置进场，其余随机置于牌库底。每回合只可如此作一次。",
"每当你磨掉一张非地永久物牌，你可以施放它，且须额外弃一张牌。在你的维持开始时磨八张牌。"];
const TOKENS: [&str; 3] = [
    "c_a_treasure_sac",
    "u_1_1_merfolk_hexproof",
    "g_3_3_dinosaur_trample",
];
const ROUTE: &str = "Party.Route";
const WIN: &str = "Party.Sixty";
const LOOT: &str = "Party.Plunder";
const REBOUND: &str = "Party.Rebound";
const LIFE: &str = "Party.Reveal";
const MILL: &str = "Party.Mill";
const OFFER: &str = "Party.Offer";

#[derive(Clone, Debug, Default)]
struct Path {
    location: usize,
    god: Option<usize>,
    turn: u32,
    spell: u32,
    attacked: Vec<PlayerId>,
    revealed: Option<u32>,
}
impl Path {
    fn can_travel(&self, turn: u32) -> bool {
        self.location != 8
            && self.turn == turn
            && (self.attacked.len() >= 2
                || self.spell
                    >= match self.location {
                        0 => 3,
                        1..=4 => 4,
                        _ => 5,
                    })
    }
    fn current(&mut self, turn: u32) -> &mut Self {
        if self.turn != turn {
            self.turn = turn;
            self.spell = 0;
            self.attacked.clear();
        }
        self
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Ixalan {
    paths: Vec<Path>,
    prompt: &'static str,
    choices: Vec<usize>,
    rebound: Vec<ObjectId>,
    cast: Option<ObjectId>,
}

impl Game {
    pub fn install_ixalan(&mut self, tokens: &[(&str, &str)]) -> Result<(), Unsupported> {
        let mut board = CardDef::parse(
            "Name:寻找内阳奇密理\nManaCost:no cost\nTypes:Enchantment\nOracle:寻找内阳奇密理",
        )?;
        board.types = Default::default();
        for key in TOKENS {
            let s = tokens
                .iter()
                .find(|x| x.0 == key)
                .ok_or_else(|| Unsupported(key.into()))?
                .1;
            board
                .tokens
                .insert(key.into(), Arc::new(CardDef::parse(s)?));
        }
        let board = Arc::new(board);
        for i in 0..self.players.len() {
            let id = self.create_card(PlayerId(i as u8), board.clone(), Zone::Command);
            self.seat.party.guides.push(id);
            self.seat.party.points.push(0);
            self.seat.party.ixalan.paths.push(Path::default());
        }
        Ok(())
    }
    pub fn ixalan_enabled(&self) -> bool {
        !self.seat.party.ixalan.paths.is_empty()
    }
    pub fn ixalan_board(&self, id: ObjectId) -> bool {
        self.ixalan_enabled() && self.seat.party.guides.contains(&id)
    }
    fn route(&self, p: PlayerId) -> &Path {
        &self.seat.party.ixalan.paths[p.0 as usize]
    }
    pub fn ixalan_status(&self, p: PlayerId) -> String {
        let path = self.route(p);
        let name = MAP[path.location];
        if let Some(god) = path.god {
            format!("{name} · {}", GODS[god])
        } else {
            name.into()
        }
    }
    pub fn ixalan_rules(&self, p: PlayerId) -> String {
        let mut s="从欧拉兹卡出发。在你的结束步骤开始时，若你本回合施放过法术力值至少为3／4／5的咒语（依所在层而定），或攻击过至少两位对手，前往下一层的空置地点并立即获得奖励。到达内阳奇密理时选择一位未被选取的神，永久获得其祝福。".to_owned();
        if let Some(god) = self.route(p).god {
            s += &format!("\n{} · {}", GODS[god], RULES[god]);
        }
        s
    }
    pub fn ixalan_prompt(&self) -> &'static str {
        self.seat.party.ixalan.prompt
    }
    pub fn ixalan_choices(&self) -> Vec<String> {
        self.seat
            .party
            .ixalan
            .choices
            .iter()
            .map(|&i| {
                if i >= 9 {
                    format!("{} · {}", GODS[i - 9], RULES[i - 9])
                } else {
                    MAP[i].to_owned()
                }
            })
            .collect()
    }
    pub(super) fn ixalan_text(item: &StackItem) -> Option<&'static str> {
        match &item.ability.as_ref()?.nodes.first()?.effect {
            Effect::Seat(s) => {
                if let SeatEffect::Table { op, .. } = &**s {
                    match op.as_str() {
                        ROUTE => Some("深入依夏兰"),
                        WIN => Some("若你操控至少六十个生物，你赢得此盘游戏。"),
                        LOOT => Some(RULES[1]),
                        REBOUND => Some("从手牌施放的瞬间获得弹回。"),
                        LIFE => Some(RULES[4]),
                        MILL => Some("磨八张牌。"),
                        OFFER => Some("可额外弃一张牌施放磨掉的永久物牌。"),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            Effect::Obj(_) => Some("复制从放逐区施放的瞬间。你可以为复制品选择新的目标。"),
            _ => None,
        }
    }
    pub(crate) fn ixalan_tokens(&self, owner: PlayerId, def: &CardDef, n: i32) -> i32 {
        if self.ixalan_enabled()
            && self.route(owner).god == Some(0)
            && def.types.has(CardType::Creature)
        {
            n.saturating_mul(3)
        } else {
            n
        }
    }
    pub(crate) fn ixalan_damage(&self, t: Target, n: i32) -> i32 {
        if self.ixalan_enabled() {
            if let Target::Player(p) = t {
                if self
                    .opponents(p)
                    .into_iter()
                    .any(|q| self.route(q).god == Some(3))
                {
                    return match n {
                        1..=3 => 4,
                        8.. => n.saturating_mul(2),
                        _ => n,
                    };
                }
            }
        }
        n
    }
    pub fn ixalan_offer(&self, id: ObjectId) -> bool {
        self.seat.party.ixalan.cast == Some(id) && self.cast_window().is_some_and(|w| w.card == id)
    }
    pub fn ixalan_returns(&self, id: ObjectId) -> bool {
        self.ixalan_enabled()
            && self
                .obj(id)
                .moved_from
                .is_some_and(|c| self.ixalan_rebound(c))
    }
    pub(crate) fn ixalan_rebound(&self, id: ObjectId) -> bool {
        self.seat.party.ixalan.rebound.contains(&id)
    }
    fn sixty(&self, p: PlayerId) -> bool {
        self.battlefield
            .iter()
            .filter(|&&id| self.obj(id).controller == p && self.is_creature(id))
            .take(60)
            .count()
            == 60
    }
    pub(super) fn observe_ixalan(&mut self, event: &Event) {
        match *event {
            Event::StepBegan {
                active,
                step: Step::End,
                ..
            } if self.route(active).can_travel(self.turn) => {
                self.party_trigger(
                    self.party_guide(active).unwrap(),
                    operation(ROUTE),
                    Default::default(),
                );
            }
            Event::StepBegan {
                active,
                step: Step::Upkeep,
                ..
            } => {
                let src = self.party_guide(active).unwrap();
                match self.route(active).god {
                    Some(0) if self.sixty(active) => {
                        self.party_trigger(src, operation(WIN), Default::default())
                    }
                    Some(5) => self.party_trigger(src, operation(MILL), Default::default()),
                    _ => {}
                }
            }
            Event::SpellCast {
                player: p, card, ..
            } => {
                let n = self.mana_value_of(card) as u32;
                let path = self.seat.party.ixalan.paths[p.0 as usize].current(self.turn);
                path.spell = path.spell.max(n);
                if path.god == Some(2) && self.chars(card).is(CardType::Instant) {
                    let src = self.party_guide(p).unwrap();
                    let ctx = TriggerCtx {
                        card: Some(card),
                        player: Some(p),
                        ..Default::default()
                    };
                    match self.obj(card).ext.cast_from {
                        Some(Zone::Hand) => self.party_trigger(src, operation(REBOUND), ctx),
                        Some(Zone::Exile) => self.party_trigger(
                            src,
                            Effect::Obj(Box::new(ObjEffect::CopySpell {
                                who: Who::Defined(Defined::TriggeredCard),
                                amount: Amount::Fixed(1),
                                new_targets: true,
                                controller: None,
                                spec: Default::default(),
                            })),
                            ctx,
                        ),
                        _ => {}
                    }
                }
            }
            Event::AttackersDeclared { ref attackers } => {
                let mut seen = Vec::new();
                for &(id, t) in attackers {
                    let Target::Player(q) = t else { continue };
                    let p = self.obj(id).controller;
                    if seen.contains(&(p, q)) {
                        continue;
                    }
                    seen.push((p, q));
                    let path = self.seat.party.ixalan.paths[p.0 as usize].current(self.turn);
                    if !path.attacked.contains(&q) {
                        path.attacked.push(q);
                    }
                    if path.god == Some(1) && self.player(q).hand.len() > self.player(p).hand.len()
                    {
                        self.party_trigger(
                            self.party_guide(p).unwrap(),
                            operation(LOOT),
                            TriggerCtx {
                                player: Some(q),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            Event::Damage {
                source,
                target: Target::Player(_),
                amount,
                combat: true,
            } if amount > 0 => {
                let p = self.obj(source).controller;
                if self.route(p).god == Some(4) && self.is_creature(source) {
                    self.party_trigger(
                        self.party_guide(p).unwrap(),
                        operation(LIFE),
                        TriggerCtx {
                            amount,
                            ..Default::default()
                        },
                    );
                }
            }
            Event::MillBatch {
                player: p,
                ref cards,
            } if self.route(p).god == Some(5) => {
                for &id in cards {
                    let t = &self.obj(id).def.types;
                    if t.is_permanent() && !t.has(CardType::Land) {
                        self.party_trigger(
                            self.party_guide(p).unwrap(),
                            operation(OFFER),
                            TriggerCtx {
                                card: Some(id),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn route_select(
        &mut self,
        p: PlayerId,
        src: ObjectId,
        choices: Vec<usize>,
        msg: &'static str,
    ) -> Option<usize> {
        if choices.len() <= 1 {
            return choices.first().copied();
        }
        self.seat.party.ixalan.prompt = msg;
        let options = (0..choices.len()).map(Opt::Mode).collect();
        self.seat.party.ixalan.choices = choices;
        let Action::PickOptions { picks } = self.mid_ask(Decision::PickOptions {
            player: p,
            source: Some(src),
            purpose: Purpose::ChooseEffect,
            options,
            min: 1,
            max: 1,
        })?
        else {
            return None;
        };
        self.seat.party.ixalan.prompt = "";
        let choices = std::mem::take(&mut self.seat.party.ixalan.choices);
        Some(choices[picks[0]])
    }
    fn route_card(
        &mut self,
        p: PlayerId,
        src: ObjectId,
        options: Vec<ObjectId>,
        msg: &'static str,
    ) -> Option<ObjectId> {
        if options.is_empty() {
            return None;
        }
        self.seat.party.ixalan.prompt = msg;
        let Action::PickCards { cards } = self.mid_ask(Decision::PickCards {
            player: p,
            source: Some(src),
            purpose: Purpose::ChooseCard,
            options,
            min: 1,
            max: 1,
        })?
        else {
            return None;
        };
        self.seat.party.ixalan.prompt = "";
        cards.first().copied()
    }
    fn travel(&mut self, p: PlayerId, src: ObjectId) {
        let path = self.route(p);
        if !path.can_travel(self.turn) {
            return;
        }
        let range = match path.location {
            0 => 1..=4,
            1..=4 => 5..=7,
            _ => 8..=8,
        };
        let open = range
            .filter(|&k| {
                k == 8
                    || self
                        .alive()
                        .into_iter()
                        .all(|q| self.route(q).location != k)
            })
            .collect();
        let Some(n) = self.route_select(p, src, open, "前往未被占用的地点") else {
            return;
        };
        self.seat.party.ixalan.paths[p.0 as usize].location = n;
        match n {
            1 | 3 | 4 => {
                let key = TOKENS[match n {
                    1 => 0,
                    3 => 1,
                    _ => 2,
                }];
                let def = self.obj(src).def.tokens[key].clone();
                let count = self.token_count(p, &def, if n == 3 { 2 } else { 1 });
                let batch = self.begin_token_batch();
                for _ in 0..count {
                    if self.create_token(p, def.clone(), false).is_none() {
                        break;
                    }
                }
                self.end_token_batch(batch);
            }
            2 => {
                self.draw_cards(p, 2);
                self.lose_life(p, 2);
            }
            5 => {
                let cards = self
                    .player(p)
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&id| self.obj(id).def.types.is_permanent())
                    .collect();
                if let Some(id) = self.route_card(p, src, cards, "选择一张永久物牌放进战场")
                {
                    self.move_object(
                        id,
                        Zone::Battlefield,
                        MoveOpts {
                            controller: Some(p),
                            ..Default::default()
                        },
                    );
                }
            }
            6 => {
                let cards = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| self.obj(id).controller == p && self.is_creature(id))
                    .collect();
                if let Some(id) = self.route_card(
                    p,
                    src,
                    cards,
                    "选择一个生物放置四个+1/+1指示物、一个先攻指示物和一个践踏指示物",
                ) {
                    self.add_counters(id, CounterKind::P1P1, 4);
                    self.add_counters(id, CounterKind::Named("FIRST STRIKE".into()), 1);
                    self.add_counters(id, CounterKind::Named("TRAMPLE".into()), 1);
                }
            }
            7 => {
                let cards = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| {
                        self.obj(id).controller == p && self.chars(id).is(CardType::Artifact)
                    })
                    .collect();
                if let Some(id) = self.route_card(p, src, cards, "选择一个要复制的神器") {
                    let def = self.copiable(id, &Default::default());
                    let count = self.token_count(p, &def, 1);
                    for _ in 0..count {
                        let Some(t) = self.create_token_copy(p, def.clone(), false, src) else {
                            break;
                        };
                        self.kw.copied_permanent.insert(t, id);
                    }
                }
            }
            8 => {
                let free = (0..6)
                    .filter(|&n| {
                        self.seat
                            .party
                            .ixalan
                            .paths
                            .iter()
                            .all(|s| s.god != Some(n))
                    })
                    .map(|n| n + 9)
                    .collect();
                if let Some(chosen) = self.route_select(p, src, free, "选择尚未有人选取的神")
                {
                    self.seat.party.ixalan.paths[p.0 as usize].god = Some(chosen - 9);
                }
            }
            _ => unreachable!(),
        }
    }
    pub(super) fn resolve_ixalan(&mut self, op: &str, item: &StackItem) {
        let p = item.controller;
        let src = item.source;
        if self.player(p).lost {
            return;
        }
        match op {
            ROUTE => self.travel(p, src),
            WIN if self.sixty(p) => self.party_win(p, src),
            REBOUND => {
                if let Some(card) = item.ctx.card.filter(|&id| self.obj(id).zone == Zone::Stack) {
                    self.seat.party.ixalan.rebound.push(card);
                }
            }
            LOOT => {
                let Some(q) = item.ctx.player.filter(|&q| !self.player(q).lost) else {
                    return;
                };
                let options = self.player(q).hand.clone();
                let n = options.len().min(2);
                if n == 0 {
                    return;
                }
                self.seat.party.ixalan.prompt = "选择两张手牌弃掉";
                let Some(Action::PickCards { cards }) = self.mid_ask(Decision::PickCards {
                    player: q,
                    source: Some(src),
                    purpose: Purpose::ChooseCard,
                    options,
                    min: n,
                    max: n,
                }) else {
                    return;
                };
                self.seat.party.ixalan.prompt = "";
                let mut lost = Vec::new();
                for id in cards {
                    let start = self.events.len();
                    self.discard_card(q, id);
                    if let Some(next) = self.events[start..].iter().find_map(|e| match e {
                        Event::Discarded { card, player }
                            if *player == q && self.obj(*card).moved_from == Some(id) =>
                        {
                            Some(*card)
                        }
                        _ => None,
                    }) {
                        lost.push(next);
                    }
                }
                for id in lost {
                    let o = self.obj(id);
                    if o.def.types.has(CardType::Instant) || o.def.types.has(CardType::Sorcery) {
                        self.lose_life(o.owner, 4);
                    } else if o.def.types.is_permanent() && o.zone == Zone::Graveyard {
                        self.move_object(
                            id,
                            Zone::Battlefield,
                            MoveOpts {
                                controller: Some(p),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            LIFE if self.route(p).revealed != Some(self.turn) => {
                self.seat.party.ixalan.prompt = "展示牌库顶的牌？本回合只可如此作一次。";
                let Some(a) = self.mid_ask(Decision::yes_no(p, src)) else {
                    return;
                };
                self.seat.party.ixalan.prompt = "";
                if a != Action::yes(true) {
                    return;
                }
                self.seat.party.ixalan.paths[p.0 as usize].revealed = Some(self.turn);
                let cards: Vec<_> = self
                    .player(p)
                    .library
                    .iter()
                    .rev()
                    .take(item.ctx.amount.max(0) as usize)
                    .copied()
                    .collect();
                if cards.is_empty() {
                    return;
                }
                self.emit(Event::Revealed {
                    player: p,
                    cards: cards.clone(),
                });
                let mut bottom = Vec::new();
                for id in cards {
                    let c = &self.obj(id).def.types;
                    if c.has(CardType::Creature) || c.has(CardType::Land) {
                        self.move_object(
                            id,
                            Zone::Battlefield,
                            MoveOpts {
                                controller: Some(p),
                                tapped: true,
                                ..Default::default()
                            },
                        );
                    } else {
                        bottom.push(id);
                    }
                }
                self.rng.shuffle(&mut bottom);
                let lib = &mut self.player_mut(p).library;
                bottom.retain(|id| lib.contains(id));
                lib.retain(|id| !bottom.contains(id));
                lib.splice(0..0, bottom);
            }
            MILL => {
                let n = self.trx_mill_amount(p, 8).max(0) as usize;
                let top: Vec<_> = self
                    .player(p)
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
            }
            OFFER => {
                if let Some(id) = item.ctx.card.filter(|&id| {
                    self.obj(id).zone == Zone::Graveyard && !self.obj(id).def.ext.no_mana_cost
                }) {
                    self.seat.party.ixalan.cast = Some(id);
                    self.open_cast_window(CastWindow {
                        card: id,
                        player: p,
                        alt: AltCast::Free,
                        decline_to: None,
                        face: None,
                    });
                }
            }
            _ => {}
        }
    }
}
