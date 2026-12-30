mod support;

#[path = "../src/arrange.rs"]
mod arrange;
#[path = "support/scenarios171.rs"]
mod scenarios171;
use mtg_engine::decision::{Pile, Purpose};
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Zone};
use serde_json::json;
use mtgb_sa::*;

const A: PlayerId = PlayerId(0);
fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("unexpected {:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

#[test]
fn arrange_as_printed() {
    // Other abilities on a surveil source can also require registered tokens.
    let mut db = catalog_db(&[
        "Name:Module Clear\nManaCost:0\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Creature",
        "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
        "Name:Module Evict\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Exile | ValidTgts$ Permanent",
        "Name:Module Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Card | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Exile",
        "Name:Module Relic\nManaCost:0\nTypes:Artifact",
        "Name:Module Instant\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1",
    ]);
    let mut tested = 0;
    let mut branches = 0;
    for p in CARDS {
        if p.chain.is_some_and(|c|c.event=="play_entry" || c.event=="flashback_spell" && c.target.starts_with("library_")) { continue; } // Both casts in flashback_library.
        let field = |key: &str| p.script.lines().find_map(|l| l.strip_prefix(key)).unwrap();
        let rule = p
            .before_specialization()
            .split_once("Oracle:")
            .map_or("", |(_, r)| r)
            .to_lowercase();
        let surveil = rule.contains("surveil ");
        if !surveil && !rule.contains("scry ") {
            continue;
        }
        let n = rule
            .split_once(if surveil { "surveil " } else { "scry " })
            .unwrap()
            .1[..1]
            .parse::<usize>()
            .unwrap();
        if scenarios171::verify_scry(&mut db,p,n) {
            support::record(p.name);
            tested+=1;
            continue;
        }
        // A later activated ability (e.g. Candy Trail) draws separately from the ETB.
        let effect=rule.split(r"\n{").next().unwrap();
        let draws=if effect.contains("draw two cards"){2}else{usize::from(effect.contains("draw a card."))};
        let draw=draws>0;
        let sanctum = p.name == "Jace's Sanctum";
        let witness = sanctum || matches!(p.name, "Cruel Witness" | "Artificer's Assistant");
        let upkeep=p.name=="Think Tank"||rule.starts_with("at the beginning of your upkeep, surveil ");
        let land = field("Types:").starts_with("Land");
        let mana: Vec<_> = if land {
            vec![]
        } else {
            field("ManaCost:")
                .split_whitespace()
                .flat_map(|m| match m {
                    "WU"=>vec!["Plains"], "UB"=>vec!["Island"],
                    "W" => vec!["Plains"],
                    "U" => vec!["Island"],
                    "B" => vec!["Swamp"],
                    "R" => vec!["Mountain"],
                    "G" => vec!["Forest"],
                    n => vec!["Forest"; n.parse().unwrap()],
                })
                .collect()
        };
        for len in [6, 1, 0] {
            let library = &["Island", "Mountain", "Forest", "Swamp", "Plains", "Wastes"][..len];
            let leaves_yard = rule.contains("whenever one or more cards leave your graveyard, scry ");
            let attacks = rule.contains("whenever this creature attacks, surveil ");
            let dies = rule.contains("when this creature dies, surveil ");
            let setup=serde_json::from_value(json!({
                "name":p.name,"players":[{"graveyard":if leaves_yard {vec!["Plains"]} else {vec![]},
                    "hand":if leaves_yard {vec!["Module Exile"]} else if attacks||upkeep { vec![] } else if sanctum {vec!["Module Instant"]} else if witness {vec!["Bone Saw"]} else if dies {vec!["Module Kill"]} else { vec![p.name] },"library":library,
                    "battlefield":if leaves_yard||attacks||witness||upkeep||dies { vec![p.name] } else { mana.clone() }},{"library":["Island"]}],
                "start":{"turn":2,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &setup).unwrap();
            let original = g.player(A).library.clone();
            if leaves_yard {
                assert!(g.stack.is_empty());
                let card = g.player(A).graveyard[0];
                g.submit(A, Action::cast(g.player(A).hand[0], vec![mtg_engine::Target::Object(card)])).unwrap();
                resolve(&mut g);
                assert!(g.player(A).graveyard.iter().all(|&id| id != card));
                assert_eq!(g.obj(g.obj(card).moved_to.unwrap()).zone, Zone::Exile);
            } else if upkeep {
                for _ in 0..80{
                    if !g.stack.is_empty(){break;}
                    let (seat,action)=scenario::default_answer(&g).unwrap();
                    g.submit(seat,action).unwrap();
                }
            } else if dies {
                let victim=g.battlefield[0];
                g.submit(A,Action::cast(g.player(A).hand[0],vec![mtg_engine::Target::Object(victim)])).unwrap();
                resolve(&mut g);
                assert!(!g.battlefield.contains(&victim));
            } else if attacks {
                assert!(g.stack.is_empty());
                let id = g.battlefield[0];
                while let Decision::Priority { player } = g.pending() {
                    g.submit(player, Action::Pass).unwrap();
                }
                assert!(matches!(g.pending(), Decision::DeclareAttackers { .. }));
                g.submit(A, Action::DeclareAttackers {
                    attackers: vec![(id, mtg_engine::Target::Player(PlayerId(1)))],
                }).unwrap();
            } else {
                let id = g.player(A).hand[0];
                let cast = g.legal_actions_of_card(A, id).into_iter().next().unwrap();
                g.submit(A, cast).unwrap();
                if !land && !witness {
                    resolve(&mut g);
                }
            }
            if !draw {
                assert_eq!(g.stack.len(), 1+usize::from(witness), "{}", p.name);
                assert!(g.stack.last().unwrap().ctx.more.as_ref().unwrap().triggered);
                resolve(&mut g);
            }
            if len == 0 {
                assert!(
                    if draw {
                        matches!(g.pending(), Decision::GameOver { .. })
                    } else {
                        matches!(g.pending(), Decision::Priority { .. })
                    },
                    "{} {:?}",
                    p.name,
                    g.pending()
                );
                continue;
            }
            let Decision::Arrange {
                player: A,
                cards,
                purpose,
                piles,
                ..
            } = g.pending()
            else {
                panic!("{} {:?}", p.name, g.pending())
            };
            assert_eq!(
                purpose,
                if surveil {
                    Purpose::Surveil
                } else {
                    Purpose::Scry
                }
            );
            assert_eq!(
                piles,
                [
                    Pile::LibraryTop,
                    if surveil {
                        Pile::Graveyard
                    } else {
                        Pile::LibraryBottom
                    }
                ]
            );
            assert_eq!(
                cards,
                original.iter().rev().take(n).copied().collect::<Vec<_>>(),
                "{}",
                p.name
            );
            for bad in [vec![vec![], vec![]], vec![cards.clone(), vec![cards[0]]]] {
                assert!(g.clone().submit(A, Action::Arrange { piles: bad }).is_err());
            }
            for mask in 0..(1 << cards.len()) {
                let mut top = vec![];
                let mut away = vec![];
                for (i, &id) in cards.iter().enumerate().rev() {
                    if mask & (1 << i) == 0 {
                        top.push(id)
                    } else {
                        away.push(id)
                    }
                }
                let mut expected = original
                    .iter()
                    .rev()
                    .skip(cards.len())
                    .copied()
                    .collect::<Vec<_>>();
                expected.splice(..0, top.iter().copied());
                if !surveil {
                    expected.extend(away.iter().copied());
                }
                let mut branch = g.clone();
                branch
                    .submit(A, arrange::answer(purpose, [top, away.clone()]))
                    .unwrap();
                if expected.len()<draws {
                    assert!(matches!(branch.pending(), Decision::GameOver { .. }));
                } else {
                    for i in 0..draws {
                        let drawn = expected.remove(0);
                        assert_eq!(branch.player(A).hand.len(), draws);
                        assert_eq!(
                            branch.obj(branch.player(A).hand[i]).moved_from,
                            Some(drawn),
                            "{}",
                            p.name
                        );
                    }
                    assert_eq!(
                        branch
                            .player(A)
                            .library
                            .iter()
                            .rev()
                            .copied()
                            .collect::<Vec<_>>(),
                        expected,
                        "{}",
                        p.name
                    );
                    if surveil {
                        let actual = branch
                            .player(A)
                            .graveyard
                            .iter()
                            .filter_map(|&id| {
                                assert_eq!(branch.obj(id).zone, Zone::Graveyard);
                                branch.obj(id).moved_from.filter(|id| cards.contains(id))
                            })
                            .collect::<Vec<_>>();
                        assert_eq!(actual, away, "{}", p.name);
                    }
                }
                branches += 1;
            }
        }
        tested += 1;
        support::record(p.name);
    }
    eprintln!("arrange: {tested} scripts, {branches} branches");
    assert!(tested >= 53);
}
