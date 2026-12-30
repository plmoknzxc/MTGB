//! Bridge regressions from the SA27 constructed deck audit. Follow actual
//! menu selections so testing the underlying card script cannot hide a misroute.
use super::*;
use serde_json::json;

const A: PlayerId = PlayerId(0);

fn pick(g: &Game, sel: &Selection, key: &str) -> Answer {
    let m = menu(g, sel, false).unwrap();
    m.choices
        .iter()
        .find(|c| c.key == key)
        .unwrap_or_else(|| {
            panic!(
                "missing {key} in {} {:?}",
                m.kind,
                m.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
            )
        })
        .answer
        .clone()
}

fn path(g: &Game, mut answer: Answer, keys: &[&str]) -> Answer {
    for key in keys {
        let Answer::CastPath(next) = answer else {
            panic!("premature submission before {key}")
        };
        answer = pick(g, &next.selection(), key);
    }
    answer
}

fn card(id: ObjectId) -> String {
    format!("card:{}", id.0 + 1)
}

fn pass_round(g: &mut Game) {
    for _ in 0..g.players.len() {
        let Decision::Priority { player } = g.pending() else {
            panic!("expected priority")
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

#[test]
fn flashback_keeps_both_targets_and_the_chosen_mode() {
    use mtg_engine::card::Keyword;
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Island"]}); seats];
        players[0] = json!({"graveyard":["Practiced Offense"],"battlefield":["Plains","Plains","Grizzly Bears"]});
        players[seats - 1] = json!({"battlefield":["Grizzly Bears"]});
        let spec = serde_json::from_value(json!({"name":"flashback targets","players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let spell = g.player(A).graveyard[0];
        let own = *g
            .battlefield
            .iter()
            .find(|&&id| g.is_creature(id) && g.obj(id).controller == A)
            .unwrap();
        let other = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).controller != A)
            .unwrap();
        let start = pick(&g, &Selection::default(), &card(spell));
        let cancel = path(&g, start.clone(), &["player:1", "ok", "cancel"]);
        assert!(matches!(cancel, Answer::HandMenu(None)));
        let Answer::Submit(cast) = path(&g, start, &["player:1", "ok", &card(other), "ok"]) else {
            panic!()
        };
        assert!(
            matches!(&cast, Action::Cast { choices, .. } if choices.flashback
            && choices.targets == [vec![Target::Player(A)], vec![Target::Object(other)]])
        );
        for (key, keyword) in [
            ("choice:0", Keyword::DoubleStrike),
            ("choice:1", Keyword::Lifelink),
        ] {
            let mut g = g.clone();
            g.submit(A, cast.clone()).unwrap();
            pass_round(&mut g);
            let Answer::Submit(mode) = pick(&g, &Selection::default(), key) else {
                panic!()
            };
            g.submit(A, mode).unwrap();
            assert_eq!(g.card_view(own).power, Some(3));
            assert_eq!(g.card_view(other).power, Some(2));
            assert!(g.card_view(other).keywords.contains(&keyword));
            assert!(g.player(A).graveyard.is_empty());
        }
    }
}

#[test]
fn loam_allows_zero_or_multiple_and_scores_the_whole_assignment() {
    let mut db = catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"Loam","players":[
        {"hand":["Life from the Loam"],"graveyard":["Island","Plains","Swamp","Forest"],
         "battlefield":["Forest","Forest"]},{"library":["Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let start = pick(&g, &Selection::default(), &card(g.player(A).hand[0]));
    let lands: Vec<_> = g.player(A).graveyard.iter().copied().map(card).collect();
    for n in 0..=3 {
        let mut keys: Vec<_> = lands.iter().take(n).map(String::as_str).collect();
        keys.push("ok");
        let Answer::Submit(cast) = path(&g, start.clone(), &keys) else {
            panic!()
        };
        if n > 1 {
            assert!(single_target(&cast).is_none());
            assert!(spell_score(&g, A, &cast) > 0);
        }
        let mut g = g.clone();
        g.submit(A, cast).unwrap();
        pass_round(&mut g);
        assert_eq!(g.player(A).hand.len(), n);
    }
}

#[test]
fn turn_the_earth_accepts_an_unsampled_triple_from_two_graveyards() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Island"]}); seats];
        players[0] = json!({"hand":["Turn the Earth"],"battlefield":["Forest"],
            "library":["Forest"],"graveyard":vec!["Plains"; 8]});
        players[seats - 1] = json!({"library":["Island"],"graveyard":vec!["Swamp"; 8]});
        let spec = serde_json::from_value(json!({"name":"late targets","players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let other = PlayerId((seats - 1) as u8);
        let spell = g.player(A).hand[0];
        let ids = [
            g.player(A).graveyard[4],
            g.player(A).graveyard[6],
            g.player(other).graveyard[3],
        ];
        let targets = ids.map(Target::Object);
        g.check_action(A, &Action::cast(spell, targets.to_vec()))
            .unwrap();
        let start = pick(&g, &Selection::default(), &card(spell));
        let [a, b, c] = ids.map(card);
        let two = path(&g, start, &[&a, &b]);
        let Answer::CastPath(next) = &two else {
            panic!()
        };
        let m = menu(&g, &next.clone().selection(), false).unwrap();
        assert_eq!(
            m.choices
                .iter()
                .filter(|c| c.key.starts_with("card:"))
                .count(),
            14
        );
        assert!(!m
            .choices
            .iter()
            .any(|choice| choice.key == a || choice.key == b));
        let Answer::CastPath(three) = path(&g, two, &[&c]) else {
            panic!()
        };
        let sel = three.selection();
        let m = menu(&g, &sel, false).unwrap();
        assert!(!m
            .choices
            .iter()
            .any(|choice| choice.key.starts_with("card:")));
        let Answer::Submit(cast) = pick(&g, &sel, "ok") else {
            panic!()
        };
        assert!(matches!(&cast, Action::Cast { choices, .. }
            if choices.targets.len() == 1 && choices.targets[0].len() == 3
            && targets.iter().all(|t| choices.targets[0].contains(t))));
        g.submit(A, cast).unwrap();
        pass_round(&mut g);
        assert_eq!(g.player(A).life, 22);
        assert_eq!(g.player(A).library.len(), 3);
        assert_eq!(g.player(other).library.len(), 2);
        assert_eq!(g.player(A).graveyard.len(), 7);
        assert_eq!(g.player(other).graveyard.len(), 7);
    }
}

#[test]
fn ebony_charm_keeps_the_mode_and_only_extends_within_one_graveyard() {
    let mut db = catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"same graveyard","players":[
        {"hand":["Ebony Charm"],"battlefield":["Swamp"],"graveyard":["Swamp"]},
        {"graveyard":["Forest"]},{"graveyard":vec!["Island"; 14]},{"library":["Plains"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let target = PlayerId(2);
    let grave = &g.player(target).graveyard;
    let start = pick(&g, &Selection::default(), &card(g.player(A).hand[0]));
    let selected = path(&g, start, &["choice:1", &card(grave[10]), &card(grave[11])]);
    let Answer::CastPath(two) = selected else {
        panic!()
    };
    let choices = menu(&g, &two.clone().selection(), false).unwrap().choices;
    let offered: Vec<_> = choices
        .iter()
        .filter(|c| c.key.starts_with("card:"))
        .collect();
    assert_eq!(offered.len(), 12);
    for (i, &id) in grave.iter().enumerate() {
        assert_eq!(
            offered.iter().any(|c| c.key == card(id)),
            !matches!(i, 10 | 11)
        );
    }
    let Answer::Submit(cast) = path(&g, Answer::CastPath(two), &[&card(grave[12]), "ok"]) else {
        panic!()
    };
    assert!(matches!(&cast, Action::Cast { choices, .. } if choices.modes == [1]));
    g.submit(A, cast).unwrap();
    pass_round(&mut g);
    assert_eq!(g.player(target).graveyard.len(), 11);
    assert_eq!(g.player(target).exile.len(), 3);
    assert_eq!(g.player(PlayerId(1)).graveyard.len(), 1);
    assert_eq!(g.player(A).graveyard.len(), 2);
}

#[test]
fn seasons_offer_every_legal_pawprint_combination_and_resolve_repetitions() {
    use std::collections::BTreeSet;
    let mut db = catalog_db(&[]);
    for (name, land) in [
        ("Season of Gathering", "Forest"),
        ("Season of Loss", "Swamp"),
        ("Season of Weaving", "Island"),
        ("Season of the Bold", "Mountain"),
        ("Season of the Burrow", "Plains"),
    ] {
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name],"battlefield":[land,land,land,land,land,land,"Grizzly Bears"],
             "library":["Island","Island","Island","Island","Island","Island"]},
            {"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let spell = g.player(A).hand[0];
        let Answer::CastPath(start) = pick(&g, &Selection::default(), &card(spell)) else {
            panic!("missing mode picker for {name}")
        };
        let expected: BTreeSet<_> = g
            .legal_actions_of_card(A, spell)
            .into_iter()
            .filter_map(|a| {
                if let Action::Cast { choices, .. } = a {
                    Some(choices.modes)
                } else {
                    None
                }
            })
            .collect();
        let m = menu(&g, &start.selection(), false).unwrap();
        let mut seen = BTreeSet::new();
        let mut repeated = None;
        for choice in m.choices {
            if choice.key == "cancel" {
                continue;
            }
            let Answer::CastPath(next) = &choice.answer else {
                panic!("{name} skipped the mode picker")
            };
            let modes = next.modes.as_ref().unwrap();
            assert!(seen.insert(modes.clone()));
            let cost = modes.iter().map(|&i| i + 1).sum::<usize>();
            assert!(cost <= 5);
            assert_eq!(choice.label.matches("{P}").count(), cost, "{name}");
            if modes == &[0; 5] {
                repeated = Some(choice.answer);
            }
        }
        assert_eq!(seen, expected, "{name}");
        let repeated = repeated.unwrap();
        if name == "Season of Weaving" {
            let Answer::Submit(cast) = path(&g, repeated, &["ok"]) else {
                panic!()
            };
            g.submit(A, cast).unwrap();
            pass_round(&mut g);
            assert_eq!(g.player(A).hand.len(), 5);
            assert_eq!(g.player(A).library.len(), 1);
        }
    }
}

#[test]
fn call_damage_control_can_skip_or_return_both_cards_with_and_without_draft_emblem() {
    let mut db = catalog_db(&[]);
    for free in [false, true] {
        let spec = serde_json::from_value(json!({"name":"optional modes","players":[
            {"hand":["Call Damage Control"],"battlefield":["Forest","Forest"],"graveyard":["Grizzly Bears","Swamp"]},
            {"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        if free {
            g.install_draft_emblem(A).unwrap();
        }
        let spell = g.player(A).hand[0];
        let mut start = pick(&g, &Selection::default(), &card(spell));
        if free {
            assert!(matches!(start, Answer::HandMenu(Some(id)) if id == spell));
            let hand = Selection {
                hand_menu: Some(spell),
                ..Default::default()
            };
            start = menu(&g, &hand, false)
                .unwrap()
                .choices
                .into_iter()
                .find(|c| c.label.contains("不支付法术力费用"))
                .unwrap()
                .answer;
        }
        let Answer::CastPath(start) = start else {
            panic!("missing mode picker, free={free}")
        };
        let m = menu(&g, &start.selection(), false).unwrap();
        let [bear, land] = g.player(A).graveyard.as_slice() else {
            panic!()
        };
        let (bear, land) = (card(*bear), card(*land));
        for modes in [&[][..], &[1, 3][..]] {
            let selected = m
                .choices
                .iter()
                .find(|c| {
                    matches!(&c.answer,
                Answer::CastPath(p) if p.modes.as_deref() == Some(modes))
                })
                .unwrap_or_else(|| panic!("missing modes {modes:?}, free={free}"));
            assert!(!selected.label.is_empty());
            let answer = if modes.is_empty() {
                path(&g, selected.answer.clone(), &["ok"])
            } else {
                path(&g, selected.answer.clone(), &[&bear, "ok", &land, "ok"])
            };
            let Answer::Submit(cast) = answer else {
                panic!()
            };
            assert!(matches!(&cast,Action::Cast {choices,..}
                if choices.modes == modes && choices.alt.is_some() == free));
            let mut g = g.clone();
            g.submit(A, cast).unwrap();
            pass_round(&mut g);
            assert_eq!(g.player(A).hand.len(), modes.len());
            assert_eq!(g.player(A).graveyard.len(), 3 - modes.len());
        }
    }
}

#[test]
fn entry_replacement_order_is_not_a_card_choice() {
    let mut db = catalog_db(&[]);
    for land in ["Mirrorpool", "Crumbling Vestige"] {
        let spec = serde_json::from_value(json!({"name":"replacement order","players":[
            {"hand":[land],"battlefield":["Spelunking","Amulet of Vigor"]},{"library":["Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        g.submit(
            A,
            Action::PlayLand {
                card: g.player(A).hand[0],
                back: false,
            },
        )
        .unwrap();
        assert!(entry_followup::source(&g).is_none());
        let m = menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(m.kind, "OrderAbilities");
        assert_eq!(
            m.choices
                .iter()
                .filter(|c| matches!(c.answer, Answer::TriggerTile(_)))
                .count(),
            2
        );
        let mut results = vec![];
        for picks in [vec![0, 1], vec![1, 0]] {
            let mut g = g.clone();
            g.submit(A, Action::PickOptions { picks }).unwrap();
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == land)
                .unwrap();
            results.push(g.obj(id).tapped);
            menu(&g, &Selection::default(), false).unwrap();
        }
        assert_ne!(results[0], results[1]);
    }
}

#[test]
fn omniscience_does_not_inherit_force_of_wills_pitch_cost() {
    let mut db = catalog_db(&[]);
    for blue in [true, false] {
        let extra = if blue { "Storm Crow" } else { "Forest" };
        let spec = serde_json::from_value(json!({"name":"permit and pitch","players":[
            {"hand":["Force of Will",extra,"Lotus Petal"],"battlefield":["Omniscience"]},
            {"library":["Island"]}], "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let (force, other, petal) = (
            g.player(A).hand[0],
            g.player(A).hand[1],
            g.player(A).hand[2],
        );
        g.submit(A, Action::cast(petal, vec![])).unwrap();
        let Decision::Priority { player } = g.pending() else {
            panic!()
        };
        if player != A {
            g.submit(player, Action::Pass).unwrap();
        }
        let Answer::HandMenu(Some(source)) = pick(&g, &Selection::default(), &card(force)) else {
            panic!()
        };
        let sel = Selection {
            hand_menu: Some(source),
            ..Default::default()
        };
        let m = menu(&g, &sel, false).unwrap();
        let pitch = m.choices.iter().find(|c| c.label.contains("放逐"));
        assert_eq!(pitch.is_some(), blue);
        let free = m
            .choices
            .iter()
            .find(|c| c.label.contains("不支付法术力费用"))
            .unwrap();
        let target = format!("stack:{}", g.stack.last().unwrap().source.0 + 1);
        if let Some(pitch) = pitch {
            let Answer::Pay(action) = path(&g, pitch.answer.clone(), &[&target, "ok"]) else {
                panic!()
            };
            let mut pay = Selection {
                payment: Some(action),
                ..Default::default()
            };
            assert!(matches!(pick(&g,&pay,&card(other)),Answer::Toggle(id) if id==other));
            pay.cards.push(other);
            let Answer::Submit(paid) = pick(&g, &pay, "ok") else {
                panic!()
            };
            let mut normal = g.clone();
            normal.submit(A, paid).unwrap();
            assert_eq!(normal.player(A).life, 19);
            assert!(normal.player(A).hand.is_empty());
        }
        let Answer::Submit(cast) = path(&g, free.answer.clone(), &[&target, "ok"]) else {
            panic!()
        };
        g.submit(A, cast).unwrap();
        pass_round(&mut g);
        assert_eq!(g.player(A).life, 20);
        assert_eq!(g.player(A).hand, [other]);
        assert!(g.stack.is_empty());
    }
}

#[test]
fn lively_dirge_limits_the_combined_mana_value_and_allows_deselection() {
    let mut db = catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"Dirge","players":[
        {"hand":["Lively Dirge"],"library":["Forest"],"battlefield":["Swamp","Swamp","Swamp","Swamp"],
         "graveyard":["Grizzly Bears","Wind Drake","Runeclaw Bear"]},{"library":["Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let start = pick(&g, &Selection::default(), &card(g.player(A).hand[0]));
    let Answer::Submit(cast) = path(&g, start, &["choice:1", "ok"]) else {
        panic!("expected the return mode")
    };
    g.submit(A, cast).unwrap();
    pass_round(&mut g);
    let &[first, drake, second] = g.player(A).graveyard.as_slice() else {
        panic!("expected three creatures in the graveyard")
    };
    assert!(
        g.clone()
            .submit(
                A,
                Action::PickCards {
                    cards: vec![first, drake]
                }
            )
            .is_err()
    );
    let ai = bot(&g, A);
    assert!(
        matches!(&ai, Action::PickCards { cards } if !cards.is_empty()
        && cards.iter().map(|&id| g.mana_value_of(id)).sum::<u32>() <= 4)
    );
    g.clone().submit(A, ai).unwrap();

    let mut sel = Selection::default();
    let toggle = |sel: &mut Selection, id| {
        assert!(matches!(pick(&g, sel, &card(id)), Answer::Toggle(c) if c == id));
        if let Some(i) = sel.cards.iter().position(|&c| c == id) {
            sel.cards.remove(i);
        } else {
            sel.cards.push(id);
        }
    };
    toggle(&mut sel, first);
    let choices = menu(&g, &sel, false).unwrap().choices;
    assert!(!choices.iter().any(|c| c.key == card(drake)));
    toggle(&mut sel, first);
    toggle(&mut sel, drake);
    toggle(&mut sel, drake);
    let Answer::Submit(skip) = pick(&g, &sel, "confirm-cards") else {
        panic!("expected to allow zero cards")
    };
    let mut skipped = g.clone();
    skipped.submit(A, skip).unwrap();
    assert!(
        !skipped
            .battlefield
            .iter()
            .any(|&id| skipped.is_creature(id))
    );
    toggle(&mut sel, first);
    toggle(&mut sel, second);
    let Answer::Submit(raise) = pick(&g, &sel, "confirm-cards") else {
        panic!("expected to allow 2 + 2")
    };
    g.submit(A, raise).unwrap();
    assert!(g.player(A).graveyard.contains(&drake));
    for name in ["Grizzly Bears", "Runeclaw Bear"] {
        assert!(g.battlefield.iter().any(|&id| g.obj(id).card.name == name));
    }
}

#[test]
fn nyxborn_hydra_chooses_x_before_selecting_a_bestow_host() {
    use mtg_engine::card::{CounterKind, Keyword};
    let mut db = catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"Hydra","players":[
        {"hand":["Nyxborn Hydra"],"battlefield":["Grizzly Bears","Forest","Forest","Forest","Forest"]},
        {"battlefield":["Runeclaw Bear"]}],"start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let source = g.player(A).hand[0];
    let host = g.battlefield[0];
    let Answer::HandMenu(Some(id)) = pick(&g, &Selection::default(), &card(source)) else {
        panic!("expected creature and bestow options")
    };
    let hand = Selection {
        hand_menu: Some(id),
        ..Default::default()
    };
    for (key, bestow) in [("choice:0", false), ("choice:1", true)] {
        let Answer::ChooseAmount(template) = pick(&g, &hand, key) else {
            panic!("expected X for {key}")
        };
        let amount = Selection {
            variable: Some(template),
            ..Default::default()
        };
        let options = menu(&g, &amount, false).unwrap().choices;
        assert_eq!(options.iter().any(|c| c.key == "choice:3"), !bestow);
        let mut answer = pick(&g, &amount, "choice:2");
        if bestow {
            let Answer::AimAmount(action) = answer else {
                panic!("expected a host after X")
            };
            let aim = Selection {
                variable: Some(action),
                aiming: Some((source, false)),
                ..Default::default()
            };
            let targets = menu(&g, &aim, false).unwrap().choices;
            for &id in g.battlefield.iter().filter(|&&id| g.is_creature(id)) {
                assert_eq!(targets.iter().filter(|c| c.key == card(id)).count(), 1);
            }
            answer = pick(&g, &aim, &card(host));
        }
        let Answer::Submit(cast) = answer else {
            panic!("expected a cast for {key}")
        };
        assert!(matches!(&cast, Action::Cast { choices, .. }
            if choices.x == 2 && choices.bestow == bestow));
        let mut g = g.clone();
        g.submit(A, cast).unwrap();
        assert_eq!(
            g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
            if bestow { 4 } else { 3 }
        );
        pass_round(&mut g);
        let hydra = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == "Nyxborn Hydra")
            .unwrap();
        assert_eq!(g.obj(hydra).counters.get(&CounterKind::P1P1), Some(&2));
        assert_eq!(g.obj(hydra).attached_to, bestow.then_some(host));
        assert_eq!(g.is_creature(hydra), !bestow);
        let body = g.card_view(if bestow { host } else { hydra });
        // The Hydra starts at 0/1. As an Aura only its counters boost the 2/2 host.
        let expected = if bestow { (4, 4) } else { (2, 3) };
        assert_eq!((body.power, body.toughness), (Some(expected.0), Some(expected.1)));
        assert!(body.keywords.contains(&Keyword::Reach));
        assert!(body.keywords.contains(&Keyword::Trample));
    }
}

#[test]
fn kilnspire_chaos_payment_uses_the_planar_menu() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut start = Game::new(seats, 33);
        let foe = start.players.last().unwrap().id;
        for _ in 0..8 {
            start.create_card(A, db.get("Mountain").unwrap(), Zone::Battlefield);
        }
        start.track.turn_first = start.objects.len() as u32;
        start.start_at(3, A, mtg_engine::Step::Main1);
        start.set_planechase(vec![vec![db.get("Kilnspire District").unwrap()]], true);
        start.planar_start();
        if !start.pending_triggers.is_empty() {
            start.submit(A, Action::Pass).unwrap();
        }
        for _ in 0..40 {
            if start.stack.is_empty() && start.pending().player() == Some(A) { break; }
            let (who, action) = mtg_engine::scenario::default_answer(&start).unwrap();
            start.submit(who, action).unwrap();
        }
        let plane = start.face_up_planes()[0];
        let roll = start.legal_actions_of_card(A, plane).into_iter()
            .filter(|a| matches!(a, Action::Activate { .. })).last().unwrap();
        start.rng = (1..100).map(mtg_engine::rng::Rng::new)
            .find(|r| r.clone().below(6) == 0).unwrap();
        start.submit(A, roll).unwrap();
        for amount in [0, 2, 9] {
            let mut g = start.clone();
            let life = g.player(foe).life;
            let mut paid = false;
            for _ in 0..80 {
                let (player, mut action) = mtg_engine::scenario::default_answer(&g).unwrap();
                match g.pending() {
                    Decision::Priority { .. } if paid && g.stack.is_empty() => break,
                    Decision::PickTargets { .. } => {
                        action = Action::PickTargets { targets: vec![Target::Player(foe)] };
                    }
                    Decision::PickNumber { source, purpose: Purpose::PayCost, min, max, .. } => {
                        assert_eq!((source, player, min, max), (Some(plane), A, 0, 9));
                        let menu = menu(&g, &Selection::default(), false).unwrap();
                        assert!(menu.message.contains("窑塔区"));
                        assert_eq!(menu.choices.len(), 10);
                        let Answer::Submit(selected) =
                            pick(&g, &Selection::default(), &format!("choice:{amount}"))
                            else { panic!("missing X payment") };
                        assert!(matches!(selected, Action::PickNumber { n } if n == amount));
                        action = selected;
                        paid = true;
                    }
                    _ => {}
                }
                g.submit(player, action).unwrap();
            }
            assert!(paid && g.stack.is_empty());
            assert_eq!(life - g.player(foe).life, amount as i32);
        }
    }
}

#[test]
fn return_the_favor_retargets_a_mercenary_token_ability() {
    use mtg_engine::decision::{AltCast, Choices};
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Forest","Forest"],"battlefield":["Memnite"]}); seats];
        players[0] = json!({
            "hand":["Prickly Pair","Return the Favor"], "library":["Forest","Island"],
            "battlefield":["Runeclaw Bear","Mountain","Mountain","Mountain","Mountain"]
        });
        let spec = serde_json::from_value(json!({"name":"copy token ability","players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let pair = g.player(A).hand[0];
        let favor = g.player(A).hand[1];
        g.submit(A, Action::cast(pair, vec![])).unwrap();
        // Create a real token and wait out summoning sickness.
        let turn = g.turn;
        for _ in 0..500 {
            if g.turn > turn && g.active == A && g.step == mtg_engine::Step::Main1
                && g.pending().player() == Some(A) { break; }
            let (p, action) = mtg_engine::scenario::default_answer(&g).unwrap();
            g.submit(p, action).unwrap();
        }
        assert!(g.turn > turn && g.active == A);
        g.install_draft_emblem(A).unwrap();
        let find = |name: &str| *g.battlefield.iter()
            .find(|&&id| g.obj(id).controller == A && g.obj(id).card.name == name).unwrap();
        let token = find("Mercenary Token");
        let bear = find("Runeclaw Bear");
        assert!(g.obj(token).token);
        g.submit(A, Action::Activate {
            source: token, index: 0, choices: Choices::targets(vec![vec![Target::Object(bear)]])
        }).unwrap();
        let spell = g.legal_actions_of_card(A, favor).into_iter().find(|a| matches!(a,
            Action::Cast { choices, .. } if choices.modes == [0,1]
                && choices.alt == Some(AltCast::PermitCost)
                && choices.targets.len() == 2 && choices.targets[0] == choices.targets[1]
        )).expect("copy and redirect the same ability");
        g.submit(A, spell).unwrap();
        pass_round(&mut g);

        // The ability on the stack borrows the Mercenary's name but isn't a
        // token permanent. Its source has no normal entry in the printing table.
        for target in [token, bear] {
            let Decision::PickTargets { purpose: Purpose::NewTargets, player, .. } = g.pending()
                else { panic!("expected retargeting: {:?}", g.pending()) };
            assert_eq!(player, A);
            let prompt = menu(&g, &Selection::default(), false).unwrap();
            assert_eq!(prompt.kind, "InputSelectTargets");
            assert!(prompt.choices.iter().all(|c| matches!(&c.answer,
                Answer::Submit(Action::PickTargets { targets }) if matches!(
                    targets.as_slice(), [Target::Object(t)] if g.obj(*t).controller == A
                )
            )));
            let Answer::Submit(a) = pick(&g, &Selection::default(), &card(target)) else { panic!() };
            g.submit(A, a).unwrap();
        }
        pass_round(&mut g);
        pass_round(&mut g);
        assert!(g.stack.is_empty());
        assert_eq!(g.card_view(token).power, Some(2));
        assert_eq!(g.card_view(bear).power, Some(3));
    }
}


#[test]
fn choose_effect_localized_options_resolve_for_the_correct_player() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let rival = PlayerId((seats - 1) as u8);
        for (source, chooser, labels) in [
            ("Synth Eradicator", A, ["获得2个能量指示物", "本回合可以使用此张放逐的牌"]),
            ("Palantír of Orthanc", rival, ["让该神器的操控者抓一张牌", "让该神器的操控者磨牌，你失去生命"]),
        ] {
            let synth = source == "Synth Eradicator";
            let mut players = vec![json!({"library":["Island","Island"]}); seats];
            // Scry ordering cannot change the mana value of the milled card.
            let top = if synth { "Forest" } else { "Runeclaw Bear" };
            players[0] = json!({"battlefield":[source],"library":[top,top,top,top]});
            let spec = serde_json::from_value(json!({"name":source,"players":players,
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
            let id = g.battlefield[0];
            for _ in 0..120 {
                let (who, action) = match g.pending() {
                    Decision::PickOptions { purpose: Purpose::ChooseEffect, .. } => break,
                    Decision::DeclareAttackers { .. } if synth => (A, Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(rival))],
                    }),
                    Decision::PickTargets { player, .. } if !synth => (player, Action::PickTargets {
                        targets: vec![Target::Player(rival)],
                    }),
                    _ => mtg_engine::scenario::default_answer(&g).unwrap(),
                };
                g.submit(who, action).unwrap();
            }
            assert!(matches!(g.pending(), Decision::PickOptions {
                purpose: Purpose::ChooseEffect, player, ..
            } if player == chooser), "{source}: {:?}", g.pending());
            let prompt = menu(&g, &Selection::default(), false).unwrap();
            assert_eq!(prompt.choices.len(), 2);
            for (index, label) in labels.iter().enumerate() {
                let choice = &prompt.choices[index];
                assert_eq!(choice.label, *label);
                assert_eq!(choice.key, format!("choice:{index}"));
                let Answer::Submit(action) = choice.answer.clone() else { panic!() };
                assert!(matches!(&action, Action::PickOptions { picks } if picks == &[index]));
                let mut branch = g.clone();
                branch.submit(chooser, action).unwrap();
                if synth {
                    for _ in 0..100 {
                        if branch.step == mtg_engine::Step::Main2
                            && matches!(branch.pending(), Decision::Priority { player: A }) { break; }
                        let (p, action) = mtg_engine::scenario::default_answer(&branch).unwrap();
                        branch.submit(p, action).unwrap();
                    }
                    assert_eq!(branch.step, mtg_engine::Step::Main2);
                    let energy = mtg_engine::card::CounterKind::Named("ENERGY".into());
                    assert_eq!(branch.player_counter(A, &energy), if index == 0 { 2 } else { 0 });
                    let &[land] = branch.player(A).exile.as_slice() else { panic!() };
                    let play = branch.legal_actions_of_card(A, land).into_iter()
                        .find(|a| matches!(a, Action::PlayLand { .. }));
                    assert_eq!(play.is_some(), index == 1);
                    if let Some(action) = play {
                        branch.submit(A, action).unwrap();
                        assert!(branch.player(A).exile.is_empty());
                    }
                } else {
                    assert_eq!(branch.obj(id).counters.values().sum::<i32>(), 1);
                    assert_eq!(branch.player(A).hand.len(), 1 - index);
                    assert_eq!(branch.player(A).graveyard.len(), index);
                    for i in 0..seats {
                        let p = PlayerId(i as u8);
                        let loss = if p == rival && index == 1 { 2 } else { 0 };
                        assert_eq!(branch.player(p).life, g.player(p).life - loss);
                    }
                }
            }
        }
    }
}
