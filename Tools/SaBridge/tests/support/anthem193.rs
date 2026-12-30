//! Check the affected creatures before and after removing each source.
//! The two players use the same witnesses for controller and subtype filters.
use super::*;
use mtg_engine::card::{CounterKind, Keyword::*};
use std::sync::Arc;
const B: PlayerId = PlayerId(1);
const WOLF: &str = "Test Wolf";
const WEREWOLF: &str = "Test Werewolf";
const SQ: &str = "Test Squirrel";
const SL: &str = "Test Sliver";
const WAR: &str = "Test Warrior";
const BAR: &str = "Test Barbarian";
const BER: &str = "Test Berserker";
const MACHINE: &str = "Test Automaton";
const BELT: &str = "Test Gear";
const WITNESSES: [&str; 9] = [WOLF, WEREWOLF, SQ, SL, WAR, BAR, BER, MACHINE, BELT];

pub(super) fn verify(db: &mut mtg_engine::CardDb, name: &str) {
    if db.script_text(WOLF).is_none() {
        for card in [WOLF, WEREWOLF, SQ, SL, WAR, BAR, BER] {
            let subtype = card.strip_prefix("Test ").unwrap();
            db.add_custom_card(&format!(
                "Name:{card}\nManaCost:W\nTypes:Creature {subtype}\nPT:2/2"
            ));
        }
        db.add_custom_card(
            "Name:Test Automaton\nManaCost:2\nTypes:Artifact Creature Construct\nPT:2/2",
        );
        db.add_custom_card("Name:Test Gear\nManaCost:1\nTypes:Artifact Equipment");
    }
    let keys = match name {
        "Asceticism" => vec![Hexproof],
        "Dalakos, Crafter of Wonders" => vec![Flying, Haste],
        "Garna, the Bloodflame" | "Lovisa Coldeyes" => vec![Haste],
        "Abzan Battle Priest" => vec![Lifelink],
        "Adriana, Captain of the Guard" => vec![Melee],
        "Always Watching" => vec![Vigilance],
        "Avatar of Slaughter" | "Blade Historian" | "Raphael, the Nightwatcher" => {
            vec![DoubleStrike]
        }
        "Howlpack Resurgence" | "Tuskguard Captain" => vec![Trample],
        "Pontiff of Blight" => vec![Extort],
        "Sliver Legion"
        | "Salvation Engine"
        | "Commander's Insignia"
        | "Kinbinding"
        | "Nut Collector"
        | "Angelic Voices" => vec![],
        _ => panic!("missing continuous scope for {name}"),
    };
    let combat = matches!(name, "Blade Historian" | "Raphael, the Nightwatcher");
    let counter = matches!(name, "Abzan Battle Priest" | "Tuskguard Captain");
    let threshold = name == "Nut Collector";
    let commander = name == "Commander's Insignia";
    let voices = name == "Angelic Voices";
    for &enabled in if threshold || commander || voices {
        &[false, true][..]
    } else {
        &[true][..]
    } {
        let mut mine = WITNESSES.to_vec();
        mine.extend([name, "Island", "Island"]);
        if voices && !enabled {
            mine.push("Runeclaw Bear")
        }
        let mut g = scenario::build(
            db,
            &serde_json::from_value(json!({
              "name":name,
              "players":[{"hand":["Island","Boomerang","Memnite","Memnite"],"battlefield":mine,
               "graveyard":vec!["Island";if threshold{if enabled{7}else{6}}else{0}],
               "library":["Plains","Plains"]},
               {"battlefield":WITNESSES,"library":["Forest","Forest"]}],
               "start":{"turn":4,"active":0,"phase":"main1"}
            }))
            .unwrap(),
        )
        .unwrap();
        let lookup = |p, card: &str| {
            *g.battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == card)
                .unwrap()
        };
        let source = lookup(A, name);
        let witnesses = [A, B].map(|side| WITNESSES.map(|card| lookup(side, card)));
        let attacker = witnesses[0][0];
        for (side, ids) in [A, B].into_iter().zip(witnesses) {
            let [first, second, _, _, _, _, _, _, gear] = ids;
            if commander {
                // Only the owner's command-zone cast count contributes. The opponent
                // retains a nonzero count even on the zero-cast control.
                g.seat.commanders.push((side, first));
                g.seat.tax.insert(
                    first,
                    if side == B {
                        3
                    } else if enabled {
                        2
                    } else {
                        0
                    },
                );
            }
            if name == "Dalakos, Crafter of Wonders" {
                Arc::make_mut(&mut g.objects[gear.0 as usize]).attached_to = Some(first)
            }
            if counter {
                Arc::make_mut(&mut g.objects[first.0 as usize])
                    .counters
                    .insert(CounterKind::P1P1, 1);
            }
            if name == "Always Watching" {
                Arc::make_mut(&mut g.objects[second.0 as usize]).token = true
            }
        }
        // Submit a legal action to refresh the game layers after fixture setup.
        g.submit(
            A,
            Action::PlayLand {
                card: g.player(A).hand[0],
                back: false,
            },
        )
        .unwrap();
        let check_scope = |g: &Game, live: bool, attacking: bool, entered: i32| {
            for (own, ids) in [true, false].into_iter().zip(witnesses) {
                for (tag, id) in WITNESSES.into_iter().zip(ids) {
                    if tag == BELT {
                        continue;
                    }
                    let base = if counter && tag == WOLF { 3 } else { 2 };
                    let hit = live
                        && enabled
                        && match name {
                            "Avatar of Slaughter" => true,
                            "Lovisa Coldeyes" => matches!(tag, WAR | BAR | BER),
                            "Sliver Legion" => tag == SL,
                            "Nut Collector" => tag == SQ,
                            "Howlpack Resurgence" => own && matches!(tag, WOLF | WEREWOLF),
                            "Always Watching" => own && tag != WEREWOLF,
                            "Salvation Engine" => own && tag == MACHINE,
                            "Dalakos, Crafter of Wonders"
                            | "Abzan Battle Priest"
                            | "Tuskguard Captain" => own && tag == WOLF,
                            _ if combat => own && attacking && id == attacker,
                            _ => own,
                        };
                    let bonus = if hit {
                        match name {
                            "Lovisa Coldeyes"
                            | "Sliver Legion"
                            | "Salvation Engine"
                            | "Nut Collector"
                            | "Commander's Insignia" => 2,
                            "Howlpack Resurgence" | "Angelic Voices" | "Always Watching" => 1,
                            "Kinbinding" => entered,
                            _ => 0,
                        }
                    } else {
                        0
                    };
                    check(g, id, (base, base), (bonus, bonus), name);
                    for kw in &keys {
                        assert_eq!(
                            g.card_view(id).keywords.contains(kw),
                            hit,
                            "{name} {tag} {own} {kw:?}"
                        );
                    }
                }
            }
        };
        check_scope(&g, true, false, 0);
        if name == "Sliver Legion" {
            check(&g, source, (7, 7), (2, 2), name)
        }
        if name == "Kinbinding" {
            for count in 1..=2 {
                cast(&mut g, "Memnite", vec![]);
                resolve(&mut g);
                check_scope(&g, true, false, count)
            }
        }
        if combat {
            for _ in 0..24 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                let (p, a) = scenario::default_answer(&g).unwrap();
                g.submit(p, a).unwrap();
            }
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(B))],
                },
            )
            .unwrap();
            check_scope(&g, true, true, 0);
        }
        cast(&mut g, "Boomerang", vec![Target::Object(source)]);
        for _ in 0..40 {
            if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            let (player, a) = scenario::default_answer(&g).unwrap();
            g.submit(player, a).unwrap();
        }
        assert!(!g.battlefield.contains(&source), "{name}");
        assert!(g
            .player(A)
            .hand
            .iter()
            .any(|&id| g.obj(id).card.name == name));
        check_scope(&g, false, combat, 2);
    }
}
