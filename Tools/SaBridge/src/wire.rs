use crate::practice::{self, Answer, Deck, Selection};
#[path = "audit.rs"]
mod audit;
use mtg_engine::decision::Purpose;
use mtg_engine::view::CardView;
use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, Write},
};

#[cfg(test)]
#[path = "modes_tests.rs"]
mod modes_tests;
#[cfg(test)]
#[path = "entry_tests.rs"]
mod entry_tests;
#[cfg(test)]
#[path = "token_identity_tests.rs"]
mod token_identity_tests;
#[cfg(test)]
#[path = "wire_source_tests.rs"]
mod wire_source_tests;
#[cfg(test)]
#[path = "wave_attack.rs"]
mod wave_attack;
#[cfg(test)]
#[path = "wave_cost.rs"]
mod wave_cost;
#[cfg(test)]
#[path = "wave_zone.rs"]
mod wave_zone;
#[cfg(test)]
#[path = "wave_tests.rs"]
pub(crate) mod wave_tests;
#[cfg(test)]
#[path = "burst_tests.rs"]
mod burst_tests;
#[cfg(test)]
#[path = "surge_tests.rs"]
mod surge_tests;
#[cfg(test)]
#[path = "stride_tests.rs"]
mod stride_tests;
#[cfg(test)]
#[path = "leap_tests.rs"]
mod leap_tests;
#[cfg(test)]
#[path = "crest_tests.rs"]
mod crest_tests;
#[cfg(test)]
#[path = "tide_tests.rs"]
mod tide_tests;
#[cfg(test)]
#[path = "brook_tests.rs"]
mod brook_tests;
#[cfg(test)]
#[path = "lunar_tests.rs"]
mod lunar_tests;
#[cfg(test)]
#[path = "supplement_tests.rs"]
mod supplement_tests;
#[cfg(test)]
#[path = "zenith_tests.rs"]
mod zenith_tests;
#[cfg(test)]
#[path = "table_tests.rs"]
pub(crate) mod table_tests;
#[cfg(test)]
#[path = "aurora_tests.rs"]
mod aurora_tests;
#[cfg(test)]
#[path = "dawn_tests.rs"]
mod dawn_tests;
#[cfg(test)]
#[path = "solar_tests.rs"]
mod solar_tests;
#[cfg(test)]
#[path = "orbit_tests.rs"]
mod orbit_tests;
#[cfg(test)]
#[path = "pulse_tests.rs"]
mod pulse_tests;
#[cfg(test)]
#[path = "nova_tests.rs"]
mod nova_tests;
#[cfg(test)]
#[path = "delta_tests.rs"]
mod delta_tests;
#[cfg(test)]
#[path = "river_tests.rs"]
mod river_tests;
#[cfg(test)]
#[path = "cost_tests.rs"]
mod cost_tests;

const REGENT_TRIGGER: &str = "在黯潮龙侯上放置一个+1/+1指示物。";
const PROWESS_TRIGGER: &str = "直到回合结束，此生物得+1/+1。";
const EXTORT_TRIGGER: &str = "敲诈：你可以支付{W/B}。若如此作，每位对手失去1点生命，你获得等量的生命。";

const RETURN_KARLACH:&str="将卡莱琪从坟墓场移回战场。它永久获得「此生物不能进行阻挡。」";
const RETURN_TAPPED: &str = "将此牌横置移回战场。";

// Earthbend queues the return on the new graveyard/exile object. It has
// neither the old permanent's ID nor any printed text about the return.
fn tapped_self_return(ability: &mtg_engine::card::Ability) -> bool {
    use mtg_engine::card::{Defined, Effect, Who};
    let [node] = ability.nodes.as_slice() else { return false };
    !node.optional && node.condition.is_none() && matches!(&node.effect, Effect::Move {
        who: Who::Defined(Defined::Itself), to: mtg_engine::Zone::Battlefield, tapped: true, ..
    })
}

fn public_order_source(view: &Value, id: ObjectId) -> Option<&Value> {
    view["players"].as_array()?.iter().flat_map(|p| {
        ["graveyardCards", "exileCards"].into_iter()
            .flat_map(move |zone| p[zone].as_array().into_iter().flatten())
    }).find(|c| c["id"] == id.0 + 1)
}

// Initiative can put a venture trigger on the stack using the current
// dungeon as its source. That marker has no deck printing and the trigger
// advances the dungeon, rather than repeating the current room's ability.
fn dungeon_trigger(g: &Game, id: ObjectId, ability: Option<&mtg_engine::card::Ability>)
    -> Option<(Value, &'static str)>
{
    let face = practice::dungeon::marker(g, id)?;
    let venture = ability.is_some_and(|a| a.nodes.iter().any(|n| matches!(
        &n.effect, mtg_engine::card::Effect::Seat(e)
            if matches!(e.as_ref(), mtg_engine::card::seat::SeatEffect::Venture { undercity: true, .. })
    )));
    let description = if venture {
        "先制 · 深入地底城域。"
    } else {
        practice::dungeon::description(g, id).unwrap_or("地城房间异能")
    };
    Some((face, description))
}

// Effects created by an ability can trigger through a synthetic command
// object. Use only a host already projected for this seat. Keep the original
// trigger object for ordering, which can contain multiple effects per host.
fn projected_effect_host<'a>(g: &Game, view: &'a Value, id: ObjectId) -> Option<&'a Value> {
    let host = g.effect_host(id);
    if host == id { return None; }
    view["players"].as_array()?.iter()
        .flat_map(|p| p["battlefield"].as_array().into_iter().flatten())
        .find(|face| face["id"] == host.0 + 1)
        .or_else(|| public_order_source(view, host))
}

// A copied legendary permanent can cease to exist before its entry trigger
// gets targets. Its old object has no graveyard successor or token template.
// Require the actual battlefield trigger, never follow a hidden destination.
fn departed_trigger(g: &Game, t: &mtg_engine::state::PendingTrigger) -> bool {
    let obj = g.obj(t.source);
    obj.zone == mtg_engine::Zone::Gone
        && !obj.form.face_down
        && t.ctx.more.as_ref().and_then(|m| m.trigger_index)
            .and_then(|i| obj.def.triggers.get(i))
            .is_some_and(|trigger| trigger.zones == [mtg_engine::Zone::Battlefield])
        && practice::try_printing(&obj.card.name).is_some()
}

// Forced bookkeeping must stay identical in the worker and seeded self-play.
fn automatic_choice(g: &Game, pending: &Decision, who: PlayerId) -> Option<Action> {
    // A simultaneous state-based action may already have removed every legend.
    if let Decision::PickCards { purpose: Purpose::LegendKeep, options, min: 1, max: 1, .. } = pending {
        if !options.is_empty() && options.iter().all(|&id| g.obj(id).zone == mtg_engine::Zone::Gone) {
            return Some(Action::PickCards { cards: vec![options[0]] });
        }
    }
    // The energy picker has already obtained consent, including a zero payment.
    if practice::energy_confirmation(g) {
        return Some(Action::PickOptions { picks: vec![0] });
    }
    if let Decision::PickOptions { purpose: Purpose::TriggerOrder, options, .. } = pending {
        // Repeated identical self boosts on one source have no meaningful order.
        // Still submit every trigger separately so each can be responded to.
        if let Some(mtg_engine::decision::Opt::Source(id)) = options.first() {
            let name = g.obj(*id).card.name.as_str();
            let candidates = trigger_choices(g, who);
            if options.iter().all(|o| o == &options[0])
                && candidates.len() == options.len()
                && candidates.iter().all(|t| {
                    t.source == *id && t.ability == candidates[0].ability
                        && t.ctx.more.as_ref().and_then(|m|m.keyword.as_ref())
                        == candidates[0].ctx.more.as_ref().and_then(|m|m.keyword.as_ref())
                })
                && (name == "Murktide Regent"
                    || practice::CARDS
                        .binary_search_by_key(&name, |p| p.name)
                        .is_ok_and(|idx| !practice::CARDS[idx].self_trigger.is_empty()))
            {
                return Some(Action::PickOptions { picks: (0..options.len()).collect() });
            }
        }
    }
    None
}

// Controlling another player's turn changes who sends the reply, not who
// controls those triggers or their order in SA's APNAP queue.
fn trigger_choices(g: &Game, responder: PlayerId) -> Vec<&mtg_engine::state::PendingTrigger> {
    g.trigger_order_candidates(g.acting_player(responder))
}

// A controlled turn redirects answers. Read only the acting player's hand
// already projected to this responder, never the acting player's whole view.
fn acting_hand(view: &Value, acting: PlayerId) -> &Value {
    &view["players"][acting.0 as usize]["hand"]
}

fn library_option(g: &Game, pending: &Decision, responder: PlayerId, id: ObjectId) -> bool {
    matches!(pending, Decision::PickCards {
        player, purpose: Purpose::Search | Purpose::CastCard | Purpose::Dig, options, ..
    } if *player == responder && options.contains(&id))
        && g.obj(id).zone == mtg_engine::Zone::Library
        && g.obj(id).owner == g.acting_player(responder)
}

fn revealed_discard_option(g: &Game, pending: &Decision, responder: PlayerId, id: ObjectId) -> bool {
    matches!(pending, Decision::PickCards {
        player, purpose: Purpose::Discard, options, ..
    } if *player == responder && options.contains(&id))
        && g.obj(id).zone == mtg_engine::Zone::Hand
        && g.pending_revealed().contains(&id)
}

fn face_ability(name:&str)->&'static str {
    mtgb_sa::specialized(name).unwrap().rules.rsplit("\\n").next().unwrap()
}

// An object may be the source of two simultaneous triggers. Identify the
// effect, never the position in the dialog (the player may reorder it).
fn entry_order_text(name: &str, ability: &mtg_engine::card::Ability) -> Option<&'static str> {
    use mtg_engine::card::{CardType, effects::{digital::DigitalEffect, params::FxpEffect}, filter::valid::{Base, Prop}};
    let node = &ability.nodes.first()?.effect;
    // Different abilities can share their first effect. Use the target
    // constraint or filter, never the current order in the trigger queue.
    match name {
        "Bladecoil Serpent" => return Some(match node {
            Effect::Draw { .. } => "每用两点蓝色法术力施放此咒语，便抓一张牌。",
            Effect::Discard { .. } => "每用两点黑色法术力施放此咒语，每位对手各弃一张牌。",
            _ => "每用两点红色法术力施放此咒语，便得+1/+0并获得践踏与敏捷直到回合结束。",
        }),
        "Nucklavee" => return match ability.slots.first()?.valid.alts.first()?.base {
            Base::Type(CardType::Sorcery) => Some("你可以将坟墓场中的目标红色法术牌移回手上。"),
            Base::Type(CardType::Instant) => Some("你可以将坟墓场中的目标蓝色瞬间牌移回手上。"),
            _ => None,
        },
        "Kroxa, Titan of Death's Hunger" => return Some(if matches!(node, Effect::Sacrifice {..}) {
            "除非它是以逸脱方式施放的，否则牺牲此生物。"
        } else { "每位对手各弃一张牌，未以此法弃掉非地牌的对手各失去3点生命。" }),
        "Explosion of Riches" => return Some("对随机选择的目标对手造成5点伤害。"),
        "Vibrance" => return Some(if matches!(node, Effect::DealDamage {..}) {
            "若施放时支付了两点红色法术力，对任意一个目标造成3点伤害。"
        } else { "若施放时支付了两点绿色法术力，搜寻一张地牌，展示后置于手上，然后洗牌。" }),
        "Eye of Singularity" => {
            let Effect::Fxp(f) = node else { return None };
            let FxpEffect::NoRegen { inner, .. } = f.as_ref() else { return None };
            let Effect::DestroyAll { valid, .. } = inner.as_ref() else { return None };
            let other = !valid.alts.iter().any(|alt| alt.props.iter().any(|p|matches!(p,Prop::NonSupertype(mtg_engine::card::Supertype::Basic))));
            return Some(if other { "消灭与进场永久物同名的其他永久物。它们不能重生。" }
                else { "消灭与其他永久物同名的非基本地永久物。它们不能重生。" });
        }
        "Oasis of Renewal" => {
            let Effect::Fxp(f) = node else { return None };
            let FxpEffect::Digital(inner) = f.as_ref() else { return None };
            let DigitalEffect::Seek { kinds, .. } = inner.as_ref() else { return None };
            let props = &kinds.first()?.as_ref()?.alts.first()?.props;
            return match props.as_slice() {
                [Prop::Type(CardType::Land)] => Some("搜寻一张地牌（随机获取）。"),
                [Prop::NonType(CardType::Land)] => Some("搜寻一张非地牌（随机获取）。"),
                _ => None,
            };
        }
        _ => {}
    }
    use mtg_engine::card::Effect;
    if name == "Stark's Ingenuity" && matches!(node, Effect::PutCounter { kind: mtg_engine::card::CounterKind::P1P1, .. }) {
        return practice::printing(name).self_trigger.lines().find(|s|s.contains("抓一张牌") && s.contains("+1/+1"));
    }
    match (name,node) {
        ("Conclave Sledge-Captain",Effect::PutCounter{..})=>return Some("后援1 · 在目标生物上放置一个+1/+1指示物。"),
        ("Evercoat Ursine",Effect::Flow(_))=>return Some("掩蔽3 · 检视牌库顶三张牌，牌面朝下放逐其中一张。"),
        ("Consumed by History",Effect::Tail(_))=>return Some("本回合死去的非衍生物生物永久获得破坟{5}。"),
        _=>{}
    }
    if name=="Call Forth the Tempest" {return Some("倾曳");}
    match (name, node) {
        ("Cacophony Unleashed", Effect::DestroyAll { .. }) => return Some("若你施放过此结界，消灭所有非结界生物。"),
        ("Cacophony Unleashed", _) => return Some("直到回合结束，此结界成为具有威慑和死触的6/6传奇梦魇／神生物。"),
        ("Tresserhorn's Lord, Returned", Effect::Draw { .. }) => return Some("每当你牺牲一个生物时，抓一张牌。"),
        ("Tresserhorn's Lord, Returned", _) => return Some("牺牲三个生物，支付3点生命并让目标对手抓三张牌，否则牺牲此生物。"),
        ("Uro, Titan of Nature's Wrath", Effect::Sacrifice { .. }) => return Some("除非它是以逸脱方式施放的，否则牺牲此生物。"),
        ("Uro, Titan of Nature's Wrath", _) => return Some("获得3点生命，抓一张牌，然后你可以将一张地牌从手上放进战场。"),
        ("Siege Rhino", Effect::LoseLife { .. }) => return Some("每位对手各失去3点生命，你获得3点生命。"),
        ("Celebrate the Mountain-king", Effect::Tail(_)) => return practice::printing(name).self_trigger.lines().find(|s|s.contains("放逐")),
        ("Celebrate the Mountain-king", Effect::Flow(_)) => return practice::printing(name).self_trigger.lines().find(|s|s.contains("募兵")),
        ("Sigardian Evangel", Effect::Obj(_)) => return practice::printing(name).self_trigger.lines().find(|s|s.contains("幻变")),
        ("Sigardian Evangel", Effect::Tap { .. }) => return practice::printing(name).self_trigger.lines().find(|s|s.contains("横置")),
        ("Sigardian Evangel", Effect::Discard { .. }) => return Some("弃掉以此法幻变的牌。"),
        ("Zodiark, Umbral God", Effect::PutCounter { kind: mtg_engine::card::CounterKind::P1P1, .. }) => return practice::printing(name).self_trigger.lines().find(|s|s.contains("+1/+1")),
        ("Crypt Champion", Effect::Tail(_)) => return Some("每位牌手将一张法术力值不大于3的生物牌从自己的坟墓场移回战场。"),
        ("Crypt Champion" | "Squealing Devil", Effect::Sacrifice { .. }) => return Some("若未支付所需颜色的法术力，则牺牲此生物。"),
        ("Squealing Devil", Effect::Keyword(_)) => return Some("你可以支付{X}。若如此作，目标生物得+X/+0直到回合结束。"),
        _ => {}
    }
    if name=="Stormfront Riders" && matches!(node, Effect::Token { .. }) {
        return practice::printing(name).self_trigger.lines().find(|s|s.contains("士兵"));
    }
    if name == "Hexgold Sledge" {
        let tag=if matches!(node, Effect::Obj(_)){"幻变"}else{"秘罗万岁"};
        return practice::printing(name).self_trigger.lines().find(|s|s.contains(tag));
    }
    if name == "Soulblade Renewer" {
        let prefix = if matches!(node, Effect::Seat(_)) { "与灵刃腐化师" } else { "当此生物" };
        return practice::printing(name).self_trigger.lines().find(|s|s.starts_with(prefix));
    }
    if matches!(name, "Exocrine" | "Zoanthrope" | "Sporocyst") {
        let prefix = if matches!(node, Effect::Draw { .. }) { "贪食" } else {
            match name { "Exocrine"=>"生物等离子齐射", "Sporocyst"=>"孢子烟囊", _=>"亚空间爆裂" }
        };
        return practice::printing(name).self_trigger.lines().find(|s|s.starts_with(prefix));
    }
    if name == "Merchant of Venom" && matches!(node, Effect::PutCounter { .. }) {
        return Some("在此生物上放置一个 +1/+1 指示物");
    }
    if name == "Dreadhound" && matches!(node, Effect::LoseLife { .. }) {
        return practice::printing(name).self_trigger.lines().find(|s|s.starts_with("每当") && s.contains("失去1点生命"));
    }
    if name == "Demon of Dark Schemes" && matches!(node, Effect::PutCounter { .. }) {
        return practice::printing(name).self_trigger.lines().find(|s|s.starts_with("每当") && s.contains("{E}"));
    }
    if name == "Phlage, Titan of Fire's Fury" {
        let tag = match node {
            Effect::Sacrifice { .. } => "牺牲",
            Effect::DealDamage { .. } => "造成3点伤害",
            _ => return None,
        };
        return practice::printing(name).self_trigger.lines().find(|line| line.contains(tag));
    }
    if name == "They Came from the Pipes" && matches!(node, Effect::Draw { .. }) {
        return practice::printing(name).self_trigger.lines().find(|line| line.contains("抓一张牌"));
    }
    if name == "Reckless Blaze" && matches!(node, Effect::AddMana { .. }) {
        return Some("每当一个由你操控且以此法受过伤害的生物于本回合中死去时，加{R}。");
    }
    let (index, expected) = match (name, node) {
        ("Hag Hedge-Mage", Effect::Discard { .. }) => (0, "弃一张牌"),
        ("Hag Hedge-Mage", _) => (1, "牌库顶"),
        ("Palace Jailer", Effect::Obj(_)) => (0, "成为君主"),
        ("Palace Jailer", _) => (1, "放逐"),
        ("Patagia Viper", Effect::Token { .. }) => (0, "蛇"),
        ("Patagia Viper", Effect::Sacrifice { .. }) => (1, "牺牲"),
        ("Azorius Herald", Effect::GainLife { .. }) => (0, "获得4点生命"),
        ("Court Hussar", Effect::Dig { .. }) => (0, "检视"),
        ("Plaxmanta", Effect::PumpAll { .. }) => (0, "帷幕"),
        ("Azorius Herald" | "Court Hussar" | "Plaxmanta", _) => (1, "牺牲"),
        ("Inventor's Axe", Effect::PutCounter { .. }) => (0, "能量"),
        ("Inventor's Axe", _) => (1, "贴附"),
        ("Marsh Crocodile" | "Razing Snidd", Effect::Tail(_)) => (0, "移回"),
        ("Marsh Crocodile", _) => (1, "弃一张牌"),
        ("Sawtooth Loon", Effect::Tail(_)) => (0,"移回"),
        ("Sawtooth Loon", _) => (1,"抓两张牌"),
        ("Razing Snidd", _) => (1, "牺牲"),
        ("Prison Realm", Effect::Tail(_)) => (0, "放逐"),
        ("Prison Realm", _) => (1, "占卜"),
        ("Worldspine Wurm", Effect::Token { .. }) => (0,"派出"),
        ("Worldspine Wurm", Effect::Move { to: mtg_engine::Zone::Library, .. }) => (1,"牌库"),
        ("Sparkcaster", Effect::DealDamage { .. }) => (1, "造成1点伤害"),
        ("Stonecloaker", Effect::Move { to: mtg_engine::Zone::Exile, .. }) => (1, "坟墓场"),
        ("Sparkcaster" | "Stonecloaker", Effect::Tail(_)) => (0, "移回"),
        ("Static Net", Effect::GainLife { .. }) => (1, "获得2点生命"),
        ("Lassoed by the Law", Effect::Token { .. }) => (1, "佣兵"),
        ("Static Net" | "Lassoed by the Law", Effect::Tail(_)) => (0, "放逐"),
        _ => return None,
    };
    practice::printing(name).self_trigger.lines()
        .filter(|line| line.starts_with('当'))
        .nth(index)
        .filter(|line| line.contains(expected))
}

fn trigger_text(p: &practice::Printing, ctx: &mtg_engine::state::TriggerCtx) -> Option<&'static str> {
    use mtg_engine::card::Keyword as K;
    let keyword = ctx.more.as_ref()?.keyword.as_ref()?;
    if let (Some(chain), Some(tag)) = (p.chain, keyword_id(keyword)) {
        if let Some((_, text)) = chain.trigger_texts.iter().find(|t| t.0 == tag) {
            return Some(*text);
        }
    }
    // Keep the existing printed wording. The fallback describes keywords
    // supplied by another permanent, including a lord affecting itself.
    if p.script.lines().any(|line| matches!((keyword, line),
        (K::Exalted, "K:Exalted") | (K::Provoke, "K:Provoke") |
        (K::Flanking, "K:Flanking") | (K::Frenzy(1), "K:Frenzy:1") |
        (K::Poisonous(1), "K:Poisonous:1"))) {
        return None;
    }
    match keyword {
        K::Ward(_) if !p.script.lines().any(|line| line.starts_with("K:Ward:")) =>
            practice::ward_price(ctx).map(|price| match price {
                practice::WardPrice::OneMana => "守护 {1}",
                practice::WardPrice::TwoMana => "守护 {2}",
                practice::WardPrice::ThreeMana => "守护 {3}",
                practice::WardPrice::TwoLife => "守护～支付2点生命。",
                practice::WardPrice::ThreeLife => "守护～支付3点生命。",
            }),
        K::Provoke => Some(practice::PROVOKE_TEXT),
        K::Exalted => Some("颂威：单独进攻的生物得+1/+1直到回合结束。"),
        K::Frenzy(1) => Some("狂热1：此生物得+1/+0直到回合结束。"),
        K::Poisonous(1) => Some("有毒1：该牌手得到一个中毒指示物。"),
        K::Flanking => Some("侧面攻击：阻挡它的该生物得-1/-1直到回合结束。"),
        _ => None,
    }
}

fn is_extort(ctx: &mtg_engine::state::TriggerCtx) -> bool {
    matches!(ctx.more.as_ref().and_then(|m| m.keyword.as_ref()), Some(mtg_engine::card::Keyword::Extort))
}

fn is_prowess(ctx: &mtg_engine::state::TriggerCtx) -> bool {
    matches!(
        ctx.more.as_ref().and_then(|m| m.keyword.as_ref()),
        Some(mtg_engine::card::Keyword::Prowess)
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    // Only the local replay client constructs this field. Live matches and
    // ordinary replay playback never allocate checkpoints or change seats.
    replay_branch: Option<ReplayBranch>,
    #[serde(default)]
    session_options: practice::SessionOptions,
    expedition: Option<practice::expedition::Expedition>,
    puzzle: Option<practice::puzzle::Puzzle>,
    session: String,
    seed: i64,
    #[serde(default)]
    format_id: Option<String>,
    #[serde(default)]
    two_headed_giant: bool,
    #[serde(default)]
    no_shuffle: bool,
    #[serde(default)]
    use_ante: bool,
    #[serde(default)]
    commander_event: Option<String>,
    // Legacy local probes omitted both fields and always used an AI in seat two.
    #[serde(default)]
    ai_seats: Option<Vec<u8>>,
    #[serde(default)]
    ai_seat: Option<u8>,
    first_player_seat: u8,
    starting_life: i32,
    decks: Vec<Deck>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    #[serde(rename = "type")]
    kind: String,
    session: String,
    #[serde(default)]
    seat: u8,
    #[serde(default)]
    request_id: u64,
    option: Option<String>,
    #[serde(default)]
    hero_handoff: bool,
    order: Option<Vec<u32>>,
}
fn phase(step: Step) -> &'static str {
    match step {
        Step::Untap => "UNTAP",
        Step::Upkeep => "UPKEEP",
        Step::Draw => "DRAW",
        Step::Main1 => "MAIN1",
        Step::BeginCombat => "COMBAT_BEGIN",
        Step::DeclareAttackers => "COMBAT_DECLARE_ATTACKERS",
        Step::DeclareBlockers => "COMBAT_DECLARE_BLOCKERS",
        Step::FirstStrikeDamage | Step::CombatDamage => "COMBAT_DAMAGE",
        Step::EndCombat => "COMBAT_END",
        Step::Main2 => "MAIN2",
        Step::End => "END_OF_TURN",
        Step::Cleanup => "CLEANUP",
    }
}
fn keyword_id(keyword: &mtg_engine::card::Keyword) -> Option<&'static str> {
    use mtg_engine::card::Keyword::*;
    Some(match keyword {
        Flying => "FLYING",
        Flash => "FLASH",
        Reach => "REACH",
        Trample => "TRAMPLE",
        Vigilance => "VIGILANCE",
        Haste => "HASTE",
        Prowess => "PROWESS",
        FirstStrike => "FIRST_STRIKE",
        DoubleStrike => "DOUBLE_STRIKE",
        Deathtouch => "DEATHTOUCH",
        Lifelink => "LIFELINK",
        Defender => "DEFENDER",
        Landwalk(_) | LandwalkValid(_) => "LANDWALK",
        Echo(_) => "ECHO",
        Afterlife(_) => "AFTERLIFE",
        Extort => "EXTORT",
        CumulativeUpkeep(_) => "CUMULATIVE_UPKEEP",
        Fear => "FEAR",
        Intimidate => "INTIMIDATE",
        Horsemanship => "HORSEMANSHIP",
        Menace => "MENACE",
        Hexproof => "HEXPROOF",
        Shroud => "SHROUD",
        Protection(_) | ProtectionFrom(..) => "PROTECTION",
        Indestructible => "INDESTRUCTIBLE",
        Infect => "INFECT",
        Wither => "WITHER",
        Toxic(_) => "TOXIC",
        Shadow => "SHADOW",
        Exalted => "EXALTED",
        BattleCry => "BATTLE_CRY",
        Training => "TRAINING",
        Dethrone => "DETHRONE",
        Melee => "MELEE",
        Afflict(_) => "AFFLICT",
        Bushido(_) => "BUSHIDO",
        Rampage(_) => "RAMPAGE",
        Flanking => "FLANKING",
        Renown(_) => "RENOWN",
        Evolve => "EVOLVE",
        Undying => "UNDYING",
        Persist => "PERSIST",
        Scavenge(_) => "SCAVENGE",
        Unearth(_) => "UNEARTH",
        Embalm(_) => "EMBALM",
        Eternalize(_) => "ETERNALIZE",
        Madness(_) => "MADNESS",
        Mentor => "MENTOR",
        Ward(_) => "WARD",
        Myriad => "MYRIAD",
        Banding => "BANDING",
        Phasing => "PHASING",
        Devoid => "DEVOID",
        Fading(_) => "FADING",
        Vanishing(_) => "VANISHING",
        Outlast(_) => "OUTLAST",
        Dash(_) => "DASH",
        Bloodthirst(_) => "BLOODTHIRST",
        Unleash => "UNLEASH",
        Riot => "RIOT",
        Skulk => "SKULK",
        Prototype(..) => "PROTOTYPE",
        Affinity(..) => "AFFINITY",
        _ => return None,
    })
}
// An Aura can change more than P/T and keywords. Re-read the final layers
// while attached, retaining the printed identity for the inspector and art.
fn continuous_creature(g: &Game, id: ObjectId, view: &mut Value, attached: bool) {
    use mtg_engine::mana::Color;
    let state = g.characteristics(id);
    let printed = &g.obj(id).def;
    let animated = !printed.types.has(mtg_engine::card::CardType::Creature)
        && (state.types.has_subtype("Bird") || printed.types.has(mtg_engine::card::CardType::Land));
    if (attached || animated || printed.name == "Skinshifter" || g.pizza_enabled() && state.types.has_subtype("Turtle")) && state.types != printed.types {
        let parts: Vec<_> = state.types.supertypes.iter().map(|t| format!("{t:?}"))
            .chain(state.types.types.iter().map(|t| format!("{t:?}")))
            .chain(state.types.subtypes.iter().cloned()).collect();
        if view.get("originalType").is_none() {
            view["originalType"] = view["currentType"].clone();
        }
        view["currentType"] = parts.join(" ").into();
    }
    if state.colors != printed.colors {
        let mask = |colors: &[Color]| colors.iter().fold(0, |m, c| m | match c {
            Color::W => 1, Color::U => 2, Color::B => 4, Color::R => 8, Color::G => 16,
        });
        view["originalColors"] = mask(&printed.colors).into();
        view["currentColors"] = mask(&state.colors).into();
        view["hasColorBaseline"] = true.into();
    }
    if state.abilities_removed && view.get("originalRules").is_none() {
        view["originalRules"] = view["currentRules"].clone();
        // A type-changing Aura may remove the printed text and grant a new
        // mana ability in the same layer. Use the final grant, not the Aura name.
        let tap_for_colorless = state.types.has(mtg_engine::card::CardType::Land)
            && state.granted.iter().any(|grant| matches!(grant,
                mtg_engine::card::activated::Granted::Mana(m)
                    if m.amount == 1 && m.cost.tap && m.cost.parts.is_empty()
                        && m.cost.mana == Default::default()
                        && matches!(m.produce, mtg_engine::card::ManaProduce::Colorless)));
        view["currentRules"] = if tap_for_colorless { "{T}: Add {C}." } else { "" }.into();
    }
    if attached && state.name != g.obj(id).card.name {
        view["originalName"] = g.obj(id).card.name.clone().into();
        if state.name == "Legitimate Businessperson" {
            view["name"] = "合法商人".into();
        }
    }
}

fn modal_face(view: &mut Value, back: bool, printed: bool) {
    view["backFace"] = back.into();
    view["stateName"] = if back { "Backside" } else { "Original" }.into();
    if printed {
        view["originalName"] = view["name"].clone();
        view["originalType"] = view["currentType"].clone();
        view["originalRules"] = view["currentRules"].clone();
        view["originalManaCost"] = view["manaCost"].clone();
    }
}

// A chooser previews the reverse without changing the physical card or its
// printed front. Only the object that actually enters play has a new baseline.
fn modal_choice(opt: &mut Value, source: &Value, p: &practice::Printing, back: bool) {
    let mut face = source.clone();
    if back {
        face["name"] = p.modal.unwrap().name.into();
        face["currentType"] = "Land".into();
        face["currentRules"] = p
            .face_script(true)
            .lines()
            .find_map(|l| l.strip_prefix("Oracle:"))
            .unwrap()
            .into();
        face["manaCost"] = "no cost".into();
        face["land"] = true.into();
        face["creature"] = false.into();
        face["power"] = 0.into();
        face["toughness"] = 0.into();
        face["keywords"] = json!([]);
        modal_face(&mut face, true, false);
    }
    opt["faceKind"] = if back { "mdfc-back" } else { "mdfc-front" }.into();
    opt["castingFace"] = face;
}

