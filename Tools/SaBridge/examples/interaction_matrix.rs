//! Submit only actions constructed by the normal priority and cast menus.
//! The independent matrix still controls legality counterexamples and all outcome assertions.
#![allow(dead_code)]
#[path = "../src/arrange.rs"]
mod arrange;
#[path = "../src/cycling.rs"]
mod cycling;
#[path = "../src/payment.rs"]
mod payment;
#[path = "../src/practice.rs"]
mod practice;
mod validation_matrix;
#[path = "../src/wire.rs"]
mod wire;

use mtg_engine::{Action, Game, PlayerId, Target};
use practice::{Answer, Menu, Selection};

fn target_key(t: Target) -> String {
    match t {
        Target::Player(p) => format!("player:{}", p.0 + 1),
        Target::Object(id) => format!("card:{}", id.0 + 1),
    }
}

fn answer(menu: &Menu, key: &str) -> Answer {
    let mut iter = menu.choices.iter().filter(|c| c.key == key);
    let first = iter.next().unwrap_or_else(|| {
        panic!(
            "missing {key} in {} {:?}",
            menu.kind,
            menu.choices
                .iter()
                .map(|c| c.key.as_str())
                .collect::<Vec<_>>()
        )
    });
    assert!(iter.next().is_none(), "duplicate {key}");
    first.answer.clone()
}

fn menu_cast(g: &Game, who: PlayerId, wanted: Action) -> Action {
    if let Action::PickTargets { targets } = &wanted {
        let menu = practice::menu(g, &Selection::default(), false).expect("trigger target menu");
        assert_eq!(menu.kind, "InputSelectTargets");
        assert_eq!(targets.len(), 1);
        let Answer::Submit(a) = answer(&menu, &target_key(targets[0])) else {
            panic!("trigger choice")
        };
        assert!(matches!(&a, Action::PickTargets { targets:picked } if picked==targets));
        return a;
    }
    let source = match wanted {
        Action::Cast { card, .. } | Action::PlayLand { card, .. } => card,
        _ => panic!("unexpected event"),
    };
    if !practice::printing(&g.obj(source).card.name)
        .chain
        .is_some_and(|c| c.event == "matrix_cast")
    {
        let menu = practice::menu(g, &Selection::default(), false).expect("event menu");
        let Answer::Submit(a) = answer(&menu, &target_key(Target::Object(source))) else {
            panic!("event action")
        };
        assert!(matches!((&a,&wanted),
            (Action::Cast{card:l,..},Action::Cast{card:r,..}) |
            (Action::PlayLand{card:l,..},Action::PlayLand{card:r,..}) if l==r));
        return a;
    }
    let Action::Cast { card, choices } = &wanted else {
        panic!("expected cast")
    };
    let start = || {
        let first = practice::menu(g, &Selection::default(), false).expect("priority");
        assert_eq!(first.kind, "InputPassPriority");
        let Answer::CastPath(path) = answer(&first, &format!("card:{}", card.0 + 1)) else {
            panic!("wrong hand route")
        };
        assert!(path.modes.is_none() && path.groups.is_empty() && path.current.is_empty());
        path
    };
    let mut path = start();
    for _ in 0..40 {
        let menu = practice::menu(g, &path.clone().selection(), false).expect("cast menu");
        assert!(
            !menu.message.is_empty() && menu.message.chars().any(|c| ('一'..='龥').contains(&c))
        );
        assert!(matches!(answer(&menu, "cancel"), Answer::HandMenu(None)));
        let mut ids = std::collections::BTreeSet::new();
        for opt in &menu.choices {
            assert!(
                ids.insert(&opt.key) && !opt.label.is_empty(),
                "duplicate or blank option"
            );
        }
        if path.groups.is_empty() && path.current.is_empty() {
            // Cancellation from a new prompt must leave a playable hand and spend no resources.
            let _ = start();
        }
        let key = if path.modes.is_none() && !choices.modes.is_empty() {
            assert_eq!(menu.kind, "dialog");
            let text = practice::printing(&g.obj(*card).card.name).self_trigger;
            let labels: Vec<_> = text
                .lines()
                .filter_map(|s| s.trim().strip_prefix('•').map(str::trim))
                .collect();
            let expected = choices
                .modes
                .iter()
                .map(|&i| labels[i])
                .collect::<Vec<_>>()
                .join("\n");
            let mut matching = menu.choices.iter().filter(|c| c.label == expected);
            let k = matching.next().expect("missing localized mode").key.clone();
            assert!(matching.next().is_none(), "ambiguous localized modes");
            k
        } else if menu.message == "选择额外费用" {
            format!("choice:{}", choices.additional)
        } else if menu.message == "选择 X 的数值" {
            format!("choice:{}", choices.x)
        } else if let Some(group) = choices.targets.get(path.groups.len()) {
            assert_eq!(menu.kind, "InputSelectTargets");
            for &t in &path.current {
                assert!(
                    !ids.contains(&target_key(t)),
                    "repeated choice within one slot"
                );
            }
            group
                .get(path.current.len())
                .copied()
                .map(target_key)
                .unwrap_or_else(|| "ok".into())
        } else {
            "ok".into()
        };
        let mut response = answer(&menu, &key);
        if let Answer::Pay(a) = response {
            let mut sel = Selection {
                payment: Some(a),
                ..Default::default()
            };
            let pay = practice::menu(g, &sel, false).expect("payment");
            assert_eq!(pay.kind, "InputSelectCardsFromList");
            assert!(matches!(answer(&pay, "cancel"), Answer::HandMenu(None)));
            assert!(!pay.choices.iter().any(|c| c.key == "ok"));
            let id = choices.cost_picks[0][0];
            assert!(
                matches!(answer(&pay,&target_key(Target::Object(id))),Answer::Toggle(i) if i==id)
            );
            sel.cards.push(id);
            let paid = practice::menu(g, &sel, false).expect("payment selection");
            response = answer(&paid, "ok");
        }
        match response {
            Answer::CastPath(next) => path = next,
            Answer::Submit(actual) => {
                let Action::Cast {
                    card: id,
                    choices: got,
                } = &actual
                else {
                    panic!("not a cast")
                };
                assert_eq!(id, card);
                assert_eq!(got.modes, choices.modes);
                assert_eq!(got.x, choices.x);
                assert_eq!(got.additional, choices.additional);
                assert_eq!(got.cost_picks, choices.cost_picks);
                assert_eq!(got.targets.len(), choices.targets.len());
                for (left, right) in got.targets.iter().zip(&choices.targets) {
                    assert_eq!(left.len(), right.len());
                    assert!(left.iter().all(|t| right.contains(t)), "different target");
                }
                g.check_action(who, &actual)
                    .expect("menu offered illegal action");
                return actual;
            }
            _ => panic!("unexpected answer"),
        }
    }
    panic!("dialog loop")
}

fn main() {
    validation_matrix::execute(Some(menu_cast));
}
