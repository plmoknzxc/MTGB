mod support;

use mtg_engine::decision::{Opt, Purpose};
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use serde_json::json;

use mtgb_sa::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const SINK: &str = "Sink into Stupor";

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

fn game(db: &mut CardDb, name: &str, active: PlayerId, life: i32) -> Game {
    let fixture = serde_json::from_value(json!({
        "name": name,
        "players": [
            {"life": life, "library": vec!["Island"; 3],
             "battlefield": ["Island","Island","Island","Island","Island","Runeclaw Bear"],
             "hand": [name, "Boomerang", "Forest"]},
            {"library": vec!["Island"; 4],
             "battlefield": ["Island","Island","Island","Typhoid Rats"],
             "hand": ["Divination"]}
        ],
        "start": {"turn":4, "active":active.0, "phase":"main1"}
    }))
    .unwrap();
    scenario::build(db, &fixture).unwrap()
}

fn check_mana(g: &mut Game, id: ObjectId, oracle: &str, name: &str) {
    if g.obj(id).tapped {
        assert!(g.legal_mana_actions(A, &|s| s == id).is_empty(), "{name}");
        for _ in 0..120 {
            if g.turn > 4
                && g.active == A
                && matches!(g.pending(), Decision::Priority { player: A })
            {
                break;
            }
            let (who, act) = scenario::default_answer(g).unwrap();
            g.submit(who, act).unwrap();
        }
        assert!(!g.obj(id).tapped, "{name}");
    }
    let symbols = oracle.split_once("Add ").unwrap().1;
    let mut expected = std::collections::BTreeSet::new();
    for (i, color) in ["{W}", "{U}", "{B}", "{R}", "{G}", "{C}"].iter().enumerate() {
        if symbols.contains(color) {
            let mut counts = [0u32; 6];
            counts[i] = 1;
            expected.insert(counts);
        }
    }
    assert!(!expected.is_empty(), "{name}");
    let mana = g.legal_mana_actions(A, &|s| s == id);
    assert_eq!(mana.len(), expected.len(), "{name}");
    for action in mana {
        let mut branch = g.clone();
        branch.submit(A, action).unwrap();
        assert!(branch.obj(id).tapped, "{name}");
        assert!(expected.remove(&branch.player(A).pool.counts()), "{name}");
    }
    assert!(expected.is_empty(), "{name}");
}

fn check_return_to_hand(g: &mut Game, id: ObjectId, front: &str) {
    let bounce = g
        .player(A)
        .hand
        .iter()
        .copied()
        .find(|&h| g.obj(h).def.name == "Boomerang")
        .unwrap();
    g.submit(A, Action::cast(bounce, vec![Target::Object(id)]))
        .unwrap();
    pass(g);
    pass(g);
    assert!(!g.battlefield.contains(&id), "{front}");
    let returned = g
        .player(A)
        .hand
        .iter()
        .copied()
        .find(|&x| g.obj(x).moved_from == Some(id))
        .unwrap();
    assert_eq!(g.obj(returned).def.name, front);
    assert_eq!(g.card_view(returned).name, front);
}

