mod support;

#[path = "support/ridge.rs"]
mod ridge;

use mtg_engine::decision::{Opt, Purpose};
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

fn lands(cost: &str) -> Vec<&'static str> {
    cost.split_whitespace()
        .flat_map(|m| match m {
            "W" => vec!["Plains"],
            "U" => vec!["Island"],
            "G" => vec!["Forest"],
            "R" => vec!["Mountain"],
            "B" => vec!["Swamp"],
            n => vec!["Forest"; n.parse().unwrap()],
        })
        .collect()
}

// The test spells use known colors, costs and types independently of ValidTgts.
const PROBES: [(&str, &str, &str); 8] = [
    ("Green Bear", "1 G", "Creature Bear\nPT:2/2"),
    ("Red Giant", "4 R", "Creature Giant\nPT:4/4"),
    ("Statue", "1", "Artifact"),
    ("Golem", "4", "Artifact Creature Golem\nPT:3/2"),
    ("Ward", "W", "Enchantment"),
    (
        "Blue Test",
        "U",
        "Instant\nA:SP$ Draw | NumCards$ 1 | SpellDescription$ Draw a card.",
    ),
    (
        "Purple Test",
        "1 U R",
        "Sorcery\nA:SP$ Draw | NumCards$ 1 | SpellDescription$ Draw a card.",
    ),
    ("Supreme Verdict", "1 W W U", "Sorcery"),
];

fn eligible(rule: &str, i: usize) -> bool {
    let text = rule
        .split("Counter target ")
        .nth(1)
        .unwrap()
        .split(" unless")
        .next()
        .unwrap()
        .split('.')
        .next()
        .unwrap();
    match text {
        "spell and Suffocating Blast deals 3 damage to target creature" | "spell, then assemble a Contraption" => true,
        "spell you don't control" | "spell if its controller is poisoned" | "spell" | "spell, activated ability, or triggered ability" => true,
        "triggered ability or colorless spell" => matches!(i, 2 | 3),
        // All probes here put spells on the stack. The aligned Bind scenario
        // separately counters Prodigal Pyromancer's activation and checks the draw.
        "activated ability" | "activated or triggered ability" => false,
        "creature spell" | "creature or battle spell" | "creature or Aura spell" | "creature or planeswalker spell" => {
            matches!(i, 0 | 1 | 3)
        }
        "creature or enchantment spell" => matches!(i, 0 | 1 | 3 | 4),
        "creature or sorcery spell" => matches!(i, 0 | 1 | 3 | 6 | 7),
        "artifact or creature spell" | "artifact, creature, or planeswalker spell" => i <= 3,
        "enchantment, instant, or sorcery spell" => i >= 4,
        "artifact or enchantment spell" => matches!(i, 2..=4),
        "artifact spell" | "colorless spell" => matches!(i, 2 | 3),
        "nonartifact spell" => !matches!(i, 2 | 3),
        "noncreature spell" => !matches!(i, 0 | 1 | 3),
        "instant or sorcery spell" | "blue spell" => i >= 5,
        "nonblue spell" => i < 5,
        "multicolored spell" | "sorcery spell" => i >= 6,
        "red or green spell" => matches!(i, 0 | 1 | 6),
        "instant spell" => i == 5,
        "spell with mana value 2" => i == 0,
        "spell with mana value 3 or less" => !matches!(i, 1 | 3 | 7),
        "spell with mana value 4 or less" => i != 1,
        "spell with mana value 4 or greater" => matches!(i, 1 | 3 | 7),
        "creature spell with power or toughness 2 or less" => matches!(i, 0 | 3),
        "creature spell with mana value 4 or less" => matches!(i, 0 | 3),
        _ => panic!("unverified filter {text}"),
    }
}

