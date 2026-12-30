//! Native entry, departure and follow-up checks for zone change triggers.
use crate::practice;
use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Target};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const CROW: &str = "Storm Crow";
const BEAR: &str = "Runeclaw Bear";
// The AI can choose a different legal play in a multi-card setup.
// Exercise its proposed action on a copy before driving the specific branch.
fn checked_bot(g: &Game) -> Action {
    let action = practice::bot(g, A);
    let mut probe = g.clone();
    probe
        .submit(A, action.clone())
        .expect("AI action was rejected");
    action
}
fn find(g: &Game, title: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == title)
        .unwrap_or_else(|| panic!("missing {title}"))
}
fn settle(g: &mut Game, entered: ObjectId, mut target: Option<&str>) -> bool {
    let mut trigger = false;
    for _ in 0..64 {
        trigger |= g.stack.iter().any(|x| x.source == entered);
        if matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() {
            assert_eq!(target, None);
            return trigger;
        }
        let p = g.pending().player().unwrap();

        let act = match g.pending() {
            Decision::PickCards {
                purpose: mtg_engine::decision::Purpose::Discard,
                min: 0,
                max: 1,
                options,
                ..
            } if !options.is_empty() => Action::PickCards {
                cards: vec![options[0]],
            },
            Decision::PickTargets {
                purpose: mtg_engine::decision::Purpose::Proliferate,
                options,
                ..
            } => {
                let t = Target::Object(find(g, CROW));
                assert!(options.contains(&t));
                Action::PickTargets { targets: vec![t] }
            }
            Decision::Priority { .. } => Action::Pass,
            Decision::PickTargets { options, .. } if target.is_some() => {
                let title = target.take().unwrap();
                let selected = options
                    .iter()
                    .find(|t| match t {
                        Target::Object(id) => g.obj(*id).card.name == title,
                        Target::Player(p) => title == "opponent" && *p == B,
                    })
                    .expect("no legal option");
                Action::PickTargets {
                    targets: vec![*selected],
                }
            }
            _ => practice::bot(g, p),
        };
        g.check_action(p, &act).unwrap();
        g.submit(p, act).unwrap();
    }
    panic!("did not recover priority");
}
fn spell(g: &mut Game, p: PlayerId, title: &str, target: Option<ObjectId>, choice: Option<&str>) {
    if g.pending().player() != Some(p) {
        let who = g.pending().player().unwrap();
        g.submit(who, Action::Pass).unwrap();
    }
    let card = *g
        .player(p)
        .hand
        .iter()
        .find(|&&i| g.obj(i).card.name == title)
        .unwrap();
    let action = Action::cast(card, target.into_iter().map(Target::Object).collect());
    g.submit(p, action).unwrap();
    settle(g, card, choice);
}
pub(super) fn check(mut g: Game, row: &Value) {
    let a = A;
    let b = B;
    let n = row["name"].as_str().unwrap();
    let e = &row["expect"];
    if row.get("scenario").is_some() {
        additional(g, row);
        return;
    }
    let source = g.player(a).hand[0];
    assert_eq!(g.obj(source).card.name, n);
    let original = g.clone();
    let bot = checked_bot(&g);
    g.check_action(a, &bot).unwrap();
    let cast = if (row["follow"] == "equip" || row["extra"] == true)
        && !matches!(bot,Action::Cast{card,..}if card==source)
    {
        Action::cast(source, vec![])
    } else {
        bot
    };

    assert!(
        matches!(cast,Action::Cast{card,..} if card==source),
        "{cast:?}"
    );
    let initial = g.battlefield.clone();
    let mut poor = g.clone();
    for id in poor.battlefield.clone() {
        if poor.obj(id).controller == a {
            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
        }
    }
    assert!(poor.submit(a, cast.clone()).is_err(), "no mana");
    g.submit(a, cast).unwrap();
    assert_eq!(g.stack.len(), 1);
    for _ in 0..2 {
        let p = g.pending().player().unwrap();
        g.submit(p, Action::Pass).unwrap();
    }
    let entered = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect("missing source");

    let bear = "Runeclaw Bear";
    let crow = "Storm Crow";
    let target = e
        .get("returned")
        .or_else(|| e.get("reanimate"))
        .and_then(Value::as_str)
        .unwrap_or(bear);
    let target = if row["manual"] == true {
        Some(target)
    } else {
        None
    };
    assert!(settle(&mut g, entered, target), "missing ETB trigger");
    assert!(g.battlefield.contains(&entered));
    let us = g.player(a);
    let them = g.player(b);
    let name = |id| g.obj(id).card.name.as_str();
    let field = |n: &str| *g.battlefield.iter().find(|&&id| name(id) == n).unwrap();
    let pt = |id| {
        let c = g.card_view(id);
        json!([c.power, c.toughness])
    };

    assert_eq!(
        json!([us.life, them.life]),
        e.get("life").cloned().unwrap_or(json!([30, 30]))
    );
    for (k, x) in e.as_object().unwrap() {
        match k.as_str() {
            "life" | "opp" | "both" => (),
            "dest" => {
                let target = e["opp"].as_str().unwrap_or(bear);
                let zone = match x.as_str().unwrap() {
                    "graveyard" => &them.graveyard,
                    "hand" => &them.hand,
                    "exile" => &them.exile,
                    _ => panic!(),
                };
                assert!(!g.battlefield.iter().any(|&i| name(i) == target));
                assert_eq!(
                    zone.iter().filter(|&&i| name(i) == target).count(),
                    if x == "hand" { 2 } else { 1 },
                    "destination"
                );
            }
            "tap" => assert!(g.obj(field(bear)).tapped),
            "steal" => assert_eq!(g.obj(field(bear)).controller, a),
            "tapped" => assert!(g.obj(entered).tapped),
            "damage" => assert_eq!(json!(g.obj(entered).damage), *x),
            "crow" => assert_eq!(pt(field(crow)), *x),
            "crow_dead" => assert!(us.graveyard.iter().any(|&i| name(i) == crow)),
            "pt" => assert_eq!(pt(entered), *x),
            "lib" => assert_eq!(json!(us.library.len()), *x),
            "hand" => assert_eq!(
                json!(us.hand.iter().map(|&i| name(i)).collect::<Vec<_>>()),
                *x
            ),
            "mill" => assert_eq!(
                json!(us
                    .graveyard
                    .iter()
                    .filter(|&&i| name(i) == "Island")
                    .count()),
                *x
            ),
            "oppmill" => {
                assert_eq!(them.library.len(), 18);
                assert_eq!(
                    json!(them
                        .graveyard
                        .iter()
                        .filter(|&&i| name(i) == "Forest")
                        .count()),
                    *x
                );
            }
            "land" => assert_eq!(
                json!(g
                    .battlefield
                    .iter()
                    .filter(|&&i| !initial.contains(&i)
                        && name(i) == row["fixture"]["players"][0]["library"][0]
                        && g.obj(i).tapped
                        && g.obj(i).controller == a)
                    .count()),
                *x
            ),
            "returned" | "reanimate" => {
                assert_eq!(
                    us.graveyard.iter().filter(|&&i| name(i) == x).count(),
                    usize::from(n == "Elder Owyn Lyons")
                );
                if k == "returned" {
                    assert_eq!(us.hand.len(), original.player(A).hand.len());
                    assert!(us.hand.iter().any(|&i| name(i) == x));
                } else {
                    let target = x.as_str().unwrap();
                    assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&i| name(i) == target && g.obj(i).controller == a)
                            .count(),
                        1 + row["fixture"]["players"][0]["battlefield"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter(|v| *v == x)
                            .count()
                    );
                }
            }
            "discard" => {
                assert_eq!(them.hand.len(), usize::from(k == "hide"));
                assert_eq!(json!(them.graveyard.len() - 1), *x);
            }
            "hide" => {
                assert_eq!(them.hand.len(), usize::from(k == "hide"));
                assert_eq!(them.exile.len(), 1);
                assert_eq!(name(them.exile[0]), bear);
            }
            "token" => {
                for p in [a, b] {
                    let ids: Vec<_> = g
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&i| {
                            name(i).contains(x[0].as_str().unwrap())
                                && name(i).contains("Token")
                                && g.obj(i).controller == p
                        })
                        .collect();
                    assert_eq!(
                        json!(ids.len()),
                        if p == a || e["both"] == true {
                            x[3].clone()
                        } else {
                            json!(0)
                        }
                    );
                    for i in ids {
                        assert_eq!(pt(i), json!([x[1], x[2]]));
                    }
                }
            }
            _ => panic!("unknown field"),
        }
    }

    match row["follow"].as_str().unwrap() {
        "entry" => {}
        "equip" | "crew" => {
            let crew = row["follow"] == "crew";
            let id = find(
                &g,
                if crew {
                    "Rumbling Baloth"
                } else {
                    "Fugitive Wizard"
                },
            );
            let mut act = g
                .legal_actions_of_card(A, entered)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("missing activation");
            if let Action::Activate { choices, .. } = &mut act {
                if crew {
                    choices.tap = vec![id];
                } else {
                    choices.targets = vec![vec![Target::Object(id)]];
                }
            }
            g.submit(A, act).unwrap();
            settle(&mut g, entered, None);
            if crew {
                assert!(g.obj(id).tapped && g.is_creature(entered));
            } else {
                assert_eq!(g.card_view(id).power, Some(2));
            }
        }
        "historic" => {
            spell(&mut g, A, "Bone Saw", None, None);
            assert_eq!(g.card_view(entered).power, Some(4));
        }
        "death" | "leave" | "artifact" | "crow" => {
            let victim = if row["follow"] == "crow" {
                find(&g, CROW)
            } else {
                entered
            };
            let removal = match row["follow"].as_str().unwrap() {
                "artifact" => "Disenchant",
                "leave" => "Unsummon",
                _ => "Murder",
            };
            spell(&mut g, B, removal, Some(victim), row["second"].as_str());
            assert!(!g.battlefield.contains(&victim));
            let us = g.player(A);
            let them = g.player(B);
            let hand = |title: &str| {
                us.hand
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == title)
                    .count()
            };
            let tokens = |kind: &str| {
                g.battlefield
                    .iter()
                    .filter(|&&i| {
                        g.obj(i).card.name.contains(kind) && g.obj(i).card.name.contains("Token")
                    })
                    .count()
            };
            match n {
                "Brain Maggot" | "Deep-Cavern Bat" | "Mesmeric Fiend" | "Tidehollow Sculler" => {
                    assert!(
                        them.exile.is_empty()
                            && them.hand.iter().any(|&id| g.obj(id).card.name == BEAR)
                    )
                }
                "Spine of Ish Sah" => assert_eq!(hand(n), 1),
                "Mycosynth Wellspring" => assert_eq!(hand("Island"), 2),
                "Forestfolk" => assert_eq!(hand("Plains"), 1),
                "Circle of the Land Druid" | "Solemn Simulacrum" => assert_eq!(hand("Island"), 1),
                "Jet, Freedom Fighter" => assert_eq!(g.card_view(find(&g, CROW)).power, Some(2)),
                "Abzan Ascendancy" => assert_eq!(tokens("Spirit"), 1),
                "Apex Witchstalker" => assert_eq!(us.life, 34),
                "Elder Owyn Lyons" => assert_eq!(hand("Bone Saw"), 2),
                "Mogg War Marshal" => assert_eq!(tokens("Goblin"), 2),
                "Sanguine Evangelist" => assert_eq!(tokens("Bat"), 2),
                "Voracious Vermin" => assert_eq!(g.card_view(entered).power, Some(3)),
                "Geralf's Messenger" => {
                    assert_eq!(g.card_view(find(&g, n)).power, Some(4));
                    assert_eq!(them.life, 26);
                }
                _ => {
                    let restored = find(&g, e["opp"].as_str().unwrap_or(BEAR));
                    assert_eq!(g.obj(restored).controller, B);
                    assert!(them.exile.is_empty());
                }
            }
        }
        f => panic!("unknown followup {f}"),
    }

    match n {
        "Didact Echo" | "Spineseeker Centipede" | "Temporal Conqueror" => {
            // Keep the primary cast and rerun the opposite side of its graveyard predicate.
            let mut spec = row["fixture"].clone();
            let pilot = &mut spec["players"][0];
            if n == "Temporal Conqueror" {
                assert!(!g
                    .battlefield
                    .iter()
                    .any(|&i| g.obj(i).card.name == "Treasure Token"));
                pilot["library"] = json!(vec!["Holy Day"; 20]);
            } else {
                let key = if n == "Didact Echo" {
                    mtg_engine::card::Keyword::Flying
                } else {
                    mtg_engine::card::Keyword::Vigilance
                };
                assert!(!g.card_view(entered).keywords.contains(&key));
                pilot["graveyard"] = json!([
                    "Island",
                    "Runeclaw Bear",
                    "Bone Saw",
                    "Storm Crow",
                    "Holy Day"
                ]);
            }
            let mut db = practice::catalog_db(&[]);
            let mut alt =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(spec).unwrap())
                    .unwrap();
            let cast = checked_bot(&alt);
            assert!(matches!(cast,Action::Cast{card,..} if card==alt.player(A).hand[0]));
            alt.submit(A, cast).unwrap();
            for _ in 0..2 {
                let p = alt.pending().player().unwrap();
                alt.submit(p, Action::Pass).unwrap();
            }
            let id = find(&alt, n);
            assert!(settle(&mut alt, id, None));
            match n {
                "Temporal Conqueror" => {
                    assert_eq!(alt.player(A).library.len(), 17);
                    assert_eq!(alt.player(A).graveyard.len(), 5);
                    assert!(alt.player(A).hand.is_empty());
                    let treasure = find(&alt, "Treasure Token");
                    assert!(alt.obj(treasure).token && alt.obj(treasure).controller == A);
                }
                "Didact Echo" => assert!(alt
                    .card_view(id)
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Flying)),
                _ => {
                    let view = alt.card_view(id);
                    assert_eq!((view.power, view.toughness), (Some(3), Some(3)));
                    assert!(view
                        .keywords
                        .contains(&mtg_engine::card::Keyword::Vigilance));
                }
            }
        }
        "Dress Down" => {
            next(&mut g, A, Step::End, None);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&i| g.obj(i).card.name == n));
        }
        "Lossarnach Captain" => {
            turn(&mut g);
            assert!(g
                .battlefield
                .iter()
                .any(|&i| g.obj(i).card.name.contains("Soldier Token")));
        }
        "Ascendant Dustspeaker" => {
            next(&mut g, A, Step::BeginCombat, Some("Fugitive Wizard"));
            assert_eq!(g.player(A).exile.len(), 1);
        }
        "Elephant-Mandrill" => {
            next(&mut g, A, Step::BeginCombat, None);
            assert_eq!(g.card_view(entered).power, Some(4));
        }
        "Black Widow, Daring Operative" => {
            turn(&mut g);
            attack(&mut g, entered);
            assert_eq!(g.player(B).life, 26);
        }
        "HYDRA Infiltration" => {
            let id = find(&g, CROW);
            attack(&mut g, id);
            assert_eq!((g.player(A).life, g.player(B).life), (31, 28));
        }
        "Skysovereign, Consul Flagship" | "Lumbering Worldwagon" => {
            turn(&mut g);
            let id = find(&g, "Rumbling Baloth");
            let mut act = g
                .legal_actions_of_card(A, entered)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            if let Action::Activate { choices, .. } = &mut act {
                choices.tap = vec![id];
            }
            g.submit(A, act).unwrap();
            settle(&mut g, entered, None);
            attack(&mut g, entered);
            if n == "Lumbering Worldwagon" {
                assert_eq!(g.player(A).library.len(), 17);
            } else {
                assert!(g
                    .player(B)
                    .graveyard
                    .iter()
                    .any(|&i| g.obj(i).card.name == "Fugitive Wizard"));
            }
        }
        "Neva, Stalked by Nightmares" => {
            let id = find(&g, "Honor of the Pure");
            spell(&mut g, B, "Disenchant", Some(id), None);
            assert_eq!(g.card_view(entered).power, Some(3));
        }
        "Hero of the Nyxborn" => {
            spell(&mut g, A, "Giant Growth", Some(entered), None);
            assert_eq!(g.card_view(find(&g, CROW)).power, Some(2));
        }
        "Neelix, Moral Support" => {
            let food = find(&g, "Food Token");
            activate(&mut g, food, None);
            assert_eq!(g.player(A).life, 33);
            assert_eq!(g.card_view(entered).power, Some(2));
        }
        "Ivora, Insatiable Heir" => {
            turn(&mut g);
            attack(&mut g, entered);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == "Blood Token")
                    .count(),
                2
            );
            let blood = find(&g, "Blood Token");
            activate(&mut g, blood, None);
            assert_eq!(g.card_view(entered).power, Some(2));
        }
        "The Immortal Weapons" => {
            spell(&mut g, A, "Holy Day", None, Some(CROW));
            assert_eq!(g.card_view(find(&g, CROW)).power, Some(3));
        }
        "Fire Nation Occupation" => {
            next(&mut g, B, Step::Main1, None);
            spell(&mut g, A, "Holy Day", None, None);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name.contains("Soldier Token"))
                    .count(),
                2
            );
        }
        "Treacherous Blessing" => {
            spell(&mut g, A, "Disenchant", Some(entered), None);
            assert_eq!(g.player(A).life, 29);
            assert!(!g.battlefield.contains(&entered));
        }
        "Madame Masque" => {
            spell(&mut g, A, "Revitalize", None, None);
            assert!(g
                .battlefield
                .iter()
                .any(|&i| g.obj(i).card.name.contains("Villain Token")));
        }
        "Soul Enervation" => {
            let id = g.player(A).graveyard[0];
            spell(&mut g, A, "Raise Dead", Some(id), None);
            assert_eq!((g.player(A).life, g.player(B).life), (31, 29));
        }
        "Conciliator's Duelist" => {
            let id = find(&g, CROW);
            spell(&mut g, A, "Giant Growth", Some(id), Some(BEAR));
            assert_eq!(g.player(B).exile.len(), 1);
            next(&mut g, A, Step::End, None);
            assert_eq!(g.obj(find(&g, BEAR)).controller, B);
        }
        _ => {}
    }
    if row["cycle"] == true {
        let mut alt = original;
        let cycle = alt
            .legal_actions_of_card(A, source)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("missing cycle");
        alt.submit(A, cycle).unwrap();
        settle(&mut alt, source, None);
        assert!(alt
            .player(A)
            .graveyard
            .iter()
            .any(|&i| alt.obj(i).card.name == n));
        assert_eq!(alt.player(A).library.len(), 19);
        assert_eq!(alt.player(A).hand.len(), 1);
    }
}

