//! Check the minimum payable amount, not just that the full-price cast works.
//! Each candidate gets a fully funded control and a one-mana-short counterpart.
use super::*;
#[path = "leap_fields.rs"]
mod fields;
use mtg_engine::mana::{Mana, ManaVia};

fn spend(g: &mut Game, color: usize, n: usize) {
    g.players[0]
        .pool
        .add_n(Mana::new(color, None, ManaVia::Effect), n as u32);
}
fn cost(g: &Game, color: usize, n: usize, context: &str) {
    let card = g.player(A).hand[0];
    for paid in [n - 1, n] {
        let mut test = g.clone();
        spend(&mut test, color, paid);
        let a = Action::cast(card, vec![]);
        let legal = test.check_action(A, &a).is_ok();
        assert_eq!(
            legal,
            paid == n,
            "{} {} paid {} expected {}",
            context,
            test.obj(card).card.name,
            paid,
            n
        );
        if legal {
            submit(&mut test, a);
            assert!(
                test.players[0].pool.units().is_empty(),
                "{} over-discounted",
                context
            );
            settle(&mut test);
        }
    }
}
fn build(db: &mut mtg_engine::CardDb, spell: &str, own: &[&str], other: &[&str]) -> Game {
    let s=serde_json::from_value(json!({"name":spell,"players":[{"hand":[spell],"battlefield":own,"library":["Island","Island"]},{"battlefield":other,"library":["Forest"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    mtg_engine::scenario::build(db, &s).unwrap()
}
pub(super) fn verify(r: &Value) {
    let n = name(r);
    let i = idx(r);
    if matches!(i, 0 | 3 | 21 | 22 | 33 | 34 | 48 | 60 | 63 | 66 | 69 | 73) {
        return fields::check(r);
    }
    if !matches!(
        i,
        11 | 12 | 19 | 29 | 37 | 39 | 42 | 46 | 54 | 57 | 59 | 65 | 76 | 78 | 82
    ) {
        return;
    }
    let mut db = practice::catalog_db(&[
        "Name:Budget Probe Red\nManaCost:2 R\nTypes:Creature Dragon\nPT:2/2",
        "Name:Budget Probe Black\nManaCost:2 B\nTypes:Creature Horror\nPT:2/2",
        "Name:Budget Probe Green\nManaCost:2 G\nTypes:Creature Bear\nPT:2/2",
        "Name:Budget Probe Relic\nManaCost:3\nTypes:Artifact",
        "Name:Budget Probe Slow\nManaCost:4 U\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1",
        "Name:Budget Probe Fast\nManaCost:4 U\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
        "Name:Budget Probe Cheap\nManaCost:3 U\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
    ]);
    match i {
        11 | 12 => {
            let required = if i == 11 { 2 } else { 1 };
            for k in [required - 1, required] {
                let mut g = build(&mut db, n, &vec![BEAR; k], &[FOE, ROCK]);
                spend(&mut g, if i == 11 { 4 } else { 1 }, required + 1);
                let a = g
                    .legal_actions_of_card(A, g.player(A).hand[0])
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }));
                assert_eq!(a.is_some(), k == required, "{n} available cost objects {k}");
                if let Some(a) = a {
                    submit(&mut g, a);
                    settle(&mut g);
                    assert_eq!(count(&g, &g.battlefield, n), 1);
                    if i == 11 {
                        assert_eq!(
                            g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
                            2
                        )
                    } else {
                        assert_eq!(count(&g, &g.player(A).hand, BEAR), 1)
                    }
                }
            }
        }
        29 | 46 => {
            for k in 0..=2 {
                let mut g = build(&mut db, n, &[BEAR, BEAR], &[FOE]);
                for &id in &g.battlefield {
                    if g.obj(id).controller == B || g.battlefield[..k].contains(&id) {
                        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                            .counters
                            .insert(CounterKind::P1P1, 2);
                    }
                }
                cost(
                    &g,
                    4,
                    if i == 29 {
                        5 - usize::from(k > 0)
                    } else {
                        8 - k
                    },
                    n,
                );
            }
        }
        39 => {
            for k in 0..=2 {
                let mut g = build(&mut db, n, &[BEAR, BEAR], &[]);
                until(&mut g, |h| {
                    matches!(h.pending(), Decision::DeclareAttackers { .. })
                });
                let attackers = g.battlefield[..k]
                    .iter()
                    .map(|&id| (id, Target::Player(B)))
                    .collect();
                submit(&mut g, Action::DeclareAttackers { attackers });
                until(&mut g, |h| {
                    h.step == Step::Main2
                        && matches!(h.pending(),Decision::Priority{player}if player==A)
                });
                cost(&g, 3, 4 - k, n);
            }
        }
        54 => {
            for k in 0..=3 {
                let g = build(&mut db, n, &vec![FOE; k], &[FOE]);
                cost(&g, 4, (12usize.saturating_sub(4 * k)).max(2), n)
            }
        }
        _ => {
            // The control also puts a copy on the opponent's board. A discount
            // restricted to the controller must not stack across the table.
            for (probe, color, base, eligible) in [
                ("Red", 3, 3, matches!(i, 57 | 78)),
                ("Black", 2, 3, matches!(i, 42 | 76)),
                ("Green", 4, 3, matches!(i, 42 | 82)),
                ("Relic", 0, 3, matches!(i, 19 | 59 | 65)),
                ("Slow", 1, 5, matches!(i, 19 | 37)),
                ("Fast", 1, 5, matches!(i, 19 | 37)),
                ("Cheap", 1, 4, i == 19),
            ] {
                let spell = format!("Budget Probe {probe}");
                let g = build(&mut db, &spell, &[n], &[n]);
                cost(&g, color, base - usize::from(eligible), n);
            }
        }
    }
}