// The dedicated effect cases include the secondary targets and follow-up
// decisions. Independently probe spell eligibility, tax payment and resistance.
fn peak_pairs(db: &mut mtg_engine::CardDb, p: &Printing) -> usize {
    let name = p.name;
    let cost = p.script.lines().nth(1).unwrap().strip_prefix("ManaCost:").unwrap();
    let pool = lands(&cost.replace('X', "2"));
    let tax = match name {
        "Broken Ambitions" | "Reasonable Doubt" | "Silent Extraction" | "Bring the Ending" | "Dispelling Exhale" => 2,
        "Stubborn Denial" | "Silumgar's Scorn" => 1,
        _ => 0,
    };
    for (i, &(spell, price, _)) in PROBES.iter().enumerate() {
        let mut other = lands(price);
        let value = other.len();
        other.extend(vec!["Forest"; tax]);
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name],"battlefield":pool,"library":vec!["Island";8]},
            {"hand":[spell],"battlefield":other,"library":vec!["Forest";8]}],
            "start":{"turn":2,"active":1,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &spec).unwrap();
        let card = g.player(A).hand[0];
        assert!(g.legal_actions_of_card(A, card).is_empty());
        g.submit(B, Action::cast(g.player(B).hand[0], vec![])).unwrap();
        pass(&mut g);
        let target = g.stack[0].source;
        let expected = match name {
            "Long River's Pull" => matches!(i, 0 | 1 | 3),
            "Trickbind" | "Psychic Rebuttal" => false, // No probe targets the player.
            "Permission Denied" | "Stubborn Denial" => !matches!(i, 0 | 1 | 3),
            "Hurl into History" => i <= 3,
            "Highly Illogical" => value <= 2,
            "Spellshift" => i >= 5,
            _ => true,
        };
        let mut cast = Action::cast(card, vec![Target::Object(target)]);
        let Action::Cast { choices, .. } = &mut cast else { unreachable!() };
        if cost.starts_with("X ") { choices.x = 2; }
        if name == "Highly Illogical" { choices.targets.push(vec![Target::Object(target)]); }
        if name == "Reasonable Doubt" { choices.targets.push(vec![]); }
        if name == "Long River's Pull" {
            choices.targets.push(vec![]);
            let mut gifted = cast.clone();
            let Action::Cast { choices, .. } = &mut gifted else { unreachable!() };
            choices.optional_costs = vec![0];
            choices.gift_to = Some(B);
            choices.targets.swap(0, 1);
            let mut copy = g.clone();
            copy.submit(A, gifted).unwrap();
            pass(&mut copy);
            pass(&mut copy);
            assert_eq!(copy.player(B).hand.len(), 1);
            assert_eq!(copy.stack.iter().any(|item| item.source == target), spell == "Supreme Verdict");
        }
        assert_eq!(g.check_action(A, &cast).is_ok(), expected, "{name} against {spell}");
        if !expected { continue; }
        g.submit(A, cast).unwrap();
        assert!(g.battlefield.iter().all(|&id| g.obj(id).owner != A || g.obj(id).tapped));
        assert_eq!(g.stack.len(), 2);
        if tax == 0 && spell != "Supreme Verdict" { continue; }
        pass(&mut g);
        pass(&mut g);
        if tax != 0 {
            assert!(matches!(g.pending(), Decision::PickOptions { player:B, purpose:Purpose::PayCost, .. }), "{name} {:?}",g.pending());
            assert_eq!(g.pay_question_cost().unwrap().mana.generic as usize, tax);
            let mut paid = g.clone();
            assert!(paid.submit(A, Action::PickOptions { picks:vec![0] }).is_err());
            paid.submit(B, Action::PickOptions { picks:vec![0] }).unwrap();
            assert!(paid.battlefield.iter().all(|&id| paid.obj(id).tapped));
            assert!(paid.stack.iter().any(|item| item.source == target));
            g.submit(B, Action::PickOptions { picks:vec![1] }).unwrap();
            assert_eq!(g.battlefield.iter().filter(|&&id| !g.obj(id).tapped).count(), tax);
        }
        assert_eq!(g.stack.iter().any(|item| item.source == target), spell == "Supreme Verdict",
                   "{name} against {spell}");
    }
    PROBES.len()
}

