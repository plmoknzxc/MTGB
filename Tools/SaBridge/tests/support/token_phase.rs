use super::*;

fn cast(g: &mut Game, name: &str, target: Option<ObjectId>) {
    submit(g, name, target);
    resolve(g);
}
fn advance(g: &mut Game, seat: PlayerId, phase: Step) {
    until(g, |s| s.active == seat && s.step == phase);
}
pub fn verify(db: &mut CardDb, p: &Printing, kind: &str) {
    for yes in [false, true] {
        let mut field = vec![p.name];
        let mut away = vec![];
        let hand = match kind {
            "angel" | "griffin" => vec!["Trial Ward"; 4],
            "cat" => vec!["Shuko"; 2],
            "aura" => vec!["Pacifism", "Trial Remove"],
            "lost" => vec!["Shock"],
            "power" | "beetle" => vec!["Trial Mark"],
            "discard" => vec!["Wild Guess", "Forest"],
            "thalisse" => vec!["Raise the Alarm"],
            "descend" => vec!["Trial Draw", "Trial Remove"],
            "rootha" => vec!["Revitalize", "Trial Ward"],
            _ => vec!["Trial Remove"],
        };
        let mut count = i32::from(yes);
        let mut seat = A;
        let mut phase = Step::End;
        match kind {
            "forest" | "shrine" | "cat" | "zombies" | "dragon" => {
                phase = Step::Upkeep;
                if kind == "dragon" {
                    field.extend(vec!["Forest"; if yes { 6 } else { 5 }]);
                }
                if kind == "shrine" {
                    if yes {
                        field.push("Trial Shrine");
                    }
                    count = 1 + i32::from(yes);
                }
                if kind == "zombies" {
                    field.extend(vec!["Walking Corpse"; if yes { 5 } else { 1 }]);
                    count *= 2;
                }
                if kind == "cat" {
                    field.extend(["Plains"; 2]);
                    count *= 2;
                }
                if kind == "forest" {
                    count = 1;
                }
            }
            "snake" | "aura" | "lost" | "kraken" | "pastures" => {
                seat = B;
                phase = Step::Upkeep;
                if kind == "snake" && !yes {
                    field.push("Trial Snake");
                }
                if kind == "aura" {
                    field.extend(["Plains"; 2]);
                }
                if kind == "lost" {
                    field.push("Mountain");
                }
                if kind == "kraken" {
                    count = 1;
                }
                if kind == "pastures" {
                    away.push("Forest");
                    if !yes {
                        field.push("Forest");
                    }
                }
            }
            "demon" => field.extend(vec!["Trial Blank"; if yes { 1 } else { 2 }]),
            "lands" => {
                if yes {
                    away.push("Forest");
                }
            }
            "jadar" => {
                if !yes {
                    field.push("Trial Decay");
                }
            }
            "pirate" | "thopter" | "rootha" | "smelter" => {
                phase = Step::BeginCombat;
                if kind == "rootha" {
                    field.extend(["Mountain", "Plains", "Plains", "Plains"]);
                } else if kind == "smelter" {
                    field.extend(["Forest", "Memnite"]);
                } else {
                    count = 1
                }
            }
            "discard" => field.extend(["Mountain"; 2]),
            "descend" => field.push("Trial Blank"),
            "sami" => field.extend(["Memnite"; 2]),
            "thalisse" => {
                field.extend(["Plains"; 2]);
                count *= 2
            }
            "lizard" => seat = B,
            "raid" | "power" | "angel" | "griffin" | "beetle" => {}
            _ => panic!("{kind}"),
        }
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":hand,"battlefield":field,"library":vec!["Island";16]},
        {"hand":["Memnite"],"battlefield":away,"library":vec!["Island";16]}],
        "start":{"active":0,"turn":4,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        let src = g.battlefield[0];
        match kind {
            "lost" if yes => {
                let spell = *g
                    .player(A)
                    .hand
                    .iter()
                    .find(|&&x| g.obj(x).card.name == "Shock")
                    .unwrap();
                g.submit(A, Action::cast(spell, vec![Target::Player(A)]))
                    .unwrap();
                resolve(&mut g);
            }
            "angel" | "griffin" => {
                for _ in 0..(if kind == "angel" { 3 } else { 2 }) + usize::from(yes) {
                    cast(&mut g, "Trial Ward", None);
                }
            }
            "descend" => {
                if yes {
                    let id = g.battlefield[1];
                    cast(&mut g, "Trial Remove", Some(id));
                } else {
                    cast(&mut g, "Trial Draw", None);
                }
            }
            "power" | "beetle" if yes => cast(&mut g, "Trial Mark", Some(src)),
            "sami" | "raid" => {
                until(&mut g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                let ids = if kind == "raid" {
                    if yes {
                        vec![src]
                    } else {
                        vec![]
                    }
                } else {
                    g.battlefield[1..2 + usize::from(yes)].to_vec()
                };
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: ids.into_iter().map(|id| (id, Target::Player(B))).collect(),
                    },
                )
                .unwrap();
            }
            "thalisse" if yes => cast(&mut g, "Raise the Alarm", None),
            "rootha" if yes => {
                cast(&mut g, "Revitalize", None);
                cast(&mut g, "Trial Ward", None);
            }
            "aura" if yes => cast(&mut g, "Pacifism", Some(src)),
            "cat" if yes => {
                for _ in 0..2 {
                    cast(&mut g, "Shuko", None);
                    let id = *g.battlefield.last().unwrap();
                    let a = g
                        .legal_actions_of_card(A, id)
                        .into_iter()
                        .find(|a| matches!(a, Action::Activate { .. }))
                        .unwrap();
                    g.submit(A, a).unwrap();
                    resolve(&mut g);
                }
            }
            "discard" if yes => {
                let id = *g
                    .player(A)
                    .hand
                    .iter()
                    .find(|&&x| g.obj(x).card.name == "Wild Guess")
                    .unwrap();
                let a = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                g.submit(A, a).unwrap();
                resolve(&mut g);
            }
            "lizard" => {
                advance(&mut g, B, Step::Main1);
                if !yes {
                    g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
                        .unwrap();
                    resolve(&mut g);
                }
            }
            _ => {}
        }
        if phase == Step::Upkeep && seat == A {
            advance(&mut g, B, Step::Main1);
        }
        advance(&mut g, seat, phase);
        if count == 0
            && !matches!(
                kind,
                "lands" | "zombies" | "cat" | "beetle" | "thalisse" | "smelter"
            )
        {
            assert!(g.stack.is_empty(), "{} invalid trigger", p.name);
            continue;
        }
        assert_eq!(g.stack.len(), 1, "{} {yes}", p.name);
        assert_eq!(g.stack[0].source, src);
        if yes && matches!(kind, "dragon" | "demon" | "aura") {
            let mut lost = g.clone();
            if lost.active == B {
                pass(&mut lost);
            }
            cast(
                &mut lost,
                "Trial Remove",
                Some(if kind == "aura" {
                    *g.battlefield.last().unwrap()
                } else {
                    g.battlefield[1]
                }),
            );
            resolve(&mut lost);
            assert!(tokens(&lost).is_empty());
        }
        resolve(&mut g);
        if kind == "smelter" {
            g.submit(
                A,
                Action::PickOptions {
                    picks: vec![usize::from(!yes)],
                },
            )
            .unwrap();
            assert_eq!(
                g.battlefield
                    .iter()
                    .any(|&id| g.obj(id).card.name == "Memnite"),
                !yes
            );
            assert_eq!(g.obj(g.battlefield[1]).tapped, yes);
            if yes {
                resolve(&mut g);
            }
        }
        let made = tokens(&g);
        match kind {
            "forest" | "kraken" => {
                assert_eq!(made.len(), 1);
                let id = made[0];
                assert!(g.obj(id).card.types.has(CardType::Land));
                assert!(g.obj(id).card.types.has_subtype("Forest"));
                if kind == "kraken" {
                    assert_eq!(g.card_view(id).power, Some(3));
                    assert!(g.legal_mana_actions(A, &|x| x == id).is_empty());
                } else {
                    assert_eq!(g.legal_mana_actions(A, &|x| x == id).len(), 1);
                }
            }
            "pastures" => {
                assert_eq!(made.len(), 1);
                assert_eq!((g.obj(made[0]).owner, g.obj(made[0]).controller), (B, B));
            }
            "rootha" => {
                assert_eq!(made.len(), 1);
                let v = g.card_view(made[0]);
                assert_eq!((v.power, v.toughness), (Some(2), Some(2)));
            }
            "thalisse" => assert_eq!(
                made.iter()
                    .filter(|&&id| g.obj(id).card.types.has_subtype("Spirit"))
                    .count(),
                count as usize
            ),
            _ => check_count(&mut g, p, count),
        }
        if yes && matches!(kind, "jadar" | "snake" | "lost") {
            advance(&mut g, B, Step::Main1);
            advance(&mut g, A, Step::Main1);
            if kind == "jadar" {
                advance(&mut g, A, Step::End);
            }
            assert!(g.stack.is_empty());
            assert_eq!(tokens(&g).len(), 1);
        }
        if matches!(kind, "pirate" | "thopter") {
            assert!(format!("{:?}", g.card_view(made[0]).keywords).contains("Haste"));
            advance(&mut g, A, Step::End);
            resolve(&mut g);
            assert!(tokens(&g).is_empty());
        }
    }
}
