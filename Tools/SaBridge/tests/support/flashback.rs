use super::*;

#[path = "flashback_payment.rs"]
mod payment;
#[path = "flashback_combat.rs"]
mod makers;
#[path = "flashback_library.rs"]
mod library;
#[path = "flashback_battle.rs"]
mod battle;
#[path = "flashback_copy.rs"]
mod copies;

fn find(g: &Game, seat: PlayerId, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == seat && g.obj(id).card.name == name)
        .unwrap()
}

fn cast(g: &Game, grave: bool, target: Option<Target>) -> Action {
    let src = if grave {
        g.player(A).graveyard[0]
    } else {
        g.player(A).hand[0]
    };
    let mut act = Action::cast(src, target.into_iter().collect());
    if let Action::Cast { choices, .. } = &mut act {
        choices.flashback = grave;
    }
    act
}

fn destination(g: &Game, p: &Printing, grave: bool) {
    let count = |xs: &[ObjectId]| {
        xs.iter()
            .filter(|&&id| g.obj(id).card.name == p.name)
            .count()
    };
    assert_eq!(count(&g.player(A).graveyard), usize::from(!grave));
    assert_eq!(count(&g.player(A).exile), usize::from(grave));
    assert!(g.stack.is_empty());
}

fn yard(g: &Game, who: PlayerId, name: &str) -> ObjectId {
    *g.player(who)
        .graveyard
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap()
}

fn from_yard(kind: &str) -> bool {
    kind == "purge" || kind.starts_with("retrieve_") || kind.starts_with("revive")
}

fn check_yard_options(g: &Game, grave: bool, kind: &str) {
    for seat in [A, B] {
        for &id in &g.player(seat).graveyard {
            let n = g.obj(id).card.name.as_str();
            let valid = (kind == "purge" || seat == A)
                && !(grave && id == g.player(A).graveyard[0])
                && match kind {
                    "purge" | "retrieve_any" => true,
                    "retrieve_spell" => matches!(n, "Module Test Spell" | "Module Sorcery"),
                    "revive_small" => n == "Module Spirit3",
                    _ => matches!(n, "Module Spirit3" | "Module Spirit4"),
                };
            let action = cast(g, grave, Some(Target::Object(id)));
            assert_eq!(
                g.clone().submit(A, action).is_ok(),
                valid,
                "{kind} {seat:?} {n} {grave}"
            );
        }
    }
}

fn combat(g: &mut Game, grave: bool, kind: &str) {
    let first = find(g, A, "Window White");
    let second = find(g, A, "Window Black");
    let other = find(g, A, "Window Elf");
    let guard = find(g, B, "Window White");
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(first, Target::Player(B)), (second, Target::Player(B))],
        },
    )
    .unwrap();
    advance(g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    g.submit(
        B,
        Action::DeclareBlockers {
            blocks: vec![(guard, first)],
        },
    )
    .unwrap();
    let mut control = g.clone();
    advance(&mut control, |s| s.step == Step::Main2);
    assert_eq!(control.player(B).life, 17);
    assert_eq!(control.obj(first).damage, 3);
    g.submit(A, cast(g, grave, None)).unwrap();
    resolve(g);
    let bonus = if kind == "peace" { 0 } else { 2 };
    assert_eq!(stats(g, first), [3 + bonus, 9, 0]);
    assert_eq!(stats(g, second), [3 + bonus, 9, 0]);
    assert_eq!(
        stats(g, other),
        [if kind == "rally_own" { 5 } else { 3 }, 9, 0]
    );
    assert_eq!(stats(g, guard), [3, 9, 0]);
    advance(g, |s| s.step == Step::Main2);
    let dealt = if kind == "peace" { 0 } else { 5 };
    assert_eq!(g.player(B).life, 20 - dealt);
    assert_eq!(g.obj(guard).damage, dealt);
    assert_eq!(g.obj(first).damage, if kind == "peace" { 0 } else { 3 });
    advance(g, |s| s.active == B && s.step == Step::Main1);
    for id in [first, second, other, guard] {
        assert_eq!(stats(g, id), [3, 9, 0]);
        assert_eq!(g.obj(id).damage, 0);
    }
}

