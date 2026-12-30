//! Seat-by-seat expectations for the supplemental plan's simple boards.
//! The initial fixture has bears, Memnites, one Bone Saw and basic lands.
//! A spell hitting nobody is checked but receives no positive effect credit.
use super::*;

fn creatures(g: &Game, actor: PlayerId) -> i32 {
    g.battlefield
        .iter()
        .filter(|&&o| g.is_creature(o) && g.obj(o).controller == actor)
        .count() as i32
}

fn destroy(before: &Game, after: &Game, actor: PlayerId, sentence: &str) -> bool {
    let mut checked = false;
    for &id in &before.battlefield {
        let obj = before.obj(id);
        let name = obj.card.name.as_str();
        let creature = before.is_creature(id);
        let artifact = obj.card.types.has(CardType::Artifact);
        let land = obj.card.types.has(CardType::Land);
        let enemy = obj.controller != actor;
        let gone = match sentence {
            "all lands" => land,
            "all creatures and lands" => creature || land,
            "all artifacts, creatures, and lands" => artifact || creature || land,
            "all nonland permanents" => !land,
            "all nonland permanents your opponents control" => !land && enemy,
            "all creatures you don't control" => enemy && creature,
            "all artifacts" | "all artifacts and enchantments" => artifact,
            "all creatures" | "all nonwhite creatures" | "all nonenchantment creatures" => creature,
            "all nonartifact permanents" => !artifact,
            "all nonartifact creatures" => !artifact && creature,
            "all green creatures" => name == "Runeclaw Bear",
            "all Forests" => name == "Forest",
            "all Islands" => name == "Island",
            "all Plains" => name == "Plains",
            "all creatures with mana value 3 or less"
            | "each creature with mana value 3 or less" => {
                creature && matches!(name, "Runeclaw Bear" | "Memnite")
            }
            "each nonland artifact with mana value 4 or less" => {
                matches!(name, "Bone Saw" | "Memnite")
            }
            _ => return false,
        };
        assert_eq!(
            after.battlefield.contains(&id),
            !gone,
            "{sentence}, {name}, {:?}",
            obj.controller
        );
        if gone {
            moved(after, id, &after.player(obj.owner).graveyard);
            checked = true;
        }
    }
    checked
}

fn sweep(before: &Game, after: &Game, actor: PlayerId, amount: i32, scope: &str) -> bool {
    let enemy_only = scope.contains("opponent");
    let everyone = scope.contains("each player");
    let opponents = scope.starts_with("each opponent");
    let mut checked = false;
    for player in &before.players {
        let affected = everyone || (opponents && player.id != actor);
        assert_eq!(
            player.life - after.player(player.id).life,
            if affected { amount } else { 0 }
        );
        checked |= affected;
    }
    for &id in &before.battlefield {
        if !before.is_creature(id) {
            continue;
        }
        let obj = before.obj(id);
        let name = obj.card.name.as_str();
        assert!(
            matches!(name, "Runeclaw Bear" | "Memnite"),
            "unexpected creature {name}"
        );
        let affected = (!enemy_only || obj.controller != actor)
            && !(scope.contains("nonartifact") && name == "Memnite")
            && !scope.starts_with("each creature with ")
            && !scope.starts_with("each white and/or blue");
        damage(before, after, id, if affected { amount } else { 0 }, false);
        checked |= affected;
    }
    checked && amount > 0
}

