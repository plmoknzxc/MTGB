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
pub(super) fn pick(_: &Game, _: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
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
    if matches!(i, 6620 | 6815 | 6818 | 6685) {
        let target = if i == 6685 { "Ghost Quarter" } else { BEAR };
        let id = find(g, target);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    if matches!(i, 6630 | 6676 | 6857) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if i == 6829 {
        let id = find(g, "Rumbling Baloth");
        let c = g.player(A).hand[1];
        submit(g, Action::cast(c, vec![Target::Object(id)]));
        advance(g, quiet);
    }
    if matches!(i, 6687 | 6688) {
        use mtg_engine::card::seat::{StickerKind, StickerSpec};
        g.seat.sticker_sheets.insert(
            A,
            vec![vec![mtg_engine::seat::sticker::StickerEntry {
                used: false,
                spec: StickerSpec {
                    kind: StickerKind::Name,
                    word: Some("Happy".into()),
                    text: "Happy".into(),
                    tickets: 0,
                    pt: None,
                    keywords: vec![],
                    activated: vec![],
                    mana_abilities: vec![],
                    triggers: vec![],
                    statics: vec![],
                },
            }]],
        );
    }
    if i == 6650 {
        let c = g.player(A).hand[1];
        submit(g, Action::cast(c, vec![]));
        advance(g, quiet);
    }
    if i == 6817 {
        advance(g, |x| x.active == B && quiet(x));
        advance(g, |x| x.active == A && x.step == Step::Main1 && quiet(x));
    }
    g.refresh();
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
