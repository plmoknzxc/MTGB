//! SA's fast payer counts only the first colour of a fixed two-colour tap.
//! Try the same legal action after explicit mana activations on a copy. Keep
//! the engine-generated events and state together, never adjust pools by hand.
use crate::practice::bounce_source;
use mtg_engine::{Action, Decision, EngineError, Event, Game, PlayerId};

fn taps(events: &[Event], who: PlayerId) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::TappedForMana {player,..} if *player==who))
        .count()
}

fn colors(g: &Game, events: &[Event]) -> usize {
    events
        .iter()
        .find_map(|e| match e {
            Event::SpellCast { card, .. } => g.track.spent.get(card),
            _ => None,
        })
        .map_or(0, |s| s.colors[..5].iter().filter(|&&n| n > 0).count())
}

pub fn submit(g: &mut Game, who: PlayerId, action: Action) -> Result<Vec<Event>, EngineError> {
    if !matches!(action, Action::Cast { .. } | Action::Activate { .. })
        || !g.battlefield.iter().any(|&id| {
            let obj = g.obj(id);
            obj.controller == who
                && !obj.tapped
                && obj.def.types.has(mtg_engine::card::CardType::Land)
                && bounce_source(g, id)
        })
    {
        return g.submit(who, action);
    }
    let mut prefix = g.clone();
    let mut best = g.submit(who, action.clone())?;
    let mut limit = taps(&best, who);
    if limit < 2 {
        return Ok(best);
    }
    let mut prep = Vec::new();
    // Only reconsider the sources the original plan actually used. This also
    // preserves manual taps and avoids searching subsets of the battlefield.
    let sources: Vec<_> = best
        .iter()
        .filter_map(|event| match *event {
            Event::TappedForMana { card, player }
                if player == who && bounce_source(&prefix, card) =>
            {
                Some(card)
            }
            _ => None,
        })
        .collect();
    for id in sources {
        if prep.len() + 1 >= limit {
            break;
        }
        let actions = prefix.legal_mana_actions(who, &|s| s == id);
        let [tap] = actions.as_slice() else { continue };
        let Ok(events) = prefix.submit(who, tap.clone()) else {
            break;
        };
        if prefix.pending() != (Decision::Priority { player: who }) || taps(&events, who) != 1 {
            break;
        }
        prep.push(events);
        let mut trial = prefix.clone();
        let Ok(paid) = trial.submit(who, action.clone()) else {
            continue;
        };
        let used = prep.len() + taps(&paid, who);
        if used < limit
            && trial.player(who).life >= g.player(who).life
            && colors(&trial, &paid) >= colors(g, &best)
        {
            limit = used;
            *g = trial;
            best = prep.iter().flatten().cloned().chain(paid).collect();
        }
    }
    Ok(best)
}

#[test]
fn equip_with_a_dual_and_respect_prior_manual_taps() {
    let mut db = crate::practice::catalog_db(&[]);
    let a = PlayerId(0);
    let state = serde_json::from_value(serde_json::json!({"name":"equip","players":[
        {"battlefield":["Vulshok Morningstar","Memnite","Azorius Chancery","Boros Garrison"],"library":["Forest"]},
        {"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let initial = mtg_engine::scenario::build(&mut db, &state).unwrap();
    for manual in [false, true] {
        let mut g = initial.clone();
        let first = g.battlefield[2];
        if manual {
            let tap = g.legal_mana_actions(a, &|s| s == first)[0].clone();
            submit(&mut g, a, tap).unwrap();
        }
        let equip = g
            .legal_actions_of_card(a, g.battlefield[0])
            .into_iter()
            .find(|x| matches!(x, Action::Activate { .. }))
            .unwrap();
        let events = submit(&mut g, a, equip).unwrap();
        assert_eq!(taps(&events, a), usize::from(!manual));
        assert_eq!(
            g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
            1
        );
        assert_eq!(g.player(a).pool.counts(), [0; 6]);
        assert_eq!(g.stack.len(), 1);
    }
}

#[test]
fn dual_output_is_one_tap_and_does_not_spend_extra_sources() {
    use crate::practice::{catalog_db, CARDS};
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    for p in CARDS.iter().filter(|p| p.returns_land()) {
        for (spell, count, left) in [
            ("Sol Ring", 1, 1),
            ("Mind Stone", 1, 0),
            ("Gilded Sentinel", 2, 0),
        ] {
            let state = serde_json::from_value(serde_json::json!({"name":p.name,"players":[
                {"battlefield":vec![p.name;4],"hand":[spell],"library":["Forest"]},
                {"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
            let id = g.player(a).hand[0];
            let events = submit(&mut g, a, Action::cast(id, vec![])).unwrap();
            assert_eq!(taps(&events, a), count, "{} {spell}", p.name);
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
                count
            );
            assert_eq!(g.player(a).pool.counts().iter().sum::<u32>(), left);
            assert_eq!(g.stack.len(), 1);
        }
    }
}
