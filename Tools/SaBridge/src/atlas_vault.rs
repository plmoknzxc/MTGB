//! Resolve each reveal choice from the same naturally triggered third chapter.
use super::*;
use mtg_engine::{card::CounterKind, scenario, Event, Zone};

pub(crate) fn check(db: &mut mtg_engine::CardDb) {
    const VAULT: &str = "Vault 21: House Gambit";
    // Discard Forest twice. The ordinary draw before chapter III adds a sixth
    // nonland without forcing a discard to hand size the previous turn.
    let spec = serde_json::from_value(serde_json::json!({
        "name": VAULT,
        "players": [{
            "hand": [VAULT, "Forest", "Shock", "Shock", "Elite Vanguard", "Wind Drake", "Runeclaw Bear"],
            "battlefield": ["Mountain", "Forest"],
            "library": ["Forest", "Forest", "Forest", "Benalish Knight", "Forest"]
        }, {"library": ["Island", "Island", "Island"]}],
        "start": {"turn": 5, "active": 0, "phase": "main1"}
    })).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let hand = g.player(A).hand.clone();
    let mut eligible = hand[2..].to_vec();
    let mut events = g.submit(A, Action::cast(hand[0], vec![])).unwrap();
    for _ in 0..500 {
        let (player, action) = match g.pending() {
            Decision::PickCards {
                purpose: Purpose::Reveal,
                ..
            } => break,
            Decision::PickCards {
                player: A,
                purpose: Purpose::Discard,
                options,
                ..
            } => {
                let forest = options
                    .into_iter()
                    .find(|&id| g.obj(id).card.name == "Forest")
                    .unwrap();
                (
                    A,
                    Action::PickCards {
                        cards: vec![forest],
                    },
                )
            }
            _ => scenario::default_answer(&g).unwrap(),
        };
        events.extend(g.submit(player, action).unwrap());
    }
    let vault = events
        .iter()
        .find_map(|e| match e {
            Event::ZoneChanged {
                card,
                to,
                to_zone: Zone::Battlefield,
                ..
            } if card == VAULT => Some(*to),
            _ => None,
        })
        .expect("Vault 21 entered the battlefield");
    assert_eq!(
        g.obj(vault)
            .counters
            .get(&CounterKind::Named("LORE".into())),
        Some(&3)
    );
    eligible.push(
        *g.player(A)
            .hand
            .iter()
            .find(|&&id| g.obj(id).card.name == "Benalish Knight")
            .unwrap(),
    );
    let request = g.pending();
    let Decision::PickCards {
        player: A,
        source: Some(source),
        purpose: Purpose::Reveal,
        options,
        min: 0,
        max: 5,
    } = &request
    else {
        panic!("wrong Vault 21 reveal request: {request:?}");
    };
    assert_eq!(*source, vault);
    assert_eq!(options.len(), 6);
    assert!(eligible.iter().all(|id| options.contains(id)));
    let land = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == "Forest")
        .unwrap();
    for cards in [eligible.clone(), vec![land], vec![eligible[0]; 2]] {
        assert!(g.submit(A, Action::PickCards { cards }).is_err());
        assert_eq!(g.pending(), request);
    }

    // Mana values are 1,1,1,3,2,3. An unrevealed duplicate cannot qualify
    // either singleton. A three-card group earns three Treasures, one per card.
    let [a, b, c, drake, bear, knight] = eligible[..] else {
        unreachable!()
    };
    for (cards, expected) in [
        (vec![], 0),
        (vec![a, drake, bear], 0),
        (vec![a, b, drake], 2),
        (vec![a, c, drake, bear, knight], 4),
        (vec![a, b, c, drake, knight], 5),
    ] {
        let mut branch = g.clone();
        let result = branch
            .submit(
                A,
                Action::PickCards {
                    cards: cards.clone(),
                },
            )
            .unwrap();
        assert!(result
            .iter()
            .any(|e| matches!(e, Event::Revealed { player: A, cards: shown } if shown == &cards)));
        let treasures: Vec<_> = result
            .iter()
            .filter_map(|e| match e {
                Event::TokenCreated { card, .. } => Some(*card),
                _ => None,
            })
            .collect();
        assert_eq!(treasures.len(), expected, "Vault 21 revealed {cards:?}");
        for id in treasures {
            let token = branch.obj(id);
            assert!(token.token && token.controller == A && token.zone == Zone::Battlefield);
            assert!(branch.characteristics(id).types.has_subtype("Treasure"));
        }
        assert_eq!(branch.player(A).hand, g.player(A).hand);
        assert!(result
            .iter()
            .any(|e| matches!(e, Event::Sacrificed { card, player: A } if *card == vault)));
        assert_eq!(
            branch.obj(branch.obj(vault).moved_to.unwrap()).zone,
            Zone::Graveyard
        );
        assert!(
            branch.stack.is_empty() && matches!(branch.pending(), Decision::Priority { player: A })
        );
    }
}

// Chapter I needs a real hand to discard from. The bot may use a land
// and removal first, but must cast this exact Saga and finish its trigger.
pub(crate) fn check_ai(mut g: Game) {
    let vault = g.player(A).hand[0];
    assert_eq!(g.obj(vault).card.name, "Vault 21: House Gambit");
    let mut cast = false;
    for _ in 0..100 {
        let who = g.pending().player().expect("game over before Vault 21");
        let priority = g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. });
        if priority && g.stack.is_empty() && cast {
            let permanent = g.battlefield.iter().find(|&&id|
                g.obj(id).controller == A && g.obj(id).card.name == "Vault 21: House Gambit"
            ).expect("bot must resolve the Saga");
            assert_eq!(g.obj(*permanent).counters.get(&CounterKind::Named("LORE".into())), Some(&1));
            return;
        }
        let action = if priority && !g.stack.is_empty() {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        if priority && g.stack.is_empty() {
            assert_eq!(who, A);
            assert!(g.player(A).hand.contains(&vault));
            assert!(!matches!(action, Action::Pass), "AI passed before playing Vault 21");
        }
        if matches!(action, Action::Cast { card, .. } if card == vault) {
            assert_eq!(who, A);
            cast = true;
        }
        g.submit(who, action).unwrap();
    }
    panic!("Vault 21 AI did not finish");
}
