#[path="support/component_cases.rs"]
mod component_cases;
#[path="support/quantity.rs"]
mod quantity;
mod support;
#[path = "support/flashback_drain.rs"]
mod flashback_drain;
#[path = "support/token_mana.rs"]
mod token_mana;

use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

// A board with both sides of the numeric boundaries, each relevant color,
// overlapping types, colorless and multicolored cards, and a tapped creature.
const FIELD: [&str; 11] = [
    "Typhoid Rats",
    "Test Legend",
    "Test Machine",
    "Test Wall",
    "Test Tapped",
    "Test Swimmer",
    "Test Car",
    "Test Sigil",
    "Forest",
    "Teferi, Hero of Dominaria",
    "Test Beast",
];
fn database() -> mtg_engine::CardDb {
    catalog_db(&[
        "Name:Test Legend\nManaCost:2 G W\nTypes:Legendary Creature Human\nPT:4/4\nK:Flying",
        "Name:Test Machine\nManaCost:3\nTypes:Artifact Creature Construct\nPT:3/2",
        "Name:Test Wall\nManaCost:U\nTypes:Creature Wall\nPT:0/5\nK:Defender",
        "Name:Test Tapped\nManaCost:1 R\nTypes:Creature Goblin\nPT:2/3",
        "Name:Test Swimmer\nManaCost:2 U\nTypes:Creature Merfolk\nPT:1/1",
        "Name:Test Car\nManaCost:4\nTypes:Artifact Vehicle",
        "Name:Test Sigil\nManaCost:W\nTypes:Enchantment",
        "Name:Test Beast\nManaCost:2 G\nTypes:Creature Beast\nPT:4/3",
    ])
}
// This expectation uses only the printed text, independently of ValidTgts.
fn expected(rule: &str) -> &'static [usize] {
    if rule.ends_with("to any target.") {
        return &[0, 1, 2, 3, 4, 5, 9, 10];
    }
    let noun = rule
        .split_once("target ")
        .unwrap()
        .1
        .trim_end_matches('.')
        .trim_end_matches(" to its owner's hand");
    match noun {
        "creature" => &[0, 1, 2, 3, 4, 5, 10],
        "player or planeswalker" | "opponent or planeswalker" => &[9],
        "creature with flying" => &[1],
        "tapped creature" => &[4],
        "artifact or enchantment" => &[2, 6, 7],
        "artifact or creature" => &[0, 1, 2, 3, 4, 5, 6, 10],
        "enchantment" => &[7],
        "land" => &[8],
        "creature or enchantment" | "creature or enchantment an opponent controls" => {
            &[0, 1, 2, 3, 4, 5, 7, 10]
        }
        "creature or planeswalker" => &[0, 1, 2, 3, 4, 5, 9, 10],
        "creature or land" => &[0, 1, 2, 3, 4, 5, 8, 10],
        "creature or Vehicle" => &[0, 1, 2, 3, 4, 5, 6, 10],
        "artifact or land" => &[2, 6, 8],
        "enchantment or land" => &[7, 8],
        "artifact, creature, or planeswalker" => &[0, 1, 2, 3, 4, 5, 6, 9, 10],
        "artifact, enchantment, or planeswalker" => &[2, 6, 7, 9],
        "artifact, enchantment, or land" => &[2, 6, 7, 8],
        "artifact, enchantment, or creature with flying" => &[1, 2, 6, 7],
        "artifact, enchantment, or creature with power 4 or greater" => &[1, 2, 6, 7, 10],
        "nonartifact creature" => &[0, 1, 3, 4, 5, 10],
        "untapped creature" | "nonred creature" => &[0, 1, 2, 3, 5, 10],
        "creature without flying" | "nonlegendary creature" | "nonwhite creature" => {
            &[0, 2, 3, 4, 5, 10]
        }
        "creature with power 3 or less" => &[0, 2, 3, 4, 5],
        "creature with defender" => &[3],
        "legendary creature" | "Human creature" => &[1],
        "black creature" => &[0],
        "nonblack creature" => &[1, 2, 3, 4, 5, 10],
        "non-Merfolk creature" => &[0, 1, 2, 3, 4, 10],
        "monocolored creature" => &[0, 3, 4, 5, 10],
        "green or white creature" | "creature with power 4 or greater" => &[1, 10],
        "nonland permanent" => &[0, 1, 2, 3, 4, 5, 6, 7, 9, 10],
        "noncreature permanent" => &[6, 7, 8, 9],
        "white permanent" => &[1, 7, 9],
        "nonwhite permanent" => &[0, 2, 3, 4, 5, 6, 8, 10],
        "black or red permanent" => &[0, 4],
        "monocolored permanent" => &[0, 3, 4, 5, 7, 10],
        "noncreature artifact" => &[6],
        "creature with power 2 or less" => &[0, 3, 4, 5],
        "creature with power 3 or greater" => &[1, 2, 10],
        "creature with toughness 4 or greater" => &[1, 3],
        "creature with mana value 3 or less" => &[0, 2, 3, 4, 5, 10],
        "creature with mana value 3 or greater" => &[1, 2, 5, 10],
        "permanent with mana value 4 or greater" => &[1, 6, 9],
        "permanent with mana value 3 or greater" => &[1, 2, 5, 6, 9, 10],
        "permanent with mana value 1" => &[0, 3, 7],
        _ => panic!("add test for {rule}"),
    }
}

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

