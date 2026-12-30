//! Supplemental activation cases. Each branch uses its own legal source,
//! records payments before resolution, and checks the resulting objects.
use super::*;
#[path = "active209.rs"]
pub(super) mod follow;
#[path = "active210.rs"]
pub(super) mod next;
use mtg_engine::card::CardType;
fn resolve_mana(
    g: &Game,
    id: ObjectId,
    expected: &[&str],
    tap: bool,
    restricted: bool,
    check: impl Fn(&Game),
) {
    assert_eq!(g.player(A).pool.total(), 0);
    let mut observed = vec![];
    for action in g.legal_mana_actions(A, &|s| s == id) {
        let mut h = g.clone();
        go(&mut h, action.clone());
        settle(&mut h);
        if tap {
            assert!(!g.obj(id).tapped && h.obj(id).tapped);
            assert!(h.submit(A, action).is_err());
        }
        let pool = &h.player(A).pool;
        if restricted {
            assert_eq!(pool.free_counts(), [0; 6])
        } else {
            assert_eq!(pool.free_counts(), pool.counts())
        }
        observed.push(pool.counts());
        check(&h)
    }
    let mut wanted: Vec<_> = expected
        .iter()
        .map(|s| {
            let mut a = [0; 6];
            for c in s.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    wanted.sort();
    observed.sort();
    assert_eq!(observed, wanted);
}
fn turn(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |x| {
        x.turn > g.turn && x.step == Step::Main1 && quiet(x)
    });
    h
}
fn shuffled(g: &Game, h: &Game, p: PlayerId) {
    let mut before = g.player(p).library.clone();
    let mut after = h.player(p).library.clone();
    assert_ne!(before, after);
    before.sort();
    after.sort();
    assert_eq!(before, after);
}
fn protection(g: &Game, id: ObjectId) -> bool {
    g.card_view(id)
        .keywords
        .iter()
        .any(|k| matches!(k, Protection(_) | ProtectionFrom(..)))
}
fn equal_copy(g: &Game, h: &Game, id: ObjectId) -> ObjectId {
    let ids: Vec<_> = h
        .battlefield
        .iter()
        .copied()
        .filter(|c| {
            !g.battlefield.contains(c)
                && h.obj(*c).token
                && h.obj(*c).controller == A
                && h.obj(*c).card.name == g.obj(id).card.name
        })
        .collect();
    assert_eq!(ids.len(), 1);
    assert_eq!(pt(h, ids[0]), pt(h, id));
    ids[0]
}
fn castable(g: &Game, c: ObjectId) -> bool {
    g.legal_actions_of_card(A, c)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. }))
}
fn search(db: &mut mtg_engine::CardDb, n: &str, types: &[&str]) {
    let (mut g, id) = fixture(db, n, "hand", |f| {
        f["players"][0]["library"] =
            json!(["Island", "Plains", "Swamp", "Forest", "Mountain", "Memnite"])
    });
    let lib = g.player(A).library.clone();
    go(&mut g, Action::cast(id, vec![]));
    settle(&mut g);
    let results: Vec<_> = lib.iter().filter_map(|&o| g.obj(o).moved_to).collect();
    assert_eq!(results.len(), 1);
    assert_eq!(g.obj(results[0]).zone, Hand);
    assert!(types.contains(&g.obj(results[0]).card.name.as_str()));
    assert_eq!(g.player(A).library.len(), lib.len() - 1);
}

fn attack(g: &mut Game, c: ObjectId) {
    until(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(c, P(B))],
        },
    );
    settle(g);
}
fn block(g: &mut Game, c: ObjectId, b: ObjectId) {
    attack(g, c);
    until(g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    go(
        g,
        Action::DeclareBlockers {
            blocks: vec![(b, c)],
        },
    );
    settle(g);
}
fn cast(g: &mut Game, c: ObjectId, targets: Vec<mtg_engine::Target>) -> ObjectId {
    go(g, Action::cast(c, targets));
    let spell = g.stack.last().unwrap().source;
    settle(g);
    moved(g, spell, Battlefield)
}
fn hurt(g: &mut Game, t: mtg_engine::Target) {
    let shock = g
        .player(A)
        .hand
        .iter()
        .copied()
        .find(|&c| g.obj(c).card.name == "Shock")
        .unwrap();
    go(g, Action::cast(shock, vec![t]));
    settle(g);
}
fn make_two(g: &mut Game, db: &mut mtg_engine::CardDb) -> [ObjectId; 2] {
    ["Walking Corpse", "Memnite"].map(|name| {
        let c = g.create_card(A, db.get(name).unwrap(), Hand);
        g.refresh();
        cast(g, c, vec![])
    })
}
fn combat_harm(g: &Game, p: PlayerId) -> i32 {
    let mut h = g.clone();
    until(&mut h, |s| s.step == Step::Main2 && quiet(s));
    g.player(p).life - h.player(p).life
}
fn max_speed(g: &mut Game, db: &mut mtg_engine::CardDb) {
    let c = g.create_card(A, db.get("Loxodon Surveyor").unwrap(), Hand);
    g.refresh();
    cast(g, c, vec![]);
    assert_eq!(g.speed(A), 1);
    for n in 2..=4 {
        g.create_card(A, db.get("Shock").unwrap(), Hand);
        g.refresh();
        hurt(g, P(B));
        assert_eq!(g.speed(A), n);
        *g = turn(&turn(g));
    }
}
fn token(g: &mut Game, db: &mut mtg_engine::CardDb, s: &str) -> ObjectId {
    let t = g.create_card(A, db.token(s).unwrap(), Battlefield);
    std::sync::Arc::make_mut(&mut g.objects[t.0 as usize]).token = true;
    g.refresh();
    t
}
fn aura(db: &mut mtg_engine::CardDb, n: &str, host: &str) -> (Game, ObjectId, ObjectId) {
    let (mut g, c) = fixture(db, n, "hand", |_| {});
    let subject = field(&g, A, host);
    let id = cast(&mut g, c, vec![O(subject)]);
    assert_eq!(g.obj(id).attached_to, Some(subject));
    (g, id, subject)
}
fn other_attack(g: &mut Game, c: ObjectId) {
    *g = turn(g);
    until(g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(c, P(A))],
        },
    );
    settle(g);
    if g.pending().player() == Some(B) {
        go(g, Action::Pass);
    }
    assert_eq!(g.pending().player(), Some(A));
}
fn counter(db: &mut mtg_engine::CardDb, n: &str, zone: &str, index: usize, spell: &str) {
    let (mut g, id) = fixture(db, n, zone, |f| {
        f["players"][1]["hand"] = json!([spell]);
        f["players"][1]["battlefield"] =
            json!(["Island", "Swamp", "Forest", "Plains", "Mountain", "Swamp"]);
    });
    if n == "Glen Elendra Guardian" {
        seed(&mut g, id, "M1M1", 1);
    }
    g = turn(&g);
    let card = g.player(B).hand[0];
    let targets = if spell == "Shock" {
        vec![O(id)]
    } else {
        vec![]
    };
    go(&mut g, Action::cast(card, targets));
    if g.pending().player() == Some(B) {
        go(&mut g, Action::Pass);
    }
    let source = g.stack.last().unwrap().source;
    let z = activate(&g, id, index, None, 0);
    moved(&z.after, source, Graveyard);
    assert!(!z
        .after
        .battlefield
        .iter()
        .any(|&o| z.after.obj(o).card.name == spell));
    if spell == "Shock" {
        assert!(z.after.battlefield.contains(&id));
    }
    if n == "Glen Elendra Guardian" {
        z.draw(B, 1);
    }
    if matches!(n, "Order of the Sacred Torch" | "Stromgald Cabal") {
        assert_eq!(z.paid.player(A).life, 39);
    }
}
fn reorder(db: &mut mtg_engine::CardDb, n: &str, p: PlayerId, k: usize) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, (p != A).then_some(P(p)), 0);
    let mut h = z.paid;
    until(&mut h, |h| {
        matches!(
            h.pending(),
            Decision::Arrange {
                purpose: Purpose::Rearrange,
                ..
            }
        )
    });
    let Decision::Arrange { cards, .. } = h.pending() else {
        unreachable!()
    };
    assert_eq!(cards.len(), k);
    let mut lib = g.player(p).library.clone();
    let len = lib.len();
    assert_eq!(cards, lib.iter().rev().take(k).copied().collect::<Vec<_>>());
    go(
        &mut h,
        Action::Arrange {
            piles: vec![cards.into_iter().rev().collect()],
        },
    );
    settle(&mut h);
    lib[len - k..].reverse();
    assert_eq!(h.player(p).library, lib);
}
fn prevent(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    if n == "Consulate Surveillance" {
        g.dev(DevOp::PlayerCounters {
            player: A,
            kind: kind("ENERGY"),
            delta: 2,
        })
        .unwrap();
        g.refresh();
    }
    let shock = g.player(A).hand[3];
    go(&mut g, Action::cast(shock, vec![P(A)]));
    let source = g.stack.last().unwrap().source;
    let z = activate(&g, id, 0, None, 0);
    let mut h = z.paid;
    until(&mut h, |s| {
        matches!(
            s.pending(),
            Decision::PickCards {
                purpose: Purpose::ChooseSource,
                ..
            } | Decision::PickOptions {
                purpose: Purpose::ChooseSource,
                ..
            }
        )
    });
    match h.pending() {
        Decision::PickCards { options, .. } => {
            assert!(options.contains(&source));
            go(
                &mut h,
                Action::PickCards {
                    cards: vec![source],
                },
            )
        }
        Decision::PickOptions { options, .. } => {
            let k = options
                .iter()
                .position(|o| matches!(o,mtg_engine::decision::Opt::Source(c)if *c==source))
                .unwrap();
            go(&mut h, Action::PickOptions { picks: vec![k] })
        }
        _ => unreachable!(),
    }
    let life = h.player(A).life;
    settle(&mut h);
    assert_eq!(h.player(A).life, life);
    settle(&mut g);
    assert_eq!(g.player(A).life, 38);
}