use mtg_engine::Step;
fn next(g: &mut Game, who: PlayerId, step: Step, mut target: Option<&str>) {
    for _ in 0..180 {
        let p = g.pending().player().unwrap();
        if g.step == step
            && g.active == who
            && g.stack.is_empty()
            && matches!(
                g.pending(),
                Decision::Priority { .. }
                    | Decision::DeclareAttackers { .. }
                    | Decision::DeclareBlockers { .. }
            )
        {
            assert!(target.is_none());
            return;
        }

        let act = match g.pending() {
            Decision::PickCards {
                purpose: mtg_engine::decision::Purpose::Discard,
                min: 0,
                max: 1,
                options,
                ..
            } if !options.is_empty() => Action::PickCards {
                cards: vec![options[0]],
            },
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } => Action::DeclareAttackers { attackers: vec![] },
            Decision::DeclareBlockers { .. } => Action::DeclareBlockers { blocks: vec![] },
            Decision::PickTargets { options, .. } if target.is_some() => {
                let title = target.take().unwrap();
                let t = *options
                    .iter()
                    .find(|t| match t {
                        Target::Object(id) => g.obj(*id).card.name == title,
                        Target::Player(p) => title == "opponent" && *p == B,
                    })
                    .unwrap();
                Action::PickTargets { targets: vec![t] }
            }
            _ => practice::bot(g, p),
        };
        g.submit(p, act).unwrap();
    }
    panic!("phase limit");
}
fn turn(g: &mut Game) {
    next(g, B, Step::Main1, None);
    next(g, A, Step::Main1, None);
}
fn attack(g: &mut Game, id: ObjectId) {
    next(g, A, Step::DeclareAttackers, None);
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .unwrap();
    next(
        g,
        A,
        Step::Main2,
        (g.obj(id).card.name == "Inferno Titan").then_some("opponent"),
    );
}
fn activate(g: &mut Game, id: ObjectId, target: Option<Target>) {
    let mut act = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    if let (Action::Activate { choices, .. }, Some(t)) = (&mut act, target) {
        choices.targets = vec![vec![t]];
    }
    g.submit(A, act).unwrap();
    settle(g, id, None);
}

