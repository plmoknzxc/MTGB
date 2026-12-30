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
pub(super) fn handles(name: &str) -> bool {
    matches!(
        name,
        "Angelic Field Marshal"
            | "Archon of the Wild Rose"
            | "Aven Wind Guide"
            | "Beastmaster's Magemark"
            | "Boartusk Liege"
            | "Hero of the Dunes"
            | "Infiltrator's Magemark"
            | "Keldon Strike Team"
            | "Kratos, God of War"
            | "Long-Lost Lances"
            | "Marchesa, the Black Rose"
            | "Myr Matrix"
            | "Scion of Oona"
            | "Sentinel Sarah Lyons"
            | "Sphere Grid"
            | "Tam, Mindful First-Year"
            | "The Flesh Is Weak"
            | "Thraben Doomsayer"
            | "Thunderfoot Baloth"
            | "Zagras, Thief of Heartbeats"
    )
}
fn next_turn(g: &mut Game) {
    let turn = g.turn;
    for _ in 0..96 {
        if turn != g.turn && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("turn did not change")
}
fn target(g: &Game, who: PlayerId, spell: &str, id: ObjectId) -> bool {
    let card = *g
        .player(who)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == spell)
        .unwrap();
    g.check_action(who, &Action::cast(card, vec![Target::Object(id)]))
        .is_ok()
}
fn tam(g: &Game, own: ObjectId, other: ObjectId, control: ObjectId, src: ObjectId, active: bool) {
    let mut h = g.clone();
    h.submit(A, Action::Pass).unwrap();
    // The red-green creature is protected from red, but not blue. A colorless
    // creature, the opposing creature and Tam herself should remain legal.
    assert_eq!(target(&h, B, "Shock", own), !active);
    assert!(target(&h, B, "Unsummon", own));
    for id in [other, control] {
        assert!(target(&h, B, "Shock", id))
    }
    if active {
        assert!(target(&h, B, "Shock", src))
    }
}
pub(super) fn verify(db: &mut CardDb, n: &str) {
    const AURA: &str = "Scope aura";
    const GEAR: &str = "Scope gear";
    const LEADER: &str = "Scope commander";
    let kind = match n {
        "Myr Matrix" => "Creature Myr",
        "Scion of Oona" => "Creature Faerie",
        _ => "Creature Human",
    };
    sample(
        db,
        SUBJECT,
        if n == "Hero of the Dunes" {
            "1 R G"
        } else {
            "R G"
        },
        kind,
    );
    sample(
        db,
        CONTROL,
        "4",
        if n == "The Flesh Is Weak" {
            "Artifact Creature Rat"
        } else {
            "Creature Rat"
        },
    );
    sample(db, EXTRA, "G", kind);
    sample(db, LEADER, "W", "Legendary Creature Soldier");
    db.add_custom_card("Name:Scope aura\nManaCost:W\nTypes:Enchantment Aura\nK:Enchant:Creature");
    db.add_custom_card("Name:Scope gear\nManaCost:0\nTypes:Artifact Equipment\nK:Equip:1");
    let mut hand = vec!["Boomerang", AURA, AURA, AURA, EXTRA, "Memnite"];
    let mut field = vec![
        SUBJECT, CONTROL, "Island", "Island", "Island", "Forest", "Forest", "Mountain", "Mountain",
        "Plains", "Plains", "Plains", "Swamp",
    ];
    let mut opposing = vec![SUBJECT, "Mountain", "Island"];
    let mark = matches!(n, "Beastmaster's Magemark" | "Infiltrator's Magemark");
    if mark || n == "Keldon Strike Team" {
        hand.push(n)
    } else {
        field.push(n)
    }
    if n == "Long-Lost Lances" {
        field.push(GEAR);
        opposing.push(GEAR)
    }
    let fx = json!({"name":n,"players":[{"hand":hand,"battlefield":field,"library":["Forest","Island"]},{"hand":["Shock","Unsummon"],"battlefield":opposing,"library":["Island","Forest"]}],"start":{"turn":5,"active":0,"phase":"main1"}});
    let mut g = scenario::build(db, &serde_json::from_value(fx).unwrap()).unwrap();
    let own = by(&g, A, SUBJECT);
    let other = by(&g, B, SUBJECT);
    let control = by(&g, A, CONTROL);
    let plain = |g: &Game, id| exact(g, id, 8, 8, &[], n);
    if mark || n == "Keldon Strike Team" {
        plain(&g, own);
        cast(
            &mut g,
            n,
            if mark {
                vec![Target::Object(own)]
            } else {
                vec![]
            },
        );
        resolve(&mut g)
    }
    let src = by(&g, A, n);
    let mut late = None;
    let mut countered = false;
    let mut keyword = vec![];
    let mut boost = (0, 0);
    let mut opp = (0, 0);
    let mut oppkeys = vec![];
    let mut ctl = (0, 0);
    let mut ctlkeys = vec![];
    match n {
        "Angelic Field Marshal" | "Thunderfoot Baloth" => {
            plain(&g, own);
            plain(&g, control);
            let angel = n == "Angelic Field Marshal";
            let v = if angel { 3 } else { 5 };
            check(&g, src, (v, v), (0, 0), n);
            let card = g.add_commander(A, db.get(LEADER).unwrap());
            g.submit(A, Action::cast(card, vec![])).unwrap();
            resolve(&mut g);
            let id = by(&g, A, LEADER);
            assert!(g.is_commander(id));
            check(&g, src, (v, v), (2, 2), n);
            if angel {
                keyword.push(Vigilance);
                assert!(g.card_view(src).keywords.contains(&Vigilance))
            } else {
                boost = (2, 2);
                keyword.push(Trample)
            }
            ctl = boost;
            ctlkeys = keyword.clone();
            exact(&g, id, 8 + boost.0, 8 + boost.1, &keyword, n);
            late = Some(id)
        }
        "Beastmaster's Magemark" | "Infiltrator's Magemark" | "Archon of the Wild Rose" => {
            if mark {
                assert_eq!(g.obj(src).attached_to, Some(own));
                boost = (1, 1)
            } else {
                plain(&g, own);
                boost = (-4, -4);
                keyword.push(Flying)
            }
            // A second enchanted creature benefits even when the source itself
            // enchants the first one. Enchanting the opponent's creature never helps it.
            cast(&mut g, EXTRA, vec![]);
            resolve(&mut g);
            let id = by(&g, A, EXTRA);
            late = Some(id);
            plain(&g, id);
            for c in [other, id, own] {
                if mark && c == own {
                    continue;
                }
                cast(&mut g, AURA, vec![Target::Object(c)]);
                resolve(&mut g);
            }
            exact(&g, id, 8 + boost.0, 8 + boost.1, &keyword, n)
        }
        "Aven Wind Guide" => {
            for id in [own, other] {
                Arc::make_mut(&mut g.objects[id.0 as usize]).token = true
            }
            g.refresh();
            keyword = vec![Flying, Vigilance]
        }
        "Boartusk Liege" => {
            boost = (2, 2);
            cast(&mut g, EXTRA, vec![]);
            resolve(&mut g);
            let id = by(&g, A, EXTRA);
            late = Some(id);
            exact(&g, id, 9, 9, &[], n);
            check(&g, src, (3, 4), (0, 0), n)
        }
        "Hero of the Dunes" => boost = (1, 0),
        "Keldon Strike Team" => {
            keyword.push(Haste);
            ctlkeys.push(Haste);
            let mut h = g.clone();
            next_turn(&mut h);
            plain(&h, own);
            plain(&h, control)
        }
        "Kratos, God of War" => {
            keyword.push(Haste);
            ctlkeys.push(Haste);
            oppkeys.push(Haste)
        }
        "Long-Lost Lances" => {
            plain(&g, own);
            let own_gear = by(&g, A, GEAR);
            let their_gear = by(&g, B, GEAR);
            for (gear, who) in [(src, own), (own_gear, control), (their_gear, other)] {
                Arc::make_mut(&mut g.objects[gear.0 as usize]).attached_to = Some(who)
            }
            g.refresh();
            keyword = vec![FirstStrike, Vigilance];
            ctlkeys = keyword.clone();
            boost = (2, 0);
            let mut h = g.clone();
            next_turn(&mut h);
            exact(&h, own, 10, 8, &[], n);
            plain(&h, control);
            plain(&h, other)
        }
        "Marchesa, the Black Rose" => {
            keyword.push(Dethrone);
            ctlkeys.push(Dethrone)
        }
        "Myr Matrix" => {
            boost = (1, 1);
            opp = boost
        }
        "Scion of Oona" => {
            boost = (1, 1);
            keyword.push(Shroud);
            exact(&g, src, 1, 1, &[Flash, Flying], n)
        }
        "Sentinel Sarah Lyons" => {
            plain(&g, own);
            plain(&g, control);
            cast(&mut g, "Memnite", vec![]);
            resolve(&mut g);
            boost = (2, 2);
            ctl = boost;
            let id = by(&g, A, "Memnite");
            exact(&g, id, 3, 3, &[], n);
            let mut h = g.clone();
            next_turn(&mut h);
            plain(&h, own);
            plain(&h, control)
        }
        "Sphere Grid" | "The Flesh Is Weak" => {
            let art = n == "The Flesh Is Weak";
            countered = true;
            let k = mtg_engine::card::CardType::Artifact;
            for id in [own, other] {
                if art {
                    exact(&g, id, 7, 7, &[], n);
                    assert!(!g.characteristics(id).types.has(k))
                } else {
                    plain(&g, id)
                }
                Arc::make_mut(&mut g.objects[id.0 as usize])
                    .counters
                    .insert(CounterKind::P1P1, 1);
            }
            g.refresh();
            boost = (1, 1);
            if art {
                assert!(g.characteristics(own).types.has(k));
                assert!(!g.characteristics(other).types.has(k))
            } else {
                opp = boost;
                keyword = vec![Reach, Trample]
            }
        }
        "Tam, Mindful First-Year" => tam(&g, own, other, control, src, true),
        "Thraben Doomsayer" => {
            for life in [6, 5, 6, 5] {
                g.players[0].life = life;
                g.refresh();
                let a = if life == 5 { 10 } else { 8 };
                exact(&g, own, a, a, &[], n);
                exact(&g, src, 2, 2, &[], n)
            }
            boost = (2, 2);
            ctl = boost
        }
        "Zagras, Thief of Heartbeats" => {
            keyword.push(Deathtouch);
            ctlkeys.push(Deathtouch)
        }
        _ => panic!("unclassified continuous effect {n}"),
    }
    if n != "Tam, Mindful First-Year" {
        exact(&g, own, 8 + boost.0, 8 + boost.1, &keyword, n);
        exact(&g, control, 8 + ctl.0, 8 + ctl.1, &ctlkeys, n);
    } else {
        for id in [own, control] {
            let v = g.card_view(id);
            assert_eq!((v.power, v.toughness), (Some(8), Some(8)));
            assert!(matches!(v.keywords.as_slice(), [HexproofFrom(_)]));
        }
    }
    exact(&g, other, 8 + opp.0, 8 + opp.1, &oppkeys, n);
    bounce(&mut g, src);
    for id in [own, other] {
        let p = 8 + i32::from(countered);
        exact(&g, id, p, p, &[], n);
        if n == "The Flesh Is Weak" {
            assert!(!g
                .characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Artifact))
        }
    }
    plain(&g, control);
    if let Some(id) = late {
        plain(&g, id)
    }
    if n == "Tam, Mindful First-Year" {
        tam(&g, own, other, control, src, false)
    }
}
