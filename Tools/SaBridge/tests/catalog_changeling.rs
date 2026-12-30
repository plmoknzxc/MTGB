mod support;

use mtg_engine::{card::ValidExpr, scenario, Action, PlayerId};
use mtgb_sa::*;
use serde_json::json;

#[test]
fn creature_types_across_zones_and_controllers() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    let mut tested = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.script.contains("\nK:Changeling\n"))
    {
        // Kindred instants have all creature types too, but cannot exist as
        // permanents on a battlefield and have no power for the Elf boost.
        let creature = p
            .script
            .lines()
            .find_map(|s| s.strip_prefix("Types:"))
            .expect(p.name)
            .split_whitespace()
            .any(|w| w == "Creature");
        let mut field = vec!["Pride of the Perfect", "Mountain", "Mountain", "Mountain"];
        // A printed 0/0 starts on the battlefield without its copy replacement.
        let needs_anthem = p.script.lines().any(|s| s == "PT:0/0");
        let control=if needs_anthem {"Memnite"} else {"Runeclaw Bear"};
        let mut enemy = vec![control];
        if needs_anthem {
            field.push("Glorious Anthem");
            enemy.push("Glorious Anthem");
        }
        if creature {
            field.push(p.name);
            enemy.push(p.name);
        }
        let spec = serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":[p.name,"Fiery Cannonade"],"library":[p.name],"graveyard":[p.name],
             "battlefield":field},
            {"hand":[p.name],"battlefield":enemy,"library":["Island"]}],
             "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(&mut db, &spec).unwrap();
        let own = g.player(a);
        let source = own.hand[1];
        let in_play: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| g.obj(id).def.name == p.name)
            .collect();
        assert_eq!(in_play.len(), if creature { 2 } else { 0 },"{}",p.name);
        for id in [
            own.hand[0],
            own.library[0],
            own.graveyard[0],
            g.player(PlayerId(1)).hand[0],
        ]
        .into_iter()
        .chain(in_play.iter().copied())
        {
            for kind in ["Elf", "Pirate", "Dragon", "Citizen", "Equipment", "Swamp"] {
                let filter = ValidExpr::parse(kind).unwrap();
                assert_eq!(
                    g.card_matches(&filter, id, source, a),
                    !matches!(kind, "Equipment" | "Swamp"),
                    "{} {kind} {:?}",
                    p.name,
                    g.obj(id).zone
                );
            }
        }
        if creature {
            let pt = p
                .script
                .lines()
                .find_map(|s| s.strip_prefix("PT:"))
                .unwrap();
            let power = pt.split_once('/').unwrap().0.parse::<i32>().unwrap();
            for &id in &in_play {
                assert_eq!(
                    g.card_view(id).power,
                    Some(power + i32::from(needs_anthem) + if g.obj(id).owner == a { 2 } else { 0 }),
                    "{}",
                    p.name
                );
            }
        }
        g.submit(a, Action::cast(source, vec![])).unwrap();
        while !g.stack.is_empty() {
            let (player, action) = scenario::default_answer(&g).expect(p.name);
            g.submit(player, action).unwrap();
        }
        assert!(g
            .player(PlayerId(1))
            .graveyard
            .iter()
            .any(|&id| g.obj(id).def.name == control));
        for id in in_play {
            assert!(g.battlefield.contains(&id), "{}", p.name);
            assert_eq!(g.card_view(id).damage, 0);
        }
        support::record(p.name);
        tested += 1;
    }
    assert!(tested > 0);
    println!("Checked {tested} changelings");
}
