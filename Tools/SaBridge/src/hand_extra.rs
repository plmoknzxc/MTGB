//! Independent postconditions for cards outside the per-card play fixtures.
//! Match bounded forms of printed Oracle text. Do not derive the expectation
//! from the engine's effect, selected target predicate or post-game state.
use mtg_engine::{
    card::{CardType, CounterKind},
    decision::AltCast,
    Action, Game, ObjectId, PlayerId, Target,
};
use std::{collections::HashMap, sync::LazyLock};

#[path = "hand_extra_area.rs"]
mod area;

static FRONTS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    mtgb_sa::CARDS
        .iter()
        .map(|p| (p.name, p.face_script(false)))
        .collect()
});

fn derived(g: &Game, mut current: ObjectId, old: ObjectId) -> bool {
    while let Some(prev) = g.obj(current).moved_from {
        if prev == old {
            return true;
        }
        current = prev;
    }
    false
}

fn moved(g: &Game, previous: ObjectId, zone: &[ObjectId]) {
    assert_eq!(
        zone.iter()
            .filter(|&&new| derived(g, new, previous))
            .count(),
        1,
        "expected one new object for {:?}",
        previous
    );
}

fn damage(before: &Game, after: &Game, id: ObjectId, n: i32, exile: bool) {
    let expected = before.obj(id).damage + n;
    if expected >= before.card_view(id).toughness.expect("creature") {
        let owner = after.player(before.obj(id).owner);
        moved(
            after,
            id,
            if exile {
                &owner.exile
            } else {
                &owner.graveyard
            },
        );
    } else {
        assert!(after.battlefield.contains(&id));
        assert_eq!(after.obj(id).damage, expected);
    }
}

fn pump(before: &Game, after: &Game, id: ObjectId, (power, toughness): (i32, i32), exile: bool) {
    let pt = before.card_view(id);
    let p = pt.power.unwrap() + power;
    let t = pt.toughness.unwrap() + toughness;
    if t <= before.obj(id).damage {
        let owner = after.player(before.obj(id).owner);
        moved(
            after,
            id,
            if exile {
                &owner.exile
            } else {
                &owner.graveyard
            },
        );
    } else {
        assert!(after.battlefield.contains(&id));
        let actual = after.card_view(id);
        assert_eq!((actual.power, actual.toughness), (Some(p), Some(t)));
    }
}

fn number(s: &str) -> Option<usize> {
    match s {
        "a" | "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "thirteen" => Some(13),
        _ => s.parse().ok(),
    }
}

fn pt(text: &str) -> Option<(i32, i32)> {
    let (p, t) = text.split_whitespace().next()?.split_once('/')?;
    Some((p.parse().ok()?, t.parse().ok()?))
}

fn added_tokens(before: &Game, after: &Game, for_player: PlayerId) -> Vec<ObjectId> {
    after
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = after.obj(id);
            o.token && o.controller == for_player && !before.battlefield.contains(&id)
        })
        .collect()
}

fn lands(g: &Game, actor: PlayerId, subtype: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&o| {
            g.obj(o).controller == actor && g.characteristics(o).types.has_subtype(subtype)
        })
        .count()
}

fn domain(g: &Game, actor: PlayerId) -> i32 {
    ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .into_iter()
        .filter(|ty| lands(g, actor, ty) > 0)
        .count() as i32
}

fn counters(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0)
}

