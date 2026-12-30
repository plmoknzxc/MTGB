//! Board-wide continuous bonuses. Compare both controllers and remove the
//! source in the same game, so a lingering modification cannot pass.
use super::A;
use mtg_engine::{card::CounterKind, scenario, Action, CardDb, Game, ObjectId, Target};
use serde_json::json;

const ANIMALS: &[&str] = &[
    "Spider", "Boar", "Bat", "Bear", "Bird", "Cat", "Dog", "Frog", "Jackal", "Lizard", "Mouse",
    "Otter", "Rabbit", "Raccoon", "Rat", "Squirrel", "Turtle", "Wolf",
];

pub(super) fn db() -> CardDb {
    let mut support = vec![];
    for (label, cost, types) in [
        ("Machine", "1", "Artifact Creature Construct"),
        ("Ship", "1", "Artifact Creature Spacecraft"),
        ("Barbarian", "1", "Creature Barbarian"),
        ("Snake", "1", "Creature Snake"),
        ("Soldier", "1", "Creature Soldier"),
        ("Hero", "1", "Legendary Creature Human"),
        ("Werewolf", "1", "Creature Werewolf"),
        ("Snow", "1", "Snow Creature Human"),
        ("Zombie", "1", "Creature Zombie"),
        ("Both", "1", "Snow Creature Zombie"),
        ("Black", "B", "Creature Human"),
        ("Green", "G", "Creature Human"),
        ("White", "W", "Creature Human"),
        ("Blue", "U", "Creature Human"),
        ("Red", "R", "Creature Human"),
        ("BG", "B G", "Creature Human"),
        ("WB", "W B", "Creature Human"),
        ("UR", "U R", "Creature Human"),
        ("Blank", "1", "Creature Human"),
    ] {
        support.push(format!(
            "Name:Probe {label}\nManaCost:{cost}\nTypes:{types}\nPT:2/2"
        ));
    }
    for kind in ANIMALS {
        support.push(format!(
            "Name:Probe {kind}\nManaCost:1\nTypes:Creature {kind}\nPT:2/2"
        ));
    }
    support.push("Name:Probe Shrine\nManaCost:1\nTypes:Enchantment".into());
    mtgb_sa::catalog_db(&support.iter().map(String::as_str).collect::<Vec<_>>())
}

fn board(db: &mut CardDb, n: &str, ours: &[&str], opposing: &[&str], extra_hand: &[&str]) -> Game {
    let mut own = vec![n];
    own.extend(ours);
    own.extend(["Island", "Island"]);
    let mut hand = vec!["Boomerang"];
    hand.extend(extra_hand);
    let spec = json!({"name":n,
      "players":[{"battlefield":own,"hand":hand,"library":["Island","Island"]},
                 {"battlefield":opposing,"library":["Forest","Forest"]}],
      "start":{"turn":4,"active":0,"phase":"main1"}});
    scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap()
}

fn remove(g: &mut Game, id: ObjectId) {
    super::cast(g, "Boomerang", vec![Target::Object(id)]);
    super::resolve(g);
    assert!(!g.battlefield.contains(&id));
    assert!(g
        .player(A)
        .hand
        .iter()
        .any(|&x| g.obj(x).moved_from == Some(id)));
}
fn verify_card(g: &Game, id: ObjectId, p: i32, t: i32, grants: &[&str]) {
    let v = g.card_view(id);
    assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{}", v.name);
    let mut actual: Vec<_> = v.keywords.iter().map(|k| format!("{k:?}")).collect();
    let mut expected = grants.to_vec();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "{}", v.name);
}
fn counter(g: &mut Game, id: ObjectId, k: &str, count: i32) {
    std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
        .counters
        .insert(CounterKind::parse(k), count);
    g.refresh();
}

