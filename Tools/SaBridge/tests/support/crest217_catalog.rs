use mtg_engine::{
    card::CounterKind as Counter,
    decision::Purpose,
    Target::{Object as O, Player as P},
    Zone::{Battlefield, Exile, Graveyard, Hand},
};
use mtg_engine::{
    scenario, Action, CardDb, Decision, DevOp, Event, Game, ObjectId as Id, PlayerId, Step, Target,
    Zone,
};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BEAR: &str = "Runeclaw Bear";

fn board(db: &mut CardDb) -> Game {
    let lib = ["Forest", "Island", "Plains", "Swamp", "Mountain"].repeat(4);
    scenario::build(db,&serde_json::from_value(json!({"name":"crest","players":[{"library":lib},{"library":lib}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()).unwrap()
}
fn add(g: &mut Game, db: &mut CardDb, p: PlayerId, n: &str, z: Zone) -> Id {
    let id = g.create_card(p, db.get(n).unwrap_or_else(|_| panic!("{n}")), z);
    if z == Battlefield {
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).controlled_since = 1;
    }
    g.refresh();
    id
}
fn sample(g: &mut Game, db: &mut CardDb, p: PlayerId, types: &str, cost: &str) -> Id {
    let n = format!("Crest {types} {cost}");
    db.add_custom_card(&format!(
        "Name:{n}\nManaCost:{cost}\nTypes:{types}\nPT:2/2\n"
    ));
    add(g, db, p, &n, Battlefield)
}
fn own(g: &mut Game, db: &mut CardDb, n: &str) -> Id {
    add(g, db, A, n, Battlefield)
}
fn other(g: &mut Game, db: &mut CardDb, n: &str) -> Id {
    add(g, db, B, n, Battlefield)
}
fn mutate(g: &mut Game, id: Id) -> &mut mtg_engine::state::Obj {
    std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
}
fn stats(g: &Game, id: Id) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: Id, k: &str) -> bool {
    g.card_view(id)
        .keywords
        .iter()
        .any(|key| format!("{key:?}").starts_with(k))
}
fn answer(g: &mut Game) -> (PlayerId, Action) {
    let (who, action) =
        scenario::default_answer(g).unwrap_or_else(|| panic!("decision {:?}", g.pending()));
    (
        who,
        match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::yes(false),
            Decision::PickCards { min: 0, .. } => Action::PickCards { cards: vec![] },
            Decision::PickTargets { min: 0, .. } => Action::PickTargets { targets: vec![] },
            _ => action,
        },
    )
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) -> Vec<Event> {
    let mut events = vec![];
    for _ in 0..160 {
        if done(g) || matches!(g.pending(), Decision::GameOver { .. }) {
            return events;
        }
        let (p, a) = answer(g);
        events.extend(g.submit(p, a).unwrap());
    }
    panic!("not reached {:?}", g.pending())
}
fn settle(g: &mut Game) {
    advance(g, |v| {
        v.stack.is_empty() && matches!(v.pending(), Decision::Priority { .. })
    });
}
fn change(g: &mut Game, id: Id, z: Zone) {
    g.dev(DevOp::Move {
        card: id,
        zone: z,
        bottom: false,
    })
    .unwrap();
    settle(g)
}
fn counters(g: &mut Game, card: Id, kind: Counter, delta: i32) {
    g.dev(DevOp::Counters { card, kind, delta }).unwrap();
    settle(g)
}
fn mana(g: &mut Game) {
    g.dev(DevOp::Mana {
        player: A,
        colors: vec![0, 1, 2, 3, 4],
        amount: 6,
    })
    .unwrap();
}
fn cast(g: &mut Game, db: &mut CardDb, n: &str, targets: Vec<Target>) -> Id {
    let x = add(g, db, A, n, Hand);
    mana(g);
    g.submit(A, Action::cast(x, targets)).unwrap();
    settle(g);
    last(g, x)
}
fn last(g: &Game, mut x: Id) -> Id {
    while let Some(v) = g.obj(x).moved_to {
        x = v;
    }
    x
}

fn named(n: &str) -> Counter {
    Counter::Named(n.into())
}
fn lich_anchor(g: &mut Game, db: &mut CardDb) {
    let a = own(g, db, "Memnite");
    counters(g, a, named("PHYLACTERY"), 1);
}

pub(crate) fn combat(db: &mut CardDb, n: &str, script: &str) -> bool {
    if !matches!(
        n,
        "Stromgald Spy"
            | "Goblin Goon"
            | "Absolving Lammasu"
            | "Aeon Chronicler"
            | "Angel of Destiny"
            | "Archangel of Tithes"
            | "Ballroom Brawlers"
            | "Battletide Alchemist"
            | "Bell Borca, Spectral Sergeant"
            | "Bellowsbreath Ogre"
            | "Benalish Commander"
            | "Bio-Asset Allocator"
            | "Bitterblade Warrior"
            | "Blightbeetle"
            | "Bloodletter of Aclazotz"
            | "Borg Cube"
            | "Borg Queen, Perfection Manifest"
            | "Braids, Arisen Nightmare"
            | "Brimaz, King of Oreskos"
            | "Cait, Cage Brawler"
            | "Captain Rex Nebula"
            | "Chaos Balor"
            | "Clockwork Droid"
            | "Colossal Clone Master"
            | "Combat Calligrapher"
            | "Conclave Mentor"
            | "Crashing Boars"
            | "Cult of Skaro"
            | "Dark Leo & Shredder"
            | "Darksteel Hydra"
            | "Delina, Wild Mage"
            | "Detritivore"
            | "Disciple of Perdition"
            | "Doctor Strange, Surgeon"
            | "Dwarven Vigilantes"
            | "Elenda and Azor"
            | "Ellie, Brick Master"
            | "Eluge, the Shoreless Sea"
            | "Emrakul, the Aeons Torn"
            | "Engulfing Slagwurm"
            | "Etrata, the Silencer"
            | "Everett K. Ross, Hapless Attaché"
            | "Far Fortune, End Boss"
            | "Farrel's Zealot"
            | "Fblthp, Impossibly Lost"
            | "Floral Spuzzem"
            | "Fungal Behemoth"
            | "Glimmer Hoarder"
            | "Glory-Bound Initiate"
            | "Goblin Flotilla"
            | "Gornog, the Red Reaper"
            | "Grothama, All-Devouring"
            | "H.M.S. Bounty, Unlikely Timeship"
            | "Hammer Jammer"
            | "Hydradoodle"
            | "Infernal Phantom"
            | "Inspirit, Flagship Vessel"
            | "Iron Apprentice"
            | "Iron Mastiff"
            | "Ixidron"
            | "Jeskai Infiltrator"
            | "Johan"
            | "Jumbo Imp"
            | "Keeper of Tresserhorn"
            | "Kefka, Dancing Mad"
            | "Ketramose, the New Dawn"
            | "Khenra Scrapper"
            | "Kruphix, God of Horizons"
            | "Kukemssa Pirates"
            | "Laccolith Grunt"
            | "Laccolith Titan"
            | "Laccolith Warrior"
            | "Lily Bowen, Raging Grandma"
            | "Lim-Dûl's Paladin"
            | "Lorcan, Warlock Collector"
            | "Lydari Elephant"
            | "Majestic Myriarch"
            | "Master of Cruelties"
            | "Me, the Immortal"
            | "Mimeoplasm, Revered One"
            | "Mogg Toady"
            | "Molten Sentry"
            | "Monstrous Hound"
            | "Motivated Pony"
            | "Najeela, the Blade-Blossom"
            | "Nameless Race"
            | "Naya Soulbeast"
            | "Nephilim Epochal"
            | "Nothic"
            | "Olag and Miau, New Friends"
            | "Ophidian"
            | "Opulent Clomper"
            | "Ordruun Mentor"
            | "Pako, Arcane Retriever"
            | "Personal Incarnation"
            | "Phabine, Boss's Confidant"
            | "Phylactery Lich"
            | "Polukranos, Unchained"
            | "Protean Hydra"
            | "Protean War Engine"
            | "Pygmy Hippo"
            | "Queen Allenal of Ruadach"
            | "Rainbow Knights"
            | "Resolute Survivors"
            | "Rhonas's Stalwart"
            | "Rhox Faithmender"
            | "Roiling Horror"
            | "Rottenmouth Viper"
            | "Roxi, Publicist to the Stars"
            | "S.S. Botany Bay"
            | "Sab-Sunen, Luxa Embodied"
            | "Scalpelexis"
            | "Screaming Nemesis"
            | "Shape Stealer"
            | "Shapeshifter"
            | "Shuttlecraft Galileo"
            | "Smoldering Stagecoach"
            | "Soul of Shandalar"
            | "Spark Double"
            | "Spike Cannibal"
            | "Squadron Carrier"
            | "Starship Enterprise"
            | "Streetwise Negotiator"
            | "Sundering Sentinel"
            | "Super-Adaptoid"
            | "Switchgrass Grazer"
            | "Teysa of the Ghost Council"
            | "The Ancient One"
            | "The Borg Queen"
            | "The Duke of Midrange"
            | "The Kingpin of Crime"
            | "The Mimeoplasm"
            | "Trueheart Twins"
            | "Twins of Discord"
            | "U.S.S. Prometheus, Prototype"
            | "Ursine Monstrosity"
            | "Vaevictis Asmadi, the Dire"
            | "Vedalken Squirrel-Whacker"
            | "Vesuvan Doppelganger"
            | "Vesuvan Shapeshifter"
            | "Volatile Rig"
            | "Wall of Stolen Identity"
            | "Wanderwine Prophets"
            | "Weatherlight Compleated"
            | "Wiitigo"
            | "Willie Lumpkin, Postman"
            | "Yarus, Roar of the Old Gods"
            | "Yuriko, Blade of the Mighty"
            | "Yusri, Fortune's Flame"
            | "Zabaz, the Glimmerwasp"
            | "Zurgo Stormrender"
            | "Éowyn, Lady of Rohan"
    ) {
        return false;
    }
    let mut g = board(db);
    let ground = other(&mut g, db, "Test Ground");
    let fly = other(&mut g, db, "Test Flyer");
    own(&mut g, db, "Island");
    let pilot = own(&mut g, db, "Capital Pilot");
    if matches!(n, "Mogg Toady" | "Goblin Goon") {
        own(&mut g, db, BEAR);
    }
    if n == "Phylactery Lich" {
        lich_anchor(&mut g, db);
    }
    if n == "Kruphix, God of Horizons" {
        own(&mut g, db, "Test Devotion");
        own(&mut g, db, "Test Blue Devotion");
    }
    if n == "The Ancient One" {
        for _ in 0..8 {
            add(&mut g, db, A, "Forest", Graveyard);
        }
    }
    if n == "Ketramose, the New Dawn" {
        for _ in 0..7 {
            add(&mut g, db, A, "Forest", Exile);
        }
    }
    let x = own(&mut g, db, n);
    let has = |k: &str| script.lines().any(|v| v == k);
    let station = script.contains("K:Station:");
    if station || n == "Weatherlight Compleated" {
        assert!(!g.is_creature(x));
        let (kind, amount) = if station {
            (
                "CHARGE",
                script
                    .lines()
                    .find_map(|v| v.strip_prefix("K:Station:"))
                    .unwrap()
                    .parse::<i32>()
                    .unwrap(),
            )
        } else {
            ("PHYRESIS", 4)
        };
        counters(&mut g, x, named(kind), amount - 1);
        assert!(!g.is_creature(x));
        counters(&mut g, x, named(kind), 1);
    }
    if script.contains("K:Crew:") {
        assert!(!g.is_creature(x));
        let act = g
            .legal_actions_of_card(A, x)
            .into_iter()
            .find(|v| matches!(v, Action::Activate { .. }))
            .expect(n);
        g.submit(A, act).unwrap();
        settle(&mut g);
        assert!(g.obj(pilot).tapped);
    }
    assert!(g.is_creature(x), "{n}");
    if stats(&g, x).1 <= 0 {
        counters(&mut g, x, Counter::P1P1, 4);
    }
    assert!(g.attack_candidates().contains(&x), "{n}");
    mutate(&mut g, x).controlled_since = 3;
    assert_eq!(g.attack_candidates().contains(&x), has("K:Haste"), "{n}");
    assert_eq!(g.summoning_sick_for_abilities(x), !has("K:Haste"), "{n}");
    mutate(&mut g, x).controlled_since = 1;
    let flying = station || has("K:Flying");
    if matches!(n, "Mogg Toady" | "Monstrous Hound" | "Goblin Goon") {
        let mut duel = board(db);
        let blocker = other(&mut duel, db, n);
        let attacker = own(&mut duel, db, BEAR);
        assert!(duel.cant_block(blocker), "{n}");
        other(
            &mut duel,
            db,
            if n == "Monstrous Hound" {
                "Island"
            } else {
                BEAR
            },
        );
        assert!(
            duel.can_block(blocker, attacker) && !duel.cant_block(blocker),
            "{n}"
        );
    } else {
        assert!(g.can_block(x, ground) && !g.cant_block(x), "{n}");
    }
    assert_eq!(g.can_block(x, fly), flying || has("K:Reach"), "{n}");
    let clear = matches!(
        n,
        "Willie Lumpkin, Postman" | "Etrata, the Silencer" | "Nephilim Epochal"
    );
    assert_eq!(
        g.can_block(ground, x),
        !clear && !flying && n != "Blightbeetle",
        "{n}"
    );
    assert_eq!(g.can_block(fly, x), !clear, "{n}");
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(x, P(B))],
        },
    )
    .expect(n);
    assert!(!matches!(g.pending(), Decision::DeclareAttackers { .. }));
    true
}