// Preview only the selected casting face. Hand identity, ownership and
// printing key stay bound to the physical card.
// A graveyard preview retains the physical printing key and object id.
fn aligned_spell_face(view: &mut Value, p: &mtgb_sa::Printing) {
    let script = p.face_script(true);
    let field = |key: &str| script.lines().find_map(|line| line.strip_prefix(key)).unwrap_or("");
    view["name"] = field("Name:").into();
    view["currentRules"] = practice::reverse(p, "SideRules").unwrap().into();
    view["currentType"] = field("Types:").into();
    view["manaCost"] = field("ManaCost:").split_whitespace()
        .map(|symbol| format!("{{{symbol}}}")).collect::<String>().into();
    view["land"] = false.into();
    view["creature"] = false.into();
    view["power"] = 0.into();
    view["toughness"] = 0.into();
}

fn reverse_preview(face: &mut Value, p: &practice::Printing) {
    let script = p.face_script(true);
    let field = |k: &str| script.lines().find_map(|l|l.strip_prefix(k)).unwrap_or("");
    face["name"] = field("Name:").into();
    face["currentType"] = field("Types:").into();
    face["currentRules"] = practice::reverse(p, "ReverseRules").unwrap().into();
    face["manaCost"] = field("ManaCost:").split_whitespace()
        .map(|v| format!("{{{v}}}")).collect::<String>().into();
    face["creature"] = field("Types:").split_whitespace().any(|v|v=="Creature").into();
    let pt = field("PT:").split_once('/').unwrap_or(("0","0"));
    face["power"] = pt.0.parse::<i32>().unwrap_or_default().into();
    face["toughness"] = pt.1.parse::<i32>().unwrap_or_default().into();
    face["keywords"] = json!([]);
    modal_face(face, true, false);
}

fn siege_preview(g: &Game, ids: &practice::Printings, id: ObjectId, viewer: PlayerId) -> Value {
    // Show the spell that will go on the stack; leave the actual public exile card front up.
    let mut face = card(g, ids, &g.card_view_for(id, viewer), "Exile");
    reverse_preview(&mut face, practice::printing(&g.obj(id).card.name));
    face["battle"] = false.into();
    face["manaCost"] = "no cost".into();
    face
}

fn token_expiry(source: &practice::Printing) -> Option<&'static str> {
    match source.chain?.target {
        "make_vampire" | "quantity_humans" | "quantity_wall" | "payment_dead" => Some("在下一个结束步骤开始时牺牲以此法派出的衍生物。"),
        "make_cats" | "quantity_exile" => Some("在下一个结束步骤开始时放逐以此法派出的衍生物。"),
        _ => None,
    }
}

fn delayed_peek_draw(source: &practice::Printing) -> bool {
    source
        .activation
        .is_some_and(|a| a.sacrifices_source && matches!(a.effect, practice::Activation::Peek(_)))
}

const COPY_SACRIFICE: &str = "在结束步骤开始时，牺牲此衍生物。";

fn fleeting_copy(g:&Game, mut id:ObjectId)->bool {
    while let Some(parent)=g.copied_permanent(id) {
        if g.clone_origin(id).is_some_and(|src| matches!(g.obj(src).card.name.as_str(),
            "Electroduplicate" | "Kindle the Inner Flame")) {return true;}
        id=parent;
    }
    false
}

// The Unity inspector needs the two physical fronts as read-only previews.
// A copy of the combined face, a transformed card or a mutate pile is not a
// pair. Follow each real component's zone history to retain its exact edition.
fn meld_components(g: &Game, ids: &practice::Printings, id: ObjectId) -> Option<Value> {
    let parts = g.merged_cards(id);
    if parts.len() != 2 {
        return None;
    }
    let mut fronts = Vec::with_capacity(2);
    for part in parts {
        let origin = part.origin?;
        if part.token || part.def.layout != mtg_engine::card::Layout::Meld {
            return None;
        }
        fronts.push(json!({
            "id": origin.0 + 1, "name": part.def.name, "ownerSeat": part.owner.0 + 1,
            "printingKey": ids.key(g, origin), "zone": "MeldComponent", "componentPreview": true,
            "stateName": "Original", "backFace": false, "faceDown": false
        }));
    }
    Some(Value::Array(fronts))
}

fn card(g: &Game, ids: &practice::Printings, c: &CardView, zone: &str) -> Value {
    if g.expedition_trait(c.id) {
        let p=practice::printing(&c.name);
        let item=p.name.starts_with("Gonti Curio");
        return json!({"id":c.id.0+1,"zone":"Command","ownerSeat":c.owner.0+1,"controllerSeat":c.owner.0+1,
            "name":p.zh,"originalName":p.name,"currentType":if item {"物品"}else{"特质"},
            "rules":p.self_trigger,"currentRules":p.self_trigger,"printingKey":""});
    }
    if g.agenda_hidden(c.id) {
        // Shared stack, logs and previews cannot infer a hidden agenda from a
        // physical key. Only the owner-specific command projection adds detail.
        return json!({"id":c.id.0+1,"name":"隐藏议程","zone":"Command","markerKind":"conspiracy",
            "ownerSeat":c.owner.0+1,"faceDown":true,"printingKey":"","namedCards":[],"currentType":"Conspiracy"});
    }
    if zone=="Exile" && c.face_down {
        // Build the public version from scratch. Never send printed values for an unknown card.
        if c.real_name.is_none(){
            return json!({"id":c.id.0+1,"name":"面朝下的牌","ownerSeat":c.owner.0+1,
                "faceDown":true,"printingKey":"","zone":"Exile","manaCost":"","keywords":[]});
        }
        let mut visible=g.card_view(c.id);
        visible.face_down=false;
        let mut known=card(g,ids,&visible,"Exile");
        known["faceDown"]=true.into();
        known["knownFacePrintingKey"]=ids.key(g,c.id).into();
        known["knownFaceName"]=practice::printing(&g.obj(c.id).card.name).zh.into();
        return known;
    }
    if c.name=="全知全能徽记" && zone=="Command" {
        return json!({"id":c.id.0+1,"name":c.name,"zone":zone,"ownerSeat":c.owner.0+1,
            "controllerSeat":c.controller.0+1,"emblem":true,"markerKind":"emblem",
            "rules":"你可以从手上施放咒语，且不支付其法术力费用。\n加{W}{U}{B}{R}{G}。每回合只能启动一次。"});
    }
    if matches!(c.name.as_str(),practice::HERO_EMBLEM|practice::BEAST_EMBLEM|practice::OKO_EMBLEM) {
        let (name, source, rules) = if c.name==practice::OKO_EMBLEM { ("仙灵领主瓯柯的徽记","Oko, Lord of the Fae",practice::OKO_UPKEEP) } else if c.name==practice::BEAST_EMBLEM {
            (practice::BEAST_NAME,practice::GARRUK,practice::BEAST_TRIGGER)
        } else { (practice::EMBLEM_NAME,practice::HERO,practice::EXILE) };
        let host = g.effect_host(c.id);
        return json!({"id":c.id.0+1,"name":name,"zone":"Command",
            "ownerSeat":c.owner.0+1,"emblem":true,"markerKind":"emblem",
            "effectSourceName":source,"effectSourcePrintingKey":ids.key(g,host),
            "currentType":"徽记","currentRules":rules});
    }
    if let Some(spell)=practice::prepare_bridge::display(g,ids,c.id,zone){return spell}
    let token = ids.tokens.get(&c.id);
    let mut modal = false;
    let mut flip_cost = None;
    let mut aligned_rules = None;
    let script = match token {
        Some((_, spec)) => spec.script,
        None => {
            let p = practice::printing(&g.obj(c.id).card.name);
            modal = !c.face_down && (p.modal.is_some() || practice::reverse(p, "ReverseName").is_some());
            if !c.face_down && !modal && p.name == c.name {
                aligned_rules = if practice::table_live::auxiliary(g,c.id) {Some(p.self_trigger)}
                    else {practice::reverse(p, "AlignedRules")};
            }
            if p.name=="Garbage Elemental" {
                aligned_rules=match ids.key(g,c.id) {
                    "UST/82c"=>Some("战嚎\n当垃圾元素进战场时，掷两枚六面骰。派出若干个1/1红色鬼怪衍生生物，其数量等同于两次结果之差。"),
                    "UST/82d"=>Some("倾曳\n当垃圾元素进战场时，掷一枚六面骰。垃圾元素对目标对手造成等同于掷骰结果的伤害。"),
                    _=>aligned_rules,
                };
                mtgb_sa::table_script(ids.key(g,c.id)).unwrap_or(p.script)
            }else if let Some(face)=mtgb_sa::specialized(&g.obj(c.id).card.name){
                face.script
            }else if modal {
                // Flip cards have one physical face. The top half's mana cost
                // remains in force when the lower half is active (CR 710.1c).
                if c.back_face && p.script.lines().any(|line| line == "AlternateMode:Flip") {
                    flip_cost = p.face_script(false).lines().find_map(|l| l.strip_prefix("ManaCost:"));
                }
                p.face_script(c.back_face || p.name != g.obj(c.id).card.name)
            } else {
                p.script
            }
        }
    };
    let land = g.obj(c.id).def.types.has(mtg_engine::card::CardType::Land);
    let field = |k: &str| script.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
    let prototype = script.lines().find_map(|line| line.strip_prefix("K:Prototype:"))
        .filter(|_| g.obj(c.id).def.mana_cost != g.obj(c.id).card.mana_cost)
        .and_then(|data| data.split(':').next());
    let cost = if modal && (land || flip_cost.unwrap_or_else(|| field("ManaCost:")) == "no cost") {
        "no cost".to_owned()
    } else if land || token.is_some() {
        String::new()
    } else {
        prototype.or(flip_cost).unwrap_or_else(|| field("ManaCost:"))
            .split_whitespace()
            .map(|m| match m.as_bytes() {
                [a, b] if b"WUBRG".contains(a) && b"WUBRGP".contains(b) => {
                    format!("{{{}/{}}}", *a as char, *b as char)
                }
                _ => format!("{{{m}}}"),
            })
            .collect()
    };
    let combat = g.combat.as_ref();
    let defender = combat
        .and_then(|b| b.attackers.iter().find(|(id, _)| *id == c.id))
        .map(|(_, t)| practice::defender_key(*t));
    let blocks: Vec<u32> = combat
        .into_iter()
        .flat_map(|b| b.blocks.iter())
        .filter(|(b, _)| *b == c.id)
        .map(|(_, a)| a.0 + 1)
        .collect();
    // Unity links the casting preview to stackItem.source.id. Keep just this
    // visual link; the stack entry ID and every SA action still use the new object.
    let display = if zone == "Stack" {
        g.obj(c.id).moved_from.unwrap_or(c.id)
    } else {
        c.id
    };
    // Multiple protection qualities share the existing battlefield marker.
    let mut keywords = Vec::new();
    for key in c.keywords.iter().filter_map(keyword_id) {
        if !keywords.contains(&key) {
            keywords.push(key);
        }
    }
    // Printed P/T remains available on unstationed Spacecraft, Vehicles and
    // permanents that have lost Creature. Only the live type determines the lane.
    let on_field = zone == "Battlefield" && g.obj(c.id).zone == mtg_engine::Zone::Battlefield;
    let creature = if on_field { g.is_creature(c.id) } else { c.power.is_some() };
    let mut result = json!({"id":display.0+1, "name":c.name, "printingKey":if token.is_some(){""}else{ids.key(g, c.id)}, "zone":zone,
        "ownerSeat":c.owner.0+1, "land":land, "creature":creature, "tapped":c.tapped,
        "power":c.power.unwrap_or(0),"toughness":c.toughness.unwrap_or(0),"damage":c.damage,
        "manaCost":cost, "currentType":field("Types:"),"currentRules":aligned_rules.unwrap_or_else(|| field("Oracle:")),
        "keywords":keywords,
        "namedCards":if zone=="Battlefield" && !c.face_down {g.memory(c.id).map(|m|m.named.as_slice()).unwrap_or_default()}else{&[]},
        "hasSicknessState":on_field && creature,"summoningSick":on_field && creature && g.summoning_sick_for_abilities(c.id),
        "attacking":defender.is_some(),"defenderKind":defender.map_or("player",|d|d.0),"defenderId":defender.map_or(0,|d|d.1),
        "blocking":!blocks.is_empty(),"blockedAttackerIds":blocks});
    if !c.face_down && matches!(zone, "Battlefield" | "Stack" | "Exile" | "Graveyard" | "Command") {
        let applied = g.stickers_on(c.id);
        if !applied.is_empty() {
            result["appliedStickers"] = json!(applied.iter()
                .map(|s| practice::entry_followup::sticker_detail(&s.spec)).collect::<Vec<_>>());
        }
    }
    if zone=="Battlefield" && !c.face_down {
        if let Some(slot) = g.contraption_sprocket(c.id) {
            result["contraption"] = true.into();
            result["sprocket"] = slot.into();
        }
        let lights = g.attraction_lights(c.id);
        if !lights.is_empty() {
            result["attraction"] = true.into();
            result["attractionLights"] = json!(lights);
        }
    }
    if !c.face_down {
        if let Some(face)=mtgb_sa::specialized(&g.obj(c.id).card.name){
            result["stateName"]=face.state.into();
            result["currentRules"]=face.rules.into();
        }
    }
    use mtg_engine::card::Keyword as K;
    let parameter = |k: &K| match k {
        K::Toxic(n) => Some(format!("TOXIC:{n}")),
        K::Afflict(n) => Some(format!("AFFLICT:{n}")),
        K::Bushido(n) => Some(format!("BUSHIDO:{n}")),
        K::Rampage(n) => Some(format!("RAMPAGE:{n}")),
        K::Renown(n) => Some(format!("RENOWN:{n}")),
        _ => None,
    };
    if c.keywords.contains(&mtg_engine::card::Keyword::Devoid) {
        result["currentColors"] = 0.into();
        result["originalColors"] = 0.into();
        result["hasColorBaseline"] = true.into();
    }
    let details: Vec<_> = c.keywords.iter().filter_map(parameter).collect();
    if !details.is_empty() && !c.face_down {
        let original: Vec<_> = g
            .obj(c.id)
            .def
            .keywords
            .iter()
            .filter_map(parameter)
            .collect();
        result["originalKeywordDetails"] = json!(original);
        result["currentKeywordDetails"] = json!(details);
    }
    if modal {
        let p = practice::printing(&g.obj(c.id).card.name);
        let back = c.back_face || p.name != g.obj(c.id).card.name;
        if let Some(text) = practice::reverse(p,"ReverseRules") {
            result["currentRules"] = if back {text} else {p.self_trigger}.into();
        }
        modal_face(&mut result, back, true);
        if flip_cost.is_some() {
            result["stateName"] = "Flipped".into();
            result["backFace"] = false.into();
        }
        if zone == "Battlefield" && land {
            result["hasCurrentLandState"] = true.into();
        }
    }
    if let Some((key, spec)) = token {
        result["token"] = true.into();
        // The existing arena expands a pile for individual choices and combat.
        result["stackableStateKnown"] = true.into();
        result["stackablePermanent"] = (zone == "Battlefield").into();
        result["stackableSupport"] = (zone == "Battlefield" && c.power.is_none()).into();
        result["tokenSourcePrintingKey"] = (*key).into();
        // The token template uses a color-qualified internal identifier.
        // MTGB links the illustration and display text by the printed subtype.
        if spec.key == "ur_1_1_elemental" && c.name == "Blue and Red Elemental Token" {
            result["name"] = "Elemental Token".into();
        }
        result["currentRules"] = spec.keywords.into();
        if key.is_empty() && spec.key=="r_4_4_dragon_flying" && c.keywords.contains(&mtg_engine::card::Keyword::MobilizeN(3)){
            result["currentRules"]="飞行、敏捷、动员3".into();
        }
        result["currentColors"] = spec.colors.into();
        result["originalColors"] = spec.colors.into();
        result["hasColorBaseline"] = true.into();
    } else if g.clone_origin(c.id).is_some_and(|src|g.clan_board(src)) {
        result["token"]=true.into();
        result["tokenSourcePrintingKey"]=ids.key(g,c.id).into();
        result["currentColors"]=8.into();
        let base=result["currentType"].as_str().unwrap_or_default();
        if !base.contains("Dragon"){result["currentType"]=format!("{base} Dragon").into();}
        let rules=result["currentRules"].as_str().unwrap_or_default();
        if !rules.contains("飞行"){result["currentRules"]=format!("飞行\n{rules}").trim().into();}
    } else if g.obj(c.id).token && (script.contains("\nK:Squad:") || practice::expedition::squad(g,c.id)) {
        result["token"]=true.into();
        result["tokenSourcePrintingKey"]=ids.key(g,c.id).into();
    } else if g.obj(c.id).token && (script.contains("K:Embalm:") || script.contains("K:Eternalize:")) {
        let color=if script.contains("K:Embalm:") {1} else {4};
        result["token"]=true.into();
        result["manaCost"]="".into();
        result["tokenSourcePrintingKey"]=ids.key(g,c.id).into();
        result["currentType"]=format!("{} Zombie",field("Types:")).into();
        result["currentColors"]=color.into();
        result["originalColors"]=color.into();
        result["hasColorBaseline"]=true.into();
    }
    if g.obj(c.id)
        .def
        .types
        .has(mtg_engine::card::CardType::Planeswalker)
    {
        result["planeswalker"] = true.into();
        let loyalty = c
            .counters
            .iter()
            .find(|(kind, _)| *kind == mtg_engine::card::CounterKind::loyalty())
            .map_or(0, |(_, n)| *n);
        result["loyalty"] = loyalty.into();
    }
    let mut counters = vec![];
    for (kind, n) in &c.counters {
        use mtg_engine::card::CounterKind;
        if *n <= 0 {
            continue;
        }
        match kind {
            CounterKind::Named(k) if matches!(k.as_str(), "LOYALTY" | "LORE" | "DEFENSE") => {
                let label=match k.as_str() { "LOYALTY"=>"忠诚", "LORE"=>"学问", _=>"布防" };
                counters.push(json!({"kind":k,"label":label,"count":n}));
            }
            CounterKind::P1P1 => counters.push(json!({"kind":"P1P1","label":"+1/+1","count":n})),
            CounterKind::M1M1 => counters.push(json!({"kind":"M1M1","label":"-1/-1","count":n})),
            CounterKind::Named(k) if k == "TIME" || k == "FADE" => {
                counters.push(json!({"kind":k,"label":if k=="TIME" {"计时"} else {"消退"},"count":n}));
            }
            CounterKind::Named(k) if k=="LEVEL" => counters.push(json!({"kind":k,"label":"等级","count":n})),
            CounterKind::Named(k) if k=="KI" => counters.push(json!({"kind":"KI","label":"聚气","count":n})),
            CounterKind::Named(k) if k=="VERSE" => counters.push(json!({"kind":k,"label":"歌词","count":n})),
            CounterKind::Named(k) if k=="SIN" => counters.push(json!({"kind":k,"label":"罪孽","count":n})),
            CounterKind::Named(k) if k=="CHARGE" => counters.push(json!({"kind":k,"label":"充电","count":n})),
            CounterKind::Named(k) if k=="AGE" => counters.push(json!({"kind":k,"label":"岁月","count":n})),
            CounterKind::Named(k) if k=="STUN" => counters.push(json!({"kind":k,"label":"晕眩","count":n})),
            CounterKind::Named(k) if k=="FINALITY" => counters.push(json!({"kind":k,"label":"终命","count":n})),
            CounterKind::Named(k) if k=="GLYPH" => counters.push(json!({"kind":k,"label":"图符","count":n})),
            CounterKind::Named(k) if k=="SHIELD" => counters.push(json!({"kind":k,"label":"护盾","count":n})),
            CounterKind::Named(k) if k == "FLYING" => {
                counters.push(json!({"kind":"FLYING","label":"飞行","count":n}));
                // The current batch grants flying counters only through Ghost Vacuum.
                // Keep printed stats separate from continuous effects and +1/+1 counters.
                if zone == "Battlefield" && g.obj(c.id).zone == mtg_engine::Zone::Battlefield {
                    let state = g.characteristics(c.id);
                    let printed = field("Types:");
                    if state.types.has_subtype("Spirit")
                        && !printed.split_whitespace().any(|s| s == "Spirit")
                    {
                        result["originalType"] = printed.into();
                        result["currentType"] = format!("{printed} Spirit").into();
                    }
                    if let Some((p, t)) = g.obj(c.id).card.pt {
                        result["hasStatBaseline"] = true.into();
                        result["basePower"] = p.into();
                        result["baseToughness"] = t.into();
                        result["effectiveBasePower"] = 1.into();
                        result["effectiveBaseToughness"] = 1.into();
                        result["powerBaseChanged"] = (p != 1).into();
                        result["toughnessBaseChanged"] = (t != 1).into();
                    }
                }
            }
            _ => {}
        }
    }
    if !counters.is_empty() {
        result["counters"] = counters.into();
    }
    if on_field {
        if !c.face_down {
            let o = g.obj(c.id);
            if o.card.types.has_subtype("Class") {
                result["classLevel"] = o.form.class_level.into();
            }
            if practice::levels_bridge::suspected(g, c.id) {
                result["suspected"] = true.into();
            }
            if practice::levels_bridge::solved(g, c.id) {
                result["solved"] = true.into();
            }
        }
        if let Some(host) = g.obj(c.id).attached_to {
            result["attachedToKind"] = "card".into();
            result["attachedToId"] = (host.0 + 1).into();
        }
    }
    if field("Types:") == "Artifact Vehicle" {
        let animated = on_field && g.is_creature(c.id);
        result["creature"] = animated.into();
        if animated {
            result["originalType"] = "Artifact Vehicle".into();
            result["currentType"] = "Artifact Creature Vehicle".into();
        } else {
            result["hasSicknessState"] = false.into();
            result["summoningSick"] = false.into();
            result["stackableSupport"] = on_field.into();
            if on_field && g.crew_need(c.id).is_some() && !g.characteristics(c.id).abilities_removed {
                result["keywords"].as_array_mut().unwrap().push("CREW".into());
                result["currentKeywordDetails"] = json!([format!("CREW:{}",g.crew_need(c.id).unwrap())]);
            }
        }
    }
    if g.marine_granted(c.id) && !c.face_down && (on_field || zone=="Stack") {
        if !result["originalRules"].is_string() { result["originalRules"]=result["currentRules"].clone(); }
        let old=result["currentRules"].as_str().unwrap_or("");
        result["currentRules"]=format!("{old}\n吞噬3\n当此生物进场时，若它吞噬过生物，则它深潜。").trim().into();
    }
    if prototype.is_some() && !c.face_down && (on_field || zone == "Stack") {
        let o = g.obj(c.id);
        result["originalManaCost"] = practice::cost_symbols(field("ManaCost:")).into();
        result["originalColors"] = 0.into();
        result["hasColorBaseline"] = true.into();
        let colors = if on_field { &g.characteristics(c.id).colors } else { &o.def.colors };
        result["currentColors"] = colors.iter().fold(0u8, |v, color| v | (1 << color.index())).into();
    }
    if on_field && c.power.is_some() {
        // Several independent effects can grant the same visible keyword.
        // Keep the engine's instances, but emit each UI key once in order.
        let mut granted = Vec::new();
        for key in c
            .keywords
            .iter()
            .filter(|k| !g.obj(c.id).def.keywords.contains(k))
            .filter_map(keyword_id)
        {
            if !granted.contains(&key) {
                granted.push(key);
            }
        }
        if !granted.is_empty() {
            result["grantedKeywords"] = json!(granted);
        }
        // Reuse the inspector's original/current keyword comparison for losses.
        // Do not replace localized printed rules with raw script text.
        let printed = &g.obj(c.id).def.keywords;
        if printed
            .iter()
            .filter_map(keyword_id)
            .any(|k| !keywords.contains(&k))
        {
            let mut original = Vec::new();
            let detail = |k: &K| parameter(k).or_else(|| keyword_id(k).map(str::to_owned));
            for key in printed.iter().filter_map(detail) {
                if !original.contains(&key) {
                    original.push(key);
                }
            }
            result["originalKeywordDetails"] = json!(original);
            let current: Vec<_> = c.keywords.iter().filter_map(detail).collect();
            result["currentKeywordDetails"] = json!(current);
        }
        let printed_pt = if flip_cost.is_some() { g.obj(c.id).def.pt } else { g.obj(c.id).card.pt };
        if let Some((p, t)) = printed_pt {
            if result.get("hasStatBaseline").is_none()
                && (c.power != Some(p) || c.toughness != Some(t))
            {
                result["hasStatBaseline"] = true.into();
                result["basePower"] = p.into();
                result["baseToughness"] = t.into();
                let (base_p, base_t) = if g.obj(c.id).card.keywords.iter().any(|k| matches!(k, K::LevelUp(_))) {
                    let (bp, bt) = g.flt_base_of(c.id).unwrap_or((p,t));
                    result["powerBaseChanged"] = (bp != p).into();
                    result["toughnessBaseChanged"] = (bt != t).into();
                    (bp, bt)
                } else if prototype.is_some() {
                    g.obj(c.id).def.pt.unwrap_or((p,t))
                } else { (p,t) };
                result["effectiveBasePower"] = base_p.into();
                result["effectiveBaseToughness"] = base_t.into();
            }
        }
    }
    if on_field && land {
        let state = g.characteristics(c.id);
        if state.abilities_removed {
            // Use SA's final layer result, including timestamp order. The original
            // fields let the existing inspector toggle back to the printed face.
            let subtypes = &state.types.subtypes;
            let mut types: Vec<_> = state
                .types
                .supertypes
                .iter()
                .map(|t| format!("{t:?}"))
                .chain(state.types.types.iter().map(|t| format!("{t:?}")))
                .collect();
            types.extend(subtypes.iter().cloned());
            let basics: Vec<_> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .into_iter()
                .filter(|s| state.types.has_subtype(s))
                .collect();
            let rules = basics
                .iter()
                .map(|k| match *k {
                    "Plains" => "{T}: Add {W}.",
                    "Island" => "{T}: Add {U}.",
                    "Swamp" => "{T}: Add {B}.",
                    "Mountain" => "{T}: Add {R}.",
                    _ => "{T}: Add {G}.",
                })
                .collect::<Vec<_>>()
                .join("\n");
            result["basicLandTypes"] = basics.into();
            result["originalType"] = field("Types:").into();
            result["originalRules"] = field("Oracle:").into();
            result["currentType"] = types.join(" ").into();
            result["currentRules"] = rules.into();
            result["hasCurrentLandState"] = true.into();
            result["landTypesChanged"] = true.into();
        }
    }
    if let Some(source_key) = ids.named_copies.get(&c.id) {
        result["token"] = true.into();
        result["copy"] = true.into();
        result["currentArtPrintingKey"] = ids.key(g, c.id).into();
        result["tokenSourcePrintingKey"] = (*source_key).into();
    }
    if g.copied_permanent(c.id).is_some() {
        // Preserve printed art, but expose the copiable definition, including
        // modifications inherited when another token copies this token.
        let base=&g.obj(c.id).card;
        result["token"]=true.into();
        result["copy"]=true.into();
        if token.is_none() {
            let key=ids.key(g,c.id);
            result["currentArtPrintingKey"]=key.into();
            result["tokenSourcePrintingKey"]=key.into();
            let rules=practice::printing(&base.name).copy_rules;
            if !rules.is_empty() && !modal && mtgb_sa::specialized(&base.name).is_none() {
                result["currentRules"]=rules.into();
            }
        }
        if base.name.is_empty() {result["name"]="无名衍生物".into();}
        if !result["landTypesChanged"].as_bool().unwrap_or(false) && field("Types:")!="Artifact Vehicle" {
            let types=&base.types;
            let words=types.supertypes.iter().map(|k|format!("{k:?}"))
                .chain(types.types.iter().map(|k|format!("{k:?}")))
                .chain(types.subtypes.iter().cloned()).collect::<Vec<_>>();
            result["currentType"]=words.join(" ").into();
        }
        let mask=base.colors.iter().fold(0u8,|v,color|v|(1<<color.index()));
        result["originalColors"]=mask.into();
        result["currentColors"]=g.characteristics(c.id).colors.iter().fold(0u8,|v,color|v|(1<<color.index())).into();
        result["hasColorBaseline"]=true.into();
        if fleeting_copy(g,c.id) {
            let prior=result["currentRules"].as_str().unwrap_or("");
            let changed=format!("{}敏捷\n{}",if prior.is_empty(){String::new()}else{format!("{prior}\n")},COPY_SACRIFICE);
            let before=prior.to_owned();
            result["hasCopyAbilityChanges"]=true.into();
            result["copyOriginalAbilityText"]=before.into();
            result["copyCurrentAbilityText"]=changed.clone().into();
            result["currentRules"]=changed.into();
        }
    }
    if zone == "Stack" && token.is_none() && !c.face_down && c.name != g.obj(c.id).card.name {
        let p = practice::printing(&g.obj(c.id).card.name);
        if practice::reverse(p,"AlignedRules").is_some() && practice::reverse(p,"SideRules").is_some() {
            aligned_spell_face(&mut result, p);
        }
    }
    if !c.face_down && token.is_none() && practice::split_bridge::split(g,c.id) {
        practice::split_bridge::card(g,c.id,&mut result);
    }
    if !c.face_down {
        // Valko changes visible cards even outside the battlefield. Manabond
        // can leave printed power on a permanent that is no longer a creature.
        use mtg_engine::card::{CardType,CounterKind};
        let live=&g.chars(c.id).types;
        let base=&g.obj(c.id).def.types;
        if live.has(CardType::Battle) {
            result["battle"] = true.into();
            if on_field {
                let defense = c.counters.iter()
                    .find(|(k, _)| matches!(k, CounterKind::Named(name) if name == "DEFENSE"))
                    .map_or(0, |(_, n)| (*n).max(0));
                result["defense"] = defense.into();
                if let Some(protector) = g.obj(c.id).form.protector {
                    result["protectingPlayerSeat"] = (protector.0 + 1).into();
                }
            }
        }
        let manabond=on_field && live.has(CardType::Land) &&
            c.counters.iter().any(|(k,n)|matches!(k,CounterKind::Named(s) if s=="MANABOND") && *n>0);
        let both=live.has(CardType::Artifact) && live.has(CardType::Enchantment)
            && !(base.has(CardType::Artifact) && base.has(CardType::Enchantment));
        // The Adapter and Earl of Squirrel grant subtypes to tokens. Keep
        // those additions on the live face only, also for noncreature tokens.
        let token_types=on_field && c.token && live.subtypes!=base.subtypes;
        let creature_changed=on_field && live.has(CardType::Creature)!=base.has(CardType::Creature);
        let artifact_creature=on_field && creature && live.has(CardType::Artifact) && !base.has(CardType::Artifact);
        if (manabond || both || token_types || creature_changed || artifact_creature) && live!=base {
            if result.get("originalType").is_none() {result["originalType"]=result["currentType"].clone();}
            result["currentType"]=live.supertypes.iter().map(|t|format!("{t:?}"))
                .chain(live.types.iter().map(|t|format!("{t:?}")))
                .chain(live.subtypes.iter().cloned()).collect::<Vec<_>>().join(" ").into();
            result["land"]=live.has(CardType::Land).into();
            result["creature"]=live.has(CardType::Creature).into();
            if manabond && !live.has(CardType::Creature) {
                result["power"]=0.into();
                result["toughness"]=0.into();
                result["summoningSick"]=false.into();
                result["hasSicknessState"]=false.into();
                result["originalRules"]=result["currentRules"].clone();
                result["currentRules"]=g.chars(c.id).colors.iter()
                    .map(|color|format!("{{T}}：加{{{color:?}}}。"))
                    .collect::<Vec<_>>().join("\n").into();
            }
        }
    }
    if c.face_down {
        // No printed fields on public views, including targets and previews.
        result["faceDown"] = true.into();
        result["name"] = "面朝下的生物".into();
        result["currentType"] = "Creature".into();
        result["currentRules"] = "".into();
        result["manaCost"] = "".into();
        result["printingKey"] = "".into();
        for field in ["originalType","originalRules","originalKeywordDetails","hasAbilityChanges",
                      "basePower","baseToughness","effectiveBasePower","effectiveBaseToughness","hasStatBaseline"] {
            result.as_object_mut().unwrap().remove(field);
        }
    }
    if zone=="Battlefield" && !c.face_down {
        if let Some(spell)=practice::prepare_bridge::prepared(g,ids,c.id) {
            result["preparedSpell"]=spell;
        }
    }
    if !c.face_down && practice::mutate_bridge::mutated(g,c.id) {
        practice::mutate_bridge::display(g,ids,c.id,&mut result);
    } else if on_field && !c.face_down && c.back_face && g.obj(c.id).card.layout == mtg_engine::card::Layout::Meld {
        if let Some(fronts) = meld_components(g, ids, c.id) {
            result["stateName"] = "Meld".into();
            result["componentCards"] = fronts;
        }
    }
    if g.is_commander(c.id) {
        let mut root = c.id;
        while let Some(previous) = g.obj(root).moved_from { root = previous; }
        result["commander"] = true.into();
        result["commanderCastCount"] = g.seat.tax.get(&root).copied().unwrap_or(0).into();
    }
    result
}
// Target identity is the SA object, not a printing. A card leaving and
// returning creates a different object and must not inherit the old arrow.
// Death triggers refer to the old battlefield object. Only follow its
// immediate zone change while the new card is still public in the graveyard.
fn death_source(g: &Game, id: ObjectId) -> Option<ObjectId> {
    let obj = g.obj(id);
    if obj.zone == mtg_engine::Zone::Graveyard {
        return Some(id);
    }
    obj.moved_to.filter(|&next| g.obj(next).zone == mtg_engine::Zone::Graveyard)
}

