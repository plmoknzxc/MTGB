use super::*;

// Deliberately independent of the script selector parser. Both players have
// duplicate identities, nonmatching card types and both sides of each MV limit.
const POOL: &[&str] = &[
    BEAR,
    RIDER,
    RITE,
    RELIC,
    "Forest",
    "Probe Gate",
    KILL,
    GAIN,
    "Yard Three",
    "Yard Four",
    "Yard Two",
    "Yard One",
    "Yard Arcane",
    "Sample Sword",
    "Trial Land Aura",
    "Yard Tribes",
    "Module Wizard",
    "Probe Enemy",
    "Module Green",
];

pub(super) fn setup(state: &mut serde_json::Value, empty: bool) {
    if !empty {
        for i in 0..2 {
            state["players"][i]["graveyard"] = json!(POOL.repeat(2));
        }
    }
    state["players"][1]["hand"] = json!(["Module Exile"]);
}

fn printing_script_has_zombie(name: &str) -> bool {
    CARDS
        .iter()
        .find(|p| p.name == name)
        .unwrap()
        .script
        .lines()
        .nth(2)
        .unwrap()
        .split_whitespace()
        .any(|t| t == "Zombie")
}

pub(super) fn candidates(g: &Game, filter: &str, source: ObjectId) -> Vec<Target> {
    let mut result = Vec::new();
    for seat in [A, B] {
        if (filter.contains("YouOwn") && seat != A) || (filter.contains("OppOwn") && seat != B) {
            continue;
        }
        for &id in &g.player(seat).graveyard {
            if filter.contains("Other") && g.obj(source).moved_to == Some(id) {
                continue;
            }
            let name = g.obj(id).card.name.as_str();
            let creature = matches!(
                name,
                BEAR | RIDER
                    | "Yard Three"
                    | "Yard Four"
                    | "Yard Tribes"
                    | "Module Wizard"
                    | "Probe Enemy"
                    | "Module Green"
            );
            let artifact = matches!(
                name,
                RIDER | RELIC | "Yard One" | "Yard Two" | "Sample Sword"
            );
            let spell = matches!(name, KILL | GAIN | "Yard Arcane");
            let enchant = matches!(name, RITE | "Trial Land Aura");
            let land = matches!(name, "Forest" | "Probe Gate");
            let yes = match filter {
                "Card" | "Card.YouOwn" | "Card.OppOwn" => true,
                "Creature" | "Creature.YouOwn" | "Creature.Other+YouOwn" | "Creature.OppOwn" => {
                    creature
                }
                "Artifact.YouOwn" | "Artifact.YouOwn+Other" => artifact,
                "Artifact.YouOwn+cmcLE1" => artifact && name != "Yard Two",
                "Creature.YouOwn+cmcLE2" => creature && !matches!(name, "Yard Three" | "Yard Four"),
                "Creature.YouOwn+cmcLE3" => creature && name != "Yard Four",
                "Permanent.YouOwn+cmcLE3" => !spell && name != "Yard Four",
                "Permanent.YouOwn" => !spell,
                "Enchantment.YouOwn" => enchant,
                "Land" => land,
                "Land.Basic+YouOwn" => name == "Forest",
                "Creature.Artifact+YouOwn" => creature && artifact,
                "Card.nonCreature+nonLand+YouOwn" => !creature && !land,
                "Artifact.YouOwn,Creature.YouOwn" => artifact || creature,
                "Creature.YouOwn,Enchantment.YouOwn" => creature || enchant,
                "Instant.YouOwn,Sorcery.YouOwn" => spell,
                "Artifact,Instant,Sorcery" => artifact || spell,
                "Card.Green+YouOwn" => name == "Module Green",
                "Card.Arcane+YouOwn" => name == "Yard Arcane",
                "Aura.YouOwn,Equipment.YouOwn" => {
                    matches!(name, "Trial Land Aura" | "Sample Sword")
                }
                "Creature.Vampire+YouOwn,Creature.Wizard+YouOwn" => {
                    matches!(name, "Module Wizard" | "Probe Enemy")
                }
                // A dying Zombie may target itself unless the effect says "another".
                "Zombie.YouOwn" => {
                    name == "Yard Tribes"
                        || (g.obj(source).moved_to == Some(id) && printing_script_has_zombie(name))
                }
                "Knight.YouOwn" | "Elf.YouOwn+Other" | "Card.Goblin+YouOwn" => {
                    name == "Yard Tribes"
                }
                _ => panic!("missing yard fixture {filter}"),
            };
            if yes {
                result.push(Target::Object(id));
            }
        }
    }
    result
}

pub(super) fn result(mut g: Game, mut gone: Game, p: &Printing, dest: ObjectId) {
    let owner = g.obj(dest).owner;
    let original = g.clone();
    let op = p.chain.unwrap().ops[0].0;
    let removed = gone.obj(dest).moved_to.unwrap();
    assert!(gone.player(owner).exile.contains(&removed));
    if !gone.stack.is_empty() {
        resolve(&mut gone);
    }
    assert!(gone.stack.is_empty() && gone.player(owner).exile.contains(&removed));
    assert_eq!(gone.battlefield, original.battlefield);
    assert_eq!(gone.player(A).hand, original.player(A).hand);
    assert_eq!(gone.player(owner).library, original.player(owner).library);
    target_chain::resolve_chosen(&mut g, p, dest);
    assert!(g.stack.is_empty());
    let moved = g.obj(dest).moved_to.unwrap();
    assert_eq!(g.obj(moved).owner, owner);
    assert_eq!(g.obj(moved).card.name, original.obj(dest).card.name);
    for seat in [A, B] {
        for &id in &original.player(seat).graveyard {
            assert_eq!(g.player(seat).graveyard.contains(&id), id != dest);
            assert_eq!(gone.player(seat).graveyard.contains(&id), id != dest);
        }
    }
    match op {
        "YardPlay" | "YardTapped" => {
            assert!(g.battlefield.contains(&moved));
            assert_eq!(g.obj(moved).controller, A);
            assert_eq!(g.obj(moved).tapped, op == "YardTapped");
        }
        "YardTop" => assert_eq!(g.player(owner).library.last(), Some(&moved)),
        "YardBottom" => assert_eq!(g.player(owner).library.first(), Some(&moved)),
        "YardHand" => assert!(g.player(owner).hand.contains(&moved)),
        "YardExile" => assert!(g.player(owner).exile.contains(&moved)),
        _ => panic!("no assertion for {op}"),
    }
}
