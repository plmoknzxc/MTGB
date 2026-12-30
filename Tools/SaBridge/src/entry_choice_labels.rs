//! Choices reached while resolving a script. SVar names are kept next to
//! their Chinese text so tests can compare the order to the installed script.
use super::*;
use mtg_engine::card::{effects::flow::FlowEffect, Effect};

struct Prompt {
    text: &'static str,
    options: &'static [(&'static str, &'static str)],
}

macro_rules! ask {
    ($text:literal, $($key:ident => $label:literal),+ $(,)?) => {
        Prompt { text: $text, options: &[$((stringify!($key), $label)),+] }
    };
}

fn fixed(name: &str) -> Option<Prompt> {
    Some(match name {
        "A-Master of Winds" => ask!("选择本回合的基础力量和防御力。", DB51 => "5/1", DB15 => "1/5"),
        "Angelic Skirmisher" => ask!("选择你操控的生物本回合获得的异能。",
            DBFirst => "先攻", DBVig => "警戒", DBLife => "系命"),
        "Argivian Avenger" => ask!("选择此生物本回合获得的异能。",
            DBFly => "飞行", DBVig => "警戒", DBDeath => "死触", DBHaste => "敏捷"),
        "Bane, Lord of Darkness" => ask!("若不让班恩的操控者抓牌，该牌手可以从手上将一张防御力不大于死去生物的生物牌放进战场。",
            DBDraw => "让班恩的操控者抓一张牌", DBPut => "改为允许该牌手放入生物"),
        "Champions of Tyr" => ask!("选择该生物进场时带有的指示物。",
            DBP1 => "+1/+1指示物", DBFly => "飞行指示物", DBLife => "系命指示物"),
        "Chandra, Spark Hunter" => ask!("选择一种方式。若如此作，抓一张牌。",
            DBSacDraw => "牺牲一个神器", DBDiscDraw => "弃一张牌"),
        "Contract Hero" => ask!("你可以牺牲一个神器或弃一张牌，使此生物本回合得+2/+0。",
            DBSac => "牺牲一个神器", DBDiscard => "弃一张牌", DBDecline => "都不做"),
        "Cosima, God of the Voyage" => ask!("若将寇西玛移回战场，每个远行指示物可让它带一个+1/+1指示物进场，并让你抓一张牌。",
            DBPutVoyage => "放置一个远行指示物", DBReturn => "移回战场并抓牌"),
        "Crucias, Titan of the Waves" => ask!("选择要取出的牌与所弃之牌的法术力值关系。",
            DBAmbitious => "雄心勃勃 · 较大", DBExpedient => "权宜之计 · 较小"),
        "Dakra Mystic" => ask!("如何处理展示的牌？",
            DBPut => "将各牌置入其拥有者的坟墓场", DBDraw => "每位牌手各抓一张牌"),
        "Dismantle" => ask!("选择放在你操控的神器上的指示物。",
            DBP1P1 => "+1/+1指示物", DBCharge => "充电指示物"),
        "Disorienting Choice" => ask!("是否放逐该永久物？每有一个所选永久物留在战场，咒语的操控者便可多搜寻一张地牌。",
            DBExile => "放逐该永久物", DBKeep => "不放逐"),
        "Elspeth Resplendent" => ask!("除+1/+1指示物外，再选择一个指示物。",
            DBFly => "飞行指示物", DBFirst => "先攻指示物", DBLife => "系命指示物", DBVig => "警戒指示物"),
        "Emberwilde Djinn" => ask!("选择如何支付以获得此生物的操控权。",
            DBMana => "支付{R}{R}", DBLife => "支付2点生命"),
        "Enchanter's Bane" => ask!("若不牺牲该结界，它会对你造成等同于其法术力值的伤害。",
            DBSac => "牺牲该结界", DBDmg => "承受伤害"),
        "Erosion" => ask!("选择如何支付以免所结附的地被消灭。",
            DBPayMana => "支付{1}", DBPayLife => "支付1点生命"),
        "Errant Minion" => ask!("选择支付多少法术力来防止伤害。",
            DBPay0 => "不支付，受到2点伤害", DBPay1 => "支付{1}，防止1点伤害", DBPay2 => "支付{2}，防止2点伤害"),
        "Ether Well" => ask!("将该生物置于其拥有者的牌库何处？", DBTop => "牌库顶", DBBottom => "牌库底"),
        "Faces of the Past" => ask!("选择如何处理与死去生物有共通生物类别的所有生物。",
            DBTap => "全部横置", DBUntap => "全部重置"),
        "Fatespinner" => ask!("选择本回合要略过的每个步骤或阶段。",
            DBDraw => "抓牌步骤", DBMain => "行动阶段", DBCombat => "战斗阶段"),
        "Forsaken Crossroads" => ask!("选择此地进场时的效果。", DBScry => "占卜1", DBUntap => "重置此地"),
        "Inspirit, Flagship Vessel" => ask!("选择放在目标神器上的指示物。",
            DBP1 => "一个+1/+1指示物", DBCharge => "两个充电指示物"),
        "Isu the Abominable" => ask!("选择支付哪种法术力以放置一个+1/+1指示物。",
            DBPayG => "支付{G}", DBPayW => "支付{W}", DBPayU => "支付{U}"),
        "Jhoira's Timebug" => ask!("选择如何调整目标上的时间指示物。",
            DBRemove => "移去一个时间指示物", DBAdd => "增加一个时间指示物"),
        "Jodah's Avenger" => ask!("选择此生物本回合获得的异能。",
            DBDouble => "连击", DBProt => "反红保护", DBVig => "警戒", DBShadow => "次元幽影"),
        "Liar's Pendulum" => ask!("猜测该牌手的手上是否有该名称的牌。",
            DBYes => "有", DBNo => "没有"),
        "Lim-Dûl's Hex" => ask!("你可以支付{B}或{3}，否则此结界对你造成1点伤害。",
            DBPayB => "支付{B}", DBPay3 => "支付{3}", DBDmg => "受到1点伤害"),
        "Linvala, Shield of Sea Gate" => ask!("选择你操控的生物本回合获得的异能。",
            DBHex => "辟邪", DBInd => "不灭"),
        "Master of Ceremonies" => ask!("你和此生物的操控者都将获得你所选的奖励。",
            DBMoney => "金钱 · 派出一个珍宝", DBFriends => "朋友 · 派出一个1/1市民", DBSecrets => "秘密 · 抓一张牌"),
        "Master of Predicaments" => ask!("猜测所选牌的法术力值。", DBGT4 => "大于4", DBLE4 => "不大于4"),
        "Master of Winds" => ask!("选择本回合的基础力量和防御力。", DB41 => "4/1", DB14 => "1/4"),
        "Merciful Mandate" => ask!("是否结束战斗阶段？", DBEndCombat => "结束战斗阶段", DBKeep => "继续战斗"),
        "Nimble Hobbit" => ask!("选择如何支付以横置目标由对手操控的生物。",
            DBSac => "牺牲一个食品", DBPay => "支付{2}{W}"),
        "Norn's Fetchling" => ask!("选择如何获得一张牌。",
            DBConjure => "将一张平原幻变进手上", DBSeek => "取出一张非地牌"),
        "Oath of Scholars" => ask!("是否弃掉手牌并抓三张牌？", DBDo => "弃掉手牌并抓三张牌", DBSkip => "不执行"),
        "Owen Grady, Raptor Trainer" => ask!("选择放在目标恐龙上的指示物。",
            DBMenace => "威慑指示物", DBTrample => "践踏指示物", DBReach => "延势指示物", DBHaste => "敏捷指示物"),
        "Palantír of Orthanc" => ask!("是否让该神器的操控者抓一张牌？若否，该牌手磨等同于感化指示物数量的牌，你失去等同于这些牌法术力值总和的生命。",
            DBDraw => "让该神器的操控者抓一张牌", DBMill => "让该神器的操控者磨牌，你失去生命"),
        "Pavel Chekov, First Posting" => ask!("选择要从牌库顶开始展示并置于手上的牌的种类。",
            DigLand => "地牌", DigNonland => "非地牌"),
        "Pemmin's Aura" => ask!("选择所结附的生物本回合的力量和防御力调整。", DBUp => "+1/-1", DBDown => "-1/+1"),
        "Polygraph Orb" => ask!("选择你要执行的效果。",
            DBLose3 => "失去3点生命", DBDisc => "弃一张牌", DBSac => "牺牲一个生物"),
        "Reluctant Role Model" => ask!("选择要放置的指示物。",
            DBFly => "飞行指示物", DBLife => "系命指示物", DBP1 => "+1/+1指示物"),
        "Silverquill Pledgemage" => ask!("选择此生物本回合获得的异能。", DBFly => "飞行", DBLife => "系命"),
        "Slicer, Hired Muscle" => ask!("是否让该牌手获得此生物的操控权直到回合结束？",
            DBGive => "移交操控权", DBConvert => "改为转换此生物"),
        "Smogbelcher Chariot" => ask!("选择本回合搭载此载具的目标生物永久获得的异能。",
            DBMenace => "威慑", DBDeathtouch => "死触", DBLifelink => "系命"),
        "Starseer Mentor" | "Tergrid, God of Fright" => ask!("除非牺牲一个非地永久物或弃一张牌，否则你失去3点生命。",
            DBLose => "失去3点生命", DBSac => "牺牲一个非地永久物", DBDiscard => "弃一张牌"),
        "Synth Eradicator" => ask!("选择获得能量，或在本回合使用放逐的牌。",
            DBEnergy => "获得2个能量指示物", DBPlay => "本回合可以使用此张放逐的牌"),
        "Teferi's Realm" => ask!("所选类别的所有非衍生物永久物跃离。",
            DBArt => "神器", DBCre => "生物", DBLand => "地", DBEnc => "非灵气结界"),
        "Thanos, the Mad Titan" => ask!("消灭法术力值为所选种数的所有其他生物。", DBOdd => "奇数", DBEven => "偶数"),
        "The Seventh Doctor" => ask!("猜测所选牌的法术力值是否大于第七任博士的操控者所操控的神器数量。",
            DBGreater => "大于神器数量", DBNotGreater => "不大于神器数量"),
        "Thrull Wizard" => ask!("除非支付{B}或{3}，否则反击该咒语。",
            DBPayB => "支付{B}", DBPay3 => "支付{3}", DBCounter => "让该咒语被反击"),
        "Twins of Discord" => ask!("选择奇数或偶数以限制阻挡。", DBOdd => "奇数", DBEven => "偶数"),
        "Urza's Avenger" => ask!("选择此生物本回合获得的异能。",
            DBBand => "结合", DBFly => "飞行", DBFS => "先攻", DBTramp => "践踏"),
        "Varchild's War-Riders" => ask!("每个岁月指示物需让一位对手派出一个1/1红色幸存者，否则牺牲此生物。",
            DBCreate => "让对手派出幸存者", DBSac => "牺牲此生物"),
        "Vivien, Monsters' Advocate" => ask!("选择野兽衍生物的指示物。",
            DBVig => "警戒指示物", DBReach => "延势指示物", DBTramp => "践踏指示物"),
        "Walking Sponge" => ask!("选择目标生物本回合失去的异能。", DBFly => "飞行", DBFirst => "先攻", DBTrample => "践踏"),
        "Worms of the Earth" => ask!("是否牺牲两个地或承受5点伤害以消灭此结界？",
            DBSac2 => "牺牲两个地", DBDmg5 => "受到5点伤害", DBDecline => "不执行"),
        "Zagorka, Mother of Sanctum" => ask!("若你是对手且派出圣所，你在下个回合不能攻击该生物的操控者。",
            DBToken => "派出一个已横置的圣所", DBSkip => "不派出"),
        "Zur's Weirding" => ask!("是否支付2点生命，将该牌置入其拥有者的坟墓场？", DBMill => "支付2点生命", DBPass => "不支付"),
        "Éowyn, Lady of Rohan" => ask!("选择目标生物本回合获得的异能。", DBFS => "先攻", DBVig => "警戒"),
        _ => return None,
    })
}

