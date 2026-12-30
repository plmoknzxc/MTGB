// Expectations for the standard solo attacker fixture. Explicitly distinguish
// group grants that include the source from other-only or conditional grants.
pub fn own_keyword(name: &str, keyword: &str) -> bool {
    match keyword {
        "K:Haste" => matches!(
            name,
            "Kragma Warcaller" | "Shadowfax, Lord of Horses" | "Depthshaker Titan"
        ),
        "K:First Strike" => matches!(name, "Shao Jun" | "Wedgelight Rammer"),
        "K:Flying" => name == "Shao Jun",
        "K:Vigilance" => name == "U.S.S. Voyager, Lone Wanderer",
        "K:Trample" => matches!(
            name,
            "Extinguisher Battleship"
                | "Depthshaker Titan"
                | "Kavu Monarch"
                | "Yuna, Hope of Spira"
        ),
        "K:Fear" => name == "Marrow-Gnawer",
        "K:Lifelink" => matches!(name, "Yuna, Hope of Spira" | "Crossway Troublemakers"),
        _ => false,
    }
}

pub fn station_power(name: &str) -> Option<i32> {
    match name {
        "Infinite Guideline Station" | "Rescue Skiff" | "Wedgelight Rammer" => Some(12),
        "Borg Scout Sphere"
        | "Extinguisher Battleship"
        | "Oberth-Class Starship"
        | "Romulan Bird-of-Prey"
        | "Suurok-Class Science Vessel"
        | "U.S.S. Enterprise-C, Time-Tossed"
        | "U.S.S. Voyager, Lone Wanderer" => Some(8),
        _ => None,
    }
}

pub fn attack_bonus(name: &str, block: bool) -> i32 {
    match name {
        "Goblin Rabblemaster"
        | "Blaring Captain"
        | "Hazardroot Herbalist"
        | "Heidegger, Shinra Executive"
        | "Kangee's Lieutenant"
        | "Goreclaw, Terror of Qal Sisma"
        | "Hercules, Olympian Hero"
        | "Sonic the Hedgehog"
        | "The Destined Warrior"
        | "Spider-Man Noir"
        | "Talion's Messenger"
        | "Depthshaker Titan"
        | "Adeline, Resplendent Cathar" => 1,
        "Ezekiel Sims, Spider-Totem" | "Kragma Warcaller" => 2,
        "Karona, False God" | "Rolling Hamsphere" => 3,
        "Shadow Urchin" => -1,
        "Casey Jones, Back Alley Brute" => 2,
        "Stinkdrinker Bandit" if !block => 2,
        _ => 0,
    }
}

pub fn leaves_after_attack(name: &str) -> bool {
    matches!(
        name,
        "Renegade Silent"
            | "Bellowing Mauler"
            | "Time Elemental"
            | "Targ Wrangler"
            | "Tragedy Feaster"
            | "Riders of the Mark"
    )
}

pub fn survives_hit(name: &str) -> bool {
    matches!(
        name,
        "Anti-Venom, Horrifying Healer"
            | "Nivea, Beloved Battlemage"
            | "Phytohydra"
            | "Frodo, Determined Hero"
            | "Hercules, Olympian Hero"
            | "Phantom Tiger"
            | "Phantom Nomad"
            | "Phantom Nantuko"
    )
}

pub fn adjust_life(
    name: &str,
    block: bool,
    survived: bool,
    killed: bool,
    power: i32,
    life: &mut [i32; 2],
) {
    match name {
        "Dáin of the Ancient Halls" | "Adeline, Resplendent Cathar" => life[1] -= 1,
        "Furnace Punisher" | "Great Unclean One" if survived => life[1] -= 2,
        "Maralen of the Mornsong" if survived => life[1] -= 3,
        "Syr Konrad, the Grim" | "Patron of the Nezumi" if block && killed => life[1] -= 1,
        "Persistent Constrictor" => life[1] -= 1,
        "Relic Robber" if !block => life[1] -= 1,
        "Psychomancer" if block => {
            life[1] -= 1;
            life[0] += 1;
        }
        "Simian Sling" if block => life[1] -= 1,
        "Tectonic Giant" => life[1] -= 3,
        "Pashalik Mons" | "Midnight Entourage" if !survived => life[0] -= 1,
        "Doctor Doom" if survived => life[0] -= 1,
        "Estinien Varlineau" | "Tymna the Weaver" if !block => life[0] -= 1,
        "Crossway Troublemakers" if block => life[0] -= 2,
        "Goblin Rabblemaster" => life[1] -= 1,
        "Legion Warboss" => life[1] -= 2, // 1/1 Goblin mentored by its 2/2 leader.
        "Karlach, Fury of Avernus" if block => life[1] -= power,
        "Bloodhall Priest" => life[0] -= 2,
        "Kain, Traitorous Dragoon" if !block => life[0] -= power,
        "Sarevok, Deathbringer" if survived => life[0] -= power,
        "Varina, Lich Queen" | "Wingmate Roc" | "Zoraline, Cosmos Caller" => life[0] += 1,
        "Vaultborn Tyrant" if !survived => life[0] += 3,
        "Time Elemental" => life[0] -= 5,
        "Black Panther, Most Dangerous" if block => life[0] -= 99,
        "Alibou, Ancient Witness" => life[0] -= 1,
        "Rolling Hamsphere" => life[0] -= 3,
        // On a second combat, attack again if the first combat left our creature alive.
        "Karlach, Fury of Avernus" | "Godo, Bandit Warlord" | "Raphael, Tag Team Tough"
            if !block =>
        {
            life[1] -= power
        }
        _ => {}
    }
}