fn counter(before: &Game, after: &Game, actor: PlayerId, rule: &str) -> bool {
    let [item] = before.stack.as_slice() else {
        return false;
    };
    let defender = item.controller;
    let source = item.source;
    let subject = before.obj(source).card.name.as_str();
    // The opposing fixture has ample floating mana. Check the payment and
    // resolution separately. catalog_counters tests the refusal branch too.
    if let Some((_, cost)) = rule.split_once("unless its controller pays {") {
        let tax: u32 = cost.split_once('}').unwrap().0.parse().unwrap();
        let pool = |g: &Game| g.player(defender).pool.counts().iter().sum::<u32>();
        assert_eq!(pool(before), pool(after) + tax);
        match subject {
            "Shock" => assert_eq!(after.player(actor).life, before.player(actor).life - 2),
            "Memnite" => moved(after, source, &after.battlefield),
            _ => panic!("unreviewed tax subject {subject}"),
        }
        return true;
    }
    if item.card.is_none() {
        if subject != "Prodigal Sorcerer" {
            return false;
        }
        assert_eq!(after.player(actor).life, before.player(actor).life);
        return true;
    }
    let owner = after.player(before.obj(source).owner);
    moved(
        after,
        source,
        if rule.contains("exile it") {
            &owner.exile
        } else {
            &owner.graveyard
        },
    );
    // Both a resolved and a countered instant usually end up in the graveyard.
    // Check that the live stack subject did not actually deal damage or draw.
    match subject {
        "Shock" | "Lava Spike" => {
            let paid_life = before.player(actor).life - after.player(actor).life;
            if rule.contains("pay 1 life and exile a blue card") {
                assert_eq!(
                    paid_life,
                    (after.player(actor).exile.len() - before.player(actor).exile.len()) as i32
                );
            } else {
                assert_eq!(paid_life, 0);
            }
        }
        "Divination" | "Opt" => {
            assert_eq!(before.player(defender).library.len(), owner.library.len())
        }
        _ => {}
    }
    if rule.contains("Treasure") || rule.contains("creature token") {
        let recipient = if rule.contains("Its controller creates") {
            defender
        } else {
            actor
        };
        let tokens = added_tokens(before, after, recipient);
        let count = if rule.contains("two Treasure") { 2 } else { 1 };
        assert_eq!(tokens.len(), count);
        for token in tokens {
            assert_eq!(after.is_creature(token), rule.contains("creature token"));
            if rule.contains("Treasure") {
                assert!(after.characteristics(token).types.has_subtype("Treasure"));
            }
        }
    }
    true
}

fn verify_object(
    before: &Game,
    after: &Game,
    actor: PlayerId,
    target: ObjectId,
    line: &str,
) -> bool {
    let owner = after.player(before.obj(target).owner);
    let exile = line.contains("exile it instead");
    let first = line.split('.').next().unwrap();
    if first.contains(" unless ") {
        return false;
    }
    if first.starts_with("Destroy ") && first.contains("target ") {
        moved(after, target, &owner.graveyard);
    } else if first.starts_with("Exile ") && first.contains("target ") {
        if first.contains(", then return") {
            moved(after, target, &after.battlefield);
            assert!(!after.battlefield.contains(&target));
        } else {
            moved(after, target, &owner.exile);
        }
    } else if first.starts_with("Return ") && first.contains("target ") && first.contains("hand") {
        moved(after, target, &owner.hand);
    } else if (first.starts_with("Return ") || first.starts_with("Put target "))
        && first.contains("target ")
        && first.contains("to the battlefield")
    {
        moved(after, target, &after.battlefield);
        assert!(after
            .battlefield
            .iter()
            .any(|&new| derived(after, new, target) && after.obj(new).controller == actor));
    } else if first.starts_with("Put target ") && first.contains("library") {
        let end = if first.contains("on top") {
            owner.library.last()
        } else if first.contains("bottom") {
            owner.library.first()
        } else {
            return false;
        };
        assert!(derived(after, *end.unwrap(), target));
    } else if (first.starts_with("Tap ") && first.contains("target "))
        || line.contains("Tap up to one target creature you don't control")
            && before.obj(target).controller != actor
    {
        assert!(after.battlefield.contains(&target) && after.obj(target).tapped);
        return !before.obj(target).tapped;
    } else if let Some((_, modifier)) = first.split_once(" gets ") {
        if !first.starts_with("Target ") || first.contains("for each") {
            return false;
        }
        let Some(delta) = pt(modifier) else {
            return false;
        };
        pump(before, after, target, delta, exile);
    } else if first.starts_with("Put ")
        && first.contains("+1/+1 counter")
        && first.contains("target creature")
    {
        let Some(n) = number(first.split_whitespace().nth(1).unwrap()) else {
            return false;
        };
        let prev = counters(before, target);
        let mut expected = prev + n as i32;
        if first.contains("then double the number of +1/+1 counters") {
            expected *= 2;
        }
        assert_eq!(counters(after, target), expected);
        pump(
            before,
            after,
            target,
            (expected - prev, expected - prev),
            false,
        );
    } else {
        return false;
    }
    true
}

