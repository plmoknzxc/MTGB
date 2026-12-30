//! Evaluate the exposed choices. Hidden library order is never a planning input.
use super::*;
use mtg_engine::card::CardType;

fn foe(g: &Game, who: PlayerId, other: PlayerId) -> bool {
    other != who && !g.same_team(who, other)
}

// The action list only contains the minimum X. Preserve that action as an
// alternative if producing more mana would cost too much life. Each additional
// pair can pay for one more enter-the-battlefield effect.
pub(super) fn expand(g: &Game, who: PlayerId, actions: &mut Vec<Action>) {
    for i in 0..actions.len() {
        let Action::Cast { card, choices } = &actions[i] else {
            continue;
        };
        if choices.x != 0 || g.obj(*card).card.name != "Bladecoil Serpent" {
            continue;
        }
        let (card, base) = (*card, choices.clone());
        let spare = g.player(who).library.len().saturating_sub(4);
        for pairs in 1..=spare.min(10) {
            let mut choices = base.clone();
            choices.x = 2 * pairs as u32;
            let cast = Action::Cast { card, choices };
            if g.check_action(who, &cast).is_err() {
                break;
            }
            actions.push(cast);
        }
    }
}

fn value(g: &Game, id: ObjectId) -> i32 {
    let power = g.card_view(id).power.unwrap_or(0).max(0);
    let mana = g.mana_value_of(id).min(12) as i32;
    1 + power + mana + 2 * i32::from(g.characteristics(id).types.has(CardType::Land))
}

// Each player can sacrifice their cheapest permanents. Never count a single
// artifact creature as two independent losses in the same sequence.
fn rite(g: &Game, who: PlayerId, mode: usize) -> i32 {
    use CardType::{Artifact, Creature, Land};
    let orders = [
        [Artifact, Creature, Land],
        [Artifact, Land, Creature],
        [Creature, Artifact, Land],
        [Creature, Land, Artifact],
        [Land, Artifact, Creature],
        [Land, Creature, Artifact],
    ];
    let Some(order) = orders.get(mode) else {
        return 0;
    };
    let mut swing = 0;
    for player in g.alive() {
        let mut board = g.permanents_of(player);
        board.sort_by_key(|&id| value(g, id));
        let sign = if foe(g, who, player) { 1 } else { -1 };
        for (i, &kind) in order.iter().enumerate() {
            for _ in 0..=i {
                let Some(at) = board
                    .iter()
                    .position(|&id| g.characteristics(id).types.has(kind))
                else {
                    break;
                };
                swing += sign * value(g, board.remove(at));
            }
        }
    }
    if swing > 0 {
        10 + swing.min(20)
    } else {
        0
    }
}

