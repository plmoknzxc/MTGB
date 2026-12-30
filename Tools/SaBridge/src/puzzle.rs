//! The editor has already constructed both boards. No game actions are replayed
//! to put cards into their initial zones, and no puzzle text is executed.
use super::{
    catalog_db, needs_card_library, prepare_stickers, sticker_sheets, table_live, Printings, INDEX,
};
use mtg_engine::card::{CardType, CounterKind};
use mtg_engine::{Decision, Game, ObjectId, PlayerId, Step, Target, Zone};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Puzzle {
    life: [i32; 2],
    first_player: u8,
    phase: String,
    turns: u32,
    survive: bool,
    rows: Vec<Row>,
    goal: Option<Goal>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Row {
    printing: String,
    seat: u8,
    zone: String,
    count: usize,
    entry: usize,
    batch: usize,
    first_id: usize,
    target: usize,
    enchant_player: u8,
    tapped: bool,
    sick: bool,
    damage: i32,
    plus: i32,
    counter: String,
    amount: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Goal {
    mode: String,
    check_at: String,
    conditions: Vec<Condition>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Condition {
    metric: String,
    player: String,
    op: String,
    value: i32,
    zone: String,
    name: String,
    card_type: String,
}

fn zone(s: &str) -> Option<Zone> {
    Some(match s {
        "battlefield" => Zone::Battlefield,
        "hand" => Zone::Hand,
        "library" => Zone::Library,
        "graveyard" => Zone::Graveyard,
        "exile" => Zone::Exile,
        _ => return None,
    })
}

fn kind(s: &str) -> Option<CardType> {
    use CardType::*;
    Some(match s {
        "Creature" => Creature,
        "Artifact" => Artifact,
        "Enchantment" => Enchantment,
        "Land" => Land,
        "Planeswalker" => Planeswalker,
        "Battle" => Battle,
        "Instant" => Instant,
        "Sorcery" => Sorcery,
        "Kindred" => Kindred,
        _ => return None,
    })
}

impl Condition {
    fn valid(&self) -> bool {
        self.value >= 0
            && matches!(self.player.as_str(), "you" | "opponent")
            && matches!(self.op.as_str(), "exactly" | "atMost" | "atLeast")
            && match self.metric.as_str() {
                "life" | "damageTakenThisTurn" => {
                    self.zone.is_empty() && self.card_type.is_empty() && self.name.is_empty()
                }
                "cardCount" => {
                    zone(&self.zone).is_some()
                        && (self.card_type.is_empty() || kind(&self.card_type).is_some())
                }
                _ => false,
            }
    }

    fn met(&self, g: &Game) -> bool {
        let p = PlayerId(if self.player == "you" { 0 } else { 1 });
        let player = g.player(p);
        let actual = match self.metric.as_str() {
            "life" => i64::from(player.life),
            "damageTakenThisTurn" => g
                .track
                .damage
                .iter()
                .filter(|(_, t, _, _)| *t == Target::Player(p))
                .map(|(_, _, n, _)| i64::from(*n))
                .sum(),
            "cardCount" => {
                let in_play = self.zone == "battlefield";
                let cards = match self.zone.as_str() {
                    "battlefield" => &g.battlefield,
                    "hand" => &player.hand,
                    "library" => &player.library,
                    "graveyard" => &player.graveyard,
                    "exile" => &player.exile,
                    _ => return false,
                };
                let ty = kind(&self.card_type);
                cards
                    .iter()
                    .filter(|&&id| {
                        if in_play && g.obj(id).controller != p {
                            return false;
                        }
                        let c = g.characteristics(id);
                        (self.name.is_empty() || c.name == self.name)
                            && ty.is_none_or(|t| c.types.has(t))
                    })
                    .count() as i64
            }
            _ => return false,
        };
        let expected = i64::from(self.value);
        match self.op.as_str() {
            "atMost" => actual <= expected,
            "atLeast" => actual >= expected,
            "exactly" => actual == expected,
            _ => false,
        }
    }
}

impl Puzzle {
    fn timing(&self) -> &str {
        self.goal
            .as_ref()
            .map_or(if self.survive { "survive" } else { "win" }, |q| {
                q.check_at.as_str()
            })
    }
    fn fulfilled(&self, g: &Game) -> bool {
        self.goal.as_ref().is_none_or(|obj| {
            if obj.mode == "all" {
                obj.conditions.iter().all(|c| c.met(g))
            } else {
                obj.conditions.iter().any(|c| c.met(g))
            }
        })
    }

    pub(crate) fn outcome(&self, g: &Game, pending: &Decision) -> Option<PlayerId> {
        match pending {
            Decision::GameOver { winners } => {
                Some(if winners.contains(&PlayerId(0)) && self.fulfilled(g) {
                    PlayerId(0)
                } else {
                    PlayerId(1)
                })
            }
            Decision::Priority { .. } if self.timing() == "state" && self.fulfilled(g) => {
                Some(PlayerId(0))
            }
            _ => None,
        }
    }

    pub(crate) fn open(&self, seed: u64, first: u8) -> Result<(Game, Printings), String> {
        if self.first_player != first
            || !(1..=2).contains(&first)
            || !(1..=30).contains(&self.turns)
            || self.life.iter().any(|v| !(1..=200).contains(v))
            || self.rows.is_empty()
            || self.rows.len() > 500
        {
            return Err("无效的残局设置".into());
        }
        if let Some(o) = &self.goal {
            if !matches!(o.mode.as_str(), "all" | "any")
                || !matches!(self.timing(), "state" | "win" | "survive")
                || !(1..=32).contains(&o.conditions.len())
                || !o.conditions.iter().all(Condition::valid)
            {
                return Err("无效的残局目标".into());
            }
        }
        let step = match self.phase.as_str() {
            "MAIN1" => Step::Main1,
            "MAIN2" => Step::Main2,
            "COMBAT_BEGIN" => Step::BeginCombat,
            "END_OF_TURN" => Step::End,
            _ => return Err("不支持的残局阶段".into()),
        };
        let mut db = catalog_db(&[]);
        let mut g = Game::new(2, seed);
        let mut ids = Printings::default();
        let mut registry = BTreeMap::<usize, ObjectId>::new();
        let mut attach = Vec::new();
        let mut players = Vec::new();
        let mut timestamps = BTreeMap::new();
        let mut pool = false;
        let mut stickers = false;
        let mut names = false;
        let mut total = 0;
        for (p, life) in g.players.iter_mut().zip(self.life) {
            p.life = life;
        }
        let mut rows = self.rows.iter().collect::<Vec<_>>();
        // Stable order preserves hand order, timestamps and the puzzle editor's entry order.
        rows.sort_by_key(|r| r.entry);
        for r in rows {
            let area = zone(&r.zone).ok_or("未知残局区域")?;
            if !(1..=2).contains(&r.seat)
                || !(1..=100).contains(&r.count)
                || total + r.count > 500
                || r.entry > 500
                || r.first_id > 500
                || r.target > 500
                || r.enchant_player > 2
                || [r.damage, r.plus, r.amount]
                    .iter()
                    .any(|v| !(0..=99).contains(v))
                || r.target > 0 && r.enchant_player > 0
                || !matches!(r.counter.as_str(), "" | "LOYALTY" | "DEFENSE" | "LORE")
                || (area != Zone::Battlefield
                    && (r.tapped
                        || r.sick
                        || r.damage + r.plus > 0
                        || !r.counter.is_empty()
                        || r.first_id + r.target > 0
                        || r.enchant_player > 0))
            {
                return Err("无效的残局牌状态".into());
            }
            total += r.count;
            let (&key, &name) = INDEX
                .get_key_value(r.printing.as_str())
                .ok_or("未接入的残局印刷")?;
            let mut def = table_live::physical(&mut db, key, name)?;
            names |= matches!(name, "Pithing Needle" | "Look at Me, I'm the DCI");
            pool |= needs_card_library(name);
            stickers |= prepare_stickers(name, &mut def)?;
            for copy in 0..r.count {
                let id = g.create_card(PlayerId(r.seat - 1), def.clone(), area);
                ids.cards.insert(id, key);
                if area != Zone::Battlefield {
                    continue;
                }
                if r.first_id == 0 || registry.insert(r.first_id + copy, id).is_some() {
                    return Err("残局编号冲突".into());
                }
                let obj = Arc::make_mut(&mut g.objects[id.index()]);
                if r.batch != 0 {
                    obj.timestamp = *timestamps.entry(r.batch).or_insert(obj.timestamp);
                }
                obj.tapped = r.tapped;
                obj.controlled_since = u32::from(r.sick);
                obj.damage = r.damage;
                if r.plus > 0 {
                    obj.counters.insert(CounterKind::P1P1, r.plus);
                }
                if !r.counter.is_empty() {
                    let k = CounterKind::Named(r.counter.clone());
                    if r.amount > 0 {
                        obj.counters.insert(k, r.amount);
                    } else {
                        obj.counters.remove(&k);
                    }
                }
                if r.target != 0 {
                    attach.push((id, r.target));
                }
                if r.enchant_player != 0 {
                    let player = PlayerId(r.enchant_player - 1);
                    players.push((id, player));
                    g.seat.curses.insert(id, player);
                }
            }
        }
        for &(id, target) in &attach {
            let host = *registry.get(&target).ok_or("缺少残局结附对象")?;
            if host == id {
                return Err("残局不能结附自身".into());
            }
            Arc::make_mut(&mut g.objects[id.index()]).attached_to = Some(host);
        }
        for p in &mut g.players {
            p.library.reverse();
        }
        if names {
            super::install_names(&mut g);
        }
        if pool {
            g.set_card_library(Arc::new(mtg_engine::db::CardLibrary::new(db)));
        }
        if stickers {
            let sheets = sticker_sheets()?;
            for i in 0..2 {
                g.set_sticker_sheets(PlayerId(i), sheets.clone());
            }
        }
        g.start_puzzle(
            PlayerId(first - 1),
            step,
            self.turns,
            self.timing() == "survive",
        );
        // Invalid attachments may have been removed by state-based actions. The existing
        // editor needs to identify the original card instead of showing a changed puzzle.
        for (id, target) in attach {
            if !g.is_on_battlefield(id) || g.obj(id).attached_to != registry.get(&target).copied() {
                return Err(format!("attachment:{}", g.obj(id).def.name));
            }
        }
        for (id, player) in players {
            if !g.is_on_battlefield(id) || g.seat.curses.get(&id) != Some(&player) {
                return Err(format!("attachment:{}", g.obj(id).def.name));
            }
        }
        Ok((g, ids))
    }
}
