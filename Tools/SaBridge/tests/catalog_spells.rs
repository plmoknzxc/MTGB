#[path="support/quantity.rs"]
mod quantity;
mod support;
#[path = "support/token_mana.rs"]
mod token_mana;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use serde_json::json;

use mtgb_sa::*;

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("unexpected {:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

// The expected sets come from printed text, not from SA's ValidCards parser.
fn check_destroy_all(db: &mut CardDb, p: &Printing, mana: &[&str]) {
    let battlefield = [
        "Test Object",
        "Test Relic",
        "Runeclaw Bear",
        "Test Goblin",
        "Test Knight",
        "Test Scout",
        "Test Mist",
        "Test Idol",
        "Test Quarry",
        "Test Stone",
        "Plains",
        "Island",
        "Forest",
        "Tundra",
        "Snow-Covered Forest",
    ];
    let fixture = serde_json::from_value(json!({"name":p.zh,"players":[
        {"hand":[p.name],"battlefield":([mana,&battlefield].concat()),"library":["Island","Island"]},
        {"battlefield":battlefield,"library":["Island","Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}}))
    .unwrap();
    let a = PlayerId(0);
    let mut start = scenario::build(db, &fixture).unwrap();
    let spell = start.player(a).hand[0];
    start.submit(a, Action::cast(spell, vec![])).unwrap();
    assert_eq!(start.stack.len(), 1);
    assert_eq!(
        start
            .battlefield
            .iter()
            .filter(|&&id| start.obj(id).owner == a && start.obj(id).tapped)
            .count(),
        mana.len()
    );
    assert!(start.stack[0].targets.iter().flatten().next().is_none());
    let text = p
        .face_script(false)
        .split_once("Oracle:")
        .unwrap()
        .1
        .trim()
        .split(r"\n")
        .find(|s| s.starts_with("Destroy "))
        .unwrap();
    let rule = text
        .split_once('.')
        .unwrap()
        .0
        .strip_prefix("Destroy ")
        .unwrap();
    let no_regen = text.ends_with("They can't be regenerated.");
    let mut hits = 0;
    for shield in [false, true] {
        let mut g = start.clone();
        for &id in &start.battlefield {
            let obj = std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]);
            if obj.def.name == "Test Knight" {
                obj.tapped = true;
            }
            if shield {
                obj.regen_shields = 1;
            }
        }
        pass(&mut g);
        pass(&mut g);
        assert!(g.stack.is_empty());
        assert!(g
            .player(a)
            .graveyard
            .iter()
            .any(|&id| g.obj(id).card.name == p.name));
        assert_eq!((g.player(a).life, g.player(PlayerId(1)).life), (20, 20));
        for &id in &start.battlefield {
            let obj = start.obj(id);
            let enemy = obj.owner != a;
            let name = obj.def.name.as_str();
            let creature = matches!(
                name,
                "Test Object"
                    | "Runeclaw Bear"
                    | "Test Goblin"
                    | "Test Knight"
                    | "Test Stone"
                    | "Test Scout"
            );
            let artifact = matches!(
                name,
                "Test Object" | "Test Relic" | "Test Idol" | "Test Quarry"
            );
            let land = matches!(
                name,
                "Plains"
                    | "Island"
                    | "Forest"
                    | "Swamp"
                    | "Mountain"
                    | "Tundra"
                    | "Test Quarry"
                    | "Snow-Covered Forest"
            );
            let white = matches!(name, "Test Knight" | "Test Idol");
            let hit = match rule {
                "all creatures" => creature,
                "all creatures and lands" => creature || land,
                "all lands" => land,
                "all Islands" => matches!(name, "Island" | "Tundra"),
                "all Plains" => matches!(name, "Plains" | "Tundra"),
                "all Forests" => matches!(name, "Forest" | "Snow-Covered Forest"),
                "all nonbasic lands" => matches!(name, "Tundra" | "Test Quarry"),
                "all artifacts" => artifact,
                "all artifacts and enchantments" => artifact || name == "Test Mist",
                "all artifacts, creatures, and lands" => artifact || creature || land,
                "all enchantments" => matches!(name, "Test Object" | "Test Mist"),
                "all white permanents" => white,
                "all nonland permanents" => !land,
                "all nonland permanents your opponents control" => !land && enemy,
                "all nonartifact permanents" => !artifact,
                "all creatures you don't control" => creature && enemy,
                "all nonartifact creatures" => creature && !artifact,
                "all nonenchantment creatures" => creature && name != "Test Object",
                "all white creatures" => creature && white,
                "all nonwhite creatures" => creature && !white,
                "all black creatures" => name == "Test Goblin",
                "all Goblins" => matches!(name, "Test Goblin" | "Test Scout"),
                "all green creatures" => matches!(name, "Runeclaw Bear" | "Test Stone"),
                "all creatures with flying" => name == "Test Object",
                "all tapped creatures" => name == "Test Knight",
                "all creatures with power 4 or greater" => name == "Test Knight",
                "all creatures with toughness 4 or greater" => name == "Test Goblin",
                "all creatures with mana value 3 or less"
                | "each creature with mana value 3 or less" => creature && name != "Test Knight",
                "each nonland artifact with mana value 4 or less" => {
                    matches!(name, "Test Object" | "Test Relic")
                }
                _ => panic!("{} {rule}", p.name),
            } && name != "Test Stone";
            let gone = hit && (!shield || no_regen);
            hits += usize::from(gone);
            assert_eq!(
                !g.battlefield.contains(&id),
                gone,
                "{} {name} enemy={enemy} shield={shield}",
                p.name
            );
            assert_eq!(
                g.player(obj.owner)
                    .graveyard
                    .iter()
                    .any(|&m| g.obj(m).moved_from == Some(id)),
                gone,
                "{} {name}",
                p.name
            );
            if shield && hit && !gone {
                assert!(g.obj(id).tapped);
                assert_eq!(g.obj(id).regen_shields, 0);
            }
        }
    }
    assert!(hits > 0, "{} empty fixture", p.name);
}

fn check_mass_damage(db: &mut CardDb, p: &Printing, lands: &[&str]) {
    let a = PlayerId(0);
    let b = PlayerId(1);
    let walker = "Teferi, Hero of Dominaria";
    let group = [
        "Test Object",
        "Test Scout",
        "Test Sailor",
        "Test Dragon",
        "Test Stone",
        "Test Knight",
        walker,
        "Test Relic",
    ];
    let state = serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":[p.name],"battlefield":([lands,&group].concat()),"library":["Island","Island"]},
        {"battlefield":group,"library":["Island","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let before = g.clone();
    let spell = g.player(a).hand[0];
    assert!(g.legal_actions_of_card(a,spell).iter().any(|a|matches!(a,Action::Cast {choices,..} if choices.targets.iter().flatten().next().is_none())));
    g.submit(a, Action::cast(spell, vec![])).unwrap();
    assert_eq!(g.stack.len(), 1);
    assert_eq!(
        g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
        lands.len()
    );
    pass(&mut g);
    pass(&mut g);
    assert!(g.stack.is_empty());
    let printed = p.script.split_once("Oracle:").unwrap().1.trim();
    let printed = printed.split_once("\\nFlashback ").map_or(printed, |(effect, _)| effect);
    let printed = printed.split_once("\\nCycling ").map_or(printed, |(effect, _)| effect);
    let (number, scope) = printed
        .split_once(" deals ")
        .unwrap()
        .1
        .split_once(" damage to ")
        .unwrap();
    let damage = number.parse::<i32>().unwrap();
    for who in [a, b] {
        let hit =
            scope.ends_with("and each player.") || who == b && scope.starts_with("each opponent ");
        assert_eq!(
            g.player(who).life,
            if hit { 20 - damage } else { 20 },
            "{} {who:?}",
            p.name
        );
    }
    for &id in &before.battlefield {
        let obj = before.obj(id);
        let name = obj.def.name.as_str();
        let enemy = obj.owner == b;
        if name == walker {
            let hit = scope == "each creature and each planeswalker."
                || enemy && scope.contains("planeswalker they control");
            let loyalty = mtg_engine::card::CounterKind::loyalty();
            let value = obj.counters[&loyalty] - if hit { damage } else { 0 };
            assert_eq!(g.battlefield.contains(&id), value > 0, "{} {name}", p.name);
            if value > 0 {
                assert_eq!(g.obj(id).counters[&loyalty], value, "{} {name}", p.name);
            }
            continue;
        }
        let Some(toughness) = before.card_view(id).toughness else {
            assert!(g.battlefield.contains(&id));
            continue;
        };
        let flying = matches!(name, "Test Dragon" | "Test Object");
        let hit = match scope {
            "each creature."
            | "each creature and each player."
            | "each creature and each planeswalker." => true,
            "each creature your opponents control."
            | "each opponent and each creature they control."
            | "each opponent and each creature and planeswalker they control." => enemy,
            "each nonartifact creature." => name != "Test Object",
            "each non-Dragon creature." => name != "Test Dragon",
            "each non-Pirate creature." => name != "Test Sailor",
            "each creature with flying." | "each creature with flying and each player." => flying,
            "each creature without flying." | "each creature without flying and each player." => !flying,
            "each creature except for creatures you control with flying." => enemy || !flying,
            "each white and/or blue creature." => {
                matches!(name, "Test Object" | "Test Knight" | "Test Sailor")
            }
            _ => panic!("{printed}"),
        };
        let n = if hit { damage } else { 0 };
        let gone = n >= toughness && name != "Test Stone";
        assert_eq!(
            !g.battlefield.contains(&id),
            gone,
            "{} {name} {enemy}",
            p.name
        );
        if gone {
            assert!(g
                .player(obj.owner)
                .graveyard
                .iter()
                .any(|&x| g.obj(x).moved_from == Some(id)));
        } else {
            assert_eq!(g.card_view(id).damage, n, "{} {name} {enemy}", p.name);
        }
    }
}

#[test]
fn cast_and_resolve_every_fixed_spell() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p|p.script).chain([
        "Name:Test Relic\nManaCost:1\nTypes:Artifact",
        "Name:Test Object\nManaCost:1 U\nTypes:Artifact Enchantment Creature Bird\nPT:2/2\nK:Flying",
        "Name:Test Knight\nManaCost:3 W\nTypes:Creature Knight\nPT:4/3",
        "Name:Test Goblin\nManaCost:2 B\nTypes:Creature Goblin\nPT:3/4",
        "Name:Test Scout\nManaCost:R\nTypes:Creature Goblin Scout\nPT:1/1",
        "Name:Test Mist\nManaCost:U\nTypes:Enchantment",
        "Name:Test Idol\nManaCost:4 W\nTypes:Artifact",
        "Name:Test Quarry\nManaCost:no cost\nTypes:Artifact Land",
        "Name:Test Stone\nManaCost:1 G\nTypes:Creature Elemental\nPT:1/1\nK:Indestructible",
        "Name:Test Sailor\nManaCost:W U\nTypes:Creature Pirate\nPT:1/7",
        "Name:Test Dragon\nManaCost:4 R\nTypes:Creature Dragon\nPT:3/7\nK:Flying",
    ]));
    let mut tested = 0;
    let mut sweepers = 0;
    for p in CARDS {
        if p.script.contains("A:SP$ ") {
            if let Some(route)=quantity::path(p) {
                quantity::verify(&mut db,p,route);
                support::record(p.name);
                continue;
            }
        }
        if p.name=="Desperate Ritual" || p.chain.is_some_and(|c|matches!(c.target,"Ritual"|"Restricted") && c.event=="branches103") {
            let red = p.name=="Geosurge";
            let field=if p.name=="Desperate Ritual"{vec!["Mountain";2]}else if red{vec!["Mountain";4]}else{vec!["Swamp","Test Knight"]};
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
                "players":[{"battlefield":field,"hand":[p.name],"library":["Island"]},{"library":["Forest"]}],
                "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let a=PlayerId(0);
            let act=g.legal_actions_of_card(a,g.player(a).hand[0]).into_iter().find(|a|matches!(a,Action::Cast{..})).unwrap();
            g.submit(a,act).unwrap();
            assert_eq!(g.player(a).pool.counts(),[0;6]);
            pass(&mut g);pass(&mut g);
            let pool=if p.name=="Desperate Ritual"{[0,0,0,3,0,0]}else if red{[0,0,0,7,0,0]}else{[0,0,4,0,0,0]};
            assert_eq!(g.player(a).pool.counts(),pool);
            pass(&mut g);pass(&mut g);
            assert_eq!(g.player(a).pool.counts(),[0;6]);
            support::record(p.name);
            continue;
        }
        if p.chain.is_some_and(|c| matches!(c.event,"flashback_spell"|"pairs167"|"scenarios171")) && p.script.contains("A:SP$ DamageAll ") {
            check_mass_damage(&mut db, p, &token_mana::lands(&p.script.lines().nth(1).unwrap()[9..]));
            support::record(p.name);
            continue;
        }
        if p.chain.is_some() {
            continue; // catalog_modular tests whole spell chains
        }
        if !p.damage.is_empty() {
            continue; // catalog_damage tests each varying amount and condition at resolution.
        }
        if !p.removal.is_empty() {
            continue; // catalog_removal and catalog_combat_removal check all eligible targets.
        }
        if p.pump.is_some() {
            continue; // catalog_pump checks stats, abilities, restrictions and cleanup.
        }
        if p.token.is_some() {
            continue; // catalog_tokens tests the source and its generated objects together.
        }
        if p.script.contains("\nManaCost:X ") {
            continue; // catalog_variable exercises multiple X values, including zero.
        }
        if p.script.contains("$ Dig ") || p.name == "Tune the Narrative" {
            continue; // catalog_dig covers the private choices and energy counters.
        }
        if !p.payment.is_empty() && !p.alternate {
            continue;
        } // catalog_cast_cost provides the required payment objects.
        if p.name == "Sink into Stupor" {
            continue; // catalog_modal checks both battlefield and stack targets.
        }
        if p.script.contains("SP$ Scry ") || p.script.contains("SP$ Surveil ") {
            continue;
        } // catalog_arrange
        if p.script.contains("Origin$ Library") {
            continue; // Library decisions and the resulting shuffle are checked by catalog_search.
        }
        if !p
            .script
            .lines()
            .any(|l| matches!(l, "Types:Instant" | "Types:Sorcery"))
        {
            continue;
        }
        let prop = |field: &str| {
            p.script
                .split(" | ")
                .find_map(|v| v.strip_prefix(field))
                .unwrap_or("")
        };
        let number = |field: &str| prop(field).parse::<i32>().unwrap();
        let effect = p
            .script
            .split("A:SP$ ")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        let valid = prop("ValidTgts$ ");
        let sweep = effect == "ChangeZoneAll";
        if effect == "Counter" {
            continue;
        } // catalog_counters covers all filters and payment outcomes.
        let mut lands: Vec<&str> = p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("ManaCost:"))
            .unwrap()
            .split_whitespace()
            .flat_map(|s| match s {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            })
            .collect();
        if matches!(effect, "DestroyAll" | "DamageAll") {
            if effect == "DestroyAll" {
                check_destroy_all(&mut db, p, &lands);
            } else {
                check_mass_damage(&mut db, p, &lands);
            }
            support::record(p.name);
            tested += 1;
            sweepers += 1;
            continue;
        }
        let mut theirs = vec!["Test Object", "Forest", "Forest", "Island"];
        if sweep {
            // Both sides own a creature, an artifact, a land and a multi-type permanent.
            lands.extend(["Test Object", "Runeclaw Bear", "Test Relic"]);
            theirs.extend(["Runeclaw Bear", "Test Relic"]);
        }
        let fixture = serde_json::from_value(json!({
            "name":p.zh,
            "players":[
             {"hand":[p.name],"library":vec!["Forest";10],"battlefield":lands},
             {"library":vec!["Island";10],
               "battlefield":theirs}
            ],
            "start":{"turn":2,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let a = PlayerId(0);
        let b = PlayerId(1);
        let object = g
            .battlefield
            .iter()
            .copied()
            .find(|&id| g.obj(id).def.name == "Test Object")
            .unwrap();
        let land = g
            .battlefield
            .iter()
            .copied()
            .find(|&id| g.obj(id).owner == b && g.obj(id).def.name == "Forest")
            .unwrap();
        let subject = if valid == "Land" { land } else { object };
        let subject_name = g.obj(subject).def.name.clone();
        if valid == "Creature.tapped" {
            std::sync::Arc::make_mut(&mut g.objects[object.0 as usize]).tapped = true;
        }
        let source = g.player(a).hand[0];
        let target = match valid {
            "" => None,
            "Player" | "Player,Planeswalker" | "Opponent" => Some(Target::Player(b)),
            _ => Some(Target::Object(subject)),
        };
        let actions = g.legal_actions_of_card(a, source);
        let chosen=actions.iter().find(|act|matches!(act,Action::Cast{choices,..} if choices.alt.is_none() && choices.targets.iter().flatten().copied().eq(target))).unwrap_or_else(|| panic!("{} {target:?} {actions:?}",p.name));
        if valid.starts_with("Creature") {
            assert!(
                g.check_action(a, &Action::cast(source, vec![Target::Player(b)]))
                    .is_err(),
                "{}",
                p.name
            );
        }
        g.submit(a, chosen.clone())
            .unwrap_or_else(|e| panic!("{} {e}", p.name));
        assert!(g.player(a).hand.is_empty());
        assert_eq!(g.stack.len(), 1);
        if effect == "Mana" {
            assert_eq!(g.player(a).pool.counts(), [0; 6]);
        }
        assert!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).owner == a
                    && g.obj(id).def.types.has(mtg_engine::card::CardType::Land))
                .all(|&id| g.obj(id).tapped),
            "{} unpaid",
            p.name
        );
        pass(&mut g);
        pass(&mut g);
        assert!(g.stack.is_empty(), "{}", p.name);
        assert!(
            matches!(g.pending(), Decision::Priority { .. }),
            "{}",
            p.name
        );
        if p.script.contains("\\nDraw a card.") {
            assert_eq!(
                g.player(a).hand.len(),
                1,
                "{} must draw after the primary effect",
                p.name
            );
        }
        let recipient = if target.is_none() { a } else { b };
        let zone_has = |ids: &[_]| ids.iter().any(|&id| g.obj(id).def.name == subject_name);
        match effect {
            "Mana" => {
                let mut expected = [0; 6];
                for unit in p
                    .script
                    .split_once("Oracle:Add ")
                    .unwrap()
                    .1
                    .trim()
                    .trim_end_matches('.')
                    .split('{')
                    .skip(1)
                {
                    expected["WUBRG".find(unit.strip_suffix('}').unwrap()).unwrap()] += 1;
                }
                assert_eq!(g.player(a).pool.counts(), expected, "{}", p.name);
                assert_eq!(g.player(b).pool.counts(), [0; 6]);
                assert_eq!(g.player(a).graveyard.len(), 1);
                pass(&mut g);
                pass(&mut g);
                assert_eq!(g.player(a).pool.counts(), [0; 6], "{} after main", p.name);
            }
            "ChangeZoneAll" => {
                sweepers += 1;
                let rules = p.script.split("Oracle:").nth(1).unwrap();
                for (player, field) in [(a, &lands), (b, &theirs)] {
                    let seat = g.player(player);
                    let zone = if rules.starts_with("Return") {
                        &seat.hand
                    } else if rules.starts_with("Exile") {
                        &seat.exile
                    } else {
                        &seat.graveyard
                    };
                    let mut removed = Vec::new();
                    let mut survivors = Vec::new();
                    for &name in field {
                        let creature = matches!(name, "Test Object" | "Runeclaw Bear");
                        let artifact = matches!(name, "Test Object" | "Test Relic");
                        let hit = rules.contains("permanents")
                            || (creature && rules.contains("creatures"))
                            || (artifact && rules.contains("artifacts"))
                            || (name == "Test Object" && rules.contains("enchantments"))
                            || (!creature && !artifact && rules.contains("lands"));
                        if hit {
                            removed.push(name);
                        } else {
                            survivors.push(name);
                        }
                    }
                    let mut gone: Vec<_> = zone
                        .iter()
                        .map(|&id| g.obj(id).def.name.as_str())
                        .filter(|&name| name != p.name)
                        .collect();
                    let mut stayed: Vec<_> = g
                        .battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).owner == player)
                        .map(|&id| {
                            let name = g.obj(id).def.name.as_str();
                            name
                        })
                        .collect();
                    removed.sort();
                    survivors.sort();
                    gone.sort();
                    stayed.sort();
                    assert_eq!(removed, gone, "{} {player:?}", p.name);
                    assert_eq!(survivors, stayed, "{} {player:?}", p.name);
                    assert_eq!(seat.life, 20);
                }
            }
            "Destroy" => assert!(zone_has(&g.player(b).graveyard), "{}", p.name),
            "ChangeZone" => {
                let zone = if prop("Destination$ ") == "Hand" {
                    &g.player(b).hand
                } else {
                    &g.player(b).exile
                };
                assert!(zone_has(zone), "{}", p.name);
            }
            "Pump" => {
                let c = g.card_view(subject);
                assert_eq!(c.power, Some(2 + number("NumAtt$ ")), "{}", p.name);
                assert_eq!(c.toughness, Some(2 + number("NumDef$ ")), "{}", p.name);
            }
            "DealDamage" => {
                let n = number("NumDmg$ ");
                if target == Some(Target::Player(b)) {
                    assert_eq!(g.player(b).life, 20 - n, "{}", p.name);
                } else if n >= 2 {
                    assert!(zone_has(&g.player(b).graveyard), "{}", p.name);
                } else {
                    assert_eq!(g.card_view(subject).damage, n, "{}", p.name);
                }
            }
            "Mill" => {
                let count = number("NumCards$ ") as usize;
                assert_eq!(g.player(b).graveyard.len(), count, "{}", p.name);
                assert_eq!(g.player(b).library.len(), 10 - count, "{}", p.name);
            }
            "Draw" => assert_eq!(
                g.player(recipient).hand.len() as i32,
                number("NumCards$ "),
                "{}",
                p.name
            ),
            "GainLife" => assert_eq!(
                g.player(recipient).life,
                20 + number("LifeAmount$ "),
                "{}",
                p.name
            ),
            _ => panic!("{}", p.name),
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested > 0 && sweepers > 0);
    println!("Including {sweepers} battlefield-wide spells");
    println!("Checked {tested} spells with legal actions, payment, stack and resolution");
}
