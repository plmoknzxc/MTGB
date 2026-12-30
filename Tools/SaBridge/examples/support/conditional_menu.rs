//! Check that a cast, suspend, splice or loyalty activation can actually be
//! reached through the choices emitted by the bridge. The independent effect
//! case can then exercise a different target or X value on the same board.
use super::*;
use practice::Answer::*;

pub(super) fn play(
    g: &Game,
    host: ObjectId,
    source: ObjectId,
    cast: bool,
) -> (Action, Vec<String>) {
    let key = format!("card:{}", host.0 + 1);
    let start = Selection::default();
    let m = practice::menu(g, &start, false).unwrap();
    let choice = m
        .choices
        .into_iter()
        .find(|c| c.key == key)
        .expect("no card in menu");
    let mut path = vec![key];
    let mut budget = 256;
    let a = select(
        g,
        host,
        source,
        cast,
        &start,
        choice.answer,
        &mut path,
        &mut budget,
    )
    .expect("no route through cast menu");
    (a, path)
}

fn select(
    g: &Game,
    host: ObjectId,
    source: ObjectId,
    cast: bool,
    sel: &Selection,
    a: Answer,
    path: &mut Vec<String>,
    budget: &mut usize,
) -> Option<Action> {
    if path.len() > 24 || *budget == 0 {
        return None;
    }
    *budget -= 1;
    let next = match a {
        Submit(a) if sel.splice.is_none() && !practice::splice_pool(g, A, &a).is_empty() => {
            Selection {
                splice: Some(a),
                ..Default::default()
            }
        }
        Submit(a)
            if sel.extra_mana.is_empty() && practice::counter_payments(g, A, &a).len() > 1 =>
        {
            Selection {
                extra_mana: practice::counter_payments(g, A, &a),
                ..Default::default()
            }
        }
        Submit(a) => {
            let matches = match &a {
                Action::Cast { card, choices } => {
                    cast && *card == host && (source == host || choices.splice.contains(&source))
                }
                Action::Activate { source: id, .. } => !cast && *id == source,
                _ => false,
            };
            return (matches && g.check_action(A, &a).is_ok()).then_some(a);
        }
        CastPath(p) => p.selection(),
        HandMenu(Some(h)) => Selection {
            hand_menu: Some(h),
            ..Default::default()
        },
        PermanentMenu(Some(h)) => Selection {
            permanent: Some(h),
            ..Default::default()
        },
        Pay(a) => Selection {
            payment: Some(a),
            ..Default::default()
        },
        ChooseAmount(a) => Selection {
            variable: Some(a),
            ..Default::default()
        },
        AimAmount(a) => Selection {
            aiming: Some((host, false)),
            variable: Some(a),
            ..Default::default()
        },
        Aim(h, alt) => Selection {
            aiming: Some((h, alt)),
            ..Default::default()
        },
        AimSecond(h, first) => Selection {
            aiming: Some((h, false)),
            first_target: Some(first),
            ..Default::default()
        },
        AimLoyalty(h, index) => Selection {
            aiming: Some((h, false)),
            loyalty_index: Some(index),
            ..Default::default()
        },
        Toggle(id) if !sel.cards.contains(&id) => {
            let mut cards = sel.cards.clone();
            cards.push(id);
            Selection {
                cards,
                splice: sel.splice.clone(),
                aiming: sel.aiming,
                variable: sel.variable.clone(),
                payment: sel.payment.clone(),
                ..Default::default()
            }
        }
        PickNewTarget(t) if !sel.new_targets.contains(&t) => {
            let mut targets = sel.new_targets.clone();
            targets.push(t);
            Selection {
                new_targets: targets,
                aiming: sel.aiming,
                variable: sel.variable.clone(),
                payment: sel.payment.clone(),
                ..Default::default()
            }
        }
        _ => return None,
    };
    let menu = practice::menu(g, &next, false).unwrap();
    for c in menu.choices {
        if c.key == "cancel" {
            continue;
        }
        path.push(c.key);
        if let Some(a) = select(g, host, source, cast, &next, c.answer, path, budget) {
            return Some(a);
        }
        path.pop();
    }
    None
}
