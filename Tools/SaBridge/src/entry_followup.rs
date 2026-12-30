//! Player decisions following a staged creature's entry trigger.
use super::*;

#[path = "entry_choice_labels.rs"]
mod entry_choice_labels;

fn sticker_name(word: &str) -> String {
    let vowels = mtg_engine::seat::sticker::unique_vowels(word);
    let name = STICKERS.1.iter().find(|&&(en, _)| en == word).map_or(word, |&(_, zh)| zh);
    format!("名称贴纸「{name}」 · {vowels} 个不同元音")
}

// Match the choice the player just saw. The printed face and printed name
// remain untouched, even when the sticker survives a public zone change.
pub(crate) fn sticker_detail(sticker: &mtg_engine::card::seat::StickerSpec) -> String {
    use mtg_engine::card::seat::StickerKind;
    match sticker.kind {
        StickerKind::Name => sticker_name(sticker.word.as_deref().unwrap_or_default()),
        StickerKind::Art => "插画贴纸".into(),
        StickerKind::Ability => format!("异能贴纸 · {} 张门票 · {}", sticker.tickets, sticker.text),
        StickerKind::PT => {
            let (p,t) = sticker.pt.unwrap_or_default();
            format!("力量／防御力贴纸 · {} 张门票 · {p}/{t}", sticker.tickets)
        }
    }
}

fn as_unblocked(g: &Game, id: ObjectId) -> bool {
    matches!(g.step, mtg_engine::Step::CombatDamage | mtg_engine::Step::FirstStrikeDamage)
        && g.resolving.is_none()
        && g.combat.as_ref().is_some_and(|combat| combat.blocked.contains(&id))
}

// A spell played during resolution has its own costs, modes and faces.
// Runestone Caverns plays from exile, Mad Wizard's Lair from the hand.
fn resolving_cast(g: &Game, id: ObjectId) -> bool {
    if g.obj(id).token || g.resolving.is_none() { return false; }
    // The face isn't fixed until after the face picker. All other prompts
    // must be tied to the exact object at the head of the engine play queue.
    if g.resolving_cast_face(id).is_none() {
        return matches!(g.pending(), Decision::PickOptions {
            purpose: Purpose::CastCard, source: Some(c), ref options, ..
        } if c == id && options.iter().all(|opt| matches!(opt, Opt::CardName(_))));
    }
    match g.pending() {
        Decision::PickOptions { purpose: Purpose::PayCost, source: Some(c), ref options, .. } =>
            c == id && options == &[Opt::Yes, Opt::No] && g.pay_question_cost().is_some(),
        Decision::PickOptions { purpose: Purpose::CastCard | Purpose::CastMode, source: Some(c), .. }
        | Decision::PickNumber { purpose: Purpose::PayCost, source: Some(c), .. }
        | Decision::PickCards { purpose: Purpose::Discard | Purpose::Sacrifice | Purpose::CostExile
                | Purpose::CostTap | Purpose::CostReturn | Purpose::CostReveal | Purpose::CostUntap
                | Purpose::CostChoose | Purpose::CostCounter | Purpose::CostMove, source: Some(c), .. } => c == id,
        _ => false,
    }
}

// Index by the selected SA face, keeping the physical printing as the card's identity.
pub(super) fn cast_label(g: &Game, id: ObjectId, face: Option<usize>) -> &'static str {
    let p = printing(&g.obj(id).card.name);
    if split_bridge::split(g, id) {
        return face.and_then(|i| p.zh.split(" // ").nth(i)).unwrap_or(p.zh);
    }
    if face.is_none() { return p.zh; }
    if let Some(back) = p.modal { return back.zh; }
    reverse(p, "SideSpell").map(|s| s.split(" {").next().unwrap_or(s))
        .or_else(|| reverse(p, "ReverseName")).unwrap_or(p.zh)
}

fn resolving_modes(g: &Game, id: ObjectId, options: &[Opt], m: &mut Menu) -> Result<(), String> {
    let p = printing(&g.obj(id).card.name);
    let face = g.resolving_cast_face(id).ok_or("找不到施放的牌面")?;
    let rules = match face {
        Some(k) if split_bridge::split(g, id) => split_bridge::rules(p, k),
        Some(_) => reverse(p, "SideRules").or_else(|| reverse(p, "ReverseRules")).unwrap_or(p.self_trigger),
        None => p.self_trigger,
    };
    let labels: Vec<_> = rules.lines()
        .filter_map(|line| line.trim().strip_prefix('•').map(str::trim)).collect();
    m.kind = "dialog";
    m.message = format!("为「{}」选择施放模式。", cast_label(g, id, face));
    for set in g.resolving_mode_sets(id).ok_or("缺少施放模式")? {
        let mut picks = Vec::with_capacity(set.len());
        let mut words = Vec::with_capacity(set.len());
        for index in set {
            // A repeatable mode appears several times with the same printed
            // index. The answer takes positions in the current option list.
            let Some(pos) = options.iter().enumerate().find_map(|(pos, opt)| {
                (opt == &Opt::Mode(index) && !picks.contains(&pos)).then_some(pos)
            }) else { return Err("施放模式与选项不符".into()); };
            picks.push(pos);
            let label = labels.get(index).filter(|t| t.chars().any(|c| ('一'..='龥').contains(&c)))
                .ok_or("缺少中文施放模式")?;
            words.push(*label);
        }
        let label = if words.is_empty() { "不选择模式".into() } else { words.join("；") };
        m.push(format!("choice:{}", m.choices.len()), label, Answer::Submit(Action::PickOptions { picks }));
    }
    if m.choices.is_empty() { return Err("没有可用的施放模式".into()); }
    Ok(())
}

fn cast_payment(g: &Game, id: ObjectId, m: &mut Menu) -> Result<(), String> {
    // Use the actual cost at the gate, including reductions, rather than the printed cost.
    let cost = g.pay_question_cost().ok_or("没有待支付的施放费用")?;
    let mut price = "{X}".repeat(cost.mana.x as usize);
    if price.is_empty() || !cost.mana.with_x(0).is_free() {
        price.push_str(&levels_bridge::mana(&cost.mana));
    }
    let face = g.resolving_cast_face(id).flatten();
    let title = cast_label(g, id, face);
    let optional = g.resolving_cast_extra(id);
    // A free cast can still require a sacrifice or discard. The card's
    // translated first line carries the exact restriction, e.g. creature.
    if !cost.parts.is_empty() {
        if cost.mana.is_free() && cost.mana.x == 0 { price.clear(); }
        if !price.is_empty() { price.push('及'); }
        let detail = if optional.is_none() && face.is_none() {
            printing(&g.obj(id).card.name).copy_rules.lines().next()
                .and_then(|line| line.trim().strip_suffix("，以作为施放此咒语的额外费用。"))
                .filter(|line| !line.is_empty() && line.chars().count() <= 24)
        } else { None };
        price.push_str("额外费用");
        if let Some(detail) = detail { price.push_str(&format!("（{detail}）")); }
    }
    m.kind = "InputConfirm";
    m.message = match optional {
        Some("额外费用") if !cost.parts.is_empty() => format!("是否为「{title}」支付{price}？"),
        Some(what) => format!("是否为「{title}」支付{what}{price}？"),
        None => format!("是否支付{price}施放「{title}」？"),
    };
    m.push("yes", "支付", Answer::Submit(Action::yes(true)));
    m.push("no", "不支付", Answer::Submit(Action::yes(false)));
    Ok(())
}

