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

    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if quiet(&g) {
            assert_eq!(g.obj(find(&g, name(r))).controller, A);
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
    if let (10628, Decision::PickCards { options, .. }) = (idx(r), g.pending()) {
        assert_eq!(options, [find(g, BEAR)]);
        let label = if s.cards.is_empty() {
            format!("card:{}", find(g, BEAR).0 + 1)
        } else {
            "confirm-cards".to_string()
        };
        return m.choices.iter().position(|c| c.key == label);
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
            Decision::PickOptions { min: 1, max: 1, .. } => Action::PickOptions { picks: vec![0] },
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

pub(super) fn prepare(g: &mut Game, _: &Value) {
    g.refresh()
}

pub(super) fn activate(mut g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let id = g.player(A).hand[0];
    let i = idx(r);
    match i {
        10602 | 10676 => {
            let cost = |s: &Game| s.hand_display_cost(A, id).mana_value();
            if i == 10676 {
                assert_eq!(cost(&g), 4);
            }
            let shock = support_card(&mut g, A);
            submit(&mut g, Action::cast(shock, vec![Target::Player(B)]));
            advance(&mut g, quiet);
            assert_eq!(g.player(B).life, 38);
            if i == 10676 {
                assert_eq!(cost(&g), 2);
            }
            submit(&mut g, Action::cast(id, vec![]));
            advance(&mut g, quiet);
            let src = find(&g, name(r));
            if i == 10602 {
                assert_eq!(stats(&g, src), (6, 5));
                assert_eq!(g.obj(src).counters.get(&CounterKind::P1P1), Some(&1));
            } else {
                assert_eq!(stats(&g, src), (1, 5));
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&c| g.obj(c).controller == A && g.obj(c).tapped)
                        .count(),
                    3
                );
            }
        }
        10578 | 10601 | 10611 | 10632 => {
            let mut db = mtg_engine::CardDb::from_texts(
                [BEAR, "Forest"]
                    .iter()
                    .map(|n| practice::printing(n).script),
            );
            let bear = g.create_card(A, db.get(BEAR).unwrap(), mtg_engine::Zone::Battlefield);
            for _ in 0..2 {
                g.create_card(A, db.get("Forest").unwrap(), mtg_engine::Zone::Battlefield);
            }
            g.refresh();
            if i == 10632 {
                let mut action = Action::cast(id, vec![]);
                if let Action::Cast { choices, .. } = &mut action {
                    choices.optional_costs.push(0)
                }
                submit(&mut g, action);
                advance(&mut g, quiet);
                let token = *g.battlefield.iter().find(|&&c| g.obj(c).token).unwrap();
                assert_eq!(stats(&g, token), (1, 1));
                assert!(g.characteristics(token).types.has_subtype("Raccoon"));
                assert!(!g.can_block(bear, token));
            } else {
                let mut action = Action::cast(id, vec![Target::Object(bear)]);
                if let Action::Cast { choices, .. } = &mut action {
                    choices.bestow = true;
                }
                submit(&mut g, action);
                advance(&mut g, quiet);
                let src = find(&g, name(r));
                assert_eq!(g.obj(src).attached_to, Some(bear));
                assert!(!g.is_creature(src));
                assert_eq!(stats(&g, bear), if i == 10578 { (3, 3) } else { (4, 4) });
                match i {
                    10578 => assert!(kw(&g, bear, Keyword::Afterlife(1))),
                    10601 => assert!(g.must_attack(bear)),
                    _ => assert!(kw(&g, bear, Keyword::Mentor)),
                }
            }
        }
        _ => (),
    }
}

// Each follow-up starts from the resolved client board. These copies keep
// alternate lines out of replay and never alter the observed client state.
fn support_card(g: &mut Game, who: PlayerId) -> ObjectId {
    let src = *g
        .player(A)
        .library
        .iter()
        .find(|&&id| g.obj(id).card.name != "Forest")
        .unwrap();
    let id = g.create_card(who, g.obj(src).card.clone(), mtg_engine::Zone::Hand);
    g.refresh();
    id
}

fn equip(g: &mut Game, eq: ObjectId, host: ObjectId) {
    let a=g.legal_actions_of_card(A,eq).into_iter().find(|a|matches!(a, Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(host)]])).expect("equip target");
    submit(g, a);
    advance(g, quiet);
    assert_eq!(g.obj(eq).attached_to, Some(host));
}

