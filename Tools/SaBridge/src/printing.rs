// The worker and its per-family integration tests use the same generated records.
#[derive(Clone, Copy)]
pub struct TokenSpec {
    pub child: Option<&'static TokenSpec>,
    pub key: &'static str,
    pub script: &'static str,
    pub zh: &'static str,
    pub colors: u8,
    pub keywords: &'static str,
    pub rule: &'static str,
}

#[derive(Clone, Copy)]
pub enum Activation {
    Equip,
    ExileGraveyard,
    Regenerate,
    Peek(usize),
    Draw(usize),
    GainLife(usize),
    Mill(usize),
    DealDamage(usize),
}

#[derive(Clone, Copy)]
pub struct ActivatedSpec {
    pub effect: Activation,
    pub sacrifices_source: bool,
    pub choose_sacrifice: bool,
    pub cost: &'static str,
    pub text: &'static str,
}

#[derive(Clone, Copy)]
pub struct PumpSpec {
    pub text: &'static str,
    pub targeted: bool,
    pub delta: [i32; 2],
    pub cost: &'static str,
    pub attack: bool,
}

#[derive(Clone, Copy)]
pub struct ModalLand {
    pub name: &'static str,
    pub zh: &'static str,
    pub front_land: bool,
    pub life: u8,
}

impl ModalLand {
    // For a spell/land SA's only PlayLand action uses back=false. The flag
    // disambiguates two lands only. A cast always uses the spell on the front.
    pub fn back_for(self, action: &mtg_engine::Action) -> bool {
        matches!(action, mtg_engine::Action::PlayLand { back, .. } if *back || !self.front_land)
    }
    pub fn both_legal(self, actions: &[mtg_engine::Action]) -> bool {
        actions.iter().any(|a| self.back_for(a)) && actions.iter().any(|a| !self.back_for(a))
    }
}

#[derive(Clone, Copy)]
pub struct Chain {
    pub trigger_texts: &'static [(&'static str, &'static str)],
    pub cost: &'static str,
    pub event: &'static str,
    pub target: &'static str,
    pub ops: &'static [(&'static str, i32, i32)],
}

pub struct Printing {
    pub chain: Option<Chain>,
    /// Localized attachment effect and whether it benefits the host.
    pub aura: Option<(&'static str, bool)>,
    pub damage: &'static str,
    pub activation: Option<ActivatedSpec>,
    pub modal: Option<ModalLand>,
    pub removal: &'static str,
    pub pump: Option<PumpSpec>,
    pub token: Option<TokenSpec>,
    pub name: &'static str,
    pub zh: &'static str,
    pub script: &'static str,
    pub draw_activation: Option<(&'static str, usize)>,
    pub mana_risk: Option<ManaRisk>,
    pub payment: &'static str,
    pub alternate: bool,
    pub copy_rules: &'static str,
    pub target_text: &'static str,
    pub self_trigger: &'static str,
}
impl Printing {
    pub fn entry_search(&self) -> Option<&'static str> {
        (!self.self_trigger.is_empty()
            && self.script.contains(
                "\nSVar:TrigSearch:DB$ ChangeZone | Origin$ Library | Destination$ Hand | ",
            ))
        .then_some(self.self_trigger)
    }

    pub fn returns_land(&self) -> bool {
        self.script.contains("\nTypes:Land\n")
            && self.script.contains("\nSVar:TrigBounce:DB$ ChangeZone ")
            && self.script.contains("ChangeType$ Land.YouCtrl")
    }

    /// Specialized faces have separate abilities and are tested after conversion.
    pub fn before_specialization(&self) -> &'static str {
        self.script.split_once("\nAlternateMode:Specialize").map_or(self.script, |(front,_)|front)
    }

    pub fn face_script(&self, back: bool) -> &'static str {
        match self.script.split_once("\nALTERNATE\n") {
            Some((_, land)) if back => land,
            Some((front, _)) => front,
            None => self.script,
        }
    }
}
#[derive(Clone, Copy)]
pub enum ManaRisk {
    PayLife,
    PayLifeModes(&'static [usize]),
    LoseUnlessBlessed { ability: usize },
    Damage { ability: usize, amount: i32 },
}
impl ManaRisk {
    /// Source-wide loss is an upper bound. A particular activation may be free.
    pub fn for_ability(self, index: usize) -> Option<Self> {
        match self {
            Self::PayLifeModes(indices) => indices.contains(&index).then_some(Self::PayLife),
            Self::Damage { ability, .. } | Self::LoseUnlessBlessed { ability } if ability != index => None,
            risk => Some(risk),
        }
    }
    pub fn loss(self) -> i32 {
        match self {
            Self::PayLife | Self::PayLifeModes(_) | Self::LoseUnlessBlessed { .. } => 1,
            Self::Damage { amount, .. } => amount,
        }
    }
}
pub struct SpecialFace {
    pub rules: &'static str,
    pub base: &'static str,
    pub name: &'static str,
    pub zh: &'static str,
    pub state: &'static str,
    pub script: &'static str,
}
pub static SPECIALIZED: &[SpecialFace] = include!(concat!(env!("MTGB_SA_CARDS"), ".faces"));
pub fn specialized(name:&str)->Option<&'static SpecialFace> {
    SPECIALIZED.iter().find(|s|s.name==name)
}
pub static CARDS: &[Printing] = include!(env!("MTGB_SA_CARDS"));
type LabelTable = &'static [(&'static str, &'static str)];
pub static STICKERS: (LabelTable, LabelTable) =
    include!(concat!(env!("MTGB_SA_CARDS"), ".stickers"));

