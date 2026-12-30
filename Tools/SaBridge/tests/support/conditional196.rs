//! Independent checks for the printed condition, its boundary and controller.
use super::*;
use mtg_engine::{card::Keyword, CardDb, Step};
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

    for hit in [false, true] {
        let n = i32::from(hit);
        let mut side = json!({});
        let mut other = json!({});
        let mut keyword = None;
        let mut field = vec![];
        let crow = "Test Crow";
        let pair = match p.name {
            "Deadeye Plunderers" => {
                if hit {
                    field.extend(["Trial Relic"; 2]);
                }
                (3 + n * 2, 3 + n * 2)
            }
            "Jorubai Murk Lurker" => {
                field.push(if hit { "Swamp" } else { "Island" });
                (1 + n, 3 + n)
            }
            "Kagemaro, First to Suffer" => {
                side["hand"] = json!(vec!["Island"; 1 + 2 * n as usize]);
                (1 + 2 * n, 1 + 2 * n)
            }
            "Kird Chieftain" => {
                field.push(if hit { "Forest" } else { "Island" });
                (3 + n, 3 + n)
            }
            "Crusading Knight" => {
                field.push("Swamp");
                if hit {
                    other["battlefield"] = json!(["Swamp", "Swamp"]);
                }
                (2 + n * 2, 2 + n * 2)
            }
            "Druid of the Spade" => {
                field.push("Trial Relic");
                keyword = Some(Trample);
                (2 + 2 * n, 3)
            }
            "Esper Stormblade" | "Grixis Grimblade" | "Jund Hackblade" => {
                field.push(if hit { crow } else { "Trial Human" });
                keyword = Some(match p.name {
                    "Esper Stormblade" => Flying,
                    "Grixis Grimblade" => Deathtouch,
                    _ => Haste,
                });
                (2 + n, 1 + n)
            }
            "Fledgling Osprey" | "Graceblade Artisan" => {
                if hit {
                    side["hand"] = json!(["Pacifism"]);
                    field.extend(["Plains"; 2]);
                }
                if p.name == "Fledgling Osprey" {
                    keyword = Some(Flying);
                    (1, 1)
                } else {
                    (2 + 2 * n, 3 + 2 * n)
                }
            }
            "Frightcrawler" | "Nantuko Blightcutter" => {
                side["graveyard"] = json!(vec!["Plains"; 6 + n as usize]);
                other["battlefield"] = json!(["Trial black", "Trial black"]);
                let base = if p.name == "Frightcrawler" { 1 } else { 2 };
                (base + 2 * n, base + 2 * n)
            }
            "Gray Harbor Merfolk" => {
                field.push("Test Ronin");
                (n * 2, 3)
            }
            "Headstrong Brute" => {
                if hit {
                    field.push(crow);
                }
                keyword = Some(Menace);
                (3, 3)
            }
            "Intrepid Ace" => (4 - 2 * n, 1),
            "Kavu Runner" => {
                other["battlefield"] = json!([if hit { "Trial Human" } else { crow }]);
                keyword = Some(Haste);
                (3, 3)
            }
            "Kithkin Rabble" => {
                if hit {
                    field.push(crow);
                }
                (1 + n, 1 + n)
            }
            "Konda's Hatamoto" => {
                if hit {
                    field.push("Test Ronin");
                }
                keyword = Some(Vigilance);
                (1 + n, 2 + n * 2)
            }
            "Leonardo, Big Brother" | "Living Lies of Loki" => {
                if hit {
                    field.extend([crow; 2]);
                }
                if p.name == "Living Lies of Loki" {
                    field.push("Trial Human");
                }
                (1 + 2 * n, 3)
            }
            "Leonin Lightbringer" | "Loxodon Punisher" | "Myr Adapter" => {
                field.extend(["Test Gear"; 2]);
                match p.name {
                    "Leonin Lightbringer" => (3 + n, 2 + n),
                    "Loxodon Punisher" => (2 + 4 * n, 2 + 4 * n),
                    _ => (1 + 2 * n, 1 + 2 * n),
                }
            }
            "Maraxus of Keld" => {
                field.extend(["Trial Relic", crow, "Island"]);
                (4 - n, 4 - n)
            }
            "Mogg Squad" => {
                if hit {
                    field.push(crow);
                    other["battlefield"] = json!([crow]);
                }
                (3 - 2 * n, 3 - 2 * n)
            }
            "Moon-Vigil Adherents" => {
                if hit {
                    field.push(crow);
                    side["graveyard"] = json!([crow, "Island"]);
                }
                (1 + 2 * n, 1 + 2 * n)
            }
            "Mobile Homestead" => {
                if hit {
                    field.push(crow);
                }
                keyword = Some(Haste);
                (0, 0)
            }
            _ => panic!("{}", p.name),
        };
        side["battlefield"] = json!(field);
        let mut g = fixture(side, other);
        let src = g.battlefield[0];
        if hit {
            match p.name {
                "Intrepid Ace" => {
                    advance(&mut g, |x| {
                        matches!(x.pending(), Decision::DeclareAttackers { .. })
                    });
                    submit(
                        &mut g,
                        Action::DeclareAttackers {
                            attackers: vec![(src, Target::Player(PlayerId(1)))],
                        },
                    );
                    assert_eq!(g.step, Step::DeclareAttackers);
                }
                "Gray Harbor Merfolk" => g.seat.commanders.push((A, g.battlefield[1])),
                "Maraxus of Keld" => {
                    std::sync::Arc::make_mut(&mut g.objects[g.battlefield[1].0 as usize]).tapped =
                        true
                }
                "Druid of the Spade" => {
                    std::sync::Arc::make_mut(&mut g.objects[g.battlefield[1].0 as usize]).token =
                        true
                }
                "Leonin Lightbringer" | "Loxodon Punisher" | "Myr Adapter" => {
                    for &gear in &g.battlefield[1..] {
                        std::sync::Arc::make_mut(&mut g.objects[gear.0 as usize]).attached_to =
                            Some(src);
                    }
                }
                "Fledgling Osprey" | "Graceblade Artisan" => {
                    let card = g.player(A).hand[0];
                    submit(&mut g, Action::cast(card, vec![Target::Object(src)]));
                }
                _ => {}
            }
            g.refresh();
        }
        if p.name != "Mobile Homestead" {
            stats(&g, pair.0, pair.1);
        }
        if let Some(k) = keyword {
            assert_eq!(kw(&g, k), hit, "{}", p.name);
        }
    }
}