fn additional(mut g: Game, row: &Value) {
    let n = row["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    assert_eq!(g.obj(card).card.name, n);

    let mode = row["scenario"].as_str().unwrap();
    if matches!(
        n,
        "Gulping Scraptrap" | "Core Prowler" | "Martyr for the Cause" | "Evolution Sage"
    ) {
        let id = find(&g, CROW);
        spell(&mut g, A, "Battlegrowth", Some(id), None);
        assert_eq!(g.card_view(id).power, Some(2));
    }
    if mode == "raid" {
        let id = find(&g, CROW);
        attack(&mut g, id);
        assert_eq!(g.player(B).life, 29);
    }
    if n == "Courier Bat" {
        spell(&mut g, A, "Revitalize", None, None);
    }
    if n == "Emissary of the Sleepless" {
        let id = find(&g, CROW);
        spell(&mut g, B, "Murder", Some(id), None);
    }
    let bot = checked_bot(&g);
    g.check_action(A, &bot).unwrap();
    let mut action = if matches!(bot,Action::Cast{card:id,..}if id==card) {
        bot
    } else {
        Action::cast(card, vec![])
    };

    if n == "Flagstones of Trokair" {
        action = g
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. }))
            .unwrap();
    }
    if mode == "aura" {
        let id = find(
            &g,
            if matches!(
                n,
                "Ancestral Vengeance"
                    | "Captured by Lagacs"
                    | "Frozen in Ice"
                    | "Fear of Death"
                    | "Glistening Oil"
            ) {
                BEAR
            } else {
                CROW
            },
        );
        action = Action::cast(card, vec![Target::Object(id)]);
    }
    if mode == "x" {
        action = Action::cast(card, vec![]);
        if let Action::Cast { choices, .. } = &mut action {
            choices.x = 3;
        }
    }
    if n == "Flagstones of Trokair" {
        assert!(matches!(action, Action::PlayLand { .. }));
    }
    let original_top = *g.player(A).library.last().unwrap();
    if matches!(
        n,
        "Boggart Harbinger" | "Giant Ladybug" | "Loam Larva" | "Campus Guide"
    ) {
        assert_eq!(
            g.obj(original_top).card.name,
            if n == "Boggart Harbinger" {
                "Island"
            } else {
                "Holy Day"
            }
        );
    }
    g.submit(A, action).unwrap();
    if mode == "scry" {
        for _ in 0..8 {
            if let Decision::Arrange { purpose, cards, .. } = g.pending() {
                assert_eq!(cards.len(), 2);
                assert!(cards.contains(&original_top));
                let other = *cards.iter().find(|&&i| i != original_top).unwrap();
                g.submit(
                    A,
                    crate::arrange::answer(purpose, [vec![other], vec![original_top]]),
                )
                .unwrap();
                break;
            }
            let p = g.pending().player().unwrap();
            g.submit(p, Action::Pass).unwrap();
        }
    }

    let choice = row["choice"].as_str();

    let select = matches!(mode, "etb" | "double" | "x" | "aura" | "raid" | "special");
    settle(
        &mut g,
        card,
        if select && n != "Cormela, Glamour Thief" {
            choice
        } else {
            None
        },
    );
    let crow = if matches!(
        n,
        "Emissary of the Sleepless" | "Caldera Hellion" | "Aviary Mechanic" | "Keymaster Rogue"
    ) {
        card
    } else {
        find(&g, CROW)
    };
    let source = if matches!(
        n,
        "Fallow Wurm" | "Caldera Hellion" | "Keymaster Rogue" | "Aviary Mechanic"
    ) {
        card
    } else {
        find(&g, n)
    };
    if n == "Gulping Scraptrap" {
        assert_eq!(g.card_view(crow).power, Some(3));
    }
    match mode {
        "death" | "double" | "crow" | "enemy" | "bounce" | "regenerate" => {
            if mode == "regenerate" {
                let act = g
                    .legal_actions_of_card(A, source)
                    .into_iter()
                    .find(|x| matches!(x, Action::Activate { .. }))
                    .unwrap();
                g.submit(A, act).unwrap();
                settle(&mut g, source, None);
            }
            let victim = match mode {
                "enemy" => find(&g, BEAR),
                "crow" | "bounce" => crow,
                _ => source,
            };
            spell(
                &mut g,
                B,
                if mode == "bounce" {
                    "Unsummon"
                } else {
                    "Murder"
                },
                Some(victim),
                choice,
            );
            if mode != "regenerate" {
                assert!(!g.battlefield.contains(&victim));
            }
        }
        "enter" => spell(
            &mut g,
            A,
            if n == "Arcbound Crusher" {
                "Bone Saw"
            } else {
                "Fugitive Wizard"
            },
            None,
            choice,
        ),
        "land" => {
            if n == "Adventuring Gear" {
                activate(&mut g, source, Some(Target::Object(crow)));
            }
            let land = g.player(A).hand[0];
            let act = g
                .legal_actions_of_card(A, land)
                .into_iter()
                .find(|x| matches!(x, Action::PlayLand { .. }))
                .unwrap();
            g.submit(A, act).unwrap();
            settle(&mut g, source, choice);
        }
        "etb" | "aura" | "special" | "raid" | "scry" | "x" => {}
        _ => panic!("unknown event"),
    }
    let us = g.player(A);
    let them = g.player(B);
    let name = |id| g.obj(id).card.name.as_str();
    let pt = |id| {
        let v = g.card_view(id);
        (v.power.unwrap(), v.toughness.unwrap())
    };
    let tokens = |kind: &str| {
        g.battlefield
            .iter()
            .filter(|&&i| name(i).contains(kind) && name(i).contains("Token"))
            .count()
    };
    let count = |title: &str| us.graveyard.iter().filter(|&&i| name(i) == title).count();

    match n {
        "Chicken Troupe" | "Glitterflitter" => assert_eq!(g.tickets_of(A), 1),
        "Aethersphere Harvester" => {
            assert_eq!(
                g.player_counter(A, &mtg_engine::card::CounterKind::Named("ENERGY".into())),
                2
            );
            activate(&mut g, source, None);
            assert_eq!(
                g.player_counter(A, &mtg_engine::card::CounterKind::Named("ENERGY".into())),
                1
            );
            let act = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a,Action::Activate{choices,..} if !choices.tap.is_empty()))
                .unwrap();
            g.submit(A, act).unwrap();
            settle(&mut g, source, None);
            assert!(
                g.is_creature(source)
                    && g.card_view(source)
                        .keywords
                        .contains(&mtg_engine::card::Keyword::Lifelink)
            );
        }
        "Conduit Goblin" => {
            assert_eq!(
                g.player_counter(A, &mtg_engine::card::CounterKind::Named("ENERGY".into())),
                2
            );
            next(&mut g, A, Step::BeginCombat, None);
            assert_eq!(g.card_view(crow).power, Some(2));
            assert_eq!(
                g.player_counter(A, &mtg_engine::card::CounterKind::Named("ENERGY".into())),
                1
            );
        }
        "Marchesa's Decree" => {
            assert_eq!(g.monarch(), Some(A));
            next(&mut g, B, Step::DeclareAttackers, None);
            let id = find(&g, BEAR);
            g.submit(
                B,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(A))],
                },
            )
            .unwrap();
            next(&mut g, B, Step::Main2, None);
            assert_eq!(g.player(B).life, 29);
        }
        "Glint Weaver" => {
            let ps = [pt(crow), pt(source), pt(find(&g, BEAR))];
            assert_eq!(ps.iter().map(|p| p.0).sum::<i32>(), 9);
            assert_eq!(us.life, 30 + ps[0].1.max(ps[1].1));
        }
        "Gulping Scraptrap" => assert_eq!(pt(crow), (4, 5)),
        "Core Prowler" | "Martyr for the Cause" | "Evolution Sage" => assert_eq!(pt(crow), (3, 4)),
        "Additive Evolution" => {
            let id = find(&g, "Fractal Token");
            assert_eq!(pt(id), (3, 3));
            next(&mut g, A, Step::BeginCombat, Some(CROW));
            assert_eq!(g.card_view(crow).power, Some(2));
            assert!(g
                .card_view(crow)
                .keywords
                .contains(&mtg_engine::card::Keyword::Vigilance));
        }
        "Admonition Angel" => {
            assert_eq!(them.exile.len(), 1);
            spell(&mut g, B, "Unsummon", Some(source), None);
            assert_eq!(g.obj(find(&g, BEAR)).controller, B);
        }
        "Adventuring Gear" => assert_eq!(pt(crow), (3, 4)),
        "Ajani's Anguish" => assert_eq!(them.life, 27),
        "Ancestral Vengeance" => {
            assert_eq!(pt(crow), (2, 3));
            assert_eq!(pt(find(&g, BEAR)), (1, 1));
        }
        "Arboreal Grazer" => assert!(g.obj(find(&g, "Island")).tapped),
        "Arcbound Crusher" => assert_eq!(pt(source), (2, 2)),
        "Archive Dragon" | "Lizardfolk Librarians" | "Mardu Devotee" => {
            assert_eq!(us.library[0], original_top);
            if n == "Mardu Devotee" {
                let act = g
                    .legal_mana_actions(A, &|i| i == source)
                    .into_iter()
                    .find(|a| matches!(a, Action::ActivateMana { .. }))
                    .unwrap();
                g.submit(A, act).unwrap();
                assert_eq!(g.player(A).pool.units().len(), 1);
                assert!(!g
                    .legal_mana_actions(A, &|i| i == source)
                    .iter()
                    .any(|a| matches!(a, Action::ActivateMana { .. })));
            }
        }
        "Ashiok's Reaper" => {
            let id = find(&g, "Honor of the Pure");
            spell(&mut g, B, "Disenchant", Some(id), None);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Astral Wingspan" | "Lofty Dreams" => {
            assert_eq!(pt(crow), (3, 4));
            assert_eq!(us.hand.len(), 1);
        }
        "Authority of the Consuls" => {
            next(&mut g, B, Step::Main1, None);
            spell(&mut g, B, BEAR, None, None);
            assert_eq!(g.player(A).life, 31);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == BEAR && g.obj(id).tapped)
                    .count(),
                1
            );
        }
        "Battered Golem" => {
            turn(&mut g);
            attack(&mut g, source);
            assert!(g.obj(source).tapped);
            turn(&mut g);
            assert!(g.obj(source).tapped);
            spell(&mut g, A, "Bone Saw", None, None);
            assert!(!g.obj(source).tapped);
        }
        "Blastoneuron" => {
            assert_eq!((us.life, them.life), (31, 29));
            assert_eq!(us.exile.len(), 1);
            let id = find(&g, "Fugitive Wizard");
            next(&mut g, A, Step::End, None);
            assert!(!g.battlefield.contains(&id));
        }
        "Boggart Harbinger" => assert_eq!(name(*us.library.last().unwrap()), "Goblin Piker"),
        "Boldwyr Heavyweights" => assert_eq!(g.obj(find(&g, "Fugitive Wizard")).controller, B),
        "Caldera Hellion" => {
            assert_eq!(count(CROW), 1);
            assert!(them.graveyard.iter().any(|&i| name(i) == BEAR));
        }
        "Captured by Lagacs" => assert_eq!(pt(crow), (2, 3)),
        "Cartouche of Zeal" | "Hammerhand" => {
            assert_eq!(pt(crow), (2, 3));
            assert!(g
                .card_view(crow)
                .keywords
                .contains(&mtg_engine::card::Keyword::Haste));
        }
        "Cessation" | "Chime of Night" | "Faith Unbroken" | "Glistening Oil"
        | "Mantle of the Wolf" => {
            if n == "Faith Unbroken" {
                assert_eq!(them.exile.len(), 1);
                assert_eq!(pt(crow), (3, 4));
            }
            if n == "Mantle of the Wolf" {
                assert_eq!(pt(crow), (5, 6));
            }
            if n == "Glistening Oil" {
                turn(&mut g);
                assert_eq!(g.card_view(find(&g, BEAR)).power, Some(1));
            }
            spell(
                &mut g,
                B,
                "Disenchant",
                Some(source),
                if n == "Chime of Night" {
                    Some(BEAR)
                } else {
                    None
                },
            );
            match n {
                "Chime of Night" => assert!(g.player(B).graveyard.iter().any(|&id| g
                    .obj(id)
                    .card
                    .name
                    == BEAR)),
                "Faith Unbroken" => assert_eq!(g.obj(find(&g, BEAR)).controller, B),
                "Mantle of the Wolf" => assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).card.name.contains("Wolf Token"))
                        .count(),
                    2
                ),
                _ => assert!(g.player(A).hand.iter().any(|&id| g.obj(id).card.name == n)),
            }
        }
        "Glimmerpoint Stag" | "Chief Kyle, Transporter Tech" => {
            let (side, title) = if mode == "land" { (A, CROW) } else { (B, BEAR) };
            assert_eq!(g.player(side).exile.len(), 1);
            next(&mut g, A, Step::End, None);
            assert_eq!(g.obj(find(&g, title)).controller, side);
        }
        "Courier Bat" => assert!(us.hand.iter().any(|&id| name(id) == "Fugitive Wizard")),
        "Deadeye Rig-Hauler" => assert_eq!(them.hand.len(), 2),
        "Emissary of the Sleepless" => assert_eq!(tokens("Spirit"), 1),
        "Ephara's Enlightenment" | "Mantle of Leadership" => {
            let back = n == "Ephara's Enlightenment";
            if back {
                assert_eq!(pt(crow), (2, 3));
            }
            spell(&mut g, A, "Fugitive Wizard", None, None);
            if back {
                assert!(g.player(A).hand.iter().any(|&id| g.obj(id).card.name == n));
            } else {
                assert_eq!(g.card_view(crow).power, Some(3));
            }
        }
        "Fear of Death" => {
            assert_eq!(count("Island"), 2);
            assert_eq!(pt(find(&g, BEAR)), (-2, 2));
        }
        "Flagstones of Trokair" => {
            let mana = g
                .legal_mana_actions(A, &|i| i == source)
                .into_iter()
                .find(|a| matches!(a, Action::ActivateMana { .. }))
                .unwrap();
            g.submit(A, mana).unwrap();
            assert_eq!(g.player(A).pool.units().len(), 1);
            next(&mut g, B, Step::Main1, None);
            spell(&mut g, B, "Stone Rain", Some(source), None);
            assert!(g.obj(find(&g, "Plains")).tapped);
        }
        "Fleetwheel Cruiser" => {
            assert!(g.is_creature(source));
            turn(&mut g);
            assert!(!g.is_creature(source));
            activate(&mut g, source, None);
            assert!(g.is_creature(source));
        }
        "Fool's Demise" => {
            spell(&mut g, B, "Murder", Some(crow), None);
            assert_eq!(g.obj(find(&g, CROW)).controller, A);
            assert!(g.player(A).hand.iter().any(|&id| g.obj(id).card.name == n));
        }
        "Frozen in Ice" | "Glamermite" => assert!(g.obj(find(&g, BEAR)).tapped),
        "Goblin Boom Keg" => {
            next(&mut g, B, Step::Main1, None);
            next(&mut g, A, Step::Main1, Some("opponent"));
            assert_eq!(g.player(B).life, 27);
            assert!(!g.battlefield.contains(&source));
        }
        "Gorehorn Raider" | "Mardu Heart-Piercer" => assert_eq!(them.life, 27),
        "Gutless Plunderer" => assert!([2, 3].contains(&count("Island"))),
        "Hoarding Dragon" => {
            assert_eq!(us.exile.len(), 1);
            spell(&mut g, B, "Murder", Some(source), None);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Inferno Titan" => {
            assert_eq!(them.life, 27);
            activate(&mut g, source, None);
            assert_eq!(g.card_view(source).power, Some(7));
            turn(&mut g);
            attack(&mut g, source);
            assert_eq!(g.player(B).life, 18);
        }
        "Irreverent Gremlin" => {
            assert_eq!(count("Forest"), 1);
            assert_eq!(us.library.len(), 19);
        }
        "Keldon Marauders" => {
            assert_eq!(them.life, 29);
            turn(&mut g);
            turn(&mut g);
            assert_eq!(g.player(B).life, 28);
            assert!(!g.battlefield.contains(&source));
        }
        "Kor Outfitter" => assert!(pt(crow) == (2, 2) || pt(source) == (3, 2)),
        "Leaf-Leap Guide" => {
            assert_eq!(pt(source), (2, 2));
            let id = find(&g, "Fugitive Wizard");
            assert_eq!(pt(id), (2, 2));
            turn(&mut g);
            activate(&mut g, source, Some(Target::Object(id)));
            assert!(!g.battlefield.contains(&id));
            assert!(g
                .player(A)
                .hand
                .iter()
                .any(|&i| g.obj(i).card.name == "Fugitive Wizard"));
        }
        "Loch Dragon" => {
            assert_eq!(count("Forest"), 1);
            turn(&mut g);
            attack(&mut g, source);
            assert_eq!(g.player(A).library.len(), 17);
        }
        "Magic Pot" | "Loathsome Catoblepas" | "Cormela, Glamour Thief" => {
            if n == "Magic Pot" {
                let id = us.graveyard[0];
                turn(&mut g);
                activate(&mut g, source, Some(Target::Object(id)));
                assert_eq!(g.player(A).exile.len(), 1);
            } else if n == "Cormela, Glamour Thief" {
                let act = g
                    .legal_mana_actions(A, &|i| i == source)
                    .into_iter()
                    .find(|a| matches!(a, Action::ActivateMana { .. }))
                    .unwrap();
                g.submit(A, act).unwrap();
                assert!(g.obj(source).tapped);
                assert_eq!(g.restricted_mana(A), 3);
            } else {
                // The ability lasts only this turn. Activate again on its first attack,
                // then check both an invalid no-block and a legal block on a cloned game.
                let mut combat = g.clone();
                turn(&mut combat);
                activate(&mut combat, source, None);
                next(&mut combat, A, Step::DeclareAttackers, None);
                combat
                    .submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(source, Target::Player(B))],
                        },
                    )
                    .unwrap();
                next(&mut combat, A, Step::DeclareBlockers, None);
                assert!(combat
                    .clone()
                    .submit(B, Action::DeclareBlockers { blocks: vec![] })
                    .is_err());
                let blocker = find(&combat, BEAR);
                combat
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(blocker, source)],
                        },
                    )
                    .unwrap();
            }
            spell(
                &mut g,
                B,
                "Murder",
                Some(source),
                if n == "Cormela, Glamour Thief" {
                    Some("Holy Day")
                } else {
                    None
                },
            );
            match n {
                "Magic Pot" => assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).card.name.contains("Treasure Token"))
                        .count(),
                    1
                ),
                "Cormela, Glamour Thief" => assert_eq!(g.player(A).hand.len(), 1),
                _ => assert!(!g.battlefield.iter().any(|&id| g.obj(id).card.name == BEAR)),
            }
        }
        "Manhole Cover" => {
            assert!(g
                .card_view(crow)
                .keywords
                .contains(&mtg_engine::card::Keyword::Indestructible));
            activate(&mut g, source, Some(Target::Player(A)));
            assert!(!g.battlefield.contains(&source));
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Mardu Skullhunter" => {
            assert!(g.obj(source).tapped);
            assert!(them.hand.is_empty());
        }
        "Mentor of Evos Isle" => {
            spell(&mut g, A, "Fugitive Wizard", None, None);
            assert!(g
                .card_view(find(&g, "Fugitive Wizard"))
                .keywords
                .contains(&mtg_engine::card::Keyword::Flying));
        }
        "Akki Blizzard-Herder" => {
            assert_eq!(us.graveyard.len(), 4);
            assert_eq!(them.graveyard.len(), 3);
        }
        "Bile-Vial Boggart" => assert_eq!(pt(find(&g, BEAR)), (1, 1)),
        "Brazen Upstart" | "Living Phone" => {
            assert_eq!(us.hand.len(), 1);
            assert_eq!(name(us.hand[0]), CROW);
            assert_eq!(us.library.len(), 19);
        }
        "Canopy Stalker" | "Daxos, Blessed by the Sun" => assert_eq!(us.life, 31),
        "Chancellor Gorkon" => assert!(them.exile.iter().any(|&id| name(id) == BEAR)),
        "Crawling Chorus" => assert_eq!(tokens("Mite"), 1),
        "Ember-Fist Zubera" | "Judith, the Scourge Diva" => assert_eq!(them.life, 29),
        "Gang of Devils" => assert_eq!(them.life, 27),
        "Hallowed Spiritkeeper" => assert_eq!(tokens("Spirit"), 2),
        "Keiga, the Tide Star" => assert_eq!(g.obj(find(&g, BEAR)).controller, A),
        "Battle-Scarred Survivalist" => assert_eq!(g.card_view(source).power, Some(2)),
        "Dictate of Erebos" => assert!(them.graveyard.iter().any(|&id| name(id) == BEAR)),
        "Life Insurance" => {
            assert_eq!(tokens("Treasure"), 1);
            assert_eq!(us.life, 29);
        }
        "Glissa, the Traitor" => assert_eq!(name(us.hand[0]), "Bone Saw"),
        "Imperial Cosmographer" => assert_eq!(pt(source), (4, 5)),
        "Aura Shards" => assert!(them.graveyard.iter().any(|&id| name(id) == "Bone Saw")),
        "Cathars' Crusade" => {
            assert_eq!(pt(crow), (2, 3));
            assert_eq!(pt(find(&g, "Fugitive Wizard")), (2, 2));
        }
        "Devilish Valet" => {
            assert_eq!(pt(source), (2, 3));
            next(&mut g, B, Step::Main1, None);
            assert_eq!(g.card_view(source).power, Some(1));
        }
        "Juniper Order Ranger" => {
            assert_eq!(pt(source), (3, 5));
            assert_eq!(pt(find(&g, "Fugitive Wizard")), (2, 2));
        }
        "Calcite Snapper" => {
            assert_eq!(pt(source), (4, 1));
            next(&mut g, B, Step::Main1, None);
            assert_eq!(g.card_view(source).power, Some(1));
        }
        "Hagra Crocodile" => {
            assert_eq!(pt(source), (5, 3));
            next(&mut g, B, Step::Main1, None);
            assert_eq!(g.card_view(source).power, Some(3));
        }
        "Maja, Bretagard Protector" => {
            assert_eq!(pt(crow), (2, 3));
            assert_eq!(tokens("Warrior"), 1);
        }
        "Koth of the Homestead" => {
            assert_eq!(us.life, 31);
            assert_eq!(pt(crow), (2, 3));
        }
        "Campus Guide" | "Giant Ladybug" | "Loam Larva" => {
            assert_eq!(name(*us.library.last().unwrap()), "Island");
            assert_eq!(us.library.len(), 20);
        }
        "Disciples of Gix" => assert_eq!(count("Bone Saw"), 3),
        "Fallow Wurm" => assert_eq!(count(n), 1),
        "Fortress Kin-Guard" => assert_eq!(pt(source), (2, 3)),
        "Gurmag Nightwatch" => assert!([2, 3].contains(&count("Island"))),
        "Hit It!" => {
            assert_eq!(count("Island"), 4);
            assert_eq!(us.library.len(), 15);
            assert!(g.obj(find(&g, "Island")).tapped);
        }
        "Hunted Wumpus" => assert_eq!(g.obj(find(&g, "Fugitive Wizard")).controller, B),
        "Keymaster Rogue" | "Aviary Mechanic" => {
            assert_eq!(us.hand.len(), 1);
            assert!(matches!(
                name(us.hand[0]),
                CROW | "Keymaster Rogue" | "Plains" | "Forest" | "Island"
            ));
        }
        "Lumengrid Drake" => assert_eq!(them.hand.len(), 2),
        "Manifestation Sage" => {
            assert_eq!(tokens("Fractal"), 1);
            assert_eq!(pt(find(&g, "Fractal Token")), (2, 2));
        }
        "Duskshell Crawler" | "Earth Kingdom Soldier" | "Expedition Raptor" => {
            assert_eq!(pt(crow), (2, 3))
        }
        "Karfell Kennel-Master" => assert_eq!(pt(crow), (2, 2)),
        "Hunting Moa" => assert_eq!(pt(crow), (3, 4)),
        "Hunted Troll" => {
            assert_eq!(tokens("Faerie"), 4);
            for &id in g
                .battlefield
                .iter()
                .filter(|&&id| name(id).contains("Faerie Token"))
            {
                assert_eq!(g.obj(id).controller, B);
                assert_eq!(pt(id), (1, 1));
            }
            assert!(g.battlefield.contains(&source) && g.obj(source).tapped);
        }
        _ => panic!("missing verification {n}"),
    }
}

