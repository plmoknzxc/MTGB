use super::*;

fn table(our: Value, other: Value, seats: usize) -> Game {
    let mut players = vec![json!({"hand":["Island"]}); seats];
    players[0] = our;
    players[1] = other;
    let setup = serde_json::from_value(json!({"name":"public trigger source", "players":players,
        "start":{"turn":5,"active":0,"phase":"main1"}}))
    .unwrap();
    mtg_engine::scenario::build(&mut practice::catalog_db(&[]), &setup).unwrap()
}

fn advance(g: &mut Game, until: impl Fn(&Game) -> bool) {
    for _ in 0..48 {
        if until(g) {
            return;
        }
        let (who, answer) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(who, answer).unwrap();
    }
    panic!("did not reach the expected decision: {:?}", g.pending());
}

#[test]
fn vial_smasher_first_spell_offers_player_and_resolves_damage() {
    let a = PlayerId(0);
    for seats in [2, 4] {
        let mut g = table(
            json!({"hand":["The Chain Veil"],"battlefield":["Vial Smasher the Fierce",
                "Swamp","Swamp","Mountain","Mountain"]}),
            json!({}),
            seats,
        );
        let before: i32 = g.opponents(a).iter().map(|&p| g.player(p).life).sum();
        g.submit(a, Action::cast(g.player(a).hand[0], vec![])).unwrap();
        advance(&mut g, |g| matches!(g.pending(),
            Decision::PickOptions { purpose: Purpose::TriggerMode, .. }));
        let prompt = practice::menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(prompt.choices.len(), 1);
        let choice = prompt.choices.into_iter().next().unwrap();
        assert!(choice.label.contains("对手") && !choice.label.contains("鹏洛客"));
        let Answer::Submit(answer) = choice.answer else { panic!("expected a mode") };
        g.submit(a, answer).unwrap();
        advance(&mut g, |g| g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }));
        let after: i32 = g.opponents(a).iter().map(|&p| g.player(p).life).sum();
        assert_eq!(before - after, 4);
        assert!(g.battlefield.iter().any(|&id| g.obj(id).card.name == "The Chain Veil"));
    }
}

#[test]
fn initiative_and_banshee_can_be_ordered_with_the_dungeon_source() {
    let a = PlayerId(0);
    let mut db = practice::catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Forest","Island"]}); seats];
        players[0] = json!({"hand":["Ravenloft Adventurer"],"library":["Swamp","Swamp"],
            "battlefield":["Midnight Banshee","Swamp","Swamp","Swamp","Swamp"]});
        let setup = serde_json::from_value(json!({"name":"initiative at upkeep", "players":players,
            "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
        g.submit(a, Action::cast(g.player(a).hand[0], vec![])).unwrap();
        for _ in 0..256 {
            if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::TriggerOrder, .. }) {
                break;
            }
            let (who, answer) = mtg_engine::scenario::default_answer(&g).unwrap();
            g.submit(who, answer).unwrap();
        }
        let dungeon = g.seat.dungeons[&a].dungeon;
        let candidates = trigger_choices(&g, a);
        assert_eq!(candidates.len(), 2);
        let pending = candidates.iter().find(|t| t.source == dungeon).unwrap();
        let (face, description) = dungeon_trigger(&g, dungeon, Some(&pending.ability)).unwrap();
        assert_eq!(face["id"], dungeon.0 + 1);
        assert_eq!(face["markerKind"], "dungeon");
        assert_eq!(face["name"], "Undercity");
        assert!(description.contains("先制"));
        g.submit(a, Action::PickOptions { picks: vec![1, 0] }).unwrap();
        let item = g.stack.iter().find(|s| s.source == dungeon).unwrap();
        assert_eq!(dungeon_trigger(&g, dungeon, item.ability.as_deref()), Some((face, description)));
    }
}

