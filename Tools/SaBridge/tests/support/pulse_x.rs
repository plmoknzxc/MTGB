//! X=0, 1 and 2 casts using exactly the printed mana, including the attack step
//! and separate target and allocation decisions.
use super::{token_mana, A, B};
use mtg_engine::{scenario, Action, CardDb, Decision, Game, Target};
use mtgb_sa::Printing;
use serde_json::json;

fn step(g: &mut Game) {
    let (p, a) = scenario::default_answer(g).unwrap();
    g.submit(p, a).unwrap();
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    for x in 0..=2 {
        trial(db, p, x)
    }
}

fn trial(db: &mut CardDb, p: &Printing, x: usize) {
    let n = p.name;
    let cost = p
        .script
        .lines()
        .find_map(|s| s.strip_prefix("ManaCost:"))
        .unwrap()
        .replace('X', &x.to_string());
    let mut lands = token_mana::lands(&cost);
    if n == "Consume Spirit" {
        lands.fill("Swamp")
    }
    let mana = lands.len();
    let attack = matches!(n, "Excise" | "Hail of Arrows");
    if n == "Biomass Mutation" {
        lands.push("Runeclaw Bear");
    }
    let enemy = match n {
        "By Force" => vec!["Memnite"; 2],
        "Avalanche" => vec!["Snow-Covered Forest"; 2],
        "Winter Blast" => vec!["Air Elemental"; 2],
        "Day of Black Sun" => vec!["Memnite", "Elite Vanguard", "Runeclaw Bear"],
        _ => vec!["Rumbling Baloth"; 2],
    };
    let spec=serde_json::from_value(json!({"name":n,"players":[
    {"battlefield":lands,"hand":[n],"graveyard":["Runeclaw Bear","Wind Drake"],"library":vec!["Forest";8]},
    {"battlefield":enemy,"library":["Forest","Island","Forest","Island"]}],
    "start":{"turn":4,"active":usize::from(attack),"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let targets = g.battlefield[g.battlefield.len() - enemy.len()..].to_vec();
    let id = g.player(A).hand[0];
    if attack {
        while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
            step(&mut g)
        }
        g.submit(
            B,
            Action::DeclareAttackers {
                attackers: vec![(targets[0], Target::Player(A))],
            },
        )
        .unwrap();
        g.submit(B, Action::Pass).unwrap();
    }
    let mut cast = Action::cast(id, vec![]);
    let Action::Cast { choices, .. } = &mut cast else {
        unreachable!()
    };
    choices.x = x as u32;
    choices.targets = match n {
        "By Force" | "Avalanche" | "Dregs of Sorrow" | "Gridlock" | "Malicious Advice"
        | "Thrive" | "Selective Snare" | "Winter Blast" | "Meteor Blast" | "Meteor Swarm" => {
            vec![targets[..x].iter().copied().map(Target::Object).collect()]
        }
        "Hail of Arrows" => vec![targets[..x.min(1)]
            .iter()
            .copied()
            .map(Target::Object)
            .collect()],
        "Excise" | "Exponential Growth" => vec![vec![Target::Object(targets[0])]],
        "Rolling Thunder" if x == 0 => vec![vec![]],
        "Rolling Thunder" | "Meteor Shower" | "Consume Spirit" => vec![vec![Target::Player(B)]],
        "Mathemagics" => vec![vec![Target::Player(A)]],
        "Soul Strings" => vec![g
            .player(A)
            .graveyard
            .iter()
            .copied()
            .map(Target::Object)
            .collect()],
        _ => vec![],
    };
    let mut over = cast.clone();
    if let Action::Cast { choices, .. } = &mut over {
        choices.x += 1
    }
    assert!(g.check_action(A, &over).is_err(), "{n} overspend {x}");
    g.submit(A, cast)
        .unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
    if matches!(g.pending(), Decision::Allocate { .. }) {
        step(&mut g)
    }
    assert_eq!(g.stack.last().unwrap().x, x as u32, "{n}");
    assert!(
        g.battlefield.iter().take(mana).all(|&o| g.obj(o).tapped),
        "{n}"
    );
    for _ in 0..42 {
        if matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() {
            break;
        }
        if let Decision::PickOptions { player, .. } = g.pending() {
            if n == "Soul Strings" || n == "Excise" {
                g.submit(player, Action::PickOptions { picks: vec![1] })
                    .unwrap();
                continue;
            }
        }
        step(&mut g);
    }
    assert!(
        matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty(),
        "{n}"
    );
    let a = g.player(A);
    let b = g.player(B);
    let z = x as i32;
    let first = targets[0];
    match n {
        "By Force" | "Avalanche" | "Dregs of Sorrow" | "Meteor Blast" | "Meteor Swarm" => {
            assert_eq!(b.graveyard.len(), x, "{n}");
            if n == "Dregs of Sorrow" {
                assert_eq!(a.hand.len(), x)
            }
        }
        "Gridlock" | "Malicious Advice" | "Winter Blast" => {
            for (j, &o) in targets.iter().enumerate() {
                assert_eq!(g.obj(o).tapped, j < x, "{n}");
                assert_eq!(
                    g.obj(o).damage,
                    if j < x && n == "Winter Blast" { 2 } else { 0 }
                );
            }
            assert_eq!(a.life, if n == "Malicious Advice" { 20 - z } else { 20 });
        }
        "Biomass Mutation" => {
            assert_eq!(a.graveyard.len(), 3 + usize::from(x == 0));
            if x > 0 {
                let v = g.card_view(g.battlefield[mana]);
                assert_eq!((v.power, v.toughness), (Some(z), Some(z)));
            }
        }
        "Excise" => assert_eq!(b.exile.len(), 1),
        "Rolling Thunder" | "Meteor Shower" => {
            assert_eq!(b.life, 20 - z - i32::from(n == "Meteor Shower"))
        }
        "Bond of Agony" => assert_eq!((a.life, b.life), (20 - z, 20 - z)),
        "Selective Snare" => assert_eq!(b.hand.len(), x),
        "Hail of Arrows" => assert_eq!(g.obj(first).damage, z),
        "Debt to the Deathless" => assert_eq!((a.life, b.life), (20 + 2 * z, 20 - 2 * z)),
        "Mathemagics" => assert_eq!(a.hand.len(), 1 << x),
        "Thrive" => {
            for (j, &o) in targets.iter().enumerate() {
                assert_eq!(g.card_view(o).power, Some(4 + i32::from(j < x)))
            }
        }
        "Soul Strings" => assert_eq!(a.hand.len(), 2),
        "Consume Spirit" => assert_eq!((a.life, b.life), (20 + z, 20 - z)),
        "Exponential Growth" => assert_eq!(g.card_view(first).power, Some(4 << x)),
        "Nuclear Fallout" => {
            if x == 2 {
                assert_eq!(b.graveyard.len(), 2)
            } else {
                assert_eq!(g.card_view(first).power, Some(4 - 2 * z))
            }
        }
        "Day of Black Sun" => assert_eq!(b.graveyard.len(), x + 1),
        _ => panic!("unreviewed {n}"),
    }
}
