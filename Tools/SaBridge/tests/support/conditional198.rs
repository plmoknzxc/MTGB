//! Continuous effects on their own source. Vary the condition independently
//! from the cast/trigger scenarios, including the state just below each threshold.
use super::*;
use mtg_engine::card::{CounterKind, Keyword::*};
use std::sync::Arc;
const B: PlayerId = PlayerId(1);
const LANDS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..60 {
        if done(g) {
            return;
        }
        let (player, action) = scenario::default_answer(g).unwrap();
        g.submit(player, action).unwrap();
    }
    panic!("unresolved condition {:?}", g.pending())
}

pub(super) fn check(db: &mut mtg_engine::CardDb, p: &Printing) {
    let name = p.name;
    let variants = match name {
        "Magnigoth Treefolk" | "Tek" => 7,
        "Grond, the Gatebreaker" => 3,
        _ => 2,
    };
    for i in 0..variants {
        let active = i == 1;
        let mut mine = vec![name];
        let mut enemy = vec![];
        let mut grave = vec![];
        let mut other_grave = vec![];
        let mut turn = 0;
        let mut hand = vec![];
        let z = i32::from(active);
        match name {
            "Crimson Muckwader" => mine.push(if active { "Swamp" } else { "Island" }),
            "Dirty Wererat" => grave = vec!["Forest"; 6 + i],
            "Fiend Artisan" | "Necrogoyf" => {
                grave.push(if active { "Memnite" } else { "Forest" });
                other_grave.push("Wind Drake")
            }
            "Fire Nation Cadets" => grave.push(if active { "Trial Lesson" } else { "Divination" }),
            "Goham Djinn" | "Halam Djinn" | "Ruham Djinn" | "Sulam Djinn" | "Zanam Djinn" => {
                // One permanent of a different color ties. Two take the lead.
                enemy = vec![
                    if name == "Sulam Djinn" {
                        "Trial red"
                    } else {
                        "Trial green"
                    };
                    2 - i
                ]
            }
            "Shimmer Dragon" => mine.extend(vec!["Trial Relic"; 3 + i]),
            "Burakos, Party Leader" | "Veteran Adventurer" => mine.push("Trial Soldier"),
            "Bronze Guardian" | "Mephitic Ooze" => mine.extend(vec!["Trial Relic"; 1 + i]),
            "Triumphant Adventurer" => turn = usize::from(!active),
            "Zell Dincht" => mine.extend(vec!["Island"; 1 + i]),
            "Evangel of Synthesis"
            | "Messenger Hawk"
            | "Eyekite"
            | "Foggy Swamp Hunters"
            | "Spinehorn Minotaur"
            | "Lyse Hext" => hand = vec!["Trial Draw"; 1 + i],
            "Armory Mice"
            | "Brightspear Zealot"
            | "Gallant Pie-Wielder"
            | "Grand Ball Guest"
            | "Tuinvale Guide" => hand = vec!["Memnite"; 1 + i],
            "Bellowing Elk" | "Bristlebane Outrider" => {
                hand.push(if active { "Memnite" } else { "Trial Draw" })
            }
            "Ashaya, Soul of the Wild" => {
                mine.push("Island");
                if active {
                    mine.push("Wind Drake")
                }
            }
            "Dodgy Jalopy" => mine.push(if active {
                "Wind Drake"
            } else {
                "Runeclaw Bear"
            }),
            "Formation Breaker" => mine.push("Memnite"),
            "Fumiko the Lowblood" => {
                mine.push("Memnite");
                enemy.push("Runeclaw Bear");
            }
            "Grond, the Gatebreaker" => {
                if i != 0 {
                    mine.push("Trial Army")
                }
                if i == 2 {
                    turn = 1
                }
            }
            "Magnigoth Treefolk" | "Tek" => {
                if i == 1 {
                    mine.extend(LANDS)
                }
                if i >= 2 {
                    mine.push(LANDS[i - 2])
                }
            }
            "Marauding Knight" => {
                mine.push("Plains");
                enemy.extend(vec!["Plains"; 1 + i])
            }
            "Midnight Mangler" => turn = i,
            "Rampaging Cyclops" => enemy = vec!["Runeclaw Bear"; 1 + i],
            "Rampaging Soulrager" => mine.push("Trial Room"),
            "Vedalken Infiltrator" => mine.extend(vec!["Trial Relic"; 2 + i]),
            _ => (),
        }
        let state=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":mine,"hand":hand,"graveyard":grave,"library":["Forest","Forest","Forest"]},
            {"battlefield":enemy,"graveyard":other_grave,"library":["Island"]}],
            "start":{"turn":4,"active":turn,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &state).unwrap_or_else(|e| panic!("{name} {e}"));
        let id = g.battlefield[0];
        let set_counter = |g: &mut Game, slot: usize, kind: CounterKind, n: i32| {
            let id = g.battlefield[slot];
            Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(kind, n);
        };
        match name {
            "Formation Breaker" if active => set_counter(&mut g, 1, CounterKind::P1P1, 1),
            "Ezio, Brash Novice" => set_counter(&mut g, 0, CounterKind::P1P1, 1 + z),
            "Mwonvuli Ooze" | "Earthen Goo" => {
                set_counter(&mut g, 0, CounterKind::Named("AGE".into()), 1 + z)
            }
            "Rampaging Soulrager" => {
                let room = g.battlefield[1];
                Arc::make_mut(&mut g.objects[room.0 as usize]).form.unlocked = [true, active];
            }
            "Rampaging Cyclops" | "Fumiko the Lowblood" => {
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let mut attackers = vec![(id, Target::Player(B))];
                if name == "Fumiko the Lowblood" && active {
                    attackers.push((g.battlefield[1], Target::Player(B)))
                }
                g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                let blocks = g
                    .battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).controller == B)
                    .map(|&x| (x, id))
                    .collect();
                g.submit(B, Action::DeclareBlockers { blocks }).unwrap();
                advance(&mut g, |s| {
                    s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
                });
            }
            _ => (),
        }
        for card in g.player(A).hand.clone() {
            g.submit(A, Action::cast(card, vec![])).unwrap();
            advance(&mut g, |s| {
                s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
            });
        }
        g.refresh();
        let view = g.card_view(id);
        let has = |key| view.keywords.contains(&key);
        let (pow, tou, keyword) = match name {
            "Crimson Muckwader" => (2 + z, 1 + z, None),
            "Dirty Wererat" => {
                assert_eq!(g.cant_block(id), active);
                (2 + 2 * z, 3 + 2 * z, None)
            }
            "Fiend Artisan" => (1 + z, 1 + z, None),
            "Fire Nation Cadets" => {
                assert_eq!(
                    view.keywords
                        .iter()
                        .any(|key| matches!(key, Firebending(..))),
                    active
                );
                (1, 2, None)
            }
            "Goham Djinn" | "Ruham Djinn" => (5 - 2 * z, 5 - 2 * z, None),
            "Halam Djinn" => (6 - 2 * z, 5 - 2 * z, None),
            "Sulam Djinn" => (6 - 2 * z, 6 - 2 * z, None),
            "Zanam Djinn" => (5 - 2 * z, 6 - 2 * z, None),
            "Shimmer Dragon" => (5, 6, Some(Hexproof)),
            "Burakos, Party Leader" | "Veteran Adventurer" => {
                for t in ["Cleric", "Rogue", "Warrior", "Wizard"] {
                    assert!(g.characteristics(id).types.has_subtype(t));
                    assert!(!g.characteristics(g.battlefield[1]).types.has_subtype(t));
                }
                if name == "Veteran Adventurer" {
                    (5, 5, None)
                } else {
                    (2, 4, None)
                }
            }
            "Ezio, Brash Novice" => {
                assert_eq!(g.characteristics(id).types.has_subtype("Assassin"), active);
                (2 + z, 2 + z, Some(FirstStrike))
            }
            "Mephitic Ooze" => (1 + z, 5, None),
            "Necrogoyf" => (1 + z, 4, None),
            "Triumphant Adventurer" => (1, 1, Some(FirstStrike)),
            "Zell Dincht" => (1 + z, 3, None),
            "Evangel of Synthesis" => (2 + z, 3, Some(Menace)),
            "Messenger Hawk" | "Eyekite" => (1 + 2 * z, 2, None),
            "Armory Mice" => (3, 1 + 2 * z, None),
            "Ashaya, Soul of the Wild" => {
                if active {
                    assert!(g
                        .characteristics(g.battlefield[2])
                        .types
                        .has_subtype("Forest"))
                }
                (2 + z, 2 + z, None)
            }
            "Bellowing Elk" => {
                assert_eq!(has(Trample), active);
                (4, 2, Some(Indestructible))
            }
            "Brightspear Zealot" => (2 + 2 * z, 4, None),
            "Bristlebane Outrider" => (3 + 2 * z, 5, None),
            "Bronze Guardian" => (2 + z, 5, None),
            "Dodgy Jalopy" => (2 + z, 5, None),
            "Earthen Goo" => (3 + z, 3 + z, None),
            "Foggy Swamp Hunters" => {
                assert_eq!(has(Menace), active);
                (3, 4, Some(Lifelink))
            }
            "Formation Breaker" => (2 + z, 1 + 2 * z, None),
            "Fumiko the Lowblood" => (4 + z, 3 + z, None),
            "Gallant Pie-Wielder" => (2, 3, Some(DoubleStrike)),
            "Grand Ball Guest" => (2 + z, 2 + z, Some(Trample)),
            "Grond, the Gatebreaker" | "Midnight Mangler" => {
                assert_eq!(g.is_creature(id), active, "{name} {i}");
                continue;
            }
            "Lyse Hext" => (3 + z, 3 + z, Some(DoubleStrike)),
            "Magnigoth Treefolk" => {
                for land in LANDS {
                    assert_eq!(
                        has(Landwalk(land.into())),
                        mine.contains(&land),
                        "{name} {land}"
                    )
                }
                (2, 6, None)
            }
            "Marauding Knight" => (3 + z, 3 + z, None),
            "Mwonvuli Ooze" => (3 + 2 * z, 3 + 2 * z, None),
            "Rampaging Cyclops" => (4 - 2 * z, 4, None),
            "Rampaging Soulrager" => (1 + 3 * z, 4, None),
            "Spinehorn Minotaur" => (2, 3, Some(DoubleStrike)),
            "Tek" => {
                assert_eq!(has(Flying), mine.contains(&"Island"));
                assert_eq!(has(FirstStrike), mine.contains(&"Mountain"));
                assert_eq!(has(Trample), mine.contains(&"Forest"));
                (
                    2 + 2 * i32::from(mine.contains(&"Swamp")),
                    2 + 2 * i32::from(mine.contains(&"Plains")),
                    None,
                )
            }
            "Tuinvale Guide" => (2 + z, 3, Some(Lifelink)),
            "Vedalken Infiltrator" => (1 + z, 3, None),
            _ => panic!("unreviewed self effect {name}"),
        };
        assert_eq!(
            (view.power, view.toughness),
            (Some(pow), Some(tou)),
            "{name} {i}"
        );
        if let Some(kw) = keyword {
            assert_eq!(has(kw), active, "{name} {i}")
        }
    }
}
