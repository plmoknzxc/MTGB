use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
fn idx(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, zone: &[ObjectId], n: &str) -> usize {
    zone.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, c: ObjectId, k: Keyword) -> bool {
    g.card_view(c).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let src = g.player(A).hand[0];
    if idx(r) == 7364 {
        let mut noted = g.clone();
        noted.set_deck_note(
            A,
            name(r),
            mtg_engine::deck_notes::DeckNote {
                numbers: vec![2, 7, 3],
                ..Default::default()
            },
        );
        submit(&mut noted, Action::cast(src, vec![]));
        advance(&mut noted, quiet);
        let body = find(&noted, name(r));
        assert_eq!(noted.obj(body).counters.get(&CounterKind::P1P1), Some(&7));
        assert_eq!(stats(&noted, body), (7, 7));
    }
    if matches!(idx(r), 7308 | 7344) {
        let mut instant = g.clone();
        advance(&mut instant, |s| {
            s.active == B && s.step == Step::Main1 && quiet(s) && s.pending().player() == Some(A)
        });
        let act = instant
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .expect("conditional flash");
        submit(&mut instant, act);
        advance(&mut instant, quiet);
        find(&instant, name(r));
    }
    let mut ai = practice::bot(&g, A);
    for _ in 0..4 {
        if matches!(ai, Action::Cast{card,..}|Action::PlayLand{card,..} if card==src) {
            break;
        }
        assert!(
            matches!(ai, Action::Cast { .. } | Action::PlayLand { .. }),
            "AI {} {ai:?}",
            name(r)
        );
        submit(&mut g, ai);
        advance(&mut g, quiet);
        ai = practice::bot(&g, A);
    }
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI did not finish")
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = idx(r);
    if matches!(i, 7100 | 7130 | 7158 | 7175) {
        return m.choices.iter().position(|c| c.key == "player:2");
    }
    if matches!(i, 7112 | 7131 | 7134 | 7164 | 7169) {
        let want = match i {
            7112 => [find(g, "Rumbling Baloth"), find(g, "Llanowar Elves")].to_vec(),
            7131 => g.player(A).graveyard.clone(),
            7169 => vec![find(g, "Rumbling Baloth")],
            _ => vec![find(g, BEAR)],
        };
        for id in want {
            if !s.new_targets.contains(&Target::Object(id)) {
                if let Some(j) = m
                    .choices
                    .iter()
                    .position(|c| c.key == format!("card:{}", id.0 + 1))
                {
                    return Some(j);
                }
            }
        }
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickCards { options, max, .. } => Action::PickCards {
                cards: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(true),
            Decision::PickOptions {
                min: 1,
                max: 1,
                options,
                ..
            } => Action::PickOptions {
                picks: vec![if options.len() == 2
                    && g.objects.iter().any(|o| o.card.name == "Shambling Ghast")
                {
                    1
                } else {
                    0
                }],
            },
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a)
    }
    panic!("{:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
fn declare(g: &mut Game, id: ObjectId) {
    advance(g, |s| {
        s.active == A
            && matches!(s.pending(), Decision::DeclareAttackers { .. })
            && s.attack_candidates().contains(&id)
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    );
}
fn attack(g: &mut Game, id: ObjectId) {
    declare(g, id);
    advance(g, quiet)
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    if matches!(i, 7129 | 7164) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if i == 7309 {
        let id = find(g, "Memnite");
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).token = true;
    }
    if i == 7332 {
        g.seat.commanders.push((A, find(g, BEAR)));
    }
    g.refresh();
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
