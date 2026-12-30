//! Additional boards for cards that grant abilities, change type, or modify combat damage.
//! Each catalog pass shares its CardDb. A fresh game isolates the two branches of each check.
use mtg_engine::{
    card::CounterKind as Counter,
    decision::Purpose,
    Target::{Object as O, Player as P},
    Zone::{Battlefield, Exile, Graveyard, Hand, Library},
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
    scenario::build(db,&serde_json::from_value(json!({"name":"peak","players":[{"library":lib},{"library":lib}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap()).unwrap()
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
    let n = format!("Peak {types} {cost}");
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
fn attack(g: &mut Game, ids: &[Id]) {
    advance(g, |v| {
        matches!(v.pending(), Decision::DeclareAttackers { .. })
    });
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: ids.iter().map(|&x| (x, P(B))).collect(),
        },
    )
    .unwrap();
    advance(g, |v| {
        matches!(v.pending(), Decision::DeclareBlockers { .. }) || v.step == Step::Main2
    });
}
fn equip(g: &mut Game, x: Id, to: Id) {
    mana(g);
    let a=g.legal_actions_of_card(A,x).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&t|t==O(to)))).unwrap();
    g.submit(A, a).unwrap();
    settle(g);
    assert_eq!(g.obj(x).attached_to, Some(to));
}

pub fn aura(db: &mut CardDb, n: &str) -> bool {
    let mut g = board(db);
    let target = match n {
        "Archnemesis" | "Psychic Possession" | "Tenuous Truce" | "Curse of Echoes"
        | "Maddening Hex" | "Curse of Silence" => P(B),
        "Airtight Alibi" | "Secret Invasion" => O(own(&mut g, db, BEAR)),
        "Carry Away" => O(other(&mut g, db, "Bonesplitter")),
        "Genju of the Fields" | "Tourach's Gate" => O(own(&mut g, db, "Plains")),
        "Relic Putrescence" => O(other(&mut g, db, "Memnite")),
        _ => return false,
    };
    let x = add(&mut g, db, A, n, Hand);
    mana(&mut g);
    let wrong = match target {
        P(_) => O(own(&mut g, db, BEAR)),
        _ => P(B),
    };
    assert!(
        g.clone().submit(A, Action::cast(x, vec![wrong])).is_err(),
        "{n}"
    );
    if matches!(n, "Archnemesis" | "Psychic Possession" | "Tenuous Truce") {
        assert!(g.clone().submit(A, Action::cast(x, vec![P(A)])).is_err());
    }
    g.submit(A, Action::cast(x, vec![target])).unwrap();
    settle(&mut g);
    let aura = last(&g, x);
    assert!(g.battlefield.contains(&aura), "{n}");
    match target {
        O(host) => {
            assert_eq!(g.obj(aura).attached_to, Some(host), "{n}");
            change(&mut g, host, Exile);
            assert_eq!(g.obj(last(&g, aura)).zone, Graveyard, "{n}");
        }
        P(_) => {
            change(&mut g, aura, Exile);
            assert_eq!(g.obj(last(&g, aura)).zone, Exile);
        }
    }
    // Exercise each enchantment's own trigger, including player attachments.
    crate::peak_tests::verify(n);
    true
}

pub fn evasion(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Bast, Panther Goddess"
            | "Boldwyr Intimidator"
            | "Burden of Proof"
            | "Cryptic Coat"
            | "Graaz, Unstoppable Juggernaut"
            | "Heat Wave"
            | "Security Bypass"
            | "Vortex Runner"
            | "Departed Deckhand"
            | "Manta Ray"
            | "Nimble Trapfinder"
    ) {
        return false;
    }
    let mut g = board(db);
    let y = own(&mut g, db, BEAR);
    let z = other(&mut g, db, BEAR);
    match n {
        "Bast, Panther Goddess" => {
            let x = own(&mut g, db, n);
            assert!(g.cant_block(x) || !g.can_block(x, z));
            own(&mut g, db, "Memnite");
            assert!(!g.cant_block(x) && g.can_block(x, z));
        }
        "Boldwyr Intimidator" => {
            let x = own(&mut g, db, n);
            let c = sample(&mut g, db, B, "Creature Coward", "R");
            assert!(!g.can_block(c, x) && g.can_block(c, y) && g.can_block(z, x));
        }
        "Burden of Proof" => {
            let d = sample(&mut g, db, B, "Creature Detective", "U");
            let x = cast(&mut g, db, n, vec![O(y)]);
            assert!(!g.can_block(y, d) && g.can_block(y, z));
            change(&mut g, x, Exile);
            assert!(g.can_block(y, d));
        }
        "Cryptic Coat" => {
            let gear = cast(&mut g, db, n, vec![]);
            let face = g.obj(gear).attached_to.unwrap();
            assert!(g.is_face_down(face));
            assert!(!g.can_block(z, face) && g.can_block(z, y));
            change(&mut g, gear, Exile);
            assert!(g.can_block(z, face));
        }
        "Graaz, Unstoppable Juggernaut" => {
            let x = own(&mut g, db, n);
            let w = other(&mut g, db, "Wall of Stone");
            assert!(!g.can_block(w, y) && g.can_block(z, y));
            change(&mut g, x, Exile);
            assert!(g.can_block(w, y));
        }
        "Heat Wave" => {
            let x = own(&mut g, db, n);
            let u = other(&mut g, db, "Wind Drake");
            assert!(!g.can_block(u, y) && g.can_block(z, y));
            change(&mut g, x, Exile);
            assert!(g.can_block(u, y));
        }
        "Security Bypass" => {
            cast(&mut g, db, n, vec![O(y)]);
            let m = own(&mut g, db, "Memnite");
            let mut solo = g.clone();
            advance(&mut solo, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            g = solo.clone();
            solo.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(y, P(B))],
                },
            )
            .unwrap();
            assert!(!solo.can_block(z, y));
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(y, P(B)), (m, P(B))],
                },
            )
            .unwrap();
            assert!(g.can_block(z, y));
        }
        "Vortex Runner" => {
            let x = own(&mut g, db, n);
            for _ in 0..7 {
                own(&mut g, db, "Island");
            }
            assert!(g.can_block(z, x));
            assert_eq!(stats(&g, x), (2, 3));
            own(&mut g, db, "Island");
            assert!(!g.can_block(z, x));
            assert_eq!(stats(&g, x), (3, 3));
        }
        "Departed Deckhand" => {
            let x = own(&mut g, db, n);
            let s = sample(&mut g, db, B, "Creature Spirit", "W");
            assert!(!g.can_block(z, x) && g.can_block(s, x));
        }
        "Manta Ray" => {
            own(&mut g, db, "Island");
            let x = own(&mut g, db, n);
            let u = other(&mut g, db, "Wind Drake");
            assert!(!g.can_block(z, x) && g.can_block(u, x));
        }
        "Nimble Trapfinder" => {
            let x = own(&mut g, db, n);
            assert!(g.can_block(z, x));
            cast(&mut g, db, "Prodigal Sorcerer", vec![]);
            assert!(!g.can_block(z, x));
        }
        _ => unreachable!(),
    }
    true
}

