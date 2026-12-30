//! Duel and four-seat Conspiracy regression, including priority-time reveal and per-viewer secrecy.
use mtg_engine::{
    card::Keyword,
    decision::{Opt, Purpose},
    mana::Color,
    Action, CardDb, Decision, DevOp, Event, Game, ObjectId, PlayerId, Step,
    Target::{self, Object as O, Player as P},
    Zone::{self, *},
};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);
const ALL: [PlayerId; 4] = [A, B, C, D];
const F: &str = "Forest";
const BEAR: &str = "Runeclaw Bear";
const GRIZ: &str = "Grizzly Bears";
const DRAKE: &str = "Wind Drake";
const SHOCK: &str = "Shock";
const GROW: &str = "Giant Growth";
const CRAB: &str = "Giant Spider";
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
#[derive(Clone)]
struct T {
    g: Game,
    prefer: &'static str,
    yes: bool,
    shown: usize,
}
impl T {
    fn new(seats: usize) -> Self {
        let g = Game::new(seats as _, 226);
        super::observe_table(&g);
        Self {
            g,
            prefer: BEAR,
            yes: true,
            shown: 0,
        }
    }
    fn play(&mut self, a: Action) {
        let who = self.g.pending().player().unwrap();
        let es = self
            .g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("rejected {a:?} at {:?} {e:?}", self.g.pending()));
        for e in es {
            if let Event::Revealed { player: A, cards } = e {
                self.shown += cards.len()
            }
        }
    }
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..600 {
            if done(&self.g) {
                return;
            }
            let d = self.g.pending();
            if std::env::var_os("AGENDA_TRACE").is_some() && !matches!(d, Decision::Priority { .. })
            {
                eprintln!(" {d:?}")
            }
            self.play(match d {
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.yes)
                }
                Decision::PickTargets { options, .. } if options.contains(&P(B)) => {
                    Action::PickTargets {
                        targets: vec![P(B)],
                    }
                }
                Decision::PickCards {
                    purpose: Purpose::Search,
                    mut options,
                    max,
                    ..
                } => {
                    if std::env::var_os("AGENDA_TRACE").is_some() {
                        eprintln!(
                            "{:?}",
                            options.iter().map(|&c| self.name(c)).collect::<Vec<_>>()
                        )
                    }
                    options.sort_by_key(|&c| self.name(c) != self.prefer);
                    options.truncate(max);
                    Action::PickCards { cards: options }
                }
                Decision::Mulligan { hand, bottom, .. } => Action::Mulligan {
                    keep: true,
                    bottom: hand[..bottom].to_vec(),
                },
                _ => mtg_engine::scenario::default_answer(&self.g).unwrap().1,
            })
        }
        panic!(
            "stalled {} {:?} {:?}",
            self.g.turn,
            self.g.step,
            self.g.pending()
        )
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && quiet(g))
    }
    fn name(&self, id: ObjectId) -> &str {
        &self.g.obj(id).card.name
    }
    fn add(&mut self, db: &mut CardDb, p: PlayerId, n: &str, z: Zone) -> ObjectId {
        self.g.create_card(p, db.get(n).unwrap(), z)
    }
    fn id(&self, p: PlayerId, n: &str) -> ObjectId {
        self.g
            .permanents_of(p)
            .into_iter()
            .find(|&c| self.name(c) == n)
            .unwrap_or_else(|| panic!("missing {n} on board for {p:?}"))
    }
    fn held(&self, n: &str) -> ObjectId {
        *self
            .g
            .player(A)
            .hand
            .iter()
            .find(|&&c| self.name(c) == n)
            .unwrap_or_else(|| panic!("no {n} in hand"))
    }
    fn num(&self, p: PlayerId, n: &str) -> usize {
        self.g
            .permanents_of(p)
            .iter()
            .filter(|&&c| self.name(c) == n)
            .count()
    }
    fn hand(&self, n: &str) -> usize {
        self.g
            .player(A)
            .hand
            .iter()
            .filter(|&&c| self.name(c) == n)
            .count()
    }
    fn pt(&self, c: ObjectId, p: i32, t: i32) {
        let v = self.g.card_view(c);
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)))
    }
    fn has(&self, c: ObjectId, k: Keyword) -> bool {
        self.g.card_view(c).keywords.contains(&k)
    }
    fn cast(&mut self, n: &str, targets: Vec<Target>) {
        self.until(|g| quiet(g) && g.pending().player() == Some(A));
        self.play(Action::cast(self.held(n), targets));
        self.until(quiet)
    }
    fn ok(&self, n: &str) -> bool {
        !self.g.legal_actions_of_card(A, self.held(n)).is_empty()
    }
    fn atk(&mut self, c: ObjectId) {
        self.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.play(Action::DeclareAttackers {
            attackers: vec![(c, P(B))],
        });
        self.until(quiet)
    }
    fn has_mana(&self, c: ObjectId) -> bool {
        self.g.legal_mana_actions(A, &|id| id == c).iter().any(|a| {
            matches!(
                a,
                Action::ActivateMana {
                    color: Some(Color::R),
                    ..
                }
            )
        })
    }
    fn check_secret(&mut self, id: ObjectId, expected: (String, Vec<String>)) {
        assert!(self.g.agenda_hidden(id));
        assert!(self.g.card_view(id).face_down);
        assert_eq!(self.g.obj(id).def.name, "");
        assert_eq!(self.g.obj(id).card.name, "");
        assert_eq!(self.g.agenda_for(id, A), Some(expected.clone()));
        assert_eq!(
            self.g.card_view_for(id, A).real_name.as_deref(),
            Some(expected.0.as_str())
        );
        for &enemy in &ALL[1..self.g.players.len()] {
            assert!(self.g.agenda_for(id, enemy).is_none());
            let v = self.g.card_view_for(id, enemy);
            assert_eq!(v.name, "");
            assert!(v.real_name.is_none() && v.face_down)
        }
        let actions = self.g.legal_actions_of_card(A, id);
        assert_eq!(actions.len(), 1);
        let action = actions[0].clone();
        let mut u = self.g.clone();
        u.submit(A, Action::Pass).unwrap();
        assert_eq!(u.pending().player(), Some(B));
        assert!(u.legal_actions_of_card(B, id).is_empty());
        assert!(u.submit(B, action.clone()).is_err());
        assert!(u.agenda_hidden(id));
        let turn = self.g.turn;
        let step = self.g.step;
        let len = self.g.stack.len();
        self.play(action.clone());
        assert_eq!(
            (self.g.turn, self.g.step, self.g.stack.len()),
            (turn, step, len)
        );
        assert_eq!(self.g.pending().player(), Some(A));
        assert!(!self.g.agenda_hidden(id));
        for &viewer in &ALL[..self.g.players.len()] {
            let v = self.g.card_view_for(id, viewer);
            assert_eq!(v.name, expected.0);
            assert!(!v.face_down);
            assert_eq!(self.g.agenda_for(id, viewer), Some(expected.clone()))
        }
        assert!(self.g.submit(A, action).is_err());
        self.shown = 0
    }
}
fn decks(t: &mut T, db: &mut CardDb) {
    for &p in &ALL[..t.g.players.len()] {
        for n in [BEAR, DRAKE, SHOCK, GRIZ].repeat(10) {
            t.add(db, p, n, Library);
        }
    }
}
fn opening(i: usize, n: &str, db: &mut CardDb, seats: usize) {
    let mut t = T::new(seats);
    decks(&mut t, db);
    let def = db.get(n).unwrap();
    let outside = t.add(db, A, F, Sideboard);
    let wrong = t.add(db, A, BEAR, Sideboard);
    let extra = t.add(db, A, "Island", Sideboard);
    if i == 20 {
        let mut g = t.g.clone();
        g.create_card(A, db.get(F).unwrap(), Library);
        assert!(g.add_conspiracy(A, def.clone(), vec![]).is_err())
    }
    let owner = if i == 16 {
        if seats == 2 {
            B
        } else {
            C
        }
    } else {
        A
    };
    let source = t.g.add_conspiracy(owner, def.clone(), vec![]).unwrap();
    let mut setup = t.g.clone();
    t.g.start(A, 7);
    match i {
        3 => {
            let hands = t.g.backup_plan_hands(A).unwrap();
            assert_eq!(hands.len(), 2);
            assert!(hands.iter().all(|h| h.len() == 7));
            assert!(hands[0].iter().all(|id| !hands[1].contains(id)));
            for &p in &ALL[1..seats] {
                assert!(t.g.backup_plan_hands(p).is_none())
            }
            assert!(matches!(
                t.g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::ChoosePile,
                    player: A,
                    ..
                }
            ));
            t.play(Action::PickOptions { picks: vec![1] });
            assert!(matches!(
                t.g.pending(),
                Decision::Mulligan { player: A, .. }
            ));
            assert_eq!(t.g.player(A).hand, hands[1]);
            assert_eq!(t.g.player(A).library.len(), 33);
            assert!(hands[0].iter().all(|id| t.g.player(A).library.contains(id)));
            assert!(t.g.backup_plan_hands(A).is_none())
        }
        7 => {
            assert!(matches!(
                t.g.pending(),
                Decision::PickNumber {
                    player: A,
                    min: 1,
                    max: 3,
                    ..
                }
            ));
            assert!(t.g.player(A).hand.is_empty());
            assert!(t.g.submit(A, Action::PickNumber { n: 4 }).is_err());
            t.play(Action::PickNumber { n: 2 });
            assert_eq!(t.g.conspiracy_number(source), Some(2));
            t.phase(A, Step::Main1);
            for &id in &t.g.player(A).hand.clone() {
                t.g.dev(DevOp::Remove { card: id }).unwrap();
            }
            for name in [BEAR, DRAKE, SHOCK] {
                t.g.dev(DevOp::Put {
                    owner: A,
                    def: db.get(name).unwrap(),
                    zone: Hand,
                    count: 1,
                    ready: true,
                    bottom: false,
                })
                .unwrap();
            }
            t.g.dev(DevOp::Mana {
                player: A,
                colors: vec![5],
                amount: 3,
            })
            .unwrap();
            assert!(t.ok(BEAR));
            assert!(!t.ok(DRAKE));
            assert!(!t.ok(SHOCK));
            t.cast(BEAR, vec![]);
            assert_eq!(t.num(A, BEAR), 1)
        }
        9 | 19 => {
            t.phase(A, Step::Upkeep);
            let token = if i == 9 {
                "Soldier Token"
            } else {
                "Construct Token"
            };
            let id = t.id(A, token);
            assert!(t.g.obj(id).token && t.has(id, Keyword::Defender));
            t.pt(id, 1, if i == 9 { 2 } else { 1 });
            for &p in &ALL[1..seats] {
                t.phase(p, Step::Upkeep);
                if i == 9 {
                    let gob = t.id(p, "Goblin Token");
                    t.pt(gob, 1, 1);
                    assert!(t.g.obj(gob).token);
                    assert!(t.g.cant_block(gob))
                }
            }
            t.phase(A, Step::Upkeep);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.num(A, token), 1);
            if i == 9 {
                assert_eq!(t.num(B, "Goblin Token"), 1)
            }
        }
        16 => {
            assert_eq!(t.g.first_player, owner);
            assert_eq!(t.g.active, owner);
            assert_eq!(t.g.pending().player(), Some(owner));
            let rival = if seats == 2 { A } else { D };
            setup.add_conspiracy(rival, def, vec![]).unwrap();
            setup.start(B, 7);
            assert!([owner, rival].contains(&setup.first_player))
        }
        20 => {
            assert_eq!(t.g.player(A).hand.len(), 5);
            assert_eq!(t.g.player(B).hand.len(), 7);
            t.play(Action::Mulligan {
                keep: false,
                bottom: vec![],
            });
            // The duel pays for the first mulligan and the starting player skips the first draw.
            // Check these separately so two offsetting errors cannot cancel.
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.player(A).hand.len(), if seats == 2 { 4 } else { 5 });
            t.phase(A, Step::Main1);
            assert!(t.g.legal_actions_of_card(A, outside).is_empty());
            let action =
                t.g.legal_actions_of_card(A, source)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
            let before = t.g.player(A).hand.len();
            assert_eq!(before, if seats == 2 { 4 } else { 6 });
            t.play(action);
            t.until(quiet);
            assert_eq!(t.g.player(A).hand.len(), before - 1);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert!(t.g.legal_actions_of_card(A, wrong).is_empty());
            t.play(Action::PlayLand {
                card: outside,
                back: false,
            });
            t.until(quiet);
            let land = t.id(A, F);
            assert!(t.has_mana(land));
            t.play(Action::ActivateMana {
                source: land,
                index: 1,
                color: Some(Color::R),
            });
            assert_eq!(t.g.player(A).pool.counts()[3], 1);
            assert!(t.g.may_play_outside(A, extra));
            t.phase(B, Step::Main1);
            assert!(!t.g.may_play_outside(A, extra));
        }
        _ => unreachable!(),
    }
}
pub(super) fn check(row: &Value, db: &mut CardDb) {
    check_table(row, db, 4);
}

