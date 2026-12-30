//! Search, draw, discard, counter and zone-change regressions.
use crate::practice;
use mtg_engine::{Action, Decision, Game, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

pub(super) fn pick(
    g: &Game,
    row: &Value,
    m: &practice::Menu,
    sel: &practice::Selection,
) -> Option<usize> {
    use practice::Answer;
    let n = row["name"].as_str()?;
    if sel.variable.is_some() && sel.aiming.is_none() {
        return m.choices.iter().position(|c| c.label == "3");
    }
    if m.kind == "InputSelectTargets" {
        if self_draw(n) {
            return m.choices.iter().position(|c| c.key == "player:1");
        }
        // Exercise the whole target group, including spells whose minimum is zero.
        let own = matches!(
            n,
            "Reinforcements"
                | "Macabre Waltz"
                | "Restock"
                | "Pull from the Grave"
                | "Serene Remembrance"
                | "Urborg Uprising"
        );
        if let Some(i) = m.choices.iter().position(|c| match c.answer {
            Answer::PickNewTarget(t) if !sel.new_targets.contains(&t) => match t {
                Target::Object(id) => (g.obj(id).controller == A) == own,
                Target::Player(_) => true,
            },
            _ => false,
        }) {
            return Some(i);
        }
    }
    match g.pending() {
        Decision::PickCards { max, .. } if sel.cards.len() < max => m
            .choices
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c.answer {
                Answer::Toggle(id) if !sel.cards.contains(&id) => {
                    Some((g.obj(id).card.name != C, i))
                }
                _ => None,
            })
            .min()
            .map(|(_, i)| i),
        Decision::Arrange {
            purpose: Purpose::Scry | Purpose::Surveil,
            ..
        } => m.choices.iter().position(
            |c| matches!(c.answer, Answer::Arrange(id, 1) if !sel.piles[1].contains(&id)),
        ),
        _ => None,
    }
}

fn self_draw(n: &str) -> bool {
    matches!(
        n,
        "Blue Sun's Zenith" | "Damnable Pact" | "Monumental Corruption"
    )
}

pub(super) fn prepare(g: &mut Game, row: &Value) {
    match row["setup"].as_str().unwrap() {
        "counter" => {
            let card = g.player(B).hand[0];
            g.submit(B, Action::cast(card, vec![])).unwrap();
            g.submit(B, Action::Pass).unwrap();
            assert_eq!(g.stack.len(), 1);
        }
        "postcombat" | "attack" => {
            for _ in 0..20 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                let p = g.pending().player().unwrap();
                g.submit(p, Action::Pass).unwrap();
            }
            let attackers = g
                .attack_candidates()
                .into_iter()
                .map(|id| (id, Target::Player(B)))
                .collect::<Vec<_>>();
            assert_eq!(attackers.len(), 2);
            g.submit(A, Action::DeclareAttackers { attackers }).unwrap();
            if row["setup"] == "postcombat" {
                for _ in 0..20 {
                    if g.step == Step::Main2 {
                        break;
                    }
                    let (p, act) = mtg_engine::scenario::default_answer(g).unwrap();
                    g.submit(p, act).unwrap();
                }
                assert_eq!(g.step, Step::Main2);
                assert_eq!(g.player(B).life, 27);
            }
        }
        "main" => (),
        _ => panic!("unknown fixture"),
    }
    assert!(matches!(g.pending(), Decision::Priority { player: A }));
}

use mtg_engine::{decision::Purpose, ObjectId};
const C: &str = "Storm Crow";
const F: &str = "Fugitive Wizard";
const R: &str = "Runeclaw Bear";