fn life(
    before: &Game,
    after: &Game,
    actor: PlayerId,
    targets: &[Target],
    line: &str,
    x: i32,
) -> bool {
    let player = match targets {
        [Target::Player(p)] => Some(*p),
        _ => None,
    };
    let subject = line.strip_prefix("Domain — ").unwrap_or(line);
    let first = subject.split('.').next().unwrap();
    let current = before.player(actor);
    let mut loss = 0;
    let mut gain = 0;
    if let Some((who, rhs)) = first.split_once(" loses ") {
        if !matches!(
            who,
            "Each opponent" | "Each player" | "Target player" | "Target opponent"
        ) {
            return false;
        }
        loss = match rhs.split_whitespace().next().unwrap() {
            "X" if subject.contains("number of basic land types") => domain(before, actor),
            n => match n.parse::<i32>() {
                Ok(n) => n,
                Err(_) => return false,
            },
        };
        if first.contains("for each creature you control") {
            loss *= creatures(before, actor);
        }
        if subject.contains("You gain life equal to the life lost this way") {
            gain = loss * before.opponents(actor).len() as i32;
        } else if subject.contains("you gain ") || subject.contains("You gain ") {
            gain = loss;
        }
    } else if let Some(gained) = subject.strip_prefix("You gain ") {
        gain = match gained.split_whitespace().next().unwrap() {
            "X" if gained.starts_with("X plus 3") => x + 3,
            "X" => x,
            n => match n.parse::<i32>() {
                Ok(n) => n,
                Err(_) => return false,
            },
        };
        if gained.contains("for each creature you control") {
            gain *= creatures(before, actor);
        } else if gained.contains("for each card in your graveyard") {
            gain *= current.graveyard.len() as i32;
        } else if gained.contains("for each creature card in your graveyard") {
            gain *= current
                .graveyard
                .iter()
                .filter(|&&o| before.obj(o).card.types.has(CardType::Creature))
                .count() as i32;
        }
    } else {
        return false;
    }
    let mut changed = false;
    for p in &before.players {
        let lose = first.starts_with("Each player")
            || first.starts_with("Each opponent") && p.id != actor
            || first.starts_with("Target ") && Some(p.id) == player;
        let delta = (if p.id == actor { gain } else { 0 }) - (if lose { loss } else { 0 });
        assert_eq!(
            p.life + delta,
            after.player(p.id).life,
            "life of {:?}",
            p.id
        );
        changed |= delta != 0;
    }
    changed
}

fn cards(
    before: &Game,
    after: &Game,
    actor: PlayerId,
    targets: &[Target],
    line: &str,
    x: usize,
) -> bool {
    let target = match targets {
        [Target::Player(p)] => Some(*p),
        _ => None,
    };
    let draws = if let Some((_, count)) = line.split_once(" draws ") {
        if !line.starts_with("Target player draws ") && !line.starts_with("Each player draws ") {
            return false;
        }
        let n = count.split_whitespace().next().unwrap();
        if n == "X" {
            x
        } else {
            number(n).unwrap_or(0)
        }
    } else if line.starts_with("Draw X cards") {
        x
    } else if line.starts_with("Scry ") && line.contains("then draw ") {
        if line.contains("then draw two cards") {
            2
        } else {
            1
        }
    } else if line.starts_with("Search your library for a card") && line.contains("into your hand")
    {
        1
    } else {
        0
    };
    let mut checked = false;
    for p in &before.players {
        let id = p.id;
        let new = after.player(id);
        if draws > 0 {
            let pick = line.starts_with("Each player")
                || if line.starts_with("Target player") {
                    Some(id) == target
                } else {
                    id == actor
                };
            let expected = if pick { draws } else { 0 };
            assert_eq!(p.library.len(), new.library.len() + expected);
            assert_eq!(
                new.hand
                    .iter()
                    .filter(|&&now| p.library.iter().any(|&old| derived(after, now, old)))
                    .count(),
                expected
            );
            checked |= pick;
        }
        if line.starts_with("Each player discards ")
            || line.starts_with("Each opponent discards ")
            || line.starts_with("Discard your hand")
        {
            let eligible = if line.starts_with("Discard your hand") {
                id == actor
            } else if line.starts_with("Each opponent") {
                id != actor
            } else {
                true
            };
            let available = p.hand.len() - usize::from(id == actor);
            let n = if !eligible {
                0
            } else if line.contains("discards three") {
                available.min(3)
            } else if line.contains("discards two") {
                available.min(2)
            } else if line.contains("their hand") || line.contains("your hand") {
                available
            } else {
                continue;
            };
            let drawn = if !eligible {
                0
            } else if line.contains("draws seven") {
                7
            } else if line.contains("draw two") {
                2
            } else {
                0
            };
            assert_eq!(new.hand.len(), available - n + drawn);
            assert_eq!(
                new.graveyard.len(),
                p.graveyard.len() + n + usize::from(id == actor)
            );
            checked |= n > 0;
        }
    }
    checked
}

