use super::*;
use mtg_engine::card::Keyword::*;
const B: PlayerId = PlayerId(1);
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..32 {
        if done(g) {
            return;
        }
        let (p, x) = scenario::default_answer(g).unwrap();
        g.submit(p, x).unwrap();
    }
    panic!("unresolved {:?}", g.pending())
}
pub(super) fn verify(db: &mut mtg_engine::CardDb, name: &str) {
    // A single witness matches both tribal effects and already has flanking.
    if db.script_text("Trial Revenant").is_none() {
        db.add_custom_card(
            "Name:Trial Revenant\nManaCost:G\nTypes:Creature Mutant Zombie\nPT:5/5\nK:Flanking",
        );
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,"players":[
 {"battlefield":[name,"Trial Revenant","Island","Island"],"hand":["Boomerang"],"library":["Forest","Island"]},
 {"battlefield":["Trial Revenant"],"library":["Island"]}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let source = g.battlefield[0];
    let friendly = g.battlefield[1];
    let enemy = g.battlefield[4];
    let combat = matches!(name, "Alms Beast" | "Weakstone");
    if combat {
        let attacker = if name == "Alms Beast" {
            source
        } else {
            friendly
        };
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(attacker, Target::Player(B))],
            },
        )
        .unwrap();
        if attacker == source {
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(enemy, source)],
                },
            )
            .unwrap();
        }
    }
    for active in [true, false] {
        if !active {
            advance(&mut g, |s| {
                s.stack.is_empty() && matches!(s.pending(), Decision::Priority { player: A })
            });
            cast(&mut g, "Boomerang", vec![Target::Object(source)]);
            resolve(&mut g);
            assert!(!g.battlefield.contains(&source), "{name}");
        }
        for (o, own) in [(friendly, true), (enemy, false)] {
            let v = g.card_view(o);
            let hit = own && active;
            let bonus = match name {
                "Alms Beast" => {
                    assert_eq!(v.keywords.contains(&Lifelink), !own && active);
                    (0, 0)
                }
                "Breath of Dreams" => {
                    assert_eq!(
                        v.keywords.iter().any(|k| matches!(k, CumulativeUpkeep(_))),
                        active
                    );
                    (0, 0)
                }
                "Cavalry Master" => {
                    assert_eq!(
                        v.keywords.iter().filter(|k| matches!(k, Flanking)).count(),
                        1 + usize::from(hit)
                    );
                    (0, 0)
                }
                "Titania, Proud Pummeler" => {
                    assert_eq!(v.keywords.contains(&Melee), hit);
                    (0, 0)
                }
                "Colossus, Steel Stalwart" => (1, 1),
                "On Wings of Gold" => {
                    assert_eq!(v.keywords.contains(&Flying), hit);
                    (1, 1)
                }
                "Vibrating Sphere" => (2, 0),
                "Weakstone" => (-1, 0),
                "Suki, Courageous Rescuer" => (1, 0),
                _ => panic!("check {name}"),
            };
            check(&g, o, (5, 5), if hit { bonus } else { (0, 0) }, name)
        }
    }
}
