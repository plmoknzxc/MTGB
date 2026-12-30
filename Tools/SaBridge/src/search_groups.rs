//! Fetch, Dig and Play expose individually eligible cards. The active effect constrains
//! combinations within that pool, independently of the card's printed name.
use super::*;
use mtg_engine::campaign_objects::ObjEffect;
use mtg_engine::card::{
    effects::misc::{PickRule, TailEffect},
    Effect,
};

#[derive(Default)]
pub(super) struct SearchGroup {
    names: bool,
    values: bool,
    powers: bool,
    land_type: bool,
    color_pairs: bool,
    all_or_none: Option<usize>,
    mana_budget: Option<i32>,
    power_budget: Option<i32>,
    min_types: Option<i32>,
}

impl SearchGroup {
    pub(super) fn current(g: &Game) -> Option<Self> {
        let resolving = g.resolving.as_ref()?;
        let item = &resolving.item;
        let node = item.ability.as_ref()?.nodes.get(resolving.next)?;
        let Decision::PickCards { purpose, max, .. } = g.pending() else {
            return None;
        };
        let amount = |n| {
            g.eval_amount(n, item.source, item.controller, item.x, &item.ctx)
                .max(0)
        };
        let mut group = Self::default();
        // Play filters the candidates individually but validates their total
        // only on submission. Use the same resolving context (including X).
        if let (Purpose::CastCard, Effect::Obj(effect)) = (purpose, &node.effect) {
            let ObjEffect::Play(play) = effect.as_ref() else {
                return None;
            };
            group.mana_budget = Some(amount(play.total_mv.as_ref()?));
            return Some(group);
        }
        let Effect::Tail(tail) = &node.effect else {
            return None;
        };
        let rules = match (purpose, tail.as_ref()) {
            (Purpose::Search, TailEffect::Fetch(f)) => {
                group.names = f.different_names;
                &f.rules
            }
            (Purpose::Dig, TailEffect::Dig(d)) => {
                group.color_pairs = d.color_pairs;
                group.all_or_none = d.all_or_none.then_some(max);
                &d.rules
            }
            _ => return None,
        };
        if rules.is_empty() && !group.names && !group.color_pairs && group.all_or_none.is_none() {
            return None;
        }
        for rule in rules {
            match rule {
                PickRule::DifferentCmc => group.values = true,
                PickRule::DifferentPower => group.powers = true,
                PickRule::ShareLandType => group.land_type = true,
                PickRule::TotalCmcAtMost(n) => group.mana_budget = Some(amount(n)),
                PickRule::TotalPowerAtMost(n) => group.power_budget = Some(amount(n)),
                PickRule::TotalTypesAtLeast(n) => group.min_types = Some(amount(n)),
            }
        }
        Some(group)
    }

    pub(super) fn can_add(&self, g: &Game, picked: &[ObjectId], id: ObjectId) -> bool {
        if picked.iter().any(|&c| {
            c == id
                || self.names && g.obj(c).card.name == g.obj(id).card.name
                || self.values && g.mana_value_of(c) == g.mana_value_of(id)
                || self.powers && g.chars(c).power == g.chars(id).power
                || self.color_pairs
                    && g.chars(id)
                        .colors
                        .iter()
                        .all(|t| g.chars(c).colors.contains(t))
        }) {
            return false;
        }
        if self.land_type
            && !picked.is_empty()
            && !g
                .chars(id)
                .types
                .subtypes
                .iter()
                .any(|s| picked.iter().all(|&c| g.chars(c).types.has_subtype(s)))
        {
            return false;
        }
        let all = picked.iter().copied().chain(std::iter::once(id));
        if let Some(limit) = self.mana_budget {
            if all.clone().map(|c| g.mana_value_of(c) as i32).sum::<i32>() > limit {
                return false;
            }
        }
        if let Some(limit) = self.power_budget {
            if all
                .map(|c| g.chars(c).power.unwrap_or(0).max(0))
                .sum::<i32>()
                > limit
            {
                return false;
            }
        }
        true
    }

