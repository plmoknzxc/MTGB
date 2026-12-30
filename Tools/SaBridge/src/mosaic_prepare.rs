//! Cast each printed creature, prepare it by its own rule and cast the separate spell copy.
use super::*;
use mtg_engine::{
    card::{CardType, CounterKind, Keyword},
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
fn group(targets: Vec<Target>) -> Choices {
    Choices::targets(vec![targets])
}
fn x(x: u32) -> Choices {
    Choices {
        x,
        ..Choices::default()
    }
}
fn xc(x: u32, target: Target) -> Choices {
    Choices { x, ..one(target) }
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
    yes: bool,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "",
            yes: true,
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
                    Action::yes(self.yes)
                }
                Decision::Arrange {
                    purpose: Purpose::Surveil,
                    cards,
                    ..
                } => Action::Arrange {
                    piles: vec![vec![], cards],
                },
                Decision::PickCards {
                    mut options,
                    purpose,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&id| self.name(id) != self.prefer);
                    let count = match purpose {
                        Purpose::Search | Purpose::Surveil | Purpose::Dig => max,
                        _ => min,
                    };
                    options.truncate(count);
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
        &self.g.obj(id).card.name
    }
    fn life(&self) -> (i32, i32) {
        (self.g.player(A).life, self.g.player(B).life)
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn grave(&self, p: PlayerId) -> usize {
        self.g.player(p).graveyard.len()
    }
    fn deck(&self, p: PlayerId) -> usize {
        self.g.player(p).library.len()
    }
    fn tapped(&self) -> usize {
        self.g
            .permanents_of(A)
            .iter()
            .filter(|&&i| self.g.obj(i).tapped)
            .count()
    }
    fn stats(&self, id: ObjectId) -> (i32, i32) {
        let c = self.g.card_view(id);
        (c.power.unwrap(), c.toughness.unwrap())
    }
    fn kw(&self, id: ObjectId, k: Keyword) -> bool {
        self.g.card_view(id).keywords.contains(&k)
    }
    fn plus(&self, id: ObjectId) -> i32 {
        self.g
            .obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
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
fn library(t: &mut Table, db: &mut CardDb, names: &[&str]) {
    let scripts = names
        .iter()
        .map(|n| db.script_text(n).unwrap())
        .collect::<Vec<_>>();
    let lib =
        mtg_engine::db::CardLibrary::new(CardDb::from_texts(scripts.iter().map(|s| s.as_str())));
    t.g.set_card_library(std::sync::Arc::new(lib));
}
// A frozen reference for the printed main face, prepared spell, power/toughness and entry timing.
const CARDS: &[(&str, &str, (i32, i32), bool)] = &[
    ("Abigale, Poet Laureate", "Heroic Stanza", (2, 3), false),
    ("Adventurous Eater", "Have a Bite", (3, 2), true),
    ("Blazing Firesinger", "Seething Song", (2, 3), true),
    ("Bloodline Recollector", "Ancestral Craving", (2, 2), false),
    ("Blossom-Blessed Angel", "Seed Suture", (2, 4), true),
    ("Campus Composer", "Aqueous Aria", (3, 4), true),
    ("Carnivorous Cultivator", "Enroot", (2, 3), true),
    ("Cheerful Osteomancer", "Raise Dead", (4, 2), true),
    ("Crescendo Conductor", "Boltwave", (2, 2), false),
    ("Defacing Duskmage", "Vandal's Edit", (2, 2), false),
    ("Dirgur Focusmage", "Braingeyser", (1, 4), false),
    ("Diviner of Victory", "Unwind History", (1, 1), true),
    ("Eccentric Pestfinder", "Turn Stones", (5, 5), false),
    ("Eiganjo Dynastorian", "Replenish", (2, 3), false),
    ("Elite Interceptor", "Rejoinder", (1, 2), true),
    ("Emergency Phytomedic", "Seed Suture", (1, 1), true),
    ("Emeritus of Abundance", "Regrowth", (3, 4), true),
    ("Emeritus of Conflict", "Lightning Bolt", (2, 2), false),
    ("Emeritus of Ideation", "Ancestral Recall", (5, 5), true),
    ("Emeritus of Truce", "Swords to Plowshares", (3, 3), false),
    ("Emeritus of Woe", "Demonic Tutor", (5, 4), true),
    ("Encouraging Aviator", "Jump", (2, 3), false),
    ("Fatehold Chronologist", "Peer Review", (1, 2), true),
    ("Galathul Galecaller", "Corvid Squall", (2, 1), false),
    ("Goblin Glasswright", "Craft with Pride", (2, 2), true),
    ("Grave Researcher", "Reanimate", (3, 3), false),
    ("Hallway Heckler", "Vicious Verse", (2, 3), true),
    ("Harmonized Trio", "Brainstorm", (1, 1), false),
    ("Heartwood Crafter", "Soul Tether", (1, 1), true),
    ("Honorbound Page", "Forum's Favor", (3, 3), true),
    ("Infirmary Healer", "Stream of Life", (2, 3), true),
    ("Inspired Skypainter", "Maestro's Gift", (2, 2), false),
    ("Jadzi, Steward of Fate", "Oracle's Gift", (2, 4), true),
    ("Joined Researchers", "Secret Rendezvous", (2, 2), false),
    ("Kirol, History Buff", "Pack a Punch", (2, 3), false),
    ("Konstrari Improviser", "Soul Tether", (2, 2), true),
    ("Landscape Painter", "Vibrant Idea", (2, 1), true),
    ("Leech Collector", "Bloodletting", (2, 2), false),
    ("Lluwen, Exchange Student", "Pest Friend", (3, 4), true),
    ("Lorehold Archivist", "Restore Relic", (3, 2), false),
    ("Maelstrom Artisan", "Rocket Volley", (3, 2), true),
    ("Naktamun Lorespinner", "Wheel of Fortune", (3, 3), false),
    ("Paradox Shaper", "Omit Variables", (1, 3), false),
    ("Pigment Wrangler", "Striking Palette", (4, 4), true),
    ("Pompous Battlemage", "Improvised Act", (1, 1), true),
    ("Prudent Fateseer", "Peer Review", (1, 4), true),
    ("Pyre Rhymer", "Molten Tide", (3, 3), true),
    ("Quill-Blade Laureate", "Twofold Intent", (1, 1), true),
    ("Rootha, Ardent Artisan", "Next Iteration", (2, 3), false),
    ("Sanar, Unfinished Genius", "Wild Idea", (0, 4), true),
    ("Scathing Shadelock", "Venomous Words", (4, 6), false),
    ("Scheming Silvertongue", "Sign in Blood", (1, 3), false),
    ("Semester Foreseer", "Peer Review", (3, 4), true),
    ("Skycoach Conductor", "All Aboard", (2, 3), true),
    ("Spellbook Seeker", "Careful Study", (3, 3), true),
    ("Spiritcall Enthusiast", "Scrollboost", (3, 3), false),
    ("Stensian Sanguinist", "Exsanguinate", (2, 2), false),
    ("Stingerquill Voxmancer", "Vicious Verse", (1, 2), false),
    ("Striding Shotcaller", "Run the Play", (0, 4), false),
    ("Strife Scholar", "Awaken the Ages", (3, 2), true),
    ("Studious First-Year", "Rampant Growth", (1, 1), true),
    ("Tam, Observant Sequencer", "Deep Sight", (4, 3), false),
    ("Theorix Metamage", "Omit Variables", (2, 3), true),
    ("Variable Chaser", "Arc of Fortune", (2, 3), true),
    ("Vastlands Scavenger", "Bind to Life", (4, 4), true),
    ("Vigorbloom Vanguard", "Seed Suture", (2, 2), true),
    ("Void Extrapolator", "Omit Variables", (2, 2), true),
    ("Whiplash Wordsmith", "Vicious Verse", (3, 3), true),
    ("Woodwork Prodigy", "Soul Tether", (3, 3), false),
    ("Yavimaya Bloomsage", "Channel", (2, 2), false),
    (
        "Zimone the Calculating",
        "Simple Subtraction",
        (-1, 4),
        false,
    ),
];

pub(crate) fn check(g: Game, row: &Value, db: &mut CardDb) {
    let name = row["name"].as_str().unwrap();
    let i = CARDS
        .iter()
        .position(|r| r.0 == name)
        .expect("unknown prepare card");
    let (_, back, pt, at_entry) = CARDS[i];
    let mut t = Table::new(g);
    let hand = t.g.player(A).hand[0];
    assert_eq!(t.name(hand), name);
    assert_eq!(t.g.obj(hand).card.faces[0].name, back);
    assert!(t.g.prepared_copies_of(A).is_empty());
    assert!(t
        .legal(hand)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    let spell = t.put_on_stack(hand, Choices::default());
    assert_eq!(t.name(spell), name);
    t.until(|g| g.obj(spell).moved_to.is_some());
    let source = moved(&t.g, spell, Battlefield);
    assert_eq!(t.stats(source), pt);
    assert_eq!(
        t.g.obj(source).ext.prepared,
        at_entry,
        "wrong status as creature enters"
    );
    if i == 19 {
        let mut tie = t.clone();
        tie.aim = P(A);
        tie.settle();
        assert_eq!(tie.token(A, "Inkling").len(), 1);
        assert!(!tie.g.obj(source).ext.prepared);
    }
    t.settle();
    if at_entry {
        assert!(t.g.prepared_copy_of(source).is_some())
    } else {
        enable(&mut t, db, i, source)
    }
    t.me();
    let copy =
        t.g.prepared_copy_of(source)
            .expect("front did not become prepared");
    assert!(t.g.obj(source).ext.prepared);
    assert_eq!(t.g.prepared_copies_of(A), [copy]);
    assert_eq!(t.g.prepared_source(copy), Some(source));
    assert_eq!(t.g.prepared_caster(copy), Some(A));
    assert_eq!(t.g.obj(copy).zone, Exile);
    assert!(t.g.obj(copy).token);
    assert!(!t.g.player(A).exile.contains(&copy));
    assert_eq!(t.name(copy), back);
    if i == 0 {
        let mut bounce = t.clone();
        bounce.cast("Unsummon", one(O(source)));
        moved(&bounce.g, source, Hand);
        assert_eq!(bounce.g.obj(copy).zone, Gone);
        assert!(bounce.g.prepared_source(copy).is_none());
    }
    if matches!(i, 5 | 18 | 59) {
        ward(&t, source, i)
    }
    assert!(
        t.legal(copy)
            .iter()
            .any(|a| matches!(a, Action::Cast { .. })),
        "no legal cast for {back}, {:?} {:?} {:?}",
        t.g.step,
        t.g.active,
        t.legal(copy)
    );
    resolve(&mut t, i, source, copy);
}

fn enable(t: &mut Table, db: &mut CardDb, i: usize, src: ObjectId) {
    if !matches!(i, 19 | 31) {
        assert!(t.g.prepared_copy_of(src).is_none(), "unexpectedly prepared")
    }
    match i {
        0 => t.cast(ROCK, Choices::default()),
        3 => {
            let mut miss = t.clone();
            miss.phase(A, Step::End);
            assert!(!miss.g.obj(src).ext.prepared);
            t.cast("Shrivel", Choices::default());
            assert_eq!(t.grave(B), 3);
            t.phase(A, Step::End);
            assert!(t.g.obj(src).ext.prepared);
            t.next()
        }
        8 => {
            let cards = [
                "Black Lotus",
                "Ancestral Recall",
                "Time Walk",
                "Timetwister",
                "Mox Pearl",
                "Mox Sapphire",
                "Mox Jet",
                "Mox Ruby",
                "Mox Emerald",
            ];
            library(t, db, &cards);
            let before = t.deck(A);
            t.cast("Oracle of the Alpha", Choices::default());
            assert_eq!(t.deck(A), before + 9);
        }
        9 => {
            t.cast("Ancestral Recall", one(P(B)));
            assert_eq!(t.hand(B), 3)
        }
        10 => {
            let before = t.tapped();
            t.cast("Tidings", Choices::default());
            assert_eq!(t.tapped(), before + 4);
            assert_eq!(t.hand(A), 4)
        }
        12 => {
            t.cast("Revitalize", Choices::default());
            assert_eq!(t.life().0, 23);
            t.phase(A, Step::End);
            assert!(t.g.obj(src).ext.prepared);
            t.next()
        }
        13 => {
            let mut miss = t.clone();
            miss.attack(&[miss.own(ROCK)]);
            assert!(!miss.g.obj(src).ext.prepared);
            t.attack(&[t.own(BEAR), t.own(ROCK)]);
            assert!(t.g.obj(src).ext.prepared);
            t.post()
        }
        17 => {
            t.cast(ROCK, Choices::default());
            assert!(!t.g.obj(src).ext.prepared);
            t.cast(ROCK, Choices::default());
            assert_eq!(t.board(A, ROCK).len(), 2)
        }
        19 => {
            let tokens = t.token(B, "Inkling");
            assert_eq!(tokens.len(), 1);
            assert_eq!(t.stats(tokens[0]), (1, 1));
            assert!(t.kw(tokens[0], Keyword::Flying));
        }
        21 | 23 => {
            t.next();
            if i == 23 {
                library(t, db, &["Storm Crow"]);
                t.cast(ROCK, Choices::default())
            }
            t.attack(&[src]);
            assert!(t.g.obj(src).ext.prepared);
            t.post()
        }
        25 => {
            assert_eq!(t.grave(A), 2);
            t.next();
            assert_eq!(t.grave(A), 3);
            t.find(A, DRAKE, Graveyard);
        }
        27 => {
            assert!(!t
                .legal(src)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            t.next();
            let a = t
                .legal(src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            t.run(a);
            for id in [src, t.own(ROCK), t.own(BEAR)] {
                assert!(t.g.obj(id).tapped)
            }
        }
        31 => assert!(t.g.obj(src).ext.prepared),
        33 => {
            assert!(t.hand(B) > t.hand(A));
            t.phase(A, Step::End);
            assert!(t.g.obj(src).ext.prepared);
            t.next()
        }
        34 => {
            let old = t.find(A, DRAKE, Graveyard);
            t.cast("Reclaim", one(O(old)));
            let new = moved(&t.g, old, Library);
            assert_eq!(t.g.player(A).library.last(), Some(&new))
        }
        37 => {
            t.cast("Revitalize", Choices::default());
            assert_eq!(t.life().0, 23)
        }
        39 | 41 | 42 | 50 | 57 | 68 => {
            t.phase(B, Step::Main1);
            assert!(!t.g.obj(src).ext.prepared);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(src).ext.prepared, i != 50);
            t.phase(A, Step::Main1);
        }
        48 => {
            library(
                t,
                db,
                &[
                    "Bone Saw",
                    "Sol Ring",
                    "Darksteel Ingot",
                    "Ornithopter",
                    "Memnite",
                ],
            );
            let a = t
                .legal(src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            t.run(a);
            assert_eq!(t.grave(A), 1);
            assert!(!t
                .legal(src)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        51 => {
            t.cast("Revitalize", Choices::default());
            assert!(!t.g.obj(src).ext.prepared);
            t.post()
        }
        55 => {
            t.cast("Raise the Alarm", Choices::default());
            assert_eq!(t.token(A, "Soldier").len(), 2)
        }
        56 | 58 => {
            let attacker = t.own(BEAR);
            t.aim = O(attacker);
            t.attack(&[attacker]);
            if i == 56 {
                assert!(t.kw(attacker, Keyword::Deathtouch))
            }
            assert!(!t.g.obj(src).ext.prepared);
            t.post();
            assert_eq!(t.life().1, 18);
        }
        61 => t.run(Action::PlayLand {
            card: t.card("Forest"),
            back: false,
        }),
        69 => {
            let mut miss = t.clone();
            miss.aim = O(miss.own(BEAR));
            miss.phase(A, Step::End);
            assert_eq!(miss.plus(miss.own(BEAR)), 1);
            assert!(!miss.g.obj(src).ext.prepared);
            let wurm = t.own("Craw Wurm");
            t.aim = O(wurm);
            t.phase(A, Step::End);
            assert_eq!(t.stats(wurm), (7, 5));
            assert!(t.g.obj(src).ext.prepared);
            t.next()
        }
        70 => {
            let before = t.deck(A);
            t.cast("Thought Scour", one(P(A)));
            assert_eq!(t.deck(A), before - 3);
            assert_eq!(t.grave(A), 3);
        }
        _ => panic!("Missing preparation path {i}"),
    }
}

fn choices(t: &Table, i: usize, source: ObjectId) -> Choices {
    match i {
        0 | 1 | 4 | 14 | 15 | 21 | 29 | 31 | 34 | 47 | 50 | 53 | 65 | 70 => one(O(t.own(BEAR))),
        3 | 18 | 51 => one(P(A)),
        7 | 39 => one(O(t.find(A, BEAR, Graveyard))),
        10 | 30 => xc(2, P(A)),
        11 => one(O(t.foe(BEAR))),
        16 => one(O(t.find(A, SHOCK, Graveyard))),
        17 | 26 | 33 | 57 | 67 => one(P(B)),
        19 => one(O(t.foe(BALOTH))),
        25 => one(O(t.find(B, BALOTH, Graveyard))),
        32 | 48 | 56 => x(2),
        40 => one(O(t.foe("Mana Confluence"))),
        55 => group(vec![O(t.own(BEAR)), O(source)]),
        58 => Choices {
            x: 2,
            ..group(vec![O(t.own(BEAR)), O(t.own(ROCK))])
        },
        _ => Choices::default(),
    }
}
fn resolve(t: &mut Table, i: usize, src: ObjectId, copy: ObjectId) {
    if i == 28 {
        t.next();
        let mut no = t.clone();
        no.cast("Hill Giant", Choices::default());
        no.run(Action::ActivateMana {
            source: src,
            index: 0,
            color: None,
        });
        assert_eq!(no.g.player(A).pool.total(), 1);
        assert!(!no
            .legal(no.card("Sol Ring"))
            .iter()
            .any(|a| matches!(a, Action::Cast { .. })));
        t.cast(BEAR, Choices::default());
        t.run(Action::ActivateMana {
            source: src,
            index: 0,
            color: None,
        });
        assert_eq!(t.g.player(A).pool.total(), 1)
    }
    let ch = choices(t, i, src);
    let (_, back, _, _) = CARDS[i];
    t.prefer = match i {
        6 | 60 => "Forest",
        20 | 49 => SHOCK,
        44 => "Plains",
        _ => "",
    };
    let before = t.clone();
    if matches!(i, 14 | 44 | 63) {
        let mut decline = t.clone();
        decline.yes = false;
        decline.put_on_stack(copy, ch.clone());
        decline.settle();
        if i == 14 {
            assert!(!decline.g.obj(decline.own(BEAR)).tapped);
            assert_eq!(decline.hand(A), before.hand(A) + 1);
        } else {
            assert_eq!(decline.g.player(A).hand, before.g.player(A).hand);
            assert_eq!(decline.g.player(B).hand, before.g.player(B).hand)
        }
    }
    let tapped = t.tapped();
    let stack = t.put_on_stack(copy, ch);
    assert!(t.tapped() > tapped, "prepared copy must pay its mana cost");
    if i == 28 {
        assert_eq!(t.tapped() - tapped, 2);
        assert_eq!(t.g.player(A).pool.total(), 0)
    }
    assert_eq!(t.g.prepared_cast_source(stack), Some(src));
    assert_eq!(t.name(stack), back);
    assert!(t.g.obj(stack).ext.prepared);
    assert!(!t.g.obj(src).ext.prepared);
    assert_eq!(t.g.obj(src).zone, Battlefield);
    assert_eq!(t.g.prepared_copy_of(src), None);
    assert_eq!(t.g.prepared_source(copy), None);
    t.settle();
    assert_eq!(t.g.obj(src).zone, Battlefield);
    assert!(t.g.prepared_cast_source(stack).is_none());
    assert!(t.g.prepared_copy_of(src).is_none());
    assert!(t.g.player(A).graveyard.iter().all(|&id| t.name(id) != back));
    assert!(!t
        .legal(copy)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    effect(&before, t, i, src, copy);
    follow(t, i, src, copy);
}
fn effect(before: &Table, t: &mut Table, i: usize, src: ObjectId, copy: ObjectId) {
    let a = before.hand(A);
    let b = before.hand(B);
    let (us, them) = before.life();
    let yard = before.grave(A);
    let library_size = before.deck(A);
    let bear = || before.own(BEAR);
    let target = || before.foe(BALOTH);
    match i {
        0 | 1 | 4 | 15 | 65 => {
            assert_eq!(t.plus(bear()), 1);
            assert_eq!(t.stats(bear()), (3, 3));
            assert_eq!(t.life(), (us + i32::from(i != 0), them));
            if i == 65 {
                assert!(t.kw(bear(), Keyword::Vigilance));
                assert!(!t.kw(src, Keyword::Vigilance));
            }
        }
        2 => assert_eq!(
            t.g.player(A).pool.count(mtg_engine::mana::Color::R.index()),
            5
        ),
        3 => {
            assert_eq!(t.hand(A), a + 3);
            assert_eq!(t.life(), (us - 3, them))
        }
        5 => {
            let tokens = t.token(A, "Elemental");
            assert_eq!(tokens.len(), 1);
            assert_eq!(t.stats(tokens[0]), (3, 3));
            assert!(t.kw(tokens[0], Keyword::Flying));
        }
        6 => {
            assert_eq!(t.grave(A), yard + 1);
            let land = t.find(A, "Forest", Graveyard);
            t.next();
            t.aim = O(land);
            t.attack(&[src]);
            t.post();
            moved(&t.g, land, Hand);
        }
        7 | 16 => {
            let key = if i == 7 { BEAR } else { SHOCK };
            moved(&t.g, before.find(A, key, Graveyard), Hand);
            assert_eq!(t.hand(A), a + 1)
        }
        8 => assert_eq!(t.life(), (us, them - 3)),
        9 => {
            assert_eq!(t.life(), (us - 2, them - 2));
            assert_eq!(t.hand(A), a + 2)
        }
        10 | 36 => {
            assert_eq!(t.hand(A), a + 2);
            assert_eq!(t.deck(A), library_size - 2)
        }
        11 => {
            moved(&t.g, before.foe(BEAR), Hand);
            assert_eq!(t.grave(A), yard + 1);
            assert_eq!(t.stats(src), (2, 2));
        }
        12 | 38 => {
            let tokens = t.token(A, "Pest");
            assert_eq!(tokens.len(), 1);
            assert_eq!(t.stats(tokens[0]), (1, 1));
        }
        13 => {
            for n in ["Honor of the Pure", "Glorious Anthem"] {
                moved(&t.g, before.find(A, n, Graveyard), Battlefield);
            }
            assert_eq!(t.grave(A), 1);
            assert_eq!(t.stats(src), (4, 5));
        }
        14 => {
            assert!(t.g.obj(bear()).tapped);
            assert_eq!(t.hand(A), a + 1)
        }
        17 => assert_eq!(t.life(), (us, them - 3)),
        18 => assert_eq!(t.hand(A), a + 3),
        19 => {
            moved(&t.g, target(), Exile);
            assert_eq!(t.life(), (us, them + 4));
        }
        20 | 49 => {
            t.card(SHOCK);
            assert_eq!(t.hand(A), a + 1);
            assert_eq!(t.deck(A), library_size - 1)
        }
        21 => assert!(t.kw(bear(), Keyword::Flying)),
        22 | 45 | 52 => {
            let cadet = t.own("Cadet");
            assert!(t.g.obj(cadet).token);
            assert_eq!(t.grave(A), yard + 1);
            assert_eq!(t.deck(A), library_size - 1);
            assert_eq!(t.stats(cadet), if i == 45 { (3, 2) } else { (2, 2) });
            if i == 45 {
                assert_eq!(t.stats(src), (2, 4));
                assert_eq!(t.stats(bear()), (3, 2));
            }
        }
        23 => {
            let birds = t.board(A, "Storm Crow");
            assert_eq!(birds.len(), 2);
            assert!(birds
                .iter()
                .all(|&id| !t.g.obj(id).token && t.stats(id) == (1, 2)))
        }
        24 => {
            assert_eq!(t.token(A, "Treasure").len(), 1)
        }
        25 => {
            let new = moved(&t.g, before.find(B, BALOTH, Graveyard), Battlefield);
            assert_eq!((t.g.obj(new).controller, t.g.obj(new).owner), (A, B));
            assert_eq!(t.life(), (us - 4, them))
        }
        26 | 57 | 67 => {
            assert_eq!(t.life(), (us, them - 1));
            if i == 67 {
                assert!(t.kw(src, Keyword::Haste) && t.kw(src, Keyword::Flying))
            }
        }
        27 => {
            assert_eq!((t.hand(A), t.deck(A)), (a + 1, library_size - 1));
            assert!(t.grave(A) == yard)
        }
        28 | 35 | 68 => {
            let id = t.own("Heartwood Token");
            assert!(t.g.obj(id).token);
            assert!(t.g.characteristics(id).is(CardType::Artifact))
        }
        29 | 47 | 50 => {
            let kw = match i {
                29 => Keyword::Flying,
                47 => Keyword::DoubleStrike,
                _ => Keyword::Deathtouch,
            };
            assert!(t.kw(bear(), kw));
            assert_eq!(t.stats(bear()), if i == 50 { (4, 2) } else { (3, 2) })
        }
        30 => assert_eq!(t.life(), (us + 2, them)),
        31 => {
            let clone = t
                .board(A, BEAR)
                .into_iter()
                .find(|&id| t.g.obj(id).token)
                .unwrap();
            assert_eq!(t.stats(clone), (2, 2));
            assert!(t.kw(clone, Keyword::Haste));
            t.attack(&[clone]);
            t.post();
            assert!(t.g.obj(src).ext.prepared)
        }
        32 => {
            let fractals = t.token(A, "Fractal");
            assert_eq!(fractals.len(), 2);
            assert!(fractals
                .iter()
                .all(|&id| t.stats(id) == (2, 2) && t.plus(id) == 2))
        }
        33 => assert_eq!((t.hand(A), t.hand(B)), (a + 3, b + 3)),
        34 => {
            assert_eq!(t.grave(A), yard + 1);
            t.find(A, DRAKE, Graveyard);
            assert_eq!(t.plus(bear()), 2);
            assert!(t.kw(bear(), Keyword::Trample))
        }
        37 => assert_eq!(t.life(), (us, them - 2)),
        39 => {
            moved(&t.g, before.find(A, BEAR, Graveyard), Exile);
            let token = t.own(BEAR);
            assert!(t.g.obj(token).token);
            assert_eq!(t.stats(token), (2, 2));
        }
        40 => {
            moved(&t.g, before.foe("Mana Confluence"), Graveyard);
            assert_eq!(t.foe("Island"), before.foe("Island"));
        }
        41 | 63 => {
            assert_eq!((t.hand(A), t.hand(B)), (7, 7));
            assert_eq!((t.grave(A), t.grave(B)), (yard + a, before.grave(B) + b));
            assert_eq!(t.deck(A), library_size - 7);
        }
        42 | 62 | 66 => {
            assert_eq!(t.grave(A), yard + 3);
            assert_eq!(t.deck(A), library_size - 3);
            if i == 62 {
                assert_eq!(t.stats(src), (3, 3));
                assert!(t.kw(src, Keyword::Flying))
            }
            if i == 66 {
                assert_eq!(t.stats(src), (3, 3))
            }
        }
        43 => {
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.life().1, them - 4);
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.life().1, them - 6);
        }
        44 => {
            assert_eq!(t.hand(A), a);
            assert_eq!(t.grave(A), yard + 1);
            assert_eq!(t.deck(A), library_size - 1);
            assert_eq!(t.stats(src), (2, 2))
        }
        46 => {
            assert_eq!(t.stats(src), (4, 4));
            let mountain = t
                .board(A, "Mountain")
                .into_iter()
                .find(|&id| !t.g.obj(id).tapped)
                .unwrap();
            t.run(Action::ActivateMana {
                source: mountain,
                index: 0,
                color: None,
            });
            assert_eq!(
                t.g.player(A).pool.count(mtg_engine::mana::Color::R.index()),
                2
            );
        }
        48 => {
            let artifact = t.own("Darksteel Ingot");
            assert!(
                !t.g.obj(artifact).token && t.g.characteristics(artifact).is(CardType::Artifact)
            )
        }
        51 => {
            assert_eq!(t.hand(A), a + 2);
            assert_eq!(t.life(), (us - 2, them))
        }
        53 => {
            let id = t.own(BEAR);
            assert_ne!(id, bear());
            assert_eq!(t.g.obj(id).owner, A);
            assert_eq!(t.stats(id), (2, 2));
        }
        54 => {
            assert_eq!(t.hand(A), a);
            assert_eq!(t.deck(A), library_size - 2);
            assert_eq!(t.grave(A), yard + 2);
        }
        55 => {
            assert_eq!(t.stats(bear()), (4, 4));
            assert_eq!(t.stats(src), (5, 5));
            assert_eq!(t.stats(target()), (4, 4));
        }
        56 => assert_eq!(t.life(), (us + 2, them - 2)),
        58 => {
            for id in [bear(), t.own(ROCK)] {
                assert_eq!(t.plus(id), 1);
                assert!(t.kw(id, Keyword::Flying));
            }
            assert_eq!(t.hand(A), a + 1)
        }
        59 => {
            let spirits = t.token(A, "Spirit");
            assert_eq!(spirits.len(), 2);
            assert!(spirits.iter().all(|&id| t.stats(id) == (2, 2)));
        }
        60 => {
            let before_land = before.board(A, "Forest").len();
            assert_eq!(t.board(A, "Forest").len(), before_land + 1);
            let new = t
                .board(A, "Forest")
                .into_iter()
                .find(|&id| !before.g.battlefield.contains(&id))
                .unwrap();
            assert!(t.g.obj(new).tapped);
        }
        61 => {
            assert_eq!(t.hand(A), a + 1);
            assert_eq!(t.life(), (us + 1, them))
        }
        64 => {
            assert_eq!(t.deck(A), library_size - 7);
            assert_eq!(t.grave(A), yard + 6);
            assert_eq!(t.stats(t.own(BEAR)), (2, 2));
        }
        69 => {
            let action =
                t.g.legal_mana_actions(A, &|id| t.g.obj(id).zone == Command)
                    .into_iter()
                    .next()
                    .expect("channel mana option");
            t.run(action);
            assert_eq!(t.life(), (us - 1, them));
            assert_eq!(t.g.player(A).pool.total(), 1)
        }
        70 => {
            assert_eq!(t.stats(bear()), (-1, 2));
            t.next();
            assert_eq!(t.stats(bear()), (-1, 2))
        }
        _ => panic!("No effect assertion for {i}: {}", before.name(copy)),
    }
}

fn ward(t: &Table, src: ObjectId, i: usize) {
    for pay in [false, true] {
        let mut b = t.clone();
        b.phase(B, Step::Main1);
        let shock = b.find(B, SHOCK, Hand);
        b.yes = pay;
        b.run(Action::cast(shock, vec![O(src)]));
        assert_eq!(b.g.obj(src).damage, if pay { 2 } else { 0 });
        if i == 59 {
            assert_eq!(b.life().1, if pay { 18 } else { 20 })
        } else {
            assert_eq!(
                b.g.permanents_of(B)
                    .iter()
                    .filter(|&&id| b.g.obj(id).tapped)
                    .count(),
                if pay { 3 } else { 1 }
            )
        }
    }
}
fn follow(t: &mut Table, i: usize, src: ObjectId, old: ObjectId) {
    let mut again = false;
    match i {
        12 => {
            let life = t.life().0;
            let pest = t.token(A, "Pest")[0];
            t.cast(SHOCK, one(O(pest)));
            assert_eq!(t.life().0, life + 1);
        }
        16 => {
            t.next();
            t.attack(&[src]);
            assert!(!t.g.obj(src).tapped);
            again = true
        }
        18 => {
            t.next();
            let mut decline = t.clone();
            decline.yes = false;
            decline.attack(&[src]);
            assert_eq!(decline.grave(A), 8);
            assert!(!decline.g.obj(src).ext.prepared);
            t.attack(&[src]);
            assert_eq!(t.grave(A), 0);
            assert_eq!(t.g.player(A).exile.len(), 8);
            again = true
        }
        20 => {
            t.cast("Shrivel", Choices::default());
            assert_eq!(t.grave(B), 2);
            t.phase(A, Step::End);
            again = true
        }
        24 => {
            let token = t.token(A, "Treasure")[0];
            let actions = t.g.legal_mana_actions(A, &|id| id == token);
            assert_eq!(actions.len(), 5);
            t.run(actions[0].clone());
            assert_eq!(t.g.player(A).pool.total(), 1);
            assert!(t.token(A, "Treasure").is_empty())
        }
        26 => {
            t.next();
            let old = (t.hand(A), t.grave(A), t.deck(A));
            let act = t
                .legal(src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            t.run(act);
            assert!(t.g.obj(src).tapped);
            assert_eq!(
                (t.hand(A), t.grave(A), t.deck(A)),
                (old.0, old.1 + 1, old.2 - 1)
            )
        }
        28 | 35 | 68 => {
            let id = t.own("Heartwood Token");
            let mana = t.g.legal_mana_actions(A, &|i| i == id);
            assert_eq!(mana.len(), 2);
            for color in [mtg_engine::mana::Color::R, mtg_engine::mana::Color::G] {
                let mut other = t.clone();
                let act = mana
                    .iter()
                    .find(|a| matches!(a,Action::ActivateMana{color:Some(c),..} if *c==color))
                    .unwrap();
                other.run(act.clone());
                assert_eq!(other.g.player(A).pool.count(color.index()), 1);
            }
            if i == 68 {
                t.next();
                again = true
            }
        }
        31 => again = true,
        37 => {
            t.cast("Revitalize", Choices::default());
            assert!(!t.g.obj(src).ext.prepared)
        }
        38 => {
            let creature = t.find(A, BEAR, Graveyard);
            let action = t
                .legal(src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            t.run(action);
            moved(&t.g, creature, Exile);
            let pet = t.token(A, "Pest")[0];
            let life = t.life().0;
            t.next();
            t.attack(&[pet]);
            assert_eq!(t.life().0, life + 1);
            again = true
        }
        42 => {
            let target = t.find(A, SHOCK, Graveyard);
            t.activate(src, one(O(target)));
            let bottom = moved(&t.g, target, Library);
            assert_eq!(t.g.player(A).library.first(), Some(&bottom));
            t.next();
            again = true
        }
        45 => {
            t.cast("Opt", Choices::default());
            assert_eq!(t.stats(t.own(BEAR)), (3, 2));
            t.next();
            assert_eq!(t.stats(t.own(BEAR)), (2, 2))
        }
        49 => {
            t.next();
            assert!(!t
                .legal(src)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            t.cast("Opt", Choices::default());
            t.activate(src, Choices::default());
            assert_eq!(t.token(A, "Treasure").len(), 1);
        }
        57 => {
            t.next();
            again = true
        }
        67 => {
            t.next();
            assert!(!t.kw(src, Keyword::Haste) && !t.kw(src, Keyword::Flying))
        }
        69 => {
            t.next();
            assert!(t
                .g
                .legal_mana_actions(A, &|id| t.g.obj(id).zone == Command)
                .is_empty());
        }
        70 => {
            let life = t.life().1;
            assert_eq!(t.stats(src), (-1, 4));
            t.attack(&[src]);
            t.post();
            assert_eq!(t.life().1, life - 1)
        }
        _ => {}
    }
    if again {
        let new =
            t.g.prepared_copy_of(src)
                .expect("repeat preparation failed");
        assert_ne!(new, old);
        assert_eq!(t.name(new), CARDS[i].1);
        assert_eq!(t.g.prepared_source(new), Some(src));
        assert_eq!(t.g.prepared_copies_of(A), [new])
    }
}
