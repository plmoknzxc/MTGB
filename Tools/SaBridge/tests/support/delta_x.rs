//! Vary X independently of the interaction fixtures, with exact mana for each trial.
use super::{token_mana, A, B};
use mtg_engine::{card::Keyword, decision::Purpose, scenario, Action, CardDb, Decision, Target};
use mtgb_sa::Printing;
use serde_json::json;

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    for x in 0..=2 {
        trial(db, p, x)
    }
    if p.script.contains("K:Ravenous") {
        trial(db, p, 4);
        trial(db, p, 5);
    }
}
fn trial(db: &mut CardDb, p: &Printing, x: usize) {
    let n = p.name;
    let cost = p.script.lines().nth(1).unwrap()[9..].replace('X', &x.to_string());
    let mut lands = token_mana::lands(&cost);
    let mana = lands.len();
    let body = ["Memnite", "Llanowar Elves", "Runeclaw Bear"][x.min(2)];
    let grave = match n {
        "Reap the Past" | "Divergent Equation" => vec!["Opt", "Shock"],
        "Stir the Grave" | "Postmortem Lunge" | "Dune Drifter" => vec![body],
        _ => vec![],
    };
    let counter = matches!(
        n,
        "Spell Blast" | "Spell Burst" | "Clash of Wills" | "Condescend" | "Mindswipe" | "Overrule"
    );
    let attack = n == "Balduvian Rage";
    if attack || n == "Wave of Indifference" {
        lands.push("Runeclaw Bear");
    }
    let top = match n {
        "Green Sun's Zenith" => "Llanowar Elves",
        "Chord of Calling" | "Genesis Hydra" | "Genesis Wave" | "Wargate" | "Whir of Invention"
        | "Mind into Matter" => "Memnite",
        "Knickknack Ouphe" => "Holy Strength",
        _ => "Plains",
    };
    let victim = if matches!(n, "Entrancing Melody" | "Forced March") {
        body
    } else {
        "Rumbling Baloth"
    };
    let mut opp = vec![victim, "Ornithopter", "Island"];
    if counter {
        opp = vec!["Forest"; x];
    }
    let spec=serde_json::from_value(json!({"name":n,"players":[
   {"battlefield":lands,"hand":[n],"graveyard":grave,"library":vec![top;8]},
   {"battlefield":opp,"hand":if counter||n=="Venarian Glimmer"{vec![body]}else{vec![]},"library":["Forest","Island","Forest","Island"]}],
   "start":{"turn":4,"active":usize::from(counter),"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let id = g.player(A).hand[0];
    if counter {
        g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
            .unwrap();
        g.submit(B, Action::Pass).unwrap();
    }
    if attack {
        for _ in 0..24 {
            if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(g.battlefield[mana], Target::Player(B))],
            },
        )
        .unwrap();
    }
    let creature = if counter {
        g.stack[0].source
    } else {
        g.battlefield[mana]
    };
    let first_enemy = mana + usize::from(n == "Wave of Indifference");
    let ts = match n {
        "Divergent Equation" => g.player(A).graveyard[..x]
            .iter()
            .copied()
            .map(Target::Object)
            .collect(),
        "Part Water" | "Wave of Indifference" => g.battlefield[first_enemy..first_enemy + x]
            .iter()
            .copied()
            .map(Target::Object)
            .collect(),
        "Postmortem Lunge" | "Stir the Grave" => vec![Target::Object(g.player(A).graveyard[0])],
        "Energy Bolt" | "Devil's Play" | "Venarian Glimmer" | "Lavalanche" => {
            vec![Target::Player(B)]
        }
        "Awakened Awareness"
        | "Entrancing Melody"
        | "Balduvian Rage"
        | "Luxurious Libation"
        | "Photon Blast Barrage"
        | "Roku's Mastery" => vec![Target::Object(creature)],
        _ if counter => vec![Target::Object(creature)],
        _ => vec![],
    };
    let mut a = Action::cast(id, ts);
    if let Action::Cast { choices, .. } = &mut a {
        choices.x = x as u32;
        // At X=0 there is one target slot, with no selected objects in it.
        if x == 0
            && matches!(
                n,
                "Divergent Equation" | "Part Water" | "Wave of Indifference"
            )
        {
            choices.targets = vec![vec![]];
        }
        if matches!(n, "Energy Bolt" | "Fascination" | "Invoke the Firemind") {
            choices.modes = vec![0];
        }
    }
    let mut over = a.clone();
    if let Action::Cast { choices, .. } = &mut over {
        choices.x += 1;
    }
    assert!(g.check_action(A, &over).is_err(), "{n} X={x} overspent");
    g.submit(A, a).unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
    assert_eq!(
        g.stack
            .iter()
            .find(|s| g.obj(s.source).card.name == n)
            .unwrap()
            .x,
        x as u32,
        "{n}"
    );
    assert_eq!(
        g.battlefield
            .iter()
            .take(mana)
            .filter(|&&o| g.obj(o).tapped)
            .count(),
        mana,
        "{n}"
    );
    for _ in 0..64 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        let (player, action) = match g.pending() {
            Decision::PickTargets {
                player, options, ..
            } if n == "Zoanthrope" => {
                assert!(options.contains(&Target::Player(B)));
                (
                    player,
                    Action::PickTargets {
                        targets: vec![Target::Player(B)],
                    },
                )
            }
            Decision::PickCards {
                player,
                options,
                max,
                ..
            } => (
                player,
                Action::PickCards {
                    cards: options.into_iter().take(max).collect(),
                },
            ),
            Decision::PickOptions {
                player,
                purpose: Purpose::ChooseColor,
                options,
                ..
            } if n == "Sudden Demise" => {
                let color = options
                    .iter()
                    .position(|o| {
                        matches!(
                            o,
                            mtg_engine::decision::Opt::Color(mtg_engine::mana::Color::G)
                        )
                    })
                    .unwrap();
                (player, Action::PickOptions { picks: vec![color] })
            }
            Decision::PickOptions {
                player,
                purpose: Purpose::Optional,
                ..
            } => (
                player,
                Action::PickOptions {
                    picks: vec![usize::from(n == "Photon Blast Barrage")],
                },
            ),
            _ => {
                scenario::default_answer(&g).unwrap_or_else(|| panic!("{n} {x} {:?}", g.pending()))
            }
        };
        g.submit(player, action)
            .unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
    }
    assert!(
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
        "{n}"
    );
    let count = |s: &str| {
        g.battlefield
            .iter()
            .filter(|&&i| g.obj(i).card.name == s)
            .count()
    };
    let stats = |id| {
        (
            g.card_view(id).power.unwrap(),
            g.card_view(id).toughness.unwrap(),
        )
    };
    let k = x as i32;
    let tokens: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&o| g.obj(o).token)
        .collect();
    let life = (g.player(A).life, g.player(B).life);
    let drawn = g.player(A).hand.len();
    if counter {
        let stopped = matches!(n, "Spell Blast" | "Spell Burst") || x > 0;
        assert_eq!(
            g.player(B).graveyard.len(),
            usize::from(stopped),
            "{n} X={x}"
        );
        assert_eq!(count(body), usize::from(!stopped));
        assert_eq!(
            life,
            (
                if n == "Overrule" { 20 + k } else { 20 },
                if n == "Mindswipe" { 20 - k } else { 20 }
            )
        );
        return;
    }
    if p.script.contains("K:etbCounter:P1P1:X")
        || p.script.contains("K:Ravenous")
        || matches!(n, "Altered Ego" | "Wren's Run Hydra" | "Lightning Serpent")
    {
        if p.script.contains("K:Ravenous") {
            assert_eq!(drawn, usize::from(x >= 5), "{n} Ravenous X={x}");
        }
        let (a, b) = match n {
            "Knickknack Ouphe" => (1, 1),
            "Exocrine" => (2, 2),
            "Jacked Rabbit" => (1, 2),
            "Lightning Serpent" => (2, 1),
            "Altered Ego" => (4, 4),
            _ => (0, 0),
        };
        if b + k == 0 {
            assert_eq!(count(n), 0);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&o| g.obj(o).card.name == n));
        } else {
            let obj = *g
                .battlefield
                .iter()
                .find(|&&o| g.obj(o).card.name == n)
                .unwrap_or_else(|| panic!("{n} X={x}"));
            if n == "Altered Ego" {
                assert_eq!(g.obj(obj).def.name, victim);
            }
            if n == "Knickknack Ouphe" {
                assert_eq!(count("Holy Strength"), x);
                assert_eq!(
                    g.obj(obj)
                        .counters
                        .get(&mtg_engine::card::CounterKind::P1P1)
                        .copied()
                        .unwrap_or(0),
                    k
                );
            } else {
                assert_eq!(
                    stats(obj),
                    (a + k, if n == "Lightning Serpent" { 1 } else { b + k }),
                    "{n} X={x}"
                );
            }
        }
        match n {
            "Exocrine" => {
                assert_eq!(life, (20 - k, 20 - k));
                assert_eq!(g.battlefield.contains(&creature), x < 4);
                if x < 4 {
                    assert_eq!(g.obj(creature).damage, k);
                }
            }
            "Zoanthrope" => assert_eq!(life, (20, 20 - k)),
            "Genesis Hydra" => assert_eq!(count(top), usize::from(x > 0)),
            "Sporocyst" => assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == top && g.obj(id).tapped)
                    .count(),
                x
            ),
            _ => (),
        }
        return;
    }
    match n {
        "Awakened Awareness" => assert_eq!(stats(creature), (1 + k, 1 + k)),
        "Dune Drifter" | "Postmortem Lunge" | "Stir the Grave" => {
            assert_eq!(count(body), 1);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .all(|&id| g.obj(id).card.name != body));
        }
        "Gadwick, the Wizened" | "Jadelight Spelunker" | "Invoke the Firemind" => {
            assert_eq!(drawn, x)
        }
        "Cut of the Profits" => {
            assert_eq!(drawn, x);
            assert_eq!(life, (20 - k, 20));
        }
        "Fascination" => {
            assert_eq!(drawn, x);
            assert_eq!(g.player(B).hand.len(), x);
        }
        "Farmer Cotton" => {
            assert_eq!(tokens.len(), 2 * x);
            assert_eq!(
                tokens
                    .iter()
                    .filter(|&&id| g.is_creature(id) && stats(id) == (1, 1))
                    .count(),
                x
            );
        }
        "Wildfire Awakener" | "Empty the Pits" | "Entreat the Angels" | "Grand Crescendo" => {
            assert_eq!(tokens.len(), x, "{n} X={x}");
            for t in tokens {
                match n {
                    "Empty the Pits" => {
                        assert!(g.obj(t).tapped);
                        assert_eq!(stats(t), (2, 2));
                    }
                    "Entreat the Angels" => {
                        assert!(g.card_view(t).keywords.contains(&Keyword::Flying));
                        assert_eq!(stats(t), (4, 4));
                    }
                    "Grand Crescendo" => {
                        assert!(g.card_view(t).keywords.contains(&Keyword::Indestructible));
                        assert_eq!(stats(t), (1, 1));
                    }
                    _ => assert_eq!(stats(t), (1, 1)),
                }
            }
        }
        "Spiteful Banditry" | "Corrosive Gale" | "Lavalanche" => {
            assert_eq!(
                g.obj(creature).damage,
                if n == "Corrosive Gale" { 0 } else { k }
            );
            assert_eq!(life.1, if n == "Lavalanche" { 20 - k } else { 20 });
            assert_eq!(g.player(B).graveyard.len(), usize::from(x == 2));
            assert_eq!(
                tokens.len(),
                usize::from(x == 2 && n == "Spiteful Banditry")
            );
        }
        "Balduvian Rage" => assert_eq!(stats(creature), (2 + k, 2)),
        "Chord of Calling" | "Green Sun's Zenith" | "Wargate" | "Whir of Invention" => {
            assert_eq!(count(top), usize::from(n != "Green Sun's Zenith" || x > 0))
        }
        "Devil's Play" | "Energy Bolt" => assert_eq!(life, (20, 20 - k)),
        "Divergent Equation" | "Reap the Past" => {
            assert_eq!(drawn, x);
            assert_eq!(g.player(A).exile.len(), 1);
        }
        "Entrancing Melody" => assert_eq!(g.obj(creature).controller, A),
        "Flash of Insight" => assert_eq!(drawn, usize::from(x > 0)),
        "Forced March" => {
            assert!(!g.battlefield.contains(&creature));
            assert_eq!(g.player(B).graveyard.len(), 2);
        }
        "Genesis Wave" => assert_eq!(count(top), x),
        "Luxurious Libation" => {
            assert_eq!(stats(creature), (4 + k, 4 + k));
            assert_eq!(tokens.len(), 1);
        }
        "Mind into Matter" => {
            assert_eq!(drawn, x.saturating_sub(1));
            assert_eq!(count(top), usize::from(x > 0));
        }
        "Part Water" | "Wave of Indifference" => {
            for i in 0..2 {
                let id = g.battlefield[first_enemy + i];
                let effect = if n == "Part Water" {
                    g.card_view(id)
                        .keywords
                        .iter()
                        .any(|kw| matches!(kw, Keyword::Landwalk(_)))
                } else {
                    assert_eq!(g.can_block(id, creature), i >= x, "{n} X={x} defender {i}");
                    g.card_view(id).keywords.contains(&Keyword::CantBlock)
                };
                assert_eq!(effect, i < x, "{n} X={x}");
            }
        }
        "Photon Blast Barrage" => assert_eq!(g.obj(creature).damage, 1 + k),
        "Roku's Mastery" | "Sudden Demise" => assert_eq!(g.obj(creature).damage, k),
        "Venarian Glimmer" => {
            assert!(g.player(B).hand.is_empty());
            assert_eq!(g.obj(g.player(B).graveyard[0]).card.name, body);
        }
        _ => panic!("unreviewed X spell {n}"),
    }
}
