// The main cost on a split card is the combined cost, while a prepared
// copy uses its own face. Test every allowed colour mix against the face
// the engine actually uses, including short and wrong-colour controls.
// mosaic_split and mosaic_prepare separately cast and resolve both spells.
use super::{land, scenario, PlayerId};
use mtg_engine::CardDb;
use mtgb_sa::Printing;
use serde_json::json;

pub(super) fn check(db: &mut CardDb, p: &Printing) -> bool {
    let split = p.script.contains("\nAlternateMode:Split\n");
    if !split && !p.script.contains("\nAlternateMode:Prepare\n") {
        return false;
    }
    let prices: Vec<_> = p.script.lines().filter_map(|s| s.strip_prefix("ManaCost:")).collect();
    assert_eq!(prices.len(), 2, "{}", p.name);
    let mut checked = false;
    for (index, price) in prices.into_iter().enumerate() {
        let mut fixed = vec![];
        let mut symbols = vec![];
        for unit in price.split_whitespace() {
            if let Ok(n) = unit.parse::<usize>() {
                fixed.extend(vec!["Wastes"; n]);
            } else if unit.len() == 1 && b"WUBRG".contains(&unit.as_bytes()[0]) {
                fixed.push(land(unit.as_bytes()[0]));
            } else if unit.len() == 2 && unit.bytes().all(|c| b"WUBRG".contains(&c)) {
                symbols.push(unit.as_bytes());
            }
        }
        if symbols.is_empty() {
            continue;
        }
        checked = true;
        let pay = |db: &mut CardDb, field: &[&str]| {
            let spec = serde_json::from_value(json!({
                "name": p.name,
                "players":[{"hand":[p.name],"battlefield":field,"library":["Forest"]},
                           {"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let g = scenario::build(db, &spec).unwrap();
            let a = PlayerId(0);
            let card = &g.obj(g.player(a).hand[0]).card;
            let cost = match (split, index) {
                (true, i) => &card.faces[i].mana_cost,
                (false, 0) => &card.mana_cost,
                (false, _) => &card.faces[0].mana_cost,
            };
            assert_eq!(cost.mana_value() as usize, fixed.len() + symbols.len(), "{}", p.name);
            g.plan_payment(a, cost, &[]).is_some()
        };
        for mask in 0..1usize << symbols.len() {
            let mut field = fixed.clone();
            for (i, pair) in symbols.iter().enumerate() {
                field.push(land(pair[(mask >> i) & 1]));
            }
            assert!(pay(db, &field), "{} face {index}: {field:?}", p.name);
            field.pop();
            assert!(!pay(db, &field), "{} face {index}: short", p.name);
            field.push("Wastes");
            assert!(!pay(db, &field), "{} face {index}: colorless", p.name);
        }
    }
    checked
}