pub(super) fn verify(db: &mut CardDb, n: &str) -> bool {
    match n {
        "Boon of the Spirit Realm"
        | "Call for Unity"
        | "Comforting Counsel"
        | "Quest for the Goblin Lord"
        | "Beastmaster Ascension" => {
            let (k, limit, p, t) = match n {
                "Boon of the Spirit Realm" => ("BLESSING", 0, 1, 1),
                "Call for Unity" => ("UNITY", 0, 1, 1),
                "Comforting Counsel" => ("GROWTH", 5, 3, 3),
                "Quest for the Goblin Lord" => ("QUEST", 5, 2, 0),
                _ => ("QUEST", 7, 5, 5),
            };
            let mut g = board(db, n, &["Probe Blank"], &["Probe Blank"], &[]);
            let ids = g.battlefield.clone();
            for count in if limit == 0 {
                [0, 1, 2, 0, 3]
            } else {
                [limit - 1, limit, limit + 1, limit - 1, limit]
            } {
                counter(&mut g, ids[0], k, count);
                let x = if limit == 0 {
                    count
                } else {
                    i32::from(count >= limit)
                };
                verify_card(&g, ids[1], 2 + p * x, 2 + t * x, &[]);
                verify_card(&g, ids[4], 2, 2, &[]);
            }
            remove(&mut g, ids[0]);
            verify_card(&g, ids[1], 2, 2, &[]);
        }
        "Hallowed Haunting" | "Jetmir, Nexus of Revels" | "Fecund Greenshell" => {
            let (filler, counts): (&str, &[usize]) = match n {
                "Hallowed Haunting" => ("Probe Shrine", &[5, 6, 7]),
                "Fecund Greenshell" => ("Island", &[7, 8, 9]),
                _ => ("Probe Blank", &[0, 1, 3, 4, 6, 7, 8]),
            };
            for &c in counts {
                let mut own = vec!["Probe Blank"];
                own.extend(vec![filler; c]);
                let mut g = board(db, n, &own, &["Probe Blank", filler], &[]);
                let ids = g.battlefield.clone();
                let mut grants = vec![];
                let (p, t) = match n {
                    "Hallowed Haunting" => {
                        if c + 1 >= 7 {
                            grants.extend(["Flying", "Vigilance"]);
                        }
                        (0, 0)
                    }
                    "Fecund Greenshell" => {
                        let d = if c + 2 >= 10 { 2 } else { 0 };
                        verify_card(&g, ids[0], 4 + d, 6 + d, &["Reach"]);
                        (d, d)
                    }
                    _ => {
                        for (limit, kw) in [(3, "Vigilance"), (6, "Trample"), (9, "DoubleStrike")] {
                            if c + 2 >= limit {
                                grants.push(kw);
                            }
                        }
                        let d = grants.len() as i32;
                        verify_card(&g, ids[0], 5 + d, 4, &grants);
                        (d, 0)
                    }
                };
                verify_card(&g, ids[1], 2 + p, 2 + t, &grants);
                verify_card(&g, ids[c + 4], 2, 2, &[]);
                remove(&mut g, ids[0]);
                verify_card(&g, ids[1], 2, 2, &[]);
            }
        }
        "Lost in the Maze" | "Saryth, the Viper's Fang" | "Zegana, Utopian Speaker" => {
            let mut g = board(
                db,
                n,
                &["Probe Blank", "Probe Blank"],
                &["Probe Blank"],
                &[],
            );
            let ids = g.battlefield.clone();
            let counters = n.starts_with("Zegana");
            for &id in &[ids[1], ids[5]] {
                if counters {
                    counter(&mut g, id, "P1P1", 1);
                } else {
                    std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
                }
            }
            g.refresh();
            let saryth = n.starts_with("Saryth");
            let x = 2 + i32::from(counters);
            verify_card(
                &g,
                ids[1],
                x,
                x,
                if saryth {
                    &["Deathtouch"]
                } else if counters {
                    &["Trample"]
                } else {
                    &["Hexproof"]
                },
            );
            verify_card(&g, ids[2], 2, 2, if saryth { &["Hexproof"] } else { &[] });
            verify_card(&g, ids[5], x, x, &[]);
            if saryth {
                verify_card(&g, ids[0], 3, 4, &[]);
            }
            remove(&mut g, ids[0]);
            verify_card(&g, ids[1], x, x, &[]);
            verify_card(&g, ids[2], 2, 2, &[]);
        }
        "Toby, Beastie Befriender" | "Elder Arthur Maxson" | "Koll, the Forgemaster" => {
            let mut g = board(
                db,
                n,
                &[
                    "Probe Blank",
                    "Plains",
                    "Plains",
                    "Plains",
                    "Plains",
                    "Plains",
                    "Bonesplitter",
                ],
                &[],
                &["Raise the Alarm", "Raise the Alarm"],
            );
            let ids = g.battlefield.clone();
            let tokens = |g: &Game| {
                g.battlefield
                    .iter()
                    .copied()
                    .filter(|&id| g.obj(id).token)
                    .collect::<Vec<_>>()
            };
            for count in [2, 4] {
                super::cast(&mut g, "Raise the Alarm", vec![]);
                super::resolve(&mut g);
                assert_eq!(tokens(&g).len(), count);
                verify_card(&g, ids[1], 2, 2, &[]);
                for id in tokens(&g) {
                    verify_card(
                        &g,
                        id,
                        1,
                        1,
                        match n {
                            "Elder Arthur Maxson" => &["Training"],
                            "Toby, Beastie Befriender" if count == 4 => &["Flying"],
                            _ => &[],
                        },
                    );
                }
            }
            if n.starts_with("Koll") {
                let target = tokens(&g)[0];
                let action=g.legal_actions_of_card(A,ids[7]).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().copied().eq([Target::Object(target)]))).unwrap();
                g.submit(A, action).unwrap();
                super::resolve(&mut g);
                verify_card(&g, target, 4, 2, &[]);
            }
            remove(&mut g, ids[0]);
            for (i, id) in tokens(&g).into_iter().enumerate() {
                verify_card(
                    &g,
                    id,
                    if n.starts_with("Koll") && i == 0 {
                        3
                    } else {
                        1
                    },
                    1,
                    &[],
                );
            }
        }
        _ => {
            let (matched, p, t, grants, both): (&[&str], i32, i32, &[&str], bool) = match n {
                "Alibou, Ancient Witness" => (&["Machine"], 0, 0, &["Haste"], false),
                "Balthor the Stout" => (&["Barbarian"], 1, 1, &[], true),
                "Captain Kirk, Boldly Going" => (&["Ship"], 3, 3, &[], false),
                "Creakwood Liege" => (&["Green", "Black", "BG"], 1, 1, &[], false),
                "Deathbringer Liege" => (&["White", "Black", "WB"], 1, 1, &[], false),
                "Mindwrack Liege" => (&["Red", "Blue", "UR"], 1, 1, &[], false),
                "Depthshaker Titan" => (&["Machine"], 0, 0, &["Melee", "Trample", "Haste"], false),
                "Ethrimik, Imagined Fiend" => (&["Blank"], 1, 1, &[], false),
                "Full Moon's Rise" => (&["Werewolf"], 1, 0, &["Trample"], false),
                "Mobilization" => (&["Soldier"], 0, 0, &["Vigilance"], true),
                "Narfi, Betrayer King" => (&["Zombie", "Snow", "Both"], 1, 1, &[], false),
                "Nylea, God of the Hunt" => (&["Blank"], 0, 0, &["Trample"], false),
                "Samut, Tyrant Smasher" => (&["Blank"], 0, 0, &["Haste"], false),
                "Seshiro the Anointed" => (&["Snake"], 2, 2, &[], false),
                "Shanid, Sleepers' Scourge" => (&["Hero"], 0, 0, &["Menace"], false),
                "Spider-Ham, Peter Porker" => (ANIMALS, 1, 1, &[], false),
                "Smoke Bomb" => (&["Blank"], 0, 0, &["Shroud"], true),
                _ => return false,
            };
            for &label in matched {
                let test = format!("Probe {label}");
                let mut g = board(db, n, &[&test, "Probe Blank"], &[&test], &[]);
                let ids = g.battlefield.clone();
                let factor = if matches!(label, "BG" | "WB" | "UR") {
                    2
                } else {
                    1
                };
                verify_card(&g, ids[1], 2 + p * factor, 2 + t * factor, grants);
                if label == "Blank" {
                    verify_card(&g, ids[2], 2 + p, 2 + t, grants);
                } else {
                    verify_card(&g, ids[2], 2, 2, &[]);
                }
                if both {
                    verify_card(&g, ids[5], 2 + p, 2 + t, grants);
                } else {
                    verify_card(&g, ids[5], 2, 2, &[]);
                }
                match n {
                    "Alibou, Ancient Witness" => verify_card(&g, ids[0], 4, 5, &[]),
                    "Narfi, Betrayer King" => verify_card(&g, ids[0], 4, 3, &[]),
                    "Creakwood Liege" | "Balthor the Stout" | "Spider-Ham, Peter Porker" => {
                        verify_card(&g, ids[0], 2, 2, &[])
                    }
                    "Mindwrack Liege" | "Ethrimik, Imagined Fiend" => {
                        verify_card(&g, ids[0], 4, 4, &[])
                    }
                    "Deathbringer Liege" | "Seshiro the Anointed" => {
                        verify_card(&g, ids[0], 3, 4, &[])
                    }
                    _ => {}
                }
                remove(&mut g, ids[0]);
                for i in [1, 2, 5] {
                    verify_card(&g, ids[i], 2, 2, &[]);
                }
            }
        }
    }
    true
}
