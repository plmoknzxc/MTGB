//! Regression fixtures for generated cards: drive the real decision chain, including
//! every possible result of the random selection and optional refusal.
use super::*;
use mtg_engine::{decision::AltCast, rng::Rng};
use std::collections::BTreeSet;

fn start(g: &mut Game) {
    let src = g.player(A).hand[0];
    act(g, Action::cast(src, vec![]));
}

pub(super) fn gates(mut g: Game) {
    let gates = [
        "Gate to the Citadel",
        "Gate to Seatower",
        "Gate of the Black Dragon",
        "Gate to Tumbledown",
        "Gate to Manorborn",
    ];
    let before = g.battlefield.len();
    start(&mut g);
    advance(&mut g, None, |g| {
        matches!(g.pending(), Decision::PickOptions { .. }) || quiet(g)
    });
    let Decision::PickOptions {
        player: A,
        purpose: Purpose::Conjure,
        options,
        min: 1,
        max: 1,
        ..
    } = g.pending()
    else {
        panic!("missing Gate spellbook")
    };
    assert_eq!(options.len(), gates.len());
    for n in gates {
        let i = options
            .iter()
            .position(|x| matches!(x,Opt::CardName(name) if name==n))
            .unwrap_or_else(|| panic!("missing {n}"));
        let mut t = g.clone();
        act(&mut t, Action::PickOptions { picks: vec![i] });
        pass(&mut t);
        let id = find(&t, A, n);
        assert_eq!(t.battlefield.len(), before + 1);
        assert!(subtype(&t, id, "Gate"));
        let o = t.obj(id);
        assert!(o.tapped && !o.token && !o.token_card && o.owner == A);
    }
}

pub(super) fn praetors(g: Game, _db: &mut mtg_engine::CardDb) {
    let expected = [
        "Elesh Norn, Mother of Machines",
        "Jin-Gitaxias, Progress Tyrant",
        "Sheoldred, the Apocalypse",
        "Urabrask, Heretic Praetor",
        "Vorinclex, Monstrous Raider",
        "Ebon Praetor",
    ];
    let mut seen = BTreeSet::new();
    for seed in 0..128 {
        let mut t = g.clone();
        t.rng = Rng::new(seed);
        start(&mut t);
        pass(&mut t);
        let ids = tokens(&t, A);
        assert_eq!(ids.len(), 1);
        let id = ids[0];
        let n = t.obj(id).card.name.clone();
        assert!(
            expected.contains(&n.as_str()) && subtype(&t, id, "Praetor"),
            "{n}"
        );
        assert_eq!(t.battlefield.len(), g.battlefield.len() + 1);
        if !seen.insert(n.clone()) {
            continue;
        }
        t.dev(DevOp::Move {
            card: id,
            zone: Hand,
            bottom: false,
        })
        .unwrap();
        assert!(t.player(A).hand.iter().all(|&x| t.obj(x).card.name != n));
        if seen.len() == expected.len() {
            return;
        }
    }
    panic!("incomplete Praetor pool {seen:?}");
}

fn paid(g: &Game) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
        .count()
}

fn no_copy_left(g: &Game, name: &str) {
    assert!(
        !g.objects
            .iter()
            .any(|o| o.zone != Gone && o.card.name == name),
        "copy of {name} persisted"
    );
}