fn davriel(offer: bool) -> Prompt {
    if offer {
        ask!("接受一项达夫黎的提议。",
            DBOffer1 => "抓三张牌",
            DBOffer2 => "将一张庄园守卫幻变进手上",
            DBOffer3 => "从坟墓场随机将两张生物牌移回手上，它们永久得+1/+1",
            DBOffer4 => "从坟墓场法术力值最高的生物牌中随机将一张移回战场",
            DBOffer5 => "获得徽记 · 你操控的生物得+2/+0",
            DBOffer6 => "获得徽记 · 你施放的咒语减少{B}来施放",
            DBOffer7 => "获得徽记 · 你操控的达夫黎鹏洛客获得「+2：抓一张牌」",
            DBOffer8 => "获得徽记 · 每当你抓一张牌，获得2点生命")
    } else {
        ask!("接受一项达夫黎的条件。",
            DBCond1 => "失去6点生命",
            DBCond2 => "放逐两张手牌，每少放逐一张，每位对手各抓一张牌",
            DBCond3 => "牺牲两个永久物",
            DBCond4 => "你未操控的每个生物永久得+1/+1",
            DBCond5 => "获得徽记 · 你操控的生物得-1/-0",
            DBCond6 => "获得徽记 · 你施放的咒语增加{B}来施放",
            DBCond7 => "获得徽记 · 每当你抓一张牌，放逐牌库顶两张牌",
            DBCond8 => "获得徽记 · 每次维持开始时，你每操控一个生物便失去1点生命")
    }
}

