//! Triggered choices for opt-in entry profiles. Options are engine indices, not printed mode numbers.
use super::*;

// A copy can keep its own name (e.g. Superior Spider-Man). Resolve the
// text of the copied ability without replacing the object, owner or art.
fn copied_profile(g: &Game, id: ObjectId) -> Option<&'static Printing> {
    let name = g.copy_look(id).or_else(|| {
        g.copy_base(id).map(|_| g.obj(id).def.name.as_str())
    })?;
    try_printing(name)
}

pub fn source(g: &Game) -> Option<ObjectId> {
    let id = match g.pending() {
        Decision::PickTargets {
            source: Some(id),
            purpose: Purpose::ChoosePlayer | Purpose::Proliferate,
            ..
        } if table_live::auxiliary(g,id) => id,
        Decision::PickTargets {
            source: Some(id),
            purpose: Purpose::TriggerTargets | Purpose::TargetsForOther,
            ..
        }
        | Decision::PickOptions {
            source: Some(id),
            purpose: Purpose::TriggerMode,
            ..
        } => id,
        _ => return None,
    };
    if mutate_bridge::choice(g,id).is_some_and(|p|mutate_bridge::price(p).is_some()) {return Some(id);}
    let obj = g.obj(id);
    if table_live::source(g,id) { return Some(id); }
    // Emblems and other command-zone objects can ask for targets too.
    // Only registered entry cards belong to this handler.
    if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::TriggerMode, .. })
        && copied_profile(g, id).is_some() {
        return Some(id);
    }
    if obj.token {
        return None;
    }
    let i = CARDS
        .binary_search_by_key(&obj.card.name.as_str(), |p| p.name)
        .ok()?;
    CARDS[i]
        .chain
        .as_ref()
        .filter(|c| c.event == "play_entry")
        .map(|_| id)
}

// SA has already filtered illegal modes and computed this trigger's bounds.
// Submit positions in that filtered list, preserving order. Repeated slots
// for a mode let us pick it again without offering duplicate combinations.
fn mode_sets(options: &[Opt], min: usize, max: usize, picks: &mut Vec<usize>, sets: &mut Vec<Vec<usize>>) {
    if picks.len() >= min && !picks.is_empty() {
        sets.push(picks.clone());
    }
    if picks.len() == max { return; }
    let start = picks.last().map_or(0, |&i| i + 1);
    for i in start..options.len() {
        if picks.len() + options.len() - i < min { break; }
        if i > start && options[i] == options[i - 1] { continue; }
        picks.push(i);
        mode_sets(options, min, max, picks, sets);
        picks.pop();
    }
}

