use mtg_engine::{decision::Purpose, scenario, Action, CardDb, Decision, Game, PlayerId, Zone};
use mtgb_sa::Printing;
use serde_json::json;
const A: PlayerId = PlayerId(0);

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("priority {:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

// Pairs chosen independently from the SA filter parser. In particular test
// snow basics, typed duals, duplicate names, different mana values and colors.
fn examples(p: &Printing) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut no = vec!["Shock", "Stone Rain"];
    let yes = match p.chain.unwrap().target {
        "basic" => {
            no.extend(["Tundra", "Boros Guildgate"]);
            vec!["Forest", "Snow-Covered Island", "Wastes"]
        }
        "forest" => {
            no.extend(["Island", "Tundra"]);
            vec!["Forest", "Highland Forest"]
        }
        "basicForest" => {
            no.extend(["Highland Forest", "Island"]);
            vec!["Forest"]
        }
        "gate" => {
            no.push("Tundra");
            vec!["Wastes", "Forest", "Boros Guildgate"]
        }
        "desert" => {
            no.push("Boros Guildgate");
            vec!["Swamp", "Painted Bluffs"]
        }
        "land" => vec!["Tundra", "Wastes", "Boros Guildgate", "Island"],
        "plains" => {
            no.push("Forest");
            vec!["Plains", "Tundra"]
        }
        "typed" => {
            no.extend(["Wastes", "Boros Guildgate"]);
            vec!["Tundra", "Highland Forest", "Plains", "Swamp", "Mountain"]
        }
        "selesnya" => {
            no.push("Swamp");
            vec!["Forest", "Tundra", "Plains", "Highland Forest"]
        }
        "simic" => {
            no.extend(["Plains", "Tundra", "Highland Forest"]);
            vec!["Forest", "Snow-Covered Island"]
        }
        "swamp" => {
            no.extend(["Island", "Tundra"]);
            vec!["Swamp"]
        }
        "cave" => {
            no.push("Tundra");
            vec!["Forest", "Wave Cave"]
        }
        "any" => {
            no.clear();
            vec!["Shock", "Stone Rain", "Wastes", "Sol Ring"]
        }
        "legend" => {
            no.push("Serra Angel");
            vec!["Garruk, Caller of Beasts", "Isamaru, Hound of Konda"]
        }
        "walker" => {
            no.push("Isamaru, Hound of Konda");
            vec!["Garruk, Caller of Beasts"]
        }
        "named" => {
            no.push("Runeclaw Bear");
            vec![p.name]
        }
        "equipment" => {
            no.push("Sol Ring");
            vec!["Bone Saw", "Sky Skiff"]
        }
        "enchant" => {
            no.push("Sol Ring");
            vec!["Arcane Flight"]
        }
        "blue" => {
            no.push("Giant Growth");
            vec!["Counterspell", "Cancel"]
        }
        "one" => {
            no = vec!["Counterspell", "Sol Ring", "Stone Rain"];
            vec!["Shock", "Giant Growth"]
        }
        "cheap" => {
            no = vec!["Cancel", "Sol Ring", "Stone Rain"];
            vec!["Shock", "Counterspell", "Giant Growth"]
        }
        "small" => {
            no.push("Runeclaw Bear");
            vec!["Memnite", "Llanowar Elves"]
        }
        "green" => {
            no.extend(["Memnite", "Craw Wurm"]);
            vec!["Runeclaw Bear", "Llanowar Elves"]
        }
        "permanent" => vec!["Memnite", "Forest", "Sol Ring"],
        "elf" => {
            no.push("Runeclaw Bear");
            vec!["Llanowar Elves"]
        }
        "goblin" => {
            no.push("Runeclaw Bear");
            vec!["Goblin Piker"]
        }
        "dragon" => {
            no.push("Serra Angel");
            vec!["Shivan Dragon"]
        }
        "merfolk" => {
            no.push("Runeclaw Bear");
            vec!["Merfolk of the Pearl Trident"]
        }
        "aura" => {
            no.push("Sol Ring");
            vec!["Arcane Flight", "Wave Shrine"]
        }
        "myr" => {
            no.extend(["Sol Ring", "Serra Angel"]);
            vec!["Memnite", "Foundry Assembler"]
        }
        "worker" => {
            no.push("Memnite");
            vec!["Foundry Assembler"]
        }
        v if v.starts_with("merc") || v.starts_with("rebel") => {
            let mut ok = vec![];
            let (family, bound) = if let Some(k) = v.strip_prefix("rebel") {
                ("Rebel", k)
            } else {
                ("Mercenary", &v[4..])
            };
            for (n, k, m) in [
                ("Rampart Crawler", "Mercenary", 1),
                ("Misshapen Fiend", "Mercenary", 2),
                ("Primeval Shambler", "Mercenary", 5),
                ("Fresh Volunteers", "Rebel", 2),
                ("Rathi Trapper", "Rebel", 2),
                ("Jhovall Rider", "Rebel", 5),
                ("Jhovall Queen", "Rebel", 6),
            ] {
                if k == family && m <= bound.parse().unwrap_or(100) {
                    ok.push(n)
                } else {
                    no.push(n)
                }
            }
            ok
        }
        v => panic!("{v}"),
    };
    (yes, no)
}

