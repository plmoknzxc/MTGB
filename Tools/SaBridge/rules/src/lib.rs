// Compile the locked engine and the reviewed MTGB corrections in one crate.
include!(concat!(env!("OUT_DIR"), "/src/lib.rs"));

/// An immutable command-zone effect per seat, with the same timing, cost and
/// per-turn accounting as other SA permissions and mana abilities.
impl Game {
    pub fn install_draft_emblem(&mut self, player: PlayerId) -> Result<(), Unsupported> {
        let mut def = CardDef::parse(concat!(
            "Name:全知全能徽记\nManaCost:no cost\nTypes:Enchantment\n",
            "S:Mode$ Continuous | Affected$ Card.nonLand+YouOwn | AffectedZone$ Hand | MayPlay$ True | MayPlayWithoutManaCost$ True | Description$ 你可以从手上施放咒语，且不支付其法术力费用。\n",
            "A:AB$ Mana | Cost$ 0 | Produced$ W U B R G | ActivationLimit$ 1 | SpellDescription$ 加{W}{U}{B}{R}{G}。每回合只能启动一次。\n",
            "Oracle:你可以从手上施放咒语，且不支付其法术力费用。\n"
        ))?;
        def.types = Default::default();
        def.mana_abilities[0].ext.zone = Some(Zone::Command);
        let id = self.create_card(player, std::sync::Arc::new(def), Zone::Command);
        self.mem.command.push(id);
        self.mem.effects.insert(id, crate::memory::EffectObj {
            host: id, until: vec![], exile_on_moved: None, forget_on_moved: None, follow_moves: false,
        });
        self.refresh();
        Ok(())
    }
}

impl Game {
    /// Training rooms preserve order for the initial deal and all later
    /// shuffles. Other random decisions and non-library decks remain random.
    pub fn preserve_library_order(&mut self) {
        self.seat.table.preserve_order = true;
    }
}

pub mod library_audit;
mod party;
pub use party::PIZZA_FACE;

// Constructors needed by native campaign abilities. Keep the resolver private.
pub mod campaign_objects {
    pub use crate::effects::objects::{CloneOpts, ObjEffect, Play, PlayFrom};
}
