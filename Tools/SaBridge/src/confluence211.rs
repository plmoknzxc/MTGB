//! Modal spell copies offered while Mysterious Confluence is resolving.
//! The engine exposes three repeated slots for each mode. Group them by
//! effect on the client while retaining the original option indices.
use super::*;

fn labels(name: &str) -> Option<[&'static str; 3]> {
    Some(match name {
        "Righteous Confluence" => ["派出一个2/2警戒骑士", "放逐目标结界", "获得5点生命"],
        "Mystic Confluence" => [
            "反击目标咒语，除非其操控者支付{3}",
            "将目标生物移回手上",
            "抓一张牌",
        ],
        "Wretched Confluence" => [
            "目标牌手抓一张牌并失去1点生命",
            "目标生物本回合得-2/-2",
            "将你坟墓场的目标生物牌移回手上",
        ],
        "Fiery Confluence" => [
            "对所有生物各造成1点伤害",
            "对每位对手各造成2点伤害",
            "消灭目标神器",
        ],
        "Verdant Confluence" => [
            "在目标生物上放置两个+1/+1指示物",
            "将你坟墓场的目标永久物牌移回手上",
            "搜寻基本地并横置放进战场",
        ],
        "Brokers Confluence" => ["增殖", "目标生物跃离", "反击目标起动式或触发式异能"],
        "Cabaretti Confluence" => [
            "复制你操控的目标生物，具敏捷，结束步骤牺牲",
            "放逐目标神器或结界",
            "目标牌手的生物本回合得+1/+1和先攻",
        ],
        "Maestros Confluence" => [
            "将你坟墓场的目标单色瞬间或法术牌移回手上",
            "目标生物本回合得-3/-3",
            "煽惑目标牌手操控的所有生物",
        ],
        "Obscura Confluence" => [
            "目标生物本回合失去异能且成为1/1",
            "目标生物筹谋",
            "目标牌手将一张生物牌从其坟墓场移回手上",
        ],
        "Riveteers Confluence" => [
            "抓一张牌并失去1点生命",
            "对你不操控的生物和鹏洛客各造成1点伤害",
            "可将手牌或坟墓场的一张地牌横置放进战场",
        ],
        _ => return None,
    })
}

fn action(options: &[Opt], counts: &[i32]) -> Action {
    let mut picks = Vec::new();
    for (i, &count) in counts.iter().enumerate() {
        picks.extend(
            options
                .iter()
                .enumerate()
                .filter_map(|(j, option)| (*option == Opt::Mode(i)).then_some(j))
                .take(count as usize),
        );
    }
    Action::PickOptions { picks }
}

// The engine's in-resolution modal prompt includes even modes with no
// legal targets. Probe each independently on a fork: all ten spells allow
// repeated modes and different slots may share the same target.
fn legal(g: &Game, player: PlayerId, id: ObjectId, options: &[Opt], i: usize) -> Option<Action> {
    let mut counts = [0; 3];
    counts[i] = 3;
    let a = action(options, &counts);
    let mut probe = g.clone();
    probe.submit(player, a.clone()).ok()?;
    let choosing = matches!(probe.pending(),Decision::PickTargets{purpose:Purpose::CastTargets,source:Some(src),..} if src==id);
    let cast = probe.stack.iter().any(|s| {
        s.controller == player && s.card.is_some_and(|c| probe.obj(c).moved_from == Some(id))
    });
    (choosing || cast).then_some(a)
}

pub(super) fn fill(g: &Game, sel: &Selection, m: &mut Menu) -> Result<bool, String> {
    if let Decision::PickOptions {
        source: Some(id),
        purpose: Purpose::Optional,
        options,
        ..
    } = g.pending()
    {
        if g.obj(id).card.name == "Riveteers Confluence" && options == [Opt::Yes, Opt::No] {
            m.kind = "dialog";
            m.message = "要从手上或坟墓场中将一张地牌横置放进战场吗？".into();
            m.push("yes", "选择地牌", Answer::Submit(Action::yes(true)));
            m.push("no", "跳过", Answer::Submit(Action::yes(false)));
            return Ok(true);
        }
    }
    let Decision::PickOptions {
        player,
        source: Some(id),
        purpose: Purpose::CastMode,
        options,
        min: 3,
        max: 3,
    } = g.pending()
    else {
        return Ok(false);
    };
    let Some(text) = labels(&g.obj(id).card.name) else {
        return Ok(false);
    };
    if (0..3).any(|i| options.iter().filter(|o| **o == Opt::Mode(i)).count() != 3)
        || options.len() != 9
    {
        return Err("汇流模式选项数量异常".into());
    }
    let counts = sel.amounts.as_deref().unwrap_or(&[0; 3]);
    if counts.len() != 3
        || counts.iter().any(|&c| !(0..=3).contains(&c))
        || counts.iter().sum::<i32>() > 3
    {
        return Err("汇流模式选择无效".into());
    }
    let n = counts.iter().sum::<i32>();
    m.kind = "dialog";
    m.message = format!("{} · 选择三项，可重复（已选 {n}/3）", object_name(g, id));
    for (i, label) in text.iter().enumerate() {
        if n == 3 || legal(g, player, id, &options, i).is_none() {
            continue;
        }
        let mut next = counts.to_vec();
        next[i] += 1;
        let label = if counts[i] == 0 {
            label.to_string()
        } else {
            format!("{} × {}", label, counts[i])
        };
        m.push(format!("choice:{i}"), label, Answer::SetAmounts(next));
    }
    if n == 3 {
        let summary = text
            .iter()
            .zip(counts)
            .filter(|(_, c)| **c != 0)
            .map(|(label, c)| format!("{label} × {c}"))
            .collect::<Vec<_>>()
            .join("\n");
        m.message = format!("{}\n{summary}", object_name(g, id));
        m.push("ok", "确认施放", Answer::Submit(action(&options, counts)));
    }
    if n > 0 {
        m.push("reset-amount", "重新选择", Answer::SetAmounts(vec![0; 3]));
    }
    if m.choices.is_empty() {
        // A spell with no legal mode is not cast. The engine consumes the
        // impossible choice, leaves the original spell resolving, then
        // removes the uncast copy as a state-based action.
        m.message = "没有可选的合法目标，无法施放复制品。".into();
        m.push("ok", "继续", Answer::Submit(action(&options, &[3, 0, 0])));
    }
    Ok(true)
}

