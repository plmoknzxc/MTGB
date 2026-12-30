//! Follow the alternate spell with an activation of the front permanent.
use super::*;

fn ability(t: &Test, id: ObjectId, target: Option<ObjectId>) -> Action {
    t.legal(id)
        .into_iter()
        .find(|a| {
            matches!(a, Action::Activate { choices, .. }
            if choices.targets.iter().flatten().copied().eq(target.map(O)))
        })
        .unwrap_or_else(|| panic!("{} activation targeting {target:?}", t.name(id)))
}

fn with_cost(t: &Test, id: ObjectId, target: Option<ObjectId>, cards: Vec<ObjectId>) -> Action {
    let mut action = ability(t, id, target);
    let Action::Activate { choices, .. } = &mut action else {
        unreachable!()
    };
    choices.discard.clear();
    choices.sacrifice.clear();
    choices.cost_picks = vec![cards];
    action
}

fn pay(t: &mut Test, id: ObjectId, target: Option<ObjectId>, cards: Vec<ObjectId>) {
    t.submit(with_cost(t, id, target, cards));
    assert_eq!(t.g.stack.len(), 1);
}

fn mana(t: &mut Test, id: ObjectId, expected: [u32; 6]) {
    assert_eq!(t.g.player(A).pool.total(), 0);
    t.mana(id);
    assert_eq!(t.g.player(A).pool.counts(), expected);
}

pub(crate) fn check(t: &mut Test, db: &mut mtg_engine::CardDb, n: &str, id: ObjectId) {
    match n {
        "Altar of Bhaal" => {
            let cost = t.find(A, BEAR);
            let target =
                *t.g.player(A)
                    .graveyard
                    .iter()
                    .find(|&&x| t.name(x) == MEM)
                    .unwrap();
            pay(t, id, Some(target), vec![cost]);
            t.tap(id, true);
            t.check(t.last(cost), Exile);
            t.check(target, Graveyard);
            t.until(ready);
            t.still(t.last(target));
            assert_eq!(t.g.obj(t.last(target)).controller, A);
        }
        "Bramble Familiar" | "Fae of Wishes" | "Merchant of the Vale" => {
            let familiar = n == "Bramble Familiar";
            if familiar {
                t.next();
                mana(&mut t.clone(), id, [0, 0, 0, 0, 1, 0]);
            }
            let count = if n == "Fae of Wishes" { 2 } else { 1 };
            let discard = t.g.player(A).hand[..count].to_vec();
            let top = *t.g.player(A).library.last().unwrap();
            let remaining = t.hand(A) - count;
            pay(t, id, None, discard.clone());
            for card in discard {
                t.check(t.last(card), Graveyard);
            }
            t.tap(id, familiar);
            assert_eq!(t.hand(A), remaining);
            t.until(ready);
            assert_eq!(t.hand(A), remaining + 1);
            if n == "Merchant of the Vale" {
                t.still(id);
                t.check(t.last(top), Hand);
            } else {
                t.check(t.last(id), Hand);
            }
        }
        "Giant Killer" => {
            t.next();
            let target = t.find(B, DRAKE);
            t.tap(target, false);
            t.submit(ability(t, id, Some(target)));
            t.tap(id, true);
            t.tap(target, false);
            t.until(ready);
            t.tap(target, true);
        }
        "Grabby Giant" | "Hollow Scavenger" => {
            let draw = n == "Grabby Giant";
            let token = t.tokens(if draw { "Treasure" } else { "Food" }, 1)[0];
            let invalid = with_cost(t, id, None, vec![t.find(A, BEAR)]);
            assert!(t.g.clone().submit(A, invalid).is_err());
            let top = *t.g.player(A).library.last().unwrap();
            let hand = t.hand(A);
            pay(t, id, None, vec![token]);
            assert!(!t.g.battlefield.contains(&token));
            assert_eq!(t.hand(A), hand);
            if !draw {
                t.pt(id, 3, 2);
            }
            t.until(ready);
            if draw {
                t.check(t.last(top), Hand);
                assert_eq!(t.hand(A), hand + 1);
            } else {
                t.pt(id, 5, 4);
                // Another Adventure supplies a fresh Food. The turn limit must
                // still apply even though both mana and the sacrifice are available.
                let copy = t.add(db, A, n, Hand);
                let adventure = t
                    .legal(copy)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { choices, .. } if choices.face.is_some()))
                    .unwrap();
                t.run(adventure);
                let food = t.tokens("Food", 1)[0];
                assert!(!t
                    .legal(id)
                    .iter()
                    .any(|a| matches!(a, Action::Activate { .. })));
                t.next();
                t.pt(id, 3, 2);
                pay(t, id, None, vec![food]);
                assert!(!t.g.battlefield.contains(&food));
                t.until(ready);
                t.pt(id, 5, 4);
            }
        }
        "James, Wandering Dad" => {
            t.next();
            mana(t, id, [0, 0, 0, 0, 0, 2]);
            assert!(t.g.player(A).pool.units().iter().all(|u| !u.is_free()));
            let clue = t.tokens("Clue", 2)[0];
            let top = *t.g.player(A).library.last().unwrap();
            t.act(clue);
            assert_eq!(t.g.player(A).pool.total(), 0);
            t.check(t.last(top), Hand);
        }
        "Jidoor, Aristocratic Capital"
        | "Lindblum, Industrial Regency"
        | "Midgar, City of Mako"
        | "Zanarkand, Ancient Metropolis" => {
            t.tap(id, true);
            t.next();
            let color = match n {
                "Jidoor, Aristocratic Capital" => 1,
                "Midgar, City of Mako" => 2,
                "Lindblum, Industrial Regency" => 3,
                _ => 4,
            };
            let mut expected = [0; 6];
            expected[color] = 1;
            mana(t, id, expected);
        }
        "Monster Manual" => {
            let creature =
                *t.g.player(A)
                    .hand
                    .iter()
                    .find(|&&x| t.g.is_creature(x))
                    .unwrap();
            let hand = t.hand(A);
            t.act(id);
            t.tap(id, true);
            assert_eq!(t.hand(A), hand - 1);
            t.still(t.last(creature));
        }
        "Oakhame Ranger" => {
            t.next();
            let ally = t.find(A, BEAR);
            let enemy = t.find(B, BAL);
            let tokens = t.tokens("Human", 2);
            t.act(id);
            t.tap(id, true);
            t.pt(id, 3, 3);
            t.pt(ally, 3, 3);
            for &token in &tokens {
                t.pt(token, 2, 2);
            }
            t.pt(enemy, 4, 4);
            t.phase(B, Step::Main1);
            t.pt(id, 2, 2);
            t.pt(ally, 2, 2);
            for token in tokens {
                t.pt(token, 1, 1);
            }
        }
        "Rosethorn Acolyte" => {
            t.next();
            let mut actual = Vec::new();
            for action in t.g.legal_mana_actions(A, &|x| x == id) {
                let mut branch = t.clone();
                branch.run(action);
                branch.tap(id, true);
                actual.push(branch.g.player(A).pool.counts());
            }
            actual.sort();
            assert_eq!(
                actual,
                [
                    [0, 0, 0, 0, 1, 0],
                    [0, 0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0, 0],
                    [0, 1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0, 0]
                ]
            );
        }
        "Stormshriek Feral" => {
            t.pt(id, 3, 3);
            t.act(id);
            t.pt(id, 4, 3);
            t.phase(B, Step::Main1);
            t.pt(id, 3, 3);
        }
        _ => {}
    }
}
