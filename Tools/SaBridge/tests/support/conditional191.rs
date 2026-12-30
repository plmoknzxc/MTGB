//! Independent Oracle expectations for hand, battlefield and graveyard conditions.
use super::*;
use mtg_engine::card::Keyword;

pub(super) fn check(db: &mut mtg_engine::CardDb, p: &Printing) -> bool {
    let fixture = |db: &mut mtg_engine::CardDb,
                   mut side: serde_json::Value,
                   other: serde_json::Value| {
        let mut cards = vec![json!(p.name)];
        if let Some(extra) = side["battlefield"].as_array() {
            cards.extend(extra.iter().cloned());
        }
        side["battlefield"] = json!(cards);
        side["library"] = json!(["Island", "Forest", "Swamp"]);
        let state=serde_json::from_value(json!({"name":p.name,"players":[side,other],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        scenario::build(db, &state).unwrap()
    };
    let stats = |g: &Game, x: i32, y: i32| {
        let c = g.card_view(g.battlefield[0]);
        assert_eq!((c.power, c.toughness), (Some(x), Some(y)), "{}", p.name)
    };
    for n in [0usize, 1, 3] {
        match p.name {
            "Barrow Naughty" => {
                let g = fixture(
                    db,
                    json!({"battlefield":vec!["Cloud Sprite";n]}),
                    json!({"battlefield":["Cloud Sprite"]}),
                );
                assert_eq!(
                    g.card_view(g.battlefield[0])
                        .keywords
                        .contains(&Keyword::Lifelink),
                    n > 0
                );
                stats(&g, 1, 3);
            }
            "Enemy of Enlightenment" => {
                let g = fixture(
                    db,
                    json!({"hand":["Island","Plains"]}),
                    json!({"hand":vec!["Forest";n]}),
                );
                stats(&g, 5 - n as i32, 5 - n as i32);
            }
            "Slithering Shade" => {
                let mut g = fixture(
                    db,
                    json!({"hand":vec!["Forest";n],"battlefield":["Runeclaw Bear"]}),
                    json!({}),
                );
                for _ in 0..20 {
                    if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                        break;
                    }
                    let (player, a) = scenario::default_answer(&g).unwrap();
                    g.submit(player, a).unwrap();
                }
                assert!(matches!(g.pending(), Decision::DeclareAttackers { .. }));
                assert_eq!(
                    g.submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(g.battlefield[0], Target::Player(PlayerId(1)))]
                        }
                    )
                    .is_ok(),
                    n == 0
                );
            }
            "Vengeful Firebrand" => {
                let g = fixture(
                    db,
                    json!({"graveyard":vec!["Goblin Piker";n]}),
                    json!({"graveyard":["Goblin Piker"]}),
                );
                assert_eq!(
                    g.card_view(g.battlefield[0])
                        .keywords
                        .contains(&Keyword::Haste),
                    n > 0
                );
            }
            "Consuming Aberration" => {
                let g = fixture(
                    db,
                    json!({"graveyard":["Forest","Swamp","Island"]}),
                    json!({"graveyard":vec!["Forest";n+1]}),
                );
                stats(&g, n as i32 + 1, n as i32 + 1);
            }
            "Kor Spiritdancer" => {
                let mut g = fixture(
                    db,
                    json!({"hand":vec!["Holy Strength";n],"battlefield":["Plains","Plains","Plains","Runeclaw Bear"]}),
                    json!({}),
                );
                let target = g.battlefield[0];
                stats(&g, 0, 2);
                for k in 1..=n as i32 {
                    let a = *g
                        .player(A)
                        .hand
                        .iter()
                        .find(|&&x| g.obj(x).card.name == "Holy Strength")
                        .unwrap();
                    g.submit(A, Action::cast(a, vec![Target::Object(target)]))
                        .unwrap();
                    for _ in 0..40 {
                        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                            break;
                        }
                        let (w, a) = scenario::default_answer(&g).unwrap();
                        g.submit(w, a).unwrap();
                    }
                    stats(&g, 3 * k, 2 + 4 * k);
                }
            }
            "Sedge Troll" => {
                let g = fixture(
                    db,
                    json!({"battlefield":vec!["Swamp";n]}),
                    json!({"battlefield":["Swamp"]}),
                );
                let v = 2 + i32::from(n > 0);
                stats(&g, v, v);
            }
            "Knight of the Reliquary" => {
                let mut yard = vec!["Forest"; n];
                yard.push("Runeclaw Bear");
                let g = fixture(
                    db,
                    json!({"graveyard":yard}),
                    json!({"graveyard":["Forest"]}),
                );
                stats(&g, n as i32 + 2, n as i32 + 2);
            }
            _ => return false,
        }
    }
    true
}