pub fn verify(db: &mut CardDb, p: &Printing, remove: bool) {
    let c = p.chain.unwrap();
    let (mode, cap, may) = c.ops[0];
    let active = mode == "activate";
    let dest = if c.ops[1].0 == "Hand" {
        Zone::Hand
    } else {
        Zone::Battlefield
    };
    let (yes, no) = examples(p);
    let mut library = no.clone();
    for _ in 0..4 {
        library.extend(&yes)
    }
    let cost = if active {
        c.cost
    } else {
        &p.script.lines().nth(1).unwrap()[9..]
    };
    let mut lands = vec![];
    for x in cost.split_whitespace() {
        match x {
            "T" | "Sac<1/CARDNAME>" => (),
            "U" => lands.push("Island"),
            "W" => lands.push("Plains"),
            "B" => lands.push("Swamp"),
            "R" => lands.push("Mountain"),
            "G" | "GW" | "GU" => lands.push("Forest"),
            _ => lands.extend(vec!["Forest"; x.parse().unwrap()]),
        }
    }
    let price = lands.len();
    if active {
        lands.push(p.name)
    }
    let state = serde_json::from_value(json!({"name":p.name,"players":[
        {"hand":if active{vec![]}else{vec![p.name]},"library":library,"battlefield":lands},
        {"hand":["Unsummon"],"battlefield":["Island"],"library":["Forest","Island"]}],
        "start":{"turn":5,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let src = if active {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == p.name)
            .unwrap()
    } else {
        g.player(A).hand[0]
    };
    let act = g
        .legal_actions_of_card(A, src)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. } | Action::Cast { .. }))
        .unwrap();
    if price > 0 {
        let mut short = g.clone();
        let id = *g
            .battlefield
            .iter()
            .find(|&&i| g.obj(i).controller == A && i != src)
            .unwrap();
        std::sync::Arc::make_mut(&mut short.objects[id.0 as usize]).tapped = true;
        assert!(short.submit(A, act.clone()).is_err());
    }
    g.submit(A, act).unwrap();
    assert_eq!(g.stack.len(), 1);
    if active {
        assert_eq!(g.battlefield.contains(&src), !cost.contains("Sac<"));
        if cost.ends_with(" T") || cost == "T" {
            assert!(g.obj(src).tapped)
        }
    }
    if mode == "entry" {
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.stack.len(), 1);
        let host = g.stack[0].source;
        if remove {
            pass(&mut g);
            let b = PlayerId(1);
            g.submit(
                b,
                Action::cast(g.player(b).hand[0], vec![mtg_engine::Target::Object(host)]),
            )
            .unwrap();
            pass(&mut g);
            pass(&mut g);
            assert!(!g.battlefield.contains(&host));
        }
    }
    let before = g.player(A).library.clone();
    pass(&mut g);
    pass(&mut g);
    if may == 1 {
        assert!(
            matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::Optional,
                    ..
                }
            ),
            "optional {:?}",
            g.pending()
        );
        let mut skip = g.clone();
        skip.submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
        assert_eq!(skip.player(A).library, before);
        assert!(matches!(skip.pending(), Decision::Priority { .. }));
        g.submit(A, Action::PickOptions { picks: vec![0] }).unwrap();
    }
    let Decision::PickCards {
        player: A,
        purpose: Purpose::Search,
        options,
        min,
        max,
        ..
    } = g.pending()
    else {
        panic!("search {:?}", g.pending())
    };
    let valid: Vec<_> = before
        .iter()
        .copied()
        .filter(|&id| yes.contains(&g.obj(id).card.name.as_str()))
        .collect();
    assert_eq!(options.len(), valid.len(), "{} {:?}", p.name, options);
    assert!(valid.iter().all(|id| options.contains(id)));
    assert_eq!(max, valid.len().min(cap as usize), "{}", p.name);
    assert!(min == 0 || c.target == "any" && min == 1);
    if let Some(id) = before.iter().find(|id| !valid.contains(id)) {
        assert!(g
            .clone()
            .submit(A, Action::PickCards { cards: vec![*id] })
            .is_err());
    }
    if max < valid.len() {
        assert!(g
            .clone()
            .submit(
                A,
                Action::PickCards {
                    cards: valid[..max + 1].to_vec()
                }
            )
            .is_err())
    }
    for count in if c.target == "any" { 1 } else { 0 }..=max {
        let mut branch = g.clone();
        let picked = valid[..count].to_vec();
        let events = branch
            .submit(
                A,
                Action::PickCards {
                    cards: picked.clone(),
                },
            )
            .unwrap();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, mtg_engine::Event::Shuffled { .. })),
            "{} shuffle",
            p.name
        );
        let remaining = &branch.player(A).library;
        assert_eq!(remaining.len() + count, before.len());
        for &old in &before {
            if !picked.contains(&old) {
                assert!(remaining.contains(&old));
                continue;
            }
            assert!(!remaining.contains(&old));
            let new = branch.obj(old).moved_to.unwrap();
            assert_eq!(branch.obj(new).zone, dest);
            assert_eq!(branch.obj(new).owner, A);
            if dest == Zone::Battlefield {
                assert_eq!(
                    branch.obj(new).tapped,
                    c.ops[1].1 == 1 || g.obj(old).card.name == "Highland Forest"
                );
            }
        }
    }
}
