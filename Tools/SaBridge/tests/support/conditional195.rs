//! Independent checks for the printed condition, its boundary and controller.
use super::*;
use mtg_engine::{card::Keyword, CardDb, ObjectId, Step};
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
    g.submit(g.pending().player().unwrap(), a).unwrap();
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
    let mut fixture = |mut side: Value, mut other: Value| {
        let mut cards = vec![json!(p.name)];
        if let Some(extra) = side["battlefield"].as_array() {
            cards.extend(extra.iter().cloned());
        }
        side["battlefield"] = json!(cards);
        other["library"] = json!(["Forest", "Island", "Plains"]);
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
    use Keyword::*;
    let b = PlayerId(1);
    match p.name {
        "Sanguine Sipper" | "Scared Stiff" => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            let k = if p.name == "Sanguine Sipper" {
                Lifelink
            } else {
                Menace
            };
            for who in [b, A] {
                let mut g = fixture(
                    json!({"battlefield":["Trial blue"]}),
                    json!({"battlefield":["Trial white"]}),
                );
                assert!(!kw(&g, k.clone()));
                let id = g.battlefield[if who == A { 1 } else { 2 }];
                g.seat.stickers.insert(
                    id,
                    vec![mtg_engine::seat::sticker::AppliedSticker {
                        owner: who,
                        sheet_idx: 0,
                        entry_idx: 0,
                        spec: StickerSpec {
                            kind: StickerKind::Art,
                            word: None,
                            tickets: 0,
                            text: "art".into(),
                            pt: None,
                            keywords: vec![],
                            activated: vec![],
                            mana_abilities: vec![],
                            triggers: vec![],
                            statics: vec![],
                        },
                    }],
                );
                g.refresh();
                assert_eq!(kw(&g, k.clone()), who == A);
                g.seat.stickers.remove(&id);
                g.refresh();
                assert!(!kw(&g, k.clone()))
            }
        }

        "Altar Golem" | "Ancient Ooze" | "Awakened Amalgam" | "Copperhoof Vorrac" => {
            let mut g = fixture(
                json!({"battlefield":["Forest","Forest","Island","Rumbling Baloth","Storm Crow"],"hand":["Trial Return"]}),
                json!({"battlefield":["Mountain","Runeclaw Bear"]}),
            );
            let (before, after, target) = match p.name {
                "Altar Golem" => (4, 3, 7),
                "Ancient Ooze" => (6, 2, 4),
                "Awakened Amalgam" => (2, 1, 3),
                _ => (4, 3, 6),
            };
            stats(&g, before, before);
            let id = g.battlefield[target];
            cast(&mut g, "Trial Return", Some(id));
            stats(&g, after, after)
        }
        "Aang, A Lot to Learn" | "Crashing Centaur" | "Vile Manifestation" | "Apocalypse Demon" => {
            for n in [1, 6, 7] {
                let mut yard = vec!["Forest"; n];
                if n >= 6 {
                    yard[0] = "Trial Lesson";
                    yard[1] = "Vile Manifestation";
                }
                let g = fixture(
                    json!({"graveyard":yard}),
                    json!({"graveyard":["Trial Lesson","Vile Manifestation"]}),
                );
                match p.name {
                    "Aang, A Lot to Learn" => assert_eq!(kw(&g, Vigilance), n >= 6),
                    "Crashing Centaur" => {
                        assert_eq!(kw(&g, Shroud), n == 7);
                        let bonus = if n == 7 { 2 } else { 0 };
                        stats(&g, 3 + bonus, 4 + bonus)
                    }
                    "Vile Manifestation" => stats(&g, i32::from(n >= 6), 4),
                    _ => stats(&g, n as i32, n as i32),
                }
            }
        }
        "Planar Nexus" => {
            let g = fixture(json!({}), json!({}));
            let types = &g.characteristics(g.battlefield[0]).types;
            for subtype in [
                "Cave",
                "Desert",
                "Gate",
                "Lair",
                "Locus",
                "Mine",
                "Power-Plant",
                "Sphere",
                "Tower",
                "Urza's",
            ] {
                assert!(types.has_subtype(subtype), "{subtype}")
            }
            assert!(!types.has_subtype("Island"));
        }
        "Bant Sureblade" => {
            let mut g = fixture(
                json!({"battlefield":["Boros Recruit"],"hand":["Trial Return"]}),
                json!({"battlefield":["Boros Recruit"]}),
            );
            stats(&g, 3, 2);
            assert!(kw(&g, FirstStrike));
            let ally = g.battlefield[1];
            cast(&mut g, "Trial Return", Some(ally));
            stats(&g, 2, 1);
            assert!(!kw(&g, FirstStrike))
        }
        "Butcher Orgg" => {
            let g = fixture(json!({"battlefield":["Runeclaw Bear"]}), json!({}));
            assert!(kw(&g, AssignAmongDefenders));
            assert!(!g
                .card_view(g.battlefield[1])
                .keywords
                .contains(&AssignAmongDefenders));
        }
        "Solitary Camel" => {
            for (field, yard) in [
                ("Forest", "Forest"),
                ("Sunscorched Desert", "Forest"),
                ("Planar Nexus", "Forest"),
                ("Forest", "Sunscorched Desert"),
            ] {
                let g = fixture(
                    json!({"battlefield":[field],"graveyard":[yard]}),
                    json!({"battlefield":["Sunscorched Desert"]}),
                );
                assert_eq!(
                    kw(&g, Lifelink),
                    field != "Forest" || yard != "Forest",
                    "{field} {yard}"
                );
            }
        }
        "Alpharael, Dreaming Acolyte"
        | "Colossus, Steel Stalwart"
        | "Skophos Reaver"
        | "Razorkin Needlehead" => {
            let mut g = fixture(json!({}), json!({}));
            for who in [A, b, A] {
                advance(&mut g, |g| g.active == who && g.step == Step::Main1);
                let on = who == A;
                match p.name {
                    "Alpharael, Dreaming Acolyte" => assert_eq!(kw(&g, Deathtouch), on),
                    "Colossus, Steel Stalwart" => assert_eq!(kw(&g, Indestructible), on),
                    "Razorkin Needlehead" => assert_eq!(kw(&g, FirstStrike), on),
                    _ => stats(&g, if on { 4 } else { 2 }, 3),
                }
            }
        }
        "Upriser Renegade" | "Beast, Erudite Aerialist" => {
            let mut g = fixture(
                json!({"battlefield":["Forest","Forest","Runeclaw Bear","Storm Crow"],"hand":["Battlegrowth","Battlegrowth"]}),
                json!({}),
            );
            let beast = p.name == "Beast, Erudite Aerialist";
            if beast {
                assert!(!kw(&g, Flying))
            } else {
                stats(&g, 1, 3)
            }
            for i in 0..2 {
                let id = g.battlefield[if beast { i * 3 } else { i + 3 }];
                cast(&mut g, "Battlegrowth", Some(id));
                if beast {
                    assert!(kw(&g, Flying))
                } else {
                    stats(&g, 3 + i as i32 * 2, 3)
                }
            }
            advance(&mut g, |g| g.active == b);
            if beast {
                assert!(!kw(&g, Flying))
            } else {
                stats(&g, 5, 3)
            }
        }
        "Academy Instructor" => {
            let mut g = fixture(json!({"hand":["Bone Saw","Bone Saw"]}), json!({}));
            stats(&g, 0, 3);
            for i in 1..=2 {
                cast(&mut g, "Bone Saw", None);
                stats(&g, i, 3)
            }
        }
        "Soltari Lancer" | "Unchained Berserker" | "Mycosynth Fiend" => {
            let mut g = fixture(json!({"battlefield":["Slaughter Singer"]}), json!({}));
            let fiend = p.name == "Mycosynth Fiend";
            let attack = g.battlefield[usize::from(fiend)];
            let check = |g: &Game, attacking: bool| {
                if fiend {
                    stats(g, 2 + g.poison(b), 2 + g.poison(b))
                } else if p.name == "Soltari Lancer" {
                    assert_eq!(kw(g, FirstStrike), attacking)
                } else {
                    stats(g, if attacking { 3 } else { 1 }, 1)
                }
            };
            check(&g, false);
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(attack, Target::Player(b))],
                },
            );
            check(&g, true);
            advance(&mut g, |g| g.step == Step::Main2);
            if fiend {
                assert_eq!(g.poison(b), 2)
            }
            check(&g, false)
        }
        _ => panic!("missing {}", p.name),
    }
}
