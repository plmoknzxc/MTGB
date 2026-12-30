//! Follow the same permanent through real lore increments, chapter resolution
//! and the state-based sacrifice. Expectations refer to this chapter only.
use super::*;
use mtg_engine::{card::CounterKind, scenario, Event, Zone::*};
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}

fn advance(g: &mut Game, saga: &str, done: impl Fn(&Game) -> bool, events: &mut Vec<Event>) {
    for _ in 0..500 {
        if done(g) {
            return;
        }
        let p = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::PickTargets {
                mut options,
                max,
                min,
                ..
            } => {
                options.sort_by_key(|t| match t {
                    Target::Object(id) if saga == "Unification" && g.obj(*id).owner == A => 0,
                    Target::Player(B) => 0,
                    Target::Object(id) if g.obj(*id).controller == B => 1,
                    Target::Object(id) if g.obj(*id).card.name == "Runeclaw Bear" => 2,
                    _ => 3,
                });
                // Ask for one legal target per controller on these optional chapters.
                let per_player = min == 0
                    && matches!(
                        saga,
                        "Battle at the Helvault"
                            | "The Curse of Fenric"
                            | "Vault 13: Dweller's Journey"
                    );
                let want = if per_player {
                    2
                } else {
                    min.max(1).min(max).min(options.len())
                };
                assert!(want <= max, "{saga}: only {max} targets available");
                let targets = g
                    .pending_targets_pick(&options, want)
                    .or_else(|| {
                        if per_player {
                            None
                        } else {
                            g.pending_targets_pick(&options, min)
                        }
                    })
                    .unwrap();
                Action::PickTargets { targets }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(true),
            _ => scenario::default_answer(g).unwrap().1,
        };
        events.extend(g.submit(p, a).unwrap());
    }
    panic!("stalled {:?}", g.pending())
}