pub(super) fn score(g: &Game, who: PlayerId, a: &Action) -> Option<i32> {
    let Action::Cast { card, choices } = a else {
        return None;
    };
    let player = g.player(who);
    let name = g.obj(*card).card.name.as_str();
    let first = choices.targets.iter().flatten().next().copied();
    let host = || match first {
        Some(Target::Object(id))
            if g.obj(id).controller == who && g.obj(id).zone == Zone::Battlefield =>
        {
            Some(id)
        }
        _ => None,
    };
    let opponent = || match first {
        Some(Target::Player(id)) if foe(g, who, id) => Some(id),
        _ => None,
    };
    Some(match name {
        "Archival Whorl" => {
            let available =
                player.hand.len().saturating_sub(1) + player.graveyard.len() + player.library.len();
            if available >= 8 && player.hand.len() <= 6 && choices.gift_to.is_none() {
                12
            } else {
                0
            }
        }
        "Bladecoil Serpent" => {
            // Budget for the worst case: every pair of mana spent was blue.
            let pairs = 3 + choices.x as usize / 2;
            if player.library.len() > pairs {
                10 + pairs as i32
            } else {
                0
            }
        }
        "Brazen Bluff" | "Increasing Vengeance" | "Choreographed Sparks" => {
            let mut total = 0;
            for t in choices.targets.iter().flatten() {
                let Target::Object(id) = *t else {
                    return Some(0);
                };
                let Some(index) = g.stack_index_of(id) else {
                    return Some(0);
                };
                let caster = g.stack[index].controller;
                if name == "Brazen Bluff" {
                    if !foe(g, who, caster) {
                        return Some(0);
                    }
                } else if caster != who {
                    return Some(0);
                }
                total += 10;
            }
            total
        }
        "Blaze of Glory" => host().map_or(0, |id| {
            let defending = g
                .combat
                .iter()
                .flat_map(|c| &c.attackers)
                .any(|&(_, t)| t == Target::Player(who));
            if defending && !g.obj(id).tapped {
                6 + g.card_view(id).toughness.unwrap_or(0)
            } else {
                0
            }
        }),
        "Caribou Range" | "Crackling Emergence" | "Harmonious Emergence" => {
            host().map_or(0, |id| {
                if g.characteristics(id).types.has(CardType::Land) {
                    6 + i32::from(!g.obj(id).tapped) + i32::from(!g.is_creature(id))
                } else {
                    0
                }
            })
        }
        "Breath of Fury"
        | "Cloak of Confusion"
        | "Cocoon"
        | "Craving of Yeenoghu"
        | "Moonlit Meditation"
        | "Saving Grace"
        | "With Great Power . . ."
        | "Elspeth's Talent"
        | "Liliana's Talent"
        | "Rowan's Talent"
        | "Teferi's Talent"
        | "Vivien's Talent" => host().map_or(0, |id| {
            let view = g.card_view(id);
            let power = view.power.unwrap_or(0).clamp(0, 8);
            match name {
                "Breath of Fury"
                    if !g
                        .battlefield
                        .iter()
                        .any(|&x| x != id && g.obj(x).controller == who && g.is_creature(x)) =>
                {
                    0
                }
                "Cocoon" | "Breath of Fury" | "Cloak of Confusion" => 10 - power,
                "Saving Grace" => 7 + view.toughness.unwrap_or(0).max(0),
                _ => 6 + power,
            }
        }),
        "Glyph of Reincarnation" => {
            if host().is_none() {
                return Some(0);
            }
            // Evaluate the tracked block history via the ordinary rules path.
            // A legal Wall that blocked nobody should not consume our spell.
            after_top_resolves(g, Some((who, a))).map_or(0, |next| {
                let removed = g
                    .battlefield
                    .iter()
                    .filter(|&&id| {
                        foe(g, who, g.obj(id).controller)
                            && g.is_creature(id)
                            && !next.battlefield.contains(&id)
                    })
                    .count();
                9 * removed as i32
            })
        }
        "Rewrite Regrets" => match first {
            Some(Target::Object(id))
                if g.obj(id).owner == who && g.obj(id).zone == Zone::Graveyard =>
            {
                7 + g.mana_value_of(id).min(6) as i32
            }
            _ => 0,
        },
        "Champion of the Weird" => {
            let cost = choices
                .cost_picks
                .iter()
                .flatten()
                .map(|&id| g.mana_value_of(id))
                .sum::<u32>();
            if player.life > 2 {
                15 - cost.min(15) as i32
            } else {
                0
            }
        }
        "Unwilling Vessel" => {
            // Let the next enchantment trigger eerie, not the reverse.
            if player
                .hand
                .iter()
                .any(|&id| id != *card && g.obj(id).def.types.has(CardType::Enchantment))
            {
                14
            } else {
                10
            }
        }
        "Grenzo's Rebuttal" => {
            let mut ours = 0;
            let mut theirs = 0;
            for &id in &g.battlefield {
                if !g.is_creature(id) {
                    continue;
                }
                let power = g.card_view(id).power.unwrap_or(0);
                if foe(g, who, g.obj(id).controller) {
                    theirs = theirs.max(power)
                } else {
                    ours = ours.max(power)
                }
            }
            // We add a 4/4 before the opponents can choose a victim.
            let gain = theirs + 4 - ours.max(4);
            if gain > 0 {
                14 + gain
            } else {
                0
            }
        }
        "Rite of Ruin" => choices
            .modes
            .first()
            .map_or(0, |&m| rite(g, who, m as usize)),
        "Glyph of Delusion" | "Hulk's Thunderclap" => {
            let mut targets = choices.targets.iter().flatten().copied();
            let (Some(Target::Object(ours)), Some(Target::Object(victim))) =
                (targets.next(), targets.next())
            else {
                return Some(0);
            };
            if g.obj(ours).controller != who || !foe(g, who, g.obj(victim).controller) {
                return Some(0);
            }
            let power = g.card_view(victim).power.unwrap_or(0).max(0);
            if name == "Glyph of Delusion" {
                return Some(if power > 0 { 5 + power } else { 0 });
            }
            let damage = g.card_view(ours).power.unwrap_or(0);
            let kill = g
                .card_view(victim)
                .toughness
                .is_some_and(|t| t - g.obj(victim).damage <= damage);
            let extra = match targets.next() {
                Some(Target::Object(id)) if foe(g, who, g.obj(id).controller) => 6,
                Some(_) => return Some(0),
                None => 0,
            };
            extra
                + if kill {
                    10 + power
                } else {
                    i32::from(damage > 0)
                }
        }
        "Profane Transfusion" => {
            let mut targets = choices.targets.iter().flatten().copied();
            let (Some(Target::Player(x)), Some(Target::Player(y))) =
                (targets.next(), targets.next())
            else {
                return Some(0);
            };
            let gain = g.player(y).life - g.player(x).life;
            if (!foe(g, who, x) && gain < 0) || (!foe(g, who, y) && gain > 0) {
                0
            } else {
                gain.abs().min(40) * 2
            }
        }
        "Return the Favor" => choices
            .targets
            .iter()
            .flatten()
            .map(|t| match *t {
                Target::Object(id) if g.stack_index_of(id).is_some() => 8,
                _ => 0,
            })
            .sum(),
        "Sazacap's Brew" => {
            if first != Some(Target::Player(who)) || player.library.len() < 3 {
                0
            } else if choices.gift_to.is_none() {
                8
            } else {
                6
            }
        }
        "Sinister Waltz" => choices
            .targets
            .iter()
            .flatten()
            .map(|t| match *t {
                Target::Object(id)
                    if g.obj(id).owner == who && g.obj(id).zone == Zone::Graveyard =>
                {
                    2 + g.mana_value_of(id).min(10) as i32
                }
                _ => 0,
            })
            .sum(),
        "Spectral Shift" => match first {
            Some(Target::Object(id))
                if choices.modes == [1]
                    && g.obj(id).zone == Zone::Battlefield
                    && foe(g, who, g.obj(id).controller)
                    && g.card_view(id)
                        .keywords
                        .iter()
                        .any(|k| matches!(k, mtg_engine::card::Keyword::Protection(_))) =>
            {
                6
            }
            _ => 0,
        },
        "Stolen Uniform" | "Sudden Substitution" => {
            let mut targets = choices.targets.iter().flatten().copied();
            let (Some(Target::Object(item)), Some(Target::Object(unit))) =
                (targets.next(), targets.next())
            else {
                return Some(0);
            };
            let holder = g
                .stack_index_of(item)
                .map_or(g.obj(item).controller, |i| g.stack[i].controller);
            let power = g.card_view(unit).power.unwrap_or(0).clamp(0, 10);
            if foe(g, who, holder) && g.obj(unit).controller == who {
                if name == "Stolen Uniform" {
                    8 + power
                } else {
                    12 - power
                }
            } else if name == "Sudden Substitution"
                && holder == who
                && foe(g, who, g.obj(unit).controller)
            {
                3 + power
            } else {
                0
            }
        }
        "Volcanic Offering" => choices
            .targets
            .iter()
            .flatten()
            .map(|t| match *t {
                Target::Object(id) if foe(g, who, g.obj(id).controller) => value(g, id),
                _ => -40,
            })
            .sum(),
        "Game of Chaos" => {
            if player.life > 1 && opponent().is_some() {
                5
            } else {
                0
            }
        }
        "Trade Secrets" => opponent().map_or(0, |p| {
            if g.player(p).library.len() < 2 {
                1000
            } else if player.library.len() > 4 {
                8
            } else {
                0
            }
        }),
        "Rousing Refrain" => opponent().map_or(0, |p| {
            let count = g.player(p).hand.len();
            if count > 0 {
                4 + count.min(10) as i32
            } else {
                0
            }
        }),
        // Unlike a plain ritual this replaces itself, even without a second spell.
        "Summitfest Closing Ceremony" => {
            if player.library.len() > 1 && g.stack.is_empty() {
                5
            } else {
                0
            }
        }
        _ => return None,
    })
}

