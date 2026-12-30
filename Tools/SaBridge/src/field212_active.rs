//! Batch 212 activation effects. Costs and targets are submitted to the rules engine.
//! Block legality, counter changes, source-specific prevention and expiry are checked separately.
use super::*;
use mtg_engine::{card::CardType, decision::Opt};
type DB = mtg_engine::CardDb;

fn act(g: &Game, id: ObjectId, t: Option<Target>) -> ResultState {
    activate(g, id, 0, t, 0)
}
fn start(g: &mut Game, id: ObjectId, t: Option<Target>) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index:0,choices:c,..} if t.map_or(true,|t|c.targets.iter().flatten().any(|&p|p==t)))).expect("legal activation");
    go(g, a)
}
fn advance(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |x| {
        x.turn > g.turn && x.step == Step::Main1 && quiet(x)
    });
    h
}
fn atk(g: &mut Game, id: ObjectId) {
    until(g, |t| {
        matches!(t.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, P(B))],
        },
    );
    settle(g);
}
fn mana(g: &Game, id: ObjectId, expected: &str) {
    let mut observed = vec![];
    for a in g.legal_mana_actions(A, &|o| o == id) {
        let mut h = g.clone();
        go(&mut h, a.clone());
        settle(&mut h);
        assert!(h.obj(id).tapped && h.submit(A, a).is_err());
        assert_eq!(h.player(A).pool.counts(), h.player(A).pool.free_counts());
        observed.push(h.player(A).pool.counts());
    }
    let mut target: Vec<_> = expected
        .split_whitespace()
        .map(|m| {
            let mut a = [0; 6];
            for c in m.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    target.sort();
    observed.sort();
    assert_eq!(observed, target);
}
fn constrained(g: &Game, id: ObjectId, n: u32, c: bool) {
    let mut observed = vec![];
    for a in g.legal_mana_actions(A, &|o| o == id) {
        let mut h = g.clone();
        go(&mut h, a);
        settle(&mut h);
        let cnt = h.player(A).pool.counts();
        assert!(h.obj(id).tapped);
        if cnt[5] > 0 {
            assert!(c);
            assert_eq!(cnt, h.player(A).pool.free_counts())
        } else {
            assert_eq!(h.player(A).pool.free_counts(), [0; 6]);
            assert_eq!(cnt.iter().filter(|&&x| x == n).count(), 1)
        }
        observed.push(cnt);
    }
    observed.sort();
    observed.dedup();
    assert_eq!(observed.len(), 5 + c as usize)
}
fn play(g: &Game, id: ObjectId) -> Game {
    let mut h = g.clone();
    go(
        &mut h,
        Action::PlayLand {
            card: id,
            back: false,
        },
    );
    settle(&mut h);
    h
}
fn land(db: &mut DB, n: &str, c: &str, seek: bool) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    go(
        &mut g,
        Action::PlayLand {
            card: id,
            back: false,
        },
    );
    let mut colors = vec![];
    if !seek {
        until(&mut g, |t| {
            matches!(t.pending(), Decision::PickOptions { .. }) || quiet(t)
        });
        let Decision::PickOptions { options, .. } = g.pending() else {
            panic!("no color selection")
        };
        for (j, opt) in options.into_iter().enumerate() {
            if let Opt::Color(col) = opt {
                colors.push((j, format!("{col:?}")));
            }
        }
        assert_eq!(colors.len(), 4);
        assert!(!colors.iter().any(|(_, col)| col == c));
    } else {
        colors.push((0, String::new()))
    }
    for (j, col) in colors {
        let mut h = g.clone();
        if !seek {
            go(&mut h, Action::PickOptions { picks: vec![j] });
        }
        settle(&mut h);
        let id = moved(&h, id, Battlefield);
        assert!(h.obj(id).tapped);
        let h = advance(&advance(&h));
        assert!(!h.obj(id).tapped);
        mana(&h, id, &format!("{c} {col}"));
        if seek {
            let z = act(&h, id, None);
            assert!(z.paid.obj(id).tapped);
            let a = z.after.player(A);
            assert_eq!(a.hand.len(), h.player(A).hand.len() + 1);
            assert_eq!(a.library.len() + 1, h.player(A).library.len());
            let found = a
                .hand
                .iter()
                .find(|x| !h.player(A).hand.contains(x))
                .unwrap();
            assert!(!z.after.obj(*found).card.types.has(CardType::Land));
            let r = advance(&advance(&z.after));
            assert!(!r.obj(id).tapped);
            assert!(!r
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
    }
}
fn shield(db: &mut DB, n: &str) {
    let source = match n.split(": ").last().unwrap() {
        "Artifacts" => "Memnite",
        "Lands" => "Dryad Arbor",
        "Green" => "Rumbling Baloth",
        "White" => "Savannah Lions",
        "Blue" => "Wind Drake",
        "Black" | "Pilgrim of Virtue" => "Walking Corpse",
        "Shadow" => "Dauthi Slayer",
        _ => "Raging Goblin",
    };
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for card in ["Raging Goblin", "Savannah Lions", "Walking Corpse"] {
            plus(f, 1, "battlefield", card)
        }
        if matches!(source, "Dauthi Slayer" | "Dryad Arbor") {
            plus(f, 1, "battlefield", source)
        }
    });
    let s = field(&g, B, source);
    let other = field(&g, B, "Bone Saw");
    until(&mut g, |h| {
        h.active == B && matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    let second = field(&g, B, "Raging Goblin");
    let second = if s == second {
        field(&g, B, "Memnite")
    } else {
        second
    };
    let mut raw = g.clone();
    let hit = Action::DeclareAttackers {
        attackers: vec![(s, P(A)), (second, P(A))],
    };
    go(&mut raw, hit.clone());
    until(&mut raw, |h| h.step == Step::Main2 && quiet(h));
    let power = pt(&g, s).0;
    assert_eq!(raw.player(A).life, 39 - power);
    go(&mut g, hit);
    until(&mut g, |h| h.pending().player() == Some(A));
    assert!(!g.damage_would_be_prevented(s, P(A), true));
    let units = size(&g, A, CardType::Creature);
    start(&mut g, id, None);
    if n == "Martyr's Cause" {
        assert_eq!(size(&g, A, CardType::Creature) + 1, units);
    }
    until(&mut g, |t| {
        matches!(
            t.pending(),
            Decision::PickCards {
                purpose: Purpose::ChooseSource,
                ..
            }
        ) || quiet(t)
    });
    let Decision::PickCards { options, .. } = g.pending() else {
        panic!("no source choice")
    };
    assert!(options.contains(&s));
    if n.contains("Protection:") && source != "Memnite" {
        assert!(!options.contains(&other))
    }
    go(&mut g, Action::PickCards { cards: vec![s] });
    settle(&mut g);
    until(&mut g, |h| h.step == Step::Main2 && quiet(h));
    assert_eq!(
        g.player(A).life,
        if n == "Cho-Arrim Alchemist" {
            39 + power
        } else {
            39
        }
    );
    if n == "Bone Mask" {
        assert_eq!(g.player(A).library.len(), 24 - power as usize)
    }

    assert!(!advance(&g).damage_would_be_prevented(s, P(A), true));
}
fn animation(db: &mut DB, n: &str, m: &str, size: (i32, i32), sub: &str, k: Option<Keyword>) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    mana(&g, id, m);
    assert!(!g.is_creature(id));
    let z = act(&g, id, None);
    assert_eq!(pt(&z.after, id), size);
    let c = z.after.characteristics(id);
    assert!(c.types.has_subtype(sub));
    assert!(c.is(if g.obj(id).card.types.has(CardType::Land) {
        CardType::Land
    } else {
        CardType::Artifact
    }));
    if let Some(key) = k {
        z.gain(id, key)
    }
    let mut h = z.after;
    match n {
        "Restless Fortress" => {
            atk(&mut h, id);
            assert_eq!((h.player(A).life, h.player(B).life), (42, 38))
        }
        "Restless Bivouac" => {
            atk(&mut h, id);
            assert_eq!(
                h.battlefield
                    .iter()
                    .map(|&i| count(&h, i, "P1P1"))
                    .sum::<i32>(),
                1
            )
        }
        "Restless Reef" => {
            atk(&mut h, id);
            assert_eq!(h.player(A).library.len() + h.player(B).library.len(), 44)
        }
        "Restless Cottage" => {
            atk(&mut h, id);
            assert!(h
                .battlefield
                .iter()
                .any(|&i| h.obj(i).token && h.characteristics(i).types.has_subtype("Food")));
            assert_eq!(h.player(A).graveyard.len() + h.player(B).graveyard.len(), 8)
        }
        "Restless Vents" => {
            atk(&mut h, id);
            assert_eq!(h.player(A).graveyard.len(), 8);
            assert_eq!(h.player(A).library.len(), 23)
        }
        "Dimir Keyrune" => {
            let blocker = field(&h, B, "Rumbling Baloth");
            assert!(!h.can_block(blocker, id))
        }
        "Izzet Keyrune" => {
            atk(&mut h, id);
            until(&mut h, |t| t.step == Step::Main2 && quiet(t));
            assert_eq!(h.player(A).graveyard.len(), 8);
            assert_eq!(h.player(A).library.len(), 23)
        }
        _ => {}
    }
    assert!(!advance(&h).is_creature(id))
}
pub(super) fn check(_g: Game, r: &Value, db: &mut DB) {
    OBSERVED.with(|log| log.borrow_mut().clear());
    let n = r["name"].as_str().unwrap();
    match n {
        "Thriving Isle" | "Sea Gate" => land(db, n, "U", false),
        "Thriving Grove" | "Manor Gate" => land(db, n, "G", false),
        "Thriving Bluff" | "Cliffgate" => land(db, n, "R", false),
        "Thriving Heath" | "Citadel Gate" => land(db, n, "W", false),
        "Thriving Moor" | "Black Dragon Gate" => land(db, n, "B", false),
        "Gate of the Black Dragon" => land(db, n, "B", true),
        "Gate to Manorborn" => land(db, n, "G", true),
        "Gate to Seatower" => land(db, n, "U", true),
        "Gate to Tumbledown" => land(db, n, "R", true),
        "Gate to the Citadel" => land(db, n, "W", true),
        "Atarka Monument" => animation(db, n, "R G", (4, 4), "Dragon", Some(Flying)),
        "Silumgar Monument" => animation(db, n, "U B", (4, 4), "Dragon", Some(Flying)),
        "Azorius Keyrune" => animation(db, n, "W U", (2, 2), "Bird", Some(Flying)),
        "Boros Keyrune" => animation(db, n, "R W", (1, 1), "Soldier", Some(DoubleStrike)),
        "Golgari Keyrune" => animation(db, n, "B G", (2, 2), "Insect", Some(Deathtouch)),
        "Gruul Keyrune" => animation(db, n, "R G", (3, 2), "Beast", Some(Trample)),
        "Izzet Keyrune" => animation(db, n, "U R", (2, 1), "Elemental", None),
        "Dimir Keyrune" => animation(db, n, "U B", (2, 2), "Horror", None),
        "Simic Keyrune" => animation(db, n, "G U", (2, 3), "Crab", Some(Hexproof)),
        "Orzhov Keyrune" => animation(db, n, "W B", (1, 4), "Thrull", Some(Lifelink)),
        "Stirring Wildwood" => animation(db, n, "G W", (3, 4), "Elemental", Some(Reach)),
        "Restless Bivouac" => animation(db, n, "R W", (2, 2), "Ox", None),
        "Restless Cottage" => animation(db, n, "B G", (4, 4), "Horror", None),
        "Restless Fortress" => animation(db, n, "W B", (1, 4), "Nightmare", None),
        "Restless Reef" => animation(db, n, "U B", (4, 4), "Shark", Some(Deathtouch)),
        "Restless Vents" => animation(db, n, "B R", (2, 3), "Insect", Some(Menace)),
        "Bone Mask"
        | "Cho-Arrim Alchemist"
        | "Haazda Shield Mate"
        | "Greater Realm of Preservation"
        | "Pilgrim of Justice"
        | "Pilgrim of Virtue"
        | "Penance"
        | "Pentagram of the Ages"
        | "Burrenton Forge-Tender"
        | "Martyr's Cause" => shield(db, n),
        _ if n.starts_with("Circle of Protection:") || n.starts_with("Rune of Protection:") => {
            shield(db, n)
        }
        _ => standard(db, n),
    }
    if matches!(
        n,
        "Aggressive Mining"
            | "Audacious Reshapers"
            | "Black Carriage"
            | "Bloodboil Sorcerer"
            | "Cleaver Skaab"
            | "Demon of Fate's Design"
            | "Doom Cannon"
            | "Erebos, Bleak-Hearted"
            | "Etchings of the Chosen"
            | "Faunsbane Troll"
            | "Fountainport"
            | "Gas Guzzler"
            | "Helm of Possession"
            | "Hidden Stockpile"
            | "Hungering Puppetbeast"
            | "Jinxed Ring"
            | "June, Bounty Hunter"
            | "Kalitas, Traitor of Ghet"
            | "Kels, Fight Fixer"
            | "Laurine, the Diversion"
            | "Nemata, Primeval Warden"
            | "Pentavus"
            | "Strax, Sontaran Nurse"
            | "Tempestra, Dame of Games"
            | "The Guardian of Forever"
            | "Valleymaker"
            | "Varolz, the Scar-Striped"
    ) {
        OBSERVED.with(|log| {
            assert!(
                log.borrow()
                    .iter()
                    .any(|(name, _, paid)| name == n && *paid),
                "{n} did not sacrifice selected permanent"
            )
        });
    }
    secondary(db, n);
}
fn change(g: &mut Game, id: ObjectId, z: Zone) {
    g.dev(DevOp::Move {
        card: id,
        zone: z,
        bottom: false,
    })
    .unwrap();
    g.refresh();
    settle(g)
}
fn life(g: &mut Game, v: i32) {
    g.dev(DevOp::Life { player: A, life: v }).unwrap();
    g.refresh();
    settle(g)
}
fn hit(g: &mut Game, c: ObjectId) {
    atk(g, c);
    until(g, |x| x.step == Step::Main2 && quiet(x))
}
fn enemy(g: &mut Game, c: ObjectId) {
    until(g, |h| {
        h.active == B && matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(c, P(A))],
        },
    );
    until(g, |h| h.pending().player() == Some(A) && quiet(h))
}
fn example(g: &mut Game, script: &str, z: Zone) -> ObjectId {
    let c = mtg_engine::CardDb::from_texts([script])
        .get(
            script
                .lines()
                .next()
                .unwrap()
                .strip_prefix("Name:")
                .unwrap(),
        )
        .unwrap();
    let i = g.create_card(A, c, z);
    g.refresh();
    i
}
fn block(g: &mut Game, a: ObjectId, c: ObjectId) {
    atk(g, a);
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareBlockers { .. })
    });
    go(
        g,
        Action::DeclareBlockers {
            blocks: vec![(c, a)],
        },
    );
    settle(g)
}
fn use_mana(g: &Game, id: ObjectId) -> Game {
    let mut h = g.clone();
    let q = h
        .legal_mana_actions(A, &|o| o == id)
        .into_iter()
        .next()
        .expect("mana");
    go(&mut h, q);
    settle(&mut h);
    h
}
fn free(g: &mut Game) {
    until(g, |h| {
        matches!(
            h.pending(),
            Decision::PickCards {
                purpose: Purpose::CastCard,
                ..
            }
        ) || quiet(h)
    });
    assert!(matches!(
        g.pending(),
        Decision::PickCards {
            purpose: Purpose::CastCard,
            ..
        }
    ));
    settle(g)
}
fn legal(g: &Game, id: ObjectId, j: usize) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a,Action::Activate{index,..}if *index==j))
}
fn size(g: &Game, p: PlayerId, t: CardType) -> usize {
    g.battlefield
        .iter()
        .filter(|&&i| g.obj(i).controller == p && g.characteristics(i).is(t))
        .count()
}
fn standard(db: &mut DB, n: &str) {
    let zone = match n {
        "Venom, Evil Unleashed" => "graveyard",
        "Haldir, Lórien Lieutenant" | "Chamber Sentry" => "fresh",
        "Pyrewild Shaman" => "hand",
        "Hexavus"
        | "Pentavus"
        | "Simic Basilisk"
        | "Cytoplast Manipulator"
        | "Etchings of the Chosen"
        | "Dauntless Bodyguard"
        | "Instill Energy"
        | "Insatiable Frugivore"
        | "Night of the Sweets' Revenge" => "cast",
        "Adherent's Heirloom"
        | "Patchwork Banner"
        | "Pillar of Origins"
        | "Heraldic Banner"
        | "Throne of Eldraine"
        | "Dragonweave Tapestry"
        | "The Lion-Turtle" => "cast",
        "Temple of the Dragon Queen"
        | "The Monumental Facade"
        | "Vault of Champions"
        | "Edgewall Inn"
        | "Arid Archway"
        | "Secluded Courtyard"
        | "Unclaimed Territory"
        | "Cavern of Souls"
        | "Mirrex"
        | "Talon Gates of Madara"
        | "Rising Chicane"
        | "Echoing Deeps" => "land",
        "Genju of the Falls"
        | "Genju of the Realm"
        | "Genju of the Spires"
        | "Wolfwillow Haven"
        | "Wurmweaver Coil"
        | "Temur Monument"
        | "Kasmina, Enigmatic Mentor" => "cast",
        "Balustrade Wurm" | "Salvage Titan" | "Skarrgan Firebird" | "Skeleton Crew" => "graveyard",
        "The Masters of Evil" => "hand",
        "Belbe's Portal" => "cast",
        "Vanishing" => "cast",
        "Doom Cannon"
        | "Icon of Ancestry"
        | "Gas Guzzler"
        | "Goblin Surveyor"
        | "Starting Column"
        | "Loch Mare"
        | "Faunsbane Troll"
        | "Liliana Vess"
        | "Ajani, Outland Chaperone" => "cast",
        "Glory" => "graveyard",
        "Detainment Spell"
        | "Kjeldoran Pride"
        | "Stasis Cell"
        | "Dream Coat"
        | "Mistform Mask"
        | "Replicator"
        | "Shichifukujin Dragon" => "cast",
        "Ginger, Queen of Sweets"
        | "Unstable Amulet"
        | "Karn, the Great Creator"
        | "Urza, Lord High Artificer" => "cast",
        "Ultimo, Civilization's End" => "hand",
        "Circle of Solace" | "Prismatic Circle" | "Mourner's Shield" => "cast",
        _ => "battlefield",
    };
    let (mut g, id) = fixture(
        db,
        n,
        if matches!(zone, "cast" | "land") {
            "hand"
        } else {
            zone
        },
        |f| match n {
            "Chillerpillar" | "Adarkar Windform" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Snow-Covered Island")
                }
            }
            "Dathon, His Heart Open" => plus(f, 0, "battlefield", "Exploration"),
            "Demon of Fate's Design" => plus(f, 0, "battlefield", "Exploration"),
            "Nemata, Primeval Warden" => plus(f, 0, "battlefield", "Universal Automaton"),
            "Sage of the Maze" => plus(f, 0, "battlefield", "Sea Gate"),
            "Maelstrom of the Spirit Dragon" => front(f, "Shivan Dragon"),

            "Crystal Skull, Isu Spyglass" => front(f, "Memnite"),
            "Heraldic Banner" => plus(f, 0, "battlefield", "Savannah Lions"),
            "Baru, Fist of Krosa" => plus(f, 0, "hand", n),
            "Piper of the Swarm" => {
                for _ in 0..2 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            "Assemble the Entmoot" => plus(f, 0, "battlefield", "Serra Ascendant"),
            "Wurmweaver Coil" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Forest")
                }
            }
            "Belbe's Portal" => plus(f, 0, "hand", "Universal Automaton"),
            "Oviya, Automech Artisan" => f["players"][0]["hand"] = json!(["Memnite"]),
            "Quest for the Holy Relic" => front(f, "Bone Saw"),
            "Salvage Titan" => plus(f, 0, "graveyard", "Memnite"),
            "Sisay, Weatherlight Captain" => front(f, "Isamaru, Hound of Konda"),
            "Gate to the Afterlife" => {
                for _ in 0..3 {
                    plus(f, 0, "graveyard", "Memnite")
                }
            }
            "Stalking Yeti" => plus(f, 0, "battlefield", "Snow-Covered Island"),
            "Tower of Coireall" | "Varchild's Crusader" | "Tin Street Dodger" => {
                plus(f, 1, "battlefield", "Wall of Wood")
            }
            "Resilient Roadrunner" | "Gingerbrute" => plus(f, 1, "battlefield", "Raging Goblin"),
            "K-9, Mark I" => plus(f, 0, "battlefield", "Isamaru, Hound of Konda"),
            "Captivating Vampire" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            "Empress Galina" => plus(f, 1, "battlefield", "Isamaru, Hound of Konda"),
            "Goblin Surveyor" | "Gas Guzzler" | "Starting Column" | "Rising Chicane" => {
                for _ in 0..3 {
                    plus(f, 0, "hand", "Shock")
                }
            }
            "Madblind Mountain" => {
                for _ in 0..2 {
                    plus(f, 0, "battlefield", "Raging Goblin")
                }
            }
            "Q, Your Illustrious Host" => {
                for _ in 0..2 {
                    plus(f, 0, "battlefield", "Universal Automaton")
                }
            }
            "Sacred Guide" => {
                front(f, "Savannah Lions");
                front(f, "Shock")
            }
            "Icon of Ancestry" => front(f, "Universal Automaton"),
            "Hermit Druid" => front(f, "Shock"),
            "Aetherworks Marvel" | "B'Elanna Torres, Scrapper" | "Svella, Ice Shaper" => {
                front(f, "Memnite")
            }
            "Balan, Wandering Knight" => plus(f, 0, "battlefield", "Bone Saw"),
            "Cinder Seer" => plus(f, 0, "hand", "Shock"),
            "Jasmine Seer" | "Martyr of Sands" => {
                for _ in 0..2 {
                    plus(f, 0, "hand", "Savannah Lions")
                }
            }
            "Nightshade Seer" => plus(f, 0, "hand", "Walking Corpse"),
            "Planeswalker's Fury" | "Planeswalker's Scorn" => {
                f["players"][1]["hand"] = json!(["Wind Drake"])
            }
            "Sacellum Godspeaker" => {
                for _ in 0..2 {
                    plus(f, 0, "hand", "Craw Wurm")
                }
            }
            "Iron Lad, Diverging Destiny" => front(f, "Memnite"),
            "Riptide Shapeshifter" => front(f, "Universal Automaton"),
            "M.O.D.O.K." => plus(f, 1, "battlefield", "Memnite"),
            "Root Greevil" => plus(f, 1, "battlefield", "Glorious Anthem"),
            "Shichifukujin Dragon" => {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Mountain")
                }
            }
            "Echo, Perceptive Prodigy" => plus(f, 0, "battlefield", "Shivan Dragon"),
            "Brine Seer" => {
                for _ in 0..4 {
                    plus(f, 0, "hand", "Wind Drake")
                }
            }
            "Ouphe Vandals" => plus(f, 0, "battlefield", "Furnace Skullbomb"),
            "Kitsune Bonesetter" => plus(f, 0, "hand", "Shock"),
            "Karn, the Great Creator" => plus(f, 0, "battlefield", "Sol Ring"),
            "Selvala, Explorer Returned" => front(f, "Memnite"),
            "Bolas's Citadel" => {
                for _ in 0..5 {
                    plus(f, 0, "battlefield", "Memnite")
                }
            }
            "Sanctum of Ugin" => plus(f, 0, "hand", "Colossus of Sardia"),
            "Errant, Street Artist" => plus(f, 0, "battlefield", "League Guildmage"),
            "Codie, Vociferous Codex" => plus(f, 0, "hand", "Divination"),
            "Circle of Solace" => plus(f, 1, "battlefield", "Universal Automaton"),
            "Prismatic Circle" => plus(f, 1, "battlefield", "Savannah Lions"),
            "Mourner's Shield" => plus(f, 1, "battlefield", "Walking Corpse"),
            "Magus Lucea Kane" => plus(f, 0, "battlefield", "Domesticated Hydra"),
            _ => {}
        },
    );
    let b = field(&g, A, "Runeclaw Bear");
    let u = field(&g, A, "Universal Automaton");
    let m = field(&g, A, "Memnite");
    let r = field(&g, A, "Rumbling Baloth");
    let t = field(&g, B, "Rumbling Baloth");
    let d = field(&g, B, "Wind Drake");
    let e = if n == "M.O.D.O.K." {
        t
    } else {
        field(&g, B, "Memnite")
    };
    if n == "Dragonweave Tapestry" {
        let cards: Vec<_> = ["Purging", "Twinmaw", "Runescale", "Disruptive", "Whirlwing"]
            .iter()
            .map(|c| db.script_text(&format!("{c} Stormbrood")).unwrap())
            .collect();
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            mtg_engine::CardDb::from_texts(cards.iter().map(String::as_str)),
        )));
    }
    if n == "Masterpiece Vault" {
        let cards: Vec<_> = [
            "Champion's Helm",
            "Lightning Greaves",
            "Sword of Body and Mind",
            "Sword of Feast and Famine",
            "Sword of Fire and Ice",
            "Sword of Light and Shadow",
            "Sword of War and Peace",
        ]
        .iter()
        .map(|c| db.script_text(c).expect(c))
        .collect();
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            mtg_engine::CardDb::from_texts(cards.iter().map(String::as_str)),
        )));
    }
    let id = if zone == "land" {
        g = play(&g, id);
        field(&g, A, n)
    } else if zone == "cast" {
        let a = Action::cast(
            id,
            match n {
                "Instill Energy" | "Wurmweaver Coil" | "Vanishing" | "Detainment Spell"
                | "Kjeldoran Pride" | "Stasis Cell" | "Dream Coat" | "Mistform Mask" => vec![O(b)],
                "Genju of the Falls" | "Genju of the Realm" | "Wolfwillow Haven" => {
                    vec![O(field(&g, A, "Island"))]
                }
                "Genju of the Spires" => vec![O(field(&g, A, "Mountain"))],
                _ => vec![],
            },
        );
        go(&mut g, a);
        settle(&mut g);
        field(&g, A, n)
    } else {
        id
    };
    match n {
        "Insatiable Frugivore" => assert_eq!(tokens(&g, "Food").len(), 3),
        "Night of the Sweets' Revenge" | "Replicator" => assert_eq!(tokens(&g, "Food").len(), 1),
        "Urza, Lord High Artificer" => assert_eq!(tokens(&g, "Construct").len(), 1),
        _ => {}
    }
    let top = *g.player(A).library.last().unwrap();
    let next = g.player(A).library[g.player(A).library.len() - 2];
    let gy = g.player(A).graveyard.first().copied().unwrap_or(id);
    let their = g.player(B).graveyard[0];
    let art = g.player(A).graveyard.get(3).copied().unwrap_or(id);
    let saw = field(&g, A, "Bone Saw");
    let a = || act(&g, id, None);
    let at = |c| act(&g, id, Some(O(c)));
    let ap = || act(&g, id, Some(P(B)));
    let an = |j| activate(&g, id, j, None, 0);
    let mon = |v: i32, x: u32| {
        let z = activate(&g, id, 0, None, x);
        z.counters(id, "P1P1", v);
        z.body(id, v, v);
        if legal(&z.after, id, 0) {
            act(&z.after, id, None).counters(id, "P1P1", 0)
        }
        z
    };
    match n {
        "Alpha Deathclaw" | "Clay Golem" => {
            let z = a();
            let v = count(&z.after, id, "P1P1");
            assert!(if n == "Clay Golem" {
                (1..=8).contains(&v)
            } else {
                v == 4
            });
            assert_eq!(z.after.battlefield.len() + 1, g.battlefield.len())
        }
        "Weatherseed Totem" => animation(db, n, "G", (5, 3), "Treefolk", Some(Trample)),
        "Arbor Colossus" => {
            moved(&mon(3, 0).after, d, Graveyard);
        }
        "Captain Marvel, Earth's Protector" => {
            let z = a();
            z.body(id, 1, 1);
            z.gain(id, Indestructible);
            assert!(!legal(&z.after, id, 0))
        }
        "Charnel Troll" => {
            let z = a();
            z.body(id, 1, 1);
            assert_eq!(z.paid.player(A).hand.len(), 3);
            let h = advance(&advance(&z.after));
            assert_eq!(h.player(A).graveyard.len(), 7);
            assert_eq!(count(&h, id, "P1P1"), 2)
        }
        "Chillerpillar" => mon(2, 0).gain(id, Flying),
        "Dathon, His Heart Open" => {
            let x = field(&g, A, "Exploration");
            seed(&mut g, x, "P1P1", 1);
            act(&g, id, Some(O(x))).counters(x, "P1P1", 1)
        }
        "Demon Wall" => {
            let z = a();
            z.body(id, 2, 2);
            atk(&mut z.after.clone(), id)
        }
        "Domesticated Hydra" => mon(3, 3).gain(id, Trample),
        "Ember Swallower" => {
            let z = mon(3, 0);
            for p in [A, B] {
                assert_eq!(
                    size(&z.after, p, CardType::Land) + 3,
                    size(&g, p, CardType::Land)
                )
            }
        }
        "Fabrication Module" => {
            let z = a();
            assert_eq!(
                z.after
                    .battlefield
                    .iter()
                    .map(|&c| count(&z.after, c, "P1P1"))
                    .sum::<i32>(),
                1
            )
        }
        "Fleecemane Lion" => {
            let z = mon(1, 0);
            z.gain(id, Hexproof);
            z.gain(id, Indestructible)
        }
        "Hexavus" => {
            assert_eq!(count(&g, id, "P1P1"), 6);
            let z = act(&g, id, Some(O(b)));
            z.gain(b, Flying);
            assert_eq!(count(&z.after, id, "P1P1"), 5);
            let h = activate(&z.after, id, 1, None, 0);
            h.counters(id, "P1P1", 1);
            assert!(!has(&h.after, b, Flying))
        }
        "Hired Claw" => {
            assert!(!legal(&g, id, 0));
            atk(&mut g, id);
            assert_eq!(g.player(B).life, 39);
            let z = act(&g, id, None);
            z.body(id, 1, 1);
            assert!(!legal(&z.after, id, 0))
        }
        "Hundred-Handed One" => mon(3, 0).gain(id, Reach),
        "Hungering Puppetbeast" => {
            let z = a();
            z.counters(id, "P1P1", 1);
            assert_eq!(
                size(&z.paid, A, CardType::Artifact) + 1,
                size(&g, A, CardType::Artifact)
            );
            assert!([Trample, Hexproof, Haste]
                .into_iter()
                .any(|k| has(&z.after, id, k)))
        }
        "Hythonia the Cruel" => {
            let z = mon(3, 0);
            for c in [b, m, t, r, d, e] {
                moved(&z.after, c, Graveyard);
            }
            assert!(z.after.battlefield.contains(&u))
        }
        "Kalemne's Captain" => {
            let z = mon(3, 0);
            for c in [
                u,
                m,
                e,
                field(&g, B, "Exploration"),
                field(&g, A, "Bone Saw"),
            ] {
                moved(&z.after, c, Exile);
            }
        }
        "Kalitas, Traitor of Ghet" => {
            let z = a();
            moved(&z.paid, u, Graveyard);
            z.body(id, 2, 2)
        }
        "Magistrate's Scepter" => {
            a().counters(id, "CHARGE", 1);
            seed(&mut g, id, "CHARGE", 3);
            let z = activate(&g, id, 1, None, 0);
            assert_eq!(count(&z.paid, id, "CHARGE"), 0);
            assert_eq!(advance(&z.after).active, A)
        }
        "Myth Realized" => {
            let z = a();
            z.counters(id, "LORE", 1);
            let h = activate(&z.after, id, 1, None, 0).after;
            assert_eq!(pt(&h, id), (1, 1));
            assert!(!advance(&h).is_creature(id))
        }
        "Protector of the Wastes" => {
            start(&mut g, id, None);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::PickTargets { .. })
            });
            go(
                &mut g,
                Action::PickTargets {
                    targets: vec![O(m), O(e)],
                },
            );
            settle(&mut g);
            for c in [m, e] {
                moved(&g, c, Exile);
            }
            assert_eq!(count(&g, id, "P1P1"), 3)
        }
        "Sealock Monster" => {
            let z = mon(3, 0);
            let islands = |h: &Game| {
                h.battlefield
                    .iter()
                    .filter(|&&c| h.characteristics(c).types.has_subtype("Island"))
                    .count()
            };
            assert_eq!(islands(&z.after), islands(&g) + 1)
        }
        "Shipbreaker Kraken" => {
            let z = mon(4, 0);
            let h = advance(&advance(&z.after));
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&c| h.is_creature(c) && h.obj(c).tapped)
                    .count(),
                4
            )
        }
        "Stormbreath Dragon" => mon(3, 0).life(B, -4),
        "Swarmborn Giant" => mon(2, 0).gain(id, Reach),
        "Tablet of Compleation" => {
            a().counters(id, "OIL", 1);
            mana(&g, id, "");
            seed(&mut g, id, "OIL", 2);
            mana(&g, id, "C");
            assert!(!legal(&g, id, 1));
            seed(&mut g, id, "OIL", 3);
            activate(&g, id, 1, None, 0).draw(A, 1)
        }
        "Tempered Veteran" => {
            assert!(!legal(&g, id, 0));
            an(1).body(b, 1, 1);
            seed(&mut g, b, "P1P1", 1);
            act(&g, id, Some(O(b))).body(b, 1, 1)
        }
        "Tenured Tethermage" => {
            let z = a();
            z.body(id, 2, 2);
            assert_eq!(
                [m, u, field(&g, A, "Bone Saw")]
                    .into_iter()
                    .filter(|&c| z.paid.obj(c).tapped)
                    .count(),
                2
            )
        }
        "The Filigree Sylex" => {
            a().counters(id, "OIL", 1);
            let z = an(1);
            for c in [m, e] {
                moved(&z.after, c, Graveyard);
            }
            seed(&mut g, id, "OIL", 10);
            activate(&g, id, 2, Some(P(B)), 0).life(B, -10)
        }
        "Unruly Krasis" => {
            let z = mon(3, 0);
            let mut h = z.after;
            atk(&mut h, id);
            assert!([b, u, m, r]
                .into_iter()
                .any(|c| pt(&h, c) == (pt(&h, id).0, pt(&h, id).0)))
        }
        "Venom, Evil Unleashed" => {
            let z = at(b);
            z.body(b, 2, 2);
            z.gain(b, Deathtouch);
            moved(&z.paid, id, Exile);
            assert!(!has(&advance(&z.after), b, Deathtouch))
        }
        "Vitality Hunter" => {
            let z = mon(2, 2);
            assert_eq!(
                z.after
                    .battlefield
                    .iter()
                    .filter(|&&c| count(&z.after, c, "LIFELINK") > 0)
                    .count(),
                2
            )
        }
        "Wildfire Cerberus" => {
            let z = mon(1, 0);
            z.life(B, -2);
            moved(&z.after, d, Graveyard);
            moved(&z.after, e, Graveyard);
            assert_eq!(z.after.obj(t).damage, 2)
        }
        "Zopandrel, Hunger Dominus" => {
            let z = a();
            z.gain(id, Indestructible);
            assert_eq!(
                size(&z.paid, A, CardType::Creature) + 2,
                size(&g, A, CardType::Creature)
            );
            let mut h = z.after;
            atk(&mut h, id);
            let (p, t) = pt(&g, id);
            assert_eq!(pt(&h, id), (2 * p, 2 * t))
        }
        "Adarkar Windform" | "Radjan Spirit" | "Ribbon Snake" | "Torpid Moloch" => {
            let c = if n.starts_with("Ribbon") || n.starts_with("Torpid") {
                id
            } else {
                d
            };
            let z = if c == id { a() } else { at(c) };
            let k = if n.starts_with("Torpid") {
                assert_eq!(size(&z.paid, A, CardType::Land), 15);
                Defender
            } else {
                Flying
            };
            assert!(
                has(&g, c, k.clone())
                    && !has(&z.after, c, k.clone())
                    && has(&advance(&z.after), c, k)
            )
        }
        "Black Carriage" | "Colossus of Sardia" => {
            assert!(!legal(&g, id, 0));
            tapped(&mut g, id);
            let turn = g.turn;
            until(&mut g, |h| {
                h.turn > turn && h.active == A && h.step == Step::Upkeep && quiet(h)
            });
            assert!(g.obj(id).tapped && !act(&g, id, None).after.obj(id).tapped)
        }
        "High Alert" | "Instill Energy" => {
            tapped(&mut g, b);
            let z = act(&g, id, if n == "High Alert" { Some(O(b)) } else { None });
            assert!(!z.after.obj(b).tapped);
            if n == "Instill Energy" {
                assert!(!legal(&z.after, id, 0))
            }
        }
        "Fleet Captain Christopher Pike" => {
            for j in 0..2 {
                let mut h = g.clone();
                if j == 0 {
                    tapped(&mut h, b);
                    tapped(&mut h, t)
                }
                let q=h.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index,choices,..}if *index==j&&[O(t),O(b)].iter().all(|c|choices.targets.iter().flatten().any(|v|v==c)))).unwrap();
                go(&mut h, q);
                settle(&mut h);
                assert!(h.obj(id).tapped);
                for c in [b, t] {
                    assert_eq!(h.obj(c).tapped, j == 1)
                }
            }
        }
        "Rhox" | "Spiny Starfish" | "Varolz, the Scar-Striped" => {
            let h = regen(&a().after, db, id);
            if n == "Spiny Starfish" {
                let h = advance(&h);
                let c = *h
                    .battlefield
                    .iter()
                    .find(|&&i| {
                        h.obj(i).token && h.characteristics(i).types.has_subtype("Starfish")
                    })
                    .unwrap();
                assert_eq!(pt(&h, c), (0, 1))
            } else if n.starts_with("Varolz") {
                let c = g.player(A).graveyard[0];
                act(&g, c, Some(O(b))).body(b, 2, 2)
            }
        }
        "Mad Auntie" | "Ezuri, Renegade Leader" => {
            regen(&at(u).after, db, u);
            if n == "Mad Auntie" {
                assert_eq!(pt(&g, u), (2, 2))
            } else {
                let z = an(1);
                for c in [u, id] {
                    z.gain(c, Trample);
                    z.body(c, 3, 3)
                }
                z.body(b, 0, 0)
            }
        }
        "Attended Healer" | "Heliod, Sun-Crowned" | "Bloombrute" => {
            let z = at(u);
            z.gain(u, Lifelink);
            if n == "Bloombrute" {
                z.gain(u, Trample)
            }
            let mut h = z.after;
            atk(&mut h, u);
            until(&mut h, |x| x.step == Step::Main2 && quiet(x));
            assert_eq!(h.player(A).life, 41);
            if n == "Bloombrute" {
                assert_eq!(h.player(A).library.len(), 23)
            } else if n == "Attended Healer" {
                assert!(h
                    .battlefield
                    .iter()
                    .any(|&i| h.obj(i).token && h.characteristics(i).types.has_subtype("Cat")))
            } else {
                assert!(h.battlefield.iter().any(|&i| count(&h, i, "P1P1") == 1))
            }
        }
        "Avatar Roku, Firebender" => {
            at(b).body(b, 3, 0);
            atk(&mut g, b);
            assert_eq!(g.player(A).pool.counts()[3], 6)
        }
        "Avizoa" => {
            let z = a();
            z.body(id, 2, 2);
            assert!(!legal(&z.after, id, 0));
            let mut h = z.after;
            tapped(&mut h, b);
            assert!(advance(&advance(&h)).obj(b).tapped)
        }
        "Blademane Baku" => {
            seed(&mut g, id, "KI", 2);
            let z = activate(&g, id, 0, None, 2);
            z.body(id, 4, 0);
            assert_eq!(count(&z.paid, id, "KI"), 0)
        }
        "Dauntless Bodyguard" => {
            let z = a();
            moved(&z.paid, id, Graveyard);
            z.gain(b, Indestructible)
        }
        "Deepwood Legate" => a().body(id, 1, 1),
        "Demon of Fate's Design" => {
            let z = a();
            moved(&z.paid, field(&g, A, "Exploration"), Graveyard);
            z.body(id, 1, 0)
        }
        "Erebos, Bleak-Hearted" => {
            let z = at(t);
            z.body(t, -2, -1);
            z.draw(A, 1);
            z.life(A, -2)
        }
        "Etchings of the Chosen" => {
            assert_eq!(pt(&g, u), (2, 2));
            let z = at(r);
            z.gain(r, Indestructible);
            moved(&z.paid, u, Graveyard);
        }
        "Greater Stone Spirit" => {
            let z = at(b);
            z.body(b, 0, 2);
            act(&z.after, b, None).body(b, 1, 0);
            assert!(!g.can_block(d, id))
        }
        "Incendiary Oracle" => a().body(id, 1, 0),
        "Kels, Fight Fixer" => {
            let z = a();
            z.gain(id, Indestructible);
            z.draw(A, 1)
        }
        "Loxodon Lifechanter" => a().body(id, 40, 40),
        "Nemata, Primeval Warden" => {
            a().body(id, 2, 2);
            an(1).draw(A, 1)
        }
        "Pyrewild Shaman" => {
            atk(&mut g, b);
            let z = act(&g, id, Some(O(b)));
            z.body(b, 3, 1);
            let x = moved(&z.paid, id, Graveyard);
            let mut h = z.after;
            until(&mut h, |x| x.step == Step::Main2 && quiet(x));
            moved(&h, x, Hand);
        }
        "Radha, Heart of Keld" => a().body(id, 18, 18),
        "Sandals of Abdallah" => {
            let mut h = at(b).after;
            assert!(!h.can_block(t, b));
            let kill = h.create_card(A, db.get("Murder").unwrap(), Hand);
            h.refresh();
            go(&mut h, Action::cast(kill, vec![O(b)]));
            settle(&mut h);
            moved(&h, id, Graveyard);
        }
        "The Master, Mesmerist" => {
            let z = at(e);
            z.gain(e, Skulk);
            assert!(!z.after.can_block(b, e))
        }
        "Vectis Agents" => {
            let z = a();
            z.body(id, -2, 0);
            assert!(!z.after.can_block(t, id))
        }
        "Zedruu the Greathearted" => {
            let z = at(b);
            assert_eq!(z.after.obj(b).controller, B);
            let h = advance(&advance(&z.after));
            assert_eq!((h.player(A).life, h.player(A).library.len()), (41, 22))
        }
        "Along the Crooked Way" => {
            let z = a();
            z.gain(u, Menace);
            assert!(!has(&z.after, b, Menace))
        }
        "Battle Cry Goblin" => {
            let z = a();
            for c in [u, id] {
                z.gain(c, Haste);
                z.body(c, 1, 0)
            }
            z.body(b, 0, 0)
        }
        "Goro-Goro, Disciple of Ryusei" => {
            let z = a();
            for c in [u, b, id] {
                z.gain(c, Haste)
            }
            assert!(!legal(&g, id, 1));
            seed(&mut g, b, "P1P1", 1);
            atk(&mut g, b);
            activate(&g, id, 1, None, 0).tokens(A, 1, "Dragon", Some((5, 5)), false, &[Flying])
        }
        "Hakoda, Selfless Commander" => {
            let z = a();
            moved(&z.paid, id, Graveyard);
            for c in [b, r, m] {
                z.body(c, 0, 5);
                z.gain(c, Indestructible)
            }
            z.body(t, 0, 0)
        }
        "Haldir, Lórien Lieutenant" => {
            let z = a();
            z.gain(u, Vigilance);
            z.body(u, 3, 3);
            z.body(b, 0, 0);
            z.body(id, 0, 0)
        }
        "Insatiable Frugivore" => {
            let z = activate(&g, id, 0, None, 2);
            z.gain(u, Menace);
            z.body(b, 2, 0);
            z.body(t, 0, 0)
        }
        "Night of the Sweets' Revenge" => {
            let z = a();
            moved(&z.paid, id, Graveyard);
            z.body(u, 1, 1);
            z.body(b, 1, 1);
            z.body(t, 0, 0)
        }
        "Purphoros, God of the Forge" => {
            let z = a();
            for c in [u, b, m] {
                z.body(c, 1, 0)
            }
            z.body(t, 0, 0)
        }
        "Ran and Shaw" => {
            let z = a();
            for c in [u, id] {
                z.body(c, 2, 0)
            }
            z.body(b, 0, 0)
        }
        "Silk, Web Weaver" => {
            let z = a();
            for c in [u, b, m, id] {
                z.body(c, 2, 2);
                z.gain(c, Vigilance)
            }
            z.body(t, 0, 0)
        }
        "Wispdrinker Vampire" => {
            let z = a();
            for c in [u, b, m] {
                z.gain(c, Deathtouch);
                z.gain(c, Lifelink)
            }
            assert!(!has(&z.after, r, Deathtouch))
        }
        "Cavern of Souls" | "Unclaimed Territory" | "Secluded Courtyard" | "Pillar of Origins" => {
            constrained(&g, id, 1, n != "Pillar of Origins")
        }
        "Adherent's Heirloom" => {
            constrained(&g, id, 1, false);
            assert_eq!(g.player(A).hand.len(), 5);
            let c = *g.player(A).hand.last().unwrap();
            assert!(g.obj(c).card.types.has(CardType::Creature))
        }
        "Arid Archway" => {
            assert!(g.obj(id).tapped);
            assert_eq!(g.player(A).hand.len(), 5);
            mana(&advance(&advance(&g)), id, "CC")
        }
        "Chronatog Totem" => {
            mana(&g, id, "U");
            assert!(!legal(&g, id, 1));
            let z = a();
            assert_eq!(pt(&z.after, id), (1, 2));
            let h = activate(&z.after, id, 1, None, 0);
            h.body(id, 3, 3);
            assert!(!legal(&h.after, id, 1));
            assert_eq!(advance(&advance(&h.after)).active, B)
        }
        "Circle of Elders" => {
            mana(&g, id, "CCC");
            let (h, i) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"] = json!([n])
            });
            mana(&h, i, "")
        }
        "Crowded Crypt" => {
            mana(&g, id, "B");
            seed(&mut g, id, "CORPSE", 2);
            let z = act(&g, id, None);
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 2, "Zombie", Some((2, 2)), false, &[Decayed])
        }
        "Crystal Skull, Isu Spyglass" => {
            mana(&g, id, "U");
            let top = *g.player(A).library.last().unwrap();
            let q = g.legal_actions_of_card(A, top).into_iter().next().unwrap();
            go(&mut g, q);
            settle(&mut g);
            assert_eq!(g.player(A).library.len(), 24)
        }
        "Dragonweave Tapestry" => {
            mana(&g, id, "W U B R G");
            assert!(g.player(A).library.len() == 34)
        }
        "Echoing Deeps" => {
            let (h, i) = fixture(db, n, "battlefield", |_| {});
            mana(&h, i, "C");
            assert!(g.obj(id).tapped && g.characteristics(id).types.has_subtype("Island"))
        }
        "Eden, Seat of the Sanctum" => {
            mana(&g, id, "C");
            let z = a();
            moved(&z.after, id, Graveyard);
            assert_eq!(z.after.player(A).library.len(), 22);
            assert_eq!(z.after.player(A).hand.len(), 5)
        }
        "Edgewall Inn" => {
            let test=mtg_engine::CardDb::from_texts(["Name:Test Adventure\nManaCost:G\nTypes:Creature Human\nPT:1/1\nAlternateMode:Adventure\nALTERNATE\nName:Test Story\nManaCost:G\nTypes:Instant Adventure\nA:SP$ Draw | NumCards$ 1"]).get("Test Adventure").unwrap();
            g.create_card(A, test, Graveyard);
            g.refresh();
            assert!(g.obj(id).tapped);
            let h = advance(&advance(&g));
            mana(&h, id, "W");
            let z = act(&h, id, None);
            moved(&z.paid, id, Graveyard);
            moved(&z.after, h.player(A).graveyard[7], Hand);
        }
        "Everflowing Chalice" => {
            seed(&mut g, id, "CHARGE", 3);
            mana(&g, id, "CCC")
        }
        "Exploding Barrel" => {
            mana(&g, id, "W U B R G");
            let z = at(t);
            moved(&z.paid, id, Graveyard);
            moved(&z.after, t, Graveyard);
            let action = g
                .legal_mana_actions(A, &|o| o == id)
                .into_iter()
                .next()
                .unwrap();
            go(&mut g, action);
            settle(&mut g);
            assert_eq!(count(&g, id, "PRESSURE"), 1)
        }
        "Fountainport" => {
            mana(&g, id, "C");
            let z = an(1);
            z.tokens(A, 1, "Fish", Some((1, 1)), false, &[]);
            assert_eq!(z.paid.player(A).life, 39);
            let h = an(2);
            h.tokens(A, 1, "Treasure", None, false, &[]);
            act(&advance(&advance(&h.after)), id, None).draw(A, 1)
        }
        "Gathering Place" | "Gleaming Bastion" => {
            mana(
                &g,
                id,
                if n == "Gathering Place" {
                    "C W G"
                } else {
                    "C W U"
                },
            );
            let (h, i) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"] = json!([n])
            });
            mana(&advance(&advance(&h)), i, "C")
        }
        "Hellion Crucible" => {
            mana(&g, id, "C");
            a().counters(id, "PRESSURE", 1);
            assert!(!legal(&g, id, 1));
            seed(&mut g, id, "PRESSURE", 2);
            let z = activate(&g, id, 1, None, 0);
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 1, "Hellion", Some((4, 4)), false, &[Haste])
        }
        "Heraldic Banner" => {
            mana(&g, id, "W");
            assert_eq!(pt(&g, field(&g, A, "Savannah Lions")), (3, 1));
            assert_eq!(pt(&g, b), (2, 2))
        }
        "Herd Heirloom" => {
            constrained(&g, id, 1, false);
            let z = at(r);
            z.gain(r, Trample);
            let mut h = z.after;
            atk(&mut h, r);
            until(&mut h, |x| x.step == Step::Main2 && quiet(x));
            assert_eq!(h.player(A).library.len(), 23)
        }
        "Inventors' Fair" | "Maelstrom of the Spirit Dragon" => {
            if n.starts_with("Mael") {
                constrained(&g, id, 1, true)
            } else {
                mana(&g, id, "C");
                assert_eq!(advance(&advance(&g)).player(A).life, 41)
            }
            let z = a();
            moved(&z.paid, id, Graveyard);
            let p = z.after.player(A);
            assert_eq!(p.hand.len(), 5);
            assert_eq!(
                z.after.obj(*p.hand.last().unwrap()).card.name,
                if n.starts_with("Mael") {
                    "Shivan Dragon"
                } else {
                    "Memnite"
                }
            )
        }
        "Lantern of Revealing" => {
            mana(&g, id, "W U B R G");
            let z = a();
            let c = moved(&z.after, *g.player(A).library.last().unwrap(), Battlefield);
            assert!(z.after.obj(c).tapped)
        }
        "Mirrex" => {
            mana(&g, id, "C W U B R G");
            mana(&advance(&advance(&g)), id, "C");
            a().tokens(A, 1, "Mite", Some((1, 1)), false, &[])
        }
        "Nykthos, Shrine to Nyx" => mana(&g, id, "C GGG"),
        "Patchwork Banner" => {
            mana(&g, id, "W U B R G");
            assert_eq!(pt(&g, u), (2, 2))
        }
        "River of Tears" => {
            mana(&g, id, "U");
            mana(&play(&g, g.player(A).hand[1]), id, "B")
        }
        "Secret Tunnel" => {
            mana(&g, id, "C");
            let z = at(b);
            assert!(!z.after.can_block(t, b) && !z.after.can_block(t, u) && z.after.can_block(t, m))
        }
        "Shang-Chi, Master of Kung Fu" => constrained(&g, id, 2, false),
        "Svogthos, the Restless Tomb" => animation(db, n, "C", (3, 3), "Zombie", None),
        "Talon Gates of Madara" => {
            mana(&g, id, "C W U B R G");
            let (h, i) = fixture(db, n, "hand", |_| {});
            let z = act(&h, i, None);
            moved(&z.after, i, Battlefield);
        }
        "Temple of the Dragon Queen" => {
            assert!(!g.obj(id).tapped);
            mana(&advance(&advance(&g)), id, "W")
        }
        "The Lion-Turtle" => {
            assert_eq!(g.player(A).life, 43);
            mana(&advance(&advance(&g)), id, "W U B R G")
        }
        "The Monumental Facade" => {
            mana(&g, id, "C");
            assert_eq!(count(&g, id, "OIL"), 2);
            let z = at(b);
            z.counters(b, "OIL", 1);
            assert_eq!(count(&z.paid, id, "OIL"), 1)
        }
        "The Warring Triad" => {
            assert!(!g.is_creature(id));
            let z = ap();
            assert_eq!(z.after.player(B).pool.counts().iter().sum::<u32>(), 1);
            assert!(z.after.is_creature(id))
        }
        "Throne of Eldraine" => {
            let q = g
                .legal_mana_actions(A, &|o| o == id)
                .into_iter()
                .next()
                .unwrap();
            an(0).draw(A, 2);
            go(&mut g, q);
            settle(&mut g);
            assert_eq!(g.player(A).pool.counts(), [4, 0, 0, 0, 0, 0]);
            assert_eq!(g.player(A).pool.free_counts(), [0; 6])
        }
        "Undermountain Adventurer" => mana(&g, id, "GG"),
        "Vault of Champions" => {
            assert!(g.obj(id).tapped);
            mana(&advance(&advance(&g)), id, "W B")
        }
        "Assemble the Entmoot" => {
            let c = field(&g, A, "Serra Ascendant");
            hit(&mut g, c);
            act(&g, id, None).tokens(A, 3, "Treefolk", Some((6, 6)), true, &[Reach])
        }
        "Baru, Fist of Krosa" => a().tokens(A, 1, "Wurm", Some((18, 18)), false, &[]),
        "Essence Anchor" => {
            assert!(!legal(&g, id, 0));
            let c = g.player(A).graveyard[0];
            change(&mut g, c, Exile);
            act(&g, id, None).tokens(A, 1, "Zombie", Some((2, 2)), false, &[])
        }
        "Heliod, God of the Sun" => a().tokens(A, 1, "Cleric", Some((2, 1)), false, &[]),
        "June, Bounty Hunter" => {
            let z = a();
            z.tokens(A, 1, "Clue", None, false, &[]);
            assert_eq!(
                size(&z.paid, A, CardType::Creature) + 1,
                size(&g, A, CardType::Creature)
            )
        }
        "Jungle Patrol" => {
            let z = a();
            z.tokens(A, 1, "Wall", Some((0, 1)), false, &[Defender]);
            let mut h = z.after;
            let q = h
                .legal_mana_actions(A, &|i| i == id)
                .into_iter()
                .next()
                .unwrap();
            go(&mut h, q);
            settle(&mut h);
            assert_eq!(h.player(A).pool.counts()[3], 1);
            assert_eq!(h.battlefield.len(), g.battlefield.len())
        }
        "Kasmina, Enigmatic Mentor" => {
            let z = a();
            z.tokens(A, 1, "Wizard", Some((2, 2)), false, &[]);
            z.draw(A, 1);
            assert_eq!(z.after.player(A).hand.len(), 4);
            assert_eq!(count(&z.paid, id, "LOYALTY"), 3)
        }
        "Kemba, Kha Enduring" => {
            let z = a();
            let h = z.after;
            let c = *h
                .battlefield
                .iter()
                .find(|&&i| h.obj(i).token && h.characteristics(i).types.has_subtype("Cat"))
                .unwrap();
            assert_eq!(pt(&h, c), (4, 3))
        }
        "Lita, Mechanical Engineer" => a().tokens(A, 1, "Vehicle", None, false, &[Flying]),
        "Luminarch Ascension" => {
            assert!(!legal(&g, id, 0));
            seed(&mut g, id, "QUEST", 4);
            act(&g, id, None).tokens(A, 1, "Angel", Some((4, 4)), false, &[Flying])
        }
        "Maskwood Nexus" => {
            assert!(has(&g, b, Changeling));
            a().tokens(A, 1, "Shapeshifter", Some((2, 2)), false, &[])
        }
        "Pentavus" => {
            let z = a();
            z.tokens(A, 1, "Pentavite", Some((1, 1)), false, &[Flying]);
            assert_eq!(count(&z.paid, id, "P1P1"), 4);
            activate(&z.after, id, 1, None, 0).counters(id, "P1P1", 1)
        }
        "Piper of the Swarm" => {
            a().tokens(A, 1, "Rat", Some((1, 1)), false, &[Menace]);
            let z = activate(&g, id, 1, Some(O(t)), 0);
            assert_eq!(z.after.obj(t).controller, A);
            assert_eq!(
                size(&z.paid, A, CardType::Creature) + 3,
                size(&g, A, CardType::Creature)
            )
        }
        "Pippin, Warden of Isengard" => {
            for _ in 0..4 {
                let z = act(&g, id, None);
                z.tokens(A, 1, "Food", None, false, &[]);
                g = advance(&advance(&z.after))
            }
            let z = activate(&g, id, 1, None, 0);
            z.body(b, 3, 3);
            z.body(id, 0, 0);
            z.gain(b, Haste)
        }
        "Quest for the Gravelord" => {
            assert!(!legal(&g, id, 0));
            seed(&mut g, id, "QUEST", 3);
            act(&g, id, None).tokens(A, 1, "Giant", Some((5, 5)), false, &[])
        }
        "Skycat Sovereign" => {
            let z = a();
            z.tokens(A, 1, "Bird", Some((1, 1)), false, &[Flying]);
            z.body(id, 1, 1)
        }
        "Speaker of the Heavens" => {
            life(&mut g, 26);
            assert!(!legal(&g, id, 0));
            life(&mut g, 27);
            act(&g, id, None).tokens(A, 1, "Angel", Some((4, 4)), false, &[Flying])
        }
        "Temur Monument" => {
            assert_eq!(g.player(A).hand.len(), 5);
            a().tokens(A, 1, "Elephant", Some((5, 5)), false, &[])
        }
        "Vitu-Ghazi Guildmage" => {
            let z = a();
            z.tokens(A, 1, "Centaur", Some((3, 3)), false, &[]);
            activate(&z.after, id, 1, None, 0).tokens(A, 1, "Centaur", Some((3, 3)), false, &[])
        }
        "Wolfwillow Haven" => a().tokens(A, 1, "Wolf", Some((2, 2)), false, &[]),
        "Wurmweaver Coil" => {
            assert_eq!(pt(&g, b), (8, 8));
            let z = a();
            z.tokens(A, 1, "Wurm", Some((6, 6)), false, &[]);
            assert_eq!(pt(&z.after, b), (2, 2))
        }
        "Chimeric Mass" => {
            seed(&mut g, id, "CHARGE", 3);
            let h = act(&g, id, None).after;
            assert_eq!(pt(&h, id), (3, 3));
            assert!(!advance(&h).is_creature(id))
        }
        "Dropkick Bomber" => {
            let z = at(u);
            z.gain(u, Flying);
            let mut h = z.after;
            atk(&mut h, u);
            until(&mut h, |v| v.step == Step::Main2 && quiet(v));
            moved(&h, u, Graveyard);
        }
        "Fendeep Summoner" => {
            let h = at(field(&g, A, "Swamp")).after;
            let v: Vec<_> = h
                .battlefield
                .iter()
                .filter(|&&c| h.is_creature(c) && h.characteristics(c).types.has_subtype("Swamp"))
                .collect();
            assert!(!v.is_empty());
            for &c in v {
                assert_eq!(pt(&h, c), (3, 5));
                assert!(h.characteristics(c).types.has_subtype("Treefolk"))
            }
        }
        "Genju of the Falls" | "Genju of the Realm" | "Genju of the Spires" => {
            let c = field(
                &g,
                A,
                if n.ends_with("Spires") {
                    "Mountain"
                } else {
                    "Island"
                },
            );
            let z = a();
            assert_eq!(
                pt(&z.after, c),
                if n.ends_with("Spires") {
                    (6, 1)
                } else if n.ends_with("Falls") {
                    z.gain(c, Flying);
                    (3, 2)
                } else {
                    z.gain(c, Trample);
                    (8, 12)
                }
            );
            assert!(!advance(&z.after).is_creature(c));
            let mut h = z.after;
            change(&mut h, c, Graveyard);
            assert!(h.player(A).hand.iter().any(|&x| h.obj(x).card.name == n))
        }
        "Memnarch" => {
            let z = at(b);
            assert!(z.after.characteristics(b).is(CardType::Artifact));
            assert_eq!(
                activate(&g, id, 1, Some(O(e)), 0).after.obj(e).controller,
                A
            )
        }
        "Mild-Mannered Librarian" => {
            let z = a();
            z.draw(A, 1);
            z.body(id, 2, 2);
            assert!(z.after.characteristics(id).types.has_subtype("Werewolf"));
            assert!(!legal(&z.after, id, 0))
        }
        "Opal Acrolith" => {
            let mut h = advance(&g);
            let c = h.player(B).hand[3];
            go(&mut h, Action::cast(c, vec![]));
            settle(&mut h);
            assert_eq!(pt(&h, id), (2, 4));
            let h = act(&advance(&h), id, None).after;
            assert!(!h.is_creature(id) && h.characteristics(id).is(CardType::Enchantment))
        }
        "Werewolf Pack Leader" => {
            let z = a();
            assert_eq!(pt(&z.after, id), (5, 3));
            z.gain(id, Trample);
            assert!(!z.after.characteristics(id).types.has_subtype("Human"))
        }
        "Woodwraith Corrupter" => {
            let c = field(&g, A, "Forest");
            let z = at(c);
            assert_eq!(pt(&z.after, c), (4, 4));
            assert!(advance(&z.after)
                .characteristics(c)
                .types
                .has_subtype("Horror"))
        }
        "Balustrade Wurm" | "Salvage Titan" | "Skeleton Crew" => {
            let z = a();
            if n == "Salvage Titan" {
                moved(&z.after, id, Hand);
                assert_eq!(
                    z.paid.player(A).graveyard.len() + 3,
                    g.player(A).graveyard.len()
                )
            } else {
                let c = moved(&z.after, id, Battlefield);
                if n == "Skeleton Crew" {
                    assert!(z.after.obj(c).tapped)
                } else {
                    assert_eq!(count(&z.after, c, "FINALITY"), 1)
                }
            }
        }
        "Belbe's Portal" => {
            assert_eq!(a().after.player(A).hand.len(), 4);
        }
        "Conversion Chamber" => {
            let z = at(art);
            moved(&z.after, art, Exile);
            z.counters(id, "CHARGE", 1);
            activate(&advance(&advance(&z.after)), id, 1, None, 0).tokens(
                A,
                1,
                "Golem",
                Some((3, 3)),
                false,
                &[],
            )
        }
        "Dark Impostor" | "Patchwork Crawler" => {
            let c = if n.starts_with("Dark") { t } else { gy };
            let z = at(c);
            moved(&z.after, c, Exile);
            z.body(id, 1, 1)
        }
        "Drafna, Founder of Lat-Nam" => {
            moved(&at(m).after, m, Hand);
            let c = g.player(A).hand[2];
            go(&mut g, Action::cast(c, vec![]));
            let z = activate(&g, id, 1, None, 0);
            z.tokens(A, 1, "Construct", Some((1, 1)), false, &[])
        }
        "Dreams of the Dead" => {
            let mut h = at(gy).after;
            let c = moved(&h, gy, Battlefield);
            change(&mut h, c, Graveyard);
            moved(&h, c, Exile);
        }
        "Gate to the Afterlife" => {
            let c = example(
                &mut g,
                "Name:God-Pharaoh's Gift\nManaCost:7\nTypes:Artifact",
                Graveyard,
            );
            let z = act(&g, id, None);
            moved(&z.paid, id, Graveyard);
            moved(&z.after, c, Battlefield);
        }
        "Grinning Totem" => {
            let z = ap();
            moved(&z.paid, id, Graveyard);
            assert_eq!(z.after.player(B).library.len(), 23);
            let h = advance(&advance(&z.after));
            assert_eq!(h.player(B).graveyard.len(), 3)
        }
        "Gustha's Scepter" => {
            let z = a();
            let c = moved(&z.after, g.player(A).hand[0], Exile);
            let h = activate(&advance(&advance(&z.after)), id, 1, None, 0);
            moved(&h.after, c, Hand);
        }
        "Holistic Wisdom" => {
            let z = at(gy);
            moved(&z.paid, g.player(A).hand[0], Exile);
            moved(&z.after, gy, Hand);
        }
        "Hunting Kavu" => {
            enemy(&mut g, t);
            let z = act(&g, id, Some(O(t)));
            for c in [id, t] {
                moved(&z.after, c, Exile);
            }
        }
        "Ivory Gargoyle" => {
            moved(&a().after, id, Exile);
            change(&mut g, id, Graveyard);
            let h = advance(&advance(&g));
            field(&h, A, n);
            assert_eq!(h.player(A).library.len(), 24)
        }
        "Liliana the Repentant" => {
            let z = at(gy);
            moved(&z.after, gy, Battlefield);
            z.counters(id, "P1P1", 1);
            assert!(!legal(&z.after, id, 0))
        }
        "Mercenary Informer" | "Rebel Informer" => {
            let z = at(u);
            assert_eq!(moved(&z.after, u, Library), z.after.player(A).library[0]);
            let black = n == "Mercenary Informer";
            let spell = if black {
                "Murder"
            } else {
                "Swords to Plowshares"
            };
            let c = g.create_card(A, db.get(spell).unwrap(), Hand);
            g.refresh();
            assert!(g.check_action(A, &Action::cast(c, vec![O(t)])).is_ok());
            assert!(g.check_action(A, &Action::cast(c, vec![O(id)])).is_err())
        }
        "Meticulous Excavation" | "Portal of Sanctuary" | "Stalking Yeti" => {
            let c = if n == "Stalking Yeti" { id } else { b };
            let z = if c == id { a() } else { at(c) };
            moved(&z.after, c, Hand);
        }
        "Muse Vessel" => {
            let z = ap();
            let c = moved(&z.after, g.player(B).hand[0], Exile);
            let h = activate(&z.after, id, 1, None, 0).after;
            assert!(!h.legal_actions_of_card(A, c).is_empty())
        }
        "Myr Welder" => {
            let c = g.create_card(A, db.get("Sol Ring").unwrap(), Graveyard);
            g.refresh();
            let z = act(&g, id, Some(O(c)));
            moved(&z.after, c, Exile);
            mana(&advance(&advance(&z.after)), id, "CC")
        }
        "Negative Zone Portal" => {
            let z = at(their);
            moved(&z.after, their, Exile);
            z.draw(A, 1);
            let h = at(g.player(B).graveyard[1]);
            h.draw(A, 0)
        }
        "Oviya, Automech Artisan" => {
            let z = a();
            let c = moved(&z.after, g.player(A).hand[0], Battlefield);
            assert_eq!(pt(&z.after, c), (3, 3))
        }
        "Quest for the Holy Relic" => {
            assert!(!legal(&g, id, 0));
            seed(&mut g, id, "QUEST", 5);
            let z = act(&g, id, None);
            let c = moved(&z.after, *g.player(A).library.last().unwrap(), Battlefield);
            assert!(z.after.obj(c).attached_to.is_some())
        }
        "Quest for the Necropolis" => {
            let z = at(their);
            moved(&z.paid, id, Graveyard);
            let c = moved(&z.after, their, Battlefield);
            assert_eq!(z.after.obj(c).controller, A)
        }
        "Ruthless Technomancer" => {
            let z = activate(&g, id, 0, Some(O(gy)), 2);
            moved(&z.after, gy, Battlefield);
            assert_eq!(
                size(&z.paid, A, CardType::Artifact) + 2,
                size(&g, A, CardType::Artifact)
            )
        }
        "Shifty Doppelganger" => {
            let z = a();
            let c = moved(&z.after, g.player(A).hand[0], Battlefield);
            assert!(has(&z.after, c, Haste));
            let h = advance(&z.after);
            moved(&h, c, Graveyard);
            field(&h, A, n);
        }
        "Sisay, Weatherlight Captain" => {
            moved(
                &a().after,
                *g.player(A).library.last().unwrap(),
                Battlefield,
            );
        }
        "Skarrgan Firebird" => {
            assert!(!legal(&g, id, 0));
            hit(&mut g, b);
            moved(&act(&g, id, None).after, id, Hand);
        }
        "Soul Stair Expedition" => {
            seed(&mut g, id, "QUEST", 3);
            let z = act(&g, id, Some(O(gy)));
            moved(&z.after, gy, Hand);
            moved(&z.paid, id, Graveyard);
        }
        "Stenn, Paranoid Partisan" => {
            let z = a();
            let c = moved(&z.after, id, Exile);
            moved(&advance(&z.after), c, Battlefield);
        }
        "The Masters of Evil" => {
            let c = example(
                &mut g,
                "Name:Test Plan\nManaCost:2 B\nTypes:Enchantment Plan",
                Library,
            );
            let z = act(&g, id, None);
            moved(&z.paid, id, Graveyard);
            moved(&z.after, c, Hand);
        }
        "Vat of Rebirth" => {
            assert!(!legal(&g, id, 0));
            seed(&mut g, id, "OIL", 4);
            let z = act(&g, id, Some(O(gy)));
            moved(&z.after, gy, Battlefield);
            assert_eq!(count(&z.paid, id, "OIL"), 0)
        }
        "Haystack" | "Vanishing" | "Vodalian Illusionist" => {
            let z = if n == "Vanishing" { a() } else { at(b) };
            assert!(z.after.is_phased_out(b));
            assert!(!advance(&advance(&z.after)).is_phased_out(b))
        }
        "Aboshan, Cephalid Emperor" => {
            let z = at(d);
            assert!(z.after.obj(d).tapped && [id, u].iter().any(|&c| z.after.obj(c).tapped));
            let h = an(1).after;
            for c in [b, t, u, id, m, e, d] {
                assert_eq!(h.obj(c).tapped, c != d)
            }
        }
        "Suus Mahna Practitioner" | "Thassa, Deep-Dwelling" => assert!(at(t).after.obj(t).tapped),
        "Chimeric Idol" => {
            let z = a();
            assert_eq!(pt(&z.after, id), (3, 3));
            for &c in &g.battlefield {
                if g.characteristics(c).is(CardType::Land) {
                    assert_eq!(z.after.obj(c).tapped, g.obj(c).controller == A)
                }
            }
            assert!(!advance(&z.after).is_creature(id))
        }
        "Beguiler of Wills"
        | "Empress Galina"
        | "Captivating Crew"
        | "Captivating Vampire"
        | "Rubinia Soulsinger"
        | "Helm of Possession"
        | "Cytoplast Manipulator" => {
            let c = if n == "Empress Galina" {
                field(&g, B, "Isamaru, Hound of Konda")
            } else {
                t
            };
            if n == "Captivating Crew" {
                tapped(&mut g, c)
            }
            if n == "Cytoplast Manipulator" {
                g = advance(&advance(&g));
                seed(&mut g, c, "P1P1", 1)
            }
            let z = act(&g, id, Some(O(c)));
            assert_eq!(z.after.obj(c).controller, A);
            match n {
                "Captivating Crew" => {
                    z.gain(c, Haste);
                    assert!(!z.after.obj(c).tapped);
                    assert_eq!(advance(&z.after).obj(c).controller, B)
                }
                "Captivating Vampire" => {
                    assert!(z.after.characteristics(c).types.has_subtype("Vampire"));
                    assert_eq!(
                        z.paid
                            .battlefield
                            .iter()
                            .filter(|&&i| z.paid.obj(i).tapped)
                            .count(),
                        5
                    )
                }
                "Rubinia Soulsinger" | "Helm of Possession" | "Cytoplast Manipulator" => {
                    let mut h = z.after;
                    change(&mut h, id, Graveyard);
                    assert_eq!(h.obj(c).controller, B)
                }
                _ => assert_eq!(advance(&z.after).obj(c).controller, A),
            }
        }
        "Fruitcake Elemental" | "Jinxed Ring" => {
            let z = ap();
            assert_eq!(z.after.obj(id).controller, B);
            if n == "Fruitcake Elemental" {
                assert_eq!(advance(&advance(&z.after)).player(B).life, 33)
            } else {
                assert_eq!(
                    size(&z.paid, A, CardType::Creature) + 1,
                    size(&g, A, CardType::Creature)
                )
            }
        }
        "Basandra, Battle Seraph" | "Instigator" => {
            let h = if n == "Instigator" {
                act(&g, id, Some(P(A))).after
            } else {
                at(b).after
            };
            assert!(h.must_attack(b));
            assert_eq!(h.must_attack(r), n == "Instigator");
            assert!(!advance(&h).must_attack(b))
        }
        "Laurine, the Diversion" | "Bloodboil Sorcerer" | "Red Death, Shipwrecker" => {
            let z = at(t);
            if n.starts_with("Red Death") {
                z.draw(B, 1);
                assert_eq!(z.after.player(A).pool.counts()[3], 1)
            }
            let h = advance(&z.after);
            assert!(h.must_attack(t));
            assert!(!h.must_attack(d) && !advance(&h).must_attack(t))
        }
        "Duct Crawler"
        | "Kozilek's Pathfinder"
        | "Screeching Griffin"
        | "Shrewd Hatchling"
        | "Spin Engine"
        | "Burning-Tree Bloodscale" => {
            let z = at(d);
            assert!(
                g.can_block(d, id)
                    && !z.after.can_block(d, id)
                    && z.after.can_block(d, b)
                    && advance(&z.after).can_block(d, id)
            );
            if n.starts_with("Burning") {
                let h = activate(&g, id, 1, Some(O(t)), 0).after;
                assert_eq!(h.required_blocks(&[t, d], &[id]), vec![(t, id)])
            }
        }
        "Mortipede" | "Lurking Arynx" | "Sisters of Stone Death" => {
            let mut h = if n == "Mortipede" {
                a().after
            } else {
                at(t).after
            };
            atk(&mut h, id);
            until(&mut h, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            if n == "Mortipede" {
                assert!(h
                    .clone()
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(t, id)]
                        }
                    )
                    .is_err());
                go(
                    &mut h,
                    Action::DeclareBlockers {
                        blocks: vec![(t, id), (d, id), (e, id)],
                    },
                );
            }
            if n.starts_with("Sisters") {
                until(&mut h, |h| {
                    matches!(h.pending(), Decision::DeclareBlockers { .. })
                });
                go(
                    &mut h,
                    Action::DeclareBlockers {
                        blocks: vec![(t, id)],
                    },
                );
                settle(&mut h);
                let z = activate(&h, id, 1, Some(O(t)), 0);
                let x = moved(&z.after, t, Exile);
                let q = activate(&z.after, id, 2, None, 0);
                let c = moved(&q.after, x, Battlefield);
                assert_eq!(q.after.obj(c).controller, A)
            }
        }
        "Gingerbrute"
        | "Resilient Roadrunner"
        | "Tin Street Dodger"
        | "Varchild's Crusader"
        | "Verdant Outrider" => {
            let z = a();
            assert!(
                g.can_block(t, id)
                    && !z
                        .after
                        .can_block(if n == "Verdant Outrider" { e } else { t }, id)
            );
            if n == "Verdant Outrider" {
                assert!(z.after.can_block(t, id))
            } else {
                let c = field(
                    &g,
                    B,
                    if matches!(n, "Gingerbrute" | "Resilient Roadrunner") {
                        "Raging Goblin"
                    } else {
                        "Wall of Wood"
                    },
                );
                assert!(z.after.can_block(c, id))
            }
            if n == "Gingerbrute" {
                an(1).life(A, 3)
            }
            if n.starts_with("Varchild") {
                moved(&advance(&z.after), id, Graveyard);
            }
        }
        "Key to the City"
        | "Soratami Mirror-Guard"
        | "The Destined Thief"
        | "Splinter, Radical Rat"
        | "Zhuge Jin, Wu Strategist"
        | "Wedding Invitation"
        | "K-9, Mark I"
        | "Runed Arch" => {
            let c = if n == "K-9, Mark I" {
                field(&g, A, "Isamaru, Hound of Konda")
            } else {
                u
            };
            let z = if n == "Runed Arch" {
                activate(&g, id, 0, Some(O(c)), 2)
            } else {
                at(c)
            };
            assert!(!z.after.can_block(t, c) && advance(&z.after).can_block(t, c));
            if n == "Wedding Invitation" {
                z.gain(u, Lifelink)
            }
            if n == "Runed Arch" {
                assert_eq!(
                    [b, m, u]
                        .into_iter()
                        .filter(|&i| !z.after.can_block(t, i))
                        .count(),
                    2
                )
            }
        }
        "Tower of Coireall" => {
            let w = field(&g, B, "Wall of Wood");
            assert!(
                g.can_block(w, b) && !at(b).after.can_block(w, b) && at(b).after.can_block(t, b)
            )
        }
        "Chainer, Nightmare Adept" | "Magus of the Will" => {
            let z = a();
            assert!(!legal(&z.after, id, 0));
            assert!(
                g.legal_actions_of_card(A, gy).is_empty()
                    && !z.after.legal_actions_of_card(A, gy).is_empty()
            );
            if n.starts_with("Magus") {
                let mut h = z.after;
                change(&mut h, b, Graveyard);
                moved(&h, b, Exile);
            }
        }
        "Mistcaller" => {
            let mut h = a().after;
            change(&mut h, gy, Battlefield);
            moved(&h, gy, Exile);
        }
        "Serpent's Soul-Jar" => {
            change(&mut g, u, Graveyard);
            let c = moved(&g, g.obj(u).moved_to.unwrap(), Exile);
            let z = act(&g, id, None);
            assert_eq!(z.paid.player(A).life, 38);
            assert!(!z.after.legal_actions_of_card(A, c).is_empty())
        }
        "Aggressive Mining" => {
            let z = a();
            z.draw(A, 2);
            assert_eq!(size(&z.paid, A, CardType::Land), 17);
            assert!(!legal(&z.after, id, 0))
        }
        "Diary of Dreams" => {
            a().draw(A, 1);
            let spell = g.player(A).hand[3];
            go(&mut g, Action::cast(spell, vec![P(B)]));
            settle(&mut g);
            assert_eq!(count(&g, id, "PAGE"), 1);
            let z = act(&g, id, None);
            z.draw(A, 1);
            assert_eq!(
                z.paid
                    .battlefield
                    .iter()
                    .filter(|&&c| z.paid.obj(c).tapped)
                    .count(),
                6
            )
        }
        "Erebos, God of the Dead" => {
            let z = a();
            z.draw(A, 1);
            assert_eq!(z.paid.player(A).life, 38)
        }
        "Furnace Skullbomb" => {
            a().draw(A, 1);
            let z = activate(&g, id, 1, Some(O(b)), 0);
            z.draw(A, 1);
            z.counters(b, "OIL", 2)
        }
        "Gas Guzzler" | "Goblin Surveyor" | "Starting Column" | "Rising Chicane" => {
            let mut c = id;
            if n == "Goblin Surveyor" {
                change(&mut g, id, Graveyard);
                c = moved(&g, id, Graveyard)
            }
            for _ in 0..3 {
                if n != "Rising Chicane" {
                    assert!(!legal(&g, c, 0))
                }
                let spell = *g
                    .player(A)
                    .hand
                    .iter()
                    .find(|&&i| g.obj(i).card.name == "Shock")
                    .unwrap();
                go(&mut g, Action::cast(spell, vec![P(B)]));
                settle(&mut g);
                g = advance(&advance(&g))
            }
            if n == "Rising Chicane" {
                mana(&g, c, "C");
                atk(&mut g, b);
                assert_eq!(pt(&g, id), (2, 2))
            } else {
                let z = act(&g, c, None);
                if n == "Starting Column" {
                    mana(&g, c, "W U B R G");
                    z.draw(A, 2);
                    assert_eq!(
                        z.after.player(A).graveyard.len(),
                        z.paid.player(A).graveyard.len() + 1
                    )
                } else {
                    z.draw(A, 1)
                }
            }
        }
        "Krav, the Unredeemed" => {
            let z = activate(&g, id, 0, Some(P(B)), 2);
            z.draw(B, 2);
            z.life(B, 2);
            z.body(id, 2, 2)
        }
        "Loch Mare" => {
            let z = a();
            z.draw(A, 1);
            assert_eq!(count(&z.paid, id, "M1M1"), 2);
            let h = activate(&g, id, 1, Some(O(t)), 0);
            h.counters(t, "STUN", 1);
            assert!(h.after.obj(t).tapped)
        }
        "Loreseeker's Stone" => {
            let z = a();
            z.draw(A, 3);
            assert_eq!(
                z.paid
                    .battlefield
                    .iter()
                    .filter(|&&c| z.paid.obj(c).tapped)
                    .count(),
                8
            )
        }
        "Kitsa, Otterball Elite" | "Nivix Guildmage" | "League Guildmage" => {
            let z = a();
            z.draw(A, 1);
            let x = n == "League Guildmage";
            assert_eq!(z.after.player(A).hand.len(), 4 + x as usize);
            seed(&mut g, id, "P1P1", 2);
            let c = g.player(A).hand[3];
            go(&mut g, Action::cast(c, vec![P(B)]));
            let h = activate(&g, id, 1, None, x as u32);
            assert_eq!(h.after.player(B).life + h.after.player(A).life, 76)
        }
        "Chamber Sentry" => {
            let z = activate(&g, id, 0, Some(P(B)), 2);
            z.life(B, -2);
            change(&mut g, id, Graveyard);
            let c = moved(&g, id, Graveyard);
            moved(&activate(&g, c, 1, None, 0).after, c, Hand);
        }
        "Doom Cannon" => {
            let z = ap();
            z.life(B, -3);
            moved(&z.paid, u, Graveyard);
        }
        "Durkwood Tracker" => {
            enemy(&mut g, t);
            let z = act(&g, id, Some(O(t)));
            moved(&z.after, t, Graveyard);
            moved(&z.after, id, Graveyard);
        }
        "Geistflame Reservoir" => {
            let z = an(1);
            let c = moved(&z.after, top, Exile);
            assert!(!z.after.legal_actions_of_card(A, c).is_empty());
            seed(&mut g, id, "CHARGE", 3);
            activate(&g, id, 0, Some(P(B)), 3).life(B, -3)
        }
        "Goblin Bomb" => {
            assert!(!legal(&g, id, 0));
            seed(&mut g, id, "FUSE", 5);
            activate(&g, id, 0, Some(P(B)), 0).life(B, -20)
        }
        "Valleymaker" => {
            let z = at(t);
            assert_eq!(z.after.obj(t).damage, 3);
            let q = g
                .legal_mana_actions(A, &|o| o == id)
                .into_iter()
                .next()
                .unwrap();
            go(&mut g, q);
            settle(&mut g);
            assert_eq!(g.player(A).pool.counts()[4], 3)
        }
        "Vengeful Devil" => {
            assert!(!legal(&g, id, 0));
            change(&mut g, b, Graveyard);
            act(&g, id, Some(P(B))).life(B, -1)
        }
        "Voldaren Thrillseeker" => {
            let z = ap();
            moved(&z.paid, id, Graveyard);
            z.life(B, -pt(&g, id).0)
        }
        "Dune Chanter" => {
            let z = a();
            z.mill(A, 2);
            z.life(A, 1);
            assert!(g
                .characteristics(field(&g, A, "Island"))
                .types
                .has_subtype("Desert"))
        }
        "Font of Progress" => {
            seed(&mut g, id, "OIL", 3);
            act(&g, id, Some(P(B))).mill(B, 3)
        }
        "Saprazzan Breaker" => {
            let z = a();
            z.mill(A, 1);
            assert!(!z.after.can_block(t, id))
        }
        "Tasigur, the Golden Fang" => {
            let z = a();
            assert_eq!(z.after.player(A).library.len(), 22);
            let p = z.after.player(A);
            assert_eq!(p.hand.len(), 5);
            assert!(!z.after.obj(p.hand[4]).card.types.has(CardType::Land))
        }
        "Lantern of Insight" | "Madblind Mountain" | "Temporal Aperture" | "Magus of the Mind" => {
            let p = if n == "Lantern of Insight" { B } else { A };
            let z = if p == B { ap() } else { a() };
            let l = &z.after.player(p).library;
            assert_ne!(l, &g.player(p).library);
            if n == "Temporal Aperture" {
                assert!(!z
                    .after
                    .legal_actions_of_card(A, *l.last().unwrap())
                    .is_empty())
            }
            if n == "Magus of the Mind" {
                assert_eq!(l.len(), 23);
                let c = *g.player(A).library.iter().find(|x| !l.contains(x)).unwrap();
                let i = moved(&z.after, c, Exile);
                assert!(!z.after.legal_actions_of_card(A, i).is_empty())
            }
        }
        "Audacious Reshapers" => {
            let z = a();
            z.life(A, -4);
            moved(&z.after, g.player(A).library[20], Battlefield);
            assert_eq!(z.after.player(A).library.len(), 23);
            let (h, c) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["library"] = json!(["Forest", "Island"])
            });
            act(&h, c, None).life(A, -2)
        }
        "Goblin Machinist" => {
            let z = a();
            z.body(id, 3, 0);
            assert_ne!(*z.after.player(A).library.last().unwrap(), top)
        }
        "Hermit Druid" => {
            let z = a();
            moved(&z.after, top, Graveyard);
            moved(&z.after, next, Hand);
        }
        "Sacred Guide" => {
            let z = a();
            moved(&z.after, top, Exile);
            moved(&z.after, next, Hand);
        }
        "Skyserpent Seeker" => {
            let z = a();
            z.counters(id, "P1P1", 1);
            for c in [top, g.player(A).library[19]] {
                let i = moved(&z.after, c, Battlefield);
                assert!(z.after.obj(i).tapped)
            }
            assert!(!legal(&z.after, id, 0))
        }
        "Agent of Raffine" => {
            let z = ap();
            let c = *g.player(B).library.last().unwrap();
            moved(&z.after, c, Exile);
            assert_eq!(z.after.player(A).hand.len(), 5);
            assert_eq!(
                z.after.obj(z.after.player(A).hand[4]).card.name,
                g.obj(c).card.name
            )
        }
        "Gix, Yawgmoth Praetor" => {
            let z = activate(&g, id, 0, Some(P(B)), 2);
            assert_eq!(z.paid.player(A).hand.len(), 2);
            for &c in g.player(B).library.iter().rev().take(2) {
                let i = moved(&z.after, c, Exile);
                assert!(!z.after.legal_actions_of_card(A, i).is_empty())
            }
        }
        "Icon of Ancestry" => {
            let z = a();
            moved(&z.after, top, Hand);
            assert_eq!(pt(&g, u), (2, 2))
        }
        "Jar of Eyeballs" => {
            change(&mut g, b, Graveyard);
            assert_eq!(count(&g, id, "EYEBALL"), 2);
            let z = act(&g, id, None);
            assert_eq!(count(&z.paid, id, "EYEBALL"), 0);
            moved(&z.after, top, Hand);
        }
        "Mystic Forge" | "Precognition Field" | "Rona, Disciple of Gix" => {
            let z = a();
            moved(&z.after, top, Exile);
            if n == "Mystic Forge" {
                assert_eq!(z.paid.player(A).life, 39)
            }
        }
        "Orcish Librarian" => {
            let z = a();
            assert_eq!(z.after.player(A).library.len(), 20);
            assert_eq!(
                g.player(A)
                    .library
                    .iter()
                    .rev()
                    .take(8)
                    .filter(|&&c| z.after.obj(c).moved_to.is_some())
                    .count(),
                4
            )
        }
        "Gangrenous Zombies" => {
            let z = a();
            z.life(A, -1);
            z.life(B, -1);
            moved(&z.after, e, Graveyard);
            assert_eq!(z.after.obj(b).damage, 1)
        }
        "Harbinger of the Hunt" => {
            let z = a();
            assert_eq!(z.after.obj(b).damage, 1);
            assert_eq!(z.after.obj(d).damage, 0);
            let z = an(1);
            assert_eq!(z.after.obj(d).damage, 1);
            assert_eq!(z.after.obj(b).damage, 0)
        }
        "Hidden Stockpile" => {
            let z = a();
            assert_eq!(z.after.player(A).library[0], top);
            assert_eq!(
                size(&z.paid, A, CardType::Creature) + 1,
                size(&g, A, CardType::Creature)
            )
        }
        "Thrasios, Triton Hero" => {
            let z = a();
            assert_eq!(z.after.player(A).library[0], top);
            moved(&z.after, next, Hand);
        }
        "B'Elanna Torres, Scrapper" | "Glarb, Calamity's Augur" => {
            let z = a();
            z.mill(A, 2);
            if n.starts_with("B'") {
                z.counters(id, "P1P1", 2)
            }
        }
        "Ferrafor, Young Yew" | "Gilder Bairn" | "Vorel of the Hull Clade" => {
            if n == "Gilder Bairn" {
                tapped(&mut g, id)
            }
            seed(&mut g, b, "P1P1", 2);
            seed(&mut g, b, "OIL", 3);
            let z = act(&g, id, Some(O(b)));
            z.counters(b, "P1P1", 2);
            z.counters(b, "OIL", 3)
        }
        "Legion's Initiative" => {
            let mut h = a().after;
            let c = moved(&h, b, Exile);
            until(&mut h, |x| {
                matches!(x.pending(), Decision::DeclareAttackers { .. })
            });
            let i = moved(&h, c, Battlefield);
            assert!(has(&h, i, Haste))
        }
        "Stone of Erech" => {
            let z = ap();
            z.draw(A, 1);
            assert!(z.after.player(B).graveyard.is_empty());
            moved(&z.after, their, Exile);
        }
        "Aether Storm" => {
            let z = a();
            moved(&z.after, id, Graveyard);
            assert_eq!(z.paid.player(A).life, 36)
        }
        "Vindictive Flamestoker" => {
            let z = a();
            z.draw(A, 4);
            for &c in &g.player(A).hand {
                moved(&z.after, c, Graveyard);
            }
        }
        "Chainbreaker" | "Thrull Parasite" => {
            seed(&mut g, t, "M1M1", 2);
            let z = act(&g, id, Some(O(t)));
            z.counters(t, "M1M1", -1);
            if n == "Thrull Parasite" {
                assert_eq!(z.paid.player(A).life, 38)
            }
        }
        "Balan, Wandering Knight" => {
            let z = a();
            z.gain(id, DoubleStrike);
            for &i in &g.battlefield {
                if g.obj(i).card.name == "Bone Saw" && g.obj(i).controller == A {
                    assert_eq!(z.after.obj(i).attached_to, Some(id))
                }
            }
        }
        "Brass Squire" | "Kazuul's Toll Collector" => {
            let z = at(saw);
            let c = z.after.obj(saw).attached_to.unwrap();
            assert_eq!(z.after.obj(c).controller, A);
            if n != "Brass Squire" {
                assert_eq!(c, id)
            }
            z.body(c, 1, 0)
        }
        "Detainment Spell" | "Kjeldoran Pride" | "Stasis Cell" => {
            let z = at(t);
            assert_eq!(g.obj(id).attached_to, Some(b));
            assert_eq!(z.after.obj(id).attached_to, Some(t));
            if n == "Kjeldoran Pride" {
                z.body(b, -1, -2);
                z.body(t, 1, 2)
            }
            if n == "Stasis Cell" {
                let mut h = z.after;
                tapped(&mut h, t);
                assert!(advance(&h).obj(t).tapped)
            }
        }
        "Alchor's Tomb" | "Dream Coat" | "Wild Mongrel" => {
            let c = if n == "Wild Mongrel" { id } else { b };
            let z = if n == "Alchor's Tomb" { at(c) } else { a() };
            assert_ne!(
                z.after.characteristics(c).colors,
                g.characteristics(c).colors
            );
            if n == "Wild Mongrel" {
                z.body(id, 1, 1);
                assert_eq!(z.paid.player(A).hand.len(), 3)
            }
            if n == "Dream Coat" {
                assert!(!legal(&z.after, id, 0))
            }
            assert_eq!(
                advance(&z.after).characteristics(c).colors,
                if n == "Wild Mongrel" {
                    g.characteristics(c).colors.clone()
                } else {
                    z.after.characteristics(c).colors.clone()
                }
            )
        }
        "Astral Cornucopia" => {
            seed(&mut g, id, "CHARGE", 2);
            mana(&g, id, "WW UU BB RR GG")
        }
        "Nyx Lotus" => mana(&g, id, "GGG"),
        "Foraging Wickermaw" => {
            let mut colors = vec![];
            for q in g.legal_mana_actions(A, &|o| o == id) {
                let mut h = g.clone();
                go(&mut h, q);
                settle(&mut h);
                assert!(h.legal_mana_actions(A, &|o| o == id).is_empty());
                colors.push(h.characteristics(id).colors.clone())
            }
            assert_eq!(colors.len(), 5);
            assert!(colors
                .iter()
                .enumerate()
                .all(|(i, c)| !colors[..i].contains(c)))
        }
        "Glory" => {
            let z = a();
            for c in [b, r, m] {
                assert!(z.after.card_view(c).keywords.len() > g.card_view(c).keywords.len());
                assert_eq!(
                    advance(&z.after).card_view(c).keywords.len(),
                    g.card_view(c).keywords.len()
                )
            }
        }
        "Radiant Lotus" => {
            let z = activate(&g, id, 0, Some(P(B)), 2);
            let diff = size(&g, A, CardType::Artifact) - size(&z.paid, A, CardType::Artifact);
            assert!(diff > 0);
            assert_eq!(
                z.after.player(B).pool.counts().iter().sum::<u32>(),
                3 * diff as u32
            )
        }
        "Root Greevil" => {
            let z = a();
            moved(&z.after, field(&g, B, "Glorious Anthem"), Graveyard);
            field(&z.after, B, "Exploration");
        }
        "Imagecrafter" | "Mistform Dreamer" | "Mistform Mask" | "Mistform Skyreaver"
        | "Mistform Mutant" => {
            let z = if matches!(n, "Imagecrafter" | "Mistform Mutant") {
                at(b)
            } else {
                a()
            };
            let c = if matches!(n, "Mistform Dreamer" | "Mistform Skyreaver") {
                id
            } else {
                b
            };
            let sub = |h: &Game| h.characteristics(c).types.subtypes.clone();
            assert_ne!(sub(&g), sub(&z.after));
            assert!(!sub(&z.after).is_empty());
            assert_eq!(sub(&g), sub(&advance(&z.after)))
        }
        "Riptide Shapeshifter" => {
            let z = a();
            moved(&z.paid, id, Graveyard);
            moved(&z.after, top, Battlefield);
        }
        "Cinder Seer" => ap().life(B, -2),
        "Jasmine Seer" => a().life(A, 4),
        "Nightshade Seer" => at(t).body(t, -2, -2),
        "Planeswalker's Fury" => ap().life(B, -3),
        "Planeswalker's Scorn" => at(t).body(t, -3, -3),
        "Sacellum Godspeaker" => {
            let q = g
                .legal_mana_actions(A, &|c| c == id)
                .into_iter()
                .find(|q| {
                    let mut h = g.clone();
                    go(&mut h, q.clone());
                    settle(&mut h);
                    h.player(A).pool.counts()[4] == 2
                })
                .unwrap();
            go(&mut g, q);
            settle(&mut g);
            assert!(g.obj(id).tapped)
        }
        "Urza's Bauble" => {
            let z = ap();
            moved(&z.paid, id, Graveyard);
            let h = advance(&z.after);
            moved(&h, top, Hand);
            assert_eq!(h.player(A).library.len(), 23)
        }
        "Rag Man" => {
            let z = ap();
            assert_eq!(z.after.player(B).hand.len(), 3);
            let i = z.after.player(B).graveyard[2];
            assert!(z.after.obj(i).card.types.has(CardType::Creature))
        }
        "Chrome Dome"
        | "Kiki-Jiki, Mirror Breaker"
        | "Saheeli, the Sun's Brilliance"
        | "Tempestra, Dame of Games" => {
            let c = if n == "Chrome Dome" { m } else { b };
            let z = at(c);
            let i = *z
                .after
                .battlefield
                .iter()
                .find(|&&q| z.after.obj(q).token && z.after.obj(q).card.name == g.obj(c).card.name)
                .unwrap();
            assert!(has(&z.after, i, Haste));
            assert_eq!(pt(&z.after, i), pt(&g, c));
            if n.starts_with("Saheeli") {
                assert!(z.after.characteristics(i).is(CardType::Artifact))
            }
            assert!(!advance(&z.after).battlefield.contains(&i))
        }
        "Cleaver Skaab" => {
            let z = a();
            moved(&z.paid, u, Graveyard);
            z.tokens(A, 2, "Shapeshifter", Some((1, 1)), false, &[])
        }
        "Improvised Arsenal" => {
            let z = a();
            z.tokens(A, 1, "Equipment", None, false, &[]);
            let h = activate(&g, id, 1, Some(O(b)), 0);
            assert_eq!(h.after.obj(id).attached_to, Some(b))
        }
        "Replicator" | "Romana II" => {
            let c = if n == "Replicator" {
                *g.battlefield.iter().find(|&&c| g.obj(c).token).unwrap()
            } else {
                let i = g.create_card(A, db.token("c_a_treasure_sac").unwrap(), Battlefield);
                std::sync::Arc::make_mut(&mut g.objects[i.0 as usize]).token = true;
                g.refresh();
                i
            };
            let z = act(&g, id, Some(O(c)));
            z.tokens(
                A,
                1,
                if n == "Replicator" {
                    "Food"
                } else {
                    "Treasure"
                },
                None,
                true,
                &[],
            )
        }
        "Urza, Prince of Kroog" => {
            assert_eq!(pt(&g, m), (3, 3));
            at(m).tokens(A, 1, "Soldier", Some((3, 3)), false, &[])
        }
        "Kellogg, Dangerous Mind" => {
            g.dev(DevOp::Token {
                owner: A,
                def: db.token("c_a_treasure_sac").unwrap(),
                count: 5,
            })
            .unwrap();
            g.refresh();
            let z = act(&g, id, Some(O(t)));
            assert_eq!(z.after.obj(t).controller, A);
            assert_eq!(
                size(&g, A, CardType::Artifact) - size(&z.paid, A, CardType::Artifact),
                5
            )
        }
        "Flitterwing Nuisance" => {
            seed(&mut g, id, "P1P1", 1);
            let z = act(&g, id, None);
            let mut h = z.after;
            hit(&mut h, b);
            moved(&h, top, Hand);
            assert_eq!(count(&h, id, "P1P1"), 0)
        }
        "Giant Caterpillar" => {
            let z = a();
            assert!(!z.after.battlefield.iter().any(|&i| z.after.obj(i).token));
            let h = advance(&z.after);
            let c = field(&h, A, "Butterfly");
            assert_eq!(pt(&h, c), (1, 1));
            assert!(h.obj(c).token && has(&h, c, Flying))
        }
        "Loki Laufeyson" | "Rimefire Torque" => {
            if n.starts_with("Loki") {
                an(1).body(id, 2, 2)
            } else {
                seed(&mut g, id, "CHARGE", 3)
            }
            let mut h = act(&g, id, None).after;
            go(&mut h, Action::cast(g.player(A).hand[3], vec![P(B)]));
            settle(&mut h);
            assert_eq!(h.player(A).life + h.player(B).life, 76)
        }
        "Shichifukujin Dragon" => {
            let z = a();
            assert_eq!(count(&z.paid, id, "P1P1"), 5);
            assert_eq!(count(&advance(&z.after), id, "P1P1"), 8)
        }
        "The Guardian of Forever" => {
            let z = a();
            let c = moved(&z.paid, b, Graveyard);
            moved(&advance(&z.after), c, Battlefield);
        }
        "M.O.D.O.K." => {
            let z = a();
            z.draw(A, 1);
            assert_eq!(z.paid.player(A).life, 37);
            assert_eq!(z.after.player(A).hand.len(), 4);
            z.counters(id, "P1P1", 1);
            assert_eq!(pt(&g, t), (3, 3))
        }
        "Iron Lad, Diverging Destiny" => a().draw(A, 1),
        "Frenetic Efreet"
        | "Goblin Archaeologist"
        | "Mana Screw"
        | "Sorcerer's Strongbox"
        | "Tavern Swindler"
        | "Viashino Sandswimmer" => {
            let mut seen = [false; 2];
            for j in 1..33 {
                g.rng = Game::new(2, j).rng;
                let z = if n == "Mana Screw" {
                    let mut h = g.clone();
                    let q = h
                        .legal_mana_actions(A, &|o| o == id)
                        .into_iter()
                        .next()
                        .unwrap();
                    go(&mut h, q);
                    settle(&mut h);
                    ResultState {
                        paid: g.clone(),
                        after: h,
                    }
                } else {
                    act(
                        &g,
                        id,
                        if n == "Goblin Archaeologist" {
                            Some(O(e))
                        } else {
                            None
                        },
                    )
                };
                let survives = z.after.battlefield.contains(&id);
                let win = match n {
                    "Frenetic Efreet" => {
                        if z.after.is_phased_out(id) {
                            true
                        } else {
                            moved(&z.after, id, Graveyard);
                            false
                        }
                    }
                    "Goblin Archaeologist" => {
                        if survives {
                            assert!(!z.after.obj(id).tapped);
                            moved(&z.after, e, Graveyard);
                        } else {
                            moved(&z.after, id, Graveyard);
                            assert!(z.after.battlefield.contains(&e))
                        }
                        survives
                    }
                    "Mana Screw" => {
                        let k = z.after.player(A).pool.counts()[5];
                        assert!(k == 0 || k == 2);
                        k == 2
                    }
                    "Sorcerer's Strongbox" => {
                        z.draw(A, if survives { 0 } else { 3 });
                        !survives
                    }
                    "Tavern Swindler" => {
                        assert_eq!(z.paid.player(A).life, 37);
                        let l = z.after.player(A).life;
                        assert!(l == 37 || l == 43);
                        l == 43
                    }
                    _ => {
                        let zone = z.after.obj(z.after.obj(id).moved_to.unwrap()).zone;
                        assert!(matches!(zone, Hand | Graveyard));
                        zone == Hand
                    }
                };
                seen[win as usize] = true;
                if seen == [true; 2] {
                    break;
                }
            }
            assert_eq!(seen, [true; 2])
        }
        "Ajani, Outland Chaperone" => {
            a().tokens(A, 1, "Kithkin", Some((1, 1)), false, &[]);
            tapped(&mut g, t);
            let z = activate(&g, id, 1, Some(O(t)), 0);
            moved(&z.after, t, Graveyard);
            seed(&mut g, id, "LOYALTY", 8);
            let z = activate(&g, id, 2, None, 0);
            assert_eq!(size(&z.after, A, CardType::Creature), 12)
        }
        "Liliana Vess" => {
            let z = ap();
            assert_eq!(z.after.player(B).hand.len(), 3);
            assert_eq!(z.after.player(B).graveyard.len(), 3);
            let z = an(1);
            assert_ne!(z.after.player(A).library, g.player(A).library);
            seed(&mut g, id, "LOYALTY", 8);
            let z = activate(&g, id, 2, None, 0);
            assert_eq!(size(&z.after, A, CardType::Creature), 8);
            assert_eq!(
                z.after.obj(moved(&z.after, their, Battlefield)).controller,
                A
            )
        }
        "Karn, the Great Creator" => {
            let c = field(&g, A, "Sol Ring");
            let z = at(c);
            assert_eq!(pt(&z.after, c), (1, 1));
            change(&mut g, art, Exile);
            let c = moved(&g, art, Exile);
            let z = activate(&g, id, 1, None, 0);
            moved(&z.after, c, Hand);
        }
        "Araumi of the Dead Tide" | "Dralnu, Lich Lord" => {
            let c = if n.starts_with("Araumi") {
                g.player(A).graveyard[5]
            } else {
                g.player(A).graveyard[1]
            };
            let z = at(c);
            assert!(
                g.legal_actions_of_card(A, c).is_empty()
                    && !z.after.legal_actions_of_card(A, c).is_empty()
            );
            let mut h = z.after;
            let q = h.legal_actions_of_card(A, c).into_iter().next().unwrap();
            go(&mut h, q);
            settle(&mut h);
            assert!(h.player(A).graveyard.len() < g.player(A).graveyard.len());
            if n.starts_with("Araumi") {
                assert!(h
                    .battlefield
                    .iter()
                    .any(|&i| h.obj(i).token && has(&h, i, Haste)))
            } else {
                assert!(
                    h.player(A).life + h.player(B).life < 80
                        || h.battlefield.len() < g.battlefield.len()
                )
            }
        }
        "Bolas's Citadel" => {
            let z = a();
            z.life(B, -10);
            assert_eq!(g.battlefield.len() - z.paid.battlefield.len(), 10)
        }
        "Cinnamon, Seasoned Steed" => a().life(A, 3),
        "Denethor, Stone Seer" => {
            let z = ap();
            assert!(z.after.monarch().is_some());
            assert!(
                z.after.player(B).life == 37
                    || z.after.player(A).life == 37
                    || z.after
                        .battlefield
                        .iter()
                        .any(|&c| z.after.obj(c).damage == 3)
                    || z.after.battlefield.len() < z.paid.battlefield.len()
            )
        }
        "Descendant of Soramaro" | "Information Dealer" => {
            start(&mut g, id, None);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::Arrange { .. }) || quiet(h)
            });
            let Decision::Arrange { mut cards, .. } = g.pending() else {
                panic!("arrange")
            };
            assert_eq!(cards.len(), if n.starts_with("Desc") { 4 } else { 2 });
            cards.reverse();
            go(&mut g, Action::Arrange { piles: vec![cards] });
            settle(&mut g);
            assert_ne!(*g.player(A).library.last().unwrap(), top)
        }
        "Echo, Perceptive Prodigy" => {
            let c = field(&g, A, "Shivan Dragon");
            start(&mut g, c, None);
            let z = act(&g, id, None);
            z.body(c, 2, 0)
        }
        "Faunsbane Troll" => {
            let z = at(d);
            moved(&z.after, d, Exile);
            assert_eq!(z.after.obj(id).damage, 2)
        }
        "Gideon's Memorial" => {
            constrained(&g, id, 1, false);
            let (mut h, i) = fixture(db, n, "hand", |_| {});
            enemy(&mut h, t);
            let z = act(&h, i, Some(O(t)));
            moved(&z.paid, i, Graveyard);
            moved(&z.after, t, Graveyard);
        }
        "Ginger, Queen of Sweets" => {
            assert_eq!(g.monarch(), Some(A));
            let h = advance(&advance(&g));
            assert!(h
                .battlefield
                .iter()
                .any(|&i| h.obj(i).token && h.obj(i).card.name == "Gingerbrute"));
            act(&h, id, None).life(A, 6)
        }
        "Iron Spider, Stark Upgrade" => {
            let z = a();
            z.counters(u, "P1P1", 1);
            z.counters(m, "P1P1", 1);
            z.counters(b, "P1P1", 0);
            activate(&z.after, id, 1, None, 0).draw(A, 1)
        }
        "Jolrael, Mwonvuli Recluse" => {
            let z = a();
            for c in [b, id, m, u] {
                assert_eq!(pt(&z.after, c), (4, 4))
            }
            assert_eq!(pt(&advance(&z.after), b), (2, 2))
        }
        "Kitsune Bonesetter" | "Trained Pronghorn" => {
            let c = if n == "Trained Pronghorn" { id } else { b };
            let mut h = if c == id { a().after } else { at(b).after };
            go(&mut h, Action::cast(g.player(A).hand[3], vec![O(c)]));
            settle(&mut h);
            assert!(h.battlefield.contains(&c) && h.obj(c).damage == 0)
        }
        "Kwain, Itinerant Meddler" => {
            let z = a();
            for p in [A, B] {
                z.draw(p, 1);
                z.life(p, 1)
            }
        }
        "Meletis Charlatan" | "Rootha, Mercurial Artist" | "Mirrorpool" => {
            if n == "Mirrorpool" {
                mana(&g, id, "C");
                activate(&g, id, 1, Some(O(b)), 0).tokens(A, 1, "Bear", Some((2, 2)), false, &[])
            }
            let c = g.player(A).hand[3];
            go(&mut g, Action::cast(c, vec![P(B)]));
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).life + z.after.player(B).life, 76);
            if n.starts_with("Rootha") {
                moved(&z.paid, id, Hand);
            }
        }
        "Mindslaver" => {
            let z = ap();
            let h = advance(&z.after);
            assert!(h.controls_player(A, B) && !advance(&h).controls_player(A, B))
        }
        "Ouphe Vandals" => {
            let c = field(&g, A, "Furnace Skullbomb");
            start(&mut g, c, None);
            let z = act(&g, id, None);
            z.draw(A, 0);
            moved(&z.paid, id, Graveyard);
        }
        "Powder Keg" => {
            let z = a();
            for c in [m, e, saw] {
                moved(&z.after, c, Graveyard);
            }
            assert!(z.after.battlefield.contains(&b))
        }
        "Reconnaissance" => {
            atk(&mut g, b);
            assert!(g.obj(b).tapped);
            let mut h = act(&g, id, Some(O(b))).after;
            assert!(!h.obj(b).tapped);
            until(&mut h, |x| x.step == Step::Main2 && quiet(x));
            assert_eq!(h.player(B).life, 40)
        }
        "Sanctum of Ugin" => {
            mana(&g, id, "C");
            let c = g.player(A).hand[4];
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            moved(&g, id, Graveyard);
            assert_eq!(g.player(A).hand.len(), 5);
            assert_eq!(g.obj(g.player(A).hand[4]).card.name, "Memnite")
        }
        "Seeker of Sunlight" => {
            let z = a();
            moved(&z.after, top, Hand);
            act(&z.after, id, None).counters(id, "P1P1", 1)
        }
        "Shelob, Dread Weaver" => {
            change(&mut g, d, Graveyard);
            let c = moved(&g, g.obj(d).moved_to.unwrap(), Exile);
            let z = act(&g, id, None);
            moved(&z.paid, c, Graveyard);
            z.body(id, 2, 2);
            z.draw(A, 1);
            let z = activate(&g, id, 1, Some(O(c)), 3);
            let x = moved(&z.after, c, Battlefield);
            assert!(z.after.obj(x).tapped && z.after.obj(x).controller == A)
        }
        "Silent Assassin" | "Simic Basilisk" | "Sworn Defender" => {
            if n == "Simic Basilisk" {
                seed(&mut g, b, "P1P1", 1);
                g = act(&g, id, Some(O(b))).after
            }
            let c = if n == "Sworn Defender" { id } else { b };
            block(&mut g, c, t);
            if c == id {
                assert_eq!(pt(&act(&g, id, Some(O(t))).after, id), (3, 5))
            } else {
                if n == "Silent Assassin" {
                    g = act(&g, id, Some(O(t))).after
                }
                assert!(g.battlefield.contains(&t));
                until(&mut g, |x| x.step == Step::Main2 && quiet(x));
                moved(&g, t, Graveyard);
            }
        }
        "Spymaster's Vault" => {
            mana(&g, id, "B");
            change(&mut g, t, Graveyard);
            let z = act(&g, id, Some(O(b)));
            z.draw(A, 1);
            z.counters(b, "P1P1", 1)
        }
        "Triangle of War" => {
            let z = at(t);
            moved(&z.paid, id, Graveyard);
            assert_eq!(size(&z.after, A, CardType::Creature), 3);
            assert!(z.after.obj(t).damage > 0 || !z.after.battlefield.contains(&t))
        }
        "Ultimo, Civilization's End" => {
            let z = a();
            moved(&z.paid, id, Graveyard);
            assert_eq!(size(&z.after, B, CardType::Creature), 2)
        }
        "Unstable Amulet" => {
            let z = a();
            let c = moved(&z.after, top, Exile);
            assert!(!z.after.legal_actions_of_card(A, c).is_empty())
        }
        "Vegetation Abomination" => {
            for v in 1..=6 {
                let mut h = g.clone();
                h.dev(DevOp::RigRoll { result: v }).unwrap();
                act(&h, id, None).life(A, v)
            }
        }
        "Urza, Lord High Artificer" => {
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts()[1], 1);
            let z = a();
            assert_eq!(z.after.player(A).library.len(), 23);
            let c = *g
                .player(A)
                .library
                .iter()
                .find(|x| !z.after.player(A).library.contains(x))
                .unwrap();
            let i = moved(&z.after, c, Exile);
            assert!(!z.after.legal_actions_of_card(A, i).is_empty())
        }
        "Selvala, Explorer Returned" => {
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts()[4], 1);
            assert_eq!(h.player(A).life, 41);
            for p in [A, B] {
                assert_eq!(h.player(p).hand.len(), 5)
            }
        }
        "Selvala, Heart of the Wilds" | "The Golden Throne" | "Sage of the Maze" => {
            let h = use_mana(&g, id);
            assert_eq!(
                h.player(A).pool.counts().iter().sum::<u32>(),
                if n.starts_with("Selvala") {
                    4
                } else if n.starts_with("Sage") {
                    2
                } else {
                    3
                }
            );
            if n == "The Golden Throne" {
                assert_eq!(
                    size(&h, A, CardType::Creature) + 1,
                    size(&g, A, CardType::Creature)
                );
            }
            if n == "Sage of the Maze" {
                let c = field(&g, A, "Island");
                let z = at(c);
                z.gain(c, Haste);
                assert_eq!(pt(&z.after, c), (2, 2));
                let q = activate(&z.after, id, 1, None, 0);
                assert!(!q.after.obj(id).tapped && q.after.obj(field(&g, A, "Sea Gate")).tapped)
            }
            if n.starts_with("The Golden") {
                assert_eq!(size(&h, A, CardType::Creature), 3)
            }
        }
        "Pyramid of the Pantheon" => {
            let h = use_mana(&g, id);
            assert_eq!(count(&h, id, "BRICK"), 1);
            seed(&mut g, id, "BRICK", 3);
            mana(&g, id, "W U B R G WWW UUU BBB RRR GGG")
        }
        "Quicksilver Dragon" | "Goblin Flectomancer" => {
            let c = if n == "Quicksilver Dragon" { id } else { b };
            let i = g.player(A).hand[3];
            go(&mut g, Action::cast(i, vec![O(c)]));
            let z = act(&g, id, None);
            assert!(z.after.battlefield.contains(&c) && z.after.obj(c).damage == 0);
            assert!(
                z.after
                    .battlefield
                    .iter()
                    .any(|&i| z.after.obj(i).damage > 0)
                    || z.after.battlefield.len() < z.paid.battlefield.len()
                    || z.after.player(A).life + z.after.player(B).life == 78
            )
        }
        "Inspiring Easel" => {
            constrained(&g, id, 1, false);
            let mut h = a().after;
            go(&mut h, Action::cast(g.player(A).hand[3], vec![P(B)]));
            settle(&mut h);
            assert_eq!(h.player(A).life + h.player(B).life, 76)
        }
        "Lost Jitte" => {
            let mut h = activate(&g, id, 1, Some(O(b)), 0).after;
            assert_eq!(h.obj(id).attached_to, Some(b));
            hit(&mut h, b);
            assert_eq!(count(&h, id, "CHARGE"), 1);
            let c = field(&h, A, "Mountain");
            tapped(&mut h, c);
            for j in 0..3 {
                let mut v = h.clone();
                let q=h.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index:0,choices,..}if choices.modes==[j]&&match j{0=>choices.targets.iter().flatten().any(|x|x==&O(c)),1=>choices.targets.iter().flatten().any(|x|x==&O(t)),_=>true})).unwrap();
                go(&mut v, q);
                settle(&mut v);
                match j {
                    0 => assert!(!v.obj(c).tapped),
                    1 => assert!(!v.can_block(t, r)),
                    _ => assert_eq!(count(&v, b, "P1P1"), 1),
                }
            }
        }
        "Magus Lucea Kane" => {
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts()[5], 2);
            let c = field(&g, A, "Domesticated Hydra");
            let z = activate(&h, c, 0, None, 2);
            assert_eq!(count(&z.after, c, "P1P1"), 2);
            assert_eq!(z.after.player(A).pool.counts()[5], 0)
        }
        "Martyr of Sands" => {
            let z = activate(&g, id, 0, None, 2);
            z.life(A, 6);
            moved(&z.paid, id, Graveyard);
        }
        "Masterpiece Vault" => {
            let z = a();
            moved(&z.after, id, Graveyard);
            let c = *z
                .after
                .battlefield
                .iter()
                .find(|x| !g.battlefield.contains(x))
                .unwrap();
            assert!(
                z.after.characteristics(c).types.has_subtype("Equipment")
                    && z.after.obj(c).attached_to.is_some()
            )
        }
        "Strax, Sontaran Nurse" => {
            for j in 1..=10 {
                g.rng = Game::new(2, j).rng;
                let z = act(&g, id, None);
                assert!(z.after.obj(id).damage > 0);
                z.counters(id, "P1P1", 1)
            }
        }
        "Machine God's Effigy" => {
            mana(&g, id, "U");
            let (mut h, c) = fixture(db, n, "hand", |_| {});
            go(&mut h, Action::cast(c, vec![]));
            settle(&mut h);
            let i = *h
                .battlefield
                .iter()
                .find(|&&x| h.obj(x).card.name == n)
                .unwrap();
            assert!(!h.is_creature(i) && h.characteristics(i).is(CardType::Artifact));
            mana(&advance(&advance(&h)), i, "U")
        }
        "Circle of Solace" | "Prismatic Circle" | "Mourner's Shield" | "Protective Sphere" => {
            let s = match n {
                "Circle of Solace" => field(&g, B, "Universal Automaton"),
                "Prismatic Circle" => field(&g, B, "Savannah Lions"),
                "Mourner's Shield" => field(&g, B, "Walking Corpse"),
                _ => {
                    g.dev(DevOp::Mana {
                        player: A,
                        colors: vec![4],
                        amount: 1,
                    })
                    .unwrap();
                    t
                }
            };
            enemy(&mut g, s);
            if n == "Protective Sphere" {
                g.dev(DevOp::Mana {
                    player: A,
                    colors: vec![4],
                    amount: 1,
                })
                .unwrap();
                g.refresh()
            }
            start(&mut g, id, None);
            until(&mut g, |h| {
                matches!(
                    h.pending(),
                    Decision::PickCards {
                        purpose: Purpose::ChooseSource,
                        ..
                    }
                ) || quiet(h)
            });
            go(&mut g, Action::PickCards { cards: vec![s] });
            until(&mut g, |h| h.step == Step::Main2 && quiet(h));
            assert_eq!(
                g.player(A).life,
                if n == "Protective Sphere" { 39 } else { 40 }
            )
        }
        "Aetherworks Marvel"
        | "Svella, Ice Shaper"
        | "Chaos Wand"
        | "Q, Your Illustrious Host"
        | "Brain in a Jar" => {
            let mut h = g.clone();
            let mut j = 0;
            if n == "Aetherworks Marvel" {
                h.dev(DevOp::PlayerCounters {
                    player: A,
                    kind: kind("ENERGY"),
                    delta: 6,
                })
                .unwrap();
            }
            if n.starts_with("Svella") {
                let z = a();
                let i = field(&z.after, A, "Icy Manalith");
                mana(&z.after, i, "W U B R G");
                j = 1
            }
            if n == "Brain in a Jar" {
                let mut v = g.clone();
                seed(&mut v, id, "CHARGE", 1);
                let z = activate(&v, id, 1, None, 1);
                assert_eq!(z.after.player(A).library[0], top)
            }
            let q = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a,Action::Activate{index,..}if *index==j))
                .unwrap();
            go(&mut h, q);
            free(&mut h);
            if matches!(n, "Chaos Wand" | "Brain in a Jar") {
                assert!(
                    h.player(A).life + h.player(B).life < 80
                        || h.battlefield.len() < g.battlefield.len()
                );
                if n == "Brain in a Jar" {
                    assert_eq!(count(&h, id, "CHARGE"), 1)
                }
            } else {
                assert_eq!(
                    size(&h, A, CardType::Creature),
                    size(&g, A, CardType::Creature) + 1
                )
            }
        }
        "Brine Seer" => {
            g = advance(&g);
            let c = g.player(B).hand[3];
            go(&mut g, Action::cast(c, vec![]));
            go(&mut g, Action::Pass);
            let z = act(&g, id, None);
            assert!(z
                .after
                .player(B)
                .graveyard
                .iter()
                .any(|&x| z.after.obj(x).card.name == "Memnite"))
        }
        "Codie, Vociferous Codex" => {
            let mut h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts(), [1, 1, 1, 1, 1, 0]);
            go(&mut h, Action::cast(g.player(A).hand[4], vec![]));
            settle(&mut h);
            let i = moved(&h, g.player(A).library[21], Exile);
            assert!(!h.legal_actions_of_card(A, i).is_empty())
        }
        "Errant, Street Artist" => {
            let c = g.player(A).hand[3];
            let i = field(&g, A, "League Guildmage");
            go(&mut g, Action::cast(c, vec![P(B)]));
            let q = g
                .legal_actions_of_card(A, i)
                .into_iter()
                .find(|q| matches!(q,Action::Activate{index:1,choices,..}if choices.x==1))
                .unwrap();
            go(&mut g, q);
            until(&mut g, |h| legal(h, id, 0) || quiet(h));
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).life + z.after.player(B).life, 74)
        }
        _ => panic!("not covered"),
    }
}

