//! Wire replay and independent bot decisions for the same-table scenarios.
//! The full effect assertions live in variants/verify.rs.
use super::*;
use mtg_engine::{deck_notes::DeckNote, mana::Color, CardDb, Zone};
use practice::table_live;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

pub(crate) fn setup(
    g: &mut Game,
    name: &str,
    db: &mut CardDb,
    actor: PlayerId,
    foe: PlayerId,
) -> practice::Printings {
    let script = practice::printing(name).script;
    let mut spec = json!({"cards":[]});
    if script.contains("$ OpenAttraction") {
        spec["attractionDeck"] = json!([
            "UNF/200a", "UNF/201a", "UNF/202a", "UNF/204a", "UNF/205a", "UNF/206a", "UNF/209a",
            "UNF/210", "UNF/211a", "UNF/218a",
        ]);
    }
    if script.contains("$ AssembleContraption") {
        spec["contraptionDeck"] =
            json!((167..=181).map(|i| format!("UST/{i}")).collect::<Vec<_>>());
    }
    let mut decks = vec![json!({"cards":[]}); g.players.len()];
    decks[actor.0 as usize] = spec;
    let decks = decks
        .into_iter()
        .map(|v| serde_json::from_value::<Deck>(v).unwrap())
        .collect::<Vec<_>>();
    let mut ids = practice::Printings::default();
    let mut table = table_live::Setup::default();
    table.observe(name, Zone::Library);
    table.install(g, db, &mut ids, &decks, false).unwrap();
    if script.contains("SVar:VirtualAnte:1") {
        // The scenario already starts at priority and skips the initial deal.
        g.start_virtual_ante();
        assert_eq!(g.virtual_ante().len(), g.players.len());
    }
    match name {
        "The Keeper of the Yellow Hat" => {
            let id = g.player(actor).hand[0];
            g.track.turns_taken.insert(actor, 7);
            assert!(g.legal_actions_of_card(actor, id).is_empty());
            g.track.turns_taken.insert(actor, 8);
        }
        "The Mystical Archive" => g.set_card_library(practice::test_library()),
        "Command the Chaff" => {
            g.create_card(foe, db.get("Runeclaw Bear").unwrap(), Zone::Sideboard);
        }
        "Ass Whuppin'" => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == foe && g.obj(id).card.name == "Joyride Rigger")
                .unwrap();
            // The scenario builder resolves by name. Set the physical UST border.
            let obj = std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]);
            obj.def = table_live::physical(db, "UST/114", "Joyride Rigger").unwrap();
            ids.set_fixture(id, "UST/114");
        }
        "Regicide" => g.set_deck_note(
            actor,
            name,
            DeckNote {
                colors: vec![Color::W, Color::B, Color::G],
                ..Default::default()
            },
        ),
        "AWOL" => {
            crate::four_seats::prepare_attack(g, foe, actor, false);
        }
        "Spell Suck" => {
            g.submit(foe, Action::cast(g.player(foe).hand[0], vec![]))
                .unwrap();
            assert_eq!(g.stack.len(), 1);
        }
        "Suffocation" | "Backdraft" => {
            let hit = if name == "Suffocation" { actor } else { foe };
            let before = g.player(hit).life;
            g.submit(
                actor,
                Action::cast(g.player(actor).hand[1], vec![Target::Player(hit)]),
            )
            .unwrap();
            for _ in 0..8 {
                if g.stack.is_empty() {
                    break;
                }
                g.submit(g.pending().player().unwrap(), Action::Pass)
                    .unwrap();
            }
            assert!(g.stack.is_empty());
            assert_eq!(before - g.player(hit).life, if hit == actor { 2 } else { 5 });
        }
        _ => {}
    }
    if matches!(name, "AWOL" | "Spell Suck") {
        for _ in 0..g.players.len() {
            if g.pending().player() == Some(actor) {
                break;
            }
            g.submit(g.pending().player().unwrap(), Action::Pass)
                .unwrap();
        }
    }
    assert_eq!(g.pending().player(), Some(actor));
    assert_eq!(g.obj(g.player(actor).hand[0]).card.name, name);
    ids
}

fn resolved(g: &Game, row: &Value) {
    assert!(g.cast_window().is_none() && g.stack.is_empty());
    let name = row["name"].as_str().unwrap();
    let a = g.player(A);
    match name {
        "Enter the Dungeon" | "The Countdown Is at One" => {
            assert_eq!(g.turn, 4);
            assert_eq!((a.life, g.player(B).life), (20, 20));
            assert!(a.graveyard.iter().any(|&id| g.obj(id).card.name == name));
            if name == "Enter the Dungeon" {
                assert_eq!((a.hand.len(), a.library.len()), (2, 8));
            }
        }
        "Suffocation" => assert_eq!(a.life, 14),
        "Backdraft" => assert_eq!((a.life, g.player(B).life), (18, 15)),
        "Booster Tutor" => {
            assert_eq!(a.hand.len(), 1);
            assert!(g.obj(a.hand[0]).moved_from.is_some());
            assert!(a.sideboard.is_empty());
        }
        "Contract from Below" => assert_eq!((g.virtual_ante().len(), a.hand.len()), (3, 7)),
        "Demonic Attorney" => assert_eq!(g.virtual_ante().len(), 4),
        "Darkpact" => assert_eq!(g.virtual_ante().len(), 2),
        "Step Right Up" => assert_eq!(g.attraction_deck_len(A), 8),
        "Spell Suck" | "First Pick" | "Finders, Keepers" => {
            assert_eq!(g.contraption_deck_len(A), 14);
            assert_eq!(g.player(B).graveyard.len(), 1);
        }
        "Ass Whuppin'" => assert!(g
            .player(B)
            .graveyard
            .iter()
            .any(|&id| g.obj(id).card.name == "Joyride Rigger")),
        _ => {}
    }
}

