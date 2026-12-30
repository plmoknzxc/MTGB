use super::*;

// Use the real bridge for every decision, including choices after the source
// has left the stack. An engine-only token count misses identity failures.
#[test]
fn token_identity_survives_replacements_entry_costs_and_named_copies() {
    let mut db = practice::catalog_db(&[]);
    let a = PlayerId(0);
    for seats in [2, 4] {
        for (source, lands, own, other, result, count) in [
            (
                "Divination",
                vec!["Island"; 3],
                vec!["Revel in Riches"],
                vec!["Hullbreacher"],
                "Treasure Token",
                2,
            ),
            (
                "Strike It Rich",
                vec!["Mountain"],
                vec!["Parallel Lives", "Anointed Procession"],
                vec![],
                "Treasure Token",
                4,
            ),
            (
                "Mythos of Illuna",
                vec!["Island"; 4],
                vec![],
                vec!["Hallowed Fountain"],
                "Hallowed Fountain",
                1,
            ),
            (
                "Ginger, Queen of Sweets",
                vec!["Forest"; 6],
                vec![],
                vec![],
                "Gingerbrute",
                1,
            ),
            (
                "Anointer Priest",
                vec!["Plains"; 4],
                vec![],
                vec![],
                "Anointer Priest",
                1,
            ),
        ] {
            let mut players = vec![json!({"library":["Forest","Forest","Forest"]}); seats];
            let embalm = source == "Anointer Priest";
            players[0][if embalm { "graveyard" } else { "hand" }] = json!([source]);
            players[0]["battlefield"] = json!(lands.into_iter().chain(own).collect::<Vec<_>>());
            players[1]["battlefield"] = json!(other);
            let setup = serde_json::from_value(json!({"name":source,"players":players,
                "start":{"turn":5,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
            let mut ids = practice::Printings::default();
            let mut memory = LibraryMemory::default();
            let find = |name| {
                *g.battlefield
                    .iter()
                    .find(|&&id| g.obj(id).card.name == name)
                    .unwrap()
            };
            let selected = if embalm {
                g.player(a).graveyard[0]
            } else {
                g.player(a).hand[0]
            };
            let expected = match source {
                "Divination" => find("Hullbreacher"),
                "Mythos of Illuna" => find("Hallowed Fountain"),
                _ => selected,
            };
            let action = match source {
                "Anointer Priest" => g
                    .legal_actions_of_card(a, selected)
                    .into_iter()
                    .find(|x| matches!(x, Action::Activate { .. }))
                    .unwrap(),
                "Mythos of Illuna" => Action::cast(selected, vec![Target::Object(expected)]),
                _ => Action::cast(selected, vec![]),
            };
            memory.submit(&mut g, &mut ids, a, action).unwrap();
            let mut resumed = false;
            for _ in 0..96 {
                if g.battlefield.iter().any(|&id| g.obj(id).token)
                    && matches!(g.pending(), Decision::Priority { .. })
                {
                    break;
                }
                let (who, answer) = match g.pending() {
                    Decision::PickOptions {
                        player,
                        purpose: Purpose::ReplacementOrder,
                        ..
                    } => {
                        resumed = true;
                        let picks = if seats == 2 { vec![0, 1] } else { vec![1, 0] };
                        (player, Action::PickOptions { picks })
                    }
                    Decision::PickOptions {
                        player,
                        purpose: Purpose::PayCost,
                        ..
                    } => {
                        resumed = true;
                        (
                            player,
                            Action::PickOptions {
                                picks: vec![usize::from(seats == 4)],
                            },
                        )
                    }
                    _ => mtg_engine::scenario::default_answer(&g).unwrap(),
                };
                memory.submit(&mut g, &mut ids, who, answer).unwrap();
            }
            if matches!(source, "Strike It Rich" | "Mythos of Illuna") {
                assert!(resumed, "{source} needs to exercise a suspended resolution");
            }
            let tokens: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).token)
                .collect();
            assert_eq!(tokens.len(), count, "{source} / {seats}");
            for id in tokens {
                assert_eq!(g.obj(id).card.name, result);
                if result == "Treasure Token" {
                    assert_eq!(ids.tokens[&id].1.key, "c_a_treasure_sac");
                    assert_eq!(g.obj(id).owner, PlayerId(u8::from(source == "Divination")));
                }
                if result == "Hallowed Fountain" {
                    assert_eq!(g.obj(id).tapped, seats == 4);
                }
                for seat in 0..seats {
                    let face = card(
                        &g,
                        &ids,
                        &g.card_view_for(id, PlayerId(seat as u8)),
                        "Battlefield",
                    );
                    assert_eq!(face["token"], true, "{source}");
                    assert_eq!(
                        face["tokenSourcePrintingKey"],
                        ids.key(&g, expected),
                        "{source}"
                    );
                    if result != "Treasure Token" {
                        assert_eq!(face["copy"], true, "{source}");
                        assert_eq!(face["currentArtPrintingKey"], ids.key(&g, id));
                        assert_eq!(practice::printing_by_key(ids.key(&g, id)).name, result);
                    }
                    if embalm {
                        assert!(face["currentType"].as_str().unwrap().contains("Zombie"));
                        assert_eq!(face["manaCost"], "");
                    }
                }
            }
        }
    }
}