fn settle(g: &mut Game, ai: bool) {
    for _ in 0..64 {
        let pending = g.pending();
        if g.stack.is_empty() && matches!(pending, Decision::Priority { .. }) {
            return;
        }
        let p = pending.player().unwrap();
        let act = match pending {
            Decision::Priority { .. } => Action::Pass,
            _ if ai => practice::bot(&g, p),
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.sort_by_key(|&id| g.obj(id).card.name != C);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::Arrange {
                purpose: purpose @ (Purpose::Scry | Purpose::Surveil),
                cards,
                ..
            } => crate::arrange::answer(purpose, [vec![], cards]),
            _ => practice::bot(&g, p),
        };
        g.submit(p, act).unwrap();
    }
    panic!("did not resolve")
}
pub(super) fn check(mut g: Game, row: &Value) {
    let n = row["name"].as_str().unwrap();
    match n {
        "Selective Memory" => optional_exile(g.clone()),
        "First Family" => family_colors(row),
        _ => (),
    }
    let src = g.player(A).hand[0];
    assert_eq!(g.obj(src).card.name, n);
    // Replay the real bot decision and follow-up selections independently.
    let mut auto = g.clone();
    let ai = practice::bot(&auto, A);
    assert!(
        matches!(ai,Action::Cast{card,..}if card==src),
        "AI failed to cast {n}: {ai:?}"
    );
    auto.submit(A, ai).expect("AI submission");
    settle(&mut auto, true);

    let player = if self_draw(n) { A } else { B };
    let cast = g
        .legal_actions_of_card(A, src)
        .into_iter()
        .filter(|a| matches!(a,Action::Cast{card,..}if *card==src))
        .max_by_key(|act| {
            let Action::Cast { choices, .. } = act else {
                unreachable!()
            };
            (
                choices.x,
                choices
                    .targets
                    .iter()
                    .flatten()
                    .map(|t| match *t {
                        Target::Object(id) if g.obj(id).controller == B => 3,
                        Target::Player(p) if p == player => 3,
                        _ => 1,
                    })
                    .sum::<i32>(),
            )
        })
        .expect("cannot cast");
    let mut poor = g.clone();
    for id in poor.battlefield.clone() {
        if poor.obj(id).controller == A
            && poor.obj(id).def.types.has(mtg_engine::card::CardType::Land)
        {
            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
        }
    }
    if n == "Noxious Revival" {
        let for_life = poor
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Cast {choices,..} if choices.phyrexian_life == 1))
            .expect("phyrexian life payment");
        poor.submit(A, for_life).unwrap();
        assert_eq!(poor.player(A).life, 28);
        settle(&mut poor, false);
        assert_eq!(
            poor.obj(*poor.player(A).library.last().unwrap()).card.name,
            F
        );
    } else {
        assert!(poor.submit(A, cast.clone()).is_err(), "no mana");
    }
    if row["setup"] == "counter" {
        let bad = Action::cast(src, vec![Target::Player(B)]);
        assert!(
            g.clone().submit(A, bad).is_err(),
            "player cannot be countered"
        );
    }
    let was = g.stack.len();
    g.submit(A, cast).unwrap();
    assert_eq!(g.stack.len(), was + 1);
    if matches!(n, "Tendrils of Despair" | "Fanatical Offering") {
        assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, C);
    }
    settle(&mut g, false);
    let a = g.player(A);
    let b = g.player(B);
    let has = |zone: &[ObjectId], title: &str| zone.iter().any(|&id| g.obj(id).card.name == title);
    let count = |zone: &[ObjectId], title: &str| {
        zone.iter()
            .filter(|&&id| g.obj(id).card.name == title)
            .count()
    };
    let top = |p: PlayerId, idx: usize| {
        g.obj(*g.player(p).library.iter().rev().nth(idx).unwrap())
            .card
            .name
            .as_str()
    };
    let field = |p: PlayerId, title: &str| {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == title)
            .unwrap_or_else(|| panic!("missing permanent {title}"))
    };
    let land = |p: PlayerId, title: &str, amount: usize, tapped: bool| {
        assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller == p
                    && g.obj(id).card.name == title
                    && g.obj(id).tapped == tapped)
                .count(),
            amount
        )
    };
    let token = |title: &str| {
        *g.battlefield
            .iter()
            .find(|&&id| {
                g.obj(id).controller == A
                    && g.obj(id).token
                    && title
                        .split_whitespace()
                        .all(|s| g.characteristics(id).types.has_subtype(s))
            })
            .unwrap_or_else(|| panic!("missing token {title}"))
    };
    let (h, l, d, e, hb, lb, db, eb) = (
        a.hand.len(),
        a.library.len(),
        a.graveyard.len(),
        a.exile.len(),
        b.hand.len(),
        b.library.len(),
        b.graveyard.len(),
        b.exile.len(),
    );
    if row["setup"] == "counter" {
        assert!(
            has(&b.graveyard, R)
                && !g
                    .battlefield
                    .iter()
                    .any(|&id| g.obj(id).controller == B && g.obj(id).card.name == R)
        );
    }
    match n {
        "How to Keep an Izzet Mage Busy" => assert!(has(&a.hand, n)),
        "Restock" | "Treasured Find" | "Flood of Recollection" => assert!(has(&a.exile, n)),
        "Beacon of Unrest" | "Blue Sun's Zenith" | "Serene Remembrance" => {
            assert!(has(&a.library, n))
        }
        _ => assert!(has(&a.graveyard, n)),
    }
    match n {
        "Enlightened Tutor" => {
            assert_eq!(top(A, 0), "Bone Saw");
        }
        "Mystical Tutor" => {
            assert_eq!(top(A, 0), "Shock");
        }
        "Buried Alive" => {
            assert_eq!((count(&a.graveyard, C), l), (3, 10));
        }
        "Entomb" => {
            assert!(has(&a.graveyard, C) && l == 10);
        }
        "Mulch" => {
            assert!(
                h == 2
                    && has(&a.hand, "Island")
                    && has(&a.hand, "Forest")
                    && has(&a.graveyard, C)
                    && has(&a.graveyard, "Holy Day")
            );
        }
        "Exhume" => {
            field(A, F);
            field(B, C);
            assert_eq!((d, db), (1, 0));
        }
        "Show and Tell" => {
            field(A, "Rumbling Baloth");
            field(B, R);
            assert_eq!((h, hb), (0, 0));
        }
        "Worldly Tutor" | "Sylvan Tutor" => {
            assert_eq!(top(A, 0), C);
        }
        "Traverse the Outlands" | "Celebrate the Harvest" | "Harvest Season" => {
            land(A, "Island", 2, true);
            assert_eq!(l, 12);
        }
        "Beseech the Queen" => {
            assert!(has(&a.hand, C) && l == 10);
        }
        "Diabolic Vision" => {
            assert!(has(&a.hand, C) && l == 13);
            assert_eq!(top(A, 4), "Mountain");
        }
        "Loyal Tutor" => {
            assert_eq!(top(A, 0), "Jace, Memory Adept");
        }
        "Keep Watch" => {
            assert_eq!((h, l), (2, 12));
        }
        "Beast Hunt" => {
            assert!(
                has(&a.hand, C)
                    && h == 1
                    && has(&a.graveyard, "Holy Day")
                    && has(&a.graveyard, "Island")
            );
        }
        "Boundless Realms" => {
            land(A, "Island", 7, true);
            assert_eq!(l, 7);
        }
        "Dredge the Mire" => {
            assert_eq!(g.obj(field(A, C)).owner, B);
            assert_eq!(db, 0);
        }
        "Incoming!" => {
            field(A, C);
            field(B, R);
            assert_eq!((l, lb), (8, 8));
        }
        "Worldly Counsel" | "Seismic Sense" => {
            assert_eq!((h, l), (1, 13));
        }
        "Congregation at Dawn" => {
            for k in 0..3 {
                assert_eq!(top(A, k), C)
            }
        }
        "Diabolic Revelation" => {
            assert_eq!((h, l, count(&a.hand, C)), (3, 10, 3));
        }
        "Enshrined Memories" => {
            assert!(has(&a.hand, C));
            assert_eq!((top(A, 0), h, l), ("Forest", 1, 13));
        }
        "How to Keep an Izzet Mage Busy" => {
            assert_eq!((h, d), (1, 0));
        }
        "Lair Delve" => {
            assert!(has(&a.hand, C) && has(&a.hand, "Island"));
            assert_eq!((h, l), (2, 12));
        }
        "Machinate" => {
            assert!(has(&a.hand, C));
            assert_eq!((top(A, 0), top(A, 12)), ("Holy Day", "Island"));
        }
        "Mana Severance" => {
            assert_eq!((l, count(&a.exile, "Island")), (10, 3));
        }
        "Selective Memory" => {
            assert_eq!((l, count(&a.exile, C)), (10, 3));
        }
        "Cartographer's Survey" => {
            land(A, "Island", 1, true);
            land(A, "Forest", 5, true);
            assert_eq!((l, top(A, 0)), (12, "Swamp"));
        }
        "New Frontiers" => {
            for p in [A, B] {
                land(p, if p == A { "Island" } else { "Forest" }, 3, true)
            }
            assert_eq!((l, lb), (11, 11));
        }
        "In the Presence of Ages" => {
            assert!(
                has(&a.hand, C)
                    && (has(&a.hand, "Island") || has(&a.hand, "Forest"))
                    && has(&a.graveyard, "Holy Day")
            );
            assert_eq!((h, l, d), (2, 10, 3));
        }
        "Bribery" => {
            assert_eq!(g.obj(field(A, C)).owner, B);
            assert_eq!(lb, 13);
        }
        "Noxious Revival" => {
            assert_eq!((top(A, 0), d), (F, 1));
        }
        "Agonizing Memories" => {
            assert_eq!((hb, lb), (0, 16));
            for c in [C, F] {
                assert!([top(B, 0), top(B, 1)].contains(&c))
            }
        }
        "Reinforcements" => {
            assert_eq!((d, l), (1, 17));
            for c in [C, F, R] {
                assert!([top(A, 0), top(A, 1), top(A, 2)].contains(&c))
            }
        }
        "Scheming Symmetry" => {
            assert_eq!((top(A, 0), top(B, 0)), (C, C));
        }
        "Stunted Growth" => {
            assert_eq!((hb, lb), (0, 17));
            for c in [C, F, R] {
                assert!([top(B, 0), top(B, 1), top(B, 2)].contains(&c))
            }
        }
        "Unexpectedly Absent" => {
            assert_eq!((top(B, 3), lb), (R, 15));
        }
        "Acquire" => {
            assert_eq!(g.obj(field(A, "Bone Saw")).owner, B);
            assert_eq!(lb, 13);
        }
        "Decompose" => {
            assert_eq!((db, eb), (0, 3));
        }
        "Deglamer" | "Unravel the Aether" => {
            assert!(has(&b.library, "Bone Saw") && lb == 15 && !has(&g.battlefield, "Bone Saw"));
        }
        "Denying Wind" => {
            assert_eq!((lb, eb), (7, 7));
        }
        "Mire's Toll" => {
            assert!(has(&b.graveyard, C) && hb == 0);
        }
        "Misinformation" => {
            assert_eq!((db, lb), (0, 17));
            for c in [C, "Bone Saw", "Holy Day"] {
                assert!([top(B, 0), top(B, 1), top(B, 2)].contains(&c))
            }
        }
        "Night Terrors" => {
            assert!(has(&b.exile, C) && hb == 0);
        }
        "Painful Memories" => {
            assert_eq!((hb, top(B, 0)), (0, C));
        }
        "Plow Under" => {
            for c in ["Island", "Mountain"] {
                assert!([top(B, 0), top(B, 1)].contains(&c))
            }
            assert_eq!(lb, 16);
        }
        "Pull from Eternity" => {
            assert!(has(&b.graveyard, C) && eb == 0);
        }
        "Extortion" | "Tendrils of Despair" => {
            assert_eq!((hb, db), (0, 2));
        }
        "Nightmare Incursion" => {
            assert_eq!((lb, eb), (13, 1));
        }
        "Rebuking Ceremony" => {
            assert_eq!((top(B, 0), top(B, 1)), ("Bone Saw", "Bone Saw"));
        }
        "Brainstorm" => {
            assert_eq!((l, h, top(A, 2)), (13, 1, "Mountain"));
            assert!([top(A, 0), top(A, 1)].contains(&C));
        }
        "Vampiric Tutor" | "Imperial Seal" | "Cruel Tutor" => {
            assert_eq!((top(A, 0), a.life), (C, 28));
        }
        "Pull from Tomorrow" => {
            assert_eq!((h, l, d), (2, 11, 2));
        }
        "Grim Tutor" => {
            assert!(has(&a.hand, C));
            assert_eq!((a.life, l), (27, 10));
        }
        "Deduce" => {
            token("Clue");
            assert_eq!((h, l), (1, 13));
        }
        "Many Partings" => {
            token("Food");
            assert!(has(&a.hand, "Island"));
        }
        "Perilous Research" => {
            assert!(has(&a.graveyard, C));
            assert_eq!((h, l), (2, 12));
        }
        "Amass the Components" => {
            assert_eq!((h, l, top(A, 11)), (2, 12, C));
        }
        "Attune with Aether" => {
            assert!(has(&a.hand, "Island"));
            assert_eq!(
                g.player_counter(A, &mtg_engine::card::CounterKind::Named("ENERGY".into())),
                2
            );
        }
        "Bitter Revelation" => {
            assert_eq!((h, l, d, a.life), (2, 10, 3, 28));
        }
        "Brainsurge" => {
            assert_eq!((h, l, top(A, 2)), (2, 12, "Swamp"));
            assert!([top(A, 0), top(A, 1)].contains(&C));
        }
        "Dark Bargain" | "Shadow Prophecy" => {
            assert_eq!((h, l, d, a.life), (2, 11, 2, 28));
        }
        "Nissa's Renewal" => {
            land(A, "Island", 3, true);
            assert_eq!((a.life, l), (37, 10));
        }
        "See Beyond" => {
            assert_eq!((h, l), (1, 13));
            assert!(has(&a.library, C));
        }
        "Behold the Beyond" => {
            assert!(has(&a.graveyard, "Rumbling Baloth"));
            assert_eq!((h, l), (3, 11));
        }
        "Blood Price" => {
            assert_eq!((h, l, d, a.life, top(A, 0)), (2, 12, 1, 28, "Bone Saw"));
        }
        "Brilliant Spectrum" => {
            assert_eq!((h, l, d), (2, 10, 3));
        }
        "Environmental Sciences" => {
            assert!(has(&a.hand, "Island"));
            assert_eq!(a.life, 32);
        }
        "First Family" => {
            assert_eq!((h, l, a.life), (2, 12, 32));
        }
        "Flow of Knowledge" => {
            assert_eq!((h, l, d), (3, 9, 3));
        }
        "Growth Spasm" => {
            land(A, "Island", 1, true);
            let id = token("Eldrazi Spawn");
            assert_eq!(
                (g.card_view(id).power, g.card_view(id).toughness),
                (Some(0), Some(1))
            );
        }
        "Manipulate Fate" => {
            assert_eq!((h, l, e), (1, 10, 3));
        }
        "Commune with Evil" => {
            assert!(has(&a.hand, C));
            assert_eq!((h, l, d, a.life), (1, 10, 4, 33));
        }
        "Fanatical Offering" => {
            token("Map");
            assert_eq!((h, l), (2, 12));
        }
        "They Went This Way" => {
            land(A, "Island", 1, true);
            token("Clue");
        }
        "Growth Spiral" => {
            land(A, "Island", 1, false);
            assert_eq!((h, l), (0, 13));
        }
        "Eureka Moment" => {
            land(A, "Island", 1, false);
            assert_eq!((h, l), (1, 12));
        }
        "Basic Conjuration" => {
            assert!(has(&a.hand, C));
            assert_eq!((a.life, top(A, 0)), (33, "Swamp"));
        }
        "Lessons from Life" => {
            land(A, "Island", 2, true);
            assert_eq!((h, l), (2, 11));
        }
        "Slimefoot's Survey" => {
            land(A, "Island", 2, true);
            assert_eq!(l, 12);
        }
        "Beacon of Unrest" => {
            field(A, F);
            assert_eq!((l, d), (15, 0));
        }
        "Macabre Waltz" => {
            assert_eq!((h, d), (1, 2));
            assert!(has(&a.hand, F) && has(&a.graveyard, C));
        }
        "Blue Sun's Zenith" => {
            assert_eq!((h, l), (3, 12));
        }
        "Pulse of Murasa" => {
            assert!(has(&a.hand, F));
            assert_eq!(a.life, 36);
        }
        "Absorb" => {
            assert_eq!(a.life, 33);
        }
        "Damnable Pact" => {
            assert_eq!((h, l, a.life), (3, 11, 27));
        }
        "Recover" => {
            assert!(has(&a.hand, F));
            assert_eq!((h, l), (2, 13));
        }
        "Urborg Uprising" => {
            assert!(has(&a.hand, F) && has(&a.hand, C));
            assert_eq!((h, l), (3, 13));
        }
        "Dissolve" => {
            assert_eq!((top(A, 0), top(A, 13)), ("Forest", C));
        }
        "Late to Dinner" => {
            token("Food");
            field(A, F);
        }
        "Recoil" => {
            assert!(has(&b.graveyard, R) && hb == 0 && !has(&g.battlefield, R));
        }
        "Sinister Sabotage" => {
            assert!(has(&a.graveyard, C));
            assert_eq!(l, 13);
        }
        "Cremate" => {
            assert!(has(&b.exile, C));
            assert_eq!((h, l), (1, 13));
        }
        "Restock" => {
            assert!(has(&a.hand, F) && has(&a.hand, C));
            assert_eq!(d, 0);
        }
        "Thought Collapse" | "Didn't Say Please" => {
            assert_eq!((lb, db), (11, 4));
        }
        "Thought Erasure" => {
            assert!(has(&b.graveyard, C) && has(&a.graveyard, C));
            assert_eq!((l, hb), (13, 0));
        }
        "Treasured Find" => {
            assert!(has(&a.hand, F) && d == 0);
        }
        "Undermine" => {
            assert_eq!(b.life, 27);
        }
        "Bargain" => {
            assert_eq!((hb, lb, a.life), (1, 13, 37));
        }
        "Bond of Revival" => {
            assert!(g
                .card_view(field(A, F))
                .keywords
                .contains(&mtg_engine::card::Keyword::Haste));
        }
        "Flood of Recollection" => {
            assert!(has(&a.hand, "Holy Day") && d == 0);
        }
        "Go Blank" => {
            assert_eq!((hb, db, eb), (0, 0, 3));
        }
        "Gone Missing" => {
            token("Clue");
            assert_eq!(top(B, 0), R);
        }
        "Ionize" | "Deny the Witch" => {
            assert_eq!(b.life, 28);
        }
        "Monumental Corruption" => {
            assert_eq!((h, l, a.life), (2, 12, 28));
        }
        "No Way Out" | "Vile Rebirth" => {
            let id = token("Zombie");
            assert_eq!(
                (g.card_view(id).power, g.card_view(id).toughness),
                (Some(2), Some(2))
            );
            if n == "No Way Out" {
                assert!(g
                    .card_view(id)
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Decayed));
                assert_eq!((hb, db), (0, 2))
            } else {
                assert!(has(&b.exile, C))
            };
        }
        "Revive the Shire" => {
            token("Food");
            assert!(has(&a.hand, F));
        }
        "Unauthorized Exit" | "Banishing Betrayal" | "Unexplained Disappearance" => {
            assert!(has(&b.hand, R) && has(&a.graveyard, C));
            assert_eq!(l, 13);
        }
        "Brainbite" => {
            assert!(has(&b.graveyard, C));
            assert_eq!((h, l), (1, 13));
        }
        "Countermand" => {
            assert_eq!((lb, db), (10, 5));
        }
        "Exploding Borders" => {
            land(A, "Island", 1, true);
            assert_eq!(b.life, 25);
        }
        "Fall of the Gavel" => {
            assert_eq!(a.life, 35);
        }
        "Gix's Caress" => {
            assert!(g.obj(token("Powerstone")).tapped && has(&b.graveyard, C));
        }
        "Harsh Scrutiny" => {
            assert!(has(&b.graveyard, C));
            assert_eq!((top(A, 0), top(A, 13)), ("Forest", C));
        }
        "Master the Way" => {
            assert_eq!((h, l, b.life), (1, 13, 29));
        }
        "Memory Drain" => {
            assert_eq!(top(A, 0), "Island");
            assert!([top(A, 12), top(A, 13)].contains(&C));
        }
        "Mourner's Surprise" => {
            assert!(has(&a.hand, F));
            let id = token("Mercenary");
            assert_eq!(
                (g.card_view(id).power, g.card_view(id).toughness),
                (Some(1), Some(1))
            );
        }
        "Ooze Spill" => {
            token("Mutagen");
        }
        "Proctor's Gaze" => {
            assert!(has(&b.hand, R));
            land(A, "Island", 2, true);
        }
        "Psychic Strike" => {
            assert_eq!((lb, db), (12, 3));
        }
        "Pull from the Grave" => {
            assert!(has(&a.hand, F) && has(&a.hand, C));
            assert_eq!(a.life, 32);
        }
        "Sea God's Revenge" => {
            assert_eq!((hb, top(A, 0), top(A, 13)), (3, "Forest", C));
        }
        "Serene Remembrance" => {
            assert_eq!((d, l), (0, 18));
            for c in [R, C, F] {
                assert!(has(&a.library, c))
            }
        }
        "Shadowfeed" => {
            assert!(has(&b.exile, C));
            assert_eq!(a.life, 33);
        }
        _ => panic!("unknown spell {n}"),
    }
}

