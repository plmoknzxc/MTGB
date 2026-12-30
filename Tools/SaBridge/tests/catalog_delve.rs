mod support;
#[path = "support/peak215_spell.rs"]
mod peak215_spell;

use mtg_engine::decision::Purpose;
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Zone};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const DRAGON: &str = "Murktide Regent";

fn game(field: &[&str], name: &str, grave: &[&str]) -> Game {
    let mut db = catalog_db(&[]);
    if name=="Logic Knot" {
        let setup=serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name],"graveyard":grave,"library":["Forest"],"battlefield":field},
            {"hand":["Memnite"],"library":["Island"]}],
            "start":{"turn":2,"active":1,"phase":"main1"}})).unwrap();
        let mut g=scenario::build(&mut db,&setup).unwrap();
        g.submit(B,Action::cast(g.player(B).hand[0],vec![])).unwrap();
        g.submit(B,Action::Pass).unwrap();
        return g;
    }
    let other = if name=="Rite of Undoing"{vec!["Memnite"]}else{vec![]};
    let setup=serde_json::from_value(json!({"name":name,"players":[{"hand":[name],"graveyard":grave,"library":["Forest","Island","Mountain"],"battlefield":field},{"library":["Island"],"graveyard":["Lightning Bolt"],"battlefield":other}],
 "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
    scenario::build(&mut db, &setup).unwrap()
}
fn pass(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}
#[test]
fn exact_payment_and_counters() {
    for n in [2, 3, 4, 5] {
        let mut g = game(
            &["Island", "Island", "Island", "Island", "Island"],
            DRAGON,
            &[
                "Lightning Bolt",
                "Forest",
                "Stock Up",
                "Plains",
                "Grizzly Bears",
                "Island",
            ],
        );
        let id = g.player(A).hand[0];
        let act = g.legal_actions_of_card(A, id).remove(0);
        let cards = g.player(A).graveyard.clone();
        let declare = |ids| {
            let mut a = act.clone();
            if let Action::Cast { choices, .. } = &mut a {
                choices.delve = Some(ids);
            }
            a
        };
        let invalid = vec![
            cards[..1].to_vec(),
            vec![cards[0]; 2],
            cards.clone(),
            vec![cards[0], g.player(B).graveyard[0]],
        ];
        for ids in invalid {
            assert!(g.check_action(A, &declare(ids)).is_err());
        }
        let selected = cards[..n].to_vec();
        let spells = selected
            .iter()
            .filter(|id| {
                matches!(
                    g.obj(**id).card.name.as_str(),
                    "Stock Up" | "Lightning Bolt"
                )
            })
            .count() as i32;
        g.submit(A, declare(selected.clone())).unwrap();
        assert_eq!(g.player(A).exile.len(), n);
        assert_eq!(
            g.battlefield.iter().filter(|id| g.obj(**id).tapped).count(),
            7 - n
        );
        for &old in &selected {
            assert_eq!(g.obj(g.obj(old).moved_to.unwrap()).zone, Zone::Exile);
        }
        pass(&mut g);
        let dragon = *g.battlefield.last().unwrap();
        assert_eq!(g.obj(dragon).card.name, DRAGON);
        let c = g.card_view(dragon);
        assert_eq!((c.power, c.toughness), (Some(3 + spells), Some(3 + spells)));
        assert!(g.stack.is_empty());
    }
}
#[test]
fn trigger_for_each_spell_and_each_regent() {
    for count in [1, 2] {
        let mut field = vec!["Island"];
        field.extend(vec![DRAGON; count]);
        let mut g = game(
            &field,
            "Treasure Cruise",
            &[
                "Stock Up",
                "Lightning Bolt",
                "Island",
                "Forest",
                "Plains",
                "Mountain",
                "Grizzly Bears",
            ],
        );
        let dragons = g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| g.obj(id).card.name == DRAGON)
            .collect::<Vec<_>>();
        let act = g.legal_actions_of_card(A, g.player(A).hand[0]).remove(0);
        g.submit(A, act).unwrap();
        {
            let Decision::PickOptions {
                purpose: Purpose::TriggerOrder,
                options,
                ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert_eq!(options.len(), 2 * count);
            g.submit(
                A,
                Action::PickOptions {
                    picks: (0..2 * count).collect(),
                },
            )
            .unwrap();
        }
        assert_eq!(g.stack.len(), 2 * count + 1);
        for _ in 0..2 * count {
            pass(&mut g);
        }
        for id in dragons {
            assert_eq!(g.card_view(id).power, Some(5));
        }
        assert_eq!(g.stack.len(), 1);
        pass(&mut g);
        assert_eq!(g.player(A).hand.len(), 3);
    }
}

#[test]
fn every_delve_cost_rejects_short_or_wrong_color_payment() {
    let mut covered = 0;
    for p in CARDS.iter().filter(|p| p.script.contains("\nK:Delve\n")) {
        covered += 1;
        if p.name == "Hogaak, Arisen Necropolis" {
            peak215_spell::hogaak(&mut catalog_db(&[]), p.name);
            support::record(p.name);
            continue;
        }
        let mut mana = p
            .script
            .lines()
            .nth(1)
            .unwrap()
            .strip_prefix("ManaCost:")
            .unwrap()
            .split_whitespace();
        let generic = if p.name=="Empty the Pits" {
            assert_eq!((mana.next(),mana.next()),(Some("X"),Some("X")));
            4
        } else if matches!(p.name,"Logic Knot"|"Delve too Deep") {
            assert_eq!(mana.next(),Some("X"));
            2
        } else { mana.next().unwrap().parse::<usize>().unwrap() };
        let mut lands = mana
            .map(|c| match c {
                "B" => "Swamp",
                "U" => "Island",
                "G" => "Forest",
                "R" => "Mountain",
                _ => panic!("{c}"),
            })
            .collect::<Vec<_>>();
        let mut yard = vec!["Plains"; generic];
        if p.name == "Soulflayer" {
            yard[0] = "Wind Drake";
        }
        if p.script.contains("ValidTgts$ Creature") || p.script.contains("ValidTgts$ Permanent.nonLand") {
            lands.push(if p.name=="Death Rattle" {"Walking Corpse"} else {"Grizzly Bears"});
        }
        let mut g = game(&lands, p.name, &yard);
        let id = g.player(A).hand[0];
        let act = g.legal_actions_of_card(A, id).remove(0);
        let Action::Cast { card, mut choices } = act else {
            panic!()
        };
        if matches!(p.name,"Empty the Pits"|"Logic Knot"|"Delve too Deep") { choices.x=2; }
        assert_eq!(g.cast_delve_room(A, card, &choices), Some(generic as u32));
        choices.delve = Some(g.player(A).graveyard[1..].to_vec());
        assert!(g
            .check_action(
                A,
                &Action::Cast {
                    card,
                    choices: choices.clone()
                }
            )
            .is_err());
        choices.delve = Some(g.player(A).graveyard.clone());
        g.submit(A, Action::Cast { card, choices }).unwrap();
        assert_eq!(g.player(A).exile.len(), generic);
        pass(&mut g);
        if p.name == "Soulflayer" {
            let id = *g.battlefield.iter().find(|&&id| g.obj(id).card.name == p.name).unwrap();
            let keywords = g.card_view(id).keywords;
            assert!(keywords.contains(&mtg_engine::card::Keyword::Flying));
            assert!(!keywords.contains(&mtg_engine::card::Keyword::Haste));
        }
        if p.name=="Rite of Undoing" {
            for (seat,creature) in [(A,"Grizzly Bears"),(B,"Memnite")] {
                assert_eq!(g.player(seat).hand.len(),1);
                assert_eq!(g.obj(g.player(seat).hand[0]).card.name,creature);
            }
        }
        if p.name=="Empty the Pits" {
            assert_eq!(g.battlefield.iter().filter(|&&x|g.obj(x).token&&g.obj(x).tapped&&g.characteristics(x).types.has_subtype("Zombie")).count(),2);
        }
        if p.script.contains("Types:Creature") {
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).card.name == p.name));
        }
        lands[0] = "Wastes";
        yard.push("Plains");
        let no_color = game(&lands, p.name, &yard);
        assert!(
            no_color
                .legal_actions_of_card(A, no_color.player(A).hand[0])
                .is_empty(),
            "{}",
            p.name
        );
        support::record(p.name);
    }
    assert_eq!(covered, 29);
}
#[test]
fn delve_can_be_declined_when_mana_is_available() {
    let mut g = game(&["Island"; 7], DRAGON, &["Lightning Bolt"]);
    let mut cast = g.legal_actions_of_card(A, g.player(A).hand[0]).remove(0);
    if let Action::Cast { choices, .. } = &mut cast {
        choices.delve = Some(vec![]);
    }
    g.submit(A, cast).unwrap();
    pass(&mut g);
    assert_eq!(g.player(A).graveyard.len(), 1);
    assert!(g.player(A).exile.is_empty());
    assert_eq!(g.card_view(*g.battlefield.last().unwrap()).power, Some(3));
}
