//! Supplemental token branches on independent copies of the trigger fixtures.
use super::*;

fn treasures(t: &Test, p: PlayerId, count: usize) -> Vec<ObjectId> {
    let ids = t
        .all_tokens(p)
        .into_iter()
        .filter(|&i| t.kind(i, "Treasure"))
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), count, "Treasure {p:?}");
    ids
}
pub(super) fn check(base: &Test, n: &str, db: &mut mtg_engine::CardDb) {
    let mut t: Test;
    macro_rules! add {
        ($n:expr) => {
            t.add(db, A, $n, Battlefield)
        };
        ($p:expr,$n:expr) => {
            t.add(db, $p, $n, Battlefield)
        };
    }
    macro_rules! hand {
        ($n:expr) => {
            t.add(db, A, $n, Hand)
        };
    }
    macro_rules! cast {
        ($n:expr) => {{
            let c = hand!($n);
            t.cast(c);
            t.last(c)
        }};
    }
    macro_rules! murder {
        ($x:expr) => {{
            let q = hand!("Murder");
            t.spell(q, O($x));
        }};
    }
    macro_rules! more_lands {
        () => {
            for _ in 0..21 {
                add!(B, "Island");
            }
        };
    }
    match n {
        "Appa, Steadfast Guardian" => {
            t = base.clone();
            add!(n);
            let y = t.add(db, A, MEM, Library);
            cast!("Light Up the Stage");
            let q = t.last(y);
            t.check(q, Exile);
            t.free(q);
            t.token("Ally", 1, 1);
        }
        "Aragorn, the Uniter" => {
            t = base.clone();
            add!(n);
            cast!("Elite Vanguard");
            t.token("Soldier", 1, 1);
        }
        "Battle Angels of Tyr" => {
            t = base.clone();
            let x = add!(n);
            more_lands!();
            t.hit(x);
            treasures(&t, A, 1);
        }
        "Beza, the Bounding Spring" => {
            t = base.clone();
            more_lands!();
            add!(B, MEM);
            add!(B, BEAR);
            cast!(n);
            treasures(&t, A, 1);
            for v in t.tokens("Fish", 2) {
                t.pt(v, 1, 1);
            }
        }
        "Chaos Balor" => {
            t = base.clone();
            let x = add!(n);
            t.add(db, B, BEAR, Hand);
            t.group(&[x]);
            treasures(&t, A, 2);
            assert_eq!(t.hp(A), 38);
        }
        "Cult of Skaro" => {
            t = base.clone(); // The random mode is selected by the seeded game. Exercise repeated combat triggers.
            let x = add!(n);
            for _ in 0..12 {
                t.group(&[x]);
                if !t.all_tokens(A).is_empty() {
                    break;
                }
                t.next();
            }
            let k = t.token("Dalek", 3, 3);
            t.has(k, "Menace");
        }
        "Done for the Day" => {
            t = base.clone();
            add!(n);
            add!("Universal Automaton");
            t.count = Some(1);
            t.end();
            treasures(&t, A, 1);
        }
        "Faramir, Prince of Ithilien" => {
            t = base.clone();
            add!(n);
            let y = add!(B, BEAR);
            t.end();
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, P(A))],
            });
            t.phase(B, Step::End);
            for v in t.tokens("Soldier", 3) {
                t.pt(v, 1, 1);
            }
        }
        "Gluntch, the Bestower" => {
            t = base.clone();
            add!(n);
            add!(B, BEAR);
            t.end();
            assert_eq!((t.hand(A), t.hand(B)), (0, 1));
            treasures(&t, A, 0);
            treasures(&t, B, 0);
            if t.g.opponents(A).len() == 3 {
                treasures(&t, PlayerId(2), 2);
                treasures(&t, PlayerId(3), 0);
            }
        }
        "Gonti, Night Minister" => {
            t = base.clone();
            add!(n);
            let y = add!(BEAR);
            let q = t.add(db, B, MEM, Library);
            t.hit(y);
            let stolen = t.last(q);
            t.check(stolen, Exile);
            t.free(stolen);
            treasures(&t, A, 1);
        }
        "Grilka, Widowed Warrior" => {
            t = base.clone();
            let z = add!(B, "Rumbling Baloth");
            cast!(n);
            t.hit(z);
            for v in treasures(&t, A, 4) {
                t.tap(v, true);
            }
        }
        "Kobayashi Maru Scenario" => {
            t = base.clone();
            add!(n);
            t.count = Some(2);
            t.up();
            for v in t.tokens("Officer", 2) {
                t.pt(v, 1, 1);
            }
        }
        "Linvala, the Preserver" => {
            t = base.clone();
            add!(B, MEM);
            add!(B, BEAR);
            cast!(n);
            let k = t.token("Angel", 3, 3);
            t.has(k, "Flying");
        }
        "Mari, the Killing Quill" => {
            t = base.clone();
            let x = add!(n);
            let z = add!(B, "Rumbling Baloth");
            murder!(z);
            let ex = t.last(z);
            assert_eq!(t.va(ex), 1);
            let h = t.hand(A);
            t.hit(x);
            assert_eq!(t.va(ex), 0);
            assert_eq!(t.hand(A), h + 1);
            treasures(&t, A, 2);
        }
        "Oglor, Devoted Assistant" => {
            t = base.clone();
            add!(n);
            add!("Walking Corpse");
            let v = t.add(db, A, "Gravecrawler", Library);
            t.prefer = "Gravecrawler";
            t.up();
            t.check(t.last(v), Graveyard);
            t.phase(A, Step::Main1);
            let z = t.last(v);
            t.free(z);
            t.check(t.last(z), Battlefield);
            let token = t.token("Zombie", 2, 2);
            t.tap(token, true);

            t = base.clone();
            add!(n);
            let v = t.add(db, A, BEAR, Library);
            t.prefer = BEAR;
            t.up();
            t.check(t.last(v), Graveyard);
            assert_eq!(t.g.perpetual_effects_on(t.last(v)).len(), 1);
            t.phase(A, Step::Main1);
            let start = t.clone();
            for (spell, destination) in [("Zombify", Battlefield), ("Raise Dead", Hand)] {
                t = start.clone();
                let q = hand!(spell);
                t.spell(q, O(t.last(v)));
                t.check(t.last(v), destination);
                let k = t.token("Zombie", 2, 2);
                t.tap(k, true);
            }
        }
        "Riku of Many Paths" => {
            t = base.clone();
            add!(n);
            let q = hand!("Boros Charm");
            t.count = Some(2);
            t.free(q);
            let k = t.token("Bird", 1, 1);
            t.has(k, "Flying");
        }
        "Robot Domination" => {
            t = base.clone();
            let x = add!(n);
            add!("Swamp");
            add!("Swamp");
            for _ in 0..3 {
                let y = add!(BEAR);
                murder!(y);
            }
            t.check(t.last(x), Graveyard);
            for v in t.tokens("Robot", 3) {
                t.pt(v, 2, 2);
            }
        }
        "Smuggler's Share" => {
            t = base.clone();
            add!(n);
            let q = t.add(db, B, "Explosive Vegetation", Hand);
            t.phase(B, Step::Main1);
            t.cast(q);
            t.phase(B, Step::End);
            treasures(&t, A, 1);
        }
        "Sporogenesis" => {
            t = base.clone();
            add!(n);
            let y = add!(BEAR);
            t.aim = O(y);
            t.up();
            murder!(y);
            t.token("Saproling", 1, 1);
        }
        "Starforged Sword" => {
            t = base.clone();
            add!(BEAR);
            let x = hand!(n);
            let action = t
                .legal(x)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.gift_to==Some(B)))
                .unwrap();
            t.run(action);
            let ids = t.all_tokens(B);
            assert_eq!(ids.len(), 1);
            assert!(t.kind(ids[0], "Fish"));
            t.pt(ids[0], 1, 1);
            t.tap(ids[0], true);
        }
        "The Dalek Emperor" => {
            t = base.clone();
            add!(n);
            t.count = Some(1);
            t.phase(A, Step::BeginCombat);
            for v in t.tokens("Dalek", t.g.opponents(A).len()) {
                t.pt(v, 3, 3);
                t.has(v, "Menace");
            }
        }
        "The Ghoul, Gunslinger" => {
            t = base.clone();
            let x = add!(n);
            t.aim = P(A);
            murder!(x);
            treasures(&t, A, 1);
        }
        "Vaan, Street Thief" => {
            t = base.clone();
            add!(n);
            let y = add!("Merfolk Windrobber");
            t.hit(y);
            treasures(&t, A, 1);
        }
        "Visions of Phyrexia" => {
            t = base.clone();
            add!(n);
            t.end();
            let k = t.tokens("Powerstone", 1)[0];
            t.tap(k, true);
        }
        "Zurzoth, Chaos Rider" => {
            t = base.clone();
            add!(n);
            let q = hand!("Ancestral Recall");
            t.spell(q, P(B));
            t.token("Devil", 1, 1);
            t.phase(B, Step::Main1);
            t.token("Devil", 1, 1);
        }
        _ => {}
    }
}