fn resolved_client(g: &Game, row: &Value) {
    resolved(g, row);
    match row["name"].as_str().unwrap() {
        "Darkpact" => assert!(g.virtual_ante().iter().all(|&id| g.obj(id).owner == A)),
        "Face to Face" => assert_eq!(g.player(B).life, 15),
        "Graveyard Dig" => {
            assert_eq!(g.player(A).hand.len(), 2);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .all(|&id| g.obj(id).card.name == "Graveyard Dig"));
        }
        "Command Performance" => {
            assert_eq!(g.attraction_deck_len(A), 9);
            assert_eq!(g.tickets_of(A), 2);
        }
        "Incite Insight" => assert_eq!(g.contraption_deck_len(A), 13),
        _ => {}
    }
}

fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if let Some(source) = sel.hand_menu {
        assert_eq!(g.obj(source).card.name, row["name"]);
        if row["name"] == "Command Performance" {
            assert_eq!(
                m.choices
                    .iter()
                    .filter(|c| matches!(c.answer, Answer::Submit(Action::Cast { .. })))
                    .count(),
                6
            );
            let pos = m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if choices.modes == [0,2]));
            return Some(pos.expect("open attraction and gain two tickets"));
        }
    }
    if row["name"] == "Graveyard Dig" && m.kind == "InputSelectCardsFromList" {
        if sel.cards.len() == 2 {
            return Some(
                m.choices
                    .iter()
                    .position(|c| c.key == "ok")
                    .expect("confirm two targets"),
            );
        }
        return Some(
            m.choices
                .iter()
                .position(|c| matches!(c.answer,Answer::Toggle(id) if !sel.cards.contains(&id)))
                .expect("select graveyard target"),
        );
    }
    if let Some(Action::Cast { card, .. }) = &sel.variable {
        if sel.aiming.is_none() && practice::variable_cost(g, *card) {
            let pos = m
                .choices
                .iter()
                .position(|c| c.key == "choice:2")
                .expect("cannot pay X=2");
            if row["name"] == "Ornate Imitations" {
                assert!(!m.choices.iter().any(|c| c.key == "choice:0"));
            }
            return Some(pos);
        }
    }
    match (row["name"].as_str()?, g.pending()) {
        ("Darkpact", Decision::Priority { .. }) => {
            let target = g.virtual_ante()[1];
            assert_eq!(g.obj(target).owner, B);
            let key = format!("card:{}", target.0 + 1);
            Some(
                m.choices
                    .iter()
                    .position(|c| c.key == key)
                    .expect("opposing ante card"),
            )
        }
        (
            "Face to Face",
            Decision::PickOptions {
                purpose: Purpose::ChooseEffect,
                source: Some(id),
                options,
                ..
            },
        ) => {
            assert_eq!(options.len(), 3);
            let pick = (id.0 as usize + 2) % 3;
            Some(m.choices.iter().position(|c|matches!(&c.answer, Answer::Submit(Action::PickOptions{picks}) if picks == &[pick])).expect("missing RPS choice"))
        }
        (
            "Booster Tutor",
            Decision::PickCards {
                min, max, options, ..
            },
        ) => {
            assert_eq!((min, max, options.len()), (1, 1, 15));
            let pos = m.choices.iter().position(|c| match &c.answer {
                Answer::Toggle(id) => sel.cards.is_empty() && *id == options[7],
                Answer::Submit(Action::PickCards { cards }) => cards == &[options[7]],
                _ => false,
            });
            Some(pos.expect("cannot select and confirm booster card 8"))
        }
        _ => None,
    }
}

fn bot(mut g: Game, row: &Value) {
    let id = g.player(A).hand[0];
    let subgame = matches!(
        row["name"].as_str(),
        Some("Enter the Dungeon" | "The Countdown Is at One")
    );
    let act = practice::bot(&g, A);
    assert!(
        matches!(act,Action::Cast{card,..}|Action::PlayLand{card,..} if card==id),
        "AI: {act:?}"
    );
    g.submit(A, act).unwrap();
    for _ in 0..100 {
        let who = g.pending().player().expect("unexpected game end");
        let action =
            if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
                if g.stack.is_empty()
                    && (!subgame
                        || g.player(A)
                            .graveyard
                            .iter()
                            .any(|&id| g.obj(id).card.name == row["name"]))
                {
                    assert!(!g.player(A).hand.contains(&id));
                    resolved(&g, row);
                    return;
                }
                Action::Pass
            } else {
                practice::bot(&g, who)
            };
        g.submit(who, action).unwrap();
    }
    panic!("AI decision limit");
}

#[test]
fn table_resolution() {
    let mut db = practice::catalog_db(&[]);
    let mut support = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        include_str!("../table_cases.jsonl"),
        181,
        "TABLE",
        "table_tests::table_resolution",
        |mut g, row, frames, replies| {
            let ids = setup(&mut g, row["name"].as_str().unwrap(), &mut support, A, B);
            bot(g.clone(), row);
            super::wave_tests::drive_with_printings(
                g,
                row,
                frames,
                replies,
                ids,
                pick,
                resolved_client,
            );
        },
    );
}

#[test]
fn host_resolution() {
    let mut db = practice::catalog_db(&[]);
    let mut support = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        include_str!("../host_cases.jsonl"),
        17,
        "HOST",
        "table_tests::host_resolution",
        |mut g, row, frames, replies| {
            let ids = setup(&mut g, row["name"].as_str().unwrap(), &mut support, A, B);
            bot(g.clone(), row);
            super::wave_tests::drive_with_printings(
                g,
                row,
                frames,
                replies,
                ids,
                pick,
                resolved_client,
            );
        },
    );
}