#[test]
fn match_targets_pay_decline_and_resist_countering() {
    let probes = PROBES[..7]
        .iter()
        .map(|(name, cost, body)| format!("Name:{name}\nManaCost:{cost}\nTypes:{body}"))
        .collect::<Vec<_>>();
    let mut db = catalog_db(&probes.iter().map(String::as_str).collect::<Vec<_>>());
    let mut n = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.face_script(false).contains("A:SP$ Counter ") && (p.payment.is_empty() || p.alternate))
    {
        if crate::spire_tests::contains(p.name) {
            n += peak_pairs(&mut db, p);
            crate::spire_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        if crate::peak_tests::contains(p.name) {
            n += peak_pairs(&mut db, p);
            crate::peak_tests::verify(p.name);
            support::record(p.name);
            continue;
        }
        // This batch includes variable modes, timing conditions and stack
        // restrictions. Use the actual target and effect fixture for each one.
        // terra_spell checks the behold payment and the activated ability target.
        if matches!(p.name, "Countersculpt" | "Interdict") { continue; }
        // mosaic_split selects the half and resolves it against a live stack.
        if matches!(p.name, "Bind // Liberate" | "Repudiate // Replicate"
            | "Spite // Malice" | "Reduce // Rubble") {continue;}
        if matches!(p.name, "Admiral's Order" | "Burnout" | "Dash Hopes"
            | "Ertai's Trickery" | "Induce Paranoia" | "Jaded Response"
            | "Lay Bare" | "Machinist's Dismissal" | "Nix"
            | "Not of This World" | "Pact of Negation" | "Plasm Capture"
            | "Power Sink" | "Prohibit" | "Quash"
            | "Spell Snuff" | "Spider-Sense" | "Test of Talents"
            | "Unified Will" | "Unravel" | "Wash Away") {
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            n += 1;
            continue;
        }
        if p.name == "Katara's Reversal" {
            // Independent up-to-four spell/ability and permanent target groups.
            crate::field_tests::verify(p.name);
            support::record(p.name);
            n += 1;
            continue;
        }
        if matches!(p.name, "Double Negative" | "Louisoix's Sacrifice" | "Precise Redaction" | "Teferi's Response") {
            ridge::verify(p.name);
            support::record(p.name);
            n += 1;
            continue;
        }
        // The fixed tax probes cannot express a variable discount or the
        // permission to replay a countered spell from exile.
        if matches!(p.name, "Spectral Denial" | "Spelljack") {
            assert!(crate::aurora_scope::verify(p.name));
            support::record(p.name);
            n += 1;
            continue;
        }
        if p.chain.is_some_and(|c| matches!(c.target,"spell197"|"response197"|"spell198")) {
            n += delta_counters(&mut db,p);
            support::record(p.name);
            continue;
        }
        let rule = p.face_script(false).split("Oracle:").nth(1).unwrap();
        let tax = rule
            .split("controller pays {")
            .nth(1)
            .filter(|s| !s.starts_with('X'))
            .map(|s| s[..1].parse::<usize>().unwrap())
            .unwrap_or(0);
        for (i, &(spell, cost, _)) in PROBES.iter().enumerate() {
            let mut pool = lands(
                p.script
                    .lines()
                    .nth(1)
                    .unwrap()
                    .trim_start_matches("ManaCost:"),
            );
            if rule.contains("less to cast if it targets a blue spell") && i >= 5 {
                pool = vec!["Island"];
            }
            let mut other = lands(cost);
            let target_value = other.len();
            let tax = if p.name == "Rethink" { target_value } else { tax };
            other.extend(vec!["Forest"; tax]);
            if p.name=="Suffocating Blast" {other.push("Runeclaw Bear");}
            let s = serde_json::from_value(json!({"name":p.zh,"players":[
                {"hand":[p.name],"battlefield":pool,"library":vec!["Island";5]},
                {"hand":[spell],"battlefield":other,"library":["Forest","Forest"]}],
                "start":{"turn":2,"active":1,"phase":"main1"}}))
            .unwrap();
            let mut g = scenario::build(&mut db, &s).unwrap();
            let card = g.player(A).hand[0];
            let cast = |g: &Game| {
                g.legal_actions_of_card(A, card)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { choices,.. } if choices.alt.is_none()))
            };
            assert!(cast(&g).is_none());
            g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
                .unwrap();
            if g.pending() == (Decision::Priority { player: B }) {
                pass(&mut g);
            }
            let target = g.stack[0].source;
            if p.name == "Corrupted Resolve" {
                // It can still target the spell without poison, but will
                // leave it on the stack when the condition fails.
                let mut clean = g.clone();
                let answer = cast(&clean).expect("legal regardless of poison");
                clean.submit(A, answer).unwrap();
                pass(&mut clean);
                pass(&mut clean);
                assert_eq!(clean.stack.len(), 1);
                assert_eq!(clean.stack[0].source, target);
                g.dev(mtg_engine::DevOp::PlayerCounters {
                    player:B, kind:mtg_engine::card::CounterKind::Named("POISON".into()), delta:1
                }).unwrap();
            }
            let action = cast(&g);
            assert_eq!(
                action.is_some(),
                eligible(rule, i),
                "{} against {spell}",
                p.name
            );
            if let Some(a) = action {
                let Action::Cast { choices, .. } = &a else { unreachable!() };
                let targets: Vec<_> = choices.targets.iter().flatten().copied().collect();
                let extra = match p.name {
                    "Sokka's Haiku" | "Lost in the Mist" | "Suffocating Blast" => {
                        let [Target::Object(first), Target::Object(second)] = targets[..] else {
                            panic!("{}: {targets:?}",p.name)
                        };
                        assert_eq!(first,target);
                        assert!(g.battlefield.contains(&second));
                        if p.name == "Suffocating Blast" {assert_eq!(g.obj(second).card.name,"Runeclaw Bear");}
                        Some(second)
                    }
                    _ => {assert_eq!(targets,[Target::Object(target)],"{}",p.name); None}
                };
                g.submit(A, a).unwrap();
                assert!(
                    g.battlefield
                        .iter()
                        .all(|&id| g.obj(id).owner != A || g.obj(id).tapped),
                    "{} overpayment test against {spell}",
                    p.name
                );
                assert_eq!(g.stack.len(), 2);
                pass(&mut g);
                pass(&mut g);
                match p.name {
                    "Refute" | "Failed Inspection" => {
                        if let Decision::PickCards{..}=g.pending() {
                            let [drawn] = g.player(A).hand[..] else {panic!("missing draw")};
                            g.submit(A,Action::PickCards{cards:vec![drawn]}).unwrap();
                        }
                        assert_eq!(g.player(A).library.len(),4);
                        assert!(g.player(A).graveyard.iter().any(|&id|g.obj(id).card.name=="Island"));
                    }
                    "Sokka's Haiku" => {
                        assert!(!g.obj(extra.unwrap()).tapped);
                        assert_eq!(g.player(A).library.len(),1);
                    }
                    "Lost in the Mist" => {
                        let bounced = extra.unwrap();
                        assert!(!g.battlefield.contains(&bounced));
                        assert_eq!(g.player(g.obj(bounced).owner).hand.len(),1);
                    }
                    "Suffocating Blast" => {
                        assert!(!g.battlefield.contains(&extra.unwrap()));
                        assert!(g.player(B).graveyard.iter().any(|&id|g.obj(id).card.name=="Runeclaw Bear"));
                    }
                    "Punish Ignorance" => assert_eq!((g.player(A).life,g.player(B).life),(23,17)),
                    "Essence Backlash" => {
                        let power = match spell {
                            "Green Bear" => 2,
                            "Red Giant" => 4,
                            "Golem" => 3,
                            _ => unreachable!(),
                        };
                        assert_eq!(g.player(B).life, 20 - power);
                    }
                    "Overwhelming Intellect" => assert_eq!(g.player(A).library.len(), 5 - target_value),
                    _ => {}
                }
                if tax > 0 {
                    assert!(
                        matches!(g.pending(),Decision::PickOptions{player:B,purpose:Purpose::PayCost,options,..} if options==[Opt::Yes,Opt::No]),
                        "{} against {spell}: {:?}",
                        p.name,
                        g.pending()
                    );
                    assert_eq!(g.pay_question_cost().unwrap().mana.generic as usize, tax);
                    let mut paid = g.clone();
                    assert!(paid
                        .clone()
                        .submit(A, Action::PickOptions { picks: vec![0] })
                        .is_err());
                    paid.submit(B, Action::PickOptions { picks: vec![0] })
                        .unwrap();
                    if p.name == "Abstruse Interference" {
                        // The untapped Scion is created after the tax decision.
                        assert_scion(&paid);
                        assert!(g.battlefield.iter().all(|&id| paid.battlefield.contains(&id) && paid.obj(id).tapped));
                    } else if p.name == "Assimilate Essence" {
                        let incubators: Vec<_> = paid.battlefield.iter().copied().filter(|&id| paid.obj(id).token).collect();
                        assert_eq!(incubators.len(), 1);
                        let id = incubators[0];
                        assert!(paid.characteristics(id).types.has_subtype("Incubator"));
                        assert_eq!(paid.obj(id).controller, A);
                        assert!(g.battlefield.iter().all(|&id| paid.battlefield.contains(&id) && paid.obj(id).tapped));
                    } else {
                        assert!(paid.battlefield.iter().all(|&id| paid.obj(id).tapped));
                    }
                    assert_eq!(
                        paid.player(A).hand.len(),
                        usize::from(rule.trim_end().ends_with("Draw a card.")),
                        "{} should still draw after payment",
                        p.name
                    );
                    assert_eq!(paid.stack.len(), 1);
                    assert_eq!(paid.stack[0].source, target);
                    g.submit(B, Action::PickOptions { picks: vec![1] }).unwrap();
                    assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&id| !g.obj(id).tapped)
                            .count(),
                        tax + usize::from(p.name == "Abstruse Interference")
                    );
                    if p.name == "Abstruse Interference" {
                        assert_scion(&g);
                        assert_eq!(g.battlefield.iter().filter(|&&id| g.obj(id).controller == B && !g.obj(id).tapped).count(), tax);
                    }
                }
                assert_eq!(
                    g.player(A).hand.len(),
                    if p.name == "Overwhelming Intellect" { target_value } else { usize::from(rule.trim_end().ends_with("Draw a card.") || p.name=="Sokka's Haiku"
                        || p.name=="Lost in the Mist" && g.obj(extra.unwrap()).owner==A) },
                    "{}",
                    p.name
                );
                if p.token.is_some() {
                    assert_tokens(&g, p, B);
                }
                if spell == "Supreme Verdict" {
                    assert_eq!(g.stack.len(), 1, "{}", p.name);
                    assert_eq!(g.stack[0].source, target);
                } else {
                    assert!(g.stack.is_empty(), "{} against {spell}", p.name);
                    // Flashback's reminder says "exile it" about the counterspell itself.
                    let zone = if rule.split("\\nFlashback ").next().unwrap().contains("exile it") {
                        &g.player(B).exile
                    } else {
                        &g.player(B).graveyard
                    };
                    assert!(
                        zone.iter().any(|&id| g.obj(id).def.name == spell),
                        "{} against {spell}",
                        p.name
                    );
                }
            }
            n += 1;
        }
        support::record(p.name);
    }
    println!("{n} counter/target pairs");
    assert!(n > 0);
}

