//! Attack triggers with separate four-player and two-player combat checks.
use super::*;
fn ready_for_combat(t: &mut Test, id: ObjectId) {
    std::sync::Arc::make_mut(&mut t.g.objects[id.0 as usize]).controlled_since = 0;
    t.g.refresh();
}
fn counters(t: &mut Test, id: ObjectId, kind: &str, n: i32) {
    std::sync::Arc::make_mut(&mut t.g.objects[id.0 as usize])
        .counters
        .insert(mtg_engine::card::CounterKind::Named(kind.into()), n);
    t.g.refresh();
}
pub(super) fn check(initial: &mut Test, n: &str, db: &mut mtg_engine::CardDb) {
    if !matches!(
        n,
        "Agrus Kos, Spirit of Justice"
            | "Assaultron Dominator"
            | "Assimilation Assessor"
            | "Azor, the Lawbringer"
            | "Borg Cube"
            | "Bruse Tarl, Roving Rancher"
            | "Círdan the Shipwright"
            | "Elenda and Azor"
            | "Eluge, the Shoreless Sea"
            | "Forgehammer Centurion"
            | "Highway Reaver"
            | "Human Torch"
            | "Imprison"
            | "Jon Irenicus, Shattered One"
            | "Lurker in the Deep"
            | "Myr Battlesphere"
            | "Nihiloor"
            | "Ogre Chitterlord"
            | "Olinda the Oblivious"
            | "Omnivorous Flytrap"
            | "Omo, Queen of Vesuva"
            | "Oracle of the Alpha"
            | "Ravenloft Adventurer"
            | "Rottenmouth Viper"
            | "Sanctuary Warden"
            | "Sheoldred's Assimilator"
            | "Sludge Monster"
            | "Super-Adaptoid"
            | "The Borg Queen"
            | "The Thing"
            | "The War Doctor"
            | "The Wise Mothman"
            | "Urborg Scavengers"
            | "Urza's Construction Drone"
            | "Xolatoyac, the Smiling Flood"
            | "_____ _____ Rocketship"
    ) {
        return;
    }
    let mut t = initial.clone();
    match n {
        "Agrus Kos, Spirit of Justice" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            t.attack(x);
            t.has(y, "Menace");
        }
        "Assaultron Dominator" => {
            let m = t.add(db, A, MEM, Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            t.attack(m);
            t.ctr(m, 1);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Assimilation Assessor" => {
            let y = t.add(db, B, BEAR, Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            t.check(t.last(y), Exile);
            let x = t.last(q);
            ready_for_combat(&mut t, x);
            t.attack(x);
            let z = t.last(y);
            t.still(z);
            assert_eq!(t.g.obj(z).controller, A);
            t.ctr(z, 1);
        }
        "Azor, the Lawbringer" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            t.attack(x);
            assert_eq!((t.hand(A), t.hp(A)), (2, 42));
        }
        "Borg Cube" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            counters(&mut t, x, "CHARGE", 12);
            t.aim = O(y);
            t.attack(x);
            t.check(t.last(y), Exile);
        }
        "Bruse Tarl, Roving Rancher" => {
            let x = t.add(db, A, n, Battlefield);
            t.attack(x);
            t.tokens("Ox", 1);
            assert_eq!(t.lib(A), 29);
        }
        "Círdan the Shipwright" => {
            let x = t.add(db, A, n, Battlefield);
            t.attack(x);
            assert_eq!(
                t.g.players.iter().map(|p| p.hand.len()).sum::<usize>(),
                t.g.players.len()
            );
        }
        "Elenda and Azor" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            t.attack(x);
            assert_eq!(t.hand(A), 2);
        }
        "Eluge, the Shoreless Sea" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, F, Battlefield);
            t.aim = O(f);
            t.attack(x);
            t.ctr(f, 1);
            assert!(t.g.chars(f).types.has_subtype("Island"));
        }
        "Forgehammer Centurion" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, BAL, Battlefield);
            counters(&mut t, x, "OIL", 2);
            t.aim = O(z);
            t.attack(x);
            t.ctr(x, 0);
            assert!(!t.blocks(x, z));
        }
        "Highway Reaver" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Graveyard);
            t.attack(x);
            assert!(!t.g.perpetual_effects_on(y).is_empty());
        }
        "Human Torch" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(B), 37);
            for p in t.g.opponents(A) {
                assert_eq!(t.hp(p), 37);
            }
            assert_eq!(t.spell_mana(), 5);
        }
        "Imprison" => {
            let y = t.add(db, A, BEAR, Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            t.hit(y);
            t.tap(y, true);
            assert_eq!(t.hp(B), 40);
            t.still(t.last(q));
        }
        "Jon Irenicus, Shattered One" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            t.aim = O(y);
            t.end();
            assert_eq!(t.g.obj(y).controller, B);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            let defender = if t.g.players.len() > 2 {
                PlayerId(2)
            } else {
                A
            };
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, P(defender))],
            });
            assert_eq!(t.hand(A), 1);
        }
        "Lurker in the Deep" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Library);
            t.attack(x);
            t.check(t.last(y), Hand);
        }
        "Myr Battlesphere" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Silver Myr", Battlefield);
            t.attack(x);
            t.tap(y, true);
            assert_eq!(t.pow(x), 5);
            assert_eq!(t.hp(B), 39);
        }
        "Nihiloor" => {
            let y = t.add(db, A, BAL, Battlefield);
            let z = t.add(db, B, MEM, Battlefield);
            t.prefer = BAL;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            assert_eq!(t.g.obj(z).controller, A);
            ready_for_combat(&mut t, z);
            t.attack(z);
            t.life(42, 38);
        }
        "Ogre Chitterlord" => {
            let x = t.add(db, A, n, Battlefield);
            t.attack(x);
            t.tokens("Rat", 2);
        }
        "Olinda the Oblivious" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, BAL, Battlefield);
            t.attack(x);
            t.ctr(z, 1);
        }
        "Omnivorous Flytrap" => {
            let x = t.add(db, A, n, Battlefield);
            for card in [MEM, F, SH] {
                t.add(db, A, card, Graveyard);
            }
            t.attack(x);
            t.ctr(x, 2);
        }
        "Omo, Queen of Vesuva" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, F, Battlefield);
            t.aim = O(f);
            t.attack(x);
            t.ctr(f, 1);
        }
        "Oracle of the Alpha" => {
            let x = t.add(db, A, n, Battlefield);
            let top = *t.g.player(A).library.last().unwrap();
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.submit(Action::DeclareAttackers {
                attackers: vec![(x, P(B))],
            });
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::Arrange {
                        purpose: Purpose::Scry,
                        ..
                    }
                )
            });
            t.run(Action::Arrange {
                piles: vec![vec![], vec![top]],
            });
            assert_eq!(t.g.player(A).library[0], top);
        }
        "Ravenloft Adventurer" => {
            let x = t.add(db, A, n, Battlefield);
            t.g.seat
                .completed
                .insert(A, vec!["Lost Mine of Phandelver".into()]);
            let y = t.add(db, B, BEAR, Exile);
            counters(&mut t, y, "HIT", 1);
            t.attack(x);
            assert_eq!(t.hp(B), 39);
        }
        "Rottenmouth Viper" => {
            let x = t.add(db, A, n, Battlefield);
            t.attack(x);
            t.ctr(x, 1);
            for p in t.g.opponents(A) {
                assert_eq!(t.hp(p), 36);
            }
        }
        "Sanctuary Warden" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            counters(&mut t, y, "CHARGE", 1);
            t.attack(x);
            t.ctr(y, 0);
            t.tokens("Citizen", 1);
            assert_eq!(t.hand(A), 1);
        }
        "Sheoldred's Assimilator" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Graveyard);
            t.attack(x);
            t.check(t.last(y), Exile);
            assert_eq!(t.lib(A), 31);
        }
        "Sludge Monster" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, BAL, Battlefield);
            t.attack(x);
            t.ctr(z, 1);
            t.pt(z, 2, 2);
        }
        "Super-Adaptoid" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, DRAKE, Battlefield);
            t.aim = O(y);
            t.attack(x);
            t.has(x, "Flying");
        }
        "The Borg Queen" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, BEAR, Library);
            t.attack(x);
            let k = t.last(z);
            t.still(k);
            assert_eq!(t.g.obj(k).controller, A);
        }
        "The Thing" => {
            let x = t.add(db, A, n, Battlefield);
            counters(&mut t, x, "CHARGE", 2);
            t.aim = O(x);
            t.attack(x);
            t.ctr(x, 4);
        }
        "The War Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            counters(&mut t, x, "TIME", 2);
            t.attack(x);
            assert_eq!(t.hp(B), 38);
        }
        "The Wise Mothman" => {
            let x = t.add(db, A, n, Battlefield);
            t.attack(x);
            for p in t.g.opponents(A).into_iter().chain([A]) {
                assert_eq!(t.g.player(p).counters.values().sum::<i32>(), 1);
            }
        }
        "Urborg Scavengers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Graveyard);
            t.attack(x);
            t.check(t.last(y), Exile);
            t.ctr(x, 1);
        }
        "Urza's Construction Drone" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Urza's Mine", Library);
            t.attack(x);
            t.check(t.last(y), Hand);
        }
        "Xolatoyac, the Smiling Flood" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, F, Battlefield);
            t.aim = O(f);
            t.attack(x);
            t.ctr(f, 1);
            assert!(t.g.chars(f).types.has_subtype("Island"));
        }
        "_____ _____ Rocketship" => {
            let y = t.add(db, A, BEAR, Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            ready_for_combat(&mut t, x);
            t.act(x);
            t.prefer = "J";
            t.attack(x);
            t.pt(x, 3, 4);
        }
        _ => unreachable!(),
    }
}