pub(super) fn verify(
    before: &Game,
    after: &Game,
    actor: PlayerId,
    targets: &[Target],
    rules: &str,
    x: i32,
) -> bool {
    let mut checked = false;
    for line in rules.split(r"\n") {
        if line.starts_with("Destroy all ") || line.starts_with("Destroy each ") {
            checked |= destroy(
                before,
                after,
                actor,
                line.strip_prefix("Destroy ")
                    .unwrap()
                    .split('.')
                    .next()
                    .unwrap(),
            );
        }
        if !rules.contains("additional cost") {
            checked |= life(before, after, actor, targets, line, x);
            checked |= cards(before, after, actor, targets, line, x as usize);
            if let Some((left, right)) = line.split_once(" damage to each ") {
                let Some((_, value)) = left.split_once(" deals ") else {
                    continue;
                };
                let n = if value == "X" {
                    if right.contains("number of creatures on the battlefield") {
                        before
                            .battlefield
                            .iter()
                            .filter(|&&id| before.is_creature(id))
                            .count() as i32
                    } else if right.contains("where X") {
                        continue;
                    } else {
                        x
                    }
                } else if let Ok(fixed) = value.parse::<i32>() {
                    fixed
                } else {
                    continue;
                };
                checked |= sweep(before, after, actor, n, &format!("each {right}"));
            }
        }
        if let [Target::Object(t)] = targets {
            if line.starts_with("Gain control of target creature")
                || line.starts_with("Untap target creature and gain control")
            {
                let obj = after.obj(*t);
                assert!(after.battlefield.contains(t) && !obj.tapped);
                assert_eq!(obj.controller, actor);
                assert_eq!(obj.owner, before.obj(*t).owner);
                assert!(after
                    .characteristics(*t)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, mtg_engine::card::Keyword::Haste)));
                checked = true;
            }
        }
        if let Some(create) = line
            .strip_prefix("Domain — ")
            .unwrap_or(line)
            .strip_prefix("Create ")
        {
            let count = if create.starts_with("X ")
                && !create.contains("where X")
                && !rules.contains("additional cost")
            {
                Some(x as usize)
            } else if create.contains("where X is the number of creatures on the battlefield") {
                Some(
                    before
                        .battlefield
                        .iter()
                        .filter(|&&o| before.is_creature(o))
                        .count(),
                )
            } else if create.contains("where X is your life total") {
                Some(before.player(actor).life as usize)
            } else if create.contains("for each basic land type among lands you control") {
                Some(domain(before, actor) as usize)
            } else if create.contains("for each creature you control") {
                Some(creatures(before, actor) as usize)
            } else if create.contains("for each Forest you control") {
                Some(lands(before, actor, "Forest"))
            } else if create.contains("for each creature card in your graveyard") {
                Some(
                    before
                        .player(actor)
                        .graveyard
                        .iter()
                        .filter(|&&o| before.obj(o).card.types.has(CardType::Creature))
                        .count(),
                )
            } else {
                None
            };
            if let Some(n) = count {
                let tokens = added_tokens(before, after, actor);
                assert_eq!(tokens.len(), n);
                let expected = if create.starts_with("X X/X ") {
                    Some((x, x))
                } else {
                    create.split_whitespace().find_map(pt)
                };
                if let Some((p, t)) = expected {
                    for o in tokens {
                        let view = after.card_view(o);
                        assert_eq!((view.power, view.toughness), (Some(p), Some(t)));
                    }
                }
                checked |= n > 0;
            }
        }
        let counters_all = line.starts_with("Put ")
            && line.contains("+1/+1 counter")
            && line.contains("on each creature you control.");
        let enemy = line.starts_with("Creatures your opponents control get ");
        if line.starts_with("All creatures get ") || enemy || counters_all {
            let delta = if counters_all {
                let n = number(line.split_whitespace().nth(1).unwrap()).unwrap() as i32;
                (n, n)
            } else if let Some(delta) = line.split_once(" get ").and_then(|(_, s)| pt(s)) {
                delta
            } else if line.starts_with("All creatures get +X/-X ") {
                (x, -x)
            } else {
                continue;
            };
            for &id in &before.battlefield {
                if before.is_creature(id) {
                    let ours = before.obj(id).controller == actor;
                    let applies = if counters_all { ours } else { !enemy || !ours };
                    if counters_all {
                        assert_eq!(
                            counters(after, id),
                            counters(before, id) + if ours { delta.0 } else { 0 }
                        );
                    }
                    pump(
                        before,
                        after,
                        id,
                        if applies { delta } else { (0, 0) },
                        false,
                    );
                    checked |= applies && delta != (0, 0);
                }
            }
        }
    }
    checked
}
