#[path = "dawn_tezzeret.rs"]
mod tezzeret;
use super::*;
use mtg_engine::{card::Keyword, DevOp, Zone};
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a).unwrap();
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::ChooseColor,
                ..
            } => Action::PickOptions { picks: vec![3] },
            Decision::PickNumber { max, .. } => Action::PickNumber { n: max },
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(true),
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.cast_window().is_none()
        && g.stack.is_empty()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn move_to(g: &mut Game, card: ObjectId, zone: Zone) {
    g.dev(DevOp::Move {
        card,
        zone,
        bottom: false,
    })
    .unwrap();
    g.refresh()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn field(g: &Game, n: &str, p: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).controller == p && g.obj(c).card.name == n)
        .expect(n)
}
fn act(g: &mut Game, id: ObjectId, j: usize, target: Option<Target>) {
    let aa = g.legal_actions_of_card(A, id);
    let a=aa.iter().find(|a|matches!(a,Action::Activate{index,choices,..}if *index==j && target.map_or(true, |t|choices.targets.iter().flatten().any(|&v|v==t)))).unwrap_or_else(||panic!("{aa:?}")).clone();
    submit(g, a);
    advance(g, quiet);
}
fn can(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. }))
}
fn add(g: &mut Game, db: &mut mtg_engine::CardDb, n: &str) -> ObjectId {
    g.create_card(A, db.get(n).unwrap(), Zone::Hand)
}
fn cast(g: &mut Game, id: ObjectId) {
    submit(g, Action::cast(id, vec![]));
    advance(g, quiet)
}
fn enemy_turn(g: &mut Game) {
    advance(g, |s| {
        s.active == B && s.step == Step::Main1 && s.pending().player() == Some(A) && quiet(s)
    })
}
fn own_turn(g: &mut Game) {
    enemy_turn(g);
    advance(g, |s| {
        s.active == A && s.step == Step::Main1 && s.pending().player() == Some(A) && quiet(s)
    })
}
pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let i = r["seq"].as_u64().unwrap();
    let n = r["name"].as_str().unwrap();
    for land in ["Forest", "Island", "Mountain", "Plains", "Swamp"] {
        for _ in 0..2 {
            g.create_card(A, db.get(land).unwrap(), Zone::Battlefield);
        }
    }
    g.refresh();
    if i == 14209 {
        return tezzeret::check(g, r, db);
    }
    let hand = g.player(A).hand[0];
    let bear = field(&g, "Runeclaw Bear", A);
    let foe = field(&g, "Rumbling Baloth", B);
    let a = match i {
        14153 | 14166 | 14174 | 14215 => Action::PlayLand {
            card: hand,
            back: false,
        },
        14172 | 14229 => Action::cast(hand, vec![Target::Object(bear)]),
        14271 => g
            .legal_actions_of_card(A, hand)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.x==2))
            .unwrap(),
        _ => Action::cast(hand, vec![]),
    };
    submit(&mut g, a);
    advance(&mut g, quiet);
    let id = field(&g, n, A);
    match i {
        14153 | 14166 | 14215 => {
            let x = add(&mut g, db, "Walking Corpse");
            enemy_turn(&mut g);
            assert!(!can(&g, x));
            act(&mut g, id, 0, None);
            advance(&mut g, |s| quiet(s) && s.pending().player() == Some(A));
            assert!(can(&g, x));
            cast(&mut g, x);
            field(&g, "Walking Corpse", A);
        }
        14156 => {
            let mut modes = std::collections::BTreeSet::new();
            for a in g.legal_actions_of_card(A, id) {
                if let Action::Activate { ref choices, .. } = a {
                    if choices
                        .targets
                        .iter()
                        .flatten()
                        .any(|t| *t != Target::Player(A))
                    {
                        continue;
                    }
                    let mut h = g.clone();
                    submit(&mut h, a);
                    advance(&mut h, quiet);
                    modes.insert(h.player(A).life);
                    let shock = add(&mut h, db, "Shock");
                    submit(&mut h, Action::cast(shock, vec![Target::Player(A)]));
                    advance(&mut h, quiet);
                    assert_eq!(h.player(A).life, 40);
                    assert!(!h.battlefield.contains(&id));
                }
            }
            assert_eq!(modes.into_iter().collect::<Vec<_>>(), vec![40, 42]);
        }
        14157 | 14191 => {
            if i == 14157 {
                act(&mut g, id, 0, None);
                assert_eq!(g.obj(id).counters.values().sum::<i32>(), 1);
            } else {
                add(&mut g, db, "Memnite");
                add(&mut g, db, "Memnite");
            }
            own_turn(&mut g);
            if i == 14157 {
                act(&mut g, id, 0, None);
                own_turn(&mut g);
            }

            let mut auto = g.clone();
            for old in auto.battlefield.clone() {
                if old != id {
                    std::sync::Arc::make_mut(&mut auto.objects[old.0 as usize]).tapped = true;
                }
            }
            let test = if i == 14157 {
                add(&mut auto, db, "Opt")
            } else {
                for _ in 0..2 {
                    auto.create_card(A, db.get("Forest").unwrap(), Zone::Battlefield);
                }
                add(&mut auto, db, "Rumbling Baloth")
            };
            auto.refresh();
            assert!(
                !can(&auto, test),
                "auto payment must not decide variable cost"
            );
            let ma = g
                .legal_mana_actions(A, &|o| o == id)
                .into_iter()
                .next()
                .unwrap();
            for n in 0..=2 {
                let mut h = g.clone();
                submit(&mut h, ma.clone());

                let answer = match h.pending() {
                    Decision::PickNumber {
                        player: A,
                        purpose: Purpose::PayCost,
                        min: 0,
                        max: 2,
                        ..
                    } if i == 14157 => Action::PickNumber { n: n as i32 },
                    Decision::PickCards {
                        player: A,
                        purpose: Purpose::Reveal,
                        min: 0,
                        max: 2,
                        options,
                        ..
                    } if i == 14191 => {
                        assert!(options.iter().all(|&o| h.obj(o).card.name == "Memnite"));
                        Action::PickCards {
                            cards: options[..n].to_vec(),
                        }
                    }
                    q => panic!("bad prompt {:?}", q),
                };
                let mut illegal = h.clone();
                let invalid = match illegal.pending() {
                    Decision::PickNumber { .. } => Action::PickNumber { n: 3 },
                    Decision::PickCards { options, .. } => Action::PickCards {
                        cards: vec![options[0], options[0]],
                    },
                    _ => unreachable!(),
                };
                assert!(illegal.submit(A, invalid).is_err());
                assert_eq!(illegal.player(A).pool.total(), 0);
                assert!(!illegal.obj(id).tapped);
                submit(&mut h, answer);
                assert!(quiet(&h));

                assert!(h.obj(id).tapped);
                let mut expected = [0; 6];
                if i == 14157 {
                    expected[1] = n as u32 + 1;
                    assert_eq!(h.obj(id).counters.values().sum::<i32>(), 2 - n as i32)
                } else {
                    expected[5] = n as u32 * 2;
                }
                assert_eq!(h.player(A).pool.counts(), expected);
            }
        }
        14168 => {
            own_turn(&mut g);
            let mut h = g.clone();
            act(&mut h, id, 1, Some(Target::Object(bear)));
            assert!(h.chars(bear).colors.is_empty());
            let c = add(&mut g, db, "Walking Corpse");
            submit(&mut g, Action::cast(c, vec![]));
            let spell = g.stack.last().unwrap().card.unwrap();
            act(&mut g, id, 0, Some(Target::Object(spell)));
            let y = field(&g, "Walking Corpse", A);
            assert!(g.chars(y).colors.is_empty());
        }
        14172 => {
            let has = |s: &Game, x| format!("{:?}", s.card_view(x).keywords).contains("Protection");
            assert!(has(&g, bear));
            act(&mut g, id, 0, Some(Target::Object(foe)));
            assert!(!has(&g, bear) && has(&g, foe));
            enemy_turn(&mut g);
            assert!(!has(&g, foe));
        }
        14174 => {
            let c = g.create_card(A, db.get(n).unwrap(), Zone::Battlefield);
            g.refresh();
            let mut seen = std::collections::HashSet::new();
            for a in g.legal_mana_actions(A, &|o| o == c) {
                let mut h = g.clone();
                submit(&mut h, a);
                advance(&mut h, quiet);
                if h.player(A).life == 39 {
                    assert!(h.obj(c).tapped);
                    seen.insert(format!("{:?}", h.player(A).pool.units()[0].color));
                }
            }
            assert_eq!(seen.len(), 5);
        }
        14187 => {
            own_turn(&mut g);
            let c = add(&mut g, db, "Walking Corpse");
            submit(&mut g, Action::cast(c, vec![]));
            assert_eq!(g.stack.len(), 2);
            advance(&mut g, quiet);
            let c = add(&mut g, db, "Walking Corpse");
            submit(&mut g, Action::cast(c, vec![]));
            assert_eq!(g.stack.len(), 1);
        }
        14188 | 14199 | 14207 => {
            for zone in [Zone::Graveyard, Zone::Exile] {
                let mut h = g.clone();
                move_to(&mut h, id, zone);
                let c = if zone == Zone::Graveyard {
                    *h.player(A).graveyard.last().unwrap()
                } else {
                    *h.player(A).exile.last().unwrap()
                };
                if i == 14199 {
                    assert!(!can(&h, c));
                    let x = add(&mut h, db, "Revitalize");
                    cast(&mut h, x);
                }
                if i != 14207 && zone == Zone::Exile {
                    assert!(!can(&h, c));
                    continue;
                }
                let a = h
                    .legal_actions_of_card(A, c)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                submit(&mut h, a);
                advance(&mut h, quiet);
                let y = field(&h, n, A);
                assert_eq!(h.obj(y).tapped, i == 14199)
            }
        }
        14195 => {
            act(&mut g, id, 0, None);
            for (n, p) in [("Memnite", 2), ("Walking Corpse", 3), ("Walking Corpse", 4)] {
                let c = add(&mut g, db, n);
                cast(&mut g, c);
                assert_eq!(stats(&g, id), (p, p))
            }
        }
        14201 => {
            act(&mut g, id, 0, None);
            let x = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
            assert_eq!(stats(&g, x), (0, 1));
            let c = add(&mut g, db, "Walking Corpse");
            cast(&mut g, c);
            assert_eq!(stats(&g, x), (1, 2))
        }
        14204 => {
            let c = add(&mut g, db, "Walking Corpse");
            submit(&mut g, Action::cast(c, vec![]));
            assert!(g.spell_uncounterable(g.stack.last().unwrap().card.unwrap()));
            advance(&mut g, quiet);
            let x = field(&g, "Walking Corpse", A);
            assert!(stats(&g, x) == (3, 3) || kw(&g, x, Keyword::Haste));
        }

        14223 => {
            let tokens: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&x| g.obj(x).token)
                .copied()
                .collect();
            assert_eq!(tokens.len(), 2);
            for &x in &tokens {
                assert!(kw(&g, x, Keyword::Hexproof));
                assert_eq!(stats(&g, x), (1, 1));
            }
            let x = tokens[0];
            act(&mut g, id, 0, Some(Target::Object(x)));
            assert!(!g.can_block(foe, x));
        }
        14229 => {
            act(&mut g, id, 0, None);
            assert!(!g.battlefield.contains(&bear));
            assert_eq!(g.obj(foe).damage, 2);
            assert!(!g.battlefield.contains(&id));
        }
        14271 => {
            assert_eq!(stats(&g, id), (2, 2));
            own_turn(&mut g);
            act(&mut g, id, 0, None);
            assert_eq!(stats(&g, id), (3, 3));
            move_to(&mut g, id, Zone::Graveyard);
            advance(&mut g, quiet);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).token
                        && kw(&g, x, Keyword::Flying)
                        && stats(&g, x) == (1, 1))
                    .count(),
                3
            );
        }
        _ => unreachable!(),
    }
}