#[test]
fn every_modal_land_enters_produces_printed_mana_and_leaves_as_its_front() {
    let mut db = catalog_db(&[]);
    let (mut cards, mut faces, mut payments) = (0, 0, 0);
    for p in CARDS {
        let Some(modal) = p.modal else { continue };
        cards += 1;
        let g = game(&mut db, p.name, A, 20);
        let hand = g.player(A).hand[0];
        let extra = g.player(A).hand[2];
        let mut choices = g
            .legal_actions_of_card(A, hand)
            .into_iter()
            .filter_map(|act| match act {
                Action::PlayLand { back, .. } => Some(back),
                _ => None,
            })
            .collect::<Vec<_>>();
        choices.sort();
        assert_eq!(
            modal.front_land,
            p.face_script(false).lines().any(|l| l == "Types:Land"),
            "{}",
            p.name
        );
        // SA uses back=true only to disambiguate two legal land faces.
        assert_eq!(
            choices,
            if modal.front_land {
                vec![false, true]
            } else {
                vec![false]
            },
            "{}",
            p.name
        );
        for back in choices {
            faces += 1;
            let use_alt = back || !modal.front_land;
            let name = if use_alt { modal.name } else { p.name };
            let oracle = p
                .face_script(use_alt)
                .lines()
                .find_map(|l| l.strip_prefix("Oracle:"))
                .unwrap();
            let offers_payment = oracle.contains("pay 3 life");
            assert_eq!(modal.life, if offers_payment { 3 } else { 0 }, "{name}");
            let mut played = g.clone();
            played
                .submit(A, Action::PlayLand { card: hand, back })
                .unwrap();
            for pay in [false, true] {
                if pay && !offers_payment {
                    continue;
                }
                let mut branch = played.clone();
                if offers_payment {
                    payments += 1;
                    assert!(
                        matches!(
                            branch.pending(), Decision::PickOptions {
                                player: A, purpose: Purpose::PayCost, options, min: 1, max: 1, ..
                            } if options == [Opt::Yes, Opt::No]
                        ),
                        "{name}"
                    );
                    branch
                        .submit(
                            A,
                            Action::PickOptions {
                                picks: vec![if pay { 0 } else { 1 }],
                            },
                        )
                        .unwrap();
                }
                let id = *branch.battlefield.last().unwrap();
                assert!(branch.stack.is_empty(), "{name}");
                assert_eq!(branch.obj(id).card.name, p.name);
                assert_eq!(branch.obj(id).def.name, name);
                assert_eq!(branch.card_view(id).name, name);
                assert_eq!(branch.player(A).life, if pay { 17 } else { 20 }, "{name}");
                assert_eq!(
                    branch.obj(id).tapped,
                    oracle.contains("enters tapped") && !pay,
                    "{name}"
                );
                assert!(
                    branch.legal_actions_of_card(A, extra).is_empty(),
                    "{name} used the land drop"
                );
                check_mana(&mut branch.clone(), id, oracle, name);
                check_return_to_hand(&mut branch, id, p.name);
            }
        }
        support::record(p.name);
    }
    eprintln!("SA modal cards {cards}, land faces {faces}, life decisions {payments}");
    assert!(cards >= 18 && faces >= cards + 10 && payments >= 8);
}

#[test]
fn modal_land_cannot_spend_more_life_than_available() {
    let mut db = catalog_db(&[]);
    for p in CARDS.iter().filter(|p| p.modal.is_some_and(|m| m.life > 0)) {
        let mut g = game(&mut db, p.name, A, 2);
        let card = g.player(A).hand[0];
        g.submit(A, Action::PlayLand { card, back: false }).unwrap();
        assert_eq!(g.pending(), Decision::Priority { player: A }, "{}", p.name);
        assert!(g.obj(*g.battlefield.last().unwrap()).tapped, "{}", p.name);
        assert_eq!(g.player(A).life, 2, "{}", p.name);
    }
}

#[test]
fn sink_only_returns_opposing_spells_or_nonland_permanents() {
    let mut db = catalog_db(&[]);
    let mut game_b = game(&mut db, SINK, B, 20);
    let draw = game_b.player(B).hand[0];
    game_b.submit(B, Action::cast(draw, vec![])).unwrap();
    pass(&mut game_b);
    let source = game_b.player(A).hand[0];
    let spell = game_b.stack[0].source;
    let rats = *game_b
        .battlefield
        .iter()
        .find(|&&x| game_b.obj(x).def.name == "Typhoid Rats")
        .unwrap();
    let cast = |id| Action::cast(source, vec![Target::Object(id)]);
    let actions = game_b.legal_actions_of_card(A, source);
    assert_eq!(actions.len(), 2);
    for &id in &game_b.battlefield {
        assert_eq!(
            game_b.check_action(A, &cast(id)).is_ok(),
            id == rats,
            "{}",
            game_b.obj(id).def.name
        );
    }
    for target in [spell, rats] {
        assert!(actions.iter().any(|a| matches!(
            a, Action::Cast { choices, .. } if choices.targets == [vec![Target::Object(target)]]
        )));
        let mut g = game_b.clone();
        g.submit(A, cast(target)).unwrap();
        assert_eq!(g.stack.len(), 2);
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.player(B).hand.len(), 1);
        assert_eq!(g.obj(g.player(B).hand[0]).moved_from, Some(target));
        assert_eq!(g.obj(g.player(A).graveyard[0]).def.name, SINK);
        if target == rats {
            assert!(!g.battlefield.contains(&rats));
            assert_eq!(g.stack.len(), 1);
            pass(&mut g);
            pass(&mut g);
            assert_eq!(g.player(B).hand.len(), 3);
        } else {
            assert!(g.battlefield.contains(&rats));
            assert!(g.stack.is_empty());
            assert_eq!(g.obj(g.player(B).hand[0]).def.name, "Divination");
        }
    }
    let mut own = game(&mut db, SINK, A, 20);
    let sink = own.player(A).hand[0];
    let bounce = own.player(A).hand[1];
    own.submit(
        A,
        Action::cast(bounce, vec![Target::Object(own.battlefield[0])]),
    )
    .unwrap();
    let self_target = Action::cast(sink, vec![Target::Object(own.stack[0].source)]);
    assert!(own.check_action(A, &self_target).is_err());
    assert_eq!(own.legal_actions_of_card(A, sink).len(), 1);
}

