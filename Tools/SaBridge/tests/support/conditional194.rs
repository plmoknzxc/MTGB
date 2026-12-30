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
        "Adanto Vanguard" | "Elturel Survivors" | "Goblin Glory Chaser" => {
            for lands in [1, 3] {
                let mut g = fixture(
                    json!({"battlefield":["Forest","Island"]}),
                    json!({"battlefield":vec!["Swamp";lands]}),
                );
                let id = g.battlefield[0];
                let (base, t, delta) = match p.name {
                    "Adanto Vanguard" => (1, 1, 2),
                    "Elturel Survivors" => (0, 4, lands as i32),
                    _ => (1, 1, 0),
                };
                stats(&g, base, t);
                assert!(!kw(&g, Menace));
                advance(&mut g, |h| {
                    matches!(h.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut g,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(b))],
                    },
                );
                stats(&g, base + delta, t);
                assert!(!kw(&g, Menace));
                advance(&mut g, |h| h.step == Step::Main2);
                if p.name == "Goblin Glory Chaser" {
                    assert!(kw(&g, Menace));
                    stats(&g, 2, 2)
                } else {
                    stats(&g, base, t)
                }
            }
        }
        "Freya Crescent" => {
            let mut g = fixture(json!({}), json!({}));
            assert!(kw(&g, Flying));
            advance(&mut g, |h| h.active == b && h.step == Step::Main1);
            assert!(!kw(&g, Flying));
            advance(&mut g, |h| h.active == A && h.step == Step::Main1);
            assert!(kw(&g, Flying))
        }
        "Keen-Eyed Curator" => {
            let mut g = fixture(
                json!({"battlefield":vec!["Forest";5],"graveyard":["Forest","Island","Storm Crow","Trial Relic","Shock"]}),
                json!({}),
            );
            let src = g.battlefield[0];
            stats(&g, 3, 3);
            assert!(!kw(&g, Trample));
            let mut yard = g.player(A).graveyard.clone();
            yard.sort_by_key(|&id| g.obj(id).card.name == "Shock");
            for (k, id) in yard.into_iter().enumerate() {
                let mut a = g
                    .legal_actions_of_card(A, src)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                if let Action::Activate {
                    ref mut choices, ..
                } = a
                {
                    choices.targets = vec![vec![Target::Object(id)]]
                }
                submit(&mut g, a);
                assert_eq!(g.player(A).exile.len(), k + 1);
                let v = if k == 4 { 7 } else { 3 };
                stats(&g, v, v);
                assert_eq!(kw(&g, Trample), k == 4)
            }
        }
        "Excavating Anurid" | "Desperate Sentry" => {
            for on in [false, true] {
                let mut yard = if p.name == "Excavating Anurid" {
                    vec!["Forest"; 6]
                } else {
                    vec!["Forest", "Island", "Trial Relic", "Storm Crow"]
                };
                if on {
                    yard.push("Shock")
                }
                let g = fixture(
                    json!({"graveyard":yard}),
                    json!({"graveyard":["Shock","Plains","Trial Shrine"]}),
                );
                if p.name == "Excavating Anurid" {
                    let v = 4 + i32::from(on);
                    stats(&g, v, v);
                    assert_eq!(kw(&g, Vigilance), on)
                } else {
                    stats(&g, if on { 4 } else { 1 }, 2)
                }
            }
        }
        "Uktabi Wildcats" | "Aysen Crusader" | "Faerie Swarm" | "Grand Nagus Zek"
        | "Gatebreaker Ram" => {
            let (support, base, offset) = match p.name {
                "Uktabi Wildcats" => ("Forest", 0, 1),
                "Aysen Crusader" => ("Trial Soldier", 2, 0),
                "Faerie Swarm" => ("Trial blue", 1, 0),
                "Grand Nagus Zek" => ("Trial Treasure", 1, 0),
                _ => ("Trial Gate", 2, 0),
            };
            for n in offset..=3 {
                let mut field = vec![support; n];
                field.push("Island");
                if p.name == "Aysen Crusader" && n > 1 {
                    field[0] = "Trial Warrior"
                }
                let g = fixture(
                    json!({"battlefield":field}),
                    json!({"battlefield":[support,support]}),
                );
                let v = base + n as i32;
                stats(&g, v, v);
                if p.name == "Gatebreaker Ram" {
                    assert_eq!(kw(&g, Vigilance), n >= 2);
                    assert_eq!(kw(&g, Trample), n >= 2)
                }
            }
        }
        "Beasts of Bogardan" => {
            for white in [false, true] {
                let mut g = fixture(
                    json!({"battlefield":["Trial white"]}),
                    json!({"battlefield":[if white{"Trial white"}else{"Trial blue"}]}),
                );
                let v = 3 + i32::from(white);
                stats(&g, v, v);
                if white {
                    let id = g.battlefield[2];
                    std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).token = true;
                    g.refresh();
                    stats(&g, 3, 3)
                }
            }
        }
        "Big Winner" | "Grabby Tabby" | "Croakid Amphibonaut" => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            let k = match p.name {
                "Big Winner" => Trample,
                "Grabby Tabby" => Vigilance,
                _ => Flying,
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
        "Embraal Bruiser" => {
            let mut g = fixture(
                json!({"battlefield":["Trial Relic"],"hand":["Trial Return"]}),
                json!({"battlefield":["Trial Relic"]}),
            );
            assert!(kw(&g, Menace));
            let id = g.battlefield[1];
            cast(&mut g, "Trial Return", Some(id));
            assert!(!kw(&g, Menace))
        }
        "Empty-Shrine Kannushi" => {
            for blue in [false, true] {
                let g = fixture(
                    json!({"battlefield":[if blue{"Trial blue"}else{"Trial green"}]}),
                    json!({"battlefield":["Trial blue","Trial white","Trial red"]}),
                );
                let id = g.battlefield[0];
                for (index, protected) in [(2, blue), (3, true), (4, false)] {
                    assert_eq!(
                        g.damage_would_be_prevented(g.battlefield[index], Target::Object(id), true),
                        protected
                    )
                }
            }
        }
        "Liu Bei, Lord of Shu" => {
            let guan = "Guan Yu, Sainted Warrior";
            let zhang = "Zhang Fei, Fierce Warrior";
            for field in [vec![], vec![guan], vec![zhang], vec![guan, zhang]] {
                let g = fixture(
                    json!({"battlefield":field}),
                    json!({"battlefield":[guan,zhang]}),
                );
                let add = if field.is_empty() { 0 } else { 2 };
                stats(&g, 2 + add, 4 + add)
            }
        }
        "Trueheart Duelist" => {
            let mut g = fixture(json!({}), json!({"battlefield":vec!["Runeclaw Bear";3]}));
            let id = g.battlefield[0];
            let attackers = g.battlefield[1..].to_vec();
            advance(&mut g, |h| {
                h.active == b && matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: attackers.iter().map(|&c| (c, Target::Player(A))).collect(),
                },
            );
            advance(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            for n in 1..=3 {
                let blocks = attackers[..n].iter().map(|&c| (id, c)).collect();
                assert_eq!(
                    g.clone()
                        .submit(A, Action::DeclareBlockers { blocks })
                        .is_ok(),
                    n <= 2
                )
            }
        }
        "Angelic Cub" => {
            let mut g = fixture(
                json!({"battlefield":["Forest","Forest","Forest"],"hand":vec!["Giant Growth";3]}),
                json!({}),
            );
            let id = g.battlefield[0];
            for turn in 1..=3 {
                cast(&mut g, "Giant Growth", Some(id));
                assert_eq!(kw(&g, Flying), turn == 3);
                advance(&mut g, |h| h.active == b && h.step == Step::Main1);
                stats(&g, 1 + turn, 1 + turn);
                if turn < 3 {
                    advance(&mut g, |h| h.active == A && h.step == Step::Main1)
                }
            }
        }
        "Twinblade Paladin" => {
            for life in [24, 25, 26] {
                let g = fixture(json!({"life":life}), json!({"life":27}));
                assert_eq!(kw(&g, DoubleStrike), life >= 25)
            }
        }
        _ => panic!("missing condition {}", p.name),
    }
}
