//! Compare both controllers, a nonmatching permanent and the same board
//! after the source leaves. Only the independent sample creatures are synthetic.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword, Keyword::*},
    mana::Color,
    DevOp, Zone,
};
use std::sync::Arc;
const B: PlayerId = PlayerId(1);
const PLAIN: &str = "Scope control";
const SAMPLE: &str = "Scope sample";
const GEAR: &str = "Scope gear";
const AURA: &str = "Scope aura";

fn fixture(db: &mut mtg_engine::CardDb, n: &str) -> (Game, ObjectId, ObjectId, ObjectId, ObjectId) {
    let (cost, types, k) = match n {
        "Crovax, Ascendant Hero" | "Righteous War" => ("W", "Creature Human", ""),
        "Lord of the Undead" | "Hancock, Ghoulish Mayor" => ("B", "Creature Zombie", ""),
        "Iron Man, Modern Marvel"
        | "Urza, Chief Artificer"
        | "Workshop Elders"
        | "One, Borg Evolved" => ("2", "Artifact Creature Construct", ""),
        "Murmuration" => ("U", "Creature Bird", ""),
        "Cynette, Jelly Drover"
        | "Chaosphere"
        | "Gravitational Shift"
        | "Archetype of Imagination" => ("U", "Creature Drake", "K:Flying"),
        "Deranged Hermit" => ("G", "Creature Squirrel", ""),
        "Sylvan Anthem" | "Bellowing Tanglewurm" => ("G", "Creature Beast", ""),
        "Armament Master" => ("W", "Creature Kor", ""),
        "Eladamri, Lord of Leaves" => ("G", "Creature Elf", ""),
        "Favor of the Mighty" => ("8", "Creature Giant", ""),
        "Flowering of the White Tree"
        | "Guardian Augmenter"
        | "The Dilu Horse"
        | "Skyhunter Strike Force" => ("W", "Legendary Creature Human", ""),
        "Raksha Golden Cub" => ("W", "Creature Cat", ""),
        _ => ("2", "Creature Human", ""),
    };
    db.add_custom_card(&format!(
        "Name:{SAMPLE}\nManaCost:{cost}\nTypes:{types}\nPT:8/8\n{k}"
    ));
    db.add_custom_card("Name:Scope control\nManaCost:B\nTypes:Creature Rat\nPT:8/8");
    db.add_custom_card("Name:Scope gear\nManaCost:1\nTypes:Artifact Equipment\nK:Equip:1");
    db.add_custom_card("Name:Scope aura\nManaCost:W\nTypes:Enchantment Aura\nK:Enchant:Creature");
    let mut field = vec![PLAIN, "Island", "Island", "Forest", "Plains", "Plains"];
    if n != "Wonder" {
        field.push(n)
    }
    let commander = matches!(
        n,
        "Guardian Augmenter" | "The Dilu Horse" | "Skyhunter Strike Force"
    );
    if !commander {
        field.push(SAMPLE)
    }
    if matches!(
        n,
        "Armament Master" | "Heavenly Blademaster" | "Raksha Golden Cub" | "Stone Haven Outfitter"
    ) {
        field.push(GEAR)
    }
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":n,"players":[
        {"battlefield":field,"hand":["Boomerang",AURA],"library":["Swamp","Island"],"graveyard":if n=="Wonder"{vec![n]}else{vec![]}},
        {"battlefield":[SAMPLE],"library":["Forest","Forest"]}],
        "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let find = |g: &Game, name: &str, who| {
        *g.battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == name && g.obj(c).controller == who)
            .expect(name)
    };
    let src = if n == "Wonder" {
        g.player(A).graveyard[0]
    } else {
        find(&g, n, A)
    };
    let control = find(&g, PLAIN, A);
    if commander {
        let c = g.add_commander(A, db.get(SAMPLE).unwrap());
        g.submit(A, Action::cast(c, vec![])).unwrap();
        resolve(&mut g);
    }
    let own = find(&g, SAMPLE, A);
    let other = find(&g, SAMPLE, B);
    if matches!(n, "Syr Armont, the Redeemer" | "Greater Auramancy") {
        cast(&mut g, AURA, vec![Target::Object(own)]);
        resolve(&mut g);
        assert_eq!(g.obj(find(&g, AURA, A)).attached_to, Some(own));
    }
    if field.contains(&GEAR) {
        let gear = find(&g, GEAR, A);
        let host = if n == "Stone Haven Outfitter" {
            own
        } else {
            src
        };
        Arc::make_mut(&mut g.objects[gear.0 as usize]).attached_to = Some(host);
    }
    match n {
        "Hexgold Hoverwings" => {
            Arc::make_mut(&mut g.objects[src.0 as usize]).attached_to = Some(own)
        }
        "Hancock, Ghoulish Mayor" => {
            Arc::make_mut(&mut g.objects[src.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 2);
        }
        "Cathedral Acolyte"
        | "Emil, Vastlands Roamer"
        | "Gallia, the Merrymaker"
        | "Kodama of the West Tree"
        | "Nev, the Practical Dean"
        | "McCoy, Not a Bricklayer"
        | "Envoy of the Ancestors" => {
            for x in [own, other] {
                Arc::make_mut(&mut g.objects[x.0 as usize])
                    .counters
                    .insert(CounterKind::P1P1, 1);
            }
        }
        "Combine Chrysalis"
        | "Mite Overseer"
        | "Prava of the Steel Legion"
        | "Dramatic Finale"
        | "Gothmog, Morgul Lieutenant"
        | "Leyline of the Meek" => {
            for x in [own, other] {
                Arc::make_mut(&mut g.objects[x.0 as usize]).token = true;
            }
        }
        _ => (),
    }
    g.refresh();
    if n == "Ohran Frostfang" {
        advance(&mut g, |h| {
            matches!(h.pending(), Decision::DeclareAttackers { .. })
        });
        assert!(!g.card_view(own).keywords.contains(&Deathtouch));
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(own, Target::Player(B))],
            },
        )
        .unwrap();
    }
    if n == "Oak Street Innkeeper" {
        for x in [own, other] {
            g.dev(DevOp::Tap {
                card: x,
                tapped: true,
            })
            .unwrap();
        }
        assert!(!g.card_view(own).keywords.contains(&Hexproof));
        advance(&mut g, |h| {
            h.active == B && matches!(h.pending(), Decision::Priority { .. })
        });
        if g.pending().player() == Some(B) {
            g.submit(B, Action::Pass).unwrap();
        }
    }
    (g, src, own, other, control)
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..100 {
        if done(g) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("{:?}", g.pending())
}
fn expectation(n: &str, mine: bool, sample: bool) -> (i32, i32, Vec<Keyword>) {
    use Color::*;
    let ward = |amount: &str| Ward(mtg_engine::card::Cost::parse(amount).unwrap());
    let none = (0, 0, vec![]);
    let any = match n {
        "Crovax, Ascendant Hero" => {
            return if sample {
                (1, 1, vec![])
            } else {
                (-1, -1, vec![])
            }
        }
        "Ethereal Absolution" => {
            return if mine {
                (1, 1, vec![])
            } else {
                (-1, -1, vec![])
            }
        }
        "Elesh Norn, Grand Cenobite" => {
            return if mine {
                (2, 2, vec![])
            } else {
                (-2, -2, vec![])
            }
        }
        "Lord of the Undead" | "Deranged Hermit" | "Leyline of the Meek" => {
            return if sample { (1, 1, vec![]) } else { none }
        }
        "Eladamri, Lord of Leaves" => {
            return if sample {
                (0, 0, vec![Landwalk("Forest".into()), Shroud])
            } else {
                none
            }
        }
        "Gravitational Shift" => {
            return if sample {
                (2, 0, vec![])
            } else {
                (-2, 0, vec![])
            }
        }
        "Chaosphere" => return if sample { none } else { (0, 0, vec![Reach]) },
        "Favor of the Mighty" => {
            return if sample {
                (
                    0,
                    0,
                    vec![
                        Protection(W),
                        Protection(U),
                        Protection(B),
                        Protection(R),
                        Protection(G),
                    ],
                )
            } else {
                none
            }
        }
        "Archetype of Imagination" => return if mine { (0, 0, vec![Flying]) } else { none },
        "Spear of Heliod" | "Bard's Company" | "Heavenly Blademaster" => (1, 1, vec![]),
        "Dragonlord Kolaghan" => (0, 0, vec![Haste]),
        "Wonder" => (0, 0, vec![Flying]),
        "Nahiri's Resolve" => (1, 0, vec![Haste]),
        "Surrak and Goreclaw" => (0, 0, vec![Trample]),
        "Vela the Night-Clad" => (0, 0, vec![Intimidate]),
        "Heartless Summoning" => (-1, -1, vec![]),
        "Skyhunter Strike Force" => (0, 0, vec![Melee]),
        "Star Whale" => (0, 0, vec![ward("2")]),
        "Flowering of the White Tree" if !sample => (1, 1, vec![]),
        "Righteous War" if !sample => (0, 0, vec![Protection(W)]),
        _ if !sample => return none,
        "Cathedral Acolyte" => (0, 0, vec![ward("1")]),
        "Combine Chrysalis" | "Workshop Elders" => (0, 0, vec![Flying]),
        "Emil, Vastlands Roamer" | "Kodama of the West Tree" | "Nev, the Practical Dean" => {
            (0, 0, vec![Trample])
        }
        "Gallia, the Merrymaker" => (0, 0, vec![Haste]),
        "Mite Overseer" => (1, 0, vec![FirstStrike]),
        "Prava of the Steel Legion" => (1, 4, vec![]),
        "Iron Man, Modern Marvel"
        | "Cynette, Jelly Drover"
        | "Dramatic Finale"
        | "Stone Haven Outfitter"
        | "Sylvan Anthem"
        | "Syr Armont, the Redeemer" => (1, 1, vec![]),
        "Murmuration" => (1, 1, vec![Vigilance]),
        "Ohran Frostfang" | "Gothmog, Morgul Lieutenant" => (0, 0, vec![Deathtouch]),
        "Urza, Chief Artificer" => (0, 0, vec![Menace]),
        "McCoy, Not a Bricklayer" | "Envoy of the Ancestors" => (0, 0, vec![Lifelink]),
        "Armament Master" | "Hancock, Ghoulish Mayor" => (2, 2, vec![]),
        "Bellowing Tanglewurm" => (0, 0, vec![Intimidate]),
        "Flowering of the White Tree" => (2, 1, vec![ward("1")]),
        "Greater Auramancy" => (0, 0, vec![Shroud]),
        "Guardian Augmenter" => (2, 2, vec![Hexproof]),
        "Hexgold Hoverwings" => (1, 0, vec![Flying]),
        "Oak Street Innkeeper" => (0, 0, vec![Hexproof]),
        "One, Borg Evolved" => (
            0,
            0,
            vec![Flying, DoubleStrike, Vigilance, Menace, Lifelink, ward("2")],
        ),
        "Raksha Golden Cub" => (2, 2, vec![DoubleStrike]),
        "Righteous War" => (0, 0, vec![Protection(B)]),
        "The Dilu Horse" => (0, 0, vec![Horsemanship]),
        _ => panic!("unknown anthem {n}"),
    };
    if mine {
        any
    } else {
        none
    }
}
pub(super) fn verify(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, src, own, other, control) = fixture(db, n);
    for live in [true, false] {
        if !live {
            if n == "Wonder" {
                g.dev(DevOp::Move {
                    card: src,
                    zone: Zone::Exile,
                    bottom: false,
                })
                .unwrap();
                assert!(g.player(A).graveyard.is_empty());
            } else {
                cast(&mut g, "Boomerang", vec![Target::Object(src)]);
                advance(&mut g, |h| {
                    h.stack.is_empty() && matches!(h.pending(), Decision::Priority { .. })
                });
                assert!(!g.battlefield.contains(&src), "{n}");
            }
        }
        for id in [own, other, control] {
            let sample = id != control;
            let (dp, dt, keys) = expectation(n, id != other, sample);
            let base = 8 + g
                .obj(id)
                .counters
                .get(&CounterKind::P1P1)
                .copied()
                .unwrap_or(0);
            check(
                &g,
                id,
                (base, base),
                if live { (dp, dt) } else { (0, 0) },
                n,
            );
            let mut expected = if live { keys } else { vec![] };
            if sample
                && (matches!(
                    n,
                    "Cynette, Jelly Drover" | "Chaosphere" | "Gravitational Shift"
                ) || n == "Archetype of Imagination" && (!live || id == own))
            {
                expected.push(Flying);
            }
            let card = g.card_view(id);
            assert_eq!(
                card.keywords.len(),
                expected.len(),
                "{n} {:?} live={live} {:?}",
                id,
                card.keywords
            );
            for k in expected {
                assert!(card.keywords.contains(&k), "{n} {k:?}")
            }
        }
    }
}
