mod support;
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target};
use mtgb_sa::{catalog_db, CARDS};
use serde_json::json;

const A: PlayerId = PlayerId(0);

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
    assert!(g.stack.is_empty());
}

#[test]
fn colour_protection() {
    let probes = [
        ("W", "white", "Plains"),
        ("U", "blue", "Island"),
        ("B", "black", "Swamp"),
        ("R", "red", "Mountain"),
        ("G", "green", "Forest"),
        ("1", "colorless", "Forest"),
        ("R G", "red/green", "Mountain"),
    ];
    // Pay the printed colors without granting forestwalk or mountainwalk
    // to an attacker in this independent protection fixture.
    let mut scripts = vec![
        "Name:Trial Red\nManaCost:no cost\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ R | SpellDescription$ Add {R}.".to_owned(),
        "Name:Trial Green\nManaCost:no cost\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ G | SpellDescription$ Add {G}.".to_owned(),
    ];
    for (cost, color, _) in probes {
        scripts.push(format!("Name:Trial Shade {color}\nManaCost:{cost}\nTypes:Creature Bird\nPT:1/4\nK:Shadow\nA:AB$ DealDamage | Cost$ T | ValidTgts$ Creature | NumDmg$ 1 | SpellDescription$ Deal 1 damage to target creature."));
        scripts.push(format!("Name:Trial Bird {color}\nManaCost:{cost}\nTypes:Creature Bird\nPT:1/4\nK:Flying\nA:AB$ DealDamage | Cost$ T | ValidTgts$ Creature | NumDmg$ 1 | SpellDescription$ Deal 1 damage to target creature."));
        scripts.push(format!("Name:Trial Wave {color}\nManaCost:{cost}\nTypes:Sorcery\nA:SP$ DamageAll | ValidCards$ Creature | NumDmg$ 1"));
        scripts.push(format!("Name:Trial Aura {color}\nManaCost:{cost}\nTypes:Enchantment Aura\nK:Enchant:Creature\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy | AddPower$ 1 | AddToughness$ 1 | Description$ Enchanted creature gets +1/+1."));
        scripts.push(format!("Name:Trial Spark {color}\nManaCost:{cost}\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 1 | SpellDescription$ Deal 1 damage to target creature."));
    }
    let mut db = catalog_db(&scripts.iter().map(String::as_str).collect::<Vec<_>>());
    let mut count = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.script.contains("\nK:Protection from ") ||
            p.script.contains("\nK:Protection:Card.Black:Protection from black\n"))
    {
        // Keep the printed rules as the independent expectation. The Knight's
        // last suspend counter creates a different permanent with protection
        // from white, which must not affect the host's own protection.
        let oracle = p.face_script(false).split_once("Oracle:").unwrap().1.to_lowercase();
        let printed = oracle.split("\\n").flat_map(str::lines)
            .filter(|l| !l.contains("creature token with")).collect::<Vec<_>>().join(" ");
        for (_, color, land) in probes {
            let protected = printed.contains("protection from everything")
                || color != "colorless"
                && (printed.contains("protection from each color")
                    || color.split('/').any(|c| printed.contains(&format!("from {c}"))));
            let bird = if p.script.contains("K:Shadow") {format!("Trial Shade {color}")} else {format!("Trial Bird {color}")};
            for own in [false, true] {
                let source_land = match land {
                    "Mountain" => "Trial Red",
                    "Forest" => "Trial Green",
                    _ => land,
                };
                let mut field = vec![source_land, "Trial Green", bird.as_str()];
                let mut enemy = vec![];
                if own {
                    field.push(p.name);
                } else {
                    enemy.push(p.name);
                }
                let mut pre=json!({"name":p.name,"players":[
                    {"hand":[format!("Trial Spark {color}"),format!("Trial Aura {color}"),format!("Trial Wave {color}")],"battlefield":field,"library":["Forest"]},
                    {"battlefield":enemy,"library":["Island"]}],
                    "start":{"turn":3,"active":0,"phase":"main1"}});
                let g = if p.name=="Phantom Centaur" {
                    let seat=usize::from(!own);
                    pre["players"][seat]["battlefield"].as_array_mut().unwrap().pop();
                    let mut state=scenario::build(&mut db,&serde_json::from_value(pre).unwrap()).unwrap();
                    let id=state.create_card(PlayerId(seat as u8),db.get(p.name).unwrap(),mtg_engine::Zone::Battlefield);
                    state.dev(mtg_engine::DevOp::Counters{card:id,kind:mtg_engine::card::CounterKind::P1P1,delta:3}).unwrap();
                    state
                } else {scenario::build(&mut db, &serde_json::from_value(pre).unwrap()).unwrap()};
                let find = |name: &str| {
                    *g.battlefield
                        .iter()
                        .find(|&&id| g.obj(id).card.name == name)
                        .unwrap()
                };
                let host = find(p.name);
                let source = find(&bird);
                if !own {
                    assert_eq!(
                        g.can_block(source, host),
                        !protected,
                        "{} blocker {color}",
                        p.name
                    );
                }
                let target = Target::Object(host);
                let hand = &g.player(A).hand;
                for id in [hand[0], hand[1], source] {
                    let legal = g.legal_actions_of_card(A, id);
                    let targeted = |t| {
                        legal.iter().any(|a| {
                            matches!(a,Action::Cast{choices,..}|Action::Activate{choices,..}
                        if choices.targets.iter().flatten().any(|&v|v==t))
                        })
                    };
                    assert!(
                        targeted(Target::Object(source)),
                        "missing control {} {color} {:?}",
                        p.name,
                        legal
                    );
                    assert_eq!(
                        targeted(target),
                        !protected,
                        "{} {color} own={own} {}",
                        p.name,
                        g.obj(id).card.name
                    );
                    if id == source {
                        continue;
                    }
                    let mut trial = g.clone();
                    let cast = trial.submit(A, Action::cast(id, vec![target]));
                    assert_eq!(cast.is_ok(), !protected, "{} {color}", p.name);
                    if !protected && id == hand[1] {
                        resolve(&mut trial);
                        let aura = *trial
                            .battlefield
                            .iter()
                            .find(|&&x| trial.obj(x).card.name.starts_with("Trial Aura"))
                            .unwrap();
                        assert_eq!(trial.obj(aura).attached_to, Some(host));
                    }
                }
                // A non-targeted source still deals damage to the unprotected control.
                let mut trial = g.clone();
                trial.submit(A, Action::cast(hand[2], vec![])).unwrap();
                resolve(&mut trial);
                assert_eq!(trial.obj(source).damage, 1);
                let lethal = !protected && g.card_view(host).toughness == Some(1);
                assert_eq!(
                    trial.battlefield.contains(&host),
                    !lethal,
                    "{} {color}",
                    p.name
                );
                if !lethal {
                    assert_eq!(
                        trial.obj(host).damage,
                        if protected || p.name=="Phantom Centaur" { 0 } else { 1 },
                        "{} {color}",
                        p.name
                    );
                }
            }
        }
        support::record(p.name);
        count += 1;
    }
    assert!(count > 0);
    println!("Verified {count} protected creatures");
}
