//! Nauctis. Region changes are permanent for the seat. The next-spell
//! grant follows a specific stack object, never all creatures with its name.
use super::*;

const BAIT: &str = "Party.Bait";
const DIVE: &str = "Party.Dive";
const SHARK: &str = "r_3_3_shark";

#[derive(Debug, Default, Clone)]
pub(super) struct Marine {
    grand: bool,
    last_main: Option<u32>,
    waiting: Option<u32>,
    granted: Vec<ObjectId>,
    dives: Vec<(ObjectId, ObjectId)>,
}

impl Game {
    pub fn install_nauctis(&mut self, shark: &str) -> Result<(), Unsupported> {
        let mut guide =
            CardDef::parse("Name:广袤海域\nManaCost:no cost\nTypes:Enchantment\nOracle:落坟20")?;
        guide.types = Default::default();
        guide
            .tokens
            .insert(SHARK.into(), Arc::new(CardDef::parse(shark)?));
        let guide = Arc::new(guide);
        for i in 0..self.players.len() {
            let id = self.create_card(PlayerId(i as u8), guide.clone(), Zone::Command);
            self.seat.party.guides.push(id);
            self.seat.party.marine.push(Marine::default());
        }
        Ok(())
    }

    pub fn nauctis_enabled(&self) -> bool {
        !self.seat.party.marine.is_empty()
    }

    pub(super) fn region_name(&self, p: PlayerId) -> &'static str {
        if self.seat.party.marine[p.0 as usize].grand {
            "雄伟大洋"
        } else {
            "广袤海域"
        }
    }

    pub fn dive_markers(&self, p: PlayerId) -> impl Iterator<Item = ObjectId> + '_ {
        self.seat
            .party
            .marine
            .get(p.0 as usize)
            .into_iter()
            .flat_map(|r| r.dives.iter().map(|&(_, id)| id))
    }

    pub(crate) fn diving(&self, id: ObjectId) -> bool {
        self.seat
            .party
            .marine
            .iter()
            .any(|r| r.dives.iter().any(|&(card, _)| card == id))
    }

    pub fn marine_granted(&self, id: ObjectId) -> bool {
        self.seat
            .party
            .marine
            .iter()
            .any(|r| r.granted.contains(&id))
    }

    pub(super) fn observe_marine(&mut self, event: &Event) {
        match *event {
            Event::ZoneChanged {
                from, to, to_zone, ..
            } => {
                for r in &mut self.seat.party.marine {
                    r.dives.retain(|&(card, _)| card != from);
                    if r.granted.contains(&from)
                        && to_zone == Zone::Battlefield
                        && !r.granted.contains(&to)
                    {
                        r.granted.push(to);
                    }
                    r.granted.retain(|&c| c != from);
                }
                if to_zone == Zone::Graveyard {
                    for i in 0..self.players.len() {
                        if !self.seat.party.marine[i].grand
                            && self.players[i]
                                .graveyard
                                .iter()
                                .filter(|&&id| self.obj(id).def.types.is_permanent())
                                .take(20)
                                .count()
                                >= 20
                        {
                            self.seat.party.marine[i].grand = true;
                        }
                    }
                }
            }
            Event::StepBegan {
                active,
                turn,
                step: Step::Main1,
            } => {
                let r = &mut self.seat.party.marine[active.0 as usize];
                if r.grand && r.last_main != Some(turn) {
                    r.last_main = Some(turn);
                    if let Some(src) = self.party_guide(active) {
                        self.party_trigger(src, operation(BAIT), Default::default());
                    }
                }
            }
            Event::SpellCast { player, card, .. }
                if self.chars(card).types.has(crate::card::CardType::Creature) =>
            {
                let r = &mut self.seat.party.marine[player.0 as usize];
                if r.waiting == Some(self.turn) {
                    r.waiting = None;
                    r.granted.push(card);
                    self.obj_mut(card).ext.devour_granted = Some(3);
                }
            }
            Event::Damage {
                source,
                amount,
                combat: true,
                ..
            } if amount > 0
                && self.diving(source)
                && self
                    .combat
                    .as_ref()
                    .is_some_and(|c| c.attackers.iter().any(|&(a, _)| a == source)) =>
            {
                for r in &mut self.seat.party.marine {
                    r.dives.retain(|&(c, _)| c != source);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn marine_entered(&mut self, id: ObjectId) {
        let Some(from) = self.obj(id).moved_from else {
            return;
        };
        let Some(i) = self
            .seat
            .party
            .marine
            .iter()
            .position(|r| r.granted.contains(&from) || r.granted.contains(&id))
        else {
            return;
        };
        if !self.seat.party.marine[i].granted.contains(&id) {
            self.seat.party.marine[i].granted.push(id);
        }
        if self
            .memory(id)
            .is_some_and(|m| m.stored.get("Devoured").copied().unwrap_or(0) > 0)
        {
            self.party_trigger(id, operation(DIVE), Default::default());
        }
    }

    pub(super) fn marine_text(op: &str) -> Option<&'static str> {
        match op {
            DIVE => Some("当此生物进场时，若它吞噬过生物，则它深潜。"),
            BAIT => Some("撒饵诱鱼"),
            _ => None,
        }
    }

    pub(super) fn marine_resolve(&mut self, op: &str, item: &StackItem) {
        let p = item.controller;
        let i = p.0 as usize;
        match op {
            BAIT => {
                self.table_make_tokens(item.source, SHARK, 1);
                self.seat.party.marine[i].waiting = Some(self.turn);
            }
            DIVE if self.is_on_battlefield(item.source) && !self.diving(item.source) => {
                let mut marker =
                    CardDef::parse("Name:深潜\nManaCost:no cost\nTypes:Enchantment\nOracle:深潜")
                        .expect("dive marker");
                marker.types = Default::default();
                let id = self.create_card(p, Arc::new(marker), Zone::Command);
                self.seat.party.marine[i].dives.push((item.source, id));
            }
            _ => {}
        }
    }
}
