use super::*;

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
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
pub(super) fn check(mut g: Game, r: &Value) {
    // The alternate discard abilities are independent of both sorceries.
    if matches!(idx(r), 8143 | 8161) {
        let mut alt = g.clone();
        let src = alt.player(A).hand[0];
        let ability = alt
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("hand ability");
        submit(&mut alt, ability);
        assert_eq!(count(&alt, &alt.player(A).graveyard, name(r)), 1);
        assert!(alt.player(A).hand.is_empty());
        advance(&mut alt, quiet);
        if idx(r) == 8143 {
            assert_eq!(
                alt.battlefield
                    .iter()
                    .filter(|&&id| alt.obj(id).controller == A
                        && alt.obj(id).token
                        && alt.characteristics(id).types.has_subtype("Treasure"))
                    .count(),
                1
            );
        } else {
            assert_eq!(alt.player(A).life, 43);
            assert_eq!(count(&alt, &alt.player(A).hand, "Plains"), 1);
            assert_eq!(alt.player(A).library.len() + 1, g.player(A).library.len());
        }
    }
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
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    if matches!(i, 8119 | 8154) {
        let spell = g.player(A).hand[1];
        submit(g, Action::cast(spell, vec![]));
        advance(g, quiet);
    }
    if i == 8170 {
        let x = find(g, "Rumbling Baloth");
        submit(
            g,
            Action::cast(g.player(A).hand[1], vec![Target::Object(x)]),
        );
        advance(g, quiet);
        assert_eq!(g.obj(x).damage, 2)
    }
    if matches!(i, 8179 | 8198 | 8207 | 8231) {
        advance(g, |s| {
            s.active == B && matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        let m = find(g, "Memnite");
        submit(
            g,
            Action::DeclareAttackers {
                attackers: vec![(m, Target::Player(A))],
            },
        );
        if i == 8231 {
            advance(g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            submit(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(find(g, BEAR), m)],
                },
            );
        }
        advance(g, |s| s.pending().player() == Some(A) && quiet(s));
    }
    if r["counter"] == true {
        advance(g, |s| {
            s.active == B && s.step == Step::Main1 && s.pending().player() == Some(B) && quiet(s)
        });
        if i == 8210 {
            submit(g, Action::cast(g.player(B).hand[1], vec![]));
            advance(g, quiet);
        }
        let n = r["foe"].as_str().unwrap();
        let x = if i == 8176 {
            g.player(B).graveyard[0]
        } else if n == "Hedron Archive" {
            find(g, n)
        } else {
            g.player(B).hand[0]
        };
        let act = match i {
            8126 | 8163 | 8171 | 8173 | 8202 | 8227 => {
                Action::cast(x, vec![Target::Object(find(g, "Rumbling Baloth"))])
            }
            8191 => Action::cast(x, vec![Target::Player(A)]),
            8176 => g
                .legal_actions_of_card(B, x)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap(),
            8205 | 8219 | 8223 => g
                .legal_actions_of_card(B, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: _, .. }))
                .unwrap(),
            _ => Action::cast(x, vec![]),
        };
        submit(g, act);
        advance(g, |s| {
            s.pending().player() == Some(A) && matches!(s.pending(), Decision::Priority { .. })
        });
        assert_eq!(g.stack.len(), 1, "expected live target");
    }
}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if let Some(j) = m.choices.iter().position(|c| c.key.starts_with("stack:")) {
        return Some(j);
    }
    if let Some(j) = m
        .choices
        .iter()
        .position(|c| c.label == "2" || c.label == "X = 2")
    {
        return Some(j);
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if choices.alt.is_none()&&!choices.kicked));
    }
    if matches!(idx(r), 8156 | 8148) {
        let id = find(g, BEAR);
        return m
            .choices
            .iter()
            .position(|c| c.key == format!("card:{}", id.0 + 1));
    }
    None
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let i = idx(r);
    let a = g.player(A);
    let b = g.player(B);
    let foe = r["foe"].as_str().unwrap();
    let tokens: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&c| g.obj(c).token)
        .collect();
    let num = |n| assert_eq!(tokens.len(), n, "{}", name(r));
    let grave = |n| count(g, &b.graveyard, n);
    if r["counter"] == true {
        match i {
            8158 => {
                assert_eq!(count(g, &g.battlefield, foe), 1);
                assert_eq!(count(g, &b.exile, "Plains"), 1);
                assert_eq!(a.hand.len(), 1)
            }
            8111 | 8176 => assert_eq!(count(g, &b.exile, foe), 1),
            8162 | 8175 | 8180 | 8215 => assert_eq!(count(g, &b.library, foe), 1),
            8203 => assert_eq!(count(g, &b.hand, foe), 1),
            8205 | 8219 | 8223 => {
                assert_eq!(grave(foe), 1);
                assert_eq!(b.hand.len(), 1)
            }
            _ => assert_eq!(grave(foe), 1, "missing countered spell"),
        }
        match i {
            8109 | 8217 => num(2),
            8125 => num(3),
            8150 | 8187 | 8222 => num(1),
            8129 => assert_eq!(b.life, 38),
            8196 => assert_eq!(b.life, 39),
            8126 | 8163 | 8173 | 8176 | 8219 => assert_eq!(a.hand.len(), 1),
            8189 => assert_eq!(a.life, 44),
            8193 => assert!(a.life > 40),
            8183 => assert!(b.life < 40),
            _ => {}
        }
        return;
    }
    match i {
        8110 => assert_eq!(count(g, &b.exile, foe), 1),
        8113 | 8115 | 8117 | 8118 | 8119 | 8121 | 8128 | 8167 | 8169 | 8170 | 8172 | 8179
        | 8197 | 8198 | 8207 | 8211 | 8221 | 8226 | 8228 | 8231 => {
            assert_eq!(grave(foe), 1);
            if i == 8228 {
                num(1)
            }
            if i == 8221 {
                assert_eq!((a.life, b.life), (37, 37))
            }
        }
        8114 | 8140 | 8143 | 8144 | 8152 | 8160 | 8200 | 8204 | 8208 | 8212 | 8234 => num(2),
        8166 | 8168 => num(3),
        8133 | 8225 => num(4),
        8145 | 8146 | 8157 => num(2),
        8161 => num(g
            .battlefield
            .iter()
            .filter(|&&c| !g.obj(c).token)
            .map(|&c| &g.obj(c).card.name)
            .collect::<std::collections::BTreeSet<_>>()
            .len()),
        8112 | 8120 | 8122 | 8131 | 8142 | 8147 | 8153 | 8154 | 8156 | 8164 | 8174 | 8185
        | 8188 | 8195 | 8201 | 8218 | 8230 => num(1),
        _ => panic!("missing check"),
    }
    if i == 8153 {
        assert_eq!(stats(g, tokens[0]), (2, 2))
    }
    if i == 8156 {
        assert_eq!(stats(g, find(g, BEAR)), (4, 4))
    }
    if i == 8230 {
        assert_eq!(a.life, 44)
    }
}