#[test]
fn sink_targets_the_permanent_not_its_draw_trigger() {
    let fixture = serde_json::from_value(json!({
        "name": "Sink with Skyscanner's draw trigger pending",
        "players": [
            {"library": vec!["Island"; 3], "battlefield": vec!["Island"; 6], "hand": [SINK, SINK]},
            {"library": vec!["Island"; 4], "battlefield": vec!["Island"; 4],
             "hand": ["Skyscanner", "Unsummon"]}
        ],
        "start": {"turn":4, "active":B.0, "phase":"main1"}
    }))
    .unwrap();
    let mut g = scenario::build(&mut catalog_db(&[]), &fixture).unwrap();
    let resolve = |g: &mut Game| {
        pass(g);
        pass(g);
    };
    g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
        .unwrap();
    resolve(&mut g);
    assert_eq!(g.stack.len(), 1);
    assert!(!g.stack[0].is_spell());
    let source = g.stack[0].source;
    assert!(g.battlefield.contains(&source));
    pass(&mut g);
    let sink = g.player(A).hand[0];
    let target = vec![Target::Object(source)];
    let actions = g.legal_actions_of_card(A, sink);
    assert_eq!(actions.len(), 1);
    assert!(
        matches!(&actions[0], Action::Cast { choices, .. } if choices.targets == [target.clone()])
    );
    g.submit(A, Action::cast(sink, target.clone())).unwrap();
    for respond in [false, true] {
        let mut game = g.clone();
        if respond {
            // Unsummon removes the only target before Sink can resolve.
            pass(&mut game);
            let spell = game.player(B).hand[0];
            game.submit(B, Action::cast(spell, target.clone())).unwrap();
            resolve(&mut game);
            assert_eq!(game.stack.len(), 2);
            assert!(!game.battlefield.contains(&source));
            assert_eq!(game.obj(game.player(B).hand[0]).moved_from, Some(source));
        }
        resolve(&mut game);
        assert_eq!(game.player(A).graveyard.len(), 1);
        assert_eq!(game.obj(game.player(A).graveyard[0]).def.name, SINK);
        assert_eq!(game.stack.len(), 1);
        assert_eq!(game.stack[0].source, source);
        assert!(!game.stack[0].is_spell());
        assert!(!game.battlefield.contains(&source));
        let hand = &game.player(B).hand;
        assert_eq!(hand.len(), if respond { 1 } else { 2 });
        assert!(hand
            .iter()
            .any(|&id| game.obj(id).moved_from == Some(source)));
        // Six Islands leave another three mana, but the remaining trigger
        // is not a spell. Neither it nor its former source can be bounced.
        pass(&mut game);
        let second = game.player(A).hand[0];
        assert!(game.legal_actions_of_card(A, second).is_empty());
        assert!(game
            .check_action(A, &Action::cast(second, target.clone()))
            .is_err());
        pass(&mut game);
        assert!(game.stack.is_empty());
        assert_eq!(game.player(B).library.len(), 3);
        assert_eq!(game.player(B).hand.len(), if respond { 2 } else { 3 });
    }
}

#[test]
fn sink_cannot_target_a_sacrificed_stones_activated_ability() {
    let fixture = serde_json::from_value(json!({
        "name": "Sink against Mind Stone's draw ability",
        "players": [
            {"library": ["Island"], "battlefield": vec!["Island"; 3], "hand": [SINK]},
            {"library": ["Island", "Island"], "battlefield": ["Mind Stone", "Island"]}
        ],
        "start": {"turn":4, "active":B.0, "phase":"main1"}
    }))
    .unwrap();
    let mut g = scenario::build(&mut catalog_db(&[]), &fixture).unwrap();
    let stone = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).def.name == "Mind Stone")
        .unwrap();
    let draw = g
        .legal_actions_of_card(B, stone)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    g.submit(B, draw).unwrap();
    assert_eq!(g.stack.len(), 1);
    assert!(!g.stack[0].is_spell());
    assert_eq!(g.stack[0].source, stone);
    assert_eq!(g.obj(g.player(B).graveyard[0]).moved_from, Some(stone));
    pass(&mut g);
    let sink = g.player(A).hand[0];
    assert!(g.legal_actions_of_card(A, sink).is_empty());
    assert!(g
        .check_action(A, &Action::cast(sink, vec![Target::Object(stone)]))
        .is_err());
    pass(&mut g);
    assert!(g.stack.is_empty());
    assert_eq!(g.player(B).hand.len(), 1);
    assert_eq!(g.player(A).hand, [sink]);
}
