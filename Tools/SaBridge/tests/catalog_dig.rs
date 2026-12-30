mod support;

use mtg_engine::decision::{Pile, Purpose};
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Zone};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn cast(g: &mut Game) {
    let id = g.player(A).hand[0];
    let action = g.legal_actions_of_card(A, id).into_iter().next().unwrap();
    g.submit(A, action).unwrap();
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}

fn mixed_dig(db:&mut CardDb,name:&str)->usize {
    let drake=name=="Chromescale Drake";
    let heist=name=="Reality Heist";
    let state=serde_json::from_value(json!({"name":name,"players":[
        {"hand":[name],"battlefield":vec!["Island";9],"library":["Memnite","Forest","Plains","Memnite","Ornithopter","Island","Memnite","Ornithopter"]},
        {"library":["Island"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
    let mut g=scenario::build(db,&state).unwrap();
    let top:Vec<_>=g.player(A).library.iter().rev().take(if heist{7}else if drake{3}else{4}).copied().collect();
    cast(&mut g);
    if !heist {
        assert_eq!(g.stack.len(),1);
        for _ in 0..2 {
            let Decision::Priority {player}=g.pending() else{panic!()};
            g.submit(player,Action::Pass).unwrap();
        }
    }
    if drake {
        assert_eq!(g.player(A).library.len(),5);
        for &o in &top {
            let moved=g.obj(o).moved_to.unwrap();
            assert_eq!(g.obj(moved).zone,if matches!(g.obj(o).card.name.as_str(),"Memnite"|"Ornithopter"){Zone::Hand}else{Zone::Graveyard});
        }
        return 1;
    }
    let Decision::PickCards{player:A,options,min,max,..}=g.pending() else{panic!("{name} {:?}",g.pending())};
    let eligible:Vec<_>=top.into_iter().filter(|&o|!heist || matches!(g.obj(o).card.name.as_str(),"Memnite"|"Ornithopter")).collect();
    assert_eq!(options,eligible);
    assert_eq!((min,max),if heist{(0,2)}else{(1,1)});
    let mut seen=0;
    for mask in 0..1usize<<options.len(){
        let cards:Vec<_>=options.iter().enumerate().filter(|(i,_)|mask&(1<<i)!=0).map(|(_,&o)|o).collect();
        let mut s=g.clone();
        let result=s.submit(A,Action::PickCards{cards:cards.clone()});
        if !(min..=max).contains(&cards.len()){assert!(result.is_err());continue}
        result.unwrap();
        assert_eq!(s.player(A).library.len(),8-cards.len());
        assert_eq!(s.player(A).hand.len(),cards.len());
        assert!(cards.iter().all(|&o|s.player(A).hand.contains(&s.obj(o).moved_to.unwrap())));
        seen+=1;
    }
    seen
}

#[test]
fn private_top_picks_and_bottom_order() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let mut count = 0;
    let mut cases = 0;
    // Garruk reveals publicly and takes all creatures (support/classic.rs).
    // Filtered, optional MDFC selections have separate positive and decline fixtures in land_wave.
    // Dig wave verifies all library lengths through N and every legal subset,
    // including optional zero hits, hidden information and random bottom.
    for p in CARDS.iter().filter(|p| !p.chain.is_some_and(|c|matches!(c.event,"dig_wave"|"play_entry") || (c.event=="flashback_spell" && c.target.starts_with("library_"))) && p.script.contains("$ Dig ") && !matches!(p.name,"Silundi Vision"|"Turntimber Symbiosis"|"Bloodsoaked Insight"|"Garruk, Caller of Beasts")) {
        count += 1;
        if matches!(p.name,"Chromescale Drake"|"Reality Heist"|"Interdisciplinary Mascot") {
            cases+=mixed_dig(&mut db,p.name);
            support::record(p.name);
            continue;
        }
        let rule = p.script.split_once("Oracle:").unwrap().1;
        let rule = rule
            .split("\\n")
            .find(|line| line.starts_with("Look at the top "))
            .unwrap();
        let n = [
            "zero", "one", "two", "three", "four", "five", "six", "seven",
        ]
        .iter()
        .position(|word| rule.starts_with(&format!("Look at the top {word} cards")))
        .unwrap();
        let grave = rule.contains("into your graveyard.");
        for mask in 0..if p.name == "Flow State" { 4 } else { 1 } {
            let mut yard = vec![];
            if mask & 1 != 0 {
                yard.push("Lightning Bolt");
            }
            if mask & 2 != 0 {
                yard.push("Stock Up");
            }
            let take = if mask == 3 || rule.contains(". Put two ") {
                2
            } else {
                1
            };
            for len in 0..=n + 1 {
                let lib = &[
                    "Island", "Mountain", "Forest", "Swamp", "Plains", "Wastes", "Island",
                    "Mountain",
                ][..len];
                let setup=serde_json::from_value(json!({
                    "name":p.name,"players":[{"hand":[p.name],"library":lib,"graveyard":yard,
                    "battlefield":["Island","Island","Island","Island","Island","Swamp","Forest","Mountain"]},
                    {"library":["Plains"],"graveyard":["Stock Up","Lightning Bolt"]}],
                    "start":{"turn":2,"active":0,"phase":"main1"}
                })).unwrap();
                let mut g = scenario::build(&mut db, &setup).unwrap();
                let top: Vec<_> = g.player(A).library.iter().rev().copied().collect();
                let show = &top[..len.min(n)];
                let k = take.min(len);
                cast(&mut g);
                if show.len() > k {
                    let Decision::PickCards {
                        player: A,
                        options,
                        min,
                        max,
                        purpose: Purpose::Dig,
                        ..
                    } = g.pending()
                    else {
                        panic!("{} {mask} {len} {:?}", p.name, g.pending())
                    };
                    assert_eq!(options, show);
                    assert_eq!((min, max), (k, k), "{} {mask}", p.name);
                    assert!(g
                        .clone()
                        .submit(
                            B,
                            Action::PickCards {
                                cards: options[..k].to_vec()
                            }
                        )
                        .is_err());
                    assert!(g
                        .clone()
                        .submit(A, Action::PickCards { cards: vec![] })
                        .is_err());
                    if k > 1 {
                        assert!(g
                            .clone()
                            .submit(
                                A,
                                Action::PickCards {
                                    cards: vec![options[0]; k]
                                }
                            )
                            .is_err());
                    }
                }
                for bits in 0..1usize << show.len() {
                    if bits.count_ones() as usize != k {
                        continue;
                    }
                    let mut game = g.clone();
                    let (selected, mut rest): (Vec<_>, Vec<_>) = show
                        .iter()
                        .copied()
                        .enumerate()
                        .partition(|(i, _)| bits & (1 << i) != 0);
                    let selected: Vec<_> = selected.into_iter().map(|(_, id)| id).collect();
                    rest.reverse();
                    let rest: Vec<_> = rest.into_iter().map(|(_, id)| id).collect();
                    if show.len() > k {
                        game.submit(
                            A,
                            Action::PickCards {
                                cards: selected.clone(),
                            },
                        )
                        .unwrap();
                    }
                    if !grave && rest.len() > 1 {
                        let Decision::Arrange {
                            purpose: Purpose::LibraryOrder,
                            player: A,
                            cards,
                            piles,
                            ..
                        } = game.pending()
                        else {
                            panic!("{} {:?}", p.name, game.pending())
                        };
                        assert_eq!(cards, rest.iter().rev().copied().collect::<Vec<_>>());
                        assert_eq!(piles, [Pile::LibraryBottom]);
                        assert!(game
                            .clone()
                            .submit(
                                A,
                                Action::Arrange {
                                    piles: vec![vec![rest[0]; rest.len()]]
                                }
                            )
                            .is_err());
                        game.submit(
                            A,
                            Action::Arrange {
                                piles: vec![rest.clone()],
                            },
                        )
                        .unwrap();
                    }
                    assert!(
                        matches!(game.pending(), Decision::Priority { player: A }),
                        "{} {:?}",
                        p.name,
                        game.pending()
                    );
                    let previous = |id: ObjectId| game.obj(id).moved_from.unwrap_or(id);
                    let hand = &game.player(A).hand;
                    assert_eq!(hand.len(), k);
                    assert!(hand.iter().all(|&id| selected.contains(&previous(id))));
                    let mut expected = top[show.len()..].to_vec();
                    if grave {
                        for id in &rest {
                            assert!(game.player(A).graveyard.iter().any(|&c| previous(c) == *id));
                        }
                    } else {
                        expected.extend(rest);
                    }
                    assert_eq!(
                        game.player(A)
                            .library
                            .iter()
                            .rev()
                            .copied()
                            .map(previous)
                            .collect::<Vec<_>>(),
                        expected,
                        "{}",
                        p.name
                    );
                    assert!(game
                        .player(A)
                        .graveyard
                        .iter()
                        .any(|&id| game.obj(id).card.name == p.name));
                    cases += 1;
                }
            }
        }
        support::record(p.name);
    }
    assert!(count >= 5);
    eprintln!("verified {count} top-pick spells across {cases} choices");
}

#[test]
fn energy_draw_and_accumulation() {
    let mut db = CardDb::from_texts(CARDS.iter().map(|p| p.script));
    let setup=serde_json::from_value(json!({
        "name":"energy","players":[{"hand":["Tune the Narrative","Tune the Narrative"],"library":["Island","Mountain"],"battlefield":["Island","Island"]},{"library":["Plains"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}
    })).unwrap();
    let mut game = scenario::build(&mut db, &setup).unwrap();
    let kind = mtg_engine::card::CounterKind::Named("ENERGY".into());
    for n in 1..=2 {
        let top = *game.player(A).library.last().unwrap();
        cast(&mut game);
        assert_eq!(game.player_counter(A, &kind), n * 2);
        assert_eq!(game.player_counter(B, &kind), 0);
        assert_eq!(game.player(A).hand.len(), 2);
        assert!(game
            .player(A)
            .hand
            .iter()
            .any(|&id| game.obj(id).zone == Zone::Hand && game.obj(id).moved_from == Some(top)));
        assert!(matches!(game.pending(), Decision::Priority { player: A }));
    }
    support::record("Tune the Narrative");
}
