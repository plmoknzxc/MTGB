//! Test exact and insufficient taxed payments, then follow the cast spell
//! through the stack and compare its entry under simultaneous modifiers.
use super::*;
use std::sync::{Arc, OnceLock};

fn attach_library(g: &mut Game) {
    static LIBRARY: OnceLock<Arc<mtg_engine::db::CardLibrary>> = OnceLock::new();
    let cards = LIBRARY
        .get_or_init(|| Arc::new(mtg_engine::db::CardLibrary::new(practice::catalog_db(&[]))));
    g.set_card_library(cards.clone());
}

/// Control the source of the entering trigger. The Warden triggers both times,
/// but only the Missionary's own ability can be copied by the last seat.
pub(super) fn spawn_regression(db: &mut CardDb) {
    for seats in [2, 4] {
        for (name, gain) in [("Lone Missionary", 4), ("Runeclaw Bear", 0)] {
            let mut g = game(db, seats, &[name], &["Essence Warden"], &["Aboleth Spawn"]);
            let mut row = json!({"paths":[]});
            cast(&mut g, name, &[], &[], &mut row);
            assert_eq!(g.battlefield.len(), 3);
            let mut expected = vec![20; seats];
            expected[0] += 1 + gain;
            expected[seats - 1] += gain;
            let actual: Vec<_> = g.players.iter().map(|p| p.life).collect();
            assert_eq!(
                actual, expected,
                "Aboleth Spawn against {name}, {seats} seats"
            );
        }
    }
}

/// Exercise a one-or-more trigger with and without suppression, including
/// a mixed batch where one artifact can still cause abilities to trigger.
pub(super) fn supplier_regression(db: &mut CardDb) {
    for seats in [2, 4] {
        for suppressed in [false, true] {
            let opponent: &[&str] = if suppressed { &["Hushbringer"] } else { &[] };
            let name = "Expedition Supplier";
            let mut g = game(db, seats, &[name], &[], opponent);
            attach_library(&mut g);
            cast(&mut g, name, &[], &[], &mut json!({"paths":[]}));
            let ours: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).controller == A)
                .collect();
            assert_eq!(ours.len(), if suppressed { 1 } else { 2 });
            let supplier = *ours
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .unwrap();
            if !suppressed {
                let knife = *ours
                    .iter()
                    .find(|&&id| g.obj(id).card.name == "Utility Knife")
                    .unwrap();
                assert_eq!(g.obj(knife).attached_to, Some(supplier));
            }
        }

        for mixed in [false, true] {
            let mut players = vec![json!({"life":20, "library":["Island"]}); seats];
            let mut yard = vec!["Ornithopter"];
            if mixed {
                yard.push("Darksteel Relic");
            }
            players[0]["hand"] = json!(["Open the Vaults"]);
            players[0]["graveyard"] = json!(yard);
            players[0]["battlefield"] = json!(["Elvish Archivist"]);
            players[seats - 1]["battlefield"] = json!(["Torpor Orb"]);
            let scenario: scenario::Scenario = serde_json::from_value(json!({
                "name":"mixed entries","players":players,
                "start":{"active":0,"turn":5,"phase":"main1"}
            }))
            .unwrap();
            let mut g: Game = scenario::build(db, &scenario).unwrap().into();
            fund(&mut g, [2, 0, 0, 0, 0, 4]);
            let elf = g.battlefield[0];
            assert_eq!(g.obj(elf).card.name, "Elvish Archivist");
            cast(
                &mut g,
                "Open the Vaults",
                &[],
                &[],
                &mut json!({"paths":[]}),
            );
            assert_eq!(g.battlefield.len(), 2 + yard.len());
            let view = g.card_view(elf);
            let bonus = if mixed { 2 } else { 0 };
            assert_eq!((view.power, view.toughness), (Some(bonus), Some(1 + bonus)));
        }
    }
}

fn fund(g: &mut Game, cost: [u32; 6]) {
    g.players[0].pool = Default::default();
    for (color, n) in cost.into_iter().enumerate() {
        if n > 0 {
            g.players[0]
                .pool
                .add_n(Mana::new(color, None, ManaVia::Effect), n);
        }
    }
}