fn stack_target(
    g: &Game,
    ids: &practice::Printings,
    v: &mtg_engine::view::GameView,
    target: &Target,
) -> Value {
    match *target {
        Target::Player(p) => json!({"kind":"player","id":p.0+1,"playerSeat":p.0+1}),
        Target::Object(id) => {
            if let Some(c) = v.battlefield.iter().find(|c| c.id == id) {
                json!({"kind":"card","zone":"Battlefield","id":id.0+1,"ownerSeat":c.owner.0+1,
                       "card":card(g,ids,c,"Battlefield")})
            } else if g.obj(id).zone == mtg_engine::Zone::Graveyard
                && g.player(g.obj(id).owner).graveyard.contains(&id)
            {
                let c = g.card_view_for(id, v.viewer);
                json!({"kind":"card","zone":"Graveyard","id":id.0+1,"ownerSeat":c.owner.0+1,"card":card(g,ids,&c,"Graveyard")})
            } else if g.virtual_ante().contains(&id) {
                let zone = if ids.room_ante { "Ante" } else { "Command" };
                json!({"kind":"card","zone":zone,"id":id.0+1,"ownerSeat":g.obj(id).owner.0+1,
                    "card":card(g,ids,&g.card_view(id),zone)})
            } else if let Some(s) = g.stack_index_of(id).and_then(|i| v.stack.get(i)) {
                json!({"kind":"stack","zone":"Stack","id":id.0+1,"stackId":id.0+1,
                       "ownerSeat":s.source.owner.0+1,"card":card(g,ids,&s.source, if s.is_spell || g.obj(s.source.id).zone==mtg_engine::Zone::Stack {"Stack"} else {"Battlefield"})})
            } else {
                json!({"kind":"card","id":id.0+1,"leftZone":true})
            }
        }
    }
}

#[derive(Clone)]
struct Preview {
    public_owner: Option<PlayerId>,
    viewer: PlayerId,
    zone: &'static str,
    cards: Vec<ObjectId>,
    message: &'static str,
}

#[derive(Clone, Copy, Default)]
struct OpeningDecision {
    taken: u32,
    kept: Option<usize>,
}

#[derive(Clone, Default)]
struct LibraryMemory {
    // Public opening declarations in seat order. A kept zero is not an undecided hand.
    opening: Vec<OpeningDecision>,
    temptations: std::collections::BTreeMap<PlayerId, u32>,
    known: std::collections::HashSet<(PlayerId, ObjectId)>,
    reveal: Option<Preview>,
    pending_viewers: Vec<PlayerId>,
}

impl LibraryMemory {
    fn acknowledge(&mut self) {
        if let (Some(viewer), Some(preview)) = (self.pending_viewers.pop(), self.reveal.as_mut()) {
            preview.viewer = viewer;
        } else {
            self.reveal = None;
        }
    }

    fn submit(
        &mut self,
        g: &mut Game,
        ids: &mut practice::Printings,
        who: PlayerId,
        action: Action,
    ) -> Result<(), mtg_engine::EngineError> {
        // Only remember positions learned by this player. A zone change creates
        // a new object, while a shuffle can leave the exact same objects in place.
        // Dungeons can prompt for normal costs and selections, but their
        // room scripts are not available through a deck printing.
        let printed = |id| !g.obj(id).token && practice::dungeon::identify(g, id).is_none();
        let seen = match &action {
            Action::Arrange { piles } => piles.iter().flatten().copied().collect::<Vec<_>>(),
            Action::PickCards { .. } => match g.pending() {
                Decision::PickCards {
                    purpose: Purpose::Dig,
                    options,
                    source,
                    ..
                } => if source.is_some_and(|id| practice::dungeon::identify(g, id).is_some() ||
                    printed(id) && practice::printing(&g.obj(id).card.name).script.contains("RestRandomOrder$ True")) {
                    // Random bottom order is hidden even from the player who looked.
                    vec![]
                } else { options },
                _ => vec![],
            },
            _ => vec![],
        };
        // With only one eligible card SA emits Revealed directly on Yes.
        let reveal_hand = matches!(
            &action,
            Action::PickCards { .. } | Action::PickOptions { .. }
        ) && matches!(g.pending(),
                Decision::PickCards {purpose: Purpose::CostReveal, source:Some(src), ..}
                | Decision::PickOptions {purpose: Purpose::PayCost, source:Some(src), ..}
                if printed(src) && practice::printing(&g.obj(src).card.name).script.contains("UnlessCost$ Reveal<1/"));
        // Emblems and delayed effects use a synthetic source. Look up its host.
        // Reveal exactly the chosen objects after they reach hand. Unrestricted
        // searches are private, even if the chosen card has another public copy.
        let shown_search = match (&action, g.pending()) {
            (Action::PickCards{cards},Decision::PickCards{purpose:Purpose::Search,source:Some(id),..})
                if g.obj(id).zone==mtg_engine::Zone::Command && g.obj(id).card.name=="Undercity" =>Some(cards.clone()),
            (Action::PickCards { cards }, Decision::PickCards { purpose: Purpose::Search, source: Some(id), .. })
                if !cards.is_empty() && printed(id) && practice::printing(&g.obj(g.effect_host(id)).card.name)
                    .chain.is_some_and(|c| c.event=="search_wave" && c.ops[1].0=="Hand" && c.target!="any") =>
                    Some(cards.clone()),
            _ => None,
        };
        // A restricted search can also leave the revealed card in the library
        // (Dune Mover). Never publish candidates, or a private tutor's result.
        let library_pick = match (&action, g.pending()) {
            (Action::PickCards { cards }, Decision::PickCards { purpose: Purpose::Search, .. })
                if !cards.is_empty() && cards.iter().all(|&c| g.obj(c).zone == mtg_engine::Zone::Library) =>
                Some(cards.clone()),
            _ => None,
        };
        let transmuted=match (&action,g.pending()) {
            (Action::PickCards{cards},Decision::PickCards{purpose:Purpose::Search,source:Some(src),..})
                if cards.len()==1 && g.obj(src).zone!=mtg_engine::Zone::Command && printed(src) && practice::printing(&g.obj(g.effect_host(src)).card.name).chain.is_some_and(|c|c.target=="Transmute")=>Some(cards[0]),
            _=>None,
        };
        let chosen_dig = match (&action, g.pending()) {
            (Action::PickCards { cards }, Decision::PickCards { purpose: Purpose::Dig, source: Some(id), .. })
                if !cards.is_empty() && printed(id) && practice::printing(&g.obj(g.effect_host(id)).card.name)
                    .chain.is_some_and(|c| c.event=="dig_wave" && c.ops[1].2==1) => Some(cards.clone()),
            _ => None,
        };
        let public_pick = match (&action, g.pending()) {
            (Action::PickCards {cards}, Decision::PickCards {purpose:Purpose::Dig, source:Some(src), ..})
                if cards.len()==1 && printed(src) && matches!(g.obj(src).card.name.as_str(),
                    "Tapping at the Window" | "Arcane Infusion") => Some("对手展示了所选的牌。"),
            (
                Action::PickCards { cards },
                Decision::PickCards {
                    source: Some(src),
                    purpose: Purpose::Search,
                    ..
                },
            ) if cards.len() == 1 && printed(src) && shown_search.is_none() => {
                let p = practice::printing(&g.obj(g.effect_host(src)).card.name);
                if p.entry_search().is_some() || p.chain.is_some_and(|c|matches!(c.target, "Transmute" | "RevealTutor" | "library_teachings")) {
                    Some("对手搜寻并展示了这张牌。")
                } else {
                    crate::cycling::filter(p.script).map(|_| "对手通过循环搜寻并展示了这张牌。")
                }
            }
            _ => None,
        };
        // A copy with no target prompt is emitted during the last pass.
        // Use the spell being copied, not the instant that is copying it.
        // An optional trigger may have left the stack while SA waits for a
        // decision. The spell underneath is not the token generator.
        let resolving = match &action {
            _ if practice::entry_followup::source(g).is_some() => practice::entry_followup::source(g),
            // Naming a card can finish a suspended copy effect (Gallery of
            // Legends). The next stack item is unrelated to the created token.
            Action::NameCard { .. } => match g.pending() {
                Decision::NameCard { source, .. } => source
                    .or_else(|| g.resolving.as_ref().map(|r| r.item.source))
                    .or_else(|| g.stack.last().map(|item| item.source)),
                _ => g.stack.last().map(|item| item.source),
            },
            // Scry/surveil can suspend a trigger after it left the stack.
            // Tokens made on resuming belong to that trigger, never to the next spell.
            Action::Arrange { .. } if matches!(g.pending(), Decision::Arrange {purpose: Purpose::Scry | Purpose::Surveil, ..}) =>
                g.resolving.as_ref().map(|r|r.item.source),
            // A resolving effect may ask the opponent to discard before creating a token.
            // A discard for cost or cleanup has no suspended resolution.
            Action::PickCards { .. } if g.resolving.is_some() && matches!(g.pending(),
                Decision::PickCards { purpose: Purpose::Discard, .. }) =>
                g.resolving.as_ref().map(|r| r.item.source),
            Action::PickCards { .. } if matches!(g.pending(),Decision::PickCards{source:Some(id),..} if g.pizza_card(id) || g.ixalan_board(id) || g.loki_board(id)) =>
                match g.pending(){Decision::PickCards{source,..}=>source,_=>None},
            Action::PickCards { .. } if matches!(g.pending(),Decision::PickCards{source:Some(id),..} if matches!(g.obj(id).card.name.as_str(),"Devout Invocation"|"Scuzzback Scrounger")) =>
                g.resolving.as_ref().map(|r|r.item.source),
            Action::PickOptions { .. } => match g.pending() {
                Decision::PickOptions {source:Some(id),purpose:Purpose::ChooseEffect|Purpose::Endure,..} if g.party_name(id).is_some() => Some(id),
                Decision::PickOptions {
                    purpose: Purpose::Optional,
                    source,
                    ..
                } => source,
                Decision::PickOptions { purpose: Purpose::PayCost, source: Some(id), .. }
                    if printed(id) && practice::printing(&g.obj(id).card.name)
                        .chain.is_some_and(|c|c.target=="Fabricate" || c.event=="token_event"
                            || c.event=="scenarios171" && practice::printing(&g.obj(id).card.name)
                                .script.contains("DB$ Token | Cost$ PayEnergy<")) => Some(id),
                _ => g.stack.last().map(|item| item.source),
            },
            _ => g.stack.last().map(|item| item.source),
        };
        let resolving = resolving.map(|id|practice::split_bridge::effect_source(g,id).unwrap_or(id));
        // The final room can be removed before we handle its public reveal.
        // Bind the announcement to the resolving room, never to a private look.
        let room_reveal = resolving.and_then(|src| {
            let reveal = match practice::dungeon::current(g, src)? {
                "Mad Wizard's Lair" => ("Hand", "对手展示了疯狂法师巢穴抓到的牌。"),
                "Throne of the Dead Three" => ("Library", "对手展示了死亡三神王座揭示的牌。"),
                _ => return None,
            };
            Some((g.obj(src).owner, reveal))
        });
        // Use the controller and target on the stack, not the last player
        // to pass priority. A sacrificed permanent has already changed zones.
        let hand_search = g.stack.last().and_then(|item| {
            if !matches!(action, Action::Pass) {return None;}
            let name=g.obj(item.source).card.name.as_str();
            if !match name {
                "Lifebane Zombie"|"Shimian Specter"=>item.card.is_none(),
                "Castigate"|"Appetite for Brains"|"Doomfall"=>item.card.is_some(),
                _=>false,
            } {return None;}
            let Target::Player(owner) = *item.targets.iter().flatten().next()? else {return None};
            Some((item.source, item.controller, owner))
        });
        let peek = g.stack.last().and_then(|item| {
            if !matches!(action, Action::Pass) || item.card.is_some() || g.obj(item.source).token {
                return None;
            }
            let Target::Player(owner) = *item.targets.iter().flatten().next()? else {
                return None;
            };
            let source = &g.obj(item.source).card.name;
            let idx = practice::CARDS
                .binary_search_by_key(&source.as_str(), |p| p.name)
                .ok()?;
            let practice::Activation::Peek(count) = practice::CARDS[idx].activation?.effect else {
                return None;
            };
            Some((item.source, item.controller, owner, count))
        });
        let kindle=matches!(&action,Action::Cast{card,choices} if choices.flashback &&
            g.obj(*card).card.name=="Kindle the Inner Flame");
        let forecast = match &action {
            Action::Activate { source, .. } if g.player(who).hand.contains(source)
                && g.obj(*source).card.name == "Proclamation of Rebirth" => Some(*source),
            _ => None,
        };
        let cost_reveal=kindle || matches!(&action,Action::Cast{card,choices} if choices.additional==0 &&
            practice::printing(&g.obj(*card).card.name).chain.is_some_and(|c| (c.event=="extra_payment" && c.target=="Reveal") || c.target=="Behold"));
        let amplify = matches!(g.pending(), Decision::PickCards{purpose:Purpose::Reveal,source:Some(id),..}
            if !g.obj(id).token && practice::printing(&g.obj(id).card.name).script.contains("\nK:Amplify:"));
        let double_team = g.stack.last().filter(|item| item.card.is_none() && !g.obj(item.source).token &&
            practice::CARDS.binary_search_by_key(&g.obj(item.source).card.name.as_str(),|p|p.name)
              .is_ok_and(|i|practice::CARDS[i].chain.is_some_and(|c|c.target=="Double team")))
            .map(|item|(item.source,item.controller,g.objects.len()));
        let splice=match &action{
            Action::Cast{choices,..} if !choices.splice.is_empty()=>Some(choices.splice.clone()),
            _=>None,
        };
        let specter = matches!((&action, g.pending()),
            (Action::PickCards{cards}, Decision::PickCards{source:Some(id),purpose:Purpose::Search,..})
            if cards.len()==1 && g.obj(id).card.name=="Shimian Specter" && g.obj(cards[0]).zone==mtg_engine::Zone::Hand);
        let tapped_for_mana = matches!(action, Action::ActivateMana{..});
        let depth = g.stack.len();
        let prepared=match &action{
            Action::Cast{card,..}=>g.prepared_source(*card).map(|src|(src,*card)),
            _=>None,
        };
        let opened_pack = matches!(action,Action::PickCards{..}) && matches!(g.pending(),
            Decision::PickCards{source:Some(src),purpose:Purpose::ChooseCard,..}
                if g.obj(src).card.name=="Booster Tutor");
        // Only a submitted declaration is public. Peers may still be deciding, so
        // a concession can end the round without passing MulliganDone back here.
        // Capture the actual pre-draw hand (including Serum Powder) and never its IDs.
        let opening = match (&action, &g.mulligan) {
            (Action::Mulligan { keep, bottom }, Some(state)) => {
                let taken = state.taken.get(&who).copied().unwrap_or(0);
                let size = g.player(who).hand.len().saturating_sub(bottom.len());
                Some(OpeningDecision { taken: taken + u32::from(!*keep), kept: keep.then_some(size) })
            }
            _ => None,
        };
        // After a replacement order or an entry cost, the resolving object may
        // already be off the stack. submit() consumes the suspended resolution.
        let token_source = if resolving == g.stack.last().map(|item| item.source) {
            g.resolving.as_ref().map(|r| r.item.source).or(resolving)
        } else {
            resolving.or_else(|| g.resolving.as_ref().map(|r| r.item.source))
        };
        let mut events = crate::payment::submit(g, who, action)?;
        if let Some(decision) = opening {
            self.opening.resize(g.players.len(), OpeningDecision::default());
            self.opening[who.0 as usize] = decision;
        }
        if opened_pack { practice::table_live::next_pack(g,ids); }
        // Keep the paid copy linked to this exact printing after resolution
        // or in a follow-up, even when an ordinary card shares its spell name.
        if let Some((from,copy))=prepared { ids.record_copy(g,from,copy); }
        // The optional loop shortcut would replay choices automatically. Continue
        // one decision at a time, including any new choice of Aura host.
        if let Decision::PickNumber{purpose:Purpose::LoopRepeat,player,min:0,..}=g.pending(){
            events.extend(crate::payment::submit(g,player,Action::PickNumber{n:0})?);
        }
        // A triggered mana ability must offer its colour before anyone gets priority.
        // Limit passes to the new Haven trigger, never the spell underneath.
        if tapped_for_mana && g.stack.len()>depth {
            let top = g.stack.last().unwrap();
            if top.card.is_none() && g.obj(top.source).card.name=="Verdant Haven" {
                for _ in 0..g.players.len() {
                    if g.stack.len()<=depth {break;}
                    let Decision::Priority{player}=g.pending() else {break;};
                    events.extend(crate::payment::submit(g,player,Action::Pass)?);
                }
            }
        }
        // All remaining copies must go. Never project a second picker containing library positions.
        if specter {
            if let Decision::PickCards{player,source:Some(id),purpose:Purpose::Search,options,min,max}=g.pending(){
                if player==who && g.obj(id).card.name=="Shimian Specter" && min==options.len() && min==max {
                    events.extend(crate::payment::submit(g,who,Action::PickCards{cards:options})?);
                }
            }
        }
        // The one-shot boon disappears before its trigger is projected.
        // Capture its real source while the command object is still present.
        for &id in &g.mem.command {
            let host=g.effect_host(id);
            if id!=host && g.obj(host).card.name=="Jaheira, Stirring Harper" {
                ids.record_copy(g,host,id);
            }
        }
        // SA validates revealing the source as part of the cost but emits no
        // standalone Revealed event for it. Publish only the paid card.
        if let Some(id) = forecast.filter(|id|g.player(who).hand.contains(id)) {
            self.reveal=Some(Preview{public_owner:Some(who),viewer:g.next_alive_after(who),
                zone:"Hand",cards:vec![id],message:"对手为预报展示了再生预言。"});
        }
        if let Some(cards)=splice{
            self.reveal=Some(Preview{public_owner:Some(who),viewer:g.next_alive_after(who),zone:"Hand",cards,message:"对手展示了通联古咒的牌。"});
        }
        if let Some((source,owner,start))=double_team {
            for &copy in &g.player(owner).hand {
                if copy.0 as usize >= start && g.obj(copy).card.name==g.obj(source).card.name {
                    ids.record_copy(g,source,copy);
                }
            }
        }
        if let Some((source, viewer, owner, count)) = peek {
            if events
                .iter()
                .any(|e| matches!(e, mtg_engine::Event::Resolved {source: id} if *id == source))
            {
                // Only include cards actually made known by SA, at their
                // current positions after responses, even on a repeated look.
                let cards: Vec<_> = g
                    .known_library(viewer, owner)
                    .into_iter()
                    .filter_map(|(pos, id)| (pos < count).then_some(id))
                    .collect();
                if !cards.is_empty() {
                    self.known.extend(cards.iter().map(|&id| (viewer, id)));
                    self.reveal = Some(Preview {
                        public_owner: None,
                        viewer,
                        zone: "Library",
                        cards,
                        message: if viewer == owner {
                            "检视你的牌库顶"
                        } else {
                            "检视对手的牌库顶"
                        },
                    });
                }
            }
        }
        if !seen.is_empty() {
            // A Dig bottom move can allocate a new SA object even within Library.
            // Carry only cards the current player saw, never a whole search result.
            self.known.extend(
                g.player(who)
                    .library
                    .iter()
                    .copied()
                    .filter(|&id| {
                        seen.contains(&id)
                            || g.obj(id).moved_from.is_some_and(|old| seen.contains(&old))
                    })
                    .map(|id| (who, id)),
            );
        }
        let dig = chosen_dig.is_some();
        if let Some(selected) = shown_search.or(chosen_dig) {
            let cards: Vec<_> = selected.iter().filter_map(|&prev| g.player(who).hand.iter()
                .copied().find(|&id|g.obj(id).moved_from==Some(prev))).collect();
            if !cards.is_empty() {
                self.reveal = Some(Preview { public_owner: Some(who), viewer: g.next_alive_after(who),
                    zone:"Hand", cards, message:if dig {"对手展示了所选的牌。"} else {"对手展示了搜寻到的牌。"} });
            }
        }
        if let Some(previous)=transmuted {
            self.reveal=g.player(who).hand.iter().copied()
                .find(|&id|g.obj(id).moved_from==Some(previous))
                .map(|id|Preview{public_owner:Some(who),viewer:g.next_alive_after(who),zone:"Hand",cards:vec![id],message:"对手通过易质搜寻并展示了这张牌。"});
        }
        // A commander may choose its destination during delivery. In this case
        // the resumed request points to the commander, not to the equipment.
        let delivered=g.pizza_enabled() && events.iter().any(|e|matches!(e,
            mtg_engine::Event::Resolved{source} if g.pizza_card(*source)));
        for event in events {
            if let mtg_engine::Event::RingTempted { player, .. } = event {
                *self.temptations.entry(player).or_default() += 1;
            }
            if let mtg_engine::Event::TokenCreated { card, .. } = event {
                let origin = g.clone_origin(card);
                let created = &g.obj(card).card;
                let binding = |id| {
                    let producer = g.obj(id);
                    producer.def.tokens.iter().chain(&producer.card.tokens)
                        .find(|(_, def)| std::sync::Arc::ptr_eq(def, created))
                        .and_then(|(key, _)| practice::token_by_key(key))
                };
                // Replacing a draw can produce a token for the opponent. Match
                // the actual shared SA definition, never just the token name.
                let source = origin.or_else(|| token_source.filter(|&id| binding(id).is_some()))
                    .or_else(|| g.battlefield.iter().copied().find(|&id| {
                        let obj = g.obj(id);
                        obj.controller == g.obj(card).owner && !obj.def.replacements.is_empty()
                            && binding(id).is_some()
                    }))
                    .or(token_source)
                    .ok_or_else(|| mtg_engine::EngineError::Illegal("找不到衍生物来源".into()))?;
                if g.loki_board(source) && g.obj(card).card.name=="Illusion Token" {
                    let illusion=practice::TokenSpec{child:None,key:"u_3_3_illusion",
                        script:"Name:Illusion Token\nManaCost:no cost\nColors:blue\nTypes:Creature Illusion\nPT:3/3",
                        zh:"虚影",colors:2,keywords:"",rule:""};
                    ids.tokens.insert(card,("",illusion));
                    continue;
                }
                if g.pizza_card(source) || g.party_name(source).is_some() || g.expedition_trait(source)
                    || practice::dungeon::identify(g, source).is_some() {
                    let name = &g.obj(card).card.name;
                    if let Some(spec) = mtgb_sa::token_specs().find(|t|g.obj(source).def.tokens.contains_key(t.key)
                        && practice::token_object_name(t) == Some(name.as_str())) {
                        ids.tokens.insert(card, ("", spec));
                        continue;
                    }
                }
                // The Mardu boon creates its warriors through the dragon,
                // not through a card in a player's deck.
                if g.clans_enabled() && ids.tokens.get(&source).is_some_and(|(k,s)|k.is_empty() && s.key=="r_4_4_dragon_flying") {
                    if let Some(spec)=mtgb_sa::token_specs().find(|s|s.key=="r_1_1_warrior" &&
                            practice::token_object_name(s)==Some(g.obj(card).card.name.as_str())){
                        ids.tokens.insert(card,("",spec));
                        continue;
                    }
                }
                if let Some(model)=g.copied_permanent(card) {
                    // Read SA's actual object, not a name match or the spell's
                    // printing. A copy never discloses a face-down original.
                    if g.obj(card).card.name.is_empty() {
                        let anonymous=practice::TokenSpec{child:None,key:"anonymous",script:"Name:\nTypes:Creature",
                            zh:"无名衍生物",colors:0,keywords:"",rule:""};
                        ids.tokens.insert(card,(ids.key(g,source),anonymous));
                    } else if let Some(&template)=ids.tokens.get(&model) {
                        ids.tokens.insert(card,template);
                    } else {
                        ids.record_copy(g,model,card);
                    }
                    continue;
                }
                // Squad and a separate token-producing ability may share the
                // same source. A squad copy inherits the original printing.
                if g.obj(source).card.name=="Who's That Praetor?"
                    || (g.obj(source).card.name=="Domesticated Mammoth" && g.obj(card).card.name=="Pacifism") {
                    // A copy of a named off-table card has its own printing and no original object.
                    ids.record_copy(g,card,card);
                    continue;
                }
                // A merged permanent can make a token from a card under its top face.
                for part in g.merged_cards(source).iter().filter(|_|practice::mutate_bridge::mutated(g,source)) {
                    let Some(origin)=part.origin.filter(|_|!part.token) else {continue};
                    let part_keys=mtgb_sa::entry_keys(&part.def.name);
                    if let Some(spec)=mtgb_sa::token_specs().find(|t|part_keys.contains(&t.key)
                        && practice::token_object_name(t)==Some(g.obj(card).card.name.as_str())) {
                        ids.tokens.insert(card,(ids.key(g,origin),spec));
                        break;
                    }
                }
                if ids.tokens.contains_key(&card){continue;}
                if practice::table_live::source(g,source) {
                    // A physical variant can have a different token script than
                    // the same-name entry in the catalog.
                    let def = &g.obj(source).def;
                    let name = g.obj(card).card.name.as_str();
                    if let Some(spec)=mtgb_sa::token_specs().find(|t| def.tokens.contains_key(t.key)
                        && practice::token_object_name(t)==Some(name)) {
                        ids.tokens.insert(card,(ids.key(g,source),spec));
                        continue;
                    }
                    if practice::CARDS.binary_search_by_key(&name,|p|p.name).is_ok() {
                        // A named copy has no object to copy on this battlefield.
                        // Keep its art separate from the Attraction that created it.
                        if g.obj(source).card.name == "Gallery of Legends" {
                            ids.named_copies.insert(card, ids.key(g, source));
                        }
                        ids.record_copy(g,card,card);
                        continue;
                    }
                }
                let keys = if g.obj(source).token && g.obj(source).ext.prepared {
                    mtgb_sa::entry_keys(practice::printing_by_key(ids.key(g,source)).name)
                }else{ mtgb_sa::entry_keys(&g.obj(source).card.name) };
                // A diagnostic entry can have more than one token producer. Never bind
                // the Spirit template to a Clue or publish a candidate as a playable card.
                #[cfg(test)]
                let keys: &[&str] = if keys.is_empty() && g.obj(source).card.name == "Ethereal Investigator"
                    && practice::printing("Ethereal Investigator").chain.is_some_and(|c| c.target == "diagnostic") {
                    &["c_a_clue_draw", "w_1_1_spirit_flying"]
                } else { keys };
                if g.obj(card).card.name == g.obj(source).card.name
                    && (practice::expedition::squad(g,source) || !keys.is_empty()
                        && practice::printing(&g.obj(source).card.name).chain.is_some_and(|c|c.target=="Squad")) {
                    ids.record_copy(g,source,card);
                    continue;
                }
                if origin.is_some() && practice::CARDS.binary_search_by_key(&created.name.as_str(),|p|p.name).is_ok() {
                    // SA also creates copies without a permanent model. Keyword
                    // copies inherit the exact printing; DefinedName copies use
                    // the named card's art but retain their creator separately.
                    let model = if g.obj(source).card.name == created.name { source } else { card };
                    let key = ids.tokens.get(&source).map(|(key, _)| *key)
                        .unwrap_or_else(|| ids.key(g, source));
                    ids.record_copy(g,model,card);
                    ids.named_copies.insert(card,key);
                    continue;
                }
                if origin.is_none() {
                    // A copy can keep its printed name while making the copied
                    // permanent's tokens. Match the engine definition first.
                    // Granted abilities (e.g. The Reaver Cleaver) resolve from
                    // the recipient. SA may have loaded its template with a
                    // final newline that the generated catalog strips.
                    let spec = binding(source).or_else(|| {
                        let script = created.source.as_deref()?;
                        practice::token_by_script(script)
                            .or_else(|| practice::token_by_script(script.trim_end_matches(['\r', '\n'])))
                            .copied()
                    });
                    if let Some(spec) = spec {
                        let key = ids.tokens.get(&source).map(|(key, _)| *key)
                            .unwrap_or_else(|| ids.key(g, source));
                        ids.tokens.insert(card, (key, spec));
                        continue;
                    }
                }
                if !keys.is_empty() {
                    let spec = mtgb_sa::token_specs().find(|t| keys.contains(&t.key) &&
                        practice::token_object_name(t) == Some(g.obj(card).card.name.as_str()))
                        .ok_or_else(|| mtg_engine::EngineError::Illegal("进场衍生物与来源不符".into()))?;
                    ids.tokens.insert(card,(ids.key(g,source),spec));
                    continue;
                }
                if let Some(&(key, parent)) = ids.tokens.get(&source) {
                    let child = parent.child.ok_or_else(|| mtg_engine::EngineError::Illegal("缺少后续衍生物模板".into()))?;
                    if child.script.lines().next().and_then(|line|line.strip_prefix("Name:")) != Some(g.obj(card).card.name.as_str()) {
                        return Err(mtg_engine::EngineError::Illegal("后续衍生物与来源不符".into()));
                    }
                    ids.tokens.insert(card, (key, *child));
                    continue;
                }
                let p = practice::printing(&g.obj(source).card.name);
                if p.chain.is_some_and(|c|matches!(c.target,"Embalm"|"Eternalize"|"Squad"|"GraveSquad"|"MiracleSquad")) {
                    ids.record_copy(g,source,card);
                } else {
                    let spec=p.token.ok_or_else(|| mtg_engine::EngineError::Illegal(
                        format!("缺少「{}」的衍生物模板", p.zh)))?;
                    ids.tokens.insert(card, (ids.key(g, source), spec));
                }
            }
            if let mtg_engine::Event::SpellCopied { card, .. } = event {
                ids.record_copy(g, g.obj(card).ext.stack_copy_of.ok_or_else(|| mtg_engine::EngineError::Illegal("找不到被复制的咒语".into()))?, card);
            }
            if let mtg_engine::Event::LookedAtHand{viewer,player,ref cards}=event {
                if !cards.is_empty() && resolving.is_some_and(|src|matches!(g.obj(src).card.name.as_str(),"Ingenious Thief"|"Peek"|"Gitaxian Probe"|"Mind Warp"|"Clairvoyance")) &&
                    cards.iter().all(|&id|g.obj(id).owner==player && g.obj(id).zone==mtg_engine::Zone::Hand) {
                    self.reveal=Some(Preview{public_owner:None,viewer,zone:"Hand",cards:cards.clone(),
                        message:if player==viewer {"检视你的手牌。"}else{"检视对手的手牌。"}});
                }
            }
            if let mtg_engine::Event::Revealed{player,ref cards}=event {
                if library_pick.as_ref() == Some(cards) {
                    // SA can create a fresh object even within the same library.
                    // Never substitute the current top card or a namesake.
                    let library = &g.player(player).library;
                    let found: Option<Vec<_>> = cards.iter().map(|&old| {
                        let id = g.obj(old).moved_to.unwrap_or(old);
                        library.contains(&id).then_some(id)
                    }).collect();
                    if let Some(cards) = found {
                        self.reveal = Some(Preview {
                            public_owner: Some(player), viewer: g.next_alive_after(player),
                            zone: "Library", cards, message: "对手搜寻并展示了这些牌。",
                        });
                    }
                }
                if let Some((owner, (zone, message))) = room_reveal {
                    if owner == player && !cards.is_empty() && cards.iter().all(|&id| g.obj(id).owner == player) {
                        self.reveal = Some(Preview {
                            public_owner: Some(player), viewer: g.next_alive_after(player),
                            zone, cards: cards.clone(), message,
                        });
                    }
                }
                if !cards.is_empty() && resolving.is_some_and(|src|g.loki_board(src)) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Library",cards:cards.clone(),message:"幻境揭幕展示了这些牌。"});
                }
                if !cards.is_empty() && resolving.is_some_and(|src|g.ixalan_board(src)) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Library",cards:cards.clone(),message:"卡司勒尊神展示了这些牌。"});
                }
                if !cards.is_empty() && (delivered || resolving.is_some_and(|src|g.pizza_card(src))) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Library",cards:cards.clone(),message:"神秘披萨展示了这些牌。"});
                }
                if !cards.is_empty() && resolving.is_some_and(|src| practice::reveals_hand(g,src)
                    && !matches!(g.obj(src).card.name.as_str(),"Pelakka Predation"|"Ingenious Thief"))
                    && cards.iter().all(|&id| g.obj(id).owner == player && g.obj(id).zone==mtg_engine::Zone::Hand) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Hand",cards:cards.clone(),message:if resolving.is_some_and(|id|g.obj(id).card.name=="Merfolk Spy") {"对手随机展示了一张手牌。"}else{"对手展示了手牌。"}});
                }
                if cards.len()==1 && resolving.is_some_and(|src| g.obj(src).card.name == "Map Token" || !g.obj(src).token && practice::CARDS.binary_search_by_key(&g.obj(src).card.name.as_str(),|p|p.name).is_ok_and(|i|practice::CARDS[i].chain.is_some_and(|c|c.target=="Explore"))) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Library",cards:cards.clone(),message:"勘察展示了牌库顶牌。"});
                }
                if !cards.is_empty() && resolving.is_some_and(|src|g.obj(src).card.name=="Tracker's Instincts"
                    || (!g.obj(src).token && practice::CARDS.binary_search_by_key(&g.obj(src).card.name.as_str(), |p|p.name)
                        .is_ok_and(|i| practice::CARDS[i].chain.is_some_and(|c|c.event=="dig_wave" && c.ops[1].2==2)))) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Library",cards:cards.clone(),message:"对手展示了牌库顶的牌。"});
                }
                if cards.len()==1 && resolving.is_some_and(|src|g.obj(src).card.name=="Druidic Satchel") {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),
                        zone:"Library",cards:cards.clone(),message:"德鲁伊背包展示了牌库顶牌。"});
                }
                if !cards.is_empty() && cards.iter().all(|&id|g.obj(id).zone==mtg_engine::Zone::Library)
                    && matches!(g.pending(),Decision::PickCards{purpose:Purpose::CastCard,..}|Decision::Arrange{purpose:Purpose::LibraryOrder,..}){
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),zone:"Library",cards:cards.clone(),message:"展示的牌库顶牌"});
                }
                if cards.len()==1 && g.obj(cards[0]).card.name=="Zephyrim" && g.player(player).hand.contains(&cards[0]) {
                    self.reveal=Some(Preview{public_owner:Some(player),viewer:g.next_alive_after(player),zone:"Hand",cards:cards.clone(),message:"对手展示了风天使，触发奇迹。"});
                }
            }
            if amplify || cost_reveal {
                if let mtg_engine::Event::Revealed { player, ref cards }=event {
                    if player==who && !cards.is_empty() && cards.iter().all(|id|g.player(who).hand.contains(id)){
                        self.reveal=Some(Preview{ public_owner:Some(who),viewer:g.next_alive_after(who),zone:"Hand",cards:cards.clone(),message:if kindle{"对手展示了这些手牌来请援元素。"}else if cost_reveal{"对手展示了一张手牌来支付额外费用。"}else{"对手展示了这些手牌来增加+1/+1指示物。"} });
                    }
                }
            }
            if reveal_hand {
                if let mtg_engine::Event::Revealed { player, ref cards } = event {
                    if player == who && cards.len() == 1 && g.player(who).hand.contains(&cards[0]) {
                        self.reveal = Some(Preview {
                            public_owner: Some(who), viewer: g.next_alive_after(who),
                            zone: "Hand",
                            cards: cards.clone(),
                            message: "对手展示了这张手牌，使地重置进战场。",
                        });
                    }
                }
            }
            if let Some(message) = public_pick {
                if let mtg_engine::Event::Revealed { player, ref cards } = event {
                    if player == who && cards.len() == 1 {
                        self.reveal = g
                            .player(who)
                            .hand
                            .iter()
                            .copied()
                            .find(|&id| g.obj(id).moved_from == Some(cards[0]))
                            .map(|id| Preview {
                                public_owner: Some(who), viewer: g.next_alive_after(who),
                                zone: "Hand",
                                cards: vec![id],
                                message,
                            });
                    }
                }
            }
            if let mtg_engine::Event::Shuffled { player } = event {
                self.known.retain(|&(_, id)| g.obj(id).owner != player);
            }
        }
        // SA represents the hand selection as a search. Reveal only once the trigger resolves.
        if let Some((source,viewer,owner))=hand_search {
            if matches!(g.pending(),Decision::PickCards{purpose:Purpose::Search,source:Some(id),player,..}
                if source==id && player==viewer) && !g.player(owner).hand.is_empty() {
                self.reveal=Some(Preview{public_owner:Some(owner),viewer,zone:"Hand",
                    cards:g.player(owner).hand.clone(),message:"对手展示了手牌。"});
            }
        }
        // Only explicit public reveals fan out. Private peeks have one viewer.
        if let Some(preview) = &self.reveal {
            if let Some(owner) = preview.public_owner {
                self.pending_viewers = g.opponents(owner).into_iter()
                    .filter(|&p| p != preview.viewer).rev().collect();
            }
        }
        Ok(())
    }
}

