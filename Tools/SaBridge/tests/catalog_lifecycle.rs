mod support;
use mtg_engine::{
    card::CounterKind, decision::Purpose, scenario, Action, Decision, Game, PlayerId, Step, Target,
};
use mtgb_sa::{catalog_db, CARDS};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn until(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..230 {
        if stop(g) {
            return;
        }
        let (seat, action) = scenario::default_answer(g).unwrap();
        g.submit(seat, action).unwrap();
    }
    panic!("stalled at {:?}", g.pending());
}

#[test]
fn keyword_windows() {
    let mut db=catalog_db(&[
        "Name:Life Wall\nManaCost:1\nTypes:Creature Bird\nPT:3/15",
        "Name:Life Giant\nManaCost:1\nTypes:Creature Giant\nPT:8/8",
        "Name:Life Boost\nManaCost:0\nTypes:Instant\nA:SP$ Pump | ValidTgts$ Creature | NumAtt$ 8 | NumDef$ 0",
    ]);
    let mut count = 0;
    let mut failures = vec![];
    for p in CARDS {
        let Some(c) = p.chain else { continue };
        if !p.script.contains("\nK:Banding\n") && !matches!(
            c.target,
            "Mentor"
                | "Suspend"
                | "Embalm"
                | "Eternalize"
                | "Madness"
                | "Myriad"
                | "Outlast"
                | "Dash"
                | "Fading"
                | "Vanishing"
                | "Ingest"
                | "Devoid"
                | "Ward"
                | "Banding"
                | "Phasing"
        ) {
            continue;
        }
        let test = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let spec=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Memnite","Life Giant","Swamp","Plains","Mountain","Forest","Forest","Plains","Island","Ornithopter"],"hand":[p.name],"library":vec!["Forest";12]},
                {"battlefield":["Life Wall","Island","Island","Island","Island"],"hand":["Unsummon","Life Boost"],"library":vec!["Island";12]}],
                "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(&mut db, &spec).unwrap();
            let (id, ally, big, wall) = (
                g.battlefield[0],
                g.battlefield[1],
                g.battlefield[2],
                g.battlefield[11],
            );
            let attack = |g: &mut Game, ids: Vec<_>| {
                until(g, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: ids.into_iter().map(|x| (x, Target::Player(B))).collect(),
                    },
                )
                .unwrap();
            };
            match c.target {
                "Embalm" | "Eternalize" | "Madness" => {
                    use mtg_engine::mana::Color;
                    let madness = c.target == "Madness";
                    let mut lands = Vec::new();
                    let price=p.script.lines().find_map(|l|l.strip_prefix("K:Madness:")).unwrap_or(c.cost);
                    for sym in price.split_whitespace() {
                        let land = match sym {
                            "W" => "Plains",
                            "U" => "Island",
                            "B" => "Swamp",
                            "R" => "Mountain",
                            "G" => "Forest",
                            _ => "Plains",
                        };
                        lands.extend(vec![land; sym.parse().unwrap_or(1)]);
                    }
                    let mut hand = vec!["Forest"; 7];
                    if madness {
                        hand.push(p.name);
                    }
                    let target_spell = p.name=="Dark Withering";
                    let enemy = if target_spell {vec!["Island","Life Giant"]} else {vec!["Island"]};
                    let fixture=serde_json::from_value(json!({"name":p.name,"players":[
                        {"graveyard":if madness {vec![]} else {vec![p.name]},"hand":hand,"battlefield":lands,"library":["Island","Island"]},
                        {"hand":["Unsummon"],"battlefield":enemy,"library":["Island","Island"]}],
                        "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
                    let mut g = scenario::build(&mut db, &fixture).unwrap();
                    if madness {
                        until(&mut g, |s| {
                            matches!(
                                s.pending(),
                                Decision::PickCards {
                                    purpose: Purpose::CleanupDiscard,
                                    ..
                                }
                            )
                        });
                        let card = *g.player(A).hand.last().unwrap();
                        g.submit(A, Action::PickCards { cards: vec![card] })
                            .unwrap();
                        let ex = g.player(A).exile[0];
                        assert_eq!(g.obj(ex).moved_from, Some(card));
                        assert_eq!(g.stack.last().unwrap().source, ex);
                        until(&mut g, |s| s.cast_window().is_some());
                        let mut decline = g.clone();
                        decline.submit(A, Action::Pass).unwrap();
                        assert_eq!(
                            decline.obj(decline.player(A).graveyard[0]).moved_from,
                            Some(ex)
                        );
                        let cast = g
                            .legal_actions_of_card(A, ex)
                            .into_iter()
                            .find(|a| matches!(a, Action::Cast { .. }))
                            .unwrap();
                        let mut short = g.clone();
                        let land = short.battlefield[0];
                        std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
                        assert!(short.submit(A, cast.clone()).is_err());
                        g.submit(A, cast).unwrap();
                        assert!(g.player(A).exile.is_empty() && g.stack.len() == 1);
                        assert_eq!(g.obj(g.stack[0].source).moved_from, Some(ex));
                    } else {
                        let src = g.player(A).graveyard[0];
                        let act = g
                            .legal_actions_of_card(A, src)
                            .into_iter()
                            .find(|a| matches!(a, Action::Activate { .. }))
                            .unwrap();
                        let mut short = g.clone();
                        let land = short.battlefield[0];
                        std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
                        assert!(short.submit(A, act.clone()).is_err());
                        assert_eq!(short.player(A).graveyard, vec![src]);
                        let mut combat = g.clone();
                        until(&mut combat, |s| s.step != Step::Main1);
                        assert!(combat.check_action(A, &act).is_err());
                        g.submit(A, act.clone()).unwrap();
                        assert!(g.check_action(A, &act).is_err());
                        assert_eq!(g.obj(g.player(A).exile[0]).moved_from, Some(src));
                        assert!(g.player(A).graveyard.is_empty() && g.stack.len() == 1);
                    }
                    assert!(g.battlefield[..lands.len()]
                        .iter()
                        .all(|&id| g.obj(id).tapped));
                    until(&mut g, |s| s.stack.is_empty());
                    if p.name=="Biting Rain" {
                    assert!(madness && g.player(A).graveyard.iter().any(|&o|g.obj(o).card.name==p.name));
                    return;
                }
                if target_spell || p.name=="Gisa's Bidding" {
                        assert!(g.player(A).graveyard.iter().any(|&o|g.obj(o).card.name==p.name));
                        if target_spell {
                            assert_eq!(g.obj(g.player(B).graveyard[0]).card.name,"Life Giant");
                        } else {
                            assert_eq!(g.battlefield.iter().filter(|&&o|g.obj(o).token && g.characteristics(o).types.has_subtype("Zombie")).count(),2);
                        }
                        return;
                    }
                    let body = *g.battlefield.last().unwrap();
                    assert_eq!(g.obj(body).card.name, p.name);
                    assert_eq!(g.obj(body).controller, A);
                    assert_eq!(g.obj(body).token, !madness);
                    if !madness {
                        let def = &g.obj(body).def;
                        let eternal = c.target == "Eternalize";
                        assert_eq!(g.mana_value_of(body), 0);
                        assert_eq!(def.colors, vec![if eternal { Color::B } else { Color::W }]);
                        assert!(def.types.has_subtype("Zombie"));
                        for ty in p.script.lines().nth(2).unwrap().split_whitespace().skip(1) {
                            assert!(def.types.has_subtype(ty));
                        }
                        let pt = if eternal {
                            "4/4"
                        } else {
                            p.script
                                .lines()
                                .nth(3)
                                .unwrap()
                                .strip_prefix("PT:")
                                .unwrap()
                        };
                        assert_eq!(
                            format!(
                                "{}/{}",
                                g.card_view(body).power.unwrap(),
                                g.card_view(body).toughness.unwrap()
                            ),
                            pt
                        );
                        until(&mut g, |s| {
                            matches!(s.pending(), Decision::Priority { player: B })
                        });
                        g.submit(
                            B,
                            Action::cast(g.player(B).hand[0], vec![Target::Object(body)]),
                        )
                        .unwrap();
                        until(&mut g, |s| s.stack.is_empty());
                        assert!(!g.battlefield.contains(&body));
                        assert_eq!(g.player(A).hand.len(), 7);
                        assert_eq!(g.player(A).exile.len(), 1);
                    }
                }
                "Suspend" => {
                    let hand = g.player(A).hand[0];
                    let action = g
                        .legal_actions_of_card(A, hand)
                        .into_iter()
                        .find(|a| matches!(a, Action::Activate { .. }))
                        .expect("suspend");
                    let mut short = g.clone();
                    for id in short.battlefield.clone() {
                        std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
                    }
                    if c.cost=="0" {
                        short.submit(A,action.clone()).unwrap();
                        assert_eq!(short.player(A).exile.len(),1);
                    }else{
                        assert!(short.submit(A, action.clone()).is_err());
                        assert!(short.player(A).exile.is_empty());
                    }
                    g.submit(A, action).unwrap();
                    assert!(g.stack.is_empty());
                    let ex = g.player(A).exile[0];
                    let key = CounterKind::Named("TIME".into());
                    let n = c.ops[0].1;
                    assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&i| g.obj(i).controller == A && g.obj(i).tapped)
                            .count(),
                        c.cost.split_whitespace().filter(|&s|s!="0").count()
                    );
                    for left in (1..=n).rev() {
                        assert_eq!(g.obj(ex).counters.get(&key), Some(&left));
                        until(&mut g, |s| !s.stack.is_empty());
                        assert_eq!(g.active, A);
                        assert_eq!(g.turn, 3 + 2 * (n - left + 1) as u32);
                        assert_eq!(g.stack[0].source, ex);
                        for _ in 0..2 {
                            let Decision::Priority { player } = g.pending() else {
                                panic!()
                            };
                            g.submit(player, Action::Pass).unwrap();
                        }
                    }
                    assert!(!g.obj(ex).counters.contains_key(&key));
                    assert_eq!(g.stack.len(), 1);
                    assert_eq!(g.stack[0].source, ex);
                    until(&mut g, |s| s.cast_window().is_some());
                    let mut decline = g.clone();
                    decline.submit(A, Action::Pass).unwrap();
                    assert!(decline.player(A).exile.contains(&ex));
                    let turn = decline.turn;
                    until(&mut decline, |s| {
                        s.turn == turn + 2 && s.step == Step::Main1
                    });
                    assert!(decline.player(A).exile.contains(&ex));
                    let free = g
                        .legal_actions_of_card(A, ex)
                        .into_iter()
                        .find(|a| matches!(a, Action::Cast { .. }))
                        .unwrap();
                    g.submit(A, free).unwrap();
                    assert_eq!(g.stack.len(), 1);
                    assert!(g.player(A).exile.is_empty());
                    assert!(g.battlefield.iter().all(|&id| !g.obj(id).tapped));
                    if p.name=="Search for Tomorrow" {
                        until(&mut g,|s|matches!(s.pending(),Decision::PickCards{..}));
                        let Decision::PickCards{options,..}=g.pending() else {unreachable!()};
                        g.submit(A,Action::PickCards{cards:vec![options[0]]}).unwrap();
                    }
                    until(&mut g, |s| s.step == Step::Main1);
                    if matches!(p.name,"Plunder"|"Search for Tomorrow") {
                        assert!(g.player(A).graveyard.iter().any(|&o|g.obj(o).card.name==p.name));
                        if p.name=="Plunder" {assert_eq!(g.battlefield.len(),15);}
                        else {assert_eq!(g.battlefield.len(),17);}
                        return;
                    }
                    let arrived = *g
                        .battlefield
                        .iter()
                        .find(|&&o| o != id && g.obj(o).card.name == p.name)
                        .unwrap();
                    assert_eq!(g.attack_candidates().contains(&arrived),p.script.contains("Types:Creature "));
                }
                "Mentor" => {
                    let second = g.battlefield[10];
                    if p.name=="Goblin Banneret" {
                        let pump=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
                        g.submit(A,pump).unwrap();
                        until(&mut g,|s|s.stack.is_empty());
                    }
                    attack(&mut g, vec![id, ally, big, second]);
                    let Decision::PickTargets { options, .. } = g.pending() else {
                        panic!("{:?}", g.pending())
                    };
                    assert_eq!(options.len(), 2);
                    assert!(
                        options.contains(&Target::Object(ally))
                            && options.contains(&Target::Object(second))
                    );
                    g.submit(
                        A,
                        Action::PickTargets {
                            targets: vec![Target::Object(ally)],
                        },
                    )
                    .unwrap();
                    let mut changed = g.clone();
                    until(&mut changed, |s| {
                        matches!(s.pending(), Decision::Priority { player: B })
                    });
                    changed
                        .submit(
                            B,
                            Action::cast(changed.player(B).hand[1], vec![Target::Object(ally)]),
                        )
                        .unwrap();
                    until(&mut changed, |s| s.stack.is_empty());
                    assert!(!changed.obj(ally).counters.contains_key(&CounterKind::P1P1));
                    until(&mut g, |s| s.stack.is_empty());
                    assert_eq!(g.obj(ally).counters[&CounterKind::P1P1], 1);
                }
                "Banding" | "Cumulative" | "reviewed" | "trigger196" | "trigger202" | "active201" | "active202" | "static202" if p.script.contains("\nK:Banding\n") => {
                    if p.script.contains("K:Defender") {
                        until(&mut g, |s| {
                            s.active == B
                                && matches!(s.pending(), Decision::DeclareAttackers { .. })
                        });
                        g.submit(
                            B,
                            Action::DeclareAttackers {
                                attackers: vec![(wall, Target::Player(A))],
                            },
                        )
                        .unwrap();
                        until(&mut g, |s| {
                            matches!(s.pending(), Decision::DeclareBlockers { .. })
                        });
                        g.submit(
                            A,
                            Action::DeclareBlockers {
                                blocks: vec![(id, wall), (ally, wall)],
                            },
                        )
                        .unwrap();
                    } else {
                        attack(&mut g, vec![id, ally, big]);
                        assert!(matches!(
                            g.pending(),
                            Decision::PickCards {
                                purpose: Purpose::Band,
                                ..
                            }
                        ));
                        assert!(g
                            .clone()
                            .submit(
                                A,
                                Action::PickCards {
                                    cards: vec![ally, big]
                                }
                            )
                            .is_err());
                        g.submit(A, Action::PickCards { cards: vec![ally] })
                            .unwrap();
                        until(&mut g, |s| {
                            matches!(s.pending(), Decision::DeclareBlockers { .. })
                        });
                        g.submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: vec![(wall, ally)],
                            },
                        )
                        .unwrap();
                        assert!(g.combat.as_ref().unwrap().blocks.contains(&(wall, id)));
                    }
                    until(&mut g, |s| matches!(s.pending(), Decision::Allocate { .. }));
                    let Decision::Allocate { player, spec, .. } = g.pending() else {
                        unreachable!()
                    };
                    assert_eq!(player, A);
                    assert_eq!(spec.total, 3);
                    let amounts = spec
                        .targets
                        .iter()
                        .map(|t| if *t == Target::Object(ally) { 3 } else { 0 })
                        .collect();
                    g.submit(A, Action::Allocate { amounts }).unwrap();
                    until(&mut g, |s| s.step == Step::Main2);
                    assert!(!g.battlefield.contains(&ally) && g.battlefield.contains(&id));
                }
                "Fading" | "Vanishing" => {
                    let fade = c.target == "Fading";
                    let n = c.cost.parse::<i32>().unwrap();
                    let kind = CounterKind::Named(if fade { "FADE" } else { "TIME" }.into());
                    let mut cast = g.clone();
                    cast.submit(A, Action::cast(cast.player(A).hand[0], vec![]))
                        .unwrap();
                    until(&mut cast, |s| s.stack.is_empty());
                    let copy = *cast.battlefield.last().unwrap();
                    assert_eq!(cast.obj(copy).counters[&kind], n);
                    for i in 1..=n + i32::from(fade) {
                        let turn = cast.turn;
                        until(&mut cast, |s| s.turn == turn + 2 && s.step == Step::Main1);
                        assert_eq!(cast.battlefield.contains(&copy), i < n + i32::from(fade));
                        if cast.battlefield.contains(&copy) {
                            assert_eq!(
                                cast.obj(copy).counters.get(&kind).copied().unwrap_or(0),
                                n - i
                            );
                        }
                    }
                }
                "Phasing" => {
                    until(&mut g, |s| s.turn == 5 && s.step == Step::Main1);
                    assert!(g.is_phased_out(id) && !g.attack_candidates().contains(&id));
                    assert!(g.player(A).graveyard.is_empty());
                    until(&mut g, |s| s.turn == 7 && s.step == Step::Main1);
                    assert!(!g.is_phased_out(id) && g.attack_candidates().contains(&id));
                }
                "Outlast" => {
                    let action = g
                        .legal_actions_of_card(A, id)
                        .into_iter()
                        .find(|a| matches!(a, Action::Activate { .. }))
                        .unwrap();
                    let mut late = g.clone();
                    until(&mut late, |s| s.step != Step::Main1);
                    assert!(late.check_action(A, &action).is_err());
                    g.submit(A, action).unwrap();
                    assert!(g.obj(id).tapped);
                    until(&mut g, |s| s.stack.is_empty());
                    assert_eq!(g.obj(id).counters[&CounterKind::P1P1], 1);
                }
                "Dash" => {
                    let card = g.player(A).hand[0];
                    let action = g
                        .legal_actions_of_card(A, card)
                        .into_iter()
                        .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()))
                        .unwrap();
                    g.submit(A, action).unwrap();
                    until(&mut g, |s| s.stack.is_empty());
                    let copy = *g.battlefield.last().unwrap();
                    assert!(g.attack_candidates().contains(&copy));
                    assert_eq!(
                        g.battlefield.iter().filter(|&&x| g.obj(x).tapped).count(),
                        c.cost
                            .split_whitespace()
                            .map(|s| s.parse().unwrap_or(1))
                            .sum::<usize>()
                    );
                    until(&mut g, |s| s.active == B);
                    assert!(g.battlefield.contains(&id) && !g.battlefield.contains(&copy));
                    assert_eq!(g.obj(g.player(A).hand[0]).card.name, p.name);
                }
                "Ward" => {
                    g.submit(A, Action::Pass).unwrap();
                    g.submit(
                        B,
                        Action::cast(g.player(B).hand[0], vec![Target::Object(id)]),
                    )
                    .unwrap();
                    assert_eq!(g.stack.len(), 2);
                    until(&mut g, |s| {
                        matches!(s.pending(), Decision::PickOptions { .. })
                    });
                    for pick in [0, 1] {
                        let mut fork = g.clone();
                        fork.submit(B, Action::PickOptions { picks: vec![pick] })
                            .unwrap();
                        until(&mut fork, |s| s.stack.is_empty());
                        assert_eq!(fork.battlefield.contains(&id), pick == 1);
                        let life = c
                            .cost
                            .strip_prefix("PayLife<")
                            .map_or(0, |s| s.trim_end_matches('>').parse::<i32>().unwrap());
                        assert_eq!(fork.player(B).life, 20 - if pick == 0 { life } else { 0 });
                        let spent = if pick == 0 {
                            c.cost.parse::<usize>().unwrap_or(0)
                        } else {
                            0
                        };
                        assert_eq!(
                            fork.battlefield
                                .iter()
                                .filter(|&&x| fork.obj(x).tapped)
                                .count(),
                            1 + spent
                        );
                    }
                }
                "Ingest" | "Devoid" | "Myriad" => {
                    if c.target != "Myriad" {
                        assert!(g.obj(id).def.colors.is_empty());
                    }
                    let initial_power=g.card_view(id).power.unwrap();
                    attack(&mut g, vec![id]);
                    until(&mut g, |s| s.step == Step::Main2);
                    assert_eq!(g.player(B).exile.len(), usize::from(c.target == "Ingest"));
                    assert_eq!(g.battlefield.len(), 16+usize::from(p.name=="Goldlust Triad"));
                    assert_eq!(g.player(B).life, 20 - initial_power);
                }
                _ => unreachable!(),
            }
        }));
        if test.is_err() {
            eprintln!("FAILED_PROFILE {}", p.name);
            failures.push(p.name);
        } else {
            support::record(p.name);
        }
        count += 1;
    }
    assert!(failures.is_empty(), "{failures:?}");
    assert!(count > 0);
}

