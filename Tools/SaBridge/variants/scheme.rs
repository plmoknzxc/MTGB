//! Archenemy duel and multiplayer regression scenarios. Each starts before the actual
//! precombat main phase and uses the same decisions as an interactive game.
use mtg_engine::{
    card::{CounterKind, Keyword},
    decision::{Opt, Purpose},
    DevOp,
    Target::{Object as O, Player as P},
    Zone::*,
};
use mtg_engine::{Action, CardDb, Decision, Event, Game, ObjectId, PlayerId, Step, Target, Zone};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);
const ALL: [PlayerId; 4] = [A, B, C, D];
const F: &str = "Forest";
const BEAR: &str = "Runeclaw Bear";
const BAL: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const DRAKE: &str = "Wind Drake";
const S: &str = "Shock";
const M: &str = "Mind Stone";
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
#[derive(Clone)]
struct T {
    g: Game,
    i: usize,
    yes: bool,
    aim: Vec<Target>,
    prefer: &'static str,
    modes: Vec<usize>,
    scheme: Vec<ObjectId>,
    shown: Vec<usize>,
}
impl T {
    fn play(&mut self, a: Action) {
        let who = self.g.pending().player().unwrap();
        let es = self
            .g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("rejected {a:?} at {:?} {e:?}", self.g.pending()));
        for event in es {
            if let Event::Revealed { player, ref cards } = event {
                self.shown[player.0 as usize] += cards.len()
            }
            if let Event::SchemeSetInMotion { player, scheme } = event {
                assert_eq!(player, A);
                self.scheme.push(scheme)
            }
        }
    }
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..420 {
            if done(&self.g) {
                return;
            }
            if std::env::var_os("SCHEME_TRACE").is_some()
                && !matches!(self.g.pending(), Decision::Priority { .. })
            {
                eprintln!(" {:?}", self.g.pending());
            }
            let action = match self.g.pending() {
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.yes)
                }
                Decision::PickOptions {
                    purpose: Purpose::TriggerMode,
                    ..
                } if !self.modes.is_empty() => Action::PickOptions {
                    picks: self.modes.clone(),
                },
                Decision::PickOptions {
                    purpose: Purpose::ChooseEffect,
                    ..
                } if !self.modes.is_empty() => Action::PickOptions {
                    picks: self.modes.clone(),
                },
                Decision::PickOptions {
                    purpose: Purpose::ChoosePlayer,
                    ..
                } if self.i == 11 => Action::PickOptions {
                    picks: vec![usize::from(self.g.players.len() == 4)],
                },
                Decision::PickOptions {
                    purpose: Purpose::ChoosePlayer,
                    max,
                    ..
                } if self.i == 92 && max == self.g.players.len() => {
                    Action::PickOptions { picks: vec![0, 1] }
                }
                Decision::PickNumber {
                    purpose: Purpose::PayCost,
                    ..
                } => Action::PickNumber { n: 2 },
                Decision::PickCards {
                    purpose: Purpose::SeparatePiles,
                    options,
                    ..
                } => Action::PickCards {
                    cards: options[..2].to_vec(),
                },
                Decision::PickCards {
                    purpose: Purpose::ChooseCard,
                    ..
                } if self.i == 74 => Action::PickCards {
                    cards: self.three_creatures().to_vec(),
                },
                Decision::PickOptions {
                    purpose: Purpose::ChoosePlayer,
                    options,
                    ..
                } if self.i == 92 => Action::PickOptions {
                    picks: vec![options.len() - 1],
                },
                Decision::PickCards {
                    purpose: Purpose::CastCard,
                    options,
                    ..
                } if matches!(self.i, 61 | 68) => {
                    assert!(!options.iter().any(|&x| self.name(x) == F));
                    Action::PickCards {
                        cards: vec![*options.iter().find(|&&x| self.name(x) != S).unwrap()],
                    }
                }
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
                    mut options,
                    min,
                    max,
                    purpose,
                    player,
                    ..
                } => {
                    if self.i == 25 && matches!(purpose, Purpose::CastCard) {
                        assert!(options
                            .iter()
                            .all(|&id| self.g.obj(id).owner == A && self.name(id) != F))
                    }
                    if self.i == 87 && matches!(purpose, Purpose::CastCard) {
                        assert!(options.iter().all(|&id| self.name(id) != F))
                    }
                    if matches!(self.i, 13 | 30) || (self.i == 55 && player == B) {
                        assert_eq!(min, max)
                    }
                    options.sort_by_key(|&x| self.name(x) != self.prefer);
                    let m = if matches!(purpose, Purpose::Search | Purpose::Dig)
                        || options
                            .first()
                            .is_some_and(|&x| self.name(x) == self.prefer)
                    {
                        max
                    } else {
                        min
                    };
                    options.truncate(m);
                    Action::PickCards { cards: options }
                }
                _ => mtg_engine::scenario::default_answer(&self.g).unwrap().1,
            };
            self.play(action)
        }
        panic!(
            "stalled {:?} {:?} {:?}",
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
    fn opponents(&self) -> &'static [PlayerId] {
        &ALL[1..self.g.players.len()]
    }
    // Preserve the three distinct targets in a duel. Only their owners change.
    fn other_heroes(&self) -> (PlayerId, PlayerId) {
        if self.g.players.len() == 2 {
            (B, B)
        } else {
            (C, D)
        }
    }
    fn three_creatures(&self) -> [ObjectId; 3] {
        let (second, third) = self.other_heroes();
        [
            self.id(B, BEAR),
            self.id(second, DRAKE),
            self.id(third, ROCK),
        ]
    }
    fn life(&self) -> Vec<i32> {
        self.g.players.iter().map(|p| p.life).collect()
    }
    fn hand(&self) -> Vec<usize> {
        self.g.players.iter().map(|p| p.hand.len()).collect()
    }
    fn grave(&self) -> Vec<usize> {
        self.g.players.iter().map(|p| p.graveyard.len()).collect()
    }
    fn deck(&self) -> Vec<usize> {
        self.g.players.iter().map(|p| p.library.len()).collect()
    }
    fn size(&self) -> Vec<usize> {
        ALL[..self.g.players.len()]
            .iter()
            .map(|&p| self.g.permanents_of(p).len())
            .collect()
    }
    fn notes(&self) {
        eprintln!(
            "L{:?} H{:?} G{:?} D{:?} B{:?} T{:?}",
            self.life(),
            self.hand(),
            self.grave(),
            self.deck(),
            self.size(),
            self.g
                .permanents_of(A)
                .iter()
                .filter(|&&id| self.g.obj(id).token)
                .map(|&id| self.name(id))
                .collect::<Vec<_>>()
        )
    }
}
fn fixture(row: &Value, db: &mut CardDb, seats: usize) -> T {
    let i = row["scheme"].as_u64().unwrap() as usize;
    assert!(matches!(seats, 2 | 4));
    let mut g = Game::new(seats, 225);
    super::observe_table(&g);
    g.set_archenemy(A);
    g.set_scheme_deck(A, vec![db.get(row["name"].as_str().unwrap()).unwrap()]);
    for &p in &ALL[..seats] {
        for n in [
            F, "Island", "Mountain", "Swamp", "Plains", F, BEAR, DRAKE, ROCK,
        ] {
            g.create_card(p, db.get(n).unwrap(), Battlefield);
        }
        for n in [F, BEAR, S, M] {
            g.create_card(p, db.get(n).unwrap(), Hand);
        }
        for n in [BAL, F, S] {
            g.create_card(p, db.get(n).unwrap(), Graveyard);
        }
        for n in [BEAR, F, S, DRAKE, M, BAL, F, S]
            .repeat(3)
            .into_iter()
            .rev()
        {
            g.create_card(p, db.get(n).unwrap(), Library);
        }
    }
    let mut cmds = vec![];
    if matches!(i, 26 | 46 | 93) {
        for p in [A, B] {
            cmds.push(g.add_commander(p, db.get(CMD).unwrap()))
        }
        g.set_archenemy(A);
    }
    g.track.turn_first = g.objects.len() as u32;
    g.start_at(9, A, Step::Draw);
    assert_eq!(g.archenemy(), Some(A));
    assert_eq!(g.teammates(B).len(), seats - 2);
    for &p in &ALL[1..seats] {
        assert!(g.is_opponent(A, p));
    }
    for card in cmds {
        g.dev(DevOp::Move {
            card,
            zone: Battlefield,
            bottom: false,
        })
        .unwrap();
    }
    g.track.turn_first = g.objects.len() as u32;
    T {
        g,
        i,
        yes: true,
        aim: vec![P(B)],
        prefer: BEAR,
        modes: vec![],
        scheme: vec![],
        shown: vec![0; seats],
    }
}
const CMD: &str = "Isamaru, Hound of Konda";
const CHANT: &str = "Glorious Anthem";
const LAND: &str = "Mana Confluence";
const JACE: &str = "Jace Beleren";
const WURM: &str = "Craw Wurm";
impl T {
    fn id(&self, p: PlayerId, n: &str) -> ObjectId {
        self.g
            .permanents_of(p)
            .into_iter()
            .find(|&c| self.name(c) == n)
            .unwrap_or_else(|| panic!("no {n} for {p:?}"))
    }
    fn held(&self, p: PlayerId, n: &str) -> ObjectId {
        *self
            .g
            .player(p)
            .hand
            .iter()
            .find(|&&c| self.name(c) == n)
            .unwrap_or_else(|| panic!("no {n} in hand of {p:?}"))
    }
    fn num(&self, p: PlayerId, n: &str) -> usize {
        self.g
            .permanents_of(p)
            .iter()
            .filter(|&&c| self.name(c) == n)
            .count()
    }
    fn dev(&mut self, op: DevOp) {
        self.g.dev(op).unwrap();
        self.until(quiet)
    }
    fn add(&mut self, db: &mut CardDb, p: PlayerId, n: &str, z: Zone, count: u32) {
        self.dev(DevOp::Put {
            owner: p,
            def: db.get(n).unwrap(),
            zone: z,
            count,
            ready: true,
            bottom: false,
        })
    }
    fn tap(&mut self, c: ObjectId) {
        self.dev(DevOp::Tap {
            card: c,
            tapped: true,
        })
    }
    fn pt(&self, c: ObjectId, p: i32, t: i32) {
        let v = self.g.card_view(c);
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)))
    }
    fn has(&self, c: ObjectId, k: Keyword) -> bool {
        self.g.card_view(c).keywords.contains(&k)
    }
    fn tokens(&self, n: &str, count: usize, p: i32, t: i32) -> ObjectId {
        let ts = self
            .g
            .permanents_of(A)
            .into_iter()
            .filter(|&id| self.g.obj(id).token && self.name(id) == n)
            .collect::<Vec<_>>();
        assert_eq!(ts.len(), count, "{n}");
        for &id in &ts {
            self.pt(id, p, t)
        }
        ts[0]
    }
    fn me(&mut self, p: PlayerId) {
        self.until(|g| quiet(g) && g.pending().player() == Some(p))
    }
    fn cast(&mut self, p: PlayerId, n: &str, targets: Vec<Target>) {
        self.me(p);
        self.play(Action::cast(self.held(p, n), targets));
        self.until(quiet)
    }
    fn ok(&mut self, p: PlayerId, n: &str) -> bool {
        self.me(p);
        !self.g.legal_actions_of_card(p, self.held(p, n)).is_empty()
    }
    fn kill(&mut self, c: ObjectId) {
        self.dev(DevOp::Move {
            card: c,
            zone: Graveyard,
            bottom: false,
        })
    }
    fn ongoing(&self, b: bool) {
        assert_eq!(self.g.face_up_schemes().contains(&self.scheme[0]), b)
    }
    fn atk(&mut self, attackers: Vec<(ObjectId, Target)>) {
        self.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.play(Action::DeclareAttackers { attackers });
        self.until(quiet)
    }
    fn start(&mut self) {
        self.phase(A, Step::Main1);
        assert_eq!(self.scheme.len(), 1);
        if std::env::var_os("SCHEME_TRACE").is_some() {
            self.notes()
        }
        // A resolving non-ongoing scheme goes back under the deck. Keep
        // that deck only for the scenarios testing another scheme turn.
        let ongoing = self.g.obj(self.scheme[0]).def.types.has_subtype("Ongoing");
        self.ongoing(ongoing);
        assert_eq!(self.g.scheme_deck_len(A), usize::from(!ongoing));
        if !matches!(self.i, 4 | 84) {
            self.g.set_scheme_deck(A, vec![])
        }
    }
    fn set(&mut self, db: &mut CardDb) {
        let t = self;
        let a = t.id(A, BEAR);
        let [b, c, d] = t.three_creatures();
        let (second, third) = t.other_heroes();
        match t.i {
            3 => {
                t.add(db, second, CHANT, Battlefield, 1);
                t.add(db, third, LAND, Battlefield, 1);
                t.aim = vec![
                    O(t.id(B, ROCK)),
                    O(t.id(second, CHANT)),
                    O(t.id(third, LAND)),
                ]
            }
            6 if t.opponents().len() == 1 => t.add(db, B, ROCK, Hand, 1),
            7 => t.add(db, A, WURM, Library, 1),
            10 => {
                t.aim = [b, c, d]
                    .into_iter()
                    .take(t.opponents().len())
                    .map(O)
                    .collect()
            }
            85 => t.aim = vec![O(b), O(c), O(d)],
            13 => {
                for &p in t.opponents() {
                    t.add(db, p, S, Library, 1)
                }
            }
            18 => t.prefer = F,
            33 => {
                t.aim = vec![O(b), P(A)];
                t.modes = vec![0, 3, 6]
            }
            34 | 42 | 47 | 82 | 86 | 101 => {
                t.tap(b);
                t.aim = vec![O(b)]
            }
            35 => {
                t.tap(b);
                t.tap(c)
            }
            36 => t.aim = vec![O(c), O(b), P(B)],
            39 => t.aim = t.opponents().iter().copied().map(P).collect(),
            45 | 79 | 95 => t.dev(DevOp::Life {
                player: second,
                life: if t.i == 45 { 8 } else { 26 },
            }),
            48 | 90 => t.aim = vec![O(a)],
            52 | 83 => t.add(db, A, F, Hand, 2),
            53 => t.aim = vec![O(t.g.player(B).graveyard[0])],
            57 | 68 => t.prefer = M,
            58 => t.add(db, B, CHANT, Battlefield, 1),
            61 => {
                t.add(db, A, BAL, Library, 1);
                t.add(db, A, F, Library, 1)
            }
            63 if second != B => {
                for n in [BEAR, ROCK, DRAKE] {
                    t.dev(DevOp::Remove {
                        card: t.id(second, n),
                    })
                }
            }
            66 => t.add(db, A, JACE, Library, 1),
            76 => {
                t.aim = t
                    .opponents()
                    .iter()
                    .map(|&p| O(t.g.player(p).graveyard[0]))
                    .collect()
            }
            84 => t.tap(a),
            97 => t.add(db, B, F, Hand, 3),
            98 => t.aim = vec![O(b), O(c)],
            99 => {
                t.aim = ALL[..t.g.players.len().min(3)]
                    .iter()
                    .copied()
                    .map(P)
                    .collect()
            }
            _ => {}
        }
    }
}
pub(super) fn check(row: &Value, db: &mut CardDb) {
    check_table(row, db, 4)
}