#[test]
fn exile_uses_last_power_after_responses() {
    let name = "Swords to Plowshares";
    let mut db = database();
    for (response, life) in [("Giant Growth", 27), ("Disfigure", 22)] {
        let fixture = serde_json::from_value(json!({
            "name":name,"players":[{"library":["Island"],"battlefield":["Plains"],"hand":[name]},
            {"library":["Island"],"battlefield":["Test Beast","Forest","Swamp"],"hand":[response]}],
            "start":{"turn":5,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let target = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).def.name == "Test Beast")
            .unwrap();
        let cast = |card| Action::cast(card, vec![Target::Object(target)]);
        g.submit(A, cast(g.player(A).hand[0])).unwrap();
        g.submit(A, Action::Pass).unwrap();
        g.submit(B, cast(g.player(B).hand[0])).unwrap();
        resolve(&mut g);
        assert_eq!(g.player(B).life, 20);
        assert_eq!(g.card_view(target).power, Some(life - 20));
        resolve(&mut g);
        assert_eq!(g.player(B).life, life, "{response}");
        assert_eq!(g.player(A).life, 20);
        assert_eq!(g.player(B).exile.len(), 1);
        assert_eq!(g.obj(g.player(B).exile[0]).moved_from, Some(target));
    }
    support::record(name);
}

#[test]
fn removal_checks_each_legal_and_illegal_target() {
    let mut scaled = catalog_db(&[]);
    for card in CARDS {
        if card.script.contains("SP$ Destroy ") && card.script.contains("DB$ GainLife ")
            && component_cases::verify(&mut scaled,card) {
            support::record(card.name);
        }
        if let Some(route)=quantity::path(card).filter(|r|r.contains(":cast.DealDamage.") && r.ends_with(".gain")){
            quantity::verify(&mut scaled,card,route);
            support::record(card.name);
        }
    }
    let mut db = database();
    let mut failures = Vec::new();
    let mut tested = 0;
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c| c.event == "flashback_spell" && c.target == "drain")) {
        flashback_drain::check(&mut db, p);
        tested += 1;
        support::record(p.name);
    }
    // Ordinary main-phase removal fixtures never have attacking or blocking
    // targets. Derive legality and the life gain from the printed clauses.
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c| {
        c.event == "target_spell" && c.target.contains("Creature.attacking")
            && c.ops.iter().any(|op| op.0 == "GainLife")
    })) {
        let rule = p.script.split_once("Oracle:").unwrap().1.trim();
        let (both, gain) = match rule {
            "Destroy target attacking creature. You gain 3 life." => (false, 3),
            "Joust Through deals 3 damage to target attacking or blocking creature. You gain 1 life." => (true, 1),
            _ => panic!("missing combat removal control for {rule}"),
        };
        let fixture = serde_json::from_value(json!({
            "name":p.name, "players":[
                {"library":["Island"],"battlefield":["Test Beast","Plains","Plains","Plains","Plains"],"hand":[p.name]},
                {"library":["Island"],"battlefield":["Test Machine","Test Swimmer","Island","Island"],"hand":["Boomerang"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let find = |name| *g.battlefield.iter().find(|&&id| g.obj(id).def.name == name).unwrap();
        let (attacker, blocker) = (find("Test Beast"), find("Test Machine"));
        let spell = g.player(A).hand[0];
        let cast = |id| Action::cast(spell, vec![Target::Object(id)]);
        assert!(g.check_action(A, &cast(attacker)).is_err());
        for _ in 0..40 {
            match g.pending() {
                Decision::DeclareAttackers { .. } => {
                    g.submit(A, Action::DeclareAttackers { attackers: vec![(attacker, Target::Player(B))] }).unwrap();
                }
                Decision::DeclareBlockers { .. } => {
                    g.submit(B, Action::DeclareBlockers { blocks: vec![(blocker, attacker)] }).unwrap();
                    break;
                }
                _ => {
                    let (player, action) = scenario::default_answer(&g).unwrap();
                    g.submit(player, action).unwrap();
                }
            }
        }
        for &id in &g.battlefield {
            let legal = id == attacker || (both && id == blocker);
            assert_eq!(g.check_action(A, &cast(id)).is_ok(), legal, "{}", p.name);
            if !legal { continue; }
            for respond in [false, true] {
                let mut trial = g.clone();
                trial.submit(A, cast(id)).unwrap();
                if respond {
                    trial.submit(A, Action::Pass).unwrap();
                    trial.submit(B, Action::cast(trial.player(B).hand[0], vec![Target::Object(id)])).unwrap();
                    resolve(&mut trial);
                }
                if !trial.stack.is_empty() { resolve(&mut trial); }
                assert!(trial.stack.is_empty() && !trial.battlefield.contains(&id));
                let owner = trial.player(g.obj(id).owner);
                let zone = if respond { &owner.hand } else { &owner.graveyard };
                assert!(zone.iter().any(|&oid| trial.obj(oid).moved_from == Some(id)));
                assert_eq!(trial.player(A).life, if respond { 20 } else { 20 + gain });
                assert_eq!(trial.player(B).life, 20);
            }
        }
        support::record(p.name);
        tested += 1;
    }
    for p in CARDS.iter().filter(|p| {
        p.chain.is_some_and(|c| {
            c.event == "target_spell"
                && c.target == "Permanent.YouCtrl"
                && c.ops.first().is_some_and(|op| op.0 == "Bounce")
                && c.ops.iter().any(|op| op.0 == "GainLife")
        })
    }) {
        assert!(p.script.trim_end().ends_with(
            "Return target permanent you control to its owner's hand. You gain 4 life."
        ));
        let own = [&FIELD[..], &["Plains", "Plains", "Plains"]].concat();
        let fixture = serde_json::from_value(json!({
            "name":p.name,"players":[{"library":["Island"],"battlefield":own,"hand":[p.name]},
            {"library":["Island"],"battlefield":([&FIELD[..], &["Island","Island"]].concat()),"hand":["Boomerang"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}
        })).unwrap();
        let g = scenario::build(&mut db, &fixture).unwrap();
        for &id in &g.battlefield {
            let target = Target::Object(id);
            let action = Action::cast(g.player(A).hand[0], vec![target]);
            let ours = g.obj(id).controller == A;
            assert_eq!(g.check_action(A, &action).is_ok(), ours);
            if !ours {
                continue;
            }
            for respond in [false, true] {
                let mut trial = g.clone();
                trial.submit(A, action.clone()).unwrap();
                if respond {
                    trial.submit(A, Action::Pass).unwrap();
                    trial
                        .submit(B, Action::cast(trial.player(B).hand[0], vec![target]))
                        .unwrap();
                    resolve(&mut trial);
                }
                resolve(&mut trial);
                assert!(trial.stack.is_empty());
                assert_eq!(trial.player(A).life, if respond { 20 } else { 24 });
                assert_eq!(trial.player(B).life, 20);
                assert_eq!(trial.player(A).hand, vec![trial.obj(id).moved_to.unwrap()]);
            }
        }
        support::record(p.name);
        tested += 1;
    }
    for p in CARDS.iter().filter(|p| !p.removal.is_empty() || p.name=="Defibrillating Current" || p.chain.is_some_and(|c|
        c.event == "target_spell" && c.target == "Land" &&
        matches!(c.ops, [("Destroy", _, _), ("GainLife", _, _)]))) {
        let rule = p.face_script(false).split_once("Oracle:").unwrap().1.trim();
        let rule = if rule.starts_with("Convoke") {
            rule.split_once("\\n").unwrap().1
        } else {
            rule
        };
        if rule.contains("target attacking ") || rule.contains("target blocking ") {
            continue;
        }
        let (primary, gain) = match rule
            .split_once(". You gain ")
            .or_else(|| rule.split_once(" and you gain "))
        {
            Some((first, tail)) => (
                first,
                Some(tail.strip_suffix(" life.").unwrap().parse::<i32>().unwrap()),
            ),
            None => (rule, None),
        };
        let power_gain = primary.strip_suffix(". Its controller gains life equal to its power.");
        let primary = format!("{}.", power_gain.unwrap_or(primary).trim_end_matches('.'));
        let power_gain = power_gain.is_some();
        let want = expected(&primary);
        let mut own: Vec<_> = p.script.lines().nth(1).unwrap()[9..]
            .split_whitespace()
            .flat_map(|s| match s {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "2W" => vec!["Plains"],
                "2R" => vec!["Mountain"],
                "2B" | "B" | "BG" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        let price = own.len();
        own.extend(["Test Sigil", "Test Beast"]);
        let fixture = serde_json::from_value(json!({
            "name":p.name,"players":[{"library":["Island"],"battlefield":own,"hand":[p.name]},
            {"library":["Island"],"battlefield":([&FIELD[..], &["Island","Island"]].concat()),"hand":["Boomerang"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let ids = FIELD.map(|name| {
            *g.battlefield
                .iter()
                .find(|&&id| g.obj(id).owner == B && g.obj(id).def.name == name)
                .unwrap()
        });
        std::sync::Arc::make_mut(&mut g.objects[ids[4].0 as usize]).tapped = true;
        std::sync::Arc::make_mut(&mut g.objects[ids[9].0 as usize])
            .counters
            .insert(mtg_engine::card::CounterKind::loyalty(), 4);
        let card = g.player(A).hand[0];
        let actions = g.legal_actions_of_card(A, card);
        for target in [A, B] {
            let can_hit = primary.ends_with("to any target.")
                || primary.ends_with("target player or planeswalker.")
                || target == B && primary.ends_with("target opponent or planeswalker.");
            let action = Action::cast(card, vec![Target::Player(target)]);
            assert_eq!(g.check_action(A, &action).is_ok(), can_hit, "{}", p.name);
            if can_hit {
                let damage = primary
                    .split_once(" deals ")
                    .unwrap()
                    .1
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .parse::<i32>()
                    .unwrap();
                let mut hit = g.clone();
                hit.submit(A, action).unwrap();
                resolve(&mut hit);
                assert_eq!(
                    hit.player(A).life,
                    g.player(A).life + gain.unwrap() - if target == A { damage } else { 0 },
                    "{}",
                    p.name
                );
                assert_eq!(
                    hit.player(B).life,
                    g.player(B).life - if target == B { damage } else { 0 },
                    "{}",
                    p.name
                );
            }
        }
        if rule.contains("an opponent controls") {
            for &id in &g.battlefield {
                if g.obj(id).owner == A {
                    assert!(
                        g.check_action(A, &Action::cast(card, vec![Target::Object(id)]))
                            .is_err(),
                        "{}",
                        p.name
                    );
                }
            }
        }
        for (i, id) in ids.into_iter().enumerate() {
            let target = Target::Object(id);
            let legal = g.check_action(A, &Action::cast(card, vec![target])).is_ok();
            let action=actions.iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().copied().eq([target])));
            if legal != want.contains(&i) || legal != action.is_some() {
                failures.push(format!(
                    "{} {} actual {legal} offered {}",
                    p.name,
                    FIELD[i],
                    action.is_some()
                ));
                continue;
            }
            let Some(a) = action else { continue };
            let mut trial = g.clone();
            trial.submit(A, a.clone()).unwrap();
            assert_eq!(trial.stack.len(), 1);
            assert_eq!(
                trial
                    .battlefield
                    .iter()
                    .filter(|&&x| trial.obj(x).owner == A && trial.obj(x).tapped)
                    .count(),
                price,
                "{}",
                p.name
            );
            if gain.is_some() || power_gain {
                // Remove the only target in response. No life is gained by either player.
                let mut lost = trial.clone();
                lost.submit(A, Action::Pass).unwrap();
                lost.submit(B, Action::cast(lost.player(B).hand[0], vec![target]))
                    .unwrap();
                resolve(&mut lost);
                resolve(&mut lost);
                assert!(!lost.battlefield.contains(&id));
                for seat in [A, B] {
                    assert_eq!(
                        lost.player(seat).life,
                        g.player(seat).life,
                        "{} lost target",
                        p.name
                    );
                }
            }
            resolve(&mut trial);
            assert!(trial.stack.is_empty());
            assert_eq!(
                trial.player(A).life,
                g.player(A).life + gain.unwrap_or(0),
                "{}",
                p.name
            );
            let other_gain = if power_gain {
                g.card_view(id).power.unwrap().max(0)
            } else {
                0
            };
            assert_eq!(
                trial.player(B).life,
                g.player(B).life + other_gain,
                "{} vs {}",
                p.name,
                FIELD[i]
            );
            for other in ids {
                if other != id {
                    assert!(
                        trial.battlefield.contains(&other),
                        "{} removed a bystander",
                        p.name
                    );
                }
            }
            let b = trial.player(B);
            let to = if rule.starts_with("Exile ") {
                &b.exile
            } else if rule.starts_with("Return ") {
                &b.hand
            } else {
                if let Some((_, rest)) = rule.split_once(" deals ") {
                    let damage = rest
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .parse::<i32>()
                        .unwrap();
                    if i == 9 && damage < 4 {
                        assert!(trial.battlefield.contains(&id));
                        assert_eq!(
                            trial
                                .obj(id)
                                .counters
                                .get(&mtg_engine::card::CounterKind::loyalty())
                                .copied(),
                            Some(4 - damage)
                        );
                        continue;
                    }
                    if g.card_view(id).toughness.is_some_and(|t| t > damage) {
                        assert!(trial.battlefield.contains(&id));
                        assert_eq!(trial.card_view(id).damage, damage);
                        continue;
                    }
                }
                &b.graveyard
            };
            assert!(
                !trial.battlefield.contains(&id)
                    && to.iter().any(|&x| trial.obj(x).def.name == FIELD[i]),
                "{} vs {}",
                p.name,
                FIELD[i]
            );
        }
        tested += 1;
        support::record(p.name);
    }
    assert!(tested > 0);
    println!(
        "Checked {tested} noncombat spells on {} target profiles",
        FIELD.len()
    );
    assert!(failures.is_empty(), "{failures:?}");
}
