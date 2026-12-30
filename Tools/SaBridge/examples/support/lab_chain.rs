//! Three adjacent casts. Read printed quantity and body from the Oracle line,
//! never from the generated token, its script op or the engine's trigger count.
use super::*;

fn maker_body(name: &str) -> (i32, i32, i32) {
    let mut words = practice::printing(name)
        .face_script(false)
        .lines()
        .find_map(|l| l.strip_prefix("Oracle:Create "))
        .expect("expected an unconditional token maker")
        .split_whitespace();
    let n = match words.next() {
        Some("two") => 2,
        Some("three") => 3,
        Some("four") => 4,
        _ => panic!("unmodeled token quantity"),
    };
    let (p, t) = words.next().unwrap().split_once('/').unwrap();
    (n, p.parse().unwrap(), t.parse().unwrap())
}

fn drain(life: &mut [i32], owner: usize, events: i32, gain: bool) {
    for (i, value) in life.iter_mut().enumerate() {
        if i != owner {
            *value -= events;
        } else if gain {
            *value += events;
        }
    }
}

fn lives(g: &Game) -> Vec<i32> {
    g.players.iter().map(|p| p.life).collect()
}

fn is_creature(name: &str) -> bool {
    !matches!(name, "Impact Tremors" | "Bastion of Remembrance")
}

fn sorted<'a>(cards: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut v: Vec<_> = cards.collect();
    v.sort_unstable();
    v
}

pub(super) fn check(
    db: &mut CardDb,
    seats: usize,
    spec: &Value,
    row: &mut Value,
) -> (Value, Value) {
    let names = |key: &str| -> Vec<&str> {
        spec[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect()
    };
    let cards = names("cards");
    let [maker, draw, wipe, own, enemy, body]: [&str; 6] = cards.try_into().unwrap();
    let mut us = vec![own];
    let mut them = vec![enemy, body];
    for n in names("extras") {
        if matches!(n, "Soul Warden" | "Essence Warden") {
            them.push(n);
        } else {
            us.push(n);
        }
    }
    let foe = seats - 1;
    let (amount, power, toughness) = maker_body(maker);
    let mut g = game(db, seats, &[maker, draw, wipe], &us, &them);
    let mut life = vec![20; seats];

    // Entering creates one event per token, including under a single spell.
    for &n in &us {
        match n {
            "Impact Tremors" | "Witty Roastmaster" | "Corpse Knight" | "Mirkwood Bats" => {
                drain(&mut life, 0, amount, false)
            }
            "Impassioned Orator" | "Elas il-Kor, Sadistic Pilgrim" => life[0] += amount,
            _ => {}
        }
    }
    for &n in &them {
        if matches!(n, "Soul Warden" | "Essence Warden") {
            life[foe] += amount;
        }
    }
    let entered = life.clone();
    cast(&mut g, maker, &[], &[], row);
    let actual_entered = lives(&g);
    let tokens: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token)
        .collect();
    let bodies: Vec<_> = tokens
        .iter()
        .map(|&id| {
            let view = g.card_view(id);
            (
                view.power,
                view.toughness,
                g.obj(id).controller.0,
                g.obj(id).owner.0,
            )
        })
        .collect();
    assert_eq!(tokens.len(), amount as usize, "number of tokens created");

    // Sacrifice is paid during casting. At this point drawing must not have happened.
    let index = if spec["params"]["last"].as_bool().unwrap() {
        tokens.len() - 1
    } else {
        0
    };
    let cost = tokens[index];
    row["stage"] = json!(format!("menu {draw}"));
    let action = menu_cast(&g, card(&g, draw), &[], &[cost], row).expect("missing token payment");
    row["stage"] = json!(format!("payment {draw}"));
    send(&mut g, action);
    let remaining = || {
        tokens
            .iter()
            .filter(|&&id| g.battlefield.contains(&id))
            .count()
    };
    let paid = (
        remaining(),
        !g.battlefield.contains(&cost),
        g.cards_drawn_this_turn(A),
    );
    row["stage"] = json!(format!("resolve {draw}"));
    settle(&mut g);
    drain(&mut life, 0, 1, true);
    if us.contains(&"Mirkwood Bats") || us.contains(&"Elas il-Kor, Sadistic Pilgrim") {
        drain(&mut life, 0, 1, false);
    }
    let sacrificed = life.clone();
    let actual_sacrificed = lives(&g);
    let drawn = g.cards_drawn_this_turn(A);
    assert!(tokens
        .iter()
        .all(|&id| g.battlefield.contains(&id) == (id != cost)));

    // Death watchers use the board before simultaneous deaths. The owner
    // gains once per event irrespective of how many opponents lost life.
    let ours = us.iter().filter(|n| is_creature(n)).count() as i32 + amount - 1;
    let theirs = them.iter().filter(|n| is_creature(n)).count() as i32;
    for (p, watcher, deaths) in [(0, own, ours), (foe, enemy, theirs)] {
        drain(
            &mut life,
            p,
            deaths - i32::from(watcher == "Vindictive Vampire"),
            true,
        );
    }
    if us.contains(&"Elas il-Kor, Sadistic Pilgrim") {
        drain(&mut life, 0, ours - 1, false);
    }
    life[0] += match wipe {
        "Fumigate" => ours + theirs,
        "Kaya's Wrath" => ours,
        "Wrath of God" | "Damnation" | "Day of Judgment" => 0,
        _ => panic!("unknown board wipe"),
    };
    cast(&mut g, wipe, &[], &[], row);
    let mut yards = vec![vec![]; seats];
    yards[0] = sorted(
        us.iter()
            .copied()
            .filter(|n| is_creature(n))
            .chain([maker, draw, wipe]),
    );
    yards[foe] = sorted(them.iter().copied().filter(|n| is_creature(n)));
    let mut kept = vec![vec![]; seats];
    kept[0] = sorted(us.iter().copied().filter(|n| !is_creature(n)));
    kept[foe] = sorted(them.iter().copied().filter(|n| !is_creature(n)));
    let actual_yards: Vec<_> = g
        .players
        .iter()
        .map(|p| sorted(p.graveyard.iter().map(|&id| g.obj(id).card.name.as_str())))
        .collect();
    let actual_kept: Vec<_> = g
        .players
        .iter()
        .map(|p| {
            sorted(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == p.id)
                    .map(|&id| g.obj(id).card.name.as_str()),
            )
        })
        .collect();
    let expected = json!({
        "entered": entered, "bodies": vec![(power, toughness, 0, 0);amount as usize],
        "payment": [amount-1, true, 0], "sacrificed": sacrificed, "drawn": 2,
        "swept": life, "graveyards": yards, "remaining": kept
    });
    let actual = json!({
        "entered":actual_entered, "bodies":bodies, "payment":paid,
        "sacrificed":actual_sacrificed, "drawn":drawn,
        "swept": lives(&g), "graveyards":actual_yards, "remaining":actual_kept
    });
    (expected, actual)
}
