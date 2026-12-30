mod support;

use mtg_engine::{scenario, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::json;

use mtgb_sa::*;

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("expected priority, got {:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

fn check_resolution(mut g: Game, p: &Printing, who: PlayerId, victim: ObjectId, action: Action) {
    let owner = g.obj(victim).owner;
    let name = g.obj(victim).def.name.clone();
    let field = g.battlefield.clone();
    let rules = p.face_script(false).split_once("Oracle:").unwrap().1;
    let rules = if rules.starts_with("Convoke") {
        rules.split_once("\\n").unwrap().1
    } else {
        rules
    };
    g.submit(who, action)
        .unwrap_or_else(|e| panic!("{}: {e}", p.name));
    assert!(g.player(who).hand.is_empty(), "{}", p.name);
    assert_eq!(g.stack.len(), 1, "{}", p.name);
    assert!(
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).owner == who
                && g.obj(id).def.types.has(mtg_engine::card::CardType::Land))
            .all(|&id| g.obj(id).tapped),
        "{} unpaid",
        p.name
    );
    pass(&mut g);
    pass(&mut g);
    assert!(
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
        "{}",
        p.name
    );
    for id in field {
        if id != victim {
            assert!(
                g.battlefield.contains(&id),
                "{} removed another permanent",
                p.name
            );
            assert_eq!(g.card_view(id).damage, 0, "{}", p.name);
        }
    }
    let seat = g.player(owner);
    let zone = if rules.starts_with("Exile ") {
        &seat.exile
    } else if rules.starts_with("Return ") {
        &seat.hand
    } else if rules.starts_with("Destroy ") {
        &seat.graveyard
    } else {
        let damage: i32 = rules
            .split_once(" deals ")
            .unwrap()
            .1
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        // The attacker is a 2/2 and the blocker a 2/9. Check both lethal
        // damage and exact marked damage before the combat damage step.
        if name == "Test Blocker" && damage < 9 || name == "Test Attacker" && damage < 2 {
            assert!(g.battlefield.contains(&victim), "{}", p.name);
            assert_eq!(g.card_view(victim).damage, damage, "{}", p.name);
            return;
        }
        &seat.graveyard
    };
    assert!(!g.battlefield.contains(&victim), "{}", p.name);
    assert!(
        zone.iter().any(|&id| g.obj(id).def.name == name),
        "{} wrong destination for {name}",
        p.name
    );
}

#[test]
fn removal_requires_an_actual_attacker_or_blocker() {
    let mut db = catalog_db(&[
        "Name:Test Attacker\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2",
        "Name:Test Blocker\nManaCost:5 G\nTypes:Creature Beast\nPT:2/9",
    ]);
    let mut tested = 0;
    for p in CARDS.iter().filter(|p| !p.removal.is_empty()) {
        let valid = p
            .script
            .split(" | ")
            .find_map(|s| s.strip_prefix("ValidTgts$ "));
        if !matches!(
            valid,
            Some(
                "Creature.attacking" | "Creature.blocking" | "Creature.attacking,Creature.blocking"
            )
        ) {
            continue;
        }
        let rules = p.face_script(false).split_once("Oracle:").unwrap().1;
        let attacker_ok = rules.contains("target attacking ");
        let blocker_ok = rules.contains("blocking creature");
        assert!(attacker_ok || blocker_ok, "{}", p.name);
        let mut lands: Vec<_> = p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("ManaCost:"))
            .unwrap()
            .split_whitespace()
            .flat_map(|symbol| match symbol {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        lands.push("Runeclaw Bear");
        let mut defenders = lands.clone();
        lands.push("Test Attacker");
        defenders.push("Test Blocker");
        let fixture = serde_json::from_value(json!({
            "name":p.name,
            "players":[
                {"hand":[p.name],"library":["Forest"],"battlefield":lands},
                {"hand":[p.name],"library":["Island"],"battlefield":defenders}
            ],
            "start":{"turn":2,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let find = |name: &str| {
            *g.battlefield
                .iter()
                .find(|&&id| g.obj(id).def.name == name)
                .unwrap()
        };
        let attacker = find("Test Attacker");
        let blocker = find("Test Blocker");
        let mut checked = [[false; 2]; 3];
        for _ in 0..20 {
            match g.pending() {
                Decision::DeclareAttackers { player, .. } => {
                    g.submit(
                        player,
                        Action::DeclareAttackers {
                            attackers: vec![(attacker, Target::Player(PlayerId(1)))],
                        },
                    )
                    .unwrap();
                }
                Decision::DeclareBlockers { player, .. } => {
                    g.submit(
                        player,
                        Action::DeclareBlockers {
                            blocks: vec![(blocker, attacker)],
                        },
                    )
                    .unwrap();
                }
                Decision::Priority { player } => {
                    let window = match g.step {
                        Step::DeclareAttackers => 1,
                        Step::DeclareBlockers => 2,
                        _ => 0,
                    };
                    let source = g.player(player).hand[0];
                    let actions = g.legal_actions_of_card(player, source);
                    // A spell/land may still be played on its land side during
                    // the active player's main phase, even without a target.
                    let mut expected = usize::from(
                        p.modal.is_some() && player == g.active && g.step == Step::Main1,
                    );
                    for &id in &g.battlefield {
                        let valid = id == attacker && attacker_ok && window >= 1
                            || id == blocker && blocker_ok && window == 2;
                        let target = Target::Object(id);
                        assert_eq!(
                            g.check_action(player, &Action::cast(source, vec![target]))
                                .is_ok(),
                            valid,
                            "{} {:?} {player:?} target {}",
                            p.name,
                            g.step,
                            g.obj(id).def.name
                        );
                        if valid {
                            expected += 1;
                            let action = actions
                                .iter()
                                .find(|a| {
                                    matches!(a, Action::Cast { choices, .. }
                                        if choices.targets.iter().flatten().copied().eq([target]))
                                })
                                .unwrap_or_else(|| panic!("{} omitted {target:?}", p.name));
                            check_resolution(g.clone(), p, player, id, action.clone());
                        }
                    }
                    assert_eq!(
                        actions.len(),
                        expected,
                        "{} {:?}: {actions:?}",
                        p.name,
                        g.step
                    );
                    checked[window][player.0 as usize] = true;
                    if checked == [[true; 2]; 3] {
                        break;
                    }
                    pass(&mut g);
                }
                d => panic!("{} unexpected {d:?}", p.name),
            }
        }
        assert_eq!(
            checked, [[true; 2]; 3],
            "{} missed a priority window",
            p.name
        );
        tested += 1;
        support::record(p.name);
    }
    assert!(tested > 0);
    println!("Checked {tested} combat removal spells at both seats before and after declarations");
}
