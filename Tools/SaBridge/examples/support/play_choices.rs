//! Optional follow-up phase of play_batch. Never synthesise a client response on replay.
use super::*;
use mtg_engine::Target;

pub fn setup(g: &mut Game, r: &mut stock::Game, row: &Value) {
    let seq = row["seq"].as_u64().unwrap();
    match row["setup"].as_str() {
        Some("tapped") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&i| g.obj(i).card.name == "Runeclaw Bear")
                .unwrap();
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            std::sync::Arc::make_mut(&mut r.objects[id.0 as usize]).tapped = true;
        }
        Some(which @ ("spell" | "death")) => {
            let targets = if which == "death" {
                let name = if seq == 213 {
                    "Storm Crow"
                } else {
                    "Runeclaw Bear"
                };
                let id = *g
                    .battlefield
                    .iter()
                    .find(|&&i| g.obj(i).card.name == name)
                    .unwrap();
                vec![Target::Object(id)]
            } else {
                vec![]
            };
            advance(g, r, B, Action::cast(g.player(B).hand[0], targets));
            advance(g, r, B, Action::Pass);
            if which == "death" {
                advance(g, r, A, Action::Pass);
                advance(g, r, B, Action::Pass);
            }
        }
        Some("attack") => {
            let p = g.active;
            let them = if p == A { B } else { A };
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Swab Goblin")
                .unwrap();
            for _ in 0..12 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                advance(g, r, g.pending().player().unwrap(), Action::Pass);
            }
            advance(
                g,
                r,
                p,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(them))],
                },
            );
            if p == B {
                advance(g, r, B, Action::Pass);
            }
        }
        None => (),
        _ => panic!("unknown fixture"),
    }
    assert_eq!(g.pending().player(), Some(A), "priority setup");
}

// Focused postconditions for the frozen entry fixtures. Branch probes only mutate clones.
pub fn verify(g: &Game, row: &Value, stack_after_trigger: Option<usize>) {
    let seq = row["seq"].as_u64().unwrap();
    let name = |id| g.obj(id).card.name.as_str();
    let find = |title: &str| *g.battlefield.iter().find(|&&i| name(i) == title).unwrap();
    match seq {
        9 => assert!(
            g.player(B).exile.iter().any(|&id| name(id) == "Holy Day"),
            "not exiled"
        ),
        28 => assert!(
            g.player(B)
                .library
                .iter()
                .any(|&id| name(id) == "Storm Crow"),
            "not shuffled in"
        ),
        44 => {
            let tower = find("Command Tower");
            let mut copy = g.clone();
            for _ in 0..36 {
                if copy.stack.iter().any(|t| t.source == tower) {
                    return;
                }
                let p = copy.pending().player().unwrap();
                let action = match copy.pending() {
                    Decision::Priority { .. } => Action::Pass,
                    Decision::DeclareAttackers { .. } => {
                        Action::DeclareAttackers { attackers: vec![] }
                    }
                    _ => practice::bot(&copy, p),
                };
                copy.submit(p, action).unwrap();
            }
            panic!("no upkeep trigger");
        }
        109 | 333 | 350 => assert_eq!(stack_after_trigger, Some(0), "spell survived counter"),
        131 => assert_eq!(stack_after_trigger, Some(2), "no spell copy"),
        339 => {
            let id = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&i| name(i) == "Shock")
                .unwrap();
            let mut copy = g.clone();
            let land = find("Mountain");
            std::sync::Arc::make_mut(&mut copy.objects[land.0 as usize]).tapped = false;
            let mut action = Action::cast(id, vec![Target::Player(B)]);
            if let Action::Cast { choices, .. } = &mut action {
                choices.flashback = true;
            }
            copy.submit(A, action).expect("flashback rejected");
        }
        363 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| name(id) == "Bone Saw" && g.obj(id).controller == A)
                .unwrap();
            assert!(
                g.legal_actions_of_card(A, id)
                    .iter()
                    .any(|a| matches!(a, Action::Activate { .. })),
                "missing ability"
            );
        }
        456 => {
            let goblin = find("Swab Goblin");
            assert!(!g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .iter()
                .any(|&(id, _)| id == goblin));
        }
        463 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| name(id) == "Bone Saw" && g.obj(id).controller == A)
                .unwrap();
            assert!(
                g.obj(id).attached_to.is_none(),
                "optional target was declined"
            );
        }
        _ => {}
    }
}