pub(super) fn bot(g: &Game) -> Option<Action> {
    let Decision::PickOptions {
        player,
        source: Some(id),
        purpose: Purpose::CastMode,
        options,
        min: 3,
        max: 3,
    } = g.pending()
    else {
        return None;
    };
    let n = g.obj(id).card.name.as_str();
    labels(n)?;
    let preferred = match n {
        "Righteous Confluence" | "Mystic Confluence" | "Cabaretti Confluence" => 2,
        "Maestros Confluence" | "Fiery Confluence" | "Brokers Confluence" => 1,
        _ => 0,
    };
    [preferred, 0, 1, 2]
        .into_iter()
        .find_map(|i| legal(g, player, id, &options, i))
}

#[test]
fn modes_group_repeat_reset_and_confirm() {
    use std::{collections::BTreeSet, sync::Arc};
    let mut db = mtgb_sa::catalog_db(&[]);
    let library = Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[])));
    let fixture: serde_json::Value = include_str!("../vale_cases.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|row| row["name"] == "Mysterious Confluence")
        .unwrap()["fixture"]
        .clone();
    let player = PlayerId(0);
    for seats in [2, 4] {
        let mut spec = fixture.clone();
        if seats == 4 {
            let extra = spec["players"][1].clone();
            spec["players"]
                .as_array_mut()
                .unwrap()
                .extend([extra.clone(), extra]);
        }
        let mut base =
            mtg_engine::scenario::build(&mut db, &serde_json::from_value(spec).unwrap()).unwrap();
        base.set_card_library(library.clone());
        let mut seen = BTreeSet::new();
        for seed in 0..192 {
            let mut g = base.clone();
            g.rng = mtg_engine::rng::Rng::new(seed);
            let card = g.player(player).hand[0];
            g.submit(player, Action::cast(card, vec![])).unwrap();
            for _ in 0..seats {
                let who = g.pending().player().unwrap();
                g.submit(who, Action::Pass).unwrap();
            }
            let Decision::PickCards {
                purpose: Purpose::CastCard,
                options,
                ..
            } = g.pending()
            else {
                panic!("expected an offered copy")
            };
            let id = options[0];
            let name = g.obj(id).card.name.clone();
            if !seen.insert(name.clone()) {
                continue;
            }
            g.submit(player, Action::PickCards { cards: vec![id] })
                .unwrap();
            let mut selection = Selection::default();
            let first = menu(&g, &selection, false).unwrap();
            let expected = match name.as_str() {
                "Mystic Confluence" => vec!["choice:1", "choice:2"],
                "Brokers Confluence" => vec!["choice:0", "choice:1"],
                "Righteous Confluence" => vec!["choice:0", "choice:2"],
                _ => vec!["choice:0", "choice:1", "choice:2"],
            };
            assert_eq!(
                first
                    .choices
                    .iter()
                    .map(|c| c.key.as_str())
                    .collect::<Vec<_>>(),
                expected,
                "{name}"
            );
            for key in [
                expected[0],
                "reset-amount",
                expected[1],
                expected[0],
                expected[1],
                "ok",
            ] {
                let m = menu(&g, &selection, false).unwrap();
                assert!(!m.message.contains(&name));
                let choice = m.choices.into_iter().find(|c| c.key == key).unwrap();
                assert!(choice
                    .label
                    .chars()
                    .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
                match choice.answer {
                    Answer::SetAmounts(counts) => {
                        if key == "reset-amount" {
                            assert_eq!(counts, [0; 3]);
                        }
                        selection.amounts = Some(counts);
                    }
                    Answer::Submit(Action::PickOptions { picks }) => {
                        assert_eq!(key, "ok");
                        let [a, b] = [expected[0], expected[1]]
                            .map(|s| s[7..].parse::<usize>().unwrap() * 3);
                        assert_eq!(picks, [a, b, b + 1]);
                        g.submit(player, Action::PickOptions { picks }).unwrap();
                    }
                    _ => panic!("unexpected menu result"),
                }
            }
            if seen.len() == 10 {
                break;
            }
        }
        assert_eq!(seen.len(), 10);
    }
}