#[test]
fn vehicle_menu_payments() {
    use practice::{Answer, Selection};
    let mut db = practice::catalog_db(&[]);
    for (name, need) in [
        ("Adventurer's Airship", 2),
        ("Raiders' Karve", 3),
        ("Veloheart Bike", 2),
        ("Spotcycle Scouter", 1),
        ("Aethersphere Harvester", 1),
        ("Debris Beetle", 2),
        ("Fleetwheel Cruiser", 2),
        ("Lumbering Worldwagon", 4),
        ("Skysovereign, Consul Flagship", 3),
    ] {
        let mut field = vec![CROW, "Rumbling Baloth"];
        let mut hand = vec![];
        if name == "Aethersphere Harvester" {
            field.extend(["Forest"; 3]);
            hand.push(name);
        } else {
            field.push(name);
        }
        let fixture = json!({"name":name,"players":[
            {"hand":hand,"battlefield":field,"library":["Island"]},
            {"battlefield":[BEAR],"library":["Forest"]}],
            "start":{"turn":4,"phase":"main1","active":0}});
        let mut g = mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap())
            .unwrap();
        if !hand.is_empty() {
            let id = g.player(A).hand[0];
            g.submit(A, Action::cast(id, vec![])).unwrap();
            settle(&mut g, id, None);
        }
        let src = find(&g, name);
        let large = find(&g, "Rumbling Baloth");
        let small = find(&g, CROW);
        assert_eq!(g.crew_need(src), Some(need));
        let menu = |sel: &Selection| practice::menu(&g, sel, false).unwrap();
        let key = |id: ObjectId| format!("card:{}", id.0 + 1);
        let pick = |sel: &Selection, k: &str| {
            menu(sel)
                .choices
                .into_iter()
                .find(|c| c.key == k)
                .unwrap_or_else(|| panic!("missing {k} for {name}"))
                .answer
        };
        let mut answer = pick(&Selection::default(), &key(src));
        if matches!(name, "Aethersphere Harvester" | "Veloheart Bike") {
            assert!(
                matches!(answer,Answer::PermanentMenu(Some(id)) if id==src),
                "{name}"
            );
            let sel = Selection {
                permanent: Some(src),
                ..Default::default()
            };
            let options = menu(&sel);
            let mut colors = std::collections::BTreeSet::new();
            let mut energy = 0;
            let mut crew = 0;
            for c in options.choices {
                match c.answer {
                    Answer::Pay(action) => {
                        assert_eq!(c.label, format!("搭载{need}"));
                        crew += 1;
                        answer = Answer::Pay(action);
                    }
                    Answer::Submit(action @ Action::ActivateMana { source, .. }) => {
                        assert_eq!(source, src);
                        let mut branch = g.clone();
                        branch.submit(A, action).unwrap();
                        assert!(branch.obj(src).tapped);
                        colors.insert(branch.player(A).pool.counts());
                    }
                    Answer::Submit(action @ Action::Activate { source, .. }) => {
                        assert_eq!(source, src);
                        assert!(c.label.contains("{E}") && c.label.contains("系命"));
                        let mut branch = g.clone();
                        branch.submit(A, action).unwrap();
                        settle(&mut branch, src, None);
                        assert_eq!(
                            branch.player_counter(
                                A,
                                &mtg_engine::card::CounterKind::Named("ENERGY".into())
                            ),
                            1
                        );
                        assert!(branch
                            .card_view(src)
                            .keywords
                            .contains(&mtg_engine::card::Keyword::Lifelink));
                        assert!(!branch.is_creature(src));
                        energy += 1;
                    }
                    Answer::PermanentMenu(None) => (),
                    _ => panic!("unexpected vehicle option {name}"),
                }
            }
            assert_eq!(crew, 1);
            assert_eq!(energy, usize::from(name == "Aethersphere Harvester"));
            let expected = if name == "Veloheart Bike" { 5 } else { 0 };
            assert_eq!(colors.len(), expected);
            for index in 0..expected {
                let mut row = [0; 6];
                row[index] = 1;
                assert!(colors.contains(&row));
            }
            let mut spent = g.clone();
            for id in [small, large] {
                std::sync::Arc::make_mut(&mut spent.objects[id.0 as usize]).tapped = true;
            }
            let remaining = practice::menu(&spent, &sel, false).unwrap();
            assert!(!remaining
                .choices
                .iter()
                .any(|c| matches!(c.answer, Answer::Pay(_))));
            assert_eq!(
                remaining
                    .choices
                    .iter()
                    .filter(|c| matches!(c.answer, Answer::Submit(_)))
                    .count(),
                expected.max(1)
            );
        }
        let Answer::Pay(action) = answer else {
            panic!("missing crew picker for {name}")
        };
        let mut sel = Selection {
            payment: Some(action),
            ..Default::default()
        };
        let ready = |s: &Selection| menu(s).choices.iter().any(|c| c.key == "ok");
        assert!(!ready(&sel));
        assert_eq!(menu(&sel).kind, "InputSelectCardsFromList");
        assert!(!menu(&sel)
            .choices
            .iter()
            .any(|c| matches!(c.answer,Answer::Toggle(id) if id==src || g.obj(id).controller!=A)));
        assert!(matches!(pick(&sel, "cancel"), Answer::PermanentMenu(None)));
        assert!(matches!(pick(&sel,&key(small)),Answer::Toggle(id) if id==small));
        sel.cards.push(small);
        assert_eq!(ready(&sel), need == 1);
        assert!(matches!(pick(&sel,&key(small)),Answer::Toggle(id) if id==small));
        sel.cards.clear();
        assert!(matches!(pick(&sel,&key(large)),Answer::Toggle(id) if id==large));
        sel.cards.push(large);
        let Answer::Submit(paid) = pick(&sel, "ok") else {
            panic!("missing confirmation for {name}")
        };
        assert!(
            matches!(&paid,Action::Activate{source,choices,..} if *source==src&&choices.tap==[large])
        );
        assert!(!g.obj(large).tapped);
        g.submit(A, paid).unwrap();
        assert!(g.obj(large).tapped && !g.obj(small).tapped);
        assert_eq!(g.stack.last().unwrap().source, src);
        settle(&mut g, src, None);
        assert!(g.is_creature(src), "{name}");
    }
}