fn crew(g: &Game, x: ObjectId, i: usize) {
    let mut h = g.clone();
    let pilot = find(g, BEAR);
    assert!(!g.is_creature(x));
    assert_eq!(g.crew_need(x), Some(2));
    let mut crew = g
        .legal_actions_of_card(A, x)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{choices,..}if choices.tap.contains(&pilot)))
        .expect("crew");
    if let Action::Activate { choices, .. } = &mut crew {
        choices.tap.clear();
    }
    assert!(g.check_action(A, &crew).is_err());
    if let Action::Activate { choices, .. } = &mut crew {
        choices.tap.push(pilot);
    }
    submit(&mut h, crew);
    assert!(h.obj(pilot).tapped && !h.is_creature(x));
    advance(&mut h, quiet);
    assert!(h.is_creature(x));
    let n = if i == 10598 { 3 } else { 2 };
    assert_eq!(stats(&h, x), (n, n));
    advance(&mut h, |s| {
        s.active == A && s.turn > g.turn && s.step == Step::Main1
    });
    assert!(!h.is_creature(x));
}

fn equipment(g: &Game, x: ObjectId, i: usize) {
    use Keyword::*;
    let mut h = g.clone();
    assert!(g.characteristics(x).types.has_subtype("Equipment"));
    let generated = matches!(
        i,
        10574 | 10575 | 10580 | 10595 | 10600 | 10607 | 10610 | 10638 | 10658 | 10662 | 10691
    );
    let c = if generated {
        let t = g.obj(x).attached_to.expect("created host");
        assert!(g.obj(t).token && g.obj(t).controller == A);
        assert!(g.characteristics(t).types.has_subtype(
            if matches!(i, 10595 | 10607 | 10610 | 10638 | 10658) {
                "Germ"
            } else {
                "Rebel"
            }
        ));
        t
    } else {
        let b = find(g, BEAR);
        equip(&mut h, x, b);
        b
    };
    let (p, t, keys): (_, _, &[Keyword]) = match i {
        10572 | 10642 | 10653 | 10657 | 10667 | 10673 => (3, 3, &[]),
        10573 => (4, 3, &[]),
        10574 => (2, 2, &[FirstStrike, Trample]),
        10575 => (3, 2, &[Flying]),
        10577 => (3, 3, &[Deathtouch]),
        10580 | 10656 => (4, 4, &[]),
        10585 => (3, 3, &[DoubleStrike, Trample]),
        10593 => (4, 6, &[]),
        10595 => (1, 1, &[Flying]),
        10600 => (4, 3, &[Vigilance]),
        10607 => (3, 1, &[Haste]),
        10610 => (1, 1, &[]),
        10614 => {
            assert_eq!(
                g.obj(x).counters.get(&CounterKind::Named("CHARGE".into())),
                Some(&1)
            );
            (3, 3, &[])
        }
        10617 => (3, 3, &[]),
        10619 | 10638 => (2, 2, &[]),
        10630 => (2, 2, &[DoubleStrike]),
        10636 => (2, 2, &[Indestructible]),
        10641 | 10688 | 10691 => (4, 2, &[]),
        10643 => (3, 2, &[]),
        10645 => (5, 3, &[]),
        10658 => (2, 4, &[Reach]),
        10662 => (6, 6, &[Trample]),
        10663 => (3, 3, &[Vigilance, Trample]),
        10669 => (3, 4, &[]),
        10674 => (5, 2, &[]),
        10675 => (2, 2, &[]),
        10679 => (3, 3, &[Vigilance]),
        10683 => (4, 4, &[Indestructible]),
        10685 => (4, 2, &[]),
        10690 => (6, 4, &[]),
        10694 => (2, 2, &[Shroud]),
        _ => panic!("equipment {i}"),
    };
    assert_eq!(stats(&h, c), (p, t));
    for k in keys {
        assert!(kw(&h, c, k.clone()), "{k:?}")
    }
    match i {
        10574 | 10577 => {
            advance(&mut h, |s| s.active == B);
            if i == 10574 {
                assert!(!kw(&h, c, FirstStrike) && !kw(&h, c, Trample));
            } else {
                assert!(kw(&h, c, Reach) && !kw(&h, c, Deathtouch));
            }
        }
        10593 => assert!(h.damage_would_be_prevented(c, Target::Object(c), false)),
        10619 | 10643 | 10694 => {
            let blocker = find(
                g,
                if i == 10643 {
                    "Storm Crow"
                } else {
                    "Grizzly Bears"
                },
            );
            assert!(g.can_block(blocker, c));
            unblocked(&mut h, c, blocker);
        }
        10636 => assert!(kw(&h, x, Indestructible)),
        10642 => assert!(h
            .characteristics(c)
            .types
            .has(mtg_engine::card::CardType::Artifact)),
        10673 => assert!(h
            .card_view(c)
            .keywords
            .iter()
            .any(|k| matches!(k,Ward(cost) if cost.mana.mana_value()==2))),
        10675 | 10685 => {
            let blocker = find(g, "Grizzly Bears");
            assert!(g.can_block(blocker, c));
            assert!(!h.can_block(blocker, c));
        }
        10690 => {
            declare(&mut h, c);
            advance(&mut h, |s| {
                s.turn > g.turn && s.active == A && s.step == Step::Main1
            });
            assert!(h.obj(c).tapped)
        }
        _ => (),
    }
}

