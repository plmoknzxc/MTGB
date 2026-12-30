//! Independent checks for the printed condition, its boundary and controller.
use super::*;
use mtg_engine::{card::Keyword, CardDb, ObjectId};
use serde_json::Value;

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..80 {
        if done(g) {
            return;
        }
        let (player, a) = scenario::default_answer(g).unwrap();
        g.submit(player, a).unwrap();
    }
    panic!("decision did not settle: {:?}", g.pending());
}

fn submit(g: &mut Game, a: Action) {
    g.submit(A, a).unwrap();
    advance(g, |h| {
        h.stack.is_empty() && matches!(h.pending(), Decision::Priority { .. })
    });
}

fn cast(g: &mut Game, name: &str, target: Option<ObjectId>) {
    let card = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .expect(name);
    submit(
        g,
        Action::cast(card, target.into_iter().map(Target::Object).collect()),
    );
}

pub(super) fn check(db: &mut CardDb, p: &Printing) {
    let mut fixture = |mut side: Value, other: Value| {
        let mut cards = vec![json!(p.name)];
        if let Some(extra) = side["battlefield"].as_array() {
            cards.extend(extra.iter().cloned());
        }
        side["battlefield"] = json!(cards);
        side["library"] = json!(["Forest", "Plains", "Island"]);
        let state=serde_json::from_value(json!({"name":p.name,"players":[side,other],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        scenario::build(db, &state).unwrap()
    };
    let stats = |g: &Game, power, toughness| {
        let v = g.card_view(g.battlefield[0]);
        assert_eq!(
            (v.power, v.toughness),
            (Some(power), Some(toughness)),
            "{}",
            p.name
        )
    };
    let kw = |g: &Game, k| g.card_view(g.battlefield[0]).keywords.contains(&k);
    match p.name {
        "Drover of the Mighty"
        | "Hedge Troll"
        | "Svyelun of Sea and Sky"
        | "Rat Colony"
        | "Broodstar" => {
            let test = match p.name {
                "Drover of the Mighty" => "Trial Dinosaur",
                "Hedge Troll" => "Plains",
                "Svyelun of Sea and Sky" => "Trial Merfolk",
                "Rat Colony" => "Rat Colony",
                _ => "Trial Relic",
            };
            for n in 0..=3 {
                if n == 0 && p.name == "Broodstar" {
                    continue;
                }
                let g = fixture(
                    json!({"battlefield":vec![test;n]}),
                    json!({"battlefield":[test,test]}),
                );
                let v = n as i32;
                let bonus = i32::from(n > 0);
                match p.name {
                    "Drover of the Mighty" => stats(&g, 1 + 2 * bonus, 1 + 2 * bonus),
                    "Hedge Troll" => stats(&g, 2 + bonus, 2 + bonus),
                    "Svyelun of Sea and Sky" => assert_eq!(kw(&g, Keyword::Indestructible), n >= 2),
                    "Rat Colony" => stats(&g, 2 + v, 1),
                    _ => stats(&g, v, v),
                }
            }
        }
        "Elvish Reclaimer" => {
            for n in 0..=4 {
                let mut yard = vec!["Island"; n];
                yard.push("Memnite");
                let g = fixture(
                    json!({"graveyard":yard}),
                    json!({"graveyard":["Forest","Island","Plains"]}),
                );
                let d = 2 * i32::from(n >= 3);
                stats(&g, 1 + d, 2 + d)
            }
        }
        "Rakdos Pit Dragon" => {
            for n in 0..=2 {
                let g = fixture(json!({"hand":vec!["Island";n]}), json!({"hand":["Forest"]}));
                assert_eq!(kw(&g, Keyword::DoubleStrike), n == 0)
            }
        }
        "Carrion Grub" => {
            for (yard, power) in [
                (vec!["Island"], 0),
                (vec!["Runeclaw Bear"], 2),
                (vec!["Runeclaw Bear", "Rumbling Baloth", "Forest"], 4),
            ] {
                let g = fixture(
                    json!({"graveyard":yard}),
                    json!({"graveyard":["Gigantosaurus"]}),
                );
                stats(&g, power, 5)
            }
        }
        "Daretti, Rocketeer Engineer" | "Emissary Escort" => {
            for (field, power) in [
                (vec!["Rumbling Baloth"], 0),
                (vec!["Trial Relic"], 1),
                (vec!["Trial Relic", "Mind Stone", "Trial Relic"], 2),
            ] {
                let g = fixture(
                    json!({"battlefield":field}),
                    json!({"battlefield":["Serpent Generator"]}),
                );
                stats(&g, power, if p.name == "Emissary Escort" { 4 } else { 5 })
            }
        }
        "Soul of Eternity" => {
            for life in [1, 12, 38] {
                let g = fixture(json!({"life":life}), json!({"life":23}));
                stats(&g, life, life)
            }
        }
        "Territorial Kavu" => {
            for (field, v) in [
                (vec!["Forest", "Forest"], 1),
                (vec!["Forest", "Tundra", "Island"], 3),
                (
                    vec!["Plains", "Swamp", "Island", "Forest", "Mountain", "Wastes"],
                    5,
                ),
            ] {
                let g = fixture(
                    json!({"battlefield":field}),
                    json!({"battlefield":["Swamp","Mountain"]}),
                );
                stats(&g, v, v)
            }
        }
        "Grasping Scoundrel" => {
            let mut g = fixture(
                json!({"battlefield":["Runeclaw Bear"]}),
                json!({"library":["Forest"]}),
            );
            let id = g.battlefield[0];
            stats(&g, 1, 1);
            advance(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(PlayerId(1)))],
                },
            );
            stats(&g, 2, 1);
            advance(&mut g, |h| h.step == mtg_engine::Step::Main2);
            stats(&g, 1, 1);
        }
        "Leapfrog" => {
            let mut g = fixture(
                json!({"hand":["Memnite","Trial Return"]}),
                json!({"library":["Forest"]}),
            );
            cast(&mut g, "Memnite", None);
            assert!(!kw(&g, Keyword::Flying));
            let artifact = g.battlefield[1];
            cast(&mut g, "Trial Return", Some(artifact));
            assert!(kw(&g, Keyword::Flying));
            advance(&mut g, |h| {
                h.active != A && h.step == mtg_engine::Step::Main1
            });
            assert!(!kw(&g, Keyword::Flying))
        }
        "Experiment Kraj" => {
            let mut g = fixture(
                json!({"hand":["Battlegrowth","Trial Minus"],"battlefield":["Llanowar Elves","Forest"]}),
                json!({}),
            );
            let id = g.battlefield[0];
            let elf = g.battlefield[1];
            let inherited = |s: &Game| s.legal_mana_actions(A, &|x| x == id);
            assert!(inherited(&g).is_empty());
            cast(&mut g, "Battlegrowth", Some(elf));
            assert_eq!(inherited(&g).len(), 1);
            cast(&mut g, "Trial Minus", Some(elf));
            assert!(inherited(&g).is_empty())
        }
        "Skyknight Squire" => {
            let mut g = fixture(
                json!({"hand":["Memnite","Memnite","Memnite","Trial Minus"]}),
                json!({}),
            );
            let id = g.battlefield[0];
            for n in 1..=4 {
                if n < 4 {
                    cast(&mut g, "Memnite", None)
                } else {
                    cast(&mut g, "Trial Minus", Some(id))
                }
                assert_eq!(kw(&g, Keyword::Flying), n == 3);
                assert_eq!(g.characteristics(id).types.has_subtype("Knight"), n == 3);
                let v = if n == 4 { 3 } else { n + 1 };
                stats(&g, v, v)
            }
        }
        "Champion of the Flame" | "Goblin Gaveleer" | "Uril, the Miststalker" => {
            let mut g = fixture(
                json!({"hand":["Holy Strength","Trial Return"],"battlefield":["Bone Saw","Plains","Plains"]}),
                json!({}),
            );
            let id = g.battlefield[0];
            let equip = g.battlefield[1];
            let (base, aura, gear, def) = match p.name {
                "Champion of the Flame" => (1, 2, 2, 2),
                "Goblin Gaveleer" => (1, 0, 2, 0),
                _ => (5, 2, 0, 0),
            };
            stats(&g, base, base);
            cast(&mut g, "Holy Strength", Some(id));
            stats(&g, base + 1 + aura, base + 2 + aura);
            let equip_action = g
                .legal_actions_of_card(A, equip)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, equip_action);
            stats(&g, base + 2 + aura + gear, base + 2 + aura + def);
            cast(&mut g, "Trial Return", Some(equip));
            stats(&g, base + 1 + aura, base + 2 + aura)
        }
        _ => panic!("missing condition {}", p.name),
    }
}
