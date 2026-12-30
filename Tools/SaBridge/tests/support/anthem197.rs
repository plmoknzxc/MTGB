//! Scope and duration of anthems, including controller and conditional branches.
use super::*;
use mtg_engine::card::{CounterKind, Keyword::*};
use std::sync::Arc;
pub(super) fn verify(db: &mut mtg_engine::CardDb, name: &str) {
    let b = PlayerId(1);
    let ally = match name {
        "Air Nomad Legacy" => "Wind Drake",
        "Thopter Engineer" => "Memnite",
        _ => "Runeclaw Bear",
    };
    let aura = name == "Emblem of the Warmind";
    let mut board = vec![
        ally, "Island", "Island", "Mountain", "Forest", "Plains", "Plains",
    ];
    if !aura {
        board.push(name)
    }
    if name == "Patriot, Young Avenger" {
        board.push("Bone Saw")
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,
  "players":[{"battlefield":board,"hand":["Boomerang",if aura{name}else{"Vital Surge"},"Call of the Conclave"],"library":["Forest"]},
             {"battlefield":[ally],"library":["Forest"]}],
  "start":{"active":0,"turn":5,"phase":"main1"}})).unwrap()).unwrap();
    let mine = g.battlefield[0];
    let other = *g.battlefield.last().unwrap();
    if aura {
        cast(&mut g, name, vec![Target::Object(mine)]);
        resolve(&mut g)
    }
    let src = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap();
    let marked = matches!(
        name,
        "Skatewing Spy" | "Temperamental Oozewagg" | "Red XIII, Proud Warrior" | "Time of Heroes"
    );
    if marked {
        let ct = if name == "Time of Heroes" {
            CounterKind::Named("LEVEL".into())
        } else {
            CounterKind::P1P1
        };
        for id in [mine, other] {
            Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(ct.clone(), 1);
        }
    }
    if name == "Paliano Vanguard" {
        g.set_deck_note(
            A,
            name,
            mtg_engine::deck_notes::DeckNote {
                types: vec!["Bear".into()],
                ..Default::default()
            },
        )
    }
    if name == "Patriot, Young Avenger" {
        let eq = g.battlefield[8];
        Arc::make_mut(&mut g.objects[eq.0 as usize]).attached_to = Some(src);
    }
    if name == "Thornfist Striker" {
        cast(&mut g, "Vital Surge", vec![]);
        resolve(&mut g);
        assert_eq!(g.player(A).life, 23);
    }
    if name == "Okoye, Dora Milaje Leader" {
        Arc::make_mut(&mut g.objects[mine.0 as usize]).token = true
    }
    g.refresh();
    if matches!(
        name,
        "Okoye, Dora Milaje Leader" | "War Horn" | "Raph's Bravado" | "Triarch Stalker"
    ) {
        for _ in 0..40 {
            if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(mine, Target::Player(b))],
            },
        )
        .unwrap();
    }
    for live in [true, false] {
        if !live {
            cast(&mut g, "Boomerang", vec![Target::Object(src)]);
            if name == "Patriot, Young Avenger" {
                assert_eq!(g.stack.len(), 2);
                resolve(&mut g)
            }
            resolve(&mut g);
            assert!(!g.battlefield.contains(&src), "{name}")
        }
        for id in [mine, other] {
            let hit = live && id == mine;
            let (p, t, keys) = match name {
                "Air Nomad Legacy" | "Paliano Vanguard" => (1, 1, vec![]),
                "Patriot, Young Avenger" | "Raph's Bravado" | "War Horn" | "War Effort" => {
                    (1, 0, vec![])
                }
                "Time of Heroes" => (2, 2, vec![]),
                "Thornfist Striker" => (1, 0, vec![Trample]),
                "Skatewing Spy" => (0, 0, vec![Flying]),
                "Temperamental Oozewagg" => (0, 0, vec![Trample]),
                "Red XIII, Proud Warrior" => (0, 0, vec![Vigilance, Trample]),
                "Okoye, Dora Milaje Leader" => (0, 0, vec![FirstStrike]),
                "Emblem of the Warmind" | "Temur Ascendancy" | "Thopter Engineer" => {
                    (0, 0, vec![Haste])
                }
                "Tyranid Prime" => (0, 0, vec![Evolve]),
                "Massacre Girl, Known Killer" => (0, 0, vec![Wither]),
                "Spiritual Asylum" => (0, 0, vec![Shroud]),
                "Triarch Stalker" => (0, 0, vec![Menace]),
                _ => panic!("missing anthem {name}"),
            };
            let base = if ally == "Memnite" {
                1
            } else if marked && name != "Time of Heroes" {
                3
            } else {
                2
            };
            check(
                &g,
                id,
                (base, base),
                if hit { (p, t) } else { (0, 0) },
                name,
            );
            for key in keys {
                assert_eq!(
                    g.card_view(id).keywords.contains(&key),
                    hit,
                    "{name} {key:?}"
                )
            }
        }
    }
}