pub struct Trace<'a> {
    pub actions: Vec<Value>,
    pub interactive: bool,
    pub cast_key: Value,
    pub assisted: Vec<String>,
    pub receipts: Option<&'a Value>,
    pub sequence: u64,
}
impl Trace<'_> {
    fn push(&mut self, mut projection: Value, kind: &str) -> usize {
        let index = projection["index"].as_u64().expect("no index") as usize;
        let n = self.sequence * 100 + self.actions.len() as u64;
        projection["view"]["request"]["requestId"] = json!(n);
        projection["operation"] = json!(kind);
        if let Some(receipts) = self.receipts {
            let actual = receipts[self.actions.len()]
                .as_u64()
                .expect("missing Unity response") as usize;
            assert_eq!(actual, index, "Unity submitted different option");
            self.actions.push(json!(actual));
            actual
        } else {
            self.actions.push(projection);
            index
        }
    }

    pub fn hand(&mut self, g: &Game, row: &Value) -> usize {
        self.push(project(g, row), "cast")
    }

    // The planner runs only when producing the UI fixtures. During replay the
    // next callback index alone chooses the action from the newly rebuilt menu.
    fn response(&self) -> Option<usize> {
        self.receipts
            .map(|r| r[self.actions.len()].as_u64().expect("missing UI event") as usize)
    }

    pub fn answer(&mut self, g: &Game, bot: Option<Action>) -> Action {
        if self.interactive {
            if let Some(id) = practice::entry_followup::source(g) {
                return self.followup(g, id, bot);
            }
        }
        let Some(id) = practice::entry_choice::source(g) else {
            let pending = g.pending();
            if !matches!(&pending, Decision::Priority { .. }) {
                assert!(!self.interactive, "missing UI for {pending:?}");
                let text = format!("{pending:?}");
                let kind = text.split_whitespace().next().unwrap();
                let purpose = text
                    .split_once("purpose: ")
                    .and_then(|(_, p)| p.split([',', ' ']).next())
                    .unwrap_or("");
                self.assisted.push(format!("{kind}/{purpose}"));
            }
            return bot.expect("unhandled player decision");
        };
        let mut sel = practice::Selection::default();
        for _ in 0..24 {
            let m = practice::menu(g, &sel, false).expect("entry menu");
            let matches =
                |opt: &practice::Choice| match (&opt.answer, bot.as_ref().expect("no plan")) {
                    (practice::Answer::Submit(a), b) => a == b,
                    (practice::Answer::PickNewTarget(t), Action::PickTargets { targets }) => {
                        targets.get(sel.new_targets.len()) == Some(t)
                    }
                    _ => false,
                };
            let index = self.response().unwrap_or_else(|| {
                m.choices
                    .iter()
                    .position(matches)
                    .unwrap_or_else(|| panic!("no option for {bot:?}"))
            });
            let mut view = wire::first(g);
            let mode = m.kind == "dialog";
            view["request"] = wire::entry_request(g, id, &sel, &m, &view, 1).unwrap();
            let key = view["request"]["sourceCard"]["printingKey"].clone();
            view["awaitingInput"] = true.into();
            let actual = self.push(
                json!({"view":view,"index":index,"key":key,"option":m.choices[index].key}),
                if mode { "mode" } else { "target" },
            );
            match m.choices[actual].answer.clone() {
                practice::Answer::Submit(a) => return a,
                practice::Answer::PickNewTarget(id) => sel.new_targets.push(id),
                _ => panic!("unknown entry response"),
            }
        }
        panic!("entry selection loop");
    }
}

impl Trace<'_> {
    pub fn followup(&mut self, g: &Game, id: mtg_engine::ObjectId, plan: Option<Action>) -> Action {
        use mtg_engine::decision::Purpose;
        use practice::Answer;
        let mut sel = practice::Selection::default();
        let kind = match g.pending() {
            Decision::PickOptions { .. } => "option",
            Decision::PickNumber { .. } => "number",
            Decision::PickCards { .. } => "cards",
            Decision::Arrange {
                purpose: Purpose::LibraryOrder,
                ..
            } => "order",
            Decision::Arrange { .. } => "arrange",
            _ => panic!("unexpected decision"),
        };
        for _ in 0..64 {
            let menu = practice::menu(g, &sel, false).unwrap();
            let index = self.response().unwrap_or_else(|| {
                menu.choices
                    .iter()
                    .position(|o| match (&o.answer, plan.as_ref().expect("no UI plan")) {
                        (Answer::Submit(a), b) => a == b,
                        (Answer::Toggle(i), Action::PickCards { cards }) => {
                            cards.get(sel.cards.len()) == Some(i)
                        }
                        (Answer::Toggle(i), Action::Arrange { piles }) => {
                            piles[0].iter().rev().nth(sel.cards.len()) == Some(i)
                        }
                        (Answer::Arrange(i, j), Action::Arrange { piles }) => {
                            let pos = sel.piles[*j].len();
                            if *j == 1 && menu.kind == "Scry" {
                                piles[*j].iter().rev().nth(pos) == Some(i)
                            } else {
                                piles[*j].get(pos) == Some(i)
                            }
                        }
                        _ => false,
                    })
                    .unwrap_or_else(|| panic!("no menu step for {plan:?}"))
            });
            let mut view = wire::first(g);
            view["request"] =
                wire::followup_request(g, id, &Default::default(), &sel, &menu, A).unwrap();
            view["awaitingInput"] = true.into();
            let key = self.cast_key.clone();
            let actual = self.push(
                json!({"view":view,"index":index,"key":key,"option":menu.choices[index].key}),
                kind,
            );
            match menu.choices[actual].answer.clone() {
                Answer::Submit(a) => return a,
                Answer::Toggle(i) => sel.cards.push(i),
                Answer::Arrange(i, j) => {
                    sel.piles[j].push(i);
                    if let Decision::Arrange { cards, purpose, .. } = g.pending() {
                        if cards.len() == 1 {
                            return crate::arrange::answer(purpose, sel.piles);
                        }
                    }
                }
                _ => panic!("unexpected reply"),
            }
        }
        panic!("too many UI events")
    }
}
