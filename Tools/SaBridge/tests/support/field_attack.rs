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
        if matches!(g.pending(), Decision::PickCards { min: 0, .. }) {
            a = Action::PickCards { cards: vec![] };
        }
        if matches!(
            g.pending(),
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional
                    | mtg_engine::decision::Purpose::PayCost,
                ..
            }
        ) {
            a = Action::yes(
                g.battlefield
                    .iter()
                    .any(|&i| g.obj(i).card.name == "Treacherous Vampire"),
            );
        }
        g.submit(who, a).unwrap();
    }
    panic!("stalled {:?} {:?}", g.pending(), g.step);
}

pub fn check(db: &mut CardDb, p: &mtgb_sa::Printing) -> bool {
    let n = p.name;
    if !matches!(
        n,
        "Agent Frank Horrigan"
            | "Allosaurus Rider"
            | "Anax, Hardened in the Forge"
            | "Bifur, Melodic Rider"
            | "Captain Pike, Fullness of Time"
            | "Charging Tuskodon"
            | "Cinnamon, Seasoned Steed"
            | "Deathcoil Wurm"
            | "Eidolon of Countless Battles"
            | "Evolved Spinoderm"
            | "Fiendish Duo"
            | "Flameskull"
            | "Fruitcake Elemental"
            | "Ghalta the Immovable"
            | "Gix, Yawgmoth Praetor"
            | "Greatbow Doyen"
            | "Grim Javelineer"
            | "Haunted Cadaver"
            | "Hired Claw"
            | "Hive Mind Coprocessor"
            | "Iroh, Tea Master"
            | "Jodah, the Unifier"
            | "Life of the Party"
            | "Lone Wolf"
            | "Lupine Prototype"
            | "Magus Lucea Kane"
            | "Mindstab Thrull"
            | "Nelly Borca, Impulsive Accuser"
            | "Ogre-Head Helm"
            | "Pride of Lions"
            | "Razorfield Ripper"
            | "Rhox"
            | "Ria Ivor, Bane of Bladehold"
            | "Scourge of the Throne"
            | "Sealock Monster"
            | "Shang-Chi, Master of Kung Fu"
            | "Shanna, Sisay's Legacy"
            | "Silumgar Assassin"
            | "Slimy Piper"
            | "Spinebiter"
            | "Squee, Dubious Monarch"
            | "Storm, Windrider"
            | "Swans of Bryn Argoll"
            | "Thorn Elemental"
            | "Thrakkus the Butcher"
            | "Tornado Elemental"
            | "Treacherous Vampire"
            | "Trygon Prime"
            | "Undead Alchemist"
            | "Undercover Butler"
            | "Valiant Emberkin"
            | "Wolf Pack"
            | "Wrathful Raptors"
            | "Wrathful Red Dragon"
            | "Yuan Shao's Infantry"
            | "Zopandrel, Hunger Dominus"
    ) {
        return false;
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
 {"life":40,"battlefield":[n,"Forest","Island"],"graveyard":["Forest"],"library":vec!["Island";20]},
 {"life":40,"battlefield":["Island","Field Guard","Field Guard","Field Guard","Test Ground"],"library":vec!["Island";20]}],"start":{"turn":5,"phase":"main1","active":0}})).unwrap()).unwrap();
    let find = |s: &Game, t: &str| {
        *s.battlefield
            .iter()
            .find(|&&x| s.obj(x).card.name == t)
            .expect(n)
    };
    let id = find(&g, n);
    let ground = find(&g, "Test Ground");
    let bypass = matches!(n, "Undercover Butler" | "Yuan Shao's Infantry");
    assert!(g.attack_candidates().contains(&id), "{n}");
    if n == "Flameskull" {
        assert!(!g.can_block(id, ground) || g.cant_block(id));
    }
    if n == "Shang-Chi, Master of Kung Fu" {
        let mut fresh = g.clone();
        std::sync::Arc::make_mut(&mut fresh.objects[id.0 as usize]).controlled_since = 5;
        assert!(
            !fresh.summoning_sick_for_abilities(id) && !fresh.attack_candidates().contains(&id)
        );
    }
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    )
    .expect(n);
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == Step::Main2
    });
    assert!(g.battlefield.contains(&id), "{n}");
    let power = match n {
        "Zopandrel, Hunger Dominus" => 8,
        "Anax, Hardened in the Forge" | "Captain Pike, Fullness of Time" => 2,
        "Allosaurus Rider" => 3,
        "Shanna, Sisay's Legacy" | "Eidolon of Countless Battles" | "Life of the Party" => 1,
        "Thrakkus the Butcher" | "Jodah, the Unifier" | "Scourge of the Throne" => 6,
        "Valiant Emberkin" | "Magus Lucea Kane" => 2,
        "Bifur, Melodic Rider" | "Trygon Prime" => 5,
        "Grim Javelineer" | "Razorfield Ripper" => 4,
        "Slimy Piper" => 3,
        _ => p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("PT:"))
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .parse::<i32>()
            .unwrap(),
    };
    assert_eq!(g.card_view(id).power, Some(power), "{n}");
    let after = |s: &Game| {
        s.step == Step::Main2 || matches!(s.pending(), Decision::DeclareAttackers { .. })
    };
    if bypass {
        assert_eq!(g.step, Step::Main2, "{n}");
        assert_eq!(g.player(B).life, 40 - power, "{n}");
        return true;
    }
    let mut open = g.clone();
    open.submit(B, Action::DeclareBlockers { blocks: vec![] })
        .expect(n);
    advance(&mut open, after);
    let dmg = match n {
        "Ghalta the Immovable" => 7,
        "Fiendish Duo" | "Charging Tuskodon" => power * 2,
        "Undead Alchemist" | "Spinebiter" | "Ria Ivor, Bane of Bladehold" => 0,
        "Hired Claw" | "Squee, Dubious Monarch" => power + 1,
        _ => power,
    };
    assert_eq!(open.player(B).life, 40 - dmg, "{n}: open");
    if n == "Spinebiter" {
        assert_eq!(open.poison(B), power);
    }
    if n == "Undead Alchemist" {
        assert_eq!(open.player(B).graveyard.len(), power as usize);
    }
    if n == "Ria Ivor, Bane of Bladehold" {
        assert_eq!(
            open.battlefield
                .iter()
                .filter(|&&x| open.obj(x).token)
                .count(),
            3
        );
    }
    if n == "Scourge of the Throne" {
        assert!(matches!(open.pending(), Decision::DeclareAttackers { .. }));
    }
    let guards: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&x| g.obj(x).card.name == "Field Guard" && g.can_block(x, id))
        .collect();
    let block = |count| Action::DeclareBlockers {
        blocks: guards.iter().take(count).map(|&x| (x, id)).collect(),
    };

    assert!(!guards.is_empty(), "{n}");
    if p.script.contains("K:Flying") {
        assert!(
            g.clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(ground, id)]
                    }
                )
                .is_err(),
            "{n}"
        );
    }
    let pair = g.clone().submit(B, block(1)).is_err();
    if pair {
        assert_eq!(n, "Nelly Borca, Impulsive Accuser");
    }
    g.submit(B, block(if pair { 2 } else { 1 })).expect(n);
    advance(&mut g, after);
    let leak = match n {
        "Hired Claw" | "Squee, Dubious Monarch" => 1,
        "Greatbow Doyen" => power,
        _ => 0,
    };
    assert_eq!(g.player(B).life, 40 - leak, "{n}: blocked");
    true
}