pub(crate) fn check_table(row: &Value, db: &mut CardDb, seats: usize) {
    let mut t = fixture(row, db, seats);
    let i = t.i;
    let duel = seats == 2;
    let opponents = t.opponents();
    let heroes = opponents.len();
    let defenders: Vec<_> = opponents.iter().copied().map(P).collect();
    let (second, third) = t.other_heroes();
    let a = t.id(A, BEAR);
    let [b, c, d] = t.three_creatures();
    t.set(db);
    t.start();
    match (i, row["name"].as_str().unwrap()) {
        (0, "A Display of My Dark Power") => {
            for p in [A, B] {
                if p == B {
                    t.phase(B, Step::Main1)
                }
                t.me(p);
                t.play(Action::ActivateMana {
                    source: t.id(p, F),
                    index: 0,
                    color: None,
                });
                t.until(quiet);
                assert_eq!(t.g.player(p).pool.counts()[4], 2)
            }
            t.phase(A, Step::Main1);
            t.play(Action::ActivateMana {
                source: t.id(A, F),
                index: 0,
                color: None,
            });
            t.until(quiet);
            assert_eq!(t.g.player(A).pool.counts()[4], 1)
        }
        (1, "A Premonition of Your Demise") => {
            assert_eq!(t.life(), [40, 18, 20, 20][..seats]);
            assert_eq!(t.hand()[0], 6);
            assert_eq!(t.deck()[0], 22)
        }
        (2, "A Reckoning Approaches") => {
            assert_eq!(t.num(A, BEAR), 2);
            assert_eq!(t.deck()[0], 23);
            assert_eq!(t.name(*t.g.player(A).library.last().unwrap()), F)
        }
        (3, "All Shall Smolder in My Wake") => {
            for (p, n) in [(B, ROCK), (second, CHANT), (third, LAND)] {
                assert_eq!(t.num(p, n), 0);
                assert!(t.g.player(p).graveyard[3..]
                    .iter()
                    .any(|&id| t.name(id) == n));
            }
            assert_eq!(t.grave(), [3, if duel { 6 } else { 4 }, 4, 4][..seats]);
            assert_eq!(t.num(A, ROCK), 1)
        }
        (4, "All in Good Time") | (84, "Time Bends to My Will") => {
            t.phase(A, Step::End);
            t.until(|g| g.step == Step::Main1 && quiet(g));
            assert_eq!(t.g.active, A);
            assert_eq!(t.scheme.len(), if i == 4 { 1 } else { 2 });
            assert_eq!(t.g.obj(a).tapped, i == 84)
        }
        (5, "Approach My Molten Realm") => {
            t.cast(A, S, vec![P(B)]);
            assert_eq!(t.life()[1], 16);
            t.phase(B, Step::Main1);
            t.cast(B, S, vec![P(A)]);
            assert_eq!(t.life()[0], 36)
        }
        (6, "Because I Have Willed It") | (80, "The Pieces Are Coming Together") => {
            if i == 80 {
                assert_eq!(t.hand()[0], 6)
            }
            for id in t.g.permanents_of(A) {
                if i == 80 || id != t.id(A, F) {
                    t.tap(id)
                }
            }
            assert_eq!(t.ok(A, BEAR), i == 6);
            t.cast(A, M, vec![]);
            assert_eq!(t.num(A, M), 1);
            if i == 6 {
                t.phase(B, Step::Main1);
                for &p in opponents {
                    t.cast(p, S, vec![P(A)])
                }
                if duel {
                    t.cast(B, ROCK, vec![]);
                    t.cast(B, BEAR, vec![]);
                }
                t.cast(B, M, vec![]);
                t.phase(B, Step::End);
                t.ongoing(false)
            }
        }
        (7, "Behold My Grandeur") => {
            assert_eq!(t.g.player(A).pool.counts(), [0, 1, 1, 1, 0, 0]);
            t.held(A, WURM);
            assert_eq!(t.hand()[0], 5);
            let mut u = fixture(row, db, seats);
            u.set(db);
            u.dev(DevOp::Remove { card: u.id(A, F) });
            u.start();
            assert_eq!(u.hand()[0], 4);
            assert_eq!(u.g.player(A).pool.counts(), [0, 1, 1, 1, 0, 0])
        }
        (8, "Behold the Power of Destruction") => {
            assert_eq!(t.size(), [9, 6, 9, 9][..seats]);
            assert_eq!(t.grave(), [3, 6, 3, 3][..seats]);
            assert_eq!(t.num(B, F), 2)
        }
        (9, "Bow to My Command") | (11, "Choose Your Champion") | (39, "Know Evil") => {
            t.phase(B, Step::Main1);
            let legal =
                |t: &T, id| t.g.attack_candidates().contains(&id) && t.g.can_attack(id, P(A));
            // In the duel the champion chosen is A, so B cannot attack or cast.
            assert_eq!(legal(&t, b), i == 11 && !duel);
            assert_eq!(legal(&t, c), i != 11 && !duel);
            assert_eq!(legal(&t, d), i != 11 && !duel);
            if i == 9 {
                t.add(db, B, BAL, Battlefield, 1);
                t.phase(B, Step::End);
                t.ongoing(false)
            }
            if i == 11 {
                assert_eq!(t.ok(B, S), !duel);
                for &p in &opponents[1..] {
                    assert!(!t.ok(p, S));
                }
            }
            if i == 39 {
                assert!(t.ok(B, BEAR));
                assert!(t.ok(B, S));
                if !duel {
                    assert!(!t.ok(C, BEAR));
                    assert!(t.ok(C, S));
                    assert!(t.ok(D, BEAR));
                    assert!(!t.ok(D, S))
                }
            }
        }
        (10, "Chaos Is My Plaything") => {
            assert_eq!(t.deck(), vec![23; seats]);
            assert_eq!(t.size(), [10, 9, 9, 9][..seats]);
            for (id, &p) in [b, c, d].into_iter().zip(opponents) {
                assert_eq!(t.name(t.g.player(p).exile[0]), t.name(id))
            }
        }
        (12, "Choose Your Demise") => {
            assert_eq!(t.hand()[0], 6);
            assert_eq!(t.deck()[0], 22);
            assert_eq!(t.name(*t.g.player(A).library.last().unwrap()), M)
        }
        (13, "Dance, Pathetic Marionette") => {
            assert_eq!(t.num(A, BEAR), 2);
            assert_eq!(t.deck(), [24, 23, 23, 23][..seats]);
            assert_eq!(t.grave(), [3, 4, 5, 5][..seats]);
            for &p in opponents {
                assert!(t.g.player(p).exile.is_empty())
            }
        }
        (14, "Dark Wings Bring Your Downfall") => {
            t.atk(vec![(a, P(B))]);
            let token = t.tokens("Demon Token", 1, 5, 5);
            assert!(t.has(token, Keyword::Flying) && t.g.obj(token).tapped);
            t.phase(A, Step::Main2);
            assert_eq!(t.life()[1..].iter().sum::<i32>(), 20 * heroes as i32 - 7);
            t.kill(token);
            t.kill(a);
            t.phase(A, Step::End);
            t.ongoing(false)
        }
        (15, "Delight in the Hunt") => {
            t.tokens("Horror Token", 1, 3, 3);
            t.cast(B, S, vec![O(a)]);
            assert_eq!(t.g.obj(a).zone, Battlefield);
            assert_eq!(t.g.obj(a).damage, 0)
        }
        (16, "Drench the Soil in Their Blood") => {
            assert!(t.has(a, Keyword::Vigilance));
            for k in [18, 16] {
                t.atk(vec![(a, P(B))]);
                assert!(!t.g.obj(a).tapped);
                t.phase(A, Step::EndCombat);
                assert_eq!(t.life()[1], k);
                assert_eq!(t.g.turn, 9)
            }
        }
        (17, "Embrace My Diabolical Vision") => {
            assert_eq!(t.hand(), [7, 4, 4, 4][..seats]);
            assert_eq!(t.grave(), vec![0; seats]);
            assert_eq!(t.deck(), [24, 27, 27, 27][..seats])
        }
        (18, "Every Dream a Nightmare") | (19, "Every Hope Shall Vanish") => {
            let drawn = if i == 18 { heroes } else { 0 };
            assert_eq!(t.hand(), [4 + drawn, 3, 3, 3][..seats]);
            for &p in opponents {
                assert_eq!(
                    t.name(*t.g.player(p).graveyard.last().unwrap()),
                    if i == 18 { F } else { BEAR }
                )
            }
        }
        (20, "Every Last Vestige Shall Rot") => {
            assert_eq!(t.size(), [9, 7, 9, 9][..seats]);
            assert_eq!(t.deck()[1], 26);
            assert_eq!(t.num(B, DRAKE), 1);
            assert_eq!(t.num(B, ROCK), 0);
            assert_eq!(t.num(B, BEAR), 0);
            let mut u = fixture(row, db, seats);
            u.yes = false;
            u.start();
            assert_eq!(u.size(), vec![9; seats])
        }
        (21, "Evil Comes to Fruition") => {
            t.tokens("Plant Token", 7, 0, 1);
            let mut u = fixture(row, db, seats);
            u.add(db, A, F, Battlefield, 4);
            u.start();
            u.tokens("Elemental Token", 7, 3, 3);
        }
        (22, "Fear My Authority") => {
            t.pt(a, 4, 4);
            assert!(t.has(a, Keyword::Fear));
            t.atk(vec![(a, P(B))]);
            assert!(!t.g.can_block(b, a));
            assert!(t.g.can_block(t.id(B, ROCK), a));
            t.yes = false;
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            t.ongoing(false);
            t.pt(a, 2, 2)
        }
        (23, "Feed the Machine")
        | (43, "May Civilization Collapse")
        | (75, "Surrender Your Thoughts")
        | (77, "The Fate of the Flammable") => {
            for mode in [0, 1] {
                let mut u = fixture(row, db, seats);
                u.modes = vec![mode];
                u.start();
                let self_chooses = mode == 0;
                match i {
                    75 => assert_eq!(
                        u.hand(),
                        (if self_chooses {
                            [4, 0, 4, 4]
                        } else {
                            [4, 4, 2, 2]
                        })[..seats]
                    ),
                    77 => assert_eq!(
                        u.life(),
                        (if self_chooses {
                            [40, 14, 20, 20]
                        } else {
                            [40, 20, 17, 17]
                        })[..seats]
                    ),
                    _ => {
                        assert_eq!(
                            u.size(),
                            (if self_chooses {
                                [9, 7, 9, 9]
                            } else {
                                [9, 9, 8, 8]
                            })[..seats]
                        );
                        for &p in opponents {
                            assert_eq!(u.num(p, BEAR) == 0, i == 23 && (p == B) == self_chooses)
                        }
                    }
                }
            }
        }
        (24, "For Each of You, a Gift")
        | (73, "Rotted Ones, Lay Siege")
        | (76, "The Dead Shall Serve") => {
            let n = match i {
                24 => "Horror Token",
                73 => "Zombie Token",
                _ => BAL,
            };
            if i == 76 {
                assert_eq!(t.grave(), [3, 2, 2, 2][..seats]);
                assert_eq!(t.num(A, BAL), heroes)
            } else {
                let k = if i == 24 { 3 } else { 2 };
                t.tokens(n, heroes, k, k);
            }
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            let mut to = vec![];
            for id in t.g.permanents_of(A) {
                if t.name(id) == n {
                    assert!(t.g.must_attack(id));
                    let target = t.g.stx_default_defender(id, &defenders);
                    if i == 76 {
                        assert_eq!(target, P(t.g.obj(id).owner))
                    }
                    to.push(target)
                }
            }
            for &p in opponents {
                assert!(to.contains(&P(p)), "{to:?}")
            }
        }
        (25, "I Am Duskmourn") => {
            t.phase(A, Step::End);
            assert_eq!(t.hand()[0], 3);
            assert_eq!(t.num(A, BEAR), 2);
            t.ongoing(false)
        }
        (26, "I Am Never Alone") => {
            let id = t.tokens(CMD, 1, 2, 2);
            assert_eq!(t.num(A, CMD), 2);
            assert!(!t
                .g
                .characteristics(id)
                .types
                .has_supertype(mtg_engine::card::Supertype::Legendary))
        }
        (27, "I Am Untouchable") => {
            assert!(t.has(a, Keyword::Hexproof));
            t.phase(B, Step::Main1);
            assert!(t
                .g
                .clone()
                .submit(B, Action::cast(t.held(B, S), vec![P(A)]))
                .is_err());
            t.atk(vec![(b, P(A))]);
            t.phase(B, Step::Main2);
            assert_eq!(t.life()[0], 38);
            let id = t.tokens("Scarecrow Token", 1, 4, 4);
            assert!(t.has(id, Keyword::Vigilance));
            t.ongoing(false)
        }
        (28, "I Bask in Your Silent Awe") => {
            t.phase(B, Step::Main1);
            assert!(t.ok(B, M));
            if duel {
                // The hero will need the Mountain during the archenemy's next turn.
                t.cast(B, BEAR, vec![]);
            } else {
                t.cast(B, S, vec![P(A)]);
            }
            assert!(!t.ok(B, M));
            if !duel {
                assert!(t.ok(C, S));
            }
            t.phase(A, Step::Main1);
            t.ongoing(true);
            t.cast(second, S, vec![P(A)]);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            t.ongoing(false)
        }
        (29, "I Call for Slaughter") => {
            let token = t.tokens("Devil Token", 3, 1, 1);
            assert!(t.has(token, Keyword::Haste));
            t.kill(token);
            assert_eq!(t.life()[1], 18);
            t.cast(A, S, vec![P(B)]);
            assert_eq!(t.life()[1], 15)
        }
        (30, "I Call on the Ancient Magics") => {
            assert_eq!(t.hand(), [6, 5, 5, 5][..seats]);
            assert_eq!(t.deck(), [22, 23, 23, 23][..seats]);
            assert_eq!(t.shown, [0, 1, 1, 1][..seats])
        }
        (31, "I Delight in Your Convulsions") => {
            assert_eq!(t.life(), [40 + 3 * heroes as i32, 17, 17, 17][..seats])
        }
        (32, "I Know All, I See All") => {
            t.tap(a);
            t.phase(B, Step::Main1);
            assert!(!t.g.obj(a).tapped);
            for n in [BEAR, ROCK, DRAKE] {
                t.kill(t.id(A, n))
            }
            t.phase(B, Step::End);
            t.ongoing(false)
        }
        (33, "I Will Savor Your Agony") => {
            assert_eq!(t.life()[0], 45);
            assert_eq!(t.hand()[0], 5);
            assert_eq!(t.num(B, BEAR), 0);
            let mut u = fixture(row, db, seats);
            u.modes = vec![3, 4, 5];
            u.start();
            assert_eq!(u.hand()[1], 7)
        }
        (34, "Ignite the Cloneforge!") => {
            t.tokens(BEAR, 1, 2, 2);
            assert_eq!(t.num(A, BEAR), 2);
            assert_eq!(t.num(B, BEAR), 1)
        }
        (35, "Imprison This Insolent Wretch") => {
            t.phase(B, Step::Main1);
            assert!(t.g.obj(b).tapped);
            assert_eq!(t.g.obj(c).tapped, duel);
            t.cast(A, S, vec![P(B)]);
            t.ongoing(false)
        }
        (36, "Into the Earthen Maw") => {
            assert_eq!(t.grave(), [3, 0, 3, 3][..seats]);
            assert_eq!(t.g.player(B).exile.len(), if duel { 5 } else { 4 });
            if !duel {
                assert_eq!(t.g.player(C).exile.len(), 1);
            }
            assert_eq!(t.size(), [9, if duel { 7 } else { 8 }, 8, 9][..seats])
        }
        (37, "Introductions Are in Order")
        | (38, "Kneel Before My Legions")
        | (56, "My Wings Enfold All") => {
            let mut u = fixture(row, db, seats);
            u.modes = vec![1];
            u.start();
            match i {
                37 => {
                    assert_eq!(t.hand()[0], 5);
                    assert_eq!(t.deck()[0], 23);
                    assert_eq!(u.hand()[0], 3);
                    assert_eq!(u.num(A, BEAR), 2)
                }
                38 => {
                    let token = t.tokens("Scarecrow Token", 1, 4, 4);
                    assert!(t.has(token, Keyword::Vigilance));
                    u.pt(a, 5, 5);
                    assert!(u.has(a, Keyword::Vigilance) && u.has(a, Keyword::Trample))
                }
                _ => {
                    assert_eq!(t.hand()[0], 6);
                    u.cast(A, S, vec![P(B)]);
                    assert_eq!(u.life()[1], 16)
                }
            }
        }
        (40, "Know Naught but Fire") => assert_eq!(t.life(), [40, 16, 16, 16][..seats]),
        (41, "Look Skyward and Despair") => {
            let id = t.tokens("Dragon Token", 1, 5, 5);
            assert!(t.has(id, Keyword::Flying))
        }
        (42, "Make Yourself Useful") => {
            assert_eq!(t.life()[0], 42);
            assert_eq!(t.num(B, BEAR), 0);
            assert_eq!(t.grave()[1], 4)
        }
        (44, "Mine Is the Only Truth") => {
            t.cast(A, S, vec![P(B)]);
            assert_eq!(t.hand()[0], 4);
            t.phase(B, Step::Main1);
            t.cast(B, S, vec![P(A)]);
            assert_eq!(t.hand()[0], 5);
            t.phase(A, Step::Upkeep);
            t.ongoing(false)
        }
        (45, "Mortal Flesh Is Weak") => {
            assert_eq!(t.life(), [40, 8, 8, 8][..seats]);
            // Shock in response. At resolution even a lone hero must keep
            // the new total rather than taking the archenemy's lower one.
            let mut u = fixture(row, db, seats);
            u.dev(DevOp::Life { player: A, life: 6 });
            u.until(|g| {
                g.step == Step::Main1 && matches!(g.pending(), Decision::Priority { player: A })
            });
            assert_eq!(u.g.stack.last().unwrap().source, u.scheme[0]);
            u.play(Action::cast(u.held(A, S), vec![P(B)]));
            u.start();
            assert_eq!(u.life(), [6, 18, 18, 18][..seats])
        }
        (46, "My Champion Stands Supreme") => {
            let cmd = t.id(A, CMD);
            assert!(t
                .g
                .card_view(cmd)
                .keywords
                .iter()
                .any(|k| matches!(k, Keyword::Ward(_))));
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.atk(vec![(cmd, P(B))]);
            t.pt(cmd, 4, 4);
            t.kill(cmd);
            t.ongoing(false)
        }
        (47, "My Crushing Masterstroke") => {
            assert_eq!(t.size(), [9 + heroes * 3, 6, 6, 6][..seats]);
            for id in [b, c, d] {
                assert!(t.has(id, Keyword::Haste) && t.g.must_attack(id) && !t.g.obj(id).tapped);
                assert_eq!(
                    t.g.stx_default_defender(id, &defenders),
                    P(t.g.obj(id).owner)
                )
            }
            t.phase(B, Step::Main1);
            assert_eq!(t.size(), vec![9; seats]);
            assert_eq!(t.g.obj(b).controller, B)
        }
        (48, "My Followers Ascend") => {
            t.pt(a, 7, 7);
            assert!(t.has(a, Keyword::Flying) && t.has(a, Keyword::Vigilance));
            t.phase(B, Step::Main1);
            assert!(!t.has(a, Keyword::Flying));
            t.pt(a, 7, 7);
            let mut u = fixture(row, db, seats);
            for n in [BEAR, ROCK, DRAKE] {
                u.dev(DevOp::Remove { card: u.id(A, n) })
            }
            u.start();
            let id = u.tokens("Scarecrow Token", 1, 4, 4);
            assert!(u.has(id, Keyword::Vigilance))
        }
        (49, "My Forces Are Innumerable") => {
            t.phase(A, Step::End);
            t.tokens("Horror Token", 1, 3, 3);
            t.phase(B, Step::End);
            t.ongoing(false);
            assert_eq!(t.size()[1..].iter().sum::<usize>(), heroes * 9 - 2)
        }
        (50, "My Genius Knows No Bounds") => {
            assert_eq!(t.hand()[0], 6);
            assert_eq!(t.life()[0], 42);
            let mut u = fixture(row, db, seats);
            u.yes = false;
            u.start();
            assert_eq!(u.hand()[0], 4);
            assert_eq!(u.life()[0], 40)
        }
        (51, "My Laughter Echoes") | (67, "Plots That Span Centuries") => {
            t.g.set_scheme_deck(A, vec![db.get("Roots of All Evil").unwrap(); 4]);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            let k = if i == 51 { 2 } else { 3 };
            t.tokens("Saproling Token", k * 5, 1, 1);
            assert_eq!(t.scheme.len(), 1 + k);
            t.ongoing(false);
            t.g.set_scheme_deck(A, vec![db.get("Roots of All Evil").unwrap(); 4]);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.tokens("Saproling Token", (k + 1) * 5, 1, 1);
            assert_eq!(t.scheme.len(), 2 + k)
        }
        (52, "My Tendrils Run Deep") | (83, "This World Belongs to Me") => {
            assert_eq!(t.hand()[0], if i == 52 { 6 } else { 8 });
            assert_eq!(t.g.land_plays_limit(A), 2);
            for _ in 0..2 {
                t.play(Action::PlayLand {
                    card: t.held(A, F),
                    back: false,
                });
                t.until(quiet)
            }
            assert!(!t.ok(A, F));
            assert_eq!(t.num(A, F), 4);
            t.phase(A, Step::End);
            assert_eq!(t.hand()[0], 6);
            t.ongoing(false)
        }
        (53, "My Undead Horde Awakens") => {
            t.phase(A, Step::End);
            let id = t.id(A, BAL);
            assert_eq!(t.g.obj(id).owner, B);
            t.kill(a);
            t.ongoing(true);
            t.kill(id);
            t.ongoing(false)
        }
        (54, "My Wealth Will Bury You") => {
            assert_eq!(t.num(A, "Treasure Token"), 4);
            let mut u = fixture(row, db, seats);
            u.add(db, second, M, Battlefield, (5 - heroes) as u32);
            u.start();
            assert_eq!(u.num(A, "Treasure Token"), 5)
        }
        (55, "My Will Is Irresistible") => {
            assert_eq!(t.size(), [11, if duel { 7 } else { 9 }, 8, 8][..seats]);
            if duel {
                assert_eq!(t.num(A, DRAKE), 2);
                assert_eq!(t.num(A, ROCK), 2);
                assert_eq!(t.num(A, BEAR), 1);
            } else {
                assert_eq!(t.num(A, BEAR), 3);
            }
            assert_eq!(t.num(B, BEAR), 1)
        }
        (57, "My Wish Is Your Command") => {
            assert_eq!(t.hand(), [4, 3, 4, 4][..seats]);
            assert_eq!(t.g.obj(t.id(A, M)).owner, B);
            assert!(!t.g.permanents_of(A).iter().any(|&c| t.g.obj(c).tapped))
        }
        (58, "Nature Demands an Offering") => {
            assert_eq!(t.deck(), [24, 28, 24, 24][..seats]);
            assert_eq!(t.size()[1], 6);
            for n in [BEAR, ROCK, CHANT] {
                assert_eq!(t.num(B, n), 0)
            }
        }
        (59, "Nature Shields Its Own") => {
            t.phase(B, Step::Main1);
            t.atk(vec![(b, P(A))]);
            t.phase(B, Step::DeclareBlockers);
            t.tokens("Plant Token", 1, 0, 1);
            t.phase(B, Step::Main2);
            assert_eq!(t.life()[0], 40);
            t.ongoing(true);
            t.phase(A, Step::Main1);
            t.phase(B, Step::Main1);
            t.add(db, B, BAL, Battlefield, 1);
            t.atk(vec![
                (b, P(A)),
                (t.id(B, DRAKE), P(A)),
                (t.id(B, ROCK), P(A)),
                (t.id(B, BAL), P(A)),
            ]);
            t.phase(B, Step::Main2);
            t.ongoing(false)
        }
        (60, "No One Will Hear Your Cries") => {
            assert_eq!(t.size(), [9, 7, 7, 7][..seats]);
            for &p in opponents {
                assert_eq!(t.num(p, BEAR), 1);
                assert_eq!(t.num(p, DRAKE), 0);
                assert_eq!(t.num(p, ROCK), 0)
            }
        }
        (61, "No Secret Is Hidden from Me") => {
            assert_eq!(t.num(A, BEAR), 2);
            assert_eq!(t.num(A, BAL), 1);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert_eq!(t.name(t.g.player(A).exile[0]), F);
            assert_eq!(t.deck()[0], 23);
            let mut u = fixture(row, db, seats);
            u.set(db);
            u.dev(DevOp::Remove { card: u.id(A, F) });
            u.start();
            assert_eq!(u.num(A, BEAR), 1);
            assert_eq!(u.num(A, BAL), 1);
            assert_eq!(u.deck()[0], 24)
        }
        (62, "Nothing Can Stop Me Now") => {
            for &p in opponents {
                t.cast(p, S, vec![P(A)])
            }
            assert_eq!(t.life()[0], 40 - heroes as i32);
            t.phase(A, Step::End);
            t.ongoing(true);
            t.phase(B, Step::Main1);
            t.add(db, B, WURM, Battlefield, 1);
            t.atk(vec![(t.id(B, WURM), P(A))]);
            t.phase(B, Step::End);
            assert_eq!(t.life()[0], 35 - heroes as i32);
            t.ongoing(false)
        }
        (63, "Only Blood Ends Your Nightmares") => {
            assert_eq!(t.hand(), [4, 4, 2, 4][..seats]);
            assert_eq!(t.size(), [9, 8, 6, 8][..seats]);
            assert_eq!(t.grave(), [3, 4, 5, 4][..seats]);
            if duel {
                let mut u = fixture(row, db, seats);
                for n in [BEAR, DRAKE, ROCK] {
                    u.dev(DevOp::Remove { card: u.id(B, n) });
                }
                u.start();
                assert_eq!(u.hand(), [4, 2]);
                assert_eq!(u.grave(), [3, 5]);
                assert_eq!(u.size(), [9, 6]);
            }
        }
        (64, "Only I Know What Awaits") => {
            assert_eq!(t.hand()[0], 1);
            assert_eq!(t.num(A, BEAR), 2);
            assert_eq!(t.num(A, M), 1);
            assert_eq!(t.num(A, F), 3);
            t.held(A, S);
        }
        (65, "Pay Tribute to Me") | (89, "You Are Unworthy of Mercy") => {
            let remaining = if i == 65 { 7 } else { 6 };
            assert_eq!(t.size(), [9, remaining, remaining, remaining][..seats]);
            let mut u = fixture(row, db, seats);
            u.dev(DevOp::Remove { card: u.id(A, F) });
            u.start();
            assert_eq!(u.size(), [8, 8, 8, 8][..seats])
        }
        (66, "Perhaps You've Met My Cohort") => {
            assert_eq!(t.num(A, JACE), 1);
            assert_eq!(t.deck()[0], 24)
        }
        (68, "Power Without Equal") => {
            assert_eq!(t.g.hand_size_limit(A), None);
            assert_eq!(t.num(A, BEAR), 3);
            assert_eq!(t.num(A, M), 1);
            assert_eq!(t.hand()[0], 4);
            assert_eq!(t.deck()[0], 21);
            assert!(!t.g.permanents_of(A).iter().any(|&c| t.g.obj(c).tapped));
            let mut u = fixture(row, db, seats);
            u.dev(DevOp::Remove { card: u.id(A, F) });
            u.start();
            assert_eq!(u.num(A, BEAR), 1);
            assert_eq!(u.num(A, M), 0);
            assert_eq!(u.hand()[0], 7);
            assert_eq!(u.g.hand_size_limit(A), None)
        }
        (69, "Reality Is Mine to Control") => {
            t.cast(A, S, vec![P(B)]);
            assert_eq!(t.life()[1], 16);
            t.ongoing(false)
        }
        (70, "Realms Befitting My Majesty") => {
            assert_eq!(t.deck()[0], 22);
            assert_eq!(t.num(A, F), 4);
            assert_eq!(
                t.g.permanents_of(A)
                    .iter()
                    .filter(|&&id| t.name(id) == F && t.g.obj(id).tapped)
                    .count(),
                2
            )
        }
        (71, "Roots of All Evil") => {
            t.tokens("Saproling Token", 5, 1, 1);
        }
        (72, "Rot Like the Scum You Are") => {
            let lands = 6 * heroes as i32;
            let id = t.tokens("Ooze Token", 1, 2 + lands, 2 + lands);
            assert_eq!(t.g.obj(id).counters.get(&CounterKind::P1P1), Some(&lands))
        }
        (74, "Running Is Useless") | (85, "Tooth, Claw, and Tail") => {
            assert_eq!(t.grave(), [3, if duel { 6 } else { 4 }, 4, 4][..seats]);
            for (p, n) in [(B, BEAR), (second, DRAKE), (third, ROCK)] {
                assert_eq!(t.num(p, n), 0)
            }
            assert_eq!(t.size(), [9, if duel { 6 } else { 8 }, 8, 8][..seats]);
            if i == 85 {
                return;
            }
            let mut u = fixture(row, db, seats);
            u.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::ChooseCard,
                        ..
                    }
                )
            });
            assert!(u
                .g
                .submit(A, Action::PickCards { cards: vec![a, b] })
                .is_err());
            u.play(Action::PickCards { cards: vec![] });
            u.until(quiet);
            assert_eq!(u.size(), vec![9; seats])
        }
        (78, "The Iron Guardian Stirs") => {
            t.tokens("Golem Token", 1, 4, 6);
        }
        (79, "The Mighty Will Fall") => {
            assert_eq!(t.life(), [40, if duel { 19 } else { 20 }, 19, 20][..seats]);
            let mut u = fixture(row, db, seats);
            u.start();
            assert_eq!(u.life(), [40, 13, 20, 20][..seats])
        }
        (81, "The Very Soil Shall Shake") => {
            t.pt(a, 4, 4);
            assert!(t.has(a, Keyword::Trample));
            t.kill(t.id(A, ROCK));
            t.ongoing(false);
            t.pt(a, 2, 2);
            assert!(!t.has(a, Keyword::Trample))
        }
        (82, "There Is No Refuge") => {
            assert_eq!(t.num(B, BEAR), 0);
            t.tokens("Horror Token", 1, 3, 3);
        }
        (86, "What's Yours Is Now Mine") | (101, "Your Will Is Not Your Own") => {
            assert_eq!(t.g.obj(b).controller, A);
            assert!(!t.g.obj(b).tapped);
            if i == 101 {
                t.pt(b, 5, 5);
                assert!(t.has(b, Keyword::Haste) && t.has(b, Keyword::Trample))
            }
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(b).controller, if i == 101 { B } else { A });
            t.pt(b, 2, 2)
        }
        (87, "When Will You Learn?") => {
            assert_eq!(t.deck(), [24, 23, 23, 23][..seats]);
            assert_eq!(t.num(A, BEAR), 1 + heroes);
            for &p in opponents {
                assert!(t
                    .g
                    .permanents_of(A)
                    .iter()
                    .any(|&id| t.g.obj(id).owner == p && t.name(id) == BEAR))
            }
            let mut u = fixture(row, db, seats);
            u.add(db, second, F, Library, 1);
            u.start();
            assert_eq!(u.num(A, BEAR), heroes);
            assert_eq!(u.num(A, F), 2);
            assert_eq!(u.g.player(second).exile.len(), 1)
        }
        (88, "Which of You Burns Brightest?") => {
            assert_eq!(t.life(), [40, 18, 20, 20][..seats]);
            assert_eq!(t.grave(), [3, 6, 3, 3][..seats]);
            assert_eq!(t.size(), [9, 6, 9, 9][..seats]);
            let mut u = fixture(row, db, seats);
            u.yes = false;
            u.start();
            assert_eq!(u.life()[1], 20);
            assert_eq!(u.size(), vec![9; seats])
        }
        (90, "You Cannot Hide from Me") => {
            t.atk(vec![(a, P(B))]);
            t.pt(a, 4, 4);
            assert!(t.has(a, Keyword::Vigilance));
            assert!(!t.g.can_block(b, a));
            assert!(!t.g.obj(a).tapped);
            t.phase(A, Step::Main2);
            t.dev(DevOp::Life {
                player: B,
                life: 10,
            });
            t.phase(B, Step::End);
            t.ongoing(true);
            t.phase(A, Step::Main1);
            t.dev(DevOp::Life { player: B, life: 9 });
            t.phase(B, Step::End);
            t.ongoing(false)
        }
        (91, "You Exist Only to Amuse") => {
            let id = t.tokens("Devil Token", 3, 1, 1);
            t.pt(c, 1, 1);
            assert!(!t.has(c, Keyword::Flying));
            t.kill(id);
            assert_eq!(t.life()[1], 19);
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            t.pt(c, 2, 2);
            assert!(t.has(c, Keyword::Flying));
            for mode in [0, 1] {
                let mut u = fixture(row, db, seats);
                u.dev(DevOp::Remove { card: u.id(A, F) });
                u.modes = vec![mode];
                u.start();
                assert_eq!(u.has(c, Keyword::Flying), mode == 0);
                assert_eq!(u.num(A, "Devil Token"), if mode == 0 { 3 } else { 0 })
            }
        }
        (92, "You Live Only Because I Will It") => assert_eq!(t.life(), [20, 40, 20, 20][..seats]),
        (93, "You Will Know True Suffering") => {
            assert_eq!(t.size(), [10, 9, 8, 8][..seats]);
            assert_eq!(t.g.obj(t.id(B, CMD)).damage, 0);
            assert_eq!(t.g.obj(a).damage, 0);
            assert_eq!(t.g.obj(b).damage, 1);
            assert_eq!(t.g.obj(c).damage, 1)
        }
        (94, "Your Fate Is Thrice Sealed") => {
            assert_eq!(t.hand()[0], 6);
            assert_eq!(t.deck()[0], 21);
            assert_eq!(t.num(A, F), 3)
        }
        (95, "Your Inescapable Doom") => {
            t.phase(A, Step::End);
            assert_eq!(t.life(), [40, if duel { 25 } else { 20 }, 25, 20][..seats]);
            t.phase(B, Step::Main1);
            t.phase(A, Step::End);
            assert_eq!(t.life(), [40, if duel { 23 } else { 20 }, 23, 20][..seats]);
            t.ongoing(true)
        }
        (96, "Your Mistake Is My Triumph") => {
            assert_eq!(t.deck(), vec![21; seats]);
            assert_eq!(t.grave(), [5, 6, 6, 6][..seats]);
            assert_eq!(t.num(A, BEAR), 2)
        }
        (97, "Your Nightmares Are Delicious") => {
            assert_eq!(t.hand(), [7, 5, 4, 4][..seats]);
            assert_eq!(t.grave(), [3, 5, 3, 3][..seats]);
            let mut u = fixture(row, db, seats);
            u.add(db, third, F, Hand, 4);
            u.start();
            assert_eq!(u.hand(), [4, if duel { 5 } else { 4 }, 4, 5][..seats])
        }
        (98, "Your Own Face Mocks You") => {
            t.tokens(BEAR, 1, 2, 2);
            let id = t.tokens(DRAKE, 1, 2, 2);
            assert!(t.has(id, Keyword::Flying));
            let mut u = fixture(row, db, seats);
            u.aim = vec![O(b)];
            u.start();
            u.tokens(BEAR, 1, 2, 2);
            let id = u.tokens("Scarecrow Token", 1, 4, 4);
            assert!(u.has(id, Keyword::Vigilance))
        }
        (99, "Your Plans Mean Nothing") => {
            assert_eq!(t.hand(), [7, 3, 3, 4][..seats]);
            assert_eq!(t.grave(), [7, 7, 7, 3][..seats]);
            assert_eq!(t.deck(), [17, 21, 21, 24][..seats]);
            let mut u = fixture(row, db, seats);
            u.aim = if duel { vec![P(B)] } else { vec![P(B), P(D)] };
            u.add(db, third, F, Hand, 2);
            u.start();
            assert_eq!(u.hand(), [4, if duel { 5 } else { 3 }, 4, 5][..seats]);
            assert_eq!(u.deck(), [24, if duel { 19 } else { 21 }, 24, 19][..seats])
        }
        (100, "Your Puny Minds Cannot Fathom") => {
            assert_eq!(t.hand()[0], 8);
            assert_eq!(t.g.hand_size_limit(A), None);
            t.phase(B, Step::Main1);
            assert_eq!(t.hand()[0], 8);
            t.phase(A, Step::Main1);
            assert_eq!(t.g.hand_size_limit(A), Some(7))
        }
        _ => panic!("unknown or reordered scheme {i}"),
    }
}