pub(crate) fn check(mut g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let n = row["name"].as_str().unwrap();
    let last = row["chapters"].as_u64().unwrap() as i32;
    let hand = g.player(A).hand[0];
    assert_eq!(g.obj(hand).card.name, n);
    if row["tap_foe"] == true {
        crate::four_seats::prepare_target(&mut g, row, A, B);
    }
    if let Some(helper) = row["extra_hand"].as_str() {
        g.create_card(A, db.get(helper).unwrap(), Hand);
        g.refresh();
    }
    let mut events = g.submit(A, Action::cast(hand, vec![])).unwrap();
    advance(&mut g, n, ready, &mut events);
    let id = events
        .iter()
        .find_map(|e| match e {
            Event::ZoneChanged {
                to,
                card,
                to_zone: Battlefield,
                ..
            } if card == n => Some(*to),
            _ => None,
        })
        .expect("saga entry");
    let lore = CounterKind::Named("LORE".into());
    let mut phased = Vec::new();
    let mut exiled = Vec::new();
    for ch in 1..=last {
        if ch > 1 {
            events.clear();
            advance(
                &mut g,
                n,
                |g| g.active == B && g.step == Step::Main1 && ready(g),
                &mut events,
            );
            assert_eq!(g.obj(id).counters.get(&lore), Some(&(ch - 1)));
            events.clear();
            advance(
                &mut g,
                n,
                |g| g.active == A && g.step == Step::Main1 && ready(g),
                &mut events,
            );
        }
        let step = events
            .iter()
            .position(
                |e| matches!(e,Event::CountersAdded{card,amount:1,kind} if *card==id&&*kind==lore),
            )
            .unwrap_or_else(|| panic!("{n} chapter {ch}: no lore"));
        if n == "Down in the Valley" && ch == 2 {
            // The chapter only grants a trigger. Play the land found by chapter I.
            assert!(!events[step..].iter().any(|e| matches!(e, Event::TokenCreated { .. })));
            let action = g.player(A).hand.iter()
                .flat_map(|&card| g.legal_actions_of_card(A, card))
                .find(|a| matches!(a, Action::PlayLand { .. }))
                .expect("land in hand after chapter I");
            events.extend(g.submit(A, action).unwrap());
            advance(&mut g, n, ready, &mut events);
        }
        let slice = &events[step..];
        assert!(
            slice
                .iter()
                .any(|e| matches!(e,Event::TriggerPut{source,player:A} if *source==id)),
            "{n} chapter {ch}: no trigger"
        );
        assert!(
            slice
                .iter()
                .any(|e| matches!(e,Event::Resolved{source} if *source==id)),
            "{n} chapter {ch}: unresolved"
        );
        if ch < last {
            assert!(g.battlefield.contains(&id));
            assert_eq!(g.obj(id).counters.get(&lore), Some(&ch));
        } else if n == "Heaven Sent" {
            assert_eq!(g.obj(g.obj(id).moved_to.unwrap()).zone, Exile);
        } else if n == "The Aesir Escape Valhalla" {
            assert!(g.player(A).hand.contains(&g.obj(id).moved_to.unwrap()));
            assert!(!slice
                .iter()
                .any(|e| matches!(e, Event::Sacrificed{card,..} if *card == id)));
        } else {
            assert!(
                slice
                    .iter()
                    .any(|e| matches!(e,Event::Sacrificed{card,player:A} if *card==id)),
                "{n}: no sacrifice"
            );
            assert_eq!(g.obj(g.obj(id).moved_to.unwrap()).zone, Graveyard);
        }
        if n == "The Phasing of Zhalfir" {
            for event in slice {
                if let Event::PhasingOut { cards } = event {
                    phased.extend(cards.iter().copied());
                }
            }
            assert_eq!(phased.len(), ch.min(2) as usize);
            if phased.len() == 2 {
                assert_ne!(phased[0], phased[1], "{n}: first target phased in early");
            }
            for &card in &phased {
                assert_eq!(
                    g.obj(card).zone,
                    if ch < last { PhasedOut } else { Battlefield },
                    "{n} chapter {ch}: phased target {card:?}"
                );
            }
        }
        if matches!(
            n,
            "The Aesir Escape Valhalla" | "Battle at the Helvault" | "Vault 13: Dweller's Journey"
        ) {
            for event in slice {
                if let Event::ZoneChanged {
                    to, to_zone: Exile, ..
                } = event
                {
                    exiled.push(*to);
                }
            }
            for &card in &exiled {
                if ch < last {
                    assert_eq!(g.obj(card).zone, Exile);
                } else {
                    let restored = g.obj(card).moved_to.expect("linked card stayed in exile");
                    let dest = if n == "The Aesir Escape Valhalla" {
                        Hand
                    } else {
                        Battlefield
                    };
                    assert_eq!(g.obj(restored).zone, dest);
                    assert_eq!(g.obj(restored).controller, g.obj(card).owner);
                }
            }
        }
        verify_effect(&g, row, ch, slice);
    }
}

fn sought_and_deployed(g: &Game, events: &[Event], hand: ObjectId) -> bool {
    // The fixture's only qualifying library card is Memnite, already pumped by chapter I.
    events.iter().any(|event| {
        matches!(event, Event::SoughtBatch { player: A, cards } if cards.as_slice() == [hand])
    }) && events.iter().any(|event| {
        matches!(event,
            Event::ZoneChanged { from, from_zone: Hand, to_zone: Battlefield, to: permanent, .. }
            if *from == hand && g.obj(*permanent).controller == A
                && g.obj(*permanent).card.name == "Memnite"
                && g.card_view(*permanent).power == Some(2))
    })
}