pub fn fill(g: &Game, id: ObjectId, sel: &Selection, m: &mut Menu) -> Result<(), String> {
    let profile = mutate_bridge::choice(g, id)
        .or_else(|| copied_profile(g, id))
        .unwrap_or_else(|| printing(&g.obj(id).card.name));
    let face = if g.shows_back(id) &&
        matches!(profile.name, "Mishra, Claimed by Gix" | "Vanille, Cheerful l'Cie" | "Teachings of the Kirin")
    {
        reverse(profile, "ReverseRules").ok_or("缺少融合面文字")?
    } else { profile.self_trigger };
    match g.pending() {
        Decision::PickOptions {
            options, min, max, player, ..
        } => {
            if modes_live::trigger_mode(g,id,&options,min,max,m)? {return Ok(());}
            let lines: Vec<_> = if profile.name == "Mardu Thunderkite" {
                // The printed text lists these choices inline, in SA mode order.
                vec!["由你操控的生物永久获得威慑", "由你操控的生物永久获得系命", "由你操控的生物永久获得敏捷"]
            } else if profile.name == "Ballroom Brawlers" {
                vec!["先攻", "系命"]
            } else if profile.name == "Tireless Provisioner" {
                vec!["派出食品衍生物", "派出珍宝衍生物"]
            } else if profile.name == "Bullseye, Death Dealer" {
                vec!["牺牲一个神器，对任意一个目标造成2点伤害", "弃一张非地牌，对任意一个目标造成2点伤害"]
            } else if profile.name == "Ghostly Dancers" {
                vec!["将一张结界牌从你的坟墓场移回手上", "解锁你操控的房间的一扇门"]
            } else if profile.name == "K'un-Lun Warrior" {
                vec!["牺牲一个神器，若如此作，抓一张牌", "弃一张牌，若如此作，抓一张牌"]
            } else if profile.name == "Vial Smasher the Fierce" {
                vec!["对随机选中的对手造成伤害", "对该对手操控的一个鹏洛客造成伤害"]
            } else if profile.name == "Deathmist Raptor" {
                vec!["牌面朝上移回战场", "牌面朝下移回战场"]
            } else if profile.name == "Done for the Day" {
                vec!["得到一张奖票", "派出一个珍宝衍生物"]
            } else if profile.name == "Jukai Liberator" {
                vec!["取出一张地牌", "取出一张非地永久物牌"]
            } else if profile.name == "Manifold Mouse" {
                vec!["目标家鼠获得连击直到回合结束", "目标家鼠获得践踏直到回合结束"]
            } else if profile.name == "Me, the Immortal" {
                vec!["+1/+1指示物", "先攻指示物", "警戒指示物", "威慑指示物"]
            } else if profile.name == "MagicConsecrated Sphinx" {
                // The four named modes are separate lines without bullets.
                face.lines().filter(|line| line.contains('～') && !line.ends_with('～')).collect()
            } else { face.lines()
                .filter_map(|s| s.trim().strip_prefix('•').map(str::trim))
                .collect() };
            if min > max || max > options.len() {
                return Err("模式数量无效".into());
            }
            m.kind = "dialog";
            m.message = "选择触发异能的模式".into();
            let mut labels = Vec::new();
            for opt in &options {
                let Opt::Mode(index) = opt else {
                    return Err("模式数据无效".into());
                };
                labels.push(
                    *lines
                        .get(*index)
                        .filter(|t| t.chars().any(|c| ('一'..='龥').contains(&c)))
                        .ok_or("缺少中文模式")?,
                );
            }
            let mut sets = Vec::new();
            mode_sets(&options, min, max, &mut Vec::new(), &mut sets);
            // SA encodes this as a non-targeting choice, so the second
            // slot survives its target filter even with no planeswalkers.
            // Keep the original SA indices when offering only the player.
            if profile.name == "Vial Smasher the Fierce" && options.contains(&Opt::Mode(0)) {
                let opponents = g.opponents(player);
                if !g.battlefield.iter().any(|&id| opponents.contains(&g.obj(id).controller)
                    && g.chars(id).is(mtg_engine::card::CardType::Planeswalker)) {
                    sets.retain(|picks| !picks.iter().any(|&i| options[i] == Opt::Mode(1)));
                }
            }
            for (i, picks) in sets.into_iter().enumerate() {
                let label = picks
                    .iter()
                    .map(|&j| labels[j])
                    .collect::<Vec<_>>()
                    .join("；");
                m.push(
                    format!("choice:{i}"),
                    label,
                    Answer::Submit(Action::PickOptions { picks }),
                );
            }
            if min == 0 {
                m.push(
                    "ok",
                    "不选择模式",
                    Answer::Submit(Action::PickOptions { picks: vec![] }),
                );
            }
        }
        Decision::PickTargets {
            player,
            options,
            min,
            max,
            ..
        } => {
            m.message = if split_bridge::split(g,id) {
                split_bridge::choice_text(g,id)
            } else if face.is_empty() { object_name(g,id) } else { face }.into();
            target_choices(g, player, options, min, max, sel, m)?;
        }
        _ => return Err("选择已失效".into()),
    }
    if m.choices.is_empty() {
        return Err("无合法选项".into());
    }
    Ok(())
}

