//! Wave 226. Install the script/token overrides in the card database before
//! calling audit. No private rules entry points or test-only effects.
use mtg_engine::{
    Action, CardDb, Choices, Decision, Event, Game, ObjectId, PlayerId, Step, Target, Zone,
};
pub const NAMES: [&str; 173] = [
    "Academy at Tolaria West",
    "Agyrem",
    "Akoum",
    "Amy's Home",
    "Antarctic Research Base",
    "Aplan Mortarium",
    "Aretopolis",
    "Asmoranomardicadaistinaculdacar's Kitchen",
    "Astral Arena",
    "Bad Wolf Bay",
    "Bant",
    "Besieged Viking Village",
    "Bicycle Rack",
    "Black Lotus Lounge",
    "Bloodhill Bastion",
    "Bowie Base One",
    "Caught in a Parallel Universe",
    "Celestine Reef",
    "Chaotic Aether",
    "Circus of the Sun",
    "City Hall",
    "City of the Daleks",
    "Cliffside Market",
    "Coal Hill School",
    "Dalek Intensive Care",
    "Edge of Malacol",
    "Eloren Wilds",
    "Elvish Impersonation Contest",
    "Enigma Ridges",
    "Esper",
    "Feeding Grounds",
    "Fields of Summer",
    "Fixed Point in Time",
    "Furnace Layer",
    "Gardens of Tranquil Repose",
    "Gavony",
    "Ghirapur",
    "Ghirapur Grand Prix",
    "Glen Elendra",
    "Glimmervoid Basin",
    "Goldmeadow",
    "Grand Ossuary",
    "Grixis",
    "Grove of the Dreampods",
    "Hedron Fields of Agadeem",
    "Horizon Boughs",
    "Hotel of Fears",
    "Human-Time Lord Meta-Crisis",
    "Immersturm",
    "Interplanar Tunnel",
    "Inys Haen",
    "Isle of Vesuva",
    "Izzet Steam Maze",
    "Jalira's Show",
    "Jund",
    "Kerblam! Warehouse",
    "Kessig",
    "Ketria",
    "Kharasha Foothills",
    "Kilnspire District",
    "Krosa",
    "Lair of the Ashen Idol",
    "Lake Silencio",
    "Lethe Lake",
    "Littjara",
    "Llanowar",
    "Megaflora Jungle",
    "Minamo",
    "Mirrored Depths",
    "Mojave Desert",
    "Mondassian Colony Ship",
    "Morphic Tide",
    "Mount Keralia",
    "Murasa",
    "Mutual Epiphany",
    "Naar Isle",
    "Naktamun",
    "Naya",
    "Nephalia",
    "New Argive",
    "New New York",
    "Norn's Dominion",
    "Norn's Seedcore",
    "North Pole Research Base",
    "Nyx",
    "Omenpath Instability",
    "Onakke Catacomb",
    "Ood Sphere",
    "Orochi Colony",
    "Orzhova",
    "Otaria",
    "Oteclán",
    "P-No Way Out",
    "Paliano",
    "Panopticon",
    "Planewide Disaster",
    "Pompeii",
    "Pools of Becoming",
    "Prahv",
    "Preston's Stage",
    "Prime Minister's Cabinet Room",
    "Pursued by Something",
    "Quicksilver Sea",
    "Raiders' Allegiance",
    "Raven's Run",
    "Reality Shaping",
    "Riptide Island",
    "Sanctum of Serra",
    "Sea of Sand",
    "Selesnya Loft Gardens",
    "Shiv",
    "Shy Town",
    "Singing Towers of Darillium",
    "Sky Deck",
    "Skybreen",
    "Sokenzan",
    "Spatial Merging",
    "Spectrox Mines",
    "Stairs to Infinity",
    "Stensia",
    "Stormcage Containment Facility",
    "Strixhaven",
    "Stronghold Furnace",
    "TARDIS Bay",
    "Takenuma",
    "Talon Gates",
    "Tarnation",
    "Tazeem",
    "Tember City",
    "Temple of Atropos",
    "Ten Wizards Mountain",
    "That's Enough Slices",
    "The Aether Flues",
    "The Bean",
    "The Caldaia",
    "The Cave of Skulls",
    "The Cheetah Planet",
    "The Dark Barony",
    "The Dining Car",
    "The Doctor's Childhood Barn",
    "The Doctor's Tomb",
    "The Drum, Mining Facility",
    "The Eon Fog",
    "The Fertile Lands of Saulvinia",
    "The Food Court",
    "The Fourth Sphere",
    "The Golden City of Orazca",
    "The Great Aerie",
    "The Great Forest",
    "The Hippodrome",
    "The Lux Foundation Library",
    "The Maelstrom",
    "The Matrix of Time",
    "The Moonbase",
    "The Pit",
    "The Pyramid of Mars",
    "The Western Cloud",
    "The Wilds",
    "The Windy City",
    "The Zephyr Maze",
    "Time Distortion",
    "Towashi",
    "Trail of the Mage-Rings",
    "Truga Jungle",
    "Turri Island",
    "Two Streams Facility",
    "UNIT Headquarters",
    "Undercity Reaches",
    "Unleash the Flux",
    "Unyaro",
    "Valor's Reach",
    "Velis Vel",
    "Windriddle Palaces",
];
pub fn audit(db: &mut CardDb) {
    for (i, n) in NAMES.into_iter().enumerate() {
        check(i, n, db);
    }
}

