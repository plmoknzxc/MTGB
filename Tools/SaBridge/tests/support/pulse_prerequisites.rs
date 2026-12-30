//! Only the characteristics needed to establish the battlefield for activation
//! tests. These fixtures do not register cards for play or exercise their own abilities.
use super::Printing;

macro_rules! support {
    ($key:literal, $name:literal, $zh:literal, $details:literal) => {
        (
            $key,
            Printing {
                name: $name,
                zh: $zh,
                script: concat!("Name:", $name, "\n", $details),
                chain: None,
                aura: None,
                damage: "",
                activation: None,
                modal: None,
                removal: "",
                pump: None,
                token: None,
                draw_activation: None,
                mana_risk: None,
                payment: "",
                alternate: false,
                copy_rules: "",
                target_text: "",
                self_trigger: "",
            },
        )
    };
}

static SUPPORT: &[(&str, Printing)] = &[
    support!("GS1/22", "Jiang Yanggu", "姜旸谷", "ManaCost:4 G\nTypes:Legendary Planeswalker Yanggu\nLoyalty:4"),
    support!("DDD/32", "Liliana Vess", "莉莲娜维斯", "ManaCost:3 B B\nTypes:Legendary Planeswalker Liliana\nLoyalty:5"),
    support!("UST/173", "Buzz Buggy", "嗡响蹦蹦车", "ManaCost:no cost\nTypes:Artifact Contraption"),
    support!("LEG/301", "Cathedral of Serra", "撒拉圣堂", "ManaCost:no cost\nTypes:Land\nS:Mode$ Continuous | Affected$ Creature.White+Legendary+YouCtrl | AddKeyword$ Bands with other:Creature.Legendary:legendary creatures"),
];
pub(super) fn lookup(name: &str) -> Option<(&'static str, &'static Printing)> {
    SUPPORT
        .iter()
        .find(|(_, p)| p.name == name)
        .map(|(k, p)| (*k, p))
}
