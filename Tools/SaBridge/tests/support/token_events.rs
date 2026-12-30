#[path="token_zone.rs"] pub mod zone;
#[path="token_phase.rs"] pub mod phase;
#[path="token_trigger.rs"] pub mod trigger;
#[path="token_quantities.rs"] pub mod quantities;
#[path="token_offspring.rs"] pub mod offspring;
#[path="token_payment.rs"] pub mod payment;
#[path="token_limit.rs"] pub mod limit;
#[path="token_unit.rs"] pub mod unit;
#[path="token_spend.rs"] pub mod spend;
#[path="token_child.rs"] pub mod child;
use super::*;
use mtg_engine::{CardDb, ObjectId, Step};

fn step(g: &mut Game) {
    let (player, action) = scenario::default_answer(g).unwrap();
    g.submit(player, action).unwrap();
}

fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..80 {
        if done(g) {
            return;
        }
        assert!(g.stack.is_empty(), "unexpected trigger");
        step(g);
    }
    panic!("token event timeout");
}
fn submit(g: &mut Game, name: &str, target: Option<ObjectId>) {
    let id = *g
        .player(A)
        .hand
        .iter()
        .find(|&&x| g.obj(x).card.name == name)
        .unwrap();
    g.submit(
        A,
        Action::cast(id, target.map(Target::Object).into_iter().collect()),
    )
    .unwrap();
}
fn activate(g: &Game, id: ObjectId) -> Option<Action> {
    g.legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
}
fn check(g: &mut Game, p: &Printing) {
    check_count(g, p, p.chain.unwrap().ops[0].1);
}

fn check_count(g: &mut Game, p: &Printing, amount: i32) {
    let (_, _, tap) = p.chain.unwrap().ops[0];
    let spec = p.token.unwrap();
    let made = tokens(g);
    assert_eq!(made.len(), amount as usize, "{}", p.name);
    if spec.script.contains("Types:Creature Eldrazi Spawn") || spec.script.contains("Types:Creature Eldrazi Scion") {
        for &id in &made {
            let mut branch = g.clone();
            let choices = branch.legal_mana_actions(A, &|source| source == id);
            assert_eq!(choices.len(), 1);
            branch
                .submit(A, choices.into_iter().next().unwrap())
                .unwrap();
            assert!(!branch.battlefield.contains(&id) && branch.stack.is_empty());
            assert_eq!(tokens(&branch).len() + 1, made.len());
        }
    }
    for id in made {
        let v = g.card_view(id);
        assert_eq!(v.name, &spec.script.lines().next().unwrap()[5..]);
        assert_eq!((g.obj(id).owner, g.obj(id).controller), (A, A));
        assert_eq!(v.tapped, tap != 0);
        assert!(spec
            .script
            .lines()
            .any(|l| l == format!("PT:{}/{}", v.power.unwrap(), v.toughness.unwrap())));
        for (ty, key) in [
            (CardType::Artifact, "Artifact"),
            (CardType::Enchantment, "Enchantment"),
            (CardType::Creature, "Creature"),
        ] {
            assert_eq!(
                g.obj(id).card.types.has(ty),
                spec.script.contains(&format!("Types:{key}")) || key == "Creature"
            );
        }
        let types = spec
            .script
            .lines()
            .find_map(|l| l.strip_prefix("Types:"))
            .unwrap();
        for sub in types
            .split_whitespace()
            .skip_while(|s| *s != "Creature")
            .skip(1)
        {
            assert!(g.characteristics(id).types.has_subtype(sub), "{sub}");
        }
        for kw in spec.script.lines().filter_map(|l| l.strip_prefix("K:")) {
            assert!(
                format!("{:?}", v.keywords).contains(match kw {
                    "CARDNAME can't block." => "CantBlock",
                    _ => kw.split(':').next().unwrap(),
                }),
                "{kw} {:?}",
                v.keywords
            );
        }
    }
}
#[path = "token_flashback.rs"]
mod flashback;