fn yard_result(g: &mut Game, before: &Game, kind: &str, id: ObjectId) {
    let next = g.obj(id).moved_to.unwrap();
    let owner = before.obj(id).owner;
    assert!(!g.player(owner).graveyard.contains(&id));
    if kind == "purge" {
        assert!(g.player(owner).exile.contains(&next));
    } else if kind.starts_with("retrieve_") {
        assert!(g.player(A).hand.contains(&next));
    } else {
        assert!(g.battlefield.contains(&next));
        assert_eq!(g.obj(next).controller, A);
        assert_eq!(
            stats(g, next),
            if kind == "revive_small" {
                [2, 2, 1]
            } else {
                [1, 1, 0]
            }
        );
        g.submit(A, Action::Pass).unwrap();
        g.submit(
            B,
            Action::cast(g.player(B).hand[1], vec![Target::Object(next)]),
        )
        .unwrap();
        resolve(g);
        let dead = g.obj(next).moved_to.unwrap();
        assert_eq!(g.player(A).exile.contains(&dead), kind == "revive_final");
        assert_eq!(
            g.player(A).graveyard.contains(&dead),
            kind != "revive_final"
        );
    }
}

fn target(g: &Game, kind: &str) -> Option<Target> {
    Some(match kind {
        "yard_life" | "card_life" | "creature_life" | "loot" | "rummage" | "gale" | "temblor"
        | "spray" | "peace" | "rally_own" | "rally_attacking" | "mill_both" | "draw" => {
            return None
        }
        "purge" => Target::Object(yard(g, B, "Forest")),
        "retrieve_any" => Target::Object(yard(g, A, "Forest")),
        "retrieve_spell" => Target::Object(yard(g, A, "Module Test Spell")),
        k if from_yard(k) => Target::Object(yard(g, A, "Module Spirit3")),
        "drain" | "target_draw" | "mill" | "burn" | "missile" | "lose" => Target::Player(B),
        "ground" => Target::Object(find(g, B, RIDER)),
        "land" => Target::Object(find(g, B, "Island")),
        "artifact" => Target::Object(find(g, B, RELIC)),
        "artifact_or_enchantment" | "enchantment" => Target::Object(find(g, B, RITE)),
        "shrink" | "small" | "top" | "bounce" | "bounce_permanent" => {
            Target::Object(find(g, B, "Limited Goblin"))
        }
        "courage" | "savagery" | "rescue" | "double" | "buff" | "haste" | "flying" | "trample" => {
            Target::Object(find(g, A, "Limited Goblin"))
        }
        _ => panic!("{kind}"),
    })
}

