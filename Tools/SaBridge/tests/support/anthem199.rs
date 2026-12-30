//! Scope controls use independent printed costs and types. Remove the real
//! source with Boomerang and compare the same objects, including their counters.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword, Keyword::*},
    CardDb,
};
use std::sync::Arc;
const B: PlayerId = PlayerId(1);
const SUBJECT: &str = "Scope subject";
const CONTROL: &str = "Scope control";
const EXTRA: &str = "Scope entrant";

fn exact(g: &Game, id: ObjectId, p: i32, t: i32, keys: &[Keyword], name: &str) {
    let view = g.card_view(id);
    assert_eq!(
        (view.power, view.toughness),
        (Some(p), Some(t)),
        "{name} on {} {:?}",
        view.name,
        g.obj(id).controller
    );
    assert_eq!(
        view.keywords.len(),
        keys.len(),
        "{name} {} {:?}",
        view.name,
        view.keywords
    );
    for k in keys {
        assert!(
            view.keywords.contains(k),
            "{name} missing {k:?} on {}",
            view.name
        )
    }
}
fn sample(db: &mut CardDb, n: &str, cost: &str, types: &str) {
    db.add_custom_card(&format!("Name:{n}\nManaCost:{cost}\nTypes:{types}\nPT:8/8"));
}
fn by(g: &Game, who: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == who && g.obj(id).card.name == n)
        .expect(n)
}
fn bounce(g: &mut Game, id: ObjectId) {
    cast(g, "Boomerang", vec![Target::Object(id)]);
    resolve(g);
    assert!(!g.battlefield.contains(&id))
}
pub(super) fn verify(db: &mut CardDb, n: &str) {
    let (cost, types) = match n {
        "Knight of New Alara" => ("G W U", "Creature Elf"),
        "Light from Within" => ("1 W W W", "Creature Knight"),
        "Coat of Arms" => ("R", "Creature Goblin Warrior"),
        "Common Cause" => ("W U", "Creature Human"),
        _ => ("G", "Creature Elf"),
    };
    sample(db, SUBJECT, cost, types);
    sample(
        db,
        CONTROL,
        "2",
        if n == "Common Cause" {
            "Artifact Creature Construct"
        } else {
            "Creature Rat"
        },
    );
    let (entrant, subtypes) = match n {
        "Coat of Arms" => ("R", "Creature Goblin Wizard"),
        "Knight of New Alara" => ("W G", "Creature Human"),
        "Light from Within" => ("W", "Creature Human"),
        "Common Cause" => ("R", "Creature Goblin"),
        _ => ("G", "Creature Human"),
    };
    sample(db, EXTRA, entrant, subtypes);
    let mut field = vec![
        n, SUBJECT, "Island", "Island", "Island", "Island", "Plains", "Mountain", "Forest",
    ];
    if n != "Deadly Wanderings" {
        field.push(CONTROL)
    }
    let their_subject = if n == "Common Cause" {
        sample(db, "Green white", "W G", "Creature Warrior");
        "Green white"
    } else {
        SUBJECT
    };
    let fixture = json!({"name":n,"players":[
 {"battlefield":field,"hand":["Boomerang","Boomerang",EXTRA],"library":["Forest","Island"]},
 {"battlefield":[their_subject],"library":["Island","Swamp"]}],
 "start":{"turn":4,"active":0,"phase":"main1"}});
    let mut g = scenario::build(db, &serde_json::from_value(fixture).unwrap()).unwrap();
    let src = by(&g, A, n);
    let own = by(&g, A, SUBJECT);
    let other = by(&g, B, their_subject);
    let countered = matches!(n, "Clamavus" | "Sigarda's Summons");
    let mut late = None;
    let solo = |g: &Game| {
        exact(g, own, 10, 8, &[Deathtouch, Lifelink], n);
        exact(g, other, 8, 8, &[], n)
    };
    match n {
        "Corrupted Key" => {
            for tapped in [false, true, false, true] {
                Arc::make_mut(&mut g.objects[src.0 as usize]).tapped = tapped;
                g.refresh();
                let keys: &[Keyword] = if tapped { &[Menace, Deathtouch] } else { &[] };
                exact(&g, own, 8, 8, keys, n);
                exact(&g, by(&g, A, CONTROL), 8, 8, keys, n);
                exact(&g, other, 8, 8, &[], n);
            }
        }
        "Deadly Wanderings" => {
            solo(&g);
            cast(&mut g, EXTRA, vec![]);
            resolve(&mut g);
            let id = by(&g, A, EXTRA);
            for c in [own, other, id] {
                exact(&g, c, 8, 8, &[], n)
            }
            bounce(&mut g, id);
            solo(&g)
        }
        "Clamavus" | "Sigarda's Summons" => {
            for c in [own, other] {
                exact(&g, c, 8, 8, &[], n);
                Arc::make_mut(&mut g.objects[c.0 as usize])
                    .counters
                    .insert(CounterKind::P1P1, 2);
            }
            g.refresh();
            let angel = n == "Sigarda's Summons";
            if angel {
                exact(&g, own, 6, 6, &[Flying], n)
            } else {
                exact(&g, own, 12, 12, &[], n)
            }
            exact(&g, other, 10, 10, &[], n);
            let plain = by(&g, A, CONTROL);
            exact(&g, plain, 8, 8, &[], n);
            for c in [own, other, plain] {
                assert_eq!(
                    g.characteristics(c).types.has_subtype("Angel"),
                    angel && c == own
                )
            }
        }
        "Knight of New Alara" | "Light from Within" | "Coat of Arms" => {
            let coat = n == "Coat of Arms";
            let initial = if coat { 9 } else { 11 };
            exact(&g, own, initial, initial, &[], n);
            let opp = if coat { 9 } else { 8 };
            exact(&g, other, opp, opp, &[], n);
            if n == "Knight of New Alara" {
                exact(&g, src, 2, 2, &[], n)
            }
            cast(&mut g, EXTRA, vec![]);
            resolve(&mut g);
            let id = by(&g, A, EXTRA);
            late = Some(id);
            // The two Warriors share two subtypes and count each other only once.
            let p = if coat { 10 } else { 11 };
            let q = if coat { 10 } else { 8 };
            let e = if n == "Light from Within" { 9 } else { 10 };
            exact(&g, own, p, p, &[], n);
            exact(&g, other, q, q, &[], n);
            exact(&g, id, e, e, &[], n);
            exact(&g, by(&g, A, CONTROL), 8, 8, &[], n)
        }
        "Common Cause" => {
            let both = |g: &Game, p| {
                for c in [own, other] {
                    exact(g, c, p, p, &[], n)
                }
                exact(g, by(g, A, CONTROL), 8, 8, &[], n)
            };
            both(&g, 10);
            cast(&mut g, EXTRA, vec![]);
            resolve(&mut g);
            let id = by(&g, A, EXTRA);
            both(&g, 8);
            exact(&g, id, 8, 8, &[], n);
            bounce(&mut g, id);
            both(&g, 10)
        }
        _ => panic!("unhandled scope {n}"),
    }
    bounce(&mut g, src);
    let base = if countered { 10 } else { 8 };
    for c in [own, other] {
        exact(&g, c, base, base, &[], n);
        assert!(!g.characteristics(c).types.has_subtype("Angel"))
    }
    if n != "Deadly Wanderings" {
        exact(&g, by(&g, A, CONTROL), 8, 8, &[], n)
    }
    if let Some(c) = late {
        exact(&g, c, 8, 8, &[], n)
    }
}