fn choose_types(g: &Game, who: PlayerId, options: &[ObjectId], max: usize) -> Vec<ObjectId> {
    let mut cards = Vec::new();
    for kind in [CardType::Artifact, CardType::Creature, CardType::Land] {
        if cards.len() == max {
            break;
        }
        if let Some(id) = options
            .iter()
            .copied()
            .filter(|&id| !cards.contains(&id) && g.characteristics(id).types.has(kind))
            .max_by_key(|&id| {
                let v = value(g, id);
                if foe(g, who, g.obj(id).controller) {
                    v
                } else {
                    -v
                }
            })
        {
            cards.push(id)
        }
    }
    cards
}

pub(super) fn decision(g: &Game, who: PlayerId, pending: &Decision) -> Option<Action> {
    match pending {
        Decision::PickOptions {
            source: Some(id),
            purpose: Purpose::TextFrom,
            options,
            ..
        } if g.obj(*id).card.name == "Spectral Shift" => {
            let targets = &g.resolving.as_ref()?.item.targets;
            let index=options.iter().position(|o| {
                let Opt::Color(c)=o else {return false};
                targets.iter().flatten().any(|t|matches!(t,Target::Object(k)
                    if g.obj(*k).zone==Zone::Battlefield &&
                        g.card_view(*k).keywords.contains(&mtg_engine::card::Keyword::Protection(*c))))
            })?;
            Some(Action::PickOptions { picks: vec![index] })
        }
        Decision::PickTargets {
            source: Some(id),
            purpose: Purpose::NewTargets,
            options,
            min: 1,
            max: 1,
            ..
        } if g.resolving.as_ref().is_some_and(|r| {
            matches!(
                g.obj(r.item.source).card.name.as_str(),
                "Sudden Substitution"
                    | "Return the Favor"
                    | "Increasing Vengeance"
                    | "Choreographed Sparks"
            )
        }) =>
        {
            let name = g.obj(*id).card.name.as_str();
            let i = CARDS.binary_search_by_key(&name, |p| p.name).ok()?;
            if !CARDS[i].script.contains("A:SP$ DealDamage ") {
                return None;
            }
            let target = options
                .iter()
                .copied()
                .filter(|t| match *t {
                    Target::Player(p) => foe(g, who, p),
                    Target::Object(k) => foe(g, who, g.obj(k).controller),
                })
                .max_by_key(|t| match *t {
                    Target::Player(p) => {
                        if g.player(p).life <= 2 {
                            1000
                        } else {
                            1
                        }
                    }
                    Target::Object(k) => value(g, k),
                })?;
            Some(Action::PickTargets {
                targets: vec![target],
            })
        }
        Decision::PickTargets {
            source: Some(id),
            purpose: Purpose::TargetsForOther,
            options,
            min: 1,
            max: 1,
            ..
        } if g.obj(*id).card.name == "Volcanic Offering" => {
            let target = options.iter().copied().max_by_key(|&t| match t {
                Target::Object(k) if foe(g, who, g.obj(k).controller) => value(g, k),
                Target::Object(k) => -value(g, k),
                _ => i32::MIN,
            })?;
            Some(Action::PickTargets {
                targets: vec![target],
            })
        }
        Decision::PickOptions {
            source: Some(id),
            purpose,
            options,
            ..
        } if options.as_slice() == [Opt::Yes, Opt::No] => {
            let accept = match (g.obj(*id).card.name.as_str(), purpose) {
                // The first exchange has already happened. Don't pay again,
                // gamble away the gain, or grant another four cards for two.
                ("Trade Secrets" | "Game of Chaos" | "Forbidden Ritual", Purpose::Optional) => {
                    false
                }
                ("Dance with Calamity", Purpose::Optional) => {
                    // Only count cards this spell has actually exiled. Stop
                    // before the library runs out, leaving room for a costly hit.
                    let mut count = 0;
                    let mut total = 0;
                    for t in g.mem.objs.get(id).into_iter().flat_map(|e| &e.remembered) {
                        if let Target::Object(card) = *t {
                            if g.obj(card).zone == Zone::Exile {
                                total += g.mana_value_of(card);
                                count += 1;
                            }
                        }
                    }
                    count < 5 && total < 8 && g.player(who).library.len() > 1
                }
                ("Lim-Dûl's Vault", Purpose::PayCost) => {
                    // Inspect only the five cards revealed to this player.
                    // Keep a usable spell or a needed land. Never pay life to
                    // circle the library when there isn't another full group.
                    let mana = g
                        .permanents_of(who)
                        .iter()
                        .filter(|&&c| g.characteristics(c).types.has(CardType::Land))
                        .count();
                    let group = &g.mem.objs.get(id)?.remembered;
                    let usable = group.iter().any(|t| match *t {
                        Target::Object(k) if g.obj(k).def.types.has(CardType::Land) => mana < 4,
                        Target::Object(k) => g.mana_value_of(k) as usize <= mana + 1,
                        _ => false,
                    });
                    !usable
                        && group.len() == 5
                        && g.player(who).library.len() >= 10
                        && g.player(who).life > 16
                }
                _ => return None,
            };
            Some(Action::yes(accept))
        }
        Decision::PickNumber {
            source: Some(id),
            purpose: Purpose::ChooseNumber,
            min,
            max,
            ..
        } if g.obj(*id).card.name == "Trade Secrets" => {
            let room = g.player(who).library.len().saturating_sub(1) as i32;
            Some(Action::PickNumber {
                n: room.clamp(*min, *max),
            })
        }
        Decision::PickCards {
            source: Some(id),
            purpose,
            options,
            min,
            max,
            ..
        } => {
            let cards = match (g.obj(*id).card.name.as_str(), purpose) {
                ("Realms Uncharted", Purpose::Search) => {
                    let mut seen = std::collections::BTreeSet::new();
                    let mut lands = options.clone();
                    lands.sort_by_key(|&k| std::cmp::Reverse(g.obj(k).def.types.subtypes.len()));
                    lands
                        .into_iter()
                        .filter(|&k| seen.insert(&g.obj(k).card.name))
                        .take(*max)
                        .collect()
                }
                ("Grenzo's Rebuttal", Purpose::ChooseCard) => choose_types(g, who, options, *max),
                ("Rite of Ruin" | "Forbidden Ritual", Purpose::Sacrifice) => {
                    let mut sacrifices = options.clone();
                    sacrifices.sort_by_key(|&k| value(g, k));
                    sacrifices.truncate(*min);
                    sacrifices
                }
                ("Dance with Calamity", Purpose::CastCard) => options
                    .iter()
                    .copied()
                    .filter(|&k| {
                        let types = &g.obj(k).def.types;
                        types.has(CardType::Creature)
                            || types.has(CardType::Artifact)
                            || types.has(CardType::Planeswalker)
                    })
                    .take(*max)
                    .collect(),
                _ => return None,
            };
            (cards.len() >= *min).then_some(Action::PickCards { cards })
        }
        _ => None,
    }
}