fn equip(g: &mut Game, x: Id, host: Id, foe: Id) {
    mana(g);
    let act = g
        .legal_actions_of_card(A, x)
        .into_iter()
        .find(|v| matches!(v,Action::Activate{choices,..}if choices.targets==vec![vec![O(host)]]))
        .unwrap();
    let mut bad = act.clone();
    if let Action::Activate { choices, .. } = &mut bad {
        choices.targets = vec![vec![O(foe)]];
    }
    assert!(g.check_action(A, &bad).is_err());
    let old = g.obj(x).attached_to;
    g.submit(A, act).unwrap();
    assert_eq!(g.obj(x).attached_to, old);
    settle(g);
    assert_eq!(g.obj(x).attached_to, Some(host));
}

pub(crate) fn equipment(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Assassin Gauntlet"
            | "Biorganic Carapace"
            | "Fishing Pole"
            | "Hankyu"
            | "Luxior and Shadowspear"
            | "Luxior, Giada's Gift"
            | "Mirror Shield"
            | "Multiclass Baldric"
            | "Psychic Paper"
            | "Quickbeast Amulet"
            | "Rakdos Riteknife"
            | "Shuriken"
            | "Sorcerer's Wand"
            | "Starfleet Communicator"
            | "Stormforged Armor"
            | "Swashbuckler's Whip"
            | "Sword of the Paruns"
            | "The Dominion Bracelet"
            | "The Masamune"
            | "The Sword of Kahless"
            | "Trickster's Talisman"
            | "Vorpal Sword"
    ) {
        return false;
    }
    let mut g = board(db);
    let a = own(&mut g, db, BEAR);
    let b = own(&mut g, db, "Wind Drake");
    let foe = other(&mut g, db, BEAR);
    let x = own(&mut g, db, n);
    equip(&mut g, x, a, foe);
    equip(&mut g, x, b, foe);
    change(&mut g, b, Exile);
    assert!(g.battlefield.contains(&a) && g.battlefield.contains(&x));
    assert_eq!(g.obj(x).attached_to, None);
    true
}