fn gollum(land: Option<bool>) -> Prompt {
    match land {
        None => ask!("选择一种牌，让防御牌手猜测牌库顶牌是否符合。", DBChooseLand => "地牌", DBChooseNonland => "非地牌"),
        Some(true) => ask!("咕噜的操控者选择了地牌。猜测其牌库顶牌是否为地牌。", DBLandYes => "是地牌", DBLandNo => "不是地牌"),
        Some(false) => ask!("咕噜的操控者选择了非地牌。猜测其牌库顶牌是否为非地牌。", DBNonlandYes => "是非地牌", DBNonlandNo => "不是非地牌"),
    }
}

// Both rounds have the same source, purpose and option count. Look at the
// resolving choice itself. A replay or reconnect needs no local stage flag.
fn staged(g: &Game, id: ObjectId, name: &str) -> Option<Prompt> {
    let r = g.resolving.as_ref().filter(|r| r.item.source == id)?;
    let nodes = &r.item.ability.as_ref()?.nodes;
    let Effect::Flow(flow) = &nodes.get(r.next)?.effect else { return None };
    let FlowEffect::ChoiceFor { choices, .. } = flow.as_ref() else { return None };
    let first = &choices.first()?.first()?.effect;
    match name {
        "Davriel, Soul Broker" => match first {
            Effect::Draw { .. } => Some(davriel(true)),
            Effect::LoseLife { .. } => Some(davriel(false)),
            _ => None,
        },
        "Gollum, Scheming Guide" => {
            if matches!(first, Effect::Flow(f) if matches!(f.as_ref(), FlowEffect::GenericChoice { .. })) {
                return Some(gollum(None));
            }
            // The first ChoiceFor still contains both possible questions.
            // Compare the nested effects, never read or expose the library.
            for node in nodes[..r.next].iter().rev() {
                let Effect::Flow(prev) = &node.effect else { continue };
                let FlowEffect::ChoiceFor { choices: kinds, .. } = prev.as_ref() else { continue };
                for (i, kind) in kinds.iter().enumerate() {
                    let Effect::Flow(f) = &kind.first()?.effect else { continue };
                    if matches!(f.as_ref(), FlowEffect::GenericChoice { choices: inner, .. } if inner == choices) {
                        return Some(gollum(Some(i == 0)));
                    }
                }
            }
            None
        }
        _ => None,
    }
}

