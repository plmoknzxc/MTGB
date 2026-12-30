mod support;
use mtg_engine::{
    card::CounterKind, scenario, Action, Decision, Game, ObjectId, PlayerId, Step, Target,
};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..90 {
        if done(g) {
            return;
        }
        let (who, act) = scenario::default_answer(g).unwrap_or_else(||panic!("{:?} {:?}",g.pending(),g.battlefield.iter().map(|&id|&g.obj(id).card.name).collect::<Vec<_>>()));
        g.submit(who, act).unwrap();
    }
    panic!("No progress {:?}", g.pending());
}
fn settle(g: &mut Game) {
    advance(g, |g| {
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
    });
}
fn cast(g: &mut Game, target: Option<ObjectId>) {
    let card = g.player(A).hand[0];
    g.submit(
        A,
        Action::cast(card, target.into_iter().map(Target::Object).collect()),
    )
    .unwrap();
    settle(g);
}
fn count(g: &Game, id: ObjectId, key: CounterKind) -> i32 {
    g.obj(id).counters.get(&key).copied().unwrap_or_default()
}
fn find(g: &Game, name: &str) -> Option<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .find(|&x| g.obj(x).card.name == name)
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn attack(g: &mut Game, ids: &[ObjectId]) {
    advance(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { player: A, .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: ids.iter().map(|&x| (x, Target::Player(B))).collect(),
        },
    )
    .unwrap();
    if ids.iter().any(|&id|g.obj(id).card.name=="Sidar Jabari") {
        let shade=find(g,"Trial Shade").unwrap();
        g.submit(A,Action::PickTargets{targets:vec![Target::Object(shade)]}).unwrap();
    }
    advance(g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { player: B, .. })
    });
}
fn block(g: &mut Game, source: ObjectId, ids: &[ObjectId]) {
    g.submit(
        B,
        Action::DeclareBlockers {
            blocks: ids.iter().map(|&x| (x, source)).collect(),
        },
    )
    .unwrap();
    settle(g);
}

