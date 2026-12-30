use super::*;
use mtg_engine::{
    decision::{Opt, Purpose},
    mana::Color,
};

fn prevent(g: &mut Game) {
    let Decision::PickOptions {
        source: Some(_),
        purpose: Purpose::ChooseColor,
        options,
        min: 1,
        max: 1,
        ..
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    assert_eq!(options.len(), 5);
    let index = options
        .iter()
        .position(|o| matches!(o, Opt::Color(Color::R)))
        .unwrap();
    g.submit(A, Action::PickOptions { picks: vec![index] })
        .unwrap();
    let hit = |g: &mut Game, name: &str, loss: i32| {
        let life = g.player(A).life;
        let spell = *g
            .player(A)
            .hand
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap();
        g.submit(A, Action::cast(spell, vec![Target::Player(A)]))
            .unwrap();
        resolve(g);
        assert_eq!(g.player(A).life, life - loss, "{name}");
    };
    hit(g, "Trial Ember", 0);
    hit(g, "Limited Damage", 2);
    advance(g, |g| g.turn == 6 && g.step == Step::Main1);
    hit(g, "Trial Ember", 2);
}

pub(super) fn verify(db: &mut CardDb, p: &Printing, kind: &str, flash: &str) {
    for grave in [false, true] {
        let cost = if grave {
            flash
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let mana = token_mana::lands(cost);
        let build = |db: &mut CardDb, lands: &[&str], active: usize, short: bool| {
            let mut board = lands.to_vec();
            board.extend([
                "Window White",
                "Window White",
                "Window White",
                "Window White",
                BEAR,
                RELIC,
                RITE,
            ]);
            if kind == "sac_dart" && grave {
                board.extend(["Mountain", "Mountain", "Forest"]);
            }
            let mut hand = vec!["Trial Ember", "Limited Damage", "Trial Ember", "Forest"];
            if short {
                board.truncate(lands.len());
                if matches!(kind, "tap_bird" | "tap_exile" | "sac_revive" | "tap_spirit") {
                    board.extend(["Window White"; 2]);
                }
                // Keep a legal target and a full mana payment, but too few
                // objects of the right kind on our side to pay the other cost.
                if matches!(kind, "tap_bird" | "tap_exile" | "tap_fog") {
                    board.push(BEAR);
                }
                if kind == "sac_draw" {
                    board.push(RITE);
                }
                hand.clear();
            }
            let mut yard = vec!["Module Spirit4", "Forest"];
            if grave {
                yard.insert(0, p.name);
            } else {
                hand.insert(0, p.name);
            }
            let cfg = json!({"name":p.name,"players":[
            {"battlefield":board,"hand":hand,"graveyard":yard,"library":vec!["Island";12]},
            {"battlefield":[BEAR,"Window White",RITE,"Mountain"],"hand":["Module Counter",KILL],"graveyard":["Module Spirit3"],"library":vec!["Swamp";10]}],
            "start":{"turn":4,"active":active,"phase":"main1"}});
            scenario::build(db, &serde_json::from_value(cfg).unwrap()).unwrap()
        };
        let target = |g: &Game| match kind {
            "sac_revive" => Some(Target::Object(yard(g, A, "Module Spirit4"))),
            "sac_dart" => Some(Target::Player(B)),
            "sac_exile" => Some(Target::Object(find(g, B, RITE))),
            "tap_exile" => Some(Target::Object(find(g, B, BEAR))),
            _ => None,
        };
        let action = |g: &Game| {
            let mut act = cast(g, grave, target(g));
            if let Some((pool, n)) = g.cost_pick_pool(A, &act, 0) {
                if let Action::Cast { choices, .. } = &mut act {
                    choices.cost_picks = vec![pool[..n].to_vec()];
                }
            }
            act
        };
        if !mana.is_empty() {
            let mut short = build(db, &mana[1..], 0, false);
            assert!(
                short.submit(A, action(&short)).is_err(),
                "{} {grave} mana",
                p.name
            );
            assert!(
                short.stack.is_empty() && short.battlefield.iter().all(|&id| !short.obj(id).tapped)
            );
        }
        let mut away = build(db, &mana, 1, false);
        away.submit(B, Action::Pass).unwrap();
        assert_eq!(
            away.submit(A, action(&away)).is_ok(),
            p.script.contains("Types:Instant"),
            "{} {grave} timing",
            p.name
        );
        let mut g = build(db, &mana, 0, false);
        let mut act = cast(&g, grave, target(&g));
        let mut bad = act.clone();
        if let Action::Cast { choices, .. } = &mut bad {
            choices.flashback = !grave;
        }
        assert!(g.clone().submit(A, bad).is_err());
        let need = match kind {
            "tap_exile" => 3,
            "discard_draw" | "sac_draw" | "sac_exile" => 1,
            _ if !grave => 0,
            "sac_revive" | "tap_bird" | "tap_spirit" => 3,
            "sac_dart" | "tap_fog" => 1,
            "life_squirrel" => 0,
            _ => panic!("{kind}"),
        };
        let source = if grave {
            g.player(A).graveyard[0]
        } else {
            g.player(A).hand[0]
        };
        let pool = g.cost_pick_pool(A, &act, 0);
        let mut picked = vec![];
        if need == 0 {
            assert!(pool.is_none());
        } else {
            let mut short = build(db, &mana, 0, true);
            let id = if grave {
                short.player(A).graveyard[0]
            } else {
                short.player(A).hand[0]
            };
            assert!(
                !short
                    .legal_actions_of_card(A, id)
                    .iter()
                    .any(|a| matches!(a, Action::Cast { .. })),
                "{} {grave} offered",
                p.name
            );
            assert!(short
                .submit(A, cast(&short, grave, target(&short)))
                .is_err());
            assert!(
                short.stack.is_empty() && short.battlefield.iter().all(|&id| !short.obj(id).tapped)
            );
            let (ids, count) = pool.unwrap();
            assert_eq!(count, need);
            let mut valid = if kind == "discard_draw" {
                g.player(A)
                    .hand
                    .iter()
                    .copied()
                    .filter(|id| *id != source)
                    .collect::<Vec<_>>()
            } else {
                g.battlefield
                    .iter()
                    .copied()
                    .filter(|&id| {
                        if g.obj(id).controller != A {
                            return false;
                        }
                        let n = g.obj(id).card.name.as_str();
                        match kind {
                            "tap_exile" | "tap_fog" | "tap_bird" => n == "Window White",
                            "sac_dart" => n == "Mountain",
                            "sac_revive" | "tap_spirit" => g.is_creature(id),
                            "sac_draw" => g.is_creature(id) || n == RELIC,
                            "sac_exile" => g.is_creature(id) || n == RELIC || n == RITE,
                            _ => panic!(),
                        }
                    })
                    .collect()
            };
            assert_eq!(valid.len(), ids.len());
            assert!(
                valid.iter().all(|id| ids.contains(id)),
                "{} {grave}",
                p.name
            );
            valid.reverse();
            picked = valid[..need].to_vec();
            let with = |mut a: Action, ids: Vec<ObjectId>| {
                if let Action::Cast { choices, .. } = &mut a {
                    choices.cost_picks = vec![ids];
                }
                a
            };
            let mut illegal = picked.clone();
            illegal[0] = find(&g, B, "Window White");
            assert!(
                g.clone().submit(A, with(act.clone(), illegal)).is_err(),
                "{} {grave} enemy",
                p.name
            );
            if need > 1 {
                assert!(
                    g.clone()
                        .submit(A, with(act.clone(), vec![picked[0]; need]))
                        .is_err(),
                    "{} {grave} duplicate",
                    p.name
                );
            }
            if kind.starts_with("tap_") {
                let mut stale = g.clone();
                std::sync::Arc::make_mut(&mut stale.objects[picked[0].0 as usize]).tapped = true;
                assert!(stale.submit(A, with(act.clone(), picked.clone())).is_err());
            }
            act = with(act, picked.clone());
        }
        if kind == "life_squirrel" && grave {
            let mut short = g.clone();
            short.players[0].life = 2;
            assert!(short.submit(A, act.clone()).is_err());
        }
        if target(&g).is_some() {
            let bad = if kind == "sac_revive" {
                yard(&g, B, "Module Spirit3")
            } else {
                find(&g, B, "Mountain")
            };
            let mut invalid = act.clone();
            if let Action::Cast { choices, .. } = &mut invalid {
                choices.targets = vec![vec![Target::Object(bad)]];
            }
            assert!(g.clone().submit(A, invalid).is_err());
        }
        let before = g.clone();
        g.submit(A, act)
            .unwrap_or_else(|e| panic!("{} {grave} {e:?}", p.name));
        let paid = |g: &Game| {
            assert_eq!(
                g.player(A).life,
                if grave && kind == "life_squirrel" {
                    17
                } else {
                    20
                }
            );
            for &id in &picked {
                if kind.starts_with("tap_") {
                    assert!(g.obj(id).tapped);
                } else {
                    assert!(!g.player(A).hand.contains(&id) && !g.battlefield.contains(&id));
                    let n = &before.obj(id).card.name;
                    let count = |game: &Game| {
                        game.player(A)
                            .graveyard
                            .iter()
                            .filter(|&&id| game.obj(id).card.name == *n)
                            .count()
                    };
                    assert_eq!(
                        count(g),
                        count(&before)
                            + picked
                                .iter()
                                .filter(|&&id| before.obj(id).card.name == *n)
                                .count()
                    );
                }
            }
        };
        paid(&g);
        assert_eq!(g.stack.len(), 1);
        let mut counter = g.clone();
        counter.submit(A, Action::Pass).unwrap();
        counter
            .submit(
                B,
                Action::cast(
                    counter.player(B).hand[0],
                    vec![Target::Object(counter.stack[0].source)],
                ),
            )
            .unwrap();
        resolve(&mut counter);
        destination(&counter, p, grave);
        paid(&counter);
        assert_eq!(counter.player(B).life, 20);
        assert_eq!(counter.battlefield, g.battlefield);
        assert_eq!(counter.player(A).hand, g.player(A).hand);
        let hand = g.player(A).hand.len();
        resolve(&mut g);
        if kind == "tap_fog" {
            prevent(&mut g);
        }
        destination(&g, p, grave);
        match kind {
            "tap_fog" => {}
            "sac_revive" => {
                find(&g, A, "Module Spirit4");
                assert!(g
                    .player(A)
                    .graveyard
                    .iter()
                    .all(|&id| g.obj(id).card.name != "Module Spirit4"));
            }
            "sac_dart" => assert_eq!(g.player(B).life, 19),
            "sac_draw" | "discard_draw" => assert_eq!(g.player(A).hand.len(), hand + 2),
            "tap_exile" | "sac_exile" => {
                let id = g.player(B).exile[0];
                assert_eq!(
                    g.obj(id).card.name,
                    if kind == "tap_exile" { BEAR } else { RITE }
                );
            }
            "tap_bird" | "tap_spirit" | "life_squirrel" => {
                let ids = g
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| g.obj(id).token)
                    .collect::<Vec<_>>();
                assert_eq!(ids.len(), if kind == "tap_spirit" { 1 } else { 2 });
                for id in ids {
                    assert_eq!(g.obj(id).controller, A);
                    let pt = if kind == "tap_spirit" { 2 } else { 1 };
                    assert_eq!(stats(&g, id), [pt, pt, 0]);
                    let chars = g.characteristics(id);
                    assert_eq!(
                        chars.has(&mtg_engine::card::Keyword::Flying),
                        kind == "tap_bird"
                    );
                    let mask = chars.colors.iter().fold(0u8, |x, c| x | 1 << c.index());
                    assert_eq!(mask, p.token.unwrap().colors);
                }
            }
            _ => panic!("{kind}"),
        }
    }
}
