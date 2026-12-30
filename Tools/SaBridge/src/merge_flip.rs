//! Kamigawa flip cards keep the printed mana cost and orientation until they leave play.
use super::*;
use mtg_engine::{
    card::Keyword,
    decision::Opt,
    CardDb, Choices, Event,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const BALOTH: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const DRAKE: &str = "Wind Drake";
const SHOCK: &str = "Shock";

fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn one(target: Target) -> Choices {
    Choices::targets(vec![vec![target]])
}
fn free() -> Choices {
    Choices::default()
}
fn moved(g: &Game, old: ObjectId, zone: Zone) -> ObjectId {
    let new = g.obj(old).moved_to.expect("no zone change");
    assert_eq!(
        g.obj(new).zone,
        zone,
        "{} wrong destination",
        g.obj(old).card.name
    );
    new
}
#[derive(Clone)]
struct Table {
    g: Game,
    aim: Target,
    prefer: &'static str,
    optional: bool,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "Island",
            optional: true,
        }
    }
    #[track_caller]
    fn play(&mut self, a: Action) -> Vec<Event> {
        let who = self.g.pending().player().expect("unexpected end of game");
        self.g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("Rejected {a:?} at {:?}: {e:?}", self.g.pending()))
    }
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..350 {
            if done(&self.g) {
                return;
            }

            let a = match self.g.pending() {
                Decision::PickTargets { options, .. } if options.contains(&self.aim) => {
                    Action::PickTargets {
                        targets: vec![self.aim],
                    }
                }
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.optional)
                }
                Decision::PickCards {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&id| self.name(id) != self.prefer);
                    options.truncate(if self.optional { max } else { min });
                    Action::PickCards { cards: options }
                }
                _ => mtg_engine::scenario::default_answer(&self.g).unwrap().1,
            };
            self.play(a);
        }
        panic!(
            "Stalled at {:?} {:?} {:?}",
            self.g.active,
            self.g.step,
            self.g.pending()
        );
    }
    fn settle(&mut self) {
        self.until(quiet)
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && quiet(g))
    }
    fn next(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Main1)
    }
    fn run(&mut self, a: Action) {
        self.play(a);
        self.settle()
    }
    fn me(&mut self) {
        self.until(|g| quiet(g) && g.pending().player() == Some(A))
    }
    fn name(&self, id: ObjectId) -> &str {
        &self.g.obj(id).def.name
    }
    fn life(&self) -> (i32, i32) {
        (self.g.player(A).life, self.g.player(B).life)
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn deck(&self, p: PlayerId) -> usize {
        self.g.player(p).library.len()
    }
    fn stats(&self, id: ObjectId) -> (i32, i32) {
        let c = self.g.card_view(id);
        (c.power.unwrap(), c.toughness.unwrap())
    }
    fn kw(&self, id: ObjectId, k: Keyword) -> bool {
        self.g.card_view(id).keywords.contains(&k)
    }
    fn board(&self, p: PlayerId, n: &str) -> Vec<ObjectId> {
        self.g
            .permanents_of(p)
            .into_iter()
            .filter(|&i| self.name(i) == n)
            .collect()
    }
    #[track_caller]
    fn find(&self, p: PlayerId, n: &str, z: Zone) -> ObjectId {
        let pl = self.g.player(p);
        let zone = match z {
            Hand => &pl.hand,
            Graveyard => &pl.graveyard,
            Library => &pl.library,
            Exile => &pl.exile,
            Battlefield => &self.g.battlefield,
            _ => panic!(),
        };
        *zone
            .iter()
            .find(|&&i| self.name(i) == n && (z != Battlefield || self.g.obj(i).controller == p))
            .unwrap_or_else(|| panic!("Missing {n} in {z:?} of {p:?}"))
    }
    fn own(&self, n: &str) -> ObjectId {
        self.find(A, n, Battlefield)
    }
    fn foe(&self, n: &str) -> ObjectId {
        self.find(B, n, Battlefield)
    }
    fn card(&self, n: &str) -> ObjectId {
        self.find(A, n, Hand)
    }
    fn token(&self, p: PlayerId, sub: &str) -> Vec<ObjectId> {
        self.g
            .permanents_of(p)
            .into_iter()
            .filter(|&i| self.g.obj(i).token && self.g.characteristics(i).types.has_subtype(sub))
            .collect()
    }
    fn legal(&self, id: ObjectId) -> Vec<Action> {
        self.g.legal_actions_of_card(A, id)
    }
    fn activate(&mut self, src: ObjectId, c: Choices) {
        self.run(Action::Activate {
            source: src,
            index: 0,
            choices: c,
        })
    }
    fn attack(&mut self, ids: &[ObjectId]) {
        self.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&i| (i, P(B))).collect(),
        });
        assert_eq!(self.g.step, Step::DeclareAttackers)
    }
    fn post(&mut self) {
        let turn = self.g.turn;
        self.phase(A, Step::Main2);
        assert_eq!(self.g.turn, turn)
    }
    #[track_caller]
    fn put_on_stack(&mut self, id: ObjectId, c: Choices) -> ObjectId {
        self.me();
        let targets = c.targets.clone();
        self.play(Action::Cast {
            card: id,
            choices: c,
        });
        let stack = moved(&self.g, id, Stack);
        let item = self
            .g
            .stack
            .iter()
            .find(|s| s.card == Some(stack))
            .expect("cast has no stack item");
        if !targets.is_empty() {
            assert_eq!(item.targets, targets)
        }
        stack
    }
    fn cast(&mut self, n: &str, c: Choices) {
        self.put_on_stack(self.card(n), c);
        self.settle();
    }
}

