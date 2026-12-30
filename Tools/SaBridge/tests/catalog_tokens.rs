#[path="support/scenarios171.rs"]
mod scenarios171;
#[path="support/component_cases.rs"]
mod component_cases;
mod support;
#[path="support/attack_tokens170.rs"]
mod attack_tokens170;
#[path="support/review165.rs"]
mod review165;
#[path = "support/token_mana.rs"]
mod token_mana;
#[path = "support/token_events.rs"]
mod token_events;
#[path = "support/flashback_tokens.rs"]
mod flashback_tokens;

use mtg_engine::card::CardType;
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target};
use serde_json::json;

use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}

fn tokens(g: &Game) -> Vec<mtg_engine::ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token)
        .collect()
}
fn bounce(g: &mut Game, target: mtg_engine::ObjectId) {
    pass(g);
    let spell = *g
        .player(B)
        .hand
        .iter()
        .find(|&&c| g.obj(c).card.name == if g.is_creature(target) {"Unsummon"} else {"Boomerang"})
        .unwrap();
    g.submit(B, Action::cast(spell, vec![Target::Object(target)]))
        .unwrap();
    resolve(g);
    assert!(!g.battlefield.contains(&target));
}
fn resolve_paired_prowess(g: &mut Game, actor: PlayerId, p: &Printing) {
    if !p.script.contains("K:Prowess") {
        return;
    }
    let candidates = g.trigger_order_candidates(actor);
    assert_eq!(candidates.len(), 2);
    let i = candidates
        .iter()
        .position(|t| {
            matches!(
                t.ctx.more.as_ref().and_then(|m| m.keyword.as_ref()),
                Some(mtg_engine::card::Keyword::Prowess)
            )
        })
        .unwrap();
    g.submit(
        actor,
        Action::PickOptions {
            picks: vec![1 - i, i],
        },
    )
    .unwrap();
    assert_eq!(g.stack.len(), 3);
    resolve(g);
    assert!(tokens(g).is_empty());
}

// Negative controls use a separate turn for each actor. A single draw must
// not trigger the second-card ability, and a third draw must not repeat it.
fn check_controller_and_timing(db: &mut mtg_engine::CardDb, p: &Printing, land: bool, draw: bool) {
    let name = p.name;
    for actor in [A, B] {
        let mut state = json!({"name":name,"players":[
            {"battlefield":[name],"library":vec!["Island";6]},
            {"library":vec!["Island";6]}],
            "start":{"turn":2,"active":actor.0,"phase":"main1"}});
        state["players"][actor.0 as usize]["hand"] = if draw {
            json!(vec!["Trial Draw"; 3])
        } else if land {
            json!(["Forest"])
        } else {
            json!(["Trial Ward"])
        };
        let mut g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
        for i in 1..=if draw { 3 } else { 1 } {
            let id = g.player(actor).hand[0];
            if land {
                let action = g
                    .legal_actions_of_card(actor, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::PlayLand { .. }))
                    .unwrap();
                g.submit(actor, action).unwrap();
            } else {
                g.submit(actor, Action::cast(id, vec![])).unwrap();
                if draw {
                    resolve(&mut g);
                }
            }
            let expected = actor == A && (!draw || i == 2);
            if expected {
                resolve_paired_prowess(&mut g, actor, p);
            }
            assert_eq!(
                g.stack.len(),
                usize::from(!draw && !land) + usize::from(expected),
                "{name} {actor:?} {i}"
            );
            if expected {
                resolve(&mut g);
                assert!(!tokens(&g).is_empty(), "{name}");
            } else if actor == B || i == 1 {
                assert!(tokens(&g).is_empty(), "{name}");
            }
        }
    }
}

fn finish_tap_trigger(g: &mut Game, p: &Printing) {
    use mtg_engine::decision::{Opt, Purpose};
    resolve(g);
    if p.script.contains("OptionalDecider$ You") {
        assert!(
            matches!(g.pending(),Decision::PickOptions {player:A,purpose:Purpose::Optional,options,..}
            if options==[Opt::Yes,Opt::No]),
            "{} {:?}",
            p.name,
            g.pending()
        );
        let mut skip = g.clone();
        skip.submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert!(tokens(&skip).is_empty());
        g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
    }
    assert_eq!(tokens(g).len(), 1, "{}", p.name);
}

