use super::*;
use mtg_engine::Step;
use mtg_engine::{
    card::Keyword,
    decision::Opt,
    CardDb, Choices, Event,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const BALOTH: &str = "Rumbling Baloth";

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
    dice: Vec<i32>,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "Island",
            optional: true,
            dice: vec![],
        }
    }
    #[track_caller]
    fn play(&mut self, a: Action) -> Vec<Event> {
        if std::env::var_os("V_TRACE").is_some() && !matches!(a, Action::Pass) {
            eprintln!(
                "{} {:?} {:?} <= {:?}",
                self.g.turn,
                self.g.step,
                self.g.pending(),
                a
            );
        }
        let who = self.g.pending().player().expect("unexpected end of game");
        let events = self
            .g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("Rejected {a:?} at {:?}: {e:?}", self.g.pending()));
        for e in &events {
            if let Event::DiceRolled {
                player: A,
                sides: 20,
                result,
            } = e
            {
                self.dice.push(*result)
            }
        }
        events
    }
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..1200 {
            if done(&self.g) {
                return;
            }

            let a = match self.g.pending() {
                Decision::NameCard { .. } => Action::NameCard {
                    name: BEAR.to_string(),
                },
                Decision::Priority { player } if self.g.cast_window().is_some() => {
                    let c = self.g.cast_window().unwrap().card;
                    self.g
                        .legal_actions_of_card(player, c)
                        .into_iter()
                        .find(|a| matches!(a, Action::Cast { .. }))
                        .unwrap_or(Action::Pass)
                }
                Decision::PickNumber {
                    purpose: mtg_engine::decision::Purpose::LoopRepeat,
                    ..
                } => Action::PickNumber { n: 0 },
                Decision::PickNumber { min, max, .. } => Action::PickNumber {
                    n: 3.clamp(min, max),
                },
                Decision::PickOptions { ref options, .. }
                    if options.contains(&Opt::Subtype("Bear".into())) =>
                {
                    Action::PickOptions {
                        picks: vec![options
                            .iter()
                            .position(|o| o == &Opt::Subtype("Bear".into()))
                            .unwrap()],
                    }
                }
                Decision::PickOptions { ref options, .. } if matches!(self.aim,O(id) if options.contains(&Opt::Source(id))) => {
                    Action::PickOptions {
                        picks: vec![options
                            .iter()
                            .position(|o| matches!(o,Opt::Source(id) if self.aim==O(*id)))
                            .unwrap()],
                    }
                }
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
                _ => {
                    mtg_engine::scenario::default_answer(&self.g)
                        .unwrap_or_else(|| panic!("game over {:?}", self.g.pending()))
                        .1
                }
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
        self.act(src, 0, c)
    }
    fn act(&mut self, src: ObjectId, index: usize, c: Choices) {
        self.run(Action::Activate {
            source: src,
            index,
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
        self.auto_idx(id, 0)
    }
    fn auto_idx(&mut self, id: ObjectId, idx: usize) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate {index,..} if *index==idx))
            .expect("activation");
        self.run(a);
    }
}

fn sac(c: ObjectId, t: Target) -> Choices {
    Choices {
        sacrifice: vec![c],
        ..one(t)
    }
}
impl Table {
    fn hit(&self, id: ObjectId) -> i32 {
        self.g.card_view(id).damage
    }
    fn land(&mut self, n: &str) {
        self.run(Action::PlayLand {
            card: self.card(n),
            back: false,
        })
    }
}

