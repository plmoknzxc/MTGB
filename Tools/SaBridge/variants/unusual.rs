//! Four-player acceptance scenarios for supplemental scripts.
use mtg_engine::{
    card::{Border, Keyword},
    decision::{Opt, Purpose},
    deck_notes::DeckNote,
    Action, CardDb, Choices, Decision, DevOp, Game, ObjectId, PlayerId, Step,
    Target::{self, Object as O, Player as P},
    Zone::{self, *},
};
use serde_json::Value;
use std::sync::Arc;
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
const ROCK: &str = "Memnite";
const OPEN: &str = "Step Right Up";
const BUILD: &str = "Joyride Rigger";
const ATTR: &str = "Information Booth";
const CON: &str = "Faerie Aerie";
const PICK: &str = "Pick-a-Beeble";
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
#[derive(Clone)]
struct T {
    g: Game,
    aim: Vec<Target>,
    prefer: &'static str,
    yes: bool,
    gear: usize,
}
impl T {
    fn play(&mut self, a: Action) {
        let who = self.g.pending().player().unwrap();
        self.g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("rejected {a:?} at {:?} {e:?}", self.g.pending()));
    }
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..500 {
            if done(&self.g) {
                return;
            }
            let d = self.g.pending();
            if std::env::var_os("UNUSUAL_TRACE").is_some()
                && !matches!(d, Decision::Priority { .. })
            {
                eprintln!(" {d:?}")
            }
            self.play(match d {
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.yes)
                }
                Decision::PickOptions {
                    purpose: Purpose::ChooseSprocket,
                    options,
                    ..
                } => Action::PickOptions {
                    picks: vec![options
                        .iter()
                        .position(|k| *k == Opt::Mode(self.gear))
                        .unwrap()],
                },
                Decision::PickOptions {
                    purpose: Purpose::ChooseSticker,
                    ..
                } => Action::PickOptions { picks: vec![0] },
                Decision::PickTargets {
                    options, min, max, ..
                } => {
                    let picked = self
                        .aim
                        .iter()
                        .filter(|x| options.contains(x))
                        .copied()
                        .take(max)
                        .collect::<Vec<_>>();
                    if picked.len() >= min && !picked.is_empty() {
                        Action::PickTargets { targets: picked }
                    } else {
                        mtg_engine::scenario::default_answer(&self.g).unwrap().1
                    }
                }
                Decision::PickCards {
                    purpose: Purpose::ChooseStickerTarget,
                    options,
                    ..
                } => {
                    let host = self.id(A, BEAR);
                    assert!(options.contains(&host));
                    Action::PickCards { cards: vec![host] }
                }
                Decision::PickCards {
                    purpose:
                        Purpose::Dig
                        | Purpose::CastCard
                        | Purpose::Search
                        | Purpose::Sacrifice
                        | Purpose::CrankContraptions,
                    mut options,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&c| self.name(c) != self.prefer);
                    options.truncate(max);
                    Action::PickCards { cards: options }
                }
                Decision::PickCards {
                    purpose: Purpose::SeparatePiles,
                    options,
                    ..
                } => Action::PickCards {
                    cards: options[..2].to_vec(),
                },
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
    fn atk(&mut self, c: ObjectId) {
        self.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.play(Action::DeclareAttackers {
            attackers: vec![(c, P(B))],
        });
        self.until(quiet)
    }
    fn dev(&mut self, op: DevOp) {
        self.g.dev(op).unwrap();
        self.until(quiet)
    }
    fn put(&mut self, db: &mut CardDb, p: PlayerId, n: &str, z: Zone) {
        self.dev(DevOp::Put {
            owner: p,
            def: db.get(n).unwrap(),
            zone: z,
            count: 1,
            ready: true,
            bottom: false,
        })
    }
    fn kill(&mut self, c: ObjectId) {
        self.dev(DevOp::Move {
            card: c,
            zone: Graveyard,
            bottom: false,
        })
    }
    fn rig(&mut self, result: i32) {
        self.dev(DevOp::RigRoll { result })
    }
    fn visit(&mut self, result: i32) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Upkeep);
        self.rig(result);
        self.phase(A, Step::Main1)
    }
    fn activate(&mut self, n: &str, choices: Choices) {
        self.play(Action::Activate {
            source: self.id(A, n),
            index: 0,
            choices,
        });
        self.until(quiet)
    }
    fn opened(&self, n: usize) {
        assert_eq!(self.g.attraction_deck_len(A), 10 - n);
        assert_eq!(self.num(A, ATTR), n);
        if n > 0 {
            assert!(self.g.attraction_lights(self.id(A, ATTR)).contains(&6))
        }
    }
    fn assembled(&self, n: usize) {
        assert_eq!(self.g.contraption_deck_len(A), 15 - n);
        assert_eq!(self.num(A, CON), n);
        if n > 0 {
            assert!(self.g.contraption_sprocket(self.id(A, CON)).is_some())
        }
    }
}
fn fixture(db: &mut CardDb, n: &str, i: usize, noted: bool) -> T {
    let mut g = Game::new(4, 226);
    for p in ALL {
        for name in [BEAR, ROCK] {
            g.create_card(p, db.get(name).unwrap(), Battlefield);
        }
        for name in [BEAR, GRIZ, DRAKE, F, SHOCK].repeat(4) {
            g.create_card(p, db.get(name).unwrap(), Library);
        }
        g.create_card(p, db.get(SHOCK).unwrap(), Hand);
        g.create_card(p, db.get(DRAKE).unwrap(), Graveyard);
        g.set_attraction_deck(
            p,
            vec![db.get(if i == 80 { PICK } else { ATTR }).unwrap(); 10],
        );
        g.set_contraption_deck(p, vec![db.get(CON).unwrap(); 15]);
    }
    if matches!(i, 3 | 10 | 21 | 22 | 25 | 39 | 54 | 78 | 81) {
        g.start_virtual_ante();
        assert_eq!(g.virtual_ante().len(), 4);
        g.start_virtual_ante();
        assert_eq!(g.virtual_ante().len(), 4);
    }
    if i == 8 {
        g.set_virtual_booster_pool(
            [F, BEAR, GRIZ, DRAKE, SHOCK, ROCK]
                .repeat(3)
                .iter()
                .map(|&n| db.get(n).unwrap())
                .collect(),
        );
    }
    if i == 42 {
        g.create_card(B, db.get(BEAR).unwrap(), Sideboard);
    }
    if i == 50 {
        g.set_teams(vec![0, 1, 0, 1]);
    }
    if i == 13 && noted {
        for p in [A, A, B] {
            g.create_card(p, db.get(n).unwrap(), Sideboard);
        }
    }
    if i == 19 {
        g.set_sticker_sheets(A, vec![db.get("Ancestral Hot Dog Minotaur").unwrap()]);
    }
    if noted {
        match i {
            17 | 48 | 59 | 65 => {
                g.set_deck_note(
                    A,
                    n,
                    DeckNote {
                        names: if i == 17 {
                            vec![F.into(), F.into(), GRIZ.into()]
                        } else {
                            vec![BEAR.into()]
                        },
                        guessed: i == 65,
                        ..Default::default()
                    },
                );
            }
            _ => {}
        }
    }
    if i == 9 || i == 62 {
        let mut silver = db.get(BUILD).unwrap();
        Arc::make_mut(&mut silver).border = Border::Silver;
        g.create_card(A, silver, Hand);
        let mut white = db.get(GRIZ).unwrap();
        Arc::make_mut(&mut white).border = Border::White;
        g.create_card(A, white, Hand);
    }
    if matches!(i, 15 | 16 | 43 | 68 | 71) {
        g.create_card(A, db.get(BUILD).unwrap(), Hand);
    }
    if matches!(i, 26 | 64 | 66) {
        g.create_card(A, db.get(OPEN).unwrap(), Hand);
    }
    if i == 69 {
        g.create_card(A, db.get("Steamflogger Temp").unwrap(), Hand);
    }
    if i == 19 {
        g.create_card(A, db.get(n).unwrap(), Hand);
    }
    g.create_card(A, db.get(n).unwrap(), Hand);
    g.track.turn_first = g.objects.len() as u32;
    g.start_at(8, A, Step::Main1);
    let mut t = T {
        g,
        aim: vec![P(B)],
        prefer: ROCK,
        yes: true,
        gear: 0,
    };
    for player in [A, B] {
        t.dev(DevOp::Mana {
            player,
            colors: vec![0, 1, 2, 3, 4, 5],
            amount: 14,
        })
    }
    t
}
pub(super) fn check(row: &Value, db: &mut CardDb) {
    let n = row["name"].as_str().unwrap();
    let i = row["unusual"].as_u64().unwrap() as usize;
    if i == 83 {
        return urza_checks(db);
    }
    let mut t = fixture(db, n, i, true);
    if matches!(
        i,
        11 | 28 | 30 | 35 | 37 | 42 | 44 | 45 | 47 | 57 | 58 | 61 | 74 | 77
    ) {
        return more_check(row, db, n, i, t);
    }
    if matches!(i, 5 | 34 | 41 | 82) {
        return rare_check(db, n, i, t);
    }
    if matches!(i, 4 | 7 | 12 | 36 | 46 | 76) {
        return pool_check(db, n, i, t);
    }
    let a = t.id(A, BEAR);
    let b = t.id(B, BEAR);
    let rock = t.id(A, ROCK);
    if matches!(
        i,
        1 | 3 | 6 | 8 | 10 | 13 | 21 | 22 | 25 | 31 | 39 | 50 | 54 | 78 | 81
    ) {
        return table_check(db, n, i, t);
    }
    if matches!(i, 15 | 16 | 43 | 71) {
        t.cast(BUILD, vec![]);
        t.assembled(1)
    }
    if i == 26 {
        t.cast(OPEN, vec![])
    }
    if i == 72 {
        t.rig(4)
    }
    if i == 75 {
        t.put(db, B, BUILD, Battlefield);
        assert_eq!(t.num(B, CON), 1)
    }
    let mut choices = Choices::default();
    match i {
        19 => choices.modes = vec![0, 2],
        32 => choices.targets = vec![vec![O(b)]],
        33 => choices.targets = vec![vec![O(t.id(B, ROCK))]],
        38 => choices.x = 3,
        43 => {
            choices.x = 1;
            choices.sacrifice = vec![t.id(A, CON)]
        }
        63 => {
            t.play(Action::Pass);
            let h = t.g.player(B).hand[0];
            t.play(Action::cast(h, vec![P(A)]));
            t.until(|g| g.pending().player() == Some(A));
            let id = t.g.stack.last().unwrap().card.unwrap();
            choices.targets = vec![vec![O(id)]]
        }
        _ => {}
    }
    t.play(Action::Cast {
        card: t.held(n),
        choices,
    });
    t.until(quiet);
    match i {
        0 => {
            let host = t.id(A, n);
            assert!(t.g.obj(host).tapped);
            t.kill(host);
            t.opened(1);
            assert_eq!(t.num(A, n), 0);
            t.visit(2);
            assert_eq!(t.num(A, n), 0);
            t.visit(6);
            assert!(t.g.obj(t.id(A, n)).tapped)
        }
        2 => {
            let host = t.id(A, n);
            assert!(t.has(host, Keyword::Flying));
            t.activate(
                n,
                Choices {
                    sacrifice: vec![rock],
                    ..Default::default()
                },
            );
            assert_eq!(t.num(A, ROCK), 0);
            t.assembled(1)
        }
        9 => {
            let host = t.id(A, n);
            t.cast(BUILD, vec![]);
            t.pt(host, 2, 2);
            t.cast(GRIZ, vec![]);
            assert!(t.has(host, Keyword::DoubleStrike));
            assert!(t.g.can_block(b, host));
            t.cast(SHOCK, vec![P(B)]);
            assert!(!t.g.can_block(b, host));
            t.phase(B, Step::Main1);
            assert!(t.g.can_block(b, host));
            assert!(!t.has(host, Keyword::DoubleStrike))
        }
        14 => {
            let host = t.id(A, n);
            assert!(t.has(host, Keyword::Flying));
            t.pt(host, 3, 3);
            assert_eq!(t.num(A, ROCK), 0);
            t.assembled(1);
            let mut u = fixture(db, n, i, false);
            u.yes = false;
            u.cast(n, vec![]);
            u.assembled(0);
            u.pt(u.id(A, n), 1, 1)
        }
        15 => {
            t.activate(n, Choices::default());
            assert_eq!(t.g.crank_counter(A), 1);
            assert_eq!(t.num(A, "Faerie Spy Token"), 2)
        }
        16 => {
            let host = t.id(A, n);
            assert!(t.has(host, Keyword::Flying));
            let gear = t.id(A, CON);
            assert_eq!(t.g.contraption_sprocket(gear), Some(1));
            let mut u = t.clone();
            u.play(Action::Activate {
                source: host,
                index: 0,
                choices: Choices::targets(vec![vec![O(gear)]]),
            });
            u.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::ChooseSprocket,
                        ..
                    }
                )
            });
            assert!(
                matches!(u.g.pending(),Decision::PickOptions{options,..}if options==vec![Opt::Mode(1),Opt::Mode(2)])
            );
            t.gear = 1;
            t.activate(n, Choices::targets(vec![vec![O(gear)]]));
            assert_eq!(t.g.contraption_sprocket(gear), Some(2));
            t.assembled(1)
        }
        17 => {
            let host = t.id(A, n);
            t.pt(host, 3, 3);
            let mut u = fixture(db, n, i, false);
            u.cast(n, vec![]);
            assert_eq!(u.num(A, n), 0)
        }
        18 => {
            t.opened(1);
            assert!(t.g.obj(t.id(A, F)).tapped);
            assert_eq!(t.g.player(A).library.len(), 19)
        }
        19 => {
            t.opened(1);
            assert_eq!(t.g.tickets_of(A), 2);
            t.rig(6);
            let h = t.g.player(A).hand.len();
            t.play(Action::Cast {
                card: t.held(n),
                choices: Choices {
                    modes: vec![1, 3],
                    ..Default::default()
                },
            });
            t.until(quiet);
            assert_eq!(t.g.player(A).hand.len(), h);
            assert_eq!(t.g.stickers_on(a).len(), 1)
        }
        20 => {
            t.opened(1);
            assert_eq!(t.num(A, "Clown Robot Token"), 0);
            t.visit(1);
            assert_eq!(t.num(A, "Clown Robot Token"), 1);
            t.visit(3);
            assert_eq!(t.num(A, "Clown Robot Token"), 1);
            let tok = t.id(A, "Clown Robot Token");
            t.pt(tok, 1, 1);
            assert!(t.g.obj(tok).token)
        }
        23 | 51 | 53 | 55 | 56 => {
            t.opened(1);
            let host = t.id(A, n);
            if i == 51 {
                assert!(t.has(host, Keyword::Reach))
            }
            let count = t.g.player(A).hand.len();
            t.visit(6);
            assert_eq!(t.g.player(A).hand.len(), count + 2);
            assert_eq!(t.g.attraction_deck_len(B), 10)
        }
        24 => {
            t.opened(1);
            t.visit(2);
            assert_eq!(ALL.map(|p| t.g.player(p).life), [21, 19, 19, 19]);
            t.aim = vec![O(b)];
            t.visit(4);
            assert!(t.g.obj(b).tapped);
            t.aim = vec![O(t.g.player(A).graveyard[0])];
            let drakes = t.hand(DRAKE);
            t.visit(6);
            assert_eq!(t.hand(DRAKE), drakes + 1)
        }
        26 => {
            t.opened(3);
            let h = t.g.player(A).hand.len();
            t.phase(A, Step::End);
            assert_eq!(t.g.player(A).hand.len(), h + 1);
            assert_eq!(t.g.player(A).life, 19);
            let mut u = fixture(db, n, i, true);
            u.cast(n, vec![]);
            u.phase(A, Step::End);
            assert_eq!(u.g.player(A).life, 20)
        }
        27 => {
            let host = t.id(A, n);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.atk(host);
            t.phase(A, Step::Main2);
            assert_eq!(t.num(A, "Squirrel Token"), 4);
            t.pt(t.id(A, "Squirrel Token"), 2, 2);
            assert_eq!(t.g.player(B).life, 16)
        }
        29 | 79 => {
            assert_eq!(
                ALL.map(|p| t.g.player(p).life),
                [if i == 29 { 5 } else { 1 }; 4]
            );
            assert_eq!(t.g.turn, 1);
            t.dev(DevOp::Win { player: A });
            assert_eq!(t.g.turn, 8);
            if i == 29 {
                assert_eq!(t.g.player(A).hand.len(), 3);
                assert_eq!(t.g.player(A).library.len(), 18)
            } else {
                t.cast(SHOCK, vec![P(B)]);
                assert_eq!(t.g.player(B).life, 16)
            }
        }
        32 | 33 => {
            assert_eq!(t.num(B, if i == 32 { BEAR } else { ROCK }), 0);
            t.assembled(1)
        }
        38 => t.assembled(3),
        40 | 67 => {
            t.assembled(1);
            if i == 67 {
                assert!(t.has(t.id(A, n), Keyword::Deathtouch))
            }
        }
        43 => {
            assert_eq!(t.g.scrapyard_len(A), 1);
            assert_eq!(t.g.contraption_deck_len(A), 12);
            assert_eq!(t.num(A, CON), 2)
        }
        48 => {
            t.pt(a, 3, 3);
            assert!(t.has(a, Keyword::Lifelink) && t.has(t.id(A, n), Keyword::Lifelink));
            t.kill(a);
            assert!(!t.has(t.id(A, n), Keyword::Lifelink))
        }
        49 => {
            for p in ALL {
                assert_eq!(t.g.player(p).life, 10);
                assert_eq!(t.g.player(p).hand.len(), 7);
                assert_eq!(t.g.permanents_of(p).len(), 0);
                assert!(t.g.player(p).graveyard.is_empty());
                assert_eq!(t.g.player(p).exile.len(), if p == A { 4 } else { 3 })
            }
        }
        52 => {
            let host = t.id(A, n);
            assert!(t.has(host, Keyword::Menace));
            t.opened(0);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.atk(host);
            t.phase(A, Step::Main2);
            t.opened(1)
        }
        59 | 65 => {
            if i == 65 {
                assert!(t.has(t.id(A, n), Keyword::Flying))
            } else {
                assert_eq!(t.hand(BEAR), 1)
            }
            assert_eq!(t.g.player(A).library.len(), 19);
            let mut u = fixture(db, n, i, false);
            u.cast(n, vec![]);
            assert_eq!(u.g.player(A).library.len(), 20)
        }
        60 => {
            let host = t.id(A, n);
            t.opened(1);
            assert!(!t.has(host, Keyword::Indestructible));
            t.visit(6);
            assert!(t.has(host, Keyword::Indestructible));
            t.phase(B, Step::Main1);
            assert!(!t.has(host, Keyword::Indestructible))
        }
        62 => {
            t.activate(n, Choices::default());
            assert_eq!(t.num(A, n), 0);
            assert_eq!(t.num(A, BUILD), 1);
            assert_eq!(t.num(A, GRIZ), 0)
        }
        63 => {
            assert_eq!(t.g.player(A).life, 20);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
            t.assembled(1)
        }
        64 => {
            let host = t.id(A, n);
            assert!(t.has(host, Keyword::Reach));
            t.pt(host, 2, 4);
            assert!(!t.has(host, Keyword::Menace));
            t.cast(OPEN, vec![]);
            t.pt(host, 4, 4);
            assert!(t.has(host, Keyword::Menace))
        }
        66 => {
            let host = t.id(A, n);
            t.cast(OPEN, vec![]);
            t.visit(6);
            t.atk(host);
            assert_eq!(t.num(A, "Squirrel Token"), 3);
            assert!(t.g.obj(t.id(A, "Squirrel Token")).tapped);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(B).life, 13)
        }
        68 => {
            t.cast(BUILD, vec![]);
            t.assembled(2);
            let host = t.id(A, BUILD);
            t.pt(host, 4, 3);
            assert!(t.has(host, Keyword::Haste))
        }
        69 => {
            t.assembled(0);
            t.cast("Steamflogger Temp", vec![]);
            t.assembled(1)
        }
        70 => {
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.dev(DevOp::Mana {
                player: A,
                colors: vec![5],
                amount: 6,
            });
            t.activate(n, Choices::default());
            assert!(t.g.obj(t.id(A, n)).tapped);
            t.assembled(1)
        }
        71 => {
            t.assembled(2);
            let mut u = fixture(db, n, i, true);
            u.cast(n, vec![]);
            u.assembled(0)
        }
        72 => t.assembled(4),
        73 => t.opened(2),
        75 => {
            let host = t.id(A, n);
            let con = t.id(B, CON);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.aim = vec![O(con)];
            t.gear = 2;
            t.atk(host);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.obj(con).controller, A);
            assert_eq!(t.g.contraption_sprocket(con), Some(3))
        }
        80 => {
            let host = t.id(A, n);
            t.pt(host, 3, 3);
            assert!(t.has(host, Keyword::Deathtouch));
            assert_eq!(t.num(A, PICK), 1);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            t.rig(6);
            t.rig(6);
            t.aim = vec![O(b)];
            t.phase(A, Step::Main1);
            assert_eq!(t.num(B, BEAR), 0);
            assert_eq!(t.g.attraction_deck_len(A), 8);
            t.atk(host);
            assert_eq!(t.g.attraction_deck_len(A), 7);
            t.pt(host, 5, 5)
        }
        _ => panic!("unexpected {n}"),
    }
}
fn table_check(db: &mut CardDb, n: &str, i: usize, mut t: T) {
    let a = t.id(A, BEAR);
    let b = t.id(B, BEAR);
    let nr = |t: &T, p| {
        t.g.virtual_ante()
            .iter()
            .filter(|&&c| t.g.obj(c).owner == p)
            .count()
    };
    let activate = |t: &mut T, x| t.activate(n, Choices::targets(vec![vec![x]]));
    let grant = |t: &mut T| {
        t.dev(DevOp::Mana {
            player: A,
            colors: vec![2, 5],
            amount: 14,
        })
    };
    let invalid = |t: &T, c| {
        let mut g = t.g.clone();
        assert!(g.submit(A, Action::cast(t.held(n), vec![O(c)])).is_err())
    };
    match i {
        1 => {
            invalid(&t, b);
            t.atk(a);
            t.dev(DevOp::Mana {
                player: A,
                colors: vec![0],
                amount: 3,
            });
            t.cast(n, vec![O(a)]);
            let ex = t.g.obj(a).moved_to.unwrap();
            assert_eq!(t.g.obj(ex).zone, Gone);
            assert_eq!(t.g.obj(t.g.obj(ex).moved_to.unwrap()).zone, Gone);
            assert!(t.g.player(A).exile.is_empty());
            assert_eq!(t.num(A, BEAR), 0);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(B).life, 20);
        }
        6 => {
            invalid(&t, b);
            let mut silver = db.get(BUILD).unwrap();
            Arc::make_mut(&mut silver).border = Border::Silver;
            t.dev(DevOp::Put {
                owner: C,
                def: silver,
                zone: Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            });
            t.cast(n, vec![O(t.id(C, BUILD))]);
            assert_eq!(t.num(C, BUILD), 0);
            assert_eq!(t.num(B, BEAR), 1);
        }
        8 => {
            t.play(Action::cast(t.held(n), vec![]));
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::ChooseCard,
                        ..
                    }
                )
            });
            let Decision::PickCards {
                options,
                player,
                min,
                max,
                ..
            } = t.g.pending()
            else {
                unreachable!()
            };
            assert_eq!((player, options.len(), min, max), (A, 15, 1, 1));
            let chosen = options[7];
            for (who, cards) in [
                (B, vec![chosen]),
                (A, vec![]),
                (A, vec![a]),
                (A, vec![chosen, options[3]]),
            ] {
                assert!(t
                    .g
                    .clone()
                    .submit(who, Action::PickCards { cards })
                    .is_err());
            }
            t.play(Action::PickCards {
                cards: vec![chosen],
            });
            t.until(quiet);
            assert_eq!(t.g.player(A).hand.len(), 2);
            assert_eq!(
                t.g.obj(*t.g.player(A).hand.last().unwrap()).moved_from,
                Some(chosen)
            );
            assert!(options.iter().all(|&c| t.g.obj(c).zone == Gone));
            assert!(t.g.player(A).sideboard.is_empty());
        }
        13 => {
            t.cast(n, vec![O(a)]);
            t.pt(a, 4, 4);
            t.pt(b, 2, 2);
            t.kill(t.id(A, n));
            t.pt(a, 2, 2);
            let mut w = fixture(db, n, i, false);
            w.cast(n, vec![O(w.id(A, BEAR))]);
            w.pt(w.id(A, BEAR), 2, 2);
        }
        21 => {
            t.cast(n, vec![]);
            assert_eq!(nr(&t, A), 2);
            assert_eq!(t.g.player(A).library.len(), 11);
            assert_eq!(t.g.player(A).hand.len(), 7);
            assert_eq!(t.zone_count(A, Graveyard, SHOCK), 1);
            assert_eq!(t.name(t.g.virtual_ante()[4]), F);
        }
        22 => {
            invalid(&t, b);
            let x = t.g.virtual_ante()[1];
            assert_eq!(t.g.obj(x).owner, B);
            t.cast(n, vec![O(x)]);
            assert_eq!(nr(&t, B), 0);
            assert_eq!(nr(&t, A), 2);
            let top = *t.g.player(A).library.last().unwrap();
            assert_eq!(t.g.obj(top).moved_from, Some(x));
            assert_eq!(t.name(top), SHOCK);
            assert_eq!(t.name(t.g.virtual_ante()[3]), F);
        }
        25 => {
            t.cast(n, vec![]);
            for p in ALL {
                assert_eq!(nr(&t, p), 2);
                assert_eq!(t.g.player(p).library.len(), 18);
            }
        }
        31 => {
            for win in [false, true] {
                let mut w = t.clone();
                w.play(Action::cast(w.held(n), vec![P(B)]));
                for (x, y) in [(0, 0), (0, 1), (1, 0), (if win { 0 } else { 1 }, 2)] {
                    for (p, k) in [(A, x), (B, y)] {
                        w.until(|g| {
                            matches!(
                                g.pending(),
                                Decision::PickOptions {
                                    purpose: Purpose::ChooseEffect,
                                    ..
                                }
                            )
                        });
                        assert_eq!(w.g.pending().player(), Some(p));
                        w.play(Action::PickOptions { picks: vec![k] });
                    }
                }
                w.until(quiet);
                assert_eq!(w.g.player(B).life, if win { 15 } else { 20 });
                assert_eq!(w.g.player(C).life, 20);
            }
        }
        39 => {
            t.cast(n, vec![]);
            let old = t.g.virtual_ante()[0];
            t.activate(n, Default::default());
            assert_eq!(nr(&t, A), 1);
            assert_eq!(t.name(t.g.virtual_ante()[3]), n);
            assert_eq!(
                t.g.obj(*t.g.player(A).graveyard.last().unwrap()).moved_from,
                Some(old)
            );
            assert_eq!(t.g.player(A).hand.len(), 2);
            assert_eq!(nr(&t, D), 1);
        }
        50 => {
            let mut w = t.clone();
            w.play(Action::cast(w.held(n), vec![]));
            for p in [A, C] {
                w.until(|g| {
                    matches!(
                        g.pending(),
                        Decision::PickCards {
                            purpose: Purpose::Sacrifice,
                            ..
                        }
                    )
                });
                assert_eq!(w.g.pending().player(), Some(p));
                w.play(Action::PickCards { cards: vec![] });
            }
            w.until(quiet);
            t.cast(n, vec![]);
            assert_eq!(t.g.player(A).pool.count(2), w.g.player(A).pool.count(2) + 8);
            for p in [A, C] {
                assert_eq!(t.num(p, BEAR), 0);
                assert_eq!(t.num(p, ROCK), 0);
            }
            for p in [B, D] {
                assert_eq!(t.num(p, BEAR), 1);
                assert_eq!(t.num(p, ROCK), 1);
            }
        }
        54 => {
            for p in ALL {
                t.dev(DevOp::Life { player: p, life: 9 });
            }
            t.play(Action::cast(t.held(n), vec![]));
            for _ in ALL {
                t.until(|g| matches!(g.pending(), Decision::PickOptions { .. }));
                let p = t.g.pending().player().unwrap();
                t.play(Action::yes(p == B || p == D));
            }
            t.until(quiet);
            assert_eq!(ALL.map(|p| t.g.player(p).life), [9, 20, 9, 20]);
            assert_eq!(ALL.map(|p| nr(&t, p)), [1, 2, 1, 2]);
        }
        3 | 10 | 78 | 81 => {
            t.cast(n, vec![]);
            if i == 3 {
                let mut g = t.g.clone();
                assert!(g
                    .submit(
                        A,
                        Action::Activate {
                            source: t.id(A, n),
                            index: 0,
                            choices: Choices::targets(vec![vec![P(B)]])
                        }
                    )
                    .is_err());
            }
            if i == 10 {
                assert!(t.g.obj(t.id(A, n)).tapped);
            }
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            grant(&mut t);
            let target = match i {
                10 => O(b),
                81 => O(t.id(B, ROCK)),
                _ => P(B),
            };
            let mut u = t.clone();
            u.yes = false;
            activate(&mut t, target);
            activate(&mut u, target);
            match i {
                3 => {
                    assert_eq!(nr(&t, B), 2);
                    assert_eq!(nr(&u, B), 1);
                    assert_eq!(u.g.alive().len(), 3);
                    assert!(u.g.player(A).lost ^ u.g.player(B).lost);
                    assert_eq!(t.g.alive().len(), 4);
                }
                10 => {
                    assert_eq!(t.g.player(B).life, 10);
                    assert_eq!(u.g.player(B).life, 20);
                    assert_eq!(t.zone_count(A, Graveyard, n), 1);
                    assert_eq!(t.zone_count(B, Exile, BEAR), 1);
                    assert_eq!(u.zone_count(B, Exile, n), 1);
                    assert_eq!(u.zone_count(A, Exile, BEAR), 1);
                }
                78 => {
                    assert_eq!(t.g.player(B).life, 10);
                    assert_eq!(u.g.player(B).life, 20);
                    assert_eq!(t.zone_count(A, Graveyard, n), 1);
                    assert_eq!(u.zone_count(B, Graveyard, n), 1);
                    assert_eq!(u.g.player(A).hand.len(), 2);
                    let taken = *u.g.player(A).hand.last().unwrap();
                    assert_eq!(u.g.obj(taken).owner, A);
                    assert!(u.g.obj(taken).moved_from.is_some());
                    assert_eq!(u.g.player(B).hand.len(), 1);
                }
                81 => {
                    assert_eq!(nr(&t, B), 2);
                    assert_eq!(t.num(B, ROCK), 1);
                    assert_eq!(u.num(B, ROCK), 0);
                    assert_eq!(u.zone_count(B, Graveyard, n), 1);
                    assert_eq!(u.zone_count(A, Graveyard, ROCK), 1);
                }
                _ => unreachable!(),
            }
        }
        _ => unreachable!(),
    }
}
impl T {
    fn zone_count(&self, p: PlayerId, z: Zone, n: &str) -> usize {
        let pl = self.g.player(p);
        let vec = match z {
            Graveyard => &pl.graveyard,
            Exile => &pl.exile,
            _ => unreachable!(),
        };
        vec.iter().filter(|&&c| self.name(c) == n).count()
    }
}

include!("more.rs");

include!("ask.rs");
