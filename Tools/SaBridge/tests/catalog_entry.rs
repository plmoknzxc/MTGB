mod support;
use mtg_engine::card::CardType;
use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}
// Derive the expected result from Oracle, independently of the scripted SVar.
#[test]
fn permanent_entry_and_response() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let mut count = 0;
    let mut triggered = 0;
    for p in CARDS {
        if p.token.is_some() || !p.self_trigger.is_empty() {
            continue; // Tokens and self boosts have separate event tests.
        }
        let field = |k: &str| {
            p.script
                .lines()
                .find_map(|line| line.strip_prefix(k))
                .unwrap_or("")
        };
        if !p.target_text.is_empty() {
            continue;
        } // catalog_trigger_targets
        if p.script.contains("DB$ Scry ") || p.script.contains("DB$ Surveil ") {
            continue;
        } // catalog_arrange
        let ty = field("Types:");
        let trigger = !ty.contains("Land")
            && p.script.lines().any(|line| {
                line.starts_with("T:Mode$ ChangesZone") && line.contains("Destination$ Battlefield")
            });
        if !trigger
            && !ty.starts_with("Artifact Creature ")
            && !ty.starts_with("Enchantment Creature ")
        {
            continue;
        }
        let mana: Vec<_> = field("ManaCost:")
            .split_whitespace()
            .flat_map(|m| match if matches!(m.as_bytes(),[a,b] if b"WUBRG".contains(a) && b"WUBRGP".contains(b)) { &m[..1] } else {m} {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap_or_else(|_| panic!("{} {n}", p.name))],
            })
            .collect();
        let fixture=serde_json::from_value(json!({
            "name":p.zh,
            "players":[{"hand":[p.name],"battlefield":mana,
                         "library":["Swamp","Island","Mountain","Forest","Plains","Wastes","Sol Ring","Tundra","Plains","Forest"]},
                        {"hand":["Counterspell","Unsummon"],"battlefield":["Island","Island"],"library":["Island","Island"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = scenario::build(&mut db, &fixture).unwrap();
        let card = g.player(A).hand[0];
        let name = p.name;
        g.submit(A, Action::cast(card, vec![]))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(g.stack.len(), 1, "{name}");
        // Countered casts never enter and never trigger.
        let mut counter = g.clone();
        pass(&mut counter);
        let counterspell = counter.player(B).hand[0];
        let target = counter.stack[0].source;
        counter
            .submit(B, Action::cast(counterspell, vec![Target::Object(target)]))
            .unwrap();
        resolve(&mut counter);
        assert!(
            counter.stack.is_empty() && counter.player(A).graveyard.len() == 1,
            "{name}"
        );
        assert_eq!(counter.player(A).library.len(), 10, "{name}");
        assert_eq!(counter.player(A).life, 20, "{name}");

        resolve(&mut g);
        count += 1;
        let id = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).def.name == name)
            .unwrap();
        let types = &g.obj(id).def.types;
        for (word, kind) in [
            ("Creature", CardType::Creature),
            ("Artifact", CardType::Artifact),
            ("Enchantment", CardType::Enchantment),
        ] {
            assert_eq!(
                types.has(kind),
                ty.split_whitespace().any(|s| s == word),
                "{name} {word}"
            );
        }
        assert_eq!(g.stack.len(), usize::from(trigger), "{name}");
        if !trigger {
            continue;
        }
        support::record(name);
        triggered += 1;
        assert_eq!(g.stack[0].source, id, "{name}");
        assert!(
            g.stack[0].ctx.more.as_ref().is_some_and(|m| m.triggered),
            "{name}"
        );
        let rules = field("Oracle:");
        let (draw, mill, life) = if rules.contains("draw a card.") {
            (1, 0, 0)
        } else if let Some((_, tail)) = rules.split_once("you gain ") {
            (
                0,
                0,
                tail.split_whitespace()
                    .next()
                    .unwrap()
                    .parse::<i32>()
                    .unwrap(),
            )
        } else {
            let word = rules
                .split_once("mill ")
                .unwrap()
                .1
                .split_whitespace()
                .next()
                .unwrap();
            (
                0,
                [
                    "zero", "a", "two", "three", "four", "five", "six", "seven", "eight", "nine",
                ]
                .iter()
                .position(|&s| s == word)
                .unwrap(),
                0,
            )
        };
        assert_eq!(g.player(A).life, 20, "{name}");
        assert_eq!(g.player(A).library.len(), 10, "{name}");
        for bounce in [false, true] {
            let mut game = g.clone();
            if bounce {
                pass(&mut game);
                let spell = game.player(B).hand[1];
                game.submit(B, Action::cast(spell, vec![Target::Object(id)]))
                    .unwrap();
                resolve(&mut game);
                assert!(
                    !game.battlefield.contains(&id) && game.stack.len() == 1,
                    "{name}"
                );
            }
            resolve(&mut game);
            assert!(game.stack.is_empty(), "{name}");
            let a = game.player(A);
            assert_eq!(a.life, 20 + life, "{name}");
            assert_eq!(a.hand.len(), draw + usize::from(bounce), "{name}");
            assert_eq!(a.library.len(), 10 - draw - mill, "{name}");
            assert_eq!(a.graveyard.len(), mill, "{name}");
            assert_eq!(game.player(B).life, 20, "{name}");
            assert_eq!(game.player(B).library.len(), 2, "{name}");
        }
    }
    assert!(count >= 258 && triggered >= 71);
    println!("Verified {count} permanents, {triggered} mandatory triggers");
}