pub fn hexproof(db: &mut CardDb, n: &str) -> bool {
    if matches!(n, "Eradicator Valkyrie" | "Volatile Stormdrake") {
        for controller in [A, B] {
            let mut g = board(db);
            let target = add(&mut g, db, controller, n, Battlefield);
            let other_creature = other(&mut g, db, BEAR);
            let walker = own(&mut g, db, "Chandra Nalaar");
            let hand = add(&mut g, db, A, "Shock", Hand);
            mana(&mut g);
            let actions = g.legal_actions_of_card(A, walker);
            let targets = |a: &Action, t| matches!(a, Action::Activate { choices, .. }
                if choices.targets.iter().flatten().any(|&x| x == O(t)));
            assert_eq!(actions.iter().any(|a| targets(a, target)), controller == A);
            let mut attempt = actions.iter().find(|a| targets(a, other_creature)).unwrap().clone();
            if let Action::Activate { choices, .. } = &mut attempt {
                for x in choices.targets.iter_mut().flatten() {
                    if *x == O(other_creature) { *x = O(target); }
                }
            }
            assert_eq!(g.clone().submit(A, attempt).is_ok(), controller == A);
            // A creature's triggered ability checks the same restriction only on the Drake.
            let mut trigger = g.clone();
            let etb = add(&mut trigger, db, A, "Man-o'-War", Hand);
            trigger.submit(A, Action::cast(etb, vec![])).unwrap();
            advance(&mut trigger, |g| matches!(g.pending(), Decision::PickTargets { .. }));
            let Decision::PickTargets { options, .. } = trigger.pending() else { unreachable!() };
            assert!(options.contains(&O(other_creature)));
            let allowed = controller == A || n == "Eradicator Valkyrie";
            assert_eq!(options.contains(&O(target)), allowed, "{n}");
            assert_eq!(trigger.submit(A, Action::PickTargets { targets: vec![O(target)] }).is_ok(), allowed);
            // A spell can still target it regardless of its controller.
            g.submit(A, Action::cast(hand, vec![O(target)])).unwrap();
        }
        return true;
    }
    if !matches!(n, "Nine Lives" | "Nullhide Ferox") {
        return false;
    }
    for controller in [A, B] {
        let mut g = board(db);
        let target = add(&mut g, db, controller, n, Battlefield);
        let hand = add(&mut g, db, A, "Boomerang", Hand);
        mana(&mut g);
        let permitted = controller == A && n == "Nine Lives";
        let offered=g.legal_actions_of_card(A,hand).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|&x|x==O(target))));
        assert_eq!(offered, permitted, "{n}");
        assert_eq!(
            g.submit(A, Action::cast(hand, vec![O(target)])).is_ok(),
            permitted
        );
        if permitted {
            settle(&mut g);
            assert!(g.player(A).lost);
            assert_eq!(g.obj(last(&g, target)).zone, Hand);
        } else {
            assert!(g.battlefield.contains(&target));
            assert!(g.player(A).hand.contains(&hand));
        }
    }
    true
}

