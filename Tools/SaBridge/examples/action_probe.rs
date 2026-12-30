//! Smoke probe only. It never grants admission or records effect evidence.
//! Input is generated from a fingerprinted candidate list by action_probe.py.
use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId};
use serde_json::json;
const A: PlayerId = PlayerId(0);
fn drive(g: &mut Game) {
    for _ in 0..80 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("unresolved stack");
}
fn probe(db: &mut CardDb, name: &str, script: &str, mode: &str) {
    let acts: Vec<_> = script.lines().filter(|s| s.starts_with("A:AB$")).collect();
    let mana = |s: &str| s.starts_with("A:AB$ Mana ") || s.starts_with("A:AB$ ManaReflected ");
    let printed = mode.parse::<usize>().ok();
    let ability = printed.map_or("", |k| acts[k]);
    let cat = mana(ability);
    let within = printed.map(|k| acts[..k].iter().filter(|l| mana(l) == cat).count());
    let aura = script.contains("K:Enchant:");
    let from_hand = ability.contains("ActivationZone$ Hand");
    let grave = ability.contains("ActivationZone$ Graveyard");
    let mut field = vec!["Forest", "Plains", "Swamp", "Island", "Mountain"].repeat(5);
    field.extend([
        "Ornithopter",
        "Runeclaw Bear",
        "Gigantosaurus",
        "Memnite",
        "Watchwolf",
        "Wall of Wood",
        "Raging Goblin",
        "Glorious Anthem",
    ]);
    if name == "Arcum's Astrolabe" || ability.contains("Cost$ S") || ability.contains(" S ") {
        field.push("Snow-Covered Island");
    }
    if mode != "cast" && !aura && !from_hand && !grave {
        field.push(name)
    }
    if name == "Plaza of Harmony" {
        field.push("Azorius Guildgate")
    }
    if name == "Daru Encampment" {
        field.push("Elite Vanguard")
    }
    if name == "Pendelhaven" {
        field.retain(|&x| x != "Glorious Anthem")
    }
    let mut gy = vec![
        "Forest",
        "Runeclaw Bear",
        "Unsummon",
        "Island",
        "Swamp",
        "Memnite",
        "Glorious Anthem",
    ];
    if name == "Unholy Grotto" {
        gy.push("Walking Corpse")
    }
    if grave {
        gy.push(name)
    }
    let mut hand=vec![name,"Shock","Forest","Runeclaw Bear"];
    if ability.contains("PayEnergy<") { hand.push("Tune the Narrative"); }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
  {"battlefield":field,"hand":hand,"library":["Island","Forest","Ornithopter","Runeclaw Bear","Forest","Plains","Memnite","Swamp","Watchwolf","Island","Island","Memnite"],"graveyard":gy},
  {"battlefield":["Gigantosaurus","Ornithopter","Runeclaw Bear","Memnite","Swamp","Glorious Anthem","Bone Saw"],"hand":["Ornithopter","Forest"],"library":["Forest","Island","Plains","Mountain","Forest","Island","Plains","Mountain"],"graveyard":["Runeclaw Bear","Shock"]}],
  "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    if ability.contains("PayEnergy<") {
        let id = *g.player(A).hand.last().unwrap();
        g.submit(A, Action::cast(id, vec![])).unwrap();
        drive(&mut g);
        assert_eq!(g.player_counter(A,&mtg_engine::card::CounterKind::Named("ENERGY".into())),2);
    }
    if ["Voidslime", "It'll Quench Ya!", "Reiterate"].contains(&name) {
        g.submit(
            A,
            Action::cast(
                g.player(A).hand[1],
                vec![mtg_engine::Target::Player(PlayerId(1))],
            ),
        )
        .unwrap();
    }
    if mode != "cast" && aura {
        let action = g
            .legal_actions_of_card(A, g.player(A).hand[0])
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap();
        g.submit(A, action).unwrap();
        drive(&mut g);
    }
    if ability.contains("Creature.tapped") {
        let foe = *g
            .battlefield
            .iter()
            .find(|&&o| g.obj(o).controller == PlayerId(1) && g.obj(o).def.name == "Runeclaw Bear")
            .unwrap();
        std::sync::Arc::make_mut(&mut g.objects[foe.0 as usize]).tapped = true;
    }
    if matches!(name, "Deft Dismissal" | "Fire at Will")
        || mode == "cast" && script.contains("ValidTgts$ Creature.attacking,Creature.blocking")
        || script.contains(".attacking") && mode != "cast"
        || ability.contains(".blocking")
    {
        for _ in 0..50 {
            if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                break;
            }
            let (who, act) = scenario::default_answer(&g).unwrap();
            g.submit(who, act).unwrap();
        }
        let unit = *g
            .battlefield
            .iter()
            .find(|&&o| g.obj(o).card.name == "Runeclaw Bear")
            .unwrap();
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(unit, mtg_engine::Target::Player(PlayerId(1)))],
            },
        )
        .unwrap();
    }
    let id = if mode == "cast" || from_hand {
        g.player(A).hand[0]
    } else if grave {
        *g.player(A).graveyard.last().unwrap()
    } else {
        *g.battlefield
            .iter()
            .find(|&&o| g.obj(o).card.name == name)
            .unwrap()
    };
    if ability.contains("SubCounter<1/CHARGE>") {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(mtg_engine::card::CounterKind::Named("CHARGE".into()), 1);
    }
    if ability.contains(".blocking") {
        for _ in 0..50 {
            if matches!(g.pending(), Decision::DeclareBlockers { .. }) {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        let pair = |p| {
            *g.battlefield
                .iter()
                .find(|&&o| g.obj(o).controller == p && g.obj(o).card.name == "Runeclaw Bear")
                .unwrap()
        };
        g.submit(
            PlayerId(1),
            Action::DeclareBlockers {
                blocks: vec![(pair(PlayerId(1)), pair(A))],
            },
        )
        .unwrap();
    }
    let x = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .chain(
            g.legal_actions_glance_of(A, &|c| c == id)
                .into_iter()
                .filter(|a| matches!(a,Action::ActivateMana{source,..} if *source==id)),
        )
        .find(|a| match a {
            Action::Activate { index, .. } => !cat && Some(*index) == within,
            Action::ActivateMana { index, .. } => cat && Some(*index) == within,
            Action::Cast { .. } | Action::PlayLand { .. } => mode == "cast",
            _ => false,
        })
        .expect("no legal action in fixture");
    g.submit(A, x).unwrap();
    drive(&mut g);
    if ability.starts_with("A:AB$ ManaReflected ")
        && matches!(
            name,
            "Fellwar Stone"
                | "Quirion Explorer"
                | "Sylvok Explorer"
                | "Naga Vitalist"
                | "Harvester Druid"
                | "Plaza of Harmony"
        )
    {
        reflected(db, name)
    }
}

// Verify event routing separately from casting. Observe actual stack entries
// after the source resolves, including triggers left by departed sources.
fn zone_probe(db: &mut CardDb, name: &str, script: &str, line: &str) {
    use mtg_engine::{Target, Zone};
    let valid = line
        .split("ValidCard$ ")
        .nth(1)
        .map(|x| x.split(" |").next().unwrap())
        .unwrap_or("");
    let entering = line.contains("Destination$ Battlefield");
    let self_event = valid.contains("Card.Self");
    let opp = valid.contains("OppCtrl");
    let actor = if opp { PlayerId(1) } else { A };
    let event_card = if valid.starts_with("Plains") {
        "Plains"
    } else if self_event {
        name
    } else if valid.contains("Enchantment") {
        "Glorious Anthem"
    } else if valid.starts_with("Land") || valid.starts_with("Forest") {
        "Forest"
    } else {
        "Memnite"
    };
    let mut field = vec!["Plains", "Island", "Swamp", "Mountain", "Forest"].repeat(5);
    field.extend([
        "Runeclaw Bear",
        "Ornithopter",
        "Bone Saw",
        "Watchwolf",
        "Memnite",
        "Gigantosaurus",
        "Glorious Anthem",
    ]);
    let attach = script.contains("K:Enchant:") && !(self_event && entering);
    let in_gy = entering && line.contains("TriggerZones$ Graveyard");
    let mut yard = vec![
        "Runeclaw Bear",
        "Forest",
        "Mountain",
        "Memnite",
        "Shock",
        "Unsummon",
        "Glorious Anthem",
    ];
    if in_gy {
        yard.push(name)
    } else if !attach && !(self_event && entering) {
        field.push(name)
    }
    if name == "Arcum's Astrolabe" {
        field.push("Snow-Covered Island")
    }
    if name == "Plaza of Harmony" {
        field.extend(["Azorius Guildgate", "Azorius Guildgate"])
    }
    let mut hands = vec![];
    if attach {
        hands.push(name)
    }
    if name == "Setessan Starbreaker" {
        hands.push("Probe Aura")
    }
    let deck = vec![
        "Plains",
        "Island",
        "Forest",
        "Memnite",
        "Glorious Anthem",
        "Shock",
    ]
    .repeat(4);
    let hand = if line.contains("Origin$ Graveyard") {
        "Probe Revival"
    } else if entering {
        event_card
    } else if line.contains("Exile,Hand,Library,Command") {
        "Probe Exile"
    } else {
        "Probe Burial"
    };
    hands.extend([hand, "Forest", "Memnite"]);
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
 {"battlefield":field,"hand":hands,"library":deck,"graveyard":yard},
 {"battlefield":["Runeclaw Bear","Memnite","Swamp","Ornithopter","Gigantosaurus","Bone Saw"],"hand":[hand,"Shock","Forest"],"library":deck,"graveyard":["Memnite","Shock"]}],
 "start":{"turn":4,"active":actor.0,"phase":"main1"}})).unwrap()).unwrap();
    if attach || name == "Setessan Starbreaker" {
        let act = g
            .legal_actions_of_card(A, g.player(A).hand[0])
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap();
        g.submit(A, act).unwrap();
        drive(&mut g);
    }
    let id = g.player(actor).hand[0];
    let damage = valid.contains("DamagedBy");
    if damage {
        for _ in 0..50 {
            if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        let card = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).def.name == name)
            .unwrap();
        let defender = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).def.name == "Ornithopter" && g.obj(x).controller == PlayerId(1))
            .unwrap();
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(card, Target::Player(PlayerId(1)))],
            },
        )
        .unwrap();
        for _ in 0..55 {
            if matches!(g.pending(), Decision::DeclareBlockers { .. }) {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        g.submit(
            PlayerId(1),
            Action::DeclareBlockers {
                blocks: vec![(defender, card)],
            },
        )
        .unwrap();
    } else if line.contains("Origin$ Graveyard") {
        let obj = *g
            .player(A)
            .graveyard
            .iter()
            .find(|&&x| g.obj(x).def.name == "Runeclaw Bear")
            .unwrap();
        g.submit(A, Action::cast(id, vec![Target::Object(obj)]))
            .unwrap();
    } else if !entering && self_event && script.contains("K:Indestructible")
        && script.contains("Sac<1/CARDNAME>") {
        let source = *g.battlefield.iter().find(|&&o|g.obj(o).def.name==name).unwrap();
        let act=g.legal_actions_of_card(A,source).into_iter()
            .find(|a|matches!(a,Action::Activate{..})).unwrap();
        g.submit(A,act).unwrap();
        assert!(!g.battlefield.contains(&source));
    } else if entering {
        let action = g
            .legal_actions_of_card(actor, id)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
            .expect("no play");
        g.submit(actor, action).unwrap();
    } else {
        let dead = if attach && valid.contains("EnchantedBy") {
            let source = *g.battlefield.iter().find(|&&o|g.obj(o).def.name==name).unwrap();
            g.obj(source).attached_to.expect("missing aura host")
        } else {
            *g.battlefield.iter().find(|&&o| g.obj(o).controller == actor && g.obj(o).def.name == event_card).unwrap()
        };
        g.submit(actor, Action::cast(id, vec![Target::Object(dead)]))
            .unwrap();
    }
    let mut observed = false;
    for _ in 0..100 {
        if g.stack
            .iter()
            .any(|s| g.obj(s.source).def.name == name && g.obj(s.source).zone != Zone::Stack
                && s.ctx.more.as_ref().is_some_and(|m| m.triggered))
        {
            observed = true;
        }
        if (!damage || observed || g.step == mtg_engine::Step::Main2)
            && g.stack.is_empty()
            && matches!(g.pending(), Decision::Priority { .. })
        {
            assert!(observed, "no trigger witnessed");
            if attach && script.contains("ChangeZone | Defined$ Self | Origin$ Graveyard | Destination$ Battlefield") {
                let returned = *g.battlefield.iter().find(|&&o| g.obj(o).def.name == name).expect("missing returned aura");
                let host = g.obj(returned).attached_to.expect("missing new host");
                assert!(g.battlefield.contains(&host) && g.is_creature(host));
            }
            if script.contains("ChangeZone | Defined$ Self | Origin$ Graveyard | Destination$ Hand")
            {
                assert!(
                    g.player(A).hand.iter().any(|&o| g.obj(o).def.name == name),
                    "missing return"
                );
            }
            if script.contains("PumpZone$ Graveyard") {
                let eligible = |g: &Game| {
                    g.player(A)
                        .graveyard
                        .iter()
                        .copied()
                        .filter(|&c| {
                            g.legal_actions_of_card(A, c)
                                .iter()
                                .any(|a| matches!(a, Action::Cast { .. }))
                        })
                        .collect::<Vec<_>>()
                };
                let options = eligible(&g);
                assert_eq!(options.len(), 1, "flashback offered");
                let mut cleanup = g.clone();
                for _ in 0..80 {
                    if cleanup.turn != g.turn
                        && matches!(cleanup.pending(), Decision::Priority { player: A })
                    {
                        break;
                    }
                    let (p, a) = scenario::default_answer(&cleanup).unwrap();
                    cleanup.submit(p, a).unwrap();
                }
                assert!(
                    cleanup.turn != g.turn
                        && matches!(cleanup.pending(), Decision::Priority { player: A })
                );
                assert!(eligible(&cleanup).is_empty(), "flashback expired");
                let spell = options[0];
                let act = g
                    .legal_actions_of_card(A, spell)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                let mut poor = g.clone();
                for &o in &g.battlefield {
                    std::sync::Arc::make_mut(&mut poor.objects[o.0 as usize]).tapped = true;
                }
                assert!(poor.check_action(A, &act).is_err());
                g.submit(A, act).unwrap();
                drive(&mut g);
                let cast = g.obj(spell).moved_to.unwrap();
                assert_eq!(g.obj(g.obj(cast).moved_to.unwrap()).zone, Zone::Exile);
            }
            return;
        }
        if let Decision::PickOptions {
            player,
            purpose: mtg_engine::decision::Purpose::Optional,
            ..
        } = g.pending()
        {
            g.submit(player, Action::PickOptions { picks: vec![0] })
                .unwrap();
        } else {
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
    }
    panic!("zone timeout")
}

// Validate all available colors and the no-source case with the referenced lands tapped.
fn reflected(db: &mut CardDb, name: &str) {
    let gate = name == "Plaza of Harmony";
    let either = name == "Naga Vitalist";
    for test in 0..4 {
        let mut own = vec![name];
        let mut opp = vec![];
        let from_opp = matches!(
            name,
            "Fellwar Stone" | "Quirion Explorer" | "Sylvok Explorer"
        );
        if from_opp {
            own.push("Swamp")
        } else {
            opp.push("Swamp")
        }
        let sources = if from_opp { &mut opp } else { &mut own };
        match test {
            1 => sources.push("Blank Land"),
            2 => sources.extend(["Forest", "Mountain"]),
            3 => sources.push("Azorius Guildgate"),
            _ => {}
        }
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[{"battlefield":own},{"battlefield":opp}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let id = g.battlefield[0];
        for &x in &g.battlefield {
            if x != id {
                std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).tapped = true;
            }
        }
        let mut results = vec![];
        for action in g.legal_mana_actions(A, &|x| x == id) {
            if !matches!(action,Action::ActivateMana{index,..} if index==usize::from(gate)) {
                continue;
            }
            let mut branch = g.clone();
            branch.submit(A, action.clone()).unwrap();
            assert!(branch.obj(id).tapped);
            assert!(branch.submit(A, action).is_err());
            let counts = branch.player(A).pool.counts();
            assert_eq!(counts.iter().sum::<u32>(), 1);
            results.push(counts.iter().position(|&k| k == 1).unwrap());
        }
        results.sort();
        let want = match test {
            1 if either => vec![5],
            2 if !gate => vec![3, 4],
            3 => vec![0, 1],
            _ => vec![],
        };

        assert_eq!(results, want, "{name}, source case {test}");
    }
}

fn main() {
    let (input, tokens): (
        Vec<(String, String, usize)>,
        std::collections::HashMap<String, String>,
    ) = serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let staged: std::collections::HashSet<_> = input.iter().map(|v| v.0.as_str()).collect();
    assert_eq!(staged.len(), input.len());
    let mut db=CardDb::from_texts(mtgb_sa::CARDS.iter().filter(|p|!staged.contains(p.name)).map(|p|p.script).chain(input.iter().map(|(_,s,_)|s.as_str())).chain(["Name:Blank Land\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ C","Name:Probe Aura\nManaCost:0\nTypes:Enchantment Aura\nK:Enchant:Creature","Name:Probe Revival\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Graveyard | Destination$ Hand | ValidTgts$ Creature | TgtZone$ Graveyard","Name:Probe Burial\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent","Name:Probe Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent"]));
    for spec in mtgb_sa::token_specs() {
        db.add_token_script(spec.key, spec.script);
    }
    for (key, script) in tokens {
        db.add_token_script(&key, &script)
    }
    for (i, (name, script, cnt)) in input.iter().enumerate() {
        if std::env::args().any(|v| v == "--zones") {
            for (j, line) in script
                .lines()
                .filter(|s| s.starts_with("T:Mode$ ChangesZone"))
                .enumerate()
            {
                let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    zone_probe(&mut db, name, script, line)
                }))
                .is_ok();
                if !ok {
                    eprintln!("REVIEW {i} zone{j} {name}");
                }
                println!("{i} zone{j} {}", if ok { "resolved" } else { "review" });
            }
            continue;
        }
        for mode in std::iter::once("cast".to_string()).chain((0..*cnt).map(|j| j.to_string())) {
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                probe(&mut db, name, script, &mode)
            }))
            .is_ok();
            if !ok {
                eprintln!("REVIEW {i} {mode} {name}");
            }
            println!("{i} {mode} {}", if ok { "resolved" } else { "review" });
        }
    }
}