fn assert_scion(g: &Game) {
    let mut tokens = g.battlefield.iter().copied().filter(|&id| g.obj(id).token);
    let scion = tokens.next().expect("missing Eldrazi Scion");
    assert_eq!(tokens.next(), None);
    let view = g.card_view(scion);
    assert_eq!((view.controller, view.owner, view.tapped), (A, A, false));
    assert_eq!((view.power, view.toughness), (Some(1), Some(1)));
    for subtype in ["Eldrazi", "Scion"] {
        assert!(g.characteristics(scion).types.has_subtype(subtype));
    }
}

fn assert_tokens(g: &Game, p: &Printing, caster: PlayerId) {
    use mtg_engine::card::{CardType, Keyword};
    let printed = p.script.split_once("Oracle:").unwrap().1;
    let owner = if printed.contains("Its controller creates") {
        caster
    } else {
        A
    };
    let expected = if printed.contains("two Treasure") {
        2
    } else {
        1
    };
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token)
        .collect();
    assert_eq!(ids.len(), expected, "{}", p.name);
    for id in ids {
        let c = g.card_view(id);
        assert_eq!((c.owner, c.controller), (owner, owner), "{}", p.name);
        assert!(!c.tapped);
        let kind = c.name.strip_suffix(" Token").unwrap();
        assert!(
            printed.contains(&format!(" {kind} ")),
            "{} {}",
            p.name,
            kind
        );
        assert!(g.obj(id).card.types.has_subtype(kind));
        assert_eq!(
            g.obj(id).card.types.has(CardType::Artifact),
            printed.contains("artifact creature token") || kind == "Treasure"
        );
        if kind == "Treasure" {
            assert_eq!(c.power, None);
            let mut pay = g.clone();
            if pay.pending() != (Decision::Priority { player: owner }) {
                pass(&mut pay);
            }
            assert_eq!(
                pay.pending(),
                Decision::Priority { player: owner },
                "{}",
                p.name
            );
            let actions = pay.legal_mana_actions(owner, &|src| src == id);
            assert_eq!(actions.len(), 5, "{} {owner:?}", p.name);
            for action in actions {
                let mut trial = pay.clone();
                trial.submit(owner, action).unwrap();
                assert!(!trial.battlefield.contains(&id));
                assert_eq!(trial.stack.len(), pay.stack.len());
            }
        } else {
            let n = Some(if printed.contains("1/1") { 1 } else { 2 });
            assert_eq!((c.power, c.toughness), (n, n));
            assert_eq!(
                c.keywords.contains(&Keyword::Flying),
                printed.contains("with flying")
            );
        }
    }
}