pub fn anthem(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "All-Out Assault"
            | "Brothers Yamazaki"
            | "Henzie \"Toolbox\" Torre"
            | "Kid Loki"
            | "Colonel Autumn"
            | "Commander Mustard"
            | "Firion, Wild Rose Warrior"
            | "Old One Eye"
            | "Roar of Resistance"
            | "Runadi, Behemoth Caller"
            | "Soaring Lightbringer"
            | "Somberwald Beastmaster"
            | "Sorin, Vengeful Bloodlord"
            | "Storvald, Frost Giant Jarl"
            | "Teysa Karlov"
            | "Extraction Integrant"
            | "Lavaleaper"
            | "Admiral Beckett Brass"
            | "Crown of Convergence"
            | "Ixidor, Reality Sculptor"
            | "Path of Bravery"
            | "Trostani Discordant"
            | "Bruenor Battlehammer"
            | "Diligent Zookeeper"
            | "Heroes' Podium"
            | "Moraug, Fury of Akoum"
            | "Thelon of Havenwood"
            | "Cid, Timeless Artificer"
            | "Infinite Hourglass"
            | "Jihad"
            | "Kangee, Aerie Keeper"
            | "Konda's Banner"
            | "Minthara, Merciless Soul"
            | "Wilt-Leaf Liege"
    ) {
        return false;
    }
    // Blitz is a casting permission. Other cards use a face-down actor,
    // choose a player/color as they enter or require a legendary equip target.
    if matches!(
        n,
        "Henzie \"Toolbox\" Torre" | "Ixidor, Reality Sculptor" | "Jihad" | "Konda's Banner"
    ) {
        crate::peak_tests::verify(n);
        return true;
    }
    let mut g = board(db);
    let ty = match n {
        "Colonel Autumn" | "Heroes' Podium" => "Legendary Creature Knight",
        "Commander Mustard" => "Creature Soldier",
        "Soaring Lightbringer" => "Enchantment Creature Beast",
        "Extraction Integrant" | "Cid, Timeless Artificer" => "Artifact Creature Construct",
        "Admiral Beckett Brass" => "Creature Pirate",
        "Diligent Zookeeper" => "Creature Cat Beast",
        "Thelon of Havenwood" => "Creature Fungus",
        "Kangee, Aerie Keeper" => "Creature Bird",
        _ => "Creature Bear",
    };
    let cost = if n == "Wilt-Leaf Liege" { "W G" } else { "G" };
    let (x, y, z) = if n == "Brothers Yamazaki" {
        let y = own(&mut g, db, n);
        let z = other(&mut g, db, BEAR);
        let x = own(&mut g, db, n);
        (x, y, z)
    } else {
        let y = sample(&mut g, db, A, ty, cost);
        let z = sample(&mut g, db, B, ty, cost);
        if matches!(
            n,
            "Roar of Resistance" | "Somberwald Beastmaster" | "Teysa Karlov"
        ) {
            mutate(&mut g, y).token = true;
            mutate(&mut g, z).token = true;
            g.refresh();
        }
        if n == "Heroes' Podium" {
            own(&mut g, db, "Isamaru, Hound of Konda");
        }
        if n == "Crown of Convergence" {
            add(&mut g, db, A, BEAR, Library);
        }
        let x = own(&mut g, db, n);
        (x, y, z)
    };
    match n {
        "Kid Loki" => {
            assert!(!kw(&g, y, "Hexproof"));
            cast(&mut g, db, "Battlegrowth", vec![O(y)]);
        }
        "Firion, Wild Rose Warrior" | "Bruenor Battlehammer" => {
            let gear = own(&mut g, db, "Bonesplitter");
            equip(&mut g, gear, y);
        }
        "Runadi, Behemoth Caller" => {
            counters(&mut g, y, Counter::P1P1, 2);
            assert!(!kw(&g, y, "Haste"));
            counters(&mut g, y, Counter::P1P1, 1);
        }
        "Moraug, Fury of Akoum" => attack(&mut g, &[y]),
        "Thelon of Havenwood" => {
            for a in [y, z] {
                counters(&mut g, a, Counter::Named("SPORE".into()), 2);
            }
        }
        "Infinite Hourglass" => counters(&mut g, x, Counter::Named("TIME".into()), 2),
        "Kangee, Aerie Keeper" => counters(&mut g, x, Counter::Named("FEATHER".into()), 2),
        "Minthara, Merciless Soul" => {
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: Counter::Named("EXPERIENCE".into()),
                delta: 1,
            })
            .unwrap();
        }
        _ => {}
    }
    let keys: &[&str] = match n {
        "All-Out Assault" | "Somberwald Beastmaster" => &["Deathtouch"],
        "Brothers Yamazaki"
        | "Firion, Wild Rose Warrior"
        | "Roar of Resistance"
        | "Runadi, Behemoth Caller"
        | "Lavaleaper" => &["Haste"],
        "Kid Loki" => &["Hexproof"],
        "Colonel Autumn" => &["Exploit"],
        "Commander Mustard" => &["Vigilance", "Haste", "Trample"],
        "Old One Eye" => &["Trample"],
        "Soaring Lightbringer" => &["Flying"],
        "Sorin, Vengeful Bloodlord" => &["Lifelink"],
        "Storvald, Frost Giant Jarl" => &["Ward"],
        "Teysa Karlov" => &["Vigilance", "Lifelink"],
        "Extraction Integrant" => &["Menace"],
        _ => &[],
    };
    let (p, t) = match n {
        "All-Out Assault"
        | "Admiral Beckett Brass"
        | "Crown of Convergence"
        | "Path of Bravery"
        | "Trostani Discordant"
        | "Heroes' Podium"
        | "Cid, Timeless Artificer" => (1, 1),
        "Brothers Yamazaki"
        | "Diligent Zookeeper"
        | "Thelon of Havenwood"
        | "Kangee, Aerie Keeper"
        | "Wilt-Leaf Liege" => (2, 2),
        "Bruenor Battlehammer" | "Infinite Hourglass" => (2, 0),
        "Moraug, Fury of Akoum" | "Minthara, Merciless Soul" => (1, 0),
        _ => (0, 0),
    };
    let global = matches!(
        n,
        "Lavaleaper" | "Thelon of Havenwood" | "Infinite Hourglass" | "Kangee, Aerie Keeper"
    );
    let before = stats(&g, y);
    let enemy = stats(&g, z);
    for k in keys {
        assert!(kw(&g, y, k), "{n} missing {k}");
        assert_eq!(kw(&g, z, k), global, "{n} opposing {k}");
    }
    change(&mut g, x, Exile);
    assert_eq!(stats(&g, y), (before.0 - p, before.1 - t), "{n} allied");
    assert_eq!(
        stats(&g, z),
        if global {
            (enemy.0 - p, enemy.1 - t)
        } else {
            enemy
        },
        "{n} opposing"
    );
    for k in keys {
        assert!(!kw(&g, y, k) && !kw(&g, z, k), "{n} retained {k}");
    }
    true
}

