#[path="support/quantity.rs"]
mod quantity;
mod support;

use mtg_engine::card::CounterKind;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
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

fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}

fn count(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}

fn setup(db: &mut CardDb, name: &str, hand: &[&str], actor: PlayerId) -> (Game, ObjectId) {
    let mut state = json!({"name":name,"players":[
        {"battlefield":[name,"Trial Bear","Island"],"library":vec!["Forest";10]},
        {"battlefield":["Trial Bear","Island"],"library":vec!["Forest";10]}],
        "start":{"turn":2,"active":actor.0,"phase":"main1"}});
    state["players"][actor.0 as usize]["hand"] = json!(hand);
    let g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
    let id = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap();
    assert_eq!(count(&g, id), 0);
    assert!(g.stack.is_empty(), "{name} shouldn't see its own entry");
    (g, id)
}

fn play(g: &mut Game, actor: PlayerId, targets: Vec<Target>) {
    let card = g.player(actor).hand[0];
    let action = if g.obj(card).card.name == "Forest" {
        g.legal_actions_of_card(actor, card)
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand { .. }))
            .unwrap()
    } else {
        Action::cast(card, targets)
    };
    g.submit(actor, action).unwrap();
}

fn verify(g: &mut Game, source: ObjectId, triggers: usize, amount: i32, below: usize) {
    let name = g.obj(source).card.name.to_owned();
    let (p, t) = g.obj(source).card.pt.unwrap();
    assert_eq!(g.stack.len(), triggers + below, "{name} trigger count");
    for i in 0..triggers {
        let top = g.stack.last().unwrap();
        assert_eq!(top.source, source, "{name}");
        assert!(top.ctx.more.as_ref().is_some_and(|m| m.triggered), "{name}");
        assert_eq!(
            count(g, source),
            amount * i as i32,
            "{name} before resolving"
        );
        resolve(g);
    }
    assert_eq!(g.stack.len(), below, "{name}");
    let n = amount * triggers as i32;
    assert_eq!(count(g, source), n, "{name}");
    let c = g.card_view(source);
    assert_eq!((c.power, c.toughness), (Some(p + n), Some(t + n)), "{name}");
}

fn combat(db: &mut CardDb, name: &str, n: i32, double: bool) {
    for block in [true, false] {
        let (mut g, id) = setup(db, name, &[], A);
        let defender = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).owner == B && g.obj(id).card.name == "Trial Bear")
            .unwrap();
        let power = g.obj(id).card.pt.unwrap().0;
        let mut hits = 0;
        for _ in 0..120 {
            if g.active == B {
                break;
            }
            let (who, a) = match g.pending() {
                Decision::DeclareAttackers { .. } => (
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(B))],
                    },
                ),
                Decision::DeclareBlockers { .. } => (
                    B,
                    Action::DeclareBlockers {
                        blocks: if block { vec![(defender, id)] } else { vec![] },
                    },
                ),
                Decision::Priority { .. } if !g.stack.is_empty() => {
                    assert_eq!(g.stack.last().unwrap().source, id);
                    assert_eq!(count(&g, id), hits * n);
                    resolve(&mut g);
                    hits += 1;
                    continue;
                }
                _ => scenario::default_answer(&g).unwrap(),
            };
            g.submit(who, a).unwrap();
        }
        assert_eq!(g.active, B);
        assert_eq!(
            hits,
            if block {
                0
            } else if double {
                2
            } else {
                1
            },
            "{name}"
        );
        assert_eq!(count(&g, id), hits * n, "{name}");
        assert_eq!(
            g.player(B).life,
            20 - hits * power - if hits == 2 { n } else { 0 },
            "{name}"
        );
    }
}