pub(crate) fn aura(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Animate Dead"
            | "Artifact Possession"
            | "Bigger on the Inside"
            | "Curse of Vengeance"
            | "Honest Work"
            | "Infinite Reflection"
            | "Nettlevine Blight"
    ) {
        return false;
    }
    let mut g = board(db);
    if n == "Curse of Vengeance" {
        let x = cast(&mut g, db, n, vec![P(B)]);
        assert_eq!(g.curses_on(B), vec![x]);
        assert!(g.curses_on(A).is_empty());
        change(&mut g, x, Hand);
        assert!(g.curses_on(B).is_empty());
        return true;
    }
    let h = match n {
        "Artifact Possession" => own(&mut g, db, "Memnite"),
        "Bigger on the Inside" => own(&mut g, db, "Forest"),
        "Honest Work" => other(&mut g, db, BEAR),
        "Animate Dead" => add(&mut g, db, A, BEAR, Graveyard),
        _ => own(&mut g, db, BEAR),
    };
    let x = cast(&mut g, db, n, vec![O(h)]);
    let host = last(&g, h);
    assert!(g.battlefield.contains(&host));
    assert_eq!(g.obj(x).attached_to, Some(host));
    change(&mut g, host, Exile);
    assert!(g.player(A).graveyard.contains(&last(&g, x)));
    true
}

