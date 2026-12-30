mod support;

use mtg_engine::card::CounterKind;
use mtg_engine::{
    scenario, Action, CardDb, Choices, Decision, Game, ObjectId, PlayerId, Step, Target,
};
use mtgb_sa::{catalog_db, Printing, CARDS};
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const WALKER: &str = "Teferi, Hero of Dominaria";
const CRYPT: &str = "Tormod's Crypt";

fn database() -> CardDb {
    catalog_db(&[
        "Name:Test Green Giant\nManaCost:4 G\nTypes:Creature Giant\nPT:1/20",
        "Name:Test Blue Giant\nManaCost:4 U\nTypes:Creature Giant\nPT:1/20",
        "Name:Test Snow Goblin\nManaCost:1 R\nTypes:Snow Creature Goblin\nPT:1/3",
        "Name:Test Frozen Summit\nManaCost:no cost\nTypes:Snow Land Mountain Forest",
    ])
}

fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

fn resolve(g: &mut Game) {
    let depth = g.stack.len();
    pass(g);
    pass(g);
    assert_eq!(g.stack.len() + 1, depth);
}

fn find(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).def.name == name)
        .unwrap()
}

fn cast(g: &mut Game, name: &str, target: Target) {
    let card = g.player(A).hand[0];
    assert_eq!(g.obj(card).def.name, name);
    let action = g
        .legal_actions_of_card(A, card)
        .into_iter()
        .find(|a| {
            matches!(a, Action::Cast { choices, .. }
            if choices.targets.iter().flatten().copied().eq([target]))
        })
        .unwrap_or_else(|| panic!("{name} omitted {target:?}"));
    g.submit(A, action).unwrap_or_else(|e| panic!("{name} {e}"));
    let item = g.stack.last().unwrap();
    assert_eq!(item.targets, vec![vec![target]]);
    // No value of X is announced or paid for these spells.
    assert_eq!(item.x, 0, "{name}");
}

fn respond(g: &mut Game, source: &str, targets: Vec<Vec<Target>>) {
    let id = find(g, source);
    g.submit(
        A,
        Action::Activate {
            source: id,
            index: 0,
            choices: Choices::targets(targets),
        },
    )
    .unwrap();
    assert_eq!(g.stack.len(), 2);
    resolve(g);
}

// Independent expectations from printed rules, not from the engine's SVar expressions.
// The two positions have 5/9 lands, 2/4 Mountains, 3/5 basic land types, 0/2 snow
// permanents, 1/4 creatures, 0/2 Goblins and 2/3 artifacts under the caster's control.
fn amount(name: &str, high: bool) -> i32 {
    let cases = match name {
        "Galvanic Blast" => [2, 4],
        "Welding Sparks" => [5, 6],
        "Feedback Bolt" => [2, 3],
        "Scrapyard Salvo" | "Goblin War Strike" | "Skred" => [0, 2],
        "Massive Raid" | "Outnumber" | "Mob Justice" | "Ultimate Alliance" => [1, 4],
        "Seismic Strike" | "Spitting Earth" | "Rockslide Ambush" | "Spire Barrage" => [2, 4],
        "Earth Tremor" | "Ground Assault" | "Rumbling Rockslide" | "Stonefury" => [5, 9],
        "Tribal Flames" => [3, 5],
        "Artillery Blast" => [4, 6],
        "Fiery Impulse" => [2, 3],
        "Unholy Heat" => [2, 6],
        "Kindle" | "Flame Burst" => [2, 5],
        "Galvanic Bombardment" => [2, 3],
        "Sudden Impact" | "Storm Seeker" => [1, 5],
        "Planetary Bombardment" => [2, 4],
        "Lightning Dart" => [1, 4],
        "Brimstone Volley" | "Thermal Blast" | "Cackling Flames" | "Galvanize" | "Bring Low" => {
            [3, 5]
        }
        _ => panic!("add independent damage expectations for {name}"),
    };
    cases[usize::from(high)]
}

