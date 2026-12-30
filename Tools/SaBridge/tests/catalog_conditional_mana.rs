mod support;

use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId};
use mtgb_sa::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);
const MOX: &str = "Mox Opal";
const TEMPLE: &str = "Temple of the False God";
const TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
const SPELLS: [&str; 6] = [
    "Savannah Lions",
    "Merfolk of the Pearl Trident",
    "Typhoid Rats",
    "Raging Goblin",
    "Llanowar Elves",
    "Mind Stone",
];

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

// Spend the enablers on one-drops before playing the land under test. Its
// colors cannot be supplied by the supporting land during automatic payment.
fn enter(db: &mut CardDb, name: &str, support: &[&str], spend: &[usize]) -> (Game, ObjectId) {
    let mut hand = vec![name];
    hand.extend(spend.iter().map(|&i| SPELLS[i]));
    hand.extend(SPELLS);
    let fixture = serde_json::from_value(json!({
        "name":name,
        "players":[
            {"hand":hand,"battlefield":support,"library":["Island","Island"]},
            {"battlefield":["Plains","Island","Swamp","Mountain","Forest","Memnite","Ornithopter","Mind Stone"],
             "library":["Island","Island"]}
        ],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(db, &fixture).unwrap();
    for _ in spend {
        g.submit(A, Action::cast(g.player(A).hand[1], vec![]))
            .unwrap();
        resolve(&mut g);
    }
    let card = g.player(A).hand[0];
    let play = if name == MOX {
        Action::cast(card, vec![])
    } else {
        Action::PlayLand { card, back: false }
    };
    g.submit(A, play).unwrap();
    let from = if name == MOX {
        let spell = g.stack[0].source;
        resolve(&mut g);
        spell
    } else {
        card
    };
    let id = g
        .battlefield
        .iter()
        .copied()
        .find(|&s| g.obj(s).moved_from == Some(from))
        .unwrap();
    assert!(!g.obj(id).tapped, "{name}");
    assert_eq!(g.player(A).pool.counts(), [0; 6]);
    assert_eq!(g.player(A).hand.len(), SPELLS.len());
    (g, id)
}

fn check(g: &Game, id: ObjectId, colors: &[usize]) {
    let name = &g.obj(id).def.name;
    let mut produced = Vec::new();
    for a in g.legal_mana_actions(A, &|s| s == id) {
        let mut branch = g.clone();
        branch.submit(A, a.clone()).unwrap();
        assert!(branch.obj(id).tapped, "{name}");
        assert_eq!(branch.pending(), Decision::Priority { player: A });
        assert!(branch.stack.is_empty());
        let pool = branch.player(A).pool.counts();
        assert!(branch.submit(A, a).is_err(), "{name} used twice");
        assert_eq!(branch.player(A).pool.counts(), pool);
        produced.push(pool);
    }
    let mut expected = Vec::new();
    for &i in colors {
        let mut pool = [0; 6];
        pool[i] = if name == TEMPLE { 2 } else { 1 };
        expected.push(pool);
    }
    produced.sort();
    expected.sort();
    assert_eq!(produced, expected, "{name}");

    // No mana floating, no other available source. Rejecting a cast must
    // leave the card in hand and the mana source untapped.
    for (i, spell) in SPELLS.iter().enumerate() {
        let mut branch = g.clone();
        let card = branch.player(A).hand[i];
        let cast = Action::cast(card, vec![]);
        let allowed = colors.contains(&i);
        assert_eq!(
            branch.check_action(A, &cast).is_ok(),
            allowed,
            "{name} paying for {spell}"
        );
        assert_eq!(
            branch.submit(A, cast).is_ok(),
            allowed,
            "{name} paying for {spell}"
        );
        assert_eq!(branch.obj(id).tapped, allowed, "{name} paying for {spell}");
        assert_eq!(branch.player(A).pool.counts(), [0; 6]);
        assert_eq!(branch.player(A).hand.contains(&card), !allowed);
        if allowed {
            let source = branch.stack[0].source;
            resolve(&mut branch);
            assert!(branch
                .battlefield
                .iter()
                .any(|&s| branch.obj(s).moved_from == Some(source)));
        }
    }
}

#[test]
fn verge_requires_either_land_type_under_your_control() {
    let mut db = catalog_db(&[]);
    for (name, primary, secondary) in [
        ("Blazemire Verge", 2, 3),
        ("Bleachbone Verge", 2, 0),
        ("Hushwood Verge", 4, 0),
        ("Willowrush Verge", 1, 4),
        ("Wastewood Verge", 4, 2),
        ("Gloomlake Verge", 1, 2),
        ("Floodfarm Verge", 0, 1),
        ("Thornspire Verge", 3, 4),
        ("Riverpyre Verge", 3, 1),
        ("Sunbillow Verge", 0, 3),
    ] {
        let (mut g, id) = enter(&mut db, name, &[], &[]);
        check(&g, id, &[primary]);
        assert!(
            g.submit(
                A,
                Action::ActivateMana {
                    source: id,
                    index: 1,
                    color: None
                }
            )
            .is_err(),
            "{name}"
        );
        assert!(!g.obj(id).tapped);
        for i in 0..5 {
            let (g, id) = enter(&mut db, name, &[TYPES[i]], &[i]);
            if i == primary || i == secondary {
                check(&g, id, &[primary, secondary]);
            } else {
                check(&g, id, &[primary]);
            }
        }
        support::record(name);
    }
    // Breeding Pool is an Island, despite being nonbasic and not named Island.
    let (g, id) = enter(&mut db, "Floodfarm Verge", &["Breeding Pool"], &[1]);
    check(&g, id, &[0, 1]);
}

#[test]
fn temple_counts_itself_but_not_opposing_lands() {
    let mut db = catalog_db(&[]);
    for n in [0, 3, 4, 5] {
        let (mut g, id) = enter(&mut db, TEMPLE, &vec!["Island"; n], &vec![1; n]);
        if n < 4 {
            check(&g, id, &[]);
            assert!(g
                .submit(
                    A,
                    Action::ActivateMana {
                        source: id,
                        index: 0,
                        color: None
                    }
                )
                .is_err());
        } else {
            check(&g, id, &[5]);
        }
    }
    support::record(TEMPLE);
}

#[test]
fn opal_counts_itself_and_rechecks_after_legend_rule() {
    let mut db = catalog_db(&[]);
    for n in 0..=2 {
        let (mut g, id) = enter(&mut db, MOX, &["Memnite", "Ornithopter"][..n], &[]);
        if n < 2 {
            check(&g, id, &[]);
            assert!(g
                .submit(
                    A,
                    Action::ActivateMana {
                        source: id,
                        index: 0,
                        color: Some(mtg_engine::mana::Color::W)
                    }
                )
                .is_err());
        } else {
            check(&g, id, &[0, 1, 2, 3, 4]);
        }
    }
    let (g, new) = enter(&mut db, MOX, &[MOX, "Memnite"], &[]);
    let Decision::PickCards {
        player: A,
        purpose: Purpose::LegendKeep,
        options,
        ..
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    assert_eq!(options.len(), 2);
    assert!(options.contains(&new));
    for keep in options {
        let mut branch = g.clone();
        branch
            .submit(A, Action::PickCards { cards: vec![keep] })
            .unwrap();
        assert!(branch.battlefield.contains(&keep));
        assert_eq!(branch.player(A).graveyard.len(), 1);
        assert_eq!(branch.obj(branch.player(A).graveyard[0]).def.name, MOX);
        check(&branch, keep, &[]);
    }
    support::record(MOX);
}