#[test]
fn paired_keyword_effects() {
    let mut db = catalog_db(&[
        "Name:Trial Shatter\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent | SpellDescription$ Destroy target permanent.",
        "Name:Partner\nManaCost:0\nTypes:Creature Bird\nPT:2/2",
        "Name:Wall A\nManaCost:0\nTypes:Creature Bird\nPT:1/12\nK:Flying",
        "Name:Wall B\nManaCost:0\nTypes:Creature Bird\nPT:1/12\nK:Flying",
        "Name:Wall C\nManaCost:0\nTypes:Creature Bird\nPT:1/12\nK:Flying",
        "Name:Trial Big\nManaCost:0\nTypes:Creature Bird\nPT:9/9",
        "Name:Trial Small\nManaCost:0\nTypes:Creature Bird\nPT:0/1",
        "Name:Trial Shade\nManaCost:0\nTypes:Creature Shade\nPT:1/1\nK:Shadow\nK:Reach",
    ]);
    let mut tested = 0;
    // A second keyword needs a fresh board, not the first one's post-combat state.
    for (p, (kind, n)) in CARDS.iter().flat_map(|p| {
        crate::catalog_combat::eclipse::front(p)
            .lines()
            .filter_map(|x| x.strip_prefix("K:"))
            .map(|v| v.split_once(':').unwrap_or((v, "1")))
            .filter(|(k, _)| {
                matches!(
                    *k,
                    "Evolve"
                        | "Indestructible"
                        | "Undying"
                        | "Persist"
                        | "Flanking"
                        | "Bushido"
                        | "Rampage"
                        | "Exalted"
                        | "Shadow"
                        | "Wither"
                        | "Infect"
                        | "Toxic"
                        | "Renown"
                )
            }).map(move |keyword| (p, keyword))
    }) {
        if crate::catalog_combat::crest217::auto(&mut db,p.name) {
            support::record(p.name);
            tested += 1;continue;
        }
        let n: i32 = n.parse().unwrap();
        let name = p.name;
        if kind=="Wither" && p.script.contains("Types:Instant") {
            assert_eq!(name,"Puncture Blast");
            let state=serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":["Mountain","Forest","Forest"],"hand":[name]},
                {"battlefield":["Trial Big"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
            let g=scenario::build(&mut db,&state).unwrap();
            let victim=find(&g,"Trial Big").unwrap();
            for t in [Target::Player(B),Target::Object(victim)] {
                let mut trial=g.clone();
                trial.submit(A,Action::cast(trial.player(A).hand[0],vec![t])).unwrap();
                advance(&mut trial,|s| s.stack.is_empty());
                let hit=t==Target::Object(victim);
                assert_eq!(trial.player(B).life,if hit {20}else{17});
                assert_eq!(trial.obj(victim).damage,0);
                assert_eq!(trial.obj(victim).counters.get(&CounterKind::M1M1).copied().unwrap_or(0),if hit {3}else{0});
            }
            support::record(name);
            tested+=1;
            continue;
        }
        let permanent_destroy = kind == "Indestructible"
            && (!p.script.contains("PT:") || name == "Necron Monolith"
                || p.script.contains("RemoveType$ Creature | CheckSVar$"));
        let hand = match kind {
            _ if permanent_destroy => vec!["Trial Shatter";2],
            "Evolve" => vec!["Trial Small", "Trial Big"],
            "Indestructible" | "Undying" | "Persist" => vec!["Murder", "Murder"],
            _ => vec!["Giant Growth"],
        };
        let mut defenders=vec!["Wall A","Wall B","Trial Shade"];
        if matches!(name,"Paladin of Predation"|"Glissa's Retriever"){defenders.push("Hill Giant");}
        if name=="Gorilla Berserkers"{defenders.push("Wall C");}
        let state=serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":[name,"Partner","Forest","Swamp","Swamp","Swamp","Swamp","Swamp","Swamp"],"hand":hand,"library":["Forest","Forest"]},
            {"battlefield":defenders,"library":["Island","Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let id = find(&g, name).unwrap();
        if kind=="Toxic" && p.chain.is_some_and(|c|c.target=="Crew") {
            assert!(!g.is_creature(id));
            let pilot=find(&g,"Partner").unwrap();
            cast(&mut g,Some(pilot));
            let act=g.legal_actions_of_card(A,id).into_iter().find(|act|matches!(act,Action::Activate{..})).unwrap();
            g.submit(A,act).unwrap();settle(&mut g);
            assert!(g.is_creature(id) && g.obj(pilot).tapped);
        }
        if permanent_destroy {
            if p.script.contains("RemoveType$ Creature | CheckSVar$") {
                assert!(!g.is_creature(id), "{name} at low devotion");
            }
            for _ in 0..2 {
                cast(&mut g,Some(id));
                assert_eq!(find(&g,name),Some(id),"{name}");
            }
            support::record(name);
            tested+=1;
            continue;
        }
        let ally = find(&g, "Partner").unwrap();
        let walls = [find(&g, "Wall A").unwrap(), find(&g, "Wall B").unwrap()];
        if kind=="Exalted" && !g.is_creature(id) {
            let mut unpoisoned=g.clone();
            advance(&mut unpoisoned, |g|matches!(g.pending(),Decision::DeclareAttackers{..}));
            assert!(unpoisoned.submit(A, Action::DeclareAttackers{attackers:vec![(id, Target::Player(B))]}).is_err());
            attack(&mut g,&[ally]);
            assert_eq!(pt(&g,ally),(3,3),"{name}");
            support::record(name);
            tested+=1;
            continue;
        }
        let (power, tough) = pt(&g, id);
        let initial_poison = i32::from(name == "Chained Throatseeker");
        if initial_poison > 0 {
            let mut unpoisoned=g.clone();
            advance(&mut unpoisoned, |g|matches!(g.pending(),Decision::DeclareAttackers{..}));
            assert!(unpoisoned.submit(A, Action::DeclareAttackers{attackers:vec![(id, Target::Player(B))]}).is_err());
            g.players[1].counters.insert(CounterKind::Named("POISON".into()), initial_poison);
        }
        if matches!(kind, "Wither" | "Infect") && p.script.lines().any(|s|s=="K:Defender") {
            // A defender deals its damage by blocking. Give the opponent the turn.
            let mut duel=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":[name],"library":["Forest"]},
                {"battlefield":["Wall A"],"library":["Island"]}],
                "start":{"turn":3,"active":1,"phase":"main1"}})).unwrap()).unwrap();
            let blocker=find(&duel,name).unwrap();
            let attacker=find(&duel,"Wall A").unwrap();
            advance(&mut duel,|g|matches!(g.pending(),Decision::DeclareAttackers{player:B,..}));
            duel.submit(B,Action::DeclareAttackers{attackers:vec![(attacker,Target::Player(A))]}).unwrap();
            advance(&mut duel,|g|matches!(g.pending(),Decision::DeclareBlockers{player:A,..}));
            duel.submit(A,Action::DeclareBlockers{blocks:vec![(blocker,attacker)]}).unwrap();
            advance(&mut duel,|g|g.step==Step::Main2);
            assert_eq!(count(&duel,attacker,CounterKind::M1M1),power);
            assert_eq!(duel.obj(attacker).damage,0);
            assert_eq!(duel.player(A).life,20);
            support::record(name);
            tested+=1;
            continue;
        }
        if kind=="Wither" && p.script.lines().any(|s|s=="K:Persist") {
            // Damage leaves counters on the blocker. Returning from death
            // places a separate counter on the new object.
            let mut duel=g.clone();
            attack(&mut duel,&[id]);
            block(&mut duel,id,&walls);
            advance(&mut duel,|s|s.step==Step::Main2);
            let restored=find(&duel,name).expect("Persist after blocked combat");
            assert_ne!(id,restored);
            assert_eq!(count(&duel,restored,CounterKind::M1M1),1);
            assert_eq!(walls.iter().map(|&w|count(&duel,w,CounterKind::M1M1)).sum::<i32>(),power);
        }
        if !matches!(kind,"Indestructible" | "Shadow" | "Wither" | "Infect" | "Toxic") {
            assert!(!p.self_trigger.is_empty() || p.chain.is_some_and(|c|c.trigger_texts.iter()
                .any(|(k,t)|k.eq_ignore_ascii_case(kind) && !t.is_empty())),"{name} {kind}");
        }
        match kind {
            "Evolve" => {
                for expected in [0, 1] {
                    cast(&mut g, None);
                    assert_eq!(count(&g, id, CounterKind::P1P1), expected, "{name}");
                    assert_eq!(pt(&g, id), (power + expected, tough + expected), "{name}");
                }
            }
            "Undying" | "Persist" | "Indestructible" => {
                cast(&mut g, Some(id));
                let back = find(&g, name).unwrap();
                assert_eq!(id == back, kind == "Indestructible", "{name}");
                if kind != "Indestructible" {
                    let key = if kind == "Persist" {
                        CounterKind::M1M1
                    } else {
                        CounterKind::P1P1
                    };
                    assert_eq!(count(&g, back, key), 1, "{name}");
                }
                cast(&mut g, Some(back));
                assert_eq!(
                    find(&g, name),
                    (kind == "Indestructible").then_some(id),
                    "{name}"
                );
            }
            "Shadow" => {
                let shade = find(&g, "Trial Shade").unwrap();
                assert!(g.can_block(shade, id) && g.can_block(id, shade), "{name}");
                assert!(
                    !g.can_block(walls[0], id) && !g.can_block(id, walls[0]),
                    "{name}"
                );
            }
            "Exalted" => {
                let mut single = g.clone();
                attack(&mut single, &[ally]);
                assert_eq!(pt(&single, ally), if name=="Sublime Archangel"{(4,4)}else{(3,3)}, "{name}");
                assert_eq!(pt(&single, id), (power, tough), "{name}");
                if g.attack_candidates().contains(&id) {
                    attack(&mut g, &[id, ally]);
                    assert_eq!(pt(&g, ally), (2, 2), "{name}");
                    assert_eq!(pt(&g, id), (power, tough), "{name}");
                }
            }
            "Bushido" | "Rampage" | "Flanking" => {
                attack(&mut g, &[id]);
                let attack_bonus=i32::from(p.script.lines().any(|s|s=="K:Exalted") || matches!(name,"Nagao, Bound by Honor"|"Telim'Tor"));
                let mut walls=walls.to_vec();
                if name=="Gorilla Berserkers" {walls.push(find(&g,"Wall C").unwrap());}
                for size in 0..=walls.len() {
                    let mut c = g.clone();
                    if name=="Gorilla Berserkers" && matches!(size,1|2) {
                        let blocks=walls[..size].iter().map(|&w|(w,id)).collect();
                        assert!(c.submit(B,Action::DeclareBlockers{blocks}).is_err(),"{name} {size}");
                        continue;
                    }
                    block(&mut c, id, &walls[..size]);
                    // Bushido triggers once. Rampage additionally counts each extra blocker.
                    let value = |prefix: &str| p.script.lines().find_map(|s| s.strip_prefix(prefix))
                        .map_or(0, |s| s.parse::<i32>().unwrap());
                    let bonus = i32::from(size > 0) * value("K:Bushido:")
                        + size.saturating_sub(1) as i32 * value("K:Rampage:");
                    assert_eq!(pt(&c, id), (power + bonus + attack_bonus, tough + bonus + attack_bonus), "{name} {size}");
                    for (i, &wall) in walls.iter().enumerate() {
                        let loss = i32::from(i < size && p.script.lines().any(|s|s=="K:Flanking"));
                        assert_eq!(pt(&c, wall), (1 - loss, 12 - loss), "{name} {size}");
                    }
                }
            }
            _ => {
                // Exercise toxic on a zero-power creature both before and after a boost.
                let mut runs = vec![g.clone()];
                if power == 0 {
                    cast(&mut g, Some(id));
                    runs.push(g);
                }
                for game in runs {
                    for blocked in [false, true] {
                        let mut c = game.clone();
                        let unblockable=p.script.contains("S:Mode$ CantBlockBy | ValidAttacker$ Card.Self | Description$ This creature can't be blocked.");
                        if blocked && unblockable {
                            assert!(walls.iter().all(|&wall| !c.can_block(wall,id)));
                            continue;
                        }
                        let open = unblockable || !blocked && p.script.contains("K:CARDNAME must be blocked if able.");
                        if open {
                            for &wall in &walls {
                                std::sync::Arc::make_mut(&mut c.objects[wall.0 as usize]).tapped=true;
                            }
                            advance(&mut c,|s|matches!(s.pending(),Decision::DeclareAttackers{player:A,..}));
                            c.submit(A,Action::DeclareAttackers{attackers:vec![(id,Target::Player(B))]}).unwrap();
                        } else {
                            attack(&mut c, &[id]);
                        }
                        // Ichorclaw Myr gets +2/+2 once it becomes blocked, before infect damage.
                        let power = pt(&c,id).0 + if blocked && name=="Ichorclaw Myr" {2} else {0};
                        let damage=power * if p.script.contains("K:Double Strike") {2} else {1};
                        let size = if !blocked {
                            0
                        } else if p.script.contains("K:Menace") {
                            2
                        } else {
                            1
                        };
                        if matches!(name,"Paladin of Predation"|"Glissa's Retriever") && blocked {
                            assert!(c.submit(B,Action::DeclareBlockers{blocks:vec![(walls[0],id)]}).is_err());
                            let giant=find(&c,"Hill Giant").unwrap();
                            block(&mut c,id,&[giant]);
                        }else if !open {block(&mut c, id, &walls[..size]);}
                        if kind == "Infect" && !blocked && damage + initial_poison >= 10 {
                            advance(&mut c, |g| matches!(g.pending(), Decision::GameOver{..}));
                            assert!(matches!(c.pending(), Decision::GameOver{winners} if winners == vec![A]));
                        } else {
                            advance(&mut c, |g| g.step == Step::Main2);
                        }
                        let hits = if blocked || damage == 0 {
                            0
                        } else if p.script.contains("K:Double Strike") {
                            2
                        } else {
                            1
                        };
                        let poison = match kind {
                            "Infect" if !blocked || name == "Spinebiter" => damage,
                            // The blocking wall also deals damage to the Reaper, triggering one poison counter.
                            "Infect" if blocked && name == "Reaper of Sheoldred" => 1,
                            "Toxic" => hits * n,
                            _ => 0,
                        };
                        assert_eq!(
                            c.player_counter(B, &CounterKind::Named("POISON".into())),
                            poison + initial_poison,
                            "{name}"
                        );
                        assert_eq!(
                            c.player(B).life,
                            20 - if blocked || kind == "Infect" {
                                0
                            } else {
                                damage
                            },
                            "{name}"
                        );
                        if kind == "Renown" && c.battlefield.contains(&id) {
                            assert_eq!(count(&c, id, CounterKind::P1P1), hits * n, "{name}");
                        }
                        if matches!(kind, "Infect" | "Wither") {
                            assert_eq!(
                                count(&c, walls[0], CounterKind::M1M1),
                                if !blocked || name == "Spinebiter" { 0 } else if name == "Slinking Giant" { damage - 3 } else { damage },
                                "{name}"
                            );
                            assert_eq!(c.card_view(walls[0]).damage, 0, "{name}");
                        }
                    }
                }
            }
        }
        support::record(name);
        tested += 1;
    }
    println!("Checked {tested} keyword scripts");
}

#[test]
fn keeper_of_the_light_checks_life_on_activation() {
    let name = "Keeper of the Light";
    let mut db = mtgb_sa::catalog_db(&[]);
    let spec = serde_json::from_value(serde_json::json!({"name":name,"players":[
        {"battlefield":[name,"Plains","Mountain"],"hand":["Shock"],"life":20},
        {"life":21}], "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(&mut db, &spec).unwrap();
    let keeper = g.battlefield[0];
    let action = g.legal_actions_of_card(A, keeper).into_iter().find(|a|
        matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Player(B)]])).unwrap();
    let mut tied = g.clone();
    tied.players[1].life = 20;
    assert!(tied.check_action(A, &action).is_err());
    g.submit(A, action).unwrap();
    g.submit(A, Action::cast(g.player(A).hand[0], vec![Target::Player(B)])).unwrap();
    for expected in [(20,19),(23,19)] {
        for _ in 0..2 {
            let Decision::Priority { player } = g.pending() else {panic!()};
            g.submit(player, Action::Pass).unwrap();
        }
        assert_eq!((g.player(A).life,g.player(B).life),expected);
    }
    assert!(g.stack.is_empty());
    support::record(name);
}
