#[path="support/scenarios171.rs"]
mod scenarios171;
#[path="support/component_cases.rs"]
mod component_cases;
mod support;
#[path="support/attack_tokens170.rs"]
mod attack_tokens170;
#[path = "support/token_mana.rs"]
mod token_mana;
#[path = "support/resource_tokens.rs"]
mod resource_tokens;

use mtg_engine::card::CardType;
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target};
use serde_json::json;

use mtgb_sa::*;
const A: PlayerId = PlayerId(0);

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

#[test]
fn artifact_token_costs_and_effects() {
    let mut db = catalog_db(&[
 "Name:Module Evict\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent",
 "Name:Module Clear\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
 "Name:Module Instant\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
 "Name:Module Relic\nManaCost:0\nTypes:Artifact",
 "Name:Module Rite\nManaCost:0\nTypes:Enchantment",

        "Name:Trial Break\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
        "Name:Trial Cantrip\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
        "Name:Trial Mark\nManaCost:0\nTypes:Instant\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 1",
        "Name:Trial Cog\nManaCost:1\nTypes:Artifact",
        "Name:Trial Lever\nManaCost:0\nTypes:Enchantment\nA:AB$ GainLife | Cost$ 1 | LifeAmount$ 1 | Defined$ You",
        "Name:Trial Aura\nManaCost:1\nTypes:Enchantment",
    ]);
    let mut count = 0;
    for p in CARDS {
        let Some(t) = p.token else { continue };
        if p.chain.is_some_and(|c|c.event=="scenarios171") {
            if !(!t.script.contains("\nPT:")){continue;}
            if !component_cases::verify(&mut db,p){scenarios171::verify(&mut db,p);}
            support::record(p.name);
            count+=1;
            continue;
        }
        if matches!(p.name,"Careening Mine Cart"|"Goldlust Triad")  {
            attack_tokens170::attack_tokens(&mut db,p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if t.script.contains("\nPT:") || matches!(t.key,"new_planet"|"c_land_forest") || p.script.contains("A:SP$ Counter ") {
            continue;
        }
        if p.chain.is_some_and(|c| c.event=="token_event") {
            resource_tokens::verify(&mut db,p);
            count += 1;
            support::record(p.name);
            continue;
        }
        let name = p.name;
        let dies = p.script.contains("When this creature dies,");
        let cost = p
            .script
            .lines()
            .nth(1)
            .unwrap()
            .strip_prefix("ManaCost:")
            .unwrap();
        let lands: Vec<_> = cost
            .split_whitespace()
            .flat_map(|m| match m {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        let build = |db: &mut mtg_engine::CardDb, extra: usize, orb: bool| {
            let mut mana = lands.clone();
            mana.extend(vec!["Forest"; extra]);
            if orb {
                mana.push("Torpor Orb")
            }
            let state = serde_json::from_value(json!({"name":name,"players":[
              {"hand":[name,"Savannah Lions"],"battlefield":mana,"library":["Island","Plains"]},
              {"hand":["Murder","Unsummon"],"battlefield":["Swamp","Swamp","Swamp","Island"],"library":["Island","Island"]}],
              "start":{"turn":2,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut g = scenario::build(db, &state).unwrap();
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            resolve(&mut g);
            assert!(tokens(&g).is_empty());
            if dies {
                assert!(g.stack.is_empty(), "{name} on entry");
                let source = *g
                    .battlefield
                    .iter()
                    .find(|&&id| g.obj(id).card.name == name)
                    .unwrap();
                pass(&mut g);
                let b = PlayerId(1);
                let mut returned = g.clone();
                returned
                    .submit(
                        b,
                        Action::cast(g.player(b).hand[1], vec![Target::Object(source)]),
                    )
                    .unwrap();
                resolve(&mut returned);
                assert!(
                    returned.stack.is_empty() && tokens(&returned).is_empty(),
                    "{name} on bounce"
                );
                g.submit(
                    b,
                    Action::cast(g.player(b).hand[0], vec![Target::Object(source)]),
                )
                .unwrap();
                resolve(&mut g);
                assert_eq!(g.stack.len(), 1, "{name} on death");
                assert_eq!(g.stack[0].source, source);
                assert_eq!(g.stack[0].controller, A);
                assert!(tokens(&g).is_empty());
                resolve(&mut g);
                assert!(!tokens(&g).is_empty(), "{name} despite Torpor Orb");
            } else if orb {
                assert!(g.stack.is_empty());
            } else {
                resolve(&mut g);
            }
            g
        };
        build(&mut db, 0, true);
        let mut g = build(&mut db, 0, false);
        let n = if p.script.contains("create two ") {
            2
        } else {
            1
        };
        let ids = tokens(&g);
        assert_eq!(ids.len(), n, "{name}");
        let id = ids[0];
        assert!(g.obj(id).def.types.has(CardType::Artifact));
        assert!(!g.is_creature(id));
        let activate = |g: &Game, id| {
            g.legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
        };
        match g.obj(id).card.name.as_str() {
            "Treasure Token" => {
                let choices = g.legal_mana_actions(A, &|source| source == id);
                assert_eq!(choices.len(), 5, "{name}");
                for a in choices {
                    let mut manual = g.clone();
                    manual.submit(A, a).unwrap();
                    assert!(manual.stack.is_empty() && !tokens(&manual).contains(&id));
                    assert_eq!(tokens(&manual).len(), n - 1);
                }
                // Every land was used casting the source. A white payment must consume exactly one Treasure.
                g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                    .unwrap_or_else(|e| panic!("{name} auto: {e}"));
                assert_eq!(tokens(&g).len(), n - 1);
                resolve(&mut g);
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&i| g.obj(i).card.name == "Savannah Lions"));
            }
            "Clue Token" | "Food Token" => {
                assert!(activate(&g, id).is_none());
                let short = build(&mut db, 1, false);
                assert!(activate(&short, tokens(&short)[0]).is_none());
                let mut paid = build(&mut db, 2, false);
                let src = tokens(&paid)[0];
                let food = paid.obj(src).card.name == "Food Token";
                let a = activate(&paid, src).unwrap_or_else(|| panic!("{name} cannot activate"));
                paid.submit(A, a).unwrap();
                assert!(!tokens(&paid).contains(&src));
                assert_eq!(tokens(&paid).len(), n - 1);
                assert_eq!(paid.stack.len(), 1);
                assert_eq!(paid.player(A).life, 20);
                assert_eq!(paid.player(A).hand.len(), 1);
                resolve(&mut paid);
                assert_eq!(paid.player(A).life, if food { 23 } else { 20 });
                assert_eq!(paid.player(A).hand.len(), if food { 1 } else { 2 });
                assert_eq!(paid.player(A).graveyard.len(), usize::from(dies));
            }
            other => panic!("{name}: {other}"),
        }
        count += 1;
        support::record(p.name);
    }
    assert!(count >= 15);
    println!("checked {count} artifact token sources");
}