fn verify_tokens(g: &Game, name: &str, ch: i32, events: &[Event], groups: &[Value]) {
    use mtg_engine::card::CardType;
    let mut ids = Vec::new();
    for e in events {
        if let Event::TokenCreated { card, .. } = e {
            assert!(!ids.contains(card), "{name} chapter {ch}: repeated token {card:?}");
            assert!(g.obj(*card).token && g.battlefield.contains(card), "{name} chapter {ch}: {card:?}");
            ids.push(*card);
        }
    }
    // Match as a multiset so two copies of the same kind or two tokens on
    // one side cannot stand in for mixed or symmetrical chapter effects.
    for group in groups {
        let seat = PlayerId(group["seat"].as_u64().unwrap() as _);
        let subtypes = group["subtypes"].as_array().unwrap();
        for _ in 0..group["count"].as_u64().unwrap() {
            let pos = ids.iter().position(|&id| {
                let obj = g.obj(id);
                let types = &g.characteristics(id).types;
                let view = g.card_view(id);
                obj.controller == seat && obj.owner == seat
                    && obj.tapped == group["tapped"].as_bool().unwrap()
                    && types.has(CardType::Artifact) == group["artifact"].as_bool().unwrap()
                    && types.has(CardType::Creature) == !group["power"].is_null()
                    && subtypes.iter().all(|s| types.has_subtype(s.as_str().unwrap()))
                    && view.power.map(i64::from) == group["power"].as_i64()
                    && view.toughness.map(i64::from) == group["toughness"].as_i64()
            }).unwrap_or_else(|| panic!("{name} chapter {ch}: missing {group}, remaining {ids:?}"));
            let id = ids.swap_remove(pos);
            if subtypes.iter().any(|s| s == "Treasure") {
                let choices = g.legal_mana_actions(seat, &|source| source == id);
                assert_eq!(choices.len(), 5, "{name} chapter {ch}: Treasure mana choices");
                let mut paid = g.clone();
                let payment = paid.submit(seat, choices.into_iter().next().unwrap()).unwrap();
                assert!(payment.iter().any(|e| matches!(e, Event::Sacrificed { card, player } if *card == id && *player == seat)));
                assert!(!paid.battlefield.contains(&id) && paid.stack.is_empty());
            }
        }
    }
    assert!(ids.is_empty(), "{name} chapter {ch}: unexpected tokens {ids:?}");
}

