use super::*;
use mtg_engine::card::{CounterKind, Keyword};
pub(super) fn check(db: &mut mtg_engine::CardDb, p: &Printing) -> bool {
    const B: PlayerId = PlayerId(1);
    for on in [false, true] {
        let mut side = json!({"hand":["Memnite"],"library":["Island"]});
        let mut allies = vec![p.name, "Runeclaw Bear"];
        let mut enemies = vec!["Memnite"];
        match p.name {
            "Childhood Horror" => side["graveyard"] = json!(vec!["Forest"; 6 + on as usize]),
            "First-Time Flyer" if on => side["graveyard"] = json!(["Trial Lesson"]),
            "Howling Galefang" => {
                side["exile"] = if on {
                    json!(["Trial Trip"])
                } else {
                    json!(["Forest"])
                }
            }
            "Guardian of the Great Conduit" => {
                if on {
                    allies.push("Trial Nissa")
                } else {
                    enemies.push("Trial Nissa")
                }
            }
            "War Historian" => enemies.push("Trial Siege"),
            "Relentless Rats" if on => {
                allies.push(p.name);
                enemies.push(p.name)
            }
            "Keldon Warlord" => allies.push(if on { "Wind Drake" } else { "Wall of Wood" }),
            "Mutagen Connoisseur" => {
                allies.push("Trial Shifter");
            }
            "Slickshot Vault-Buster" => {
                allies.push("Mountain");
                side["hand"] = json!(["Shock"]);
            }
            _ => {}
        }
        side["battlefield"] = json!(allies);
        let state=serde_json::from_value(json!({"name":p.name,"players":[side,{"battlefield":enemies,"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &state).unwrap();
        let id = g.battlefield[0];
        let bear = g.battlefield[1];
        let obj = |g: &mut Game, x: mtg_engine::ObjectId, k, n| {
            std::sync::Arc::make_mut(&mut g.objects[x.0 as usize])
                .counters
                .insert(k, n);
        };
        let mut tg = vec![];
        match p.name {
            "Champion's Drake" => obj(
                &mut g,
                bear,
                CounterKind::Named("LEVEL".into()),
                2 + on as i32,
            ),
            "Chaos Imps" if on => obj(&mut g, id, CounterKind::P1P1, 1),
            "Walking Skyscraper" => {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = !on
            }
            "War Historian" if on => g
                .track
                .attacks
                .push((id, Target::Object(*g.battlefield.last().unwrap()))),
            "Slickshot Vault-Buster" => tg.push(Target::Player(if on { B } else { A })),
            "Mutagen Connoisseur" if on => {
                let wolf = g.battlefield[2];
                let back = g.obj(wolf).card.faces[0].clone();
                std::sync::Arc::make_mut(&mut g.objects[wolf.0 as usize]).def = back;
                assert!(g.shows_back(wolf));
            }
            "Palladia-Mors, the Ruiner" | "Ruric Thar, Magecrusher" if on => {
                assert!(g.card_view(id).keywords.contains(&Keyword::Hexproof));
                for _ in 0..40 {
                    if g.player(B).life < 20 {
                        break;
                    }
                    let (who, act) = if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                        (
                            A,
                            Action::DeclareAttackers {
                                attackers: vec![(id, Target::Player(B))],
                            },
                        )
                    } else {
                        scenario::default_answer(&g).unwrap()
                    };
                    g.submit(who, act).unwrap();
                }
                assert!(g.player(B).life < 20);
            }
            _ => {}
        }
        if !matches!(
            p.name,
            "Palladia-Mors, the Ruiner" | "Ruric Thar, Magecrusher"
        ) && !(p.name == "Mutagen Connoisseur" && !on)
        {
            g.submit(A, Action::cast(g.player(A).hand[0], tg)).unwrap();
        }
        let v = g.card_view(id);
        let stats = |x, y| {
            assert_eq!(
                (v.power, v.toughness),
                (Some(x), Some(y)),
                "{} {on}",
                p.name
            )
        };
        let kw = |k| assert_eq!(v.keywords.contains(&k), on, "{} {on}", p.name);
        let d = on as i32;
        match p.name {
            "Champion's Drake" => stats(1 + 3 * d, 1 + 3 * d),
            "Chaos Imps" => kw(Keyword::Trample),
            "Childhood Horror" => {
                stats(2 + 2 * d, 2 + 2 * d);
                assert_eq!(g.can_block(id, *g.battlefield.last().unwrap()), !on)
            }
            "First-Time Flyer" => stats(1 + d, 2 + d),
            "Guardian of the Great Conduit" => {
                stats(2 + d * 2, 4);
                kw(Keyword::Vigilance)
            }
            "Howling Galefang" => kw(Keyword::Haste),
            "Mutagen Connoisseur" => stats(d, 5),
            "Palladia-Mors, the Ruiner" | "Ruric Thar, Magecrusher" => {
                assert_ne!(v.keywords.contains(&Keyword::Hexproof), on)
            }
            "Slickshot Vault-Buster" => stats(1 + 2 * d, 4),
            "Thoughtweft Trio" => {
                assert_eq!(g.tail_block_capacity(id), None);
                assert_eq!(g.tail_block_capacity(bear), Some(1))
            }
            "Walking Skyscraper" => kw(Keyword::Hexproof),
            "War Historian" => kw(Keyword::Indestructible),
            "Relentless Rats" => stats(2 + 2 * d, 2 + 2 * d),
            "Keldon Warlord" => stats(2 + d, 2 + d),
            _ => return false,
        }
    }
    true
}