#[test]
fn tap_is_not_an_attack_trigger() {
    let mut db = catalog_db(&[]);
    let mut count = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.script.contains("T:Mode$ Taps |") && p.token.is_some())
    {
        for vigilant in [false, true] {
            let mut field = vec![p.name, "Ornithopter", "Island", "Island"];
            let needs_gear = p.chain.is_some_and(|c| c.target=="trigger_skald");
            if needs_gear {field.push("Shuko");}
            if vigilant {
                field.push("Serra's Blessing");
            }
            let fixture = serde_json::from_value(json!({"name":p.name,"players":[
                {"hand":["Halo Hopper"],"battlefield":field,"library":["Forest","Forest"]},
                {"hand":["Unsummon"],"battlefield":["Island"],"library":["Island","Island"]}],
                "start":{"turn":2,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut g = scenario::build(&mut db, &fixture).unwrap();
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == p.name)
                .unwrap();
            if needs_gear {
                let gear = g.battlefield[4];
                let equip = g.legal_actions_of_card(A,gear).into_iter().find(|a|
                    matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(id)]]))
                    .unwrap();
                g.submit(A,equip).unwrap();
                resolve(&mut g);
            }
            let mut assist = g.clone();
            let spell = assist.player(A).hand[0];
            let Action::Cast { mut choices, .. } = assist
                .legal_actions_of_card(A, spell)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap()
            else {
                unreachable!()
            };
            choices.tap_to_pay = vec![id];
            assist
                .submit(
                    A,
                    Action::Cast {
                        card: spell,
                        choices,
                    },
                )
                .unwrap();
            assert_eq!(assist.stack.len(), 2, "{}", p.name);
            assert!(assist.obj(id).tapped && tokens(&assist).is_empty());
            assert_eq!(assist.stack[1].source, id);
            finish_tap_trigger(&mut assist, p);
            assert_eq!(assist.stack.len(), 1);
            resolve(&mut assist);
            assert!(assist.stack.is_empty());
            for _ in 0..20 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                pass(&mut g);
            }
            let mut other = g.clone();
            other
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(
                            *other
                                .battlefield
                                .iter()
                                .find(|&&i| other.obj(i).card.name == "Ornithopter")
                                .unwrap(),
                            Target::Player(B),
                        )],
                    },
                )
                .unwrap();
            assert!(other.stack.is_empty());
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            assert_eq!(g.obj(id).tapped, !vigilant);
            assert_eq!(g.stack.len(), usize::from(!vigilant));
            if !vigilant {
                bounce(&mut g, id);
                finish_tap_trigger(&mut g, p);
            }
        }
        support::record(p.name);
        count += 1;
    }
    assert!(count >= 3);
}

