//! Combat declarations on the resolved client position, with illegal controls.
use super::*;

fn bodies(g: &Game) -> Vec<ObjectId> {
    let xs: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&x| g.obj(x).controller == B && g.obj(x).card.name == ROCK)
        .collect();
    assert_eq!(xs.len(), 3);
    xs
}

pub(super) fn blockers(g: &mut Game, attacker: ObjectId, rampage: bool) {
    assert_eq!(g.obj(attacker).controller, A);
    if rampage {
        turn(g)
    }
    attack(g, &[attacker]);
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareBlockers { player: B, .. })
    });
    let xs = bodies(g);
    let block = |n: usize| Action::DeclareBlockers {
        blocks: xs.iter().take(n).map(|&x| (x, attacker)).collect(),
    };
    assert!(g.clone().submit(B, block(0)).is_ok());
    if rampage {
        for n in [1, 2] {
            assert!(g.clone().submit(B, block(n)).is_err())
        }
        assert_eq!(stats(g, attacker), (2, 3));
        submit(g, block(3));
        settle(g);
        assert_eq!(stats(g, attacker), (6, 7));
        main(g, B);
        assert_eq!(g.player(B).life, 37);
        assert_eq!(count(g, &g.player(B).graveyard, ROCK), 3);
        assert_eq!(stats(g, attacker), (2, 3));
    } else {
        for n in [2, 3] {
            assert!(g.clone().submit(B, block(n)).is_err())
        }
        submit(g, block(1));
        main(g, B);
        assert_eq!(g.player(B).life, 40);
        assert_eq!(count(g, &g.player(B).graveyard, ROCK), 1);
        let shock = *g
            .player(B)
            .hand
            .iter()
            .find(|&&x| g.obj(x).card.name == "Shock")
            .unwrap();
        assert!(g
            .check_action(B, &Action::cast(shock, vec![Target::Object(attacker)]))
            .is_err());
        assert!(g
            .check_action(B, &Action::cast(shock, vec![Target::Object(xs[1])]))
            .is_ok());
    }
}

pub(super) fn duelist(g: &mut Game, id: ObjectId) {
    main(g, B);
    let xs = bodies(g);
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { player: B, .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: xs.iter().map(|&x| (x, Target::Player(A))).collect(),
        },
    );
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareBlockers { player: A, .. })
    });
    let block = |n: usize| Action::DeclareBlockers {
        blocks: xs.iter().take(n).map(|&x| (id, x)).collect(),
    };
    assert!(g.clone().submit(A, block(3)).is_err());
    submit(g, block(2));
    main(g, A);
    assert_eq!(g.player(A).life, 39);
    let grave = *g
        .player(A)
        .graveyard
        .iter()
        .find(|&&x| g.obj(x).moved_from == Some(id))
        .unwrap();
    let embalm = g
        .legal_actions_of_card(A, grave)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    let mut combat = g.clone();
    until(&mut combat, |h| {
        h.step != Step::Main1 && matches!(h.pending(), Decision::Priority { player: A })
    });
    assert!(combat.check_action(A, &embalm).is_err());
    submit(g, embalm);
    assert!(g
        .player(A)
        .exile
        .iter()
        .any(|&x| g.obj(x).moved_from == Some(grave)));
    assert_eq!(g.stack.len(), 1);
    settle(g);
    let body = find(g, "Trueheart Duelist");
    assert!(g.obj(body).token && g.obj(body).controller == A);
    assert_eq!(stats(g, body), (2, 2));
    assert_eq!(g.mana_value_of(body), 0);
    let def = &g.obj(body).def;
    assert_eq!(def.colors, vec![mtg_engine::mana::Color::W]);
    for kind in ["Zombie", "Human", "Warrior"] {
        assert!(def.types.has_subtype(kind))
    }
}