pub fn verify(db: &mut CardDb, p: &Printing) {
    let profile = p.chain.unwrap();
    let kind = profile.target;
    let (_, x, y) = profile.ops[0];
    let flash = p
        .script
        .lines()
        .find_map(|l| l.strip_prefix("K:Flashback:"))
        .unwrap();
    assert_eq!(flash, profile.cost);
    if let Some(kind) = kind.strip_prefix("copy_") {
        return copies::verify(db,p,kind,flash);
    }
    if let Some(kind) = kind.strip_prefix("battle_") {
        return battle::verify(db,p,kind,flash);
    }
    if let Some(kind) = kind.strip_prefix("library_") {
        return library::verify(db,p,kind,flash);
    }
    if let Some(kind) = kind.strip_prefix("make_") {
        return makers::verify(db,p,kind,flash);
    }
    if matches!(kind, "tap_bird"|"tap_spirit"|"life_squirrel"|"tap_exile"|"tap_fog"|"sac_revive"|"sac_exile"|"sac_draw"|"discard_draw"|"sac_dart"){
        return payment::verify(db,p,kind,flash);
    }
    for grave in [false, true] {
        let price = if grave {
            flash
        } else {
            &p.script.lines().nth(1).unwrap()[9..]
        };
        let lands = token_mana::lands(price);
        let build = |db: &mut CardDb, mana: &[&str], active: usize| {
            let mut mine = mana.to_vec();
            mine.push("Limited Goblin");
            let mut st = json!({"name":p.name,"players":[
                {"battlefield":mine,"library":vec!["Forest";15]},
                {"hand":["Module Counter",KILL],"battlefield":["Limited Goblin",BEAR,RIDER,RELIC,RITE,"Island","Window Walker"],"library":vec!["Island";15]}],
                "start":{"active":active,"turn":4,"phase":"main1"}});
            st["players"][0][if grave { "graveyard" } else { "hand" }] = json!([p.name]);
            if from_yard(kind) {
                let extras = json!([
                    "Module Spirit3",
                    "Module Spirit4",
                    "Forest",
                    "Module Test Spell",
                    "Module Sorcery"
                ]);
                st["players"][1]["graveyard"] = extras.clone();
                let mut own = if grave { vec![p.name] } else { vec![] };
                own.extend(
                    extras
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|n| n.as_str().unwrap()),
                );
                st["players"][0]["graveyard"] = json!(own);
                st["players"][1]["hand"] = json!(["Module Counter", KILL, "Module Exile"]);
            }
            if matches!(
                kind,
                "spray" | "gale" | "temblor" | "peace" | "rally_own" | "rally_attacking"
            ) {
                for seat in [0, 1] {
                    st["players"][seat]["battlefield"]
                        .as_array_mut()
                        .unwrap()
                        .extend(
                            [
                                "Window White",
                                "Window Black",
                                "Window Elf",
                                "Probe Snow",
                                "Payment Goblin",
                            ]
                            .map(|n| json!(n)),
                        );
                }
            }
            if matches!(kind, "yard_life" | "card_life") {
                let mut extra = if grave { vec![p.name] } else { vec![] };
                extra.extend([BEAR, RIDER, "Forest"]);
                st["players"][0]["graveyard"] = json!(extra);
                st["players"][1]["graveyard"] = json!([BEAR, RIDER, "Forest"]);
                st["players"][1]["hand"] = json!(["Module Counter", KILL, "Module Exile"]);
            }
            if matches!(kind, "loot" | "rummage") {
                let mut hand = if grave { vec![] } else { vec![p.name] };
                hand.extend(["Plains", "Island"]);
                st["players"][0]["hand"] = json!(hand);
            }
            scenario::build(db, &serde_json::from_value(st).unwrap()).unwrap()
        };
        let wrong = vec![
            if lands.last() == Some(&"Island") {
                "Swamp"
            } else {
                "Island"
            };
            lands.len()
        ];
        for field in [&lands[1..], &wrong[..]] {
            let mut short = build(db, field, 0);
            let attempt = cast(&short, grave, target(&short, kind));
            assert!(short.submit(A, attempt).is_err(), "wrong payment {price}");
            assert!(
                short.stack.is_empty() && short.battlefield.iter().all(|&id| !short.obj(id).tapped)
            );
        }
        let mut away = build(db, &lands, 1);
        away.submit(B, Action::Pass).unwrap();
        assert_eq!(
            away.submit(A, cast(&away, grave, target(&away, kind)))
                .is_ok(),
            p.script.contains("Types:Instant")
        );
        let mut g = build(db, &lands, 0);
        if from_yard(kind) {
            check_yard_options(&g, grave, kind);
        }
        if matches!(kind, "peace" | "rally_own" | "rally_attacking") {
            combat(&mut g.clone(), grave, kind);
        }
        let aim = target(&g, kind);
        let act = cast(&g, grave, aim);
        let mut wrong_zone = act.clone();
        if let Action::Cast { choices, .. } = &mut wrong_zone {
            choices.flashback = !grave;
        }
        assert!(g.clone().submit(A, wrong_zone).is_err());
        if aim.is_some() {
            let bad = match kind {
                "small" | "rescue" | "missile" | "mill" | "target_draw" => {
                    Target::Object(find(&g, B, BEAR))
                }
                "courage" => Target::Object(find(&g, B, BEAR)),
                "drain" | "burn" => Target::Object(find(&g, B, RELIC)),
                "lose" => Target::Player(A),
                _ => Target::Player(B),
            };
            assert!(g.clone().submit(A, cast(&g, grave, Some(bad))).is_err());
        }
        if matches!(
            kind,
            "drain" | "burn" | "missile" | "artifact_or_enchantment" | "bounce_permanent"
        ) {
            let mut alt = g.clone();
            let id = find(
                &alt,
                B,
                if matches!(kind, "burn" | "missile" | "drain") {
                    "Window Walker"
                } else {
                    RELIC
                },
            );
            alt.submit(A, cast(&alt, grave, Some(Target::Object(id))))
                .unwrap();
            resolve(&mut alt);
            if matches!(kind, "burn" | "missile" | "drain") {
                assert_eq!(
                    alt.obj(id)
                        .counters
                        .get(&CounterKind::loyalty())
                        .copied()
                        .unwrap_or(0),
                    5 - x
                );
            } else {
                assert!(!alt.battlefield.contains(&id));
            }
            destination(&alt, p, grave);
        }
        let paid = if grave && flash.ends_with(" PayLife<3>") {
            3
        } else {
            0
        };
        if paid > 0 {
            let mut short = g.clone();
            short.players[0].life = 2;
            assert!(short.submit(A, act.clone()).is_err());
            assert_eq!(short.player(A).life, 2);
            assert!(
                short.stack.is_empty() && short.battlefield.iter().all(|&id| !short.obj(id).tapped)
            );
        }
        if kind == "shrink" {
            let mut alt = g.clone();
            let id = find(&alt, B, BEAR);
            let orig = stats(&alt, id);
            alt.submit(A, cast(&alt, grave, Some(Target::Object(id))))
                .unwrap();
            resolve(&mut alt);
            assert_eq!(stats(&alt, id), [orig[0] + x, orig[1] + y, 0]);
            advance(&mut alt, |g| g.turn > 4);
            assert_eq!(stats(&alt, id), orig);
        }
        if matches!(kind, "card_life" | "yard_life" | "creature_life") {
            let mut changed = g.clone();
            let field = kind == "creature_life";
            let id = if field {
                find(&changed, A, "Limited Goblin")
            } else {
                yard(&changed, A, BEAR)
            };
            changed.submit(A, act.clone()).unwrap();
            changed.submit(A, Action::Pass).unwrap();
            changed
                .submit(
                    B,
                    Action::cast(
                        changed.player(B).hand[if field { 1 } else { 2 }],
                        vec![Target::Object(id)],
                    ),
                )
                .unwrap();
            resolve(&mut changed);
            resolve(&mut changed);
            assert_eq!(
                changed.player(A).life,
                20 + match kind {
                    "creature_life" => 0,
                    "yard_life" => 2,
                    _ => 4,
                }
            );
            destination(&changed, p, grave);
        }
        let before = g.clone();
        g.submit(A, act).unwrap();
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.player(A).life, before.player(A).life - paid);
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
        assert_eq!(counter.player(A).life, before.player(A).life - paid);
        if let Some(Target::Object(id)) = aim {
            let mut gone = g.clone();
            gone.submit(A, Action::Pass).unwrap();
            gone.submit(
                B,
                Action::cast(
                    gone.player(B).hand[if from_yard(kind) { 2 } else { 1 }],
                    vec![Target::Object(id)],
                ),
            )
            .unwrap();
            resolve(&mut gone);
            assert!(!gone.battlefield.contains(&id));
            resolve(&mut gone);
            destination(&gone, p, grave);
            assert_eq!(gone.player(A).life, before.player(A).life - paid);
            let owner = gone.player(gone.obj(id).owner);
            let moved = gone.obj(id).moved_to.unwrap();
            if from_yard(kind) {
                assert!(owner.exile.contains(&moved));
            } else {
                assert!(owner.graveyard.contains(&moved));
            }
        }
        resolve(&mut g);
        if kind == "loot" {
            let Decision::PickCards {
                player: A,
                options,
                min: 2,
                max: 2,
                purpose: mtg_engine::decision::Purpose::Discard,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), 4);
            assert!(g
                .clone()
                .submit(
                    A,
                    Action::PickCards {
                        cards: vec![options[0]]
                    }
                )
                .is_err());
            let cards = vec![options[0], options[3]];
            g.submit(
                A,
                Action::PickCards {
                    cards: cards.clone(),
                },
            )
            .unwrap();
            for id in cards {
                assert!(g.player(A).graveyard.contains(&g.obj(id).moved_to.unwrap()));
            }
        }
        destination(&g, p, grave);
        match kind {
            "burn" | "missile" | "lose" => assert_eq!(g.player(B).life, before.player(B).life - x),
            k if from_yard(k) => {
                let Some(Target::Object(id)) = aim else {
                    unreachable!()
                };
                yard_result(&mut g, &before, kind, id);
            }
            "gale" | "temblor" | "spray" => {
                for seat in [A, B] {
                    assert_eq!(g.player(seat).life, before.player(seat).life - y);
                    let flying = find(&before, seat, "Probe Snow");
                    let small = find(&before, seat, "Payment Goblin");
                    let large = find(&before, seat, "Window White");
                    assert_eq!(g.battlefield.contains(&flying), kind != "gale");
                    assert_eq!(g.battlefield.contains(&small), kind == "gale");
                    assert_eq!(g.obj(large).damage, if kind == "gale" { 0 } else { x });
                    assert!(g.player(seat).graveyard.contains(
                        &g.obj(if kind == "gale" { flying } else { small })
                            .moved_to
                            .unwrap()
                    ));
                }
            }
            "peace" | "rally_own" | "rally_attacking" => {
                assert_eq!(
                    stats(&g, find(&g, A, "Window White"))[0],
                    if kind == "rally_own" { 5 } else { 3 }
                );
            }
            "yard_life" | "card_life" | "creature_life" => assert_eq!(
                g.player(A).life,
                20 + match kind {
                    "creature_life" => 1,
                    "yard_life" => 4,
                    _ => 6,
                }
            ),
            "loot" | "rummage" => {
                assert_eq!(g.player(A).library.len(), 13);
                assert_eq!(g.player(A).hand.len(), 4 - x as usize);
                assert_eq!(g.player(A).life, 20 + y);
                assert_eq!(
                    g.player(A).graveyard.len(),
                    x as usize + usize::from(!grave)
                );
            }
            "drain" => {
                assert_eq!(g.player(A).life, 20 + y);
                assert_eq!(g.player(B).life, 20 - x);
            }
            "savagery" | "courage" => {
                let Some(Target::Object(id)) = aim else {
                    unreachable!()
                };
                let amount = if grave { y } else { x };
                let orig = stats(&before, id);
                let expected = [orig[0] + amount, orig[1] + amount, amount];
                assert_eq!(stats(&g, id), expected);
                assert_eq!(
                    g.characteristics(id)
                        .has(&mtg_engine::card::Keyword::Vigilance),
                    kind == "courage"
                );
                advance(&mut g, |s| s.turn > 4);
                assert_eq!(stats(&g, id), expected);
                assert!(!g
                    .characteristics(id)
                    .has(&mtg_engine::card::Keyword::Vigilance));
            }
            "target_draw" => {
                assert_eq!(g.player(B).hand.len(), 2 + x as usize);
                assert_eq!(g.player(B).library.len(), 15 - x as usize);
            }
            "draw" => {
                assert_eq!(g.player(A).hand.len(), x as usize);
                assert_eq!(g.player(A).library.len(), 15 - x as usize);
            }
            "mill" | "mill_both" => {
                assert_eq!(g.player(B).graveyard.len(), x as usize);
                assert_eq!(
                    g.player(A).library.len(),
                    if kind == "mill" { 15 } else { 15 - x as usize }
                );
            }
            _ => {
                let Some(Target::Object(id)) = aim else {
                    unreachable!()
                };
                let owner = g.obj(id).owner;
                if matches!(
                    kind,
                    "double" | "trample" | "ground" | "haste" | "buff" | "flying"
                ) {
                    let orig = stats(&before, id);
                    let kw = |state: &Game| format!("{:?}", state.card_view(id).keywords);
                    assert_eq!(
                        stats(&g, id),
                        [
                            if kind == "double" {
                                orig[0] * 2
                            } else {
                                orig[0] + x
                            },
                            orig[1] + y,
                            0
                        ]
                    );
                    match kind {
                        "trample" => assert!(kw(&g).contains("Trample")),
                        "haste" => assert!(kw(&g).contains("Haste")),
                        "ground" => {
                            assert!(kw(&before).contains("Flying") && !kw(&g).contains("Flying"))
                        }
                        "flying" => assert!(kw(&g).contains("Flying")),
                        _ => (),
                    }
                    advance(&mut g, |g| g.turn > 4);
                    assert_eq!(stats(&g, id), orig);
                    assert_eq!(kw(&g), kw(&before));
                } else {
                    let next = g.obj(id).moved_to.unwrap();
                    assert!(!g.battlefield.contains(&id));
                    match kind {
                        "top" => assert_eq!(g.player(owner).library.last(), Some(&next)),
                        "bounce" | "bounce_permanent" | "rescue" => {
                            assert!(g.player(owner).hand.contains(&next))
                        }
                        _ => assert!(g.player(owner).graveyard.contains(&next)),
                    }
                }
            }
        }
    }
}