pub(crate) fn auto(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Darksteel Hydra" | "Necrogen Rotpriest" | "Opal-Eye, Konda's Yojimbo" | "Phylactery Lich"
    ) {
        return false;
    }
    let mut g = board(db);
    if n == "Opal-Eye, Konda's Yojimbo" {
        let x = other(&mut g, db, n);
        let a = own(&mut g, db, BEAR);
        assert_eq!(stats(&g, x), (1, 4));
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(a, P(B))],
            },
        )
        .unwrap();
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareBlockers { .. })
        });
        g.submit(
            B,
            Action::DeclareBlockers {
                blocks: vec![(x, a)],
            },
        )
        .unwrap();
        advance(&mut g, |s| s.step == Step::Main2);
        assert_eq!(stats(&g, x), (2, 5));
        assert_eq!(g.obj(x).damage, 2);
        assert!(g.player(A).graveyard.contains(&last(&g, a)));
        return true;
    }
    if n == "Phylactery Lich" {
        lich_anchor(&mut g, db);
    }
    let x = own(&mut g, db, n);
    if n == "Necrogen Rotpriest" {
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(x, P(B))],
            },
        )
        .unwrap();
        advance(&mut g, |s| s.step == Step::Main2);
        assert_eq!(g.player(B).life, 19);
        assert_eq!(g.player_counter(B, &named("POISON")), 3);
    } else {
        if n == "Darksteel Hydra" {
            counters(&mut g, x, named("OIL"), 4);
        }
        assert!(kw(&g, x, "Indestructible"));
        cast(&mut g, db, "Murder", vec![O(x)]);
        assert!(g.battlefield.contains(&x));
        let y = own(&mut g, db, BEAR);
        cast(&mut g, db, "Murder", vec![O(y)]);
        assert!(g.player(A).graveyard.contains(&last(&g, y)));
    }
    true
}