fn lethal_shock(g: &mut Game, c: ObjectId) {
    let mut db = mtg_engine::CardDb::from_texts(
        ["Mountain", "Shock"]
            .iter()
            .map(|n| practice::printing(n).script),
    );
    g.create_card(
        A,
        db.get("Mountain").unwrap(),
        mtg_engine::Zone::Battlefield,
    );
    let spell = g.create_card(A, db.get("Shock").unwrap(), mtg_engine::Zone::Hand);
    g.refresh();
    submit(g, Action::cast(spell, vec![Target::Object(c)]));
    advance(g, quiet);
    assert!(!g.battlefield.contains(&c));
}

fn unblocked(g: &mut Game, c: ObjectId, blocker: ObjectId) {
    assert!(!g.can_block(blocker, c));
    declare(g, c);
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == Step::Main2
    });
    if matches!(g.pending(), Decision::DeclareBlockers { .. }) {
        assert!(g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(blocker, c)]
                }
            )
            .is_err());
        submit(g, Action::DeclareBlockers { blocks: vec![] });
    }
    advance(g, |s| s.step == Step::Main2 && quiet(s));
    assert_eq!(g.player(B).life, 40 - stats(g, c).0);
}

fn mana_cost(g: &Game, x: ObjectId, i: usize) {
    let mut h = g.clone();
    let who = if i == 10651 { B } else { A };
    let spell = support_card(&mut h, who);
    let mut choice = mtg_engine::Choices::default();
    let expected = match i {
        10579 => 3,
        10581 | 10650 | 10651 => {
            choice.targets = vec![vec![Target::Object(x)]];
            if i == 10651 {
                5
            } else {
                1
            }
        }
        10592 | 10666 => 2,
        10681 => 1,
        10692 => {
            choice.alt = Some(mtg_engine::decision::AltCast::Dash);
            1
        }
        _ => unreachable!(),
    };
    assert_eq!(h.spell_cost(who, spell, &choice).mana_value(), expected);
}

fn instant_speed(g: &Game, x: ObjectId, i: usize) {
    let mut h = g.clone();
    let id = support_card(&mut h, A);
    advance(&mut h, |s| s.step == Step::BeginCombat && quiet(s));
    let can_cast = |s: &Game| {
        s.legal_actions_of_card(A, id)
            .iter()
            .any(|a| matches!(a, Action::Cast { .. }))
    };
    if i == 10621 {
        assert!(!can_cast(&h));
        declare(&mut h, x);
        advance(&mut h, quiet);
        assert!(h.obj(x).tapped)
    }
    assert!(can_cast(&h));
    submit(&mut h, Action::cast(id, vec![]));
    advance(&mut h, quiet);
    find(&h, "Darksteel Axe");
}