pub fn sticker_sheets() -> Result<Vec<std::sync::Arc<mtg_engine::CardDef>>, String> {
    static SHEETS: std::sync::LazyLock<Result<Vec<std::sync::Arc<mtg_engine::CardDef>>, String>> =
        std::sync::LazyLock::new(|| {
            // Preserve the main card library's copied-face lookup when the
            // engine replaces its thread-local resolver during DB creation.
            let scripts: Vec<_> = STICKERS.0.iter().map(|&(_, script)| script).collect();
            let mut db = catalog_db(&scripts);
            STICKERS.0.iter().map(|&(name, _)| {
                let def = db.get(name).map_err(|e| format!("{name}: {e}"))?;
                if def.seat.sticker_sheet.len() != 10 {
                    return Err(format!("贴纸页内容不完整 · {name}"));
                }
                Ok(def)
            }).collect()
        });
    (*SHEETS).clone()
}

include!("../entry_support.rs");
include!(concat!(env!("MTGB_SA_CARDS"), ".variants"));
#[path="../variants/materials.rs"]
pub mod variants;

pub fn token_specs() -> impl Iterator<Item = TokenSpec> {
    static EXTRA: std::sync::LazyLock<Vec<TokenSpec>> = std::sync::LazyLock::new(|| {
        let existing: std::collections::HashSet<_> = CARDS.iter().filter_map(|p|p.token)
            .flat_map(|t| std::iter::successors(Some(t), |p|p.child.copied())).map(|t|t.key).collect();
        let clown = TokenSpec {
            child: None, key: "w_1_1_a_clown_robot",
            script: "Name:Clown Robot Token\nManaCost:no cost\nColors:white\nTypes:Artifact Creature Clown Robot\nPT:1/1\nOracle:",
            zh: "小丑机器人", colors: 1, keywords: "", rule: "",
        };
        let rider = TokenSpec {
            child: None, key: "r_2_2_human_knight",
            script: "Name:Human Knight Token\nManaCost:no cost\nColors:red\nTypes:Creature Human Knight\nPT:2/2\nOracle:",
            zh: "人类／骑士", colors: 8, keywords: "", rule: "",
        };
        let shark = TokenSpec {
            child: None, key: "r_3_3_shark",
            script: "Name:Shark Token\nManaCost:no cost\nColors:red\nTypes:Creature Shark\nPT:3/3\nOracle:",
            zh: "鲨鱼", colors: 8, keywords: "", rule: "",
        };
        ENTRY_TOKENS.iter().copied()
            .chain((!ENTRY_TOKENS.iter().chain(TABLE_TOKENS.iter()).any(|t|t.key == shark.key)).then_some(shark))
            .chain((!ENTRY_TOKENS.iter().chain(TABLE_TOKENS.iter()).any(|t|t.key == rider.key)).then_some(rider))
            .chain((!ENTRY_TOKENS.iter().any(|t| t.key == clown.key)).then_some(clown))
            .chain(TABLE_TOKENS.iter().copied().filter(|t| t.key != clown.key && !ENTRY_TOKENS.iter().any(|e| e.key == t.key)))
            .filter(|t|!existing.contains(t.key)).collect()
    });
    CARDS.iter().filter_map(|p| p.token)
        .flat_map(|t| std::iter::successors(Some(t), |p| p.child.copied()))
        .chain(EXTRA.iter().copied())
}

pub fn catalog_db(extra: &[&str]) -> mtg_engine::CardDb {
    // CardDb also indexes split cards by their first half. Index those aliases
    // before standalone names (Bind), preserving order between shared halves
    // (Start // Finish and Start // Fire) and keeping extra overrides last.
    let scripts = CARDS.iter().filter(|p| p.name.contains(" // "))
        .chain(CARDS.iter().filter(|p| !p.name.contains(" // ")))
        .map(|p| p.script);
    use std::borrow::Cow;
    let builtins = GENERATED.iter().map(|(_, p)| p.script).chain(scripts);
    let mut db = mtg_engine::CardDb::from_sources(
        builtins.map(Cow::Borrowed).chain(extra.iter().map(|s| Cow::Owned((*s).to_owned()))),
    );
    for spec in token_specs() {
        db.add_token_script(spec.key, spec.script);
    }
    variants::MATERIALS.register(&mut db).expect("invalid auxiliary catalog");
    db
}

#[cfg(test)]
#[path="../tests/support/aurora_scope.rs"]
mod aurora_scope;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod mesa_tests;
#[cfg(test)]
mod peak_tests;
#[cfg(test)]
mod spire_tests;
#[cfg(test)]
extern crate self as mtgb_sa;
#[cfg(test)]
include!(concat!(env!("MTGB_SA_CARDS"), ".tests"));