pub(super) fn check(
    db: &mut CardDb,
    seats: usize,
    spec: &Value,
    row: &mut Value,
) -> (Value, Value) {
    let cards = spec["cards"].as_array().unwrap();
    let name = cards[0].as_str().unwrap();
    let script = practice::printing(name).face_script(false);
    let field = |key: &str| script.lines().find_map(|l| l.strip_prefix(key)).unwrap();
    let creature = field("Types:").split_whitespace().any(|t| t == "Creature");
    assert_eq!(spec["params"]["creature"], creature);
    let mut cost = [0u32; 6];
    for pip in field("ManaCost:").split_whitespace() {
        if let Ok(n) = pip.parse::<u32>() {
            cost[5] += n;
        } else {
            assert_eq!(pip.len(), 1);
            cost["WUBRGC".find(pip).unwrap()] += 1;
        }
    }
    let mut life = vec![20i32; seats];
    let suppressed = cards.len() == 3;
    // With the exact payment no one has mana left to pay Strict Proctor.
    // Neither suppression nor countering changes tap replacements.
    let delta = i32::from(!suppressed && name != "Strict Proctor");
    let mut bonus = 0;
    let mut tapped = false;
    let mut us = vec![];
    let mut them = vec![];
    for item in cards[1..].iter().chain(spec["extras"].as_array().unwrap()) {
        let card = item.as_str().unwrap();
        match card {
            "Torpor Orb" | "Hushwing Gryff" | "Tocatli Honor Guard" | "Hushbringer"
                if suppressed && creature => {}
            "Sphere of Resistance" | "Grand Arbiter Augustin IV" => cost[5] += 1,
            "Vryn Wingmare" | "Thorn of Amethyst" | "Thalia, Guardian of Thraben" | "Glowrider"
                if !creature =>
            {
                cost[5] += 1
            }
            "Spellshock" => life[0] -= 2,
            "Kambal, Consul of Allocation" if !creature => {
                life[0] -= 2;
                life[seats - 1] += 2;
            }
            "Ruric Thar, the Unbowed" if !creature => life[0] -= 6,
            "Authority of the Consuls" | "Essence Warden" | "Soul Warden" if creature => {
                tapped |= card == "Authority of the Consuls";
                life[seats - 1] += delta;
            }
            _ if creature => {
                match card {
                    "Impact Tremors" | "Witty Roastmaster" | "Corpse Knight" => {
                        for v in &mut life[1..] {
                            *v -= delta;
                        }
                    }
                    "Impassioned Orator" => life[0] += delta,
                    "Glorious Anthem" | "Gaea's Anthem" | "Benalish Marshal"
                    | "Spear of Heliod" => bonus += 1,
                    _ => panic!("unmodeled creature modifier {card}"),
                }
                us.push(card);
                continue;
            }
            _ => panic!("unmodeled modifier {card}"),
        }
        them.push(card);
    }
    let mut g = game(db, seats, &[name], &us, &them);
    if practice::needs_card_library(name) {
        attach_library(&mut g);
    }
    fund(&mut g, cost);
    let id = card(&g, name);
    row["stage"] = json!("exact taxed price");
    let action = menu_cast(&g, id, &[], &[], row).expect("missing taxed cast");
    row["stage"] = json!("one short");
    let mut short = cost;
    short[5] -= 1;
    fund(&mut g, short);
    let denied = g.check_action(A, &action).is_err()
        && menu_cast(&g, id, &[], &[], &mut json!({"paths":[]})).is_none();
    fund(&mut g, cost);
    let price = g.player(A).pool.counts();
    row["stage"] = json!("pay");
    send(&mut g, action);
    let spell = g.obj(id).moved_to.expect("spell did not leave hand");
    assert_eq!(g.stack[0].source, spell);
    assert_eq!(g.stack[0].controller, A);
    let remaining = g.player(A).pool.total();
    row["stage"] = json!("resolve");
    let mut quiet_entry = false;
    if suppressed {
        assert_eq!(g.stack.len(), 1, "unexpected cast trigger");
        for _ in 0..seats {
            assert!(matches!(g.pending(), Decision::Priority { .. }));
            send(&mut g, Action::Pass);
        }
        quiet_entry = g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. });
    }
    settle(&mut g);
    quiet_entry &= g.battlefield.len() == us.len() + them.len() + 1;
    let permanent = g.obj(spell).moved_to.expect("no permanent");
    let object = g.obj(permanent);
    assert!(g.battlefield.contains(&permanent), "not on battlefield");
    let mut body = json!([]);
    let mut actual_body = json!([]);
    if creature {
        let (p, t) = field("PT:").split_once('/').unwrap();
        body = json!([
            p.parse::<i32>().unwrap() + bonus,
            t.parse::<i32>().unwrap() + bonus,
            tapped
        ]);
        let view = g.card_view(permanent);
        actual_body = json!([view.power, view.toughness, object.tapped]);
    }
    row["stage"] = json!("arena outcome");
    let expected = json!({"cost":cost,"oneShort":true,"remaining":0,"suppressed":suppressed,
        "permanent":[name,0,0],"life":life,"body":body});
    let actual = json!({"cost":price,"oneShort":denied,"remaining":remaining,"suppressed":quiet_entry,
        "permanent":[object.card.name,object.owner.0,object.controller.0],
        "life":g.players.iter().map(|p| p.life).collect::<Vec<_>>(),"body":actual_body});
    (expected, actual)
}