pub(crate) fn hexproof(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "As Luck Would Have It" | "Hedron Alignment" | "Kaya, Intangible Slayer" | "Lich's Mastery"
    ) {
        return false;
    }
    db.add_custom_card("Name:Crest Bounce\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Hand | ValidTgts$ Permanent");
    for owner in [A, B] {
        let mut g = board(db);
        let x = add(&mut g, db, owner, n, Battlefield);
        let src = add(&mut g, db, A, "Crest Bounce", Hand);
        let ok = owner == A;
        assert_eq!(
            g.legal_actions_of_card(A, src).iter().any(
                |act| matches!(act,Action::Cast{choices,..} if choices.targets==vec![vec![O(x)]])
            ),
            ok
        );
        assert_eq!(g.submit(A, Action::cast(src, vec![O(x)])).is_ok(), ok);
        if ok {
            settle(&mut g);
            assert!(g.player(A).hand.contains(&last(&g, x)));
        } else {
            assert!(g.battlefield.contains(&x));
        }
    }
    true
}
pub(crate) fn evasion(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Canoptek Wraith"
            | "Etrata, the Silencer"
            | "Gornog, the Red Reaper"
            | "Hierophant Bio-Titan"
            | "Jeskai Infiltrator"
            | "Kargan Intimidator"
            | "Nephilim Epochal"
            | "Nightkin Ambusher"
            | "Psychic Paper"
            | "Wall Crawl"
            | "Willie Lumpkin, Postman"
    ) {
        return false;
    }
    let mut g = board(db);
    let weak = other(&mut g, db, BEAR);
    let heavy = other(&mut g, db, "Hill Giant");
    let x = own(&mut g, db, n);
    match n {
        "Gornog, the Red Reaper" | "Kargan Intimidator" => {
            let cow = sample(&mut g, db, B, "Creature Coward", "1");
            let war = sample(&mut g, db, A, "Creature Warrior", "1");
            assert!(g.can_block(weak, war) && !g.can_block(cow, war));
            change(&mut g, x, Exile);
            assert!(g.can_block(cow, war));
        }
        "Jeskai Infiltrator" => {
            assert!(!g.can_block(weak, x));
            own(&mut g, db, BEAR);
            assert!(g.can_block(weak, x));
        }
        "Hierophant Bio-Titan" => {
            assert!(!g.can_block(weak, x) && g.can_block(heavy, x));
        }
        "Nephilim Epochal" => {
            let colorless = other(&mut g, db, "Memnite");
            assert!(!g.can_block(weak, x) && g.can_block(colorless, x));
        }
        "Nightkin Ambusher" => {
            assert!(g.can_block(weak, x));
            g.dev(DevOp::PlayerCounters {
                player: B,
                kind: named("RAD"),
                delta: 1,
            })
            .unwrap();
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(x, P(B))],
                },
            )
            .unwrap();
            assert!(!g.can_block(weak, x));
        }
        "Wall Crawl" => {
            let wall = other(&mut g, db, "Wall of Wood");
            let spider = sample(&mut g, db, A, "Creature Spider", "1");
            assert!(!g.can_block(wall, spider) && g.can_block(weak, spider));
            change(&mut g, x, Exile);
            assert!(g.can_block(wall, spider));
        }
        "Psychic Paper" => {
            let host = own(&mut g, db, BEAR);
            assert!(g.can_block(weak, host));
            equip(&mut g, x, host, weak);
            assert!(!g.can_block(weak, host));
            change(&mut g, x, Exile);
            assert!(g.can_block(weak, host));
        }
        _ => {
            let host = own(&mut g, db, BEAR);
            assert!(g.can_block(weak, host) && !g.can_block(weak, x) && !g.can_block(heavy, x));
        }
    }
    true
}

