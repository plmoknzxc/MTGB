//! Probe only. A face change is not evidence for that face's triggered abilities.
use mtg_engine::{scenario, CardDb, Decision, PlayerId};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Sample {
    name: String,
    faces: [String; 5],
    script: String,
}
#[derive(Deserialize)]
struct Inputs {
    engine: String,
    cards: [Sample; 3],
    knight: String,
}

fn main() {
    let input: Inputs = serde_json::from_slice(
        &std::fs::read(std::env::args().nth(1).expect("provide prepared JSON")).unwrap(),
    )
    .unwrap();
    assert!(
        include_str!("../Cargo.lock").contains(&format!("rev={}#{}", input.engine, input.engine))
    );
    let mut count = 0;
    for sample in input.cards {
        for (i, land) in ["Plains", "Island", "Swamp", "Mountain", "Forest"]
            .iter()
            .enumerate()
        {
            let basic = format!("Name:{land}\nTypes:Basic Land {land}");
            let mut db = CardDb::from_texts([
                sample.script.as_str(),
                basic.as_str(),
                "Name:Fuel\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ Any",
            ]);
            db.add_token_script("w_2_2_knight", &input.knight);
            let mut field = vec![sample.name.as_str()];
            field.extend(["Fuel"; 7]);
            let mut g = scenario::build(
                &mut db,
                &serde_json::from_value(json!({"name":sample.name,"players":[
       {"battlefield":field,"hand":[land],"library":["Fuel"]},{"library":["Fuel"]}],
       "start":{"turn":4,"active":0,"phase":"main1"}}))
                .unwrap(),
            )
            .unwrap();
            let id = g.battlefield[0];
            let a = PlayerId(0);
            let action = g.legal_actions_of_card(a, id).remove(0);
            g.submit(a, action).unwrap();
            assert_eq!(g.obj(id).card.name, sample.name);
            assert_eq!(g.stack.len(), 1);
            for _ in 0..10 {
                if g.obj(id).card.name != sample.name {
                    break;
                }
                if matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() {
                    break;
                }
                let (p, q) = scenario::default_answer(&g).unwrap();
                g.submit(p, q).unwrap();
            }
            assert_eq!(g.obj(id).card.name, sample.faces[i]);
            assert_eq!(g.player(a).graveyard.len(), 1);
            assert_eq!(g.obj(g.player(a).graveyard[0]).card.name, *land);
            println!("{}\t{land}\t{}", sample.name, sample.faces[i]);
            count += 1;
        }
    }
    assert_eq!(count, 15);
}