pub(super) fn check(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Abzan Monument" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 1, "Spirit", Some((4, 4)), false, &[]);
        }
        "Blink Dog" | "Rainbow Efreet" | "Teferi's Honor Guard" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(!g.is_phased_out(id) && h.is_phased_out(id));
            let mut next = h.clone();
            until(&mut next, |u| u.turn > h.turn && u.active == A && quiet(u));
            assert!(!next.is_phased_out(id));
        }
        "Boggart Forager" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            shuffled(&g, h, B);
        }
        "Soldier of Fortune" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            shuffled(&g, h, B);
        }
        "Myr Mindservant" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            shuffled(&g, h, A);
        }
        "Alseid of Life's Bounty" | "Moonlit Strider" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert!(!protection(&g, t) && protection(h, t));
            assert!(!protection(&turn(h), t));
        }
        "Armored Guardian" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(!protection(&g, t) && protection(h, t));
            assert!(!protection(&turn(h), t));
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 1, None, 0);
            z.gain(id, Shroud);
        }
        "Giver of Runes"
        | "Pale Wayfarer"
        | "Pippin, Guard of the Citadel"
        | "Tower of the Magistrate" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(!protection(&g, t) && protection(h, t));
            assert!(!protection(&turn(h), t));
        }
        "Sygg, River Guide" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(!protection(&g, t) && protection(h, t));
            assert!(!protection(&turn(h), t));
        }
        "Rappelling Scouts" | "Resilient Wanderer" | "Thick-Skinned Goblin" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(!protection(&g, id) && protection(h, id));
            assert!(!protection(&turn(h), id));
        }
        "Swooping Talon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(has(&g, id, Flying) && !has(h, id, Flying) && has(&turn(h), id, Flying));
        }
        "Soraya the Falconer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            z.gain(t, Banding);
        }
        "Throne of the High City" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert_ne!(g.monarch(), Some(A));
            assert_eq!(h.monarch(), Some(A));
        }
        "Aladdin" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Bone Saw");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(g.obj(t).controller, B);
            assert_eq!(h.obj(t).controller, A);
        }
        "Jinxed Idol" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            let h = &z.after;
            assert_eq!(g.obj(id).controller, A);
            assert_eq!(h.obj(id).controller, B);
        }
        "Anthroplasm" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            seed(&mut g, id, "P1P1", 4);
            let z = activate(&g, id, 0, None, 2);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(count(h, id, "P1P1"), 2);
        }
        "Vampire Hexmage" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, t, "P1P1", 3);
            seed(&mut g, t, "CHARGE", 2);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert_eq!(count(h, t, "CHARGE"), 0);
            assert_eq!(count(h, t, "P1P1"), 0);
        }
        "Spinal Parasite" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, t, "P1P1", 3);
            seed(&mut g, id, "P1P1", 5);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            z.counters(t, "P1P1", -1);
        }
        "Cruel Sadist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.counters(id, "P1P1", 1);
            assert_eq!(z.paid.player(A).life, 39);
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "P1P1", 3);
            let z = activate(&g, id, 1, Some(O(t)), 2);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(t).damage, 2);
            assert_eq!(count(h, id, "P1P1"), 1);
        }
        "Auntie Blyte, Bad Influence" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "P1P1", 3);
            let z = activate(&g, id, 0, Some(P(B)), 2);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            z.life(B, -2);
            assert_eq!(count(h, id, "P1P1"), 1);
        }
        "Quillmane Baku" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "KI", 3);
            let z = activate(&g, id, 0, Some(O(t)), 2);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, t, Hand);
            assert_eq!(count(h, id, "KI"), 1);
        }
        "Skullmane Baku" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "KI", 3);
            let z = activate(&g, id, 0, Some(O(t)), 2);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            z.body(t, -2, -2);
            assert_eq!(count(h, id, "KI"), 1);
        }
        "Waxmane Baku" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "KI", 2);
            let z = activate(&g, id, 0, Some(O(t)), 1);
            let h = &z.after;
            assert!(h.obj(t).tapped);
            assert_eq!(count(h, id, "KI"), 1);
        }
        "Dawnglare Invoker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            let h = &z.after;
            for name in ["Rumbling Baloth", "Wind Drake", "Memnite"] {
                let c = field(&g, B, name);
                assert!(!g.obj(c).tapped && h.obj(c).tapped);
            }
            assert!(
                !h.obj(field(&g, A, "Runeclaw Bear")).tapped
                    && !h.obj(field(&g, B, "Bone Saw")).tapped
            );
        }
        "Myr Propagator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            equal_copy(&g, h, id);
        }
        "Pack Rat" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            equal_copy(&g, h, id);
        }
        "The Fire Crystal" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let copy = equal_copy(&g, h, t);
            assert!(!turn(h).battlefield.contains(&copy));
        }
        "Emry, Lurker of the Loch" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = g.player(A).graveyard[3];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(!castable(&g, t) && castable(h, t));
            assert!(!castable(&turn(h), t));
        }
        "Zul Ashur, Lich Lord" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = g.player(A).graveyard[0];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(!castable(&g, t) && castable(h, t));
        }
        "Sapphire Collector" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = g.player(A).graveyard[1];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(!castable(&g, t) && castable(h, t));
        }
        "Nita, Forum Conciliator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = g.player(B).graveyard[1];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            let c = moved(h, t, Exile);
            assert!(castable(h, c));
        }
        "Ark of Hunger" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Memnite");
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            z.mill(A, 1);
            assert!(castable(
                h,
                moved(h, *g.player(A).library.last().unwrap(), Graveyard)
            ));
        }
        "Wandering Treefolk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1);
            assert!(g.player(A).library.iter().any(|&o| g
                .obj(o)
                .card
                .types
                .has(CardType::Creature)
                && h.obj(o).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
        }
        "Norn's Disassembly" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1);
            assert!(g.player(A).library.iter().any(|&o| g
                .obj(o)
                .card
                .types
                .has(CardType::Artifact)
                && h.obj(o).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
        }
        "Wishful Merfolk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(has(&g, id, Defender) && !has(h, id, Defender));
            assert!(h.characteristics(id).types.has_subtype("Human"));
        }
        "Paragon of the Amesha" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(h.characteristics(id).types.has_subtype("Angel"));
            z.body(id, 3, 3);
            z.gain(id, Flying);
            z.gain(id, Lifelink);
        }
        "Mirror Entity" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 3);
            let h = &z.after;
            assert_eq!(pt(h, t), (3, 3));
            assert!(has(h, t, Changeling));
            assert_eq!(pt(h, field(&g, B, "Rumbling Baloth")), (4, 4));
        }
        "Floodchaser" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            let t = field(&g, B, "Forest");
            seed(&mut g, id, "P1P1", 3);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(h.characteristics(t).types.has_subtype("Island"));
            assert!(!h.characteristics(t).types.has_subtype("Forest"));
        }
        "Gaea's Liege" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Island");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(h.characteristics(t).types.has_subtype("Forest"));
            assert!(!g.characteristics(t).types.has_subtype("Forest"));
        }
        "Deepwood Elder" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Island");
            let z = activate(&g, id, 0, Some(O(t)), 1);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(h.characteristics(t).types.has_subtype("Forest"));
            assert!(!g.characteristics(t).types.has_subtype("Forest"));
        }
        "Creeping Tar Pit" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id), (3, 2));
            assert!(h.characteristics(id).types.has_subtype("Elemental"));
            assert!(!h.can_block(field(&g, B, "Rumbling Baloth"), id));
            assert!(!turn(h).characteristics(id).is(CardType::Creature));
        }
        "Destiny Spinner" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Exploration");
            });
            let t = field(&g, A, "Forest");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_eq!(pt(h, t), (2, 2));
            z.gain(t, Haste);
            z.gain(t, Trample);
        }
        "Chromium, the Mutable" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id), (1, 1));
            assert!(h.characteristics(id).types.has_subtype("Human"));
            assert!(has(h, id, Hexproof) && !has(h, id, Flying));
            assert!(!h.can_block(field(&g, B, "Wind Drake"), id));
        }
        "Distorting Lens" | "Scuttlemutt" | "Tidal Visionary" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_ne!(g.characteristics(t).colors, h.characteristics(t).colors);
            assert!(!h.characteristics(t).colors.is_empty());
            assert_eq!(
                g.characteristics(t).colors,
                turn(h).characteristics(t).colors
            );
        }
        "Rainbow Crow" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_ne!(g.characteristics(id).colors, h.characteristics(id).colors);
            assert!(!h.characteristics(id).colors.is_empty());
            assert_eq!(
                g.characteristics(id).colors,
                turn(h).characteristics(id).colors
            );
        }
        "Swirling Spriggan" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_ne!(g.characteristics(t).colors, h.characteristics(t).colors);
            assert!(!h.characteristics(t).colors.is_empty());
            assert_eq!(
                g.characteristics(t).colors,
                turn(h).characteristics(t).colors
            );
        }
        "Captain Janeway, Endgame"
        | "Ghostly Pilferer"
        | "Giant Koi"
        | "Leitmotif Composer"
        | "Sabertooth Alley Cat" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, id));
            assert!(!h.can_block(blocker, id));
            assert!(turn(h).can_block(blocker, id));
        }
        "Cavern Stomper" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let blocker = field(&g, B, "Memnite");
            assert!(g.can_block(blocker, id));
            assert!(!h.can_block(blocker, id));
            assert!(turn(h).can_block(blocker, id));
            assert!(h.can_block(field(&g, B, "Rumbling Baloth"), id));
        }
        "Cephalid Inkshrouder" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, id));
            assert!(!h.can_block(blocker, id));
            assert!(turn(h).can_block(blocker, id));
            z.gain(id, Shroud);
        }
        "Cephalid Pathmage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
        }
        "Doorman" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let blocker = field(&g, B, "Memnite");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
            assert!(h.can_block(field(&g, B, "Rumbling Baloth"), t));
        }
        "Firefright Mage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
        }
        "Ghirapur Guide" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            let blocker = field(&g, B, "Memnite");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
            assert!(h.can_block(field(&g, B, "Rumbling Baloth"), t));
        }
        "Kaseto, Orochi Archmage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
            z.body(t, 2, 2);
        }
        "Minamo Sightbender" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 2);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
        }
        "Tezzeret's Gatebreaker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
        }
        "Thassa, God of the Sea" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            let blocker = field(&g, B, "Rumbling Baloth");
            assert!(g.can_block(blocker, t));
            assert!(!h.can_block(blocker, t));
            assert!(turn(h).can_block(blocker, t));
        }
        "Zirda, the Dawnwaker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(
                g.can_block(t, field(&g, A, "Runeclaw Bear"))
                    && !h.can_block(t, field(&g, A, "Runeclaw Bear"))
            );
        }
        "Briber's Purse" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "GEM", 1);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(g.attack_candidates().contains(&t) && !h.attack_candidates().contains(&t));
            assert!(
                g.can_block(t, field(&g, B, "Rumbling Baloth"))
                    && !h.can_block(t, field(&g, B, "Rumbling Baloth"))
            );
        }
        "Matsu-Tribe Decoy" | "Rampant Elephant" | "Tangle Angler" | "Trumpeting Armodon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(g.required_blocks(&[t], &[id]).is_empty());
            assert_eq!(h.required_blocks(&[t], &[id]), vec![(t, id)]);
        }
        "Peema Aether-Seer" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 3,
            })
            .unwrap();
            g.refresh();
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(g.required_blocks(&[t], &[id]).is_empty());
            assert_eq!(h.required_blocks(&[t], &[id]), vec![(t, id)]);
        }
        "Grimoire of the Dead" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.counters(id, "STUDY", 1);
            assert_eq!(z.paid.player(A).hand.len() + 1, g.player(A).hand.len());
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "STUDY", 3);
            let z = activate(&g, id, 1, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            for old in [g.player(A).graveyard[0], g.player(B).graveyard[0]] {
                let c = moved(h, old, Battlefield);
                assert_eq!(h.obj(c).controller, A);
                assert!(h.characteristics(c).types.has_subtype("Zombie"));
            }
        }
        "Inner-Flame Igniter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.body(c, 1, 0);
            let second = activate(h, id, 0, None, 0);
            let third = activate(&second.after, id, 0, None, 0);
            third.gain(c, FirstStrike);
            assert_eq!(pt(&third.after, c), (5, 2));
        }
        "Planeswalker's Mirth" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][1]["hand"] = json!(["Wind Drake"]);
            });
            let z = activate(&g, id, 0, Some(P(B)), 0);
            z.life(A, 3);
        }
        "Geometric Nexus" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 3);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.tokens(A, 1, "Fractal", Some((3, 3)), false, &[]);
            assert_eq!(count(&z.paid, id, "CHARGE"), 0);
        }
        "Vulshok Factory" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 3);
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 1, "Golem", Some((3, 3)), false, &[Haste]);
        }
        "Susur Secundi, Void Altar" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 12);
            let z = activate(&g, id, 1, None, 0);
            assert!(z.paid.obj(id).tapped);
            let sac = g
                .battlefield
                .iter()
                .copied()
                .find(|&c| z.paid.obj(c).moved_to.is_some())
                .unwrap();
            assert!(pt(&g, sac).0 > 0);
            z.draw(A, pt(&g, sac).0 as usize);
            assert_eq!(z.paid.player(A).life, 38);
        }
        "Tomb Fortress" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["graveyard"] = json!(["Runeclaw Bear"]);
                f["players"][0]["library"] =
                    json!(["Forest", "Forest", "Forest", "Forest", "Island"]);
            });
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Exile);
            let h = &z.after;
            z.mill(A, 4);
            moved(h, g.player(A).graveyard[0], Battlefield);
        }
        "Aggravated Assault" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, A, "Runeclaw Bear");
            let land = field(&g, A, "Forest");
            tapped(&mut g, c);
            tapped(&mut g, land);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(!h.obj(c).tapped && h.obj(land).tapped);
            let mut a = h.clone();
            until(&mut a, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            go(&mut a, Action::DeclareAttackers { attackers: vec![] });
            until(&mut a, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(a.turn, h.turn);
        }
        "Ancient Hellkite" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            attack(&mut g, id);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_eq!(h.obj(t).damage, 1);
        }
        "Angus Mackenzie" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, A, "Runeclaw Bear");
            attack(&mut g, c);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(combat_harm(&g, B), 2);
            assert_eq!(combat_harm(h, B), 0);
        }
        "Arni Brokenbrow" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            attack(&mut g, id);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id).0, 5);
            assert_eq!(pt(&turn(h), id), pt(&g, id));
        }
        "Atreus, Impulsive Son" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("EXPERIENCE"),
                delta: 2,
            })
            .unwrap();
            g.refresh();
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            z.draw(A, 2);
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1);
            z.life(B, -2);
        }
        "Bearer of Memory" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = id;
            let z = activate(&g, id, 0, Some(O(t)), 0);
            z.counters(t, "P1P1", 1);
            z.gain(t, Trample);
        }
        "Beorn's Hospitality" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(h.characteristics(id).types.has_subtype("Bear"));
            assert_eq!(pt(h, id), (18, 18));
            assert_eq!(pt(&turn(h), id), (18, 18));
        }
        "Bespoke Battlewagon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.player_counter(A, &kind("ENERGY")), 2);
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 4,
            })
            .unwrap();
            g.refresh();
            let z = activate(&g, id, 1, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(h.obj(t).tapped);
            assert_eq!(z.paid.player_counter(A, &kind("ENERGY")), 2);
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 4,
            })
            .unwrap();
            g.refresh();
            let z = activate(&g, id, 2, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.draw(A, 1);
            assert_eq!(z.paid.player_counter(A, &kind("ENERGY")), 1);
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 4,
            })
            .unwrap();
            g.refresh();
            let z = activate(&g, id, 3, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id), (5, 6));
            assert!(h.characteristics(id).is(CardType::Creature));
            assert_eq!(z.paid.player_counter(A, &kind("ENERGY")), 0);
        }
        "Bomat Courier" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let top = *g.player(A).library.last().unwrap();
            attack(&mut g, id);
            let c = moved(&g, top, Exile);
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert!(z.paid.player(A).hand.is_empty());
            moved(h, c, Hand);
            assert_eq!(h.player(A).hand.len(), 1);
        }
        "Born to Drive" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 2, "Pilot", Some((1, 1)), false, &[]);
        }
        "Careful Cultivation" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 1, "Human", Some((1, 1)), false, &[]);
            let c = *h.battlefield.iter().find(|&&c| h.obj(c).token).unwrap();
            assert!(h.characteristics(c).types.has_subtype("Monk"));
        }
        "Brash Taunter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(t).damage, 1);
            assert_eq!(h.obj(id).damage, 4);
            z.life(B, -4);
        }
        "Brigid, Hero of Kinsbaile" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, A, "Rumbling Baloth");
            attack(&mut g, c);
            let z = activate(&g, id, 0, Some(P(A)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(c).damage, 2);
            assert_eq!(h.obj(field(&g, A, "Runeclaw Bear")).damage, 0);
        }
        "Broadside Bombardiers" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .drain(1..5);
            });
            let c = field(&g, A, "Runeclaw Bear");
            attack(&mut g, id);
            let z = activate(&g, id, 0, Some(P(B)), 0);
            moved(&z.paid, c, Graveyard);
            z.life(B, -4);
        }
        "Budding Insurgent" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Bone Saw");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            moved(h, t, Graveyard);
            moved(&z.paid, id, Graveyard);
            assert_eq!(g.player(A).hand, h.player(A).hand);
        }
        "Bullwhip" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(t).damage, 1);
            assert!(!g.must_attack(t) && h.must_attack(t));
        }
        "Catti-brie of Mithral Hall" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "P1P1", 2);
            let c = field(&g, A, "Runeclaw Bear");
            block(&mut g, c, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_eq!(h.obj(t).damage, 2);
            assert_eq!(count(h, id, "P1P1"), 0);
        }
        "Cleaving Reaper" => {
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            let c = g.create_card(A, db.get("Universal Automaton").unwrap(), Hand);
            g.refresh();
            cast(&mut g, c, vec![]);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            moved(h, id, Hand);
            assert_eq!(z.paid.player(A).life, 37);
        }
        "Cogwork Assembler" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Memnite");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            let copy = equal_copy(&g, h, t);
            assert!(has(h, copy, Haste));
            assert!(!turn(h).battlefield.contains(&copy));
        }
        "Confession Dial" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Ragavan,Nimble Pilferer");
            });
            let t = *g.player(A).graveyard.last().unwrap();
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(!castable(&g, t) && castable(h, t));
        }
        "Dauntless Dismantler" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            moved(h, field(&g, A, "Bone Saw"), Graveyard);
            moved(h, field(&g, B, "Memnite"), Graveyard);
            assert!(h.battlefield.contains(&field(&g, A, "Runeclaw Bear")));
        }
        "Dauthi Jackal" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let c = field(&g, A, "Runeclaw Bear");
            block(&mut g, c, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            moved(h, t, Graveyard);
        }
        "Defenders of Humanity" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .drain(0..4);
            });
            let z = activate(&g, id, 0, None, 2);
            moved(&z.paid, id, Exile);
            z.tokens(A, 2, "Astartes", Some((2, 2)), false, &[Vigilance]);
        }
        "Diaochan, Artful Beauty" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.after.obj(id).tapped);
            let h = &z.after;
            moved(h, t, Graveyard);
            assert_eq!(g.battlefield.len(), h.battlefield.len() + 2);
        }
        "Dimensional Infiltrator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            let h = &z.after;
            moved(h, *g.player(B).library.last().unwrap(), Exile);
            moved(h, id, Hand);
        }
        "Elvish Healer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let mut h = z.after;
            hurt(&mut h, O(t));
            assert!(h.battlefield.contains(&t));
            assert_eq!(h.obj(t).damage, 0);
        }
        "Emiel the Blessed" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            let ex = h.obj(t).moved_to.unwrap();
            assert_ne!(ex, t);
            let c = moved(h, ex, Battlefield);
            assert_ne!(c, t);
            assert_eq!(h.obj(c).controller, A);
        }
        "Endbringer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            assert!(z.paid.obj(id).tapped);
            z.life(B, -1);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 1, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(g.attack_candidates().contains(&t) && !h.attack_candidates().contains(&t));
            assert!(!h.can_block(t, field(&g, B, "Rumbling Baloth")));
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 2, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.draw(A, 1);
        }
        "Evolutionary Leap" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let lib = &g.player(A).library;
            let k = lib.len();
            moved(h, lib[k - 2], Hand);
            let bottom = g.obj(lib[k - 1]);
            assert_eq!(h.obj(h.player(A).library[0]).card.name, bottom.card.name);
            assert_eq!(h.player(A).library.len(), k - 1);
        }
        "Gandalf, Wandering Wizard" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 3);
            assert_eq!(h.player(A).library.len() + 2, g.player(A).library.len());
            moved(h, id, Library);
        }
        "General Tazri" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, None, 0);
            z.body(t, 1, 1);
            z.body(id, 1, 1);
        }
        "Goblin Diplomats" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(
                h.must_attack(field(&g, A, "Runeclaw Bear"))
                    && h.must_attack(field(&g, A, "Memnite"))
            );
        }
        "Goblin Ski Patrol" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Snow-Covered Mountain");
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.body(id, 2, 0);
            z.gain(id, Flying);
            moved(&turn(h), id, Graveyard);
        }
        "Goldmaw Champion" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            attack(&mut g, id);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(h.obj(t).tapped);
        }
        "Grim Repriser" => {
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            hurt(&mut g, P(B));
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let c = moved(h, id, Battlefield);
            assert_eq!(count(h, c, "FINALITY"), 1);
        }
        "Guinan, Ancient Advisor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let fresh = make_two(&mut g, db);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            for c in fresh {
                z.counters(c, "P1P1", 1);
            }
            z.counters(field(&g, A, "Runeclaw Bear"), "P1P1", 0);
            z.draw(A, 1);
        }
        "Novijen, Heart of Progress" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let fresh = make_two(&mut g, db);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            for c in fresh {
                z.counters(c, "P1P1", 1);
            }
            z.counters(field(&g, A, "Runeclaw Bear"), "P1P1", 0);
        }
        "Hour of Victory" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            max_speed(&mut g, db);
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1);
            assert!(g
                .player(A)
                .library
                .iter()
                .any(|&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
        }
        "Hypnotic Grifter" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Memnite"]);
                front(f, "Shock");
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.draw(A, 1);
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len());
            assert_eq!(h.player(A).graveyard.len(), g.player(A).graveyard.len() + 1);
            z.counters(id, "P1P1", 1);
        }
        "Immobilizer Eldrazi" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 1, "battlefield", "Wall of Wood");
            });
            let c = field(&g, B, "Wall of Wood");
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(!g.cant_block(c) && h.cant_block(c));
            assert!(h.can_block(field(&g, B, "Rumbling Baloth"), id));
        }
        "Imskir Iron-Eater" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .drain(1..5);
                plus(f, 0, "battlefield", "Mind Stone");
            });
            let c = field(&g, A, "Mind Stone");
            let z = activate(&g, id, 0, Some(P(B)), 0);
            moved(&z.paid, c, Graveyard);
            z.life(B, -2);
        }
        "Ingenious Leonin" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            attack(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            z.gain(t, FirstStrike);
            z.counters(t, "P1P1", 1);
        }
        "Ingris Stingerquill" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            z.tokens(A, 1, "Wizard", Some((2, 2)), false, &[Haste]);
            z.gain(field(&g, A, "Runeclaw Bear"), Haste);
        }
        "Janjeet Sentry" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            g.dev(DevOp::PlayerCounters {
                player: A,
                kind: kind("ENERGY"),
                delta: 4,
            })
            .unwrap();
            g.refresh();
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(h.obj(t).tapped);
            assert_eq!(z.paid.player_counter(A, &kind("ENERGY")), 2);
        }
        "Jarad, Golgari Lich Lord" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .drain(1..5);
            });
            let c = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, c, Graveyard);
            z.life(B, -2);
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = activate(&g, id, 1, None, 0);
            let h = &z.after;
            moved(h, id, Hand);
            assert_eq!(z.paid.battlefield.len() + 2, g.battlefield.len());
        }
        "Karplusan Yeti" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Wind Drake");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(id).damage, 2);
            moved(h, t, Graveyard);
        }
        "Kibo, Uktabi Prince" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            for p in [A, B] {
                assert_eq!(
                    z.after
                        .battlefield
                        .iter()
                        .filter(|&&c| z.after.obj(c).controller == p
                            && z.after.obj(c).token
                            && z.after.obj(c).card.name == "Banana")
                        .count(),
                    1
                );
            }
        }
        "Kobold Warcaller" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Walking Corpse"]);
            });
            let t = g.player(A).hand[0];
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let mut h = z.after;
            let c = cast(&mut h, t, vec![]);
            assert!(has(&h, c, Haste));
        }
        "Labyrinth of Skophos" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            attack(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(combat_harm(&g, B), 2);
            assert_eq!(combat_harm(h, B), 0);
        }
        "Laser Screwdriver" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Bone Saw");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(h.obj(t).tapped);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 1, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.mill(A, 1);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 2, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(h.must_attack(t) && !g.must_attack(t));
        }
        "Legion Vanguard" | "Tomb Robber" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            moved(h, *g.player(A).library.last().unwrap(), Hand);
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Shock");
            });
            let z = activate(&g, id, 0, None, 0);
            z.counters(id, "P1P1", 1);
        }
        "Leonin Bladetrap" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, A, "Runeclaw Bear");
            attack(&mut g, c);
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            moved(h, c, Graveyard);
            assert_eq!(h.obj(field(&g, B, "Wind Drake")).damage, 0);
        }
        "Lethal Vapors" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            moved(h, id, Graveyard);
            let b = turn(h);
            assert_eq!(b.active, B);
            assert_eq!(turn(&b).active, B);
        }
        "Living Twister" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            z.life(B, -2);
            assert_eq!(z.paid.player(A).hand.len(), 3);
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, A, "Forest");
            tapped(&mut g, c);
            let z = activate(&g, id, 1, None, 0);
            let h = &z.after;
            moved(h, c, Hand);
        }
        "Martyr of Ashes" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 1);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 1);
            assert_eq!(h.obj(field(&g, B, "Wind Drake")).damage, 0);
        }
        "Master of Arms" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            block(&mut g, id, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(h.obj(t).tapped);
        }
        "Mayael the Anima" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Colossal Dreadmaw");
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, *g.player(A).library.last().unwrap(), Battlefield);
            assert_eq!(g.player(A).library.len(), h.player(A).library.len() + 1);
        }
        "Meek Attack" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Walking Corpse"]);
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let c = moved(h, g.player(A).hand[0], Battlefield);
            assert!(has(h, c, Haste));
            moved(&turn(h), c, Graveyard);
        }
        "Meldweb Strider" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "OIL", 1);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id), (5, 5));
            assert!(h.characteristics(id).is(CardType::Creature));
            assert_eq!(count(h, id, "OIL"), 0);
        }
        "Mishra's Foundry" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id), (2, 2));
            assert!(
                h.characteristics(id).is(CardType::Artifact)
                    && h.characteristics(id).is(CardType::Land)
            );
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            attack(&mut g, t);
            let z = activate(&g, id, 1, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            z.body(t, 2, 2);
        }
        "Murgish Cemetery" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let c = *h.battlefield.iter().find(|&&o| h.obj(o).token).unwrap();
            let (p, q) = pt(h, c);
            assert_eq!(p, q);
            assert!((2..=6).contains(&p));
            z.tokens(A, 1, "Zombie", Some((p, p)), false, &[]);
        }
        "Nacatl Hunt-Pride" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(g.can_block(t, id) && !h.can_block(t, id));
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 1, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.required_blocks(&[t], &[id]), vec![(t, id)]);
        }
        "Neurok Transmuter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(
                !g.characteristics(t).is(CardType::Artifact)
                    && h.characteristics(t).is(CardType::Artifact)
            );
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Memnite");
            let z = activate(&g, id, 1, Some(O(t)), 0);
            let h = &z.after;
            assert!(
                g.characteristics(t).is(CardType::Artifact)
                    && !h.characteristics(t).is(CardType::Artifact)
            );
            assert!(h.characteristics(t).has_color(mtg_engine::mana::Color::U));
        }
        "Ordruun Commando" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let mut h = z.after;
            hurt(&mut h, O(id));
            assert_eq!(h.obj(id).damage, 1);
        }
        "Oviya Pashiri, Sage Lifecrafter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.tokens(A, 1, "Servo", Some((1, 1)), false, &[]);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 1, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.tokens(A, 1, "Construct", Some((5, 5)), false, &[]);
        }
        "Peacewalker Colossus" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Meldweb Strider");
            });
            let t = field(&g, A, "Meldweb Strider");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_eq!(pt(h, t), (5, 5));
            assert!(h.characteristics(t).is(CardType::Creature));
        }
        "Phantom Train" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.counters(id, "P1P1", 1);
            assert_eq!(pt(h, id), (5, 5));
            assert!(
                h.characteristics(id).types.has_subtype("Spirit")
                    && h.characteristics(id).is(CardType::Creature)
            );
        }
        "Phyrexian Esthetician" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Exile);
            z.counters(t, "OIL", 4);
        }
        "Reezug, the Bonecobbler" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = g.player(A).graveyard[0];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(castable(h, t));
            let mut h = z.after;
            let action = h
                .legal_actions_of_card(A, t)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            go(&mut h, action);
            settle(&mut h);
            let c = field(&h, A, "Walking Corpse");
            assert!(
                h.characteristics(c).is(CardType::Artifact)
                    && !h.characteristics(c).is(CardType::Creature)
            );
        }
        "Samite Alchemist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let mut h = z.after;
            hurt(&mut h, O(t));
            assert!(h.battlefield.contains(&t) && h.obj(t).tapped && h.obj(t).damage == 0);
            until(&mut h, |u| u.turn > 5 && u.active == A && quiet(u));
            assert!(h.obj(t).tapped);
        }
        "Shard Phoenix" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            moved(h, field(&g, A, "Runeclaw Bear"), Graveyard);
            assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 2);
            assert_eq!(h.obj(field(&g, B, "Wind Drake")).damage, 0);
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            until(&mut g, |u| {
                u.active == A && u.step == Step::Upkeep && quiet(u)
            });
            let z = activate(&g, id, 1, None, 0);
            let h = &z.after;
            moved(h, id, Hand);
        }
        "Skeleton Scavengers" => {
            let (g, id) = fixture(db, n, "fresh", |_| {});
            let z = activate(&g, id, 0, None, 3);
            let h = &z.after;
            let next = regen(h, db, id);
            assert_eq!(count(&next, id, "P1P1"), 4);
        }
        "Skyblade's Boon" => {
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            moved(h, id, Hand);
            assert!(!has(h, c, Flying));
        }
        "Sonic Screwdriver" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Bone Saw");
            tapped(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(!h.obj(t).tapped);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 1, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(
                *h.player(A).library.first().unwrap(),
                *g.player(A).library.last().unwrap()
            );
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 2, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(
                g.can_block(field(&g, B, "Rumbling Baloth"), t)
                    && !h.can_block(field(&g, B, "Rumbling Baloth"), t)
            );
        }
        "Soul Sculptor" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Wind Drake");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(
                !h.characteristics(t).is(CardType::Creature)
                    && h.characteristics(t).is(CardType::Enchantment)
                    && !has(h, t, Flying)
            );
            let mut h = z.after;
            let c = h.player(A).hand[0];
            go(&mut h, Action::cast(c, vec![]));
            settle(&mut h);
            assert!(has(&h, t, Flying));
        }
        "Spectral Steel" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let t = g.player(A).graveyard[3];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Exile);
            let h = &z.after;
            moved(h, t, Hand);
        }
        "Steadfast Armasaur" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            seed(&mut g, t, "P1P1", 5);
            block(&mut g, id, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(t).damage, pt(&g, id).1);
        }
        "Suicidal Charge" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            z.body(c, -1, -1);
            assert!(h.must_attack(c));
        }
        "Suki, Kyoshi Captain" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            attack(&mut g, id);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.gain(id, DoubleStrike);
            assert!(!has(h, field(&g, A, "Universal Automaton"), DoubleStrike));
        }
        "Tracker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Memnite");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(id).damage, 1);
            moved(h, t, Graveyard);
        }
        "Transluminant" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            let next = turn(h);
            ResultState {
                paid: h.clone(),
                after: next,
            }
            .tokens(A, 1, "Spirit", Some((1, 1)), false, &[Flying]);
        }
        "Tuskeri Firewalker" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Memnite");
            });
            attack(&mut g, id);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let c = moved(h, *g.player(A).library.last().unwrap(), Exile);
            let mut h = z.after;
            until(&mut h, |g| g.step == Step::Main2 && quiet(g));
            assert!(castable(&h, c));
        }
        "Undercity Informer" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][1]["library"] = json!(["Memnite", "Wind Drake", "Forest", "Island"]);
            });
            let z = activate(&g, id, 0, Some(P(B)), 0);
            z.mill(B, 3);
        }
        "Vein Drinker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Wind Drake");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert_eq!(h.obj(id).damage, 2);
            moved(h, t, Graveyard);
            z.counters(id, "P1P1", 1);
        }
        "Venomspout Brackus" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Wind Drake");
            let c = field(&g, A, "Runeclaw Bear");
            block(&mut g, c, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, t, Graveyard);
        }
        "Wellgabber Apothecary" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            tapped(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let mut h = z.after;
            hurt(&mut h, O(t));
            assert!(h.battlefield.contains(&t) && h.obj(t).damage == 0);
        }
        "Zirilan of the Claw" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Shivan Dragon");
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, *g.player(A).library.last().unwrap(), Battlefield);
            assert!(has(h, c, Haste));
            moved(&turn(h), c, Exile);
        }
        "Ainok Strike Leader" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let tok = token(&mut g, db, "c_3_3_a_golem");
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            z.gain(tok, Indestructible);
            assert!(!has(h, field(&g, A, "Runeclaw Bear"), Indestructible));
        }
        "Arcade Cabinet" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let tok = token(&mut g, db, "c_3_3_a_golem");
            seed(&mut g, t, "P1P1", 2);
            seed(&mut g, t, "CHARGE", 1);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            assert!(!z.paid.battlefield.contains(&tok));
            z.counters(t, "P1P1", 2);
            z.counters(t, "CHARGE", 1);
        }
        "Excogitator Sphinx" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let tok = token(&mut g, db, "c_a_clue_draw");
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(!z.paid.battlefield.contains(&tok));
            assert!(g
                .player(A)
                .library
                .iter()
                .any(|&c| g.obj(c).card.name == "Shock"
                    && h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
        }
        "Glóin, Dwarf Emissary" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let tok = token(&mut g, db, "c_a_treasure_sac");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(!z.paid.battlefield.contains(&tok));
            assert!(!g.must_attack(t) && h.must_attack(t));
        }
        "Jolene, Plundering Pugilist" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let tok = token(&mut g, db, "c_a_treasure_sac");
            let z = activate(&g, id, 0, Some(P(B)), 0);
            assert!(!z.paid.battlefield.contains(&tok));
            z.life(B, -1);
        }
        "Lord Dregg, Insect Invader" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let tok = token(&mut g, db, "c_3_3_a_golem");
            let z = activate(&g, id, 0, None, 0);
            assert!(!z.paid.battlefield.contains(&tok));
            z.draw(A, 1);
        }
        "Maraleaf Rider" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let tok = token(&mut g, db, "c_a_food_sac");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(!z.paid.battlefield.contains(&tok));
            assert_eq!(h.required_blocks(&[t], &[id]), vec![(t, id)]);
        }
        "Ruthless Knave" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            z.tokens(A, 2, "Treasure", None, false, &[]);
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            for _ in 0..3 {
                token(&mut g, db, "c_a_treasure_sac");
            }
            let z = activate(&g, id, 1, None, 0);
            assert_eq!(g.battlefield.len() - z.paid.battlefield.len(), 3);
            z.draw(A, 1);
        }
        "Sandstorm Salvager" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let tok = token(&mut g, db, "c_3_3_a_golem");
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.counters(tok, "P1P1", 1);
            z.gain(tok, Trample);
            z.counters(field(&g, A, "Runeclaw Bear"), "P1P1", 0);
        }
        "Trostani, Selesnya's Voice" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let tok = token(&mut g, db, "c_3_3_a_golem");
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = equal_copy(&g, h, tok);
            assert_eq!(pt(h, c), (3, 3));
        }
        "Aerid Konstrari" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(h.battlefield.len(), g.battlefield.len() + 1);
            assert!(h
                .battlefield
                .iter()
                .any(|&c| h.obj(c).token && h.obj(c).card.name == "Heartwood Token"));
            z.body(id, 4, 0);
            assert_eq!(pt(&turn(h),id),pt(&g,id));
        }
        "Agility Bobblehead" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            z.gain(t, Haste);
            assert!(!h.can_block(field(&g, B, "Rumbling Baloth"), t));
        }
        "Al-abara's Carpet" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, B, "Rumbling Baloth");
            other_attack(&mut g, c);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(combat_harm(&g, A) > 0);
            assert_eq!(combat_harm(h, A), 0);
        }
        "Scarecrow" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, B, "Wind Drake");
            other_attack(&mut g, c);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(combat_harm(&g, A) > 0);
            assert_eq!(combat_harm(h, A), 0);
        }
        "Angel of Condemnation" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, t, Exile);
            moved(&turn(h), c, Battlefield);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 1, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, t, Exile);
            let mut h = z.after;
            let kill = h.create_card(A, db.get("Murder").unwrap(), Hand);
            h.refresh();
            go(&mut h, Action::cast(kill, vec![O(id)]));
            settle(&mut h);
            moved(&h, c, Battlefield);
        }
        "Aryel, Knight of Windgrace" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.tokens(A, 1, "Knight", Some((2, 2)), false, &[Vigilance]);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Memnite");
            let c = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 1, Some(O(t)), 1);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            assert!(z.paid.obj(c).tapped);
            moved(h, t, Graveyard);
        }
        "Auriok Replica"
        | "Circle of Despair"
        | "Consulate Surveillance"
        | "Prahv, Spires of Order"
        | "Righteous Aura"
        | "Seasoned Tactician" => {
            prevent(db, n);
        }
        "Aven Fateshaper" => {
            reorder(db, n, A, 4);
        }
        "Elemental Augury" => {
            reorder(db, n, B, 3);
        }
        "Gilt-Leaf Seer" => {
            reorder(db, n, A, 2);
        }
        "Sensei's Divining Top" => {
            reorder(db, n, A, 3);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 1, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, id, Library);
            assert_eq!(*h.player(A).library.last().unwrap(), c);
            moved(h, *g.player(A).library.last().unwrap(), Hand);
        }
        "Avishkar Raceway" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            max_speed(&mut g, db);
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            z.draw(A, 1);
            assert_eq!(g.player(A).hand.len(), h.player(A).hand.len());
        }
        "Deviant Skytech" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            max_speed(&mut g, db);
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            z.tokens(A, 2, "Thopter", Some((1, 1)), false, &[Flying]);
        }
        "Glitch Ghost Surveyor" | "Leonin Surveyor" | "Loxodon Surveyor" => {
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            max_speed(&mut g, db);
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Exile);
            z.draw(A, 1);
        }
        "Mutant Surveyor" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            z.body(id, 1, 1);
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            max_speed(&mut g, db);
            let z = activate(&g, id, 1, None, 0);
            moved(&z.paid, id, Exile);
            z.draw(A, 1);
        }
        "Benalish Missionary" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let c = field(&g, B, "Rumbling Baloth");
            block(&mut g, t, c);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let mut h = z.after;
            until(&mut h, |g| g.step == Step::Main2 && quiet(g));
            assert_eq!(h.obj(c).damage, 0);
            moved(&h, t, Graveyard);
        }
        "Betrothed of Fire" => {
            let (g, id, c) = aura(db, n, "Rumbling Baloth");
            let z = activate(&g, id, 0, None, 0);
            z.body(c, 2, 0);
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let z = activate(&g, id, 1, None, 0);
            moved(&z.paid, c, Graveyard);
            z.body(field(&g, A, "Rumbling Baloth"), 2, 0);
        }
        "Felidar Umbra" => {
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_eq!(h.obj(id).attached_to, Some(t));
            assert!(!has(h, c, Lifelink));
            z.gain(t, Lifelink);
        }
        "Genju of the Cedars" => {
            let (g, id, c) = aura(db, n, "Forest");
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, c), (4, 4));
            assert!(h.characteristics(c).types.has_subtype("Spirit"));
        }
        "Krovikan Plague" => {
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(z.paid.obj(c).tapped);
            z.body(c, 0, -1);
            assert_eq!(h.obj(t).damage, 1);
        }
        "Ocular Halo" => {
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 0);
            z.gain(c, Vigilance);
        }
        "Veteran's Voice" => {
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(c).tapped);
            z.body(t, 2, 1);
        }
        "Volrath's Curse" => {
            let (g, id, c) = aura(db, n, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            moved(h, id, Hand);
            assert!(h.battlefield.contains(&c));
        }
        "Brine Shaman" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            z.body(t, 2, 2);
            counter(db, n, "battlefield", 1, "Runeclaw Bear");
        }
        "Deathgrip" => {
            counter(db, n, "battlefield", 0, "Llanowar Elves");
        }
        "Glen Elendra Guardian" | "Mistfolk" => {
            counter(db, n, "battlefield", 0, "Shock");
        }
        "Lifeforce" | "Order of the Sacred Torch" => {
            counter(db, n, "battlefield", 0, "Walking Corpse");
        }
        "Stromgald Cabal" => {
            counter(db, n, "battlefield", 0, "Savannah Lions");
        }
        "Captain Jonathan Archer" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .drain(1..5);
            });
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            z.body(t, 3, 3);
        }
        "Cryptek" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let mut h = z.after;
            hurt(&mut h, O(t));
            let old = h.obj(t).moved_to.unwrap();
            let c = moved(&h, old, Battlefield);
            assert!(h.obj(c).tapped && h.obj(c).controller == A);
        }
        "Diamond Faerie" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Snow-Covered Forest");
            });
            let z = activate(&g, id, 0, None, 0);
            z.body(id, 1, 1);
            z.body(field(&g, A, "Runeclaw Bear"), 0, 0);
        }
        "Embereth Veteran" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert!(h.battlefield.iter().any(|&o| h.obj(o).token
                && h.obj(o).attached_to == Some(t)
                && h.characteristics(o).types.has_subtype("Role")));
        }
        "Giant Trap Door Spider" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            other_attack(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, id, Exile);
            moved(h, t, Exile);
        }
        "Gnarlroot Trapper" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            attack(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            z.gain(t, Deathtouch);
        }
        "Gomazoa" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, B, "Rumbling Baloth");
            other_attack(&mut g, c);
            until(&mut g, |u| {
                matches!(u.pending(), Decision::DeclareBlockers { .. })
            });
            go(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(id, c)],
                },
            );
            settle(&mut g);
            if g.pending().player() == Some(B) {
                go(&mut g, Action::Pass);
            }
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, id, Library);
            moved(h, c, Library);
        }
        "Grand Architect" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Memnite");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(h.characteristics(t).has_color(mtg_engine::mana::Color::U));
        }
        "Kavaron, Memorial World" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 12);
            let z = activate(&g, id, 1, None, 0);
            assert!(z.paid.obj(id).tapped);
            z.tokens(A, 1, "Robot", Some((3, 2)), false, &[Haste]);
            z.body(field(&g, A, "Runeclaw Bear"), 1, 0);
        }
        "Kurbis, Harvest Celebrant" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            seed(&mut g, t, "P1P1", 1);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let mut h = z.after;
            hurt(&mut h, O(t));
            assert!(h.battlefield.contains(&t));
            assert_eq!(h.obj(t).damage, 0);
        }
        "Leyline Dowser" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Shock");
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let grave = g.player(A).library.last().unwrap();
            assert_eq!(h.player(A).hand.len(), g.player(A).hand.len() + 1);
            assert_eq!(h.obj(*grave).card.name, "Shock");
            assert!(h
                .player(A)
                .hand
                .iter()
                .any(|&c| !g.player(A).hand.contains(&c) && h.obj(c).card.name == "Shock"));
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Ragavan, Nimble Pilferer");
            });
            let c = field(&g, A, "Ragavan, Nimble Pilferer");
            tapped(&mut g, id);
            let z = activate(&g, id, 1, None, 0);
            let h = &z.after;
            assert!(!h.obj(id).tapped && h.obj(c).tapped);
        }
        "Lin Sivvi, Defiant Hero" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
            });
            let z = activate(&g, id, 0, None, 1);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, *g.player(A).library.last().unwrap(), Battlefield);
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Universal Automaton");
            });
            let t = *g.player(A).graveyard.last().unwrap();
            let z = activate(&g, id, 1, Some(O(t)), 0);
            let h = &z.after;
            let c = moved(h, t, Library);
            assert_eq!(h.player(A).library[0], c);
        }
        "Myojin of Grim Betrayal" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "INDESTRUCTIBLE", 1);
            let c = field(&g, B, "Wind Drake");
            hurt(&mut g, O(c));
            let q = moved(&g, c, Graveyard);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            let c = moved(h, q, Battlefield);
            assert_eq!(h.obj(c).controller, A);
            assert!(!h.battlefield.contains(&g.player(A).graveyard[0]));
        }
        "Nomad Mythmaker" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Holy Strength");
            });
            let t = *g.player(A).graveyard.last().unwrap();
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, t, Battlefield);
            assert_eq!(h.obj(c).controller, A);
            let subject = h.obj(c).attached_to.unwrap();
            assert_eq!(h.obj(subject).controller, A);
        }
        "Oswald Fiddlebender" | "Repurposing Bay" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .remove(1);
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, *g.player(A).library.last().unwrap(), Battlefield);
            assert_eq!(h.obj(c).card.name, "Universal Automaton");
        }
        "Planeswalker's Favor" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][1]["hand"] = json!(["Wind Drake"]);
            });
            let t = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            z.body(t, 3, 3);
        }
        "Plumes of Peace" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            until(&mut g, |u| {
                u.active == A && u.step == Step::Upkeep && quiet(u)
            });
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert!(h.obj(t).tapped);
            assert!(h.player(A).hand.contains(&id));
            assert!(!h
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
        "Pride of the Clouds" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            until(&mut g, |u| {
                u.active == A && u.step == Step::Upkeep && quiet(u)
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.tokens(A, 1, "Bird", Some((1, 1)), false, &[Flying]);
            assert!(h.player(A).hand.contains(&id));
            assert!(!h
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
        "Sky Hussar" => {
            let (mut g, id) = fixture(db, n, "hand", |f| {
                for _ in 0..2 {
                    plus(f, 0, "battlefield", "Wind Drake");
                }
            });
            until(&mut g, |u| {
                u.active == A && u.step == Step::Upkeep && quiet(u)
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            z.draw(A, 1);
            assert!(h.player(A).hand.contains(&id));
            assert!(!h
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
        "Spirit en-Dal" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            let t = field(&g, B, "Rumbling Baloth");
            until(&mut g, |u| {
                u.active == A && u.step == Step::Upkeep && quiet(u)
            });
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            z.gain(t, Shadow);
            assert!(h.player(A).hand.contains(&id));
            assert!(!h
                .legal_actions_of_card(A, id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
        }
        "Pyre of Heroes" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .drain(0..2);
            });
            let c = field(&g, A, "Memnite");
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, *g.player(A).library.last().unwrap(), Battlefield);
            moved(&z.paid, c, Graveyard);
        }
        "Radiant Kavu" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = field(&g, B, "Wind Drake");
            other_attack(&mut g, c);
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert!(combat_harm(&g, A) > 0);
            assert_eq!(combat_harm(h, A), 0);
        }
        "Rat King, Verminister" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Walking Corpse");
                for _ in 0..2 {
                    plus(f, 0, "battlefield", "Universal Automaton");
                }
            });
            let t = g.player(A).graveyard[0];
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            for c in [t, *g.player(A).graveyard.last().unwrap()] {
                let new = moved(h, c, Battlefield);
                assert!(h.obj(new).tapped);
            }
        }
        "Rick Jones, Destined Sidekick" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Exploration");
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let top = *g.player(A).library.last().unwrap();
            let mid = h.obj(top).moved_to.unwrap();
            moved(h, mid, Hand);
            assert_eq!(g.player(A).library.len(), h.player(A).library.len() + 4);
            assert!(h
                .player(A)
                .hand
                .iter()
                .any(|&c| h.obj(c).card.name == "Exploration"));
        }
        "Sequestered Stash" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            moved(&z.paid, id, Graveyard);
            let h = &z.after;
            assert_eq!(h.player(A).library.len() + 4, g.player(A).library.len());
            for &c in g.player(A).library.iter().rev().take(5) {
                assert!(h.obj(c).moved_to.is_some());
            }
            assert!(h
                .obj(*h.player(A).library.last().unwrap())
                .card
                .types
                .has(CardType::Artifact));
        }
        "Sidisi, Regent of the Mire" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = g.player(A).graveyard[0];
            let z = activate(&g, id, 0, Some(O(t)), 1);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, t, Battlefield);
            assert_eq!(h.obj(c).controller, A);
        }
        "Slumbering Tora" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "hand", "Universal Automaton");
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            assert_eq!(pt(h, id), (1, 1));
            assert!(h.characteristics(id).types.has_subtype("Cat"));
        }
        "Songstitcher" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, B, "Wind Drake");
            other_attack(&mut g, t);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let h = &z.after;
            assert_eq!(combat_harm(&g, A), 2);
            assert_eq!(combat_harm(h, A), 0);
        }
        "Synod Sanctum" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(t)), 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let c = moved(h, t, Exile);
            let g = h.clone();
            let z = activate(&g, id, 1, None, 0);
            moved(&z.paid, id, Graveyard);
            moved(&z.after, c, Battlefield);
        }
        "Tazri, Beacon of Unity" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
                front(f, "Universal Automaton");
            });
            let z = activate(&g, id, 0, None, 0);
            let h = &z.after;
            for &c in g.player(A).library.iter().rev().take(2) {
                moved(h, c, Hand);
            }
        }
        "Thoughtcutter Agent" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 0);
            assert!(z.paid.obj(id).tapped);
            z.life(B, -1);
        }
        "Together Forever" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Universal Automaton");
            seed(&mut g, t, "P1P1", 1);
            let z = activate(&g, id, 0, Some(O(t)), 0);
            let mut h = z.after;
            hurt(&mut h, O(t));
            let new = h.obj(t).moved_to.unwrap();
            moved(&h, new, Hand);
        }
        "Willow Priestess" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Universal Automaton"]);
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            moved(h, g.player(A).hand[0], Battlefield);
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let t = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 1, Some(O(t)), 0);
            let h = &z.after;
            assert!(!protection(&g, t) && protection(h, t));
        }
        "Yggdrasil, Rebirth Engine" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["library"] =
                    json!(["Wind Drake", "Island", "Plains", "Forest", "Island"]);
            });
            let z = activate(&g, id, 0, None, 0);
            assert!(z.paid.obj(id).tapped);
            let h = &z.after;
            let mut c = None;
            for &o in g.player(A).library.iter().rev().take(3) {
                let ex = moved(h, o, Exile);
                if g.obj(o).card.name == "Wind Drake" {
                    c = Some(ex);
                }
            }
            let g = turn(&turn(h));
            let z = activate(&g, id, 1, None, 0);
            let c = moved(&z.after, c.unwrap(), Battlefield);
            assert!(has(&z.after, c, Haste));
        }
        _ => follow::check(db,n),
    }
}
pub(super) fn mana(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Bountiful Landscape"
        | "Cryptic Caves"
        | "Deceptive Landscape"
        | "Foreboding Landscape"
        | "Labyrinth of Skophos"
        | "Mishra's Foundry"
        | "Novijen, Heart of Progress"
        | "Perilous Landscape"
        | "Prahv, Spires of Order"
        | "Sequestered Stash"
        | "Shattered Landscape"
        | "Throne of the High City"
        | "Tower of the Magistrate"
        | "Tranquil Landscape"
        | "Avishkar Raceway" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["C"], true, false, |_| {});
        }
        "City of Traitors" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CC"], true, false, |_| {});
        }
        "Cursed Mirror" | "Kavaron, Memorial World" | "Valakut, the Molten Pinnacle" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["R"], true, false, |_| {});
        }
        "Creeping Tar Pit" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["U", "B"], true, false, |_| {});
        }
        "Dormant Volcano" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CR"], true, false, |_| {});
        }
        "Dromar's Cavern" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B"], true, false, |_| {});
        }
        "Emeria, the Sky Ruin" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W"], true, false, |_| {});
        }
        "Everglades" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CB"], true, false, |_| {});
        }
        "Fieldmist Borderpost" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U"], true, false, |_| {});
        }
        "Firewild Borderpost" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["R", "G"], true, false, |_| {});
        }
        "Gilanra, Caller of Wirewood" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["G"], true, false, |_| {});
        }
        "Great Hall of Starnheim" | "Susur Secundi, Void Altar" | "Tomb Fortress" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["B"], true, false, |_| {});
        }
        "Jungle Basin" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CG"], true, false, |_| {});
        }
        "Karoo" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CW"], true, false, |_| {});
        }
        "Jenson Carthalion, Druid Exile" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["WUBRG"], true, false, |_| {});
        }
        "Laser Screwdriver" | "Mox Diamond" | "Scuttlemutt" | "Sonic Screwdriver" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |_| {});
        }
        "Mana Vault" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CCC"], true, false, |_| {});
        }
        "Menagerie Curator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, true, |_| {});
        }
        "Oscorp Industries" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["U", "B", "R"], true, false, |_| {});
        }
        "Training Center" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["U", "R"], true, false, |_| {});
        }
        "Undergrowth Stadium" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["B", "G"], true, false, |_| {});
        }
        "Veinfire Borderpost" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["B", "R"], true, false, |_| {});
        }
        "Wildfield Borderpost" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["G", "W"], true, false, |_| {});
        }
        "Yurlok of Scorch Thrash" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["BRG"], true, false, |h| {
                assert_eq!(h.player(B).pool.counts(), [0, 0, 1, 1, 1, 0]);
            });
        }
        "Runaway Steam-Kin" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "P1P1", 3);
            resolve_mana(&g, id, &["RRR"], false, false, |h| {
                assert_eq!(count(h, id, "P1P1"), 0);
            });
        }
        "Ramos, Dragon Engine" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "P1P1", 10);
            resolve_mana(&g, id, &["WWUUBBRRGG"], false, false, |h| {
                assert_eq!(count(h, id, "P1P1"), 5);
                assert!(h.legal_mana_actions(A, &|s| s == id).is_empty());
            });
        }
        "Mana Bloom" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 2);
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], false, false, |h| {
                assert_eq!(count(h, id, "CHARGE"), 1);
                assert!(h.legal_mana_actions(A, &|s| s == id).is_empty());
            });
        }
        "Lotus Blossom" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "PETAL", 2);
            resolve_mana(&g, id, &["WW", "UU", "BB", "RR", "GG"], false, false, |h| {
                moved(h, id, Graveyard);
            });
        }
        "Bolg's Company" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Raging Goblin");
            });
            resolve_mana(&g, id, &["BR"], true, false, |h| {
                assert!(g.battlefield.iter().any(|&o| (g
                    .characteristics(o)
                    .types
                    .has_subtype("Goblin")
                    || has(&g, o, Changeling))
                    && h.obj(o)
                        .moved_to
                        .is_some_and(|j| h.obj(j).zone == Graveyard)));
            });
        }
        "Evendo Brushrazer" => {
            let (g, id) = fixture(db, n, "battlefield", |f| front(f, "Memnite"));
            resolve_mana(&g, id, &["RR"], false, false, |h| {
                assert!(h.obj(id).tapped);
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&o| g.characteristics(o).is(CardType::Land)
                        && h.obj(o)
                            .moved_to
                            .is_some_and(|j| h.obj(j).zone == Graveyard)));
                assert!(castable(
                    h,
                    moved(h, *g.player(A).library.last().unwrap(), Exile)
                ));
            });
        }
        "Armored Scrapgorger" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |h| {
                assert_eq!(count(h, id, "OIL"), 1);
                assert!([A, B]
                    .iter()
                    .flat_map(|&p| g.player(p).graveyard.iter())
                    .any(|&o| h.obj(o).moved_to.is_some_and(|j| h.obj(j).zone == Exile)));
            });
        }
        "Sceptre of Eternal Glory" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(
                &g,
                id,
                &["W", "U", "B", "R", "G", "WWW", "UUU", "BBB", "RRR", "GGG"],
                true,
                false,
                |_| {},
            );
        }
        "Glistening Sphere" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |_| {});
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.dev(DevOp::PlayerCounters {
                player: B,
                kind: kind("POISON"),
                delta: 3,
            })
            .unwrap();
            g.refresh();
            resolve_mana(
                &g,
                id,
                &["W", "U", "B", "R", "G", "WWW", "UUU", "BBB", "RRR", "GGG"],
                true,
                false,
                |_| {},
            );
        }
        "Vulshok Factory" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["R"], true, false, |h| {
                assert_eq!(count(h, id, "CHARGE"), 1);
            });
        }
        "Rainbow Vale" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |h| {
                assert_eq!(turn(h).obj(id).controller, B);
            });
        }
        "Urza's Mine" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["C"], true, false, |_| {});
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Urza's Power Plant");
                plus(f, 0, "battlefield", "Urza's Tower");
            });
            resolve_mana(&g, id, &["CC"], true, false, |_| {});
        }
        "Urza's Power Plant" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["C"], true, false, |_| {});
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Urza's Mine");
                plus(f, 0, "battlefield", "Urza's Tower");
            });
            resolve_mana(&g, id, &["CC"], true, false, |_| {});
        }
        "Urza's Tower" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["C"], true, false, |_| {});
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Urza's Mine");
                plus(f, 0, "battlefield", "Urza's Power Plant");
            });
            resolve_mana(&g, id, &["CCC"], true, false, |_| {});
        }
        "Diamond Kaleidoscope" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let mut g = z.after;
            until(&mut g, |h| {
                h.turn > 5 && h.active == A && h.step == Step::Main1 && quiet(h)
            });
            let token = *g
                .battlefield
                .iter()
                .find(|&&o| g.obj(o).token && g.characteristics(o).types.has_subtype("Prism"))
                .unwrap();
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], false, false, |h| {
                assert!(!h.battlefield.contains(&token));
            });
        }
        "Gilded Goose" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 0);
            let mut g = z.after;
            until(&mut g, |h| {
                h.turn > 5 && h.active == A && h.step == Step::Main1 && quiet(h)
            });
            let token = *g
                .battlefield
                .iter()
                .find(|&&o| g.obj(o).token && g.characteristics(o).types.has_subtype("Food"))
                .unwrap();
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |h| {
                assert!(!h.battlefield.contains(&token));
            });
        }
        "Agility Bobblehead" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |_| {});
        }
        "Endrider Catalyzer" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            max_speed(&mut g, db);
            resolve_mana(&g, id, &["RR"], true, false, |_| {});
        }
        "Muraganda Raceway" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            max_speed(&mut g, db);
            resolve_mana(&g, id, &["C", "CC"], true, false, |_| {});
        }
        "Gnarlroot Trapper" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["G"], true, true, |h| {
                assert_eq!(h.player(A).life, 39);
            });
        }
        "Grand Architect" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["CC"], false, true, |h| {
                assert!(h.obj(id).tapped);
            });
        }
        "Helga, Skittish Seer" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "P1P1", 1);
            resolve_mana(&g, id, &["WW", "UU", "BB", "RR", "GG"], true, true, |_| {});
        }
        "Titans' Nest" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            resolve_mana(&g, id, &["C"], false, true, |h| {
                assert_eq!(g.player(A).graveyard.len(), h.player(A).graveyard.len() + 1);
                assert_eq!(h.player(A).exile.len(), 1);
            });
        }
        _ => follow::mana(db,n),
    }
}
pub(super) fn entry_search(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Abzan Monument" => {
            search(db, n, &["Plains", "Swamp", "Forest"]);
        }
        "Jeskai Monument" => {
            search(db, n, &["Island", "Mountain", "Plains"]);
        }
        "Mardu Monument" => {
            search(db, n, &["Mountain", "Plains", "Swamp"]);
        }
        "Sultai Monument" => {
            search(db, n, &["Swamp", "Forest", "Island"]);
        }
        _ => {}
    }
}
