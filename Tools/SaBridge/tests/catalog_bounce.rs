mod support;

use mtg_engine::{decision::Purpose, scenario, Action, Decision, Game, PlayerId};
use mtgb_sa::{catalog_db, CARDS};
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn resolve(g: &mut Game) {
    for player in [A, B] {
        g.submit(player, Action::Pass).unwrap();
    }
}

#[test]
fn return_one_land_and_produce_both_units() {
    let mut db = catalog_db(&[]);
    let mut tested = 0;
    for p in CARDS.iter().filter(|p| p.returns_land()) {
        let name = p.name;
        let output = p
            .script
            .split_once("Oracle:")
            .unwrap()
            .1
            .split_once("{T}: Add ")
            .unwrap()
            .1;
        let expected =
            ["{W}", "{U}", "{B}", "{R}", "{G}", "{C}"].map(|s| output.matches(s).count() as u32);
        assert_eq!(expected.iter().sum::<u32>(), 2);
        for alone in [true, false] {
            let field = if alone {
                vec!["Memnite"]
            } else {
                vec!["Memnite", "Forest", "Forest"]
            };
            let state = serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":field,"hand":[name],"library":["Island","Plains"]},
                {"battlefield":["Island"],"library":["Island","Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut g = scenario::build(&mut db, &state).unwrap();
            let id = g.player(A).hand[0];
            let play = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .unwrap();
            let original = g.battlefield.clone();
            g.submit(A, play).unwrap();
            let src = *g.battlefield.last().unwrap();
            assert!(g.obj(src).tapped);
            assert_eq!(g.stack.len(), 1);
            assert_eq!(g.stack[0].source, src);
            assert!(g.stack[0].targets.iter().flatten().next().is_none());
            assert!(g.legal_mana_actions(A, &|s| s == src).is_empty());
            let library = g.player(A).library.clone();
            resolve(&mut g);
            if alone {
                assert_eq!(g.battlefield, original);
                assert_eq!(g.player(A).hand.len(), 1);
                assert_eq!(g.obj(g.player(A).hand[0]).moved_from, Some(src));
                assert!(g.legal_actions_of_card(A, g.player(A).hand[0]).is_empty());
                continue;
            }
            let Decision::PickCards {
                player: A,
                source: Some(origin),
                purpose: Purpose::Search,
                options,
                min: 1,
                max: 1,
            } = g.pending()
            else {
                panic!("{name}: {:?}", g.pending())
            };
            assert_eq!(origin, src);
            assert_eq!(options, vec![original[1], original[2], src]);
            for cards in [
                vec![],
                vec![original[0]],
                vec![original[3]],
                vec![original[1], src],
            ] {
                assert!(
                    g.clone().submit(A, Action::PickCards { cards }).is_err(),
                    "{name} invalid choice"
                );
            }
            let mut self_return = g.clone();
            self_return
                .submit(A, Action::PickCards { cards: vec![src] })
                .unwrap();
            assert_eq!(self_return.battlefield, original);
            g.submit(
                A,
                Action::PickCards {
                    cards: vec![original[2]],
                },
            )
            .unwrap();
            assert!(g.battlefield.contains(&original[1]));
            assert!(!g.battlefield.contains(&original[2]));
            assert_eq!(g.obj(g.player(A).hand[0]).moved_from, Some(original[2]));
            assert_eq!(g.player(A).library, library);
            assert!(g.obj(src).tapped && g.stack.is_empty());
            for _ in 0..100 {
                if g.turn > 4 && g.active == A && g.step == mtg_engine::Step::Main1 {
                    break;
                }
                let (seat, action) = scenario::default_answer(&g).unwrap();
                g.submit(seat, action).unwrap();
            }
            let actions = g.legal_mana_actions(A, &|s| s == src);
            assert_eq!(actions.len(), 1, "{name}");
            g.submit(A, actions[0].clone()).unwrap();
            assert!(g.obj(src).tapped);
            assert_eq!(g.player(A).pool.counts(), expected, "{name}");
            assert!(g.legal_mana_actions(A, &|s| s == src).is_empty());
        }
        support::record(name);
        tested += 1;
    }
    assert_eq!(tested, 11);
}