// Spellbook candidates are not normal deck entries. Force loading every
// definition, then exercise the generated sources which require child tokens.
#[test]
fn generated_token_dependencies() {
    use mtg_engine::card::Keyword;
    let mut db = catalog_db(&[]);
    for (_, p) in mtgb_sa::GENERATED {
        assert_eq!(db.get(p.name).unwrap().name, p.name);
        for key in mtgb_sa::entry_keys(p.name) {
            let spec = mtgb_sa::token_specs().find(|s| s.key == *key).unwrap();
            assert!(!spec.zh.is_empty());
        }
    }
    for name in ["Fishing Pole", "Hard Evidence", "Eiganjo Uprising"] {
        let state = serde_json::from_value(json!({
            "name":name,
            "players":[
                {"hand":[name],"battlefield":["Memnite","Plains","Island","Mountain","Plains"],
                    "library":["Forest","Forest"]},
                {"library":["Forest","Forest"]}
            ],
            "start":{"turn":3,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let mut cast = Action::cast(g.player(A).hand[0], vec![]);
        if name == "Eiganjo Uprising" {
            if let Action::Cast { choices, .. } = &mut cast {
                choices.x = 2;
            }
        }
        g.submit(A, cast).unwrap();
        until(&mut g, |g| {
            g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
        });
        if name == "Fishing Pole" {
            let pole = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).card.name == name)
                .unwrap();
            let bearer = g.battlefield[0];
            let obj = std::sync::Arc::make_mut(&mut g.objects[pole.0 as usize]);
            obj.attached_to = Some(bearer);
            obj.counters.insert(CounterKind::Named("BAIT".into()), 1);
            std::sync::Arc::make_mut(&mut g.objects[bearer.0 as usize]).tapped = true;
            g.refresh();
            until(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
            assert!(g.obj(pole).counters.is_empty());
        }
        let tokens = g
            .battlefield
            .iter()
            .copied()
            .filter(|&o| g.obj(o).token)
            .collect::<Vec<_>>();
        assert_eq!(
            tokens.len(),
            match name {
                "Fishing Pole" => 1,
                "Hard Evidence" => 2,
                _ => 3,
            },
            "{name}"
        );
        for &x in &tokens {
            let token = &g.obj(x);
            let v = g.card_view(x);
            let specs: Vec<_> = mtgb_sa::token_specs()
                .filter(|s| {
                    mtgb_sa::entry_keys(name).contains(&s.key)
                        && s.script.lines().next().unwrap().strip_prefix("Name:")
                            == Some(token.card.name.as_str())
                })
                .collect();
            assert!(
                !specs.is_empty() && specs.iter().all(|s| s.key == specs[0].key),
                "{name} {}",
                token.card.name
            );
            match specs[0].key {
                "u_1_1_fish" => assert_eq!((v.power, v.toughness), (Some(1), Some(1))),
                "u_0_3_crab" => assert_eq!((v.power, v.toughness), (Some(0), Some(3))),
                "c_a_clue_draw" => assert!(g.characteristics(x).types.has_subtype("Clue")),
                "w_2_2_samurai_vigilance" => {
                    assert_eq!((v.power, v.toughness), (Some(2), Some(2)));
                    assert!(v.keywords.contains(&Keyword::Vigilance));
                    for k in [Keyword::Menace, Keyword::Haste] {
                        assert_eq!(v.keywords.contains(&k), token.controller == A);
                    }
                }
                k => panic!("unexpected token {k}"),
            }
        }
        if name == "Eiganjo Uprising" {
            assert_eq!(
                tokens.iter().filter(|&&o| g.obj(o).controller == B).count(),
                1
            );
            until(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
            for x in tokens {
                let kw = g.card_view(x).keywords;
                assert!(kw.contains(&Keyword::Vigilance));
                assert!(!kw.contains(&Keyword::Menace) && !kw.contains(&Keyword::Haste));
            }
        }
    }
}
