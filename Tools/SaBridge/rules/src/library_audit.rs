//! Session-local library observations. Keep them in Game so a speculative AI
//! clone, failed command or rules rollback cannot write to the host's log.
use crate::{Game, ObjectId, PlayerId, Step, Zone};

#[derive(Clone, Debug, Default)]
pub(crate) struct Observations {
    frames: Vec<Snapshot>,
    positions: usize,
    overflow: bool,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub player: PlayerId,
    pub turn: u32,
    pub step: Step,
    pub cause: Option<ObjectId>,
    // Highest index is the top card in the engine. The audit is top-first.
    pub order: Vec<ObjectId>,
    pub before: Option<usize>,
    pub draw: bool,
    pub bottom: bool,
    pub drawn: Option<(ObjectId, Zone)>,
}

impl Game {
    pub fn configure_library(&mut self, physical: bool, audit: bool) {
        self.seat.table.physical_shuffle = physical;
        self.seat.table.library_audit = audit.then(Box::<Observations>::default);
    }

    pub fn library_snapshots(&mut self) -> Option<Vec<Snapshot>> {
        let log = self.seat.table.library_audit.as_mut()?;
        if log.overflow {
            self.seat.table.library_audit = None;
            return None;
        }
        log.positions = 0;
        Some(std::mem::take(&mut log.frames))
    }

    pub(crate) fn observe_library(
        &mut self, player: PlayerId, draw: bool, bottom: bool, before: Option<usize>, drawn: Option<ObjectId>,
    ) -> Option<usize> {
        let log = self.seat.table.library_audit.as_ref()?;
        if log.overflow { return None; }
        let size = self.player(player).library.len();
        if log.frames.len() >= 2048 || log.positions + size > 512 * 1024 {
            self.seat.table.library_audit.as_mut()?.overflow = true;
            return None;
        }
        let event = Snapshot {
            player, turn: self.turn, step: self.step, cause: self.current_cause().map(|c| c.source),
            order: self.player(player).library.iter().rev().copied().collect(),
            before, draw, bottom, drawn: drawn.map(|id| (id, self.obj(id).zone)),
        };
        let log = self.seat.table.library_audit.as_mut()?;
        if let Some(index) = before {
            if draw { log.frames[index].bottom = bottom; }
        }
        log.positions += size;
        log.frames.push(event);
        Some(log.frames.len() - 1)
    }

    // MTGB's ten-pile deal, three packet mashes, then a nonempty cut.
    // The algorithm sees only positions, never card types, mana or opening hands.
    pub(crate) fn shuffle_physical(&mut self, cards: &mut Vec<ObjectId>) {
        let size = cards.len();
        if size < 2 { return; }
        cards.reverse(); // now top first
        let mut tmp = Vec::with_capacity(size);
        for pile in 0..10 {
            tmp.extend((pile..size).step_by(10).rev().map(|i| cards[i]));
        }
        std::mem::swap(cards, &mut tmp);
        for _ in 0..3 {
            let spread = size / 10;
            let split = (size / 2 + self.rng.below((spread * 2 + 1) as u64) as usize - spread).clamp(1, size - 1);
            tmp.clear();
            let (mut left, mut right) = cards.split_at(split);
            if self.rng.below(2) == 1 { std::mem::swap(&mut left, &mut right); }
            while !left.is_empty() && !right.is_empty() {
                let chunk = (1 + self.rng.below(3) as usize).min(left.len());
                tmp.extend_from_slice(&left[..chunk]);
                left = &left[chunk..];
                std::mem::swap(&mut left, &mut right);
            }
            tmp.extend_from_slice(left);
            tmp.extend_from_slice(right);
            std::mem::swap(cards, &mut tmp);
        }
        cards.rotate_left(1 + self.rng.below((size - 1) as u64) as usize);
        cards.reverse();
    }
}