pub fn verify(db: &mut CardDb, p: &Printing) {
    if p.chain.unwrap().target == "flashback" {
        return flashback::verify(db, p, check);
    }
    let c = p.chain.unwrap();
    let kind = c.target;
    if let Some(basis) = kind.strip_prefix("count_") {
        return counted(db, p, basis);
    }
    let ability = !c.cost.is_empty();
    let casting = matches!(
        kind,
        "enter" | "elf" | "attack_entry" | "brood" | "spell" | "cast_self"
    );
    let source_cost = &p.script.lines().nth(1).unwrap()[9..];
    let mut field = if ability {
        token_mana::lands(c.cost)
    } else if casting {
        token_mana::lands(source_cost)
    } else {
        vec![]
    };
    let mut grave = vec![];
    let mut hand = vec![];
    if kind == "grave" {
        grave.push(p.name)
    } else if casting {
        hand.push(p.name)
    } else {
        field.push(p.name)
    }
    if kind == "discard" {
        hand.push("Trial Draw")
    }

    let build = |db: &mut CardDb, field: &[&str], hand: &[&str]| {
        scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":hand,"battlefield":field,"graveyard":grave,"library":vec!["Island";16]},
            {"battlefield":["Memnite"],"library":vec!["Island";16]}],
            "start":{"active":0,"turn":4,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap()
    };
    if ability {
        let lookup = |g: &Game| {
            if kind == "grave" {
                g.player(A).graveyard[0]
            } else {
                *g.battlefield
                    .iter()
                    .find(|&&id| g.obj(id).card.name == p.name)
                    .unwrap()
            }
        };
        let poor = build(db, &field[1..], &hand);
        assert!(activate(&poor, lookup(&poor)).is_none(), "short payment");
        if kind == "discard" {
            let empty = build(db, &field, &[]);
            assert!(activate(&empty, lookup(&empty)).is_none());
        }
        let mut g = build(db, &field, &hand);
        let src = lookup(&g);
        if kind == "grave" {
            let mut wrong = g.clone();
            until(&mut wrong, |x| x.active == B && x.step == Step::Main1);
            pass(&mut wrong);
            assert_eq!(
                activate(&wrong, src).is_none(),
                p.script.contains("SorcerySpeed$ True")
            );
        }
        let action = activate(&g, src).unwrap();
        g.submit(A, action).unwrap();
        for _ in 0..5 {
            if matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            step(&mut g)
        }
        assert_eq!(g.stack.len(), 1);
        assert!(tokens(&g).is_empty());
        match kind {
            "sac" => assert!(g
                .player(A)
                .graveyard
                .iter()
                .any(|&id| g.obj(id).card.name == p.name)),
            "sac_land" => assert_eq!(g.player(A).graveyard.len(), 1),
            "discard" => assert!(g.player(A).hand.is_empty() && g.player(A).graveyard.len() == 1),
            "grave" => assert!(
                g.player(A).graveyard.is_empty()
                    && g.player(A)
                        .exile
                        .iter()
                        .any(|&id| g.obj(id).card.name == p.name)
            ),
            "tap" => assert!(g.obj(src).tapped),
            _ => panic!("{kind}"),
        }
        resolve(&mut g);
        check(&mut g, p);
        return;
    }
    if kind == "elf" || kind == "attack_entry" {
        let mut miss = build(db, &field, &hand);
        submit(&mut miss, p.name, None);
        resolve(&mut miss);
        assert!(miss.stack.is_empty() && tokens(&miss).is_empty());
        field.push(if kind == "elf" {
            "Llanowar Elves"
        } else {
            "Memnite"
        });
    }
    if matches!(kind, "die" | "lose" | "other" | "zombie") {
        hand.push("Trial Remove");
        if kind != "die" {
            field.push(if kind == "zombie" {
                "Walking Corpse"
            } else {
                "Memnite"
            })
        }
    }
    if kind == "hit" {
        hand.push("Shock");
        field.push("Mountain")
    }
    let probe = match p.name {
        "Etherium Spinner" => "Trial Four",
        "Madame Hydra" | "Worthy Knight" | "Deeproot Waters" => "Universal Automaton",
        "Rite of the Dragoncaller" => "Trial Ward",
        "Hero of Precinct One" => "Trial Gold",
        _ => "Trial Stone",
    };
    if matches!(kind, "own_cast" | "other_artifact") {
        hand.extend([probe, probe, "Memnite"]);
        field.extend(["Plains", "Island", "Island", "Island"]);
    }
    let mut g = build(db, &field, &hand);
    match kind {
        "attack_entry" => {
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(
                        *g.battlefield
                            .iter()
                            .find(|&&id| {
                                g.obj(id).controller == A && g.obj(id).card.name == "Memnite"
                            })
                            .unwrap(),
                        Target::Player(B),
                    )],
                },
            )
            .unwrap();
            until(&mut g, |s| s.step == Step::Main2);
            submit(&mut g, p.name, None);
            resolve(&mut g);
        }
        "enter" | "elf" => {
            submit(&mut g, p.name, None);
            assert!(tokens(&g).is_empty());
            resolve(&mut g);
        }
        "brood" => {
            let lands = field.repeat(2);
            let mut extra = build(db, &lands, &[p.name, p.name]);
            for expected in [1, 4] {
                submit(&mut extra, p.name, None);
                resolve(&mut extra);
                assert_eq!(tokens(&extra).len(), expected);
            }
            submit(&mut g, p.name, None)
        }
        "spell" | "cast_self" => submit(&mut g, p.name, None),
        "die" | "lose" | "other" | "zombie" | "hit" => {
            let dest = if matches!(kind, "die" | "hit") {
                p.name
            } else if kind == "zombie" {
                "Walking Corpse"
            } else {
                "Memnite"
            };
            let victim = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == A && g.obj(id).card.name == dest)
                .unwrap();
            if matches!(kind, "lose" | "other" | "zombie") {
                let mut wrong = g.clone();
                submit(
                    &mut wrong,
                    "Trial Remove",
                    Some(*g.battlefield.last().unwrap()),
                );
                resolve(&mut wrong);
                assert!(wrong.stack.is_empty() && tokens(&wrong).is_empty());
            }
            submit(
                &mut g,
                if kind == "hit" {
                    "Shock"
                } else {
                    "Trial Remove"
                },
                Some(victim),
            );
            resolve(&mut g);
        }
        "upkeep" => {
            if p.script.contains("ValidPlayer$ You") {
                until(&mut g, |g| g.active == B && g.step == Step::Main1);
                assert!(tokens(&g).is_empty());
            }
            until(&mut g, |g| !g.stack.is_empty());
            assert_eq!(g.step, Step::Upkeep);
        }
        "own_cast" | "other_artifact" => {
            let mut miss = g.clone();
            let blank = if matches!(p.name, "Efficient Construction" | "Mechan Assembler") {
                "Trial Blank"
            } else {
                "Memnite"
            };
            if blank == "Trial Blank" {
                let mut h = hand.clone();
                h.push(blank);
                miss = build(db, &field, &h)
            }
            submit(&mut miss, blank, None);
            assert_eq!(miss.stack.len(), 1);
            resolve(&mut miss);
            assert!(miss.stack.is_empty() && tokens(&miss).is_empty());
            if p.name == "Clarion Spirit" {
                g = miss
            }
            submit(&mut g, probe, None);
            if kind == "other_artifact" {
                resolve(&mut g)
            }
        }
        _ => panic!("{kind}"),
    }
    assert!(tokens(&g).is_empty());
    assert_eq!(
        g.stack.len(),
        if matches!(kind, "own_cast" | "cast_self") {
            2
        } else {
            1
        }
    );
    resolve(&mut g);
    check(&mut g, p);
    if p.script.contains("ActivationLimit$ 1") || p.name == "Clarion Spirit" {
        if !g.stack.is_empty() {
            resolve(&mut g)
        }
        submit(&mut g, probe, None);
        resolve(&mut g);
        assert!(g.stack.is_empty());
        check(&mut g, p);
    }
}

