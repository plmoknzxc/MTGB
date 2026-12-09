use mtg_engine::scenario::default_answer;
use mtg_engine::{Action, CardDb, Decision, Game, ObjectId, PlayerId, Target, Zone};
use serde::Deserialize;

// IDs are physical MTGB printings. The same scripts are compiled by SA at startup.
pub struct Printing {
    pub number: &'static str,
    pub name: &'static str,
    pub zh: &'static str,
    pub script: &'static str,
}
macro_rules! printing {
    ($number:literal, $name:literal, $zh:literal, $path:literal) => {
        Printing {
            number: $number,
            name: $name,
            zh: $zh,
            script: include_str!(concat!("../cards/", $path, ".txt")),
        }
    };
}
pub const CARDS: &[Printing] = &[
    printing!("246", "Forest", "树林", "forest"),
    printing!("203", "Runeclaw Bear", "符爪熊", "runeclaw_bear"),
    printing!("172", "Centaur Courser", "半人骏马", "centaur_courser"),
    printing!("173", "Craw Wurm", "巨爪亚龙", "craw_wurm"),
    printing!("217", "Pithing Needle", "穿髓金针", "pithing_needle"),
    printing!("61", "Merfolk Looter", "掠夺人鱼", "merfolk_looter"),
    printing!("234", "Island", "海岛", "island"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    set_code: String,
    collector_number: String,
    count: usize,
}
#[derive(Deserialize)]
pub struct Deck {
    cards: Vec<Entry>,
}
pub fn start(decks: &[Deck], seed: u64, first: PlayerId) -> Result<Game, String> {
    if decks.len() != 2 || first.0 > 1 {
        return Err("需要两个席位".into());
    }
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let mut game = Game::new(2, seed);
    let mut needs_name_index = false;
    for (seat, deck) in decks.iter().enumerate() {
        let mut size = 0;
        for e in &deck.cards {
            if e.count == 0 || e.count > 250 - size {
                return Err("无效的练习牌组数量".into());
            }
            let p = CARDS
                .iter()
                .find(|p| e.set_code.trim() == "M10" && p.number == e.collector_number.trim())
                .ok_or("这张印刷尚未接入 SA 练习对局")?;
            let def = db.get(p.name)?;
            needs_name_index |= p.name == "Pithing Needle";
            for _ in 0..e.count {
                game.create_card(PlayerId(seat as u8), def.clone(), Zone::Library);
            }
            size += e.count;
        }
        if size < 7 {
            return Err("起手不足七张".into());
        }
    }
    if needs_name_index {
        let mut index = mtg_engine::interact::NameIndex::default();
        let headers = include_str!(env!("MTGB_SA_NAME_INDEX"));
        index
            .faces
            .extend(mtg_engine::interact::NameFacts::from_script(headers));
        game.set_name_index(std::sync::Arc::new(index));
    }
    game.start(first, 7);
    Ok(game)
}

pub fn printing(name: &str) -> &'static Printing {
    CARDS
        .iter()
        .find(|p| p.name == name)
        .expect("only registered practice cards can enter")
}
fn label(g: &Game, id: ObjectId) -> String {
    format!("{} #{}", printing(&g.obj(id).card.name).zh, id.0 + 1)
}

