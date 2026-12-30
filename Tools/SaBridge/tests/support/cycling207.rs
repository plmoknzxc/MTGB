//! A cycling trigger resolves above the draw, even if it affects both seats.
use super::{pass, A};
use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use serde_json::json;
const B: PlayerId = PlayerId(1);
pub(super) const FIXTURES: &[&str] = &[
    "Name:Cycle Halfling\nManaCost:1\nTypes:Creature Halfling\nPT:1/1",
    "Name:Cycle Cat\nManaCost:1\nTypes:Creature Cat\nPT:2/2",
    "Name:Cycle Soldier\nManaCost:1\nTypes:Creature Soldier\nPT:2/2",
    "Name:Cycle Wizard\nManaCost:1\nTypes:Creature Wizard\nPT:2/2",
    "Name:Cycle Elf\nManaCost:1\nTypes:Creature Elf\nPT:2/2",
    "Name:Cycle Zombie\nManaCost:1\nTypes:Creature Zombie\nPT:2/2",
    "Name:Cycle Enchantment\nManaCost:1\nTypes:Enchantment",
];
pub(super) fn verify(db: &mut CardDb, n: &str) -> bool {
    let (cost, creature, delta, keywords): (&[&str], &str, i32, &[&str]) = match n {
        "Basri, Tomorrow's Champion" => (
            &["Forest", "Forest", "Plains"],
            "Cycle Cat",
            0,
            &["Hexproof", "Indestructible"],
        ),
        "Blast from the Past" => (&["Forest", "Mountain"], "Runeclaw Bear", 0, &[]),
        "Dismantling Wave" => (
            &[
                "Forest", "Forest", "Forest", "Forest", "Forest", "Forest", "Plains", "Plains",
            ],
            "Memnite",
            0,
            &[],
        ),
        "Edge of Autumn" => (&["Island"], "Runeclaw Bear", 0, &[]),
        "Gempalm Avenger" => (
            &["Forest", "Forest", "Plains"],
            "Cycle Soldier",
            1,
            &["FirstStrike"],
        ),
        "Gempalm Sorcerer" => (
            &["Forest", "Forest", "Island"],
            "Cycle Wizard",
            0,
            &["Flying"],
        ),
        "Gempalm Strider" => (
            &["Forest", "Forest", "Forest", "Forest"],
            "Cycle Elf",
            2,
            &[],
        ),
        "Gempalm Polluter" => (&["Swamp", "Swamp"], "Cycle Zombie", 0, &[]),
        "The Balrog of Moria" => (
            &["Forest", "Forest", "Forest", "Mountain"],
            "Runeclaw Bear",
            0,
            &[],
        ),
        _ => return false,
    };
    let build = |db: &mut CardDb, lands: &[&str]| {
        let mut field = lands.to_vec();
        field.extend([creature, "Runeclaw Bear"]);
        let fixture = serde_json::from_value(json!({"name":n,
 "players":[{"hand":[n],"battlefield":field,"library":["Forest","Plains","Swamp"]},
 {"battlefield":[creature,"Cycle Enchantment"],"library":["Forest","Island","Mountain"]}],
 "start":{"turn":2,"active":1,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(db, &fixture).unwrap();
        pass(&mut g);
        g
    };
    let activate = |g: &Game| {
        g.legal_actions_of_card(A, g.player(A).hand[0])
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
    };
    assert!(
        activate(&build(db, &cost[1..])).is_none(),
        "{n} insufficient payment"
    );
    let mut g = build(db, cost);
    let src = g.player(A).hand[0];
    let top = *g.player(A).library.last().unwrap();
    let (ours, bystander, theirs, enchant) = (
        g.battlefield[cost.len()],
        g.battlefield[cost.len() + 1],
        g.battlefield[cost.len() + 2],
        g.battlefield[cost.len() + 3],
    );
    let land = g.battlefield[0];
    let act = activate(&g).expect(n);
    assert!(g
        .legal_actions_glance(A)
        .iter()
        .any(|a| matches!(a,Action::Activate{source,..}if *source==src)
            || matches!(a,Action::Cast{card,..}if *card==src)));
    g.submit(A, act.clone()).unwrap();
    assert!(g.check_action(A, &act).is_err());
    assert!(g.player(A).hand.is_empty());
    let grave = |g: &Game, i| {
        g.player(A)
            .graveyard
            .iter()
            .any(|&id| g.obj(id).moved_from == Some(i))
    };
    if n == "Edge of Autumn" {
        assert!(grave(&g, land));
        assert_eq!(g.player(A).graveyard.len(), 2);
    } else {
        assert!(g
            .battlefield
            .iter()
            .take(cost.len())
            .all(|&id| g.obj(id).tapped));
    }
    if n == "Blast from the Past" {
        assert_eq!(g.stack.len(), 2);
        let ex = g.player(A).exile[0];
        assert_eq!(g.obj(ex).moved_from, Some(src));
        pass(&mut g);
        pass(&mut g);
        assert!(grave(&g, ex));
    } else {
        assert!(grave(&g, src));
    }
    if n == "Gempalm Polluter" {
        let Decision::PickTargets { options, .. } = g.pending() else {
            panic!("expected trigger target")
        };
        assert!(options.contains(&Target::Player(B)));
        g.submit(
            A,
            Action::PickTargets {
                targets: vec![Target::Player(B)],
            },
        )
        .unwrap();
    }
    if !matches!(n, "Edge of Autumn" | "Blast from the Past") {
        assert_eq!(g.stack.len(), 2, "{n}");
        for _ in 0..16 {
            if g.stack.len() == 1 && matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            let (player, answer) = scenario::default_answer(&g).unwrap();
            g.submit(player, answer).unwrap();
        }
    }
    assert_eq!(g.stack.len(), 1);
    assert!(g.player(A).hand.is_empty());
    let check = |g: &Game, id, active: bool| {
        let view = g.card_view(id);
        let pt = if active { 2 + delta } else { 2 };
        assert_eq!((view.power, view.toughness), (Some(pt), Some(pt)), "{n}");
        for &k in keywords {
            assert_eq!(
                view.keywords.iter().any(|kw| format!("{kw:?}") == k),
                active,
                "{n} {k}"
            );
        }
    };
    match n {
        "Dismantling Wave" => {
            assert!(grave(&g, ours));
            for id in [theirs, enchant] {
                assert!(g
                    .player(B)
                    .graveyard
                    .iter()
                    .any(|&j| g.obj(j).moved_from == Some(id)));
            }
            assert!(g.battlefield.contains(&bystander));
        }
        "The Balrog of Moria" => {
            let tokens: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).token)
                .collect();
            assert_eq!(tokens.len(), 2);
            assert!(tokens.iter().all(|&&id| g.obj(id).controller == A
                && g.characteristics(id).types.has_subtype("Treasure")));
        }
        "Gempalm Polluter" => assert_eq!((g.player(A).life, g.player(B).life), (20, 18)),
        _ => {
            check(&g, ours, true);
            check(&g, theirs, !n.starts_with("Basri,"));
            check(&g, bystander, false);
        }
    }
    pass(&mut g);
    pass(&mut g);
    assert!(g.stack.is_empty());
    assert_eq!(g.player(A).hand.len(), 1);
    assert_eq!(g.obj(g.player(A).hand[0]).moved_from, Some(top));
    if !keywords.is_empty() || delta != 0 {
        for _ in 0..60 {
            if g.active == A {
                break;
            }
            let (who, a) = scenario::default_answer(&g).unwrap();
            g.submit(who, a).unwrap();
        }
        assert_eq!(g.active, A);
        check(&g, ours, false);
        check(&g, theirs, false);
    }
    super::support::record(n);
    true
}