// Repeated mana payments are a resolving gate, not the X of the spell.
// Use the actual node so a copied or granted trigger gets the same prompt.
fn repeat_cost(g: &Game, id: ObjectId) -> Option<&mtg_engine::mana::ManaCost> {
    use mtg_engine::card::{Effect, keyword::additions::KwEffect};
    let resolving = g.resolving.as_ref()?;
    if resolving.item.source != id { return None; }
    let node = resolving.item.ability.as_ref()?.nodes.get(resolving.next)?;
    let Effect::Keyword(KwEffect::Gate(gate)) = &node.effect else { return None };
    gate.times.as_ref().map(|_| &gate.cost.mana)
}

pub fn source(g: &Game) -> Option<ObjectId> {
    // Invoke resolves its two choices separately, with the Spirit as the decision source.
    if matches!(g.pending(),Decision::PickOptions { purpose:Purpose::CounterKind, ref options, .. }
        if options.iter().any(|o|matches!(o,Opt::Keyword(k) if k=="Vigilance"))) {
        if let Some(i)=g.objects.iter().rposition(|o|o.zone==Zone::Stack && o.card.name=="Invoke the Ancients") {
            return Some(ObjectId(i as u32));
        }
    }
    let id = match g.pending() {
        // This is the attacker's own payment, even if its printing also
        // has an entry profile. Keep confirmation and picking on one route.
        Decision::PickOptions { purpose:Purpose::PayCost, source:Some(id), .. }
        | Decision::PickCards { purpose:Purpose::CostExile, source:Some(id), .. }
            if paying_to_prepare(g, id) => return None,
        // This belongs to the commander rule even for a card with a generic
        // follow-up profile. Keep both the menu and wire request on that path.
        Decision::PickOptions { purpose: Purpose::CommandZone | Purpose::TriggerOrder | Purpose::ReplacementOrder, .. } => return None,
        Decision::PickOptions { purpose: Purpose::ChooseDungeon, source, .. } => return source,
        // Mutagen can grant this choice to a creature without a printed cost.
        Decision::PickOptions { purpose: Purpose::MutateOver, source: Some(id), .. } => return Some(id),
        // SA sometimes names a moved card as the decision source. Show the
        // resolving effect, never a private card from a library or hand.
        Decision::PickOptions { source, purpose: Purpose::ChooseDestination, min: 1, max: 1, .. } =>
            return g.resolving.as_ref().map(|r| r.item.source).or_else(|| source.filter(|&id|
                matches!(g.obj(id).zone, Zone::Stack | Zone::Battlefield | Zone::Graveyard)
                    || modes_live::source(g, id))),
        Decision::PickNumber { source: Some(id), purpose: Purpose::PayCost, .. }
            if repeat_cost(g, id).is_some() => return Some(id),
        Decision::PickNumber {purpose:Purpose::Assist,..} => return None,
        // The amount paid to activate an X mana ability uses the payment dialog.
        Decision::PickNumber {source:Some(id),purpose:Purpose::PayCost,..}
            if g.obj(id).card.name=="Wizard's Rockets" ||
               mana_printing(g,id).is_some_and(|p|p.script.contains("SubCounter<X/STORAGE>")) => return None,
        Decision::PickOptions {
            purpose: Purpose::TriggerMode,
            ..
        } => return None,
        Decision::PickOptions {
            source: Some(id), ..
        }
        | Decision::PickNumber {
            source: Some(id), ..
        }
        | Decision::PickCards {
            source: Some(id), ..
        }
        | Decision::Arrange {
            source: Some(id), ..
        } => id,
        _ => return None,
    };
    if resolving_cast(g, id) { return Some(id); }
    // A temporary command-zone effect can carry the single face's name.
    // Resolve it by physical host rather than registering a second printing.
    if let Some(host) = split_bridge::effect_source(g,id) { return Some(host); }
    let obj = g.obj(id);
    if table_live::source(g,id) {
        return Some(id);
    }
    if matches!(g.pending(), Decision::PickOptions { purpose:Purpose::Sector,.. })
        || (matches!(g.pending(), Decision::PickOptions { purpose:Purpose::Optional,.. }) && as_unblocked(g, id)) {
        return Some(id);
    }
    if matches!(g.pending(),Decision::PickCards { purpose: Purpose::AuraHost, .. })
        && g.battlefield.iter().any(|&x|g.obj(x).card.name=="Knickknack Ouphe") {
        return Some(id);
    }
    if dungeon::identify(g, id).is_some() {
        return Some(id);
    }
    if mutate_bridge::choice(g,id).is_some_and(|p|mutate_bridge::price(p).is_some()){return Some(id);}
    if prepare_bridge::face(g,id).is_some(){return Some(id)}
    let i = CARDS
        .binary_search_by_key(&obj.card.name.as_str(), |p| p.name)
        .ok()?;
    // A token copy may ask its entry question before clone_origin has been
    // recorded. Match the copied script, not just the name, so ordinary tokens
    // cannot acquire an unrelated printing's private search/choice menu.
    if obj.token && obj.card.source.as_deref() != Some(CARDS[i].script)
        && !matches!(obj.card.name.as_str(),"A-Mentor's Guidance" | "Chain of Acid" | "Chain of Smog" | "Chain Stasis" | "Chain of Silence" | "Chain of Vapor" | "Invoke the Ancients" | "Transforming Flourish" | "Mentor's Guidance" | "Incarnation Technique" | "Creative Technique")
        && !(obj.card.name == "A Little Chat" && matches!(g.pending(),Decision::PickCards { purpose: Purpose::Dig, .. }))
    {
        return None;
    }
    CARDS[i]
        .chain
        .as_ref()
        .filter(|c| c.event == "play_entry")
        .map(|_| id)
}

