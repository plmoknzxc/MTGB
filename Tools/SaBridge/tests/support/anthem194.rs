use super::*;
use mtg_engine::card::{CounterKind, Keyword::*};
use mtg_engine::mana::Color;
const B: PlayerId = PlayerId(1);

pub(super) fn verify(db: &mut mtg_engine::CardDb, name: &str) {
    let witness = match name {
        "Lord of the Unreal" => "Phantom Warrior",
        "Rising of the Day" => "Isamaru, Hound of Konda",
        _ => "Runeclaw Bear",
    };
    let mut field = vec![
        name, witness, "Island", "Island", "Island", "Island", "Island", "Mountain",
    ];
    if name == "Weapons Trainer" {
        field.push("Bonesplitter")
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[{"hand":["Boomerang","Furor of the Bitten","Divination"],"battlefield":field,"library":["Island","Island","Forest"]},{"battlefield":[witness],"library":["Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let src = g.battlefield[0];
    let c = g.battlefield[1];
    let opp = *g.battlefield.last().unwrap();
    let mut base = (2, 2);
    let mut key = None;
    let mut symmetric = false;
    let plus = match name {
        "Behind the Scenes" => {
            key = Some(Skulk);
            (0, 0)
        }
        "Fyndhorn Pollen" => {
            symmetric = true;
            (-1, 0)
        }
        "Death Pit Offering" => (2, 2),
        "A Tale for the Ages" => {
            check(&g, c, base, (0, 0), name);
            cast(&mut g, "Furor of the Bitten", vec![Target::Object(c)]);
            resolve(&mut g);
            base = (4, 4);
            (2, 2)
        }
        "Earnest Fellowship" => {
            symmetric = true;
            key = Some(Protection(Color::G));
            (0, 0)
        }
        "Glory of Warfare" => (2, 0),
        "Hellraiser Goblin" => {
            key = Some(Haste);
            (0, 0)
        }
        "Juniper Order Advocate" => (1, 1),
        "Knowledge Is Power" => {
            check(&g, c, base, (0, 0), name);
            cast(&mut g, "Divination", vec![]);
            resolve(&mut g);
            (2, 2)
        }
        "Longshot Squad" | "Mer-Ek Nightblade" => {
            key = Some(if name == "Longshot Squad" {
                Reach
            } else {
                Deathtouch
            });
            assert!(!g.card_view(c).keywords.contains(key.as_ref().unwrap()));
            std::sync::Arc::make_mut(&mut g.objects[c.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
            g.refresh();
            base = (3, 3);
            (0, 0)
        }
        "Lord of the Unreal" => {
            key = Some(Hexproof);
            (1, 1)
        }
        "Mightstone" => {
            check(&g, c, base, (0, 0), name);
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
                    attackers: vec![(c, Target::Player(B))],
                },
            )
            .unwrap();
            (1, 0)
        }
        "Rising of the Day" => {
            key = Some(Haste);
            (1, 0)
        }
        "Weapons Trainer" => (1, 0),
        _ => panic!("unverified anthem {name}"),
    };
    for active in [true, false] {
        if !active {
            cast(&mut g, "Boomerang", vec![Target::Object(src)]);
            resolve(&mut g);
            assert!(!g.battlefield.contains(&src), "{name}");
        }
        for (o, initial, hit) in [(c, base, active), (opp, (2, 2), active && symmetric)] {
            check(&g, o, initial, if hit { plus } else { (0, 0) }, name);
            if let Some(k) = &key {
                assert_eq!(
                    g.card_view(o).keywords.contains(k),
                    hit,
                    "{name}: {k:?} {:?}",
                    g.card_view(o).keywords
                );
            }
        }
    }
}
