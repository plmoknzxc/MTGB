use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target};
use mtgb_sa::Printing;
use serde_json::json;
use std::sync::OnceLock;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
pub fn path(p: &Printing) -> Option<&'static str> {
    static CASES: OnceLock<serde_json::Value> = OnceLock::new();
    CASES
        .get_or_init(|| {
            let mut data: serde_json::Value =
                serde_json::from_str(include_str!("../../scenarios180.json")).unwrap();
            let extra: serde_json::Value =
                serde_json::from_str(include_str!("../../scenarios181.json")).unwrap();
            data.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            data
        })
        .get(p.name)
        .map(|v| v[1][0].as_str().unwrap())
}
fn step(g: &mut Game) {
    let (p, a) = scenario::default_answer(g).unwrap();
    g.submit(p, a).unwrap();
}
fn change(x: i32, v: &str) -> i32 {
    match v {
        "X" | "+X" => x,
        "-X" => -x,
        "0" => 0,
        _ => panic!(),
    }
}
fn unit(noun: &str) -> &'static str {
    match noun {
        "Card" | "Permanent" | "Land" => "Island",
        "Forest" => "Forest",
        "Swamp" => "Swamp",
        "Island" => "Island",
        "Mountain" => "Mountain",
        "Plains" => "Plains",
        "Gate" => "Azorius Guildgate",
        "Desert" => "Painted Bluffs",
        "Artifact" | "Equipment" => "Bone Saw",
        "Sorcery" => "Divination",
        "Instant" => "Holy Day",
        "Enchantment" => "Glorious Anthem",
        "Creature" => "Runeclaw Bear",
        "Elf" => "Llanowar Elves",
        "Illusion" => "Blind Phantasm",
        "Vampire" => "Barony Vampire",
        "Wizard" => "Alabaster Mage",
        "Rat" => "Muck Rats",
        "Goblin" => "Raging Goblin",
        "Spirit" => "Lantern Kami",
        "Bird" => "Suntail Hawk",
        "Human" => "Eager Cadet",
        "Zombie" => "Scathe Zombies",
        _ => panic!("unknown noun {noun}"),
    }
}
pub fn verify(db: &mut CardDb, p: &Printing, route: &str) {
    let (_, path) = route.split_once(':').unwrap();
    let (metric, result) = path.split_once(':').unwrap();
    let (selector, math) = metric.rsplit_once('.').unwrap();
    let (scope, noun) = selector.split_once('.').unwrap_or((selector, ""));
    let op: Vec<_> = result.split('.').collect();
    let mode = op[0];
    let action = op[1];
    let types = p
        .script
        .lines()
        .nth(2)
        .unwrap()
        .strip_prefix("Types:")
        .unwrap();
    let is = |key: &str| types.split_whitespace().any(|v| v == key);
    let raw = p
        .script
        .lines()
        .nth(1)
        .unwrap()
        .strip_prefix("ManaCost:")
        .unwrap();
    // Deliberately unequal counts on both sides and unrelated negative controls.
    let samples: &[usize] = if scope == "paid" {
        &[0, 1, 2, 3]
    } else {
        &[0, 2, 3]
    };
    for &copies in samples {
        let count = copies as i32;
        let mut mine = vec!["Gigantosaurus"];
        let mut other = vec!["Gigantosaurus"];
        let mut own_yard = Vec::new();
        let mut enemy_yard = Vec::new();
        let mut hand = vec![p.name];
        let mut life = 20;
        let mut basics = vec![];
        for sym in raw.split_whitespace() {
            match sym {
                "X" if scope == "paid" => basics.extend(vec!["Plains"; copies]),
                "G" => basics.push("Forest"),
                "U" => basics.push("Island"),
                "B" => basics.push("Swamp"),
                "R" => basics.push("Mountain"),
                "W" => basics.push("Plains"),
                n => basics.extend(vec!["Plains"; n.parse().unwrap()]),
            }
        }
        if action != "discount" {
            mine.extend(basics.clone())
        }
        let n = match scope {
            "spells" | "arcane" | "copies" | "mineCopies" | "yardValues" | "types" | "delirium" => {
                own_yard.push("Forest");
                let pool = match scope {
                    "spells" => ["Holy Day", "Divination", "Holy Day"],
                    "arcane" => ["Crack the Earth"; 3],
                    "copies" | "mineCopies" => [p.name; 3],
                    _ => ["Holy Day", "Runeclaw Bear", "Divination"],
                };
                own_yard.extend(&pool[..copies]);
                enemy_yard.push(pool[0]);
                match scope {
                    "copies" => count + 1,
                    "types" => count + 1,
                    "delirium" => {
                        if copies == 3 {
                            3
                        } else {
                            2
                        }
                    }
                    _ => count,
                }
            }
            "paid" => count,
            "library" => 45,
            "hellbent" => {
                hand.extend(vec!["Island"; copies]);
                if copies == 0 {
                    13
                } else {
                    3
                }
            }
            "landfall" => {
                if copies > 0 {
                    hand.push("Forest")
                }
                (if noun == "pump" { 2 } else { 4 }) * if copies > 0 { 2 } else { 1 }
            }
            "converge" | "adamant" => {
                let last = basics.pop().unwrap();
                let mut mix = vec![last; basics.len() + 1];
                for (i, c) in ["Island", "Swamp", "Mountain", "Plains", "Forest"]
                    .into_iter()
                    .filter(|&c| c != last)
                    .take(copies.min(basics.len()))
                    .enumerate()
                {
                    mix[i] = c;
                }
                let amount = if scope == "adamant" {
                    if mix.iter().all(|&v| v == "Mountain") {
                        4
                    } else {
                        3
                    }
                } else {
                    mix.iter().collect::<std::collections::BTreeSet<_>>().len() as i32
                };
                mine.truncate(1);
                mine.extend(mix);
                amount
            }
            "devotion" => {
                let symbol = match noun {
                    "B" => "Walking Corpse",
                    "W" => "Eager Cadet",
                    "G" => "Llanowar Elves",
                    "R" => "Raging Goblin",
                    _ => panic!(),
                };
                mine.extend(vec![symbol; copies]);
                other.push(symbol);
                count
                    + if noun == "G" { 5 } else { 0 }
                    + if mode == "enter" {
                        raw.split_whitespace().filter(|&k| k == noun).count() as i32
                    } else {
                        0
                    }
            }
            "party" => {
                mine.extend(&["Centaur Courser", "Agent of Horizons", "Alabaster Mage"][..copies]);
                mine.push("Suntail Hawk");
                let mut roles = std::collections::BTreeSet::new();
                for role in ["Warrior", "Rogue", "Wizard", "Cleric"] {
                    if mode == "enter" && is(role) {
                        roles.insert(role);
                    }
                }
                roles.extend(&["Warrior", "Rogue", "Wizard"][..copies]);
                roles.len() as i32
            }
            "myGreen" => {
                mine.extend(vec!["Llanowar Elves"; copies]);
                mine.push("Memnite");
                count + 2
            }
            "theirBlack" | "theirWhite" | "theirAzorius" => {
                other.extend(
                    &match scope {
                        "theirBlack" => ["Walking Corpse"; 3],
                        "theirWhite" => ["Eager Cadet"; 3],
                        _ => ["Eager Cadet", "Flying Men", "Eager Cadet"],
                    }[..copies],
                );
                count
            }
            "otherBodies" | "exceptHost" => {
                mine.extend(vec!["Runeclaw Bear"; copies]);
                count + if scope == "otherBodies" { 2 } else { 0 }
            }
            "myEnchants" | "otherEnchants" | "glitter" => {
                mine.extend(vec!["Seal of Fire"; copies]);
                mine.push("Bone Saw");
                other.extend(["Seal of Fire", "Seal of Fire"]);
                count
                    + match scope {
                        "myEnchants" => 1,
                        _ => 2,
                    }
            }
            "nonbasic" => {
                other.extend(vec!["Mana Confluence"; copies]);
                other.push("Island");
                count
            }
            "colors" => {
                mine.extend(&["Walking Corpse", "Flying Men", "Eager Cadet"][..copies]);
                count
                    + if raw.contains('U') && copies >= 2 {
                        1
                    } else {
                        2
                    }
            }
            "highest" | "highArtifact" | "toughest" | "powerKinds" | "values" => {
                mine.extend(&["Hill Giant", "Vizzerdrix", "Darksteel Ingot"][..copies]);
                match scope {
                    "highest" => {
                        if copies > 0 {
                            7
                        } else {
                            5
                        }
                    }
                    "highArtifact" => {
                        if copies == 3 {
                            3
                        } else {
                            0
                        }
                    }
                    "toughest" => 10,
                    "powerKinds" => 1 + count.min(2),
                    _ => count + 1,
                }
            }
            "dinosaur" => {
                if copies == 0 {
                    mine[0] = "Vizzerdrix";
                    2
                } else {
                    10
                }
            }

            "yard" | "yards" => {
                own_yard.extend(vec![unit(noun); copies]);
                enemy_yard.push(unit(noun));
                if noun != "Card" {
                    own_yard.push(if noun == "Instant" {
                        "Forest"
                    } else {
                        "Holy Day"
                    });
                }
                count + i32::from(scope == "yards")
            }
            "life" => {
                life = 9 + count;
                life
            }
            "hand" => {
                hand.extend(vec!["Island"; copies]);
                count
            }
            "domain" => {
                mine.extend(["Forest", "Island", "Swamp"].iter().take(copies).copied());
                let mut lands = mine[1..].to_vec();
                lands.sort();
                lands.dedup();
                lands.len() as i32
            }
            _ => {
                mine.extend(vec![unit(noun); copies]);
                other.push(unit(noun));
                let src = mode != "cast" && is(noun) && scope != "other";
                let extra = if noun == "Creature" { 1 } else { 0 };
                let lands = basics
                    .iter()
                    .filter(|&&v| noun == "Land" || v == noun)
                    .count() as i32;
                let own = count + extra + lands + i32::from(src);
                let foe = 1 + extra;
                match scope {
                    "own" => own,
                    "enemy" => foe,
                    "all" | "green" | "other" => own + foe,
                    _ => panic!(),
                }
            }
        };
        let x = match math {
            "Times2" => n * 2,
            "Times3" => n * 3,
            "Plus1" => n + 1,
            "Plus2" => n + 2,
            "Plus3" => n + 3,
            "negative" => -n,
            "plusFour" => (n + 1) * 4,
            "base" => n,
            _ => panic!(),
        };
        if action == "discount" {
            let generic = raw
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap();
            // Domain is tested with the same selection of land types on both sides of the threshold.
            if scope == "domain" {
                mine.truncate(1);
                let off = if raw.contains('G') {
                    "Forest"
                } else {
                    "Plains"
                };
                let mut mix = vec![off];
                mix.extend(["Island", "Swamp"].iter().take(copies.min(2)).copied());
                let price = basics.len() - mix.len().min(generic);
                mix.resize(price, off);
                mine.extend(mix);
            } else {
                mine.extend_from_slice(&basics[(x as usize).min(generic)..]);
            }
        }
        if action == "flyers" {
            mine.push("Air Elemental");
            other.push("Air Elemental");
        }
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
     {"life":life,"hand":hand,"battlefield":mine,"graveyard":own_yard,"library":vec!["Island";45]},
     {"hand":["Unsummon"],"battlefield":other,"graveyard":enemy_yard,"library":vec!["Forest";30]}],
      "start":{"turn":5,"active":0,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        let id = g.player(A).hand[0];
        if scope == "landfall" && copies > 0 {
            g.submit(
                A,
                Action::PlayLand {
                    card: g.player(A).hand[1],
                    back: false,
                },
            )
            .unwrap();
        }
        let hero = |g: &Game, side| {
            *g.battlefield
                .iter()
                .find(|&&i| {
                    g.obj(i).controller == side
                        && g.obj(i).card.name == if side == A { mine[0] } else { "Gigantosaurus" }
                })
                .unwrap()
        };
        let h = hero(&g, A);
        let f = hero(&g, B);
        let subject = op.get(2).copied().unwrap_or("");
        let target = match (action, subject) {
            ("pump" | "attach" | "counter", "ally" | "body") => Some(Target::Object(h)),
            ("pump" | "DealDamage", "foe" | "body") => Some(Target::Object(f)),
            (_, "any" | "enemy" | "player") => Some(Target::Player(B)),
            _ => None,
        };
        if action == "discount" {
            let mut short = g.clone();
            let land = *short
                .battlefield
                .iter()
                .find(|&&v| {
                    short.obj(v).controller == A
                        && short
                            .obj(v)
                            .card
                            .types
                            .has(mtg_engine::card::CardType::Land)
                })
                .unwrap();
            std::sync::Arc::make_mut(&mut short.objects[land.0 as usize]).tapped = true;
            assert!(short.submit(A, Action::cast(id, vec![])).is_err());
        }
        let targets = if mode == "cast" || mode == "aura" {
            target.into_iter().collect()
        } else {
            vec![]
        };
        if !targets.is_empty() {
            assert!(g.clone().submit(A, Action::cast(id, vec![])).is_err());
        }
        if scope == "paid" {
            let actions = g.legal_actions_of_card(A, id);
            for x in 0..=copies as u32 {
                assert!(actions.iter().any(|a|matches!(a,Action::Cast{choices,..}
                    if choices.x==x && choices.targets.iter().flatten().copied().eq(targets.iter().copied()))),
                    "{} missing legal X={}", p.name, x);
            }
        }
        let mut cast = Action::cast(id, targets);
        if scope == "paid" {
            if let Action::Cast { choices, .. } = &mut cast {
                choices.x = copies as u32;
            }
            let mut too_much = cast.clone();
            if let Action::Cast { choices, .. } = &mut too_much {
                choices.x += 1;
            }
            assert!(g.clone().submit(A, too_much).is_err());
        }
        g.submit(A, cast).unwrap();
        if scope == "paid" {
            assert_eq!(g.stack.last().unwrap().x, copies as u32);
        }
        assert_eq!(g.stack.len(), 1);
        let mut triggered = false;
        for _ in 0..24 {
            match g.pending() {
                Decision::Priority { .. } if g.stack.is_empty() => break,
                Decision::PickTargets {
                    player, options, ..
                } => {
                    let tgt = target.unwrap();
                    assert!(options.contains(&tgt));
                    assert_eq!(player, A);
                    g.submit(player, Action::PickTargets { targets: vec![tgt] })
                        .unwrap();
                }
                _ => step(&mut g),
            }
            if mode == "enter"
                && !g.stack.is_empty()
                && g.battlefield.iter().any(|&i| g.obj(i).card.name == p.name)
            {
                triggered = true
            }
        }
        assert!(g.stack.is_empty());
        if mode == "enter" {
            assert!(triggered);
        }
        let src = g
            .battlefield
            .iter()
            .copied()
            .find(|&i| g.obj(i).card.name == p.name);
        let size = |g: &Game, i| {
            let v = g.card_view(i);
            (v.power.unwrap(), v.toughness.unwrap())
        };
        if op.last() == Some(&"gain") {
            assert_eq!(g.player(A).life, life + x);
        }
        if op.last() == Some(&"draw") {
            assert_eq!(g.player(A).hand.len(), hand.len() - 1 + x as usize);
        }
        if op.last() == Some(&"lose") {
            assert_eq!(g.player(A).life, life - x);
        }
        match action {
            "setLife" => assert_eq!(g.player(A).life, x),
            "mill" => {
                assert_eq!(g.player(B).graveyard.len(), enemy_yard.len() + x as usize);
                assert_eq!(g.player(B).library.len(), 30 - x as usize);
            }
            "counter" => {
                let on_self = subject == "self";
                let (power, toughness) = if on_self {
                    let pt = p
                        .script
                        .lines()
                        .nth(3)
                        .unwrap()
                        .strip_prefix("PT:")
                        .unwrap();
                    let (a, b) = pt.split_once('/').unwrap();
                    (a.parse::<i32>().unwrap(), b.parse::<i32>().unwrap())
                } else {
                    (10, 10)
                };
                if toughness + x == 0 {
                    assert!(
                        src.is_none()
                            && g.player(A)
                                .graveyard
                                .iter()
                                .any(|&i| g.obj(i).card.name == p.name)
                    );
                } else {
                    let affected = if on_self { src.unwrap() } else { h };
                    assert_eq!(
                        g.obj(affected)
                            .counters
                            .get(&mtg_engine::card::CounterKind::P1P1)
                            .copied()
                            .unwrap_or(0),
                        x
                    );
                    assert_eq!(size(&g, affected), (power + x, toughness + x));
                }
            }
            "attach" => {
                let aura = src.unwrap();
                assert_eq!(g.obj(aura).attached_to, Some(h));
                assert_eq!(size(&g, h), (10 + change(x, op[3]), 10 + change(x, op[4])));
                assert_eq!(size(&g, f), (10, 10));
                if op[5] != "none" {
                    assert!(g
                        .characteristics(h)
                        .keywords
                        .iter()
                        .any(|k| format!("{k:?}") == op[5]));
                }
                let land =
                    g.create_card(B, db.get("Island").unwrap(), mtg_engine::Zone::Battlefield);
                assert!(!g.obj(land).tapped);
                g.submit(A, Action::Pass).unwrap();
                g.submit(
                    B,
                    Action::cast(g.player(B).hand[0], vec![Target::Object(h)]),
                )
                .unwrap();
                for _ in 0..2 {
                    step(&mut g);
                }
                assert!(!g.battlefield.contains(&h) && !g.battlefield.contains(&aura));
                assert!(g
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&i| g.obj(i).card.name == p.name));
            }
            "flyers" => {
                assert_eq!(g.obj(h).damage, 0);
                for side in [A, B] {
                    if x >= 4 {
                        assert!(g
                            .player(side)
                            .graveyard
                            .iter()
                            .any(|&i| g.obj(i).card.name == "Air Elemental"))
                    } else {
                        assert!(g.battlefield.iter().any(|&i| g.obj(i).controller == side
                            && g.obj(i).card.name == "Air Elemental"
                            && g.obj(i).damage as i32 == x))
                    }
                }
            }
            "set" | "add" => {
                let pt = p
                    .script
                    .lines()
                    .nth(3)
                    .unwrap()
                    .strip_prefix("PT:")
                    .unwrap();
                let (power, toughness) = pt.split_once('/').unwrap();
                let stat = |base: &str, part: &str| {
                    if part == "0" || action == "add" {
                        base.parse::<i32>().unwrap() + change(x, part)
                    } else {
                        change(x, part)
                    }
                };
                let expected = (stat(power, op[2]), stat(toughness, op[3]));
                if expected.1 <= 0 {
                    assert!(
                        src.is_none()
                            && g.player(A)
                                .graveyard
                                .iter()
                                .any(|&i| g.obj(i).card.name == p.name)
                    );
                } else {
                    assert_eq!(size(&g, src.unwrap()), expected, "{} {copies}", p.name);
                }
            }
            "discount" => {
                assert!(src.is_some());
                assert!(g
                    .battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).controller == A
                        && g.obj(i).card.types.has(mtg_engine::card::CardType::Land))
                    .all(|&i| g.obj(i).tapped));
            }
            "GainLife" => {
                assert_eq!(
                    (g.player(A).life, g.player(B).life),
                    if subject == "player" {
                        (life, 20 + x)
                    } else {
                        (life + x, 20)
                    }
                );
            }
            "LoseLife" | "DealDamage" => {
                if matches!(subject, "body" | "foe") {
                    assert_eq!(g.obj(f).damage as i32, x);
                } else {
                    assert_eq!(g.player(B).life, 20 - x);
                }
                assert_eq!(
                    g.player(A).life,
                    life + if op.last() == Some(&"gain") || p.script.contains("K:Lifelink") {
                        x
                    } else {
                        0
                    }
                );
            }
            "mana" => {
                let mut want = [0; 6];
                want[if subject == "R" { 3 } else { 2 }] = x as u32;
                assert_eq!(g.player(A).pool.counts(), want);
            }
            "Draw" => assert_eq!(g.player(A).hand.len(), hand.len() - 1 + x as usize),
            "sweep" => {
                for i in [h, f] {
                    assert_eq!(g.obj(i).damage as i32, x)
                }
            }
            "pump" | "team" => {
                for v in [h, f] {
                    let buff = if action == "pump" {
                        Some(Target::Object(v)) == target
                    } else {
                        subject == "body" || (v == h) == (subject == "ally")
                    };
                    let value = if buff { x } else { 0 };
                    if 10 + change(value, op[4]) <= 0 {
                        assert!(!g.battlefield.contains(&v));
                        continue;
                    }
                    assert_eq!(
                        size(&g, v),
                        (10 + change(value, op[3]), 10 + change(value, op[4])),
                        "{} {copies}",
                        p.name
                    );
                    for keyword in op[5].split('+').filter(|&k| k != "none") {
                        assert_eq!(
                            g.characteristics(v)
                                .keywords
                                .iter()
                                .any(|k| format!("{k:?}") == keyword),
                            buff
                        );
                    }
                }
                let late = g.create_card(A, db.get("Memnite").unwrap(), mtg_engine::Zone::Hand);
                g.submit(A, Action::cast(late, vec![])).unwrap();
                for _ in 0..2 {
                    step(&mut g);
                }
                assert_eq!(
                    size(
                        &g,
                        *g.battlefield
                            .iter()
                            .find(|&&v| g.obj(v).card.name == "Memnite")
                            .unwrap()
                    ),
                    (1, 1)
                );
                for _ in 0..80 {
                    if g.active == B && g.step == Step::Main1 {
                        break;
                    }
                    step(&mut g);
                }
                assert!(g.active == B && g.step == Step::Main1);
                for v in [h, f] {
                    if !g.battlefield.contains(&v) {
                        assert!(scope == "hellbent" && v == h && x == 13);
                        continue;
                    }
                    assert_eq!(size(&g, v), (10, 10));
                    for keyword in op[5].split('+').filter(|&k| k != "none") {
                        assert!(!g
                            .characteristics(v)
                            .keywords
                            .iter()
                            .any(|k| format!("{k:?}") == keyword));
                    }
                }
            }
            _ => panic!("unknown quantity test"),
        }
    }
}