// Repeat each optional search from the same position, including declining it.
fn optional_exile(mut game: Game) {
    let card = game.player(A).hand[0];
    game.submit(A, Action::cast(card, vec![])).unwrap();
    for _ in 0..8 {
        if let Decision::PickCards {
            options, min, max, ..
        } = game.pending()
        {
            assert_eq!((min, max, options.len()), (0, 3, 3));
            assert!(options.iter().all(|&id| game.obj(id).card.name == C));
            let land = *game
                .player(A)
                .library
                .iter()
                .find(|&&id| game.obj(id).card.name == "Forest")
                .unwrap();
            assert!(game
                .clone()
                .submit(A, Action::PickCards { cards: vec![land] })
                .is_err());
            for k in 0..=3 {
                let mut run = game.clone();
                let cards = options[..k].to_vec();
                run.submit(
                    A,
                    Action::PickCards {
                        cards: cards.clone(),
                    },
                )
                .unwrap();
                settle(&mut run, false);
                let a = run.player(A);
                assert_eq!((a.library.len(), a.exile.len()), (13 - k, k));
                // Zone changes give exiled objects new IDs.
                assert!(a.exile.iter().all(|&id| run.obj(id).card.name == C));
                assert_eq!(
                    a.library.iter().filter(|&&id| run.obj(id).card.name == C).count(),
                    3 - k
                );
                assert!(a
                    .graveyard
                    .iter()
                    .any(|&id| run.obj(id).card.name == "Selective Memory"));
            }
            return;
        }
        let player = game.pending().player().unwrap();
        game.submit(player, Action::Pass).unwrap();
    }
    panic!("expected optional library search");
}