#[test]
fn every_token_source() {
    let mut db = catalog_db(&[
 "Name:Module Evict\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent",
 "Name:Module Clear\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
 "Name:Module Instant\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
 "Name:Module Relic\nManaCost:0\nTypes:Artifact",
 "Name:Module Rite\nManaCost:0\nTypes:Enchantment",

        "Name:Scepter of Empires\nManaCost:3\nTypes:Artifact",
        "Name:Trial Eldrazi\nManaCost:0\nTypes:Creature Eldrazi\nPT:1/1",
        "Name:Trial Growth\nManaCost:0\nTypes:Instant\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 3",
        "Name:Trial Tap\nManaCost:0\nTypes:Instant\nA:SP$ Tap | ValidTgts$ Permanent",
        "Name:Trial Remove\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
        "Name:Trial Study\nManaCost:0\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 3",
        "Name:Trial Draw\nManaCost:0\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1",
        "Name:Trial Ward\nManaCost:0\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 1",
        "Name:Trial Stone\nManaCost:0\nTypes:Artifact",
        "Name:Trial Blank\nManaCost:0\nTypes:Creature Elf\nPT:1/1",
        "Name:Darkstar\nManaCost:0\nTypes:Legendary Creature Dog\nPT:2/2",
        "Name:Trial Four\nManaCost:4\nTypes:Creature Elf\nPT:2/2",
        "Name:Trial Shrine\nManaCost:0\nTypes:Enchantment Shrine",
        "Name:Trial Decay\nManaCost:0\nTypes:Creature Zombie\nPT:2/2\nK:Decayed",
        "Name:Trial Snake\nManaCost:0\nTypes:Creature Snake\nPT:1/1",
        "Name:Trial Cleric\nManaCost:W B\nTypes:Creature Human Cleric\nPT:1/1",
        "Name:Trial Fall\nManaCost:0\nTypes:Instant\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Trial Mark\nManaCost:0\nTypes:Instant\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 1",
        "Name:Trial Recall\nManaCost:0\nTypes:Sorcery\nA:SP$ ChangeZoneAll | Origin$ Graveyard | Destination$ Hand | ChangeType$ Card",
        "Name:Trial Flash\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
        "Name:Trial Five\nManaCost:5\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 1",
        "Name:Trial Scar\nManaCost:0\nTypes:Instant\nA:SP$ PutCounter | CounterType$ M1M1 | CounterNum$ 3 | ValidTgts$ Creature",
        "Name:Trial Gold\nManaCost:W U\nTypes:Creature Elf\nPT:2/2",
    ]);
    let mut count = 0;
    let mut generators = std::collections::HashSet::new();
    for p in CARDS {
        let Some(token) = p.token else { continue };
        if p.chain.is_some_and(|c|c.event=="scenarios171") {
            if !(token.script.contains("\nPT:")){continue;}
            if !component_cases::verify(&mut db,p){scenarios171::verify(&mut db,p);}
            support::record(p.name);
            count+=1;
            continue;
        }
        if matches!(p.name,"Hero of Bladehold"|"Queen Brahne"|"Careening Mine Cart") {
            attack_tokens170::attack_tokens(&mut db,p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="review165") {
            review165::verify(&mut db,p);
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c| c.event=="flashback_spell" && c.target.starts_with("make_")) {
            flashback_tokens::verify(&mut db, p);
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="token_event"){
            if let Some(kind)=p.chain.unwrap().target.strip_prefix("combat_") {
                token_events::combat(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("zone_") {
                token_events::zone::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("phase_") {
                token_events::phase::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("trigger_") {
                token_events::trigger::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("quantity_") {
                token_events::quantities::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("offspring_") {
                token_events::offspring::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("payment_") {
                token_events::payment::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("limit_").filter(|k| !k.starts_with("stone_")) {
                token_events::limit::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("child_") {
                token_events::child::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("spend_") {
                token_events::spend::verify(&mut db,p,kind);
            } else if let Some(kind)=p.chain.unwrap().target.strip_prefix("unit_") {
                token_events::unit::verify(&mut db,p,kind);
            } else if token.script.contains("\nPT:") {
                token_events::verify(&mut db,p);
            } else {continue;}
            support::record(p.name);
            continue;
        }
        // Conditional token counts, chosen taps, coin flips and the Soldier
        // anthem require actual board states, asserted in support/classic.rs.
        if p.chain.is_some_and(|c|matches!(c.target,"Captain"|"InvokeAngel"|"Birth"|"Krenko")) {
            continue;
        }
        if p.chain.is_some_and(|c|matches!(c.target,"CatAttach"|"ForestWolf"|"PowerSap")) {
            let cat=p.name=="Ajani's Chosen";
            let wolf=p.name=="Howl of the Night Pack";
            let mut field=vec!["Forest";7];
            if cat {field.push(p.name);} else {field.push("Serra Angel");}
            let hand=if cat{"Holy Strength"}else{p.name};
            field.push("Plains");
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":field,"hand":[hand],"library":["Forest"]},{"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let target=if cat {vec![Target::Object(g.battlefield[7])]}else{vec![]};
            g.submit(A,Action::cast(g.player(A).hand[0],target)).unwrap();
            assert!(tokens(&g).is_empty());
            resolve(&mut g);
            if cat {
                resolve(&mut g);
                g.submit(A,Action::PickOptions{picks:vec![1]}).unwrap();
            }
            let made=tokens(&g);
            assert_eq!(made.len(),if cat{1}else if wolf{7}else{4});
            for id in made {
                let size=if cat||wolf{2}else{1};
                assert_eq!((g.card_view(id).power,g.card_view(id).toughness),(Some(size),Some(size)));
                assert_eq!(g.obj(id).controller,A);
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target == "DiscardZombie") {
            let state = serde_json::from_value(json!({
                "name":p.name,"players":[
                    {"battlefield":[p.name],"hand":["Memnite","Island"],"library":["Island"]},
                    {"hand":["Trial Remove"],"library":["Island"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &state).unwrap();
            let source = g.battlefield[0];
            let act = g.legal_actions_of_card(A,source).into_iter()
                .find(|a| matches!(a, Action::Activate{..})).unwrap();
            g.submit(A,act).unwrap();
            assert!(g.player(A).hand.is_empty() && tokens(&g).is_empty());
            pass(&mut g);
            g.submit(B,Action::cast(g.player(B).hand[0],vec![Target::Object(source)])).unwrap();
            resolve(&mut g);
            assert!(!g.battlefield.contains(&source));
            resolve(&mut g);
            let made=tokens(&g);
            assert_eq!(made.len(),1);
            assert!(g.characteristics(made[0]).types.has_subtype("Zombie"));
            assert_eq!(g.obj(made[0]).controller,A);
            assert_eq!(g.card_view(made[0]).power,Some(2));
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c|matches!(c.target,"CatchUp"|"Satchel")) {
            let satchel=p.name=="Druidic Satchel";
            let field=if satchel {vec![p.name,"Island","Island"]}else{vec!["Plains","Forest","Forest"]};
            let state=serde_json::from_value(json!({
                "name":p.name,"players":[
                    {"battlefield":field,"hand":[p.name],"library":["Memnite","Memnite"]},
                    {"battlefield":["Memnite"],"library":["Island"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let act=if satchel{
                g.legal_actions_of_card(A,g.battlefield[0]).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap()
            }else{Action::cast(g.player(A).hand[0],vec![])};
            g.submit(A,act).unwrap();
            assert!(tokens(&g).is_empty());
            resolve(&mut g);
            let created=tokens(&g);
            assert_eq!(created.len(),if satchel{1}else{3});
            for id in created {
                assert_eq!(g.obj(id).controller,A);
                assert_eq!(g.card_view(id).power,Some(1));
                assert!(g.characteristics(id).types.has_subtype(if satchel{"Saproling"}else{"Soldier"}));
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if let Some(c) = p.chain.filter(|c| c.event == "repeat_token") {
            // A paid ability survives its source. Direct repetition and activation
            // cost boundaries are checked separately in catalog_modular.
            let mut field = vec![p.name];
            for sym in c.cost.split_whitespace() {
                match sym {
                    "T" => (),
                    "G" => field.push("Forest"),
                    "W" => field.push("Plains"),
                    "R" => field.push("Mountain"),
                    n => field.extend(vec!["Island"; n.parse().unwrap()]),
                }
            }
            let state = serde_json::from_value(json!({
                "name":p.name, "players":[
                    {"battlefield":field, "library":["Island"]},
                    {"hand":["Trial Remove"], "library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &state).unwrap();
            let source = *g.battlefield.iter().find(|&&id| g.obj(id).card.name == p.name).unwrap();
            let ability = g.legal_actions_of_card(A, source).into_iter()
                .find(|a| matches!(a, Action::Activate { .. })).unwrap();
            g.submit(A, ability).unwrap();
            pass(&mut g);
            g.submit(B, Action::cast(g.player(B).hand[0], vec![Target::Object(source)])).unwrap();
            resolve(&mut g);
            assert!(!g.battlefield.contains(&source) && tokens(&g).is_empty(), "{}", p.name);
            assert_eq!(g.stack.len(), 1);
            resolve(&mut g);
            let made = tokens(&g);
            assert_eq!(made.len(), 1, "{}", p.name);
            assert_eq!(g.obj(made[0]).controller, A);
            assert_eq!(g.obj(made[0]).owner, A);
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c| matches!(c.target,"Fabricate"|"Afterlife"|"Mobilize"|"Specialize"|"SpawnCast"|"Angels"|"Sokenzan")) {
            continue; // Trigger-specific fixtures in catalog_modular.
        }
        if !token.script.contains("\nPT:") || p.script.contains("A:SP$ Counter ") {
            continue; // Artifact activations and counterspell recipients have separate fixtures.
        }
        let name = p.name;
        generators.insert(token.key);
        let field = |k: &str| p.script.lines().find_map(|l| l.strip_prefix(k)).unwrap();
        let mana: Vec<_> = field("ManaCost:")
            .split_whitespace()
            .flat_map(|c| match c {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                x => vec!["Forest"; x.parse().unwrap()],
            })
            .collect();
        let oracle = field("Oracle:").to_lowercase();
        let dies = oracle.contains("when this creature dies,");
        let land = oracle.contains("a land you control enters");
        let draw = oracle.contains("draw your second");
        let casts = oracle.contains("whenever you cast");
        let taps = oracle.contains("becomes tapped,");
        let mut hand = vec![name];
        if land || draw || casts {
            hand.extend([
                "Forest",
                "Trial Study",
                "Trial Ward",
                "Trial Stone",
                "Ornithopter",
            ]);
        }
        let state=serde_json::from_value(json!({"name":name,"players":[
      {"hand":hand,"battlefield":mana,"library":vec!["Island";6]},
      {"hand":["Counterspell","Unsummon","Murder","Boomerang"],"battlefield":["Island","Island","Swamp","Swamp","Swamp"],"library":["Island","Island"]}],
      "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        if field("Types:").starts_with("Legendary ") {
            let mut field = mana.clone();
            field.push(name);
            let mut duel = scenario::build(
                &mut db,
                &serde_json::from_value(json!({
                    "name":name,"players":[{"hand":[name],"battlefield":field,
                        "library":["Island"]},{"library":["Island"]}],
                    "start":{"turn":2,"active":0,"phase":"main1"}
                }))
                .unwrap(),
            )
            .unwrap();
            // Use a second copy via a normal cast with its printed cost.
            duel.submit(A, Action::cast(duel.player(A).hand[0], vec![]))
                .unwrap();
            resolve(&mut duel);
            let Decision::PickCards {
                player: A,
                purpose: mtg_engine::decision::Purpose::LegendKeep,
                options,
                ..
            } = duel.pending()
            else {
                panic!("{name} {:?}", duel.pending());
            };
            assert_eq!(options.len(), 2);
            for keep in options {
                let mut branch = duel.clone();
                branch
                    .submit(A, Action::PickCards { cards: vec![keep] })
                    .unwrap();
                assert!(branch.battlefield.contains(&keep));
                assert_eq!(branch.player(A).graveyard.len(), 1);
                assert_eq!(branch.obj(branch.player(A).graveyard[0]).def.name, name);
            }
        }
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap_or_else(|e| panic!("{name} {e}"));
        let mut counter = g.clone();
        pass(&mut counter);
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
        assert!(
            counter.stack.is_empty() && tokens(&counter).is_empty(),
            "{name}"
        );
        resolve(&mut g);
        let creature = field("Types:").contains("Creature");
        let vehicle = field("Types:").contains("Vehicle");
        if taps {
            assert!(g.stack.is_empty() && tokens(&g).is_empty());
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .unwrap();
            assert!(!g.attack_candidates().contains(&id));
            for _ in 0..150 {
                if matches!(g.pending(), Decision::DeclareAttackers { player: A, .. })
                    && g.attack_candidates().contains(&id)
                {
                    break;
                }
                let (who, act) = scenario::default_answer(&g).unwrap();
                g.submit(who, act).unwrap();
            }
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B))],
                },
            )
            .unwrap();
            assert!(g.obj(id).tapped && tokens(&g).is_empty());
            assert_eq!(g.stack.len(), 1);
            finish_tap_trigger(&mut g, p);
        } else if dies {
            assert!(
                g.stack.is_empty() && tokens(&g).is_empty(),
                "{name} on entry"
            );
            let source = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .unwrap();
            let mut returned = g.clone();
            bounce(&mut returned, source);
            assert!(
                returned.stack.is_empty() && tokens(&returned).is_empty(),
                "{name} on bounce"
            );
            pass(&mut g);
            g.submit(
                B,
                Action::cast(g.player(B).hand[2], vec![Target::Object(source)]),
            )
            .unwrap();
            resolve(&mut g);
            assert_eq!(g.stack.len(), 1, "{name}");
            assert_eq!(g.stack[0].source, source, "{name}");
            assert_eq!(g.stack[0].controller, A);
            assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&id| g.obj(id).moved_from == Some(source)));
            assert!(tokens(&g).is_empty());
            resolve(&mut g);
        } else if land || draw || casts {
            check_controller_and_timing(&mut db, p, land, draw);
            assert!(
                g.stack.is_empty() && tokens(&g).is_empty(),
                "{name} on entry"
            );
            let source = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .unwrap();
            let mut hit = None;
            for &id in &g.player(A).hand {
                let mut trial = g.clone();
                let spell = g.obj(id).card.name.as_str();
                let is_land = spell == "Forest";
                let expect = land && is_land
                    || draw && spell == "Trial Study"
                    || casts
                        && (matches!(spell, "Trial Ward" | "Trial Study")
                            || oracle.contains("noncreature") && spell == "Trial Stone");
                let action = if is_land {
                    trial
                        .legal_actions_of_card(A, id)
                        .into_iter()
                        .find(|a| matches!(a, Action::PlayLand { .. }))
                        .unwrap()
                } else {
                    Action::cast(id, vec![])
                };
                trial.submit(A, action).unwrap();
                if draw && !is_land {
                    assert_eq!(trial.stack.len(), 1, "{name} before drawing");
                    resolve(&mut trial);
                }
                let below = usize::from(!is_land && !draw);
                if expect {
                    resolve_paired_prowess(&mut trial, A, p);
                }
                assert_eq!(
                    trial.stack.len(),
                    below + usize::from(expect),
                    "{name} {spell}"
                );
                if expect {
                    assert_eq!(trial.stack.last().unwrap().source, source);
                    assert!(tokens(&trial).is_empty());
                    resolve(&mut trial);
                    assert!(!tokens(&trial).is_empty(), "{name} {spell}");
                    if below > 0 {
                        resolve(&mut trial);
                    }
                    hit = Some(trial);
                }
            }
            g = hit.unwrap();
        } else if creature || vehicle {
            let source = g.stack[0].source;
            assert!(
                g.battlefield.contains(&source) && tokens(&g).is_empty(),
                "{name}"
            );
            let mut removed = g.clone();
            bounce(&mut removed, source);
            resolve(&mut removed);
            resolve(&mut g);
            assert_eq!(tokens(&removed).len(), tokens(&g).len(), "{name}");
            assert_eq!(removed.player(A).hand.len(), 1);
        }
        assert!(g.stack.is_empty());
        // Infer the number and stats independently from the printed sentence.
        let mut clause = oracle.split("create ").nth(1).unwrap().split_whitespace();
        let expected = match clause.next().unwrap() {
            "a" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "six" => 6,
            "seven" => 7,
            _ => panic!("{name}"),
        };
        let first = clause.next().unwrap();
        let tapped = first == "tapped";
        let pt = if tapped {
            clause.next().unwrap()
        } else {
            first
        };
        let ids = tokens(&g);
        assert_eq!(ids.len(), expected, "{name}");
        for &id in &ids {
            let c = g.card_view(id);
            assert_eq!(c.owner, A);
            assert_eq!(c.controller, A);
            assert_eq!(c.tapped, tapped, "{name}");
            assert_eq!(
                format!("{}/{}", c.power.unwrap(), c.toughness.unwrap()),
                pt,
                "{name}"
            );
            assert_eq!(c.name, token.script.lines().next().unwrap()[5..], "{name}");
            let types = &g.obj(id).card.types;
            assert!(types.has(CardType::Creature));
            assert_eq!(
                types.has(CardType::Artifact),
                oracle.contains("artifact creature token")
            );
            assert_eq!(
                types.has(CardType::Enchantment),
                oracle.contains("enchantment creature token")
            );
            for word in c.name.trim_end_matches(" Token").split_whitespace() {
                assert!(types.has_subtype(word), "{name} {word}");
            }
            let desc = oracle.split("create ").nth(1).unwrap();
            assert_eq!(
                g.attack_candidates().contains(&id),
                desc.contains("haste"),
                "{name}"
            );
            for w in [
                "flying",
                "deathtouch",
                "trample",
                "reach",
                "haste",
                "lifelink",
                "vigilance",
                "defender",
                "prowess",
            ] {
                assert_eq!(
                    c.keywords
                        .iter()
                        .any(|kw| format!("{kw:?}").to_lowercase() == w),
                    desc.contains(w),
                    "{name} {w}"
                );
            }
        }
        let before_hand = g.player(A).hand.clone();
        let before_grave = g.player(A).graveyard.clone();
        if !land && !draw && !casts && !taps {
            assert!(before_hand.is_empty(), "{name}");
            assert_eq!(before_grave.len(), usize::from(!(creature || vehicle) || dies), "{name}");
        }
        bounce(&mut g, ids[0]);
        assert_eq!(tokens(&g).len(), expected - 1);
        assert_eq!(g.player(A).hand, before_hand, "{name}");
        assert_eq!(g.player(A).graveyard, before_grave, "{name}");
        count += 1;
        support::record(p.name);
    }
    assert!(count >= 75 && generators.len() >= 46);
    println!(
        "checked {count} spells and {} types of tokens",
        generators.len()
    );
}

#[test]
fn caster_cannot_sacrifice_a_token_no_longer_controlled() {
    let mut db = catalog_db(&["Name:Trial Steal\nManaCost:0\nTypes:Instant\nA:SP$ GainControl | ValidTgts$ Creature | LoseControl$ EOT"]);
    let mut tested = 0;
    for p in CARDS
        .iter()
        .filter(|p| matches!(p.name, "Feral Lightning" | "Tidal Wave" | "Thatcher Revolt"))
    {
        tested += 1;
        let lands = token_mana::lands(&p.script.lines().nth(1).unwrap()[9..]);
        let mut g = scenario::build(
            &mut db,
            &serde_json::from_value(json!({
                "name":p.name,"players":[{"hand":[p.name],"battlefield":lands,"library":["Island"]},
                {"hand":["Trial Steal"],"library":["Swamp"]}],
                "start":{"active":0,"turn":4,"phase":"main1"}
            }))
            .unwrap(),
        )
        .unwrap();
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        resolve(&mut g);
        let first = tokens(&g)[0];
        pass(&mut g);
        g.submit(
            B,
            Action::cast(g.player(B).hand[0], vec![Target::Object(first)]),
        )
        .unwrap();
        resolve(&mut g);
        assert_eq!(g.obj(first).controller, B);
        for _ in 0..40 {
            if g.step == mtg_engine::Step::End {
                break;
            }
            let (who, act) = scenario::default_answer(&g).unwrap();
            g.submit(who, act).unwrap();
        }
        assert_eq!(g.step, mtg_engine::Step::End);
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.stack[0].controller, A);
        resolve(&mut g);
        let survive = if p.name == "Feral Lightning" {
            vec![]
        } else {
            vec![first]
        };
        assert_eq!(tokens(&g), survive, "{}", p.name);
    }
    assert_eq!(tested, 3);
}
