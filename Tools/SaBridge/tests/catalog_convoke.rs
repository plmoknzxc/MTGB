mod support;
#[path = "support/peak215_spell.rs"]
mod peak215_spell;

use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Step, Target};
use mtgb_sa::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn attack(g: &mut Game) {
    let id = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Trial Beast")
        .unwrap();
    for _ in 0..80 {
        match g.pending() {
            Decision::DeclareAttackers { .. } => {
                g.submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(A))],
                    },
                )
                .unwrap();
            }
            Decision::Priority { player: A } if g.step == Step::DeclareAttackers => return,
            _ => {
                let (player, action) = scenario::default_answer(g).unwrap();
                g.submit(player, action).unwrap();
            }
        }
    }
    panic!("no combat window");
}

#[test]
fn each_assisted_spell_pays_once() {
    let mut db = catalog_db(&[
        "Name:Trial Relic\nManaCost:1\nTypes:Artifact",
        "Name:Trial Beast\nManaCost:1\nTypes:Creature Beast\nPT:5/5",
        "Name:Trial White\nManaCost:W\nTypes:Creature Human\nPT:1/1",
        "Name:Trial Blue\nManaCost:U\nTypes:Creature Human\nPT:1/1",
        "Name:Trial Black\nManaCost:B\nTypes:Creature Human\nPT:1/1",
        "Name:Trial Red\nManaCost:R\nTypes:Creature Human\nPT:1/1",
        "Name:Trial Green\nManaCost:G\nTypes:Creature Human\nPT:1/1",
    ]);
    let mut tested = [0, 0];
    for p in CARDS
        .iter()
        .filter(|p| p.script.contains("\nK:Convoke\n") || p.script.contains("\nK:Improvise\n"))
    {
        let name = p.name;
        if name == "Hogaak, Arisen Necropolis" {
            peak215_spell::hogaak(&mut db, name);
            support::record(name);
            tested[0] += 1;
            continue;
        }
        let improvise = p.script.contains("\nK:Improvise\n");
        let mut mine = vec![];
        for symbol in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
            let pair = match symbol {
                "X" => { mine.extend([if improvise { "Trial Relic" } else { "Trial Beast" }; 2]); continue; }
                "W" | "WU" => ("Trial White", "Plains"),
                "U" => ("Trial Blue", "Island"),
                "B" => ("Trial Black", "Swamp"),
                "R" => ("Trial Red", "Mountain"),
                "G" => ("Trial Green", "Forest"),
                n => {
                    mine.extend(vec![
                        if improvise {
                            "Trial Relic"
                        } else {
                            "Trial Beast"
                        };
                        n.parse().unwrap()
                    ]);
                    continue;
                }
            };
            mine.push(if improvise { pair.1 } else { pair.0 });
        }
        let combat = p.script.contains("attacking or blocking creature") || name=="Cut Short";
        let counter = p.script.contains("A:SP$ Counter ");
        let fixture=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":mine,"hand":[name],"graveyard":["Trial Beast","Trial Green"],"library":vec!["Forest";10]},
            {"battlefield":["Trial Beast","Trial Relic","Trial Green"],"hand":["Ornithopter"],"library":["Island"]}],
            "start":{"turn":2,"active":usize::from(combat||counter),"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        if combat {
            attack(&mut g);
        }
        if counter {
            g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
                .unwrap();
            if g.pending() == (Decision::Priority { player: B }) {
                g.submit(B, Action::Pass).unwrap();
            }
        }
        let card = g.player(A).hand[0];
        let Action::Cast { mut choices, .. } = g
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap_or_else(|| panic!("no legal cast {name}"))
        else {
            unreachable!()
        };
        if p.script.contains("ManaCost:X "){choices.x=2;}
        let sources: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| g.obj(id).controller == A)
            .collect();
        let workers: Vec<_> = sources
            .iter()
            .copied()
            .filter(|&id| g.obj(id).card.name.starts_with("Trial"))
            .collect();
        let candidates = g.cast_tap_to_pay_candidates(A, card, &choices);
        assert_eq!(candidates.len(), workers.len(), "{name}");
        assert!(workers.iter().all(|id| candidates.contains(id)), "{name}");
        let mut manual = choices.clone();
        manual.tap_to_pay = workers.clone();
        let mut invalid = manual.clone();
        invalid.tap_to_pay.push(workers[0]);
        assert!(
            g.check_action(
                A,
                &Action::Cast {
                    card,
                    choices: invalid
                }
            )
            .is_err(),
            "{name} duplicate"
        );
        let mut poor = g.clone();
        std::sync::Arc::make_mut(&mut poor.objects[workers[0].0 as usize]).tapped = true;
        for plan in [choices, manual] {
            let preview = g
                .cast_payment_sources(A, card, &plan)
                .unwrap_or_else(|| panic!("{name} preview"));
            assert_eq!(preview.len(), mine.len(), "{name}");
            assert!(sources.iter().all(|id| preview.contains(id)), "{name}");
            let action = Action::Cast {
                card,
                choices: plan,
            };
            assert!(poor.check_action(A, &action).is_err(), "{name} short");
            let mut trial = g.clone();
            trial
                .submit(A, action)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(trial.stack.len(), 1 + usize::from(counter), "{name}");
            assert!(
                sources
                    .iter()
                    .all(|&id| trial.obj(id).tapped && !g.obj(id).tapped),
                "{name}"
            );
        }
        support::record(name);
        tested[usize::from(improvise)] += 1;
    }
    assert!(tested.iter().all(|&n| n > 0));
    println!("Convoke and improvise spells {tested:?}");
}

#[test]
fn coloured_mana_is_not_generic() {
    let mut db = catalog_db(&[]);
    for (spell, field) in [
        ("Gather Courage", vec!["Ornithopter", "Plains"]),
        ("Reverse Engineer", vec!["Ornithopter"; 5]),
        ("Halo Hopper", vec!["Ornithopter", "Forest"]),
    ] {
        let setup = serde_json::from_value(json!({"name":spell,"players":[
            {"hand":[spell],"battlefield":field,"library":["Forest"]},
            {"battlefield":["Runeclaw Bear","Ornithopter"],"library":["Island"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}}))
        .unwrap();
        let g = scenario::build(&mut db, &setup).unwrap();
        let card = g.player(A).hand[0];
        assert!(
            !g.legal_actions_of_card(A, card)
                .iter()
                .any(|a| matches!(a, Action::Cast { .. })),
            "{spell}"
        );
    }
}
