//! Keep the same permanent IDs across the loss of the continuous source.
use super::*;
use mtg_engine::card::Keyword;
const B: PlayerId = PlayerId(1);
fn settle(g: &mut Game) {
    for _ in 0..60 {
        if matches!(g.pending(), Decision::Priority { player: A }) && g.stack.is_empty() {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("{:?}", g.pending())
}
pub(super) fn verify(name: &str) {
    let mut db = catalog_db(&[
        "Name:Solar Subject\nManaCost:R W\nTypes:Artifact Creature Golem Soldier Merfolk\nPT:2/2",
        "Name:Solar Other\nManaCost:G\nTypes:Creature Bear\nPT:2/2",
    ]);
    let mut field = vec![name, "Solar Subject", "Solar Other", "Bone Saw"];
    for l in ["Plains", "Forest", "Swamp", "Island", "Mountain"] {
        field.extend([l; 3]);
    }
    let mut hand = vec!["Boomerang", "Raise the Alarm", "Battlegrowth"];
    if name == "Samut, the Driving Force" {
        field.remove(0);
        hand.push(name)
    }
    let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[
 {"battlefield":field,"hand":hand,"library":["Island","Island"]},
 {"battlefield":["Solar Subject"],"library":["Island","Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let g = &mut g;
    let by = |g: &Game, n: &str, p| {
        *g.battlefield
            .iter()
            .find(|&&c| g.obj(c).controller == p && g.obj(c).card.name == n)
            .expect(n)
    };
    if name == "Samut, the Driving Force" {
        cast(g, name, vec![]);
        settle(g);
        assert_eq!(g.speed(A), 1)
    }
    let src = by(g, name, A);
    let mut own = by(g, "Solar Subject", A);
    let other = by(g, "Solar Other", A);
    let foe = by(g, "Solar Subject", B);
    let mut base = 2;
    let mut bonus = (0, 0);
    let mut other_bonus = (0, 0);
    let mut granted = None;
    let mut also = false;
    match name {
        "Auriok Steelshaper" => {
            check(g, own, (2, 2), (0, 0), name);
            let equip = by(g, "Bone Saw", A);
            let a=g.legal_actions_of_card(A,equip).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets==[vec![Target::Object(src)]])).unwrap();
            g.submit(A, a).unwrap();
            settle(g);
            assert_eq!(g.obj(equip).attached_to, Some(src));
            bonus = (1, 1);
        }
        "Balefire Liege" => bonus = (2, 2),
        "Illustrious Wanderglyph" => {
            cast(g, "Raise the Alarm", vec![]);
            settle(g);
            bonus = (2, 2)
        }
        "Khod, Etlan Shiis Envoy" | "Paragon of Fierce Defiance" => bonus = (1, 1),
        "Marshal's Anthem" => {
            bonus = (1, 1);
            other_bonus = bonus
        }
        "Samut, the Driving Force" => {
            bonus = (1, 0);
            other_bonus = bonus
        }
        "Bedrock Tortoise" => {
            granted = Some(Keyword::Hexproof);
            also = true
        }
        "Echoing Assault" => {
            cast(g, "Raise the Alarm", vec![]);
            settle(g);
            own = *g.battlefield.iter().find(|&&c| g.obj(c).token).unwrap();
            base = 1;
            granted = Some(Keyword::Menace)
        }
        "Garruk's Uprising" | "Surrak Dragonclaw" => {
            granted = Some(Keyword::Trample);
            also = true
        }
        "Gnarlid Colony" => {
            cast(g, "Battlegrowth", vec![Target::Object(own)]);
            settle(g);
            base = 3;
            granted = Some(Keyword::Trample)
        }
        "Sensor Splicer" => granted = Some(Keyword::Vigilance),
        "Wing Splicer" => granted = Some(Keyword::Flying),
        "Stensia Masquerade" => {
            assert!(!g.card_view(own).keywords.contains(&Keyword::FirstStrike));
            while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                let (p, a) = scenario::default_answer(g).unwrap();
                g.submit(p, a).unwrap();
            }
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(own, Target::Player(B))],
                },
            )
            .unwrap();
            settle(g);
            granted = Some(Keyword::FirstStrike)
        }
        _ => panic!("missing scope {name}"),
    }
    for active in [true, false] {
        if !active {
            cast(g, "Boomerang", vec![Target::Object(src)]);
            settle(g);
            assert!(!g.battlefield.contains(&src))
        }
        for (id, size, scope, yes) in [
            (own, base, bonus, true),
            (other, 2, other_bonus, also),
            (foe, 2, (0, 0), false),
        ] {
            check(
                g,
                id,
                (size, size),
                if active { scope } else { (0, 0) },
                name,
            );
            if let Some(k) = &granted {
                assert_eq!(
                    g.card_view(id).keywords.contains(k),
                    yes && active,
                    "{name} {id:?}"
                )
            }
        }
    }
}