#[test]
fn token_recipient_and_lost_target() {
    let mut db = catalog_db(&[]);
    let mut count = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.token.is_some() && p.script.contains("A:SP$ Counter "))
    {
        let walker = "Teferi, Hero of Dominaria";
        let probe = serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":[p.name],"battlefield":vec!["Island";4],"library":["Island"]},
            {"hand":[walker],"battlefield":["Plains","Island","Island","Island","Island"],"library":["Forest"]}],
            "start":{"turn":2,"active":1,"phase":"main1"}})).unwrap();
        let mut duel = scenario::build(&mut db, &probe).unwrap();
        duel.submit(B, Action::cast(duel.player(B).hand[0], vec![]))
            .unwrap();
        pass(&mut duel);
        let legal =
            p.script.contains("noncreature spell") || p.script.contains("planeswalker spell");
        let action = Action::cast(
            duel.player(A).hand[0],
            vec![Target::Object(duel.stack[0].source)],
        );
        assert_eq!(duel.submit(A, action).is_ok(), legal, "{}", p.name);
        if legal {
            pass(&mut duel);
            pass(&mut duel);
            assert!(duel.stack.is_empty());
            assert_tokens(&duel, p, B);
        }
        let spell = if p.script.contains("noncreature spell")
            || p.script.contains("enchantment, instant")
        {
            "Favorable Winds"
        } else {
            "Ornithopter"
        };
        let state = serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":[spell,p.name],"battlefield":vec!["Island";7],"library":["Island"]},
            {"hand":["Counterspell"],"battlefield":["Island","Island"],"library":["Forest"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        let target = g.stack[0].source;
        g.submit(
            A,
            Action::cast(g.player(A).hand[0], vec![Target::Object(target)]),
        )
        .unwrap();
        let mut own = g.clone();
        pass(&mut own);
        pass(&mut own);
        assert!(own.stack.is_empty());
        assert_tokens(&own, p, A);
        pass(&mut g);
        g.submit(
            B,
            Action::cast(g.player(B).hand[0], vec![Target::Object(target)]),
        )
        .unwrap();
        for _ in 0..4 {
            pass(&mut g);
        }
        assert!(g.stack.is_empty());
        assert!(
            !g.battlefield.iter().any(|&id| g.obj(id).token),
            "{}",
            p.name
        );
        support::record(p.name);
        count += 1;
    }
    assert!(count > 0);
}