fn blocked_by_three(g: &Game, x: ObjectId, i: usize) {
    let mut h = g.clone();
    declare(&mut h, x);
    if i == 10616 {
        advance(&mut h, quiet);
        assert_eq!(h.player(B).graveyard.len(), 3);
    }
    advance(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    let ids: Vec<_> = h
        .battlefield
        .iter()
        .copied()
        .filter(|&c| h.obj(c).controller == B && h.is_creature(c) && h.can_block(c, x))
        .collect();
    assert_eq!(ids.len(), 3);
    let attempt = |n| Action::DeclareBlockers {
        blocks: ids.iter().take(n).map(|&id| (id, x)).collect(),
    };
    for n in [1, 2] {
        assert!(h.clone().submit(B, attempt(n)).is_err());
    }
    submit(&mut h, attempt(3))
}

pub(super) fn resolved(g: &Game, r: &Value) {
    use mtg_engine::card::{CardType, Supertype};
    use Keyword::*;
    let i = idx(r);
    let x = find(g, name(r));
    let ch = g.characteristics(x);
    assert_eq!(g.obj(x).controller, A);
    let mut h = g.clone();
    let printed = &g.obj(x).card.types;
    for ty in [
        CardType::Creature,
        CardType::Artifact,
        CardType::Enchantment,
    ] {
        assert_eq!(ch.types.has(ty), printed.has(ty));
    }
    if matches!(i, 10687 | 10692 | 10696 | 10697) {
        let mut combat = g.clone();
        declare(&mut combat, x);
        advance(&mut combat, |s| s.step == Step::Main2 && quiet(s));
        assert_eq!(combat.player(B).life, 40 - stats(g, x).0);
    }
    if matches!(i, 10598 | 10630) {
        crew(g, x, i);
    }
    if printed.has_subtype("Equipment") && i != 10584 {
        return equipment(g, x, i);
    }
    let p = |a, t| assert_eq!(stats(g, x), (a, t));
    let k = |key| assert!(kw(g, x, key));
    let b = || find(g, BEAR);
    let count = |n| assert_eq!(g.obj(x).counters.get(&CounterKind::P1P1), Some(&n));
    let aura = |a, t| {
        let c = g.obj(x).attached_to.unwrap();
        assert_eq!(stats(g, c), (a, t));
        c
    };
    match i {
        10576 => {
            p(4, 2);
            k(Undying);
            lethal_shock(&mut h, x);
            let returned = find(&h, name(r));
            assert_eq!(stats(&h, returned), (5, 3));
            assert_eq!(h.obj(returned).counters.get(&CounterKind::P1P1), Some(&1));
            assert!(!g.can_block(find(g, "Grizzly Bears"), x));
        }
        10578 => {
            p(1, 1);
            k(Afterlife(1));
        }
        10579 | 10581 | 10592 | 10650 | 10651 | 10666 | 10681 | 10692 => mana_cost(g, x, i),
        10582 | 10591 | 10606 => {
            let (n, t) = match i {
                10582 => ("Swamp", 1),
                10591 => ("Forest", 1),
                _ => ("Island", 2),
            };
            let id = find(g, n);
            assert_eq!(stats(g, id), (t, t));
            assert!(g.is_creature(id) && g.characteristics(id).types.has(CardType::Land));
            if i == 10606 {
                assert_eq!(stats(g, find(g, "Forest")), (2, 2));
            } else {
                assert!(!g.is_creature(find(g, "Island")))
            }
        }
        10583 => {
            k(Storm);
            assert!(kw(g, aura(3, 2), Vigilance));
        }
        10584 => {
            p(2, 2);
            k(Lifelink);
            equip(&mut h, x, b());
            assert!(!h.is_creature(x) && kw(&h, b(), Lifelink));
        }
        10586 | 10621 | 10627 => instant_speed(g, x, i),
        10587 => {
            let shock = support_card(&mut h, B);
            advance(&mut h, |s| {
                s.active == B && s.step == Step::Main1 && quiet(s)
            });
            let actions = h.legal_actions_of_card(B, shock);
            let target = |p| {
                actions.iter().any(|a|matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![Target::Player(p)]]))
            };
            assert!(target(B) && !target(A));
        }
        10588 => {
            let legendary = |c| {
                g.characteristics(c)
                    .types
                    .supertypes
                    .contains(&Supertype::Legendary)
            };
            assert!(legendary(b()) && legendary(x) && !legendary(find(g, "Island")));
        }
        10589 => {
            let id = find(g, "Memnite");
            assert_eq!(stats(g, id), (1, 1));
            std::sync::Arc::make_mut(&mut h.objects[id.0 as usize]).token = true;
            h.refresh();
            assert_eq!(stats(&h, id), (2, 2));
            assert_eq!(stats(&h, b()), (2, 2));
        }
        10590 => {
            let c = find(g, "Warpath Ghoul");
            assert!(g.cant_block(c) && !g.attack_candidates().contains(&c));
            assert!(!g.cant_block(b()) && g.attack_candidates().contains(&b()));
        }
        10594 => {
            p(2, 6);
            k(Landwalk("Forest".into()));
        }
        10596 => {
            p(2, 2);
            assert!(g
                .card_view(x)
                .keywords
                .iter()
                .any(|k| matches!(k, ProtectionFrom(..) | Protection(_))));
        }
        10597 => {
            let c = find(g, "Mind Stone");
            assert!(g.is_creature(c) && g.characteristics(c).types.has(CardType::Artifact));
            assert_eq!(stats(g, c), (2, 2));
        }
        10598 => {
            assert!(!g.is_creature(x));
            advance(&mut h, |s| s.active == B && s.step == Step::Main1);
            assert!(h.is_creature(x));
            assert_eq!(stats(&h, x), (3, 3));
        }
        10599 | 10649 | 10670..=10672 => {
            let expected = match i {
                10599 => Some(8),
                10649 => None,
                _ => Some(i - 10667),
            };
            assert_eq!(g.hand_size_limit(A), expected);
            assert_eq!(g.hand_size_limit(B), Some(7));
        }
        10601 => {
            p(2, 2);
            advance(&mut h, |s| {
                s.turn > g.turn
                    && s.active == A
                    && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(h
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        10602 => {
            p(5, 4);
            k(Trample);
            assert!(g.obj(x).counters.is_empty());
        }
        10603 => {
            p(6, 5);
            advance(&mut h, |s| {
                s.turn > g.turn && s.active == A && s.step == Step::Main1
            });
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&id| h.obj(id).controller == A
                        && !h.obj(id).tapped
                        && h.characteristics(id).types.has(CardType::Land))
                    .count(),
                1
            );
        }
        10604 => p(1, 1),
        10605 => {
            p(1, 1);
            let wizard = h.create_card(B, g.obj(x).card.clone(), mtg_engine::Zone::Battlefield);
            h.refresh();
            assert_eq!(stats(&h, x), (2, 2));
            assert_eq!(stats(&h, wizard), (2, 2));
        }
        10608 => {
            p(6, 6);
            count(3);
        }
        10609 => {
            p(12, 12);
            count(6);
        }
        10611 => {
            p(2, 2);
            k(Mentor);
        }
        10612 => {
            assert!(!kw(g, b(), Hexproof));
            declare(&mut h, b());
            advance(&mut h, |s| s.active == B && s.step == Step::Main1);
            assert!(kw(&h, b(), Hexproof) && !kw(&h, x, Hexproof));
        }
        10613 => {
            p(3, 3);
            for key in [Flying, DoubleStrike, Vigilance, Menace, Lifelink] {
                k(key)
            }
            assert!(g
                .card_view(x)
                .keywords
                .iter()
                .any(|k| matches!(k,Ward(cost) if cost.mana.mana_value()==2)));
        }
        10615 => {
            p(5, 3);
            count(2);
            k(Haste);
        }
        10616 | 10648 | 10678 => blocked_by_three(g, x, i),
        10618 => assert!(kw(g, aura(4, 3), Intimidate)),
        10620 | 10682 | 10684 => {
            let a = find(
                g,
                if i == 10682 {
                    "River Boa"
                } else {
                    "Bog Wraith"
                },
            );
            assert!(g.can_block(find(g, "Grizzly Bears"), a));
        }
        10622 => {
            let axe = find(g, "Darksteel Axe");
            p(3, 4);
            equip(&mut h, axe, x);
            assert_eq!(stats(&h, x), (7, 6));
            assert!(kw(&h, x, DoubleStrike));
        }
        10623 => p(4, 4),
        10624 => p(1, 4),
        10625 | 10695 => assert!(!g.can_block(
            find(
                g,
                if i == 10625 {
                    "Goblin Piker"
                } else {
                    "Savannah Lions"
                }
            ),
            aura(4, 4)
        )),
        10626 => {
            p(3, 4);
            count(1);
            k(FirstStrike);
        }
        10628 => {
            p(4, 3);
            k(Flying);
            count(1);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.obj(g.player(A).hand[0]).card.name, BEAR);
        }
        10629 => {
            let prot = |c| {
                g.card_view(c)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, ProtectionFrom(..) | Protection(_)))
            };
            assert!(
                prot(find(g, "Savannah Lions")) && prot(find(g, "Warpath Ghoul")) && !prot(b())
            );
        }
        10631 => {
            p(3, 3);
            k(FirstStrike);
        }
        10632 => {
            p(4, 4);
            assert!(g
                .card_view(x)
                .keywords
                .iter()
                .any(|k| matches!(k, Offspring(_))));
        }
        10633 => {
            p(1, 2);
            count(1);
            k(Hexproof);
        }
        10634 => {
            p(3, 2);
            count(1);
            k(Deathtouch);
        }
        10635 => {
            let id = aura(3, 3);
            assert!(kw(g, id, Hexproof));
            advance(&mut h, |s| s.active == B && s.step == Step::Main1);
            assert!(!kw(&h, id, Hexproof));
            assert_eq!(stats(&h, id), (3, 3));
        }
        10637 => {
            p(4, 4);
            count(2);
            k(Flying);
        }
        10639 => {
            p(2, 5);
            k(Flanking);
            assert!(!g.can_block(find(g, "Grizzly Bears"), x));
        }
        10640 | 10654 => {
            p(3, 3);
            count(1);
            k(Vigilance);
        }
        10644 => {
            p(2, 2);
            k(Flying);
            k(Melee);
        }
        10646 => {
            p(1, 1);
            let c = find(g, "Grizzly Bears");
            assert!(!g.can_block(c, x) && !g.can_block(x, c));
        }
        10647 => {
            let ally = find(g, "Uncle Iroh");
            assert!(kw(g, ally, DoubleStrike) && kw(g, ally, Lifelink));
            advance(&mut h, |s| s.active == B && s.step == Step::Main1);
            assert!(!kw(&h, ally, DoubleStrike) && !kw(&h, ally, Lifelink));
        }
        10652 => {
            p(2, 3);
            assert!(!kw(g, x, DoubleStrike));
        }
        10655 => {
            p(8, 8);
            k(Flying);
            k(Vigilance);
            assert!(g
                .card_view(b())
                .keywords
                .iter()
                .any(|k| matches!(k,Ward(cost) if cost.mana.mana_value()==2)));
        }
        10659 => {
            aura(2, 4);
        }
        10660 => {
            p(4, 4);
            k(Trample);
        }
        10661 => assert_eq!(g.obj(aura(-1, 1)).controller, B),
        10664 => {
            p(4, 4);
            k(Flying);
            k(FirstStrike);
            k(Trample);
        }
        10665 => {
            aura(3, 3);
            k(Storm);
        }
        10668 => {
            p(2, 2);
            k(Horsemanship);
        }
        10676 => {
            p(1, 5);
            k(Flying);
            k(Vigilance);
            k(Prowess);
        }
        10677 => assert!(!g.can_block(find(g, "Grizzly Bears"), aura(3, 3))),
        10680 => {
            p(2, 3);
            k(Flying);
        }
        10686 => {
            p(1, 3);
            unblocked(&mut h, x, find(g, "Grizzly Bears"));
        }
        10687 => {
            p(5, 5);
            k(Vigilance);
            for sub in ["Cleric", "Rogue", "Warrior", "Wizard"] {
                assert!(ch.types.has_subtype(sub))
            }
        }
        10689 => {
            advance(&mut h, |s| {
                s.turn > g.turn
                    && s.active == A
                    && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let attack = |creatures: &[ObjectId]| Action::DeclareAttackers {
                attackers: creatures
                    .iter()
                    .map(|&id| (id, Target::Player(B)))
                    .collect(),
            };
            assert!(h.clone().submit(A, attack(&[x])).is_err());
            assert!(h.clone().submit(A, attack(&[b()])).is_ok());
            submit(&mut h, attack(&[x, b()]));
            advance(&mut h, |s| s.step == Step::Main2 && quiet(s));
            assert_eq!(h.player(B).life, 34);
        }
        10693 => {
            let blocked = |n| g.damage_would_be_prevented(find(g, n), Target::Object(b()), false);
            assert!(blocked("Grizzly Bears"));
            assert!(!blocked("Warpath Ghoul"));
            assert!(!blocked(BEAR));
            declare(&mut h, b());
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            for (opponent, survives) in [("Grizzly Bears", true), ("Warpath Ghoul", false)] {
                let mut combat = h.clone();
                let blocker = find(g, opponent);
                submit(
                    &mut combat,
                    Action::DeclareBlockers {
                        blocks: vec![(blocker, b())],
                    },
                );
                advance(&mut combat, |s| s.step == Step::Main2 && quiet(s));
                for id in [blocker, b()] {
                    assert_eq!(combat.battlefield.contains(&id), survives);
                    if survives {
                        assert_eq!(combat.obj(id).damage, 0);
                    }
                }
            }
        }
        10696 => {
            p(2, 2);
            k(Flying);
            assert!(!kw(g, b(), Flying));
            lethal_shock(&mut h, x);
            assert!(h
                .player(A)
                .graveyard
                .iter()
                .any(|&id| h.obj(id).card.name == name(r)));
            assert!(kw(&h, b(), Flying));
        }
        10697 => p(3, 4),
        _ => panic!("no case {i}"),
    }
}