fn position(db: &mut CardDb, name: &str, high: bool) -> (Game, ObjectId, ObjectId) {
    let mut field = vec![
        "Mountain",
        "Mountain",
        "Forest",
        "Forest",
        "Plains",
        "Memnite",
        "Welding Jar",
    ];
    // Six cards but just three card types and one instant, even though the opponent has spells.
    let mut grave = vec![
        "Shock",
        "Mountain",
        "Island",
        "Forest",
        "Grizzly Bears",
        "Grizzly Bears",
    ];
    let mut theirs = vec!["Shock", "Tome Scour", "Memnite"];
    if high {
        field.extend([
            "Mountain",
            "Island",
            "Swamp",
            "Test Frozen Summit",
            CRYPT,
            "Test Snow Goblin",
            "Raging Goblin",
            "Grizzly Bears",
        ]);
        grave.push("Tome Scour");
        match name {
            "Brimstone Volley" | "Planetary Bombardment" => field.push("Mogg Fanatic"),
            // Preserve a blue source even if the planner spends one for {1}.
            "Galvanize" => field.extend(["Courier's Capsule", "Island"]),
            "Scrapyard Salvo" => grave.extend(["Welding Jar", "Memnite"]),
            "Kindle" | "Flame Burst" | "Galvanic Bombardment" => {
                grave.push(name);
                theirs.extend([name, name]);
            }
            _ => {}
        }
    }
    let giant = if high {
        "Test Blue Giant"
    } else {
        "Test Green Giant"
    };
    let hand = if high {
        vec![name]
    } else {
        vec![name, "Island"]
    };
    let fixture = serde_json::from_value(json!({
        "name":name, "players":[
            {"hand":hand,"battlefield":field,"graveyard":grave,"library":["Island","Forest","Mountain"]},
            {"hand":vec!["Shock"; if high {5} else {1}],"battlefield":[giant,"Mountain","Test Snow Goblin","Memnite",WALKER],
             "graveyard":theirs,"library":["Island"]}
        ], "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(db, &fixture).unwrap();
    let id = find(&g, giant);
    let walker = find(&g, WALKER);
    std::sync::Arc::make_mut(&mut g.objects[walker.0 as usize])
        .counters
        .insert(CounterKind::loyalty(), 20);
    if name == "Bring Low" && high {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if name == "Artillery Blast" {
        assert!(g
            .check_action(
                A,
                &Action::cast(g.player(A).hand[0], vec![Target::Object(id)])
            )
            .is_err());
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    (g, id, walker)
}

fn noncombat(db: &mut CardDb, p: &Printing, high: bool) {
    let name = p.name;
    let (g, id, walker) = position(db, name, high);
    let oracle = p.script.split_once("Oracle:").unwrap().1;
    let any = oracle.contains("any target");
    let targets = [
        (
            Target::Object(id),
            any || oracle.contains("target creature") || oracle.contains("target tapped creature"),
        ),
        (
            Target::Object(walker),
            any || oracle.contains("or planeswalker"),
        ),
        (Target::Player(B), any || oracle.contains("target player")),
        (Target::Object(find(&g, "Forest")), false),
    ];
    assert!(targets.iter().any(|(_, legal)| *legal), "{name}");
    for (target, legal) in targets {
        let card = g.player(A).hand[0];
        assert_eq!(
            g.check_action(A, &Action::cast(card, vec![target])).is_ok(),
            legal,
            "{name} {target:?}"
        );
        if !legal {
            continue;
        }
        let mut game = g.clone();
        cast(&mut game, name, target);
        if high {
            match name {
                "Brimstone Volley" | "Planetary Bombardment" => {
                    respond(&mut game, "Mogg Fanatic", vec![vec![Target::Player(A)]])
                }
                "Galvanize" => respond(&mut game, "Courier's Capsule", vec![]),
                _ => {}
            }
        }
        resolve(&mut game);
        let wanted = amount(name, high);
        let observed = [
            game.obj(id).damage,
            20 - game.obj(walker).counters[&CounterKind::loyalty()],
            20 - game.player(B).life,
        ];
        let expected = [
            Target::Object(id),
            Target::Object(walker),
            Target::Player(B),
        ]
        .map(|t| if t == target { wanted } else { 0 });
        assert_eq!(observed, expected, "{name} {target:?} high={high}");
        assert!(game.stack.is_empty());
        assert_eq!(game.pending(), Decision::Priority { player: A });
        assert!(game
            .player(A)
            .graveyard
            .iter()
            .any(|&s| game.obj(s).def.name == name));
    }
}

fn combat(db: &mut CardDb, name: &str, high: bool) {
    let mut field = vec![
        "Mountain",
        "Mountain",
        "Plains",
        "Forest",
        "Test Green Giant",
    ];
    if high {
        field.extend(["Grizzly Bears", "Raging Goblin"]);
    }
    let setup = serde_json::from_value(json!({
        "name":name,"players":[
            {"hand":[name],"battlefield":field,"library":["Island"]},
            {"battlefield":["Test Blue Giant"],"library":["Island"]}
        ],"start":{"turn":4,"active":0,"phase":"main1"}
    }))
    .unwrap();
    let mut g = scenario::build(db, &setup).unwrap();
    let attacker = find(&g, "Test Green Giant");
    let blocker = find(&g, "Test Blue Giant");
    if matches!(name, "Divine Retribution" | "Outflank") {
        assert!(g.legal_actions_of_card(A, g.player(A).hand[0]).is_empty());
    }
    let stop = match name {
        "Firecannon Blast" if high => Step::Main2,
        "Firecannon Blast" => Step::Main1,
        _ => Step::DeclareBlockers,
    };
    for _ in 0..30 {
        match g.pending() {
            Decision::Priority { player: A } if g.step == stop => break,
            Decision::DeclareAttackers { .. } => {
                let mut attackers = vec![(attacker, Target::Player(B))];
                if high {
                    attackers.push((find(&g, "Grizzly Bears"), Target::Player(B)));
                }
                g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
            }
            Decision::DeclareBlockers { .. } => {
                g.submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(blocker, attacker)],
                    },
                )
                .unwrap();
            }
            _ => pass(&mut g),
        }
    }
    assert_eq!(g.step, stop);
    for victim in [attacker, blocker] {
        let mut branch = g.clone();
        let target = Target::Object(victim);
        if name == "Divine Retribution" && victim == blocker {
            assert!(branch
                .check_action(A, &Action::cast(branch.player(A).hand[0], vec![target]))
                .is_err());
            continue;
        }
        let expected = match name {
            "Firecannon Blast" => [3, 6],
            "Outflank" => [1, 3],
            _ => [1, 2],
        }[usize::from(high)];
        let before = branch.obj(victim).damage;
        cast(&mut branch, name, target);
        resolve(&mut branch);
        assert_eq!(
            branch.obj(victim).damage - before,
            expected,
            "{name} high={high}"
        );
    }
}

#[test]
fn variable_damage_uses_real_counts_and_legal_targets() {
    let mut db = database();
    let mut tested = 0;
    for p in CARDS.iter().filter(|p| !p.damage.is_empty()) {
        for high in [false, true] {
            match p.name {
                "Divine Retribution" | "Outflank" | "Dogpile" | "Firecannon Blast" => {
                    combat(&mut db, p.name, high)
                }
                _ => noncombat(&mut db, p, high),
            }
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested > 0);
    println!("Checked {tested} damage spells below and above their conditions");
}

#[test]
fn metalcraft_is_checked_again_after_the_third_artifact_is_sacrificed() {
    let name = "Galvanic Blast";
    let (mut g, _, _) = position(&mut database(), name, true);
    cast(&mut g, name, Target::Player(B));
    let mut unopposed = g.clone();
    resolve(&mut unopposed);
    assert_eq!(unopposed.player(B).life, 16);
    respond(&mut g, CRYPT, vec![vec![Target::Player(B)]]);
    resolve(&mut g);
    assert_eq!(g.player(B).life, 18);
}

#[test]
fn targeted_hand_size_excludes_instant_cast_in_response() {
    let mut db = database();
    for name in ["Storm Seeker", "Sudden Impact"] {
        let (mut g, _, _) = position(&mut db, name, true);
        cast(&mut g, name, Target::Player(B));
        pass(&mut g);
        g.submit(
            B,
            Action::cast(g.player(B).hand[0], vec![Target::Player(A)]),
        )
        .unwrap();
        resolve(&mut g);
        assert_eq!(g.player(B).hand.len(), 4);
        resolve(&mut g);
        assert_eq!(g.player(B).life, 16);
    }
}
