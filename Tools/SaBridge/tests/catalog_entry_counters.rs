mod support;
use mtg_engine::{card::CounterKind, scenario, Action, Decision, PlayerId, Target};
use mtgb_sa::{catalog_db, CARDS};
use serde_json::json;

#[test]
fn entry_choices() {
    let mut db = catalog_db(&[
        "Name:Entry Removal\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature",
    ]);
    let a = PlayerId(0);
    let mut tested = 0;
    let mut failed = vec![];
    for p in CARDS {
        let Some(c) = p.chain else { continue };
        if !matches!(
            c.target,
            "Devour"
                | "Transfer"
                | "EntryPlus"
                | "EntryMinus"
                | "Adamant"
                | "Sunburst"
                | "Convoke"
                | "Improvise"
        ) {
            continue;
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (pt, tt) = p.script.lines().nth(3).unwrap()[3..]
                .split_once('/')
                .unwrap();
            let n = if c.event=="pairs168" && c.target=="Convoke" {0}else{c.ops[0].1};
            let mut lands = vec![];
            for s in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
                lands.extend(vec![
                    match s {
                        "W" | "WB" => "Plains",
                        "R" => "Mountain",
                        "B" => "Swamp",
                        "U" => "Island",
                        _ => "Forest",
                    };
                    s.parse().unwrap_or(1)
                ]);
            }
            for mode in 0..=if c.target == "Devour" {
                2
            } else {
                usize::from(matches!(c.target, "Adamant" | "Transfer" | "Sunburst"))
            } {
                let mut field = lands.clone();
                let sunburst = p.script.contains("Sunburst\n");
                if sunburst && mode == 1 {
                    for (land, name) in field
                        .iter_mut()
                        .zip(["Island", "Swamp", "Mountain", "Plains", "Forest"])
                    {
                        *land = name;
                    }
                }
                if c.target == "Adamant" {
                    let good = if p.script.contains("Adamant$ Red") {
                        "Mountain"
                    } else {
                        "Plains"
                    };
                    let len = field.len();
                    field.fill(good);
                    if mode == 0 {
                        field[..len - 2].fill("Island");
                    }
                }
                field.extend(["Memnite", "Ornithopter", "Grizzly Bears"]);
                let spec=serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":field,"hand":[p.name,"Entry Removal"],"library":["Island"]},{"battlefield":["Memnite"],"library":["Swamp"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
                let mut g = scenario::build(&mut db, &spec).unwrap();
                let ally = g.battlefield[lands.len()];
                let other = g.battlefield[lands.len() + 1];
                let bear = g.battlefield[lands.len() + 2];
                let enemy = g.battlefield[lands.len() + 3];
                let pass = |g: &mut mtg_engine::Game| {
                    for _ in 0..2 {
                        let Decision::Priority { player } = g.pending() else {
                            panic!("{:?}", g.pending())
                        };
                        g.submit(player, Action::Pass).unwrap();
                    }
                };
                g.submit(a, Action::cast(g.player(a).hand[0], vec![]))
                    .unwrap();
                pass(&mut g);
                let delta = match c.target {
                    _ if sunburst && mode == 1 => lands.len().min(5) as i32,
                    "Transfer" if p.script.contains("\nK:Riot\n") => {
                        g.submit(a, Action::PickOptions { picks: vec![mode] })
                            .unwrap();
                        n + i32::from(mode == 0)
                    }
                    "Devour" => {
                        let Decision::PickCards {
                            options, min, max, ..
                        } = g.pending()
                        else {
                            panic!("{:?}", g.pending())
                        };
                        assert_eq!(
                            (min, max),
                            (
                                0,
                                if p.script.contains(":Permanent\n") {
                                    lands.len()+3
                                } else if p.script.contains(":Artifact\n") {
                                    2
                                } else {
                                    3
                                }
                            )
                        );
                        assert_eq!(options.contains(&bear), max >= 3);
                        assert!(g
                            .submit(a, Action::PickCards { cards: vec![enemy] })
                            .is_err());
                        assert!(g
                            .submit(
                                a,
                                Action::PickCards {
                                    cards: vec![ally, ally]
                                }
                            )
                            .is_err());
                        g.submit(
                            a,
                            Action::PickCards {
                                cards: vec![ally, other][..mode].to_vec(),
                            },
                        )
                        .unwrap();
                        if mode==0 && tt=="0" {
                            assert_eq!(g.player(a).graveyard.len(),1);
                            assert_eq!(g.obj(g.player(a).graveyard[0]).card.name,p.name);
                            continue;
                        }
                        assert_eq!(g.player(a).graveyard.len(), mode);
                        mode as i32 * n
                    }
                    "Adamant" => mode as i32,
                    _ => n,
                };
                let id = *g
                    .battlefield
                    .iter()
                    .find(|&&id| g.obj(id).card.name == p.name)
                    .unwrap();
                assert_eq!(
                    g.card_view(id).power,
                    Some(pt.parse::<i32>().unwrap() + delta)
                );
                assert_eq!(
                    g.card_view(id).toughness,
                    Some(tt.parse::<i32>().unwrap() + delta)
                );
                let counters = |g: &mtg_engine::Game, id| {
                    g.obj(id)
                        .counters
                        .get(&CounterKind::P1P1)
                        .copied()
                        .unwrap_or(0)
                };
                assert_eq!(counters(&g, id), delta.max(0));
                if delta < 0 {
                    assert_eq!(g.obj(id).counters[&CounterKind::M1M1], -delta);
                }
                if c.target == "Transfer" {
                    g.submit(
                        a,
                        Action::cast(g.player(a).hand[0], vec![Target::Object(id)]),
                    )
                    .unwrap();
                    pass(&mut g);
                    assert!(!g.battlefield.contains(&id));
                    let Decision::PickTargets { options, .. } = g.pending() else {
                        panic!("{:?}", g.pending())
                    };
                    assert!(
                        options.contains(&Target::Object(enemy))
                            && options.contains(&Target::Object(ally))
                    );
                    assert!(!options.contains(&Target::Object(bear)));
                    assert!(g
                        .submit(
                            a,
                            Action::PickTargets {
                                targets: vec![Target::Object(bear)]
                            }
                        )
                        .is_err());
                    g.submit(
                        a,
                        Action::PickTargets {
                            targets: vec![Target::Object(ally)],
                        },
                    )
                    .unwrap();
                    assert_eq!(g.stack.len(), 1);
                    pass(&mut g);
                    assert!(
                        matches!(g.pending(), Decision::PickOptions { .. }),
                        "{:?}",
                        g.pending()
                    );
                    g.submit(a, Action::PickOptions { picks: vec![mode] })
                        .unwrap();
                    assert_eq!(counters(&g, ally), if mode == 0 { delta } else { 0 });
                    assert_eq!(counters(&g, enemy), 0);
                }
            }
        }));
        if r.is_ok() {
            support::record(p.name);
        } else {
            failed.push(p.name);
        }
        tested += 1;
    }
    assert!(failed.is_empty(), "{failed:?}");
    assert!(tested > 0);
}