// Prove the count changes with the actual state, including zero results.
// The source being cast must not count as a card still in hand or graveyard.
fn counted(db: &mut CardDb, p: &Printing, kind: &str) {
    let price = &p.script.lines().nth(1).unwrap()[9..];
    for extra in [false, true] {
        let mut field = token_mana::lands(price);
        let mut other = vec!["Llanowar Elves"];
        let mut hand = vec![p.name];
        let mut grave = vec![];
        let mut life = 20;
        let expected = match kind {
            "domain" => {
                if extra {
                    field.extend(["Mountain", "Swamp", "Island", "Plains"]);
                }
                if extra {
                    5
                } else if p.name == "Spore Burst" {
                    1
                } else {
                    3
                }
            }
            "tapped" => {
                field.extend(["Memnite", "Memnite", "Ornithopter"]);
                if extra {
                    2
                } else {
                    0
                }
            }
            "their_artifacts" => {
                field.push("Memnite");
                if extra {
                    other.extend(["Memnite", "Ornithopter"]);
                }
                if extra {
                    2
                } else {
                    0
                }
            }
            "elves" => {
                field.push("Memnite");
                if extra {
                    field.extend(["Llanowar Elves"; 2]);
                }
                if extra {
                    2
                } else {
                    0
                }
            }
            "creatures" => {
                if extra {
                    field.extend(["Memnite"; 2]);
                }
                if extra {
                    3
                } else {
                    1
                }
            }
            "opponents" => 1,
            "spells_grave" => {
                grave.push("Memnite");
                if extra {
                    grave.extend(["Shock", "Divination"]);
                }
                if extra {
                    2
                } else {
                    0
                }
            }
            "converge" => {
                field = if extra {
                    vec!["Plains", "Island", "Swamp", "Forest"]
                } else {
                    vec!["Plains"; 4]
                };
                if extra {
                    4
                } else {
                    1
                }
            }
            "hand" => {
                if extra {
                    hand.extend(["Island"; 3]);
                }
                if extra {
                    3
                } else {
                    0
                }
            }
            "life" => {
                life = if extra { 23 } else { 4 };
                life
            }
            "fateful" => {
                life = if extra { 5 } else { 6 };
                if extra {
                    5
                } else {
                    2
                }
            }
            "gather" => {
                grave.push("Divination");
                if extra {
                    grave.extend([p.name; 2]);
                }
                if extra {
                    4
                } else {
                    2
                }
            }
            "wolves" | "deaths" => {
                if extra {
                    field.push("Memnite");
                    hand.push("Trial Remove");
                }
                if kind == "wolves" {
                    if extra {
                        3
                    } else {
                        1
                    }
                } else if extra {
                    1
                } else {
                    0
                }
            }
            _ => panic!("{}", kind),
        };
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":hand,"battlefield":field,"graveyard":grave,"life":life,"library":["Island"]},
            {"battlefield":other,"library":["Island"]}],
            "start":{"active":0,"turn":4,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        if extra && kind == "tapped" {
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let attackers = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).card.name == "Memnite")
                .map(|&id| (id, Target::Player(B)))
                .collect();
            g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
            until(&mut g, |s| s.step == Step::Main2);
        }
        if extra && matches!(kind, "wolves" | "deaths") {
            let id = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).card.name == "Memnite")
                .unwrap();
            submit(&mut g, "Trial Remove", Some(id));
            resolve(&mut g);
        }
        if kind == "their_artifacts" {
            let src = g.player(A).hand[0];
            assert!(g
                .check_action(A, &Action::cast(src, vec![Target::Player(A)]))
                .is_err());
            g.submit(A, Action::cast(src, vec![Target::Player(B)]))
                .unwrap();
        } else {
            submit(&mut g, p.name, None);
        }
        assert!(tokens(&g).is_empty());
        resolve(&mut g);
        check_count(&mut g, p, expected);
    }
}