fn tokens(g: &Game, ty: &str) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&i| {
            g.obj(i).token && g.obj(i).controller == A && g.characteristics(i).types.has_subtype(ty)
        })
        .collect()
}

fn secondary(db: &mut DB, n: &str) {
    use Zone::*;
    match n {
        "Captain Marvel, Earth's Protector" | "Errant, Street Artist" => {
            let (mut g, c) = fixture(db, n, "hand", |_| {});
            until(&mut g, |h| {
                h.active == B && h.step == Step::Main1 && h.pending().player() == Some(A)
            });
            assert!(g
                .check_action(A, &Action::cast(g.player(A).hand[0], vec![]))
                .is_err());
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            assert_eq!(g.obj(field(&g, A, n)).zone, Battlefield);
        }
        "K-9, Mark I" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Isamaru, Hound of Konda")
            });
            let c = field(&g, A, "Isamaru, Hound of Konda");
            let ward = |h: &Game, object| {
                h.card_view(object)
                    .keywords
                    .iter()
                    .any(|k| matches!(k,Ward(cost)if cost.mana.generic==1))
            };
            assert!(ward(&g, c) && !ward(&g, id));
            tapped(&mut g, id);
            assert!(!ward(&g, c));
        }
        "Varolz, the Scar-Striped" => {
            let (g, _) = fixture(db, n, "battlefield", |_| {});
            let c = g.player(A).graveyard[0];
            let b = field(&g, A, "Runeclaw Bear");
            let z = act(&g, c, Some(O(b)));
            moved(&z.paid, c, Exile);
            z.counters(b, "P1P1", 2);
        }
        "Heliod, God of the Sun" | "Oviya, Automech Artisan" | "Stormbreath Dragon" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let b = field(&g, A, "Runeclaw Bear");
            match n {
                "Heliod, God of the Sun" => {
                    assert!(has(&g, b, Vigilance) && !has(&g, id, Vigilance))
                }
                "Stormbreath Dragon" => {
                    assert!(has(&g, id, Protection(mtg_engine::mana::Color::W)))
                }
                _ => {
                    assert!(!has(&g, b, Trample));
                    atk(&mut g, b);
                    assert!(has(&g, b, Trample));
                }
            }
        }
        "Cinnamon, Seasoned Steed" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = example(
                &mut g,
                "Name:Test Snack\nManaCost:1\nTypes:Artifact Creature Food\nPT:1/1",
                Battlefield,
            );
            assert!(has(&g, c, Horsemanship) && !has(&g, id, Horsemanship));
        }
        "Gideon's Memorial" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let b = field(&g, A, "Runeclaw Bear");
            g.dev(DevOp::Token {
                owner: A,
                def: g.obj(b).card.clone(),
                count: 1,
            })
            .unwrap();
            g.refresh();
            let c = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
            assert!(has(&g, c, Vigilance) && !has(&g, b, Vigilance));
            assert_eq!(pt(&g, c), (3, 2));
            change(&mut g, id, Graveyard);
            assert!(!has(&g, c, Vigilance));
            assert_eq!(pt(&g, c), (2, 2));
        }
        "The Destined Thief" | "Greater Stone Spirit" | "June, Bounty Hunter" | "Secret Tunnel" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| plus(f, 0, "hand", "Divination"));
            let blocker = field(&g, B, "Wind Drake");
            if n == "June, Bounty Hunter" {
                assert!(g.can_block(blocker, id));
                let c = *g.player(A).hand.last().unwrap();
                go(&mut g, Action::cast(c, vec![]));
                settle(&mut g);
            }
            if n == "Secret Tunnel" {
                let c=example(&mut g,"Name:Animate\nManaCost:0\nTypes:Sorcery\nA:SP$ Animate | ValidTgts$ Land | Types$ Creature | Power$ 3 | Toughness$ 3",Hand);
                go(&mut g, Action::cast(c, vec![O(id)]));
                settle(&mut g);
                assert!(g.is_creature(id));
            }
            assert!(!g.can_block(blocker, id));
        }

        "Battle Cry Goblin" | "Werewolf Pack Leader" | "Kellogg, Dangerous Mind" => {
            let (mut h, id) = fixture(db, n, "battlefield", |_| {});
            let other = field(&h, A, "Rumbling Baloth");
            until(&mut h, |x| {
                matches!(x.pending(), Decision::DeclareAttackers { .. })
            });
            for solo in [false, true] {
                let mut g = h.clone();
                let mut attackers = vec![(id, P(B))];
                if !solo {
                    attackers.push((other, P(B)));
                }
                go(&mut g, Action::DeclareAttackers { attackers });
                settle(&mut g);
                match n {
                    "Kellogg, Dangerous Mind" => assert_eq!(tokens(&g, "Treasure").len(), 1),
                    "Battle Cry Goblin" => {
                        let goblins = tokens(&g, "Goblin");
                        assert_eq!(goblins.len(), usize::from(!solo));
                        if !solo {
                            assert_eq!(pt(&g, goblins[0]), (1, 1));
                            assert!(g.obj(goblins[0]).tapped)
                        }
                    }
                    _ => assert_eq!(g.player(A).hand.len(), 4 + usize::from(!solo)),
                }
            }
        }
        "Hidden Stockpile" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            assert!(tokens(&advance(&g), "Servo").is_empty());
            let h = advance(&act(&g, id, None).after);
            assert_eq!(tokens(&h, "Servo").len(), 1);
        }
        "Ferrafor, Young Yew" | "Ruthless Technomancer" => {
            let (mut g, c) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let fer = n.starts_with("Ferrafor");
            if fer {
                seed(&mut g, bear, "P1P1", 2);
            }
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            let list = tokens(&g, if fer { "Saproling" } else { "Treasure" });
            assert_eq!(list.len(), 2);
            if fer {
                assert!(list.iter().all(|&i| pt(&g, i) == (1, 1)));
            } else {
                moved(&g, bear, Graveyard);
            }
        }
        "Jolrael, Mwonvuli Recluse" => {
            let (mut g, _) = fixture(db, n, "battlefield", |f| plus(f, 0, "hand", "Divination"));
            let c = *g.player(A).hand.last().unwrap();
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            assert_eq!(g.player(A).hand.len(), 6);
            assert_eq!(tokens(&g, "Cat").len(), 1);
            assert_eq!(pt(&g, tokens(&g, "Cat")[0]), (2, 2));
        }
        "Kalitas, Traitor of Ghet" | "Nemata, Primeval Warden" => {
            let (mut g, _) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, B, "Memnite");
            let shock = g.player(A).hand[3];
            go(&mut g, Action::cast(shock, vec![O(c)]));
            settle(&mut g);
            moved(&g, c, Exile);
            let (ty, p) = if n.starts_with("Kalitas") {
                ("Zombie", 2)
            } else {
                ("Saproling", 1)
            };
            assert_eq!(tokens(&g, ty).len(), 1);
            assert_eq!(pt(&g, tokens(&g, ty)[0]), (p, p));
        }
        "Silk, Web Weaver" => {
            let (mut g, _) = fixture(db, n, "battlefield", |_| {});
            let c = g.player(A).hand[2];
            go(&mut g, Action::cast(c, vec![]));
            settle(&mut g);
            assert_eq!(tokens(&g, "Citizen").len(), 1);
            assert_eq!(pt(&g, tokens(&g, "Citizen")[0]), (1, 1));
        }
        "Skeleton Crew" => {
            let (mut g, _) = fixture(db, n, "battlefield", |_| {});
            let c = g.player(A).graveyard[0];
            change(&mut g, c, Exile);
            assert_eq!(tokens(&g, "Skeleton").len(), 1);
            assert_eq!(pt(&g, tokens(&g, "Skeleton")[0]), (3, 3));
        }
        "The Master, Mesmerist" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = example(
                &mut g,
                "Name:Stealth\nManaCost:1\nTypes:Creature Goblin\nPT:1/1\nK:Skulk",
                Battlefield,
            );
            hit(&mut g, c);
            assert_eq!(count(&g, id, "P1P1"), 1);
            assert_eq!(g.player(A).hand.len(), 5);
        }
        _ => {}
    }
}