pub(crate) fn check_table(row: &Value, db: &mut CardDb, seats: usize) {
    assert!(matches!(seats, 2 | 4));
    let n = row["name"].as_str().unwrap();
    let i = row["conspiracy"].as_u64().unwrap() as usize;
    if matches!(i, 3 | 7 | 9 | 16 | 19 | 20) {
        return opening(i, n, db, seats);
    }
    let mut t = T::new(seats);
    let def = db.get(n).unwrap();
    if i == 1 {
        for _ in 0..34 {
            t.add(db, A, BEAR, Library);
        }
        assert!(!t.g.conspiracy_deck_legal(A, 40));
        t.g.add_conspiracy(A, def.clone(), vec![]).unwrap();
        assert_eq!(t.g.conspiracy_minimum(A, 40), 35);
        assert!(!t.g.conspiracy_deck_legal(A, 40));
        t.add(db, A, SHOCK, Library);
        assert!(t.g.conspiracy_deck_legal(A, 40));
        assert!(!t.g.conspiracy_deck_legal(B, 40));
        for &p in &ALL[1..seats] {
            for _ in 0..40 {
                t.add(db, p, BEAR, Library);
            }
            assert!(t.g.conspiracy_deck_legal(p, 40))
        }
        t.g.start(A, 7);
        assert_eq!(t.g.player(A).hand.len(), 7);
        assert_eq!(t.g.player(A).library.len(), 28);
        t.phase(A, Step::Main1);
        return;
    }
    if i == 24 {
        let def = db.get(n).unwrap();
        for excluded in [false, true] {
            let mut state = T::new(seats);
            decks(&mut state, db);
            let unused = excluded.then(|| state.add(db, A, BEAR, Sideboard));
            state.g.add_conspiracy(A, def.clone(), vec![]).unwrap();
            state.g.start(A, 7);
            state.phase(A, Step::Main1);
            if let Some(card) = unused {
                state
                    .g
                    .dev(DevOp::Move {
                        card,
                        zone: Hand,
                        bottom: false,
                    })
                    .unwrap();
            }
            state
                .g
                .dev(DevOp::Put {
                    owner: A,
                    def: db.get(F).unwrap(),
                    zone: Battlefield,
                    count: 1,
                    ready: true,
                    bottom: false,
                })
                .unwrap();
            let land = state.id(A, F);
            assert_eq!(state.has_mana(land), !excluded);
            if !excluded {
                state.play(Action::ActivateMana {
                    source: land,
                    index: 1,
                    color: Some(Color::R),
                });
                assert_eq!(state.g.player(A).pool.counts()[3], 1)
            }
        }
        return;
    }
    let names: Vec<String> = match i {
        5 | 13 => vec![SHOCK.into()],
        21 => vec![BEAR.into(), DRAKE.into()],
        10 | 23 => vec![],
        _ => vec![BEAR.into()],
    };
    let a = t.add(db, A, BEAR, Battlefield);
    let griz = t.add(db, A, GRIZ, Battlefield);
    let b = t.add(db, B, BEAR, Battlefield);
    let crab = t.add(db, A, CRAB, Battlefield);
    for &p in &ALL[..t.g.players.len()] {
        for name in [BEAR, DRAKE, SHOCK, GRIZ].repeat(3) {
            t.add(db, p, name, Library);
        }
    }
    for name in [BEAR, GRIZ, SHOCK, DRAKE, GROW] {
        t.add(db, A, name, Hand);
    }
    let lands = match i {
        4 | 10 => vec![F],
        22 => vec!["Island"; 2],
        _ => vec![F, F, "Island", "Island", "Mountain", "Plains", "Swamp"],
    };
    for land in lands {
        t.add(db, A, land, Battlefield);
    }
    let mut omitted = t.g.clone();
    let id = t.g.add_conspiracy(A, def.clone(), names.clone()).unwrap();
    assert_eq!(t.g.command_cards_of(A), vec![id]);
    t.g.track.turn_first = t.g.objects.len() as u32;
    t.g.start_at(9, A, Step::Main1);
    if !names.is_empty() {
        assert!(omitted.add_conspiracy(A, def.clone(), vec![]).is_err());
        if i == 21 {
            assert!(omitted
                .add_conspiracy(A, def.clone(), vec![BEAR.into(), BEAR.into()])
                .is_err())
        }
        if matches!(i, 4 | 22) {
            assert!(!t.ok(BEAR))
        }
        if i == 11 {
            assert!(!t.has(a, Keyword::Haste))
        }
        if i == 18 {
            assert!(!t.has_mana(a))
        }
        if i == 12 {
            assert!(t.g.legal_actions_of_card(A, a).is_empty())
        }
        if i == 13 {
            let mut late = t.clone();
            late.play(Action::cast(late.held(SHOCK), vec![P(B)]));
            assert_eq!(late.g.stack.len(), 1);
            late.check_secret(id, (n.to_string(), names.clone()));
            late.until(quiet);
            assert_eq!(late.g.player(A).hand.len(), 4);
            assert_eq!(late.g.player(B).life, 18);
        }
        t.check_secret(id, (n.to_string(), names));
        assert!(t.g.add_conspiracy(A, def.clone(), vec![]).is_err());
    }
    // Refusing the optional payment/search or copying nothing cannot
    // consume mana, create tokens or draw extra cards.
    if matches!(i, 0 | 2 | 5 | 6 | 8 | 13 | 15 | 17 | 21) {
        let mut no = t.clone();
        no.yes = false;
        match i {
            0 => {
                no.atk(a);
                assert!(!no.has(a, Keyword::Indestructible))
            }
            2 => {
                no.g.dev(DevOp::Move {
                    card: a,
                    zone: Graveyard,
                    bottom: false,
                })
                .unwrap();
                no.until(quiet);
                assert_eq!(no.num(A, "Zombie Token"), 0)
            }
            5 | 13 => {
                no.cast(SHOCK, vec![P(B)]);
                assert_eq!(no.g.player(B).life, 18);
                assert_eq!(no.g.player(A).hand.len(), 4)
            }
            6 => {
                no.cast(GROW, vec![O(a)]);
                no.pt(a, 5, 5);
                let mut other = t.clone();
                other.cast(GROW, vec![O(griz)]);
                other.pt(griz, 5, 5)
            }
            8 => {
                no.atk(a);
                no.phase(A, Step::Main2);
                assert_eq!(no.g.player(A).hand.len(), 5)
            }
            15 => {
                no.phase(A, Step::BeginCombat);
                no.pt(a, 2, 2)
            }
            17 | 21 => {
                no.cast(BEAR, vec![]);
                assert_eq!(no.hand(BEAR), 0);
                assert_eq!(no.hand(DRAKE), 1);
                assert_eq!(no.shown, 0)
            }
            _ => unreachable!(),
        }
    }
    match i {
        0 => {
            t.atk(a);
            assert!(t.has(a, Keyword::Indestructible));
            assert!(!t.has(griz, Keyword::Indestructible));
            t.cast(SHOCK, vec![O(a)]);
            assert_eq!(t.g.obj(a).zone, Battlefield);
            t.phase(B, Step::Main1);
            assert!(!t.has(a, Keyword::Indestructible))
        }
        2 => {
            t.g.dev(DevOp::Move {
                card: a,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            t.until(quiet);
            let tok = t.id(A, "Zombie Token");
            assert!(t.g.obj(tok).tapped);
            t.pt(tok, 2, 2)
        }
        4 | 22 => {
            assert!(t.ok(BEAR));
            assert!(!t.ok(GRIZ));
            t.cast(BEAR, vec![]);
            assert_eq!(t.num(A, BEAR), 2)
        }
        5 | 13 => {
            t.cast(SHOCK, vec![P(B)]);
            assert_eq!(t.g.player(B).life, if i == 5 { 16 } else { 18 });
            assert_eq!(t.g.player(A).hand.len(), if i == 5 { 4 } else { 5 })
        }
        6 => {
            t.cast(GROW, vec![O(a)]);
            t.pt(a, 8, 8);
            t.pt(griz, 2, 2)
        }
        8 => {
            t.atk(a);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(B).life, 18);
            assert_eq!(t.g.player(A).hand.len(), 6)
        }
        10 => {
            assert!(!t.ok(GROW));
            assert!(t.ok(BEAR));
            t.cast(BEAR, vec![]);
            t.g.dev(DevOp::Mana {
                player: A,
                colors: vec![4],
                amount: 1,
            })
            .unwrap();
            assert!(!t.ok(GRIZ));
            assert!(!t.ok(GROW))
        }
        11 => {
            assert!(t.has(a, Keyword::Haste));
            assert!(!t.has(griz, Keyword::Haste) && !t.has(b, Keyword::Haste));
            t.cast(BEAR, vec![]);
            assert_eq!(
                t.g.attack_candidates()
                    .iter()
                    .filter(|&&c| t.name(c) == BEAR)
                    .count(),
                2
            )
        }
        12 => {
            assert!(t.g.legal_actions_of_card(A, griz).is_empty());
            t.play(Action::Activate {
                source: a,
                index: 0,
                choices: Default::default(),
            });
            t.until(quiet);
            t.pt(a, 3, 2);
            t.phase(B, Step::Main1);
            t.pt(a, 2, 2)
        }
        14 => {
            t.cast(BEAR, vec![]);
            let entered =
                t.g.permanents_of(A)
                    .into_iter()
                    .find(|&c| c != a && t.name(c) == BEAR)
                    .unwrap();
            t.pt(entered, 3, 3);
            t.pt(a, 2, 2)
        }
        15 => {
            t.phase(A, Step::BeginCombat);
            t.pt(a, 3, 3);
            t.pt(griz, 2, 2)
        }
        17 => {
            t.cast(BEAR, vec![]);
            assert_eq!(t.hand(BEAR), 3);
            assert_eq!(t.hand(DRAKE), 1);
            assert_eq!(t.shown, 3)
        }
        18 => {
            assert!(t.has_mana(a));
            assert!(!t.has_mana(griz));
            t.play(Action::ActivateMana {
                source: a,
                index: 0,
                color: Some(Color::R),
            });
            assert!(t.g.obj(a).tapped);
            assert_eq!(t.g.player(A).pool.counts()[3], 1)
        }
        21 => {
            t.prefer = BEAR;
            t.cast(BEAR, vec![]);
            assert_eq!(t.hand(BEAR), 0);
            assert_eq!(t.hand(DRAKE), 2);
            t.prefer = DRAKE;
            t.cast(DRAKE, vec![]);
            assert_eq!(t.hand(BEAR), 1);
            assert_eq!(t.hand(DRAKE), 1);
            assert_eq!(t.shown, 2)
        }
        23 => {
            t.pt(crab, 2, 4);
            t.atk(crab);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(B).life, 16)
        }
        _ => panic!("unexpected {n}"),
    }
}
