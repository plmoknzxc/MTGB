use super::*;
use mtg_engine::card::{CounterKind, Keyword::*};
use mtg_engine::mana::Color;
use std::sync::Arc;

// Reuse a single vanilla body with the relevant traits on both sides. A
// matching body without the traits stays on our side for the negative check.
pub(super) fn verify(db: &mut mtg_engine::CardDb, name: &str) {
    const COPY: &str = "Trial Alloy Rhino";
    const B: PlayerId = PlayerId(1);
    if db.script_text(COPY).is_none() {
        db.add_custom_card(
            "Name:Trial Alloy Rhino\nManaCost:2\nTypes:Artifact Creature Rhino Elf\nPT:2/2",
        );
        db.add_custom_card("Name:Trial Belt\nManaCost:1\nTypes:Artifact Equipment");
    }
    let (delta, keys) = match name {
        "Azorius Skyguard" => ((-1, 0), vec![]),
        "Bebop, Warthog Warrior" => ((0, 0), vec![Menace]),
        "Beckoning Will-o'-Wisp"
        | "Escarpment Fortress"
        | "Warded Battlements"
        | "Iron Man, Tony Stark" => ((1, 0), vec![]),
        "Bushmaster, Coiled Henchman" => ((0, 0), vec![Deathtouch]),
        "Deathleaper, Terror Weapon" => ((0, 0), vec![DoubleStrike]),
        "Exava, Rakdos Blood Witch" => ((0, 0), vec![Haste]),
        "Silver Seraph" => ((2, 2), vec![]),
        "Skorpekh Lord" => ((1, 0), vec![Menace]),
        "Starry-Eyed Skyrider" | "Abzan Falconer" => ((0, 0), vec![Flying]),
        "Village Survivors" => ((0, 0), vec![Vigilance]),
        "Winged Hive Tyrant" => ((0, 0), vec![Flying, Haste]),
        "Zamriel, Seraph of Steel" => ((0, 0), vec![Indestructible]),
        "Intangible Virtue" => ((1, 1), vec![Vigilance]),
        "Elvish Champion" => ((1, 1), vec![Landwalk("Forest".into())]),
        "Master of Etherium" => ((1, 1), vec![]),
        "Bastion Protector" => ((2, 2), vec![Indestructible]),
        "Akroma's Memorial" => (
            (0, 0),
            vec![
                Flying,
                FirstStrike,
                Vigilance,
                Trample,
                Haste,
                Protection(Color::B),
                Protection(Color::R),
            ],
        ),
        _ => panic!("No scope for {name}"),
    };
    let counter = matches!(
        name,
        "Abzan Falconer"
            | "Winged Hive Tyrant"
            | "Exava, Rakdos Blood Witch"
            | "Bushmaster, Coiled Henchman"
    );
    let combat = matches!(
        name,
        "Beckoning Will-o'-Wisp"
            | "Iron Man, Tony Stark"
            | "Warded Battlements"
            | "Starry-Eyed Skyrider"
    );
    let token = matches!(name, "Intangible Virtue" | "Starry-Eyed Skyrider");
    let all = matches!(
        name,
        "Akroma's Memorial" | "Village Survivors" | "Silver Seraph" | "Escarpment Fortress"
    );
    let threshold = name == "Silver Seraph";
    let low = name == "Village Survivors";
    let own_turn = name == "Zamriel, Seraph of Steel";
    for &enabled in if threshold || low || own_turn {
        &[false, true][..]
    } else {
        &[true][..]
    } {
        let mut g = scenario::build(db,&serde_json::from_value(json!({
            "name":name,
            "players":[{"hand":["Memnite","Boomerang"], "library":["Island","Island"],"life":if low{if enabled{5}else{6}}else{20},
            "battlefield":[COPY,"Runeclaw Bear",name,"Island","Island","Trial Belt",COPY],
            "graveyard":vec!["Island";if threshold{if enabled {7}else{6}}else{0}]},
            {"battlefield":[COPY,"Trial Belt"],"library":["Island","Island"]}],
            "start":{"turn":4,"active":if own_turn&&!enabled{1}else{0},"phase":"main1"}
        })).unwrap()).unwrap();
        let ids = g.battlefield.clone();
        let (one, other, source, second, opponent) = (ids[0], ids[1], ids[2], ids[6], ids[7]);
        for (id, belt, side) in [(one, ids[5], A), (opponent, ids[8], B)] {
            if name == "Bastion Protector" {
                g.seat.commanders.push((side, id));
            }
            if own_turn {
                Arc::make_mut(&mut g.objects[belt.0 as usize]).attached_to = Some(id);
            }
            let obj = Arc::make_mut(&mut g.objects[id.0 as usize]);
            if counter {
                obj.counters.insert(CounterKind::P1P1, 1);
            }
            if token {
                obj.token = true;
            }
        }
        if name == "Starry-Eyed Skyrider" {
            Arc::make_mut(&mut g.objects[second.0 as usize]).token = true;
        }
        if own_turn && !enabled {
            g.submit(B, Action::Pass).unwrap();
        } else {
            cast(&mut g, "Memnite", vec![]);
            resolve(&mut g);
        }
        let apply = |g: &Game, active: bool, attacking: bool| {
            let fresh = name == "Deathleaper, Terror Weapon";
            let enemies = name == "Azorius Skyguard";
            let both = if counter { 3 } else { 2 };
            let mut checks = vec![
                (one, both, !fresh && !enemies && (!combat || attacking)),
                (other, 2, all),
                (opponent, both, enemies || name == "Elvish Champion"),
            ];
            if fresh {
                checks.push((
                    *g.battlefield
                        .iter()
                        .find(|&&x| g.obj(x).card.name == "Memnite")
                        .unwrap(),
                    1,
                    true,
                ));
            }
            if name == "Starry-Eyed Skyrider" {
                checks.push((second, 2, false));
            }
            for (id, base, scope) in checks {
                let hit = scope && active && enabled;
                check(g, id, (base, base), if hit { delta } else { (0, 0) }, name);
                for k in &keys {
                    assert_eq!(
                        g.card_view(id).keywords.contains(k),
                        hit,
                        "{name} {id:?} {k:?} {:?}",
                        g.card_view(id).keywords
                    );
                }
            }
        };
        if combat {
            apply(&g, true, false);
            for _ in 0..30 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                let (p, a) = scenario::default_answer(&g).unwrap();
                g.submit(p, a).unwrap();
            }
            let mut attackers = vec![(one, Target::Player(B))];
            if name == "Starry-Eyed Skyrider" {
                attackers.push((other, Target::Player(B)));
            }
            g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
        }
        apply(&g, true, true);
        cast(&mut g, "Boomerang", vec![Target::Object(source)]);
        resolve(&mut g);
        assert!(!g.battlefield.contains(&source), "{name}");
        apply(&g, false, true);
    }
}
