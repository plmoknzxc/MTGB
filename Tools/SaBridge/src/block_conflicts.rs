use super::*;
use mtg_engine::scenario;

const UNICORN: &str = "Prized Unicorn";
const MENACE: &str = "Menacing Unicorn";
const PIPER: &str = "Talruum Piper";
const PROTECTOR: &str = "Gaea's Protector";
const FLYER: &str = "Ornithopter";
const GROUND: &str = "Memnite";
const LONE: &str = "Craven Hulk";
const PEGASUS: &str = "Loyal Pegasus";

// Independent oracle for these fixtures only. Each blocker can block one attacker.
// Count requirements, never a preference for spreading damage (CR 509.1b-c).
fn score(attack: &[&str], defense: &[&str], assignment: &[usize]) -> Option<usize> {
    if assignment.iter().filter(|&&x| x != 0).count() == 1
        && defense
            .iter()
            .zip(assignment)
            .any(|(&b, &a)| a != 0 && matches!(b, LONE | PEGASUS))
    {
        return None;
    }
    let mut total = 0;
    for (i, &attacker) in attack.iter().enumerate() {
        let assigned = assignment.iter().enumerate().filter(|&(_, &a)| a == i + 1);
        let count = assigned.clone().count();
        total += match attacker {
            MENACE if count == 1 => return None,
            UNICORN | MENACE => count,
            PROTECTOR => usize::from(count > 0),
            PIPER => assigned
                .filter(|&(b, _)| matches!(defense[b], FLYER | PEGASUS))
                .count(),
            GROUND => 0,
            _ => unreachable!(),
        };
    }
    Some(total)
}

#[test]
fn simultaneous_blocks() {
    let variant = printing(UNICORN)
        .script
        .replacen(UNICORN, MENACE, 1)
        .replace("Oracle:", "K:Menace\nOracle:");
    let mut db = catalog_db(&[&variant]);
    let mut errors = vec![];
    let mut stats = [0; 5];
    for attack in [
        &[UNICORN, UNICORN][..],
        &[MENACE, UNICORN],
        &[UNICORN, MENACE],
        &[MENACE, MENACE],
        &[PROTECTOR, PROTECTOR],
        &[PIPER, PIPER],
        &[PIPER, PROTECTOR],
        &[PIPER, UNICORN],
        &[UNICORN, PROTECTOR],
        &[MENACE, PROTECTOR],
        &[PROTECTOR, PROTECTOR, GROUND],
        &[UNICORN, PIPER, PROTECTOR],
        &[PROTECTOR, PIPER, GROUND],
    ] {
        for defense in [
            &[GROUND][..],
            &[FLYER],
            &[GROUND, FLYER],
            &[FLYER, GROUND],
            &[FLYER, FLYER, FLYER],
            &[GROUND, FLYER, FLYER],
            &[FLYER, GROUND, GROUND],
            &[LONE],
            &[LONE, LONE],
            &[GROUND, LONE],
            &[PEGASUS, GROUND],
            &[LONE, FLYER, PEGASUS],
        ] {
            let spec = serde_json::from_value(serde_json::json!({
                "name":"conflicts", "players":[{"battlefield":attack,"library":["Forest"]},
                {"battlefield":defense,"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            }))
            .unwrap();
            let mut g = scenario::build(&mut db, &spec).unwrap();
            let field = g.battlefield.clone();
            let (ats, bs) = field.split_at(attack.len());
            for _ in 0..40 {
                match g.pending() {
                    Decision::DeclareAttackers { player, .. } => {
                        let attackers = ats
                            .iter()
                            .map(|&id| (id, Target::Player(PlayerId(1))))
                            .collect();
                        g.submit(player, Action::DeclareAttackers { attackers })
                            .unwrap();
                    }
                    Decision::DeclareBlockers { .. } => break,
                    _ => {
                        let (who, act) = default_answer(&g).unwrap();
                        g.submit(who, act).unwrap();
                    }
                }
            }
            let Decision::DeclareBlockers { player, .. } = g.pending() else {
                panic!("no blocker request: {attack:?} vs {defense:?}")
            };
            assert_eq!(has_menace(&g, ats[0]), attack[0] == MENACE);
            let radix = ats.len() + 1;
            let cases: Vec<_> = (0..radix.pow(bs.len() as u32))
                .map(|mut code| {
                    let assignment: Vec<_> = bs
                        .iter()
                        .map(|_| {
                            let digit = code % radix;
                            code /= radix;
                            digit
                        })
                        .collect();
                    let value = score(attack, defense, &assignment);
                    (assignment, value)
                })
                .collect();
            let best = cases.iter().filter_map(|c| c.1).max().unwrap();
            let bot_action = bot(&g, player);
            let Action::DeclareBlockers { blocks: cpu } = &bot_action else {
                panic!()
            };
            let mut bot_ok = false;
            for (assignment, value) in cases {
                let expected = value == Some(best);
                let blocks: Vec<_> = bs
                    .iter()
                    .zip(&assignment)
                    .filter(|&(_, &a)| a != 0)
                    .map(|(&b, &a)| (b, ats[a - 1]))
                    .collect();
                let menu = menu(
                    &g,
                    &Selection {
                        blocks: blocks.clone(),
                        ..Default::default()
                    },
                    false,
                )
                .unwrap();
                let ok = menu.choices.iter().any(|c| c.key == "ok");
                let raw = g
                    .clone()
                    .submit(
                        player,
                        Action::DeclareBlockers {
                            blocks: blocks.clone(),
                        },
                    )
                    .is_ok();
                if ok != expected || (expected && !raw) {
                    errors.push(format!("{attack:?} vs {defense:?} {assignment:?}: expected={expected} ok={ok} raw={raw}"));
                }
                bot_ok |=
                    expected && blocks.len() == cpu.len() && blocks.iter().all(|p| cpu.contains(p));
                stats[0] += 1;
                stats[1] += usize::from(expected);
                stats[2] += usize::from(raw && !expected);
                stats[3] += usize::from(ok != expected);
            }
            if !bot_ok || g.submit(player, bot_action.clone()).is_err() {
                errors.push(format!("AI {attack:?} vs {defense:?}: {bot_action:?}"));
            }
            stats[4] += 1;
        }
    }
    println!(
        "assignments={} legal={} raw_false_accept={} menu_errors={} boards={}",
        stats[0], stats[1], stats[2], stats[3], stats[4]
    );
    assert!(
        errors.is_empty(),
        "{} failures: {:#?}",
        errors.len(),
        &errors[..errors.len().min(12)]
    );
}