pub(super) fn fill(g: &Game, id: ObjectId, m: &mut Menu) -> Result<bool, String> {
    let name = g.obj(id).card.name.as_str();
    let spec = match name {
        "Gollum, Scheming Guide" | "Davriel, Soul Broker" =>
            staged(g, id, name).ok_or("无法识别当前选择阶段")?,
        _ => match fixed(name) {
            Some(spec) => spec,
            None => return Ok(false),
        }
    };
    let Decision::PickOptions { options, .. } = g.pending() else { return Ok(false) };
    m.kind = "dialog";
    m.message = spec.text.into();
    for (i, option) in options.iter().enumerate() {
        // Davriel offers a random ordered subset. The mode identifies the
        // printed option, while SA accepts its position in the current list.
        let Opt::Mode(mode) = option else { return Err("无法识别效果选项".into()) };
        let (_, label) = spec.options.get(*mode).ok_or("无效的效果选项")?;
        m.push(format!("choice:{i}"), *label, Answer::Submit(Action::PickOptions { picks: vec![i] }));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtg_engine::scenario;
    use serde_json::json;

    // Inspect the whole script, including the back face (e.g. Tergrid).
    // NumRandomChoices is a player decision; AtRandom bypasses the menu.
    #[test]
    fn choice_keys_follow_installed_scripts() {
        let mut covered = 0;
        for p in CARDS {
            let entries = match p.name {
                "Gollum, Scheming Guide" => vec![gollum(None), gollum(Some(true)), gollum(Some(false))],
                "Davriel, Soul Broker" => vec![davriel(true), davriel(false)],
                name => match fixed(name) {
                    Some(spec) => vec![spec],
                    None => continue,
                }
            };
            assert_eq!(p.chain.as_ref().unwrap().event, "play_entry", "{}", p.name);
            let choices: Vec<_> = p.script.lines()
                .filter(|line| line.contains("$ GenericChoice") && !line.contains("AtRandom$"))
                .map(|line| line.split('|').find_map(|field| field.trim().strip_prefix("Choices$ ")).unwrap())
                .collect();
            assert_eq!(entries.len(), choices.len(), "{}", p.name);
            for (spec, expected) in entries.iter().zip(choices) {
                let keys = spec.options.iter().map(|&(key, _)| key).collect::<Vec<_>>().join(",");
                assert_eq!(keys, expected, "{}", p.name);
                let mut seen = std::collections::BTreeSet::new();
                for &(key, text) in spec.options {
                    assert!(p.script.contains(&format!("SVar:{key}:")), "{} {key}", p.name);
                    assert!(!text.is_empty() && seen.insert(text), "{} {key}", p.name);
                }
            }
            covered += 1;
        }
        assert_eq!(covered, 62);
    }

    // Exercise the original label dispatcher as well. This catches a new
    // script even when no one adds it to fixed() or to a fixture list.
    #[test]
    fn every_player_selected_entry_mode_has_a_label() {
        let mut db = catalog_db(&[]);
        let mut g = fixture(&mut db, "Forest", 2);
        let mut covered = 0;
        for p in CARDS {
            if !p.chain.as_ref().is_some_and(|c| c.event == "play_entry")
                || !p.script.contains("$ GenericChoice") { continue; }
            let mut old_source = None;
            let mut count = 0;
            for line in p.script.lines().filter(|l| l.contains("$ GenericChoice") && !l.contains("AtRandom$")) {
                let entries = line.split('|').find_map(|f| f.trim().strip_prefix("Choices$ "))
                    .unwrap_or_else(|| panic!("{} missing choices in {line}", p.name));
                let prompt = match p.name {
                    "Davriel, Soul Broker" => Some(davriel(count == 0)),
                    "Gollum, Scheming Guide" => Some(gollum([None, Some(true), Some(false)][count])),
                    name => fixed(name),
                };
                let mut seen = std::collections::BTreeSet::new();
                for (i, key) in entries.split(',').enumerate() {
                    let text = if let Some(ref spec) = prompt {
                        let (actual, label) = spec.options[i];
                        assert_eq!(key.trim(), actual, "{} mode {i}", p.name);
                        label.to_owned()
                    } else {
                        let id = *old_source.get_or_insert_with(|| {
                            g.create_card(PlayerId(0), db.get(p.name).unwrap(), Zone::Hand)
                        });
                        super::super::label(&g, id, Purpose::ChooseEffect, &Opt::Mode(i), PlayerId(0))
                            .unwrap_or_else(|err| panic!("{} mode {i} ({key}): {err}", p.name))
                    };
                    assert!(!text.trim().is_empty() && seen.insert(text), "{} mode {i}", p.name);
                }
                count += 1;
            }
            if count > 0 { covered += 1; }
        }
        assert!(covered >= 151, "only {covered} cards checked");
    }

    fn fixture(db: &mut mtg_engine::CardDb, name: &str, seats: usize) -> Game {
        let mut players = vec![json!({"life":20, "library":vec!["Runeclaw Bear"; 10]}); seats];
        players[0]["battlefield"] = json!([name]);
        let sc = serde_json::from_value(json!({
            "name":"choice", "players":players, "start":{"turn":5,"active":0,"phase":"main1"}
        })).unwrap();
        scenario::build(db, &sc).unwrap()
    }

    fn next_choice(g: &mut Game, attacker: Option<ObjectId>) {
        for _ in 0..100 {
            if matches!(g.pending(), Decision::PickOptions { purpose: Purpose::ChooseEffect, .. }) {
                return;
            }
            if let (Some(id), Decision::DeclareAttackers { .. }) = (attacker, g.pending()) {
                let attack = Action::DeclareAttackers { attackers: vec![(id, Target::Player(PlayerId(1)))] };
                g.submit(PlayerId(0), attack).unwrap();
            } else {
                let (seat, action) = scenario::default_answer(g).unwrap();
                g.submit(seat, action).unwrap();
            }
        }
        panic!("missing effect choice");
    }

    // Verify the real menu and submit its actual answers. In particular a
    // sampled slot 0 may correspond to Davriel's printed offer 2, 5 or 6.
    fn answers(g: &Game, spec: Prompt, chooser: PlayerId) -> Vec<Game> {
        let Decision::PickOptions { player, options, .. } = g.pending() else { panic!() };
        assert_eq!(player, chooser);
        let m = menu(g, &Selection::default(), false).unwrap();
        assert_eq!(m.message, spec.text);
        assert_eq!(m.choices.len(), options.len());
        m.choices.into_iter().zip(options).enumerate().map(|(i,(choice, mode))| {
            let Opt::Mode(index) = mode else { panic!() };
            assert_eq!(choice.label, spec.options[index].1);
            assert_eq!(choice.key, format!("choice:{i}"));
            let Answer::Submit(answer) = choice.answer else { panic!() };
            assert!(matches!(&answer, Action::PickOptions { picks } if picks == &[i]));
            let mut branch = g.clone();
            branch.submit(player, answer).unwrap();
            branch
        }).collect()
    }

    #[test]
    fn attack_and_opponent_choice_menus_resolve() {
        let mut db = catalog_db(&[]);
        let a = PlayerId(0);
        for seats in [2, 4] {
            for name in ["Synth Eradicator", "Palantír of Orthanc"] {
                let mut g = fixture(&mut db, name, seats);
                let attack = name == "Synth Eradicator";
                let id = g.battlefield[0];
                next_choice(&mut g, attack.then_some(id));
                let who = g.pending().player().unwrap();
                assert_eq!(who == a, attack);
                let branches = answers(&g, fixed(name).unwrap(), who);
                assert_eq!(branches.len(), 2);
                for (i, mut b) in branches.into_iter().enumerate() {
                    for _ in 0..64 {
                        if b.stack.is_empty() && matches!(b.pending(), Decision::Priority { .. }) { break; }
                        let (seat, action) = scenario::default_answer(&b).unwrap();
                        b.submit(seat, action).unwrap();
                    }
                    assert!(b.stack.is_empty() && matches!(b.pending(), Decision::Priority { .. }));
                    if attack {
                        let energy = mtg_engine::card::CounterKind::Named("ENERGY".into());
                        assert_eq!(b.player_counter(a, &energy), if i == 0 { 2 } else { 0 });
                        assert_eq!(b.player(a).exile.len(), 1);
                    } else {
                        assert_eq!(b.player(a).hand.len(), 1 - i);
                        assert_eq!(b.player(a).graveyard.len(), i);
                        for j in 0..seats {
                            let seat = PlayerId(j as _);
                            assert_eq!(b.player(seat).life, if seat == who && i == 1 { 18 } else { 20 });
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn staged_menus_follow_the_current_effect() {
        let mut db = catalog_db(&[]);
        let a = PlayerId(0);
        let mut g = fixture(&mut db, "Gollum, Scheming Guide", 2);
        let id = g.battlefield[0];
        next_choice(&mut g, Some(id));
        for (i, mut branch) in answers(&g, gollum(None), a).into_iter().enumerate() {
            next_choice(&mut branch, None);
            assert_eq!(answers(&branch, gollum(Some(i == 0)), PlayerId(1)).len(), 2);
        }

        let mut g = fixture(&mut db, "Davriel, Soul Broker", 2);
        let minus_two = g.legal_actions_of_card(a, g.battlefield[0]).into_iter()
            .find(|action| matches!(action, Action::Activate { index: 1, .. })).unwrap();
        g.submit(a, minus_two).unwrap();
        next_choice(&mut g, None);
        let offers = answers(&g, davriel(true), a);
        assert_eq!(offers.len(), 3);
        for mut branch in offers {
            next_choice(&mut branch, None);
            assert_eq!(answers(&branch, davriel(false), a).len(), 3);
        }
    }
}