pub fn conditional(db: &mut CardDb, n: &str) -> bool {
    if !matches!(
        n,
        "Aeve, Progenitor Ooze"
            | "Camato Scout"
            | "Coalition Construct"
            | "Desmond Miles"
            | "Duelist of the Mind"
            | "Earthen Ally"
            | "Entropic Battlecruiser"
            | "Greven, Predator Captain"
            | "Hearthhull, the Worldseed"
            | "Hogaak, Arisen Necropolis"
            | "Idris, Soul of the TARDIS"
            | "Minthara, Merciless Soul"
            | "Monoist Gravliner"
            | "Persistent Marshstalker"
            | "Qasali Ambusher"
            | "Rex, Cyber-Hound"
            | "Rimefeather Owl"
            | "Scheming Fence"
            | "Scourge of the Skyclaves"
            | "Sharkey, Tyrant of the Shire"
            | "Thran Portal"
            | "Toph, the Blind Bandit"
            | "Uchuulon"
            | "Warden of the Wall"
            | "Athreos, God of Passage"
            | "Athreos, Shroud-Veiled"
            | "Dauntless Dourbark"
            | "Duplicant"
            | "Goddric, Cloaked Reveler"
            | "Keranos, God of Storms"
            | "Living Conundrum"
            | "Nylea, Keen-Eyed"
            | "Okina Nightwatch"
            | "Phenax, God of Deception"
            | "Rayami, First of the Fallen"
            | "The Space Family Goblinson"
            | "Vadmir, New Blood"
            | "Avatar Kyoshi, Earthbender"
            | "Doc Ock, Sinister Scientist"
            | "Mul Daya Channelers"
            | "Gideon Blackblade"
            | "Masked Bandits"
            | "Taborax, Hope's Demise"
            | "Timber Paladin"
            | "Woolly Razorback"
            | "Myrkul, Lord of Bones"
            | "Relic Vial"
    ) {
        return false;
    }
    match n {
        // Entry choices, spells in other zones, imprinted cards and alternative costs
        // need the actual payment, movement and target checks from the lane tests.
        "Aeve, Progenitor Ooze"
        | "Camato Scout"
        | "Coalition Construct"
        | "Hogaak, Arisen Necropolis"
        | "Minthara, Merciless Soul"
        | "Qasali Ambusher"
        | "Rex, Cyber-Hound"
        | "Scheming Fence"
        | "Sharkey, Tyrant of the Shire"
        | "Thran Portal"
        | "Duplicant"
        | "Goddric, Cloaked Reveler"
        | "Living Conundrum"
        | "Rayami, First of the Fallen"
        | "The Space Family Goblinson"
        | "Masked Bandits"
        | "Timber Paladin" => {
            crate::peak_tests::verify(n);
            return true;
        }
        _ => {}
    }
    let mut g = board(db);
    if n == "Scourge of the Skyclaves" {
        for v in &mut g.players {
            v.life = 18;
        }
    }
    if n == "Idris, Soul of the TARDIS" {
        let artifact = own(&mut g, db, "Bonesplitter");
        let x = cast(&mut g, db, n, vec![]);
        assert_eq!(g.obj(last(&g, artifact)).zone, Exile);
        assert_eq!(stats(&g, x), (4, 4));
        return true;
    }
    let x = own(&mut g, db, n);
    match n {
        "Desmond Miles" | "Earthen Ally" | "Persistent Marshstalker" | "Uchuulon" => {
            let (ty, color) = match n {
                "Desmond Miles" => ("Creature Assassin", "B"),
                "Earthen Ally" => ("Creature Ally", "R"),
                "Persistent Marshstalker" => ("Creature Rat", "B"),
                _ => ("Creature Crab", "U"),
            };
            let p = stats(&g, x).0;
            sample(&mut g, db, B, ty, color);
            assert_eq!(stats(&g, x).0, p);
            sample(&mut g, db, A, ty, color);
            assert_eq!(stats(&g, x).0, p + 1);
        }
        "Duelist of the Mind" => {
            assert_eq!(stats(&g, x), (0, 3));
            cast(&mut g, db, "Divination", vec![]);
            assert_eq!(stats(&g, x), (2, 3));
        }
        "Entropic Battlecruiser" | "Hearthhull, the Worldseed" | "Monoist Gravliner" => {
            let ncharge = if n == "Monoist Gravliner" { 6 } else { 8 };
            let k = Counter::Named("CHARGE".into());
            counters(&mut g, x, k.clone(), ncharge - 1);
            assert!(!g.is_creature(x));
            counters(&mut g, x, k, 1);
            assert!(g.is_creature(x) && kw(&g, x, "Flying"));
            assert!(kw(
                &g,
                x,
                if n == "Hearthhull, the Worldseed" {
                    "Vigilance"
                } else {
                    "Deathtouch"
                }
            ));
        }
        "Greven, Predator Captain" => {
            assert_eq!(stats(&g, x), (5, 5));
            cast(&mut g, db, "Shock", vec![P(A)]);
            assert_eq!(stats(&g, x), (7, 5));
        }
        "Rimefeather Owl" => {
            assert_eq!(stats(&g, x), (1, 1));
            other(&mut g, db, "Snow-Covered Forest");
            assert_eq!(stats(&g, x), (2, 2));
        }
        "Scourge of the Skyclaves" => {
            assert_eq!(stats(&g, x), (2, 2));
            g.dev(DevOp::Life {
                player: B,
                life: 19,
            })
            .unwrap();
            assert_eq!(stats(&g, x), (1, 1));
        }
        "Toph, the Blind Bandit" => {
            let f = own(&mut g, db, "Forest");
            assert_eq!(stats(&g, x), (0, 3));
            counters(&mut g, f, Counter::P1P1, 2);
            assert_eq!(stats(&g, x), (2, 3));
        }
        "Warden of the Wall" | "Avatar Kyoshi, Earthbender" | "Gideon Blackblade" => {
            let on = n != "Warden of the Wall";
            if n == "Avatar Kyoshi, Earthbender" {
                assert!(kw(&g, x, "Hexproof"));
            } else {
                assert_eq!(g.is_creature(x), on);
            }
            advance(&mut g, |v| v.active == B && v.step == Step::Main1);
            if n == "Avatar Kyoshi, Earthbender" {
                assert!(!kw(&g, x, "Hexproof"));
            } else {
                assert_eq!(g.is_creature(x), !on);
            }
        }
        "Athreos, God of Passage"
        | "Athreos, Shroud-Veiled"
        | "Keranos, God of Storms"
        | "Nylea, Keen-Eyed"
        | "Phenax, God of Deception" => {
            assert!(!g.is_creature(x));
            let devotion = sample(
                &mut g,
                db,
                A,
                "Enchantment",
                "W W W W U U U U B B B B R R R R G G G G",
            );
            assert!(g.is_creature(x));
            change(&mut g, devotion, Exile);
            assert!(!g.is_creature(x));
        }
        "Dauntless Dourbark" => {
            let p = stats(&g, x).0;
            own(&mut g, db, "Forest");
            assert_eq!(stats(&g, x), (p + 1, p + 1));
            assert!(!kw(&g, x, "Trample"));
            sample(&mut g, db, A, "Creature Treefolk", "G");
            assert!(kw(&g, x, "Trample"));
            assert_eq!(stats(&g, x), (p + 2, p + 2));
        }
        "Okina Nightwatch" => {
            assert_eq!(stats(&g, x), (4, 3));
            add(&mut g, db, A, BEAR, Hand);
            assert_eq!(stats(&g, x), (7, 6));
        }
        "Vadmir, New Blood" | "Taborax, Hope's Demise" => {
            let (required, k) = if n == "Vadmir, New Blood" {
                (4, "Menace")
            } else {
                (5, "Lifelink")
            };
            counters(&mut g, x, Counter::P1P1, required - 1);
            assert!(!kw(&g, x, k));
            counters(&mut g, x, Counter::P1P1, 1);
            assert!(kw(&g, x, k) && kw(&g, x, "Lifelink"));
        }
        "Doc Ock, Sinister Scientist" => {
            for _ in 0..7 {
                add(&mut g, db, A, BEAR, Graveyard);
            }
            assert_eq!(stats(&g, x), (4, 5));
            add(&mut g, db, A, BEAR, Graveyard);
            assert_eq!(stats(&g, x), (8, 8));
            assert!(!kw(&g, x, "Hexproof"));
            sample(&mut g, db, A, "Creature Villain", "B");
            assert!(kw(&g, x, "Hexproof"));
        }
        "Mul Daya Channelers" => {
            assert_eq!(stats(&g, x), (2, 2));
            add(&mut g, db, A, BEAR, Library);
            assert_eq!(stats(&g, x), (5, 5));
        }
        "Woolly Razorback" => {
            let k = Counter::Named("ICE".into());
            counters(&mut g, x, k.clone(), 1);
            assert!(kw(&g, x, "Defender"));
            counters(&mut g, x, k, -1);
            assert!(!kw(&g, x, "Defender"));
        }
        "Myrkul, Lord of Bones" => {
            assert!(!kw(&g, x, "Indestructible"));
            g.dev(DevOp::Life {
                player: A,
                life: 10,
            })
            .unwrap();
            assert!(kw(&g, x, "Indestructible"));
        }
        "Relic Vial" => {
            sample(&mut g, db, A, "Creature Cleric", "W");
            let y = own(&mut g, db, BEAR);
            change(&mut g, y, Graveyard);
            assert_eq!((g.player(A).life, g.player(B).life), (21, 19));
        }
        _ => unreachable!(),
    }
    true
}

