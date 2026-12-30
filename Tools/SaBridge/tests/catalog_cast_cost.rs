mod support;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}

#[test]
fn select_pay_and_resolve() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script).chain([
        "Name:Test Relic\nManaCost:1\nTypes:Artifact",
        "Name:Test Bird\nManaCost:1 U\nTypes:Creature Bird\nPT:2/2",
    ]));
    let mut checked = 0;
    for p in CARDS.iter().filter(|p| !p.payment.is_empty()) {
        let name = p.name;
        let counter = p.script.contains("A:SP$ Counter ");
        let mut board = vec![
            "Island",
            "Island",
            "Island",
            "Mountain",
            "Mountain",
            "Swamp",
            "Swamp",
            "Test Bird",
            "Runeclaw Bear",
            "Test Relic",
        ];
        if name == "Fireblast" {
            board.extend(vec!["Mountain"; 70]);
        }
        let s=serde_json::from_value(json!({"name":p.zh,"players":[
            {"hand":[name,"Divination","Forest","Plains","Island"],"battlefield":board,"library":vec!["Forest";9]},
            {"hand":["Divination"],"battlefield":["Island","Island","Island","Test Relic","Runeclaw Bear"],"library":vec!["Forest";9]}],
            "start":{"turn":2,"active":u8::from(counter),"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &s).unwrap();
        let src = g.player(A).hand[0];
        if counter {
            g.submit(B, Action::cast(g.player(B).hand[0], vec![]))
                .unwrap();
            if g.pending() == (Decision::Priority { player: B }) {
                pass(&mut g);
            }
        }
        let subject = match name {
            "Abolish" | "Crash" | "Phyrexian Tribute" | "Pulverize" => "Test Relic",
            "Raze" => "Island",
            _ => "Runeclaw Bear",
        };
        let obj = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).owner == B && g.obj(id).def.name == subject)
            .unwrap();
        let target = if counter {
            Some(Target::Object(g.stack[0].source))
        } else if p.script.contains("any target") {
            Some(Target::Player(B))
        } else if p.script.contains("ValidTgts$") {
            Some(Target::Object(obj))
        } else {
            None
        };
        let mut a=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Cast{choices,..}
            if choices.alt.is_some()==p.alternate && choices.targets.iter().flatten().copied().eq(target)))
            .unwrap_or_else(||panic!("no action for {name} {target:?}"));
        let (pool, n) = g
            .cost_pick_pool(A, &a, 0)
            .unwrap_or_else(|| panic!("no cost for {name}"));
        assert!(g.cost_pick_pool(A, &a, 1).is_none());
        assert!(
            !pool.contains(&src) && pool.iter().all(|&id| g.obj(id).owner == A),
            "{name}"
        );
        if name == "Fireblast" {
            assert_eq!(pool.len(), 72);
        }
        if name.starts_with("Force of") {
            assert_eq!(pool, [g.player(A).hand[1]]);
        }
        assert_eq!(
            n,
            match name {
                "Thwart" => 3,
                "Bankrupt in Blood" | "Cathartic Reunion" | "Fireblast" | "Gush"
                | "Phyrexian Tribute" | "Pulverize" => 2,
                _ => 1,
            },
            "{name}"
        );
        let picks = pool.into_iter().rev().take(n).collect::<Vec<_>>();
        let pay = |action: &mut Action, ids: Vec<_>| {
            let Action::Cast { choices, .. } = action else {
                unreachable!()
            };
            choices.sacrifice.clear();
            choices.discard.clear();
            choices.cost_picks = vec![ids];
        };
        pay(&mut a, vec![src; n]);
        assert!(g.check_action(A, &a).is_err(), "{name} paid with itself");
        if n > 1 {
            pay(&mut a, vec![picks[0]; n]);
            assert!(g.check_action(A, &a).is_err(), "{name} repeated payment");
        }
        pay(&mut a, picks.clone());
        g.submit(A, a).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(g.stack.len(), 1 + usize::from(counter));
        let seat = g.player(A);
        let zone = if p.script.contains("ExileFromHand<") {
            &seat.exile
        } else if p.script.contains("Return<") {
            &seat.hand
        } else {
            &seat.graveyard
        };
        for id in picks {
            assert!(
                zone.iter().any(|&z| g.obj(z).moved_from == Some(id)),
                "{name} wrong object"
            );
        }
        assert_eq!(
            seat.life,
            if name == "Force of Will" { 19 } else { 20 },
            "{name}"
        );
        if p.alternate {
            assert!(
                g.battlefield
                    .iter()
                    .all(|&id| g.obj(id).owner != A || !g.obj(id).tapped),
                "{name}"
            );
        } else {
            assert!(
                g.battlefield
                    .iter()
                    .any(|&id| g.obj(id).owner == A && g.obj(id).tapped),
                "{name} missing mana"
            );
        }
        let hand = seat.hand.len();
        pass(&mut g);
        pass(&mut g);
        if name == "Daze" && matches!(g.pending(), Decision::PickOptions { .. }) {
            g.submit(B, Action::PickOptions { picks: vec![1] }).unwrap();
        }
        assert!(g.stack.is_empty(), "{name}");
        if counter {
            let zone = if name == "Force of Negation" {
                &g.player(B).exile
            } else {
                &g.player(B).graveyard
            };
            assert!(
                zone.iter().any(|&id| g.obj(id).def.name == "Divination"),
                "{name}"
            );
        } else if p.script.contains("A:SP$ Draw ") {
            let count = if p.script.contains("Draw three cards.") {
                3
            } else {
                2
            };
            assert_eq!(g.player(A).hand.len(), hand + count, "{name}");
        } else if target == Some(Target::Player(B)) {
            let dmg = p.script.split(" deals ").last().unwrap()[..1]
                .parse::<i32>()
                .unwrap();
            assert_eq!(g.player(B).life, 20 - dmg, "{name}");
        } else {
            let zone = match name {
                "Snapback" => &g.player(B).hand,
                "Final Vengeance" => &g.player(B).exile,
                _ => &g.player(B).graveyard,
            };
            assert!(
                zone.iter().any(|&id| g.obj(id).moved_from == Some(obj)),
                "{name}"
            );
        }
        checked += 1;
        support::record(p.name);
    }
    assert!(checked >= 41);
    println!("{checked} additional and alternate payments");
}