fn label(
    g: &Game,
    id: ObjectId,
    p: Purpose,
    opt: &Opt,
    player: PlayerId,
) -> Result<String, String> {
    use mtg_engine::mana::Color;
    let title = g.obj(id).card.name.as_str();
    Ok(match opt {
        Opt::Text(s) if modes_live::source(g,id)=>s.as_str(),
        Opt::Source(c) if modes_live::source(g,id)=>return Ok(super::label(g,*c)),
        Opt::Text(s) if p == Purpose::ChooseEffect && title == "Face to Face" => match s.as_str() {
            "Rock" => "石头", "Paper" => "布", "Scissors" => "剪刀", _ => return Err("无效的猜拳选项".into()),
        },
        Opt::Text(s) if title == "Buzzing Whack-a-Doodle" => match s.as_str() {
            "Whack" => "敲击 · 目标牌手失去2点生命", "Doodle" => "涂鸦 · 你获得3点生命",
            _ => return Err("无效的秘密选项".into()),
        },
        Opt::Source(c) if title == "Backdraft" => return Ok(super::label(g,*c)),
        Opt::CardName(name) if table_live::source(g,id) => printing(name).zh,
        Opt::Text(s) if p == Purpose::ChooseSticker && s.starts_with("[Name] ") => {
            return Ok(sticker_name(s.trim_start_matches("[Name] ")));
        }
        Opt::Text(s) if p == Purpose::ChooseSticker && s == "[Art] Sticker" => "插画贴纸",
        Opt::Text(s) if p == Purpose::ChooseSticker => {
            let (kind, rest) = s.strip_prefix("[Ability ").map(|v| ("异能", v))
                .or_else(|| s.strip_prefix("[P/T ").map(|v| ("力量／防御力", v)))
                .ok_or("无法识别贴纸种类")?;
            let (price, text) = rest.split_once("TK] ").ok_or("无法识别贴纸费用")?;
            return Ok(format!("{kind}贴纸 · {price} 张门票 · {text}"));
        }
        // A counter can already have put the spell on top before asking
        // whether to keep it there or move it to the bottom.
        Opt::Destination{zone:Zone::Library,pos:0,..} if p==Purpose::ChooseDestination => "置于牌库顶",
        Opt::Destination{keep:true,..} if p==Purpose::ChooseDestination => "留在原处",
        Opt::Destination{zone:Zone::Library,pos:1,..} if p==Purpose::ChooseDestination => "置于牌库顶下第二张",
        Opt::Destination{zone:Zone::Library,pos:-1,..} if p==Purpose::ChooseDestination => "置于牌库底",
        Opt::Destination{zone:Zone::Library,pos,..} if p==Purpose::ChooseDestination && *pos > 1 =>
            return Ok(format!("置于牌库顶数来第 {} 张", i64::from(*pos) + 1)),
        Opt::Destination{zone:Zone::Exile,..} if p==Purpose::ChooseDestination => "放逐",
        Opt::Destination{zone:Zone::Battlefield,..} if p==Purpose::ChooseDestination => "放进战场",
        Opt::Destination{zone:Zone::Hand,..} if p==Purpose::ChooseDestination => "置于手上",
        Opt::Destination{zone:Zone::Graveyard,..} if p==Purpose::ChooseDestination => "置入坟墓场",
        Opt::Yes if p == Purpose::Optional && as_unblocked(g,id) => "如同未受阻挡分配伤害",
        Opt::No if p == Purpose::Optional && as_unblocked(g,id) => "正常分配伤害",
        Opt::Yes if p==Purpose::MutateOver => "置于上方",
        Opt::No if p==Purpose::MutateOver => "置于下方",
        Opt::Yes if p == Purpose::PayCost && title == "Tomb of Annihilation" => match dungeon::current(g, id) {
            Some("Veils of Fear") => "弃一张牌",
            Some("Sandfall Cell") => "牺牲一个生物、神器或地",
            _ => "支付费用",
        },
        Opt::No if p == Purpose::PayCost && title == "Tomb of Annihilation" => "失去2点生命",
        Opt::Yes if p == Purpose::PayCost => "支付费用",
        Opt::No if p == Purpose::PayCost => "不支付",
        Opt::Yes => "是",
        Opt::No => "否",
        Opt::Keyword(word) if p == Purpose::CounterKind && matches!(title,"Wingfold Pteron" | "Denry Klin, Editor in Chief" | "Invoke the Ancients") => match word.as_str() {
            "Flying" => "飞行指示物",
            "Hexproof" => "辟邪指示物",
            "First Strike" => "先攻指示物",
            "Vigilance" => "警戒指示物",
            "Reach" => "延势指示物",
            "Trample" => "践踏指示物",
            _ => return Err("无法识别的指示物".into()),
        },
        // KWChoice names the keyword itself. The same list can come from an
        // activated ability, a trigger or a spell, including copied effects.
        Opt::Keyword(word) if p == Purpose::ChooseKeyword => match word.as_str() {
            "Flying" => "飞行",
            "Trample" => "践踏",
            "Haste" => "敏捷",
            "Vigilance" => "警戒",
            "Lifelink" => "系命",
            "First Strike" => "先攻",
            "Menace" => "威慑",
            "Deathtouch" => "死触",
            "Hexproof" => "辟邪",
            "Indestructible" => "不灭",
            _ => return Err(format!("无法识别的关键字 {word}")),
        },
        // Paying a cost can prompt for counter type after its permanent
        // was chosen. Use SA's typed options regardless of the cost source.
        Opt::Counter(kind) if p == Purpose::CounterKind => {
            use mtg_engine::card::CounterKind;
            return Ok(match kind {
                CounterKind::P1P1 => "+1/+1 指示物".into(),
                CounterKind::M1M1 => "-1/-1 指示物".into(),
                CounterKind::Named(key) => {
                    if let Some((power,toughness)) = kind.pt_delta() {
                        return Ok(format!("{power:+}/{toughness:+} 指示物"));
                    }
                    let counter = match key.as_str() {
                        "AGE" => "岁月", "STUN" => "晕眩", "SHIELD" => "后盾",
                        "TIME" => "计时", "FADE" => "消退", "CHARGE" => "充电",
                        "SIN" => "罪孽", "VERSE" => "歌词", "LORE" => "学问",
                        "LOYALTY" => "忠诚", "DEFENSE" => "布防", "FINALITY" => "终命",
                        "ENERGY" => "能量", "TICKET" => "票券", "WISH" => "祈愿",
                        "SPORE" => "芽孢", "STUDY" => "读书", "FLYING" => "飞行",
                        "TRAMPLE" => "践踏", "VIGILANCE" => "警戒", "LIFELINK" => "系命",
                        "EXALTED" => "颂威", "REACH" => "延势", "INDESTRUCTIBLE" => "不灭",
                        "FIRST STRIKE" => "先攻", "DOUBLE STRIKE" => "连击",
                        "MENACE" => "威慑", "DEATHTOUCH" => "死触", "HASTE" => "敏捷",
                        "HEXPROOF" => "辟邪", _ => key.as_str(),
                    };
                    format!("{counter} 指示物")
                }
            });
        }
        Opt::CardType(kind) if p == Purpose::ChooseType => {
            use mtg_engine::card::CardType;
            match kind {
                CardType::Artifact => "神器",
                CardType::Battle => "战役",
                CardType::Creature => "生物",
                CardType::Enchantment => "结界",
                CardType::Instant => "瞬间",
                CardType::Land => "地",
                CardType::Planeswalker => "鹏洛客",
                CardType::Sorcery => "法术",
                _ => return Err("无法识别牌张类别".into()),
            }
        }
        Opt::Subtype(kind) if matches!(p, Purpose::ChooseType | Purpose::TextFrom | Purpose::TextTo) => match kind.as_str() {
            "Plains" => "平原", "Island" => "海岛", "Swamp" => "沼泽",
            "Mountain" => "山脉", "Forest" if title == "Magical Hack" => "树林",
            _ => review_subtypes::label(kind),
        },
        Opt::Keyword(s) if p == Purpose::ProtectionColor && s == "Protection from colorless" => "反无色保护",
        Opt::Color(c) => match c {
            Color::W => "白色",
            Color::U => "蓝色",
            Color::B => "黑色",
            Color::R => "红色",
            Color::G => "绿色",
        },
        Opt::Player(who) => return Ok(target_option(g, player, Target::Player(*who))?.1),
        Opt::CardName(name) if p == Purpose::Conjure => printing(name).zh,
        Opt::CardName(name) if p == Purpose::DungeonRoom => return dungeon::room_option(title, name),
        Opt::CardName(name) => dungeon::title(name).ok_or("未识别的地城")?,
        Opt::Mode(i) if p == Purpose::ChoosePile => {
            let pile = g
                .pile_question()
                .and_then(|v| v.get(*i))
                .ok_or("缺少牌堆")?;
            let names = pile
                .iter()
                .map(|&o| {
                    if g.knows(player, o) {
                        object_name(g, o)
                    } else {
                        "面朝下的牌"
                    }
                })
                .collect::<Vec<_>>();
            return Ok(format!(
                "第 {} 堆（{} 张） {}",
                i + 1,
                pile.len(),
                names.join("、")
            ));
        }
        Opt::Mode(i) => {
            let texts: &[&str] = match (p, title) {
                (Purpose::ChooseEffect, "Tunnel of Love") => &[
                    "放逐所选生物，在下一个结束步骤开始时移回战场",
                    "让所选生物互斗",
                ],
                (Purpose::ChooseEffect, "The Pit") => &["天使", "恶魔"],
                (Purpose::ChooseEffect, "Two Streams Facility") => &["锚", "瀑布"],
                (Purpose::ChooseEffect, "Fear My Authority") => &["弃牌", "支付生命"],
                (Purpose::ChooseEffect, "Feed the Machine" | "May Civilization Collapse" |
                    "Surrender Your Thoughts" | "The Fate of the Flammable") => &["自己", "其他人"],
                (Purpose::ChooseEffect,"The Battle of Dragon Brothers") => &["波拉斯 · 消灭所有生物", "乌金 · 显化牌库顶三张牌"],
                (Purpose::ChooseEffect,"Xyru Specter") => &["弃一张牌", "提出挑战 · 若对手展示两张黑色手牌，则弃两张牌"],
                (Purpose::CoinKeep,_) if table_live::source(g,id) => &["正面", "反面"],
                (Purpose::ChooseEffect, "Experimental Lab // Staff Room") =>
                    &["将该生物翻回正面", "在该生物上放置一个+1/+1指示物"],
                (Purpose::ChooseEffect, "Aquamorph Entity") => &["5/1", "1/5"],
                (Purpose::ChooseEffect, "Archangel of Strife") => &["战争 · 生物得 +3/+0", "和平 · 生物得 +0/+3"],
                (Purpose::ChooseEffect, "Barrensteppe Siege") => &["阿布赞", "玛尔都"],
                (Purpose::ChooseEffect, "Battle of Hoover Dam") => &["新加州共和国", "军团"],
                (Purpose::ChooseEffect, "Choice of Damnations") => &["令该牌手失去生命", "令该牌手牺牲其余永久物"],
                (Purpose::ChooseEffect, "Citadel Siege" | "Frontier Siege" | "Monastery Siege" | "Outpost Siege" | "Palace Siege") => &["可汗", "龙"],
                (Purpose::ChooseEffect, "Extinction Event" | "Zimone's Hypothesis") => &["奇数", "偶数"],
                (Purpose::ChooseEffect, "Frostcliff Siege") => &["洁斯凯", "铁木尔"],
                (Purpose::ChooseEffect, "Glacierwood Siege") => &["铁木尔", "苏勒台"],
                (Purpose::ChooseEffect, "Hollowmurk Siege") => &["苏勒台", "阿布赞"],
                (Purpose::ChooseEffect, "Mercurial Transformation") => &["1/1 蓝色蛙", "4/4 蓝色章鱼"],
                (Purpose::ChooseEffect, "Mirrodin Besieged") => &["秘罗地", "非瑞克西亚"],
                (Purpose::ChooseEffect, "Phenomenon Investigators") => &["相信", "怀疑"],
                (Purpose::ChooseEffect, "Sarpadian Empires, Vol. VII") => &["白色市民", "蓝色卡马利", "黑色索尔兽", "红色鬼怪", "绿色腐生物"],
                (Purpose::ChooseEffect, "Struggle for Project Purity") => &["兄弟会", "英克雷"],
                (Purpose::ChooseEffect, "The Marvelous Scientist") => &["盛装扮演", "科学研究"],
                (Purpose::ChooseEffect, "Turnabout") => &["横置神器", "重置神器", "横置生物", "重置生物", "横置地", "重置地"],
                (Purpose::ChooseEffect, "Windcrag Siege") => &["玛尔都", "洁斯凯"],
                (Purpose::ChooseEffect, "Zndrsplt's Judgment") => &["友方 · 派出复制品", "敌方 · 将生物移回手上"],
                (Purpose::AssignGroup, "Regna's Sanction") => &["友方 · 放置指示物", "敌方 · 横置其余生物"],
                (Purpose::Sector, _) => &["阿尔法扇区", "贝塔扇区", "伽马扇区"],
                (Purpose::ChooseEffect, "Brazen Bluff") => &["放逐该咒语", "允许对手免费施放非生物咒语"],
                (Purpose::ChooseEffect, "Endless Detour") => &["置于牌库顶", "置于牌库底"],
                (Purpose::ChooseEffect, "This Is How It Ends") => &["失去5点生命", "将另一个由你拥有的生物洗入牌库"],
                (Purpose::Direction, "Mystic Barrier" | "Order of Succession") => &["左方", "右方"],
                (Purpose::Vote, "Fateful Tempest") => &["过去", "现在"],
                (Purpose::Vote, "Path of the Animist" | "Path of the Enigma" | "Path of the Ghosthunter" | "Path of the Pyromancer" | "Path of the Schemer") => &["时空换境", "混沌"],
                (Purpose::Vote, "Split Decision") => &["拒斥 · 反击咒语", "重制 · 复制咒语"],
                (Purpose::Vote, "Truth or Consequences") => &["真相", "后果"],
                (Purpose::DiceResult, "Grave Endeavor" | "Reckless Endeavor") => {
                    let Decision::PickOptions { options, .. } = g.pending() else { return Err("无法读取骰点".into()) };
                    let [Opt::Mode(a), Opt::Mode(b)] = options.as_slice() else { return Err("骰点数量无效".into()) };
                    let other = if i == a { b } else { a };
                    return Ok(if title == "Grave Endeavor" {
                        format!("放置 {i} 个指示物，汲取 {other} 点生命")
                    } else {
                        format!("造成 {i} 点伤害，派出 {other} 个珍宝")
                    });
                }
                (Purpose::ChooseEffect, "Razor Barrier") => &[
                    "反神器保护", "反白保护", "反蓝保护", "反黑保护", "反红保护", "反绿保护",
                ],
                (Purpose::ChooseEffect, "Abundance") => &["地牌", "非地牌"],
                (Purpose::ChooseEffect, "Cunning Azurescale") => &["地牌", "非地牌"],
                (Purpose::ChooseEffect, "Ensnared by the Mara") => &[
                    "从牌库顶放逐至非地牌，允许对手免费施放该牌",
                    "放逐牌库顶四张牌，受到等同于其法术力值总和的伤害",
                ],
                (Purpose::ChooseEffect, "Fatal Lore") => &[
                    "让对手抓三张牌",
                    "让对手消灭你操控的至多两个生物，它们不能重生。你抓至多三张牌",
                ],
                (Purpose::ChooseEffect, "Fiery Gambit") => &["停止掷硬币，结算已赢得的效果", "再掷一次硬币"],
                (Purpose::ChooseEffect, "Great Intelligence's Plan") => &["弃三张牌", "允许对手免费施放手上的一个咒语"],
                (Purpose::ChooseEffect, "Misfortune") => &[
                    "对手给其每个生物放置一个 +1/+1 指示物并获得4点生命",
                    "你的每个生物得到一个 -1/-1 指示物，你受到4点伤害",
                ],
                (Purpose::ChooseEffect, "Prisoner's Dilemma") => &["沉默", "告密"],
                (Purpose::ChooseEffect, "Remorseless Punishment") => &["失去5点生命", "弃两张牌", "牺牲一个生物或鹏洛客"],
                (Purpose::ChooseEffect, "Rottenmouth Viper") => &["失去4点生命", "牺牲一个非地永久物", "弃一张牌"],
                (Purpose::ChooseEffect, "Sycorax Commander") => &[
                    "弃掉所有手牌，再抓比所弃牌数少一张的牌",
                    "受到等同于手牌数量的伤害",
                ],
                (Purpose::ChooseEffect, "Boot Nipper") => &["死触指示物", "系命指示物"],
                (Purpose::ChooseEffect, "Corrupted Shapeshifter") => &["3/3·飞行", "2/5·警戒", "0/12·守军"],
                (Purpose::ChooseEffect, "Decoy Gambit") => &["移回手上", "让对手抓一张牌"],
                (Purpose::ChooseEffect, "Eladamri, Korvecdal") => &["从手上", "从牌库顶"],
                (Purpose::ChooseEffect, "Eumidian Wastewaker") => &["弃一张牌", "牺牲一个永久物"],
                (Purpose::ChooseEffect, "Ezrim, Agency Chief") => &["警戒", "系命", "辟邪"],
                (Purpose::ChooseEffect, "Ferocious Tigorilla") => &["践踏指示物", "威慑指示物"],
                (Purpose::ChooseEffect, "Flycatcher Giraffid") => &["警戒指示物", "延势指示物"],
                (Purpose::ChooseEffect, "Gabriel Angelfire") => &["飞行", "先攻", "践踏", "狂暴3"],
                (Purpose::ChooseEffect, "Helica Glider") => &["飞行指示物", "先攻指示物"],
                (Purpose::ChooseEffect, "Jeweled Spirit") => &["反神器保护", "选择颜色"],
                (Purpose::ChooseEffect, "Jinxed Choker") => &["放置指示物", "移去指示物"],
                (Purpose::ChooseEffect, "Kuroki, Thief of Talents") => &["抓四张牌", "不抓牌，放置两个+1/+1指示物"],
                (Purpose::ChooseEffect, "Lavabrink Floodgates") => &["放置指示物", "移去指示物", "不作调整"],
                (Purpose::ChooseEffect, "Nicol Bolas, the Deceiver") => &["失去3点生命", "牺牲非地永久物", "弃一张牌"],
                (Purpose::ChooseEffect, "Osseous Sticktwister") => &["受到伤害", "牺牲非地永久物", "弃一张牌"],
                (Purpose::ChooseEffect, "Rattleback Apothecary") => &["威慑", "系命"],
                (Purpose::ChooseEffect, "Seize the Spotlight") => &["名望", "财富"],
                (Purpose::ChooseEffect, "Shaper Parasite") => &["+2/-2", "-2/+2"],
                (Purpose::ChooseEffect, "Shifting Ceratops") => &["延势", "践踏", "敏捷"],
                (Purpose::ChooseEffect, "Spark of Creativity") => &["造成伤害", "本回合可以使用放逐的牌"],
                (Purpose::ChooseEffect, "Swiftspear's Teachings") => &["灵技", "敏捷"],
                (Purpose::ChooseEffect, "Tell Me What You See") => &["让对手抓一张牌", "失去4点生命"],
                (Purpose::ChooseEffect, "Tizerus Charger") => &["+1/+1指示物", "飞行指示物"],
                (Purpose::ChooseEffect, "Truce") => &["不抓牌，获得4点生命", "抓一张牌，获得2点生命", "抓两张牌"],
                (Purpose::ChooseEffect, "Umaro, Raging Yeti") => &["强化", "弃牌", "造成伤害"],
                (Purpose::ChooseEffect, "Yotian Courier") => &["派出横置的魔力石", "搜寻非地牌"],
                (Purpose::ChooseEffect, "Zoyowa Lava-Tongue") => &["弃一张牌", "牺牲一个永久物", "受到3点伤害"],
                (Purpose::Vote, "Bite of the Black Rose") => &["疾病", "精神错乱"],
                (Purpose::Vote, "Capital Punishment") => &["死亡", "税赋"],
                (Purpose::Vote, "Coercive Portal") => &["杀戮", "进贡"],
                (Purpose::Vote, "Expropriate") => &["时间", "金钱"],
                (Purpose::Vote, "Magister of Worth") => &["恩典", "定罪"],
                (Purpose::Vote, "Plea for Power") => &["时间", "知识"],
                (Purpose::Vote, "Sail into the West") => &["返回", "启航"],
                (Purpose::Vote, "Selvala's Stampede") => &["野性", "自由"],
                (Purpose::Vote, "Travel Through Caradhras") => &["红角隘口", "摩瑞亚矿坑"],
                (Purpose::Vote, "Tyrant's Choice") => &["死亡", "折磨"],
                (Purpose::Direction, "Pramikon, Sky Rampart") => &["左方", "右方"],
                (Purpose::DiceResult, "Arcane Endeavor") => {
                    let Decision::PickOptions { options, .. } = g.pending() else { return Err("无法读取骰点".into()) };
                    let [Opt::Mode(a), Opt::Mode(b)] = options.as_slice() else { return Err("骰点数量无效".into()) };
                    let limit = if i == a { b } else { a };
                    return Ok(format!("抓 {i} 张牌，可免费施放法术力值不大于 {limit} 的瞬间或法术"));
                }
                (Purpose::TapOrUntap, _) => &["横置","重置"],
                (Purpose::ChooseSprocket, _) => &["曲柄槽 1", "曲柄槽 2", "曲柄槽 3"],
                (Purpose::AddOrRemove, _) => &["放置一个时间指示物", "移去一个时间指示物"],
                (Purpose::Endure, _) => &["放置 +1/+1 指示物", "派出精怪衍生物"],
                (_, "Library of Lat-Nam") => &["下回合维持开始时抓三张牌", "搜寻一张牌并置于手上"],
                (Purpose::ChooseEffect, "Abundant Harvest") => &["地牌", "非地牌"],
                (Purpose::ChooseEffect, "Apostle's Blessing") => &["反神器保护", "选择一种颜色"],
                (Purpose::ChooseEffect, "Practiced Offense") => &["连击", "系命"],
                (Purpose::ChooseEffect, "Temporary Truce") => &["抓两张牌", "抓一张牌，获得2点生命", "不抓牌，获得4点生命"],
                (Purpose::AssignGroup, "Khorvath's Fury") => &["友方 · 弃手牌并多抓一张", "敌方 · 按手牌数量受到伤害"],
                (Purpose::Vote, "Messenger Jays") => &["羽毛 · 放置指示物", "羽笔 · 抓牌后弃牌"],
                (Purpose::EvenOdd, _) => &["奇数", "偶数"],
                (Purpose::DiceResult, "Valiant Endeavor") => {
                    let Decision::PickOptions { options, .. } = g.pending() else { return Err("无法读取骰点".into()) };
                    let [Opt::Mode(a), Opt::Mode(b)] = options.as_slice() else { return Err("骰点数量无效".into()) };
                    let count = if i == a { b } else { a };
                    return Ok(format!("消灭力量不小于 {i} 的生物，派出 {count} 个骑士"));
                }
                (Purpose::ChooseEffect, "Alchemist's Gift") => &["死触","系命"],
                (Purpose::ChooseEffect, "Dream Cache") => &["两张均置于牌库顶","两张均置于牌库底"],
                (Purpose::ChooseEffect, "Virtus's Maneuver") => &["友方 · 收回生物牌","敌方 · 牺牲生物"],
                (Purpose::ChooseEffect, "Ravager Wurm" | "Skarrgan Hellkite" | "Gruul Spellbreaker" | "Gruul Beastmaster" | "Burning-Tree Vandal" | "Frenzied Arynx" | "Spider-Punk") => &["放置一个 +1/+1 指示物", "获得敏捷"],
                (Purpose::DiceResult, "Wild Endeavor") => {
                    // The value is a die result, while the submitted pick is its position.
                    let Decision::PickOptions { options, .. } = g.pending() else { return Err("无法读取骰点".into()) };
                    let [Opt::Mode(a), Opt::Mode(b)] = options.as_slice() else { return Err("骰点数量无效".into()) };
                    let lands = if i == a { b } else { a };
                    return Ok(format!("派出 {i} 个 3/3 野兽，搜寻 {lands} 张基本地牌"));
                }
                (Purpose::CoinCall, _) => &["正面", "反面"],
                (Purpose::ChooseEffect, "Combustible Gearhulk") => &[
                    "让对手抓三张牌",
                    "让对手磨三张牌，此生物对你造成等同于其法术力值总和的伤害",
                ],
                (Purpose::ChooseEffect, "Terrapact Intimidator") => &[
                    "让对手派出两个登陆舱衍生物",
                    "在此生物上放置两个 +1/+1 指示物",
                ],
                (Purpose::ChooseEffect, "Anthropede") => &["弃一张牌", "支付 {2}", "放弃"],
                (Purpose::ChooseEffect, "Primal Plasma") => &["3/3 生物", "2/2 生物，飞行", "1/6 生物，守军"],
                (Purpose::ChooseEffect, "Cloak and Dagger, Entwined") => {
                    &["放逐手中的非地牌", "放逐所选生物"]
                }
                (Purpose::ChooseEffect, "Ant-Man's Army") => &["派出食品", "派出珍宝"],
                (Purpose::Vote, "Tivit, Seller of Secrets") => &["证据（调查）", "贿赂（派出珍宝）"],
                (Purpose::Vote, "Council Guardian") => &["蓝色", "黑色", "红色", "绿色"],
                (Purpose::Vote, "Elrond of the White Council") => &["同盟", "援助"],
                (Purpose::Vote, "Orchard Elemental") => &["萌芽", "丰收"],
                (Purpose::Vote, "Lieutenants of the Guard") => &["力量", "数量"],
                (Purpose::AssignGroup, "Pir's Whim") => &["友方", "敌方"],
                (Purpose::ChooseEffect, "The Third Doctor") => &["派出线索", "派出食品", "派出珍宝"],
                (Purpose::ChooseEffect, "Inti, Seneschal of the Sun") => &["弃一张牌", "不弃牌"],
                (Purpose::ChooseEffect, "Perforating Artist") => &["失去3点生命", "牺牲一个非地永久物", "弃一张牌"],
                (Purpose::ChooseEffect, "T-45 Power Armor") =>
                    &["放置一个威慑指示物", "放置一个践踏指示物", "放置一个系命指示物"],
                (Purpose::ChooseEffect, "Highway Robbery") => &["弃一张牌", "牺牲一个地", "不执行"],
                (Purpose::ChooseEffect, "Distant Memories") => &["让对手将该牌置于手上", "让对手抓三张牌"],
                (Purpose::ChooseEffect, "Thornplate Intimidator") => &["牺牲一个非地永久物", "弃一张牌", "失去3点生命"],
                (Purpose::ChooseEffect, "Rick, Steadfast Leader") =>
                    &["先攻与警戒", "先攻与系命", "警戒与系命"],
                (Purpose::ChooseEffect, "Will the Wise") =>
                    &["探查", "失去1点生命"],
                (Purpose::ChooseEffect, "Guile, Sonic Soldier") =>
                    &["放置一个充电指示物", "移去一个充电指示物"],
                (Purpose::ChooseEffect, "Crypt Lurker") => &["牺牲一个生物", "弃一张生物牌", "不执行"],
                _ => return Err("缺少中文选择说明".into()),
            };
            texts.get(*i).ok_or("无效选项")?
        }
        _ => return Err("无法识别进场选项".into()),
    }
    .to_string())
}

