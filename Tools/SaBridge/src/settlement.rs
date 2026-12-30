//! Stateless campaign settlement. The host supplies a snapshot, keeps the save lock
//! and commits one validated result. No access to the profile or its filesystem.
use serde::{Deserialize, Serialize};
use std::io::{self, Read};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    id: String,
    winner: i32,
    life: i32,
    max_life: i32,
    node: String,
    traits: Vec<Trait>,
    carry: Vec<String>,
    survivors: Option<Vec<String>>,
    // Unique eligible candidates in original pool order. Preserve the host's seeded
    // System.Random stream so that loading an existing campaign does not reroll it.
    draws: Vec<i32>,
    mythic: Vec<bool>,
    offers_only: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trait {
    key: String,
    value: i32,
    charges: Option<i32>,
    used: bool,
}
#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    id: String,
    state: &'static str,
    gold: i32,
    echoes: i32,
    life: i32,
    removed: Vec<usize>,
    spent: Vec<usize>,
    keep: Vec<usize>,
    offers: Vec<usize>,
    picks: usize,
}

fn settle(r: Request) -> Result<Outcome, &'static str> {
    if r.id.is_empty() || r.max_life < 1 || r.draws.len() != r.mythic.len() {
        return Err("invalid settlement snapshot");
    }
    let mut out = Outcome {
        id: r.id,
        ..Outcome::default()
    };
    let mut healing = 0i32;
    let (mut memory, mut archive, mut revival) = (0, 0, None);
    for (i, t) in r.traits.iter().enumerate() {
        if !r.offers_only {
            if t.key == "RELIC_OF_WEALTH" {
                out.gold = 3;
            }
            if t.used {
                if t.charges.is_some_and(|n| n > 0) {
                    out.spent.push(i);
                }
                if matches!(t.charges, None | Some(1)) {
                    out.removed.push(i);
                    continue;
                }
            }
        }
        let value = t.value.max(0);
        match t.key.as_str() {
            "CONTINUUM_ENGINE" if revival.is_none() => revival = Some((i, value.max(5))),
            "RELIC_OF_REGENERATION" => healing = healing.saturating_add(5),
            "RESTORATION_CHAMBER" => healing = healing.saturating_add(value),
            "MEMORY_CACHE" => memory = value as usize,
            "TOLARIAN_ARCHIVE" => archive = value as usize,
            _ => (),
        }
    }
    if !r.offers_only {
        out.keep = r
            .carry
            .iter()
            .enumerate()
            .filter_map(|(i, name)| {
                r.survivors
                    .as_ref()
                    .is_none_or(|s| s.contains(name))
                    .then_some(i)
            })
            .collect();
        if r.winner != 1 {
            out.state = "lost";
            if let Some((i, life)) = revival {
                out.state = "revived";
                out.removed.push(i);
                out.life = life.min(r.max_life);
            }
            return Ok(out);
        }
        out.echoes = match r.node.as_str() {
            "BOSS" => 3,
            "ELITE" => 2,
            _ => 1,
        };
        out.gold += 10 * (1 + out.echoes);
        out.life = r.life.max(1).saturating_add(healing).min(r.max_life);
    }
    out.state = "reward";
    let mut order: Vec<usize> = (0..r.draws.len()).collect();
    order.sort_by_key(|&i| r.draws[i]);
    let size = 3 + memory.min(1);
    out.offers.extend(order.iter().take(size).copied());
    out.offers.extend(
        order
            .into_iter()
            .skip(size)
            .filter(|&i| r.mythic[i])
            .take(archive),
    );
    out.picks = (1 + memory).min(out.offers.len().max(1));
    Ok(out)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    io::stdin().take(4_194_305).read_to_end(&mut bytes)?;
    if bytes.len() > 4_194_304 {
        return Err("oversized settlement".into());
    }
    let result = settle(serde_json::from_slice(&bytes)?)?;
    serde_json::to_writer(io::stdout(), &result)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trial(winner: i32) -> Request {
        Request {
            id: "test".into(),
            winner,
            life: 9,
            max_life: 20,
            node: "BOSS".into(),
            traits: [
                "RELIC_OF_WEALTH",
                "RELIC_OF_REGENERATION",
                "CONTINUUM_ENGINE",
                "RESTORATION_CHAMBER",
                "MEMORY_CACHE",
                "TOLARIAN_ARCHIVE",
            ]
            .into_iter()
            .zip([0, 0, 10, 8, 1, 1])
            .map(|(k, value)| Trait {
                key: k.into(),
                value,
                used: false,
                charges: None,
            })
            .collect(),
            carry: vec!["a".into(), "b".into()],
            survivors: Some(vec!["b".into()]),
            draws: vec![35, 20, 40, 20, 10, 60],
            mythic: vec![false, true, true, false, false, true],
            offers_only: false,
        }
    }
    #[test]
    fn tiers_caps_and_stable_rewards() {
        for (node, gold, echo) in [("NORMAL", 23, 1), ("ELITE", 33, 2), ("BOSS", 43, 3)] {
            let mut r = trial(1);
            r.node = node.into();
            let v = settle(r).unwrap();
            assert_eq!(
                (v.state, v.life, v.gold, v.echoes, v.picks),
                ("reward", 20, gold, echo, 2)
            );
            assert_eq!(v.offers, [4, 1, 3, 0, 2]);
            assert_eq!(v.keep, [1]);
            assert!(v.removed.is_empty());
        }
    }
    #[test]
    fn revive_once_or_end() {
        let mut r = trial(2);
        r.max_life = 7;
        let v = settle(r).unwrap();
        assert_eq!((v.state, v.life, v.gold, v.echoes), ("revived", 7, 3, 0));
        assert_eq!(v.removed, [2]);
        assert!(v.offers.is_empty());
        let mut r = trial(2);
        r.traits.remove(2);
        r.survivors = None;
        let v = settle(r).unwrap();
        assert_eq!(v.state, "lost");
        assert_eq!(v.keep, [0, 1]);
    }
    #[test]
    fn consume_before_rewards() {
        let mut r = trial(1);
        r.traits[1].used = true;
        r.traits[1].charges = Some(1);
        r.traits[3].used = true;
        r.traits[3].charges = Some(2);
        let v = settle(r).unwrap();
        assert_eq!(v.life, 17);
        assert_eq!(v.removed, [1]);
        assert_eq!(v.spent, [1, 3]);
        let mut r = trial(1);
        r.offers_only = true;
        let v = settle(r).unwrap();
        assert_eq!((v.echoes, v.gold, v.life), (0, 0, 0));
        assert_eq!(v.offers, [4, 1, 3, 0, 2]);
    }
}