fn verify_effect(g: &Game, row: &Value, ch: i32, events: &[Event]) {
    use Event::*;
    let checks = row["effects"].as_array().expect("missing effect checks");
    assert!(!checks.is_empty());
    assert!(
        checks
            .iter()
            .all(|check| (1..=row["chapters"].as_i64().unwrap())
                .contains(&check[0].as_i64().unwrap()))
    );
    for check in checks.iter().filter(|c| c[0] == ch) {
        let kind = check[1].as_str().unwrap();
        let amount = check[2].as_i64().unwrap() as i32;
        if kind == "token" {
            if let Some(groups) = check[3].as_array() {
                verify_tokens(g, row["name"].as_str().unwrap(), ch, events, groups);
            }
        }
        if kind == "power" {
            let name = check[3].as_str().unwrap();
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == name)
                .expect("creature");
            assert_eq!(
                g.card_view(id).power,
                Some(amount),
                "{} chapter {ch} {name}",
                row["name"]
            );
            continue;
        }
        let ok = |e: &&Event| match (kind, *e) {
            ("fight", Fought { .. }) => true,
            ("foe_draw", Drew { player: B, .. }) => true,
            (
                "tuck",
                ZoneChanged {
                    from_zone: Battlefield,
                    to_zone: Library,
                    from,
                    ..
                },
            ) => g.obj(*from).owner == A,
            (
                "restore",
                ZoneChanged {
                    from_zone: Exile,
                    to_zone: Battlefield,
                    ..
                },
            ) => true,
            (
                "reclaim",
                ZoneChanged {
                    from_zone: Exile,
                    to_zone: Hand,
                    ..
                },
            ) => true,
            (
                "seek_deploy",
                ZoneChanged {
                    from_zone: Library,
                    to_zone: Hand,
                    to,
                    ..
                },
            ) => sought_and_deployed(g, events, *to),
            (
                "stun",
                CountersAdded {
                    kind: CounterKind::Named(k),
                    amount: a,
                    ..
                },
            ) => k == "STUN" && *a == amount,
            (
                "magus",
                CountersAdded {
                    kind: CounterKind::P1P1,
                    amount: 3,
                    ..
                },
            ) => true,
            (
                "magus",
                CountersAdded {
                    kind: CounterKind::Named(k),
                    amount: 1,
                    ..
                },
            ) => {
                k == "SHIELD"
                    && events.iter().any(|ev| {
                        matches!(
                            ev,
                            LifeChanged {
                                player: A,
                                delta: 3,
                                ..
                            }
                        )
                    })
            }
            ("magus", Fought { a, b }) => {
                g.obj(*a).card.name == "Summon: Magus Sisters"
                    || g.obj(*b).card.name == "Summon: Magus Sisters"
            }
            (
                "scry",
                Scried {
                    player: A,
                    surveil: false,
                    looked,
                    ..
                },
            ) => *looked as i32 == amount,
            (
                "surveil",
                Scried {
                    player: A,
                    surveil: true,
                    looked,
                    ..
                },
            ) => *looked as i32 == amount,
            (
                "ring",
                RingTempted {
                    player: A,
                    bearer: Some(_),
                },
            ) => true,
            ("phase", PhasingOut { cards }) => cards.len() == amount as usize,
            (
                "deploy",
                ZoneChanged {
                    from_zone: Hand,
                    to_zone: Battlefield,
                    ..
                },
            ) => true,
            ("token", TokenCreated { .. }) => true,
            ("draw", Drew { player: A, .. }) => true,
            ("discard", Discarded { .. }) => true,
            (
                "kill",
                ZoneChanged {
                    from_zone: Battlefield,
                    to_zone: Graveyard,
                    card,
                    ..
                },
            ) => card != row["name"].as_str().unwrap(),
            (
                "exile",
                ZoneChanged {
                    from_zone: Battlefield,
                    to_zone: Exile,
                    ..
                },
            ) => true,
            (
                "mill",
                ZoneChanged {
                    from_zone: Library,
                    to_zone: Graveyard,
                    ..
                },
            ) => true,
            (
                "banish",
                ZoneChanged {
                    from_zone: Library,
                    to_zone: Exile,
                    ..
                },
            ) => true,
            (
                "purge",
                ZoneChanged {
                    from_zone: Graveyard,
                    to_zone: Exile,
                    ..
                },
            ) => true,
            (
                "raise",
                ZoneChanged {
                    from_zone: Graveyard,
                    to_zone: Battlefield,
                    ..
                },
            ) => true,
            (
                "return",
                ZoneChanged {
                    from_zone: Graveyard,
                    to_zone: Hand,
                    ..
                },
            ) => true,
            (
                "bounce",
                ZoneChanged {
                    from_zone: Battlefield,
                    to_zone: Hand,
                    ..
                },
            ) => true,
            (
                "find",
                ZoneChanged {
                    from_zone: Library,
                    to_zone: Hand,
                    ..
                },
            ) => true,
            (
                "ramp",
                ZoneChanged {
                    from_zone: Library,
                    to_zone: Battlefield,
                    ..
                },
            ) => true,
            ("tap", Tapped { card }) => g.is_creature(*card),
            ("control", ControlChanged { controller: A, .. }) => true,
            (
                "counter",
                CountersAdded {
                    kind: CounterKind::P1P1,
                    amount: a,
                    ..
                },
            ) => *a == amount,
            (
                "life",
                LifeChanged {
                    player: A, delta, ..
                },
            ) => *delta == amount,
            (
                "foe",
                LifeChanged {
                    player: B, delta, ..
                },
            ) => *delta == amount,
            ("damage", Damage { amount: a, .. }) => *a == amount,
            ("rad", PlayerCountersAdded { amount: a, .. }) => *a == amount,
            _ => false,
        };
        let count = events.iter().filter(ok).count() as i32;
        if matches!(
            kind,
            "damage" | "counter" | "life" | "foe" | "rad" | "surveil" | "scry" | "phase" | "stun"
        ) {
            assert!(count > 0, "{} chapter {ch} expected {check}", row["name"]);
        } else {
            assert_eq!(
                count, amount,
                "{} chapter {ch} expected {check}",
                row["name"]
            );
        }
    }
}