#[derive(Clone)]
pub enum Answer {
    BeginBottom,
    Attacker(ObjectId, Option<PlayerId>),
    Team(Vec<(ObjectId, PlayerId)>),
    Submit(Action),
    Toggle(ObjectId),
    Block(ObjectId, ObjectId),
    SetAmounts(Vec<i32>),
}
pub struct Choice {
    pub key: String,
    pub label: String,
    pub answer: Answer,
}
#[derive(Default)]
pub struct Selection {
    pub keeping: bool,
    pub attackers: Vec<(ObjectId, PlayerId)>,
    pub cards: Vec<ObjectId>,
    pub blocks: Vec<(ObjectId, ObjectId)>,
    pub amounts: Option<Vec<i32>>,
}
pub struct Menu {
    pub kind: &'static str,
    pub bottom: usize,
    pub message: String,
    pub choices: Vec<Choice>,
}
impl Menu {
    fn push(&mut self, key: impl Into<String>, label: impl Into<String>, answer: Answer) {
        self.choices.push(Choice {
            key: key.into(),
            label: label.into(),
            answer,
        });
    }
    fn card_choices(&mut self, g: &Game, options: &[ObjectId], sel: &Selection, max: usize) {
        for &id in options {
            let chosen = sel.cards.contains(&id);
            if chosen || sel.cards.len() < max {
                self.push(
                    format!("card:{}", id.0 + 1),
                    printing(&g.obj(id).card.name).zh,
                    Answer::Toggle(id),
                );
            }
        }
    }
}
pub fn menu(g: &Game, sel: &Selection) -> Result<Menu, String> {
    let mut m = Menu {
        kind: "",
        bottom: 0,
        message: String::new(),
        choices: vec![],
    };
    match g.pending() {
        Decision::Priority { player } => {
            m.kind = "InputPassPriority";
            for a in g.legal_actions(player) {
                let (key, text) = match &a {
                    Action::Pass => ("ok".into(), "让过".into()),
                    Action::PlayLand { card, .. } | Action::Cast { card, .. } => {
                        (format!("card:{}", card.0 + 1), label(g, *card))
                    }
                    Action::ActivateMana { source, .. } => {
                        (format!("card:{}", source.0 + 1), "产生法术力".into())
                    }
                    Action::Activate { source, .. } => {
                        (format!("card:{}", source.0 + 1), label(g, *source))
                    }
                    _ => return Err("练习牌组出现未映射的优先权动作".into()),
                };
                if !m.choices.iter().any(|c| c.key == key) {
                    m.push(key, text, Answer::Submit(a));
                }
            }
        }
        Decision::NameCard {
            player,
            source,
            filter,
            ..
        } => {
            m.kind = "dialog";
            m.message = "指定牌名".into();
            for (i, name) in g
                .fitting_names(filter.as_ref(), source.map(|s| (s, player)))
                .into_iter()
                .enumerate()
            {
                m.push(
                    format!("choice:{i}"),
                    name.clone(),
                    Answer::Submit(Action::NameCard { name }),
                );
            }
        }
        Decision::Mulligan { hand, bottom, .. } => {
            m.bottom = bottom;
            let keep = Answer::Submit(Action::Mulligan {
                keep: true,
                bottom: sel.cards.clone(),
            });
            if sel.keeping {
                m.kind = "InputLondonMulligan";
                for id in hand {
                    if sel.cards.contains(&id) || sel.cards.len() < bottom {
                        m.push(
                            format!("card:{}", id.0 + 1),
                            printing(&g.obj(id).card.name).zh,
                            Answer::Toggle(id),
                        );
                    }
                }
                m.push("ok", "OK", keep);
            } else {
                m.kind = "InputMulligan";
                m.push(
                    "keep",
                    "Keep",
                    if bottom == 0 {
                        keep
                    } else {
                        Answer::BeginBottom
                    },
                );
                if bottom < hand.len() {
                    m.push(
                        "again",
                        "Mulligan",
                        Answer::Submit(Action::Mulligan {
                            keep: false,
                            bottom: vec![],
                        }),
                    );
                }
            }
        }
        Decision::DeclareAttackers {
            candidates,
            defenders,
            ..
        } => {
            m.kind = "InputAttack";
            let mut opponents = vec![];
            for defender in defenders {
                match defender {
                    Target::Player(p) => opponents.push(p),
                    _ => return Err("练习牌组出现尚未接入的攻击对象".into()),
                }
            }
            for &id in &candidates {
                let n = id.0 + 1;
                for &p in &opponents {
                    m.push(
                        format!("attack:{n}:player:{}", p.0 + 1),
                        "攻击",
                        Answer::Attacker(id, Some(p)),
                    );
                }
                if sel.attackers.iter().any(|(a, _)| *a == id) {
                    m.push(
                        format!("attack-remove:{n}"),
                        "取消攻击",
                        Answer::Attacker(id, None),
                    );
                }
            }
            if let [p] = opponents.as_slice() {
                if !candidates.is_empty() {
                    m.push(
                        "attack-all",
                        "全部攻击",
                        Answer::Team(candidates.iter().map(|&a| (a, *p)).collect()),
                    );
                }
            }
            if !sel.attackers.is_empty() {
                m.push("reset-attacks", "全部取消", Answer::Team(vec![]));
            }
            m.push(
                "ok",
                "OK",
                Answer::Submit(Action::DeclareAttackers {
                    attackers: sel
                        .attackers
                        .iter()
                        .map(|&(a, p)| (a, Target::Player(p)))
                        .collect(),
                }),
            );
        }
        Decision::DeclareBlockers {
            candidates,
            attackers,
            ..
        } => {
            m.kind = "InputBlock";
            for b in candidates {
                for &a in &attackers {
                    if g.can_block(b, a) {
                        m.push(
                            format!("block:{}:{}", b.0 + 1, a.0 + 1),
                            "阻挡",
                            Answer::Block(b, a),
                        );
                    }
                }
            }
            for &(b, a) in &sel.blocks {
                m.push(
                    format!("block-remove:{}", b.0 + 1),
                    "取消阻挡",
                    Answer::Block(b, a),
                );
            }
            m.push(
                "ok",
                if sel.blocks.is_empty() {
                    "不阻挡"
                } else {
                    "确认阻挡"
                },
                Answer::Submit(Action::DeclareBlockers {
                    blocks: sel.blocks.clone(),
                }),
            );
        }
        Decision::PickCards {
            options,
            min,
            max,
            purpose,
            ..
        } => {
            m.kind = "InputSelectCardsFromList";
            m.message = match purpose {
                mtg_engine::decision::Purpose::CleanupDiscard
                | mtg_engine::decision::Purpose::Discard => format!("Discard {min} card(s)"),
                _ => format!("选择 {min} 至 {max} 张牌"),
            };
            m.card_choices(g, &options, sel, max);
            if sel.cards.len() >= min {
                m.push(
                    "ok",
                    "确认选择",
                    Answer::Submit(Action::PickCards {
                        cards: sel.cards.clone(),
                    }),
                );
            }
        }
        Decision::Allocate {
            spec, suggested, ..
        } => {
            let amounts = sel.amounts.as_ref().unwrap_or(&suggested);
            m.kind = "AssignAmount";
            m.push(
                "reset-amount",
                "重置",
                Answer::SetAmounts(suggested.clone()),
            );
            for (i, target) in spec.targets.iter().enumerate() {
                let name = match target {
                    Target::Object(id) => label(g, *id),
                    Target::Player(p) => format!("席位 {}", p.0 + 1),
                };
                for (delta, symbol) in [(-1, "−"), (1, "+")] {
                    let mut updated = amounts.clone();
                    updated[i] += delta;
                    if updated[i] >= spec.min_each && updated.iter().sum::<i32>() <= spec.total {
                        m.push(
                            format!("amount-{}:{i}", if delta > 0 { "add" } else { "sub" }),
                            format!("{name}　{} {symbol}", amounts[i]),
                            Answer::SetAmounts(updated),
                        );
                    }
                }
            }
            if spec.validate(amounts).is_ok() {
                m.push(
                    "confirm-amount",
                    "确认分配",
                    Answer::Submit(Action::Allocate {
                        amounts: amounts.clone(),
                    }),
                );
            }
        }
        other => return Err(format!("尚未接入的练习决策 {other:?}")),
    }
    Ok(m)
}

