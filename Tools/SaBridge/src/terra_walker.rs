// Each loyalty ability is exercised in a separate branch of the same paid entry.
// A few branches start with enough counters to use the ultimate. Check payment
// immediately, before triggers or state changes can alter the resulting total.
use super::*;
use mtg_engine::{
    card::{CardType, CounterKind, Keyword},
    decision::Opt,
    mana::Color,
    scenario, Choices, Zone,
    Zone::*,
};
use Target::{Object as O, Player as P};
type Db = mtg_engine::CardDb;
type Id = ObjectId;

fn submit(g: &mut Game, a: Action) {
    let d = g.pending();
    let who = d.player().expect("unexpected terminal state");
    g.submit(who, a.clone())
        .unwrap_or_else(|e| panic!("{e} on {a:?} at {d:?}"));
}
fn idle(g: &Game) -> bool {
    g.stack.is_empty()
        && g.resolving.is_none()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn step(g: &mut Game) {
    let (_, a) =
        scenario::default_answer(g).unwrap_or_else(|| panic!("unexpected game end {:?}", g.game_over));
    submit(g, a)
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..400 {
        if done(g) {
            return;
        }
        step(g)
    }
    panic!("no progress {:?} {:?} {:?}", g.active, g.step, g.pending())
}
fn settle(g: &mut Game) {
    advance(g, idle)
}
fn stop(g: &mut Game, who: PlayerId, s: Step) {
    let turn = g.turn;
    let same = g.active == who && g.step == s;
    advance(g, |x| {
        (!same || x.turn > turn) && x.active == who && x.step == s && idle(x)
    });
}
fn next(g: &mut Game) {
    stop(g, A, Step::Main1)
}
fn to_decision(g: &mut Game) {
    advance(g, |x| {
        idle(x) || !matches!(x.pending(), Decision::Priority { .. }) || x.cast_window().is_some()
    });
    assert!(!idle(g), "expected choice");
}
fn pick(g: &mut Game, cards: &[Id]) {
    to_decision(g);
    let Decision::PickCards { options, .. } = g.pending() else {
        panic!("expected cards: {:?}", g.pending())
    };
    assert!(
        cards.iter().all(|id| options.contains(id)),
        "{cards:?} in {options:?}"
    );
    submit(
        g,
        Action::PickCards {
            cards: cards.to_vec(),
        },
    )
}
fn choose(g: &mut Game, i: usize) {
    to_decision(g);
    submit(g, Action::PickOptions { picks: vec![i] })
}
fn accept(g: &mut Game) {
    to_decision(g);
    if let Decision::PickOptions { options, .. } = g.pending() {
        if matches!(options.first(), Some(Opt::Yes)) {
            submit(g, Action::yes(true));
        }
    }
}
fn named(g: &Game, p: PlayerId, name: &str) -> Id {
    g.permanents_of(p)
        .into_iter()
        .find(|&id| g.obj(id).def.name == name)
        .unwrap_or_else(|| panic!("no {name} on seat {p:?}"))
}
fn add(g: &mut Game, db: &mut Db, p: PlayerId, n: &str, z: Zone) -> Id {
    let id = g.create_card(p, db.get(n).unwrap(), z);
    if z == Battlefield {
        g.refresh()
    }
    id
}
fn land(g: &mut Game, db: &mut Db, n: &str) -> Id {
    add(g, db, A, n, Battlefield)
}
fn hand(g: &mut Game, db: &mut Db, n: &str) -> Id {
    add(g, db, A, n, Hand)
}
fn top(g: &Game, p: PlayerId, n: usize) -> Id {
    *g.player(p).library.iter().rev().nth(n).unwrap()
}
fn after(g: &Game, id: Id, z: Zone) -> Id {
    let next = g.obj(id).moved_to.unwrap_or_else(|| {
        panic!(
            "{} stayed in {:?}, expected {z:?}",
            g.obj(id).def.name,
            g.obj(id).zone
        )
    });
    assert_eq!(g.obj(next).zone, z, "{} {:?}", g.obj(id).def.name, next);
    assert_eq!(g.obj(id).owner, g.obj(next).owner);
    next
}
fn latest(g: &Game, mut id: Id) -> Id {
    while let Some(x) = g.obj(id).moved_to {
        id = x
    }
    id
}
fn at(g: &Game, id: Id, z: Zone) -> Id {
    let x = latest(g, id);
    assert_eq!(g.obj(x).zone, z, "{} {:?}", g.obj(id).def.name, x);
    x
}
fn edits(g: &mut Game, id: Id) -> &mut mtg_engine::state::Obj {
    std::sync::Arc::make_mut(&mut g.objects[id.index()])
}
fn count(g: &Game, id: Id, k: CounterKind) -> i32 {
    g.obj(id).counters.get(&k).copied().unwrap_or_default()
}
fn loyalty(g: &Game, id: Id) -> i32 {
    count(g, id, CounterKind::loyalty())
}
fn counters(g: &mut Game, id: Id, n: i32) {
    edits(g, id).counters.insert(CounterKind::loyalty(), n);
    g.refresh();
}
fn pt(g: &Game, id: Id, p: i32, t: i32) {
    assert!(g.is_on_battlefield(id), "{} gone", g.obj(id).def.name);
    let c = g.chars(id);
    assert_eq!((c.power, c.toughness), (Some(p), Some(t)), "{} {id:?}", c.name);
}
fn kw(g: &Game, id: Id, k: Keyword) {
    assert!(
        g.has_keyword(id, &k),
        "{} missing {k:?}: {:?}",
        g.obj(id).def.name,
        g.chars(id).keywords
    )
}
fn no_kw(g: &Game, id: Id, k: Keyword) {
    assert!(!g.has_keyword(id, &k), "{} still has {k:?}", g.obj(id).def.name)
}
fn tokens(g: &Game, name: &str) -> Vec<Id> {
    g.permanents_of(A)
        .into_iter()
        .filter(|&id| g.obj(id).token && g.obj(id).def.name == name)
        .collect()
}
fn token(g: &Game, name: &str, n: usize, p: i32, t: i32, colors: &[Color], keywords: &[Keyword]) -> Id {
    let ids = tokens(g, name);
    assert_eq!(
        ids.len(),
        n,
        "{name} among {:?}",
        g.battlefield
            .iter()
            .map(|&x| g.obj(x).def.name.as_str())
            .collect::<Vec<_>>()
    );
    for &id in &ids {
        assert_eq!(g.obj(id).owner, A);
        pt(g, id, p, t);
        let c = g.chars(id);
        assert!(
            c.colors.len() == colors.len() && colors.iter().all(|k| c.colors.contains(k)),
            "{name} expected {colors:?}, found {:?}",
            c.colors
        );
        for k in keywords {
            kw(g, id, k.clone())
        }
    }
    ids[0]
}
fn attack(g: &mut Game, attackers: &[(Id, Target)]) {
    advance(g, |x| matches!(x.pending(), Decision::DeclareAttackers { .. }));
    submit(
        g,
        Action::DeclareAttackers {
            attackers: attackers.to_vec(),
        },
    )
}
fn blockers(g: &mut Game) {
    advance(g, |x| matches!(x.pending(), Decision::DeclareBlockers { .. }))
}
fn combat(g: &mut Game, attackers: &[(Id, Target)]) {
    let p = g.active;
    attack(g, attackers);
    stop(g, p, Step::Main2)
}
fn cast(g: &mut Game, card: Id, targets: &[Target]) {
    submit(g, Action::cast(card, targets.to_vec()));
    settle(g)
}
fn spell(g: &mut Game, db: &mut Db, name: &str, mana: &[&str], targets: &[Target]) {
    for n in mana {
        land(g, db, n);
    }
    let c = hand(g, db, name);
    cast(g, c, targets);
}
fn allowed(g: &Game, card: Id) -> bool {
    g.legal_actions_of_card(A, card)
        .iter()
        .any(|a| matches!(a,Action::Cast{card:c,..} if *c==card))
}
fn activate(g: &mut Game, id: Id, index: usize, delta: i32, ts: &[Target]) {
    let abilities = g.activated_of(id);
    let ability = &abilities[index];
    assert!(ability.is_loyalty());
    let slots = ability.ability.slots.len();
    let targets = match slots {
        0 => {
            assert!(ts.is_empty());
            vec![]
        }
        1 => vec![ts.to_vec()],
        _ => ts.iter().map(|&t| vec![t]).collect(),
    };
    let x = match (g.obj(id).def.name.as_str(), index) {
        ("Deb Thomas" | "Tamiyo, Compleated Sage", 1) => (-delta) as u32,
        _ => 0,
    };
    let a = Action::Activate {
        source: id,
        index,
        choices: Choices {
            targets: targets.clone(),
            x,
            ..Default::default()
        },
    };
    if delta < -1 {
        let mut poor = g.clone();
        counters(&mut poor, id, -delta - 1);
        assert!(poor.submit(A, a.clone()).is_err(), "short loyalty accepted");
        assert_eq!(loyalty(&poor, id), -delta - 1);
        assert!(poor.stack.is_empty());
    }
    if loyalty(g, id) + delta < 0 {
        counters(g, id, 1 - delta)
    }
    let before = loyalty(g, id);
    assert_eq!(g.pending(), Decision::Priority { player: A });
    assert!(idle(g));
    submit(g, a);
    assert_eq!(loyalty(g, id), before + delta, "loyalty payment");
    let entry = g.stack.first().expect("loyalty ability skipped stack");
    assert_eq!((entry.controller, entry.source, entry.card), (A, id, None));
    assert_eq!(entry.targets, targets, "chosen target on stack");
    assert_eq!(entry.x, x);
    if before + delta == 0 {
        after(g, id, Graveyard);
    }
}
fn use_ability(g: &mut Game, id: Id, i: usize, d: i32, ts: &[Target]) {
    activate(g, id, i, d, ts);
    settle(g);
    if g.is_on_battlefield(id) {
        assert!(
            !g.legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a,Action::Activate{source,..}if *source==id)),
            "second loyalty ability available"
        );
    }
}
fn entry(mut g: Game, n: &str) -> (Game, Id) {
    let source = if n == "Garruk the Slayer" {
        named(&g, A, n)
    } else {
        let card = g.player(A).hand[0];
        assert_eq!(g.obj(card).def.name, n);
        if n == "Jace Reawakened" {
            g.track.turns_taken.insert(A, 1);
            for turn in 1..=3 {
                assert_eq!(g.track.turns_taken[&A], turn);
                assert!(!allowed(&g, card));
                assert!(g.submit(A, Action::cast(card, vec![])).is_err());
                next(&mut g);
            }
        }
        if matches!(n, "Nissa, Ascended Animist" | "Tamiyo, Compleated Sage") {
            let limit = if n == "Nissa, Ascended Animist" { 2 } else { 1 };
            for paid in 1..=limit {
                let mut life = g.clone();
                submit(
                    &mut life,
                    Action::Cast {
                        card,
                        choices: Choices {
                            phyrexian_life: paid,
                            ..Default::default()
                        },
                    },
                );
                settle(&mut life);
                assert_eq!(life.player(A).life, 20 - 2 * paid as i32);
                assert_eq!(
                    loyalty(&life, at(&life, card, Battlefield)),
                    g.obj(card).def.loyalty.unwrap() - 2 * paid as i32
                )
            }
        }
        assert!(allowed(&g, card), "card not castable");
        submit(&mut g, Action::cast(card, vec![]));
        assert_eq!(g.stack[0].card, g.obj(card).moved_to);
        if n == "Space Beleren" {
            for (seat, i) in [(B, 1), (B, 0), (A, 0)] {
                to_decision(&mut g);
                assert!(
                    matches!(g.pending(),Decision::PickOptions{purpose:Purpose::Sector,player,ref options,..}if player==seat&&options.len()==3),
                    "{:?}",
                    g.pending()
                );
                choose(&mut g, i)
            }
        }
        settle(&mut g);
        at(&g, card, Battlefield)
    };
    assert_eq!(loyalty(&g, source), g.obj(source).def.loyalty.unwrap());
    assert_eq!(g.player(A).life, 20);
    (g, source)
}
pub(crate) fn check(g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let n = row["name"].as_str().unwrap();
    if n == "Garruk the Slayer" {
        // This verifies only the regular free-cast path. The M15 oversized
        // challenge has additional rules about the player acting as Garruk.
        let spec = row["play_fixture"].clone();
        let mut normal = spec.clone();
        normal["players"][0]["battlefield"] =
            serde_json::json!(["Runeclaw Bear", "Forest", "Swamp", "Plains", "Island", "Mountain"]);
        let mut without = scenario::build(db, &serde_json::from_value(normal).unwrap()).unwrap();
        let ordinary = without.player(A).hand[0];
        assert!(
            !allowed(&without, ordinary),
            "no mana cost can't be paid normally"
        );
        assert!(without.submit(A, Action::cast(ordinary, vec![])).is_err());
        let mut with = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
        let card = with.player(A).hand[0];
        let action = with
            .legal_actions_of_card(A, card)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .expect("Omniscience must enable casting");
        submit(&mut with, action);
        assert_eq!(with.stack[0].card, with.obj(card).moved_to);
        settle(&mut with);
        let id = at(&with, card, Battlefield);
        assert_eq!(loyalty(&with, id), 20);
        use_ability(&mut with, id, 0, 0, &[]);
        token(&with, "Wolf Token", 1, 2, 2, &[Color::G], &[]);
    }
    if matches!(
        n,
        "Estrid, the Masked"
            | "Feroz, Ulgrotha's Warden"
            | "Greensleeves"
            | "Jared Carthalion"
            | "Tasha, the Witch Queen"
            | "Worzel, the Protector"
    ) {
        let mut cmd = Game::new(2, 219);
        let def = db.get(n).unwrap();
        assert!(def
            .seat
            .partner
            .iter()
            .any(|a| matches!(a, mtg_engine::card::seat::PartnerKind::CanBeCommander)));
        for id in g.permanents_of(A) {
            cmd.create_card(A, g.obj(id).def.clone(), Battlefield);
        }
        let id = cmd.add_commander(A, def);
        cmd.start_at(9, A, Step::Main1);
        assert!(cmd.is_commander(id));
        cast(&mut cmd, id, &[]);
        assert!(cmd.is_commander(at(&cmd, id, Battlefield)));
    }
    let (base, src) = entry(g, n);
    let count = row["loyalty_count"].as_u64().unwrap() as usize;
    assert_eq!(base.activated_of(src).len(), count);
    assert!(base.activated_of(src).iter().all(|a| a.is_loyalty()));
    for index in 0..count {
        branch(base.clone(), src, n, index, db, row)
    }
}
fn branch(mut g: Game, src: Id, n: &str, i: usize, db: &mut Db, row: &Value) {
    use Keyword::*;
    let bear = named(&g, A, "Runeclaw Bear");
    let foe = named(&g, B, "Hill Giant");
    let forest = named(&g, B, "Forest");
    let pre = g.player(A).hand.len();
    let draw = top(&g, A, 0);
    let second = top(&g, A, 1);

    match (n, i) {
        ("Ajani Resolute", 0) => {
            use_ability(&mut g, src, i, 0, &[]);
            assert_eq!((g.player(A).life, loyalty(&g, src)), (21, 3));
            spell(&mut g, db, "Revitalize", &["Plains", "Plains"], &[]);
            assert_eq!((g.player(A).life, loyalty(&g, src)), (24, 4));
        }
        ("Ajani Resolute" | "Ajani, Strength of the Pride", 1) => {
            use_ability(&mut g, src, i, if n == "Ajani Resolute" { -4 } else { -2 }, &[]);
            let id = token(&g, "Ajani's Pridemate", 1, 2, 2, &[Color::W], &[]);
            spell(&mut g, db, "Revitalize", &["Plains", "Plains"], &[]);
            assert_eq!(count(&g, id, CounterKind::P1P1), 1);
            pt(&g, id, 3, 3);
        }
        ("Ajani Resolute" | "Garruk, Cursed Huntsman" | "Gideon, Ally of Zendikar", 2)
        | ("Sorin, Lord of Innistrad", 1) => {
            let (cost, dp, dt) = match n {
                "Ajani Resolute" => (10, 2, 2),
                "Garruk, Cursed Huntsman" => (6, 3, 3),
                "Gideon, Ally of Zendikar" => (4, 1, 1),
                _ => (2, 1, 0),
            };
            counters(&mut g, src, cost);
            use_ability(&mut g, src, i, -cost, &[]);
            pt(&g, bear, 2 + dp, 2 + dt);
            pt(&g, foe, 3, 3);
            let later = hand(&mut g, db, "Memnite");
            cast(&mut g, later, &[]);
            let m = at(&g, later, Battlefield);
            next(&mut g);
            pt(&g, m, 1 + dp, 1 + dt);
            if dp == 3 {
                kw(&g, bear, Trample);
                kw(&g, m, Trample)
            }
        }
        ("Ajani Unrelenting", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            let c = token(&g, "Cadet", 1, 3, 2, &[], &[Haste]);
            pt(&g, bear, 3, 2);
            kw(&g, bear, Haste);
            pt(&g, foe, 3, 3);
            stop(&mut g, B, Step::Upkeep);
            pt(&g, c, 2, 2);
            no_kw(&g, bear, Haste);
        }
        ("Ajani Unrelenting", 1) => {
            let a = hand(&mut g, db, "Swamp");
            let b = hand(&mut g, db, "Shock");
            use_ability(&mut g, src, i, -2, &[]);
            token(&g, "Cadet", 1, 2, 2, &[], &[]);
            after(&g, a, Graveyard);
            after(&g, b, Graveyard);
            after(&g, draw, Hand);
            after(&g, second, Hand);
            assert_eq!(g.player(A).hand.len(), 2)
        }
        ("Ajani Unrelenting", 2) => {
            let big = add(&mut g, db, B, "Giant Spider", Battlefield);
            let survivor = add(&mut g, db, B, "Craw Wurm", Battlefield);
            use_ability(&mut g, src, i, -3, &[]);
            token(&g, "Cadet", 1, 2, 2, &[], &[]);
            after(&g, bear, Graveyard);
            after(&g, foe, Graveyard);
            after(&g, big, Graveyard);
            assert_eq!(g.obj(survivor).damage, 4);
        }
        ("Ajani, Strength of the Pride", 0) => {
            land(&mut g, db, "Jace Beleren");
            land(&mut g, db, "Suntail Hawk");
            use_ability(&mut g, src, i, 1, &[]);
            assert_eq!(g.player(A).life, 24)
        }
        ("Ajani, Strength of the Pride", 2) => {
            let ring = add(&mut g, db, B, "Sol Ring", Battlefield);
            let own = land(&mut g, db, "Sol Ring");
            let mut low = g.clone();
            low.players[0].life = 34;
            use_ability(&mut low, src, i, 0, &[]);
            for id in [src, foe, ring] {
                assert!(low.is_on_battlefield(id))
            }
            g.players[0].life = 35;
            use_ability(&mut g, src, i, 0, &[]);
            for id in [src, foe, ring] {
                after(&g, id, Exile);
            }
            for id in [bear, own, forest] {
                assert!(g.is_on_battlefield(id))
            }
        }
        ("Ashiok, Nightmare Muse", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            let id = token(&g, "Nightmare Token", 1, 2, 3, &[Color::U, Color::B], &[]);
            next(&mut g);
            let cards = [top(&g, B, 0), top(&g, B, 1)];
            combat(&mut g, &[(id, P(B))]);
            for card in cards {
                after(&g, card, Exile);
            }
            assert!(g.player(A).exile.is_empty());
        }
        ("Ashiok, Nightmare Muse", 1) => {
            let exile = g.player(B).hand[1];
            activate(&mut g, src, i, -3, &[O(foe)]);
            to_decision(&mut g);
            assert_eq!(g.pending().player(), Some(B));
            let returned = after(&g, foe, Hand);
            pick(&mut g, &[exile]);
            settle(&mut g);
            assert!(g.player(B).hand.contains(&returned));
            after(&g, exile, Exile);
        }
        ("Ashiok, Nightmare Muse", 2) => {
            let own = add(&mut g, db, A, "Memnite", Exile);
            let fresh = [
                "Savannah Lions",
                "Air Elemental",
                "Centaur Courser",
                "Runeclaw Bear",
            ]
            .map(|n| add(&mut g, db, B, n, Exile));
            activate(&mut g, src, i, -7, &[]);
            to_decision(&mut g);
            assert!(
                matches!(g.pending(),Decision::PickCards{ref options,min:0,max:3,..}if !options.contains(&own))
            );
            assert!(g
                .submit(
                    A,
                    Action::PickCards {
                        cards: fresh.to_vec()
                    }
                )
                .is_err());
            pick(&mut g, &fresh[..3]);
            settle(&mut g);
            for &card in &fresh[..3] {
                assert_eq!(g.obj(at(&g, card, Battlefield)).controller, A);
            }
            assert_eq!(g.obj(fresh[3]).zone, Exile);
            assert_eq!(g.obj(own).zone, Exile);
        }
        ("Ashiok, Wicked Manipulator", 0) => {
            activate(&mut g, src, i, 1, &[]);
            pick(&mut g, &[second]);
            settle(&mut g);
            after(&g, second, Hand);
            after(&g, draw, Exile);
            let card = hand(&mut g, db, "Gitaxian Probe");
            let cost = [top(&g, A, 0), top(&g, A, 1)];
            submit(
                &mut g,
                Action::Cast {
                    card,
                    choices: Choices {
                        phyrexian_life: 1,
                        targets: vec![vec![P(B)]],
                        ..Default::default()
                    },
                },
            );
            assert_eq!(g.player(A).life, 20);
            assert_eq!(
                g.player(A).exile.len(),
                3,
                "replacement cards {:?}",
                g.player(A).exile
            );
            for id in cost {
                after(&g, id, Exile);
            }
            settle(&mut g);
            let multiple = hand(&mut g, db, "Dismember");
            land(&mut g, db, "Island");
            let four = (0..4).map(|i| top(&g, A, i)).collect::<Vec<_>>();
            submit(
                &mut g,
                Action::Cast {
                    card: multiple,
                    choices: Choices {
                        phyrexian_life: 2,
                        targets: vec![vec![O(foe)]],
                        ..Default::default()
                    },
                },
            );
            assert_eq!(g.player(A).life, 20);
            for card in four {
                after(&g, card, Exile);
            }
            settle(&mut g);
            after(&g, foe, Graveyard);
            for size in 0..=3 {
                let mut spec = row["fixture"].clone();
                spec["players"][0]["library"]
                    .as_array_mut()
                    .unwrap()
                    .truncate(size);
                let start = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
                let (mut sample, _) = entry(start, n);
                let cards = sample.player(A).library.clone();
                let bolt = hand(&mut sample, db, "Gut Shot");
                submit(
                    &mut sample,
                    Action::Cast {
                        card: bolt,
                        choices: Choices {
                            phyrexian_life: 1,
                            targets: vec![vec![P(B)]],
                            ..Default::default()
                        },
                    },
                );
                settle(&mut sample);
                assert_eq!(sample.player(B).life, 19);
                if size < 2 {
                    assert_eq!(sample.player(A).life, 18);
                    assert_eq!(sample.player(A).library, cards);
                } else {
                    assert_eq!(sample.player(A).life, 20);
                    assert_eq!(sample.player(A).library.len(), size - 2);
                    for &id in cards.iter().rev().take(2) {
                        after(&sample, id, Exile);
                    }
                }
            }
        }
        ("Ashiok, Wicked Manipulator", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            token(&g, "Nightmare Token", 2, 1, 1, &[Color::B], &[]);
            let mut zero = g.clone();
            stop(&mut zero, A, Step::BeginCombat);
            token(&zero, "Nightmare Token", 2, 1, 1, &[Color::B], &[]);
            next(&mut g);
            use_ability(&mut g, src, 0, 1, &[]);
            stop(&mut g, A, Step::BeginCombat);
            token(&g, "Nightmare Token", 2, 2, 2, &[Color::B], &[]);
        }
        ("Ashiok, Wicked Manipulator", 2) => {
            for n in ["Mountain", "Shock", "Grizzly Bears"] {
                add(&mut g, db, A, n, Exile);
            }
            add(&mut g, db, B, "Centaur Courser", Exile);
            let cards = [top(&g, B, 0), top(&g, B, 1), top(&g, B, 2)];
            use_ability(&mut g, src, i, -7, &[P(B)]);
            for id in cards {
                after(&g, id, Exile);
            }
            assert_eq!(g.player(B).exile.len(), 4)
        }
        ("Deb Thomas", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            token(&g, "Employee Token", 1, 1, 1, &[Color::R], &[]);
            assert_eq!(loyalty(&g, src), 5);
        }
        ("Deb Thomas", 1) => {
            let dog = named(&g, A, "Isamaru, Hound of Konda");
            use_ability(&mut g, src, 0, 1, &[]);
            next(&mut g);
            use_ability(&mut g, src, i, -3, &[]);
            pt(&g, dog, 5, 2);
            pt(&g, bear, 2, 2);
            pt(&g, foe, 3, 3);
            let e = token(&g, "Employee Token", 1, 4, 1, &[Color::R], &[]);
            stop(&mut g, B, Step::Upkeep);
            pt(&g, dog, 2, 2);
            pt(&g, e, 1, 1);
        }

        ("Domri, Chaos Bringer", 0) => {
            for (color, creature, option) in [(Color::G, "Llanowar Elves", 0), (Color::R, "Goblin Piker", 1)]
            {
                let mut sample = g.clone();
                let c = hand(&mut sample, db, creature);
                if color == Color::R {
                    land(&mut sample, db, "Plains");
                }
                activate(&mut sample, src, i, 1, &[]);
                to_decision(&mut sample);
                let Decision::PickOptions {
                    purpose: Purpose::ManaColor,
                    options,
                    ..
                } = sample.pending()
                else {
                    panic!("missing mana choice")
                };
                assert_eq!(options.len(), 2);
                choose(
                    &mut sample,
                    options.iter().position(|x| *x == Opt::Color(color)).unwrap(),
                );
                settle(&mut sample);
                assert_eq!(sample.player(A).pool.total(), 1);
                assert_eq!(sample.player(A).pool.count(color.index()), 1);
                submit(&mut sample, Action::cast(c, vec![]));
                advance(&mut sample, |x| {
                    idle(x) || !matches!(x.pending(), Decision::Priority { .. })
                });
                assert!(
                    !idle(&sample),
                    "no riot choice, keywords {:?}",
                    sample.chars(at(&sample, c, Battlefield)).keywords
                );
                assert!(matches!(sample.pending(),Decision::PickOptions{ref options,..}if options.len()==2));
                choose(&mut sample, option);
                settle(&mut sample);
                let id = at(&sample, c, Battlefield);
                assert_eq!(sample.player(A).pool.total(), 0);
                if option == 0 {
                    assert_eq!(count(&sample, id, CounterKind::P1P1), 1);
                    pt(&sample, id, 2, 2);
                    no_kw(&sample, id, Haste);
                } else {
                    assert_eq!(count(&sample, id, CounterKind::P1P1), 0);
                    kw(&sample, id, Haste);
                    pt(&sample, id, 2, 1);
                }
            }
        }
        ("Domri, Chaos Bringer", 1) => {
            let fourth = top(&g, A, 3);
            let third = top(&g, A, 2);
            activate(&mut g, src, i, -3, &[]);
            accept(&mut g);
            pick(&mut g, &[second, fourth]);
            settle(&mut g);
            after(&g, second, Hand);
            after(&g, fourth, Hand);
            for id in [draw, third] {
                assert!(g.player(A).library[..2].contains(&latest(&g, id)))
            }
        }
        ("Domri, Chaos Bringer", 2) => {
            use_ability(&mut g, src, i, -8, &[]);
            for (j, p) in [A, B].into_iter().enumerate() {
                stop(&mut g, p, Step::End);
                token(&g, "Beast Token", 1 + j, 4, 4, &[Color::R, Color::G], &[Trample]);
            }
        }
        ("Estrid, the Masked", 0) => {
            use_ability(&mut g, src, 1, -1, &[O(bear)]);
            let other = land(&mut g, db, "Grizzly Bears");
            next(&mut g);
            combat(&mut g, &[(bear, P(B)), (other, P(B))]);
            assert!(g.obj(bear).tapped && g.obj(other).tapped);
            use_ability(&mut g, src, i, 2, &[]);
            assert!(!g.obj(bear).tapped && g.obj(other).tapped)
        }
        ("Estrid, the Masked", 1) => {
            assert!(g
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: i,
                        choices: Choices::targets(vec![vec![O(src)]])
                    }
                )
                .is_err());
            use_ability(&mut g, src, i, -1, &[O(bear)]);
            let mask = tokens(&g, "Mask");
            assert_eq!(mask.len(), 1);
            assert_eq!(g.obj(mask[0]).attached_to, Some(bear));
            kw(&g, mask[0], UmbraArmor);
            spell(&mut g, db, "Lightning Bolt", &["Mountain"], &[O(bear)]);
            assert!(g.is_on_battlefield(bear));
            assert_eq!(g.obj(bear).damage, 0);
            assert!(tokens(&g, "Mask").is_empty())
        }
        ("Estrid, the Masked", 2) => {
            let aura = add(&mut g, db, A, "Pacifism", Library);
            let anthem = add(&mut g, db, A, "Glorious Anthem", Library);
            let sz = g.player(A).library.len();
            use_ability(&mut g, src, i, -7, &[]);
            assert_eq!(g.player(A).library.len(), sz - 7);
            assert_eq!(g.player(A).graveyard.len(), 5);
            let a = at(&g, aura, Battlefield);
            let b = at(&g, anthem, Battlefield);
            assert!(g.obj(a).timestamp > g.obj(b).timestamp);
            assert!(g.obj(a).attached_to.is_some());
            pt(&g, bear, 3, 3);
        }
        ("Feroz, Ulgrotha's Warden", 0) => {
            use_ability(&mut g, src, i, 2, &[]);
            token(&g, "Bird Token", 2, 1, 1, &[Color::U], &[Flying]);
        }
        ("Feroz, Ulgrotha's Warden", 1) => {
            let ok = hand(&mut g, db, "Hill Giant");
            let big = hand(&mut g, db, "Air Elemental");
            activate(&mut g, src, i, 0, &[]);
            accept(&mut g);
            assert!(
                matches!(g.pending(),Decision::PickCards{ref options,..} if !options.contains(&big)&&options.contains(&ok))
            );
            pick(&mut g, &[ok]);
            settle(&mut g);
            after(&g, ok, Battlefield);
            after(&g, draw, Hand);
        }
        ("Feroz, Ulgrotha's Warden", 2) => {
            let c = hand(&mut g, db, "Memnite");
            assert!(allowed(&g, c));
            use_ability(&mut g, src, i, -7, &[]);
            let ban = tokens(&g, "Feroz's Ban");
            assert_eq!(ban.len(), 1);
            assert_eq!(g.obj(ban[0]).def.mana_cost.mana_value(), 6);
            assert!(!allowed(&g, c));
            land(&mut g, db, "Swamp");
            assert!(!allowed(&g, c));
            land(&mut g, db, "Swamp");
            cast(&mut g, c, &[]);
            at(&g, c, Battlefield);
        }
        ("Garruk the Slayer", 0) => {
            use_ability(&mut g, src, i, 0, &[]);
            token(&g, "Wolf Token", 1, 2, 2, &[Color::G], &[]);
        }
        ("Garruk the Slayer", 1) => {
            use_ability(&mut g, src, 0, 0, &[]);
            let w = tokens(&g, "Wolf Token")[0];
            next(&mut g);
            use_ability(&mut g, src, i, 4, &[O(w)]);
            pt(&g, w, 3, 2);
            kw(&g, w, Deathtouch);
            stop(&mut g, B, Step::Upkeep);
            pt(&g, w, 2, 2);
            no_kw(&g, w, Deathtouch)
        }
        ("Garruk the Slayer", 2) => {
            use_ability(&mut g, src, i, -10, &[O(foe)]);
            after(&g, foe, Graveyard);
            assert_eq!(loyalty(&g, src), 13);
        }
        ("Garruk the Slayer", 3) => {
            let other = add(&mut g, db, B, "Suntail Hawk", Battlefield);
            use_ability(&mut g, src, i, -25, &[]);
            after(&g, foe, Graveyard);
            after(&g, other, Graveyard);
            pt(&g, bear, 2, 2);
            assert!(g.is_on_battlefield(forest))
        }
        ("Garruk, Apex Predator", 0) => {
            let jace = named(&g, B, "Jace Beleren");
            assert!(g
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: i,
                        choices: Choices::targets(vec![vec![O(src)]])
                    }
                )
                .is_err());
            use_ability(&mut g, src, i, 1, &[O(jace)]);
            after(&g, jace, Graveyard);
        }
        ("Garruk, Apex Predator", 1) => {
            use_ability(&mut g, src, i, 1, &[]);
            token(&g, "Beast Token", 1, 3, 3, &[Color::B], &[Deathtouch]);
        }
        ("Garruk, Apex Predator", 2) => {
            let target = add(&mut g, db, B, "Giant Spider", Battlefield);
            use_ability(&mut g, src, i, -3, &[O(target)]);
            after(&g, target, Graveyard);
            assert_eq!(g.player(A).life, 24)
        }
        ("Garruk, Apex Predator", 3) => {
            use_ability(&mut g, src, i, -8, &[P(B)]);
            combat(&mut g, &[(bear, P(B))]);
            pt(&g, bear, 7, 7);
            kw(&g, bear, Trample);
            assert_eq!(g.player(B).life, 13);
            stop(&mut g, B, Step::Upkeep);
            pt(&g, bear, 2, 2);
        }
        ("Garruk, Curse Breaker", 0) => {
            let f = named(&g, A, "Forest");
            let p = named(&g, A, "Plains");
            assert!(g.obj(f).tapped && g.obj(p).tapped);
            use_ability(&mut g, src, i, 2, &[O(f), O(p)]);
            assert!(!g.obj(f).tapped && !g.obj(p).tapped);
            assert_eq!(
                g.permanents_of(A).iter().filter(|&&id| g.obj(id).tapped).count(),
                3
            )
        }
        ("Garruk, Curse Breaker", 1) => {
            let c = hand(&mut g, db, "Memnite");
            cast(&mut g, c, &[]);
            assert_eq!(g.player(A).hand.len(), pre);
            use_ability(&mut g, src, i, -3, &[]);
            token(&g, "Beast Token", 1, 4, 4, &[Color::G], &[Trample]);
            after(&g, draw, Hand);
        }
        ("Garruk, Curse Breaker", 2) => {
            let other = land(&mut g, db, "Grizzly Bears");
            use_ability(&mut g, src, i, -4, &[]);
            combat(&mut g, &[(bear, P(B))]);
            pt(&g, bear, 4, 4);
            kw(&g, bear, Trample);
            pt(&g, other, 2, 2);
            next(&mut g);
            combat(&mut g, &[(other, P(B))]);
            pt(&g, other, 2, 2);
        }
        ("Garruk, Cursed Huntsman", 0) => {
            use_ability(&mut g, src, i, 0, &[]);
            let w = token(&g, "Wolf Token", 2, 2, 2, &[Color::B, Color::G], &[]);
            let old = loyalty(&g, src);
            spell(&mut g, db, "Lightning Bolt", &["Mountain"], &[O(w)]);
            assert_eq!(tokens(&g, "Wolf Token").len(), 1);
            assert_eq!(loyalty(&g, src), old + 1)
        }
        ("Garruk, Cursed Huntsman", 1) => {
            use_ability(&mut g, src, i, -3, &[O(foe)]);
            after(&g, foe, Graveyard);
            after(&g, draw, Hand);
        }
        ("Garruk, Veiled Butcher", 0) => {
            use_ability(&mut g, src, i, 2, &[O(foe)]);
            pt(&g, foe, -1, 2);
            stop(&mut g, B, Step::Main1);
            pt(&g, foe, -1, 2);
            next(&mut g);
            pt(&g, foe, 3, 3)
        }
        ("Garruk, Veiled Butcher", 1) => {
            let mut empty = g.clone();
            spell(&mut empty, db, "Shock", &["Mountain"], &[O(bear)]);
            use_ability(&mut empty, src, i, -2, &[]);
            after(&empty, foe, Exile);
            assert!(tokens(&empty, "Beast Token").is_empty());
            let mut stolen = g.clone();
            spell(&mut stolen, db, "Shock", &["Mountain"], &[O(bear)]);
            spell(
                &mut stolen,
                db,
                "Act of Treason",
                &["Mountain", "Plains", "Plains"],
                &[O(foe)],
            );
            assert_eq!((stolen.obj(foe).controller, stolen.obj(foe).owner), (A, B));
            use_ability(&mut stolen, src, i, -2, &[]);
            after(&stolen, foe, Graveyard);
            token(&stolen, "Beast Token", 1, 4, 4, &[Color::G], &[Trample]);
            use_ability(&mut g, src, i, -2, &[]);
            after(&g, bear, Graveyard);
            after(&g, foe, Exile);
            token(&g, "Beast Token", 1, 4, 4, &[Color::G], &[Trample]);
        }
        ("Garruk, Veiled Butcher", 2) => {
            let mut all = g.clone();
            let old = all.player(B).hand[1];
            let extra = add(&mut all, db, B, "Shock", Hand);
            activate(&mut all, src, i, -3, &[]);
            pick(&mut all, &[old, extra]);
            settle(&mut all);
            assert_eq!(all.player(A).hand.len(), pre);
            use_ability(&mut g, src, i, -3, &[]);
            assert!(g.player(B).hand.is_empty());
            after(&g, draw, Hand);
            let mut spec = row["fixture"].clone();
            spec["players"].as_array_mut().unwrap().extend([
                serde_json::json!({"hand":["Shock","Revitalize"],"library":["Forest"]}),
                serde_json::json!({"hand":["Shock"],"library":["Plains"]}),
            ]);
            let four = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
            let (mut trial, walker) = entry(four, n);
            use_ability(&mut trial, walker, i, -3, &[]);
            for seat in &trial.players[1..] {
                assert!(seat.hand.is_empty());
            }
            assert_eq!(trial.player(A).hand.len(), 2);
        }
        ("Gideon, Ally of Zendikar", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            pt(&g, src, 5, 5);
            let t = &g.chars(src).types;
            assert!(t.has(CardType::Planeswalker) && t.has(CardType::Creature));
            for s in ["Human", "Soldier", "Ally"] {
                assert!(t.has_subtype(s))
            }
            kw(&g, src, Indestructible);
            spell(&mut g, db, "Lightning Bolt", &["Mountain"], &[O(src)]);
            assert_eq!((g.obj(src).damage, loyalty(&g, src)), (0, 5));
            stop(&mut g, B, Step::Upkeep);
            assert!(!g.is_creature(src));
            no_kw(&g, src, Indestructible)
        }
        ("Gideon, Ally of Zendikar", 1) => {
            use_ability(&mut g, src, i, 0, &[]);
            token(&g, "Knight Ally Token", 1, 2, 2, &[Color::W], &[]);
        }
        ("Greensleeves", 0) => {
            use_ability(&mut g, src, i, 2, &[]);
            let w = token(&g, "Giant Badger", 1, 2, 2, &[Color::G], &[]);
            assert_eq!(g.obj(w).def.mana_cost.mana_value(), 3);
            stop(&mut g, B, Step::Main1);
            attack(&mut g, &[(foe, P(A))]);
            blockers(&mut g);
            submit(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(w, foe)],
                },
            );
            stop(&mut g, B, Step::Main2);
            pt(&g, w, 4, 4);
            after(&g, foe, Graveyard);
        }
        ("Greensleeves", 1) => {
            let third = top(&g, A, 2);
            use_ability(&mut g, src, i, -3, &[]);
            after(&g, third, Graveyard);
            for id in [draw, second] {
                at(&g, id, Hand);
            }
            assert_eq!(g.player(A).hand.len(), 2)
        }
        ("Greensleeves", 2) => {
            use_ability(&mut g, src, i, -8, &[]);
            pt(&g, bear, 8, 8);
            kw(&g, bear, Trample);
            pt(&g, foe, 3, 3);
            stop(&mut g, B, Step::Main1);
            pt(&g, bear, 2, 2);
            no_kw(&g, bear, Trample)
        }

        ("Jace Reawakened", 0) => {
            let discard = hand(&mut g, db, "Shock");
            activate(&mut g, src, i, 1, &[]);
            pick(&mut g, &[discard]);
            settle(&mut g);
            after(&g, discard, Graveyard);
            after(&g, draw, Hand);
        }
        ("Jace Reawakened", 1) => {
            let low = hand(&mut g, db, "Centaur Courser");
            let high = hand(&mut g, db, "Hill Giant");
            activate(&mut g, src, i, 1, &[]);
            accept(&mut g);
            assert!(
                matches!(g.pending(),Decision::PickCards{ref options,..}if options.contains(&low)&&!options.contains(&high))
            );
            pick(&mut g, &[low]);
            settle(&mut g);
            let plotted = after(&g, low, Exile);
            assert!(!allowed(&g, plotted));
            next(&mut g);
            let a=g.legal_actions_of_card(A,plotted).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if matches!(choices.alt,Some(mtg_engine::decision::AltCast::Plotted)))).unwrap();
            submit(&mut g, a);
            settle(&mut g);
            at(&g, plotted, Battlefield);
        }
        ("Jace Reawakened", 2) | ("Jaya, Fiery Negotiator", 3) => {
            let copies = if i == 2 { 1 } else { 2 };
            use_ability(&mut g, src, i, if i == 2 { -6 } else { -8 }, &[]);
            let c = hand(&mut g, db, "Shock");
            land(&mut g, db, "Mountain");
            submit(&mut g, Action::cast(c, vec![P(B)]));
            advance(&mut g, |x| {
                idle(x)
                    || matches!(
                        x.pending(),
                        Decision::PickTargets { .. } | Decision::PickOptions { .. }
                    )
            });
            let mut answers = 0;
            for _ in 0..64 {
                if idle(&g) {
                    break;
                }
                match g.pending() {
                    Decision::PickTargets { options, .. } => {
                        assert!(options.contains(&P(A)));
                        submit(&mut g, Action::PickTargets { targets: vec![P(A)] });
                        answers += 1;
                    }
                    _ => step(&mut g),
                }
                assert!(answers <= copies)
            }
            assert!(idle(&g));
            assert_eq!(answers, copies);
            assert_eq!(g.player(A).life + g.player(B).life, 40 - 2 * (1 + copies));
            assert_eq!(g.player(A).life, 20 - 2 * answers);
            assert_eq!(g.player(B).life, 20 - 2 * (1 + copies - answers));
            if i == 2 {
                next(&mut g);
                spell(&mut g, db, "Shock", &["Mountain"], &[P(B)]);
                assert_eq!(g.player(A).life + g.player(B).life, 34)
            }
        }
        ("Jace, Cunning Castaway", 0) => {
            let discard = hand(&mut g, db, "Shock");
            let other = land(&mut g, db, "Grizzly Bears");
            use_ability(&mut g, src, i, 1, &[]);
            combat(&mut g, &[(bear, P(B)), (other, P(B))]);
            after(&g, discard, Graveyard);
            after(&g, draw, Hand);
            assert_eq!(g.player(A).hand.len(), 1);
            assert_eq!(g.player(B).life, 16)
        }
        ("Jace, Cunning Castaway", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            let ill = token(&g, "Illusion Token", 1, 2, 2, &[Color::U], &[]);
            let c = hand(&mut g, db, "Giant Growth");
            land(&mut g, db, "Forest");
            submit(&mut g, Action::cast(c, vec![O(ill)]));
            assert_eq!(g.stack.len(), 2);
            settle(&mut g);
            assert!(!g.is_on_battlefield(ill));
            at(&g, c, Graveyard);
        }
        ("Jace, Cunning Castaway", 2) => {
            use_ability(&mut g, src, i, -5, &[]);
            let copies = tokens(&g, n);
            assert_eq!(copies.len(), 2);
            for id in copies {
                assert_eq!(loyalty(&g, id), 3);
                assert!(!g
                    .chars(id)
                    .types
                    .has_supertype(mtg_engine::card::Supertype::Legendary));
                use_ability(&mut g, id, 1, -2, &[]);
            }
            token(&g, "Illusion Token", 2, 2, 2, &[Color::U], &[]);
        }
        ("Jared Carthalion", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            token(&g, "Kavu Token", 1, 3, 3, &Color::ALL, &[Trample]);
        }
        ("Jared Carthalion", 1) => {
            use_ability(&mut g, src, 0, 1, &[]);
            let k = tokens(&g, "Kavu Token")[0];
            next(&mut g);
            use_ability(&mut g, src, i, -3, &[O(k), O(bear)]);
            assert_eq!(
                (
                    count(&g, k, CounterKind::P1P1),
                    count(&g, bear, CounterKind::P1P1)
                ),
                (5, 1)
            );
            pt(&g, k, 8, 8);
            pt(&g, bear, 3, 3);
            pt(&g, foe, 3, 3)
        }
        ("Jared Carthalion", 2) => {
            let five = g.player(A).graveyard[0];
            let mut less = g.clone();
            let two = add(&mut less, db, A, "Azorius First-Wing", Graveyard);
            use_ability(&mut less, src, i, -6, &[O(two)]);
            after(&less, two, Hand);
            assert_eq!(less.player(A).hand.len(), 1);
            assert!(tokens(&less, "Treasure Token").is_empty());
            use_ability(&mut g, src, i, -6, &[O(five)]);
            after(&g, five, Hand);
            after(&g, draw, Hand);
            let ts = tokens(&g, "Treasure Token");
            assert_eq!(ts.len(), 2);
            assert!(g.chars(ts[0]).types.has_subtype("Treasure"))
        }
        ("Jaya, Fiery Negotiator", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            let m = token(&g, "Monk Token", 1, 1, 1, &[Color::R], &[Prowess]);
            spell(&mut g, db, "Shock", &["Mountain"], &[P(B)]);
            pt(&g, m, 2, 2);
            stop(&mut g, B, Step::Main1);
            pt(&g, m, 1, 1)
        }
        ("Jaya, Fiery Negotiator", 1) => {
            activate(&mut g, src, i, -1, &[]);
            pick(&mut g, &[second]);
            settle(&mut g);
            let chosen = after(&g, second, Exile);
            let other = after(&g, draw, Exile);
            land(&mut g, db, "Forest");
            land(&mut g, db, "Forest");
            assert!(allowed(&g, chosen));
            assert!(g
                .submit(
                    A,
                    Action::PlayLand {
                        card: other,
                        back: false
                    }
                )
                .is_err());
            let mut expired = g.clone();
            next(&mut expired);
            assert!(!allowed(&expired, chosen));
            let a = g
                .legal_actions_of_card(A, chosen)
                .into_iter()
                .find(|x| matches!(x, Action::Cast { .. }))
                .unwrap();
            submit(&mut g, a);
            settle(&mut g);
            at(&g, chosen, Battlefield);
        }
        ("Jaya, Fiery Negotiator", 2) => {
            let other = land(&mut g, db, "Grizzly Bears");
            use_ability(&mut g, src, i, -2, &[O(foe)]);
            attack(&mut g, &[(bear, P(B)), (other, P(B))]);
            blockers(&mut g);
            assert_eq!(g.obj(foe).damage, 2);
            stop(&mut g, A, Step::Main2);
            next(&mut g);
            combat(&mut g, &[(bear, P(B))]);
            assert_eq!(g.obj(foe).damage, 0)
        }
        ("Kaito Shizuki", 0) => {
            let mut attacked = g.clone();
            combat(&mut attacked, &[(bear, P(B))]);
            use_ability(&mut attacked, src, i, 1, &[]);
            after(&attacked, draw, Hand);
            use_ability(&mut g, src, i, 1, &[]);
            at(&g, draw, Graveyard);
            stop(&mut g, A, Step::End);
            assert_eq!(g.obj(src).zone, PhasedOut);
            next(&mut g);
            assert!(g.is_on_battlefield(src));
            stop(&mut g, A, Step::End);
            assert!(g.is_on_battlefield(src));
        }
        ("Kaito Shizuki", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            let ninja = token(&g, "Ninja Token", 1, 1, 1, &[Color::U], &[]);
            next(&mut g);
            attack(&mut g, &[(ninja, P(B)), (bear, P(B))]);
            blockers(&mut g);
            assert!(!g.can_block(foe, ninja) && g.can_block(foe, bear));
            stop(&mut g, A, Step::Main2);
            assert_eq!(g.player(B).life, 17)
        }
        ("Kaito Shizuki", 2) => {
            let blue = top(&g, A, 3);
            use_ability(&mut g, src, i, -7, &[]);
            attack(&mut g, &[(bear, P(B))]);
            advance(&mut g, |x| {
                matches!(x.pending(), Decision::PickCards { .. }) || x.step == Step::Main2
            });
            assert!(
                matches!(g.pending(),Decision::PickCards{ref options,..}if options.contains(&blue)&&!options.contains(&second))
            );
            pick(&mut g, &[blue]);
            stop(&mut g, A, Step::Main2);
            after(&g, blue, Battlefield);
        }
        ("Kaito, Cunning Infiltrator", 0) => {
            let other = land(&mut g, db, "Grizzly Bears");
            use_ability(&mut g, src, i, 1, &[O(bear)]);
            at(&g, draw, Graveyard);
            attack(&mut g, &[(bear, P(B)), (other, P(B))]);
            blockers(&mut g);
            assert!(!g.can_block(foe, bear) && g.can_block(foe, other));
            stop(&mut g, A, Step::Main2);
            assert_eq!(loyalty(&g, src), 6)
        }
        ("Kaito, Cunning Infiltrator", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            token(&g, "Ninja Token", 1, 2, 1, &[Color::U], &[]);
        }
        ("Kaito, Cunning Infiltrator", 2) => {
            use_ability(&mut g, src, i, -9, &[]);
            let selfspell = hand(&mut g, db, "Memnite");
            cast(&mut g, selfspell, &[]);
            token(&g, "Ninja Token", 1, 2, 1, &[Color::U], &[]);
            stop(&mut g, B, Step::Main1);
            let theirs = add(&mut g, db, B, "Memnite", Hand);
            cast(&mut g, theirs, &[]);
            token(&g, "Ninja Token", 2, 2, 1, &[Color::U], &[]);
        }
        ("Kaito, Dancing Shadow", 0) => {
            use_ability(&mut g, src, i, 1, &[O(foe)]);
            assert!(!g.can_block_when_attacking(foe, bear));
            let other = add(&mut g, db, B, "Runeclaw Bear", Battlefield);
            advance(&mut g, |x| {
                x.active == B && matches!(x.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(foe, P(A))]
                    }
                )
                .is_err());
            combat(&mut g, &[(other, P(A))]);
            next(&mut g);
            assert!(g.can_block_when_attacking(foe, bear));
        }
        ("Kaito, Dancing Shadow", 1) => {
            use_ability(&mut g, src, i, 0, &[]);
            after(&g, draw, Hand);
            attack(&mut g, &[(bear, P(B))]);
            advance(&mut g, |x| {
                matches!(
                    x.pending(),
                    Decision::PickCards {
                        purpose: Purpose::ChooseCard,
                        ..
                    }
                ) || x.step == Step::Main2
            });
            pick(&mut g, &[bear]);
            stop(&mut g, A, Step::Main2);
            after(&g, bear, Hand);
            use_ability(&mut g, src, i, 0, &[]);
            after(&g, second, Hand);
        }
        ("Kaito, Dancing Shadow", 2) => {
            use_ability(&mut g, src, i, -2, &[]);
            let id = token(&g, "Drone Token", 1, 2, 2, &[], &[Deathtouch]);
            assert!(g.chars(id).is(CardType::Artifact));
            spell(&mut g, db, "Unsummon", &["Island"], &[O(id)]);
            assert_eq!((g.player(A).life, g.player(B).life), (22, 18));
            assert!(!g.is_on_battlefield(id))
        }
        ("Kiora, the Crashing Wave", 0) => {
            use_ability(&mut g, src, i, 1, &[O(foe)]);
            spell(&mut g, db, "Lightning Bolt", &["Mountain"], &[O(foe)]);
            assert_eq!(g.obj(foe).damage, 0);
            assert!(g.is_on_battlefield(foe));
            stop(&mut g, B, Step::Main1);
            combat(&mut g, &[(foe, P(A))]);
            assert_eq!(g.player(A).life, 20);
            next(&mut g);
            spell(&mut g, db, "Lightning Bolt", &["Mountain"], &[O(foe)]);
            after(&g, foe, Graveyard);
        }
        ("Kiora, the Crashing Wave", 1) => {
            use_ability(&mut g, src, i, -1, &[]);
            let a = after(&g, draw, Hand);
            let b = hand(&mut g, db, "Forest");
            let c = hand(&mut g, db, "Swamp");
            for card in [a, b] {
                submit(&mut g, Action::PlayLand { card, back: false });
                after(&g, card, Battlefield);
            }
            assert!(g.submit(A, Action::PlayLand { card: c, back: false }).is_err());
            assert_eq!(g.player(A).lands_played, 2)
        }
        ("Kiora, the Crashing Wave", 2) => {
            use_ability(&mut g, src, i, -5, &[]);
            stop(&mut g, A, Step::End);
            token(&g, "Kraken Token", 1, 9, 9, &[Color::U], &[]);
            stop(&mut g, B, Step::End);
            assert_eq!(tokens(&g, "Kraken Token").len(), 1)
        }

        ("Mordenkainen", 0) => {
            let discard = hand(&mut g, db, "Hill Giant");
            activate(&mut g, src, i, 2, &[]);
            pick(&mut g, &[discard]);
            settle(&mut g);
            after(&g, draw, Hand);
            after(&g, second, Hand);
            assert_eq!(g.player(A).library[0], after(&g, discard, Library))
        }
        ("Mordenkainen", 1) => {
            let a = hand(&mut g, db, "Memnite");
            hand(&mut g, db, "Forest");
            use_ability(&mut g, src, i, -2, &[]);
            let t = token(&g, "Dog Illusion Token", 1, 4, 4, &[Color::U], &[]);
            cast(&mut g, a, &[]);
            pt(&g, t, 2, 2);
            next(&mut g);
            pt(&g, t, 4, 4)
        }
        ("Mordenkainen", 2) => {
            let lib = g.player(A).library.clone();
            let old = ["Savannah Lions", "Memnite", "Island"].map(|n| hand(&mut g, db, n));
            use_ability(&mut g, src, i, -10, &[]);
            for &id in &lib {
                at(&g, id, Hand);
            }
            for id in old {
                at(&g, id, Library);
            }
            assert_eq!(g.player(A).library.len(), 3);
            stop(&mut g, B, Step::Upkeep);
            assert_eq!(g.player(A).hand.len(), lib.len());
            assert!(g.player(A).graveyard.is_empty());
        }
        ("Mu Yanling, Sky Dancer", 0) => {
            let bird = named(&g, B, "Air Elemental");
            kw(&g, bird, Flying);
            use_ability(&mut g, src, i, 2, &[O(bird)]);
            pt(&g, bird, 2, 4);
            no_kw(&g, bird, Flying);
            stop(&mut g, B, Step::Main1);
            pt(&g, bird, 2, 4);
            next(&mut g);
            pt(&g, bird, 4, 4);
            kw(&g, bird, Flying)
        }
        ("Mu Yanling, Sky Dancer", 1) => {
            use_ability(&mut g, src, i, -3, &[]);
            token(&g, "Elemental Bird Token", 1, 4, 4, &[Color::U], &[Flying]);
        }
        ("Mu Yanling, Sky Dancer", 2) => {
            use_ability(&mut g, src, i, -8, &[]);
            let island = land(&mut g, db, "Island");
            assert!(g.activated_of(forest).is_empty());
            let a = g
                .legal_actions_of_card(A, island)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .expect("Island draw action");
            submit(&mut g, a);
            assert!(g.obj(island).tapped);
            settle(&mut g);
            after(&g, draw, Hand);
        }
        ("Nissa, Ascended Animist", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            token(&g, "Phyrexian Horror Token", 1, 8, 8, &[Color::G], &[]);
        }
        ("Nissa, Ascended Animist", 1) => {
            let ring = named(&g, B, "Sol Ring");
            use_ability(&mut g, src, i, -1, &[O(ring)]);
            after(&g, ring, Graveyard);
        }
        ("Nissa, Ascended Animist", 2) => {
            use_ability(&mut g, src, i, -7, &[]);
            pt(&g, bear, 6, 6);
            kw(&g, bear, Trample);
            pt(&g, foe, 3, 3);
            stop(&mut g, B, Step::Upkeep);
            pt(&g, bear, 2, 2);
            no_kw(&g, bear, Trample)
        }
        ("Oko, the Ringleader", 0) => {
            let mut crime = g.clone();
            spell(&mut crime, db, "Shock", &["Mountain"], &[P(B)]);
            use_ability(&mut crime, src, i, 1, &[]);
            assert_eq!(crime.player(A).hand.len(), 1);
            use_ability(&mut g, src, i, 1, &[]);
            assert_eq!(g.player(A).hand.len(), 0);
            at(&g, draw, Graveyard);
            at(&g, second, Graveyard);
            advance(&mut g, |x| {
                matches!(x.pending(), Decision::PickTargets { .. }) || x.step == Step::DeclareAttackers
            });
            assert!(matches!(g.pending(),Decision::PickTargets{ref options,..}if !options.contains(&O(foe))));
            submit(
                &mut g,
                Action::PickTargets {
                    targets: vec![O(bear)],
                },
            );
            settle(&mut g);
            pt(&g, src, 2, 2);
            kw(&g, src, Hexproof);
            assert!(!g.chars(src).is(CardType::Planeswalker));
            stop(&mut g, B, Step::Upkeep);
            assert!(!g.is_creature(src));
            no_kw(&g, src, Hexproof);
        }
        ("Oko, the Ringleader", 1) => {
            use_ability(&mut g, src, i, -1, &[]);
            token(&g, "Elk Token", 1, 3, 3, &[Color::G], &[]);
        }
        ("Oko, the Ringleader", 2) => {
            land(&mut g, db, "Sol Ring");
            use_ability(&mut g, src, i, -5, &[]);
            assert_eq!(
                g.permanents_of(A)
                    .into_iter()
                    .filter(|&id| g.obj(id).token)
                    .count(),
                2
            );
            token(&g, "Runeclaw Bear", 1, 2, 2, &[Color::G], &[]);
            assert_eq!(tokens(&g, "Sol Ring").len(), 1)
        }
        ("Sorin the Mirthless", 0) => {
            let card = add(&mut g, db, A, "Hill Giant", Library);
            let mut decline = g.clone();
            activate(&mut decline, src, i, 1, &[]);
            to_decision(&mut decline);
            match decline.pending() {
                Decision::PickCards { .. } => pick(&mut decline, &[]),
                _ => choose(&mut decline, 1),
            }
            settle(&mut decline);
            assert_eq!(top(&decline, A, 0), latest(&decline, card));
            assert_eq!(decline.player(A).life, 20);
            activate(&mut g, src, i, 1, &[]);
            to_decision(&mut g);
            match g.pending() {
                Decision::PickCards { .. } => pick(&mut g, &[card]),
                _ => choose(&mut g, 0),
            }
            settle(&mut g);
            after(&g, card, Hand);
            assert_eq!(g.player(A).life, 16)
        }
        ("Sorin the Mirthless", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            token(&g, "Vampire Token", 1, 2, 3, &[Color::B], &[Flying, Lifelink]);
        }
        ("Sorin the Mirthless", 2) => {
            use_ability(&mut g, src, i, -7, &[P(B)]);
            assert_eq!((g.player(A).life, g.player(B).life), (33, 7))
        }
        ("Sorin, Lord of Innistrad", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            token(&g, "Vampire Token", 1, 1, 1, &[Color::B], &[Lifelink]);
        }
        ("Sorin, Lord of Innistrad", 2) => {
            let jace = add(&mut g, db, B, "Jace Beleren", Battlefield);
            let enemy = add(&mut g, db, B, "Suntail Hawk", Battlefield);
            use_ability(&mut g, src, i, -6, &[O(foe), O(jace), O(bear)]);
            for id in [foe, jace, bear] {
                let latest = at(&g, id, Battlefield);
                assert_ne!(id, latest);
                assert_eq!(g.obj(latest).controller, A);
                assert_eq!(g.obj(latest).owner, g.obj(id).owner);
                assert_eq!(g.obj(latest).moved_from, g.obj(id).moved_to);
            }
            assert!(g.is_on_battlefield(enemy));
            assert_eq!(g.obj(enemy).controller, B)
        }
        ("Sorin, Solemn Visitor", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            pt(&g, bear, 3, 2);
            kw(&g, bear, Lifelink);
            pt(&g, foe, 3, 3);
            combat(&mut g, &[(bear, P(B))]);
            assert_eq!(g.player(A).life, 23);
            stop(&mut g, B, Step::Upkeep);
            kw(&g, bear, Lifelink);
            next(&mut g);
            pt(&g, bear, 2, 2);
            no_kw(&g, bear, Lifelink)
        }
        ("Sorin, Solemn Visitor", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            token(&g, "Vampire Token", 1, 2, 2, &[Color::B], &[Flying]);
        }
        ("Sorin, Solemn Visitor", 2) => {
            let other = add(&mut g, db, B, "Suntail Hawk", Battlefield);
            use_ability(&mut g, src, i, -6, &[]);
            advance(&mut g, |x| {
                matches!(x.pending(), Decision::PickCards { .. }) || x.active == B && x.step == Step::Main1
            });
            assert_eq!(g.pending().player(), Some(B));
            pick(&mut g, &[other]);
            settle(&mut g);
            after(&g, other, Graveyard);
            assert!(g.is_on_battlefield(foe));
            next(&mut g);
            pt(&g, bear, 2, 2)
        }
        ("Space Beleren", 0) => {
            let mut free = g.clone();
            attack(&mut free, &[(bear, P(B))]);
            blockers(&mut free);
            assert!(free.can_block(foe, bear));
            use_ability(&mut g, src, i, 1, &[]);
            attack(&mut g, &[(bear, P(B))]);
            blockers(&mut g);
            assert!(g.can_block(named(&g, B, "Grizzly Bears"), bear));
            assert!(g
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(foe, bear)]
                    }
                )
                .is_err());
            stop(&mut g, A, Step::Main2);
            assert_eq!(g.player(B).life, 18)
        }
        ("Space Beleren", 1 | 2) => {
            activate(&mut g, src, i, if i == 1 { -1 } else { -5 }, &[]);
            to_decision(&mut g);
            assert_eq!(g.pending().purpose(), Some(Purpose::Sector));
            choose(&mut g, 1);
            settle(&mut g);
            if i == 1 {
                assert_eq!(count(&g, foe, CounterKind::P1P1), 1);
                pt(&g, foe, 4, 4)
            } else {
                after(&g, foe, Graveyard);
            }
            pt(&g, bear, 2, 2)
        }
        ("Tamiyo, Compleated Sage", 0) => {
            use_ability(&mut g, src, i, 1, &[O(foe)]);
            assert!(g.obj(foe).tapped);
            stop(&mut g, B, Step::Main1);
            assert!(g.obj(foe).tapped);
            stop(&mut g, B, Step::Main1);
            assert!(!g.obj(foe).tapped)
        }
        ("Tamiyo, Compleated Sage", 1) => {
            let c = g.player(A).graveyard[0];
            assert!(g
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: i,
                        choices: Choices {
                            x: 1,
                            targets: vec![vec![O(c)]],
                            ..Default::default()
                        }
                    }
                )
                .is_err());
            use_ability(&mut g, src, i, -2, &[O(c)]);
            after(&g, c, Exile);
            token(&g, "Bronze Sable", 1, 2, 1, &[], &[]);
        }
        ("Tamiyo, Compleated Sage", 2) => {
            let card = hand(&mut g, db, "Bronze Sable");
            assert!(!allowed(&g, card));
            use_ability(&mut g, src, i, -7, &[]);
            let id = tokens(&g, "Tamiyo's Notebook");
            assert_eq!(id.len(), 1);
            let id = id[0];
            assert!(g
                .chars(id)
                .types
                .has_supertype(mtg_engine::card::Supertype::Legendary));
            assert!(g.chars(id).types.has_subtype("Book"));
            cast(&mut g, card, &[]);
            at(&g, card, Battlefield);
            submit(
                &mut g,
                Action::Activate {
                    source: id,
                    index: 0,
                    choices: Default::default(),
                },
            );
            assert!(g.obj(id).tapped);
            settle(&mut g);
            after(&g, draw, Hand);
        }

        ("Tasha, the Witch Queen", 0) => {
            let card = g.player(B).graveyard[0];
            let own = add(&mut g, db, A, "Divination", Graveyard);
            assert!(g
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: i,
                        choices: Choices::targets(vec![vec![O(own)]])
                    }
                )
                .is_err());
            use_ability(&mut g, src, i, 1, &[O(card)]);
            let ex = after(&g, card, Exile);
            assert_eq!(count(&g, ex, CounterKind::Named("PAGE".into())), 1);
            after(&g, draw, Hand);
            let mut spec = row["fixture"].clone();
            for _ in 0..2 {
                let p = spec["players"][1].clone();
                spec["players"].as_array_mut().unwrap().push(p);
            }
            let four = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
            let (mut trial, walker) = entry(four, n);
            let cards = [B, PlayerId(2), PlayerId(3)].map(|p| trial.player(p).graveyard[0]);
            let extra = add(&mut trial, db, B, "Shock", Graveyard);
            let duplicate = Action::Activate {
                source: walker,
                index: i,
                choices: Choices::targets(vec![vec![O(cards[0]), O(extra)]]),
            };
            assert!(
                trial.submit(A, duplicate).is_err(),
                "same opponent selected twice"
            );
            use_ability(&mut trial, walker, i, 1, &cards.map(O));
            for id in cards {
                let ex = after(&trial, id, Exile);
                assert_eq!(count(&trial, ex, CounterKind::Named("PAGE".into())), 1);
            }
            assert_eq!(trial.obj(extra).zone, Graveyard);
        }
        ("Tasha, the Witch Queen", 1) => {
            let card = g.player(B).graveyard[0];
            use_ability(&mut g, src, 0, 1, &[O(card)]);
            let ex = after(&g, card, Exile);
            next(&mut g);
            let blank = add(&mut g, db, B, "Shock", Exile);
            let cards = g.player(A).hand.len();
            activate(&mut g, src, i, -3, &[]);
            accept(&mut g);
            if let Decision::PickCards { ref options, .. } = g.pending() {
                assert!(!options.contains(&blank));
                pick(&mut g, &[ex]);
            }
            settle(&mut g);
            at(&g, ex, Graveyard);
            token(&g, "Demon Token", 1, 3, 3, &[Color::B], &[]);
            assert_eq!(g.player(A).hand.len(), cards + 2);
            assert_eq!(g.obj(blank).zone, Exile)
        }
        ("Teferi, Temporal Pilgrim", 0) => {
            use_ability(&mut g, src, i, 0, &[]);
            after(&g, draw, Hand);
            assert_eq!(loyalty(&g, src), 5);
            spell(&mut g, db, "Divination", &["Island", "Island", "Island"], &[]);
            assert_eq!(loyalty(&g, src), 7)
        }
        ("Teferi, Temporal Pilgrim", 1) => {
            use_ability(&mut g, src, i, -2, &[]);
            let t = token(&g, "Spirit Token", 1, 2, 2, &[Color::U], &[Vigilance]);
            spell(&mut g, db, "Divination", &["Island", "Island", "Island"], &[]);
            assert_eq!(count(&g, t, CounterKind::P1P1), 2);
            pt(&g, t, 4, 4);
            assert_eq!(loyalty(&g, src), 4);
        }
        ("Teferi, Temporal Pilgrim", 2) => {
            let ring = add(&mut g, db, B, "Sol Ring", Battlefield);
            let other = add(&mut g, db, B, "Memnite", Battlefield);
            activate(&mut g, src, i, -12, &[P(B)]);
            to_decision(&mut g);
            assert_eq!(g.pending().player(), Some(B));
            pick(&mut g, &[ring]);
            settle(&mut g);
            after(&g, ring, Hand);
            after(&g, foe, Library);
            after(&g, other, Library);
            pt(&g, bear, 2, 2);
            assert!(g.is_on_battlefield(forest));
        }
        ("Teyo, Geometric Tactician", 0) => {
            token(&g, "Wall Token", 1, 0, 4, &[Color::W], &[Flying, Defender]);
            let his = top(&g, B, 0);
            use_ability(&mut g, src, i, 1, &[P(B)]);
            after(&g, draw, Hand);
            after(&g, his, Hand);
        }
        ("Teyo, Geometric Tactician", 1) => {
            let mut spec = row["fixture"].clone();
            for _ in 0..2 {
                let p = spec["players"][1].clone();
                spec["players"].as_array_mut().unwrap().push(p);
            }
            let four = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
            let (start, walker) = entry(four, n);
            let attacker = named(&start, A, "Runeclaw Bear");
            for (side, nearest) in [(0, B), (1, PlayerId(3))] {
                let mut trial = start.clone();
                activate(&mut trial, walker, i, -2, &[]);
                to_decision(&mut trial);
                assert_eq!(trial.pending().purpose(), Some(Purpose::Direction));
                choose(&mut trial, side);
                settle(&mut trial);
                advance(&mut trial, |x| {
                    matches!(x.pending(), Decision::DeclareAttackers { .. })
                });
                for player in [B, PlayerId(2), PlayerId(3)] {
                    let mut attempt = trial.clone();
                    let result = attempt.submit(
                        A,
                        Action::DeclareAttackers {
                            attackers: vec![(attacker, P(player))],
                        },
                    );
                    assert_eq!(
                        result.is_ok(),
                        player == nearest,
                        "direction {side} against {player:?}"
                    );
                }
                combat(&mut trial, &[(attacker, P(nearest))]);
                assert_eq!(trial.player(nearest).life, 18);
                next(&mut trial);
                combat(&mut trial, &[(attacker, P(PlayerId(2)))]);
                assert_eq!(trial.player(PlayerId(2)).life, 18)
            }
        }
        ("The Eternal Wanderer", 0) => {
            use_ability(&mut g, src, i, 1, &[O(foe)]);
            let ex = after(&g, foe, Exile);
            stop(&mut g, A, Step::End);
            assert_eq!(g.obj(ex).zone, Exile);
            stop(&mut g, B, Step::End);
            let id = after(&g, ex, Battlefield);
            assert_eq!(g.obj(id).controller, B);
            let mut spec = row["fixture"].clone();
            for _ in 0..2 {
                let p = spec["players"][1].clone();
                spec["players"].as_array_mut().unwrap().push(p);
            }
            let four = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
            let (mut trial, walker) = entry(four, n);
            let own = PlayerId(2);
            let x = named(&trial, own, "Hill Giant");
            spell(
                &mut trial,
                db,
                "Act of Treason",
                &["Mountain", "Plains", "Plains"],
                &[O(x)],
            );
            assert_eq!((trial.obj(x).owner, trial.obj(x).controller), (own, A));
            use_ability(&mut trial, walker, i, 1, &[O(x)]);
            let away = after(&trial, x, Exile);
            stop(&mut trial, B, Step::End);
            assert_eq!(trial.obj(away).zone, Exile);
            stop(&mut trial, own, Step::End);
            let back = after(&trial, away, Battlefield);
            assert_eq!(trial.obj(back).controller, own);
            next(&mut trial);
            use_ability(&mut trial, walker, i, 1, &[]);
            assert!(trial.is_on_battlefield(back))
        }
        ("The Eternal Wanderer", 1) => {
            use_ability(&mut g, src, i, 0, &[]);
            token(&g, "Samurai Token", 1, 2, 2, &[Color::W], &[DoubleStrike]);
            let other = add(&mut g, db, B, "Runeclaw Bear", Battlefield);
            advance(&mut g, |x| {
                x.active == B && matches!(x.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(foe, O(src)), (other, O(src))]
                    }
                )
                .is_err());
            combat(&mut g, &[(foe, O(src)), (other, P(A))]);
            assert_eq!((loyalty(&g, src), g.player(A).life), (2, 18))
        }
        ("The Eternal Wanderer", 2) => {
            let self2 = land(&mut g, db, "Air Elemental");
            let foe2 = add(&mut g, db, B, "Suntail Hawk", Battlefield);
            activate(&mut g, src, i, -4, &[]);
            for id in [self2, foe2] {
                to_decision(&mut g);
                assert!(matches!(
                    g.pending(),
                    Decision::PickCards {
                        player: A,
                        min: 1,
                        max: 1,
                        ..
                    }
                ));
                assert!(g.submit(A, Action::PickCards { cards: vec![] }).is_err());
                pick(&mut g, &[id])
            }
            settle(&mut g);
            after(&g, bear, Graveyard);
            after(&g, foe, Graveyard);
            pt(&g, self2, 4, 4);
            pt(&g, foe2, 1, 1)
        }
        ("The Theorist, Jace Beleren", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            token(&g, "Illusion Token", 1, 1, 1, &[Color::U], &[]);
            stop(&mut g, B, Step::Main1);
            after(&g, draw, Hand);
            assert_eq!(g.player(A).hand.len(), 1)
        }
        ("The Theorist, Jace Beleren", 1) => {
            let mut spec = row["fixture"].clone();
            for _ in 0..2 {
                let p = spec["players"][1].clone();
                spec["players"].as_array_mut().unwrap().push(p);
            }
            let four = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
            let (mut trial, walker) = entry(four, n);
            let ids = [B, PlayerId(2), PlayerId(3)].map(|p| named(&trial, p, "Hill Giant"));
            let extra = add(&mut trial, db, B, "Sol Ring", Battlefield);
            let duplicate = Action::Activate {
                source: walker,
                index: i,
                choices: Choices::targets(vec![vec![O(ids[0]), O(extra)]]),
            };
            assert!(
                trial.submit(A, duplicate).is_err(),
                "same opponent selected twice"
            );
            use_ability(&mut trial, walker, i, -2, &ids.map(O));
            for id in ids {
                after(&trial, id, Hand);
            }
            assert!(trial.is_on_battlefield(extra))
        }
        ("The Theorist, Jace Beleren", 2) => {
            hand(&mut g, db, "Swamp");
            let another = land(&mut g, db, "Hill Giant");
            use_ability(&mut g, src, i, -6, &[]);
            assert_eq!(g.player(A).hand.len(), 4);
            for id in [another, bear] {
                assert_eq!(count(&g, id, CounterKind::P1P1), 4)
            }
            pt(&g, bear, 6, 6);
            pt(&g, foe, 3, 3);
        }
        ("Ugin, the Ineffable", 0) => {
            let bronze = hand(&mut g, db, "Bronze Sable");
            let colored = hand(&mut g, db, "Runeclaw Bear");
            assert!(allowed(&g, bronze));
            assert!(!allowed(&g, colored));
            cast(&mut g, bronze, &[]);
            at(&g, bronze, Battlefield);
            use_ability(&mut g, src, i, 1, &[]);
            let ex = after(&g, draw, Exile);
            let ours = g.exile_card_view(ex, A);
            let theirs = g.exile_card_view(ex, B);
            assert!(ours.face_down && theirs.face_down);
            assert_eq!(ours.real_name.as_deref(), Some("Island"));
            assert!(theirs.real_name.is_none() && theirs.name.is_empty());
            let spirit = token(&g, "Spirit Token", 1, 2, 2, &[], &[]);
            spell(&mut g, db, "Unsummon", &["Island"], &[O(spirit)]);
            after(&g, ex, Hand);
        }
        ("Ugin, the Ineffable", 1) => {
            let bad = add(&mut g, db, B, "Sol Ring", Battlefield);
            assert!(g
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: i,
                        choices: Choices::targets(vec![vec![O(bad)]])
                    }
                )
                .is_err());
            use_ability(&mut g, src, i, -3, &[O(foe)]);
            after(&g, foe, Graveyard);
        }
        ("Vraska the Unseen", 0) => {
            use_ability(&mut g, src, i, 1, &[]);
            let extra = add(&mut g, db, B, "Suntail Hawk", Battlefield);
            stop(&mut g, B, Step::Main1);
            combat(&mut g, &[(foe, O(src)), (extra, P(A))]);
            assert_eq!(loyalty(&g, src), 3);
            after(&g, foe, Graveyard);
            assert!(g.is_on_battlefield(extra));
            assert_eq!(g.player(A).life, 19);
            stop(&mut g, B, Step::Main1);
            combat(&mut g, &[(extra, O(src))]);
            assert!(g.is_on_battlefield(extra));
            assert_eq!(loyalty(&g, src), 2);
        }
        ("Vraska the Unseen", 1) => {
            assert!(g
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: i,
                        choices: Choices::targets(vec![vec![O(forest)]])
                    }
                )
                .is_err());
            let ring = add(&mut g, db, B, "Sol Ring", Battlefield);
            use_ability(&mut g, src, i, -3, &[O(ring)]);
            after(&g, ring, Graveyard);
        }
        ("Vraska the Unseen", 2) => {
            use_ability(&mut g, src, i, -7, &[]);
            let id = token(&g, "Assassin Token", 3, 1, 1, &[Color::B], &[]);
            next(&mut g);
            attack(&mut g, &[(id, P(B))]);
            advance(&mut g, |x| x.game_over.is_some() || x.step == Step::Main2);
            assert!(matches!(g.pending(),Decision::GameOver{ref winners} if winners==&[A]));
            assert_eq!(g.player(B).life, 19)
        }
        ("Worzel, the Protector", 0) => {
            let j = land(&mut g, db, "Jace Beleren");
            use_ability(&mut g, src, i, 0, &[]);
            let cat = token(&g, "Cat Token", 1, 1, 1, &[Color::W], &[]);
            let activate = Action::Activate {
                source: cat,
                index: 0,
                choices: Default::default(),
            };
            assert!(g.submit(A, activate.clone()).is_err());
            next(&mut g);
            submit(&mut g, activate);
            assert!(g.obj(cat).tapped);
            settle(&mut g);
            assert_eq!((loyalty(&g, src), loyalty(&g, j)), (5, 4));
        }
        ("Worzel, the Protector", 1) => {
            let j = add(&mut g, db, A, "Jace Beleren", Library);
            let plains = add(&mut g, db, A, "Plains", Library);
            let next = top(&g, A, 6);
            activate(&mut g, src, i, -1, &[]);
            accept(&mut g);
            assert!(
                matches!(g.pending(),Decision::PickCards{ref options,..}if options.len()==2&&options.contains(&j)&&options.contains(&plains))
            );
            pick(&mut g, &[j]);
            settle(&mut g);
            after(&g, j, Hand);
            assert_eq!(top(&g, A, 0), next);
            assert!(g.player(A).library[..5].contains(&latest(&g, plains)))
        }
        ("Worzel, the Protector", 2) => {
            use_ability(&mut g, src, i, -8, &[]);
            let id = token(&g, "Scryb Sprites", 10, 1, 1, &[Color::G], &[Flying]);
            assert_eq!(g.obj(id).def.mana_cost.mana_value(), 1)
        }
        ("Wrenn and Seven", 0) => {
            let mut cards = (0..4).map(|j| top(&g, A, j)).collect::<Vec<_>>();
            let land = add(&mut g, db, A, "Swamp", Library);
            cards.pop();
            use_ability(&mut g, src, i, 1, &[]);
            after(&g, land, Hand);
            after(&g, cards[0], Hand);
            for &id in &cards[1..] {
                after(&g, id, Graveyard);
            }
        }
        ("Wrenn and Seven", 1) => {
            let a = hand(&mut g, db, "Swamp");
            let b = hand(&mut g, db, "Forest");
            let c = hand(&mut g, db, "Mountain");
            let d = hand(&mut g, db, "Shock");
            activate(&mut g, src, i, 0, &[]);
            accept(&mut g);
            assert!(matches!(g.pending(),Decision::PickCards{ref options,min:0,..}if !options.contains(&d)));
            pick(&mut g, &[a, c]);
            settle(&mut g);
            for id in [a, c] {
                assert!(g.obj(after(&g, id, Battlefield)).tapped)
            }
            assert!(g.player(A).hand.contains(&b));
        }
        ("Wrenn and Seven", 2) => {
            use_ability(&mut g, src, i, -3, &[]);
            let tree = token(&g, "Treefolk Token", 1, 5, 5, &[Color::G], &[Reach]);
            let card = hand(&mut g, db, "Island");
            submit(&mut g, Action::PlayLand { card, back: false });
            pt(&g, tree, 6, 6)
        }
        ("Wrenn and Seven", 3) => {
            let cards = [
                "Plains",
                "Grizzly Bears",
                "Hill Giant",
                "Island",
                "Sol Ring",
                "Memnite",
                "Swamp",
                "Forest",
                "Mountain",
            ]
            .map(|n| add(&mut g, db, A, n, Graveyard));
            let left = add(&mut g, db, A, "Shock", Graveyard);
            use_ability(&mut g, src, i, -8, &[]);
            for id in cards {
                after(&g, id, Hand);
            }
            assert_eq!(g.player(A).graveyard, vec![left]);
            stop(&mut g, B, Step::Upkeep);
            assert_eq!(g.player(A).hand.len(), 9)
        }
        ("Xenagos, the Reveler", 0) => {
            land(&mut g, db, "Grizzly Bears");
            land(&mut g, db, "Suntail Hawk");
            activate(&mut g, src, i, 1, &[]);
            to_decision(&mut g);
            match g.pending() {
                Decision::Allocate { spec, .. } => {
                    assert_eq!(spec.colors, vec![Color::R, Color::G]);
                    assert_eq!(spec.total, 3);
                    submit(&mut g, Action::Allocate { amounts: vec![2, 1] })
                }
                Decision::PickOptions { .. } => {
                    for i in [0, 1, 0] {
                        choose(&mut g, i)
                    }
                }
                other => panic!("need a mana allocation {other:?}"),
            }
            settle(&mut g);
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 2, 1, 0])
        }
        ("Xenagos, the Reveler", 1) => {
            use_ability(&mut g, src, i, 0, &[]);
            token(&g, "Satyr Token", 1, 2, 2, &[Color::R, Color::G], &[Haste]);
        }
        ("Xenagos, the Reveler", 2) => {
            let cards = (0..7).map(|j| top(&g, A, j)).collect::<Vec<_>>();
            activate(&mut g, src, i, -6, &[]);
            accept(&mut g);
            assert!(
                matches!(g.pending(),Decision::PickCards{ref options,..}if !options.contains(&cards[2])&&!options.contains(&cards[6]))
            );
            pick(&mut g, &[cards[0], cards[1], cards[3]]);
            settle(&mut g);
            for (j, &id) in cards.iter().enumerate() {
                at(
                    &g,
                    id,
                    if matches!(j, 0 | 1 | 3) {
                        Battlefield
                    } else {
                        Exile
                    },
                );
            }
        }
        _ => panic!("missing {n} ability {i}"),
    }
}