pub(super) fn verify(
    before: &Game,
    after: &Game,
    id: ObjectId,
    actor: PlayerId,
    action: &Action,
) -> bool {
    let name = before.obj(id).card.name.as_str();
    let face = FRONTS[name];
    let field = |prefix: &str| {
        face.lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap_or("")
    };
    let rules = field("Oracle:");
    let types = field("Types:");
    let lines = || rules.split(r"\n");
    let entered = || {
        after
            .battlefield
            .iter()
            .copied()
            .find(|&new| derived(after, new, id))
            .expect("source never entered")
    };
    if matches!(action, Action::Activate { .. }) && rules.starts_with("Suspend ") {
        let new = entered();
        assert_eq!(after.obj(new).controller, actor);
        let mana = after.legal_mana_actions(actor, &|candidate| candidate == new);
        assert!(
            !mana.is_empty(),
            "suspended mana artifact cannot be activated"
        );
        let units = if rules.contains("Add three mana") {
            3
        } else if rules.contains("Add {C}{C}") {
            2
        } else if rules.contains("Add one mana") {
            1
        } else {
            panic!("unreviewed suspend result")
        };
        for act in mana {
            let mut branch = after.clone();
            branch.submit(actor, act).unwrap();
            let pool = |g: &Game| g.player(actor).pool.counts().iter().sum::<u32>();
            assert_eq!(pool(&branch), pool(after) + units);
            if rules.contains("Sacrifice this artifact") {
                moved(&branch, new, &branch.player(actor).graveyard);
            } else {
                assert!(branch.obj(new).tapped);
            }
        }
        return true;
    }
    let Action::Cast { choices, .. } = action else {
        return false;
    };
    let targets: Vec<_> = choices.targets.iter().flatten().copied().collect();
    if types.contains("Aura") && !choices.face_down {
        let [Target::Object(host)] = targets[..] else {
            return false;
        };
        // A lethal reduction moves both objects to their owners' graveyards
        // before priority returns. Calculate the reduction before resolution.
        let loss = match name {
            "Death's Approach" => before
                .player(before.obj(host).controller)
                .graveyard
                .iter()
                .filter(|&&o| before.obj(o).card.types.has(CardType::Creature))
                .count() as i32,
            "Exotic Curse" => domain(before, actor),
            "Kagemaro's Clutch" => before.player(actor).hand.len() as i32 - 1,
            "Patriarch's Desire" => {
                if before.player(actor).graveyard.len() >= 7 {
                    4
                } else {
                    2
                }
            }
            "Quag Sickness" => lands(before, actor, "Swamp") as i32,
            _ => 0,
        };
        if loss > 0 && before.card_view(host).toughness.unwrap() <= loss {
            moved(after, host, &after.player(before.obj(host).owner).graveyard);
            moved(after, id, &after.player(actor).graveyard);
            return true;
        }
        let aura = entered();
        assert_eq!(after.obj(aura).controller, actor);
        assert_eq!(after.obj(aura).attached_to, Some(host));
        return true;
    }
    if types.contains("Creature") {
        if choices.face_down {
            let view = after.card_view(entered());
            assert_eq!((view.power, view.toughness), (Some(2), Some(2)));
            return true;
        }
        let printed = if choices.alt == Some(AltCast::Prototype) {
            rules.split_once(" — ").unwrap().1
        } else {
            field("PT:")
        };
        let Some(base) = pt(printed) else {
            return false;
        };
        // Static modifiers and counters have their own triggered scenarios.
        if base.1 <= 0
            || rules.contains("counter")
            || rules.contains("gets ")
            || rules.contains(" get ")
            || rules.contains("enters")
            || rules.contains("Fabricate")
            || rules.contains("Modular")
            || rules.contains("Sunburst")
            || rules.contains("Riot")
            || rules.contains("Dash ")
            || rules.contains("Blitz ")
        {
            return false;
        }
        let creature = entered();
        assert_eq!(after.obj(creature).controller, actor);
        let view = after.card_view(creature);
        assert_eq!((view.power, view.toughness), (Some(base.0), Some(base.1)));
        return true;
    }
    if !types.contains("Instant") && !types.contains("Sorcery") {
        return false;
    }
    if name == "Bridgeworks Battle" {
        let Target::Object(ours) = targets[0] else {
            panic!("missing fighter")
        };
        assert_eq!(before.obj(ours).controller, actor);
        pump(before, after, ours, (2, 2), false);
        if let Some(&Target::Object(theirs)) = targets.get(1) {
            assert_ne!(before.obj(theirs).controller, actor);
            damage(
                before,
                after,
                theirs,
                before.card_view(ours).power.unwrap() + 2,
                false,
            );
            assert_eq!(
                after.obj(ours).damage,
                before.obj(ours).damage + before.card_view(theirs).power.unwrap()
            );
        }
        return true;
    }
    if matches!(name, "Reverberate" | "Twincast" | "Redirect") {
        // A live Shock targets the acting seat. The second target may be
        // another player or a creature. Compare damage across all seats.
        let [spell] = before.stack.as_slice() else {
            panic!("expected one live spell")
        };
        assert_eq!(before.obj(spell.source).card.name, "Shock");
        let mut total = 0;
        for player in &before.players {
            total += player.life - after.player(player.id).life;
        }
        for &creature in &before.battlefield {
            if !before.is_creature(creature) {
                continue;
            }
            if after.battlefield.contains(&creature) {
                total += after.obj(creature).damage - before.obj(creature).damage;
            } else {
                assert!(before.card_view(creature).toughness.unwrap() <= 2);
                moved(
                    after,
                    creature,
                    &after.player(before.obj(creature).owner).graveyard,
                );
                total += 2;
            }
        }
        if name == "Redirect" {
            assert_eq!(after.player(actor).life, before.player(actor).life);
            assert_eq!(total, 2);
        } else {
            assert!(after.player(actor).life <= before.player(actor).life - 2);
            assert_eq!(total, 4);
        }
        return true;
    }
    let mut checked = area::verify(before, after, actor, &targets, rules, choices.x as i32);
    for line in lines() {
        if line.starts_with("Counter target ") {
            checked |= counter(before, after, actor, rules);
        }
        if let Some(draw) = line.strip_prefix("Draw ") {
            let mut words = draw.split_whitespace();
            if let (Some(n), Some(unit)) = (words.next().and_then(number), words.next()) {
                if unit.starts_with("card") {
                    let old = before.player(actor);
                    let new = after.player(actor);
                    if let Some(surveil) = rules.strip_prefix("Surveil ") {
                        let top: usize = surveil.split_once('.').unwrap().0.parse().unwrap();
                        let milled = new
                            .graveyard
                            .iter()
                            .filter(|&&o| {
                                old.library
                                    .iter()
                                    .rev()
                                    .take(top)
                                    .any(|&prev| derived(after, o, prev))
                            })
                            .count();
                        assert_eq!(old.library.len(), new.library.len() + n + milled);
                        assert_eq!(new.hand.len() + 1, old.hand.len() + n);
                    } else {
                        assert_eq!(old.library.len(), new.library.len() + n);
                    }
                    checked = true;
                }
            }
        }
        if let Some(create) = line.strip_prefix("Create ") {
            if !line.contains("for each") && !line.contains("unless") && !line.contains("instead") {
                let mut words = create.split_whitespace();
                let expected = if create.contains("equal to the number of opponents you have") {
                    Some(before.opponents(actor).len())
                } else if create.contains("equal to two plus the number of cards named") {
                    Some(
                        2 + before
                            .player(actor)
                            .graveyard
                            .iter()
                            .filter(|&&o| before.obj(o).card.name == name)
                            .count(),
                    )
                } else {
                    words.next().and_then(number)
                };
                if let Some(n) = expected {
                    let tokens = added_tokens(before, after, actor);
                    assert_eq!(tokens.len(), n);
                    if let Some((p, t)) = words.find_map(pt) {
                        for token in tokens {
                            let view = after.card_view(token);
                            assert_eq!((view.power, view.toughness), (Some(p), Some(t)));
                        }
                    }
                    checked = true;
                }
            }
        }
        if let Some(modifier) = line.strip_prefix("Creatures you control get ").and_then(pt) {
            if !line.contains("for each") && !line.contains("instead") {
                for &obj in &before.battlefield {
                    if before.is_creature(obj) {
                        let own = before.obj(obj).controller == actor;
                        pump(
                            before,
                            after,
                            obj,
                            if own { modifier } else { (0, 0) },
                            false,
                        );
                        checked |= own;
                    }
                }
            }
        }
        if let [Target::Player(p)] = targets[..] {
            if let Some(how_many) = line
                .strip_prefix("Target player discards ")
                .or_else(|| line.strip_prefix("Target opponent discards "))
            {
                if let Some(n) = how_many.split_whitespace().next().and_then(number) {
                    if p != actor {
                        let n = n + usize::from(how_many.contains("then discards a card"));
                        let hand = before.player(p).hand.len();
                        assert_eq!(after.player(p).hand.len(), hand.saturating_sub(n));
                        assert_eq!(
                            after.player(p).graveyard.len(),
                            before.player(p).graveyard.len() + hand.min(n)
                        );
                        checked |= hand > 0;
                    }
                }
            }
        }
        if let Some((_, amount)) = line.split_once(" deals ") {
            let n = if amount.contains("the number of attacking creatures") {
                Some(before.combat.as_ref().unwrap().attackers.len() as i32)
            } else if amount.contains("the number of creatures you control") {
                Some(
                    before
                        .battlefield
                        .iter()
                        .filter(|&&o| before.is_creature(o) && before.obj(o).controller == actor)
                        .count() as i32,
                )
            } else if amount.contains("1 plus the number of basic land types") {
                Some(1 + domain(before, actor))
            } else if let Some((value, scope)) = amount.split_once(" damage to ") {
                if scope.starts_with("that creature's controller") {
                    if let [Target::Object(t)] = targets[..] {
                        let p = before.obj(t).controller;
                        assert_eq!(
                            before.player(p).life - after.player(p).life,
                            value.parse::<i32>().unwrap()
                        );
                        checked = true;
                    }
                    None
                } else if scope.starts_with("target ") || scope.starts_with("any target") {
                    value.parse::<i32>().ok()
                } else {
                    None
                }
            } else {
                None
            };
            if let (Some(n), [target]) = (n, targets.as_slice()) {
                if !line.contains("unless") {
                    match *target {
                        Target::Object(t) if before.is_creature(t) => {
                            damage(before, after, t, n, line.contains("exile it instead"));
                            checked = true;
                        }
                        Target::Player(p) if p != actor => {
                            assert_eq!(before.player(p).life - after.player(p).life, n);
                            checked = true;
                        }
                        _ => {}
                    }
                }
            }
        }
        for &target in &targets {
            if let Target::Object(t) = target {
                checked |= verify_object(before, after, actor, t, line);
            }
        }
    }
    checked
}