    // A partial selection may still reach a minimum or the full set. Only
    // apply these requirements when offering confirmation or submitting AI.
    pub(super) fn complete(&self, g: &Game, picked: &[ObjectId]) -> bool {
        if picked.is_empty() {
            return true;
        }
        if picked
            .iter()
            .enumerate()
            .any(|(i, &id)| !self.can_add(g, &picked[..i], id))
        {
            return false;
        }
        if self.all_or_none.is_some_and(|max| picked.len() != max) {
            return false;
        }
        if let Some(min) = self.min_types {
            let kinds: std::collections::BTreeSet<_> = picked
                .iter()
                .flat_map(|&c| g.chars(c).types.types.iter().copied())
                .collect();
            if (kinds.len() as i32) < min {
                return false;
            }
        }
        true
    }

    pub(super) fn choose(&self, g: &Game, options: Vec<ObjectId>, max: usize) -> Action {
        let mut cards = Vec::new();
        for id in options {
            if cards.len() == max {
                break;
            }
            if self.can_add(g, &cards, id) {
                cards.push(id);
            }
        }
        if !self.complete(g, &cards) {
            cards.clear();
        }
        Action::PickCards { cards }
    }
}

#[test]
fn cast_group_mana_budget_limits_menu_confirmation_and_bot() {
    use serde_json::json;
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Island"]}); seats];
        players[0] = json!({
            "hand":["Invoke Calamity"],
            "battlefield":["Mountain","Mountain","Mountain","Mountain","Mountain"],
            "graveyard":["Harmonize","Divination","Night's Whisper"],
            "library":["Island","Island","Island","Island","Island","Island","Island"]
        });
        let spec = serde_json::from_value(json!({
            "name":"total mana value of cast cards","players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        g.submit(a, Action::cast(g.player(a).hand[0], vec![]))
            .unwrap();
        for _ in 0..seats {
            g.submit(g.pending().player().unwrap(), Action::Pass)
                .unwrap();
        }
        let Decision::PickCards {
            purpose: Purpose::CastCard,
            options,
            ..
        } = g.pending()
        else {
            panic!("expected a multi-cast decision, got {:?}", g.pending());
        };
        let find = |mv| *options.iter().find(|&&c| g.mana_value_of(c) == mv).unwrap();
        let (four, three, two) = (find(4), find(3), find(2));
        let choices = |cards| {
            menu(
                &g,
                &Selection {
                    cards,
                    ..Default::default()
                },
                false,
            )
            .unwrap()
            .choices
        };
        for (first, excluded) in [(four, three), (three, four)] {
            let offered = choices(vec![first]);
            let toggle = |id| {
                offered
                    .iter()
                    .any(|c| matches!(c.answer, Answer::Toggle(t) if id == t))
            };
            assert!(toggle(first) && toggle(two) && !toggle(excluded));
            assert!(!choices(vec![first, excluded])
                .iter()
                .any(|c| matches!(c.answer, Answer::Submit(Action::PickCards { .. }))));
        }
        let ai = bot(&g, a);
        assert!(matches!(&ai, Action::PickCards { cards } if cards.len() == 2));
        g.clone().submit(a, ai).unwrap();
        let confirm = choices(vec![four, two])
            .into_iter()
            .find_map(|c| match c.answer {
                Answer::Submit(action @ Action::PickCards { .. }) => Some(action),
                _ => None,
            })
            .unwrap();
        g.submit(a, confirm).unwrap();
        assert_eq!(g.stack.len(), 2);
        for _ in 0..2 * seats {
            g.submit(g.pending().player().unwrap(), Action::Pass)
                .unwrap();
        }
        assert_eq!(g.player(a).hand.len(), 5);
        assert!(g.player(a).graveyard.contains(&three));
    }
}