pub(super) fn confluences(g: Game) {
    let mut seen = BTreeSet::new();
    for seed in 0..192 {
        let mut t = g.clone();
        t.rng = Rng::new(seed);
        let bear = find(&t, A, "Runeclaw Bear");
        let foe = find(&t, B, "Rumbling Baloth");
        start(&mut t);
        advance(&mut t, None, |g| {
            matches!(g.pending(), Decision::PickCards { .. }) || quiet(g)
        });
        let Decision::PickCards {
            player: A,
            purpose: Purpose::CastCard,
            min: 0,
            max: 1,
            options,
            ..
        } = t.pending()
        else {
            panic!("missing optional free cast")
        };
        assert_eq!(options.len(), 1);
        let id = options[0];
        let name = t.obj(id).card.name.clone();
        if !seen.insert(name.clone()) {
            continue;
        }
        assert!(t.obj(id).token);
        assert_eq!(t.obj(id).zone, Exile);
        let mut skip = t.clone();
        act(&mut skip, Action::PickCards { cards: vec![] });
        pass(&mut skip);
        no_copy_left(&skip, &name);
        let mode = match name.as_str() {
            "Righteous Confluence" | "Mystic Confluence" | "Cabaretti Confluence" => 2,
            "Maestros Confluence" | "Fiery Confluence" | "Brokers Confluence" => 1,
            "Wretched Confluence"
            | "Verdant Confluence"
            | "Obscura Confluence"
            | "Riveteers Confluence" => 0,
            _ => panic!("unexpected {name}"),
        };
        let focus = match name.as_str() {
            "Cabaretti Confluence" | "Wretched Confluence" => Player(A),
            "Maestros Confluence" | "Brokers Confluence" => Object(foe),
            _ => Object(bear),
        };
        act(&mut t, Action::PickCards { cards: vec![id] });
        let Decision::PickOptions {
            player: A,
            purpose: Purpose::CastMode,
            min: 3,
            max: 3,
            options,
            ..
        } = t.pending()
        else {
            panic!("missing modes for {name}: {:?}", t.pending())
        };
        let picks: Vec<_> = options
            .iter()
            .enumerate()
            .filter_map(|(i, x)| (*x == Opt::Mode(mode)).then_some(i))
            .collect();
        assert_eq!(picks.len(), 3, "{name}");
        act(&mut t, Action::PickOptions { picks });
        advance(&mut t, Some(focus), |g| {
            matches!(g.pending(), Decision::Priority { .. })
        });
        assert!(
            t.stack
                .iter()
                .any(|s| s.controller == A && s.card.is_some_and(|i| t.obj(i).card.name == name)),
            "{name} not cast"
        );
        assert_eq!(paid(&t), 5);
        pass(&mut t);
        no_copy_left(&t, &name);
        match name.as_str() {
            "Righteous Confluence" => assert_eq!(t.player(A).life, 55),
            "Mystic Confluence" => assert_eq!(t.player(A).hand.len(), 3),
            "Cabaretti Confluence" => assert_stats(&t, bear, 5, 5, &[Keyword::FirstStrike]),
            "Maestros Confluence" => {
                moved(&t, foe, Graveyard);
            }
            "Fiery Confluence" => {
                for p in g.alive() {
                    assert_eq!(
                        t.player(p).life,
                        g.player(p).life - if p == A { 0 } else { 6 }
                    );
                }
            }
            "Brokers Confluence" => assert!(!t.battlefield.contains(&foe)),
            "Verdant Confluence" => assert_eq!(plus(&t, bear), 6),
            "Obscura Confluence" => assert_stats(&t, bear, 1, 1, &[]),
            "Riveteers Confluence" | "Wretched Confluence" => {
                assert_eq!(t.player(A).hand.len(), 3);
                assert_eq!(t.player(A).life, 37);
            }
            _ => unreachable!(),
        }
        if seen.len() == 10 {
            return;
        }
    }
    panic!("incomplete Confluence pool {seen:?}");
}

fn gear(g: &Game, index: u8) -> ObjectId {
    let found: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.contraption_sprocket(id) == Some(index))
        .collect();
    assert_eq!(found.len(), 1, "sprocket {index}");
    let id = found[0];
    assert!(subtype(g, id, "Contraption") && g.obj(id).controller == A);
    id
}

fn sprocket(g: &mut Game, index: usize) {
    advance(g, None, |g| {
        matches!(g.pending(), Decision::PickOptions { .. }) || quiet(g)
    });
    let Decision::PickOptions {
        player: A,
        purpose: Purpose::ChooseSprocket,
        min: 1,
        max: 1,
        options,
        ..
    } = g.pending()
    else {
        panic!("missing sprocket {index}")
    };
    assert_eq!(options, vec![Opt::Mode(0), Opt::Mode(1), Opt::Mode(2)]);
    act(
        g,
        Action::PickOptions {
            picks: vec![index - 1],
        },
    );
}

