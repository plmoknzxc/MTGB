//! Exercise the menu and the selected result, not only the printed keywords.
use super::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);

fn enter(db: &mut mtg_engine::CardDb, seats: usize, name: &str) -> Game {
    let mut players = vec![json!({"battlefield":["Memnite"],"library":["Island"]}); seats];
    players[0] = json!({
        "hand":[name],
        "battlefield":["Island","Plains","Plains","Plains","Memnite","Ornithopter","Grizzly Bears"],
        "library":["Island","Forest","Shock","Forest","Swamp"]
    });
    let state = serde_json::from_value(json!({
        "name":name,"players":players,"start":{"turn":5,"active":0,"phase":"main1"}
    }))
    .unwrap();
    let mut g = mtg_engine::scenario::build(db, &state).unwrap();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
        .unwrap();
    for _ in 0..32 {
        match g.pending() {
            Decision::Priority { player } => {
                g.submit(player, Action::Pass).unwrap();
            }
            Decision::PickOptions {
                player,
                purpose: Purpose::Optional,
                options,
                ..
            } => {
                let yes = options.iter().position(|o| *o == Opt::Yes).unwrap();
                g.submit(player, Action::PickOptions { picks: vec![yes] })
                    .unwrap();
            }
            Decision::PickCards {
                player: A,
                purpose: Purpose::Search,
                ..
            } => return g,
            pending => panic!("{name} unexpected request: {pending:?}"),
        }
    }
    panic!("{name} did not present a choice")
}

fn offered(g: &Game, selected: &[ObjectId]) -> (Vec<ObjectId>, Option<Action>) {
    let sel = Selection {
        cards: selected.to_vec(),
        ..Selection::default()
    };
    let m = menu(g, &sel, false).unwrap();
    assert_eq!(m.kind, "InputSelectCardsFromList");
    let mut options = Vec::new();
    let mut confirm = None;
    for choice in m.choices {
        match choice.answer {
            Answer::Toggle(id) => options.push(id),
            Answer::Submit(a @ Action::PickCards { .. }) => confirm = Some(a),
            _ => panic!("unexpected search choice {}", choice.key),
        }
    }
    (options, confirm)
}

#[test]
fn one_or_three_creatures_return_from_the_battlefield() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        for (name, count) in [
            ("Whitemane Lion", 1),
            ("Shrieking Drake", 1),
            ("Dust Elemental", 3),
        ] {
            let mut g = enter(&mut db, seats, name);
            let (options, empty) = offered(&g, &[]);
            assert!(empty.is_none(), "{name}: mandatory return");
            assert!(battlefield_search(&g, &options));
            assert_eq!(options.len(), 4);
            assert!(options.iter().all(|&c| g.obj(c).controller == A));
            let picked: Vec<_> = options
                .into_iter()
                .filter(|&c| g.obj(c).card.name != name)
                .take(count)
                .collect();
            if count > 1 {
                assert!(offered(&g, &picked[..count - 1]).1.is_none());
            }
            let (undo, submit) = offered(&g, &picked);
            assert!(picked.iter().all(|c| undo.contains(c)));
            g.submit(A, submit.unwrap()).unwrap();
            assert_eq!(g.player(A).hand.len(), count);
            assert!(picked.iter().all(|&c| g
                .obj(c)
                .moved_to
                .is_some_and(|id| g.player(A).hand.contains(&id))));
            assert!(g.battlefield.iter().any(|&c| g.obj(c).card.name == name));
        }
    }
}

#[test]
fn basic_land_goes_to_top_after_shuffle() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut g = enter(&mut db, seats, "Dune Mover");
        let (options, _) = offered(&g, &[]);
        assert!(!battlefield_search(&g, &options));
        assert_eq!(options.len(), 4);
        assert!(options
            .iter()
            .all(|&c| g.player(A).library.contains(&c) && g.obj(c).card.name != "Shock"));
        assert!(options.is_sorted_by_key(|&id| (object_name(&g, id), id.0)));
        let swamp = options
            .into_iter()
            .find(|&c| g.obj(c).card.name == "Swamp")
            .unwrap();
        let (_, submit) = offered(&g, &[swamp]);
        g.submit(A, submit.unwrap()).unwrap();
        assert_eq!(g.player(A).library.len(), 5);
        assert_eq!(
            g.obj(*g.player(A).library.last().unwrap()).card.name,
            "Swamp"
        );
        assert!(g.player(A).hand.is_empty());
    }
}
