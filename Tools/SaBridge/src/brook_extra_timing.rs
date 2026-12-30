//! Alternate casting windows, exercised independently of the normal hand replay.
use super::*;
use mtg_engine::decision::Purpose;

fn game(hand: Vec<&str>, field: Vec<&str>, library: Vec<&str>) -> Game {
    let fixture = json!({"name":"alternative timing","players":[{"battlefield":field,"hand":hand,"library":library},
        {"library":["Island","Island","Island"]}],"start":{"turn":5,"active":0,"phase":"main1"}});
    mtg_engine::scenario::build(
        &mut practice::catalog_db(&[]),
        &serde_json::from_value(fixture).unwrap(),
    )
    .unwrap()
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..110 {
        if done(g) {
            return;
        }
        let (who, a) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("unexpected decision {:?}", g.pending())
}
fn resolved(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn menu(g: &Game, s: &Selection) -> practice::Menu {
    practice::menu(g, s, false).unwrap()
}
fn choose(m: &practice::Menu, key: &str) -> Answer {
    m.choices
        .iter()
        .find(|c| c.key == key)
        .unwrap_or_else(|| {
            panic!(
                "missing {key}: {} {:?}",
                m.message,
                m.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
            )
        })
        .answer
        .clone()
}
fn submit(g: &mut Game, answer: Answer) {
    let Answer::Submit(a) = answer else {
        panic!("expected final action")
    };
    g.submit(A, a).unwrap();
}
fn madness(n: &str) {
    let mut hand = vec!["Forest"; 7];
    hand.push(n);
    let mut g = game(
        hand,
        vec!["Island", "Plains"],
        vec!["Mountain", "Swamp", "Forest"],
    );
    until(&mut g, |h| {
        matches!(
            h.pending(),
            Decision::PickCards {
                purpose: Purpose::CleanupDiscard,
                ..
            }
        )
    });
    let source = g.player(A).hand[7];
    g.submit(
        A,
        Action::PickCards {
            cards: vec![source],
        },
    )
    .unwrap();
    let ex = g.player(A).exile[0];
    assert_eq!(g.obj(ex).moved_from, Some(source));
    assert_eq!(g.stack.last().unwrap().source, ex);
    until(&mut g, |h| h.cast_window().is_some());
    assert_eq!(g.cast_window().unwrap().card, ex);
    let m = menu(&g, &Selection::default());
    assert!(m.message.contains("疯魔") && m.message.contains("{1}{U}"));
    let mut no = g.clone();
    submit(&mut no, choose(&m, "no"));
    assert_eq!(no.obj(no.player(A).graveyard[0]).moved_from, Some(ex));
    assert!(matches!(practice::bot(&g,A),Action::Cast{card,..} if card==ex));
    submit(&mut g, choose(&m, "yes"));
    assert_eq!(g.obj(g.stack[0].source).moved_from, Some(ex));
    assert!(g.battlefield.iter().all(|&x| g.obj(x).tapped));
    until(&mut g, |h| {
        matches!(
            h.pending(),
            Decision::PickCards {
                purpose: Purpose::Dig,
                ..
            }
        )
    });
    let Decision::PickCards { options, .. } = g.pending() else {
        unreachable!()
    };
    assert_eq!(options.len(), 2);
    let kept = options[1];
    let other = options[0];
    let _ = menu(&g, &Selection::default());
    g.submit(A, Action::PickCards { cards: vec![kept] })
        .unwrap();
    assert!(g
        .player(A)
        .hand
        .iter()
        .any(|&x| g.obj(x).moved_from == Some(kept)));
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&x| g.obj(x).moved_from == Some(other)));
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&x| g.obj(x).card.name == n));
    assert_eq!(g.player(A).library.len(), 1);
}
fn foretell(n: &str) {
    let mut g = game(
        vec![n],
        vec!["Plains", "Island", "Island", "Island"],
        vec!["Mountain", "Swamp", "Forest"],
    );
    let hand = g.player(A).hand[0];
    let m = menu(&g, &Selection::default());
    assert!(
        matches!(choose(&m,&format!("card:{}",hand.0+1)),Answer::HandMenu(Some(id)) if id==hand)
    );
    let m = menu(
        &g,
        &Selection {
            hand_menu: Some(hand),
            ..Default::default()
        },
    );
    let action = m
        .choices
        .iter()
        .find(|c| c.label.contains("预示"))
        .unwrap()
        .answer
        .clone();
    submit(&mut g, action);
    let ex = g.player(A).exile[0];
    assert_eq!(g.obj(ex).moved_from, Some(hand));
    assert_eq!(
        g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
        2
    );
    assert!(g.exile_card_view(ex, B).name.is_empty());
    assert_eq!(g.exile_card_view(ex, A).real_name.as_deref(), Some(n));
    assert!(!g
        .legal_actions_of_card(A, ex)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    until(&mut g, |h| {
        h.turn == 6
            && h.step == Step::Main1
            && matches!(h.pending(), Decision::Priority { player: A })
    });
    let m = menu(&g, &Selection::default());
    let action = choose(&m, &format!("card:{}", ex.0 + 1));
    assert!(
        matches!(&action,Answer::Submit(Action::Cast{card,choices}) if *card==ex&&choices.alt.is_some())
    );
    submit(&mut g, action);
    assert_eq!(g.obj(g.stack[0].source).moved_from, Some(ex));
    assert_eq!(
        g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
        4
    );
    until(&mut g, resolved);
    assert_eq!(g.player(A).hand.len(), 1);
    assert_eq!(g.player(A).library.len(), 2);
    assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, n);
}
fn miracle(n: &str) {
    let mut g = game(vec![], vec!["Mountain"], vec![n, "Plains", "Swamp"]);
    until(&mut g, |h| {
        matches!(
            h.pending(),
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            }
        )
    });
    let m = menu(&g, &Selection::default());
    assert!(m.message.contains("奇迹"), "{}", m.message);
    let reveal = choose(&m, "choice:0");
    assert!(matches!(reveal, Answer::Submit(Action::PickOptions{ref picks}) if picks==&[0]));
    submit(&mut g, reveal);
    until(&mut g, |h| h.cast_window().is_some());
    let id = g.cast_window().unwrap().card;
    assert_eq!(g.obj(id).card.name, n);
    let m = menu(&g, &Selection::default());
    assert!(m.message.contains("奇迹") && m.message.contains("{R}"));
    let mut no = g.clone();
    submit(&mut no, choose(&m, "no"));
    assert!(no.player(A).hand.contains(&id) && !no.obj(no.battlefield[0]).tapped);
    let ai = practice::bot(&g, A);
    assert!(
        matches!(&ai,Action::Cast{card,choices} if *card==id&&choices.alt.is_some()&&choices.targets==vec![vec![Target::Player(B)]]),
        "{ai:?}"
    );
    let Answer::Aim(source, alt) = choose(&m, "yes") else {
        panic!("expected miracle target")
    };
    assert_eq!((source, alt), (id, true));
    let targets = menu(
        &g,
        &Selection {
            aiming: Some((source, alt)),
            ..Default::default()
        },
    );
    submit(&mut g, choose(&targets, "player:2"));
    assert!(g.obj(g.battlefield[0]).tapped);
    assert_eq!(g.stack[0].targets, vec![vec![Target::Player(B)]]);
    until(&mut g, resolved);
    assert_eq!(g.player(B).life, 15);
    assert_eq!(g.player(A).life, 20);
    assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, n);
}
pub(super) fn check(r: &Value) {
    let n = r["name"].as_str().unwrap();
    match r["seq"].as_u64().unwrap() {
        6732 => madness(n),
        6760 => foretell(n),
        6769 => miracle(n),
        _ => (),
    }
}