fn assemble(g: &mut Game, deck: usize) {
    let before = g.battlefield.len();
    start(g);
    sprocket(g, 1);
    assert_eq!(g.contraption_deck_len(A), deck - 1);
    assert_eq!(g.battlefield.len(), before + 1);
    let id = gear(g, 1);
    sprocket(g, 3);
    pass(g);
    assert_eq!(g.contraption_deck_len(A), deck - 2);
    assert_eq!(g.battlefield.len(), before + 2);
    assert_eq!(gear(g, 1), id);
    assert_ne!(gear(g, 3), id);
    assert_eq!(g.crank_counter(A), 0);
    advance(g, None, |t| {
        matches!(
            t.pending(),
            Decision::PickCards {
                purpose: Purpose::CrankContraptions,
                ..
            }
        )
    });
    assert_eq!(g.crank_counter(A), 1);
    assert_eq!(g.step, Step::Upkeep);
    let Decision::PickCards {
        player: A,
        min: 0,
        max: 1,
        options,
        ..
    } = g.pending()
    else {
        panic!("wrong crank options")
    };
    assert_eq!(options, vec![id]);
}

pub(super) fn contraptions(g: Game, db: &mut mtg_engine::CardDb) {
    let cards: std::collections::BTreeMap<String, String> =
        serde_json::from_str(include_str!("../contraptions211.json")).unwrap();
    assert_eq!(cards.len(), 15);
    let mut normal = g.clone();
    assemble(&mut normal, 15);
    let f = &normal.obj(gear(&normal, 1)).card.name;
    let s = &normal.obj(gear(&normal, 3)).card.name;
    // With no registered auxiliary deck the engine deals 15 different
    // Contraptions from the *whole* catalog. The original 15 fixtures below
    // are only the deterministic crank cases, not the full draw pool.
    let available: BTreeSet<_> = mtgb_sa::variant_printings().iter()
        .filter(|(key, _)| mtgb_sa::variants::MATERIALS
            .label(key, mtgb_sa::variants::Kind::Contraption).is_ok())
        .map(|(_, p)| p.name).collect();
    assert_eq!(available.len(), 45);
    assert!(cards.keys().all(|n| available.contains(n.as_str())));
    assert_ne!(f, s);
    assert!(available.contains(f.as_str()) && available.contains(s.as_str()));
    act(&mut normal, Action::PickCards { cards: vec![] });
    assert!(quiet(&normal));
    for name in cards.keys() {
        let mut t = g.clone();
        // A deterministic three-card deck isolates one effect, while exercising
        // the engine's normal assembly, sprocket and upkeep decision path.
        t.set_contraption_deck(A, vec![db.get(name).unwrap(); 3]);
        assemble(&mut t, 3);
        let id = gear(&t, 1);
        assert_eq!(t.obj(id).card.name, *name);
        let bear = find(&t, A, "Runeclaw Bear");
        let bot = find(&t, A, "Memnite");
        let other = find(&t, B, "Memnite");
        let corpse = t.player(A).graveyard[0];
        let hand = t.player(B).hand.len();
        let lib = t.player(B).library.len();
        let grave = t.player(B).graveyard.len();
        act(&mut t, Action::PickCards { cards: vec![id] });
        let focus = match name.as_str() {
            "Division Table" | "Hypnotic Swirly Disc" | "Insufferable Syphon" => Player(B),
            "Sundering Fork" => Object(other),
            "Refibrillator" => Object(corpse),
            "Genetic Recombinator" => {
                advance(&mut t, None, |g| {
                    matches!(g.pending(), Decision::PickTargets { .. }) || quiet(g)
                });
                assert!(matches!(
                    t.pending(),
                    Decision::PickTargets { min: 0, max: 2, .. }
                ));
                act(
                    &mut t,
                    Action::PickTargets {
                        targets: vec![Object(bear), Object(bot)],
                    },
                );
                Object(bear)
            }
            "Widget Contraption" => {
                sprocket(&mut t, 2);
                Object(bear)
            }
            _ => Object(bear),
        };
        advance(&mut t, Some(focus), quiet);
        match name.as_str() {
            "Accessories to Murder" => assert_stats(&t, bear, 4, 2, &[]),
            "Arms Depot" => assert_eq!(plus(&t, bear), 2),
            "Buzz Buggy" => assert_stats(&t, bear, 4, 2, &[Keyword::Trample]),
            "Division Table" => assert_eq!(t.player(B).life, 38),
            "Genetic Recombinator" => {
                assert_stats(&t, bear, 4, 4, &[]);
                assert_stats(&t, bot, 3, 3, &[]);
            }
            "Goblin Slingshot" => {
                assert_stats(&t, bear, 4, 2, &[Keyword::Trample]);
                assert_stats(&t, bot, 3, 1, &[Keyword::Trample]);
                assert_eq!(pt(&t, other), (1, 1));
            }
            "Hypnotic Swirly Disc" => {
                assert_eq!(t.player(B).library.len() + 2, lib);
                assert_eq!(t.player(B).graveyard.len(), grave + 2);
            }
            "Inflation Station" => assert_stats(&t, bear, 5, 5, &[]),
            "Insufferable Syphon" => {
                assert_eq!(t.player(B).hand.len() + 1, hand);
                assert_eq!(t.player(B).graveyard.len(), grave + 1);
            }
            "Mandatory Friendship Shackles" => assert_stats(&t, bear, 1, 1, &[]),
            "Quick-Stick Lick Trick" => assert_stats(&t, bear, 3, 3, &[Keyword::Lifelink]),
            "Refibrillator" => {
                moved(&t, corpse, Hand);
            }
            "Sundering Fork" => {
                moved(&t, other, Graveyard);
            }
            "Turbo-Thwacking Auto-Hammer" => assert!(kw(&t, bear, Keyword::DoubleStrike)),
            "Widget Contraption" => {
                assert_eq!(t.contraption_deck_len(A), 0);
                assert_ne!(gear(&t, 2), id);
            }
            _ => panic!("missing crank assertion for {name}"),
        }
        next(&mut t);
        assert_eq!(
            pt(&t, bear),
            if name == "Arms Depot" { (4, 4) } else { (2, 2) },
            "{name}"
        );
        for k in [Keyword::DoubleStrike, Keyword::Lifelink, Keyword::Trample] {
            assert!(!kw(&t, bear, k), "{name}");
        }
    }
}

