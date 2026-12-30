// Execute generated state assertions, never export the synthetic scripts to the game.
use mtg_engine::{
    card::CounterKind, scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target,
};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn find(g: &Game, n: &str, p: PlayerId) -> mtg_engine::ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n && g.obj(id).controller == p)
        .expect("absent permanent")
}
// Classify a cast trigger separately from an enter trigger. Each positive event must
// yield one stack item unless there is an explicit doubler. Five life is one event.
fn repeat(g: &mut Game, plan: &Value, case: &Value) {
    let source = find(g, plan["name"].as_str().unwrap(), A);
    let cards = g.player(A).hand.clone();
    assert_eq!(cards.len(), 3);
    for (i, id) in cards.into_iter().enumerate() {
        g.submit(A, Action::cast(id, vec![])).unwrap();
        let on_cast = plan["driver"] == "creature" || plan["driver"] == "noncreature";
        let hit = i != 1;
        assert_eq!(
            g.stack.len(),
            1 + usize::from(hit && on_cast),
            "cast trigger"
        );
        let follow = i == 0 && case["follow"] == true;
        let twice = case["twice"] == true && hit;
        for depth in (1..=1 + usize::from(hit) + usize::from(follow || twice)).rev() {
            for _ in 0..2 {
                assert!(matches!(g.pending(), Decision::Priority { .. }));
                let (p, a) = scenario::default_answer(g).unwrap();
                g.submit(p, a).unwrap();
            }
            if twice && depth == 3 && !matches!(g.pending(), Decision::Priority { .. }) {
                let (p, a) = scenario::default_answer(g).expect("trigger order");
                g.submit(p, a).unwrap();
            }
            assert_eq!(
                g.stack.len(),
                if follow && depth == 3 { 1 } else { depth - 1 },
                "event stack"
            );
        }
        let p = g.player(A);
        let counters = g
            .obj(source)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or_default();
        assert_eq!(
            json!([
                p.life,
                g.player(B).life,
                p.hand.len(),
                p.library.len(),
                counters
            ]),
            case["steps"][i],
            "intermediate state {i}"
        );
        assert!(
            g.battlefield.contains(&source) && matches!(g.pending(), Decision::Priority { .. })
        );
    }
}

pub fn check(db: &mut CardDb, plan: &Value, case: &Value) {
    let mut g = scenario::build(
        db,
        &serde_json::from_value(case["fixture"].clone()).unwrap(),
    )
    .unwrap();
    if plan["driver"].is_string() {
        return repeat(&mut g, plan, case);
    }
    if let Some(steps) = plan["program"].as_array() {
        let expected = case["steps"].as_array().unwrap();
        assert!(!steps.is_empty() && steps.len() == expected.len());
        for (step, expect) in steps.iter().zip(expected) {
            let mut entry = step.clone();
            entry["script"] = plan["script"].clone();
            g = execute(db, &entry, expect, g);
            if plan["body"] == true && plan["pair"] != true {
                let id = find(&g, plan["name"].as_str().unwrap(), A);
                let state = g.characteristics(id);
                for keyword in plan["keywords"].as_array().unwrap() {
                    assert!(
                        state
                            .keywords
                            .iter()
                            .any(|k| format!("{k:?}") == keyword.as_str().unwrap()),
                        "missing keyword {keyword}"
                    );
                }
            }
        }
    } else {
        execute(db, plan, case, g);
    }
}

