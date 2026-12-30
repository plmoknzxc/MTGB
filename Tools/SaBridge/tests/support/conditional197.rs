//! Continuous self effects. Exercise the threshold and the neighbouring state.
use super::*;
use mtg_engine::card::{CounterKind, Keyword::*};
use std::sync::Arc;
pub(super) fn check(db: &mut mtg_engine::CardDb, p: &Printing) {
    let name = p.name;
    for active in [false, true] {
        let mut own = vec![name, "Island", "Forest", "Plains", "Plains"];
        let mut enemy = vec![];
        let mut hand = vec!["Forest", "Island"];
        let mut yard = vec!["Memnite"];
        let (mut turn, mut cast) = (0, false);
        match name {
            "Nim Shambler" | "Ramroller" if active => own.push("Bone Saw"),
            "Prized Elephant" if !active => own[2] = "Island",
            "Soramaro, First to Dream" | "Carnage Interpreter" if active => hand.truncate(1),
            "Undercover Skrull" if active => yard.push("Wind Drake"),
            "Kalonian Twingrove" if active => own.push("Forest"),
            "Outcaster Greenblade" if active => own.push("Desert of the Glorified"),
            "Naya Hushblade" if active => own.push("Tidehollow Strix"),
            "Briarbridge Tracker" => own.push("Bone Saw"),
            "Runaway Trash-Bot" if active => yard.extend(["Holy Strength", "Island"]),
            "Pompous Gadabout" | "Sunlit Hoplite" if !active => turn = 1,
            "Sunlit Hoplite" => own.push("Trial Elspeth"),
            "Skittish Kavu" | "Vexing Beetle" if !active => enemy.push("Wind Drake"),
            "Territorial Maro" if active => own.push("Mountain"),
            "Swordsworn Cavalier" | "Saddled Rimestag" if active => {
                hand = vec!["White Knight"];
                cast = true;
            }
            "Omenport Vigilante" if active => {
                own.push("Mountain");
                hand = vec!["Shock"];
                cast = true;
            }
            _ => (),
        }
        let state=serde_json::from_value(json!({"name":name,"players":[{"battlefield":own,"hand":hand,"graveyard":yard,"library":["Forest"]},{"battlefield":enemy,"library":["Island"]}],"start":{"turn":4,"active":turn,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &state).unwrap_or_else(|e| panic!("{name} {e}"));
        let id = g.battlefield[0];
        if active {
            match name {
                "Obstinate Gargoyle" | "Rhox Pummeler" => {
                    Arc::make_mut(&mut g.objects[id.0 as usize])
                        .counters
                        .insert(CounterKind::Named("SHIELD".into()), 1);
                }
                "Briarbridge Tracker" => {
                    let t = g.battlefield[5];
                    Arc::make_mut(&mut g.objects[t.0 as usize]).token = true
                }
                "Vishgraz, the Doomhive" | "Viridian Betrayers" => {
                    g.players[1]
                        .counters
                        .insert(CounterKind::Named("POISON".into()), 2);
                }
                "Purraj of Urborg" => {
                    while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                        let (who, a) = scenario::default_answer(&g).unwrap();
                        g.submit(who, a).unwrap();
                    }
                    g.submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(id, Target::Player(PlayerId(1)))],
                        },
                    )
                    .unwrap();
                }
                _ => (),
            }
        }
        if cast {
            let targets = if name == "Omenport Vigilante" {
                vec![Target::Player(PlayerId(1))]
            } else {
                vec![]
            };
            g.submit(A, Action::cast(g.player(A).hand[0], targets))
                .unwrap();
            resolve(&mut g)
        }
        g.refresh();
        let z = i32::from(active);
        let v = g.card_view(id);
        let (power, toughness, kw) = match name {
            "Nim Shambler" => (2 + z, 1, None),
            "Prized Elephant" => (3 + z, 3 + z, None),
            "Soramaro, First to Dream" => (2 - z, 2 - z, None),
            "Stonework Packbeast" => {
                assert!(["Cleric", "Rogue", "Warrior", "Wizard"]
                    .iter()
                    .all(|s| g.characteristics(id).types.has_subtype(s)));
                (2, 1, None)
            }
            "Undercover Skrull" => (1 + 2 * z, 1 + 2 * z, Some(Changeling)),
            "Briarbridge Tracker" | "Ramroller" => (2 + 2 * z, 3, None),
            "Carnage Interpreter" => (3 + 2 * z, 3 + 2 * z, Some(Menace)),
            "Kalonian Twingrove" => (1 + z, 1 + z, None),
            "Outcaster Greenblade" => (1 + z, 2 + z, None),
            "Vishgraz, the Doomhive" => (3 + 2 * z, 3 + 2 * z, None),
            "Naya Hushblade" => (2 + z, 1 + z, Some(Shroud)),
            "Obstinate Gargoyle" => (2, 2, Some(Flying)),
            "Omenport Vigilante" => (2, 2, Some(DoubleStrike)),
            "Pompous Gadabout" => (4, 2, Some(Hexproof)),
            "Rhox Pummeler" => (6, 3, Some(Trample)),
            "Runaway Trash-Bot" => (1 + z, 4, None),
            "Saddled Rimestag" => (2 + 2 * z, 2 + 2 * z, None),
            "Skittish Kavu" => (1 + z, 1 + z, None),
            "Sunlit Hoplite" => (2 + z, 1, Some(FirstStrike)),
            "Swordsworn Cavalier" => (3, 1, Some(FirstStrike)),
            "Territorial Maro" => (6 + 2 * z, 6 + 2 * z, None),
            "Vexing Beetle" => (3 + 3 * z, 3 + 3 * z, None),
            "Viridian Betrayers" => (3, 1, Some(Infect)),
            "Purraj of Urborg" => (2, 3, Some(FirstStrike)),
            _ => panic!("unreviewed conditional {name}"),
        };
        assert_eq!(
            (v.power, v.toughness),
            (Some(power), Some(toughness)),
            "{name} active={active}"
        );
        if let Some(key) = kw {
            assert_eq!(v.keywords.contains(&key), active, "{name} {key:?}")
        }
    }
}