#[test]
fn copied_duress_only_offers_the_revealed_eligible_cards_to_its_chooser() {
    let (a, b) = (PlayerId(0), PlayerId(1));
    for seats in [2, 4] {
        let mut g = table(
            json!({"hand":["Duress"],"battlefield":["Swamp","Double Vision"]}),
            json!({"hand":["Forest","Lightning Bolt","Divination"]}),
            seats,
        );
        let spell = g.player(a).hand[0];
        g.submit(a, Action::cast(spell, vec![Target::Player(b)]))
            .unwrap();
        advance(&mut g, |g| {
            matches!(
                g.pending(),
                Decision::PickCards {
                    purpose: Purpose::Discard,
                    ..
                }
            )
        });
        let pending = g.pending();
        let Decision::PickCards {
            source: Some(src),
            player,
            ref options,
            ..
        } = pending
        else {
            panic!("missing discard source")
        };
        assert!(g.obj(src).token && practice::reveals_hand(&g, src));
        assert_eq!(player, a);
        assert_eq!(options.len(), 2);
        assert_eq!(g.pending_revealed().len(), 3);
        for &id in options {
            assert!(revealed_discard_option(&g, &pending, a, id));
            assert!(!revealed_discard_option(&g, &pending, b, id));
        }
        for &id in g
            .pending_revealed()
            .iter()
            .filter(|id| !options.contains(id))
        {
            assert!(!revealed_discard_option(&g, &pending, a, id));
        }
        if seats == 4 {
            let hidden = g.player(PlayerId(2)).hand[0];
            assert!(!revealed_discard_option(&g, &pending, a, hidden));
        }
        let chosen = options[0];
        g.submit(
            a,
            Action::PickCards {
                cards: vec![chosen],
            },
        )
        .unwrap();
        assert!(!revealed_discard_option(&g, &pending, a, chosen));
    }
}

#[test]
fn vanished_legend_copy_uses_its_own_entry_trigger() {
    let a = PlayerId(0);
    for seats in [2, 4] {
        let mut g = table(
            json!({"hand":["Mythos of Illuna"],
            "battlefield":["Venser, Shaper Savant","Island","Island","Island","Island"]}),
            json!({}),
            seats,
        );
        let legend = g.battlefield[0];
        g.submit(
            a,
            Action::cast(g.player(a).hand[0], vec![Target::Object(legend)]),
        )
        .unwrap();
        advance(&mut g, |g| {
            matches!(
                g.pending(),
                Decision::PickCards {
                    purpose: Purpose::LegendKeep,
                    ..
                }
            )
        });
        g.submit(
            a,
            Action::PickCards {
                cards: vec![legend],
            },
        )
        .unwrap();
        advance(&mut g, |g| {
            matches!(
                g.pending(),
                Decision::PickTargets {
                    purpose: Purpose::TriggerTargets,
                    ..
                }
            )
        });
        let trigger = &g.placing.as_ref().unwrap().trigger;
        assert_ne!(trigger.source, legend);
        assert!(g.obj(trigger.source).token);
        assert!(departed_trigger(&g, trigger));
        let mut other = trigger.clone();
        other.source = legend;
        assert!(!departed_trigger(&g, &other));
    }
}

#[test]
fn transformed_tamiyo_command_effect_reuses_the_public_host_and_its_printing() {
    let a = PlayerId(0);
    let mut g = table(
        json!({"hand":["Ancestral Recall"],
        "battlefield":["Tamiyo, Inquisitive Student","Island"],
        "library":["Island","Forest","Plains","Swamp"]}),
        json!({}),
        2,
    );
    g.submit(
        a,
        Action::cast(g.player(a).hand[0], vec![Target::Player(a)]),
    )
    .unwrap();
    advance(&mut g, |g| {
        g.stack.is_empty()
            && matches!(g.pending(), Decision::Priority { player, .. } if player == a)
    });
    let host = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).def.name == "Tamiyo, Seasoned Scholar")
        .unwrap();
    let activate = g
        .legal_actions_of_card(a, host)
        .into_iter()
        .find(|x| matches!(x, Action::Activate { index: 0, .. }))
        .unwrap();
    g.submit(a, activate).unwrap();
    advance(&mut g, |g| {
        g.mem.command.iter().any(|&id| g.effect_host(id) == host)
    });
    let effect = *g
        .mem
        .command
        .iter()
        .find(|&&id| g.effect_host(id) == host)
        .unwrap();
    let ids = practice::Printings::default();
    assert_eq!(ids.key(&g, effect), ids.key(&g, host));
    for v in views(
        &g,
        &ids,
        &LibraryMemory::default(),
        "standard",
        1,
        true,
        &Selection::default(),
    ) {
        let face = projected_effect_host(&g, &v, effect).unwrap();
        assert_eq!(face["id"], host.0 + 1);
        assert_eq!(face["name"], "Tamiyo, Seasoned Scholar");
        assert!(projected_effect_host(&g, &json!({"players":[]}), effect).is_none());
    }
}
