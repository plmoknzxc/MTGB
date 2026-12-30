use mtg_engine::{scenario, Action, PlayerId, Target};
use mtgb_sa::{catalog_db, CARDS};
use serde_json::json;
use std::collections::BTreeSet;
#[test]
fn random_discard_is_not_a_fixed_pick() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    let b = PlayerId(1);
    // This board pays the mana and supplies legal targets for these specific profiles.
    let cases = [
        "Acceptable Losses",
        "Amok",
        "Coral Helm",
        "Dwarven Strike Force",
        "Frenetic Ogre",
        "Mage il-Vec",
        "Meteor Storm",
        "Ogre Shaman",
        "Pardic Lancer",
        "Pardic Swordsmith",
        "Sonic Burst",
        "Sonic Seizure",
        "Stormbind",
    ];
    for name in cases {
        let p = CARDS
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        let chain = p.chain.unwrap();
        let spell = chain.event == "target_spell";
        let mut hand = vec!["Plains", "Island", "Swamp", "Mountain", "Forest"];
        if spell {
            hand.push(p.name);
        }
        let mut field = vec![
            "Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Forest", "Forest",
        ];
        if !spell {
            field.push(p.name);
        }
        let mut reached = BTreeSet::new();
        for seed in 1..=32 {
            let mut g = scenario::build(
                &mut db,
                &serde_json::from_value(json!({"name":p.name,"seed":seed,"players":[
                {"hand":hand,"battlefield":field,"library":["Island","Forest"]},
                {"battlefield":["Grizzly Bears"],"library":["Island","Forest"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}}))
                .unwrap(),
            )
            .unwrap();
            let victim = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == b)
                .unwrap();
            let source = if spell {
                *g.player(a).hand.last().unwrap()
            } else {
                *g.battlefield
                    .iter()
                    .find(|&&id| g.obj(id).card.name == p.name)
                    .unwrap()
            };
            let action = g
                .legal_actions_of_card(a, source)
                .into_iter()
                .find(|act| {
                    let choices = match act {
                        Action::Activate { choices, .. } if !spell => choices,
                        Action::Cast { choices, .. } if spell => choices,
                        _ => return false,
                    };
                    choices
                        .targets
                        .iter()
                        .flatten()
                        .all(|t| *t == Target::Object(victim) || *t == Target::Player(b))
                })
                .unwrap_or_else(|| panic!("{}", p.name));
            // Replaying this choice must consume randomness identically.
            let mut replay = g.clone();
            g.submit(a, action.clone()).unwrap();
            replay.submit(a, action).unwrap();
            let discarded = |game: &mtg_engine::Game| {
                game.player(a)
                    .graveyard
                    .iter()
                    .map(|&id| game.obj(id).card.name.clone())
                    .collect::<BTreeSet<_>>()
            };
            let got = discarded(&g);
            assert_eq!(got, discarded(&replay));
            assert_eq!(got.len(), if p.name == "Meteor Storm" { 2 } else { 1 });
            assert!(!got.contains(p.name));
            reached.extend(got);
        }
        assert_eq!(reached.len(), 5, "{}", p.name);
    }
}