fn execute(db: &mut CardDb, plan: &Value, case: &Value, mut g: Game) -> Game {
    let name = plan["name"].as_str().unwrap();
    let mine = find(&g, "Gigantosaurus", A);
    let foe = find(&g, "Gigantosaurus", B);
    if case["duringAttack"] == true {
        let spell = g.player(A).hand[0];
        let mut early = g.clone();
        early.submit(B, Action::Pass).unwrap();
        assert!(early.submit(A, Action::cast(spell, vec![])).is_err());
        for _ in 0..32 {
            if let Decision::DeclareAttackers { player: B, .. } = g.pending() {
                g.submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(foe, Target::Player(A))],
                    },
                )
                .unwrap();
                g.submit(B, Action::Pass).unwrap();
                break;
            }
            let (player, a) = scenario::default_answer(&g).unwrap();
            g.submit(player, a).unwrap();
        }
        assert!(g.obj(foe).tapped);
    }
    let object = &case["object"];
    let side = if case["target"] == "foe" { B } else { A };
    let target = if let Some(title) = object["title"].as_str() {
        Some(Target::Object(find(&g, title, side)))
    } else {
        match case["target"].as_str().unwrap() {
            "none" => None,
            "mine" => Some(Target::Object(mine)),
            "foe" => Some(Target::Object(foe)),
            "A" => Some(Target::Player(A)),
            "B" => Some(Target::Player(B)),
            _ => unreachable!(),
        }
    };
    let activated = plan["activation"] == true;
    let triggered = plan["body"] == true && !activated && plan["plain"] != true;
    if let Some(key) = case["preTap"].as_str() {
        let id = match key {
            "mine" => mine,
            "foe" => foe,
            "target" => match target.unwrap() {
                Target::Object(id) => id,
                _ => panic!("expected permanent"),
            },
            _ => unreachable!(),
        };
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    let source = if activated {
        find(&g, name, A)
    } else {
        g.player(A).hand[0]
    };
    let targets = if triggered {
        vec![]
    } else {
        target.into_iter().collect::<Vec<_>>()
    };
    let act = if activated {
        g.legal_actions_of_card(A, source)
            .into_iter()
            .find(|a| {
                matches!(a,Action::Activate{index,choices,..}
            if *index as u64==plan["actionIndex"].as_u64().unwrap_or_default() && choices.targets.iter().flatten().copied().eq(targets.iter().copied()))
            })
            .expect("activation unavailable")
    } else {
        let mut cast = Action::cast(source, targets.clone());
        if let Action::Cast { choices, .. } = &mut cast {
            choices.x = case["x"].as_u64().unwrap() as u32;
            choices.additional = case["chooseExtra"].as_u64().unwrap_or_default() as usize;
        }
        if let Some(name) = case["threshold"].as_str() {
            let mut below = case["fixture"].clone();
            let board = below["players"][0]["battlefield"].as_array_mut().unwrap();
            assert_eq!(board.pop().unwrap(), name);
            let empty = scenario::build(db, &serde_json::from_value(below).unwrap()).unwrap();
            assert!(!empty
                .legal_actions_of_card(A, empty.player(A).hand[0])
                .iter()
                .any(|a| matches!(a, Action::Cast { .. })));
        }
        if case["payAll"] == true {
            let mut selected = vec![];
            for slot in 0..2 {
                if let Some((pool, n)) = g.cost_pick_pool(A, &cast, slot) {
                    assert_eq!(pool.len(), n, "expected all eligible resources");
                    selected.push(pool);
                }
            }
            if let Action::Cast { choices, .. } = &mut cast {
                choices.cost_picks = selected;
            }
        }
        if case["payObject"].is_string() || case["payGrave"].is_number() {
            let ids = if let Some(title) = case["payObject"].as_str() {
                vec![find(&g, title, A)]
            } else {
                g.player(A).graveyard.clone()
            };
            let (options, required) = g.cost_pick_pool(A, &cast, 0).expect("cost pool");
            assert!(ids.len() == required && ids.iter().all(|id| options.contains(id)));
            assert!(g.clone().submit(A, cast.clone()).is_err());
            if let Action::Cast { choices, .. } = &mut cast {
                choices.cost_picks = vec![ids];
            }
        }
        if let Some(title) = case["discardExtra"].as_str() {
            let id = g.player(A).hand[1];
            assert_eq!(g.obj(id).card.name, title);
            assert!(
                g.clone().submit(A, cast.clone()).is_err(),
                "discard omitted"
            );
            if let Action::Cast { choices, .. } = &mut cast {
                choices.cost_picks = vec![vec![id]];
            }
        }
        if case["checkMinimum"] == true {
            let mut short = g.clone();
            let land = short
                .battlefield
                .iter()
                .copied()
                .find(|&id| {
                    short.obj(id).controller == A
                        && matches!(
                            short.obj(id).card.name.as_str(),
                            "Plains" | "Mountain" | "Forest" | "Swamp" | "Island"
                        )
                })
                .unwrap();
            std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
            assert!(
                short.submit(A, cast.clone()).is_err(),
                "cast with one mana missing"
            );
        }
        if let Some(item) = case["paidCard"].as_str() {
            let discard = plan["payment"].as_str().unwrap().starts_with("Discard");
            let id = if discard {
                g.player(A).hand[1]
            } else {
                find(&g, item, A)
            };
            assert!(g.clone().submit(A, cast.clone()).is_err(), "cost omitted");
            if let Action::Cast { choices, .. } = &mut cast {
                choices.cost_picks = vec![vec![id]];
            }
            let mut bad = cast.clone();
            if let Action::Cast { choices, .. } = &mut bad {
                choices.cost_picks = vec![vec![foe]];
            }
            assert!(
                g.clone().submit(A, bad).is_err(),
                "paid with opponent's creature"
            );
            let mut missing = case["fixture"].clone();
            let zone = if discard { "hand" } else { "battlefield" };
            missing["players"][0][zone]
                .as_array_mut()
                .unwrap()
                .retain(|v| v != item);
            let payment = plan["payment"].as_str().unwrap();
            if discard || payment.starts_with("Sac<1/Artifact") || payment == "Sac<1/Creature>" {
                if payment.contains("Creature") {
                    missing["players"][0]["battlefield"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|v| v != "Gigantosaurus");
                }
                let empty = scenario::build(db, &serde_json::from_value(missing).unwrap()).unwrap();
                let spell = empty.player(A).hand[0];
                assert!(
                    !empty
                        .legal_actions_of_card(A, spell)
                        .iter()
                        .any(|a| matches!(a, Action::Cast { .. })),
                    "resource missing"
                );
            }
        }
        if plan["metric"] == "paid" {
            let mut above = cast.clone();
            if let Action::Cast { choices, .. } = &mut above {
                choices.x += 1;
            }
            if let Some(title) = case["convokeCreature"].as_str() {
                let mut more = above.clone();
                if let Action::Cast { choices, .. } = &mut more {
                    choices.x += 1;
                }
                assert!(
                    g.clone().submit(A, more).is_err(),
                    "convoke overpayment allowed"
                );
                let mut extra = g.clone();
                let creature = find(&extra, title, A);
                extra
                    .submit(A, above.clone())
                    .expect("unused convoke capacity");
                assert!(extra.obj(creature).tapped);
                std::sync::Arc::make_mut(&mut g.objects[creature.0 as usize]).tapped = true;
                assert!(g.clone().submit(A, above).is_err(), "tapped convoke");
                std::sync::Arc::make_mut(&mut g.objects[creature.0 as usize]).tapped = false;
            } else {
                assert!(g.clone().submit(A, above).is_err(), "overpayment allowed");
            }
        }
        if !targets.is_empty() {
            let mut omitted = cast.clone();
            if let Action::Cast { choices, .. } = &mut omitted {
                choices.targets.clear();
            }
            assert!(
                g.clone().submit(A, omitted).is_err(),
                "missing target accepted"
            );
        }
        cast
    };
    let invalid = if let Some(title) = object["invalid"].as_str() {
        Some(Target::Object(find(&g, title, B)))
    } else {
        match plan["target"].as_str().unwrap() {
            "ally" => Some(Target::Object(foe)),
            "foe" => Some(Target::Object(mine)),
            "enemy" => Some(Target::Player(A)),
            "player" => Some(Target::Object(mine)),
            "body" => Some(Target::Player(B)),
            _ => None,
        }
    };
    if !triggered {
        if let Some(bad) = invalid {
            let mut invalid_act = act.clone();
            match &mut invalid_act {
                Action::Cast { choices, .. } | Action::Activate { choices, .. } => {
                    choices.targets[0][0] = bad
                }
                _ => unreachable!(),
            }
            assert!(
                g.clone().submit(A, invalid_act).is_err(),
                "illegal target accepted"
            );
        }
    }
    let life = g.player(A).life;
    g.submit(A, act).expect("submit");
    if let Some(amount) = case["payExtra"].as_i64() {
        assert_eq!(life as i64 - g.player(A).life as i64, amount);
    }
    if let Some(title) = case["discardExtra"].as_str() {
        assert!(g
            .player(A)
            .graveyard
            .iter()
            .any(|&id| g.obj(id).card.name == title));
    }
    assert_eq!(
        g.stack.len(),
        case["depth"].as_u64().unwrap_or(1) as usize,
        "action stack"
    );
    if case["payAll"] == true {
        assert!(
            g.player(A).hand.is_empty()
                && g.battlefield.iter().all(|&id| g.obj(id).controller != A)
        );
    }
    if case["minusPrice"] == true {
        let obj = find(&g, "Vampire Noble", A);
        assert_eq!(
            g.obj(obj).counters.get(&CounterKind::M1M1).copied(),
            Some(1)
        );
    } else if let Some(title) = case["payObject"].as_str() {
        let dst = if case["exilePrice"] == true {
            &g.player(A).exile
        } else {
            &g.player(A).graveyard
        };
        assert!(dst.iter().any(|&id| g.obj(id).card.name == title));
    }
    if let Some(n) = case["payGrave"].as_u64() {
        assert_eq!(g.player(A).exile.len(), n as usize);
    }
    if let Some(item) = case["paidCard"].as_str() {
        assert!(
            g.player(A)
                .graveyard
                .iter()
                .any(|&id| g.obj(id).card.name == item),
            "cost not paid before resolution"
        );
    }
    let mut trigger = false;
    let mut answered = false;
    for _ in 0..48 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        match g.pending() {
            Decision::PickTargets {
                player, options, ..
            } if triggered => {
                let t = target.expect("unexpected target");
                assert_eq!(player, A);
                assert!(options.contains(&t));
                assert!(!invalid.is_some_and(|b| options.contains(&b)));
                g.submit(A, Action::PickTargets { targets: vec![t] })
                    .unwrap();
            }
            Decision::Priority { .. } => {
                let (p, a) = scenario::default_answer(&g).unwrap();
                g.submit(p, a).unwrap();
            }
            Decision::PickTargets {
                player: A, options, ..
            } if case["followTarget"] == true => {
                assert!(options.contains(&Target::Player(B)));
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![Target::Player(B)],
                    },
                )
                .unwrap();
                answered = true;
            }
            Decision::PickOptions {
                player: A,
                purpose,
                options,
                ..
            } if case["order"] == true && format!("{purpose:?}") == "TriggerOrder" => {
                let mut picks: Vec<_> = (0..options.len()).collect();
                assert_eq!(picks.len(), 2);
                if case["reverse"] == true {
                    picks.reverse();
                }
                g.submit(A, Action::PickOptions { picks }).unwrap();
                answered = true;
            }
            Decision::PickOptions {
                player: A, purpose, ..
            } if case["optional"].is_boolean() && format!("{purpose:?}") == "Optional" => {
                g.submit(A, Action::yes(case["optional"] == true)).unwrap();
                answered = true;
            }
            Decision::PickCards {
                player: A,
                purpose,
                min: 0,
                ..
            } if case["cipher"] == true && format!("{purpose:?}") == "Cipher" => {
                g.submit(A, Action::PickCards { cards: vec![] }).unwrap();
                answered = true;
            }
            Decision::PickTargets {
                player: A,
                purpose,
                options,
                ..
            } if case["retarget"] == true && format!("{purpose:?}") == "NewTargets" => {
                assert!(options.contains(&Target::Object(foe)));
                g.submit(
                    A,
                    Action::PickTargets {
                        targets: vec![Target::Object(foe)],
                    },
                )
                .unwrap();
                answered = true;
            }
            other => panic!("additional interaction required: {other:?}"),
        }
        if triggered
            && g.battlefield.iter().any(|&i| g.obj(i).card.name == name)
            && !g.stack.is_empty()
        {
            trigger = true;
        }
    }
    for field in ["optional", "order", "followTarget", "cipher", "retarget"] {
        assert!(
            answered || case[field].is_null(),
            "missing decision {field}"
        );
    }
    if case["poison"].is_array() {
        assert_eq!(json!([g.poison(A), g.poison(B)]), case["poison"]);
    }
    assert!(!triggered || trigger, "ETB trigger missing");
    assert!(
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
        "resolution stalled"
    );
    for (i, p) in [A, B].into_iter().enumerate() {
        let s = g.player(p);
        assert_eq!(
            json!([
                s.life,
                s.hand.len(),
                s.library.len(),
                s.graveyard.len(),
                s.exile.len()
            ]),
            case["players"][i],
            "player {i}"
        );
    }
    if let Some(title) = object["title"].as_str() {
        let owner = g.player(side);
        let ids = match object["zone"].as_str().unwrap() {
            "Graveyard" => &owner.graveyard,
            "Hand" => &owner.hand,
            "Exile" => &owner.exile,
            "Battlefield" => &g.battlefield,
            _ => unreachable!(),
        };
        let id = *ids
            .iter()
            .find(|&&id| g.obj(id).owner == side && g.obj(id).card.name == title)
            .expect("target destination");
        if object["zone"] == "Battlefield" {
            assert_eq!(json!(g.obj(id).tapped), object["tapped"]);
        }
    }
    if let Some(key) = case["created"]["key"].as_str() {
        let expected = &case["created"];
        let seat = if expected["seat"] == 1 { B } else { A };
        let template = mtgb_sa::token_specs().find(|t| t.key == key).unwrap();
        let title = template
            .script
            .lines()
            .next()
            .unwrap()
            .strip_prefix("Name:")
            .unwrap();
        let made: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| g.obj(id).token)
            .collect();
        assert_eq!(json!(made.len()), expected["n"], "token count");
        for id in made {
            let o = g.obj(id);
            assert_eq!(
                (o.controller, o.owner, o.card.name.as_str()),
                (seat, seat, title)
            );
            assert_eq!(json!(o.tapped), expected["tapped"]);
            if key == "c_a_treasure_sac" {
                assert!(o.card.types.has(mtg_engine::card::CardType::Artifact));
                let mut ready = g.clone();
                if seat != A {
                    let (who, a) = scenario::default_answer(&ready).unwrap();
                    ready.submit(who, a).unwrap();
                }
                let actions = ready.legal_mana_actions(seat, &|i| i == id);
                if o.tapped {
                    assert!(actions.is_empty());
                    continue;
                }
                let mut outcomes = std::collections::HashSet::new();
                let mut granted = 0;
                for action in actions {
                    let mut copy = ready.clone();
                    copy.submit(seat, action).unwrap();
                    if case["grantedMana"] == true && copy.battlefield.contains(&id) {
                        assert!(copy.obj(id).tapped && copy.stack.is_empty());
                        granted += 1;
                        continue;
                    }
                    if case["sacrificeFlying"] == true {
                        assert_eq!(copy.stack.len(), 1);
                        for _ in 0..2 {
                            let (p, a) = scenario::default_answer(&copy).unwrap();
                            copy.submit(p, a).unwrap();
                        }
                        assert!(copy
                            .characteristics(find(&copy, name, A))
                            .keywords
                            .iter()
                            .any(|k| format!("{k:?}") == "Flying"));
                    }
                    assert!(!copy.battlefield.contains(&id) && copy.stack.is_empty());
                    let mut delta = copy.player(seat).pool.counts();
                    for (d, v) in delta.iter_mut().zip(g.player(seat).pool.counts()) {
                        *d -= v;
                    }
                    assert_eq!(delta.iter().sum::<u32>(), 1);
                    outcomes.insert(delta);
                }
                assert_eq!(outcomes.len(), 5);
                assert_eq!(granted, if case["grantedMana"] == true { 5 } else { 0 });
            } else {
                let mut fields = key.split('_').skip(1);
                let v = g.card_view(id);
                assert!(g.is_creature(id));
                let modified = &expected["modified"];
                if modified.is_object() {
                    assert_eq!(
                        json!([v.power, v.toughness]),
                        modified["pt"],
                        "adjusted token stats"
                    );
                } else {
                    assert_eq!(
                        (v.power, v.toughness),
                        (
                            fields.next().unwrap().parse().ok(),
                            fields.next().unwrap().parse().ok()
                        )
                    );
                }
                for kw in ["Flying", "Vigilance", "Haste"] {
                    assert_eq!(
                        g.characteristics(id)
                            .keywords
                            .iter()
                            .any(|k| format!("{k:?}") == kw),
                        if modified.is_object() {
                            modified["keys"].as_array().unwrap().iter().any(|k| k == kw)
                        } else {
                            key.ends_with(&kw.to_lowercase())
                        }
                    );
                }
            }
        }
    }
    let mut survivors = vec![];
    for (key, v) in case["pieces"].as_object().unwrap() {
        let side = if key == "foe" { B } else { A };
        let owner = g.player(side);
        let title = if key == "source" {
            name
        } else {
            "Gigantosaurus"
        };
        let zone = v["zone"].as_str().unwrap();
        let ids = match zone {
            "Graveyard" => &owner.graveyard,
            "Hand" => &owner.hand,
            "Exile" => &owner.exile,
            "Battlefield" => &g.battlefield,
            _ => unreachable!(),
        };
        let id = *ids
            .iter()
            .find(|&&i| g.obj(i).card.name == title && g.obj(i).owner == side)
            .expect("zone mismatch");
        if zone != "Battlefield" {
            continue;
        }
        let view = g.card_view(id);
        if key == "source" && case["notCreature"] == true {
            assert!(!g.is_creature(id));
        }
        assert_eq!(json!([view.power, view.toughness]), v["pt"], "size {key}");
        assert_eq!(json!(g.obj(id).damage), v["damage"], "damage");
        assert_eq!(json!(g.obj(id).tapped), v["tapped"], "tapped");
        let counters = g
            .obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or_default();
        assert_eq!(json!(counters), v["counters"], "counters");
        if v["minus"].is_number() {
            assert_eq!(
                json!(g.obj(id).counters.get(&CounterKind::M1M1)),
                v["minus"]
            );
        }
        for word in v["keys"].as_object().unwrap().keys() {
            assert!(
                g.characteristics(id)
                    .keywords
                    .iter()
                    .any(|k| format!("{k:?}") == *word),
                "keyword {word}"
            );
        }
        survivors.push((id, v, key == "source"));
    }
    if plan["mode"] == "original"
        && plan["ops"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["op"] == "PumpAll")
    {
        // Effects that change characteristics only lock in creatures present at resolution.
        let late = g.create_card(A, db.get("Memnite").unwrap(), mtg_engine::Zone::Hand);
        g.submit(A, Action::cast(late, vec![])).unwrap();
        for _ in 0..2 {
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        let view = g.card_view(find(&g, "Memnite", A));
        assert_eq!((view.power, view.toughness), (Some(1), Some(1)));
    }
    if case["expiry"] == true {
        for _ in 0..100 {
            if g.active == B && g.step == Step::Main1 {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        assert!(g.active == B && g.step == Step::Main1, "cleanup stalled");
        for (id, v, source) in survivors {
            if source && case["returnEnd"] == true {
                assert!(!g.battlefield.contains(&id));
                assert!(g
                    .player(A)
                    .hand
                    .iter()
                    .any(|&card| g.obj(card).card.name == name));
                continue;
            }
            assert!(g.battlefield.contains(&id));
            let view = g.card_view(id);
            assert_eq!(json!([view.power, view.toughness]), v["end"], "expiry");
            for word in v["keys"].as_object().unwrap().keys() {
                let intrinsic = source
                    && plan["script"].as_str().is_some_and(|s| {
                        s.lines()
                            .any(|line| line.strip_prefix("K:") == Some(word.as_str()))
                    });
                assert_eq!(
                    g.characteristics(id)
                        .keywords
                        .iter()
                        .any(|k| format!("{k:?}") == *word),
                    intrinsic,
                    "expiry {word}"
                );
            }
        }
    }
    g
}