pub(crate) fn anthem(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Alacrian Armory"
            | "Angel of Jubilation"
            | "Ashling's Prerogative"
            | "Aurification"
            | "Brenard, Ginger Sculptor"
            | "Call to Arms"
            | "Cayth, Famed Mechanist"
            | "Dr. Joseph M'Benga"
            | "Eldrazi Monument"
            | "Everett K. Ross, Hapless Attaché"
            | "Garland, Royal Kidnapper"
            | "Hand of the Praetors"
            | "Henry Wu, InGen Geneticist"
            | "Kozilek, the Broken Reality"
            | "Leyline of Hope"
            | "Minthara of the Absolute"
            | "Phabine, Boss's Confidant"
            | "Raggadragga, Goreguts Boss"
            | "Rikala, Homarid King"
            | "Rohgahh of Kher Keep"
            | "Sala, Deck Boss"
            | "Squadron Carrier"
            | "Stridehangar Automaton"
            | "Syr Joshua and Syr Saxon"
            | "The Borg Queen"
            | "Tidal Influence"
            | "Tocasia, Dig Site Mentor"
            | "Twins of Discord"
            | "Yarus, Roar of the Old Gods"
    ) {
        return false;
    }
    let mut g = board(db);
    if n == "Cayth, Famed Mechanist" {
        own(&mut g, db, n);
        let x = cast(&mut g, db, BEAR, vec![]);
        assert!(
            stats(&g, x) == (3, 3)
                || g.battlefield
                    .iter()
                    .any(|&id| g.obj(id).token && g.obj(id).card.name.contains("Servo"))
        );
        return true;
    }
    if n == "Ashling's Prerogative" {
        let a = own(&mut g, db, BEAR);
        let b = own(&mut g, db, "Llanowar Elves");
        let x = cast(&mut g, db, n, vec![]);
        assert_ne!(kw(&g, a, "Haste"), kw(&g, b, "Haste"));
        change(&mut g, x, Exile);
        assert!(!kw(&g, a, "Haste") && !kw(&g, b, "Haste"));
        return true;
    }
    if n == "Twins of Discord" {
        let id = own(&mut g, db, "Memnite");
        let x = own(&mut g, db, n);
        assert!(kw(&g, id, "Bloodthirst(2)"));
        change(&mut g, x, Exile);
        assert!(!kw(&g, id, "Bloodthirst"));
        return true;
    }
    if n == "Syr Joshua and Syr Saxon" {
        let x = own(&mut g, db, n);
        let y = own(&mut g, db, n);
        let z = own(&mut g, db, BEAR);
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(x, P(B)), (z, P(B))],
            },
        )
        .unwrap();
        advance(&mut g, |s| {
            matches!(s.pending(), Decision::DeclareBlockers { .. }) || s.step == Step::Main2
        });
        assert_eq!(stats(&g, z), (3, 2));
        assert!(g.battlefield.contains(&y));
        return true;
    }
    let y = match n {
        "Brenard, Ginger Sculptor" => sample(&mut g, db, A, "Artifact Creature Golem", "2"),
        "Stridehangar Automaton" => sample(&mut g, db, A, "Artifact Creature Thopter", "2"),
        "Kozilek, the Broken Reality" | "The Borg Queen" => own(&mut g, db, "Memnite"),
        "Rohgahh of Kher Keep" => own(&mut g, db, "Kobolds of Kher Keep"),
        "Hand of the Praetors" => own(&mut g, db, "Glistener Elf"),
        "Raggadragga, Goreguts Boss" => own(&mut g, db, "Llanowar Elves"),
        "Tidal Influence" => own(&mut g, db, "Wind Drake"),
        "Sala, Deck Boss" => own(&mut g, db, "Elvish Refueler"),
        "Henry Wu, InGen Geneticist" => sample(&mut g, db, A, "Creature Human", "2"),
        "Call to Arms" => sample(&mut g, db, A, "Creature Human", "W"),
        _ => own(&mut g, db, BEAR),
    };
    match n {
        "Everett K. Ross, Hapless Attaché" => g.seat.commanders.push((A, y)),
        "Garland, Royal Kidnapper" => mutate(&mut g, y).owner = B,
        "Phabine, Boss's Confidant" => mutate(&mut g, y).token = true,
        "Dr. Joseph M'Benga" | "Aurification" => counters(&mut g, y, named("GOLD"), 1),
        "Leyline of Hope" => {
            g.dev(DevOp::Life {
                player: A,
                life: 27,
            })
            .unwrap();
        }

        "Call to Arms" => {
            sample(&mut g, db, B, "Creature Human", "W");
        }
        _ => {}
    }
    g.refresh();
    let base = stats(&g, y);
    let x = if n == "Call to Arms" {
        cast(&mut g, db, n, vec![])
    } else {
        own(&mut g, db, n)
    };
    match n {
        "Minthara of the Absolute" => {
            g.mem.intensity.insert(x, 2);
            g.refresh();
        }
        "Rikala, Homarid King" => counters(&mut g, x, named("TIDE"), 2),
        "Tidal Influence" => {
            counters(&mut g, x, named("TIDE"), 1);
            assert_eq!(stats(&g, y), (base.0 - 2, base.1));
            counters(&mut g, x, named("TIDE"), 2);
        }
        "Squadron Carrier" => counters(&mut g, x, named("CHARGE"), 10),
        _ => {}
    }
    let (p, t, k) = match n {
        "Alacrian Armory" => (0, 1, "Vigilance"),
        "Everett K. Ross, Hapless Attaché" => (1, 1, "Lifelink"),
        "Brenard, Ginger Sculptor" => (2, 2, "Trample"),
        "Garland, Royal Kidnapper"
        | "Raggadragga, Goreguts Boss"
        | "The Borg Queen"
        | "Rohgahh of Kher Keep"
        | "Leyline of Hope" => (2, 2, ""),
        "Angel of Jubilation"
        | "Call to Arms"
        | "Hand of the Praetors"
        | "Stridehangar Automaton" => (1, 1, ""),
        "Eldrazi Monument" => (1, 1, "Flying"),
        "Kozilek, the Broken Reality" => (3, 2, ""),
        "Minthara of the Absolute" | "Rikala, Homarid King" | "Tidal Influence" => (2, 0, ""),
        "Aurification" => (0, 0, "Defender"),
        "Dr. Joseph M'Benga" => (0, 0, "Hexproof"),
        "Henry Wu, InGen Geneticist" => (0, 0, "Exploit"),
        "Phabine, Boss's Confidant" | "Sala, Deck Boss" | "Yarus, Roar of the Old Gods" => {
            (0, 0, "Haste")
        }
        "Squadron Carrier" => (0, 0, "Flying"),
        "Tocasia, Dig Site Mentor" => (0, 0, "Vigilance"),
        _ => panic!("{n}"),
    };
    assert_eq!(stats(&g, y), (base.0 + p, base.1 + t), "{n}");
    if !k.is_empty() {
        assert!(kw(&g, y, k), "{n}");
    }
    change(&mut g, x, Exile);
    assert_eq!(stats(&g, y), base, "{n}");
    if !k.is_empty() {
        assert!(!kw(&g, y, k), "{n}");
    }
    true
}

