//! Independent two- and four-seat activation and visit regressions. The two sorceries
//! below are fixture drivers only, to open or assemble the tested physical card.
use mtg_engine::{
    decision::Purpose, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target, Zone,
};
use std::sync::Arc;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BEAR: &str = "Runeclaw Bear";
const MEM: &str = "Memnite";
const WIND: &str = "Wind Drake";
const DOG: &str = "Isamaru, Hound of Konda";
const OPEN: &str = "Name:Open Probe\nManaCost:0\nTypes:Sorcery\nA:SP$ OpenAttraction | Amount$ 1\n";
const ASSEMBLE: &str =
    "Name:Assemble Probe\nManaCost:0\nTypes:Sorcery\nA:SP$ AssembleContraption | Amount$ 1\n";
const DIE: &str =
    "Name:Die Probe\nManaCost:0\nTypes:Sorcery\nA:SP$ RollDice | Sides$ 6 | Amount$ 1\n";
const SHEET:&str="Name:Test Sheet\nManaCost:no cost\nTypes:Stickers\nK:StickerSheet:Word\nSVar:Word:Kind$ Name | Word$ Ancestral\n";
const SETS: &[(&str, &[(&str, &[u8])])] = &[
    ("Accessories to Murder", &[("UST/167", &[])]),
    ("Applied Aeronautics", &[("UST/168", &[])]),
    ("Arms Depot", &[("UST/169", &[])]),
    ("Auto-Key", &[("UST/170", &[])]),
    (
        "Balloon Stand",
        &[
            ("UNF/200a", &[2, 6]),
            ("UNF/200b", &[3, 6]),
            ("UNF/200c", &[4, 6]),
            ("UNF/200d", &[5, 6]),
        ],
    ),
    ("Bee-Bee Gun", &[("UST/171", &[])]),
    ("Boomflinger", &[("UST/172", &[])]),
    (
        "Bounce Chamber",
        &[
            ("UNF/201a", &[2, 6]),
            ("UNF/201b", &[3, 6]),
            ("UNF/201c", &[4, 6]),
            ("UNF/201d", &[5, 6]),
        ],
    ),
    (
        "Bumper Cars",
        &[
            ("UNF/202a", &[2, 3, 6]),
            ("UNF/202b", &[2, 4, 6]),
            ("UNF/202c", &[2, 5, 6]),
            ("UNF/202d", &[3, 4, 6]),
            ("UNF/202e", &[3, 5, 6]),
            ("UNF/202f", &[4, 5, 6]),
        ],
    ),
    ("Buzz Buggy", &[("UST/173", &[])]),
    (
        "Clown Extruder",
        &[
            ("UNF/204a", &[2, 6]),
            ("UNF/204b", &[3, 6]),
            ("UNF/204c", &[4, 6]),
            ("UNF/204d", &[5, 6]),
        ],
    ),
    (
        "Concession Stand",
        &[
            ("UNF/205a", &[2, 6]),
            ("UNF/205b", &[3, 6]),
            ("UNF/205c", &[4, 6]),
            ("UNF/205d", &[5, 6]),
        ],
    ),
    (
        "Costume Shop",
        &[
            ("UNF/206a", &[2, 3, 6]),
            ("UNF/206b", &[2, 4, 6]),
            ("UNF/206c", &[2, 5, 6]),
            ("UNF/206d", &[3, 4, 6]),
            ("UNF/206e", &[3, 5, 6]),
            ("UNF/206f", &[4, 5, 6]),
        ],
    ),
    ("Deadly Poison Sampler", &[("UST/174", &[])]),
    ("Dictation Quillograph", &[("UST/175", &[])]),
    ("Dispatch Dispensary", &[("UST/176", &[])]),
    ("Division Table", &[("UST/177", &[])]),
    ("Dogsnail Engine", &[("UST/178", &[])]),
    (
        "Drop Tower",
        &[
            ("UNF/209a", &[2, 3, 6]),
            ("UNF/209b", &[2, 4, 6]),
            ("UNF/209c", &[2, 5, 6]),
            ("UNF/209d", &[3, 4, 6]),
            ("UNF/209e", &[3, 5, 6]),
            ("UNF/209f", &[4, 5, 6]),
        ],
    ),
    ("Dual Doomsuits", &[("UST/179", &[])]),
    ("Duplication Device", &[("UST/180", &[])]),
    ("Faerie Aerie", &[("UST/181", &[])]),
    ("Ferris Wheel", &[("UNF/210", &[4, 5, 6])]),
    (
        "Foam Weapons Kiosk",
        &[
            ("UNF/211a", &[2, 6]),
            ("UNF/211b", &[3, 6]),
            ("UNF/211c", &[4, 6]),
            ("UNF/211d", &[5, 6]),
        ],
    ),
    (
        "Fortune Teller",
        &[
            ("UNF/212a", &[2, 3, 6]),
            ("UNF/212b", &[2, 4, 6]),
            ("UNF/212c", &[2, 5, 6]),
            ("UNF/212d", &[3, 4, 6]),
            ("UNF/212e", &[3, 5, 6]),
            ("UNF/212f", &[4, 5, 6]),
        ],
    ),
    (
        "Gallery of Legends",
        &[("UNF/F213a", &[2, 6]), ("UNF/F213b", &[5, 6])],
    ),
    ("Genetic Recombinator", &[("UST/182", &[])]),
    ("Gift Horse", &[("UST/183", &[])]),
    ("Gnomeball Machine", &[("UST/184", &[])]),
    ("Goblin Slingshot", &[("UST/185", &[])]),
    ("Guest List", &[("UST/186", &[])]),
    (
        "Hall of Mirrors",
        &[("UNF/216a", &[2, 6]), ("UNF/216b", &[4, 6])],
    ),
    ("Hard Hat Area", &[("UST/187", &[])]),
    (
        "Haunted House",
        &[("UNF/217a", &[3, 6]), ("UNF/217b", &[4, 6])],
    ),
    ("Head Banger", &[("UST/188", &[])]),
    ("Hypnotic Swirly Disc", &[("UST/189", &[])]),
    ("Inflation Station", &[("UST/190", &[])]),
    (
        "Information Booth",
        &[
            ("UNF/218a", &[2, 6]),
            ("UNF/218b", &[3, 6]),
            ("UNF/218c", &[4, 6]),
            ("UNF/218d", &[5, 6]),
        ],
    ),
    ("Insufferable Syphon", &[("UST/191", &[])]),
    ("Jamming Device", &[("UST/192", &[])]),
    (
        "Kiddie Coaster",
        &[
            ("UNF/219a", &[2, 3, 6]),
            ("UNF/219b", &[2, 4, 6]),
            ("UNF/219c", &[2, 5, 6]),
            ("UNF/219d", &[3, 4, 6]),
            ("UNF/219e", &[3, 5, 6]),
            ("UNF/219f", &[4, 5, 6]),
        ],
    ),
    ("Lackey Recycler", &[("UST/193", &[])]),
    ("Mandatory Friendship Shackles", &[("UST/194", &[])]),
    (
        "Merry-Go-Round",
        &[("UNF/222a", &[2, 6]), ("UNF/222b", &[5, 6])],
    ),
    ("Neural Network", &[("UST/195", &[])]),
    ("Oaken Power Suit", &[("UST/196", &[])]),
    ("Optical Optimizer", &[("UST/197", &[])]),
    ("Pet Project", &[("UST/198", &[])]),
    (
        "Pick-a-Beeble",
        &[
            ("UNF/223a", &[2, 3, 6]),
            ("UNF/223b", &[2, 4, 6]),
            ("UNF/223c", &[2, 5, 6]),
            ("UNF/223d", &[3, 4, 6]),
            ("UNF/223e", &[3, 5, 6]),
            ("UNF/223f", &[4, 5, 6]),
        ],
    ),
    ("Quick-Stick Lick Trick", &[("UST/199", &[])]),
    ("Rapid Prototyper", &[("UST/200", &[])]),
    ("Record Store", &[("UST/201", &[])]),
    ("Refibrillator", &[("UST/202", &[])]),
    (
        "Roller Coaster",
        &[
            ("UNF/225a", &[2, 6]),
            ("UNF/225b", &[3, 6]),
            ("UNF/225c", &[4, 6]),
            ("UNF/225d", &[5, 6]),
        ],
    ),
    ("Sap Sucker", &[("UST/203", &[])]),
    (
        "Spinny Ride",
        &[
            ("UNF/227a", &[2, 3, 6]),
            ("UNF/227b", &[2, 4, 6]),
            ("UNF/227c", &[2, 5, 6]),
            ("UNF/227d", &[3, 4, 6]),
            ("UNF/227e", &[3, 5, 6]),
            ("UNF/227f", &[4, 5, 6]),
        ],
    ),
    (
        "Storybook Ride",
        &[("UNF/229a", &[2, 5, 6]), ("UNF/229b", &[3, 4, 6])],
    ),
    ("Sundering Fork", &[("UST/204", &[])]),
    (
        "Swinging Ship",
        &[("UNF/231a", &[2, 6]), ("UNF/231b", &[4, 6])],
    ),
    ("Targeting Rocket", &[("UST/205", &[])]),
    ("Thud-for-Duds", &[("UST/206", &[])]),
    ("Top-Secret Tunnel", &[("UST/207", &[])]),
    (
        "Trash Bin",
        &[
            ("UNF/232a", &[2, 6]),
            ("UNF/232b", &[3, 6]),
            ("UNF/232c", &[4, 6]),
            ("UNF/232d", &[5, 6]),
        ],
    ),
    ("Tread Mill", &[("UST/208", &[])]),
    (
        "Tunnel of Love",
        &[("UNF/234a", &[2, 6]), ("UNF/234b", &[3, 6])],
    ),
    ("Turbo-Thwacking Auto-Hammer", &[("UST/209", &[])]),
    ("Twiddlestick Charger", &[("UST/210", &[])]),
    ("Widget Contraption", &[("UST/211", &[])]),
];
fn id(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).controller == p && g.obj(c).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn until(g: &mut Game, i: usize, done: impl Fn(&Game) -> bool) {
    for _ in 0..300 {
        if done(g) {
            return;
        }
        let p = g.pending().player().unwrap();
        let answer = match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::ChooseEffect,
                options,
                ..
            } if i == 640 => {
                assert_eq!(options.len(), 2);
                Action::PickOptions { picks: vec![1] }
            }
            Decision::PickOptions {
                purpose: Purpose::TriggerMode,
                options,
                ..
            } if i == 400 => {
                assert_eq!(options.len(), 2);
                Action::PickOptions { picks: vec![1] }
            }
            Decision::NameCard { .. } => Action::NameCard { name: DOG.into() },
            Decision::PickOptions {
                purpose: Purpose::ChooseSprocket,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::PickTargets {
                options, max, min, ..
            } => {
                if i == 44 {
                    assert!(g.pending_targets_ok(&[Target::Object(id(g, B, BEAR))]));
                    let own = Target::Object(id(g, A, BEAR));
                    assert!(!options.contains(&own));
                    assert!(g
                        .clone()
                        .submit(p, Action::PickTargets { targets: vec![own] })
                        .is_err());
                    if g.players.len() == 4 {
                        // The third seat has only one creature in its graveyard.
                        let c = PlayerId(2);
                        assert!(!g.pending_targets_ok(&[Target::Object(id(g, c, BEAR))]));
                        assert!(g.pending_targets_ok(&[Target::Object(id(g, c, MEM))]));
                    }
                }
                let t = if matches!(i, 6 | 16 | 17 | 35 | 38 | 39) {
                    Target::Player(B)
                } else if i == 57 {
                    Target::Object(id(g, B, MEM))
                } else if matches!(i, 44 | 59) {
                    Target::Object(id(g, B, BEAR))
                } else {
                    Target::Object(id(g, A, BEAR))
                };
                let ts = if options.contains(&t) && max > 0 && g.pending_targets_ok(&[t]) {
                    vec![t]
                } else {
                    g.pending_targets_pick(&options, min.max(1))
                        .unwrap_or_default()
                };
                Action::PickTargets { targets: ts }
            }
            Decision::PickCards {
                options,
                purpose: Purpose::ChooseStickerTarget,
                ..
            } => {
                let x = id(g, A, BEAR);
                assert!(options.contains(&x));
                assert!(!options.contains(&id(g, B, BEAR)));
                assert!(!options.contains(&id(g, A, "Forest")));
                Action::PickCards { cards: vec![x] }
            }
            Decision::PickCards {
                options, min, max, ..
            } if max >= 1 && !options.is_empty() && min <= 1 => {
                let choice = if i == 20 { id(g, A, WIND) } else { options[0] };
                Action::PickCards {
                    cards: vec![choice],
                }
            }
            Decision::Arrange { cards, piles, .. } if i == 24 => {
                let mut parts = vec![vec![]; piles.len()];
                *parts.last_mut().unwrap() = cards;
                Action::Arrange { piles: parts }
            }
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        g.submit(p, answer).unwrap();
    }
    panic!("stuck {:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { player: A, .. })
}
/// Bind the selected physical printing without changing any cached definition.
pub fn for_print(db: &mut CardDb, key: &str) -> Result<Arc<mtg_engine::card::CardDef>, String> {
    use super::materials::{Kind, MATERIALS};
    let kind = if key.starts_with("UNF/") {
        Kind::Attraction
    } else {
        Kind::Contraption
    };
    MATERIALS.resolve(db, key, kind)
}
fn state(
    i: usize,
    n: &str,
    db: &mut CardDb,
    key: &str,
    lights: &[u8],
    seats: usize,
) -> (Game, ObjectId) {
    let att = !lights.is_empty();
    let mut g = Game::new(seats, 12);
    super::observe_table(&g);
    let mut tools = CardDb::from_texts([OPEN, ASSEMBLE, SHEET, DIE]);
    if i == 25 {
        let pool = CardDb::from_texts([
            "Name:Isamaru, Hound of Konda\nManaCost:W\nTypes:Legendary Creature Dog\nPT:2/2\n",
        ]);
        g.set_card_library(Arc::new(mtg_engine::db::CardLibrary::new(pool)));
    }
    if i == 12 {
        g.set_sticker_sheets(A, vec![tools.get("Test Sheet").unwrap()]);
    }
    let op = if att { "Open Probe" } else { "Assemble Probe" };
    let spell = g.create_card(A, tools.get(op).unwrap(), Zone::Hand);
    for k in 0..seats {
        let p = PlayerId(k as u8);
        for _ in 0..4 {
            for c in ["Forest", WIND, "Shock", MEM] {
                g.create_card(p, db.get(c).unwrap(), Zone::Library);
            }
        }
        for c in [
            BEAR, WIND, MEM, "Forest", "Island", "Mountain", "Swamp", "Plains",
        ] {
            g.create_card(p, db.get(c).unwrap(), Zone::Battlefield);
        }
        let cards = if (i == 44 && k == 2) || (i == 30 && p == B) {
            [WIND, "Forest"]
        } else {
            [WIND, MEM]
        };
        for c in cards {
            g.create_card(p, db.get(c).unwrap(), Zone::Graveyard);
        }
        g.create_card(p, db.get("Shock").unwrap(), Zone::Hand);
    }
    if i == 18 {
        g.create_card(A, tools.get("Die Probe").unwrap(), Zone::Hand);
    }
    if matches!(i, 17 | 45) {
        // Make the greatest power distinct from both the chosen Bear and
        // the highest power on the opposing side.
        g.create_card(A, db.get("Hill Giant").unwrap(), Zone::Battlefield);
    }
    g.track.turn_first = g.objects.len() as u32;
    let actual = for_print(db, key).unwrap();
    // Use distinct names with real lights and sprockets for subsequent openings
    // and assemblies. Keep the tested printing first after the engine shuffle.
    let deck_size = if att { 10 } else { 15 };
    let mut deck = vec![actual];
    for &(other, prints) in SETS {
        let (helper, other_lights) = prints[0];
        if other != n && other_lights.is_empty() == lights.is_empty() {
            deck.push(for_print(db, helper).unwrap());
            if deck.len() == deck_size {
                break;
            }
        }
    }
    g.rng = (1..1000)
        .map(mtg_engine::rng::Rng::new)
        .find(|r| {
            let mut xs: Vec<_> = (0..deck.len()).collect();
            r.clone().shuffle(&mut xs);
            xs[0] == 0
        })
        .unwrap();
    if att {
        g.set_attraction_deck(A, deck)
    } else {
        g.set_contraption_deck(A, deck)
    }
    g.start_at(3, A, Step::Main2);
    g.submit(A, Action::cast(spell, vec![])).unwrap();
    until(&mut g, i, quiet);
    let source = id(&g, A, n);
    if att {
        assert_eq!(g.attraction_deck_len(A), 9);
        assert_eq!(g.attraction_lights(source), lights);
    } else {
        assert_eq!(g.contraption_deck_len(A), 14);
        assert_eq!(g.contraption_sprocket(source), Some(1));
    }
    if matches!(i, 44 | 66) {
        // Attack on B's turn, leaving a tapped creature for the untap checks.
        let bear = id(&g, B, BEAR);
        until(&mut g, i, |g| {
            matches!(g.pending(), Decision::DeclareAttackers { player: B, .. })
        });
        g.submit(
            B,
            Action::DeclareAttackers {
                attackers: vec![(bear, Target::Player(A))],
            },
        )
        .unwrap();
    }
    until(&mut g, i, |g| {
        g.turn > 3
            && g.active == A
            && if att {
                g.step == Step::Upkeep && quiet(g)
            } else {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::CrankContraptions,
                        ..
                    }
                )
            }
    });
    (g, source)
}
fn alternate_targets(g: &Game, i: usize) {
    let mut alt = g.clone();
    let x = id(g, A, BEAR);
    let y = id(g, B, BEAR);
    until(&mut alt, i, |g| {
        matches!(g.pending(), Decision::PickTargets { .. })
    });
    let targets = if i == 26 {
        vec![Target::Object(x), Target::Object(y)]
    } else {
        vec![Target::Object(y)]
    };
    alt.submit(A, Action::PickTargets { targets }).unwrap();
    if i == 66 {
        assert!(alt.obj(y).tapped);
        until(&mut alt, i, |g| {
            matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::TapOrUntap,
                    ..
                }
            )
        });
        alt.submit(A, Action::PickOptions { picks: vec![1] })
            .unwrap();
    }
    phase(&mut alt, i, Step::Main1);
    match i {
        // Genetic Recombinator can target both creatures.
        26 => {
            assert_eq!(stat(&alt, x), (4, 4));
            assert_eq!(stat(&alt, y), (4, 4));
        }
        // Guest List counts creatures in the targeted controller's graveyard.
        30 => {
            assert_eq!(stat(&alt, x), (2, 2));
            assert_eq!(stat(&alt, y), (1, 1));
        }
        // Twiddlestick Charger can untap an opponent's creature.
        66 => assert!(!alt.obj(y).tapped),
        _ => unreachable!(),
    }
}
pub fn check(i: usize, n: &str, db: &mut CardDb) {
    check_table(i, n, db, 4);
}
pub(crate) fn check_table(i: usize, n: &str, db: &mut CardDb, seats: usize) {
    assert!(matches!(seats, 2 | 4));
    let (name, prints) = SETS[i];
    assert_eq!(name, n);
    for &(key, lights) in prints {
        let (mut g, source) = state(i, n, db, key, lights, seats);
        let att = !lights.is_empty();
        let mut skip = g.clone();
        if att {
            let off = (2..=5).find(|k| !lights.contains(k)).unwrap();
            skip.dev(mtg_engine::DevOp::RigRoll {
                result: i32::from(off),
            })
            .unwrap();
            g.dev(mtg_engine::DevOp::RigRoll {
                result: i32::from(lights[0]),
            })
            .unwrap();
        } else {
            assert_eq!(g.crank_counter(A), 1);
            for k in 1..seats {
                assert_eq!(g.crank_counter(PlayerId(k as u8)), 0);
            }
            assert!(
                matches!(g.pending(), Decision::PickCards{ref options,..}if options==&[source])
            );
            skip.submit(A, Action::PickCards { cards: vec![] }).unwrap();
        }
        let done = |x: &Game| x.step == Step::Main1 && quiet(x);
        if i == 48 {
            // A roll just below the prize threshold must not sacrifice the ride.
            let mut low = g.clone();
            low.dev(mtg_engine::DevOp::RigRoll { result: 5 }).unwrap();
            until(&mut low, i, done);
            assert!(low.is_on_battlefield(source));
            assert_eq!(unit(&low, A, "Treasure").len(), 1);
            assert_eq!(low.junkyard_len(A), 0);
            assert_eq!(low.attraction_deck_len(A), 9);
            g.dev(mtg_engine::DevOp::RigRoll { result: 6 }).unwrap();
        }
        if i == 60 {
            // Also observe a nonlethal hit with the lower die rolled first.
            let mut low = g.clone();
            let x = id(&g, A, BEAR);
            for die in [2, 3] {
                low.dev(mtg_engine::DevOp::RigRoll { result: die }).unwrap();
            }
            low.submit(
                A,
                Action::PickCards {
                    cards: vec![source],
                },
            )
            .unwrap();
            until(&mut low, i, done);
            assert!(low.is_on_battlefield(x));
            assert_eq!(low.card_view(x).damage, 1);
        }
        if matches!(i, 6 | 27 | 32 | 60) {
            for die in [6, 2] {
                g.dev(mtg_engine::DevOp::RigRoll { result: die }).unwrap();
            }
        }
        if !att {
            g.submit(
                A,
                Action::PickCards {
                    cards: vec![source],
                },
            )
            .unwrap();
        }
        if matches!(i, 26 | 30 | 66) {
            alternate_targets(&g, i);
        }
        if i == 64 {
            let mut fight = g.clone();
            let x = id(&fight, A, BEAR);
            let y = id(&fight, B, BEAR);
            until(&mut fight, 640, done);
            assert!(!fight.is_on_battlefield(x) && !fight.is_on_battlefield(y));
            for z in [x, y] {
                assert_eq!(
                    fight.obj(fight.obj(z).moved_to.unwrap()).zone,
                    Zone::Graveyard
                );
            }
        }
        until(&mut skip, i, done);
        until(&mut g, i, done);
        verify(i, &mut g, &skip, source);
    }
}
pub fn audit(db: &mut CardDb) {
    for (i, &(n, _)) in SETS.iter().enumerate() {
        check(i, n, db);
    }
}
use mtg_engine::card::{
    CardType,
    Keyword::{self, *},
};
fn unit(g: &Game, p: PlayerId, sub: &str) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&x| {
            g.obj(x).controller == p
                && g.obj(x).token
                && g.characteristics(x).types.has_subtype(sub)
        })
        .collect()
}
fn stat(g: &Game, x: ObjectId) -> (i32, i32) {
    let v = g.card_view(x);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, x: ObjectId, k: Keyword) -> bool {
    g.card_view(x).keywords.contains(&k)
}
fn bears(g: &Game, i: usize, t: &str, n: usize, p: i32, v: i32, keys: &[Keyword]) {
    let ids = unit(g, A, t);
    assert_eq!(ids.len(), n, "{i} {t}");
    for x in ids {
        assert_eq!(stat(g, x), (p, v));
        for k in keys {
            assert!(kw(g, x, k.clone()));
        }
    }
}
fn attack(g: &mut Game, i: usize, x: ObjectId) {
    until(g, i, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(x, Target::Player(B))],
        },
    )
    .unwrap();
}
fn phase(g: &mut Game, i: usize, s: Step) {
    until(g, i, |g| g.step == s && quiet(g));
}
fn activate(g: &mut Game, i: usize, x: ObjectId) {
    let a = g
        .legal_actions_of_card(A, x)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .unwrap();
    g.submit(A, a).unwrap();
    until(g, i, quiet);
}
fn verify(i: usize, g: &mut Game, b: &Game, s: ObjectId) {
    use Zone::*;
    let x = id(b, A, BEAR);
    let m = id(b, A, MEM);
    let d = id(b, A, WIND);
    let y = id(b, B, BEAR);
    let z = id(b, B, MEM);
    assert_eq!(g.players.len(), b.players.len());
    assert_eq!(stat(b, x), (2, 2));
    assert!(b.is_on_battlefield(s));
    // The additional opponents are real players with legal objects, but none
    // of these selected outcomes should change their zones or life totals.
    for k in 2..g.players.len() {
        let p = PlayerId(k as u8);
        let (now, skipped) = (g.player(p), b.player(p));
        assert_eq!(now.life, skipped.life);
        assert_eq!(now.hand, skipped.hand);
        assert_eq!(now.library, skipped.library);
        assert_eq!(now.graveyard, skipped.graveyard);
        for name in [BEAR, MEM, WIND] {
            let c = id(b, p, name);
            assert_eq!(id(g, p, name), c);
            assert_eq!(stat(g, c), stat(b, c));
            assert_eq!(g.obj(c).tapped, b.obj(c).tapped);
        }
    }
    let enemy = g.player(B).life - b.player(B).life;
    let hand = g.player(A).hand.len();
    let old = b.player(A).hand.len();
    let art = |id| g.characteristics(id).is(CardType::Artifact);
    let has = |id, k| kw(g, id, k);
    let pt = |id| stat(g, id);
    let moved = |id, zone| g.obj(g.obj(id).moved_to.unwrap()).zone == zone;
    let tok = |sub, n, p, t, k: &[Keyword]| bears(g, i, sub, n, p, t, k);
    let alive = |id| g.battlefield.contains(&id);
    let front = |p: PlayerId| {
        g.obj(*g.player(p).library.last().unwrap())
            .card
            .name
            .as_str()
    };
    match i {
        // Accessories to Murder
        0 => assert_eq!(pt(x), (5, 2)),
        // Applied Aeronautics
        1 => assert!(pt(x) == (3, 2) && art(x) && has(x, Flying)),
        // Arms Depot
        2 => assert_eq!(pt(x), (4, 4)),
        // Auto-Key
        3 => {
            assert!(art(x));
            activate(g, i, x);
            assert!(g.obj(x).tapped);
            assert_eq!(g.player(A).life, 23);
        }
        // Balloon Stand
        4 => {
            tok("Balloon", 1, 1, 1, &[Flying]);
            let t = g.turn;
            until(g, i, |g| {
                g.turn > t && g.active == A && g.step == Step::Upkeep && quiet(g)
            });
            g.dev(mtg_engine::DevOp::RigRoll { result: 6 }).unwrap();
            phase(g, 400, Step::Main1);
            assert!(unit(g, A, "Balloon").is_empty() && kw(g, x, Flying));
        }
        // Bee-Bee Gun
        5 => {
            g.submit(
                A,
                Action::Activate {
                    source: x,
                    index: 0,
                    choices: mtg_engine::Choices::targets(vec![vec![Target::Object(y)]]),
                },
            )
            .unwrap();
            until(g, i, quiet);
            assert!(!g.is_on_battlefield(x) && !g.is_on_battlefield(y));
        }
        // Boomflinger
        6 => assert_eq!(enemy, -4),
        // Bounce Chamber
        7 => assert!(moved(z, Hand) && alive(y)),
        // Bumper Cars, Head Banger, Targeting Rocket
        8 | 34 | 59 => {
            let mut skipped = b.clone();
            attack(&mut skipped, i, x);
            until(&mut skipped, i, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { player: B, .. })
            });
            skipped
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .unwrap();
            attack(g, i, x);
            until(g, i, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { player: B, .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            // Targeting Rocket forces the specific blocker. The other two
            // require any legal blocker to block the chosen attacker.
            assert_eq!(
                g.clone()
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(z, x)]
                        }
                    )
                    .is_ok(),
                i != 59
            );
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(y, x)],
                },
            )
            .unwrap();
        }
        // Buzz Buggy
        9 => assert!(pt(x) == (4, 2) && has(x, Trample)),
        // Clown Extruder
        10 => {
            tok("Clown", 1, 1, 1, &[]);
            assert!(art(unit(g, A, "Clown")[0]));
        }
        // Concession Stand
        11 => {
            let c = unit(g, A, "Food")[0];
            activate(g, i, c);
            assert_eq!(g.player(A).life, 23);
        }
        // Costume Shop
        12 => {
            assert!(b.stickers_on(x).is_empty());
            assert_eq!(g.stickers_on(x).len(), 1);
            assert_eq!(g.stickers_on(x)[0].spec.word.as_deref(), Some("Ancestral"));
            assert!(g.seat.sticker_sheets[&A][0][0].used);
        }
        // Deadly Poison Sampler
        13 => {
            attack(g, i, x);
            phase(g, i, Step::Main2);
            assert_eq!(g.player(B).life, b.player(B).life - 2);
            assert_eq!(g.obj(g.obj(y).moved_to.unwrap()).zone, Graveyard);
            assert!(g.is_on_battlefield(x));
        }
        // Dictation Quillograph
        14 => {
            attack(g, i, x);
            phase(g, i, Step::Main2);
            assert_eq!(g.player(A).hand.len(), old);
            assert_eq!(g.player(A).graveyard.len(), b.player(A).graveyard.len() + 1);
            assert_eq!(g.player(A).library.len() + 1, b.player(A).library.len());
        }
        // Dispatch Dispensary
        15 => tok("Rogue", 1, 2, 2, &[Menace]),
        // Division Table
        16 => assert_eq!(enemy, -2),
        // Dogsnail Engine
        17 => assert_eq!(enemy, 3),
        // Drop Tower
        18 => {
            assert!(has(x, Flying));
            let spell = *g
                .player(A)
                .hand
                .iter()
                .find(|&&a| g.obj(a).card.name == "Die Probe")
                .unwrap();
            g.dev(mtg_engine::DevOp::RigRoll { result: 1 }).unwrap();
            g.submit(A, Action::cast(spell, vec![])).unwrap();
            until(g, i, quiet);
            assert!(!kw(g, x, Flying));
        }
        // Dual Doomsuits
        19 => {
            let shock = g.player(A).hand[0];
            g.submit(A, Action::cast(shock, vec![Target::Player(B)]))
                .unwrap();
            until(g, i, quiet);
            assert_eq!(g.player(B).life, 16);
        }
        // Duplication Device
        20 => assert!(art(x) && has(x, Flying) && g.card_view(x).name == WIND),
        // Faerie Aerie
        21 => {
            tok("Spy", 2, 1, 1, &[Flying, Haste]);
            let a = unit(g, A, "Spy")[0];
            attack(g, i, a);
            phase(g, i, Step::Main2);
            assert_eq!(g.player(A).hand.len(), old + 1);
            phase(g, i, Step::End);
            assert!(unit(g, A, "Spy").is_empty());
        }
        // Ferris Wheel
        22 => {
            assert!(g.is_phased_out(x) && !g.is_phased_out(y));
            let t = g.turn;
            until(g, i, |g| {
                g.turn > t && g.active == A && g.step == Step::Upkeep && quiet(g)
            });
            assert!(g.is_phased_out(x));
            g.dev(mtg_engine::DevOp::RigRoll { result: 1 }).unwrap();
            phase(g, i, Step::Main1);
            assert!(!g.is_phased_out(x));
        }
        // Foam Weapons Kiosk
        23 => assert!(pt(x) == (3, 3) && has(x, Vigilance)),
        // Fortune Teller
        24 => {
            let before = &b.player(A).library;
            let after = &g.player(A).library;
            assert_eq!(after.len(), before.len());
            assert_eq!(&after[1..], &before[..before.len() - 1]);
            assert_eq!(after.first(), before.last());
            assert_eq!(front(A), WIND);
        }
        // Gallery of Legends
        25 => {
            assert_eq!(g.player(A).exile.len(), 1);
            tok("Dog", 1, 2, 2, &[Haste]);
            phase(g, i, Step::End);
            assert!(unit(g, A, "Dog").is_empty());
        }
        // Genetic Recombinator
        26 => assert!(pt(x) == (4, 4) && pt(y) == (2, 2)),
        // Gift Horse
        27 => tok("Goblin", 4, 1, 1, &[]),
        // Gnomeball Machine
        28 => tok("Gnome", 2, 1, 1, &[]),
        // Goblin Slingshot
        29 => assert!(pt(x) == (4, 2) && pt(m) == (3, 1) && has(d, Trample) && !has(y, Trample)),
        // Guest List
        30 => assert!(moved(x, Graveyard)),
        // Hall of Mirrors
        31 => {
            for c in [m, d] {
                assert_eq!(g.card_view(c).name, BEAR);
                assert_eq!(pt(c), (2, 2));
            }
            assert_eq!(g.card_view(z).name, MEM);
        }
        // Hard Hat Area, Widget Contraption
        32 | 67 => {
            let count = if i == 32 { 4 } else { 1 };
            assert_eq!(g.contraption_deck_len(A) + count, b.contraption_deck_len(A));
            let assembled: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|c| !b.battlefield.contains(c))
                .collect();
            assert_eq!(assembled.len(), count);
            for c in assembled {
                assert_eq!(g.obj(c).controller, A);
                assert_eq!(g.contraption_sprocket(c), Some(1));
            }
        }
        // Haunted House
        33 => {
            let c = g.obj(b.player(A).graveyard[0]).moved_to.unwrap();
            assert!(has(c, Haste) && alive(c));
            phase(g, i, Step::End);
            assert_eq!(g.obj(g.obj(c).moved_to.unwrap()).zone, Exile);
        }
        // Hypnotic Swirly Disc
        35 => {
            let before = &b.player(B).library;
            assert_eq!(g.player(B).graveyard.len(), b.player(B).graveyard.len() + 3);
            assert_eq!(&g.player(B).library[..], &before[..before.len() - 3]);
            for &card in before.iter().rev().take(3) {
                assert!(moved(card, Graveyard));
            }
        }
        // Inflation Station
        36 => assert_eq!(pt(x), (5, 5)),
        // Information Booth
        37 => assert_eq!(hand, old + 1),
        // Insufferable Syphon
        38 => {
            assert_eq!(g.player(B).hand.len() + 1, b.player(B).hand.len());
            assert_eq!(g.player(B).graveyard.len(), b.player(B).graveyard.len() + 1);
            assert_eq!(
                b.player(B)
                    .hand
                    .iter()
                    .filter(|&&c| !g.player(B).hand.contains(&c) && moved(c, Graveyard))
                    .count(),
                1
            );
        }
        // Jamming Device
        39 => {
            assert!(moved(z, Graveyard));
            assert_eq!(pt(y), (1, 1));
            assert_eq!(pt(id(g, B, WIND)), (1, 1));
            assert_eq!(pt(x), (2, 2));
        }
        // Kiddie Coaster
        40 => assert!(pt(x) == (3, 2) && pt(m) == (2, 1) && pt(y) == (2, 2)),
        // Lackey Recycler
        41 => {
            let top = g.obj(b.player(A).graveyard[0]).moved_to.unwrap();
            assert_eq!(g.obj(top).zone, Gone);
            assert!(moved(b.player(A).graveyard[0], Gone));
            assert!(moved(top, Hand));
            assert_eq!(g.obj(top).card.name, WIND);
            assert_eq!(front(A), MEM);
        }
        // Mandatory Friendship Shackles
        42 => assert_eq!(pt(x), (1, 1)),
        // Merry-Go-Round
        43 => assert!(has(m, Horsemanship) && !g.can_block(y, m)),
        // Neural Network
        44 => {
            assert!(b.obj(y).tapped && !g.obj(y).tapped);
            assert!(g.obj(y).controller == A && has(y, Haste));
            until(g, i, |g| g.active == B && g.step == Step::Upkeep);
            assert_eq!(g.obj(y).controller, B);
            assert!(!kw(g, y, Haste));
        }
        // Oaken Power Suit
        45 => assert_eq!(pt(x), (5, 5)),
        // Optical Optimizer
        46 => {
            assert!(art(x));
            activate(g, i, x);
            assert_eq!(g.player(A).hand.len(), old + 1);
            assert!(g.obj(x).tapped);
        }
        // Pet Project
        47 => {
            let c = g.obj(b.player(B).graveyard[0]).moved_to.unwrap();
            assert!(alive(c) && g.obj(c).controller == A && g.obj(c).owner == B);
        }
        // Pick-a-Beeble
        48 => {
            assert_eq!(unit(g, A, "Treasure").len(), 3);
            assert!(!alive(s));
            assert_eq!(g.junkyard_len(A), 1);
            assert_eq!(g.attraction_deck_len(A), 8);
            let replacements: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&c| {
                    !b.battlefield.contains(&c)
                        && g.characteristics(c).types.has_subtype("Attraction")
                })
                .collect();
            assert_eq!(replacements.len(), 1);
            assert_eq!(g.obj(replacements[0]).controller, A);
        }
        // Quick-Stick Lick Trick
        49 => assert!(pt(x) == (3, 3) && has(x, Lifelink)),
        // Rapid Prototyper
        50 => tok("Construct", 1, 2, 2, &[]),
        // Record Store
        51 => {
            // The two artifacts are Memnite and Record Store. One of the top
            // two cards goes to hand, the other to the bottom, then draw Wind Drake.
            let player = g.player(A);
            assert_eq!(
                (hand, player.library.len()),
                (old + 1, b.player(A).library.len() - 1)
            );
            let selected = g.obj(player.hand[1]).card.name.as_str();
            let bottom = g.obj(player.library[0]).card.name.as_str();
            assert!(matches!(
                (selected, bottom),
                (MEM, "Shock") | ("Shock", MEM)
            ));
            assert_eq!(g.obj(player.hand[2]).card.name, WIND);
            assert_eq!(front(A), "Forest");
        }
        // Refibrillator
        52 => assert_eq!(hand, old + 1),
        // Roller Coaster
        53 => assert!(pt(x) == (4, 2) && pt(m) == (3, 1) && pt(y) == (2, 2)),
        // Sap Sucker
        54 => {
            assert_eq!(g.player(A).pool.counts()[4], 1);
            phase(g, i, Step::Main2);
            assert_eq!(g.player(A).pool.counts()[4], 1);
        }
        // Spinny Ride
        55 => assert!(g.obj(y).tapped && !g.obj(x).tapped),
        // Storybook Ride
        56 => {
            let c = g.player(A).exile[0];
            assert!(!g.legal_actions_of_card(A, c).is_empty());
            phase(g, i, Step::End);
            assert!(g.player(A).exile.is_empty());
        }
        // Sundering Fork
        57 => assert!(moved(z, Graveyard) && alive(m)),
        // Swinging Ship
        58 => {
            attack(g, i, x);
            until(g, i, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(g.turn, b.turn);
            assert!(!g.obj(x).tapped);
        }
        // Thud-for-Duds
        60 => assert!(moved(x, Graveyard)),
        // Top-Secret Tunnel
        61 => assert!(b.can_block(y, x) && !g.can_block(y, x) && g.can_block(y, m)),
        // Trash Bin
        62 => assert_eq!(
            (g.player(A).library.len(), hand, g.player(A).graveyard.len()),
            (
                b.player(A).library.len() - 2,
                old + 1,
                b.player(A).graveyard.len() + 1
            )
        ),
        // Tread Mill
        63 => assert!(art(x) && pt(x) == (3, 4) && has(x, Vigilance)),
        // Tunnel of Love
        64 => {
            assert!(moved(x, Exile) && moved(y, Exile));
            phase(g, i, Step::End);
            assert_ne!(id(g, A, BEAR), x);
            assert_ne!(id(g, B, BEAR), y);
        }
        // Turbo-Thwacking Auto-Hammer
        65 => assert!(has(x, DoubleStrike)),
        // Twiddlestick Charger
        66 => assert!(g.obj(x).tapped),
        _ => unreachable!(),
    }
}