use mtg_engine::seat::planechase::PlanarFace;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn game(db: &mut CardDb, i: usize, n: &str, seats: usize) -> Game {
    let mut g = Game::new(seats, 33);
    super::observe_table(&g);
    assert_eq!(g.players.len(), seats);
    for k in 0..seats as u8 {
        let p = PlayerId(k);
        g.players[k as usize].life = 30 + k as i32;
        for _ in 0..6 {
            for s in ["Forest", "Wind Drake", "Shock", "Memnite"] {
                g.create_card(p, db.get(s).unwrap(), Zone::Library);
            }
        }
        for s in [
            "Runeclaw Bear",
            "Wind Drake",
            "Memnite",
            "Forest",
            "Island",
            "Swamp",
            "Plains",
            "Mountain",
        ] {
            g.create_card(p, db.get(s).unwrap(), Zone::Battlefield);
        }
        for s in ["Forest", "Wind Drake", "Shock", "Memnite"] {
            g.create_card(p, db.get(s).unwrap(), Zone::Hand);
            g.create_card(p, db.get(s).unwrap(), Zone::Graveyard);
        }
    }
    if i == 38 {
        let x = who(&g, A, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).controller = B;
    }
    if i == 28 {
        g.create_card(B, db.get("Forest").unwrap(), Zone::Battlefield);
    }
    if i == 69 {
        for _ in 0..2 {
            g.create_card(A, db.get("Desert").unwrap(), Zone::Battlefield);
        }
    }
    if i == 36 {
        g.create_card(A, db.get("Icy Manipulator").unwrap(), Zone::Graveyard);
    }
    if i == 55 {
        g.create_card(A, db.get("Icy Manipulator").unwrap(), Zone::Battlefield);
    }
    if i == 101 {
        for spell in ["Shock", "Lava Axe"] {
            g.create_card(A, db.get(spell).unwrap(), Zone::Library);
        }
    }
    if i == 163 {
        g.create_card(A, db.get("Forest").unwrap(), Zone::Library);
    }
    if matches!(i, 25 | 65 | 142 | 170) {
        let id = who(&g, A, "Runeclaw Bear");
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    g.track.turn_first = g.objects.len() as u32;
    g.start_at(3, A, Step::Main1);
    let d = db.get(n).unwrap();
    let ph = mtg_engine::seat::planechase::is_phenomenon(&d);
    let mut deck = vec![
        d,
        db.get("Panopticon").unwrap(),
        db.get("Fields of Summer").unwrap(),
        db.get("Goldmeadow").unwrap(),
    ];
    if ph {
        deck.insert(0, db.get("Academy at Tolaria West").unwrap());
    }
    if i == 49 {
        deck.push(db.get("Bant").unwrap());
        deck.push(db.get("Krosa").unwrap());
    }
    // Install via the native shuffle with a reproducible seed for the desired queue.
    let order: Vec<_> = (0..deck.len()).collect();
    g.rng = (1..10000)
        .map(mtg_engine::rng::Rng::new)
        .find(|r| {
            let mut shuffled = order.clone();
            r.clone().shuffle(&mut shuffled);
            shuffled == order
        })
        .unwrap();
    g.set_planechase(vec![deck], true);
    let b = g.clone();
    g.planar_start();
    if !g.pending_triggers.is_empty() {
        g.submit(A, Action::Pass).unwrap();
    }
    clear(&mut g, i);
    if i == 9 {
        // Bad Wolf Bay exiles the creature at combat. Without the chaos
        // roll it must come back at end of turn.
        let bear = who(&g, A, BEAR);
        advance(&mut g, |g| {
            matches!(g.pending(), Decision::PickTargets { .. })
        });
        clear(&mut g, i);
        phase(&mut g, Step::Main2);
        assert_eq!(zone(&g, A, Zone::Exile, BEAR), 1);
        let mut control = g.clone();
        phase(&mut control, Step::End);
        assert_eq!(zone(&control, A, Zone::Exile, BEAR), 0);
        assert_ne!(who(&control, A, BEAR), bear);
    }
    let a = g.clone();
    let events = roll(&mut g, i, if ph { 1 } else { 0 });
    effect(i, n, &b, &a, &mut g, &events);
    g
}
fn clear(g: &mut Game, i: usize) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..120 {
        if g.stack.is_empty()
            && g.cast_window().is_none()
            && matches!(g.pending(),Decision::Priority{player,..}if player==g.active)
        {
            return events;
        }
        let (p, mut a) = mtg_engine::scenario::default_answer(g).unwrap();
        match g.pending() {
            Decision::PickNumber { max, .. } if matches!(i, 58 | 59) && max >= 2 => {
                a = Action::PickNumber { n: 2 }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::ChooseColor,
                ..
            } if matches!(i, 46 | 84) => a = Action::PickOptions { picks: vec![1] },
            Decision::PickTargets {
                options, min, max, ..
            } if max > 0 => {
                if i == 101 {
                    let target = if options.contains(&Target::Player(B)) {
                        Target::Player(B)
                    } else {
                        let id = g
                            .battlefield
                            .iter()
                            .copied()
                            .find(|&id| g.card_view(id).face_down)
                            .unwrap_or_else(|| who(g, A, BEAR));
                        Target::Object(id)
                    };
                    assert!(options.contains(&target));
                    a = Action::PickTargets {
                        targets: vec![target],
                    };
                } else if matches!(i, 87 | 89 | 111 | 153) {
                    let targets = (1..g.players.len() as u8)
                        .map(|seat| {
                            let p = PlayerId(seat);
                            if matches!(i, 89 | 153) {
                                Target::Object(
                                    *g.player(p)
                                        .graveyard
                                        .iter()
                                        .find(|&&id| g.obj(id).card.name == WIND)
                                        .unwrap(),
                                )
                            } else {
                                Target::Object(who(g, p, BEAR))
                            }
                        })
                        .collect::<Vec<_>>();
                    assert_eq!(max, targets.len());
                    assert!(targets.iter().all(|t| options.contains(t)));
                    a = Action::PickTargets { targets };
                } else if i == 58 {
                    a = Action::PickTargets {
                        targets: vec![Target::Object(who(g, B, BEAR))],
                    };
                } else if i == 22 && min == 2 {
                    a = Action::PickTargets {
                        targets: vec![
                            Target::Object(who(g, A, BEAR)),
                            Target::Object(who(g, B, BEAR)),
                        ],
                    };
                } else if i == 123 {
                    a = Action::PickTargets {
                        targets: vec![Target::Object(who(g, B, MEM))],
                    };
                } else if let Some(targets) = g.pending_targets_pick(&options, min.max(1)) {
                    a = Action::PickTargets { targets };
                }
            }
            Decision::PickCards {
                purpose: mtg_engine::decision::Purpose::PlanarTop,
                options,
                min: 1,
                max: 1,
                ..
            } if i == 49 => {
                assert_eq!(options.len(), 5);
                assert_eq!(g.obj(options[4]).card.name, "Krosa");
                a = Action::PickCards {
                    cards: vec![options[4]],
                };
            }
            Decision::PickCards {
                options,
                min: 1,
                max: 2,
                ..
            } if i == 47 && options.len() >= 2 => {
                a = Action::PickCards {
                    cards: options.into_iter().take(2).collect(),
                }
            }
            Decision::PickCards {
                options,
                min: 0,
                max,
                ..
            } if !options.is_empty() && max > 0 => {
                a = Action::PickCards {
                    cards: options.into_iter().take(1).collect(),
                }
            }
            _ => {}
        }
        events.extend(g.submit(p, a).unwrap());
    }
    panic!("stuck {:?}", g.pending())
}
fn roll(g: &mut Game, i: usize, face: u64) -> Vec<Event> {
    let p = g.active;
    let id = g.face_up_planes()[0];
    let action = g
        .legal_actions_of_card(p, id)
        .into_iter()
        .filter(|a| matches!(a, Action::Activate { .. }))
        .last()
        .unwrap();
    g.rng = (1..100)
        .map(mtg_engine::rng::Rng::new)
        .find(|r| r.clone().below(6) == face)
        .unwrap();
    let mut events = g.submit(p, action).unwrap();
    assert_eq!(
        g.planar_view().unwrap().last_roll.unwrap().1,
        if face == 0 || i == 18 && face == 2 {
            PlanarFace::Chaos
        } else {
            PlanarFace::Planeswalk
        }
    );
    events.extend(clear(g, i));
    events
}
use mtg_engine::card::{
    CounterKind::{Named, P1P1},
    Keyword::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const WIND: &str = "Wind Drake";
const MEM: &str = "Memnite";
fn who(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn zone(g: &Game, p: PlayerId, z: Zone, n: &str) -> usize {
    let p = g.player(p);
    (match z {
        Zone::Hand => &p.hand,
        Zone::Graveyard => &p.graveyard,
        Zone::Library => &p.library,
        Zone::Exile => &p.exile,
        _ => panic!(),
    })
    .iter()
    .filter(|&&id| g.obj(id).card.name == n)
    .count()
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..310 {
        if done(g) {
            return;
        }
        let (p, a) = mtg_engine::scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("no phase")
}
fn next_turn(g: &mut Game) -> PlayerId {
    let turn = g.turn;
    advance(g, |g| g.turn != turn);
    g.active
}
fn phase(g: &mut Game, s: Step) {
    advance(g, |g| {
        g.step == s
            && g.stack.is_empty()
            && matches!(g.pending(),Decision::Priority{player,..}if player==g.active)
    });
}
fn cast(g: &mut Game, n: &str, t: Vec<Target>) {
    let h = hand_id(g, n);
    g.submit(A, Action::cast(h, t)).unwrap();
    clear(g, 0);
}
fn hand_id(g: &Game, n: &str) -> ObjectId {
    *g.player(A)
        .hand
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .unwrap()
}
fn nt(g: &Game, p: PlayerId, ty: &str) -> Vec<ObjectId> {
    g.permanents_of(p)
        .into_iter()
        .filter(|&x| g.obj(x).token && g.characteristics(x).types.has_subtype(ty))
        .collect()
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let c = g.card_view(id);
    (c.power.unwrap(), c.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
#[track_caller]
fn unit(g: &Game, p: PlayerId, t: &str, count: usize, pow: i32, tou: i32, keys: &[Keyword]) {
    let ids = nt(g, p, t);
    assert_eq!(ids.len(), count, "{t}");
    for id in ids {
        assert_eq!(pt(g, id), (pow, tou));
        for k in keys {
            assert!(kw(g, id, k.clone()), "{t} {k:?}");
        }
    }
}
fn activate(g: &mut Game, x: ObjectId, at: usize) {
    let a = g
        .legal_actions_of_card(A, x)
        .into_iter()
        .filter(|a| matches!(a, Action::Activate { .. }))
        .nth(at)
        .unwrap();
    g.submit(A, a).unwrap();
    clear(g, 0);
}
fn attack(g: &mut Game, x: ObjectId) {
    advance(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(x, Target::Player(B))],
        },
    )
    .unwrap();
    phase(g, Step::Main2);
}
fn pursued_exile(g: &Game, events: &[Event], target: ObjectId) -> ObjectId {
    let exiled = g.obj(target).moved_to.unwrap();
    assert!(events.iter().any(|e| matches!(e, Event::ZoneChanged {
        from, to, from_zone: Zone::Battlefield, to_zone: Zone::Exile, ..
    } if *from == target && *to == exiled)));
    exiled
}
fn pursued_spell(mut g: Game, spell: &str, damage: i32) {
    let m = who(&g, A, MEM);
    advance(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(m, Target::Player(B))],
        },
    )
    .unwrap();
    advance(&mut g, |g| {
        matches!(g.pending(), Decision::PickCards { .. })
    });
    let target = *g
        .player(A)
        .library
        .iter()
        .rev()
        .take(2)
        .find(|&&id| g.obj(id).card.name == spell)
        .unwrap();
    g.submit(
        A,
        Action::PickCards {
            cards: vec![target],
        },
    )
    .unwrap();
    clear(&mut g, 101);
    let face_down = g.obj(target).moved_to.unwrap();
    assert!(g.is_on_battlefield(face_down) && g.card_view(face_down).face_down);
    let before = g.player(B).life;
    let grave = zone(&g, A, Zone::Graveyard, spell);
    let events = roll(&mut g, 101, 0);
    let exiled = pursued_exile(&g, &events, face_down);
    let cast = g.obj(exiled).moved_to.unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::SpellCast { player: A, card, .. } if *card == cast)));
    // First planar roll and the spell from exile are both free.
    assert!(g.battlefield.iter().all(|&id| id == m || !g.obj(id).tapped));
    assert_eq!(g.player(B).life, before - damage);
    assert_eq!(zone(&g, A, Zone::Exile, spell), 0);
    assert_eq!(zone(&g, A, Zone::Graveyard, spell), grave + 1);
}
fn effect(i: usize, n: &str, b: &Game, a: &Game, g: &mut Game, events: &[Event]) {
    use Zone::*;
    let x = if i == 38 {
        b.battlefield[0]
    } else {
        who(b, A, BEAR)
    };
    let y = who(b, B, BEAR);
    let d = who(b, A, WIND);
    let m = who(b, A, MEM);
    let plane = a.face_up_planes()[0];
    let v = g.planar_view().unwrap();
    assert!(v.journey.iter().any(|s| s == n));
    let seats = (0..g.players.len() as u8).map(PlayerId).collect::<Vec<_>>();
    let foes = &seats[1..];
    let ha = |p| g.player(p).hand.len();
    let h = ha(A);
    let old = a.player(A).hand.len();
    let life = g.player(A).life;
    let gain = life - a.player(A).life;
    let cnt = |id, c| g.obj(id).counters.get(&c).copied().unwrap_or_default();
    let ck = |id, c: &str| cnt(id, Named(c.to_owned()));
    let plus = |id| cnt(id, P1P1);
    let inplay = |id| g.battlefield.contains(&id);
    let hand = |c| zone(g, A, Hand, c);
    let back = |id, z| g.obj(g.obj(id).moved_to.unwrap()).zone == z;
    let has = |id, k| kw(g, id, k);
    let stat = |id| pt(g, id);
    let token = |ty, count, p, t, keys: &[Keyword]| unit(g, A, ty, count, p, t, keys);
    let tokens = |ty| nt(g, A, ty).len();
    let new = |name: &str| {
        *g.battlefield
            .iter()
            .find(|&&z| {
                !a.battlefield.contains(&z)
                    && g.obj(z).controller == A
                    && g.obj(z).card.name == name
            })
            .unwrap()
    };
    match i {
        // Academy at Tolaria West
        0 => {
            assert_eq!(h, 0);
            assert_eq!(g.player(A).graveyard.len(), 8);
            phase(g, Step::End);
            assert_eq!(g.player(A).hand.len(), 7);
        }
        // Akoum
        2 => assert!(back(x, Graveyard) && inplay(y)),
        // Amy's Home
        3 => {
            assert_eq!((g.player(A).exile.len(), h), (1, 3));
            let id = a.player(A).exile[0];
            assert_eq!(g.obj(id).card.name, WIND);
            assert_eq!(a.obj(id).counters.values().sum::<i32>(), 3);
            assert!(matches!(g.obj(id).counters.values().sum::<i32>(), 2 | 4));
        }
        // Antarctic Research Base
        4 => {
            assert_eq!(tokens("Clue"), 1);
            assert_eq!(plus(x), 2);
            assert!(g.characteristics(x).types.has_subtype("Plant"));
        }
        // Aplan Mortarium
        5 => token("Angel", 2, 2, 2, &[FirstStrike, Vigilance]),
        // Aretopolis
        6 => {
            assert_eq!((life, ck(plane, "SCROLL")), (31, 2));
            assert_eq!(h, old + 2);
        }
        // Asmoranomardicadaistinaculdacar's Kitchen
        7 => {
            assert_eq!(tokens("Food"), 1);
            assert!(back(x, Graveyard));
            assert_eq!(h, old + 1);
        }
        // Astral Arena
        8 => {
            for &p in &seats {
                assert_eq!(g.player(p).graveyard.len(), 7);
                assert_eq!(g.permanents_of(p).len(), 5);
            }
        }
        // Bad Wolf Bay
        9 => {
            assert_eq!(v.journey.last().unwrap(), "Panopticon");
            phase(g, Step::End);
            assert_eq!(zone(g, A, Exile, BEAR), 1);
            assert!(g
                .permanents_of(A)
                .iter()
                .all(|&id| g.obj(id).card.name != BEAR));
        }
        // Bant
        10 => assert!(has(x, Exalted) && has(x, Indestructible) && ck(x, "DIVINITY") == 1),
        // Black Lotus Lounge
        13 => {
            assert_eq!(h, old + 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&z| g.obj(z).card.name == "Black Lotus" && g.obj(z).token));
        }
        // Bloodhill Bastion, Immersturm
        14 | 48 => {
            assert!(!inplay(x));
            assert_ne!(x, new(BEAR));
            if i == 48 {
                assert_eq!(gain, -2);
            }
        }
        // Bowie Base One
        15 => assert!(has(x, Landwalk("Island".into())) && !g.can_block(y, x)),
        // Caught in a Parallel Universe
        16 => {
            for &p in &seats {
                unit(g, p, "Bear", 1, 2, 2, &[Menace]);
            }
        }
        // Celestine Reef
        17 => assert!(!g.attack_candidates().contains(&x) && g.attack_candidates().contains(&d)),
        // Chaotic Aether, Fixed Point in Time
        18 | 32 => {
            let c = v.chaos_count;
            roll(g, i, if i == 18 { 2 } else { 1 });
            assert_eq!(g.planar_view().unwrap().chaos_count, c + 1);
            assert_eq!(g.player(A).hand.len(), h + 1);
        }
        // Circus of the Sun
        19 => {
            token("Performer", 2, 1, 1, &[Flying, Haste]);
            assert!(has(x, Flying));
        }
        // City Hall
        20 => {
            assert_eq!(g.monarch(), Some(A));
            for &p in &seats {
                let ids = nt(g, p, "Treasure");
                assert_eq!(ids.len(), 2);
                assert!(ids.iter().all(|&z| g.obj(z).tapped));
            }
        }
        // City of the Daleks
        21 => {
            token("Dalek", foes.len(), 3, 3, &[Menace, Haste]);
            phase(g, Step::End);
            assert!(nt(g, A, "Dalek").is_empty());
        }
        // Coal Hill School
        23 => assert_eq!(hand(MEM), 2),
        // Dalek Intensive Care
        24 => {
            assert!(back(x, Exile) && back(y, Graveyard));
            token("Dalek", 1, 3, 3, &[Menace]);
        }
        // Edge of Malacol, Llanowar, The Eon Fog, Valor's Reach
        25 | 65 | 142 | 170 => assert!(a.obj(x).tapped && !g.obj(x).tapped),
        // Eloren Wilds
        26 => {
            let card = hand_id(g, WIND);
            assert!(a.check_action(A, &Action::cast(card, vec![])).is_ok());
            assert!(g.check_action(A, &Action::cast(card, vec![])).is_err());
        }
        // Elvish Impersonation Contest
        27 => {
            token("Elf", 1, 6, 6, &[]);
            assert_eq!(tokens("Treasure"), 1);
        }
        // Enigma Ridges
        28 => {
            new("Forest");
            assert_eq!((h, g.player(A).library.len()), (old, 22));
            assert_eq!(a.player(B).hand.len(), 4);
            assert_eq!(a.player(A).hand.len(), 5);
        }
        // Esper
        29 => {
            for id in [d, m] {
                for k in [Vigilance, Menace, Lifelink] {
                    assert!(has(id, k));
                }
            }
            assert!(!has(x, Vigilance));
        }
        // Feeding Grounds
        30 => assert_eq!(plus(x), 2),
        // Fields of Summer
        31 => assert_eq!(gain, 10),
        // Furnace Layer
        33 => {
            assert!(back(x, Graveyard));
            assert_eq!(
                seats
                    .iter()
                    .filter(|&&p| a.player(p).life == b.player(p).life - 3
                        && a.player(p).hand.len() == 3)
                    .count(),
                1
            );
        }
        // Gardens of Tranquil Repose
        34 => token("Dalek", 1, 3, 3, &[Menace]),
        // Gavony
        35 => assert!(has(x, Vigilance) && has(x, Indestructible) && !has(y, Indestructible)),
        // Ghirapur
        36 => assert_eq!(hand("Icy Manipulator"), 1),
        // Ghirapur Grand Prix
        37 => {
            for &p in &seats {
                assert_eq!(g.speed(p), 1);
            }
            roll(g, i, 1);
            for &p in &seats {
                assert_eq!(nt(g, p, "Treasure").len(), 3);
            }
        }
        // Glimmervoid Basin
        39 => {
            assert_eq!(tokens("Bear"), 0);
            for &p in foes {
                unit(g, p, "Bear", 1, 2, 2, &[]);
            }
            cast(g, "Shock", vec![Target::Player(B)]);
            for &p in &seats {
                assert_eq!(g.player(p).life, b.player(p).life - 2);
            }
        }
        // Goldmeadow
        40 => token("Goat", 1, 0, 1, &[]),
        // Grand Ossuary
        41 => {
            for &p in &seats {
                assert_eq!(g.player(p).exile.len(), 3);
                unit(g, p, "Saproling", 5, 1, 1, &[]);
            }
        }
        // Grixis, Grove of the Dreampods, The Pyramid of Mars
        42 | 43 | 155 => {
            assert_eq!(zone(g, A, Graveyard, WIND), 0);
            assert_eq!(stat(new(WIND)), (2, 2));
        }
        // Hedron Fields of Agadeem
        44 => token("Eldrazi", 1, 7, 7, &[]),
        // Horizon Boughs
        45 => assert!(g.obj(new("Forest")).tapped),
        // Hotel of Fears
        46 => assert!(plus(x) == 1 && back(d, Graveyard) && inplay(x)),
        // Human-Time Lord Meta-Crisis
        47 => {
            for &p in &seats {
                unit(g, p, "Bear", 1, 4, 4, &[]);
            }
        }
        // Interplanar Tunnel
        49 => {
            assert_eq!(v.journey.last().unwrap(), "Krosa");
            assert_eq!((stat(x), stat(y)), ((4, 4), (4, 4)));
        }
        // Inys Haen, Nephalia
        50 | 78 => {
            assert_eq!(h, old + 1);
            assert_eq!(g.player(A).graveyard.len() + 1, a.player(A).graveyard.len());
        }
        // Isle of Vesuva
        51 => {
            for &p in &seats {
                assert!(back(who(b, p, BEAR), Graveyard));
                assert!(inplay(who(b, p, WIND)));
            }
        }
        // Izzet Steam Maze
        52 => {
            let before = g.player(B).life;
            cast(g, "Shock", vec![Target::Player(B)]);
            assert_eq!(g.player(B).life, before - 2);
            assert_eq!(g.player(A).life, life - 2);
        }
        // Jalira's Show
        53 => {
            assert!(!inplay(d) && !inplay(x));
            new(WIND);
        }
        // Jund
        54 => token("Goblin", 2, 1, 1, &[]),
        // Kessig
        56 => assert!(
            stat(x) == (4, 4)
                && has(x, Trample)
                && g.characteristics(x).types.has_subtype("Werewolf")
        ),
        // Ketria
        57 => {
            assert!(has(x, Vigilance));
            new(MEM);
        }
        // Kilnspire District
        59 => assert!(ck(plane, "CHARGE") == 1 && gain == -2 && a.player(A).pool.counts()[3] == 1),
        // Krosa
        60 => {
            assert_eq!(stat(y), (4, 4));
            assert_eq!(g.player(A).pool.counts(), [1, 1, 1, 1, 1, 0]);
        }
        // Lair of the Ashen Idol
        61 => token("Zombie", 1, 2, 2, &[]),
        // Lake Silencio
        62 => assert!(back(y, Exile) && inplay(x)),
        // Lethe Lake
        63 => assert_eq!(
            (g.player(A).library.len(), g.player(A).graveyard.len()),
            (14, 14)
        ),
        // Littjara
        64 => {
            token("Shapeshifter", 1, 3, 3, &[Changeling]);
            assert_eq!(plus(m), 1);
        }
        // Megaflora Jungle
        66 => {
            token("Insect", 1, 3, 3, &[Flying]);
            assert_eq!(stat(x), (4, 4));
        }
        // Minamo
        67 => {
            for &p in &seats {
                assert_eq!(zone(g, p, Hand, WIND), 2);
            }
        }
        // Mirrored Depths, Quicksilver Sea
        68 | 102 => {
            new(MEM);
            assert_eq!(g.player(A).library.len(), 23);
        }
        // Mojave Desert
        69 => {
            for &p in &seats {
                assert_eq!(g.permanents_of(p).len(), 9 + 4 * usize::from(p == A));
                assert!(g.permanents_of(p).into_iter().any(|z| g.obj(z).tapped));
            }
            token("Snake", 2, 1, 1, &[Deathtouch]);
        }
        // Mondassian Colony Ship
        70 => assert!(
            g.card_view(x).face_down
                && stat(x) == (2, 2)
                && g.characteristics(x).types.has_subtype("Cyberman")
        ),
        // Morphic Tide
        71 => {
            for &p in &seats {
                assert!(b.permanents_of(p).iter().all(|&id| !inplay(id)));
                assert!(!g.permanents_of(p).is_empty());
            }
        }
        // Murasa
        73 => {
            let land = who(g, A, "Forest");
            assert_eq!(stat(land), (4, 4));
        }
        // Mutual Epiphany
        74 => {
            for &p in &seats {
                assert_eq!(ha(p), 8 + usize::from(p == A));
            }
        }
        // Naar Isle
        75 => assert_eq!(gain, -3),
        // Naktamun
        76 => assert_eq!(
            (h, g.player(A).library.len(), g.player(A).graveyard.len()),
            (old, 23, 5)
        ),
        // Naya
        77 => assert_eq!(stat(x), (7, 7)),
        // New Argive
        79 => assert_eq!(hand(MEM), 2),
        // New New York
        80 => {
            assert_eq!(tokens("Treasure"), 1);
            token("Alien", 1, 2, 2, &[]);
        }
        // Norn's Dominion
        81 => {
            assert_eq!(ck(x, "FATE"), 1);
            roll(g, i, 1);
            assert!(g.is_on_battlefield(x) && !g.is_on_battlefield(d));
        }
        // Norn's Seedcore
        82 => {
            assert_eq!(g.face_up_planes().len(), 3);
            assert_eq!(h, 6);
        }
        // North Pole Research Base
        83 => {
            token("Alien", 1, 2, 2, &[]);
            assert!(g.obj(y).tapped && ck(y, "STUN") == 1);
        }
        // Omenpath Instability
        85 => {
            for &p in &seats {
                for ty in ["Entropy", "Omenpath"] {
                    assert!(g
                        .permanents_of(p)
                        .iter()
                        .any(|&id| g.obj(id).token && g.obj(id).card.name == ty));
                }
            }
        }
        // Onakke Catacomb
        86 => assert!(stat(x) == (3, 2) && has(x, FirstStrike) && has(y, Deathtouch)),
        // Ood Sphere
        87 => {
            assert!(!g.must_attack(x));
            for &p in foes {
                assert!(g.must_attack(who(g, p, BEAR)));
                assert!(!g.must_attack(who(g, p, WIND)));
            }
        }
        // Orochi Colony
        88 => assert!(!g.can_block(y, x) && g.can_block(y, m)),
        // Orzhova
        89 => {
            assert_eq!(zone(g, A, Graveyard, WIND), 1);
            for &p in foes {
                assert_eq!(zone(g, p, Exile, WIND), 1);
                assert_eq!(zone(g, p, Graveyard, WIND), 0);
                assert_eq!(zone(g, p, Graveyard, MEM), 1);
            }
        }
        // Otaria
        90 => assert_eq!(next_turn(g), A),
        // P-No Way Out
        92 => assert!(
            ck(plane, "DREAD") == 2
                && g.player(A).graveyard.len() == 5
                && g.battlefield.len() == b.battlefield.len() + 1
        ),
        // Paliano
        93 => token("Assassin", 1, 1, 1, &[Deathtouch, Haste]),
        // Panopticon
        94 => assert_eq!((old, h), (5, 6)),
        // Planewide Disaster
        95 => {
            for &p in &seats {
                assert_eq!(g.permanents_of(p).len(), 5);
                assert_eq!(g.player(p).graveyard.len(), 7);
            }
        }
        // Pompeii
        96 => {
            for &p in &seats {
                assert_eq!(g.player(p).life, b.player(p).life - 1);
                assert!(!inplay(who(b, p, MEM)));
            }
        }
        // Pools of Becoming
        97 => {
            assert_eq!(gain, 10);
            assert_eq!(h, old + 1);
            token("Goat", 1, 0, 1, &[]);
        }
        // Prahv
        98 => assert_eq!(gain, old as i32),
        // Prime Minister's Cabinet Room
        100 => assert!(back(y, Exile) && inplay(x)),
        // Pursued by Something
        101 => {
            let exiled = pursued_exile(g, events, x);
            assert_eq!(zone(g, A, Exile, BEAR), 0);
            let returned = new(BEAR);
            assert!(events.iter().any(|e| matches!(e, Event::ZoneChanged {
                from, to, from_zone: Exile, to_zone: Battlefield, ..
            } if *from == exiled && *to == returned)));
            pursued_spell(a.clone(), "Shock", 2);
            pursued_spell(a.clone(), "Lava Axe", 5);
        }
        // Raven's Run
        104 => {
            assert!(stat(x) == (1, 1) && has(x, Wither) && back(d, Graveyard) && back(m, Graveyard))
        }
        // Reality Shaping
        105 => {
            for &p in &seats {
                assert_eq!(g.permanents_of(p).len(), 9);
                assert_eq!(zone(g, p, Hand, "Forest"), 0);
            }
        }
        // Riptide Island
        106 => token("Sliver", 2, 3, 3, &[Haste]),
        // Sanctum of Serra
        107 => assert_eq!(life, 20),
        // Sea of Sand
        108 => {
            assert!(back(x, Library));
            assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, BEAR);
        }
        // Shiv
        110 => token("Dragon", 1, 5, 5, &[Flying]),
        // Shy Town
        111 => {
            assert_eq!(ck(x, "SHY"), 0);
            for &p in foes {
                let target = who(g, p, BEAR);
                assert_eq!(ck(target, "SHY"), 2);
                assert!(g.characteristics(target).types.has_subtype("Coward"));
            }
        }
        // Sky Deck
        113 => {
            assert_eq!(ck(x, "GLASS"), 2);
            roll(g, i, 1);
            assert!(!g.is_on_battlefield(x));
        }
        // Skybreen
        114 => assert_eq!(gain, -(old as i32)),
        // Sokenzan
        115 => assert!(stat(x) == (3, 3) && has(x, Haste) && has(y, Haste)),
        // Spatial Merging
        116 => {
            assert_eq!(g.face_up_planes().len(), 2);
            assert_eq!(&v.journey[2..], ["Panopticon", "Fields of Summer"]);
        }
        // Spectrox Mines
        117 => {
            assert_eq!((tokens("Treasure"), tokens("Food"), life), (1, 1, 27));
            token("Rogue", 1, 2, 2, &[]);
        }
        // Stairs to Infinity
        118 => {
            assert_eq!(g.hand_size_limit(A), None);
            assert_eq!(h, old + 1);
        }
        // Stormcage Containment Facility
        120 => assert!(g.cant_block(y)),
        // Strixhaven
        121 => assert_eq!(hand("Shock"), 2),
        // Stronghold Furnace
        122 => assert_eq!(gain, -2),
        // Takenuma
        124 => assert!(back(x, Hand) && h == old + 2),
        // Tarnation
        126 => assert_eq!(gain, -1),
        // Tazeem
        127 => assert_eq!(h, old + 5),
        // Tember City, Unleash the Flux
        128 | 168 => {
            for p in if i == 128 { foes } else { &seats } {
                assert!(back(who(b, *p, BEAR), Graveyard));
            }
        }
        // Temple of Atropos, Time Distortion
        129 | 160 => {
            assert_eq!(v.journey.last().unwrap(), "Panopticon");
            assert_eq!(h, old + 1);
            // With two players the next seat is identical in either
            // direction. Four players distinguish the reversed order.
            for &expected in seats.iter().rev() {
                assert_eq!(next_turn(g), expected);
            }
        }
        // Ten Wizards Mountain
        130 => assert!(has(x, Flying) && plus(x) == 1 && !has(y, Flying)),
        // That's Enough Slices
        131 => {
            for &p in &seats {
                assert_eq!(nt(g, p, "Food").len(), 1 + usize::from(p == A));
            }
            activate(g, nt(g, A, "Food")[0], 0);
            assert_eq!(g.player(A).life, life + 6);
        }
        // The Aether Flues
        132 => {
            assert_eq!(hand(WIND), 0);
            new(WIND);
        }
        // The Bean
        133 => {
            assert_eq!(tokens("Bear"), 2);
            assert_eq!(tokens("Reflection"), 2);
        }
        // The Caldaia
        134 => assert_eq!(hand(WIND), 2),
        // The Cave of Skulls
        135 => token("Warrior", 2, 1, 1, &[]),
        // The Cheetah Planet
        136 => assert!(
            plus(x) == 2 && has(x, Provoke) && g.characteristics(x).types.has_subtype("Cat")
        ),
        // The Dark Barony
        137 => {
            for &p in foes {
                assert_eq!((ha(p), g.player(p).life), (3, b.player(p).life - 1));
            }
        }
        // The Dining Car
        138 => {
            for &p in &seats {
                assert_eq!(nt(g, p, "Food").len(), 1);
            }
        }
        // The Doctor's Childhood Barn
        139 => {
            for &p in foes {
                assert_eq!(g.obj(who(b, p, BEAR)).zone, PhasedOut);
            }
            roll(g, i, 1);
            for &p in foes {
                assert!(g.is_on_battlefield(who(b, p, BEAR)));
            }
        }
        // The Doctor's Tomb
        140 => {
            cast(g, "Shock", vec![Target::Object(x)]);
            assert_eq!(zone(g, A, Exile, BEAR), 1);
            assert_eq!(g.player(A).life, life - 2);
        }
        // The Drum, Mining Facility
        141 => {
            assert_eq!((g.turn, g.active), (b.turn + 1, B));
            assert_eq!(stat(x), (2, 2));
            assert!(!has(x, Haste));
        }
        // The Fertile Lands of Saulvinia
        143 => assert_eq!(h, old + 1),
        // The Food Court
        144 => assert_eq!(g.monarch(), Some(A)),
        // The Fourth Sphere
        145 => token("Zombie", 1, 2, 2, &[]),
        // The Golden City of Orazca
        146 => assert!(g.obj(new("Forest")).tapped && hand("Forest") == 0),
        // The Great Aerie
        147 => assert!(plus(m) == 3 && back(x, Graveyard) && back(y, Graveyard)),
        // The Great Forest
        148 => {
            assert!(stat(x) == (2, 4) && has(x, Trample));
            let before = g.player(B).life;
            attack(g, x);
            assert_eq!(g.player(B).life, before - 4);
        }
        // The Hippodrome
        149 => assert!(stat(y) == (-3, 2) && back(x, Graveyard)),
        // The Lux Foundation Library
        150 => assert!(has(x, Shadow) && ck(x, "SHADOW") == 1),
        // The Maelstrom
        151 => {
            assert_eq!(zone(g, A, Graveyard, "Forest"), 0);
            new("Forest");
        }
        // The Matrix of Time
        152 => {
            assert_eq!(tokens("Treasure"), 2);
            for &p in &seats {
                assert_eq!(g.player(p).exile.len(), 1);
            }
        }
        // The Moonbase
        153 => {
            assert_eq!(zone(g, A, Graveyard, WIND), 1);
            for &p in foes {
                let old = *a
                    .player(p)
                    .graveyard
                    .iter()
                    .find(|&&id| a.obj(id).card.name == WIND)
                    .unwrap();
                let id = g.obj(old).moved_to.unwrap();
                assert!(inplay(id) && g.card_view(id).face_down);
                assert_eq!((g.obj(id).owner, g.obj(id).controller), (p, A));
                assert!(g.characteristics(id).types.has_subtype("Cyberman"));
                assert_eq!(stat(id), (2, 2));
            }
        }
        // The Pit
        154 => {
            for &p in &seats {
                assert_eq!(nt(g, p, "Angel").len(), 1);
                assert!(back(who(b, p, BEAR), Graveyard));
            }
        }
        // The Western Cloud
        156 => {
            assert_eq!(tokens("Treasure"), 3);
            assert!(nt(g, A, "Treasure").iter().all(|&id| g.obj(id).tapped));
            assert!(inplay(x) && inplay(d) && inplay(m));
            for &p in foes {
                assert_eq!(g.player(p).graveyard.len(), 7);
            }
        }
        // The Wilds
        157 => assert!(tokens("Food") == 2 && back(x, Graveyard)),
        // The Windy City
        158 => assert!(kw(a, x, Flying) && back(x, Exile)),
        // The Zephyr Maze
        159 => assert!(has(x, Flying) && stat(x) == (4, 2) && stat(y) == (0, 2)),
        // Towashi
        161 => assert!(plus(x) == 3 && has(x, Trample)),
        // Trail of the Mage-Rings
        162 => assert_eq!(hand("Shock"), 2),
        // Truga Jungle
        163 => assert_eq!(hand("Forest"), 2),
        // Turri Island
        164 => assert_eq!((h, hand(MEM), hand(WIND)), (old + 2, 2, 2)),
        // Two Streams Facility
        165 => {
            for &p in &seats {
                let id = who(g, p, BEAR);
                assert_eq!(stat(id), (4, 2));
                assert!(has(id, Haste));
            }
        }
        // UNIT Headquarters
        166 => assert!(plus(x) == 1 && plus(m) == 1 && plus(d) == 1 && plus(y) == 0),
        // Undercity Reaches
        167 => assert_eq!(g.hand_size_limit(A), None),
        // Unyaro
        169 => token("Knight", 2, 2, 2, &[Vigilance]),
        // Velis Vel
        171 => assert!(has(x, Changeling)),
        // Windriddle Palaces
        172 => {
            for &p in &seats {
                assert_eq!(g.player(p).graveyard.len(), 5);
                assert_eq!(g.player(p).library.len(), 23);
            }
        }
        // Agyrem
        1 => {
            cast(g, "Shock", vec![Target::Object(x)]);
            phase(g, Step::End);
            assert_eq!(zone(g, A, Hand, BEAR), 1);
        }
        // Besieged Viking Village
        11 => {
            assert!(g.legal_actions_of_card(A, x).is_empty());
            attack(g, x);
            activate(g, x, 0);
            assert_eq!(pt(g, x), (3, 3));
            assert!(g.legal_actions_of_card(A, x).is_empty());
        }
        // Bicycle Rack
        12 => {
            activate(g, hand_id(g, WIND), 0);
            assert_eq!(zone(g, A, Graveyard, WIND), 2);
            assert_eq!(pt(g, x), (3, 3));
            assert_eq!(g.player(A).hand.len(), old);
        }
        // Cliffside Market
        22 => assert!(g.obj(x).controller == B && g.obj(y).controller == A),
        // Glen Elendra
        38 => assert!(a.obj(x).controller == B && g.obj(x).controller == A),
        // Kerblam! Warehouse
        55 => {
            attack(g, x);
            assert_eq!(nt(g, A, "Treasure").len(), 1);
        }
        // Kharasha Foothills
        58 => assert!(back(x, Graveyard) && back(d, Graveyard) && back(y, Graveyard)),
        // Mount Keralia
        72 => {
            phase(g, Step::End);
            assert_eq!(
                g.obj(plane).counters.get(&Named("PRESSURE".into())),
                Some(&1)
            );
            phase(g, Step::Main1);
            roll(g, i, 1);
            assert!(g.is_on_battlefield(m));
            for &p in foes {
                assert!(!g.is_on_battlefield(who(b, p, MEM)));
            }
        }
        // Nyx
        84 => {
            assert_eq!(g.player(A).pool.counts()[1], 1);
            cast(g, MEM, vec![]);
            assert_eq!(g.player(A).life, life + 1);
        }
        // Oteclán
        91 => {
            assert_eq!(hand(MEM), 2);
            assert_eq!(hand("Shock"), 2);
            assert_eq!(h, old + 1);
        }
        // Preston's Stage
        99 => {
            phase(g, Step::BeginCombat);
            cast(g, WIND, vec![]);
            assert_eq!(zone(g, A, Hand, WIND), 0);
        }
        // Raiders' Allegiance
        103 => {
            attack(g, x);
            assert_eq!(nt(g, A, "Pirate").len(), 1);
            assert_eq!(g.player(A).counters.get(&Named("POINT".into())), Some(&1));
            roll(g, i, 1);
            assert_eq!(nt(g, A, "Treasure").len(), 3);
            assert_eq!(g.player_counter(A, &Named("POINT".into())), 0);
        }
        // Selesnya Loft Gardens
        109 => {
            let f = who(g, A, "Forest");
            let action = Action::ActivateMana {
                source: f,
                index: 0,
                color: None,
            };
            g.submit(A, action).unwrap();
            clear(g, 0);
            assert_eq!(g.player(A).pool.counts()[4], 2);
        }
        // Singing Towers of Darillium
        112 => {
            activate(g, hand_id(g, WIND), 0);
            assert_eq!(zone(g, A, Exile, WIND), 1);
            assert_eq!(
                g.battlefield.iter().filter(|&&z| g.obj(z).tapped).count(),
                2
            );
        }
        // Stensia
        119 => {
            g.submit(
                A,
                Action::Activate {
                    source: x,
                    index: 0,
                    choices: Choices::targets(vec![vec![Target::Player(B)]]),
                },
            )
            .unwrap();
            clear(g, 0);
            assert_eq!(g.player(B).life, 30);
            assert_eq!(pt(g, x), (3, 3));
        }
        // TARDIS Bay
        123 => {
            assert_eq!(g.obj(who(a, B, MEM)).controller, A);
            assert_eq!(v.journey.last().unwrap(), "Panopticon");
        }
        // Talon Gates
        125 => {
            activate(g, plane, 0);
            let z = g.player(A).exile[0];
            assert_eq!(g.obj(z).card.name, WIND);
            assert_eq!(g.obj(z).counters.values().sum::<i32>(), 3);
            roll(g, i, 0);
            assert_eq!(g.obj(z).counters.values().sum::<i32>(), 1);
        }
        _ => panic!("unexpected index"),
    }
}

pub fn check(i: usize, n: &str, db: &mut CardDb) {
    check_table(i, n, db, 4);
}

pub(crate) fn check_table(i: usize, n: &str, db: &mut CardDb, seats: usize) {
    assert!(matches!(seats, 2 | 4));
    assert_eq!(n, NAMES[i]);
    game(db, i, n, seats);
}