#[test]
fn controlled_turn_projects_only_the_acting_hand_and_search_options() {
    let (a, b, c) = (PlayerId(0), PlayerId(1), PlayerId(2));
    let mut db = practice::catalog_db(&[]);
    let setup = serde_json::from_value(json!({"name":"controlled search","players":[
        {"hand":["Mountain"],"library":["Island"]},
        {"hand":["Galvanic Discharge"],"battlefield":["Flooded Strand"],
            "library":["Swamp","Island","Plains"]},
        {"hand":["Forest"]},{}],"start":{"turn":4,"active":1,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
    g.seat.controlling = Some((b, a));
    let memory = LibraryMemory::default();
    let ids = practice::Printings::default();
    let projected = |g: &Game| views(g, &ids, &memory, "standard", 1, true, &Selection::default());
    let frames = projected(&g);
    assert_eq!(g.pending().player(), Some(a));
    assert_eq!(g.acting_player(a), b);
    assert_eq!(acting_hand(&frames[0], g.acting_player(a))[0]["id"], g.player(b).hand[0].0 + 1);
    assert_eq!(acting_hand(&frames[0], c), &json!([]));
    assert_eq!(acting_hand(&frames[2], b), &json!([]));

    let source = g.battlefield[0];
    g.submit(a, Action::Activate { source, index:0, choices:Default::default() }).unwrap();
    for _ in 0..4 {
        let Decision::Priority { player } = g.pending() else { panic!("{:?}", g.pending()) };
        if player == a && g.acting_player(a) == a {
            assert_eq!(acting_hand(&frames[0], g.acting_player(a))[0]["id"], g.player(a).hand[0].0 + 1);
        }
        g.submit(player, Action::Pass).unwrap();
    }
    let pending = g.pending();
    let Decision::PickCards { player, purpose:Purpose::Search, ref options, .. } = pending else {
        panic!("{pending:?}");
    };
    assert_eq!(player, a);
    assert_eq!(options.len(), 2);
    assert!(options.iter().all(|&id| library_option(&g, &pending, a, id)));
    assert!(!library_option(&g, &pending, c, options[0]));
    assert!(!library_option(&g, &pending, a, g.player(a).library[0]));
    let swamp = *g.player(b).library.iter().find(|&&id| g.obj(id).card.name == "Swamp").unwrap();
    assert!(!library_option(&g, &pending, a, swamp));
    assert!(projected(&g).iter().all(|v| v["players"][1]["libraryCards"] == json!([])));
    let chosen = options[0];
    g.submit(a, Action::PickCards { cards:vec![chosen] }).unwrap();
    let land = g.obj(chosen).moved_to.unwrap();
    assert!(g.battlefield.contains(&land) && g.obj(land).controller == b);
    g.seat.controlling = None;
    assert_eq!(acting_hand(&projected(&g)[0], b), &json!([]));
}

#[test]
fn sacrificed_land_search_keeps_the_old_source_after_a_second_move() {
    let (a, b) = (PlayerId(0), PlayerId(1));
    let mut db = practice::catalog_db(&[]);
    let setup = serde_json::from_value(json!({"name":"sacrificed source","players":[
        {"battlefield":["Fabled Passage"],"library":["Plains","Island"]},
        {"hand":["Noxious Revival"],"battlefield":["Forest"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
    let source = g.battlefield[0];
    g.submit(a, Action::Activate { source, index:0, choices:Default::default() }).unwrap();
    let grave = g.obj(source).moved_to.unwrap();
    g.submit(a, Action::Pass).unwrap();
    g.submit(b, Action::cast(g.player(b).hand[0], vec![Target::Object(grave)])).unwrap();
    for _ in 0..4 {
        let Decision::Priority { player } = g.pending() else { panic!("{:?}", g.pending()) };
        g.submit(player, Action::Pass).unwrap();
    }
    let hidden = g.obj(grave).moved_to.unwrap();
    assert!(g.player(a).library.contains(&hidden));
    assert!(matches!(g.pending(), Decision::PickCards { purpose:Purpose::Search, .. }));
    assert!(resolving_battlefield_source(&g, source));
    assert!(!resolving_battlefield_source(&g, grave));
    let sel = Selection::default();
    let ids = practice::Printings::default();
    let menu = practice::menu(&g, &sel, false).unwrap();
    assert!(followup_request(&g, source, &ids, &sel, &menu, b).is_err());
    let req = followup_request(&g, source, &ids, &sel, &menu, a).unwrap();
    assert_eq!(req["sourceCardId"], source.0 + 1);
    assert_eq!(req["sourceCard"]["zone"], "Battlefield");
    assert_eq!(req["selectionPurpose"], "librarySearch");
    assert!(req["options"].as_array().unwrap().iter().all(|opt| opt["card"]["id"] != hidden.0 + 1));
}

#[test]
fn earthbent_land_order_uses_its_new_public_object() {
    use mtg_engine::decision::Choices;
    let a = PlayerId(0);
    let mut db = practice::catalog_db(&[]);
    for (removal, watcher, zone) in [
        ("Murder", "Zulaport Cutthroat", "Graveyard"),
        ("Swords to Plowshares", "Soulherder", "Exile"),
    ] {
        let setup = serde_json::from_value(json!({"name":"earthbend trigger order","players":[
            {"hand":[removal],"battlefield":["Ba Sing Se","Forest","Forest","Forest",
                "Swamp","Swamp","Swamp","Swamp","Plains","Plains","Plains",watcher]},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
        let mut memory = LibraryMemory::default();
        let mut ids = practice::Printings::default();
        let (source, land) = (g.battlefield[0], g.battlefield[1]);
        let index = g.activated_of(source).iter().position(|ab| !ab.ability.slots.is_empty()).unwrap();
        let choices = Choices { targets:vec![vec![Target::Object(land)]], ..Default::default() };
        let cast = Action::cast(g.player(a).hand[0], vec![Target::Object(land)]);
        for action in [Action::Activate { source, index, choices }, cast] {
            memory.submit(&mut g, &mut ids, a, action).unwrap();
            for _ in 0..2 {
                let (who, answer) = mtg_engine::scenario::default_answer(&g).unwrap();
                memory.submit(&mut g, &mut ids, who, answer).unwrap();
            }
        }
        assert!(matches!(g.pending(), Decision::PickOptions { purpose:Purpose::TriggerOrder, .. }));
        let departed = g.obj(land).moved_to.unwrap();
        assert!(g.trigger_order_candidates(a).iter().any(|t|
            t.source == departed && tapped_self_return(&t.ability)));
        for view in views(&g, &ids, &memory, "standard", 1, true, &Selection::default()) {
            assert!(public_order_source(&view, land).is_none());
            let face = public_order_source(&view, departed).unwrap();
            assert_eq!(face["zone"], zone);
            assert_eq!(face["name"], "Forest");
        }
        memory.submit(&mut g, &mut ids, a, Action::PickOptions { picks:vec![1, 0] }).unwrap();
        for view in views(&g, &ids, &memory, "standard", 1, true, &Selection::default()) {
            assert!(view["stackItems"].as_array().unwrap().iter().any(|item|
                item["source"]["id"] == departed.0 + 1 && item["source"]["zone"] == zone &&
                item["description"] == RETURN_TAPPED));
        }
        for _ in 0..4 {
            let (who, answer) = mtg_engine::scenario::default_answer(&g).unwrap();
            memory.submit(&mut g, &mut ids, who, answer).unwrap();
        }
        let returned = g.obj(departed).moved_to.unwrap();
        assert!(g.battlefield.contains(&returned) && g.obj(returned).tapped);
    }
}

#[test]
fn entering_attackers_choose_defenders() {
    let mut db = practice::catalog_db(&[]);
    let actor = PlayerId(1);
    for seats in [2, 4] {
        let mut players = vec![json!({"library":["Forest"]}); seats];
        players[0] = json!({"battlefield":["Karn, the Great Creator","Ugin, Eye of the Storms"]});
        players[1] = json!({"battlefield":["Dalkovan Encampment","Plains","Plains","Plains","Runeclaw Bear"]});
        let setup = serde_json::from_value(json!({"name":"enter attacking","players":players,
            "start":{"turn":4,"active":1,"phase":"main1"}})).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
        let mut memory = LibraryMemory::default();
        let mut ids = practice::Printings::default();
        let find = |name: &str| *g.battlefield.iter().find(|&&id| g.obj(id).card.name == name).unwrap();
        let (land, bear, karn) = (find("Dalkovan Encampment"), find("Runeclaw Bear"), find("Karn, the Great Creator"));
        let activate = g.legal_actions_of_card(actor, land).into_iter()
            .find(|a| matches!(a, Action::Activate { .. })).unwrap();
        memory.submit(&mut g, &mut ids, actor, activate).unwrap();
        for _ in 0..24 {
            let (who, action) = match g.pending() {
                Decision::PickTargets { purpose: Purpose::AttackDefender, .. } => break,
                Decision::DeclareAttackers { player, .. } => (player, Action::DeclareAttackers {
                    attackers: vec![(bear, Target::Player(PlayerId(0)))],
                }),
                _ => mtg_engine::scenario::default_answer(&g).unwrap(),
            };
            memory.submit(&mut g, &mut ids, who, action).unwrap();
        }
        let mut attacks = vec![];
        let opponent = PlayerId(if seats == 4 { 3 } else { 0 });
        for chosen in [Target::Object(karn), Target::Player(opponent)] {
            let Decision::PickTargets { player, source: Some(id), purpose: Purpose::AttackDefender,
                options, min: 1, max: 1 } = g.pending() else { panic!("expected a defender for each warrior") };
            assert_eq!(player, actor);
            assert_eq!(options.len(), seats + 1);
            assert!(!options.contains(&Target::Player(actor)));
            let sel = Selection::default();
            let menu = practice::menu(&g, &sel, false).unwrap();
            assert_eq!(menu.kind, "InputSelectTargets");
            assert_eq!(menu.choices.len(), options.len());
            let projected = views(&g, &ids, &memory, "modern", 2, false, &sel);
            assert!(projected[1]["players"][1]["battlefield"].as_array().unwrap().iter()
                .any(|c| c["id"] == id.0 + 1 && c["token"] == true));
            let (kind, n) = practice::defender_key(chosen);
            let key = format!("{kind}:{n}");
            let choice = menu.choices.into_iter().find(|c| c.key == key).unwrap();
            let Answer::Submit(action) = choice.answer else { panic!("defender must submit immediately") };
            memory.submit(&mut g, &mut ids, actor, action).unwrap();
            attacks.push((id, chosen));
        }
        let combat = g.combat.as_ref().unwrap();
        assert_eq!(combat.attackers.len(), 3);
        for attack in attacks {
            assert!(combat.attackers.contains(&attack));
        }
    }
}

#[test]
fn copied_permanents_make_tokens_even_after_the_source_leaves() {
    use mtg_engine::decision::Choices;
    let mut db = practice::catalog_db(&[]);
    let a = PlayerId(0);
    for seats in [2, 4] {
        for stage in [false, true] {
            let mut players = vec![json!({"library":["Forest"]}); seats];
            players[0] = if stage {
                json!({"hand":["Dark Depths"],"battlefield":["Thespian's Stage","Forest","Forest"]})
            } else {
                json!({"hand":["Superior Spider-Man","Murder"],"graveyard":["Greedy Freebooter"],
                    "library":["Island","Swamp"],"battlefield":["Island","Island","Swamp","Swamp","Swamp","Swamp","Swamp"]})
            };
            let setup = serde_json::from_value(json!({"name":"copied token producer","players":players,
                "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
            let mut memory = LibraryMemory::default();
            let mut ids = practice::Printings::default();
            let first = g.player(a).hand[0];
            let source = if stage {
                memory.submit(&mut g, &mut ids, a, Action::PlayLand { card:first, back:false }).unwrap();
                let stage = *g.battlefield.iter().find(|&&id| g.obj(id).card.name=="Thespian's Stage").unwrap();
                let depths = *g.battlefield.iter().find(|&&id| g.obj(id).card.name=="Dark Depths").unwrap();
                let index = g.activated_of(stage).iter().position(|ab| !ab.ability.slots.is_empty()).unwrap();
                let choices = Choices {targets:vec![vec![Target::Object(depths)]], ..Default::default()};
                memory.submit(&mut g, &mut ids, a, Action::Activate {source:stage,index,choices}).unwrap();
                stage
            } else {
                let pirate = g.player(a).graveyard[0];
                memory.submit(&mut g, &mut ids, a, Action::cast(first, vec![])).unwrap();
                for _ in 0..24 {
                    if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) { break; }
                    let (who, action) = match g.pending() {
                        Decision::PickCards { player, options, .. } if options.contains(&pirate) =>
                            (player, Action::PickCards { cards:vec![pirate] }),
                        _ => mtg_engine::scenario::default_answer(&g).unwrap(),
                    };
                    memory.submit(&mut g, &mut ids, who, action).unwrap();
                }
                let spider = *g.battlefield.iter().find(|&&id| g.obj(id).card.name=="Superior Spider-Man").unwrap();
                let murder = g.player(a).hand[0];
                memory.submit(&mut g, &mut ids, a, Action::cast(murder, vec![Target::Object(spider)])).unwrap();
                spider
            };
            for _ in 0..32 {
                if !ids.tokens.is_empty() { break; }
                let (who, action) = match g.pending() {
                    Decision::PickCards { player, purpose:Purpose::LegendKeep, .. } =>
                        (player, Action::PickCards {cards:vec![source]}),
                    _ => mtg_engine::scenario::default_answer(&g).unwrap(),
                };
                memory.submit(&mut g, &mut ids, who, action).unwrap();
            }
            assert!(!g.battlefield.contains(&source));
            assert_eq!(ids.tokens.len(), 1);
            let (&id, &(key, spec)) = ids.tokens.iter().next().unwrap();
            assert_eq!(key, ids.key(&g, source));
            assert_eq!(spec.key, if stage { "marit_lage" } else { "c_a_treasure_sac" });
            assert!(g.battlefield.contains(&id));
            for seat in 0..seats {
                let face = card(&g, &ids, &g.card_view_for(id, PlayerId(seat as u8)), "Battlefield");
                assert_eq!(face["tokenSourcePrintingKey"], key);
                assert_eq!(face["token"], true);
                assert_eq!(face["currentRules"], spec.keywords);
                if stage { assert_eq!(face["power"], 20); }
            }
        }
    }
}

#[test]
fn thief_look_is_only_for_the_viewer() {
    let (a,b)=(PlayerId(0),PlayerId(1));
    let mut db=practice::catalog_db(&[]);
    let spec=serde_json::from_value(json!({"name":"thief","players":[
        {"hand":["Ingenious Thief"],"battlefield":["Island","Island"]},
        {"hand":["Mountain","Forest"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g=mtg_engine::scenario::build(&mut db,&spec).unwrap();
    let mut memory=LibraryMemory::default();
    let mut ids=practice::Printings::default();
    let thief=g.player(a).hand[0];
    memory.submit(&mut g,&mut ids,a,Action::cast(thief,vec![])).unwrap();
    for _ in 0..10 {
        if memory.reveal.is_some(){break;}
        let (who,act)=match g.pending(){
            Decision::Priority{player}=>(player,Action::Pass),
            Decision::PickTargets{player,..}=>(player,Action::PickTargets{targets:vec![mtg_engine::Target::Player(b)]}),
            other=>panic!("{other:?}"),
        };
        memory.submit(&mut g,&mut ids,who,act).unwrap();
    }
    let peek=memory.reveal.as_ref().unwrap();
    assert_eq!((peek.viewer,peek.public_owner,peek.zone),(a,None,"Hand"));
    assert_eq!(peek.cards,g.player(b).hand);
    assert!(memory.pending_viewers.is_empty());
    memory.acknowledge();
    assert!(memory.reveal.is_none());
}

fn project_command_actions(view:&mut Value,menu:&practice::Menu){
    let targets=menu.choices.iter().filter_map(|c|c.key.strip_prefix("card:")?.parse::<u32>().ok())
        .collect::<std::collections::HashSet<_>>();
    let playable=view["players"].as_array().into_iter().flatten()
        .flat_map(|p|p["commandCards"].as_array().into_iter().flatten()
            .chain(p["effectMarkers"].as_array().into_iter().flatten().filter(|m|m["name"]=="英雄任务" || m["name"]=="光雷驿悬赏" || m["name"].as_str().is_some_and(|s|s.starts_with("龙暴 · ")))))
        .chain(view["planarCards"].as_array().into_iter().flatten())
        .filter(|c|c["id"].as_u64().is_some_and(|n|targets.contains(&(n as u32))))
        .filter(|c|c["faceDown"]!=true || c["knownFacePrintingKey"].as_str().is_some_and(|s|!s.is_empty()))
        .cloned().collect::<Vec<_>>();
    if !playable.is_empty(){view["playableCommand"]=Value::Array(playable);}
}

fn mode_card(g:&Game,ids:&practice::Printings,id:ObjectId,viewer:PlayerId)->Value{
    let mut face=card(g,ids,&g.card_view_for(id,viewer),"Command");
    face["markerKind"]=json!(practice::modes_live::kind(g,id));
    face["controllerSeat"]=(g.obj(id).controller.0+1).into();
    if let Some((name,names))=g.agenda_for(id,viewer){
        if g.agenda_hidden(id) {
            let key=ids.key(g,id);
            let p=practice::printing_by_key(key);
            face["knownFacePrintingKey"]=key.into();
            face["knownFaceName"]=p.zh.into();
            face["knownFaceRules"]=p.self_trigger.into();
            face["printingKey"]=key.into();
            face["name"]=name.into();
            face["currentRules"]=p.self_trigger.into();
        }
        face["namedCards"]=json!(names);
        if let Some(number)=g.conspiracy_number(id){face["chosenNumber"]=number.into();}
    }
    face
}

// A BO3 room borrows a pool for the series only. Follow the original physical
// cards through zone changes, including ante exchanges. Never export new tokens,
// conjured cards, copies or any private identity that did not change hands.
fn match_ownership(g: &Game, ids: &practice::Printings, winners: &[PlayerId]) -> Vec<Value> {
    let mut changes = Vec::new();
    if !ids.room_ante { return changes; }
    for &(root, owner, reserve) in &ids.registered {
        let mut now = root;
        while let Some(next) = g.obj(now).moved_to { now = next; }
        let mut recipient = g.obj(now).owner;
        if let [winner] = winners {
            if g.obj(now).zone == mtg_engine::Zone::Command && g.virtual_ante().contains(&now) {
                recipient = *winner;
            }
        }
        if owner != recipient {
            changes.push(json!({"cardId":root.0+1,"fromOwnerSeat":owner.0+1,"toOwnerSeat":recipient.0+1,
                "printingKey":ids.key(g,root),"fromSideboard":reserve,
                "fromSection":if reserve {"Sideboard"} else {"Main"}}));
        }
    }
    changes
}

fn party_face(g: &Game, id: ObjectId) -> Value {
    let obj = g.obj(id);
    let p = obj.owner;
    let name = g.party_name(id).expect("registered event marker");
    let guide = name != "阿肯宝石";
    let points = g.party_points(p);
    if g.loki_board(id) {
        let rule="在你每回合的第一个行动阶段选择一项未使用的诡计。";
        let tricks=g.loki_tricks().map(|(name,rules,marked)|json!({"name":name,"rules":rules,"marked":marked})).collect::<Vec<_>>();
        return json!({"id":id.0+1,"name":name,"zone":"Command","ownerSeat":p.0+1,"controllerSeat":p.0+1,
            "effectMarker":true,"emblem":false,"markerKind":"effect","currentType":"效应","originalRules":rule,"currentRules":rule,
            "markerStatus":format!("已用诡计 {}/10",g.loki_tricks().filter(|t|t.2).count()),"lokiTricks":tricks});
    }
    let rule = if g.ixalan_enabled(){g.ixalan_rules(p)} else if g.pizza_enabled(){g.pizza_rule()} else if g.clans_enabled(){g.clan_rule(p)} else if g.frontier_enabled() {
        "结束步骤开始时，把两枚赏金指示物分配到地点。守法市民每回合限一次，于法术时机抢劫一个地点并拿走全部赏金。逃犯可于法术时机支付{X}移去自己身上的X枚赏金。守法市民的一个或更多生物对逃犯造成战斗伤害时，市民抓一张牌，逃犯每枚赏金失去1点生命并清空赏金。".to_owned()
    } else if g.rings_enabled() {
        if name=="力量之戒" { "选择你的中洲阵营。".into() } else {
            format!("每当一位主将进场时，{}若是你的主将，再抓一张牌。\n抓牌步骤后选择一戒。全桌共用各类戒指的格数。填满一类时，获得奖励，清空该类格数，然后将你的阵营翻至诱惑面。\n诱惑期间阵营异能失效。抓牌步骤后失去4点生命，然后可以支付{{2}}翻回正面。若如此作，每位对手抓一张牌，你本回合不能再选戒。",g.faction_boon(p))
        }
    } else if g.nauctis_enabled() {
        let threshold = "落坟20——在你位于广袤海域期间，只要你坟墓场中有二十张或更多永久物牌，你便进入雄伟大洋。";
        match name {
            "深潜" => "此生物深潜时不能被阻挡，直到其在攻击时造成战斗伤害为止。".to_owned(),
            "雄伟大洋" => format!("{threshold}\n\n撒饵诱鱼——在你的第一个行动阶段开始时，派出一个3/3红色的鲨鱼衍生生物。本回合，你施放的下一个生物咒语具有吞噬3和「当此生物进场时，如果它吞噬了生物，则它深潜」（其无法被阻挡，直到其在攻击时造成战斗伤害为止）。"),
            _ => threshold.to_owned(),
        }
    } else if g.quests_enabled() { g.quest_rules() } else if guide {
        "己方生物首次对玩家造成战斗伤害时，若宝石无主，你获得阿肯宝石。".to_owned()
    } else {
        format!("胜利点 {points}/3。你操控的生物得+1/+1。你的结束步骤开始时抓一张牌，维持开始时获得一点胜利点。")
    };
    json!({"id":id.0+1,"name":name,"zone":"Command","ownerSeat":p.0+1,"controllerSeat":p.0+1,
        "effectMarker":guide,"emblem":!guide,"markerKind":if guide {"effect"} else {"emblem"},
        "currentType":if guide {"效应"} else {"徽记"},"originalRules":rule,"currentRules":rule,
        "markerStatus":if g.ixalan_enabled(){g.ixalan_status(p)}else if g.pizza_enabled(){g.pizza_status()} else if g.clans_enabled(){g.clan_status(p)} else if g.frontier_enabled() {g.frontier_status(p)} else if g.rings_enabled() {g.ring_status(p)} else if g.quests_enabled() {g.quest_status(p)} else if guide && points>0 {format!("胜利点 {points}/3")}else{String::new()}})
}

fn views(
    g: &Game,
    ids: &practice::Printings,
    memory: &LibraryMemory,
    format: &str,
    actor: u8,
    can_respond: bool,
    selection: &Selection,
) -> Vec<Value> {
    // Both seats see the same public links. Rebuild from current object IDs
    // so moving an attachment or leaving play cannot preserve an old host.
    let mut attached = std::collections::HashMap::<ObjectId, Vec<u32>>::new();
    for &id in &g.battlefield {
        if let Some(host) = g.obj(id).attached_to {
            attached.entry(host).or_default().push(id.0 + 1);
        }
    }
    let table_public = practice::table_live::public_cards(g);
    let planar=g.planar_view();
    let commands=g.command_cards();
    (0..g.players.len() as u8).map(|i| {
        let v = g.view_for(PlayerId(i));
        let players:Vec<_> = v.seats.iter().map(|s| {
            let mut snow = [0u32; 6];
            for unit in g.player(s.id).pool.units().iter().filter(|m| m.snow) {
                snow[unit.color] += 1;
            }
            let mut pool = Vec::new();
            for (i,symbol) in ["W","U","B","R","G","C"].iter().enumerate() {
                for (is_snow,count) in [(false,s.mana_pool[i]-snow[i]),(true,snow[i])] {
                    if count == 0 { continue; }
                    let prefix = if is_snow { "mana:S:" } else { "mana:" };
                    pool.push(json!({"id":format!("{prefix}{symbol}"),"symbol":symbol,"snow":is_snow,"count":count}));
                }
            }
            let cards = |cs:&[CardView],zone:&str| cs.iter().map(|c|card(g,ids,c,zone)).collect::<Vec<_>>();
            let sideboard: Vec<_> = if s.id == v.viewer {
                g.player(s.id).sideboard.iter()
                    .map(|&id| card(g,ids,&g.card_view_for(id, v.viewer),"Sideboard")).collect()
            } else { Vec::new() };
            // SA also stores invisible temporary permissions here. Only expose actual emblems.
            let mut emblems:Vec<_>=g.mem.command.iter().copied().filter(|&id|g.obj(id).controller==s.id && matches!(g.obj(id).card.name.as_str(),practice::HERO_EMBLEM|practice::BEAST_EMBLEM|practice::OKO_EMBLEM|"全知全能徽记"))
                .map(|id|card(g,ids,&g.card_view(id),"Command")).collect();
            if let Some(id) = g.party_stone().filter(|&id|g.obj(id).owner==s.id) {
                emblems.push(party_face(g, id));
            }
            let field:Vec<_> = v.battlefield.iter().filter(|c| c.controller == s.id).map(|c| {
                let mut v = card(g,ids,c,"Battlefield");
                if c.face_down && c.controller==PlayerId(i) {
                    let p=practice::printing(&g.obj(c.id).card.name);
                    v["knownFacePrintingKey"]=ids.key(g,c.id).into();
                    v["knownFaceName"]=p.zh.into();
                    if let Some(morph)=p.chain.filter(|c|c.target=="Morph") {
                        let cost=practice::cost_symbols(morph.cost);
                        let extra=if morph.ops[0].1==1 { "，并在其上放置一个+1/+1指示物" } else { "" };
                        let pay=if cost.starts_with('{'){"支付"}else{""};
                        v["knownFaceRules"]=format!("{pay}{cost}将其翻回正面{extra}。").into();
                    }
                }
                if s.markers.ring_bearer == Some(c.id) {
                    v["ringBearer"] = true.into();
                }
                if let Some(sources) = attached.get(&c.id) {
                    v["attachedByIds"] = json!(sources);
                }
                if !c.face_down && (g.is_creature(c.id)
                    || g.obj(c.id).def.types.has(mtg_engine::card::CardType::Creature)
                    || attached.contains_key(&c.id)) {
                    continuous_creature(g, c.id, &mut v, attached.contains_key(&c.id));
                }
                // The other seat sees the declaration only after it is submitted to SA.
                if i + 1 != actor { return v; }
                if let Some((_,p))=selection.attackers.iter().find(|(a,_)|*a==c.id) { v["attacking"]=true.into(); let (kind,id)=practice::defender_key(*p);v["defenderKind"]=kind.into();v["defenderId"]=id.into(); }
                if !selection.blocks.is_empty() {
                    let targets:Vec<_>=selection.blocks.iter().filter(|(b,_)|*b==c.id).map(|(_,a)|a.0+1).collect();
                    if !targets.is_empty() {
                        v["blocking"]=true.into();v["blockedAttackerIds"]=json!(targets);
                    }
                }
                v
            }).collect();
            let mut known = Vec::new();
            if !memory.known.is_empty() {
                for (pos,&id) in g.player(s.id).library.iter().rev().enumerate() {
                    if memory.known.contains(&(v.viewer, id)) {
                        known.push(json!({"position":pos+1,"publicInfo":false,"card":card(g,ids,&g.card_view_for(id,v.viewer),"Library")}));
                    }
                }
            }
            let energy = g.player_counter(s.id, &mtg_engine::card::CounterKind::Named("ENERGY".into()));
            let mut counters = if energy > 0 { vec![json!({"kind":"ENERGY","label":"能量","count":energy})] } else { Vec::new() };
            let poison = g.player_counter(s.id, &mtg_engine::card::CounterKind::Named("POISON".into()));
            if poison > 0 {
                counters.push(json!({"kind":"POISON","label":"中毒","count":poison}));
            }
            let tickets = g.tickets_of(s.id);
            if tickets > 0 {
                counters.push(json!({"kind":"TICKET","label":"门票","count":tickets}));
            }
            // Teammates see each other's hands, never their library or sideboard.
            // Ordinary alliances (including the heroes against the archenemy) stay private.
            let hand = if s.id!=v.viewer && ((g.seat.shared_life && g.same_team(s.id,v.viewer)) || g.loki_share(v.viewer,s.id)) {
                g.player(s.id).hand.iter().map(|&id|card(g,ids,&g.card_view_for(id,s.id),"Hand")).collect()
            } else { cards(s.hand.as_deref().unwrap_or_default(),"Hand") };
            let mut seat = json!({"seat":s.id.0+1,"targetId":s.id.0+1,"controllingSeat":s.id.0+1,"life":s.life,"eliminated":s.lost,"libraryCards":known,"counters":counters,
                "attractionDeckCount":g.attraction_deck_len(s.id),"contraptionDeckCount":g.contraption_deck_len(s.id),
                "crankCounter":g.crank_counter(s.id),"schemeDeckCount":g.scheme_deck_len(s.id),"team":g.team_of(s.id),
                "handCount":s.hand_count,"libraryCount":s.library_count,"hand":hand,
                "battlefield":field,"emblems":emblems,
                "effectMarkers":g.party_guide(s.id).into_iter().chain(g.dive_markers(s.id)).map(|id|party_face(g,id)).collect::<Vec<_>>(),
                "commanders":s.command.iter().filter(|c|g.is_commander(c.id)).map(|c|card(g,ids,c,"Command")).collect::<Vec<_>>(),
                "commanderCastCounts":g.seat.commanders.iter().filter(|(p,_)|*p == s.id)
                    .map(|(_,root)|g.seat.tax.get(root).copied().unwrap_or(0)).collect::<Vec<_>>(),
                "anteCards":table_public[s.id.0 as usize].iter().copied()
                    .filter(|&(_,kind)|ids.room_ante && kind=="ante")
                    .map(|(id,_)|card(g,ids,&g.card_view(id),"Ante")).collect::<Vec<_>>(),
                "commandCards":g.companion_of(s.id).into_iter().map(|id|card(g,ids,&g.card_view(id),"Command"))
                    .chain(s.command.iter().filter(|c|g.expedition_trait(c.id) || g.seat.expedition_carry.contains(&c.id))
                        .map(|c|card(g,ids,c,"Command")))
                    .chain(practice::prepare_bridge::command_cards(g,ids,s.id))
                    .chain(commands.iter().copied().filter(|&id|g.obj(id).owner==s.id &&
                        matches!(practice::modes_live::kind(g,id),Some("scheme"|"vanguard"|"conspiracy")))
                        .map(|id|mode_card(g,ids,id,v.viewer)))
                    .chain(table_public[s.id.0 as usize].iter().copied().filter(|&(_,kind)| !ids.room_ante || kind!="ante").map(|(id,kind)| {
                        let mut face = card(g,ids,&g.card_view(id),"Command");
                        face["markerKind"]=kind.into();
                        face
                    })).collect::<Vec<_>>(),"graveyardCards":cards(&s.graveyard,"Graveyard"),"graveyard":s.graveyard.iter().map(|c|&c.name).collect::<Vec<_>>(),
                "exileCount":s.exile.len(),"exileCards":cards(&s.exile,"Exile"),"manaPool":s.mana_pool,
                "snowManaPool":snow,"manaPoolEntries":pool,"sideboardCards":sideboard});
            if s.markers.speed > 0 {
                seat["speed"] = s.markers.speed.into();
            }
            if let Some(face) = g.seat.dungeons.get(&s.id)
                .and_then(|run| practice::dungeon::marker(g, run.dungeon))
            {
                seat["effectMarkers"].as_array_mut().unwrap().push(face);
            }
            if let Some(dungeons) = g.seat.completed.get(&s.id).filter(|v| !v.is_empty()) {
                seat["completedDungeons"] = json!(dungeons);
            }
            if s.markers.ring_level > 0 {
                // The emblem stops at four abilities. The number of temptations does not.
                let count = memory.temptations.get(&s.id).copied().unwrap_or(0);
                seat["ringTemptedCount"] = count.max(s.markers.ring_level).into();
                seat["ringLevel"] = s.markers.ring_level.into();
                if let Some(id) = s.markers.ring_bearer {
                    seat["ringBearerId"] = (id.0 + 1).into();
                }
            }
            seat
        }).collect();
        // SA's public stack preserves the internal order but omits the trigger bit.
        let stack:Vec<_> = v.stack.iter().zip(&g.stack).enumerate().rev().map(|(i,(s, item))| {
            debug_assert_eq!(s.source.id, item.source);
            let entry=g.stack_item_object(i).expect("missing SA stack object");
            let triggered = item.ctx.more.as_ref().is_some_and(|m| m.triggered);
            let kind = if s.is_spell { "spell" } else if triggered { "trigger" } else { "ability" };
            if let Some(description) = g.party_ability(item) {
                return json!({"id":entry.0+1,"kind":kind,"controllerSeat":s.controller.0+1,
                    "source":if g.party_name(item.source).is_some() { party_face(g,item.source) }
                        else { card(g,ids,&s.source,"Battlefield") },"description":description,
                    "targets":s.targets.iter().flatten().map(|t|stack_target(g,ids,&v,t)).collect::<Vec<_>>()});
            }
            if g.expedition_trait(item.source) {
                return json!({"id":entry.0+1,"kind":kind,"controllerSeat":s.controller.0+1,
                    "source":card(g,ids,&s.source,"Command"),"description":practice::printing(&s.source.name).self_trigger,
                    "targets":s.targets.iter().flatten().map(|t|stack_target(g,ids,&v,t)).collect::<Vec<_>>()});
            }
            if let Some((face, description)) = dungeon_trigger(g, item.source, item.ability.as_deref()) {
                return json!({"id":entry.0+1,"kind":kind,"controllerSeat":s.controller.0+1,
                    "source":face, "description":description,
                    "targets":s.targets.iter().flatten().map(|t|stack_target(g,ids,&v,t)).collect::<Vec<_>>()});
            }
            // Sacrificed tokens remain the source of their ability on the stack.
            let token = ids.tokens.get(&item.source);
            // Command-zone effects have no printing key. Never look up
            // an empty string as a printed card for a party token trigger.
            if let Some((_,spec))=token.filter(|(key,_)|key.is_empty()) {
                let description=match spec.key {
                    "r_4_4_dragon_flying" if g.clans_enabled() && g.step!=mtg_engine::state::Step::End=>
                        "动员3：派出三个已横置且正进行攻击的1/1红色战士。下一个结束步骤开始时牺牲它们。",
                    "r_1_1_warrior"|"r_4_4_dragon_flying" if g.clans_enabled()=>"牺牲由动员派出的战士衍生物。",
                    _=>spec.keywords,
                };
                return json!({"id":entry.0+1,"kind":kind,"controllerSeat":s.controller.0+1,
                    "source":card(g,ids,&s.source,"Battlefield"),"description":description,
                    "targets":s.targets.iter().flatten().map(|t|stack_target(g,ids,&v,t)).collect::<Vec<_>>()});
            }
            let source = match token {
                Some((key, _)) => practice::printing_by_key(key),
                None => practice::prepare_bridge::face(g,item.source)
                    .or_else(||practice::prepare_bridge::face(g,g.effect_host(item.source)))
                    .unwrap_or_else(||practice::printing(&g.obj(g.effect_host(item.source)).card.name)),
            };
            let detail;
            let crewing = kind=="ability" && g.obj(item.source).zone == mtg_engine::Zone::Battlefield
                && (source.chain.is_some_and(|c|c.target=="Crew")
                    || item.ability.as_ref().is_some_and(|a|a.nodes.iter().any(|n|
                        matches!(n.effect,mtg_engine::card::Effect::Form(mtg_engine::card::faces::FormEffect::Crewed)))));
            // The source has changed zones as a cost. A hand cycling ability
            // on the same card must keep its own text and zone.
            let grave_copy = kind=="ability" && item.ability.as_ref().is_some_and(|a|
                a.nodes.iter().any(|n|matches!(n.effect,mtg_engine::card::Effect::Keyword(
                    mtg_engine::card::keyword::additions::KwEffect::TokenCopyOfCard { .. }))));
            let merged=item.ctx.more.as_ref().and_then(|ctx|practice::mutate_bridge::source(g,item.source,ctx.trigger_index,ctx.ability_index));
            let level_text = practice::levels_bridge::stack_text(g, item, kind);
            // A targeted token trigger is distinct from the spell that created it.
            let token_trigger = token
                .filter(|_| triggered && item.targets.iter().flatten().next().is_some())
                .map(|(_, spec)| practice::targeted_token_text(spec))
                .filter(|text| !text.is_empty());
            let upkeep_loss = practice::upkeep_loss_effect(g, item);
            let description = match kind {
                "trigger" if item.ability.as_ref().is_some_and(|ab| tapped_self_return(ab)) => RETURN_TAPPED,
                "trigger" if upkeep_loss.is_some() => {
                    let (mana, loss) = upkeep_loss.unwrap();
                    detail = format!("除非你支付{{{mana}}}，否则{loss}此永久物。");
                    &detail[..]
                }
                "trigger"|"ability" if practice::table_live::auxiliary(g,item.source) => source.self_trigger,
                "trigger" | "ability" if merged.is_some_and(|p|practice::mutate_bridge::price(p).is_some()) => merged.unwrap().self_trigger,
                _ if level_text.is_some() => level_text.as_deref().unwrap(),
                "spell" if s.source.face_down => "面朝下的生物咒语",
                "spell" if source.name != s.source.name && practice::reverse(source,"AlignedRules").is_some()
                    && practice::reverse(source,"SideRules").is_some() =>
                    practice::reverse(source,"SideSpell").unwrap(),
                "spell" if g.prepared_cast_source(item.source).is_some()=>source.self_trigger,
                "spell" | "trigger" | "ability" if token.is_none()
                    && practice::reverse(source,"ReverseRules").is_some() =>
                    if g.shows_back(item.source) {practice::reverse(source,"ReverseRules").unwrap()}
                    else { source.self_trigger },
                "ability" if token.is_some() => match token.unwrap().1.key {
                    "c_a_food_sac" => "你获得3点生命。",
                    "c_a_clue_draw" | "c_a_blood_draw" => "抓一张牌。",
                    "c_a_lander_search" => "从你的牌库中搜寻一张基本地牌，将之横置放进战场，然后洗牌。",
                    "c_a_map_explore" => "令目标由你操控的生物勘察。",
                    "r_1_1_mercenary_pump_sorcery" => "目标由你操控的生物得+1/+0直到回合结束。",
                    "w_1_1_kithkin_soldier_goldmeadow_harrier" => "横置目标生物。",
                    "r_2_2_dragon_flying_firebreathing" => "此生物得+1/+0直到回合结束。",
                    "c_a_mutagen" => "在目标生物上放置一个+1/+1指示物。",
                    "u_empower" if item.ability.as_ref().is_some_and(|a| a.nodes.iter().any(|n|
                        matches!(n.effect, mtg_engine::card::Effect::Draw { .. }))) => "抓一张牌。",
                    "u_empower" => "刺探1。",
                    _ => token.unwrap().1.keywords,
                },
                "spell" | "trigger" if token.is_none() && (practice::split_bridge::split(g,item.source)
                    || practice::split_bridge::effect_source(g,item.source).is_some()) =>
                    practice::split_bridge::stack_text(g,item.source,source,item.ctx.more.as_ref().and_then(|m|m.trigger_index)),
                "spell" if practice::targeted_spell_text(source).is_some() =>
                    practice::targeted_spell_text(source).unwrap(),
                "trigger" if fleeting_copy(g,item.source) && g.step==Step::End &&
                    item.ability.as_ref().is_some_and(|a|a.nodes.iter().any(|n|matches!(n.effect,mtg_engine::card::Effect::Sacrifice{..}))) => COPY_SACRIFICE,
                "trigger" if token_trigger.is_some() => token_trigger.unwrap(),
                "trigger" if token.is_some_and(|(_,t)|t.key=="r_2_2_soldier_firebending_1") =>
                    "振火1：加{R}。这份法术力能留至战斗结束。",
                "trigger" if token.is_some_and(|(_,t)|t.key=="b_2_2_zombie_decayed") =>
                    "败朽：在战斗结束时牺牲此生物。",
                "trigger" if token.is_some_and(|(_,t)|t.key=="r_3_1_elemental_spark_elemental") => "在结束步骤开始时，牺牲此衍生物。",
                "trigger" if token.is_some_and(|(_,t)|t.child.is_some()) => token.unwrap().1.keywords,
                "trigger" if source.name=="Oblivion Ring" => if item.targets.is_empty() {
                    "当此结界离开战场时，将所放逐的牌在其拥有者的操控下移回战场。"
                } else { "当此结界进场时，放逐另一个目标非地永久物。" },
                "trigger" if is_prowess(&item.ctx) => PROWESS_TRIGGER,
                "trigger" if is_extort(&item.ctx) => EXTORT_TRIGGER,
                "trigger" if source.chain.is_some_and(|c|c.target=="Modular") && !item.targets.is_empty()=>practice::MODULAR_MOVE,
                "trigger" if trigger_text(source,&item.ctx).is_some() => trigger_text(source,&item.ctx).unwrap(),
                "trigger" if source.pump.is_some_and(|p|p.attack)=>source.pump.unwrap().text,
                "spell" if source.pump.is_some_and(|p|!p.attack && p.cost.is_empty())=>source.pump.unwrap().text,
                "ability" if source.pump.is_some_and(|p|!p.cost.is_empty())=>source.pump.unwrap().text,
                "ability" if source.name=="Ring of Evos Isle" =>
                    if item.targets.is_empty() {"佩带此武具的生物获得辟邪直到回合结束。"} else {"佩带{1}"},
                "ability" if source.chain.is_some_and(|c|c.event=="scenarios171") || matches!(source.name,practice::MEMORY|practice::SERVANT|practice::GARRUK|practice::COURT) =>
                    practice::ability_line(source.name,item.ctx.more.as_ref().and_then(|m|m.ability_index).unwrap_or_default()),
                "ability" if source.chain.is_some_and(|c| c.event=="pairs168" && c.target=="Ninjutsu") =>
                    source.chain.unwrap().trigger_texts.iter().find(|(id,_)| *id=="NINJUTSU").map_or("忍术",|v|v.1),
                "ability" if crewing && source.chain.is_some_and(|c|c.event=="play_entry") => {
                    detail=format!("搭载{}：此载具成为神器生物直到回合结束。",g.crew_need(item.source).unwrap());
                    &detail
                }
                "ability" if source.name=="Aethersphere Harvester" => {
                    source.copy_rules.lines().find(|line|line.contains("{E}") && line.contains('：')).unwrap_or(source.self_trigger)
                }
                "ability" if crewing && source.chain.is_some_and(|c|matches!(c.event,"pairs167"|"pairs168")) => {
                    source.chain.unwrap().trigger_texts.iter().find(|(id,_)| *id=="CREW").map_or("搭载",|v|v.1)
                }
                "ability" if source.chain.is_some_and(|c|c.event=="pairs168" || c.event=="pairs167" && c.target=="activate")
                    && g.obj(item.source).zone == mtg_engine::Zone::Battlefield => source.self_trigger,
                "ability" if source.chain.is_some_and(|c| c.event=="single166") => source.self_trigger,
                "ability" if source.chain.is_some_and(|c| c.event=="review165") => {
                    let index=item.ctx.more.as_ref().and_then(|m|m.ability_index).unwrap_or_default();
                    source.self_trigger.lines().filter(|line|line.contains('：')).nth(index as usize).unwrap_or(source.self_trigger)
                },
                "ability" if source.chain.is_some_and(|c| c.event=="token_event") => source.self_trigger,
                "ability" | "trigger" if source.chain.is_some_and(|c| c.event=="search_wave") => source.self_trigger,
                "ability" if source.name=="Proclamation of Rebirth" => practice::FORECAST,
                "ability" if source.name=="Creative Outburst" => "派出一个珍宝衍生物。",
                "ability" if source.name=="Team Avatar" => practice::TEAM_AVATAR_DAMAGE,
                "ability" if practice::wave_target_text(source.name).is_some() => practice::wave_target_text(source.name).unwrap(),
                "ability" if practice::aligned_actions(source.name) => practice::ability_line(
                    source.name, item.ctx.more.as_ref().and_then(|m|m.ability_index).unwrap_or_default()),
                "ability" if source.name=="Foundry Champion" => practice::ability_line(source.name,item.ctx.more.as_ref().and_then(|m|m.ability_index).unwrap_or_default() as usize),
                "ability" if matches!(source.name,"Golden Egg"|"Omni-Cheese Pizza") => "你获得3点生命。",
                "ability" if matches!(source.name,"Dream Trawler"|"Prognostic Sphinx") =>
                    "弃一张牌：此生物获得辟邪异能直到回合结束。将它横置。",
                "ability" if source.name=="Afterthought Sentry" => "{2}：此生物获得飞行异能直到回合结束。",
                "ability" if source.name=="Mardu Ascendancy" => "牺牲此结界：由你操控的生物得+0/+3直到回合结束。",
                "ability" if source.activation.is_some() => source.activation.unwrap().text,
                "ability" if practice::entry_activation_text(source).is_some() =>
                    practice::entry_activation_text(source).unwrap(),
                "spell"|"ability" if source.chain.is_some_and(|c| c.event=="branches103" && (kind=="ability" || matches!(c.target,"Ritual"|"Restricted"))) => source.self_trigger,
                "ability" if source.chain.is_some_and(|c| matches!(c.event,"target_activate"|"channel"|"bloodrush"|"repeat_token"|"limited_window")) => source.self_trigger,
                "spell" if source.modal.is_some() && source.chain.is_some_and(|c| c.event=="target_spell") => source.self_trigger,
                "ability" if source.chain.is_some_and(|c|c.target=="Outlast") => source.self_trigger,
                "ability" if source.name==practice::VICONIA && !item.targets.is_empty()=>practice::VICONIA_EXILE,
                "trigger" if source.name==practice::VICONIA && mtgb_sa::specialized(&g.obj(item.source).card.name).is_some()=>
                    mtgb_sa::specialized(&g.obj(item.source).card.name).unwrap().rules.split("\\n").next().unwrap(),
                "ability" if source.chain.is_some_and(|c|c.target=="Specialize") => {
                    if let Some(face)=mtgb_sa::specialized(&g.obj(item.source).card.name){face_ability(face.name)}else{source.self_trigger}
                }
                "trigger" if source.name=="Jaheira, Harper Emissary" && g.obj(item.source).zone==mtg_engine::Zone::Gone
                    && g.obj(item.source).moved_from.is_none() => "该生物咒语永久得+1/+0并获得敏捷。",
                "trigger" if mtgb_sa::specialized(&g.obj(item.source).card.name).is_some() => {
                    if item.ability.as_ref().is_some_and(|a|matches!(a.nodes.first().map(|n|&n.effect),Some(mtg_engine::card::Effect::Move{to:mtg_engine::Zone::Battlefield,..}))){
                        RETURN_KARLACH
                    }else{face_ability(&g.obj(item.source).card.name)}
                },
                "ability" if grave_copy => source.self_trigger,
                "ability" if source.script.contains("K:Cycling:") && source.script.contains("K:Unearth:") && g.obj(item.source).zone!=mtg_engine::Zone::Graveyard => "抓一张牌。",
                "ability" if source.chain.is_some_and(|c|c.target=="Reinforce") && item.ctx.more.as_ref().and_then(|m|m.ability_index)==Some(1) => practice::SCAVENGE_AFTER_REINFORCE,
                "ability" if crewing || source.script.contains("K:Scavenge:") || source.script.contains("K:Unearth:") => source.self_trigger,
                "trigger" if source.chain.is_some_and(|c|c.target=="Vanishing") && !g.obj(item.source).counters.contains_key(&mtg_engine::card::CounterKind::Named("TIME".into())) => "消逝：牺牲此生物。",
                "trigger" if source.script.contains("K:Unearth:") => "破坟：放逐此生物。",
                // These cards may also trigger on arrival. Only the exiled
                // source is counting down or offering a cast from exile.
                "trigger" if g.obj(item.source).zone==mtg_engine::Zone::Exile
                    && source.chain.is_some_and(|c|matches!(c.target,"trigger190"|"static190"|"cast190"|"tap190"|"arrival191"|"static191"|"trigger191"|"cast191"|"tap191"|"arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198"|"static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202"|"trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202"|"spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"|"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))
                    && source.script.contains("K:Suspend:") => {
                    if g.obj(item.source).counters.contains_key(&mtg_engine::card::CounterKind::Named("TIME".into())) {
                        "延缓：从此牌上移去一个计时指示物。"
                    } else {
                        "延缓：你可以施放此牌且不支付其法术力费用。"
                    }
                }
                "trigger" if g.obj(item.source).zone==mtg_engine::Zone::Exile
                    && source.chain.is_some_and(|c|matches!(c.target,"trigger190"|"static190"|"cast190"|"tap190"|"arrival191"|"static191"|"trigger191"|"cast191"|"tap191"|"arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198"|"static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202"|"trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202"|"spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"|"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))
                    && source.script.contains("K:Madness:") => "疯魔：你可以支付疯魔费用施放此牌，否则将它置入你的坟墓场。",
                "trigger" if source.chain.is_some_and(|c|c.target=="Suspend") &&
                    !g.obj(item.source).counters.contains_key(&mtg_engine::card::CounterKind::Named("TIME".into())) =>
                    "延缓：你可以施放此牌且不支付其法术力费用。",
                "ability" if crate::cycling::available(source.script) => {
                    let index = item.ctx.more.as_ref().and_then(|m|m.ability_index).unwrap_or(0);
                    detail = crate::cycling::description(crate::cycling::option(source.script, index as usize));
                    &detail[..]
                }
                "ability" if practice::search_filter(source.script).is_some() => {
                    detail = practice::search_text(source.script);
                    &detail[..]
                }
                "trigger" if s.source.name==practice::OKO_EMBLEM=>practice::OKO_UPKEEP,
                "trigger" if s.source.name==practice::BEAST_EMBLEM=>practice::BEAST_TRIGGER,
                "trigger" if s.source.name==practice::HERO_EMBLEM=>practice::EXILE,
                "trigger" if source.name==practice::HERO=>practice::UNTAP,
                "trigger" if delayed_peek_draw(source) => "抓一张牌。",
                "trigger" if source.chain.is_some_and(|c|c.target=="phase_thopter") && (token.is_some() || g.effect_host(item.source)!=item.source) => "在你的下一个结束步骤开始时牺牲此衍生物。",
                "trigger" if source.chain.is_some_and(|c|matches!(c.target,"zone_stone"|"phase_pirate")) && (token.is_some() || g.effect_host(item.source)!=item.source) => "在下一个结束步骤开始时放逐该衍生物。",
                "trigger" if source.chain.is_some_and(|c|matches!(c.target,"zone_decayed"|"phase_jadar")) && token.is_some() => "败朽：在战斗结束时牺牲此生物。",
                "trigger" if source.chain.is_some_and(|c|matches!(c.target,"combat_harrier"|"combat_twin")) && (token.is_some() || g.effect_host(item.source)!=item.source) => "在战斗结束时牺牲该衍生物。",
                "trigger" if source.chain.is_some_and(|c|c.target=="Mobilize") && (token.is_some() || g.effect_host(item.source)!=item.source) => "牺牲由动员派出的战士衍生生物。",
                "trigger" if source.chain.is_some_and(|c|matches!(c.target,"Squad"|"GraveSquad"|"MiracleSquad"))
                    || practice::expedition::squad(g,item.source) && item.ability.as_ref().is_some_and(|a|a.nodes.iter().any(|n|
                        matches!(n.effect,mtg_engine::card::Effect::Keyword(mtg_engine::card::keyword::additions::KwEffect::TokenCopies{one_one:false,..})))) => {
                    if let Some(times)=item.ability.as_ref().and_then(|ab|ab.nodes.iter().find_map(|n|match n.effect{
                        mtg_engine::card::Effect::Keyword(mtg_engine::card::keyword::additions::KwEffect::TokenCopies{times,..})=>Some(times),
                        _=>None,
                    })){
                        detail=format!("小队：派出{times}个衍生物，均为此生物的复制品。");
                        &detail[..]
                    } else if source.chain.is_some_and(|c|c.event=="play_entry") {
                        source.self_trigger.lines().last().unwrap_or(source.self_trigger)
                    } else {practice::BATTLE_CRY}
                }
                "trigger" if token.is_none() && practice::replicate(g,item.source) => {
                    detail=format!("复制此咒语{}次。你可以为复制品选择新的目标。",g.obj(item.source).ext.times);
                    &detail[..]
                }
                "trigger" if token_expiry(source).is_some() => token_expiry(source).unwrap(),
                "trigger" if source.chain.is_some_and(|c|c.target.starts_with("offspring_")) && token.is_some() => token.unwrap().1.keywords,
                "trigger" if source.token.is_some()=>source.token.unwrap().rule,
                "trigger" if source.name=="Murktide Regent" => REGENT_TRIGGER,
                "trigger" if source.chain.is_some_and(|c|c.target=="Morph" && c.ops[0].0=="Disguise") => "守护 {2}",
                "trigger" if source.chain.is_some_and(|c| c.target == "battle_temporal") =>
                    "将以此法放逐的牌在其拥有者的操控下移回战场。",
                "trigger" if !source.self_trigger.is_empty() => source.self_trigger,
                "spell" if source.chain.is_some_and(|c| matches!(c.event,"spell"|"range_spell") || (c.event=="combat_window" && c.target!="fragile")) => source.self_trigger,
                "trigger" if !source.target_text.is_empty() => source.target_text,
                "trigger" => {
                    detail = match practice::entry_effect(source.script) {
                        Some(("Draw", 1)) => "抓一张牌。".to_owned(),
                        Some(("Draw", n)) => format!("抓{n}张牌。"),
                        Some(("GainLife", n)) => format!("你获得{n}点生命。"),
                        Some(("Mill", n)) => format!("磨{n}张牌。"),
                        Some(("Scry", n)) => format!("占卜{n}。"),
                        Some(("Surveil", n)) => format!("刺探{n}。"),
                        Some(("ReturnLand", 1)) => practice::RETURN_LAND.to_owned(),
                        _ => source.zh.to_owned(),
                    };
                    &detail[..]
                }
                "ability" if source.draw_activation.is_some() => {
                    practice::draw_text(source.draw_activation.unwrap().1)
                }
                "ability" if source.name == "Merfolk Looter" => "抓一张牌，然后弃一张牌。",
                "ability" if source.name==practice::HERO=>match item.ctx.more.as_ref().and_then(|m|m.ability_index){
                    Some(0)=>practice::DRAW_UNTAP,
                    Some(1)=>practice::TUCK,
                    Some(2)=>practice::ULTIMATE,
                    _=>source.zh,
                },
                "ability" if source.name==practice::RAVELER=>match item.ctx.more.as_ref().and_then(|m|m.ability_index){
                    Some(0)=>practice::FLASH,
                    Some(1)=>practice::BOUNCE,
                    _=>source.zh,
                },
                "ability" if source.name==practice::VACUUM => if item.targets.iter().flatten().next().is_some(){practice::VACUUM_EXILE}else{practice::VACUUM_RELEASE},
                "ability" if source.name == "High Noon" => "对任意一个目标造成5点伤害。",
                "spell" if source.script.contains("A:SP$ Token ")=>
                    source.token.map_or(source.self_trigger, |spec| spec.rule),
                _ => source.zh,
            };
            let zone = match g.obj(item.source).zone {
                _ if practice::modes_live::source(g,item.source) => "Command",
                _ if s.is_spell => "Stack",
                mtg_engine::Zone::Exile => "Exile",
                mtg_engine::Zone::Graveyard if kind == "trigger" => "Graveyard",
                mtg_engine::Zone::Stack => "Stack",
                mtg_engine::Zone::Library if source.name=="1996 World Champion" => "Library",
                _ if grave_copy => "Graveyard",
                _ if kind=="ability" && matches!(source.name,"Team Avatar"|"Creative Outburst"|"Proclamation of Rebirth") => "Hand",
                _ if kind=="ability" && (source.script.contains("K:Scavenge:") && (!source.script.contains("K:Reinforce:") || item.ctx.more.as_ref().and_then(|m|m.ability_index)==Some(1)) || source.script.contains("K:Unearth:") && g.obj(item.source).zone==mtg_engine::Zone::Graveyard) => "Graveyard",
                _ if kind=="ability" && source.chain.is_some_and(|c|matches!(c.target,"Reinforce"|"Ninjutsu"|"Transmute"))=>"Hand",
                _ if source.chain.is_some_and(|c|c.target=="Specialize") && g.obj(item.source).zone==mtg_engine::Zone::Graveyard=>"Graveyard",
                _ if kind=="ability" && !crewing && token.is_none() && crate::cycling::available(source.script) && g.obj(item.source).zone!=mtg_engine::Zone::Battlefield => "Hand",
                _ => "Battlefield",
            };
            let projected = if let Some(host) = practice::split_bridge::effect_source(g,item.source) {
                let mut face = card(g,ids,&g.card_view(host),"Command");
                practice::split_bridge::preview(g,host,practice::split_bridge::choice_face(g,item.source),&mut face);
                face["id"] = (item.source.0+1).into();
                Some(face)
            } else if kind == "trigger" && g.effect_host(item.source) != item.source {
                // The command object is not the printed card. Keep the actual
                // stack entry and controller, but show the public host face.
                let host = g.effect_host(item.source);
                v.battlefield.iter().find(|c| c.id == host && c.name == s.source.name)
                    .map(|c| card(g, ids, c, "Battlefield"))
            } else if kind=="trigger" && source.chain.is_some_and(|c| matches!(c.event,"target_death"|"zone_batch") || matches!(c.target,"Soulshift"|"Afterlife"|"Transfer"|"Modular")) {
                death_source(g,item.source).map(|id|card(g,ids,&g.card_view(id),"Graveyard"))
            } else { None };
            json!({"id":entry.0+1,"kind":kind,"source":projected.unwrap_or_else(||card(g,ids,&s.source,zone)),
                "description":description,"controllerSeat":s.controller.0+1,
                "copied":s.is_spell && g.obj(item.source).token,"hasXValue":s.is_spell && practice::variable_cost(g,s.source.id),"xValue":item.x,"castFrom":if s.is_spell && g.prepared_cast_source(item.source).is_some(){
                    "Exile"
                }else if s.is_spell && !g.obj(item.source).token {
                    match g.obj(item.source).ext.cast_from {
                        Some(mtg_engine::Zone::Exile) => "Exile",
                        Some(mtg_engine::Zone::Graveyard) => "Graveyard",
                        _ => "Hand",
                    }
                } else {""},
                "targets":s.targets.iter().flatten().map(|t|stack_target(g,ids,&v,t)).collect::<Vec<_>>()})
        }).collect();
        let mut frame=json!({"seat":i+1,"formatId":format,"anteEnabled":ids.room_ante,
            "commanderEvent":if g.loki().is_some(){"god-of-mischief"}else if g.ixalan_enabled(){"ixalan-inner-sun"}else if g.pizza_enabled(){"mystery-pizza"}else if g.clans_enabled(){"tarkir-dragonstorm"}else if g.frontier_enabled(){"thunder-junction-bounties"}else if g.rings_enabled(){"rings-of-power"}else if g.nauctis_enabled(){"nauctis-grand-marine-preview"}else if g.quests_enabled(){"final-fantasy-quests"}else if g.arkenstone_enabled(){"heart-of-the-mountain"}else{""},"turn":v.turn,"turnSeat":v.active.0+1,"firstPlayerSeat":g.first_player.0+1,
            "phase":phase(v.step),"prioritySeat":actor,"canRespond":i+1==actor && can_respond,"players":players,
            "stackCount":stack.len(),"stack":stack.iter().map(|s|&s["description"]).collect::<Vec<_>>(),"stackItems":stack});
        if let Some(leader)=g.loki(){
            frame["lokiSeat"]=(leader.0+1).into();
            frame["heroAfterStackSeat"]=g.hero_resume().map_or(0,|q|q.0+1).into();
            if matches!(g.pending(),Decision::DeclareAttackers{..}|Decision::DeclareBlockers{..}) && actor!=leader.0+1 {
                frame["heroCombatSeat"]=actor.into();
            }
        }
        if let Some(day) = g.day_night.day {
            frame["dayTime"] = (if day { "day" } else { "night" }).into();
        }
        if !memory.opening.is_empty() {
            let opening = &memory.opening;
            frame["mulliganCounts"] = json!(opening.iter().map(|p| p.taken).collect::<Vec<_>>());
            frame["mulliganKept"] = json!(opening.iter().map(|p| p.kept.is_some()).collect::<Vec<_>>());
            frame["mulliganHandSizes"] = json!(opening.iter().map(|p| p.kept.unwrap_or(0)).collect::<Vec<_>>());
        }
        if g.seat.shared_life { frame["twoHeadedGiant"] = true.into(); }
        if let Some(board)=&planar {
            frame["planechase"]=true.into();
            frame["planarShared"]=board.shared.into();
            frame["planarDieId"]=practice::modes_live::DIE_ID.into();
            frame["planarDieCost"]=board.rolls_this_turn.into();
            frame["planarDeckCounts"]=json!(board.deck_counts);
            frame["planarCards"]=Value::Array(board.face_up.iter().map(|&id|mode_card(g,ids,id,v.viewer)).collect());
            frame["planarLastRoll"]=json!(board.last_roll);
            frame["planarChaosCount"]=board.chaos_count.into();
        }
        if let Some(boss)=g.archenemy(){frame["archenemySeat"]=(boss.0+1).into();}
        frame
    }).collect()
}
// Copper-Leaf Angel chooses a cost, not one spell target. Each land
// disappears from the list as it is selected. Use the same bounds for QA.
fn sacrifice_land_bounds(req:&mut Value, menu:&practice::Menu, sel:&Selection) {
    let selected=sel.new_targets.len();
    let more=menu.choices.iter().filter(|c|matches!(c.answer,Answer::PickNewTarget(_))).count();
    req["selectedCount"]=selected.into();
    req["maxCount"]=(selected+more).into();
    req["minCount"]=0.into();
    req["remainingCount"]=0.into();
}

fn emit(v: Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &v)?;
    out.write_all(b"\n")?;
    out.flush()
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReplayBranch {
    seat: u8,
    request_id: u64,
    inputs: Vec<Input>,
    solo: bool,
}

#[derive(Clone)]
struct BranchPoint {
    game: Game,
    ids: practice::Printings,
    selection: Selection,
    memory: LibraryMemory,
    mana: Option<(Game, Vec<Vec<Action>>)>,
    split: Option<Vec<i32>>,
    context: u64,
    companions: bool,
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = fs::read_to_string(std::env::args_os().nth(1).ok_or("缺少开局配置")?)?;
    run_config(&config)
}

pub(super) fn run_config(config: &str) -> Result<(), Box<dyn std::error::Error>> {
    let start: Start = serde_json::from_str(config.trim_start_matches('\u{feff}'))?;
    let format = start.format_id.as_deref().unwrap_or("none");
    // Auxiliary decks can also be registered after Limited deck construction.
    let limited = matches!(
        format,
        "sealed"
            | "sealed-m12"
            | "sealed-m13"
            | "sealed-m14"
            | "draft"
            | "cube"
            | "rochester"
            | "rochester-cube"
            | "omniscience-draft"
    );
    let seats = if start.two_headed_giant { 4 } else { practice::modes_live::seats(format,&start.decks) as u8 };
    if !(1..=200).contains(&start.starting_life)
        || !(1..=seats).contains(&start.first_player_seat)
        || (!limited
            && !matches!(
                format,
                "none"
                    | "standard"
                    | "pioneer"
                    | "modern"
                    | "premodern"
                    | "legacy"
                    | "vintage"
                    | "pauper"
                    | "historic"
                    | "timeless" | "commander" | "duelcommander" | "brawl" | "expedition"
            ))
    {
        return Err("无效的 SA 对局设置".into());
    }
    let ai = start.ai_seats.unwrap_or_else(|| match start.ai_seat.unwrap_or(2) {
        0 => vec![],
        seat => vec![seat],
    });
    if ai.len() >= seats as usize ||
        ai.iter().enumerate().any(|(i, seat)| !(1..=seats).contains(seat) || ai[..i].contains(seat)) ||
        start.ai_seat.is_some_and(|seat| seat != 0 && !ai.contains(&seat)) {
        return Err("不一致的 AI 席位".into());
    }
    let (mut g, mut ids) = if let Some(puzzle)=start.puzzle.as_ref() {
        if seats!=2 || start.decks.len()!=2 || start.expedition.is_some() || format!="none"
            || start.two_headed_giant || start.use_ante || start.commander_event.as_deref().is_some_and(|s|!s.is_empty())
            || ai.contains(&1) {
            return Err("残局仅支持本地双人对局".into());
        }
        match puzzle.open(start.seed as u64,start.first_player_seat) {
            Err(e) if e.starts_with("attachment:") => {
                emit(json!({"type":"invalidPuzzleAttachment","session":start.session,"error":&e["attachment:".len()..]}))?;
                return Ok(());
            }
            other=>other?,
        }
    } else {
        practice::start_session(
            &start.decks,
            start.seed as u64,
            PlayerId(start.first_player_seat - 1),
            start.starting_life,
            limited,
            format,
            start.two_headed_giant,
            start.no_shuffle,
            start.use_ante,
            start.commander_event.as_deref().unwrap_or(""),
            start.expedition.as_ref(),
            start.session_options,
        )?
    };
    if start.puzzle.is_some() {
        g.configure_library(start.session_options.physical_shuffle, start.session_options.audit_library);
    }
    let mut audit = audit::Audit::begin(start.session_options.audit_library)?;
    let mut seq = 0u64;
    let mut context = 1u64;
    let mut selection = Selection::default();
    let mut memory = LibraryMemory::default();
    let mut conceded_to = None;
    let mut draft_concessions = vec![false; seats as usize];
    let mut delayed_companions=practice::modes_live::before_companions(&g);
    // Keep one checkpoint per uninterrupted sequence of reversible taps.
    // Replaying its prefix avoids a full copy of the duel for every land.
    let mut pending_split=None;
    let mut mana_history: Option<(Game, Vec<Vec<Action>>)> = None;
    let input = io::stdin();
    let mut lines = input.lock().lines();
    let mut branch = start.replay_branch;
    let mut prefix = branch.as_mut().map(|b| std::mem::take(&mut b.inputs)).unwrap_or_default().into_iter();
    let mut initial: Option<Box<BranchPoint>> = None;
    let mut history = std::collections::VecDeque::<Box<BranchPoint>>::new();
    if let Some(b) = &branch {
        if b.request_id == 0 || !(1..=seats).contains(&b.seat) || ai.contains(&b.seat)
            || (b.solo && ai.len()+1 != seats as usize) || start.session_options.audit_library {
            return Err("无效的录像接管席位".into());
        }
    }
    // Restoring a local decision also restores the selection builders, mana
    // undo history, visibility and RNG. Keep request IDs increasing so stale
    // UI clicks from before a rewind cannot submit to the restored menu.
    macro_rules! rewind {
        ($kind:expr) => {{
            let point = if $kind == "reset" {
                history.clear();
                initial.clone()
            } else { history.pop_back() };
            let Some(point) = point else { return Err("没有可撤销的操作".into()) };
            g = point.game;
            ids = point.ids;
            selection = point.selection;
            memory = point.memory;
            mana_history = point.mana;
            pending_split = point.split;
            context = point.context;
            delayed_companions = point.companions;
            conceded_to = None;
        }}
    }
    'decisions: loop {
        if conceded_to.is_none() && delayed_companions && !practice::modes_live::before_companions(&g){
            practice::register_companions(&mut g,&ids,&start.decks)?;
            delayed_companions=false;
        }
        // In a duel a concession ends the game immediately, including while
        // the opponent has a suspended choice. Do not auto-answer that choice
        // or apply a replacement effect for losing the game.
        let pending = if let Some(winner) = conceded_to {
            Decision::GameOver { winners: vec![winner] }
        } else {
            let pending = g.pending();
            if let Some(winner) = start.puzzle.as_ref().and_then(|p| p.outcome(&g,&pending)) {
                g.game_over = Some(vec![winner]);
                Decision::GameOver { winners: vec![winner] }
            } else {
                pending
            }
        };
        audit.drain(&mut g, &ids, matches!(&pending, Decision::GameOver { .. }))?;
        if let (Some(b), Some(root)) = (&branch,&initial) {
            let finished = matches!(&pending, Decision::GameOver { .. });
            if finished || (!b.solo && (g.turn != root.game.turn || g.active != root.game.active)) {
                emit(json!({"type":"branchEnd","session":start.session,
                    "error":if finished { "game" } else { "turn" },"requestId":seq}))?;
                let Some(line)=lines.next() else { return Ok(()) };
                let cmd: Input=serde_json::from_str(&line?)?;
                if cmd.kind=="shutdown" { return Ok(()); }
                if cmd.session!=start.session || cmd.request_id!=seq || !matches!(cmd.kind.as_str(),"undo"|"reset"){
                    return Err("无效的试打指令".into());
                }
                rewind!(cmd.kind);
                continue;
            }
        }
        if let Decision::GameOver { winners } = pending {
            let winner_seats=winners.iter().map(|w|w.0+1).collect::<Vec<_>>();
            let mut final_views=views(&g,&ids,&memory,format,0,false,&Selection::default());
            // Only terminal per-player projections carry the unplayed cards,
            // in draw order. Never use this list for a teammate or observer.
            for (index, view) in final_views.iter_mut().enumerate() {
                let viewer = PlayerId(index as u8);
                view["winnerSeats"] = json!(winner_seats);
                for player in view["players"].as_array_mut().ok_or("缺少结算席位")? {
                    player["reviewLibrary"] = Value::Array(if player["seat"] == index + 1 {
                        g.player(viewer).library.iter().rev()
                            .map(|&id| card(&g, &ids, &g.card_view_for(id, viewer), "Library"))
                            .collect()
                    } else {
                        Vec::new()
                    });
                }
            }
            emit(
                json!({"type":"ended","session":start.session,"winnerSeat":winner_seats.first().copied().unwrap_or(0),"winnerSeats":winner_seats,"matchOwnership":match_ownership(&g,&ids,&winners),"views":final_views}),
            )?;
            // Keep stdout alive until the client has processed the final frame.
            for line in lines {
                if serde_json::from_str::<Input>(&line?)?.kind == "shutdown" {
                    break;
                }
            }
            return Ok(());
        }
        let who = if let Some(preview) = &memory.reveal {
            preview.viewer
        } else {
            pending.player().ok_or("缺少行动者")?
        };
        let actor = who.0 + 1;
        if memory.reveal.is_none() {
            if let Some(action) = automatic_choice(&g, &pending, who) {
                memory.submit(&mut g, &mut ids, who, action)?;
                continue;
            }
        }
        if ai.contains(&actor) || initial.is_some() && branch.as_ref().is_some_and(|b| b.seat != actor) {
            if memory.reveal.is_some() {
                memory.acknowledge();
                continue;
            }
            let action = practice::bot(&g, who);
            memory.submit(&mut g, &mut ids, who, action)?;
            continue;
        }
        if memory.reveal.is_none()
            && matches!(&pending,Decision::DeclareAttackers{candidates,..} if candidates.is_empty())
        {
            memory.submit(
                &mut g,
                &mut ids,
                who,
                mtg_engine::Action::DeclareAttackers { attackers: vec![] },
            )?;
            continue;
        }
        let menu = if let Some(preview) = &memory.reveal {
            practice::Menu {
                kind: "RevealCards",
                tap_limit: None,
                bottom: 0,
                message: preview.message.into(),
                choices: vec![practice::Choice {
                    key: "confirm-cards".into(),
                    label: "确认".into(),
                    answer: Answer::Acknowledge,
                }],
            }
        } else {
            practice::menu(&g, &selection, mana_history.is_some())?
        };
        seq += 1;
        let options: Vec<_> = menu
            .choices
            .iter()
            .map(|c| {
                let mut option = json!({"id":c.key,"label":c.label});
                match &c.answer {
                    Answer::HandMenu(Some(id)) if practice::table_live::library_action(&g,who,*id) => {
                        // This is private to the current actor. No library position is sent.
                        option["card"]=card(&g,&ids,&g.card_view(*id),"Library");
                    }
                    Answer::Submit(mtg_engine::Action::NameCard { name }) => {
                        option["cardName"] = name.as_str().into()
                    }
                    Answer::Toggle(id) => option["selected"] = selection.cards.contains(id).into(),
                    Answer::PickNewTarget(t) if matches!(&pending, Decision::PickTargets { purpose: Purpose::CastTargets | Purpose::TriggerTargets, .. })
                        || selection.aiming.is_some_and(|(id,_)|practice::activation_range(&g,id))
                        || selection.variable.as_ref().and_then(|a| practice::loyalty_damage_limit(&g, a)).is_some() => {
                        option["selected"]=selection.new_targets.contains(t).into();
                    }
                    Answer::Block(b, a) => {
                        option["defenderId"] = (b.0 + 1).into();
                        option["attackerId"] = (a.0 + 1).into();
                        option["selected"] = selection.blocks.contains(&(*b, *a)).into();
                    }
                    Answer::Attacker(id, target) => {
                        option["attackerId"] = (id.0 + 1).into();
                        if let Some(p) = target {
                            let (kind, id) = practice::defender_key(*p);
                            option["defenderKind"] = kind.into();
                            option["defenderId"] = id.into();
                        }
                    }
                    _ => {}
                }
                if menu.kind == "InputLondonMulligan" && c.key == "ok" {
                    option["disabled"] = (selection.cards.len() != menu.bottom).into();
                }
                option
            })
            .collect();
        let can_respond = menu.choices.iter().any(|c| {
            if let Answer::PermanentMenu(Some(id)) = c.answer {
                if g.pizza_card(id) || g.clan_board(id) || g.frontier_board(id) || practice::modes_live::active(&g,id) || practice::levels_bridge::permanent(&g,id) || mtgb_sa::is_table_card(&g.obj(id).card.name) {
                    return g.legal_actions_of_card(who,id).iter().any(|a|matches!(a, Action::Activate{..}));
                }
            }
            matches!(
                c.answer,
                Answer::HandMenu(Some(_))
                    | Answer::CastPath(_)
                    | Answer::ChooseAmount(_)
                    | Answer::AimAmount(_)
                    | Answer::Aim(..)
                    | Answer::Pay(_)
                    | Answer::UndoMana
                    | Answer::Submit(
                        mtg_engine::Action::Cast { .. }
                            | mtg_engine::Action::PlayLand { .. }
                            | mtg_engine::Action::Activate { .. }
                    )
            )
        });
        let mut frame = json!({"type":"request","session":start.session,"request":{"requestId":seq,"contextId":context,"remainingCount":menu.bottom.saturating_sub(selection.cards.len()),"selectedCount":selection.cards.len(),
            "seat":actor,"playerSeat":actor,"kind":menu.kind,"message":menu.message,"options":options},"views":views(&g,&ids,&memory,format,actor,can_respond,&selection)});
        if menu.kind=="ChooseOptions" && g.loki()==Some(who){
            let r=&mut frame["request"];
            r["modal"]=true.into();
            r["minCount"]=1.into();r["maxCount"]=1.into();
            r["selectedCount"]=usize::from(selection.loki_pick.is_some()).into();
            r["remainingCount"]=usize::from(selection.loki_pick.is_none()).into();
            if let Some(i)=selection.loki_pick{
                r["options"][i]["selected"]=true.into();
                r["options"][i]["order"]=1.into();
            }
        }
        if matches!(&pending,Decision::Priority{..}) && menu.kind=="InputPassPriority" {
            project_command_actions(&mut frame["views"][who.0 as usize],&menu);
        }
        // Keep request routing and the visibility boundary on the responder.
        let acting = g.acting_player(who);
        let own_view = &frame["views"][who.0 as usize];
        let hand = acting_hand(own_view, acting);
        // Wish may cast directly from the sideboard. Use only the responder's
        // own projection, never another seat's private cards or raw game data.
        let cast_source = |id: u32| {
            let reserve = &own_view["players"][who.0 as usize]["sideboardCards"];
            hand.as_array().into_iter().flatten()
            .chain(reserve.as_array().into_iter().flatten()).chain(
                own_view["players"].as_array().into_iter().flatten().flat_map(|p| {
                    ["commandCards", "commanders", "exileCards", "graveyardCards"]
                        .into_iter().flat_map(move |zone| p[zone].as_array().into_iter().flatten())
                })
            ).find(|c| c["id"] == id && c["faceDown"] != true)
        };
        let battlefield = own_view["players"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|p| p["battlefield"].as_array().into_iter().flatten());
        let sources = battlefield.clone().chain(
            own_view["players"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|p| p["emblems"].as_array().into_iter().flatten()
                    .chain(p["commandCards"].as_array().into_iter().flatten())),
        ).chain(own_view["planarCards"].as_array().into_iter().flatten());
        match &pending {
            _ if memory.reveal.is_some() => {
                let preview = memory.reveal.as_ref().unwrap();
                frame["request"]["previewCards"] = Value::Array(
                    preview
                        .cards
                        .iter()
                        .map(|&id| card(&g, &ids, &g.card_view_for(id, who), preview.zone))
                        .collect(),
                );
            }
            Decision::PickOptions { source: Some(id), purpose: Purpose::CommandZone, .. }
                if menu.kind == "InputConfirm" => {
                let source = card(&g, &ids, &g.card_view_for(*id, who), "Command");
                frame["request"]["sourceCardId"] = source["id"].clone();
                frame["request"]["sourceCard"] = source;
            }
            Decision::Priority { .. } if matches!(menu.kind, "InputConfirm" | "dialog")
                && practice::defeated_siege(&g).is_some() => {
                let id = practice::defeated_siege(&g).unwrap();
                frame["request"]["sourceCardId"] = (id.0 + 1).into();
                frame["request"]["sourceCard"] = siege_preview(&g, &ids, id, who);
            }
            Decision::Priority { .. } if selection.variable.is_some() && menu.kind == "dialog" => {
                let (id,source) = match &selection.variable {
                    Some(Action::Cast{card,choices}) if choices.flashback => (card.0+1,
                        own_view["players"][acting.0 as usize]["graveyardCards"].as_array().into_iter().flatten()
                            .find(|c| c["id"] == card.0+1).ok_or("返照来源不在坟墓场")?.clone()),
                    Some(Action::Cast{card:id,..}) if g.table_spell_offers(who).contains(id) =>
                        (id.0+1, card(&g,&ids,&g.card_view(*id),"Command")),
                    Some(Action::Cast{card,..}) => (card.0+1,
                        cast_source(card.0+1).ok_or("X 费用来源不可见")?.clone()),
                    Some(Action::Activate{source,..}) => (source.0+1, sources.clone()
                        .find(|c| c["id"] == source.0+1).ok_or("X 费用来源不在战场上")?.clone()),
                    _ => return Err("缺少 X 费用来源".into()),
                };
                let req = &mut frame["request"];
                req["sourceCardId"] = id.into();
                req["sourceCard"] = source;
            }
            Decision::Priority { .. } if menu.kind == "dialog" &&
                selection.cast_path.as_ref().is_some_and(|p|practice::split_bridge::split(&g,p.card)) => {
                let path = selection.cast_path.as_ref().unwrap();
                let source = card(&g,&ids,&g.card_view_for(path.card,who),&format!("{:?}",g.obj(path.card).zone));
                practice::split_bridge::spell_menu(&g,path,&menu,source,&mut frame["request"])?;
            }
            Decision::Priority { .. } if selection.cast_path.is_some() && menu.kind == "dialog" => {
                let id = selection.cast_path.as_ref().unwrap().card.0 + 1;
                let selected = selection.cast_path.as_ref().unwrap().card;
                let source=if practice::cast_path::vengeance(&g,selected) {
                    let mut face = card(&g, &ids, &g.card_view_for(selected, who), "Graveyard");
                    aligned_spell_face(&mut face, practice::printing(&g.obj(selected).card.name));
                    face
                } else if let Some(face)=practice::prepare_bridge::display(&g,&ids,selected,"Exile"){
                    face
                }else{cast_source(id).ok_or("施放来源不可见")?.clone()};
                let path = selection.cast_path.as_ref().unwrap();
                let p = practice::printing(&g.obj(path.card).card.name);
                let mut source = source;
                if practice::mutate_bridge::price(p).is_some() || practice::expedition::mutagen(&g,path.card) {
                    for opt in frame["request"]["options"].as_array_mut().ok_or("缺少合变施放选项")? {
                        match opt["id"].as_str(){
                            Some("choice:0") => opt["faceKind"]="normal".into(),
                            Some("choice:1") => opt["faceKind"]="alternative".into(),
                            _=>continue,
                        }
                    }
                }
                if practice::reverse(p,"ReverseName").is_some() {
                    if path.side_spell == Some(true) {
                        reverse_preview(&mut source, p);
                    } else if path.side_spell.is_none() && practice::reverse(p,"SideSpell").is_some() {
                        for opt in frame["request"]["options"].as_array_mut().ok_or("缺少牌面选项")? {
                            let back = match opt["id"].as_str() {
                                Some("choice:0") => false,
                                Some("choice:1") => true,
                                _ => continue,
                            };
                            let mut face = source.clone();
                            if back { reverse_preview(&mut face, p); }
                            opt["faceKind"] = if back { "mdfc-back" } else { "mdfc-front" }.into();
                            opt["castingFace"] = face;
                        }
                    }
                }
                frame["request"]["sourceCardId"] = id.into();
                frame["request"]["sourceCard"] = source;
            }
            Decision::Priority { .. } if selection.hand_menu.is_some() => {
                let card_id = selection.hand_menu.unwrap();
                let id = card_id.0 + 1;
                let printing = practice::printing(&g.obj(card_id).card.name);
                let source = if practice::table_live::library_action(&g,who,card_id) {
                    card(&g,&ids,&g.card_view(card_id),"Library")
                } else if g.table_spell_offers(who).contains(&card_id) {
                    card(&g,&ids,&g.card_view(card_id),"Command")
                } else { cast_source(id).ok_or("施放来源不可见")?.clone() };
                let req = &mut frame["request"];
                req["sourceCardId"] = id.into();
                req["sourceCard"] = source.clone();
                for (opt, choice) in req["options"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(&menu.choices)
                {
                    if choice.label.starts_with("全知全能徽记 · ")
                        || matches!(&choice.answer, Answer::CastPath(path)
                            if path.payment_mode.as_ref().is_some_and(|mode| mode.2.is_some()))
                    {
                        opt["faceKind"] = "alternative".into();
                        continue;
                    }
                    if let Some(modal) = printing.modal {
                        match &choice.answer {
                            Answer::Submit(a) => {
                                modal_choice(opt, &source, printing, modal.back_for(a))
                            }
                            Answer::Aim(..) | Answer::ChooseAmount(_) => modal_choice(opt, &source, printing, false),
                            _ => {}
                        }
                        continue;
                    }
                    match choice.answer {
                        Answer::Submit(Action::Cast { .. }) if menu.message == "选择非瑞克西亚法术力的支付方式" ||
                            printing.chain.is_some_and(|c|c.event=="extra_payment" || matches!(c.target,"EitherWard"|"Behold")) => {
                            opt["faceKind"] = "alternative".into()
                        }
                        Answer::AimLoyalty(_,_) if printing.chain.is_some_and(|c|matches!(c.target,"tap190"|"tap191"|"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202")) => {
                            opt["faceKind"]="activation".into()
                        }
                        Answer::Submit(Action::Activate { .. } | Action::ActivateMana { .. }) => {
                            opt["faceKind"] = "activation".into()
                        }
                        Answer::Pay(Action::Activate{ source,index,.. }) if practice::expedition::ninjutsu(&g,source,index) =>
                            opt["faceKind"]="activation".into(),
                        Answer::Pay(Action::Activate{ .. }) | Answer::Aim(_,false) if printing.chain.is_some_and(|c|matches!(c.target,"Ninjutsu"|"Reinforce")) => {
                            opt["faceKind"]="activation".into()
                        }
                        Answer::Pay(_) | Answer::Aim(_, true) => {
                            opt["faceKind"] = "alternative".into()
                        }
                        Answer::Submit(Action::Cast { ref choices, .. })
                            if printing.chain.is_some_and(|c|matches!(c.target,"trigger190"|"static190"|"cast190"|"tap190"|"arrival191"|"static191"|"trigger191"|"cast191"|"tap191"|"arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198"|"static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202"|"trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202"|"spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"|"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))
                            && (choices.alt.is_some() || choices.bestow || !choices.optional_costs.is_empty()) => {
                            opt["faceKind"] = "alternative".into()
                        }
                        Answer::Submit(Action::Cast { ref choices, .. }) if choices.kicked || choices.assist.is_some() || choices.face_down || choices.alt.is_some() && printing.chain.is_some_and(|c|matches!(c.target,"Prototype"|"Dash"|"Warp"|"Surge"|"Spectacle"|"WebSlinging"|"Freerunning")) => {
                            opt["faceKind"] = "alternative".into()
                        }
                        Answer::Submit(_) | Answer::Aim(_, false) => {
                            opt["castingFace"] = source.clone()
                        }
                        _ => {}
                    }
                }
            }
            Decision::Priority { .. } if selection.permanent.is_some() => {
                let id = selection.permanent.unwrap().0 + 1;
                let card = if g.clan_board(selection.permanent.unwrap()) || g.frontier_board(selection.permanent.unwrap()) {
                    party_face(&g,selection.permanent.unwrap())
                } else { sources
                    .clone()
                    .find(|c| c["id"] == id)
                    .ok_or("异能来源不在战场")?
                    .clone() };
                frame["request"]["sourceCardId"] = id.into();
                frame["request"]["sourceCard"] = card;
                let source = selection.permanent.unwrap();
                if practice::split_bridge::room(&g,source) {
                    practice::split_bridge::doors(&g,source,&menu,&mut frame["request"])?;
                }
            }
            Decision::PickOptions {purpose:Purpose::MutateOver, source:Some(id),..} => {
                let face=card(&g,&ids,&g.card_view(*id),"Stack");
                frame["request"]["sourceCardId"]=face["id"].clone();
                frame["request"]["sourceCard"]=face;
            }
            // Dungeon picks carry the full faces and map required by MTGB.
            // Let the follow-up path below project them instead of a bare dialog.
            Decision::PickOptions { source: Some(id), purpose, .. }
                if !matches!(purpose, Purpose::ChooseDungeon | Purpose::DungeonRoom)
                    && practice::dungeon::identify(&g, *id).is_none() => {
                frame["request"]["sourceCardId"] = (id.0 + 1).into();
                if g.party_name(*id).is_some() {
                    frame["request"]["sourceCard"]=party_face(&g,*id);
                } else if g.pizza_card(*id) {
                    frame["request"]["sourceCard"]=card(&g,&ids,&g.card_view_for(*id,who),"Battlefield");
                } else if practice::modes_live::source(&g,*id) {
                    frame["request"]["sourceCard"]=mode_card(&g,&ids,*id,who);
                    if let Some(hands)=g.backup_plan_hands(who) {
                        for (i,group) in hands.iter().enumerate(){
                            frame["request"]["options"][i]["cards"]=Value::Array(group.iter()
                                .map(|&id|card(&g,&ids,&g.card_view_for(id,who),"Hand")).collect());
                        }
                    }
                }
            }
            _ if practice::entry_followup::source(&g).is_some() => {
                let id=practice::entry_followup::source(&g).unwrap();
                let mut req=followup_request(&g,id,&ids,&selection,&menu,who)?;
                req["requestId"]=seq.into();
                req["contextId"]=context.into();
                frame["request"]=req;
            }
            _ if practice::entry_choice::source(&g).is_some() => {
                let id=practice::entry_choice::source(&g).unwrap();
                let mut req=entry_request_with_printings(&g,id,&selection,&menu,own_view,actor as usize,&ids)?;
                req["requestId"]=seq.into();
                req["contextId"]=context.into();
                frame["request"]=req;
            }
            _ if menu.kind == "InputSelectTargets" => {
                let retarget = matches!(
                    &pending,
                    Decision::PickTargets {
                        purpose: Purpose::NewTargets | Purpose::Proliferate | Purpose::CastTargets,
                        ..
                    }
                );
                let (source, kind) = match &pending {
                    Decision::PickTargets {
                        purpose: Purpose::NewTargets | Purpose::Proliferate | Purpose::CastTargets,
                        source: Some(src),
                        ..
                    } => (*src, "spell"),
                    // A delayed attack effect can point to a command object.
                    // Use its public host, or the entering attacker itself.
                    Decision::PickTargets {
                        purpose: Purpose::AttackDefender,
                        source: Some(src),
                        ..
                    } => (g.effect_host(*src), "trigger"),
                    Decision::PickTargets {
                        source: Some(src), ..
                    } => (*src, "trigger"),
                    _ => {
                        let id = selection
                            .aiming
                            .map(|a| a.0)
                            .or_else(|| match &selection.variable {
                                Some(Action::Cast { card, .. }) => Some(*card),
                                Some(Action::Activate { source, .. }) => Some(*source),
                                _ => None,
                            })
                            .or_else(||selection.cast_path.as_ref().map(|p| p.card))
                            .or_else(||match &selection.splice {Some(Action::Cast{card,..})=>Some(*card),_=>None})
                            .ok_or("缺少施放来源")?;
                        (
                            id,
                            if selection.cast_path.as_ref().is_some_and(|p|p.split_face.is_some()
                                || g.obj(p.card).zone == mtg_engine::Zone::Graveyard)
                                || g.obj(id).zone == mtg_engine::Zone::Graveyard
                                && practice::grave_spell(practice::printing(&g.obj(id).card.name)) {
                                "spell"
                            } else if g.pizza_card(id) || g.clan_board(id) || g.frontier_board(id) || practice::modes_live::active(&g,id) || matches!(g.obj(id).zone, mtg_engine::Zone::Battlefield | mtg_engine::Zone::Graveyard)
                                || g.obj(id).zone==mtg_engine::Zone::Hand && (matches!(g.obj(id).card.name.as_str(),"Team Avatar"|"Wasteland Viper") || g.obj(id).card.name=="Proclamation of Rebirth" && selection.aiming.is_some() ||
                                    practice::printing(&g.obj(id).card.name).chain.is_some_and(|c| c.event=="bloodrush" || matches!(c.target,"tap190"|"tap191"|"active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))) {
                                "ability"
                            } else {
                                "spell"
                            },
                        )
                    }
                };
                let mut req = frame["request"].clone();
                req["sourceCardId"] = (source.0 + 1).into();
                let visible = if kind != "spell" && !(kind=="ability" && g.obj(source).zone==mtg_engine::Zone::Hand) {
                    sources.clone().find(|c| c["id"] == source.0 + 1)
                } else {
                    cast_source(source.0 + 1)
                };
                if let Some(face) = practice::dungeon::marker(&g, source) {
                    req["sourceCard"] = face;
                } else if kind == "spell" && practice::defeated_siege(&g) == Some(source) {
                    req["sourceCard"] = siege_preview(&g, &ids, source, who);
                    req["abilityText"] = menu.message.clone().into();
                } else if (kind=="trigger" || g.clan_board(source) || g.frontier_board(source)) && g.party_name(source).is_some() {
                    req["sourceCard"]=party_face(&g,source);
                } else if selection.cast_path.as_ref().is_some_and(|p|p.side_spell == Some(true))
                    && practice::reverse(practice::printing(&g.obj(source).card.name),"ReverseName").is_some() {
                    let mut face = card(&g,&ids,&g.card_view_for(source,who),"Hand");
                    reverse_preview(&mut face,practice::printing(&g.obj(source).card.name));
                    req["sourceCard"] = face;
                    req["abilityText"] = menu.message.clone().into();
                } else if let Some(k) = selection.cast_path.as_ref().and_then(|p|p.split_face) {
                    let mut face = card(&g,&ids,&g.card_view_for(source,who),&format!("{:?}",g.obj(source).zone));
                    practice::split_bridge::preview(&g,source,k,&mut face);
                    req["sourceCard"] = face;
                    req["abilityText"] = menu.message.clone().into();
                } else if kind=="trigger" && ids.tokens.contains_key(&source) && visible.is_none() {
                    req["sourceCard"]=card(&g,&ids,&g.card_view(source),"Battlefield");
                } else if let Some(host) = (kind == "trigger" && visible.is_none())
                    .then(|| projected_effect_host(&g, own_view, source)).flatten() {
                    req["sourceCardId"] = host["id"].clone();
                    req["sourceCard"] = host.clone();
                } else if let Some(id) = (kind=="trigger").then(||death_source(&g,source)).flatten() {
                    req["sourceCardId"] = (id.0+1).into();
                    req["sourceCard"] = card(&g,&ids,&g.card_view(id),"Graveyard");
                } else if kind=="trigger" && visible.is_none() && (matches!(g.obj(source).card.name.as_str(),"Phyrexian Bloodstock"|"Three Tree Scribe")
                    || g.placing.as_ref().is_some_and(|p| p.trigger.source == source && departed_trigger(&g, &p.trigger))) {
                    // Last public battlefield identity, never the hidden destination.
                    req["sourceCard"]=card(&g,&ids,&g.card_view(source),"Battlefield");
                } else if matches!(kind, "ability" | "spell") && !retarget && g.obj(source).zone == mtg_engine::Zone::Graveyard {
                    req["sourceCard"] = card(&g,&ids,&g.card_view(source),"Graveyard");
                } else if kind=="spell" && g.table_spell_offers(who).contains(&source) {
                    req["sourceCard"]=card(&g,&ids,&g.card_view(source),"Command");
                } else if retarget {
                    let mut c = if matches!(&pending, Decision::PickTargets { purpose: Purpose::CastTargets, .. }) {
                        card(&g, &ids, &g.card_view_for(source, who), &format!("{:?}", g.obj(source).zone))
                    } else {
                        card(&g, &ids, &g.card_view(source), "Stack")
                    };
                    if let Some(Some(k)) = g.resolving_cast_face(source).filter(|_| !g.obj(source).token) {
                        let p = practice::printing(&g.obj(source).card.name);
                        if practice::split_bridge::split(&g, source) {
                            practice::split_bridge::preview(&g, source, k, &mut c);
                        } else if practice::reverse(p, "SideRules").is_some() {
                            aligned_spell_face(&mut c, p);
                        } else if practice::reverse(p, "ReverseRules").is_some() {
                            reverse_preview(&mut c, p);
                        }
                    }
                    req["sourceCardId"] = c["id"].clone();
                    req["sourceCard"] = c;
                    req["abilityText"] = menu.message.clone().into();
                } else {
                    req["sourceCard"] = if kind=="spell" && matches!(g.obj(source).zone,mtg_engine::Zone::Library|mtg_engine::Zone::Exile)
                        && (g.cast_window().is_some_and(|w|w.card==source)||g.prepared_caster(source)==Some(who)){
                        card(&g,&ids,&g.card_view(source),if g.obj(source).zone==mtg_engine::Zone::Exile {"Exile"} else {"Library"})
                    }else{visible.ok_or("找不到指定目标的来源牌")?.clone()};
                }
                req["abilityKind"] = kind.into();
                if g.pizza_card(source) || g.clan_board(source) || g.frontier_board(source) || kind == "trigger" || kind=="spell" && selection.cast_path.as_ref().is_some_and(|path|
                    practice::mutate_bridge::price(practice::printing(&g.obj(path.card).card.name)).is_some()
                    || practice::expedition::mutagen(&g,path.card)) {
                    req["abilityText"] = menu.message.clone().into();
                } else if kind == "spell"
                    && !retarget
                    && practice::targeted_spell_text(practice::printing(&g.obj(source).card.name))
                        .is_some()
                {
                    req["abilityText"] = menu.message.clone().into();
                } else if !retarget
                    && !g.obj(source).token
                    && practice::printing(&g.obj(source).card.name).pump.is_some()
                {
                    let spec = practice::printing(&g.obj(source).card.name).pump.unwrap();
                    req["abilityText"] = if kind == "ability" {
                        format!("{}：{}", spec.cost, spec.text)
                    } else {
                        spec.text.to_owned()
                    }
                    .into();
                } else if kind == "ability"
                    && !g.obj(source).token
                    && practice::printing(&g.obj(source).card.name)
                        .activation
                        .is_some()
                {
                    let spec = practice::printing(&g.obj(source).card.name)
                        .activation
                        .unwrap();
                    req["abilityText"] = format!("{}：{}", spec.cost, spec.text).into();
                } else if kind == "ability" {
                    req["abilityText"] = if g.obj(source).card.name == practice::RAVELER {
                        practice::BOUNCE
                    } else if g.obj(source).card.name == practice::HERO {
                        practice::TUCK
                    } else if g.obj(source).card.name == practice::VACUUM {
                        practice::VACUUM_EXILE
                    } else if g.obj(source).card.name == "High Noon" {
                        practice::HIGH_NOON
                    } else {
                        &menu.message
                    }
                    .into();
                }
                let minimum = if menu.choices.iter().any(|c| c.key == "ok") {
                    0
                } else {
                    1
                };
                req["minCount"] = minimum.into();
                req["maxCount"] = 1.into();
                req["remainingCount"] = minimum.into();
                if let Decision::PickTargets { purpose: Purpose::CastTargets | Purpose::TriggerTargets, min, max, .. } = &pending {
                    req["minCount"] = (*min).into();
                    req["maxCount"] = (*max).into();
                    req["remainingCount"] = min.saturating_sub(selection.new_targets.len()).into();
                    req["selectedCount"] = selection.new_targets.len().into();
                } else if let Some(max) = selection.variable.as_ref().and_then(|a| practice::loyalty_damage_limit(&g, a)) {
                    req["maxCount"] = max.into();
                    req["selectedCount"] = selection.new_targets.len().into();
                } else if kind=="ability" && g.obj(source).card.name=="Copper-Leaf Angel" {
                    sacrifice_land_bounds(&mut req,&menu,&selection);
                } else if kind=="ability" && practice::activation_range(&g,source) {
                    let needed=usize::from(g.pizza_card(source) || g.clan_board(source) && g.clan_side(who)!=Some(2) || matches!(g.obj(source).card.name.as_str(),"Mogg Mob"|"A-Bretagard Stronghold"));
                    req["minCount"]=needed.into();
                    req["remainingCount"]=needed.saturating_sub(selection.new_targets.len()).into();
                    req["selectedCount"]=selection.new_targets.len().into();
                    req["maxCount"]=match g.obj(source).card.name.as_str() {
                        "神秘披萨"=>1,
                        "鞑契龙暴"=>if g.clan_side(who)==Some(4){3}else{1},
                        "光雷驿悬赏"=>g.bounty(4) as usize,
                        "Mogg Mob"=>3, "Conjurer's Bauble"=>1, "A-Bretagard Stronghold"=>2,
                        _=>menu.choices.iter().filter(|c|matches!(c.answer,Answer::PickNewTarget(_))).count(),
                    }.into();
                }
                for option in req["options"].as_array_mut().unwrap() {
                    if let Some(id) = option["id"]
                        .as_str()
                        .and_then(|x| x.strip_prefix("card:"))
                        .and_then(|n| n.parse::<u32>().ok())
                    {
                        option["card"] = sources
                            .clone()
                            .find(|c| c["id"] == id)
                            .or_else(|| {
                                own_view["players"]
                                    .as_array()?
                                    .iter()
                                    .flat_map(|p| {
                                        p["graveyardCards"].as_array().into_iter().flatten().chain(p["exileCards"].as_array().into_iter().flatten())
                                            .chain(p["anteCards"].as_array().into_iter().flatten())
                                            .chain(p["commandCards"].as_array().into_iter().flatten().filter(|c| c["markerKind"]=="ante"))
                                    })
                                    .find(|c| c["id"] == id)
                            })
                            .ok_or("目标不在战场或坟墓场")?
                            .clone();
                    }
                }
                frame["request"] = req;
            }
            Decision::PickOptions {purpose:Purpose::ReplacementOrder,min,max,..} => {
                let mut req=frame["request"].clone();
                req["minCount"]=(*min).into();
                req["maxCount"]=(*max).into();
                for (i,choice) in menu.choices.iter().enumerate() {
                    if let Answer::TriggerTile(id)=choice.answer {
                        let visible=sources.clone().find(|c|c["id"]==id.0+1).ok_or("替代效果来源不可见")?;
                        let text=if g.obj(id).card.name=="Searing Soloist" {
                            "由你操控的红色来源造成的伤害增加 1 点。"
                        }else{&choice.label};
                        req["options"][i]["ability"]=json!({"id":i+1,"kind":"ability","controllerSeat":g.obj(id).controller.0+1,"source":visible,"description":text});
                    }
                }
                frame["request"]=req;
            }
            Decision::PickOptions {
                purpose: Purpose::TriggerOrder,
                min,
                max,
                ..
            } => {
                let mut req = frame["request"].clone();
                let candidates = trigger_choices(&g, who);
                req["minCount"] = (*min).into();
                req["maxCount"] = (*max).into();
                for (i, choice) in menu.choices.iter().enumerate() {
                    if let Answer::TriggerTile(id) = choice.answer {
                        let pending = candidates
                            .get(i)
                            .filter(|t| t.source == id)
                            .ok_or("触发异能与排序选项不匹配")?;
                        if let Some((face, description)) = dungeon_trigger(&g, id, Some(&pending.ability)) {
                            req["options"][i]["ability"] = json!({"id":i+1,"kind":"trigger",
                                "controllerSeat":pending.controller.0+1,"source":face,"description":description});
                            continue;
                        }
                        if g.ixalan_board(id){
                            let desc=if let Some(c)=pending.ctx.card{
                                format!("{} · {}",choice.label,practice::printing(&g.obj(c).card.name).zh)
                            }else{choice.label.clone()};
                            req["options"][i]["ability"]=json!({"id":i+1,"kind":"trigger","controllerSeat":pending.controller.0+1,
                                "source":party_face(&g,id),"description":desc});
                            continue;
                        }
                        let name = g.obj(id).card.name.as_str();
                        let source = practice::CARDS
                            .binary_search_by_key(&name, |p| p.name)
                            .ok()
                            .map(|idx| &practice::CARDS[idx]);
                        let delayed = source.is_some_and(delayed_peek_draw);
                        let mobilized=ids.tokens.get(&id).is_some_and(|(_,token)|token.key=="r_1_1_warrior");
                        let generator = source.and_then(|p| p.token);
                        // Token templates outlive the permanent. Several tokens can
                        // leave in one action, before any trigger has a target.
                        let generated = ids.tokens.get(&id).map(|(_, token)| token);
                        let token_text = generated
                            .filter(|_| !pending.ability.slots.is_empty())
                            .map(practice::targeted_token_text)
                            .filter(|text| !text.is_empty());
                        // A dead source keeps its old battlefield identity on the stack.
                        // Never look up a new object in a potentially hidden zone by name.
                        let previous;
                        let visible = if let Some(face) = public_order_source(own_view, id)
                            .or_else(|| projected_effect_host(&g, own_view, id)) {
                            face
                        } else if g.obj(id).zone == mtg_engine::Zone::Gone
                            && !g.obj(id).form.face_down
                            && matches!(practice::modes_live::kind(&g, id), Some("plane" | "phenomenon"))
                        {
                            // Both delayed and temporary chaos triggers can outlive a
                            // face-up plane. Project only the matched pending source.
                            // Its successor may already be hidden in the planar deck.
                            previous = mode_card(&g, &ids, id, who);
                            &previous
                        }else if delayed || mobilized || (g.obj(id).token && g.obj(id).zone == mtg_engine::Zone::Gone)
                            || departed_trigger(&g, pending)
                            || ((generator.is_some()
                                || source.is_some_and(|p| !p.self_trigger.is_empty()))
                                && !g.battlefield.contains(&id))
                        {
                            previous = card(&g, &ids, &g.card_view_for(id, who), "Battlefield");
                            &previous
                        } else {
                            sources
                                .clone()
                                .find(|c| c["id"] == id.0 + 1)
                                // A granted dies trigger belongs to the creature, even if
                                // it has no printed ability. Match only its own immediate,
                                // still-public graveyard card (as in the target picker).
                                .or_else(|| death_source(&g, id)
                                    .and_then(|grave| public_order_source(own_view, grave)))
                                .ok_or("触发来源不可见")?
                        };
                        let description = if tapped_self_return(&pending.ability) {
                            RETURN_TAPPED
                        } else if let Some(text) = token_text {
                            text
                        } else if mtgb_sa::specialized(name).is_some(){
                            if matches!(pending.ability.nodes.first().map(|n|&n.effect),Some(mtg_engine::card::Effect::Move{to:mtg_engine::Zone::Battlefield,..})){
                                RETURN_KARLACH
                            }else{face_ability(name)}
                        }else if is_extort(&pending.ctx) {
                            EXTORT_TRIGGER
                        } else if is_prowess(&pending.ctx) {
                            PROWESS_TRIGGER
                        } else if let Some(text) = entry_order_text(name, &pending.ability) {
                            text
                        } else if let Some(text) = source.and_then(|p|trigger_text(p,&pending.ctx)) {
                            text
                        } else if delayed {
                            "抓一张牌。"
                        } else if let Some(token) = generated.filter(|t| !t.keywords.is_empty() && !mobilized) {
                            token.keywords
                        } else if let Some(text) = source.and_then(token_expiry) {
                            text
                        } else if let Some(spec) = generator {
                            spec.rule
                        } else if g.obj(id).card.name == "Murktide Regent" {
                            REGENT_TRIGGER
                        } else if g.obj(id).card.name==practice::OKO_EMBLEM { practice::OKO_UPKEEP
                        } else if g.obj(id).card.name == practice::BEAST_EMBLEM {
                            practice::BEAST_TRIGGER
                        } else if g.obj(id).card.name == practice::HERO_EMBLEM {
                            practice::EXILE
                        } else if source.is_some_and(|p|p.chain.is_some_and(|c|c.event!="play_entry" && matches!(c.target,"Squad"|"MiracleSquad")))
                            && pending.ability.nodes.iter().all(|n|!matches!(n.effect,
                               mtg_engine::card::Effect::Keyword(mtg_engine::card::keyword::additions::KwEffect::TokenCopies{..}))) {
                            practice::BATTLE_CRY
                        } else if mobilized {
                            "牺牲这个战士衍生生物。"
                        } else if let Some(p)=source.filter(|p| !p.self_trigger.is_empty()) {
                            p.self_trigger
                        } else if let Some(p)=source.filter(|p| !p.target_text.is_empty()) {
                            p.target_text
                        } else if let Some(spec) = source.and_then(|p|p.pump) {
                            spec.text
                        } else {
                            &choice.label
                        };
                        req["options"][i]["ability"] = json!({"id":i+1,"kind":"trigger","controllerSeat":pending.controller.0+1,"source":visible,"description":description});
                    }
                }
                frame["request"] = req;
            }
            Decision::NameCard { source, .. } => {
                frame["request"]["selectionPurpose"] = "cardName".into();
                if let Some(src) = source {
                    frame["request"]["sourceCardId"] = (src.0 + 1).into();
                }
            }
            Decision::Arrange {
                cards,
                purpose: Purpose::LibraryOrder | Purpose::Rearrange,
                source, piles,
                ..
            } if piles.len()==1 => {
                let req = &mut frame["request"];
                req["minCount"] = cards.len().into();
                req["maxCount"] = cards.len().into();
                req["remainingCount"] = (cards.len() - selection.cards.len()).into();
                if let Some(id) = source {
                    req["sourceCardId"] = (id.0 + 1).into();
                }
                for (opt, choice) in req["options"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(&menu.choices)
                {
                    if let Answer::Toggle(id) = choice.answer {
                        let zone = if g.obj(id).zone == mtg_engine::Zone::Graveyard { "Graveyard" } else { "Library" };
                        opt["card"] = card(&g, &ids, &g.card_view_for(id, who), zone);
                        if let Some(pos) = selection.cards.iter().position(|&c| c == id) {
                            opt["order"] = (pos + 1).into();
                        }
                    }
                }
            }
            Decision::Arrange { cards, .. } => {
                let req = &mut frame["request"];
                let mut previews = vec![];
                let visible = |id| card(&g, &ids, &g.card_view_for(id, who), "Library");
                for (pile, zone) in selection.piles.iter().zip([
                    "牌库顶",
                    if menu.kind == "Scry" {
                        "牌库底"
                    } else {
                        "坟墓场"
                    },
                ]) {
                    for (pos, &id) in pile.iter().enumerate() {
                        let mut c = visible(id);
                        c["selection"] = format!("{zone} · {}", pos + 1).into();
                        previews.push(c);
                    }
                }
                req["selectedCount"] = previews.len().into();
                req["remainingCount"] = (cards.len() - previews.len()).into();
                req["minCount"] = cards.len().into();
                req["maxCount"] = cards.len().into();
                req["previewCards"] = previews.into();
                for (opt, choice) in req["options"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(&menu.choices)
                {
                    if let Answer::Arrange(id, _) = choice.answer {
                        opt["card"] = visible(id);
                    }
                }
            }
            _ if matches!(pending, Decision::PickCards { .. }|Decision::PickTargets{min:0,..}) || menu.kind=="InputSelectCardsFromList" && matches!(pending,Decision::PickTargets{..}) || selection.payment.is_some() || (selection.variable.is_some() && menu.kind=="InputSelectCardsFromList") => {
                let mut req = frame["request"].clone();
                let (min, max, source, searching) = match &pending {
                    Decision::PickTargets{min,max,source,..}=>(*min,*max,*source,false),
                    Decision::PickCards {
                        min,
                        max,
                        source,
                        purpose,
                        ..
                    } => (
                        *min,
                        *max,
                        *source,
                        matches!(purpose,mtg_engine::decision::Purpose::Search|mtg_engine::decision::Purpose::CastCard),
                    ),
                    _ => {
                        let card = match selection.payment.as_ref().or(selection.splice.as_ref()).or(selection.variable.as_ref()) {
                            Some(Action::Cast { card: source, choices }) => {
                                if g.obj(*source).zone==mtg_engine::Zone::Hand && g.obj(*source).owner==who
                                    && g.obj(*source).card.name=="Graveyard Dig" {
                                    req["sourceCard"]=card(&g,&ids,&g.card_view_for(*source,who),"Hand");
                                }
                                if g.obj(*source).zone==mtg_engine::Zone::Graveyard {
                                    req["sourceCard"]=card(&g,&ids,&g.card_view_for(*source,who),"Graveyard");
                                    if let Some(k) = choices.face.filter(|_|practice::split_bridge::split(&g,*source)) {
                                        practice::split_bridge::preview(&g,*source,k,&mut req["sourceCard"]);
                                    }
                                }
                                source
                            }
                            Some(Action::Activate {source,..}) if g.obj(*source).zone==mtg_engine::Zone::Hand
                                && g.obj(*source).owner==who => {
                                req["sourceCard"]=card(&g,&ids,&g.card_view_for(*source,who),"Hand");
                                source
                            }
                            Some(Action::Activate{source,..}) if g.obj(*source).zone==mtg_engine::Zone::Graveyard && g.obj(*source).owner==who => {
                                req["sourceCard"]=card(&g,&ids,&g.card_view_for(*source,who),"Graveyard");
                                source
                            }
                            Some(Action::Activate { source, .. }) => {
                                req["sourceCard"] = sources
                                    .clone()
                                    .find(|c| c["id"] == source.0 + 1)
                                    .ok_or("牺牲费用的来源不在战场上")?
                                    .clone();
                                source
                            }
                            _ => return Err("缺少支付来源".into()),
                        };
                        req["sourceCardId"] = (card.0 + 1).into();
                        let required = match selection.variable.as_ref() {
                            Some(Action::Cast {card,..}) => match g.obj(*card).card.name.as_str() {
                                "Temporal Tribulation" => 2,
                                "Predictive Preparations" => 1,
                                _ => 0,
                            },
                            _ => 0,
                        };
                        let (lo, hi) = menu
                            .tap_limit
                            .map(|n| (required, n))
                            .or_else(|| {
                                practice::delve_range(&g, who, selection.payment.as_ref().unwrap())
                            })
                            .unwrap_or((menu.bottom, menu.bottom));
                        (lo, hi, None, false)
                    }
                };
                let digging = matches!(
                    &pending,
                    Decision::PickCards {
                        purpose: Purpose::Dig,
                        ..
                    }
                );
                // Search can also be an untargeted choice of public permanents.
                // Keep these in the battlefield projection, even for copied triggers.
                let returning = matches!(&pending, Decision::PickCards {
                    purpose: Purpose::Search, options, ..
                } if practice::battlefield_search(&g, options)
                    || (options.is_empty() && source.is_some_and(|id| practice::bounce_source(&g,id)
                        || practice::land_choice(&g,id) || practice::champion(&g,id)
                        || g.obj(id).card.name == "Roaring Primadox")));
                let enemy_hand = searching && source.is_some_and(|id|matches!(g.obj(id).card.name.as_str(),"Lifebane Zombie"|"Shimian Specter"));
                // Putting a land/permanent from hand onto the battlefield is
                // also a Search decision. Limit the projection to the actor's
                // eligible hand objects, never an opponent's hidden cards.
                let trait_hand = matches!(&pending,Decision::PickCards{player,options,source:Some(id),..}
                    if *player==who && g.expedition_trait(*id) && options.iter().all(|&c|
                        g.obj(c).owner==who && g.obj(c).zone==mtg_engine::Zone::Hand));
                let private_hand = searching && source.is_some_and(|id|trait_hand || practice::deploy_from_hand(&g,id).is_some() || matches!(g.obj(id).card.name.as_str(),"Boisterous Clique"|"Bend Mortal Limits"|"Dina, Flesh Sower"|"Chittering Rats"|"Skullcap Snail"|"Prying Questions"));
                let milled = searching && source.is_some_and(|id|g.obj(id).card.name=="Seed of Hope");
                let searching = searching && !private_hand && !milled && !enemy_hand && !returning && !source.is_some_and(|id|
                    matches!(g.obj(id).card.name.as_str(),"Valakut Awakening"|"Takenuma, Abandoned Mire"|"Sutured Ghoul"|practice::GARRUK));
                if let Some(src) = source.filter(|_| returning) {
                    let id = src.0 + 1;
                    req["sourceCardId"] = id.into();
                    if let Some(c) = battlefield.clone().find(|c| c["id"] == id) {
                        req["sourceCard"] = c.clone();
                    }
                }
                let split_pick = source.is_some_and(|src|practice::split_bridge::split(&g,src));
                let searching = searching && !(split_pick && matches!(&pending,
                    Decision::PickCards{options,..} if options.iter().any(|&id|g.obj(id).zone != mtg_engine::Zone::Library)));
                if searching {
                    req["selectionPurpose"] = "librarySearch".into();
                }
                if digging && !g.pending_looked().is_empty() {
                    let looked = g.pending_looked();
                    if looked.iter().any(|&id|g.obj(id).owner != acting || g.obj(id).zone != mtg_engine::Zone::Library) {
                        return Err("检视牌库的范围不符".into());
                    }
                    req["previewCards"] = Value::Array(looked.iter().map(|&id|
                        card(&g, &ids, &g.card_view_for(id, who), "Library")).collect());
                }
                if searching || digging {
                    if let Some(id) = source {
                        req["sourceCardId"] = (id.0 + 1).into();
                    }
                }
                let min=if max>0 && source.is_some_and(|id|practice::required_search(&g,id)) {1}else{min};
                req["minCount"] = min.into();
                req["maxCount"] = max.into();
                req["remainingCount"] = min.saturating_sub(selection.cards.len()).into();
                for (option, choice) in req["options"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(&menu.choices)
                {
                    if let Answer::Toggle(id) = choice.answer {
                        // Only the actor receives this request. Do not put these cards in either seat view.
                        if matches!(&pending,Decision::PickTargets{source:Some(src),player,options,..}
                            if *player==who && g.loki_board(*src) && options.contains(&Target::Object(id)) && g.obj(id).zone==mtg_engine::Zone::Battlefield) {
                            option["card"]=card(&g,&ids,&g.card_view_for(id,who),"Battlefield");
                            continue;
                        }
                        if split_pick && g.obj(id).zone == mtg_engine::Zone::Graveyard &&
                            matches!(&pending,Decision::PickCards{player,options,..} if *player==who && options.contains(&id)) {
                            option["card"]=card(&g,&ids,&g.card_view_for(id,who),"Graveyard");
                            continue;
                        }
                        if matches!(&pending, Decision::PickCards {player, purpose:Purpose::ChooseCard, source:Some(src), options, ..}
                            if *player==who && (g.pizza_card(*src) || g.ixalan_board(*src) || g.loki_board(*src)) && options.contains(&id)){
                            let o=g.obj(id);
                            let zone=match o.zone{
                                mtg_engine::Zone::Battlefield=>"Battlefield",
                                mtg_engine::Zone::Library if o.owner==who=>"Library",
                                mtg_engine::Zone::Graveyard if o.owner==who=>"Graveyard",
                                mtg_engine::Zone::Hand if o.owner==who=>"Hand",
                                _=>return Err("选择范围已变化".into())
                            };
                            option["card"]=card(&g,&ids,&g.card_view_for(id,who),zone);
                            continue;
                        }
                        if private_hand || milled {
                            // Only the exact set supplied by the pending choice, never the rest of a hand.
                            if !matches!(&pending,Decision::PickCards{player,options,..} if *player==who&&options.contains(&id)){
                                return Err("选择范围已变化".into())
                            }
                            let zone=if milled {mtg_engine::Zone::Graveyard}else{mtg_engine::Zone::Hand};
                            if g.obj(id).zone!=zone || milled && g.obj(id).owner!=who {return Err("选择区域不符".into())}
                            option["card"]=card(&g,&ids,&g.card_view(id),if milled {"Graveyard"}else{"Hand"});
                            continue;
                        }
                        if enemy_hand {
                            if g.obj(id).owner == who || g.obj(id).zone != mtg_engine::Zone::Hand {
                                return Err("放逐目标不在对手手中".into());
                            }
                            option["card"]=card(&g,&ids,&g.card_view(id),"Hand");
                            continue;
                        }
                        if searching || digging {
                            if !library_option(&g, &pending, who, id) {
                                return Err("不可展示该牌库".into());
                            }
                            option["card"] = card(&g, &ids, &g.card_view_for(id, who), "Library");
                            continue;
                        }
                        if matches!(pending, Decision::PickCards{purpose:Purpose::CostMove,..})
                            && g.obj(id).zone == mtg_engine::Zone::Graveyard {
                            option["card"]=card(&g,&ids,&g.card_view_for(id,who),"Graveyard");
                            continue;
                        }
                        if matches!(&pending, Decision::PickCards { purpose:Purpose::ChooseCard, source:Some(src), options, .. }
                            if (g.quests_enabled() || g.clans_enabled()) && g.party_guide(who) == Some(*src) && options.contains(&id))
                            && g.obj(id).zone == mtg_engine::Zone::Graveyard && g.obj(id).owner == who {
                            option["card"] = card(&g, &ids, &g.card_view_for(id, who), "Graveyard");
                            continue;
                        }
                        // Night Soil explicitly pays out of either player's public graveyard.
                        if g.obj(id).zone == mtg_engine::Zone::Graveyard
                            && matches!(&selection.payment,Some(Action::Activate{source,..})
                                if !g.obj(*source).token && g.obj(*source).card.name=="Night Soil")
                        {
                            option["card"] = card(&g,&ids,&g.card_view_for(id,who),"Graveyard");
                            continue;
                        }
                        if (selection.payment.is_some() || selection.variable.is_some() || source.is_some_and(|id|g.obj(id).card.name=="Sutured Ghoul") || matches!(pending, Decision::PickCards{purpose:Purpose::Dredge|Purpose::CostExile,..}))
                            && g.obj(id).zone == mtg_engine::Zone::Graveyard
                            && g.obj(id).owner == acting
                        {
                            option["card"] = card(&g, &ids, &g.card_view_for(id, who), "Graveyard");
                            continue;
                        }
                        if revealed_discard_option(&g, &pending, who, id) {
                            option["card"]=card(&g,&ids,&g.card_view(id),"Hand");
                            continue;
                        }
                        if !searching && source.is_some_and(|src|g.obj(src).card.name=="Takenuma, Abandoned Mire")
                            && g.obj(id).zone==mtg_engine::Zone::Graveyard && g.obj(id).owner==who {
                            option["card"]=card(&g,&ids,&g.card_view_for(id,who),"Graveyard");
                            continue;
                        }
                        if g.obj(id).zone==mtg_engine::Zone::Stack && (source.is_some_and(|src|g.obj(src).card.name=="Pay No Heed")
                            || matches!(&selection.payment,Some(Action::Activate{source,..})
                                if g.obj(*source).card.name=="Nivmagus Elemental" && g.obj(id).controller==who)) {
                            option["card"]=card(&g,&ids,&g.card_view(id),"Stack");
                            continue;
                        }
                        let visible = hand
                            .as_array()
                            .into_iter()
                            .flatten()
                            .chain(battlefield.clone())
                            .find(|c| c["id"] == id.0 + 1)
                            .ok_or_else(||format!("选牌对象在本席不可见 {:?}",g.obj(id).zone))?;
                        option["card"] = visible.clone();
                    }
                }
                frame["request"] = req;
            }
            Decision::Allocate {purpose:Purpose::ManaCombination,..} if menu.kind=="dialog"=>{},
            Decision::Allocate {
                source,
                purpose,
                spec,
                suggested,
                ..
            } => {
                let mut req = frame["request"].clone();
                let amounts = selection.amounts.as_ref().unwrap_or(suggested);
                let assigned = amounts.iter().sum::<i32>();
                match purpose {
                    Purpose::DivideDamage | Purpose::DivideCounters => {
                        req["selectionPurpose"] = "genericAmount".into();
                        req["message"] = if matches!(purpose, Purpose::DivideDamage) {
                            "分配 · damage"
                        } else {
                            "分配 · counters"
                        }.into();
                    }
                    _ => req["selectionPurpose"] = "combatDamage".into(),
                }
                req["maxCount"] = spec.total.into();
                req["remainingCount"] = (spec.total - assigned).into();
                req["selectedCount"] = assigned.into();
                if let Some(id) = source {
                    if let Some(c) = battlefield.clone().find(|c| c["id"] == id.0 + 1) {
                        req["sourceCard"] = c.clone();
                    }
                }
                let mut recipients = vec![];
                for (i, target) in spec.targets.iter().enumerate() {
                    let mut row = json!({"id":i,"amount":amounts[i]});
                    match target {
                        Target::Player(p) => {
                            row["targetKind"] = "player".into();
                            row["playerSeat"] = (p.0 + 1).into();
                            row["targetId"] = (p.0 + 1).into();
                        }
                        Target::Object(id) => {
                            row["targetKind"] = "card".into();
                            row["targetId"] = (id.0 + 1).into();
                            row["card"] = battlefield
                                .clone()
                                .find(|c| c["id"] == id.0 + 1)
                                .ok_or("伤害分配对象不在战场")?
                                .clone();
                        }
                    }
                    if let Some(lethal) = spec.lethal.get(i) {
                        row["hasLethal"] = true.into();
                        row["lethal"] = (*lethal).into();
                    }
                    recipients.push(row);
                }
                req["allocations"] = recipients.into();
                frame["request"] = req;
            }
            _ => {}
        }
        let seeking = branch.as_ref().is_some_and(|b| seq < b.request_id);
        if !seeking {
            if let Some(b)=&branch {
                // Priority and blocks can belong to a seat other than the active player.
                if initial.is_none() && (b.seat!=actor || prefix.len()!=0 || g.turn==0
                    || matches!(&pending, Decision::Mulligan { .. })) {
                    return Err("录像接管起点不符".into());
                }
                frame["branchDepth"] = history.len().into();
            }
            emit(frame.clone())?;
        }
        loop {
            let response: Input = if seeking {
                prefix.next().ok_or("录像缺少接管前的操作")?
            } else {
                let Some(line)=lines.next() else { return Ok(()); };
                serde_json::from_str(line?.trim_start_matches('\u{feff}'))?
            };
            if branch.is_some() && !seeking && response.session==start.session && response.request_id==seq
                && matches!(response.kind.as_str(),"undo"|"reset") {
                rewind!(response.kind);
                continue 'decisions;
            }
            if response.session != start.session {
                continue;
            }
            if response.kind == "shutdown" {
                return Ok(());
            }
            if response.kind == "concede" && (1..=seats).contains(&response.seat) && !ai.contains(&response.seat)
                && !g.player(PlayerId(response.seat - 1)).lost
            {
                if seats == 2 {
                    let winner = PlayerId(2 - response.seat);
                    g.players[(response.seat - 1) as usize].lost = true;
                    g.game_over = Some(vec![winner]);
                    conceded_to = Some(winner);
                } else {
                    g.concede(PlayerId(response.seat - 1))?;
                    // An unresolved pregame choice (e.g. Backup Plan) can defer
                    // other players' departures. The sole remaining drafter
                    // must not have to answer it after everyone else concedes.
                    if format == "draft" && !start.two_headed_giant && g.game_over.is_none() {
                        draft_concessions[(response.seat - 1) as usize] = true;
                        let mut live = (0..seats).map(PlayerId).filter(|p|
                            !g.player(*p).lost && !draft_concessions[p.0 as usize]);
                        if let (Some(winner), None) = (live.next(), live.next()) {
                            for (i, &left) in draft_concessions.iter().enumerate() {
                                if left { g.players[i].lost = true; }
                            }
                            g.game_over = Some(vec![winner]);
                            conceded_to = Some(winner);
                        }
                    }
                }
                // Another concession may change the public mulligan declarations.
                // Preserve a private opening choice only for the same live actor,
                // with the same hand and cost or exactly the same starting options.
                let same_opening = response.seat != actor && match &pending {
                    Decision::Mulligan { player, hand, bottom, .. } if *player == who =>
                        matches!(g.pending(), Decision::Mulligan {
                            player: next, hand: ref current, bottom: count, ..
                        } if next == who && current == hand && count == *bottom),
                    Decision::PickCards { player, purpose: Purpose::OpeningHand, .. }
                        if *player == who => g.pending() == pending,
                    _ => false,
                };
                if !same_opening {
                    selection = Selection::default();
                }
                memory.reveal = None;
                memory.pending_viewers.clear();
                mana_history = None;
                context += 1;
                break;
            }
            let choice = menu
                .choices
                .iter()
                .position(|c| Some(&c.key) == response.option.as_ref());
            let group = response.order.as_deref().unwrap_or_default();
            let valid = choice.filter(|&i| {
                if options[i]["disabled"] == true {
                    return false;
                }
                match menu.choices[i].answer {
                    Answer::TriggerTile(_) => return false,
                    Answer::OrderTriggers => {
                        return group.len() + 1 == menu.choices.len()
                            && group.iter().enumerate().all(|(j, &v)| {
                                v > 0 && v as usize <= group.len() && !group[..j].contains(&v)
                            })
                    }
                    _ => {}
                }
                if group.is_empty() {
                    return true;
                }
                let choice = &menu.choices[i];
                let primary = match choice.answer {
                    Answer::Attacker(id, _) | Answer::Block(id, _) => id,
                    _ => return false,
                };
                group.contains(&(primary.0 + 1))
                    && group.iter().enumerate().all(|(k, n)| {
                        !group[..k].contains(n)
                            && menu
                                .choices
                                .iter()
                                .any(|c| match (&choice.answer, &c.answer) {
                                    (Answer::Attacker(_, target), Answer::Attacker(id, p)) => {
                                        id.0 + 1 == *n && p == target
                                    }
                                    (Answer::Block(b, target), Answer::Block(id, a)) => {
                                        id.0 + 1 == *n
                                            && a == target
                                            && selection.blocks.contains(&(*id, *a))
                                                == selection.blocks.contains(&(*b, *target))
                                    }
                                    _ => false,
                                })
                    })
            });
            if response.kind != "respond"
                || response.seat != actor
                || response.request_id != seq
                || valid.is_none()
            {
                emit(json!({"type":"rejected","session":start.session,"error":"stale-request"}))?;
                emit(frame.clone())?;
                continue;
            }
            if branch.is_some() && !seeking {
                let point=Box::new(BranchPoint {
                    game:g.clone(), ids:ids.clone(), selection:selection.clone(), memory:memory.clone(),
                    mana:mana_history.clone(), split:pending_split.clone(), context, companions:delayed_companions,
                });
                if initial.is_none() { initial=Some(point.clone()); }
                if history.len()==16 { history.pop_front(); }
                history.push_back(point);
            }
            if response.hero_handoff {
                if response.option.as_deref()==Some("ok") && menu.kind=="InputPassPriority" && g.handoff_hero(who){
                    selection=Selection::default();
                    break;
                }
                emit(json!({"type":"rejected","session":start.session,"error":"invalid-handoff"}))?;
                emit(frame.clone())?;
                continue;
            }
            match menu.choices[valid.unwrap()].answer.clone() {
                Answer::MixedMana(tap, amounts) => {
                    let mut probe=g.clone();
                    probe.submit(who,tap.clone())?;
                    let actions=if matches!(probe.pending(),Decision::PickCards{purpose:Purpose::ManaAbilityCost,..}) {
                        pending_split=Some(amounts);
                        vec![tap]
                    } else {
                        vec![tap,Action::Allocate{amounts}]
                    };
                    let mut paid = g.clone();
                    for action in &actions {
                        paid.submit(who, action.clone())?;
                    }
                    if pending_split.is_none() && paid.pending() != (Decision::Priority {player:who}) {
                        return Err("混色产费结算未完成".into());
                    }
                    mana_history.get_or_insert_with(|| (g.clone(),Vec::new())).1.push(actions);
                    g = paid;
                    context += 1;
                    selection = Selection::default();
                }
                Answer::Submit(a) => {
                    if selection.splice.is_none() && matches!(g.pending(),Decision::Priority{..}) &&
                        !practice::splice_pool(&g,who,&a).is_empty(){
                        selection=Selection{splice:Some(a),..Default::default()};
                        context+=1;
                        break;
                    }
                    if selection.extra_mana.is_empty() && matches!(g.pending(),Decision::Priority{..}){
                        let extra_mana=practice::counter_payments(&g,who,&a);
                        if extra_mana.len()>1 {
                            selection=Selection{extra_mana,..Default::default()};
                            context+=1;
                            break;
                        }
                    }
                    // The engine can ask which permanents to tap or sacrifice.
                    // Replay the entire selection as one payment, never a partial pick.
                    let more = matches!(a,Action::PickCards{..}) && matches!(g.pending(),Decision::PickCards{purpose:Purpose::ManaAbilityCost,..})
                        && mana_history.is_some();
                    if let Action::ActivateMana{..} = &a {
                        mana_history.get_or_insert_with(|| (g.clone(), Vec::new())).1.push(vec![a.clone()]);
                    } else if more {
                        mana_history.as_mut().unwrap().1.last_mut().unwrap().push(a.clone());
                    } else { mana_history=None; }
                    let reveal = mana_history.as_ref().and_then(|(_,groups)|groups.last())
                        .and_then(|group|group.first()).is_some_and(|first|{
                            let Action::ActivateMana{source,index,..}=first else {return false};
                            let obj=g.obj(*source);
                            !obj.token && obj.card.name != "全知全能徽记" && practice::printing(&obj.card.name).chain.is_some_and(|c|
                                c.event=="costed_mana" && matches!(c.cost.split(',').nth(*index),
                                    Some("mill"|"guide"|"discard"|"empty"|"apprentice"|"exilehand")))
                        });
                    memory.submit(&mut g, &mut ids, who, a)?;
                    if more {
                        if let Some(amounts)=pending_split.take() {
                            let split=Action::Allocate{amounts};
                            memory.submit(&mut g,&mut ids,who,split.clone())?;
                            mana_history.as_mut().unwrap().1.last_mut().unwrap().push(split);
                        }
                    }
                    let choosing=matches!(g.pending(),Decision::PickCards{player,purpose:Purpose::ManaAbilityCost,..} if player==who);
                    if !choosing && (reveal || g.pending() != (Decision::Priority { player: who })) {
                        mana_history = None;
                    }
                    context += 1;
                    selection = Selection::default();
                }
                Answer::UndoMana => {
                    pending_split=None;
                    let (base, mut taps) = mana_history.take().ok_or("没有可撤回的产费")?;
                    taps.pop();
                    if taps.is_empty() {
                        g = base;
                    } else {
                        g = base.clone();
                        for tap in taps.iter().flatten() {
                            g.submit(who, tap.clone())?;
                        }
                        mana_history = Some((base, taps));
                    }
                    selection = Selection::default();
                    context += 1;
                }
                Answer::PermanentMenu(id) => {
                    selection = Selection {
                        permanent: id,
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::Acknowledge => {
                    memory.acknowledge();
                    context += 1;
                }
                Answer::CastPath(path) => {
                    selection = path.selection();
                    context += 1;
                }
                Answer::HandMenu(source) => {
                    selection = Selection {
                        hand_menu: source,
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::Pay(action) => {
                    selection = Selection {
                        payment: Some(action),
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::ChooseAmount(action) => {
                    selection = Selection {
                        variable: Some(action),
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::AimAmount(action) => {
                    let card=match &action {
                        Action::Cast{card,..}=>card,
                        Action::Activate{source,..} if practice::modes_live::active(&g,*source)
                            || practice::loyalty_damage_limit(&g, &action).is_some()=>source,
                        _=>return Err("缺少 X 费用目标来源".into()),
                    };
                    selection = Selection {
                        aiming: Some((*card, false)),
                        variable: Some(action),
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::AimLoyalty(source,index) => {
                    selection=Selection{aiming:Some((source,false)),loyalty_index:Some(index),..Default::default()};
                    context+=1;
                }
                Answer::SpliceTarget(target) => {
                    selection.splice_targets.get_or_insert_with(Vec::new).extend(target);
                    context+=1;
                }
                Answer::PickNewTarget(target) => {
                    // The counter cost menu offers another click only while
                    // this creature can pay for one more counter.
                    if selection.aiming.is_some_and(|(id,_)|
                        g.obj(id).card.name=="Retribution of the Ancients"){
                        selection.new_targets.push(target);
                    }else if let Some(i)=selection.new_targets.iter().position(|&t|t==target){
                        selection.new_targets.remove(i);
                    }else{selection.new_targets.push(target);}
                    context += 1;
                }
                Answer::AimSecond(card, first) => {
                    selection = Selection {
                        aiming: Some((card, false)),
                        first_target: Some(first),
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::Aim(source, alt) => {
                    selection = Selection {
                        aiming: Some((source, alt)),
                        ..Default::default()
                    };
                    context += 1;
                }
                Answer::TriggerTile(_) => unreachable!("tiles cannot be submitted separately"),
                Answer::OrderTriggers => {
                    // MTGB orders by resolution, SA by placement on the stack.
                    let mut picks:Vec<_>=group.iter().map(|&v|v as usize-1).collect();
                    // Replacement effects are applied in the selected order.
                    if matches!(pending,Decision::PickOptions{purpose:Purpose::TriggerOrder,..}){picks.reverse();}
                    memory.submit(&mut g, &mut ids, who, Action::PickOptions { picks })?;
                    selection = Selection::default();
                    context += 1;
                }
                Answer::Powder(use_it) => {selection.powder=Some(use_it);context+=1;}
                Answer::BeginBottom => selection.keeping = true,
                Answer::Arrange(id, index) => {
                    selection.piles[index].push(id);
                    let Decision::Arrange { cards, purpose, .. } = &pending else {
                        return Err("缺少排列请求".into());
                    };
                    if cards.len() == 1 {
                        memory.submit(
                            &mut g,
                            &mut ids,
                            who,
                            crate::arrange::answer(*purpose, std::mem::take(&mut selection.piles)),
                        )?;
                        selection = Selection::default();
                        context += 1;
                    }
                }
                Answer::ResetArrange => selection.piles = Default::default(),
                Answer::Attacker(id, target) => {
                    let single = [id.0 + 1];
                    for n in if group.is_empty() { &single[..] } else { group } {
                        let attacker = ObjectId(*n - 1);
                        selection.attackers.retain(|(a, _)| *a != attacker);
                        if let Some(p) = target {
                            selection.attackers.push((attacker, p));
                        }
                    }
                }
                Answer::LokiPick(pick)=>selection.loki_pick=pick.filter(|&v|selection.loki_pick!=Some(v)),
                Answer::Team(team) => selection.attackers = team,
                Answer::Toggle(id) => {
                    if let Some(pos) = selection.cards.iter().position(|c| *c == id) {
                        selection.cards.remove(pos);
                    } else {
                        selection.cards.push(id);
                    }
                }
                Answer::SetAmounts(amounts) => selection.amounts = Some(amounts),
                Answer::Block(b, a) => {
                    let single = [b.0 + 1];
                    for n in if group.is_empty() { &single[..] } else { group } {
                        let blocker = ObjectId(*n - 1);
                        toggle_block(&mut selection.blocks, blocker, a, g.tail_block_capacity(blocker));
                    }
                }
            }
            break;
        }
    }
}

// A click edits one pairing. At capacity, reassign the last slot just as
// single blockers did before. SA still checks the complete declaration.
fn toggle_block(blocks: &mut Vec<(ObjectId,ObjectId)>, b:ObjectId, a:ObjectId, capacity:Option<u32>) {
    if let Some(i)=blocks.iter().position(|pair|*pair==(b,a)) {
        blocks.remove(i);
        return;
    }
    if let Some(limit)=capacity {
        if limit==0 {return;}
        if let Some((_,target))=blocks.iter_mut().filter(|(id,_)|*id==b).nth(limit as usize-1) {
            *target=a;
            return;
        }
    }
    blocks.push((b,a));
}

#[test]
fn blocker_can_add_replace_and_cancel_each_target() {
    let [b,other,x,y,z]=[1,2,3,4,5].map(ObjectId);
    let mut blocks=vec![(other,x),(b,x)];
    toggle_block(&mut blocks,b,y,Some(1));
    assert_eq!(blocks,[(other,x),(b,y)]);
    toggle_block(&mut blocks,b,x,Some(2));
    toggle_block(&mut blocks,b,z,Some(2));
    assert_eq!(blocks,[(other,x),(b,y),(b,z)]);
    toggle_block(&mut blocks,b,x,None);
    assert_eq!(blocks.len(),4);
    toggle_block(&mut blocks,b,z,None);
    assert_eq!(blocks,[(other,x),(b,y),(b,x)]);
}

// Project only visible public objects from this seat. The play validator uses this same request.
#[cfg(test)]
pub fn entry_request(g:&Game,id:ObjectId,sel:&Selection,m:&practice::Menu,view:&Value,seat:usize)->Result<Value,String> {
    entry_request_with_printings(g,id,sel,m,view,seat,&practice::Printings::default())
}
fn entry_request_with_printings(g:&Game,id:ObjectId,sel:&Selection,m:&practice::Menu,view:&Value,
    seat:usize,ids:&practice::Printings)->Result<Value,String> {
    let find=|obj:u32| -> Result<Value,String> {
        if let Some(c)=view["planarCards"].as_array().into_iter().flatten().find(|c|c["id"]==obj){
            return Ok(c.clone());
        }
        for p in view["players"].as_array().ok_or("缺少牌手")? {
            for zone in ["battlefield","graveyardCards","exileCards","commandCards","anteCards"] {
                if let Some(c)=p[zone].as_array().into_iter().flatten().find(|c|c["id"]==obj){
                    return Ok(c.clone());
                }
            }
        }
        // Cast triggers have a public source on the stack before it enters.
        if let Some(item) = view["stackItems"].as_array().into_iter().flatten()
            .find(|i| i["source"]["id"] == obj || (i["id"] == obj && i["kind"] == "spell")) {
            let mut face=item["source"].clone();
            face["id"]=obj.into();
            return Ok(face);
        }
        // Chaos can trigger on a temporary plane which is not the current plane.
        // Resolve only the actual decision source, never other command cards.
        if obj==id.0+1 && practice::modes_live::source(g,id)
            && matches!(g.pending(), Decision::PickTargets{ source:Some(src), player,.. }
                if src==id && player.0 as usize+1 == seat) {
            return Ok(mode_card(g,ids,id,PlayerId((seat-1) as u8)));
        }
        // Whimsy can ask for another target after the spell has left the visible
        // stack. Its sole physical printing is still a public, resolving spell.
        if obj==id.0+1 && g.obj(id).zone==mtg_engine::Zone::Stack
            && g.obj(id).card.name=="Whimsy" && g.resolving.as_ref().is_some_and(|r|r.item.source==id) {
            return Ok(card(g,&practice::Printings::default(),&g.card_view(id),"Stack"));
        }
        Err(format!("缺少可见对象 {obj} (source={}, zone={:?}, moved={:?}, stack={:?})", id.0+1,g.obj(id).zone,g.obj(id).moved_to,view["stackItems"].as_array().into_iter().flatten().map(|x| (&x["source"]["id"],&x["source"]["name"])).collect::<Vec<_>>()))
    };
    let mut options=Vec::new();
    for c in &m.choices {
        let mut value=json!({"id":c.key,"label":c.label});
        if let Some(key)=c.key.strip_prefix("card:"){
            value["card"]=find(key.parse().map_err(|_|"目标编号无效")?)?;
        }
        if let Answer::PickNewTarget(t)=&c.answer {
            value["selected"]=sel.new_targets.contains(t).into();
        }
        options.push(value);
    }
    let source_id=death_source(g,id).unwrap_or(id).0+1;
    let mut remaining=usize::from(!m.choices.iter().any(|c|c.key=="ok"));
    let (min,max) = match g.pending() {
        Decision::PickTargets{purpose: Purpose::TriggerTargets, min, max, ref options, ..} => {
            remaining = min.saturating_sub(sel.new_targets.len());
            (min, max.min(options.len()))
        }
        Decision::PickTargets{purpose: Purpose::ChoosePlayer | Purpose::Proliferate | Purpose::TargetsForOther, min, max, ref options,..}
            if practice::table_live::source(g,id) || practice::mutate_bridge::mutated(g,id) => (min,max.min(options.len())),
        _ => (remaining,1),
    };
    Ok(json!({"seat":seat,"playerSeat":seat,"kind":m.kind,"message":m.message,"options":options,
        "sourceCard":find(source_id)?,"sourceCardId":source_id,"abilityKind":"trigger","abilityText":m.message,
        "minCount":min,"maxCount":max,"remainingCount":remaining,"selectedCount":sel.new_targets.len()}))
}

fn resolving_battlefield_source(g: &Game, id: ObjectId) -> bool {
    let Some(r) = g.resolving.as_ref().filter(|r| r.item.source == id) else { return false };
    let ctx = &r.item.ctx;
    let Some(more) = ctx.more.as_ref() else { return false };
    if !more.triggered {
        // A sacrificed permanent may already have left the graveyard again.
        // Only a battlefield activation proves its old identity was public.
        return !r.item.is_spell() && more.ability_index
            .and_then(|i| g.obj(id).def.activated.get(i))
            .is_some_and(|a| a.zone == mtg_engine::Zone::Battlefield);
    }
    // Entry triggers point back to the entering object. Other triggers (e.g.
    // an opponent casting a spell) point to the event, not to their source.
    // Use the original trigger's zone only when it unambiguously proves that
    // the old object was a battlefield permanent, never a hidden-zone source.
    ctx.new_card == Some(id) || more.trigger_index
        .and_then(|i| g.obj(id).def.triggers.get(i))
        .is_some_and(|t| t.zones == [mtg_engine::Zone::Battlefield])
}

// Private cards belong only to the acting seat's request. Never add them to shared views.
pub fn followup_request(g:&Game,source:ObjectId,ids:&practice::Printings,sel:&Selection,m:&practice::Menu,who:PlayerId)->Result<Value,String>{
    let pending=g.pending();
    if pending.player()!=Some(who){return Err("选择席位不匹配".into())}
    let (min,max,selected)=match &pending {
        Decision::PickCards{purpose:Purpose::Dig,max,..}
            if m.kind=="OrderCards" && g.obj(source).card.name=="Petals of Insight" =>
            (*max,*max,sel.cards.len()),
        Decision::PickCards{min,max,..}=>(*min,*max,sel.cards.len()),
        Decision::Arrange{cards,..}=>(cards.len(),cards.len(),sel.cards.len()+sel.piles.iter().map(Vec::len).sum::<usize>()),
        _=>(1,1,0)
    };
    let visible=|id:ObjectId|->Result<Value,String>{
        let zone=match g.obj(id).zone{
            mtg_engine::Zone::Library=>"Library",
            mtg_engine::Zone::Stack=>"Stack",
            mtg_engine::Zone::Battlefield=>"Battlefield",
            mtg_engine::Zone::Hand=>"Hand",
            mtg_engine::Zone::Graveyard=>"Graveyard",
            mtg_engine::Zone::Exile=>"Exile",
            mtg_engine::Zone::Sideboard=>"Sideboard",
            mtg_engine::Zone::Command if ids.room_ante && g.virtual_ante().contains(&id) && matches!(&pending,
                Decision::PickCards {player,options,..} if *player == who && options.contains(&id)) => "Ante",
            // Command Beacon can ask which of the registered partners to return.
            // Never enumerate other command-zone records or private permissions.
            mtg_engine::Zone::Command if g.is_commander(id) && matches!(&pending,
                Decision::PickCards {player,options,..} if *player == who && options.contains(&id)) => "Command",
            // The engine's temporary planar cards live in Command, outside
            // the permanent list. Only expose this decision's actual options.
            mtg_engine::Zone::Command if matches!(&pending,
                Decision::PickCards {player,purpose:Purpose::PlanarTop|Purpose::PlanarBottom,options,..}
                    if *player == who && options.contains(&id)
                    && matches!(practice::modes_live::kind(g,id),Some("plane"|"phenomenon"))) => "Command",
            mtg_engine::Zone::Command if matches!(&pending,
                Decision::PickCards {source:Some(src),purpose:Purpose::ChooseCard,options,..}
                    if g.obj(*src).card.name=="Booster Tutor" && options.contains(&id)) => "Command",
            _=>return Err("未知选择区域".into())
        };
        Ok(card(g,ids,&g.card_view_for(id,who),zone))
    };
    let mut options=Vec::new();
    for c in &m.choices {
        let mut v=json!({"id":c.key,"label":c.label});
        match c.answer{
            Answer::Toggle(id)=>{
                if matches!(&pending, Decision::PickCards{options,..} if !options.contains(&id)) {
                    return Err("选牌范围已变化".into());
                }
                v["card"]=visible(id)?;
                v["selected"]=sel.cards.contains(&id).into();
                if m.kind=="OrderCards"{
                    if let Some(pos)=sel.cards.iter().position(|&x|x==id){v["order"]=(pos+1).into();}
                }
            }
            Answer::Arrange(id,_)=>v["card"]=visible(id)?,
            _=>{}
        }
        options.push(v);
    }
    // A resolving spell can move itself to public exile before asking for
    // further choices. Follow only that immediate, visible zone transition.
    let id=death_source(g,source).or_else(||g.obj(source).moved_to.filter(|&next|
        g.obj(next).zone==mtg_engine::Zone::Exile && g.knows(who,next)
    )).unwrap_or(source);
    let seat=who.0+1;
    let mut origin=if g.obj(id).zone==mtg_engine::Zone::Command && (g.is_commander(id) || matches!(pending, Decision::PickCards{purpose:Purpose::BlockPile,..})) {
        card(g,ids,&g.card_view_for(id,who),"Command")
    }else if practice::modes_live::source(g,id){
        mode_card(g,ids,id,who)
    }else if let Some(face) = practice::dungeon::marker(g, id) {
        face
    }else if g.obj(id).zone==mtg_engine::Zone::Command{
        return Err("无法识别的统帅区选择来源".into());
    }else if g.obj(id).zone==mtg_engine::Zone::Gone &&
        (resolving_battlefield_source(g, id)
         || matches!(g.obj(id).card.name.as_str(),"Razing Snidd" | "Marsh Crocodile" | "Glitch Interpreter" | "Acererak the Archlich" | "A-Acererak the Archlich")) {
        // An ability can outlive its source, e.g. a bounce in response.
        // Show its prior battlefield identity, never the new hand/library id.
        card(g,ids,&g.card_view_for(id,who),"Battlefield")
    }else{visible(id)?};
    if practice::split_bridge::split(g,source) {
        practice::split_bridge::preview(g,source,practice::split_bridge::choice_face(g,source),&mut origin);
    }
    let mut req=json!({"seat":seat,"playerSeat":seat,"message":m.message,"kind":m.kind,
        "sourceCardId":id.0+1,"sourceCard":origin,"options":options,
        "selectedCount":selected,"minCount":min,"maxCount":max,"remainingCount":min.saturating_sub(selected)});
    match pending{
        Decision::PickOptions { purpose: Purpose::ChooseDungeon, options, .. } => {
            req["kind"] = "InputSelectCardsFromList".into();
            req["selectionPurpose"] = "dungeon".into();
            let rows = req["options"].as_array_mut().ok_or("缺少地城选项")?;
            if rows.len() != options.len() { return Err("地城选项数量不符".into()); }
            for (row, opt) in rows.iter_mut().zip(&options) {
                let mtg_engine::decision::Opt::CardName(name) = opt else { return Err("无法识别的地城".into()) };
                row["card"] = practice::dungeon::option_face(name, who)?;
            }
        }
        Decision::PickOptions { purpose: Purpose::DungeonRoom, .. } => {
            req["selectionPurpose"] = "dungeonRoom".into();
        }
        Decision::PickCards{purpose:Purpose::Search,options,..} if options.iter().all(|&i|g.obj(i).zone==mtg_engine::Zone::Library)=>{
            req["selectionPurpose"]="librarySearch".into();
        }
        Decision::PickCards{purpose:Purpose::Dig,..}=>{
            req["previewCards"]=g.pending_looked().iter().map(|&i|visible(i)).collect::<Result<Vec<_>,_>>()?.into();
        }
        Decision::Arrange{..}=>{
            let mut previews=Vec::new();
            for (pile,zone) in sel.piles.iter().zip(["牌库顶",if m.kind=="Scry"{"牌库底"}else{"坟墓场"}]){
                for (pos,&i) in pile.iter().enumerate(){
                    let mut c=visible(i)?;
                    c["selection"]=format!("{zone} · {}",pos+1).into();
                    previews.push(c);
                }
            }
            req["previewCards"]=previews.into();
        }
        _=>{}
    }
    Ok(req)
}