struct CombatResult {
    // Power, toughness and combat restrictions before any attack trigger.
    base: (i32, i32),
    // Legal attack while summoning sick, ground can block us, we can block flyer, taps on attack.
    permissions: [bool; 4],
    // Owner and defending life, attacker still present, remaining blockers.
    clear: (i32, i32, bool, usize),
    blocked: (i32, i32, bool, usize),
}
// Independent model for this board. The defending Spirits are 3/2 (1/2 for Azure
// Beastbinder); the one with shadow can only be assigned to a shadow attacker.
fn combat_case(n: &str, script: &str) -> Option<CombatResult> {
    if !matches!(
        n,
        "Antique Collector"
            | "Azure Beastbinder"
            | "Departed Deckhand"
            | "Manta Ray"
            | "Vortex Runner"
            | "Aspiring Champion"
            | "Assembled Alphas"
            | "Glittering Lynx"
            | "Hyperion, Supreme Hero"
            | "Khârn the Betrayer"
            | "Oketra's Avenger"
            | "Zealot il-Vec"
            | "Astarion, the Decadent"
            | "Blim, Comedic Genius"
            | "Celeborn the Wise"
            | "Celebr-8000"
            | "Dionus, Elvish Archdruid"
            | "Doran, Besieged by Time"
            | "Earthen Ally"
            | "Emberhorn Minotaur"
            | "Fortress Cyclops"
            | "Generous Plunderer"
            | "Gisela, Blade of Goldnight"
            | "Grimgrin, Corpse-Born"
            | "Grunn, the Lonely King"
            | "Gul Dukat, Colonial Prefect"
            | "Hollowborn Barghest"
            | "Hooded Brawler"
            | "Irma, Part-Time Mutant"
            | "Lightfoot Rogue"
            | "Marshland Hordemaster"
            | "Moraug, Fury of Akoum"
            | "Nafs Asp"
            | "Nef-Crop Entangler"
            | "Otharri, Suns' Glory"
            | "Raving Dead"
            | "Rhet-Crop Spearmaster"
            | "Sandstorm Crasher"
            | "Shadrix Silverquill"
            | "Shredder, Shadow Master"
            | "Soaring Lightbringer"
            | "Tah-Crop Elite"
            | "Tajic, Legion's Valor"
            | "Tapestry Warden"
            | "Torbran, Thane of Red Fell"
            | "Vrestin, Menoptra Leader"
            | "Athreos, God of Passage"
            | "Athreos, Shroud-Veiled"
            | "Bast, Panther Goddess"
            | "Bontu the Glorified"
            | "Dermotaxi"
            | "Entropic Battlecruiser"
            | "Hearthhull, the Worldseed"
            | "Kefnet the Mindful"
            | "Keranos, God of Storms"
            | "Monoist Gravliner"
            | "Nylea, Keen-Eyed"
            | "Phenax, God of Deception"
            | "Relic Golem"
            | "Specimen Freighter"
            | "Type-03 Borg Vessel"
            | "U.S.S. Discovery, at Black Alert"
            | "Avalanche of Sector 7"
            | "Barrowgoyf"
            | "Corrupted Shapeshifter"
            | "Dauntless Dourbark"
            | "Duelist of the Mind"
            | "Living Lore"
            | "Mendicant Core, Guidelight"
            | "Minion of the Wastes"
            | "Pyrogoyf"
            | "Rimefeather Owl"
            | "Scourge of the Skyclaves"
            | "Toph, the Blind Bandit"
            | "Uchuulon"
            | "Urborg Lhurgoyf"
            | "Wood Elemental"
            | "Barbarian Outcast"
            | "Bog Serpent"
            | "Covetous Dragon"
            | "Dandân"
            | "Emperor Crocodile"
            | "Giant Shark"
            | "Gorilla Pack"
            | "Island Fish Jasconius"
            | "Kamiz, Obscura Oculus"
            | "Kukemssa Serpent"
            | "Lurebound Scarecrow"
            | "Marjhan"
            | "Merchant Ship"
            | "Pirate Ship"
            | "Ronom Serpent"
            | "Sea Serpent"
            | "Seasinger"
            | "Seasoned Dungeoneer"
            | "Serendib Djinn"
            | "Skeleton Ship"
            | "Slipstream Serpent"
            | "Synod Centurion"
            | "Tethered Griffin"
            | "Vodalian Knights"
            | "Chaos Lord"
            | "Commander Mustard"
            | "Firion, Wild Rose Warrior"
            | "Runadi, Behemoth Caller"
            | "Daghatar the Adamant"
            | "Dracoplasm"
            | "Evil Twin"
            | "Magmasaur"
            | "Marath, Will of the Wild"
            | "Mocking Doppelganger"
            | "Naga Fleshcrafter"
            | "Oathsworn Knight"
            | "Scrounging Bandar"
            | "Sekki, Seasons' Guide"
            | "Star Pupil"
            | "Vizier of Many Faces"
            | "Dynamite Diver"
            | "Georgiou, Terran Emperor"
            | "Market Gnome"
            | "Paladin of Prahv"
            | "Roxanne, Starfall Savant"
            | "Sauron, Dino Devotee"
            | "Fangorn, Tree Shepherd"
            | "Teysa Karlov"
            | "Flailing Drake"
            | "Proud Wildbonder"
            | "Rakdos the Defiler"
            | "Somberwald Beastmaster"
            | "Tangle Asp"
            | "Venomous Dragonfly"
            | "Gust Walker"
            | "Hollow Warrior"
            | "Howlsquad Heavy"
            | "Maular, the Next Evolution"
            | "Phage the Untouchable"
            | "Phyrexian Vindicator"
            | "Y'shtola Rhul"
            | "Relentless X-ATM092"
            | "Brutal Hordechief"
    ) {
        return None;
    }
    let k = |key: &str| script.lines().any(|l| l.strip_prefix("K:") == Some(key));
    let base = match n {
        "Vrestin, Menoptra Leader"
        | "Marath, Will of the Wild"
        | "Corrupted Shapeshifter"
        | "Living Lore"
        | "Rimefeather Owl" => (3, 3),
        "Dermotaxi" | "Dauntless Dourbark" | "Scrounging Bandar" => (2, 2),
        "Avalanche of Sector 7" => (2, 3),
        "Barrowgoyf" | "Pyrogoyf" | "Urborg Lhurgoyf" | "Earthen Ally" => (1, 2),
        "Duelist of the Mind" | "Toph, the Blind Bandit" => (0, 3),
        "Mendicant Core, Guidelight" => (1, 3),
        "Minion of the Wastes"
        | "Wood Elemental"
        | "Dracoplasm"
        | "Evil Twin"
        | "Mocking Doppelganger"
        | "Naga Fleshcrafter"
        | "Star Pupil"
        | "Vizier of Many Faces" => (1, 1),
        "Scourge of the Skyclaves" | "Daghatar the Adamant" | "Oathsworn Knight" => (4, 4),
        "Uchuulon" => (1, 4),
        "Tethered Griffin" => (3, 4),
        "Magmasaur" => (5, 5),
        "Sekki, Seasons' Guide" => (8, 8),
        _ => {
            let (p, t) = script
                .lines()
                .find_map(|l| l.strip_prefix("PT:"))
                .unwrap()
                .split_once('/')
                .unwrap();
            (p.parse::<i32>().unwrap(), t.parse::<i32>().unwrap())
        }
    };
    let (power, toughness) = base;
    let flying = k("Flying")
        || matches!(
            n,
            "Entropic Battlecruiser"
                | "Hearthhull, the Worldseed"
                | "Monoist Gravliner"
                | "Specimen Freighter"
                | "Type-03 Borg Vessel"
                | "U.S.S. Discovery, at Black Alert"
                | "Corrupted Shapeshifter"
        );
    let permissions = [
        k("Haste") || n == "Hearthhull, the Worldseed",
        !flying
            && !k("Shadow")
            && !matches!(
                n,
                "Antique Collector" | "Azure Beastbinder" | "Departed Deckhand" | "Manta Ray"
            ),
        flying || k("Reach") || k("Shadow"),
        !k("Vigilance") && !matches!(n, "Hearthhull, the Worldseed" | "Fangorn, Tree Shepherd"),
    ];
    let count: usize = if k("Menace") || n == "Celebr-8000" {
        2
    } else if n == "Relentless X-ATM092" {
        3
    } else {
        1
    };
    let life = if n == "Scourge of the Skyclaves" {
        16
    } else {
        20
    };
    // Include life changes even when no damage got through: attack triggers,
    // additional attacking tokens, lifelink and damage-independent drains.
    let own = life
        + match n {
            "Paladin of Prahv" | "Sauron, Dino Devotee" => 3,
            "Monoist Gravliner" => 2,
            "Roxanne, Starfall Savant" => -2,
            "Brutal Hordechief" => 1,
            _ if k("Lifelink") => power,
            _ => 0,
        };
    let attack_loss = match n {
        "Brutal Hordechief" | "Soaring Lightbringer" | "Howlsquad Heavy" => 1,
        "Generous Plunderer" | "Otharri, Suns' Glory" => 2,
        "Entropic Battlecruiser" => 3,
        _ => 0,
    };
    let damage = match n {
        "Blim, Comedic Genius"
        | "Celeborn the Wise"
        | "Celebr-8000"
        | "Dionus, Elvish Archdruid"
        | "Grimgrin, Corpse-Born"
        | "Irma, Part-Time Mutant"
        | "Lightfoot Rogue"
        | "Moraug, Fury of Akoum"
        | "Tajic, Legion's Valor"
        | "Tapestry Warden"
        | "Vrestin, Menoptra Leader" => power + 1,
        "Fortress Cyclops" | "Bast, Panther Goddess" => power + 3,
        "Doran, Besieged by Time" => toughness,
        "Gisela, Blade of Goldnight" | "Grunn, the Lonely King" | "Maular, the Next Evolution" => {
            power * 2
        }
        "Raving Dead" => power + (life - power) / 2,
        "Shredder, Shadow Master" => power + (life - power + 1) / 2,
        "Torbran, Thane of Red Fell" => power + 2,
        _ if k("Double Strike") => power * 2,
        _ => power,
    };
    let clear = (
        own + if n == "Merchant Ship" { 2 } else { 0 },
        life - attack_loss - damage,
        n != "Aspiring Champion",
        count,
    );
    let blocked = if matches!(n, "Kamiz, Obscura Oculus" | "Seasoned Dungeoneer") {
        // Protection from creatures or outright evasion leaves no legal blockers.
        clear
    } else {
        let dealt = if k("Trample") {
            (power - 2 * count as i32).max(0)
        } else {
            0
        };
        let mut result = (
            own,
            life - attack_loss - dealt,
            toughness > 3 * count as i32
                || k("Indestructible")
                || k("First Strike") && power >= 2 * count as i32,
            count.saturating_sub(if k("Deathtouch") {
                power as usize
            } else {
                power as usize / 2
            }),
        );
        match n {
            "Assembled Alphas" => result = (20, 17, true, 0), // block trigger kills the Spirit first
            "Bast, Panther Goddess" => result.1 = 15, // three creatures and five excess damage
            "Dynamite Diver" => result.0 -= 1,
            "Market Gnome" => result.0 += 1,
            "Phyrexian Vindicator" => result.0 -= 3,
            "Marshland Hordemaster" => {
                result.0 += 1;
                result.1 -= 1;
            }
            "Azure Beastbinder"
            | "Glittering Lynx"
            | "Khârn the Betrayer"
            | "Celeborn the Wise"
            | "Dionus, Elvish Archdruid"
            | "Vrestin, Menoptra Leader" => result.2 = true,
            "Flailing Drake" => result.3 = 1,
            "Celebr-8000"
            | "Doran, Besieged by Time"
            | "Irma, Part-Time Mutant"
            | "Tajic, Legion's Valor"
            | "Tangle Asp"
            | "Venomous Dragonfly" => result.3 = 0,
            _ => {}
        }
        result
    };
    Some(CombatResult {
        base,
        permissions,
        clear,
        blocked,
    })
}
pub fn combat(db: &mut CardDb, n: &str, script: &str) -> bool {
    let Some(case) = combat_case(n, script) else {
        return false;
    };
    let mut g = board(db);
    let pilot = own(&mut g, db, BEAR);
    let defender = other(&mut g, db, BEAR);
    for who in [A, B] {
        for land in ["Snow-Covered Forest", "Island", "Swamp"] {
            add(&mut g, db, who, land, Battlefield);
        }
    }
    if matches!(
        n,
        "Athreos, God of Passage"
            | "Athreos, Shroud-Veiled"
            | "Keranos, God of Storms"
            | "Nylea, Keen-Eyed"
            | "Phenax, God of Deception"
    ) {
        sample(
            &mut g,
            db,
            A,
            "Enchantment",
            "W W W W U U U U B B B B R R R R G G G G",
        );
    }
    if matches!(
        n,
        "Covetous Dragon" | "Synod Centurion" | "Bast, Panther Goddess" | "Dermotaxi"
    ) {
        own(&mut g, db, "Memnite");
    }
    if n == "Tethered Griffin" {
        own(&mut g, db, "Glorious Anthem");
    }
    if n == "Kefnet the Mindful" {
        for _ in 0..7 {
            add(&mut g, db, A, "Island", Hand);
        }
    }
    if n == "Relic Golem" {
        for _ in 0..8 {
            add(&mut g, db, B, "Island", Graveyard);
        }
    }
    if n == "Scourge of the Skyclaves" {
        for p in [A, B] {
            g.dev(DevOp::Life {
                player: p,
                life: 16,
            })
            .unwrap();
        }
    }
    if matches!(n, "Barrowgoyf" | "Pyrogoyf" | "Urborg Lhurgoyf") {
        add(&mut g, db, A, BEAR, Graveyard);
    }
    if n == "Living Lore" {
        add(&mut g, db, A, "Divination", Graveyard);
    }
    if n == "Dermotaxi" {
        add(&mut g, db, A, BEAR, Graveyard);
    }
    if n == "Lurebound Scarecrow" {
        sample(&mut g, db, A, "Creature Ally", "W U B R G");
    }
    let x = if n == "Dermotaxi" {
        let id = add(&mut g, db, A, n, Hand);
        mana(&mut g);
        g.submit(A, Action::cast(id, vec![])).unwrap();
        advance(&mut g, |v| {
            matches!(v.pending(), Decision::PickCards { .. })
        });
        let Decision::PickCards { options, .. } = g.pending() else {
            panic!("{n}")
        };
        g.submit(
            A,
            Action::PickCards {
                cards: vec![options[0]],
            },
        )
        .unwrap();
        settle(&mut g);
        assert_eq!(g.player(A).exile.len(), 1);
        last(&g, id)
    } else if matches!(
        n,
        "Corrupted Shapeshifter" | "Living Lore" | "Lurebound Scarecrow"
    ) {
        cast(&mut g, db, n, vec![])
    } else {
        own(&mut g, db, n)
    };
    // Creature cards whose printed 0/0 body is supported by counters or a lord.
    match n {
        "Vrestin, Menoptra Leader"
        | "Daghatar the Adamant"
        | "Magmasaur"
        | "Marath, Will of the Wild"
        | "Oathsworn Knight"
        | "Scrounging Bandar"
        | "Sekki, Seasons' Guide"
        | "Star Pupil" => {
            let delta = match n {
                "Vrestin, Menoptra Leader" => 3,
                "Daghatar the Adamant" | "Oathsworn Knight" => 4,
                "Magmasaur" => 5,
                "Marath, Will of the Wild" => 3,
                "Scrounging Bandar" => 2,
                "Sekki, Seasons' Guide" => 8,
                _ => 1,
            };
            counters(&mut g, x, Counter::P1P1, delta);
        }
        "Minion of the Wastes"
        | "Wood Elemental"
        | "Dracoplasm"
        | "Evil Twin"
        | "Mocking Doppelganger"
        | "Naga Fleshcrafter"
        | "Vizier of Many Faces" => {
            own(&mut g, db, "Glorious Anthem");
        }
        "Entropic Battlecruiser"
        | "Hearthhull, the Worldseed"
        | "Monoist Gravliner"
        | "Specimen Freighter"
        | "Type-03 Borg Vessel"
        | "U.S.S. Discovery, at Black Alert" => {
            assert!(!g.is_creature(x));
            let delta = match n {
                "Entropic Battlecruiser" | "Hearthhull, the Worldseed" => 8,
                "Specimen Freighter" => 9,
                "Type-03 Borg Vessel" => 7,
                _ => 6,
            };
            counters(&mut g, x, Counter::Named("CHARGE".into()), delta);
        }
        "Bontu the Glorified" => {
            assert!(!g.attack_candidates().contains(&x));
            change(&mut g, pilot, Graveyard);
        }
        "Dermotaxi" => {
            let ab = g
                .legal_actions_of_card(A, x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, ab).unwrap();
            settle(&mut g);
        }
        _ => {}
    }
    mutate(&mut g, x).controlled_since = 1;
    g.refresh();
    let guard = if n == "Azure Beastbinder" {
        "1/2"
    } else {
        "3/2"
    };
    let traits = if n == "Zealot il-Vec" {
        "Shadow"
    } else {
        "Flying"
    };
    let name = format!("Peak guard {traits} {guard}");
    db.add_custom_card(&format!(
        "Name:{name}\nManaCost:U\nTypes:Artifact Creature Spirit\nPT:{guard}\nK:{traits}\n"
    ));
    let count: usize = if kw(&g, x, "Menace") || n == "Celebr-8000" {
        2
    } else if n == "Relentless X-ATM092" {
        3
    } else {
        1
    };
    let guards = (0..count)
        .map(|_| other(&mut g, db, &name))
        .collect::<Vec<_>>();
    assert!(g.is_creature(x), "{n}");
    let base = stats(&g, x);
    let mut sick = g.clone();
    mutate(&mut sick, x).controlled_since = sick.turn;
    let haste = sick.attack_candidates().contains(&x);
    let ground = g.can_block(defender, x);
    let flyer = !g.cant_block(x) && g.can_block(x, guards[0]);
    assert!(g.attack_candidates().contains(&x), "{n} can't attack");
    advance(&mut g, |v| {
        matches!(v.pending(), Decision::DeclareAttackers { player: A, .. })
    });
    let mut attackers = vec![(x, P(B))];
    if n == "Howlsquad Heavy" {
        let gob = *g.battlefield.iter().find(|&&id| g.obj(id).token).unwrap();
        assert!(g
            .clone()
            .submit(
                A,
                Action::DeclareAttackers {
                    attackers: attackers.clone()
                }
            )
            .is_err());
        attackers.push((gob, P(B)));
    }
    g.submit(A, Action::DeclareAttackers { attackers })
        .unwrap_or_else(|e| panic!("{n} {e:?}"));
    let permissions = [haste, ground, flyer, g.obj(x).tapped];
    settle(&mut g);
    if matches!(n, "Kamiz, Obscura Oculus" | "Seasoned Dungeoneer") {
        assert!(!g.can_block(guards[0], x));
    }
    advance(&mut g, |v| {
        matches!(v.pending(), Decision::DeclareBlockers { .. }) || v.step == Step::Main2
    });
    let branch = |block: bool| {
        let mut branch = g.clone();
        let blocks = if block {
            guards.iter().map(|&d| (d, x)).collect()
        } else {
            vec![]
        };
        if matches!(n, "Kamiz, Obscura Oculus" | "Seasoned Dungeoneer") {
            assert_eq!(branch.step, Step::Main2);
        } else {
            branch
                .submit(B, Action::DeclareBlockers { blocks })
                .unwrap_or_else(|e| panic!("{n} {e:?} {:?}", branch.pending()));
        }
        advance(&mut branch, |v| v.step == Step::Main2);
        assert!(branch.step == Step::Main2 || branch.player(B).lost, "{n}");
        (
            branch.player(A).life,
            branch.player(B).life,
            branch.battlefield.contains(&x),
            guards
                .iter()
                .filter(|d| branch.battlefield.contains(*d))
                .count(),
        )
    };
    let clear = branch(false);
    let blocked = branch(true);
    assert_eq!(base, case.base, "{n} precombat");
    assert_eq!(permissions, case.permissions, "{n} permissions");
    assert_eq!(clear, case.clear, "{n} undefended");
    assert_eq!(blocked, case.blocked, "{n} blocked");
    true
}