// Combat entry is not declaration: a newly attacking token does not trigger
// "whenever a creature attacks". Inspect it before and after combat damage.
pub fn combat(db: &mut CardDb, p: &Printing, kind: &str) {
    let defend = kind == "kazuul";
    let player = if defend { B } else { A };
    let target = if defend { A } else { B };
    for positive in [true, false] {
        let mut home = vec![p.name];
        let mut away = vec!["Walking Corpse"];
        let mut grave = vec![];
        let mut attack = vec![p.name];
        let mut count = if positive {
            p.chain.unwrap().ops[0].1
        } else {
            0
        };
        let mut can_pay = false;
        let mut block = false;
        match kind {
            "marshal" => {
                home.extend(["Memnite"; 2]);
                attack.push("Memnite");
                if positive {
                    attack.push("Memnite");
                }
            }
            "kraken" | "sand" => {
                home.extend(["Island"; 4]);
                block = !positive;
            }
            "rooftop" => {
                home.extend(["Memnite"; 2]);
                attack = if positive {
                    vec!["Memnite"; 2]
                } else {
                    vec!["Memnite"]
                };
                block = !positive;
            }
            "enrage" => block = positive,
            "darkstar" => {
                if !positive {
                    home.push("Darkstar");
                }
            }
            "vampire" | "villain" => {
                home.push("Memnite");
                if !positive {
                    attack = vec!["Memnite"];
                }
            }
            "power" => {
                home.push(if positive {
                    "Rumbling Baloth"
                } else {
                    "Walking Corpse"
                });
            }
            "militia" => {
                home.extend(["Memnite", "Plains"]);
                attack = vec!["Memnite"];
                can_pay = true;
            }
            "harrier" => {
                home.extend(["Plains"; 2]);
                can_pay = true;
            }
            "kazuul" => {
                away.extend(["Plains"; 3]);
                attack = vec!["Walking Corpse"];
                can_pay = true;
            }
            "planet" | "klingon" => {
                home.extend(["Memnite"; 2]);
                attack = if positive { vec!["Memnite"; 2] } else { vec![] };
            }
            "worf" => {
                if positive {
                    home.extend(["Memnite", "Universal Automaton"]);
                    attack.extend(["Memnite", "Universal Automaton"]);
                    count = 2;
                } else {
                    count = 1;
                }
            }
            "wolves" => {
                grave.push("Island");
                if positive {
                    grave.extend(["Memnite"; 2]);
                    count = 2;
                }
            }
            "delirium" => {
                grave.extend(["Island", "Shock", "Divination"]);
                if positive {
                    grave.push("Walking Corpse");
                }
            }
            "twin" | "cats" | "bird" => {
                if !positive {
                    attack.clear();
                }
            }
            _ => panic!("{}", kind),
        }
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":["Trial Remove"],"battlefield":home,"graveyard":grave,"library":vec!["Island";16]},
            {"battlefield":away,"library":vec!["Island";16]}],
            "start":{"active":usize::from(defend),"turn":4,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        until(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        let mut pool = g.battlefield.clone();
        let mut attackers = vec![];
        for name in attack {
            let pos = pool
                .iter()
                .position(|&id| g.obj(id).controller == player && g.obj(id).card.name == name)
                .unwrap();
            attackers.push((pool.remove(pos), Target::Player(target)));
        }
        let first = attackers.first().map(|x| x.0);
        let src = g.battlefield[0];
        g.submit(player, Action::DeclareAttackers { attackers })
            .unwrap();
        if matches!(kind, "kraken" | "rooftop" | "sand" | "enrage") {
            until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let blocks = if block {
                vec![(
                    *g.battlefield
                        .iter()
                        .find(|&&x| {
                            g.obj(x).controller == B && g.obj(x).card.name == "Walking Corpse"
                        })
                        .unwrap(),
                    first.unwrap(),
                )]
            } else {
                vec![]
            };
            g.submit(B, Action::DeclareBlockers { blocks }).unwrap();
            until(&mut g, |g| !g.stack.is_empty() || g.step == Step::Main2);
        }
        assert!(tokens(&g).is_empty());
        if count > 0 || can_pay || kind == "wolves" {
            assert_eq!(g.stack.len(), 1, "{} trigger", p.name);
            assert_eq!(g.stack[0].controller, A);
            if kind == "power" {
                // Removing the only creature with power >= 4 in response
                // makes the intervening condition false at resolution.
                let mut lost = g.clone();
                submit(&mut lost, "Trial Remove", Some(g.battlefield[1]));
                resolve(&mut lost);
                resolve(&mut lost);
                assert!(tokens(&lost).is_empty());
            }
            resolve(&mut g);
            if can_pay {
                let yes = positive != defend;
                g.submit(
                    player,
                    Action::PickOptions {
                        picks: vec![usize::from(!yes)],
                    },
                )
                .unwrap();
                let tapped = g
                    .battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == "Plains" && g.obj(id).tapped)
                    .count();
                assert_eq!(
                    tapped,
                    if !yes {
                        0
                    } else if defend {
                        3
                    } else if kind == "harrier" {
                        2
                    } else {
                        1
                    }
                );
            }
        }
        assert!(g.stack.is_empty(), "{}", p.name);
        let made = tokens(&g);
        assert_eq!(made.len(), count as usize, "{}", p.name);
        let attacking = p.script.contains("TokenAttacking$ True");
        if kind == "twin" && positive {
            let v = g.card_view(made[0]);
            let source = g.card_view(src);
            assert_eq!((v.power, v.toughness), (source.power, source.toughness));
            assert!(!v.tapped && g.obj(made[0]).card.types.has(CardType::Artifact));
        } else if kind == "planet" && positive {
            let id = made[0];
            assert!(g.obj(id).tapped && g.obj(id).card.types.has(CardType::Land));
            assert!(g.legal_mana_actions(A, &|x| x == id).is_empty());
        } else {
            check_count(&mut g, p, count);
        }
        for &id in &made {
            assert_eq!((g.obj(id).owner, g.obj(id).controller), (A, A));
            assert_eq!(
                g.combat
                    .as_ref()
                    .and_then(|c| c.attackers.iter().find(|v| v.0 == id))
                    .map(|v| v.1),
                if attacking {
                    Some(Target::Player(B))
                } else {
                    None
                }
            );
        }
        if kind == "cats" && positive {
            for (blocked, life) in [(src, 18), (made[0], 15)] {
                let mut branch = g.clone();
                until(&mut branch, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                let blocker = *branch
                    .battlefield
                    .iter()
                    .find(|&&id| branch.obj(id).controller == B)
                    .unwrap();
                branch
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(blocker, blocked)],
                        },
                    )
                    .unwrap();
                until(&mut branch, |g| g.step == Step::Main2);
                assert_eq!(branch.player(B).life, life);
                assert_eq!(branch.player(A).life, 22);
            }
        }
        let expires = matches!(kind, "harrier" | "twin") && positive;
        if expires {
            until(&mut g, |s| !s.stack.is_empty());
            assert!(g.battlefield.contains(&made[0]));
            resolve(&mut g);
            assert!(!g.battlefield.contains(&made[0]));
        }
        until(&mut g, |s| s.step == Step::Main2);
        assert_eq!(tokens(&g).len(), if expires { 0 } else { count as usize });
        if kind == "cats" && positive {
            assert_eq!(g.player(A).life, 22);
            assert_eq!(g.player(B).life, 14);
        }
        if kind == "planet" && positive {
            until(&mut g, |s| s.active == B && s.step == Step::Main1);
            until(&mut g, |s| s.active == A && s.step == Step::Main1);
            let options = g.legal_mana_actions(A, &|x| x == made[0]);
            assert_eq!(options.len(), 5);
            for action in options {
                let mut branch = g.clone();
                branch.submit(A, action).unwrap();
                assert!(branch.obj(made[0]).tapped);
            }
        }
    }
}