// White permanent, overlapping blue permanent, own black spell already in the
// graveyard, and an opponent's red instant. Only our black expires next turn.
fn family_colors(row: &Value) {
    let mut fixture = row["fixture"].clone();
    let players = &mut fixture["players"];
    players[0]["hand"] = serde_json::json!(["First Family", "Dark Ritual"]);
    players[0]["battlefield"] = serde_json::json!([
        "Swamp",
        "Forest",
        "Forest",
        "Forest",
        "Island",
        "Savannah Lions",
        C
    ]);
    players[1]["hand"] = serde_json::json!(["Lightning Bolt"]);
    players[1]["battlefield"] = serde_json::json!(["Mountain"]);
    let mut db = practice::catalog_db(&[]);
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap()).unwrap();
    let ritual = g.player(A).hand[1];
    g.submit(A, Action::cast(ritual, vec![])).unwrap();
    settle(&mut g, false);
    assert_eq!(g.player(A).graveyard.len(), 1);
    g.submit(A, Action::Pass).unwrap();
    let bolt = g.player(B).hand[0];
    g.submit(B, Action::cast(bolt, vec![Target::Player(A)]))
        .unwrap();
    settle(&mut g, false);
    assert_eq!(g.player(A).life, 27);
    let resolve = |mut game: Game, amount: usize| {
        let card = game.player(A).hand[0];
        let before = game.player(A).life;
        game.submit(A, Action::cast(card, vec![])).unwrap();
        settle(&mut game, false);
        assert_eq!(game.player(A).hand.len(), amount);
        assert_eq!(game.player(A).life, before + amount as i32);
    };
    resolve(g.clone(), 4);
    for _ in 0..80 {
        if g.turn == 6 && matches!(g.pending(), Decision::Priority { player: A }) {
            resolve(g, 3);
            return;
        }
        let (who, act) = mtg_engine::scenario::default_answer(&g).unwrap();
        g.submit(who, act).unwrap();
    }
    panic!("expected priority on the next turn");
}