fn shoot(g: &mut Game, card: ObjectId, mut choices: Choices, cost: usize, zone: Zone) -> ObjectId {
    let before = paid(g);
    let life = g.player(B).life;
    let goblins = tokens(g, A).len();
    let kick = choices.kicked;
    choices.targets = vec![vec![Player(B)]];
    act(g, Action::Cast { card, choices });
    let spell = moved(g, card, Stack);
    pass(g);
    assert_eq!(paid(g), before + cost);
    assert_eq!(g.player(B).life, life - 2);
    let made = tokens(g, A);
    assert_eq!(made.len(), goblins + usize::from(kick));
    if kick {
        let id = *made.last().unwrap();
        assert!(subtype(g, id, "Goblin"));
        assert_stats(g, id, 1, 1, &[]);
    }
    moved(g, spell, zone)
}

pub(super) fn blast(mut g: Game, db: &mut mtg_engine::CardDb) {
    let src = g.player(A).hand[0];
    setup(&mut g, db, "Mountain", A, 5);
    let mut normal = g.clone();
    let grave = shoot(&mut normal, src, Choices::default(), 3, Graveyard);
    shoot(
        &mut normal,
        grave,
        Choices {
            kicked: true,
            flashback: true,
            ..Default::default()
        },
        7,
        Exile,
    );
    let mut buy = g.clone();
    shoot(
        &mut buy,
        src,
        Choices {
            kicked: true,
            optional_costs: vec![0],
            ..Default::default()
        },
        11,
        Hand,
    );
    let mut kick = g.clone();
    shoot(
        &mut kick,
        src,
        Choices {
            kicked: true,
            ..Default::default()
        },
        6,
        Graveyard,
    );
    let top = *g.player(A).library.last().unwrap();
    let cycle = g
        .legal_actions_of_card(A, src)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .expect("cycling");
    act(&mut g, cycle);
    advance(&mut g, None, |t| t.cast_window().is_some() || quiet(t));
    let window = g.cast_window().expect("cycling must offer madness");
    assert_eq!(window.alt, AltCast::Madness);
    let exiled = window.card;
    assert_eq!(paid(&g), 2);
    let mut decline = g.clone();
    act(&mut decline, Action::Pass);
    pass(&mut decline);
    moved(&decline, exiled, Graveyard);
    moved(&decline, top, Hand);
    assert!(tokens(&decline, A).is_empty());
    assert_eq!(decline.player(B).life, 40);
    shoot(
        &mut g,
        exiled,
        Choices {
            alt: Some(AltCast::Madness),
            kicked: true,
            ..Default::default()
        },
        4,
        Graveyard,
    );
    moved(&g, top, Hand);
}
