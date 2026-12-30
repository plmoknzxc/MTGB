use super::*;
use mtg_engine::decision::Purpose;

fn from_hand(g: &Game, who: PlayerId, name: &str) -> ObjectId {
    *g.player(who)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap()
}
fn discard(g: &mut Game) {
    let id = from_hand(g, A, "Wild Guess");
    let mut act = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. }))
        .unwrap();
    if let Action::Cast { choices, .. } = &mut act {
        choices.discard = vec![from_hand(g, A, "Forest")];
    }
    g.submit(A, act).unwrap();
}

pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    let price = match kind {
        "engineer" | "life" => 2,
        "sky" => 2,
        "worship" | "general" => 3,
        "myr" | "slide" | "cairn" | "haven" => 1,
        _ => 0,
    };
    for yes in [false, true] {
        let mut amount = if yes { p.chain.unwrap().ops[0].1 } else { 0 };
        let mut field = vec![p.name, "Trial Blank"];
        let mut away = vec!["Trial Blank", "Ornithopter", "Mountain"];
        let mut grave = vec![];
        let mut their_grave = vec![];
        let hand = match kind {
            "second_draw" => vec!["Trial Study", "Trial Draw"],
            "damage" => vec!["Shock", "Trial Ward"],
            "aura" | "enchant" | "attached" | "skald" => {
                vec!["Holy Strength", "Trial Mark", "Trial Blank", "Trial Remove"]
            }
            "hero" | "target" => vec!["Trial Mark"],
            "ability" => vec![],
            "kicker" => vec!["Ardent Soldier"],
            "opponent" => vec!["Trial Draw"],
            "scar" => vec!["Trial Scar", "Trial Mark"],
            "discard" | "haven" | "cairn" => vec!["Wild Guess", "Wild Guess", "Forest", "Forest"],
            "life" => vec!["Trial Ward"],
            "shrine" => {
                grave.push("Trial Stone");
                their_grave.push("Trial Stone");
                amount = if yes { 2 } else { 0 };
                vec!["Trial Stone", "Trial Blank"]
            }
            "pianist" => {
                amount = if yes { 3 } else { 1 };
                vec!["Trial Five", "Trial Ward"]
            }
            _ => vec!["Trial Stone", "Trial Blank", "Memnite"],
        };
        match kind {
            "merfolk" => field.extend(["Merfolk of the Pearl Trident"; 2]),
            "ability" => away.extend(["Tormod's Crypt"; 2]),
            "pianist" => field.extend(["Forest"; 5]),
            "worship" | "general" | "engineer" | "sky" | "life" | "myr" | "slide" => {
                field.extend(["Island", "Plains", "Forest"])
            }
            "cairn" | "haven" | "discard" => {
                field.extend(["Mountain", "Mountain", "Mountain", "Mountain", "Plains"])
            }
            "damage" => field.push("Mountain"),
            "aura" | "attached" | "skald" | "enchant" => field.push("Plains"),
            "kicker" => field.extend(["Plains"; 4]),
            _ => {}
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":hand,"battlefield":field,"graveyard":grave,"library":vec!["Island";16]},
        {"hand":["Trial Ward","Trial Mark","Opt","Trial Flash"],"battlefield":away,"graveyard":their_grave,"library":vec!["Island";16]}],
        "start":{"active":0,"turn":4,"phase":"main1"}})).unwrap()).unwrap();
        let src = g.battlefield[0];
        let other = g.battlefield[1];
        let rival = g.battlefield[field.len()];
        let mut under = 0;
        let mut trigger = yes || price > 0;
        match kind {
            "second_draw" => {
                submit(&mut g, if yes { "Trial Study" } else { "Trial Draw" }, None);
                resolve(&mut g);
            }
            "second_spell" => {
                submit(&mut g, "Trial Stone", None);
                resolve(&mut g);
                if yes {
                    submit(&mut g, "Memnite", None);
                    under = 1;
                }
            }
            "damage" => {
                submit(
                    &mut g,
                    if yes { "Shock" } else { "Trial Ward" },
                    yes.then_some(rival),
                );
                resolve(&mut g);
            }
            "aura" | "attached" | "enchant" | "hero" => {
                if kind == "enchant" && !yes {
                    submit(&mut g, "Trial Blank", None);
                } else {
                    submit(
                        &mut g,
                        if kind == "hero" {
                            "Trial Mark"
                        } else {
                            "Holy Strength"
                        },
                        Some(if yes && kind != "enchant" { src } else { other }),
                    );
                }
                if kind == "attached" {
                    assert_eq!(g.stack.len(), 1);
                    resolve(&mut g);
                } else {
                    under = 1;
                }
            }
            "target" | "opponent" => {
                if yes {
                    pass(&mut g);
                    let id = from_hand(
                        &g,
                        B,
                        if kind == "target" {
                            "Trial Mark"
                        } else {
                            "Trial Flash"
                        },
                    );
                    g.submit(
                        B,
                        Action::cast(
                            id,
                            if kind == "target" {
                                vec![Target::Object(other)]
                            } else {
                                vec![]
                            },
                        ),
                    )
                    .unwrap();
                } else if kind == "target" {
                    submit(&mut g, "Trial Mark", Some(other));
                } else {
                    submit(&mut g, "Trial Draw", None);
                }
                if kind == "opponent" {
                    resolve(&mut g);
                } else {
                    under = 1;
                }
            }
            "ability" => {
                until(&mut g, |g| g.active == B && g.step == Step::Main1);
                let mana = g.battlefield[field.len() + 2];
                let act = g
                    .legal_mana_actions(B, &|x| x == mana)
                    .into_iter()
                    .next()
                    .unwrap();
                g.submit(B, act).unwrap();
                assert!(g.stack.is_empty());
                if yes {
                    let id = *g.battlefield.last().unwrap();
                    let act = g
                        .legal_actions_of_card(B, id)
                        .into_iter()
                        .find(|a| matches!(a, Action::Activate { .. }))
                        .unwrap();
                    g.submit(B, act).unwrap();
                    under = 1;
                }
            }
            "kicker" => {
                let id = from_hand(&g, A, "Ardent Soldier");
                let act = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a,Action::Cast{choices,..} if choices.kicked==yes))
                    .unwrap();
                g.submit(A, act).unwrap();
                under = 1;
            }
            "skald" | "blocked" | "merfolk" | "general" | "worship" => {
                if kind == "skald" && yes {
                    submit(&mut g, "Holy Strength", Some(src));
                    resolve(&mut g);
                }
                until(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                let ids = match kind {
                    "merfolk" if yes => vec![g.battlefield[2], g.battlefield[3]],
                    "merfolk" => vec![other],
                    _ => vec![src],
                };
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: ids.into_iter().map(|x| (x, Target::Player(B))).collect(),
                    },
                )
                .unwrap();
                if kind == "blocked" {
                    until(&mut g, |g| {
                        matches!(g.pending(), Decision::DeclareBlockers { .. })
                    });
                    let blocks = if yes {
                        vec![(rival, src), (g.battlefield[field.len() + 1], src)]
                    } else {
                        vec![]
                    };
                    g.submit(B, Action::DeclareBlockers { blocks }).unwrap();
                }
                if matches!(kind, "general" | "worship") {
                    until(&mut g, |g| g.active == B && g.step == Step::Main1);
                    until(&mut g, |g| g.active == A && !g.stack.is_empty());
                    assert!(!g.obj(src).tapped);
                }
            }
            "scar" => {
                submit(
                    &mut g,
                    if yes { "Trial Scar" } else { "Trial Mark" },
                    Some(rival),
                );
                resolve(&mut g);
                if yes {
                    amount = 3;
                }
            }
            "discard" | "cairn" | "haven" => {
                discard(&mut g);
                under = 1;
                trigger = true;
                if kind == "discard" {
                    amount = 1;
                }
            }
            "life" => {
                submit(&mut g, "Trial Ward", None);
                resolve(&mut g);
            }
            "myr" | "engineer" | "slide" | "sky" => {
                let mut miss = g.clone();
                submit(&mut miss, "Trial Blank", None);
                assert_eq!(miss.stack.len(), 1);
                submit(&mut g, "Trial Stone", None);
                under = 1;
            }
            "pianist" | "shrine" => {
                submit(
                    &mut g,
                    match (kind, yes) {
                        ("pianist", true) => "Trial Five",
                        ("pianist", false) => "Trial Ward",
                        (_, true) => "Trial Stone",
                        _ => "Trial Blank",
                    },
                    None,
                );
                under = 1;
                trigger = true;
            }
            _ => panic!("{kind}"),
        }
        assert_eq!(
            g.stack.len(),
            under + usize::from(trigger),
            "{} {yes} {:?}",
            p.name,
            g.pending()
        );
        assert!(tokens(&g).is_empty());
        if trigger {
            let top = g.stack.last().unwrap();
            assert_eq!((top.source, top.controller), (src, A));
            if kind == "skald" {
                let mut stripped = g.clone();
                let aura = *stripped.battlefield.last().unwrap();
                submit(&mut stripped, "Trial Remove", Some(aura));
                resolve(&mut stripped);
                resolve(&mut stripped);
                assert!(tokens(&stripped).is_empty());
                let mut departed = g.clone();
                submit(&mut departed, "Trial Remove", Some(src));
                resolve(&mut departed);
                resolve(&mut departed);
                check_count(&mut departed, p, 1);
            }
            resolve(&mut g);
            if price > 0 {
                let tapped = |s: &Game| s.battlefield.iter().filter(|&&x| s.obj(x).tapped).count();
                let before = tapped(&g);
                assert!(
                    matches!(
                        g.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::PayCost,
                            ..
                        }
                    ),
                    "{:?}",
                    g.pending()
                );
                g.submit(
                    A,
                    Action::PickOptions {
                        picks: vec![usize::from(!yes)],
                    },
                )
                .unwrap();
                assert_eq!(tapped(&g) - before, if yes { price } else { 0 });
            }
        }
        assert_eq!(g.stack.len(), under);
        if kind == "engineer" && yes {
            let made = tokens(&g);
            assert_eq!(made.len(), 1);
            let id = made[0];
            assert_eq!(g.card_view(id).power, Some(1));
            resolve(&mut g);
            assert_eq!(
                (g.card_view(id).power, g.card_view(id).toughness),
                (Some(2), Some(2))
            );
            continue;
        }
        check_count(&mut g, p, amount);
        if yes && kind == "second_spell" {
            let drone = tokens(&g)[0];
            assert!(!g.can_block(drone, rival));
            assert!(g.can_block(drone, g.battlefield[field.len() + 1]));
            resolve(&mut g);
            submit(&mut g, "Trial Blank", None);
            assert_eq!(g.stack.len(), 1);
        }
        if kind == "discard" {
            resolve(&mut g);
            discard(&mut g);
            assert_eq!(g.stack.len(), 1);
            resolve(&mut g);
            assert_eq!(tokens(&g).len(), 1);
        }
        if kind == "ability" && yes {
            resolve(&mut g);
            until(&mut g, |g| g.priority == Some(B));
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Tormod's Crypt")
                .unwrap();
            let act = g
                .legal_actions_of_card(B, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(B, act).unwrap();
            assert_eq!(g.stack.len(), 1);
            assert_eq!(tokens(&g).len(), 1);
        }
    }
}