#[test]
fn a_recast_source_does_not_receive_the_old_counter() {
    let mut db = catalog_db(&[]);
    let state = serde_json::from_value(json!({
        "name":"source leaves and returns","players":[
            {"hand":["Divination","Unsummon"], "battlefield":["Faerie Vandal","Island","Island","Island","Island","Island","Island"],
             "library":vec!["Forest";6]},
            {"library":["Island"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(&mut db, &state).unwrap();
    let locate = |g: &Game| {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == "Faerie Vandal")
            .unwrap()
    };
    let old = locate(&g);
    play(&mut g, A, vec![]);
    resolve(&mut g);
    assert_eq!(g.stack.len(), 1);
    assert_eq!(g.stack[0].source, old);
    play(&mut g, A, vec![Target::Object(old)]);
    resolve(&mut g);
    let returned = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == "Faerie Vandal")
        .unwrap();
    g.submit(A, Action::cast(returned, vec![])).unwrap();
    resolve(&mut g);
    assert_eq!(g.stack.len(), 1);
    let fresh = locate(&g);
    resolve(&mut g);
    assert!(g.stack.is_empty());
    assert_eq!(count(&g, fresh), 0);
    assert_eq!(g.card_view(fresh).power, Some(1));
}

#[test]
fn only_the_printed_event_grows_the_source() {
    let mut scaled = catalog_db(&[]);
    for card in CARDS {
        if let Some(route)=quantity::path(card).filter(|r|r.contains(":enter.counter.")){
            quantity::verify(&mut scaled,card,route);
            support::record(card.name);
        }
    }
    let mut db = catalog_db(&[
        "Name:Trial Bear\nManaCost:0\nTypes:Creature Bear\nPT:0/12\nK:Flying",
        "Name:Trial Visitor\nManaCost:0\nTypes:Creature Ally Human Zombie Angel Elf\nPT:2/2",
        "Name:Trial Stone\nManaCost:0\nTypes:Artifact",
        "Name:Trial Rite\nManaCost:0\nTypes:Enchantment",
        "Name:Trial Gain\nManaCost:0\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 5",
        "Name:Trial Study\nManaCost:0\nTypes:Sorcery\nA:SP$ Draw | NumCards$ 3",
        "Name:Trial Touch\nManaCost:0\nTypes:Instant\nA:SP$ Untap | ValidTgts$ Creature",
    ]);
    let mut tested = 0;
    for card in CARDS
        .iter()
        .filter(|c| c.chain.is_none() && !c.self_trigger.is_empty() && c.script.contains("DB$ PutCounter "))
    {
        let name = card.name;
        let rule = card
            .script
            .split_once("Oracle:")
            .unwrap()
            .1
            .rsplit("\\n")
            .next()
            .unwrap();
        let amount = if rule.contains("put three") {
            3
        } else if rule.contains("put two") {
            2
        } else {
            1
        };
        assert_eq!(
            card.self_trigger,
            format!("在此生物上放置{amount}个+1/+1指示物。")
        );
        if rule.contains("combat damage to a player") {
            combat(
                &mut db,
                name,
                amount,
                card.script.contains("K:Double Strike"),
            );
        } else if rule.contains("gain life") || rule.contains("draw ") {
            let life = rule.contains("gain life");
            let spell = if life { "Trial Gain" } else { "Trial Study" };
            for actor in [A, B] {
                let (mut g, id) = setup(&mut db, name, &[spell], actor);
                play(&mut g, actor, vec![]);
                assert_eq!(g.stack.len(), 1, "{name}");
                resolve(&mut g);
                let triggers = if actor == B {
                    0
                } else if rule.contains("draw a card") {
                    3
                } else {
                    1
                };
                if triggers > 1 && matches!(g.pending(), Decision::PickOptions { .. }) {
                    let (p, a) = scenario::default_answer(&g).unwrap();
                    g.submit(p, a).unwrap();
                }
                verify(&mut g, id, triggers, amount, 0);
            }
        } else if rule.contains(" enters,") {
            let visitor = if rule.contains("a land") {
                "Forest"
            } else if rule.contains("artifact") {
                "Trial Stone"
            } else {
                "Trial Visitor"
            };
            for actor in [A, B] {
                for spell in [visitor, "Trial Bear"] {
                    let (mut g, id) = setup(&mut db, name, &[spell], actor);
                    play(&mut g, actor, vec![]);
                    if spell != "Forest" {
                        assert_eq!(g.stack.len(), 1, "{name}");
                        resolve(&mut g);
                    }
                    let hit = (actor == A || rule.contains("another Elf enters"))
                        && (spell == visitor || rule.contains("another creature you control"));
                    verify(&mut g, id, usize::from(hit), amount, 0);
                }
            }
        } else if rule.contains("second spell") {
            for actor in [A, B] {
                let (mut g, id) = setup(&mut db, name, &["Trial Stone"; 3], actor);
                for i in 1..=3 {
                    play(&mut g, actor, vec![]);
                    if i < 3 {
                        verify(&mut g, id, usize::from(i == 2 && actor == A), amount, 1);
                    }
                    assert_eq!(g.stack.len(), 1, "{name}");
                    resolve(&mut g);
                }
                assert_eq!(count(&g, id), if actor == A { amount } else { 0 }, "{name}");
            }
        } else {
            let heroic = rule.contains("targets this creature");
            for actor in [A, B] {
                for spell in [
                    "Trial Touch",
                    "Trial Stone",
                    "Trial Rite",
                    "Trial Visitor",
                    "Trial Study",
                ] {
                    let (mut g, id) = setup(&mut db, name, &[spell], actor);
                    let target = spell == "Trial Touch";
                    play(
                        &mut g,
                        actor,
                        if target {
                            vec![Target::Object(id)]
                        } else {
                            vec![]
                        },
                    );
                    let hit = if rule.contains("a player casts") {
                        true
                    } else if actor == B {
                        false
                    } else if heroic {
                        target
                    } else if rule.contains("noncreature") {
                        spell != "Trial Visitor"
                    } else if rule.contains("instant or sorcery") {
                        target || spell == "Trial Study"
                    } else if rule.contains("enchantment spell") {
                        spell == "Trial Rite"
                    } else {
                        panic!("{name} {rule}")
                    };
                    verify(&mut g, id, usize::from(hit), amount, 1);
                }
            }
            if heroic {
                let (mut g, id) = setup(&mut db, name, &["Trial Touch"], A);
                let other = *g
                    .battlefield
                    .iter()
                    .find(|&&i| g.obj(i).card.name == "Trial Bear")
                    .unwrap();
                play(&mut g, A, vec![Target::Object(other)]);
                verify(&mut g, id, 0, amount, 1);
            }
        }
        support::record(name);
        tested += 1;
    }
    assert!(tested > 0);
    println!("checked {tested} growth triggers");
}
