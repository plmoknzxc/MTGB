#[path="pairs167.rs"]
mod pairs167;
pub fn paired_keyword(p:&mtgb_sa::Printing){pairs167::keyword(p)}
use mtg_engine::{
    card::CounterKind, scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target,
};
use mtgb_sa::Printing;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const UNIT: &str = "Sample Knight";
const AIR: &str = "Sample Bird";
const OTHER: &str = "Sample Hunter";
const RITE: &str = "Sample Faith";
const ART: &str = "Sample Gem";

fn find(g: &Game, n: &str, a: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).controller == a && g.obj(i).card.name == n)
        .unwrap()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32, i32) {
    let v = g.card_view(id);
    (
        v.power.unwrap_or_default(),
        v.toughness.unwrap_or_default(),
        g.obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or_default(),
    )
}
fn advance(g: &mut Game, until: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if until(g) {
            return;
        }
        let (a, x) = scenario::default_answer(g).unwrap();
        g.submit(a, x).unwrap();
    }
    panic!("timeout {:?}", g.pending())
}
fn cast(g: &mut Game, who: PlayerId, targets: Vec<Target>) {
    let id = g.player(who).hand[0];
    g.submit(who, Action::cast(id, targets)).unwrap();
}
fn pay(cost: &str) -> Vec<&'static str> {
    let mut lands = vec![];
    for sym in cost.split_whitespace() {
        if let Ok(n) = sym.parse::<usize>() {
            lands.extend(vec!["Forest"; n]);
            continue;
        }
        let land = match &sym[..1] {
            "T" => continue,
            "U" => "Island",
            "B" => "Swamp",
            "G" => "Forest",
            "W" => "Plains",
            "R" => "Mountain",
            _ => panic!("{}", sym),
        };
        lands.push(land);
    }
    lands
}
fn fixture(p: &Printing) -> CardDb {
    CardDb::from_texts([p.script,
 "Name:Sample Knight\nManaCost:0\nTypes:Creature Human Knight\nPT:2/5",
 "Name:Sample Bird\nManaCost:0\nTypes:Creature Bird\nPT:1/4\nK:Flying",
 "Name:Sample Hunter\nManaCost:0\nTypes:Creature Elf\nPT:1/4",
 "Name:Sample Heavy\nManaCost:4\nTypes:Creature Bear\nPT:4/5",
 "Name:Sample Faith\nManaCost:0\nTypes:Enchantment",
 "Name:Sample Gem\nManaCost:0\nTypes:Artifact",
 "Name:Sample Target\nManaCost:0\nTypes:Instant\nA:SP$ Tap | ValidTgts$ Creature",
 "Name:Sample Hit\nManaCost:0\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ 1",
 "Name:Sample Green\nManaCost:G\nTypes:Creature Elf\nPT:2/3",
 "Name:Sample Black\nManaCost:B\nTypes:Creature Rat\nPT:2/4",
 "Name:Sample Blue\nManaCost:U\nTypes:Creature Fish\nPT:2/3",
 "Name:Sample Red\nManaCost:R\nTypes:Creature Orc\nPT:2/3",
 "Name:Sample Mixed\nManaCost:U G\nTypes:Creature Fish\nPT:2/3",
 "Name:Sample Gate\nManaCost:no cost\nTypes:Land Gate",
 "Name:Plains\nManaCost:no cost\nTypes:Basic Land Plains",
 "Name:Forest\nManaCost:no cost\nTypes:Basic Land Forest",
 "Name:Mountain\nManaCost:no cost\nTypes:Basic Land Mountain",
 "Name:Island\nManaCost:no cost\nTypes:Basic Land Island",
 "Name:Swamp\nManaCost:no cost\nTypes:Basic Land Swamp"])
}
fn choices(g: &mut Game, goal: Target, below: usize, yes: bool) {
    for _ in 0..32 {
        let (who, action) = match g.pending() {
            Decision::Priority { player } => {
                if g.stack.len() == below {
                    return;
                }
                (player, Action::Pass)
            }
            Decision::PickOptions { player, .. } => (
                player,
                Action::PickOptions {
                    picks: vec![usize::from(!yes)],
                },
            ),
            Decision::PickTargets {
                player, options, ..
            } => {
                assert!(options.contains(&goal), "{goal:?} vs {options:?}");
                (
                    player,
                    Action::PickTargets {
                        targets: vec![goal],
                    },
                )
            }
            Decision::PickCards {
                player,
                options,
                min,
                ..
            } => {
                let mut cards = options.clone();
                cards.truncate(min as usize);
                (player, Action::PickCards { cards })
            }
            _ => scenario::default_answer(g).unwrap(),
        };
        g.submit(who, action).unwrap();
    }
    panic!("choice timeout {:?}", g.pending())
}
pub fn verify(_: &mut CardDb, p: &Printing) {
    let mut db = fixture(p);
    let profile = p.chain.unwrap();
    let (ev,ops) = if profile.target=="Crew" { (profile.ops[0].0,&profile.ops[1..]) } else { (profile.target,profile.ops) };
    let (op, x, y) = ops[0];
    let kw = ops[1].0;
    if profile.event=="pairs167" {
        pairs167::keyword(p);
        if matches!(op,"retrieve"|"retrieveSpell"|"freeze"|"bounceOne"|"basicTop"|"basicField"|"basicHand"|"exileCard"|"bottomCard") {
            return pairs167::zones(p,ev,op);
        }
        if matches!(ev,"aura"|"spell"|"static") {return pairs167::effect(p,ev,op,x,y,kw);}
    }
    let enemy = ev.starts_with("enemy");
    let actor = if enemy { B } else { A };
    let entering = matches!(ev, "entry" | "spell");
    let helper = match ev {
        "heroic" | "instant" => "Sample Target",
        "anyGreen" | "enemyGreen" => "Sample Green",
        "blue" | "enemyBlue" => "Sample Blue",
        "enemyRed" => "Sample Red",
        "big" => "Sample Heavy",
        "enemyMulti" | "multi" => "Sample Mixed",
        "enchantment" | "nonCreature" | "allNonCreature" => RITE,
        "anyArtifact" | "enemyArtifact" | "artifact" => ART,
        "black" => "Sample Black",
        "hurt" => "Sample Hit",
        _ => OTHER,
    };
    let mut mine = vec![UNIT, AIR, OTHER];
    if p.name=="Krosan Constrictor" {mine.push("Sample Black");}
    let mut theirs = vec![UNIT, AIR, OTHER, ART, RITE, "Island"];
    let mut hand = vec![
        if entering { p.name } else { helper },
        OTHER,
        "Forest",
        "Forest",
    ];
    if !entering {
        mine.push(p.name)
    }
    let mut land = if entering {
        pay(&p.script.lines().nth(1).unwrap()[9..])
    } else if ev == "activate" {
        pay(p
            .script
            .split("Cost$ ")
            .nth(1)
            .unwrap()
            .split(" |")
            .next()
            .unwrap())
    } else {
        vec!["Forest", "Forest", "Forest", "Forest", "Island", "Mountain","Swamp"]
    };
    if p.script.contains("ActivationLimit$ 1") {
        mine.extend(["Forest"; 3])
    }
    let modular_entry = p.script.contains("K:Modular:") && ev=="activate" || p.name=="Rampaging Monument";
    if modular_entry {
        mine.retain(|&v|v!=p.name);
        hand.insert(0,p.name);
        mine.extend(pay(&p.script.lines().nth(1).unwrap()[9..]));
    }
    if ev == "second" {
        hand.insert(0, UNIT)
    }
    if ev == "ferocious" {
        mine.push("Sample Heavy")
    }
    if op.starts_with("gate") {
        mine.extend(["Sample Gate"; 2])
    }
    if enemy {
        theirs.append(&mut land)
    } else {
        mine.append(&mut land)
    }
    let build = |db: &mut CardDb, field: &[&str], grave: usize| {
        scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
 {"hand":hand,"battlefield":field,"library":vec!["Forest";16],"graveyard":vec![UNIT;grave]},
 {"hand":[helper,UNIT,OTHER],"battlefield":theirs,"library":vec!["Island";16]}],
 "start":{"turn":5,"active":actor.0,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap()
    };
    let mut g = build(&mut db, &mine, 0);
    if modular_entry {
        cast(&mut g,A,vec![]);choices(&mut g,Target::Player(B),0,true);
    }
    let friend = find(&g, if p.name=="Krosan Constrictor" {"Sample Black"} else {UNIT}, A);
    let foe = find(&g, if p.name=="Rishadan Dockhand" {"Island"}else{UNIT}, B);
    let source = if entering {
        g.player(A).hand[0]
    } else {
        find(&g, p.name, A)
    };
    let obj = Target::Object;
    let goal = match op {
        "foeDiscard" | "burn" | "foeSac" | "foeMill" => Target::Player(B),
        "tap" | "destroy" => obj(foe),
        "destroyArtifact" => obj(find(&g, ART, B)),
        "bottomEnchant" => obj(find(&g, RITE, B)),
        "bottomArtifact" => obj(find(&g, ART, B)),
        _ => obj(friend),
    };
    let mut below = 0;
    if ev == "ferocious" {
        let weak: Vec<_> = mine
            .iter()
            .copied()
            .filter(|&s| s != "Sample Heavy")
            .collect();
        let mut small = build(&mut db, &weak, 0);
        advance(&mut small, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        let attacker = find(&small, p.name, A);
        let initial = stats(&small, attacker);
        small
            .submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(B))],
                },
            )
            .unwrap();
        choices(&mut small, goal, 0, true);
        assert_eq!(stats(&small, attacker), initial);
    }
    match ev {
        "static" => {
            let fly = find(&g, AIR, A);
            let other = find(&g, AIR, B);
            let bare = build(&mut db, &mine[..3], 0);
            for (id, name, a, affected) in [
                (fly, AIR, A, matches!(op, "friendlyFly" | "team")),
                (other, AIR, B, op == "opposingFly"),
                (friend, UNIT, A, op == "team"),
                (foe, UNIT, B, false),
            ] {
                let (u, v, _) = stats(&bare, find(&bare, name, a));
                assert_eq!(
                    stats(&g, id),
                    if affected {
                        (u + x, v + y, 0)
                    } else {
                        (u, v, 0)
                    }
                );
            }
            if op == "threshold" {
                for count in [6, 7, 8] {
                    let test = build(&mut db, &mine, count);
                    assert_eq!(
                        stats(&test, find(&test, p.name, A)),
                        if count >= 7 { (7, 7, 0) } else { (3, 3, 0) }
                    )
                }
            }
            return;
        }
        "entry" => {
            if op.starts_with("gate") {
                let mut field = mine.clone();
                field.remove(field.iter().position(|n| *n == "Sample Gate").unwrap());
                let mut short = build(&mut db, &field, 0);
                cast(&mut short, A, vec![]);
                advance(&mut short, |s| {
                    s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
                });
                assert_eq!(short.player(A).life, 20);
                assert_eq!(short.player(A).hand.len(), hand.len() - 1);
            }
            cast(&mut g, A, vec![]);
            for _ in 0..2 {
                let Decision::Priority { player } = g.pending() else {
                    panic!()
                };
                g.submit(player, Action::Pass).unwrap();
            }
        }
        "spell" => {
            let mut illegal = g.clone();
            assert!(illegal
                .submit(A, Action::cast(source, vec![obj(find(&g, OTHER, B))]))
                .is_err());
            cast(&mut g, A, vec![goal])
        }
        "activate" => {
            let acts = g.legal_actions_of_card(A, source);
            let act=acts.into_iter().find(|a| matches!(a,Action::Activate{choices,..} if !(op=="tap"||op=="buff")||choices.targets.iter().flatten().any(|t|*t==goal))).expect("activate");
            g.submit(A, act).unwrap();
            if profile.cost.split_whitespace().any(|m|m=="T") || op == "tap" && profile.event=="single166" {
                assert!(g.obj(source).tapped)
            }
        }
        "allAttack" | "attack" | "ferocious" | "hit" => {
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let attacker = if ev == "allAttack" { friend } else { source };
            if ev != "allAttack" {
                let mut control = g.clone();
                control
                    .submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(friend, Target::Player(B))],
                        },
                    )
                    .unwrap();
                assert!(control.stack.is_empty());
            }
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(B))],
                },
            )
            .unwrap();
            if ev == "hit" {
                if p.script.contains("K:Dethrone"){choices(&mut g,goal,0,true);}
                advance(&mut g, |s| !s.stack.is_empty());
                assert!(g.player(B).life < 20)
            }
        }
        "end" | "begin" | "upkeep" | "eachUpkeep" => {
            let turn = match ev {
                "upkeep" => 7,
                "eachUpkeep" => 6,
                _ => 5,
            };
            let phase = match ev {
                "end" => Step::End,
                "begin" => Step::BeginCombat,
                _ => Step::Upkeep,
            };
            advance(&mut g, |s| s.turn == turn && s.step == phase);
        }
        _ => {
            if ev == "second" {
                cast(&mut g, A, vec![]);
                assert_eq!(g.stack.len(), 1);
                choices(&mut g, goal, 0, true)
            }
            if matches!(
                ev,
                "heroic"
                    | "instant"
                    | "nonCreature"
                    | "allNonCreature"
                    | "big"
                    | "multi"
                    | "enchantment"
                    | "blue"
                    | "anyArtifact"
                    | "enemyMulti"
                    | "enemyArtifact"
                    | "enemyBlue"
                    | "enemyGreen"
                    | "enemyRed"
            ) {
                let mut control = g.clone();
                let id = control.player(actor).hand[1];
                control.submit(actor, Action::cast(id, vec![])).unwrap();
                assert_eq!(control.stack.len(), 1)
            }
            cast(
                &mut g,
                actor,
                if ev == "heroic" || ev == "hurt" {
                    vec![obj(source)]
                } else if ev == "instant" {
                    vec![obj(friend)]
                } else {
                    vec![]
                },
            );
            if ev == "hurt" {
                for _ in 0..2 {
                    let Decision::Priority { player } = g.pending() else {
                        panic!()
                    };
                    g.submit(player, Action::Pass).unwrap();
                }
            } else {
                below = 1
            }
        }
    }
    assert!(
        g.stack.len() > below || !matches!(g.pending(), Decision::Priority { .. }),
        "missing trigger"
    );
    let src = if ev == "entry" {
        find(&g, p.name, A)
    } else {
        source
    };
    let before = g.clone();
    if ev == "entry" && op == "tap" && profile.event=="single166" {
        let Decision::PickTargets {
            options, min, max, ..
        } = g.pending()
        else {
            panic!("missing optional target list");
        };
        assert_eq!((min, max), (0, 2));
        let enemies = [foe, find(&g, AIR, B), find(&g, OTHER, B)];
        assert_eq!(options.len(), enemies.len());
        assert!(enemies.iter().all(|&id| options.contains(&obj(id))));
        for count in 0..=2 {
            let mut branch = g.clone();
            branch
                .submit(
                    A,
                    Action::PickTargets {
                        targets: enemies[..count].iter().copied().map(obj).collect(),
                    },
                )
                .unwrap();
            choices(&mut branch, goal, 0, true);
            for (i, &id) in enemies.iter().enumerate() {
                assert_eq!(branch.obj(id).tapped, i < count);
            }
        }
    }
    if p.script.contains("OptionalDecider$ You") {
        let mut declined = g.clone();
        choices(&mut declined, goal, below, false);
        for side in [A, B] {
            let a = g.player(side);
            let b = declined.player(side);
            assert_eq!(
                (a.life, &a.library, &a.hand),
                (b.life, &b.library, &b.hand),
                "decline"
            );
        }
        for &id in &g.battlefield {
            assert_eq!(stats(&g, id), stats(&declined, id));
            assert_eq!(g.obj(id).tapped, declined.obj(id).tapped);
            assert_eq!(
                g.characteristics(id).keywords,
                declined.characteristics(id).keywords
            );
        }
    }
    choices(&mut g, goal, below, true);
    if ev == "activate" && p.script.contains("ActivationLimit$ 1") {
        assert!(!g
            .legal_actions_of_card(A, src)
            .iter()
            .any(|a| matches!(a, Action::Activate { .. })));
    }
    let a = g.player(A);
    let b = g.player(B);
    let ha = before.player(A).hand.len();
    let hb = before.player(B).hand.len();
    match op {
        "foeDiscard" => assert_eq!(b.hand.len() + x as usize, hb),
        "discard" => assert_eq!(a.hand.len() + x as usize, ha),
        "discardBoth" => {
            assert_eq!(a.hand.len() + 1, ha);
            assert_eq!(b.hand.len() + 1, hb)
        }
        "mill" | "bothMill" | "foeMill" => {
            for side in [A, B] {
                let amt = if op == "bothMill" || (op == "mill") == (side == A) {
                    x as usize
                } else {
                    0
                };
                assert_eq!(
                    g.player(side).library.len() + amt,
                    before.player(side).library.len()
                );
            }
        }
        "sacrifice" | "foeSac" => {
            for side in [A, B] {
                let n = if op == "foeSac" && side == A {
                    0
                } else {
                    x as usize
                };
                assert_eq!(
                    g.player(side).graveyard.len(),
                    before.player(side).graveyard.len() + n
                )
            }
        }
        "life" | "gateLife" => assert_eq!(a.life, before.player(A).life + x),
        "draw" | "gateDraw" => assert_eq!(a.hand.len(), ha + x as usize),
        "burn" => assert_eq!(b.life, before.player(B).life - x),
        "sweep" => {
            for id in [friend, foe] {
                assert_eq!(g.obj(id).damage, 3)
            }
            assert_eq!(g.obj(find(&g, AIR, A)).damage, 0)
        }
        "returnMine" => {
            assert_eq!(a.hand.len(), ha + 1);
            assert_eq!(g.battlefield.len() + 1, before.battlefield.len())
        }
        "destroyArtifact" => assert!(b.graveyard.iter().any(|&id| g.obj(id).card.name==ART)),
        "swap" => {
            let (u,v,z)=stats(&before,src);
            assert_eq!(stats(&g,src),(v,u,z));
            let turn=g.turn;
            advance(&mut g,|s| s.turn>turn);
            assert_eq!(stats(&g,src),(u,v,z));
        }
        "tap" => assert!(g.obj(foe).tapped),
        "tapSelf" => assert!(g.obj(src).tapped),
        "die" => assert!(a.graveyard.iter().any(|&id| g.obj(id).card.name == p.name)),
        "back" => assert!(a.hand.iter().any(|&id| g.obj(id).card.name == p.name)),
        "topSelf" => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, p.name),
        "bottomEnchant" | "bottomArtifact" => assert_eq!(
            g.obj(b.library[0]).card.name,
            if op == "bottomEnchant" { RITE } else { ART }
        ),
        "teamCount" | "othersCount" | "add" | "count" | "team" | "others" | "power" | "buff"
        | "attackers" => {
            for id in [src, friend, find(&g, AIR, A), foe] {
                let applies = match op {
                    "teamCount" | "team" => id != foe,
                    "othersCount" | "others" => id != src && id != foe,
                    "add" | "buff" => id == friend,
                    _ => id == src,
                };
                let (u, v, z) = stats(&before, id);
                let counter = matches!(op, "teamCount" | "othersCount" | "add" | "count");
                let expected = if !applies {
                    (u, v, z)
                } else if counter {
                    (u + x, v + x, z + x)
                } else {
                    (u + x, v + y, z)
                };
                assert_eq!(
                    stats(&g, id),
                    expected,
                    "{} {}",
                    p.name,
                    g.obj(id).card.name
                );
                if applies && !kw.is_empty() {
                    assert!(
                        g.characteristics(id)
                            .keywords
                            .iter()
                            .any(|k| format!("{k:?}") == kw),
                        "{kw}"
                    )
                }
            }
            if matches!(op, "team" | "others" | "power" | "buff" | "attackers") {
                let turn = g.turn;
                advance(&mut g, |s| s.turn > turn);
                for id in [src, friend] {
                    if g.battlefield.contains(&id) {
                        assert_eq!(stats(&g, id), stats(&before, id));
                        assert_eq!(
                            g.characteristics(id).keywords,
                            before.characteristics(id).keywords
                        )
                    }
                }
            }
        }
        _ => panic!("{op}"),
    }
}
