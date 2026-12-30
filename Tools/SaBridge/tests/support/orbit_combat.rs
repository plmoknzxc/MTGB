use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn advance(g: &mut Game, stop: impl Fn(&Game) -> bool) {
    for _ in 0..125 {
        if stop(g) {
            return;
        }
        let (who, mut a) = scenario::default_answer(g).unwrap();
        if matches!(
            g.pending(),
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            }
        ) {
            a = Action::yes(false);
        }
        g.submit(who, a).unwrap();
    }
    panic!("stalled {:?} {:?}", g.pending(), g.step);
}
pub fn check(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Abu Ja'far"
            | "Angelic Field Marshal"
            | "Angry Mob"
            | "Archon of Cruelty"
            | "Auspicious Ancestor"
            | "Avalanche Tusker"
            | "Azula, On the Hunt"
            | "Blazing Archon"
            | "Blighted Blackthorn"
            | "Brood of Cockroaches"
            | "Ceremonial Guard"
            | "Charging Hooligan"
            | "Child of Alara"
            | "Circle of the Moon Druid"
            | "Crimson Honor Guard"
            | "Cybermat"
            | "Dauthi Mindripper"
            | "Dreamwinder"
            | "Evil Eye of Urborg"
            | "Exalted Dragon"
            | "Ghave, Guru of Spores"
            | "Giggling Skitterspike"
            | "Gimbal, Gremlin Prodigy"
            | "Goblin Cadets"
            | "Goblin Pyromancer"
            | "Gustcloak Cavalier"
            | "Gustcloak Harrier"
            | "Gustcloak Savior"
            | "Gustcloak Skirmisher"
            | "Honeymoon Hearse"
            | "Infested Roothold"
            | "Jace's Sentinel"
            | "Jagged-Scar Archers"
            | "Keldon Strike Team"
            | "Kogla, the Titan Ape"
            | "Lumra, Bellow of the Woods"
            | "Melek, Reforged Researcher"
            | "Midnight Pathlighter"
            | "Mijae Djinn"
            | "Omnath, Locus of Rage"
            | "Pygmy Troll"
            | "Raving Oni-Slave"
            | "River Serpent"
            | "Shakedown Heavy"
            | "Sightless Brawler"
            | "Skizzik"
            | "Spike Tiller"
            | "Spike Weaver"
            | "Stinkweed Imp"
            | "Swampbenders"
            | "Syr Elenora, the Discerning"
            | "Takenuma Bleeder"
            | "Tangle Tumbler"
            | "Thraximundar"
            | "Tiger-Dillo"
            | "Underworld Cerberus"
            | "Vicious Battlerager"
    ) {
        return false;
    }
    let vehicle = matches!(n, "Honeymoon Hearse" | "Tangle Tumbler");
    let field = vec![
        n,
        "Test Pilot",
        "Test Shelter",
        "Swamp",
        "Island",
        "Plains",
        "Mountain",
        "Forest",
        "Swamp",
    ];
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
 {"life":40,"battlefield":field,"hand":["Raise the Alarm","Island"],"library":vec!["Island";20],"graveyard":["Giant Growth","Forest","Island","Island","Island"]},
 {"life":40,"battlefield":["Test Ground","Test Rider","Test Ground","Test Ground","Test Ground","Test Shadow","Island","Swamp"],"hand":["Island","Forest"],"library":vec!["Island";20]}],"start":{"turn":5,"phase":"main1","active":0}})).unwrap()).unwrap();
    let id = g.battlefield[0];
    let ally = g.battlefield[1];
    assert_eq!(g.obj(id).card.name, n);
    if vehicle {
        assert!(!g.is_creature(id));
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        advance(&mut g, |s| {
            s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
        });
        let act = g
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| {
                matches!(a, Action::Activate { .. }) && {
                    let mut t = g.clone();
                    t.submit(A, a.clone()).unwrap();
                    advance(&mut t, |s| {
                        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
                    });
                    t.is_creature(id)
                }
            })
            .unwrap();
        g.submit(A, act).unwrap();
        advance(&mut g, |s| {
            s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
        });
    }
    if matches!(n, "Spike Tiller" | "Spike Weaver" | "Ghave, Guru of Spores") {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(
                mtg_engine::card::CounterKind::P1P1,
                if n.starts_with("Ghave") { 5 } else { 3 },
            );
        g.refresh();
    }
    assert!(g.is_creature(id));
    let ground = g.battlefield[field.len()];
    let bird = g.battlefield[field.len() + 1];
    let shade = g.battlefield[field.len() + 5];
    let flying = matches!(
        n,
        "Angelic Field Marshal"
            | "Archon of Cruelty"
            | "Blazing Archon"
            | "Exalted Dragon"
            | "Gustcloak Harrier"
            | "Gustcloak Savior"
            | "Gustcloak Skirmisher"
            | "Stinkweed Imp"
    );
    assert_eq!(
        g.can_block(ground, id),
        !flying && !matches!(n, "Dauthi Mindripper" | "Midnight Pathlighter"),
        "{n} ground"
    );
    assert_eq!(
        g.can_block(bird, id),
        !matches!(
            n,
            "Dauthi Mindripper" | "Midnight Pathlighter" | "Cybermat" | "Infested Roothold"
        ),
        "{n} air"
    );
    assert_eq!(
        g.can_block(shade, id),
        n == "Dauthi Mindripper",
        "{n} shadow"
    );
    let declare = |ids: &[_]| Action::DeclareAttackers {
        attackers: ids.iter().map(|&x| (x, Target::Player(B))).collect(),
    };
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    if matches!(n, "Infested Roothold" | "Sightless Brawler") {
        assert!(g.clone().submit(A, declare(&[id])).is_err());
        if n == "Infested Roothold" {
            return true;
        }
    }
    let mut list = vec![id];
    if n == "Sightless Brawler" {
        list.push(ally);
    }
    g.submit(A, declare(&list)).unwrap();
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == Step::Main2
    });
    let life = g.player(B).life;
    if g.step == Step::Main2 {
        assert!(
            matches!(
                n,
                "Midnight Pathlighter" | "Mijae Djinn" | "Dauthi Mindripper" | "Evil Eye of Urborg"
            ),
            "{n}"
        );
        assert!(n == "Mijae Djinn" || life < 40);
        return true;
    }
    let block = |ids: &[_]| Action::DeclareBlockers {
        blocks: ids.iter().map(|&x| (x, id)).collect(),
    };
    if n == "Avalanche Tusker" {
        assert!(g.clone().submit(B, block(&[])).is_err());
    } else {
        let mut open = g.clone();
        open.submit(B, block(&[])).unwrap();
        advance(&mut open, |s| s.step == Step::Main2);
        let after = open.player(B).life;
        if n == "Mijae Djinn" {
            assert!(after == life || after == life - 6);
        } else if n == "Abu Ja'far" {
            assert_eq!(life, after)
        } else {
            assert!(after < life, "{n} {life} {after}");
        }
    }
    if n == "Midnight Pathlighter" {
        return true;
    }
    let count = match n {
        "Underworld Cerberus" => 3,
        "Shakedown Heavy" => 2,
        _ => 1,
    };
    let candidates: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&k| {
            g.obj(k).controller == B && g.is_creature(k) && g.can_block(k, id) && !g.obj(k).tapped
        })
        .collect();
    assert!(candidates.len() >= count, "{n} {candidates:?}");
    if count > 1 {
        assert!(g
            .clone()
            .submit(B, block(&candidates[..count - 1]))
            .is_err());
    }
    if n == "Avalanche Tusker" {
        let a = candidates
            .iter()
            .map(|&k| block(&[k]))
            .find(|a| g.clone().submit(B, a.clone()).is_ok())
            .unwrap();
        g.submit(B, a).unwrap();
    } else {
        g.submit(B, block(&candidates[..count])).unwrap();
    }
    advance(&mut g, |s| s.step == Step::Main2);
    if n == "Vicious Battlerager" {
        assert_eq!(g.player(B).life, life - 5);
    }
    if n == "Goblin Cadets" {
        assert_eq!(g.obj(id).controller, B);
    }
    if n == "Ceremonial Guard" {
        assert!(!g.battlefield.contains(&id));
    }
    true
}
