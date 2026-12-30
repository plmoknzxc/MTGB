use mtg_engine::{scenario, Action, CardDb, Decision, PlayerId, Target};
use serde_json::json;

#[test]
fn attacks_untapped_then_blocks_a_flyer() {
    let mut db = CardDb::from_texts([
        include_str!("../cards/treetop_recluse.txt"),
        include_str!("../cards/runeclaw_bear.txt"),
        include_str!("../cards/forest.txt"),
        "Name:Test Flyer\nManaCost:1 U\nTypes:Creature Bird\nPT:2/2\nK:Flying",
    ]);
    let state = serde_json::from_value(json!({
        "name": "Vigilance and reach",
        "players": [
            {"battlefield": ["Treetop Recluse", "Runeclaw Bear"], "library": ["Forest", "Forest"]},
            {"battlefield": ["Test Flyer"], "library": ["Forest", "Forest"]}
        ],
        "start": {"turn": 2, "active": 0, "phase": "main1"}
    }))
    .unwrap();
    let mut game = scenario::build(&mut db, &state).unwrap();
    let id = |name| {
        game.objects
            .iter()
            .find(|obj| obj.def.name == name)
            .unwrap()
            .id
    };
    let spider = id("Treetop Recluse");
    let bear = id("Runeclaw Bear");
    let flyer = id("Test Flyer");
    let owner = PlayerId(0);
    let opponent = PlayerId(1);
    for _ in 0..150 {
        match game.pending() {
            Decision::DeclareAttackers { player, .. } => {
                let (attacker, defender) = if player == owner {
                    (spider, opponent)
                } else {
                    (flyer, owner)
                };
                game.submit(
                    player,
                    Action::DeclareAttackers {
                        attackers: vec![(attacker, Target::Player(defender))],
                    },
                )
                .unwrap();
                if player == owner {
                    assert!(!game.obj(spider).tapped);
                }
            }
            Decision::DeclareBlockers { player, .. } if player == owner => {
                assert_eq!(game.player(opponent).life, 19);
                assert!(game.can_block(spider, flyer));
                assert!(!game.can_block(bear, flyer));
                game.submit(
                    owner,
                    Action::DeclareBlockers {
                        blocks: vec![(spider, flyer)],
                    },
                )
                .unwrap();
                return;
            }
            Decision::DeclareBlockers { player, .. } => {
                game.submit(player, Action::DeclareBlockers { blocks: vec![] })
                    .unwrap();
            }
            _ => {
                let (player, action) = scenario::default_answer(&game).unwrap();
                game.submit(player, action).unwrap();
            }
        }
    }
    panic!("Did not reach the opponent's attack");
}