// The delta cohort includes counters for abilities, spells cast from the
// graveyard and spells with targets. The eight probes above are all first,
// untargeted casts from hand. The response scenarios supply those other
// positive cases. Here also pay and decline each applicable mana tax.
fn delta_counters(db:&mut mtg_engine::CardDb,p:&Printing)->usize {
    let mut tested=0;
    for (i,&(spell,cost,_)) in PROBES.iter().enumerate(){
        let expected=match p.name{
            "Avoid Fate"=>false,
            "Concerted Defense"=>!matches!(i,0|1|3),
            "Bar the Gate"|"No Escape"|"Withering Boon"=>matches!(i,0|1|3),
            "Flusterstorm"|"Molten Influence"=>i>=5,
            "Confound"|"Hindering Light"|"Hisoka's Defiance"|"Intervene"|"Keep Safe"
            |"Laquatus's Disdain"|"Outwit"|"Rebuff the Wicked"|"Rust"|"Second Guess"
            |"Squelch"|"Tale's End"|"Turn Aside"=>false,
            "Countersquall"|"Dovin's Veto"=>!matches!(i,0|1|3),
            "Deny Entry"|"Essence Capture"|"Psychic Barrier"|"Syphon Essence"=>matches!(i,0|1|3),
            "Guttural Response"=>i==5,
            "Mental Misstep"|"Minor Misstep"=>matches!(i,2|4|5),
            "Muddle the Mixture"=>i>=5,
            _=>true
        };
        let mut sources=vec!["Island";7];
        if p.name=="Ixidor's Will" {sources.push("Fugitive Wizard");}
        sources.extend(["Plains","Swamp","Forest","Mountain","Mountain","Storm Crow","Memnite","Runeclaw Bear"]);
        let mut other=lands(cost);
        other.extend(["Forest";10]);
        let spec=serde_json::from_value(json!({"name":p.name,
            "players":[{"hand":[p.name,"Mountain","Island"],"battlefield":sources,
                "graveyard":["Forest","Forest"],"library":vec!["Island";10]},
                {"hand":[spell,"Plains"],"battlefield":other,"graveyard":["Island"],"library":["Forest","Forest"]}],
            "start":{"turn":2,"active":1,"phase":"main1"}})).unwrap();
        let mut g=scenario::build(db,&spec).unwrap();
        let c=g.player(A).hand[0];
        assert!(g.legal_actions_of_card(A,c).is_empty());
        g.submit(B,Action::cast(g.player(B).hand[0],vec![])).unwrap();
        pass(&mut g);
        let target=g.stack[0].source;
        let cast=g.legal_actions_of_card(A,c).into_iter().find(|a|
            matches!(a,Action::Cast{choices,..} if choices.alt.is_none()
                && choices.targets.iter().flatten().any(|&t|t==Target::Object(target))
                && choices.times==0 && (!matches!(p.name,"Clash of Wills"|"Condescend"|"Mindswipe"|"Overrule"|"Syncopate"|"Logic Knot")||choices.x>0)));
        tested+=1;
        assert_eq!(cast.is_some(),expected,"{} against {spell}",p.name);
        let Some(cast)=cast else {continue};
        g.submit(A,cast).unwrap();
        if matches!(p.name,"Flusterstorm"|"Hindering Touch"|"Forceful Denial"){
            assert_eq!(g.stack.len(),3);
            for _ in 0..24 {
                if g.stack.len()==2 && matches!(g.pending(),Decision::Priority{..}){break}
                let (who,a)=scenario::default_answer(&g).unwrap();
                g.submit(who,a).unwrap();
            }
        }
        assert_eq!(g.stack.len(),2,"{}",p.name);
        pass(&mut g);pass(&mut g);
        if let Decision::PickOptions{player:B,purpose:Purpose::PayCost,options,..}=g.pending(){
            assert_eq!(options,[Opt::Yes,Opt::No]);
            let mut paid=g.clone();
            assert!(paid.clone().submit(A,Action::PickOptions{picks:vec![0]}).is_err());
            let price=paid.pay_question_cost().unwrap().mana.generic as usize;
            let available=|h:&Game|h.battlefield.iter().filter(|&&o|h.obj(o).controller==B&&!h.obj(o).tapped).count();
            paid.submit(B,Action::PickOptions{picks:vec![0]}).unwrap();
            assert_eq!(available(&g)-available(&paid),price,"{}",p.name);
            assert!(paid.stack.iter().any(|item|item.source==target));
            g.submit(B,Action::PickOptions{picks:vec![1]}).unwrap();
        }
        for _ in 0..15 {
            if matches!(g.pending(),Decision::Priority{..}){break;}
            let (who,a)=scenario::default_answer(&g).unwrap();
            g.submit(who,a).unwrap();
        }
        assert!(matches!(g.pending(),Decision::Priority{..}),"{} {:?}",p.name,g.pending());
        assert_eq!(g.stack.iter().any(|s|s.source==target),spell=="Supreme Verdict","{} against {spell}",p.name);
        if spell!="Supreme Verdict" {
            let opponent=g.player(B);
            if p.name=="Counterbore" {
                // The search moves the just-countered card again, from the
                // graveyard to exile. Check both zone changes by physical ID.
                assert!(opponent.exile.iter().any(|&id|g.obj(id).moved_from
                    .is_some_and(|prev|g.obj(prev).moved_from==Some(target))),"{spell}");
                continue;
            }
            let zone=match p.name{
                  "Assert Authority"|"Devious Cover-Up"|"No Escape"|"Faerie Trickery"|"Syncopate"=>&opponent.exile,
                "Hinder"|"Lapse of Certainty"|"Memory Lapse"|"Spell Crumple"=>&opponent.library,
                "Remand"=>&opponent.hand,
                _=>&opponent.graveyard,
            };
            assert!(zone.iter().any(|&o|g.obj(o).moved_from==Some(target)),"{} against {spell}",p.name);
        }
    }
    tested
}

