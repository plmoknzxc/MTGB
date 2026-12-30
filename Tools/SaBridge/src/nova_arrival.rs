//! Arrival scenarios play out consequences on the client state after a separate AI run.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
const OP: &str = "Walking Corpse";

fn index(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&c| g.obj(c).card.name == n).count()
}
fn stat(g: &Game, id: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&id));
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn tok(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| {
            g.obj(c).token
                && g.obj(c).controller == A
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .unwrap_or_else(|| panic!("missing {n} token"))
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}: {e:?}"));
}
struct Run {
    i: u64,
}
impl Run {
    fn new(i: u64) -> Self {
        Self { i }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();

        let a = match g.pending() {
            Decision::Arrange { cards, .. } if matches!(self.i, 10422 | 10449) => Action::Arrange {
                piles: vec![vec![], cards],
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::TriggerMode,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("expected an available cast"),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                scenario::default_answer(g).unwrap().1
            }
            Decision::PickTargets { options, .. } if options.contains(&Target::Player(B)) => {
                Action::PickTargets {
                    targets: vec![Target::Player(B)],
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } if p == A => {
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(true),

            _ => practice::bot(g, p),
        };
        submit(g, a);
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..150 {
            if done(g) {
                return;
            }
            self.step(g)
        }
        panic!("stuck {:?}", g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn phase(&mut self, g: &mut Game, p: PlayerId, step: Step) {
        self.until(g, |g| ready(g) && g.active == p && g.step == step)
    }
    fn next(&mut self, g: &mut Game) {
        self.phase(g, B, Step::Main1);
        self.phase(g, A, Step::Main1)
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, ids: &[ObjectId], to: Target) {
        self.until(g, |g| {
            g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        submit(
            g,
            Action::DeclareAttackers {
                attackers: ids.iter().map(|&id| (id, to)).collect(),
            },
        );
        self.settle(g)
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, name: &str, target: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, Action::Pass)
        }
        let id = *g
            .player(p)
            .hand
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name);
        submit(g, Action::cast(id, target.into_iter().collect()));
        self.settle(g)
    }
}
const ME: &str = "Memnite";
const BS: &str = "Bone Saw";
const SH: &str = "Shock";
const CH: &str = "Avian Changeling";

const M: &str = "Murder";
const DV: &str = "Divination";

fn tokens(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| {
            g.obj(c).controller == A
                && g.obj(c).token
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .count()
}
fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life, g.player(B).life)
}
fn hand(g: &Game, p: PlayerId) -> usize {
    g.player(p).hand.len()
}
fn grave(g: &Game, p: PlayerId, n: &str) -> usize {
    count(g, &g.player(p).graveyard, n)
}
pub(super) fn check(mut g: Game, row: &Value) {
    // Reserve the follow-up spells and optional equip actions for the client path.
    // The bot still chooses and pays for the source from its own legal actions.
    if matches!(index(row), 10309 | 10414)
        || row["fixture"]["players"][0]["hand"]
            .as_array()
            .unwrap()
            .len()
            > 1
    {
        let mut fx = row["fixture"].clone();
        if matches!(index(row), 10309 | 10414) {
            fx["players"][0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .retain(|v| v != BS);
        }
        fx["players"][0]["hand"] = json!([row["name"]]);
        g = scenario::build(
            &mut practice::catalog_db(&[]),
            &serde_json::from_value(fx).unwrap(),
        )
        .unwrap();
    }
    prepare(&mut g, row);
    let src = g.player(A).hand[0];
    let act = practice::bot(&g, A);
    assert!(
        matches!(act,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {act:?}"
    );
    submit(&mut g, act);
    for _ in 0..120 {
        if ready(&g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let act = if matches!(g.pending(), Decision::Priority { .. }) && g.cast_window().is_none() {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, act)
    }
    panic!("AI did not settle")
}
fn source(g: &Game, row: &Value) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| {
            g.obj(id).card.name == row["name"] && g.obj(id).moved_from.is_some() && !g.obj(id).token
        })
        .expect("cast permanent")
}
fn block(g: &mut Game, r: &mut Run, attacker: ObjectId, blockers: &[ObjectId]) {
    r.until(g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    submit(
        g,
        Action::DeclareBlockers {
            blocks: blockers.iter().map(|&b| (b, attacker)).collect(),
        },
    );
    r.settle(g);
}
fn add(g: &mut Game, x: ObjectId, k: CounterKind) {
    std::sync::Arc::make_mut(&mut g.objects[x.0 as usize])
        .counters
        .insert(k, 1);
    g.refresh();
}
fn use_ability(g: &mut Game, r: &mut Run, id: ObjectId, on: ObjectId) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| {
            matches!(a, Action::Activate { choices, .. }
            if choices.targets.is_empty()
                || choices.targets.iter().flatten().any(|&t| t == Target::Object(on)))
        })
        .expect("legal activation");
    submit(g, a);
    r.settle(g);
}
const WI: &str = "Fugitive Wizard";
const FL: &str = "Storm Crow";
const LEG: &str = "Yoshimaru, Ever Faithful";
const ANT: &str = "Glorious Anthem";
const FA: &str = "Forest";
const ISLE: &str = "Island";
const ELF: &str = "Llanowar Elves";
const HP: &str = "Whitesun's Passage";
fn land(g: &mut Game, r: &mut Run, p: PlayerId, n: &str) {
    let id = *g
        .player(p)
        .hand
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .unwrap();
    submit(
        g,
        Action::PlayLand {
            card: id,
            back: false,
        },
    );
    r.settle(g)
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let i = index(row);
    let r = &mut Run::new(i);
    match i {
        10205 => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            g.seat.sticker_sheets.insert(
                A,
                vec![vec![mtg_engine::seat::sticker::StickerEntry {
                    used: false,
                    spec: StickerSpec {
                        kind: StickerKind::Name,
                        word: Some("Happy".into()),
                        text: "Happy".into(),
                        tickets: 0,
                        pt: None,
                        keywords: vec![],
                        activated: vec![],
                        mana_abilities: vec![],
                        triggers: vec![],
                        statics: vec![],
                    },
                }]],
            );
            g.refresh()
        }
        10315 => {
            let u = find(g, CH);
            std::sync::Arc::make_mut(&mut g.objects[u.0 as usize]).tapped = true;
            g.refresh()
        }
        10324 => {
            let mut db = practice::catalog_db(&[]);
            let id = g.add_commander(A, db.get("Hua Tuo, Honored Physician").unwrap());
            submit(g, Action::cast(id, vec![]));
            r.settle(g);
            assert!(g.is_commander(find(g, "Hua Tuo, Honored Physician")))
        }
        10333 | 10358 => {
            let card = if i == 10333 {
                row["name"].as_str().unwrap()
            } else {
                ME
            };
            g.create_card(
                A,
                practice::catalog_db(&[]).get(card).unwrap(),
                mtg_engine::Zone::Sideboard,
            );
            g.refresh()
        }
        10357 | 10389 => r.cast(g, B, M, Some(Target::Object(find(g, BE)))),
        10390 => r.cast(g, B, "Think Twice", None),
        10406 => add(g, find(g, BE), CounterKind::P1P1),
        10464 => {
            let mut db = practice::catalog_db(&[]);
            for player in [A, B] {
                let id = g.create_card(
                    A,
                    db.get("Trespasser's Curse").unwrap(),
                    mtg_engine::Zone::Hand,
                );
                g.refresh();
                submit(g, Action::cast(id, vec![Target::Player(player)]));
                r.settle(g);
            }
            assert_eq!(g.curses_on(A).len(), 1);
            assert_eq!(g.curses_on(B).len(), 1)
        }
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let i = index(row);
    // Kicker is already paid via the actual client menu in pick().
    if !practice::printing_by_key(row["key"].as_str().unwrap())
        .script
        .contains("K:Kicker:")
    {
        super::super::stride_tests::trigger::branch(row, frames, replies)
    }
    let r = &mut Run::new(i);
    let src = g.player(A).hand[0];
    match i {
        10361 => {
            submit(&mut g, Action::Pass);
            let id = *g
                .player(B)
                .hand
                .iter()
                .find(|&&c| g.obj(c).card.name == SH)
                .unwrap();
            submit(&mut g, Action::cast(id, vec![Target::Player(A)]));
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::Priority { .. }) && g.pending().player() == Some(A)
            });
            submit(&mut g, Action::cast(src, vec![]));
            r.settle(&mut g);
            assert_eq!(life(&g).0, 40);
            assert_eq!(count(&g, &g.player(B).hand, SH), 1);
        }
        10277 | 10440 => {
            // Declining the milled card yields the counter instead.
            submit(&mut g, Action::cast(src, vec![]));
            r.until(&mut g, |g| {
                matches!(
                    g.pending(),
                    Decision::PickCards { min: 0, .. }
                        | Decision::PickOptions {
                            purpose: mtg_engine::decision::Purpose::Optional,
                            ..
                        }
                )
            });
            let decline = match g.pending() {
                Decision::PickCards { .. } => Action::PickCards { cards: vec![] },
                _ => Action::yes(false),
            };
            submit(&mut g, decline);
            r.settle(&mut g);
            assert_eq!(grave(&g, A, BS), 1);
            assert_eq!(plus(&g, source(&g, row)), 1)
        }
        10299 => {
            let id = find(&g, "Pulsating Illusion");
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, a);
            r.settle(&mut g);
            assert!(g.battlefield.contains(&source(&g, row)));
            assert_eq!(count(&g, &g.player(A).hand, BE), 1)
        }
        10242 => {
            let id = find(&g, BE);
            r.attack(&mut g, A, &[id], Target::Player(B));
            let act = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.kicked))
                .expect("flash kicker");
            submit(&mut g, act);
            r.settle(&mut g);
            assert_eq!(life(&g).1, 39)
        }
        _ => (),
    }
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = index(row);
    if matches!(i, 10314 | 10383) {
        if let Some(p) = m.choices.iter().position(|c| {
            matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.x==2)
                || c.label == "2"
                || c.label == "X = 2"
        }) {
            return Some(p);
        }
    }
    if s.hand_menu.is_some() {
        if practice::printing_by_key(row["key"].as_str().unwrap())
            .script
            .contains("K:Kicker:")
        {
            if let Some(p) = m.choices.iter().position(
                |c| matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.kicked),
            ) {
                return Some(p);
            }
        }
        return m.choices.iter().position(|c| {
            matches!(&c.answer, Answer::Submit(Action::Cast { choices, .. })
                if !choices.face_down && choices.alt.is_none() && !choices.bestow)
        });
    }
    if i == 10205
        && matches!(
            g.pending(),
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::ChooseSticker,
                ..
            }
        )
    {
        return m.choices.iter().position(
            |c| matches!(&c.answer,Answer::Submit(Action::PickOptions{picks})if picks==&[0]),
        );
    }
    if i == 10412 {
        if let Some(p) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(p);
        }
    }
    if i == 10416 {
        if let Some(p) = m.choices.iter().position(|c| {
            matches!(c.answer, Answer::Toggle(id)
                if !s.cards.contains(&id) && matches!(g.obj(id).card.name.as_str(), BE | ME))
        }) {
            return Some(p);
        }
    }
    let pick = match i {
        10210 | 10222 | 10224 | 10229 | 10237 | 10250 | 10259 | 10266 | 10268 | 10281 | 10282
        | 10303 | 10341 | 10342 | 10353 | 10364 | 10367 | 10371 | 10400 | 10404 | 10433 | 10448
        | 10450 | 10452 | 10460 | 10461 => Some(OP),
        10279 => Some(ME),
        10392 => Some(FL),
        10435 => Some(ELF),
        10232 | 10284 | 10288 | 10365 | 10373 | 10415 | 10209 | 10225 | 10293 | 10330 | 10348
        | 10370 | 10401 | 10428 | 10451 => Some(BE),
        _ => None,
    };
    if let Some(n) = pick {
        for &id in &g.battlefield {
            if g.obj(id).card.name == n
                && !s.new_targets.contains(&Target::Object(id))
                && !s.cards.contains(&id)
            {
                if let Some(p) = m
                    .choices
                    .iter()
                    .position(|c| c.key == format!("card:{}", id.0 + 1))
                {
                    return Some(p);
                }
            }
        }
    }
    if let Some(p) = m.choices.iter().position(|c| c.key == "yes" && i != 10382) {
        return Some(p);
    }
    if s.new_targets.is_empty() {
        if let Some(p) = m
            .choices
            .iter()
            .position(|c| c.key == if i == 10451 { "player:1" } else { "player:2" })
        {
            return Some(p);
        }
    }
    if s.cards.is_empty() || (matches!(i, 10410 | 10372) && s.cards.len() == 1) {
        if let Some(p) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Toggle(id) if !s.cards.contains(&id)))
        {
            return Some(p);
        }
    }
    None
}
pub(super) fn resolved(game: &Game, row: &Value) {
    let i = index(row);
    let n = row["name"].as_str().unwrap();
    let mut state = game.clone();
    let g = &mut state;
    let r = &mut Run::new(i);
    let foe = Target::Player(B);
    let me = Target::Player(A);
    let obj = Target::Object;
    let hh = |g: &Game, n: &str| count(g, &g.player(A).hand, n);
    let body = |g: &Game, n: &str| count(g, &g.battlefield, n);
    let ex = |g: &Game, p, n: &str| count(g, &g.player(p).exile, n);
    let deck = |g: &Game| g.player(A).library.len();
    let ha = |g: &Game| hand(g, A);
    let hb = |g: &Game| hand(g, B);
    let my = |g: &Game| life(g).0;
    let opp = |g: &Game| life(g).1;
    let draft = |g: &Game| {
        assert_eq!(ha(g), 1);
        let selected = &g.obj(g.player(A).hand[0]).card.name;
        let book = practice::printing_by_key(row["key"].as_str().unwrap())
            .script
            .split_once("Spellbook$ ")
            .unwrap()
            .1
            .lines()
            .next()
            .unwrap();
        assert!(
            book.split(',')
                .any(|choice| choice.replace(';', ",") == *selected),
            "{selected} missing from spellbook"
        )
    };
    if matches!(i, 10233 | 10337 | 10362) {
        let basic = match i {
            10233 => "Mountain",
            10337 => "Swamp",
            _ => ISLE,
        };
        assert_eq!(grave(g, A, n), 1);
        assert_eq!(my(g), 41);
        assert_eq!(deck(g), 13);
        assert!(g.battlefield.iter().any(|&c| g.obj(c).card.name == basic
            && g.obj(c).controller == A
            && g.obj(c).moved_from.is_some()
            && g.obj(c).tapped));
        return;
    }
    let x = source(g, row);
    let host = |g: &Game| g.obj(x).attached_to.unwrap();
    let after = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let other = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let equip = |g: &mut Game, r: &mut Run, t| {
        let id = find(g, t);
        use_ability(g, r, x, id);
        assert_eq!(host(g), id);
        id
    };
    let kill = |g: &mut Game, r: &mut Run, id| r.cast(g, B, M, Some(obj(id)));
    let check_token = |g: &Game, t: &str, cnt: usize, p: i32, v: i32| {
        assert_eq!(tokens(g, t), cnt);
        assert_eq!(stat(g, tok(g, t)), (p, v))
    };
    use Keyword::*;
    macro_rules! cast {
        ($card:expr) => {
            r.cast(g, A, $card, None)
        };
        ($card:expr,$target:expr) => {
            r.cast(g, A, $card, Some($target))
        };
    }
    macro_rules! token {
        ($t:expr,$p:expr,$q:expr) => {
            check_token(g, $t, 1, $p, $q)
        };
        ($t:expr,$c:expr,$p:expr,$q:expr) => {
            check_token(g, $t, $c, $p, $q)
        };
    }
    macro_rules! kill {
        () => {
            kill(g, r, x)
        };
        ($t:expr) => {
            kill(g, r, find(g, $t))
        };
    }
    macro_rules! stat {
        ($t:expr) => {
            stat(g, find(g, $t))
        };
    }
    macro_rules! kw {
        ($t:expr,$k:expr) => {
            kw(g, find(g, $t), $k)
        };
    }
    match i {
        10204 => {
            assert_eq!(g.seat.initiative, Some(A));
            assert!(g.seat.dungeons.contains_key(&A))
        }
        10205 => {
            assert_eq!(g.tickets_of(A), 1);
            assert_eq!(g.stickers_on(x).len(), 1);
            assert_eq!(g.stickers_on(x)[0].spec.word.as_deref(), Some("Happy"))
        }
        10206 => {
            land(g, r, A, FA);
            assert_eq!(deck(g), 13);
            land(g, r, A, FA);
            assert_eq!(deck(g), 12);
            assert_eq!(ha(g), 2)
        }
        10207 => {
            cast!("Rumbling Baloth");
            assert_eq!(opp(g), 36)
        }
        10208 => {
            assert_eq!(grave(g, A, "Thinking Cap"), 0);
            assert_eq!(body(g, "Thinking Cap"), 1)
        }
        10209 => {
            assert_eq!(plus(g, find(g, BE)), 1);
            kill!(BE);
            token!("Spirit", 1, 1);
            assert!(kw(g, tok(g, "Spirit"), Flying))
        }
        10210 | 10259 | 10268 | 10364 | 10400 => {
            assert_eq!(body(g, OP), 0);
            assert_eq!(ex(g, B, OP), 1);
            if i == 10268 {
                assert_eq!(grave(g, A, ME), 1)
            }
            if i == 10210 {
                kill!()
            } else {
                r.cast(g, B, "Disenchant", Some(obj(x)))
            }
            assert_eq!(ex(g, B, OP), 0);
            assert_eq!(g.obj(find(g, OP)).controller, B)
        }
        10211 => {
            land(g, r, A, FA);
            assert_eq!(deck(g), 13);
            assert_eq!(hh(g, FA), 1)
        }
        10212 => {
            kill!(BE);
            assert_eq!(plus(g, x), 2)
        }
        10213 => {
            cast!(ME);
            assert_eq!(stat(g, x), (3, 3));
            assert!(kw(g, x, Flying));
            other(g, r);
            assert!(!g.is_creature(x))
        }
        10214 => {
            let lands = body(g, FA);
            kill!();
            assert_eq!(deck(g), 13);
            assert_eq!(body(g, FA), lands + 1)
        }
        10215 => assert_eq!(g.known_library(A, B).len(), 3),
        10216 => {
            assert_eq!(body(g, BS), 1);
            assert_eq!(grave(g, A, BS), 0)
        }
        10217 | 10405 => {
            let id = equip(g, r, WI);
            assert_eq!(stat(g, id), if i == 10217 { (2, 1) } else { (5, 3) });
            kill!(WI);
            token!("Spirit", 1, 1);
            assert!(kw(g, tok(g, "Spirit"), Flying))
        }
        10218 => {
            let lands = g
                .battlefield
                .iter()
                .filter(|&&c| g.obj(c).controller == A && c != x && !g.obj(c).token)
                .count();
            assert!(lands > 0);
            token!("Plant", lands, 0, 1);
            land(g, r, A, FA);
            token!("Plant", lands, 1, 2)
        }
        10219 => {
            assert_eq!(hb(g), 3);
            assert_eq!(g.player(B).graveyard.len(), 1)
        }
        10220 => {
            assert!(kw!(BE, Haste));
            end(g, r);
            assert_eq!(grave(g, A, BE), 1)
        }
        10221 | 10377 => {
            assert_eq!(plus(g, x), 1);
            kill!();
            if i == 10221 {
                token!("Knight", 2, 2);
                assert!(kw(g, tok(g, "Knight"), Vigilance))
            } else {
                token!("Soldier", 1, 1)
            }
        }
        10222 => {
            assert_eq!(grave(g, B, OP), 1);
            equip(g, r, BE);
            assert_eq!(stat!(BE), (4, 2))
        }
        10223 => {
            token!("Shapeshifter", 3, 1, 1);
            assert!(kw(g, tok(g, "Shapeshifter"), Changeling))
        }
        10224 => {
            let id = find(g, OP);
            assert!(g.obj(id).tapped);
            other(g, r);
            assert!(g.obj(id).tapped)
        }
        10225 => assert_eq!(hh(g, BE), 1),
        10226 => {
            cast!(CH);
            assert_eq!(my(g), 44);
            kill!(CH);
            token!("Spirit", 1, 1)
        }
        10227 => {
            cast!(CH);
            token!("Soldier", 1, 1)
        }
        10228 => {
            let id = tok(g, "Rebel");
            assert_eq!(host(g), id);
            assert_eq!(stat(g, id), (4, 4));
            kill(g, r, id);
            draft(g)
        }
        10229 | 10404 => {
            assert_eq!(ex(g, B, OP), 1);
            end(g, r);
            assert_eq!(body(g, OP), 1);
            assert_eq!(ex(g, B, OP), 0)
        }
        10230 | 10330 => {
            let k = if i == 10230 { Deathtouch } else { Flying };
            assert!(kw!(BE, k.clone()));
            other(g, r);
            assert!(!kw!(BE, k))
        }
        10231 => {
            land(g, r, A, FA);
            assert_eq!(stat(g, x), (3, 3));
            other(g, r);
            assert_eq!(stat(g, x), (1, 1))
        }
        10232 | 10415 => {
            assert_eq!(host(g), find(g, BE));
            assert!(g.obj(host(g)).tapped);
            r.next(g);
            assert!(g.obj(host(g)).tapped)
        }
        10234 => {
            assert_eq!(hb(g), 2);
            assert_eq!(g.player(B).graveyard.len(), 2)
        }
        10235 => {
            kill!();
            assert_eq!(my(g), 39);
            assert_eq!(tokens(g, "Clue"), 1)
        }
        10236 => {
            assert_eq!(hh(g, FA), 1);
            assert_eq!(deck(g), 13)
        }
        10237 => {
            assert_eq!(grave(g, B, OP), 1);
            assert!(g.battlefield.iter().any(|&id| g.obj(id).controller == B
                && g.obj(id).token
                && g.characteristics(id).types.has_subtype("Golem")
                && stat(g, id) == (3, 3)));
            kill!();
            assert_eq!(hh(g, BS), 1)
        }
        10238 => {
            assert_eq!(deck(g), 9);
            assert_eq!(g.player(A).graveyard.len(), 4);
            assert_eq!(grave(g, A, FA), 1);
            kill!();
            assert_eq!(ex(g, A, n), 1);
            assert_eq!(deck(g), 10)
        }
        10239 | 10469 => {
            cast!(if i == 10239 { ME } else { LEG });
            assert_eq!(plus(g, x), 1)
        }
        10240 => assert_eq!(hh(g, FA), 2),
        10241 => {
            kill!();
            assert!(g.seat.dungeons.contains_key(&A))
        }
        10242 => assert_eq!(opp(g), 40), // Positive damage checked with a declared attacker in activate().
        10243 | 10381 => {
            assert_eq!(deck(g), 13);
            assert!(g.battlefield.iter().any(|&c| g.obj(c).card.name == FA
                && g.obj(c).moved_from.is_some()
                && g.obj(c).tapped))
        }
        10244 | 10322 | 10363 => {
            cast!(CH);
            assert_eq!(host(g), find(g, CH));
            assert_eq!(
                stat!(CH),
                match i {
                    10244 => (4, 2),
                    10322 => (3, 4),
                    _ => (4, 3),
                }
            )
        }
        10245 => assert_eq!(plus(g, x), 2),
        10246 | 10316 => {
            assert_eq!(host(g), find(g, BE));
            assert!(kw!(BE, Hexproof));
            other(g, r);
            assert!(!kw!(BE, Hexproof))
        }
        10247 => assert_eq!(hh(g, BE), 1),
        10248 => assert_eq!(hh(g, FL), 1),
        10249 => {
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(grave(g, B, OP), 1)
        }
        10250 | 10452 => assert_eq!(count(g, &g.player(B).hand, OP), 1),
        10251 => {
            let ids: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&c| g.obj(c).card.name == ISLE && g.obj(c).controller == B)
                .collect();
            assert_eq!(ids.len(), 2);
            assert!(ids.iter().all(|&c| g.obj(c).tapped));
            other(g, r);
            assert!(ids.iter().all(|&c| g.obj(c).tapped))
        }
        10252 => {
            token!("Jellyfish", 2, 2);
            kill!();
            token!("Jellyfish", 2, 1, 1)
        }
        10253 => {
            assert_eq!(g.obj(find(g, BS)).attached_to, Some(x));
            assert_eq!(stat(g, x), (5, 4))
        }
        10254 => {
            assert_eq!(g.player(B).exile.len(), 3);
            assert!(g.player(B).graveyard.is_empty());
            assert_eq!(tokens(g, "Lander"), 1)
        }
        10255 => assert_eq!(g.player(B).graveyard.len(), 5),
        10256 => {
            equip(g, r, BE);
            kill!(BE);
            assert_eq!(host(g), find(g, ME));
            assert_eq!(stat!(ME), (3, 3))
        }
        10257 | 10258 => {
            token!("Squirrel", 4, 2, 2);
            kill!();
            token!("Squirrel", 4, 1, 1)
        }
        10260 => {
            assert_eq!(stat!(OP), (3, 3));
            kill!(OP);
            assert_eq!(opp(g), 39)
        }
        10261 => {
            assert_eq!(grave(g, A, FA), 4);
            kill!();
            assert_eq!(ex(g, A, n), 1);
            assert_eq!(hh(g, BE), 1)
        }
        10262 => {
            assert_eq!(grave(g, B, OP), 1);
            land(g, r, A, FA);
            token!("Dragon", 4, 4);
            assert!(kw(g, tok(g, "Dragon"), Flying))
        }
        10263 => {
            kill!(BE);
            token!("Inkling", 3, 2);
            assert!(kw(g, tok(g, "Inkling"), Flying))
        }
        10264 | 10336 | 10407 => {
            let target = if i == 10407 { FL } else { OP };
            let id = find(g, target);
            r.next(g);
            r.attack(g, A, &[x], foe);
            block(g, r, x, &[id]);
            after(g, r);
            if i == 10336 {
                assert_eq!(tokens(g, "Food"), 1);
                assert_eq!(tokens(g, "Clue"), 1)
            } else {
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&u| g.obj(u).card.name == target && g.obj(u).controller == A && u != id))
            }
        }
        10265 | 10267 | 10273 | 10294 | 10297 | 10459 => {
            if i == 10459 {
                kill!()
            }
            let q = if matches!(i, 10294 | 10297) { 1 } else { 2 };
            token!("Army", q, q);
            let id = tok(g, "Army");
            assert!(g.characteristics(id).types.has_subtype(
                if matches!(i, 10265 | 10273 | 10294) {
                    "Zombie"
                } else {
                    "Orc"
                }
            ));
            match i {
                10265 => assert!(kw(g, id, Trample)),
                10273 => assert!(kw(g, id, Flying)),
                10294 => assert!(kw(g, id, Hexproof) && kw(g, id, Menace)),
                10297 => assert!(kw(g, id, Deathtouch)),
                _ => (),
            }
        }
        10266 => assert!(g.obj(find(g, OP)).tapped),
        10269 => assert_eq!(plus(g, find(g, CH)), 1),
        10270 => {
            assert_eq!(body(g, n), 2);
            token!(n, 3, 2)
        }
        10271 => {
            assert_eq!(host(g), find(g, BE));
            assert_eq!(stat!(BE), (3, 3));
            assert!(kw!(BE, DoubleStrike) && kw!(BE, Trample))
        }
        10272 | 10378 | 10349 | 10385 | 10441 => {
            if matches!(i, 10349 | 10385 | 10441) {
                kill!()
            }
            assert_eq!(g.seat_markers(A).ring_level, 1)
        }
        10274 => {
            assert_eq!(ha(g), 1);
            assert_eq!(deck(g), 13);
            assert_eq!(g.player(A).graveyard.len(), 1)
        }
        10275 => assert_eq!(hh(g, BS), 1),
        10276 => token!("Citizen", 1, 1),
        10277 | 10440 => {
            assert_eq!(hh(g, BS), 1);
            assert_eq!(grave(g, A, FA), 2);
            assert_eq!(plus(g, x), 0)
        }
        10278 | 10280 | 10289 | 10354 => {
            let old = host(g);
            kill(g, r, old);
            let id = find(g, BE);
            assert_ne!(old, id);
            assert_eq!(g.obj(id).controller, A);
            assert_eq!(g.obj(id).tapped, i == 10280);
            if i == 10289 {
                end(g, r);
                assert_eq!(g.obj(find(g, n)).attached_to, Some(id))
            }
        }
        10279 => {
            assert!(g.obj(find(g, ME)).moved_from.is_some());
            assert_eq!(ex(g, A, ME), 0)
        }
        10281 => {
            assert_eq!(g.obj(find(g, OP)).controller, A);
            assert!(kw!(OP, Haste));
            other(g, r);
            assert_eq!(g.obj(find(g, OP)).controller, B)
        }
        10282 => assert_eq!(grave(g, B, OP), 1),
        10283 => {
            assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, CH);
            cast!(CH);
            assert_eq!(plus(g, x), 1)
        }
        10284 => {
            kill(g, r, host(g));
            assert_eq!(grave(g, B, BE), 1);
            assert_eq!(grave(g, B, ME), 1)
        }
        10285 => assert_eq!(ex(g, A, ME), 1),
        10286 => {
            assert_eq!(tokens(g, "Treasure"), 1);
            cast!(CH);
            assert_eq!(tokens(g, "Treasure"), 2)
        }
        10287 => assert_eq!(hh(g, "Giant Growth"), 1),
        10288 => {
            kill(g, r, host(g));
            assert_eq!(grave(g, A, n), 1);
            end(g, r);
            assert_eq!(g.obj(find(g, n)).attached_to, Some(find(g, ME)))
        }
        10290 => {
            r.cast(g, B, "Disenchant", Some(obj(x)));
            token!("Spirit", 2, 2);
            assert!(kw(g, tok(g, "Spirit"), Menace))
        }
        10291 | 10437 => assert_eq!(tokens(g, "Treasure"), 1),
        10292 => {
            assert_eq!(grave(g, A, FA), 1);
            r.cast(g, B, SH, Some(me));
            assert_eq!(my(g), 40)
        }
        10293 => {
            assert_eq!(plus(g, find(g, BE)), 1);
            kill!(BE);
            assert_eq!(my(g), 42)
        }
        10295 => {
            land(g, r, A, FA);
            assert_eq!(plus(g, x), 1)
        }
        10296 => {
            r.settle(g);
            assert_eq!(my(g), 45);
            assert_eq!(ex(g, A, HP), 1)
        }
        10298 => {
            kill!(BE);
            assert_eq!(grave(g, B, OP), 1)
        }
        10299 => {
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(hh(g, BE), 0)
        } // Madness branch checked in activate().
        10300 => {
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(grave(g, B, OP), 1)
        }
        10301 => assert_eq!(hh(g, BS), 1),
        10302 => {
            kill!(BE);
            assert_eq!(hh(g, FA), 1)
        }
        10303 | 10433 => {
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(g.obj(x).damage, 2)
        }
        10304 | 10308 => assert_eq!(opp(g), 39),
        10305 => assert_eq!(grave(g, B, ISLE), 1),
        10306 => {
            assert_eq!(host(g), find(g, BE));
            assert_eq!(stat!(BE), (4, 2));
            assert!(kw!(BE, Indestructible))
        }
        10307 => {
            kill!();
            assert_eq!(ex(g, A, n), 1);
            assert!(g.battlefield.iter().any(|&id| g.obj(id).token
                && g.obj(id).controller == B
                && g.characteristics(id).types.has_subtype("Angel")
                && stat(g, id) == (3, 3)
                && kw(g, id, Flying)))
        }
        10309 => {
            assert_eq!(g.obj(find(g, BS)).attached_to, Some(x));
            assert_eq!(stat!(BE), (3, 3))
        }
        10310 => {
            cast!(LEG);
            assert_eq!(host(g), find(g, LEG));
            assert_eq!(stat!(LEG), (4, 3))
        }
        10311 => {
            assert_eq!(stat!(WI), (2, 2));
            assert!(kw!(WI, Lifelink));
            other(g, r);
            assert_eq!(stat!(WI), (1, 1))
        }
        10312 => {
            assert_eq!(body(g, "Goblin Gaveleer"), 1);
            assert_eq!(host(g), tok(g, "Rebel"));
            token!("Rebel", 3, 2)
        }
        10313 => assert_eq!(life(g), (44, 40)),
        10314 => {
            assert_eq!(plus(g, x), 2);
            kill!();
            land(g, r, A, FA);
            assert_eq!(hh(g, n), 1)
        }
        10315 => {
            assert_eq!(host(g), find(g, CH));
            assert!(!g.obj(host(g)).tapped);
            assert!(kw!(CH, Vigilance));
            assert_eq!(stat!(CH), (4, 4))
        }
        10317 => {
            assert_eq!(stat!(BE), (5, 5));
            kill!(BE);
            assert_eq!(my(g), 37)
        }
        10318 => {
            kill!();
            assert_eq!(hh(g, CH), 1);
            assert_eq!(ex(g, A, n), 1)
        }
        10319 => {
            assert!(kw!(BE, Lifelink));
            other(g, r);
            assert!(!kw!(BE, Lifelink))
        }
        10320 => {
            assert_eq!(ha(g), 1);
            token!("Mite", 1, 1)
        }
        10321 => {
            assert_eq!(stat!(BE), (4, 3));
            kill!(BE);
            assert_eq!(hh(g, n), 1);
            assert_eq!(grave(g, A, n), 1)
        }
        10323 => {
            assert!(g.obj(find(g, OP)).tapped);
            assert!(!g.obj(find(g, "Savannah Lions")).tapped)
        }
        10324 => token!("Soldier", 3, 1),
        10325 | 10398 => {
            let k = if i == 10325 { Vigilance } else { Flying };
            assert!(kw!(CH, k.clone()));
            assert!(kw(g, x, k))
        }
        10326 => {
            cast!("Raise the Alarm");
            let id = find(g, OP);
            assert!(g.obj(id).tapped);
            other(g, r);
            assert!(g.obj(id).tapped)
        }
        10327 => {
            kill!();
            assert_eq!(life(g), (42, 38))
        }
        10328 => {
            assert_eq!(hh(g, FA), 1);
            assert_eq!(my(g), 41)
        }
        10329 => assert_eq!(my(g), 42),
        10331 => assert_eq!(grave(g, B, BS), 1),
        10332 => {
            cast!(WI);
            assert_eq!(plus(g, x), 1);
            assert_eq!(stat!(WI), (2, 2))
        }
        10333 => assert_eq!(hh(g, n), 1),
        10334 => {
            for _ in 0..3 {
                r.next(g)
            }
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(body(g, ANT), 1)
        }
        10335 => {
            cast!(ME);
            assert_eq!(
                g.obj(x).counters.get(&CounterKind::Named("CHARGE".into())),
                Some(&1)
            );
            equip(g, r, BE);
            assert_eq!(stat!(BE), (3, 3));
            assert!(kw!(BE, Vigilance))
        }
        10338 => {
            assert_eq!(hb(g), 3);
            assert_eq!(opp(g), 38);
            assert_eq!(ex(g, B, ISLE), 3)
        }
        10339 => {
            kill!();
            assert_eq!(body(g, ME), 1)
        }
        10340 => {
            assert_eq!(plus(g, x), 1);
            assert_eq!(plus(g, find(g, BE)), 1);
            assert!(kw!(BE, Lifelink))
        }
        10341 | 10448 | 10461 => {
            let id = find(g, OP);
            assert!(g.obj(id).tapped);
            assert_eq!(
                *g.obj(id)
                    .counters
                    .get(&CounterKind::Named("STUN".into()))
                    .unwrap_or(&0),
                1
            );
            other(g, r);
            assert!(g.obj(id).tapped);
            assert_eq!(
                *g.obj(id)
                    .counters
                    .get(&CounterKind::Named("STUN".into()))
                    .unwrap_or(&0),
                0
            )
        }
        10342 | 10460 => {
            assert_eq!(host(g), find(g, BE));
            assert_eq!(stat!(BE), (2, 4));
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(g.obj(host(g)).damage, 2)
        }
        10343 => {
            assert_eq!(tokens(g, "Clue"), 1);
            cast!(DV);
            assert_eq!(stat(g, x), (3, 2))
        }
        10344 => assert!(kw!(BE, Lifelink)),
        10345 => {
            token!("Soldier", 4, 4);
            assert_eq!(host(g), tok(g, "Soldier"));
            assert!(kw(g, host(g), Flying) && kw(g, host(g), Vigilance))
        }
        10346 => {
            cast!("Craw Wurm");
            assert_eq!(plus(g, find(g, "Craw Wurm")), 2)
        }
        10347 => {
            cast!(CH);
            token!(CH, 2, 2);
            assert_eq!(body(g, CH), 2)
        }
        10348 => {
            assert_eq!(hh(g, BE), 1);
            assert_eq!(plus(g, x), 1)
        }
        10350 => {
            assert_eq!(host(g), find(g, "Hua Tuo, Honored Physician"));
            assert!(kw(g, host(g), Indestructible))
        }
        10351 => {
            kill!();
            assert_eq!(hh(g, ELF), 1)
        }
        10352 => assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, CH),
        10353 => assert_eq!(g.obj(find(g, OP)).damage, 1),
        10355 => {
            assert_eq!(g.player(B).exile.len(), 2);
            assert_eq!(grave(g, B, FA), 1);
            token!("Zombie", 2, 2, 2);
            assert!(kw(g, tok(g, "Zombie"), Lifelink))
        }
        10356 => {
            kill!();
            assert_eq!(grave(g, A, n), 1);
            kill!(BE);
            assert_ne!(find(g, n), x)
        }
        10357 => {
            token!("Zombie", 3, 3);
            assert!(g.obj(tok(g, "Zombie")).tapped);
            kill!();
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(grave(g, A, ANT), 1);
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(grave(g, B, OP), 1)
        }
        10358 => assert_eq!(hh(g, ME), 1),
        10359 => {
            assert_eq!(body(g, BE), 1);
            assert_eq!(grave(g, A, BE), 0)
        }
        10360 | 10426 => {
            assert_eq!(hh(g, FA), 1);
            let types = &g.characteristics(host(g)).types;
            assert!(types.has_subtype("Swamp"));
            assert_eq!(types.has_subtype("Plains"), i == 10360)
        }
        10361 => {
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(plus(g, x), 1)
        }
        10365 => {
            assert_eq!(stat!(BE), (5, 4));
            r.cast(g, B, "Disenchant", Some(obj(x)));
            assert_eq!(grave(g, B, BE), 1)
        }
        10366 => {
            other(g, r);
            r.cast(g, B, "Mind Sculpt", Some(me));
            assert_eq!(grave(g, A, FA), 7);
            assert_eq!(hh(g, FA), 7)
        }
        10367 => {
            assert_eq!(host(g), find(g, BE));
            assert_eq!(grave(g, B, OP), 1);
            assert!(kw!(BE, Menace))
        }
        10368 => assert_eq!(hh(g, BE), 1),
        10369 => {
            assert_eq!(host(g), find(g, CH));
            assert_eq!(stat!(CH), (4, 3))
        }
        10370 => assert_eq!(plus(g, find(g, BE)), 1),
        10371 => {
            assert_eq!(g.obj(find(g, OP)).controller, A);
            r.cast(g, B, "Disenchant", Some(obj(x)));
            assert_eq!(g.obj(find(g, OP)).controller, B)
        }
        10372 => {
            assert_eq!(hh(g, FA), 2);
            land(g, r, A, FA);
            land(g, r, A, FA);
            assert_eq!(ha(g), 0)
        }
        10373 => {
            kill!(BE);
            assert_eq!(hh(g, FA), 1)
        }
        10374 => {
            kill!(BE);
            assert_eq!(hh(g, BE), 1);
            assert_eq!(hh(g, n), 1)
        }
        10375 => {
            token!("Angel", 4, 4);
            let id = tok(g, "Angel");
            assert!(kw(g, id, Flying) && kw(g, id, Vigilance));
            kill(g, r, id);
            assert_eq!(grave(g, B, OP), 1)
        }
        10376 => assert_eq!(hh(g, "Eivor, Battle-Ready"), 1),
        10379 => {
            equip(g, r, BE);
            assert!(kw!(BE, Lifelink));
            kill!(BE);
            assert_eq!(grave(g, A, BE), 1);
            end(g, r);
            assert_eq!(body(g, BE), 1)
        }
        10380 => {
            kill!();
            assert_eq!(body(g, BE), 1);
            assert_eq!(body(g, ME), 1)
        }
        10382 => assert_eq!(g.player(B).graveyard.len(), 1),
        10383 => {
            assert_eq!(body(g, BE), 1);
            assert_eq!(deck(g), 13)
        }
        10384 => {
            cast!(ME);
            assert_eq!(plus(g, x), 1)
        }
        10386 | 10388 | 10417 => {
            cast!(ME);
            assert_eq!(host(g), find(g, ME));
            assert_eq!(stat!(ME), if i == 10386 { (3, 2) } else { (2, 2) })
        }
        10387 => {
            token!("Necron", 2, 2, 2);
            assert!(g.obj(tok(g, "Necron")).tapped)
        }
        10389 => {
            assert_eq!(hh(g, BE), 1);
            assert_eq!(g.seat_markers(A).ring_level, 1)
        }
        10390 => {
            assert_eq!(hh(g, FA), 1);
            assert_eq!(deck(g), 13)
        }
        10391 => {
            assert_eq!(tokens(g, "Treasure"), 1);
            cast!(CH);
            assert_eq!(plus(g, x), 1);
            assert!(kw(g, x, Flying))
        }
        10392 => {
            assert_eq!(body(g, FL), 0);
            assert_eq!(ha(g), 1);
            assert_eq!(deck(g), 14)
        }
        10393 => draft(g),
        10394 => {
            token!("Bird", 2, 1, 1);
            assert!(kw(g, tok(g, "Bird"), Flying))
        }
        10395 => token!("Soldier", 1, 1),
        10396 => {
            kill!();
            assert_eq!(opp(g), 34)
        }
        10397 => {
            let id = equip(g, r, BE);
            let u = find(g, ME);
            r.attack(g, A, &[id], foe);
            block(g, r, id, &[u]);
            after(g, r);
            assert_eq!(host(g), find(g, ME));
            assert_eq!(g.obj(host(g)).controller, A)
        }
        10399 => {
            cast!("Raise the Alarm");
            token!("Soldier", 2, 2, 2)
        }
        10401 => assert_eq!(grave(g, B, BE), 1),
        10402 => {
            kill!(BE);
            assert_eq!(hh(g, BE), 1)
        }
        10403 => token!("Merfolk", 1, 1),
        10406 => {
            assert_eq!(plus(g, x), 5);
            kill!(BE);
            assert_eq!(plus(g, x), 6)
        }
        10408 => {
            assert_eq!(my(g), 41);
            assert_eq!(deck(g), 14);
            cast!(CH);
            assert_eq!(my(g), 42);
            assert_eq!(hh(g, FA), 1)
        }
        10409 => {
            other(g, r);
            land(g, r, B, "Mana Confluence");
            assert_eq!(my(g), 41)
        }
        10410 => {
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(deck(g), 12);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).card.name == FA
                        && g.obj(c).moved_from.is_some()
                        && g.obj(c).tapped)
                    .count(),
                2
            )
        }
        10411 => {
            token!("Shapeshifter", 1, 1);
            assert!(kw(g, tok(g, "Shapeshifter"), Changeling))
        }
        10412 => {
            assert_eq!(grave(g, A, FA), 2);
            assert_eq!(deck(g), 12)
        }
        10413 => assert_eq!(hh(g, ME), 1),
        10414 => {
            let id = find(g, BE);
            use_ability(g, r, find(g, BS), id);
            assert_eq!(stat(g, id), (4, 3));
            kill!(BE);
            assert_eq!(hh(g, FA), 1)
        }
        10416 => {
            assert_eq!(ha(g), 2);
            token!("Soldier", 2, 1, 1)
        }
        10418 => {
            assert_eq!(hh(g, FA), 1);
            assert!(kw!(BE, Flying))
        }
        10419 => {
            cast!(ME);
            assert_eq!(plus(g, find(g, ME)), 1);
            assert!(kw!(ME, Trample) && kw!(ME, Haste))
        }
        10420 => {
            kill!();
            assert_eq!(life(g), (41, 39))
        }
        10421 => {
            assert!(kw!(ME, Haste));
            end(g, r);
            assert_eq!(hh(g, ME), 1)
        }
        10422 => {
            cast!(BE);
            assert_eq!(stat!(BE), (3, 3));
            assert_eq!(g.obj(*g.player(A).library.first().unwrap()).card.name, BS)
        }
        10423 => {
            cast!(ME);
            assert_eq!(hh(g, FA), 1)
        }
        10424 => {
            assert_eq!(stat!(BE), (4, 4));
            assert!(kw!(BE, Trample));
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).token && g.obj(c).attached_to == Some(find(g, BE))))
        }
        10425 => {
            cast!(ME);
            assert_eq!(g.player(A).graveyard.len(), 1)
        }
        10427 => {
            land(g, r, A, FA);
            assert_eq!(opp(g), 39);
            assert_eq!(deck(g), 14);
            land(g, r, A, ISLE);
            assert_eq!(opp(g), 38);
            assert_eq!(hh(g, FA), 1)
        }
        10428 => {
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(plus(g, x), 2);
            assert_eq!(hb(g), 3)
        }
        10429 => {
            let id = equip(g, r, BE);
            kill!(ME);
            assert_eq!(plus(g, id), 1)
        }
        10430 => {
            assert_eq!(body(g, ME), 1);
            assert_eq!(grave(g, A, FA), 2)
        }
        10431 => {
            token!("Soldier", 2, 2, 2);
            cast!(CH);
            assert_eq!(hh(g, n), 1)
        }
        10432 => {
            assert_eq!(stat!(CH), (3, 3));
            kill!(CH);
            assert_eq!(my(g), 39);
            assert_eq!(hh(g, FA), 1)
        }
        10434 => {
            cast!(BS);
            token!("Knight", 4, 4);
            other(g, r);
            token!("Knight", 2, 2)
        }
        10435 => {
            assert_eq!(g.obj(find(g, ELF)).controller, A);
            assert!(g.obj(find(g, ELF)).moved_from.is_some())
        }
        10436 => {
            cast!(ME);
            assert_eq!(grave(g, A, ME), 1);
            token!("Druid", 2, 2)
        }
        10438 => {
            assert!(g.obj(find(g, FL)).tapped);
            assert_eq!(g.obj(find(g, FL)).damage, 1)
        }
        10439 => assert_eq!(grave(g, B, "Raging Goblin"), 1),
        10442 => {
            equip(g, r, BE);
            kill!(BE);
            assert_eq!(hh(g, FA), 1)
        }
        10443 => {
            kill!();
            assert_eq!(g.obj(find(g, n)).controller, B);
            assert_eq!(plus(g, find(g, n)), 1)
        }
        10444 => {
            kill!();
            assert_eq!(body(g, ME), 1)
        }
        10445 => {
            assert_eq!(ex(g, A, FA), 1);
            assert_eq!(stat(g, x), (1, 1))
        }
        10446 => {
            token!("Beast", 4, 2);
            cast!("Cartouche of Knowledge", obj(tok(g, "Beast")));
            assert_eq!(hh(g, n), 1)
        }
        10447 => {
            let forests = body(g, FA);
            other(g, r);
            land(g, r, B, FA);
            assert_eq!(opp(g), 40);
            land(g, r, B, FA);
            assert_eq!(body(g, FA), forests + 2);
            assert_eq!(life(g), (40, 37))
        }
        10449 => {
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).token && g.obj(c).attached_to == Some(x)));
            assert_eq!(stat(g, x), (3, 3));
            r.next(g);
            let top = *g.player(A).library.last().unwrap();
            r.attack(g, A, &[x], foe);
            assert_eq!(*g.player(A).library.first().unwrap(), top)
        }
        10450 => {
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(ex(g, B, OP), 1)
        }
        10451 => {
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(hh(g, FA), 2);
            assert_eq!(my(g), 38)
        }
        10453 => {
            assert!(kw!(BE, Intimidate));
            kill!(BE);
            assert_eq!(opp(g), 39)
        }
        10454 => {
            kill!(OP);
            assert_eq!(opp(g), 39);
            kill!();
            assert_eq!(opp(g), 38)
        }
        10455 => {
            r.next(g);
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(hh(g, FA), 2)
        }
        10456 => {
            kill!(ME);
            assert_eq!(my(g), 46)
        }
        10457 => {
            r.next(g);
            cast!(ME);
            assert_eq!(stat!(ME), (4, 1))
        }
        10458 => {
            kill!();
            token!("Elemental", 4, 4)
        }
        10462 => {
            cast!(BS);
            let id = tok(g, "Munitions");
            r.cast(g, B, "Disenchant", Some(obj(id)));
            assert_eq!(opp(g), 38)
        }
        10463 => {
            cast!(ME);
            assert_eq!(opp(g), 39)
        }
        10464 => {
            assert!(g.curses_on(A).is_empty());
            assert_eq!(g.curses_on(B).len(), 1);
            assert_eq!(grave(g, A, "Trespasser's Curse"), 1);
            submit(g, Action::Pass);
            let card = *g
                .player(B)
                .hand
                .iter()
                .find(|&&id| g.obj(id).card.name == SH)
                .unwrap();
            let spells = g.legal_actions_of_card(B, card);
            let can = |target| {
                spells.iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|&t|t==target)))
            };
            assert!(can(foe));
            assert!(!can(me))
        }
        10465 => {
            token!("Wolf", 3, 3);
            assert_eq!(host(g), tok(g, "Wolf"))
        }
        10466 => {
            token!("Mutant", 4, 3);
            assert_eq!(host(g), tok(g, "Mutant"))
        }
        10467 => {
            assert_eq!(body(g, ME), 1);
            assert_eq!(grave(g, A, FA), 3)
        }
        10468 => {
            assert_eq!(stat(g, x), (4, 3));
            assert!(kw(g, x, Haste));
            other(g, r);
            assert_eq!(stat(g, x), (3, 2));
            assert!(!kw(g, x, Haste))
        }
        10470 => {
            assert!(g.obj(find(g, BE)).tapped);
            assert!(kw!(BE, Flying));
            assert_eq!(
                g.obj(find(g, BE))
                    .counters
                    .get(&CounterKind::Named("FLYING".into())),
                Some(&1)
            )
        }
        10471 => {
            assert_eq!(plus(g, x), 2);
            assert_eq!(ex(g, A, ME), 1);
            assert_eq!(ex(g, A, BE), 1);
            assert_eq!(grave(g, A, BS), 1)
        }

        _ => panic!("unexpected arrival index {i}"),
    }
}