pub fn bot(g: &Game, who: PlayerId) -> Action {
    match g.pending() {
        Decision::NameCard { source, filter, .. } => {
            // Choose a visible opposing source whose nonmana ability the Needle can stop.
            for id in &g.battlefield {
                let object = g.obj(*id);
                let visible = g.card_view(*id);
                let name = &visible.name;
                if visible.controller != who
                    && !visible.face_down
                    && !object.def.activated.is_empty()
                    && g.name_fits(filter.as_ref(), name, source.map(|s| (s, who)))
                {
                    return Action::NameCard { name: name.clone() };
                }
            }
            default_answer(g).expect("bot has a naming decision").1
        }
        Decision::Priority { .. } => {
            let actions = g.legal_actions(who);
            actions
                .iter()
                .find(|a| matches!(a, Action::PlayLand { .. } | Action::Cast { .. }))
                .or_else(|| {
                    actions.iter().find(|a| {
                        matches!(a, Action::Activate { source, .. }
                    if g.obj(*source).card.name=="Merfolk Looter" && g.player(who).library.len()>1)
                    })
                })
                .cloned()
                .unwrap_or(Action::Pass)
        }
        Decision::DeclareAttackers { candidates, .. } => Action::DeclareAttackers {
            attackers: candidates
                .into_iter()
                .map(|c| (c, Target::Player(PlayerId(1 - who.0))))
                .collect(),
        },
        Decision::DeclareBlockers {
            candidates,
            attackers,
            ..
        } => {
            let mut blocks = vec![];
            for b in candidates {
                if let Some(&a) = attackers
                    .iter()
                    .find(|&&a| g.can_block(b, a) && !blocks.iter().any(|&(_, x)| x == a))
                {
                    blocks.push((b, a));
                }
            }
            Action::DeclareBlockers { blocks }
        }
        _ => default_answer(g).expect("bot has a pending decision").1,
    }
}