pub(crate) fn conditional(db: &mut CardDb, n: &str) -> bool {
    let mut g = board(db);
    let x = own(&mut g, db, n);
    match n {
        "Angel of Vitality" | "Honor Troll" => {
            let (p, t) = stats(&g, x);
            for life in [24, 25, 24] {
                g.dev(DevOp::Life { player: A, life }).unwrap();
                let delta = if life == 25 {
                    if n == "Honor Troll" {
                        (2, 1)
                    } else {
                        (2, 2)
                    }
                } else {
                    (0, 0)
                };
                assert_eq!(stats(&g, x), (p + delta.0, t + delta.1));
            }
        }
        "Bane, Lord of Darkness" => {
            for life in [11, 10, 11] {
                g.dev(DevOp::Life { player: A, life }).unwrap();
                assert_eq!(kw(&g, x, "Indestructible"), life == 10);
            }
        }
        "Cait, Cage Brawler" | "Kefka, Dancing Mad" => {
            let y = other(&mut g, db, n);
            assert!(kw(&g, x, "Indestructible") && !kw(&g, y, "Indestructible"));
        }
        "Desert Were-Worm" | "Herald of Leshrac" | "Katara, Seeking Revenge" => {
            let (p, t) = stats(&g, x);
            if n == "Katara, Seeking Revenge" {
                add(&mut g, db, A, "Academic Probation", Graveyard);
            } else {
                let y = own(&mut g, db, "Mountain");
                if n == "Herald of Leshrac" {
                    mutate(&mut g, y).owner = B;
                    g.refresh();
                }
            }
            assert_eq!(
                stats(&g, x),
                if n == "Desert Were-Worm" {
                    (p + 2, t)
                } else {
                    (p + 1, t + 1)
                }
            );
        }
        "Essence Channeler" => {
            assert!(!kw(&g, x, "Flying"));
            cast(&mut g, db, "Shock", vec![P(A)]);
            assert!(kw(&g, x, "Flying") && kw(&g, x, "Vigilance"));
        }
        "Grist, the Hunger Tide" => {
            assert!(!g.is_creature(x));
            let y = add(&mut g, db, A, n, Hand);
            assert!(g.is_creature(y));
        }
        "Hero of Bretagard" => {
            for i in 1..=10 {
                counters(&mut g, x, Counter::P1P1, 1);
                assert_eq!(kw(&g, x, "Flying"), i >= 5);
                assert_eq!(kw(&g, x, "Indestructible"), i == 10);
            }
        }
        "Homarid" => {
            let (p, t) = stats(&g, x);
            for v in [-1, 0, 1] {
                counters(&mut g, x, named("TIDE"), 1);
                assert_eq!(stats(&g, x), (p + v, t + v));
            }
        }
        "Hundred-Battle Veteran" => {
            let (p, t) = stats(&g, x);
            let y = own(&mut g, db, BEAR);
            for c in ["GOLD", "TIDE"] {
                counters(&mut g, y, named(c), 1);
            }
            assert_eq!(stats(&g, x), (p, t));
            counters(&mut g, y, named("TIME"), 1);
            assert_eq!(stats(&g, x), (p + 2, t + 4));
        }
        "Idol of False Gods"
        | "Squadron Carrier"
        | "Inspirit, Flagship Vessel"
        | "Weatherlight Compleated" => {
            let (c, r) = match n {
                "Idol of False Gods" => (Counter::P1P1, 8),
                "Weatherlight Compleated" => (named("PHYRESIS"), 4),
                "Squadron Carrier" => (named("CHARGE"), 10),
                _ => (named("CHARGE"), 8),
            };
            counters(&mut g, x, c.clone(), r - 1);
            assert!(!g.is_creature(x));
            counters(&mut g, x, c, 1);
            assert!(g.is_creature(x));
        }
        "Majestic Myriarch" => {
            assert_eq!(stats(&g, x), (2, 2));
            own(&mut g, db, BEAR);
            assert_eq!(stats(&g, x), (4, 4));
        }
        "Master of Cruelties" => {
            let y = own(&mut g, db, BEAR);
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(x, P(B)), (y, P(B))]
                    }
                )
                .is_err());
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(x, P(B))],
                },
            )
            .unwrap();
        }
        "Omnath, Locus of the Void" | "Ozai, the Phoenix King" => {
            let (p, t) = stats(&g, x);
            for i in [5, 1] {
                g.dev(DevOp::Mana {
                    player: A,
                    colors: vec![3],
                    amount: i,
                })
                .unwrap();
                if n.starts_with("Ozai") {
                    assert_eq!(kw(&g, x, "Flying"), i == 1);
                } else {
                    let v = if i == 5 { 5 } else { 6 };
                    assert_eq!(stats(&g, x), (p + v, t + v));
                }
            }
        }
        "Sokrates, Athenian Teacher" => {
            assert!(kw(&g, x, "Hexproof"));
            mutate(&mut g, x).tapped = true;
            g.refresh();
            assert!(!kw(&g, x, "Hexproof"));
        }
        "Storied Veteran" => {
            mana(&mut g);
            let y = add(&mut g, db, A, n, Graveyard);
            let a = g
                .legal_actions_of_card(A, y)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            settle(&mut g);
            assert!(g.battlefield.contains(&last(&g, y)));
        }
        "Super-Adaptoid" => {
            let p = stats(&g, x).0;
            own(&mut g, db, "Isamaru, Hound of Konda");
            assert_eq!(stats(&g, x).0, p + 1);
        }
        "Tom Bombadil" => {
            db.add_custom_card("Name:Crest Saga\nManaCost:1\nTypes:Enchantment Saga");
            let y = own(&mut g, db, "Crest Saga");
            assert!(!kw(&g, x, "Hexproof"));
            counters(&mut g, y, named("LORE"), 4);
            assert!(kw(&g, x, "Hexproof") && kw(&g, x, "Indestructible"));
        }
        "Ulamog, the Defiler" => {
            counters(&mut g, x, Counter::P1P1, 3);
            assert!(kw(&g, x, "Annihilator"));
        }

        "Grand Master of Flowers" => {
            let current = g
                .obj(x)
                .counters
                .get(&named("LOYALTY"))
                .copied()
                .unwrap_or(0);
            counters(&mut g, x, named("LOYALTY"), 6 - current);
            assert!(!g.is_creature(x));
            counters(&mut g, x, named("LOYALTY"), 1);
            assert_eq!(stats(&g, x), (7, 7));
            assert!(kw(&g, x, "Flying") && kw(&g, x, "Indestructible"));
        }
        "Kaito, Bane of Nightmares" => {
            let y = other(&mut g, db, n);
            mutate(&mut g, y).counters.insert(named("LOYALTY"), 4);
            counters(&mut g, x, named("LOYALTY"), 1);
            assert!(g.is_creature(x) && kw(&g, x, "Hexproof"));
            assert_eq!(stats(&g, x), (3, 4));
            assert!(g.battlefield.contains(&y) && !g.is_creature(y) && !kw(&g, y, "Hexproof"));
        }
        "Zurgo and Ojutai" => {
            let mut g = board(db);
            let y = cast(&mut g, db, n, vec![]);
            assert!(kw(&g, y, "Hexproof"));
            advance(&mut g, |s| s.active == B && s.step == Step::Main1);
            assert!(!kw(&g, y, "Hexproof"));
        }
        "Urborg Scavengers" => {
            let mut g = board(db);
            let d = add(&mut g, db, A, "Wind Drake", Graveyard);
            let y = cast(&mut g, db, n, vec![]);
            assert!(kw(&g, y, "Flying"));
            let ex = last(&g, d);
            change(&mut g, ex, Graveyard);
            assert!(!kw(&g, y, "Flying"));
        }
        "Centaur of Attention" => {
            let mut g = board(db);
            let q = add(&mut g, db, A, n, Hand);
            mana(&mut g);
            g.submit(A, Action::cast(q, vec![])).unwrap();
            let es = advance(&mut g, |v| {
                v.stack.is_empty() && matches!(v.pending(), Decision::Priority { .. })
            });
            let mut freq = [0; 6];
            for e in es {
                if let Event::DiceRolled {
                    result, sides: 6, ..
                } = e
                {
                    freq[(result - 1) as usize] += 1;
                }
            }
            assert_eq!(freq.iter().sum::<i32>(), 5);
            let size = 3 + freq.into_iter().max().unwrap();
            assert_eq!(stats(&g, last(&g, q)), (size, size));
        }
        "Mairsil, the Pretender" => {
            let y = add(&mut g, db, A, "Shivan Dragon", Exile);
            mana(&mut g);
            assert!(!g
                .legal_actions_of_card(A, x)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            counters(&mut g, y, named("CAGE"), 1);
            let act = g
                .legal_actions_of_card(A, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            let (p, t) = stats(&g, x);
            g.submit(A, act).unwrap();
            settle(&mut g);
            assert_eq!(stats(&g, x), (p + 1, t));
        }
        "Nicol Bolas, Dragon-God" => {
            let count = |g: &Game| {
                g.legal_actions_of_card(A, x)
                    .into_iter()
                    .filter_map(|a| {
                        if let Action::Activate { index, .. } = a {
                            Some(index)
                        } else {
                            None
                        }
                    })
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            };
            let before = count(&g);
            let y = other(&mut g, db, "Jace Beleren");
            assert!(count(&g) > before);
            change(&mut g, y, Exile);
            assert_eq!(count(&g), before);
        }

        _ => return false,
    }
    true
}