impl Table {
    fn front(&self, id: ObjectId) {
        assert!(!self.g.shows_back(id), "unexpected flip");
        assert_eq!(self.name(id), self.g.obj(id).card.name);
    }
    fn ki(&self, id: ObjectId) -> i32 {
        self.g.obj(id).counters.values().sum()
    }
    fn blocked(&mut self, attacker: ObjectId, blocker: ObjectId) {
        self.attack(&[attacker]);
        self.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        self.run(Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        });
    }
    fn auto(&mut self, id: ObjectId) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .expect("activation");
        self.run(a);
    }
}
// Check the actual legendary definition produced by the flip. The three
// independent fixtures isolate the keep decision from ability sequencing.
fn legend(g: &Game, id: ObjectId) {
    let mut dup = Game::new(2, 11);
    let active = g.obj(id).def.clone();
    let pair = [
        dup.create_card(A, active.clone(), Battlefield),
        dup.create_card(A, active.clone(), Battlefield),
    ];
    let other = dup.create_card(B, active, Battlefield);
    dup.start_at(4, A, Step::Main1);
    if matches!(dup.pending(), Decision::Priority { .. }) {
        dup.submit(A, Action::Pass).unwrap();
    }
    let Decision::PickCards {
        player: A,
        purpose: Purpose::LegendKeep,
        options,
        ..
    } = dup.pending()
    else {
        panic!(
            "missing legend choice for {}: {:?}",
            g.obj(id).def.name,
            dup.pending()
        )
    };
    assert_eq!(options.len(), 2);
    for j in 0..2 {
        let mut h = dup.clone();
        h.submit(
            A,
            Action::PickCards {
                cards: vec![pair[j]],
            },
        )
        .unwrap();
        assert!(h.battlefield.contains(&pair[j]) && h.battlefield.contains(&other));
        moved(&h, pair[1 - j], Graveyard);
    }
}
pub(super) fn check(g: Game, row: &Value, _db: &mut CardDb) {
    use Keyword::*;
    let i = row["flip"].as_u64().unwrap();
    let name = row["name"].as_str().unwrap();
    let back = row["back"].as_str().unwrap();
    let mut t = Table::new(g);
    let (src, bear, bal, small) = (
        t.card(name),
        t.own(BEAR),
        t.foe(BALOTH),
        t.foe("Fugitive Wizard"),
    );
    let mv = t.g.mana_value_of(src);
    assert!(mv > 0);
    assert!(t
        .legal(src)
        .iter()
        .any(|a| matches!(a,Action::Cast{choices,..}if choices.face.is_none())));
    assert!(t
        .g
        .check_action(
            A,
            &Action::Cast {
                card: src,
                choices: Choices {
                    face: Some(1),
                    ..free()
                }
            }
        )
        .is_err());
    let stack = t.put_on_stack(src, free());
    t.front(stack);
    t.settle();
    let old = moved(&t.g, stack, Battlefield);
    t.front(old);
    let mut id = old;
    let flipped = |t: &Table, id: ObjectId| {
        assert_eq!(t.g.obj(id).zone, Battlefield);
        assert_eq!(t.g.obj(id).card.name, name);
        assert!(t.g.shows_back(id));
        assert_eq!(t.name(id), back);
        assert_eq!(t.g.mana_value_of(id), mv);
    };
    match i {
        0 => {
            t.attack(&[id]);
            t.post();
            flipped(&t, id);
            assert_eq!(t.stats(id), (2, 2));
            assert_eq!(t.life().1, 39);
            assert!(t.g.obj(id).tapped);
            assert!(t
                .g
                .check_action(A, &Action::cast(t.card(SHOCK), vec![O(id)]))
                .is_err());
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.life().1, 36);
        }
        1 => {
            t.next();
            let mut low = t.clone();
            low.optional = false;
            low.activate(id, free());
            low.front(id);
            t.prefer = "Plains";
            t.activate(id, free());
            flipped(&t, id);
            assert!(t.g.obj(id).tapped);
            assert_eq!(t.board(A, "Plains").len(), 1);
            t.next();
            t.activate(id, free());
            let tok = t.token(A, "Elemental");
            assert_eq!(tok.len(), 1);
            assert_eq!(t.stats(tok[0]), (10, 10));
        }
        2 | 4 | 5 | 7 | 8 => {
            t.cast("Wandering Ones", free());
            assert_eq!(t.ki(id), 1);
            t.front(id);
            let mut low = t.clone();
            low.phase(A, Step::End);
            low.front(id);
            t.cast("Wandering Ones", free());
            assert_eq!(t.ki(id), 2);
            t.front(id);
            let mut no = t.clone();
            no.optional = false;
            no.phase(A, Step::End);
            no.front(id);
            t.phase(A, Step::End);
            flipped(&t, id);
            assert_eq!(t.ki(id), 2);
            match i {
                2 => {
                    assert!(t.kw(id, Trample));
                    t.activate(id, one(O(bear)));
                    assert_eq!(t.stats(bear), (4, 4));
                    t.phase(B, Step::Main1);
                    assert_eq!(t.stats(bear), (2, 2));
                }
                4 => {
                    let bolt = t.put_on_stack(t.card(SHOCK), one(P(B)));
                    t.optional = false;
                    t.activate(id, one(O(bolt)));
                    moved(&t.g, bolt, Graveyard);
                    assert_eq!(t.life().1, 40);
                }
                5 => {
                    t.activate(id, one(O(bal)));
                    assert_eq!(t.g.obj(bal).controller, A);
                    t.phase(B, Step::Main1);
                    assert_eq!(t.g.obj(bal).controller, B);
                }
                7 => {
                    assert!(t.kw(id, Flying));
                    t.activate(id, one(O(bear)));
                    t.cast(SHOCK, one(O(bear)));
                    assert!(t.g.battlefield.contains(&bear));
                    assert_eq!(t.g.card_view(bear).damage, 0);
                }
                _ => {
                    assert!(t.g.can_block(bal, bear));
                    t.activate(id, one(O(bear)));
                    assert!(!t.g.can_block(bal, bear));
                    t.phase(B, Step::Main1);
                    assert!(t.g.can_block(bal, bear));
                }
            }
            assert_eq!(t.ki(id), 1);
        }
        3 => {
            t.cast("Holy Strength", one(O(id)));
            t.next();
            t.blocked(id, small);
            t.front(id);
            t.post();
            moved(&t.g, small, Graveyard);
            flipped(&t, id);
            assert_eq!(t.stats(id), (4, 6));
            assert!(t.kw(id, DoubleStrike));
            t.next();
            t.blocked(id, bal);
            assert_eq!(t.stats(id), (6, 8));
            t.post();
            moved(&t.g, bal, Graveyard);
        }
        6 => {
            for _ in 0..2 {
                t.cast(ROCK, free());
                t.front(id);
            }
            t.cast(ROCK, free());
            flipped(&t, id);
            assert!(!t.g.is_creature(id));
            t.phase(B, Step::Main1);
            for j in 0..2 {
                let n = t.find(B, ROCK, Hand);
                t.play(Action::cast(n, vec![]));
                let spell = moved(&t.g, n, Stack);
                t.settle();
                moved(&t.g, spell, if j == 0 { Graveyard } else { Battlefield });
            }
        }
        9 => {
            assert!(!t.g.can_block(id, bal));
            t.put_on_stack(t.card("Murder"), one(O(id)));
            t.until(|g| g.obj(id).moved_to.is_some());
            let grave = moved(&t.g, id, Graveyard);
            t.settle();
            id = moved(&t.g, grave, Battlefield);
            assert_ne!(id, old);
            flipped(&t, id);
            assert_eq!(t.stats(bear), (4, 4));
            assert!(t.kw(bear, Flying));
            t.activate(bear, free());
            assert_eq!(t.stats(bear), (5, 4));
        }
        10 => {
            t.next();
            let prey = t.foe("Centaur Courser");
            assert!(t
                .g
                .check_action(
                    A,
                    &Action::Activate {
                        source: id,
                        index: 0,
                        choices: one(O(prey))
                    }
                )
                .is_err());
            t.cast(SHOCK, one(O(prey)));
            t.activate(id, one(O(prey)));
            moved(&t.g, prey, Graveyard);
            flipped(&t, id);
            assert!(t.g.obj(id).tapped);
            t.next();
            t.cast(SHOCK, one(O(bal)));
            t.activate(id, one(O(bal)));
            moved(&t.g, bal, Graveyard);
        }
        11 => {
            t.next();
            assert_eq!(t.hand(A), 8);
            t.activate(id, free());
            assert_eq!(t.hand(A), 9);
            flipped(&t, id);
            t.next();
            let count = t.hand(A);
            let before = t.deck(B);
            t.activate(id, one(P(B)));
            assert_eq!(before - t.deck(B), count);
        }
        12 => {
            t.cast("Holy Strength", one(O(id)));
            let mut one_aura = t.clone();
            one_aura.phase(A, Step::End);
            one_aura.front(id);
            t.cast("Flight", one(O(id)));
            t.phase(A, Step::End);
            flipped(&t, id);
            let aura = t.own("Flight");
            assert!(t.kw(id, Flying));
            t.prefer = BEAR;
            t.aim = O(bear);
            t.activate(id, one(O(aura)));
            assert_eq!(t.g.obj(aura).attached_to, Some(bear));
            assert!(t.kw(bear, Flying) && !t.kw(id, Flying));
        }
        13 => {
            let fodder = t.board(A, ROCK);
            for z in &fodder[..2] {
                t.cast(SHOCK, one(O(*z)));
            }
            let mut low = t.clone();
            low.phase(A, Step::End);
            low.front(id);
            t.cast(SHOCK, one(O(fodder[2])));
            t.front(id);
            t.phase(A, Step::End);
            flipped(&t, id);
            t.phase(B, Step::Main1);
            assert_eq!(t.g.player(B).graveyard.len(), 1);
            t.phase(A, Step::Main1);
            moved(&t.g, bear, Graveyard);
        }
        14 => {
            for land in ["Island", "Swamp"] {
                let z = t.find(B, land, Graveyard);
                t.activate(id, one(O(z)));
                moved(&t.g, z, Exile);
                if land == "Island" {
                    t.front(id);
                }
            }
            flipped(&t, id);
            t.next();
            let z = t.find(A, DRAKE, Graveyard);
            t.activate(id, one(O(z)));
            moved(&t.g, z, Battlefield);
            t.own(DRAKE);
        }
        15 => {
            t.next();
            let count = t.hand(B);
            t.activate(id, one(P(B)));
            assert_eq!(t.hand(B), count - 1);
            t.front(id);
            // Hand size is checked after the discard, before the opponent draws again.
            assert_eq!(t.hand(B), 1);
            t.cast("Cerulean Wisps", one(O(id)));
            t.activate(id, one(P(B)));
            assert_eq!(t.hand(B), 0);
            flipped(&t, id);
            t.phase(B, Step::Main1);
            assert_eq!(t.life().1, 37);
        }
        16 => {
            t.next();
            t.activate(id, free());
            flipped(&t, id);
            let snake = t.token(A, "Snake");
            assert_eq!(snake.len(), 1);
            assert_eq!(t.stats(snake[0]), (1, 1));
            t.activate(
                id,
                Choices {
                    cost_picks: vec![snake],
                    ..one(O(bear))
                },
            );
            assert_eq!(t.stats(bear), (5, 5));
            assert!(t.token(A, "Snake").is_empty());
        }
        17 => {
            assert_eq!(t.life().0, 29);
            t.cast("Revitalize", free());
            flipped(&t, id);
            assert_eq!(t.life().0, 32);
            t.cast(SHOCK, one(O(bear)));
            assert!(t.g.battlefield.contains(&bear));
            assert_eq!(t.g.card_view(bear).damage, 0);
        }
        18 => {
            let mut low = t.clone();
            let island = low.card("Island");
            low.run(low.legal(island).into_iter().next().unwrap());
            low.auto(id);
            low.front(id);
            t.auto(id);
            flipped(&t, id);
            for (name, index) in [("Forest", 4), ("Island", 1), ("Mountain", 3)] {
                let land = t.board(A, name);
                let mut expected = t.g.player(A).pool.counts();
                expected[index] += land.len() as u32;
                t.run(Action::ActivateMana {
                    source: *land.iter().find(|&&x| !t.g.obj(x).tapped).unwrap(),
                    index: 0,
                    color: None,
                });
                assert_eq!(t.g.player(A).pool.counts(), expected, "{name}");
            }
        }
        19 => {
            assert!(!t.kw(bear, Flying));
            t.cast("Flight", one(O(id)));
            flipped(&t, id);
            assert!(t.kw(bear, Flying));
            assert!(!t.kw(bal, Flying));
        }
        _ => panic!("unhandled flip card {name}"),
    }
    flipped(&t, id);
    legend(&t.g, id);
    // Zone changes discard the flipped state, even after multiple turn boundaries.
    t.cast("Boomerang", one(O(id)));
    let returned = moved(&t.g, id, Hand);
    t.front(returned);
    assert_eq!(t.g.mana_value_of(returned), mv);
    assert_eq!(t.ki(returned), 0);
    if i == 19 || i == 9 {
        assert!(!t.kw(bear, Flying));
    }
}