#[test]
fn captain_kirk_checks_hand_size_and_resolves_each_mode_set_in_order() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        for (empty, copy) in [(true, false), (false, false), (true, true), (false, true)] {
            let mut players = vec![serde_json::json!({"library":["Island"]}); seats];
            let mut hand = vec![if copy { "Superior Spider-Man" } else { "Captain James T. Kirk" }];
            if !empty { hand.push("Forest"); }
            players[0] = serde_json::json!({"hand":hand,"library":["Plains","Island"],
                "battlefield":["Mountain","Mountain","Mountain"]});
            if copy {
                players[0]["graveyard"] = serde_json::json!(["Captain James T. Kirk"]);
                players[0]["battlefield"] = serde_json::json!(["Island","Island","Swamp","Swamp"]);
            }
            let state = serde_json::from_value(serde_json::json!({
                "name":"Kirk", "players":players, "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
            let me = PlayerId(0);
            let pass = |g: &mut Game| {
                let Decision::Priority { player } = g.pending() else { panic!("{:?}", g.pending()) };
                g.submit(player, Action::Pass).unwrap();
            };
            g.submit(me, Action::cast(g.player(me).hand[0], vec![])).unwrap();
            for _ in 0..seats { pass(&mut g); }
            if copy {
                let kirk = g.player(me).graveyard[0];
                g.submit(me, Action::PickCards { cards: vec![kirk] }).unwrap();
                let id = source(&g).unwrap();
                assert_eq!(g.obj(id).card.name, "Superior Spider-Man");
                assert_eq!(g.copy_look(id), Some("Captain James T. Kirk"));
            }
            let prompt = menu(&g, &Selection::default(), false).unwrap();
            let mut masks = Vec::new();
            for choice in prompt.choices {
                let Answer::Submit(Action::PickOptions { picks }) = choice.answer else { panic!() };
                assert!(picks.windows(2).all(|pair| pair[0] < pair[1]));
                let mask = picks.iter().fold(0usize, |mask, &p| mask | (1 << p));
                for (bit, text) in [(1, "弃一张牌"), (2, "官员"), (4, "+1/+0")] {
                    assert_eq!(choice.label.contains(text), mask & bit != 0);
                }
                masks.push(mask);
                let mut branch = g.clone();
                branch.submit(me, Action::PickOptions { picks }).unwrap();
                for _ in 0..seats { pass(&mut branch); }
                assert!(branch.stack.is_empty());
                assert_eq!(branch.player(me).library.len(), g.player(me).library.len() - (mask & 1));
                let tokens = branch.permanents_of(me).into_iter().filter(|&id| branch.obj(id).token).collect::<Vec<_>>();
                assert_eq!(tokens.len(), (mask >> 1) & 1);
                if let Some(&id) = tokens.first() {
                    assert_eq!(branch.card_view(id).power, Some(if mask & 4 == 0 { 1 } else { 2 }));
                }
            }
            masks.sort_unstable();
            assert_eq!(masks, if empty { vec![1,2,3,4,5,6,7] } else { vec![1,2,4] });
        }
    }
}

// The same target picker serves triggered abilities and spells cast while
// another effect is resolving. The engine remains authoritative for shapes.
pub(super) fn target_choices(
    g: &Game,
    player: PlayerId,
    options: Vec<Target>,
    min: usize,
    max: usize,
    sel: &Selection,
    m: &mut Menu,
) -> Result<(), String> {
    m.kind = "InputSelectTargets";
    if max == 0 && min == 0 {
        // A dynamic maximum may be zero even with matching cards in the graveyard.
        m.push("ok", "不选目标", Answer::Submit(Action::PickTargets { targets: vec![] }));
    } else if max > 1 {
        if sel.new_targets.iter().any(|t| !options.contains(t)) {
            return Err("目标已失效".into());
        }
        for t in options {
            let selected = sel.new_targets.contains(&t);
            let fits = sel.new_targets.len() < max && {
                let mut next = sel.new_targets.clone();
                next.push(t);
                next.len() < min || g.pending_targets_ok(&next)
            };
            if selected || fits {
                let (key, label) = target_option(g, player, t)?;
                m.push(key, label, Answer::PickNewTarget(t));
            }
        }
        if (min..=max).contains(&sel.new_targets.len()) && g.pending_targets_ok(&sel.new_targets) {
            m.push(
                "ok",
                "确认目标",
                Answer::Submit(Action::PickTargets {
                    targets: sel.new_targets.clone(),
                }),
            );
        }
    } else {
        for t in options {
            let (key, label) = target_option(g, player, t)?;
            m.push(
                key,
                label,
                Answer::Submit(Action::PickTargets { targets: vec![t] }),
            );
        }
        if min == 0 {
            m.push(
                "ok",
                "不选目标",
                Answer::Submit(Action::PickTargets { targets: vec![] }),
            );
        }
    }
    Ok(())
}
