//! Additional counter branches on the same two- and four-seat fixtures.
//! Keep the primary trigger scenario independent from the counter event.
use super::*;
use mtg_engine::card::CounterKind as C;
fn count(t: &Test, x: ObjectId, k: C) -> i32 {
    t.still(x);
    t.g.obj(x).counters.get(&k).copied().unwrap_or(0)
}
fn growth(t: &Test, x: ObjectId, num: i32) {
    assert_eq!(count(t, x, C::P1P1), num);
}
pub(super) fn check(base: &mut Test, n: &str, db: &mut mtg_engine::CardDb) {
    if !matches!(
        n,
        "Emptiness"
            | "Grizzlegom, Hurloon Hero"
            | "Jared Carthalion, True Heir"
            | "Kalamax, the Stormsire"
            | "Kang, Suspicious Captain"
            | "Kathril, Aspect Warper"
            | "Mirelurk Queen"
            | "Riku of Many Paths"
            | "Slippery Bogbonder"
            | "The Wise Mothman"
            | "Tyvar the Bellicose"
            | "Vitu-Ghazi Inspector"
            | "Wee Champion"
            | "Wiitigo"
            | "Zuko, Conflicted"
    ) {
        return;
    }
    let mut t = base.clone();
    match n {
        "Emptiness" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.g.dev(mtg_engine::DevOp::Mana {
                player: A,
                colors: vec![2],
                amount: 6,
            })
            .unwrap();
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            assert_eq!(count(&t, z, C::M1M1), 3);
            t.pt(z, 1, 1);
        }
        "Grizzlegom, Hurloon Hero" => {
            let x = t.add(db, A, n, Battlefield);
            growth(&t, x, 0);
            t.group(&[x]);
            growth(&t, x, 4);
        }
        "Jared Carthalion, True Heir" => {
            db.add_custom_card("Name:Crest Coronation\nManaCost:0\nTypes:Sorcery\nA:SP$ BecomeMonarch | Defined$ You\nOracle:\n");
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Crest Coronation", Hand);
            t.cast(y);
            let q = t.add(db, A, SH, Hand);
            t.spell(q, O(x));
            growth(&t, x, 2);
            assert_eq!(t.g.obj(x).damage, 0);
        }
        "Kalamax, the Stormsire" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            growth(&t, x, 0);
            for _ in 0..2 {
                let q = t.add(db, A, SH, Hand);
                t.spell(q, P(B));
                growth(&t, x, 1);
            }
        }
        "Kang, Suspicious Captain" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.aim = O(y);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            // Goad requires a different defending player when one is available.
            let defender = if t.g.opponents(B).len() > 1 {
                PlayerId(2)
            } else {
                A
            };
            t.run(Action::DeclareAttackers {
                attackers: vec![(z, P(defender))],
            });
            growth(&t, y, 1);
            growth(&t, x, 0);
        }
        "Kathril, Aspect Warper" => {
            for flying in [false, true] {
                let mut t = t.clone();
                if flying {
                    t.add(db, A, "Wind Drake", Graveyard);
                }
                let y = t.add(db, A, MEM, Battlefield);
                t.aim = O(y);
                let q = t.add(db, A, n, Hand);
                t.cast(q);
                growth(&t, t.last(q), i32::from(flying));
                assert_eq!(t.kw(y, "Flying"), flying);
            }
        }
        "Mirelurk Queen" | "The Wise Mothman" => {
            db.add_custom_card("Name:Crest Mill\nManaCost:0\nTypes:Sorcery\nA:SP$ Mill | Defined$ You | NumCards$ 1\nOracle:\n");
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            t.aim = O(y);
            let dst = if n == "Mirelurk Queen" { x } else { y };
            for card in [F, BEAR] {
                t.add(db, A, card, Library);
                let q = t.add(db, A, "Crest Mill", Hand);
                t.cast(q);
                growth(&t, dst, i32::from(card == BEAR));
            }
        }
        "Riku of Many Paths" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            let q = t.add(db, A, "Boros Charm", Hand);
            t.free(q);
            growth(&t, x, 1);
            t.has(x, "Trample");
        }
        "Slippery Bogbonder" => {
            let y = t.add(db, A, BEAR, Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            t.has(y, "Hexproof");
            t.ctr(y, 1);
        }
        "Tyvar the Bellicose" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Llanowar Elves", Battlefield);
            let a =
                t.g.legal_mana_actions(A, &|id| id == y)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(a);
            growth(&t, y, 1);
            growth(&t, x, 0);
        }
        "Vitu-Ghazi Inspector" => {
            let y = t.add(db, A, BEAR, Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            for _ in 0..2 {
                t.add(db, A, "Rumbling Baloth", Graveyard);
            }
            let a = t
                .legal(q)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(a);
            growth(&t, y, 1);
            growth(&t, t.last(q), 0);
        }
        "Wee Champion" => {
            let x = t.add(db, A, n, Battlefield);
            let sticker = &mut t.g.seat.sticker_sheets.get_mut(&A).unwrap()[0][0].spec;
            sticker.kind = mtg_engine::card::seat::StickerKind::Art;
            sticker.word = None;
            let y = t.add(db, A, "Roxi, Publicist to the Stars", Hand);
            t.cast(y);
            growth(&t, x, 1);
        }
        "Wiitigo" => {
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(C::P1P1, 6);
            t.g.refresh();
            let y = t.add(db, B, BEAR, Battlefield);
            t.group(&[x]);
            t.block(y, x);
            t.up();
            growth(&t, x, 7);
        }
        "Zuko, Conflicted" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.next();
            growth(&t, x, 1);
        }
        _ => unreachable!(),
    }
}