fn mana(t: &mut Table, id: ObjectId, n: i32) {
    let old = t.g.player(A).pool.total();
    let a =
        t.g.legal_mana_actions(A, &|x| x == id)
            .into_iter()
            .find(|a| matches!(a, Action::ActivateMana { .. }))
            .expect("mana");
    t.run(a);
    assert_eq!(t.g.player(A).pool.total() as i32, old as i32 + n);
    assert!(t.g.obj(id).tapped);
}
fn scenario(g: Game, row: &Value, db: &mut CardDb) {
    let n = row["name"].as_str().unwrap();
    let i = row["aligned"].as_u64().unwrap();
    let mut t = Table::new(g);
    let card = t.card(n);
    let m = t.own("Memnite");
    let bear = t.own(BEAR);
    let mut cards = vec![];
    if i == 107 {
        cards.push("Jace's Sentinel");
    }
    if i == 154 {
        cards.extend([
            "Death of a Thousand Stings",
            "Lethal Sting",
            "Stinging Shot",
        ]);
    }
    if i == 111 {
        cards.extend([
            "Abrupt Decay",
            "Blightning",
            "Bloodbraid Elf",
            "Lightning Bolt",
            "Tarmogoyf",
            "Liliana of the Veil",
        ]);
    }
    if !cards.is_empty() {
        let texts: Vec<_> = cards.iter().map(|n| db.script_text(n).unwrap()).collect();
        let lib = std::sync::Arc::new(mtg_engine::db::CardLibrary::new(CardDb::from_texts(
            texts.iter().map(String::as_str),
        )));
        t.g.set_card_library(lib);
    }
    let life = t.life();
    let deck = t.deck(A);
    if i == 99 {
        assert!(t
            .legal(card)
            .iter()
            .all(|a| matches!(a,Action::Cast{choices,..} if choices.face.is_none())));
    }
    if i == 200 {
        let mut flash = t.clone();
        flash.phase(B, Step::Main1);
        flash.me();
        flash.cast(n, free());
        assert_eq!(flash.g.active, B);
        assert_eq!(flash.name(flash.own(n)), n);
    }
    if i == 139 {
        t.phase(B, Step::Main1);
        let attackers = [t.foe(BEAR), t.foe(BALOTH)];
        t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
        t.run(Action::DeclareAttackers {
            attackers: attackers.iter().map(|&x| (x, P(A))).collect(),
        });
        t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        t.run(Action::DeclareBlockers { blocks: vec![] });
        t.cast(n, free());
        let ox = t.own(n);
        let blocks = &t.g.combat.as_ref().unwrap().blocks;
        for id in attackers {
            assert!(blocks.contains(&(ox, id)));
        }
        t.phase(B, Step::Main2);
        assert_eq!(t.life().0, 40);
        return;
    }
    if i == 16 {
        assert_eq!(t.g.obj(card).card.name, "Bind");
        for name in ["Bind", "Bind // Liberate", "Start // Finish", "Start // Fire"] {
            assert_eq!(db.get(name).unwrap().name, name);
        }
        assert_eq!(db.get("Start").unwrap().name, "Start // Fire");
        assert!(t.legal(card).is_empty());
        let stone = t.own("Prodigal Pyromancer");
        t.play(Action::Activate {
            source: stone,
            index: 0,
            choices: one(P(B)),
        });
        assert_eq!(t.g.pending().player(), Some(A));
        let a = t.legal(card).into_iter().next().expect("counter");
        t.run(a);
        assert_eq!(t.deck(A), deck - 1);
        assert_eq!(t.life().1, 40);
        assert!(t.g.stack.is_empty());
        return;
    }
    if i == 44 {
        let foe = t.foe(BEAR);
        let a = t
            .legal(card)
            .into_iter()
            .find(
                |a| matches!(a,Action::Cast{choices,..} if choices.targets.contains(&vec![O(foe)])),
            )
            .unwrap();
        t.run(a);
        moved(&t.g, foe, Graveyard);
        assert_eq!(t.token(A, "Food").len(), 1);
        return;
    }
    if i == 105 {
        t.cast(n, one(O(bear)));
        assert_eq!(t.stats(bear), (2, 2));
        assert!(t.g.player(A).graveyard.iter().any(|&x| t.name(x) == n));
        return;
    }
    if i == 231 {
        t.cast(n, one(O(bear)));
        assert!(t.kw(bear, Keyword::Flying));
        assert_eq!(t.deck(A), deck - 1);
        return;
    }
    if i == 111 {
        t.cast(n, free());
        assert!(t
            .g
            .objects
            .iter()
            .any(|o| cards.contains(&o.def.name.as_str())));
        assert!(!t.legal(t.find(A, n, Graveyard)).is_empty());
        return;
    }
    if i == 37 {
        t.aim = O(t.find(A, SHOCK, Graveyard));
    }
    if i == 194 {
        t.aim = O(t.foe("Forest"));
    }
    let id = if matches!(
        i,
        78 | 91 | 98 | 107 | 141 | 176 | 203 | 211 | 223 | 225 | 228 | 237
    ) {
        if i == 228 {
            let mut adv = t.clone();
            let act = adv
                .legal(card)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            adv.run(act);
            assert_eq!(adv.deck(A), deck - 2);
            assert_eq!(adv.life().1, life.1 - 2);
        }
        t.land(n);
        t.own(n)
    } else {
        if i == 37 {
            let act = t.legal(card).into_iter().last().unwrap();
            t.run(act);
        } else {
            t.cast(n, free());
        }
        t.own(n)
    };
    match i {
        17 => {
            assert!(t.kw(id, Keyword::Haste));
            t.cast("Giant Growth", one(O(id)));
            assert_eq!(t.stats(id), (10, 10));
            assert_eq!(t.life().1, 38);
            t.cast("Memnite", free());
            assert!(t.kw(id, Keyword::Trample));
        }
        20 => {
            let (p, q) = t.stats(id);
            t.next();
            t.attack(&[id]);
            assert_eq!(t.stats(id), (p + 2, q));
            assert!(t.kw(id, Keyword::DoubleStrike));
        }
        23 => {
            assert!(t.kw(m, Keyword::Lifelink));
            assert!(!t.kw(bear, Keyword::Lifelink));
            t.attack(&[m]);
            t.post();
            assert_eq!(t.life(), (41, 39));
        }
        35 => {
            t.next();
            t.attack(&[id, bear]);
            assert_eq!(t.token(A, "Clue").len(), 2);
            assert!(t.kw(id, Keyword::Menace));
        }
        37 => {
            let shock = t.find(A, SHOCK, Exile);
            assert_eq!(t.ki(shock), 1);
            t.next();
            let before = t.life();
            t.attack(&[id]);
            assert!(
                t.life() != before
                    || t.g.battlefield.iter().any(|&x| t.hit(x) > 0)
                    || !t.g.player(A).graveyard.is_empty()
            );
        }
        49 => {
            t.next();
            let z = t.token(B, "Zombie");
            assert_eq!(z.len(), 3);
            assert_eq!(t.stats(z[0]), (2, 2));
            let d = t.deck(A);
            t.activate(id, one(O(z[0])));
            assert_eq!(t.token(B, "Zombie").len(), 2);
            assert_eq!(t.deck(A), d - 1);
        }
        51 => {
            assert_eq!(t.ki(id), 1);
            assert!(t.g.must_attack(t.foe(BEAR)));
            assert!(!t.g.must_attack(t.foe(BALOTH)));
            t.next();
            assert_eq!(t.ki(id), 2);
            t.next();
            moved(&t.g, id, Graveyard);
        }
        55 => {
            assert!(t.kw(id, Keyword::Hexproof));
            t.next();
            let d = t.deck(A);
            t.attack(&[id]);
            assert!(!t.g.obj(id).tapped);
            assert!(!t.kw(id, Keyword::Hexproof));
            t.post();
            assert_eq!(t.deck(A), d - 1);
        }
        59 => {
            assert_eq!(t.deck(A), deck - 1);
            assert_eq!(t.board(A, "Forest").len(), 4);
            t.next();
            t.attack(&[id]);
            assert_ne!(t.name(id), n);
            assert!(t.kw(id, Keyword::Trample));
        }
        62 => {
            t.next();
            mana(&mut t, id, 2);
        }
        63 => {
            t.next();
            let f = t.foe("Forest");
            t.activate(id, one(O(f)));
            moved(&t.g, f, Graveyard);
            assert_eq!(t.board(B, "Mana Confluence").len(), 1);
        }
        64 => {
            t.next();
            t.aim = O(id);
            let h = t.hand(A) as i32;
            t.attack(&[id]);
            assert_eq!(t.stats(id), (0, 7 + h));
            t.post();
            assert_eq!(t.life().1, 40 - 7 - h);
        }
        66 => {
            let murder = t.card("Murder");
            t.auto(murder);
            moved(&t.g, murder, Exile);
            t.aim = O(t.foe(BEAR));
            t.cast("Memnite", free());
            assert!(t.g.must_attack(t.foe(BEAR)));
        }
        67 => {
            assert_eq!(t.g.hand_size_limit(A), Some(11));
            t.next();
            let d = t.deck(A);
            t.attack(&[id]);
            assert_eq!(t.deck(A), d - 1);
            assert_eq!(t.life().0, 39);
        }
        78 | 176 | 228 => {
            assert!(t.g.obj(id).tapped);
            t.next();
            mana(&mut t, id, 1);
        }
        81 => {
            // Legacy Summon must already be a creature before the Licid attaches.
            assert!(t.g.characteristics(id).types.has(mtg_engine::card::CardType::Creature));
            assert_eq!(t.stats(id), (1, 1));
            t.next();
            t.activate(id, one(O(bear)));
            assert!(t.kw(bear, Keyword::Flanking));
            assert!(!t
                .g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Creature));
        }
        83 => {
            assert!(t.kw(id, Keyword::Menace));
            t.cast("Murder", one(O(bear)));
            assert!(t.token(A, "Treasure").is_empty());
            let src = t.own("Viscera Seer");
            t.activate(
                src,
                Choices {
                    sacrifice: vec![m],
                    ..free()
                },
            );
            let z = t.token(A, "Treasure");
            assert_eq!(z.len(), 1);
            assert!(t.g.obj(z[0]).tapped);
            assert_eq!(t.stats(id), (4, 4));
        }
        90 => {
            t.next();
            let d = t.deck(A);
            t.cast("Giant Growth", one(O(id)));
            t.attack(&[id]);
            t.post();
            assert_eq!(t.deck(A), d - 4);
            assert_eq!(t.life().1, 36);
        }
        91 => {
            assert!(t.g.cant_block(id));
            assert!(t.g.legal_mana_actions(A, &|x| x == id).is_empty());
            t.next();
            mana(&mut t, id, 1);
        }
        97 => {
            assert_eq!(t.ki(id), 1);
            t.next();
            t.attack(&[id]);
            assert!(t.ki(id) == 2 || t.life().1 == 36 || t.kw(id, Keyword::Indestructible));
        }
        98 => {
            mana(&mut t.clone(), id, 1);
            t.auto(id);
            assert_eq!(t.token(A, "Clue").len(), 1);
            for _ in 0..2 {
                t.cast("Thraben Inspector", free());
            }
            let clues = t.token(A, "Clue");
            assert_eq!(clues.len(), 3);
            for c in clues {
                t.auto(c);
            }
            t.aim = O(t.find(A, BALOTH, Graveyard));
            t.phase(A, Step::End);
            assert_eq!(t.name(id), "The Upside Down");
            let bal = t.own(BALOTH);
            t.cast("Murder", one(O(bal)));
            assert_eq!(t.name(id), n);
        }
        99 => {
            t.cast(SHOCK, one(P(B)));
            let z = t.token(A, "Zombie");
            assert_eq!(z.len(), 2);
            assert!(z.iter().all(|&x| t.g.obj(x).tapped));
            t.cast("Murder", one(O(id)));
            let dead = moved(&t.g, id, Graveyard);
            let ways = t.legal(dead);
            assert_eq!(ways.len(), 2);
            let mut dst = std::collections::HashSet::new();
            for a in ways {
                assert!(matches!(&a,Action::Cast{choices,..}if choices.face==Some(0)));
                let mut b = t.clone();
                b.run(a);
                assert_eq!(b.life().0, 37);
                assert_eq!(b.deck(A), deck - 1);
                assert!(b.g.player(A).exile.iter().any(|&x| b.name(x) == n));
                assert!(b.g.player(A).exile.iter().all(|&x| b.legal(x).is_empty()));
                if b.hand(A) == t.hand(A) + 1 {
                    dst.insert(0);
                } else {
                    assert!(b
                        .g
                        .player(A)
                        .graveyard
                        .iter()
                        .any(|&x| matches!(b.name(x), "Forest" | "Memnite")));
                    dst.insert(1);
                }
            }
            assert_eq!(dst.len(), 2);
        }
        101 => {
            t.attack(&[id, bear]);
            assert_eq!(t.stats(id), (6, 6));
            assert_eq!(t.stats(bear), (4, 2));
        }
        107 => {
            assert_eq!(t.ki(id), 1);
            mana(&mut t, id, 1);
            t.next();
            t.auto(id);
            t.own("Jace's Sentinel");
        }
        112 => {
            let (p, q) = t.stats(id);
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.stats(id), (p + 1, q + 1));
            t.auto(id);
            assert!(t.kw(id, Keyword::FirstStrike));
        }
        116 => {
            assert_eq!(t.deck(A), deck - 3);
            assert_eq!(t.life().0, 2);
            t.cast(SHOCK, one(P(A)));
            let pw = t.own("Liliana's Undead Minion");
            let mut d = t.clone();
            let b = d.foe(BEAR);
            d.act(pw, 1, one(O(b)));
            moved(&d.g, b, Graveyard);
            t.act(pw, 0, free());
            assert_eq!(t.life().1, 39);
        }
        117 => {
            t.cast(BEAR, free());
            assert!(t.board(A, BEAR).into_iter().any(|x| t.ki(x) == 1));
        }
        119 => {
            t.next();
            let foe = t.foe(BEAR);
            t.activate(id, sac(m, O(foe)));
            moved(&t.g, m, Graveyard);
            assert_eq!(t.hit(foe), 1);
            assert!(t.g.must_attack(foe));
        }
        120 => {
            t.activate(id, one(O(bear)));
            assert_eq!(t.stats(bear), (4, 2));
            assert!(t.kw(bear, Keyword::Menace));
            t.attack(&[bear]);
            assert_eq!(t.token(A, "Zombie").len(), 1);
        }
        123 => {
            let h = t.hand(A);
            t.auto(t.own("Mind Stone"));
            assert_eq!(t.hand(A), h);
            assert_eq!(t.deck(A), deck - 1);
        }
        124 => {
            t.attack(&[bear]);
            t.post();
            assert!(t.g.obj(bear).tapped);
            t.aim = O(bear);
            t.cast("Memnite", free());
            assert!(!t.g.obj(bear).tapped);
            assert_eq!(t.token(A, "Clue").len(), 1);
        }
        125 => {
            let z = t.token(A, "Zombie");
            assert_eq!(z.len(), 2);
            t.next();
            t.attack(&[id, z[0], z[1]]);
            assert!(t.kw(id, Keyword::Indestructible));
        }
        127 => {
            t.next();
            t.cast("Murder", one(O(bear)));
            let grave = moved(&t.g, bear, Graveyard);
            t.activate(id, one(O(grave)));
            assert!(t.g.obj(t.own(BEAR)).tapped);
        }
        128 => {
            assert!(!t
                .g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Creature));
            t.phase(B, Step::Main1);
            assert_eq!(t.g.player(B).exile.len(), 1);
        }
        135 => {
            assert!(t.board(B, BEAR).is_empty());
            assert_eq!(t.token(A, "Treasure").len(), 1);
        }
        136 => {
            t.next();
            let b = t.foe(BALOTH);
            t.blocked(id, b);
            t.activate(id, one(O(b)));
            assert!(t.g.obj(b).tapped);
            t.post();
            assert_eq!(t.hit(id), 0);
        }

        141 => {
            assert_eq!(t.ki(id), 4);
            mana(&mut t, id, 1);
            for c in (1..4).rev() {
                t.next();
                assert_eq!(t.ki(id), c);
            }
            t.next();
            moved(&t.g, id, Graveyard);
        }
        154 => {
            t.next();
            t.attack(&[id]);
            let h = t.hand(A);
            t.post();
            assert_eq!(t.hand(A), h + 1);
            assert!(t
                .g
                .player(A)
                .hand
                .iter()
                .any(|&x| cards.contains(&t.name(x))));
        }
        161 => {
            assert!(t.kw(id, Keyword::Hexproof));
            t.next();
            t.attack(&[id]);
            assert!(!t.g.can_block(t.foe(BEAR), id));
            t.post();
            assert!(!t.kw(id, Keyword::Hexproof));
            let a = t.token(A, "Assassin");
            assert_eq!(a.len(), 1);
            assert_eq!(t.stats(a[0]), (3, 1));
        }
        165 => {
            assert_eq!(t.stats(t.own("Elite Vanguard")), (4, 3));
            assert_eq!(t.stats(bear), (2, 2));
        }
        168 => {
            t.next();
            t.attack(&[id, t.own(BALOTH)]);
            assert_eq!(t.ki(id), 1);
            let b = t.foe(BEAR);
            let d = t.deck(A);
            t.activate(
                id,
                Choices {
                    discard: vec![t.card(SHOCK)],
                    ..one(O(b))
                },
            );
            assert!(!t.g.obj(id).tapped);
            moved(&t.g, b, Graveyard);
            assert_eq!(t.deck(A), d - 1);
        }
        174 => {
            let foe = t.foe(BEAR);
            t.cast("Murder", one(O(foe)));
            assert_eq!(t.dice.len(), 1);
            if t.dice[0] < 20 {
                assert_eq!(t.deck(A), deck - 1);
            }
            if t.dice[0] < 10 {
                assert_eq!(t.deck(B), 21);
            }
        }
        194 => {
            assert!(t.g.obj(t.foe("Forest")).tapped);
            assert_eq!(t.deck(A), deck - 1);
        }
        200 => {
            t.phase(B, Step::Main1);
            t.me();
            t.cast("Memnite", free());
            assert_eq!(t.board(A, "Memnite").len(), 2);
        }
        203 => {
            mana(&mut t, id, 1);
            assert_eq!(t.life().0, 40);
        }
        211 => {
            mana(&mut t.clone(), id, 1);
            let d = t.deck(B);
            t.activate(id, one(P(B)));
            assert_eq!(t.deck(B), d - 1);
            assert_eq!(t.ki(id), 1);
        }
        223 => {
            t.auto(id);
            assert_eq!(t.ki(id), 1);
            mana(&mut t, id, 1);
        }
        225 => {
            mana(&mut t, id, 1);
            t.next();
            t.auto(id);
            assert_eq!(t.token(A, "Construct").len(), 1);
            t.next();
            moved(&t.g, id, Graveyard);
            assert_eq!(t.board(A, "Memnite").len(), 2);
        }
        233 => {
            assert!(!t.token(A, "Clue").is_empty());
            let c = t.token(A, "Clue").len();
            t.cast("Murder", one(O(id)));
            assert!(t.token(A, "Clue").len() > c);
        }
        234 => {
            let mut counter = t.clone();
            let s = counter.put_on_stack(counter.card(SHOCK), one(P(B)));
            counter.auto_idx(id, 1);
            assert_eq!(counter.life().1, 40);
            moved(&counter.g, s, Graveyard);
            t.auto(id);
            moved(&t.g, id, Graveyard);
            assert_eq!(t.deck(A), deck - 1);
        }
        237 => {
            let mut plus = t.clone();
            for _ in 0..3 {
                plus.act(id, 0, free());
                mana(&mut plus, id, 1);
                plus.next();
            }
            plus.act(id, 2, free());
            plus.next();
            assert_eq!(plus.g.player(A).pool.total(), 3);
            t.act(id, 1, free());
            assert_eq!(t.token(A, "Squirrel").len(), 1);
        }
        238 => {
            t.cast("Holy Strength", one(O(bear)));
            assert_eq!(t.stats(bear), (3, 4));
            t.attack(&[bear]);
            assert_eq!(t.stats(bear), (4, 5));
        }
        241 => {
            assert!(t.kw(id, Keyword::Indestructible));
            t.next();
            let b = t.foe(BEAR);
            t.blocked(id, b);
            t.post();
            moved(&t.g, b, Graveyard);
            assert!(t.board(B, "Mind Stone").is_empty());
        }
        _ => panic!("unknown {n}"),
    }
}
pub(super) fn check(g: Game, row: &Value, db: &mut CardDb) {
    let i = row["aligned"].as_u64().unwrap();
    if matches!(
        i,
        17 | 23
            | 35
            | 37
            | 49
            | 55
            | 59
            | 62
            | 64
            | 66
            | 67
            | 83
            | 90
            | 97
            | 99
            | 101
            | 112
            | 119
            | 124
            | 125
            | 127
            | 128
            | 135
            | 161
            | 165
            | 168
            | 174
            | 200
            | 233
            | 238
            | 241
    ) {
        let n = row["name"].as_str().unwrap();
        let spec = serde_json::json!({"name":n,"players":[{"battlefield":[n,n],"library":["Island"]},{"battlefield":[n],"library":["Island"]}],"start":{"phase":"main1","turn":4,"active":0}});
        let mut game =
            mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
        if matches!(game.pending(), Decision::Priority { .. }) {
            game.submit(A, Action::Pass).unwrap();
        }
        let Decision::PickCards {
            player: A,
            purpose: mtg_engine::decision::Purpose::LegendKeep,
            options,
            min: 1,
            max: 1,
            ..
        } = game.pending()
        else {
            panic!("legend {:?}", game.pending())
        };
        assert_eq!(options.len(), 2);
        for &x in &options {
            let mut b = game.clone();
            b.submit(A, Action::PickCards { cards: vec![x] }).unwrap();
            assert!(b.battlefield.contains(&x));
            assert_eq!(b.player(A).graveyard.len(), 1);
            assert!(b.player(B).graveyard.is_empty());
        }
    }
    scenario(g, row, db);
    let mut spec = row["fixture"].clone();
    for _ in 0..2 {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"life":40,"hand":["Swamp"],"library":vec!["Forest";24]}));
    }
    let four = mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
    scenario(four, row, db);
}