pub fn fill(g: &Game, id: ObjectId, sel: &Selection, m: &mut Menu) -> Result<(), String> {
    if matches!(g.pending(), Decision::PickOptions {
        source: Some(src), purpose: Purpose::ChooseEffect, ref options, min: 1, max: 1, ..
    } if src == id && !options.is_empty() && options.iter().all(|o| matches!(o, Opt::Mode(_))))
        && entry_choice_labels::fill(g, id, m)? {
        return Ok(());
    }
    if let Decision::PickNumber { purpose: Purpose::PayCost, min, max, .. } = g.pending() {
        if let Some(cost) = repeat_cost(g, id) {
            m.kind = "dialog";
            m.message = format!("选择支付 {} 的次数。", levels_bridge::mana(cost));
            for n in min..=max {
                let text = if n == 0 { "不支付".into() } else { format!("支付 {n} 次") };
                m.push(format!("choice:{n}"), text, Answer::Submit(Action::PickNumber { n }));
            }
            return Ok(());
        }
    }
    m.message = match g.obj(id).card.name.as_str() {
        _ if table_live::source(g,id) => table_live::prompt(g,id),
        _ if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::ChooseDestination, .. }) =>
            "选择放置位置。".into(),
        _ if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::BattleProtector, .. }) =>
            format!("选择一位对手防卫「{}」。", object_name(g, id)),
        _ if matches!(g.pending(),Decision::PickOptions{purpose:Purpose::MutateOver,..}) =>
            format!("合变 · 将「{}」置于目标生物的上方还是下方？",object_name(g,id)),
        _ if mutate_bridge::choice(g,id).is_some() => mutate_bridge::choice(g,id).unwrap().self_trigger.into(),
        _ if matches!(g.pending(), Decision::PickCards { purpose:Purpose::BlockPile,.. }) =>
            "选择分入此堆的阻挡生物，也可保留空堆。".into(),
        _ if matches!(g.pending(), Decision::PickOptions { purpose:Purpose::Sector,.. }) =>
            format!("为「{}」选择扇区。",object_name(g,id)),
        _ if matches!(g.pending(), Decision::PickOptions { purpose:Purpose::Optional,.. }) && as_unblocked(g,id) =>
            format!("选择「{}」如何分配战斗伤害。",object_name(g,id)),
        "Mages' Contest" if matches!(g.pending(), Decision::PickNumber { purpose:Purpose::Bid,.. }) =>
            "选择更高的生命出价，或放弃加价。".into(),
        _ if matches!(g.pending(),Decision::PickCards { purpose: Purpose::ChooseStickerTarget, .. }) =>
            "选择要贴上贴纸的对象。".into(),
        _ if matches!(g.pending(),Decision::PickOptions { purpose: Purpose::ChooseSticker, .. }) =>
            "选择一张贴纸。".into(),
        _ if matches!(g.pending(),Decision::PickCards { purpose: Purpose::AuraHost, .. }) =>
            "选择要结附此灵气的永久物。".into(),
        _ if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::TextFrom, .. }) =>
            "选择要替换的类别。".into(),
        _ if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::TextTo, .. }) =>
            "选择替换后的类别。".into(),
        _ if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::ChooseDungeon, .. }) =>
            "选择要进入的地城。".into(),
        _ if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::DungeonRoom, .. }) =>
            "选择下一个房间。".into(),
        "Tomb of Annihilation" if dungeon::current(g, id) == Some("Oubliette") => match g.pending() {
            Decision::PickCards { ref options, .. } if options.first().is_some_and(|&c| g.obj(c).zone == Zone::Hand) =>
                "囚禁密牢 · 选择一张手牌弃掉。".into(),
            _ => "囚禁密牢 · 选择要牺牲的永久物。".into(),
        },
        _ if dungeon::identify(g, id).is_some() =>
            dungeon::description(g, id).unwrap_or("结算地城房间异能。").into(),
        "Steel Seraph" if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::ChooseKeyword, .. }) =>
            "选择目标生物获得的异能，直到回合结束。".into(),
        "Spider-Punk" if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::ChooseEffect, .. }) =>
            "起事 · 选择此生物进战场的方式。".into(),
        "Wild Endeavor" if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::DiceResult, .. }) =>
            "选择一个骰点决定派出的野兽数量，另一个骰点决定搜寻的基本地牌数量。".into(),
        _ if matches!(g.pending(), Decision::PickCards { purpose:Purpose::PlanarTop, .. }) =>
            "选择一张牌置于时空牌库顶。".into(),
        _ if matches!(g.pending(), Decision::PickCards { purpose:Purpose::PlanarBottom, .. }) =>
            "选择此牌将它置于时空牌库底，或不选择以保留在牌库顶。".into(),
        "Void" if matches!(g.pending(), Decision::PickNumber { purpose: Purpose::ChooseNumber, .. }) =>
            "选择法术力值。消灭该法术力值的所有神器和生物，目标牌手展示其手牌并弃掉其中该法术力值的所有非地牌。".into(),
        // Use the resolving face for follow-up choices as well as cast targets.
        "Invasion of Alara" if g.shows_back(id) => match g.pending() {
            Decision::PickCards { purpose: Purpose::DivideCounters, .. } =>
                "选择一至三个由你操控的生物，分配三个+1/+1指示物。".into(),
            Decision::PickCards { purpose: Purpose::CopyChoice, .. } =>
                "选择一个由你操控的永久物，派出一个它的复制衍生物。".into(),
            Decision::PickCards { ref options, .. } if options.first().is_some_and(|&c| g.obj(c).zone == Zone::Hand) =>
                "你可以将一张神器牌从手上放进战场。".into(),
            _ => reverse(printing("Invasion of Alara"), "ReverseRules").unwrap_or("结算「唤醒涡心」。").into(),
        },
        _ if split_bridge::split(g,id) => split_bridge::choice_text(g,id).into(),
        other if g.obj(id).def.name == "Dark Tutor" && other == "Hela, Mistress of Darkness" =>
            reverse(printing(other), "SideRules").ok_or("缺少复仇说明")?.into(),
        other if g.shows_back(id) => {
            let p = printing(other);
            reverse(p, "ReverseRules").unwrap_or(p.self_trigger).into()
        }
        other => prepare_bridge::face(g,id).unwrap_or_else(||printing(other)).self_trigger.to_string(),
    };
    if resolving_cast(g, id) {
        match g.pending() {
            Decision::PickOptions { purpose: Purpose::PayCost, .. } => return cast_payment(g, id, m),
            Decision::PickNumber { purpose: Purpose::PayCost, min, max, .. } => {
                m.kind = "dialog";
                m.message = format!("为「{}」选择 X 的值。", cast_label(g, id, g.resolving_cast_face(id).flatten()));
                for n in min..=max {
                    m.push(format!("choice:{n}"),format!("X = {n}"),Answer::Submit(Action::PickNumber { n }));
                }
                return Ok(());
            }
            Decision::PickOptions { purpose: Purpose::CastMode, options, .. } => {
                return resolving_modes(g, id, &options, m);
            }
            Decision::PickOptions { purpose: Purpose::CastCard, options, .. } => {
                m.kind = "dialog";
                m.message = "选择要使用的牌面。".into();
                for (i, opt) in options.iter().enumerate() {
                    let Opt::CardName(name) = opt else { return Err("牌面选项无效".into()); };
                    let card = &g.obj(id).card;
                    let face = if card.name == *name { None } else {
                        Some(card.faces.iter().position(|f| f.name == *name).ok_or("找不到所选牌面")?)
                    };
                    let zh = cast_label(g, id, face);
                    m.push(format!("choice:{i}"), zh, Answer::Submit(Action::PickOptions { picks: vec![i] }));
                }
                return Ok(());
            }
            Decision::PickCards { purpose, .. } => {
                let what = match purpose {
                    Purpose::Discard => "弃掉",
                    Purpose::Sacrifice => "牺牲",
                    Purpose::CostExile => "放逐",
                    Purpose::CostTap => "横置",
                    Purpose::CostUntap => "重置",
                    Purpose::CostReturn => "移回手上",
                    Purpose::CostReveal => "展示",
                    _ => "用于支付额外费用",
                };
                let title = cast_label(g, id, g.resolving_cast_face(id).flatten());
                m.message = format!("施放「{title}」 · 选择要{what}的牌。");
            }
            _ => unreachable!(),
        }
    }
    m.kind = "dialog";
    match g.pending() {
        Decision::PickOptions { purpose:Purpose::DieModify, options, min:0, max, .. }
            if g.obj(id).card.name=="Monitor Monitor" => {
            let mut flags = sel.amounts.clone().unwrap_or_else(||vec![0;options.len()]);
            if flags.len()!=options.len() { return Err("骰子数量已变化".into()); }
            let picks:Vec<_> = flags.iter().enumerate().filter_map(|(i,&v)| (v!=0).then_some(i)).collect();
            m.message="每回合一次，可支付{1}重掷所选骰子。".into();
            for (i,opt) in options.iter().enumerate() {
                let Opt::Mode(n) = opt else { return Err("无效骰点".into()); };
                let status = if flags[i]==1 { "取消选择" } else { "选择" };
                flags[i]^=1;
                m.push(format!("choice:{i}"),format!("{status}第{}枚骰子 · {n}",i+1),Answer::SetAmounts(flags.clone()));
                flags[i]^=1;
            }
            if picks.len()<=max {
                m.push("ok",if picks.is_empty(){"不重掷"}else{"支付{1}重掷"},Answer::Submit(Action::PickOptions{picks}));
            }
        }
        Decision::PickOptions {
            purpose: Purpose::CounterKind, options, min: 2, max: 2, ..
        } if g.obj(id).card.name == "Grimdancer" && options.len() == 3 => {
            let words = options.iter().map(|o| match o {
                Opt::Keyword(k) if k == "Menace" => Ok("威慑"),
                Opt::Keyword(k) if k == "Deathtouch" => Ok("死触"),
                Opt::Keyword(k) if k == "Lifelink" => Ok("系命"),
                _ => Err("无法识别的指示物"),
            }).collect::<Result<Vec<_>,_>>()?;
            m.message = "选择两种不同的指示物。".into();
            for (index, [a,b]) in [[0,1],[0,2],[1,2]].into_iter().enumerate() {
                m.push(format!("choice:{index}"), format!("{}、{}", words[a], words[b]),
                    Answer::Submit(Action::PickOptions { picks: vec![a,b] }));
            }
        }
        Decision::PickOptions {
            player, options, purpose: purpose @ (Purpose::ChooseColor | Purpose::ManaColor | Purpose::ChoosePlayer), min, max, ..
        } if (min == 0 || max > 1) && options.len() <= 5 && options.iter().all(|o| matches!(o,Opt::Color(_)|Opt::Player(_))) => {
            // Offer each legal subset once. Each dialog choice submits the complete
            // native list of color indices, so a second color never replaces the first.
            for mask in 0..(1usize << options.len()) {
                let picks: Vec<_> = (0..options.len()).filter(|i| mask & (1 << i) != 0).collect();
                if !(min..=max).contains(&picks.len()) { continue; }
                let labels = picks.iter().map(|&i| label(g,id,purpose,&options[i],player))
                    .collect::<Result<Vec<_>,_>>()?;
                let text = if picks.is_empty() && purpose == Purpose::ChoosePlayer { "不选择牌手".into() } else if picks.is_empty() { "不选择颜色".into() } else { labels.join("、") };
                m.push(format!("choice:{}",m.choices.len()),text,
                    Answer::Submit(Action::PickOptions { picks }));
            }
        }
        Decision::PickOptions {
            player,
            options,
            purpose,
            min: 1,
            max: 1,
            ..
        } => {
            for (i, opt) in options.iter().enumerate() {
                m.push(
                    format!("choice:{i}"),
                    label(g, id, purpose, opt, player)?,
                    Answer::Submit(Action::PickOptions { picks: vec![i] }),
                );
            }
        }
        Decision::PickNumber { purpose: Purpose::ChooseNumber, min, max, .. }
            if g.obj(id).card.name=="Fluros of Myra's Marvels" => {
            // Offer small choices directly. An editable decimal prefix also
            // reaches every positive engine value without allocating 2^31 rows.
            if let Some(prefix)=sel.amounts.as_ref().and_then(|a|a.first()).copied() {
                m.message=format!("输入大于零的整数，当前为 {prefix}。");
                if (min..=max).contains(&prefix) {
                    m.push("ok",format!("确认 {prefix}"),Answer::Submit(Action::PickNumber{n:prefix}));
                }
                for digit in 0..=9 {
                    if let Some(n)=prefix.checked_mul(10).and_then(|p|p.checked_add(digit))
                        .filter(|n|(min..=max).contains(n)) {
                        m.push(format!("choice:{digit}"),format!("输入 {digit}"),Answer::SetAmounts(vec![n]));
                    }
                }
                m.push("choice:10","删除一位",Answer::SetAmounts(vec![prefix/10]));
            } else {
                for n in min..=max.min(9) {
                    m.push(format!("choice:{n}"),format!("选择 {n}"),Answer::Submit(Action::PickNumber{n}));
                }
                m.push("choice:10","输入其他数字",Answer::SetAmounts(vec![0]));
            }
        }
        Decision::PickNumber { purpose: Purpose::Bid, min, max, .. } if g.obj(id).card.name=="Mages' Contest" => {
            m.push(format!("choice:{min}"), format!("放弃加价（当前 {min}）"), Answer::Submit(Action::PickNumber { n:min }));
            for n in min.saturating_add(1)..=max {
                m.push(format!("choice:{n}"),format!("出价 {n} 点生命"),Answer::Submit(Action::PickNumber{n}));
            }
        }
        Decision::PickNumber { purpose: Purpose::Bid | Purpose::PayCost, min, max, .. }
            if matches!(g.obj(id).card.name.as_str(), "Vizkopa Confessor" | "Minion of the Wastes" | "Pain's Reward" | "Illicit Auction") => {
            let verb = if !matches!(g.obj(id).card.name.as_str(),"Vizkopa Confessor" | "Minion of the Wastes") {"出价"} else {"支付"};
            m.message=format!("选择要{verb}的生命数。");
            for n in min..=max {
                m.push(format!("choice:{n}"),format!("{verb} {n} 点生命"),Answer::Submit(Action::PickNumber{n}));
            }
        }
        Decision::PickNumber { purpose: Purpose::PayCost, min, max, .. }
            if matches!(g.obj(id).card.name.as_str(), "Stark's Ingenuity" | "Halo Forager" |
                "Taj-Nar Swordsmith" | "Squealing Devil" | "Kilnspire District" | "Kharasha Foothills" |
                "Angelic Aberration" | "Rise of the Hobgoblins") => {
            m.message = match g.obj(id).card.name.as_str() {
                "Kilnspire District" => "窑塔区 · 选择支付的法术力数量，对目标造成等量伤害。",
                "Kharasha Foothills" => "卡拉沙丘陵 · 选择要牺牲的生物数量，对目标生物造成等量伤害。",
                "Stark's Ingenuity" => "选择要支付的法术力数量，然后抓等量的牌。",
                "Angelic Aberration" => "选择要牺牲的生物数量。",
                _ => "选择要支付的法术力数量。",
            }.into();
            for n in min..=max {
                m.push(format!("choice:{n}"), format!("X = {n}"),
                    Answer::Submit(Action::PickNumber { n }));
            }
        }
        Decision::PickNumber { purpose: Purpose::PayCost, min, max, .. }
            if modes_live::kind(g,id) == Some("scheme") => {
            m.message = format!("{}\n选择要支付的法术力数量。",table_live::prompt(g,id));
            for n in min..=max {
                m.push(format!("choice:{n}"),format!("X = {n}"),Answer::Submit(Action::PickNumber{n}));
            }
        }
        Decision::PickNumber { purpose: Purpose::ReadAhead, min, max, .. } => {
            m.kind = "dialog";
            m.message = "选择起始章节，跳过的章节不会触发。".into();
            for n in min..=max {
                m.push(format!("choice:{n}"), format!("第 {n} 章"),
                    Answer::Submit(Action::PickNumber { n }));
            }
        }
        Decision::PickNumber {
            purpose: Purpose::ChooseNumber | Purpose::CounterAmount,
            min,
            max,
            ..
        } if max.saturating_sub(min) <= 20 || (min >= 0 && max <= 99) => {
            for n in min..=max {
                m.push(
                    format!("choice:{n}"),
                    format!("选择 {n}"),
                    Answer::Submit(Action::PickNumber { n }),
                );
            }
        }
        Decision::PickCards {
            mut options,
            min,
            max,
            purpose,
            ..
        } => {
            if sel.cards.len() > max || sel.cards.iter().any(|o| !options.contains(o)) {
                return Err("选牌范围已变更".into());
            }
            // One card can fill only one slot even if it has several types.
            // Keep selected cards clickable for undo. Never submit a selection
            // the engine would silently project onto a different set.
            let groups = g.pick_groups();
            if purpose == Purpose::ChooseCard && !groups.is_empty() {
                if !mtg_engine::group_pick::fits(groups, &sel.cards) {
                    return Err("所选牌无法分别满足各组要求".into());
                }
                let mut next = sel.cards.clone();
                options.retain(|&c| {
                    if sel.cards.contains(&c) { return true; }
                    next.push(c);
                    let ok = mtg_engine::group_pick::fits(groups, &next);
                    next.pop();
                    ok
                });
            }
            if purpose == Purpose::Search && g.obj(id).card.name=="Threats Undetected" {
                let powers:std::collections::BTreeSet<_>=sel.cards.iter().map(|&c|g.chars(c).power.unwrap_or(0)).collect();
                if powers.len()!=sel.cards.len() {return Err("请选择力量各不相同的生物牌".into())}
                options.retain(|c|sel.cards.contains(c)||!powers.contains(&g.chars(*c).power.unwrap_or(0)));
            }
            if purpose == Purpose::Search && matches!(g.obj(id).card.name.as_str(),"Fblthp, Knows the Way"|"Gifts Ungiven"|"Elemental Teachings"|"Emergent Ultimatum") {
                // Leave the chosen copy clickable so undo restores all its namesakes.
                let names: std::collections::BTreeSet<_> =
                    sel.cards.iter().map(|&i| &g.obj(i).card.name).collect();
                if names.len() != sel.cards.len() {
                    return Err("请选择名称各不相同的牌".into());
                }
                options.retain(|i| sel.cards.contains(i) || !names.contains(&g.obj(*i).card.name));
            }
            if purpose == Purpose::Dig && g.obj(id).card.name == "Petals of Insight" {
                // The whole group is ordered, or the player can draw instead.
                // Keep every selected card clickable so the order can be changed.
                if min != 0 || max != options.len() || max == 0 {
                    return Err("洞察花瓣的检视范围已变更".into());
                }
                m.kind = "OrderCards";
                m.message = "Choose order of cards to put into the library\nClosest to bottom".into();
                m.card_choices(g, &options, sel, max);
                if sel.cards.is_empty() {
                    m.push("draw-three", "改为抓三张牌",
                        Answer::Submit(Action::PickCards { cards: vec![] }));
                } else if sel.cards.len() == max {
                    m.push("confirm-cards", "确认顺序", Answer::Submit(Action::PickCards {
                        cards: sel.cards.iter().rev().copied().collect(),
                    }));
                }
                return Ok(());
            }
            if max > 0 && !options.is_empty() {
                if purpose == Purpose::Search || g.obj(id).card.name=="Command the Chaff" {
                    options.sort_by_key(|&o| (object_name(g, o), o.0));
                }
                m.kind = "InputSelectCardsFromList";
                m.card_choices(g, &options, sel, max);
            }
            if purpose == Purpose::CostTap {
                if let Some(required) = tap_power_required(g, id) {
                    let total = tap_power(g, &sel.cards);
                    m.message = format!("横置总力量至少为{required}的生物。已选总力量 {total}。");
                    if total < required { return Ok(()); }
                }
            }
            if (min..=max).contains(&sel.cards.len())
                && search_groups::SearchGroup::current(g).is_none_or(|r| r.complete(g, &sel.cards)) {
                let text = if max == 0 || options.is_empty() {
                    "没有可选牌，继续"
                } else if sel.cards.is_empty() {
                    "不选择"
                } else {
                    "确认选择"
                };
                m.push(
                    "confirm-cards",
                    text,
                    Answer::Submit(Action::PickCards {
                        cards: sel.cards.clone(),
                    }),
                );
            }
        }
        _ => return Err("尚未支持的进场请求".into()),
    }
    if m.choices.is_empty() {
        return Err("无选项".into());
    }
    Ok(())
}
